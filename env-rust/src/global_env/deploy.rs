use super::*;

/// The execution loop moves the first matching hand copy to each occupied slot.
/// Removing copies in that same order preserves duplicate cards and bench order.
fn bench_after_deploy(stock: &[i64], formation: &[i64]) -> GlobalResult<Vec<i64>> {
    let mut bench = stock.to_vec();
    for &card in formation.iter().filter(|&&card| card != 0) {
        let index = bench.iter().position(|&held| held == card).ok_or_else(|| {
            GlobalError::IllegalAction(format!("deployment exceeds held copies of {card}"))
        })?;
        bench.remove(index);
    }
    Ok(bench)
}

#[test]
fn candidate_bench_consumes_owned_copies_in_execution_order() {
    assert_eq!(bench_after_deploy(&[9, 15, 9, 3, 9, 20], &[9, 0, 3, 9]).unwrap(), [15, 9, 20]);
    assert!(bench_after_deploy(&[9], &[9, 9]).is_err());
}

fn beam_score(own: &SeatState, weight: f64, won: bool, hp: i64, damage: Option<i64>, end: i64) -> f64 {
    let base = (if won { 1.0 } else { 0.0 }) + hp as f64 / 1000.0;
    // Damage is signed from P1. Do not reward a loss without a survival receipt.
    if weight <= 0.0 || own.level >= 5 || (!won && damage.is_none_or(|d| d.abs() >= own.life)) {
        return base;
    }
    let cap = own.effective_physique_cap();
    let banked = if cap > 0 { end.min(cap) } else { end };
    let gain = (banked - own.perms.get("10023").copied().unwrap_or(0)).max(0);
    base + weight * gain as f64
}

impl MatchState {
    /// Beam-search deployment for one seat, evaluated by real battles
    /// against the listed opponents' current formations (public info).
    pub fn beam_deploy(
        &self,
        seat: usize,
        pool: &[i64],
        cap: usize,
        opponents: &[usize],
    ) -> GlobalResult<Vec<i64>> {
        self.beam_deploy_inner(seat, pool, cap, opponents, None, None, false, None, 0.0)
    }

    /// Price a payment hint from cards the seat actually owns. The candidate
    /// pool can omit non-deployables, which still count in the leftover hand.
    pub fn beam_deploy_payment_hint(
        &self,
        seat: usize,
        pool: &[i64],
        cap: usize,
        opponents: &[usize],
        lite: bool,
    ) -> GlobalResult<Vec<i64>> {
        self.beam_deploy_weighted(seat, pool, cap, opponents, lite, true, true, 0.0)
    }

    /// Search-only objective for explicit beam requests, including payment shields.
    pub fn beam_deploy_weighted(
        &self,
        seat: usize,
        pool: &[i64],
        cap: usize,
        opponents: &[usize],
        lite: bool,
        fast: bool,
        payment_hint: bool,
        weight: f64,
    ) -> GlobalResult<Vec<i64>> {
        let stock;
        let held = if payment_hint {
            let own = self.seats.get(seat).ok_or_else(|| {
                GlobalError::IllegalAction(format!("payment hint seat {seat} out of range"))
            })?;
            if own.grid.iter().any(|&card| card != 0) {
                stock = own.hand.iter().chain(&own.grid).copied()
                    .filter(|&card| card != 0).collect::<Vec<_>>();
                Some(stock.as_slice())
            } else {
                Some(own.hand.as_slice())
            }
        } else {
            None
        };
        if lite {
            self.beam_deploy_lite_inner(seat, pool, cap, opponents, None, None, held, weight)
        } else {
            self.beam_deploy_inner(seat, pool, cap, opponents, None, None, fast || payment_hint, held, weight)
        }
    }

    /// Pre-economy screening search: same greedy construction and seed
    /// comparison as [`Self::beam_deploy`], but only one bench-swap pass
    /// plus one pairwise-swap pass and no short-deck pass. Callers that
    /// need the combat formation must run the full search afterwards.
    pub fn beam_deploy_fast(
        &self,
        seat: usize,
        pool: &[i64],
        cap: usize,
        opponents: &[usize],
    ) -> GlobalResult<Vec<i64>> {
        self.beam_deploy_inner(seat, pool, cap, opponents, None, None, true, None, 0.0)
    }

    /// Lite beam-search deployment for one seat (budget `"lite"`):
    /// the best of the caller's seed, the pool-order fill and the
    /// top-tier fill, polished by a single 2-opt swap/rotation pass
    /// and a single bench-swap pass. See [`Self::beam_deploy_lite_inner`].
    pub fn beam_deploy_lite(
        &self,
        seat: usize,
        pool: &[i64],
        cap: usize,
        opponents: &[usize],
    ) -> GlobalResult<Vec<i64>> {
        self.beam_deploy_lite_inner(seat, pool, cap, opponents, None, None, None, 0.0)
    }

    /// Consume+Sustain deck limit (`CheckCardToDeckLimit`): base 2
    /// plus 2015's `+{otherParams[1]}` extra continuous/consume card
    /// when held. Applies to deployment and post-fusion returns.
    pub fn limited_deck_cap(&self, seat: usize) -> usize {
        let bonus = if self.seats[seat].xian_mo.held().contains(&2015) {
            self.xianmo
                .as_ref()
                .and_then(|t| t.strategy(2015))
                .and_then(|r| r.other_params.get(1).copied())
                .unwrap_or(1)
        } else {
            0
        };
        (2 + bonus.max(0)) as usize
    }

    /// Beam-search deployment against published fighters. A diagnostic
    /// may supply explicit fixtures (`opp_seats`) and a seed (`extra_seed`).
    /// Greedily appends the best-scoring card (deduped by card id per step)
    /// until the cap is filled, then evaluates the `pool[..take]` seed
    /// candidate (plus reverse-seed, top-tier, and `extra_seed` candidates in
    /// the same batch), and alternates 1-card bench-swap passes with up to 3
    /// passes of 2-opt pairwise swaps in a 3-pass outer loop (improvement-only,
    /// 1e-9 threshold; early exit when an outer pass makes no improvement).
    /// Score per battle: win=1 plus hpDelta/1000. Returns the formation.
    pub fn beam_deploy_with_opponents(
        &self,
        seat: usize,
        pool: &[i64],
        cap: usize,
        opponents: &[usize],
        opp_seats: Option<&[SeatState]>,
        extra_seed: Option<&[i64]>,
    ) -> GlobalResult<Vec<i64>> {
        self.beam_deploy_inner(seat, pool, cap, opponents, opp_seats, extra_seed, false, None, 0.0)
    }

