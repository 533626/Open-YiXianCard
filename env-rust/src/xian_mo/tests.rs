use super::*;

include!("tests_scheduled.rs");

#[test]
fn scheduled_strategy_grants_use_current_card_ids_and_costs() {
    let t = tables();
    for (id, card) in [(33012, 20159), (33013, 20156), (33014, 20161)] {
        let mut hand = Vec::new();
        let mut exp = 10;
        round::fire_effect_round(t.strategy(id).unwrap(), None, None, &mut hand, &mut [],
            &mut 0, &mut exp, &mut 0, 3, None, 2).unwrap();
        assert_eq!((hand, exp), (vec![card], 9));
    }
}

fn tables() -> XianMoTables {
    let dir = crate::tables::fixed_config_dir();
    XianMoTables::load(dir).unwrap()
}

fn card_table() -> crate::cards::CardTable {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    crate::cards::CardTable::load(&path).unwrap()
}

fn pool_season10() -> crate::card_pool::CardPool {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    crate::card_pool::CardPool::from_card_configs_for_season(&path, 2_000_004, 7, 10).unwrap()
}

fn state_with_offer(
    tables: &XianMoTables,
    npc: i64,
    round: u32,
    suan_used: bool,
) -> XianMoState {
    let mut rng = crate::offers::OfferRng::new(99);
    let mut state = XianMoState {
        npc_display: vec![(npc, round)],
        ..Default::default()
    };
    state.suan_ni_used = suan_used;
    let pendings = sample_offer(tables, npc, 2_000_004, suan_used, &mut rng).unwrap();
    state.strategies.push(XianMoSelection {
        id: round as i64,
        pendings,
        selected: 0,
    });
    state
}

#[test]
fn use_cost_templates_parse_exactly() {
    let t = tables();
    assert_eq!(
        t.use_life_cost(18004),
        Some(UseLifeCost {
            base: 5,
            extra_per_use: 5,
            floor_one: true
        })
    );
    assert_eq!(
        t.use_life_cost(18005),
        Some(UseLifeCost {
            base: 3,
            extra_per_use: 3,
            floor_one: true
        })
    );
    assert_eq!(
        t.use_life_cost(22001),
        Some(UseLifeCost {
            base: 2,
            extra_per_use: 0,
            floor_one: true
        })
    );
    assert_eq!(t.use_life_cost(25002), None);
    assert_eq!(t.use_life_cost(2003), None);
    assert_eq!(t.refine_life_heal(22001), Some((7, 4)));
    assert_eq!(t.refine_life_heal(18004), None);
    assert_eq!(t.refine_life_heal(22002), None);
    assert_eq!(t.refine_life_heal(22003), None);
    assert_eq!(
        t.use_life_cost(10002),
        Some(UseLifeCost {
            base: 10,
            extra_per_use: 0,
            floor_one: false
        })
    );
    assert_eq!(
        t.use_life_cost(15019),
        Some(UseLifeCost {
            base: 6,
            extra_per_use: 0,
            floor_one: true
        })
    );
    let parsed = t
        .strategies
        .iter()
        .filter(|s| t.use_life_cost(s.id).is_some())
        .count();
    assert_eq!(parsed, 10);
}

#[test]
fn landing_grant_template_parses_exactly() {
    let t = tables();
    assert_eq!(t.landing_life_grant(25003), Some(12));
    assert_eq!(t.landing_life_grant(15015), Some(18));
    assert_eq!(t.landing_life_grant(24004), Some(14));
    assert_eq!(t.landing_life_grant(10002), None);
    assert_eq!(t.landing_life_grant(18001), None);
    assert_eq!(t.landing_life_grant(7036), None);
    assert_eq!(t.landing_life_grant(24003), None);
    assert_eq!(t.landing_life_grant(28001), None);
    // Build 27644787: 30015 changed to battle-start ShuiShi (no landing life grant).
    assert_eq!(t.landing_life_grant(30015), None);
    assert_eq!(t.landing_life_grant(30018), Some(5));
    assert_eq!(t.landing_life_grant(34001), Some(15));
    assert_eq!(t.landing_life_grant(34002), Some(15));
    assert_eq!(t.landing_life_floor(34001), Some((15, 30)));
    assert_eq!(t.landing_life_floor(34002), Some((15, 30)));
    assert_eq!(t.landing_life_floor(25003), None);
    let parsed = t
        .strategies
        .iter()
        .filter(|s| t.landing_life_grant(s.id).is_some())
        .count();
    assert_eq!(parsed, 6);
}

#[test]
fn fire_effect_round_normal_noop_allowlist() {
    let t = tables();
    let mut hand = vec![];
    let mut grid: Vec<i64> = vec![];
    for id in [7064, 7099, 7100, 3012, 23079, 7097, 7133] {
        let mut extra = 0;
        let mut exp = 0;
        let mut chance = 0;
        fire_effect_round(
            t.strategy(id).unwrap(),
            None,
            None,
            &mut hand,
            &mut grid,
            &mut extra,
            &mut exp,
            &mut chance,
            1,
            None,
            2,
        )
        .unwrap();
        assert!(hand.is_empty());
        assert_eq!(extra, 0);
    }
    {
        let id = 23043;
        let mut extra = 0;
        let mut exp = 0;
        let mut chance = 0;
        fire_effect_round(
            t.strategy(id).unwrap(),
            None,
            None,
            &mut hand,
            &mut grid,
            &mut extra,
            &mut exp,
            &mut chance,
            1,
            None,
            2,
        )
        .unwrap();
        assert!(hand.is_empty());
        assert_eq!(extra, 0);
    }
    {
        let mut extra = 0;
        let mut exp = 0;
        let mut chance = 3;
        assert!(
            matches!(
                fire_effect_round(
                    t.strategy(2037).unwrap(),
                    None,
                    None,
                    &mut hand,
                    &mut grid,
                    &mut extra,
                    &mut exp,
                    &mut chance,
                    1,
                    None,
                    2,
                ),
                Err(crate::global_env::GlobalError::Unmodeled(_))
            ),
            "fire_effect_round for 2037 without a pool must fail closed"
        );
        let mut pool = pool_season10();
        let mut hand2037: Vec<i64> = Vec::new();
        fire_effect_round(
            t.strategy(2037).unwrap(),
            Some(&mut pool),
            None,
            &mut hand2037,
            &mut grid,
            &mut extra,
            &mut exp,
            &mut chance,
            1,
            None,
            2,
        )
        .unwrap();
        assert_eq!(hand2037.len(), 2);
        assert_eq!(chance, 6);
    }
    {
        let mut extra = 0;
        let mut exp = 0;
        let mut chance = 0;
        fire_effect_round(
            t.strategy(28001).unwrap(),
            None,
            None,
            &mut hand,
            &mut grid,
            &mut extra,
            &mut exp,
            &mut chance,
            1,
            None,
            2,
        )
        .unwrap();
        assert_eq!(hand, vec![99000210]);
        assert_eq!(extra, 20);
    }
    assert_eq!(normal_effr_counter_value(t.strategy(7064).unwrap()), 0);
    assert_eq!(normal_effr_counter_value(t.strategy(23079).unwrap()), 0);
    assert_eq!(normal_effr_counter_value(t.strategy(7097).unwrap()), 0);
    assert_eq!(normal_effr_counter_value(t.strategy(7133).unwrap()), 0);
}

