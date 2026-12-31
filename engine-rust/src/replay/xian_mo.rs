//! 仙魔（build 25621897 赛季机制）策略的战斗侧门禁。
//!
//! `data/xian-mo-battle-strategies.json` 从反编译战斗源码与 `XianMoStrategyConfig.isBattleEffect` 穷举生成。选中其中任一策略而引擎尚未
//! 实现时一律 fail closed（`MissingRule`），不静默忽略——未实现的战斗效果会让终局三元失真。

use super::BattleError;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::sync::OnceLock;

// / 已按当前 build 原版源码实现并由真实回放取证的仙魔策略。
pub(super) const IMPLEMENTED_XIAN_MO_STRATEGY_IDS: &[i64] = &[
    1001, 1002, 1003, 1004, 1005, 1006, 1007, 1008, 1009, 1010, 2015, 3001, 3002, 3003, 3004, 3011,
    3012, 5001, 5004, 5005, 5007, 5008, 5009, 5010, 5011, 5012, 5013, 5014, 7002, 7005, 7010, 7017,
    7021, 7022, 7024,
    7026, 7028, 7031, 7032, 7035, 7036, 7037, 7042, 7048, 7049, 7050, 7051, 7052, 7053, 7054, 7056,
    7057, 7058, 7059, 7060, 7061, 7063, 7064, 7065, 7066, 7067, 7068, 7069, 7071, 7076, 7077, 7078,
    7079, 7080, 7082, 7083, 7084, 7085, 7087, 7088, 7089, 7090, 7091, 7092, 7093, 7094, 7095, 7096,
    7097, 7098, 7099, 7100, 7101, 7102, 7103, 7104, 7105, 7109, 7110, 7111, 7112, 7113, 7115, 7116,
    7118, 7120, 7122, 7123, 7127, 7128, 7129, 7130, 7132, 7133, 7135, 7136, 7138, 7139, 7140, 7141,
    7142, 7143, 7144, 7145, 7146, 7147, 7148, 7149, 7150, 7151, 7152, 7154, 7155, 11001, 11002,
    11003, 11004, 13001, 13002, 13003, 13004, 13005, 13006, 13007, 13008, 13009, 13010, 13011,
    13012, 13013, 13014, 13015, 13016, 13017, 13018, 13019, 13020, 13021, 13022, 13023, 15018, 16024,
    17071, 23045, 23058,
    23062, 23066, 23069, 23079, 23080, 27021, 27023, 28001, 28002, 30003, 30005, 30010, 30014, 30015, 30017,
    30023, 30025, 33001, 33002, 33003, 33004, 33005, 33007,
    31001, 31002, 31003, 31004, 31005, 31006, 31007, 31008, 31009, 31010, 31011, 31013, 31014, 31015,
    31017, 31018, 31019, 31020, 31021, 31022, 31023, 31024, 31025, 31026, 31027, 31028, 31029, 31030,
    31031, 31032, 31033, 31034, 31035, 31037, 31038, 31039, 31040, 31041, 31042, 31043, 31044, 31045,
    31046, 31047, 31048, 31050, 33008, 33009, 33011, 35001, 35002, 35003,
];


impl<const OBSERVE: bool> super::ReplayState<OBSERVE> {
    #[inline]
    pub(super) fn is_xian_mo_switch_active(
        &self,
        side: crate::model::PlayerSide,
        strategy: i64,
    ) -> bool {
        let actor = self.actor(side);
        if !actor.identity.xian_mo_strategies.contains(&strategy) {
            return false;
        }
        let key = strategy.to_string();
        actor
            .identity
            .xian_mo_temp_datas
            .get(&key)
            .copied()
            .unwrap_or(0)
            == 0
    }

    pub(super) fn is_xian_mo_effective(
        &mut self,
        side: crate::model::PlayerSide,
        strategy: i64,
        effect_round: i64,
    ) -> bool {
        if !self
            .actor(side)
            .identity
            .xian_mo_strategies
            .contains(&strategy)
        {
            return false;
        }
        match self.battle_round {
            Some(round) => round >= effect_round,
            None => {
                self.missing_card_effect(0, 0, "xianMo strategy missing original round");
                false
            }
        }
    }

    pub(super) fn xian_mo_effective_at(
        &self,
        side: crate::model::PlayerSide,
        strategy: i64,
        effect_round: i64,
    ) -> bool {
        self.actor(side)
            .identity
            .xian_mo_strategies
            .contains(&strategy)
            && matches!(self.battle_round, Some(round) if round >= effect_round)
    }

    pub(super) fn apply_verified_xian_mo_pending_downgrade(
        &mut self,
        side: crate::model::PlayerSide,
        drawn: &mut super::DrawnCard,
    ) {
        if self.actor(side).fate.next_card_downgrade <= 0
            || drawn.card.id == 19
            || super::original_config::original_config_rarity(drawn.card.id) < 1
        {
            return;
        }
        let id = drawn.card.id - 10_000;
        let Some(card) = super::original_config::original_card_definition(id) else {
            self.missing_card_effect(
                id,
                super::support::normalize_base_id(id),
                "xianMo pending downgrade missing card definition",
            );
            return;
        };
        self.actor_mut(side).fate.next_card_downgrade -= 1;
        self.actor_mut(side).deck.slots[drawn.source_slot].card = card.clone().into();
        drawn.card = card.into();
    }

    pub(super) fn apply_xian_mo_5012_after_follow_ups(
        &mut self,
        side: crate::model::PlayerSide,
        slot: usize,
        is_temporary: bool,
    ) {
        let actor = self.actor(side);
        if actor.identity.xian_mo_strategies.contains(&5012)
            && !actor.fate.xian_mo_5012_triggered
            && !is_temporary
            && slot > 0
            && actor
                .identity
                .xian_mo_temp_datas
                .get("5012")
                .copied()
                .unwrap_or(0)
                == slot as i64
        {
            self.actor_mut(side).fate.xian_mo_5012_triggered = true;
            self.modify_actor_hp(side, -8, false, false);
            self.actor_mut(side).turn.jump_to_previous_card += 1;
        }
    }

