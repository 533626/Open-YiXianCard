// Character effects through the actual selection, refine and exchange actions.
fn role_match(character: i64) -> MatchState {
    let mut cfg = config(270);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    cfg.roster[0] = ProfileId::new(character, 1).unwrap();
    attached_economy_match(cfg)
}

#[test]
fn role_178_has_the_odd_round_exchange_on_the_opening_deal() {
    let mut m = role_match(4_000_003);
    assert_eq!(m.seats[0].talents, [178]);
    assert_eq!(m.seats[0].chance, 4);
    for (round, extra, speed) in [(2, 0, 3), (3, 1, 0)] {
        m.seats[0].chance = 0;
        m.phase = GamePhase::RoundSettle;
        m.settle_round().unwrap();
        assert_eq!(m.seats[0].chance, crate::levels::chance_income(round) + extra);
        assert_eq!(m.seat_speed_for(&m.seats[0], &[], round), speed);
    }
}

#[test]
fn role_109_can_draw_the_five_new_rotation_cards_from_personal_stock() {
    let start = role_match(3_000_002);
    for (element, id) in [
        ("wood", 7_000_112), ("fire", 7_000_113), ("earth", 7_000_114),
        ("water", 7_000_115), ("metal", 7_000_116),
    ] {
        let mut m = start.clone();
        let s = &mut m.seats[0];
        s.innate_element = Some(element.into());
        s.level = 4;
        s.exp = 55;
        s.hand.clear();
        s.talent_candidates = vec![66];
        let stock = (7_000_112..=7_000_116).map(|card_id| crate::card_pool::PoolEntry {
            card_id, remaining: 1, min_realm: 5, sect: Some(3), career: None, owner: None,
            name: card_id.to_string().into(),
        }).collect();
        m.pools[0] = Some(crate::card_pool::CardPool::from_entries(stock, 16));
        m.phase = GamePhase::TalentSelect;
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].hand, [id], "{element}");
        assert_eq!(m.pools[0].as_ref().unwrap().remaining_total(), 4);
    }
}

#[test]
fn role_rotating_elements_count_once_for_nourishment_and_affect_initiative() {
    let mut m = role_match(3_000_003);
    m.seats[0].talents = vec![133, 128];
    m.seats[0].grid = vec![7_010_112, 7_000_112, 7_020_113, 0];
    let s = &m.seats[0];
    let base = m.seat_speed_for(s, &[], 9);
    assert_eq!(m.seat_speed_for(s, &[7_010_112, 7_000_112], 9), base + 3);
    assert_eq!(m.seat_speed_for(s, &s.grid, 9), base);
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[0].nourish_accumulated_life, 2);
    m.seats[0].talents.push(278);
    let s = &m.seats[0];
    assert_eq!(m.seat_speed_for(s, &s.grid, 9), base + 3);
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[0].nourish_accumulated_life, 7);
}

#[test]
fn role_physique_resonance_stacks_on_actual_physique_cards_before_cap_growth() {
    let mut m = role_match(4_000_003);
    m.phase = GamePhase::Arrange;
    let s = &mut m.seats[0];
    s.hand = vec![10_000_005, 10_000_004, 10_000_004];
    s.talents = vec![258];
    s.talent_resonance_id = Some(102);
    s.xian_mo.strategies.push(strategy_pick(23060));
    s.physique_noheal = 1;
    s.perms.insert("10024".into(), 6);
    for (physique, cap) in [(1, 6), (5, 7), (8, 8)] {
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].physique_noheal, physique);
        assert_eq!(m.seats[0].perms["10024"], cap);
    }
}

