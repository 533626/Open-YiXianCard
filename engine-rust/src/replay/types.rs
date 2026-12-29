use super::{
    active_mechanisms, deck_index, machine_buffs, original_config, ReplayAttackSegment,
    ReplayDecisionEvent, ReplayDetailedEvent, ReplayDetailedStep, ReplayMutationReceipt,
    ReplayQueuedCard, ReplaySummary, ReplayTurnEndHookReceipt,
};
use crate::model::{CardDefinition, PlayerSide};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Element {
    Metal,
    Water,
    Wood,
    Fire,
    Earth,
}

pub(crate) struct ReplayTerminalEvaluation {
    pub summary: ReplaySummary,
    pub hp: [i64; 2],
    pub physique: [i64; 2],
    pub decision_events: Vec<ReplayDecisionEvent>,
    pub uncaptured_synthetic_seeds: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayEvent {
    pub turn: i64,
    pub kind: ReplayEventKind,
    pub actor: PlayerSide,
    pub slot: Option<usize>,
    pub card_id: Option<i64>,
    pub card_name: Option<String>,
    pub p1: ReplayPlayerSnapshot,
    pub p2: ReplayPlayerSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayFrameEvent {
    pub turn: i64,
    pub kind: ReplayEventKind,
    pub actor: PlayerSide,
    pub slot: Option<usize>,
    pub card_id: Option<i64>,
    pub card_name: Option<String>,
    pub p1: ReplayFramePlayerSnapshot,
    pub p2: ReplayFramePlayerSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ReplayEventKind {
    BattleStart,
    TurnStart,
    CardCompleted,
    TurnEnd,
    BattleEnd,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayPlayerSnapshot {
    pub hp: i64,
    pub max_hp: i64,
    pub defense: i64,
    pub anima: i64,
    pub guard: i64,
    pub physique: i64,
    pub sword_intent: i64,
    pub sharpness: i64,
    pub cloud_chain: i64,
    pub cloud_sea: i64,
    pub momentum: i64,
    pub agility: i64,
    pub water_momentum: i64,
    pub activated_metal: i64,
    pub activated_water: i64,
    pub activated_wood: i64,
    pub activated_fire: i64,
    pub activated_earth: i64,
    pub hexagram: i64,
    pub star_power: i64,
    pub attack_bonus: i64,
    pub internal_injury: i64,
    pub weakness: i64,
    pub flaw: i64,
    pub attack_reduction: i64,
    pub entangle: i64,
    pub external_injury: i64,
    pub lost_mind: i64,
    pub action_again_count: i64,
    pub quan_stance: i64,
    pub gun_stance: i64,
    pub metal_ring: i64,
    pub sword_energy: i64,
    pub water_month_sword_formation: i64,
    pub water_formation: i64,
    pub metal_formation: i64,
    pub earth_formation: i64,
    pub fire_formation: i64,
    pub spring_flow: i64,
    pub water_stealth: i64,
    pub metal_iron_bone: i64,
    pub xian_mo_ji_qu_xue: i64,
    pub earth_eight_wastes: i64,
    pub wood_scattered_branches: i64,
    pub zhu_chen_bu: i64,
    pub xing_yi_lian: i64,
    pub wood_array: i64,
    pub turtle_formation: i64,
    pub shatter_formation: i64,
    pub thunder_formation: i64,
    pub evil_gu_formation: i64,
    pub spirit_gathering_formation: i64,
    pub heaven_cycle_sword_formation: i64,
    pub heaven_force_formation: i64,
    pub flower_maze_formation: i64,
    pub immovable_formation: i64,
    pub eight_gates_formation: i64,
    pub six_yao_formation: i64,
    pub beng_quan_cun_jin: i64,
    pub beng_quan_return_profound: i64,
    pub dream_beng_quan_chain: i64,
    pub immortal_binding_tune: i64,
    pub illusory_tune: i64,
    pub heartbreak_tune: i64,
    pub wild_dance_tune: i64,
    pub rejuvenation_tune: i64,
    pub xiaoyao_tune: i64,
    pub xiaoyao_guqin: i64,
    pub chaotic_mind_tune: i64,
    pub ling_gua_art: i64,
    pub star_moon_fan: i64,
    pub infinite_hexagram_plate: i64,
    pub all_goes_well: i64,
    pub ling_yuan_wai_fang: i64,
    pub recovery: i64,
    pub meditation: i64,
    pub blood_calamity: i64,
    pub lone_night_wolf: i64,
    pub leaf_blade_flower: i64,
    pub quiet_mindset: i64,
    pub reflect_mindset: i64,
    pub graft_flowers_to_tree: i64,
    pub tide: i64,
    pub dismantle_move: i64,
    pub all_things_inauspicious: i64,
    pub fate_cycle: i64,
    pub yellow_bird_behind: i64,
    pub exorcism: i64,
    pub ice_snow_lotus: i64,
    pub leaf_shield_flower: i64,
    pub paint_finishing_touch: i64,
    pub next_turn_defense: i64,
    pub ignore_defense_attacks: i64,
    pub next_attack_shatter_defense: i64,
    pub next_card_temporary_upgrade: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayFramePlayerSnapshot {
    #[serde(flatten)]
    pub parity: ReplayPlayerSnapshot,
    pub momentum_limit: i64,
    pub last_element: Option<&'static str>,
    pub card_queue: Vec<usize>,
    pub slots: Vec<ReplayFrameCardSlotSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayFrameCardSlotSnapshot {
    pub index: usize,
    pub card_id: i64,
    pub base_id: i64,
    pub name: String,
    pub skipped: bool,
    pub had_used: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayPreventionState {
    pub hp_loss_prevented_by_guard: i64,
    pub hp_loss_prevented_by_defense: i64,
}

impl ReplayPreventionState {
    pub fn saturating_sub_state(self, earlier: Self) -> Self {
        Self {
            hp_loss_prevented_by_guard: (self.hp_loss_prevented_by_guard
                - earlier.hp_loss_prevented_by_guard)
                .max(0),
            hp_loss_prevented_by_defense: (self.hp_loss_prevented_by_defense
                - earlier.hp_loss_prevented_by_defense)
                .max(0),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayPreventionPair {
    pub p1: ReplayPreventionState,
    pub p2: ReplayPreventionState,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ReplayObservationMode {
    #[default]
    None,
    Events,
    Checkpoint(PlayerSide, ReplayEventKind),
    Parity,
    Frames,
    Detailed,
}

impl ReplayObservationMode {
    pub(super) fn emits_events(self) -> bool {
        self != Self::None
    }

    pub(super) fn is_parity(self) -> bool {
        matches!(self, Self::Parity | Self::Frames)
    }

    pub(super) fn records_frames(self) -> bool {
        self == Self::Frames
    }

    pub(super) fn is_detailed(self) -> bool {
        self == Self::Detailed
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ReplayObservationRuntime {
    pub(super) prevention: Vec<ReplayPreventionPair>,
    pub(super) mode: ReplayObservationMode,
    pub(super) events: Vec<ReplayEvent>,
    pub(super) frame_events: Vec<ReplayFrameEvent>,
    pub(super) detailed_events: Vec<ReplayDetailedEvent>,
    pub(super) detailed_steps: Vec<ReplayDetailedStep>,
    // / Per-hit attack segments sampled inside `attack_by_config`'s loop in
    // / Detailed mode only. Each segment records the target's hp/def before and
    // / after one hit, so traces can show per-hit damage the way the
    // / original client's `TmpFloatingText` does (百杀 4 段 8 攻 → 4 个独立数字)
    // / instead of a single net diff. Observation-only: sampling never changes
    // / the battle, so `winner / actorTurn / hpDelta` are unaffected.
    pub(super) attack_segments: Vec<ReplayAttackSegment>,
    pub(super) turn_end_hooks: Vec<ReplayTurnEndHookReceipt>,
    pub(super) mutation_receipts: Vec<ReplayMutationReceipt>,
    pub(super) current_card_event_index: Option<usize>,
    pub(super) current_attack_segment_index: usize,
    pub(super) card_completed_queue: Option<(PlayerSide, Vec<ReplayQueuedCard>)>,
    pub(super) diagnostic_buffs: Option<Box<[machine_buffs::BuffCounters; 2]>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct HpMutationReceipt {
    pub(super) requested: i64,
    pub(super) resolved: i64,
    pub(super) applied: i64,
    pub(super) ledger: i64,
    pub(super) prevention: Option<HpMutationPrevention>,
}

impl HpMutationReceipt {
    pub(super) fn effect_delta(self) -> i64 {
        self.applied.min(self.resolved)
    }

    pub(super) fn prevented(requested: i64) -> Self {
        Self {
            requested,
            ..Self::default()
        }
    }

    pub(super) fn prevented_by(requested: i64, prevention: HpMutationPrevention) -> Self {
        Self {
            requested,
            prevention: Some(prevention),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HpMutationPrevention {
    Guard,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct MomentumMutationReceipt {
    pub(super) requested_delta: i64,
    pub(super) hook_delta: i64,
    pub(super) visible_delta: i64,
    pub(super) overflow_delta: i64,
    pub(super) before: i64,
    pub(super) after: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct NegativeStatusMutationReceipt {
    pub(super) status: i64,
    pub(super) requested: i64,
    pub(super) applied: i64,
    pub(super) before: i64,
    pub(super) after: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct DefenseMutationReceipt {
    pub(super) requested: i64,
    pub(super) applied: i64,
    pub(super) visible_delta: i64,
    pub(super) before: i64,
    pub(super) after: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct MaxHpMutationReceipt {
    pub(super) requested: i64,
    pub(super) resolved: i64,
    pub(super) applied: i64,
    pub(super) before: i64,
    pub(super) after: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ReviveKind {
    FlameSoulReturn,
    XianMo30017,
    FirePhoenix,
    NineHeavens,
    QiXingJieMing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ReviveReceipt {
    pub(super) kind: ReviveKind,
    pub(super) hp_after: i64,
    pub(super) max_hp_after: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TraceAttributionBlock {
    BattleStart,
    TurnStart,
    ActionAgain,
    TurnEnd,
}

#[derive(Debug, Clone)]
pub(super) struct RuntimeCard(RuntimeCardStorage, pub(super) active_mechanisms::ActiveMechanisms);

#[derive(Debug, Clone)]
enum RuntimeCardStorage {
    Original(&'static CardDefinition),
    Patched(std::sync::Arc<CardDefinition>),
}

impl RuntimeCard {
    pub(super) fn mechanisms(&self) -> active_mechanisms::ActiveMechanisms {
        self.1
    }

    pub(super) fn definition(&self) -> &CardDefinition {
        match &self.0 {
            RuntimeCardStorage::Original(card) => card,
            RuntimeCardStorage::Patched(card) => card,
        }
    }
}

impl std::ops::Deref for RuntimeCard {
    type Target = CardDefinition;
    fn deref(&self) -> &Self::Target {
        self.definition()
    }
}

impl From<CardDefinition> for RuntimeCard {
    fn from(card: CardDefinition) -> Self {
        if let Some(entry) = original_config::catalog_card(card.id) {
            if entry.definition == card {
                return Self(RuntimeCardStorage::Original(&entry.definition), entry.mechanisms());
            }
        }
        let mechanisms = active_mechanisms::card_active_mechanisms(&card);
        Self(RuntimeCardStorage::Patched(std::sync::Arc::new(card)), mechanisms)
    }
}

impl PartialEq for RuntimeCard {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.definition(), other.definition())
            || self.definition() == other.definition()
    }
}
impl Eq for RuntimeCard {}

#[derive(Debug, Clone)]
pub(super) struct ReplayCardSlot {
    // Submitted id plus explicit permanent changes only. Combat effects may
    // replace `card` temporarily and must not leak into the next round.
    pub(super) permanent_id: i64,
    pub(super) card: RuntimeCard,
    pub(super) skipped: bool,
    pub(super) used: bool,
}

#[derive(Debug, Clone, Default)]
pub(super) struct ReplayDeckState {
    pub(super) slots: deck_index::ReplaySlots,
    pub(super) queue: Vec<usize>,
    pub(super) active_slot_count: usize,
}

#[derive(Debug, Clone)]
pub(super) struct DrawnCard {
    pub(super) source_slot: usize,
    pub(super) card: RuntimeCard,
    pub(super) fallback_basic_attack: bool,
    #[allow(dead_code)]
    pub(super) skipped_slots: Vec<usize>,
    pub(super) skipped_opening_slots: Vec<usize>,
    pub(super) fate_398_skipped_fifth_grid: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReplayCardExecution {
    pub(super) occurrence: u64,
    pub(super) side: PlayerSide,
    pub(super) card_id: i64,
    pub(super) percent_roll_ordinal: i64,
    pub(super) random_range_ordinal: i64,
}