    pub(super) fn apply_verified_xian_mo_after_card(
        &mut self,
        side: crate::model::PlayerSide,
        slot: usize,
        card: &crate::model::CardDefinition,
        is_temporary: bool,
    ) {
        {
            let actor = self.actor(side);
            if !is_temporary && actor.identity.xian_mo_strategies.contains(&13006)
                && actor
                    .identity
                    .xian_mo_temp_datas
                    .get("13006")
                    .copied()
                    .unwrap_or(0)
                    == slot as i64
            {
                let Some(frame) = self.effect_invocation_stack.last() else {
                    self.missing_card_effect(
                        0,
                        0,
                        "xianMo strategy 13006 missing effect use history",
                    );
                    return;
                };
                let frame_used = self
                    .actor(side)
                    .deck
                    .slots
                    .get(frame.physical.slot)
                    .is_some_and(|slot_state| slot_state.used);
                if !frame_used
                    && self.actor(side).fate.xian_mo_13006_triggered == 0
                {
                    self.actor_mut(side).fate.xian_mo_13006_triggered = 1;
                    self.apply_attack(side, 6, slot);
                }
            }
        }
        if card.id == 19
            && self.actor(side).identity.xian_mo_strategies.contains(&7139)
            && !is_temporary
        {
            match self.battle_round {
                Some(round) if round >= 12 => {
                    self.apply_attack(side, 6, slot);
                }
                Some(_) => {}
                None => {
                    self.missing_card_effect(0, 0, "xianMo strategy 7139 missing original round");
                }
            }
        }
        if self.actor(side).identity.xian_mo_strategies.contains(&7147)
            && !is_temporary
            && slot == 7
            && self.is_xian_mo_switch_active(side, 7147)
        {
            let anima = self.actor(side).core.anima.max(0);
            let hexagram = self.actor(side).astrology.hexagram.max(0);
            let damage = 5 + (anima + hexagram) * 3;
            self.spend_anima_unchecked(side, anima);
            // Original RemoveBuff(GuaXiang): raw removal, bypasses the
            // JiLuShiQuGuaXiang/MengYuLei loss hooks (CardActionBase.cs:5992).
            let hex_before = self.actor(side).astrology.hexagram.max(0);
            self.actor_mut(side).astrology.hexagram = 0;
            self.record_mutation_receipt(
                side,
                super::ReplayMutationKind::Resource,
                "七星",
                "hexagram",
                "卦象",
                hex_before,
                0,
                -hex_before,
            );
            self.apply_attack(side, damage, slot);
        }
        if card.name.contains("掌")
            && self.actor(side).identity.xian_mo_strategies.contains(&7151)
            && !is_temporary
        {
            self.apply_attack(side, 3, slot);
        }
        self.apply_xian_mo_30005_after_card(side, slot, card, is_temporary);
        self.apply_xian_mo_310xx_after_card(side, card, is_temporary);
    }

    fn xian_mo_30005_selector(&self, side: crate::model::PlayerSide) -> i64 {
        self.actor(side)
            .identity
            .xian_mo_temp_arr_datas
            .get("30005")
            .and_then(|values| values.first())
            .copied()
            .unwrap_or(0)
    }

    fn xian_mo_30005_applies(
        &self,
        side: crate::model::PlayerSide,
        slot: usize,
        card: &crate::model::CardDefinition,
        is_temporary: bool,
    ) -> bool {
        !is_temporary
            && self.actor(side).identity.xian_mo_strategies.contains(&30005)
            && matches!(self.battle_round, Some(round) if round >= 10)
            && self.actor(side).identity.xian_mo_temp_datas.get("30005").copied().unwrap_or(0)
                == slot as i64
            && super::original_config::original_card_realm_level(card.id) == Some(1)
            && super::original_config::original_card_is_hidden(card.id) == Some(false)
    }

    pub(super) fn apply_xian_mo_30005_on_play(
        &mut self,
        actor_side: crate::model::PlayerSide,
        card: &crate::model::CardDefinition,
        slot: usize,
        is_temporary: bool,
    ) -> bool {
        if !self.xian_mo_30005_applies(actor_side, slot, card, is_temporary) {
            return false;
        }
        match self.xian_mo_30005_selector(actor_side) {
            1 => {
                self.gain_anima(actor_side, 4);
            }
            2 => {
                self.gain_defense(actor_side, 12);
                self.actor_mut(actor_side).sword.water_month_sword_formation += 2;
            }
            3 => {
                self.gain_attack_bonus(actor_side, 2);
            }
            _ => {}
        }
        true
    }

    fn apply_xian_mo_30005_after_card(
        &mut self,
        side: crate::model::PlayerSide,
        slot: usize,
        card: &crate::model::CardDefinition,
        is_temporary: bool,
    ) {
        if !self.xian_mo_30005_applies(side, slot, card, is_temporary) {
            return;
        }
        match self.xian_mo_30005_selector(side) {
            4 => {
                for _ in 0..2 {
                    self.apply_attack_with_options(side, 5, slot, false, false, 0, None);
                }
            }
            5 => {
                self.actor_mut(side).turn.next_card_action_again += 1;
            }
            6 => {
                let anima = self.actor(side).core.anima.max(0);
                if anima > 0 {
                    self.gain_defense(side, anima * 3);
                }
            }
            _ => {}
        }
    }

    pub(super) fn apply_verified_xian_mo_normal_attack_copy(
        &mut self,
        side: crate::model::PlayerSide,
        drawn: &mut super::DrawnCard,
    ) {
        if self.actor(side).fate.normal_attack_copy_previous <= 0
            || drawn.source_slot == 0
            || !super::support::is_pu_tong_gong_ji_base_id(super::support::normalized_base_id(
                &drawn.card,
            ))
        {
            return;
        }
        self.actor_mut(side).fate.normal_attack_copy_previous -= 1;
        let index = super::support::neighbor_slot_index(self.actor(side), drawn.source_slot, -1);
        let Some(previous) = self
            .actor(side)
            .deck
            .slots
            .get(index)
            .map(|s| s.card.definition())
        else {
            self.missing_card_effect(
                drawn.card.id,
                super::support::normalized_base_id(&drawn.card),
                "xianMo strategy 5005 requires the adjacent physical slot",
            );
            return;
        };
        let mut id = previous.id;
        if id == 19 {
            return;
        }
        if super::original_config::original_config_rarity(id) == 2
            && super::original_config::original_card_no_upgrade(super::support::normalized_base_id(
                previous,
            )) == Some(false)
        {
            id -= 10_000;
        }
        let Some(card) = super::original_config::original_card_definition(id) else {
            self.missing_card_effect(
                id,
                super::support::normalize_base_id(id),
                "xianMo strategy 5005 missing copied card definition",
            );
            return;
        };
        self.actor_mut(side).deck.slots[drawn.source_slot].card = card.clone().into();
        drawn.card = card.into();
    }