    /// Shared search body: `fast = false` is the full combat search,
    /// `fast = true` is the pre-economy board-vs-bench screening pass.
    pub(super) fn beam_deploy_inner(
        &self,
        seat: usize,
        pool: &[i64],
        cap: usize,
        opponents: &[usize],
        opp_seats: Option<&[SeatState]>,
        extra_seed: Option<&[i64]>,
        fast: bool,
        stock_at_deploy: Option<&[i64]>,
        weight: f64,
    ) -> GlobalResult<Vec<i64>> {
        let rivals = opp_seats.map_or_else(
            || std::borrow::Cow::Owned(self.planning_rivals()), std::borrow::Cow::Borrowed,
        );
        let opponents: Vec<usize> = opponents
            .iter()
            .copied()
            .filter(|&o| o != seat && o < SEAT_COUNT && rivals.get(o).is_some_and(|s| !s.eliminated))
            .collect();
        if opponents.is_empty() || pool.is_empty() || cap == 0 {
            return Ok(Vec::new());
        }
        let real_init = real_initiative_enabled();
        let public_initiative: Vec<_> = if real_init {
            opponents.iter().map(|&o| {
                self.public_rival_initiative_bounds(&rivals[o])
            }).collect()
        } else {
            Vec::new()
        };
        let mut card_cache: std::collections::HashMap<i64, yixian_engine::CardDefinition> =
            std::collections::HashMap::new();
        for &cid in pool.iter() {
            if cid == 0 || card_cache.contains_key(&cid) {
                continue;
            }
            if let Some(def) = yixian_engine::original_card_definition_by_id(cid) {
                card_cache.insert(cid, def);
            }
        }
        if let Some(def) = yixian_engine::original_card_definition_by_id(0) {
            card_cache.insert(0, def);
        }
        // 2. Lazily built (opponent, first_side, p1 deck length) duel
        // templates: a complete shared `BattleFixture` per triple with p1's
        // cards cleared (assembled per candidate from `card_cache` below),
        // the complete p2 player, and the deterministic fallback seed in
        // `source.synthetic_decision_fallback_seed`. Keyed by side so the
        // `armed_3013` first-dependent fork stays bit-identical, and by deck
        // length so the template's `p1.active_slot_count` always equals the
        // overlaid count: the talent-gated deck-start helpers take
        // `&FixturePlayer` (deref coercion) and read the base count, so a
        // single count per (opponent, side) would diverge from the owned
        // fixture for seats holding talents 52/125/198 or xian-mo 7061.
        // Stored as `GlobalResult` so a template build failure surfaces only
        // when a battle with that key actually runs, matching the lazy
        // per-battle errors of `build_battle_fixture_with_seat_override`.
        // Entries are built on demand for triples actually queued in `flat`
        // (before the `par_iter`, so `battle_one` only borrows `&BattleFixture`
        // immutably: zero `p1`/`p2` clones and zero fixture allocation per
        // battle), so single-side initiative batches skip half the
        // `build_fixture_player_for_seat` calls.
        let mut templates: std::collections::HashMap<(usize, u8, usize), GlobalResult<BattleFixture>> =
            std::collections::HashMap::new();
        let mut score_cache: std::collections::HashMap<Vec<i64>, f64> =
            std::collections::HashMap::new();
        let round = self.round;
        let parent_physical_width = self
            .seats
            .get(seat)
            .map(|s| s.grid.len().min(8))
            .unwrap_or(0);
        let physical_len = |cand: &[i64]| -> usize {
            cand.len().max(parent_physical_width).min(8)
        };
        let mut evaluate = |cands: &[Vec<i64>]| -> GlobalResult<Vec<f64>> {
            let mut uniq_misses: Vec<&Vec<i64>> = Vec::new();
            let mut miss_pos: std::collections::HashMap<&Vec<i64>, usize> =
                std::collections::HashMap::new();
            for c in cands.iter() {
                if !score_cache.contains_key(c) && !miss_pos.contains_key(c) {
                    miss_pos.insert(c, uniq_misses.len());
                    uniq_misses.push(c);
                }
            }
            if !uniq_misses.is_empty() {
                let benches = stock_at_deploy.map(|stock| {
                    uniq_misses.iter().map(|c| bench_after_deploy(stock, c))
                        .collect::<GlobalResult<Vec<_>>>()
                }).transpose()?;
                let mut flat: Vec<(usize, usize, yixian_engine::PlayerSide)> =
                    Vec::with_capacity(uniq_misses.len() * opponents.len() * 2);
                let mut counts: Vec<Vec<usize>> = Vec::with_capacity(uniq_misses.len());
                for (candidate_idx, c) in uniq_misses.iter().enumerate() {
                    let mut opp_cnts = Vec::with_capacity(opponents.len());
                    let own_initiative = if real_init {
                        let own = &self.seats[seat];
                        let hand_size = benches.as_ref().map_or(own.hand.len(), |b| b[candidate_idx].len());
                        own.exp + self.seat_speed_with_hand_size(own, c, round, hand_size as i64)
                    } else {
                        0
                    };
                    for (index, &o) in opponents.iter().enumerate() {
                        if !real_init {
                            flat.push((candidate_idx, o, yixian_engine::PlayerSide::P1));
                            flat.push((candidate_idx, o, yixian_engine::PlayerSide::P2));
                            opp_cnts.push(2);
                        } else {
                            let (low, high) = public_initiative[index];
                            if own_initiative > high {
                                flat.push((candidate_idx, o, yixian_engine::PlayerSide::P1));
                                opp_cnts.push(1);
                            } else if own_initiative < low {
                                flat.push((candidate_idx, o, yixian_engine::PlayerSide::P2));
                                opp_cnts.push(1);
                            } else {
                                flat.push((candidate_idx, o, yixian_engine::PlayerSide::P1));
                                flat.push((candidate_idx, o, yixian_engine::PlayerSide::P2));
                                opp_cnts.push(2);
                            }
                        }
                    }
                    counts.push(opp_cnts);
                }
                {
                    let mut needed: Vec<(usize, u8, usize)> = Vec::new();
                    for &(index, o, side) in flat.iter() {
                        let cand = uniq_misses[index];
                        let side_key = if side == yixian_engine::PlayerSide::P1 {
                            0u8
                        } else {
                            1u8
                        };
                        let deck_len = physical_len(cand).max(1);
                        if !templates.contains_key(&(o, side_key, deck_len))
                            && !needed.contains(&(o, side_key, deck_len))
                        {
                            needed.push((o, side_key, deck_len));
                        }
                    }
                    for (o, side_key, deck_len) in needed {
                        let side = if side_key == 0 {
                            yixian_engine::PlayerSide::P1
                        } else {
                            yixian_engine::PlayerSide::P2
                        };
                        let p2_ov = Some(&rivals[o]);
                        let fallback_seed = self.planning_battle_seed(seat, o);
                        let built = (|| -> GlobalResult<BattleFixture> {
                            let mut p1_base = self.build_fixture_player_for_seat(
                                seat,
                                None,
                                seat,
                                o,
                                p2_ov,
                                Some(&[]),
                                side,
                                None,
                            )?;
                            p1_base.cards.clear();
                            p1_base.active_slot_count = deck_len;
                            let p2_full = self.build_fixture_player_for_seat(
                                o, p2_ov, seat, o, p2_ov, None, side, Some(&[]),
                            )?;
                            Ok(BattleFixture {
                                schema_version: 1,
                                source: Some(yixian_engine::fixture::FixtureSource {
                                    round: Some(round as i64),
                                    game_mode: Some(2),
                                    robust_decisions: super::robust_beam_enabled(),
                                    synthetic_decision_fallback_seed: Some(fallback_seed),
                                    ..Default::default()
                                }),
                                first_player_side: side,
                                decision_tape: Vec::new(),
                                random_fallback_tape: Vec::new(),
                                expected: yixian_engine::FixtureExpected {
                                    winner_side: side,
                                    actor_turn_count: 0,
                                    hp_delta_p1_minus_p2: 0,
                                    final_hp: None,
                                    final_life: None,
                                    life_damage: None,
                                },
                                max_actor_turns: None,
                                historical_card_overrides: Vec::new(),
                                catalog_cards: Vec::new(),
                                players: yixian_engine::fixture::FixturePlayers {
                                    p1: p1_base,
                                    p2: p2_full,
                                },
                            })
                        })();
                        templates.insert((o, side_key, deck_len), built);
                    }
                }
                let battle_one =
                    |&(index, o, side): &(usize, usize, yixian_engine::PlayerSide)| -> GlobalResult<f64> {
                        let cand = uniq_misses[index];
                        let physical_width = physical_len(cand);
                        let mut cards = Vec::with_capacity(physical_width.max(1));
                        if physical_width == 0 {
                            if let Some(def) = card_cache.get(&0) {
                                cards.push(def.clone());
                            }
                        }
                        for slot in 0..physical_width {
                            let cid = cand.get(slot).copied().unwrap_or(0);
                            let def = card_cache.get(&cid).ok_or_else(|| {
                                GlobalError::Unmodeled(format!(
                                    "no battle definition for card {cid}"
                                ))
                            })?;
                            cards.push(def.clone());
                        }
                        let active_slots = cards.len().max(1);
                        let side_key = if side == yixian_engine::PlayerSide::P1 {
                            0u8
                        } else {
                            1u8
                        };
                        let base_fixture = match templates
                            .get(&(o, side_key, active_slots))
                            .expect("duel template prebuilt for every queued triple")
                        {
                            Ok(fixture) => fixture,
                            Err(error) => return Err(error.clone()),
                        };
                        let summary = yixian_engine::replay::run_replay_fixture_with_p1_deck_and_hand(
                            base_fixture,
                            &cards,
                            active_slots,
                            benches.as_ref().map(|b| b[index].as_slice()),
                            side,
                            None,
                        )
                        .map_err(|e| GlobalError::Battle(e.to_string()))?;
                        Ok(beam_score(
                            &self.seats[seat], weight,
                            summary.winner_side == yixian_engine::PlayerSide::P1,
                            summary.hp_delta_p1_minus_p2,
                            summary.life_damage,
                            summary.battle_end_intents.p1.end_physique,
                        ))
                    };
                let use_parallel =
                    flat.len() > 16 && (rayon::current_thread_index().is_none() || flat.len() > 8);
                let results: Vec<GlobalResult<f64>> = if use_parallel {
                    use rayon::prelude::*;
                    flat.par_iter().map(battle_one).collect()
                } else {
                    flat.iter().map(battle_one).collect()
                };
                let mut cursor = 0usize;
                for (mi, opp_cnts) in counts.iter().enumerate() {
                    let mut sc = 0.0;
                    for &cnt in opp_cnts {
                        let mut sub = 0.0;
                        for _ in 0..cnt {
                            sub += results[cursor].clone()?;
                            cursor += 1;
                        }
                        sc += sub / cnt as f64;
                    }
                    score_cache.insert(uniq_misses[mi].to_vec(), sc / opp_cnts.len() as f64);
                }
            }
            Ok(cands
                .iter()
                .map(|c| {
                    score_cache
                        .get(c)
                        .copied()
                        .expect("score cached for every requested candidate")
                })
                .collect())
        };
        let within_cap = |cand: &[i64]| -> bool {
            self.cards
                .as_ref()
                .map(|ct| {
                    cand.iter().filter(|&&c| c != 0 && ct.is_limited(c)).count()
                        <= self.limited_deck_cap(seat)
                })
                .unwrap_or(true)
        };
        let mut current: Vec<i64> = Vec::new();
        let mut current_score: Option<f64> = None;
        let mut remaining: Vec<i64> = pool.to_vec();
        while !remaining.is_empty() && current.len() < cap {
            let mut seen = std::collections::HashSet::new();
            let mut uniq_indices: Vec<usize> = Vec::new();
            for (idx, &c) in remaining.iter().enumerate() {
                if seen.insert(c) {
                    uniq_indices.push(idx);
                }
            }
            let mut trials: Vec<Vec<i64>> = Vec::new();
            let mut trial_remove: Vec<usize> = Vec::new();
            let mut seen_trials = std::collections::HashSet::new();
            for &idx in uniq_indices.iter() {
                let c = remaining[idx];
                for pos in std::iter::once(current.len()).chain(0..current.len()) {
                    let mut t = Vec::with_capacity(current.len() + 1);
                    t.extend_from_slice(&current[..pos]);
                    t.push(c);
                    t.extend_from_slice(&current[pos..]);
                    if within_cap(&t) && seen_trials.insert(t.clone()) {
                        trials.push(t);
                        trial_remove.push(idx);
                    }
                }
            }
            if trials.is_empty() {
                break;
            }
            let scores = evaluate(&trials)?;
            let (best_i, _) = scores
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap();
            current = trials.swap_remove(best_i);
            current_score = Some(scores[best_i]);
            remaining.remove(trial_remove[best_i]);
        }
        let take = cap.min(pool.len());
        if take > 0 {
            let mut seed_cands: Vec<Vec<i64>> = Vec::new();
            let push_seed = |cand: Vec<i64>, list: &mut Vec<Vec<i64>>, cur: &[i64]| {
                if !cand.is_empty()
                    && cand.len() <= cap
                    && within_cap(&cand)
                    && cand != cur
                    && !list.contains(&cand)
                {
                    list.push(cand);
                }
            };
            let cap_fill = |src: &[i64]| -> Vec<i64> {
                let mut out = Vec::with_capacity(take);
                for &c in src {
                    if out.len() >= take {
                        break;
                    }
                    let mut nxt = out.clone();
                    nxt.push(c);
                    if within_cap(&nxt) {
                        out = nxt;
                    }
                }
                out
            };
            let mut polish_seed = |base: &[i64]| -> GlobalResult<Vec<i64>> {
                if base.len() < 3 {
                    return Ok(base.to_vec());
                }
                let mut trials: Vec<Vec<i64>> = vec![base.to_vec()];
                let mut seen: std::collections::HashSet<Vec<i64>> =
                    std::collections::HashSet::new();
                seen.insert(base.to_vec());
                for i in 0..base.len() {
                    for j in (i + 1)..base.len() {
                        if base[i] == base[j] {
                            continue;
                        }
                        let mut cand = base.to_vec();
                        cand.swap(i, j);
                        seen.insert(cand.clone());
                        trials.push(cand);
                    }
                }
                for rot in 1..base.len() {
                    let cand: Vec<i64> = base[rot..].iter().chain(&base[..rot]).copied().collect();
                    if seen.insert(cand.clone()) {
                        trials.push(cand);
                    }
                }
                let scores = evaluate(&trials)?;
                let best_i = scores
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                Ok(trials.swap_remove(best_i))
            };
            let pool_seed = cap_fill(pool);
            push_seed(pool_seed.clone(), &mut seed_cands, &current);
            if take >= 2 && pool.len() > take {
                let mut alt = pool.to_vec();
                alt.swap(take - 1, take);
                push_seed(cap_fill(&alt), &mut seed_cands, &current);
            }
            if let Some(ref ct) = self.cards {
                let mut tier_pool = pool.to_vec();
                tier_pool.sort_by(|a, b| {
                    (crate::cards::card_star(*b), ct.realm(*b))
                        .cmp(&(crate::cards::card_star(*a), ct.realm(*a)))
                });
                let top_tier = cap_fill(&tier_pool);
                let rev_tier: Vec<i64> = top_tier.iter().copied().rev().collect();
                if top_tier.len() >= 3 && !fast {
                    push_seed(polish_seed(&top_tier)?, &mut seed_cands, &current);
                }
                push_seed(top_tier, &mut seed_cands, &current);
                push_seed(rev_tier, &mut seed_cands, &current);
            }
            if !current.is_empty() {
                let rev_cur: Vec<i64> = current.iter().copied().rev().collect();
                push_seed(rev_cur, &mut seed_cands, &current);
            }
            if let Some(seed) = extra_seed {
                push_seed(seed.to_vec(), &mut seed_cands, &current);
            }
            if !seed_cands.is_empty() {
                let seed_scores = evaluate(&seed_cands)?;
                let (best_i, _) = seed_scores
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                    .unwrap();
                if seed_scores[best_i] > current_score.unwrap_or(f64::MIN) + 1e-9 {
                    let chosen = seed_cands.swap_remove(best_i);
                    current_score = Some(seed_scores[best_i]);
                    let mut new_remaining = pool.to_vec();
                    for &c in chosen.iter() {
                        if let Some(pos) = new_remaining.iter().position(|&x| x == c) {
                            new_remaining.remove(pos);
                        }
                    }
                    current = chosen;
                    remaining = new_remaining;
                }
            }
        }
        let outer_passes = if fast { 1 } else { 3 };
        for _outer in 0..outer_passes {
            let mut improved_in_outer = false;
            if !remaining.is_empty() && !current.is_empty() {
                let mut seen = std::collections::HashSet::new();
                let mut uniq_bench: Vec<i64> = Vec::new();
                for &c in remaining.iter() {
                    if seen.insert(c) {
                        uniq_bench.push(c);
                    }
                }
                let mut trials: Vec<Vec<i64>> = Vec::new();
                let mut meta: Vec<(usize, i64)> = Vec::new();
                for i in 0..current.len() {
                    for &r_card in uniq_bench.iter() {
                        if current[i] == r_card {
                            continue;
                        }
                        let mut t = current.clone();
                        t[i] = r_card;
                        if within_cap(&t) {
                            trials.push(t);
                            meta.push((i, r_card));
                        }
                    }
                }
                if current.len() < take {
                    for &r_card in uniq_bench.iter() {
                        let mut t = current.clone();
                        t.push(r_card);
                        if within_cap(&t) {
                            trials.push(t);
                            meta.push((current.len(), r_card));
                        }
                    }
                }
                if !trials.is_empty() {
                    let scores = evaluate(&trials)?;
                    let (best_i, _) = scores
                        .iter()
                        .enumerate()
                        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                        .unwrap();
                    if scores[best_i] > current_score.unwrap_or(f64::MIN) + 1e-9 {
                        let (slot, r_card) = meta[best_i];
                        if slot < current.len() {
                            let old_card = current[slot];
                            current = trials.swap_remove(best_i);
                            current_score = Some(scores[best_i]);
                            if let Some(pos) = remaining.iter().position(|&c| c == r_card) {
                                remaining[pos] = old_card;
                            }
                        } else {
                            current = trials.swap_remove(best_i);
                            current_score = Some(scores[best_i]);
                            if let Some(pos) = remaining.iter().position(|&c| c == r_card) {
                                remaining.remove(pos);
                            }
                        }
                        improved_in_outer = true;
                    }
                }
            }
            if current.len() > 1 {
                let inner_passes = if fast { 1 } else { 3 };
                for _ in 0..inner_passes {
                    let mut trials: Vec<Vec<i64>> = Vec::new();
                    let mut seen: std::collections::HashSet<Vec<i64>> =
                        std::collections::HashSet::new();
                    seen.insert(current.clone());
                    for i in 0..current.len() {
                        for j in (i + 1)..current.len() {
                            if current[i] == current[j] {
                                continue;
                            }
                            let mut cand = current.clone();
                            cand.swap(i, j);
                            seen.insert(cand.clone());
                            trials.push(cand);
                        }
                    }
                    if current.len() >= 3 && !fast {
                        for i in 0..current.len() {
                            for j in 0..current.len() {
                                if i.abs_diff(j) <= 1 {
                                    continue;
                                }
                                let mut cand = current.clone();
                                let card = cand.remove(i);
                                cand.insert(j, card);
                                if !seen.insert(cand.clone()) {
                                    continue;
                                }
                                trials.push(cand);
                            }
                        }
                        for rot in 1..current.len() {
                            let cand: Vec<i64> = current[rot..]
                                .iter()
                                .chain(&current[..rot])
                                .copied()
                                .collect();
                            if !seen.insert(cand.clone()) {
                                continue;
                            }
                            trials.push(cand);
                        }
                    }
                    if trials.is_empty() {
                        break;
                    }
                    let scores = evaluate(&trials)?;
                    let (best_i, _) = scores
                        .iter()
                        .enumerate()
                        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                        .unwrap();
                    if scores[best_i] > current_score.unwrap_or(f64::MIN) + 1e-9 {
                        current_score = Some(scores[best_i]);
                        current = trials.swap_remove(best_i);
                        improved_in_outer = true;
                    } else {
                        break;
                    }
                }
            }
            if !improved_in_outer || remaining.is_empty() {
                break;
            }
        }
        if !fast {
            let min_len = take.saturating_sub(2).max(2);
            let mut dropped_any = false;
            for _drop_pass in 0..2 {
                if current.len() <= min_len {
                    break;
                }
                let mut drop_trials: Vec<Vec<i64>> = Vec::with_capacity(current.len());
                for skip in 0..current.len() {
                    let mut cand = Vec::with_capacity(current.len() - 1);
                    cand.extend_from_slice(&current[..skip]);
                    cand.extend_from_slice(&current[skip + 1..]);
                    drop_trials.push(cand);
                }
                let scores = evaluate(&drop_trials)?;
                let (best_i, _) = scores
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                    .unwrap();
                if scores[best_i] > current_score.unwrap_or(f64::MIN) + 1e-9 {
                    current_score = Some(scores[best_i]);
                    current = drop_trials.swap_remove(best_i);
                    dropped_any = true;
                } else {
                    break;
                }
            }
            if dropped_any && current.len() >= 3 {
                let n = current.len();
                let mut polish: Vec<Vec<i64>> = Vec::new();
                let mut seen: std::collections::HashSet<Vec<i64>> =
                    std::collections::HashSet::new();
                seen.insert(current.clone());
                for rot in 1..n {
                    let mut cand = Vec::with_capacity(n);
                    cand.extend_from_slice(&current[rot..]);
                    cand.extend_from_slice(&current[..rot]);
                    if cand != current {
                        polish.push(cand.clone());
                    }
                    seen.insert(cand);
                }
                for i in 0..n {
                    for j in (i + 1)..n {
                        if current[i] != current[j] {
                            let mut cand = current.clone();
                            cand.swap(i, j);
                            polish.push(cand.clone());
                            seen.insert(cand);
                        }
                    }
                }
                for i in 0..n {
                    for j in 0..n {
                        if i.abs_diff(j) <= 1 {
                            continue;
                        }
                        let mut cand = current.clone();
                        let card = cand.remove(i);
                        cand.insert(j, card);
                        if seen.insert(cand.clone()) {
                            polish.push(cand);
                        }
                    }
                }
                if !polish.is_empty() {
                    let scores = evaluate(&polish)?;
                    let (best_i, _) = scores
                        .iter()
                        .enumerate()
                        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                        .unwrap();
                    if scores[best_i] > current_score.unwrap_or(f64::MIN) + 1e-9 {
                        current = polish.swap_remove(best_i);
                    }
                }
            }
        }
        Ok(current)
    }

