// Focused no-season receipts via the public economy/wave interface.
#[test]
fn replacement_spends_free_then_chance_then_physique_and_stops() {
    let mut cfg = config(270);
    cfg.roster[0] = ProfileId::new(4_000_006, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
    m.begin_round_economy(&wave).unwrap();
    let s = &mut m.seats[0];
    s.talents = vec![18, 270];
    s.hand = vec![2, 3, 4, 5];
    s.chance = 1;
    s.first_replace_free = true;
    s.physique_noheal = 4;
    s.perms.insert(PHYSIQUE.into(), 6);
    for (paid, n, chance, body) in [(2, 1, 1, 6), (3, 1, 0, 6), (4, 1, 0, 1), (5, 0, 0, 1)] {
        wave[0].replace_cards = vec![paid];
        assert_eq!(m.apply_replace_wave(&wave).unwrap()[0], n);
        let s = &m.seats[0];
        assert_eq!((s.chance, s.effective_physique()), (chance, body));
        assert!(!s.first_replace_free);
    }
    assert_eq!(m.seats[0].physique_noheal, 1);
    assert!(m.seats[0].hand.contains(&5));
    assert_eq!(m.pending_round_invalid, 0);
}

#[test]
fn same_realm_and_surprise_deplete_only_the_actors_pool() {
    let mut cfg = config(141);
    cfg.roster[0] = ProfileId::new(2_000_005, 7).unwrap();
    cfg.roster[1] = ProfileId::new(1_000_004, 5).unwrap();
    let mut m = attached_economy_match(cfg);
    let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
    m.begin_round_economy(&wave).unwrap();
    let s = &mut m.seats[0];
    s.talents = vec![104, 141];
    s.first_replace_free = true;
    s.level = 3;
    s.hand = vec![20_022];
    s.chance = 1;
    let s = &mut m.seats[1];
    s.hand = vec![2];
    s.chance = 1;
    let pool = |m: &MatchState, i: usize| {
        let s = &m.seats[i];
        m.pools[i]
            .as_ref()
            .unwrap()
            .remaining_for_seat(s.profile.character_id / 1_000_000, s.pool_career())
    };
    let old = [pool(&m, 0), pool(&m, 1)];
    wave[0].replace_cards = vec![20_022];
    wave[1].replace_cards = vec![2];
    assert_eq!(m.apply_replace_wave(&wave).unwrap()[..2], [1, 1]);
    assert_eq!(m.seats[0].chance, 7);
    assert!(!m.seats[0].first_replace_free);
    assert_eq!(m.cards.as_ref().unwrap().realm(m.seats[0].hand[0]), 3);
    assert_eq!(m.seats[1].curiosity_triggers, 1);
    assert_eq!(m.seats[1].chance, 1);
    assert_eq!(m.seats[0].hand.len(), 1);
    let mut stock0 = old[0].clone();
    *stock0.get_mut(&m.seats[0].hand[0]).unwrap() -= 1;
    assert_eq!(pool(&m, 0), stock0);
    // Seat 1's curiosity reward is generated 1-for-1 without drawing from the pool.
    assert_eq!(m.seats[1].hand.len(), 1);
    let reward1 = m.seats[1].hand[0];
    let card1 = m.cards.as_ref().unwrap().get(reward1).unwrap();
    assert!(
        (33..=37).contains(&crate::cards::base_id(reward1))
            || card1.subcategory == crate::cards::SUBCAT_ARTIFACT
            || card1.subcategory == crate::cards::SUBCAT_PET
    );
    let mut stock1 = old[1].clone();
    let debit = crate::cards::replace_pool_debit(m.cards.as_ref().unwrap(), 2, m.config.season_mechanism);
    if debit > 0 {
        let key = crate::cards::pool_key(m.cards.as_ref().unwrap(), 2, m.config.season_mechanism);
        *stock1.get_mut(&key).unwrap() -= debit;
    }
    assert_eq!(pool(&m, 1), stock1);
    assert_eq!(m.pending_round_invalid, 0);
}

#[test]
fn reverse_face_replacement_debits_only_the_shared_base() {
    let mut cfg = config(778);
    cfg.roster[0] = ProfileId::new(2_000_001, 7).unwrap();
    let mut m = attached_economy_match(cfg);
    let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
    m.begin_round_economy(&wave).unwrap();
    m.seats[0].career_id = Some(7);
    m.pools[0].as_mut().unwrap().unlock(2, Some(7), 1);
    let stock = |m: &MatchState| m.pools[0].as_ref().unwrap().remaining_for_seat(2, Some(7));
    let mut expected = stock(&m);
    assert!(!expected.contains_key(&11_000_004));
    m.seats[0].hand = vec![11_010_004];
    wave[0].replace_cards = m.seats[0].hand.clone();
    assert_eq!(m.apply_replace_wave(&wave).unwrap()[0], 1);
    *expected.get_mut(&11_000_003).unwrap() -= 2;
    *expected.get_mut(&m.seats[0].hand[0]).unwrap() -= 1;
    assert_eq!(stock(&m), expected);
}

#[test]
fn fallback_uses_the_unmodified_normal_loss_curve() {
    let mut m = MatchState::new(config(912)).unwrap();
    for round in [1, 9, 10, 14] {
        for hp in [0, 1, 5, 6, 20, 21, 30, 31, 500] {
            let loss = yixian_engine::replay::LifeSettleDetail::base_for_normal_round(round, hp);
            m.seats[1].life = 100;
            let dealt = m
                .apply_battle_outcome(1, false, hp as f64, round as u32, Some(0))
                .unwrap();
            assert_eq!(dealt, loss);
            assert_eq!(m.seats[1].life, 100 - loss);
        }
    }
}

#[test]
fn battle_consumes_resolved_innate_and_only_the_owners_learned_swords() {
    use yixian_engine::PlayerSide;
    let mut cfg = config(189);
    cfg.roster[0] = ProfileId::new(1_000_006, 2).unwrap();
    cfg.roster[1] = ProfileId::new(3_000_002, 3).unwrap();
    let mut m = attached_economy_match(cfg);
    m.begin_round_economy(&vec![SeatPlan::default(); SEAT_COUNT])
        .unwrap();
    let learned = m.seats[0].xian_mo.wujian_learned.clone();
    assert_eq!(learned.len(), 3);
    assert!(!m
        .build_battle_fixture(0, 1, PlayerSide::P1)
        .unwrap()
        .players
        .p1
        .talent_card_params
        .contains_key("189"));
    m.seats[0].talents.push(192);
    for (element, variant) in crate::talents::INNATE_MARKS {
        m.seats[1].innate_element = Some(element.into());
        let fighters = m
            .build_battle_fixture(0, 1, PlayerSide::P1)
            .unwrap()
            .players;
        assert_eq!(fighters.p1.talent_card_params["189"], learned);
        assert_eq!(fighters.p2.talents, vec![variant]);
        assert_eq!(m.seats[1].talents, vec![109]);
    }
    // Even a caller supplying an opponent snapshot cannot reveal their private lessons.
    let hypothetical = m
        .build_battle_fixture_with_seat_override(
            1,
            0,
            PlayerSide::P2,
            Some(&m.seats[1].grid),
            Some(&m.seats[0]),
        )
        .unwrap();
    assert!(!hypothetical
        .players
        .p2
        .talent_card_params
        .contains_key("189"));
}

#[test]
fn lifetime_loss_remainders_and_combat_grants_survive_settlement() {
    let mut cfg = config(151);
    cfg.roster[0] = ProfileId::new(4_000_001, 2).unwrap();
    cfg.roster[1] = ProfileId::new(1_000_002, 2).unwrap();
    let mut m = attached_economy_match(cfg);
    m.begin_round_economy(&vec![SeatPlan::default(); SEAT_COUNT])
        .unwrap();
    let table = m.talents.as_ref().unwrap();
    let step = table.get(151).unwrap().other_params[0];
    let blood = table.get(19).unwrap().other_params[0];
    let start = m.seats[0].chance;
    m.apply_life_damage(0, step - 1).unwrap();
    assert_eq!(m.seats[0].chance, start);
    m.apply_life_damage(0, step + 2).unwrap();
    assert_eq!(m.seats[0].chance, start + 2);
    assert_eq!(m.seats[0].loss_chance_counter, 1);

    m.seats[1].hand = vec![1_000_001; 12];
    m.apply_exact_battle_loss(1, 100 - blood, blood, None, false)
        .unwrap();
    assert_eq!(m.seats[1].hand.len(), 13);
    assert_eq!(m.seats[1].battle_field_grants, 1);
    let (sect, job) = crate::levels::natural_draws(m.round, m.seats[1].career_id.is_some());
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[1].hand.len(), 13 + sect + job);
    assert_eq!(m.seats[1].battle_field_grants, 0);
}