    fn xian_mo_last_hand_card_id(&self, side: crate::model::PlayerSide) -> Option<i64> {
        let hand = self.opening_hand(side);
        hand.iter().rev().copied().find(|&id| {
            let kind = super::original_config::original_card_definition(id)
                .and_then(|card| card.card_type)
                .map_or(0, |kind| kind.value);
            kind != super::CARD_TYPE_REFINE && kind != super::CARD_TYPE_CHANGE
        })
    }

    fn apply_xian_mo_hand_transform(
        &mut self,
        side: crate::model::PlayerSide,
        drawn: &mut super::DrawnCard,
        dst_card_id: i64,
    ) {
        let actor = self.actor(side);
        let mut card = super::original_config::original_card_definition(dst_card_id);
        if dst_card_id == 19 {
            card = card.map(|base| {
                super::support::adapt_cheng_xin_card(
                    base,
                    &actor.identity.talents,
                    actor.identity.current_sword_forging_attack,
                    actor.identity.current_permanent_attack_bonus,
                )
            });
        }
        let Some(card) = card else {
            self.missing_card_effect(
                dst_card_id,
                super::support::normalize_base_id(dst_card_id),
                "xianMo hand transform missing card definition",
            );
            return;
        };
        self.actor_mut(side).deck.slots[drawn.source_slot].card = card.clone().into();
        drawn.card = card.into();
    }

    pub(super) fn apply_verified_xian_mo_5013_transform(
        &mut self,
        side: crate::model::PlayerSide,
        drawn: &mut super::DrawnCard,
    ) {
        if self.actor(side).fate.xian_mo_5013_triggered != 0
            || !self
                .actor(side)
                .identity
                .xian_mo_strategies
                .contains(&5013)
            || !super::support::is_pu_tong_gong_ji_base_id(
                super::support::normalized_base_id(&drawn.card),
            )
        {
            return;
        }
        let Some(dst) = self.xian_mo_last_hand_card_id(side) else {
            return;
        };
        self.actor_mut(side).fate.xian_mo_5013_triggered = 1;
        self.apply_xian_mo_hand_transform(side, drawn, dst);
    }

    pub(super) fn apply_verified_xian_mo_5014_transform(
        &mut self,
        side: crate::model::PlayerSide,
        drawn: &mut super::DrawnCard,
    ) {
        let slot_used = self
            .actor(side)
            .deck
            .slots
            .get(drawn.source_slot)
            .is_some_and(|slot| slot.used);
        if self.actor(side).fate.xian_mo_5014_triggered != 0
            || !self
                .actor(side)
                .identity
                .xian_mo_strategies
                .contains(&5014)
            || !slot_used
        {
            return;
        }
        let fu_mo_grid = self
            .actor(side)
            .identity
            .xian_mo_temp_datas
            .get("5014")
            .copied()
            .unwrap_or(0);
        let unlock_grids = self.actor(side).deck.active_slot_count as i64;
        if fu_mo_grid < 0
            || fu_mo_grid >= unlock_grids - 1
            || drawn.source_slot as i64 != fu_mo_grid
        {
            return;
        }
        let Some(dst) = self.xian_mo_last_hand_card_id(side) else {
            return;
        };
        let three_star = super::support::normalize_base_id(dst) + 20_000;
        let dst = if super::original_config::original_card_no_upgrade(dst) == Some(false)
            && super::original_config::original_card_definition(three_star).is_some()
        {
            three_star
        } else {
            dst
        };
        self.actor_mut(side).fate.xian_mo_5014_triggered = 1;
        self.apply_xian_mo_hand_transform(side, drawn, dst);
    }

    // / 伏魔 5009 ：primary
    // / ExecuteEffect 之后，若所出的牌境界≤筑基(2)、非隐藏、且位于伏魔格
    // / (xianMoData.tempDatas[5009]，缺省 0，与 source_slot 同为 0-based)。
    // / 则把同一张牌再执行一次。再执行走 ExecuteEffect 直发，不重入
    // / Execute 的 1470 检查，故无递归。Batch2 曾误判 1470 块纯装饰
    // / （只读了换肤/浮字/延迟，没跟 goto 链）；R-855f195a 证伪。
    // / 取证：pa_99a27961+17（slot6 驱邪丹防/净化双倍）。
    // / oracle pa_feaf734f；对照 pa_e63d7c05（无 5009 单倍）。
    pub(super) fn fu_mo_grid_repeats_card(
        &self,
        side: crate::model::PlayerSide,
        card_id: i64,
        slot: usize,
    ) -> bool {
        let actor = self.actor(side);
        if !actor.identity.xian_mo_strategies.contains(&5009) {
            return false;
        }
        if actor
            .identity
            .xian_mo_temp_datas
            .get("5009")
            .copied()
            .unwrap_or(0)
            != slot as i64
        {
            return false;
        }
        if super::original_config::original_card_is_hidden(card_id) != Some(false) {
            return false;
        }
        matches!(
            super::original_config::original_card_realm_level(card_id),
            Some(level) if level <= 2
        )
    }

