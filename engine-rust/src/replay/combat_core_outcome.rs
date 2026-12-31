use super::{ReplayPlayer, ReplayState, ReplaySummary, ReviveKind, ReviveReceipt};
use crate::model::PlayerSide;

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    pub(super) fn summary(
        &self,
        winner_side: PlayerSide,
        fixture: &crate::fixture::BattleFixtureView<'_>,
    ) -> ReplaySummary {
        let settled = self.settle_battle_life(winner_side, fixture);
        ReplaySummary {
            winner_side,
            actor_turn_count: self.actor_turn,
            hp_delta_p1_minus_p2: self.p1.core.hp - self.p2.core.hp,
            final_life: settled.as_ref().map(|outcome| outcome.final_life.clone()),
            life_damage: settled.as_ref().map(|outcome| outcome.dealt_signed),
            life_detail: settled.map(|outcome| outcome.detail),
            battle_end_intents: super::BattleEndIntents {
                p1: self.side_end_intents(
                    PlayerSide::P1,
                    &fixture.players.p1,
                ),
                p2: self.side_end_intents(
                    PlayerSide::P2,
                    &fixture.players.p2,
                ),
            },
        }
    }

    pub(super) fn exhaust_physical_card(&mut self, side: PlayerSide, index: usize, id: i64) {
        if self.effect_invocation_stack.iter().any(|frame| {
            frame.kind == super::effect_invocation::EffectInvocationKind::Temporary
        }) {
            return;
        }
        let actor = self.actor_mut(side);
        let Some(slot) = actor.deck.slots.get_mut(index) else { return };
        slot.skipped = true;
        // The fallback attack can later replace the combat card and clear
        // its skip flag. Keep the owner and grade until end-of-battle.
        if slot.card.id == id && slot.permanent_id == id {
            actor.chance.exhausted_slots.push((index, id));
        }
    }

    fn end_7011_neighbor_mask(actor: &super::ReplayPlayer) -> i64 {
        if !actor.identity.xian_mo_strategies.contains(&7011) {
            return 0;
        }
        let active = actor.deck.active_slot_count.min(actor.deck.slots.len());
        let mut has_cloud = false;
        let mut has_crazy = false;
        for i in 0..active {
            if super::support::normalized_base_id(actor.deck.slots[i].card.definition()) != 19 {
                continue;
            }
            for neighbor in [(i + 7) % 8, (i + 1) % 8] {
                if neighbor >= active {
                    continue;
                }
                let def = actor.deck.slots[neighbor].card.definition();
                if def.id == 0 {
                    continue;
                }
                has_cloud |= super::support::is_cloud_sword(actor, def);
                has_crazy |= super::support::is_frenzy_sword(actor, def);
            }
        }
        4 | i64::from(has_cloud) | (i64::from(has_crazy) << 1)
    }

    fn side_end_intents(
        &self,
        side: PlayerSide,
        initial: &crate::fixture::FixturePlayerView<'_>,
    ) -> super::SideEndIntents {
        let actor = self.actor(side);
        let initial_physique_cap = initial.permanent_buff_temp_datas.get("10024").copied().unwrap_or(0);
        let mut played: Vec<(i64, i64)> = actor
            .deck
            .slots
            .iter()
            .filter(|slot| slot.used)
            .map(|slot| {
                let def = slot.card.definition();
                (
                    super::support::normalized_base_id(def),
                    super::support::card_rarity(def),
                )
            })
            .collect();
        played.sort_unstable();
        let rewards = actor.chance.card_rewards;
        let report_rewards = rewards != super::CardRewards::default()
            || played.iter().any(|&(base, _)| matches!(base, 432 | 434));
        let (bases, stars): (Vec<i64>, Vec<i64>) = played.into_iter().unzip();
        let mut doubled = actor.chance.repeated_settle_plays.clone();
        doubled.sort_unstable();
        let (doubled_bases, doubled_stars): (Vec<i64>, Vec<i64>) = doubled.into_iter().unzip();
        super::SideEndIntents {
            played_base_ids: bases,
            played_card_stars: stars,
            doubled_effect_base_ids: doubled_bases,
            doubled_effect_stars: doubled_stars,
            jin_mao_shu_draws: actor.chance.jin_mao_shu.max(0),
            san_wei_huan_replace: actor.chance.san_wei_huan_replace.max(0),
            card_rewards: report_rewards.then_some(rewards),
            end_debuff_stacks: self.negative_status_stack_count(side),
            end_anima: actor.core.anima,
            end_hexagram: actor.astrology.hexagram,
            end_7110_upgrades: i64::from(actor.fate.xian_mo_7110_upgrades),
            end_7011_neighbor_mask: Self::end_7011_neighbor_mask(actor),
            end_physique: actor.core.physique,
            physique_cap_gain: actor.core.physique_limit - initial_physique_cap,
            permanent_changes: if initial.is_mirror {
                Vec::new()
            } else {
                actor
                    .deck
                    .slots
                    .iter()
                    .zip(initial.cards)
                    .enumerate()
                    .filter_map(|(index, (slot, card))| {
                        let next = if actor
                            .chance
                            .exhausted_slots
                            .contains(&(index, slot.permanent_id))
                        {
                            286
                        } else {
                            slot.permanent_id
                        };
                        (next != card.id).then_some((index, card.id, next))
                    })
                    .collect()
            },
            end_deck_ids: actor
                .deck
                .slots
                .iter()
                .take(actor.deck.active_slot_count)
                .map(|slot| slot.card.id)
                .collect(),
        }
    }

    fn settle_battle_life(
        &self,
        winner_side: PlayerSide,
        fixture: &crate::fixture::BattleFixtureView<'_>,
    ) -> Option<super::life_settle::LifeSettleOutcome> {
        let side_inputs = |index: usize| {
            let ctx = if index == 0 {
                &fixture.players.p1
            } else {
                &fixture.players.p2
            };
            let actor = if index == 0 { &self.p1 } else { &self.p2 };
            super::life_settle::LifeSettleSideInputs {
                talents: &ctx.talents,
                talent_temp_datas: &ctx.talent_temp_datas,
                fate_strategies: &ctx.fate_strategies,
                xian_mo_strategies: &ctx.xian_mo_strategies,
                permanent_buff_temp_datas: &ctx.permanent_buff_temp_datas,
                is_mirror: ctx.is_mirror,
                pre_battle_life: ctx.last_round_life,
                talent_resonance_id: ctx.talent_resonance_id,
                resonance_talent_flags: &ctx.resonance_talent_flags,
                battle_end_temp_life: actor.core.temp_life,
                battle_end_hp: actor.core.hp,
                battle_end_ci_nian_qu: actor.music.compassionate_tune.max(0),
            }
        };
        super::life_settle::settle_battle_life(&super::life_settle::LifeSettleInputs {
            round: self.battle_round,
            game_mode: fixture.source.as_ref().and_then(|s| s.game_mode),
            ranked_server_rules: self.ranked_server_rules,
            winner_side,
            p1: side_inputs(0),
            p2: side_inputs(1),
        })
    }

    pub(super) fn death_winner(&mut self) -> Option<PlayerSide> {
        if self.p1.core.hp > 0 && self.p2.core.hp > 0 {
            return None;
        }
        for side in [PlayerSide::P1, PlayerSide::P2] {
            if self.actor(side).core.hp <= 0 && self.actor(side).mirage_ronghui.pan_gu_fu > 0 {
                let value = self.actor(side).mirage_ronghui.pan_gu_fu;
                self.actor_mut(side).mirage_ronghui.pan_gu_fu = 0;
                self.modify_temp_life(side, -value);
            }
        }
        // Revive checks run in the original client's order and return typed
        // receipts; the outcome loop only needs the final alive/dead result
        // (the mutation-contract tests assert the receipts).
        let _ = (
            self.check_flame_soul_return(PlayerSide::P1),
            self.check_xian_mo_30017_revive(PlayerSide::P1),
            self.check_fire_phoenix_revive(PlayerSide::P1),
            self.check_nine_heavens_revive(PlayerSide::P1),
            self.check_qi_xing_jie_ming(PlayerSide::P1),
            self.check_flame_soul_return(PlayerSide::P2),
            self.check_xian_mo_30017_revive(PlayerSide::P2),
            self.check_fire_phoenix_revive(PlayerSide::P2),
            self.check_nine_heavens_revive(PlayerSide::P2),
            self.check_qi_xing_jie_ming(PlayerSide::P2),
        );
        if self.p1.core.hp > 0 && self.p2.core.hp > 0 {
            return None;
        }
        let p1_continues =
            self.check_last_stand(PlayerSide::P1) && self.p1.core.hp <= self.p2.core.hp;
        let p2_continues =
            self.check_last_stand(PlayerSide::P2) && self.p2.core.hp <= self.p1.core.hp;
        if !p1_continues && !p2_continues && (self.p1.core.hp <= 0 || self.p2.core.hp <= 0) {
            return Some(self.hp_winner());
        }
        None
    }

    pub(super) fn check_flame_soul_return(&mut self, side: PlayerSide) -> Option<ReviveReceipt> {
        if self.actor(side).core.hp > 0
            || self.actor(side).fate.flame_soul_return <= 0
            || self.actor(side).chance.cannot_revive > 0
        {
            return None;
        }
        let hp_before = self.actor(side).core.hp;
        let revived = if self.resonance_active(side, 48, 13) { 25 } else { 15 };
        let actor = self.actor_mut(side);
        actor.core.max_hp = revived;
        actor.core.hp = revived;
        actor.fate.flame_soul_return = 0;
        let receipt = ReviveReceipt {
            kind: ReviveKind::FlameSoulReturn,
            hp_after: actor.core.hp,
            max_hp_after: actor.core.max_hp,
        };
        self.record_mutation_receipt(
            side,
            super::ReplayMutationKind::Revive,
            "核心",
            "hp",
            "生命",
            hp_before,
            receipt.hp_after,
            receipt.hp_after - hp_before,
        );
        Some(receipt)
    }

    pub(super) fn check_xian_mo_30017_revive(
        &mut self,
        side: PlayerSide,
    ) -> Option<ReviveReceipt> {
        if self.actor(side).core.hp > 0
            || self.actor(side).fate.xian_mo_30017_revive <= 0
            || self.actor(side).chance.cannot_revive > 0
        {
            return None;
        }
        let hp_before = self.actor(side).core.hp;
        let actor = self.actor_mut(side);
        actor.core.max_hp = 5;
        actor.core.hp = 5;
        actor.fate.xian_mo_30017_revive = 0;
        let receipt = ReviveReceipt {
            kind: ReviveKind::XianMo30017,
            hp_after: actor.core.hp,
            max_hp_after: actor.core.max_hp,
        };
        self.record_mutation_receipt(
            side,
            super::ReplayMutationKind::Revive,
            "核心",
            "hp",
            "生命",
            hp_before,
            receipt.hp_after,
            receipt.hp_after - hp_before,
        );
        Some(receipt)
    }

    pub(super) fn check_fire_phoenix_revive(&mut self, side: PlayerSide) -> Option<ReviveReceipt> {
        let revive_hp = self.actor(side).fate.fire_phoenix_revive_hp;
        if self.actor(side).core.hp > 0
            || revive_hp <= 0
            || self.actor(side).chance.cannot_revive > 0
        {
            return None;
        }
        let hp_before = self.actor(side).core.hp;
        self.modify_actor_max_hp(side, revive_hp);
        let healing = revive_hp - self.actor(side).core.hp;
        self.modify_actor_hp(side, healing, false, false);
        self.actor_mut(side).fate.fire_phoenix_revive_hp = 0;
        let receipt = ReviveReceipt {
            kind: ReviveKind::FirePhoenix,
            hp_after: self.actor(side).core.hp,
            max_hp_after: self.actor(side).core.max_hp,
        };
        self.record_mutation_receipt(
            side,
            super::ReplayMutationKind::Revive,
            "核心",
            "hp",
            "生命",
            hp_before,
            receipt.hp_after,
            receipt.hp_after - hp_before,
        );
        Some(receipt)
    }

    pub(super) fn check_nine_heavens_revive(&mut self, side: PlayerSide) -> Option<ReviveReceipt> {
        if self.actor(side).core.hp > 0
            || self.actor(side).mirage_ronghui.nine_heavens_revive <= 0
            || self.actor(side).chance.cannot_revive > 0
        {
            return None;
        }
        let hp_before = self.actor(side).core.hp;
        if self.actor(side).core.max_hp <= 0 {
            self.modify_actor_max_hp(side, 1);
        }
        let healing = 64 - self.actor(side).core.hp;
        self.modify_actor_hp(side, healing, false, false);
        self.actor_mut(side).mirage_ronghui.nine_heavens_revive -= 1;
        let receipt = ReviveReceipt {
            kind: ReviveKind::NineHeavens,
            hp_after: self.actor(side).core.hp,
            max_hp_after: self.actor(side).core.max_hp,
        };
        self.record_mutation_receipt(
            side,
            super::ReplayMutationKind::Revive,
            "核心",
            "hp",
            "生命",
            hp_before,
            receipt.hp_after,
            receipt.hp_after - hp_before,
        );
        Some(receipt)
    }

    // / 七星借命 FateStrategy 436（BattleExecuter.CharacterResurrectionCheckAsync
    // / 起）：战斗中首次生命 ≤ 0 且持有 QiXingJieMing 标记时，失去所有
    // / 卦象与星力，每失去 1 点按标记值（otherParams[0]=3）加生命及上限。
    // / 若转换后生命 > 0 则继续战斗（oracle 锚点：mirror-32219000-human-01
    // / pa_f9d9294f cp14→15：p1 星力 5 → 生命 -3 → +15 上限/生命
    // / → 12，随后内伤 -2 → 10，turn15 七星定魂继续）。
    pub(super) fn check_qi_xing_jie_ming(&mut self, side: PlayerSide) -> Option<ReviveReceipt> {
        if self.actor(side).core.hp > 0
            || self.actor(side).fate.qi_xing_jie_ming <= 0
            || self.actor(side).chance.cannot_revive > 0
        {
            return None;
        }
        let conversion = (self.actor(side).astrology.hexagram
            + self.actor(side).astrology.star_power)
            * self.actor(side).fate.qi_xing_jie_ming;
        self.actor_mut(side).fate.qi_xing_jie_ming = 0;
        if conversion > 0 {
            let hp_before = self.actor(side).core.hp;
            self.actor_mut(side).astrology.hexagram = 0;
            self.remove_all_star_power_for_qi_xing_jie_ming(side);
            self.modify_actor_max_hp(side, conversion);
            self.modify_actor_hp(side, conversion, false, false);
            let receipt = ReviveReceipt {
                kind: ReviveKind::QiXingJieMing,
                hp_after: self.actor(side).core.hp,
                max_hp_after: self.actor(side).core.max_hp,
            };
            self.record_mutation_receipt(
                side,
                super::ReplayMutationKind::Revive,
                "核心",
                "hp",
                "生命",
                hp_before,
                receipt.hp_after,
                receipt.hp_after - hp_before,
            );
            return Some(receipt);
        }
        None
    }

    pub(super) fn check_last_stand(&mut self, side: PlayerSide) -> bool {
        if self.actor(side).core.hp <= 0 && self.actor(side).fate.last_stand_intent > 0 {
            let actor = self.actor_mut(side);
            actor.fate.last_stand_unyielding += 1;
            actor.fate.last_stand_intent = 0;
        }
        self.actor(side).fate.last_stand_unyielding > 0
    }

    pub(super) fn hp_winner(&self) -> PlayerSide {
        if self.p1.core.hp == self.p2.core.hp {
            self.first_player
        } else if self.p1.core.hp > self.p2.core.hp {
            PlayerSide::P1
        } else {
            PlayerSide::P2
        }
    }

    #[inline(always)]
    pub(super) fn actor(&self, side: PlayerSide) -> &ReplayPlayer {
        match side {
            PlayerSide::P1 => &self.p1,
            PlayerSide::P2 => &self.p2,
        }
    }

    #[inline(always)]
    pub(super) fn actor_mut(&mut self, side: PlayerSide) -> &mut ReplayPlayer {
        match side {
            PlayerSide::P1 => &mut self.p1,
            PlayerSide::P2 => &mut self.p2,
        }
    }
}
