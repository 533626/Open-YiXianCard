fn baijia_cat() -> MatchState {
    let mut cfg = config(129);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    cfg.roster[0] = ProfileId::new(1_000_004, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    m.phase = GamePhase::Arrange;
    let s = &mut m.seats[0];
    s.talents = vec![129];
    s.chance = 1;
    s.hand = vec![1_000_001];
    m
}

#[test]
fn baijia_curiosity_grants_one_replacement_without_an_extra_pool_draw() {
    let mut m = baijia_cat();
    let stock = |m: &MatchState| m.pools[0].as_ref().unwrap().remaining_for_seat(1, None);
    let mut expected = stock(&m);
    let n = expected.get_mut(&1_000_001).unwrap();
    *n -= 3;
    m.seats[0].xian_mo.prefer_realm_remaining = 2;
    m.seats[0].xian_mo.prefer_realm_round = m.round;
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    let s = &m.seats[0];
    assert_eq!((s.chance, s.curiosity_triggers, s.hand.len()), (1, 1, 1));
    assert_eq!(s.xian_mo.prefer_realm_remaining, 2);
    assert_eq!(stock(&m), expected);
    let table = m.cards.as_ref().unwrap();
    let mut buckets = [false; 3];
    for seed in 0..512 {
        let id = curiosity::reward(table, 10_033, 3, seed, false);
        assert_ne!(crate::cards::base_id(id), 33);
        assert_eq!(crate::cards::card_star(id), 1);
        if (34..=37).contains(&id) {
            buckets[0] = true;
        } else {
            let c = table.get(id).unwrap();
            assert!((1..=3).contains(&c.realm));
            match c.subcategory {
                2 => buckets[1] = true,
                3 => buckets[2] = true,
                _ => panic!("bad reward {id}"),
            }
        }
    }
    assert_eq!(buckets, [true; 3]);
}

#[test]
fn baijia_curiosity_checks_early_and_late_refunds_and_final_catnip() {
    let mut m = baijia_cat();
    m.seats[0].hand = vec![6_000_002];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].curiosity_triggers, 0);
    let s = &mut m.seats[0];
    s.curiosity_triggers = 8;
    s.received_catnip_by_exchange = false;
    s.chance = 1;
    s.hand = vec![155];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, [34]);
    assert_eq!(m.seats[0].chance, 4);
    assert!(m.seats[0].received_catnip_by_exchange);
    m.seats[0].chance = 1;
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].chance, 0);
    assert_eq!(m.seats[0].curiosity_triggers, 9);
}

#[test]
fn no_season_curiosity_matches_baijia_replacement_and_deferred_refunds() {
    let mut cfg = config(1290);
    cfg.season_mechanism = NO_SEASON_MECHANISM;
    cfg.roster[0] = ProfileId::new(1_000_004, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    m.phase = GamePhase::Arrange;
    let s = &mut m.seats[0];
    s.talents = vec![104, 129];
    s.chance = 1;
    s.hand = vec![22];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].curiosity_triggers, 1);
    assert_eq!(m.seats[0].hand.len(), 1);
    assert_eq!(m.seats[0].chance, 8);
    let s = &mut m.seats[0];
    s.curiosity_triggers = 8;
    s.received_catnip_by_exchange = false;
    s.chance = 1;
    s.hand = vec![155];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, [34]);
    assert_eq!(m.seats[0].chance, 4);
    assert!(m.seats[0].received_catnip_by_exchange);
}
