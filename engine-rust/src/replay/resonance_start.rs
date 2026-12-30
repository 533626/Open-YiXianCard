//! Start-of-combat effects of an explicit resonance. Temporary upgrades
//! change the battle deck only, never the permanent identity of a slot.
use super::original_config::{
    can_upgrade_original_battle_deck_card, original_card_realm_level, upgrade_original_card,
};
use super::support::{card_rarity, normalized_base_id, opponent_side};
use super::{Element, ReplayState};
use crate::fixture::FixturePlayerView;
use crate::model::{CardDefinition, PlayerSide};

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    fn resonance_upgrades(
        &mut self,
        side: PlayerSide,
        count: usize,
        matches: impl Fn(&CardDefinition) -> bool,
    ) {
        let deck = &mut self.actor_mut(side).deck;
        for slot in deck
            .slots
            .iter_mut()
            .take(deck.active_slot_count)
            .filter(|slot| {
                matches(&slot.card) && can_upgrade_original_battle_deck_card(slot.card.id)
            })
            .take(count)
        {
            slot.card = upgrade_original_card(&slot.card, 1).into();
        }
    }

    pub(super) fn apply_opening_resonance(
        &mut self,
        side: PlayerSide,
        player: &FixturePlayerView<'_>,
        id: i64,
        second: bool,
    ) {
        let round = self.battle_round.unwrap_or(0);
        let life = self.actor(side).identity.last_round_life;
        match id {
            2 => self.actor_mut(side).sword.cloud_chain += 2,
            8 if life <= 50 => {
                self.gain_defense(side, 30);
            }
            9 if round >= 14 => self.resonance_upgrades(side, 2, |c| c.anima == Some(-1)),
            20 => {
                self.modify_actor_max_hp(side, 20);
            }
            21 if life <= 20 => {
                self.resonance_upgrades(side, 2, |c| original_card_realm_level(c.id) == Some(2))
            }
            24 => self.resonance_upgrades(side, if round >= 13 { 2 } else { 1 }, |c| {
                c.name.contains('雷')
            }),
            26 if round >= 4 => self.resonance_upgrades(side, 1, |c| {
                c.name.contains('卦')
                    && original_card_realm_level(c.id).is_some_and(|level| level <= 4)
            }),
            31 if round >= 7 => {
                self.add_battle_start_talent_star_slot(side, 3);
                self.add_battle_start_talent_star_slot(side, 4);
            }
            35 if life <= 30 => {
                for name in ["木灵", "火灵", "土灵", "金灵", "水灵"] {
                    self.resonance_upgrades(side, 1, |c| c.name.contains(name));
                }
            }
            38 => {
                use Element::*;
                for (mark, generated, conquered) in [
                    (10_109, Water, Wood),
                    (20_109, Wood, Fire),
                    (30_109, Fire, Earth),
                    (40_109, Earth, Metal),
                    (50_109, Metal, Water),
                ] {
                    if player.talents.contains(&mark) {
                        self.activate_element(side, generated);
                        self.activate_element(side, conquered);
                    }
                }
            }
            39 if round >= 6 => self.resonance_upgrades(side, 2, |c| {
                matches!(
                    normalized_base_id(c),
                    7_000_016 | 7_000_029 | 7_000_036 | 7_000_031 | 7_000_023
                )
            }),
            40 if round >= 13 => self.resonance_upgrades(side, 1, |c| c.name.contains("水灵")),
            43 => self.activate_element(side, Element::Wood),
            45 if round >= 13 => self.actor_mut(side).elements.earth_eight_wastes += 2,
            56 if round >= 11 => self.resonance_upgrades(side, 1, |c| normalized_base_id(c) == 73),
            58 => self.apply_physique_amount(side, if round >= 12 { 4 } else { 1 }),
            66 if round >= 12 => {
                self.resonance_upgrades(side, 1, |c| card_rarity(c) == 1 && c.name.contains('剑'))
            }
            69 if round >= 10 && second => {
                self.actor_mut(side)
                    .identity
                    .talent_resonance_temp_flags
                    .push(69);
            }
            74 if round >= 13 => {
                let foe = opponent_side(side);
                self.modify_actor_hp(foe, -10, false, false);
                self.modify_actor_max_hp(foe, -10);
            }
            76 if round >= 13 => self.gain_sharpness(side, 3),
            80 if round >= 9 => self.resonance_upgrades(side, 1, |c| c.physique.unwrap_or(0) > 0),
            92 if round >= 3 => {
                self.resonance_upgrades(side, 2, |c| original_card_realm_level(c.id) == Some(1))
            }
            98 => self.activate_element(side, Element::Fire),
            99 if round >= 14 && self.opening_hand_count(side) >= 6 => {
                self.resonance_upgrades(side, 1, |c| normalized_base_id(c) == 9);
            }
            116 => {
                let flags = player
                    .resonance_talent_flags
                    .get("116")
                    .copied()
                    .unwrap_or(0);
                let gain = if flags & 2 != 0 { 2 } else { flags & 1 };
                if gain > 0 {
                    self.gain_attack_bonus(side, gain);
                }
            }
            122 => {
                let saved = player
                    .permanent_buff_temp_datas
                    .get("10037")
                    .copied()
                    .unwrap_or(0);
                if saved > 0 {
                    self.gain_hexagram(side, saved);
                }
            }
            128 if round >= 13 => {
                self.resonance_upgrades(side, 1, |c| normalized_base_id(c) == 38);
                if self
                    .opening_hand(side)
                    .iter()
                    .any(|&id| matches!(id, 38 | 10_038 | 20_038))
                {
                    self.activate_element(side, Element::Earth);
                    self.activate_element(side, Element::Metal);
                }
            }
            133 => {
                let only_min_night = player.cards.iter().take(player.active_slot_count).all(|c| {
                    normalized_base_id(c) == 74
                        || !c.card_type.as_ref().is_some_and(|t| t.value == 3)
                });
                if only_min_night {
                    self.actor_mut(side)
                        .identity
                        .talent_resonance_temp_flags
                        .push(133);
                }
                if round >= 12 {
                    self.resonance_upgrades(side, 2, |c| c.name.contains("崩拳"));
                }
            }
            _ => {}
        }
    }
}
