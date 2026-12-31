//! Public replay API types (split from `replay`).

use crate::fixture::{BattleFixture, FinalLife};
use crate::model::PlayerSide;

use super::life_settle::LifeSettleDetail;
use super::{
    ReplayDecisionEvent, ReplayEvent, ReplayPlayerSnapshot, ReplayPreventionPair, ReplayFrameEvent,
};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplaySummary {
    pub winner_side: PlayerSide,
    pub actor_turn_count: i64,
    pub hp_delta_p1_minus_p2: i64,
    pub final_life: Option<FinalLife>,
    pub life_damage: Option<i64>,
    pub life_detail: Option<LifeSettleDetail>,
    pub battle_end_intents: BattleEndIntents,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BattleEndIntents {
    pub p1: SideEndIntents,
    pub p2: SideEndIntents,
}

/// Amounts from actual effect executions, including repeated and copied cards.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CardRewards {
    pub permanent_hp: i64,
    pub exchanges: i64,
    pub realm_draws: i64,
    pub copies: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SideEndIntents {
    pub played_base_ids: Vec<i64>,
    pub played_card_stars: Vec<i64>,
    pub doubled_effect_base_ids: Vec<i64>,
    pub doubled_effect_stars: Vec<i64>,
    pub jin_mao_shu_draws: i64,
    pub san_wei_huan_replace: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_rewards: Option<CardRewards>,
    #[serde(default)]
    pub end_debuff_stacks: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub end_anima: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub end_hexagram: i64,
    /// Unspent upgrades for the current battle's strategy 7110 receipt.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub end_7110_upgrades: i64,
    /// Authoritative battle-end 7011 neighbor classification from `is_cloud_sword` / `is_frenzy_sword`:
    /// 0 = unset (fallback), otherwise bit 2 (4) | bit 0 (has_cloud) | bit 1 (has_crazy). Never carried to the next battle.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub end_7011_neighbor_mask: i64,
    #[serde(default)]
    pub end_physique: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub physique_cap_gain: i64,
    /// (slot, submitted id, final permanent id) for a real seat's next round.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permanent_changes: Vec<(usize, i64, i64)>,
    /// Final in-battle card ids per active slot (captures temporary battle-start
    /// upgrades such as 1009 升阶之音 on unplayed passive formation cards).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub end_deck_ids: Vec<i64>,
}

fn is_zero(value: &i64) -> bool {
    *value == 0
}

impl ReplaySummary {
    pub fn matches_fixture(&self, fixture: &BattleFixture) -> bool {
        self.winner_side == fixture.expected.winner_side
            && self.actor_turn_count == fixture.expected.actor_turn_count
            && self.hp_delta_p1_minus_p2 == fixture.expected.hp_delta_p1_minus_p2
            && fixture
                .expected
                .final_life
                .as_ref()
                .map(|expected| Some(expected) == self.final_life.as_ref())
                .unwrap_or(true)
            && fixture
                .expected
                .life_damage
                .map(|expected| Some(expected) == self.life_damage)
                .unwrap_or(true)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayRun {
    pub summary: ReplaySummary,
    pub termination_cause: ReplayTerminationCause,
    pub completed_checkpoint_count: usize,
    pub events: Vec<ReplayEvent>,
    pub prevention: Vec<ReplayPreventionPair>,
    pub decision_events: Vec<ReplayDecisionEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayFrameRun {
    pub summary: ReplaySummary,
    pub termination_cause: ReplayTerminationCause,
    pub completed_checkpoint_count: usize,
    pub events: Vec<ReplayFrameEvent>,
    pub decision_events: Vec<ReplayDecisionEvent>,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum ReplayTerminationCause {
    TurnStartLethal,
    CardLethal,
    ActionAgainLethal,
    TurnEndLethal,
    MaxTurn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayEvaluationRun {
    pub summary: ReplaySummary,
    pub p1: ReplayPlayerSnapshot,
    pub p2: ReplayPlayerSnapshot,
    pub decision_events: Vec<ReplayDecisionEvent>,
}