#[test]
fn census_pins_strategy_snapshot() {
    let t = tables();
    assert_eq!(t.npcs.len(), 40);
    assert_eq!(t.strategies.len(), 953);
    assert_eq!(t.strategies.iter().filter(|s| s.is_available).count(), 914);
    for n in &t.npcs {
        assert_eq!(
            (n.special_skip, n.skip_chance),
            if n.special_skip == 24 {
                (24, 3)
            } else {
                (25, 5)
            }
        );
    }
    assert!(t.is_suan_ni_skip(24) && t.is_suan_ni_skip(25) && !t.is_suan_ni_skip(7));
}

#[test]
fn schedule_shape_matches_p3_constraints() {
    let t = tables();
    for seed in [1u64, 2, 3, 42, 777, 1_000_003] {
        let mut rng = crate::offers::OfferRng::new(seed);
        let sched = sample_schedule(&t, &mut rng).unwrap();
        assert_eq!(sched.len(), VISITS_PER_MATCH);
        assert_eq!(sched[0].1, 1, "first visit is R1 (31/31 P3)");
        let rounds: Vec<u32> = sched.iter().map(|(_, r)| *r).collect();
        let mut sorted = rounds.clone();
        sorted.sort_unstable();
        assert_eq!(rounds, sorted, "rounds ascend");
        assert!(rounds.iter().all(|&r| r <= MAX_VISIT_ROUND));
        let npcs: Vec<i64> = sched.iter().map(|(n, _)| *n).collect();
        let mut uniq = npcs.clone();
        uniq.sort_unstable();
        uniq.dedup();
        assert_eq!(uniq.len(), 3, "NPCs distinct");
        for (npc, round) in &sched {
            let cfg = t.npc(*npc).unwrap();
            assert!(*npc != SUAN_NI_NPC_ID);
            assert!(
                cfg.min_round <= *round && *round <= cfg.max_round,
                "window respected"
            );
        }
    }
    let mut a = crate::offers::OfferRng::new(5);
    let mut b = crate::offers::OfferRng::new(5);
    assert_eq!(
        sample_schedule(&t, &mut a).unwrap(),
        sample_schedule(&t, &mut b).unwrap()
    );
}

