//! XianMo 310xx/350xx strategy legs (build 27200831).
//!
//! Split out of `xian_mo.rs` to keep that file under the 2000-line hard
//! gate; the functions here are the 310xx/350xx pieces carved from the
//! after-card, battle-start and on-play-card sequences.

impl<const OBSERVE: bool> super::ReplayState<OBSERVE> {
    pub(super) fn xian_mo_31001_is_frenzy_sword(
        &self,
        side: crate::model::PlayerSide,
        card: &crate::model::CardDefinition,
    ) -> bool {
        if super::support::is_frenzy_sword_for_actor(self.actor(side), card) {
            return true;
        }
        let actor = self.actor(side);
        let base = super::support::normalized_base_id(card);
        if actor.identity.xian_mo_strategies.contains(&31001) {
            if let Some(round) = self.battle_round {
                if round >= 6 {
                    let count = if round >= 99 { 4 } else { 2 };
                    return actor.deck.slots.iter().take(count).enumerate().any(|(index, slot)| {
                        // A temporary card can occupy its caller's grid during execution.
                        // Read the outer physical identity even for nested copies.
                        if self.ranked_server_rules {
                            if let Some(frame) = self.effect_invocation_stack.iter().find(|frame| {
                                frame.kind == super::effect_invocation::EffectInvocationKind::Temporary
                                    && frame.physical.actor_side == side
                                    && frame.physical.slot == index
                            }) {
                                let equipped = &frame.physical.card;
                                return equipped.card_id != 0
                                    && equipped.base_id == base
                                    && super::support::is_sword_identity(actor, equipped.card_id, &equipped.name);
                            }
                        }
                        slot.card.id != 0
                            && super::support::normalized_base_id(&slot.card) == base
                            && super::support::is_sword_card(actor, &slot.card)
                    });
                }
            }
        }
        false
    }

    pub(super) fn xian_mo_31022_gain(&mut self, side: crate::model::PlayerSide, delta: i64) -> i64 {
        if delta > 0 && self.is_xian_mo_effective(side, 31022, 8) {
            delta + ((delta * 20) as f32 / 100.0).ceil() as i64
        } else {
            delta
        }
    }

    fn marked_grid_param(
        &mut self,
        side: crate::model::PlayerSide,
        strategy: i64,
        source: i64,
        used: bool,
    ) -> i64 {
        use super::original_config as cfg;
        // CardActionBase.GetNextParam runs on every visit, including the zero
        // sentinel. Never replace an observed parameter or infer one in strict replay.
        if !self.decision_tape.is_empty() || self.synthetic_seed_for(side).is_none() {
            return self.consume_card_param(side);
        }
        let options = if used {
            vec![0]
        } else if strategy == 35002 {
            vec![1]
        } else if let (Some(sect), Some(realm)) = (
            self.actor(side)
                .identity
                .character_id
                .and_then(cfg::sect_name_of_character),
            cfg::original_card_realm_level(source),
        ) {
            // 35001: estimate the pool from the caster's sect and the marked
            // card's realm and rank. The server's sampling weights are unknown.
            let candidates: Vec<i64> = cfg::synthetic_sect_card_ids(sect)
                .into_iter()
                .filter(|&id| {
                    cfg::original_card_realm_level(id) == Some(realm)
                        && cfg::original_config_rarity(id) == cfg::original_config_rarity(source)
                        && !cfg::original_card_is_hidden_or_mi_shu(id)
                        && cfg::catalog_card(id).is_some_and(|c| {
                            matches!(
                                c.definition.card_type.as_ref().map(|t| t.value),
                                None | Some(0 | 3)
                            )
                        })
                })
                .collect();
            // FanXu has no ordinary, non-hidden sect cards in this catalog.
            // Seeded simulation treats the empty legal draw as no extra card,
            // matching the client's non-positive parameter branch. An observed
            // tape always takes precedence; this is not a server receipt.
            if candidates.is_empty() && realm == 6 { vec![0] } else { candidates }
        } else {
            Vec::new()
        };
        self.consume_required_decision_or_synthetic(side, strategy, options, |s, ids| {
            s.synthetic_pick(side, strategy, ids)
        })
        .unwrap_or(-1)
    }

