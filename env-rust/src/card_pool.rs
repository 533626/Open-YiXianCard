//! Personal card pool and draws, migrated from the campaign pool rules.
//!
//! Pool composition (name groups, sect/career/realm filtering, season
//! exclusion, 8/6/4 copy counts) is anchored in live evidence. Because the
//! client has no explicit realm draw weight table, draws here weight by
//! remaining copies only and should not be assumed to match any fitted
//! approximation of the original draw mechanism.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::global_env::{splitmix64, GlobalError, GlobalResult};

const PILL4_NAMES: [&str; 5] = ["悟道丹", "洗髓丹", "锻体玄丹", "锻体丹", "还魂丹"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolEntry {
    pub name: String,
    pub card_id: i64,
    pub sect: Option<i64>,
    pub career: Option<i64>,
    pub min_realm: i64,
    pub remaining: i64,
    pub owner: Option<i64>,
}

impl PoolEntry {
    pub(crate) fn belongs_to(&self, sect: i64, career: Option<i64>) -> bool {
        self.sect == Some(sect) || (career.is_some() && self.career == career)
    }
}

#[derive(Deserialize)]
struct CardRow {
    id: i64,
    name: String,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    owner: Option<i64>,
    #[serde(default)]
    sect: Option<EnumValue>,
    #[serde(default)]
    career: Option<EnumValue>,
    #[serde(default)]
    level: Option<EnumValue>,
    #[serde(default)]
    subcategory: Option<EnumValue>,
    #[serde(rename = "linkageId", default)]
    linkage_id: Option<i64>,
    #[serde(rename = "seasonMechanics", default)]
    season_mechanics: Option<Vec<i64>>,
}

#[derive(Deserialize)]
struct EnumValue {
    value: i64,
}

/// Fitted realm draw weights from the Python pool (live-fitted, NOT the
/// original mechanism; the client has no weight table). Migrated only as an
/// opt-in approximation, off by default. Headless-trace draw statistics
/// (2026-11-08): at realm_max=1 all 109 observed draws were realm 1 (cap
/// exact); at realm_max=2 the realm-2 share was 54.8% of 93 draws, matching
/// the fitted ratio (1/(1+0.812)=55.2%) within noise. Levels 3+ have no
/// trace sample yet, so the table stays an approximation there.
pub fn fitted_realm_weight(realm_max: i64, card_realm: i64) -> f64 {
    match (realm_max, card_realm) {
        (2, 1) => 0.812,
        (3, 1) => 0.6,
        (3, 2) => 0.742,
        (4, 1) => 0.506,
        (4, 2) => 0.635,
        (4, 3) => 0.86,
        (5, 1) => 0.391,
        (5, 2) => 0.469,
        (5, 3) => 0.683,
        (5, 4) => 0.764,
        _ => 1.0,
    }
}

#[derive(Debug, Clone)]
pub struct CardPool {
    pub entries: Vec<PoolEntry>,
    rng_state: u64,
    /// Immutable season-nine supply, shared independently of all drawn stock.
    pub(crate) wanxiang: Option<(i64, std::sync::Arc<Vec<PoolEntry>>)>,
    foreign_copies: BTreeMap<usize, i64>,
    pending_foreign_copies: i64,
    /// Opt-in fitted realm weighting (approximation, see above).
    pub fitted_weights: bool,
    /// 斩断俗尘 (talent 42): regular draws never show this realm.
    pub exclude_realm: Option<i64>,
}

/// Per-character name-group template from `original-card-configs.json`;
/// build once and clone per seat via `CardPool::from_entries`.
pub fn template_entries(path: &std::path::Path, character_id: i64) -> GlobalResult<Vec<PoolEntry>> {
    template_entries_for_season(path, character_id, crate::global_env::NO_SEASON_MECHANISM)
}

/// Season-aware template: rows without a `seasonMechanics` gate are always
/// included; gated rows join only when the gate lists this season
/// (`SeasonMechanismType`: 9 = FateStrategy, 10 = XianMo). Season 0 excludes
/// every gated row, bitwise identical to the old blanket skip.
pub fn template_entries_for_season(
    path: &std::path::Path,
    character_id: i64,
    season_mechanism: i64,
) -> GlobalResult<Vec<PoolEntry>> {
    CardPool::template(path, character_id, season_mechanism)
}

impl CardPool {
    /// Branch future draws without replacing the remaining stock.
    pub fn reseed(&mut self, seed: u64) {
        self.rng_state = seed ^ 0x51AB_C0DE;
    }

    pub fn from_entries(entries: Vec<PoolEntry>, seed: u64) -> Self {
        Self {
            entries,
            rng_state: seed ^ 0x51AB_C0DE,
            wanxiang: None,
            foreign_copies: BTreeMap::new(),
            pending_foreign_copies: 0,
            fitted_weights: false,
            exclude_realm: None,
        }
    }

    fn template(
        path: &std::path::Path,
        character_id: i64,
        season_mechanism: i64,
    ) -> GlobalResult<Vec<PoolEntry>> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| GlobalError::InvalidConfig(format!("read {}: {e}", path.display())))?;
        let rows: Vec<CardRow> = serde_json::from_str(&raw)
            .map_err(|e| GlobalError::InvalidConfig(format!("parse card configs: {e}")))?;
        let mut groups: BTreeMap<String, Vec<&CardRow>> = BTreeMap::new();
        for row in &rows {
            if row.id <= 0 {
                continue;
            }
            if row.hidden && row.owner != Some(character_id) {
                continue;
            }
            // DeckCardCountItem.MergeTransferCardKey and YuanGuManager:
            // only the lower face contributes copies to a transfer family.
            if season_mechanism == crate::global_env::NO_SEASON_MECHANISM
                && row.subcategory.as_ref().is_some_and(|v| v.value == crate::cards::TRANSFER)
                && row.linkage_id.is_some_and(|other| other > 0 && other < row.id)
            {
                continue;
            }
            match &row.season_mechanics {
                None => {}
                Some(seasons) if seasons.contains(&season_mechanism) => {}
                Some(_) => continue,
            }
            groups.entry(row.name.clone()).or_default().push(row);
        }
        let mut entries = Vec::with_capacity(groups.len());
        for (name, mut group) in groups {
            group.sort_by_key(|r| r.id);
            let first = group[0];
            let realms: Vec<i64> = group
                .iter()
                .filter_map(|r| r.level.as_ref().map(|l| l.value))
                .collect();
            let remaining = if PILL4_NAMES.contains(&name.as_str()) {
                4
            } else if realms.contains(&5) {
                6
            } else {
                8
            };
            entries.push(PoolEntry {
                name,
                card_id: first.id,
                sect: first.sect.as_ref().map(|s| s.value),
                career: first.career.as_ref().map(|c| c.value),
                min_realm: realms.into_iter().min().unwrap_or(0),
                remaining,
                owner: first.owner,
            });
        }
        Ok(entries)
    }

    /// Build the per-character pool from `original-card-configs.json`.
    pub fn from_card_configs(
        path: &std::path::Path,
        character_id: i64,
        seed: u64,
    ) -> GlobalResult<Self> {
        Self::from_card_configs_for_season(
            path,
            character_id,
            seed,
            crate::global_env::NO_SEASON_MECHANISM,
        )
    }

    /// Season-aware pool build (see `template_entries_for_season`).
    pub fn from_card_configs_for_season(
        path: &std::path::Path,
        character_id: i64,
        seed: u64,
        season_mechanism: i64,
    ) -> GlobalResult<Self> {
        let mut pool = Self::from_entries(Self::template(path, character_id, season_mechanism)?, seed);
        if season_mechanism == crate::global_env::XIAN_MO_SEASON_MECHANISM {
            pool.wanxiang = Some((character_id / 1_000_000, Self::template(path, character_id, 9)?.into()));
        }
        Ok(pool)
    }

    /// 39001 exchanges exactly eight sect families. Keep initial draws,
    /// shared names, off-sect supply, indexed career copies and RNG intact.
    pub(crate) fn rotate_wanxiang(&mut self) -> GlobalResult<Vec<i64>> {
        let Some((sect, previous)) = &self.wanxiang else {
            return Err(GlobalError::Unmodeled("39001 needs the previous sect rotation".into()));
        };
        let absent = |card: &PoolEntry, pool: &[PoolEntry]| {
            card.sect == Some(*sect) && !pool.iter().any(|e| e.name == card.name)
        };
        let remove: Vec<_> = self.entries.iter().enumerate()
            .filter_map(|(i, e)| absent(e, previous).then_some(i)).collect();
        let restore: Vec<_> = previous.iter().filter(|e| absent(e, &self.entries)).collect();
        if remove.len() != 8 || restore.len() != 8
            || remove.iter().any(|i| self.foreign_copies.contains_key(i))
        {
            return Err(GlobalError::Unmodeled("39001 requires eight sect families per season".into()));
        }
        let mut issued: Vec<_> = restore.iter().map(|e| (e.min_realm, e.card_id)).collect();
        issued.sort_unstable();
        for (i, e) in remove.into_iter().zip(restore) {
            self.entries[i] = e.clone();
        }
        Ok(issued.into_iter().map(|(_, id)| id).collect())
    }

    fn candidates(&self, sect: Option<i64>, career: Option<i64>, realm_max: i64) -> Vec<usize> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                e.remaining > 0
                    && self.exclude_realm.map(|r| e.min_realm != r).unwrap_or(true)
                    && e.min_realm <= realm_max
                    && (sect.is_none() || e.sect == sect)
                    && (career.is_none() || e.career == career)
                    && !(sect.is_none()
                        && career.is_none()
                        && e.sect.is_none()
                        && e.career.is_none())
            })
            .map(|(i, _)| i)
            .collect()
    }

    fn weight_of(&self, index: usize, realm_max: i64) -> i64 {
        let base = self.entries[index].remaining;
        if self.fitted_weights {
            (base as f64 * fitted_realm_weight(realm_max, self.entries[index].min_realm) * 1000.0)
                as i64
        } else {
            base * 1000
        }
    }

    /// Draw one card id weighted by remaining copies (times the fitted
    /// realm weight when opted in); `None` when exhausted.
    pub fn draw(&mut self, sect: Option<i64>, career: Option<i64>, realm_max: i64) -> Option<i64> {
        let candidates = self.candidates(sect, career, realm_max);
        if candidates.is_empty() {
            return None;
        }
        let total: i64 = candidates
            .iter()
            .map(|&i| self.weight_of(i, realm_max))
            .sum();
        self.rng_state = splitmix64(self.rng_state);
        let mut pick = (self.rng_state % total.max(1) as u64) as i64;
        for &i in &candidates {
            pick -= self.weight_of(i, realm_max);
            if pick < 0 {
                self.entries[i].remaining -= 1;
                return Some(self.entries[i].card_id);
            }
        }
        let last = *candidates.last().unwrap();
        self.entries[last].remaining -= 1;
        Some(self.entries[last].card_id)
    }

    pub fn remaining_total(&self) -> i64 {
        self.entries.iter().map(|e| e.remaining).sum()
    }
}