#[test]
fn offer_pool_membership_and_skip_form() {
    let t = tables();
    for npc in [2i64, 7, 12, 17, 20, 25] {
        for suan_used in [false, true] {
            let mut rng = crate::offers::OfferRng::new(npc as u64 * 31 + suan_used as u64);
            let offer = sample_offer(&t, npc, 2_000_004, suan_used, &mut rng).unwrap();
            let skip = *offer.last().unwrap();
            let strategies = &offer[..offer.len() - 1];
            assert!(!strategies.is_empty() && strategies.len() <= 3);
            let mut uniq = strategies.to_vec();
            uniq.sort_unstable();
            uniq.dedup();
            assert_eq!(uniq.len(), strategies.len(), "distinct");
            for id in strategies {
                let row = t.strategy(*id).unwrap();
                assert_eq!(row.npc, npc);
                assert!(row.is_available);
                assert!(row.sect.map(|s| s == 2).unwrap_or(true));
                assert!(
                    row.include_characters.is_empty()
                        || row.include_characters.contains(&2_000_004)
                );
                assert!(!row.exclude_characters.contains(&2_000_004));
            }
            let expected = if suan_used {
                npc
            } else {
                t.npc(npc).unwrap().special_skip
            };
            assert_eq!(skip, expected, "skip form follows suanNi state (92/92 P3)");
        }
    }
    let mut rng = crate::offers::OfferRng::new(1);
    assert_eq!(
        sample_offer(&t, 28, 2_000_004, false, &mut rng)
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn strategy_6013_excludes_ji_fangsheng_from_npc_6_offers() {
    let mut t = tables();
    t.strategies.retain(|row| row.id == 6013);
    let mut rng = crate::offers::OfferRng::new(1);
    assert_eq!(
        sample_offer(&t, 6, 4_000_004, true, &mut rng).unwrap(),
        vec![6]
    );
    assert_eq!(
        sample_offer(&t, 6, 4_000_001, true, &mut rng).unwrap(),
        vec![6013, 6]
    );
}

#[test]
fn select_strategy_initializes_counters_and_temp() {
    let t = tables();
    let cards = card_table();
    let mut state = state_with_offer(&t, 25, 1, false);
    let idx = state.strategies[0]
        .pendings
        .iter()
        .position(|&p| p == 25002);
    if let Some(idx) = idx {
        let mut pool = pool_season10();
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra_max_hp = 0;
        let mut exp = 0;
        let out = apply_select(
            &t,
            &mut state,
            1,
            idx,
            Some(&mut pool),
            Some(&cards),
            &mut hand, &[],
            &mut chance,
            &mut life,
            &mut extra_max_hp,
            &mut exp,
            1, None,
        )
        .unwrap();
        assert_eq!(out, XianMoSelectOutcome::Strategy { id: 25002 });
        assert_eq!(state.strategies[0].selected, 25002);
        assert!(state.pending_card_pick.is_none());
    }
    let mut state = state_with_offer(&t, 8, 5, true);
    state.strategies[0].pendings = vec![8006, 8004, 8001, 8];
    let mut pool = pool_season10();
    let mut hand = Vec::new();
    let mut chance = 3;
    let mut life = 100;
    let mut extra_max_hp = 0;
    let mut exp = 0;
    let out = apply_select(
        &t,
        &mut state,
        5,
        2,
        Some(&mut pool),
        Some(&cards),
        &mut hand, &[],
        &mut chance,
        &mut life,
        &mut extra_max_hp,
        &mut exp,
        1, None,
    )
    .unwrap();
    assert_eq!(out, XianMoSelectOutcome::Strategy { id: 8001 });
    assert_eq!(hand, vec![430]);
    assert_eq!(state.temp_datas.get(&8001), Some(&0));
    assert!(
        !state.counters.contains_key(&8001),
        "effectRound-gated keys wait for R10"
    );
}

#[test]
fn select_add_card_pool_on_effect_round_grants_once_if_missing() {
    let tables = tables();
    let cards = card_table();
    for (mut hand, grid, expected_hand, expected_exp) in [
        (vec![], vec![], vec![448], 57),
        (vec![448], vec![], vec![448], 58),
        (vec![], vec![448], vec![], 58),
    ] {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 13, pendings: vec![16022, 16013, 16025, 16], selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let (mut chance, mut life, mut extra_hp, mut exp) = (1, 66, 0, 58);
        apply_select(
            &tables, &mut state, 13, 0, Some(&mut pool), Some(&cards),
            &mut hand, &grid, &mut chance, &mut life, &mut extra_hp, &mut exp, 5, Some(5),
        ).unwrap();
        assert_eq!(state.counters.get(&16022), Some(&1));
        assert_eq!(hand, expected_hand);
        assert_eq!(exp, expected_exp);
    }
}

#[test]
fn spring_flow_charges_once_in_round_six_and_activates_in_battle_later() {
    let t = tables();
    assert_eq!(t.strategy(31030).unwrap().effect_round, Some(11));
    let mut state = XianMoState {
        strategies: vec![XianMoSelection { id: 1, pendings: vec![], selected: 31030 }],
        ..Default::default()
    };
    let (mut life, mut extra, mut exp, mut chance) = (77, 13, 17, 3);
    let mut hand = vec![19];
    let mut grid = [7_000_059];
    let mut rng = crate::offers::OfferRng::new(1);
    for round in [5, 6, 6, 7, 10, 11, 11, 12] {
        fire_round_start(
            &t, &mut state, 3_000_003, round, None, None, &mut hand, &mut grid,
            &mut life, &mut extra, &mut exp, &mut chance, 3, None, &mut rng,
        ).unwrap();
        assert_eq!(exp, if round < 6 { 17 } else { 16 });
        assert_eq!(hand, if round < 6 { vec![19] } else { vec![19, 7_000_059] });
        assert_eq!((life, extra, chance, grid), (77, 13, 3, [7_000_059]));
        assert_eq!(state.counters.get(&31030), (round >= 11).then_some(&0));
    }
    assert_eq!(fixture_strategies(&state).unwrap().0, vec![31030]);
}

#[test]
fn engine_owned_effect_rounds_do_not_mutate_match_economy() {
    let t = tables();
    for (id, character, round) in [
        // Rounds below pin the historical test tables. Live tables supply their own gates.
        (7139, 1_000_005, 12),
        (30010, 2_000_004, 8),
        (30015, 2_000_004, 8),
        (30017, 2_000_004, 8),
        (31002, 1_000_001, 13),
        (31003, 1_000_002, 13),
        (31004, 1_000_002, 10),
        (31005, 1_000_003, 8),
        (31007, 1_000_004, 14),
        (31009, 1_000_005, 7),
        (31010, 1_000_005, 6),
        (31013, 2_000_001, 9),
        (31015, 2_000_002, 13),
        (31017, 2_000_003, 13),
        (31018, 2_000_003, 11),
        (31022, 2_000_005, 8),
        (31023, 2_000_006, 10),
        (31024, 2_000_006, 8),
        (31026, 3_000_001, 13),
        (31027, 3_000_002, 11),
        (31028, 3_000_002, 8),
        (31029, 3_000_003, 11),
        (31030, 3_000_003, 11),
        (31031, 3_000_004, 11),
        (31033, 3_000_005, 6),
        (31034, 3_000_005, 11),
        (31035, 3_000_006, 10),
        (31037, 4_000_001, 10),
        (31038, 4_000_001, 8),
        (31040, 4_000_002, 13),
        (31041, 4_000_003, 8),
        (31042, 4_000_003, 12),
        (31044, 4_000_004, 11),
        (31045, 4_000_005, 11),
        (31046, 4_000_005, 15),
        (31047, 4_000_006, 12),
        (31048, 4_000_006, 8),
        (31050, 2_000_002, 12),
        (30023, 4_000_004, 13),
    ] {
        let row = t.strategy(id).unwrap();
        assert!(row.is_battle_effect);
        assert_eq!(row.effect_round, Some(round));
        let mut state = XianMoState {
            strategies: vec![XianMoSelection { id: 1, pendings: vec![], selected: id }],
            ..Default::default()
        };
        let mut hand = vec![19];
        let mut grid = [19];
        let (mut life, mut extra, mut exp, mut chance) = (77, 13, 42, 3);
        let mut rng = crate::offers::OfferRng::new(1);
        for r in [round - 1, round] {
            fire_round_start(
                &t, &mut state, character, r, None, None, &mut hand, &mut grid,
                &mut life, &mut extra, &mut exp, &mut chance, 3, None, &mut rng,
            ).unwrap();
            assert_eq!(state.counters.get(&id), (r == round).then_some(&0));
        }
        assert_eq!(fixture_strategies(&state).unwrap().0, vec![id]);
        assert_eq!((hand, grid, life, extra, exp, chance), (vec![19], [19], 77, 13, 42, 3));
    }
}

#[test]
fn dream_exploration_without_activation_only_accrues_charges() {
    check_unspent(37001, 1, &[(2, 0), (7, 0), (8, -1), (8, -1), (12, -1), (13, -2), (13, -2), (14, -2)]);
}

#[test]
fn unspent_rebirth_does_not_reset_the_character_at_round_fourteen() {
    check_unspent(36004, 3, &[(4, 0), (13, 0), (14, 0)]);
}

fn check_unspent(id: i64, round: u32, expected: &[(u32, i64)]) {
    let t = tables();
    let mut state = state_with_offer(&t, id / 1000, round, false);
    if id == 36004 {
        state.strategies[0].pendings = vec![36004, 25];
    }
    let idx = state.strategies[0].pendings.iter().position(|&x| x == id).unwrap();
    let mut hand = vec![4_000_001, 4_000_002];
    let mut grid = [0; 8];
    let (mut chance, mut life, mut hp, mut exp) = (3, 100, 0, 0);
    let mut rng = crate::offers::OfferRng::new(11);
    apply_select(
        &t, &mut state, round, idx, None, None, &mut hand, &grid,
        &mut chance, &mut life, &mut hp, &mut exp, 1, None,
    ).unwrap();
    assert_eq!(fixture_strategies(&state).unwrap().0, vec![id]);
    assert_eq!(state.counters[&id], 0);
    for &(rd, count) in expected {
        fire_round_start(
            &t, &mut state, 2_000_004, rd, None, None, &mut hand, &mut grid,
            &mut life, &mut hp, &mut exp, &mut chance, 1, None, &mut rng,
        ).unwrap();
        assert_eq!((state.counters[&id], state.temp_datas[&id]), (count, 0));
    }
    assert!(matches!(apply_use(
        &t, &mut state, 14, id, &mut chance, &mut life, &mut hp, &mut hand,
        &mut exp, &mut grid, None, None, None, 1, 2, &mut rng,
    ), Err(GlobalError::Unmodeled(_))));
    assert_eq!(state.counters[&id], expected.last().unwrap().1);
    assert_eq!((chance, life, hp, exp), (3, 100, 0, 0));
    assert_eq!(hand, [4_000_001, 4_000_002]);
    assert_eq!(grid, [0; 8]);
}

#[test]
fn unmodeled_training_offers_are_rejected_with_the_full_season_tables() {
    let t = tables();
    let row = t.strategy(34001).unwrap();
    assert!(row.is_available);
    assert!(matches!(super::actions::check_selectable(&t, row),
                     Err(GlobalError::Unmodeled(_))));
    let row_39002 = t.strategy(39002).unwrap();
    assert!(row_39002.is_available);
    assert!(super::actions::check_selectable(&t, row_39002).is_ok());
}

#[test]
fn select_add_card_pool_bumps_pool_and_grants_conditionally() {
    let t = tables();
    let cards = card_table();
    let mut state = XianMoState {
        npc_display: vec![(12, 1)],
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![12020, 12016, 12025, 24],
            selected: 0,
        }],
        ..Default::default()
    };
    let mut pool = pool_season10();
    let before = pool.entries.iter().map(|e| e.remaining).sum::<i64>();
    let mut hand = Vec::new();
    let mut chance = 3;
    let mut life = 100;
    let mut extra_max_hp = 0;
    let mut exp = 0;
    apply_select(
        &t,
        &mut state,
        1,
        0,
        Some(&mut pool),
        Some(&cards),
        &mut hand, &[],
        &mut chance,
        &mut life,
        &mut extra_max_hp,
        &mut exp,
        1, None,
    )
    .unwrap();
    let after = pool.entries.iter().map(|e| e.remaining).sum::<i64>();
    assert_eq!(after - before, 8);
    let mut extra_hp = 0;
    let mut rng = crate::offers::OfferRng::new(1);
    let mut exp = 0;
    fire_round_start(
        &t,
        &mut state,
        2_000_004,
        12,
        Some(&mut pool),
        Some(&cards),
        &mut hand,
        &mut [],
        &mut life,
        &mut extra_hp,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(hand, vec![298]);
    assert_eq!(state.counters.get(&12020), Some(&1));
    let mut exp = 0;
    let mut chance = 3;
    fire_round_start(
        &t,
        &mut state,
        2_000_004,
        12,
        Some(&mut pool),
        Some(&cards),
        &mut hand,
        &mut [],
        &mut life,
        &mut extra_hp,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(hand, vec![298]);
}

#[test]
fn select_28001_grants_card_and_max_hp_at_r13() {
    let t = tables();
    let cards = card_table();
    let mut state = XianMoState {
        npc_display: vec![(28, 1)],
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![28001, 25],
            selected: 0,
        }],
        ..Default::default()
    };
    let mut pool = pool_season10();
    let mut hand = Vec::new();
    let mut chance = 3;
    let mut life = 100;
    let mut extra_max_hp = 0;
    let mut exp = 0;
    apply_select(
        &t,
        &mut state,
        1,
        0,
        Some(&mut pool),
        Some(&cards),
        &mut hand, &[],
        &mut chance,
        &mut life,
        &mut extra_max_hp,
        &mut exp,
        1, None,
    )
    .unwrap();
    assert!(hand.is_empty());
    assert_eq!(life, 100);
    let mut extra_hp = 0;
    let mut rng = crate::offers::OfferRng::new(1);
    let mut exp = 0;
    fire_round_start(
        &t,
        &mut state,
        2_000_004,
        13,
        Some(&mut pool),
        Some(&cards),
        &mut hand,
        &mut [],
        &mut life,
        &mut extra_hp,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(hand, vec![99000210]);
    assert_eq!(extra_hp, 20);
    assert_eq!(life, 100);
    assert_eq!(state.counters.get(&28001), Some(&1));
    let mut exp = 0;
    let mut chance = 3;
    fire_round_start(
        &t,
        &mut state,
        2_000_004,
        13,
        Some(&mut pool),
        Some(&cards),
        &mut hand,
        &mut [],
        &mut life,
        &mut extra_hp,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(hand, vec![99000210]);
    assert_eq!(extra_hp, 20);
}

#[test]
fn skip_first_suan_ni_then_plain() {
    let t = tables();
    let cards = card_table();
    let mut state = state_with_offer(&t, 20, 1, false);
    let skip_idx = state.strategies[0].pendings.len() - 1;
    assert_eq!(state.strategies[0].pendings[skip_idx], 25);
    let mut pool = pool_season10();
    let mut hand = Vec::new();
    let mut chance = 3;
    let mut life = 100;
    let mut extra_max_hp = 0;
    let mut exp = 0;
    let out = apply_select(
        &t,
        &mut state,
        1,
        skip_idx,
        Some(&mut pool),
        Some(&cards),
        &mut hand, &[],
        &mut chance,
        &mut life,
        &mut extra_max_hp,
        &mut exp,
        1, None,
    )
    .unwrap();
    assert!(matches!(
        out,
        XianMoSelectOutcome::SuanNiSkip {
            skip_id: 25,
            chance_gain: 0,
            ..
        }
    ));
    assert_eq!((chance, state.chance_cap_delta), (3, 0));
    assert!(state.suan_ni_used);
    assert_eq!(state.npc_display, vec![(25, 1)]);
    let suan = state.suan_ni.clone().unwrap();
    assert_eq!((suan.id, suan.selected), (1, 25));
    let mut extra_hp = 0;
    let mut rng = crate::offers::OfferRng::new(4);
    let sampled = replace_with_suan_ni_offer(&t, &mut state, 1, 2_000_004, 1, &mut rng).unwrap();
    assert_eq!(sampled.len(), 3);
    assert!(sampled.iter().all(|id| t.strategy(*id).unwrap().npc == 25));
    // Force the default to an allowed npc-25 strategy (25003):
    // most npc-25 rows are ActiveCountable with unmodeled uses and
    // still fail closed at select, so a sampled unmodeled default
    // cannot be exercised here.
    let offer = vec![25003, 25001, 25002];
    state.strategies[0].pendings = offer.clone();
    let mut exp = 0;
    assert!(matches!(
        apply_select(
            &t,
            &mut state,
            1,
            3,
            Some(&mut pool),
            Some(&cards),
            &mut hand, &[],
            &mut chance,
            &mut life,
            &mut extra_hp,
            &mut exp,
            1, None,
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    let mut exp = 0;
    let mut chance = 3;
    fire_round_start(
        &t,
        &mut state,
        2_000_004,
        2,
        Some(&mut pool),
        Some(&cards),
        &mut hand,
        &mut [],
        &mut life,
        &mut extra_hp,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(state.strategies[0].selected, offer[0]);
    assert_eq!(state.selection_round(offer[0]), Some(2));
    assert_eq!(life, 112);
    let mut state = state_with_offer(&t, 12, 1, false);
    let skip_idx = state.strategies[0].pendings.len() - 1;
    assert_eq!(state.strategies[0].pendings[skip_idx], 24);
    let mut pool = pool_season10();
    let mut hand = Vec::new();
    let mut chance = 3;
    let mut life = 100;
    let mut extra_max_hp = 0;
    let mut exp = 0;
    let out = apply_select(
        &t,
        &mut state,
        1,
        skip_idx,
        Some(&mut pool),
        Some(&cards),
        &mut hand, &[],
        &mut chance,
        &mut life,
        &mut extra_max_hp,
        &mut exp,
        1, None,
    )
    .unwrap();
    assert!(matches!(
        out,
        XianMoSelectOutcome::SuanNiSkip {
            skip_id: 24,
            chance_gain: 0,
            ..
        }
    ));
    assert_eq!(state.npc_display, vec![(24, 1)]);
    assert_eq!((chance, state.chance_cap_delta), (3, 0));
    for (npc, gain) in [(5, 3), (26, 5)] {
        let mut state = state_with_offer(&t, npc, 3, true);
        let idx = state.strategies[0].pendings.len() - 1;
        assert_eq!(state.strategies[0].pendings[idx], npc);
        let mut chance = 3;
        let out = apply_select(
            &t, &mut state, 3, idx, Some(&mut pool), Some(&cards), &mut hand,
            &[], &mut chance, &mut life, &mut extra_max_hp, &mut exp, 1, None,
        ).unwrap();
        assert_eq!(out, XianMoSelectOutcome::PlainSkip { skip_id: npc, chance_gain: gain });
        assert_eq!((chance, state.chance_cap_delta), (3 + gain, gain));
    }
}

#[test]
fn suan_ni_secondary_pool_respects_npc_and_display_conditions() {
    let t = tables();
    for (npc, excluded) in [(24, [24001, 24011]), (25, [25011, 25013])] {
        let mut rng = crate::offers::OfferRng::new(15);
        let mut non_ascending = false;
        for _ in 0..8 {
            let first = XianMoSelection {
                id: 13,
                pendings: vec![npc],
                selected: npc,
            };
            let mut state = XianMoState {
                suan_ni: Some(first.clone()),
                strategies: vec![first],
                ..Default::default()
            };
            let offer = replace_with_suan_ni_offer(&t, &mut state, 13, 2_000_004, 5, &mut rng)
                .unwrap();
            assert_eq!(offer.len(), 3);
            assert!(offer.iter().all(|&id| t.strategy(id).unwrap().npc == npc));
            assert!(offer.iter().all(|id| !excluded.contains(id)));
            non_ascending |= offer.windows(2).any(|pair| pair[0] > pair[1]);
            assert!(replace_with_suan_ni_offer(&t, &mut state, 13, 2_000_004, 5, &mut rng)
                .is_err());
            assert_eq!(state.strategies[0].pendings, offer);
        }
        assert!(non_ascending);
        assert!(excluded.into_iter().all(|id| t.strategy(id).unwrap().suan_ni_eligible(1, 1)));
    }
}

#[test]
fn fumo_grid_sets_temp_data() {
    let t = tables();
    let mut state = XianMoState {
        strategies: vec![XianMoSelection {
            id: 11,
            pendings: vec![5001, 5002, 5003, 5],
            selected: 5001,
        }],
        ..Default::default()
    };
    state.temp_datas.insert(5001, 0);
    apply_fumo_grid(&t, &mut state, 5001, 1, 3).unwrap();
    assert_eq!(state.temp_datas.get(&5001), Some(&1));
    assert!(apply_fumo_grid(&t, &mut state, 5001, 3, 3).is_err());
    assert!(apply_fumo_grid(&t, &mut state, 5002, 0, 3).is_err());
}

#[test]
fn effect_round_arms_grant_or_fail_closed() {
    let t = tables();
    let cards = card_table();
    let mut state = XianMoState {
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![17032, 17001, 17002, 17],
            selected: 17032,
        }],
        ..Default::default()
    };
    let mut pool = pool_season10();
    let before = pool.entries.iter().map(|e| e.remaining).sum::<i64>();
    let mut hand = Vec::new();
    let mut life = 100;
    let mut extra_hp = 0;
    let mut rng = crate::offers::OfferRng::new(1);
    let mut exp = 0;
    let mut chance = 3;
    fire_round_start(
        &t,
        &mut state,
        2_000_004,
        12,
        Some(&mut pool),
        Some(&cards),
        &mut hand,
        &mut [],
        &mut life,
        &mut extra_hp,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(hand, vec![422]);
    assert_eq!(
        pool.entries.iter().map(|e| e.remaining).sum::<i64>() - before,
        4
    );
    let mut state = XianMoState {
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![4032, 4033, 4034, 4],
            selected: 4032,
        }],
        ..Default::default()
    };
    let mut pool = pool_season10();
    let mut hand = Vec::new();
    let mut exp = 0;
    fire_round_start(
        &t,
        &mut state,
        2_000_004,
        14,
        Some(&mut pool),
        Some(&cards),
        &mut hand,
        &mut [],
        &mut life,
        &mut extra_hp,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(hand, vec![46]);
    assert_eq!(exp, -2);
    assert_eq!(state.counters.get(&4032), Some(&1));
    let mut state = XianMoState {
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![17037, 17001, 17002, 17],
            selected: 17037,
        }],
        ..Default::default()
    };
    let mut pool = pool_season10();
    let mut hand = Vec::new();
    let mut exp = 0;
    let mut chance = 3;
    fire_round_start(
        &t,
        &mut state,
        2_000_004,
        6,
        Some(&mut pool),
        Some(&cards),
        &mut hand,
        &mut [],
        &mut life,
        &mut extra_hp,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(hand, vec![4000040]);
    assert_eq!(exp, -1);
    assert_eq!(state.temp_datas.get(&17037), Some(&1));
}

#[test]
fn select_landing_grant_and_get_card_on_round_grant() {
    let t = tables();
    let cards = card_table();
    let mut state = state_with_offer(&t, 25, 1, false);
    state.strategies[0].pendings = vec![25003, 25001, 25002, 25];
    let mut pool = pool_season10();
    let mut hand = Vec::new();
    let mut chance = 3;
    let mut life = 100;
    let mut extra_max_hp = 0;
    let mut exp = 0;
    let out = apply_select(
        &t,
        &mut state,
        1,
        0,
        Some(&mut pool),
        Some(&cards),
        &mut hand, &[],
        &mut chance,
        &mut life,
        &mut extra_max_hp,
        &mut exp,
        1, None,
    )
    .unwrap();
    assert_eq!(out, XianMoSelectOutcome::Strategy { id: 25003 });
    assert_eq!(life, 112);
    assert_eq!(state.temp_datas.get(&25003), Some(&0));
    let initial = (extra_max_hp, chance);
    for level in [2, 3, 3, 4, 5] {
        grant_realm_gated_normal_effects(&t, &mut state, level, &mut chance, &mut extra_max_hp);
        let gain = if level >= 3 { 3 } else { 0 };
        assert_eq!((extra_max_hp, chance), (initial.0 + gain, initial.1 + gain));
        assert_eq!(state.temp_datas.get(&25003), Some(&0));
        assert_eq!(state.chance_cap_delta, 0);
    }
    let mut state = XianMoState {
        strategies: vec![XianMoSelection {
            id: 11,
            pendings: vec![7061, 7062, 7063, 7],
            selected: 7061,
        }],
        ..Default::default()
    };
    let mut pool = pool_season10();
    let mut hand = Vec::new();
    let mut life = 100;
    let mut extra_hp = 0;
    let mut rng = crate::offers::OfferRng::new(1);
    let mut exp = 0;
    fire_round_start(
        &t,
        &mut state,
        2_000_004,
        12,
        Some(&mut pool),
        Some(&cards),
        &mut hand,
        &mut [],
        &mut life,
        &mut extra_hp,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(hand, vec![215]);
    assert_eq!(state.counters.get(&7061), Some(&1));
    let mut state = XianMoState {
        strategies: vec![XianMoSelection {
            id: 11,
            pendings: vec![7061, 7062, 7063, 7],
            selected: 7061,
        }],
        ..Default::default()
    };
    let mut hand = vec![215];
    let mut exp = 0;
    let mut chance = 3;
    fire_round_start(
        &t,
        &mut state,
        2_000_004,
        12,
        Some(&mut pool),
        Some(&cards),
        &mut hand,
        &mut [],
        &mut life,
        &mut extra_hp,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(hand, vec![215, 215]);
    assert_eq!(exp, -1);
}

#[test]
fn active_toggle_and_match_strategies_fail_closed_at_select() {
    let t = tables();
    // Fail-closed rows are registered in UNMODELED_*; the guard is
    // also checked against the unavailable row 2006.
    assert!(!UNMODELED_MATCH_EFFECT_STRATEGIES.is_empty());
    assert!(
        matches!(
            check_selectable(&t, t.strategy(2006).unwrap()),
            Err(crate::global_env::GlobalError::Unmodeled(_))
        ),
        "check_selectable for unavailable 2006 must fail closed"
    );
    // 10002 selects cleanly: its use is step-level (talent
    // re-pick in `global_env`, `step_scroll_talent_repick`), while
    // `apply_use` itself stays fail-closed for it. 25002 / 18005
    // pass as `PickXianMoCard` picker rows (`picker.rs`). All 17
    // Switch rows and the evidenced ActiveCountable /
    // ActiveCoolDown batch now pass (UseXianMo serves them; see
    // apply_use).
    assert!(check_selectable(&t, t.strategy(10002).unwrap()).is_ok());
    for id in [1001, 1002, 1003, 1004, 1005, 1006, 1007, 1008, 1009, 1010, 3001, 5010, 7036, 7094, 7116, 7135, 23069] {
        let row = t.strategy(id).unwrap();
        assert_eq!(row.category, "Switch", "test fixture {id} category");
        assert!(row.is_battle_effect, "test fixture {id} battle flag");
        assert!(
            check_selectable(&t, row).is_ok(),
            "check_selectable for {id} must pass"
        );
    }
    for id in [2001, 7119, 18002, 18001, 18003, 18004, 22001, 24010, 2004, 15021, 24009,
               22002, 22003, 2002, 2012, 2016, 2036, 7062, 7070, 15014, 15020, 15025,
               15026, 16013, 16018, 16021, 16025, 23067, 24001, 24005, 24007,
               24012, 25004, 25007, 25009, 25010, 25014, 2005, 23052, 7106,
               16014, 24008, 25012, 23057, 2013, 3013, 7081] {
        assert!(
            check_selectable(&t, t.strategy(id).unwrap()).is_ok(),
            "check_selectable for {id} must pass"
        );
    }
    // Evidenced ActiveCoolDown batch passes (2003/15001 + new
    // 26002 / 26005 / 7075 / 7044 via `use_effects`; 7012 sword
    // re-pick, 7136 mad-sword draw, 11001-11004 secret-scroll picks).
    for id in [2003, 15001, 26002, 26005, 7075, 7044, 7012, 7136, 11001, 11002, 11003,
               11004] {
        assert!(
            check_selectable(&t, t.strategy(id).unwrap()).is_ok(),
            "check_selectable for {id} must pass"
        );
    }
    for row in t.strategies.iter().filter(|r| r.category == "ActiveCoolDown" && r.is_available && !matches!(r.id, 2003 | 15001 | 15002 | 15003 | 15004 | 15005 | 15006 | 15007 | 15008 | 15009 | 15010 | 15011 | 15012 | 15013 | 15017 | 7072 | 16020 | 16023 | 23074 | 26003 | 26002 | 26005 | 7075 | 7044 | 23056 | 23073 | 23081 | 23082 | 23083 | 23084 | 2007 | 15023 | 16003 | 15019 | 7073 | 7012 | 7136 | 11001 | 11002 | 11003 | 11004 | 31012)) {
        assert!(
            matches!(
                check_selectable(&t, row),
                Err(crate::global_env::GlobalError::Unmodeled(_))
            ),
            "check_selectable for {} must fail closed",
            row.id
        );
    }
    for id in [7064, 7099, 7100, 3012, 23079, 7097, 7133, 8001] {
        assert!(
            check_selectable(&t, t.strategy(id).unwrap()).is_ok(),
            "check_selectable for {id} must pass"
        );
    }
}

#[test]
fn select_time_gates_and_fixture_gate() {
    let t = tables();
    let cards = card_table();
    let mut state = XianMoState {
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![19003, 19004, 19005, 19],
            selected: 0,
        }],
        ..Default::default()
    };
    let mut pool = pool_season10();
    let mut hand = Vec::new();
    let mut chance = 3;
    let mut life = 100;
    let mut extra_max_hp = 0;
    let mut exp = 0;
    let out = apply_select(
        &t,
        &mut state,
        1,
        0,
        Some(&mut pool),
        Some(&cards),
        &mut hand, &[],
        &mut chance,
        &mut life,
        &mut extra_max_hp,
        &mut exp,
        1, None,
    )
    .unwrap();
    assert_eq!(out, XianMoSelectOutcome::Strategy { id: 19003 });
    assert_eq!(state.strategies[0].selected, 19003);
    let pick = state.pending_card_pick.clone().unwrap();
    assert_eq!(pick.strategy_id, 19003);
    assert_eq!(pick.candidates, vec![282, 283, 284, 285]);
    for (id, ok) in [
        (26001, false),
        (7012, true),
        (2011, true),
        (2037, true),
        (7121, true),
        (2015, true),
        (3013, true),
        (3005, true),
        (7011, true),
        (7134, true),
        (7038, true),
        (7062, true),
        (7114, true),
        (7056, true),
    ] {
        let state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 5,
                pendings: vec![id, 2001, 2002, 2],
                selected: id,
            }],
            ..Default::default()
        };
        let r = fixture_strategies(&state);
        assert_eq!(r.is_ok(), ok, "fixture gate for {id}");
        if ok {
            assert_eq!(r.unwrap().0, vec![id]);
        }
    }
}