    /// Lite Step 8 search (budget `"lite"`): the same scoring harness
    /// and full-search comparison as [`Self::beam_deploy`] but with no
    /// greedy construction and only one 2-opt swap/rotation pass plus
    /// one bench-swap pass. For RL rollouts where the policy network
    /// picks the seed formation, this is roughly an order of magnitude
    /// cheaper than the full search. The harness below intentionally
    /// mirrors [`Self::beam_deploy_inner`] exactly so the full path
    /// stays 100% bit-identical; only the search differs.
    pub(super) fn beam_deploy_lite_inner(
        &self,
        seat: usize,
        pool: &[i64],
        cap: usize,
        opponents: &[usize],
        opp_seats: Option<&[SeatState]>,
        extra_seed: Option<&[i64]>,
        stock_at_deploy: Option<&[i64]>,
        weight: f64,
    ) -> GlobalResult<Vec<i64>> {
        let rivals = opp_seats.map_or_else(
            || std::borrow::Cow::Owned(self.planning_rivals()), std::borrow::Cow::Borrowed,
        );
        let opponents: Vec<usize> = opponents
            .iter()
            .copied()
            .filter(|&o| o != seat && o < SEAT_COUNT && rivals.get(o).is_some_and(|s| !s.eliminated))
            .collect();
        if opponents.is_empty() || pool.is_empty() || cap == 0 {
            return Ok(Vec::new());
        }
        let real_init = real_initiative_enabled();
        let public_initiative: Vec<_> = if real_init {
            opponents.iter().map(|&o| {
                self.public_rival_initiative_bounds(&rivals[o])
            }).collect()
        } else {
            Vec::new()
        };
        let mut card_cache: std::collections::HashMap<i64, yixian_engine::CardDefinition> =
            std::collections::HashMap::new();
        for &cid in pool.iter() {
            if cid == 0 || card_cache.contains_key(&cid) {
                continue;
            }
            if let Some(def) = yixian_engine::original_card_definition_by_id(cid) {
                card_cache.insert(cid, def);
            }
        }
        if let Some(def) = yixian_engine::original_card_definition_by_id(0) {
            card_cache.insert(0, def);
        }
        // 2. Lazily built (opponent, first_side, p1 deck length) duel
        // templates: a complete shared `BattleFixture` per triple with p1's
        // cards cleared (assembled per candidate from `card_cache` below),
        // the complete p2 player, and the deterministic fallback seed in
        // `source.synthetic_decision_fallback_seed`. Keyed by side so the
        // `armed_3013` first-dependent fork stays bit-identical, and by deck
        // length so the template's `p1.active_slot_count` always equals the
        // overlaid count: the talent-gated deck-start helpers take
        // `&FixturePlayer` (deref coercion) and read the base count, so a
        // single count per (opponent, side) would diverge from the owned
        // fixture for seats holding talents 52/125/198 or xian-mo 7061.
        // Stored as `GlobalResult` so a template build failure surfaces only
        // when a battle with that key actually runs, matching the lazy
        // per-battle errors of `build_battle_fixture_with_seat_override`.
        // Entries are built on demand for triples actually queued in `flat`
        // (before the `par_iter`, so `battle_one` only borrows `&BattleFixture`
        // immutably: zero `p1`/`p2` clones and zero fixture allocation per
        // battle), so single-side initiative batches skip half the
        // `build_fixture_player_for_seat` calls.
        let mut templates: std::collections::HashMap<(usize, u8, usize), GlobalResult<BattleFixture>> =
            std::collections::HashMap::new();
        let mut score_cache: std::collections::HashMap<Vec<i64>, f64> =
            std::collections::HashMap::new();
        let round = self.round;
        let parent_physical_width = self
            .seats
            .get(seat)
            .map(|s| s.grid.len().min(8))
            .unwrap_or(0);
        let physical_len = |cand: &[i64]| -> usize {
            cand.len().max(parent_physical_width).min(8)
        };
        let mut evaluate = |cands: &[Vec<i64>]| -> GlobalResult<Vec<f64>> {
            let mut uniq_misses: Vec<&Vec<i64>> = Vec::new();
            let mut miss_pos: std::collections::HashMap<&Vec<i64>, usize> =
                std::collections::HashMap::new();
            for c in cands.iter() {
                if !score_cache.contains_key(c) && !miss_pos.contains_key(c) {
                    miss_pos.insert(c, uniq_misses.len());
                    uniq_misses.push(c);
                }
            }
            if !uniq_misses.is_empty() {
                let benches = stock_at_deploy.map(|stock| {
                    uniq_misses.iter().map(|c| bench_after_deploy(stock, c))
                        .collect::<GlobalResult<Vec<_>>>()
                }).transpose()?;
                let mut flat: Vec<(usize, usize, yixian_engine::PlayerSide)> =
                    Vec::with_capacity(uniq_misses.len() * opponents.len() * 2);
                let mut counts: Vec<Vec<usize>> = Vec::with_capacity(uniq_misses.len());
                for (candidate_idx, c) in uniq_misses.iter().enumerate() {
                    let mut opp_cnts = Vec::with_capacity(opponents.len());
                    let own_initiative = if real_init {
                        let own = &self.seats[seat];
                        let hand_size = benches.as_ref().map_or(own.hand.len(), |b| b[candidate_idx].len());
                        own.exp + self.seat_speed_with_hand_size(own, c, round, hand_size as i64)
                    } else {
                        0
                    };
                    for (index, &o) in opponents.iter().enumerate() {
                        if !real_init {
                            flat.push((candidate_idx, o, yixian_engine::PlayerSide::P1));
                            flat.push((candidate_idx, o, yixian_engine::PlayerSide::P2));
                            opp_cnts.push(2);
                        } else {
                            let (low, high) = public_initiative[index];
                            if own_initiative > high {
                                flat.push((candidate_idx, o, yixian_engine::PlayerSide::P1));
                                opp_cnts.push(1);
                            } else if own_initiative < low {
                                flat.push((candidate_idx, o, yixian_engine::PlayerSide::P2));
                                opp_cnts.push(1);
                            } else {
                                flat.push((candidate_idx, o, yixian_engine::PlayerSide::P1));
                                flat.push((candidate_idx, o, yixian_engine::PlayerSide::P2));
                                opp_cnts.push(2);
                            }
                        }
                    }
                    counts.push(opp_cnts);
                }
                {
                    let mut needed: Vec<(usize, u8, usize)> = Vec::new();
                    for &(index, o, side) in flat.iter() {
                        let cand = uniq_misses[index];
                        let side_key = if side == yixian_engine::PlayerSide::P1 {
                            0u8
                        } else {
                            1u8
                        };
                        let deck_len = physical_len(cand).max(1);
                        if !templates.contains_key(&(o, side_key, deck_len))
                            && !needed.contains(&(o, side_key, deck_len))
                        {
                            needed.push((o, side_key, deck_len));
                        }
                    }
                    for (o, side_key, deck_len) in needed {
                        let side = if side_key == 0 {
                            yixian_engine::PlayerSide::P1
                        } else {
                            yixian_engine::PlayerSide::P2
                        };
                        let p2_ov = Some(&rivals[o]);
                        let fallback_seed = self.planning_battle_seed(seat, o);
                        let built = (|| -> GlobalResult<BattleFixture> {
                            let mut p1_base = self.build_fixture_player_for_seat(
                                seat,
                                None,
                                seat,
                                o,
                                p2_ov,
                                Some(&[]),
                                side,
                                None,
                            )?;
                            p1_base.cards.clear();
                            p1_base.active_slot_count = deck_len;
                            let p2_full = self.build_fixture_player_for_seat(
                                o, p2_ov, seat, o, p2_ov, None, side, Some(&[]),
                            )?;
                            Ok(BattleFixture {
                                schema_version: 1,
                                source: Some(yixian_engine::fixture::FixtureSource {
                                    round: Some(round as i64),
                                    game_mode: Some(2),
                                    robust_decisions: super::robust_beam_enabled(),
                                    synthetic_decision_fallback_seed: Some(fallback_seed),
                                    ..Default::default()
                                }),
                                first_player_side: side,
                                decision_tape: Vec::new(),
                                random_fallback_tape: Vec::new(),
                                expected: yixian_engine::FixtureExpected {
                                    winner_side: side,
                                    actor_turn_count: 0,
                                    hp_delta_p1_minus_p2: 0,
                                    final_hp: None,
                                    final_life: None,
                                    life_damage: None,
                                },
                                max_actor_turns: None,
                                historical_card_overrides: Vec::new(),
                                catalog_cards: Vec::new(),
                                players: yixian_engine::fixture::FixturePlayers {
                                    p1: p1_base,
                                    p2: p2_full,
                                },
                            })
                        })();
                        templates.insert((o, side_key, deck_len), built);
                    }
                }
                let battle_one =
                    |&(index, o, side): &(usize, usize, yixian_engine::PlayerSide)| -> GlobalResult<f64> {
                        let cand = uniq_misses[index];
                        let physical_width = physical_len(cand);
                        let mut cards = Vec::with_capacity(physical_width.max(1));
                        if physical_width == 0 {
                            if let Some(def) = card_cache.get(&0) {
                                cards.push(def.clone());
                            }
                        }
                        for slot in 0..physical_width {
                            let cid = cand.get(slot).copied().unwrap_or(0);
                            let def = card_cache.get(&cid).ok_or_else(|| {
                                GlobalError::Unmodeled(format!(
                                    "no battle definition for card {cid}"
                                ))
                            })?;
                            cards.push(def.clone());
                        }
                        let active_slots = cards.len().max(1);
                        let side_key = if side == yixian_engine::PlayerSide::P1 {
                            0u8
                        } else {
                            1u8
                        };
                        let base_fixture = match templates
                            .get(&(o, side_key, active_slots))
                            .expect("duel template prebuilt for every queued triple")
                        {
                            Ok(fixture) => fixture,
                            Err(error) => return Err(error.clone()),
                        };
                        let summary = yixian_engine::replay::run_replay_fixture_with_p1_deck_and_hand(
                            base_fixture,
                            &cards,
                            active_slots,
                            benches.as_ref().map(|b| b[index].as_slice()),
                            side,
                            None,
                        )
                        .map_err(|e| GlobalError::Battle(e.to_string()))?;
                        Ok(beam_score(
                            &self.seats[seat], weight,
                            summary.winner_side == yixian_engine::PlayerSide::P1,
                            summary.hp_delta_p1_minus_p2,
                            summary.life_damage,
                            summary.battle_end_intents.p1.end_physique,
                        ))
                    };
                let use_parallel =
                    flat.len() > 16 && (rayon::current_thread_index().is_none() || flat.len() > 8);
                let results: Vec<GlobalResult<f64>> = if use_parallel {
                    use rayon::prelude::*;
                    flat.par_iter().map(battle_one).collect()
                } else {
                    flat.iter().map(battle_one).collect()
                };
                let mut cursor = 0usize;
                for (mi, opp_cnts) in counts.iter().enumerate() {
                    let mut sc = 0.0;
                    for &cnt in opp_cnts {
                        let mut sub = 0.0;
                        for _ in 0..cnt {
                            sub += results[cursor].clone()?;
                            cursor += 1;
                        }
                        sc += sub / cnt as f64;
                    }
                    score_cache.insert(uniq_misses[mi].to_vec(), sc / opp_cnts.len() as f64);
                }
            }
            Ok(cands
                .iter()
                .map(|c| {
                    score_cache
                        .get(c)
                        .copied()
                        .expect("score cached for every requested candidate")
                })
                .collect())
        };
        let within_cap = |cand: &[i64]| -> bool {
            self.cards
                .as_ref()
                .map(|ct| {
                    cand.iter().filter(|&&c| c != 0 && ct.is_limited(c)).count()
                        <= self.limited_deck_cap(seat)
                })
                .unwrap_or(true)
        };
        let take = cap.min(pool.len());
        let cap_fill = |src: &[i64]| -> Vec<i64> {
            let mut out = Vec::with_capacity(take);
            for &c in src {
                if out.len() >= take {
                    break;
                }
                let mut nxt = out.clone();
                nxt.push(c);
                if within_cap(&nxt) {
                    out = nxt;
                }
            }
            out
        };
        let mut seed_cands: Vec<Vec<i64>> = Vec::new();
        let push_seed = |cand: Vec<i64>, list: &mut Vec<Vec<i64>>| {
            if cand.is_empty()
                || cand.len() > cap
                || !within_cap(&cand)
                || list.contains(&cand)
            {
                return;
            }
            let mut left = pool.to_vec();
            for &c in &cand {
                match left.iter().position(|&x| x == c) {
                    Some(pos) => {
                        left.remove(pos);
                    }
                    None => return,
                }
            }
            list.push(cand);
        };
        if let Some(seed) = extra_seed {
            push_seed(seed.to_vec(), &mut seed_cands);
        }
        push_seed(cap_fill(pool), &mut seed_cands);
        if let Some(ct) = self.cards.as_ref() {
            let mut tier_pool = pool.to_vec();
            tier_pool.sort_by(|a, b| {
                (crate::cards::card_star(*b), ct.realm(*b))
                    .cmp(&(crate::cards::card_star(*a), ct.realm(*a)))
            });
            push_seed(cap_fill(&tier_pool), &mut seed_cands);
        }
        if seed_cands.is_empty() {
            return Ok(Vec::new());
        }
        let seed_scores = evaluate(&seed_cands)?;
        let (best_i, _) = seed_scores
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap();
        let mut current: Vec<i64> = seed_cands.swap_remove(best_i);
        let mut current_score: f64 = seed_scores[best_i];
        let mut remaining: Vec<i64> = pool.to_vec();
        for &c in current.iter() {
            if let Some(pos) = remaining.iter().position(|&x| x == c) {
                remaining.remove(pos);
            }
        }
        if current.len() > 1 {
            let mut trials: Vec<Vec<i64>> = Vec::new();
            let mut seen: std::collections::HashSet<Vec<i64>> =
                std::collections::HashSet::new();
            seen.insert(current.clone());
            for i in 0..current.len() {
                for j in (i + 1)..current.len() {
                    if current[i] == current[j] {
                        continue;
                    }
                    let mut cand = current.clone();
                    cand.swap(i, j);
                    if seen.insert(cand.clone()) {
                        trials.push(cand);
                    }
                }
            }
            for rot in 1..current.len() {
                let cand: Vec<i64> = current[rot..]
                    .iter()
                    .chain(&current[..rot])
                    .copied()
                    .collect();
                if seen.insert(cand.clone()) {
                    trials.push(cand);
                }
            }
            if !trials.is_empty() {
                let scores = evaluate(&trials)?;
                let (best_i, _) = scores
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                    .unwrap();
                if scores[best_i] > current_score + 1e-9 {
                    current_score = scores[best_i];
                    current = trials.swap_remove(best_i);
                }
            }
        }
        if !remaining.is_empty() && !current.is_empty() {
            let mut seen = std::collections::HashSet::new();
            let mut uniq_bench: Vec<i64> = Vec::new();
            for &c in remaining.iter() {
                if seen.insert(c) {
                    uniq_bench.push(c);
                }
            }
            let mut trials: Vec<Vec<i64>> = Vec::new();
            for i in 0..current.len() {
                for &r_card in uniq_bench.iter() {
                    if current[i] == r_card {
                        continue;
                    }
                    let mut t = current.clone();
                    t[i] = r_card;
                    if within_cap(&t) {
                        trials.push(t);
                    }
                }
            }
            if !trials.is_empty() {
                let scores = evaluate(&trials)?;
                let (best_i, _) = scores
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                    .unwrap();
                if scores[best_i] > current_score + 1e-9 {
                    current = trials.swap_remove(best_i);
                }
            }
        }
        Ok(current)
    }
}