    // / 伏魔 5009 在 26609075 起重复 1 级效果：rarity > 0（配置值）时原版把
    // / cardInfo.id 换成 GetBaseCardId 后 InitData 再 ExecuteEffect
    // / ，rarity == 0
    // / 时沿用原牌。境界门仍按替换前判定（`fu_mo_grid_repeats_card` 不变）。
    // / XianMoStrategyDesc_5009“重复一次这张牌的1级效果”。base 定义缺失时
    // / fail closed（不按原牌重复，避免静默高值）。
    pub(super) fn fu_mo_grid_5009_repeat_definition(
        &mut self,
        card: &crate::model::CardDefinition,
    ) -> Option<crate::model::CardDefinition> {
        if super::original_config::original_config_rarity(card.id) <= 0 {
            return Some(card.clone());
        }
        let base_id = super::support::normalize_base_id(card.id);
        match super::original_config::original_card_definition(base_id) {
            Some(definition) => Some(definition),
            None => {
                self.missing_card_effect(
                    base_id,
                    super::support::normalize_base_id(base_id),
                    "xianMo 5009 repeat missing base-rank card definition",
                );
                None
            }
        }
    }

    pub(super) fn apply_verified_xian_mo_first_use_upgrade(
        &mut self,
        side: crate::model::PlayerSide,
        drawn: &mut super::DrawnCard,
    ) {
        let actor = self.actor(side);
        if !actor.identity.xian_mo_strategies.contains(&13003)
            || actor
                .identity
                .xian_mo_temp_datas
                .get("13003")
                .copied()
                .unwrap_or(0)
                != drawn.source_slot as i64
            || actor.deck.slots[drawn.source_slot].used
            || super::original_config::original_card_is_hidden(drawn.card.id) != Some(false)
            || !super::original_config::can_upgrade_original_battle_deck_card(drawn.card.id)
        {
            return;
        }
        let upgraded = super::original_config::upgrade_original_card(&drawn.card, 1);
        self.actor_mut(side).deck.slots[drawn.source_slot].card = upgraded.clone().into();
        drawn.card = upgraded.into();
    }

    pub(super) fn apply_verified_xian_mo_7110_upgrade(
        &mut self,
        side: crate::model::PlayerSide,
        drawn: &mut super::DrawnCard,
    ) {
        let actor = self.actor_mut(side);
        if actor.fate.xian_mo_7110_upgrades == 0
            || !super::original_config::can_upgrade_original_battle_deck_card(drawn.card.id)
        {
            return;
        }
        actor.fate.xian_mo_7110_upgrades -= 1;
        let upgraded = super::original_config::upgrade_original_card(&drawn.card, 1);
        actor.deck.slots[drawn.source_slot].card = upgraded.clone().into();
        drawn.card = upgraded.into();
    }

    pub(super) fn apply_verified_xian_mo_wuxing_mijuan_upgrade(
        &mut self,
        side: crate::model::PlayerSide,
        drawn: &mut super::DrawnCard,
    ) {
        if self.actor(side).fate.xian_mo_11003_wuxing_upgrades <= 0 {
            return;
        }
        if super::original_config::original_card_sect_name(drawn.card.id).as_deref()
            != Some("WuXingDaoMeng")
            || !super::original_config::can_upgrade_original_battle_deck_card(drawn.card.id)
        {
            return;
        }
        self.actor_mut(side).fate.xian_mo_11003_wuxing_upgrades -= 1;
        let upgraded = super::original_config::upgrade_original_card(&drawn.card, 1);
        self.actor_mut(side).deck.slots[drawn.source_slot].card = upgraded.clone().into();
        drawn.card = upgraded.into();
    }

    pub(super) fn apply_verified_xian_mo_before_battle_start(
        &mut self,
        fixture: &crate::fixture::BattleFixtureView<'_>,
    ) {
        use crate::model::PlayerSide::{P1, P2};
        let owns = [P1, P2]
            .into_iter()
            .any(|side| self.actor(side).identity.xian_mo_strategies.contains(&1009));
        let active = [P1, P2].into_iter().any(|side| {
            let identity = &self.actor(side).identity;
            identity.xian_mo_strategies.contains(&1009)
                && identity
                    .xian_mo_temp_datas
                    .get("1009")
                    .copied()
                    .unwrap_or(0)
                    == 0
        });
        if !owns || !active {
            return;
        }
        for side in [P1, P2] {
            let raw_cards = match side {
                P1 => fixture.players.p1.cards,
                P2 => fixture.players.p2.cards,
            };
            let count = self.actor(side).deck.active_slot_count;
            for index in count.saturating_sub(3)..count {
                let card = &self.actor(side).deck.slots[index].card;
                // BattleExecuter.cs:2002 runs 1009 in BeforeBattleStarted before
                // OnBattleStarted replaces basic attack (0) with Card_11 (七星定魂)
                // via talent 52 / fate 120 / resonance 28 (BattleCharacter.cs:1686).
                if super::support::normalized_base_id(card) == 11
                    && raw_cards.get(index).map_or(
                        self.actor(side).deck.slots[index].permanent_id == 0,
                        |raw| super::support::normalized_base_id(raw) == 0,
                    )
                {
                    continue;
                }
                let rarity = super::original_config::original_config_rarity(card.id);
                if rarity >= 2
                    || !super::original_config::can_upgrade_original_battle_deck_card(card.id)
                {
                    continue;
                }
                let upgraded = super::original_config::upgrade_original_card(card, 2 - rarity);
                self.actor_mut(side).deck.slots[index].card = upgraded.into();
            }
        }
    }

