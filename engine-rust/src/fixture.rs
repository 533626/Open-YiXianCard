use crate::model::{CardDefinition, PlayerSide, DECK_SIZE};
use crate::{EngineError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn default_active_slot_count() -> usize {
    DECK_SIZE
}

pub const ORIGINAL_HP_MUTATION_RUNTIME_BUFF_NAMES: [&str; 5] = [
    "XiaHuiHeKaiShiQianBuZaiSunShiShengMing",
    "ShiYu",
    "HongZaoZong",
    "DanHuangZong",
    "XianDanHuangZong",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleFixture {
    #[serde(rename = "schemaVersion")]
    pub schema_version: i64,
    #[serde(default)]
    pub source: Option<FixtureSource>,
    #[serde(rename = "firstPlayerSide")]
    pub first_player_side: PlayerSide,
    #[serde(rename = "decisionTape", default)]
    pub decision_tape: Vec<i64>,
    #[serde(rename = "randomFallbackTape", default)]
    pub random_fallback_tape: Vec<i64>,
    pub expected: FixtureExpected,
    #[serde(rename = "maxActorTurns", default)]
    pub max_actor_turns: Option<i64>,
    #[serde(rename = "historicalCardOverrides", default)]
    pub historical_card_overrides: Vec<HistoricalCardOverride>,
    #[serde(rename = "catalogCards", default)]
    pub catalog_cards: Vec<CardDefinition>,
    pub players: FixturePlayers,
}

pub(crate) struct BattleFixtureView<'a> {
    base: &'a BattleFixture,
    pub players: FixturePlayerViews<'a>,
    pub first_player_side: PlayerSide,
    pub historical_card_overrides: std::borrow::Cow<'a, [HistoricalCardOverride]>,
    pub fallback_seed_override: Option<u32>,
    pub capture_decision_events: bool,
}

pub(crate) struct FixturePlayerViews<'a> {
    pub p1: FixturePlayerView<'a>,
    pub p2: FixturePlayerView<'a>,
}

pub(crate) struct FixturePlayerView<'a> {
    base: &'a FixturePlayer,
    pub cards: &'a [CardDefinition],
    pub hand_cards: &'a [i64],
    pub active_slot_count: usize,
    deck_overridden: bool,
}

impl<'a> From<&'a FixturePlayer> for FixturePlayerView<'a> {
    fn from(base: &'a FixturePlayer) -> Self {
        Self {
            base,
            cards: &base.cards,
            hand_cards: &base.hand_cards,
            active_slot_count: base.active_slot_count,
            deck_overridden: false,
        }
    }
}

impl FixturePlayerView<'_> {
    pub(crate) fn effective_last_round_used_card_base_ids(&self) -> Vec<i64> {
        if self.deck_overridden {
            self.cards
                .iter()
                .take(self.active_slot_count)
                .map(|card| crate::replay::normalize_base_id(card.id))
                .collect()
        } else {
            self.base.last_round_used_card_base_ids.clone()
        }
    }
}
impl std::ops::Deref for FixturePlayerView<'_> {
    type Target = FixturePlayer;
    fn deref(&self) -> &Self::Target {
        self.base
    }
}
impl std::ops::Deref for BattleFixtureView<'_> {
    type Target = BattleFixture;
    fn deref(&self) -> &Self::Target {
        self.base
    }
}
impl<'a> BattleFixtureView<'a> {
    pub fn new(base: &'a BattleFixture) -> Self {
        Self::with_players(
            base,
            &base.players.p1,
            &base.players.p2,
            base.first_player_side,
        )
    }
    pub fn with_players(
        base: &'a BattleFixture,
        p1: &'a FixturePlayer,
        p2: &'a FixturePlayer,
        first_player_side: PlayerSide,
    ) -> Self {
        Self {
            base,
            players: FixturePlayerViews {
                p1: p1.into(),
                p2: p2.into(),
            },
            first_player_side,
            historical_card_overrides: std::borrow::Cow::Borrowed(&base.historical_card_overrides),
            fallback_seed_override: None,
            capture_decision_events: true,
        }
    }
    pub fn with_deck(
        &mut self,
        side: PlayerSide,
        cards: &'a [CardDefinition],
        hand: Option<&'a [i64]>,
    ) {
        let player = match side {
            PlayerSide::P1 => &mut self.players.p1,
            PlayerSide::P2 => &mut self.players.p2,
        };
        player.cards = cards;
        player.deck_overridden = true;
        if let Some(hand) = hand {
            player.hand_cards = hand;
        }
        if self
            .historical_card_overrides
            .iter()
            .any(|entry| entry.side == side)
        {
            self.historical_card_overrides
                .to_mut()
                .retain(|entry| entry.side != side);
        }
    }
    pub fn with_deck_and_slots(
        &mut self,
        side: PlayerSide,
        cards: &'a [CardDefinition],
        active_slot_count: usize,
    ) {
        self.with_deck(side, cards, None);
        let player = match side {
            PlayerSide::P1 => &mut self.players.p1,
            PlayerSide::P2 => &mut self.players.p2,
        };
        player.active_slot_count = active_slot_count;
    }
    pub fn reborrow(&self) -> BattleFixtureView<'_> {
        BattleFixtureView {
            base: self.base,
            players: FixturePlayerViews {
                p1: FixturePlayerView {
                    base: self.players.p1.base,
                    cards: self.players.p1.cards,
                    hand_cards: self.players.p1.hand_cards,
                    active_slot_count: self.players.p1.active_slot_count,
                    deck_overridden: self.players.p1.deck_overridden,
                },
                p2: FixturePlayerView {
                    base: self.players.p2.base,
                    cards: self.players.p2.cards,
                    hand_cards: self.players.p2.hand_cards,
                    active_slot_count: self.players.p2.active_slot_count,
                    deck_overridden: self.players.p2.deck_overridden,
                },
            },
            first_player_side: self.first_player_side,
            historical_card_overrides: std::borrow::Cow::Borrowed(&self.historical_card_overrides),
            fallback_seed_override: self.fallback_seed_override,
            capture_decision_events: self.capture_decision_events,
        }
    }
}

