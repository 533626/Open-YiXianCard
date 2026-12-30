//! Breakthrough-talent and daoyun candidate generation.
//!
//! Candidate shapes witnessed by recorded headless match traces:
//! - talent candidates are always `[character-exclusive for the target
//!   level, then 3 sampled without replacement]`; at target level L the
//!   sampled ids carry the tier prefix `(L-2)*10000` (trace check:
//!   2000004 -> L2 `[61, ...]`, L3 `[50, 10001, ...]`, L5 `[62, 30005, ...]`).
//!   Pool membership comes from `SectTalentConfig` (sect 0 = common);
//!   uniform sampling is a simulation assumption (no server weights known),
//!   recorded as such, not presented as the original mechanism.
//! - regular DaoYun offers start with 自在随心 (27), then two realm-4 names
//!   and one realm-5 name, or two realm-5 names for XianMo. Names are
//!   sampled uniformly in the simulator. Server name weights are unknown.

use std::collections::HashMap;

use serde::Deserialize;

use crate::card_pool::CardPool;
use crate::global_env::{splitmix64, GlobalError, GlobalResult};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TalentPools {
    /// character_id -> CharacterConfig.talents [L1..L5] archive ids.
    pub character_talents: HashMap<i64, Vec<i64>>,
    /// sect (0 = common) -> base talent ids from SectTalentConfig.
    pub sect_pools: HashMap<i64, Vec<i64>>,
}

#[derive(Deserialize)]
struct CharacterFile {
    records: Vec<CharacterRecord>,
}
#[derive(Deserialize)]
struct CharacterRecord {
    id: i64,
    #[serde(default)]
    talents: Vec<i64>,
}
#[derive(Deserialize)]
struct SectTalentFile {
    records: Vec<SectTalentRecord>,
}
#[derive(Deserialize)]
struct SectTalentRecord {
    #[serde(rename = "talentId")]
    talent_id: i64,
    #[serde(default)]
    sect: Option<EnumValue>,
    #[serde(rename = "seasonMechanics", default)]
    season_mechanics: Option<Vec<i64>>,
}
#[derive(Deserialize)]
struct EnumValue {
    value: i64,
}

impl TalentPools {
    pub fn load(
        character_path: &std::path::Path,
        sect_path: &std::path::Path,
    ) -> GlobalResult<Self> {
        Self::load_for_season(
            character_path,
            sect_path,
            crate::global_env::NO_SEASON_MECHANISM,
        )
    }

    /// Season-aware load: ungated talents always join; gated rows join only
    /// when the gate lists this season. Season 0 keeps the old blanket skip
    /// bitwise identical (no gate lists 0).
    pub fn load_for_season(
        character_path: &std::path::Path,
        sect_path: &std::path::Path,
        season_mechanism: i64,
    ) -> GlobalResult<Self> {
        let raw = std::fs::read_to_string(character_path).map_err(|e| {
            GlobalError::InvalidConfig(format!("read {}: {e}", character_path.display()))
        })?;
        let chars: CharacterFile = serde_json::from_str(&raw)
            .map_err(|e| GlobalError::InvalidConfig(format!("parse CharacterConfig: {e}")))?;
        let character_talents = chars
            .records
            .into_iter()
            .map(|r| (r.id, r.talents))
            .collect();
        let raw = std::fs::read_to_string(sect_path).map_err(|e| {
            GlobalError::InvalidConfig(format!("read {}: {e}", sect_path.display()))
        })?;
        let sects: SectTalentFile = serde_json::from_str(&raw)
            .map_err(|e| GlobalError::InvalidConfig(format!("parse SectTalentConfig: {e}")))?;
        let mut sect_pools: HashMap<i64, Vec<i64>> = HashMap::new();
        for r in sects.records {
            match &r.season_mechanics {
                None => {}
                Some(seasons) if seasons.contains(&season_mechanism) => {}
                Some(_) => continue,
            }
            let sect = r.sect.map(|s| s.value).unwrap_or(0);
            sect_pools.entry(sect).or_default().push(r.talent_id);
        }
        Ok(Self {
            character_talents,
            sect_pools,
        })
    }

    /// Opening talent held from round 1: CharacterConfig.talents[0].
    pub fn opening_talent(&self, character_id: i64) -> Option<i64> {
        self.character_talents
            .get(&character_id)
            .and_then(|t| t.first().copied())
            .filter(|&t| t != 0)
    }

    /// Breakthrough realm (1..=5) at which a character-native talent appears
    /// in `CharacterConfig.talents` (`talents[0]` = L1 opening, `talents[1..=4]`
    /// = L2..=L5 breakthrough). Used by `MingTuGongMing` (`27001..=27024`).
    pub fn character_talent_realm(&self, talent_id: i64) -> Option<i64> {
        for talents in self.character_talents.values() {
            if let Some(idx) = talents.iter().position(|&t| t == talent_id) {
                return Some((idx + 1) as i64);
            }
        }
        None
    }
}

/// Small deterministic sampler for candidate generation; each call site
/// seeds it from `stream_seed`, so seats/rounds never share a sequence.
pub struct OfferRng(u64);