#[test]
fn public_shortfall_and_menu_share_two_separate_positive_discounts() {
    let mut m = attached_economy_match(config(10052));
    let need = crate::levels::need_exp_for(2, &m.levels).unwrap();
    for (seat, (ex, ph, shared, gap)) in [
        (1, 1, 0, 1),
        (2, 0, 0, 0),
        (0, 2, 0, 0),
        (0, 0, 2, 0),
        (1, 0, 1, 0),
        (0, 1, 1, 0),
        (-1, -3, -2, 2),
        (0, 0, 0, 2),
    ]
    .into_iter()
    .enumerate()
    {
        let s = &mut m.seats[seat];
        s.physique_noheal = need - 2;
        s.exp = need - 2;
        s.perms.insert(LESS_EXP.into(), ex);
        s.perms.insert(LESS_PHYSIQUE.into(), ph);
        s.perms.insert(LIN_ZHEN_DUN_WU.into(), shared);
        assert_eq!(m.breakthrough_shortfall(&m.seats[seat], m.round), Some(gap));
    }
    m.ensure_windows();
    for (seat, s) in m.seats.iter().enumerate() {
        assert_eq!(!s.talent_candidates.is_empty(), (1..=5).contains(&seat));
        assert_eq!((s.exp, s.effective_physique()), (need - 2, need - 2));
    }
    let mut seat = m.seats[0].clone();
    seat.level = crate::levels::LEVEL_HUA_SHEN;
    assert_eq!(m.breakthrough_shortfall(&seat, m.round), None);
    seat.perms.remove(PHYSIQUE_LIMIT);
    assert_eq!(seat.carried_physique(25), 25);
    seat.perms.insert(PHYSIQUE_LIMIT.into(), 0);
    assert_eq!(seat.carried_physique(25), 0);
}

#[test]
fn actual_hand_cap_is_inclusive_and_excess_converts_the_whole_batch() {
    let mut cfg = config(10044);
    cfg.roster[0] = ProfileId::new(1_000_003, 2).unwrap();
    cfg.roster[1] = ProfileId::new(1_000_003, 2).unwrap();
    let mut m = attached_economy_match(cfg);
    let cap = m.effective_hand_cap_for_seat(0);
    for i in 0..2 {
        m.seats[i].perms.insert(HAND_CAP_BONUS.into(), 2);
        let limit = m.effective_hand_cap_for_seat(i);
        assert_eq!(limit, cap + 2);
        m.seats[i].hand = vec![1_000_001; limit + i];
    }
    let (sect, job) = crate::levels::natural_draws(m.round, false);
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[0].hand.len(), cap + 2 + sect + job);
    assert_eq!(m.seats[1].hand.len(), cap + 3);
    assert_eq!(m.seats[1].exp - m.seats[0].exp, (sect + job) as i64);
}
