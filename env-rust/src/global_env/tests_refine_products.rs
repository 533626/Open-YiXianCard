fn product_result(result: RefineResult) -> GlobalAction {
    GlobalAction::RefineProductWithResult {
        hand_index: 0,
        result,
    }
}

fn refine_product(m: &mut MatchState) {
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 })
        .unwrap();
}

#[test]
fn refine_products_287_and_385_keep_only_the_attachment_next_round() {
    let mut m = attached(10801);
    m.seats[0].hand = vec![287, 287, 287, 287, 385, 385];
    for (grid, expected) in [
        (0, None),
        (1_010_016, Some(1_000_016)),
        (1_000_026, Some(1_000_016)),
        (5_020_001, Some(5_000_001)),
    ] {
        m.seats[0].grid[0] = grid;
        refine_product(&mut m);
        assert_eq!(m.seats[0].perms.get("20055").copied(), expected);
    }
    let speed = |m: &MatchState| m.seat_speed_for(&m.seats[0], &m.seats[0].grid, m.round);
    let before = speed(&m);
    refine_product(&mut m);
    refine_product(&mut m);
    assert_eq!(speed(&m), before + 6);
    assert_eq!(m.seats[0].perms.get("20078"), Some(&1));
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert!(!m.seats[0].perms.contains_key("10012"));
    assert!(!m.seats[0].perms.contains_key("20078"));
    assert_eq!(m.seats[0].perms.get("20055"), Some(&5_000_001));
}

#[test]
fn treasure_map_uses_free_then_life_payment_and_triggers_loss_hooks() {
    let mut m = attached(10810);
    hold(&mut m, 0, 30019);
    let s = &mut m.seats[0];
    s.talents = vec![18, 19];
    s.first_replace_free = true;
    s.blood_loss_counter = 17;
    s.chance = 3;
    s.life = 20;
    s.hand = vec![99_000_004, 99_010_004];
    let action = GlobalAction::ReplaceTreasureMap {
        hand_index: 0,
        reward: 1_000_001,
    };
    m.step(0, action.clone()).unwrap();
    assert_eq!((m.seats[0].life, m.seats[0].chance), (20, 3));
    assert_eq!(m.seats[0].xian_mo.talent18_used_round, m.round);
    m.step(0, action).unwrap();
    let s = &m.seats[0];
    assert_eq!((s.life, s.chance, s.blood_loss_counter), (18, 3, 1));
    assert_eq!(s.hand.len(), 3);
    assert_eq!(&s.hand[..2], &[1_000_001, 1_000_001]);
}

#[test]
fn refine_products_zong_leaf_only_grants_a_single_battle_499() {
    let mut m = attached(10811);
    let max_hp = m.seats[0].extra_max_hp;
    m.seats[0].hand = vec![300, 10_300, 20_300];
    for total in [10, 30, 70] {
        refine_product(&mut m);
        assert_eq!(m.seats[0].perms.get("499"), Some(&total));
        assert_eq!(m.seats[0].extra_max_hp, max_hp);
    }
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert!(!m.seats[0].perms.contains_key("499"));
}

#[test]
fn refine_products_347_tracks_private_dream_coral_even_above_three() {
    let mut m = attached(10808);
    let old = serde_json::to_value(&m.seats[0]).unwrap();
    assert!(old.get("dreamCoral").is_none());
    assert_eq!(
        serde_json::from_value::<SeatState>(old)
            .unwrap()
            .dream_coral,
        0
    );
    m.seats[0].dream_coral = 3;
    m.seats[0].hand = vec![347];
    refine_product(&mut m);
    assert_eq!(serde_json::to_value(&m.seats[0]).unwrap()["dreamCoral"], 4);
    m.seats[1].dream_coral = 2;
    m.sanitize_clone_for_seat(0, 10809).unwrap();
    assert_eq!(m.seats[0].dream_coral, 4);
    assert_eq!(m.seats[1].dream_coral, 0);
}

#[test]
fn refine_products_384_targets_an_upgradable_board_career_only() {
    let mut m = attached(10802);
    m.seats[0].grid = vec![1_000_001, 5_000_001, 5_010_002, 5_020_001, 0];
    m.seats[0].hand = vec![384, 384, 384, 5_000_002];
    for grid_index in [0, 3, 4, 5] {
        assert!(m
            .step(0, product_result(RefineResult::Upgrade { grid_index }))
            .is_err());
    }
    assert_eq!(m.seats[0].refine_count, 0);
    m.step(0, product_result(RefineResult::Upgrade { grid_index: 2 }))
        .unwrap();
    assert_eq!(m.seats[0].grid[2], 5_020_002);
    refine_product(&mut m);
    assert_eq!(m.seats[0].grid[1], 5_010_001);
    m.seats[0].grid[1] = 0;
    refine_product(&mut m);
    assert_eq!(m.seats[0].hand, [5_000_002]);
    assert_eq!(m.seats[0].grid[0], 1_000_001);
}

