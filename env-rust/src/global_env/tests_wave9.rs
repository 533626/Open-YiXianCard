// Wave-9 integration tests: Normal round/economy/battle hooks,
// Active Replace/Refine/Bottle hooks, and refresh-offer grants via
// `MatchState::step` / round settlement. 7081 stays fail-closed
// (no explicit WuXing transform mapping; see `xian_mo` tests).
fn attached(seed: u64) -> MatchState {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(seed);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    m
}

fn hold(m: &mut MatchState, seat: usize, id: i64) {
    m.seats[seat].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![id, 2001, 2002, 2],
        selected: id,
    }];
    m.seats[seat].xian_mo.temp_datas.insert(id, 0);
}

fn round_start(m: &mut MatchState) {
    m.xianmo_round_start().unwrap();
}

#[test]
fn fruit_replaces_the_deferred_daoyun_for_the_same_realm_only() {
    let mut m = attached(9076);
    m.round = 9;
    m.phase = GamePhase::Arrange;
    let s = &mut m.seats[0];
    s.round = 9;
    s.level = 4;
    s.hand = vec![9_020_014];
    s.dao_yun = 4_000_044;
    s.selected_daoyun = vec![4_000_044];
    // A lesson with the same ID is a separate grant.
    s.daoyun_owed = vec![4_000_044, 4_000_044];
    s.xian_mo.wujian_pending = vec![4_000_044];
    s.xian_mo.daoyun_pending = vec![4_000_044];
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    m.phase = GamePhase::DaoyunSelect;
    m.seats[0].daoyun_candidates = vec![27, 4_000_107];
    m.step(0, GlobalAction::SelectDaoyun { choice_index: 1 }).unwrap();
    let s = &m.seats[0];
    assert_eq!(s.xian_mo.daoyun_pending, [4_000_107]);
    assert_eq!(s.daoyun_owed, [4_000_044, 4_000_107]);
    assert_eq!(s.xian_mo.wujian_pending, [4_000_044]);
    assert_eq!(s.selected_daoyun, [4_000_044, 4_000_107]);
}

#[test]
fn refined_daoyun_uses_the_season_window_without_drawing_or_consuming_round_15() {
    for product in [46, 9_020_014] {
        let mut m = attached(9075);
        hold(&mut m, 0, 4043);
        m.round = 14;
        m.phase = GamePhase::Arrange;
        let seat = &mut m.seats[0];
        seat.round = 14;
        seat.selected_daoyun = vec![27];
        seat.dao_yun = 27;
        seat.xian_mo.refresh_daoyun_remaining = 4;
        seat.hand = vec![product];
        let sect = seat.profile.character_id / 1_000_000;
        m.pools[0].as_mut().unwrap().unlock(sect, seat.career_id, seat.level);
        let pool = serde_json::to_value(&m.pools[0]).unwrap();
        m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
        m.phase = GamePhase::DaoyunSelect;
        let realms = |state: &MatchState| {
            let menu = &state.seats[0].daoyun_candidates;
            assert_eq!(menu[0], 27);
            menu[1..].iter().map(|&id| state.cards.as_ref().unwrap().realm(id)).collect::<Vec<_>>()
        };
        assert_eq!(realms(&m), [4, 4, 5, 5]);
        m.step(0, GlobalAction::RefreshDaoyunOffer).unwrap();
        assert_eq!(realms(&m), [4, 4, 5, 5]);
        assert_eq!(serde_json::to_value(&m.pools[0]).unwrap(), pool);
        let picked = m.seats[0].daoyun_candidates[4];
        m.step(0, GlobalAction::SelectDaoyun { choice_index: 4 }).unwrap();
        assert_eq!(m.seats[0].hand.contains(&picked), product == 46);
        assert_eq!(m.seats[0].daoyun_owed.contains(&picked), product != 46);
        assert_eq!(m.seats[0].selected_daoyun, [27, picked]);
        assert!(m.step(0, GlobalAction::RefreshDaoyunOffer).is_err());
        assert_eq!(m.seats[0].xian_mo.refresh_daoyun_remaining, 3);
        m.round = 15;
        m.seats[0].round = 15;
        m.ensure_windows_for([0].into_iter());
        assert_eq!(realms(&m), [4, 4, 5, 5]);
        let chance = m.seats[0].chance;
        m.step(0, GlobalAction::SelectDaoyun { choice_index: 3 }).unwrap();
        assert_eq!(m.seats[0].chance, chance + 3);
        assert_eq!(m.seats[0].xian_mo.refresh_daoyun_remaining, 0);
        m.ensure_windows_for([0].into_iter());
        assert!(m.seats[0].daoyun_candidates.is_empty());
    }
}

