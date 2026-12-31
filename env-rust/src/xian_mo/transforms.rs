//! Transform / economy / post-battle batch (the
//! `xianmo-fate-complete-and-transforms-batch` non-picker set):
//! `2005` (transform every hand card), `16020` / `16023` / `23074`
//! / `26003` (rightmost-hand transforms), `23052` (win-gated grid
//! upgrade), `7038` / `7011` (post-battle hooks, called from
//! `global_env/battle.rs`), and the `8006` 灵宠之力 round-start
//! transform + `effectRound` Lv2 upgrade (called from
//! `round.rs`). Hand size is unchanged. 2005 and 16020 generate first-star
//! faces, 16023 generates a second-star card. None debits physical copies.
//! 26003 can spend its cooldown with only career cards in hand.
//!
//! Evidence: `XianMoStrategyConfig` + `localization.json`
//! `XianMoStrategyDesc_*` and `UseXianMoStrategyPanel.CanUseXianMoStrategy`
//! gates (2005 hand non-empty, 16020/16023 career card in hand)
//! (Steam build 26776454). Server-side transform distributions are
//! unwitnessed by traces, so uniformity is recorded as a hypothesis.

use crate::cards::CardInfo;
use crate::global_env::{GlobalError, GlobalResult};

use super::*;

/// `ActiveCountable` transform id in this file (`2005`).
pub fn is_transform_active_id(id: i64) -> bool {
    matches!(id, 2005)
}

/// `ActiveCoolDown` transform ids in this file.
pub fn is_transform_cooldown_id(id: i64) -> bool {
    matches!(id, 16020 | 16023 | 23074 | 26003)
}

fn pool_required(
    pool: Option<&mut crate::card_pool::CardPool>,
    id: i64,
) -> GlobalResult<&mut crate::card_pool::CardPool> {
    pool.ok_or_else(|| {
        GlobalError::Unmodeled(format!("xianmo {id} effect needs an attached card pool"))
    })
}

fn cards_required(
    cards: Option<&crate::cards::CardTable>,
    id: i64,
) -> GlobalResult<&crate::cards::CardTable> {
    cards.ok_or_else(|| {
        GlobalError::Unmodeled(format!("xianmo {id} effect needs an attached card table"))
    })
}

