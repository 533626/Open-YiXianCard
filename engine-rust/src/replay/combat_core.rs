use super::support::div_ceil;
use super::support::opponent_side;
use super::{ReplayAttackSegment, ReplayState};
use crate::model::{CardDefinition, PlayerSide};

fn attack_trace_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("YIXIAN_RUST_REPLAY_TRACE_ATTACK").is_some())
}

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    pub(super) fn attack_by_config(
        &mut self,
        actor_side: PlayerSide,
        card: &CardDefinition,
        bonus: i64,
        slot: usize,
    ) -> bool {
        // 与 Card_0 相同：基础 id 0 或 286 都吃逍遥曲，缺印面攻击时用普通攻击伤害。
        let basic_attack =
            super::support::is_pu_tong_gong_ji_base_id(super::support::normalized_base_id(card));
        let xiaoyao_bonus = if basic_attack {
            self.actor(actor_side).music.xiaoyao_tune.max(0)
                + self.actor(actor_side).music.xiaoyao_xin_fa_bonus.max(0)
        } else {
            0
        };
        let attack = card.attack.unwrap_or(if basic_attack {
            super::BASIC_ATTACK_DAMAGE
        } else {
            0
        }) + bonus
            + xiaoyao_bonus;
        let attack_count = card
            .attack_count
            .unwrap_or(if attack > 0 { 1 } else { 0 })
            .max(0);
        for _ in 0..attack_count {
            if attack > 0 {
                self.apply_attack(actor_side, attack, slot);
            }
        }
        attack_count > 0 && attack > 0
    }

    pub(super) fn apply_attack(
        &mut self,
        actor_side: PlayerSide,
        base_attack: i64,
        slot: usize,
    ) -> i64 {
        self.apply_attack_with_options(actor_side, base_attack, slot, false, false, 0, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_attack_with_options(
        &mut self,
        actor_side: PlayerSide,
        base_attack: i64,
        slot: usize,
        ignore_sword_energy: bool,
        force_shatter_defense: bool,
        return_sharpness_percent: i64,
        segment_source: Option<&str>,
    ) -> i64 {
        let segment_source = match segment_source {
            Some(source) => Some(source),
            None => Some(self.active_effect_segment_source()).filter(|source| !source.is_empty()),
        };
        let target_side = opponent_side(actor_side);
        if self
            .active_mechanisms
            .has(super::ActiveMechanisms::THUNDER_MINDSET)
        {
            self.apply_jing_lei_on_attack_segment(actor_side);
        }
        // Per-hit sampling: record the target's hp/def before this hit lands,
        // then again after the whole attack settles, so traces can show
        // per-hit damage the way the original client's TmpFloatingText does.
        // Only Detailed mode and only inside a card effect (event_index known);
        // observation never changes the battle. This is the single choke point
        // covering every attack path: attack_by_config loops, 百杀 probability
        // segments, 五雷 repeat, 狂剑 follow-ups, etc.
        let segment_actor_hp_before = self.actor(actor_side).core.hp;
        let segment_hp_before = self.actor(target_side).core.hp;
        let segment_def_before = self.actor(target_side).core.defense;
        let reverse_gu_flat_bonus = self.apply_reverse_gu_before_attack(actor_side);
        let earth_fiend_active_before_attack =
            self.active_mechanisms.has(super::ActiveMechanisms::RONGHUI)
                && self.actor(actor_side).ronghui.earth_fiend_defense > 0;
        self.apply_delayed_attack_status_triggers(actor_side, target_side);
        let fire_blade_wound = self.actor(actor_side).identity.talents.contains(&67);
        let actor = self.actor(actor_side);
        let suppress_sword_intent = self.effect_invocation_stack.last().is_some_and(|frame| {
            frame.physical.actor_side == actor_side && frame.local.borrow().suppress_sword_intent
        });
        let sword_intent = if ignore_sword_energy || suppress_sword_intent {
            0
        } else {
            actor.sword.sword_intent
        };
        let attack_bonus = actor.core.attack_bonus;
        let ignore_defense =
            actor.turn.ignore_defense_attacks > 0 || actor.turn.current_turn_ignore_defense > 0;
        let xian_mo_31005_active = ignore_defense && self.xian_mo_effective_at(actor_side, 31005, 8);
        // 原版 WuShiHuTi只旁路护体格挡
        // （:9961 检查攻击者标），目标护体保留、击伤/锋锐门（:11075）照常
        // 看到护体，实现以 segment 计次标透传
        // （oracle pa_8a46963b：护体 3 保留。
        // 锋锐 6 不触发不消耗）。
        let ignore_guard = actor.turn.ignore_guard_attacks > 0;
        let in_star_slot = {
            let grid = self.active_grid_number().unwrap_or(slot as i64);
            grid >= 0 && actor.astrology.star_slots.contains(&(grid as usize))
        };
        let star_power = actor.astrology.star_power;
        let staff_stance_bonus =
            if actor.identity.talents.contains(&206) && actor.beng.gun_stance > 0 {
                1
            } else {
                0
            };
        let attack_reduction = if actor.status.mystic_soul > 0 || actor.turn.ignore_attack_reduction {
            0
        } else {
            actor.status.attack_reduction
        };
        let shatter_bonus = if actor.formations.shatter_formation > 0 {
            actor.formations.shatter_formation_bonus
        } else {
            0
        };
        let forge_bone_bonus = if actor.formations.forge_bone_attacks > 0 {
            actor.formations.forge_bone_attack_bonus
        } else {
            0
        };
        let is_card_segment = segment_source.is_some_and(|source| source.starts_with("card:"));
        // 冥夜与崩拳戳
        // （11378-11381）都带 !HasBuff(AfterCardAciton) 门控：周天剑阵/
        // 察体等 OnAfterExecuted 追击（原版 AfterCardAciton 窗口内）不享受
        // 这两项加成，只吃加攻/气势等无门控平值。oracle 锚点。
        // hf-latest-32308000-16f9c778 pa_e57f6c74 cp7 p1.hp
        // 57（原版 11+6冥夜+5追击=22 两段；引擎 17+11=28：追击段重复吃
        // 冥夜 6）、pa_eeac753d cp8 p2.hp 45（原版 12+3加攻
        // +8追击=23；引擎 15+15=30：追击段重复吃降龙 +7 戳加成）。
        let min_night_bonus = if is_card_segment
            && actor.status.min_night > 0
            && self.active_effect_is_beng_quan()
            && !self.active_effect_after_action()
        {
            let stacks = self.negative_status_stack_count(actor_side);
            if actor.identity.talent_resonance_temp_flags.contains(&133) {
                stacks
            } else {
                stacks.min(actor.status.min_night)
            }
        } else {
            0
        };
        let (beng_quan_chuo_bonus, mark_consumed_beng_quan_chuo) = if is_card_segment
            && self.active_effect_is_beng_quan()
            && !self.active_effect_after_action()
        {
            let chuo = actor.beng.beng_quan_chuo.max(0);
            let mark = chuo > 0 && actor.beng.consumed_beng_quan_chuo != chuo;
            (chuo, mark)
        } else {
            (0, false)
        };
        // 孤夜狼（卡 99000209 持续）：BattleCharacter-11494 ——
        // HasBuff(GuYeLang) && hp×2 < maxHp 即加攻，无出牌/段源门控
        // （猛攻之姿 talent 173 追击等非牌体攻击同样享受）。oracle 锚点。
        // hf-latest-32308000-16f9c778 pa_030ed784 cp7 p2.hp
        // 71（原版 14 = 3 猛攻 + 4 加攻 + 3 锻骨 + 4 孤夜狼；引擎 75 =
        // 漏孤夜狼 4）。
        let lone_night_wolf_bonus =
            if actor.status.lone_night_wolf > 0 && actor.core.hp * 2 < actor.core.max_hp {
                actor.status.lone_night_wolf
            } else {
                0
            };
        let spirit_claw_attack_bonus = if (actor.identity.fate_strategies.contains(&152))
            && self.active_effect_has_anima_desc()
        {
            3
        } else {
            0
        };
        let mut xian_mo_attack_bonus = if actor.identity.xian_mo_strategies.contains(&7101)
            && self.active_effect_has_anima_desc()
        {
            3
        } else {
            0
        };
        if is_card_segment && !self.active_effect_after_action() {
            if slot == 7 && actor.identity.xian_mo_strategies.contains(&7088) {
                xian_mo_attack_bonus += self.negative_status_stack_count(actor_side) / 3;
            }
            if slot >= 4 && actor.identity.xian_mo_strategies.contains(&3003) {
                xian_mo_attack_bonus += 1;
            }
        }
        // BattleCharacter.cs:12178 (27617067) / :12193 (27644787): 31006 checks
        // cardItem != null && GetBaseCardId(cardConfig.id) == 15 without an
        // AfterCardAciton / is_card_segment gate, so ChaTi follow-up attacks
        // inside Card_15's context also receive max(anima, sword_intent).
        let xian_mo_31006_bonus = if self.active_effect_base_id() == 15
            && self.xian_mo_effective_at(actor_side, 31006, 8)
        {
            actor.core.anima.max(0).max(actor.sword.sword_intent.max(0))
        } else {
            0
        };
        // BattleCharacter.cs:12201 (build 27644787): 31039 checks
        // cardItem != null && IsNegativeStateDescCard(cardConfig.desc) without
        // an AfterCardAciton / is_card_segment gate, matching 31006 above.
        let xian_mo_31039_bonus = if super::original_config::original_card_desc_is_negative_state(
            self.active_effect_card_id(),
        ) && self.xian_mo_effective_at(actor_side, 31039, 10)
        {
            let mult = if self.xian_mo_effective_at(actor_side, 31039, 14) {
                3
            } else {
                2
            };
            actor.status.external_injury.max(0) * mult
        } else {
            0
        };
        let xian_mo_31046_bonus = if actor.identity.xian_mo_strategies.contains(&31046)
            && self.active_effect_base_id() == 220
        {
            let divisor = if self.xian_mo_effective_at(actor_side, 31046, 15) {
                1
            } else {
                2
            };
            actor.turn.battle_physique_gain_count.max(0) / divisor
        } else {
            0
        };
        let xian_mo_31048_bonus = if !self.effect_invocation_stack.is_empty()
            && (self.active_effect_is_beng_quan() || actor.beng.beng_tian_step > 0)
            && self.xian_mo_effective_at(actor_side, 31048, 8)
        {
            actor.core.anima / 2
        } else {
            0
        };
        // 月魂爪 FateStrategy 424（otherParams=[3]，断玄宗 4000003）。
        // BattleCharacter.CalculateAttack 11413-11421 —— 使用卡组第 8 格
        // （gridNumber == 7，0-based）的牌攻击且非后招阶段时。
        // 自身每有 otherParams[0]=3 层负面状态就多 1 攻（每段攻击各自
        // 读取 GetDebuffCount，整数除法；oracle 锚点。
        // mirror-32219000-human-01 pa_f9d9294f cp14 迎风掌
        // 26 vs 22、pa_e52bcaae cp13 百杀破境掌 32 vs 16）。
        let month_claw_attack_bonus = if is_card_segment
            && (actor.identity.fate_strategies.contains(&424))
            && slot == 7
            && !self.active_effect_after_action()
        {
            self.negative_status_stack_count(actor_side) / 3
        } else {
            0
        };
        let beng_quan_anima_attack_bonus = if is_card_segment
            && (actor.identity.fate_strategies.contains(&432)
                || actor.identity.xian_mo_strategies.contains(&7092))
            && self.active_effect_is_beng_quan()
            && !self.active_effect_after_action()
        {
            (actor.core.anima.max(0) / 2).min(4)
        } else {
            0
        };
        let next_attack_bonus = actor.turn.next_attack_bonus.max(0);
        let had_current_effect_shatter_defense = self.active_effect_shatter_defense() > 0;
        let had_leaf_blade_flower = actor.status.leaf_blade_flower > 0;
        let had_shatter_formation = actor.formations.shatter_formation > 0;
        let next_attack_shatter_defense = actor.turn.next_attack_shatter_defense > 0;
        let shatter_defense = force_shatter_defense
            || had_current_effect_shatter_defense
            || had_leaf_blade_flower
            || had_shatter_formation
            || next_attack_shatter_defense;
        self.actor_mut(actor_side).turn.attack_segments_performed += 1;
        self.actor_mut(actor_side).turn.battle_attack_segments_total += 1;
        self.record_diagnostic(target_side, |d| d.attacks_received += 1);
        self.add_active_effect_attacks(1);
        self.actor_mut(actor_side).turn.dan_ka_gong_ji_ji_shu += 1;
        self.actor_mut(actor_side).turn.turn_attack_segments += 1;
        if mark_consumed_beng_quan_chuo {
            self.actor_mut(actor_side).beng.consumed_beng_quan_chuo = beng_quan_chuo_bonus;
        }

        if self.actor(actor_side).turn.ignore_guard_attacks > 0 {
            self.actor_mut(actor_side).turn.ignore_guard_attacks -= 1;
        }
        if self.actor(actor_side).turn.current_turn_ignore_defense <= 0
            && self.actor(actor_side).turn.ignore_defense_attacks > 0
        {
            let before = self.actor(actor_side).turn.ignore_defense_attacks;
            self.actor_mut(actor_side).turn.ignore_defense_attacks -= 1;
            let after = self.actor(actor_side).turn.ignore_defense_attacks;
            self.record_counter_transition(
                actor_side,
                "回合",
                "ignoreDefenseAttacks",
                "无视防御攻击",
                before,
                after,
            );
        }
        if self.actor(actor_side).formations.forge_bone_attacks > 0 {
            self.actor_mut(actor_side).formations.forge_bone_attacks -= 1;
            self.apply_physique_amount(actor_side, 1);
        }
        let star_bonus = if in_star_slot || self.resonance_active(actor_side, 68, 6) {
            star_power
        } else {
            0
        };
        let wound_bonus = if self.resonance_active(actor_side, 53, 9) {
            self.actor(actor_side).status.external_injury.max(0)
        } else {
            0
        };
        if self.actor(actor_side).beng.momentum_before_attack > 0 {
            self.actor_mut(actor_side).beng.momentum_before_attack -= 1;
            self.modify_momentum(actor_side, 1);
        }
        let dream_mirage_attack = self.prepare_dream_mirage_attack_segment(actor_side);
        // BattleCharacter.CalculateAttack:11740 梦•冥影身法同样要求 !AfterCardAciton。
        // 周天剑阵等后招追加攻击不吃这份加攻（oracle pa_02859c8e）。
        let previous_card_debuff_bonus = if is_card_segment && !self.active_effect_after_action() {
            self.dream_mirage_previous_card_debuff_attack_bonus(actor_side, slot)
        } else {
            0
        };
        let double_sword_intent_and_attack_bonus = self.dream_mirage_value(
            actor_side,
            super::cards_dream_mirage::DreamMirageValue::DoubleNextSwordIntentAndAttackBonus,
        ) > 0;
        let mut amount = base_attack
            + i64::from(ignore_defense && self.actor(actor_side).identity.talent_resonance_id == Some(7))
            + attack_bonus
            + if double_sword_intent_and_attack_bonus {
                attack_bonus
            } else {
                0
            }
            + staff_stance_bonus
            + sword_intent
            + if double_sword_intent_and_attack_bonus {
                sword_intent
            } else {
                0
            }
            + star_bonus
            + wound_bonus
            + shatter_bonus
            + forge_bone_bonus
            + spirit_claw_attack_bonus
            + xian_mo_attack_bonus
            + xian_mo_31006_bonus
            + xian_mo_31039_bonus
            + xian_mo_31046_bonus
            + xian_mo_31048_bonus
            + month_claw_attack_bonus
            + beng_quan_anima_attack_bonus
            + min_night_bonus
            + beng_quan_chuo_bonus
            + lone_night_wolf_bonus
            + next_attack_bonus
            + reverse_gu_flat_bonus
            + dream_mirage_attack.flat_bonus
            + previous_card_debuff_bonus
            + self.actor(actor_side).music.wild_dance_tune.max(0);
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&30023)
            && self.actor(actor_side).identity.xian_mo_temp_datas.get("30023").copied().unwrap_or(0) == 1
        {
            amount += if matches!(self.battle_round, Some(round) if round >= 13) {
                2
            } else {
                1
            };
        }
        if next_attack_bonus > 0 {
            self.actor_mut(actor_side).turn.next_attack_bonus = 0;
            self.record_diagnostic(actor_side, |d| d.star_forge_attack_bonus = 0);
        }
        if attack_trace_enabled() {
            eprintln!(
                "attack turn={} actor={:?} base={} attackBonus={} staffBonus={} gun={} talents206={} starBonus={} shatterBonus={} forgeBoneBonus={} swordIntent={} attackReduction={} amountBeforeReduce={}",
                self.actor_turn,
                actor_side,
                base_attack,
                attack_bonus,
                staff_stance_bonus,
                self.actor(actor_side).beng.gun_stance,
                self.actor(actor_side).identity.talents.contains(&206),
                star_bonus,
                shatter_bonus,
                forge_bone_bonus,
                sword_intent,
                attack_reduction,
                amount,
            );
        }
        if self.effect_invocation_stack.is_empty() && sword_intent > 0 {
            self.actor_mut(actor_side)
                .sword
                .pending_sword_intent_outside_card = sword_intent;
        } else {
            self.update_active_effect_pending_sword_intent(sword_intent);
        }
        if self
            .actor(target_side)
            .identity
            .xian_mo_strategies
            .contains(&30023)
            && self.actor(target_side).identity.xian_mo_temp_datas.get("30023").copied().unwrap_or(0) == 0
            && amount > 0
        {
            amount -= if matches!(self.battle_round, Some(round) if round >= 13) {
                2
            } else {
                1
            };
            if amount < 1 {
                amount = 1;
            }
        }
        if amount > 0
            && self.actor(target_side).identity.talents.contains(&206)
            && self.actor(target_side).beng.quan_stance > 0
        {
            amount = (amount - 1).max(1);
        }
        let amount_before_reduction = amount;
        let amount_without_sharpness = if amount_before_reduction > 0 {
            (amount_before_reduction - attack_reduction).max(1)
        } else {
            0
        };
        let amount_without_sharpness = if amount_without_sharpness > 0
            && self.actor(target_side).elements.metal_iron_bone > 0
        {
            (amount_without_sharpness - 5).max(1)
        } else {
            amount_without_sharpness
        };
        let amount_without_sharpness = if amount_without_sharpness > 0
            && self.actor(target_side).fate.all_things_inauspicious > 0
        {
            self.actor_mut(target_side).fate.all_things_inauspicious -= 1;
            (amount_without_sharpness - 6).max(1)
        } else {
            amount_without_sharpness
        };
        let no_sharpness = self.actor(actor_side).elements.no_sharpness_for_attack > 0;
        let actor = self.actor(actor_side);
        let target = self.actor(target_side);
        let mut factor_percent = 100;
        // Both percentage checks are on the attacker in CalculateAttack.
        let stance_bonus = actor.identity.talents.contains(&206)
            && self.resonance_active(actor_side, 136, 6);
        if target.status.flaw > 0 {
            factor_percent += if target.status.yin_fu > 0 {
                target.status.yin_fu
            } else {
                40
            };
            if stance_bonus && actor.beng.quan_stance > 0 {
                factor_percent -= 20;
            }
        }
        if actor.status.weakness > 0
            && actor.status.mystic_soul <= 0
            && actor.turn.ignore_weakness_attacks <= 0
        {
            factor_percent -= if actor.status.yin_fu > 0 {
                actor.status.yin_fu
            } else {
                40
            };
            if stance_bonus && actor.beng.gun_stance > 0 {
                factor_percent += 20;
            }
        }
        if self
            .active_mechanisms
            .has(super::ActiveMechanisms::THUNDER_MINDSET)
        {
            factor_percent +=
                super::cards_synthetic_oracle_verified_secret_misc::thunder_mindset_attack_bonus_percent(
                    actor,
                    self.active_effect_name(),
                    self.active_effect_after_action(),
                );
        }
        if actor.status.mystic_soul > 0 && !dream_mirage_attack.replaces_percent_momentum {
            let debuff_count = self.negative_status_stack_count(actor_side);
            if debuff_count > 0 {
                // 原版 CalculateAttack 玄心斩魄分支。
                // 负面状态按 气势 计层，百分比倍率须乘 QiShiBeiLv（气势倍率）。
                // 卡组含 威震四方（base 10000084）时改走 11583-11584 平值分支。
                // 平值加攻已在 prepare_dream_mirage_attack_segment 处理，此处跳过。
                // QiShiBeiLv 由崩拳寸劲被下一张牌消耗时置 2
                // AfterCardAction 清除。
                // oracle 锚点：pa_56a3efec cp13 p1.hp 86 vs 88
                // （(8+2)*1.4=14，减防 7 + 外伤 2 = 9）。
                // pa_20db30f1 cp13 p2.hp 70 vs 82
                // （(8+2)*3.4=34，负面 12 层 ×10% ×2 倍率）。
                let multiplier = actor.beng.momentum_multiplier.max(1);
                factor_percent += debuff_count * 10 * multiplier;
            }
        }
        if (target.fate.dismantle_move > 0 && target.beng.quan_stance > 0)
            || target.fate.xian_mo_30025_chai_zhao > 0
        {
            factor_percent -= 50;
        }
        if self.actor(target_side).elements.water_stealth > 0 {
            factor_percent -= 40;
        }
        if self
            .actor(target_side)
            .identity
            .xian_mo_strategies
            .contains(&33011)
            && self.actor(target_side).turn.own_turn_count < 4
        {
            factor_percent -= 10;
        }
        if self.actor(actor_side).turn.own_turn_count == 3
            && (self.is_xian_mo_switch_active(actor_side, 1010)
                || self.is_xian_mo_switch_active(target_side, 1010))
        {
            factor_percent -= 40;
        }
        factor_percent += self.qi_sinks_attack_factor_percent(actor_side);
        let dream_mirage_reflection = self.dream_mirage_reflection_active(target_side);
        if dream_mirage_reflection {
            factor_percent -= 25;
        }
        let momentum = self.actor(actor_side).beng.momentum;
        if momentum > 0 && !dream_mirage_attack.replaces_percent_momentum {
            let momentum_multiplier = self.actor(actor_side).beng.momentum_multiplier.max(1);
            factor_percent += momentum * 10 * momentum_multiplier;
            let retain_momentum = (self
                .actor(actor_side)
                .identity
                .fate_strategies
                .contains(&428)
                || self
                    .actor(actor_side)
                    .identity
                    .xian_mo_strategies
                    .contains(&7120)
                || self
                    .actor(actor_side)
                    .identity
                    .xian_mo_strategies
                    .contains(&31043))
                && self.active_effect_name().contains('掌');
            if !retain_momentum {
                self.modify_momentum(actor_side, -1);
            }
        }
        let amount_without_sharpness = if self.active_effect_attack_multiplier() > 1 {
            amount_without_sharpness.saturating_mul(self.active_effect_attack_multiplier())
        } else {
            amount_without_sharpness
        };
        let mut final_without_sharpness = if amount_without_sharpness > 0 {
            ((amount_without_sharpness * factor_percent.max(0)) / 100).max(1)
        } else {
            0
        };
        if xian_mo_31005_active && final_without_sharpness > 0 {
            final_without_sharpness = (final_without_sharpness * 120 + 99) / 100;
        }
        if final_without_sharpness > 0
            && self.actor(actor_side).astrology.all_goes_well > 0
            && final_without_sharpness < 6
        {
            final_without_sharpness = 6;
        }
        let actor = self.actor(actor_side);
        let force_wound = fire_blade_wound
            || actor.turn.next_attack_wound_bonus > 0
            || actor.turn.guaranteed_wound > 0
            || actor.elements.long_ma_spirit > 0;
        if self.actor(actor_side).identity.talents.contains(&68) {
            let defense_gain = if self.actor(actor_side).core.defense == 0 {
                2
            } else {
                1
            };
            self.gain_defense(actor_side, defense_gain);
        }
        if self.resonance_active(actor_side, 6, 11) {
            self.actor_mut(actor_side).turn.next_turn_defense += 1;
        }
        if fire_blade_wound {
            self.modify_actor_max_hp(target_side, -1);
        }
        if self.actor(actor_side).identity.talent_resonance_id == Some(5) {
            self.modify_actor_max_hp(target_side, -2);
        }
        // 原版每段攻击管道顺序（BattleCharacter-11775。
        // decompiled build-24646245）：万魔噬心曲（幽绪乱心曲 5010013）
        // 自伤先于木刺/吸血/木灵回血 —— 先自伤让出 maxHp 余量，木刺等量
        // 回血才不会被上限截断。oracle 锚点：mirror-32299000
        // pa_d5cfbea3 cp4（p1.hp 91 → 87：乱心曲 -5×2 +
        // 木刺 +1×2 + 木灵 +2×2；引擎原 91 → 86，首段木刺回血被
        // maxHp 91 截断）。
        let chaotic_mind = self.actor(actor_side).music.chaotic_mind_tune.max(0);
        if chaotic_mind > 0 {
            self.modify_actor_hp(actor_side, -chaotic_mind, false, false);
        }
        self.apply_wood_thorn_before_attack_segment(actor_side);
        // BattleCharacter.cs:12729-12738 (build 27644787): MuLingChunFengFuHuiHeShu
        // heals (+2 max HP, +2 HP) before ApplyDamage, so sharpness converted by
        // 幻•金灵印 can be consumed by this segment.
        self.apply_wood_spring_healing(actor_side);
        // 原版攻击管道（BattleCharacter.Attack:11757-11775 → ApplyDamage:10787）。
        // 万魔噬心曲自伤 → 木刺/吸血等段前钩子 → ApplyDamage 内 wound 判定
        // （含锋锐加成）才读取目标护体。木刺可能先吃掉护体：护体 1 被木刺
        // 消耗后，本段攻击应照常触发 wound 并附加锋锐（oracle 锚点。
        // hf-latest-32308000-16f9c778 pa_4387f365 cp8。
        // 原版 44+30+木刺 1=75、锋锐 36→22→14）。
        let target_guard = self.actor(target_side).core.guard;
        let would_wound_without_force = if final_without_sharpness <= 0
            || target_guard > 0
            || self.actor(target_side).fate.graft_flowers_to_tree > 0
        {
            false
        } else if ignore_defense {
            true
        } else if shatter_defense {
            let target_defense = self.actor(target_side).core.defense;
            let defense_piercing_attack = if final_without_sharpness * 2 >= target_defense {
                final_without_sharpness + div_ceil(target_defense, 2)
            } else {
                final_without_sharpness * 2
            };
            defense_piercing_attack > target_defense
        } else {
            final_without_sharpness > self.actor(target_side).core.defense
        };
        let would_wound = if force_wound {
            true
        } else {
            would_wound_without_force
        };
        // BattleCharacter.cs:11535-11538 (build 27644787): read live FengRui
        // inside ApplyDamage rather than a pre-hook snapshot.
        let sharpness = if would_wound && !no_sharpness {
            self.actor(actor_side).sword.sharpness
        } else {
            0
        };
        if sharpness > 0 {
            self.actor_mut(actor_side).sword.sharpness -= sharpness;
            if return_sharpness_percent > 0 {
                let returned = div_ceil(sharpness * return_sharpness_percent, 100);
                if returned > 0 {
                    self.gain_sharpness(actor_side, returned);
                }
            }
            self.consume_dream_mirage_return_sharpness(actor_side, sharpness);
            if self.active_effect_base_id() == 423
                && self.check_wu_xing(actor_side, super::Element::Water)
                && !self.active_effect_after_action()
            {
                self.gain_water_momentum(actor_side, sharpness);
                self.modify_actor_max_hp(actor_side, sharpness);
                self.modify_actor_hp(actor_side, sharpness, false, false);
            }
        }
        let water_blade_seal = self.actor(actor_side).elements.water_blade_seal > 0;
        amount = final_without_sharpness + sharpness;
        if water_blade_seal && would_wound && amount > 0 {
            amount = amount * 3 / 2;
        }

        if double_sword_intent_and_attack_bonus {
            self.modify_dream_mirage_value(
                actor_side,
                super::cards_dream_mirage::DreamMirageValue::DoubleNextSwordIntentAndAttackBonus,
                -1,
            );
        }
        let target_hp_before = self.actor(target_side).core.hp;
        let target_defense_before = self.actor(target_side).core.defense;
        let signed_hp_loss = self.apply_attack_damage(
            actor_side,
            final_without_sharpness,
            sharpness,
            if water_blade_seal { 150 } else { 100 },
            ignore_defense,
            shatter_defense,
            ignore_guard,
        );
        let hp_lost = signed_hp_loss.max(0);
        if hp_lost > 0 && self.active_effect_name().contains('猫')
            && self.take_resonance_once(actor_side, 11, 0)
        {
            let stacks = if self.resonance_active(actor_side, 11, 14) { 2 } else { 1 };
            self.add_actor_negative_status(target_side, 105, stacks);
        }
        let dream_reflection_incoming = dream_mirage_reflection.then_some(amount_without_sharpness);
        if attack_trace_enabled() {
            eprintln!(
                "damage turn={} actor={:?} final={} target={:?} defenseBefore={} defenseAfter={} hpBefore={} hpAfter={} ignoreDefense={} shatterDefense={} factor={}",
                self.actor_turn,
                actor_side,
                amount,
                target_side,
                target_defense_before,
                self.actor(target_side).core.defense,
                target_hp_before,
                self.actor(target_side).core.hp,
                ignore_defense,
                shatter_defense,
                factor_percent,
            );
        }
        // BattleCharacter-10855：四个「必定击伤」旁路（talent 67 /
        // 下次攻击后减生命 536 / 必定使击伤 693 / 龙马精神 708）直接进入击伤
        // 分支，-03a4 只有默认分支（num>0 且非 skipWoundCheck）才检查
        // 目标护体与移花接木；旁路分支两者都不检查。因此被护体全挡的伤害
        // 在旁路下仍计 WoundedCount。oracle 锚点：pa_ff5009de
        // cp[8]（形意剑 1010011 邻接梦•灵气灌注 1040067 → 必定使击伤。
        // 护体 1 全挡 12 伤仍计击伤 → 剑意 1-1+4=4，原版 4 引擎 0）。
        let forced_wounded_count = force_wound;
        if hp_lost > 0 || fire_blade_wound || forced_wounded_count {
            self.add_active_effect_wounded_count(1);
            let before = self.actor(actor_side).turn.wounded_count_carry;
            self.actor_mut(actor_side).turn.wounded_count_carry += 1;
            let after = self.actor(actor_side).turn.wounded_count_carry;
            self.record_counter_transition(
                actor_side,
                "回合",
                "woundedCountCarry",
                "击伤计数",
                before,
                after,
            );
        }
        if hp_lost > 0 {
            self.add_active_effect_actual_damage(hp_lost);
            let before = self.actor(actor_side).turn.actual_damage_carry;
            let turn = &mut self.actor_mut(actor_side).turn;
            turn.actual_damage_carry += hp_lost;
            turn.turn_damage_total += hp_lost;
            let after = self.actor(actor_side).turn.actual_damage_carry;
            self.record_counter_transition(
                actor_side,
                "回合",
                "actualDamageCarry",
                "实际伤害",
                before,
                after,
            );
        }
        self.apply_beng_quan_star_seize_after_attack(actor_side, hp_lost);
        self.apply_dream_mirage_forge_fist_damage_to_physique(actor_side, slot, hp_lost);
        let bat_threshold = self.actor(actor_side).chance.an_xing_bian_fu.max(0);
        if hp_lost > 0 && bat_threshold > 0 && hp_lost <= bat_threshold {
            self.modify_actor_hp(actor_side, hp_lost, false, false);
        }
        if self.actor(actor_side).elements.spring_flow > 0 {
            let threshold = if self.is_xian_mo_effective(actor_side, 31030, 11) {
                15
            } else {
                0
            };
            // Native ApplyDamage compares signed OnHit; 移花接木 healing is below zero.
            if signed_hp_loss >= threshold {
                self.actor_mut(actor_side).elements.spring_flow -= 1;
                if hp_lost > 0 {
                    let momentum_gain = hp_lost / 5;
                    if momentum_gain > 0 {
                        self.gain_water_momentum(actor_side, momentum_gain);
                    }
                }
            }
        }
        if had_shatter_formation {
            self.actor_mut(actor_side).formations.shatter_formation -= 1;
        }
        // BattleCharacter.ApplyDamage:11165-11172 consumes SuiShaZhen(251) first,
        // then checks !HasBuff(SuiShaZhen) for XiaCiGongJiSuiFang(383). When
        // SuiShaZhen drops 1->0 on this segment, 383 is also consumed.
        // Oracle: hf-auto-a05e9574e1ac pa_5dda987b turn8 1000046
        // (251 1->0, 383 1->0); turn6 19 with 251 4->1 leaves 383.
        let still_has_shatter_formation = self.actor(actor_side).formations.shatter_formation > 0;
        if next_attack_shatter_defense
            && !had_current_effect_shatter_defense
            && !had_leaf_blade_flower
            && !still_has_shatter_formation
        {
            self.modify_next_attack_shatter_defense(actor_side, -1);
        }
        // 截拳式（Fate 430）在原版 ApplyDamage 中位于梦断拳/猫系天赋共振
        // （:10960-10979）之后、反震心法（:10998-11005）之前；引擎侧反震
        // 在 apply_post_attack_buff_hooks 末尾结算，故此处先于该钩子链触发。
        // 天机•地煞（TianJiDiSha，ApplyDamage:11180）按击伤加防，在截拳式与反震心法
        // （:11295）之前：反震伤害先吃到这层防（oracle pa_aca1b4aa）。
        self.apply_ronghui_post_attack(actor_side, hp_lost, earth_fiend_active_before_attack);
        self.apply_jie_quan_shi_after_attack(actor_side, target_side, hp_lost);
        self.apply_post_attack_buff_hooks(
            actor_side,
            target_side,
            hp_lost,
            dream_reflection_incoming,
        );
        if OBSERVE && self.observation.mode.is_detailed() {
            if let Some(event_index) = self.observation.current_card_event_index {
                let hit_index = self.observation.current_attack_segment_index;
                self.observation.current_attack_segment_index += 1;
                self.observation.attack_segments.push(ReplayAttackSegment {
                    event_index,
                    target: target_side,
                    hit_index,
                    actor_hp_before: segment_actor_hp_before,
                    actor_hp_after: self.actor(actor_side).core.hp,
                    hp_before: segment_hp_before,
                    hp_after: self.actor(target_side).core.hp,
                    def_before: segment_def_before,
                    def_after: self.actor(target_side).core.defense,
                });
            }
        }
        hp_lost
    }

    fn apply_delayed_attack_status_triggers(
        &mut self,
        actor_side: PlayerSide,
        target_side: PlayerSide,
    ) {
        if self.actor(target_side).status.back_solitude > 0 {
            self.actor_mut(target_side).status.back_solitude -= 1;
            self.add_actor_negative_status(actor_side, 101, 1);
        }
        if self.actor(actor_side).status.strike_void > 0 {
            self.actor_mut(actor_side).status.strike_void -= 1;
            self.add_actor_negative_status(target_side, 102, 1);
        }
        let stealth = self.actor(target_side).fate.dragon_first_attack_stealth;
        if stealth > 0 {
            self.actor_mut(target_side).fate.dragon_first_attack_stealth = 0;
            self.actor_mut(target_side).elements.water_stealth += stealth;
        }
    }

    fn apply_jie_quan_shi_after_attack(
        &mut self,
        actor_side: PlayerSide,
        target_side: PlayerSide,
        hp_lost: i64,
    ) {
        if hp_lost <= 0 || self.actor(actor_side).fate.jie_quan_shi <= 0 {
            return;
        }
        self.actor_mut(actor_side).fate.jie_quan_shi -= 1;
        if self.actor(actor_side).beng.quan_stance > 0 {
            self.add_actor_negative_status(target_side, 103, 1);
        } else {
            self.add_actor_negative_status(target_side, 101, 1);
        }
    }

    fn apply_wood_spring_healing(&mut self, actor_side: PlayerSide) {
        if self.actor(actor_side).turn.wood_spring_turns > 0 {
            self.modify_actor_max_hp(actor_side, 2);
            self.modify_actor_hp(actor_side, 2, false, false);
        }
    }

    fn apply_post_attack_buff_hooks(
        &mut self,
        actor_side: PlayerSide,
        target_side: PlayerSide,
        hp_lost: i64,
        dream_reflection_incoming: Option<i64>,
    ) {
        if self
            .actor(actor_side)
            .turn
            .attack_applies_internal_injury_turns
            > 0
        {
            self.add_actor_negative_status(target_side, 100, 1);
        }
        // 万魔噬心曲自伤已移至每段攻击起点（先于木刺/吸血/木灵回血。
        // 见 apply_attack_with_options 内 segment 前置钩子），原版顺序
        // BattleCharacter-11759 在 CalculateAttack 阶段、ApplyDamage
        // 之前。此处不再重复结算。build 24610558 与旧 build 24466094
        // 反编译顺序一致（历史行为）。反震（FanZhenXinFa，:10998-11005）
        // 仍在吸血之后、本钩子链末尾。
        if hp_lost > 0
            && self.actor(actor_side).sword.frenzy_sword_zero > 0
            && self.active_effect_is_frenzy_sword()
            && !self.active_effect_after_action()
        {
            let heal = hp_lost * self.actor(actor_side).sword.frenzy_sword_zero / 100;
            if heal > 0 {
                self.modify_actor_hp(actor_side, heal, false, false);
            }
        }
        let reflect = self.actor(target_side).fate.reflect_mindset.max(0);
        if reflect > 0 {
            self.apply_reflect_damage(target_side, reflect);
        }
        // ApplyDamage :11006 梦•反震心法 → :11013 拆招（ChaiZhao+棍架势）反伤，均在反震心法之后。
        // oracle：hf-latest-33331000 pa_c8f209b8（满血时狂剑吸血先溢出、反弹后掉血）。
        if let Some(incoming) = dream_reflection_incoming {
            self.apply_dream_mirage_reflected_life_loss(actor_side, incoming);
        }
        let dismantle_reflect = if self.actor(target_side).fate.dismantle_move > 0
            && self.actor(target_side).beng.gun_stance > 0
        {
            self.actor(target_side).fate.dismantle_move_reflect
        } else {
            0
        };
        if dismantle_reflect > 0 {
            self.apply_reflect_damage(target_side, dismantle_reflect);
        }
        let actor_leaf = self.actor(actor_side).status.leaf_pluck_flying_leaf.max(0);
        if actor_leaf > 0 {
            self.add_actor_negative_status(target_side, 100, actor_leaf);
        }
        let target_leaf = self.actor(target_side).status.leaf_pluck_flying_leaf.max(0);
        if target_leaf > 0 {
            self.add_actor_negative_status(actor_side, 100, target_leaf);
        }
        if self
            .actor(actor_side)
            .formations
            .soul_injury_curse_formation
            > 0
        {
            self.actor_mut(actor_side)
                .formations
                .soul_injury_curse_formation -= 1;
            self.add_actor_negative_status(target_side, 100, 1);
        }
        if self
            .actor(target_side)
            .formations
            .soul_injury_curse_formation
            > 0
        {
            self.actor_mut(target_side)
                .formations
                .soul_injury_curse_formation -= 1;
            self.add_actor_negative_status(actor_side, 100, 1);
        }
        self.apply_verified_xian_mo_after_damage(actor_side, target_side);
    }
}