    pub(super) fn apply_verified_xian_mo_battle_start_effects(
        &mut self,
        actor_side: crate::model::PlayerSide,
        player: &crate::fixture::FixturePlayerView<'_>,
    ) {
        // 25981480 XianMoStrategyFunctions.OnBattleStart: execute switches in
        // source order inside each actor's OnBattleStarted boundary. Missing
        // tempData means 0 (active); each owner applies to both characters.
        // 26125017 new: last-round permanent XianShouHuoTongXiuJiaShengMing(10060)
        // applies first and is NOT strategy-gated ,
        // so it runs before the empty-strategies early return.
        // 原版客户端按 per-character 无条件应用双方各自的 10060，没有先手或
        // 同修为判断。曾为贴合部分服务器战报加过“仅先手”门，属错误客户端规则。
        // 已删除：玩家录像（pa_d40b4116）与 HF 战报同场对证
        // pa_d7b90378（后手 p2 10060=10）：客户端后手以 7 血存活
        // 反杀（p1=-76、p2=7），与无条件应用一致；有门时后手 -3 血死亡。
        // 复现的只是服务器战报（p1 胜、Δ=11）。服务器/客户端结算分歧由
        // diag-10060-taptap-receipt.json 冻结记录，expected 保留服务器原值。
        let xianshou_life = player
            .permanent_buff_temp_datas
            .get("10060")
            .copied()
            .unwrap_or(0)
            .max(0);
        if xianshou_life > 0 {
            self.modify_actor_max_hp(actor_side, xianshou_life);
            self.modify_actor_hp(actor_side, xianshou_life, false, false);
        }
        if player.xian_mo_strategies.is_empty() {
            return;
        }
        let target_side = super::support::opponent_side(actor_side);
        self.apply_verified_xian_mo_battle_start_switches(
            actor_side,
            player,
            &[(1001, "1001"), (1002, "1002")],
        );
        self.apply_verified_xian_mo_strategy_1003_battle_start(actor_side, player);
        self.apply_verified_xian_mo_battle_start_switches(
            actor_side,
            player,
            &[(1004, "1004"), (1005, "1005")],
        );
        self.apply_verified_xian_mo_strategy_1006_battle_start(actor_side, player);
        self.apply_verified_xian_mo_battle_start_switches(
            actor_side,
            player,
            &[(1007, "1007"), (1008, "1008")],
        );
        if player.xian_mo_strategies.contains(&3001)
            && player.xian_mo_temp_datas.get("3001").copied().unwrap_or(0) == 0
        {
            self.add_actor_negative_status(super::support::opponent_side(actor_side), 103, 1);
        }
        if player.xian_mo_strategies.contains(&3002) {
            self.gain_guard(actor_side, 1);
        }
        if player.xian_mo_strategies.contains(&3004) {
            self.actor_mut(actor_side).fate.dragon_first_attack_stealth += 1;
        }
        if player.xian_mo_strategies.contains(&3011) {
            self.actor_mut(actor_side).fate.next_anima_gain_bonus += 2;
        }
        self.apply_verified_xian_mo_strategy_16024_battle_start(actor_side, player);
        if player.xian_mo_strategies.contains(&5005) {
            self.actor_mut(actor_side).fate.normal_attack_copy_previous += 1;
        }
        if player.xian_mo_strategies.contains(&5007) {
            self.actor_mut(actor_side)
                .fate
                .normal_attack_guard_and_exhaust += 3;
        }
        if player.xian_mo_strategies.contains(&5008) {
            self.actor_mut(actor_side)
                .fate
                .normal_attack_bonus_and_exhaust += 3;
        }
        if player.xian_mo_strategies.contains(&5011) {
            self.actor_mut(actor_side).fate.xian_mo_5011_pending_pu_gong += 1;
        }
        if player.xian_mo_strategies.contains(&7005) {
            self.gain_cloud_chain(actor_side, 1);
            self.actor_mut(actor_side).sword.cloud_sea += 2;
        }
        if player.xian_mo_strategies.contains(&7017) {
            self.actor_mut(actor_side).fate.sword_formation_guard += 1;
        }
        if player.xian_mo_strategies.contains(&7021)
            && self.actor(actor_side).deck.active_slot_count >= 8
        {
            let card = &self.actor(actor_side).deck.slots[7].card;
            let base = super::support::normalized_base_id(card);
            let replacement = if base == 11
                && super::original_config::can_upgrade_original_battle_deck_card(card.id)
            {
                Some(super::original_config::upgrade_original_card(card, 1))
            } else if base == 0 {
                super::original_config::original_card_definition(11)
            } else {
                None
            };
            if let Some(replacement) = replacement {
                self.actor_mut(actor_side).deck.slots[7].card = replacement.into();
            }
        }
        if player.xian_mo_strategies.contains(&7024) {
            let amount = player
                .permanent_buff_temp_datas
                .get("10037")
                .copied()
                .unwrap_or(0)
                .max(0);
            self.modify_hexagram(actor_side, amount);
        }
        if player.xian_mo_strategies.contains(&7028) {
            for element in super::support::fate_strategy_131_elements(&player.talents) {
                self.add_direct_element_activation(actor_side, element);
            }
        }
        if player.xian_mo_strategies.contains(&7098) {
            self.add_direct_element_activation(actor_side, super::Element::Fire);
            self.modify_actor_hp(target_side, -4, false, false);
            self.modify_actor_max_hp(target_side, -4);
        }
        if player.xian_mo_strategies.contains(&7066) {
            self.add_direct_element_activation(actor_side, super::Element::Wood);
            self.gain_anima(actor_side, 2);
        }
        if player.xian_mo_strategies.contains(&7095) {
            self.add_direct_element_activation(actor_side, super::Element::Earth);
            self.gain_defense(actor_side, 8);
        }
        if player.xian_mo_strategies.contains(&7096) {
            self.add_direct_element_activation(actor_side, super::Element::Metal);
            self.gain_sharpness(actor_side, 4);
        }
        if player.xian_mo_strategies.contains(&7031)
            && player.xian_mo_temp_datas.get("7031").copied().unwrap_or(0) == 0
        {
            self.actor_mut(actor_side).formations.spirit_formation_echo += 1;
        }
        if player.xian_mo_strategies.contains(&7036) {
            if player.xian_mo_temp_datas.get("7036").copied().unwrap_or(0) == 0 {
                self.actor_mut(actor_side).fate.exorcism += 2;
            }
            self.modify_actor_hp(actor_side, 9, false, false);
        }
        if player.xian_mo_strategies.contains(&7053) {
            self.actor_mut(actor_side).fate.yan_qi += 1;
        }
        if player.xian_mo_strategies.contains(&7054) {
            self.upgrade_first_battle_deck_card(actor_side, |card| {
                card.name.contains('雷')
                    || super::original_config::original_card_current_desc_contains_action_again(
                        card.id,
                    )
            });
        }
        if player.xian_mo_strategies.contains(&7056) {
            self.actor_mut(actor_side).fate.qi_xing_lian_zhu += 7;
        }
        if player.xian_mo_strategies.contains(&7058) {
            self.upgrade_first_battle_deck_card(actor_side, |card| card.name.contains("木灵"));
        }
        if player.xian_mo_strategies.contains(&7059) {
            self.actor_mut(actor_side).fate.feng_ling_zhan_yi += 5;
        }
        if player.xian_mo_strategies.contains(&7063) {
            self.actor_mut(target_side).status.flame_heart_urging += 3;
        }
        if player.xian_mo_strategies.contains(&7064) {
            self.actor_mut(actor_side).fate.vermilion_bird_tear += 1;
        }
        if player.xian_mo_strategies.contains(&7067) {
            self.actor_mut(actor_side).sword.sword_energy += 1;
        }
        if player.xian_mo_strategies.contains(&7069) {
            let mut count = super::support::active_deck_cards(self.actor(actor_side))
                .filter(|card| super::support::is_cloud_sword(self.actor(actor_side), card))
                .count() as i64;
            for id in player.hand_cards.iter().copied() {
                let Some(card) = super::original_config::original_card_definition(id) else {
                    self.missing_card_effect(
                        id,
                        super::support::normalize_base_id(id),
                        "xianMo strategy 7069 missing hand-card definition",
                    );
                    return;
                };
                count += i64::from(super::support::is_cloud_sword(
                    self.actor(actor_side),
                    &card,
                ));
            }
            self.gain_anima(actor_side, (count / 2).min(3));
        }
        if player.xian_mo_strategies.contains(&7077) {
            self.actor_mut(actor_side).fate.wu_jing_gua_yan += 3;
        }
        if player.xian_mo_strategies.contains(&7078) {
            self.modify_star_power(actor_side, 1);
            if self.opening_exp(actor_side)
                >= self.opening_exp(target_side) + 5
            {
                self.modify_star_power(actor_side, 1);
            }
        }
        if player.xian_mo_strategies.contains(&7079) {
            self.actor_mut(actor_side).fate.xing_yuan += 3;
        }
        if player.xian_mo_strategies.contains(&7083) {
            let amount = 3 * super::support::wu_xing_count_in_deck(self.actor(actor_side));
            self.modify_actor_max_hp(actor_side, amount);
            self.modify_actor_hp(actor_side, amount, false, false);
        }
        if player.xian_mo_strategies.contains(&7087) {
            self.actor_mut(actor_side).beng.pending_momentum_bonus += 3;
        }
        if player.xian_mo_strategies.contains(&7091) {
            self.actor_mut(actor_side).fate.tian_yan_feng_ling_duan_qu += 5;
        }
        if player.xian_mo_strategies.contains(&7093) {
            self.actor_mut(actor_side).fate.qi_xing_jie_ming += 3;
        }
        if player.xian_mo_strategies.contains(&7094)
            && player.xian_mo_temp_datas.get("7094").copied().unwrap_or(0) == 0
        {
            self.gain_attack_bonus(actor_side, 1);
            self.add_actor_negative_status(actor_side, 100, 2);
        }
        if player.xian_mo_strategies.contains(&7099) {
            match self.battle_round {
                Some(round) if round >= 13 => {
                    self.actor_mut(actor_side).fate.cu_ju_fei_xi += 6;
                }
                Some(_) => {}
                None => {
                    self.missing_card_effect(0, 0, "xianMo strategy 7099 missing original round");
                }
            }
        }
        if player.xian_mo_strategies.contains(&7100) {
            match self.battle_round {
                Some(round) if round >= 13 => {
                    self.upgrade_first_battle_deck_card(actor_side, |card| {
                        card.name.contains("火灵")
                    });
                }
                Some(_) => {}
                None => {
                    self.missing_card_effect(0, 0, "xianMo strategy 7100 missing original round");
                }
            }
        }
        // 7103 在 11004 之前采样当前 HP：26315169 OnBattleStart goto 链
        // 7103(…)→…→7123→(11004)；oracle 4809
        // (pa_1e09f55f) p2 98→110/110(AddHpCount=12。
        // 7103 +9 then 11004 +3)。勿推迟到开局块末（1003/1006 的延迟采样
        // 不适用于 7103）。
        if player.xian_mo_strategies.contains(&7103) {
            let amount = self.actor(actor_side).core.hp / 10;
            self.modify_actor_max_hp(actor_side, amount);
            self.modify_actor_hp(actor_side, amount, false, false);
        }
        if player.xian_mo_strategies.contains(&7104) {
            self.actor_mut(actor_side).fate.jie_quan_shi += 1;
        }
        if player.xian_mo_strategies.contains(&7105) {
            self.add_actor_negative_status(actor_side, 367, 2);
        }
        if player.xian_mo_strategies.contains(&7109) {
            self.actor_mut(actor_side).fate.wu_you_ling_niang += 3;
        }
        if player.xian_mo_strategies.contains(&23066) {
            self.add_direct_element_activation(actor_side, super::Element::Wood);
        }
        if player.xian_mo_strategies.contains(&7112) {
            self.modify_actor_max_hp(actor_side, 20);
        }
        if player.xian_mo_strategies.contains(&7120) {
            self.modify_momentum_limit(actor_side, 6);
        }
        if player.xian_mo_strategies.contains(&7122) {
            self.upgrade_first_battle_deck_card(actor_side, |card| card.name.contains("水灵"));
        }
        // 7123 (天衍-猫魂庇佑) 在 11004 (锻玄加体魄) 之前执行：XianMoStrategyFunctions.cs 先于 。
        // 采样当前 HP (+15%) 先于 11004 体魄溢出治疗；oracle 锚点：pa_47416bc8 (84*15%=12, 体魄+3, 84+12+3=99)。
        if player.xian_mo_strategies.contains(&7123) {
            if let Some(life) = player.last_round_life {
                if life <= 50 {
                    let amount = self.actor(actor_side).core.hp * 15 / 100;
                    self.modify_actor_max_hp(actor_side, amount);
                    self.modify_actor_hp(actor_side, amount, false, false);
                }
            } else {
                self.missing_card_effect(0, 0, "xianMo strategy 7123 missing original life");
            }
        }
        if player.xian_mo_strategies.contains(&7127) {
            self.actor_mut(actor_side).fate.ke_yin_jing_lei += 1;
        }
        if player.xian_mo_strategies.contains(&7128) {
            self.upgrade_first_battle_deck_card(actor_side, |card| {
                card.name.contains("星弈") || card.name.contains('卦')
            });
        }
        if player.xian_mo_strategies.contains(&7129) {
            self.upgrade_first_battle_deck_card(actor_side, |card| {
                super::original_config::original_card_desc_has_spirit_or_hexagram(card.id)
            });
        }
        if player.xian_mo_strategies.contains(&7135)
            && player.xian_mo_temp_datas.get("7135").copied().unwrap_or(0) == 0
        {
            self.actor_mut(actor_side)
                .fate
                .resonance_mystic_heart_enter_profound += 1;
            self.actor_mut(target_side)
                .fate
                .resonance_mystic_heart_enter_profound += 1;
        }
        if player.xian_mo_strategies.contains(&7136) {
            self.actor_mut(actor_side).sword.frenzy_sword += 1;
        }
        if player.xian_mo_strategies.contains(&11002) {
            self.modify_hexagram(actor_side, 1);
            for slot in 2..8 {
                if !self.actor(actor_side).astrology.star_slots.contains(&slot) {
                    self.actor_mut(actor_side).astrology.star_slots.push(slot);
                }
            }
        }
        if player.xian_mo_strategies.contains(&11003) {
            self.actor_mut(actor_side)
                .fate
                .xian_mo_11003_wuxing_upgrades += 1;
        }
        if player.xian_mo_strategies.contains(&11004) {
            self.apply_physique_amount(actor_side, 3);
        }
        if player.xian_mo_strategies.contains(&33004) {
            self.actor_mut(actor_side).fate.ice_snow_lotus += 2;
        }
        if player.xian_mo_strategies.contains(&7140) {
            let exp_diff = (self.opening_exp(actor_side)
                - self.opening_exp(target_side))
                .clamp(0, 8);
            if exp_diff > 0 {
                self.modify_actor_max_hp(actor_side, exp_diff);
                self.modify_actor_hp(actor_side, exp_diff, false, false);
                self.apply_damage_to(actor_side, target_side, exp_diff, false, true, false);
            }
        }
        if player.xian_mo_strategies.contains(&7142)
            && self.actor(actor_side).identity.last_round_life <= 50
        {
            self.gain_defense(actor_side, 30);
        }
        if player.xian_mo_strategies.contains(&7149) {
            // Ranked non-mirrors include opening talent gains before this switch.
            let physique = if self.ranked_server_rules && !player.is_mirror {
                self.actor(actor_side).core.physique
            } else {
                player.permanent_buff_temp_datas.get("10023").copied().unwrap_or(0)
            };
            let anima = physique / 25;
            if anima > 0 {
                self.gain_anima(actor_side, anima);
            }
        }
        if player.xian_mo_strategies.contains(&7150)
            && self.actor(actor_side).identity.last_round_life <= 50
        {
            self.actor_mut(actor_side).core.physique_limit += 3;
            self.apply_physique_amount(actor_side, 3);
        }
        if player.xian_mo_strategies.contains(&30003) {
            if player.xian_mo_temp_datas.get("30003").copied().unwrap_or(0) == 0 {
                self.gain_anima(actor_side, 1);
            } else {
                self.actor_mut(actor_side).status.recovery += 2;
            }
        }
        if player.xian_mo_strategies.contains(&30010) {
            match self.battle_round {
                Some(round) if round >= 8 => {
                    let slot7_is_basic = self
                        .actor(actor_side)
                        .deck
                        .slots
                        .get(7)
                        .is_some_and(|slot| super::support::normalized_base_id(&slot.card) == 0);
                    if slot7_is_basic {
                        if let Some(card) = super::original_config::original_card_definition(11) {
                            self.actor_mut(actor_side).deck.slots[7].card = card.into();
                        }
                    }
                }
                Some(_) => {}
                None => {
                    self.missing_card_effect(0, 0, "xianMo strategy 30010 missing original round");
                }
            }
        }
        if self.is_xian_mo_effective(actor_side, 30014, 8) {
            self.actor_mut(actor_side).formations.xian_mo_30014_echo += 1;
        }
        if self.is_xian_mo_effective(actor_side, 30015, 8) {
            self.gain_water_momentum(actor_side, 2);
        }
        if player.xian_mo_strategies.contains(&30017)
            && matches!(self.battle_round, Some(round) if round >= 8)
        {
            self.actor_mut(actor_side).fate.xian_mo_30017_revive += 1;
        }
        self.apply_xian_mo_310xx_battle_start(actor_side, player);
    }

