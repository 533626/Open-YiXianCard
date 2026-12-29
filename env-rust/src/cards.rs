//! Card table lookups for whole-match rules, from the same
//! `original-card-configs.json` the Python campaign stack consumes.

use std::collections::HashMap;

use serde::Deserialize;

use crate::global_env::{GlobalError, GlobalResult};

pub const HEART_BLOOD_SWORD_ID: i64 = 19;
pub const TRANSFER: i64 = 7;

/// DeckCardCountItem.GetCountKey / MergeTransferCardKey normalizes both the
/// grade and the face unconditionally across all seasons (build 27685464).
pub fn pool_key(table: &CardTable, card: i64, _season: i64) -> i64 {
    let base = base_id(card);
    if let Some(c) = table.get(base).filter(|c| c.subcategory == TRANSFER) {
        if let Some(other) = c.linkage_id.filter(|&c| c > 0 && table.contains(c)) {
            return base.min(base_id(other));
        }
    }
    base
}
pub const CARD_TYPE_CONSUME: i64 = 1;
pub const CARD_TYPE_REFINE: i64 = 2;
pub const CARD_TYPE_SUSTAIN: i64 = 3;
pub const CARD_TYPE_CHANGE: i64 = 4;
pub const BASIC_ATTACK_IDS: [i64; 6] = [0, 10000, 20000, 286, 10286, 20286];

#[derive(Debug, Clone, PartialEq)]
pub struct CardInfo {
    pub subcategory: i64,
    pub linkage_id: Option<i64>,
    pub sect: Option<i64>,
    pub realm: i64,
    pub rarity: i64,
    pub card_type: i64,
    pub no_upgrade: bool,
    pub hidden: bool,
    pub desc: String,
    pub other_params: Vec<i64>,
    pub name: String,
    /// Combat stats for self-play features. Missing or non-numeric values
    /// follow train.py: attack/def/anima/physique → 0, attackCount → 1.
    pub attack: f64,
    pub defense: f64,
    pub anima: f64,
    pub attack_count: f64,
    pub physique: f64,
    pub hp_cost: i64,
    pub career: Option<i64>,
    /// Exclusive owner character (`owner` in CardConfig).
    pub owner: Option<i64>,
    /// Seasonal rotation gate (`seasonMechanics` in CardConfig); `None` = all seasons.
    pub season_mechanics: Option<Vec<i64>>,
}

impl CardInfo {
    /// Whether this card is active in `season` (matches `CardPool::template`).
    pub fn available_in_season(&self, season: i64) -> bool {
        match &self.season_mechanics {
            None => true,
            Some(seasons) => seasons.contains(&season),
        }
    }
}

#[derive(Deserialize)]
struct CardRow {
    id: i64,
    #[serde(default, rename = "linkageId")]
    linkage_id: Option<i64>,
    name: String,
    #[serde(rename = "subcategory", default)]
    subcategory: Option<EnumValue>,
    #[serde(default)]
    sect: Option<EnumValue>,
    #[serde(default)]
    level: Option<EnumValue>,
    #[serde(default)]
    rarity: i64,
    #[serde(rename = "cardType", default)]
    card_type: Option<EnumValue>,
    #[serde(rename = "noUpgrade", default)]
    no_upgrade: bool,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    desc: String,
    #[serde(rename = "otherParams", default)]
    other_params: Vec<i64>,
    #[serde(default)]
    attack: Option<f64>,
    #[serde(default, rename = "def")]
    defense: Option<f64>,
    #[serde(default)]
    anima: Option<f64>,
    #[serde(default, rename = "attackCount")]
    attack_count: Option<f64>,
    #[serde(default)]
    physique: Option<f64>,
    #[serde(default, rename = "hpCost")]
    hp_cost: i64,
    #[serde(default)]
    career: Option<EnumValue>,
    #[serde(default)]
    owner: Option<i64>,
    #[serde(rename = "seasonMechanics", default)]
    season_mechanics: Option<Vec<i64>>,
}

#[derive(Deserialize)]
struct EnumValue {
    value: i64,
}

#[derive(Debug, Clone, Default)]
pub struct CardTable {
    by_id: HashMap<i64, CardInfo>,
}

