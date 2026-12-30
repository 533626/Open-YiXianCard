//! Global env tests (split from `global_env`).

use super::*;

#[test]
fn search_uses_paired_draws_separate_from_round_settlement() {
    use yixian_engine::PlayerSide;

    let m = MatchState::new(config(29001)).unwrap();
    let actual = m.build_battle_fixture(0, 1, PlayerSide::P1).unwrap();
    let expected = stream_seed(m.config.seed, 0, m.round, "battle:1") as u32;
    assert_eq!(
        actual.source.unwrap().synthetic_decision_fallback_seed,
        Some(expected)
    );

    for (grid, side) in [
        (&[1_000_001][..], PlayerSide::P1),
        (&[1_000_005][..], PlayerSide::P2),
    ] {
        let preview = m
            .build_battle_fixture_with_grid(0, 1, side, Some(grid))
            .unwrap();
        let seed = preview.source.unwrap().synthetic_decision_fallback_seed.unwrap();
        assert_eq!(seed, m.planning_battle_seed(0, 1));
        assert_ne!(seed, expected);
    }
}

#[test]
fn puppet_overlay_replaces_board_and_keeps_life() {
    let mut m = MatchState::new(config(1)).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    m.attach(&mut tables).unwrap();
    // Force a loss that would trigger a draw from the puppet's talent 19.
    let opponent = m.peek_next_opponents()[1].unwrap();
    m.seats[opponent].extra_max_hp = 200;
    m.seats[1].blood_loss_counter = 17;
    m.seats[1].talents.clear(); // Only the two natural draws at settlement.
    m.seats[1].life = 2;
    m.seats[1].perms.insert("10023".into(), 7);
    m.seats[1].physique_noheal = 7;
    let real = m.seats[1].clone();
    let mut pool = m.pools[1].clone().unwrap();
    let mut snaps = vec![None; SEAT_COUNT];
    snaps[1] = Some(PuppetSnap {
        talent_card_params: Default::default(),
        xian_mo_temp_arr_datas: Default::default(),
        innate_element: None,
        fzjx_careers: Default::default(),
        level: 2,
        exp: -1,
        extra_max_hp: 4,
        character_id: 1_000_002,
        career_id: 0,
        talents: vec![19, 7],
        grid: vec![4_010_013, 0],
        hand: vec![4_000_006],
        perms: Default::default(),
        talent_resonance_id: None,
        resonance_talent_flags: Default::default(),
        talent_temp_datas: Default::default(),
        fate_strategies: Vec::new(),
        xian_mo_strategies: Vec::new(),
        xian_mo_temp_datas: Default::default(),
    });
    m.puppet_overlay = snaps;
    m.apply_puppet_overlay();
    assert!(m.puppet_overlay.is_empty());
    let saved = serde_json::to_value(&m).unwrap();
    assert!(saved.get("pools").is_none());
    assert!(saved.get("puppetBackups").is_none());
    assert_eq!(m.seats[1].life, real.life);
    assert_eq!(m.seats[1].level, 2);
    assert_eq!(m.seats[1].exp, -1);
    assert!(m.seats[1].perms.is_empty());
    assert_eq!(m.seats[1].physique_noheal, 0);
    assert_eq!(m.seats[1].profile.character_id, 1_000_002);
    assert!(m.seats[1].grid.contains(&4_010_013));
    assert_eq!(m.seats[0].level, 1);
    assert_eq!(m.seats[0].life, 100);

    m.phase = GamePhase::Battle;
    let (_, capture) = m.run_round_battles_with_capture_options(false, true).unwrap();
    let board = capture.public_boards.iter().find(|b| b.seat == 1).unwrap();
    assert_eq!(board.level, 2);
    assert_eq!(board.used[0], 4_010_013);
    assert_eq!(m.seats[1].life, 1);
    assert!(m.seats[1].life_lock_used);
    assert_eq!(m.seats[1].survival_used, [7]);
    assert_eq!(m.seats[1].profile, real.profile);
    assert_eq!(m.seats[1].level, real.level);
    assert_eq!(m.seats[1].grid, real.grid);
    assert_eq!(m.seats[1].hand, real.hand);

    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    let mut expected = real.hand;
    expected.extend((0..2).map(|_| pool.draw(Some(2), None, 1).unwrap()));
    assert_eq!(m.seats[1].hand, expected);
}

#[test]
fn puppet_overlay_applies_season_ten_perms_and_xianmo_strategies() {
    let mut m = MatchState::new(config(2)).unwrap();
    m.seats[2].physique_noheal = 64;
    m.seats[2].xian_mo.physique_cap_bonus = 1;
    let mut snaps = vec![None; SEAT_COUNT];
    let mut perms = std::collections::BTreeMap::new();
    perms.insert("10023".to_string(), 60);
    perms.insert("10024".to_string(), 80);
    let mut xm_temps = std::collections::BTreeMap::new();
    xm_temps.insert(2009, 3);
    snaps[2] = Some(PuppetSnap {
        talent_card_params: Default::default(),
        xian_mo_temp_arr_datas: Default::default(),
        innate_element: None,
        fzjx_careers: Default::default(),
        level: 5,
        exp: 75,
        extra_max_hp: 30,
        character_id: 4_000_004,
        career_id: 1,
        talents: vec![183, 184],
        grid: vec![4_010_013, 0],
        hand: vec![],
        perms,
        talent_resonance_id: Some(59),
        resonance_talent_flags: [("59".into(), 1)].into(),
        talent_temp_datas: Some([("183".into(), 3)].into()),
        fate_strategies: Vec::new(),
        xian_mo_strategies: vec![2009, 25, 24003],
        xian_mo_temp_datas: xm_temps,
    });
    m.puppet_overlay = snaps;
    m.apply_puppet_overlay();
    assert_eq!(m.seats[2].profile.character_id, 4_000_004);
    assert_eq!(m.seats[2].profile.career_id, 1);
    assert_eq!(m.seats[2].talent_resonance_id, Some(59));
    assert_eq!(m.seats[2].resonance_flags["59"], 1);
    assert_eq!(m.seats[2].physique_cap_wins, 3);
    assert_eq!(m.seats[2].perms.get("10023"), Some(&60));
    let fixture = m.build_battle_fixture(2, 0, yixian_engine::PlayerSide::P1).unwrap();
    assert_eq!(fixture.players.p1.permanent_buff_temp_datas["10023"], 60);
    assert_eq!(fixture.players.p1.permanent_buff_temp_datas["10024"], 80);
    assert_eq!(m.seats[2].xian_mo.held(), vec![2009, 24003]);
    assert_eq!(m.seats[2].xian_mo.temp_datas.get(&2009), Some(&3));
}

#[test]
fn recorded_private_effects_replace_local_ones_for_one_battle() {
    let mut m = MatchState::new(config(2)).unwrap();
    let s = &mut m.seats[1];
    s.innate_element = Some("metal".into());
    s.bottle_cards = [7_000_003, 0, 0];
    s.wujian_cards = [1_000_026, 0, 0];
    s.xian_mo.wujian_learned = vec![1_000_026];
    s.xian_mo.temp_arr_datas.insert(30005, vec![1]);
    s.xian_mo.armed_3013 = true;
    s.xian_mo.charges_3013 = 2;
    let snap = serde_json::from_value(serde_json::json!({
        "characterId": 1000006, "level": 5, "exp": 54, "extraMaxHp": 0,
        "grid": [1000042], "talents": [109, 189, 192, 199, 105, 154, 188],
        "innateElement": "wood", "fzjxCareers": {"2": 4, "3": 4},
        "talentCardParams": {"189": [1010042], "199": [0, 7000023, 0]},
        "talentTempDatas": {"105": 0, "154": 1}, "talentResonanceId": 131,
        "resonanceTalentFlags": {"131": 1}, "perms": {"10060": 10, "20078": 1},
        "xianMoStrategies": [30005, 3013], "xianMoTempArrDatas": {"30005": [3, 0, 8]}
    })).unwrap();
    m.puppet_overlay = vec![None, Some(snap)];
    m.apply_puppet_overlay();
    let build = |m: &MatchState| m.build_battle_fixture(1, 0, yixian_engine::PlayerSide::P1)
        .unwrap().players.p1;
    let p = build(&m);
    assert!(p.talents.contains(&30109));
    assert_eq!(p.talent_card_params["189"], [1_000_042]);
    assert_eq!(p.talent_card_params["199"], [0, 7_000_023, 0]);
    assert_eq!(p.xian_mo_temp_arr_datas["30005"], [3]);
    assert_eq!(p.permanent_buff_temp_datas["10060"], 10);
    assert_eq!(p.permanent_buff_temp_datas["20078"], 1);
    assert_eq!(p.resonance_talent_flags["131"], 1);
    assert_eq!(m.seats[1].remaining_life_lock(154), 1);
    assert!(m.seats[1].jiangsha_used);
    assert_eq!(m.seats[1].fzjx_careers.len(), 2);
    assert_eq!(m.seats[1].wujian_cards, [0; 3]);
    m.restore_puppet_seats();
    assert_eq!(m.seats[1].bottle_cards, [7_000_003, 0, 0]);
    assert_eq!(m.seats[1].xian_mo.wujian_learned, [1_000_026]);
    assert_eq!(m.seats[1].xian_mo.temp_arr_datas[&30005], [1]);
    assert!(!m.seats[1].jiangsha_used);
    assert!(m.seats[1].survival_used.is_empty());
    assert!(!m.seats[1].life_lock_used);
    // Legacy snapshots without private fields use an empty bottle, no
    // simulated selectors, and zero preparation/retrain counters.
    m.seats[1].xian_mo.retrain_through_36004 = 5;
    m.seats[1].sword_forging_attack = 12;
    m.puppet_overlay = vec![None, Some(serde_json::from_value(serde_json::json!({
        "characterId": 3000006, "level": 2, "exp": 10, "extraMaxHp": 0,
        "grid": [7000023], "talents": [199]
    })).unwrap())];
    m.apply_puppet_overlay();
    let p = build(&m);
    assert_eq!(p.talent_card_params["199"], [0; 3]);
    assert!(!p.permanent_buff_temp_datas.contains_key("10060"));
    assert!(p.xian_mo_temp_arr_datas.is_empty());
    assert!(!p.talent_card_params.contains_key("189"));
    assert!(!p.talent_temp_datas.contains_key("92"));
    assert_eq!(m.seats[1].xian_mo.retrain_through_36004, 0);
    m.restore_puppet_seats();
    assert_eq!(m.seats[1].xian_mo.retrain_through_36004, 5);
    assert_eq!(m.seats[1].sword_forging_attack, 12);
}

