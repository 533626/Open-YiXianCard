//! A server-supplied card for a replacement gift. No ordinary redraw or
//! additional roll is made when a receipt is supplied.
use super::{GlobalError, GlobalResult, SeatState, NO_SEASON_MECHANISM};
use crate::card_pool::CardPool;
use crate::cards::{self, CardTable};
use crate::xian_mo::wuxing_element_index;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplaceSource {
    Generated,
    Pool,
}

fn invalid() -> GlobalError {
    GlobalError::IllegalAction("invalid replacement source or reward".into())
}

pub(super) fn jade_candidates(
    s: &SeatState,
    table: &CardTable,
    season: i64,
) -> Vec<i64> {
    let preferred = crate::xian_mo::first_grid_element(&s.grid, table);
    let mut candidates = table.star1_ids_where(|info| {
        info.sect == Some(3)
            && !info.hidden
            && info.available_in_season(season)
            && (1..=s.level.min(5)).contains(&info.realm)
            && wuxing_element_index(info).is_some()
    });
    let matches = |&id: &i64| table.get(id).and_then(wuxing_element_index) == preferred;
    if preferred.is_some() && candidates.iter().any(matches) {
        candidates.retain(matches);
    }
    candidates
}

/// Simulate only a physical jade receipt on a scratch pool. Both debits
/// are committed together with the payment after all checks have passed.
#[allow(clippy::too_many_arguments)]
pub(super) fn validate(
    s: &SeatState,
    table: &CardTable,
    pool: &CardPool,
    season: i64,
    card: i64,
    pool_debit: i64,
    reward: i64,
    source: ReplaceSource,
) -> GlobalResult<Option<CardPool>> {
    let old = table.get(card).ok_or_else(invalid)?;
    let new = table
        .get(reward)
        .filter(|_| reward > 0)
        .ok_or_else(invalid)?;
    let family = cards::base_id(card);
    let sect = s.profile.character_id / 1_000_000;
    let element = |id| table.get(id).and_then(wuxing_element_index);
    let preferred = crate::xian_mo::first_grid_element(&s.grid, table);
    if source == ReplaceSource::Pool {
        if family != 7_000_109 || element(reward).is_none() {
            return Err(invalid());
        }
        let mut next = pool.clone();
        next.delete_by_card_id(cards::pool_key(table, card, season), pool_debit);
        let personal = (season == NO_SEASON_MECHANISM).then_some((sect, s.career_id));
        if preferred.is_some()
            && element(reward) != preferred
            && next.live_entries().any(|e| {
                e.min_realm <= crate::levels::LEVEL_HUA_SHEN
                    && personal.is_none_or(|(sect, career)| e.belongs_to(sect, career))
                    && element(e.card_id) == preferred
            })
        {
            return Err(invalid());
        }
        if next.draw_talent(personal, |id| id == reward) != Some(reward) {
            return Err(invalid());
        }
        return Ok(Some(next));
    }

    let allowed = match family {
        99_000_000 => table.exact_chance_voucher_ids(old.realm).contains(&reward),
        99_000_001..=99_000_003 => {
            cards::card_star(reward) == 1
                && (old.realm..=(old.realm + 1).min(6)).contains(&new.realm)
                && new.subcategory == family - 99_000_000 + 1
                && (new.subcategory != cards::SUBCAT_MISHU || new.sect == Some(sect))
        }
        // The unknown-card pool isn't public. Only validate a real card ID.
        99_000_004 => true,
        99_000_005 => s.career_id.is_some_and(|career| {
            career > 0
                && table
                    .career_realm_ids(career, (old.realm + 1).min(5))
                    .contains(&reward)
        }),
        6_000_009 | 6_000_010 | 6_000_015 => {
            // Painter rewards use catalog entries, including exhausted names,
            // just like draw_gift_*. Only 妙笔生花 upgrades the printed card.
            let base = cards::base_id(reward);
            pool.entries.iter().any(|e| {
                e.card_id == base
                    && e.owner.is_none()
                    && e.min_realm <= s.level
                    && match family {
                        6_000_009 => {
                            reward == base && e.sect == Some(sect) && e.min_realm == s.level
                        }
                        6_000_010 => {
                            reward == base
                                && e.min_realm >= 2
                                && e.career.is_some_and(|job| job != 4)
                        }
                        _ => {
                            reward == base + 10_000
                                && e.min_realm >= 3
                                && e.belongs_to(sect, s.career_id)
                                && cards::is_random_upgrade_target(table, base)
                        }
                    }
            })
        }
        7_000_109 => jade_candidates(s, table, season).contains(&reward),
        _ => false,
    };
    if !allowed {
        return Err(invalid());
    }
    Ok(None)
}
