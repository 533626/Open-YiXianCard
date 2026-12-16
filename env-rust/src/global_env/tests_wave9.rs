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
        let hand_len = m.seats[0].hand.len();
        m.settle_round().unwrap();
        assert_eq!(m.seats[0].hand.len(), hand_len);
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
        m.seats[0].bottle_cards = [0, 0, 1000007];
        if let Some(Some(pool)) = m.pools.get_mut(0) {
            for e in pool.entries.iter_mut() {
                if e.card_id == 1000007 {
                    e.remaining = 5;
                }
            }
        }
        m.round = 9;
        round_start(&mut m);
        assert_eq!(m.seats[0].bottle_cards[2], 1000007);
        m.round = 10;
        round_start(&mut m);
        assert_eq!(m.seats[0].bottle_cards[2], 0);
        if let Some(Some(pool)) = m.pools.first() {
            let e = pool.entries.iter().find(|e| e.card_id == 1000007).unwrap();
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
        assert_eq!(m.seats[0].hand, vec![7000036]);
        assert_eq!(m.seats[0].xian_mo.temp_datas.get(&23053), Some(&1));
        round_start(&mut m);
        assert_eq!(m.seats[0].hand, vec![7000036]);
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
