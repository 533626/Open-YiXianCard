use super::*;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Default)]
struct FxHasher(u64);

impl Hasher for FxHasher {
    #[inline]
    fn finish(&self) -> u64 { self.0 }
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut h = self.0;
        let mut chunks = bytes.chunks_exact(8);
        for chunk in chunks.by_ref() {
            let v = u64::from_ne_bytes(chunk.try_into().unwrap());
            h = (h.rotate_left(5) ^ v).wrapping_mul(0x517cc1b727220a95);
        }
        for &b in chunks.remainder() {
            h = (h.rotate_left(5) ^ u64::from(b)).wrapping_mul(0x517cc1b727220a95);
        }
        self.0 = h;
    }
    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.0 = (self.0.rotate_left(5) ^ i).wrapping_mul(0x517cc1b727220a95);
    }
    #[inline]
    fn write_i64(&mut self, i: i64) { self.write_u64(i as u64); }
    #[inline]
    fn write_usize(&mut self, i: usize) { self.write_u64(i as u64); }
}

type FxMap<K, V> = HashMap<K, V, BuildHasherDefault<FxHasher>>;
type FxSet<K> = HashSet<K, BuildHasherDefault<FxHasher>>;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
struct DeckKey {
    len: u8,
    cards: [i64; 8],
}

impl DeckKey {
    #[inline]
    fn from_slice(src: &[i64]) -> Self {
        let len = src.len().min(8);
        let mut cards = [0i64; 8];
        cards[..len].copy_from_slice(&src[..len]);
        Self { len: len as u8, cards }
    }
    #[inline]
    fn as_slice(&self) -> &[i64] { &self.cards[..self.len as usize] }
    #[inline]
    fn len(&self) -> usize { self.len as usize }
    #[inline]
    fn is_empty(&self) -> bool { self.len == 0 }
    #[inline]
    fn push(&mut self, card: i64) {
        let i = self.len as usize;
        self.cards[i] = card;
        self.len += 1;
    }
    #[inline]
    fn swap(&mut self, i: usize, j: usize) { self.cards.swap(i, j); }
    #[inline]
    fn insert_at(&self, pos: usize, card: i64) -> Self {
        let n = self.len as usize;
        let mut cards = [0i64; 8];
        cards[..pos].copy_from_slice(&self.cards[..pos]);
        cards[pos] = card;
        cards[pos + 1..=n].copy_from_slice(&self.cards[pos..n]);
        Self { len: (n + 1) as u8, cards }
    }
    #[inline]
    fn remove_at(&self, pos: usize) -> Self {
        let n = self.len as usize;
        let mut cards = [0i64; 8];
        cards[..pos].copy_from_slice(&self.cards[..pos]);
        cards[pos..n - 1].copy_from_slice(&self.cards[pos + 1..n]);
        Self { len: (n - 1) as u8, cards }
    }
    #[inline]
    fn move_to(&self, from: usize, to: usize) -> Self {
        let n = self.len as usize;
        let card = self.cards[from];
        let mut tmp = self.remove_at(from);
        let mut cards = [0i64; 8];
        cards[..to].copy_from_slice(&tmp.cards[..to]);
        cards[to] = card;
        cards[to + 1..n].copy_from_slice(&tmp.cards[to..n - 1]);
        tmp.len = n as u8;
        tmp.cards = cards;
        tmp
    }
    #[inline]
    fn rotated(&self, rot: usize) -> Self {
        let n = self.len as usize;
        let mut cards = [0i64; 8];
        let tail = n - rot;
        cards[..tail].copy_from_slice(&self.cards[rot..n]);
        cards[tail..n].copy_from_slice(&self.cards[..rot]);
        Self { len: self.len, cards }
    }
    #[inline]
    fn reversed(&self) -> Self {
        let n = self.len as usize;
        let mut cards = [0i64; 8];
        for i in 0..n { cards[i] = self.cards[n - 1 - i]; }
        Self { len: self.len, cards }
    }
    #[inline]
    fn to_vec(self) -> Vec<i64> { self.as_slice().to_vec() }
}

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
    if weight <= 0.0 || own.level >= crate::levels::LEVEL_HUA_SHEN || (!won && damage.is_none_or(|d| d.abs() >= own.life)) {
        return base;
    }
    let gain = (own.carried_physique(end) - own.effective_physique()).max(0);
    base + weight * gain as f64
}