impl CardTable {
    pub fn load(path: &std::path::Path) -> GlobalResult<Self> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| GlobalError::InvalidConfig(format!("read {}: {e}", path.display())))?;
        Self::parse(&raw)
    }

    pub(crate) fn parse(raw: &str) -> GlobalResult<Self> {
        let rows: Vec<CardRow> = serde_json::from_str(raw)
            .map_err(|e| GlobalError::InvalidConfig(format!("parse card configs: {e}")))?;
        let by_id = rows
            .into_iter()
            .map(|r| {
                (
                    r.id,
                    CardInfo {
                        subcategory: r.subcategory.as_ref().map(|v| v.value).unwrap_or(0),
                        linkage_id: r.linkage_id,
                        sect: r.sect.as_ref().map(|v| v.value),
                        realm: r.level.as_ref().map(|l| l.value).unwrap_or(0),
                        rarity: r.rarity,
                        card_type: r.card_type.map(|c| c.value).unwrap_or(0),
                        no_upgrade: r.no_upgrade,
                        hidden: r.hidden,
                        desc: r.desc,
                        other_params: r.other_params,
                        name: r.name,
                        attack: r.attack.unwrap_or(0.0),
                        defense: r.defense.unwrap_or(0.0),
                        anima: r.anima.unwrap_or(0.0),
                        attack_count: r.attack_count.unwrap_or(1.0),
                        physique: r.physique.unwrap_or(0.0),
                        hp_cost: r.hp_cost,
                        career: r.career.as_ref().map(|c| c.value),
                        owner: r.owner,
                        season_mechanics: r.season_mechanics,
                    },
                )
            })
            .collect();
        Ok(Self { by_id })
    }

    pub fn get(&self, card_id: i64) -> Option<&CardInfo> {
        self.by_id.get(&card_id)
    }

    pub fn contains(&self, card_id: i64) -> bool {
        self.by_id.contains_key(&card_id)
    }

    pub fn card_type(&self, card_id: i64) -> i64 {
        self.get(card_id).map(|c| c.card_type).unwrap_or(0)
    }

    pub fn is_limited(&self, card_id: i64) -> bool {
        matches!(
            self.card_type(card_id),
            CARD_TYPE_CONSUME | CARD_TYPE_SUSTAIN
        )
    }

    pub fn realm(&self, card_id: i64) -> i64 {
        self.get(card_id).map(|c| c.realm).unwrap_or(0)
    }
}

pub fn refine_base_exp_gain(card_id: i64) -> i64 {
    i64::from(!(115..122).contains(&base_id(card_id)))
}

/// The seven unupgradable event numbers form a ring, not a random draw.
pub fn number_after_refine(card_id: i64) -> Option<i64> {
    match card_id {
        115 => Some(121),
        116..=121 => Some(card_id - 1),
        _ => None,
    }
}

pub fn number_after_exchange(card_id: i64) -> Option<i64> {
    match card_id {
        115..=120 => Some(card_id + 1),
        121 => Some(115),
        _ => None,
    }
}

pub fn refine_product_bonus_exp(card_id: i64) -> i64 {
    match card_id {
        2_000_012 => 1,
        2_010_012 => 2,
        2_020_012 => 4,
        _ => 0,
    }
}

pub fn refine_exp_gain(card_id: i64) -> i64 {
    refine_base_exp_gain(card_id) + refine_product_bonus_exp(card_id)
}

pub fn is_refinable_normal(table: &CardTable, card_id: i64) -> bool {
    table.contains(card_id)
        && table.card_type(card_id) != CARD_TYPE_REFINE
        && card_id != HEART_BLOOD_SWORD_ID
}

pub fn is_replaceable(card_id: i64) -> bool {
    card_id != HEART_BLOOD_SWORD_ID
}

/// CardPanel.MoveToGrid (27321790): an empty slot rejects these materials.
/// An occupied slot must take the upgrade path, never a displacement.
pub fn upgrade_material(card_id: i64) -> bool {
    card_id == 1 || matches!(base_id(card_id), 59 | 299)
}

