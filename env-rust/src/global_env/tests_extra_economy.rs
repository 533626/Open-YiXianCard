fn economy_match(seed: u64) -> MatchState {
    attached_economy_match(config(seed))
}

fn attached_economy_match(config: MatchConfig) -> MatchState {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config).unwrap();
    m.attach(&mut tables).unwrap();
    m
}

fn strategy_pick(id: i64) -> crate::xian_mo::XianMoSelection {
    crate::xian_mo::XianMoSelection { id: 1, pendings: vec![id], selected: id }
}

#[test]
fn native_opening_chengxin_is_a_grant_outside_the_pool() {
    let mut cfg = config(92);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_005, 4).unwrap();
    let m = attached_economy_match(cfg);
    let s = &m.seats[0];
    assert_eq!(s.talents, [92]);
    assert_eq!(s.hand.len(), 6);
    assert_eq!(s.hand.iter().filter(|&&id| id == 19).count(), 1);
    assert!(s.hand.iter().filter(|&&id| id != 19).all(|&id| id / 1_000_000 == 1));
    assert!(!crate::cards::is_refinable_normal(m.cards.as_ref().unwrap(), 19));
    assert!(!crate::cards::is_replaceable(19));
}

#[test]
fn chengxin_submenus_submit_variant_ids_and_draw_once_on_naming() {
    let mut cfg = config(96);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_005, 4).unwrap();
    let mut m = attached_economy_match(cfg);
    m.seats[0].exp = 55;
    let mut chosen = vec![92];
    for (parent, options, pick) in [(93, 2, 1), (94, 3, 0), (95, 3, 1), (96, 3, 2)] {
        m.ensure_windows();
        let cands = &m.seats[0].talent_candidates;
        let ids: Vec<_> = (1..=options).map(|i| parent + 10_000 * i).collect();
        assert_eq!(cands.len(), ids.len() + 3);
        assert!(cands.starts_with(&ids));
        assert!(!cands.contains(&parent));
        let before = m.seats[0].hand.len();
        m.phase = GamePhase::TalentSelect;
        m.step(0, GlobalAction::SelectTalent { choice_index: pick }).unwrap();
        chosen.push(ids[pick]);
        assert_eq!(m.seats[0].talents, chosen);
        assert_eq!(m.seats[0].hand.len(), before + if parent == 96 { 2 } else { 0 });
    }
    m.seats[0].sword_forging_attack = 7;
    m.seats[0].grid = vec![19, 0, 0];
    let fixture = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
    assert_eq!(fixture.players.p1.talents, chosen);
    assert_eq!(fixture.players.p1.talent_temp_datas["92"], 7);
    m.phase = GamePhase::Arrange;
    let repick = GlobalAction::SelectSwordEffect { talent_id: 96, choice_index: 1 };
    assert!(m.step(0, repick.clone()).is_err());
    m.seats[0].xian_mo.sword_repick_armed = true;
    let hand = m.seats[0].hand.clone();
    m.step(0, repick).unwrap();
    assert_eq!(m.seats[0].hand, hand);
    assert_eq!(m.seats[0].talents.last(), Some(&20_096));
}

#[test]
fn native_opening_tiger_body_adds_max_hp_at_each_breakthrough() {
    let mut cfg = config(125);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(3_000_004, 4).unwrap();
    let mut m = attached_economy_match(cfg);
    assert_eq!(m.seats[0].talents, [125]);
    m.seats[0].exp = 55;
    for (level, talent, hp) in [(2, 89, 2), (3, 132, 5), (4, 91, 9), (5, 100, 14)] {
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![talent];
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].level, level);
        assert_eq!(m.seats[0].extra_max_hp, hp);
    }
}

