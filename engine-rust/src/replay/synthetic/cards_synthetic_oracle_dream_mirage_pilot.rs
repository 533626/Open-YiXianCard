use super::flow_card_effect::param0;
use super::support::{has_cloud_chain, other_param};
use super::ReplayState;
use crate::model::{CardDefinition, PlayerSide};

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    pub(super) fn apply_synthetic_oracle_dream_mirage_pilot_card_effect(
        &mut self,
        actor_side: PlayerSide,
        card: &CardDefinition,
        slot: usize,
        base_id: i64,
    ) -> Option<bool> {
        match base_id {
            1_000_071 => {
                let attacked = self.attack_by_config(actor_side, card, 0, slot);
                let pending = self.active_effect_pending_sword_intent().max(0);
                if pending > 0 {
                    self.add_active_effect_deferred_sword_intent_restore(pending);
                }
                Some(attacked)
            }
            4_000_071 => {
                let hexagram = self.actor(actor_side).astrology.hexagram.max(0);
                Some(self.attack_by_config(actor_side, card, hexagram, slot))
            }
            4_000_086 => {
                self.gain_hexagram(actor_side, card.hexagram.unwrap_or(0).max(0));
                Some(false)
            }
            7_000_088 => {
                let add_hp_count = self.actor(actor_side).add_hp_count();
                let low_realm = super::original_config::original_card_realm_level(card.id)
                    .map_or(card.other_params.is_empty(), |realm| realm <= 2);
                let bonus = if add_hp_count <= 0 {
                    0
                } else if low_realm {
                    1
                } else {
                    let divisor = other_param(card, 0);
                    if divisor > 0 {
                        add_hp_count / divisor
                    } else {
                        0
                    }
                };
                Some(self.attack_by_config(actor_side, card, bonus, slot))
            }
            288 => {
                if !has_cloud_chain(self.actor(actor_side)) {
                    return Some(false);
                }
                let prior_segments = self.actor(actor_side).turn.attack_segments_performed.max(0);
                let bonus = param0(card) * prior_segments;
                Some(self.attack_by_config(actor_side, card, bonus, slot))
            }
            309 => {
                let used_before = self.actor(actor_side).turn.used_card_count.max(0);
                self.apply_configured_anima(actor_side, card);
                self.apply_configured_defense(actor_side, card);
                self.modify_sword_intent(actor_side, card.sword_intent.unwrap_or(0).max(0));
                if used_before > 0 {
                    self.modify_sword_intent(actor_side, used_before);
                }
                Some(false)
            }
            325 => {
                self.apply_configured_defense(actor_side, card);
                let divisor = other_param(card, 0);
                if divisor > 0 {
                    let anima = self.actor(actor_side).core.defense.max(0) / divisor;
                    if anima > 0 {
                        self.gain_anima(actor_side, anima);
                    }
                }
                Some(false)
            }
            _ => None,
        }
    }
}
