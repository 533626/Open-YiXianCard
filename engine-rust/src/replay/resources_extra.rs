//! Dream Mirage resource counters, limits and gain/loss hooks.

use super::cards_dream_mirage::DreamMirageValue;
use super::ReplayState;
use crate::model::PlayerSide;

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    pub(super) fn dream_mirage_value(
        &self,
        actor_side: PlayerSide,
        value: DreamMirageValue,
    ) -> i64 {
        let actor = self.actor(actor_side);
        let state = &actor.dream_mirage;
        match value {
            DreamMirageValue::DreamUnmovingFormation => state.dream_unmoving_formation,
            DreamMirageValue::DreamDanceCountdown => state.dream_dance_countdown,
            DreamMirageValue::DreamFlyingCloudPill => state.dream_flying_cloud_pill,
            DreamMirageValue::DreamGreatReturnPill => state.dream_great_return_pill,
            DreamMirageValue::DreamTuneImmunity => state.dream_tune_immunity,
            DreamMirageValue::DreamExtraActionLock => state.dream_extra_action_lock,
            DreamMirageValue::HalfAnimaGain => state.half_anima_gain,
            DreamMirageValue::CannotGainDefense => state.cannot_gain_defense,
            DreamMirageValue::CannotGainHp => actor.mirage_ronghui.cannot_gain_hp,
            DreamMirageValue::CalamitySkipMask => state.calamity_skip_mask,
            DreamMirageValue::TotalAnimaGained => state.total_anima_gained,
            DreamMirageValue::CloudSwordUsedCount => state.cloud_sword_used_count,
            DreamMirageValue::SwordUsedCount => state.sword_used_count,
            DreamMirageValue::FormationUsedCount => state.formation_used_count,
            DreamMirageValue::AnimaGainDefense => state.anima_gain_defense,
            DreamMirageValue::SwordIntentGainDefense => state.sword_intent_gain_defense,
            DreamMirageValue::TurnStartDefense => state.turn_start_defense,
            DreamMirageValue::CloudSeaOnFormation => state.cloud_sea_on_formation,
            DreamMirageValue::SwordEnergyOnSword => state.sword_energy_on_sword,
            DreamMirageValue::DoubleNextSwordIntentAndAttackBonus => {
                state.double_next_sword_intent_and_attack_bonus
            }
            DreamMirageValue::HealingTurnEndFrenzy => state.healing_turn_end_frenzy,
            DreamMirageValue::RearMoveCardUsedCount => state.rear_move_card_used_count,
            DreamMirageValue::DreamReflection => state.dream_reflection,
            DreamMirageValue::DreamStarBoard => state.dream_star_board,
            DreamMirageValue::DreamStarBoardLowRealm => state.dream_star_board_low_realm,
            DreamMirageValue::DreamStarBoardTriggered => state.dream_star_board_triggered,
            DreamMirageValue::SnakeShadow => state.snake_shadow,
            DreamMirageValue::SnakeCardUsedCount => state.snake_card_used_count,
            DreamMirageValue::WitheredTreeUsedCount => state.withered_tree_used_count,
            DreamMirageValue::ActionAgainSharpness => state.action_again_sharpness,
            DreamMirageValue::TemporaryWaterDouble => state.temporary_water_double,
            DreamMirageValue::TemporaryWaterLedger => state.temporary_water_ledger,
            DreamMirageValue::TemporaryAnimaLedger => state.temporary_anima_ledger,
            DreamMirageValue::UnconditionalFiveElements => state.unconditional_five_elements,
            DreamMirageValue::TotalActualDamage => state.total_actual_damage,
            DreamMirageValue::AttackBonusToThorns => state.attack_bonus_to_thorns,
            DreamMirageValue::LostMaxHpEventCount => state.lost_max_hp_event_count,
            DreamMirageValue::TotalSharpnessGained => state.total_sharpness_gained,
            DreamMirageValue::TotalWaterMomentumGained => state.total_water_momentum_gained,
            DreamMirageValue::DreamCliff => state.dream_cliff,
            DreamMirageValue::FiveElementsMarrow => state.five_elements_marrow,
            DreamMirageValue::ConsumeNextCard => state.consume_next_card,
            DreamMirageValue::DreamFireFormation => state.dream_fire_formation,
            DreamMirageValue::UsedFiveElementsCount => state.used_five_elements_count,
            DreamMirageValue::DreamMysticFootwork => state.dream_mystic_footwork,
            DreamMirageValue::DreamMysticFootworkHigh => state.dream_mystic_footwork_high,
            DreamMirageValue::DreamMysticFootworkSuppressed => state.dream_mystic_footwork_blocked,
            DreamMirageValue::DreamMysticFootworkTriggerCount => {
                state.dream_mystic_footwork_triggered
            }
            DreamMirageValue::DefenseLedger => state.defense_ledger,
            DreamMirageValue::TotalMomentumGained => state.total_momentum_gained,
            DreamMirageValue::FlatMomentumAttack => state.flat_momentum_attack,
            DreamMirageValue::MomentumBeforeEveryAttack => state.momentum_before_every_attack,
            DreamMirageValue::NextHpCostRefund => state.next_hp_cost_refund,
            DreamMirageValue::NextHpGainDefense => state.next_hp_gain_defense,
            DreamMirageValue::HpGainDefense => state.hp_gain_defense,
            DreamMirageValue::NextBengQuanAdditionalAttack => {
                state.next_beng_quan_additional_attack
            }
            DreamMirageValue::TriggeredBengQuanAdditionalAttack => {
                state.next_beng_quan_additional_attack_triggered
            }
            DreamMirageValue::NextBengQuanPhysique => state.next_beng_quan_physique,
            DreamMirageValue::DreamForgeFist => state.dream_forge_fist,
            DreamMirageValue::DreamForgeFistConsumed => state.dream_forge_fist_consumed,
            DreamMirageValue::DefenseGainDamageLow => state.defense_gain_damage_low,
            DreamMirageValue::DreamDefenseGainDamage => state.dream_defense_gain_damage,
            DreamMirageValue::DreamDefenseGainDamageGuard => state.dream_defense_gain_damage_guard,
            DreamMirageValue::FlowingMerciless => state.flowing_merciless,
            DreamMirageValue::StarShift => state.star_shift,
            DreamMirageValue::StarShiftAttack => state.star_shift_attack,
            DreamMirageValue::RepeatNextFireOrEarth => state.repeat_next_fire_or_earth,
            DreamMirageValue::ExtraWaterMomentumTurnEnd => state.extra_water_momentum_turn_end,
            DreamMirageValue::ReturnSharpness => state.return_sharpness,
            DreamMirageValue::ExcessPhysiqueHp => state.excess_physique_hp,
            DreamMirageValue::ExcessPhysiqueDamage => state.excess_physique_damage,
            DreamMirageValue::LastTurnStartHp => actor.mirage_ronghui.last_turn_start_hp,
            DreamMirageValue::TurnHpGained => state.turn_hp_gained,
            DreamMirageValue::SpiritCatCloud => state.spirit_cat_cloud,
            DreamMirageValue::DragonExtraActionImmunity => state.dragon_extra_action_immunity,
        }
    }

    pub(super) fn modify_dream_mirage_value(
        &mut self,
        actor_side: PlayerSide,
        value: DreamMirageValue,
        delta: i64,
    ) -> i64 {
        let actor = self.actor_mut(actor_side);
        let field = match value {
            DreamMirageValue::DreamUnmovingFormation => {
                &mut actor.dream_mirage.dream_unmoving_formation
            }
            DreamMirageValue::DreamDanceCountdown => &mut actor.dream_mirage.dream_dance_countdown,
            DreamMirageValue::DreamFlyingCloudPill => {
                &mut actor.dream_mirage.dream_flying_cloud_pill
            }
            DreamMirageValue::DreamGreatReturnPill => {
                &mut actor.dream_mirage.dream_great_return_pill
            }
            DreamMirageValue::DreamTuneImmunity => &mut actor.dream_mirage.dream_tune_immunity,
            DreamMirageValue::DreamExtraActionLock => {
                &mut actor.dream_mirage.dream_extra_action_lock
            }
            DreamMirageValue::HalfAnimaGain => &mut actor.dream_mirage.half_anima_gain,
            DreamMirageValue::CannotGainDefense => &mut actor.dream_mirage.cannot_gain_defense,
            DreamMirageValue::CannotGainHp => &mut actor.mirage_ronghui.cannot_gain_hp,
            DreamMirageValue::CalamitySkipMask => &mut actor.dream_mirage.calamity_skip_mask,
            DreamMirageValue::TotalAnimaGained => &mut actor.dream_mirage.total_anima_gained,
            DreamMirageValue::CloudSwordUsedCount => &mut actor.dream_mirage.cloud_sword_used_count,
            DreamMirageValue::SwordUsedCount => &mut actor.dream_mirage.sword_used_count,
            DreamMirageValue::FormationUsedCount => &mut actor.dream_mirage.formation_used_count,
            DreamMirageValue::AnimaGainDefense => &mut actor.dream_mirage.anima_gain_defense,
            DreamMirageValue::SwordIntentGainDefense => {
                &mut actor.dream_mirage.sword_intent_gain_defense
            }
            DreamMirageValue::TurnStartDefense => &mut actor.dream_mirage.turn_start_defense,
            DreamMirageValue::CloudSeaOnFormation => &mut actor.dream_mirage.cloud_sea_on_formation,
            DreamMirageValue::SwordEnergyOnSword => &mut actor.dream_mirage.sword_energy_on_sword,
            DreamMirageValue::DoubleNextSwordIntentAndAttackBonus => {
                &mut actor.dream_mirage.double_next_sword_intent_and_attack_bonus
            }
            DreamMirageValue::HealingTurnEndFrenzy => {
                &mut actor.dream_mirage.healing_turn_end_frenzy
            }
            DreamMirageValue::RearMoveCardUsedCount => {
                &mut actor.dream_mirage.rear_move_card_used_count
            }
            DreamMirageValue::DreamReflection => &mut actor.dream_mirage.dream_reflection,
            DreamMirageValue::DreamStarBoard => &mut actor.dream_mirage.dream_star_board,
            DreamMirageValue::DreamStarBoardLowRealm => {
                &mut actor.dream_mirage.dream_star_board_low_realm
            }
            DreamMirageValue::DreamStarBoardTriggered => {
                &mut actor.dream_mirage.dream_star_board_triggered
            }
            DreamMirageValue::SnakeShadow => &mut actor.dream_mirage.snake_shadow,
            DreamMirageValue::SnakeCardUsedCount => &mut actor.dream_mirage.snake_card_used_count,
            DreamMirageValue::WitheredTreeUsedCount => {
                &mut actor.dream_mirage.withered_tree_used_count
            }
            DreamMirageValue::ActionAgainSharpness => {
                &mut actor.dream_mirage.action_again_sharpness
            }
            DreamMirageValue::TemporaryWaterDouble => {
                &mut actor.dream_mirage.temporary_water_double
            }
            DreamMirageValue::TemporaryWaterLedger => {
                &mut actor.dream_mirage.temporary_water_ledger
            }
            DreamMirageValue::TemporaryAnimaLedger => {
                &mut actor.dream_mirage.temporary_anima_ledger
            }
            DreamMirageValue::UnconditionalFiveElements => {
                &mut actor.dream_mirage.unconditional_five_elements
            }
            DreamMirageValue::TotalActualDamage => &mut actor.dream_mirage.total_actual_damage,
            DreamMirageValue::AttackBonusToThorns => &mut actor.dream_mirage.attack_bonus_to_thorns,
            DreamMirageValue::LostMaxHpEventCount => {
                &mut actor.dream_mirage.lost_max_hp_event_count
            }
            DreamMirageValue::TotalSharpnessGained => {
                &mut actor.dream_mirage.total_sharpness_gained
            }
            DreamMirageValue::TotalWaterMomentumGained => {
                &mut actor.dream_mirage.total_water_momentum_gained
            }
            DreamMirageValue::DreamCliff => &mut actor.dream_mirage.dream_cliff,
            DreamMirageValue::FiveElementsMarrow => &mut actor.dream_mirage.five_elements_marrow,
            DreamMirageValue::ConsumeNextCard => &mut actor.dream_mirage.consume_next_card,
            DreamMirageValue::DreamFireFormation => &mut actor.dream_mirage.dream_fire_formation,
            DreamMirageValue::UsedFiveElementsCount => {
                &mut actor.dream_mirage.used_five_elements_count
            }
            DreamMirageValue::DreamMysticFootwork => &mut actor.dream_mirage.dream_mystic_footwork,
            DreamMirageValue::DreamMysticFootworkHigh => {
                &mut actor.dream_mirage.dream_mystic_footwork_high
            }
            DreamMirageValue::DreamMysticFootworkSuppressed => {
                &mut actor.dream_mirage.dream_mystic_footwork_blocked
            }
            DreamMirageValue::DreamMysticFootworkTriggerCount => {
                &mut actor.dream_mirage.dream_mystic_footwork_triggered
            }
            DreamMirageValue::DefenseLedger => &mut actor.dream_mirage.defense_ledger,
            DreamMirageValue::TotalMomentumGained => &mut actor.dream_mirage.total_momentum_gained,
            DreamMirageValue::FlatMomentumAttack => &mut actor.dream_mirage.flat_momentum_attack,
            DreamMirageValue::MomentumBeforeEveryAttack => {
                &mut actor.dream_mirage.momentum_before_every_attack
            }
            DreamMirageValue::NextHpCostRefund => &mut actor.dream_mirage.next_hp_cost_refund,
            DreamMirageValue::NextHpGainDefense => &mut actor.dream_mirage.next_hp_gain_defense,
            DreamMirageValue::HpGainDefense => &mut actor.dream_mirage.hp_gain_defense,
            DreamMirageValue::NextBengQuanAdditionalAttack => {
                &mut actor.dream_mirage.next_beng_quan_additional_attack
            }
            DreamMirageValue::TriggeredBengQuanAdditionalAttack => {
                &mut actor
                    .dream_mirage
                    .next_beng_quan_additional_attack_triggered
            }
            DreamMirageValue::NextBengQuanPhysique => {
                &mut actor.dream_mirage.next_beng_quan_physique
            }
            DreamMirageValue::DreamForgeFist => &mut actor.dream_mirage.dream_forge_fist,
            DreamMirageValue::DreamForgeFistConsumed => {
                &mut actor.dream_mirage.dream_forge_fist_consumed
            }
            DreamMirageValue::DefenseGainDamageLow => {
                &mut actor.dream_mirage.defense_gain_damage_low
            }
            DreamMirageValue::DreamDefenseGainDamage => {
                &mut actor.dream_mirage.dream_defense_gain_damage
            }
            DreamMirageValue::DreamDefenseGainDamageGuard => {
                &mut actor.dream_mirage.dream_defense_gain_damage_guard
            }
            DreamMirageValue::FlowingMerciless => &mut actor.dream_mirage.flowing_merciless,
            DreamMirageValue::StarShift => &mut actor.dream_mirage.star_shift,
            DreamMirageValue::StarShiftAttack => &mut actor.dream_mirage.star_shift_attack,
            DreamMirageValue::RepeatNextFireOrEarth => {
                &mut actor.dream_mirage.repeat_next_fire_or_earth
            }
            DreamMirageValue::ExtraWaterMomentumTurnEnd => {
                &mut actor.dream_mirage.extra_water_momentum_turn_end
            }
            DreamMirageValue::ReturnSharpness => &mut actor.dream_mirage.return_sharpness,
            DreamMirageValue::ExcessPhysiqueHp => &mut actor.dream_mirage.excess_physique_hp,
            DreamMirageValue::ExcessPhysiqueDamage => {
                &mut actor.dream_mirage.excess_physique_damage
            }
            DreamMirageValue::LastTurnStartHp => &mut actor.mirage_ronghui.last_turn_start_hp,
            DreamMirageValue::TurnHpGained => &mut actor.dream_mirage.turn_hp_gained,
            DreamMirageValue::SpiritCatCloud => &mut actor.dream_mirage.spirit_cat_cloud,
            DreamMirageValue::DragonExtraActionImmunity => {
                &mut actor.dream_mirage.dragon_extra_action_immunity
            }
        };
        let before = *field;
        // 原版 BattleCharacter.AddMengEJieSkipPos：MengEJie 是位掩码 buff，
        // 同一格重复 Add 必须幂等（buffValue |= 1 << grid）。通用 += 会在
        // 重复 Add 时进位（8 + 8 = 16），把跳过位搬到错误的格。
        // oracle 锚点：hf-latest-33065000 pa_cc424d2a——
        // P1 T5 命运轮回跳过 10369 梦•厄劫缠身再次触发开局，原版 mask
        // 保持 0x8（P2 T6 跳过 7000027 打出 7000022），引擎算成 0x10
        // 导致 P2 T6 打出 7000027，终局 hpDelta -17 vs 原版 -14。
        if value == DreamMirageValue::CalamitySkipMask && delta > 0 {
            *field |= delta;
        } else {
            *field = (*field + delta).max(0);
        }
        *field - before
    }

    pub(super) fn gain_dream_mirage_attack_bonus(
        &mut self,
        actor_side: PlayerSide,
        amount: i64,
    ) -> i64 {
        self.gain_attack_bonus(actor_side, amount)
    }

    pub(super) fn increase_dream_mirage_action_again_limit(
        &mut self,
        actor_side: PlayerSide,
        amount: i64,
        cap: i64,
    ) -> i64 {
        if amount <= 0 {
            return 0;
        }
        let before = self.actor(actor_side).dream_mirage.action_again_limit;
        let after = (before + amount).min(cap.max(0));
        self.actor_mut(actor_side).dream_mirage.action_again_limit = after;
        after - before
    }

    pub(super) fn modify_action_again_per_round(&mut self, actor_side: PlayerSide, delta: i64) {
        let before = self.actor(actor_side).dream_mirage.action_again_limit;
        let after = (before + delta).max(1);
        self.actor_mut(actor_side).dream_mirage.action_again_limit = after;
        self.record_counter_transition(
            actor_side,
            "回合",
            "actionAgainPerRound",
            "本回合再次行动上限",
            before,
            after,
        );
    }

    pub(super) fn dream_mirage_action_again_limit(&self, actor_side: PlayerSide) -> i64 {
        self.actor(actor_side).dream_mirage.action_again_limit
    }

    /// BattleCharacter.ModifyHp/ModifyDef:9758-9767,10060-10088.
    /// `resolved_delta` is the post-modifier positive request, not the
    /// capped actual gain; overhealing therefore still reflects the full
    /// original amount.
    pub(super) fn apply_dream_mirage_positive_resource_gain_damage(
        &mut self,
        actor_side: PlayerSide,
        resolved_delta: i64,
        include_flat_defense_damage: bool,
    ) -> i64 {
        if resolved_delta <= 0 {
            return 0;
        }
        let flat = if include_flat_defense_damage {
            self.dream_mirage_value(actor_side, DreamMirageValue::DefenseGainDamageLow)
                .max(0)
        } else {
            0
        };
        if flat > 0 {
            self.apply_reflect_damage(actor_side, flat);
        }
        let percent = self
            .dream_mirage_value(actor_side, DreamMirageValue::DreamDefenseGainDamage)
            .max(0);
        if percent <= 0
            || self.dream_mirage_value(actor_side, DreamMirageValue::DreamDefenseGainDamageGuard)
                > 0
        {
            return flat;
        }
        let damage = resolved_delta * percent / 100;
        if damage <= 0 {
            return flat;
        }
        self.modify_dream_mirage_value(
            actor_side,
            DreamMirageValue::DreamDefenseGainDamageGuard,
            1,
        );
        self.apply_reflect_damage(actor_side, damage);
        self.modify_dream_mirage_value(
            actor_side,
            DreamMirageValue::DreamDefenseGainDamageGuard,
            -1,
        );
        flat + damage
    }

    pub(super) fn apply_dream_mirage_hp_loss_modifier(
        &self,
        actor_side: PlayerSide,
        delta: i64,
    ) -> i64 {
        if delta < 0
            && self.dream_mirage_value(actor_side, DreamMirageValue::DreamUnmovingFormation) > 0
        {
            -1
        } else {
            delta
        }
    }

    pub(super) fn apply_dream_mirage_hp_loss_hooks(
        &mut self,
        actor_side: PlayerSide,
        actual_delta: i64,
    ) {
        if actual_delta < 0 && self.dream_mirage_value(actor_side, DreamMirageValue::DreamCliff) > 0
        {
            let before = self.actor(actor_side).turn.next_turn_defense;
            self.actor_mut(actor_side).turn.next_turn_defense += -actual_delta;
            let after = self.actor(actor_side).turn.next_turn_defense;
            self.record_counter_transition(
                actor_side,
                "回合",
                "nextTurnDefense",
                "下回合加防",
                before,
                after,
            );
        }
    }
}