/// XianMoStrategyDesc_34001. Three paid inventories (61 slots) preserve
/// rank before the four upgrades, which can hit the same slot twice.
/// Equal weights within legal choices are a simulation assumption.
pub(crate) fn transform_34001(
    tables: &XianMoTables,
    state: &mut XianMoState,
    character: i64,
    cards: Option<&crate::cards::CardTable>,
    hand: &mut [i64],
    grid: &mut [i64],
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<()> {
    let table = cards_required(cards, 34001)?;
    let upgrades = tables.strategy(34001).and_then(|r| r.other_params.get(1))
        .ok_or_else(|| GlobalError::Unmodeled("34001 needs upgrade count".into()))?;
    let sect = character / 1_000_000;
    let mut pools: [Vec<i64>; 6] = Default::default();
    for id in table.star1_ids_where(|c| {
        c.sect == Some(sect)
            && !c.hidden
            && c.owner.is_none()
            && c.subcategory == 0
            && c.available_in_season(crate::global_env::XIAN_MO_SEASON_MECHANISM)
            && matches!(c.card_type, 0 | 3)
            && (1..=5).contains(&c.realm)
    }) {
        pools[table.realm(id) as usize].push(id);
    }
    let mut stock = [hand as &[i64], grid].concat();
    for card in stock.iter_mut().filter(|id| **id != 0) {
        let level = table.realm(*card);
        if !(1..=5).contains(&level) {
            return Err(GlobalError::Unmodeled(format!("34001 source realm {level}")));
        }
        let realm = level as usize + rng.below(if level == 5 { 1 } else { 2 });
        let rarity = table.get(*card).expect("source realm checked").rarity;
        let ids: Vec<_> = pools[realm].iter().map(|base| base + rarity * 10_000)
            .filter(|id| table.get(*id).is_some_and(|info| info.rarity == rarity)).collect();
        *card = *ids.get(rng.below(ids.len()))
            .ok_or_else(|| GlobalError::Unmodeled("34001 missing rank".into()))?;
    }
    for _ in 0..*upgrades {
        let eligible: Vec<_> = stock.iter().enumerate()
            .filter_map(|(i, &id)| crate::cards::hand_fuse_valid(table, id).then_some(i))
            .collect();
        if eligible.is_empty() {
            break;
        }
        stock[eligible[rng.below(eligible.len())]] += 10_000;
    }
    let (new_hand, new_grid) = stock.split_at(hand.len());
    state.note_seen(hand, grid);
    for &card in &stock {
        state.note_derived(card);
    }
    hand.copy_from_slice(new_hand);
    grid.copy_from_slice(new_grid);
    state.transformed_34001 = true;
    Ok(())
}

/// Record results only after a successful use, independent of candidate generation.
fn note_hand_changes(state: &mut XianMoState, before: &[i64], after: &[i64]) {
    state.note_seen(before, &[]);
    for (&old, &new) in before.iter().zip(after) {
        if old != new {
            state.note_derived(new);
        }
    }
}

/// Rightmost hand index whose card satisfies `pred` (`None` when no
/// hand card matches).
fn rightmost_hand_slot(hand: &[i64], pred: impl Fn(i64) -> bool) -> Option<usize> {
    hand.iter()
        .rposition(|&c| c != 0 && pred(c))
}

// S10: 2005 can produce either transfer face (r-9087a308d75868f2 step 190).
// Keep the stock key only for excluding the source, including upgrades.
pub(super) fn hand_faces(
    table: &crate::cards::CardTable,
    sect: i64,
    career: Option<i64>,
    level: i64,
    exact: bool,
) -> Vec<i64> {
    table.star1_ids_where(|c| {
        !c.hidden && c.rarity == 0 && c.available_in_season(crate::global_env::XIAN_MO_SEASON_MECHANISM)
            && (1..=level).contains(&c.realm) && (!exact || c.realm == level)
            && ((c.sect == Some(sect) && c.subcategory == 0)
                || (career.is_some() && c.career == career && c.sect.is_none()
                    && matches!(c.subcategory, 0 | 5 | crate::cards::TRANSFER)))
    })
}

/// `ActiveCountable` transform arms after the held / `countParam` checks.
pub fn apply_transform_active(
    state: &mut XianMoState,
    strategy_id: i64,
    hand: &mut [i64],
    cards: Option<&crate::cards::CardTable>,
    career: Option<i64>,
    level: i64,
    sect: i64,
    rng: &mut crate::offers::OfferRng,
    used: i64,
) -> GlobalResult<()> {
    match strategy_id {
        2005 => {
            let before = hand.to_vec();
            if hand.is_empty() {
                return Err(GlobalError::IllegalAction(
                    "xianmo 2005 needs a non-empty hand".into(),
                ));
            }
            let table = cards_required(cards, 2005)?;
            let faces = hand_faces(table, sect, career, level, false);
            let family = |id| crate::cards::pool_key(table, id, crate::global_env::XIAN_MO_SEASON_MECHANISM);
            let mut replacements = Vec::with_capacity(hand.len());
            for &old in hand.iter() {
                let source = family(old);
                let choices: Vec<_> = faces.iter().copied().filter(|&c| family(c) != source).collect();
                if choices.is_empty() {
                    return Err(GlobalError::IllegalAction("xianmo 2005 has no other family".into()));
                }
                replacements.push(choices[rng.below(choices.len())]);
            }
            hand.copy_from_slice(&replacements);
            state.counters.insert(strategy_id, used + 1);
            note_hand_changes(state, &before, hand);
            Ok(())
        }
        _ => unreachable!("apply_transform_active is gated on is_transform_active_id"),
    }
}


/// `ActiveCoolDown` transform arms (called from `apply_use` after
/// the held / cooldown checks; `counters[id]` stores the use round).
pub fn apply_transform_cooldown(
    state: &mut XianMoState,
    round: u32,
    strategy_id: i64,
    hand: &mut [i64],
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    level: i64,
    sect: i64,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<()> {
    match strategy_id {
        16020 => {
            let before = hand.to_vec();
            let table = cards_required(cards, 16020)?;
            let Some(slot) = rightmost_hand_slot(hand, |c| {
                table.get(c).map(|i| i.career.is_some()).unwrap_or(false)
            }) else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 16020 needs a career card in hand".into(),
                ));
            };
            let choices = hand_faces(table, sect, None, level, true);
            if choices.is_empty() {
                return Err(GlobalError::IllegalAction("xianmo 16020 has no same-realm sect card".into()));
            }
            hand[slot] = choices[rng.below(choices.len())];
            state.counters.insert(strategy_id, round as i64);
            note_hand_changes(state, &before, hand);
            Ok(())
        }
        16023 => {
            let table = cards_required(cards, 16023)?;
            let pool = pool_required(pool, 16023)?;
            let Some(slot) = rightmost_hand_slot(hand, |c| {
                table.get(c).map(|i| i.career.is_some()).unwrap_or(false)
            }) else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 16023 needs a career card in hand".into(),
                ));
            };
            // S10: prefer Jindan and above only within the player's realm.
            let family = |c| crate::cards::pool_key(table, c, crate::global_env::XIAN_MO_SEASON_MECHANISM);
            let source = family(hand[slot]);
            let mut candidates: Vec<_> = pool.entries.iter().enumerate()
                .filter(|(i, e)| pool.in_catalog(*i) && e.min_realm <= level
                    && crate::cards::card_star(e.card_id) == 1 && family(e.card_id) != source
                    && table.get(e.card_id + 10_000).is_some_and(|c| c.realm <= level)
                    && table.get(e.card_id).is_some_and(|c| !c.hidden && c.owner.is_none()))
                .map(|(_, e)| (e.card_id, e.min_realm))
                .collect();
            if candidates.iter().any(|&(_, realm)| realm >= 3) {
                candidates.retain(|&(_, realm)| realm >= 3);
            }
            if candidates.is_empty() {
                return Err(GlobalError::IllegalAction("xianmo 16023 has no second-star candidates".into()));
            }
            state.note_seen(hand, &[]);
            hand[slot] = candidates[rng.below(candidates.len())].0 + 10_000;
            state.note_derived(hand[slot]);
            state.counters.insert(strategy_id, round as i64);
            Ok(())
        }
        23074 => {
            let table = cards_required(cards, 23074)?;
            let slots: Vec<_> = hand.iter().enumerate()
                .filter_map(|(i, &c)| (1..=5).contains(&table.realm(c)).then_some(i))
                .collect();
            if slots.is_empty() {
                return Err(GlobalError::IllegalAction(
                    "xianmo 23074 needs a hand card with a realm".into(),
                ));
            }
            let slot = slots[rng.below(slots.len())];
            let source_realm = table.realm(hand[slot]);
            // S10 化炎 generates a same-realm face without debiting draw stock.
            let faces = table.star1_ids_where(|c| {
                c.realm == source_realm && c.sect == Some(3) && c.subcategory == 0
                    && !c.hidden && c.available_in_season(crate::global_env::XIAN_MO_SEASON_MECHANISM)
                    && c.name.contains("火灵")
            });
            if faces.is_empty() {
                return Err(GlobalError::IllegalAction("xianmo 23074 has no same-realm fire card".into()));
            }
            hand[slot] = faces[rng.below(faces.len())];
            state.counters.insert(strategy_id, round as i64);
            Ok(())
        }
        26003 => {
            let table = cards_required(cards, 26003)?;
            let Some(slot) = rightmost_hand_slot(hand, |c| {
                table.get(c).map(|i| i.sect.is_some()).unwrap_or(false)
            }) else {
                if !hand.is_empty() && hand.iter().all(|&c| table.get(c).is_some_and(|i| i.career.is_some())) {
                    state.counters.insert(strategy_id, round as i64);
                    return Ok(());
                }
                return Err(GlobalError::IllegalAction(
                    "xianmo 26003 needs a sect card in hand".into(),
                ));
            };
            let pool = pool_required(pool, 26003)?;
            let source = hand[slot];
            state.note_seen(hand, &[]);
            let source_base = crate::cards::base_id(source);
            let star_off = (crate::cards::card_star(source) - 1) * 10_000;
            let source_realm = table.realm(source);
            // 26003 prefers live stock without drawing from it. Keep the
            // physical-copy weights, even when a scroll stocked a higher star.
            let eligible: Vec<_> = pool.live_entries()
                .filter(|e| e.sect == Some(sect) && e.min_realm == source_realm)
                .filter_map(|e| {
                    let base = crate::cards::base_id(e.card_id);
                    let target = base + star_off;
                    (base != source_base && table.realm(e.card_id) == source_realm
                        && table.get(target).is_some_and(|i| i.realm == source_realm))
                        .then_some((target, e.remaining))
                })
                .collect();
            if let Some(i) = super::pick_weighted(&eligible, rng) {
                hand[slot] = eligible[i].0;
            } else {
                let mut fallback: Vec<i64> = table
                    .star1_ids()
                    .iter()
                    .copied()
                    .filter(|&id| {
                        id != source_base
                            && table.get(id).is_some_and(|i| {
                                i.sect == Some(sect)
                                    && i.realm == source_realm
                                    && !i.hidden
                                    && i.owner.is_none()
                                    && i.subcategory == 0
                                    && i.available_in_season(
                                        crate::global_env::XIAN_MO_SEASON_MECHANISM,
                                    )
                            })
                            // Some dream variants change realm at the next grade.
                            && table
                                .get(id + star_off)
                                .is_some_and(|u| u.realm == source_realm && u.rarity == star_off / 10_000)
                    })
                    .collect();
                fallback.sort_unstable();
                if !fallback.is_empty() {
                    let picked = fallback[rng.below(fallback.len())];
                    hand[slot] = picked + star_off;
                }
            }
            state.note_derived(hand[slot]);
            state.counters.insert(strategy_id, round as i64);
            Ok(())
        }
        _ => unreachable!("apply_transform_cooldown is gated on is_transform_cooldown_id"),
    }
}