/// CardItem.GetMiJuePillCardId keeps the material rarity, including three stars.
pub(crate) fn pill_fusion(table: &CardTable, held: &[i64], a: i64, b: i64) -> Option<i64> {
    if a == 0 || b == 0 || base_id(a) == base_id(b) {
        return None;
    }
    let (left, right) = (table.get(a)?, table.get(b)?);
    if left.realm != right.realm || left.rarity != right.rarity
        || [left, right].iter().any(|c| c.hidden || c.subcategory == SUBCAT_GROWTH)
    {
        return None;
    }
    let base = match left.realm {
        2 if held.contains(&36001) => 2_000_006,
        5 if held.contains(&36002) => 2_000_015,
        5 if held.contains(&36003) => 2_000_014,
        _ => return None,
    };
    let output = base + left.rarity * 10_000;
    table.contains(output).then_some(output)
}

pub fn hand_fuse_valid(table: &CardTable, card_id: i64) -> bool {
    table.contains(card_id)
        && !BASIC_ATTACK_IDS.contains(&card_id)
        && card_id != HEART_BLOOD_SWORD_ID
        && !table.get(card_id).map(|c| c.no_upgrade).unwrap_or(true)
        && table.contains(card_id + 10_000)
}

/// 27321790 CardItem.TryDropOnHandCard and CardPanel.MoveToGrid.
/// The addressed target supplies the product ID. Only the source is consumed.
pub fn material_pair(table: &CardTable, source: i64, target: i64) -> bool {
    if source == target || !upgrade_material(source) || !hand_fuse_valid(table, target) {
        return false;
    }
    let (Some(src), Some(dst)) = (table.get(source), table.get(target)) else {
        return false;
    };
    match base_id(source) {
        1 => dst.rarity == 0,
        59 => dst.rarity == src.rarity && dst.name.contains("鲛珠"),
        299 => dst.rarity == src.rarity && matches!(dst.subcategory, 8 | 9),
        _ => false,
    }
}

/// Steam 27685464 CardCombineConfig: all 15 Kunlun outputs are fixed-tier.
/// The panel filters displayed recipes by sect/career. The actual combination
/// checks the relic and the two owned base IDs in either order.
pub fn kunlun_fusion(table: &CardTable, relic_type: Option<i64>, a: i64, b: i64) -> Option<i64> {
    if relic_type != Some(4) || !table.contains(a) || !table.contains(b) {
        return None;
    }
    let (a, b) = (base_id(a), base_id(b));
    let output = match (a.min(b), a.max(b)) {
        (1_000_037, 1_000_064) => 167,
        (4_000_035, 4_000_066) => 168,
        (7_000_056, 7_000_066) => 169,
        (10_000_042, 10_000_052) => 170,
        (182, 1_000_045) => 171,
        (182, 4_000_026) => 172,
        (182, 7_000_058) => 173,
        (182, 10_000_068) => 174,
        (182, 2_000_013) => 175,
        (182, 3_000_014) => 176,
        (182, 5_000_014) => 177,
        (182, 6_000_013) => 178,
        (182, 8_000_012) => 179,
        (182, 9_000_015) => 180,
        (182, 11_000_018) => 181,
        _ => return None,
    };
    table.get(output).filter(|c| c.no_upgrade).map(|_| output)
}

pub fn fuse_game_valid(table: &CardTable, card_id: i64) -> bool {
    hand_fuse_valid(table, card_id) && table.card_type(card_id) != CARD_TYPE_REFINE
}

pub fn replace_chance_gain(table: &CardTable, card_id: i64) -> i64 {
    let Some(info) = table.get(card_id) else { return 0 };
    info.desc
        .find("[置换]")
        .and_then(|rpos| desc_param_in(&info.desc[rpos..], &info.other_params, "换牌机会+{otherParams["))
        .unwrap_or(0)
}

pub fn refine_chance_gain(table: &CardTable, card_id: i64) -> i64 {
    let Some(info) = table.get(card_id) else { return 0 };
    let Some(rpos) = info.desc.find("[炼化]") else { return 0 };
    let tail = &info.desc[rpos..];
    let seg = tail.find("[置换]").map_or(tail, |end| &tail[..end]);
    desc_param_in(seg, &info.other_params, "换牌机会+{otherParams[").unwrap_or(0)
}

