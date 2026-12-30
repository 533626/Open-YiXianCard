//! Talent (仙命) registry from the evaluator talent archive (479 entries).
//!
//! Only generally-decodable immediate effects are executed here; per-talent
//! chains stay unmodeled until individually evidenced.

use std::collections::HashMap;

use serde::Deserialize;

use crate::global_env::{GlobalError, GlobalResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TalentInfo {
    pub talent_id: i64,
    pub name: String,
    pub desc: String,
    pub other_params: Vec<i64>,
}

#[derive(Deserialize)]
struct TalentFile {
    talents: Vec<TalentRow>,
}

#[derive(Deserialize)]
struct TalentRow {
    id: serde_json::Value,
    #[serde(rename = "talentId", default)]
    talent_id: serde_json::Value,
    #[serde(default)]
    name: String,
    #[serde(default)]
    desc: String,
    #[serde(rename = "otherParams", default)]
    other_params: serde_json::Value,
}

fn parse_int(value: &serde_json::Value) -> i64 {
    value
        .as_i64()
        .unwrap_or_else(|| value.as_str().and_then(|s| s.parse().ok()).unwrap_or(0))
}

fn parse_params(value: &serde_json::Value) -> Vec<i64> {
    if let Some(arr) = value.as_array() {
        return arr.iter().map(parse_int).collect();
    }
    if let Some(s) = value.as_str() {
        return s
            .trim_matches(|c| c == '[' || c == ']')
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
    }
    Vec::new()
}

#[derive(Debug, Clone, Default)]
pub struct TalentTable {
    by_id: HashMap<i64, TalentInfo>,
}

impl TalentTable {
    pub fn load(path: &std::path::Path) -> GlobalResult<Self> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| GlobalError::InvalidConfig(format!("read {}: {e}", path.display())))?;
        let file: TalentFile = serde_json::from_str(&raw)
            .map_err(|e| GlobalError::InvalidConfig(format!("parse talent archive: {e}")))?;
        let by_id = file
            .talents
            .into_iter()
            .map(|r| {
                (
                    parse_int(&r.id),
                    TalentInfo {
                        talent_id: parse_int(&r.talent_id),
                        name: r.name,
                        desc: r.desc,
                        other_params: parse_params(&r.other_params),
                    },
                )
            })
            .collect();
        Ok(Self { by_id })
    }

    pub fn get(&self, talent_id: i64) -> Option<&TalentInfo> {
        self.by_id.get(&talent_id)
    }

    /// Look up a held talent by its base talentId (archive rows are tiered).
    pub fn find_by_talent_id(&self, held: &[i64], talent_id: i64) -> Option<&TalentInfo> {
        held.iter()
            .filter_map(|id| self.by_id.get(id))
            .find(|t| t.talent_id == talent_id)
    }

    pub fn held_has_talent_id(&self, held: &[i64], talent_id: i64) -> bool {
        self.find_by_talent_id(held, talent_id).is_some()
    }

    /// The recurring grant of 灯灵觉醒 is determined by the public talent list.
    pub fn lamp_draws(&self, held: &[i64]) -> i64 {
        self.find_by_talent_id(held, 28)
            .map_or(0, |info| info.other_params.get(1).copied().unwrap_or(1))
    }

    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }
}

/// Immediate life gain on talent selection: desc `[命元]+{otherParams[i]}`
/// (e.g. talent 8 休养生息 +14, verified live at breakthrough).
pub fn immediate_life_gain(table: &TalentTable, talent_id: i64) -> i64 {
    let Some(info) = table.get(talent_id) else {
        return 0;
    };
    if let Some(n) = desc_number(&info.desc, "[命元]+", info) {
        return n;
    }
    if let Some(n) = desc_number(&info.desc, "命元+", info) {
        return n;
    }
    0
}

/// Signed life delta on talent selection: handles both heal (+命元) and costs (命元减).
/// 4002 命途-陨星淬体：持有时选 talentId 59 的命元扣减减半
/// （R4c-D-p2-turkey 首证 20059 -8→-4；奇数成本未验证，取整除）。
pub fn halve_cost_for_fate_4002(
    table: &TalentTable,
    held_4002: bool,
    picked: i64,
    delta: i64,
) -> i64 {
    if delta < 0 && held_4002 && table.held_has_talent_id(&[picked], 59) {
        delta / 2
    } else {
        delta
    }
}

