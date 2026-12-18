//! Data-driven trait-filtered XianMo draws: 21 ZhuJi-gated
//! `ActiveCountable` rows (2017-2035, 2038, 2039), 13
//! `ActiveCoolDown` rows (15002-15013, 15017), plus the two npc-7
//! bonus rows sharing the same predicates (`7013` 4-way draw,
//! `7072` upgrade-or-draw).
//!
//! Every predicate below is a `CardTable` field check (`name` /
//! `desc` / `sect` / `attack_count`), never a hardcoded card-id
//! table. Evidence for the field mapping (`XianMoStrategyConfig`
//! `XianMoStrategyConfig` + `localization.json` `XianMoStrategyDesc_*`,
//! Steam build 26776454:
//!
//! - Name predicates (`云剑`, `狂剑`, `灵剑`, `剑阵`, `星弈`, `崩拳`,
//!   the five element names, `雷`, `混元`) mirror the battle-side
//!   `IsYunJian` / `IsKuangJian` / `IsJianZhen` / spirit-sword /
//!   BengQuan / `element_from_card` / 雷 checks recorded in
//!   `engine-rust/src/replay/support.rs` and `shared/data/base-card-traits.json`
//!   (`cloudSword` / `bengQuan` / `spiritSword` /
//!   `element:<element>`), all `card.name.contains(..)`. In
//!   particular `2024` (`抽1张雷牌`) is the name-`雷` check used
//!   throughout the battle kernel, not a `subcategory` value
//!   (`subcategory` in `CardConfig` is the card family
//!   (`MiShu` / `SpecialSectTalentCard` / `RongHui` / …), not the
//!   sword/element trait).
//! - Keyword predicates (`剑意`, `卦象`, `后招`, `气势`, `体魄`,
//!   `身法`, `负面状态`, `再次行动`, `[灵气]`, `[防]`) use the
//!   bracketed keyword token `desc.contains("[X]")`: strategy
//!   texts read `描述中含【KEYWORD_X】相关效果` (and literally
//!   `[灵气]` / `[防]` for 2038/2039), and the client defines a
//!   card's keyword set as the `[X]` tokens in its description
//!   (`ConfigExtension.GetKeywordsDesc`). The numeric
//!   `jianYi` / `guaXiang` / `actionAgain` / `physique` config
//!   fields are battle-amount configs (consumed at execution),
//!   not keyword membership — e.g. `狂剑•炎舞` has `[再次行动]`
//!   in its description but no `actionAgain` field, because the
//!   re-action is conditional — so they are deliberately not
//!   read here and `CardInfo` needs no extension: `name`,
//!   `desc`, `sect`, `attack_count` carry every predicate.
//! - `2026` (`描述中含生命相关效果的牌`, no brackets) uses the
//!   plain substring `生命` in the description; `[生命]` would
//!   match only 8 base cards and is not what the text says.
//!   `2021` (`默认攻击次数≥2`) uses the `attack_count` field
//!   (missing → 1, the `train.py` default already modeled by
//!   `CardInfo`).
//! - Sect scope follows the strategy text verbatim: rows whose
//!   description says `门派牌` draw from the player's sect
//!   (`entry.sect == Some(sect)`, the `pool.draw(Some(sect), …)`
//!   model used by 2002/15014); rows saying just `牌` draw from
//!   the whole pool.
//! - YuanYing+ preference (`优先取元婴期以上`, every
//!   `ActiveCoolDown` row except 15006 and 15007) means pool groups whose
//!   minimum realm is `>= 4` first — the `min_realm >= 4`
//!   preferred-entry model of the evidenced 15001 / 15014 /
//!   25007 draws (`use_effects.rs` / `actions.rs`). Within the
//!   preferred (or fallback) set the pick is uniform via the
//!   round RNG, mirroring those arms; the server-side draw
//!   distribution for these rows is unwitnessed by traces, so
//!   weighting is recorded as a hypothesis.
//! - ZhuJi gate: `UseXianMoStrategyPanel.CanUseXianMoStrategy`
//!   blocks 2017-2039 (and 2037/10002) while the player is
//!   LianQi (`level == 1`), i.e. `level >= 2` here mirrors the
//!   `24012` Jindan gate (`IllegalAction`).
//! - `15004` 五行 cards are the five-element cards (name holds
//!   `金灵`/`木灵`/`水灵`/`火灵`/`土灵`, per
//!   `CardKeywordDesc_五行` and `element_from_card`); `五行`-in-
//!   name cards (五行刺, …) carry no single `所属五行`, so they
//!   are not in the candidate set and cannot match the
//!   same-element preference. The element is the name token;
//!   grid[0] with no element token yields no preference.
//!
//! Pool access: draws read `pool.entries` directly (name groups
//! with `remaining` copies) with the trait predicate applied to
//! the group's representative `CardTable` entry, so the
//! neither-sect-nor-career exclusion baked into
//! `CardPool::draw_filtered(None, None, …)` does not silently
//! drop trait cards. `card_pool.rs` itself is untouched.

