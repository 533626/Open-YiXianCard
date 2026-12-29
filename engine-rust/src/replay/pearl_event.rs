//! Hidden event cards. Only an explicit deck or a recorded decision supplies these.
use super::effect_invocation::EffectInvocationKind;
use super::flow_card_effect::{param0, param1, param2};
use super::original_config::{
    can_upgrade_original_battle_deck_card, original_card_career, original_card_sect_name,
    sect_name_of_character,
};
use super::support::{active_neighbor_card, normalized_base_id, opponent_side};
use super::ReplayState;
use crate::model::{CardDefinition, PlayerSide};

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    pub(super) fn apply_pearl_event(
        &mut self,
        side: PlayerSide,
        card: &CardDefinition,
        slot: usize,
        was_used: bool,
        id: i64,
    ) -> Option<bool> {
        let foe = opponent_side(side);
        let physical = !self
            .effect_invocation_stack
            .iter()
            .any(|frame| frame.kind == EffectInvocationKind::Temporary);
        match id {
            40 => {
                let bonus = self.actor(foe).status.internal_injury.max(0) * param0(card);
                return Some(self.attack_by_config(side, card, bonus, slot));
            }
            41 | 80 => {
                self.actor_mut(side).fate.exorcism += param0(card);
                if id == 41 {
                    self.modify_star_chess_break(foe, 1);
                }
            }
            60 => {
                if self.actor(side).chance.pearl_repeat_active {
                    return Some(false);
                }
                self.modify_temp_life(side, -param0(card));
                let Some(prev) = active_neighbor_card(self.actor(side), slot, -1)
                    .filter(|c| c.id >= 0)
                    .cloned()
                else {
                    return Some(false);
                };
                self.actor_mut(side).chance.pearl_repeat_active = true;
                for _ in 0..param1(card) {
                    if self.apply_temporary_card_effect(side, &prev, slot) {
                        self.modify_extra_actions(side, 1);
                    }
                }
                self.actor_mut(side).chance.pearl_repeat_active = false;
            }
            61 => {
                self.modify_temp_life(side, -param0(card));
                self.add_actor_negative_status(foe, 100, param1(card));
                self.add_actor_negative_status(foe, 104, param2(card));
            }
            62 => {
                self.modify_temp_life(side, -param0(card));
                self.gain_attack_bonus(side, param1(card));
                self.add_actor_negative_status(side, 105, param2(card));
            }
            63 => {
                self.modify_actor_max_hp(side, param0(card));
                self.modify_actor_hp(side, param0(card), false, false);
                self.add_actor_negative_status(foe, 101, param1(card));
            }
            64 => self.apply_recorded_temporary_cards(side, card, slot, Some(was_used)),
            65 => {
                self.apply_configured_anima(side, card);
                self.actor_mut(side).chance.pearl_anima += param0(card);
            }
            66 => {
                self.apply_configured_defense(side, card);
                self.actor_mut(side).chance.pearl_defense += 1;
            }
            67 => {
                let Some(next) = active_neighbor_card(self.actor(side), slot, 1) else {
                    return Some(false);
                };
                let player = &self.actor(side).identity;
                let sect = player.character_id.and_then(sect_name_of_character);
                let same_sect =
                    sect.is_some() && sect == original_card_sect_name(next.id).as_deref();
                let career = player.career_id.filter(|&n| n > 0);
                if same_sect || (career.is_some() && career == original_card_career(next.id)) {
                    let base = normalized_base_id(next);
                    let copy = if card.id != 67 && can_upgrade_original_battle_deck_card(base) {
                        base + 10_000
                    } else {
                        base
                    };
                    if self.opening_exp(side) + self.actor(side).chance.pearl_temp_exp_delta > 0 {
                        self.actor_mut(side).chance.pearl_temp_exp_delta -= 1;
                        if physical {
                            self.actor_mut(side).chance.pearl_exp_delta -= 1;
                        }
                    }
                    if physical {
                        self.actor_mut(side).chance.pearl_copies.push(copy);
                    }
                }
            }
            68 => {
                self.gain_guard(side, param0(card));
                self.add_actor_negative_status(foe, 102, param1(card));
            }
            69 => {
                self.modify_temp_life(side, -param0(card));
                self.actor_mut(side).chance.pearl_temp_exp_delta += param1(card);
                if physical {
                    self.actor_mut(side).chance.pearl_exp_delta += param1(card);
                    self.actor_mut(side).chance.pearl_exchanges += param2(card);
                }
            }
            76 => {
                for _ in 0..card.attack_count.unwrap_or(1) {
                    self.apply_attack(side, card.attack.unwrap_or(0), slot);
                    self.add_actor_negative_status(foe, 105, param0(card));
                }
                return Some(true);
            }
            77 => {
                let count =
                    card.attack_count.unwrap_or(1) + self.actor(foe).status.external_injury.max(0);
                for _ in 0..count {
                    self.apply_attack(side, card.attack.unwrap_or(0), slot);
                }
                return Some(count > 0);
            }
            _ => return None,
        }
        Some(false)
    }
}
