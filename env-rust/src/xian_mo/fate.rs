//! `FateStrategyMing` pick effects for the 9 custom-tail rows
//! (`4004, 4007, 4008, 4009, 4012, 4014, 4015, 4016, 4017`) that
//! complete the 21/21 set. The shared foresee template and the miss
//! `+countParam` chance grant live in `actions.rs`
//! (`ensure_talent_candidates`) and `global_env/step.rs`
//! (`SelectTalent` miss arm, keyed on `FATE_MODELED_IDS`); this file
//! owns only the PICK half (`picked == otherParams[0]`):
//!
//! - `4004`: no pick draw; the per-round `+1` (`fire_round_start`)
//!   and the storage-cap pin to 1 (`effective_chance_cap` in
//!   `settle_round`) live outside this file.
//! - `4015`: `physique_cap_bonus += otherParams[1]` (recorded; there
//!   is no physique-cap consumer yet, mirroring 24001).
//! - The 7 filtered draws (`4007` current-realm cloud sword,
//!   `4008` 剑意, `4009` 防 sect, `4012` 生命, `4014` 五行 preferring
//!   the most-frequent grid element, `4016` 气势, `4017` 负面状态
//!   sect): `exp -= 1` and one trait draw, with predicates reused
//!   from `trait_draws::trait_matches` (2017/2020/2039/2026/2033/
//!   15012) and sect scope from `fate_sect_only`. Draws read
//!   `pool.entries` directly (uniform among entries via the round
//!   RNG), mirroring the trait-draw model; `4007` additionally
//!   requires `min_realm == new level`.
//!
//! Evidence: `XianMoStrategyConfig` otherParams + `localization.json`
//! `XianMoStrategyDesc_*` (Steam build 26776454). Server-side draw
//! distributions for these rows are unwitnessed by traces, so
//! weighting is recorded as a hypothesis (uniform, mirroring 15001).

use crate::global_env::{GlobalError, GlobalResult};

use super::*;

/// Fate draw sect scope (per the fate `localization.json` text, not
/// the trait row's): `4009`/`4017` say `门派牌` (sect-filtered);
/// every other fate draw says just `牌` (whole pool). This differs
/// from `trait_draws::trait_sect_only` for `4008`/`4016`
/// (whole-pool in fate, sect in the trait row) and `4017`
/// (sect in fate, whole in 15012), so it is kept separate.
fn fate_sect_only(fate: i64) -> bool {
    matches!(fate, 4009 | 4017)
}

/// Trait-draw id whose predicate this fate row reuses (see
/// `trait_draws::trait_matches`): each fate draw text names the same
/// trait as the corresponding ZhuJi / cooldown row.
fn fate_trait_id(fate: i64) -> Option<i64> {
    match fate {
        4007 => Some(2017),
        4008 => Some(2020),
        4009 => Some(2039),
        4012 => Some(2026),
        4016 => Some(2033),
        4017 => Some(15012),
        _ => None,
    }
}

/// Whether the breakthrough pick `picked` at `new_level` needs pool +
/// card-table infra for a fate draw (used for pre-mutation
/// validation in `global_env/step.rs`).
pub fn fate_pick_needs_infra(
    tables: &XianMoTables,
    state: &XianMoState,
    picked: i64,
    new_level: i64,
) -> bool {
    let _ = new_level;
    state.held().iter().any(|&id| {
        fate_trait_id(id).is_some()
            && tables
                .strategy(id)
                .and_then(|r| r.other_params.first().copied())
                == Some(picked)
    })
}

