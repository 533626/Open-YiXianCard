//! Unified two-step interactive card-picker protocol for XianMo.
//!
//! A picker strategy's `UseXianMo` (or, for `19001..=19004`, its
//! selection, or, for `7045`, its `effectRound` fire) opens a
//! [`PendingXianMoCardPick`]: the seat pays the strategy's costs,
//! the candidate set is fixed, and the actual grant waits for
//! `GlobalAction::PickXianMoCard { choice_index }`. While a pick is
//! pending another `UseXianMo` fails closed, so a match can never be
//! in two picks at once. `play_round` resolves pendings automatically
//! from `SeatPlan::xianmo_card_picks` (default index 0), so a full
//! match never stalls on an unpicked candidate list.
//!
//! Evidence per strategy (`XianMoStrategyConfig` +
//! `localization.json` `XianMoStrategyDesc_*`, verified against
//! extracted Steam client data): every description below names its candidate source
//! explicitly (`从【280】…中选择`, `从随机3张牌中选择`,
//! `选择自身当前牌池中1张门派牌`, `选择手牌或卡组中一张…常规牌`,
//! `从上轮对手的卡组中选择1张【KEYWORD_常规牌】`). The client only
//! gates uses (`UseXianMoStrategyPanel.CanUseXianMoStrategy` — the
//! hand-non-empty gate for `18005`); the server-side candidate
//! generation is unwitnessed on the wire, so candidate sampling
//! follows the description's source literally:
//!
//! - Fixed lists (`5003`/`7114`/`7045`/`19001..=19004`) grant the
//!   named ids as-is (no pool removal: `280/281/322/282..285` are
//!   hidden, `373..377` character-exclusive, and the MiYin seals
//!   `7000068..7000072` are hidden — none live in the pool).
//! - Draws sample distinct names from the active piles. Generated
//!   offers can include other sects and jobs in the season catalog.
//!   Trait-pair picks (`23056` and siblings) filter the representative card
//!   by the name/description predicate and by
//!   `realm >= prev_realm` (the `不低于自身上个境界` clause).
//!   Career "all cards at or below the current realm" picks
//!   enumerate the `CardTable` (1-star, that career,
//!   `realm <= seat.level`) because the pool's name-group entries
//!   cannot express "every card id" — pool entries are one
//!   representative id per name.
//! - `remove_from_pool` is `true` exactly for the strategies whose
//!   description draws from the seat's own pool
//!   (`2007`/`15023`/`15022`/`16019`/`25001`/`25002`/`26004`/
//!   `23047`/`28002`): the granted copy decrements its pool entry.
//!   Offers don't reserve stock. If a deal or exchange spends the
//!   last copy before selection, that draw gives Deviation Syndrome.
//!
//! `grant_star_override` is `Some(1)` for the owned-copy picks
//! (`24006`/`15019`): candidates are stored as the owned cards'
//! base ids and the resolve grants `base + (star - 1) * 10000`,
//! i.e. the `1级` copy, without needing the table at resolve time.

use crate::global_env::{GlobalError, GlobalResult};

use super::*;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingXianMoCardPick {
    pub strategy_id: i64,
    pub candidates: Vec<i64>,
    pub remove_from_pool: bool,
    pub grant_star_override: Option<i64>,
}

/// 33015 fixed candidate list (desc-named 3级 cards).
pub const PICKER_33015_IDS: &[i64] = &[
    2020011, 3020012, 5020010, 6020014, 8020009, 8020016, 9020013, 11020014,
];

pub const PICKER_COUNTABLE_IDS: &[i64] = &[
    5003, 7114, 21001, 21002, 21003, 21004, 21005, 21006, 21007, 5006, 15022, 15024, 16019,
    18005, 24006, 25001, 25002, 26004, 23047, 33015, 7015, 7029, 10001, 10003, 37001,
];

pub const PICKER_COOLDOWN_IDS: &[i64] = &[
    23056, 23073, 23081, 23082, 23083, 23084, 2007, 15023, 16003, 15019, 7073, 11001, 11002, 11003,
    11004, 31012,
];

pub const PICKER_SELECT_IDS: &[i64] = &[19001, 19002, 19003, 19004];

pub const PICKER_EFFEFFECT_IDS: &[i64] = &[7045, 28002];

