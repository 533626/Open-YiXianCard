#[test]
fn scheduled_cards_match_manual_and_default_choices_before_on_or_after_due_round() {
    let tables = tables();
    let cards = card_table();
    let pool = pool_season10();
    for (id, due, card, count, cost) in [
        (7004, 10, 3, 2, 2),
        (15016, 13, 46, 2, 2),
        (3009, 10, 10_349, 1, 1),
        (9001, 15, 171, 1, 5),
        (9002, 15, 172, 1, 1),
        (16007, 13, 3_000_013, 1, 1),
        (32010, 12, 468, 1, 1),
    ] {
        for selected in [due - 1, due, due + 1] {
            for default in [false, true] {
                let offer = XianMoSelection {
                    id: i64::from(selected) - i64::from(default),
                    pendings: vec![id],
                    selected: 0,
                };
                let mut state = XianMoState {
                    suan_ni: default.then(|| offer.clone()),
                    strategies: vec![offer],
                    ..Default::default()
                };
                let mut stock = pool.clone();
                let mut hand = vec![];
                let mut grid = [0];
                let (mut chance, mut life, mut hp, mut exp) = (3, 100, 0, 11);
                let mut rng = crate::offers::OfferRng::new(23);
                let conditional = matches!(id, 16007 | 32010);
                if !default {
                    apply_select(
                        &tables,
                        &mut state,
                        selected,
                        0,
                        Some(&mut stock),
                        Some(&cards),
                        &mut hand,
                        &grid,
                        &mut chance,
                        &mut life,
                        &mut hp,
                        &mut exp,
                        5,
                        Some(2),
                    )
                    .unwrap();
                    assert_eq!(hand.len(), if selected < due { 0 } else { count });
                }
                for r in [
                    selected,
                    due.max(selected),
                    due.max(selected),
                    due.max(selected) + 1,
                ] {
                    fire_round_start(
                        &tables,
                        &mut state,
                        2_000_004,
                        r,
                        Some(&mut stock),
                        Some(&cards),
                        &mut hand,
                        &mut grid,
                        &mut life,
                        &mut hp,
                        &mut exp,
                        &mut chance,
                        5,
                        Some(2),
                        &mut rng,
                    )
                    .unwrap();
                    let expected = if r < due { 0 } else { count };
                    assert_eq!(
                        hand,
                        vec![card; expected],
                        "id={id}, round={r}, auto={default}"
                    );
                    assert_eq!(exp, if r < due { 11 } else { 11 - cost });
                    let counter = if conditional && r < due {
                        None
                    } else {
                        Some(expected as i64)
                    };
                    assert_eq!(state.counters.get(&id).copied(), counter);
                    assert_eq!(
                        stock.remaining_total(),
                        pool.remaining_total() + if conditional { 4 - expected as i64 } else { 0 }
                    );
                    assert_eq!(chance, if id == 16007 { 6 } else { 3 });
                }
            }
        }
    }
}

#[test]
fn scheduled_cards_pool_guarantee_recognizes_starred_hand_and_grid() {
    let t = tables();
    let cards = card_table();
    let template = pool_season10();
    for (mut hand, grid) in [(vec![3_010_013], vec![0]), (vec![], vec![3_020_013])] {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 13,
                pendings: vec![16007],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut stock = template.clone();
        let original = hand.clone();
        let mut exp = 11;
        apply_select(
            &t,
            &mut state,
            13,
            0,
            Some(&mut stock),
            Some(&cards),
            &mut hand,
            &grid,
            &mut 0,
            &mut 100,
            &mut 0,
            &mut exp,
            5,
            Some(2),
        )
        .unwrap();
        assert_eq!(hand, original);
        assert_eq!(exp, 11);
        assert_eq!(stock.remaining_total(), template.remaining_total() + 4);
        assert_eq!(state.counters.get(&16007), Some(&1));
    }
}