#[test]
fn talent_136_huashen_opens_five_seal_pick_with_one_lv2() {
    let seals = [7000068, 7000069, 7000070, 7000071, 7000072];
    for season in [0, 10] {
        let mut cfg = config(136);
        cfg.season_mechanism = season;
        cfg.roster[0] = ProfileId::new(3000005, 5).unwrap();
        let mut m = attached_economy_match(cfg);
        let select = GlobalAction::SelectTalent { choice_index: 0 };
        assert!(m.seats[0].talents.contains(&136));
        for level in 2..=4 {
            m.seats[0].hand.clear();
            m.seats[0].talent_candidates = vec![8];
            m.phase = GamePhase::TalentSelect;
            m.step(0, select.clone()).unwrap();
            assert_eq!(m.seats[0].level, level);
            let roll = stream_seed(m.config.seed, 0, m.round, "seal");
            assert_eq!(m.seats[0].hand, [seals[(roll % 5) as usize]]);
            assert!(m.seats[0].xian_mo.pending_card_pick.is_none());
        }
        m.seats[0].hand.clear();
        m.seats[0].talent_candidates = vec![8];
        m.phase = GamePhase::TalentSelect;
        let mut scripted = m.clone();
        let mut occupied = m.clone();
        crate::xian_mo::open_static_pick(&mut occupied.seats[0].xian_mo, 5003, vec![280]);
        let existing = occupied.seats[0].xian_mo.pending_card_pick.clone();
        occupied.step(0, select.clone()).unwrap();
        assert_eq!(occupied.seats[0].xian_mo.pending_card_pick, existing);
        let roll = stream_seed(m.config.seed, 0, m.round, "seal");
        assert_eq!(occupied.seats[0].hand, [seals[(roll % 5) as usize]]);

        m.step(0, select.clone()).unwrap();
        assert_eq!(m.seats[0].level, 5);
        assert!(m.seats[0].hand.is_empty());
        let roll = stream_seed(m.config.seed, 0, m.round, "seal_lv2");
        let choice_index = (roll % 5) as usize;
        let mut expected = seals;
        expected[choice_index] += 10_000;
        let lv2 = expected[choice_index];
        let pending = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap();
        assert_eq!(pending.strategy_id, 136);
        assert_eq!(pending.candidates, expected);
        assert!(!pending.remove_from_pool);
        assert_eq!(pending.grant_star_override, None);
        assert!(expected.iter().all(|&card| m.cards.as_ref().unwrap().contains(card)));
        m.phase = GamePhase::Arrange;
        assert!(m.legal_actions(0).unwrap().contains(&ActionKind::PickXianMoCard));
        m.step(0, GlobalAction::PickXianMoCard { choice_index }).unwrap();
        assert_eq!(m.seats[0].hand, [lv2]);
        assert!(m.seats[0].xian_mo.pending_card_pick.is_none());

        let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
        plans[0].xianmo_card_rank = vec![lv2];
        scripted.begin_round_economy(&plans).unwrap();
        assert_eq!(scripted.pending_round_invalid, 0);
        let pick = scripted.pending_round_card_picks.last().unwrap();
        assert_eq!((pick.seat, pick.strategy_id, pick.chosen), (0, 136, lv2));
        assert_eq!(scripted.seats[0].hand, [lv2]);
        assert!(scripted.seats[0].xian_mo.pending_card_pick.is_none());
    }
}

#[test]
fn duanxuanzong_physique_cap_lifecycle_and_171_gain() {
    let mut cfg = config(171);
    cfg.max_rounds = 3;
    cfg.roster[0] = ProfileId::new(4000002, 5).unwrap();
    cfg.roster[1] = ProfileId::new(1000002, 5).unwrap();
    let mut m = attached_economy_match(cfg);
    let hand = &m.seats[0].hand;
    assert_eq!(hand.len(), 5);
    assert!(hand.iter().any(|&id| m.cards.as_ref().unwrap().get(id).unwrap().physique > 0.0));
    for (round, cap) in [(1, 6), (2, 11), (3, 16)] {
        assert_eq!(m.round, round);
        assert_eq!(m.seats[0].perms.get("10024"), Some(&cap));
        assert_eq!(m.seats[1].perms.get("10024"), Some(&cap));
        if round < 3 {
            m.phase = GamePhase::RoundSettle;
            m.settle_round().unwrap();
        }
    }
    let s = &mut m.seats[0];
    s.perms.insert("10023".into(), 16);
    s.level = 2;
    s.talent_candidates = vec![171];
    m.phase = GamePhase::TalentSelect;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    let s = &m.seats[0];
    assert_eq!(s.level, 3);
    assert_eq!(s.perms.get("10024"), Some(&19));
    assert_eq!(s.perms.get("10023"), Some(&19));
    assert_eq!(s.physique_noheal, 19);
}