use crate::cards::CardInfo;
use crate::global_env::{GlobalError, GlobalResult};

/// The five `五行` element tokens (`CardKeywordDesc_五行`).
/// The index identifies the element for the 15004 same-element
/// preference.
pub const WUXING_TOKENS: [&str; 5] = ["金灵", "木灵", "水灵", "火灵", "土灵"];

/// The four npc-7 `7013` name tokens (drawn in this order).
pub const FOUR_WAY_TOKENS: [&str; 4] = ["云剑", "狂剑", "灵剑", "剑阵"];

/// `ActiveCountable` trait-draw rows (2017-2039 ZhuJi batch +
/// 7013).
pub(crate) fn is_trait_active_id(id: i64) -> bool {
    matches!(
        id,
        2017 | 2018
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
    )
}

/// `ActiveCoolDown` trait-draw rows (15002-15013, 15017 + 7072).
pub(crate) fn is_trait_cooldown_id(id: i64) -> bool {
    matches!(
        id,
        15002 | 15003
            | 15004
            | 15005
            | 15006
            | 15007
            | 15008
            | 15009
            | 15010
            | 15011
            | 15012
            | 15013
            | 15017
            | 7072
    )
}

/// ZhuJi-gated rows (`UseXianMoStrategyPanel`: LianQi blocked).
pub fn trait_requires_zhuji(id: i64) -> bool {
    matches!(
        id,
        2017 | 2018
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
    )
}

/// `门派牌` scope: only these rows restrict the draw to the
/// player's sect (per their `localization.json` description).
pub fn trait_sect_only(id: i64) -> bool {
    matches!(
        id,
        2020 | 2021
            | 2023
            | 2025
            | 2033
            | 2034
            | 2035
            | 2038
            | 2039
            | 15007
            | 15011
    )
}

/// 15006 prefers the current realm and 15007 has no realm preference.
pub fn trait_prefers_yuanying(id: i64) -> bool {
    matches!(
        id,
        15002 | 15003
            | 15004
            | 15005
            | 15008
            | 15009
            | 15010
            | 15011
            | 15012
            | 15013
            | 15017
    )
}

/// `五行` element index from the card name (`None` when the card
/// is not a five-element card).
pub fn wuxing_element_index(info: &CardInfo) -> Option<usize> {
    WUXING_TOKENS.iter().position(|t| info.name.contains(t))
}

pub fn is_wuxing_card(info: &CardInfo) -> bool {
    wuxing_element_index(info).is_some()
}

