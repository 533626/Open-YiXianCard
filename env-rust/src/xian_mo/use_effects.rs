//! Evidenced ActiveCountable uses and Normal match effects (the
//! `xianmo-active-normal-economy-batch`), kept separate from
//! `actions.rs` so no file approaches the 1500-line health budget.
//!
//! Evidence: `XianMoStrategyConfig` otherParams + `localization.json`
//! descriptions, `UseXianMoStrategyPanel.CanUseXianMoStrategy` client
//! gates (15021/25004, 15020, 2036, 16013, 24012), `CardPanel.cs`
//! refine hooks (22002/22003, threshold grants via `ModifyReplaceChance`
//! / `AddMaxHp`), and the established whole-match draw / pool / upgrade
//! patterns (`draw`, `add_copies`, `+10000` promotion). Server-side
//! `UseXianMoStrategyReq` effects beyond the description + client gates
//! are unwitnessed by traces on the wire for these rows, so every
//! unmodelable variant stays fail-closed (`Unmodeled` / `IllegalAction`).

use crate::global_env::{GlobalError, GlobalResult};

use super::actions::validate_pool_adds;
use super::*;

/// 【KEYWORD_常规牌】 membership: catalogued under the 门派 (sect) or
/// 副职 (career) directory (`CardKeywordDesc_常规牌`: apart from
/// 机缘/秘术, character-exclusive and mutant cards, cards otherwise
/// not in the catalog). In `CardInfo` terms: `sect`/ `career` set and
/// not hidden. Character-exclusive cards carry no owner field in
/// `CardInfo`, so that exclusion has no consumer-side check here —
/// player-held grid/hand cards of their own pool are unaffected in
/// practice (other players' exclusives never enter this seat).
pub(crate) fn is_normal_keyword_card(table: &crate::cards::CardTable, card: i64) -> bool {
    if card == 0 {
        return false;
    }
    match table.get(card) {
        Some(info) => !info.hidden && (info.sect.is_some() || info.career.is_some()),
        None => false,
    }
}

/// Random hand-then-grid upgrade slot matching `pred` (18004 order):
/// every upgrade consumes one round-RNG pick among the candidates.
fn random_upgrade_slot(
    hand: &[i64],
    grid: &[i64],
    pred: impl Fn(i64) -> bool,
    rng: &mut crate::offers::OfferRng,
) -> Option<(bool, usize)> {
    let mut slots: Vec<(bool, usize)> = Vec::new();
    for (i, &c) in hand.iter().enumerate() {
        if pred(c) {
            slots.push((true, i));
        }
    }
    for (i, &c) in grid.iter().enumerate() {
        if pred(c) {
            slots.push((false, i));
        }
    }
    if slots.is_empty() {
        None
    } else {
        Some(slots[rng.below(slots.len())])
    }
}

/// First grid slot matching `pred` (grid order, 15021 pattern).
fn first_grid_slot(grid: &[i64], pred: impl Fn(i64) -> bool) -> Option<usize> {
    grid.iter().position(|&c| pred(c))
}

/// New-batch `ActiveCountable` ids handled by [`apply_new_active`]
/// (single source; `check_selectable` / `apply_use` mirror this list).
pub(crate) fn is_new_active_id(id: i64) -> bool {
    matches!(
        id,
        33010 | 30028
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
            | 24008
            | 25012
            | 23057
    )
}