/// Apply the fate pick effect for a breakthrough that selected
/// `picked` reaching `new_level` (post-mutation helper called from
/// `global_env` `SelectTalent` after `level += 1`). Pool/table
/// presence is validated before any mutation (protocol.rs
/// error-path purity); the draw itself is best-effort (no pool
/// match → the `-1` exp is still paid, mirroring trait draws).
#[allow(clippy::too_many_arguments)]
pub fn apply_fate_pick_effects(
    tables: &XianMoTables,
    state: &mut XianMoState,
    picked: i64,
    new_level: i64,
    mut pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    hand: &mut Vec<i64>,
    grid: &[i64],
    exp: &mut i64,
    sect: i64,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<()> {
    let needs_draw = fate_pick_needs_infra(tables, state, picked, new_level);
    if needs_draw {
        if pool.is_none() {
            return Err(GlobalError::Unmodeled(
                "xianmo fate pick draw needs an attached card pool".into(),
            ));
        }
        if cards.is_none() {
            return Err(GlobalError::Unmodeled(
                "xianmo fate pick draw needs an attached card table".into(),
            ));
        }
    }
    if state.held().contains(&4015)
        && tables
            .strategy(4015)
            .and_then(|r| r.other_params.first().copied())
            == Some(picked)
    {
        let gain = tables
            .strategy(4015)
            .and_then(|r| r.other_params.get(1).copied())
            .unwrap_or(1);
        state.physique_cap_bonus += gain;
    }
    for id in state.held() {
        if id == 4014 {
            if tables
                .strategy(4014)
                .and_then(|r| r.other_params.first().copied())
                != Some(picked)
            {
                continue;
            }
            let table = cards.expect("fate pool/table validated");
            let pool = pool.as_deref_mut().expect("fate pool/table validated");
            *exp -= 1;
            let elem = super::trait_draws::most_frequent_wuxing_element(table, grid);
            if let Some(c) = super::trait_draws::draw_matching(
                pool,
                table,
                |i: &crate::cards::CardInfo| super::trait_draws::trait_matches(15004, i),
                None,
                false,
                elem,
                rng,
            ) {
                hand.push(c);
            }
            continue;
        }
        let Some(trait_id) = fate_trait_id(id) else {
            continue;
        };
        if tables
            .strategy(id)
            .and_then(|r| r.other_params.first().copied())
            != Some(picked)
        {
            continue;
        }
        let table = cards.expect("fate pool/table validated");
        let pool = pool.as_deref_mut().expect("fate pool/table validated");
        *exp -= 1;
        let sect_filter = if fate_sect_only(id) { Some(sect) } else { None };
        if id == 4007 {
            if let Some(c) = super::trait_draws::draw_matching_at_realm(
                pool,
                table,
                |i: &crate::cards::CardInfo| super::trait_draws::trait_matches(trait_id, i),
                sect_filter,
                new_level,
                rng,
            ) {
                hand.push(c);
            }
        } else if let Some(c) = super::trait_draws::draw_matching(
            pool,
            table,
            |i: &crate::cards::CardInfo| super::trait_draws::trait_matches(trait_id, i),
            sect_filter,
            false,
            None,
            rng,
        ) {
            hand.push(c);
        }
    }
    Ok(())
}

/// `23039` breakthrough grant: reaching ZhuJi/JinDan/YuanYing
/// (`new_level` in `2..=4`) pays `exp -= countParam` and draws
/// `countParam` cards of that realm (pool entries with
/// `min_realm == new_level`, uniform via the round RNG). Called
/// from `global_env` `SelectTalent` after `level += 1`; pool/table
/// presence is validated before any mutation. No-op without 23039
/// or outside `2..=4` (HuaShen at 5 pays nothing).
#[allow(clippy::too_many_arguments)]
pub fn apply_23039_breakthrough(
    tables: &XianMoTables,
    state: &XianMoState,
    new_level: i64,
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    hand: &mut Vec<i64>,
    exp: &mut i64,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<()> {
    if !state.held().contains(&23039) || !(2..=4).contains(&new_level) {
        return Ok(());
    }
    let count = tables
        .strategy(23039)
        .and_then(|r| r.count_param)
        .unwrap_or(2);
    if pool.is_none() {
        return Err(GlobalError::Unmodeled(
            "xianmo 23039 draw needs an attached card pool".into(),
        ));
    }
    if cards.is_none() {
        return Err(GlobalError::Unmodeled(
            "xianmo 23039 draw needs an attached card table".into(),
        ));
    }
    let pool = pool.expect("23039 pool validated");
    let table = cards.expect("23039 table validated");
    *exp -= count;
    for _ in 0..count.max(0) {
        let candidates: Vec<usize> = pool
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.remaining > 0 && e.min_realm == new_level && table.get(e.card_id).is_some())
            .map(|(i, _)| i)
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let pick = candidates[rng.below(candidates.len())];
        pool.entries[pick].remaining -= 1;
        hand.push(pool.entries[pick].card_id);
    }
    Ok(())
}