/// Bracketed keyword check `desc.contains("[keyword]")`
/// (allocation-free: scans for the keyword and checks the
/// surrounding `[` / `]` bytes; match indices are on char
/// boundaries, so byte slicing is safe).
pub fn desc_has_keyword(info: &CardInfo, keyword: &str) -> bool {
    info.desc.match_indices(keyword).any(|(start, _)| {
        start > 0
            && info.desc.as_bytes()[start - 1] == b'['
            && info.desc[start + keyword.len()..].starts_with(']')
    })
}

/// The single-trait predicate of a trait-draw strategy, applied
/// to a `CardInfo` row (pool entries apply it to the group's
/// representative card). Sect scope is separate
/// ([`trait_sect_only`]); `7013` returns whether the card is in
/// any of its four name tokens (the use itself draws per token);
/// `7072` returns the `云剑` fallback predicate.
pub fn trait_matches(id: i64, info: &CardInfo) -> bool {
    match id {
        2017 | 15002 | 7072 => info.name.contains("云剑"),
        2018 | 15017 => info.name.contains("狂剑"),
        2019 | 15003 => info.name.contains("剑阵"),
        15005 => info.name.contains("灵剑"),
        2022 | 15008 => info.name.contains("星弈"),
        2032 | 15010 => info.name.contains("崩拳"),
        2027 => info.name.contains("木灵"),
        2028 => info.name.contains("火灵"),
        2029 => info.name.contains("土灵"),
        2030 => info.name.contains("金灵"),
        2031 => info.name.contains("水灵"),
        2024 => info.name.contains("雷"),
        15007 => info.name.contains("混元"),
        2020 | 15006 => desc_has_keyword(info, "剑意"),
        2023 | 15009 => desc_has_keyword(info, "卦象"),
        2025 => desc_has_keyword(info, "后招"),
        2033 => desc_has_keyword(info, "气势"),
        2034 | 15011 => desc_has_keyword(info, "体魄"),
        2035 => desc_has_keyword(info, "身法"),
        15012 => desc_has_keyword(info, "负面状态"),
        15013 => desc_has_keyword(info, "再次行动") || desc_has_keyword(info, "身法"),
        2038 => desc_has_keyword(info, "灵气"),
        2039 => desc_has_keyword(info, "防"),
        2026 => info.desc.contains("生命"),
        2021 => info.attack_count >= 2.0,
        15004 => is_wuxing_card(info),
        7013 => FOUR_WAY_TOKENS.iter().any(|t| info.name.contains(t)),
        _ => false,
    }
}

/// One trait draw from the pool: entries with copies left, the
/// optional sect filter, and `pred` on the representative card.
/// `prefer_yuanying` restricts to `min_realm >= 4` groups when
/// any exist; `element` (15004) first restricts to that
/// `五行` element when any exist. The pick is uniform among the
/// final candidates via `rng` (mirroring the 15001 / 15014
/// preferred-entry picks); `None` when nothing matches.
pub(crate) fn draw_matching(
    pool: &mut crate::card_pool::CardPool,
    table: &crate::cards::CardTable,
    pred: impl Fn(&CardInfo) -> bool,
    sect_filter: Option<i64>,
    prefer_yuanying: bool,
    element: Option<usize>,
    rng: &mut crate::offers::OfferRng,
) -> Option<i64> {
    let mut candidates: Vec<usize> = pool
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            e.remaining > 0
                && sect_filter.map(|s| e.sect == Some(s)).unwrap_or(true)
                && table.get(e.card_id).map(&pred).unwrap_or(false)
        })
        .map(|(i, _)| i)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    if let Some(elem) = element {
        let same: Vec<usize> = candidates
            .iter()
            .copied()
            .filter(|&i| {
                table
                    .get(pool.entries[i].card_id)
                    .and_then(wuxing_element_index)
                    == Some(elem)
            })
            .collect();
        if !same.is_empty() {
            candidates = same;
        }
    }
    if prefer_yuanying {
        let preferred: Vec<usize> = candidates
            .iter()
            .copied()
            .filter(|&i| pool.entries[i].min_realm >= 4)
            .collect();
        if !preferred.is_empty() {
            candidates = preferred;
        }
    }
    let pick = candidates[rng.below(candidates.len())];
    pool.entries[pick].remaining -= 1;
    Some(pool.entries[pick].card_id)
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

