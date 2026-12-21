use super::*;

fn entry(id: i64, job: Option<i64>, level: i64, n: i64) -> PoolEntry {
    PoolEntry {
        name: id.to_string(),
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
    }
}

#[test]
fn thinning_preserves_the_surviving_suffix_and_all_other_cards() {
    for job in [None, Some(1)] {
        let mut p = CardPool::from_entries(
            vec![
                entry(1, job, 1, 4),
                entry(2, job, 1, 1),
                entry(3, job, 1, 1),
                entry(4, job, 1, 1),
            ],
            42,
        );
        p.unlock(1, job, 1);
        let side = usize::from(job.is_some());
        p.order.piles[side] = [0, 1, 0, 2, 0, 0, 3].into();
        p.delete_by_card_id(20_001, if side == 0 { 3 } else { 2 });
        let expected = if side == 0 {
            vec![2, 3, 1, 4]
        } else {
            vec![2, 3, 1, 1, 4]
        };
        for id in expected {
            assert_eq!(p.draw_any(1, job, 1), Some(id));
            check(&p);
        }
        assert_eq!(p.ordinary(1, job, 1), -1);
    }
}

#[test]
fn mixed_draw_weights_survive_thinning_and_fallback_is_directional() {
    let mut p = CardPool::from_entries(vec![entry(1, None, 1, 96), entry(2, Some(1), 1, 24)], 91);
    p.unlock(1, Some(1), 1);
    p.delete_by_card_id(1, 66);
    p.delete_by_card_id(2, 23);
    assert_eq!(p.order.added, [96, 24]);
    for seed in 0..512 {
        let mut q = p.clone();
        q.rng_state = seed;
        let roll = splitmix64(q.rng_state) % 120;
        assert_eq!(q.ordinary(1, Some(1), 1), if roll < 96 { 1 } else { 2 });
    }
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

#[test]
fn restricted_draw_removes_just_the_random_matching_copy() {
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
}

#[test]
fn job_selection_additions_sealing_and_two_breakthroughs() {
    let mut p = CardPool::from_entries(
        vec![
            entry(1, None, 1, 8),
            entry(2, None, 1, 6),
            entry(3, None, 3, 5),
            entry(4, Some(1), 1, 8),
            entry(5, Some(1), 2, 4),
            entry(6, Some(2), 1, 3),
            entry(7, Some(2), 2, 3),
            entry(8, Some(2), 3, 3),
        ],
        88,
    );
    p.unlock(1, None, 1);
    let opening = p.order.piles[0].clone();
    p.delete_by_card_id(4, 2);
    p.unlock(1, Some(1), 1);
    assert_eq!(p.order.piles[0], opening);
    assert_eq!(p.order.added, [14, 8]);
    p.add_copies(3, 2, None).unwrap();
    p.delete_by_card_id(3, 3);
    p.add_copies(2, 3, None).unwrap();
    assert_eq!(p.order.added, [17, 8]);
    assert_eq!(p.order.piles[0].iter().filter(|&&i| i == 0).count(), 8);
    p.delete_by_card_id(1, i64::MAX);
    assert_eq!(p.draw_filtered(None, None, 5, |c| c == 1 || c == 3), None);
    p.unlock(1, Some(1), 2);
    check(&p);
    assert_eq!(p.order.added, [17, 12]);
    p.unlock(1, Some(1), 3);
    assert_eq!(p.order.added, [24, 12]);
    assert_eq!(p.available(0), 0);
    assert_eq!(p.available(2), 7);
    p.abandon_job(1, 3);
    p.unlock(1, Some(2), 3);
    assert_eq!(p.order.added, [24, 18]);
    assert_eq!(p.available(5), 0);
    assert_eq!(p.available(6), 3);
    assert_eq!(p.available(7), 3);
    p.remove_realm(1);
    p.add_copies(1, 1, None).unwrap();
    assert_eq!(p.draw_filtered(None, None, 1, |_| true), Some(1));
    check(&p);
    let mut restored: CardPool = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    let mut cloned = p.clone();
    for _ in 0..14 {
        let id = p.ordinary(1, Some(2), 3);
        assert_eq!(restored.ordinary(1, Some(2), 3), id);
        assert_eq!(cloned.ordinary(1, Some(2), 3), id);
    }
    check(&restored);
}

#[test]
fn additions_interleave_and_locked_stock_survives_a_seal() {
    let mut p = CardPool::from_entries(
        vec![
            entry(1, None, 1, 5),
            entry(2, None, 1, 4),
            entry(3, Some(1), 2, 6),
            entry(4, Some(2), 2, 8),
            entry(34, None, 1, 0),
        ],
        43,
    );
    p.entries[4].sect = None;
    p.unlock(1, Some(1), 1);
    let before = p.order.piles[0].clone();
    p.add_copies(34, 3, None).unwrap();
    let mut old = p.order.piles[0].clone();
    assert!(old.iter().skip(1).take(before.len() - 1).any(|&i| i == 4));
    old.retain(|&i| i != 4);
    assert_eq!(old, before);
    p.unlock(1, Some(1), 2);
    p.remove_realm(2);
    assert_eq!(p.entries[3].remaining, 8); // Outside this seat's piles
    assert!(!p.live_entries().any(|e| e.min_realm == 2));
    assert_eq!(
        p.draw_filtered(None, None, 5, |id| id == 3 || id == 4),
        None
    );
    p.add_copies(4, 2, None).unwrap();
    assert_eq!(p.available(3), 2);
    assert_eq!(p.order.added, [12, 8]);
    check(&p);
}

#[test]
fn branching_resamples_hidden_order_from_the_same_stock() {
    let mut p = CardPool::from_entries(
        (1..=12)
            .map(|i| entry(i, (i > 6).then_some(1), 1, 3))
            .collect(),
        42,
    );
    p.unlock(1, Some(1), 1);
    p.delete_by_card_id(1, 2);
    let mut q = p.clone();
    for pile in &mut q.order.piles {
        pile.make_contiguous().reverse();
    }
    let mut other = p.clone();
    p.reseed(7);
    q.reseed(7);
    other.reseed(8);
    assert_eq!(p.order.piles, q.order.piles);
    assert_eq!(p.order.added, [18, 18]);
    for side in 0..2 {
        assert_ne!(p.order.piles[side], other.order.piles[side]);
    }
    check(&p);
}

#[test]
fn breakthrough_shuffles_both_existing_piles() {
    let mut p = CardPool::from_entries(
        (1..=12)
            .map(|i| entry(i, (i > 6).then_some(1), 1, 2))
            .collect(),
        7,
    );
    p.unlock(1, Some(1), 1);
    let before = p.order.piles.clone();
    p.unlock(1, Some(1), 2);
    for (old, new) in before.iter().zip(&p.order.piles) {
        assert_ne!(old, new);
    }
    check(&p);
}
