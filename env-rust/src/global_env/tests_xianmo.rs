fn hold_xianmo(m: &mut MatchState, seat: usize, id: i64) {
    m.seats[seat].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![id, 2001, 2002, 2],
        selected: id,
    }];
    m.seats[seat].xian_mo.temp_datas.insert(id, 0);
}

#[test]
fn planning_decisions_ignore_private_opening_and_live_opponent_changes() {
    let mut m = MatchState::new(config(29001)).unwrap();
    let stock = [1_000_001, 1_000_005, 1_000_009, 1_000_013, 1_000_017];
    m.seats[0].hand = stock.to_vec();
    let decision = |m: &MatchState| (
        m.beam_deploy(0, &stock, 3, &[1]).unwrap(),
        m.beam_deploy_payment_hint(0, &stock, 3, &[1], true).unwrap(),
        m.eval_duel(0, 1, &stock[..3]).unwrap(),
    );
    let observed = decision(&m);
    let other = &mut m.seats[1];
    other.grid = vec![1_000_005; 3];
    other.level = 5;
    other.exp = 79;
    other.extra_max_hp = 500;
    other.perms.insert("10000".to_owned(), 41);
    other.hand = vec![1_000_005; 5];
    hold_xianmo(&mut m, 1, 29001);
    m.config.seed += 1;
    assert_eq!(decision(&m), observed);

    publish_previous_fighters(&mut m);
    let settled = decision(&m);
    assert_ne!(settled.2, observed.2);
    let private = &mut m.seats[1];
    private.grid.fill(0);
    private.exp = 0;
    private.level = 1;
    private.hand.clear();
    private.xian_mo.strategies.clear();
    private.extra_max_hp = 0;
    assert_eq!(decision(&m), settled);
    let b = m.last_fighters.iter_mut().find(|b| b.seat == 1).unwrap();
    b.talents = vec![1, 2, 3, 4, 5, 6];
    b.talent_temp_datas.insert("105".into(), 41);
    b.xian_mo_temp_datas.insert("29001".into(), 41);
    b.perms.insert("10024".into(), 26);
    assert!(m.planning_rivals()[1].perms.is_empty());
    m.last_fighters.iter_mut().find(|b| b.seat == 1).unwrap()
        .perms.insert("10023".into(), 18);
    let panel = &m.planning_rivals()[1];
    assert_eq!(panel.grid, [1_000_005; 3]);
    assert_eq!((panel.exp, panel.level, panel.extra_max_hp), (79, 5, 500));
    assert_eq!(panel.talents, [1, 2, 3, 4, 5]);
    assert_eq!(panel.xian_mo.held(), [29001]);
    assert!(panel.hand.is_empty() && panel.xian_mo.temp_datas.is_empty());
    assert_eq!(panel.perms.len(), 2);
    assert_eq!((panel.perms["10023"], panel.perms["10024"]), (18, 26));
    m.round += 1;
    let skipped = decision(&m);
    m.last_fighters.clear();
    assert_eq!(decision(&m), skipped);
}

#[test]
fn candidate_search_hides_rival_hand_while_actual_combat_uses_it() {
    use yixian_engine::PlayerSide;
    let mut m = MatchState::new(config(29001)).unwrap();
    hold_xianmo(&mut m, 1, 29001);
    m.seats[0].exp = 12;
    m.seats[1].exp = 10;
    let board = vec![1_000_001, 1_000_005, 1_000_009];
    m.seats[0].grid = board.clone();
    m.seats[1].grid = board.clone();
    let pool = [1_000_001, 1_000_005, 1_000_009, 1_000_013];
    let mut decisions = Vec::new();
    let mut actual_orders = Vec::new();
    for hand in [vec![], vec![1_000_013, 1_000_009, 1_000_005]] {
        m.seats[1].hand = hand.clone();
        assert_eq!(m.public_rival_initiative_bounds(&m.seats[1]), (10, i64::MAX));
        let preview = m.build_battle_fixture_with_grid(0, 1, PlayerSide::P1, Some(&board)).unwrap();
        assert!(preview.players.p2.hand_cards.is_empty());
        let played = m.build_battle_fixture(0, 1, PlayerSide::P1).unwrap();
        assert_eq!(played.players.p2.hand_cards, hand);
        actual_orders.push(m.resolve_first_side_with(&m.seats[0], &board, &m.seats[1], &board, true));
        decisions.push((
            m.eval_duel(0, 1, &board).unwrap(),
            m.beam_deploy_fast(0, &pool, 3, &[1]).unwrap(),
            m.beam_deploy_with_opponents(0, &pool, 3, &[1], Some(&m.seats), Some(&board)).unwrap(),
        ));
    }
    assert_eq!(decisions[0], decisions[1]);
    assert_eq!(actual_orders, [PlayerSide::P1, PlayerSide::P2]);
}

#[test]
fn xianmo_30005_effect_round_and_grid_are_independent_private_commands() {
    use yixian_engine::PlayerSide;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(30005);
    cfg.season_mechanism = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.phase = GamePhase::Arrange;
    m.round = 1;
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![30005, 30006, 30],
        selected: 0,
    }];
    m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
    let command = |grid: usize, effect: Option<i64>| {
        serde_json::from_value::<GlobalAction>(serde_json::json!({
            "kind":"selectFuMoGrid", "strategy_id":30005, "grid":grid, "effect":effect
        })).unwrap()
    };
    assert_eq!(m.seats[0].xian_mo.temp_arr_datas[&30005], [0]);
    assert!(!m.seats[0].xian_mo.counters.contains_key(&30005));
    assert!(m.step(0, command(0, Some(1))).is_err());
    m.step(0, command(1, None)).unwrap();
    m.round = 10;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].xian_mo.counters[&30005], 0);
    assert_eq!(m.seats[0].xian_mo.temp_arr_datas[&30005], [0]);
    for command in [command(0, Some(0)), command(0, Some(7)), command(1, Some(1))] {
        let before = m.seats[0].xian_mo.clone();
        assert!(m.step(0, command).is_err());
        assert_eq!(m.seats[0].xian_mo, before);
    }
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0] = serde_json::from_value(serde_json::json!({
        "xianmoFumoEffect": 6, "xianmoFumoGrids": [[30005, 2]]
    })).unwrap();
    m.begin_round_economy(&plans).unwrap();
    assert_eq!(m.pending_round_invalid, 0);
    assert_eq!(m.seats[0].xian_mo.temp_datas[&30005], 2);
    assert!(m.step(0, command(0, Some(1))).is_err());
    m.round = 11;
    m.xianmo_round_start().unwrap();
    m.seats[0].xian_mo.temp_arr_datas.insert(39001, vec![1234]);
    let actual = m.build_battle_fixture(1, 0, PlayerSide::P1).unwrap();
    let p = actual.players.p2;
    assert_eq!(p.xian_mo_temp_datas["30005"], 2);
    assert_eq!(p.xian_mo_temp_arr_datas.len(), 1);
    assert_eq!(p.xian_mo_temp_arr_datas["30005"], [6]);
    let preview = |us, them| m.build_battle_fixture_with_grid(us, them, PlayerSide::P1, Some(&[0])).unwrap().players;
    assert!(preview(1, 0).p2.xian_mo_temp_arr_datas.is_empty());
    assert_eq!(preview(0, 1).p1.xian_mo_temp_arr_datas["30005"], [6]);
}

