//! Batch-3 tests: `FateStrategyMing` 21/21 completion (4004, 4007,
//! 4008, 4009, 4012, 4014, 4015, 4016, 4017), transforms
//! (2005/16020/16023/23074/26003), economy/breakthrough (23039,
//! 23049, 23052, 29001, 4045) and post-battle (7038/7011) plus
//! 8006/7106 halves. Predicates are verified against the real
//! `CardTable` and every arm is exercised end-to-end through
//! `apply_use` / `apply_select` / `fire_round_start` /
//! `apply_fate_pick_effects` on synthetic pools built from real
//! card ids (deterministic, no template-pool composition guesses).

use super::*;

fn tables() -> XianMoTables {
    let dir = crate::tables::fixed_config_dir();
    XianMoTables::load(dir).unwrap()
}

fn card_table() -> crate::cards::CardTable {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    crate::cards::CardTable::load(&path).unwrap()
}

fn entry(
    card_id: i64,
    sect: Option<i64>,
    career: Option<i64>,
    min_realm: i64,
    remaining: i64,
) -> crate::card_pool::PoolEntry {
    crate::card_pool::PoolEntry {
        name: format!("c{card_id}").into(),
        card_id,
        sect,
        career,
        min_realm,
        remaining,
        owner: None,
    }
}

fn pool_with(entries: Vec<crate::card_pool::PoolEntry>) -> crate::card_pool::CardPool {
    crate::card_pool::CardPool::from_entries(entries, 7)
}

fn held_state(id: i64) -> XianMoState {
    let mut state = XianMoState {
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![id, 2001, 2002, 2],
            selected: id,
        }],
        ..Default::default()
    };
    state.temp_datas.insert(id, 0);
    state.counters.insert(id, 0);
    state
}

#[allow(clippy::too_many_arguments)]
fn use_with(
    t: &XianMoTables,
    state: &mut XianMoState,
    round: u32,
    id: i64,
    chance: &mut i64,
    life: &mut i64,
    extra: &mut i64,
    hand: &mut Vec<i64>,
    exp: &mut i64,
    grid: &mut [i64],
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    career: Option<i64>,
    level: i64,
    sect: i64,
    rng: &mut crate::offers::OfferRng,
) -> crate::global_env::GlobalResult<()> {
    apply_use(
        t, state, round, id, chance, life, extra, hand, exp, grid, pool, cards, career, level,
        sect, rng,
    )
}

#[test]
fn fate_21_of_21_config_and_allowlist() {
    let t = tables();
    assert_eq!(FATE_MODELED_IDS.len(), 21);
    assert!(FATE_UNMODELED_IDS.is_empty());
    let want: [(i64, i64); 9] = [
        (4004, 6),
        (4007, 69),
        (4008, 16),
        (4009, 57),
        (4012, 120),
        (4014, 128),
        (4015, 146),
        (4016, 145),
        (4017, 150),
    ];
    for (id, talent) in want {
        let row = t.strategy(id).unwrap();
        assert_eq!(row.category, "FateStrategyMing", "strategy {id}");
        assert_eq!(row.other_params.first().copied(), Some(talent), "strategy {id}");
        assert_eq!(row.count_param, Some(1), "strategy {id}");
        assert!(
            check_selectable(&t, row).is_ok(),
            "check_selectable for {id} must pass"
        );
    }
    assert_eq!(t.strategy(4015).unwrap().other_params, vec![146, 1]);
    assert_eq!(t.strategy(4016).unwrap().other_params, vec![145, 1]);
    for (id, talent) in want {
        let mut cands = vec![100, 101, 102];
        ensure_talent_candidates(&mut cands, &[id], &[], &t, &std::collections::BTreeMap::new(), 2, None);
        assert!(cands.contains(&talent), "fate {id} must inject {talent} at L2");
        let mut cands_l3 = vec![100, 101, 102];
        ensure_talent_candidates(&mut cands_l3, &[id], &[talent], &t, &std::collections::BTreeMap::new(), 3, None);
        assert!(cands_l3.contains(&(10_000 + talent)), "fate {id} must inject tiered {} at L3 even after L2 pick", 10_000 + talent);
    }
}

#[test]
fn fate_4004_cap_pin_and_per_round_bonus() {
    let t = tables();
    let mut s = held_state(4004);
    assert_eq!(effective_chance_cap(&s), 1);
    s.chance_cap_delta = 6;
    assert_eq!(effective_chance_cap(&s), 7);
    let plain = held_state(4001);
    assert_eq!(effective_chance_cap(&plain), 25);
    let cards = card_table();
    let mut pool = pool_with(vec![entry(1000001, Some(1), None, 1, 4)]);
    let mut hand: Vec<i64> = Vec::new();
    let mut grid: Vec<i64> = vec![0; 8];
    let mut life = 100;
    let mut extra = 0;
    let mut exp = 0;
    let mut chance = 0;
    let mut rng = crate::offers::OfferRng::new(1);
    fire_round_start(
        &t, &mut s, 1_000_005, 5, Some(&mut pool), Some(&cards), &mut hand, &mut grid, &mut life,
        &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
    )
    .unwrap();
    assert_eq!(chance, 1);
    fire_round_start(
        &t, &mut s, 1_000_005, 5, Some(&mut pool), Some(&cards), &mut hand, &mut grid, &mut life,
        &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
    )
    .unwrap();
    assert_eq!(chance, 1);
    fire_round_start(
        &t, &mut s, 1_000_005, 6, Some(&mut pool), Some(&cards), &mut hand, &mut grid, &mut life,
        &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
    )
    .unwrap();
    assert_eq!(chance, 2);
}

