//! Shared original-game tables for the whole-match env, loaded once and
//! cloned per match (pool templates are built once per character).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::card_pool::{CardPool, PoolEntry};
use crate::cards::CardTable;
use crate::global_env::GlobalResult;
use crate::levels::LevelInfo;
use crate::offers::TalentPools;
use crate::talents::TalentTable;

pub struct EnvTables {
    pub cards: Arc<CardTable>,
    pub talents: Arc<TalentTable>,
    pub levels: Arc<Vec<LevelInfo>>,
    pub offers: Arc<TalentPools>,
    pub card_traits: Arc<HashMap<i64, Vec<String>>>,
    pub xianmo: Arc<crate::xian_mo::XianMoTables>,
    cards_path: PathBuf,
    sect_talent_path: PathBuf,
    character_path: PathBuf,
    pool_templates: HashMap<i64, Arc<Vec<PoolEntry>>>,
    offers_cache: HashMap<i64, Arc<TalentPools>>,
}

pub const CONFIG_DIR: &str = "env-rust/data";

pub const TALENT_ARCHIVE: &str = "shared/data/talent-archive.json";

impl EnvTables {
    pub fn load(root: &std::path::Path) -> GlobalResult<Self> {
        Self::load_from(root, &root.join(CONFIG_DIR))
    }

    #[cfg(test)]
    pub(crate) fn load_fixed(root: &std::path::Path) -> GlobalResult<Self> {
        Self::load_from(root, fixed_config_dir())
    }

    /// Load the same tables from an explicit configuration snapshot.
    pub fn load_from(root: &std::path::Path, extracted: &std::path::Path) -> GlobalResult<Self> {
        let cards_path = root.join("shared/data/original-card-configs.json");
        let character_path = extracted.join("CharacterConfig.json");
        let sect_talent_path = extracted.join("SectTalentConfig.json");
        let cards = CardTable::load(&cards_path)?;
        let mut card_traits = crate::cards::load_card_traits(
            &root.join("shared/data/base-card-traits.json"),
        )?;
        // Rotation cards such as 7000112..116 have names but no trait row.
        // Fill missing elements once so 109, 128 and 133 use the same tags.
        let tags = ["element:metal", "element:wood", "element:water", "element:fire", "element:earth"];
        for cid in cards.star1_ids_where(|c| crate::xian_mo::wuxing_element_index(c).is_some()) {
            let traits = card_traits.entry(cid).or_default();
            if !traits.iter().any(|t| t.starts_with("element:")) {
                if let Some(index) = cards.get(cid).and_then(crate::xian_mo::wuxing_element_index) {
                    traits.push(tags[index].into());
                }
            }
        }
        Ok(Self {
            cards: Arc::new(cards),
            talents: Arc::new(TalentTable::load(
                &root.join(TALENT_ARCHIVE),
            )?),
            levels: Arc::new(crate::levels::load_levels(&extracted.join("LevelConfig.json"))?),
            offers: Arc::new(TalentPools::load(&character_path, &sect_talent_path)?),
            card_traits: Arc::new(card_traits),
            xianmo: Arc::new(crate::xian_mo::XianMoTables::load(extracted)?),
            cards_path,
            sect_talent_path,
            character_path,
            pool_templates: HashMap::new(),
            offers_cache: HashMap::new(),
        })
    }

    /// Cached per-season card pool template, shared via `Arc` so
    /// forked rollouts and parallel resets rebuild pools without disk I/O.
    pub fn pool_template_for_season(
        &mut self,
        character_id: i64,
        season_mechanism: i64,
    ) -> GlobalResult<Arc<Vec<PoolEntry>>> {
        if !self.pool_templates.contains_key(&season_mechanism) {
            let entries = Arc::new(crate::card_pool::template_entries_for_season(
                &self.cards_path,
                character_id,
                season_mechanism,
            )?);
            self.pool_templates.insert(season_mechanism, entries);
        }
        Ok(Arc::clone(&self.pool_templates[&season_mechanism]))
    }

    /// Preload all season-dependent caches so subsequent `attach_warmed` calls
    /// can run in parallel with shared `&EnvTables`.
    pub fn warm_season(&mut self, season_mechanism: i64) -> GlobalResult<()> {
        self.offers_for(season_mechanism)?;
        self.pool_template_for_season(0, season_mechanism)?;
        if season_mechanism == crate::global_env::XIAN_MO_SEASON_MECHANISM {
            self.pool_template_for_season(0, 9)?;
        }
        Ok(())
    }

    pub(crate) fn cached_pool_template(&self, season_mechanism: i64) -> Option<Arc<Vec<PoolEntry>>> {
        self.pool_templates.get(&season_mechanism).map(Arc::clone)
    }

    pub(crate) fn cached_offers(&self, season_mechanism: i64) -> Option<&Arc<TalentPools>> {
        if season_mechanism == crate::global_env::NO_SEASON_MECHANISM {
            Some(&self.offers)
        } else {
            self.offers_cache.get(&season_mechanism)
        }
    }

    pub(crate) fn cached_pool_for_season(
        &self,
        character_id: i64,
        seed: u64,
        season_mechanism: i64,
    ) -> Option<CardPool> {
        let entries = self.pool_templates.get(&season_mechanism)?;
        let mut pool = CardPool::from_entries((**entries).clone(), seed);
        if season_mechanism == crate::global_env::XIAN_MO_SEASON_MECHANISM {
            let wanxiang = self.pool_templates.get(&9)?;
            pool.wanxiang = Some((character_id / 1_000_000, Arc::clone(wanxiang)));
        }
        Some(pool)
    }

    /// Personal pool for one seat; the name-group template is parsed once
    /// per season and cloned, only the RNG seed differs per seat.
    pub fn pool_for(&mut self, character_id: i64, seed: u64) -> GlobalResult<CardPool> {
        self.pool_for_season(character_id, seed, crate::global_env::NO_SEASON_MECHANISM)
    }

    pub fn pool_for_season(
        &mut self,
        character_id: i64,
        seed: u64,
        season_mechanism: i64,
    ) -> GlobalResult<CardPool> {
        self.pool_template_for_season(character_id, season_mechanism)?;
        if season_mechanism == crate::global_env::XIAN_MO_SEASON_MECHANISM {
            self.pool_template_for_season(character_id, 9)?;
        }
        Ok(self
            .cached_pool_for_season(character_id, seed, season_mechanism)
            .expect("season template warmed"))
    }

    /// Talent pools for one season (season 0 is the preloaded default).
    pub fn offers_for(&mut self, season_mechanism: i64) -> GlobalResult<&Arc<TalentPools>> {
        if season_mechanism == crate::global_env::NO_SEASON_MECHANISM {
            return Ok(&self.offers);
        }
        if !self.offers_cache.contains_key(&season_mechanism) {
            let pools = Arc::new(TalentPools::load_for_season(
                &self.character_path,
                &self.sect_talent_path,
                season_mechanism,
            )?);
            self.offers_cache.insert(season_mechanism, pools);
        }
        Ok(&self.offers_cache[&season_mechanism])
    }
}

#[cfg(test)]
pub(crate) fn fixed_config_dir() -> &'static std::path::Path {
    std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/data"))
}
