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

fn receipt_action(reward: i64, source: ReplaceSource) -> GlobalAction {
    GlobalAction::ReplaceWithResult { hand_index: 0, reward, source }
}

fn reject_receipt(m: &mut MatchState, reward: i64, source: ReplaceSource) {
    let before = m.seats[0].clone();
    let stock = serde_json::to_value(&m.pools[0]).unwrap();
    assert!(matches!(m.step(0, receipt_action(reward, source)), Err(GlobalError::IllegalAction(_))),
        "accepted {reward} from {source:?} for {:?}", before.hand);
    assert_eq!(m.seats[0], before);
    assert_eq!(serde_json::to_value(&m.pools[0]).unwrap(), stock);
}

#[test]
fn replace_receipt_all_voucher_tiers_preserve_the_printed_realm_and_pool() {
    use ReplaceSource::Generated;
    let mut template = baijia_cat();
    template.seats[0].career_id = Some(1);
    template.seats[0].chance = 3;
    template.pools[0].as_mut().unwrap().unlock(1, Some(1), 1);
    let cards = template.cards.as_ref().unwrap();
    let stock = serde_json::to_value(&template.pools[0]).unwrap();
    for level in 1..=6 {
        let ticket = 99_000_000 + (level - 1) * 10_000;
        let mut cases = vec![(ticket + 4, 7_010_001), (ticket + 5, cards.career_realm_ids(1, (level + 1).min(5))[0])];
        for i in 1..=3 {
            cases.push((ticket, ticket + i));
            let ids = match i {
                1 => cards.artifact_ids(),
                2 => cards.pet_ids(),
                _ => cards.sect_mishu_ids(1),
            };
            for realm in level..=(level + 1).min(6) {
                cases.push((ticket + i, *ids.iter().find(|&&id| cards.realm(id) == realm).unwrap()));
            }
        }
        for (old, reward) in cases {
            let mut m = template.clone();
            m.seats[0].hand = vec![old, 19];
            m.seats[0].xian_mo.armed_7081 = true;
            let encoded = serde_json::to_string(&receipt_action(reward, Generated)).unwrap();
            m.step(0, serde_json::from_str(&encoded).unwrap()).unwrap();
            let s = &m.seats[0];
            assert_eq!(s.hand, [19, reward]);
            assert_eq!(s.chance, 2);
            assert!(s.xian_mo.armed_7081);
            assert!(s.xian_mo.seen_base_cards.contains(&crate::cards::base_id(reward)));
            assert_eq!(serde_json::to_value(&m.pools[0]).unwrap(), stock);
        }
    }
}

#[test]
fn replace_receipt_rejects_bad_tiers_categories_sects_stars_and_unmodeled_cards() {
    use ReplaceSource::{Generated, Pool};
    let mut m = baijia_cat();
    m.seats[0].career_id = Some(1);
    m.seats[0].chance = 2;
    let foreign = m.cards.as_ref().unwrap().sect_mishu_ids(2)[0];
    for (old, reward) in [
        (99_000_000, 99_010_001), (99_000_000, 99_000_004),
        (99_000_001, 99_000_200), (99_000_001, 99_000_102), (99_010_001, 99_000_100),
        (99_000_001, 99_010_100), (99_000_002, 99_000_101), (99_000_003, foreign),
        (99_000_004, 0), (99_000_004, -1), (99_000_004, 999_999_999),
        (99_000_005, 3_000_004), (99_000_005, 2_000_001), (99_000_005, 2_010_004),
        (1_000_001, 1_000_002), (115, 116), (99_060_001, 99_000_105),
    ] {
        m.seats[0].hand = vec![old];
        reject_receipt(&mut m, reward, Generated);
    }
    m.seats[0].hand = vec![99_000_005];
    for missing in [None, Some(0)] {
        m.seats[0].career_id = missing;
        reject_receipt(&mut m, 2_000_004, Generated);
    }
    m.seats[0].career_id = Some(1);
    m.seats[0].hand = vec![99_000_001];
    reject_receipt(&mut m, 99_000_100, Pool);
    m.seats[0].chance = 1;
    reject_receipt(&mut m, 99_000_100, Generated); // 129 takes precedence.
    m.seats[0].chance = 0;
    reject_receipt(&mut m, 99_000_100, Generated);
}

