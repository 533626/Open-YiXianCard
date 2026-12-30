use super::{stream_seed, GlobalError, GlobalResult, MatchState};
use crate::cards::{base_id, card_star};

impl MatchState {
    pub(super) fn relearn_swords(&mut self, seat: usize) -> GlobalResult<()> {
        let s = &mut self.seats[seat];
        if !s.talents.contains(&189) {
            return Ok(());
        }
        let cards = self
            .cards
            .as_deref()
            .ok_or_else(|| GlobalError::Unmodeled("16 needs cards".into()))?;
        let pool = self.pools[seat]
            .as_ref()
            .ok_or_else(|| GlobalError::Unmodeled("16 needs pool".into()))?;
        let learned = &s.xian_mo.wujian_learned;
        let slots: Vec<_> = learned
            .iter()
            .enumerate()
            .filter_map(|(i, &id)| (cards.realm(id) == 3).then_some(i))
            .collect();
        let sect = s.profile.character_id / 1_000_000;
        let mut choices: Vec<_> = pool
            .entries
            .iter()
            .filter(|e| {
                e.sect == Some(sect)
                    && matches!(e.min_realm, 4 | 5)
                    && e.name.contains('剑')
                    && !learned.contains(&e.card_id)
            })
            .map(|e| e.card_id)
            .collect();
        choices.sort_unstable();
        choices.dedup();
        let mut rng = crate::offers::OfferRng::new(stream_seed(
            self.config.seed,
            seat,
            self.round,
            "relearn",
        ));
        let replacements = if s.resonance_cards.is_empty() {
            rng.sample_without_replacement(&choices, slots.len())
        } else {
            s.resonance_cards.clone()
        };
        if replacements.len() != slots.len()
            || replacements
                .iter()
                .enumerate()
                .any(|(i, c)| !choices.contains(c) || replacements[..i].contains(c))
        {
            return Err(GlobalError::IllegalAction(
                "16 needs distinct higher-realm swords".into(),
            ));
        }
        s.resonance_cards.clear();
        s.wujian_cards[0] = 0;
        for (slot, card) in slots.into_iter().zip(replacements) {
            let old = std::mem::replace(&mut s.xian_mo.wujian_learned[slot], card);
            // A pending lesson from 190 is also forgotten. Keep already received cards.
            if let Some(i) = s.xian_mo.wujian_pending.iter().position(|&id| id == old) {
                s.xian_mo.wujian_pending.remove(i);
                if let Some(j) = s.daoyun_owed.iter().position(|&id| id == old) {
                    s.daoyun_owed.remove(j);
                }
            }
            if s.level >= 3 {
                s.exp -= 1;
            }
            if cards.realm(card) <= s.level {
                s.hand.push(s.lesson_grant(Some(cards), card));
            } else {
                s.xian_mo.wujian_pending.push(card);
                s.daoyun_owed.push(card);
            }
        }
        Ok(())
    }

    pub(super) fn validate_sever_low_cards(&self, seat: usize) -> GlobalResult<()> {
        const CAP: usize = 4;
        let s = &self.seats[seat];
        let cards = self
            .cards
            .as_deref()
            .ok_or_else(|| GlobalError::Unmodeled("115 needs cards".into()))?;
        let pool = self.pools[seat]
            .as_ref()
            .ok_or_else(|| GlobalError::Unmodeled("115 needs pool".into()))?;
        let mut low: Vec<_> = s
            .hand
            .iter()
            .chain(&s.grid)
            .copied()
            .filter(|&c| c > 0 && cards.realm(c) == 1)
            .collect();
        let count = low.len().min(CAP);
        let removed = if s.resonance_removals.is_empty() {
            &low[..count]
        } else {
            &s.resonance_removals
        }
        .to_vec();
        let sect = s.profile.character_id / 1_000_000;
        let career = s.pool_career();
        let mut ordinary: Vec<_> = pool
            .entries
            .iter()
            .filter(|e| {
                e.belongs_to(sect, career)
                    && matches!(e.min_realm, 4 | 5)
                    && cards.get(e.card_id).is_some_and(|c| c.subcategory != 4)
            })
            .map(|e| e.card_id)
            .collect();
        ordinary.sort_unstable();
        ordinary.dedup();
        let mut rewards = s.resonance_cards.clone();
        if rewards.is_empty() && !ordinary.is_empty() {
            for i in 0..count {
                let roll = stream_seed(self.config.seed, seat, self.round, &format!("sever-{i}"));
                rewards.push(ordinary[roll as usize % ordinary.len()]);
            }
        }
        let secrets = cards.sect_mishu_ids(sect);
        if removed.len() != count
            || rewards.len() != count
            || rewards.iter().any(|&c| {
                cards.get(c).is_none()
                    || cards.realm(c) < 4
                    || card_star(c) > 2
                    || !(ordinary.contains(&base_id(c)) || secrets.contains(&base_id(c)))
            })
        {
            return Err(GlobalError::IllegalAction(
                "115 needs one high-realm card per removal".into(),
            ));
        }
        for old in &removed {
            let Some(i) = low.iter().position(|c| c == old) else {
                return Err(GlobalError::IllegalAction(
                    "115 needs owned realm-one cards".into(),
                ));
            };
            low.remove(i);
        }
        Ok(())
    }

