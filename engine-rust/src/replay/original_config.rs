use super::support::normalize_base_id;
use crate::id_hash::{IdMap, IdSet};
use crate::model::{CardDefinition, OriginalEnumValue};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
struct OriginalCardConfigRaw {
    id: i64,
    name: String,
    #[serde(default)]
    desc: Option<String>,
    #[serde(rename = "cardType", default)]
    card_type: Option<OriginalEnumValue>,
    #[serde(default)]
    hidden: Option<bool>,
    #[serde(default)]
    subcategory: Option<OriginalEnumValue>,
    #[serde(rename = "seasonMechanics", default)]
    season_mechanics: Vec<i64>,
    #[serde(default)]
    sect: Option<OriginalEnumValue>,
    #[serde(default)]
    rarity: Option<i64>,
    #[serde(default)]
    career: Option<OriginalEnumValue>,
    #[serde(rename = "noUpgrade", default)]
    no_upgrade: Option<bool>,
    #[serde(default)]
    attack: Option<i64>,
    #[serde(rename = "randomAttack", default)]
    random_attack: Option<i64>,
    #[serde(rename = "randomDef", default)]
    random_defense: Option<i64>,
    #[serde(rename = "attackCount", default)]
    attack_count: Option<i64>,
    #[serde(default)]
    level: Option<OriginalEnumValue>,
    #[serde(alias = "def", default)]
    defense: Option<i64>,
    #[serde(default)]
    damage: Option<i64>,
    #[serde(default)]
    anima: Option<i64>,
    #[serde(rename = "hpCost", default)]
    hp_cost: Option<i64>,
    #[serde(rename = "actionAgain", default)]
    action_again: Option<bool>,
    #[serde(rename = "chargeQi", default)]
    charge_qi: Option<i64>,
    #[serde(default)]
    physique: Option<i64>,
    #[serde(rename = "jianYi", default)]
    sword_intent: Option<i64>,
    #[serde(rename = "guaXiang", default)]
    hexagram: Option<i64>,
    #[serde(rename = "otherParams", default)]
    other_params: Vec<i64>,
}

#[derive(Debug, Clone)]
struct OriginalCardMeta {
    seasonal: bool,
    hidden: bool,
    subcategory_name: Option<String>,
    sect_name: Option<String>,
    rarity: i64,
    realm_level: Option<i64>,
    no_upgrade: bool,
    charge_qi: i64,
    spirit_or_hexagram_desc: bool,
    action_again_desc: bool,
    wounded_desc: bool,
}

#[derive(Debug)]
pub(super) struct CatalogCard {
    pub(super) definition: CardDefinition,
    mechanisms: OnceLock<super::ActiveMechanisms>,
}

impl CatalogCard {
    pub(super) fn mechanisms(&self) -> super::ActiveMechanisms {
        *self.mechanisms.get_or_init(|| {
            super::active_mechanisms::card_active_mechanisms(&self.definition)
        })
    }
}

#[derive(Debug)]
struct OriginalCardCatalog {
    cards: IdMap<CatalogCard>,
    meta: IdMap<OriginalCardMeta>,
    anima_desc_card_ids: IdSet,
    anima_desc_base_ids: IdSet,
    action_again_desc_card_ids: IdSet,
    wounded_desc_card_ids: IdSet,
    rear_move_desc_card_ids: IdSet,
    hexagram_desc_card_ids: IdSet,
    life_desc_card_ids: IdSet,
    rear_move_marker_desc_card_ids: IdSet,
    negative_state_desc_card_ids: IdSet,
}

static ORIGINAL_CARD_CATALOG: OnceLock<OriginalCardCatalog> = OnceLock::new();

fn catalog() -> &'static OriginalCardCatalog {
    ORIGINAL_CARD_CATALOG.get_or_init(load_original_card_catalog)
}

pub(super) fn catalog_card(card_id: i64) -> Option<&'static CatalogCard> {
    catalog().cards.get(&card_id)
}

pub(super) fn original_card_definition(card_id: i64) -> Option<CardDefinition> {
    catalog_card(card_id).map(|card| card.definition.clone())
}

pub(super) fn original_config_rarity(card_id: i64) -> i64 {
    catalog().meta.get(&card_id).map_or(0, |meta| meta.rarity)
}

pub(super) fn regular_anima_card(id: i64, max_rarity: i64) -> Option<i64> {
    let meta = original_card_meta(id)?;
    let card = &catalog_card(id)?.definition;
    if meta.subcategory_name.is_some() || card.anima.unwrap_or(0) <= 0 {
        return None;
    }
    Some(id - (meta.rarity - max_rarity).max(0) * 10_000)
}