    fn apply_verified_xian_mo_battle_start_switches(
        &mut self,
        actor_side: crate::model::PlayerSide,
        player: &crate::fixture::FixturePlayerView<'_>,
        switches: &[(i64, &str)],
    ) {
        let target_side = super::support::opponent_side(actor_side);
        for (strategy, key) in switches.iter().copied() {
            if !player.xian_mo_strategies.contains(&strategy)
                || player.xian_mo_temp_datas.get(key).copied().unwrap_or(0) != 0
            {
                continue;
            }
            for side in [actor_side, target_side] {
                match strategy {
                    1001 => {
                        self.gain_anima(side, 2);
                    }
                    1002 => {
                        self.gain_attack_bonus(side, 1);
                    }
                    1004 => {
                        self.add_actor_negative_status(side, 100, 3);
                    }
                    1005 => self.actor_mut(side).turn.action_again_blocked_turns += 1,
                    1007 => {
                        self.modify_paint_finishing_touch(side, 1);
                    }
                    1008 => self.actor_mut(side).music.chaotic_mind_tune += 2,
                    _ => unreachable!("only implemented XianMo opening switches are passed"),
                }
            }
        }
    }

    fn apply_verified_xian_mo_strategy_1003_battle_start(
        &mut self,
        actor_side: crate::model::PlayerSide,
        player: &crate::fixture::FixturePlayerView<'_>,
    ) {
        if !player.xian_mo_strategies.contains(&1003)
            || player.xian_mo_temp_datas.get("1003").copied().unwrap_or(0) != 0
        {
            return;
        }
        let target_side = super::support::opponent_side(actor_side);
        // XianMoStrategyFunctions.cs samples both before either pair
        // of ModifyMaxHp/ModifyHp calls; the current config is 15 percent.
        let hp = [
            self.actor(actor_side).core.hp,
            self.actor(target_side).core.hp,
        ];
        for (side, starting_hp) in [actor_side, target_side].into_iter().zip(hp) {
            let amount = starting_hp * 15 / 100;
            self.modify_actor_max_hp(side, amount);
            self.modify_actor_hp(side, amount, false, false);
        }
    }