    pub(super) fn apply_xian_mo_350xx_chain(
        &mut self,
        actor_side: crate::model::PlayerSide,
        card: &crate::model::CardDefinition,
        slot: usize,
        repetition_ctx: &super::flow::EffectRepetitionContext<'_>,
        repetition_index: i64,
        effect_card: &super::RuntimeCard,
    ) -> Option<bool> {
        let (has_35001, has_35002, has_35003) = {
            let strategies = &self.actor(actor_side).identity.xian_mo_strategies;
            (
                strategies.contains(&35001),
                strategies.contains(&35002),
                strategies.contains(&35003),
            )
        };
        if !has_35001 && !has_35002 && !has_35003 {
            return None;
        }
        let fu_mo_grid = |state: &Self, id: i64| -> i64 {
            state
                .actor(actor_side)
                .identity
                .xian_mo_temp_datas
                .get(&id.to_string())
                .copied()
                .unwrap_or(0)
        };
        let mut rerun_result = None;
        if has_35002
            && slot as i64 == fu_mo_grid(self, 35002)
            && self.marked_grid_param(actor_side, 35002, card.id, repetition_ctx.was_slot_used) == 1
        {
            let rerun_action_again = self.execute_selected_card_effect_repetition(
                actor_side,
                repetition_ctx,
                effect_card,
                repetition_index,
                super::effect_invocation::EffectInvocationKind::Repeated,
            );
            rerun_result = Some(rerun_action_again);
        }
        if has_35001 && slot as i64 == fu_mo_grid(self, 35001) {
            let dst =
                self.marked_grid_param(actor_side, 35001, card.id, repetition_ctx.was_slot_used);
            if dst > 0 {
                self.execute_xian_mo_ke_wen_extra_card(actor_side, slot, dst);
            }
        }
        if has_35003 && slot as i64 == fu_mo_grid(self, 35003) {
            // CardActionBase.cs:1361 consumes a parameter on every marked play.
            // Only the first use selects a hand card. Preserve duplicate slots.
            let hand = self.opening_hand(actor_side);
            let options = if repetition_ctx.was_slot_used || hand.is_empty() {
                vec![-1]
            } else if hand.iter().any(|&id| id <= 0) {
                Vec::new() // A hand-size placeholder cannot specify the extra card.
            } else {
                hand.clone()
            };
            let dst = self
                .consume_required_decision_or_synthetic(actor_side, 35003, options, |s, cards| {
                    s.synthetic_pick(actor_side, 35003, cards)
                })
                .unwrap_or(-1);
            if dst > 0 {
                self.execute_xian_mo_ke_wen_extra_card(actor_side, slot, dst);
            }
        }
        rerun_result
    }

    fn execute_xian_mo_ke_wen_extra_card(
        &mut self,
        actor_side: crate::model::PlayerSide,
        outer_slot: usize,
        extra_card_id: i64,
    ) {
        let Some(mut selected) = super::original_config::original_card_definition(extra_card_id)
        else {
            self.missing_decision("xianMo 350xx keWen extra card definition");
            return;
        };
        if super::support::normalized_base_id(&selected) == 19 {
            let actor = self.actor(actor_side);
            selected = super::support::adapt_cheng_xin_card(
                selected,
                &actor.identity.talents,
                actor.identity.sword_forging_attack,
                actor.identity.permanent_attack_bonus,
            );
        }
        let temp_action_again = self.apply_temporary_card_effect_with_body_grid(
            actor_side,
            &selected,
            super::effect_invocation::TemporaryInvocationSpec {
                physical_slot: outer_slot,
                invocation_slot: outer_slot,
                had_used_source:
                    super::effect_invocation::TemporaryHadUsedSource::PhysicalAtEntry,
                deck_identity_mode:
                    super::effect_invocation::TemporaryDeckIdentityMode::ReplaceWithEffective,
                inherit_parent_beng_quan: true,
                grid_number: -1,
            },
            Some(outer_slot as i64),
        );
        // ExecuteKeWenExtraCard reads the temp card's post-body
        // cardConfig.actionAgain (CardActionBase.cs:3110), i.e. the frozen
        // dynamic flag, not the printed config flag.
        if temp_action_again {
            self.modify_extra_actions(actor_side, 1);
        }
    }
}