#[test]
fn all_available_xianmo_strategies_are_selectable_or_registered() {
    let t = tables();
    let avail: Vec<&XianMoStrategy> = t
        .strategies
        .iter()
        .filter(|r| r.is_available && !is_skip_strategy(r.id))
        .collect();
    assert_eq!(avail.len(), 914);
    let failing: Vec<i64> = avail
        .iter()
        .filter(|row| check_selectable(&t, row).is_err())
        .map(|row| row.id)
        .collect();
    assert_eq!(
        failing,
        UNMODELED_MATCH_EFFECT_STRATEGIES.to_vec(),
        "every unselectable available row must be registered unmodeled"
    );
    assert!(UNMODELED_BATTLE_STRATEGIES.is_empty());
}

#[test]
fn build27200831_hook_rows_smoke() {
    let t = tables();
    let cards = card_table();
    let mut rng = crate::offers::OfferRng::new(7);
    let mut st = XianMoState { strategies: vec![XianMoSelection { id: 1, pendings: vec![23087], selected: 23087 }], ..Default::default() };
    let (mut chance, mut extra) = (1i64, 0i64);
    crate::xian_mo::apply_refine_active_bonuses_for_card(
        &t, &mut st, &mut chance, &mut extra,
        Some(""), Some("青木灵"), 4, 215,
    );
    assert_eq!(extra, 1);
    crate::xian_mo::apply_refine_active_bonuses_for_card(
        &t, &mut st, &mut chance, &mut extra,
        Some(""), Some("青木灵"), 3, 215,
    );
    assert_eq!(extra, 1, "realm-3 refine must not grant");
    let levels = crate::levels::load_levels(
        &crate::tables::fixed_config_dir().join("LevelConfig.json"),
    )
    .unwrap();
    let need2 = crate::levels::need_exp_for(2, &levels).unwrap();
    let st9 = XianMoState { strategies: vec![XianMoSelection { id: 1, pendings: vec![30009], selected: 30009 }], ..Default::default() };
    assert!(crate::xian_mo::xianmo_breakthrough_available_with_physique(
        Some(&t), &st9, 1, need2 - 4, &levels, 1, 0,
    ));
    assert!(!crate::xian_mo::xianmo_breakthrough_available_with_physique(
        Some(&t), &st9, 1, need2 - 5, &levels, 1, 0,
    ));
    let mut st15 = XianMoState { strategies: vec![XianMoSelection { id: 1, pendings: vec![33015], selected: 33015 }], ..Default::default() };
    let (mut hand15, mut exp15, mut life15) = (vec![], 3i64, 100i64);
    let mut grid15 = vec![0i64; 4];
    crate::xian_mo::picker::apply_picker_use_guarded(
        &t, &mut st15, 2, 33015, &mut life15, &mut hand15, &mut exp15,
        &mut grid15, None, Some(&cards), None, 2, 2, &mut rng, &[],
    )
    .unwrap();
    let pick = st15.pending_card_pick.clone().unwrap();
    assert_eq!(pick.candidates.len(), 8);
    assert_eq!(exp15, 2);
    let mut st28 = XianMoState { strategies: vec![XianMoSelection { id: 1, pendings: vec![30028], selected: 30028 }], ..Default::default() };
    let (mut chance28, mut life28, mut extra28, mut exp28) = (3i64, 100i64, 0i64, 0i64);
    let mut hand28 = vec![];
    let mut grid28 = vec![0i64; 2];
    apply_use(
        &t, &mut st28, 1, 30028, &mut chance28, &mut life28, &mut extra28,
        &mut hand28, &mut exp28, &mut grid28, None, Some(&cards), None, 1, 2, &mut rng,
    )
    .unwrap();
    assert_eq!(hand28.len(), 1);
    let granted = cards.get(hand28[0]).unwrap();
    assert_eq!(granted.subcategory, crate::cards::SUBCAT_MISHU);
    assert_eq!(granted.realm, 1);
    assert_eq!(st28.counters.get(&30028), Some(&1));
}

