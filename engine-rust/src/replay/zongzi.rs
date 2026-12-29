//! Hidden Dragon Boat Festival cards. This module only executes cards already
//! in a fixture or selected by a recorded effect. It never extends a draw pool.

use super::flow_card_effect::{param0, param1, param2};
use super::{ReplayPlayer, ReplayState};
use crate::model::{CardDefinition, PlayerSide};

#[derive(Clone, Debug, Default)]
pub(super) struct ZongziState {
    pub(super) consecutive_sweet: i64,
    pub(super) sweet_used: i64,
    pub(super) savory_used: i64,
    pub(super) sweet_anima: i64,
    pub(super) savory_hp: i64,
    pub(super) grain_anima: i64,
    pub(super) grain_hp: i64,
    pub(super) ham_hp: i64,
    pub(super) plum_repeat: i64,
    pub(super) healing_chase: i64,
}

// Subcategory.TianZong / XianZong from the original tables. White zongzi,
// the trial, and 399 have neither tag. 395 is handled in cards_dream_mirage.
pub(super) fn sweet(base: i64) -> bool {
    matches!(base, 83..=97 | 301 | 303 | 395 | 397)
}

pub(super) fn savory(base: i64) -> bool {
    matches!(base, 98..=112 | 302 | 306 | 393 | 394 | 398)
}

