//! Strict No-Peeking rollout branching (`fork` / `sanitize_clone_for_seat`).

use std::collections::HashMap;

use crate::card_pool::CardPool;
use crate::offers::OfferRng;
use crate::xian_mo::{
    is_skip_strategy, sample_offer_in_context, sample_schedule, sample_shared_single_pending,
    OfferContext, XianMoSelection, XianMoState, XianMoTables, MAX_VISIT_ROUND, SUAN_NI_NPC_ID,
    VISITS_PER_MATCH,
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
        let seat_schedule = self.seats[seat].xian_mo.npc_display.clone();
        // For isSinglePendingNpc visits, all 8 seats observe the same strategy.
        let seat_shared_single = self.seats[seat]
            .xian_mo
            .strategies
            .iter()
            .find(|s| s.id == i64::from(round))
            .and_then(|s| s.pendings.iter().copied().find(|&id| !is_skip_strategy(id)));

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
                .filter(|s| s.selected >= 1000 && !is_skip_strategy(s.selected) && s.selected != 26001)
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
            let resampled_schedule = if let Some(xm) = xianmo_tables.as_ref() {
                shared_or_resampled_schedule(
                    xm,
                    &seat_schedule,
                    &public_strategies,
                    round,
                    mid_round,
                    branch_seed,
                    opp,
                )?
            } else {
                Vec::new()
            };
            let mut xian_mo = XianMoState {
                npc_display: resampled_schedule,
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
                            let careers: Vec<i64> = src.career_id.into_iter().collect();
                            let held_strategies = xian_mo.held();
                            let held_talents: Vec<i64> = match talent_table.as_ref() {
                                Some(tt) => src
                                    .talents
                                    .iter()
                                    .filter_map(|&id| tt.get(id).map(|t| t.talent_id))
                                    .collect(),
                                None => src.talents.clone(),
                            };
                            let ctx = OfferContext {
                                round,
                                level: src.level,
                                table_characters: &table_characters,
                                careers: &careers,
                                held_strategies: &held_strategies,
                                held_talents: &held_talents,
                                cards: self.cards.as_deref(),
                                owned_cards: &src.grid,
                            };
                            let single = if xm.npc(*npc).is_some_and(|n| n.is_single_pending_npc) {
                                seat_shared_single.or(sample_shared_single_pending(
                                    xm,
                                    *npc,
                                    round,
                                    &table_characters,
                                    &mut xrng,
                                )?)
                            } else {
                                None
                            };
                            let pendings = sample_offer_in_context(
                                xm,
                                *npc,
                                character_id,
                                false,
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

            let mut clean = SeatState {
                profile: src.profile,
                career_id: src.career_id,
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
                talent_resonance_id: None,
                physique_cap_wins: 0,
                fanqu_skipped_exp: 0,
                battle_field_grants: 0,
                battle_field_base_grants: 0,
                replay_ai: false,
                life_lock_used: false,
                innate_element: None,
                curiosity_triggers: 0,
                sword_embryo_choices: Vec::new(),
                sword_forging_attack: 0,
                refine_count: 0,
                product_upgrade_calls: 0,
                wood_body_extra_hp: 0,
                fire_body_extra_hp: 0,
                talent_84_ready: false,
                daoyun_immediate: false,
                blood_damage_counter: 0,
                blood_loss_counter: 0,
                loss_chance_counter: 0,
                nourish_accumulated_life: 0,
                bottle_cards: [0; 3],
                first_replace_free: round > 1,
                jiangsha_used: false,
                survival_used: Vec::new(),
                extra_draw_per_round: 0,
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

fn shared_or_resampled_schedule(
    xm: &XianMoTables,
    seat_schedule: &[(i64, u32)],
    public_strategies: &[XianMoSelection],
    current_round: u32,
    mid_round: bool,
    branch_seed: u64,
    opp: usize,
) -> GlobalResult<Vec<(i64, u32)>> {
    if !seat_schedule.is_empty() {
        let mut rng = OfferRng::new(stream_seed(branch_seed, opp, current_round, "fork-npc-display"));
        let mut schedule = seat_schedule.to_vec();
        let mut used: Vec<i64> = schedule
            .iter()
            .map(|&(npc, _)| npc)
            .filter(|&n| !xm.is_suan_ni_skip(n))
            .collect();
        for (npc, r) in &mut schedule {
            if xm.is_suan_ni_skip(*npc) {
                if let Some(pub_npc) = public_strategies.iter().find_map(|sel| {
                    (sel.id == i64::from(*r))
                        .then(|| xm.strategy(sel.selected).map(|row| row.npc))
                        .flatten()
                        .filter(|&n| !xm.is_suan_ni_skip(n))
                }) {
                    *npc = pub_npc;
                    used.push(pub_npc);
                } else {
                    let eligible: Vec<i64> = xm
                        .npcs
                        .iter()
                        .filter(|n| {
                            n.weight > 0
                                && n.id != SUAN_NI_NPC_ID
                                && n.min_round <= *r
                                && *r <= n.max_round
                                && !used.contains(&n.id)
                        })
                        .map(|n| n.id)
                        .collect();
                    if !eligible.is_empty() {
                        let pick = eligible[rng.below(eligible.len())];
                        *npc = pick;
                        used.push(pick);
                    }
                }
            }
        }
        return Ok(schedule);
    }
    resample_opp_schedule(xm, public_strategies, current_round, mid_round, branch_seed, opp)
}

fn resample_opp_schedule(
    xm: &XianMoTables,
    public_strategies: &[XianMoSelection],
    current_round: u32,
    mid_round: bool,
    branch_seed: u64,
    opp: usize,
) -> GlobalResult<Vec<(i64, u32)>> {
    let mut rng = OfferRng::new(stream_seed(branch_seed, opp, current_round, "fork-npc-display"));
    let mut schedule: Vec<(i64, u32)> = Vec::with_capacity(VISITS_PER_MATCH);
    let mut used_npcs: Vec<i64> = Vec::with_capacity(VISITS_PER_MATCH);
    let mut used_rounds: Vec<u32> = Vec::with_capacity(VISITS_PER_MATCH);

    for sel in public_strategies {
        if let (Ok(r), Some(row)) = (u32::try_from(sel.id), xm.strategy(sel.selected)) {
            if r <= current_round && !used_rounds.contains(&r) {
                schedule.push((row.npc, r));
                if !used_npcs.contains(&row.npc) {
                    used_npcs.push(row.npc);
                }
                used_rounds.push(r);
            }
        }
    }

    if schedule.is_empty() && !mid_round && current_round == 1 {
        return sample_schedule(xm, &mut rng);
    }

    let first_future = if mid_round {
        current_round + 1
    } else {
        current_round.max(2)
    };
    if first_future <= MAX_VISIT_ROUND && schedule.len() < VISITS_PER_MATCH {
        let mut candidates: Vec<u32> = (first_future..=MAX_VISIT_ROUND)
            .filter(|r| !used_rounds.contains(r))
            .collect();
        let needed = (VISITS_PER_MATCH - schedule.len()).min(candidates.len());
        let mut chosen_rounds = Vec::with_capacity(needed);
        for _ in 0..needed {
            let idx = rng.below(candidates.len());
            chosen_rounds.push(candidates.swap_remove(idx));
        }
        chosen_rounds.sort_unstable();
        for round in chosen_rounds {
            let eligible: Vec<i64> = xm
                .npcs
                .iter()
                .filter(|n| {
                    n.weight > 0
                        && n.id != SUAN_NI_NPC_ID
                        && n.min_round <= round
                        && round <= n.max_round
                        && !used_npcs.contains(&n.id)
                })
                .map(|n| n.id)
                .collect();
            let fallback: Vec<i64> = if eligible.is_empty() {
                xm.npcs
                    .iter()
                    .filter(|n| n.weight > 0 && n.id != SUAN_NI_NPC_ID && !used_npcs.contains(&n.id))
                    .map(|n| n.id)
                    .collect()
            } else {
                eligible
            };
            if fallback.is_empty() {
                return Err(GlobalError::Unmodeled(
                    "xianmo fork schedule sampling exhausted".into(),
                ));
            }
            let npc = fallback[rng.below(fallback.len())];
            used_npcs.push(npc);
            schedule.push((npc, round));
        }
    }
    schedule.sort_by_key(|&(_, r)| r);
    Ok(schedule)
}