#[test]
fn refine_products_366_requires_live_target_and_triggers_actual_loss_for_both_seats() {
    let mut m = attached(10803);
    hold(&mut m, 0, 30002);
    hold(&mut m, 1, 30002);
    m.seats[0].life = 5;
    m.seats[1].life = 3;
    m.seats[2].eliminated = true;
    m.seats[3].life = 0;
    m.seats[0].hand = vec![366, 366];
    assert!(m
        .step(0, GlobalAction::RefineProduct { hand_index: 0 })
        .is_err());
    for target_seat in [2, 3, SEAT_COUNT] {
        assert!(m
            .step(
                0,
                product_result(RefineResult::Life {
                    target_seat,
                    gain: true
                })
            )
            .is_err());
    }
    assert_eq!(m.seats[0].hand, [366, 366]);
    m.step(
        0,
        product_result(RefineResult::Life {
            target_seat: 1,
            gain: false,
        }),
    )
    .unwrap();
    assert_eq!((m.seats[0].life, m.seats[1].life), (2, 1));
    assert_eq!(m.seats[0].xian_mo.counters.get(&30002), Some(&3));
    assert_eq!(m.seats[1].xian_mo.counters.get(&30002), Some(&2));
    assert_eq!(m.seats[0].xian_mo.temp_datas.get(&30002), Some(&0));
    m.step(
        0,
        product_result(RefineResult::Life {
            target_seat: 0,
            gain: true,
        }),
    )
    .unwrap();
    assert_eq!(m.seats[0].life, 4);
    assert_eq!(m.seats[0].xian_mo.counters.get(&30002), Some(&4));
}

#[test]
fn refine_products_386_requires_four_other_sect_cards_of_the_printed_realm() {
    let mut m = attached(10804);
    for (product, reward) in [(386, 1_000_039), (10_386, 1_000_042)] {
        m.seats[0].hand = vec![product];
        let exp = m.seats[0].exp;
        assert!(m
            .step(0, GlobalAction::RefineProduct { hand_index: 0 })
            .is_err());
        for cards in [vec![reward; 3], vec![4_000_034; 4], vec![1_000_001; 4]] {
            assert!(m
                .step(0, product_result(RefineResult::Cards { cards }))
                .is_err());
        }
        assert_eq!(m.seats[0].hand, [product]);
        assert_eq!(m.seats[0].exp, exp);
        let action = product_result(RefineResult::Cards {
            cards: vec![reward; 4],
        });
        let encoded = serde_json::to_string(&action).unwrap();
        m.step(0, serde_json::from_str(&encoded).unwrap()).unwrap();
        assert_eq!(m.seats[0].hand, [reward; 4]);
        assert_eq!(m.seats[0].exp, exp - 3);
    }
}

#[test]
fn refine_products_inheritance_checks_all_five_elements_and_leaves_stock_untouched() {
    let mut m = attached(10805);
    let stock = m.pools[0].as_ref().unwrap().remaining_total();
    let exp = m.seats[0].exp;
    for (product, reward) in [
        (450, 7_000_001),
        (451, 7_000_006),
        (452, 7_000_003),
        (453, 7_000_009),
        (454, 7_000_011),
    ] {
        m.seats[0].hand = vec![product];
        let wrong = if product == 450 { 7_000_006 } else { 7_000_001 };
        assert!(m
            .step(
                0,
                product_result(RefineResult::Cards { cards: vec![wrong] })
            )
            .is_err());
        m.step(
            0,
            product_result(RefineResult::Cards {
                cards: vec![reward],
            }),
        )
        .unwrap();
        assert_eq!(m.seats[0].hand, [reward]);
        assert_eq!(m.seats[0].exp, exp);
        assert_eq!(m.pools[0].as_ref().unwrap().remaining_total(), stock);
    }
}

#[test]
fn refine_products_explicit_herb_range_is_checked_before_consumption() {
    let mut m = attached(10806);
    for (product, key) in [(9_010_008, "10011"), (9_010_022, "10018")] {
        m.seats[0].hand = vec![product, product];
        for value in [-1, 2] {
            assert!(m
                .step(0, product_result(RefineResult::Herb { value }))
                .is_err());
        }
        m.step(0, product_result(RefineResult::Herb { value: 0 }))
            .unwrap();
        assert!(!m.seats[0].perms.contains_key(key));
        m.step(0, product_result(RefineResult::Herb { value: 1 }))
            .unwrap();
        assert_eq!(m.seats[0].perms.get(key), Some(&1));
    }
}

#[test]
fn refine_products_demon_fruit_draws_only_unlocked_huashen_at_every_star() {
    let mut m = attached(10807);
    m.seats[0].hand = vec![9_000_025];
    refine_product(&mut m);
    assert!(m.seats[0].hand.is_empty());
    m.seats[0].level = 5;
    for (product, count) in [(9_000_025, 1), (9_010_025, 2), (9_020_025, 3)] {
        m.seats[0].hand = vec![product];
        let exp = m.seats[0].exp;
        let life = m.seats[0].life;
        refine_product(&mut m);
        assert_eq!(m.seats[0].hand.len(), count);
        assert!(m.seats[0]
            .hand
            .iter()
            .all(|&id| m.cards.as_ref().unwrap().realm(id) == 5));
        assert_eq!(m.seats[0].life, life - 15);
        assert_eq!(m.seats[0].exp, exp + 2 - count as i64);
    }
}