#[test]
fn replace_receipt_painter_rules_and_refund_before_curiosity() {
    use ReplaceSource::Generated;
    let mut template = baijia_cat();
    template.seats[0].level = 3;
    template.seats[0].career_id = Some(1);
    template.pools[0].as_mut().unwrap().unlock(1, Some(1), 3);
    let stock = serde_json::to_value(&template.pools[0]).unwrap();
    for (old, reward, invalid) in [
        (6_000_009, 1_000_026, [1_000_001, 7_000_031, 1_010_026]),
        (6_000_010, 2_000_006, [6_000_007, 2_000_001, 2_000_012]),
        (6_000_015, 1_010_026, [1_000_026, 1_010_001, 7_010_031]),
    ] {
        let mut m = template.clone();
        let refund = old == 6_000_010;
        m.seats[0].chance = if refund { 1 } else { 2 };
        m.seats[0].hand = vec![old];
        for bad in invalid {
            reject_receipt(&mut m, bad, Generated);
        }
        m.step(0, receipt_action(reward, Generated)).unwrap();
        assert_eq!(m.seats[0].hand, [reward]);
        assert_eq!((m.seats[0].chance, m.seats[0].curiosity_triggers), (1, 0));
        assert_eq!(serde_json::to_value(&m.pools[0]).unwrap(), stock);
    }
}

#[test]
fn jade_s10_default_generates_the_preferred_element_even_when_exhausted() {
    let mut cfg = config(717);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    cfg.roster[0] = ProfileId::new(3_000_001, 1).unwrap();
    let mut template = attached_economy_match(cfg);
    template.phase = GamePhase::Arrange;
    template.seats[0].level = 2;
    template.seats[0].chance = 2;
    template.seats[0].hand = vec![7_000_109];
    template.seats[0].grid = vec![0, 7_000_006, 7_000_009];
    let career = template.seats[0].career_id;
    template.pools[0].as_mut().unwrap().unlock(3, career, 2);
    for empty in [false, true] {
        let mut m = template.clone();
        let table = m.cards.as_deref().unwrap();
        let water = table.star1_ids_where(|c| c.name.contains("水灵"));
        let pool = m.pools[0].as_mut().unwrap();
        if empty {
            for &id in &water {
                pool.delete_by_card_id(id, i64::MAX);
            }
        }
        let mut expected = pool.remaining_for_seat(3, None);
        *expected.get_mut(&7_000_109).unwrap() -= 3;
        m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        let reward = m.seats[0].hand[0];
        assert!(water.contains(&reward));
        assert!((1..=2).contains(&m.cards.as_deref().unwrap().realm(reward)));
        assert_eq!(m.pools[0].as_ref().unwrap().remaining_for_seat(3, None), expected);
    }
}

#[test]
fn replace_receipt_jade_source_controls_the_live_draw_and_element_preference() {
    use ReplaceSource::{Generated, Pool};
    let mut cfg = config(715);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    cfg.roster[0] = ProfileId::new(3_000_001, 1).unwrap();
    let mut template = attached_economy_match(cfg);
    template.phase = GamePhase::Arrange;
    let s = &mut template.seats[0];
    s.level = 2;
    s.hand = vec![7_000_109];
    s.grid = vec![7_000_014, 0, 7_000_009, 7_000_001];
    s.chance = 2;
    s.xian_mo.armed_7081 = true;
    template.pools[0].as_mut().unwrap().unlock(3, s.career_id, 2);
    let stock = |m: &MatchState| m.pools[0].as_ref().unwrap().remaining_for_seat(3, None);
    for source in [Generated, Pool] {
        let mut m = template.clone();
        for bad in [7_000_001, 7_000_060, 7_010_009] {
            reject_receipt(&mut m, bad, source);
        }
        let mut expected = stock(&m);
        *expected.get_mut(&7_000_109).unwrap() -= 3;
        *expected.get_mut(&7_000_009).unwrap() -= i64::from(source == Pool);
        m.step(0, receipt_action(7_000_009, source)).unwrap();
        assert_eq!(m.seats[0].hand, [7_000_009]);
        assert!(m.seats[0].xian_mo.armed_7081);
        assert_eq!(stock(&m), expected);
    }
    let mut empty = template.clone();
    let fire = empty.cards.as_deref().unwrap().star1_ids_where(|i| i.name.contains("火灵"));
    for id in fire {
        empty.pools[0].as_mut().unwrap().delete_by_card_id(id, i64::MAX);
    }
    reject_receipt(&mut empty, 7_000_009, Pool);
    reject_receipt(&mut empty, 7_000_001, Generated);
    empty.step(0, receipt_action(7_000_001, Pool)).unwrap();
    assert_eq!(empty.seats[0].hand, [7_000_001]);
}

