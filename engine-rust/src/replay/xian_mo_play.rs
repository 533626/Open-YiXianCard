//! XianMo on-play / after-damage / star-hook strategy legs.
//!
//! Split out of `xian_mo.rs` to keep that file under the 2000-line hard
//! gate; the functions here are the after-damage, on-play-card and
//! before-star-hooks pieces activated while a card is played.

impl<const OBSERVE: bool> super::ReplayState<OBSERVE> {
    pub(super) fn apply_verified_xian_mo_after_damage(
        &mut self,
        actor_side: crate::model::PlayerSide,
        target: crate::model::PlayerSide,
    ) {
        let internal = self.actor(actor_side).fate.next_damage_internal_injury;
        if internal > 0 {
            self.actor_mut(actor_side).fate.next_damage_internal_injury = 0;
            self.add_actor_negative_status(target, 100, internal);
        }
    }

    pub(super) fn apply_verified_xian_mo_on_play_card(
        &mut self,
        actor_side: crate::model::PlayerSide,
        card: &crate::model::CardDefinition,
        slot: usize,
        is_temporary: bool,
    ) {
        if self.actor(actor_side).fate.sword_formation_guard > 0
            && super::support::is_sword_formation_card(self.actor(actor_side), card)
        {
            self.actor_mut(actor_side).fate.sword_formation_guard -= 1;
            self.gain_defense(actor_side, 5);
            self.gain_guard(actor_side, 1);
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .is_empty()
        {
            return;
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&30025)
            && !is_temporary
            && self
                .actor(actor_side)
                .deck
                .slots
                .get(slot)
                .is_some_and(|s| !s.used)
            && self.actor(actor_side).identity.xian_mo_temp_datas.get("30025").copied().unwrap_or(0)
                == slot as i64
        {
            self.actor_mut(actor_side).fate.xian_mo_30025_chai_zhao += 1;
        }
        self.apply_xian_mo_310xx_on_play(actor_side, card, is_temporary);
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&7010)
            && super::support::is_cloud_sword(self.actor(actor_side), card)
        {
            self.actor_mut(actor_side).sword.cloud_sea += 1;
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&7026)
        {
            if card.name.contains("金灵") {
                self.gain_anima(actor_side, 1);
            }
            if card.name.contains("水灵") {
                self.gain_sharpness(actor_side, 2);
            }
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&7052)
            && self.xian_mo_31001_is_frenzy_sword(actor_side, card)
        {
            self.gain_anima(actor_side, 1);
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&7037)
        {
            let damage = card.hp_cost.unwrap_or(0).max(0) * 40 / 100;
            if damage > 0 {
                self.apply_damage(actor_side, damage, false, false, false);
            }
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&7050)
            && super::support::is_cloud_sword(self.actor(actor_side), card)
        {
            self.actor_mut(actor_side).sword.water_month_sword_formation += 1;
        }
        if is_temporary
            && card.name.contains("卦")
            && self
                .actor(actor_side)
                .identity
                .xian_mo_strategies
                .contains(&7057)
        {
            self.add_actor_negative_status(super::support::opponent_side(actor_side), 101, 1);
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&7060)
            && super::support::normalized_base_id(card) == 381
        {
            self.gain_anima(actor_side, 2);
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&7089)
            && card.name.contains('掌')
        {
            self.gain_agility(actor_side, 2);
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&7097)
            && card.name.contains("土灵")
        {
            match self.battle_round {
                Some(round) if round >= 13 => {
                    self.gain_sharpness(actor_side, 2);
                }
                Some(_) => {}
                None => {
                    self.missing_card_effect(
                        card.id,
                        card.id,
                        "xianMo strategy 7097 missing original round",
                    );
                }
            }
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&7130)
            && card.id == 19
        {
            self.actor_mut(actor_side).sword.cloud_sea += 5;
            self.gain_cloud_chain(actor_side, 3);
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&7132)
            && super::support::is_sword_formation_card(self.actor(actor_side), card)
        {
            self.actor_mut(actor_side).sword.cloud_sea += 1;
        }
        if !is_temporary
            && self
                .actor(actor_side)
                .identity
                .xian_mo_strategies
                .contains(&5001)
            && self
                .actor(actor_side)
                .identity
                .xian_mo_temp_datas
                .get("5001")
                .copied()
                .unwrap_or(0)
                == slot as i64
            && super::original_config::original_card_realm_level(card.id) == Some(1)
            && super::original_config::original_card_is_hidden(card.id) == Some(false)
        {
            self.modify_extra_actions(actor_side, 1);
        }
        if !is_temporary
            && self
                .actor(actor_side)
                .deck
                .slots
                .get(slot)
                .is_some_and(|s| !s.used)
        {
            self.apply_verified_xian_mo_first_slot_enchantments(actor_side, card, slot);
            self.apply_xian_mo_13021_13023_first_use(actor_side, slot);
        }
        // XianMoStrategyFunctions.cs:2000-2014 runs 13018 before :2066-2085 runs 30005.
        self.apply_xian_mo_30005_on_play(actor_side, card, slot, is_temporary);
        // The 31033 snapshot sees defense granted by 13005 and 13011.
        self.apply_xian_mo_310xx_after_enchantments(actor_side, card, slot, is_temporary);
        if card.id == 19
            && self
                .actor(actor_side)
                .identity
                .xian_mo_strategies
                .contains(&7143)
        {
            self.gain_defense(actor_side, 8);
            self.actor_mut(actor_side).sword.water_month_sword_formation += 2;
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&7155)
            && !is_temporary
            && self.is_xian_mo_switch_active(actor_side, 7155)
        {
            match self.battle_round {
                Some(round) if round >= 12 => {
                    if slot == 0 {
                        self.gain_hexagram(actor_side, 5);
                    } else if self.consume_card_random(actor_side, card.id) >= 1 {
                        self.modify_actor_hp(actor_side, -8, false, false);
                    }
                }
                Some(_) => {}
                None => {
                    self.missing_card_effect(0, 0, "xianMo strategy 7155 missing original round");
                }
            }
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&33001)
            && !is_temporary
            && slot == 2
        {
            self.gain_defense(actor_side, 5);
            self.modify_actor_hp(actor_side, 5, false, false);
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&33008)
            && !is_temporary
            && self.actor(actor_side).fate.xian_mo_33008_triggered == 0
        {
            let kind = card.card_type.as_ref().map_or(0, |kind| kind.value);
            if kind == super::CARD_TYPE_CONSUME || kind == super::CARD_TYPE_SUSTAIN {
                self.actor_mut(actor_side).fate.xian_mo_33008_triggered = 1;
                self.modify_actor_max_hp(actor_side, 12);
                self.modify_actor_hp(actor_side, 12, false, false);
            }
        }
        if card.id == 19
            && self
                .actor(actor_side)
                .identity
                .xian_mo_strategies
                .contains(&23045)
        {
            self.gain_anima(actor_side, 1);
        }
        if super::support::normalized_base_id(card) == 22
            && self
                .actor(actor_side)
                .identity
                .xian_mo_strategies
                .contains(&23079)
        {
            match self.battle_round {
                Some(round) if round >= 3 => {
                    self.gain_temporary_guard(actor_side, 3);
                }
                Some(_) => {}
                None => {
                    self.missing_card_effect(
                        card.id,
                        22,
                        "xianMo strategy 23079 missing original round",
                    );
                }
            }
        }
    }