impl CardPool {
    pub fn add_other_career_huashen(&mut self, career: Option<i64>, count: i64) {
        self.pending_foreign_copies += count;
        let Some(career) = career else { return };
        let added = std::mem::take(&mut self.pending_foreign_copies);
        if added == 0 {
            return;
        }
        for (i, e) in self.entries.iter_mut().enumerate() {
            if e.min_realm == 5 && e.career.is_some_and(|c| c != career) {
                e.remaining += added;
                *self.foreign_copies.entry(i).or_default() += added;
            }
        }
    }

    /// Replace-side pool cleanup: remove up to `count` accessible copies.
    pub fn delete_by_card_id(&mut self, card_id: i64, count: i64) {
        let target = crate::cards::base_id(card_id);
        if let Some(i) = self.entries.iter().position(|e| e.card_id == target) {
            let e = &mut self.entries[i];
            let mut removed = count.min(e.remaining);
            if let Some(stock) = self.foreign_copies.get_mut(&i) {
                removed = removed.min(*stock);
                *stock -= removed;
            }
            e.remaining -= removed;
        }
    }

    /// Draw a normal replacement or the career part of the natural draw.
    /// A targeted career gift continues to use its explicit career filter.
    fn draw_with_foreign(&mut self, candidates: Vec<usize>, realm_max: i64) -> Option<i64> {
        let weight = |i: usize, stock: i64| {
            if self.fitted_weights {
                (stock as f64 * fitted_realm_weight(realm_max, self.entries[i].min_realm) * 1000.0)
                    as i64
            } else {
                stock
            }
        };
        let mut weights: Vec<_> = candidates
            .into_iter()
            .map(|i| (i, weight(i, self.entries[i].remaining)))
            .collect();
        for (&i, &stock) in &self.foreign_copies {
            let e = &self.entries[i];
            let count = stock.min(e.remaining);
            if count > 0 && e.min_realm <= realm_max && self.exclude_realm != Some(e.min_realm) {
                weights.push((i, weight(i, count)));
            }
        }
        let i = self.pick_weighted(&weights)?;
        self.entries[i].remaining -= 1;
        if let Some(stock) = self.foreign_copies.get_mut(&i) {
            *stock -= 1;
        }
        Some(self.entries[i].card_id)
    }