#[test]
fn refined_daoyun_guarantees_the_selected_pair_and_does_not_convert_refreshes() {
    let mut m = attached(9076);
    hold(&mut m, 0, 4032);
    m.round = 15;
    m.phase = GamePhase::Arrange;
    let seat = &mut m.seats[0];
    seat.round = 15;
    seat.hand = vec![46];
    seat.xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: 3, pendings: vec![4043], selected: 4043,
    });
    seat.xian_mo.refresh_daoyun_remaining = 2;
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    m.phase = GamePhase::DaoyunSelect;
    assert!(m.seats[0].daoyun_candidates.contains(&4_000_027));
    assert!(m.seats[0].daoyun_candidates.contains(&4_000_060));
    m.step(0, GlobalAction::RefreshDaoyunOffer).unwrap();
    assert!(m.seats[0].daoyun_candidates.contains(&4_000_027));
    assert!(m.seats[0].daoyun_candidates.contains(&4_000_060));
    let chance = m.seats[0].chance;
    m.step(0, GlobalAction::SelectDaoyun { choice_index: 1 }).unwrap();
    assert_eq!(m.seats[0].chance, chance);
    assert_eq!(m.seats[0].xian_mo.refresh_daoyun_remaining, 1);
    assert!(!m.seats[0].xian_mo.refresh_daoyun_converted);
}

#[test]
fn wave9_settle_and_battle_chance_hooks() {
    {
        let mut m = MatchState::new(config(9001)).unwrap();
        hold(&mut m, 0, 23059);
        m.seats[0].chance = 20;
        m.phase = GamePhase::RoundSettle;
        m.round = 1;
        m.xianmo = None;
        m.pools = vec![Some(crate::card_pool::CardPool::from_entries(vec![], 1))];
        m.seats[0].hand = vec![];
        let _ = m.settle_round().unwrap_or_else(|e| panic!("settle must not fail: {e}"));
        assert_eq!(m.seats[0].chance, 25);
    }
    {
        let mut m = MatchState::new(config(9002)).unwrap();
        hold(&mut m, 0, 23059);
        m.seats[0].chance = 5;
        m.phase = GamePhase::RoundSettle;
        m.round = 1;
        m.xianmo = None;
        m.pools = vec![Some(crate::card_pool::CardPool::from_entries(vec![], 1))];
        m.seats[0].hand = vec![];
        let _ = m.settle_round().unwrap();
        assert_eq!(m.seats[0].chance, 8);
    }
    {
        let mut m = attached(9003);
        hold(&mut m, 0, 23037);
        m.seats[0].chance = 30;
        m.phase = GamePhase::RoundSettle;
        m.round = 5;
        m.settle_round().unwrap();
        assert_eq!(m.seats[0].chance, 33);
    }
    for (holders, mirror, expected) in [
        ([false, false], false, [3, 3]),
        ([false, true], false, [4, 4]),
        ([true, false], false, [4, 4]),
        ([true, true], false, [4, 4]),
        ([false, true], true, [4, 3]),
        ([true, false], true, [4, 3]),
    ] {
        let mut m = MatchState::new(config(9004)).unwrap();
        for (seat, held) in holders.into_iter().enumerate() {
            m.seats[seat].chance = 3;
            if held {
                hold(&mut m, seat, 23054);
            }
        }
        let pair = crate::matchmaking::MatchPair { p1: 0, p2: 1, is_mirror: mirror };
        m.apply_23054_chance_bonus(&pair);
        assert_eq!([m.seats[0].chance, m.seats[1].chance], expected);
    }
    {
        let mut m = attached(9005);
        hold(&mut m, 0, 23086);
        m.seats[0].grid = vec![1000007, 0, 0];
        m.seats[0].chance = 3;
        m.round = 2;
        m.record_23086_battle_entry().unwrap();
        assert_eq!(m.seats[0].chance, 4);
        m.record_23086_battle_entry().unwrap();
        assert_eq!(m.seats[0].chance, 4);
        let mut m2 = attached(9006);
        hold(&mut m2, 0, 23086);
        m2.seats[0].grid = vec![1000019, 0, 0];
        m2.seats[0].chance = 3;
        m2.round = 2;
        m2.record_23086_battle_entry().unwrap();
        assert_eq!(m2.seats[0].chance, 3);
    }
}

