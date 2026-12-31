use super::*;

struct Prng(u64);

impl Prng {
    fn next_u64(&mut self) -> u64 {
        self.0 = splitmix64(self.0);
        self.0
    }

    fn range(&mut self, lo: usize, hi: usize) -> usize {
        lo + (self.next_u64() as usize % (hi - lo))
    }
}

fn entry(id: i64, job: Option<i64>, level: i64, n: i64) -> PoolEntry {
    PoolEntry {
        name: id.to_string().into(),
        card_id: id,
        sect: job.is_none().then_some(1),
        career: job,
        owner: None,
        min_realm: level,
        remaining: n,
    }
}

fn check(p: &CardPool) {
    let mut stock = vec![0; p.entries.len()];
    for (side, pile) in p.order.piles.iter().enumerate() {
        for &i in pile {
            assert_eq!(owner(&p.entries[i]), side);
            stock[i] += 1;
        }
        assert!(pile.len() <= p.order.added[side]);
    }
    for (i, n) in stock.into_iter().enumerate() {
        assert_eq!(p.available(i), n, "entry {i}");
        assert!(p.entries[i].remaining >= 0, "negative remaining at {i}");
    }
}

#[derive(Clone, Debug)]
enum PoolOp {
    Unlock { career: Option<i64>, level: i64 },
    Ordinary { max: i64 },
    JobSlot { max: i64 },
    DrawFiltered { max: i64, mask: u8 },
    MixedAtRealm { realm: i64 },
    AddCopies { card_id: i64, count: i64 },
    Delete { card_id: i64, count: i64 },
    RemoveRealm { realm: i64 },
    Reseed { seed: u64 },
}

fn ddmin_shrink<T: Clone, F: FnMut(&[T]) -> bool>(items: &[T], mut fails: F) -> Vec<T> {
    let mut cur = items.to_vec();
    let mut n = 2usize;
    while cur.len() >= 2 {
        let chunk = cur.len().div_ceil(n);
        let mut shrunk = false;
        let mut start = 0;
        while start < cur.len() {
            let end = (start + chunk).min(cur.len());
            let mut cand = Vec::with_capacity(cur.len() - (end - start));
            cand.extend_from_slice(&cur[..start]);
            cand.extend_from_slice(&cur[end..]);
            if !cand.is_empty() && fails(&cand) {
                cur = cand;
                n = n.saturating_sub(1).max(2);
                shrunk = true;
                break;
            }
            start = end;
        }
        if !shrunk {
            if n >= cur.len() {
                break;
            }
            n = (n * 2).min(cur.len());
        }
    }
    cur
}

fn make_prop_pool(seed: u64) -> CardPool {
    let mut p = CardPool::from_entries(
        vec![
            entry(1, None, 1, 6),
            entry(2, None, 1, 5),
            entry(3, None, 2, 5),
            entry(4, None, 3, 4),
            entry(5, Some(1), 1, 6),
            entry(6, Some(1), 2, 4),
            entry(7, Some(2), 1, 3),
            entry(8, Some(2), 2, 4),
            entry(9, Some(2), 3, 3),
            PoolEntry {
                name: "34".into(),
                card_id: 34,
                sect: None,
                career: None,
                owner: None,
                min_realm: 1,
                remaining: 0,
            },
        ],
        seed,
    );
    p.unlock(1, None, 1);
    p
}