pub fn is_picker_id(id: i64) -> bool {
    PICKER_COUNTABLE_IDS.contains(&id)
        || PICKER_COOLDOWN_IDS.contains(&id)
        || PICKER_SELECT_IDS.contains(&id)
        || PICKER_EFFEFFECT_IDS.contains(&id)
        || (40001..=40020).contains(&id)
}

fn npc40_trait_matches(id: i64, info: &crate::cards::CardInfo) -> bool {
    match id {
        40001 => info.anima > 0.0 || info.desc.contains("[灵气]") || info.desc.contains("灵气+"),
        40002 => info.defense > 0.0 || info.desc.contains("[防]") || info.desc.contains("防+"),
        40003 => info.name.contains("云剑"),
        40004 => info.name.contains("狂剑"),
        40005 => info.name.contains("剑阵"),
        40006 => info.desc.contains("[剑意]") || info.desc.contains("剑意"),
        40007 => {
            info.name.contains("星弈")
                || info.desc.contains("星力")
                || info.desc.contains("[星力]")
        }
        40008 => info.desc.contains("[卦象]") || info.desc.contains("卦象"),
        40009 => info.desc.contains("[后招]"),
        40010 => info.desc.contains("生命"),
        40011 => info.name.contains("金灵"),
        40012 => info.name.contains("水灵"),
        40013 => info.name.contains("木灵"),
        40014 => info.name.contains("火灵"),
        40015 => info.name.contains("土灵"),
        40016 => info.name.contains("崩拳"),
        40017 => info.physique > 0.0 || info.desc.contains("[体魄]") || info.desc.contains("体魄"),
        40018 => info.desc.contains("[气势]") || info.desc.contains("气势"),
        40019 => ["[内伤]", "[破绽]", "[虚弱]", "[外伤]", "[缚]", "[毒]", "负面状态"]
            .iter()
            .any(|tok| info.desc.contains(tok)),
        40020 => {
            info.desc.contains("[再次行动]")
                || info.desc.contains("再次行动")
                || info.desc.contains("[身法]")
                || info.desc.contains("身法")
        }
        _ => false,
    }
}

pub fn is_1900_id(id: i64) -> bool {
    (19001..=19004).contains(&id)
}

fn pool_required(
    pool: Option<&mut crate::card_pool::CardPool>,
    id: i64,
) -> GlobalResult<&mut crate::card_pool::CardPool> {
    pool.ok_or_else(|| GlobalError::Unmodeled(format!("xianmo {id} pick needs an attached card pool")))
}

fn cards_required(
    cards: Option<&crate::cards::CardTable>,
    id: i64,
) -> GlobalResult<&crate::cards::CardTable> {
    cards.ok_or_else(|| GlobalError::Unmodeled(format!("xianmo {id} pick needs an attached card table")))
}

fn table_ids_sorted(table: &crate::cards::CardTable) -> Vec<i64> {
    let mut ids: Vec<i64> = table.names_by_id().into_keys().collect();
    ids.sort_unstable();
    ids
}

fn sample_table_ids(
    table: &crate::cards::CardTable,
    pred: impl Fn(&crate::cards::CardInfo) -> bool,
    n: usize,
    rng: &mut crate::offers::OfferRng,
) -> Vec<i64> {
    let all: Vec<i64> = table_ids_sorted(table)
        .into_iter()
        .filter(|&c| {
            crate::cards::card_star(c) == 1
                && table.get(c).map(&pred).unwrap_or(false)
        })
        .collect();
    rng.sample_without_replacement(&all, n)
}

fn sample_pool_ids(
    pool: &crate::card_pool::CardPool,
    pred: impl Fn(&crate::card_pool::PoolEntry) -> bool,
    n: usize,
    rng: &mut crate::offers::OfferRng,
) -> Vec<i64> {
    let avail: Vec<i64> = pool.live_entries()
        .filter(|e| pred(e))
        .map(|e| e.card_id)
        .collect();
    rng.sample_without_replacement(&avail, n)
}