#[test]
fn role_fixed_gifts_use_the_right_count_and_parameter_index() {
    // Exclude opening cards, realm-filtered draws and deferred death rewards.
    let base = role_match(1_000_001);
    for (talent, id, count, exp) in [
        (17, 1, 2, -1), (22, 2, 1, 0), (23, 3, 1, 0), (35, 5, 1, 0),
        (39, 6, 1, 0), (40, 7, 1, 0), (44, 8, 1, 0), (46, 9, 1, 0),
        (50, 10, 2, -1), (63, 12, 1, 0), (81, 13, 1, 0), (85, 15, 1, 0),
        (86, 16, 1, 0), (90, 17, 1, 0), (91, 18, 1, 0), (98, 20, 1, 0),
        (100, 21, 1, 0), (106, 23, 1, 0), (121, 28, 1, 0), (122, 29, 1, 0),
        (123, 31, 1, 0), (124, 32, 2, -1), (132, 38, 1, 0), (152, 45, 1, 0),
        (172, 70, 1, 0), (180, 73, 1, 0), (181, 74, 1, 0), (182, 75, 1, 0),
        (185, 81, 1, 0), (187, 82, 1, 0), (193, 213, 1, 0), (196, 214, 1, 0),
        (198, 215, 1, 0), (201, 259, 1, 0), (203, 218, 1, 0), (205, 221, 1, 0),
        (207, 222, 2, -1), (268, 382, 1, 0), (269, 383, 1, 0),
    ] {
        let mut m = base.clone();
        m.phase = GamePhase::TalentSelect;
        let s = &mut m.seats[0];
        s.hand.clear();
        s.exp = 20;
        s.talent_candidates = vec![talent];
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].hand, vec![id; count], "talent {talent}");
        assert_eq!(m.seats[0].exp, 20 + exp, "talent {talent}");
    }
}

#[test]
fn role_270_can_spend_physique_after_chance_in_baijia() {
    let mut m = role_match(4_000_006);
    let s = &mut m.seats[0];
    s.talents.push(270);
    s.hand = vec![2, 3, 4];
    s.chance = 1;
    s.perms.insert(PHYSIQUE.into(), 9);
    let action = GlobalAction::Replace { hand_index: 0 };
    m.step(0, action.clone()).unwrap();
    assert_eq!((m.seats[0].chance, m.seats[0].effective_physique()), (0, 9));
    m.step(0, action.clone()).unwrap();
    assert_eq!((m.seats[0].chance, m.seats[0].effective_physique()), (0, 4));
    let before = m.seats[0].clone();
    assert!(m.step(0, action).is_err());
    assert_eq!(m.seats[0], before);
}

#[test]
fn role_266_hand_fusion_honors_the_addressed_target_even_with_duplicates() {
    let mut m = role_match(4_000_006);
    let table = m.cards.as_ref().unwrap();
    let mut targets = table.star1_ids_where(|info| {
        info.sect == Some(4) && !info.no_upgrade
            && (info.desc.contains("灵气") || info.desc.contains("身法"))
    });
    targets.retain(|&c| crate::cards::hand_fuse_valid(table, c));
    targets.sort_unstable();
    let (a, b) = (targets[0], targets[1]);
    for feather in [10_381, 20_381] {
        let s = &mut m.seats[0];
        let exp = s.exp;
        s.hand = vec![a, feather, b, feather];
        m.step(0, GlobalAction::FuseLinked { source: 1, target: 2 }).unwrap();
        assert_eq!(m.seats[0].hand, [a, b + 10_000, feather]);
        assert_eq!(m.seats[0].exp, exp + 1);
        let before = m.seats[0].clone();
        assert!(m.step(0, GlobalAction::FuseLinked { source: 2, target: 1 }).is_err());
        assert_eq!(m.seats[0], before);
    }
}

#[test]
fn role_121_triples_refine_life_before_the_battle_effect_unlocks() {
    for (resonance, gain) in [(None, 16), (Some(121), 48)] {
        let mut m = role_match(2_000_005);
        let s = &mut m.seats[0];
        s.talent_resonance_id = resonance;
        s.hand = vec![10_022];
        let before = s.life;
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].life, before + gain);
    }
}