    pub fn draw_natural_career(&mut self, career: i64, realm_max: i64) -> Option<i64> {
        if self.foreign_copies.is_empty() {
            return self.draw(None, Some(career), realm_max);
        }
        self.draw_with_foreign(self.candidates(None, Some(career), realm_max), realm_max)
    }

    /// Sect-or-career draw used by normal replacement.
    pub fn draw_any(&mut self, sect: i64, career: Option<i64>, realm_max: i64) -> Option<i64> {
        let mut candidates = self.candidates(Some(sect), None, realm_max);
        if let Some(career) = career {
            for i in self.candidates(None, Some(career), realm_max) {
                if !candidates.contains(&i) {
                    candidates.push(i);
                }
            }
        }
        self.draw_with_foreign(candidates, realm_max)
    }

    /// Remaining personal-pool counts for cards belonging to `(sect, career)`.
    /// Pure own-seat public history ledger (no opponent data), used for
    /// scientific D-rolling features.
    pub fn remaining_for_seat(
        &self,
        sect: i64,
        career: Option<i64>,
    ) -> std::collections::BTreeMap<i64, i64> {
        let mut out = std::collections::BTreeMap::new();
        for e in &self.entries {
            if e.belongs_to(sect, career) {
                out.insert(e.card_id, e.remaining);
            }
        }
        for (&i, &stock) in &self.foreign_copies {
            let e = &self.entries[i];
            out.insert(e.card_id, stock.min(e.remaining));
        }
        out
    }
}