pub fn cleans_pool(table: &CardTable, card_id: i64) -> bool {
    match table.get(card_id) {
        Some(info) => !info.hidden && info.card_type != CARD_TYPE_CHANGE,
        None => false,
    }
}

/// DeckCardCountItem.GetReplaceDeleteCount: rotation pools remove one extra
/// copy when the source has InvalidCareer (ordinary practice/ranked modes).
pub fn replace_pool_debit(table: &CardTable, card_id: i64, season: i64) -> i64 {
    // An explicit addition can put a hidden or Change card in an active pile.
    // The pool clips this request to actual unlocked stock.
    let family = base_id(card_id);
    // DeckCardCountItem.IsReplaceDeleteInPool explicitly includes 五行璞玉
    // even though it is a Change card. The six voucher families never thin.
    if number_after_exchange(card_id).is_some()
        || season < 9 && family != 7_000_109 && !cleans_pool(table, card_id)
        || matches!(family, 6_000_002 | 6_000_009 | 6_000_010 | 6_000_015 | 421 | 99_000_000..=99_000_005)
    {
        return 0;
    }
    let base = table.get(family).or_else(|| table.get(card_id));
    // A fusion card may have both tags. Only InvalidCareer pays the extra copy.
    if season >= 9 && base.is_some_and(|card| card.career.unwrap_or(0) == 0) {
        3
    } else {
        2
    }
}

pub fn base_id(card_id: i64) -> i64 {
    card_id - (card_id / 10_000 % 100) * 10_000
}

pub fn card_star(card_id: i64) -> i64 {
    card_id / 10_000 % 100 + 1
}

/// LingZhi refine buff and its lower bound. The product step rolls ranged herbs.
pub fn herb_buff(table: &CardTable, card_id: i64) -> Option<(String, i64)> {
    let key = match base_id(card_id) {
        300 => "499",
        9_000_001 => "10008",
        9_000_002 => "10009",
        9_000_004 => "10010",
        9_000_008 => "10011",
        9_000_010 => "10012",
        9_000_012 => "10013",
        9_000_016 => "10014",
        9_000_021 => "10017",
        9_000_022 => "10018",
        9_000_023 => "10019",
        9_000_024 => "10020",
        _ => return None,
    };
    let value = table
        .get(card_id)
        .and_then(|c| c.other_params.first().copied())
        .unwrap_or(0);
    Some((key.to_string(), value))
}

fn desc_param_in(seg: &str, params: &[i64], marker: &str) -> Option<i64> {
    let rest = &seg[seg.find(marker)? + marker.len()..];
    let index: usize = rest[..rest.find(']')?].parse().ok()?;
    params.get(index).copied()
}

fn desc_param(table: &CardTable, card_id: i64, marker: &str) -> Option<i64> {
    let info = table.get(card_id)?;
    desc_param_in(&info.desc, &info.other_params, marker)
}

pub fn permanent_max_hp_gain(table: &CardTable, card_id: i64) -> i64 {
    desc_param(table, card_id, "[炼化]：生命上限永久+{otherParams[")
        .or_else(|| desc_param(table, card_id, "[炼化]：生命上限永久加{otherParams["))
        .unwrap_or(0)
}

/// All additive max-HP grants on refine (permanent pills/fruits plus
/// Card 33 小鱼干 `Card_33.cs:AddMaxHp` and Card 155 玄冥之水).
pub fn refine_max_hp_gain(table: &CardTable, card_id: i64) -> i64 {
    let perm = permanent_max_hp_gain(table, card_id);
    if perm > 0 {
        return perm;
    }
    ["[炼化]：生命上限+{otherParams[", "[炼化]或[融汇]：生命上限+{otherParams["]
        .into_iter()
        .find_map(|m| desc_param(table, card_id, m))
        .unwrap_or(0)
}

/// Card 34/10034/20034 猫薄荷: `(count, target_star)` prioritizing names containing `"猫"`.
pub fn catnip_upgrade_params(table: &CardTable, card_id: i64) -> Option<(i64, i64)> {
    if base_id(card_id) != 34 {
        return None;
    }
    let info = table.get(card_id)?;
    Some((
        info.other_params.first().copied().unwrap_or(1),
        info.other_params.get(1).copied().unwrap_or(1),
    ))
}

