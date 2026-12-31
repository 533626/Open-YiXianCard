//! Personal card catalog and two ordered piles of unlocked copies.
mod order;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::global_env::{splitmix64, GlobalError, GlobalResult};

/// `DeckCardCountItem.cs:29-31, 934` (build 27685464): initial pool reduction
/// for the three top Alchemist pills (`2000012` 洗髓丹 8-5=3, `2000014` 锻体玄丹
/// 6-3=3, `2000015` 悟道丹 6-3=3). Other pills keep the standard 8/6 copies.
const SPECIAL_INITIAL_REDUCE: [(i64, i64); 3] = [(2_000_012, 5), (2_000_014, 3), (2_000_015, 3)];

fn initial_copies(card_id: i64, is_huashen: bool) -> i64 {
    let base = if is_huashen { 6 } else { 8 };
    let reduce = SPECIAL_INITIAL_REDUCE
        .iter()
        .find_map(|&(id, dec)| (id == card_id).then_some(dec))
        .unwrap_or(0);
    (base - reduce).max(0)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoolEntry {
    pub name: std::sync::Arc<str>,
    pub card_id: i64,
    pub sect: Option<i64>,
    pub career: Option<i64>,
    pub min_realm: i64,
    pub remaining: i64,
    pub owner: Option<i64>,
}

impl PoolEntry {
    pub(crate) fn belongs_to(&self, sect: i64, career: Option<i64>) -> bool {
        self.owner.is_none() && (self.sect == Some(sect) || (career.is_some() && self.career == career))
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

/// A personal catalog with two piles. Call [`Self::unlock`] at setup, job
/// selection and breakthroughs. Once bound, draw arguments only filter stock.
/// Clone or serialize for exact replay. Reseed for an independent rollout.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardPool {
    /// Catalog including future unlocks. Once assigned, mutate stock through the pool methods.
    pub entries: Vec<PoolEntry>,
    rng_state: u64,
    order: order::Order,
    /// Immutable season-nine supply, shared independently of all drawn stock.
    pub(crate) wanxiang: Option<(i64, std::sync::Arc<Vec<PoolEntry>>)>,
    foreign_copies: BTreeMap<usize, i64>,
    pending_foreign_copies: i64,
    /// Opt-in fitted realm weighting (approximation, see above).
    pub fitted_weights: bool,
    /// Optional restriction for callers supplying a standalone catalog.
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
    pub fn from_entries(entries: Vec<PoolEntry>, seed: u64) -> Self {
        Self {
            entries,
            rng_state: seed ^ 0x51AB_C0DE,
            order: order::Order::default(),
            wanxiang: None,
            foreign_copies: BTreeMap::new(),
            pending_foreign_copies: 0,
            fitted_weights: false,
            exclude_realm: None,
        }
    }

    fn template(
        path: &std::path::Path,
        _character_id: i64,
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
            if row.hidden {
                continue;
            }
            // DeckCardCountItem.MergeTransferCardKey (build 27685464):
            // only the lower face contributes copies to a transfer family in all seasons.
            if row.subcategory.as_ref().is_some_and(|v| v.value == crate::cards::TRANSFER)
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
            let remaining = initial_copies(first.id, realms.contains(&5));
            entries.push(PoolEntry {
                name: std::sync::Arc::from(name),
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
    /// shared names, off-sect supply and indexed career copies intact.
    pub(crate) fn rotate_wanxiang(&mut self) -> GlobalResult<Vec<i64>> {
        let Some((sect, previous)) = &self.wanxiang else {
            return Err(GlobalError::Unmodeled("39001 needs the previous sect rotation".into()));
        };
        let absent = |card: &PoolEntry, pool: &[PoolEntry]| {
            card.sect == Some(*sect) && !pool.iter().any(|e| e.name == card.name)
        };
        let remove: Vec<_> = self.entries.iter().enumerate()
            .filter_map(|(i, e)| absent(e, previous).then_some(i)).collect();
        let restore: Vec<_> = previous.iter().filter(|e| absent(e, &self.entries)).cloned().collect();
        if remove.len() != 8 || restore.len() != 8
            || remove.iter().any(|i| self.foreign_copies.contains_key(i))
        {
            return Err(GlobalError::Unmodeled("39001 requires eight sect families per season".into()));
        }
        let mut issued: Vec<_> = restore.iter().map(|e| (e.min_realm, e.card_id)).collect();
        issued.sort_unstable();
        for (i, e) in remove.into_iter().zip(restore) {
            self.replace_family(i, e);
        }
        Ok(issued.into_iter().map(|(_, id)| id).collect())
    }

    /// Single-pile draw. Callers decide whether exhaustion allows a fallback.
    pub fn draw(&mut self, sect: Option<i64>, career: Option<i64>, realm_max: i64) -> Option<i64> {
        self.start_if_needed(sect, career, realm_max);
        if let Some(sect) = sect {
            if self.order.sect != sect {
                return None;
            }
            self.top(0, realm_max, career)
        } else if career.is_some() {
            self.top(1, realm_max, career)
        } else {
            self.mixed(realm_max)
        }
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
        for i in 0..self.entries.len() {
            let e = &self.entries[i];
            if e.min_realm == 5 && e.career.is_some_and(|c| c != career) {
                self.add_stock(i, added);
            }
        }
    }

    /// Talent 188 / 10188 / 20188 / 30188 (`副职兼修`, `FZJXCareers`):
    /// add a full fresh set of career `career_id`'s cards at `min_realm >= min_realm`
    /// into this seat's pool (respecting `SPECIAL_INITIAL_REDUCE`). Selecting the
    /// seat's own primary career adds a second set on top (HF `deckCardCount` 9..17);
    /// selecting a secondary career unlocks `min_realm..=current_level` now and
    /// queues higher realms for subsequent `unlock` breakthroughs.
    pub fn add_fzjx_career(&mut self, career_id: i64, min_realm: i64, current_level: i64) {
        for i in 0..self.entries.len() {
            let e = &self.entries[i];
            if e.sect.is_some() || e.career != Some(career_id) || e.min_realm < min_realm {
                continue;
            }
            let fresh = initial_copies(e.card_id, e.min_realm == 5);
            if fresh > 0 {
                self.add_fzjx_stock(i, fresh, current_level);
            }
        }
    }

    /// Replace-side pool cleanup: remove up to `count` accessible copies,
    /// preferring the exact physical grade when specified before other grades
    /// in the same family.
    pub fn delete_by_card_id(&mut self, card_id: i64, count: i64) {
        let target = crate::cards::base_id(card_id);
        let mut left = count;
        if card_id != target {
            for i in 0..self.entries.len() {
                if left <= 0 {
                    break;
                }
                if self.entries[i].card_id == card_id {
                    let before = self.entries[i].remaining;
                    self.remove_first(i, left);
                    left -= before - self.entries[i].remaining;
                }
            }
        }
        for i in 0..self.entries.len() {
            if left <= 0 {
                break;
            }
            if crate::cards::base_id(self.entries[i].card_id) == target {
                let before = self.entries[i].remaining;
                self.remove_first(i, left);
                left -= before - self.entries[i].remaining;
            }
        }
    }

    pub(crate) fn job_slot(&mut self, sect: i64, career: i64, level: i64) -> i64 {
        self.draw_natural_career(career, level)
            .or_else(|| self.draw(Some(sect), None, level))
            .unwrap_or(-1)
    }

    pub fn draw_natural_career(&mut self, career: i64, realm_max: i64) -> Option<i64> {
        self.start_if_needed(None, Some(career), realm_max);
        self.top(1, realm_max, None)
    }

    /// A failed ordinary draw fills one slot with Deviation Syndrome.
    pub(crate) fn ordinary(&mut self, sect: i64, career: Option<i64>, level: i64) -> i64 {
        self.draw_any(sect, career, level).unwrap_or(-1)
    }

    pub(crate) fn draw_current_realm(
        &mut self, sect: i64, career: Option<i64>, realm: i64,
    ) -> Option<i64> {
        self.start_if_needed(Some(sect), career, realm);
        self.mixed_at_realm(realm)
    }

    /// Ordinary card-exchange draw (with first-exchange & low-realm redraw).
    pub(crate) fn exchange_ordinary(
        &mut self,
        sect: i64,
        career: Option<i64>,
        level: i64,
        first_exchange: bool,
    ) -> i64 {
        self.start_if_needed(Some(sect), career, level);
        self.mixed_exchange(level, first_exchange).unwrap_or(-1)
    }

    pub fn draw_any(&mut self, sect: i64, career: Option<i64>, realm_max: i64) -> Option<i64> {
        self.start_if_needed(Some(sect), career, realm_max);
        self.mixed(realm_max)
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
        for (i, e) in self.entries.iter().enumerate() {
            let stock = if let Some(&n) = self.foreign_copies.get(&i) {
                n.min(e.remaining)
            } else if e.belongs_to(sect, career) {
                e.remaining
            } else {
                continue;
            };
            // The public ledger groups grades; a physical draw keeps its grade.
            *out.entry(crate::cards::base_id(e.card_id)).or_default() += stock;
        }
        out
    }

    /// Allocation-free sorted `(base_id, remaining)` ledger for fast JSON serialization.
    pub fn remaining_for_seat_sorted(
        &self,
        sect: i64,
        career: Option<i64>,
        out: &mut Vec<(i64, i64)>,
    ) {
        out.clear();
        for (i, e) in self.entries.iter().enumerate() {
            let stock = if let Some(&n) = self.foreign_copies.get(&i) {
                n.min(e.remaining)
            } else if e.belongs_to(sect, career) {
                e.remaining
            } else {
                continue;
            };
            out.push((crate::cards::base_id(e.card_id), stock));
        }
        out.sort_unstable_by_key(|&(id, _)| id);
        let mut write = 0usize;
        for read in 0..out.len() {
            let (id, stock) = out[read];
            if write > 0 && out[write - 1].0 == id {
                out[write - 1].1 += stock;
            } else {
                out[write] = (id, stock);
                write += 1;
            }
        }
        out.truncate(write);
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
        self.add_card_copies(card_id, count, table, crate::cards::base_id(card_id))
    }

    // 奇招之卷 can inject a three-star card (4020119). Keep a separate
    // physical entry so it can coexist with one-star copies from NPC 40.
    pub(crate) fn add_scroll_copies(
        &mut self,
        card_id: i64,
        count: i64,
        table: Option<&crate::cards::CardTable>,
    ) -> GlobalResult<()> {
        self.add_card_copies(card_id, count, table, card_id)
    }

    fn add_card_copies(
        &mut self,
        card_id: i64,
        count: i64,
        table: Option<&crate::cards::CardTable>,
        stock_id: i64,
    ) -> GlobalResult<()> {
        if count <= 0 || card_id <= 0 {
            return Ok(());
        }
        if let Some(i) = self.entries.iter().position(|e| e.card_id == stock_id) {
            self.add_stock(i, count);
            return Ok(());
        }
        let Some(table) = table else {
            return Err(GlobalError::Unmodeled(format!(
                "pool add of unknown card {card_id} needs an attached card table"
            )));
        };
        let Some(info) = table.get(card_id).or_else(|| table.get(stock_id)) else {
            return Err(GlobalError::Unmodeled(format!(
                "pool add of unknown card {card_id}"
            )));
        };
        self.entries.push(PoolEntry {
            name: std::sync::Arc::from(info.name.as_str()),
            card_id: stock_id,
            sect: info.sect,
            career: info.career,
            min_realm: info.realm,
            remaining: 0,
            owner: None,
        });
        self.add_stock(self.entries.len() - 1, count);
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
        self.draw_matching(None, |e| {
            e.min_realm <= realm_max
                && (sect.is_none() || e.sect == sect)
                && (career.is_none() || (e.career == career && e.sect == sect))
                && pred(e.card_id)
        })
    }

    /// A personal talent draw can cross realm boundaries, never the
    /// player's pool. Unrestricted events use the existing global template.
    pub(crate) fn draw_talent(
        &mut self,
        personal: Option<(i64, Option<i64>)>,
        pred: impl Fn(i64) -> bool,
    ) -> Option<i64> {
        self.draw_matching(None, |e| {
            e.min_realm <= crate::levels::LEVEL_HUA_SHEN
                && personal.is_none_or(|(sect, job)| e.belongs_to(sect, job))
                && pred(e.card_id)
        })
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
        assert_eq!(p0.entries.len(), 312);
        assert_eq!(p0.remaining_total(), 2381);
        let stock = p0.remaining_for_seat(2, Some(7));
        for (front, copies) in [(3, 8), (7, 8), (11, 8), (25, 8), (19, 6)] {
            assert_eq!(stock.get(&(11_000_000 + front)), Some(&copies));
            assert!(!stock.contains_key(&(11_000_001 + front)));
        }
        // DeckCardCountItem.cs SPECIAL_INITIAL_REDUCE: 2000012/2000014/2000015 = 3; 2000006/2000009 = 8.
        let alch = p0.remaining_for_seat(2, Some(1));
        for (id, copies) in [(2_000_012, 3), (2_000_014, 3), (2_000_015, 3), (2_000_006, 8), (2_000_009, 8)] {
            assert_eq!(alch.get(&id), Some(&copies), "alchemist pill {id}");
        }
        let p10 = CardPool::from_card_configs_for_season(&path, 2_000_004, 42, 10).unwrap();
        assert_eq!(p10.entries.len(), 344);
        assert_eq!(p10.remaining_total(), 2603);
        let longyao = CardPool::from_card_configs_for_season(&path, 1_000_003, 42, 10).unwrap();
        assert!(!longyao.entries.iter().any(|e| e.card_id == 1_000_093));
        let qiwangyou = CardPool::from_card_configs_for_season(&path, 3_000_006, 42, 10).unwrap();
        assert!(!qiwangyou.entries.iter().any(|e| e.card_id == 7_000_106));
        let stock10 = p10.remaining_for_seat(2, Some(7));
        for (front, copies) in [(3, 8), (7, 8), (11, 8), (25, 8), (19, 6)] {
            assert_eq!(stock10.get(&(11_000_000 + front)), Some(&copies));
            assert!(!stock10.contains_key(&(11_000_001 + front)));
        }
        let p9 = CardPool::from_card_configs_for_season(&path, 2_000_004, 42, 9).unwrap();
        let has = |p: &CardPool, name: &str| p.entries.iter().any(|e| e.name.as_ref() == name);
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

    #[test]
    fn prop_multigrade_scroll_pool_preserves_ledger_conservation_and_grade_preference() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../shared/data/original-card-configs.json");
        let table = crate::cards::CardTable::load(&path).unwrap();
        let mut seed = 0xCA4D_9001_0008u64;
        let mut next = || {
            seed = splitmix64(seed);
            seed
        };

        for trial in 0..80 {
            let mut p = CardPool::from_card_configs_for_season(&path, 2_000_004, next(), 10)
                .unwrap();
            let career = Some((trial % 7) as i64 + 1);
            let mut level = 1i64;
            p.unlock(2, career, level);

            let check_ledger = |pool: &CardPool, career: Option<i64>| {
                let ledger = pool.remaining_for_seat(2, career);
                // Invariant 1: public ledger keys are always base IDs (never 4020119).
                assert!(
                    ledger.keys().all(|&k| k == crate::cards::base_id(k)),
                    "trial {trial}: non-base key in remaining_for_seat"
                );
                // Invariant 2: ledger value equals exact sum of accessible copies across grades.
                let mut expected: BTreeMap<i64, i64> = BTreeMap::new();
                for (i, e) in pool.entries.iter().enumerate() {
                    let stock = if let Some(&n) = pool.foreign_copies.get(&i) {
                        n.min(e.remaining)
                    } else if e.belongs_to(2, career) {
                        e.remaining
                    } else {
                        continue;
                    };
                    *expected.entry(crate::cards::base_id(e.card_id)).or_default() += stock;
                }
                assert_eq!(ledger, expected, "trial {trial}: ledger drift");
            };

            check_ledger(&p, career);
            for _step in 0..24 {
                match next() % 6 {
                    0 => {
                        level = (level + 1).min(5);
                        p.unlock(2, career, level);
                    }
                    1 => {
                        let k = (next() % 4) as i64 + 1;
                        let before = p.remaining_for_seat(2, career).get(&4_000_119).copied().unwrap_or(0);
                        p.add_scroll_copies(4_020_119, k, Some(&table)).unwrap();
                        let after = p.remaining_for_seat(2, career)[&4_000_119];
                        assert_eq!(after, before + k);
                    }
                    2 => {
                        let k = (next() % 3) as i64 + 1;
                        let before = p.remaining_for_seat(2, career).get(&4_000_119).copied().unwrap_or(0);
                        p.add_copies(4_000_119, k, Some(&table)).unwrap();
                        let after = p.remaining_for_seat(2, career)[&4_000_119];
                        assert_eq!(after, before + k);
                    }
                    3 => {
                        let target = if next() % 2 == 0 { 4_020_119 } else { 4_000_119 };
                        let has_exact = p.entries.iter().any(|e| {
                            e.card_id == target && e.remaining > 0 && e.min_realm <= level
                        });
                        let before = p.remaining_for_seat(2, career).get(&4_000_119).copied().unwrap_or(0);
                        if let Some(drawn) = p.draw_by_card_id(target, level) {
                            let after = p.remaining_for_seat(2, career)[&4_000_119];
                            assert_eq!(after, before - 1);
                            if has_exact {
                                assert_eq!(drawn, target, "trial {trial}: exact grade draw preference");
                            }
                        }
                    }
                    4 => {
                        let before_1 = p.entries.iter().find(|e| e.card_id == 4_000_119).map(|e| e.remaining).unwrap_or(0);
                        let before_3 = p.entries.iter().find(|e| e.card_id == 4_020_119).map(|e| e.remaining).unwrap_or(0);
                        if level == 5 && before_1 > 0 && before_3 > 0 {
                            p.delete_by_card_id(4_020_119, 1);
                            let after_1 = p.entries.iter().find(|e| e.card_id == 4_000_119).map(|e| e.remaining).unwrap_or(0);
                            let after_3 = p.entries.iter().find(|e| e.card_id == 4_020_119).map(|e| e.remaining).unwrap_or(0);
                            assert_eq!((after_1, after_3), (before_1, before_3 - 1));
                        } else {
                            p.delete_by_card_id(4_000_119, (next() % 3) as i64 + 1);
                        }
                    }
                    _ => {
                        let before_total = p.remaining_for_seat(2, career).values().sum::<i64>();
                        if let Some(drawn) = p.draw_any(2, career, level) {
                            let after_total = p.remaining_for_seat(2, career).values().sum::<i64>();
                            assert_eq!(after_total, before_total - 1, "drawn {drawn}");
                        }
                    }
                }
                check_ledger(&p, career);
            }
        }
    }

    #[test]
    fn prop_remove_family_seals_both_transfer_faces_and_preserves_unrelated_stock() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../shared/data/original-card-configs.json");
        let table = crate::cards::CardTable::load(&path).unwrap();
        let pairs = [
            (11_000_003, 11_000_004),
            (11_000_007, 11_000_008),
            (11_000_011, 11_000_012),
            (11_000_019, 11_000_020),
            (11_000_025, 11_000_026),
        ];
        let mut seed = 0x5EA1_1100_0009u64;
        let mut next = || {
            seed = splitmix64(seed);
            seed
        };

        for trial in 0..40 {
            let mut p =
                CardPool::from_card_configs_for_season(&path, 2_000_004, next(), 10).unwrap();
            p.unlock(2, Some(7), 5);
            let (front, reverse) = pairs[trial % pairs.len()];
            // Optionally inject extra copies of the reverse face and higher-star scroll face.
            if (trial & 1) != 0 {
                p.add_copies(reverse, (next() % 3) as i64 + 1, Some(&table)).unwrap();
            }
            if (trial & 2) != 0 {
                p.add_scroll_copies(reverse + 20_000, 2, Some(&table)).unwrap();
            }
            let before = p.remaining_for_seat(2, Some(7));
            let query_base = if (trial & 4) != 0 { reverse } else { front };
            let query_star = ((next() % 3) as i64) * 10_000;
            p.remove_family(query_base + query_star, Some(&table));
            let after = p.remaining_for_seat(2, Some(7));

            assert_eq!(after.get(&front).copied().unwrap_or(0), 0);
            assert_eq!(after.get(&reverse).copied().unwrap_or(0), 0);
            for (&k, &v) in &before {
                if k != front && k != reverse {
                    assert_eq!(
                        after.get(&k).copied().unwrap_or(0),
                        v,
                        "trial {trial}: unrelated family {k} changed on remove_family"
                    );
                }
            }
        }
    }
}