pub fn immediate_life_delta(table: &TalentTable, talent_id: i64) -> i64 {
    let Some(info) = table.get(talent_id) else {
        return 0;
    };
    // 云之道 (20069) grants life up front, then describes a recurring battle effect.
    if info.desc.contains("每") && !info.desc.starts_with("命元+") {
        return 0;
    }
    let mut delta = 0;
    if let Some(n) = desc_number(&info.desc, "[命元]+", info) {
        delta += n;
    } else if let Some(n) = desc_number(&info.desc, "命元+", info) {
        delta += n;
    }
    if let Some(n) = desc_number(&info.desc, "命元减", info) {
        delta -= n;
    }
    delta
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_loads_and_heal_pattern_decodes() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..").join(crate::tables::TALENT_ARCHIVE);
        let raw = std::fs::read_to_string(&path).unwrap();
        let file: TalentFile = serde_json::from_str(&raw).unwrap();
        let table = TalentTable::load(&path).unwrap();
        assert_eq!(table.len(), file.talents.len());
        assert_eq!(immediate_life_gain(&table, 8), 14);
    }

    #[test]
    fn talent_171_grants_physique_and_cap() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let table = TalentTable::load(&root.join(crate::tables::TALENT_ARCHIVE))
            .unwrap();
        assert_eq!(immediate_gains(&table, 171), (0, 0, 0, 3));
        assert_eq!(immediate_gains_with_physique_cap(&table, 171), (0, 0, 0, 3, 3));
    }

    #[test]
    fn fate_4002_halves_talent_59_cost_only() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..").join(crate::tables::TALENT_ARCHIVE);
        let table = TalentTable::load(&path).unwrap();
        assert_eq!(immediate_life_delta(&table, 20059), -8);
        assert_eq!(halve_cost_for_fate_4002(&table, true, 20059, -8), -4);
        assert_eq!(halve_cost_for_fate_4002(&table, false, 20059, -8), -8);
        assert_eq!(halve_cost_for_fate_4002(&table, true, 138, -8), -8);
        assert_eq!(halve_cost_for_fate_4002(&table, true, 20059, 5), 5);
        assert_eq!(halve_cost_for_fate_4002(&table, true, 20059, 0), 0);
    }
}

/// Opening-talent "首轮多抽{otherParams[i]}张牌" draws (e.g. 48 运筹帷幄:
/// headless traces show 6 opening cards for 2000004, whose opening talent
/// is 48). Summed over held talents.
pub fn first_round_extra_draws(table: &TalentTable, talents: &[i64]) -> i64 {
    talents
        .iter()
        .filter_map(|id| table.get(*id))
        .map(|info| desc_number(&info.desc, "首轮多抽", info).unwrap_or(0))
        .sum()
}

/// Opening card outside the personal pool (TalentDesc_92, 104, 204).
pub(crate) fn opening_card(table: &TalentTable, tid: i64) -> Option<i64> {
    let desc = &table.get(tid)?.desc;
    ["游戏开始时获得一张【", "游戏开始时获得1张【", "初始获得1张【"]
        .iter()
        .find_map(|prefix| desc.split_once(prefix)?.1.split_once('】')?.0.parse().ok())
}

/// Resolve a named replacement and the associated refund from its original description.
pub(crate) fn apply_conversion(table: &TalentTable, held: &mut [i64], picked: i64) -> bool {
    let Some(info) = table.get(picked) else { return false };
    let Some((before, after)) = info.desc.split_once("”转变为“") else { return false };
    let Some((_, old)) = before.rsplit_once('“') else { return false };
    let Some((new, _)) = after.split_once('”') else { return false };
    let Some(slot) = held.iter_mut().find(|id| table.get(**id).is_some_and(|t| t.name == old)) else {
        return false;
    };
    let Some(target) = table.by_id.iter().filter(|(_, t)| t.name == new).map(|(&id, _)| id).min() else {
        return false;
    };
    *slot = target;
    info.desc.contains(&format!("加回因“{old}”而少加的修为"))
}