#[test]
fn battle_bridge_sets_used_card_base_ids_and_guards_7038_no_upgrade() {
    let mut m = MatchState::new(config(2)).unwrap();
    m.seats[0].grid = vec![4_000_001, 4_010_002, 0, 0, 0, 0, 0, 0];
    let p1 = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap().players.p1;
    assert_eq!(p1.last_round_used_card_base_ids, vec![4_000_001, 4_000_002, 0, 0, 0, 0, 0, 0]);

    let tables = crate::tables::EnvTables::load_fixed(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap(),
    )
    .unwrap();
    let mut state = crate::xian_mo::XianMoState::default();
    state.strategies.push(crate::xian_mo::XianMoSelection {
        id: 0,
        pendings: vec![7038],
        selected: 7038,
    });
    let mut grid = vec![10_000_079, 10_000_081, 0];
    crate::xian_mo::apply_post_battle_7038(&state, Some(&tables.cards), &mut grid);
    assert_eq!(grid, vec![10_000_079, 10_000_081, 0]);
}

#[test]
fn recorded_landing_effects_only_describe_the_supplied_combat_board() {
    let mut m = MatchState::new(config(2)).unwrap();
    for id in [34001, 39001] {
        m.seats[2].xian_mo.transformed_34001 = true;
        m.seats[2].xian_mo.temp_arr_datas.insert(30005, vec![4]);
        m.puppet_overlay = vec![None; SEAT_COUNT];
        m.puppet_overlay[2] = Some(serde_json::from_value(serde_json::json!({
            "characterId": 4000004, "level": 5, "exp": 54, "extraMaxHp": 0,
            "grid": [10000004], "talents": [], "xianMoStrategies": [id, 2009]
        })).unwrap());
        m.apply_puppet_overlay();
        assert!(!m.seats[2].xian_mo.transformed_34001);
        assert!(!m.seats[2].xian_mo.temp_arr_datas.contains_key(&30005));
        assert!(crate::xian_mo::fixture_strategies(&m.seats[2].xian_mo).is_err());
        let build = |state: &MatchState| {
            state.build_battle_fixture(2, 0, yixian_engine::PlayerSide::P1)
        };
        let player = build(&m).unwrap().players.p1;
        assert_eq!(player.xian_mo_strategies, vec![id, 2009]);
        assert_eq!(player.cards[0].id, 10_000_004);
        m.seats[0].xian_mo = m.seats[2].xian_mo.clone();
        assert!(build(&m).is_err());
        m.seats[0].xian_mo = Default::default();
        m.round += 1;
        assert!(build(&m).is_err());
    }
}

#[test]
fn physical_grid_preserves_empty_slots_own_puppet_and_all_empty() {
    let a = 4_010_013;
    let b = 4_000_006;
    assert!(yixian_engine::original_card_definition_by_id(a).is_some());
    assert!(yixian_engine::original_card_definition_by_id(b).is_some());
    let ids = |player: &yixian_engine::FixturePlayer| -> Vec<i64> {
        player.cards.iter().map(|c| c.id).collect()
    };

    let mut m = MatchState::new(config(41)).unwrap();
    m.seats[0].grid = vec![a, 0, b, 0];
    m.seats[1].grid = vec![a, 0, b, 0];
    let fixture = m
        .build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1)
        .unwrap();
    assert_eq!(ids(&fixture.players.p1), vec![a, 0, b, 0]);
    assert_eq!(fixture.players.p1.active_slot_count, 4);
    assert_eq!(ids(&fixture.players.p2), vec![a, 0, b, 0]);
    assert_eq!(fixture.players.p2.active_slot_count, 4);

    let fixture = m
        .build_battle_fixture_with_grid(0, 1, yixian_engine::PlayerSide::P1, Some(&[a, b]))
        .unwrap();
    assert_eq!(ids(&fixture.players.p1), vec![a, b, 0, 0]);
    assert_eq!(fixture.players.p1.active_slot_count, 4);

    let mut m = MatchState::new(config(42)).unwrap();
    let mut snaps = vec![None; SEAT_COUNT];
    snaps[1] = Some(PuppetSnap {
        talent_card_params: Default::default(),
        xian_mo_temp_arr_datas: Default::default(),
        innate_element: None,
        fzjx_careers: Default::default(),
        level: 2,
        exp: 12,
        extra_max_hp: 0,
        character_id: 1_000_002,
        career_id: 0,
        talents: Vec::new(),
        grid: vec![a, 0, b, 0],
        hand: Vec::new(),
        perms: Default::default(),
        talent_resonance_id: None,
        resonance_talent_flags: Default::default(),
        talent_temp_datas: Default::default(),
        fate_strategies: Vec::new(),
        xian_mo_strategies: Vec::new(),
        xian_mo_temp_datas: Default::default(),
    });
    m.puppet_overlay = snaps;
    m.apply_puppet_overlay();
    assert_eq!(m.seats[1].grid, vec![a, 0, b, 0]);
    let fixture = m
        .build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1)
        .unwrap();
    assert_eq!(ids(&fixture.players.p2), vec![a, 0, b, 0]);
    assert_eq!(fixture.players.p2.active_slot_count, 4);

    let mut m = MatchState::new(config(43)).unwrap();
    m.seats[0].grid = vec![0, 0, 0, 0];
    let fixture = m
        .build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1)
        .unwrap();
    assert_eq!(ids(&fixture.players.p1), vec![0, 0, 0, 0]);
    assert_eq!(fixture.players.p1.active_slot_count, 4);

    let mut m = MatchState::new(config(44)).unwrap();
    m.seats[1].grid = vec![a, 0, 0];
    let mut snaps = vec![None; SEAT_COUNT];
    snaps[1] = Some(PuppetSnap {
        talent_card_params: Default::default(),
        xian_mo_temp_arr_datas: Default::default(),
        innate_element: None,
        fzjx_careers: Default::default(),
        level: 2,
        exp: 12,
        extra_max_hp: 0,
        character_id: 1_000_002,
        career_id: 0,
        talents: Vec::new(),
        grid: vec![a, 9_999_999, b],
        hand: Vec::new(),
        perms: Default::default(),
        talent_resonance_id: None,
        resonance_talent_flags: Default::default(),
        talent_temp_datas: Default::default(),
        fate_strategies: Vec::new(),
        xian_mo_strategies: Vec::new(),
        xian_mo_temp_datas: Default::default(),
    });
    m.puppet_overlay = snaps;
    m.apply_puppet_overlay();
    assert_eq!(m.seats[1].grid, vec![a, 0, 0]);
}

fn config(seed: u64) -> MatchConfig {
    MatchConfig {
        seed,
        season_mechanism: 0,
        roster: (0..SEAT_COUNT)
            .map(|i| ProfileId::new(2_000_004, 2 + (i % 4) as i64).unwrap())
            .collect(),
        max_rounds: 2,
    }
}

#[test]
fn season_ten_attach_samples_schedules_and_r1_offers() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(11);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    assert_eq!(m.phase, GamePhase::Arrange);
    for s in &m.seats {
        let xm = &s.xian_mo;
        assert_eq!(xm.npc_display.len(), 3);
        assert_eq!(xm.npc_display[0].1, 1);
        let entry = xm.strategies.iter().find(|s| s.id == 1).expect("R1 offer");
        assert_eq!(entry.selected, 0);
        assert!((2..=4).contains(&entry.pendings.len()));
    }
    let kinds = m.legal_actions(0).unwrap();
    assert!(kinds.contains(&ActionKind::SelectXianMo));
    assert!(kinds.contains(&ActionKind::SelectFuMoGrid));
    assert!(kinds.contains(&ActionKind::UseXianMo));
    let mut m0 = MatchState::new(config(11)).unwrap();
    m0.attach(&mut tables).unwrap();
    let kinds0 = m0.legal_actions(0).unwrap();
    assert!(!kinds0.contains(&ActionKind::SelectXianMo));
    assert!(!kinds0.contains(&ActionKind::SelectFuMoGrid));
    assert!(!kinds0.contains(&ActionKind::UseXianMo));
}