#[test]
fn wave9_bottle_and_innate_hooks() {
    {
        let mut m = attached(9011);
        hold(&mut m, 0, 7107);
        m.seats[0].talents = vec![28];
        m.seats[0].extra_draw_per_round = 2;
        m.seats[0].exp = 10;
        m.seats[0].hand = Vec::new();
        m.round = 3;
        round_start(&mut m);
        assert_eq!(m.seats[0].exp, 9);
        assert_eq!(m.seats[0].hand, vec![46]);
        round_start(&mut m);
        assert_eq!(m.seats[0].exp, 9);
        assert_eq!(m.seats[0].hand.len(), 1);
        m.phase = GamePhase::RoundSettle;
        m.round = 3;
        m.pools[0] = Some(crate::card_pool::CardPool::from_entries(vec![], 99));
        m.settle_round().unwrap();
        // The ordinary sect draws each fail. 7107 still suppresses the two extras.
        assert_eq!(m.seats[0].hand, [46, -1, -1]);
    }
    {
        let mut m = attached(9012);
        hold(&mut m, 0, 7086);
        m.seats[0].talents = vec![199];
        m.seats[0].bottle_cards = [0, 1000007, 0];
        m.seats[0].hand = vec![1000007];
        m.round = 2;
        round_start(&mut m);
        let bottle = m.seats[0].bottle_cards;
        assert_ne!(bottle[0], 0);
        assert_eq!(bottle[1], 1000007);
        let table = m.cards.as_ref().unwrap();
        let info = table.get(bottle[0]).unwrap();
        assert_eq!(info.career, Some(6));
        assert!(info.desc.contains("[成长]"));
        assert_eq!(crate::cards::card_star(bottle[0]), 1);
        assert_eq!(m.seats[0].hand, vec![1000007]);
        let mut m2 = attached(9013);
        hold(&mut m2, 0, 7086);
        m2.seats[0].talents = vec![199];
        m2.seats[0].bottle_cards = [1000007, 1000007, 1000007];
        m2.round = 2;
        round_start(&mut m2);
        assert_eq!(m2.seats[0].bottle_cards, [1000007, 1000007, 1000007]);
    }
    {
        let mut m = attached(9014);
        hold(&mut m, 0, 7137);
        m.seats[0].bottle_cards = [0, 0, 4000001];
        if let Some(Some(pool)) = m.pools.get_mut(0) {
            pool.delete_by_card_id(4000001, 2);
        }
        m.round = 9;
        round_start(&mut m);
        assert_eq!(m.seats[0].bottle_cards[2], 4000001);
        m.round = 10;
        round_start(&mut m);
        assert_eq!(m.seats[0].bottle_cards[2], 0);
        if let Some(Some(pool)) = m.pools.first() {
            let e = pool.entries.iter().find(|e| e.card_id == 4000001).unwrap();
            assert_eq!(e.remaining, 0);
        } else {
            panic!("pool missing");
        }
    }
    {
        let mut m = attached(9015);
        hold(&mut m, 0, 23053);
        m.seats[0].innate_element = Some("wood".to_string());
        m.seats[0].exp = 10;
        m.seats[0].hand = Vec::new();
        m.round = 6;
        round_start(&mut m);
        assert_eq!(m.seats[0].exp, 9);
        assert_eq!(m.seats[0].hand, vec![7010036]);
        assert_eq!(m.seats[0].xian_mo.counters.get(&23053), Some(&1));
        assert_eq!(m.seats[0].xian_mo.temp_datas.get(&23053), Some(&0));
        round_start(&mut m);
        assert_eq!(m.seats[0].hand, vec![7010036]);
        assert_eq!(m.seats[0].exp, 9);
    }
    {
        let mut m = attached(9016);
        hold(&mut m, 0, 7044);
        m.seats[0].level = 4;
        m.seats[0].exp = 55;
        m.seats[0].hand = Vec::new();
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![66];
        let exp0 = m.seats[0].exp;
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].level, 5);
        assert_eq!(m.seats[0].exp, exp0 - 2);
        assert_eq!(m.seats[0].hand.iter().filter(|&&c| c == 216).count(), 2);
    }
}

