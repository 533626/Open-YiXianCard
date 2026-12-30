use crate::global_env::{GlobalError, GlobalResult};

use super::actions::{check_selectable, validate_pool_adds};
use super::*;

/// Grant one `GetManyCardsOnRound` strategy's realm-gated cards at
/// `seat_level`: every `other_params` card whose `CardTable` realm is
/// `<= seat_level` and not yet recorded in `temp_arr_datas[strategy]`
/// grants one copy with `exp -= 1`. Fallible validation (attached table,
/// known card ids) runs before any mutation.
pub(crate) fn grant_one_get_many(
    state: &mut XianMoState,
    row: &XianMoStrategy,
    seat_level: i64,
    cards: Option<&crate::cards::CardTable>,
    hand: &mut Vec<i64>,
    exp: &mut i64,
) -> GlobalResult<()> {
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
    let granted = state.temp_arr_datas.entry(row.id).or_default();
    for &cid in &row.other_params {
        if table.realm(cid) <= seat_level && !granted.contains(&cid) {
            hand.push(cid);
            *exp -= 1;
            granted.push(cid);
        }
    }
    Ok(())
}

/// Breakthrough-time `GetManyCardsOnRound` grants for every held row.
/// Called from `global_env` after `seat.level` advances; the per-strategy
/// record above guarantees each card grants at most once.
pub fn grant_realm_gated_cards(
    tables: &XianMoTables,
    state: &mut XianMoState,
    seat_level: i64,
    cards: Option<&crate::cards::CardTable>,
    hand: &mut Vec<i64>,
    exp: &mut i64,
) -> GlobalResult<()> {
    let ids: Vec<i64> = state
        .held()
        .into_iter()
        .filter(|id| {
            tables
                .strategy(*id)
                .map(|r| r.category == "GetManyCardsOnRound")
                .unwrap_or(false)
        })
        .collect();
    for id in ids {
        let Some(row) = tables.strategy(id) else {
            continue;
        };
        let row = row.clone();
        grant_one_get_many(state, &row, seat_level, cards, hand, exp)?;
    }
    Ok(())
}

pub(crate) fn deliver_scrolls(
    state: &mut XianMoState, level: i64, mut pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>, hand: &mut Vec<i64>, exp: &mut i64,
) -> GlobalResult<()> {
    if !state.scroll_pending_grants.is_empty() {
        let Some(table) = cards else {
            return Err(GlobalError::Unmodeled(
                "xianmo scroll deferred grant needs an attached card table".into(),
            ));
        };
        let pending = state.scroll_pending_grants.clone();
        let mut due: Vec<(i64, i64)> = Vec::new();
        let mut keep: Vec<(i64, i64)> = Vec::new();
        for (card, sid) in pending {
            if table.get(card).is_none() {
                return Err(GlobalError::Unmodeled(format!(
                    "xianmo scroll grant card {card} unknown"
                )));
            }
            if level >= table.realm(card) {
                due.push((card, sid));
            } else {
                keep.push((card, sid));
            }
        }
        if due.iter().any(|(_, sid)| *sid == 10001) && pool.is_none() {
            return Err(GlobalError::Unmodeled(
                "xianmo 10001 pool add needs an attached card pool".into(),
            ));
        }
        state.scroll_pending_grants = keep;
        for (card, sid) in due {
            if sid == 10001 {
                let pool = pool.as_deref_mut().expect("10001 pool validated");
                pool.add_scroll_copies(card, 5, cards)?;
            }
            if (40001..=40020).contains(&sid) || sid == 10003 {
                state.temp_datas.insert(sid, 0);
            }
            *exp -= 1;
            hand.push(card);
            state.note_card(card);
        }
    }
    Ok(())
}