#[test]
fn rejects_season_mechanisms() {
    for season in [1, 9, 11, 12] {
        let mut c = config(1);
        c.season_mechanism = season;
        assert!(
            matches!(MatchState::new(c), Err(GlobalError::InvalidConfig(_))),
            "season {season} must be rejected"
        );
    }
    let mut c = config(1);
    c.season_mechanism = 10;
    assert!(MatchState::new(c).is_ok());
}

#[test]
fn career_only_in_career_phase_and_once() {
    let mut m = MatchState::new(config(7)).unwrap();
    assert!(matches!(
        m.step(0, GlobalAction::SelectCareer { career_id: 5 }),
        Err(GlobalError::WrongPhase { .. })
    ));
    m.advance_phase().unwrap();
    assert_eq!(m.phase, GamePhase::CareerSelect);
    m.pools = vec![Some(crate::card_pool::CardPool::from_entries(vec![], 7))];
    m.step(0, GlobalAction::SelectCareer { career_id: 5 })
        .unwrap();
    assert_eq!(m.seat(0).unwrap().career_id, Some(5));
    assert!(matches!(
        m.step(0, GlobalAction::SelectCareer { career_id: 3 }),
        Err(GlobalError::IllegalAction(_))
    ));
}

#[test]
fn unmodeled_effects_fail_closed() {
    let mut m = MatchState::new(config(3)).unwrap();
    m.phase = GamePhase::Arrange;
    assert!(matches!(
        m.step(0, GlobalAction::Refine { hand_index: 0 }),
        Err(GlobalError::Unmodeled(_))
    ));
}

#[test]
fn rng_streams_are_deterministic_and_seat_isolated() {
    assert_eq!(stream_seed(42, 0, 1, "draw"), stream_seed(42, 0, 1, "draw"));
    assert_ne!(stream_seed(42, 0, 1, "draw"), stream_seed(42, 1, 1, "draw"));
    assert_ne!(
        stream_seed(42, 0, 1, "draw"),
        stream_seed(42, 0, 1, "talent")
    );
}

#[test]
fn batch_step_and_placements() {
    let mut env = BatchEnv::reset(vec![config(1), config(2)]).unwrap();
    let actions = vec![vec![GlobalAction::Pass; SEAT_COUNT]; 2];
    let out = env.step_batch(&actions).unwrap();
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].len(), SEAT_COUNT);
    let mut m = MatchState::new(config(9)).unwrap();
    for seat in 1..SEAT_COUNT {
        m.apply_life_damage(seat, 200).unwrap();
    }
    assert_eq!(m.phase, GamePhase::MatchEnd);
    let placements = m.placements();
    assert_eq!(placements[0], Some(1));
    assert_eq!(placements[1], Some(8));
}

#[test]
fn refine_feed_and_panels_execute_with_card_table() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    let mut m = MatchState::new(config(13)).unwrap();
    m.cards = Some(crate::cards::CardTable::load(&path).unwrap().into());
    m.pools = vec![Some(crate::card_pool::CardPool::from_entries(vec![], 13))];
    m.talents = Some(crate::talents::TalentTable::default().into());
    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![2, 5, 2, 4];
    m.step(
        0,
        GlobalAction::Feed {
            hand_index: 0,
            grid_index: 0,
        },
    )
    .unwrap();
    assert_eq!(m.seat(0).unwrap().hand, vec![5, 10_002, 4]);
    assert_eq!(m.seat(0).unwrap().exp, 1);
    m.step(0, GlobalAction::Refine { hand_index: 1 }).unwrap();
    assert_eq!(m.seat(0).unwrap().hand, vec![5, 4]);
    assert_eq!(m.seat(0).unwrap().exp, 2);
    m.phase = GamePhase::DaoyunSelect;
    m.seats[0].daoyun_candidates = vec![27, 100];
    m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seat(0).unwrap().selected_daoyun, vec![27]);
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66, 9];
    m.step(0, GlobalAction::SelectTalent { choice_index: 1 })
        .unwrap();
    assert_eq!(m.seat(0).unwrap().talents, vec![9]);
    assert_eq!(m.seat(0).unwrap().level, 2);
}

#[test]
fn original_client_build_27235079_r1_refine_receipts() {
    // One observed seat, build 27235079, round 1, after the three recorded
    // replacements. This verifies application of the three refinements,
    // not the generation of the hand or the Phantom offer.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut cfg = config(1);
    cfg.season_mechanism = 10;
    let mut state = MatchState::new(cfg).unwrap();
    state.cards = Some(
        crate::cards::CardTable::load(&root.join("shared/data/original-card-configs.json"))
            .unwrap()
            .into(),
    );
    state.talents = Some(
        crate::talents::TalentTable::load(&root.join(crate::tables::TALENT_ARCHIVE))
            .unwrap()
            .into(),
    );
    state.phase = GamePhase::Arrange;
    let s = &mut state.seats[0];
    s.hand = vec![4_000_011, 4_000_013, 4_000_023, 4_000_013, 4_000_023, 4_000_061];
    s.exp = 0;
    s.chance = 0;
    s.xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![30_013, 24],
        selected: 30_013,
    });
    let receipts: [(i64, i64, &[i64]); 3] = [
        (4_000_011, 1, &[4_000_013, 4_000_023, 4_000_013, 4_000_023, 4_000_061]),
        (4_000_061, 2, &[4_000_013, 4_000_023, 4_000_013, 4_000_023]),
        (4_000_013, 3, &[4_000_023, 4_000_013, 4_000_023]),
    ];
    for (card, exp, hand) in receipts {
        let hand_index = state.seats[0].hand.iter().position(|&id| id == card).unwrap();
        state.step(0, GlobalAction::Refine { hand_index }).unwrap();
        let s = state.seat(0).unwrap();
        assert_eq!((s.exp, s.chance, s.hand.as_slice()), (exp, 0, hand), "card {card}");
    }
}

#[test]
fn official_27235079_round9_suan_ni_skip_then_pick_25004_receipt() {
    // Evidence: official practice client, Steam build 27235079, round 9.
    // First menu [21005,21001,21002,25]; the player selected skip 25; the
    // authoritative suanNi record became
    // {id:9, pendings:[21005,21001,21002,25], selected:25}; the following
    // menu was [25007,25004,25014] and the player picked 25004.
    //
    // Menu generation is UNVERIFIED here: after a suanNi skip the ENV
    // samples the replacement 3-choice from its own
    // stream_seed(config.seed, seat, round, "suanNi") stream, and the
    // harness seed cannot reproduce the original server menu. Phase A
    // asserts only the authoritative skip/suanNi state and the sampled
    // menu's shape (3 distinct NPC-25 strategies, entry still pending);
    // phase B injects the observed menu as authoritative state into the
    // pending entry and drives it through the normal SelectXianMo and
    // UseXianMo entries. The round-9 grid is the before-state of the
    // 25004 use receipt exercised above.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(27235079);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    assert_eq!(m.phase, GamePhase::Arrange);
    assert!(m.xianmo.as_ref().unwrap().is_suan_ni_skip(25));
    m.round = 9;
    let grid_before: Vec<i64> = vec![
        3010001, 4010023, 4000036, 3000007, 4000068, 4010004, 4000030, 4000062,
    ];
    let s = &mut m.seats[0];
    s.grid = grid_before.clone();
    s.xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 9,
        pendings: vec![21005, 21001, 21002, 25],
        selected: 0,
    }];
    let (hand_before, chance_before, life_before, exp_before) =
        (s.hand.clone(), s.chance, s.life, s.exp);
    m.step(0, GlobalAction::SelectXianMo { choice_index: 3 })
        .unwrap();
    let expected_suan_ni = crate::xian_mo::XianMoSelection {
        id: 9,
        pendings: vec![21005, 21001, 21002, 25],
        selected: 25,
    };
    let s = m.seat(0).unwrap();
    assert_eq!(s.xian_mo.suan_ni.as_ref(), Some(&expected_suan_ni));
    assert!(s.xian_mo.suan_ni_used);
    assert!(!s.xian_mo.suan_ni_explicit);
    assert_eq!(s.hand, hand_before);
    assert_eq!((s.chance, s.life, s.exp), (chance_before, life_before, exp_before));
    assert_eq!(s.grid, grid_before);
    let entry = s.xian_mo.strategies.iter().find(|e| e.id == 9).unwrap();
    assert_eq!(entry.selected, 0);
    assert_eq!(entry.pendings.len(), 3);
    let mut distinct = entry.pendings.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), 3);
    let tables = m.xianmo.as_ref().unwrap();
    for &id in &entry.pendings {
        assert!(id >= 1000, "replacement menu carries no skip: {id}");
        assert_eq!(tables.strategy(id).map(|r| r.npc), Some(25), "id {id}");
    }
    assert!(s.xian_mo.held().is_empty());
    let entry = m.seats[0]
        .xian_mo
        .strategies
        .iter_mut()
        .find(|e| e.id == 9)
        .unwrap();
    entry.pendings = vec![25007, 25004, 25014];
    entry.selected = 0;
    m.step(0, GlobalAction::SelectXianMo { choice_index: 1 })
        .unwrap();
    let s = m.seat(0).unwrap();
    let entry = s.xian_mo.strategies.iter().find(|e| e.id == 9).unwrap();
    assert_eq!(entry.pendings, vec![25007, 25004, 25014]);
    assert_eq!(entry.selected, 25004);
    assert!(s.xian_mo.held().contains(&25004));
    assert_eq!(s.xian_mo.counters.get(&25004), Some(&0));
    assert_eq!(s.xian_mo.temp_datas.get(&25004), Some(&0));
    assert!(s.xian_mo.suan_ni_explicit);
    assert_eq!(s.xian_mo.suan_ni.as_ref(), Some(&expected_suan_ni));
    assert_eq!(s.hand, hand_before);
    assert_eq!((s.chance, s.life, s.exp), (chance_before, life_before, exp_before));
    assert_eq!(s.grid, grid_before);
    m.step(0, GlobalAction::UseXianMo { strategy_id: 25004 })
        .unwrap();
    let s = m.seat(0).unwrap();
    assert_eq!(
        s.grid,
        vec![3010001, 4010023, 4010036, 3000007, 4000068, 4010004, 4000030, 4000062]
    );
    assert_eq!(s.xian_mo.counters.get(&25004), Some(&1));
}

