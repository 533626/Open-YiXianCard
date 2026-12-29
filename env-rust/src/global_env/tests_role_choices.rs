// Character effects through the actual selection, refine and exchange actions.
fn role_match(character: i64) -> MatchState {
    let mut cfg = config(270);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    cfg.roster[0] = ProfileId::new(character, 1).unwrap();
    attached_economy_match(cfg)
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
fn role_204_transforms_each_existing_nunchaku_tier_before_208() {
    let base = role_match(4_000_005);
    for picked in [208, 66] {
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