/// Card 421/10421 融汇宝珠: refine upgrades 1 `RongHui` (`subcategory == 10`) card at `target_star`.
pub fn ronghui_orb_upgrade_star(table: &CardTable, card_id: i64) -> Option<i64> {
    if base_id(card_id) != 421 {
        return None;
    }
    table.get(card_id)?.other_params.first().copied()
}

/// 天降甘霖 259 refine params (threshold, bonus, base): all roles below
/// other[0] life gain other[1], refiner gains extra other[2] (R5b-W2 ×5:
/// +20 at 98, +25 ×4 below 90). Per-id rule (unique conditional shape).
pub fn storm_splash(table: &CardTable, card_id: i64) -> Option<(i64, i64, i64)> {
    if card_id != 259 {
        return None;
    }
    let info = table.get(card_id)?;
    let p = &info.other_params;
    if p.len() < 3 {
        return None;
    }
    Some((p[0], p[1], p[2]))
}

/// Additive refine-time life grants: `[炼化]…[命元]+{otherParams[K]}`
/// (小鱼干 33/10033/20033 → +2/+4/+8; 还魂丹 2000009/2010009/2020009 →
/// +2/+4/+8). Cost/set/random/conditional shapes (魔韵道果/七星灯/天降甘霖/
/// 害群之马) never match: no literal marker inside 炼化 text.
pub fn refine_life_grant(table: &CardTable, card_id: i64) -> i64 {
    let Some(info) = table.get(card_id) else {
        return 0;
    };
    let Some(rpos) = info.desc.find("[炼化]") else {
        return 0;
    };
    let seg = &info.desc[rpos..];
    let marker = "[命元]+{otherParams[";
    let Some(start) = seg.find(marker) else {
        return 0;
    };
    let rest = &seg[start + marker.len()..];
    let Some(end) = rest.find(']') else {
        return 0;
    };
    let Ok(index): Result<usize, _> = rest[..end].parse() else {
        return 0;
    };
    info.other_params.get(index).copied().unwrap_or(0)
}