fn step_draw_op(p: &mut CardPool, step: usize, op: &PoolOp) -> Result<(), String> {
    let added_before = p.order.added;
    let total_before = p.remaining_total();
    let (career, level) = (p.order.career, p.order.level);
    match *op {
        PoolOp::Ordinary { max } => {
            let id = p.ordinary(1, career, max.min(level));
            let after = p.remaining_total();
            if (id == -1 && after != total_before) || (id != -1 && after != total_before - 1) {
                return Err(format!("step {step}: ordinary total delta mismatch"));
            }
            if p.order.added != added_before {
                return Err(format!("step {step}: ordinary altered added weights"));
            }
        }
        PoolOp::JobSlot { max } => {
            if let Some(job) = career {
                let id = p.job_slot(1, job, max.min(level));
                if id != -1 && p.remaining_total() != total_before - 1 {
                    return Err(format!("step {step}: job_slot total delta != -1"));
                }
            }
        }
        PoolOp::DrawFiltered { max, mask } => {
            let (b0, b1) = (p.order.piles[0].clone(), p.order.piles[1].clone());
            let got = p.draw_filtered(None, None, max, |cid| ((cid as u8) & 3) != (mask & 3));
            if let Some(cid) = got {
                if ((cid as u8) & 3) == (mask & 3) {
                    return Err(format!("step {step}: draw_filtered violated predicate"));
                }
                if p.order.piles[0].len() + p.order.piles[1].len() != b0.len() + b1.len() - 1 {
                    return Err(format!("step {step}: draw_filtered removed != 1 copy"));
                }
            } else if p.order.piles[0] != b0 || p.order.piles[1] != b1 {
                return Err(format!("step {step}: None draw_filtered mutated piles"));
            }
        }
        PoolOp::MixedAtRealm { realm } => {
            let other = |pool: &CardPool| -> Vec<usize> {
                pool.order.piles.iter().flatten().copied()
                    .filter(|&i| pool.entries[i].min_realm != realm)
                    .collect()
            };
            let before_other = other(p);
            let got = p.mixed_at_realm(realm);
            if before_other != other(p) {
                return Err(format!("step {step}: mixed_at_realm disturbed other realms"));
            }
            if let Some(cid) = got {
                if p.entries.iter().find(|e| e.card_id == cid).unwrap().min_realm != realm {
                    return Err(format!("step {step}: mixed_at_realm returned wrong realm"));
                }
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn step_mutate_op(p: &mut CardPool, step: usize, op: &PoolOp) -> Result<(), String> {
    let added_before = p.order.added;
    let level = p.order.level;
    match *op {
        PoolOp::Unlock { career: c, level: lv } => {
            let target_lv = lv.max(level);
            let changed = p.needs_unlock(1, c, target_lv);
            let prev_rng = p.rng_state;
            p.unlock(1, c, target_lv);
            if !changed && p.rng_state != prev_rng {
                return Err(format!("step {step}: idempotent unlock consumed RNG"));
            }
        }
        PoolOp::AddCopies { card_id, count } => {
            let before_pile0 = p.order.piles[0].clone();
            p.add_copies(card_id, count, None).map_err(|e| e.to_string())?;
            if card_id == 34 {
                let mut filtered = p.order.piles[0].clone();
                filtered.retain(|&i| p.entries[i].card_id != 34);
                let mut prev_filtered = before_pile0;
                prev_filtered.retain(|&i| p.entries[i].card_id != 34);
                if filtered != prev_filtered {
                    return Err(format!("step {step}: add_copies reordered existing pile"));
                }
            }
        }
        PoolOp::Delete { card_id, count } => {
            p.delete_by_card_id(card_id, count);
            if p.order.added != added_before {
                return Err(format!("step {step}: thinning altered added weights"));
            }
        }
        PoolOp::RemoveRealm { realm } => {
            p.remove_realm(realm);
            if p.live_entries().any(|e| e.min_realm == realm) {
                return Err(format!("step {step}: remove_realm left live copies"));
            }
        }
        PoolOp::Reseed { seed: rseed } => {
            let mut rev = p.clone();
            for pile in &mut rev.order.piles {
                pile.make_contiguous().reverse();
            }
            p.reseed(rseed);
            rev.reseed(rseed);
            if p.order.piles != rev.order.piles || p.order.added != added_before {
                return Err(format!("step {step}: reseed depended on hidden order"));
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn run_pool_ops(seed: u64, ops: &[PoolOp]) -> Result<(), String> {
    let mut p = make_prop_pool(seed);
    for (step, op) in ops.iter().enumerate() {
        match *op {
            PoolOp::Ordinary { .. }
            | PoolOp::JobSlot { .. }
            | PoolOp::DrawFiltered { .. }
            | PoolOp::MixedAtRealm { .. } => step_draw_op(&mut p, step, op)?,
            _ => step_mutate_op(&mut p, step, op)?,
        }
        check(&p);
    }
    let mut restored: CardPool = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    let mut cloned = p.clone();
    let (career, level) = (p.order.career, p.order.level);
    for _ in 0..16 {
        let (a, b, c) = (
            p.ordinary(1, career, level),
            restored.ordinary(1, career, level),
            cloned.ordinary(1, career, level),
        );
        if a != b || a != c {
            return Err(format!("serde/clone divergence: {a} vs {b} vs {c}"));
        }
    }
    check(&restored);
    Ok(())
}

#[test]
fn prop_stateful_card_pool_operations_preserve_stock_and_serde_isomorphism() {
    let mut rng = Prng(0xC4AD_9001_0001);
    let card_ids = [1_i64, 2, 3, 4, 5, 6, 7, 8, 9, 34];
    for trial in 0..64 {
        let seed = rng.next_u64();
        let mut ops = Vec::with_capacity(40);
        for _ in 0..40 {
            let op = match rng.range(0, 9) {
                0 => PoolOp::Unlock {
                    career: [None, Some(1), Some(2)][rng.range(0, 3)],
                    level: rng.range(1, 4) as i64,
                },
                1 => PoolOp::Ordinary {
                    max: rng.range(1, 4) as i64,
                },
                2 => PoolOp::JobSlot {
                    max: rng.range(1, 4) as i64,
                },
                3 => PoolOp::DrawFiltered {
                    max: rng.range(1, 5) as i64,
                    mask: rng.range(0, 4) as u8,
                },
                4 => PoolOp::MixedAtRealm {
                    realm: rng.range(1, 4) as i64,
                },
                5 => PoolOp::AddCopies {
                    card_id: card_ids[rng.range(0, card_ids.len())],
                    count: rng.range(1, 4) as i64,
                },
                6 => PoolOp::Delete {
                    card_id: card_ids[rng.range(0, card_ids.len())],
                    count: [1, 2, 3, i64::MAX][rng.range(0, 4)],
                },
                7 => PoolOp::RemoveRealm {
                    realm: rng.range(1, 4) as i64,
                },
                _ => PoolOp::Reseed {
                    seed: rng.next_u64(),
                },
            };
            ops.push(op);
        }
        if let Err(err) = run_pool_ops(seed, &ops) {
            let minimal = ddmin_shrink(&ops, |cand| run_pool_ops(seed, cand).is_err());
            panic!("trial {trial} (seed={seed}) failed: {err}\nminimal ops: {minimal:?}");
        }
    }
}

#[test]
fn prop_thinning_preserves_surviving_suffix_and_all_other_cards() {
    let mut rng = Prng(0xC4AD_9001_0002);
    for trial in 0..80 {
        let job = if trial % 2 == 0 { None } else { Some(1) };
        let side = usize::from(job.is_some());
        let mut counts = [0i64; 4];
        for c in &mut counts {
            *c = rng.range(1, 6) as i64;
        }
        let mut p = CardPool::from_entries(
            (0..4)
                .map(|i| entry((i + 1) as i64, job, 1, counts[i]))
                .collect(),
            rng.next_u64(),
        );
        p.unlock(1, job, 1);
        let before = p.order.piles[side].clone();
        let target = rng.range(0, 4);
        let del = rng.range(1, (counts[target] as usize) + 3) as i64;
        let star_offset = (rng.range(0, 3) as i64) * 10_000;
        p.delete_by_card_id((target as i64 + 1) + star_offset, del);

        let mut skipped = 0i64;
        let expected: Vec<i64> = before
            .iter()
            .filter_map(|&idx| {
                if idx == target && skipped < del {
                    skipped += 1;
                    None
                } else {
                    Some((idx + 1) as i64)
                }
            })
            .collect();
        for id in expected {
            assert_eq!(p.draw_any(1, job, 1), Some(id), "trial {trial}");
            check(&p);
        }
        assert_eq!(p.ordinary(1, job, 1), -1);
    }
}

#[test]
fn prop_mixed_draw_weights_survive_thinning_and_fallback_is_directional() {
    let mut rng = Prng(0xC4AD_9001_0003);
    for trial in 0..32 {
        let n_sect = rng.range(10, 80) as i64;
        let n_job = rng.range(5, 40) as i64;
        let mut p = CardPool::from_entries(
            vec![entry(1, None, 1, n_sect), entry(2, Some(1), 1, n_job)],
            rng.next_u64(),
        );
        p.unlock(1, Some(1), 1);
        p.delete_by_card_id(1, rng.range(1, n_sect as usize) as i64);
        p.delete_by_card_id(2, rng.range(1, n_job as usize) as i64);
        assert_eq!(p.order.added, [n_sect as usize, n_job as usize]);
        let total = (n_sect + n_job) as u64;
        for seed in 0..64 {
            let mut q = p.clone();
            q.rng_state = seed + (trial as u64) * 100;
            let roll = splitmix64(q.rng_state) % total;
            assert_eq!(
                q.ordinary(1, Some(1), 1),
                if roll < n_sect as u64 { 1 } else { 2 }
            );
        }
        // Directional fallbacks when each pile empties.
        let mut q = p.clone();
        q.delete_by_card_id(1, i64::MAX);
        assert_eq!(q.draw(Some(1), None, 1), None);
        assert_eq!(q.ordinary(1, Some(1), 1), 2);
        p.delete_by_card_id(2, i64::MAX);
        assert_eq!(p.job_slot(1, 1, 1), 1);
        p.delete_by_card_id(1, i64::MAX);
        assert_eq!(p.job_slot(1, 1, 1), -1);
        check(&p);
    }
}

#[test]
fn prop_restricted_draw_and_mixed_at_realm_exact_copy_removal() {
    let mut p = CardPool::from_entries(
        vec![
            entry(1, None, 1, 7),
            entry(2, None, 1, 1),
            entry(3, None, 1, 7),
            entry(4, Some(1), 1, 8),
        ],
        8,
    );
    p.unlock(1, None, 1);
    p.order.piles[0] = [0, 2, 0, 2, 0, 2, 0, 2, 0, 2, 0, 2, 0, 2, 1].into();
    let mut covered = [false; 8];
    for seed in 0..128 {
        let mut q = p.clone();
        q.rng_state = seed;
        let choice = (splitmix64(q.rng_state) % 8) as usize;
        covered[choice] = true;
        let mut expected = p.order.piles[0].clone();
        expected.remove(choice * 2);
        assert_eq!(
            q.draw_filtered(None, None, 5, |id| id != 3),
            Some(if choice == 7 { 2 } else { 1 })
        );
        assert_eq!(q.order.piles[0], expected);
        check(&q);
    }
    assert!(covered.iter().all(|&x| x));

    // mixed_at_realm takes from back of chosen pile and preserves non-target realms.
    let mut m = CardPool::from_entries(
        vec![
            entry(1, None, 1, 1),
            entry(2, None, 5, 1),
            entry(3, None, 5, 1),
            entry(4, Some(1), 2, 1),
            entry(5, Some(1), 5, 1),
        ],
        9,
    );
    m.unlock(1, Some(1), 5);
    m.order.piles = [[1, 2, 0].into(), [4, 3].into()];
    for seed in 0..32 {
        let mut q = m.clone();
        q.rng_state = seed;
        let first = q.mixed_at_realm(5).unwrap();
        assert_eq!(first, if splitmix64(seed) % 5 < 3 { 3 } else { 5 });
        let mut drawn = [first, q.mixed_at_realm(5).unwrap(), q.mixed_at_realm(5).unwrap()];
        drawn.sort_unstable();
        assert_eq!(drawn, [2, 3, 5]);
        assert_eq!(q.mixed_at_realm(5), None);
        assert_eq!(q.order.piles[0], [0]);
        assert_eq!(q.order.piles[1], [3]);
        check(&q);
    }
}

#[test]
fn first_exchange_redraw_conserves_stock_and_boosts_high_realm_draws() {
    let entries: Vec<PoolEntry> = (1..=5i64)
        .flat_map(|realm| {
            let copies = if realm == 5 { 6 } else { 8 };
            (0..8i64).map(move |k| entry(realm * 100 + k, None, realm, copies))
        })
        .collect();
    let mut first_low = 0usize;
    let mut later_low = 0usize;
    let trials = 2000u64;
    for seed in 0..trials {
        let mut p1 = CardPool::from_entries(entries.clone(), seed + 1);
        p1.unlock(1, None, 5);
        let added_before = p1.order.added;
        let total_before = p1.remaining_total();
        let c1 = p1.exchange_ordinary(1, None, 5, true);
        assert_eq!(p1.order.added, added_before, "redraw must not inflate added weights");
        assert_eq!(p1.remaining_total(), total_before - 1);
        check(&p1);
        if c1 / 100 <= 2 {
            first_low += 1;
        }

        let mut p2 = CardPool::from_entries(entries.clone(), seed + 1);
        p2.unlock(1, None, 5);
        let c2 = p2.exchange_ordinary(1, None, 5, false);
        assert_eq!(p2.order.added, added_before);
        assert_eq!(p2.remaining_total(), total_before - 1);
        check(&p2);
        if c2 / 100 <= 2 {
            later_low += 1;
        }
    }
    // Exact analytic rates for N=304 (R1-R4: 8x8 each, R5: 8x6; p_low = 128/304 = 42.1%):
    // - first_exchange=true:  p_low^2 + p_r34*(304/1024)*p_low = 23.0% (~460 / 2000)
    // - first_exchange=false: p_low*(1 - 304/1024) + (p_low+p_r34)*(304/1024)*p_low = 40.1% (~802 / 2000)
    assert!(
        (400..=520).contains(&first_low),
        "first-exchange R1+R2 ({first_low}/2000) outside analytic band around 460"
    );
    assert!(
        (730..=870).contains(&later_low),
        "later-exchange R1+R2 ({later_low}/2000) outside analytic band around 802"
    );
    assert!(first_low + 200 < later_low);
}