#[test]
fn role_strategy_card_refund_uses_its_base_id_and_resonance() {
    let mut m = role_match(2_000_005);
    for (resonance, expected) in [(None, 7), (Some(121), 21)] {
        let s = &mut m.seats[0];
        s.chance = 1;
        s.hand = vec![20_022];
        s.talent_resonance_id = resonance;
        m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].chance, expected);
    }
}

#[test]
fn role_29_fusion_resonance_and_23046_do_not_double_count() {
    let mut m = role_match(2_000_001);
    for also_23046 in [false, true] {
        let s = &mut m.seats[0];
        s.hand = vec![2, 2];
        s.refine_count = 7;
        s.talent_resonance_id = Some(19);
        if also_23046 {
            s.xian_mo.strategies.push(strategy_pick(23046));
        }
        m.step(0, GlobalAction::Feed { hand_index: 0, grid_index: 0 }).unwrap();
        assert_eq!(m.seats[0].refine_count, 8);
        assert_eq!(m.seats[0].hand.len(), 2);
    }
}

#[test]
fn role_204_resonance_restores_only_future_refine_exp() {
    let mut m = role_match(4_000_005);
    let s = &mut m.seats[0];
    s.exp = 0;
    s.talent_resonance_id = Some(137);
    s.fanqu_skipped_exp = 4;
    s.hand = vec![51, 2_000_012];
    let body = s.effective_physique();
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    let s = &m.seats[0];
    assert_eq!((s.exp, s.fanqu_skipped_exp, s.effective_physique()), (3, 4, body));
}

#[test]
fn role_204_preserves_nunchaku_stars_in_hand_and_grid_with_or_without_208() {
    let base = role_match(4_000_005);
    for picked in [208, 66, 30149] {
        let mut m = base.clone();
        m.phase = GamePhase::TalentSelect;
        let s = &mut m.seats[0];
        s.level = 4;
        s.talent_candidates = vec![picked];
        s.exp = 40;
        s.fanqu_skipped_exp = 7;
        s.grid = vec![219, 10_219, 20_219, 0];
        s.hand = vec![20_219, 10_219, 219, 10_220];
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        let s = &m.seats[0];
        assert_eq!(s.grid, [220, 10_220, 20_220, 0]);
        assert_eq!(s.hand, [20_220, 10_220, 220, 10_220]);
        assert_eq!(s.exp, if picked == 208 { 47 } else { 40 });
        assert_eq!(s.talents[0], if picked == 208 { 209 } else { 204 });
    }
}

#[test]
fn role_32_prefers_the_last_paid_draw_without_141_even_before_round_12() {
    let mut m = role_match(2_000_005);
    m.phase = GamePhase::Arrange;
    m.round = 11;
    let s = &mut m.seats[0];
    s.level = 2;
    s.chance = 2;
    s.first_replace_free = true;
    s.hand = vec![4_000_001, 4_000_002];
    s.talent_resonance_id = Some(32);
    assert!(!s.talents.contains(&141));
    let stock = [(4_000_003, 1, 8), (4_000_016, 2, 1)].into_iter()
        .map(|(card_id, min_realm, remaining)| crate::card_pool::PoolEntry {
            card_id, min_realm, remaining, sect: Some(2), career: None, owner: None,
            name: card_id.to_string().into(),
        }).collect();
    m.pools[0] = Some(crate::card_pool::CardPool::from_entries(stock, 16));
    let mut single = m.clone();
    single.round = 12;
    single.seats[0].chance = 1;
    single.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(single.seats[0].hand, [4_000_002, 4_000_016]);
    let mut plain = m.clone();
    plain.seats[0].talent_resonance_id = None;
    for game in [&mut m, &mut plain] {
        for _ in 0..2 {
            game.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        }
    }
    assert_eq!(plain.seats[0].hand, [4_000_003, 4_000_003]);
    assert_eq!(m.seats[0].hand, [4_000_003, 4_000_016]);
}

