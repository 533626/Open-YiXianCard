use super::*;
use crate::cards::{base_id, CardInfo, CardTable};

pub(super) fn no_coral(count: &u32) -> bool {
    *count == 0
}

/// One refinement's recorded result. The original RefineProduct action remains
/// available when no card selection or server-only roll is required.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum RefineResult {
    Cards { cards: Vec<i64> },
    Life { target_seat: usize, gain: bool },
    Upgrade { grid_index: usize },
    Herb { value: i64 },
}

pub(super) enum RefineEffect {
    None,
    Buff(String, i64),
    AttachAnima(i64),
    DreamCoral,
    LastStand(i64),
    Upgrade(usize),
    Cards(Vec<i64>),
    Life(usize, i64, i64),
}

fn regular(c: &CardInfo) -> bool {
    !c.hidden
        && ((matches!(c.sect, Some(1..=4)) && c.subcategory == 0)
            || (matches!(c.career, Some(1..=7)) && matches!(c.subcategory, 0 | 5 | 7)))
}

impl MatchState {
    /// Validate before removing the product or applying general refine hooks.
    pub(super) fn resolve_refine_result(
        &self,
        seat: usize,
        table: &CardTable,
        card: i64,
        result: Option<RefineResult>,
    ) -> GlobalResult<RefineEffect> {
        let s = &self.seats[seat];
        let product = table
            .get(card)
            .ok_or_else(|| GlobalError::Unmodeled(format!("missing product {card}")))?;
        let invalid = || GlobalError::IllegalAction(format!("invalid refine result for {card}"));
        let param = |index: usize| product.other_params.get(index).copied().ok_or_else(invalid);
        let seed = |key: &str| {
            stream_seed(self.config.seed, seat, self.round, key) ^ splitmix64(s.refine_count as u64)
        };
        if let Some((key, low)) = crate::cards::herb_buff(table, card) {
            let high = product.other_params.get(1).copied().unwrap_or(low);
            let value = match result {
                Some(RefineResult::Herb { value })
                    if matches!(card, 9_010_008 | 9_010_022) && (low..=high).contains(&value) =>
                {
                    value
                }
                Some(_) => return Err(invalid()),
                None if matches!(base_id(card), 9_000_008 | 9_000_022) && high > low => {
                    let mut rng = crate::offers::OfferRng::new(seed("herb-range"));
                    low + rng.below((high - low + 1) as usize) as i64
                }
                None => low,
            };
            return Ok(RefineEffect::Buff(key, value));
        }
        match (card, result) {
            (287, None) => {
                let first = s.grid.first().copied().unwrap_or(0);
                if table
                    .get(first)
                    .is_some_and(|c| regular(c) && matches!(c.realm, 1 | 2))
                {
                    return Ok(RefineEffect::AttachAnima(base_id(first)));
                }
                Ok(RefineEffect::None)
            }
            (347, None) => Ok(RefineEffect::DreamCoral),
            (366, Some(RefineResult::Life { target_seat, gain })) => {
                if !self
                    .seats
                    .get(target_seat)
                    .is_some_and(|t| !t.eliminated && t.life > 0)
                {
                    return Err(invalid());
                }
                let delta = if gain { param(1)? } else { -param(1)? };
                Ok(RefineEffect::Life(target_seat, param(0)?, delta))
            }
            (384, supplied) => {
                let eligible: Vec<_> = s
                    .grid
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &id)| {
                        table
                            .get(id)
                            .filter(|c| {
                                c.career.unwrap_or(0) > 0
                                    && !c.no_upgrade
                                    && table.contains(id + 10_000)
                            })
                            .map(|_| i)
                    })
                    .collect();
                let index = match supplied {
                    Some(RefineResult::Upgrade { grid_index })
                        if eligible.contains(&grid_index) =>
                    {
                        grid_index
                    }
                    Some(_) => return Err(invalid()),
                    None if eligible.is_empty() => return Ok(RefineEffect::None),
                    None => {
                        eligible[crate::offers::OfferRng::new(seed("career-upgrade"))
                            .below(eligible.len())]
                    }
                };
                Ok(RefineEffect::Upgrade(index))
            }
            (385, None) => Ok(RefineEffect::LastStand(param(0)?)),
            (386 | 10_386, Some(RefineResult::Cards { cards })) => {
                let sect = s.profile.character_id / 1_000_000;
                if cards.len() as i64 != param(0)?
                    || !cards.iter().all(|&id| {
                        table.get(id).is_some_and(|c| {
                            regular(c)
                                && c.rarity == 0
                                && matches!(c.sect, Some(1..=4))
                                && c.sect != Some(sect)
                                && c.realm == product.realm
                        })
                    })
                {
                    return Err(invalid());
                }
                Ok(RefineEffect::Cards(cards))
            }
            (450..=454, Some(RefineResult::Cards { cards })) => {
                let element = ["金灵", "水灵", "木灵", "火灵", "土灵"][(card - 450) as usize];
                if cards.len() != 1
                    || !table
                        .get(cards[0])
                        .is_some_and(|c| regular(c) && c.rarity == 0 && c.name.contains(element))
                {
                    return Err(invalid());
                }
                Ok(RefineEffect::Cards(cards))
            }
            (366 | 386 | 10_386 | 450..=454, None) => Err(GlobalError::Unmodeled(format!(
                "product {card} requires RefineProductWithResult"
            ))),
            (_, Some(_)) => Err(invalid()),
            (_, None) => Ok(RefineEffect::None),
        }
    }

    pub(super) fn apply_refine_result(&mut self, seat: usize, effect: RefineEffect) {
        let s = &mut self.seats[seat];
        match effect {
            RefineEffect::None => {}
            RefineEffect::Buff(key, value) => {
                if value > 0 {
                    *s.perms.entry(key).or_default() += value;
                }
            }
            RefineEffect::AttachAnima(id) => {
                s.perms.insert("20055".into(), id);
            }
            RefineEffect::DreamCoral => s.dream_coral += 1,
            RefineEffect::LastStand(speed) => {
                *s.perms.entry("10012".into()).or_default() += speed;
                s.perms.insert("20078".into(), 1);
            }
            RefineEffect::Upgrade(i) => s.grid[i] += 10_000,
            RefineEffect::Cards(cards) => {
                s.exp -= cards.len() as i64;
                for id in cards {
                    s.hand.push(id);
                    s.xian_mo.note_card(id);
                }
            }
            RefineEffect::Life(target, loss, delta) => {
                self.pay_life_cost(target, loss);
                if delta > 0 {
                    self.seats[seat].life += delta;
                } else {
                    self.pay_life_cost(seat, -delta);
                }
            }
        }
    }
}