#[cfg(test)]
mod fast_beam_tests {
    use super::*;

    fn attached(seed: u64) -> MatchState {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
        let cfg = MatchConfig {
            seed,
            season_mechanism: 0,
            roster: (0..SEAT_COUNT)
                .map(|i| ProfileId::new(2_000_004, 2 + (i % 4) as i64).unwrap())
                .collect(),
            max_rounds: 2,
        };
        let mut m = MatchState::new(cfg).unwrap();
        m.attach(&mut tables).unwrap();
        m
    }

    fn pool_for(m: &MatchState, seat: usize) -> Vec<i64> {
        m.seats[seat]
            .hand
            .iter()
            .chain(m.seats[seat].grid.iter())
            .copied()
            .filter(|&c| c != 0 && yixian_engine::original_card_definition_by_id(c).is_some())
            .collect()
    }

    fn assert_valid_subset(m: &MatchState, seat: usize, pool: &[i64], cap: usize, deploy: &[i64]) {
        assert!(deploy.len() <= cap, "deploy {deploy:?} exceeds cap {cap}");
        let mut leftover = pool.to_vec();
        for &c in deploy {
            let pos = leftover
                .iter()
                .position(|&x| x == c)
                .expect("deploy must be a multiset subset of pool");
            leftover.remove(pos);
        }
        let limited = deploy
            .iter()
            .filter(|&&c| c != 0 && m.cards.as_ref().map(|ct| ct.is_limited(c)).unwrap_or(false))
            .count();
        assert!(
            limited <= m.limited_deck_cap(seat),
            "deploy {deploy:?} exceeds limited-deck cap"
        );
    }