#[test]
fn xianmo_34001_transforms_slots_preserves_rank_and_then_upgrades_four_times() {
    use crate::cards::card_star;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(34001);
    cfg.season_mechanism = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.phase = GamePhase::Arrange;
    m.round = 12;
    let s = &mut m.seats[0];
    s.profile.character_id = 2_000_006;
    s.life = 25;
    s.level = 4;
    s.hand = vec![9020009, 4000061, 4000011, 9000007, 4000023, 215];
    s.grid = vec![4000059, 4000034, 4000038, 4010102, 4010068, 9020009, 4000063, 4010061];
    s.xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 12, pendings: vec![34001, 34002, 24], selected: 0,
    }];
    let select = |m: &mut MatchState, choice_index| m.step(0, GlobalAction::SelectXianMo { choice_index });
    let mut unsupported = m.clone();
    unsupported.seats[0].grid[3] = 171; // FanXu has no evidenced normal-card pool.
    let before = unsupported.seats[0].clone();
    assert!(select(&mut unsupported, 0).is_err());
    assert_eq!(unsupported.seats[0], before);
    let before = m.clone();
    select(&mut m, 0).unwrap();
    let s = &m.seats[0];
    assert_eq!((s.life, s.exp, s.hand.len(), s.grid.len()), (40, before.seats[0].exp, 6, 8));
    let table = m.cards.as_deref().unwrap();
    let check = |after: &[i64]| {
        let mut delta = 0;
        let old = &before.seats[0];
        for (&a, &b) in old.hand.iter().chain(&old.grid).zip(after) {
            let dest = table.get(b).unwrap();
            assert_eq!(dest.sect, Some(2));
            assert!(!dest.hidden && (0..=1).contains(&(dest.realm - table.realm(a))));
            assert!(card_star(b) >= card_star(a));
            delta += card_star(b) - card_star(a);
        }
        assert_eq!(delta, 4);
    };
    // Same constraints for the actual R12 server response and for the seeded draw.
    check(&[4020017, 4000002, 4000010, 4000062, 4020009, 4000041,
            4000063, 4000038, 4000041, 4010015, 4020025, 4020032, 4000062, 4020003]);
    check(&[s.hand.as_slice(), s.grid.as_slice()].concat());
    assert!(crate::xian_mo::fixture_strategies(&s.xian_mo).is_ok());
    let mut repeat = before.clone();
    select(&mut repeat, 0).unwrap();
    assert_eq!(repeat.seats[0], *s);
    for (life, expected) in [(5, 30), (25, 40), (70, 85)] {
        let mut plain = before.clone();
        plain.seats[0].life = life;
        select(&mut plain, 1).unwrap();
        assert_eq!(plain.seats[0].life, expected);
        assert_eq!(plain.seats[0].hand, before.seats[0].hand);
    }
}

#[test]
fn xianmo_3005_adds_three_speed_and_wins_initiative() {
    let mut m = MatchState::new(config(901)).unwrap();
    hold_xianmo(&mut m, 0, 3005);
    assert_eq!(m.seat_speed_for(&m.seats[0], &[], 4), 3);
    assert_eq!(m.seat_speed_for(&m.seats[1], &[], 4), 0);
    m.seats[0].exp = 10;
    m.seats[1].exp = 10;
    m.round = 4;
    assert_eq!(
        m.resolve_first_side_with(&m.seats[0], &[], &m.seats[1], &[], false),
        yixian_engine::PlayerSide::P1
    );
    let mut m2 = MatchState::new(config(902)).unwrap();
    m2.seats[0].exp = 10;
    m2.seats[1].exp = 10;
    m2.round = 4;
    assert_eq!(
        m2.resolve_first_side_with(&m2.seats[0], &[], &m2.seats[1], &[], false),
        yixian_engine::PlayerSide::P2
    );
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(903);
    c.season_mechanism = 10;
    let mut m3 = MatchState::new(c).unwrap();
    m3.attach(&mut tables).unwrap();
    hold_xianmo(&mut m3, 0, 3005);
    assert_eq!(m3.seat_speed_for(&m3.seats[0], &[], 4), 3);
    for seat in &mut m3.seats[..2] {
        seat.perms.insert("10056".to_owned(), 3);
    }
    assert_eq!(m3.seat_speed_for(&m3.seats[0], &[], 4), 3);
    assert_eq!(m3.seat_speed_for(&m3.seats[1], &[], 4), 3);
}

#[test]
fn xianmo_2011_fallback_reduces_damage_and_grants_win_chance() {
    let seasonal = |seed| MatchConfig {
        season_mechanism: XIAN_MO_SEASON_MECHANISM,
        ..config(seed)
    };
    let mut m = MatchState::new(seasonal(911)).unwrap();
    hold_xianmo(&mut m, 0, 2011);
    m.seats[1].life = 100;
    let chance0 = m.seats[0].chance;
    let dealt = m.apply_battle_outcome(1, false, 0.0, 1, Some(0)).unwrap();
    assert_eq!(dealt, 2);
    assert_eq!(m.seats[1].life, 98);
    m.apply_2011_win_chance_bonus(0);
    assert_eq!(m.seats[0].chance, chance0 + 1);
    let mut m = MatchState::new(seasonal(912)).unwrap();
    hold_xianmo(&mut m, 0, 2011);
    m.seats[1].life = 100;
    let dealt = m.apply_battle_outcome(1, false, 0.0, 0, Some(0)).unwrap();
    assert_eq!(dealt, 1);
    assert_eq!(m.seats[1].life, 99);
    let mut m = MatchState::new(seasonal(913)).unwrap();
    m.seats[1].life = 100;
    let dealt = m.apply_battle_outcome(1, false, 0.0, 1, Some(0)).unwrap();
    assert_eq!(dealt, 3);
    assert_eq!(m.seats[1].life, 97);
    let mut m = MatchState::new(seasonal(914)).unwrap();
    hold_xianmo(&mut m, 0, 2011);
    m.seats[1].life = 100;
    let dealt = m.apply_exact_battle_loss(1, 98, 2, None, false).unwrap();
    assert_eq!(dealt, 2);
    assert_eq!(m.seats[1].life, 98);
    let chance0 = m.seats[0].chance;
    m.apply_2011_win_chance_bonus(0);
    assert_eq!(m.seats[0].chance, chance0 + 1);
    let mut m = MatchState::new(seasonal(915)).unwrap();
    let chance0 = m.seats[0].chance;
    m.apply_2011_win_chance_bonus(0);
    assert_eq!(m.seats[0].chance, chance0);
}

#[test]
fn xianmo_get_many_breakthrough_grants_new_realm_cards() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(921);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 23003);
    m.seats[0].xian_mo.temp_arr_datas.insert(23003, vec![1000007]);
    m.seats[0].hand = vec![1000007];
    m.seats[0].level = 1;
    m.seats[0].exp = 9;
    let hand0 = m.seats[0].hand.len();
    let exp0 = m.seats[0].exp;
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![8];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 2);
    assert!(m.seats[0].hand.contains(&1000019));
    assert_eq!(m.seats[0].hand.len(), hand0 + 1);
    assert_eq!(m.seats[0].exp, exp0 - 1);
    assert_eq!(
        m.seats[0].xian_mo.temp_arr_datas.get(&23003),
        Some(&vec![1000007, 1000019])
    );
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    let exp1 = m.seats[0].exp;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 3);
    assert!(m.seats[0].hand.contains(&1000029));
    assert_eq!(m.seats[0].hand.iter().filter(|&&c| c == 1000019).count(), 1);
    assert_eq!(m.seats[0].exp, exp1 - 1);
    let mut c = config(922);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 20001);
    m.seats[0].hand = vec![1000067, 430];
    m.seats[0].grid = vec![1000069, 0, 1000078];
    m.seats[0].level = 1;
    m.seats[0].exp = 9;
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![9];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 2);
    assert!(m.seats[0].hand.contains(&1010067));
    assert!(!m.seats[0].hand.contains(&1000067));
    assert!(m.seats[0].hand.contains(&430));
    assert!(m.seats[0].grid.contains(&1010069));
    assert!(m.seats[0].grid.contains(&1010078));
}