impl<const OBSERVE: bool> super::ReplayState<OBSERVE> {
    pub(super) fn apply_xian_mo_310xx_on_play(
        &mut self,
        actor_side: crate::model::PlayerSide,
        card: &crate::model::CardDefinition,
        is_temporary: bool,
    ) {
        if card.name.contains("猫")
            && self
                .actor(actor_side)
                .identity
                .xian_mo_strategies
                .contains(&31007)
        {
            let amount = if self.is_xian_mo_effective(actor_side, 31007, 14) {
                2
            } else {
                1
            };
            self.add_actor_negative_status(
                super::support::opponent_side(actor_side),
                105,
                amount,
            );
        }
        if !is_temporary
            && self.is_xian_mo_effective(actor_side, 31013, 8)
            && super::original_config::original_card_realm_level(card.id).is_some_and(|level| level <= 2)
        {
            self.modify_dream_mirage_value(
                super::support::opponent_side(actor_side),
                super::cards_dream_mirage::DreamMirageValue::SnakeShadow,
                1,
            );
        }
        if card.anima.unwrap_or(0) < 0 && self.is_xian_mo_effective(actor_side, 31037, 10) {
            self.modify_momentum(actor_side, 2);
        }
        if !is_temporary
            && self.is_xian_mo_effective(actor_side, 31044, 11)
            && super::original_config::original_card_has_hp_gain(card.id)
        {
            self.actor_mut(actor_side).status.recovery += 1;
        }
        if self.is_xian_mo_effective(actor_side, 31045, 8) {
            let hp_cost = card.hp_cost.unwrap_or(0);
            if hp_cost > 0 {
                let damage = hp_cost / 2;
                if damage > 0 {
                    self.apply_damage(actor_side, damage, false, false, false);
                }
            }
        }
        if super::support::normalized_base_id(card) == 381
            && card.rarity.unwrap_or(0) >= 1
            && self.is_xian_mo_effective(actor_side, 31047, 12)
        {
            self.apply_physique_amount(actor_side, 3);
            self.gain_attack_bonus(actor_side, 1);
        }
    }

    pub(super) fn apply_xian_mo_310xx_after_enchantments(
        &mut self,
        actor_side: crate::model::PlayerSide,
        card: &crate::model::CardDefinition,
        slot: usize,
        is_temporary: bool,
    ) {
        if super::original_config::original_card_realm_level(card.id) == Some(5)
            && self.is_xian_mo_effective(actor_side, 31018, 11)
        {
            self.gain_anima(actor_side, 1);
        }
        if super::original_config::original_card_desc_contains_rear_move_word(card.id)
            && self.is_xian_mo_effective(actor_side, 31023, 10)
        {
            let foe = super::support::opponent_side(actor_side);
            let stacks = self.actor(foe).status.internal_injury.max(0);
            if stacks > 0 {
                self.modify_actor_hp(foe, -stacks, false, false);
            }
        }
        if card.name.contains("印")
            && self.actor(actor_side).identity.xian_mo_strategies.contains(&7152)
        {
            self.gain_anima(actor_side, 1);
        }
        if self
            .actor(actor_side)
            .identity
            .xian_mo_strategies
            .contains(&31025)
            && !is_temporary
            && self.actor(actor_side).identity.xian_mo_temp_datas.get("31025").copied().unwrap_or(0)
                == slot as i64
        {
            for element in super::support::elements_in_card_name(card) {
                self.add_direct_element_activation(actor_side, element);
            }
            let mut damage = 3i64;
            if self.is_xian_mo_effective(actor_side, 31025, 13) {
                let elems = &self.actor(actor_side).elements;
                let active_total = elems.activated_metal.max(0)
                    + elems.activated_wood.max(0)
                    + elems.activated_water.max(0)
                    + elems.activated_fire.max(0)
                    + elems.activated_earth.max(0);
                damage += active_total * 3;
            }
            if damage > 0 {
                self.apply_damage(actor_side, damage, false, false, false);
            }
        }
        if self.is_xian_mo_effective(actor_side, 31028, 8)
            && !is_temporary
            && super::support::is_five_element_card(card)
        {
            let count = self
                .actor(actor_side)
                .deck
                .active_slot_count
                .min(self.actor(actor_side).deck.slots.len())
                .max(1);
            let step = if self.actor(actor_side).fate.reverse_card_direction > 0 {
                -1i64
            } else {
                1i64
            };
            let next_slot = (slot as i64 + step).rem_euclid(count as i64) as usize;
            if let Some(next_card) = self
                .actor(actor_side)
                .deck
                .slots
                .get(next_slot)
                .map(|slot_state| slot_state.card.definition().clone())
            {
                if xian_mo_wu_xing_ke_zhi_name(&card.name, &next_card.name) {
                    for element in super::support::elements_in_card_name(card) {
                        self.add_direct_element_activation(actor_side, element);
                    }
                    for element in super::support::elements_in_card_name(&next_card) {
                        self.add_direct_element_activation(actor_side, element);
                    }
                    self.gain_defense(actor_side, 1);
                }
            }
        }
        if self.is_xian_mo_effective(actor_side, 31034, 11) {
            let base_id = super::support::normalized_base_id(card);
            if (7_000_068..=7_000_072).contains(&base_id)
                && super::support::wu_xing_count_in_deck(self.actor(actor_side)) == 1
            {
                self.modify_extra_actions(actor_side, 1);
            }
        }
    }