    pub(super) fn sever_low_cards(&mut self, seat: usize) -> GlobalResult<()> {
        const CAP: usize = 4;
        let s = &mut self.seats[seat];
        let cards = self
            .cards
            .as_deref()
            .ok_or_else(|| GlobalError::Unmodeled("115 needs cards".into()))?;
        let pool = self.pools[seat]
            .as_mut()
            .ok_or_else(|| GlobalError::Unmodeled("115 needs pool".into()))?;
        let mut low: Vec<_> = s
            .hand
            .iter()
            .chain(&s.grid)
            .copied()
            .filter(|&c| c > 0 && cards.realm(c) == 1)
            .collect();
        let count = low.len().min(CAP);
        let removed = if s.resonance_removals.is_empty() {
            &low[..count]
        } else {
            &s.resonance_removals
        }
        .to_vec();
        let sect = s.profile.character_id / 1_000_000;
        let career = s.pool_career();
        let mut ordinary: Vec<_> = pool
            .entries
            .iter()
            .filter(|e| {
                e.belongs_to(sect, career)
                    && matches!(e.min_realm, 4 | 5)
                    && cards.get(e.card_id).is_some_and(|c| c.subcategory != 4)
            })
            .map(|e| e.card_id)
            .collect();
        ordinary.sort_unstable();
        ordinary.dedup();
        // The text gives no weights for upgraded and secret cards. Accept those
        // rolls when supplied. Only the missing slots debit the physical pool.
        let mut rewards = s.resonance_cards.clone();
        if rewards.is_empty() && !ordinary.is_empty() {
            for i in 0..count {
                let roll = stream_seed(self.config.seed, seat, self.round, &format!("sever-{i}"));
                rewards.push(ordinary[roll as usize % ordinary.len()]);
            }
        }
        let secrets = cards.sect_mishu_ids(sect);
        if removed.len() != count
            || rewards.len() != count
            || rewards.iter().any(|&c| {
                cards.get(c).is_none()
                    || cards.realm(c) < 4
                    || card_star(c) > 2
                    || !(ordinary.contains(&base_id(c)) || secrets.contains(&base_id(c)))
            })
        {
            return Err(GlobalError::IllegalAction(
                "115 needs one high-realm card per removal".into(),
            ));
        }
        for old in &removed {
            let Some(i) = low.iter().position(|c| c == old) else {
                return Err(GlobalError::IllegalAction(
                    "115 needs owned realm-one cards".into(),
                ));
            };
            low.remove(i);
        }
        s.resonance_removals.clear();
        s.resonance_cards.clear();
        pool.remove_realm(1);
        for old in removed {
            if let Some(i) = s.hand.iter().position(|&c| c == old) {
                s.hand.remove(i);
            } else if let Some(i) = s.grid.iter().position(|&c| c == old) {
                s.grid[i] = 0;
            }
        }
        s.hand.extend(rewards);
        for _ in count..CAP {
            s.exp -= 1;
            let card = pool.ordinary(sect, career, s.level);
            if card > 0 {
                s.hand.push(card);
            }
        }
        Ok(())
    }
}
