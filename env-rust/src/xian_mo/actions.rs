use std::collections::BTreeMap;

use crate::global_env::{GlobalError, GlobalResult};

use super::round::grant_one_get_many;
use super::*;

/// Outcome of applying a XianMo selection, for the caller's books.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XianMoSelectOutcome {
    Strategy {
        id: i64,
    },
    /// Plain (post-suanNi) skip: `+skipChance` replace chances.
    PlainSkip {
        skip_id: i64,
        chance_gain: i64,
    },
    /// First skip: suanNi offer replaces the entry; the 3-choice defaults
    /// to `pendings[0]` at the next round start (12/12 P3; the choice was
    /// never exercised on the wire, so no choice action is offered).
    SuanNiSkip {
        skip_id: i64,
        chance_gain: i64,
        offer: Vec<i64>,
    },
}

/// Whether `pool`/`cards` can serve a `add_copies(card_id, …)` without
/// mutating it: mirrors `CardPool::add_copies` accept rules (existing
/// name group, or a `CardTable` row for the card/base). Used to pre-
/// validate `MultiAddCardPool` multi-card adds so a late unknown card
/// cannot leave earlier cards already bumped.
fn pool_can_add(
    pool: &crate::card_pool::CardPool,
    cards: Option<&crate::cards::CardTable>,
    card_id: i64,
) -> bool {
    if card_id <= 0 {
        return true;
    }
    let base = crate::cards::base_id(card_id);
    if pool
        .entries
        .iter()
        .any(|e| e.card_id == card_id || e.card_id == base)
    {
        return true;
    }
    match cards {
        Some(table) => table.contains(card_id) || table.contains(base),
        None => false,
    }
}

/// Pre-validate every `card_id` in `card_ids` for a pool add. Callers run
/// this (and the `pool.is_none()` check) before any `add_copies`, keeping
/// multi-card `MultiAddCardPool` selects atomic.
pub(crate) fn validate_pool_adds(
    pool: Option<&crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    card_ids: &[i64],
) -> GlobalResult<()> {
    let Some(pool) = pool else {
        return Err(GlobalError::Unmodeled(
            "xianmo pool add needs an attached card pool".into(),
        ));
    };
    for &card in card_ids {
        if !pool_can_add(pool, cards, card) {
            return Err(GlobalError::Unmodeled(format!(
                "pool add of unknown card {card}"
            )));
        }
    }
    Ok(())
}

/// DaoYun foresee (`道韵预感必然包含【{otherParams[0]}】和【{otherParams[1]}】`,
/// all 21 rows `4019..=4039`): keep the draw option and reserve the last
/// slots for the guaranteed cards, up to the five slots in the client.
pub fn ensure_daoyun_candidates(
    candidates: &mut Vec<i64>,
    held: &[i64],
    tables: &XianMoTables,
) {
    let mut mandatory = foreseen_daoyun(held, tables);
    if mandatory.is_empty() {
        return;
    }
    candidates.truncate(5);
    let pinned = usize::from(candidates.contains(&27));
    mandatory.truncate(5 - pinned);
    if mandatory.iter().all(|c| candidates.contains(c)) {
        return;
    }
    let free = candidates.len().saturating_sub(mandatory.len() + pinned);
    candidates.retain(|c| *c != 27 && !mandatory.contains(c));
    candidates.truncate(free);
    if pinned > 0 {
        candidates.insert(0, 27);
    }
    candidates.extend(mandatory);
}

/// The two card IDs guaranteed by each selected 道韵预感, in selection order.
pub(crate) fn foreseen_daoyun(held: &[i64], tables: &XianMoTables) -> Vec<i64> {
    let mut mandatory: Vec<i64> = Vec::new();
    for &id in held {
        if let Some(row) = tables.strategy(id) {
            if row.category == "DaoYun" {
                for &c in row.other_params.iter().take(2) {
                    if !mandatory.contains(&c) {
                        mandatory.push(c);
                    }
                }
            }
        }
    }
    mandatory
}