    pub(super) fn apply_xian_mo_310xx_battle_start(
        &mut self,
        actor_side: crate::model::PlayerSide,
        player: &crate::fixture::FixturePlayerView<'_>,
    ) {
        if self.is_xian_mo_effective(actor_side, 31004, 10) {
            self.gain_defense(actor_side, 5);
            self.upgrade_first_battle_deck_card(actor_side, |card| card.name.contains("剑阵"));
        }
        if self.is_xian_mo_effective(actor_side, 31010, 6) {
            let talents = self.actor(actor_side).identity.talents.clone();
            if talents.contains(&10_096) {
                self.actor_mut(actor_side).sword.frenzy_sword += 1;
            } else if talents.contains(&20_096) {
                self.gain_cloud_chain(actor_side, 2);
            } else if talents.contains(&30_096) {
                self.actor_mut(actor_side).fate.next_card_temporary_upgrade += 1;
            }
        }
        if player.xian_mo_strategies.contains(&31021) {
            let count = self
                .actor(actor_side)
                .deck
                .slots
                .iter()
                .filter(|slot| {
                    super::original_config::original_config_rarity(slot.card.id) == 2
                        && super::original_config::original_card_desc_contains_hexagram_word(
                            slot.card.id,
                        )
                })
                .count() as i64;
            if count > 0 {
                self.actor_mut(actor_side).formations.six_yao_formation += count;
            }
        }
        if self.is_xian_mo_effective(actor_side, 31027, 12) {
            self.upgrade_first_battle_deck_card(actor_side, |card| card.name.contains("混元"));
        }
        if self.is_xian_mo_effective(actor_side, 31029, 11) {
            let count = super::support::wu_xing_count_in_deck(self.actor(actor_side));
            if count > 0 {
                self.gain_anima(actor_side, count);
            }
        }
        if player.xian_mo_strategies.contains(&31030) {
            match self.battle_round {
                Some(round) if round >= 11 => {
                    self.actor_mut(actor_side).elements.spring_flow += 1;
                }
                Some(_) => {}
                None => {
                    self.missing_card_effect(0, 0, "xianMo strategy 31030 missing original round");
                }
            }
        }
        if player.xian_mo_strategies.contains(&31031) {
            self.add_direct_element_activation(actor_side, super::Element::Water);
        }
        if player.xian_mo_strategies.contains(&31032) {
            self.add_direct_element_activation(actor_side, super::Element::Wood);
        }
        if self.is_xian_mo_effective(actor_side, 31034, 11)
            && super::support::wu_xing_count_in_deck(self.actor(actor_side)) == 1
        {
            self.upgrade_first_battle_deck_card(actor_side, |card| card.name.contains("秘印"));
        }
        if player.xian_mo_strategies.contains(&31043) {
            self.modify_momentum_limit(actor_side, 6);
        }
    }