// Match printed element names, not an element temporarily granted by a battle hook.
pub(super) fn matching_element_cards(
    neighbor: &CardDefinition,
    suffix: Option<&str>,
    rarity: i64,
) -> Vec<i64> {
    let Some(element) = ["金灵", "木灵", "水灵", "火灵", "土灵"]
        .into_iter()
        .find(|&name| neighbor.name.contains(name))
    else {
        return Vec::new();
    };
    let target = suffix.map(|end| format!("{element}{end}"));
    let mut ids = Vec::new();
    for (&id, meta) in &catalog().meta {
        if meta.hidden || meta.seasonal || meta.subcategory_name.is_some() || meta.rarity != rarity {
            continue;
        }
        let name = &catalog().cards[&id].definition.name;
        if match &target {
            Some(exact) => name.as_str() == exact,
            None => meta.realm_level == Some(5) && name.contains(element),
        } {
            ids.push(id);
        }
    }
    ids.sort_unstable();
    ids
}

#[cfg(test)]
pub(super) fn original_base_card_definitions() -> Vec<CardDefinition> {
    let mut by_base_id = std::collections::BTreeMap::new();
    for entry in catalog().cards.values() {
        let card = &entry.definition;
        let base_id = card.base_id.unwrap_or_else(|| normalize_base_id(card.id));
        by_base_id
            .entry(base_id)
            .and_modify(|current: &mut CardDefinition| {
                if card.id < current.id {
                    *current = card.clone();
                }
            })
            .or_insert_with(|| card.clone());
    }
    by_base_id.into_values().collect()
}

pub(super) fn original_card_desc_contains_anima(card: &CardDefinition) -> bool {
    let base_id = card.base_id.unwrap_or_else(|| normalize_base_id(card.id));
    catalog().anima_desc_card_ids.contains(&card.id)
        || catalog().anima_desc_base_ids.contains(&base_id)
}

pub(super) fn original_card_desc_contains_action_again(card: &CardDefinition) -> bool {
    catalog().action_again_desc_card_ids.contains(&card.id)
}

pub(super) fn original_card_desc_contains_wounded(card: &CardDefinition) -> bool {
    let base_id = card.base_id.unwrap_or_else(|| normalize_base_id(card.id));
    catalog().wounded_desc_card_ids.contains(&card.id)
        || catalog().wounded_desc_card_ids.contains(&base_id)
}

pub(super) fn original_card_desc_contains_rear_move(card: &CardDefinition) -> bool {
    let base_id = card.base_id.unwrap_or_else(|| normalize_base_id(card.id));
    catalog().rear_move_desc_card_ids.contains(&card.id)
        || catalog().rear_move_desc_card_ids.contains(&base_id)
}

pub(super) fn original_card_desc_contains_hexagram_word(card_id: i64) -> bool {
    catalog().hexagram_desc_card_ids.contains(&card_id)
}

// XianMoStrategyFunctions.IsAddHpEffectDescCard. The explicit + pattern
// takes precedence over negations anywhere in the description.
fn has_hp_gain_desc(desc: &str) -> bool {
    for (i, m) in desc.match_indices("生命") {
        let tail = &desc[i + m.len()..];
        let tail = tail.strip_prefix("及上限").or_else(|| tail.strip_prefix("上限")).unwrap_or(tail);
        let tail = tail.trim_start();
        let tail = tail.strip_prefix("永久").unwrap_or(tail).trim_start();
        if tail.strip_prefix(']').unwrap_or(tail).trim_start().starts_with('+') {
            return true;
        }
    }
    if ["无法加", "改为加", "生命值的"].iter().any(|word| desc.contains(word)) {
        return false;
    }
    desc.split(['，', '。', '\n']).any(|part| {
        ["加回", "加", "回复", "吸取"].iter().any(|word| {
            part.match_indices(word).any(|(i, m)| {
                part[i + m.len()..].split_once("生命")
                    .is_some_and(|(gap, _)| gap.encode_utf16().count() <= 20)
            })
        })
    })
}

pub fn original_card_has_hp_gain(card_id: i64) -> bool {
    catalog().life_desc_card_ids.contains(&card_id)
}

pub(super) fn original_card_desc_contains_rear_move_word(card_id: i64) -> bool {
    catalog().rear_move_marker_desc_card_ids.contains(&card_id)
}

pub(super) fn original_card_desc_is_negative_state(card_id: i64) -> bool {
    catalog().negative_state_desc_card_ids.contains(&card_id)
}