pub fn random_upgrade_count(table: &CardTable, card_id: i64) -> i64 {
    if let Some(n) = desc_param(table, card_id, "[炼化]：随机升级{otherParams[") {
        return n;
    }
    let Some(info) = table.get(card_id) else {
        return 0;
    };
    let marker = "[炼化]：随机升级";
    let Some(start) = info.desc.find(marker) else {
        return 0;
    };
    let rest = &info.desc[start + marker.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().unwrap_or(0)
}

/// (growth upgrades per hand card, mutation percent) from the card text.
pub fn growth_water(table: &CardTable, card_id: i64) -> (i64, i64) {
    let times =
        desc_param(table, card_id, "[炼化]：手牌中全部成长牌升级{otherParams[").unwrap_or(0);
    let mutate = desc_param(table, card_id, "灵植牌有{otherParams[").unwrap_or(0);
    (times, mutate)
}

pub fn daoyun_premonitions(table: &CardTable, card_id: i64) -> i64 {
    if let Some(n) = desc_param(table, card_id, "[炼化]：触发{otherParams[") {
        return n;
    }
    let Some(info) = table.get(card_id) else {
        return 0;
    };
    if info.desc.contains("[炼化]：触发道韵预感") {
        return 1;
    }
    let marker = "[炼化]：触发";
    let Some(start) = info.desc.find(marker) else {
        return 0;
    };
    let rest = &info.desc[start + marker.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().unwrap_or(0)
}

/// Card 46 道韵气息: grants the picked DaoYun card immediately regardless of realm.
pub fn daoyun_is_immediate(table: &CardTable, card_id: i64) -> bool {
    table
        .get(card_id)
        .is_some_and(|c| c.desc.contains("并立刻获得所选的牌"))
}

pub const SPACE_FIELD_BASE: i64 = 9_000_015;

/// Space field (空间灵田): [被动]战斗结束时减 otherParams[0] 修为并获得 otherParams[0] 张成长牌。
/// Returns N (1星 1, 2星 1, 3星 2).
pub fn space_field_gain(table: &CardTable, card_id: i64) -> i64 {
    if card_id == 0 || base_id(card_id) != SPACE_FIELD_BASE {
        return 0;
    }
    table
        .get(card_id)
        .and_then(|c| c.other_params.first().copied())
        .unwrap_or(0)
}

pub const DEMON_FRUIT_BASE: i64 = 9_000_025;

/// 魔韵道果 [炼化]：[命元]减 otherParams[0](最低减至1)，修为减 otherParams[1]，抽 otherParams[2] 张化神期牌
/// Returns (life_cost, exp_cost, draws).
pub fn demon_fruit_params(table: &CardTable, card_id: i64) -> (i64, i64, i64) {
    if card_id == 0 || base_id(card_id) != DEMON_FRUIT_BASE {
        return (0, 0, 0);
    }
    let Some(info) = table.get(card_id) else {
        return (0, 0, 0);
    };
    let life_cost = info.other_params.first().copied().unwrap_or(15);
    let exp_cost = info.other_params.get(1).copied().unwrap_or(0);
    let draws = info.other_params.get(2).copied().unwrap_or(1);
    (life_cost, exp_cost, draws)
}

pub fn is_random_upgrade_target(table: &CardTable, card_id: i64) -> bool {
    card_id != 0
        && card_star(card_id) == 1
        && table.contains(card_id + 10_000)
        && !table.get(card_id).map(|c| c.no_upgrade).unwrap_or(true)
}

pub fn is_lingzhi_growing(table: &CardTable, card_id: i64) -> bool {
    if card_id == 0 {
        return false;
    }
    if base_id(card_id) == 9_000_006 {
        return true;
    }
    table
        .get(card_id)
        .map(|c| c.desc.contains("[成长]"))
        .unwrap_or(false)
        && card_star(card_id) < 3
}

/// LingZhi mutation links from original CardConfig records:
/// career=6, subcategory=5 (Growth), not hidden, id%1000 != 6 -> linkageId.
pub fn load_mutation_links(
    path: &std::path::Path,
) -> GlobalResult<std::collections::HashMap<i64, i64>> {
    #[derive(Deserialize)]
    struct File {
        records: Vec<Rec>,
    }
    #[derive(Deserialize)]
    struct Rec {
        id: i64,
        #[serde(default)]
        career: Option<EnumValue>,
        #[serde(default)]
        subcategory: Option<EnumValue>,
        #[serde(default)]
        hidden: bool,
        #[serde(rename = "linkageId", default)]
        linkage_id: Option<i64>,
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| GlobalError::InvalidConfig(format!("read {}: {e}", path.display())))?;
    let file: File = serde_json::from_str(&raw)
        .map_err(|e| GlobalError::InvalidConfig(format!("parse CardConfig: {e}")))?;
    let mut out = std::collections::HashMap::new();
    for r in file.records {
        let career = r.career.map(|v| v.value).unwrap_or(0);
        let sub = r.subcategory.map(|v| v.value).unwrap_or(0);
        if career == 6 && sub == 5 && !r.hidden && r.id % 1000 != 6 {
            if let Some(link) = r.linkage_id {
                out.insert(r.id, link);
            }
        }
    }
    Ok(out)
}

impl CardTable {
    /// 百草神炼鼎 grants visible, max-grade refining cards, independent
    /// of the owner's career, realm and remaining draw piles.
    pub(crate) fn cauldron_refinables(&self, season: i64) -> Vec<i64> {
        let mut ids: Vec<_> = self.by_id.iter()
            .filter(|(_, c)| !c.hidden && c.rarity == 2 && c.card_type == CARD_TYPE_REFINE
                && matches!(c.career, Some(1 | 6)) && c.available_in_season(season))
            .map(|(&id, _)| id)
            .collect();
        ids.sort_unstable();
        ids
    }

    /// Hidden growth-family cards usable as seed mutants at this realm.
    pub fn growth_mutants(&self, realm_max: i64) -> Vec<i64> {
        let mut out: Vec<i64> = self
            .by_id
            .iter()
            .filter(|(id, c)| {
                (9_000_000..9_010_000).contains(*id)
                    && c.hidden
                    && c.subcategory == 5
                    && c.realm <= realm_max
            })
            .map(|(id, _)| *id)
            .collect();
        out.sort_unstable();
        out
    }

    /// CanBianYi / GetBianYiCardId: forward link at the current tier.
    /// Hidden herbs carry reverse links. Only the seed samples growth_mutants.
    pub(crate) fn growth_mutation(&self, id: i64, links: &HashMap<i64, i64>) -> Option<i64> {
        let card = self.get(id)?;
        if card.career != Some(6) || card.subcategory != 5 || card.hidden || id % 1000 == 6 {
            return None;
        }
        links.get(&id).copied().or(card.linkage_id)
            .filter(|&out| out > 0 && self.contains(out) && card_star(out) == card_star(id))
    }
}

impl CardTable {
    pub fn names_by_id(&self) -> std::collections::HashMap<i64, String> {
        self.by_id
            .iter()
            .map(|(id, c)| (*id, c.name.clone()))
            .collect()
    }
}

/// Card traits (element etc.) from `shared/data/base-card-traits.json`:
/// card id -> trait strings like "element:metal".
pub fn load_card_traits(
    path: &std::path::Path,
) -> GlobalResult<std::collections::HashMap<i64, Vec<String>>> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| GlobalError::InvalidConfig(format!("read {}: {e}", path.display())))?;
    let map: std::collections::HashMap<String, Vec<String>> = serde_json::from_str(&raw)
        .map_err(|e| GlobalError::InvalidConfig(format!("parse card traits: {e}")))?;
    Ok(map
        .into_iter()
        .filter_map(|(k, v)| k.parse::<i64>().ok().map(|id| (id, v)))
        .collect())
}