#[test]
fn xianmo_900x_refine_grants_fanxu_ronghui_bonus() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut m = MatchState::new(config(931)).unwrap();
    m.cards = Some(
        crate::cards::CardTable::load(&root.join("../shared/data/original-card-configs.json"))
            .unwrap()
            .into(),
    );
    m.talents = Some(
        crate::talents::TalentTable::load(
            &root.join("..").join(crate::tables::TALENT_ARCHIVE),
        )
        .unwrap()
        .into(),
    );
    hold_xianmo(&mut m, 0, 9001);
    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![171];
    let hp0 = m.seats[0].extra_max_hp;
    let chance0 = m.seats[0].chance;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].extra_max_hp, hp0 + 8);
    assert_eq!(m.seats[0].chance, chance0 + 8);
    m.seats[0].hand = vec![1];
    let hp1 = m.seats[0].extra_max_hp;
    let chance1 = m.seats[0].chance;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].extra_max_hp, hp1);
    assert_eq!(m.seats[0].chance, chance1);
    let t = crate::xian_mo::XianMoTables::load(
        crate::tables::fixed_config_dir(),
    )
    .unwrap();
    let cards = crate::cards::CardTable::load(
        &root.join("../shared/data/original-card-configs.json"),
    )
    .unwrap();
    let mut state = crate::xian_mo::XianMoState {
        strategies: vec![crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![6018, 1, 2, 3],
            selected: 6018,
        }],
        ..Default::default()
    };
    state.counters.insert(6018, 1);
    let mut pool = crate::card_pool::CardPool::from_card_configs_for_season(
        &root.join("../shared/data/original-card-configs.json"),
        2_000_004,
        7,
        10,
    )
    .unwrap();
    let mut hand = vec![1000057];
    let mut life = 100;
    let mut extra = 0;
    let mut exp = 0;
    let mut chance = 3;
    let mut rng = crate::offers::OfferRng::new(1);
    let mut grid: Vec<i64> = vec![1000057, 0];
    crate::xian_mo::fire_round_start(
        &t, &mut state, 2_000_004, 16, Some(&mut pool), Some(&cards),
        &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance, 5, None, &mut rng,
    )
    .unwrap();
    assert_eq!(hand, vec![1010057]);
    assert_eq!(grid, vec![1010057, 0]);
}


#[test]
fn xianmo_template_batch_daoyun_offer_and_grant() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1111);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 4032);
    for round in [4, 15] {
        m.round = round;
        m.seats[0].daoyun_candidates.clear();
        m.ensure_windows();
        let menu = m.seats[0].daoyun_candidates.clone();
        let cards = m.cards.as_ref().unwrap();
        assert_eq!(menu[0], 27);
        assert_eq!(menu[1], 4_000_027);
        assert!(menu[3..].contains(&4_000_060));
        assert_eq!(menu[1..].iter().map(|c| cards.realm(*c)).collect::<Vec<_>>(), [2, 4, 5, 5]);
        let ordinary = &m.seats[1].daoyun_candidates;
        assert_eq!(ordinary[0], 27);
        assert_eq!(ordinary[1..].iter().map(|c| cards.realm(*c)).collect::<Vec<_>>(), [4, 4, 5, 5]);
        m.ensure_windows();
        assert_eq!(m.seats[0].daoyun_candidates, menu);
        for (index, &expected) in menu.iter().enumerate() {
            let mut fork = m.clone();
            fork.phase = GamePhase::DaoyunSelect;
            fork.step(0, GlobalAction::SelectDaoyun { choice_index: index }).unwrap();
            assert_eq!(fork.seats[0].selected_daoyun.last(), Some(&expected));
        }
        for player in &mut m.seats {
            player.selected_daoyun = vec![27];
            player.dao_yun = 27;
            player.daoyun_candidates.clear();
        }
    }
    m.phase = GamePhase::DaoyunSelect;
    m.seats[0].daoyun_candidates = vec![27, 4_000_104, 4_000_037, 4_000_046, 4_000_109];
    m.step(0, GlobalAction::SelectDaoyun { choice_index: 3 }).unwrap();
    assert_eq!(m.seats[0].selected_daoyun.last(), Some(&4_000_046));
    let xt = crate::xian_mo::XianMoTables::load(crate::tables::fixed_config_dir()).unwrap();
    let cards = crate::cards::CardTable::load(&root.join("shared/data/original-card-configs.json")).unwrap();
    let mut state = crate::xian_mo::XianMoState {
        strategies: vec![crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![4032, 4033, 4034, 4],
            selected: 4032,
        }],
        ..Default::default()
    };
    let mut pool = crate::card_pool::CardPool::from_card_configs_for_season(
        &root.join("shared/data/original-card-configs.json"),
        2_000_004,
        7,
        10,
    )
    .unwrap();
    let mut hand = Vec::new();
    let mut life = 100;
    let mut extra = 0;
    let mut exp = 10;
    let mut chance = 3;
    let mut grid: Vec<i64> = vec![0; 3];
    let mut rng = crate::offers::OfferRng::new(1);
    crate::xian_mo::fire_round_start(
        &xt, &mut state, 2_000_004, 14, Some(&mut pool), Some(&cards),
        &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
    )
    .unwrap();
    assert_eq!(hand, vec![46]);
    assert_eq!(exp, 8);
}

#[test]
fn xianmo_template_batch_fate_miss_and_landing() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    {
        let mut c = config(1112);
        c.season_mechanism = 10;
        let mut m = MatchState::new(c).unwrap();
        m.attach(&mut tables).unwrap();
        hold_xianmo(&mut m, 0, 4003);
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![100, 101, 102, 103];
        let chance0 = m.seats[0].chance;
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].chance, chance0 + 1);
        assert!(m.seats[0].talents.contains(&100));
    }
    {
        let mut c = config(1113);
        c.season_mechanism = 10;
        let mut m = MatchState::new(c).unwrap();
        m.attach(&mut tables).unwrap();
        hold_xianmo(&mut m, 0, 4006);
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![100, 101, 102, 103];
        m.seats[0].chance = 2;
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].chance, 0);
    }
    {
        let mut c = config(1114);
        c.season_mechanism = 10;
        let mut m = MatchState::new(c).unwrap();
        m.attach(&mut tables).unwrap();
        hold_xianmo(&mut m, 0, 4006);
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![100, 101, 102, 103];
        m.seats[0].chance = 5;
        m.step(0, GlobalAction::SelectTalent { choice_index: 3 }).unwrap();
        assert_eq!(m.seats[0].chance, 5);
    }
    {
        let mut c = config(1115);
        c.season_mechanism = 10;
        let mut m = MatchState::new(c).unwrap();
        m.attach(&mut tables).unwrap();
        m.phase = GamePhase::Arrange;
        m.round = 1;
        m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![4007, 2006, 4005, 4],
            selected: 0,
        }];
        assert!(matches!(
            m.step(0, GlobalAction::SelectXianMo { choice_index: 1 }),
            Err(GlobalError::Unmodeled(_))
        ));
        m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].xian_mo.strategies[0].selected, 4007);
    }
}

#[test]
fn xianmo_template_batch_mingtu_counter_expiry() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1121);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 27001);
    m.seats[0].xian_mo.counters.insert(27001, 0);
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![100, 101, 102, 103];
    m.step(0, GlobalAction::SelectTalent { choice_index: 3 }).unwrap();
    assert_eq!(m.seats[0].xian_mo.counters.get(&27001), Some(&1));
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![100, 101, 102, 103];
    m.step(0, GlobalAction::SelectTalent { choice_index: 3 }).unwrap();
    assert_eq!(m.seats[0].xian_mo.counters.get(&27001), Some(&2));
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![100, 101, 102, 103];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].xian_mo.counters.get(&27001), Some(&2));
    let mut c2 = config(1122);
    c2.season_mechanism = 10;
    let mut m2 = MatchState::new(c2).unwrap();
    m2.attach(&mut tables).unwrap();
    m2.phase = GamePhase::Arrange;
    m2.round = 1;
    m2.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![27005, 27001, 27002, 27],
        selected: 0,
    }];
    let hand0 = m2.seats[0].hand.len();
    m2.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
    assert_eq!(m2.seats[0].hand.len(), hand0 + 1);
    assert!(m2.seats[0].hand.contains(&19));
}