    #[test]
    fn growth_breaks_close_scores_only_when_bankable_and_safe() {
        let mut m = attached(61);
        let own = &mut m.seats[0];
        own.level = 4;
        own.life = 10;
        own.perms.insert("10023".into(), 20);
        own.perms.insert("10024".into(), 20);
        own.xian_mo.physique_cap_bonus = 2;
        for won in [true, false] {
            let old = (if won { 1.0_f64 } else { 0.0 }) - 0.003;
            assert_eq!(beam_score(own, 0.0, won, -3, Some(-9), 25).to_bits(), old.to_bits());
            let growth = beam_score(own, 0.04, won, -3, Some(-9), 25);
            assert_eq!(growth, old + 0.08);
            assert!(growth > beam_score(own, 0.04, won, 0, Some(-9), 20));
        }
        assert_eq!(beam_score(own, 0.04, false, -3, Some(-10), 25), -0.003);
        own.level = 5;
        assert_eq!(beam_score(own, 0.04, true, 0, Some(10), 25), 1.0);
    }

    #[test]
    fn full_and_lite_shields_price_real_physique_cards() {
        let mut m = attached(61);
        let pool = [10_000_001, 10_000_004];
        m.seats[0].hand = pool.to_vec();
        m.seats[0].perms.insert("10024".into(), 6);
        for lite in [false, true] {
            let search = |weight| {
                m.beam_deploy_weighted(0, &pool, 1, &[1], lite, true, true, weight).unwrap()
            };
            assert_eq!(search(0.0), m.beam_deploy_payment_hint(0, &pool, 1, &[1], lite).unwrap());
            assert_eq!(search(0.0), [10_000_001]);
            assert_eq!(search(0.10), [10_000_004]);
        }
    }

