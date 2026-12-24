use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayDetailedRun {
    pub summary: ReplaySummary,
    pub events: Vec<ReplayDetailedEvent>,
    pub steps: Vec<ReplayDetailedStep>,
    pub decision_events: Vec<ReplayDecisionEvent>,
    pub attack_segments: Vec<ReplayAttackSegment>,
    pub turn_end_hooks: Vec<ReplayTurnEndHookReceipt>,
    pub mutation_receipts: Vec<ReplayMutationReceipt>,
    pub remaining_decision_params: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayDetailedEvent {
    pub event: ReplayEvent,
    pub p1: Vec<ReplayDetailEntry>,
    pub p2: Vec<ReplayDetailEntry>,
    pub p1_state: ReplayDetailedSideState,
    pub p2_state: ReplayDetailedSideState,
}

// / Detailed 观测附带的、不进 parity 快照的单侧状态：与原版 oracle trace 的
// / `actionAgainPerRound`（battleTempData）和 `cardQueue`（剩余出牌队列）对齐。
// / CardCompleted 事件中行动方的 `card_queue` 取在途卡重新入队之前的队列。
// / 与原版稳定 checkpoint 边界一致。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayDetailedSideState {
    pub machine_buffs: std::collections::BTreeMap<i64, i64>,
    pub action_again_per_round: i64,
    pub active_slot_count: usize,
    pub card_queue: Vec<ReplayQueuedCard>,
    pub physical_deck: Vec<ReplayQueuedCard>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayQueuedCard {
    pub id: i64,
    pub grid: usize,
    pub skip: bool,
    pub had_used: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayDetailEntry {
    pub group: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub value: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplayHookCategory {
    BattleStart,
    TurnStart,
    SelectCost,
    TemporaryUpgrade,
    MainEffect,
    AfterCard,
    ActionAgain,
    TurnEnd,
    BattleEnd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayDetailedStep {
    pub event_index: usize,
    pub category: ReplayHookCategory,
    pub turn: i64,
    pub actor: PlayerSide,
    pub slot: Option<usize>,
    pub card_id: Option<i64>,
    pub card_name: Option<String>,
    pub p1_snapshot: ReplayPlayerSnapshot,
    pub p2_snapshot: ReplayPlayerSnapshot,
    pub p1: Vec<ReplayDetailEntry>,
    pub p2: Vec<ReplayDetailEntry>,
    pub mutation_receipt_offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayAttackSegment {
    pub event_index: usize,
    pub target: PlayerSide,
    pub hit_index: usize,
    pub actor_hp_before: i64,
    pub actor_hp_after: i64,
    pub hp_before: i64,
    pub hp_after: i64,
    pub def_before: i64,
    pub def_after: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplayMutationKind {
    Hp,
    MaxHp,
    Defense,
    Momentum,
    NegativeStatus,
    Revive,
    Resource,
    Counter,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayMutationReceipt {
    pub turn: i64,
    pub actor: PlayerSide,
    pub event_index: usize,
    pub card_id: Option<i64>,
    pub card_name: Option<String>,
    pub category: ReplayHookCategory,
    pub kind: ReplayMutationKind,
    pub group: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub before: i64,
    pub after: i64,
    pub applied: i64,
}

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    pub(super) fn record_counter_transition(
        &mut self,
        actor_side: PlayerSide,
        group: &'static str,
        key: &'static str,
        label: &'static str,
        before: i64,
        after: i64,
    ) {
        if before == after {
            return;
        }
        self.record_mutation_receipt(
            actor_side,
            ReplayMutationKind::Counter,
            group,
            key,
            label,
            before,
            after,
            after - before,
        );
    }

    pub(super) fn record_event(
        &mut self,
        kind: ReplayEventKind,
        actor: PlayerSide,
        slot: Option<usize>,
        card: Option<&CardDefinition>,
    ) {
        if !(OBSERVE && self.observation.mode.emits_events()) {
            return;
        }
        if let ReplayObservationMode::Checkpoint(side, checkpoint) = self.observation.mode {
            if !matches!(kind, ReplayEventKind::BattleStart | ReplayEventKind::BattleEnd)
                && !(kind == checkpoint && actor == side)
            {
                return;
            }
        }
        let event = ReplayEvent {
            turn: self.actor_turn,
            kind,
            actor,
            slot,
            card_id: card.map(|card| card.id),
            card_name: card.map(|card| card.name).map(|value| value.to_string()),
            p1: self.p1.snapshot(),
            p2: self.p2.snapshot(),
        };
        if OBSERVE && self.observation.mode.records_frames() {
            self.observation.frame_events.push(ReplayFrameEvent {
                turn: event.turn,
                kind: event.kind,
                actor: event.actor,
                slot: event.slot,
                card_id: event.card_id,
                card_name: event.card_name.clone(),
                p1: self.p1.frame_snapshot(),
                p2: self.p2.frame_snapshot(),
            });
        }
        if OBSERVE && self.observation.mode.is_detailed() {
            let mut p1_state = self.detailed_side_state(PlayerSide::P1);
            let mut p2_state = self.detailed_side_state(PlayerSide::P2);
            if kind == ReplayEventKind::CardCompleted {
                if let Some((side, queue)) = self.observation.card_completed_queue.take() {
                    match side {
                        PlayerSide::P1 => p1_state.card_queue = queue,
                        PlayerSide::P2 => p2_state.card_queue = queue,
                    }
                }
            }
            self.observation.detailed_events.push(ReplayDetailedEvent {
                event: event.clone(),
                p1: self.p1.detail_entries(),
                p2: self.p2.detail_entries(),
                p1_state,
                p2_state,
            });
        }
        self.observation.events.push(event);
        self.observation.prevention.push(ReplayPreventionPair {
            p1: self.p1.prevention,
            p2: self.p2.prevention,
        });
    }

    pub(super) fn record_detail_step(
        &mut self,
        event_index: usize,
        category: ReplayHookCategory,
        actor: PlayerSide,
        slot: Option<usize>,
        card: Option<&CardDefinition>,
    ) {
        if !(OBSERVE && self.observation.mode.is_detailed()) {
            return;
        }
        let p1_snapshot = self.p1.snapshot();
        let p2_snapshot = self.p2.snapshot();
        let p1 = self.p1.detail_entries();
        let p2 = self.p2.detail_entries();
        self.observation.detailed_steps.push(ReplayDetailedStep {
            event_index,
            category,
            turn: self.actor_turn,
            actor,
            slot,
            card_id: card.map(|card| card.id),
            card_name: card.map(|card| card.name).map(|value| value.to_string()),
            p1_snapshot,
            p2_snapshot,
            p1: p1.clone(),
            p2: p2.clone(),
            mutation_receipt_offset: self.observation.mutation_receipts.len(),
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn record_mutation_receipt(
        &mut self,
        actor_side: PlayerSide,
        kind: ReplayMutationKind,
        group: &'static str,
        key: &'static str,
        label: &'static str,
        before: i64,
        after: i64,
        applied: i64,
    ) {
        if !(OBSERVE && self.observation.mode.is_detailed()) {
            return;
        }
        let (card_id, card_name, category) = match self.effect_invocation_stack.last() {
            Some(frame) => {
                let category = match frame.phase {
                    effect_invocation::EffectInvocationPhase::EnterAfter
                    | effect_invocation::EffectInvocationPhase::AfterHooks
                    | effect_invocation::EffectInvocationPhase::Settlement => {
                        ReplayHookCategory::AfterCard
                    }
                    _ => ReplayHookCategory::MainEffect,
                };
                (
                    Some(frame.effective.card_id),
                    Some(frame.effective.name.to_string()),
                    category,
                )
            }
            None => match self.attribution_block {
                Some(TraceAttributionBlock::BattleStart) => {
                    (None, None, ReplayHookCategory::BattleStart)
                }
                Some(TraceAttributionBlock::TurnStart) => {
                    (None, None, ReplayHookCategory::TurnStart)
                }
                Some(TraceAttributionBlock::ActionAgain) => {
                    (None, None, ReplayHookCategory::ActionAgain)
                }
                Some(TraceAttributionBlock::TurnEnd) => (None, None, ReplayHookCategory::TurnEnd),
                None => (None, None, ReplayHookCategory::SelectCost),
            },
        };
        let event_index = self
            .observation
            .current_card_event_index
            .unwrap_or_else(|| self.observation.events.len().saturating_sub(1));
        self.observation
            .mutation_receipts
            .push(ReplayMutationReceipt {
                turn: self.actor_turn,
                actor: actor_side,
                event_index,
                card_id,
                card_name,
                category,
                kind,
                group,
                key,
                label,
                before,
                after,
                applied,
            });
    }
}