#[test]
fn role_141_resonance_distinguishes_first_and_last_paid_exchanges() {
    let mut m = role_match(2_000_005);
    m.phase = GamePhase::Arrange;
    let s = &mut m.seats[0];
    s.first_replace_free = true;
    s.talents = vec![141];
    s.talent_resonance_id = Some(32);
    s.chance = 2;
    s.level = 2;
    s.hand = vec![4_000_001, 4_000_002];
    m.pools[0].as_mut().unwrap().unlock(2, s.career_id, 2);
    for (round, star) in [(11, 1), (12, 2)] {
        let mut game = m.clone();
        game.round = round;
        let table = game.cards.clone().unwrap();
        for expected in [star, 1] {
            game.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
            let received = *game.seats[0].hand.last().unwrap();
            assert_eq!(table.realm(received), 2);
            assert_eq!(crate::cards::card_star(received), expected);
        }
        assert_eq!(game.seats[0].chance, 0);
    }
}

#[test]
fn role_32_does_not_upgrade_an_existing_two_star_draw_to_three() {
    let mut m = role_match(2_000_005);
    m.phase = GamePhase::Arrange;
    m.round = 12;
    let s = &mut m.seats[0];
    s.level = 2;
    s.chance = 1;
    s.first_replace_free = true;
    s.talents = vec![141];
    s.talent_resonance_id = Some(32);
    s.hand = vec![4_000_001];
    let card = crate::card_pool::PoolEntry {
        card_id: 4_010_016, min_realm: 2, remaining: 1, sect: Some(2),
        career: None, owner: None, name: "艮卦".into(),
    };
    m.pools[0] = Some(crate::card_pool::CardPool::from_entries(vec![card], 16));
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, [4_010_016]);
}

#[test]
fn role_7108_does_not_use_last_chance_when_30019_pays_life_instead() {
    let mut m = role_match(2_000_005);
    m.phase = GamePhase::Arrange;
    let s = &mut m.seats[0];
    s.level = 2;
    s.hand = vec![4_000_001];
    s.chance = 1;
    s.xian_mo.strategies = vec![strategy_pick(30019)];
    m.pools[0].as_mut().unwrap().unlock(2, s.career_id, 2);
    let mut both = m.clone();
    both.seats[0].xian_mo.strategies.push(strategy_pick(7108));
    for game in [&mut m, &mut both] {
        game.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        assert_eq!(game.seats[0].chance, 1);
        assert_eq!(game.seats[0].life, 98);
    }
    assert_eq!(m.seats[0].hand, both.seats[0].hand);
}

#[test]
fn role_curiosity_resonance_upgrades_one_surprise_each_round() {
    let mut m = role_match(1_000_004);
    m.phase = GamePhase::Arrange;
    m.seats[0].talent_resonance_id = Some(110);
    m.seats[0].chance = 2;
    m.seats[0].hand = vec![1_000_001];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].curiosity_triggers, 0);
    for (round, star) in [(1, 2), (1, 1), (2, 2)] {
        m.round = round;
        m.seats[0].hand = vec![1_000_001];
        m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        let reward = m.seats[0].hand[0];
        assert_eq!(crate::cards::card_star(reward), star, "reward {reward}");
        assert_eq!(m.seats[0].chance, 1);
    }
}

#[test]
fn role_110_spends_the_first_trigger_even_when_the_reward_has_no_upgrade() {
    let mut m = role_match(1_000_004);
    m.phase = GamePhase::Arrange;
    m.seats[0].talent_resonance_id = Some(110);
    m.seats[0].chance = 1;
    m.seats[0].hand = vec![1_000_001, 1_000_001];
    // This seed draws 35 then 36. Only the second has an upgrade in this table.
    m.cards = Some(crate::cards::CardTable::parse(r#"[
        {"id":35,"name":"逗猫棒"},
        {"id":36,"name":"云剑•飞砂"},
        {"id":10036,"name":"云剑•飞砂"}
    ]"#).unwrap().into());
    for _ in 0..2 {
        m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    }
    assert_eq!(m.seats[0].hand, [35, 36]);
    assert_eq!(m.seats[0].curiosity_triggers, 2);
}

#[test]
fn role_141_does_not_rearm_the_first_swap_after_a_mid_round_pick() {
    let mut m = role_match(2_000_005);
    let s = &mut m.seats[0];
    s.chance = 3;
    s.first_replace_free = true;
    s.hand = vec![2];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    m.phase = GamePhase::TalentSelect;
    m.seats[0].level = 2;
    m.seats[0].talent_candidates = vec![141];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].chance, 5);
    assert!(!m.seats[0].first_replace_free);
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert!(m.seats[0].first_replace_free);
}