#[test]
fn official_27235079_round4_daoyun_select_4000036_receipt() {
    // Evidence: official practice client, Steam build 27235079, round 4,
    // adjacent GameStatus snapshots. Before: daoYun selection
    // id=4, candidates [27,4000036,4000063,4000066,4000041], selected=0,
    // daoYun=0, hand=[4000020,4000028,3000006,4000019], exp=12, life=90.
    // The player chose 4000036; the immediate next server status keeps
    // hand/exp/life identical and reports daoYun=4000036 and
    // selected=4000036 on that same selection. This witness covers only
    // that observed transition: no candidate generation (server offer,
    // injected as authoritative before-state) and no grant timing beyond
    // the next snapshot (the picked card is 4000036, a realm-4 card, so
    // the ENV holds it in `daoyun_owed` — released into hand when the
    // seat reaches realm 4 — which is why hand stays identical here).
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(27235079);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    m.round = 4;
    m.phase = GamePhase::DaoyunSelect;
    assert!(m.legal_actions(0).unwrap().contains(&ActionKind::SelectDaoyun));
    {
        let ct = m.cards.as_ref().unwrap();
        for id in [4000020, 4000028, 3000006, 4000019] {
            assert_eq!(ct.realm(id), 2, "hand card {id}");
        }
        assert_eq!(ct.realm(4000036), 4);
        assert_eq!(ct.realm(4000063), 4);
        assert_eq!(ct.realm(4000066), 5);
        assert_eq!(ct.realm(4000041), 5);
    }
    let s = &mut m.seats[0];
    s.daoyun_candidates = vec![27, 4000036, 4000063, 4000066, 4000041];
    s.selected_daoyun = Vec::new();
    s.dao_yun = 0;
    s.daoyun_owed = Vec::new();
    s.hand = vec![4000020, 4000028, 3000006, 4000019];
    s.exp = 12;
    s.life = 90;
    assert!(s.level < 4, "realm-4 pick must be owed");
    let hand_before = s.hand.clone();
    m.step(0, GlobalAction::SelectDaoyun { choice_index: 1 })
        .unwrap();
    let s = m.seat(0).unwrap();
    assert_eq!(s.dao_yun, 4000036);
    assert_eq!(s.selected_daoyun, vec![4000036]);
    assert!(s.daoyun_candidates.is_empty());
    assert_eq!(s.hand, hand_before);
    assert_eq!((s.exp, s.life), (12, 90));
    assert_eq!(s.daoyun_owed, vec![4000036]);
    assert!(!s.hand.contains(&4000036));
}

#[test]
fn talent_heal_daoyun_owed_and_battle_outcome() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut m = MatchState::new(config(17)).unwrap();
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
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![8];
    let life0 = m.seats[0].life;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].life, life0 + 14);
    m.phase = GamePhase::DaoyunSelect;
    m.seats[0].daoyun_candidates = vec![4000035];
    m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 })
        .unwrap();
    let s = m.seat(0).unwrap();
    assert!(s.hand.contains(&4000035) || s.daoyun_owed.contains(&4000035));
    let mut g = MatchState::new(config(18)).unwrap();
    g.apply_battle_outcome(1, false, 30.0, 5, None).unwrap();
    assert!(g.seat(1).unwrap().life < 100);
    g.apply_battle_outcome(0, true, 30.0, 5, None).unwrap();
    assert_eq!(g.seat(0).unwrap().life, 100);
}

#[test]
fn refine_rewrite_and_talent_grant_classes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let tt = crate::talents::TalentTable::load(
        &root.join("..").join(crate::tables::TALENT_ARCHIVE),
    )
    .unwrap();
    let _ = crate::talents::refine_physique_rewrite(&tt, &[204]);
    let mut m = MatchState::new(config(19)).unwrap();
    m.cards = Some(
        crate::cards::CardTable::load(&root.join("../shared/data/original-card-configs.json"))
            .unwrap()
            .into(),
    );
    m.talents = Some(tt.into());
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![90];
    let hand0 = m.seats[0].hand.len();
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
        .unwrap();
    assert!(m.seats[0].hand.len() >= hand0);
    assert_eq!(m.seats[0].level, 2);
}

#[test]
fn fanqu_appends_the_opening_nunchaku_after_the_five_sect_draws() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(1582300);
    cfg.season_mechanism = 10;
    cfg.roster = vec![ProfileId::new(4_000_005, 6).unwrap(); SEAT_COUNT];
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    let seat = &m.seats[0];
    assert_eq!(seat.hand.len(), 6);
    assert!(seat.hand[..5].iter().all(|&id| tables.cards.get(id).unwrap().sect == Some(4)));
    assert_eq!(seat.hand[5], 219);
    assert!(seat.xian_mo.seen_base_cards.contains(&219));
}

#[test]
fn talent_208_deqi_refunds_fanqu_skipped_exp_and_restores_refine_exp() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let tt = crate::talents::TalentTable::load(
        &root.join("..").join(crate::tables::TALENT_ARCHIVE),
    )
    .unwrap();
    assert_eq!(crate::talents::refine_physique_rewrite(&tt, &[204]), Some(1));
    assert_eq!(crate::talents::refine_physique_rewrite(&tt, &[204, 208]), None);
    let mut m = MatchState::new(config(21)).unwrap();
    m.cards = Some(
        crate::cards::CardTable::load(&root.join("../shared/data/original-card-configs.json"))
            .unwrap()
            .into(),
    );
    m.talents = Some(tt.into());
    m.phase = GamePhase::Arrange;
    m.seats[0].talents = vec![204, 205, 206, 207];
    m.seats[0].hand = vec![4000001, 4000002, 4000003];
    let exp0 = m.seats[0].exp;
    let phys0 = m.seats[0].physique_noheal;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].exp, exp0);
    assert_eq!(m.seats[0].physique_noheal, phys0 + 2);
    assert_eq!(m.seats[0].fanqu_skipped_exp, 2);

    m.seats[0].level = 4;
    m.phase = GamePhase::TalentSelect;
    m.seats[0].grid = vec![219];
    m.seats[0].talent_candidates = vec![208];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].talents, vec![209, 205, 206, 207, 208]);
    assert_eq!(m.seats[0].grid, vec![220]);
    assert_eq!(m.seats[0].exp, exp0 + 2);
    assert_eq!(m.seats[0].fanqu_skipped_exp, 0);

    m.phase = GamePhase::Arrange;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].exp, exp0 + 3);
    assert_eq!(m.seats[0].physique_noheal, phys0 + 2);
    let mut zero = MatchState::new(config(21)).unwrap();
    zero.talents = m.talents;
    zero.seats[0].talents = vec![204];
    zero.seats[0].level = 4;
    zero.seats[0].talent_candidates = vec![208];
    zero.phase = GamePhase::TalentSelect;
    let exp = zero.seats[0].exp;
    zero.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(zero.seats[0].talents, vec![209, 208]);
    assert_eq!(zero.seats[0].exp, exp);
}

#[test]
fn battle_fixture_bridge_runs_a_battle() {
    let mut m = MatchState::new(config(23)).unwrap();
    m.phase = GamePhase::Battle;
    m.seats[0].grid = vec![20000, 0, 0];
    m.seats[1].grid = vec![20000, 0, 0];
    let fixture = m
        .build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1)
        .unwrap();
    let summary = m.run_battle(&fixture).unwrap();
    assert!(summary.actor_turn_count > 0);
}

#[test]
fn life_lock_saves_once() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut m = MatchState::new(config(29)).unwrap();
    m.talents = Some(
        crate::talents::TalentTable::load(
            &root.join("..").join(crate::tables::TALENT_ARCHIVE),
        )
        .unwrap()
        .into(),
    );
    m.seats[1].talents = vec![7];
    m.apply_life_damage(1, 500).unwrap();
    assert_eq!(m.seat(1).unwrap().life, 1);
    assert!(!m.seat(1).unwrap().eliminated);
    m.apply_life_damage(1, 500).unwrap();
    assert!(m.seat(1).unwrap().eliminated);
}