/// Hand-then-grid upgrade slots of upgradeable `云剑` cards
/// (7072): name holds `云剑`, not `noUpgrade`, and the `+10000`
/// tier exists (the `is_random_upgrade_target` upgradeability
/// model without the 1-star restriction, matching the row's
/// `若没有可升级的牌` wording).
fn yunjian_upgrade_slots(
    table: &crate::cards::CardTable,
    hand: &[i64],
    grid: &[i64],
) -> Vec<(bool, usize)> {
    let upgradeable = |c: i64| {
        c != 0
            && table.contains(c + 10_000)
            && table
                .get(c)
                .map(|i| i.name.contains("云剑") && !i.no_upgrade)
                .unwrap_or(false)
    };
    let mut slots: Vec<(bool, usize)> = hand
        .iter()
        .enumerate()
        .filter(|(_, &c)| upgradeable(c))
        .map(|(i, _)| (true, i))
        .collect();
    slots.extend(
        grid
            .iter()
            .enumerate()
            .filter(|(_, &c)| upgradeable(c))
            .map(|(i, _)| (false, i)),
    );
    slots
}

/// `ActiveCountable` trait-draw arms. Called from `apply_use`
/// after the held / `countParam` checks; `used` is the pre-use
/// counter. Pool/table presence is validated before any
/// mutation (protocol.rs error-path purity).
pub(crate) fn apply_trait_active(
    state: &mut super::XianMoState,
    _round: u32,
    strategy_id: i64,
    chance: &mut i64,
    hand: &mut Vec<i64>,
    exp: &mut i64,
    _grid: &mut [i64],
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    level: i64,
    sect: i64,
    rng: &mut crate::offers::OfferRng,
    used: i64,
) -> GlobalResult<()> {
    if strategy_id == 7013 {
        let table = cards_required(cards, 7013)?;
        let pool = pool_required(pool, 7013)?;
        let has_any = FOUR_WAY_TOKENS.iter().any(|token| {
            pool.entries.iter().any(|e| {
                e.remaining > 0
                    && table
                        .get(e.card_id)
                        .map(|i| i.name.contains(token))
                        .unwrap_or(false)
            })
        });
        if !has_any {
            return Err(GlobalError::IllegalAction(
                "xianmo 7013 needs at least one cloud/crazy/spirit sword-formation card in the pool"
                    .into(),
            ));
        }
        *exp -= 4;
        for token in FOUR_WAY_TOKENS {
            if let Some(c) = draw_matching(
                pool,
                table,
                |i: &CardInfo| i.name.contains(token),
                None,
                false,
                None,
                rng,
            ) {
                hand.push(c);
            }
        }
        state.counters.insert(strategy_id, used + 1);
        return Ok(());
    }
    if trait_requires_zhuji(strategy_id) && level < 2 {
        return Err(GlobalError::IllegalAction(format!(
            "xianmo {strategy_id} needs ZhuJi (level >= 2, level {level})"
        )));
    }
    let table = cards_required(cards, strategy_id)?;
    let pool = pool_required(pool, strategy_id)?;
    *exp -= 1;
    *chance += 1;
    let sect_filter = if trait_sect_only(strategy_id) {
        Some(sect)
    } else {
        None
    };
    if let Some(c) = draw_matching(
        pool,
        table,
        |i: &CardInfo| trait_matches(strategy_id, i),
        sect_filter,
        false,
        None,
        rng,
    ) {
        hand.push(c);
    }
    state.counters.insert(strategy_id, used + 1);
    Ok(())
}