#[test]
fn xianmo_template_batch_multiadd_and_jicard_use() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    {
        let mut c = config(1131);
        c.season_mechanism = 10;
        let mut m = MatchState::new(c).unwrap();
        m.attach(&mut tables).unwrap();
        m.phase = GamePhase::Arrange;
        m.round = 1;
        m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![17061, 17062, 17063, 17],
            selected: 0,
        }];
        let before: i64 = m.pools[0].as_ref().unwrap().entries.iter().map(|e| e.remaining).sum();
        m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
        let after: i64 = m.pools[0].as_ref().unwrap().entries.iter().map(|e| e.remaining).sum();
        assert_eq!(after - before, 24);
        let mut c = config(1132);
        c.season_mechanism = 10;
        let mut m = MatchState::new(c).unwrap();
        m.attach(&mut tables).unwrap();
        m.pools[0] = None;
        m.phase = GamePhase::Arrange;
        m.round = 1;
        m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![17061, 17062, 17063, 17],
            selected: 0,
        }];
        assert!(matches!(
            m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }),
            Err(GlobalError::Unmodeled(_))
        ));
    }
    {
        let mut c = config(1133);
        c.season_mechanism = 10;
        let mut m = MatchState::new(c).unwrap();
        m.attach(&mut tables).unwrap();
        hold_xianmo(&mut m, 0, 17037);
        m.seats[0].xian_mo.counters.insert(17037, 12);
        m.phase = GamePhase::Arrange;
        m.round = 11;
        m.seats[0].hand = vec![4000040, 4010040, 4000099, 999];
        assert!(matches!(
            m.step(0, GlobalAction::UseXianMo { strategy_id: 17037 }),
            Err(GlobalError::IllegalAction(_))
        ));
        assert_eq!(m.seats[0].hand, vec![4000040, 4010040, 4000099, 999]);
        m.round = 12;
        m.step(0, GlobalAction::UseXianMo { strategy_id: 17037 }).unwrap();
        assert_eq!(m.seats[0].hand, vec![4000099, 4010099, 4000040, 999]);
    }
    {
        let mut c = config(1134);
        c.season_mechanism = 10;
        let mut m = MatchState::new(c).unwrap();
        m.attach(&mut tables).unwrap();
        m.phase = GamePhase::Arrange;
        m.round = 1;
        m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![17047, 17034, 17035, 17],
            selected: 0,
        }];
        let before: i64 = m.pools[0].as_ref().unwrap().entries.iter().map(|e| e.remaining).sum();
        m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
        let after: i64 = m.pools[0].as_ref().unwrap().entries.iter().map(|e| e.remaining).sum();
        assert_eq!(after - before, 8);
    }
}

#[test]
fn xianmo_template_batch_upgrades_and_fate_refine() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    {
        let t = crate::xian_mo::XianMoTables::load(crate::tables::fixed_config_dir()).unwrap();
        let cards = crate::cards::CardTable::load(&root.join("shared/data/original-card-configs.json")).unwrap();
        let mut state = crate::xian_mo::XianMoState {
            strategies: vec![crate::xian_mo::XianMoSelection {
                id: 1,
                pendings: vec![8001, 8002, 8003, 8],
                selected: 8001,
            }],
            ..Default::default()
        };
        let mut pool = crate::card_pool::CardPool::from_card_configs_for_season(
            &root.join("shared/data/original-card-configs.json"),
            2_000_004,
            7,
            10,
        )
        .unwrap();
        let mut hand = vec![430];
        let mut grid: Vec<i64> = vec![430, 0];
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        let mut chance = 3;
        let mut rng = crate::offers::OfferRng::new(1);
        crate::xian_mo::fire_round_start(
            &t, &mut state, 2_000_004, 10, Some(&mut pool), Some(&cards),
            &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
        )
        .unwrap();
        assert_eq!(hand, vec![10430]);
        assert_eq!(grid, vec![10430, 0]);
    }
    {
        let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
        let mut c = config(1141);
        c.season_mechanism = 10;
        let mut m = MatchState::new(c).unwrap();
        m.attach(&mut tables).unwrap();
        hold_xianmo(&mut m, 0, 4001);
        m.phase = GamePhase::Arrange;
        for (card, gain) in [
            (99_000_001, 5), (99_000_100, 5), (99_000_200, 5), (1_000_047, 5),
            (1, 0), (9_000_003, 0),
        ] {
            m.seats[0].hand = vec![card];
            let before = m.seats[0].chance;
            m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
            assert_eq!(m.seats[0].chance - before, gain, "4001 refine: card {card}");
        }
    }
}

#[test]
fn xianmo_dream_huashen_refine_bonus() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1221);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 20001);
    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![1040067];
    let hp0 = m.seats[0].extra_max_hp;
    let chance0 = m.seats[0].chance;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].extra_max_hp, hp0 + 5);
    assert_eq!(m.seats[0].chance, chance0 + 5);
    m.seats[0].hand = vec![1010067];
    let hp1 = m.seats[0].extra_max_hp;
    let chance1 = m.seats[0].chance;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].extra_max_hp, hp1);
    assert_eq!(m.seats[0].chance, chance1);
    hold_xianmo(&mut m, 0, 8001);
    m.seats[0].hand = vec![1040067];
    let hp2 = m.seats[0].extra_max_hp;
    let chance2 = m.seats[0].chance;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].extra_max_hp, hp2);
    assert_eq!(m.seats[0].chance, chance2);

    hold_xianmo(&mut m, 0, 37001);
    m.seats[0].hand = vec![1040067];
    let exp = m.seats[0].exp;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert!(m.seats[0].hand.is_empty());
    assert!(m.seats[0].exp > exp);
    assert_eq!(m.seats[0].xian_mo.temp_datas[&37001], 1);
    assert_eq!(m.seats[0].extra_max_hp, hp2);
    assert_eq!(m.seats[0].chance, chance2);
}

#[test]
fn dream_picker_pays_once_and_only_sect_refines_refund_next_round() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1223);
    c.season_mechanism = 10;
    c.max_rounds = 19;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 37001);
    m.phase = GamePhase::Arrange;
    m.round = 7;
    m.seats[0].level = 3;
    m.seats[0].hand.clear();
    let before = m.seats[0].exp;
    let activate = || GlobalAction::UseXianMo { strategy_id: 37001 };
    m.step(0, activate()).unwrap();
    assert_eq!(m.seats[0].exp, before - 1);
    assert!(m.seats[0].hand.is_empty());
    let choices = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap().candidates.clone();
    assert_eq!(choices.len(), 3);
    for (i, &id) in choices.iter().enumerate() {
        let info = m.cards.as_ref().unwrap().get(id).unwrap();
        assert_eq!((info.subcategory, info.sect, info.realm), (14, Some(2), 3));
        assert!(!choices[..i].contains(&id));
    }
    assert!(m.step(0, activate()).is_err());
    assert!(m.step(0, GlobalAction::PickXianMoCard { choice_index: 3 }).is_err());
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 1 }).unwrap();
    assert_eq!(m.seats[0].hand, [choices[1]]);
    assert_eq!(m.seats[0].exp, before - 1);
    m.seats[0].hand.push(350); // 梦•空间灵田 belongs to a career.
    for wanted in [0, 1] {
        m.step(0, GlobalAction::Refine { hand_index: 1 - wanted }).unwrap();
        assert_eq!(m.seats[0].xian_mo.temp_datas[&37001], wanted as i64);
        assert!(m.step(0, activate()).is_err());
    }
    for (round, counter) in [(8, -1), (8, -1), (9, -1), (13, -2)] {
        m.round = round;
        m.xianmo_round_start().unwrap();
        let x = &m.seats[0].xian_mo;
        assert_eq!((x.counters[&37001], x.temp_datas[&37001]), (counter, 0));
    }
}

#[test]
fn xianmo_2014_chance_zero_grants_next_round() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1222);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 2014);
    m.phase = GamePhase::Arrange;
    m.seats[0].chance = 0;
    m.advance_phase().unwrap();
    assert_eq!(m.phase, GamePhase::Battle);
    assert!(m.seats[0].xian_mo.chance_zero_at_battle);
    m.advance_phase().unwrap();
    assert_eq!(m.phase, GamePhase::RoundSettle);
    let chance0 = m.seats[0].chance;
    m.advance_phase().unwrap();
    assert_eq!(m.phase, GamePhase::Arrange);
    assert_eq!(m.seats[0].chance, chance0 + 1);
    assert!(!m.seats[0].xian_mo.chance_zero_at_battle);
    m.seats[0].chance = 3;
    m.advance_phase().unwrap();
    assert_eq!(m.phase, GamePhase::Battle);
    assert!(!m.seats[0].xian_mo.chance_zero_at_battle);
}