/// Transform copies already held at this boundary. Matching each original
/// face exactly once prevents a second upgrade in the same window.
pub(crate) fn transform_on_breakthrough(
    table: &TalentTable,
    cards: Option<&crate::cards::CardTable>,
    player: &mut crate::global_env::SeatState,
) {
    let realms = ["", "炼气", "筑基", "金丹", "元婴", "化神"];
    let Some(realm) = realms.get(player.level as usize) else { return };
    for &held in &player.talents {
        let Some(t) = table.get(held) else { continue };
        let upgrade = desc_number(&t.desc, "每次突破时升级手牌或卡组中的【", t);
        let change = t.desc.split_once("突破至").and_then(|(_, clause)| {
            let text = clause.strip_prefix(realm)?.strip_prefix("期时手牌或卡组中的")?;
            Some((desc_number(text, "【", t)?, desc_number(text, "】变为【", t)?))
        });
        if upgrade.is_none() && change.is_none() {
            continue;
        }
        for card in player.hand.iter_mut().chain(&mut player.grid) {
            if let Some((old, new)) = change.filter(|&(old, _)| crate::cards::base_id(*card) == old) {
                // 204 changes the nunchaku family before 208 removes 204.
                // Keep already earned stars on both held and deployed copies.
                let target = new + (*card - old);
                if *card == old || cards.is_some_and(|ct| ct.contains(target)) {
                    *card = target;
                }
            } else if upgrade == Some(crate::cards::base_id(*card))
                && cards.is_some_and(|ct| ct.contains(*card + 10_000))
            {
                *card += 10_000;
            }
        }
    }
}