#[test]
fn sword_choice_becomes_variant_talent_for_kernel() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut m = MatchState::new(config(31)).unwrap();
    m.talents = Some(
        crate::talents::TalentTable::load(
            &root.join("..").join(crate::tables::TALENT_ARCHIVE),
        )
        .unwrap()
        .into(),
    );
    m.phase = GamePhase::Arrange;
    m.seats[0].talents = vec![93];
    m.seats[0].grid = vec![19, 0, 0];
    m.step(
        0,
        GlobalAction::SelectSwordEffect {
            talent_id: 93,
            choice_index: 1,
        },
    )
    .unwrap();
    m.phase = GamePhase::Battle;
    let fixture = m
        .build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1)
        .unwrap();
    assert!(fixture.players.p1.talents.contains(&20_093));
    let base = yixian_engine::original_card_definition_by_id(19).unwrap();
    assert_eq!(fixture.players.p1.cards[0].attack, base.attack);
}

#[test]
fn deployment_moves_execute() {
    let mut m = MatchState::new(config(11)).unwrap();
    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![101, 102, 101];
    m.step(
        0,
        GlobalAction::MoveToGrid {
            hand_index: 0,
            grid_index: 0,
        },
    )
    .unwrap();
    m.step(
        0,
        GlobalAction::MoveToGrid {
            hand_index: 0,
            grid_index: 1,
        },
    )
    .unwrap();
    m.step(
        0,
        GlobalAction::MoveToGrid {
            hand_index: 0,
            grid_index: 0,
        },
    )
    .unwrap();
    assert_eq!(m.seat(0).unwrap().grid[0], 10_101);
    m.step(0, GlobalAction::MoveToHand { grid_index: 1 })
        .unwrap();
    assert_eq!(m.seat(0).unwrap().hand, vec![102]);
    assert!(matches!(
        m.step(0, GlobalAction::MoveToHand { grid_index: 1 }),
        Err(GlobalError::IllegalAction(_))
    ));
}

#[test]
fn full_match_driver_reaches_match_end() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(123);
    cfg.max_rounds = 30;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    assert!(m.seats.iter().all(|s| s.hand.len() >= 5));
    assert!(m.seats.iter().all(|s| s.talents.len() == 1));
    let mut rounds = 0;
    while m.phase != GamePhase::MatchEnd && rounds < 30 {
        m.ensure_windows();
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
                        .filter(|&c| {
                            c != 0 && yixian_engine::original_card_definition_by_id(c).is_some()
                        })
                        .collect(),
                    ..Default::default()
                }
            })
            .collect();
        let report = m.play_round(&plans).unwrap();
        assert_eq!(report.round, rounds + 1);
        rounds += 1;
    }
    assert_eq!(
        m.phase,
        GamePhase::MatchEnd,
        "match must end within max_rounds"
    );
    assert!(m.placements().iter().filter(|p| p.is_some()).count() >= 1);
}

#[test]
fn beam_deploy_picks_a_scoring_formation() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(55)).unwrap();
    m.attach(&mut tables).unwrap();
    let pool: Vec<i64> = m.seats[0]
        .hand
        .iter()
        .chain(m.seats[0].grid.iter())
        .copied()
        .filter(|&c| c != 0 && yixian_engine::original_card_definition_by_id(c).is_some())
        .collect();
    assert!(!pool.is_empty());
    let deploy = m.beam_deploy(0, &pool, 3, &[1, 2, 3]).unwrap();
    assert!(!deploy.is_empty() && deploy.len() <= 3);
    assert!(deploy.iter().all(|c| pool.contains(c)));
}

#[test]
fn beam_deploy_dedups_greedy_and_searches_seed_and_bench() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(55)).unwrap();
    m.attach(&mut tables).unwrap();
    let base_pool: Vec<i64> = m.seats[0]
        .hand
        .iter()
        .chain(m.seats[0].grid.iter())
        .copied()
        .filter(|&c| c != 0 && yixian_engine::original_card_definition_by_id(c).is_some())
        .collect();
    assert!(
        base_pool.len() >= 4,
        "need bench cards, got {:?}",
        base_pool
    );
    let mut pool: Vec<i64> = vec![base_pool[0]; 3];
    pool.extend(base_pool.iter().copied());
    let cap = 3;
    let opponents = [1, 2, 3];
    let deploy = m.beam_deploy(0, &pool, cap, &opponents).unwrap();
    assert!(!deploy.is_empty() && deploy.len() <= cap);
    let mut leftover = pool.clone();
    for &c in deploy.iter() {
        let pos = leftover
            .iter()
            .position(|&x| x == c)
            .expect("deploy must be a multiset subset of pool");
        leftover.remove(pos);
    }
    let score = |formation: &[i64]| -> f64 {
        let mut sc = 0.0;
        for &o in opponents.iter() {
            let (won, hp) = m.eval_duel(0, o, formation).unwrap();
            sc += (if won { 1.0 } else { 0.0 }) + hp as f64 / 1000.0;
        }
        sc / opponents.len() as f64
    };
    let take = cap.min(pool.len());
    let seed = pool[..take].to_vec();
    let deploy_score = score(&deploy);
    let seed_score = score(&seed);
    assert!(
        deploy_score + 1e-9 >= seed_score,
        "final {deploy:?} ({deploy_score}) must match/beat seed {seed:?} ({seed_score})"
    );
    let homo = vec![base_pool[0]; 5];
    let deploy_homo = m.beam_deploy(0, &homo, 3, &opponents).unwrap();
    assert_eq!(deploy_homo, vec![base_pool[0]; 3]);
}

#[test]
fn beam_deploy_reverse_seed_respects_pool_multiset() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(55)).unwrap();
    m.attach(&mut tables).unwrap();
    let base_pool: Vec<i64> = m.seats[0]
        .hand
        .iter()
        .chain(m.seats[0].grid.iter())
        .copied()
        .filter(|&c| c != 0 && yixian_engine::original_card_definition_by_id(c).is_some())
        .collect();
    assert!(
        base_pool.len() >= 4,
        "need at least 4 cards, got {:?}",
        base_pool
    );
    let pool: Vec<i64> = vec![
        base_pool[1],
        base_pool[1],
        base_pool[2],
        base_pool[0],
        base_pool[3],
    ];
    let cap = 4;
    let deploy = m.beam_deploy(0, &pool, cap, &[1, 2, 3]).unwrap();
    assert!(!deploy.is_empty() && deploy.len() <= cap);
    let mut checked: Vec<i64> = Vec::new();
    for &c in deploy.iter() {
        if checked.contains(&c) {
            continue;
        }
        checked.push(c);
        let deploy_count = deploy.iter().filter(|&&x| x == c).count();
        let pool_count = pool.iter().filter(|&&x| x == c).count();
        assert!(
                deploy_count <= pool_count,
                "card {c} deployed {deploy_count} times but pool holds {pool_count}: deploy={deploy:?} pool={pool:?}"
            );
    }
}

#[test]
fn beam_deploy_alternating_outer_loop_is_deterministic_and_valid() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(55)).unwrap();
    m.attach(&mut tables).unwrap();
    let base_pool: Vec<i64> = m.seats[0]
        .hand
        .iter()
        .chain(m.seats[0].grid.iter())
        .copied()
        .filter(|&c| c != 0 && yixian_engine::original_card_definition_by_id(c).is_some())
        .collect();
    assert!(
        base_pool.len() >= 4,
        "need bench cards, got {:?}",
        base_pool
    );
    let mut pool: Vec<i64> = vec![base_pool[0]; 2];
    pool.extend(base_pool.iter().copied());
    let cap = 3;
    let opponents = [1, 2, 3];
    let first = m.beam_deploy(0, &pool, cap, &opponents).unwrap();
    let second = m.beam_deploy(0, &pool, cap, &opponents).unwrap();
    assert_eq!(
        first, second,
        "beam_deploy outer loop must be deterministic"
    );
    assert!(!first.is_empty() && first.len() <= cap);
    let mut leftover = pool.clone();
    for &c in first.iter() {
        let pos = leftover
            .iter()
            .position(|&x| x == c)
            .expect("deploy must be a multiset subset of pool");
        leftover.remove(pos);
    }
}