#[test]
fn xianmo_24002_grants_on_reaching_jindan() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1223);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 24002);
    m.seats[0].level = 2;
    m.seats[0].exp = 9;
    m.seats[0].chance = 3;
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![9];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 3);
    assert_eq!(m.seats[0].chance, 9);
    assert_eq!(m.seats[0].xian_mo.temp_datas.get(&24002), Some(&1));
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 4);
    assert_eq!(m.seats[0].chance, 9);
    hold_xianmo(&mut m, 1, 24002);
    m.seats[1].xian_mo.temp_datas.insert(24002, 1);
    m.seats[1].level = 2;
    m.seats[1].exp = 9;
    m.seats[1].chance = 3;
    m.phase = GamePhase::TalentSelect;
    m.seats[1].talent_candidates = vec![9];
    m.step(1, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[1].level, 3);
    assert_eq!(m.seats[1].chance, 3);
}

#[test]
fn xianmo_22001_refine_heal_via_step() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1224);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 22001);
    m.seats[0].xian_mo.counters.insert(22001, 0);
    m.phase = GamePhase::Arrange;
    m.round = 5;
    let life0 = m.seats[0].life;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 22001 }).unwrap();
    assert_eq!(m.seats[0].life, life0 - 2);
    assert_eq!(m.seats[0].xian_mo.refine_heal_remaining, 7);
    for i in 0..7 {
        m.seats[0].hand = vec![1];
        let life = m.seats[0].life;
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].life, life + 4, "refine {i}");
        assert_eq!(m.seats[0].xian_mo.refine_heal_remaining, 7 - 1 - i);
    }
    m.seats[0].hand = vec![1];
    let life = m.seats[0].life;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].life, life);
    assert_eq!(m.seats[0].xian_mo.refine_heal_remaining, 0);
}

#[test]
fn xianmo_cooldown_uses_via_step() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1225);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 2003);
    m.phase = GamePhase::Arrange;
    m.round = 5;
    let exp0 = m.seats[0].exp;
    let extra0 = m.seats[0].extra_max_hp;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 2003 }).unwrap();
    assert_eq!(m.seats[0].exp, exp0 + 1);
    assert_eq!(m.seats[0].extra_max_hp, extra0 - 2);
    assert_eq!(m.seats[0].xian_mo.counters.get(&2003), Some(&5));
    m.round = 10;
    assert!(matches!(
        m.step(0, GlobalAction::UseXianMo { strategy_id: 2003 }),
        Err(GlobalError::IllegalAction(_))
    ));
    assert_eq!(m.seats[0].exp, exp0 + 1);
    m.round = 11;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 2003 }).unwrap();
    assert_eq!(m.seats[0].exp, exp0 + 2);
    assert_eq!(m.seats[0].xian_mo.counters.get(&2003), Some(&11));
    hold_xianmo(&mut m, 0, 15001);
    m.seats[0].career_id = Some(2);
    m.round = 3;
    let exp0 = m.seats[0].exp;
    let hand0 = m.seats[0].hand.len();
    m.step(0, GlobalAction::UseXianMo { strategy_id: 15001 }).unwrap();
    assert_eq!(m.seats[0].exp, exp0 - 1);
    assert_eq!(m.seats[0].hand.len(), hand0 + 1);
    m.round = 4;
    assert!(matches!(
        m.step(0, GlobalAction::UseXianMo { strategy_id: 15001 }),
        Err(GlobalError::IllegalAction(_))
    ));
    m.round = 5;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 15001 }).unwrap();
    assert_eq!(m.seats[0].exp, exp0 - 2);
    assert_eq!(m.seats[0].hand.len(), hand0 + 2);
}


#[test]
fn xianmo_22002_22003_refine_via_step() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1226);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 22002);
    m.seats[0].xian_mo.counters.insert(22002, 0);
    m.phase = GamePhase::Arrange;
    m.round = 5;
    let life0 = m.seats[0].life;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 22002 }).unwrap();
    assert_eq!(m.seats[0].life, life0 - 2);
    assert_eq!(m.seats[0].xian_mo.chance_cap_delta, 10);
    assert_eq!(m.seats[0].xian_mo.refine_chance_remaining, 7);
    for i in 0..7 {
        m.seats[0].hand = vec![1];
        let ch = m.seats[0].chance;
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].chance, ch + 2, "refine {i}");
        assert_eq!(m.seats[0].xian_mo.refine_chance_remaining, 7 - 1 - i);
    }
    m.seats[0].hand = vec![1];
    let ch = m.seats[0].chance;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].chance, ch);
    hold_xianmo(&mut m, 0, 22003);
    m.seats[0].xian_mo.counters.insert(22003, 0);
    let life0 = m.seats[0].life;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 22003 }).unwrap();
    assert_eq!(m.seats[0].life, life0 - 5);
    assert_eq!(m.seats[0].xian_mo.refine_maxhp_remaining, 7);
    assert_eq!(m.seats[0].xian_mo.chance_cap_delta, 10);
    for i in 0..7 {
        m.seats[0].hand = vec![1];
        let hp = m.seats[0].extra_max_hp;
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].extra_max_hp, hp + 2, "refine {i}");
        assert_eq!(m.seats[0].xian_mo.refine_maxhp_remaining, 7 - 1 - i);
    }
    m.seats[0].hand = vec![1];
    let hp = m.seats[0].extra_max_hp;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].extra_max_hp, hp);
}

#[test]
fn xianmo_2010_no_replace_round_bonus() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1227);
    c.season_mechanism = 10;
    c.max_rounds = 15;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 2010);
    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![430];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].xian_mo.replaced_round, 1);
    let after_replace = m.seats[0].chance;
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.round, 2);
    assert_eq!(m.seats[0].chance, after_replace + 3);
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.round, 3);
    assert_eq!(m.seats[0].chance, after_replace + 3 + 3 + 1);
    let mut rng = crate::offers::OfferRng::new(1);
    let mut pool = m.pools[0].take().unwrap();
    let tables2 = m.xianmo.clone().unwrap();
    let cards2 = m.cards.clone();
    let mut chance = m.seats[0].chance;
    {
        let s = &mut m.seats[0];
        crate::xian_mo::fire_round_start(
            &tables2, &mut s.xian_mo, 2_000_004, 3,
            Some(&mut pool), cards2.as_deref(),
            &mut s.hand, &mut s.grid,
            &mut s.life, &mut s.extra_max_hp,
            &mut s.exp, &mut chance, 1, None, &mut rng,
        ).unwrap();
    }
    m.pools[0] = Some(pool);
    assert_eq!(chance, m.seats[0].chance);
}

#[test]
fn xianmo_2009_2010_cap_clamp_at_settle() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1228);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![2009, 2001, 2002, 2],
        selected: 0,
    }];
    m.seats[0].xian_mo.npc_display = vec![(2, 1)];
    m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].xian_mo.chance_cap_delta, -12);
    m.seats[0].chance = 30;
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[0].chance, 16);
    let mut c2 = config(1233);
    c2.season_mechanism = 10;
    let mut m2 = MatchState::new(c2).unwrap();
    m2.attach(&mut tables).unwrap();
    m2.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![2010, 2001, 2002, 2],
        selected: 0,
    }];
    m2.seats[0].xian_mo.npc_display = vec![(2, 1)];
    m2.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
    assert_eq!(m2.seats[0].xian_mo.chance_cap_delta, 10);
    m2.seats[0].xian_mo.replaced_round = 1;
    m2.seats[0].chance = 30;
    m2.phase = GamePhase::RoundSettle;
    m2.settle_round().unwrap();
    assert_eq!(m2.seats[0].chance, 33);
}