    pub(super) fn apply_xian_mo_31002_before_after_card_followups(
        &mut self,
        side: crate::model::PlayerSide,
        card: &crate::model::CardDefinition,
    ) {
        if super::support::normalized_base_id(card) == 1000063
            && self
                .actor(side)
                .identity
                .xian_mo_strategies
                .contains(&31002)
        {
            let anima = self.actor(side).core.anima.max(0);
            if anima > 0 {
                self.gain_defense(side, anima);
            }
            if self.is_xian_mo_effective(side, 31002, 13) {
                let damage = anima;
                if damage > 0 {
                    self.apply_damage(side, damage, false, false, false);
                }
            }
        }
    }

    pub(super) fn apply_xian_mo_310xx_after_card(
        &mut self,
        side: crate::model::PlayerSide,
        card: &crate::model::CardDefinition,
        is_temporary: bool,
    ) {
        if super::support::normalized_base_id(card) == 73
            && !is_temporary
            && self.is_xian_mo_effective(side, 31042, 12)
        {
            let amount = 2 * self.negative_status_stack_count(side);
            if amount > 0 {
                self.modify_actor_max_hp(side, amount);
                self.modify_actor_hp(side, amount, false, false);
            }
        }
        if !is_temporary && self.is_xian_mo_effective(side, 31033, 6) {
            let base_id = super::support::normalized_base_id(card);
            if matches!(base_id, 7_000_009 | 7_000_069) {
                let anima = self.actor(side).core.anima.max(0);
                if anima > 0 {
                    self.gain_defense(side, anima);
                    let foe = super::support::opponent_side(side);
                    self.modify_actor_hp(foe, -anima, false, false);
                    self.modify_actor_max_hp(foe, -anima);
                }
            }
        }
    }

    pub(super) fn apply_xian_mo_normal_attack_before_enchantments(
        &mut self,
        actor_side: crate::model::PlayerSide,
        card: &crate::model::CardDefinition,
        slot: usize,
        is_temporary: bool,
    ) {
        if super::support::is_pu_tong_gong_ji_base_id(super::support::normalized_base_id(card)) {
            if self
                .actor(actor_side)
                .identity
                .xian_mo_strategies
                .contains(&5004)
            {
                self.gain_agility(actor_side, 14);
            }
            let guard = self.actor(actor_side).fate.normal_attack_guard_and_exhaust;
            if guard > 0 {
                self.actor_mut(actor_side)
                    .fate
                    .normal_attack_guard_and_exhaust = 0;
                self.gain_guard(actor_side, guard);
                if !is_temporary {
                    self.actor_mut(actor_side).deck.slots[slot].skipped = true;
                }
            }
            let bonus = self.actor(actor_side).fate.normal_attack_bonus_and_exhaust;
            if bonus > 0 {
                self.actor_mut(actor_side)
                    .fate
                    .normal_attack_bonus_and_exhaust = 0;
                self.gain_attack_bonus(actor_side, bonus);
                if !is_temporary {
                    self.actor_mut(actor_side).deck.slots[slot].skipped = true;
                }
            }
            if self
                .actor(actor_side)
                .identity
                .xian_mo_strategies
                .contains(&5011)
                && self.actor(actor_side).fate.xian_mo_5011_pending_pu_gong > 0
            {
                self.actor_mut(actor_side).fate.xian_mo_5011_pending_pu_gong = 0;
                let target = super::support::opponent_side(actor_side);
                self.add_actor_negative_status(target, 101, 3);
                self.add_actor_negative_status(target, 103, 1);
                if !is_temporary {
                    self.actor_mut(actor_side).deck.slots[slot].skipped = true;
                }
            }
        }
    }
}

fn xian_mo_wu_xing_ke_zhi_name(first: &str, second: &str) -> bool {
    (first.contains("金灵") && second.contains("木灵"))
        || (first.contains("木灵") && second.contains("土灵"))
        || (first.contains("土灵") && second.contains("水灵"))
        || (first.contains("水灵") && second.contains("火灵"))
        || (first.contains("火灵") && second.contains("金灵"))
}