pub(super) fn original_card_charge_qi(card_id: i64) -> i64 {
    original_card_meta(card_id)
        .map(|meta| meta.charge_qi.max(0))
        .unwrap_or(0)
}

pub(super) fn known_card_definition(
    catalog_cards: &[CardDefinition],
    card_id: i64,
) -> Option<CardDefinition> {
    if let Some(catalog_card) = catalog_cards.iter().find(|card| card.id == card_id) {
        return Some(complete_with_original_card(catalog_card));
    }
    original_card_definition(card_id)
}

pub(super) fn original_card_realm_level(card_id: i64) -> Option<i64> {
    original_card_meta(card_id).and_then(|meta| meta.realm_level)
}

pub(super) fn original_card_no_upgrade(card_id: i64) -> Option<bool> {
    original_card_meta(card_id).map(|meta| meta.no_upgrade)
}

pub(super) fn original_card_is_hidden(card_id: i64) -> Option<bool> {
    original_card_meta(card_id).map(|meta| meta.hidden)
}

pub(super) fn original_card_desc_has_spirit_or_hexagram(card_id: i64) -> bool {
    original_card_meta(card_id).is_some_and(|meta| meta.spirit_or_hexagram_desc)
}

pub(super) fn original_card_current_desc_contains_action_again(card_id: i64) -> bool {
    original_card_meta(card_id).is_some_and(|meta| meta.action_again_desc)
}

pub(super) fn original_card_current_desc_contains_wounded(card_id: i64) -> bool {
    original_card_meta(card_id).is_some_and(|meta| meta.wounded_desc)
}

pub(super) fn complete_with_original_card(card: &CardDefinition) -> CardDefinition {
    let Some(original) = catalog().cards.get(&card.id) else {
        return card.clone();
    };
    merge_card_with_original(card, &original.definition)
}

pub(super) fn upgrade_original_card(card: &CardDefinition, upgrade_times: i64) -> CardDefinition {
    if upgrade_times <= 0 {
        return card.clone();
    }
    // BattleCharacter.OnBattleStarted (talent 198 / 孤虚金书) upgrades one tier
    // at a time, stopping at the first `noUpgrade` card. A direct jump
    // (`card.id + upgrade_times * 10_000`) overshoots cards that already entered
    // the battle at a non-zero tier: e.g. 孤虚金书 id 10215 + 2*10_000 = 30215,
    // which has no card definition, so the upgrade silently no-ops and the card
    // stays at 10215 while the original client stops at 20215 (noUpgrade). Walk
    // the tiers like the original loop so a tier-1 孤虚金书 reaches 20215.
    let upgraded_id = original_card_echo_upgrade_id(card.id, upgrade_times);
    if upgraded_id == card.id {
        return card.clone();
    }
    original_card_definition(upgraded_id).unwrap_or_else(|| card.clone())
}

// / Card_8000012.cs 回响阵纹 echo chain: step +10000 per `upgrade_times`,
// / checking each current id's `noUpgrade` before stepping (missing config
// / metadata is treated as upgradable, mirroring TS's `?.noUpgrade === true`
// / guard). Unlike `upgrade_original_card`, this walks one level at a time so
// / an intermediate `noUpgrade` id stops the chain early.
pub(super) fn original_card_echo_upgrade_id(card_id: i64, upgrade_times: i64) -> i64 {
    let mut upgraded_id = card_id;
    for _ in 0..upgrade_times.max(0) {
        if original_card_meta(upgraded_id).is_some_and(|meta| meta.no_upgrade) {
            break;
        }
        upgraded_id += 10_000;
    }
    upgraded_id
}

pub(super) fn can_upgrade_original_card(card_id: i64) -> bool {
    original_card_meta(card_id).is_some_and(|meta| {
        !meta.no_upgrade && meta.rarity == 0 && catalog().cards.contains_key(&(card_id + 10_000))
    })
}

pub(super) fn can_upgrade_original_battle_deck_card(card_id: i64) -> bool {
    original_card_meta(card_id)
        .is_some_and(|meta| !meta.no_upgrade && catalog().cards.contains_key(&(card_id + 10_000)))
}

pub(super) fn upgrade_original_battle_deck_card(card_id: i64) -> Option<CardDefinition> {
    can_upgrade_original_battle_deck_card(card_id)
        .then(|| original_card_definition(card_id + 10_000))
        .flatten()
}

pub(super) fn original_card_sect_name(card_id: i64) -> Option<String> {
    let base_id = normalize_base_id(card_id);
    original_card_meta(card_id)
        .or_else(|| {
            if base_id == card_id {
                None
            } else {
                original_card_meta(base_id)
            }
        })
        .and_then(|meta| meta.sect_name.clone())
}