fn sample_pool_pref(
    pool: &crate::card_pool::CardPool,
    pred: impl Fn(&crate::card_pool::PoolEntry) -> bool,
    prefer: impl Fn(&crate::card_pool::PoolEntry) -> bool,
    n: usize,
    rng: &mut crate::offers::OfferRng,
) -> Vec<i64> {
    let all: Vec<i64> = pool.live_entries()
        .filter(|e| pred(e))
        .map(|e| e.card_id)
        .collect();
    if all.is_empty() {
        return Vec::new();
    }
    let preferred: Vec<i64> = pool.live_entries()
        .filter(|e| prefer(e) && pred(e))
        .map(|e| e.card_id)
        .collect();
    if preferred.is_empty() {
        return rng.sample_without_replacement(&all, n);
    }
    let mut out = rng.sample_without_replacement(&preferred, n);
    if out.len() < n {
        let rest: Vec<i64> = all.into_iter().filter(|c| !out.contains(c)).collect();
        out.extend(rng.sample_without_replacement(&rest, n - out.len()));
    }
    out
}

fn trait_picker_candidates(
    strategy_id: i64,
    pool: &crate::card_pool::CardPool,
    table: &crate::cards::CardTable,
    prev_realm: i64,
    rng: &mut crate::offers::OfferRng,
) -> Vec<i64> {
    let token = |info: &crate::cards::CardInfo| match strategy_id {
        23056 => info.name.contains("土灵") || info.name.contains("金灵"),
        23073 => info.name.contains("云剑") || info.name.contains("狂剑"),
        23081 => info.name.contains("崩拳") || info.physique > 0.0,
        23082 => info.desc.contains("灵气") || info.desc.contains("身法"),
        23083 => info.name.contains("雷") || info.name.contains("卦"),
        23084 => info.desc.contains("灵气") || info.desc.contains("生命"),
        _ => false,
    };
    gift_candidates(pool, table, &token, prev_realm, 3, rng)
}

fn gift_candidates(
    pool: &crate::card_pool::CardPool,
    table: &crate::cards::CardTable,
    pred: &dyn Fn(&crate::cards::CardInfo) -> bool,
    min_realm: i64,
    n: usize,
    rng: &mut crate::offers::OfferRng,
) -> Vec<i64> {
    let from_pool: Vec<i64> = pool
        .entries
        .iter()
        .filter(|e| {
            e.remaining > 0
                && e.min_realm >= min_realm
                && table.get(e.card_id).map(pred).unwrap_or(false)
        })
        .map(|e| e.card_id)
        .collect();
    if !from_pool.is_empty() {
        return rng.sample_without_replacement(&from_pool, n);
    }
    let all: Vec<i64> = table_ids_sorted(table)
        .into_iter()
        .filter(|&c| {
            crate::cards::card_star(c) == 1
                && table.realm(c) >= min_realm
                && table.get(c).map(pred).unwrap_or(false)
        })
        .collect();
    rng.sample_without_replacement(&all, n)
}

fn career_candidates(
    table: &crate::cards::CardTable,
    career: i64,
    level: i64,
) -> Vec<i64> {
    table_ids_sorted(table)
        .into_iter()
        .filter(|&c| {
            crate::cards::card_star(c) == 1
                && table.realm(c) <= level
                && table.get(c).and_then(|i| i.career) == Some(career)
        })
        .collect()
}

fn owned_normal_copies(
    table: &crate::cards::CardTable,
    hand: &[i64],
    grid: &[i64],
    max_realm: i64,
) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    for &c in hand.iter().chain(grid.iter()) {
        if c == 0 || !table.contains(c) {
            continue;
        }
        if table.realm(c) > max_realm {
            continue;
        }
        if !super::use_effects::is_normal_keyword_card(table, c) {
            continue;
        }
        let base = crate::cards::base_id(c);
        if !out.contains(&base) {
            out.push(base);
        }
    }
    out
}