/// New-batch `ActiveCoolDown` ids handled by [`apply_new_cooldown`]
/// (26002 refine upgrade, 26005 rightmost-removal, 7075 post-sword
/// removal, 7044 216<->217 toggle). `check_selectable` / `apply_use`
/// mirror this list.
pub(crate) fn is_new_cooldown_id(id: i64) -> bool {
    matches!(id, 26002 | 26005 | 7075 | 7044)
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

/// `otherParams[idx]` with fallback.
pub fn op_param(tables: &XianMoTables, id: i64, idx: usize, fallback: i64) -> i64 {
    tables
        .strategy(id)
        .and_then(|r| r.other_params.get(idx).copied())
        .unwrap_or(fallback)
}

/// Draw one sect card preferring YuanYing entries (15014 / 25007 and
/// the 15001 shape): available sect entries with `min_realm >= 4`
/// first (pool-group model: the entry card's realm), else any sect
/// card up to the seat's realm. Pool presence is validated by callers.
fn draw_sect_prefer_yuanying(
    pool: &mut crate::card_pool::CardPool,
    sect: i64,
    level: i64,
    rng: &mut crate::offers::OfferRng,
) -> Option<i64> {
    pool.draw_matching(Some(rng), |e| e.sect == Some(sect) && e.min_realm == 4)
        .or_else(|| pool.draw(Some(sect), None, level))
}

/// Active-use arms for the new-batch `ActiveCountable` ids. Called from
/// `apply_use` after the held / `countParam` checks; `used` is the
/// pre-use counter value. Every fallible validation runs before any
/// mutation (protocol.rs error-path purity), mirroring the existing
/// arms in `actions.rs`.
pub(crate) fn apply_new_active(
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
    level: i64,
    sect: i64,
    rng: &mut crate::offers::OfferRng,
    used: i64,
) -> GlobalResult<()> {
    let row = tables
        .strategy(strategy_id)
        .expect("apply_new_active caller validated the row");
    match strategy_id {
        22002 => {
            let Some(cost) = tables.use_life_cost(22002) else {
                return Err(GlobalError::Unmodeled(
                    "xianmo 22002 life cost is unmodeled".into(),
                ));
            };
            let pay = cost.base + cost.extra_per_use * used;
            if cost.floor_one {
                *life = (*life - pay).max(1);
            } else {
                *life -= pay;
            }
            state.chance_cap_delta += 10;
            let (refines, _amount) = tables
                .refine_bonus(22002)
                .map(|b| (b.refines, b.amount))
                .unwrap_or((
                    row.other_params.get(1).copied().unwrap_or(7),
                    row.other_params.get(2).copied().unwrap_or(2),
                ));
            state.refine_chance_remaining = refines;
            state.refine_chance_round = round;
        }
        22003 => {
            let Some(cost) = tables.use_life_cost(22003) else {
                return Err(GlobalError::Unmodeled(
                    "xianmo 22003 life cost is unmodeled".into(),
                ));
            };
            let pay = cost.base + cost.extra_per_use * used;
            if cost.floor_one {
                *life = (*life - pay).max(1);
            } else {
                *life -= pay;
            }
            let (refines, _amount) = tables
                .refine_bonus(22003)
                .map(|b| (b.refines, b.amount))
                .unwrap_or((
                    row.other_params.get(1).copied().unwrap_or(7),
                    row.other_params.get(2).copied().unwrap_or(2),
                ));
            state.refine_maxhp_remaining = refines;
            state.refine_maxhp_round = round;
        }
        2002 => {
            let pool = pool_required(pool, 2002)?;
            *chance += row.other_params.first().copied().unwrap_or(1);
            let draws = row.other_params.get(1).copied().unwrap_or(1).max(0);
            for _ in 0..draws {
                hand.push(pool.draw_matching(Some(rng), |e| {
                    e.sect == Some(sect) && e.min_realm == level
                }).unwrap_or(-1));
            }
        }
        2012 => {
            state.next_breakthrough_reduction += row.other_params.first().copied().unwrap_or(5);
        }
        2016 => {
            let pool = pool_required(pool, 2016)?;
            *chance += row.other_params.get(1).copied().unwrap_or(0);
            let bump = row.other_params.first().copied().unwrap_or(4);
            for i in 0..pool.entries.len() {
                if pool.entries[i].min_realm == level && pool.belongs(i) {
                    pool.add_stock(i, bump);
                }
            }
        }
        2036 => {
            let table = cards_required(cards, 2036)?;
            let pred = |c: i64| {
                c != 0
                    && table.contains(c + 10_000)
                    && table
                        .get(c)
                        .map(|i| {
                            i.realm == 1
                                && !i.no_upgrade
                                && !i.hidden
                                && is_normal_keyword_card(table, c)
                        })
                        .unwrap_or(false)
            };
            let preferred = |c| pred(c) && crate::cards::card_star(c) == 2;
            let Some((in_hand, i)) = random_upgrade_slot(hand, grid, preferred, rng)
                .or_else(|| random_upgrade_slot(hand, grid, pred, rng)) else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 2036 needs an upgradeable LianQi normal card in hand/grid".into(),
                ));
            };
            if in_hand {
                hand[i] += 10_000;
            } else {
                grid[i] += 10_000;
            }
        }
        7062 => {
            let pool = pool_required(pool, 7062)?;
            *chance /= 2;
            pool.remove_realm(2);
        }
        7070 => {
            *exp -= 3;
            for &c in row.other_params.iter() {
                hand.push(c);
            }
        }
        15014 | 25007 => {
            let pool = pool_required(pool, strategy_id)?;
            *exp -= 1;
            *chance += 1;
            if let Some(c) = draw_sect_prefer_yuanying(pool, sect, level, rng) {
                hand.push(c);
            }
        }
        15020 => {
            let table = cards_required(cards, 15020)?;
            let pred = |c: i64| {
                c != 0
                    && table.contains(c + 10_000)
                    && table
                        .get(c)
                        .map(|i| (i.realm == 4 || i.realm == 5) && !i.no_upgrade)
                        .unwrap_or(false)
            };
            let Some((in_hand, i)) = random_upgrade_slot(hand, grid, pred, rng) else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 15020 needs an upgradeable YuanYing/HuaShen card in hand/grid".into(),
                ));
            };
            if in_hand {
                hand[i] += 10_000;
            } else {
                grid[i] += 10_000;
            }
        }
        15025 => {
            *extra_max_hp += round as i64;
        }
        15026 => {
            let base = row.other_params.first().copied().unwrap_or(3);
            *chance += (round as i64 - base).max(0);
        }
        16013 => {
            let table = cards_required(cards, 16013)?;
            let pred = |c: i64| {
                c != 0
                    && table
                        .get(c)
                        .map(|i| i.card_type == crate::cards::CARD_TYPE_SUSTAIN && !i.no_upgrade)
                        .unwrap_or(false)
            };
            let Some(i) = first_grid_slot(grid, pred) else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 16013 needs an upgradeable Sustain card in the grid".into(),
                ));
            };
            grid[i] += 10_000;
        }
        16018 => {
            let table = cards_required(cards, 16018)?;
            let pred = |c: i64| {
                c != 0
                    && table
                        .get(c)
                        .map(|i| i.career.is_some() && !i.no_upgrade)
                        .unwrap_or(false)
            };
            let Some(i) = first_grid_slot(grid, pred) else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 16018 needs an upgradeable career card in the grid".into(),
                ));
            };
            grid[i] += 10_000;
        }
        16021 => {
            *exp -= 4;
            for &c in row.other_params.iter() {
                hand.push(c);
            }
        }
        16025 => {
            let lo = row.other_params.first().copied().unwrap_or(5);
            let hi = row.other_params.get(1).copied().unwrap_or(10);
            let span = hi - lo + 1;
            if span <= 0 {
                return Err(GlobalError::Unmodeled(format!(
                    "xianmo 16025 range {lo}..={hi} is inverted"
                )));
            }
            *chance += lo + rng.below(span as usize) as i64;
        }
        23067 => {
            let half = *chance / 2;
            let cap = row.other_params.first().copied().unwrap_or(15);
            *chance += half.min(cap);
        }
        24001 => {
            if level >= 5 {
                *exp += row.other_params.get(1).copied().unwrap_or(1);
                state.physique_cap_bonus += row.other_params.get(2).copied().unwrap_or(4);
            } else {
                state.next_breakthrough_reduction += row.other_params.first().copied().unwrap_or(5);
            }
        }
        24005 => {
            let pool = pool_required(pool, 24005)?;
            if let Some(c) = pool.draw_matching(Some(rng), |e| {
                e.sect == Some(sect) && e.min_realm == level
            }) {
                hand.push(c);
            }
        }
        24007 => {
            let table = cards_required(cards, 24007)?;
            let first = grid.first().copied().unwrap_or(0);
            let is_normal = is_normal_keyword_card(table, first);
            if is_normal {
                let base = crate::cards::base_id(first);
                let copies = row.other_params.get(1).copied().unwrap_or(6);
                validate_pool_adds(pool.as_deref(), Some(table), &[base])?;
                *chance += row.other_params.first().copied().unwrap_or(3);
                let pool = pool.as_deref_mut().expect("24007 pool validated");
                pool.add_copies(base, copies, Some(table))?;
            } else {
                *chance += row.other_params.first().copied().unwrap_or(3);
            }
        }
        24012 => {
            if level < 3 {
                return Err(GlobalError::IllegalAction(format!(
                    "xianmo 24012 needs Jindan (life of level >= 3, level {level})"
                )));
            }
            let table = cards_required(cards, 24012)?;
            let pred = |c: i64| {
                c != 0
                    && table.contains(c + 10_000)
                    && table
                        .get(c)
                        .map(|i| i.realm == 3 && !i.no_upgrade)
                        .unwrap_or(false)
            };
            let slot = random_upgrade_slot(hand, grid, pred, rng);
            if let Some((in_hand, i)) = slot {
                if in_hand {
                    hand[i] += 10_000;
                } else {
                    grid[i] += 10_000;
                }
            } else if hand.iter().chain(grid.iter()).any(|&c| {
                // S10 vouchers and dreams carry a realm tag but don't block the draw.
                c > 0 && table.get(c).is_some_and(|info| {
                    info.realm == 3 && !(info.no_upgrade && matches!(info.subcategory, 1 | 14))
                })
            }) {
                // Keep the existing guard for capped ordinary cards.
                return Err(GlobalError::IllegalAction(
                    "xianmo 24012 has JinDan cards but none can be upgraded".into(),
                ));
            } else {
                let pool = pool_required(pool, 24012)?;
                let n = row.other_params.first().copied().unwrap_or(3);
                *exp -= n;
                for _ in 0..n.max(0) {
                    if let Some(c) = pool.draw_filtered(None, None, 5, |cid| table.realm(cid) == 3)
                    {
                        hand.push(c);
                    }
                }
            }
        }
        25004 => {
            let table = cards_required(cards, 25004)?;
            let Some(i) =
                first_grid_slot(grid, |c| crate::cards::is_random_upgrade_target(table, c))
            else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 25004 needs a 1-star upgradeable grid card".into(),
                ));
            };
            grid[i] += 10_000;
        }
        25009 => {
            let Some(&rightmost) = hand.last() else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 25009 needs a non-empty hand".into(),
                ));
            };
            let pool = pool_required(pool, 25009)?;
            pool.remove_family(rightmost, cards);
        }
        25010 => {
            let threshold = row.other_params.first().copied().unwrap_or(50);
            if *life <= threshold {
                *chance += row.other_params.get(1).copied().unwrap_or(6);
                *extra_max_hp += row.other_params.get(2).copied().unwrap_or(6);
            }
        }
        25014 => {
            let table = cards_required(cards, 25014)?;
            let gain = row.other_params.first().copied().unwrap_or(4);
            let copies = row.other_params.get(1).copied().unwrap_or(4);
            let mut bases: Vec<i64> = Vec::new();
            for &c in grid.iter().take(2) {
                if is_normal_keyword_card(table, c) {
                    bases.push(crate::cards::base_id(c));
                }
            }
            if bases.len() == 2 {
                validate_pool_adds(pool.as_deref(), Some(table), &bases)?;
                let pool = pool.expect("25014 pool validated");
                for base in bases {
                    pool.add_copies(base, copies, Some(table))?;
                }
            }
            *chance += gain;
        }
        24008 => {
            *chance += row.other_params.get(1).copied().unwrap_or(3);
            state.prefer_career_remaining = row.other_params.first().copied().unwrap_or(6);
            state.prefer_career_round = round;
        }
        25012 => {
            *chance += row.other_params.first().copied().unwrap_or(4);
            state.prefer_realm_remaining = row.other_params.get(1).copied().unwrap_or(3);
            state.prefer_realm_round = round;
        }
        23057 => {
            if level < 3 {
                return Err(GlobalError::IllegalAction(format!(
                    "xianmo 23057 needs Jindan (level >= 3, level {level})"
                )));
            }
            let Some(&first) = grid.first() else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 23057 needs a card in grid[0]".into(),
                ));
            };
            if first == 0 {
                return Err(GlobalError::IllegalAction(
                    "xianmo 23057 needs a card in grid[0]".into(),
                ));
            }
            let base = crate::cards::base_id(first);
            let target = match base {
                7_000_001 => 7_000_071,
                7_000_003 => 7_000_068,
                7_000_006 => 7_000_072,
                7_000_009 => 7_000_069,
                7_000_011 => 7_000_070,
                _ => {
                    return Err(GlobalError::IllegalAction(format!(
                        "xianmo 23057 needs a Wuxing LingYin in grid[0] (card {first})"
                    )));
                }
            };
            grid[0] = target;
        }
        33010 => {
            let table = cards_required(cards, 33010)?;
            let pred = |c: i64| {
                c != 0
                    && table.contains(c + 10_000)
                    && table
                        .get(c)
                        .map(|i| {
                            !i.no_upgrade && (i.desc.contains('防') || i.desc.contains("生命"))
                        })
                        .unwrap_or(false)
            };
            let Some((in_hand, i)) = random_upgrade_slot(hand, grid, pred, rng) else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 33010 needs an upgradeable 防/生命 card in hand/grid".into(),
                ));
            };
            if in_hand {
                hand[i] += 10_000;
            } else {
                grid[i] += 10_000;
            }
        }
        30028 => {
            let table = cards_required(cards, 30028)?;
            let target_realm = level.min(2);
            let cand: Vec<i64> = table
                .sect_mishu_ids(sect)
                .into_iter()
                .filter(|&c| table.realm(c) == target_realm)
                .collect();
            if cand.is_empty() {
                return Err(GlobalError::IllegalAction(
                    "xianmo 30028 has no own-realm MiShu candidates".into(),
                ));
            }
            let granted = cand[rng.below(cand.len())];
            hand.push(granted);
            state.note_card(granted);
        }
        _ => unreachable!("apply_new_active is gated on is_new_active_id"),
    }
    state.counters.insert(strategy_id, used + 1);
    Ok(())
}

