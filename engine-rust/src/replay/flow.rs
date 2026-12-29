use super::effect_invocation::{EffectInvocationKind, EffectInvocationPhase};
use super::support::{has_cloud_chain, opponent_side};
use super::ReplayState;
use crate::model::{CardDefinition, PlayerSide};

struct CompletedCardTransaction {
    drawn: super::DrawnCard,
    was_slot_used: bool,
    primary_card_action_again: bool,
    event_index: usize,
}

struct PreparedCardTransaction {
    drawn: super::DrawnCard,
    physical_card: super::RuntimeCard,
    public_adjacent_beng_quan: bool,
    was_slot_used: bool,
    event_index: usize,
}

pub(super) struct EffectRepetitionContext<'card> {
    pub(super) physical_card: &'card super::RuntimeCard,
    pub(super) origin_card: &'card super::RuntimeCard,
    pub(super) source_slot: usize,
    pub(super) was_slot_used: bool,
    pub(super) public_adjacent_beng_quan: bool,
    pub(super) card_completed_event_index: usize,
}

#[derive(Clone, Copy)]
enum RepeatSource {
    PlumZongzi,
    PlumBlossom,
    SecretSwordDoubleDragon,
    LeiShanErDu,
    BengQuanDoubleShadow,
    FuYunLianHuanBu,
    DreamMirageFireEarth,
}

const REPEAT_SOURCES: [RepeatSource; 7] = [
    RepeatSource::PlumZongzi,
    RepeatSource::PlumBlossom,
    RepeatSource::SecretSwordDoubleDragon,
    RepeatSource::LeiShanErDu,
    RepeatSource::BengQuanDoubleShadow,
    RepeatSource::FuYunLianHuanBu,
    RepeatSource::DreamMirageFireEarth,
];

#[path = "flow_phases.rs"]
mod flow_phases;

pub(super) use flow_phases::{
    AfterCardPhase, BeforeExecutePhase, CardEffectPhase, CardPlayPhase, OrdinaryAfterCardPhase,
    TurnEndPhase, TurnStartPhase, AFTER_CARD_PHASES, BEFORE_EXECUTE_PHASES, CARD_EFFECT_PHASES,
    CARD_PLAY_PHASES, ORDINARY_AFTER_CARD_PHASES, TURN_END_PHASES, TURN_START_PHASES,
};

fn replay_trace_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("YIXIAN_RUST_REPLAY_TRACE").is_some())
}