#[test]
fn fate_pick_draws_and_physique() {
    let t = tables();
    let cards = card_table();
    {
        let mut s = held_state(4007);
        let mut pool = pool_with(vec![
            entry(1000001, Some(1), None, 1, 4),
            entry(1000048, Some(1), None, 2, 4),
        ]);
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut rng = crate::offers::OfferRng::new(1);
        apply_fate_pick_effects(
            &t, &mut s, 69, 2, Some(&mut pool), Some(&cards), &mut hand, &[], &mut exp, 1,
            &mut rng,
        )
        .unwrap();
        assert_eq!(exp, 4, "pick pays -1 exp");
        assert_eq!(hand.len(), 1);
        assert!(cards.get(hand[0]).unwrap().name.contains("云剑"));
        assert_eq!(cards.realm(hand[0]), 2);
        let mut s2 = held_state(4007);
        let mut pool2 = pool_with(vec![entry(1000048, Some(1), None, 2, 4)]);
        let mut hand2 = Vec::new();
        let mut exp2 = 5;
        apply_fate_pick_effects(
            &t, &mut s2, 100, 2, Some(&mut pool2), Some(&cards), &mut hand2, &[], &mut exp2, 1,
            &mut crate::offers::OfferRng::new(1),
        )
        .unwrap();
        assert_eq!((exp2, hand2.len()), (5, 0));
    }
    {
        let mut s = held_state(4008);
        let mut pool = pool_with(vec![entry(47, Some(1), None, 4, 4)]);
        let mut hand = Vec::new();
        let mut exp = 5;
        apply_fate_pick_effects(
            &t, &mut s, 16, 4, Some(&mut pool), Some(&cards), &mut hand, &[], &mut exp, 1,
            &mut crate::offers::OfferRng::new(1),
        )
        .unwrap();
        assert_eq!(exp, 4);
        assert_eq!(hand, vec![47]);
    }
    {
        let mut s = held_state(4009);
        let mut pool = pool_with(vec![entry(16, None, None, 5, 4)]);
        let mut hand = Vec::new();
        let mut exp = 5;
        apply_fate_pick_effects(
            &t, &mut s, 57, 5, Some(&mut pool), Some(&cards), &mut hand, &[], &mut exp, 2,
            &mut crate::offers::OfferRng::new(1),
        )
        .unwrap();
        assert_eq!(exp, 4, "exp still paid");
        assert!(hand.is_empty(), "sect-filtered draw leaves hand empty");
    }
    {
        let mut s = held_state(4012);
        let mut pool = pool_with(vec![entry(7, None, None, 4, 4)]);
        let mut hand = Vec::new();
        let mut exp = 5;
        apply_fate_pick_effects(
            &t, &mut s, 120, 4, Some(&mut pool), Some(&cards), &mut hand, &[], &mut exp, 2,
            &mut crate::offers::OfferRng::new(1),
        )
        .unwrap();
        assert_eq!(hand, vec![7]);
    }
    {
        let mut s = held_state(4016);
        let mut pool = pool_with(vec![entry(70, None, None, 2, 4)]);
        let mut hand = Vec::new();
        let mut exp = 5;
        apply_fate_pick_effects(
            &t, &mut s, 145, 2, Some(&mut pool), Some(&cards), &mut hand, &[], &mut exp, 1,
            &mut crate::offers::OfferRng::new(1),
        )
        .unwrap();
        assert_eq!(hand, vec![70]);
    }
    {
        let mut s = held_state(4017);
        let mut pool = pool_with(vec![entry(5, None, None, 4, 4)]);
        let mut hand = Vec::new();
        let mut exp = 5;
        apply_fate_pick_effects(
            &t, &mut s, 150, 4, Some(&mut pool), Some(&cards), &mut hand, &[], &mut exp, 1,
            &mut crate::offers::OfferRng::new(1),
        )
        .unwrap();
        assert_eq!(exp, 4);
        assert!(hand.is_empty());
    }
    {
        let mut s = held_state(4015);
        let mut pool = pool_with(vec![entry(1000001, Some(1), None, 1, 4)]);
        let mut hand = Vec::new();
        let mut exp = 5;
        apply_fate_pick_effects(
            &t, &mut s, 146, 2, Some(&mut pool), Some(&cards), &mut hand, &[], &mut exp, 1,
            &mut crate::offers::OfferRng::new(1),
        )
        .unwrap();
        assert_eq!(exp, 5);
        assert!(hand.is_empty());
        assert_eq!(s.physique_cap_bonus, 0, "4015 physique cap +1 lands on select, not repeated on pick");
    }
    {
        let mut s = held_state(4007);
        let mut hand = Vec::new();
        let mut exp = 5;
        assert!(matches!(
            apply_fate_pick_effects(
                &t, &mut s, 69, 2, None, Some(&cards), &mut hand, &[], &mut exp, 1,
                &mut crate::offers::OfferRng::new(1),
            ),
            Err(crate::global_env::GlobalError::Unmodeled(_))
        ));
        assert_eq!(exp, 5, "error path must not pay exp");
    }
}

#[test]
fn fate_4014_prefers_most_frequent_element() {
    let t = tables();
    let cards = card_table();
    let mut s = held_state(4014);
    let mut pool = pool_with(vec![
        entry(17, Some(3), None, 1, 4),
        entry(7000009, Some(3), None, 1, 4),
    ]);
    let grid = vec![198, 198, 17, 0];
    let mut hand = Vec::new();
    let mut exp = 5;
    apply_fate_pick_effects(
        &t, &mut s, 128, 1, Some(&mut pool), Some(&cards), &mut hand, &grid, &mut exp, 3,
        &mut crate::offers::OfferRng::new(1),
    )
    .unwrap();
    assert_eq!(exp, 4);
    assert_eq!(hand.len(), 1);
    assert!(
        cards.get(hand[0]).unwrap().name.contains("火灵"),
        "most-frequent element (fire) must win, got {:?}",
        hand
    );
}