#[test]
fn xianmo_breakthrough_reduction_free_rounds_and_consume() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1229);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 2012);
    m.seats[0].level = 1;
    m.seats[0].exp = 4;
    m.seats[0].xian_mo.next_breakthrough_reduction = 5;
    m.seats[0].talent_candidates.clear();
    m.ensure_windows();
    assert!(!m.seats[0].talent_candidates.is_empty());
    m.seats[0].xian_mo.next_breakthrough_reduction = 0;
    m.seats[0].talent_candidates.clear();
    m.ensure_windows();
    assert!(m.seats[0].talent_candidates.is_empty());
    m.seats[0].xian_mo.next_breakthrough_reduction = 5;
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 2);
    assert_eq!(m.seats[0].xian_mo.next_breakthrough_reduction, 0);
    hold_xianmo(&mut m, 0, 2008);
    m.seats[0].level = 1;
    m.seats[0].exp = 7;
    m.seats[0].talent_candidates.clear();
    m.ensure_windows();
    assert!(!m.seats[0].talent_candidates.is_empty());
    hold_xianmo(&mut m, 0, 2009);
    m.seats[0].level = 1;
    m.seats[0].exp = 0;
    m.round = 2;
    m.seats[0].talent_candidates.clear();
    m.ensure_windows();
    assert!(m.seats[0].talent_candidates.is_empty());
    m.round = 3;
    m.ensure_windows();
    assert!(!m.seats[0].talent_candidates.is_empty());
    hold_xianmo(&mut m, 0, 25011);
    m.seats[0].level = 3;
    m.round = 7;
    m.seats[0].talent_candidates.clear();
    m.ensure_windows();
    assert!(m.seats[0].talent_candidates.is_empty());
    m.round = 8;
    m.ensure_windows();
    assert!(!m.seats[0].talent_candidates.is_empty());
}

#[test]
fn physique_183_uses_the_discounted_threshold_before_talent_effects() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(183);
    cfg.roster[0] = ProfileId::new(4_000_004, 5).unwrap();
    cfg.season_mechanism = 10;
    let mut base = MatchState::new(cfg).unwrap();
    base.attach(&mut tables).unwrap();
    for (id, exp, physique, hp, chance) in [
        (0, 21, 20, 0, 0),
        (0, 21, 21, 1, 0),
        (2008, 9, 19, 1, 0),
        (2012, 9, 16, 1, 0),
        (29001, 14, 15, 0, 0),
        (24003, 16, 23, 7, 0),
        (25003, 20, 21, 4, 3),
    ] {
        let mut m = base.clone();
        if id != 0 {
            hold_xianmo(&mut m, 0, id);
        }
        m.round = 5;
        m.phase = GamePhase::TalentSelect;
        let s = &mut m.seats[0];
        s.level = 2;
        s.exp = exp;
        s.perms.insert("10023".into(), physique);
        if id == 2012 {
            s.xian_mo.next_breakthrough_reduction = 5;
        }
        s.talent_candidates = vec![186];
        let before = s.chance;
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        let s = &m.seats[0];
        assert_eq!(s.extra_max_hp, hp, "id={id} physique={physique}");
        assert_eq!(s.chance, before + chance);
        if matches!(id, 24003 | 25003) {
            assert_eq!(s.xian_mo.temp_datas[&id], 0);
        }
    }
}

#[test]
fn xianmo_realm_gated_breakthrough_grants() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1230);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 24003);
    m.seats[0].level = 2;
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    let hp = m.seats[0].extra_max_hp;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 3);
    assert_eq!(m.seats[0].extra_max_hp, hp + 6);
    assert_eq!(m.seats[0].xian_mo.temp_datas.get(&24003), Some(&0));
    assert!(m.seats[0].xian_mo.realm_grants.contains(&24003));
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    let hp = m.seats[0].extra_max_hp;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 4);
    assert_eq!(m.seats[0].extra_max_hp, hp);
    hold_xianmo(&mut m, 0, 25005);
    m.seats[0].level = 2;
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    let ch = m.seats[0].chance;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 3);
    assert_eq!(m.seats[0].chance, ch + 9);
    assert_eq!(m.seats[0].xian_mo.chance_cap_delta, 9);
    assert_eq!(m.seats[0].xian_mo.temp_datas.get(&25005), Some(&0));
    assert!(m.seats[0].xian_mo.realm_grants.contains(&25005));
    hold_xianmo(&mut m, 0, 25006);
    m.seats[0].level = 3;
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    let hp = m.seats[0].extra_max_hp;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 4);
    assert_eq!(m.seats[0].extra_max_hp, hp + 10);
    assert_eq!(m.seats[0].xian_mo.temp_datas.get(&25006), Some(&0));
    assert!(m.seats[0].xian_mo.realm_grants.contains(&25006));
    hold_xianmo(&mut m, 0, 25011);
    m.seats[0].level = 4;
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    let ch = m.seats[0].chance;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    let level = m.seats[0].level;
    assert_eq!(level, 5);
    assert_eq!(m.seats[0].chance, ch + 3);
    assert_eq!(m.seats[0].xian_mo.temp_datas.get(&25011), Some(&0));
    assert!(m.seats[0].xian_mo.realm_grants.contains(&25011));
}

#[test]
fn xianmo_24001_pending_consumed_and_huashen_branch() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1231);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 24001);
    m.seats[0].xian_mo.counters.insert(24001, 0);
    m.phase = GamePhase::Arrange;
    m.seats[0].level = 2;
    let exp0 = m.seats[0].exp;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 24001 }).unwrap();
    assert_eq!(m.seats[0].xian_mo.next_breakthrough_reduction, 5);
    assert_eq!(m.seats[0].exp, exp0);
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 3);
    assert_eq!(m.seats[0].xian_mo.next_breakthrough_reduction, 0);
    hold_xianmo(&mut m, 0, 24001);
    m.seats[0].xian_mo.counters.insert(24001, 0);
    m.phase = GamePhase::Arrange;
    m.seats[0].level = 5;
    let exp0 = m.seats[0].exp;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 24001 }).unwrap();
    assert_eq!(m.seats[0].exp, exp0 + 1);
    assert_eq!(m.seats[0].xian_mo.physique_cap_bonus, 4);
    assert_eq!(m.seats[0].xian_mo.next_breakthrough_reduction, 0);
}

#[test]
fn season10_full_match_via_play_round_completes_cleanly() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();

    for seed in [2u64, 4, 82] {
        let mut cfg = config(seed);
        cfg.season_mechanism = 10;
        cfg.max_rounds = 30;
        let mut m = MatchState::new(cfg).unwrap();
        m.attach(&mut tables).unwrap();
        let mut rounds = 0;
        while m.phase != GamePhase::MatchEnd {
            assert!(rounds < 30, "seed {seed} exceeded max_rounds");
            let plans: Vec<SeatPlan> = (0..SEAT_COUNT)
                .map(|seat| {
                    let s = &m.seats[seat];
                    SeatPlan {
                        career_id: Some(2),
                        daoyun_choice: Some(0),
                        talent_choice: Some(0),
                        feed: true,
                        upgrade: true,
                        deploy: s
                            .hand
                            .iter()
                            .chain(s.grid.iter())
                            .copied()
                            .filter(|&card| {
                                card != 0
                                    && yixian_engine::original_card_definition_by_id(card).is_some()
                            })
                            .collect(),
                        ..Default::default()
                    }
                })
                .collect();
            let report = m
                .play_round(&plans)
                .unwrap_or_else(|err| panic!("seed {seed}, round {}: {err}", rounds + 1));
            assert!(
                report.battles.iter().all(|battle| !battle.failed),
                "seed {seed}, round {} had a failed battle: {:?}",
                report.round,
                report.battles
            );
            rounds += 1;
        }

        assert!(
            m.placements().iter().all(Option::is_some),
            "seed {seed} ended with incomplete placements: {:?}",
            m.placements()
        );

        let winner = m
            .seats
            .iter()
            .find(|seat| seat.placement == Some(1))
            .expect("completed match has a first-place seat");
        let visit_rounds: Vec<u32> = winner
            .xian_mo
            .npc_display
            .iter()
            .map(|(_, round)| *round)
            .collect();
        assert_eq!(visit_rounds.len(), 3);
        for visit_round in visit_rounds {
            assert!(
                winner.xian_mo.strategies.iter().any(|entry| {
                    entry.id == visit_round as i64 && entry.selected != 0
                }),
                "seed {seed} winner has no XianMo selection for visit round {visit_round}"
            );
        }
    }

    let legacy_plan: SeatPlan = serde_json::from_value(serde_json::json!({
        "careerId": 2,
        "feed": true
    }))
    .unwrap();
    assert_eq!(legacy_plan.xianmo_choice, None);
    assert!(legacy_plan.xianmo_uses.is_empty());
    assert!(legacy_plan.xianmo_fumo_grids.is_empty());
    let mut season0 = MatchState::new(config(1201)).unwrap();
    season0.attach(&mut tables).unwrap();
    assert!(season0.seats.iter().all(|seat| seat.xian_mo.strategies.is_empty()));
    let report = season0
        .play_round(&vec![legacy_plan; SEAT_COUNT])
        .unwrap();
    assert_eq!(report.invalid_actions, 0);
    assert!(report.battles.iter().all(|battle| !battle.failed));
}