#[test]
fn physique_grants_exclude_cards_that_only_scale_with_physique() {
    let mut cfg = config(619903000);
    cfg.season_mechanism = 10;
    cfg.roster[1] = ProfileId::new(4_000_002, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    let cards = m.cards.as_ref().unwrap();
    assert!(m.seats[1].hand.iter().any(|&id| cards.get(id).unwrap().physique > 0.0));

    // 劈山掌 costs less life with physique. Only 锻拳 grants it.
    let pool = || crate::card_pool::CardPool::from_entries(
        [10_000_005, 10_000_004].into_iter().map(|id| crate::card_pool::PoolEntry {
            card_id: id, name: id.to_string().into(), sect: Some(4), career: None,
            min_realm: 1, remaining: if id == 10_000_005 { 50 } else { 3 }, owner: None,
        }).collect(), 1,
    );
    m.pools[1] = Some(pool());
    m.seats[1].hand = vec![10_000_001; 13];
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[1].hand[13..], [10_000_004]);
    m.pools[1] = Some(pool());
    m.seats[1].hand.clear();
    m.seats[1].talent_candidates = vec![144];
    m.phase = GamePhase::TalentSelect;
    m.step(1, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert!(!m.seats[1].hand.is_empty());
    assert!(m.seats[1].hand.iter().all(|&id| id == 10_000_004));
}

#[test]
fn physique_breakthrough_thresholds_and_2008_2012_24001_discounts() {
    let mut cfg = config(2008);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(4000002, 5).unwrap();
    let base = attached_economy_match(cfg);
    for (id, reduction, thresholds) in [
        (0, 0, [9, 21, 36, 55]),
        (2008, 2, [7, 19, 34, 53]),
        (2012, 5, [4, 16, 31, 50]),
        (24001, 5, [4, 16, 31, 50]),
    ] {
        for (level, threshold) in (1..=4).zip(thresholds) {
            let mut m = base.clone();
            let s = &mut m.seats[0];
            s.level = level;
            s.exp = 0;
            if id != 0 {
                s.xian_mo.strategies = vec![strategy_pick(id)];
            }
            if matches!(id, 2012 | 24001) {
                m.step(0, GlobalAction::UseXianMo { strategy_id: id }).unwrap();
                assert_eq!(m.seats[0].xian_mo.next_breakthrough_reduction, reduction);
            }
            let remaining = |m: &MatchState| {
                let s = &m.seats[0];
                crate::xian_mo::xianmo_exp_to_next_breakthrough_with_physique(
                    m.xianmo.as_deref(), &s.xian_mo, s.level, s.exp, &m.levels, m.round,
                    s.effective_physique(),
                )
            };
            m.seats[0].perms.insert("10023".into(), threshold - 1);
            m.ensure_windows();
            assert!(m.seats[0].talent_candidates.is_empty());
            assert_eq!(remaining(&m), threshold);
            m.seats[0].perms.insert("10023".into(), threshold);
            m.ensure_windows();
            assert_eq!(m.seats[0].exp, 0);
            assert!(!m.seats[0].talent_candidates.is_empty());
            assert_eq!(remaining(&m), 0);
            m.phase = GamePhase::RoundSettle;
            assert!(m.settle_round().unwrap()[0]);
        }
    }
}

#[test]
fn fanqu_204_refine_and_refine_product_clamp_at_physique_cap() {
    let mut m = economy_match(204);
    for (action, card, bonus_exp) in [
        (GlobalAction::Refine { hand_index: 0 }, 51, 0),
        (GlobalAction::RefineProduct { hand_index: 0 }, 2_000_012, 1),
    ] {
        for (cap, bonus, before, after) in [(4, 2, 5, 6), (4, 2, 6, 6), (0, 0, 0, 0)] {
            let s = &mut m.seats[0];
            s.hand = vec![card];
            s.talents = vec![204];
            s.exp = 0;
            s.fanqu_skipped_exp = 0;
            s.physique_noheal = before;
            s.perms.insert("10023".into(), before);
            s.perms.insert("10024".into(), cap);
            s.xian_mo.physique_cap_bonus = bonus;
            m.step(0, action.clone()).unwrap();
            let s = &m.seats[0];
            assert_eq!(s.physique_noheal, after);
            assert_eq!(s.perms.get("10023"), Some(&after));
            assert_eq!(s.exp, bonus_exp);
            assert_eq!(s.fanqu_skipped_exp, 1);
        }
    }
}

#[test]
fn atomic_xisuidan_redirects_only_base_exp() {
    let mut m = economy_match(3);
    for (card, bonus) in [(2_000_012, 1), (2_010_012, 2), (2_020_012, 4)] {
        assert_eq!(crate::cards::refine_exp_gain(card), 1 + bonus);
        for fanqu in [false, true] {
            let s = &mut m.seats[0];
            s.hand = vec![card];
            s.talents = if fanqu { vec![204] } else { vec![] };
            s.exp = 63;
            s.fanqu_skipped_exp = 7;
            s.physique_noheal = 4;
            s.perms.remove("10023");
            m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
            let s = &m.seats[0];
            assert!(s.hand.is_empty());
            assert_eq!(s.exp, 63 + bonus + i64::from(!fanqu));
            assert_eq!(s.fanqu_skipped_exp, 7 + i64::from(fanqu));
            assert_eq!(s.physique_noheal, 4 + i64::from(fanqu));
        }
    }
}

#[test]
fn grid_fusion_returns_excess_limited_cards_in_slot_order() {
    let mut m = economy_match(8);
    let flower = 9_010_009; // 叶盾花 becomes Sustain only at the third tier.
    for action in [
        GlobalAction::Upgrade { hand_index: 0, grid_index: 0 },
        GlobalAction::MoveToGrid { hand_index: 0, grid_index: 0 },
    ] {
        m.seats[0].grid = vec![flower, 214, 4_010_027];
        m.seats[0].hand = vec![flower, 2];
        m.step(0, action).unwrap();
        assert_eq!(m.seats[0].grid, [flower + 10_000, 214, 0]);
        assert_eq!(m.seats[0].hand, [2, 4_010_027]);
    }
    m.seats[0].grid = vec![214, flower, 4_010_027, flower];
    m.step(0, GlobalAction::SwapGrid { first: 1, second: 3 }).unwrap();
    assert_eq!(m.seats[0].grid, [214, 0, 4_010_027, 0]);
    assert_eq!(m.seats[0].hand, [2, 4_010_027, flower + 10_000]);
    assert_eq!(m.seats[0].exp, 3);
}

#[test]
fn grid_move_rechecks_existing_excess_even_for_ordinary_cards() {
    let mut m = economy_match(8);
    let grid = [8_010_005, 8_000_004, 7_000_070, 7_030_090];
    m.seats[0].grid = grid.to_vec();
    m.seats[0].hand = vec![7_000_070];
    m.step(0, GlobalAction::Upgrade { hand_index: 0, grid_index: 2 }).unwrap();
    assert_eq!(m.seats[0].grid, [8_010_005, 8_000_004, 7_010_070, 0]);
    assert_eq!(m.seats[0].hand, [7_030_090]);
    m.seats[0].grid = grid.to_vec();
    m.step(0, GlobalAction::SwapGrid { first: 0, second: 3 }).unwrap();
    assert_eq!(m.seats[0].grid, [7_030_090, 8_000_004, 7_000_070, 0]);
    assert_eq!(m.seats[0].hand, [7_030_090, 8_010_005]);
    m.seats[0].grid = grid.to_vec();
    m.seats[0].hand = vec![214];
    assert!(m.step(0, GlobalAction::MoveToGrid { hand_index: 0, grid_index: 2 }).is_err());
    m.step(0, GlobalAction::MoveToGrid { hand_index: 0, grid_index: 0 }).unwrap();
    assert_eq!(m.seats[0].grid, [214, 8_000_004, 7_000_070, 0]);
    assert_eq!(m.seats[0].hand, [8_010_005, 7_030_090]);
}

#[test]
fn atomic_grid_upgrade_counts_towards_study_draw() {
    let mut m = economy_match(8);
    let s = &mut m.seats[0];
    s.xian_mo.strategies = vec![strategy_pick(23046)];
    s.talents = vec![29];
    s.refine_count = 6;
    s.grid = vec![2, 0, 0];
    s.hand = vec![2, 10_002];
    let draw = m.pools[0].clone().unwrap().draw_any(2, None, 1).unwrap();
    let upgrade = GlobalAction::Upgrade { hand_index: 0, grid_index: 0 };
    m.step(0, upgrade.clone()).unwrap();
    assert_eq!(m.seats[0].refine_count, 7);
    assert_eq!(m.seats[0].hand, [10_002]);
    m.step(0, upgrade).unwrap();
    let s = &m.seats[0];
    assert_eq!((s.refine_count, s.exp), (8, 2));
    assert_eq!(s.grid, [20_002, 0, 0]);
    assert_eq!(s.hand, [draw]);
}

#[test]
fn atomic_product_window_releases_grant_and_replaces_at_new_realm() {
    let mut m = economy_match(4);
    let mut opening = vec![SeatPlan::default(); SEAT_COUNT];
    opening[0].talent_rank = vec![71];
    m.begin_round_economy(&opening).unwrap();
    m.seats[0].exp = 7;
    m.seats[0].hand = vec![2_000_012, 6_000_009];
    m.seats[0].daoyun_owed = vec![8];
    for same_wave in [true, false] {
        for explicit_rank in [true, false] {
            let mut state = m.clone();
            let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
            wave[0].refine_products = vec![2_000_012];
            if explicit_rank {
                wave[0].talent_rank = vec![103];
            }
            if same_wave {
                wave[0].replace_cards = vec![6_000_009];
            }
            let replaces = state.apply_replace_wave(&wave).unwrap();
            assert_eq!(replaces[0], usize::from(same_wave));
            let s = &state.seats[0];
            let chosen = if explicit_rank { 103 } else { 71 };
            assert_eq!((s.level, s.exp), (2, 9));
            assert_eq!(s.talents, [48, chosen]);
            assert!(s.daoyun_owed.is_empty());
            let choices = &state.pending_round_talent_choices;
            assert_eq!(choices.len(), 1);
            assert_eq!(choices[0].candidates, [61, 103, 71, 8]);
            assert_eq!(choices[0].chosen, chosen);
            if !same_wave {
                assert_eq!(s.hand, [6_000_009, 8]);
                wave[0] = SeatPlan { replace_cards: vec![6_000_009], ..Default::default() };
                assert_eq!(state.apply_replace_wave(&wave).unwrap()[0], 1);
            }
            let s = &state.seats[0];
            assert_eq!(s.hand.len(), 2);
            assert_eq!(s.hand[0], 8);
            assert_eq!(state.cards.as_ref().unwrap().realm(s.hand[1]), 2);
            assert_eq!(s.chance, 2);
            assert_eq!(state.pending_round_invalid, 0);
        }
    }
}

#[test]
fn atomic_upgrade_wave_exhausts_stock_then_fuses_breakthrough_grants() {
    let mut m = economy_match(4);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].talent_rank = vec![71];
    m.begin_round_economy(&plans).unwrap();
    let s = &mut m.seats[0];
    s.exp = 6;
    s.grid = vec![19, 2, 0];
    s.hand = vec![19, 19, 2, 2, 2, 8];
    s.daoyun_owed = vec![8];
    plans[0] = SeatPlan { feed: true, upgrade: true, ..Default::default() };
    assert_eq!(m.apply_replace_wave(&plans).unwrap(), [0; SEAT_COUNT]);
    let s = &m.seats[0];
    assert_eq!(s.grid, [19, 20_002, 0]);
    assert_eq!(s.hand, [19, 19, 10_008]);
    assert!(s.daoyun_owed.is_empty());
    assert_eq!((s.level, s.exp), (2, 10));
    assert_eq!(s.talents, [48, 71]);
    assert_eq!(m.pending_round_invalid, 0);
}