impl CardPool {
    fn pick_weighted(&mut self, weights: &[(usize, i64)]) -> Option<usize> {
        let total: i64 = weights.iter().map(|(_, w)| *w).sum();
        if total <= 0 || weights.is_empty() {
            return None;
        }
        self.rng_state = splitmix64(self.rng_state);
        let mut pick = (self.rng_state % total as u64) as i64;
        for &(i, w) in weights {
            pick -= w;
            if pick < 0 {
                return Some(i);
            }
        }
        weights.last().map(|&(i, _)| i)
    }

    /// Replace gift "sect-same-realm": uniform by name among sect cards of
    /// exactly this realm with no owner; pool counts untouched (gift).
    pub fn draw_gift_sect_same_realm(&mut self, sect: i64, realm: i64) -> Option<i64> {
        let idx: Vec<(usize, i64)> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.sect == Some(sect) && e.min_realm == realm && e.owner.is_none())
            .map(|(i, _)| (i, 1))
            .collect();
        self.pick_weighted(&idx).map(|i| self.entries[i].card_id)
    }

    /// Replace gift "upgraded-card": sect/career cards in [min_realm, level]
    /// that can upgrade, realm-weighted by the fitted registry weights;
    /// grants the +1 tier id, pool counts untouched.
    pub fn draw_gift_upgraded(
        &mut self,
        sect: i64,
        career: Option<i64>,
        level: i64,
        min_realm: i64,
        realm_weights: &[(i64, i64)],
        upgradeable: impl Fn(i64) -> bool,
    ) -> Option<i64> {
        let idx: Vec<(usize, i64)> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                e.owner.is_none()
                    && (e.sect == Some(sect) || career.is_some() && e.career == career)
                    && e.min_realm >= min_realm
                    && e.min_realm <= level
                    && upgradeable(e.card_id)
            })
            .map(|(i, e)| {
                (
                    i,
                    realm_weights
                        .iter()
                        .find(|(r, _)| *r == e.min_realm)
                        .map(|(_, w)| *w)
                        .unwrap_or(0),
                )
            })
            .collect();
        self.pick_weighted(&idx)
            .map(|i| self.entries[i].card_id + 10_000)
    }

    /// Replace gift "other-career": cards from careers OTHER than the player's career
    /// (e.g. 触类旁通 6000010: 画师以外副职业的牌, min_realm >= 2).
    pub fn draw_gift_other_career(
        &mut self,
        player_career: Option<i64>,
        min_realm: i64,
        level: i64,
    ) -> Option<i64> {
        let idx: Vec<(usize, i64)> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                e.owner.is_none()
                    && e.career.is_some()
                    && e.career != player_career
                    && e.min_realm >= min_realm
                    && e.min_realm <= level
            })
            .map(|(i, _)| (i, 1))
            .collect();
        self.pick_weighted(&idx).map(|i| self.entries[i].card_id)
    }
}