#[test]
fn beam_deploy_top_tier_seed_and_cyclic_rotations_deterministic_and_multiset() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(55)).unwrap();
    m.attach(&mut tables).unwrap();
    assert!(m.cards.is_some(), "top-tier seed requires a card table");
    let base_pool: Vec<i64> = m.seats[0]
        .hand
        .iter()
        .chain(m.seats[0].grid.iter())
        .copied()
        .filter(|&c| c != 0 && yixian_engine::original_card_definition_by_id(c).is_some())
        .collect();
    assert!(
        base_pool.len() >= 4,
        "need bench cards, got {:?}",
        base_pool
    );
    let mut pool: Vec<i64> = Vec::new();
    for &c in base_pool.iter() {
        let upgraded = c + 10_000;
        if yixian_engine::original_card_definition_by_id(upgraded).is_some()
            && m.cards
                .as_ref()
                .map(|ct| ct.contains(upgraded))
                .unwrap_or(false)
        {
            pool.push(upgraded);
        }
        pool.push(c);
    }
    let cap = 5.min(pool.len());
    let opponents = [1, 2, 3];
    let first = m.beam_deploy(0, &pool, cap, &opponents).unwrap();
    let second = m.beam_deploy(0, &pool, cap, &opponents).unwrap();
    assert_eq!(
        first, second,
        "beam_deploy with top-tier seed and cyclic rotations must be deterministic"
    );
    assert!(!first.is_empty() && first.len() <= cap);
    assert!(
        first.len() >= 3,
        "need len >= 3 to exercise cyclic rotations, got {first:?}"
    );
    let mut leftover = pool.clone();
    for &c in first.iter() {
        let pos = leftover
            .iter()
            .position(|&x| x == c)
            .expect("deploy must be a multiset subset of pool");
        leftover.remove(pos);
    }
    let mut recombined = first.clone();
    recombined.extend(leftover.iter().copied());
    let mut sorted_recombined = recombined.clone();
    sorted_recombined.sort_unstable();
    let mut sorted_pool = pool.clone();
    sorted_pool.sort_unstable();
    assert_eq!(
        sorted_recombined, sorted_pool,
        "deploy + remaining must equal pool as multisets"
    );
    let score = |formation: &[i64]| -> f64 {
        let mut sc = 0.0;
        for &o in opponents.iter() {
            let (won, hp) = m.eval_duel(0, o, formation).unwrap();
            sc += (if won { 1.0 } else { 0.0 }) + hp as f64 / 1000.0;
        }
        sc / opponents.len() as f64
    };
    let ct = m.cards.as_ref().unwrap();
    let mut tier_pool = pool.clone();
    tier_pool.sort_by(|a, b| {
        (crate::cards::card_star(*b), ct.realm(*b))
            .cmp(&(crate::cards::card_star(*a), ct.realm(*a)))
    });
    let take = cap.min(pool.len());
    let top_tier = tier_pool[..take].to_vec();
    let deploy_score = score(&first);
    let top_tier_score = score(&top_tier);
    assert!(
            deploy_score + 1e-9 >= top_tier_score,
            "final {first:?} ({deploy_score}) must match/beat top-tier seed {top_tier:?} ({top_tier_score})"
        );
    for rot in 1..first.len() {
        let rotated: Vec<i64> = first[rot..].iter().chain(&first[..rot]).copied().collect();
        if rotated == first {
            continue;
        }
        let rot_score = score(&rotated);
        assert!(
                deploy_score + 1e-9 >= rot_score,
                "final {first:?} ({deploy_score}) must match/beat its rotation {rotated:?} ({rot_score})"
            );
    }
}

// Expose a synthetic board through normal settlement without advancing
// the inventory used by a fixed-stock solver test.
fn publish_previous_fighters(m: &mut MatchState) {
    let mut prev = m.clone();
    prev.phase = GamePhase::Battle;
    prev.run_round_battles().unwrap();
    assert_eq!(prev.last_fighters.len(), SEAT_COUNT);
    m.round += 1;
    m.last_fighters = prev.last_fighters;
}

#[test]
fn physical_short_deck_no_longer_cycles_faster_than_full() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(55)).unwrap();
    m.attach(&mut tables).unwrap();
    let strong = 1_020_001;
    let filler = 4_000_003;
    assert!(yixian_engine::original_card_definition_by_id(strong).is_some());
    assert!(yixian_engine::original_card_definition_by_id(filler).is_some());
    m.seats[0].level = 3;
    m.seats[0].life = 60;
    m.seats[1].level = 3;
    m.seats[1].life = 22;
    m.seats[1].grid = vec![1_020_001, 1_020_001, 1_020_001];
    publish_previous_fighters(&mut m);
    let pool = vec![strong, strong, filler];
    let cap = 3;
    let opponents = [1];
    let full_score = {
        let (won, hp) = m.eval_duel(0, 1, &pool).unwrap();
        (if won { 1.0 } else { 0.0 }) + hp as f64 / 1000.0
    };
    let short_score = {
        let (won, hp) = m.eval_duel(0, 1, &[strong, strong]).unwrap();
        (if won { 1.0 } else { 0.0 }) + hp as f64 / 1000.0
    };
    assert!(
        full_score > short_score + 1e-9,
        "physical fixture must not favor deleting the filler slot: short-as-[strong, strong, normal] ({short_score}) vs full ({full_score})"
    );
    let chosen = m.beam_deploy(0, &pool, cap, &opponents).unwrap();
    let mut chosen_sorted = chosen.clone();
    chosen_sorted.sort_unstable();
    let mut pool_sorted = pool.clone();
    pool_sorted.sort_unstable();
    assert_eq!(chosen_sorted, pool_sorted);
    let (won, hp) = m.eval_duel(0, 1, &chosen).unwrap();
    let chosen_score = (if won { 1.0 } else { 0.0 }) + hp as f64 / 1000.0;
    assert!(chosen_score > short_score, "beam pick re-scored {chosen_score} vs short {short_score}");
}

#[test]
fn beam_deploy_matches_reference_eval_duel_with_side_with_armed_3013() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(55)).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].xian_mo.armed_3013 = true;
    m.seats[1].xian_mo.armed_3013 = true;
    let pool: Vec<i64> = m.seats[0]
        .hand
        .iter()
        .chain(m.seats[0].grid.iter())
        .copied()
        .filter(|&c| c != 0 && yixian_engine::original_card_definition_by_id(c).is_some())
        .collect();
    assert!(pool.len() >= 4, "need bench cards, got {:?}", pool);
    let cap = 3;
    let opponents = [1, 2, 3];
    // Both the reference and search explicitly price the armed effect.
    let first = m
        .beam_deploy_with_opponents(0, &pool, cap, &opponents, Some(&m.seats), None)
        .unwrap();
    let second = m
        .beam_deploy_with_opponents(0, &pool, cap, &opponents, Some(&m.seats), None)
        .unwrap();
    assert_eq!(
        first, second,
        "beam_deploy must be bit-identical across calls"
    );
    assert!(!first.is_empty() && first.len() <= cap);
    let mut leftover = pool.clone();
    for &c in first.iter() {
        let pos = leftover
            .iter()
            .position(|&x| x == c)
            .expect("deploy must be a multiset subset of pool");
        leftover.remove(pos);
    }
    let real_init = real_initiative_enabled();
    let ref_score = |formation: &[i64]| -> f64 {
        let mut sc = 0.0;
        for &o in opponents.iter() {
            let sides: Vec<yixian_engine::PlayerSide> = if !real_init {
                vec![yixian_engine::PlayerSide::P1, yixian_engine::PlayerSide::P2]
            } else {
                let s1 = &m.seats[0];
                let s2 = &m.seats[o];
                let sc1 = s1.exp + m.seat_speed_for(s1, formation, m.round);
                let sc2 = s2.exp + m.seat_speed_for(s2, &s2.grid, m.round);
                if sc1 > sc2 {
                    vec![yixian_engine::PlayerSide::P1]
                } else if sc2 > sc1 {
                    vec![yixian_engine::PlayerSide::P2]
                } else {
                    vec![yixian_engine::PlayerSide::P1, yixian_engine::PlayerSide::P2]
                }
            };
            let mut sub = 0.0;
            for side in sides.iter() {
                let (won, hp) = m.eval_duel_with_side(0, o, formation, None, *side).unwrap();
                sub += (if won { 1.0 } else { 0.0 }) + hp as f64 / 1000.0;
            }
            sc += sub / sides.len() as f64;
        }
        sc / opponents.len() as f64
    };
    let deploy_score = ref_score(&first);
    assert_eq!(
        deploy_score.to_bits(),
        ref_score(&first).to_bits(),
        "reference score must be bit-identical across evaluations"
    );
    let take = cap.min(pool.len());
    let seed = pool[..take].to_vec();
    let seed_score = ref_score(&seed);
    assert!(
        deploy_score + 1e-9 >= seed_score,
        "final {first:?} ({deploy_score}) must match/beat seed {seed:?} ({seed_score})"
    );
    if first.len() > 1 {
        let n = first.len();
        let mut neighborhood: Vec<Vec<i64>> = Vec::new();
        for rot in 1..n {
            let cand: Vec<i64> = first[rot..].iter().chain(&first[..rot]).copied().collect();
            if cand != first && !neighborhood.contains(&cand) {
                neighborhood.push(cand);
            }
        }
        for i in 0..n {
            for j in (i + 1)..n {
                if first[i] == first[j] {
                    continue;
                }
                let mut cand = first.clone();
                cand.swap(i, j);
                if !neighborhood.contains(&cand) {
                    neighborhood.push(cand);
                }
            }
        }
        if n >= 3 {
            for i in 0..n {
                for j in 0..n {
                    if i.abs_diff(j) <= 1 {
                        continue;
                    }
                    let mut cand = first.clone();
                    let card = cand.remove(i);
                    cand.insert(j, card);
                    if cand != first && !neighborhood.contains(&cand) {
                        neighborhood.push(cand);
                    }
                }
            }
        }
        for cand in neighborhood.iter() {
            let s = ref_score(cand);
            assert!(
                deploy_score + 1e-9 >= s,
                "final {first:?} ({deploy_score}) must match/beat neighbor {cand:?} ({s})"
            );
        }
    }
}