/// Subcategory values from CardConfig (JiYuan/Pet/Artifact/MiShu).
pub const SUBCAT_JIYUAN: i64 = 1;
pub const SUBCAT_ARTIFACT: i64 = 2;
pub const SUBCAT_PET: i64 = 3;
pub const SUBCAT_MISHU: i64 = 4;
pub const SUBCAT_GROWTH: i64 = 5;

impl CardTable {
    pub(crate) fn star1_ids_where(&self, pred: impl Fn(&CardInfo) -> bool) -> Vec<i64> {
        let mut ids: Vec<i64> = self
            .by_id
            .iter()
            .filter(|(id, c)| card_star(**id) == 1 && pred(c))
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable();
        ids
    }

    /// 机缘牌 voucher family gifted by 机缘造化 (99000000 has no
    /// subcategory in CardConfig but is the family head).
    pub fn chance_voucher_ids(&self) -> Vec<i64> {
        let mut ids = self.star1_ids_where(|c| c.subcategory == SUBCAT_JIYUAN);
        if self.contains(99_000_000) && !ids.contains(&99_000_000) {
            ids.push(99_000_000);
            ids.sort_unstable();
        }
        ids
    }

    pub fn artifact_ids(&self) -> Vec<i64> {
        self.star1_ids_where(|c| c.subcategory == SUBCAT_ARTIFACT)
    }

    pub fn pet_ids(&self) -> Vec<i64> {
        self.star1_ids_where(|c| c.subcategory == SUBCAT_PET)
    }

    /// 门派秘术牌 for one sect (秘术传承 gift).
    pub fn sect_mishu_ids(&self, sect: i64) -> Vec<i64> {
        self.star1_ids_where(|c| c.subcategory == SUBCAT_MISHU && c.sect == Some(sect))
    }

    /// Configured JiYuan vouchers in the printed realm, excluding 机缘造化 itself.
    pub fn exact_chance_voucher_ids(&self, realm: i64) -> Vec<i64> {
        let mut ids: Vec<i64> = self
            .by_id
            .iter()
            .filter(|(id, c)| {
                c.subcategory == SUBCAT_JIYUAN && c.realm == realm && (**id % 10_000) != 0
            })
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable();
        ids
    }

    pub fn chance_voucher_ids_for_realm(&self, realm: i64) -> Vec<i64> {
        let ids = self.exact_chance_voucher_ids(realm);
        if ids.is_empty() {
            self.chance_voucher_ids()
        } else {
            ids
        }
    }