#[test]
fn wave9_replace_and_refine_hooks() {
    {
        let mut m = attached(9021);
        hold(&mut m, 0, 7014);
        m.seats[0].hand = vec![1000010, 1010010];
        m.phase = GamePhase::Arrange;
        m.step(0, GlobalAction::Feed { hand_index: 0, grid_index: 0 }).unwrap();
        assert_eq!(m.seats[0].hand, vec![1010010]);
        assert_eq!(m.seats[0].exp, 1);
        let mut m2 = attached(9022);
        m2.seats[0].hand = vec![1000010, 1010010];
        m2.phase = GamePhase::Arrange;
        assert!(matches!(
            m2.step(0, GlobalAction::Feed { hand_index: 0, grid_index: 0 }),
            Err(GlobalError::IllegalAction(_))
        ));
    }
    {
        let mut m = attached(9023);
        hold(&mut m, 0, 7108);
        m.seats[0].level = 2;
        m.seats[0].chance = 1;
        m.seats[0].hand = vec![1000007];
        m.phase = GamePhase::Arrange;
        m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        let drawn = m.seats[0].hand[0];
        assert_eq!(m.cards.as_ref().unwrap().realm(drawn), 2);
    }
    {
        let mut m = attached(9024);
        hold(&mut m, 0, 25012);
        m.seats[0].level = 2;
        m.seats[0].chance = 5;
        m.seats[0].hand = vec![1000007];
        m.phase = GamePhase::Arrange;
        m.step(0, GlobalAction::UseXianMo { strategy_id: 25012 }).unwrap();
        assert_eq!(m.seats[0].chance, 9);
        assert_eq!(m.seats[0].xian_mo.prefer_realm_remaining, 3);
        m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].xian_mo.prefer_realm_remaining, 2);
        let drawn = m.seats[0].hand[0];
        assert_eq!(m.cards.as_ref().unwrap().realm(drawn), 2);
    }
    {
        let mut m = attached(9025);
        hold(&mut m, 0, 26002);
        m.seats[0].grid = vec![1000010, 0, 0];
        m.seats[0].hand = vec![1010010];
        m.phase = GamePhase::Arrange;
        m.step(0, GlobalAction::UseXianMo { strategy_id: 26002 }).unwrap();
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].grid[0], 1010010);
        assert_eq!(m.seats[0].xian_mo.refine_26002_round, 0);
        assert!(matches!(
            m.step(0, GlobalAction::UseXianMo { strategy_id: 26002 }),
            Err(GlobalError::IllegalAction(_))
        ));
    }
    {
        let mut m = attached(9026);
        hold(&mut m, 0, 26005);
        m.seats[0].hand = vec![1000007, 8000002];
        m.phase = GamePhase::Arrange;
        m.round = 3;
        m.step(0, GlobalAction::UseXianMo { strategy_id: 26005 }).unwrap();
        assert_eq!(m.seats[0].hand, vec![1000007]);
        assert_eq!(m.seats[0].xian_mo.temp_datas.get(&26005), Some(&8000002));
        m.round = 5;
        round_start(&mut m);
        assert!(m.seats[0].hand.contains(&(8000002 + 10_000)));
        assert_eq!(m.seats[0].xian_mo.temp_datas.get(&26005), Some(&0));
    }
    {
        let mut m = attached(9027);
        hold(&mut m, 0, 7075);
        let hou = m.cards.as_ref().unwrap().names_by_id().into_iter().find_map(|(id, _)| {
            m.cards.as_ref().unwrap().get(id).filter(|i| !i.no_upgrade && i.desc.contains("后招")).map(|_| id)
        }).unwrap();
        m.seats[0].hand = vec![1000007, hou];
        m.phase = GamePhase::Arrange;
        m.round = 4;
        m.step(0, GlobalAction::UseXianMo { strategy_id: 7075 }).unwrap();
        assert_eq!(m.seats[0].hand, vec![1000007]);
        m.round = 5;
        round_start(&mut m);
        assert!(m.seats[0].hand.contains(&(hou + 10_000)));
    }
}

