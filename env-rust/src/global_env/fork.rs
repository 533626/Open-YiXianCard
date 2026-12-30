//! Strict No-Peeking rollout branching (`fork` / `sanitize_clone_for_seat`).

use std::collections::HashMap;

use crate::card_pool::CardPool;
use crate::offers::OfferRng;
use crate::xian_mo::{
    is_plain_skip, is_public_pick, sample_offer_in_context, sample_schedule, sample_shared_single_pending,
    sample_visit_npc, XianMoSelection, XianMoState, XianMoTables, MAX_VISIT_ROUND,
    SECOND_VISIT_ROUNDS, VISITS_PER_MATCH,
};

use super::{stream_seed, GlobalError, GlobalResult, MatchState, SeatState, SEAT_COUNT};

impl MatchState {
    /// Decouple match, matchmaking, and pool RNG streams on an unsanitized branch.
    pub fn reseed_branch(&mut self, branch_seed: u64) {
        let pinned_pair = self.current_pinned_pair(0);
        self.config.seed = branch_seed;
        self.matchmaker.dynamic_only = true;
        self.matchmaker.pinned_pair = pinned_pair;
        let mut prng = crate::matchmaking::PairRng::new(branch_seed ^ 0x000A_11CE_B007);
        prng.shuffle(&mut self.matchmaker.seats_order);
        for (idx, pool) in self.pools.iter_mut().enumerate() {
            if let Some(p) = pool.as_mut() {
                p.reseed(stream_seed(branch_seed, idx, self.round, "draw"));
            }
        }
    }