/// Recording format for 4000063 and 4000091. Several formats share one game version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RankedHexagramProtocol {
    Current,
    Legacy,
    Flagged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FixtureSource {
    pub round: Option<i64>,
    pub game_mode: Option<i64>,
    /// Opt in to observed ranked settlement differences. Client replay stays the default.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ranked_server_rules: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ranked_hexagram_protocol: Option<RankedHexagramProtocol>,
    pub game_version: Option<String>,
    pub steam_build: Option<String>,
    pub recent_battle_file: Option<String>,
    pub season_mechanism: Option<i64>,
    pub eligible_for_base_rule_replay: Option<bool>,
    pub synthetic_decision_seed: Option<u32>,
    pub synthetic_decision_sides: Vec<PlayerSide>,
    pub synthetic_decision_fallback_seed: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub synthetic_hand_counts: Option<[Option<u16>; 2]>,
    pub robust_decisions: bool,
    pub solver_starting_perturbations: Vec<SolverStartingPerturbation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolverStartingPerturbation {
    pub side: PlayerSide,
    pub field: String,
    pub amount: i64,
}

pub const SOLVER_STARTING_PERTURBATION_FIELDS: [&str; 27] = [
    "hp",
    "maxHp",
    "defense",
    "guard",
    "anima",
    "momentum",
    "agility",
    "swordIntent",
    "sharpness",
    "attackBonus",
    "physique",
    "internalInjury",
    "weakness",
    "flaw",
    "attackReduction",
    "entangle",
    "externalInjury",
    "hexagram",
    "starPower",
    "cloudChain",
    "waterMomentum",
    "cloudSea",
    "activatedMetal",
    "activatedWater",
    "activatedWood",
    "activatedFire",
    "activatedEarth",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoricalCardOverride {
    pub side: PlayerSide,
    #[serde(rename = "slotIndex")]
    pub slot_index: usize,
    pub patch: HistoricalCardPatch,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub evidence: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct HistoricalCardPatch {
    pub attack: Option<i64>,
    pub anima: Option<i64>,
    #[serde(alias = "def")]
    pub defense: Option<i64>,
    pub damage: Option<i64>,
    #[serde(rename = "randomAttack")]
    pub random_attack: Option<i64>,
    #[serde(rename = "attackCount")]
    pub attack_count: Option<i64>,
    #[serde(rename = "hpCost")]
    pub hp_cost: Option<i64>,
    pub physique: Option<i64>,
    #[serde(rename = "otherParams")]
    pub other_params: Option<Vec<i64>>,
}

impl BattleFixture {
    pub fn validate(&self) -> Result<()> {
        self.validate_with_players(&self.players.p1, &self.players.p2)
    }

    pub fn validate_with_players(&self, p1: &FixturePlayer, p2: &FixturePlayer) -> Result<()> {
        if self.schema_version != 1 {
            return Err(EngineError::InvalidFixture(format!(
                "unsupported schemaVersion {}",
                self.schema_version
            )));
        }
        for (side, player) in [("p1", p1), ("p2", p2)] {
            if player.active_slot_count == 0 || player.active_slot_count > DECK_SIZE {
                return Err(EngineError::InvalidFixture(format!(
                    "{side} activeSlotCount must be between 1 and {DECK_SIZE}, got {}",
                    player.active_slot_count
                )));
            }
            if player.active_slot_count > player.cards.len() {
                return Err(EngineError::InvalidFixture(format!(
                    "{side} activeSlotCount {} exceeds cards length {}",
                    player.active_slot_count,
                    player.cards.len()
                )));
            }
            if player.cards.len() > DECK_SIZE {
                return Err(EngineError::InvalidFixture(format!(
                    "{side} has {} cards, expected at most {DECK_SIZE}",
                    player.cards.len()
                )));
            }
            if player.base_max_hp <= 0 {
                return Err(EngineError::InvalidFixture(format!(
                    "{side} baseMaxHp must be positive"
                )));
            }
            if let Some(battle_start_hp) = player.battle_start_hp {
                let max_hp = player.base_max_hp + player.extra_max_hp.unwrap_or(0);
                if battle_start_hp <= 0 || battle_start_hp > max_hp {
                    return Err(EngineError::InvalidFixture(format!(
                        "{side} battleStartHp must be in 1..={max_hp}"
                    )));
                }
            }
            let unsupported_buffs = player
                .initial_battle_buffs
                .keys()
                .filter(|name| !ORIGINAL_HP_MUTATION_RUNTIME_BUFF_NAMES.contains(&name.as_str()))
                .cloned()
                .collect::<Vec<_>>();
            if !unsupported_buffs.is_empty() {
                return Err(EngineError::InvalidFixture(format!(
                    "{side} initialBattleBuffs contains unsupported BuffType: {}; supported: {}",
                    unsupported_buffs.join(", "),
                    ORIGINAL_HP_MUTATION_RUNTIME_BUFF_NAMES.join(", ")
                )));
            }
        }
        if let Some(source) = &self.source {
            for perturbation in &source.solver_starting_perturbations {
                if !SOLVER_STARTING_PERTURBATION_FIELDS.contains(&perturbation.field.as_str()) {
                    return Err(EngineError::InvalidFixture(format!(
                        "unsupported solver starting perturbation field: {}",
                        perturbation.field
                    )));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixtureExpected {
    #[serde(rename = "winnerSide")]
    pub winner_side: PlayerSide,
    #[serde(rename = "actorTurnCount")]
    pub actor_turn_count: i64,
    #[serde(rename = "hpDeltaP1MinusP2")]
    pub hp_delta_p1_minus_p2: i64,
    #[serde(rename = "finalHp", default)]
    pub final_hp: Option<FinalHp>,
    #[serde(rename = "finalLife", default)]
    pub final_life: Option<FinalLife>,
    #[serde(rename = "lifeDamage", default)]
    pub life_damage: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinalHp {
    pub p1: i64,
    pub p2: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct FinalLife {
    pub p1: i64,
    pub p2: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixturePlayers {
    pub p1: FixturePlayer,
    pub p2: FixturePlayer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixturePlayer {
    pub level: i64,
    #[serde(rename = "baseMaxHp")]
    pub base_max_hp: i64,
    #[serde(rename = "extraMaxHp", default)]
    pub extra_max_hp: Option<i64>,
    #[serde(rename = "battleStartHp", default)]
    pub battle_start_hp: Option<i64>,
    #[serde(rename = "characterId", default)]
    pub character_id: Option<i64>,
    #[serde(default)]
    pub talents: Vec<i64>,
    #[serde(rename = "talentResonanceId", default)]
    pub talent_resonance_id: Option<i64>,
    #[serde(rename = "fateStrategies", default)]
    pub fate_strategies: Vec<i64>,
    #[serde(rename = "fateStrategyTempDatas", default)]
    pub fate_strategy_temp_datas: BTreeMap<String, i64>,
    #[serde(rename = "xianMoStrategies", default)]
    pub xian_mo_strategies: Vec<i64>,
    #[serde(rename = "xianMoTempDatas", default)]
    pub xian_mo_temp_datas: BTreeMap<String, i64>,
    #[serde(rename = "xianMoTempArrDatas", default)]
    pub xian_mo_temp_arr_datas: BTreeMap<String, Vec<i64>>,
    #[serde(rename = "activeSlotCount", default = "default_active_slot_count")]
    pub active_slot_count: usize,
    #[serde(rename = "initialDefense", default)]
    pub initial_defense: i64,
    #[serde(rename = "initialAnima", default)]
    pub initial_anima: i64,
    #[serde(rename = "initialGuard", default)]
    pub initial_guard: i64,
    #[serde(rename = "initialMomentum", default)]
    pub initial_momentum: i64,
    #[serde(rename = "initialMomentumLimit", default)]
    pub initial_momentum_limit: Option<i64>,
    #[serde(rename = "initialAgility", default)]
    pub initial_agility: i64,
    #[serde(rename = "initialBattleBuffs", default)]
    pub initial_battle_buffs: BTreeMap<String, i64>,
    #[serde(rename = "permanentBuffTempDatas", default)]
    pub permanent_buff_temp_datas: BTreeMap<String, i64>,
    #[serde(rename = "currentPermanentBuffTempDatas", default, skip_serializing_if = "Option::is_none")]
    pub current_permanent_buff_temp_datas: Option<BTreeMap<String, i64>>,
    #[serde(rename = "currentTalentTempDatas", default, skip_serializing_if = "Option::is_none")]
    pub current_talent_temp_datas: Option<BTreeMap<String, i64>>,
    #[serde(rename = "talentTempDatas", default)]
    pub talent_temp_datas: BTreeMap<String, i64>,
    #[serde(rename = "talentCardParams", default)]
    pub talent_card_params: BTreeMap<String, Vec<i64>>,
    #[serde(rename = "lastRoundUsedCardBaseIds", default)]
    pub last_round_used_card_base_ids: Vec<i64>,
    #[serde(rename = "lastRoundLife", default)]
    pub last_round_life: Option<i64>,
    #[serde(rename = "lastRoundExp", default)]
    pub last_round_exp: i64,
    #[serde(rename = "handCards", default)]
    pub hand_cards: Vec<i64>,
    #[serde(rename = "usedKeYinCards", default)]
    pub used_ke_yin_cards: Vec<i64>,
    #[serde(rename = "isMirror", default)]
    pub is_mirror: bool,
    #[serde(rename = "resonanceTalentFlags", default)]
    pub resonance_talent_flags: BTreeMap<String, i64>,
    pub cards: Vec<CardDefinition>,
}

pub fn apply_historical_card_patch(
    mut card: CardDefinition,
    patch: &HistoricalCardPatch,
) -> CardDefinition {
    if let Some(attack) = patch.attack {
        card.attack = Some(attack);
    }
    if let Some(anima) = patch.anima {
        card.anima = Some(anima);
    }
    if let Some(defense) = patch.defense {
        card.defense = Some(defense);
    }
    if let Some(damage) = patch.damage {
        card.damage = Some(damage);
    }
    if let Some(random_attack) = patch.random_attack {
        card.random_attack = Some(random_attack);
    }
    if let Some(attack_count) = patch.attack_count {
        card.attack_count = Some(attack_count);
    }
    if let Some(hp_cost) = patch.hp_cost {
        card.hp_cost = Some(hp_cost);
    }
    if let Some(physique) = patch.physique {
        card.physique = Some(physique);
    }
    if let Some(other_params) = &patch.other_params {
        card.other_params = other_params.clone().into();
    }
    card
}

pub fn load_fixture_file(path: impl AsRef<Path>) -> Result<BattleFixture> {
    let text = fs::read_to_string(path)?;
    let fixture: BattleFixture = serde_json::from_str(&text)?;
    fixture.validate()?;
    Ok(fixture)
}

#[cfg(test)]
mod validate_tests {
    use super::*;

    fn fixture_json(
        p1_cards: usize,
        p1_active: usize,
        p2_cards: usize,
        p2_active: usize,
    ) -> String {
        let cards = |n: usize| {
            (0..n)
                .map(|i| format!(r#"{{"id":{},"name":"c{}"}}"#, 1_000_001 + i as i64, i))
                .collect::<Vec<_>>()
                .join(",")
        };
        format!(
            r#"{{"schemaVersion":1,"firstPlayerSide":"p1",
                "expected":{{"winnerSide":"p1","actorTurnCount":1,"hpDeltaP1MinusP2":0}},
                "players":{{"p1":{{"level":1,"baseMaxHp":100,"activeSlotCount":{},"cards":[{}]}},
                            "p2":{{"level":1,"baseMaxHp":100,"activeSlotCount":{},"cards":[{}]}}}}}}"#,
            p1_active,
            cards(p1_cards),
            p2_active,
            cards(p2_cards)
        )
    }

    fn validate_cards(
        p1_cards: usize,
        p1_active: usize,
        p2_cards: usize,
        p2_active: usize,
    ) -> bool {
        let fixture: BattleFixture =
            serde_json::from_str(&fixture_json(p1_cards, p1_active, p2_cards, p2_active))
                .expect("test fixture must deserialize");
        fixture.validate().is_ok()
    }

    #[test]
    fn short_deck_matching_active_slots_is_valid() {
        assert!(validate_cards(3, 3, 3, 3));
        assert!(validate_cards(5, 5, 4, 4));
        assert!(validate_cards(8, 8, 8, 8));
    }

    #[test]
    fn active_slots_beyond_cards_is_rejected() {
        assert!(!validate_cards(3, 4, 3, 3));
        assert!(!validate_cards(8, 8, 2, 3));
    }

    #[test]
    fn more_than_deck_size_is_rejected() {
        assert!(!validate_cards(9, 8, 8, 8));
    }
}