/// Round-start fire for one seat without full table context (legacy/unit-test entry).
#[allow(clippy::too_many_arguments)]
pub fn fire_round_start(
    tables: &XianMoTables,
    state: &mut XianMoState,
    character_id: i64,
    round: u32,
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    hand: &mut Vec<i64>,
    grid: &mut [i64],
    life: &mut i64,
    extra_max_hp: &mut i64,
    exp: &mut i64,
    chance: &mut i64,
    level: i64,
    career: Option<i64>,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<()> {
    fire_round_start_in_context(
        tables, state, character_id, round, pool, cards, hand, grid, life,
        extra_max_hp, exp, chance, level, career, None, None, rng,
    )
}

/// Round-start fire for one seat using full table/seat context for visit
/// offer gating (`exprs`), room-wide single-pending offers, and NPC refresh
/// charges. Idempotent per round.
#[allow(clippy::too_many_arguments)]
pub fn fire_round_start_in_context(
    tables: &XianMoTables,
    state: &mut XianMoState,
    character_id: i64,
    round: u32,
    mut pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    hand: &mut Vec<i64>,
    grid: &mut [i64],
    life: &mut i64,
    extra_max_hp: &mut i64,
    exp: &mut i64,
    chance: &mut i64,
    level: i64,
    career: Option<i64>,
    offer_ctx: Option<&OfferContext<'_>>,
    shared_single: Option<i64>,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<()> {
    state.note_seen(hand, grid);
    let mut grants_from = hand.len();
    if let Some(id) = state.scroll_retry_strategy.take() {
        state.counters.remove(&id);
    }
    deliver_scrolls(state, level, pool.as_deref_mut(), cards, hand, exp)?;
    if state.refine_heal_remaining > 0 && state.refine_heal_round < round {
        state.refine_heal_remaining = 0;
    }
    if state.refine_chance_remaining > 0 && state.refine_chance_round < round {
        state.refine_chance_remaining = 0;
    }
    if state.refine_maxhp_remaining > 0 && state.refine_maxhp_round < round {
        state.refine_maxhp_remaining = 0;
    }
    if state.held().contains(&2010)
        && state.replaced_round != round.saturating_sub(1)
        && state.replace_bonus_round != round
    {
        *chance += 1;
        state.replace_bonus_round = round;
    }
    if state.held().contains(&4004) && state.fate4004_bonus_round != round {
        *chance += 1;
        state.fate4004_bonus_round = round;
    }
    if state.selection_round(23049).is_some_and(|selected| selected < round)
        && state.penalty23049_round != round
    {
        *exp -= 1;
        if let Some(pool) = pool.as_deref_mut() {
            let card = pool.ordinary(character_id / 1_000_000, career, level);
            hand.push(card);
            state.note_card(card);
        }
        state.penalty23049_round = round;
    }
    if state.prefer_career_remaining > 0 && state.prefer_career_round < round {
        state.prefer_career_remaining = 0;
    }
    if state.prefer_realm_remaining > 0 && state.prefer_realm_round < round {
        state.prefer_realm_remaining = 0;
    }
    if state.refine_26002_round != 0 && state.refine_26002_round < round {
        state.refine_26002_round = 0;
    }
    if state.held().contains(&23075) && state.bonus23075_round != round {
        if *life <= super::op_param(tables, 23075, 0, 50) {
            *chance += super::op_param(tables, 23075, 1, 2);
        }
        state.bonus23075_round = round;
    }
    if state.held().contains(&23076) && state.bonus23076_round != round {
        if round % 2 == 1 {
            *chance += 4;
            *extra_max_hp += 2;
            *exp += 2;
        } else {
            *chance = (*chance - 3).max(0);
            *extra_max_hp -= 2;
            *exp -= 2;
        }
        state.bonus23076_round = round;
    }
    if state.held().contains(&30020) && state.bonus30020_round != round {
        *extra_max_hp += 1;
        state.bonus30020_round = round;
    }
    if round % 2 == 1 && state.chance30021_round != round
        && state.selection_round(30021).is_some_and(|selected| selected < round)
    {
        *chance += super::op_param(tables, 30021, 0, 2);
        state.chance30021_round = round;
    }
    if state.held().contains(&30011) && state.prefer_realm_round != round {
        state.prefer_realm_remaining = 1;
        state.prefer_realm_round = round;
    }
    if state.temp_datas.get(&33015).copied().unwrap_or(0) > 0 {
        state.temp_datas.insert(33015, 0);
        state.counters.insert(33015, 0);
    }
    if state.held().contains(&23037)
        && state.bonus23037_round != round
        && state.talent18_used_round != round.saturating_sub(1)
    {
        *chance += super::op_param(tables, 23037, 0, 2);
        state.bonus23037_round = round;
    }
    if state.pet8006_round != round && state.held().contains(&8006) {
        super::transforms::apply_8006_round_start(state, hand, grid, rng);
        state.pet8006_round = round;
    }
    if let Some(suan) = state.suan_ni.clone().filter(|suan| round as i64 > suan.id) {
        let pending = state
            .strategies
            .iter()
            .find(|s| s.id == suan.id && s.selected <= 0);
        if let Some(entry) = pending {
            let picked = *entry.pendings.first().ok_or_else(|| {
                GlobalError::Unmodeled("empty suanNi offer cannot default".into())
            })?;
            if let Some(row) = tables.strategy(picked) {
                if picked == 34001 {
                    state.note_grants(hand, grants_from);
                    super::transform_34001(tables, state, character_id, cards, hand, grid, rng)?;
                    grants_from = hand.len();
                } else {
                    check_selectable(tables, row)?;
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
                if row.category == "MultiAddCardPool" {
                    let count = row.count_param.unwrap_or(0);
                    validate_pool_adds(pool.as_deref(), cards, &row.other_params)?;
                    let pool = pool.as_deref_mut().expect("MultiAdd pool validated");
                    for &card in &row.other_params {
                        pool.add_copies(card, count, cards)?;
                    }
                }
                if picked == 16002 && pool.is_none() {
                    return Err(GlobalError::Unmodeled(
                        "xianmo 16002 pool add needs an attached card pool".into(),
                    ));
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
                            "xianmo GetManyCardsOnRound grant needs an attached card table"
                                .into(),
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
            }
            if picked == 5001 {
                super::picker::open_lianqi_pick(state, cards, exp)?;
            }
            let entry = state
                .strategies
                .iter_mut()
                .find(|s| s.id == suan.id && s.selected <= 0)
                .expect("pending suanNi reborrow");
            entry.selected = picked;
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
                let gain = tables
                    .strategy(picked)
                    .and_then(|r| r.other_params.first().copied())
                    .unwrap_or(0);
                *extra_max_hp += gain;
            }
            if picked == 4041 {
                if let Some(&cost) = tables
                    .strategy(picked)
                    .and_then(|r| r.other_params.get(1))
                {
                    *chance = (*chance - cost).max(0);
                }
            }
            if picked == 4044 {
                let gain = tables
                    .strategy(picked)
                    .and_then(|r| r.other_params.get(1).copied())
                    .unwrap_or(3);
                *chance += gain;
            }
            *chance += tables.effective_add_replace_chance(picked);
            if picked == 27005 {
                hand.push(19);
            }
            if picked == 2037 {
                *exp -= 1;
            }
            if picked == 24002 && level >= 3 {
                let gain = tables
                    .strategy(picked)
                    .and_then(|r| r.other_params.first().copied())
                    .unwrap_or(6);
                *chance += gain;
                state.chance_cap_delta += gain;
                state.temp_datas.insert(picked, 1);
            }
            if picked == 4045 {
                let op = tables
                    .strategy(picked)
                    .and_then(|r| r.other_params.first().copied())
                    .unwrap_or(2);
                state.daoyun_4045_remaining = op;
            }
            if crate::xian_mo::picker::is_1900_id(picked) {
                crate::xian_mo::picker::open_static_pick(state, picked, vec![282, 283, 284, 285]);
            }
            if picked == 8006 {
                *exp -= 1;
                let base = 430 + rng.below(5) as i64;
                hand.push(base);
                state.pet8006_base = base;
                state.pet8006_round = round;
            }
            if picked == 23076 && round % 2 == 1 {
                *chance += 4;
                *extra_max_hp += 2;
                *exp += 2;
                state.bonus23076_round = round;
            }
            if picked == 7044 && level >= 5 && state.temp_datas.get(&7044) != Some(&1) {
                let card = tables
                    .strategy(picked)
                    .and_then(|r| r.other_params.first().copied())
                    .unwrap_or(216);
                *exp -= 2;
                hand.push(card);
                hand.push(card);
                state.temp_datas.insert(picked, 1);
            }
            if matches!(picked, 30006 | 38001) {
                super::apply_select_sampling_27200831(
                    tables,
                    state,
                    picked,
                    character_id,
                    pool.as_deref_mut(),
                    cards,
                    rng,
                )?;
                state.grant_learned_cards(picked, level, cards, exp, hand);
            }
            if picked == 30027 {
                super::open_30027_pick(
                    tables,
                    state,
                    character_id,
                    level,
                    pool.as_deref_mut(),
                    exp,
                    rng,
                );
            }
            super::use_effects::apply_normal_landing(
                tables,
                state,
                picked,
                pool.as_deref_mut(),
                chance,
                extra_max_hp,
                level,
                career,
            );
            if let Some(row) = tables.strategy(picked) {
                if row.category == "ActiveCountable" || row.category == "GetRongHuiCardOnRound" {
                    state.counters.insert(picked, 0);
                }
                if matches!(row.category.as_str(), "GetCardOnRound" | "AddCardPool") {
                    settle_selected_cards(state, row, round, pool.as_deref_mut(), hand, grid, exp);
                }
                if row.category == "JiCard" || picked == 7044 {
                    if let Some(unlock) = row.effect_round {
                        state.counters.insert(picked, unlock as i64);
                    }
                }
                if row.category == "GetCardInstant" {
                    let card = if is_dream_instant(tables, picked) {
                        dream_grant_card(row, level, cards)
                    } else {
                        row.other_params.first().copied().unwrap_or(0)
                    };
                    for _ in 0..row.count_param.unwrap_or(0).max(0) {
                        hand.push(card);
                    }
                    *exp -= row.count_param.unwrap_or(0).max(0);
                }
                if row.category == "GetManyCardsOnRound" {
                    grant_one_get_many(state, row, level, cards, hand, exp)?;
                }
            }
        }
    }
    let visits: Vec<i64> = state
        .npc_display
        .iter()
        .filter(|(_, r)| *r == round)
        .map(|(n, _)| *n)
        .collect();
    for npc in visits {
        if state.strategies.iter().any(|s| s.id == round as i64) {
            continue;
        }
        let pendings = sample_offer_inner(
            tables, npc, character_id, state.suan_ni_used, offer_ctx, shared_single, rng,
        )?;
        state.remaining_refresh_count = tables.npc(npc).map_or(0, |n| n.refresh_count);
        state.strategies.push(XianMoSelection {
            id: round as i64,
            pendings,
            selected: 0,
        });
    }
    let sect = character_id / 1_000_000;
    let held = state.held();
    if held.contains(&23052) && !state.used_23052 {
        let need = super::op_param(tables, 23052, 0, 4);
        if state.wins_23052 >= need && state.temp_datas.get(&23052).copied().unwrap_or(0) < 99 {
            state.temp_datas.insert(23052, 99);
            state.counters.insert(23052, -1);
        }
    }
    // XianMoStrategyDesc_37001: countParam already covers R1. Free uses
    // and all last-round sect refinements stack, including after use.
    if held.contains(&37001) && state.dream_charge_round < round {
        let refunds = state.temp_datas.insert(37001, 0).unwrap_or(0);
        *state.counters.entry(37001).or_default() -= refunds + i64::from(matches!(round, 8 | 13));
        state.dream_charge_round = round;
    }
    // XianMoStrategyDesc_31030 fixes the grant at round 6. The config's
    // effectRound gates QuanYong in XianMoStrategyFunctions.cs:644.
    if round == 6 && !state.spring_granted && held.contains(&31030)
        && state.temp_datas.get(&31030) != Some(&1)
    {
        *exp -= 1;
        hand.push(7_000_059);
        state.spring_granted = true;
        state.temp_datas.insert(31030, 1);
    }
    for id in &held {
        let Some(row) = tables.strategy(*id) else {
            continue;
        };
        if matches!(
            row.category.as_str(),
            "JiCard" | "ActiveCountable" | "ActiveCoolDown" | "Switch"
        ) {
            continue;
        }
        // Grid slots and switch choices live in tempDatas, even before the
        // battle effect unlocks. The due round adds only a zero counter.
        if matches!(row.category.as_str(), "FuMo" | "SwitchEffect") {
            if row.effect_round.is_some_and(|due| round >= due) {
                state.counters.entry(*id).or_insert(0);
            }
            continue;
        }
        if *id == 7045 && row.effect_round.is_some_and(|due| round >= due) {
            if state.selection_round(*id).is_some_and(|picked| picked < round) {
                state.counters.entry(*id).or_insert(0);
            }
            if state.pending_card_pick.is_none() {
                super::picker::open_7045_pick(state, exp)?;
            }
            continue;
        }
        if row.effect_round != Some(round) {
            continue;
        }
        if matches!(row.category.as_str(), "GetCardOnRound" | "AddCardPool") {
            settle_selected_cards(state, row, round, pool.as_deref_mut(), hand, grid, exp);
            continue;
        }
        if state.counters.get(id) == Some(&1) {
            continue;
        }
        if *id == 8006 {
            super::transforms::apply_8006_effect_round(state, hand, grid);
            state.counters.insert(*id, 1);
            continue;
        }
        if *id == 28002 {
            let pool = pool.as_deref().ok_or_else(|| GlobalError::Unmodeled("28002 needs an attached card pool".into()))?;
            let cards = cards.ok_or_else(|| GlobalError::Unmodeled("28002 needs an attached card table".into()))?;
            if state.pending_card_pick.is_some() {
                return Err(GlobalError::IllegalAction("28002 cannot overwrite a pending card pick".into()));
            }
            // XianMoStrategyDesc_28002: select a card related to action-again
            // or agility from the current personal pool. Keep the menu in ID order.
            let mut candidates: Vec<_> = pool.live_entries()
                .map(|e| e.card_id)
                .filter(|&id| cards.get(id).is_some_and(|c| c.desc.contains("再次行动") || c.desc.contains("身法")))
                .collect();
            candidates.sort_unstable();
            *extra_max_hp += row.other_params.first().copied().unwrap_or(0);
            state.counters.insert(*id, 1);
            if !candidates.is_empty() {
                state.pending_card_pick = Some(crate::xian_mo::PendingXianMoCardPick {
                    strategy_id: *id, candidates, remove_from_pool: true, grant_star_override: None,
                });
            }
            continue;
        }
        fire_effect_round(
            row,
            pool.as_deref_mut(),
            cards,
            hand,
            grid,
            extra_max_hp,
            exp,
            chance,
            level,
            career,
            sect,
        )?;
        let v = if row.category == "Normal" {
            normal_effr_counter_value(row)
        } else {
            1
        };
        state.counters.insert(*id, v);
    }
    for id in &held {
        let Some(row) = tables.strategy(*id) else {
            continue;
        };
        if row.category != "JiCard" {
            continue;
        }
        // 17036 uses 99 as a sentinel and only has the active transformation.
        let fire_round = row.other_params.get(2).copied().unwrap_or(-1);
        if fire_round != 99
            && fire_round == round as i64
            && state.temp_datas.get(id).copied().unwrap_or(0) == 0
        {
            let card = row.other_params.first().copied().unwrap_or(0);
            if let Some(pool) = pool.as_deref_mut() {
                pool.take_strategy_guarantee(card);
            }
            *exp -= 1;
            hand.push(card);
            state.temp_datas.insert(*id, 1);
        }
    }
    // S10 r-0aaa41e6077a8e9a R13: both 25008 grants precede the 7106 gift.
    {
        let mut due: Vec<i64> = Vec::new();
        let mut keep: Vec<(i64, u32)> = Vec::new();
        for (card, due_round) in state.pending_grants.drain(..) {
            if due_round <= round {
                due.push(card);
            } else {
                keep.push((card, due_round));
            }
        }
        state.pending_grants = keep;
        for card in due {
            hand.push(card);
        }
    }
    if held.contains(&31006) && state.temp_datas.get(&31006) != Some(&1)
        && tables.strategy(31006).and_then(|row| row.free_params.get(1)).copied().unwrap_or(14)
            == i64::from(round)
    {
        for card in hand.iter_mut().chain(grid.iter_mut()) {
            if *card == 15 {
                *card += 10_000;
            }
        }
        state.temp_datas.insert(31006, 1);
    }
    if round == 16 && held.contains(&6018) {
        for card in hand.iter_mut() {
            if *card == 1000057 {
                *card += 10_000;
            }
        }
        for card in grid.iter_mut() {
            if *card == 1000057 {
                *card += 10_000;
            }
        }
    }
    for id in &held {
        if state.counters.contains_key(id) {
            continue;
        }
        let Some(row) = tables.strategy(*id) else {
            continue;
        };
        if row.effect_round.is_some() {
            continue;
        }
        if matches!(
            row.category.as_str(),
            "ActiveCountable" | "JiCard" | "GetRongHuiCardOnRound"
        ) {
            continue;
        }
        if state
            .selection_round(*id)
            .map(|s| round > s)
            .unwrap_or(false)
        {
            state.counters.insert(*id, 0);
        }
    }
    let suan_entry = state.suan_ni.as_ref().map(|s| (s.id, s.selected));
    for entry in &state.strategies {
        let skip = entry.selected;
        if skip >= 1000 || skip <= 0 || suan_entry == Some((entry.id, skip)) {
            continue;
        }
        if (round as i64) > entry.id {
            state.counters.entry(skip).or_insert(0);
            state.temp_datas.entry(skip).or_insert(0);
        }
    }
    state.note_grants(hand, grants_from);
    Ok(())
}

/// effectRound arm per category. Evidenced: `AddCardPool` conditional grant
/// (12020/p0-zhang: 298 appears at R12, absent before and in all other
/// games), `GetRongHuiCardOnRound` grant + 421 pool add (17032 x2, 17010:
/// exact-round grants 3/3, 421 drawn later only in holder games). Cultivation
/// costs are explicit in every covered description: conditional
/// `减1修为` for `AddCardPool` only when the card is actually granted,
/// `修为减{countParam}` for `GetRongHuiCardOnRound`, and `减1修为` /
/// `修为减{countParam}` for scheduled `GetCardOnRound` grants, except 9001
/// which costs 5 for one card. `GetCardOnRound` tails: the 8
/// `获得1张2级` rows grant the already-starred `other_params[0]` id
/// (present in `CardTable`; hand stores starred ids, modelled as-is),
/// the 11 `返虚期融汇牌` refine bonuses (9001-9011) are hooked in
/// `global_env` `Refine` (+8 max HP / +8 chance for realm-6 subcategory-10
/// cards), 6018's R16 upgrade promotes hand/grid copies (handled in
/// `fire_round_start`, not here), and battle tails (7016
/// alias, 7061/7082 engine hooks) ride the battle fixture.
/// Normal+effR effR-frame counters value: battle → 0 (3012 [2,4] R5a
/// confirms over the arity alternative), else 1, except 23043 → 0
/// (passive victory-hook per desc, no effR event; 2 obs R4c-A + R6-A2)
/// and 7137 → 0 (codeless, no payload, no grants; 2 obs R9-W2 + R10-V2).
/// 23043 and 7137 settle in the seat-level battle and bottle hooks.
pub fn normal_effr_counter_value(row: &XianMoStrategy) -> i64 {
    if row.is_battle_effect || matches!(row.id, 23043 | 7137 | 7045 | 30018) {
        0
    } else {
        1
    }
}

/// A grant is due on the later of selection and effectRound. A positive
/// counter means it has already resolved, including two-card grants and
/// AddCardPool checks where the card was already in hand or deployed.
pub(super) fn settle_selected_cards(
    state: &mut XianMoState, row: &XianMoStrategy, round: u32,
    pool: Option<&mut crate::card_pool::CardPool>, hand: &mut Vec<i64>, grid: &[i64], exp: &mut i64,
) {
    if state.counters.get(&row.id).copied().unwrap_or(0) > 0 {
        return;
    }
    if row.effect_round.is_some_and(|due| round >= due) {
        let count = grant_round_cards(row, pool, hand, grid, exp);
        state.counters.insert(row.id, count);
        if let Some(&card) = row.other_params.first() {
            state.note_card(card);
        }
    } else if row.category == "GetCardOnRound" {
        state.counters.insert(row.id, 0);
    }
}

fn grant_round_cards(
    row: &XianMoStrategy, pool: Option<&mut crate::card_pool::CardPool>,
    hand: &mut Vec<i64>, grid: &[i64], exp: &mut i64,
) -> i64 {
    let card = row.other_params.first().copied().unwrap_or(0);
    if row.category == "AddCardPool" {
        let family = crate::cards::base_id(card);
        if !hand.iter().chain(grid).any(|&id| crate::cards::base_id(id) == family) {
            // Keep the previous direct grant for isolated callers and depleted
            // stock. The latter case is a simulation fallback, not a new draw.
            if let Some(pool) = pool {
                pool.take_strategy_guarantee(card);
            }
            hand.push(card);
            *exp -= 1;
        }
        return 1;
    }
    let count = row.count_param.unwrap_or(1).max(0);
    for _ in 0..count {
        hand.push(card);
    }
    // XianMoStrategyDesc_9001: the printed cost of 首山定岳剑 is 5
    // even though its grant and counter both remain 1.
    *exp -= if row.id == 9001 { 5 } else { count };
    count
}

pub(super) fn grant_ronghui_cards(
    row: &XianMoStrategy, pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>, hand: &mut Vec<i64>, exp: &mut i64,
) -> GlobalResult<()> {
    let pool_count = row.other_params.get(1).copied().unwrap_or(0);
    let Some(pool) = pool else {
        return Err(GlobalError::Unmodeled("xianmo pool add needs an attached card pool".into()));
    };
    pool.add_copies(RONGHUI_POOL_CARD_ID, pool_count, cards)?;
    let card = row.other_params.first().copied().unwrap_or(0);
    let count = row.count_param.unwrap_or(0).max(0);
    for _ in 0..count {
        hand.push(card);
    }
    *exp -= count;
    Ok(())
}

pub(crate) fn fire_effect_round(
    row: &XianMoStrategy,
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    hand: &mut Vec<i64>,
    grid: &mut [i64],
    extra_max_hp: &mut i64,
    exp: &mut i64,
    chance: &mut i64,
    level: i64,
    career: Option<i64>,
    sect: i64,
) -> GlobalResult<()> {
    match row.category.as_str() {
        "AddCardPool" | "GetCardOnRound" => {
            grant_round_cards(row, pool, hand, grid, exp);
            Ok(())
        }
        "GetRongHuiCardOnRound" => grant_ronghui_cards(row, pool, cards, hand, exp),
        "GetCardInstant" => {
            let card = row.other_params.first().copied().unwrap_or(0);
            for c in hand.iter_mut() {
                if *c == card {
                    *c += 10_000;
                }
            }
            for c in grid.iter_mut() {
                if *c == card {
                    *c += 10_000;
                }
            }
            Ok(())
        }
        "DaoYun" => {
            *exp -= 2;
            hand.push(DAOYUN_GRANT_CARD_ID);
            Ok(())
        }
        "Normal" => {
            if row.id == 28001 {
                let card = row.other_params.get(1).copied().unwrap_or(0);
                if card != 0 && !hand.contains(&card) && !grid.contains(&card) {
                    hand.push(card);
                }
                *extra_max_hp += row.other_params.first().copied().unwrap_or(0);
                return Ok(());
            }
            if row.id == 2037 {
                let Some(pool) = pool else {
                    return Err(GlobalError::Unmodeled(
                        "xianmo 2037 draw needs an attached card pool".into(),
                    ));
                };
                let draws = row.other_params.first().copied().unwrap_or(0).max(0);
                for _ in 0..draws {
                    hand.push(pool.ordinary(sect, career, level));
                }
                *chance += row.other_params.get(1).copied().unwrap_or(0);
                return Ok(());
            }
            if row.id == 8006 {
                for slice in [hand, grid] {
                    for c in slice.iter_mut() {
                        let base = crate::cards::base_id(*c);
                        if (430..=434).contains(&base) && crate::cards::card_star(*c) == 1 {
                            *c += 10_000;
                        }
                    }
                }
                return Ok(());
            }
            if row.id == 23053 || row.id == 7137 || row.id == 30018 {
                return Ok(());
            }
            // XianMoStrategyFunctions.IsXianMoStrategyEffective gates these
            // engine effects in battle. Match grants are applied separately.
            const BATTLE_GATES: &[i64] = &[
                3012, 7064, 7097, 7099, 7100, 7133, 7139, 23079, 30010, 30015, 30017,
                31001, 31002, 31003, 31004, 31005, 31006, 31007, 31009, 31010, 31011,
                31013, 31015, 31017, 31018, 31019, 31022, 31023, 31024, 31026, 31027,
                31028, 31029, 31030, 31031, 31033, 31034, 31035, 31037, 31038, 31039,
                31040, 31041, 31042, 31044, 31045, 31046, 31047, 31048, 31050,
            ];
            if row.id == 23043 || (row.is_battle_effect && BATTLE_GATES.contains(&row.id)) {
                Ok(())
            } else {
                Err(GlobalError::Unmodeled(format!(
                    "xianmo strategy {} (Normal) effectRound effect is unmodeled",
                    row.id
                )))
            }
        }
        other => Err(GlobalError::Unmodeled(format!(
            "xianmo strategy {} ({other}) effectRound effect is unmodeled",
            row.id
        ))),
    }
}