impl CardPool {
    /// XianMo pool add: `count` extra copies of `card_id` enter the pool.
    /// Existing name groups are bumped; otherwise a fresh group is built
    /// from the card table (unknown cards fail closed).
    pub fn add_copies(
        &mut self,
        card_id: i64,
        count: i64,
        table: Option<&crate::cards::CardTable>,
    ) -> GlobalResult<()> {
        if count <= 0 || card_id <= 0 {
            return Ok(());
        }
        let base = crate::cards::base_id(card_id);
        if let Some(e) = self
            .entries
            .iter_mut()
            .find(|e| e.card_id == card_id || e.card_id == base)
        {
            e.remaining += count;
            return Ok(());
        }
        let Some(table) = table else {
            return Err(GlobalError::Unmodeled(format!(
                "pool add of unknown card {card_id} needs an attached card table"
            )));
        };
        let Some(info) = table.get(card_id).or_else(|| table.get(base)) else {
            return Err(GlobalError::Unmodeled(format!(
                "pool add of unknown card {card_id}"
            )));
        };
        self.entries.push(PoolEntry {
            name: info.name.clone(),
            card_id: base,
            sect: info.sect,
            career: info.career,
            min_realm: info.realm,
            remaining: count,
            owner: None,
        });
        Ok(())
    }

    /// Draw filtered by a caller predicate on card id (e.g. physique cards).
    pub fn draw_filtered(
        &mut self,
        sect: Option<i64>,
        career: Option<i64>,
        realm_max: i64,
        pred: impl Fn(i64) -> bool,
    ) -> Option<i64> {
        self.draw_matching(sect, career, realm_max, |e| pred(e.card_id))
    }

    /// A personal talent draw can cross realm boundaries, never the
    /// player's pool. Unrestricted events use the existing global template.
    pub(crate) fn draw_talent(
        &mut self,
        personal: Option<(i64, Option<i64>)>,
        pred: impl Fn(i64) -> bool,
    ) -> Option<i64> {
        self.draw_matching(None, None, crate::levels::LEVEL_HUA_SHEN, |e| {
            personal.is_none_or(|(sect, job)| e.belongs_to(sect, job)) && pred(e.card_id)
        })
    }