/// Refine rewrite: "炼化卡牌时无法获得[修为]，改为加N[体魄]".
/// Returns N when any held talent matches the original text pattern.
pub fn refine_physique_rewrite(table: &TalentTable, talents: &[i64]) -> Option<i64> {
    if talents.iter().filter_map(|&id| table.get(id))
        .any(|t| t.desc.contains("加回因") && t.desc.contains("而少加的修为"))
    {
        return None;
    }
    for &tid in talents {
        let Some(info) = table.get(tid) else { continue };
        if !info.desc.contains("炼化卡牌时无法获得") {
            continue;
        }
        let marker = "改为加";
        let Some(start) = info.desc.find(marker) else {
            continue;
        };
        let rest = &info.desc[start + marker.len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<i64>() {
            return Some(n);
        }
    }
    None
}

/// Grant-card-on-select class: desc contains "获得…【{otherParams[i]}】".
/// Returns (count, card_id). Skips `157..=168` sect secret-card talents
/// handled by [`realm_gated_talent_card`] (which defer grants until
/// `target_realm` and inject `otherParams[2]` copies into the card pool).
pub fn grant_card_on_select(table: &TalentTable, talent_id: i64) -> Option<(i64, i64)> {
    let info = table.get(talent_id)?;
    if (157..=168).contains(&info.talent_id) || info.desc.contains("到达") {
        return None;
    }
    if !info.desc.contains("获得") {
        return None;
    }
    let marker = "【{otherParams[";
    let start = info.desc.find(marker)?;
    let rest = &info.desc[start + marker.len()..];
    let end = rest.find(']')?;
    let index: usize = rest[..end].parse().ok()?;
    let card_id = *info.other_params.get(index)?;
    // A parameterized count may use a different index than the granted card.
    let count = desc_number(&info.desc[..start], "获得", info).unwrap_or(1);
    Some((count.max(1), card_id))
}

/// Sect secret-card talents `157..=168` (`157..=168`, `10157..=10168`,
/// `20157..=20168`, `30157..=30168`): `otherParams = [card_id, target_realm, pool_copies]`.
/// Returns `(card_id, target_realm, pool_copies)`.
pub fn realm_gated_talent_card(table: &TalentTable, talent_id: i64) -> Option<(i64, i64, i64)> {
    let info = table.get(talent_id)?;
    if !(157..=168).contains(&info.talent_id) || info.other_params.len() < 2 {
        return None;
    }
    let card_id = info.other_params[0];
    let target_realm = info.other_params[1];
    let pool_copies = info.other_params.get(2).copied().unwrap_or(0).max(0);
    Some((card_id, target_realm, pool_copies))
}

pub(crate) fn sword_offer_count(table: &TalentTable, picked: i64) -> Option<usize> {
    let info = table.find_by_talent_id(&[picked], 190)?;
    desc_number(&info.desc, "从随机", info)?.try_into().ok()
}

// TalentConfig 10109..50109 are the resolved marks read by
// ReadyCardPreview and replay::innate_mark_elements. Their order differs
// from the element tags used by the deck and from 111's card list.
pub(crate) const INNATE_MARKS: [(&str, i64); 5] = [
    ("metal", 10109), ("water", 20109), ("wood", 30109), ("fire", 40109), ("earth", 50109),
];

pub(crate) fn battle_talents(held: &[i64], element: Option<&str>) -> Vec<i64> {
    let mut ids = held.to_vec();
    if let Some(slot) = ids.iter_mut().find(|id| **id == 109) {
        if let Some((_, id)) = INNATE_MARKS.iter().find(|(e, _)| Some(*e) == element) {
            *slot = *id;
        }
    }
    ids
}

pub(crate) fn innate_grant(info: &TalentInfo, element: &str) -> Option<i64> {
    // TalentDesc_111 lists the base ids but explicitly gives a tier.
    let base = crate::xian_mo::innate_lingzhen_card(element)?;
    let grade = desc_number(&info.desc, "对应的", info)?;
    Some(base + (grade - 1) * 10_000)
}

fn desc_number(desc: &str, marker: &str, table: &TalentInfo) -> Option<i64> {
    let start = desc.find(marker)? + marker.len();
    let rest = &desc[start..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if let Ok(n) = digits.parse::<i64>() {
        if !digits.is_empty() {
            return Some(n);
        }
    }
    let m = "{otherParams[";
    if let Some(ms) = rest.find(m) {
        let r2 = &rest[ms + m.len()..];
        if let Some(end) = r2.find(']') {
            if let Ok(i) = r2[..end].parse::<usize>() {
                return table.other_params.get(i).copied();
            }
        }
    }
    None
}

pub fn chance_cap_bonus(table: &TalentTable, held: &[i64]) -> i64 {
    held.iter()
        .filter_map(|&id| table.get(id))
        .filter_map(|info| desc_number(&info.desc, "换牌机会储存上限+", info))
        .sum()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PerRoundEffects {
    pub less_exp: i64,
    pub phys_draws: i64,
    pub sect_draws: i64,
    pub odd_chance: i64,
}

/// Per-round talent classes decodable from the original text (live-witnessed
/// in the Python stack): less-exp+physique draws, less-exp+sect draws,
/// odd-round replace chances.
pub fn per_round_effects(table: &TalentTable, talents: &[i64]) -> PerRoundEffects {
    let mut out = PerRoundEffects::default();
    for &tid in talents {
        let Some(info) = table.get(tid) else { continue };
        if let Some(n) = desc_number(&info.desc, "每轮少加", info) {
            if info.desc.contains("随机抽") {
                out.less_exp += n;
                out.phys_draws += desc_number(&info.desc, "随机抽", info).unwrap_or(0);
            }
        }
        if let Some(n) = desc_number(&info.desc, "每轮战斗后少加", info) {
            out.less_exp += n;
            out.sect_draws += desc_number(&info.desc, "多抽", info).unwrap_or(0);
        }
        if let Some(n) = desc_number(&info.desc, "奇数轮开始时多加", info) {
            out.odd_chance += n;
        }
    }
    out
}

/// Battle-result talent classes: on-loss chance/exp/permanent max HP,
/// on-win chances. Returns (chance, exp, extra_max_hp).
pub fn battle_result_effects(table: &TalentTable, talents: &[i64], won: bool) -> (i64, i64, i64) {
    let (mut chance, mut exp, mut max_hp) = (0, 0, 0);
    for &tid in talents {
        let Some(info) = table.get(tid) else { continue };
        if !won {
            if let Some(n) = desc_number(&info.desc, "每当战斗失败时换牌机会+", info) {
                chance += n;
                exp += desc_number(&info.desc, "且修为+", info).unwrap_or(0);
            }
            if let Some(n) = desc_number(&info.desc, "每次战斗失败后永久加", info) {
                max_hp += n;
            }
        } else if let Some(n) = desc_number(&info.desc, "每次战斗胜利后加", info) {
            chance += n;
        }
    }
    (chance, exp, max_hp)
}

/// Immediate-on-select classes beyond life/grant: returns
/// (exp, chance, extra_max_hp, physique) from unconditional clauses
/// (including negative costs such as 修为减, 换牌机会减, 生命上限减).
/// Splits multi-clause descriptions on `\n` / `\\n` / `；` so an
/// unconditional cost/gain on the opening clause (e.g. `136/138/139/140`
/// `生命上限减N`, `102/127/175/120/61/62/141/142/115`) is still applied
/// even when a later clause describes a per-round or battle effect.
pub fn immediate_gains(table: &TalentTable, talent_id: i64) -> (i64, i64, i64, i64) {
    let (exp, chance, max_hp, physique, _) = immediate_gains_with_physique_cap(table, talent_id);
    (exp, chance, max_hp, physique)
}

pub(crate) fn immediate_gains_with_physique_cap(
    table: &TalentTable,
    talent_id: i64,
) -> (i64, i64, i64, i64, i64) {
    let Some(info) = table.get(talent_id) else {
        return (0, 0, 0, 0, 0);
    };
    let mut exp = 0i64;
    let mut chance = 0i64;
    let mut max_hp = 0i64;
    let mut physique = 0i64;
    let mut physique_cap = 0i64;
    let normalized = info.desc.replace("\\n", "\n");
    for raw_clause in normalized.split(['\n', '；']) {
        let clause = raw_clause.trim();
        if clause.is_empty()
            || clause.contains("每")
            || clause.contains("战斗")
            || clause.contains("若")
            || clause.contains("当")
            || clause.contains("获胜")
            || clause.contains("战败")
        {
            continue;
        }
        if exp == 0 {
            if let Some(n) = desc_number(clause, "修为+", info) {
                exp = n;
            } else if let Some(n) = desc_number(clause, "修为减", info) {
                exp = -n;
            }
        }
        if chance == 0 {
            if let Some(n) = desc_number(clause, "换牌机会+", info) {
                chance = n;
            } else if let Some(n) = desc_number(clause, "换牌机会减", info) {
                chance = -n;
            }
        }
        if max_hp == 0 {
            if let Some(n) = desc_number(clause, "生命上限+", info) {
                max_hp = n;
            } else if let Some(n) = desc_number(clause, "生命上限减", info) {
                max_hp = -n;
            }
        }
        let combined = desc_number(clause, "体魄及体魄上限+", info);
        if physique == 0 {
            physique = combined
                .or_else(|| desc_number(clause, "[体魄]+", info))
                .or_else(|| desc_number(clause, "体魄+", info))
                .unwrap_or(0);
        }
        if physique_cap == 0 {
            physique_cap = combined
                .or_else(|| desc_number(clause, "体魄上限+", info))
                .or_else(|| desc_number(clause, "体魄上限减", info).map(|n| -n))
                .unwrap_or(0);
        }
    }
    (exp, chance, max_hp, physique, physique_cap)
}

/// Named-draw class on select: 抽N张"X"牌 (X = card-name fragment).
/// Supports both:
/// - 抽{otherParams[0]}张名字含“雷”的牌
/// - 命元减{otherParams[1]}（最低减到1）；抽{otherParams[0]}张名字含“雷”的牌
///
/// Returns (count, name fragment, life_cost) when the text matches.
pub fn named_draw(table: &TalentTable, talent_id: i64) -> Option<(i64, String, i64)> {
    let info = table.get(talent_id)?;
    if !info.desc.contains("抽") {
        return None;
    }
    let count = desc_number(&info.desc, "抽", info)?;
    let open = info.desc.find('“')? + '“'.len_utf8();
    let close = info.desc[open..].find('”')? + open;
    let life_cost = if info.desc.contains("命元减") {
        desc_number(&info.desc, "命元减", info).unwrap_or(0)
    } else {
        0
    };
    Some((count, info.desc[open..close].to_string(), life_cost))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrawEffectOnSelect {
    Any(i64),
    Sect(i64),
    Career(i64),
    ExactRealm {
        count: i64,
        realm: i64,
    },
    Named {
        count: i64,
        fragment: String,
        life_cost: i64,
        min_realm: i64,
    },
    Opportunity(i64, i64),
    HealingSect(i64),
    Activation(i64),
}

/// Character draws are described by the same archive in both seasons.
/// The caller still chooses the eligible pool for the active season.
fn character_draw(table: &TalentTable, id: i64) -> Option<DrawEffectOnSelect> {
    let t = table.get(id)?;
    let count = desc_number(&t.desc, "抽", t)?;
    if t.desc.contains("张可加生命的门派牌") {
        return Some(DrawEffectOnSelect::HealingSect(count));
    }
    if t.desc.contains("张含[激活]相关效果的牌") {
        return Some(DrawEffectOnSelect::Activation(count));
    }
    let fragment = ["云剑", "星弈", "火灵", "灵剑"].into_iter().find(|name| {
        t.desc.contains(&format!("张{name}牌")) || t.desc.contains(&format!("张“{name}”牌"))
    })?;
    Some(DrawEffectOnSelect::Named {
        count, fragment: fragment.to_owned(), life_cost: 0,
        min_realm: if t.desc.contains("金丹期以上") { 3 } else { 1 },
    })
}

/// Systematic decode for card draws triggered immediately upon talent selection.
pub fn select_draw_effect(table: &TalentTable, talent_id: i64) -> Option<DrawEffectOnSelect> {
    let info = table.get(talent_id)?;
    let base_id = info.talent_id;
    match base_id {
        2 | 11 => {
            let count = info.other_params.first().copied().unwrap_or(1);
            Some(DrawEffectOnSelect::Any(count))
        }
        4 => {
            let count = info.other_params.first().copied().unwrap_or(1);
            Some(DrawEffectOnSelect::Sect(count))
        }
        5 => {
            let count = info.other_params.first().copied().unwrap_or(1);
            Some(DrawEffectOnSelect::Career(count))
        }
        9 => {
            let count = info.other_params.get(1).copied().unwrap_or(1);
            Some(DrawEffectOnSelect::Any(count))
        }
        10 => {
            let count = info.other_params.first().copied().unwrap_or(1);
            let realm = if info.desc.contains("化神") {
                5
            } else if info.desc.contains("元婴") {
                4
            } else if info.desc.contains("金丹") {
                3
            } else {
                2
            };
            Some(DrawEffectOnSelect::ExactRealm { count, realm })
        }
        28 => {
            let count = info.other_params.first().copied().unwrap_or(1);
            Some(DrawEffectOnSelect::Any(count))
        }
        53 => {
            let count = info.other_params.first().copied().unwrap_or(1);
            let realm = if info.desc.contains("化神") {
                5
            } else if info.desc.contains("元婴") {
                4
            } else if info.desc.contains("金丹") {
                3
            } else {
                2
            };
            Some(DrawEffectOnSelect::Opportunity(count, realm))
        }
        56 => {
            let count = info.other_params.get(1).copied().unwrap_or(1);
            Some(DrawEffectOnSelect::Any(count))
        }
        78 => {
            let count = info.other_params.get(1).copied().unwrap_or(1);
            Some(DrawEffectOnSelect::Sect(count))
        }
        54 | 55 | 58 | 70 | 73 | 74 | 75 | 76 | 77 | 116 | 117 | 143 => {
            let count = info.other_params.first().copied().unwrap_or(1);
            let life_cost = if base_id == 117 {
                info.other_params.get(1).copied().unwrap_or(0)
            } else {
                0
            };
            let min_realm = if info.desc.contains("筑基期以上") {
                2
            } else {
                1
            };
            let fragment = match base_id {
                54 => "云剑",
                55 => "灵剑",
                58 => "星弈",
                70 => "狂剑",
                73 => "金灵",
                74 => "木灵",
                75 => "水灵",
                76 => "火灵",
                77 => "土灵",
                116 => "剑阵",
                117 => "雷",
                143 => "崩拳",
                _ => "",
            };
            Some(DrawEffectOnSelect::Named {
                count,
                fragment: fragment.to_string(),
                life_cost,
                min_realm,
            })
        }
        _ => character_draw(table, talent_id),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BreakthroughEffects {
    pub innate_physique_draw_realm: Option<i64>,
    pub max_hp_delta: i64,
    pub life_gain: i64,
}

/// Systematic decode for breakthrough effects triggered on level up
/// across the 24 official characters (e.g. 37 先天灵躯, 97 生机之种).
pub fn breakthrough_effects(
    table: &TalentTable,
    talents: &[i64],
    new_level: i64,
) -> BreakthroughEffects {
    let mut res = BreakthroughEffects::default();
    for &tid in talents {
        let Some(info) = table.get(tid) else { continue };
        match info.talent_id {
            37 => {
                res.innate_physique_draw_realm = Some(new_level);
                res.max_hp_delta -= info.other_params.first().copied().unwrap_or(1);
            }
            97 => {
                res.life_gain += info.other_params.get(1).copied().unwrap_or(5);
            }
            // TalentDesc_125, Tiger Body grants 2/3/4/5 at each new realm.
            125 if (2..=5).contains(&new_level) => res.max_hp_delta += new_level,
            _ => {}
        }
    }
    res
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifeLockReward {
    CloudShadow(i64),
    WildGoose,
    FiveElements,
    UndyingVitality(i64),
    None,
}

/// Talent id behind a lock reward, for consumption tracking.
pub fn life_lock_reward_talent(reward: &LifeLockReward) -> Option<i64> {
    match reward {
        LifeLockReward::CloudShadow(_) => Some(7),
        LifeLockReward::WildGoose => Some(65),
        LifeLockReward::FiveElements => Some(83),
        LifeLockReward::UndyingVitality(_) => Some(154),
        LifeLockReward::None => None,
    }
}

/// Reward for a known triggered lock talent.
pub fn life_lock_reward_for(
    table: &TalentTable,
    talents: &[i64],
    talent_id: i64,
) -> LifeLockReward {
    let param = |default: i64| {
        table
            .find_by_talent_id(talents, talent_id)
            .and_then(|info| info.other_params.first().copied())
            .unwrap_or(default)
    };
    match talent_id {
        7 => LifeLockReward::CloudShadow(param(5)),
        65 => LifeLockReward::WildGoose,
        83 => LifeLockReward::FiveElements,
        154 => LifeLockReward::UndyingVitality(param(4)),
        _ => LifeLockReward::None,
    }
}

/// Differentiated reward when life lock triggers. Priority follows the
/// original `ShowDeathDamage` text-chain order (7/65/83/154), not hold order.
pub fn life_lock_reward(table: &TalentTable, talents: &[i64]) -> LifeLockReward {
    for tid in [7, 65, 83, 154] {
        if table.find_by_talent_id(talents, tid).is_some() {
            return life_lock_reward_for(table, talents, tid);
        }
    }
    LifeLockReward::None
}

/// Life-lock class (7/65/83/154): next lethal life loss keeps 1 life instead.
pub fn has_life_lock(table: &TalentTable, talents: &[i64]) -> bool {
    talents.iter().any(|&tid| {
        table
            .get(tid)
            .map(|t| {
                t.desc.contains("命元耗尽时，保留1点命元")
                    || t.desc.contains("命元耗尽时,保留1点命元")
                    || t.desc.contains("下次命元耗尽时，保留1点命元不被淘汰")
            })
            .unwrap_or(false)
    })
}

/// 磨砺不止 class: every N life lost grants 1 replace chance. Returns N.
pub fn chance_per_life_lost(table: &TalentTable, talents: &[i64]) -> Option<i64> {
    for &tid in talents {
        let Some(info) = table.get(tid) else { continue };
        if let Some(n) = desc_number(&info.desc, "每损失", info) {
            if info.desc.contains("点命元，加1换牌机会") || info.desc.contains("点命元,加1换牌机会")
            {
                return Some(n);
            }
        }
    }
    None
}