pub(super) fn synthetic_sect_card_ids(sect_name: &str) -> Vec<i64> {
    let mut ids: Vec<i64> = catalog()
        .meta
        .iter()
        .filter(|(_, meta)| meta.sect_name.as_deref() == Some(sect_name))
        .map(|(id, _)| *id)
        .collect();
    ids.sort_unstable();
    ids
}

pub(super) fn regular_kuang_jian_cards(rarity: i64) -> Vec<i64> {
    let mut ids: Vec<i64> = catalog()
        .meta
        .iter()
        .filter(|(id, meta)| {
            !meta.hidden
                && !meta.seasonal
                && meta.subcategory_name.is_none()
                && meta.rarity == rarity
                && catalog()
                    .cards
                    .get(*id)
                    .is_some_and(|entry| entry.definition.name.contains("狂剑"))
        })
        .map(|(id, _)| *id)
        .collect();
    ids.sort_unstable();
    ids
}

pub(super) fn synthetic_special_card_ids(min_realm: i64) -> Vec<i64> {
    let mut ids: Vec<i64> = catalog()
        .meta
        .iter()
        .filter(|(_, meta)| {
            meta.realm_level.is_some_and(|r| r >= min_realm)
                && matches!(
                    meta.subcategory_name.as_deref(),
                    Some("Pet" | "Artifact" | "MiShu")
                )
        })
        .map(|(id, _)| *id)
        .collect();
    ids.sort_unstable();
    ids
}

pub(super) fn sect_name_of_character(character_id: i64) -> Option<&'static str> {
    Some(match character_id / 1_000_000 {
        1 => "YunLingJianZong",
        2 => "QiXingGe",
        3 => "WuXingDaoMeng",
        4 => "DuanXuanZong",
        _ => return None,
    })
}

pub(super) fn original_card_is_hidden_or_mi_shu(card_id: i64) -> bool {
    let base_id = normalize_base_id(card_id);
    original_card_meta(card_id)
        .or_else(|| {
            if base_id == card_id {
                None
            } else {
                original_card_meta(base_id)
            }
        })
        .is_some_and(|meta| meta.hidden || meta.subcategory_name.as_deref() == Some("MiShu"))
}

fn original_card_meta(card_id: i64) -> Option<&'static OriginalCardMeta> {
    catalog().meta.get(&card_id)
}

fn merge_card_with_original(card: &CardDefinition, original: &CardDefinition) -> CardDefinition {
    CardDefinition {
        id: original.id,
        base_id: original.base_id,
        name: if card.name.is_empty() || card.name.starts_with("card:") {
            original.name
        } else {
            card.name
        },
        card_type: card.card_type.clone().or(original.card_type.clone()),
        rarity: card.rarity.or(original.rarity),
        career_name: card.career_name.or(original.career_name),
        attack: card.attack.or(original.attack),
        random_attack: card.random_attack.or(original.random_attack),
        random_defense: card.random_defense.or(original.random_defense),
        attack_count: card.attack_count.or(original.attack_count),
        defense: card.defense.or(original.defense),
        damage: card.damage.or(original.damage),
        anima: card.anima.or(original.anima),
        hp_cost: card.hp_cost.or(original.hp_cost),
        action_again: card.action_again.or(original.action_again),
        physique: card.physique.or(original.physique),
        sword_intent: card.sword_intent.or(original.sword_intent),
        hexagram: card.hexagram.or(original.hexagram),
        other_params: if card.other_params.is_empty() {
            original.other_params.clone()
        } else {
            card.other_params.clone()
        },
    }
}