#[test]
fn lingzhi_watering_follows_forward_links_and_reserves_seeds_for_next_round() {
    let mut m = attached(9040);
    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![
        9_020_007, 9_000_001, 9_010_008, 9_020_009, 9_000_016, 9_020_022, 9_000_006, 1_000_001,
    ];
    m.seats[0].grid = vec![9_000_001, 0, 0];
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, vec![
        9_020_016, 9_020_022, 9_020_018, 9_020_016, 9_020_022, 9_020_006, 1_000_001,
    ]);
    assert_eq!(m.seats[0].grid[0], 9_000_001);
    hold(&mut m, 0, 16014);
    m.seats[0].hand = vec![9_010_006, 9_010_008, 9_010_022];
    m.step(0, GlobalAction::UseXianMo { strategy_id: 16014 }).unwrap();
    assert_eq!(m.seats[0].hand, vec![9_010_006, 9_010_022, 9_010_022]);
}

#[test]
fn lingzhi_refine_ranges_are_inclusive_and_water_respects_printed_chance() {
    let mut m = attached(9041);
    m.phase = GamePhase::Arrange;
    let mut observed = [0; 3];
    for seed in 0..32 {
        let mut trial = m.clone();
        trial.config.seed = seed;
        trial.seats[0].hand = vec![9_010_008, 9_010_022, 9_010_007, 9_000_008];
        for _ in 0..3 {
            trial.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
        }
        let s = &trial.seats[0];
        for (i, key) in ["10011", "10018"].into_iter().enumerate() {
            let stacks = s.perms.get(key).copied().unwrap_or(0);
            assert!((0..=1).contains(&stacks));
            observed[i] += stacks;
        }
        assert!(matches!(s.hand.as_slice(), [9_020_008 | 9_020_022]));
        observed[2] += i64::from(s.hand[0] == 9_020_022);
    }
    assert!(observed.into_iter().all(|n| (1..32).contains(&n)));
    m.seats[0].hand = vec![9_000_008, 9_020_008, 9_020_008, 9_000_007, 9_000_008];
    for _ in 0..4 {
        m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    }
    assert_eq!(m.seats[0].hand, vec![9_010_008]);
    assert_eq!(m.seats[0].perms.get("10011"), Some(&2));
}

#[test]
fn breakthrough_31049_two_fields_and_three_field_rewards_share_draw_and_cost() {
    let mut template = attached(9107);
    template.phase = GamePhase::TalentSelect;
    template.seats[0].talent_candidates = vec![68];
    template.seats[0].hand.clear();
    template.seats[0].chance = 0;
    let mut baseline = template.clone();
    baseline.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    let base = &baseline.seats[0];
    for (id, params, hp, chance, count) in [
        (31049, vec![1, 1], 0, 1, 1),
        (31049, vec![3, 2], 0, 3, 2),
        (31049, vec![4, 3, 2], 4, 3, 2),
        (37002, vec![4, 3, 2], 4, 3, 2),
    ] {
        let mut m = template.clone();
        let t = std::sync::Arc::make_mut(m.xianmo.as_mut().unwrap());
        t.strategies.iter_mut().find(|r| r.id == id).unwrap().other_params = params;
        hold(&mut m, 0, id);
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        let s = &m.seats[0];
        assert_eq!(s.extra_max_hp - base.extra_max_hp, hp);
        assert_eq!(s.chance - base.chance, chance);
        assert_eq!(base.exp - s.exp, count);
        assert_eq!(s.hand.len() - base.hand.len(), count as usize);
    }
}