#[test]
fn picker_31012_from_opponent_grid() {
    let t = tables();
    let cards = card_table();
    let mut rng = crate::offers::OfferRng::new(3);
    let mut st = XianMoState { strategies: vec![XianMoSelection { id: 1, pendings: vec![31012], selected: 31012 }], ..Default::default() };
    let opp = vec![1000001, 215, 0, 1_020_040, 1_020_026, 1_010_026];
    let (mut hand, mut exp, mut life) = (vec![], 5i64, 100i64);
    let mut grid = vec![0i64; 4];
    crate::xian_mo::picker::apply_picker_use_guarded(
        &t, &mut st, 2, 31012, &mut life, &mut hand, &mut exp,
        &mut grid, None, Some(&cards), None, 2, 2, &mut rng, &opp,
    )
    .unwrap();
    let pick = st.pending_card_pick.clone().unwrap();
    assert_eq!(pick.candidates, vec![1000001, 1_010_040, 1_010_026]);
    assert_eq!(exp, 4);
    assert_eq!(st.counters.get(&31012), Some(&2));
    let mut st1 = XianMoState { strategies: vec![XianMoSelection { id: 1, pendings: vec![31012], selected: 31012 }], ..Default::default() };
    assert!(crate::xian_mo::picker::apply_picker_use_guarded(
        &t, &mut st1, 1, 31012, &mut life, &mut hand, &mut exp,
        &mut grid, None, Some(&cards), None, 1, 2, &mut rng, &opp,
    )
    .is_err());
}

