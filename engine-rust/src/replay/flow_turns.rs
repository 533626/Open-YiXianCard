use super::flow::{TurnEndPhase, TurnStartPhase, TURN_END_PHASES, TURN_START_PHASES};
use super::support::opponent_side;
use super::ReplayState;
use crate::model::PlayerSide;

const MAX_ACTIONS_PER_TURN: usize = 64;

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    pub(super) fn execute_actor_turn(&mut self) {
        self.actor_turn += 1;
        let actor_side = self.current_actor;
        let raw_turn_start_event_index = if OBSERVE && self.observation.mode.is_parity() {
            None
        } else {
            self.record_event(super::ReplayEventKind::TurnStart, actor_side, None, None);
            Some(self.observation.events.len().saturating_sub(1))
        };
        self.apply_turn_start_phases(actor_side);
        if OBSERVE {
            self.completed_checkpoint_count += 1;
        }
        if OBSERVE && self.observation.mode.is_parity() {
            self.record_event(super::ReplayEventKind::TurnStart, actor_side, None, None);
        }
        self.record_detail_step(
            raw_turn_start_event_index
                .unwrap_or_else(|| self.observation.events.len().saturating_sub(1)),
            super::ReplayHookCategory::TurnStart,
            actor_side,
            None,
            None,
        );

        if self.death_winner().is_some() {
            self.termination_cause = Some(super::ReplayTerminationCause::TurnStartLethal);
            return;
        }

        if self.actor(actor_side).status.cannot_act > 0 {
            self.actor_mut(actor_side).status.cannot_act -= 1;
            if self.resonance_active(opponent_side(actor_side), 28, 10) {
                self.add_actor_negative_status(actor_side, 100, 1);
            }
        } else {
            let mut continue_acting = true;
            let mut actions_this_turn: usize = 0;
            while continue_acting {
                continue_acting = self.execute_card_transaction(actor_side);
                actions_this_turn += 1;
                if self.death_winner().is_some() || self.evaluation_error.is_some() {
                    break;
                }
                if continue_acting && actions_this_turn >= MAX_ACTIONS_PER_TURN {
                    if self.synthetic_decision_fallback_seed.is_some() {
                        break;
                    }
                    self.evaluation_error = Some(super::BattleError::Invariant {
                        message: format!(
                            "exceeded max actions per turn ({MAX_ACTIONS_PER_TURN}) at actor_turn={}",
                            self.actor_turn
                        ),
                    });
                    break;
                }
            }
        }
        if self.evaluation_error.is_some() {
            return;
        }
        let completed_turn = self.death_winner().is_none();
        if !completed_turn && self.termination_cause.is_none() {
            self.termination_cause = Some(super::ReplayTerminationCause::CardLethal);
        }
        if completed_turn {
            self.apply_turn_end_phases(actor_side);
            if OBSERVE {
                self.completed_checkpoint_count += 1;
            }
        }
        if completed_turn || !(OBSERVE && self.observation.mode.is_parity()) {
            self.record_event(super::ReplayEventKind::TurnEnd, actor_side, None, None);
        }
        if completed_turn {
            self.record_detail_step(
                self.observation.events.len().saturating_sub(1),
                super::ReplayHookCategory::TurnEnd,
                actor_side,
                None,
                None,
            );
        }
        if completed_turn && self.death_winner().is_some() {
            self.termination_cause = Some(super::ReplayTerminationCause::TurnEndLethal);
        }
    }

    pub(super) fn apply_turn_start_phases(&mut self, actor_side: PlayerSide) {
        #[cfg(feature = "perf-ceiling")]
        let _timer = crate::performance::Timer::new(5);
        self.refresh_active_mechanisms();
        if OBSERVE {
            self.attribution_block = Some(super::TraceAttributionBlock::TurnStart);
        }
        self.actor_mut(actor_side).turn.own_turn_count += 1;
        self.record_diagnostic(actor_side, |d| {
            d.own_turn = true;
            d.defense_decay = 0;
            d.momentum_agility_trigger = false;
        });
        let mut water_month_sword_formation = 0;
        static_phases! { phase in TURN_START_PHASES [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26] {
            match phase {
                TurnStartPhase::ResetActionAgain => {
                    let before = self.actor(actor_side).turn.action_again_count;
                    self.actor_mut(actor_side).turn.action_again_count = 0;
                    self.record_counter_transition(
                        actor_side,
                        "回合",
                        "actionAgainCount",
                        "再次行动次数",
                        before,
                        0,
                    );
                }
                TurnStartPhase::ClearTurnHpGainedLedgers => {
                    self.clear_turn_hp_gained_ledgers(actor_side);
                    self.actor_mut(actor_side).fate.xian_mo_31023_triggered = 0;
                }
                TurnStartPhase::MirageRonghuiTurnStart => {
                    if self.active_mechanisms.has(super::ActiveMechanisms::MIRAGE | super::ActiveMechanisms::RONGHUI) {
                        self.apply_mirage_ronghui_turn_start(actor_side);
                    }
                }
                TurnStartPhase::RonghuiTurnStart => {
                    if self.active_mechanisms.has(super::ActiveMechanisms::RONGHUI) {
                        self.apply_ronghui_turn_start(actor_side);
                    }
                }
                TurnStartPhase::DreamMirageDurationTicks => {
                    if self.active_mechanisms.has(super::ActiveMechanisms::MIRAGE) {
                        self.apply_dream_mirage_turn_start_duration_ticks(actor_side);
                    }
                }
                TurnStartPhase::ResetTurnStartFlags => {
                    self.actor_mut(actor_side).turn.current_turn_ignore_defense = 0;
                    self.actor_mut(actor_side).astrology.pending_anima_hexagram = false;
                    self.clear_temporary_guard_at_turn_start(actor_side);
                    self.actor_mut(actor_side)
                        .beng
                        .momentum_gain_agility_triggered = 0;
                }
                TurnStartPhase::MarkSpiritTurtleFootwork => {
                    let opponent = opponent_side(actor_side);
                    if self.actor(opponent).turn.spirit_turtle_footwork > 0 {
                        self.actor_mut(opponent)
                            .turn
                            .spirit_turtle_footwork_triggered = 1;
                    }
                    water_month_sword_formation =
                        self.actor(actor_side).sword.water_month_sword_formation;
                }
                TurnStartPhase::BuffDurationTicks => {
                    self.apply_turn_start_buff_decrements(actor_side);
                }
                TurnStartPhase::ResetFateTurnFlags => {
                    // BattleCharacter-3961：回合开始 ChaiZhao 只减 1。
                    // 崩拳•双影重复执行拆招叠到 2 层时会多留一回合
                    // （oracle pa_f67bc450）。
                    let dismantle_before = self.actor(actor_side).fate.dismantle_move;
                    self.actor_mut(actor_side).fate.dismantle_move = (dismantle_before - 1).max(0);
                    self.record_counter_transition(
                        actor_side,
                        "仙命",
                        "dismantleMove",
                        "拆招",
                        dismantle_before,
                        self.actor(actor_side).fate.dismantle_move,
                    );
                    if self.actor(actor_side).fate.xian_mo_30025_chai_zhao > 0 {
                        self.actor_mut(actor_side).fate.xian_mo_30025_chai_zhao -= 1;
                    }
                    self.actor_mut(actor_side).fate.chan_xin_ju_ling_triggered = 0;
                    self.actor_mut(actor_side).fate.hot_blood_to_qi_triggered = 0;
                    self.actor_mut(actor_side)
                        .fate
                        .five_elements_gathering_triggered = 0;
                    self.actor_mut(actor_side).turn.turn_attack_segments = 0;
                }
                TurnStartPhase::VermilionBirdTearGuard => {
                    let has_effective_7064 = self
                        .actor(actor_side)
                        .identity
                        .xian_mo_strategies
                        .contains(&7064)
                        && match self.battle_round {
                            Some(round) => round >= 13,
                            None => true,
                        };
                    let has_344 = self
                        .actor(actor_side)
                        .identity
                        .fate_strategies
                        .contains(&344);
                    if self.actor(actor_side).fate.vermilion_bird_tear > 0
                        && self.actor(actor_side).core.hp <= 20
                        && (has_344 || has_effective_7064)
                    {
                        self.actor_mut(actor_side).fate.vermilion_bird_tear = 0;
                        self.gain_guard(actor_side, 1);
                    }
                    // BattleCharacter.cs:3946-3956 (build 27644787): 33007 and 31005
                    // run immediately after 7064 (and after TempHuTi clearing at :3928).
                    if self.actor(actor_side).turn.own_turn_count == 3
                        && self
                            .actor(actor_side)
                            .identity
                            .xian_mo_strategies
                            .contains(&33007)
                        && self.is_xian_mo_switch_active(actor_side, 33007)
                    {
                        self.modify_actor_hp(actor_side, -12, false, false);
                        self.gain_temporary_guard(actor_side, 2);
                    }
                    if self.is_xian_mo_effective(actor_side, 31005, 8) {
                        self.actor_mut(actor_side).turn.ignore_defense_attacks += 1;
                    }
                    let core = &self.actor(actor_side).core;
                    let heal = core.max_hp / 4;
                    if core.hp * 2 < core.max_hp && self.take_resonance_once(actor_side, 72, 13) {
                        self.modify_actor_hp(actor_side, heal, false, false);
                    }
                }
                TurnStartPhase::DefenseDecay => {
                    let keep_defense = self.actor(actor_side).identity.talent_resonance_id == Some(6)
                        && self.actor(actor_side).core.defense <= 10;
                    if water_month_sword_formation <= 0 && !keep_defense {
                        // BattleCharacter.cs OnTurnStarted: 衰减走 ModifyDef(-num3)
                        // （合八荒在内退款），随后按毛衰减值 num3 回血，不按退款后净值。
                        let defense_lost = if self.actor(actor_side).chance.di_xuan_gui > 0 {
                            self.decay_actor_defense_percent(actor_side, 20)
                        } else {
                            self.decay_actor_defense(actor_side)
                        };
                        self.apply_dream_mirage_defense_decay_healing(actor_side, defense_lost);
                    }
                }
                TurnStartPhase::TideWaterMomentum => {
                    let tide = self.actor(actor_side).fate.tide.max(0);
                    if tide > 0 {
                        self.gain_water_momentum(actor_side, tide);
                    }
                }
                TurnStartPhase::InfiniteHexagramPlate => {
                    if self.active_mechanisms.has(super::ActiveMechanisms::MIRAGE | super::ActiveMechanisms::RONGHUI) {
                        self.apply_mirage_infinity_plate_at_turn_start(actor_side);
                    }
                    if self.actor(actor_side).astrology.infinite_hexagram_plate > 0 {
                        self.gain_hexagram(
                            actor_side,
                            self.actor(actor_side).astrology.infinite_hexagram_plate,
                        );
                    }
                }
                TurnStartPhase::SecretSwordMindset => {
                    self.apply_secret_sword_mindset_at_turn_start(actor_side);
                }
                TurnStartPhase::TurnStartTuneEffects => {
                    self.apply_turn_start_tune_effects(actor_side);
                }
                TurnStartPhase::WoodSpiritAllGrowth => {
                    self.apply_turn_start_wood_spirit_all_growth(actor_side);
                }
                TurnStartPhase::MysticHeartRecovery => {
                    let mystic_heart = self
                        .actor(actor_side)
                        .fate
                        .mystic_heart_enter_profound
                        .max(0);
                    if mystic_heart > 0 {
                        self.add_actor_negative_status(actor_side, 100, mystic_heart);
                        let recovery_before = self.actor(actor_side).status.recovery;
                        self.actor_mut(actor_side).status.recovery += mystic_heart;
                        self.record_counter_transition(
                            actor_side,
                            "状态",
                            "recovery",
                            "恢复",
                            recovery_before,
                            self.actor(actor_side).status.recovery,
                        );
                    }
                }
                TurnStartPhase::TurnStartHealing => {
                    let recovery = self.actor(actor_side).status.recovery.max(0);
                    if recovery > 0 {
                        let multiplier = if self
                            .actor(actor_side)
                            .fate
                            .resonance_mystic_heart_enter_profound
                            > 0
                        {
                            2
                        } else {
                            1
                        };
                        self.modify_actor_hp(actor_side, recovery * multiplier, false, false);
                    }
                    self.apply_mirage_ronghui_double_hp_at_turn_start(actor_side);
                }
                TurnStartPhase::DreamGreatReturnPill => {
                    self.apply_dream_great_return_pill_at_turn_start(actor_side);
                }
                TurnStartPhase::TurnStartChanceHooks => {
                    // 原版 OnTurnStarted：吞天赤眼兽吸血在内伤 tick
                    // 之前。满血开局时吸血被 maxHp 封顶浪费，再被内伤
                    // 扣血。
                    // oracle 锚点：pa_33b6512e cp[10] p1.hp 66 vs 68。
                    self.apply_turn_start_chance_hooks(actor_side);
                }
                TurnStartPhase::NextTurnDefense => {
                    // 原版 OnTurnStarted：“下回合加防”到 才兑现，晚于
                    // 断肠曲与吞天赤眼兽等回合开始效果。
                    // 该顺序使断肠曲新增负面状态触发的伤害不会提前消耗这批防。
                    // oracle 锚点：pa_eff05f76 cp13 p2 hp/def
                    // 42/15。
                    let next_turn_defense = self.actor(actor_side).turn.next_turn_defense;
                    if next_turn_defense > 0 {
                        self.gain_defense(actor_side, next_turn_defense);
                        let before = self.actor(actor_side).turn.next_turn_defense;
                        self.actor_mut(actor_side).turn.next_turn_defense = 0;
                        self.record_counter_transition(
                            actor_side,
                            "回合",
                            "nextTurnDefense",
                            "下回合加防",
                            before,
                            0,
                        );
                    }
                }
                TurnStartPhase::InternalInjuryTick => {
                    if self.actor(actor_side).identity.xian_mo_strategies.contains(&3012) {
                        match self.battle_round {
                            Some(round) => {
                                self.gain_defense(actor_side, if round >= 13 { 4 } else { 2 });
                            }
                            None => {
                                self.missing_card_effect(
                                    0,
                                    0,
                                    "xianMo strategy 3012 missing original round",
                                );
                            }
                        }
                    }
                    let internal_injury_trigger_count =
                        self.consume_internal_injury_trigger_count(actor_side);
                    let internal_injury = self.actor(actor_side).status.internal_injury.max(0);
                    if internal_injury > 0 {
                        let multiplier = if self
                            .actor(actor_side)
                            .fate
                            .resonance_mystic_heart_enter_profound
                            > 0
                        {
                            2
                        } else {
                            1
                        };
                        let mut injury_damage = internal_injury * multiplier;
                        if self.resonance_active(actor_side, 136, 6)
                            && self.actor(actor_side).identity.talents.contains(&206)
                            && self.actor(actor_side).beng.quan_stance > 0
                        {
                            injury_damage -= injury_damage / 2;
                        }
                        for _ in 0..internal_injury_trigger_count {
                            self.modify_actor_hp(
                                actor_side,
                                -injury_damage,
                                false,
                                false,
                            );
                        }
                        if self.battle_round.unwrap_or_default() >= 10
                            && self.actor(actor_side).identity.talent_resonance_id == Some(83)
                        {
                            let resonance_healing = (internal_injury * multiplier).clamp(0, 2);
                            if resonance_healing > 0 {
                                self.modify_actor_hp(
                                    actor_side,
                                    resonance_healing,
                                    false,
                                    false,
                                );
                            }
                        }
                        self.clear_transient_internal_injury(actor_side);
                    }
                }
                TurnStartPhase::SpiritGatheringFormation => {
                    if self.active_mechanisms.has(super::ActiveMechanisms::FORMATION) {
                        self.apply_turn_start_spirit_gathering_formation(actor_side);
                    }
                }
                TurnStartPhase::PostInjuryFormations => {
                    if self.active_mechanisms.has(super::ActiveMechanisms::FORMATION) {
                        self.apply_turn_start_post_injury_formations(actor_side);
                    }
                }
                TurnStartPhase::SpiritGatheringAnima => {
                    if self.active_mechanisms.has(super::ActiveMechanisms::FATE_STRATEGY) {
                        let spirit_gathering =
                            self.actor(actor_side).fate.spirit_gathering_mindset.max(0);
                        if spirit_gathering > 0 {
                            let mut anima_gain = spirit_gathering / 2;
                            if spirit_gathering % 2 == 1 {
                                if self.actor(actor_side).fate.half_anima > 0 {
                                    anima_gain += 1;
                                    self.actor_mut(actor_side).fate.half_anima -= 1;
                                } else {
                                    self.actor_mut(actor_side).fate.half_anima = 1;
                                }
                            }
                            if anima_gain > 0 {
                                self.gain_anima(actor_side, anima_gain);
                            }
                        }
                    }
                }
                TurnStartPhase::DreamMirageTurnStartLate => {
                    if self.active_mechanisms.has(super::ActiveMechanisms::MIRAGE) {
                        self.apply_dream_mirage_turn_start_late(actor_side);
                    }
                }
                TurnStartPhase::SpiritDrain => {
                    if self.active_mechanisms.has(super::ActiveMechanisms::CHANCE) {
                        let opponent = opponent_side(actor_side);
                        let drain = self.actor(actor_side).chance.shi_xu_ling_shou.max(0)
                            .min(self.actor(opponent).core.anima.max(0));
                        if drain > 0 {
                            self.reduce_anima_unchecked(opponent, drain);
                            self.gain_anima(actor_side, drain);
                        }
                    }
                }
            }
        } }
        // BattleCharacter.cs:4818-4832 (build 27644787): 31029 (turn 1 anima >= 5)
        // and 31024 (below 50% HP heals (anima + hexagram) * 4) run late in OnTurnStarted.
        if self.actor(actor_side).turn.own_turn_count == 1
            && self.is_xian_mo_effective(actor_side, 31029, 11)
            && self.actor(actor_side).core.anima >= 5
        {
            for element in [
                super::Element::Metal,
                super::Element::Wood,
                super::Element::Water,
                super::Element::Fire,
                super::Element::Earth,
            ] {
                self.add_direct_element_activation(actor_side, element);
            }
        }
        if self.actor(actor_side).fate.xian_mo_31024_triggered == 0
            && self.is_xian_mo_effective(actor_side, 31024, 8)
        {
            let (hp, max_hp, anima, hexagram) = {
                let actor = self.actor(actor_side);
                (
                    actor.core.hp,
                    actor.core.max_hp,
                    actor.core.anima.max(0),
                    actor.astrology.hexagram.max(0),
                )
            };
            if hp * 2 < max_hp {
                self.actor_mut(actor_side).fate.xian_mo_31024_triggered = 1;
                let heal = (anima + hexagram) * 4;
                if heal > 0 {
                    self.modify_actor_hp(actor_side, heal, false, false);
                }
            }
        }
        if OBSERVE {
            self.attribution_block = None;
        }
    }

    pub(super) fn apply_turn_end_phases(&mut self, actor_side: PlayerSide) {
        #[cfg(feature = "perf-ceiling")]
        let _timer = crate::performance::Timer::new(6);
        self.refresh_active_mechanisms();
        if OBSERVE {
            self.attribution_block = Some(super::TraceAttributionBlock::TurnEnd);
        }
        let mut decayed = super::player::TurnEndStatusDecay::default();
        static_phases! { phase in TURN_END_PHASES [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24] {
            match phase {
                TurnEndPhase::XianMo31041 => {
                    if self.is_xian_mo_effective(actor_side, 31041, 8) {
                        let debuff_count = self.negative_status_stack_count(actor_side);
                        if debuff_count > 0 {
                            let draws = debuff_count.min(2);
                            let mut removed = 0i64;
                            let mut anima_gain = 0i64;
                            for _ in 0..draws {
                                let next = if self.decision_tape.is_empty()
                                    && self.synthetic_seed_for(actor_side).is_some()
                                {
                                    let options = self.negative_status_types_present(actor_side);
                                    self.consume_required_decision_or_synthetic(
                                        actor_side,
                                        31041,
                                        options,
                                        |state, ids| {
                                            Some(
                                                state
                                                    .synthetic_pick(actor_side, 31041, ids)
                                                    .unwrap_or(-1),
                                            )
                                        },
                                    )
                                    .unwrap_or(-1)
                                } else {
                                    self.consume_card_param(actor_side)
                                };
                                if next == -1 {
                                    break;
                                }
                                self.remove_actor_negative_status(actor_side, next, 1);
                                removed += 1;
                                if next == 367 {
                                    anima_gain += 1;
                                }
                            }
                            if removed > 0 {
                                self.modify_momentum_limit(actor_side, removed);
                                if anima_gain > 0 {
                                    self.gain_anima(actor_side, anima_gain);
                                }
                            }
                        }
                    }
                }
                TurnEndPhase::XianMo31035 => {
                    if self.is_xian_mo_effective(actor_side, 31035, 10) {
                        let convert = self.actor(actor_side).core.defense.clamp(0, 12);
                        if convert > 0 {
                            self.lose_defense(actor_side, convert);
                            self.modify_actor_max_hp(actor_side, convert);
                            self.modify_actor_hp(actor_side, convert, false, false);
                        }
                    }
                }
                TurnEndPhase::XianMo31050 => {
                    if self.is_xian_mo_effective(actor_side, 31050, 12) {
                        let hexagram = self.actor(actor_side).astrology.hexagram;
                        if hexagram >= 8 {
                            self.modify_actor_hp(actor_side, hexagram * 2, false, false);
                        }
                    }
                }
                TurnEndPhase::Talent66Defense => {
                    if self.actor(actor_side).identity.talents.contains(&66)
                        && self.actor(actor_side).turn.turn_attack_segments == 0
                    {
                        self.gain_defense(actor_side, 3);
                    }
                }
                TurnEndPhase::FateStrategy84SwordIntent => {
                    if self.resonance_active(actor_side, 3, 8)
                        && self.actor(actor_side).turn.turn_attack_segments == 0
                    {
                        self.modify_sword_intent(actor_side, 1);
                    }
                    if self.active_mechanisms.has(super::ActiveMechanisms::FATE_STRATEGY)
                        && (self
                            .actor(actor_side)
                            .identity
                            .fate_strategies
                            .contains(&84))
                        && self.actor(actor_side).turn.turn_attack_segments == 0
                    {
                        self.modify_sword_intent(actor_side, 1);
                    }
                }
                TurnEndPhase::Ronghui => {
                    if self.resonance_active(actor_side, 63, 13) && self.actor(actor_side).core.defense > 0 {
                        self.gain_defense(actor_side, 3);
                    }
                    self.observe_turn_end_hook(actor_side, "ronghui", |state| {
                        if !state.active_mechanisms.has(super::ActiveMechanisms::RONGHUI | super::ActiveMechanisms::XIAN_MO) {
                            return;
                        }
                        if state.actor(actor_side).identity.xian_mo_strategies.contains(&7002)
                            && state.actor(actor_side).turn.turn_attack_segments == 0
                        {
                            state.modify_sword_intent(actor_side, 1);
                        }
                        state.apply_ronghui_turn_end(actor_side);
                    });
                }
                TurnEndPhase::MirageRonghui => {
                    self.observe_turn_end_hook(actor_side, "mirageRonghui", |state| {
                        if state.active_mechanisms.has(super::ActiveMechanisms::MIRAGE | super::ActiveMechanisms::RONGHUI) {
                            state.apply_mirage_ronghui_turn_end(actor_side);
                        }
                    });
                }
                TurnEndPhase::ThunderTune => {
                    self.observe_turn_end_hook(actor_side, "thunderTune", |state| {
                        state.apply_thunder_tune_turn_end(actor_side);
                    });
                }
                TurnEndPhase::FlowerMaze => {
                    // Before water momentum , as confirmed by
                    // pa_01bdda58 cp[24] (guard consumption).
                    self.observe_turn_end_hook(actor_side, "flowerMaze", |state| {
                        if state.active_mechanisms.has(super::ActiveMechanisms::FORMATION) {
                            state.apply_flower_maze_turn_end(actor_side);
                        }
                    });
                }
                TurnEndPhase::DreamBeforeWater => {
                    self.observe_turn_end_hook(actor_side, "dreamBeforeWater", |state| {
                        if state.active_mechanisms.has(super::ActiveMechanisms::MIRAGE) {
                            state.apply_dream_mirage_turn_end_before_water(actor_side);
                        }
                    });
                }
                TurnEndPhase::Formations => {
                    self.observe_turn_end_hook(actor_side, "formations", |state| {
                        if state.active_mechanisms.has(super::ActiveMechanisms::FORMATION) {
                            state.trigger_turn_end_formations(actor_side);
                        }
                    });
                }
                TurnEndPhase::WaterMomentum => {
                    self.observe_turn_end_hook(actor_side, "waterMomentum", |state| {
                        let water_momentum = state.actor(actor_side).elements.water_momentum;
                        if water_momentum > 0 {
                            state.apply_turn_end_water_momentum_damage(actor_side, water_momentum);
                        }
                        // Card_317's water-to-defense conversion is after the
                        // ShuiShi damage loop in BattleCharacter.OnTurnEnded
                        // ( after ). ModifyDef callbacks can
                        // reflect damage, so applying this before water changes
                        // which defense absorbs the hit.
                        state.apply_mirage_water_defense_after_turn_end_water_damage(actor_side);
                        if state.actor(actor_side).identity.xian_mo_strategies.contains(&7138) {
                            let water = state.actor(actor_side).elements.water_momentum.max(0);
                            let defense = water / 2;
                            if defense > 0 {
                                state.gain_defense(actor_side, defense);
                            }
                        }
                    });
                }
                TurnEndPhase::TemporaryResources => {
                    self.observe_turn_end_hook(actor_side, "temporaryResources", |state| {
                        state.restore_dream_mirage_temporary_turn_resources(actor_side);
                    });
                }
                TurnEndPhase::HardBranchBamboo => {
                    self.observe_turn_end_hook(actor_side, "hardBranchBamboo", |state| {
                        let hard_branch_bamboo =
                            state.actor(actor_side).formations.hard_branch_bamboo.max(0);
                        let defense_per_damage = state
                            .actor(actor_side)
                            .formations
                            .hard_branch_bamboo_defense_per_damage
                            .max(0);
                        if hard_branch_bamboo > 0 && defense_per_damage > 0 {
                            let damage = (state.actor(actor_side).core.defense
                                / defense_per_damage)
                                * hard_branch_bamboo;
                            if damage > 0 {
                                state.apply_damage(actor_side, damage, false, false, false);
                            }
                        }
                        if super::support::has_base_card_in_deck(state.actor(actor_side), 441) {
                            let damage = state.actor(actor_side).core.defense / 4;
                            if damage > 0 {
                                state.apply_damage(actor_side, damage, false, false, false);
                            }
                        }
                    });
                }
                TurnEndPhase::SanWeiHuan => {
                    self.observe_turn_end_hook(actor_side, "sanWeiHuan", |state| {
                        let san_wei_huan = state.actor(actor_side).chance.san_wei_huan.max(0);
                        if san_wei_huan > 0 {
                            state.actor_mut(actor_side).fate.exorcism += san_wei_huan;
                        }
                    });
                }
                TurnEndPhase::PoisonImmunity => {
                    self.observe_turn_end_hook(actor_side, "poisonImmunity", |state| {
                        let poison_immunity = state.actor(actor_side).status.poison_immunity.max(0);
                        if poison_immunity > 0 {
                            let healing =
                                poison_immunity.min(state.negative_status_stack_count(actor_side));
                            if healing > 0 {
                                state.modify_actor_hp(actor_side, healing, false, false);
                            }
                        }
                        // 幻•金灵印（JinLingYinPlus/577）在全部回合末治疗之后衰减。
                        // 原版 OnTurnEnded :6804-6806 才 -1，晚于回春曲（:6545-6546）。
                        // 百毒不侵（:5964）等；此前治疗仍按 :9966-9970 转锋锐。
                        // 本臂之后再无行动方治疗（StatusDecay 只衰减虚弱/破绽/困缚）。
                        // 放此处与原版 等价。
                        // oracle 锚点：pa_3844ef5a cp[17]。
                        state.decay_mirage_healing_conversion_turns(actor_side);
                    });
                }
                TurnEndPhase::ResetSpiritTurtleFootwork => {
                    self.actor_mut(actor_side)
                        .turn
                        .spirit_turtle_footwork_triggered = 0;
                    self.actor_mut(opponent_side(actor_side))
                        .turn
                        .spirit_turtle_footwork_triggered = 0;
                    self.clear_dream_mystic_footwork_at_turn_end(actor_side);
                    self.actor_mut(actor_side).fate.chan_xin_ju_ling_triggered = 0;
                    self.actor_mut(actor_side).fate.hot_blood_to_qi_triggered = 0;
                }
                TurnEndPhase::PendingHexagram => {
                    self.observe_turn_end_hook(actor_side, "pendingHexagram", |state| {
                        let actor = state.actor_mut(actor_side);
                        if actor.turn.wood_spring_turns > 0 {
                            actor.turn.wood_spring_turns -= 1;
                        }
                        actor.fate.five_elements_gathering_triggered = 0;
                        if state.actor(actor_side).astrology.pending_anima_hexagram {
                            state.actor_mut(actor_side).astrology.pending_anima_hexagram = false;
                            state.gain_hexagram(actor_side, 1);
                        }
                    });
                }
                TurnEndPhase::ResetHundredBeastSpiritSwordMarker => {
                    self.reset_hundred_beast_spirit_sword_formation_marker(actor_side);
                }
                TurnEndPhase::ClearDreamThunderRoundLimit => {
                    self.clear_dream_thunder_round_limit(actor_side);
                    let temporary_again_limit = self.actor(actor_side).turn.keyin_shan_feng;
                    if temporary_again_limit > 0 {
                        self.modify_action_again_per_round(actor_side, -temporary_again_limit);
                        self.modify_keyin_shan_feng(actor_side, -temporary_again_limit);
                    }
                }
                TurnEndPhase::ResetActionAgain => {
                    let before = self.actor(actor_side).turn.action_again_count;
                    self.actor_mut(actor_side).turn.action_again_count = 0;
                    self.record_counter_transition(
                        actor_side,
                        "回合",
                        "actionAgainCount",
                        "再次行动次数",
                        before,
                        0,
                    );
                }
                TurnEndPhase::StatusDecay => {
                    decayed = self.observe_turn_end_hook(actor_side, "statusDecay", |state| {
                        let actor = state.actor_mut(actor_side);
                        let decay = actor.tick_turn_end_statuses();
                        let removed = decay.weakness + decay.flaw + decay.entangle;
                        state.record_diagnostic(actor_side, |d| d.negative_status_lost += removed);
                        decay
                    });
                }
                TurnEndPhase::FengMoPhysique => {
                    self.observe_turn_end_hook(actor_side, "fengMoPhysique", |state| {
                        for amount in [decayed.weakness, decayed.flaw, decayed.entangle] {
                            state.apply_feng_mo_stance_physique(actor_side, amount);
                        }
                    });
                }
                TurnEndPhase::XianMoTurnEnd => {
                    let (has_33002, has_33005, has_33009, switch_on, anima_now) = {
                        let strategies = &self.actor(actor_side).identity.xian_mo_strategies;
                        (
                            strategies.contains(&33002),
                            strategies.contains(&33005),
                            strategies.contains(&33009),
                            self.is_xian_mo_switch_active(actor_side, 33002),
                            self.actor(actor_side).core.anima,
                        )
                    };
                    if has_33002 && switch_on && anima_now >= 2 {
                        self.spend_anima_unchecked(actor_side, 1);
                        self.modify_actor_max_hp(actor_side, 6);
                        self.modify_actor_hp(actor_side, 6, false, false);
                    }
                    let attacked_this_turn =
                        self.actor(actor_side).turn.turn_attack_segments > 0;
                    if has_33005 && !attacked_this_turn {
                        self.modify_actor_max_hp(actor_side, 3);
                        self.modify_actor_hp(actor_side, 3, false, false);
                    }
                    if has_33009 && attacked_this_turn {
                        self.gain_defense(actor_side, 4);
                    }
                }
                TurnEndPhase::LedgerReset => {
                    self.actor_mut(actor_side)
                        .identity
                        .talent_resonance_temp_flags
                        .retain(|&id| !matches!(id, 30 | 18 | 117 | 11 | 120));
                    self.record_diagnostic(actor_side, |d| {
                        d.momentum_agility_trigger = false;
                    });
                    self.observe_turn_end_hook(actor_side, "ledgerReset", |state| {
                        state.reset_mirage_ronghui_first_hp_loss_rewards();
                        state.clear_turn_hp_gained_ledgers(actor_side);
                        {
                            let turn = &mut state.actor_mut(actor_side).turn;
                            turn.prev_turn_damage = turn.turn_damage_total;
                            turn.turn_damage_total = 0;
                        }
                        if state.actor(actor_side).fate.last_stand_unyielding > 0 {
                            state.actor_mut(actor_side).fate.last_stand_unyielding = 0;
                        }
                        let turn = &mut state.actor_mut(actor_side).turn;
                        if turn.attack_applies_internal_injury_turns > 0 {
                            turn.attack_applies_internal_injury_turns -= 1;
                        }
                    });
                }
            }
        } }
        self.record_diagnostic(actor_side, |d| d.own_turn = false);
        if OBSERVE {
            self.attribution_block = None;
        }
    }

    fn apply_turn_start_chance_hooks(&mut self, actor_side: PlayerSide) {
        let opponent = opponent_side(actor_side);
        let sky_eagle = self.actor(actor_side).chance.po_kong_diao.max(0);
        if sky_eagle > 0 {
            self.apply_damage(actor_side, sky_eagle, false, false, false);
        }
        let chubby_tanuki = self.actor(actor_side).chance.pang_xian_li.max(0);
        if chubby_tanuki > 0 {
            self.modify_actor_hp(actor_side, chubby_tanuki, false, false);
        }
        let red_eye = self.actor(actor_side).chance.tun_tian_chi_yan_shou.max(0);
        if red_eye > 0 {
            self.modify_actor_hp(opponent, -red_eye, false, false);
            self.modify_actor_hp(actor_side, red_eye, false, false);
        }
        let earth_turtle = self.actor(actor_side).chance.di_xuan_gui.max(0);
        if earth_turtle > 0 {
            self.gain_defense(actor_side, earth_turtle);
        }
    }

    pub(super) fn clear_temporary_guard_at_turn_start(&mut self, actor_side: PlayerSide) {
        let temporary_guard = self.actor(actor_side).core.temporary_guard.max(0);
        if temporary_guard <= 0 {
            return;
        }
        self.modify_guard(actor_side, -temporary_guard);
        self.actor_mut(actor_side).core.temporary_guard = 0;
    }
}
