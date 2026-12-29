use super::support::{
    active_neighbor_card, card_rarity, element_from_card, is_five_element_control,
    ELEMENT_NAME_TOKENS,
    is_pu_tong_gong_ji_base_id, is_sword_formation_card, neighbor_card, normalized_base_id,
    opponent_side, other_param,
};
use super::{Element, ReplayState};
use crate::model::{CardDefinition, PlayerSide};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActionAgainSource {
    Card,
    XiaoYaoGuQin,
    ShadowOwlRabbit,
    ExtraAction,
    FiveElementsMarrow,
    FiveElementsGourd,
    Agility,
}

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    pub(super) fn resolve_card_action_again(
        &self,
        actor_side: PlayerSide,
        card: &CardDefinition,
        slot: usize,
        _was_slot_used: bool,
        cloud_chain_before_card: bool,
    ) -> bool {
        let actor = self.actor(actor_side);
        if actor.ronghui.all_cards_action_again > 0 {
            return true;
        }
        let base_id = normalized_base_id(card);
        if let Some(result) =
            self.resolve_synthetic_oracle_dream_mirage_action_again(actor_side, card, base_id)
        {
            return result;
        }
        if let Some(result) =
            self.resolve_synthetic_oracle_mirage_ronghui_action_again(actor_side, card, base_id)
        {
            return result;
        }
        if let Some(result) =
            self.synthetic_full_scope_candidate_action_again(actor_side, card, base_id)
        {
            return result;
        }
        match base_id {
            409 => {
                // 金灵•悠然 Card_409: actionAgain := at least one element
                // activated (the card body overwrites its own flag).
                self.wu_xing_active_number(actor_side) >= 1
            }
            470 => self.active_effect_action_again(),
            126 => {
                actor
                    .deck
                    .slots
                    .iter()
                    .take(actor.deck.active_slot_count)
                    .filter(|slot| is_sword_formation_card(actor, &slot.card))
                    .count() as i64
                    >= other_param(card, 0)
            }
            2 => actor.sword.frenzy_sword > 0,
            54 | 295 => self.active_effect_action_again(),
            29 => {
                actor.deck.queue.iter().any(|&index| {
                    index != slot
                        && actor
                            .deck
                            .slots
                            .get(index)
                            .is_some_and(|slot_state| slot_state.card.name.contains('雷'))
                }) || (actor.identity.xian_mo_strategies.contains(&7154)
                    && actor
                        .deck
                        .slots
                        .iter()
                        .filter(|slot_state| slot_state.card.name.contains("星弈"))
                        .count()
                        as i64
                        >= 3)
            }
            23 => actor.astrology.star_power >= other_param(card, 1),
            32 => is_five_element_control(
                neighbor_card(actor, slot, -1),
                neighbor_card(actor, slot, 1),
            ),
            57 => true,
            193 => {
                self.negative_status_stack_count(opponent_side(actor_side)) >= other_param(card, 2)
            }
            12 => card_rarity(card) == 0 && self.actor(actor_side).fate.rear_move_succeeded,
            13 => !self
                .actor(actor_side)
                .elements
                .activated_elements
                .is_empty(),
            134 => self.check_wu_xing(actor_side, Element::Wood),
            143 => self.check_wu_xing(actor_side, Element::Metal),
            214 => card_rarity(card) == 0 && actor.fate.rear_move_succeeded,
            294 => !self.check_xing_wei(actor_side, slot),
            // Card_405：cardConfig.actionAgain = CheckHouZhao || CheckXingWei(gridNumber)（星位或龙马精神）。
            405 => {
                actor.fate.rear_move_succeeded || self.check_xing_wei(actor_side, slot)
            }
            4_000_033 => actor.fate.rear_move_succeeded,
            4_000_118 => {
                self.check_xing_wei(actor_side, slot)
            }
            4_000_038 => self.active_effect_action_again(),
            4_000_054 => actor.fate.rear_move_succeeded,
            1_000_029 => actor.core.anima > other_param(card, 0),
            1_000_039 => cloud_chain_before_card,
            1_000_042 => self.active_effect_wounded_count() > 0,
            1_000_094 => actor.sword.sword_intent > 0,
            7_000_055 => actor.elements.activated_elements.len() >= 2,
            7_000_065 => true,
            4_000_026 => {
                actor.astrology.hexagram >= other_param(card, 0)
                    || self.yi_gua_self_resolution(actor_side)
            }
            4_000_094 => {
                self.check_xing_wei(actor_side, slot)
                    && actor.astrology.star_power >= other_param(card, 1)
            }
            4_000_095 => actor.core.defense >= other_param(card, 2),
            5_000_014 => {
                actor.music.music_cards_played > 1
                    || self
                        .next_active_slot_card(actor_side, slot)
                        .is_some_and(|card| is_music_card(&card))
            }
            7_000_028 => {
                self.check_wu_xing(actor_side, Element::Wood)
                    && actor.add_hp_count() >= other_param(card, 0)
            }
            7_000_105 => {
                self.active_effect_wood_spirit_patrol_before_card()
                    && actor.add_hp_count() >= other_param(card, 0)
            }
            7_000_034 => self.check_wu_xing(actor_side, Element::Metal),
            7_000_038 => self.check_wu_xing(actor_side, Element::Fire),
            7_000_043 => self.check_wu_xing(actor_side, Element::Wood),
            // Card_7000096.cs（土灵•遁地）: cardConfig.actionAgain =
            // CheckWuXing(src, JiHuoTuLing) —— 完整 CheckWuXing 语义（激活 /
            // 上次使用的五行及相生链 / 龙马精神 / 卡组含 7030077|7040077
            // 五行刺时恒真），五行再次行动牌（134/143/7000028/7000034/7000038/7000043/7000096/7000105）
            // 在原版均统一调用 CheckWuXing。
            7_000_096 => self.check_wu_xing(actor_side, Element::Earth),
            8_000_014 => actor.formations.array_echo_persistent_card > 0,
            // Card_7000073 itself only grants WuXingTianSuiJue; the
            // BattleExecuter marrow leg in consume_action_again spends it.
            7_000_073 => false,
            _ => false,
        }
    }

    pub(super) fn consume_action_again(
        &mut self,
        actor_side: PlayerSide,
        card: &CardDefinition,
        _slot: usize,
        _was_slot_used: bool,
        _cloud_chain_before_card: bool,
        repetition_card_action_again: bool,
    ) -> bool {
        if self.actor(actor_side).turn.action_again_count
            >= self.dream_mirage_action_again_limit(actor_side)
        {
            if self.actor(actor_side).turn.extra_actions > 0 {
                let amount = self.actor(actor_side).turn.extra_actions;
                self.modify_extra_actions(actor_side, -amount);
            }
            return false;
        }

        let had_extra_action = self.actor(actor_side).turn.extra_actions > 0;
        let source =
            self.resolve_action_again_source(actor_side, card, repetition_card_action_again);
        let Some(source) = source else {
            return false;
        };

        let binding_bypass = self.has_binding_bypass(actor_side)
            || self.dream_mirage_action_again_prevention_bypass(actor_side);
        if (self.actor(actor_side).music.immortal_binding_tune > 0
            || self.actor(actor_side).turn.action_again_blocked_turns > 0)
            && !binding_bypass
        {
            if self.actor(actor_side).turn.extra_actions > 0 {
                let amount = self.actor(actor_side).turn.extra_actions;
                self.modify_extra_actions(actor_side, -amount);
            }
            return false;
        }

        match source {
            ActionAgainSource::ExtraAction => {}
            ActionAgainSource::FiveElementsMarrow => {
                self.modify_five_elements_marrow_art(actor_side, -1);
            }
            ActionAgainSource::FiveElementsGourd => {
                self.modify_five_elements_gourd(actor_side, -1);
            }
            ActionAgainSource::Agility => {
                let cost = self.agility_action_again_cost(actor_side);
                self.modify_agility(actor_side, -cost);
            }
            ActionAgainSource::Card => {}
            ActionAgainSource::XiaoYaoGuQin => {}
            ActionAgainSource::ShadowOwlRabbit => {}
        }
        if had_extra_action {
            let amount = self.actor(actor_side).turn.extra_actions;
            self.modify_extra_actions(actor_side, -amount);
        }

        let action_again_before = self.actor(actor_side).turn.action_again_count;
        self.actor_mut(actor_side).turn.action_again_count += 1;
        let action_again_after = self.actor(actor_side).turn.action_again_count;
        self.record_counter_transition(
            actor_side,
            "回合",
            "actionAgainCount",
            "再次行动次数",
            action_again_before,
            action_again_after,
        );

        if self.actor(actor_side).status.entangle > 0 && !binding_bypass {
            self.remove_actor_negative_status(actor_side, 104, 1);
            if self.resonance_active(actor_side, 136, 6)
                && self.actor(actor_side).identity.talents.contains(&206)
                && self.actor(actor_side).beng.gun_stance > 0
            {
                self.modify_actor_hp(actor_side, -15, false, false);
            } else {
                let vine = self.actor(opponent_side(actor_side)).music.immortal_binding_vine;
                if vine > 0 {
                    self.add_actor_negative_status(actor_side, 105, vine);
                }
                return false;
            }
        }

        if self.dream_mirage_extra_action_locked(actor_side) && !binding_bypass {
            return false;
        }

        if self
            .actor(actor_side)
            .identity
            .fate_strategies
            .contains(&340)
        {
            self.modify_actor_hp(actor_side, 2, false, false);
        }
        let shadow_owl_rabbit = self.actor(actor_side).chance.ying_xiao_tu.max(0);
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&7112)
        {
            self.modify_actor_hp(actor_side, 3, false, false);
        }
        if shadow_owl_rabbit > 0 {
            self.modify_actor_hp(actor_side, -shadow_owl_rabbit, false, false);
        }

        // 原版 BattleExecuter-2094：八门金锁阵的反击伤害在
        // KunFu/MengKunXian 阻挡检查（:2050-2068）与再次行动奖励
        // （FateStrategy340 / YingXiaoTu）之后、ShiXianGuTeng 之前结算。
        // 被困缚挡下的再次行动不会触发八门金锁阵。
        // oracle 锚点：hf-latest-32308000-16f9c778 pa_0f778f37
        // （T17 冥月蟾光 身法 10 → 再次行动被荷重前行自缚的困缚挡下。
        // 原版 256 八门层数保持 2、T18 星弈虎 3×4 打在防御 5 上净 7 伤
        // （0+3+4 两段）；引擎先前先结算八门 → 防御 5 被提前打穿。
        // 星弈虎净 12 伤）。
        self.apply_eight_gates_action_again_damage(actor_side);

        let devouring_vine = self
            .actor(opponent_side(actor_side))
            .music
            .devouring_ancient_vine
            .max(0);
        if devouring_vine > 0 {
            let target_side = opponent_side(actor_side);
            self.modify_actor_hp(actor_side, -devouring_vine, false, false);
            self.modify_actor_hp(target_side, devouring_vine, false, false);
        }

        if self.actor(actor_side).has_ling_qi_ben_yong()
            && self.actor(actor_side).beng.gun_stance > 0
        {
            self.gain_anima(actor_side, 1);
            self.modify_actor_hp(actor_side, 2, false, false);
        }

        self.apply_dream_mirage_successful_action_again_hooks(actor_side);
        self.actor_mut(actor_side)
            .turn
            .successful_action_again_total += 1;

        let xin_fa = self.actor(actor_side).fate.xiaoyao_xin_fa.max(0);
        if xin_fa > 0 {
            self.actor_mut(actor_side).music.xiaoyao_xin_fa_bonus += xin_fa;
        }

        true
    }

    fn resolve_action_again_source(
        &self,
        actor_side: PlayerSide,
        card: &CardDefinition,
        repetition_card_action_again: bool,
    ) -> Option<ActionAgainSource> {
        if card.action_again.unwrap_or(false) || repetition_card_action_again {
            return Some(ActionAgainSource::Card);
        }
        if self.card_zero_xiaoyao_guqin_action_again(actor_side, card) {
            return Some(ActionAgainSource::XiaoYaoGuQin);
        }
        if self.actor(actor_side).chance.ying_xiao_tu > 0 {
            return Some(ActionAgainSource::ShadowOwlRabbit);
        }
        if self.actor(actor_side).turn.extra_actions > 0 {
            return Some(ActionAgainSource::ExtraAction);
        }
        if self.would_five_elements_marrow_action_again(actor_side, card) {
            return Some(ActionAgainSource::FiveElementsMarrow);
        }
        if self.would_five_elements_gourd_action_again(actor_side, card) {
            return Some(ActionAgainSource::FiveElementsGourd);
        }
        if self.actor(actor_side).turn.agility >= self.agility_action_again_cost(actor_side) {
            return Some(ActionAgainSource::Agility);
        }
        None
    }

    // Card_0.OnExecuted 末尾：cardConfig.actionAgain = HasBuff(XiaoYaoGuQin)。
    // Card_286 直接调用 Card_0.OnExecuted，隐藏普通攻击同样再次行动；临时执行
    // （如 Card_99000216 复制对方普通攻击）随后读同一 cardConfig.actionAgain。
    pub(super) fn card_zero_xiaoyao_guqin_action_again(
        &self,
        actor_side: PlayerSide,
        card: &CardDefinition,
    ) -> bool {
        is_pu_tong_gong_ji_base_id(normalized_base_id(card))
            && self.actor(actor_side).music.xiaoyao_guqin > 0
    }

    fn agility_action_again_cost(&self, actor_side: PlayerSide) -> i64 {
        if self
            .actor(actor_side)
            .identity
            .fate_strategies
            .contains(&348)
            || self.actor(actor_side).identity.xian_mo_strategies.contains(&7065)
        {
            9
        } else {
            10
        }
    }

    fn would_five_elements_gourd_action_again(
        &self,
        actor_side: PlayerSide,
        card: &CardDefinition,
    ) -> bool {
        if self.actor(actor_side).elements.five_elements_gourd <= 0 {
            return false;
        }
        let Some(element) = element_from_card(card) else {
            return false;
        };
        self.actor(actor_side)
            .elements
            .activated_elements
            .contains(&element)
    }

    fn would_five_elements_marrow_action_again(
        &self,
        actor_side: PlayerSide,
        card: &CardDefinition,
    ) -> bool {
        self.actor(actor_side).elements.five_elements_marrow_art > 0
            && self.actor(actor_side).turn.turn_attack_segments == 0
            && ELEMENT_NAME_TOKENS
                .iter()
                .any(|(token, _)| card.name.contains(token))
    }

    fn next_active_slot_card(&self, actor_side: PlayerSide, slot: usize) -> Option<CardDefinition> {
        active_neighbor_card(self.actor(actor_side), slot, 1).cloned()
    }
}

fn is_music_card(card: &CardDefinition) -> bool {
    card.career_name.as_deref() == Some("QinShi")
}