#[test]
fn audit_pool_coverage_and_zero_failed_battles() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let chars = crate::profiles::load_characters(
        &crate::tables::fixed_config_dir().join("CharacterConfig.json"),
    )
    .unwrap();
    let cards = crate::cards::CardTable::load(&root.join("shared/data/original-card-configs.json"))
        .unwrap();
    let mut gaps = Vec::new();
    for ch in &chars {
        let pool = tables.pool_for(ch.character_id, 1).unwrap();
        for e in &pool.entries {
            for tier in [0, 10_000, 20_000] {
                let cid = e.card_id + tier;
                if !cards.contains(cid) {
                    continue;
                }
                let ty = cards.card_type(cid);
                if yixian_engine::original_card_definition_by_id(cid).is_none()
                    && ty != crate::cards::CARD_TYPE_REFINE
                    && ty != crate::cards::CARD_TYPE_CHANGE
                {
                    gaps.push(cid);
                }
            }
        }
    }
    assert!(
        gaps.is_empty(),
        "pool cards without battle definition: {gaps:?}"
    );
    assert!(
        !crate::cards::is_refinable_normal(&cards, 19),
        "sword embryo must stay unrefinable (user exception)"
    );

    let roster_chars = [
        1_000_001, 2_000_004, 3_000_002, 4_000_005, 1_000_006, 2_000_002, 3_000_003, 4_000_001,
    ];
    let mut total_battles = 0usize;
    let mut total_failed = 0usize;
    for seed in [11u64, 22, 33] {
        let cfg = MatchConfig {
            seed,
            season_mechanism: 0,
            roster: roster_chars
                .iter()
                .map(|&c| ProfileId::new(c, 2).unwrap())
                .collect(),
            max_rounds: 30,
        };
        let mut m = MatchState::new(cfg).unwrap();
        m.attach(&mut tables).unwrap();
        while m.phase != GamePhase::MatchEnd {
            let plans: Vec<SeatPlan> = (0..SEAT_COUNT)
                .map(|seat| {
                    let s = &m.seats[seat];
                    SeatPlan {
                        career_id: Some(1 + (seat % 7) as i64),
                        daoyun_choice: Some(0),
                        talent_choice: Some(0),
                        feed: true,
                        upgrade: true,
                        deploy: s
                            .hand
                            .iter()
                            .chain(s.grid.iter())
                            .copied()
                            .filter(|&c| {
                                c != 0 && yixian_engine::original_card_definition_by_id(c).is_some()
                            })
                            .collect(),
                        ..Default::default()
                    }
                })
                .collect();
            let report = m.play_round(&plans).unwrap();
            total_battles += report.battles.len();
            total_failed += report.battles.iter().filter(|b| b.failed).count();
        }
    }
    assert!(
        total_battles > 100,
        "audit must exercise real battles, got {total_battles}"
    );
    assert_eq!(
        total_failed, 0,
        "env full simulation must have no engine-undecidable battles"
    );
}



fn capture_ready(seed: u64, seats_order: [usize; SEAT_COUNT]) -> MatchState {
    let mut m = MatchState::new(config(seed)).unwrap();
    m.phase = GamePhase::Battle;
    m.matchmaker.seats_order = seats_order;
    for (i, s) in m.seats.iter_mut().enumerate() {
        s.grid = if i == 0 { vec![20_000, 0, 0] } else { vec![0, 0, 0] };
    }
    m.seats[0].level = 3;
    m.seats[0].exp = 7;
    m.seats[0].life = 88;
    m.seats[0].extra_max_hp = 9;
    m.seats[0].profile.character_id = 1_000_002;
    m
}

fn capture_probe_pair(m: &MatchState) -> crate::matchmaking::MatchPair {
    let mut probe = m.clone();
    probe
        .pair_current_round()
        .unwrap()
        .into_iter()
        .find(|pair| pair.p1 == 0 || pair.p2 == 0)
        .expect("seat 0 must be paired")
}

/// The fixture as it was passed to `run_replay_fixture` for `pair`,
/// built from the pre-battle state exactly as `run_round_battles` does.
fn capture_played_fixture(
    m: &MatchState,
    pair: crate::matchmaking::MatchPair,
) -> yixian_engine::fixture::BattleFixture {
    let tie_p1 = stream_seed(m.config.seed, pair.p1, m.round, "initiative").is_multiple_of(2);
    let first = if real_initiative_enabled() {
        m.resolve_first_side_with(
            &m.seats[pair.p1],
            &m.seats[pair.p1].grid,
            &m.seats[pair.p2],
            &m.seats[pair.p2].grid,
            tie_p1,
        )
    } else if tie_p1 {
        yixian_engine::PlayerSide::P1
    } else {
        yixian_engine::PlayerSide::P2
    };
    m.build_battle_fixture(pair.p1, pair.p2, first).unwrap()
}

#[test]
fn already_paid_ready_preserves_round_three_stock_in_the_actual_battle() {
    let mut m = capture_ready(19670401, [0, 1, 2, 3, 4, 5, 6, 7]);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    m.begin_round_economy(&plans).unwrap();
    let grid = vec![10000007, 10010003, 10010001, 9000003, 0];
    let hand = vec![10000001, 10000007, 9000003, 10010008, 10000005];
    m.seats[0].grid = grid.clone();
    m.seats[0].hand = hand.clone();
    m.seats[0].exp = 7;
    plans[0] = SeatPlan {
        deploy: grid.clone(),
        preserve_deploy_slots: true,
        beam_budget: Some("none".into()),
        feed: false,
        upgrade: false,
        ..Default::default()
    };
    let report = m.finish_round_with_capture(&plans, true).unwrap();
    assert_eq!(report.invalid_actions, 0);
    let board = report.own_board.unwrap();
    assert_eq!(board.cards.iter().map(|c| c.id).collect::<Vec<_>>(), grid);
    assert_eq!(board.hand_cards, hand);
    assert_eq!(board.last_round_exp, 7);
}

#[test]
fn all_seats_check_paid_stock_without_publishing_hands() {
    let mut m = capture_ready(41, [0, 1, 2, 3, 4, 5, 6, 7]);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    m.begin_round_economy(&plans).unwrap();
    for (p, s) in plans.iter_mut().zip(&m.seats) {
        p.deploy = s.grid.clone();
        p.preserve_deploy_slots = true;
        p.beam_budget = Some("none".into());
        p.feed = false;
        p.upgrade = false;
    }
    plans[7].preserve_deploy_slots = false;
    let report = m.finish_round_with_capture_options(&plans, false, true).unwrap();
    assert_eq!(report.public_boards.len(), SEAT_COUNT);
    let wire = serde_json::to_value(&report).unwrap();
    assert!(wire.get("ownBoard").is_none());
    for b in wire["publicBoards"].as_array().unwrap() {
        assert!(b.get("hand").is_none() && b.get("handCards").is_none());
        if b["seat"] == 7 {
            assert!(b.get("stockConfirmed").is_none());
        } else {
            assert_eq!(b["stockConfirmed"], true);
        }
    }
}

#[test]
fn own_board_capture_real_p1_matches_played_fixture() {
    let mut m = capture_ready(41, [0, 1, 2, 3, 4, 5, 6, 7]);
    let pair = capture_probe_pair(&m);
    assert_eq!(pair.p1, 0);
    assert!(!pair.is_mirror);
    let played = capture_played_fixture(&m, pair);
    let expected = played.players.p1;
    let opponent = played.players.p2;
    let (results, captured) = m.run_round_battles_with_capture(true).unwrap();
    let own = *captured.expect("seat 0 fought as p1");
    assert_eq!(own, expected, "captured side must equal the played p1");
    assert_ne!(own, opponent, "opposing side must not be sent");
    assert_eq!(own.level, 3);
    assert_eq!(own.character_id, Some(1_000_002));
    assert_eq!(
        own.cards.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![20_000, 0, 0]
    );
    let seat0 = results
        .iter()
        .find(|(pair, _)| pair.p1 == 0 || pair.p2 == 0)
        .expect("seat 0 battle");
    assert!(seat0.1.actor_turn_count >= 0, "seat 0 battle must be real");
}

#[test]
fn own_board_capture_real_p2_matches_played_fixture() {
    let mut m = capture_ready(42, [1, 2, 3, 4, 5, 6, 0, 7]);
    let pair = capture_probe_pair(&m);
    assert_eq!(pair.p2, 0);
    assert!(!pair.is_mirror);
    let played = capture_played_fixture(&m, pair);
    let expected = played.players.p2;
    let opponent = played.players.p1;
    let (results, captured) = m.run_round_battles_with_capture(true).unwrap();
    let own = *captured.expect("seat 0 fought as p2 in a non-mirror battle");
    assert_eq!(own, expected, "captured side must equal the played p2");
    assert_ne!(own, opponent, "opposing side must not be sent");
    assert_eq!(own.level, 3);
    let seat0 = results
        .iter()
        .find(|(pair, _)| pair.p1 == 0 || pair.p2 == 0)
        .expect("seat 0 battle");
    assert!(seat0.1.actor_turn_count >= 0, "seat 0 battle must be real");
}