#[test]
fn atomic_begin_fuses_again_after_opening_grants() {
    let mut m = economy_match(4);
    m.round = 4;
    let seal = 7_000_068 + (stream_seed(4, 0, 4, "seal") % 5) as i64;
    let s = &mut m.seats[0];
    s.level = 3;
    s.exp = 35;
    s.talents = vec![136];
    s.daoyun_candidates = vec![3];
    s.grid = vec![3, 0, 0];
    s.hand = vec![seal, 8, 8];
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0] = SeatPlan {
        feed: true,
        upgrade: true,
        beam_seed: vec![seal, 8, 8],
        ..Default::default()
    };
    assert_eq!(m.begin_round_economy(&plans).unwrap(), [0; SEAT_COUNT]);
    let s = &m.seats[0];
    assert_eq!(s.selected_daoyun, [3]);
    assert!(s.daoyun_owed.is_empty());
    assert_eq!(s.talents, [136, 52]);
    assert_eq!((s.level, s.exp), (4, 38));
    assert_eq!(s.grid, [10_003, 0, 0]);
    assert_eq!(s.hand, [10_008, seal + 10_000]);
    assert_eq!(m.pending_round_invalid, 0);
}

#[test]
fn atomic_finish_beam_seed_does_not_reserve_stock() {
    let mut m = economy_match(4);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    m.begin_round_economy(&plans).unwrap();
    m.seats[0].grid = vec![3, 0, 0];
    m.seats[0].hand = vec![2, 2, 4];
    plans[0] = serde_json::from_value(serde_json::json!({
        "beamSeed": [3, 2, 2], "beamOpponents": [1], "beamBudget": "none"
    })).unwrap();
    let mut fallback = m.clone();
    let report = fallback.finish_round(&plans).unwrap();
    assert_eq!(report.invalid_actions, 0);
    assert_eq!(fallback.seats[0].grid, [3, 10_002, 0, 0]);

    plans[0].beam_budget = Some("lite".into());
    let report = m.finish_round(&plans).unwrap();
    assert_eq!(report.invalid_actions, 0);
    assert_eq!(m.seats[0].grid, [10_002, 3, 0, 0]);
}