struct BeamEvaluator<'a> {
    state: &'a MatchState,
    seat: usize,
    round: u32,
    parent_physical_width: usize,
    limited_cap: usize,
    real_init: bool,
    opponents: Vec<usize>,
    rival_seats: [Option<SeatState>; SEAT_COUNT],
    opp_seats: Option<&'a [SeatState]>,
    public_initiative: Vec<(i64, i64)>,
    pool_card_ids: Vec<i64>,
    p1_card_table: Option<yixian_engine::replay::PreparedP1CardTable>,
    templates: FxMap<(usize, u8), GlobalResult<yixian_engine::replay::PreparedP1DeckTemplate>>,
    score_cache: FxMap<DeckKey, f64>,
    stock_at_deploy: Option<&'a [i64]>,
    weight: f64,
}

impl<'a> BeamEvaluator<'a> {
    fn new(
        state: &'a MatchState,
        seat: usize,
        pool: &[i64],
        opponents_in: &[usize],
        opp_seats: Option<&'a [SeatState]>,
        stock_at_deploy: Option<&'a [i64]>,
        weight: f64,
    ) -> Option<Self> {
        let mut rival_seats: [Option<SeatState>; SEAT_COUNT] = std::array::from_fn(|_| None);
        let mut opponents = Vec::with_capacity(opponents_in.len());
        for &o in opponents_in {
            if o == seat || o >= SEAT_COUNT { continue; }
            let eliminated = match opp_seats {
                Some(ov) => ov.get(o).is_none_or(|s| s.eliminated),
                None => state.seats.get(o).is_none_or(|s| s.eliminated),
            };
            if eliminated { continue; }
            if opp_seats.is_none() && rival_seats[o].is_none() {
                rival_seats[o] = Some(state.planning_rival(o));
            }
            opponents.push(o);
        }
        if opponents.is_empty() { return None; }
        let real_init = real_initiative_enabled();
        let public_initiative = if real_init {
            opponents.iter().map(|&o| {
                let r = match opp_seats { Some(ov) => &ov[o], None => rival_seats[o].as_ref().unwrap() };
                state.public_rival_initiative_bounds(r)
            }).collect()
        } else { Vec::new() };
        let mut pool_card_ids: Vec<i64> = Vec::with_capacity(pool.len() + 1);
        pool_card_ids.push(0);
        pool_card_ids.extend_from_slice(pool);
        pool_card_ids.sort_unstable();
        pool_card_ids.dedup();
        let parent_physical_width = state.seats.get(seat).map(|s| s.grid.len().min(8)).unwrap_or(0);
        let limited_cap = state.limited_deck_cap(seat);
        Some(Self {
            state, seat, round: state.round, parent_physical_width, limited_cap, real_init,
            opponents, rival_seats, opp_seats, public_initiative, pool_card_ids,
            p1_card_table: None,
            templates: FxMap::default(), score_cache: FxMap::default(), stock_at_deploy, weight,
        })
    }

    #[inline]
    fn rival(&self, o: usize) -> &SeatState {
        match self.opp_seats { Some(ov) => &ov[o], None => self.rival_seats[o].as_ref().unwrap() }
    }


    #[inline]
    fn within_cap(&self, cand: &[i64]) -> bool {
        self.state.cards.as_ref()
            .map(|ct| cand.iter().filter(|&&c| c != 0 && ct.is_limited(c)).count() <= self.limited_cap)
            .unwrap_or(true)
    }

    fn cap_fill(&self, src: &[i64], take: usize) -> DeckKey {
        let mut out = DeckKey::default();
        let mut limited = 0usize;
        let ct = self.state.cards.as_ref();
        for &c in src {
            if out.len() >= take { break; }
            let is_lim = c != 0 && ct.is_some_and(|t| t.is_limited(c));
            if !is_lim || limited < self.limited_cap {
                out.push(c);
                if is_lim { limited += 1; }
            }
        }
        out
    }