    fn draw_matching(
        &mut self,
        sect: Option<i64>,
        career: Option<i64>,
        realm_max: i64,
        pred: impl Fn(&PoolEntry) -> bool,
    ) -> Option<i64> {
        let candidates: Vec<usize> = self
            .candidates(sect, career, realm_max)
            .into_iter()
            .filter(|&i| pred(&self.entries[i]))
            .collect();
        if candidates.is_empty() {
            return None;
        }
        let total: i64 = candidates.iter().map(|&i| self.entries[i].remaining).sum();
        self.rng_state = splitmix64(self.rng_state);
        let mut pick = (self.rng_state % total.max(1) as u64) as i64;
        for &i in &candidates {
            pick -= self.entries[i].remaining;
            if pick < 0 {
                self.entries[i].remaining -= 1;
                return Some(self.entries[i].card_id);
            }
        }
        let last = *candidates.last().unwrap();
        self.entries[last].remaining -= 1;
        Some(self.entries[last].card_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool() -> CardPool {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../shared/data/original-card-configs.json");
        CardPool::from_card_configs(&path, 2_000_004, 42).unwrap()
    }

    #[test]
    fn pool_draws_deplete_and_stay_in_filter() {
        let mut p = pool();
        let before = p.remaining_total();
        let mut drawn = 0;
        for _ in 0..20 {
            if let Some(id) = p.draw(Some(2), None, 1) {
                drawn += 1;
                let e = p.entries.iter().find(|e| e.card_id == id).unwrap();
                assert_eq!(e.sect, Some(2));
            }
        }
        assert!(drawn > 0);
        assert_eq!(p.remaining_total(), before - drawn);
    }

    #[test]
    fn season_zero_template_is_pinned_and_season_ten_extends() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../shared/data/original-card-configs.json");
        let p0 = CardPool::from_card_configs(&path, 2_000_004, 42).unwrap();
        // The five transfer families have two faces but only 8+8+8+8+6 copies.
        assert_eq!(p0.entries.len(), 317);
        assert_eq!(p0.remaining_total(), 2412);
        let stock = p0.remaining_for_seat(2, Some(7));
        for (front, copies) in [(3, 8), (7, 8), (11, 8), (25, 8), (19, 6)] {
            assert_eq!(stock.get(&(11_000_000 + front)), Some(&copies));
            assert!(!stock.contains_key(&(11_000_001 + front)));
        }
        let p10 = CardPool::from_card_configs_for_season(&path, 2_000_004, 42, 10).unwrap();
        assert_eq!(p10.entries.len(), 354);
        assert_eq!(p10.remaining_total(), 2672);
        let p9 = CardPool::from_card_configs_for_season(&path, 2_000_004, 42, 9).unwrap();
        let has = |p: &CardPool, name: &str| p.entries.iter().any(|e| e.name == name);
        assert!(!has(&p0, "御灵心法") && !has(&p0, "飞燕灵剑"));
        assert!(has(&p9, "御灵心法") && !has(&p9, "飞燕灵剑"));
        assert!(!has(&p10, "御灵心法") && has(&p10, "飞燕灵剑"));
    }

    #[test]
    fn draws_are_deterministic_per_seed() {
        let mut a = pool();
        let mut b = pool();
        let da: Vec<_> = (0..10).map(|_| a.draw(Some(2), None, 5)).collect();
        let db: Vec<_> = (0..10).map(|_| b.draw(Some(2), None, 5)).collect();
        assert_eq!(da, db);
    }

    #[test]
    fn delete_by_upgraded_card_id_decrements_base_pool_entry() {
        let mut p = pool();
        let before = p
            .entries
            .iter()
            .find(|e| e.card_id == 4000001)
            .expect("base pool entry 4000001")
            .remaining;
        let total_before = p.remaining_total();
        p.delete_by_card_id(4010001, 2);
        let after = p
            .entries
            .iter()
            .find(|e| e.card_id == 4000001)
            .expect("base pool entry 4000001")
            .remaining;
        assert_eq!(after, (before - 2).max(0));
        assert_eq!(p.remaining_total(), total_before - (before - after));
    }
}