#[test]
fn atomic_exp_shortfall_uses_the_live_breakthrough_rules() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut state = crate::xian_mo::XianMoState::default();
    let remaining = |s: &crate::xian_mo::XianMoState, level, exp, round| crate::xian_mo::xianmo_exp_to_next_breakthrough(
        Some(&tables.xianmo), s, level, exp, &tables.levels, round,
    );
    assert_eq!(remaining(&state, 1, 4, 1), 5);
    assert_eq!(remaining(&state, 1, 9, 1), 0);
    assert_eq!(remaining(&state, 5, 0, 1), 0);
    state.strategies = vec![strategy_pick(2008)];
    assert_eq!(remaining(&state, 1, 4, 1), 3);
    state.next_breakthrough_reduction = 2;
    assert_eq!(remaining(&state, 1, 4, 1), 1);
    assert_eq!(remaining(&state, 1, 6, 1), 0);
    state.next_breakthrough_reduction = 0;
    for id in [2009, 25011, 29001] {
        state.strategies = vec![strategy_pick(id)];
        for (level, round, need) in [(1, 3, 9), (2, 5, 21), (3, 8, 36), (4, 11, 55)] {
            assert_eq!(remaining(&state, level, 0, round - 1), need);
            assert_eq!(remaining(&state, level, 0, round), 0);
        }
    }
}