fn repetition_context(prepared: &PreparedCardTransaction) -> EffectRepetitionContext<'_> {
    EffectRepetitionContext {
        physical_card: &prepared.physical_card,
        origin_card: &prepared.drawn.card,
        source_slot: prepared.drawn.source_slot,
        was_slot_used: prepared.was_slot_used,
        public_adjacent_beng_quan: prepared.public_adjacent_beng_quan,
        card_completed_event_index: prepared.event_index,
    }
}

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    pub(super) fn run(
        &mut self,
        fixture: &crate::fixture::BattleFixtureView<'_>,
    ) -> super::ReplaySummary {
        self.refresh_active_mechanisms();
        #[cfg(feature = "perf-ceiling")]
        let _timer = crate::performance::Timer::new(1);
        while self.actor_turn < self.max_actor_turns {
            self.execute_actor_turn();
            if self.evaluation_error.is_some() {
                return self.summary(self.hp_winner(), fixture);
            }
            if let Some(winner_side) = self.death_winner() {
                return self.summary(winner_side, fixture);
            }
            self.current_actor = opponent_side(self.current_actor);
        }
        let winner = self.hp_winner();
        self.termination_cause = Some(super::ReplayTerminationCause::MaxTurn);
        self.summary(winner, fixture)
    }

    #[inline(always)]
    pub(super) fn clear_transient_internal_injury(&mut self, actor_side: PlayerSide) {
        let transient = self
            .actor(actor_side)
            .status
            .transient_internal_injury
            .max(0);
        if transient > 0 {
            let actor = self.actor_mut(actor_side);
            actor.status.internal_injury =
                (actor.status.internal_injury - transient).max(0);
            actor.status.transient_internal_injury = 0;
        }
    }

    pub(super) fn execute_card_transaction(&mut self, actor_side: PlayerSide) -> bool {
        self.refresh_active_mechanisms();
        let skip_limit = self.nameless_white_deer_skip_limit();
        let mut prepared: Option<PreparedCardTransaction> = None;
        let mut effects_executed = 0_i64;
        let mut primary_card_action_again = false;
        static_phases! { phase in CARD_PLAY_PHASES [0, 1, 2, 3, 4, 5, 6] {
            match phase {
                CardPlayPhase::PreflightResolution => {
                    if !self.preflight_card_transaction(actor_side, skip_limit) {
                        return false;
                    }
                }
                CardPlayPhase::PrepareTransaction => {
                    prepared = match self.prepare_card_transaction(actor_side, skip_limit) {
                        Some(transaction) => Some(transaction),
                        None => return false,
                    };
                }
                CardPlayPhase::ExternalRepeatSources => {
                    let prepared_ref = prepared
                        .as_ref()
                        .expect("prepare phase must precede repeat sources");
                    let repetition_ctx = repetition_context(prepared_ref);
                    for source in REPEAT_SOURCES {
                        match source {
                            RepeatSource::PlumZongzi | RepeatSource::PlumBlossom => {}
                            RepeatSource::SecretSwordDoubleDragon => {
                                if !self.active_mechanisms.has(super::ActiveMechanisms::SWORD_SECT) {
                                    continue;
                                }
                            }
                            RepeatSource::LeiShanErDu => {
                                if !self.active_mechanisms.has(
                                    super::ActiveMechanisms::THUNDER_MINDSET
                                        | super::ActiveMechanisms::ASTROLOGY,
                                ) {
                                    continue;
                                }
                            }
                            RepeatSource::BengQuanDoubleShadow => {
                                if !self.active_mechanisms.has(super::ActiveMechanisms::BENG_QUAN) {
                                    continue;
                                }
                            }
                            RepeatSource::FuYunLianHuanBu => {
                                if !self.active_mechanisms.has(super::ActiveMechanisms::RONGHUI) {
                                    continue;
                                }
                            }
                            RepeatSource::DreamMirageFireEarth => {
                                if !self.active_mechanisms.has(super::ActiveMechanisms::MIRAGE) {
                                    continue;
                                }
                            }
                        }
                        if self.consume_repeat_source(
                            source,
                            actor_side,
                            &prepared_ref.drawn.card,
                            prepared_ref.public_adjacent_beng_quan,
                        ) {
                            self.execute_selected_card_effect_repetition(
                                actor_side,
                                &repetition_ctx,
                                &prepared_ref.drawn.card,
                                effects_executed,
                                EffectInvocationKind::Repeated,
                            );
                            effects_executed += 1;
                        }
                    }
                }
                CardPlayPhase::PrimaryEffect => {
                    let prepared_ref = prepared
                        .as_ref()
                        .expect("prepare phase must precede primary effect");
                    let repetition_ctx = repetition_context(prepared_ref);
                    primary_card_action_again = self.execute_selected_card_effect_repetition(
                        actor_side,
                        &repetition_ctx,
                        &prepared_ref.drawn.card,
                        effects_executed,
                        EffectInvocationKind::Played,
                    );
                    effects_executed += 1;
                }
                CardPlayPhase::SpiritFormationEcho => {
                    let prepared_ref = prepared
                        .as_ref()
                        .expect("prepare phase must precede spirit-formation echo");
                    if self.active_mechanisms.has(super::ActiveMechanisms::FORMATION)
                        && self.apply_spirit_formation_echo_setup(actor_side, &prepared_ref.drawn.card)
                    {
                        let echo_card =
                            super::RuntimeCard::from(self.spirit_formation_echo_card(actor_side, &prepared_ref.drawn.card));
                        let repetition_ctx = repetition_context(prepared_ref);
                        self.execute_selected_card_effect_repetition(
                            actor_side,
                            &repetition_ctx,
                            &echo_card,
                            effects_executed,
                            EffectInvocationKind::Repeated,
                        );
                    }
                    if self.active_mechanisms.has(super::ActiveMechanisms::XIAN_MO)
                        && self.apply_xian_mo_30014_echo_setup(
                            actor_side,
                            &prepared_ref.drawn.card,
                            prepared_ref.drawn.source_slot,
                        )
                    {
                        let repetition_ctx = repetition_context(prepared_ref);
                        if let Some(repeat_definition) = self
                            .fu_mo_grid_5009_repeat_definition(&prepared_ref.drawn.card)
                        {
                            let repeat_card = super::RuntimeCard::from(repeat_definition);
                            self.execute_selected_card_effect_repetition(
                                actor_side,
                                &repetition_ctx,
                                &repeat_card,
                                effects_executed,
                                EffectInvocationKind::Repeated,
                            );
                        }
                    }
                    if self.active_mechanisms.has(super::ActiveMechanisms::XIAN_MO)
                        && self.fu_mo_grid_repeats_card(
                            actor_side,
                            prepared_ref.drawn.card.id,
                            prepared_ref.drawn.source_slot,
                        )
                    {
                        let repetition_ctx = repetition_context(prepared_ref);
                        if let Some(repeat_definition) = self
                            .fu_mo_grid_5009_repeat_definition(&prepared_ref.drawn.card)
                        {
                            let repeat_card = super::RuntimeCard::from(repeat_definition);
                            self.execute_selected_card_effect_repetition(
                                actor_side,
                                &repetition_ctx,
                                &repeat_card,
                                effects_executed,
                                EffectInvocationKind::Repeated,
                            );
                        }
                    }
                    if self.active_mechanisms.has(super::ActiveMechanisms::FORMATION) {
                        self.clear_spirit_formation_echo_triggered(actor_side);
                    }
                    debug_assert!(self.effect_invocation_stack.is_empty());
                }
                CardPlayPhase::XianMo350Chain => {
                    let prepared_ref = prepared
                        .as_ref()
                        .expect("prepare phase must precede the 350xx chain");
                    if self.active_mechanisms.has(super::ActiveMechanisms::XIAN_MO) {
                        let chain_card = prepared_ref.drawn.card.definition().clone();
                        let repetition_ctx = repetition_context(prepared_ref);
                        if let Some(action_again) = self.apply_xian_mo_350xx_chain(
                            actor_side,
                            &chain_card,
                            prepared_ref.drawn.source_slot,
                            &repetition_ctx,
                            effects_executed,
                            &prepared_ref.drawn.card,
                        ) {
                            primary_card_action_again = action_again;
                        }
                        effects_executed += 1;
                    }
                }
                CardPlayPhase::FinishTransaction => {
                    let prepared = prepared.take().expect("prepare phase must precede finish");
                    // 流鸳双生伞 runs after the regular effect, formation echoes and 350xx
                    // chain. Repeat the effect once without paying or drawing again.
                    if self.actor(actor_side).identity.talents.contains(&280)
                        && self.consume_umbrella_activation(actor_side, &prepared.drawn.card)
                    {
                        self.execute_selected_card_effect_repetition(
                            actor_side,
                            &repetition_context(&prepared),
                            &prepared.drawn.card,
                            effects_executed,
                            EffectInvocationKind::Repeated,
                        );
                    }
                    return self.finish_card_transaction(
                        actor_side,
                        CompletedCardTransaction {
                            drawn: prepared.drawn,
                            was_slot_used: prepared.was_slot_used,
                            primary_card_action_again,
                            event_index: prepared.event_index,
                        },
                    );
                }
            }
        } }
        unreachable!("FinishTransaction is the terminal card-play phase")
    }

    fn consume_umbrella_activation(&mut self, side: PlayerSide, card: &CardDefinition) -> bool {
        let e = &mut self.actor_mut(side).elements;
        // A compound name consumes the first eligible element in the client's order.
        let (count, key, label) = if e.activated_wood >= 2 && card.name.contains("木灵") {
            (&mut e.activated_wood, "activatedWood", "木灵激活")
        } else if e.activated_fire >= 2 && card.name.contains("火灵") {
            (&mut e.activated_fire, "activatedFire", "火灵激活")
        } else if e.activated_earth >= 2 && card.name.contains("土灵") {
            (&mut e.activated_earth, "activatedEarth", "土灵激活")
        } else if e.activated_metal >= 2 && card.name.contains("金灵") {
            (&mut e.activated_metal, "activatedMetal", "金灵激活")
        } else if e.activated_water >= 2 && card.name.contains("水灵") {
            (&mut e.activated_water, "activatedWater", "水灵激活")
        } else {
            return false;
        };
        let before = *count;
        *count -= 1;
        self.record_counter_transition(side, "五行", key, label, before, before - 1);
        true
    }

    #[allow(clippy::if_same_then_else)]
    fn prepare_card_transaction(
        &mut self,
        actor_side: PlayerSide,
        skip_limit: i64,
    ) -> Option<PreparedCardTransaction> {
        #[cfg(feature = "perf-ceiling")]
        let _timer = crate::performance::Timer::new(8);
        self.actor_mut(actor_side).fate.rear_move_succeeded = false;
        let mut drawn = loop {
            let mut drawn = self.actor_mut(actor_side).draw_next_card(skip_limit)?;
            self.settle_xian_mo_skip_rewards(actor_side);
            if drawn.fate_398_skipped_fifth_grid
                && (self
                    .actor(actor_side)
                    .identity
                    .fate_strategies
                    .contains(&398))
                && self
                    .actor(actor_side)
                    .identity
                    .fate_strategy_temp_datas
                    .get("398")
                    .copied()
                    .unwrap_or(0)
                    == 0
                && self
                    .actor(actor_side)
                    .deck
                    .slots
                    .get(4)
                    .is_some_and(|slot| slot.card.name.contains("星弈"))
            {
                self.modify_actor_hp(actor_side, 5, false, false);
            }
            if self.should_skip_card_with_instant_shadow_strike(actor_side, &drawn) {
                while self.should_skip_card_with_instant_shadow_strike(actor_side, &drawn) {
                    self.trigger_skipped_opening_effects(actor_side, &drawn);
                    self.apply_instant_shadow_strike_skip(actor_side, &drawn);
                    match self.actor_mut(actor_side).shift_next_raw_card() {
                        Some(next) => drawn = next,
                        None => break,
                    }
                }
                if !drawn.fallback_basic_attack {
                    self.actor_mut(actor_side)
                        .deck
                        .queue
                        .insert(0, drawn.source_slot);
                }
                continue;
            }
            break drawn;
        };
        self.trigger_skipped_opening_effects(actor_side, &drawn);
        let physical_card = drawn.card.clone();
        let public_adjacent_beng_quan =
            self.dream_mirage_public_adjacent_beng_quan(actor_side, drawn.source_slot);
        let selected_card_is_beng_quan = public_adjacent_beng_quan
            || self.is_dream_mirage_intrinsic_beng_quan(actor_side, &drawn.card);
        let event_index = self.observation.events.len();

        let mut anima_cost = self.reduce_ronghui_rear_move_anima_cost(
            actor_side,
            &drawn.card,
            super::support::effective_anima_cost(
                &drawn.card,
                self.actor(actor_side),
                Some(drawn.source_slot),
            ),
        );
        let mut wood_spirit_hp_cost = 0;
        if anima_cost > 0
            && (self
                .actor(actor_side)
                .identity
                .fate_strategies
                .contains(&412))
            && drawn.card.name.contains("木灵")
        {
            wood_spirit_hp_cost = anima_cost * 2;
            anima_cost = 0;
        }
        if anima_cost > 0
            && (self.resonance_active(actor_side, 43, 0)
                || self.actor(actor_side).identity.xian_mo_strategies.contains(&23066))
            && drawn.card.name.contains("木灵")
        {
            wood_spirit_hp_cost = anima_cost * 3;
            anima_cost = 0;
        }
        if anima_cost > 0
            && self
                .actor(actor_side)
                .identity
                .xian_mo_strategies
                .contains(&31032)
            && drawn.card.name.contains("木灵")
        {
            wood_spirit_hp_cost = anima_cost * 2;
            anima_cost = 0;
        }
        let anima_before = self.actor(actor_side).core.anima;
        let anima_deficit = (anima_cost - anima_before).max(0);
        // 原版 CheckAnima：任一替代支付路径
        // （talent 153 灵涌不竭 / 冥想 / 剑气）成功覆盖缺口后，剩余灵气消耗
        // 被固定为检查时刻的灵气量（num = -battleTempData.anima）。此后结算
        // 途中新增的灵气（如灵龟迷踪步在 talent-153 生命支付触发时 +1 灵气）
        // 不再被本卡消耗吃掉。oracle 锚点：hf-32299000 3b1d40886e1b4004/
        // round-13 cp[5]（玄心斩魄 0 灵气 + talent 153 支付 → 原版 1 / 旧引擎 0）。
        // pa_8695360d cp[6]。
        let mut remaining_anima_cost = anima_cost;
        if anima_deficit > 0
            && self.try_pay_ling_yong_bu_jue_anima_shortage(actor_side, anima_deficit)
        {
            remaining_anima_cost = anima_before;
        } else if anima_deficit > 0
            && self.try_pay_meditation_anima_shortage(actor_side, anima_deficit)
        {
            remaining_anima_cost = anima_before;
        } else if anima_deficit > 0 && self.actor(actor_side).sword.sword_energy >= anima_deficit {
            self.actor_mut(actor_side).sword.sword_energy -= anima_deficit;
            remaining_anima_cost = anima_before;
        } else if anima_deficit > 0
            && self.actor(actor_side).astrology.zi_mang_xing_bao > 0
            && self.actor(actor_side).astrology.star_power > 0
        {
            let covered = anima_deficit.min(self.actor(actor_side).astrology.star_power);
            self.modify_star_power(actor_side, -covered);
            remaining_anima_cost -= covered;
        } else if anima_before < anima_cost {
            self.apply_anima_shortage_fallback(actor_side, &drawn.card);
            self.actor_mut(actor_side)
                .return_card_to_front(drawn.source_slot);
            return None;
        }
        // 紫芒星爆（buff 773）只要卡有灵气消耗且持有星力就把消耗转给星力。
        // 与灵气是否充足无关（原版 `num < 0` 即走星力支付，并非缺口分支）。
        // oracle 锚点：hf-32299000 pa_d605f7ed cp[11]-[12]
        // （五雷轰顶/星弈•断灵气不减、星力递减、星力流失转等量加攻）。
        // pa_0b24f26c cp[8]-[9]。
        if remaining_anima_cost > 0
            && self.actor(actor_side).astrology.zi_mang_xing_bao > 0
            && self.actor(actor_side).astrology.star_power > 0
        {
            let star_paid = remaining_anima_cost.min(self.actor(actor_side).astrology.star_power);
            self.modify_star_power(actor_side, -star_paid);
            remaining_anima_cost -= star_paid;
        }
        if remaining_anima_cost > self.actor(actor_side).core.anima {
            self.apply_anima_shortage_fallback(actor_side, &drawn.card);
            self.actor_mut(actor_side)
                .return_card_to_front(drawn.source_slot);
            return None;
        }
        let anima_payment = remaining_anima_cost.min(self.actor(actor_side).core.anima);
        if anima_payment > 0 {
            self.spend_anima_unchecked(actor_side, anima_payment);
        }
        self.clear_next_card_anima_cost_reduction(actor_side);

        let effective_hp_cost =
            super::support::effective_hp_cost(&drawn.card, self.actor(actor_side))
                + wood_spirit_hp_cost;
        let printed_hp_cost = drawn.card.hp_cost.unwrap_or(0).max(0);
        if effective_hp_cost > 0 {
            self.pay_card_hp_cost(actor_side, effective_hp_cost);
        }
        self.apply_after_hp_cost_hooks(
            actor_side,
            &drawn.card,
            printed_hp_cost,
            selected_card_is_beng_quan,
        );

        self.apply_synthetic_full_scope_replica_transform(actor_side, &mut drawn);
        self.apply_verified_xian_mo_normal_attack_copy(actor_side, &mut drawn);
        self.apply_verified_xian_mo_5013_transform(actor_side, &mut drawn);
        self.apply_verified_xian_mo_5014_transform(actor_side, &mut drawn);
        self.apply_ronghui_free_and_easy_tune_transform(actor_side, &mut drawn);
        self.apply_you_ming_xu_hun_quan_replacement(actor_side, &mut drawn);
        self.apply_ronghui_five_emperors_upgrade_transform(actor_side, &mut drawn);
        if self.actor(actor_side).fate.next_wood_upgrades > 0 && drawn.card.name.contains("木灵") {
            if let Some(upgraded) = super::original_config::upgrade_original_battle_deck_card(drawn.card.id) {
                self.actor_mut(actor_side).fate.next_wood_upgrades -= 1;
                if let Some(slot) = self.actor_mut(actor_side).deck.slots.get_mut(drawn.source_slot) {
                    slot.card = upgraded.clone().into();
                }
                drawn.card = upgraded.into();
            }
        }
        self.apply_generating_interaction_upgrade(actor_side, &mut drawn);
        self.apply_immortal_egg_yolk_zongzi_upgrade(actor_side, &mut drawn);
        // Execute：13003 检查在前，画龙检查在后。
        // 两条失败边都汇入画龙检查。13003 先升阶可使画龙检查失效
        // （oracle pa_35904983 3aba0f1d/round-08：原版首打出 4020027
        // 且保留画龙=1；旧顺序误耗画龙，t4 打不出 4010033）。
        // 狂剑升阶（，要求当前 rarity == 0）晚于两者：13003 先升阶后
        // 狂剑升阶不再触发（oracle 05f6470c：原版打出 1010102 且不扣血）。
        self.apply_verified_xian_mo_first_use_upgrade(actor_side, &mut drawn);
        let pre_paint_card_id = drawn.card.id;
        self.apply_paint_finishing_touch_upgrade(actor_side, &mut drawn);
        if drawn.card.id != pre_paint_card_id {
            self.record_detail_step(
                event_index,
                super::ReplayHookCategory::TemporaryUpgrade,
                actor_side,
                Some(drawn.source_slot),
                Some(&drawn.card),
            );
        }
        self.apply_verified_xian_mo_7110_upgrade(actor_side, &mut drawn);
        self.apply_upgrade_next_frenzy_sword(actor_side, &mut drawn);
        self.apply_verified_xian_mo_wuxing_mijuan_upgrade(actor_side, &mut drawn);
        // CardActionBase.Execute: temporary upgrade precedes both downgrade checks.
        self.apply_next_card_temporary_upgrade(actor_side, &mut drawn);
        self.apply_ronghui_alchemy_pot_transform(actor_side, &mut drawn);
        self.apply_verified_xian_mo_pending_downgrade(actor_side, &mut drawn);
        let transformed_was_used = self
            .actor(actor_side)
            .deck
            .slots
            .get(drawn.source_slot)
            .is_some_and(|slot_state| slot_state.used);
        self.require_card_effect_before_execution(
            actor_side,
            &drawn.card,
            drawn.source_slot,
            transformed_was_used,
            true,
        )?;
        self.consume_dream_mirage_next_card_exhaust(actor_side, drawn.source_slot, false);

        let was_slot_used = self
            .actor(actor_side)
            .deck
            .slots
            .get(drawn.source_slot)
            .is_some_and(|slot| slot.used);
        self.record_detail_step(
            event_index,
            super::ReplayHookCategory::SelectCost,
            actor_side,
            Some(drawn.source_slot),
            Some(&drawn.card),
        );
        Some(PreparedCardTransaction {
            drawn,
            physical_card,
            public_adjacent_beng_quan,
            was_slot_used,
            event_index,
        })
    }

    fn preflight_card_transaction(&mut self, actor_side: PlayerSide, skip_limit: i64) -> bool {
        let Some((card, source_slot, was_used_before_effect)) =
            self.preview_selected_card_for_resolution(actor_side, skip_limit)
        else {
            return true;
        };
        self.require_card_effect_before_execution(
            actor_side,
            &card,
            source_slot,
            was_used_before_effect,
            true,
        )
        .is_some()
    }

    fn finish_card_transaction(
        &mut self,
        actor_side: PlayerSide,
        transaction: CompletedCardTransaction,
    ) -> bool {
        #[cfg(feature = "perf-ceiling")]
        let _timer = crate::performance::Timer::new(11);
        let CompletedCardTransaction {
            drawn,
            was_slot_used,
            primary_card_action_again,
            event_index: card_completed_event_index,
        } = transaction;
        let card_type = drawn
            .card
            .card_type
            .as_ref()
            .map_or(0, |card_type| card_type.value);
        let marked_skipped_by_effect = self
            .actor(actor_side)
            .deck
            .slots
            .get(drawn.source_slot)
            .is_some_and(|slot| slot.skipped);
        let should_skip = !drawn.fallback_basic_attack
            && (card_type == super::CARD_TYPE_CONSUME || card_type == super::CARD_TYPE_SUSTAIN);
        let should_skip = should_skip || marked_skipped_by_effect;
        let jump_distance = self.actor(actor_side).turn.jump_to_previous_card.max(0);
        if OBSERVE && self.observation.mode.is_detailed() {
            let queue = self.actor(actor_side).detailed_queue();
            self.observation.card_completed_queue = Some((actor_side, queue));
        }
        if jump_distance > 0 {
            self.actor_mut(actor_side).complete_drawn_card_with_jump(
                &drawn,
                should_skip,
                jump_distance,
            );
        } else {
            self.actor_mut(actor_side)
                .complete_drawn_card(&drawn, should_skip);
        }
        if OBSERVE {
            self.completed_checkpoint_count += 1;
        }
        self.record_detail_step(
            card_completed_event_index,
            super::ReplayHookCategory::AfterCard,
            actor_side,
            Some(drawn.source_slot),
            Some(&drawn.card),
        );
        self.record_event(
            super::ReplayEventKind::CardCompleted,
            actor_side,
            Some(drawn.source_slot),
            Some(&drawn.card),
        );
        if jump_distance > 0 {
            self.actor_mut(actor_side).turn.jump_to_previous_card = 0;
        }
        if replay_trace_enabled() {
            eprintln!(
                "turn={} actor={:?} slot={} card={}({}) hp={}/{} delta={} anima={}/{} def={}/{} lostDef={}/{} sword={}/{} hex={}/{} star={}/{} internal={}/{} external={}/{} weak={}/{} flaw={}/{} atkBonus={}/{} drunken={}/{} quan={}/{} gun={}/{} yinFu={}/{}",
                self.actor_turn,
                actor_side,
                drawn.source_slot,
                drawn.card.name,
                super::support::normalized_base_id(&drawn.card),
                self.p1.core.hp,
                self.p2.core.hp,
                self.p1.core.hp - self.p2.core.hp,
                self.p1.core.anima,
                self.p2.core.anima,
                self.p1.core.defense,
                self.p2.core.defense,
                self.p1.turn.lost_defense_count,
                self.p2.turn.lost_defense_count,
                self.p1.sword.sword_intent,
                self.p2.sword.sword_intent,
                self.p1.astrology.hexagram,
                self.p2.astrology.hexagram,
                self.p1.astrology.star_power,
                self.p2.astrology.star_power,
                self.p1.status.internal_injury,
                self.p2.status.internal_injury,
                self.p1.status.external_injury,
                self.p2.status.external_injury,
                self.p1.status.weakness,
                self.p2.status.weakness,
                self.p1.status.flaw,
                self.p2.status.flaw,
                self.p1.core.attack_bonus,
                self.p2.core.attack_bonus,
                self.p1.status.drunken_fist_stance,
                self.p2.status.drunken_fist_stance,
                self.p1.beng.quan_stance,
                self.p2.beng.quan_stance,
                self.p1.beng.gun_stance,
                self.p2.beng.gun_stance,
                self.p1.status.yin_fu,
                self.p2.status.yin_fu,
            );
        }

        self.clear_rear_move_check(actor_side);

        if self.death_winner().is_some() {
            self.termination_cause = Some(super::ReplayTerminationCause::CardLethal);
            return false;
        }

        if OBSERVE {
            self.attribution_block = Some(super::TraceAttributionBlock::ActionAgain);
        }
        let continue_acting = self.consume_action_again(
            actor_side,
            &drawn.card,
            drawn.source_slot,
            was_slot_used,
            false,
            primary_card_action_again,
        );
        if continue_acting
            && self
                .actor(actor_side)
                .identity
                .xian_mo_strategies
                .contains(&7144)
        {
            self.gain_anima(actor_side, 1);
        }
        // BattleExecuter.cs:2477: the 31015 mark is written only on the
        // action-again leg (!flag3 cards break before reaching it).
        if continue_acting && self.resonance_active(actor_side, 7, 13) {
            self.actor_mut(actor_side).turn.ignore_defense_attacks += 1;
        }
        if continue_acting && self.is_xian_mo_effective(actor_side, 31015, 13) {
            self.actor_mut(super::support::opponent_side(actor_side))
                .fate
                .xian_mo_31015_pending += 1;
        }
        if OBSERVE {
            self.attribution_block = None;
        }
        if self.death_winner().is_some() {
            self.termination_cause = Some(super::ReplayTerminationCause::ActionAgainLethal);
        }
        self.record_detail_step(
            card_completed_event_index,
            super::ReplayHookCategory::ActionAgain,
            actor_side,
            Some(drawn.source_slot),
            Some(&drawn.card),
        );
        continue_acting
    }

    fn preview_selected_card_for_resolution(
        &mut self,
        actor_side: PlayerSide,
        skip_limit: i64,
    ) -> Option<(super::RuntimeCard, usize, bool)> {
        #[cfg(feature = "perf-ceiling")]
        let _timer = crate::performance::Timer::new(7);
        if let Some(source_slot) = self.actor(actor_side).peek_unskipped_next_slot(skip_limit) {
            let actor = self.actor(actor_side);
            let slot = &actor.deck.slots[source_slot];
            if !(actor.fate.instant_shadow_strike > 0 && slot.card.hp_cost.unwrap_or(0) > 0) {
                let peeked = (slot.card.clone(), source_slot, slot.used);
                #[cfg(debug_assertions)]
                {
                    let mut player = self.actor(actor_side).clone();
                    player.fate.rear_move_succeeded = false;
                    let drawn = player
                        .draw_next_card(skip_limit)
                        .expect("peeked slot implies a drawable card");
                    assert!(
                        drawn.skipped_slots.iter().copied().eq(
                            self.actor(actor_side).deck.queue.iter().copied().take_while(|&i| i != source_slot)
                        )
                            && drawn.skipped_opening_slots.is_empty()
                            && !drawn.fallback_basic_attack
                            && drawn.source_slot == peeked.1
                            && drawn.card == peeked.0
                            && player.deck.slots[drawn.source_slot].used == peeked.2,
                        "peek_unskipped_next_slot disagrees with draw_next_card"
                    );
                }
                #[cfg(feature = "perf-ceiling")]
                crate::performance::preview_path(0);
                return Some(peeked);
            }
        }
        #[cfg(feature = "perf-ceiling")]
        crate::performance::preview_path(1);
        let mut player = self.actor(actor_side).clone();
        player.fate.rear_move_succeeded = false;
        let drawn = player.draw_next_card(skip_limit)?;
        let shadow_strike_skip =
            player.fate.instant_shadow_strike > 0 && drawn.card.hp_cost.unwrap_or(0) > 0;
        let skipped_opening = drawn.skipped_opening_slots.iter().any(|&skipped_slot| {
            player
                .deck
                .slots
                .get(skipped_slot)
                .is_some_and(|slot| Self::card_triggers_opening(&slot.card))
        });
        if !shadow_strike_skip && !skipped_opening {
            let was_used_before_effect = player
                .deck
                .slots
                .get(drawn.source_slot)
                .is_some_and(|slot_state| slot_state.used);
            return Some((drawn.card, drawn.source_slot, was_used_before_effect));
        }
        drop(player);
        let events = std::mem::take(&mut self.observation.events);
        let detailed_events = std::mem::take(&mut self.observation.detailed_events);
        let detailed_steps = std::mem::take(&mut self.observation.detailed_steps);
        let mutation_receipts = std::mem::take(&mut self.observation.mutation_receipts);
        let decision_events = std::mem::take(&mut self.decision_events);
        #[cfg(feature = "perf-ceiling")]
        crate::performance::preview_path(2);
        let mut preview = self.clone();
        self.observation.events = events;
        self.observation.detailed_events = detailed_events;
        self.observation.detailed_steps = detailed_steps;
        self.observation.mutation_receipts = mutation_receipts;
        self.decision_events = decision_events;
        preview.observation.mode = super::ReplayObservationMode::None;
        preview.effect_invocation_stack.clear();
        preview.actor_mut(actor_side).fate.rear_move_succeeded = false;
        let skip_limit = preview.nameless_white_deer_skip_limit();
        let drawn = loop {
            let mut drawn = preview.actor_mut(actor_side).draw_next_card(skip_limit)?;
            if preview.should_skip_card_with_instant_shadow_strike(actor_side, &drawn) {
                while preview.should_skip_card_with_instant_shadow_strike(actor_side, &drawn) {
                    preview.trigger_skipped_opening_effects(actor_side, &drawn);
                    preview.apply_instant_shadow_strike_skip(actor_side, &drawn);
                    match preview.actor_mut(actor_side).shift_next_raw_card() {
                        Some(next) => drawn = next,
                        None => break,
                    }
                }
                if !drawn.fallback_basic_attack {
                    preview
                        .actor_mut(actor_side)
                        .deck
                        .queue
                        .insert(0, drawn.source_slot);
                }
                continue;
            }
            break drawn;
        };
        preview.trigger_skipped_opening_effects(actor_side, &drawn);
        let was_used_before_effect = preview
            .actor(actor_side)
            .deck
            .slots
            .get(drawn.source_slot)
            .is_some_and(|slot_state| slot_state.used);
        Some((drawn.card, drawn.source_slot, was_used_before_effect))
    }

    fn consume_repeat_source(
        &mut self,
        source: RepeatSource,
        actor_side: PlayerSide,
        card: &CardDefinition,
        public_adjacent_beng_quan: bool,
    ) -> bool {
        match source {
            RepeatSource::PlumZongzi => {
                if self.actor(actor_side).zongzi.plum_repeat > 0 {
                    self.actor_mut(actor_side).zongzi.plum_repeat -= 1;
                    true
                } else {
                    false
                }
            }
            RepeatSource::PlumBlossom => {
                if self.actor(actor_side).fate.plum_blossom_twice > 0 {
                    self.actor_mut(actor_side).fate.plum_blossom_twice -= 1;
                    true
                } else {
                    false
                }
            }
            RepeatSource::SecretSwordDoubleDragon => {
                self.consume_secret_sword_double_dragon_repetition(actor_side, card) > 0
            }
            RepeatSource::LeiShanErDu => {
                if self.actor(actor_side).astrology.lei_shan_er_du > 0 && card.name.contains('雷')
                {
                    self.actor_mut(actor_side).astrology.lei_shan_er_du -= 1;
                    true
                } else {
                    false
                }
            }
            RepeatSource::BengQuanDoubleShadow => {
                if self.actor(actor_side).beng.beng_quan_double_shadow > 0
                    && (public_adjacent_beng_quan
                        || self.is_dream_mirage_intrinsic_beng_quan(actor_side, card))
                {
                    if super::support::normalized_base_id(card) != 10_000_035 {
                        self.actor_mut(actor_side).beng.beng_quan_double_shadow -= 1;
                    }
                    true
                } else {
                    false
                }
            }
            RepeatSource::FuYunLianHuanBu => {
                if self.actor(actor_side).ronghui.fu_yun_lian_huan_bu > 0
                    && super::support::is_cloud_sword(self.actor(actor_side), card)
                {
                    self.actor_mut(actor_side).ronghui.fu_yun_lian_huan_bu -= 1;
                    true
                } else {
                    false
                }
            }
            RepeatSource::DreamMirageFireEarth => {
                self.consume_dream_mirage_repeat_fire_or_earth(actor_side, card)
            }
        }
    }

    pub(super) fn execute_selected_card_effect_repetition(
        &mut self,
        actor_side: PlayerSide,
        ctx: &EffectRepetitionContext,
        effect_card: &super::RuntimeCard,
        repetition: i64,
        invocation_kind: EffectInvocationKind,
    ) -> bool {
        let was_used_for_effect = ctx.was_slot_used || repetition > 0;
        if self
            .require_card_effect_before_execution(
                actor_side,
                effect_card,
                ctx.source_slot,
                was_used_for_effect,
                invocation_kind == EffectInvocationKind::Played,
            )
            .is_none()
        {
            return false;
        }
        if invocation_kind == EffectInvocationKind::Repeated && !ctx.was_slot_used {
            let def = effect_card.definition();
            self.actor_mut(actor_side)
                .chance
                .repeated_settle_plays
                .push((
                    super::support::normalized_base_id(def),
                    super::support::card_rarity(def),
                ));
        }
        let public_beng_for_effect = repetition == 0 && ctx.public_adjacent_beng_quan;
        let cloud_chain_before_effect = has_cloud_chain(self.actor(actor_side));
        let effective_is_beng_quan = public_beng_for_effect
            || (self.active_mechanisms.has(super::ActiveMechanisms::MIRAGE)
                && self.is_dream_mirage_intrinsic_beng_quan(actor_side, effect_card));
        let mut card_action_again = false;
        static_phases! { phase in CARD_EFFECT_PHASES [0, 1, 2, 3, 4, 5, 6] {
            match phase {
                CardEffectPhase::OpenInvocation => {
                    self.begin_effect_invocation_shared(
                        actor_side,
                        ctx.origin_card,
                        effect_card,
                        ctx.physical_card,
                        ctx.source_slot,
                        ctx.source_slot,
                        invocation_kind,
                        effective_is_beng_quan,
                    );
                }
                CardEffectPhase::PlayCardEntry => {
                    self.apply_before_execute_effect_hooks(
                        actor_side,
                        effect_card,
                        ctx.source_slot,
                        false,
                    );
                    self.set_active_effect_phase(EffectInvocationPhase::Body);
                }
                CardEffectPhase::PreBodyHooks => {
                    if self.active_mechanisms.has(super::ActiveMechanisms::MIRAGE) {
                        self.apply_dream_mirage_before_effect_hooks(actor_side, effect_card);
                    }
                    self.observation.current_card_event_index =
                        Some(ctx.card_completed_event_index);
                    self.observation.current_attack_segment_index = 0;
                }
                CardEffectPhase::Body => {
                    if !self.apply_card_effect_body(
                        actor_side,
                        effect_card,
                        ctx.source_slot,
                        was_used_for_effect,
                    ) {
                        self.close_card_effect_repetition(actor_side, invocation_kind);
                        return false;
                    }
                    // 鼠之力 uses the generic anima/defense effect. Count each
                    // completed invocation before a temporary slot is restored.
                    if super::support::normalized_base_id(effect_card.definition()) == 432 {
                        self.actor_mut(actor_side).chance.card_rewards.realm_draws +=
                            super::flow_card_effect::param0(effect_card.definition());
                    }
                }
                CardEffectPhase::ActionAgain => {
                    card_action_again = self.resolve_card_action_again(
                        actor_side,
                        effect_card,
                        ctx.source_slot,
                        was_used_for_effect,
                        cloud_chain_before_effect,
                    );
                    self.record_detail_step(
                        ctx.card_completed_event_index,
                        super::ReplayHookCategory::MainEffect,
                        actor_side,
                        Some(ctx.source_slot),
                        Some(effect_card),
                    );
                }
                CardEffectPhase::AfterCardHooks => {
                    self.apply_regular_after_card_effect_hooks(
                        actor_side,
                        effect_card,
                        ctx.source_slot,
                        false,
                    );
                    self.set_active_effect_phase(EffectInvocationPhase::Settlement);
                    self.complete_card_effect_repetition(actor_side, effect_card, ctx.source_slot);
                }
                CardEffectPhase::CloseInvocation => {
                    self.close_card_effect_repetition(actor_side, invocation_kind);
                }
            }
        } }
        card_action_again
    }

    fn close_card_effect_repetition(&mut self, actor_side: PlayerSide, kind: EffectInvocationKind) {
        self.observation.current_card_event_index = None;
        self.set_active_effect_after_action(false);
        self.clear_rear_move_check(actor_side);
        self.end_effect_invocation(actor_side, kind);
    }

    fn complete_card_effect_repetition(
        &mut self,
        actor_side: PlayerSide,
        card: &CardDefinition,
        slot: usize,
    ) {
        self.apply_card_completed_hooks(actor_side, card, slot);
        if card.hp_cost.unwrap_or(0) > 0 {
            self.actor_mut(actor_side).turn.hp_cost_cards_used += 1;
        }
        self.settle_sword_intent_after_card_effect(actor_side);
        if let Some(slot_state) = self.actor_mut(actor_side).deck.slots.get_mut(slot) {
            slot_state.used = true;
        }
        self.record_last_element(actor_side, card);
        if card
            .card_type
            .as_ref()
            .map_or(0, |card_type| card_type.value)
            == super::CARD_TYPE_SUSTAIN
        {
            self.actor_mut(actor_side)
                .formations
                .array_echo_persistent_card += 1;
        }
        let used_before = self.actor(actor_side).turn.used_card_count;
        self.actor_mut(actor_side).turn.used_card_count += 1;
        let used_after = self.actor(actor_side).turn.used_card_count;
        self.record_counter_transition(
            actor_side,
            "回合",
            "usedCardCount",
            "已用牌数",
            used_before,
            used_after,
        );
    }

    fn pay_card_hp_cost(&mut self, actor_side: PlayerSide, hp_cost: i64) {
        if self.actor(actor_side).identity.talents.contains(&174) {
            self.modify_actor_max_hp(actor_side, -hp_cost);
            if self.resonance_active(actor_side, 54, 0) {
                self.modify_actor_max_hp(super::support::opponent_side(actor_side), -hp_cost);
            }
            return;
        }
        self.modify_actor_hp(actor_side, -hp_cost, true, true);
    }

    fn apply_generating_interaction_upgrade(
        &mut self,
        actor_side: PlayerSide,
        drawn: &mut super::DrawnCard,
    ) {
        if self.actor(actor_side).fate.generating_interaction_upgrade <= 0 {
            return;
        }
        let Some(current_element) = super::support::element_from_card(&drawn.card) else {
            return;
        };
        let Some(previous_element) = self.actor(actor_side).elements.last_element else {
            return;
        };
        if !super::support::is_element_generated_by(
            previous_element,
            current_element,
            self.actor(actor_side).identity.talents.contains(&137),
        ) {
            return;
        }
        let Some(upgraded) =
            super::original_config::upgrade_original_battle_deck_card(drawn.card.id)
        else {
            return;
        };
        self.actor_mut(actor_side)
            .fate
            .generating_interaction_upgrade -= 1;
        if let Some(slot) = self
            .actor_mut(actor_side)
            .deck
            .slots
            .get_mut(drawn.source_slot)
        {
            slot.card = upgraded.clone().into();
        }
        drawn.card = upgraded.into();
    }

    fn apply_paint_finishing_touch_upgrade(
        &mut self,
        actor_side: PlayerSide,
        drawn: &mut super::DrawnCard,
    ) {
        if self.actor(actor_side).fate.paint_finishing_touch <= 0 {
            return;
        }
        let Some(upgraded) =
            super::original_config::upgrade_original_battle_deck_card(drawn.card.id)
        else {
            return;
        };
        self.modify_paint_finishing_touch(actor_side, -1);
        if let Some(slot) = self
            .actor_mut(actor_side)
            .deck
            .slots
            .get_mut(drawn.source_slot)
        {
            slot.card = upgraded.clone().into();
        }
        drawn.card = upgraded.into();
    }

    // / CardActionBase-1193（Execute 状态机 ）。执行顺序在画龙点睛
    // / 与升级下张云剑之后、化生壶 LianYaoHu之前——
    // / 源码行号相邻的幽冥虚魂圈不代表执行相邻。消耗一层 ShengJiXiaCiKuangJian（671）。
    // / 扣固定生命后把当前这张 rarity=0 的狂剑升一阶；原版 会回写
    // / cardActionBase.cardConfig，所以升阶对**本次出牌**立即生效。rarity 读的是
    // / 画龙点睛回写之后的配置：已被画龙升阶（rarity≥1）的狂剑不再触发
    // / （oracle：hf-latest-33331000 pa_b895dd98）。
    fn apply_upgrade_next_frenzy_sword(
        &mut self,
        actor_side: PlayerSide,
        drawn: &mut super::DrawnCard,
    ) {
        if self.actor(actor_side).sword.upgrade_next_frenzy_sword <= 0
            || drawn.card.rarity.unwrap_or(0) != 0
            || !super::original_config::can_upgrade_original_battle_deck_card(drawn.card.id)
            || !super::support::is_frenzy_sword(self.actor(actor_side), &drawn.card)
        {
            return;
        }
        let hp_cost = super::original_config::original_card_definition(1_030_076)
            .map(|config| super::support::other_param(&config, 2).max(0))
            .unwrap_or(0);
        if self.actor(actor_side).core.hp <= hp_cost {
            return;
        }
        let Some(upgraded) =
            super::original_config::upgrade_original_battle_deck_card(drawn.card.id)
        else {
            return;
        };
        self.actor_mut(actor_side).sword.upgrade_next_frenzy_sword -= 1;
        self.modify_actor_hp(actor_side, -hp_cost, false, false);
        if let Some(slot) = self
            .actor_mut(actor_side)
            .deck
            .slots
            .get_mut(drawn.source_slot)
        {
            slot.card = upgraded.clone().into();
        }
        drawn.card = upgraded.into();
    }

    // / Card_486 魔剑•须臾 后招发放的 XiaZhangPaiLinShiShengJi：下一张可升级
    // / 牌执行前先升级并扣 1 层（原版 CardActionBase.Execute IL_2d30 段）。
    fn apply_next_card_temporary_upgrade(
        &mut self,
        actor_side: PlayerSide,
        drawn: &mut super::DrawnCard,
    ) {
        if self.actor(actor_side).fate.next_card_temporary_upgrade <= 0 {
            return;
        }
        let Some(upgraded) =
            super::original_config::upgrade_original_battle_deck_card(drawn.card.id)
        else {
            return;
        };
        self.actor_mut(actor_side).fate.next_card_temporary_upgrade -= 1;
        if let Some(slot) = self
            .actor_mut(actor_side)
            .deck
            .slots
            .get_mut(drawn.source_slot)
        {
            slot.card = upgraded.clone().into();
        }
        drawn.card = upgraded.into();
    }

    fn apply_immortal_egg_yolk_zongzi_upgrade(
        &mut self,
        actor_side: PlayerSide,
        drawn: &mut super::DrawnCard,
    ) {
        if self.actor(actor_side).hp_mutation.immortal_egg_yolk_zongzi <= 0 {
            return;
        }
        self.actor_mut(actor_side)
            .hp_mutation
            .immortal_egg_yolk_zongzi -= 1;
        let upgraded = super::original_config::upgrade_original_battle_deck_card(drawn.card.id);
        let Some(upgraded) = upgraded else {
            self.actor_mut(actor_side).hp_mutation.appetite += 2;
            return;
        };
        if let Some(slot) = self
            .actor_mut(actor_side)
            .deck
            .slots
            .get_mut(drawn.source_slot)
        {
            slot.card = upgraded.clone().into();
        }
        drawn.card = upgraded.into();
    }

    fn settle_xian_mo_skip_rewards(&mut self, actor_side: PlayerSide) {
        if !self.actor(actor_side).fate.skip_hp_deltas.is_empty() {
            for delta in std::mem::take(&mut self.actor_mut(actor_side).fate.skip_hp_deltas) {
                self.gain_anima(actor_side, 1);
                self.modify_actor_max_hp(actor_side, delta);
                self.modify_actor_hp(actor_side, delta, false, false);
            }
        }
    }

    fn nameless_white_deer_skip_limit(&self) -> i64 {
        self.p1
            .deck
            .slots
            .iter()
            .chain(self.p2.deck.slots.iter())
            .filter(|slot| super::support::normalized_base_id(&slot.card) == 99_000_214)
            .map(|slot| super::support::other_param(&slot.card, 0).max(0))
            .max()
            .unwrap_or(0)
    }
}