    fn evaluate(&mut self, cands: &[DeckKey]) -> GlobalResult<Vec<f64>> {
        let mut uniq_misses: Vec<DeckKey> = Vec::new();
        let mut miss_pos: FxSet<DeckKey> = FxSet::with_capacity_and_hasher(cands.len(), Default::default());
        for &c in cands {
            if !self.score_cache.contains_key(&c) && miss_pos.insert(c) {
                uniq_misses.push(c);
            }
        }
        if !uniq_misses.is_empty() {
            let benches = self.stock_at_deploy.map(|stock| {
                uniq_misses.iter().map(|c| bench_after_deploy(stock, c.as_slice()))
                    .collect::<GlobalResult<Vec<_>>>()
            }).transpose()?;
            let opp_len = self.opponents.len();
            let mut flat: Vec<(usize, usize, yixian_engine::PlayerSide)> =
                Vec::with_capacity(uniq_misses.len() * opp_len * 2);
            let mut counts: Vec<u8> = Vec::with_capacity(uniq_misses.len() * opp_len);
            for (candidate_idx, &c) in uniq_misses.iter().enumerate() {
                let own_initiative = if self.real_init {
                    let own = &self.state.seats[self.seat];
                    let hand_size = benches.as_ref().map_or(own.hand.len(), |b| b[candidate_idx].len());
                    own.exp + self.state.seat_speed_with_hand_size(own, c.as_slice(), self.round, hand_size as i64)
                } else { 0 };
                for (index, &o) in self.opponents.iter().enumerate() {
                    if !self.real_init {
                        flat.push((candidate_idx, o, yixian_engine::PlayerSide::P1));
                        flat.push((candidate_idx, o, yixian_engine::PlayerSide::P2));
                        counts.push(2);
                    } else {
                        let (low, high) = self.public_initiative[index];
                        if own_initiative > high {
                            flat.push((candidate_idx, o, yixian_engine::PlayerSide::P1));
                            counts.push(1);
                        } else if own_initiative < low {
                            flat.push((candidate_idx, o, yixian_engine::PlayerSide::P2));
                            counts.push(1);
                        } else {
                            flat.push((candidate_idx, o, yixian_engine::PlayerSide::P1));
                            flat.push((candidate_idx, o, yixian_engine::PlayerSide::P2));
                            counts.push(2);
                        }
                    }
                }
            }
            {
                let mut needed: Vec<(usize, u8)> = Vec::new();
                for &(_, o, side) in flat.iter() {
                    let side_key = u8::from(side != yixian_engine::PlayerSide::P1);
                    let key = (o, side_key);
                    if !self.templates.contains_key(&key) && !needed.contains(&key) {
                        needed.push(key);
                    }
                }
                for (o, side_key) in needed {
                    let side = if side_key == 0 { yixian_engine::PlayerSide::P1 } else { yixian_engine::PlayerSide::P2 };
                    let p2_ov = Some(self.rival(o));
                    let fallback_seed = self.state.planning_battle_seed(self.seat, o);
                    let mut new_table: Option<yixian_engine::replay::PreparedP1CardTable> = None;
                    let need_table = self.p1_card_table.is_none();
                    let built = (|| -> GlobalResult<yixian_engine::replay::PreparedP1DeckTemplate> {
                        let mut p1_base = self.state.build_fixture_player_for_seat(
                            self.seat, None, self.seat, o, p2_ov, Some(&[]), side, None,
                        )?;
                        p1_base.cards.clear();
                        if need_table {
                            new_table = Some(
                                yixian_engine::replay::PreparedP1CardTable::new(
                                    &p1_base,
                                    &self.pool_card_ids,
                                ),
                            );
                        }
                        let p2_full = self.state.build_fixture_player_for_seat(
                            o, p2_ov, self.seat, o, p2_ov, None, side, Some(&[]),
                        )?;
                        let fixture = BattleFixture {
                            schema_version: 1,
                            source: Some(yixian_engine::fixture::FixtureSource {
                                round: Some(self.round as i64),
                                game_mode: Some(2),
                                robust_decisions: super::robust_beam_enabled(),
                                synthetic_decision_fallback_seed: Some(fallback_seed),
                                ..Default::default()
                            }),
                            first_player_side: side,
                            decision_tape: Vec::new(),
                            random_fallback_tape: Vec::new(),
                            expected: yixian_engine::FixtureExpected {
                                winner_side: side, actor_turn_count: 0, hp_delta_p1_minus_p2: 0,
                                final_hp: None, final_life: None, life_damage: None,
                            },
                            max_actor_turns: None,
                            historical_card_overrides: Vec::new(),
                            catalog_cards: Vec::new(),
                            players: yixian_engine::fixture::FixturePlayers { p1: p1_base, p2: p2_full },
                        };
                        yixian_engine::replay::PreparedP1DeckTemplate::new(fixture)
                            .map_err(|e| GlobalError::Battle(e.to_string()))
                    })();
                    if let Some(table) = new_table {
                        self.p1_card_table = Some(table);
                    }
                    self.templates.insert((o, side_key), built);
                }
            }
            let own_seat = &self.state.seats[self.seat];
            let weight = self.weight;
            let parent_width = self.parent_physical_width;
            let templates = &self.templates;
            let card_table = self.p1_card_table.as_ref();
            let battle_one =
                |&(index, o, side): &(usize, usize, yixian_engine::PlayerSide)| -> GlobalResult<f64> {
                    let cand = uniq_misses[index];
                    let physical_width = cand.len().max(parent_width).min(8);
                    let mut ids = [0i64; 8];
                    let active_slots = if physical_width == 0 {
                        1
                    } else {
                        for slot in 0..physical_width {
                            ids[slot] = if slot < cand.len() { cand.cards[slot] } else { 0 };
                        }
                        physical_width
                    };
                    let side_key = u8::from(side != yixian_engine::PlayerSide::P1);
                    let template = match templates
                        .get(&(o, side_key))
                        .expect("duel template prebuilt for every queued pair")
                    {
                        Ok(template) => template,
                        Err(error) => return Err(error.clone()),
                    };
                    let summary = template
                        .run_p1_deck_ids(
                            &ids[..active_slots],
                            benches.as_ref().map(|b| b[index].as_slice()),
                            card_table,
                        )
                        .map_err(|e| GlobalError::Battle(e.to_string()))?;
                    Ok(beam_score(
                        own_seat, weight,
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
            for (mi, &cand) in uniq_misses.iter().enumerate() {
                let mut sc = 0.0;
                let base = mi * opp_len;
                for &cnt in &counts[base..base + opp_len] {
                    let mut sub = 0.0;
                    for _ in 0..cnt {
                        sub += results[cursor].clone()?;
                        cursor += 1;
                    }
                    sc += sub / cnt as f64;
                }
                self.score_cache.insert(cand, sc / opp_len as f64);
            }
        }
        Ok(cands.iter().map(|c| {
            self.score_cache.get(c).copied().expect("score cached for every requested candidate")
        }).collect())
    }
}

impl MatchState {
    pub fn beam_deploy(&self, seat: usize, pool: &[i64], cap: usize, opponents: &[usize]) -> GlobalResult<Vec<i64>> {
        self.beam_deploy_inner(seat, pool, cap, opponents, None, None, false, None, 0.0)
    }
    pub fn beam_deploy_payment_hint(&self, seat: usize, pool: &[i64], cap: usize, opponents: &[usize], lite: bool) -> GlobalResult<Vec<i64>> {
        self.beam_deploy_weighted(seat, pool, cap, opponents, lite, true, true, 0.0)
    }
    pub fn beam_deploy_weighted(
        &self, seat: usize, pool: &[i64], cap: usize, opponents: &[usize],
        lite: bool, fast: bool, payment_hint: bool, weight: f64,
    ) -> GlobalResult<Vec<i64>> {
        let stock;
        let held = if payment_hint {
            let own = self.seats.get(seat).ok_or_else(|| {
                GlobalError::IllegalAction(format!("payment hint seat {seat} out of range"))
            })?;
            if own.grid.iter().any(|&card| card != 0) {
                stock = own.hand.iter().chain(&own.grid).copied().filter(|&card| card != 0).collect::<Vec<_>>();
                Some(stock.as_slice())
            } else {
                Some(own.hand.as_slice())
            }
        } else { None };
        if lite {
            self.beam_deploy_lite_inner(seat, pool, cap, opponents, None, None, held, weight)
        } else {
            self.beam_deploy_inner(seat, pool, cap, opponents, None, None, fast || payment_hint, held, weight)
        }
    }
    pub fn beam_deploy_fast(&self, seat: usize, pool: &[i64], cap: usize, opponents: &[usize]) -> GlobalResult<Vec<i64>> {
        self.beam_deploy_inner(seat, pool, cap, opponents, None, None, true, None, 0.0)
    }
    pub fn beam_deploy_lite(&self, seat: usize, pool: &[i64], cap: usize, opponents: &[usize]) -> GlobalResult<Vec<i64>> {
        self.beam_deploy_lite_inner(seat, pool, cap, opponents, None, None, None, 0.0)
    }
    pub fn limited_deck_cap(&self, seat: usize) -> usize {
        let bonus = if self.seats[seat].xian_mo.held().contains(&2015) {
            self.xianmo.as_ref().and_then(|t| t.strategy(2015))
                .and_then(|r| r.other_params.get(1).copied()).unwrap_or(1)
        } else { 0 };
        (2 + bonus.max(0)) as usize
    }
    pub fn beam_deploy_with_opponents(
        &self, seat: usize, pool: &[i64], cap: usize, opponents: &[usize],
        opp_seats: Option<&[SeatState]>, extra_seed: Option<&[i64]>,
    ) -> GlobalResult<Vec<i64>> {
        self.beam_deploy_inner(seat, pool, cap, opponents, opp_seats, extra_seed, false, None, 0.0)
    }

    pub(super) fn beam_deploy_inner(
        &self, seat: usize, pool: &[i64], cap: usize, opponents: &[usize],
        opp_seats: Option<&[SeatState]>, extra_seed: Option<&[i64]>,
        fast: bool, stock_at_deploy: Option<&[i64]>, weight: f64,
    ) -> GlobalResult<Vec<i64>> {
        let cap = cap.min(8);
        if pool.is_empty() || cap == 0 { return Ok(Vec::new()); }
        let Some(mut eval) =
            BeamEvaluator::new(self, seat, pool, opponents, opp_seats, stock_at_deploy, weight)
        else { return Ok(Vec::new()); };
        let mut current = DeckKey::default();
        let mut current_score: Option<f64> = None;
        let mut remaining: Vec<i64> = pool.to_vec();
        let mut seen_cards: FxSet<i64> = FxSet::default();
        let mut seen_trials: FxSet<DeckKey> = FxSet::default();
        let mut trials: Vec<DeckKey> = Vec::new();
        let mut trial_remove: Vec<usize> = Vec::new();
        while !remaining.is_empty() && current.len() < cap {
            seen_cards.clear();
            trials.clear();
            trial_remove.clear();
            seen_trials.clear();
            for (idx, &c) in remaining.iter().enumerate() {
                if !seen_cards.insert(c) { continue; }
                for pos in std::iter::once(current.len()).chain(0..current.len()) {
                    let t = current.insert_at(pos, c);
                    if eval.within_cap(t.as_slice()) && seen_trials.insert(t) {
                        trials.push(t);
                        trial_remove.push(idx);
                    }
                }
            }
            if trials.is_empty() { break; }
            let scores = eval.evaluate(&trials)?;
            let (best_i, _) = scores.iter().enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)).unwrap();
            current = trials[best_i];
            current_score = Some(scores[best_i]);
            remaining.remove(trial_remove[best_i]);
        }
        let take = cap.min(pool.len());
        if take > 0 {
            let mut seed_cands: Vec<DeckKey> = Vec::new();
            let push_seed = |cand: DeckKey, list: &mut Vec<DeckKey>, cur: DeckKey, ev: &BeamEvaluator<'_>| {
                if !cand.is_empty() && cand.len() <= cap && ev.within_cap(cand.as_slice())
                    && cand != cur && !list.contains(&cand)
                { list.push(cand); }
            };
            push_seed(eval.cap_fill(pool, take), &mut seed_cands, current, &eval);
            if take >= 2 && pool.len() > take {
                let mut alt = pool.to_vec();
                alt.swap(take - 1, take);
                push_seed(eval.cap_fill(&alt, take), &mut seed_cands, current, &eval);
            }
            if let Some(ref ct) = self.cards {
                let mut tier_pool = pool.to_vec();
                tier_pool.sort_by(|a, b| {
                    (crate::cards::card_star(*b), ct.realm(*b))
                        .cmp(&(crate::cards::card_star(*a), ct.realm(*a)))
                });
                let top_tier = eval.cap_fill(&tier_pool, take);
                let rev_tier = top_tier.reversed();
                if top_tier.len() >= 3 && !fast {
                    trials.clear();
                    seen_trials.clear();
                    trials.push(top_tier);
                    seen_trials.insert(top_tier);
                    for i in 0..top_tier.len() {
                        for j in (i + 1)..top_tier.len() {
                            if top_tier.cards[i] == top_tier.cards[j] { continue; }
                            let mut cand = top_tier;
                            cand.swap(i, j);
                            seen_trials.insert(cand);
                            trials.push(cand);
                        }
                    }
                    for rot in 1..top_tier.len() {
                        let cand = top_tier.rotated(rot);
                        if seen_trials.insert(cand) { trials.push(cand); }
                    }
                    let scores = eval.evaluate(&trials)?;
                    let best_i = scores.iter().enumerate()
                        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                        .map(|(i, _)| i).unwrap_or(0);
                    push_seed(trials[best_i], &mut seed_cands, current, &eval);
                }
                push_seed(top_tier, &mut seed_cands, current, &eval);
                push_seed(rev_tier, &mut seed_cands, current, &eval);
            }
            if !current.is_empty() {
                push_seed(current.reversed(), &mut seed_cands, current, &eval);
            }
            if let Some(seed) = extra_seed {
                if seed.len() <= cap {
                    push_seed(DeckKey::from_slice(seed), &mut seed_cands, current, &eval);
                }
            }
            if !seed_cands.is_empty() {
                let seed_scores = eval.evaluate(&seed_cands)?;
                let (best_i, _) = seed_scores.iter().enumerate()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)).unwrap();
                if seed_scores[best_i] > current_score.unwrap_or(f64::MIN) + 1e-9 {
                    let chosen = seed_cands[best_i];
                    current_score = Some(seed_scores[best_i]);
                    remaining.clear();
                    remaining.extend_from_slice(pool);
                    for &c in chosen.as_slice() {
                        if let Some(pos) = remaining.iter().position(|&x| x == c) { remaining.remove(pos); }
                    }
                    current = chosen;
                }
            }
        }
        let outer_passes = if fast { 1 } else { 3 };
        let mut meta: Vec<(usize, i64)> = Vec::new();
        let mut uniq_bench: Vec<i64> = Vec::new();
        for _outer in 0..outer_passes {
            let mut improved_in_outer = false;
            if !remaining.is_empty() && !current.is_empty() {
                seen_cards.clear();
                uniq_bench.clear();
                for &c in remaining.iter() { if seen_cards.insert(c) { uniq_bench.push(c); } }
                trials.clear();
                meta.clear();
                for i in 0..current.len() {
                    for &r_card in uniq_bench.iter() {
                        if current.cards[i] == r_card { continue; }
                        let mut t = current;
                        t.cards[i] = r_card;
                        if eval.within_cap(t.as_slice()) { trials.push(t); meta.push((i, r_card)); }
                    }
                }
                if current.len() < take {
                    for &r_card in uniq_bench.iter() {
                        let mut t = current;
                        t.push(r_card);
                        if eval.within_cap(t.as_slice()) { trials.push(t); meta.push((current.len(), r_card)); }
                    }
                }
                if !trials.is_empty() {
                    let scores = eval.evaluate(&trials)?;
                    let (best_i, _) = scores.iter().enumerate()
                        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)).unwrap();
                    if scores[best_i] > current_score.unwrap_or(f64::MIN) + 1e-9 {
                        let (slot, r_card) = meta[best_i];
                        if slot < current.len() {
                            let old_card = current.cards[slot];
                            current = trials[best_i];
                            current_score = Some(scores[best_i]);
                            if let Some(pos) = remaining.iter().position(|&c| c == r_card) { remaining[pos] = old_card; }
                        } else {
                            current = trials[best_i];
                            current_score = Some(scores[best_i]);
                            if let Some(pos) = remaining.iter().position(|&c| c == r_card) { remaining.remove(pos); }
                        }
                        improved_in_outer = true;
                    }
                }
            }
            if current.len() > 1 {
                let inner_passes = if fast { 1 } else { 3 };
                for _ in 0..inner_passes {
                    trials.clear();
                    seen_trials.clear();
                    seen_trials.insert(current);
                    for i in 0..current.len() {
                        for j in (i + 1)..current.len() {
                            if current.cards[i] == current.cards[j] { continue; }
                            let mut cand = current;
                            cand.swap(i, j);
                            seen_trials.insert(cand);
                            trials.push(cand);
                        }
                    }
                    if current.len() >= 3 && !fast {
                        for i in 0..current.len() {
                            for j in 0..current.len() {
                                if i.abs_diff(j) <= 1 { continue; }
                                let cand = current.move_to(i, j);
                                if seen_trials.insert(cand) { trials.push(cand); }
                            }
                        }
                        for rot in 1..current.len() {
                            let cand = current.rotated(rot);
                            if seen_trials.insert(cand) { trials.push(cand); }
                        }
                    }
                    if trials.is_empty() { break; }
                    let scores = eval.evaluate(&trials)?;
                    let (best_i, _) = scores.iter().enumerate()
                        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)).unwrap();
                    if scores[best_i] > current_score.unwrap_or(f64::MIN) + 1e-9 {
                        current_score = Some(scores[best_i]);
                        current = trials[best_i];
                        improved_in_outer = true;
                    } else { break; }
                }
            }
            if !improved_in_outer || remaining.is_empty() { break; }
        }
        if !fast {
            let min_len = take.saturating_sub(2).max(2);
            let mut dropped_any = false;
            for _drop_pass in 0..2 {
                if current.len() <= min_len { break; }
                trials.clear();
                for skip in 0..current.len() { trials.push(current.remove_at(skip)); }
                let scores = eval.evaluate(&trials)?;
                let (best_i, _) = scores.iter().enumerate()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)).unwrap();
                if scores[best_i] > current_score.unwrap_or(f64::MIN) + 1e-9 {
                    current_score = Some(scores[best_i]);
                    current = trials[best_i];
                    dropped_any = true;
                } else { break; }
            }
            if dropped_any && current.len() >= 3 {
                let n = current.len();
                trials.clear();
                seen_trials.clear();
                seen_trials.insert(current);
                for rot in 1..n {
                    let cand = current.rotated(rot);
                    if cand != current { trials.push(cand); }
                    seen_trials.insert(cand);
                }
                for i in 0..n {
                    for j in (i + 1)..n {
                        if current.cards[i] != current.cards[j] {
                            let mut cand = current;
                            cand.swap(i, j);
                            trials.push(cand);
                            seen_trials.insert(cand);
                        }
                    }
                }
                for i in 0..n {
                    for j in 0..n {
                        if i.abs_diff(j) <= 1 { continue; }
                        let cand = current.move_to(i, j);
                        if seen_trials.insert(cand) { trials.push(cand); }
                    }
                }
                if !trials.is_empty() {
                    let scores = eval.evaluate(&trials)?;
                    let (best_i, _) = scores.iter().enumerate()
                        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)).unwrap();
                    if scores[best_i] > current_score.unwrap_or(f64::MIN) + 1e-9 {
                        current = trials[best_i];
                    }
                }
            }
        }
        Ok(current.to_vec())
    }

    pub fn beam_deploy_lite_inner(
        &self, seat: usize, pool: &[i64], cap: usize, opponents: &[usize],
        opp_seats: Option<&[SeatState]>, extra_seed: Option<&[i64]>,
        stock_at_deploy: Option<&[i64]>, weight: f64,
    ) -> GlobalResult<Vec<i64>> {
        let cap = cap.min(8);
        if pool.is_empty() || cap == 0 { return Ok(Vec::new()); }
        let Some(mut eval) =
            BeamEvaluator::new(self, seat, pool, opponents, opp_seats, stock_at_deploy, weight)
        else { return Ok(Vec::new()); };
        let take = cap.min(pool.len());
        let mut seed_cands: Vec<DeckKey> = Vec::new();
        let push_seed = |cand: DeckKey, list: &mut Vec<DeckKey>, ev: &BeamEvaluator<'_>| {
            if cand.is_empty() || cand.len() > cap || !ev.within_cap(cand.as_slice()) || list.contains(&cand) {
                return;
            }
            let mut left = pool.to_vec();
            for &c in cand.as_slice() {
                match left.iter().position(|&x| x == c) {
                    Some(pos) => { left.remove(pos); }
                    None => return,
                }
            }
            list.push(cand);
        };
        if let Some(seed) = extra_seed {
            if seed.len() <= cap { push_seed(DeckKey::from_slice(seed), &mut seed_cands, &eval); }
        }
        push_seed(eval.cap_fill(pool, take), &mut seed_cands, &eval);
        if let Some(ct) = self.cards.as_ref() {
            let mut tier_pool = pool.to_vec();
            tier_pool.sort_by(|a, b| {
                (crate::cards::card_star(*b), ct.realm(*b))
                    .cmp(&(crate::cards::card_star(*a), ct.realm(*a)))
            });
            push_seed(eval.cap_fill(&tier_pool, take), &mut seed_cands, &eval);
        }
        if seed_cands.is_empty() { return Ok(Vec::new()); }
        let seed_scores = eval.evaluate(&seed_cands)?;
        let (best_i, _) = seed_scores.iter().enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)).unwrap();
        let mut current = seed_cands[best_i];
        let mut current_score: f64 = seed_scores[best_i];
        let mut remaining: Vec<i64> = pool.to_vec();
        for &c in current.as_slice() {
            if let Some(pos) = remaining.iter().position(|&x| x == c) { remaining.remove(pos); }
        }
        let mut trials: Vec<DeckKey> = Vec::new();
        if current.len() > 1 {
            let mut seen: FxSet<DeckKey> = FxSet::default();
            seen.insert(current);
            for i in 0..current.len() {
                for j in (i + 1)..current.len() {
                    if current.cards[i] == current.cards[j] { continue; }
                    let mut cand = current;
                    cand.swap(i, j);
                    if seen.insert(cand) { trials.push(cand); }
                }
            }
            for rot in 1..current.len() {
                let cand = current.rotated(rot);
                if seen.insert(cand) { trials.push(cand); }
            }
            if !trials.is_empty() {
                let scores = eval.evaluate(&trials)?;
                let (best_i, _) = scores.iter().enumerate()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)).unwrap();
                if scores[best_i] > current_score + 1e-9 {
                    current_score = scores[best_i];
                    current = trials[best_i];
                }
            }
        }
        if !remaining.is_empty() && !current.is_empty() {
            let mut seen: FxSet<i64> = FxSet::default();
            let mut uniq_bench: Vec<i64> = Vec::new();
            for &c in remaining.iter() { if seen.insert(c) { uniq_bench.push(c); } }
            trials.clear();
            for i in 0..current.len() {
                for &r_card in uniq_bench.iter() {
                    if current.cards[i] == r_card { continue; }
                    let mut t = current;
                    t.cards[i] = r_card;
                    if eval.within_cap(t.as_slice()) { trials.push(t); }
                }
            }
            if !trials.is_empty() {
                let scores = eval.evaluate(&trials)?;
                let (best_i, _) = scores.iter().enumerate()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)).unwrap();
                if scores[best_i] > current_score + 1e-9 { current = trials[best_i]; }
            }
        }
        Ok(current.to_vec())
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