/// `ActiveCoolDown` trait-draw arms. Called from `apply_use`
/// after the held / cooldown checks; `counters[id]` stores the
/// use round. Pool/table presence is validated before any
/// mutation.
pub(crate) fn apply_trait_cooldown(
    state: &mut super::XianMoState,
    round: u32,
    strategy_id: i64,
    hand: &mut Vec<i64>,
    exp: &mut i64,
    grid: &mut [i64],
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    sect: i64,
    level: i64,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<()> {
    if strategy_id == 7072 {
        let table = cards_required(cards, 7072)?;
        let slots = yunjian_upgrade_slots(table, hand, grid);
        if let Some((in_hand, i)) = slots.get(rng.below(slots.len())).copied() {
            if in_hand {
                hand[i] += 10_000;
            } else {
                grid[i] += 10_000;
            }
            state.counters.insert(strategy_id, round as i64);
            return Ok(());
        }
        let pool = pool_required(pool, 7072)?;
        *exp -= 1;
        if let Some(c) = draw_matching(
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
        state.counters.insert(strategy_id, round as i64);
        return Ok(());
    }
    let table = cards_required(cards, strategy_id)?;
    let pool = pool_required(pool, strategy_id)?;
    *exp -= 1;
    let element = if strategy_id == 15004 {
        grid
            .first()
            .copied()
            .filter(|&c| c != 0)
            .and_then(|c| table.get(c))
            .and_then(wuxing_element_index)
    } else {
        None
    };
    if strategy_id == 15006 {
        if let Some(card) = draw_matching_at_realm(
            pool, table, |info| trait_matches(strategy_id, info), None, level, rng,
        ) {
            hand.push(card);
            state.counters.insert(strategy_id, round as i64);
            return Ok(());
        }
    }
    let sect_filter = if trait_sect_only(strategy_id) {
        Some(sect)
    } else {
        None
    };
    if let Some(c) = draw_matching(
        pool,
        table,
        |i: &CardInfo| trait_matches(strategy_id, i),
        sect_filter,
        trait_prefers_yuanying(strategy_id),
        element,
        rng,
    ) {
        hand.push(c);
    }
    state.counters.insert(strategy_id, round as i64);
    Ok(())
}

/// Realm-filtered trait draw (Fate `4007` `该境界的云剑`):
/// pool entries whose representative card matches `pred` and whose
/// `min_realm == realm` (the same current-realm group model as 2016).
/// Uniform among candidates via `rng`; `None` when nothing matches.
pub(crate) fn draw_matching_at_realm(
    pool: &mut crate::card_pool::CardPool,
    table: &crate::cards::CardTable,
    pred: impl Fn(&CardInfo) -> bool,
    sect_filter: Option<i64>,
    realm: i64,
    rng: &mut crate::offers::OfferRng,
) -> Option<i64> {
    let candidates: Vec<usize> = pool
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            e.remaining > 0
                && e.min_realm == realm
                && sect_filter.map(|s| e.sect == Some(s)).unwrap_or(true)
                && table.get(e.card_id).map(&pred).unwrap_or(false)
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

/// Most frequent `五行` element among `grid` cards (`4004`/`4014`
/// preference): counts `wuxing_element_index` per non-empty slot and
/// returns the index with the highest count (smallest index on ties,
/// so grid-order noise cannot flip the result deterministically).
/// `None` when the grid holds no five-element card.
pub(crate) fn most_frequent_wuxing_element(
    table: &crate::cards::CardTable,
    grid: &[i64],
) -> Option<usize> {
    let mut counts = [0i64; 5];
    for &c in grid {
        if c == 0 {
            continue;
        }
        if let Some(elem) = table.get(c).and_then(wuxing_element_index) {
            counts[elem] += 1;
        }
    }
    if counts.iter().all(|&n| n == 0) {
        return None;
    }
    let mut best = 0usize;
    for i in 1..5 {
        if counts[i] > counts[best] {
            best = i;
        }
    }
    Some(best)
}