    #[test]
    fn fast_beam_deploy_respects_cap_and_pool() {
        let m = attached(61);
        let pool = pool_for(&m, 0);
        assert!(!pool.is_empty());
        let cap = 3.min(pool.len());
        let deploy = m.beam_deploy_fast(0, &pool, cap, &[1, 2, 3]).unwrap();
        assert!(!deploy.is_empty());
        assert_valid_subset(&m, 0, &pool, cap, &deploy);
    }

    #[test]
    fn full_beam_deploy_wrappers_agree_and_are_deterministic() {
        let m = attached(61);
        let pool = pool_for(&m, 0);
        assert!(!pool.is_empty());
        let cap = 3.min(pool.len());
        let a = m.beam_deploy(0, &pool, cap, &[1, 2, 3]).unwrap();
        let b = m
            .beam_deploy_with_opponents(0, &pool, cap, &[1, 2, 3], None, None)
            .unwrap();
        let c = m.beam_deploy(0, &pool, cap, &[1, 2, 3]).unwrap();
        assert_eq!(
            a, b,
            "beam_deploy and beam_deploy_with_opponents must agree"
        );
        assert_eq!(a, c, "full beam search must be deterministic");
        assert_valid_subset(&m, 0, &pool, cap, &a);
    }
    #[test]
    fn lite_beam_deploy_respects_cap_pool_and_determinism() {
        let m = attached(61);
        let pool = pool_for(&m, 0);
        assert!(!pool.is_empty());
        let cap = 3.min(pool.len());
        let a = m.beam_deploy_lite(0, &pool, cap, &[1, 2, 3]).unwrap();
        let b = m.beam_deploy_lite(0, &pool, cap, &[1, 2, 3]).unwrap();
        assert_eq!(a, b, "lite beam search must be deterministic");
        assert_valid_subset(&m, 0, &pool, cap, &a);
    }