/// Breakthrough talent foresee (evidenced across 2,183 S10 ranked games +
/// Build 27685464 live practice):
/// - Every held modeled `FateStrategyMing` guarantees its tiered talent
///   `(level_to - 2) * 10_000 + other_params[0]` at every breakthrough
///   `level_to` (`2..=5`), even if earlier tiers were already picked.
/// - Every held `MingTuGongMing` (`27001..=27024`) still active
///   (`counters[id] < count_param`) guarantees the character-native talent
///   from `other_params` whose breakthrough realm equals `level_to` (skipping
///   realms absent from partial lists like `27006`/`27008`/`27014`/`27023`,
///   and expanding `27005` sword-effect parents `93..=96` into their
///   `SelectTalentReq` child IDs).
///
/// Existing candidates keep their order; injected entries replace trailing
/// non-mandatory slots so offer size is preserved (plus extra sword children).
pub fn ensure_talent_candidates(
    candidates: &mut Vec<i64>,
    held: &[i64],
    talents_held: &[i64],
    tables: &XianMoTables,
    counters: &BTreeMap<i64, i64>,
    level_to: i64,
    offers: Option<&crate::offers::TalentPools>,
) {
    let native = offers.and_then(|pools| {
        candidates.iter().copied()
            .find(|&id| pools.character_talent_realm(id) == Some(level_to))
    });
    ensure_talent_candidates_with_resonance(
        candidates, held, talents_held, tables, counters, level_to, offers, None, native,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn ensure_talent_candidates_with_resonance(
    candidates: &mut Vec<i64>,
    held: &[i64],
    talents_held: &[i64],
    tables: &XianMoTables,
    counters: &BTreeMap<i64, i64>,
    level_to: i64,
    offers: Option<&crate::offers::TalentPools>,
    resonance: Option<i64>,
    native: Option<i64>,
) {
    let tier_prefix = (level_to - 2).max(0) * 10_000;
    let mut mandatory_slots: Vec<Vec<i64>> = Vec::new();
    for &id in held {
        let Some(row) = tables.strategy(id) else {
            continue;
        };
        match row.category.as_str() {
            "FateStrategyMing" => {
                if !FATE_MODELED_IDS.contains(&id) {
                    continue;
                }
                let Some(&base) = row.other_params.first() else {
                    continue;
                };
                let tiered = tier_prefix + base;
                if !mandatory_slots.iter().any(|g| g.contains(&tiered)) {
                    mandatory_slots.push(vec![tiered]);
                }
            }
            "MingTuGongMing" => {
                let limit = row.count_param.unwrap_or(0);
                let used = counters.get(&id).copied().unwrap_or(0);
                if used >= limit {
                    continue;
                }
                let holds_base = |t: i64| talents_held.iter().any(|&h| h == t || h % 10_000 == t);
                let matched = offers
                    .and_then(|pools| {
                        row.other_params
                            .iter()
                            .copied()
                            .find(|&t| pools.character_talent_realm(t) == Some(level_to))
                    })
                    .or_else(|| {
                        if offers.is_some() {
                            return None;
                        }
                        // The partial rows omit realms, not just used talents.
                        let realms: &[i64] = match id {
                            27006 => &[2, 5],
                            27008 => &[3, 4, 5],
                            27014 => &[4, 5],
                            27023 => &[2, 3, 4],
                            _ => &[2, 3, 4, 5],
                        };
                        let slot = realms.iter().position(|&r| r == level_to)?;
                        row.other_params.get(slot).copied()
                    });
                let Some(t) = matched.filter(|&t| !holds_base(t)) else {
                    continue;
                };
                let sword = crate::offers::sword_effects(t);
                let group = if sword.is_empty() { vec![t] } else { sword.to_vec() };
                if !mandatory_slots.iter().any(|g| g == &group) {
                    mandatory_slots.push(group);
                }
            }
            _ => {}
        }
    }
    if let Some(talent) = resonance {
        mandatory_slots.push(vec![talent]);
    }
    // The native slot can move when a saved offer was reordered. A sword
    // parent consumes one slot even though all its variants are selectable.
    let build_from_empty = candidates.is_empty();
    for group in &mandatory_slots {
        if !group.iter().any(|t| candidates.contains(t)) {
            if let Some(index) = candidates.iter().rposition(|c| {
                Some(*c) != native
                    && !mandatory_slots.iter().any(|other| other.contains(c))
                    && !crate::offers::sword_effects(c % 10_000).contains(c)
            }) {
                candidates.remove(index);
            } else if !build_from_empty {
                // All current slots are protected. Do not push the native
                // talent out or grow the offer by another ordinary slot.
                continue;
            }
        }
        for &talent in group {
            if !candidates.contains(&talent) {
                candidates.push(talent);
            }
        }
    }
}

/// Apply a pending-round selection by choice index. Pure state mechanics
/// plus the select-time effects with wire evidence (pool additions,
/// due or overdue `AddCardPool` and `GetCardOnRound` grants,
/// `GetCardInstant` immediate grant + cultivation cost, `GetManyCardsOnRound`
/// realm grants, `2037` select cost); everything else fails closed here or
/// at its fire point (see `fire_round_start`).
pub fn apply_select(
    tables: &XianMoTables,
    state: &mut XianMoState,
    round: u32,
    choice_index: usize,
    mut pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    hand: &mut Vec<i64>,
    grid: &[i64],
    chance: &mut i64,
    life: &mut i64,
    extra_max_hp: &mut i64,
    exp: &mut i64,
    level: i64,
    career: Option<i64>,
) -> GlobalResult<XianMoSelectOutcome> {
    let entry = state.pending_round(round).ok_or_else(|| {
        GlobalError::IllegalAction(format!("no pending xianmo offer at round {round}"))
    })?;
    if entry.id != round as i64 {
        return Err(GlobalError::IllegalAction(format!(
            "xianmo offer round {} != current round {round}",
            entry.id
        )));
    }
    let suan_ni_selection = state
        .suan_ni
        .as_ref()
        .is_some_and(|suan| suan.id == entry.id);
    let picked = *entry.pendings.get(choice_index).ok_or_else(|| {
        GlobalError::IllegalAction(format!(
            "xianmo choice {choice_index} out of range ({} pendings)",
            entry.pendings.len()
        ))
    })?;
    if is_skip_strategy(picked) {
        return apply_skip(tables, state, round, picked, chance);
    }
    let row = tables.strategy(picked).ok_or_else(|| {
        GlobalError::Unmodeled(format!("xianmo strategy {picked} has no config row"))
    })?;
    if picked == 39001 && round == 1 && !suan_ni_selection && !state.wanxiang_rotated {
        let p = pool.as_deref_mut().ok_or_else(|| {
            GlobalError::Unmodeled("39001 needs an attached personal pool".into())
        })?;
        state.temp_arr_datas.insert(picked, p.rotate_wanxiang()?);
        state.wanxiang_rotated = true;
    } else if picked != 34001 || !state.transformed_34001 {
        check_selectable(tables, row)?;
    }
    let due_7045 = picked == 7045 && row.effect_round == Some(round);
    if due_7045 && state.pending_card_pick.is_some() {
        return Err(GlobalError::IllegalAction("7045 cannot overwrite a pending card pick".into()));
    }
    // Pool add first: every fallible step below runs before any state
    // mutation, so error paths never partially apply (protocol.rs).
    if row.category == "AddCardPool" {
        let card = row.other_params.first().copied().unwrap_or(0);
        let count = row.count_param.unwrap_or(0);
        let Some(pool) = pool.as_deref_mut() else {
            return Err(GlobalError::Unmodeled(
                "xianmo pool add needs an attached card pool".into(),
            ));
        };
        pool.add_copies(card, count, cards)?;
    }
    if row.category == "GetRongHuiCardOnRound" && row.effect_round == Some(round) {
        super::round::grant_ronghui_cards(row, pool.as_deref_mut(), cards, hand, exp)?;
    }
    if picked == 23085 {
        let card = row.other_params.first().copied().unwrap_or(0);
        let count = row.count_param.unwrap_or(0);
        let Some(pool) = pool.as_deref_mut() else {
            return Err(GlobalError::Unmodeled(
                "xianmo pool add needs an attached card pool".into(),
            ));
        };
        pool.add_copies(card, count, cards)?;
    }
    if picked == 16002 && pool.is_none() {
        return Err(GlobalError::Unmodeled(
            "xianmo 16002 pool add needs an attached card pool".into(),
        ));
    }
    if row.category == "MultiAddCardPool" {
        let count = row.count_param.unwrap_or(0);
        validate_pool_adds(pool.as_deref(), cards, &row.other_params)?;
        let pool = pool.as_deref_mut().expect("MultiAdd pool validated");
        for &card in &row.other_params {
            pool.add_copies(card, count, cards)?;
        }
    }
    if row.category == "JiCard" && row.effect_round.is_none() {
        return Err(GlobalError::Unmodeled(format!(
            "JiCard {picked} without effectRound"
        )));
    }
    if row.category == "JiCard"
        && tables
            .desc(picked)
            .map(|d| d.contains("牌池加入8张"))
            .unwrap_or(false)
    {
        let card = row.other_params.first().copied().unwrap_or(0);
        validate_pool_adds(pool.as_deref(), cards, &[card])?;
        let pool = pool.as_deref_mut().expect("JiCard pool validated");
        pool.add_copies(card, 8, cards)?;
    }
    if row.category == "GetManyCardsOnRound" {
        let Some(table) = cards else {
            return Err(GlobalError::Unmodeled(
                "xianmo GetManyCardsOnRound grant needs an attached card table".into(),
            ));
        };
        for &cid in &row.other_params {
            if table.get(cid).is_none() {
                return Err(GlobalError::Unmodeled(format!(
                    "xianmo GetMany grant card {cid} unknown"
                )));
            }
        }
    }
    if picked == 5001 {
        super::picker::open_lianqi_pick(state, cards, exp)?;
    }
    let entry = state
        .pending_round_mut(round)
        .expect("pending offer reborrow");
    entry.selected = picked;
    state.remaining_refresh_count = 0;
    state.temp_datas.insert(picked, 0);
    if picked == 30005 {
        state.temp_arr_datas.insert(picked, vec![0]);
    }
    if let Some((add, floor)) = tables.landing_life_floor(picked) {
        *life = (*life + add).max(floor);
    } else if let Some(amount) = tables.landing_life_grant(picked) {
        *life += amount;
    }
    if picked == 7135 {
        *extra_max_hp += row.other_params.first().copied().unwrap_or(0);
    }
    if picked == 4041 {
        if let Some(&cost) = row.other_params.get(1) {
            *chance = (*chance - cost).max(0);
        }
    }
    if picked == 4044 {
        let gain = row.other_params.get(1).copied().unwrap_or(3);
        *chance += gain;
    }
    *chance += tables.effective_add_replace_chance(picked);
    if picked == 27005 {
        hand.push(19);
    }
    match row.category.as_str() {
        "ActiveCountable" => {
            state.counters.insert(picked, 0);
        }
        "GetRongHuiCardOnRound" => {
            state.counters.insert(picked, i64::from(row.effect_round == Some(round)));
        }
        "GetCardOnRound" | "AddCardPool" => {
            super::round::settle_selected_cards(state, row, round, pool.as_deref_mut(), hand, grid, exp);
        }
        "JiCard" => {
            state
                .counters
                .insert(picked, row.effect_round.unwrap_or(0) as i64);
        }
        "ActiveCoolDown" if picked == 7044 => {
            state.counters.insert(picked, i64::from(row.effect_round.unwrap_or(11)));
        }
        "SwitchEffect" | "FuMo" if row.effect_round.is_some_and(|due| round >= due) => {
            state.counters.insert(picked, 0);
        }
        _ => {}
    }
    if picked == 2037 {
        *exp -= 1;
    }
    if picked == 24002 && level >= 3 {
        let gain = row.other_params.first().copied().unwrap_or(6);
        *chance += gain;
        state.chance_cap_delta += gain;
        state.temp_datas.insert(picked, 1);
    }
    if picked == 4045 {
        state.daoyun_4045_remaining = row.other_params.first().copied().unwrap_or(2);
    }
    if picked == 23076 && round % 2 == 1 {
        *chance += 4;
        *extra_max_hp += 2;
        *exp += 2;
        state.bonus23076_round = round;
    }
    if picked == 7044
        && level >= 5
        && state.temp_datas.get(&7044) != Some(&1)
    {
        let card = row.other_params.first().copied().unwrap_or(216);
        *exp -= 2;
        hand.push(card);
        hand.push(card);
        state.temp_datas.insert(picked, 1);
    }
    if picked == 8006 {
        *exp -= 1;
        let mut rng = crate::offers::OfferRng::new(
            (round as u64).wrapping_mul(0x9E37_79B9)
                ^ (picked as u64).wrapping_mul(0x85EB_CA6B)
                ^ (level as u64),
        );
        let base = 430 + rng.below(5) as i64;
        hand.push(base);
        state.pet8006_base = base;
        state.pet8006_round = round;
    }
    if due_7045 {
        super::picker::open_7045_pick(state, exp)?;
    }
    super::use_effects::apply_normal_landing(
        tables, state, picked, pool, chance, extra_max_hp, level, career,
    );
    if row.category.as_str() == "GetCardInstant" {
        let count = row.count_param.unwrap_or(0);
        let card = if is_dream_instant(tables, picked) {
            dream_grant_card(row, level, cards)
        } else {
            row.other_params.first().copied().unwrap_or(0)
        };
        for _ in 0..count.max(0) {
            hand.push(card);
        }
        *exp -= count.max(0);
    }
    if crate::xian_mo::picker::is_1900_id(picked) {
        crate::xian_mo::picker::open_static_pick(state, picked, vec![282, 283, 284, 285]);
    }
    if row.category == "GetManyCardsOnRound" {
        grant_one_get_many(state, row, level, cards, hand, exp)?;
    }
    if suan_ni_selection {
        state.suan_ni_explicit = true;
    }
    Ok(XianMoSelectOutcome::Strategy { id: picked })
}

/// Select-time gate: strategies whose match effects fire at unknown points
/// fail closed here; hooked ones (effectRound / daoyun / talent / fixture)
/// are allowed and fail at their fire point if unmodeled.
pub(crate) fn check_selectable(tables: &XianMoTables, row: &XianMoStrategy) -> GlobalResult<()> {
    if UNMODELED_MATCH_EFFECT_STRATEGIES.contains(&row.id) {
        return Err(GlobalError::Unmodeled(format!(
            "xianmo strategy {} match effects are unmodeled",
            row.id
        )));
    }
    if PICKER_EFFEFFECT_IDS.contains(&row.id) || matches!(
        row.id,
        2011 | 2037 | 2014 | 24002 | 2008 | 2009 | 2010 | 24003 | 25005 | 25006 | 25011
            | 16002 | 23039 | 23049 | 8006 | 4045 | 29001
            | 23085 | 23054 | 23059 | 23075 | 23076 | 23086 | 7108 | 7107 | 7086 | 7137
            | 23037 | 23053 | 7014 | 4042 | 24011 | 25013 | 4043
            | 19001 | 19002 | 19003 | 19004
            | 23043
            | 23040 | 23041 | 23044 | 23046 | 23048 | 23051 | 23060 | 23068 | 23077 | 23078
            | 30007 | 33006
            | 23087 | 30002 | 30006 | 30008 | 30009 | 30011 | 30012 | 30013 | 30016 | 30019
            | 30020 | 30021 | 30022 | 30024 | 30027 | 31049 | 37002 | 38001 | 36001 | 36002
            // XianMoStrategyDesc_36004 gates the reset on active use in round 14.
            | 36003 | 36004 | 37001 | 39002
    ) {
        return Ok(());
    }
    if matches!(row.category.as_str(), "Switch" | "SwitchEffect") {
        return Ok(());
    }
    if row.category == "FuMo" {
        return Ok(());
    }
    if row.category == "ActiveCountable" {
        // XianMoStrategyDesc_40001..40020 and SelectedXianMoStrategyItem:
        // the card menu opens on use (picker.rs samples 2 special + 2 normal).
        if row.npc == 40 && (40001..=40020).contains(&row.id)
            && !row.is_battle_effect && row.effect_round.is_none() && row.count_param == Some(1)
        {
            return Ok(());
        }
        if matches!(
            row.id,
            2001 | 7119 | 18002 | 18001 | 18003 | 18004 | 22001 | 24010 | 2004 | 15021
                | 24009
                | 22002
                | 22003
                | 2002
                | 2012
                | 2016
                | 2036
                | 7062
                | 7070
                | 15014
                | 15020
                | 15025
                | 15026
                | 16013
                | 16018
                | 16021
                | 16025
                | 23067
                | 24001
                | 24005
                | 24007
                | 24012
                | 25004
                | 25007
                | 25009
                | 25010
                | 25014
                | 2017
                | 2018
                | 2019
                | 2020
                | 2021
                | 2022
                | 2023
                | 2024
                | 2025
                | 2026
                | 2027
                | 2028
                | 2029
                | 2030
                | 2031
                | 2032
                | 2033
                | 2034
                | 2035
                | 2038
                | 2039
                | 7013
                | 2005
                | 23052
                | 7106
                | 16014
                | 24008
                | 25012
                | 23057 | 33010
                | 5003 | 7114 | 21001 | 21002 | 21003 | 21004 | 21005 | 21006 | 21007 | 5006
                | 15022 | 15024 | 16019 | 18005 | 24006 | 25001 | 25002 | 26004 | 23047
                | 30028 | 33015
                | 7015 | 7029 | 10001 | 10003 | 10002 | 16001 | 2013 | 3013 | 7081 | 31019
        ) {
            return Ok(());
        }
        return Err(GlobalError::Unmodeled(format!(
            "xianmo strategy {} ({}) use effect is unmodeled",
            row.id, row.category
        )));
    }
    if row.category == "ActiveCoolDown" {
        if matches!(
            row.id,
            2003 | 15001 | 15002 | 15003 | 15004 | 15005 | 15006 | 15007 | 15008 | 15009 | 15010
                | 15011 | 15012 | 15013 | 15017 | 7072 | 16020 | 16023 | 23074 | 26003
                | 26002 | 26005 | 7075 | 7044
                | 23056 | 23073 | 23081 | 23082 | 23083 | 23084 | 2007 | 15023 | 16003 | 15019
                | 7073 | 7012 | 7136 | 11001 | 11002 | 11003 | 11004 | 31012
        ) {
            return Ok(());
        }
        return Err(GlobalError::Unmodeled(format!(
            "xianmo strategy {} ({}) use effect is unmodeled",
            row.id, row.category
        )));
    }
    if row.is_battle_effect || BATTLE_IMPLEMENTED_UNFLAGGED.contains(&row.id) {
        return Ok(());
    }
    if row.category == "Normal" && tables.landing_life_grant(row.id).is_some() {
        return Ok(());
    }
    match row.category.as_str() {
        "AddCardPool"
        | "GetCardInstant"
        | "GetRongHuiCardOnRound"
        | "GetCardOnRound"
        | "GetManyCardsOnRound"
        | "DaoYun"
        | "JiCard"
        | "MultiAddCardPool"
        | "MingTuGongMing" => Ok(()),
        "FateStrategyMing" => {
            if FATE_MODELED_IDS.contains(&row.id) {
                Ok(())
            } else {
                Err(GlobalError::Unmodeled(format!(
                    "xianmo strategy {} (FateStrategyMing) tail is unmodeled",
                    row.id
                )))
            }
        }
        other => Err(GlobalError::Unmodeled(format!(
            "xianmo strategy {} ({other}) match effects fire at unknown points",
            row.id
        ))),
    }
}

fn apply_skip(
    tables: &XianMoTables,
    state: &mut XianMoState,
    round: u32,
    skip_id: i64,
    chance: &mut i64,
) -> GlobalResult<XianMoSelectOutcome> {
    let entry = state
        .pending_round_mut(round)
        .expect("pending offer reborrow");
    let pendings = entry.pendings.clone();
    entry.selected = skip_id;
    state.remaining_refresh_count = 0;
    if tables.is_suan_ni_skip(skip_id) && !state.suan_ni_used {
        state.suan_ni_used = true;
        state.suan_ni = Some(XianMoSelection {
            id: round as i64,
            pendings,
            selected: skip_id,
        });
        if let Some(slot) = state.npc_display.iter_mut().find(|(_, r)| *r == round) {
            slot.0 = skip_id;
        }
        return Ok(XianMoSelectOutcome::SuanNiSkip {
            skip_id,
            chance_gain: 0,
            offer: Vec::new(),
        });
    }
    let gain = tables.npc(skip_id).map(|npc| npc.skip_chance).unwrap_or(0);
    *chance += gain;
    state.chance_cap_delta += gain;
    Ok(XianMoSelectOutcome::PlainSkip {
        skip_id,
        chance_gain: gain,
    })
}

/// Sample the suanNi replacement 3-choice from the selected NPC pool (same gating
/// as `sample_offer`, no skip) and install it on the skipped entry.
pub fn replace_with_suan_ni_offer(
    tables: &XianMoTables,
    state: &mut XianMoState,
    round: u32,
    character_id: i64,
    level: i64,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<Vec<i64>> {
    let summoned_npc = state.suan_ni.as_ref()
        .filter(|suan| suan.id == round as i64 && tables.is_suan_ni_skip(suan.selected))
        .map(|suan| suan.selected)
        .ok_or_else(|| GlobalError::IllegalAction(format!("no suanNi summon at round {round}")))?;
    let entry = state
        .strategies
        .iter_mut()
        .find(|s| s.id == round as i64 && s.selected == summoned_npc)
        .ok_or_else(|| GlobalError::IllegalAction(format!("no unresolved suanNi summon at round {round}")))?;
    let eligible: Vec<(i64, i64)> = tables
        .strategies
        .iter()
        .filter(|s| s.visit_eligible(summoned_npc, character_id) && s.suan_ni_eligible(round, level))
        .map(|s| (s.id, s.weight))
        .collect();
    let offer = weighted_sample_without_replacement(eligible, 3, rng);
    entry.pendings = offer.clone();
    entry.selected = 0;
    state.remaining_refresh_count = 0;
    Ok(offer)
}

/// FuMo grid selection (type-51): `tempDatas[strategy] = grid` (9/9 P3).
pub fn apply_fumo_grid(
    tables: &XianMoTables,
    state: &mut XianMoState,
    strategy_id: i64,
    grid: usize,
    grid_cap: usize,
) -> GlobalResult<()> {
    if !state.held().contains(&strategy_id) {
        return Err(GlobalError::IllegalAction(format!(
            "xianmo {strategy_id} is not held"
        )));
    }
    let row = tables.strategy(strategy_id).ok_or_else(|| {
        GlobalError::Unmodeled(format!("xianmo strategy {strategy_id} has no config row"))
    })?;
    if row.category != "FuMo" {
        return Err(GlobalError::IllegalAction(format!(
            "xianmo {strategy_id} is {}, not FuMo",
            row.category
        )));
    }
    let cap = grid_cap;
    if grid >= cap {
        return Err(GlobalError::IllegalAction(format!(
            "fumo grid {grid} out of range (cap {grid_cap})"
        )));
    }
    if let Some((start, len)) = tables.fumo_free_params(strategy_id) {
        let (lo, hi) = if start >= 0 {
            (start, start + len - 1)
        } else {
            let hi = cap as i64 + start;
            (hi - len + 1, hi)
        };
        if !(lo..=hi).contains(&(grid as i64)) {
            return Err(GlobalError::IllegalAction(format!(
                "fumo {strategy_id} grid {grid} outside allowed range [{lo}..={hi}] (cap {cap})"
            )));
        }
    }
    state.temp_datas.insert(strategy_id, grid as i64);
    Ok(())
}

/// Active use / Switch toggle (wire `UseXianMoStrategyReq = 50`).
///
/// Modeled: all-17 `Switch` (flip `temp_datas` 0=active / 1=disabled,
/// counters untouched, battle handled in engine-rust), the evidenced
/// `ActiveCountable` rows, the two `ActiveCoolDown` rows
/// (2003 / 15001), and `JiCard`:
/// - 2001 `命元底蕴` (count 1): `life += round + other_params[0]`
/// - 7119 `天衍-血脉潜能` (count 1): `life += other_params[0]`,
///   `chance += other_params[1]`; `TALENT_19` draws recharge via
///   `counters[7119] -= draws` in `global_env.rs` (`life_loss_downstream`).
/// - 18002 (count 3): escalating life cost from `use_life_cost`
///   (5/10/15, floored at 1) plus `extra_max_hp += other_params[1]`.
/// - 18001 (count 3): same escalating cost stack (5/10/15, floored at 1)
///   plus `chance += other_params[1]` (+5).
/// - 18003 (count 3): escalating cost (6/11/16, floored at 1) plus
///   `draw other_params[1]` cards from the seat pool.
/// - 18004 (count 3): escalating cost (5/10/15, floored at 1) plus a
///   round-RNG pick of `other_params[1]` 1-star normal cards in
///   hand/grid (`is_random_upgrade_target`) promoted by +10000.
/// - 22001 (count 1): life cost 2 (floored at 1); activates the
///   per-round refine heal (`refine_life_heal`: next 7 refines this
///   round `+4` life each, `refine_heal_remaining` in `XianMoState`).
/// - 24010 (count 1): grants bonuses only at `life <= other_params[0]`:
///   `chance += other_params[1]`,
///   `extra_max_hp += other_params[2]`.
/// - 2004 (count 2): `exp -= other_params[0]` (3), draw
///   `other_params[1]` (3) cards from the seat pool.
/// - 15021 (count 1): upgrade the first 1-star upgradeable grid card
///   (+10000; `IllegalAction` when none).
/// - 24009 (count 3): remove all pool copies of the rightmost hand
///   card's base id (`IllegalAction` when the hand is empty).
/// - 2003 `ActiveCoolDown` (cooldown 6): `exp += other_params[0]`,
///   `extra_max_hp -= other_params[1]`; `counters[id]` stores the last
///   use round, usable again when `round - last >= count_param`.
/// - 15001 `ActiveCoolDown` (cooldown 2): `exp -= 1`, draw 1 career
///   card preferring realm >= 4 entries, else any career card.
/// - `JiCard`: once `round >= effect_round`,
///   swaps every hand card on `other_params[0]` to `other_params[1]` and
///   vice-versa, preserving star (`+ (star - 1) * 10000`). Counters record
///   the last use round. Before unlock it is `IllegalAction`.
/// - New batch (`use_effects.rs`): 22002/22003 refine hooks (cap +10 /
///   per-refine chance / max HP), 2002/24005 sect draws, 2012/24001
///   breakthrough reduction (24001 HuaShen exp/physique branch),
///   2016/16002-style pool bumps, 2036/15020/24012 random upgrades,
///   16013/16018/25004 first-grid upgrades, 7062 halving + ZhuJi
///   purge, 7070/16021 grants, 15014/25007 prefer-YuanYing draws,
///   15025/15026 round grants, 16025 RNG chance, 23067 half-cap gain,
///   24007/25014 grid-Lv1 pool adds, 24012 Jindan fallback draws,
///   25009 pool removal, 25010 life gate.
///
/// Every validation runs before any mutation, so `Err` paths never
/// partially apply (protocol.rs atomicity).
pub fn apply_use(
    tables: &XianMoTables,
    state: &mut XianMoState,
    round: u32,
    strategy_id: i64,
    chance: &mut i64,
    life: &mut i64,
    extra_max_hp: &mut i64,
    hand: &mut Vec<i64>,
    exp: &mut i64,
    grid: &mut [i64],
    mut pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    career: Option<i64>,
    level: i64,
    sect: i64,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<()> {
    let row = tables.strategy(strategy_id).ok_or_else(|| {
        GlobalError::Unmodeled(format!("xianmo strategy {strategy_id} has no config row"))
    })?;
    if UNMODELED_MATCH_EFFECT_STRATEGIES.contains(&strategy_id) {
        return Err(GlobalError::Unmodeled(format!(
            "xianmo strategy {strategy_id} match effects are unmodeled"
        )));
    }
    if state.pending_card_pick.is_some() {
        return Err(GlobalError::IllegalAction(
            "xianmo card pick is still pending; resolve it before using another strategy".into(),
        ));
    }
    if crate::xian_mo::picker::is_picker_id(strategy_id)
        && crate::xian_mo::picker::PICKER_SELECT_IDS.iter().all(|&id| id != strategy_id)
        && crate::xian_mo::picker::PICKER_EFFEFFECT_IDS.iter().all(|&id| id != strategy_id)
    {
        return crate::xian_mo::picker::apply_picker_use_guarded(
            tables, state, round, strategy_id, life, hand, exp, grid, pool, cards, career,
            level, sect, rng, &[],
        );
    }
    let held = state.held().contains(&strategy_id);
    match row.category.as_str() {
        "Switch" | "SwitchEffect" => {
            if !held {
                return Err(GlobalError::IllegalAction(format!(
                    "xianmo {strategy_id} is not held"
                )));
            }
            if strategy_id == 30003 && level < 4 {
                return Err(GlobalError::IllegalAction(
                    "xianmo 30003 needs YuanYing or above to switch effects".into(),
                ));
            }
            let cur = state.temp_datas.get(&strategy_id).copied().unwrap_or(0);
            state
                .temp_datas
                .insert(strategy_id, if cur == 0 { 1 } else { 0 });
            Ok(())
        }
        "ActiveCountable"
            if matches!(
                strategy_id,
                2001 | 7119 | 18002 | 18001 | 18003 | 18004 | 22001 | 24010 | 2004 | 15021
                    | 24009
                    | 22002
                    | 22003
                    | 2002
                    | 2012
                    | 2016
                    | 2036
                    | 7062
                    | 7070
                    | 15014
                    | 15020
                    | 15025
                    | 15026
                    | 16013
                    | 16018
                    | 16021
                    | 16025
                    | 23067
                    | 24001
                    | 24005
                    | 24007
                    | 24012
                    | 25004
                    | 25007
                    | 25009
                    | 25010
                    | 25014
                    | 2017
                    | 2018
                    | 2019
                    | 2020
                    | 2021
                    | 2022
                    | 2023
                    | 2024
                    | 2025
                    | 2026
                    | 2027
                    | 2028
                    | 2029
                    | 2030
                    | 2031
                    | 2032
                    | 2033
                    | 2034
                    | 2035
                    | 2038
                    | 2039
                    | 7013
                    | 2005
                    | 23052
                    | 7106
                    | 24008
                    | 25012
                    | 23057 | 3013 | 7081 | 33010 | 30028 | 31019
            ) =>
        {
            if !held {
                return Err(GlobalError::IllegalAction(format!(
                    "xianmo {strategy_id} is not held"
                )));
            }
            if strategy_id == 23052 {
                let need = row.other_params.first().copied().unwrap_or(6);
                if state.used_23052 {
                    return Err(GlobalError::IllegalAction(
                        "xianmo 23052 already used".into(),
                    ));
                }
                if state.wins_23052 < need {
                    return Err(GlobalError::IllegalAction(format!(
                        "xianmo 23052 needs {need} wins since select (wins {})",
                        state.wins_23052
                    )));
                }
                let Some(table) = cards else {
                    return Err(GlobalError::Unmodeled(
                        "xianmo 23052 upgrade needs an attached card table".into(),
                    ));
                };
                let Some(pos) = grid
                    .iter()
                    .position(|&c| c > 0 && table.contains(c + 10_000)
                        && table.get(c).is_some_and(|info| !info.no_upgrade))
                else {
                    return Err(GlobalError::IllegalAction(
                        "xianmo 23052 needs an upgradeable grid card".into(),
                    ));
                };
                grid[pos] += 10_000;
                state.used_23052 = true;
                state.counters.insert(strategy_id, 0);
                return Ok(());
            }
            let Some(limit) = row.count_param else {
                return Err(GlobalError::Unmodeled(format!(
                    "xianmo strategy {strategy_id} has no countParam"
                )));
            };
            let used = state.counters.get(&strategy_id).copied().unwrap_or(0);
            if used >= limit {
                return Err(GlobalError::IllegalAction(format!(
                    "xianmo {strategy_id} uses exhausted ({used} >= {limit})"
                )));
            }
            if super::transforms::is_transform_active_id(strategy_id) {
                return super::transforms::apply_transform_active(
                    state, strategy_id, hand, pool, rng, used,
                );
            }
            if strategy_id == 31019 {
                let Some(table) = cards else {
                    return Err(GlobalError::Unmodeled(
                        "xianmo 31019 draw needs an attached card table".into(),
                    ));
                };
                let Some(pool) = pool else {
                    return Err(GlobalError::Unmodeled(
                        "xianmo 31019 draw needs an attached card pool".into(),
                    ));
                };
                let count = row.count_param.unwrap_or(1).max(0);
                *exp -= count;
                for _ in 0..count {
                    if let Some(c) = super::trait_draws::draw_matching_at_realm(
                        pool,
                        table,
                        |i| super::trait_draws::desc_has_keyword(i, "后招"),
                        None,
                        level,
                        rng,
                    ) {
                        hand.push(c);
                    }
                }
                state.counters.insert(strategy_id, used + 1);
                return Ok(());
            }
            if strategy_id == 7106 {
                hand.push(1);
                hand.push(1);
                state.counters.insert(strategy_id, used + 1);
                return Ok(());
            }
            if super::trait_draws::is_trait_active_id(strategy_id) {
                return super::trait_draws::apply_trait_active(
                    state, round, strategy_id, chance, hand, exp, grid, pool, cards, level,
                    sect, rng, used,
                );
            }
            if super::use_effects::is_new_active_id(strategy_id) {
                return super::use_effects::apply_new_active(
                    tables, state, round, strategy_id, chance, life, extra_max_hp, hand,
                    exp, grid, pool, cards, level, sect, rng, used,
                );
            }
            match strategy_id {
                2001 => {
                    let gain = round as i64 + row.other_params.first().copied().unwrap_or(0);
                    *life += gain;
                    state.counters.insert(strategy_id, used + 1);
                }
                7119 => {
                    let life_gain = row.other_params.first().copied().unwrap_or(0);
                    let chance_gain = row.other_params.get(1).copied().unwrap_or(0);
                    *life += life_gain;
                    *chance += chance_gain;
                    state.counters.insert(strategy_id, used + 1);
                }
                18002 => {
                    let Some(cost) = tables.use_life_cost(18002) else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 18002 life cost is unmodeled".into(),
                        ));
                    };
                    let pay = cost.base + cost.extra_per_use * used;
                    if cost.floor_one {
                        *life = (*life - pay).max(1);
                    } else {
                        *life -= pay;
                    }
                    *extra_max_hp += row.other_params.get(1).copied().unwrap_or(0);
                    state.counters.insert(strategy_id, used + 1);
                }
                18001 => {
                    let Some(cost) = tables.use_life_cost(18001) else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 18001 life cost is unmodeled".into(),
                        ));
                    };
                    let pay = cost.base + cost.extra_per_use * used;
                    if cost.floor_one {
                        *life = (*life - pay).max(1);
                    } else {
                        *life -= pay;
                    }
                    let gain = row.other_params.get(1).copied().unwrap_or(5);
                    *chance += gain;
                    state.chance_cap_delta += gain;
                    state.counters.insert(strategy_id, used + 1);
                }
                18003 => {
                    // Pool presence is validated before paying life so
                    // error paths never partially apply (protocol.rs).
                    let Some(pool) = pool.as_deref_mut() else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 18003 draw needs an attached card pool".into(),
                        ));
                    };
                    let Some(cost) = tables.use_life_cost(18003) else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 18003 life cost is unmodeled".into(),
                        ));
                    };
                    let pay = cost.base + cost.extra_per_use * used;
                    if cost.floor_one {
                        *life = (*life - pay).max(1);
                    } else {
                        *life -= pay;
                    }
                    let draws = row.other_params.get(1).copied().unwrap_or(1).max(0);
                    for _ in 0..draws {
                        hand.push(pool.ordinary(sect, career, level));
                    }
                    state.counters.insert(strategy_id, used + 1);
                }
                18004 => {
                    let Some(table) = cards else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 18004 upgrade needs an attached card table".into(),
                        ));
                    };
                    let Some(cost) = tables.use_life_cost(18004) else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 18004 life cost is unmodeled".into(),
                        ));
                    };
                    let pay = cost.base + cost.extra_per_use * used;
                    if cost.floor_one {
                        *life = (*life - pay).max(1);
                    } else {
                        *life -= pay;
                    }
                    let eligible = |c| {
                        super::use_effects::is_normal_keyword_card(table, c)
                            && table.get(c).is_some_and(|info| !info.no_upgrade)
                            && table.contains(c + 10_000)
                    };
                    let upgrades = row.other_params.get(1).copied().unwrap_or(1).max(0);
                    for _ in 0..upgrades {
                        let mut slots: Vec<(bool, usize)> = Vec::new();
                        for (i, &c) in hand.iter().enumerate() {
                            if eligible(c) {
                                slots.push((true, i));
                            }
                        }
                        for (i, &c) in grid.iter().enumerate() {
                            if eligible(c) {
                                slots.push((false, i));
                            }
                        }
                        if slots.is_empty() {
                            break;
                        }
                        let (in_hand, i) = slots[rng.below(slots.len())];
                        if in_hand {
                            hand[i] += 10_000;
                        } else {
                            grid[i] += 10_000;
                        }
                    }
                    state.counters.insert(strategy_id, used + 1);
                }
                22001 => {
                    let Some(cost) = tables.use_life_cost(22001) else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 22001 life cost is unmodeled".into(),
                        ));
                    };
                    let pay = cost.base + cost.extra_per_use * used;
                    if cost.floor_one {
                        *life = (*life - pay).max(1);
                    } else {
                        *life -= pay;
                    }
                    let (refines, _per) = tables
                        .refine_life_heal(22001)
                        .unwrap_or((row.other_params.get(1).copied().unwrap_or(7), 4));
                    state.refine_heal_remaining = refines;
                    state.refine_heal_round = round;
                    state.counters.insert(strategy_id, used + 1);
                }
                24010 => {
                    let threshold = row.other_params.first().copied().unwrap_or(50);
                    if *life <= threshold {
                        *chance += row.other_params.get(1).copied().unwrap_or(4);
                        *extra_max_hp += row.other_params.get(2).copied().unwrap_or(4);
                    }
                    state.counters.insert(strategy_id, used + 1);
                }
                2004 => {
                    let Some(pool) = pool.as_deref_mut() else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 2004 draw needs an attached card pool".into(),
                        ));
                    };
                    *exp -= row.other_params.first().copied().unwrap_or(3);
                    let draws = row.other_params.get(1).copied().unwrap_or(3).max(0);
                    for _ in 0..draws {
                        hand.push(pool.ordinary(sect, career, level));
                    }
                    state.counters.insert(strategy_id, used + 1);
                }
                15021 => {
                    let Some(table) = cards else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 15021 upgrade needs an attached card table".into(),
                        ));
                    };
                    let Some(pos) = grid
                        .iter()
                        .position(|&c| crate::cards::is_random_upgrade_target(table, c))
                    else {
                        return Err(GlobalError::IllegalAction(
                            "xianmo 15021 needs a 1-star upgradeable grid card".into(),
                        ));
                    };
                    grid[pos] += 10_000;
                    state.counters.insert(strategy_id, used + 1);
                }
                24009 => {
                    let Some(&rightmost) = hand.last() else {
                        return Err(GlobalError::IllegalAction(
                            "xianmo 24009 needs a non-empty hand".into(),
                        ));
                    };
                    let Some(pool) = pool.as_deref_mut() else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 24009 pool removal needs an attached card pool".into(),
                        ));
                    };
                    pool.delete_by_card_id(rightmost, i64::MAX);
                    state.counters.insert(strategy_id, used + 1);
                }
                3013 => {
                    state.charges_3013 = if state.armed_3013 { state.charges_3013.max(1) + 1 } else { 1 };
                    state.armed_3013 = true;
                    state.counters.insert(strategy_id, used + 1);
                }
                7081 => {
                    if state.armed_7081 {
                        return Err(GlobalError::IllegalAction(
                            "xianmo 7081 already armed for the next WuXing replace".into(),
                        ));
                    }
                    state.armed_7081 = true;
                    state.counters.insert(strategy_id, used + 1);
                }
                _ => unreachable!(),
            }
            if (18001..=18004).contains(&strategy_id) {
                state.temp_datas.insert(strategy_id, used + 1);
            }
            Ok(())
        }
        "ActiveCoolDown"
            if matches!(
                strategy_id,
                2003 | 15001 | 15002 | 15003 | 15004 | 15005 | 15006 | 15007 | 15008 | 15009
                    | 15010 | 15011 | 15012 | 15013 | 15017 | 7072 | 16020 | 16023 | 23074 | 26003
                    | 26002 | 26005 | 7075 | 7044 | 7012 | 7136
            ) => {
            if !held {
                return Err(GlobalError::IllegalAction(format!(
                    "xianmo {strategy_id} is not held"
                )));
            }
            if strategy_id == 7044 {
                super::use_effects::apply_new_cooldown(
                    tables, state, round, strategy_id, hand, grid, pool, cards,
                )?;
                state.counters.insert(strategy_id, round as i64);
                return Ok(());
            }
            let Some(cooldown) = row.count_param else {
                return Err(GlobalError::Unmodeled(format!(
                    "xianmo strategy {strategy_id} has no countParam"
                )));
            };
            let usable = match state.counters.get(&strategy_id) {
                None => true,
                Some(0) => true,
                Some(&last) => round as i64 - last >= cooldown,
            };
            if !usable {
                return Err(GlobalError::IllegalAction(format!(
                    "xianmo {strategy_id} is on cooldown"
                )));
            }
            if super::transforms::is_transform_cooldown_id(strategy_id) {
                return super::transforms::apply_transform_cooldown(
                    state, round, strategy_id, hand, pool, cards, level, sect, rng,
                );
            }
            if super::trait_draws::is_trait_cooldown_id(strategy_id) {
                return super::trait_draws::apply_trait_cooldown(
                    state, round, strategy_id, hand, exp, grid, pool, cards, sect, level, rng,
                );
            }
            if super::use_effects::is_new_cooldown_id(strategy_id) {
                super::use_effects::apply_new_cooldown(
                    tables, state, round, strategy_id, hand, grid, pool, cards,
                )?;
                state.counters.insert(strategy_id, round as i64);
                return Ok(());
            }
            match strategy_id {
                2003 => {
                    *exp += row.other_params.first().copied().unwrap_or(1);
                    *extra_max_hp -= row.other_params.get(1).copied().unwrap_or(2);
                }
                15001 => {
                    let Some(pool) = pool.as_deref_mut() else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 15001 draw needs an attached card pool".into(),
                        ));
                    };
                    let Some(career_id) = career else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 15001 draw needs a known career".into(),
                        ));
                    };
                    *exp -= 1;
                    if let Some(card) = pool.draw_matching(Some(rng), |e| {
                        e.career == Some(career_id) && e.sect.is_none() && e.min_realm >= 4
                    }) {
                        hand.push(card);
                    } else if let Some(c) = pool.draw(None, Some(career_id), 5) {
                        hand.push(c);
                    }
                }
                7012 => {
                    if state.sword_repick_armed {
                        return Err(GlobalError::IllegalAction(
                            "xianmo 7012 sword re-pick already armed".into(),
                        ));
                    }
                    state.sword_repick_armed = true;
                }
                7136 => {
                    let Some(table) = cards else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 7136 draw needs an attached card table".into(),
                        ));
                    };
                    // A gift can include 盘龙 and 双龙 outside the personal stock.
                    // Use the ordinary and secret sword sets with equal simulation weights.
                    let choices = table.star1_ids_where(|c| {
                        c.sect == Some(1) && c.owner.is_none() && c.realm <= level
                            && c.name.contains("狂剑")
                            && c.available_in_season(crate::global_env::XIAN_MO_SEASON_MECHANISM)
                            && (!c.hidden || c.subcategory == crate::cards::SUBCAT_MISHU)
                    });
                    if choices.is_empty() {
                        return Err(GlobalError::IllegalAction(
                            "xianmo 7136 needs an eligible crazy sword".into(),
                        ));
                    }
                    *exp -= 1;
                    let granted = choices[rng.below(choices.len())];
                    state.note_card(granted);
                    hand.push(granted);
                }
                _ => unreachable!(),
            }
            state.counters.insert(strategy_id, round as i64);
            Ok(())
        }
        "JiCard" => {
            if !held {
                return Err(GlobalError::IllegalAction(format!(
                    "xianmo {strategy_id} is not held"
                )));
            }
            let Some(unlock) = row.effect_round else {
                return Err(GlobalError::Unmodeled(format!(
                    "JiCard {strategy_id} without effectRound"
                )));
            };
            if round < unlock {
                return Err(GlobalError::IllegalAction(format!(
                    "xianmo {strategy_id} unlocks at round {unlock}"
                )));
            }
            let Some(&a) = row.other_params.first() else {
                return Err(GlobalError::Unmodeled(format!(
                    "JiCard {strategy_id} has no otherParams[0]"
                )));
            };
            let Some(&b) = row.other_params.get(1) else {
                return Err(GlobalError::Unmodeled(format!(
                    "JiCard {strategy_id} has no otherParams[1]"
                )));
            };
            let a_base = crate::cards::base_id(a);
            let b_base = crate::cards::base_id(b);
            for card in hand.iter_mut() {
                let cur_base = crate::cards::base_id(*card);
                let star = crate::cards::card_star(*card);
                if cur_base == a_base {
                    *card = b_base + (star - 1) * 10_000;
                } else if cur_base == b_base {
                    *card = a_base + (star - 1) * 10_000;
                }
            }
            state.counters.insert(strategy_id, round as i64);
            Ok(())
        }
        _ => Err(GlobalError::Unmodeled(format!(
            "xianmo strategy {strategy_id} ({}) use effect is unmodeled",
            row.category
        ))),
    }
}