/// Select sampling needing the seat character: 30006 learns one
/// sect card per realm 3/4/5; 38001 stores one own-exclusive card.
pub fn apply_select_sampling_27200831(
    tables: &XianMoTables,
    state: &mut XianMoState,
    strategy_id: i64,
    character_id: i64,
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<()> {
    let sect = character_id / 1_000_000;
    match strategy_id {
        30006 => {
            let pool = pool.ok_or_else(|| {
                GlobalError::Unmodeled("xianmo 30006 needs an attached card pool".into())
            })?;
            let mut learned = vec![0i64; 3];
            for (slot, realm) in [(0usize, 3i64), (1, 4), (2, 5)] {
                let avail: Vec<i64> = pool
                    .entries
                    .iter()
                    .filter(|e| e.remaining > 0 && e.sect == Some(sect) && e.min_realm == realm)
                    .map(|e| e.card_id)
                    .collect();
                if !avail.is_empty() {
                    learned[slot] = avail[rng.below(avail.len())];
                }
            }
            state.temp_arr_datas.insert(30006, learned);
            Ok(())
        }
        38001 => {
            let table = cards.ok_or_else(|| {
                GlobalError::Unmodeled("xianmo 38001 needs an attached card table".into())
            })?;
            let mut cand: Vec<i64> = table
                .names_by_id()
                .into_keys()
                .filter(|&c| {
                    crate::cards::card_star(c) == 1
                        && table.realm(c) >= 3
                        && table.get(c).map(|i| i.owner == Some(character_id)).unwrap_or(false)
                })
                .collect();
            cand.sort_unstable();
            if cand.is_empty() {
                return Err(GlobalError::IllegalAction(
                    "xianmo 38001 has no exclusive-card candidates".into(),
                ));
            }
            let picked = cand[rng.below(cand.len())];
            state.temp_datas.insert(38001, picked);
            let _ = tables;
            Ok(())
        }
        _ => Ok(()),
    }
}

/// 30027 candidates: `otherParams[0]` random own-sect pool cards
/// at `realm+1` (shared by select/breakthrough/suanNi paths).
pub fn sample_30027_candidates(
    tables: &XianMoTables,
    character_id: i64,
    level: i64,
    pool: &crate::card_pool::CardPool,
    rng: &mut crate::offers::OfferRng,
) -> Vec<i64> {
    let sect = character_id / 1_000_000;
    let n = op_param(tables, 30027, 0, 3).max(1) as usize;
    if level >= 5 {
        return Vec::new();
    }
    let avail: Vec<i64> = pool
        .entries
        .iter()
        .filter(|e| e.remaining > 0 && e.sect == Some(sect) && e.min_realm == level + 1)
        .map(|e| e.card_id)
        .collect();
    rng.sample_without_replacement(&avail, n)
}

/// 30027 pick opener; no-op when pending or no candidates.
pub fn open_30027_pick(
    tables: &XianMoTables,
    state: &mut XianMoState,
    character_id: i64,
    level: i64,
    pool: Option<&mut crate::card_pool::CardPool>,
    exp: &mut i64,
    rng: &mut crate::offers::OfferRng,
) {
    if state.pending_card_pick.is_some() {
        return;
    }
    let Some(pool) = pool else { return };
    let cands = sample_30027_candidates(tables, character_id, level, pool, rng);
    if cands.is_empty() {
        return;
    }
    *exp -= 1;
    state.pending_card_pick = Some(crate::xian_mo::picker::PendingXianMoCardPick {
        strategy_id: 30027,
        candidates: cands,
        remove_from_pool: false,
        grant_star_override: None,
    });
}

/// Build-27200831 breakthrough hooks; caller pre-collects draws.
impl XianMoTables {
    /// (max HP, replacement chances, cards bought for one cultivation each).
    /// Current 31049 omits max HP. Older 31049 and 37002 have three fields.
    pub(crate) fn breakthrough_draw_reward(&self, id: i64) -> (i64, i64, i64) {
        let params = self.strategy(id).map_or(&[][..], |r| r.other_params.as_slice());
        if let (31049, [chance, cards]) = (id, params) {
            return (0, *chance, *cards);
        }
        (
            params.first().copied().unwrap_or(1),
            params.get(1).copied().unwrap_or(1),
            params.get(2).copied().unwrap_or(1),
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_breakthrough_hooks_27200831(
    tables: &XianMoTables,
    state: &mut XianMoState,
    character_id: i64,
    level: i64,
    cards: Option<&crate::cards::CardTable>,
    exp: &mut i64,
    chance: &mut i64,
    extra_max_hp: &mut i64,
    hand: &mut Vec<i64>,
    pool: Option<&mut crate::card_pool::CardPool>,
    draws: Vec<i64>,
    pick_rng: &mut crate::offers::OfferRng,
) {
    let held = state.held();
    if held.contains(&30012) {
        *exp -= op_param(tables, 30012, 0, 4);
    }
    if held.contains(&30016) {
        *extra_max_hp += level.clamp(2, 5);
    }
    for id in [31049i64, 37002] {
        if held.contains(&id) {
            let (hp, replaces, cards) = tables.breakthrough_draw_reward(id);
            *extra_max_hp += hp;
            *chance += replaces;
            *exp -= cards;
        }
    }
    if held.contains(&30024) {
        *exp -= 1;
        hand.push(381);
        state.note_card(381);
    }
    hand.extend(draws);
    if held.contains(&30027) {
        open_30027_pick(tables, state, character_id, level, pool, exp, pick_rng);
    }
    for id in [30006, 38001] {
        if held.contains(&id) {
            state.grant_learned_cards(id, level, cards, exp, hand);
        }
    }
    let _ = character_id;
}

impl XianMoState {
    /// Both explicit/default selection and later breakthroughs can reach
    /// the learned card's realm. Keep the private wire fields intact.
    pub(crate) fn grant_learned_cards(
        &mut self,
        id: i64,
        level: i64,
        cards: Option<&crate::cards::CardTable>,
        exp: &mut i64,
        hand: &mut Vec<i64>,
    ) {
        if id == 30006 {
            let Some(learned) = self.temp_arr_datas.get_mut(&id) else { return };
            let mut mask = self.temp_datas.get(&id).copied().unwrap_or(0);
            // Earlier simulator saves appended three paid flags after the IDs.
            for (slot, flag) in learned.iter().skip(3).take(3).enumerate() {
                if *flag != 0 {
                    mask |= 1 << slot;
                }
            }
            learned.truncate(3);
            let mut grants = [0; 3];
            for (slot, &card) in learned.iter().enumerate() {
                let bit = 1 << slot;
                if level >= 3 + slot as i64 && card > 0 && mask & bit == 0 {
                    mask |= bit;
                    grants[slot] = card;
                }
            }
            self.temp_datas.insert(id, mask);
            for card in grants.into_iter().filter(|&c| c > 0) {
                hand.push(card);
                self.note_card(card);
            }
        } else if id == 38001 {
            let stored = self.temp_datas.get(&id).copied().unwrap_or(0);
            if stored <= 0 || !cards.is_some_and(|ct| level >= ct.realm(stored)) {
                return;
            }
            let flags = self.temp_arr_datas.entry(id).or_default();
            if flags.first().copied().unwrap_or(0) == 0 {
                if flags.is_empty() {
                    flags.push(1);
                } else {
                    flags[0] = 1;
                }
                *exp -= 1;
                hand.push(stored);
                self.note_card(stored);
            }
        }
    }
}

/// Realm-gated one-time `Normal` grants. Selection and breakthrough
/// receipts keep the original tempDatas even after the reward.
/// Shared by the select / suanNi-default paths (when already at the
/// realm) and the breakthrough path in `global_env` (on reaching it).
pub fn grant_realm_gated_normal_effects(
    tables: &XianMoTables,
    state: &mut XianMoState,
    level: i64,
    chance: &mut i64,
    extra_max_hp: &mut i64,
) {
    for entry in &state.strategies {
        let id = entry.selected;
        let required = match id {
            24003 | 25003 | 25005 => 3,
            25006 => 4,
            25011 => 5,
            _ => continue,
        };
        // Also recognize the paid marker used in older saved states.
        if level < required || state.temp_datas.get(&id) == Some(&1) || !state.realm_grants.insert(id) {
            continue;
        }
        match id {
            24003 => *extra_max_hp += op_param(tables, id, 0, 6),
            25003 => {
                *extra_max_hp += op_param(tables, id, 1, 3);
                *chance += op_param(tables, id, 2, 3);
            }
            25005 => {
                let gain = op_param(tables, id, 0, 9);
                *chance += gain;
                state.chance_cap_delta += gain;
            }
            25006 => *extra_max_hp += op_param(tables, id, 0, 10),
            25011 => *chance += op_param(tables, id, 0, 3),
            _ => unreachable!(),
        }
    }
}

/// Landing effects of the new-batch `Normal` ids, shared by
/// `apply_select` and the suanNi-default path in `fire_round_start`:
/// - 2009: `换牌机会储存上限-{otherParams[0]}`;
/// - 2010: `换牌机会储存上限+10` (literal; the round-start +1 is in
///   `fire_round_start`);
/// - 16002: `换牌机会及储存上限+{otherParams[0]}` + 4 copies of
///   every other-career HuaShen pool group (`min_realm == 5`);
/// - 24003 / 25003 / 25005 / 25006 / 25011: realm-gated grants when already
///   at the realm (see `grant_realm_gated_normal_effects`).
///
/// Infallible: the 16002 pool presence is validated by callers before
/// any state mutation (protocol.rs error-path purity).
pub(crate) fn apply_normal_landing(
    tables: &XianMoTables,
    state: &mut XianMoState,
    id: i64,
    pool: Option<&mut crate::card_pool::CardPool>,
    chance: &mut i64,
    extra_max_hp: &mut i64,
    level: i64,
    career: Option<i64>,
) {
    let op = |idx: usize, fallback: i64| {
        tables
            .strategy(id)
            .and_then(|r| r.other_params.get(idx).copied())
            .unwrap_or(fallback)
    };
    match id {
        2009 => {
            state.chance_cap_delta -= op(0, 12);
        }
        2010 => {
            state.chance_cap_delta += 10;
        }
        16002 => {
            let gain = op(0, 10);
            *chance += gain;
            state.chance_cap_delta += gain;
            if let Some(p) = pool {
                let count = tables.strategy(id).and_then(|r| r.count_param).unwrap_or(4);
                p.add_other_career_huashen(career, count);
            }
        }
        7108 => {
            *chance += op(0, 5);
        }
        23040 => {
            state.curiosity_cap_bonus += op(0, 1);
        }
        23044 => {
            *chance += op(0, 3);
        }
        4042 => {
            state.refresh_talent_remaining += tables
                .strategy(id)
                .and_then(|r| r.count_param)
                .unwrap_or(5);
        }
        24011 | 25013 => {
            state.refresh_talent_remaining += op(0, 3);
        }
        4043 => {
            state.refresh_daoyun_remaining += tables
                .strategy(id)
                .and_then(|r| r.count_param)
                .unwrap_or(5);
        }
        2013 => *extra_max_hp += op(1, 2),
        3002 => *extra_max_hp += op(1, 4),
        4015 => state.physique_cap_bonus += op(1, 1),
        15015 => {
            *extra_max_hp += op(1, 2);
            *chance += op(2, 2);
        }
        23080 => *chance += op(0, 5),
        35001 => *extra_max_hp += op(0, 10),
        35002 | 35003 => *extra_max_hp += op(0, 30),
        _ => {}
    }
    grant_realm_gated_normal_effects(tables, state, level, chance, extra_max_hp);
}

/// Per-refine hooks: 22002/22003 round buffs (mirrors the 22001
/// block in `global_env`'s `Refine` arm) plus 30007 (every
/// `otherParams[0]` refines: +1 chance, counter modulo) and 33006
/// (refining a 防/生命-desc card: +`otherParams[0]` max HP up to
/// cumulative `otherParams[1]` in `tempDatas[33006]`).
pub fn apply_refine_active_bonuses(
    tables: &XianMoTables,
    state: &mut XianMoState,
    chance: &mut i64,
    extra_max_hp: &mut i64,
) {
    apply_refine_active_bonuses_for_card(tables, state, chance, extra_max_hp, None, None, 0, 0);
}

/// Card-carrying refine hooks; `None` desc skips them.
#[allow(clippy::too_many_arguments)]
pub fn apply_refine_active_bonuses_for_card(
    tables: &XianMoTables,
    state: &mut XianMoState,
    chance: &mut i64,
    extra_max_hp: &mut i64,
    refined_desc: Option<&str>,
    refined_name: Option<&str>,
    refined_realm: i64,
    refined_base: i64,
) {
    if state.refine_chance_remaining > 0 && state.held().contains(&22002) {
        let per = tables.refine_bonus(22002).map(|b| b.amount).unwrap_or(2);
        *chance += per;
        state.refine_chance_remaining -= 1;
        *state.temp_datas.entry(22002).or_default() += 1;
    }
    if state.refine_maxhp_remaining > 0 && state.held().contains(&22003) {
        let per = tables.refine_bonus(22003).map(|b| b.amount).unwrap_or(2);
        *extra_max_hp += per;
        state.refine_maxhp_remaining -= 1;
        *state.temp_datas.entry(22003).or_default() += 1;
    }
    if refined_desc.is_some() {
        if state.held().contains(&30007) {
            let threshold = tables
                .strategy(30007)
                .and_then(|r| r.other_params.first().copied())
                .unwrap_or(5)
                .max(1);
            let next = state.counters.get(&30007).copied().unwrap_or(0) + 1;
            if next >= threshold {
                *chance += 1;
                state.counters.insert(30007, next - threshold);
            } else {
                state.counters.insert(30007, next);
            }
        }
        if state.held().contains(&33006) {
            let desc = refined_desc.unwrap_or("");
            if desc.contains('防') || desc.contains("生命") {
                let (per, cap) = {
                    let row = tables.strategy(33006);
                    (
                        row.and_then(|r| r.other_params.first().copied()).unwrap_or(2),
                        row.and_then(|r| r.other_params.get(1).copied()).unwrap_or(12),
                    )
                };
                let used = state.temp_datas.get(&33006).copied().unwrap_or(0);
                if used < cap {
                    let gain = per.min(cap - used);
                    *extra_max_hp += gain;
                    state.temp_datas.insert(33006, used + gain);
                }
            }
        }
        // 23087: refining a 木灵-name card at YuanYing+ grants
        // +otherParams[0] max HP (`CardPanel.cs` refine hook).
        if state.held().contains(&23087)
            && refined_realm >= 4
            && refined_name.map(|n| n.contains("木灵")).unwrap_or(false)
        {
            let gain = tables
                .strategy(23087)
                .and_then(|r| r.other_params.first().copied())
                .unwrap_or(1);
            *extra_max_hp += gain;
        }
        if state.held().contains(&38001) {
            let stored = state.temp_datas.get(&38001).copied().unwrap_or(0);
            if stored > 0 && crate::cards::base_id(stored) == refined_base {
                let arr = state.temp_arr_datas.entry(38001).or_default();
                while arr.len() < 2 {
                    arr.push(0);
                }
                if arr[1] == 0 {
                    arr[1] = 1;
                    let gain = tables
                        .strategy(38001)
                        .and_then(|r| r.other_params.first().copied())
                        .unwrap_or(5);
                    *extra_max_hp += gain;
                    *chance += gain;
                }
            }
        }
    }
}

/// Breakthrough availability for callers without physique state.
pub fn xianmo_breakthrough_available(
    tables: Option<&XianMoTables>,
    state: &XianMoState,
    level: i64,
    exp: i64,
    levels: &[crate::levels::LevelInfo],
    round: u32,
) -> bool {
    xianmo_breakthrough_available_with_physique(tables, state, level, exp, levels, round, 0)
}

/// Exp and physique share the reduced cumulative threshold. Round-based
/// strategies can waive both requirements.
pub fn xianmo_breakthrough_available_with_physique(
    tables: Option<&XianMoTables>,
    state: &XianMoState,
    level: i64,
    exp: i64,
    levels: &[crate::levels::LevelInfo],
    round: u32,
    effective_physique: i64,
) -> bool {
    breakthrough_shortfall(tables, state, level, exp, levels, round, effective_physique) == Some(0)
}

/// Exp still needed this round, or zero if already eligible or at the realm cap.
pub fn xianmo_exp_to_next_breakthrough(
    tables: Option<&XianMoTables>,
    state: &XianMoState,
    level: i64,
    exp: i64,
    levels: &[crate::levels::LevelInfo],
    round: u32,
) -> i64 {
    xianmo_exp_to_next_breakthrough_with_physique(tables, state, level, exp, levels, round, 0)
}

/// Exp still needed unless physique or a round-based strategy already qualifies.
pub fn xianmo_exp_to_next_breakthrough_with_physique(
    tables: Option<&XianMoTables>,
    state: &XianMoState,
    level: i64,
    exp: i64,
    levels: &[crate::levels::LevelInfo],
    round: u32,
    effective_physique: i64,
) -> i64 {
    breakthrough_shortfall(tables, state, level, exp, levels, round, effective_physique).unwrap_or(0)
}

pub(crate) fn stable_breakthrough_open(level: i64, round: u32) -> bool {
    match level {
        1 => round >= 3,
        2 => round >= 5,
        3 => round >= 8,
        4 => round >= 11,
        _ => false,
    }
}

pub(crate) fn breakthrough_shortfall(
    tables: Option<&XianMoTables>,
    state: &XianMoState,
    level: i64,
    exp: i64,
    levels: &[crate::levels::LevelInfo],
    round: u32,
    effective_physique: i64,
) -> Option<i64> {
    if level >= crate::levels::LEVEL_HUA_SHEN {
        return None;
    }
    let free = state.strategies.iter().any(|s| matches!(s.selected, 2009 | 25011 | 29001))
        && stable_breakthrough_open(level, round);
    if free {
        return Some(0);
    }
    let need = breakthrough_threshold(tables, state, level, levels)?;
    Some(if effective_physique >= need { 0 } else { need.saturating_sub(exp).max(0) })
}

/// A cultivation waiver can open a menu without qualifying for TalentDesc_183.
pub(crate) fn breakthrough_threshold(
    tables: Option<&XianMoTables>,
    state: &XianMoState,
    level: i64,
    levels: &[crate::levels::LevelInfo],
) -> Option<i64> {
    let reduction = state.next_breakthrough_reduction + strategy_breakthrough_discount(tables, state);
    crate::levels::need_exp_for(level + 1, levels).map(|need| need.saturating_sub(reduction))
}

pub(crate) fn strategy_breakthrough_discount(tables: Option<&XianMoTables>, state: &XianMoState) -> i64 {
    let held = state.held();
    let mut reduction = 0;
    if held.contains(&2008) {
        reduction += tables.map(|t| op_param(t, 2008, 0, 2)).unwrap_or(2);
    }
    if held.contains(&30009) {
        reduction += tables.map(|t| op_param(t, 30009, 0, 4)).unwrap_or(4);
    }
    reduction
}

/// Sect normal-card predicate for 26002: 【常规牌】 in the 门派
/// directory (sect set, not hidden) per `CardKeywordDesc_常规牌`.
pub(crate) fn is_sect_normal_card(table: &crate::cards::CardTable, card: i64) -> bool {
    if card == 0 {
        return false;
    }
    match table.get(card) {
        Some(info) => !info.hidden && info.sect.is_some(),
        None => false,
    }
}

/// Active-use arms for the new-batch `ActiveCoolDown` ids. Called from
/// `apply_use` after the held / cooldown checks. Every fallible
/// validation runs before any mutation (protocol.rs error-path purity).
/// The cooldown counter (`counters[id] = use round`) is stored by the
/// caller.
pub(crate) fn apply_new_cooldown(
    tables: &XianMoTables,
    state: &mut XianMoState,
    round: u32,
    strategy_id: i64,
    hand: &mut Vec<i64>,
    _grid: &mut [i64],
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
) -> GlobalResult<()> {
    let row = tables
        .strategy(strategy_id)
        .expect("apply_new_cooldown caller validated the row");
    match strategy_id {
        26002 => {
            state.refine_26002_round = round;
        }
        26005 => {
            let table = cards_required(cards, 26005)?;
            let unrestricted = round >= 12;
            let slot = hand.iter().rposition(|&c| {
                c != 0 && (unrestricted || is_normal_keyword_card(table, c))
            });
            let Some(slot) = slot else {
                // S10 r-6dbbfff1c8c7f91c, step 59: only 飞鸿踏雪 in hand.
                // The caller starts the cooldown, but no card is stored or removed.
                if !unrestricted && hand.iter().any(|&c| c > 0 && table.get(c).is_some()) {
                    return Ok(());
                }
                return Err(GlobalError::IllegalAction(format!(
                    "xianmo 26005 needs a {} card in hand",
                    if unrestricted { "card" } else { "normal" }
                )));
            };
            let pool = pool_required(pool, 26005)?;
            let removed = hand.remove(slot);
            pool.remove_family(removed, Some(table));
            state.temp_datas.insert(26005, removed);
        }
        7075 => {
            let table = cards_required(cards, 7075)?;
            let slot = hand.iter().position(|&c| {
                c != 0
                    && table
                        .get(c)
                        .map(|i| !i.no_upgrade && i.desc.contains("后招"))
                        .unwrap_or(false)
            });
            let Some(slot) = slot else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 7075 needs an upgradeable card with 后招 in hand".into(),
                ));
            };
            let removed = hand.remove(slot);
            state.temp_datas.insert(7075, removed + 10_000);
        }
        7044 => {
            let unlock = row.effect_round.unwrap_or(11);
            if round < unlock {
                return Err(GlobalError::IllegalAction(format!(
                    "xianmo 7044 unlocks at round {unlock}"
                )));
            }
            let a = row.other_params.first().copied().unwrap_or(216);
            let b = row.other_params.get(1).copied().unwrap_or(217);
            for card in hand.iter_mut() {
                let base = crate::cards::base_id(*card);
                let star = crate::cards::card_star(*card);
                if base == a {
                    *card = b + (star - 1) * 10_000;
                } else if base == b {
                    *card = a + (star - 1) * 10_000;
                }
            }
        }
        _ => unreachable!("apply_new_cooldown is gated on is_new_cooldown_id"),
    }
    Ok(())
}

/// 26002 refine hook: after a qualifying refine (Lv2/Lv3 sect normal),
/// upgrade the first lower-star same-realm sect normal grid card.
/// Returns true when the upgrade fired (the caller clears the arm).
pub fn apply_26002_refine_upgrade(
    table: &crate::cards::CardTable,
    refined: i64,
    grid: &mut [i64],
) -> bool {
    let star = crate::cards::card_star(refined);
    if !(2..=3).contains(&star) || !is_sect_normal_card(table, refined) {
        return false;
    }
    let realm = table.realm(refined);
    let Some(pos) = grid.iter().position(|&c| {
        c != 0
            && is_sect_normal_card(table, c)
            && table.realm(c) == realm
            && crate::cards::card_star(c) < star
    }) else {
        return false;
    };
    grid[pos] += 10_000;
    true
}

/// Whether a refined card qualifies for the 26002 hook (Lv2/Lv3
/// sect normal). The hook is consumed by any qualifying refine, even
/// when no lower-star grid target exists.
pub fn is_26002_qualifying_refine(table: &crate::cards::CardTable, refined: i64) -> bool {
    (2..=3).contains(&crate::cards::card_star(refined)) && is_sect_normal_card(table, refined)
}