    fn apply_verified_xian_mo_strategy_1006_battle_start(
        &mut self,
        actor_side: crate::model::PlayerSide,
        player: &crate::fixture::FixturePlayerView<'_>,
    ) {
        if !player.xian_mo_strategies.contains(&1006)
            || player.xian_mo_temp_datas.get("1006").copied().unwrap_or(0) != 0
        {
            return;
        }
        let target_side = super::support::opponent_side(actor_side);
        let hp = [
            self.actor(actor_side).core.hp,
            self.actor(target_side).core.hp,
        ];
        for (side, starting_hp) in [actor_side, target_side].into_iter().zip(hp) {
            let amount = starting_hp * 15 / 100;
            self.modify_actor_hp(side, -amount, false, false);
            self.modify_actor_max_hp(side, -amount);
        }
    }

    fn apply_verified_xian_mo_strategy_16024_battle_start(
        &mut self,
        actor_side: crate::model::PlayerSide,
        player: &crate::fixture::FixturePlayerView<'_>,
    ) {
        if !player.xian_mo_strategies.contains(&16024) {
            return;
        }
        let param = if self.decision_tape.is_empty() {
            // Only generated games supply a seed. Preserve the no-op for a
            // recorded battle with a missing choice.
            self.synthetic_pick(actor_side, 16024, &[0, 1, 2, 3])
                .unwrap_or(-1)
        } else {
            self.decision_tape.remove(0)
        };
        match param {
            0 => {
                let amount = self.actor(actor_side).core.hp * 10 / 100;
                if amount != 0 {
                    self.modify_actor_max_hp(actor_side, amount);
                    self.modify_actor_hp(actor_side, amount, false, false);
                }
            }
            1 => {
                let amount = self.actor(actor_side).core.hp * 10 / 100;
                if amount != 0 {
                    self.gain_defense(actor_side, amount);
                }
            }
            2 => self.actor_mut(actor_side).chance.card_rewards.exchanges += 1,
            3 => {
                self.add_actor_negative_status(actor_side, 101, 1);
            }
            _ => {}
        }
    }

