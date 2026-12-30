use super::*;

impl MatchState {
    /// Pre-validate fallible strategy selection hooks so `step_select_xian_mo`
    /// never mutates `MatchState` before returning `Err`.
    pub(super) fn validate_strategy_selection(
        &self,
        seat: usize,
        id: i64,
        tables: &crate::xian_mo::XianMoTables,
    ) -> GlobalResult<()> {
        match id {
            7049 => {
                let pool = self
                    .pools
                    .get(seat)
                    .and_then(|p| p.as_ref())
                    .ok_or_else(|| {
                        GlobalError::Unmodeled("7049 needs an attached card pool".into())
                    })?;
                if let Some(row) = tables.strategy(id) {
                    for &card in &row.other_params {
                        let base = crate::cards::base_id(card);
                        let exists = pool
                            .entries
                            .iter()
                            .any(|e| e.card_id == card || e.card_id == base);
                        if !exists {
                            let cards = self.cards.as_deref().ok_or_else(|| {
                                GlobalError::Unmodeled(format!(
                                    "pool add of unknown card {card} needs an attached card table"
                                ))
                            })?;
                            if cards.get(card).or_else(|| cards.get(base)).is_none() {
                                return Err(GlobalError::Unmodeled(format!(
                                    "pool add of unknown card {card}"
                                )));
                            }
                        }
                    }
                }
            }
            7122 => {
                if self.pools.get(seat).and_then(|p| p.as_ref()).is_none() {
                    return Err(GlobalError::Unmodeled(
                        "7122 needs an attached personal pool".into(),
                    ));
                }
                if self.cards.is_none() {
                    return Err(GlobalError::Unmodeled(
                        "7122 needs an attached card table".into(),
                    ));
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Strategies that need the seat's own stock, career or permanent fields.
    /// Explicit choices and the default SuanNi pick share the same settlement.
    pub(super) fn apply_strategy_selection(
        &mut self,
        seat: usize,
        id: i64,
        tables: &crate::xian_mo::XianMoTables,
    ) -> GlobalResult<()> {
        self.validate_strategy_selection(seat, id, tables)?;
        let s = &mut self.seats[seat];
        match id {
            2008 | 30009 => {
                let amount =
                    crate::xian_mo::op_param(tables, id, 0, if id == 2008 { 2 } else { 4 });
                for key in [LESS_EXP, LESS_PHYSIQUE] {
                    *s.perms.entry(key.into()).or_default() += amount;
                }
            }
            2009 | 25011 | 29001 | 23049 => {
                if id != 23049 {
                    s.perms.insert(STABLE_BREAKTHROUGH.into(), 1);
                }
                if matches!(id, 29001 | 23049) {
                    *s.perms.entry(HAND_CAP_BONUS.into()).or_default() +=
                        crate::xian_mo::op_param(tables, id, 0, if id == 29001 { 4 } else { 10 });
                }
            }
            7049 => {
                let pool = self
                    .pools
                    .get_mut(seat)
                    .and_then(|p| p.as_mut())
                    .ok_or_else(|| {
                        GlobalError::Unmodeled("7049 needs an attached card pool".into())
                    })?;
                s.career_id = Some(3);
                pool.unlock(s.profile.character_id / 1_000_000, s.career_id, s.level);
                if let Some(row) = tables.strategy(id) {
                    for &card in &row.other_params {
                        pool.add_copies(card, row.count_param.unwrap_or(4), self.cards.as_deref())?;
                    }
                }
            }
            7122 => {
                let pool = self
                    .pools
                    .get_mut(seat)
                    .and_then(|p| p.as_mut())
                    .ok_or_else(|| {
                        GlobalError::Unmodeled("7122 needs an attached personal pool".into())
                    })?;
                let cards = self.cards.as_deref().ok_or_else(|| {
                    GlobalError::Unmodeled("7122 needs an attached card table".into())
                })?;
                for _ in 0..crate::xian_mo::op_param(tables, id, 0, 1) {
                    s.exp -= 1;
                    if let Some(card) = pool.draw_filtered(None, None, s.level, |c| {
                        cards.get(c).is_some_and(|row| row.name.contains("水灵"))
                    }) {
                        s.hand.push(card);
                        s.xian_mo.note_card(card);
                    }
                }
            }
            7148 => {
                s.exp -= 1;
                s.hand.push(10_221);
                s.xian_mo.note_card(10_221);
            }
            30011
                if s.xian_mo.replaced_round != self.round
                    && s.xian_mo.prefer_realm_round != self.round =>
            {
                s.xian_mo.prefer_realm_remaining = 1;
                s.xian_mo.prefer_realm_round = self.round;
            }
            _ => {}
        }
        Ok(())
    }
    pub(super) fn generate_strategy_cards(
        &mut self,
        seat: usize,
        held: &[i64],
        tables: &crate::xian_mo::XianMoTables,
    ) -> GlobalResult<()> {
        let round = self.round;
        if held.contains(&30018)
            && self.seats[seat].xian_mo.growth30018_round != round
            && tables
                .strategy(30018)
                .and_then(|row| row.effect_round)
                .is_some_and(|due| round >= due)
        {
            // The personal pool stores base IDs. 30018 generates a two-star
            // growth card regardless of the recipient's career.
            let cards = self.cards.as_deref().ok_or_else(|| {
                GlobalError::Unmodeled("30018 needs an attached card table".into())
            })?;
            let mut choices = cards.star1_ids_where(|c| {
                !c.hidden && c.career == Some(6) && c.subcategory == crate::cards::SUBCAT_GROWTH
            });
            choices.retain(|id| cards.contains(*id + 10_000));
            if choices.is_empty() {
                return Err(GlobalError::Unmodeled(
                    "30018 has no two-star growth cards".into(),
                ));
            }
            let mut rng = crate::offers::OfferRng::new(stream_seed(
                self.config.seed,
                seat,
                round,
                "growth30018",
            ));
            let card = choices[rng.below(choices.len())] + 10_000;
            let s = &mut self.seats[seat];
            s.exp -= 1;
            s.hand.push(card);
            s.xian_mo.note_card(card);
            s.xian_mo.growth30018_round = round;
        }
        if held.contains(&31036) && self.seats[seat].xian_mo.bottle31036_round != round {
            let old = self.seats[seat].bottle_cards[1];
            if old > 0 {
                let cards = self.cards.as_deref().ok_or_else(|| {
                    GlobalError::Unmodeled("31036 needs an attached card table".into())
                })?;
                let realm = cards.realm(old);
                let offset = if crate::cards::card_star(old) >= 2 {
                    10_000
                } else {
                    0
                };
                let mut choices = cards.star1_ids_where(|c| {
                    !c.hidden && c.sect == Some(3) && c.realm == realm && c.name.contains("金灵")
                });
                choices.retain(|id| cards.contains(*id + offset));
                if !choices.is_empty() {
                    let mut rng = crate::offers::OfferRng::new(stream_seed(
                        self.config.seed,
                        seat,
                        round,
                        "bottle31036",
                    ));
                    self.seats[seat].bottle_cards[1] = choices[rng.below(choices.len())] + offset;
                }
            }
            self.seats[seat].xian_mo.bottle31036_round = round;
        }
        Ok(())
    }
}