    /// Non-hidden 1★ career cards at an exact realm (灵光一现 gift).
    pub fn career_realm_ids(&self, career: i64, realm: i64) -> Vec<i64> {
        self.star1_ids_where(|c| {
            !c.hidden
                && c.career == Some(career)
                && c.realm == realm
                && c.card_type != CARD_TYPE_CHANGE
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> CardTable {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../shared/data/original-card-configs.json");
        CardTable::load(&path).unwrap()
    }

    #[test]
    fn rotation_exchange_debit_respects_card_type_and_exceptions() {
        let t = table();
        for (id, n) in [(1_000_001, 3), (6_000_001, 2), (34, 3), (7_000_109, 3),
                        (6_000_002, 0), (6_000_009, 0), (6_000_010, 0), (6_000_015, 0), (421, 0)] {
            assert_eq!(replace_pool_debit(&t, id, 10), n, "card {id}");
        }
    }

    #[test]
    fn fusion_cards_with_a_sect_and_a_career_pay_the_career_rate() {
        let t = table();
        for family in 183..=210 {
            let info = t.get(family).unwrap();
            assert!(info.sect.unwrap_or(0) > 0 && info.career.unwrap_or(0) > 0);
            for star in 0..3 {
                let id = family + star * 10_000;
                assert_eq!(replace_pool_debit(&t, id, 10), 2, "card {id}");
            }
        }
    }

    #[test]
    fn exchange_debit_skips_all_voucher_realms_but_keeps_wuxing_jade() {
        let t = table();
        for (season, n) in [(0, 2), (8, 2), (9, 3), (10, 3)] {
            assert_eq!(replace_pool_debit(&t, 7_000_109, season), n);
            for tier in 0..6 {
                for family in 99_000_000..=99_000_005 {
                    let id = family + tier * 10_000;
                    assert!(t.contains(id));
                    assert_eq!(replace_pool_debit(&t, id, season), 0, "season {season}, {id}");
                }
            }
        }
        assert_eq!(replace_pool_debit(&t, 99_000_006, 10), 3);
    }

    #[test]
    fn refine_life_grant_template_points() {
        let t = table();
        for (id, amt) in [
            (33, 2),
            (10033, 4),
            (20033, 8),
            (2000009, 2),
            (2010009, 4),
            (2020009, 8),
        ] {
            assert_eq!(refine_life_grant(&t, id), amt, "card {id}");
        }
        for id in [4, 259, 366, 9000025, 9010025, 9020025, 4000023, 99999999] {
            assert_eq!(refine_life_grant(&t, id), 0, "card {id}");
        }
    }

    #[test]
    fn permanent_max_hp_template_points() {
        let t = table();
        for (id, amt) in [
            (9000014, 1),
            (2000006, 1),
            (2010006, 2),
            (2020006, 4),
            (2000014, 2),
            (2010014, 4),
            (2020014, 8),
        ] {
            assert_eq!(permanent_max_hp_gain(&t, id), amt, "card {id}");
        }
        for id in [33, 10033, 20033, 155, 4, 259, 99999999] {
            assert_eq!(permanent_max_hp_gain(&t, id), 0, "card {id}");
        }
    }

    #[test]
    fn random_upgrade_count_template_points() {
        let t = table();
        for (id, amt) in [(2000015, 1), (2010015, 2), (2020015, 4)] {
            assert_eq!(random_upgrade_count(&t, id), amt, "card {id}");
        }
        assert_eq!(random_upgrade_count(&t, 9010014), 1);
        for id in [2, 3, 33, 259, 99999999] {
            assert_eq!(random_upgrade_count(&t, id), 0, "card {id}");
        }
    }

    #[test]
    fn daoyun_premonitions_template_and_digit() {
        let t = table();
        assert_eq!(daoyun_premonitions(&t, 9020014), 1);
        for id in [2, 33, 259, 2000015, 99999999] {
            assert_eq!(daoyun_premonitions(&t, id), 0, "card {id}");
        }
    }

    #[test]
    fn storm_splash_params() {
        let t = table();
        assert_eq!(storm_splash(&t, 259), Some((90, 5, 20)));
        assert_eq!(storm_splash(&t, 33), None);
        assert_eq!(storm_splash(&t, 4000023), None);
    }
}