/// Resolve one `PickXianMoCard`: grants the chosen candidate (star
/// override applied) to hand, removes one pool copy when flagged,
/// and clears the pending pick. Validated before any mutation, so
/// an out-of-range index never partially applies.
pub fn apply_card_pick(
    state: &mut XianMoState,
    choice_index: usize,
    hand: &mut Vec<i64>,
    pool: Option<&mut crate::card_pool::CardPool>,
) -> GlobalResult<i64> {
    let pending = state.pending_card_pick.clone().ok_or_else(|| {
        GlobalError::IllegalAction("no pending xianmo card pick".into())
    })?;
    if choice_index == pending.candidates.len()
        && matches!(pending.strategy_id, 10001 | 10003)
    {
        state.scroll_retry_strategy = Some(pending.strategy_id);
        state.pending_card_pick = None;
        return Ok(0);
    }
    let chosen = *pending.candidates.get(choice_index).ok_or_else(|| {
        GlobalError::IllegalAction(format!(
            "xianmo card pick {choice_index} out of range ({} candidates)",
            pending.candidates.len()
        ))
    })?;
    let mut granted = match pending.grant_star_override {
        Some(star) => crate::cards::base_id(chosen) + (star - 1) * 10_000,
        None => chosen,
    };
    if pending.remove_from_pool {
        let pool = pool_required(pool, pending.strategy_id)?;
        if pool.draw_by_card_id(chosen, 5).is_none() {
            granted = -1;
        }
    }
    hand.push(granted);
    state.note_card(granted);
    if pending.strategy_id == 7015 {
        state.wujian_learned.push(crate::cards::base_id(granted));
    }
    state.pending_card_pick = None;
    Ok(granted)
}

/// Open a pending pick for a select-time/effectRound picker without
/// paying a use cost (`19001..=19004` at select, `7045` at R13).
pub fn open_static_pick(state: &mut XianMoState, strategy_id: i64, candidates: Vec<i64>) {
    state.pending_card_pick = Some(PendingXianMoCardPick {
        strategy_id,
        candidates,
        remove_from_pool: false,
        grant_star_override: None,
    });
}