    /// Snapshot `seat`'s already-announced current-round pairing (before
    /// rewriting `config.seed` or `matchmaker`) so forked rollouts stay paired
    /// with the visible `nextOpponents[seat]` at `self.round` while
    /// re-randomizing all unseen future pairings.
    fn current_pinned_pair(&self, seat: usize) -> Option<(u32, usize, usize, bool)> {
        let alive: Vec<usize> = self
            .seats
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.eliminated)
            .map(|(i, _)| i)
            .collect();
        if alive.len() < 2 {
            return None;
        }
        let pair_seed = stream_seed(self.config.seed, 0, self.round, "matchmaking");
        let pairs = self
            .matchmaker
            .clone()
            .pair_round(self.round, &alive, pair_seed)
            .ok()?;
        pairs.into_iter().find_map(|p| {
            if p.p1 == seat {
                Some((self.round, seat, p.p2, p.is_mirror))
            } else if !p.is_mirror && p.p2 == seat {
                Some((self.round, seat, p.p1, false))
            } else {
                None
            }
        })
    }

    /// Enforce strict No-Peeking isolation on a cloned match for rollout
    /// branching from `seat`'s perspective under `branch_seed`:
    /// - Rewinds `opp != seat` to `pending_pre_round_seats[opp]` if invoked
    ///   mid-round and clears pending wave/overlay/error buffers.
    /// - Scrubs every private `SeatState` and `XianMoState` field on `opp != seat`,
    ///   retaining only public observables + non-starving public round baselines.
    /// - Rebuilds anonymous `pools[opp]` (deducting `opp.grid`) and samples
    ///   `opp.hand` (`<= opp.level`) under `branch_seed`.
    /// - Preserves `seat`'s own boundary while reseeding `config.seed`,
    ///   `pools[seat]`, and R1–R7 `Matchmaker` unseen pairings.
    pub fn sanitize_clone_for_seat(&mut self, seat: usize, branch_seed: u64) -> GlobalResult<()> {
        self.seat(seat)?;
        self.restore_puppet_seats();
        let pinned_pair = self.current_pinned_pair(seat);
        let mid_round = self.pending_pre_round_seats.len() == SEAT_COUNT;
        if mid_round {
            for opp in 0..SEAT_COUNT {
                if opp != seat {
                    self.seats[opp] = self.pending_pre_round_seats[opp].clone();
                }
            }
        }
        self.pending_pre_round_seats.clear();
        self.pending_round_invalid = 0;
        self.pending_round_talent_choices.clear();
        self.pending_round_card_picks.clear();
        self.puppet_overlay.clear();
        self.last_battle_errors.clear();
        for opp in 0..SEAT_COUNT {
            if opp != seat {
                self.pending_talent_ranks[opp].clear();
                self.pending_xianmo_card_ranks[opp].clear();
                self.pending_pick_indices[opp].clear();
            }
        }

        self.config.seed = branch_seed;
        if let Some(Some(pool)) = self.pools.get_mut(seat) {
            pool.reseed(stream_seed(branch_seed, seat, self.round, "draw"));
        }

        self.matchmaker.dynamic_only = true;
        self.matchmaker.pinned_pair = pinned_pair;
        let mut prng = crate::matchmaking::PairRng::new(branch_seed ^ 0x000A_11CE_B007);
        prng.shuffle(&mut self.matchmaker.seats_order);

        let round = self.round;
        let season = self.config.season_mechanism;
        let xianmo_tables = self.xianmo.as_deref().cloned();
        let talent_table = self.talents.as_deref().cloned();
        let table_characters: Vec<i64> = self.seats.iter().map(|s| s.profile.character_id).collect();
        let own = &self.seats[seat].xian_mo;
        let seat_schedule = if let Some(xm) = xianmo_tables.as_ref() {
            fork_schedule(xm, &self.seats, seat, round, mid_round, branch_seed)?
        } else {
            Vec::new()
        };
        let seat_shared_single = xianmo_tables.as_ref().and_then(|xm| own.original_offer(xm, round));

        for opp in 0..SEAT_COUNT {
            if opp == seat {
                continue;
            }
            let src = self.seats[opp].clone();
            let hand_len = src.hand.len();
            let character_id = src.profile.character_id;
            let public_strategies: Vec<XianMoSelection> = src
                .xian_mo
                .strategies
                .iter()
                .filter(|s| is_public_pick(s.selected) && s.selected != 26001)
                .map(|s| XianMoSelection {
                    id: s.id,
                    pendings: vec![s.selected],
                    selected: s.selected,
                })
                .collect();

            let mut perms = HashMap::new();
            if let Some(cap) = src.profile.natural_physique_limit(round) {
                perms.insert(super::PHYSIQUE_LIMIT.into(), cap);
            }
            let mut resampled_schedule = seat_schedule.clone();
            // An exclusive SuanNi pick or a plain skip proves this seat
            // already spent its one summon. Keep all private menus scrubbed.
            let mut suan_ni_used = false;
            if let Some(xm) = xianmo_tables.as_ref() {
                for selection in &public_strategies {
                    if let Some(npc) = selected_visitor(xm, selection.selected)
                        .filter(|&n| is_plain_skip(selection.selected) || xm.is_suan_ni_skip(n))
                    {
                        suan_ni_used = true;
                        if let Some(slot) = resampled_schedule.iter_mut()
                            .find(|(_, r)| i64::from(*r) == selection.id)
                        {
                            slot.0 = npc;
                        }
                    }
                }
            }
            let mut xian_mo = XianMoState {
                npc_display: resampled_schedule,
                suan_ni_used,
                transformed_34001: public_strategies.iter().any(|s| s.selected == 34001),
                strategies: public_strategies,
                ..Default::default()
            };

            if !mid_round && !src.eliminated {
                if let Some(xm) = xianmo_tables.as_ref() {
                    if let Some((npc, _)) = xian_mo.npc_display.iter().find(|&&(_, r)| r == round) {
                        if !xian_mo.strategies.iter().any(|s| s.id == i64::from(round)) {
                            let mut xrng =
                                OfferRng::new(stream_seed(branch_seed, opp, round, "xianmo"));
                            let inputs = super::xianmo_hooks::SeatOfferInputs::from_parts(
                                &src,
                                &xian_mo,
                                talent_table.as_ref(),
                                false,
                            );
                            let ctx = inputs.ctx(round, src.level, &table_characters, self.cards.as_deref());
                            let single = if xm.npc(*npc).is_some_and(|n| n.is_single_pending_npc) {
                                if let Some((_, id)) = seat_shared_single.filter(|(n, _)| n == npc) {
                                    Some(id)
                                } else {
                                    let mut rng = OfferRng::new(stream_seed(
                                        branch_seed, 0, round, "xianmo-single",
                                    ));
                                    sample_shared_single_pending(xm, *npc, round, &table_characters, &mut rng)?
                                }
                            } else {
                                None
                            };
                            let pendings = sample_offer_in_context(
                                xm,
                                *npc,
                                character_id,
                                xian_mo.suan_ni_used,
                                &ctx,
                                single,
                                &mut xrng,
                            )?;
                            xian_mo.remaining_refresh_count =
                                xm.npc(*npc).map_or(0, |n| n.refresh_count);
                            xian_mo.strategies.push(XianMoSelection {
                                id: i64::from(round),
                                pendings,
                                selected: 0,
                            });
                        }
                    }
                }
            }

            // Reconstruct the recurring grant without copying private counters.
            let extra_draw_per_round = talent_table.as_ref().map_or(0, |t| t.lamp_draws(&src.talents));
            let mut clean = SeatState {
                profile: src.profile,
                career_id: src.career_id,
                relic_type: None,
                dream_coral: 0,
                round,
                level: src.level,
                exp: src.exp,
                life: src.life,
                hand: Vec::with_capacity(hand_len),
                grid: src.grid,
                ready: false,
                eliminated: src.eliminated,
                placement: src.placement,
                chance: crate::levels::chance_income(round),
                talents: src.talents,
                daoyun_candidates: Vec::new(),
                talent_candidates: Vec::new(),
                selected_daoyun: Vec::new(),
                dao_yun: 0,
                daoyun_owed: Vec::new(),
                extra_max_hp: 2 * (i64::from(round) - 1),
                physique_noheal: 0,
                fate_strategies: Vec::new(),
                talent_resonance_id: None,
                resonance_flags: Default::default(),
                resonance_cards: Vec::new(),
                resonance_removals: Vec::new(),
                physique_cap_wins: 0,
                fanqu_skipped_exp: 0,
                battle_field_grants: 0,
                battle_field_base_grants: 0,
                replay_ai: false,
                life_lock_used: false,
                innate_element: None,
                curiosity_triggers: 0,
                curiosity_upgrade_round: None,
                received_catnip_by_exchange: false,
                sword_embryo_choices: Vec::new(),
                sword_forging_attack: 0,
                pending_forging_win: None,
                refine_count: 0,
                product_upgrade_calls: 0,
                wood_body_extra_hp: 0,
                fire_body_extra_hp: 0,
                talent_84_ready: false,
                daoyun_immediate: false,
                daoyun_from_refine: false,
                extra_daoyun_picks: 0,
                blood_damage_counter: 0,
                blood_damage_draws: 0,
                blood_loss_counter: 0,
                loss_chance_counter: 0,
                nourish_accumulated_life: 0,
                bottle_cards: [0; 3],
                first_replace_free: round > 1,
                jiangsha_used: false,
                survival_used: Vec::new(),
                extra_draw_per_round,
                wujian_cards: [0; 3],
                fzjx_careers: src.fzjx_careers,
                pending_fzjx_levels: Vec::new(),
                talent_27_upgraded: false,
                perms,
                xian_mo,
                last_opponent_grid: Vec::new(),
            };

            let was_fitted = self
                .pools
                .get(opp)
                .and_then(|p| p.as_ref())
                .map(|p| p.fitted_weights)
                .unwrap_or(false);
            let exclude_realm = talent_table
                .as_ref()
                .is_some_and(|t| t.held_has_talent_id(&clean.talents, 42))
                .then_some(1);
            let opp_sect = character_id / 1_000_000;
            let opp_career = clean.career_id;

            let mut rebuilt_pool = match self.pool_templates.get(opp).and_then(Option::as_ref) {
                Some(tpl) => {
                    let mut pool = CardPool::from_entries(
                        (**tpl).clone(),
                        stream_seed(branch_seed, opp, round, "opp_hand"),
                    );
                    pool.wanxiang = self.pools.get(opp).and_then(Option::as_ref)
                        .and_then(|p| p.wanxiang.clone());
                    if clean.xian_mo.held().contains(&39001) {
                        clean.xian_mo.temp_arr_datas.insert(39001, pool.rotate_wanxiang()?);
                        clean.xian_mo.wanxiang_rotated = true;
                    }
                    pool.fitted_weights = was_fitted;
                    pool.unlock(opp_sect, opp_career, clean.level);
                    for (&min_realm, &fz_career) in &clean.fzjx_careers {
                        pool.add_fzjx_career(fz_career, min_realm, clean.level);
                    }
                    if let Some(realm) = exclude_realm {
                        pool.remove_realm(realm);
                    }
                    for &cid in &clean.grid {
                        if cid != 0 {
                            let key = self.cards.as_ref().map_or(cid, |cards| {
                                crate::cards::pool_key(cards, cid, self.config.season_mechanism)
                            });
                            // A deployed card reveals its family, not its position.
                            pool.draw_by_card_id(key, clean.level);
                        }
                    }
                    Some(pool)
                }
                None => self.pools.get(opp).and_then(|p| p.as_ref()).cloned().map(|mut p| {
                    p.reseed(stream_seed(branch_seed, opp, round, "opp_hand"));
                    p
                }),
            };

            if !clean.eliminated && hand_len > 0 {
                if let Some(pool) = rebuilt_pool.as_mut() {
                    for _ in 0..hand_len {
                        match pool.draw_any(opp_sect, opp_career, clean.level) {
                            Some(cid) => clean.hand.push(cid),
                            None => break,
                        }
                    }
                }
            }
            if let Some(pool) = rebuilt_pool.as_mut() {
                let _ = season;
                pool.reseed(stream_seed(branch_seed, opp, round, "draw"));
            }
            if opp < self.pools.len() {
                self.pools[opp] = rebuilt_pool;
            }
            self.seats[opp] = clean;
        }
        Ok(())
    }
}