/// Game evidence in 27235079: for NPC 31 at round 1, two character-specific
/// rows and one shared row form each player's complete eligible pool.
#[test]
fn ni_jue_round_one_offer_has_exactly_two_exclusives_for_each_character() {
    const NI_JUE: i64 = 31;
    const SHARED: i64 = 31_049;
    let t = tables();
    let npc = t.npc(NI_JUE).expect("round-one Ni Jue NPC exists");
    assert_eq!((npc.min_round, npc.max_round), (1, 1));
    let path = crate::tables::fixed_config_dir().join("CharacterConfig.json");
    let characters: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let ids = characters["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_i64().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(ids.len(), 24);
    let mut exclusives = std::collections::BTreeMap::<i64, Vec<i64>>::new();
    for row in t
        .strategies
        .iter()
        .filter(|s| s.npc == NI_JUE && s.is_available)
    {
        if row.id == SHARED {
            assert!(row.include_characters.is_empty());
            continue;
        }
        assert_eq!(row.include_characters.len(), 1, "exclusive {}", row.id);
        exclusives
            .entry(row.include_characters[0])
            .or_default()
            .push(row.id);
    }
    assert_eq!(
        exclusives
            .keys()
            .copied()
            .collect::<std::collections::BTreeSet<_>>(),
        ids
    );
    for (character, mut expected) in exclusives {
        assert_eq!(expected.len(), 2, "character {character}");
        expected.push(SHARED);
        expected.sort_unstable();
        for seed in [1, 42, 999] {
            let mut rng = crate::offers::OfferRng::new(seed);
            let mut actual = sample_offer(&t, NI_JUE, character, false, &mut rng).unwrap();
            assert_eq!(actual.pop(), Some(npc.special_skip));
            assert_eq!(actual, expected, "character {character}, seed {seed}");
        }
    }
}

#[test]
fn schedule_enforces_round_gaps_excludes_zero_weight_npcs_and_parses_refresh_flags() {
    let t = tables();
    for npc_id in [24i64, 25] {
        assert_eq!(t.npc(npc_id).unwrap().weight, 0);
    }
    for npc_id in [5i64, 9, 13, 17, 23, 32] {
        assert_eq!(t.npc(npc_id).unwrap().refresh_count, 1, "npc {npc_id}");
    }
    for npc_id in [26i64, 29, 30, 35, 36, 38] {
        assert!(t.npc(npc_id).unwrap().is_single_pending_npc, "npc {npc_id}");
    }
    for seed in 1u64..=200 {
        let mut rng = crate::offers::OfferRng::new(seed);
        let sched = sample_schedule(&t, &mut rng).unwrap();
        assert_eq!(sched[0].1, 1);
        assert!(matches!(sched[1].1, 3 | 5 | 6 | 7 | 8 | 9), "r2={}", sched[1].1);
        assert!(sched[2].1 >= sched[1].1 + 2 && sched[2].1 <= MAX_VISIT_ROUND);
        assert!(sched.iter().all(|(id, _)| *id != 24 && *id != 25));
    }
}

#[test]
fn visit_eligible_in_context_enforces_expr_gates() {
    let t = tables();
    let s30001 = t.strategy(30001).unwrap();
    assert!(s30001.visit_eligible_in_context(30, 2_000_004, 1, 1, &[2_000_004], &[], &[], &[]));
    assert!(!s30001.visit_eligible_in_context(30, 2_000_004, 1, 1, &[1_000_001], &[], &[], &[]));

    let s7072 = t.strategy(7072).unwrap();
    assert!(s7072.visit_eligible_in_context(7, 1_000_005, 10, 3, &[], &[], &[], &[]));
    assert!(!s7072.visit_eligible_in_context(7, 1_000_005, 11, 3, &[], &[], &[], &[]));

    let s16004 = t.strategy(16004).unwrap();
    assert!(s16004.visit_eligible_in_context(16, 2_000_004, 3, 2, &[], &[1], &[], &[]));
    assert!(!s16004.visit_eligible_in_context(16, 2_000_004, 3, 2, &[], &[2], &[], &[]));

    let s7025 = t.strategy(7025).unwrap();
    assert!(s7025.visit_eligible_in_context(7, 3_000_001, 6, 3, &[], &[], &[], &[]));
    assert!(!s7025.visit_eligible_in_context(7, 3_000_001, 6, 3, &[], &[], &[17092], &[]));

    let s7154 = t.strategy(7154).unwrap();
    assert!(s7154.visit_eligible_in_context(7, 2_000_002, 6, 3, &[], &[], &[], &[122]));
    assert!(!s7154.visit_eligible_in_context(7, 2_000_002, 6, 3, &[], &[], &[], &[]));
}