/// Active-use picker arms (`5003` and siblings). Called after the
/// held / countParam / cooldown checks in `apply_use` (or directly
/// from `step_use_xian_mo`, which passes the real last-opponent
/// grid for `5006`). `used` is the pre-use usable-count value for
/// `ActiveCountable` rows; `last_use` is the `counters[id]` value
/// for `ActiveCoolDown` rows. Every fallible check (candidate
/// non-emptiness, pool/table presence, the `18005` sacrifice) runs
/// before the exp/life payment, so `Err` paths never partially apply.
#[allow(clippy::too_many_arguments)]
pub fn apply_picker_use(
    tables: &XianMoTables,
    state: &mut XianMoState,
    round: u32,
    strategy_id: i64,
    life: &mut i64,
    hand: &mut Vec<i64>,
    exp: &mut i64,
    grid: &mut [i64],
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    _career: Option<i64>,
    level: i64,
    sect: i64,
    rng: &mut crate::offers::OfferRng,
    used: i64,
    last_opponent_grid: &[i64],
) -> GlobalResult<()> {
    let row = tables.strategy(strategy_id).expect("picker caller validated the row");
    let mut seen = state.seen_base_cards.clone();
    for &c in hand.iter().chain(grid.iter()) {
        if c != 0 {
            seen.insert(crate::cards::base_id(c));
        }
    }
    let prev_realm = (level - 1).max(1);
    let mut candidates: Vec<i64> = Vec::new();
    let mut remove_from_pool = false;
    let mut grant_star_override: Option<i64> = None;
    let mut life_pay: Option<i64> = None;

    match strategy_id {
        37001 => {
            // Recorded type-6 menus contain distinct same-realm sect dream
            // cards. Their level offsets look like stars, so a base-card
            // sampler would silently lose every choice above LianQi.
            let table = cards_required(cards, strategy_id)?;
            let n = row.other_params.first().copied().unwrap_or(0);
            let eligible: Vec<_> = table_ids_sorted(table).into_iter().filter(|&id| {
                table.get(id).is_some_and(|c| {
                    c.subcategory == 14 && c.sect == Some(sect) && c.realm == level
                })
            }).collect();
            if n <= 0 || eligible.len() < n as usize {
                return Err(GlobalError::Unmodeled("incomplete dream sect menu".into()));
            }
            // The server's sampling weights are not observed.
            candidates = rng.sample_without_replacement(&eligible, n as usize);
        }
        5003 => candidates = vec![280, 281, 322],
        33015 => {
            candidates = PICKER_33015_IDS.to_vec();
        }
        7114 => candidates = vec![7000068, 7000069, 7000070, 7000071, 7000072],
        23056 | 23073 | 23081 | 23082 | 23083 | 23084 => {
            let table = cards_required(cards, strategy_id)?;
            let pool = pool_required(pool, strategy_id)?;
            candidates = trait_picker_candidates(strategy_id, pool, table, prev_realm, rng);
        }
        21001 | 21002 | 21003 | 21005 | 21006 | 21007 => {
            let table = cards_required(cards, strategy_id)?;
            let career = row.other_params.first().copied().unwrap_or(0);
            candidates = career_candidates(table, career, level);
        }
        21004 => {
            let table = cards_required(cards, strategy_id)?;
            candidates = career_candidates(table, 4, level);
            let other: Vec<i64> = table_ids_sorted(table)
                .into_iter()
                .filter(|&c| {
                    crate::cards::card_star(c) == 1
                        && table.get(c).and_then(|i| i.career).is_some()
                        && table.get(c).and_then(|i| i.career) != Some(4)
                })
                .collect();
            let preferred: Vec<i64> = other
                .iter()
                .copied()
                .filter(|&c| table.realm(c) >= 4)
                .collect();
            let extra = if preferred.len() >= 6 {
                rng.sample_without_replacement(&preferred, 6)
            } else {
                let mut out = preferred.clone();
                let rest: Vec<i64> = other.into_iter().filter(|c| !out.contains(c)).collect();
                out.extend(rng.sample_without_replacement(&rest, 6 - out.len()));
                out
            };
            candidates.extend(extra);
        }
        2007 => {
            let pool = pool_required(pool, strategy_id)?;
            candidates = sample_pool_ids(pool, |e| e.min_realm <= level && ((e.sect == Some(sect) && (e.career.is_none() || e.career == _career)) || (e.sect.is_none() && e.career.is_some() && e.career == _career)), 3, rng);
            remove_from_pool = true;
        }
        15023 => {
            let pool = pool_required(pool, strategy_id)?;
            candidates = sample_pool_pref(
                pool,
                |e| e.min_realm <= level && ((e.sect == Some(sect) && (e.career.is_none() || e.career == _career)) || (e.sect.is_none() && e.career.is_some() && e.career == _career)),
                |e| !seen.contains(&e.card_id),
                3,
                rng,
            );
            remove_from_pool = true;
        }
        16003 => {
            let table = cards_required(cards, strategy_id)?;
            let pool = pool_required(pool, strategy_id)?;
            let n = row.other_params.first().copied().unwrap_or(4).max(1) as usize;
            candidates = gift_candidates(
                pool,
                table,
                &|i: &crate::cards::CardInfo| {
                    i.career.is_some() && _career.map(|c| i.career != Some(c)).unwrap_or(true)
                },
                prev_realm,
                n,
                rng,
            );
        }
        5006 => {
            let table = cards_required(cards, strategy_id)?;
            for &c in last_opponent_grid {
                if c != 0
                    && table.contains(c)
                    && super::use_effects::is_normal_keyword_card(table, c)
                    && !candidates.contains(&c)
                {
                    candidates.push(c);
                }
            }
        }
        31012 => {
            if round <= 1 {
                return Err(GlobalError::IllegalAction(
                    "xianmo 31012 cannot be used in round 1".into(),
                ));
            }
            let table = cards_required(cards, strategy_id)?;
            let max_star = row.other_params.first().copied().unwrap_or(2);
            for &c in last_opponent_grid {
                if c != 0
                    && table.contains(c)
                    && crate::cards::card_star(c) <= max_star
                    && super::use_effects::is_normal_keyword_card(table, c)
                    && !candidates.contains(&c)
                {
                    candidates.push(c);
                }
            }
        }
        15022 => {
            let pool = pool_required(pool, strategy_id)?;
            candidates = sample_pool_ids(pool, |e| e.sect == Some(sect) && e.min_realm <= level, usize::MAX, rng);
            remove_from_pool = true;
        }
        15024 => {
            let table = cards_required(cards, strategy_id)?;
            let all: Vec<i64> = table_ids_sorted(table)
                .into_iter()
                .filter(|&c| {
                    crate::cards::card_star(c) == 1
                        && table
                            .get(c)
                            .map(|i| {
                                !i.hidden
                                    && i.owner.is_none()
                                    && i.available_in_season(crate::global_env::XIAN_MO_SEASON_MECHANISM)
                                    && (table.card_type(c) == crate::cards::CARD_TYPE_REFINE
                                        || i.desc.contains("[炼化]"))
                            })
                            .unwrap_or(false)
                })
                .collect();
            candidates = rng.sample_without_replacement(&all, 3);
        }
        16019 => {
            let pool = pool_required(pool, strategy_id)?;
            candidates = sample_pool_ids(pool, |e| e.career.is_some() && e.sect.is_none() && _career.is_some_and(|c| e.career == Some(c)) && e.min_realm <= level, usize::MAX, rng);
            remove_from_pool = true;
        }
        18005 => {
            let table = cards_required(cards, strategy_id)?;
            let Some(cost) = tables.use_life_cost(18005) else {
                return Err(GlobalError::Unmodeled(
                    "xianmo 18005 life cost is unmodeled".into(),
                ));
            };
            let Some(pos) = hand.iter().rposition(|&c| {
                c != 0
                    && table.get(c).map(|i| i.sect.is_some() || i.career.is_some()).unwrap_or(false)
            }) else {
                return Err(GlobalError::IllegalAction(
                    "xianmo 18005 needs a sect or career card in hand".into(),
                ));
            };
            let lost = hand[pos];
            let lost_info = table.get(lost).expect("lost card table-checked").clone();
            let all: Vec<i64> = table_ids_sorted(table)
                .into_iter()
                .filter(|&c| {
                    c != lost
                        && crate::cards::card_star(c) == crate::cards::card_star(lost)
                        && table.realm(c) == table.realm(lost)
                        && table.get(crate::cards::base_id(c)).is_some_and(|b| {
                            !b.hidden
                                && b.owner.is_none()
                                && b.available_in_season(crate::global_env::XIAN_MO_SEASON_MECHANISM)
                        })
                        && table.get(c).is_some_and(|i| {
                            (lost_info.sect.is_some() && i.sect == lost_info.sect)
                                || (lost_info.career.is_some() && i.career == lost_info.career)
                        })
                })
                .collect();
            candidates = rng.sample_without_replacement(&all, 3);
            if candidates.is_empty() {
                return Err(GlobalError::IllegalAction(
                    "xianmo 18005 has no matching candidates".into(),
                ));
            }
            life_pay = Some(cost.base + cost.extra_per_use * used);
            hand.remove(pos);
            let pay = life_pay.unwrap();
            *life = (*life - pay).max(1);
        }
        24006 => {
            let table = cards_required(cards, strategy_id)?;
            candidates = owned_normal_copies(table, hand, grid, 99);
            grant_star_override = Some(1);
        }
        15019 => {
            let table = cards_required(cards, strategy_id)?;
            candidates = owned_normal_copies(table, hand, grid, 5);
            grant_star_override = Some(1);
            life_pay = Some(row.other_params.first().copied().unwrap_or(6));
        }
        25001 => {
            let pool = pool_required(pool, strategy_id)?;
            candidates = sample_pool_ids(pool, |e| e.min_realm <= level && ((e.sect == Some(sect) && (e.career.is_none() || e.career == _career)) || (e.sect.is_none() && e.career.is_some() && e.career == _career)), usize::MAX, rng);
            remove_from_pool = true;
        }
        25002 => {
            let pool = pool_required(pool, strategy_id)?;
            candidates = sample_pool_pref(
                pool,
                |e| e.min_realm <= level && ((e.sect == Some(sect) && (e.career.is_none() || e.career == _career)) || (e.sect.is_none() && e.career.is_some() && e.career == _career)),
                |e| e.min_realm >= 3 && !seen.contains(&e.card_id),
                3,
                rng,
            );
            remove_from_pool = true;
        }
        26004 => {
            let pool = pool_required(pool, strategy_id)?;
            let table = cards_required(cards, strategy_id)?;
            candidates = sample_pool_ids(
                pool,
                |e| table.realm(e.card_id) == level && ((e.sect == Some(sect) && (e.career.is_none() || e.career == _career)) || (e.sect.is_none() && e.career.is_some() && e.career == _career)),
                usize::MAX,
                rng,
            );
            remove_from_pool = true;
        }
        23047 => {
            let pool = pool_required(pool, strategy_id)?;
            let n = row.other_params.first().copied().unwrap_or(3).max(1) as usize;
            candidates = sample_pool_ids(
                pool,
                |e| (e.min_realm == level || e.min_realm == prev_realm) && ((e.sect == Some(sect) && (e.career.is_none() || e.career == _career)) || (e.sect.is_none() && e.career.is_some() && e.career == _career)),
                n,
                rng,
            );
            remove_from_pool = true;
        }
        7015 => {
            let table = cards_required(cards, strategy_id)?;
            let n = row.other_params.first().copied().unwrap_or(4).max(1) as usize;
            candidates = sample_table_ids(
                table,
                |i| {
                    !i.hidden
                        && i.owner.is_none()
                        && i.available_in_season(crate::global_env::XIAN_MO_SEASON_MECHANISM)
                        && i.name.contains('剑')
                        && (i.realm == level || i.realm == prev_realm)
                },
                n,
                rng,
            );
        }
        7073 => {
            // `修为减1，从TALENT_189领悟的牌中选择1张获得（需满足
            // 当前境界）`: learned cards (deduped, table-known,
            // realm <= level); empty -> fail closed below.
            let table = cards_required(cards, strategy_id)?;
            let learned = state.wujian_learned.clone();
            for card in learned {
                if table.contains(card)
                    && table.realm(card) <= level
                    && !candidates.contains(&card)
                {
                    candidates.push(card);
                }
            }
        }
        7029 => {
            let table = cards_required(cards, strategy_id)?;
            for idx in 0..5usize {
                let pool_: Vec<i64> = table_ids_sorted(table)
                    .into_iter()
                    .filter(|&c| {
                        crate::cards::card_star(c) == 1
                            && table
                                .get(c)
                                .filter(|i| {
                                    !i.hidden
                                        && i.owner.is_none()
                                        && i.available_in_season(
                                            crate::global_env::XIAN_MO_SEASON_MECHANISM,
                                        )
                                })
                                .and_then(|i| {
                                    super::trait_draws::wuxing_element_index(i)
                                })
                                .map(|e| e == idx)
                                .unwrap_or(false)
                    })
                    .collect();
                candidates.extend(rng.sample_without_replacement(&pool_, 1));
            }
        }
        10001 => {
            let table = cards_required(cards, strategy_id)?;
            let n = row.other_params.first().copied().unwrap_or(3).max(1) as usize;
            candidates = sample_table_ids(
                table,
                |i| {
                    i.sect == Some(sect)
                        && i.subcategory == 6
                        && i.available_in_season(crate::global_env::XIAN_MO_SEASON_MECHANISM)
                },
                n,
                rng,
            );
        }
        10003 => {
            let table = cards_required(cards, strategy_id)?;
            let n = row.other_params.first().copied().unwrap_or(3).max(1) as usize;
            let all: Vec<i64> = table_ids_sorted(table)
                .into_iter()
                .filter(|&c| {
                    crate::cards::card_star(c) == 2
                        && (table.realm(c) == 4 || table.realm(c) == 5)
                        && table.get(crate::cards::base_id(c)).is_some_and(|b| {
                            !b.hidden
                                && b.owner.is_none()
                                && b.available_in_season(
                                    crate::global_env::XIAN_MO_SEASON_MECHANISM,
                                )
                        })
                        && table
                            .get(c)
                            .is_some_and(|i| i.sect == Some(sect))
                })
                .collect();
            candidates = rng.sample_without_replacement(&all, n);
        }
        11001..=11004 => {
            let table = cards_required(cards, strategy_id)?;
            let pool = pool_required(pool, strategy_id)?;
            let grant_sect = match strategy_id {
                11001 => 1,
                11002 => 2,
                11003 => 3,
                _ => 4,
            };
            let n = row.other_params.first().copied().unwrap_or(7).max(1) as usize;
            let from_pool: Vec<i64> = pool
                .entries
                .iter()
                .filter(|e| {
                    e.remaining > 0
                        && e.sect == Some(grant_sect)
                        && e.min_realm >= prev_realm
                        && e.min_realm <= level
                })
                .map(|e| e.card_id)
                .collect();
            if !from_pool.is_empty() {
                candidates = rng.sample_without_replacement(&from_pool, n);
            } else {
                let all: Vec<i64> = table_ids_sorted(table)
                    .into_iter()
                    .filter(|&c| {
                        crate::cards::card_star(c) == 1
                            && table.realm(c) >= prev_realm
                            && table.realm(c) <= level
                            && table
                                .get(c)
                                .map(|i| {
                                    !i.hidden
                                        && i.owner.is_none()
                                        && i.available_in_season(
                                            crate::global_env::XIAN_MO_SEASON_MECHANISM,
                                        )
                                        && i.sect == Some(grant_sect)
                                })
                                .unwrap_or(false)
                    })
                    .collect();
                candidates = rng.sample_without_replacement(&all, n);
            }
        }
        40001..=40020 => {
            let table = cards_required(cards, strategy_id)?;
            let _pool = pool_required(pool, strategy_id)?;
            let target_sect = row.sect.unwrap_or(sect);
            let n = row.other_params.first().copied().unwrap_or(2).max(1) as usize;
            let special = sample_table_ids(
                table,
                |i| {
                    i.hidden
                        && i.owner.is_none()
                        && i.sect == Some(target_sect)
                        && matches!(i.realm, 4 | 5)
                        && npc40_trait_matches(strategy_id, i)
                },
                n,
                rng,
            );
            let normal = sample_table_ids(
                table,
                |i| {
                    !i.hidden
                        && i.owner.is_none()
                        && i.sect == Some(target_sect)
                        && matches!(i.realm, 4 | 5)
                        && i.available_in_season(crate::global_env::XIAN_MO_SEASON_MECHANISM)
                        && npc40_trait_matches(strategy_id, i)
                },
                n,
                rng,
            );
            candidates.extend(special);
            candidates.extend(normal);
        }
        _ => unreachable!(),
    }
    if candidates.is_empty() {
        return Err(GlobalError::IllegalAction(format!(
            "xianmo {strategy_id} has no pick candidates"
        )));
    }
    state.note_seen(hand, grid);
    if strategy_id != 18005
        && !matches!(strategy_id, 7029 | 10001 | 10003)
        && !(40001..=40020).contains(&strategy_id)
    {
        *exp -= 1;
    }
    if let Some(pay) = life_pay {
        state.note_seen(hand, grid);
    if strategy_id != 18005 {
            *life = (*life - pay).max(1);
        }
    }
    if row.category == "ActiveCoolDown" {
        state.counters.insert(strategy_id, round as i64);
    } else {
        state.counters.insert(strategy_id, used + 1);
    }
    state.pending_card_pick = Some(PendingXianMoCardPick {
        strategy_id,
        candidates,
        remove_from_pool,
        grant_star_override,
    });
    Ok(())
}