impl OfferRng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }
    pub fn below(&mut self, n: usize) -> usize {
        if n <= 1 {
            return 0;
        }
        self.0 = splitmix64(self.0);
        (self.0 % n as u64) as usize
    }
    pub fn sample_without_replacement(&mut self, pool: &[i64], k: usize) -> Vec<i64> {
        let mut rest: Vec<i64> = pool.to_vec();
        let mut out = Vec::with_capacity(k.min(rest.len()));
        while out.len() < k && !rest.is_empty() {
            let i = self.below(rest.len());
            out.push(rest.swap_remove(i));
        }
        out
    }
}

/// TalentSelectionPanel.TalentOnSelect opens a submenu for these four
/// parents. Only the child IDs can be sent in SelectTalentReq.
pub(crate) fn sword_effects(parent: i64) -> &'static [i64] {
    match parent {
        93 => &[10_093, 20_093],
        94 => &[10_094, 20_094, 30_094],
        95 => &[10_095, 20_095, 30_095],
        96 => &[10_096, 20_096, 30_096],
        _ => &[],
    }
}

/// Talent candidates for breaking through to `level_to` (2..=5).
/// Empty when the character is unknown (fail closed: no invented pool).
pub fn sample_talent(
    pools: &TalentPools,
    character_id: i64,
    level_to: i64,
    rng: &mut OfferRng,
) -> Vec<i64> {
    let Some(talents) = pools.character_talents.get(&character_id) else {
        return Vec::new();
    };
    let Some(&native) = talents.get((level_to - 1) as usize) else {
        return Vec::new();
    };
    if native == 0 {
        return Vec::new();
    }
    let sect = character_id / 1_000_000;
    let prefix = (level_to - 2) * 10_000;
    let mut avail: Vec<i64> = pools
        .sect_pools
        .get(&0)
        .into_iter()
        .chain(pools.sect_pools.get(&sect))
        .flatten()
        .map(|b| prefix + b)
        .filter(|&t| t != native)
        .collect();
    avail.sort_unstable();
    avail.dedup();
    let mut out = sword_effects(native).to_vec();
    if out.is_empty() {
        out.push(native);
    }
    out.extend(rng.sample_without_replacement(&avail, 3));
    out
}

/// Draw a regular non-seasonal DaoYun offer from the seat's sect and career.
pub fn sample_daoyun(
    pool: &CardPool,
    character_id: i64,
    career_id: Option<i64>,
    rng: &mut OfferRng,
) -> Vec<i64> {
    sample_daoyun_for_season(&pool.entries, character_id, career_id, 0, None, rng)
}

pub(crate) fn sample_daoyun_for_season(
    entries: &[crate::card_pool::PoolEntry],
    character_id: i64,
    career_id: Option<i64>,
    season: i64,
    seen: Option<&std::collections::BTreeSet<i64>>,
    rng: &mut OfferRng,
) -> Vec<i64> {
    let sect = character_id / 1_000_000;
    let huashen = if season == crate::global_env::XIAN_MO_SEASON_MECHANISM { 2 } else { 1 };
    let mut out = vec![27];
    for (realm, k) in [(4, 2), (5, huashen)] {
        let names: Vec<i64> = entries
            .iter()
            .filter(|e| {
                e.min_realm == realm
                    && (e.owner.is_none() || e.owner == Some(character_id))
                    && (e.sect == Some(sect) || (career_id.is_some() && e.career == career_id))
            })
            .map(|e| e.card_id)
            .collect();
        if let Some(seen) = seen {
            // The first regular S10 round-15 offer favors new names within
            // each realm. Fill any remaining slots from previously seen cards.
            let (new, old): (Vec<_>, Vec<_>) = names.into_iter()
                .partition(|&id| !seen.contains(&crate::cards::base_id(id)));
            let fresh = rng.sample_without_replacement(&new, k);
            let missing = k - fresh.len();
            out.extend(fresh);
            out.extend(rng.sample_without_replacement(&old, missing));
        } else {
            out.extend(rng.sample_without_replacement(&names, k));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn talent_candidates_match_headless_shape() {
        let root = crate::tables::fixed_config_dir();
        let pools = TalentPools::load(
            &root.join("CharacterConfig.json"),
            &root.join("SectTalentConfig.json"),
        )
        .unwrap();
        let c2 = sample_talent(&pools, 2_000_004, 2, &mut OfferRng::new(1));
        assert_eq!(c2.len(), 4);
        assert_eq!(c2[0], 61);
        assert!(c2[1..].iter().all(|&t| t < 10_000));
        let c5 = sample_talent(&pools, 2_000_004, 5, &mut OfferRng::new(1));
        assert_eq!(c5[0], 62);
        assert!(c5[1..].iter().all(|&t| (30_000..40_000).contains(&t)));
        assert_eq!(pools.opening_talent(2_000_004), Some(48));
    }

    #[test]
    fn season_ten_talent_pools_exclude_qiyun_rows() {
        let root = crate::tables::fixed_config_dir();
        let s0 = TalentPools::load(
            &root.join("CharacterConfig.json"),
            &root.join("SectTalentConfig.json"),
        )
        .unwrap();
        let s10 = TalentPools::load_for_season(
            &root.join("CharacterConfig.json"),
            &root.join("SectTalentConfig.json"),
            10,
        )
        .unwrap();
        assert_eq!(s0.sect_pools, s10.sect_pools);
        assert!(s10.sect_pools.values().all(|v| !v.contains(&157)));
    }
}