    // / 保留在本地 actor 开局块末处理的 HP 采样臂（7103/7123/15018）。
    // /
    // / 原版单 actor 开局顺序是天赋循环 → FateStrategy.OnBattleStart →
    // / XianMo.OnBattleStart（BattleCharacter.cs talent switch → :2825 → :2849）。
    // / 引擎把 XianMo 提前执行并用 stash 模拟 marker 消费顺序，但 HP 采样无法
    // / stash：199 玉瓶（天赋循环 case 199 → ActiveWuXingInName）触发的五行激活
    // / 经 talent 138 扣对手血后才进入 XianMo；1003 已在 XianMo 主体的正确位置
    // / 采样。oracle 锚点：pa_722e26ca pa_29e61b8c
    // / （p1 80-3=77 → 77*15/100=11，原版 88/88）。
    // / 调用点：battle_start 开局块末、stash 归还之后、同一 actor 循环内。
    pub(super) fn apply_verified_xian_mo_late_battle_start_hp_sampling_effects(
        &mut self,
        actor_side: crate::model::PlayerSide,
        player: &crate::fixture::FixturePlayerView<'_>,
    ) {
        if player.xian_mo_strategies.is_empty() {
            return;
        }
        if player.xian_mo_strategies.contains(&15018) && !player.hand_cards.is_empty() {
            let amount = self.actor(actor_side).core.hp * 12 / 100;
            self.modify_actor_max_hp(actor_side, amount);
            self.modify_actor_hp(actor_side, amount, false, false);
        }
    }
}

#[derive(Deserialize)]
struct XianMoBattleStrategies {
    #[serde(rename = "schemaVersion")]
    schema_version: u32,
    strategies: Vec<XianMoBattleStrategy>,
}

#[derive(Deserialize)]
struct XianMoBattleStrategy {
    id: i64,
}

static BATTLE_STRATEGY_IDS: OnceLock<BTreeSet<i64>> = OnceLock::new();

pub(super) fn battle_relevant_xian_mo_strategy_ids() -> &'static BTreeSet<i64> {
    BATTLE_STRATEGY_IDS.get_or_init(|| {
        let data: XianMoBattleStrategies =
            serde_json::from_str(include_str!("../../data/xian-mo-battle-strategies.json"))
                .expect("xian-mo battle strategy list parses");
        assert_eq!(data.schema_version, 1, "xian-mo battle strategy schema");
        data.strategies
            .into_iter()
            .map(|strategy| strategy.id)
            .filter(|id| {
                ![
                    2011, 3005, 3013, 7011, 7012, 7038, 7062, 7114, 7121, 7134, 26001, 31012, 31036,
                    33006, 33010,
                ]
                .contains(id)
            })
            .collect()
    })
}

pub(super) fn unimplemented_xian_mo_strategy(
    fixture: &crate::fixture::BattleFixtureView<'_>,
) -> Option<BattleError> {
    let relevant = battle_relevant_xian_mo_strategy_ids();
    [&fixture.players.p1, &fixture.players.p2]
        .into_iter()
        .flat_map(|player| player.xian_mo_strategies.iter().copied())
        .find(|id| relevant.contains(id) && !IMPLEMENTED_XIAN_MO_STRATEGY_IDS.contains(id))
        .map(|id| BattleError::MissingRule {
            card_id: 0,
            base_id: 0,
            reason: format!("xianMo strategy {id} affects battle but is not implemented"),
            turn: 0,
        })
}