/// Guarded picker entry: held / usable-count / cooldown checks,
/// then [`apply_picker_use`]. Both `apply_use` (direct callers,
/// empty opponent grid) and `step_use_xian_mo` (real opponent grid
/// for `5006`) route here, so the two paths can never diverge.
#[allow(clippy::too_many_arguments)]
pub fn apply_picker_use_guarded(
    tables: &XianMoTables,
    state: &mut XianMoState,
    round: u32,
    strategy_id: i64,
    life: &mut i64,
    hand: &mut Vec<i64>,
    exp: &mut i64,
    grid: &mut [i64],
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    career: Option<i64>,
    level: i64,
    sect: i64,
    rng: &mut crate::offers::OfferRng,
    last_opponent_grid: &[i64],
) -> GlobalResult<()> {
    let row = tables.strategy(strategy_id).ok_or_else(|| {
        GlobalError::Unmodeled(format!("xianmo strategy {strategy_id} has no config row"))
    })?;
    if state.pending_card_pick.is_some() {
        return Err(GlobalError::IllegalAction(
            "xianmo card pick is still pending; resolve it before using another strategy".into(),
        ));
    }
    if !state.held().contains(&strategy_id) {
        return Err(GlobalError::IllegalAction(format!(
            "xianmo {strategy_id} is not held"
        )));
    }
    let used = match row.category.as_str() {
        "ActiveCountable" => {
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
            used
        }
        "ActiveCoolDown" => {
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
            0
        }
        other => {
            return Err(GlobalError::Unmodeled(format!(
                "xianmo strategy {strategy_id} ({other}) use effect is unmodeled"
            )));
        }
    };
    apply_picker_use(
        tables, state, round, strategy_id, life, hand, exp, grid, pool, cards, career, level,
        sect, rng, used, last_opponent_grid,
    )
}