#[test]
fn scheduled_cards_guarantee_debits_locked_or_live_stock_and_keeps_direct_fallback() {
    let t = tables();
    let cards = card_table();
    let row = t.strategy(32010).unwrap();
    for level in [1, 5] {
        let mut pool = crate::card_pool::CardPool::from_entries(vec![], 72);
        pool.unlock(2, None, level);
        pool.add_copies(468, 4, Some(&cards)).unwrap();
        let mut hand = vec![];
        let mut exp = 12;
        let mut state = XianMoState::default();
        for _ in 0..2 {
            round::settle_selected_cards(
                &mut state,
                row,
                12,
                Some(&mut pool),
                &mut hand,
                &[],
                &mut exp,
            );
        }
        assert_eq!(hand, [468]);
        assert_eq!(exp, 11);
        assert_eq!(pool.remaining_total(), 3);
        if level == 1 {
            assert_eq!(pool.draw_by_card_id(468, 5), None);
            pool.unlock(2, None, 5);
        }
        for _ in 0..3 {
            assert_eq!(pool.draw_by_card_id(468, 5), Some(468));
        }
        assert_eq!(pool.draw_by_card_id(468, 5), None);
        for attached in [true, false] {
            let mut state = XianMoState::default();
            let mut hand = vec![];
            round::settle_selected_cards(
                &mut state,
                row,
                12,
                attached.then_some(&mut pool),
                &mut hand,
                &[],
                &mut exp,
            );
            assert_eq!(hand, [468]);
            assert_eq!(pool.remaining_total(), 0);
        }
    }
}

#[test]
fn jicard_draws_once_from_stock_for_manual_and_default_selections() {
    let t = tables();
    let cards = card_table();
    for row in t
        .strategies
        .iter()
        .filter(|r| r.is_available && r.category == "JiCard")
    {
        let id = row.id;
        let card = row.other_params[0];
        let due = row.other_params[2] as u32;
        let added = matches!(id, 17047 | 17070);
        for default in [false, true] {
            let offer = XianMoSelection {
                id: 1,
                pendings: vec![id],
                selected: 0,
            };
            let mut state = XianMoState {
                suan_ni: default.then(|| offer.clone()),
                strategies: vec![offer],
                ..Default::default()
            };
            let mut pool = crate::card_pool::CardPool::from_entries(vec![], 72);
            let level = if default { 1 } else { 5 };
            pool.unlock(row.sect.unwrap(), None, level);
            if !added {
                pool.add_copies(card, 8, Some(&cards)).unwrap();
            }
            // JiCard draws even when a starred copy is already held.
            let mut hand = vec![card + 10_000];
            let mut exp = 10;
            if !default {
                apply_select(
                    &t,
                    &mut state,
                    1,
                    0,
                    Some(&mut pool),
                    Some(&cards),
                    &mut hand,
                    &[],
                    &mut 0,
                    &mut 100,
                    &mut 0,
                    &mut exp,
                    level,
                    None,
                )
                .unwrap();
            }
            let mut rng = crate::offers::OfferRng::new(23);
            for round in [2, due - 1, due, due, due + 1] {
                fire_round_start(
                    &t,
                    &mut state,
                    2_000_004,
                    round,
                    Some(&mut pool),
                    Some(&cards),
                    &mut hand,
                    &mut [],
                    &mut 100,
                    &mut 0,
                    &mut exp,
                    &mut 0,
                    level,
                    None,
                    &mut rng,
                )
                .unwrap();
                let drawn = i64::from(id != 17036 && round >= due);
                assert_eq!(state.temp_datas[&id], drawn);
                assert_eq!(state.counters[&id], i64::from(row.effect_round.unwrap()));
                assert_eq!(
                    pool.remaining_total(),
                    8 - drawn,
                    "id={id}, default={default}"
                );
                assert_eq!(exp, 10 - drawn);
                assert_eq!(hand.len(), 1 + drawn as usize);
                assert_eq!(hand[0], card + 10_000);
                if drawn == 1 {
                    assert_eq!(hand[1], card);
                }
            }
        }
    }
}