fn selected_visitor(xm: &XianMoTables, selected: i64) -> Option<i64> {
    if is_plain_skip(selected) {
        Some(selected)
    } else {
        xm.strategy(selected).map(|row| row.npc)
    }
}

/// One shared schedule per branch. Only the observer's own menu/echo
/// and opponents' public selections may constrain a missing schedule.
fn fork_schedule(
    xm: &XianMoTables,
    seats: &[SeatState],
    observer: usize,
    current_round: u32,
    mid_round: bool,
    branch_seed: u64,
) -> GlobalResult<Vec<(i64, u32)>> {
    let own = &seats[observer].xian_mo;
    let mut schedule = own.npc_display.clone();
    let missing = schedule.is_empty();
    if !missing && !schedule.iter().any(|&(npc, _)| xm.is_suan_ni_skip(npc)) {
        return Ok(schedule);
    }
    let mut rng = OfferRng::new(stream_seed(branch_seed, observer, current_round, "fork-npc-display"));
    for (seat, s) in seats.iter().enumerate() {
        let echo = own.suan_ni.as_ref().filter(|_| seat == observer);
        for pick in s.xian_mo.strategies.iter().chain(echo) {
            let Ok(r) = u32::try_from(pick.id) else { continue };
            if r == 0 || r > current_round {
                continue;
            }
            let visible = selected_visitor(xm, pick.selected).filter(|_| pick.selected != 26001);
            let npc = if seat == observer {
                own.original_offer(xm, r).map(|(npc, _)| npc).or(visible)
            } else {
                visible
            };
            let Some(npc) = npc else { continue };
            if let Some((known, _)) = schedule.iter_mut().find(|(_, when)| *when == r) {
                if xm.is_suan_ni_skip(*known) && !xm.is_suan_ni_skip(npc) {
                    *known = npc;
                }
            } else if missing {
                schedule.push((npc, r));
            }
        }
    }
    if missing {
        if schedule.is_empty() && !mid_round && current_round == 1 {
            return sample_schedule(xm, &mut rng);
        }
        let next = current_round.saturating_add(u32::from(mid_round)).max(2);
        if schedule.len() < VISITS_PER_MATCH && next <= MAX_VISIT_ROUND {
            for r in remaining_visit_rounds(&schedule, next, &mut rng) {
                schedule.push((0, r));
            }
        }
        schedule.sort_by_key(|&(_, round)| round);
    }
    let mut used: Vec<_> = schedule.iter().map(|&(npc, _)| npc).collect();
    for (npc, r) in &mut schedule {
        let special_skip = xm.is_suan_ni_skip(*npc).then_some(*npc);
        if (missing && *npc == 0) || special_skip.is_some() {
            if let Some(sampled) = sample_visit_npc(xm, *r, &used, special_skip, &mut rng) {
                *npc = sampled;
                used.push(sampled);
            } else if *npc == 0 {
                return Err(GlobalError::Unmodeled("xianmo fork schedule sampling exhausted".into()));
            }
        }
    }
    Ok(schedule)
}