#[test]
fn use_2005_transforms_every_hand_card() {
    let t = tables();
    let cards = card_table();
    let mut s = held_state(2005);
    assert_eq!(t.strategy(2005).unwrap().count_param, Some(2));
    let mut pool = pool_with(vec![
        entry(1000001, Some(1), None, 1, 4),
        entry(1000048, Some(1), None, 2, 4),
    ]);
    let mut hand = vec![1010001, 1000048];
    let (mut chance, mut life, mut extra, mut exp) = (0, 100, 0, 0);
    let mut grid: Vec<i64> = vec![0; 3];
    use_with(
        &t, &mut s, 5, 2005, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid,
        Some(&mut pool), Some(&cards), None, 1, 1, &mut crate::offers::OfferRng::new(1),
    )
    .unwrap();
    assert_eq!(hand.len(), 2, "hand size unchanged");
    assert_ne!(hand[0], 1000001, "exclude source even after a merge");
    assert_ne!(hand[1], 1000048);
    for &card in &hand {
        assert_eq!(cards.realm(card), 1);
        assert_eq!(cards.get(card).unwrap().sect, Some(1));
        assert_eq!(crate::cards::card_star(card), 1);
    }
    assert!(pool.entries.iter().all(|e| e.remaining == 4));
    let faces = super::transforms::hand_faces(&cards, 2, Some(7), 4, false);
    assert!(faces.contains(&11000011) && faces.contains(&11000008));
    assert!(faces.iter().all(|&c| cards.realm(c) <= 4));
    assert_eq!(s.counters.get(&2005), Some(&1));
    s.note_seen(&hand, &[]);
    assert!(s.seen_base_cards.contains(&1000001) && s.seen_base_cards.contains(&1000048));
    for &card in &hand {
        if !matches!(card, 1000001 | 1000048) {
            assert!(!s.seen_base_cards.contains(&card));
        }
    }
    let mut s2 = held_state(2005);
    let mut hand2: Vec<i64> = Vec::new();
    let mut pool2 = pool_with(vec![entry(1000001, Some(1), None, 1, 4)]);
    assert!(matches!(
        use_with(
            &t, &mut s2, 5, 2005, &mut chance, &mut life, &mut extra, &mut hand2, &mut exp,
            &mut grid, Some(&mut pool2), Some(&cards), None, 1, 1,
            &mut crate::offers::OfferRng::new(1),
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    let mut s3 = held_state(2005);
    s3.counters.insert(2005, 2);
    let mut hand3 = vec![1000001];
    let mut pool3 = pool_with(vec![entry(1000048, Some(1), None, 2, 4)]);
    assert!(matches!(
        use_with(
            &t, &mut s3, 5, 2005, &mut chance, &mut life, &mut extra, &mut hand3, &mut exp,
            &mut grid, Some(&mut pool3), Some(&cards), None, 1, 1,
            &mut crate::offers::OfferRng::new(1),
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
}

#[test]
fn use_16020_and_16023_rightmost_career_transforms() {
    let t = tables();
    let cards = card_table();
    assert_eq!(t.strategy(16020).unwrap().count_param, Some(2));
    assert_eq!(t.strategy(16023).unwrap().count_param, Some(2));
    {
        let mut s = held_state(16020);
        let mut pool = pool_with(vec![entry(1000001, Some(1), None, 1, 4)]);
        let mut hand = vec![1000001, 2000003, 1000001];
        let (mut chance, mut life, mut extra, mut exp) = (0, 100, 0, 0);
        let mut grid: Vec<i64> = vec![0; 3];
        use_with(
            &t, &mut s, 5, 16020, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid,
            Some(&mut pool), Some(&cards), None, 1, 1, &mut crate::offers::OfferRng::new(1),
        )
        .unwrap();
        assert_eq!(cards.get(hand[1]).unwrap().sect, Some(1));
        assert_eq!(cards.realm(hand[1]), 1);
        assert_eq!(crate::cards::card_star(hand[1]), 1);
        assert_eq!(pool.entries[0].remaining, 4);
        let exact = super::transforms::hand_faces(&cards, 2, None, 5, true);
        assert!(exact.contains(&4000108), "S10 风雷涌动 even with 39001");
        assert_eq!(hand[0], 1000001);
        assert_eq!(s.counters.get(&16020), Some(&5));
        s.note_seen(&hand, &[]);
        assert!(s.seen_base_cards.contains(&2000003));
        if hand[1] != 1000001 {
            assert!(!s.seen_base_cards.contains(&hand[1]));
        }
        let mut hand2 = hand.clone();
        let mut pool2 = pool_with(vec![entry(1000001, Some(1), None, 1, 4)]);
        assert!(matches!(
            use_with(
                &t, &mut s, 6, 16020, &mut chance, &mut life, &mut extra, &mut hand2, &mut exp,
                &mut grid, Some(&mut pool2), Some(&cards), None, 1, 1,
                &mut crate::offers::OfferRng::new(1),
            ),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
        let mut s2 = held_state(16020);
        let mut hand3 = vec![1000001];
        let mut pool3 = pool_with(vec![entry(1000001, Some(1), None, 1, 4)]);
        assert!(matches!(
            use_with(
                &t, &mut s2, 5, 16020, &mut chance, &mut life, &mut extra, &mut hand3, &mut exp,
                &mut grid, Some(&mut pool3), Some(&cards), None, 1, 1,
                &mut crate::offers::OfferRng::new(1),
            ),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
    }
    {
        let mut s = held_state(16023);
        let mut pool = pool_with(vec![
            entry(1000001, Some(1), None, 1, 4),
            entry(2000003, None, Some(1), 1, 4),
            entry(1010001, Some(1), None, 1, 4),
        ]);
        assert!(cards.contains(1010001), "2-star tier must exist");
        let mut hand = vec![2000003];
        let (mut chance, mut life, mut extra, mut exp) = (0, 100, 0, 0);
        let mut grid: Vec<i64> = vec![0; 3];
        use_with(
            &t, &mut s, 5, 16023, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid,
            Some(&mut pool), Some(&cards), None, 1, 1, &mut crate::offers::OfferRng::new(1),
        )
        .unwrap();
        assert_eq!(hand[0], 1010001, "2-star tier (+10000)");
        assert_eq!(pool.remaining_total(), 12);
    }
}

#[test]
fn use_23074_and_26003_transforms() {
    let t = tables();
    let cards = card_table();
    assert_eq!(t.strategy(23074).unwrap().count_param, Some(3));
    assert_eq!(t.strategy(26003).unwrap().count_param, Some(1));
    {
        let mut s = held_state(23074);
        let mut pool = pool_with(vec![entry(7000009, Some(3), None, 1, 4)]);
        let mut hand = vec![1000001, 1000001, 1000001];
        let (mut chance, mut life, mut extra, mut exp) = (0, 100, 0, 0);
        let mut grid: Vec<i64> = vec![0; 3];
        use_with(
            &t, &mut s, 5, 23074, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid,
            Some(&mut pool), Some(&cards), None, 5, 3, &mut crate::offers::OfferRng::new(1),
        )
        .unwrap();
        assert_eq!(hand.len(), 3);
        assert_eq!(hand.iter().filter(|&&c| matches!(c, 7000009 | 7000010)).count(), 1);
        assert_eq!(pool.entries[0].remaining, 4);
        for (source, realm) in [(7010068, 1), (2000013, 5)] {
            let mut state = held_state(23074);
            let mut empty = pool_with(vec![]);
            let mut h = vec![source];
            use_with(
                &t, &mut state, 12, 23074, &mut chance, &mut life, &mut extra, &mut h,
                &mut exp, &mut grid, Some(&mut empty), Some(&cards), None, 5, 3,
                &mut crate::offers::OfferRng::new(2),
            ).unwrap();
            assert_eq!(cards.realm(h[0]), realm);
            assert_eq!(crate::cards::card_star(h[0]), 1);
            assert!(cards.get(h[0]).unwrap().name.contains("火灵"));
            assert_eq!(state.counters[&23074], 12);
        }
        let mut s2 = held_state(23074);
        let mut hand2: Vec<i64> = Vec::new();
        let mut pool2 = pool_with(vec![entry(7000009, Some(3), None, 1, 4)]);
        assert!(matches!(
            use_with(
                &t, &mut s2, 5, 23074, &mut chance, &mut life, &mut extra, &mut hand2, &mut exp,
                &mut grid, Some(&mut pool2), Some(&cards), None, 1, 3,
                &mut crate::offers::OfferRng::new(1),
            ),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
    }
    {
        let mut s = held_state(26003);
        // Source: 1010001 (2-star, realm 1, sect 1). Pool candidate:
        // another sect-1 realm-1 card whose 2-star exists.
        assert!(cards.contains(1010001));
        let alt = 1000002;
        let mut pool = pool_with(vec![entry(alt, Some(1), None, 1, 4)]);
        if cards.contains(alt + 10_000) {
            let mut hand = vec![1010001];
            let (mut chance, mut life, mut extra, mut exp) = (0, 100, 0, 0);
            let mut grid: Vec<i64> = vec![0; 3];
            use_with(
                &t, &mut s, 5, 26003, &mut chance, &mut life, &mut extra, &mut hand, &mut exp,
                &mut grid, Some(&mut pool), Some(&cards), None, 1, 1,
                &mut crate::offers::OfferRng::new(1),
            )
            .unwrap();
            assert_eq!(hand[0], alt + 10_000, "star 2 preserved");
            assert_eq!(cards.realm(hand[0]), 1, "realm preserved");
        } else {
            let mut hand = vec![1010001];
            let (mut chance, mut life, mut extra, mut exp) = (0, 100, 0, 0);
            let mut grid: Vec<i64> = vec![0; 3];
            use_with(
                &t, &mut s, 5, 26003, &mut chance, &mut life, &mut extra, &mut hand, &mut exp,
                &mut grid, Some(&mut pool), Some(&cards), None, 1, 1,
                &mut crate::offers::OfferRng::new(1),
            )
            .unwrap();
            assert_eq!(cards.realm(hand[0]), 1);
            assert_eq!(cards.get(hand[0]).unwrap().sect, Some(1));
        }
        let mut s2 = held_state(26003);
        let mut hand2 = vec![2000003];
        let mut pool2 = pool_with(vec![entry(1000001, Some(1), None, 1, 4)]);
        let (mut chance, mut life, mut extra, mut exp) = (0, 100, 0, 0);
        let mut grid: Vec<i64> = vec![0; 3];
        use_with(
            &t, &mut s2, 5, 26003, &mut chance, &mut life, &mut extra, &mut hand2, &mut exp,
            &mut grid, Some(&mut pool2), Some(&cards), None, 1, 1,
            &mut crate::offers::OfferRng::new(1),
        ).unwrap();
        assert_eq!(hand2, [2000003]);
        assert_eq!(pool2.remaining_total(), 4);
        assert_eq!(s2.counters[&26003], 5);
        hand2.clear();
        assert!(matches!(
            use_with(
                &t, &mut s2, 7, 26003, &mut chance, &mut life, &mut extra, &mut hand2, &mut exp,
                &mut grid, Some(&mut pool2), Some(&cards), None, 1, 1,
                &mut crate::offers::OfferRng::new(1),
            ),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
    }
}

#[test]
fn use_26003_preserves_source_star_with_ranked_scroll_stock() {
    let cards = card_table();
    let scroll = 4_020_119; // 奇招之卷 adds the three-star face to the pile.
    for source in [4_000_045, 4_010_045, 4_020_045, 4_000_119] {
        let mut pool = pool_with(vec![entry(4_000_027, Some(2), None, 2, 3)]);
        pool.add_scroll_copies(scroll, 2, Some(&cards)).unwrap();
        pool.unlock(2, None, 5);
        let before = serde_json::to_value(&pool).unwrap();
        let mut state = held_state(26003);
        let mut hand = [source];
        apply_transform_cooldown(
            &mut state, 15, 26003, &mut hand, Some(&mut pool), Some(&cards), 5, 2,
            &mut crate::offers::OfferRng::new(1),
        ).unwrap();

        state.note_seen(&hand, &[]);
        assert!(state.seen_base_cards.contains(&crate::cards::base_id(source)));
        assert!(!state.seen_base_cards.contains(&crate::cards::base_id(hand[0])));
        assert_eq!(cards.realm(hand[0]), cards.realm(source));
        assert_eq!(crate::cards::card_star(hand[0]), crate::cards::card_star(source));
        assert_eq!(serde_json::to_value(&pool).unwrap(), before, "stock, pile order and RNG");
        if source == 4_000_119 {
            // The only same-realm stock is the source family. Generate a different card.
            assert_ne!(crate::cards::base_id(hand[0]), source);
        } else {
            assert_eq!(crate::cards::base_id(hand[0]), 4_000_119);
        }
    }
}

#[test]
fn use_26003_checks_the_resulting_realm_when_stock_is_empty() {
    let cards = card_table();
    // 梦•灵气灌注 changes realm with its ID suffix, unlike ordinary cards.
    assert_eq!((cards.realm(1_000_067), cards.realm(1_010_067)), (1, 2));
    let mut pool = pool_with(vec![]);
    for seed in 0..64 {
        let mut hand = [1_010_001];
        apply_transform_cooldown(
            &mut held_state(26003), 15, 26003, &mut hand, Some(&mut pool), Some(&cards), 5, 1,
            &mut crate::offers::OfferRng::new(seed),
        ).unwrap();
        assert_ne!(hand[0], 1_010_001);
        assert_eq!(crate::cards::card_star(hand[0]), 2);
        assert_eq!(cards.realm(hand[0]), 1, "seed {seed} produced {}", hand[0]);
    }
}

#[test]
fn use_26003_samples_live_copies_without_depleting_them() {
    let cards = card_table();
    let mut pool = pool_with(vec![
        entry(4_000_044, Some(2), None, 5, 1),
        entry(4_000_041, Some(2), None, 5, 0),
    ]);
    pool.add_scroll_copies(4_020_119, 3, Some(&cards)).unwrap();
    pool.unlock(2, None, 5);
    let before = serde_json::to_value(&pool).unwrap();
    for seed in 0..16 {
        let expected = if crate::offers::OfferRng::new(seed).below(4) == 0 { 4_010_044 } else { 4_010_119 };
        let mut hand = [4_000_041, 4_010_045, 2_000_003];
        apply_transform_cooldown(
            &mut held_state(26003), 15, 26003, &mut hand, Some(&mut pool), Some(&cards), 5, 2,
            &mut crate::offers::OfferRng::new(seed),
        ).unwrap();
        assert_eq!(hand, [4_000_041, expected, 2_000_003]);
    }
    assert_eq!(serde_json::to_value(&pool).unwrap(), before);
}

#[test]
fn prop_31012_clamps_and_dedups_and_26003_preserves_pool_and_invariants() {
    let t = tables();
    let cards = card_table();
    let sample_cards = [
        0,
        215, // hidden / non-normal
        1_000_001,
        1_010_001,
        1_020_001,
        1_000_040,
        1_010_040,
        1_020_040,
        1_010_026,
        1_020_026,
        4_020_045,
        4_000_119, // hidden special
    ];
    let mut rng = crate::offers::OfferRng::new(0x3101_2600);
    for trial in 0..64 {
        let mut opp = Vec::new();
        for _ in 0..8 {
            opp.push(sample_cards[rng.below(sample_cards.len())]);
        }
        let mut expected = Vec::new();
        for &c in &opp {
            if super::use_effects::is_normal_keyword_card(&cards, c) {
                let star = crate::cards::card_star(c).min(2);
                let clamped = crate::cards::base_id(c) + (star - 1) * 10_000;
                if cards.contains(clamped) && !expected.contains(&clamped) {
                    expected.push(clamped);
                }
            }
        }
        let mut st = held_state(31012);
        let (mut hand, mut exp, mut life) = (vec![], 10i64, 100i64);
        let mut grid = vec![0i64; 8];
        let res = super::picker::apply_picker_use_guarded(
            &t, &mut st, 4, 31012, &mut life, &mut hand, &mut exp, &mut grid,
            None, Some(&cards), None, 4, 1, &mut crate::offers::OfferRng::new(trial), &opp,
        );
        if expected.is_empty() {
            assert!(res.is_err());
            assert_eq!(exp, 10);
        } else {
            res.unwrap();
            let cands = st.pending_card_pick.unwrap().candidates;
            assert_eq!(cands, expected, "trial {trial}: 31012 clamped candidate mismatch");
            assert!(cands.iter().all(|&c| crate::cards::card_star(c) <= 2));
            assert_eq!(exp, 9);
        }
    }

    // 26003 invariants: pool JSON bit-identical, realm & star preserved, family changed, other slots untouched.
    let sources = [4_000_045, 4_010_045, 4_020_045, 4_000_044, 4_010_044, 4_000_119];
    for trial in 0..48 {
        let mut pool = pool_with(vec![
            entry(4_000_044, Some(2), None, 5, (trial % 3) as i64),
            entry(4_000_041, Some(2), None, 5, ((trial / 3) % 3) as i64),
        ]);
        if (trial & 1) != 0 {
            pool.add_scroll_copies(4_020_119, 2, Some(&cards)).unwrap();
        }
        pool.unlock(2, None, 5);
        let before = serde_json::to_value(&pool).unwrap();
        let src = sources[trial % sources.len()];
        let mut hand = [2_000_003, src, 2_000_006];
        apply_transform_cooldown(
            &mut held_state(26003), 15, 26003, &mut hand, Some(&mut pool), Some(&cards), 5, 2,
            &mut crate::offers::OfferRng::new(trial as u64 + 1),
        ).unwrap();
        assert_eq!(serde_json::to_value(&pool).unwrap(), before, "trial {trial}: 26003 mutated pool");
        assert_eq!((hand[0], hand[2]), (2_000_003, 2_000_006));
        assert_eq!(cards.realm(hand[1]), cards.realm(src));
        assert_eq!(crate::cards::card_star(hand[1]), crate::cards::card_star(src));
        assert_ne!(crate::cards::base_id(hand[1]), crate::cards::base_id(src));
    }
}

#[test]
fn use_23052_win_gated_grid_upgrade() {
    let t = tables();
    let cards = card_table();
    assert_eq!(t.strategy(23052).unwrap().other_params, vec![4]);
    assert!(t.strategy(23052).unwrap().count_param.is_none());
    let mut s = held_state(23052);
    let (mut chance, mut life, mut extra, mut exp) = (0, 100, 0, 0);
    s.wins_23052 = 3;
    let mut grid = vec![1000001, 0, 0];
    let mut hand: Vec<i64> = Vec::new();
    assert!(matches!(
        use_with(
            &t, &mut s, 5, 23052, &mut chance, &mut life, &mut extra, &mut hand, &mut exp,
            &mut grid, None, Some(&cards), None, 1, 1, &mut crate::offers::OfferRng::new(1),
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    assert_eq!(grid[0], 1000001);
    s.wins_23052 = 4;
    use_with(
        &t, &mut s, 5, 23052, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid,
        None, Some(&cards), None, 1, 1, &mut crate::offers::OfferRng::new(1),
    )
    .unwrap();
    assert_eq!(grid[0], 1010001);
    assert!(s.used_23052);
    s.wins_23052 = 99;
    assert!(matches!(
        use_with(
            &t, &mut s, 5, 23052, &mut chance, &mut life, &mut extra, &mut hand, &mut exp,
            &mut grid, None, Some(&cards), None, 1, 1, &mut crate::offers::OfferRng::new(1),
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    let mut s2 = held_state(23052);
    s2.wins_23052 = 6;
    let mut grid2 = vec![0, 0, 0];
    let mut hand2: Vec<i64> = Vec::new();
    assert!(matches!(
        use_with(
            &t, &mut s2, 5, 23052, &mut chance, &mut life, &mut extra, &mut hand2, &mut exp,
            &mut grid2, None, Some(&cards), None, 1, 1, &mut crate::offers::OfferRng::new(1),
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
}

#[test]
fn post_battle_7038_upgrades_lv1_palm_only() {
    let cards = card_table();
    let s = held_state(7038);
    let mut grid = vec![4000004, 4010004, 1000001];
    apply_post_battle_7038(&s, Some(&cards), &mut grid);
    assert_eq!(grid, vec![4010004, 4010004, 1000001]);
    let plain = XianMoState::default();
    let mut grid2 = vec![4000004];
    apply_post_battle_7038(&plain, Some(&cards), &mut grid2);
    assert_eq!(grid2, vec![4000004]);
}

#[test]
fn post_battle_7011_adjacent_sword_draws() {
    let cards = card_table();
    {
        let s = held_state(7011);
        let mut pool = pool_with(vec![
            entry(1000001, Some(1), None, 1, 4),
            entry(1000022, Some(1), None, 2, 4),
        ]);
        let grid = vec![19, 1000001, 1000022];
        let mut hand = Vec::new();
        let mut exp = 3;
        apply_post_battle_7011(
            &s, Some(&cards), Some(&mut pool), &grid, &mut hand, &mut exp,
            &mut crate::offers::OfferRng::new(1),
        );
        assert_eq!(exp, 2, "cloud adjacent pays 1");
        assert_eq!(hand.len(), 1);
        assert!(cards.get(hand[0]).unwrap().name.contains("云剑"));
    }
    {
        let s = held_state(7011);
        let mut pool = pool_with(vec![
            entry(1000001, Some(1), None, 1, 4),
            entry(1000022, Some(1), None, 2, 4),
        ]);
        let grid = vec![1000022, 19, 1000001];
        let mut hand = Vec::new();
        let mut exp = 3;
        apply_post_battle_7011(
            &s, Some(&cards), Some(&mut pool), &grid, &mut hand, &mut exp,
            &mut crate::offers::OfferRng::new(1),
        );
        assert_eq!(exp, 1, "both sides fire: -2");
        assert_eq!(hand.len(), 2);
    }
    {
        let s = held_state(7011);
        let mut pool = pool_with(vec![entry(1000001, Some(1), None, 1, 4)]);
        let grid = vec![1000001, 2000003, 19];
        let mut hand = Vec::new();
        let mut exp = 3;
        apply_post_battle_7011(
            &s, Some(&cards), Some(&mut pool), &grid, &mut hand, &mut exp,
            &mut crate::offers::OfferRng::new(1),
        );
        assert_eq!(exp, 3);
        assert!(hand.is_empty());
    }
    {
        // Battle-window projection has no observed pool; the exp pay
        // still lands, only the draw is skipped.
        let s = held_state(7011);
        let grid = vec![1000022, 19, 1000001];
        let mut hand = Vec::new();
        let mut exp = 3;
        apply_post_battle_7011(
            &s, Some(&cards), None, &grid, &mut hand, &mut exp,
            &mut crate::offers::OfferRng::new(1),
        );
        assert_eq!(exp, 1, "both neighbors pay without a pool");
        assert!(hand.is_empty());
    }
    {
        // Inclusive cap: hand 12 pays once (cloud), hand 13 skips; 29001 raises cap to 16.
        let s = held_state(7011);
        let grid = vec![1000022, 19, 1000001];
        let mut hand = vec![1000001; 10];
        let mut exp = 3;
        apply_post_battle_7011(
            &s, Some(&cards), None, &grid, &mut hand, &mut exp,
            &mut crate::offers::OfferRng::new(1),
        );
        assert_eq!(exp, 1, "hand 10 under base cap 12 pays both");
        let mut hand = vec![1000001; 12];
        let mut exp = 3;
        apply_post_battle_7011(
            &s, Some(&cards), None, &grid, &mut hand, &mut exp,
            &mut crate::offers::OfferRng::new(1),
        );
        assert_eq!(exp, 2, "hand 12 at cap pays cloud once, crazy blocked");
        let mut hand = vec![1000001; 13];
        let mut exp = 3;
        apply_post_battle_7011(
            &s, Some(&cards), None, &grid, &mut hand, &mut exp,
            &mut crate::offers::OfferRng::new(1),
        );
        assert_eq!(exp, 3, "hand 13 over cap skips both");
        let mut s = held_state(7011);
        s.strategies.push(XianMoSelection {
            id: 2,
            pendings: vec![29001],
            selected: 29001,
        });
        let mut hand = vec![1000001; 14];
        let mut exp = 3;
        apply_post_battle_7011(
            &s, Some(&cards), None, &grid, &mut hand, &mut exp,
            &mut crate::offers::OfferRng::new(1),
        );
        assert_eq!(exp, 1, "29001 cap 16 lets hand 14 pay both");
    }
}

#[test]
fn select_8006_grant_transform_and_upgrade() {
    let t = tables();
    let cards = card_table();
    assert_eq!(t.strategy(8006).unwrap().effect_round, Some(9));
    assert!(check_selectable(&t, t.strategy(8006).unwrap()).is_ok());
    let mut state = XianMoState {
        npc_display: vec![(8, 1)],
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![8006, 8004, 8001, 8],
            selected: 0,
        }],
        ..Default::default()
    };
    let mut pool = pool_with(vec![entry(1000001, Some(1), None, 1, 4)]);
    let mut hand = Vec::new();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut exp = 5;
    apply_select(
        &t, &mut state, 1, 0, Some(&mut pool), Some(&cards), &mut hand, &[], &mut chance, &mut life,
        &mut extra, &mut exp, 1, None,
    )
    .unwrap();
    assert_eq!(exp, 4);
    assert_eq!(hand.len(), 1);
    assert!((430..=434).contains(&hand[0]));
    assert_eq!(state.pet8006_base, hand[0]);
    let tracked = state.pet8006_base;
    let mut grid: Vec<i64> = vec![0; 8];
    let mut life2 = 100;
    let mut extra2 = 0;
    let mut exp2 = 0;
    let mut chance2 = 3;
    let mut rng = crate::offers::OfferRng::new(1);
    fire_round_start(
        &t, &mut state, 2_000_004, 2, Some(&mut pool), Some(&cards), &mut hand, &mut grid,
        &mut life2, &mut extra2, &mut exp2, &mut chance2, 1, None, &mut rng,
    )
    .unwrap();
    assert_eq!(hand.len(), 1);
    assert!((430..=434).contains(&hand[0]));
    assert_ne!(hand[0], tracked, "round start transforms to another pet");
    assert_eq!(state.pet8006_base, hand[0]);
    let row = t.strategy(8006).unwrap().clone();
    fire_effect_round(
        &row, Some(&mut pool), Some(&cards), &mut hand, &mut grid, &mut extra2, &mut exp2,
        &mut chance2, 1, None, 2,
    )
    .unwrap();
    assert_eq!(hand[0], state.pet8006_base + 10_000);
}

#[test]
fn select_4045_arms_and_23039_realm_draws() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = XianMoState {
            npc_display: vec![(4, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![4045, 4003, 4005, 4],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = pool_with(vec![entry(1000001, Some(1), None, 1, 4)]);
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 5;
        apply_select(
            &t, &mut state, 1, 0, Some(&mut pool), Some(&cards), &mut hand, &[], &mut chance, &mut life,
            &mut extra, &mut exp, 1, None,
        )
        .unwrap();
        assert_eq!(state.daoyun_4045_remaining, 2);
    }
    {
        let s = held_state(23039);
        assert_eq!(t.strategy(23039).unwrap().count_param, Some(3));
        let mut pool = pool_with(vec![
            entry(1000048, Some(1), None, 2, 4),
            entry(1000001, Some(1), None, 1, 4),
        ]);
        let mut hand = Vec::new();
        let mut exp = 5;
        apply_23039_breakthrough(
            &t, &s, 2, Some(&mut pool), Some(&cards), &mut hand, &mut exp,
            &mut crate::offers::OfferRng::new(1),
        )
        .unwrap();
        assert_eq!(exp, 2);
        assert_eq!(hand.len(), 3);
        assert!(hand.iter().all(|&c| cards.realm(c) == 2));
        let mut pool2 = pool_with(vec![entry(1000048, Some(1), None, 2, 4)]);
        let mut hand2 = Vec::new();
        let mut exp2 = 5;
        apply_23039_breakthrough(
            &t, &s, 5, Some(&mut pool2), Some(&cards), &mut hand2, &mut exp2,
            &mut crate::offers::OfferRng::new(1),
        )
        .unwrap();
        assert_eq!((exp2, hand2.len()), (5, 0));
    }
}

#[test]
fn hand_cap_and_7106_self_half() {
    let t = tables();
    assert_eq!(
        effective_hand_cap(Some(&t), &held_state(4001)),
        12
    );
    assert_eq!(
        effective_hand_cap(Some(&t), &held_state(23049)),
        22
    );
    assert_eq!(
        effective_hand_cap(Some(&t), &held_state(29001)),
        16
    );
    {
        let mut s = held_state(23049);
        s.strategies.push(XianMoSelection {
            id: 2,
            pendings: vec![29001, 2001, 2002, 2],
            selected: 29001,
        });
        assert_eq!(effective_hand_cap(Some(&t), &s), 26);
    }
    assert_eq!(t.strategy(23049).unwrap().other_params, vec![10]);
    assert_eq!(t.strategy(29001).unwrap().other_params, vec![4]);
    let cards = card_table();
    let mut s = held_state(7106);
    assert_eq!(t.strategy(7106).unwrap().count_param, Some(1));
    let (mut chance, mut life, mut extra, mut exp) = (0, 100, 0, 0);
    let mut hand: Vec<i64> = Vec::new();
    let mut grid: Vec<i64> = vec![0; 3];
    use_with(
        &t, &mut s, 5, 7106, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid,
        None, Some(&cards), None, 1, 1, &mut crate::offers::OfferRng::new(1),
    )
    .unwrap();
    assert_eq!(hand, vec![1, 1]);
    assert_eq!(s.counters.get(&7106), Some(&1));
    assert!(matches!(
        use_with(
            &t, &mut s, 6, 7106, &mut chance, &mut life, &mut extra, &mut hand, &mut exp,
            &mut grid, None, Some(&cards), None, 1, 1, &mut crate::offers::OfferRng::new(1),
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
}

#[test]
fn normal_new_batch_selectable_and_breakthrough_available() {
    let t = tables();
    for id in [23039, 23049, 8006, 4045, 29001] {
        assert!(
            check_selectable(&t, t.strategy(id).unwrap()).is_ok(),
            "check_selectable for {id} must pass"
        );
    }
    let levels = vec![
        crate::levels::LevelInfo { level: 1, need_exp: None, base_max_hp: 0 },
        crate::levels::LevelInfo { level: 2, need_exp: Some(9), base_max_hp: 0 },
        crate::levels::LevelInfo { level: 3, need_exp: Some(21), base_max_hp: 0 },
        crate::levels::LevelInfo { level: 4, need_exp: Some(36), base_max_hp: 0 },
        crate::levels::LevelInfo { level: 5, need_exp: Some(55), base_max_hp: 0 },
    ];
    let s = held_state(29001);
    assert!(xianmo_breakthrough_available(Some(&t), &s, 1, 0, &levels, 3));
    assert!(xianmo_breakthrough_available(Some(&t), &s, 2, 0, &levels, 5));
    assert!(xianmo_breakthrough_available(Some(&t), &s, 3, 0, &levels, 8));
    assert!(xianmo_breakthrough_available(Some(&t), &s, 4, 0, &levels, 11));
    assert!(!xianmo_breakthrough_available(Some(&t), &s, 1, 0, &levels, 2));
    let cards = card_table();
    let mut s2 = held_state(23049);
    let mut pool = pool_with(vec![entry(1000001, Some(1), None, 1, 4)]);
    let mut hand: Vec<i64> = Vec::new();
    let mut grid: Vec<i64> = vec![0; 8];
    let (mut life, mut extra, mut chance) = (100, 0, 0);
    let mut exp = 5;
    let mut rng = crate::offers::OfferRng::new(1);
    fire_round_start(
        &t, &mut s2, 1_000_005, 5, Some(&mut pool), Some(&cards), &mut hand, &mut grid, &mut life,
        &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
    )
    .unwrap();
    assert_eq!(exp, 4);
    fire_round_start(
        &t, &mut s2, 1_000_005, 5, Some(&mut pool), Some(&cards), &mut hand, &mut grid, &mut life,
        &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
    )
    .unwrap();
    assert_eq!(exp, 4, "idempotent per round");
}