#[test]
fn role_breakthrough_draw_slots_survive_exhausted_stock() {
    for (character, picked, expected, exp) in [
        (1_000_003, 86, vec![16, -1, -1], 40),
        (2_000_006, 66, vec![-1; 6], 34),
        (2_000_003, 66, vec![-1], 40),
        (3_000_002, 66, vec![-1], 40),
    ] {
        let mut m = role_match(character);
        let s = &mut m.seats[0];
        if character == 2_000_006 {
            s.xian_mo.strategies.push(strategy_pick(23051));
        }
        s.level = 4;
        s.talent_candidates = vec![picked];
        s.exp = 40;
        s.hand.clear();
        m.pools[0] = Some(crate::card_pool::CardPool::from_entries(vec![], 7));
        m.phase = GamePhase::TalentSelect;
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].hand, expected, "character {character}");
        assert_eq!(m.seats[0].exp, exp);
    }
}

#[test]
fn role_23051_prioritizes_every_draw_and_updates_seen_after_each_one() {
    let mut m = role_match(2_000_006);
    let s = &mut m.seats[0];
    s.level = 1;
    s.exp = 9;
    s.hand.clear();
    s.grid.clear();
    s.xian_mo.strategies.push(strategy_pick(23051));
    s.xian_mo.seen_base_cards.clear();
    s.xian_mo.note_card(4_010_008);
    s.talent_candidates = vec![66];
    let fresh = [4_000_001, 4_000_002, 4_000_006, 4_000_018, 4_000_023, 4_000_027];
    let cards = m.cards.as_ref().unwrap();
    let entries = fresh.into_iter().chain([4_000_008, 2_000_001, 4_000_029]).map(|id| {
        let info = cards.get(id).unwrap();
        crate::card_pool::PoolEntry {
            card_id: id, remaining: 4, min_realm: info.realm, sect: info.sect,
            career: info.career, owner: None, name: info.name.as_str().into(),
        }
    }).collect();
    m.pools[0] = Some(crate::card_pool::CardPool::from_entries(entries, 16));
    m.phase = GamePhase::TalentSelect;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    let mut got = m.seats[0].hand.clone();
    got.sort_unstable();
    assert_eq!(got, fresh);
    assert_eq!(m.seats[0].exp, 3);
    assert_eq!(m.pools[0].as_ref().unwrap().remaining_total(), 30);
}

#[test]
fn role_23051_remembers_a_card_exchanged_and_refined_in_the_same_round() {
    let mut m = role_match(2_000_006);
    let s = &mut m.seats[0];
    s.chance = 2;
    s.xian_mo.strategies.push(strategy_pick(23051));
    s.hand = vec![2];
    s.xian_mo.seen_base_cards.clear();
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    let received = m.seats[0].hand[0];
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert!(m.seats[0].xian_mo.seen_base_cards.contains(&crate::cards::base_id(received)));
}

#[test]
fn role_121_refines_card_22_without_requiring_talent_104() {
    for (resonance, gain) in [(None, 16), (Some(121), 48)] {
        let mut m = role_match(1_000_001);
        let s = &mut m.seats[0];
        s.talents.clear();
        s.talent_resonance_id = resonance;
        s.hand = vec![10_022];
        let before = s.life;
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].life, before + gain);
    }
}