/// `7038` post-battle: every Lv1 (1-star) grid card whose name
/// contains `掌` is promoted to Lv2 (`+10000`). No-op without the
/// strategy or a card table. Called from `global_env/battle.rs`
/// after each real battle (winner and loser alike).
pub fn apply_post_battle_7038(
    state: &XianMoState,
    cards: Option<&crate::cards::CardTable>,
    grid: &mut [i64],
) {
    if !state.held().contains(&7038) {
        return;
    }
    let Some(table) = cards else {
        return;
    };
    for slot in grid.iter_mut() {
        if *slot == 0 || crate::cards::card_star(*slot) != 1 {
            continue;
        }
        let is_palm = table
            .get(*slot)
            .is_some_and(|i| i.name.contains("掌") && !i.no_upgrade)
            && table.contains(*slot + 10_000);
        if is_palm {
            *slot += 10_000;
        }
    }
}

/// `7011` post-battle: adjacent to card 19 in the grid — a cloud
/// sword neighbor pays `exp -= 1` and draws 1 cloud sword; a crazy
/// sword neighbor pays `exp -= 1` and draws 1 crazy sword (both can
/// fire). On the full board slots one and eight are adjacent. The exp
/// pay lands even when the pool is unobserved (HF battle-window
/// evidence); only the draw needs a pool. A hand over the cap skips
/// both pay and draw, using the unified seat hand cap
/// (`effective_hand_cap_for_seat`: base 12 + strategy/permanent cap
/// bonuses). The cap is inclusive, matching the natural-draw window:
/// a hand exactly at the cap still pays (and draws) once.
pub fn apply_post_battle_7011(
    state: &XianMoState,
    cards: Option<&crate::cards::CardTable>,
    pool: Option<&mut crate::card_pool::CardPool>,
    grid: &[i64],
    hand: &mut Vec<i64>,
    exp: &mut i64,
    rng: &mut crate::offers::OfferRng,
) {
    let cap = super::effective_hand_cap(None, state);
    apply_post_battle_7011_resolved(state, cards, pool, grid, hand, exp, rng, cap, 0);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_post_battle_7011_resolved(
    state: &XianMoState,
    cards: Option<&crate::cards::CardTable>,
    pool: Option<&mut crate::card_pool::CardPool>,
    grid: &[i64],
    hand: &mut Vec<i64>,
    exp: &mut i64,
    rng: &mut crate::offers::OfferRng,
    cap: usize,
    engine_neighbor_mask: i64,
) {
    if !state.held().contains(&7011) {
        return;
    }
    let Some(table) = cards else {
        return;
    };
    let mut pool = pool;
    let qin = state.held().contains(&7049);
    let crazy = |info: &CardInfo| info.name.contains("狂剑") || (qin && info.career == Some(3));
    let (has_cloud, has_crazy) = if (engine_neighbor_mask & 4) != 0 {
        ((engine_neighbor_mask & 1) != 0, (engine_neighbor_mask & 2) != 0)
    } else {
        let mut cloud = false;
        let mut frenzy = false;
        for (i, &c) in grid.iter().enumerate() {
            if crate::cards::base_id(c) != 19 {
                continue;
            }
            // A partial input leaves the unprovided physical slots empty.
            for neighbor in [(i + 7) % 8, (i + 1) % 8] {
                if let Some(info) = grid.get(neighbor).filter(|&&id| id != 0).and_then(|&id| table.get(id)) {
                    cloud |= info.name.contains("云剑");
                    // Fallback when no engine battle ran; pool candidates keep their own type.
                    frenzy |= crazy(info);
                }
            }
        }
        (cloud, frenzy)
    };
    let mut hand_count = hand.len();
    if has_cloud && hand_count <= cap {
        *exp -= 1;
        hand_count += 1;
        if let Some(pool) = pool.as_deref_mut() {
            if let Some(c) = super::trait_draws::draw_matching(
                pool,
                table,
                |i: &CardInfo| i.name.contains("云剑"),
                None,
                false,
                None,
                rng,
            ) {
                hand.push(c);
            }
        }
    }
    if has_crazy && hand_count <= cap {
        *exp -= 1;
        if let Some(pool) = pool {
            if let Some(c) = super::trait_draws::draw_matching(
                pool,
                table,
                crazy,
                None,
                false,
                None,
                rng,
            ) {
                hand.push(c);
            }
        }
    }
}

/// `8006` round-start transform: the tracked 灵宠之力 card
/// (`pet8006_base`) in hand/grid is randomly changed into another
/// `430..=434` card, preserving star. No-op without 8006/tracked
/// card. Called from `fire_round_start`.
pub fn apply_8006_round_start(
    state: &mut XianMoState,
    hand: &mut [i64],
    grid: &mut [i64],
    rng: &mut crate::offers::OfferRng,
) {
    if !state.held().contains(&8006) || state.pet8006_base == 0 {
        return;
    }
    let tracked = state.pet8006_base;
    let mut slots: Vec<(bool, usize)> = Vec::new();
    for (i, &c) in hand.iter().enumerate() {
        if c != 0 && crate::cards::base_id(c) == tracked {
            slots.push((true, i));
        }
    }
    for (i, &c) in grid.iter().enumerate() {
        if c != 0 && crate::cards::base_id(c) == tracked {
            slots.push((false, i));
        }
    }
    if slots.is_empty() {
        return;
    }
    let others: Vec<i64> = (430..=434).filter(|&c| c != tracked).collect();
    let new_base = others[rng.below(others.len())];
    for (in_hand, i) in slots {
        let cur = if in_hand { hand[i] } else { grid[i] };
        let star_off = (crate::cards::card_star(cur) - 1) * 10_000;
        if in_hand {
            hand[i] = new_base + star_off;
        } else {
            grid[i] = new_base + star_off;
        }
    }
    state.pet8006_base = new_base;
}

/// `8006` `effectRound` upgrade: the pet-set card is promoted to
/// Lv2 (star 2). The `fire_effect_round` arm in `round.rs` inlines
/// the same pet-set scan (it has no `XianMoState` to read the
/// tracked base); this helper (tracked-base aware) is kept for
/// callers that do hold the state.
pub fn apply_8006_effect_round(
    state: &XianMoState,
    hand: &mut [i64],
    grid: &mut [i64],
) {
    let tracked = state.pet8006_base;
    if tracked == 0 {
        return;
    }
    for slice in [hand, grid] {
        for c in slice.iter_mut() {
            if *c != 0
                && crate::cards::base_id(*c) == tracked
                && crate::cards::card_star(*c) == 1
            {
                *c += 10_000;
            }
        }
    }
}