/// Condition sample_schedule's 34 possible round triples on the known
/// visits. Don't backfill unknown past slots or invent a fourth visit.
fn remaining_visit_rounds(
    known: &[(i64, u32)],
    next: u32,
    rng: &mut OfferRng,
) -> Vec<u32> {
    let seen = |r| known.iter().any(|&(_, when)| when == r);
    let mut candidates = Vec::new();
    let mut fewest_missing = usize::MAX;
    let mut total = 0;
    for &second in SECOND_VISIT_ROUNDS {
        // Uniform second, then uniform third. 1260 is a common multiple
        // of the possible numbers of third-visit slots (9, 7, 6, 5, 4, 3).
        let weight = 1260 / (MAX_VISIT_ROUND - second - 1) as usize;
        for third in second + 2..=MAX_VISIT_ROUND {
            let rounds = [second, third];
            if !known.iter().all(|&(_, r)| r == 1 || rounds.contains(&r)) {
                continue;
            }
            let missing = rounds.iter().filter(|&&r| r < next && !seen(r)).count();
            if missing > fewest_missing {
                continue;
            }
            if missing < fewest_missing {
                candidates.clear();
                total = 0;
                fewest_missing = missing;
            }
            total += weight;
            candidates.push((total, rounds));
        }
    }
    if total == 0 {
        // An explicitly nonstandard history takes precedence.
        return Vec::new();
    }
    let roll = rng.below(total);
    let (_, rounds) = candidates.into_iter().find(|(end, _)| roll < *end).unwrap();
    rounds.into_iter().filter(|&r| r >= next && !seen(r)).collect()
}