fn load_original_card_catalog() -> OriginalCardCatalog {
    let json_text = include_str!("../../../shared/data/original-card-configs.json");
    let configs: Vec<OriginalCardConfigRaw> =
        serde_json::from_str(json_text).expect("original card configs parse");
    let mut cards = IdMap::default();
    let mut meta = IdMap::default();
    let mut anima_desc_card_ids = IdSet::default();
    let mut anima_desc_base_ids = IdSet::default();
    let mut action_again_desc_card_ids = IdSet::default();
    let mut wounded_desc_card_ids = IdSet::default();
    let mut rear_move_desc_card_ids = IdSet::default();
    let mut hexagram_desc_card_ids = IdSet::default();
    let mut life_desc_card_ids = IdSet::default();
    let mut rear_move_marker_desc_card_ids = IdSet::default();
    let mut negative_state_desc_card_ids = IdSet::default();
    for config in configs {
        let base_id = normalize_base_id(config.id);
        // 灵爪 FateStrategy 152（BattleCharacter.CalculateAttack
        // 11557-11560）：`cardConfig.desc.Contains("灵气") ||
        // cardConfig.anima < 0` 二选一即 +otherParams[0] 攻。desc 分支沿用
        // 既有基牌收录语义；anima<0 分支只收录当前档位 id——升级档可能改变
        // 灵气消耗符号，不能按基牌归并（oracle 锚点：mirror-32219000-human-01
        // pa_d592bbb0 cp8 双鬼拍门 anima=-1 15 vs 11）。
        let desc_has_anima = config
            .desc
            .as_deref()
            .is_some_and(|desc| desc.contains("灵气"));
        if desc_has_anima || config.anima.is_some_and(|anima| anima < 0) {
            anima_desc_card_ids.insert(config.id);
            if desc_has_anima {
                anima_desc_base_ids.insert(base_id);
            }
        }
        if config
            .desc
            .as_deref()
            .is_some_and(|desc| desc.contains("再次行动"))
        {
            action_again_desc_card_ids.insert(config.id);
        }
        if config
            .desc
            .as_deref()
            .is_some_and(|desc| desc.contains("[击伤]"))
        {
            wounded_desc_card_ids.insert(config.id);
            wounded_desc_card_ids.insert(base_id);
        }
        if config
            .desc
            .as_deref()
            .is_some_and(|desc| desc.contains("[后招]："))
        {
            rear_move_desc_card_ids.insert(config.id);
            rear_move_desc_card_ids.insert(base_id);
        }
        if config
            .desc
            .as_deref()
            .is_some_and(|desc| desc.contains("卦象"))
        {
            hexagram_desc_card_ids.insert(config.id);
        }
        if config
            .desc
            .as_deref()
            .is_some_and(has_hp_gain_desc)
        {
            life_desc_card_ids.insert(config.id);
        }
        if config
            .desc
            .as_deref()
            .is_some_and(|desc| desc.contains("后招"))
        {
            rear_move_marker_desc_card_ids.insert(config.id);
        }
        if config.desc.as_deref().is_some_and(|desc| {
            desc.contains("负面状态")
                || desc.contains("内伤")
                || desc.contains("外伤")
                || desc.contains("虚弱")
                || desc.contains("破绽")
                || desc.contains("减攻")
                || desc.contains("困缚")
        }) {
            negative_state_desc_card_ids.insert(config.id);
        }
        let card = CardDefinition {
            id: config.id,
            base_id: Some(base_id),
            name: config.name.into(),
            card_type: config.card_type,
            rarity: config.rarity,
            career_name: config.career.map(|career| career.name),
            attack: config.attack,
            random_attack: config.random_attack,
            random_defense: config.random_defense,
            attack_count: config.attack_count,
            defense: config.defense,
            damage: config.damage,
            anima: config.anima,
            hp_cost: config.hp_cost,
            action_again: config.action_again,
            physique: config.physique,
            sword_intent: config.sword_intent,
            hexagram: config.hexagram,
            other_params: config.other_params.into(),
        };
        meta.insert(
            config.id,
            OriginalCardMeta {
                seasonal: !config.season_mechanics.is_empty(),
                hidden: config.hidden.unwrap_or(false),
                subcategory_name: config
                    .subcategory
                    .map(|subcategory| subcategory.name)
                    .map(|value| value.to_string()),
                sect_name: config
                    .sect
                    .map(|sect| sect.name)
                    .map(|value| value.to_string()),
                rarity: config.rarity.unwrap_or(0),
                realm_level: config.level.map(|level| level.value),
                no_upgrade: config.no_upgrade.unwrap_or(false),
                charge_qi: config.charge_qi.unwrap_or(0),
                spirit_or_hexagram_desc: config
                    .desc
                    .as_deref()
                    .is_some_and(|desc| desc.contains("灵气") || desc.contains("卦象")),
                wounded_desc: config
                    .desc
                    .as_deref()
                    .is_some_and(|desc| desc.contains("[击伤]")),
                action_again_desc: config
                    .desc
                    .as_deref()
                    .is_some_and(|desc| desc.contains("再次行动")),
            },
        );
        cards.insert(
            config.id,
            CatalogCard { definition: card, mechanisms: OnceLock::new() },
        );
    }
    OriginalCardCatalog {
        cards,
        meta,
        anima_desc_card_ids,
        anima_desc_base_ids,
        action_again_desc_card_ids,
        wounded_desc_card_ids,
        rear_move_desc_card_ids,
        hexagram_desc_card_ids,
        life_desc_card_ids,
        rear_move_marker_desc_card_ids,
        negative_state_desc_card_ids,
    }
}