#[test]
fn own_board_ghost_p2_excluded_and_mirror_p1_captured() {
    let mut m = capture_ready(2, [0, 1, 2, 3, 4, 5, 6, 7]);
    m.seats[7].eliminated = true;
    m.seats[0].xian_mo.armed_3013 = true;
    for (i, seat) in m.seats.iter_mut().enumerate().skip(1) {
        seat.exp = (i as i64) * 10;
    }
    let pairs = m.clone().pair_current_round().unwrap();
    let mirror = *pairs.iter().find(|pair| pair.is_mirror && pair.p2 == 0).unwrap();
    let real = *pairs.iter().find(|pair| !pair.is_mirror && (pair.p1 == 0 || pair.p2 == 0)).unwrap();
    // Under real initiative, make the ghost fight slower opposition than the real side.
    m.seats[mirror.p1].exp = 0;
    m.seats[if real.p1 == 0 { real.p2 } else { real.p1 }].exp = 100;
    let ghost_side = capture_played_fixture(&m, mirror).players.p2;
    let played = capture_played_fixture(&m, real).players;
    let expected = if real.p1 == 0 { played.p1 } else { played.p2 };
    assert_ne!(ghost_side, expected);
    let (results, captured) = m.run_round_battles_with_capture(true).unwrap();
    let own = *captured.expect("seat 0 has a real battle besides the ghost copy");
    assert_eq!(own, expected, "capture must equal the real played side");
    assert_ne!(own, ghost_side, "ghost copy must not be sent");
    let mirror = results
        .iter()
        .find(|(pair, _)| pair.is_mirror)
        .expect("mirror battle");
    assert_eq!(mirror.0.p2, 0);
    assert!(
        mirror.1.actor_turn_count >= 0,
        "ghost exclusion must hold on a real battle"
    );
    let real = results
        .iter()
        .find(|(pair, _)| !pair.is_mirror && (pair.p1 == 0 || pair.p2 == 0))
        .expect("real seat 0 battle");
    assert!(real.1.actor_turn_count >= 0);

    let mut m = capture_ready(11, [0, 1, 2, 3, 4, 5, 6, 7]);
    m.seats[7].eliminated = true;
    let pairs = m.clone().pair_current_round().unwrap();
    let pair = *pairs.iter().find(|pair| pair.is_mirror && pair.p1 == 0).unwrap();
    let played = capture_played_fixture(&m, pair);
    let expected = played.players.p1;
    let ghost = played.players.p2;
    let (results, captured) = m.run_round_battles_with_capture(true).unwrap();
    let own = *captured.expect("mirror lone seat 0 is the real p1");
    assert_eq!(own, expected);
    assert_ne!(own, ghost, "ghost side must not be sent");
    let mirror = results
        .iter()
        .find(|(pair, _)| pair.is_mirror)
        .expect("mirror battle");
    assert!(mirror.1.actor_turn_count >= 0);
}

#[test]
fn own_board_omitted_on_failure_eliminated_and_match_end() {
    let mut m = capture_ready(43, [0, 1, 2, 3, 4, 5, 6, 7]);
    m.seats[0].grid = vec![9_999_999, 0, 0];
    let (results, captured) = m.run_round_battles_with_capture(true).unwrap();
    assert!(captured.is_none(), "failed battle captures nothing");
    assert!(results
        .iter()
        .any(|(pair, summary)| (pair.p1 == 0 || pair.p2 == 0) && summary.actor_turn_count < 0));

    let mut m = capture_ready(44, [0, 1, 2, 3, 4, 5, 6, 7]);
    m.seats[0].eliminated = true;
    m.seats[0].life = 0;
    let (results, captured) = m.run_round_battles_with_capture(true).unwrap();
    assert!(captured.is_none(), "eliminated seat captures nothing");
    assert!(results.iter().all(|(pair, _)| pair.p1 != 0 && pair.p2 != 0));

    let mut m = MatchState::new(config(45)).unwrap();
    m.phase = GamePhase::MatchEnd;
    let plans = vec![SeatPlan::default(); SEAT_COUNT];
    let report = m.finish_round_with_capture(&plans, true).unwrap();
    assert!(report.own_board.is_none());
    assert!(report.done);
    assert!(!serde_json::to_string(&report)
        .unwrap()
        .contains("ownBoard"));
}

#[test]
fn own_board_wire_omitted_when_not_requested_and_present_when_requested() {
    let plans = vec![SeatPlan::default(); SEAT_COUNT];

    let mut m = MatchState::new(config(46)).unwrap();
    m.phase = GamePhase::Arrange;
    let report = m.play_round(&plans).unwrap();
    assert!(report.own_board.is_none());
    let wire = serde_json::to_string(&report).unwrap();
    assert!(!wire.contains("ownBoard"), "default wire must omit ownBoard");
    let value = serde_json::to_value(&report).unwrap();
    assert!(value.get("ownBoard").is_none());

    let mut m = MatchState::new(config(46)).unwrap();
    m.phase = GamePhase::Arrange;
    let report = m.play_round_with_capture(&plans, true).unwrap();
    let own = report.own_board.clone().expect("requested capture present");
    assert_eq!(own.cards.len(), 3);
    let wire = serde_json::to_string(&report).unwrap();
    assert!(wire.contains("\"ownBoard\""), "requested wire must carry ownBoard");
    let back: RoundReport = serde_json::from_str(&wire).unwrap();
    assert_eq!(back.own_board, Some(own));

    let mut m = MatchState::new(config(47)).unwrap();
    m.phase = GamePhase::Arrange;
    m.begin_round_economy(&plans).unwrap();
    let report = m.finish_round_with_capture(&plans, true).unwrap();
    assert!(report.own_board.is_some());
    assert!(serde_json::to_string(&report)
        .unwrap()
        .contains("\"ownBoard\""));

    let mut batch = BatchEnv {
        matches: vec![{
            let mut m = MatchState::new(config(48)).unwrap();
            m.phase = GamePhase::Arrange;
            m
        }],
    };
    let rows = vec![plans.clone()];
    let reports = batch.play_round_batch(&rows).unwrap();
    assert!(reports[0].own_board.is_none());
    let mut batch = BatchEnv {
        matches: vec![{
            let mut m = MatchState::new(config(48)).unwrap();
            m.phase = GamePhase::Arrange;
            m
        }],
    };
    let reports = batch.play_round_batch_with_capture(&rows, true).unwrap();
    assert!(reports[0].own_board.is_some());
}

#[test]
fn own_board_capture_does_not_change_battle_or_state() {
    let base = capture_ready(49, [0, 1, 2, 3, 4, 5, 6, 7]);
    let mut disabled = base.clone();
    let (results_off, captured_off) = disabled.run_round_battles_with_capture(false).unwrap();
    let mut enabled = base.clone();
    let (results_on, captured_on) = enabled.run_round_battles_with_capture(true).unwrap();
    assert!(captured_off.is_none());
    assert!(captured_on.is_some());
    assert_eq!(disabled, enabled, "capture must not change match state");
    assert_eq!(disabled.placements(), enabled.placements());
    assert_eq!(results_off.len(), results_on.len());
    for ((pair_off, sum_off), (pair_on, sum_on)) in
        results_off.iter().zip(results_on.iter())
    {
        assert_eq!(pair_off, pair_on);
        assert_eq!(sum_off.winner_side, sum_on.winner_side);
        assert_eq!(sum_off.actor_turn_count, sum_on.actor_turn_count);
        assert_eq!(
            sum_off.hp_delta_p1_minus_p2, sum_on.hp_delta_p1_minus_p2
        );
        assert_eq!(sum_off.final_life, sum_on.final_life);
    }

    let arrange = || {
        let mut m = MatchState::new(config(50)).unwrap();
        m.phase = GamePhase::Arrange;
        m
    };
    let plans = vec![SeatPlan::default(); SEAT_COUNT];
    let mut off = arrange();
    let report_off = off.play_round(&plans).unwrap();
    let mut on = arrange();
    let report_on = on.play_round_with_capture(&plans, true).unwrap();
    assert!(report_off.own_board.is_none());
    assert!(report_on.own_board.is_some());
    assert_eq!(off, on, "capture must not change round state");
    assert_eq!(report_off.battles.len(), report_on.battles.len());
    for (b_off, b_on) in report_off.battles.iter().zip(report_on.battles.iter()) {
        assert_eq!(
            (b_off.p1, b_off.p2, b_off.mirror, b_off.winner, b_off.hp_delta, b_off.turns, b_off.failed),
            (b_on.p1, b_on.p2, b_on.mirror, b_on.winner, b_on.hp_delta, b_on.turns, b_on.failed)
        );
    }
    assert_eq!(report_off.placements, report_on.placements);
}

mod extra {
    use super::*;
    include!("tests_extra.rs");
    include!("tests_curiosity.rs");
    include!("tests_baijia_draws.rs");
    include!("tests_role_choices.rs");
    include!("tests_role_resonances.rs");
    include!("tests_no_season.rs");
}

mod xianmo {
    use super::*;
    include!("tests_xianmo.rs");
    include!("tests_xianmo_audit.rs");
    include!("tests_active.rs");
    include!("tests_fate.rs");
    include!("tests_daoyun.rs");
    include!("tests_misc_strategies.rs");
    include!("tests_strategy_rules.rs");
}

mod wave11 {
    use super::*;
    include!("tests_wave11.rs");
}

mod wave9 {
    use super::*;
    include!("tests_wave9.rs");
    include!("tests_refine_products.rs");
}