#[test]
fn non_battle_life_payments_trigger_talent_draws_and_recharge_7119() {
    let mut cfg = config(19);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_002, 5).unwrap();
    let mut m = attached_economy_match(cfg);
    let s = &mut m.seats[0];
    s.life = 38;
    s.talents = vec![19, 151];
    s.xian_mo.strategies = vec![strategy_pick(18004), strategy_pick(7119)];
    s.xian_mo.counters.insert(7119, 1);
    let hand = s.hand.len();
    let chance = s.chance;
    for (life, remainder, draws, chances) in [(33, 5, 0, 0), (23, 15, 0, 2), (8, 12, 1, 5)] {
        m.step(0, GlobalAction::UseXianMo { strategy_id: 18004 })
            .unwrap();
        let s = &m.seats[0];
        assert_eq!((s.life, s.blood_loss_counter), (life, remainder));
        assert_eq!(s.hand.len(), hand + draws);
        assert_eq!(s.xian_mo.counters[&7119], 1 - draws as i64);
        assert_eq!(s.chance, chance + chances);
    }
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![9];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
        .unwrap();
    let s = &m.seats[0];
    assert_eq!((s.life, s.blood_loss_counter), (1, 1));
    assert_eq!(s.hand.len(), hand + 4);
    assert_eq!(s.xian_mo.counters[&7119], -1);
}

#[test]
fn talent_19_pick_filters_realm_stock_sect_and_pool_career() {
    let mut m = economy_match(23041);
    let s = &mut m.seats[0];
    s.talents = vec![19];
    s.xian_mo.strategies = vec![strategy_pick(23041)];
    s.level = 2;
    s.career_id = None;
    let entries = [
        (1, Some(2), None, 2, 1),
        (2, None, Some(2), 2, 1),
        (3, Some(1), None, 2, 1),
        (4, Some(2), Some(3), 2, 1),
        (5, None, Some(2), 1, 1),
        (6, Some(2), None, 2, 0),
    ]
    .into_iter()
    .map(
        |(card_id, sect, career, min_realm, remaining)| crate::card_pool::PoolEntry {
            card_id,
            sect,
            career,
            min_realm,
            remaining,
            owner: None,
            name: card_id.to_string().into(),
        },
    )
    .collect();
    m.pools[0] = Some(crate::card_pool::CardPool::from_entries(entries, 1));
    m.apply_life_damage(0, 18).unwrap();
    let pick = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap();
    assert_eq!(pick.strategy_id, 23041);
    let mut candidates = pick.candidates.clone();
    candidates.sort_unstable();
    assert_eq!(candidates, [1, 2]);
}

#[test]
fn talent_6_extends_storage_before_income_including_4004_base_1() {
    let mut cfg = config(6);
    cfg.season_mechanism = 10;
    let mut m = attached_economy_match(cfg);
    for (seat, talent) in [6, 10006, 20006, 6, 6].into_iter().enumerate() {
        m.seats[seat].talents = vec![talent];
        m.seats[seat].chance = 50;
    }
    m.seats[3].xian_mo.strategies = vec![strategy_pick(4004)];
    m.seats[4].xian_mo.strategies = vec![strategy_pick(23037), strategy_pick(4004)];
    m.seats[5].xian_mo.strategies = vec![strategy_pick(4004)];
    m.seats[5].chance = 50;
    // 4004 lowers base storage cap from 25 -> 1; Talent 6 (+6) stacks on top -> 7;
    // 4004 alone stays 1; 23037 overrides both to unlimited.
    assert_eq!(m.effective_chance_cap_for_seat(3), 7);
    assert_eq!(m.effective_chance_cap_for_seat(4), i64::MAX);
    assert_eq!(m.effective_chance_cap_for_seat(5), 1);
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(
        m.seats[..4].iter().map(|s| s.chance).collect::<Vec<_>>(),
        [34, 36, 38, 11]
    );
    assert_eq!(m.seats[5].chance, 5);
}