    pub(super) fn apply_xian_mo_2015_before_star_hooks(
        &mut self,
        actor_side: crate::model::PlayerSide,
        card: &crate::model::CardDefinition,
    ) {
        let kind = card.card_type.as_ref().map_or(0, |kind| kind.value);
        if matches!(kind, super::CARD_TYPE_SUSTAIN | super::CARD_TYPE_CONSUME)
            && self
                .actor(actor_side)
                .identity
                .xian_mo_strategies
                .contains(&2015)
        {
            self.modify_actor_max_hp(actor_side, 3);
            self.modify_actor_hp(actor_side, 3, false, false);
        }
    }

    pub(super) fn apply_xian_mo_7022_before_star_hooks(
        &mut self,
        actor_side: crate::model::PlayerSide,
        slot: usize,
    ) {
        if slot != 7 {
            return;
        }
        if !self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&7022)
        {
            return;
        }
        let target = super::support::opponent_side(actor_side);
        self.add_actor_negative_status(target, 100, 2);
    }

    // / 仙魔 7057（卦牌首用向对方施加 1 层虚弱），单独先于 13017 执行。
    // / XianMoStrategyFunctions.OnPlayCard 的执行序不是文件序： 段的
    // / 7057（:1464）经 13010 后的 goto 先于 段的 13017
    // / （:1386）。13017 数负面须包含本张卦牌的 7057 虚弱。
    // / 调用方保证首用/非临时；临时牌仍走后段 OnPlayCard（原版 7057 无
    // / isTempCard 排除，此处只处理非临时首用以免重复）。
    // / oracle 锚点：pa_60517796 [1]（乾卦：p1 内伤 1 +
    // / 虚弱 1 → 防+2；旧顺序先数后加得防+1）、同 match round-13 [3]
    // / （震卦：内伤 1 + 虚弱 2 → 防+3；旧顺序得防+2）。
    pub(super) fn apply_xian_mo_7057_before_13017(
        &mut self,
        actor_side: crate::model::PlayerSide,
        card: &crate::model::CardDefinition,
    ) {
        if !card.name.contains("卦")
            || !self
                .actor(actor_side)
                .identity
                .xian_mo_strategies
                .contains(&7057)
        {
            return;
        }
        self.add_actor_negative_status(super::support::opponent_side(actor_side), 101, 1);
    }

    // / 伏魔 13014（坚体刻纹）的首次用牌附魔，单独先于星弈连执行。
    // / XianMo OnPlayCard 执行序： 段内 13014（:1358）先于 13017
    // / （:1386），且 OnPlayCard（:3300）整体先于 CardActionBase 的
    // / 下张崩拳加体魄（707，:3365）与星弈连（:3676）。13014 按
    // / 自身体魄+2 后的旧体魄算防御（floor(体魄/6)），707 的体魄后叠。
    // / 调用方保证首用/非临时。
    // / oracle 锚点：pa_cf4ee85a [3]（崩拳•戳：体魄 32+2=34。
    // / 防 floor(34/6)=5，再叠 707 的 +2 体魄到 36；旧顺序 707 先叠得
    // / floor(36/6)=6 防）。
    pub(super) fn apply_fumo_13014_before_star_hooks(
        &mut self,
        actor_side: crate::model::PlayerSide,
        slot: usize,
    ) {
        let actor = self.actor(actor_side);
        if !actor.identity.xian_mo_strategies.contains(&13014)
            || actor
                .identity
                .xian_mo_temp_datas
                .get("13014")
                .copied()
                .unwrap_or(0)
                != slot as i64
        {
            return;
        }
        self.apply_physique_amount(actor_side, 2);
        let amount = self.actor(actor_side).core.physique / 7;
        self.gain_defense(actor_side, amount);
    }

    pub(super) fn apply_fumo_13017_before_star_hooks(
        &mut self,
        actor_side: crate::model::PlayerSide,
        slot: usize,
    ) {
        let actor = self.actor(actor_side);
        if !actor.identity.xian_mo_strategies.contains(&13017)
            || actor
                .identity
                .xian_mo_temp_datas
                .get("13017")
                .copied()
                .unwrap_or(0)
                != slot as i64
        {
            return;
        }
        let target = super::support::opponent_side(actor_side);
        self.add_actor_negative_status(target, 100, 1);
        let amount = self.negative_status_stack_count(target);
        if amount > 0 {
            self.gain_defense(actor_side, amount);
        }
    }

    fn apply_verified_xian_mo_first_slot_enchantments(
        &mut self,
        actor_side: crate::model::PlayerSide,
        card: &crate::model::CardDefinition,
        slot: usize,
    ) {
        let target = super::support::opponent_side(actor_side);
        for (id, key) in [
            (13001, "13001"),
            (13002, "13002"),
            (13004, "13004"),
            (13005, "13005"),
            (13007, "13007"),
            (13008, "13008"),
            (13009, "13009"),
            (13010, "13010"),
            (13011, "13011"),
            (13012, "13012"),
            (13013, "13013"),
            (13015, "13015"),
            (13016, "13016"),
            (13020, "13020"),
            (13018, "13018"),
            (13019, "13019"),
        ] {
            let actor = self.actor(actor_side);
            if !actor.identity.xian_mo_strategies.contains(&id)
                || actor
                    .identity
                    .xian_mo_temp_datas
                    .get(key)
                    .copied()
                    .unwrap_or(0)
                    != slot as i64
            {
                continue;
            }
            // Parameters from current XianMoStrategyConfig; all resource
            // changes use the same kernels as their Card_* counterparts.
            match id {
                13001 => {
                    self.actor_mut(actor_side).fate.next_damage_internal_injury += 3;
                }
                13002 => {
                    let mut cleared = 0;
                    for _ in 0..4 {
                        let selected = if self.decision_tape.is_empty()
                            && self.synthetic_seed_for(actor_side).is_some()
                        {
                            let present = self.negative_status_types_present(actor_side);
                            let options = if present.is_empty() {
                                vec![-1]
                            } else {
                                present
                            };
                            self.consume_required_decision_or_synthetic(
                                actor_side,
                                13002,
                                options,
                                |state, opts| {
                                    if opts == [-1] {
                                        Some(-1)
                                    } else {
                                        state.synthetic_pick(actor_side, 13002, opts)
                                    }
                                },
                            )
                            .unwrap_or(-1)
                        } else {
                            self.consume_card_param(actor_side)
                        };
                        if selected == -1 {
                            continue;
                        }
                        if !matches!(selected, 100..=105 | 367 | 393) {
                            self.missing_card_effect(
                                0,
                                0,
                                "xianMo strategy 13002 selected an unmodelled buff type",
                            );
                            return;
                        }
                        self.remove_actor_negative_status(actor_side, selected, 1);
                        cleared += 1;
                    }
                    if cleared < 4 {
                        self.modify_actor_hp(actor_side, (4 - cleared) * 2, false, false);
                    }
                }
                13004 => {
                    let amount = actor.turn.lose_hp_count * 25 / 100;
                    if amount > 0 {
                        self.modify_actor_max_hp(actor_side, amount);
                        self.modify_actor_hp(actor_side, amount, false, false);
                    }
                }
                13005 => {
                    let amount = 5 * super::support::wu_xing_count_in_deck(actor);
                    self.gain_defense(actor_side, amount);
                }
                13008 => {
                    self.gain_defense(actor_side, 3);
                    self.gain_temporary_guard(actor_side, 1);
                }
                13007 => {
                    self.actor_mut(target).fate.next_card_downgrade += 1;
                }
                13009 => {
                    self.gain_defense(actor_side, 10);
                    self.actor_mut(actor_side).sword.water_month_sword_formation += 2;
                }
                13010 => {
                    self.add_following_star_slots(actor_side, slot, 4);
                }
                13011 => {
                    if card.name.contains("金灵") {
                        self.gain_sharpness(actor_side, 4);
                    }
                    if card.name.contains("水灵") || card.name.contains("木灵") {
                        self.gain_anima(actor_side, 2);
                    }
                    if card.name.contains("火灵") || card.name.contains("土灵") {
                        self.gain_defense(actor_side, 8);
                    }
                }
                13013 => {
                    self.modify_hexagram(actor_side, 2);
                    let amount = self.actor(actor_side).astrology.hexagram;
                    self.modify_actor_max_hp(actor_side, amount);
                    self.modify_actor_hp(actor_side, amount, false, false);
                }
                13012 => {
                    self.modify_momentum_limit(actor_side, 1);
                    self.actor_mut(actor_side).beng.momentum_before_attack += 3;
                }
                13015 => {
                    self.modify_actor_hp(target, -6, false, false);
                    self.modify_actor_max_hp(target, -6);
                    self.modify_dream_mirage_value(
                        target,
                        super::cards_dream_mirage::DreamMirageValue::ConsumeNextCard,
                        1,
                    );
                }
                13016 => {
                    self.modify_sword_intent(actor_side, 2);
                    let amount = self.actor(actor_side).sword.sword_intent / 2;
                    if amount > 0 {
                        self.apply_damage(actor_side, amount, false, false, false);
                    }
                }
                13018 => {
                    if card.name.contains("水灵") {
                        self.modify_dream_mirage_value(
                            actor_side,
                            super::cards_dream_mirage::DreamMirageValue::ExtraWaterMomentumTurnEnd,
                            1,
                        );
                    }
                    if card.name.contains("木灵") && self.actor(actor_side).core.attack_bonus > 0
                    {
                        let transfer = self.actor(actor_side).core.attack_bonus.min(2);
                        self.actor_mut(actor_side).core.attack_bonus -= transfer;
                        self.actor_mut(actor_side).elements.wood_thorn += transfer;
                    }
                }
                13019 => {
                    let amount = self.negative_status_stack_count(actor_side) + 6;
                    self.modify_actor_hp(actor_side, amount, false, false);
                }
                13020 => {
                    self.actor_mut(actor_side).elements.xian_mo_ji_qu_xue = 50;
                }
                _ => unreachable!(),
            }
        }
    }

    pub(super) fn apply_xian_mo_13021_13023_first_use(
        &mut self,
        actor_side: crate::model::PlayerSide,
        slot: usize,
    ) {
        let target = super::support::opponent_side(actor_side);
        let in_free_window = |free_start: i64, free_len: i64, total: i64| -> bool {
            if free_len <= 0 {
                return true;
            }
            let (lo, hi) = if free_start >= 0 {
                (free_start, free_start + free_len - 1)
            } else {
                let end = total + free_start;
                (end - free_len + 1, end)
            };
            (slot as i64) >= lo && (slot as i64) <= hi
        };
        let fu_mo = |id: i64, strategies: &[i64], temps: &std::collections::BTreeMap<String, i64>| {
            strategies.contains(&id)
                && temps.get(&id.to_string()).copied().unwrap_or(0) == slot as i64
        };
        let (active, temps) = {
            let identity = &self.actor(actor_side).identity;
            (
                identity.xian_mo_strategies.clone(),
                identity.xian_mo_temp_datas.clone(),
            )
        };
        let unlock_grids = self.actor(actor_side).deck.active_slot_count as i64;
        if fu_mo(13021, &active, &temps) && in_free_window(-1, 2, unlock_grids) {
            self.modify_actor_hp(actor_side, 4, false, false);
            self.modify_star_chess_break(target, 1);
        }
        if fu_mo(13022, &active, &temps) && in_free_window(0, 6, unlock_grids) {
            self.actor_mut(actor_side).elements.metal_iron_bone += 1;
        }
        if fu_mo(13023, &active, &temps) && in_free_window(0, 6, unlock_grids) {
            self.actor_mut(actor_side).elements.water_stealth += 1;
        }
    }
}