#[test]
fn xianmo_plan_actions_fallback_and_count_failures() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();

    let mut cfg = config(1233);
    cfg.season_mechanism = 10;
    cfg.max_rounds = 1;
    let mut selection = MatchState::new(cfg).unwrap();
    selection.attach(&mut tables).unwrap();
    selection.phase = GamePhase::Arrange;
    selection.round = 1;
    for seat in &mut selection.seats[1..SEAT_COUNT] {
        seat.eliminated = true;
    }
    selection.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![2006, 4003, 4005, 4],
        selected: 0,
    }];
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].xianmo_choice = Some(0);
    let report = selection.play_round(&plans).unwrap();
    assert_eq!(report.invalid_actions, 1, "the explicit unmodeled choice counts once");
    assert_eq!(selection.seats[0].xian_mo.strategies[0].selected, 4003);

    let mut cfg = config(1234);
    cfg.season_mechanism = 10;
    cfg.max_rounds = 1;
    let mut arranged = MatchState::new(cfg).unwrap();
    arranged.attach(&mut tables).unwrap();
    arranged.phase = GamePhase::Arrange;
    for seat in &mut arranged.seats[1..SEAT_COUNT] {
        seat.eliminated = true;
    }
    arranged.seats[0].xian_mo.strategies = vec![
        crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: Vec::new(),
            selected: 1001,
        },
        crate::xian_mo::XianMoSelection {
            id: 2,
            pendings: Vec::new(),
            selected: 5001,
        },
    ];
    arranged.seats[0].xian_mo.temp_datas.insert(1001, 0);
    arranged.seats[0].xian_mo.counters.insert(1001, 0);
    let plan = SeatPlan {
        xianmo_uses: vec![1001, 999_999],
        xianmo_fumo_grids: vec![(5001, 1), (5001, usize::MAX)],
        ..Default::default()
    };
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0] = plan;
    let report = arranged.play_round(&plans).unwrap();
    assert_eq!(report.invalid_actions, 2);
    assert_eq!(arranged.seats[0].xian_mo.temp_datas.get(&1001), Some(&1));
    assert_eq!(arranged.seats[0].xian_mo.temp_datas.get(&5001), Some(&1));
}

#[test]
fn reduction_use_opens_only_the_payers_talent_window_before_arranging() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(622030010);
    cfg.season_mechanism = 10;
    let mut game = MatchState::new(cfg).unwrap();
    game.attach(&mut tables).unwrap();
    let wait = SeatPlan {
        defer_talent_select: true,
        feed: false,
        upgrade: false,
        ..Default::default()
    };
    game.begin_round_economy(&vec![wait.clone(); SEAT_COUNT]).unwrap();
    game.round = 2;
    for id in [2012, 24001] {
        for (exp, opens) in [(3, false), (4, true), (7, true)] {
            let mut m = game.clone();
            hold_xianmo(&mut m, 0, id);
            m.seats[0].xian_mo.counters.insert(id, 0);
            m.seats[0].level = 1;
            m.seats[0].exp = exp;
            m.seats[0].talent_candidates.clear();
            m.seats[1].level = 1;
            m.seats[1].exp = 9;
            m.seats[1].talent_candidates.clear();
            let mut plans = vec![wait.clone(); SEAT_COUNT];
            plans[0].xianmo_uses = vec![id];
            m.apply_replace_wave(&plans).unwrap();
            assert_eq!(m.pending_round_invalid, 0);
            assert_eq!(m.seats[0].xian_mo.next_breakthrough_reduction, 5);
            assert_eq!(m.seats[0].level, 1);
            assert!(m.seats[1].talent_candidates.is_empty());
            let choices = m.seats[0].talent_candidates.clone();
            assert_eq!(!choices.is_empty(), opens, "id={id} exp={exp}");
            if opens {
                plans[0] = wait.clone();
                plans[0].talent_choice = Some(1);
                m.apply_replace_wave(&plans).unwrap();
                assert_eq!(m.pending_round_invalid, 0);
                assert_eq!(m.seats[0].level, 2);
                assert!(m.seats[0].talents.contains(&choices[1]));
                assert_eq!(m.seats[0].xian_mo.next_breakthrough_reduction, 0);
            }
        }
    }
}

#[test]
fn suan_ni_followup_exposes_free_breakthrough_without_another_seat_acting() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(25011);
    cfg.season_mechanism = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.round = 5;
    m.seats[0].level = 2;
    m.seats[0].exp = 13;
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 5,
        pendings: vec![10001, 10002, 10003, 25],
        selected: 0,
    }];
    let wait = SeatPlan {
        defer_talent_select: true,
        feed: false,
        upgrade: false,
        ..Default::default()
    };
    let mut plans = vec![wait; SEAT_COUNT];
    plans[0].xianmo_choice = Some(3);
    m.begin_round_economy(&plans).unwrap();
    assert!(m.seats[0].talent_candidates.is_empty());
    m.seats[0].xian_mo.strategies[0].pendings = vec![25001, 25010, 25011];
    plans[0].xianmo_choice = Some(2);
    m.apply_replace_wave(&plans).unwrap();
    assert_eq!(m.pending_round_invalid, 0);
    assert_eq!(m.seats[0].xian_mo.selection_round(25011), Some(5));
    assert_eq!(m.seats[0].level, 2);
    let offered = m.seats[0].talent_candidates.clone();
    assert!(!offered.is_empty());
    m.ensure_windows();
    assert_eq!(m.seats[0].talent_candidates, offered);
}

#[test]
fn suan_ni_replace_wave_confirms_nonfirst_then_allows_explicit_use() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(25012);
    cfg.season_mechanism = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![2001, 25],
        selected: 0,
    }];
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].xianmo_choice = Some(1);
    m.begin_round_economy(&plans).unwrap();
    assert_eq!(m.seats[0].xian_mo.strategies[0].selected, 0);

    m.seats[0].xian_mo.strategies[0].pendings = vec![25013, 25012, 25006];
    let before = m.seats[0].chance;
    m.apply_replace_wave(&plans).unwrap();
    assert_eq!(m.round, 1);
    assert_eq!(m.pending_round_invalid, 0);
    assert_eq!(m.seats[0].xian_mo.selection_round(25012), Some(1));
    assert_eq!(m.seats[0].chance, before);
    assert_eq!(m.seats[0].xian_mo.prefer_realm_remaining, 0);

    m.apply_replace_wave(&plans).unwrap();
    assert_eq!(m.pending_round_invalid, 1);
    assert_eq!(m.seats[0].xian_mo.strategies[0].selected, 25012);
    plans[0].xianmo_choice = None;
    plans[0].xianmo_uses = vec![25012];
    m.apply_replace_wave(&plans).unwrap();
    assert_eq!(m.pending_round_invalid, 1);
    assert_eq!(m.seats[0].chance, before + 4);
    assert_eq!(m.seats[0].xian_mo.prefer_realm_remaining, 3);
    m.round = 2;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].xian_mo.selection_round(25012), Some(1));
    assert_eq!(m.seats[0].xian_mo.prefer_realm_remaining, 0);
    assert_eq!(m.seats[0].xian_mo.counters.get(&25012), Some(&1));
}

#[test]
fn xianmo_2015_limited_deck_cap() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(1232);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    m.phase = GamePhase::Arrange;
    m.round = 5;
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 5, pendings: vec![2015, 2001, 2002, 2], selected: 0,
    }];
    assert_eq!(m.limited_deck_cap(0), 2);
    assert!(!m.seats[0].perms.contains_key("10049"));
    m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].perms.get("10049"), Some(&1));
    assert_eq!(m.limited_deck_cap(0), 3);
    assert_eq!(m.limited_deck_cap(1), 2);
}

