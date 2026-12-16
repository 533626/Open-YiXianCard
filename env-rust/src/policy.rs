//! Self-play seat plans inside the env.
//!
//! The linear policy in `analysis/rl_v2/selfplay/train.py` (`card_features`,
//! `Policy.act`) used to run once per seat in Python.
//! This module is that forward pass: 14-d card features, categorical and
//! Bernoulli score-function samples, and the optional beam deployment.
//! Advantage-weighted updates stay in Python; when gradients are requested
//! the returned `SeatGrad` is the same score-function term `Policy.act`
//! accumulated into `Grad`.

use std::collections::HashMap;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::cards::{
    card_star, CardTable, CARD_TYPE_CHANGE, CARD_TYPE_REFINE, HEART_BLOOD_SWORD_ID,
};
use crate::global_env::{
    splitmix64, BatchEnv, GamePhase, GlobalError, GlobalResult, SeatPlan, SeatState, SEAT_COUNT,
};

pub const F_DIM: usize = 14;

fn default_refine_theta() -> [f32; 3] {
    [-1.0, -1.0, 0.0]
}
fn default_replace_theta() -> [f32; 2] {
    [-2.0, -1.0]
}
fn default_product_theta() -> [f32; 2] {
    [1.0, 0.0]
}
fn default_feed_theta() -> f32 {
    1.0
}
fn default_upgrade_theta() -> f32 {
    1.0
}

/// Weights of one linear policy. Field names match the training JSON
/// (`state_dict` plus `greedy` / `random`). `random` is the frozen
/// uniform baseline and ignores the weights.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PolicyParams {
    #[serde(default)]
    pub w: [f32; F_DIM],
    #[serde(default)]
    pub career_bias: [f32; 7],
    #[serde(default)]
    pub talent_bias: HashMap<u32, f32>,
    #[serde(default)]
    pub v27: f32,
    #[serde(default = "default_refine_theta")]
    pub refine_theta: [f32; 3],
    #[serde(default = "default_replace_theta")]
    pub replace_theta: [f32; 2],
    #[serde(default = "default_product_theta")]
    pub product_theta: [f32; 2],
    #[serde(default = "default_feed_theta")]
    pub feed_theta: f32,
    #[serde(default = "default_upgrade_theta")]
    pub upgrade_theta: f32,
    #[serde(default)]
    pub greedy: bool,
    #[serde(default)]
    pub random: bool,
}

impl Default for PolicyParams {
    fn default() -> Self {
        Self {
            w: [0.0; F_DIM],
            career_bias: [0.0; 7],
            talent_bias: HashMap::new(),
            v27: 0.0,
            refine_theta: default_refine_theta(),
            replace_theta: default_replace_theta(),
            product_theta: default_product_theta(),
            feed_theta: default_feed_theta(),
            upgrade_theta: default_upgrade_theta(),
            greedy: false,
            random: false,
        }
    }
}

/// One seat's score-function gradient for a single round. Python sums
/// these across rounds, then applies the advantage-weighted update.
#[derive(Debug, Clone, Serialize, Default)]
pub struct SeatGrad {
    pub w: [f32; F_DIM],
    pub career: [f32; 7],
    pub talent: HashMap<u32, f32>,
    pub v27: f32,
    pub refine: [f32; 3],
    pub replace: [f32; 2],
    pub product: [f32; 2],
    pub feed: f32,
    pub upgrade: f32,
    #[serde(skip)]
    menu_w: [f32; F_DIM],
}

struct PlanRng {
    state: u64,
}

impl PlanRng {
    fn new(seed: u64) -> Self {
        let mut rng = Self { state: seed | 1 };
        let _ = rng.next_u64();
        rng
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn unit(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) * (1.0 / (1u64 << 53) as f64)
    }

    fn gen_index(&mut self, n: usize) -> usize {
        (self.next_u64() as usize) % n
    }

    fn gen_range_i64(&mut self, lo: i64, hi_exclusive: i64) -> i64 {
        let span = (hi_exclusive - lo) as u64;
        lo + (self.next_u64() % span) as i64
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        if items.len() < 2 {
            return;
        }
        for i in (1..items.len()).rev() {
            let j = self.gen_index(i + 1);
            items.swap(i, j);
        }
    }
}