impl ReplayPlayer {
    pub(super) fn zongzi_buff_count(&self) -> i64 {
        // CardActionBase.GetZongZiBuff: 100, 248, 392, 393.
        self.status.internal_injury
            + self.status.recovery
            + self.hp_mutation.appetite
            + self.status.lost_mind
    }
}

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    pub(super) fn zongzi_before_card(&mut self, side: PlayerSide, base: i64) {
        if sweet(base) {
            let amount = self.actor(side).zongzi.sweet_anima;
            if amount > 0 {
                self.gain_anima(side, amount);
            }
        } else if savory(base) {
            let amount = self.actor(side).zongzi.savory_hp;
            if amount > 0 {
                self.modify_actor_hp(side, amount, false, false);
            }
        }
    }

    pub(super) fn zongzi_after_card(&mut self, side: PlayerSide, card: &CardDefinition, base: i64) {
        // 86, 92 and 394 use earlier plays, not the card being executed.
        if sweet(base) {
            let z = &mut self.actor_mut(side).zongzi;
            z.consecutive_sweet += 1;
            z.sweet_used += 1;
        } else {
            self.actor_mut(side).zongzi.consecutive_sweet = 0;
            if savory(base) {
                self.actor_mut(side).zongzi.savory_used += 1;
            }
        }
        let actor = self.actor(side);
        if actor.zongzi.healing_chase > 0
            && actor.dream_mirage.turn_hp_gained > 0
            && actor.turn.extra_actions <= 0
            && !card.action_again.unwrap_or(false)
            && actor.turn.action_again_count < self.dream_mirage_action_again_limit(side)
        {
            self.actor_mut(side).zongzi.healing_chase -= 1;
            self.modify_extra_actions(side, 1);
        }
    }

    pub(super) fn zongzi_ham_heal(&mut self, side: PlayerSide, stacks: i64) {
        let per_stack = self.actor(side).zongzi.ham_hp;
        if stacks > 0 && per_stack > 0 {
            self.modify_actor_hp(side, stacks * per_stack, false, false);
        }
    }

    fn pay_one_zongzi_anima(&mut self, side: PlayerSide) -> bool {
        self.try_cost_anima(side, 1)
            || (self.actor(side).identity.talent_resonance_id == Some(50)
                && self.try_pay_ling_yong_bu_jue_anima_shortage(side, 1))
    }

    pub(super) fn apply_event_zongzi(
        &mut self,
        side: PlayerSide,
        card: &CardDefinition,
        slot: usize,
        base: i64,
    ) -> Option<bool> {
        let heal = |s: &mut Self, hp| {
            s.modify_actor_hp(side, hp, false, false);
        };
        let a = param0(card);
        let b = param1(card);
        let c = param2(card);
        match base {
            83 | 113 => heal(self, a),
            84 => {
                self.apply_configured_anima(side, card);
                heal(self, a);
            }
            85 => {
                heal(self, a);
                self.actor_mut(side).status.recovery += b;
            }
            86 => heal(self, a + self.actor(side).zongzi.sweet_used * b),
            87 => {
                self.apply_configured_anima(side, card);
                heal(self, self.actor(side).core.anima);
            }
            88 => {
                self.apply_configured_anima(side, card);
                heal(self, a + self.actor(side).core.anima * b);
                self.add_actor_negative_status(side, 393, c);
            }
            89 => {
                heal(self, a);
                self.actor_mut(side).zongzi.sweet_anima += b;
                self.actor_mut(side).zongzi.savory_hp += c;
            }
            90 => {
                let count = self.actor(side).zongzi_buff_count() + self.actor(side).core.anima;
                heal(self, a + count * b);
            }
            91 => {
                let injury = self.actor(side).status.internal_injury;
                let stagnation = self.actor(side).status.lost_mind;
                self.remove_actor_negative_status(side, 100, injury);
                self.remove_actor_negative_status(side, 393, stagnation);
                heal(self, a + (injury + stagnation) * b);
            }
            92 => {
                heal(self, a);
                let earlier = self.actor(side).zongzi.sweet_used;
                if earlier > 0 {
                    heal(self, b * earlier);
                    self.gain_anima(side, c * earlier);
                }
            }
            93 => {
                self.apply_configured_anima(side, card);
                self.add_actor_negative_status(side, 393, a);
            }
            95 => {
                self.apply_configured_anima(side, card);
                self.actor_mut(side).zongzi.grain_anima += a;
                self.actor_mut(side).zongzi.grain_hp += b;
            }
            96 => {
                let anima = self.actor(side).core.anima;
                self.spend_anima_up_to(side, anima);
                heal(self, a + b * anima);
            }
            97 => {
                self.actor_mut(side).status.recovery += a;
                let actor = self.actor(side);
                let hp = b + (actor.status.recovery + actor.hp_mutation.appetite) * c;
                heal(self, hp);
            }
            98 | 106 => {
                self.apply_configured_anima(side, card);
                heal(self, a);
                if base == 106 {
                    self.actor_mut(side).hp_mutation.appetite += b;
                }
                self.add_actor_negative_status(side, 100, b);
            }
            99 => {
                heal(self, a);
                if self.pay_one_zongzi_anima(side) {
                    heal(self, b);
                }
            }
            101 => {
                self.actor_mut(side).hp_mutation.appetite += a;
                heal(self, b);
            }
            104 => {
                heal(self, a);
                self.add_actor_negative_status(side, 100, b);
            }
            105 | 108 => {
                // The 105 decision is only present after a successful payment.
                if base == 105 && self.pay_one_zongzi_anima(side) {
                    let status = self.consume_card_param(side);
                    if status != -1 {
                        if !matches!(status, 100..=105 | 367 | 393) {
                            self.missing_card_effect(card.id, base, "invalid zongzi debuff type");
                            return Some(false);
                        }
                        self.remove_actor_negative_status(side, status, 1);
                        self.actor_mut(side).hp_mutation.appetite += 1;
                    }
                }
                for _ in 0..a {
                    heal(self, b);
                }
            }
            107 => {
                heal(self, a);
                self.actor_mut(side).hp_mutation.immortal_egg_yolk_zongzi += b;
            }
            109 => {
                heal(self, a);
                self.actor_mut(side).hp_mutation.appetite += b;
                self.actor_mut(side).astrology.star_chess_break += c;
            }
            110 => {
                for _ in 0..a {
                    let count = self.negative_status_stack_count(side)
                        + self.actor(side).hp_mutation.appetite;
                    heal(self, b + count * c);
                }
            }
            111 => {
                heal(self, a);
                self.actor_mut(side).zongzi.plum_repeat += 1;
            }
            112 => {
                self.add_actor_negative_status(side, 100, a);
                if b > 0 {
                    let gain = self.negative_status_stack_count(side) / b;
                    self.gain_anima(side, gain);
                    heal(self, gain * c);
                }
            }
            114 => {
                let target = super::support::opponent_side(side);
                let max_hp = self.actor(target).core.max_hp;
                self.modify_actor_hp(target, -max_hp, false, false);
            }
            301 => self.actor_mut(side).zongzi.healing_chase += a,
            302 => self.actor_mut(side).hp_mutation.appetite += a,
            303 => {
                self.apply_configured_anima(side, card);
                heal(self, b);
                if a > 0 {
                    self.actor_mut(side).status.recovery += self.actor(side).core.anima / a;
                }
            }
            306 => {
                heal(self, b);
                self.actor_mut(side).zongzi.ham_hp += a;
            }
            393 => {
                let count = self.negative_status_stack_count(side);
                if count > 0 {
                    self.reduce_all_actor_negative_statuses(side, count);
                    heal(self, count * a);
                    self.actor_mut(side).status.recovery += count * b;
                }
            }
            394 => {
                for _ in 0..self.actor(side).zongzi.savory_used {
                    heal(self, a);
                }
            }
            397 => {
                self.gain_agility(side, a);
                heal(self, b + self.actor(side).core.anima * c);
            }
            398 => {
                self.apply_configured_anima(side, card);
                heal(self, b);
                if a > 0 {
                    let stacks = self.actor(side).core.anima / a;
                    self.actor_mut(side).hp_mutation.appetite += stacks;
                    self.add_actor_negative_status(side, 100, stacks);
                }
            }
            399 => {
                heal(self, self.actor(side).core.max_hp * a / 100);
                if !self.effect_invocation_stack.iter().any(|frame| {
                    frame.kind == super::effect_invocation::EffectInvocationKind::Temporary
                }) {
                    if let Some(physical) = self.actor_mut(side).deck.slots.get_mut(slot) {
                        physical.skipped = true;
                    }
                }
            }
            _ => return None,
        }
        Some(false)
    }
}
