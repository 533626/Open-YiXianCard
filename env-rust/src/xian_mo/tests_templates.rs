use super::*;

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

fn held_state(id: i64) -> XianMoState {
    let mut state = XianMoState {
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![id, 2001, 2002, 2],
            selected: id,
        }],
        ..Default::default()
    };
    state.temp_datas.insert(id, 0);
    state.counters.insert(id, 0);
    state
}

#[test]
fn switch_toggle_flips_temp_and_passes_fixture() {
    let t = tables();
    let mut state = held_state(1001);
    state.counters.insert(1001, 7);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    apply_use(&t, &mut state, 5, 1001, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    assert_eq!(state.temp_datas.get(&1001), Some(&1));
    assert_eq!(state.counters.get(&1001), Some(&7));
    assert_eq!((chance, life, extra), (3, 100, 0));
    apply_use(&t, &mut state, 5, 1001, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    assert_eq!(state.temp_datas.get(&1001), Some(&0));
    assert_eq!(state.counters.get(&1001), Some(&7));
    let (held, temp) = fixture_strategies(&state).unwrap();
    assert_eq!(held, vec![1001]);
    assert_eq!(temp.get("1001"), Some(&0));
    apply_use(&t, &mut state, 5, 1001, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    let (_, temp) = fixture_strategies(&state).unwrap();
    assert_eq!(temp.get("1001"), Some(&1));
    let mut state = XianMoState::default();
    let before = (state.temp_datas.clone(), state.counters.clone());
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    assert!(matches!(
        apply_use(&t, &mut state, 5, 1001, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    assert_eq!(
        (state.temp_datas.clone(), state.counters.clone()),
        before
    );
    assert_eq!((chance, life, extra), (3, 100, 0));
}

#[test]
fn switch_7135_landing_grants_four_max_hp_on_select_and_suan_ni() {
    let t = tables();
    let cards = card_table();
    let mut state = XianMoState {
        npc_display: vec![(7, 1)],
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![7135, 7061, 7062, 7],
            selected: 0,
        }],
        ..Default::default()
    };
    let mut pool = pool_season10();
    let mut hand = Vec::new();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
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
        &mut extra,
        &mut exp,
        1, None,
    )
    .unwrap();
    assert_eq!(out, XianMoSelectOutcome::Strategy { id: 7135 });
    assert_eq!(extra, 4);
    assert_eq!(life, 100);
    assert_eq!(state.temp_datas.get(&7135), Some(&0));
    apply_use(&t, &mut state, 2, 7135, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    assert_eq!(state.temp_datas.get(&7135), Some(&1));
    assert_eq!(extra, 4);
    let mut state = XianMoState {
        npc_display: vec![(7, 1)],
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![7135, 7061, 7062],
            selected: 0,
        }],
        suan_ni: Some(XianMoSelection {
            id: 1,
            pendings: vec![7135, 7061, 7062],
            selected: 25,
        }),
        ..Default::default()
    };
    let mut pool = pool_season10();
    let mut hand = Vec::new();
    let mut life = 100;
    let mut extra = 0;
    let mut rng = crate::offers::OfferRng::new(1);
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
        &mut extra,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(state.strategies[0].selected, 7135);
    assert_eq!(extra, 4);
    assert_eq!(life, 100);
    assert_eq!(state.temp_datas.get(&7135), Some(&0));
}

#[test]
fn use_2001_grants_round_plus_other_once() {
    let t = tables();
    let mut state = held_state(2001);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    apply_use(&t, &mut state, 5, 2001, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    assert_eq!(life, 113);
    assert_eq!(chance, 3);
    assert_eq!(extra, 0);
    assert_eq!(state.counters.get(&2001), Some(&1));
    assert!(matches!(
        apply_use(&t, &mut state, 6, 2001, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    assert_eq!(life, 113);
    assert_eq!(state.counters.get(&2001), Some(&1));
    let mut state = XianMoState::default();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    assert!(matches!(
        apply_use(&t, &mut state, 5, 2001, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    assert_eq!(life, 100);
}

#[test]
fn use_7119_grants_life_chance_and_recharges_from_negative() {
    let t = tables();
    let mut state = held_state(7119);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    apply_use(&t, &mut state, 5, 7119, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    assert_eq!(life, 103);
    assert_eq!(chance, 4);
    assert_eq!(extra, 0);
    assert_eq!(state.counters.get(&7119), Some(&1));
    assert!(matches!(
        apply_use(&t, &mut state, 5, 7119, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    assert_eq!((life, chance), (103, 4));
    *state.counters.get_mut(&7119).unwrap() -= 1;
    assert_eq!(state.counters.get(&7119), Some(&0));
    apply_use(&t, &mut state, 7, 7119, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    assert_eq!(life, 106);
    assert_eq!(chance, 5);
    assert_eq!(state.counters.get(&7119), Some(&1));
    let mut state = held_state(7119);
    state.counters.insert(7119, -2);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    apply_use(&t, &mut state, 5, 7119, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    assert_eq!(state.counters.get(&7119), Some(&-1));
    apply_use(&t, &mut state, 5, 7119, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    assert_eq!(state.counters.get(&7119), Some(&0));
    apply_use(&t, &mut state, 5, 7119, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    assert_eq!(state.counters.get(&7119), Some(&1));
    assert_eq!(life, 109);
    assert_eq!(chance, 6);
    assert!(matches!(
        apply_use(&t, &mut state, 5, 7119, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
}

#[test]
fn use_18002_escalating_cost_and_floor() {
    let t = tables();
    let mut state = held_state(18002);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    apply_use(&t, &mut state, 5, 18002, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    assert_eq!(life, 95);
    assert_eq!(extra, 5);
    assert_eq!(state.counters.get(&18002), Some(&1));
    apply_use(&t, &mut state, 6, 18002, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    assert_eq!(life, 85);
    assert_eq!(extra, 10);
    assert_eq!(state.counters.get(&18002), Some(&2));
    apply_use(&t, &mut state, 7, 18002, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    assert_eq!(life, 70);
    assert_eq!(extra, 15);
    assert_eq!(state.counters.get(&18002), Some(&3));
    assert_eq!(chance, 3);
    assert!(matches!(
        apply_use(&t, &mut state, 8, 18002, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    assert_eq!(life, 70);
    assert_eq!(extra, 15);
    let mut state = held_state(18002);
    state.counters.insert(18002, 2);
    let mut chance = 3;
    let mut life = 10;
    let mut extra = 0;
    apply_use(&t, &mut state, 9, 18002, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)).unwrap();
    assert_eq!(life, 1);
    assert_eq!(extra, 5);
}

#[test]
fn use_unmodeled_strategies_fail_closed() {
    let t = tables();
    let mut hand: Vec<i64> = Vec::new();
    for id in [18005, 10002, 25002] {
        let mut state = held_state(id);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        assert!(
            matches!(
                apply_use(&t, &mut state, 5, id, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)),
                Err(crate::global_env::GlobalError::Unmodeled(_))
            ),
            "apply_use for {id} must fail closed"
        );
        assert_eq!((chance, life, extra), (3, 100, 0));
    }
    let mut state = held_state(1001);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    assert!(matches!(
        apply_use(&t, &mut state, 5, 999_999, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)),
        Err(crate::global_env::GlobalError::Unmodeled(_))
    ));
}

#[test]
fn cultivation_costs_on_instant_and_round_grants() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = XianMoState {
            npc_display: vec![(8, 5)],
            strategies: vec![XianMoSelection {
                id: 5,
                pendings: vec![8006, 8004, 8001, 8],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 7;
        let out = apply_select(
            &t, &mut state, 5, 2, Some(&mut pool), Some(&cards),
            &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 1, None,
        )
        .unwrap();
        assert_eq!(out, XianMoSelectOutcome::Strategy { id: 8001 });
        assert_eq!(hand, vec![430]);
        assert_eq!(exp, 6);
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(8, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![8001, 8004, 8006],
                selected: 0,
            }],
            suan_ni: Some(XianMoSelection {
                id: 1,
                pendings: vec![8001, 8004, 8006],
                selected: 8,
            }),
            ..Default::default()
        };
        let mut pool = pool_season10();
        let mut hand = Vec::new();
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 7;
        let mut chance = 3;
        let mut rng = crate::offers::OfferRng::new(1);
        fire_round_start(
            &t, &mut state, 2_000_004, 2, Some(&mut pool), Some(&cards),
            &mut hand, &mut [], &mut life, &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
        )
        .unwrap();
        assert_eq!(state.strategies[0].selected, 8001);
        assert_eq!(hand, vec![430]);
        assert_eq!(exp, 6);
    }
    {
        let state_with = |hand0: Vec<i64>, grid: Vec<i64>| {
            let mut state = XianMoState {
                npc_display: vec![(12, 1)],
                strategies: vec![XianMoSelection {
                    id: 1,
                    pendings: vec![12020, 12016, 12025, 24],
                    selected: 12020,
                }],
                counters: [((12020), 0)].into_iter().collect(),
                ..Default::default()
            };
            state.temp_datas.insert(12020, 0);
            (state, hand0, grid)
        };
        let mut pool = pool_season10();
        let mut life = 100;
        let mut extra = 0;
        let mut rng = crate::offers::OfferRng::new(1);
        let (mut state, mut hand, mut grid) = state_with(Vec::new(), vec![0; 3]);
        let mut exp = 5;
        let mut chance = 3;
        fire_round_start(
            &t, &mut state, 2_000_004, 12, Some(&mut pool), Some(&cards),
            &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
        )
        .unwrap();
        assert_eq!(hand, vec![298]);
        assert_eq!(exp, 4);
        let (mut state, mut hand, mut grid) = state_with(vec![298], vec![0; 3]);
        let mut exp = 5;
        let mut chance = 3;
        fire_round_start(
            &t, &mut state, 2_000_004, 12, Some(&mut pool), Some(&cards),
            &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
        )
        .unwrap();
        assert_eq!(hand, vec![298]);
        assert_eq!(exp, 5);
        let (mut state, mut hand, mut grid) = state_with(Vec::new(), vec![298]);
        let mut exp = 5;
        let mut chance = 3;
        fire_round_start(
            &t, &mut state, 2_000_004, 12, Some(&mut pool), Some(&cards),
            &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
        )
        .unwrap();
        assert!(hand.is_empty());
        assert_eq!(exp, 5);
    }
    {
        let run = |id: i64, hand0: Vec<i64>, mut grid: Vec<i64>| {
            let mut state = XianMoState {
                strategies: vec![XianMoSelection {
                    id: 1,
                    pendings: vec![id, 1, 2, 3],
                    selected: id,
                }],
                ..Default::default()
            };
            let mut pool = pool_season10();
            let mut hand = hand0;
            let mut life = 100;
            let mut extra = 0;
            let mut exp = 5;
            let mut chance = 3;
            let mut rng = crate::offers::OfferRng::new(1);
            let eff = t.strategy(id).unwrap().effect_round.unwrap();
            fire_round_start(
                &t, &mut state, 2_000_004, eff, Some(&mut pool), Some(&cards),
                &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
            )
            .unwrap();
            (hand, exp)
        };
        let (hand, exp) = run(7001, Vec::new(), vec![]);
        assert_eq!(hand, vec![1, 1]);
        assert_eq!(exp, 3);
        let (hand, exp) = run(3006, Vec::new(), vec![]);
        assert_eq!(hand, vec![350]);
        assert_eq!(exp, 4);
        let (hand, exp) = run(7001, vec![1], vec![1]);
        assert_eq!(hand, vec![1, 1, 1]);
        assert_eq!(exp, 3);
        let (hand, exp) = run(7033, vec![], vec![21]);
        assert_eq!(hand, vec![21]);
        assert_eq!(exp, 4);
        let (hand, exp) = run(16005, Vec::new(), vec![]);
        assert_eq!(hand, vec![2010013]);
        assert_eq!(exp, 4);
    }
    {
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
        let mut extra = 0;
        let mut exp = 5;
        let mut chance = 3;
        let mut rng = crate::offers::OfferRng::new(1);
        fire_round_start(
            &t, &mut state, 2_000_004, 12, Some(&mut pool), Some(&cards),
            &mut hand, &mut [], &mut life, &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
        )
        .unwrap();
        assert_eq!(hand, vec![422]);
        assert_eq!(exp, 4);
        assert_eq!(
            pool.entries.iter().map(|e| e.remaining).sum::<i64>() - before,
            4
        );
    }
}

#[test]
fn get_many_grants_once_per_realm_with_cost() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = XianMoState {
            npc_display: vec![(23, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![23001, 23002, 23003, 23],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 5;
        let out = apply_select(
            &t, &mut state, 1, 0, Some(&mut pool), Some(&cards),
            &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 3, None,
        )
        .unwrap();
        assert_eq!(out, XianMoSelectOutcome::Strategy { id: 23001 });
        assert_eq!(hand, vec![1000001, 1000026]);
        assert_eq!(exp, 3);
        assert_eq!(
            state.temp_arr_datas.get(&23001),
            Some(&vec![1000001, 1000026])
        );
        grant_realm_gated_cards(&t, &mut state, 3, Some(&cards), &mut hand, &mut exp)
            .unwrap();
        assert_eq!(hand, vec![1000001, 1000026]);
        assert_eq!(exp, 3);
        grant_realm_gated_cards(&t, &mut state, 4, Some(&cards), &mut hand, &mut exp)
            .unwrap();
        assert_eq!(hand, vec![1000001, 1000026, 1000040]);
        assert_eq!(exp, 2);
        grant_realm_gated_cards(&t, &mut state, 4, Some(&cards), &mut hand, &mut exp)
            .unwrap();
        assert_eq!(hand.len(), 3);
        assert_eq!(exp, 2);
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(23, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![23001, 23002, 23003, 23],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 5;
        assert!(matches!(
            apply_select(
                &t, &mut state, 1, 0, Some(&mut pool), None,
                &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 1, None,
            ),
            Err(crate::global_env::GlobalError::Unmodeled(_))
        ));
        assert_eq!(state.strategies[0].selected, 0);
        assert!(hand.is_empty());
        assert_eq!(exp, 5);
        let mut state = held_state(23001);
        let mut hand = vec![1000001];
        let mut exp = 5;
        assert!(matches!(
            grant_realm_gated_cards(&t, &mut state, 3, None, &mut hand, &mut exp),
            Err(crate::global_env::GlobalError::Unmodeled(_))
        ));
        assert_eq!(hand, vec![1000001]);
        assert_eq!(exp, 5);
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(23, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![23002, 23003, 23004],
                selected: 0,
            }],
            suan_ni: Some(XianMoSelection {
                id: 1,
                pendings: vec![23002, 23003, 23004],
                selected: 23,
            }),
            ..Default::default()
        };
        let mut pool = pool_season10();
        let mut hand = Vec::new();
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 5;
        let mut chance = 3;
        let mut rng = crate::offers::OfferRng::new(1);
        fire_round_start(
            &t, &mut state, 2_000_004, 2, Some(&mut pool), Some(&cards),
            &mut hand, &mut [], &mut life, &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
        )
        .unwrap();
        assert_eq!(state.strategies[0].selected, 23002);
        assert_eq!(hand, vec![1000010]);
        assert_eq!(exp, 4);
    }
}

#[test]
fn yuan_lu_2037_select_costs_and_r10_draws() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = XianMoState {
            npc_display: vec![(2, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![2037, 2011, 2013, 2],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 5;
        let out = apply_select(
            &t, &mut state, 1, 0, Some(&mut pool), Some(&cards),
            &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 1, None,
        )
        .unwrap();
        assert_eq!(out, XianMoSelectOutcome::Strategy { id: 2037 });
        assert_eq!(exp, 4);
        assert!(hand.is_empty());
        let mut rng = crate::offers::OfferRng::new(1);
        fire_round_start(
            &t, &mut state, 2_000_004, 10, Some(&mut pool), Some(&cards),
            &mut hand, &mut [], &mut life, &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
        )
        .unwrap();
        assert_eq!(hand.len(), 2);
        assert_eq!(chance, 6);
        assert_eq!(exp, 4);
        assert_eq!(state.counters.get(&2037), Some(&1));
        assert!(check_selectable(&t, t.strategy(2037).unwrap()).is_ok());
        assert!(check_selectable(&t, t.strategy(2011).unwrap()).is_ok());
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(2, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![2037, 2011, 2013],
                selected: 0,
            }],
            suan_ni: Some(XianMoSelection {
                id: 1,
                pendings: vec![2037, 2011, 2013],
                selected: 2,
            }),
            ..Default::default()
        };
        let mut pool = pool_season10();
        let mut hand = Vec::new();
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 5;
        let mut chance = 3;
        let mut rng = crate::offers::OfferRng::new(1);
        fire_round_start(
            &t, &mut state, 2_000_004, 2, Some(&mut pool), Some(&cards),
            &mut hand, &mut [], &mut life, &mut extra, &mut exp, &mut chance, 1, None, &mut rng,
        )
        .unwrap();
        assert_eq!(state.strategies[0].selected, 2037);
        assert_eq!(exp, 4);
    }
}

#[test]
fn fate_strategy_ming_allowlist_and_landing_chances() {
    let t = tables();
    let cards = card_table();
    for id in FATE_MODELED_IDS {
        assert!(
            check_selectable(&t, t.strategy(*id).unwrap()).is_ok(),
            "FATE_MODELED_IDS {id} must pass"
        );
    }
    assert!(
        FATE_UNMODELED_IDS.is_empty(),
        "FATE_UNMODELED_IDS must stay empty (21/21)"
    );
    assert_eq!(FATE_MODELED_IDS.len(), 21);
    assert!(
        check_selectable(&t, t.strategy(4012).unwrap()).is_ok(),
        "4012 must pass (modeled)"
    );
    {
        let mut state = XianMoState {
            npc_display: vec![(4, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![4041, 4003, 4005, 4],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let mut hand = Vec::new();
        let mut chance = 5;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        apply_select(
            &t, &mut state, 1, 0, Some(&mut pool), Some(&cards),
            &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 1, None,
        )
        .unwrap();
        assert_eq!(chance, 5);
        assert_eq!(state.strategies[0].selected, 4041);
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(4, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![4044, 4003, 4005, 4],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let mut hand = Vec::new();
        let mut chance = 5;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        apply_select(
            &t, &mut state, 1, 0, Some(&mut pool), Some(&cards),
            &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 1, None,
        )
        .unwrap();
        assert_eq!(chance, 8);
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(4, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![4041, 4003, 4005, 4],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let mut hand = Vec::new();
        let mut chance = 2;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        apply_select(
            &t, &mut state, 1, 0, Some(&mut pool), Some(&cards),
            &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 1, None,
        )
        .unwrap();
        assert_eq!(chance, 2);
    }
}

#[test]
fn multiadd_pool_adds_every_card_and_fails_closed_without_pool() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = XianMoState {
            npc_display: vec![(17, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![17061, 17062, 17063, 17],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let before: std::collections::HashMap<i64, i64> = pool
            .entries
            .iter()
            .map(|e| (crate::cards::base_id(e.card_id), e.remaining))
            .collect();
        let total_before: i64 = pool.entries.iter().map(|e| e.remaining).sum();
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        apply_select(
            &t, &mut state, 1, 0, Some(&mut pool), Some(&cards),
            &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 1, None,
        )
        .unwrap();
        let total_after: i64 = pool.entries.iter().map(|e| e.remaining).sum();
        assert_eq!(total_after - total_before, 24);
        let row = t.strategy(17061).unwrap();
        for &cid in &row.other_params {
            let base = crate::cards::base_id(cid);
            let after = pool
                .entries
                .iter()
                .find(|e| e.card_id == base || e.card_id == cid)
                .map(|e| e.remaining)
                .unwrap_or(0);
            let b = before.get(&base).copied().unwrap_or(0);
            assert_eq!(after - b, 8, "card {cid} pool bump");
        }
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(17, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![17062, 17061, 17063, 17],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let total_before: i64 = pool.entries.iter().map(|e| e.remaining).sum();
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        apply_select(
            &t, &mut state, 1, 0, Some(&mut pool), Some(&cards),
            &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 1, None,
        )
        .unwrap();
        let total_after: i64 = pool.entries.iter().map(|e| e.remaining).sum();
        assert_eq!(total_after - total_before, 16);
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(17, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![17061, 17062, 17063, 17],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        assert!(matches!(
            apply_select(
                &t, &mut state, 1, 0, None, Some(&cards),
                &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 1, None,
            ),
            Err(crate::global_env::GlobalError::Unmodeled(_))
        ));
        assert_eq!(state.strategies[0].selected, 0);
        assert!(hand.is_empty());
    }
    for id in [17061, 17062, 17063, 17067, 17068, 17071, 17079] {
        assert!(
            check_selectable(&t, t.strategy(id).unwrap()).is_ok(),
            "MultiAdd {id} must pass"
        );
    }
}

#[test]
fn daoyun_grant_and_offer_injection() {
    let t = tables();
    let cards = card_table();
    for (id, eff_r) in [(4019, 14), (4022, 13), (4032, 14)] {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![id, 4033, 4034, 4],
                selected: id,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let mut hand = Vec::new();
        let mut life = 100;
        let mut extra_hp = 0;
        let mut rng = crate::offers::OfferRng::new(1);
        let mut exp = 10;
        let mut chance = 3;
        let mut grid: Vec<i64> = vec![0; 3];
        fire_round_start(
            &t, &mut state, 2_000_004, eff_r, Some(&mut pool), Some(&cards),
            &mut hand, &mut grid, &mut life, &mut extra_hp, &mut exp, &mut chance, 1, None,
            &mut rng,
        )
        .unwrap();
        assert_eq!(hand, vec![46], "DaoYun {id} grant");
        assert_eq!(exp, 8, "DaoYun {id} exp cost");
        assert_eq!(state.counters.get(&id), Some(&1));
        fire_round_start(
            &t, &mut state, 2_000_004, eff_r, Some(&mut pool), Some(&cards),
            &mut hand, &mut grid, &mut life, &mut extra_hp, &mut exp, &mut chance, 1, None,
            &mut rng,
        )
        .unwrap();
        assert_eq!(hand, vec![46]);
        assert_eq!(exp, 8);
    }
    let mut cands = vec![27, 1, 2, 3];
    ensure_daoyun_candidates(&mut cands, &[4032], &t);
    assert_eq!(cands.len(), 4);
    assert!(cands.contains(&4000027));
    assert!(cands.contains(&4000060));
    assert_eq!(cands[0], 27);
    let mut cands = vec![27, 4000027, 4000060, 1];
    ensure_daoyun_candidates(&mut cands, &[4032], &t);
    assert_eq!(cands, vec![27, 4000027, 4000060, 1]);
    let mut overflow = vec![27, 1, 2, 3, 4];
    ensure_daoyun_candidates(&mut overflow, &[4019, 4020, 4021], &t);
    assert_eq!(overflow, vec![27, 1000035, 1000066, 1000040, 1000042]);
    let mut cands = vec![27, 1, 2, 3];
    ensure_daoyun_candidates(&mut cands, &[4003], &t);
    assert_eq!(cands, vec![27, 1, 2, 3]);
    for id in 4019..=4039 {
        assert!(
            check_selectable(&t, t.strategy(id).unwrap()).is_ok(),
            "DaoYun {id} must pass"
        );
    }
}

#[test]
fn mingtu_and_fate_talent_injection() {
    let t = tables();
    let root = crate::tables::fixed_config_dir();
    let offers = crate::offers::TalentPools::load(
        &root.join("CharacterConfig.json"),
        &root.join("SectTalentConfig.json"),
    )
    .unwrap();
    let counters = std::collections::BTreeMap::new();
    // 27001 = [66 (L2), 14 (L3), 7 (L4), 17 (L5)]: realm-matched even when L2 was skipped.
    let mut cands = vec![100, 101, 102, 103];
    ensure_talent_candidates(&mut cands, &[27001], &[], &t, &counters, 2, Some(&offers));
    assert_eq!(cands.len(), 4);
    assert!(cands.contains(&66));
    let mut cands = vec![100, 101, 102, 103];
    ensure_talent_candidates(&mut cands, &[27001], &[], &t, &counters, 3, Some(&offers));
    assert!(cands.contains(&14));
    assert!(!cands.contains(&66));
    // Partial MingTu 27006 = [191 (L2), 193 (L5)]: offers nothing at L3/L4, 193 at L5.
    let mut cands = vec![100, 101, 102, 103];
    ensure_talent_candidates(&mut cands, &[27006], &[], &t, &counters, 3, Some(&offers));
    assert_eq!(cands, vec![100, 101, 102, 103]);
    ensure_talent_candidates(&mut cands, &[27006], &[], &t, &counters, 5, Some(&offers));
    assert!(cands.contains(&193));
    // Sword-effect MingTu 27005 = [93..=96]: expands 95 into [10095, 20095, 30095] at L4.
    let mut cands = vec![100, 101, 102, 103];
    ensure_talent_candidates(&mut cands, &[27005], &[], &t, &counters, 4, Some(&offers));
    assert!(cands.contains(&10095) && cands.contains(&20095) && cands.contains(&30095));
    // Exhausted counter stops offering.
    let mut counters = std::collections::BTreeMap::new();
    counters.insert(27001, 2);
    let mut cands = vec![100, 101, 102, 103];
    ensure_talent_candidates(&mut cands, &[27001], &[], &t, &counters, 5, Some(&offers));
    assert_eq!(cands, vec![100, 101, 102, 103]);
    // FateStrategyMing 4003 (base 9): offers tiered (level_to-2)*10000 + 9 even after picking L2.
    let counters = std::collections::BTreeMap::new();
    let mut cands = vec![100, 101, 102, 103];
    ensure_talent_candidates(&mut cands, &[4003], &[], &t, &counters, 2, Some(&offers));
    assert!(cands.contains(&9));
    let mut cands = vec![100, 101, 102, 103];
    ensure_talent_candidates(&mut cands, &[4003], &[9], &t, &counters, 3, Some(&offers));
    assert!(cands.contains(&10009));
    let mut cands = vec![100, 101, 102, 103];
    ensure_talent_candidates(&mut cands, &[4003], &[9, 10009], &t, &counters, 5, Some(&offers));
    assert!(cands.contains(&30009));
    for id in 27001..=27024 {
        assert!(
            check_selectable(&t, t.strategy(id).unwrap()).is_ok(),
            "MingTu {id} must pass"
        );
    }
}

#[test]
fn mingtu_27005_landing_grants_card_19() {
    let t = tables();
    let cards = card_table();
    let mut state = XianMoState {
        npc_display: vec![(27, 1)],
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![27005, 27001, 27002, 27],
            selected: 0,
        }],
        ..Default::default()
    };
    let mut pool = pool_season10();
    let mut hand = Vec::new();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut exp = 0;
    apply_select(
        &t, &mut state, 1, 0, Some(&mut pool), Some(&cards),
        &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 1, None,
    )
    .unwrap();
    assert_eq!(hand, vec![19]);
}