#[test]
fn over_cap_converts_natural_draws_but_keeps_the_round_talent_draw() {
    for (character, talent, card) in [(2_000_004, 48, 4_000_016), (4_000_002, 170, 10_000_031)] {
        let mut cfg = config(418);
        cfg.roster[0].character_id = character;
        let mut m = attached_economy_match(cfg);
        m.round = 11;
        m.phase = GamePhase::RoundSettle;
        let seat = &mut m.seats[0];
        seat.talents = vec![talent];
        seat.level = 5;
        seat.career_id = Some(5);
        let base = if character == 2_000_004 { 4_000_000 } else { 10_000_000 };
        let opening: Vec<_> = (1..=13).map(|slot| base + slot).collect();
        seat.hand = opening.clone();
        seat.grid.clear();
        seat.exp = 12;
        m.pools[0] = Some(crate::card_pool::CardPool::from_entries(
            vec![crate::card_pool::PoolEntry {
                card_id: card, name: card.to_string().into(), sect: Some(character / 1_000_000),
                career: None, min_realm: 1, remaining: 2, owner: None,
            }],
            1,
        ));
        m.settle_round().unwrap();
        assert_eq!(m.seats[0].exp, 17);
        let mut expected = opening;
        expected.push(card);
        assert_eq!(m.seats[0].hand, expected);
        assert_eq!(m.pools[0].as_ref().unwrap().entries[0].remaining, 1);
    }
}

#[test]
fn empty_job_uses_the_third_sect_card_in_a_late_deal() {
    let mut m = attached_economy_match(config(412));
    m.round = 12;
    m.phase = GamePhase::RoundSettle;
    let seat = &mut m.seats[0];
    seat.hand.clear();
    seat.grid.clear();
    seat.talents.clear();
    seat.career_id = Some(5);
    let entries = (4_000_001..=4_000_004).map(|id: i64| crate::card_pool::PoolEntry {
        card_id: id, sect: Some(2), career: None, name: id.to_string().into(), owner: None,
        min_realm: 1, remaining: 1,
    }).collect();
    let mut pool = crate::card_pool::CardPool::from_entries(entries, 1);
    pool.unlock(2, Some(5), 1);
    m.pools[0] = Some(pool.clone());
    let expected: Vec<_> = (0..4).map(|_| pool.draw(Some(2), None, 1).unwrap()).collect();
    m.settle_round().unwrap();
    assert_eq!(m.seats[0].hand, expected);
}

#[test]
fn freely_dealt_career_card_precedes_late_and_talent_draws() {
    let sect_card = 4_000_016;
    let career_card = 8_000_001;
    for (round, expected) in [
        (8, vec![sect_card, sect_card, career_card, sect_card]),
        (12, vec![sect_card, sect_card, career_card, sect_card, sect_card]),
    ] {
        let mut m = attached_economy_match(config(412));
        m.round = round;
        m.phase = GamePhase::RoundSettle;
        let s = &mut m.seats[0];
        s.hand.clear();
        s.grid.clear();
        s.talents = vec![48];
        s.career_id = Some(5);
        let entries = [(sect_card, Some(2), None), (career_card, None, Some(5))]
            .into_iter().map(|(card_id, sect, career)| crate::card_pool::PoolEntry {
                card_id, sect, career, name: card_id.to_string().into(), owner: None,
                min_realm: 1, remaining: 8,
            }).collect();
        m.pools[0] = Some(crate::card_pool::CardPool::from_entries(entries, 1));
        m.settle_round().unwrap();
        assert_eq!(m.seats[0].hand, expected);
    }
}

