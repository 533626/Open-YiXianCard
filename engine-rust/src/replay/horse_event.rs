use super::effect_invocation::{TemporaryHadUsedSource, TemporaryInvocationSpec};
use super::original_config::original_card_definition;
use super::support::{
    active_neighbor_card, elements_in_card_name, normalized_base_id, opponent_side, other_param,
    wu_xing_count_in_deck,
};
use super::ReplayState;
use crate::model::{CardDefinition, PlayerSide};

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    pub(super) fn apply_horse_event_card(
        &mut self,
        side: PlayerSide,
        card: &CardDefinition,
        slot: usize,
        was_used: bool,
        base: i64,
    ) -> Option<bool> {
        let mut attacked = false;
        match base {
            352..=355 | 358..=365 => {
                match base {
                    353 => attacked = self.attack_by_config(side, card, 0, slot),
                    354 => self.apply_configured_defense(side, card),
                    359 => self.gain_agility(side, other_param(card, 1)),
                    _ => {}
                }
                let restore_used = matches!(base, 355 | 359 | 361 | 363).then_some(was_used);
                self.apply_recorded_temporary_cards(side, card, slot, restore_used);
            }
            356 => {
                let chance = &mut self.actor_mut(side).chance;
                chance.zou_ma_self_damage += other_param(card, 0);
                chance.zou_ma_foe_damage += other_param(card, 1);
            }
            357 => {
                // The minimum realm is applied upstream when choosing the ids on the tape.
                self.actor_mut(side).chance.ce_ma_yang_bian += other_param(card, 0);
            }
            368 => {
                attacked = self.attack_by_config(side, card, 0, slot);
                // Raw percentile, independent of hexagram.
                let roll = self.consume_required_decision_or_synthetic(
                    side,
                    card.id,
                    (0..100).collect(),
                    |state, choices| state.synthetic_pick(side, card.id, choices),
                );
                if roll.is_some_and(|value| value < other_param(card, 0)) {
                    self.apply_attack(side, other_param(card, 1), slot);
                    attacked = true;
                }
            }
            370 => {
                let core = &self.actor(side).core;
                let missing = core.physique_limit - core.physique;
                if missing > 0 {
                    self.apply_physique_amount(side, missing);
                }
                if self.actor(side).astrology.hexagram == 0 {
                    self.gain_hexagram(side, other_param(card, 0));
                }
                self.actor_mut(side).elements.long_ma_spirit += other_param(card, 0);
            }
            446 => {
                if self.check_rear_move(side, was_used) {
                    self.apply_attack(side, other_param(card, 1), slot);
                    self.modify_extra_actions(side, 1);
                    attacked = true;
                }
            }
            447 => {
                self.apply_configured_anima(side, card);
                let gain = wu_xing_count_in_deck(self.actor(side)) * other_param(card, 0);
                if gain > 0 {
                    self.modify_actor_max_hp(side, gain);
                    self.modify_actor_hp(side, gain, false, false);
                }
            }
            _ => return None,
        }
        Some(attacked)
    }

    /// Each temporary effect consumes its own decisions before the next draw.
    /// The tape contains exact card ids, including levels and -1 for a miss.
    pub(super) fn apply_recorded_temporary_cards(
        &mut self,
        side: PlayerSide,
        card: &CardDefinition,
        slot: usize,
        restore_used: Option<bool>,
    ) {
        let mut spec = TemporaryInvocationSpec::physical(slot);
        if let Some(used) = restore_used {
            spec.had_used_source = TemporaryHadUsedSource::Explicit(used);
        }
        for _ in 0..other_param(card, 0) {
            let id = self.consume_card_param(side);
            if id == -1 {
                continue;
            }
            let Some(selected) = original_card_definition(id) else {
                self.missing_decision("temporary card definition");
                continue;
            };
            if self.apply_temporary_card_effect_with_spec(side, &selected, spec) {
                self.modify_extra_actions(side, 1);
            }
            if normalized_base_id(card) == 360
                && matches!(normalized_base_id(&selected), 4_000_006 | 10_000_017)
            {
                self.cap_actor_hp(opponent_side(side), other_param(card, 1));
            }
        }
    }

    pub(super) fn horse_event_turn_start(&mut self, side: PlayerSide) {
        if self.actor(side).chance.zou_ma_self_damage <= 0 {
            return;
        }
        let (target, damage) = match self.consume_card_param(side) {
            0 => (
                opponent_side(side),
                self.actor(side).chance.zou_ma_foe_damage,
            ),
            1 => (side, self.actor(side).chance.zou_ma_self_damage),
            _ => return,
        };
        self.apply_damage_to(side, target, damage, false, false, false);
    }

    pub(super) fn apply_horse_event_opening(
        &mut self,
        side: PlayerSide,
        card: &CardDefinition,
        trigger_grid: usize,
    ) {
        match normalized_base_id(card) {
            446 => {
                self.add_actor_negative_status(opponent_side(side), 101, other_param(card, 0));
            }
            447 => {
                for direction in [-1, 1] {
                    let Some(neighbor) =
                        active_neighbor_card(self.actor(side), trigger_grid, direction)
                    else {
                        continue;
                    };
                    for element in elements_in_card_name(neighbor) {
                        self.activate_element(side, element);
                    }
                }
            }
            _ => {}
        }
    }
}