#[test]
fn xianmo_7110_grants_replace_chance_only_to_the_real_first_player() {
    use yixian_engine::PlayerSide::P1;
    let mut m = capture_ready(2, [0, 1, 2, 3, 4, 5, 6, 7]);
    m.seats[7].eliminated = true;
    let pairs = m.clone().pair_current_round().unwrap();
    assert_eq!(pairs.iter().filter(|pair| pair.is_mirror).count(), 1);
    let mut expected = [0; SEAT_COUNT];
    for pair in pairs {
        let played = capture_played_fixture(&m, pair);
        if played.first_player_side == P1 {
            expected[pair.p1] += 1;
        } else if !pair.is_mirror {
            expected[pair.p2] += 1;
        }
    }
    for seat in 0..SEAT_COUNT {
        hold_xianmo(&mut m, seat, 7110);
        m.seats[seat].chance = 0;
    }

    let results = m.run_round_battles().unwrap();
    assert!(results.iter().all(|(_, summary)| summary.actor_turn_count >= 0));
    assert_eq!(std::array::from_fn(|i| m.seats[i].chance), expected);
}

#[test]
fn post_economy_search_prices_the_hand_left_after_real_grid_moves() {
    use yixian_engine::PlayerSide::{P1, P2};
    let mut m = MatchState::new(config(9127)).unwrap();
    m.phase = GamePhase::Arrange;
    let stock = [9, 1_000_005, 9];
    m.seats[0].hand = stock.to_vec();
    m.seats[0].grid = vec![0; 2];
    m.seats[1].hand.clear();
    m.seats[1].grid = vec![1_000_005; 2];
    publish_previous_fighters(&mut m);
    let price = |stock_at_deploy| {
        m.beam_deploy_inner(0, &stock, 2, &[1], None, None, false, stock_at_deploy, 0.0).unwrap()
    };
    let before = price(None);
    let after = price(Some(&stock));
    let mut at_payment = m.clone();
    at_payment.seats[0].grid[0] = at_payment.seats[0].hand.pop().unwrap();
    for lite in [false, true] {
        assert_eq!(at_payment.beam_deploy_payment_hint(0, &stock, 2, &[1], lite).unwrap(), after);
    }
    assert_eq!(before, [1_000_005, 9]);
    assert_eq!(after, [9, 9]);

    for (formation, expected_wins, expected_margin) in [(before, 1, 1), (after, 2, 69)] {
        let mut played = m.clone();
        for (grid_index, card) in formation.iter().enumerate() {
            let hand_index = played.seats[0].hand.iter().position(|c| c == card).unwrap();
            played.step(0, GlobalAction::MoveToGrid { hand_index, grid_index }).unwrap();
        }
        assert_eq!(played.seats[0].hand.len(), 1);
        let mut wins = 0;
        let mut margin = 0;
        for side in [P1, P2] {
            let fixture = played.build_battle_fixture(0, 1, side).unwrap();
            let result = yixian_engine::run_replay_fixture(&fixture).unwrap();
            wins += i32::from(result.winner_side == P1);
            margin += result.hp_delta_p1_minus_p2;
        }
        assert_eq!((wins, margin), (expected_wins, expected_margin));
    }
}

#[test]
fn wanxiang_only_rotates_the_opening_sect_pool_after_a_paid_choice() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(39001);
    c.season_mechanism = 10;
    c.roster[0] = ProfileId::new(4_000_004, 5).unwrap();
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    let before = m.pools[0].as_ref().unwrap().remaining_for_seat(4, None);
    let other = m.pools[0].as_ref().unwrap().remaining_for_seat(2, Some(5));
    m.seats[0].chance = 3;
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1, pendings: vec![39002, 39001, 24], selected: 0,
    }];
    let hand = m.seats[0].hand.clone();
    let pool = m.pools[0].take();
    assert!(m.step_select_xian_mo(0, 1).is_err());
    assert_eq!(m.seats[0].chance, 3);
    assert!(m.seats[0].xian_mo.held().is_empty());
    m.pools[0] = pool;
    m.step_select_xian_mo(0, 1).unwrap();
    let after = m.pools[0].as_ref().unwrap().remaining_for_seat(4, None);
    for (&id, &count) in &before {
        if (10_000_102..=10_000_109).contains(&id) {
            assert!(!after.contains_key(&id));
        } else {
            assert_eq!(after.get(&id), Some(&count));
        }
    }
    assert_eq!(before.len(), after.len());
    for id in 10_000_090..=10_000_097 {
        assert!(!before.contains_key(&id));
        assert!(matches!(after.get(&id), Some(6 | 8)));
    }
    assert_eq!(m.seats[0].xian_mo.temp_arr_datas[&39001],
        [10000097, 10000090, 10000091, 10000092, 10000093, 10000094, 10000095, 10000096]);
    assert_eq!(after[&10_000_090], 8);
    assert_eq!(after[&10_000_095], 6);
    assert_eq!(other, m.pools[0].as_ref().unwrap().remaining_for_seat(2, Some(5)));
    assert_eq!(m.seats[0].hand, hand);
    assert_eq!(m.seats[0].chance, 8);
    assert_eq!(crate::xian_mo::fixture_strategies(&m.seats[0].xian_mo).unwrap().0, vec![39001]);
    assert!(m.step_select_xian_mo(0, 1).is_err());
    assert_eq!(m.seats[0].chance, 8);

    // A sanitized opponent gets its public rotation, never private debits.
    m.seats[0].hand.clear();
    m.seats[0].grid.fill(0);
    m.pools[0].as_mut().unwrap().delete_by_card_id(10_000_090, 4);
    m.sanitize_clone_for_seat(1, 9876).unwrap();
    let public = m.pools[0].as_ref().unwrap().remaining_for_seat(4, None);
    assert_eq!(public[&10_000_090], 8);
    assert!(!public.contains_key(&10_000_102));
    assert!(crate::xian_mo::fixture_strategies(&m.seats[0].xian_mo).is_ok());
}

#[test]
fn shunqiziran_39002_grants_five_replace_chances_without_rotating_pool() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(39002);
    c.season_mechanism = 10;
    c.roster[0] = ProfileId::new(4_000_004, 5).unwrap();
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    let before = m.pools[0].as_ref().unwrap().remaining_for_seat(4, None);
    let hand = m.seats[0].hand.clone();
    m.seats[0].chance = 3;
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1, pendings: vec![39002, 39001, 24], selected: 0,
    }];
    m.step_select_xian_mo(0, 0).unwrap();
    assert_eq!(m.seats[0].chance, 8);
    assert_eq!(m.seats[0].hand, hand);
    assert!(!m.seats[0].xian_mo.wanxiang_rotated);
    assert!(!m.seats[0].xian_mo.temp_arr_datas.contains_key(&39001));
    assert_eq!(m.pools[0].as_ref().unwrap().remaining_for_seat(4, None), before);
    assert_eq!(crate::xian_mo::fixture_strategies(&m.seats[0].xian_mo).unwrap().0, vec![39002]);
}

#[test]
fn issue_2_and_4_regression_caps_and_shared_schedule() {
    let mut cfg = config(1);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    let mut m = MatchState::new(cfg).unwrap();
    let mut tables = crate::tables::EnvTables::load_fixed(std::path::Path::new("..")).unwrap();
    m.attach(&mut tables).unwrap();
    let s0 = &m.seats[0].xian_mo.npc_display;
    for seat in 1..SEAT_COUNT {
        assert_eq!(&m.seats[seat].xian_mo.npc_display, s0, "seat {seat} schedule must be shared");
    }
    for seat in 0..SEAT_COUNT {
        assert_eq!(m.seats[seat].perms.get(PHYSIQUE_LIMIT), Some(&6), "seat {seat} R1 cap");
    }
    let non_dx = (0..SEAT_COUNT).find(|&i| m.seats[i].profile.character_id / 1_000_000 != 4).unwrap();
    m.seats[non_dx].perms.insert(PHYSIQUE_LIMIT.into(), 6);
    m.seats[non_dx].physique_noheal = 4;
    m.seats[non_dx].perms.insert(PHYSIQUE.into(), 4);
    m.seats[non_dx].add_clamped_physique(10);
    assert_eq!(m.seats[non_dx].effective_physique(), 6);
}
