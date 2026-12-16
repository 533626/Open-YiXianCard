//! Transform / economy / post-battle batch (the
//! `xianmo-fate-complete-and-transforms-batch` non-picker set):
//! `2005` (transform every hand card), `16020` / `16023` / `23074`
//! / `26003` (rightmost-hand transforms), `23052` (win-gated grid
//! upgrade), `7038` / `7011` (post-battle hooks, called from
//! `global_env/battle.rs`), and the `8006` 灵宠之力 round-start
//! transform + `effectRound` Lv2 upgrade (called from
//! `round.rs`). All transforms replace the source hand card with a
//! pool card (consuming one pool copy) and keep hand size
//! unchanged; the pick among candidates is uniform via the round
//! RNG, mirroring the trait-draw model. A missing source is
//! `IllegalAction` (client gate); a missing destination leaves the
//! source unchanged (the use/cooldown is still consumed, mirroring
//! trait-draw partials).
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
        c.sect == Some(sect) && !c.hidden && matches!(c.card_type, 0 | 3)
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
    hand.copy_from_slice(new_hand);
    grid.copy_from_slice(new_grid);
    state.note_seen(hand, grid);
    state.transformed_34001 = true;
    Ok(())
}

/// Uniform pick among pool entries matching `pred` (remaining > 0),
/// consuming one copy; `None` when nothing matches. Entries are
/// read directly (the trait-draw model), so neither-sect-nor-career
/// pool groups are not silently dropped.
fn pick_pool_entry(
    pool: &mut crate::card_pool::CardPool,
    pred: impl Fn(&crate::card_pool::PoolEntry, &CardInfo) -> bool,
    table: &crate::cards::CardTable,
    rng: &mut crate::offers::OfferRng,
) -> Option<i64> {
    let candidates: Vec<usize> = pool
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            e.remaining > 0
                && table
                    .get(e.card_id)
                    .map(|info| pred(e, info))
                    .unwrap_or(false)
        })
        .map(|(i, _)| i)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let pick = candidates[rng.below(candidates.len())];
    pool.entries[pick].remaining -= 1;
    Some(pool.entries[pick].card_id)
}

/// Rightmost hand index whose card satisfies `pred` (`None` when no
/// hand card matches).
fn rightmost_hand_slot(hand: &[i64], pred: impl Fn(i64) -> bool) -> Option<usize> {
    hand.iter()
        .rposition(|&c| c != 0 && pred(c))
}