    fn seat0_plans(
        deploy: &[i64],
        beam_budget: Option<String>,
    ) -> Vec<SeatPlan> {
        (0..SEAT_COUNT)
            .map(|s| {
                if s == 0 {
                    SeatPlan {
                        fast_beam: true,
                        beam_opponents: vec![1, 2, 3],
                        beam_budget: beam_budget.clone(),
                        deploy: deploy.to_vec(),
                        ..Default::default()
                    }
                } else {
                    SeatPlan::default()
                }
            })
            .collect()
    }

    #[test]
    fn seat_plan_beam_budget_modes_work_and_keep_legacy_identical() {
        let deploy = pool_for(&attached(61), 0);
        assert!(!deploy.is_empty());

        let mut m_none = attached(61);
        let rep_none = m_none
            .play_round(&seat0_plans(&deploy, None))
            .unwrap();
        let mut m_full = attached(61);
        let rep_full = m_full
            .play_round(&seat0_plans(&deploy, Some("full".to_string())))
            .unwrap();
        assert_eq!(
            format!("{rep_none:?}"),
            format!("{rep_full:?}"),
            "legacy None budget and Some(full) must be bit-identical"
        );
        for s in 0..SEAT_COUNT {
            assert_eq!(
                m_none.seats[s].grid, m_full.seats[s].grid,
                "seat {s} grid must be identical for None and Some(full)"
            );
        }

        let mut m_lite = attached(61);
        let rep_lite = m_lite
            .play_round(&seat0_plans(&deploy, Some("lite".to_string())))
            .unwrap();
        assert!(!rep_lite.battles.is_empty());
        assert!(
            rep_lite.battles.iter().all(|b| !b.failed),
            "lite budget run must have zero failed battles"
        );

        let mut m_skip = attached(61);
        let rep_skip = m_skip
            .play_round(&seat0_plans(&deploy, Some("none".to_string())))
            .unwrap();
        assert!(!rep_skip.battles.is_empty());
        assert!(
            rep_skip.battles.iter().all(|b| !b.failed),
            "none budget run must have zero failed battles"
        );
        let width = attached(61).seats[0].grid.len();
        let grid = &m_skip.seats[0].grid;
        assert!(
            grid[..width]
                .iter()
                .zip(deploy.iter())
                .all(|(g, d)| g == d),
            "none budget must deploy the policy formation as-is: grid {grid:?} vs plan {deploy:?}"
        );

        // Unknown budgets fail closed: exactly one extra invalid action
        // (from seat 0) and no search.
        let mut m_bad = attached(61);
        let rep_bad = m_bad
            .play_round(&seat0_plans(&deploy, Some("bogus".to_string())))
            .unwrap();
        assert_eq!(
            rep_bad.invalid_actions,
            rep_full.invalid_actions + 1,
            "unknown beam_budget must add exactly one invalid action"
        );
    }
}