fn plan_seed(salt: u64, match_index: usize, seat: usize, round: u32) -> u64 {
    let mut x = salt.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x ^= (match_index as u64 + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= (seat as u64 + 1).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= (round as u64 + 1).wrapping_mul(0xD1B5_4A32_D192_ED03);
    splitmix64(x)
}

/// 14-d card features. Cards with id ≤ 0 are absent from the Python table
/// and score as zeros even though the Rust card table stores them.
pub fn card_features(
    cards: &CardTable,
    cid: i64,
    level: i64,
    seat_career: Option<i64>,
    character_id: i64,
    dup: bool,
) -> [f32; F_DIM] {
    if cid <= 0 {
        return [0.0; F_DIM];
    }
    let Some(c) = cards.get(cid) else {
        return [0.0; F_DIM];
    };
    let star = card_star(cid) as f32;
    let realm = c.realm as f32;
    let level_f = level as f32;
    let sect_match = c.sect == Some(character_id / 1_000_000);
    let career_match = matches!((c.career, seat_career), (Some(a), Some(b)) if a == b);
    let mut f = [0.0f32; F_DIM];
    f[0] = 1.0;
    f[1] = realm / 5.0;
    f[2] = (star - 1.0) / 2.0;
    f[3] = if sect_match { 1.0 } else { 0.0 };
    f[4] = if career_match { 1.0 } else { 0.0 };
    f[5] = if c.realm == level { 1.0 } else { 0.0 };
    f[6] = if (c.realm as f32) < level_f { 1.0 } else { 0.0 };
    f[7] = if c.card_type == CARD_TYPE_REFINE {
        1.0
    } else {
        0.0
    };
    f[8] = (c.attack as f32).min(50.0) / 50.0;
    f[9] = if dup { 1.0 } else { 0.0 };
    f[10] = (c.defense as f32).min(30.0) / 30.0;
    f[11] = (c.anima as f32).clamp(-3.0, 10.0) / 10.0;
    f[12] = (c.attack_count as f32).min(4.0) / 4.0;
    f[13] = (c.physique as f32).min(20.0) / 20.0;
    f
}

fn in_cards(cards: &CardTable, id: i64) -> bool {
    id > 0 && cards.contains(id)
}

pub fn deployable(cards: &CardTable, cid: i64) -> bool {
    if !in_cards(cards, cid) || crate::cards::upgrade_material(cid) {
        return false;
    }
    let ty = cards.card_type(cid);
    ty != CARD_TYPE_REFINE && ty != CARD_TYPE_CHANGE
}

fn dot(w: &[f32; F_DIM], f: &[f32; F_DIM]) -> f32 {
    let mut s = 0.0f32;
    for i in 0..F_DIM {
        s += w[i] * f[i];
    }
    s
}

fn add_scaled(dst: &mut [f32; F_DIM], f: &[f32; F_DIM], scale: f32) {
    for i in 0..F_DIM {
        dst[i] += scale * f[i];
    }
}

fn softmax(scores: &[f32]) -> Vec<f32> {
    if scores.is_empty() {
        return Vec::new();
    }
    let mut max = f32::NEG_INFINITY;
    for &s in scores {
        if s > max {
            max = s;
        }
    }
    let mut out = Vec::with_capacity(scores.len());
    let mut sum = 0.0f32;
    for &s in scores {
        let e = (s - max).exp();
        out.push(e);
        sum += e;
    }
    if sum == 0.0 || !sum.is_finite() {
        let u = 1.0 / scores.len() as f32;
        return vec![u; scores.len()];
    }
    for e in &mut out {
        *e /= sum;
    }
    out
}

fn sigmoid(logit: f32) -> f32 {
    if logit >= 0.0 {
        let z = (-logit).exp();
        1.0 / (1.0 + z)
    } else {
        let z = logit.exp();
        z / (1.0 + z)
    }
}

/// Inverse-CDF sample. `side="right"` on the cumulative sum: `u == cum[i]`
/// falls through to the next bin, and a `u` at the top lands on the last.
fn pick(probs: &[f32], rng: &mut PlanRng, greedy: bool) -> usize {
    if probs.is_empty() {
        return 0;
    }
    if greedy {
        let mut best = 0usize;
        let mut best_p = f32::NEG_INFINITY;
        for (i, &p) in probs.iter().enumerate() {
            if p > best_p {
                best = i;
                best_p = p;
            }
        }
        return best;
    }
    let u = rng.unit();
    let mut acc = 0.0f64;
    for (i, &p) in probs.iter().enumerate() {
        acc += f64::from(p);
        if u < acc {
            return i;
        }
    }
    probs.len() - 1
}

fn bernoulli(t0: f32, t1: f32, s: f32, rng: &mut PlanRng, greedy: bool) -> (bool, f32) {
    bernoulli_logit(t0 + t1 * s, rng, greedy)
}

fn bernoulli_logit(logit: f32, rng: &mut PlanRng, greedy: bool) -> (bool, f32) {
    let p = sigmoid(logit);
    let y = if greedy {
        p > 0.5
    } else {
        rng.unit() < f64::from(p)
    };
    (y, p)
}

/// How close this seat is to the next realm, in `[0, 1]`. Peaks when 1 exp
/// remains and is 0 when the gap is 4 or more, or when no further realm
/// exists. Cumulative thresholds match `levels.rs` (筑基 9 / 金丹 21 /
/// 元婴 36 / 化神 55). The refine head learns the weight; 0 leaves the
/// old two-parameter decision unchanged.
pub fn breakthrough_urgency(level: i64, exp: i64) -> f32 {
    let need = match level {
        1 => 9,
        2 => 21,
        3 => 36,
        4 => 55,
        _ => return 0.0,
    };
    let gap = need - exp;
    if gap <= 0 || gap >= 4 {
        0.0
    } else {
        (4 - gap) as f32 / 4.0
    }
}

fn remove_one(hand: &mut Vec<i64>, card: i64) {
    if let Some(i) = hand.iter().position(|&c| c == card) {
        hand.remove(i);
    }
}

fn fuse_pairs(hand: &mut Vec<i64>, cards: &CardTable) {
    for _ in 0..64 {
        let mut uniq = hand.clone();
        uniq.sort_unstable();
        uniq.dedup();
        let mut fused = false;
        for c in uniq {
            if hand.iter().filter(|&&x| x == c).count() >= 2 && crate::cards::hand_fuse_valid(cards, c) {
                remove_one(hand, c);
                remove_one(hand, c);
                hand.push(c + 10_000);
                fused = true;
                break;
            }
        }
        if !fused {
            break;
        }
    }
}

fn cache_feat(
    cache: &mut HashMap<i64, [f32; F_DIM]>,
    cards: &CardTable,
    cid: i64,
    level: i64,
    seat_career: Option<i64>,
    character_id: i64,
    dup: bool,
) -> [f32; F_DIM] {
    if let Some(f) = cache.get(&cid) {
        return *f;
    }
    let f = card_features(cards, cid, level, seat_career, character_id, dup);
    cache.insert(cid, f);
    f
}

fn random_plan(cards: &CardTable, seat: &SeatState, round: u32, rng: &mut PlanRng) -> SeatPlan {
    let mut pool: Vec<i64> = seat
        .hand
        .iter()
        .copied()
        .filter(|&c| deployable(cards, c))
        .collect();
    pool.extend(seat.grid.iter().copied().filter(|&c| c != 0));
    rng.shuffle(&mut pool);
    let mut plan = SeatPlan {
        deploy: pool.into_iter().take(seat.grid.len()).collect(),
        feed: false,
        upgrade: false,
        ..SeatPlan::default()
    };
    if round == 2 && seat.career_id.is_none() {
        plan.career_id = Some(rng.gen_range_i64(1, 8));
    }
    if !seat.daoyun_candidates.is_empty() {
        plan.daoyun_choice = Some(0);
    }
    if !seat.talent_candidates.is_empty() {
        plan.talent_choice = Some(0);
    }
    plan
}

/// Linear policy forward pass. Feature cache is first-writer-wins per card
/// id: economy scores with `dup=false`, and a later deploy of a duplicate
/// reuses that vector. That is what `Policy._feat_cache` does.
fn plan_linear(
    cards: &CardTable,
    (seat, paid): (&SeatState, &SeatState),
    round: u32,
    policy: &PolicyParams,
    rng: &mut PlanRng,
    collect_grads: bool,
    deploy_grad: bool,
) -> (SeatPlan, SeatGrad) {
    let mut plan = SeatPlan::default();
    let mut grad = SeatGrad::default();
    let level = seat.level;
    let career = seat.career_id;
    let character_id = seat.profile.character_id;

    if round == 2 && career.is_none() {
        let probs = softmax(&policy.career_bias);
        let i = pick(&probs, rng, policy.greedy);
        if collect_grads {
            for k in 0..7 {
                let ind = if k == i { 1.0 } else { 0.0 };
                grad.career[k] += ind - probs[k];
            }
        }
        plan.career_id = Some(i as i64 + 1);
    }

    if !seat.daoyun_candidates.is_empty() {
        let cands = &seat.daoyun_candidates;
        let mut feats = Vec::with_capacity(cands.len());
        let mut scores = Vec::with_capacity(cands.len());
        for &c in cands {
            if c == 27 {
                feats.push([0.0; F_DIM]);
                scores.push(policy.v27);
            } else {
                let f = card_features(cards, c, level, career, character_id, false);
                scores.push(dot(&policy.w, &f));
                feats.push(f);
            }
        }
        let probs = softmax(&scores);
        let i = pick(&probs, rng, policy.greedy);
        if collect_grads {
            let chosen = cands[i];
            for (k, (&c, f)) in cands.iter().zip(feats.iter()).enumerate() {
                let ind = if c == chosen { 1.0 } else { 0.0 };
                add_scaled(&mut grad.w, f, ind - probs[k]);
            }
            if let Some(pos) = cands.iter().position(|&c| c == 27) {
                let ind = if chosen == 27 { 1.0 } else { 0.0 };
                grad.v27 += ind - probs[pos];
            }
        }
        plan.daoyun_choice = Some(i);
    }

    if !seat.talent_candidates.is_empty() {
        let cands = &seat.talent_candidates;
        let scores: Vec<f32> = cands
            .iter()
            .map(|&c| {
                u32::try_from(c)
                    .ok()
                    .and_then(|id| policy.talent_bias.get(&id).copied())
                    .unwrap_or(0.0)
            })
            .collect();
        let probs = softmax(&scores);
        let i = pick(&probs, rng, policy.greedy);
        if collect_grads {
            let chosen = cands[i];
            for (k, &c) in cands.iter().enumerate() {
                let ind = if c == chosen { 1.0 } else { 0.0 };
                if let Ok(id) = u32::try_from(c) {
                    *grad.talent.entry(id).or_insert(0.0) += ind - probs[k];
                }
            }
        }
        plan.talent_choice = Some(i);
    }
    if !policy.talent_bias.is_empty() {
        let mut items: Vec<(u32, f32)> = policy.talent_bias.iter().map(|(&k, &v)| (k, v)).collect();
        items.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        plan.talent_rank = items
            .into_iter()
            .take(64)
            .map(|(k, _)| i64::from(k))
            .collect();
    }

    // Menus belong to the opening view. Price economic actions on the
    // actual stock after transformation or breakthrough receipts.
    let seat = paid;
    let level = seat.level;
    let career = seat.career_id;
    let mut hand = seat.hand.clone();
    let mut cache: HashMap<i64, [f32; F_DIM]> = HashMap::new();
    let mut products = Vec::new();
    for &c in &seat.hand {
        if !in_cards(cards, c) || cards.card_type(c) != CARD_TYPE_REFINE {
            continue;
        }
        let f = cache_feat(&mut cache, cards, c, level, career, character_id, false);
        let s = dot(&policy.w, &f);
        let (y, p) = bernoulli(
            policy.product_theta[0],
            policy.product_theta[1],
            s,
            rng,
            policy.greedy,
        );
        if collect_grads {
            let scale = if y { 1.0 - p } else { -p };
            grad.product[0] += scale;
            grad.product[1] += scale * s;
        }
        if y {
            products.push(c);
        }
    }
    if !products.is_empty() {
        // Spend the selected original ids before a refinement can change them.
        products.sort_by_key(|&c| {
            crate::cards::growth_water(cards, c) != (0, 0)
                || crate::cards::random_upgrade_count(cards, c) > 0
        });
        plan.refine_products = products.clone();
        hand = seat.hand.clone();
        for c in products {
            remove_one(&mut hand, c);
        }
    }

    grad.menu_w = grad.w;
    plan_economy_tail(cards, seat, policy, rng, collect_grads, deploy_grad, hand, plan, grad, cache)
}

#[allow(clippy::too_many_arguments)]
fn plan_economy_tail(
    cards: &CardTable, seat: &SeatState, policy: &PolicyParams, rng: &mut PlanRng,
    collect_grads: bool, deploy_grad: bool, mut hand: Vec<i64>, mut plan: SeatPlan,
    mut grad: SeatGrad, mut cache: HashMap<i64, [f32; F_DIM]>,
) -> (SeatPlan, SeatGrad) {
    let (level, career, character_id) = (seat.level, seat.career_id, seat.profile.character_id);
    let mut grid: Vec<i64> = seat.grid.iter().copied().filter(|&c| c != 0).collect();
    let has_dup = {
        let mut seen: HashMap<i64, i32> = HashMap::new();
        hand.iter().any(|&c| {
            let n = seen.entry(c).or_insert(0);
            *n += 1;
            *n >= 2
        })
    };
    if has_dup {
        let p = sigmoid(policy.feed_theta);
        let y = if policy.greedy {
            p > 0.5
        } else {
            rng.unit() < f64::from(p)
        };
        if collect_grads {
            grad.feed += if y { 1.0 - p } else { -p };
        }
        plan.feed = y;
    }
    if plan.feed {
        fuse_pairs(&mut hand, cards);
    }

    let snapshot = hand.clone();
    let mut refine_cards = Vec::new();
    for c in snapshot {
        if !crate::cards::is_refinable_normal(cards, c) {
            continue;
        }
        let f = cache_feat(&mut cache, cards, c, level, career, character_id, false);
        let s = dot(&policy.w, &f);
        let urgency = breakthrough_urgency(level, seat.exp);
        let (y, p) = bernoulli_logit(
            policy.refine_theta[0] + policy.refine_theta[1] * s + policy.refine_theta[2] * urgency,
            rng,
            policy.greedy,
        );
        if collect_grads {
            let scale = if y { 1.0 - p } else { -p };
            grad.refine[0] += scale;
            grad.refine[1] += scale * s;
            grad.refine[2] += scale * urgency;
        }
        if y {
            refine_cards.push(c);
            remove_one(&mut hand, c);
        }
    }
    if !refine_cards.is_empty() {
        plan.refine_cards = refine_cards;
    }

    plan.replace_cards = sample_replacements(cards, seat, policy, rng, collect_grads, &mut hand, &mut grad, &mut cache);

    let can_upgrade = hand.iter().any(|c| grid.contains(c) && crate::cards::fuse_game_valid(cards, *c));
    if can_upgrade {
        let p = sigmoid(policy.upgrade_theta);
        let y = if policy.greedy {
            p > 0.5
        } else {
            rng.unit() < f64::from(p)
        };
        if collect_grads {
            grad.upgrade += if y { 1.0 - p } else { -p };
        }
        plan.upgrade = y;
    }
    if plan.upgrade {
        let snapshot = hand.clone();
        for c in snapshot {
            if let Some(gi) = grid.iter().position(|&g| g == c && crate::cards::fuse_game_valid(cards, c)) {
                remove_one(&mut hand, c);
                grid[gi] = c + 10_000;
            }
        }
    }

    let mut pool: Vec<i64> = hand.into_iter().filter(|&c| deployable(cards, c)).collect();
    pool.extend(grid.iter().copied());
    let mut counts: HashMap<i64, i32> = HashMap::new();
    for &c in &pool {
        *counts.entry(c).or_insert(0) += 1;
    }
    let mut fmat = Vec::with_capacity(pool.len());
    let mut scores_all = Vec::with_capacity(pool.len());
    for &c in &pool {
        let dup = counts.get(&c).copied().unwrap_or(0) >= 2;
        let f = cache_feat(&mut cache, cards, c, level, career, character_id, dup);
        scores_all.push(dot(&policy.w, &f));
        fmat.push(f);
    }
    let cap = seat.grid.len();
    let mut alive: Vec<usize> = (0..pool.len()).collect();
    let mut deploy = Vec::new();
    while !alive.is_empty() && deploy.len() < cap {
        let scores: Vec<f32> = alive.iter().map(|&i| scores_all[i]).collect();
        let probs = softmax(&scores);
        let j = pick(&probs, rng, policy.greedy);
        let i = alive[j];
        if deploy_grad {
            let mut expected = [0.0f32; F_DIM];
            for (t, &idx) in alive.iter().enumerate() {
                add_scaled(&mut expected, &fmat[idx], probs[t]);
            }
            for k in 0..F_DIM {
                grad.w[k] += fmat[i][k] - expected[k];
            }
        }
        alive.remove(j);
        deploy.push(pool[i]);
    }
    plan.deploy = deploy;
    (plan, grad)
}

fn sample_replacements(
    cards: &CardTable, seat: &SeatState, policy: &PolicyParams, rng: &mut PlanRng,
    collect_grads: bool, hand: &mut Vec<i64>, grad: &mut SeatGrad,
    cache: &mut HashMap<i64, [f32; F_DIM]>,
) -> Vec<i64> {
    let (level, career, character_id) = (seat.level, seat.career_id, seat.profile.character_id);
    let snapshot = hand.clone();
    let mut budget = seat.chance;
    let mut replace_cards = Vec::new();
    for c in snapshot {
        if budget <= 0 {
            break;
        }
        if c == HEART_BLOOD_SWORD_ID {
            continue;
        }
        let f = cache_feat(cache, cards, c, level, career, character_id, false);
        let s = dot(&policy.w, &f);
        let (y, p) = bernoulli(
            policy.replace_theta[0],
            policy.replace_theta[1],
            s,
            rng,
            policy.greedy,
        );
        if collect_grads {
            let scale = if y { 1.0 - p } else { -p };
            grad.replace[0] += scale;
            grad.replace[1] += scale * s;
        }
        if y {
            replace_cards.push(c);
            remove_one(hand, c);
            budget -= 1;
        }
    }
    replace_cards
}

fn plan_one(
    cards: &CardTable,
    (opening, seat): (&SeatState, &SeatState),
    round: u32,
    policy: &PolicyParams,
    rng: &mut PlanRng,
    collect_grads: bool,
    deploy_grad: bool,
) -> (SeatPlan, SeatGrad) {
    let (mut plan, grad) = if policy.random {
        (random_plan(cards, seat, round, rng), SeatGrad::default())
    } else {
        plan_linear(cards, (opening, seat), round, policy, rng, collect_grads, deploy_grad)
    };
    if seat.xian_mo.needs_fumo_effect(round) {
        plan.xianmo_fumo_effect = Some(1);
    }
    (plan, grad)
}

fn raw_pool(cards: &CardTable, seat: &SeatState) -> Vec<i64> {
    let mut pool = Vec::new();
    for &c in &seat.hand {
        if c != 0 && deployable(cards, c) {
            pool.push(c);
        }
    }
    for &g in &seat.grid {
        if g != 0 && deployable(cards, g) {
            pool.push(g);
        }
    }
    pool
}

/// The search picked the board. Refine and fuse may spend other copies,
/// not the copies that board still needs.
fn shield_board(_cards: &CardTable, plan: &mut SeatPlan, seat: &SeatState) {
    if plan.deploy.iter().all(|&c| c == 0) {
        return;
    }
    let mut need: HashMap<i64, usize> = HashMap::new();
    for &c in &plan.deploy {
        if c > 0 {
            *need.entry(c).or_default() += 1;
        }
    }
    let mut on_grid: HashMap<i64, usize> = HashMap::new();
    for &g in &seat.grid {
        if g > 0 {
            *on_grid.entry(g).or_default() += 1;
        }
    }
    let mut hand_keep: HashMap<i64, usize> = HashMap::new();
    for (&c, &n) in &need {
        let on = on_grid.get(&c).copied().unwrap_or(0);
        if n > on {
            hand_keep.insert(c, n - on);
        }
    }
    let mut hand_counts: HashMap<i64, usize> = HashMap::new();
    for &c in &seat.hand {
        *hand_counts.entry(c).or_default() += 1;
    }
    if plan.feed {
        let eats = hand_keep.iter().any(|(&c, &k)| {
            let count = hand_counts.get(&c).copied().unwrap_or(0);
            count >= 2 && count - 2 < k
        });
        if eats {
            plan.feed = false;
        }
    }
    let mut left = hand_counts;
    let mut filter_list = |list: &mut Vec<i64>| {
        let mut kept = Vec::new();
        for &c in list.iter() {
            let count = left.get(&c).copied().unwrap_or(0);
            let keep = hand_keep.get(&c).copied().unwrap_or(0);
            if count > keep && count > 0 {
                *left.get_mut(&c).unwrap() -= 1;
                kept.push(c);
            }
        }
        *list = kept;
    };
    filter_list(&mut plan.refine_products);
    filter_list(&mut plan.refine_cards);
    filter_list(&mut plan.replace_cards);
}

/// Generate every seat plan in parallel, optionally replace policy deploys
/// with beam search, then play the round. `assignment[m][s]` indexes
/// `policies`. Finished matches skip beam (their round is a no-op) but
/// still emit score-function gradients, matching the training loop which
/// keeps calling `act` until every match in the batch has ended.
pub fn play_round_with_policies(
    batch: &mut BatchEnv,
    policies: &[PolicyParams],
    assignment: &[Vec<usize>],
    collect_grads: bool,
    beam: bool,
    seed: u64,
    overlays: &[Vec<Option<crate::global_env::PuppetSnap>>],
    beam_opponent_cap: usize,
) -> GlobalResult<(Vec<crate::global_env::RoundReport>, Vec<Vec<SeatGrad>>)> {
    if assignment.len() != batch.matches.len() {
        return Err(GlobalError::IllegalAction(format!(
            "expected {} assignment rows, got {}",
            batch.matches.len(),
            assignment.len()
        )));
    }
    if policies.is_empty() {
        return Err(GlobalError::IllegalAction(
            "round_policies needs at least one policy".into(),
        ));
    }
    for (mi, row) in assignment.iter().enumerate() {
        if row.len() != SEAT_COUNT {
            return Err(GlobalError::IllegalAction(format!(
                "match {mi} assignment has {} seats, expected {SEAT_COUNT}",
                row.len()
            )));
        }
        for &idx in row {
            if idx >= policies.len() {
                return Err(GlobalError::IllegalAction(format!(
                    "policy index {idx} out of range"
                )));
            }
        }
    }
    if batch.matches.iter().any(|m| m.cards.is_none()) {
        return Err(GlobalError::IllegalAction(
            "round_policies before tables are attached".into(),
        ));
    }
    if !overlays.is_empty() {
        if overlays.len() != batch.matches.len() {
            return Err(GlobalError::IllegalAction(format!(
                "expected {} puppet overlay rows, got {}",
                batch.matches.len(),
                overlays.len()
            )));
        }
        for (mi, snaps) in overlays.iter().enumerate() {
            if snaps.len() != SEAT_COUNT {
                return Err(GlobalError::IllegalAction(format!(
                    "match {mi} puppet overlay has {} seats, expected {SEAT_COUNT}",
                    snaps.len()
                )));
            }
            batch.matches[mi].puppet_overlay = snaps.clone();
        }
    }

    let n = batch.matches.len();
    let jobs: Vec<(usize, usize)> = (0..n)
        .flat_map(|m| (0..SEAT_COUNT).map(move |s| (m, s)))
        .collect();
    let price = |m: &crate::global_env::MatchState, mi: usize, si: usize, before: Option<&[SeatState]>| {
        let cards = m.cards.as_ref().expect("cards checked");
        let policy = &policies[assignment[mi][si]];
        let mut rng = PlanRng::new(plan_seed(seed, mi, si, m.round));
        let deploy_grad = collect_grads && !beam;
        let (mut plan, grad) = plan_one(
            cards,
            (&before.unwrap_or(&m.seats)[si], &m.seats[si]),
            m.round,
            policy,
            &mut rng,
            collect_grads,
            deploy_grad,
        );
        let beam_here =
            beam && m.phase != GamePhase::MatchEnd && !policy.random && !m.seats[si].eliminated;
        if beam_here {
            let pool = raw_pool(cards, &m.seats[si]);
            if !pool.is_empty() {
                let mut opps: Vec<usize> = (0..SEAT_COUNT)
                    .filter(|&o| o != si && !m.seats[o].eliminated)
                    .collect();
                if beam_opponent_cap == 1 && opps.len() > 1 {
                    let pick = (plan_seed(seed, mi, si, m.round) as usize) % opps.len();
                    opps = vec![opps[pick]];
                } else if beam_opponent_cap > 1 && opps.len() > beam_opponent_cap {
                    opps.truncate(beam_opponent_cap);
                }
                if let Ok(deploy) = m.beam_deploy(si, &pool, m.seats[si].grid.len(), &opps) {
                    plan.deploy = deploy;
                    shield_board(cards, &mut plan, &m.seats[si]);
                }
            }
        }
        (plan, grad)
    };
    let computed: Vec<_> = jobs
        .into_par_iter()
        .map(|(mi, si)| {
            let (plan, grad) = price(&batch.matches[mi], mi, si, None);
            (mi, si, plan, grad)
        })
        .collect();

    let mut plans = vec![vec![SeatPlan::default(); SEAT_COUNT]; n];
    let mut grads = vec![vec![SeatGrad::default(); SEAT_COUNT]; n];
    for (mi, si, plan, grad) in computed {
        plans[mi][si] = plan;
        if collect_grads {
            grads[mi][si] = grad;
        }
    }
    let reports = batch.matches.par_iter_mut()
        .zip(plans.par_iter_mut()).zip(grads.par_iter_mut()).enumerate()
        .map(|(mi, ((m, row), grads))| {
            let before = m.begin_round_menus(row)?;
            for (si, old) in before.iter().enumerate() {
                let paid = &m.seats[si];
                // Appended grants leave existing orders executable. Upgrading
                // a physical slot (e.g. 219 -> 220 or dream cards) may not.
                if !paid.hand.starts_with(&old.hand) || !paid.grid.starts_with(&old.grid) {
                    // Discard both the stale choices and their score-function terms.
                    (row[si], grads[si]) = price(m, mi, si, Some(&before));
                }
            }
            m.execute_round_economy_reprice(row, before, &mut |m, si, plan, after_products| {
                let policy = &policies[assignment[mi][si]];
                if policy.random { return; }
                let cards = m.cards.as_ref().expect("cards checked");
                let seat = &m.seats[si];
                let mut rng = PlanRng::new(plan_seed(seed, mi, si, m.round) ^ if after_products { 0x6b21 } else { 0xa741 });
                if after_products {
                    let mut g = grads[si].clone();
                    g.w = g.menu_w;
                    g.refine = [0.; 3]; g.replace = [0.; 2]; g.feed = 0.; g.upgrade = 0.;
                    let mut tail = plan.clone();
                    tail.feed = false; tail.upgrade = false;
                    tail.refine_cards.clear(); tail.replace_cards.clear(); tail.deploy.clear();
                    (*plan, grads[si]) = plan_economy_tail(cards, seat, policy, &mut rng, collect_grads, collect_grads && !beam,
                        seat.hand.clone(), tail, g, HashMap::new());
                    if beam {
                        let pool = raw_pool(cards, seat);
                        let mut opps: Vec<_> = (0..SEAT_COUNT).filter(|&o| o != si && !m.seats[o].eliminated).collect();
                        if beam_opponent_cap == 1 && opps.len() > 1 {
                            opps = vec![opps[plan_seed(seed, mi, si, m.round) as usize % opps.len()]];
                        } else if beam_opponent_cap > 1 { opps.truncate(beam_opponent_cap); }
                        if !pool.is_empty() {
                            if let Ok(deploy) = m.beam_deploy(si, &pool, seat.grid.len(), &opps) {
                                plan.deploy = deploy;
                                shield_board(cards, plan, seat);
                            }
                        }
                    }
                } else {
                    // Earlier decisions may already have reserved stock during fusion.
                    // Add the gradient of the newly sampled, payable replacement actions.
                    plan.replace_cards = sample_replacements(cards, seat, policy, &mut rng, collect_grads,
                        &mut seat.hand.clone(), &mut grads[si], &mut HashMap::new());
                }
            });
            m.finish_round(row)
        }).collect::<GlobalResult<Vec<_>>>()?;
    Ok((reports, grads))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::global_env::{BatchEnv, MatchConfig, ProfileId};

    fn load_cards() -> CardTable {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../shared/data/original-card-configs.json");
        CardTable::load(&path).unwrap()
    }

    fn seat_match() -> crate::global_env::MatchState {
        let cfg = MatchConfig {
            seed: 7,
            season_mechanism: 0,
            roster: (0..SEAT_COUNT)
                .map(|_| ProfileId::new(2_000_004, 2).unwrap())
                .collect(),
            max_rounds: 4,
        };
        crate::global_env::MatchState::new(cfg).unwrap()
    }

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 5e-4, "{a} != {b}");
    }

    #[test]
    fn breakthrough_urgency_peaks_one_exp_short() {
        assert_eq!(breakthrough_urgency(1, 0), 0.0);
        assert_eq!(breakthrough_urgency(1, 5), 0.0);
        assert_eq!(breakthrough_urgency(1, 6), 0.25);
        assert_eq!(breakthrough_urgency(1, 8), 0.75);
        assert_eq!(breakthrough_urgency(1, 9), 0.0);
        assert_eq!(breakthrough_urgency(2, 20), 0.75);
        assert_eq!(breakthrough_urgency(5, 80), 0.0);
    }

    #[test]
    fn card_features_match_train_py_formula() {
        let cards = load_cards();
        let info = cards.get(337).unwrap();
        assert_eq!(info.realm, 4);
        assert_eq!(info.attack, 7.0);
        assert_eq!(info.defense, 7.0);
        assert_eq!(info.sect, Some(4));
        assert_eq!(info.career, None);
        assert_eq!(info.attack_count, 1.0);

        let f = card_features(&cards, 337, 3, None, 4_000_001, false);
        assert_eq!(f[0], 1.0);
        assert_eq!(f[1], 0.8);
        assert_eq!(f[2], 0.0);
        assert_eq!(f[3], 1.0);
        assert_eq!(f[4], 0.0);
        assert_eq!(f[5], 0.0);
        assert_eq!(f[6], 0.0);
        assert_eq!(f[7], 0.0);
        close(f[8], 7.0 / 50.0);
        assert_eq!(f[9], 0.0);
        close(f[10], 7.0 / 30.0);
        assert_eq!(f[11], 0.0);
        assert_eq!(f[12], 0.25);
        assert_eq!(f[13], 0.0);

        let other = card_features(&cards, 337, 3, Some(4), 2_000_004, true);
        assert_eq!(other[3], 0.0, "sect 4 does not match character sect 2");
        assert_eq!(other[9], 1.0);
        assert_eq!(
            card_features(&cards, 0, 1, None, 2_000_004, false),
            [0.0; F_DIM]
        );
        assert_eq!(
            card_features(&cards, -1, 1, None, 2_000_004, true),
            [0.0; F_DIM]
        );
    }

    #[test]
    fn policy_params_json_uses_python_defaults() {
        let p: PolicyParams = serde_json::from_str(
            r#"{"greedy": true, "v27": 2.0, "careerBias": [0, 0, 0, 4, 0, 0, 0], "talentBias": {"8": 3.0, "4": 0.5, "99": 1.0}}"#,
        )
        .unwrap();
        assert!(p.greedy);
        assert!(!p.random);
        assert_eq!(p.v27, 2.0);
        assert_eq!(p.career_bias[3], 4.0);
        assert_eq!(p.refine_theta, [-1.0, -1.0, 0.0]);
        assert_eq!(p.replace_theta, [-2.0, -1.0]);
        assert_eq!(p.product_theta, [1.0, 0.0]);
        assert_eq!(p.feed_theta, 1.0);
        assert_eq!(p.upgrade_theta, 1.0);
        assert_eq!(p.talent_bias.get(&8), Some(&3.0));
    }

    #[test]
    fn refine_products_spend_growth_cards_before_changing_the_hand() {
        let cards = load_cards();
        let mut m = seat_match();
        let s = &mut m.seats[0];
        s.hand = vec![9_010_007, 9_000_010, 2_000_015, 9_010_002, 9_000_010];
        let policy = PolicyParams { greedy: true, product_theta: [1., 0.], ..Default::default() };
        let (p, _) = plan_linear(&cards, (s, s), 11, &policy, &mut PlanRng::new(1), true, false);
        assert_eq!(p.refine_products, [9_000_010, 9_010_002, 9_000_010, 9_010_007, 2_000_015]);
    }

    #[test]
    fn declined_products_are_not_resampled_as_normal_refines() {
        let cards = load_cards();
        let mut m = seat_match();
        let s = &mut m.seats[0];
        s.hand = vec![2_000_006, 9_000_001, 19];
        s.chance = 0;
        let policy = PolicyParams {
            greedy: true,
            product_theta: [-1., 0.],
            refine_theta: [1., 0., 0.],
            ..Default::default()
        };
        let (p, g) = plan_linear(&cards, (s, s), 10, &policy, &mut PlanRng::new(1), true, false);
        assert!(p.refine_products.is_empty() && p.refine_cards.is_empty());
        assert_eq!(g.refine, [0.; 3]);
        assert!(g.product[0] < 0.);
    }

    #[test]
    fn greedy_plan_matches_python_score_function() {
        let cards = load_cards();
        let mut m = seat_match();
        m.round = 2;
        m.seats[0].round = 2;
        m.seats[0].career_id = None;
        m.seats[0].level = 1;
        m.seats[0].hand = vec![337];
        m.seats[0].grid = vec![0, 0, 0];
        m.seats[0].chance = 0;
        m.seats[0].daoyun_candidates = vec![27, 337];
        m.seats[0].talent_candidates = vec![4, 8];

        let mut policy = PolicyParams {
            greedy: true,
            v27: 2.0,
            ..PolicyParams::default()
        };
        policy.career_bias[3] = 4.0;
        policy.talent_bias.insert(8, 3.0);
        policy.talent_bias.insert(4, 0.5);
        policy.talent_bias.insert(99, 1.0);

        let mut rng = PlanRng::new(1);
        let (plan, grad) = plan_linear(&cards, (&m.seats[0], &m.seats[0]), 2, &policy, &mut rng, true, true);
        assert_eq!(plan.career_id, Some(4));
        assert_eq!(plan.daoyun_choice, Some(0));
        assert_eq!(plan.talent_choice, Some(1));
        assert_eq!(plan.talent_rank, vec![8, 99, 4]);
        assert_eq!(plan.deploy, vec![337]);
        assert!(!plan.feed);
        assert!(!plan.upgrade);
        assert!(plan.refine_cards.is_empty());
        assert!(plan.replace_cards.is_empty());

        let career = [
            -0.016502_f32,
            -0.016502,
            -0.016502,
            0.099013,
            -0.016502,
            -0.016502,
            -0.016502,
        ];
        for (got, exp) in grad.career.iter().zip(career) {
            close(*got, exp);
        }
        close(grad.v27, 0.119203);
        close(grad.w[0], -0.119203);
        close(grad.w[1], -0.095362);
        close(grad.w[8], -0.016688);
        close(grad.w[10], -0.027814);
        close(grad.w[12], -0.029801);
        assert!(grad.w[2].abs() < 1e-6 && grad.w[3].abs() < 1e-6);
        close(grad.refine[0], -0.268941);
        close(grad.refine[1], 0.0);
        close(grad.refine[2], 0.0);
        assert_eq!(grad.replace, [0.0, 0.0]);
        assert_eq!(grad.product, [0.0, 0.0]);
        assert_eq!(grad.feed, 0.0);
        assert_eq!(grad.upgrade, 0.0);
        close(*grad.talent.get(&8).unwrap(), 0.075858);
        close(*grad.talent.get(&4).unwrap(), -0.075858);
        assert!(!grad.talent.contains_key(&99));
    }

    #[test]
    fn feed_fuse_plan_matches_python() {
        let cards = load_cards();
        let mut m = seat_match();
        m.seats[0].level = 2;
        m.seats[0].career_id = Some(2);
        m.seats[0].hand = vec![337, 337, 19, 2_000_004];
        m.seats[0].grid = vec![101, 0, 0];
        m.seats[0].chance = 1;
        let policy = PolicyParams {
            greedy: true,
            ..PolicyParams::default()
        };
        let mut rng = PlanRng::new(1);
        let (plan, _) = plan_linear(&cards, (&m.seats[0], &m.seats[0]), 3, &policy, &mut rng, false, false);
        assert!(plan.feed);
        assert!(!plan.upgrade);
        assert!(plan.refine_cards.is_empty());
        assert_eq!(plan.deploy, vec![19, 2_000_004, 10_337]);
    }

    #[test]
    fn sampling_is_deterministic_per_seed() {
        let cards = load_cards();
        let mut m = seat_match();
        m.seats[0].hand = vec![337, 101, 2_000_004, 19];
        m.seats[0].grid = vec![0, 0, 0];
        m.seats[0].chance = 2;
        let policy = PolicyParams::default();
        let once = {
            let mut rng = PlanRng::new(plan_seed(99, 1, 3, 4));
            plan_linear(&cards, (&m.seats[0], &m.seats[0]), 4, &policy, &mut rng, true, true)
        };
        let twice = {
            let mut rng = PlanRng::new(plan_seed(99, 1, 3, 4));
            plan_linear(&cards, (&m.seats[0], &m.seats[0]), 4, &policy, &mut rng, true, true)
        };
        assert_eq!(once.0.deploy, twice.0.deploy);
        assert_eq!(once.0.refine_cards, twice.0.refine_cards);
        assert_eq!(once.0.feed, twice.0.feed);
        assert_eq!(once.1.w, twice.1.w);
        assert_eq!(once.1.refine, twice.1.refine);
    }

    #[test]
    fn policy_uses_the_upgraded_card_after_a_talent_receipt() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
        let mut batch = BatchEnv::reset(vec![seat_match().config.clone()]).unwrap();
        let m = &mut batch.matches[0];
        m.attach(&mut tables).unwrap();
        m.phase = GamePhase::Arrange;
        for s in &mut m.seats {
            s.talents = vec![204, 205, 206, 207];
            s.level = 4;
            s.talent_candidates = vec![208];
            s.hand = vec![219];
            s.grid = vec![4_000_003, 4_000_004, 0];
        }
        let policy = PolicyParams {
            greedy: true,
            refine_theta: [1., 0., 0.],
            ..Default::default()
        };
        let (reports, _) = play_round_with_policies(
            &mut batch, &[policy], &[vec![0; SEAT_COUNT]], true, false, 17, &[], 0,
        ).unwrap();
        assert_eq!(reports[0].invalid_actions, 0, "{:?}", reports[0].invalid_events);
        assert!(batch.matches[0].seats.iter().all(|s| s.level == 5 && !s.hand.contains(&220)));
    }

    #[test]
    fn policy_prices_the_paid_hand_after_34001() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
        let mut cfg = seat_match().config.clone();
        cfg.season_mechanism = 10;
        cfg.max_rounds = 19;
        let mut batch = BatchEnv::reset(vec![cfg]).unwrap();
        let m = &mut batch.matches[0];
        m.attach(&mut tables).unwrap();
        m.round = 12;
        m.phase = GamePhase::Arrange;
        for s in &mut m.seats {
            s.career_id = Some(2);
            s.round = 12;
            s.hand = vec![2_000_006, 4_000_001, 4_000_002];
            s.grid = vec![4_000_003, 4_000_004, 0];
            s.xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
                id: 12, pendings: vec![34001, 34002, 24], selected: 0,
            }];
        }
        let p = PolicyParams {
            greedy: true,
            product_theta: [1., 0.],
            refine_theta: [-1., 0., 0.],
            replace_theta: [-1., 0.],
            ..Default::default()
        };
        let (reports, grads) = play_round_with_policies(
            &mut batch, &[p], &[vec![0; SEAT_COUNT]], true, false, 17, &[], 0,
        ).unwrap();
        assert_eq!(reports[0].invalid_actions, 0, "{:?}", reports[0].invalid_events);
        assert!(grads[0].iter().all(|g| g.product == [0.; 2] && g.refine[0] < 0.));
    }

    #[test]
    fn round_policies_plays_one_round_and_returns_grads() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
        let cfg = MatchConfig {
            seed: 99,
            season_mechanism: 0,
            roster: (0..SEAT_COUNT)
                .map(|_| ProfileId::new(2_000_004, 2).unwrap())
                .collect(),
            max_rounds: 4,
        };
        let mut batch = BatchEnv::reset(vec![cfg]).unwrap();
        batch.matches[0].attach(&mut tables).unwrap();
        batch.matches[0].ensure_windows();
        let policies = vec![PolicyParams::default(); SEAT_COUNT];
        let assignment = vec![(0..SEAT_COUNT).collect::<Vec<_>>()];
        let (reports, grads) = play_round_with_policies(
            &mut batch,
            &policies,
            &assignment,
            true,
            false,
            12345,
            &[],
            0,
        )
        .unwrap();
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].round, 1);
        assert_eq!(grads.len(), 1);
        assert_eq!(grads[0].len(), SEAT_COUNT);
        assert!(grads
            .iter()
            .flatten()
            .all(|g| g.w.iter().all(|x| x.is_finite())));
        assert!(batch.matches[0].round > 1 || batch.matches[0].phase == GamePhase::MatchEnd);
    }
}