/// `ActiveCountable` transform arms (called from `apply_use` after
/// the held / `countParam` checks). Pool/table presence is validated
/// before any mutation.
pub fn apply_transform_active(
    state: &mut XianMoState,
    strategy_id: i64,
    hand: &mut [i64],
    pool: Option<&mut crate::card_pool::CardPool>,
    rng: &mut crate::offers::OfferRng,
    used: i64,
) -> GlobalResult<()> {
    match strategy_id {
        2005 => {
            if hand.is_empty() {
                return Err(GlobalError::IllegalAction(
                    "xianmo 2005 needs a non-empty hand".into(),
                ));
            }
            let pool = pool_required(pool, 2005)?;
            for slot in hand.iter_mut() {
                let original = *slot;
                let candidates: Vec<usize> = pool
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.remaining > 0 && e.card_id != original)
                    .map(|(i, _)| i)
                    .collect();
                if !candidates.is_empty() {
                    let pick = candidates[rng.below(candidates.len())];
                    pool.entries[pick].remaining -= 1;
                    *slot = pool.entries[pick].card_id;
                }
            }
            state.counters.insert(strategy_id, used + 1);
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
            let table = cards_required(cards, 16020)?;
            let pool = pool_required(pool, 16020)?;
            let Some(slot) = rightmost_hand_slot(hand, |c| {
                table.get(c).map(|i| i.career.is_some()).unwrap_or(false)
            }) else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 16020 needs a career card in hand".into(),
                ));
            };
            if let Some(picked) = pick_pool_entry(
                pool,
                |e, _| e.sect == Some(sect) && e.min_realm == level,
                table,
                rng,
            ) {
                hand[slot] = picked;
            }
            state.counters.insert(strategy_id, round as i64);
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
            let upgradeable = |e: &crate::card_pool::PoolEntry| {
                table.contains(e.card_id + 10_000)
            };
            let preferred: Vec<usize> = pool
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.remaining > 0 && e.min_realm >= 3 && upgradeable(e))
                .map(|(i, _)| i)
                .collect();
            let candidates: Vec<usize> = if !preferred.is_empty() {
                preferred
            } else {
                pool
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.remaining > 0 && upgradeable(e))
                    .map(|(i, _)| i)
                    .collect()
            };
            if !candidates.is_empty() {
                let pick = candidates[rng.below(candidates.len())];
                pool.entries[pick].remaining -= 1;
                hand[slot] = pool.entries[pick].card_id + 10_000;
            }
            state.counters.insert(strategy_id, round as i64);
            Ok(())
        }
        23074 => {
            let table = cards_required(cards, 23074)?;
            let pool = pool_required(pool, 23074)?;
            if hand.is_empty() {
                return Err(GlobalError::IllegalAction(
                    "xianmo 23074 needs a non-empty hand".into(),
                ));
            }
            let slot = rng.below(hand.len());
            if let Some(picked) = pick_pool_entry(
                pool,
                |e, info| e.min_realm == level && info.name.contains("火灵"),
                table,
                rng,
            ) {
                hand[slot] = picked;
            }
            state.counters.insert(strategy_id, round as i64);
            Ok(())
        }
        26003 => {
            let table = cards_required(cards, 26003)?;
            let pool = pool_required(pool, 26003)?;
            let Some(slot) = rightmost_hand_slot(hand, |c| {
                table.get(c).map(|i| i.sect.is_some()).unwrap_or(false)
            }) else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 26003 needs a sect card in hand".into(),
                ));
            };
            let source = hand[slot];
            let source_base = crate::cards::base_id(source);
            let star_off = (crate::cards::card_star(source) - 1) * 10_000;
            let source_realm = table.realm(source);
            let candidates: Vec<usize> = pool
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    e.remaining > 0
                        && e.sect == Some(sect)
                        && e.min_realm == source_realm
                        && e.card_id != source_base
                        && table
                            .get(e.card_id)
                            .map(|i| i.realm == source_realm)
                            .unwrap_or(false)
                        && table.contains(e.card_id + star_off)
                })
                .map(|(i, _)| i)
                .collect();
            if !candidates.is_empty() {
                let pick = candidates[rng.below(candidates.len())];
                pool.entries[pick].remaining -= 1;
                hand[slot] = pool.entries[pick].card_id + star_off;
            } else {
                let mut fallback: Vec<i64> = table
                    .names_by_id().into_keys()
                    .filter(|&id| {
                        crate::cards::card_star(id) == 1
                            && id != source_base
                            && table
                                .get(id)
                                .map(|i| i.sect == Some(sect) && i.realm == source_realm)
                                .unwrap_or(false)
                            && table.contains(id + star_off)
                    })
                    .collect();
                fallback.sort_unstable();
                if !fallback.is_empty() {
                    let picked = fallback[rng.below(fallback.len())];
                    hand[slot] = picked + star_off;
                }
            }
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
            .map(|i| i.name.contains("掌"))
            .unwrap_or(false);
        if is_palm {
            *slot += 10_000;
        }
    }
}

/// `7011` post-battle: adjacent to card 19 in the grid — a cloud
/// sword neighbor pays `exp -= 1` and draws 1 cloud sword; a crazy
/// sword neighbor pays `exp -= 1` and draws 1 crazy sword (both can
/// fire). Adjacency is grid index `i ± 1`. Skipped entirely without
/// the strategy, a card table, or a pool (no partial pay).
pub fn apply_post_battle_7011(
    state: &XianMoState,
    cards: Option<&crate::cards::CardTable>,
    pool: Option<&mut crate::card_pool::CardPool>,
    grid: &[i64],
    hand: &mut Vec<i64>,
    exp: &mut i64,
    rng: &mut crate::offers::OfferRng,
) {
    if !state.held().contains(&7011) {
        return;
    }
    let (Some(table), Some(pool)) = (cards, pool) else {
        return;
    };
    let name_is = |c: i64, token: &str| {
        c != 0
            && table
                .get(c)
                .map(|i| i.name.contains(token))
                .unwrap_or(false)
    };
    let mut has_cloud = false;
    let mut has_crazy = false;
    for (i, &c) in grid.iter().enumerate() {
        if crate::cards::base_id(c) != 19 {
            continue;
        }
        if i > 0 {
            if name_is(grid[i - 1], "云剑") {
                has_cloud = true;
            }
            if name_is(grid[i - 1], "狂剑") {
                has_crazy = true;
            }
        }
        if i + 1 < grid.len() {
            if name_is(grid[i + 1], "云剑") {
                has_cloud = true;
            }
            if name_is(grid[i + 1], "狂剑") {
                has_crazy = true;
            }
        }
    }
    if has_cloud {
        *exp -= 1;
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
    if has_crazy {
        *exp -= 1;
        if let Some(c) = super::trait_draws::draw_matching(
            pool,
            table,
            |i: &CardInfo| i.name.contains("狂剑"),
            None,
            false,
            None,
            rng,
        ) {
            hand.push(c);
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