#[test]
fn stable_breakthrough_10043_opens_only_at_each_realm_gate() {
    let mut m = attached(9042);
    m.seats[0].exp = 0;
    m.seats[0].xian_mo.strategies.clear();
    for (level, gate) in [(1, 3), (2, 5), (3, 8), (4, 11)] {
        m.seats[0].level = level;
        m.seats[0].perms.insert("10043".into(), 0);
        assert!(m.breakthrough_shortfall(&m.seats[0], gate).unwrap() > 0);
        m.seats[0].perms.insert("10043".into(), 1);
        assert!(m.breakthrough_shortfall(&m.seats[0], gate - 1).unwrap() > 0);
        assert_eq!(m.breakthrough_shortfall(&m.seats[0], gate), Some(0));
    }
    m.seats[0].level = 5;
    assert_eq!(m.breakthrough_shortfall(&m.seats[0], 15), None);
}

#[test]
fn wave9_mutation_and_refresh_hooks() {
    {
        let mut m = attached(9031);
        hold(&mut m, 0, 16014);
        m.mutation_links = [(9000001, 9000016)].into_iter().collect();
        m.seats[0].hand = vec![9000001, 1000007];
        m.phase = GamePhase::Arrange;
        m.step(0, GlobalAction::UseXianMo { strategy_id: 16014 }).unwrap();
        assert!(m.seats[0].hand.contains(&9000016));
        assert_eq!(m.seats[0].hand.len(), 2);
        assert_eq!(m.seats[0].xian_mo.counters.get(&16014), Some(&1));
        let mut m2 = attached(9032);
        hold(&mut m2, 0, 16014);
        m2.seats[0].hand = vec![1000007];
        m2.phase = GamePhase::Arrange;
        assert!(matches!(
            m2.step(0, GlobalAction::UseXianMo { strategy_id: 16014 }),
            Err(GlobalError::IllegalAction(_))
        ));
    }
    {
        let mut m = attached(9033);
        hold(&mut m, 0, 4042);
        m.seats[0].xian_mo.refresh_talent_remaining = 5;
        m.seats[0].level = 1;
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![61, 62, 63, 64];
        m.step(0, GlobalAction::RefreshTalentOffer).unwrap();
        assert_eq!(m.seats[0].xian_mo.refresh_talent_remaining, 4);
        assert_eq!(m.seats[0].talent_candidates.len(), 4);
        assert!(m.legal_actions(0).unwrap().contains(&ActionKind::RefreshTalentOffer));
        m.seats[0].xian_mo.refresh_talent_remaining = 0;
        assert!(matches!(
            m.step(0, GlobalAction::RefreshTalentOffer),
            Err(GlobalError::IllegalAction(_))
        ));
        m.seats[0].xian_mo.refresh_talent_remaining = 3;
        m.seats[0].chance = 10;
        m.round = 13;
        round_start(&mut m);
        assert_eq!(m.seats[0].chance, 13);
        assert_eq!(m.seats[0].xian_mo.refresh_talent_remaining, 0);
    }
    {
        let mut m = attached(9034);
        hold(&mut m, 0, 4043);
        m.seats[0].xian_mo.refresh_daoyun_remaining = 5;
        m.phase = GamePhase::DaoyunSelect;
        m.seats[0].daoyun_candidates = vec![27, 4000001, 4000002, 4000003];
        m.step(0, GlobalAction::RefreshDaoyunOffer).unwrap();
        assert_eq!(m.seats[0].xian_mo.refresh_daoyun_remaining, 4);
        assert!(m.legal_actions(0).unwrap().contains(&ActionKind::RefreshDaoyunOffer));
        m.round = 15;
        m.seats[0].xian_mo.refresh_daoyun_remaining = 2;
        m.seats[0].chance = 10;
        m.phase = GamePhase::DaoyunSelect;
        m.seats[0].daoyun_candidates = vec![4000001];
        m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].chance, 12);
        assert_eq!(m.seats[0].xian_mo.refresh_daoyun_remaining, 0);
    }
    {
        let mut m = attached(9035);
        hold(&mut m, 0, 23037);
        m.seats[0].talents = vec![18];
        m.seats[0].first_replace_free = true;
        m.seats[0].hand = vec![1000007];
        m.seats[0].chance = 5;
        m.phase = GamePhase::Arrange;
        m.round = 2;
        m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].xian_mo.talent18_used_round, 2);
    }
}