#[test]
fn treasure_map_six_realms_use_only_the_recorded_card() {
    let mut m = baijia_cat();
    m.seats[0].chance = 7;
    let pool = serde_json::to_value(&m.pools[0]).unwrap();
    for tier in 0..6 {
        let source = 99_000_004 + 10_000 * tier;
        m.seats[0].hand = vec![source];
        let action = GlobalAction::ReplaceTreasureMap { hand_index: 0, reward: 7_010_001 };
        let encoded = serde_json::to_string(&action).unwrap();
        m.step(0, serde_json::from_str(&encoded).unwrap()).unwrap();
        let s = &m.seats[0];
        assert_eq!(s.hand, [7_010_001]);
        assert_eq!((s.chance, s.curiosity_triggers), (6 - tier, 0));
        assert_eq!(s.xian_mo.replaced_round, m.round);
        assert!(!s.first_replace_free);
        assert!(!s.perms.contains_key("10000"));
        assert_eq!(serde_json::to_value(&m.pools[0]).unwrap(), pool);
    }
}

#[test]
fn treasure_map_invalid_receipts_are_atomic() {
    let mut m = baijia_cat();
    m.seats[0].chance = 2;
    m.seats[0].hand = vec![99_010_004, 99_010_003, 1_000_001];
    let seat = m.seats[0].clone();
    let pool = serde_json::to_value(&m.pools[0]).unwrap();
    for (hand_index, reward) in [(0, 0), (0, -1), (0, 999_999_999), (1, 34), (2, 34), (3, 34)] {
        let action = GlobalAction::ReplaceTreasureMap { hand_index, reward };
        assert!(matches!(m.step(0, action), Err(GlobalError::IllegalAction(_))));
    }
    assert_eq!(m.seats[0], seat);
    assert_eq!(serde_json::to_value(&m.pools[0]).unwrap(), pool);
    m.seats[0].chance = 0;
    assert!(m.step(0, GlobalAction::ReplaceTreasureMap { hand_index: 0, reward: 34 }).is_err());
    assert_eq!(m.seats[0].hand, seat.hand);
}

#[test]
fn treasure_map_without_receipt_keeps_ordinary_exchange_fallback() {
    let mut m = baijia_cat();
    m.seats[0].chance = 2;
    m.seats[0].hand = vec![99_000_004];
    let mut pool = m.pools[0].clone().unwrap();
    let s = &m.seats[0];
    let expected = pool.exchange_ordinary(1, s.career_id, s.level, true);
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, [expected]);
    assert_eq!(m.seats[0].chance, 1);
    assert_eq!(serde_json::to_value(&m.pools[0]).unwrap(), serde_json::to_value(&pool).unwrap());
}

#[test]
fn treasure_map_curiosity_takes_priority_until_its_last_use() {
    let mut m = baijia_cat();
    m.seats[0].curiosity_triggers = 8;
    m.seats[0].hand = vec![99_050_004];
    let before = m.seats[0].clone();
    let action = GlobalAction::ReplaceTreasureMap { hand_index: 0, reward: 1_000_001 };
    assert!(matches!(m.step(0, action.clone()), Err(GlobalError::IllegalAction(_))));
    assert_eq!(m.seats[0], before);
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, [34]);
    assert_eq!((m.seats[0].chance, m.seats[0].curiosity_triggers), (1, 9));
    m.seats[0].hand = vec![99_050_004];
    m.step(0, action).unwrap();
    assert_eq!(m.seats[0].hand, [1_000_001]);
    assert_eq!((m.seats[0].chance, m.seats[0].curiosity_triggers), (0, 9));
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