#[test]
fn scheduled_cards_ronghui_only_fires_on_the_due_round_including_same_round_choice() {
    let t = tables();
    let cards = card_table();
    let pool = pool_season10();
    for selected in [8, 9, 10] {
        for default in [false, true] {
            let mut stock = pool.clone();
            let offer = XianMoSelection {
                id: i64::from(selected) - i64::from(default),
                pendings: vec![17010],
                selected: 0,
            };
            let mut state = XianMoState {
                suan_ni: default.then(|| offer.clone()),
                strategies: vec![offer],
                ..Default::default()
            };
            let mut hand = vec![];
            let mut exp = 12;
            if !default {
                if selected == 9 {
                    assert!(apply_select(
                        &t,
                        &mut state,
                        selected,
                        0,
                        None,
                        Some(&cards),
                        &mut hand,
                        &[],
                        &mut 0,
                        &mut 100,
                        &mut 0,
                        &mut exp,
                        5,
                        None
                    )
                    .is_err());
                    assert_eq!(state.strategies[0].selected, 0);
                    assert_eq!(exp, 12);
                    assert!(hand.is_empty());
                }
                apply_select(
                    &t,
                    &mut state,
                    selected,
                    0,
                    Some(&mut stock),
                    Some(&cards),
                    &mut hand,
                    &[],
                    &mut 0,
                    &mut 100,
                    &mut 0,
                    &mut exp,
                    5,
                    None,
                )
                .unwrap();
                assert_eq!(hand.len(), usize::from(selected == 9));
            }
            for r in [selected, 9.max(selected), 9.max(selected), 11] {
                fire_round_start(
                    &t,
                    &mut state,
                    2_000_004,
                    r,
                    Some(&mut stock),
                    Some(&cards),
                    &mut hand,
                    &mut [],
                    &mut 100,
                    &mut 0,
                    &mut exp,
                    &mut 0,
                    5,
                    None,
                    &mut crate::offers::OfferRng::new(5),
                )
                .unwrap();
                let paid = i64::from(selected <= 9 && r >= 9);
                assert_eq!(state.counters.get(&17010), Some(&paid));
                assert_eq!(hand, vec![130; paid as usize]);
                assert_eq!(exp, 12 - paid);
                assert_eq!(stock.remaining_total(), pool.remaining_total() + 4 * paid);
            }
        }
    }
}

#[test]
fn scheduled_cards_late_pool_check_and_r16_upgrade_are_not_extra_grants() {
    let t = tables();
    let cards = card_table();
    for (id, card, exp_after) in [(16007, 3_000_013, 10), (6018, 1_000_057, 9)] {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 14,
                pendings: vec![id],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let (mut hand, mut grid) = (vec![], [card]);
        let (mut life, mut hp, mut exp, mut chance) = (100, 0, 10, 3);
        apply_select(
            &t,
            &mut state,
            14,
            0,
            Some(&mut pool),
            Some(&cards),
            &mut hand,
            &grid,
            &mut chance,
            &mut life,
            &mut hp,
            &mut exp,
            5,
            Some(2),
        )
        .unwrap();
        assert_eq!(exp, exp_after);
        assert_eq!(state.counters.get(&id), Some(&1));
        if id == 16007 {
            assert!(hand.is_empty());
            grid[0] = 0;
        } else {
            assert_eq!(hand, [card]);
        }
        let mut rng = crate::offers::OfferRng::new(27);
        for round in [15, 16, 16, 17] {
            fire_round_start(
                &t,
                &mut state,
                1_000_001,
                round,
                Some(&mut pool),
                Some(&cards),
                &mut hand,
                &mut grid,
                &mut life,
                &mut hp,
                &mut exp,
                &mut chance,
                5,
                Some(2),
                &mut rng,
            )
            .unwrap();
            assert_eq!(exp, exp_after);
            if id == 6018 {
                let expected = card + if round >= 16 { 10_000 } else { 0 };
                assert_eq!(hand, [expected]);
                assert_eq!(grid, [expected]);
            } else {
                assert!(hand.is_empty());
            }
        }
    }
}
