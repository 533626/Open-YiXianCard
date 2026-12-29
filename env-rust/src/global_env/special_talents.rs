//! Explicit special-mode talent grants. These IDs do not enter the ranked offer pool.
use super::{stream_seed, GlobalError, GlobalResult, MatchState, PHYSIQUE, PHYSIQUE_LIMIT};
use crate::cards::{base_id, card_star};

impl MatchState {
    /// Printed reward IDs for the two seal choices and 博古通今. The latter's
    /// two picks are from the same deterministic twenty-card panel.
    pub fn special_talent_choices(&self, seat: usize, id: i64) -> GlobalResult<Vec<i64>> {
        self.seat(seat)?;
        match id {
            263 => Ok(vec![7_020_003, 7_020_009, 7_020_011, 7_020_001, 7_020_006]),
            264 => Ok(vec![373, 374, 375, 376, 377]),
            275 => {
                let cards = self
                    .cards
                    .as_deref()
                    .ok_or_else(|| GlobalError::Unmodeled("275 needs cards".into()))?;
                let mut ids: Vec<_> = cards
                    .star1_ids_where(|c| c.realm == 5 && !c.hidden)
                    .into_iter()
                    .map(|c| c + 20_000)
                    .filter(|&c| cards.contains(c))
                    .collect();
                ids.sort_unstable();
                let mut rng = crate::offers::OfferRng::new(stream_seed(
                    self.config.seed,
                    seat,
                    self.round,
                    "scholar275",
                ));
                Ok(rng.sample_without_replacement(&ids, 20))
            }
            _ => Err(GlobalError::IllegalAction(
                "not a special talent choice".into(),
            )),
        }
    }

    pub(super) fn grant_special_talent(&mut self, seat: usize, id: i64) -> GlobalResult<()> {
        if id == 265 {
            let s = &mut self.seats[seat];
            let mut unsealed = false;
            for card in s.hand.iter_mut().chain(&mut s.grid) {
                if base_id(*card) == 371 {
                    *card += 1;
                    unsealed = true;
                }
            }
            if unsealed {
                return Ok(());
            }
            let cards = self
                .cards
                .as_deref()
                .ok_or_else(|| GlobalError::Unmodeled("265 needs cards".into()))?;
            let choices = &s.special_talent_cards;
            if !choices.is_empty() && choices.len() != 5 {
                return Err(GlobalError::IllegalAction(
                    "265 needs five distinct elements".into(),
                ));
            }
            let names = cards.names_by_id();
            let mut result = Vec::new();
            // The game does not publish the relative weights of the special categories.
            for element in ["木灵", "火灵", "土灵", "金灵", "水灵"] {
                let mut eligible: Vec<_> = names
                    .iter()
                    .filter_map(|(&c, name)| {
                        let info = cards.get(c)?;
                        let legal = match info.subcategory {
                            0 => info.realm >= 4 && !info.hidden && card_star(c) == 2,
                            4 | 10 | 12 => card_star(c) == 1,
                            14 => info.realm == 5,
                            _ => false,
                        };
                        (legal && name.contains(element)).then_some(c)
                    })
                    .collect();
                eligible.sort_unstable();
                let pick = if choices.is_empty() && !eligible.is_empty() {
                    let roll = stream_seed(self.config.seed, seat, self.round, element);
                    Some(eligible[roll as usize % eligible.len()])
                } else {
                    choices.iter().copied().find(|c| eligible.contains(c))
                };
                result.push(
                    pick.ok_or_else(|| {
                        GlobalError::IllegalAction(format!("265 missing {element}"))
                    })?,
                );
            }
            s.hand.extend(result);
            s.special_talent_cards.clear();
            return Ok(());
        }
        let offer = self.special_talent_choices(seat, id)?;
        let s = &mut self.seats[seat];
        let count = if id == 275 { 2 } else { 1 };
        let chosen = if s.special_talent_cards.is_empty() {
            offer.iter().copied().take(count).collect()
        } else {
            s.special_talent_cards.clone()
        };
        if chosen.len() != count || chosen.iter().any(|c| !offer.contains(c)) {
            return Err(GlobalError::IllegalAction(
                "invalid special talent choice".into(),
            ));
        }
        s.special_talent_cards.clear();
        s.hand.extend(chosen);
        if id == 275 {
            s.perms
                .insert(PHYSIQUE_LIMIT.into(), 100 - s.xian_mo.physique_cap_bonus);
            s.perms.insert(PHYSIQUE.into(), 100);
            s.physique_noheal = 100;
        }
        Ok(())
    }
}