#[test]
fn physique_cap_talent_selection_is_signed_and_precedes_physique() {
    for (id, delta_cap, gain) in [
        (176, 2, 0), (10176, 2, 0), (20176, 3, 0), (30176, 4, 0),
        (146, 2, 5), (10146, 3, 6), (20146, 4, 8), (30146, 8, 12),
        (118, -1, 0), (10118, -1, 0), (20118, -2, 0), (30118, -3, 0),
    ] {
        let mut m = economy_match(146);
        m.phase = GamePhase::TalentSelect;
        let s = &mut m.seats[0];
        s.level = 2;
        s.exp = 40;
        let start_cap = if id == 30118 { 1 } else { 50 };
        s.perms.insert("10024".into(), start_cap);
        s.perms.insert("10023".into(), start_cap);
        s.physique_noheal = start_cap;
        s.talent_candidates = vec![id];
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        let s = &m.seats[0];
        assert_eq!(s.effective_physique_cap(), (start_cap + delta_cap).max(0), "{id}");
        let physique = start_cap + gain.min(delta_cap.max(0));
        assert_eq!((s.physique_noheal, s.perms["10023"]), (physique, physique), "{id}");
    }
}

#[test]
fn physique_cap_23062_unlimits_only_the_183_win_reward() {
    let mut cfg = config(183);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(4_000_004, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    assert!(m.seats[0].talents.contains(&183));
    let before = m.seats[0].effective_physique_cap();
    for _ in 0..6 {
        m.record_battle_win(0);
    }
    assert_eq!(m.seats[0].effective_physique_cap(), before + 4);
    m.seats[0].xian_mo.strategies = vec![strategy_pick(23062)];
    m.record_battle_win(0);
    assert_eq!(m.seats[0].effective_physique_cap(), before + 5);
    assert_eq!(m.seats[0].physique_cap_wins, 5);
    m.seats[0].talents.clear();
    m.record_battle_win(0);
    assert_eq!(m.seats[0].effective_physique_cap(), before + 5);
}

#[test]
fn physique_cap_herbal_bath_and_refine_talent_apply_before_clamping() {
    let mut m = economy_match(258);
    for (card, gain) in [(10_000_058, 4), (10_010_058, 8), (10_020_058, 16)] {
        for with_258 in [false, true] {
            let s = &mut m.seats[0];
            s.perms.insert("10024".into(), 50);
            s.perms.insert("10023".into(), 50);
            s.physique_noheal = 50;
            s.talents = if with_258 { vec![258] } else { vec![] };
            s.hand = vec![card];
            m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
            let expected = 50 + gain + i64::from(with_258);
            let s = &m.seats[0];
            assert_eq!((s.perms["10024"], s.perms["10023"]), (expected, expected));
        }
    }
    for (card, cap) in [(10_000_004, 51), (51, 50)] {
        let s = &mut m.seats[0];
        s.perms.insert("10024".into(), 50);
        s.perms.insert("10023".into(), 50);
        s.physique_noheal = 50;
        s.hand = vec![card];
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
        assert_eq!((m.seats[0].perms["10024"], m.seats[0].perms["10023"]), (cap, cap));
    }
}

#[test]
fn physique_cap_7102_selection_grants_once() {
    let mut cfg = config(7102);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(4_000_001, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    let s = &mut m.seats[0];
    s.perms.insert("10024".into(), 50);
    s.perms.insert("10023".into(), 50);
    s.physique_noheal = 50;
    s.xian_mo.strategies = vec![crate::xian_mo::XianMoSelection { id: i64::from(m.round), pendings: vec![7102], selected: 0 }];
    m.step_select_xian_mo(0, 0).unwrap();
    assert!(m.step_select_xian_mo(0, 0).is_err());
    assert_eq!((m.seats[0].perms["10024"], m.seats[0].perms["10023"]), (54, 54));
}

#[test]
fn physique_cap_plus_five_allows_round_ten_huashen_by_physique() {
    let mut cfg = config(4000004);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(4_000_004, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    for (level, talent, cap) in [(2, 10176, 52), (3, 20176, 55)] {
        let s = &mut m.seats[0];
        s.level = level;
        s.exp = 40;
        s.perms.entry("10024".into()).and_modify(|n| *n = (*n).max(50)).or_insert(50);
        s.talent_candidates = vec![talent];
        m.phase = GamePhase::TalentSelect;
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].effective_physique_cap(), cap);
    }
    m.round = 10;
    let s = &mut m.seats[0];
    assert_eq!(s.level, 4);
    s.exp = 36;
    s.physique_noheal = 50;
    s.perms.insert("10023".into(), 50);
    let available = |m: &MatchState| {
        let s = &m.seats[0];
        crate::xian_mo::xianmo_breakthrough_available_with_physique(
            m.xianmo.as_deref(), &s.xian_mo, s.level, s.exp, &m.levels, m.round, s.effective_physique(),
        )
    };
    assert!(!available(&m));
    assert_eq!(m.seats[0].add_clamped_physique(5), 5);
    assert!(available(&m));
}
