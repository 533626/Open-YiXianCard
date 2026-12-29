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
fn jicard_pool_tick_and_star_preserving_swap() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = XianMoState {
            npc_display: vec![(17, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![17047, 17034, 17035, 17],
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
        assert_eq!(total_after - total_before, 8);
    }
    {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![17037, 17001, 17002, 17],
                selected: 17037,
            }],
            ..Default::default()
        };
        state.temp_datas.insert(17037, 0);
        let mut pool = pool_season10();
        let mut hand = Vec::new();
        let mut life = 100;
        let mut extra_hp = 0;
        let mut rng = crate::offers::OfferRng::new(1);
        let mut exp = 10;
        let mut chance = 3;
        fire_round_start(
            &t, &mut state, 2_000_004, 6, Some(&mut pool), Some(&cards),
            &mut hand, &mut [], &mut life, &mut extra_hp, &mut exp, &mut chance, 1, None,
            &mut rng,
        )
        .unwrap();
        assert_eq!(hand, vec![4000040]);
        assert_eq!(exp, 9);
        assert_eq!(state.temp_datas.get(&17037), Some(&1));
        let mut exp = 10;
        fire_round_start(
            &t, &mut state, 2_000_004, 6, Some(&mut pool), Some(&cards),
            &mut hand, &mut [], &mut life, &mut extra_hp, &mut exp, &mut chance, 1, None,
            &mut rng,
        )
        .unwrap();
        assert_eq!(hand, vec![4000040]);
        assert_eq!(exp, 10);
    }
    {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![17037, 17001, 17002, 17],
                selected: 17037,
            }],
            ..Default::default()
        };
        state.temp_datas.insert(17037, 0);
        let mut hand = vec![4000040, 4010040, 4000099, 999];
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let hand_before = hand.clone();
        assert!(matches!(
            apply_use(&t, &mut state, 11, 17037, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1)),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
        assert_eq!(hand, hand_before);
        apply_use(&t, &mut state, 12, 17037, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1))
            .unwrap();
        assert_eq!(hand, vec![4000099, 4010099, 4000040, 999]);
        apply_use(&t, &mut state, 12, 17037, &mut chance, &mut life, &mut extra, &mut hand, &mut 0, &mut [], None, None, None, 1, 2, &mut crate::offers::OfferRng::new(1))
            .unwrap();
        assert_eq!(hand, vec![4000040, 4010040, 4000099, 999]);
    }
}

#[test]
fn r10_upgrade_and_6018_r16_upgrade() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![8001, 8002, 8003, 8],
                selected: 8001,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let mut hand = vec![430, 431, 430];
        let mut grid: Vec<i64> = vec![430, 0, 431];
        let mut life = 100;
        let mut extra_hp = 0;
        let mut rng = crate::offers::OfferRng::new(1);
        let mut exp = 0;
        let mut chance = 3;
        fire_round_start(
            &t, &mut state, 2_000_004, 10, Some(&mut pool), Some(&cards),
            &mut hand, &mut grid, &mut life, &mut extra_hp, &mut exp, &mut chance, 1, None,
            &mut rng,
        )
        .unwrap();
        assert_eq!(hand, vec![10430, 431, 10430]);
        assert_eq!(grid, vec![10430, 0, 431]);
    }
    {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![6018, 1, 2, 3],
                selected: 6018,
            }],
            ..Default::default()
        };
        state.counters.insert(6018, 1);
        let mut pool = pool_season10();
        let mut hand = vec![1000057, 1];
        let mut grid: Vec<i64> = vec![1000057, 0];
        let mut life = 100;
        let mut extra_hp = 0;
        let mut rng = crate::offers::OfferRng::new(1);
        let mut exp = 0;
        let mut chance = 3;
        fire_round_start(
            &t, &mut state, 2_000_004, 16, Some(&mut pool), Some(&cards),
            &mut hand, &mut grid, &mut life, &mut extra_hp, &mut exp, &mut chance, 5, None,
            &mut rng,
        )
        .unwrap();
        assert_eq!(hand, vec![1010057, 1]);
        assert_eq!(grid, vec![1010057, 0]);
    }
}

/// Test-only `apply_use` wrapper: fills the seat-level context
/// (sect 2, matching the season-10 pool character 2000004).
#[allow(clippy::too_many_arguments)]
fn use_with(
    t: &XianMoTables,
    state: &mut XianMoState,
    round: u32,
    id: i64,
    chance: &mut i64,
    life: &mut i64,
    extra: &mut i64,
    hand: &mut Vec<i64>,
    exp: &mut i64,
    grid: &mut [i64],
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    career: Option<i64>,
    level: i64,
    rng: &mut crate::offers::OfferRng,
) -> crate::global_env::GlobalResult<()> {
    apply_use(
        t, state, round, id, chance, life, extra, hand, exp, grid,
        pool, cards, career, level, 2, rng,
    )
}

#[test]
fn dream_instant_grants_realm_copy_at_select() {
    let t = tables();
    let cards = card_table();
    for (level, want) in [(1, 1000078), (3, 1020078), (5, 1040078), (99, 1040078)] {
        let mut state = XianMoState {
            npc_display: vec![(20, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![20009, 20001, 20002, 20],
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
            &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, level, None,
        )
        .unwrap();
        assert_eq!(out, XianMoSelectOutcome::Strategy { id: 20009 });
        assert_eq!(hand, vec![want], "level {level}");
        assert_eq!(exp, 4, "dream select pays countParam exp");
    }
}

#[test]
fn dream_instant_all_available_rows_pass_select() {
    let t = tables();
    let cards = card_table();
    let dreams: Vec<i64> = t
        .strategies
        .iter()
        .filter(|r| r.is_available && is_dream_instant(&t, r.id))
        .map(|r| r.id)
        .collect();
    assert_eq!(dreams.len(), 50, "exactly the 50 available dream rows");
    for id in &dreams {
        assert!(
            check_selectable(&t, t.strategy(*id).unwrap()).is_ok(),
            "dream {id} must pass"
        );
    }
    assert!(is_dream_instant(&t, 20009));
    assert!(!is_dream_instant(&t, 23050));
    assert!(!is_dream_instant(&t, 8001));
    assert_eq!(
        dream_grant_card(t.strategy(20009).unwrap(), 2, Some(&cards)),
        1010078
    );
    assert_eq!(dream_base_id(1040067, 5), 1000067);
    assert_eq!(dream_base_id(10020078, 3), 10000078);
}

#[test]
fn dream_breakthrough_upgrade_helper() {
    let t = tables();
    let cards = card_table();
    let state = held_state(20001);
    let mut hand = vec![1000067, 430, 1020069];
    let mut grid: Vec<i64> = vec![1000078, 0, 1040067];
    upgrade_dream_cards_on_breakthrough(
        &t, &state, 3, Some(&cards), &mut hand, &mut grid,
    )
    .unwrap();
    assert_eq!(hand, vec![1020067, 430, 1020069]);
    assert_eq!(grid, vec![1020078, 0, 1040067]);
    let state = held_state(37001);
    upgrade_dream_cards_on_breakthrough(
        &t, &state, 4, Some(&cards), &mut hand, &mut grid,
    ).unwrap();
    assert_eq!(hand, vec![1030067, 430, 1030069]);
    assert_eq!(grid, vec![1030078, 0, 1040067]);
    let state = held_state(8001);
    let mut hand = vec![1000067];
    let mut grid: Vec<i64> = vec![];
    upgrade_dream_cards_on_breakthrough(
        &t, &state, 3, Some(&cards), &mut hand, &mut grid,
    )
    .unwrap();
    assert_eq!(hand, vec![1000067]);
    let state = held_state(20001);
    let mut hand = vec![1000067];
    let mut grid: Vec<i64> = vec![];
    assert!(matches!(
        upgrade_dream_cards_on_breakthrough(&t, &state, 3, None, &mut hand, &mut grid),
        Err(crate::global_env::GlobalError::Unmodeled(_))
    ));
    assert_eq!(hand, vec![1000067]);
}

#[test]
fn dream_suan_ni_grant_at_current_realm() {
    let t = tables();
    let cards = card_table();
    let mut state = XianMoState {
        npc_display: vec![(20, 1)],
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![20001, 20002, 20003],
            selected: 0,
        }],
        suan_ni: Some(XianMoSelection {
            id: 1,
            pendings: vec![20001, 20002, 20003],
            selected: 20,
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
        &mut hand, &mut [], &mut life, &mut extra, &mut exp, &mut chance, 2, None, &mut rng,
    )
    .unwrap();
    assert_eq!(state.strategies[0].selected, 20001);
    assert_eq!(hand, vec![1010067]);
    assert_eq!(exp, 4);
}

#[test]
fn use_18001_chance_and_24010_threshold() {
    let t = tables();
    {
        let mut state = held_state(18001);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 18001, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng).unwrap();
        assert_eq!((life, chance), (95, 8));
        use_with(&t, &mut state, 6, 18001, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng).unwrap();
        assert_eq!((life, chance), (85, 13));
        use_with(&t, &mut state, 7, 18001, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng).unwrap();
        assert_eq!((life, chance), (70, 18));
        assert!(matches!(
            use_with(&t, &mut state, 8, 18001, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
        assert_eq!((life, chance), (70, 18));
        let mut state = held_state(18001);
        state.counters.insert(18001, 2);
        let mut chance = 3;
        let mut life = 10;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        use_with(&t, &mut state, 9, 18001, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng).unwrap();
        assert_eq!(life, 1);
    }
    {
        let mut state = held_state(24010);
        let mut chance = 3;
        let mut life = 50;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 24010, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng).unwrap();
        assert_eq!((life, chance, extra), (50, 7, 4));
        assert_eq!(state.counters.get(&24010), Some(&1));
        let mut state = held_state(24010);
        let mut chance = 3;
        let mut life = 51;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        assert!(matches!(
            use_with(&t, &mut state, 5, 24010, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
        assert_eq!((life, chance, extra), (51, 3, 0));
        assert_eq!(state.counters.get(&24010), Some(&0));
    }
}

#[test]
fn use_18003_draw_and_2004_draw() {
    let t = tables();
    {
        let mut state = held_state(18003);
        let mut pool = pool_season10();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 18003, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, Some(&mut pool), None, None, 1, &mut rng).unwrap();
        assert_eq!(life, 94);
        assert_eq!(hand.len(), 1);
        use_with(&t, &mut state, 6, 18003, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, Some(&mut pool), None, None, 1, &mut rng).unwrap();
        assert_eq!(life, 83);
        assert_eq!(hand.len(), 2);
        use_with(&t, &mut state, 7, 18003, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, Some(&mut pool), None, None, 1, &mut rng).unwrap();
        assert_eq!(life, 67);
        assert_eq!(hand.len(), 3);
        let mut state = held_state(18003);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        assert!(matches!(
            use_with(&t, &mut state, 5, 18003, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng),
            Err(crate::global_env::GlobalError::Unmodeled(_))
        ));
        assert_eq!(life, 100);
        assert!(hand.is_empty());
        assert_eq!(state.counters.get(&18003), Some(&0));
    }
    {
        let mut state = held_state(2004);
        let mut pool = pool_season10();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 10;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 2004, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, Some(&mut pool), None, None, 1, &mut rng).unwrap();
        assert_eq!(exp, 7);
        assert_eq!(hand.len(), 3);
        use_with(&t, &mut state, 6, 2004, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, Some(&mut pool), None, None, 1, &mut rng).unwrap();
        assert_eq!(exp, 4);
        assert_eq!(hand.len(), 6);
        assert!(matches!(
            use_with(&t, &mut state, 7, 2004, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, Some(&mut pool), None, None, 1, &mut rng),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
    }
    {
        let mut state = held_state(2004);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 10;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        assert!(matches!(
            use_with(&t, &mut state, 5, 2004, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng),
            Err(crate::global_env::GlobalError::Unmodeled(_))
        ));
        assert_eq!(exp, 10);
        assert!(hand.is_empty());
    }
}

#[test]
fn use_18004_random_upgrade() {
    let t = tables();
    let cards = card_table();
    let mut state = held_state(18004);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand = vec![430, 999_999];
    let mut grid: Vec<i64> = vec![0, 431, 0];
    let mut exp = 0;
    let mut rng = crate::offers::OfferRng::new(7);
    use_with(&t, &mut state, 5, 18004, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, Some(&cards), None, 1, &mut rng).unwrap();
    assert_eq!(life, 95);
    let ups = hand.iter().filter(|&&c| c == 10430).count()
        + grid.iter().filter(|&&c| c == 10431).count();
    assert_eq!(ups, 1);
    assert!(hand.contains(&999_999));
    assert_eq!(state.counters.get(&18004), Some(&1));
    let mut state = held_state(18004);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand = vec![430];
    let mut grid: Vec<i64> = vec![];
    let mut exp = 0;
    assert!(matches!(
        use_with(&t, &mut state, 5, 18004, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng),
        Err(crate::global_env::GlobalError::Unmodeled(_))
    ));
    assert_eq!(life, 100);
    assert_eq!(hand, vec![430]);
    assert_eq!(state.counters.get(&18004), Some(&0));
}

#[test]
fn use_22001_refine_heal_set_and_expire() {
    let t = tables();
    let mut state = held_state(22001);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(&t, &mut state, 5, 22001, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng).unwrap();
    assert_eq!(life, 98);
    assert_eq!(state.refine_heal_remaining, 7);
    assert_eq!(state.refine_heal_round, 5);
    assert_eq!(state.counters.get(&22001), Some(&1));
    let cards = card_table();
    let mut pool = pool_season10();
    fire_round_start(&t, &mut state, 2_000_004, 5, Some(&mut pool), Some(&cards), &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance, 1, None, &mut rng).unwrap();
    assert_eq!(state.refine_heal_remaining, 7);
    fire_round_start(&t, &mut state, 2_000_004, 6, Some(&mut pool), Some(&cards), &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance, 1, None, &mut rng).unwrap();
    assert_eq!(state.refine_heal_remaining, 0);
    let mut state = held_state(22001);
    let mut chance = 3;
    let mut life = 1;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    use_with(&t, &mut state, 5, 22001, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng).unwrap();
    assert_eq!(life, 1);
    assert_eq!(t.refine_life_heal(22001), Some((7, 4)));
}

#[test]
fn use_15021_grid_upgrade_and_24009_pool_removal() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = held_state(15021);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![430, 431, 0];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 15021, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, Some(&cards), None, 1, &mut rng).unwrap();
        assert_eq!(grid, vec![10430, 431, 0]);
        assert_eq!(state.counters.get(&15021), Some(&1));
        let mut state = held_state(15021);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![0, 999_999, 0];
        assert!(matches!(
            use_with(&t, &mut state, 5, 15021, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, Some(&cards), None, 1, &mut rng),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
        assert_eq!(grid, vec![0, 999_999, 0]);
        assert_eq!(state.counters.get(&15021), Some(&0));
    }
    {
        let mut pool = pool_season10();
        let target = pool.entries[3].card_id;
        pool.entries[3].remaining = 6;
        let mut state = held_state(24009);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand = vec![430, target];
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 24009, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, Some(&mut pool), None, None, 1, &mut rng).unwrap();
        assert_eq!(pool.entries[3].remaining, 0);
        assert_eq!(state.counters.get(&24009), Some(&1));
        let mut state = held_state(24009);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        assert!(matches!(
            use_with(&t, &mut state, 5, 24009, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, Some(&mut pool), None, None, 1, &mut rng),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
    }
}

#[test]
fn use_2003_cooldown_framework() {
    let t = tables();
    let mut state = held_state(2003);
    state.counters.remove(&2003);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 5;
    let mut grid: Vec<i64> = vec![];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(&t, &mut state, 5, 2003, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng).unwrap();
    assert_eq!(exp, 6);
    assert_eq!(extra, -2);
    assert_eq!(state.counters.get(&2003), Some(&5));
    assert!(matches!(
        use_with(&t, &mut state, 10, 2003, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    assert_eq!((exp, extra, life), (6, -2, 100));
    use_with(&t, &mut state, 11, 2003, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng).unwrap();
    assert_eq!((exp, extra), (7, -4));
    assert_eq!(state.counters.get(&2003), Some(&11));
    let mut state = held_state(2003);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    use_with(&t, &mut state, 1, 2003, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, None, 1, &mut rng).unwrap();
    assert_eq!((exp, extra), (1, -2));
}

#[test]
fn use_15001_cooldown_career_draw() {
    let t = tables();
    let mut state = held_state(15001);
    state.counters.remove(&15001);
    let mut pool = pool_season10();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 5;
    let mut grid: Vec<i64> = vec![];
    let mut rng = crate::offers::OfferRng::new(3);
    use_with(&t, &mut state, 3, 15001, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, Some(&mut pool), None, Some(2), 1, &mut rng).unwrap();
    assert_eq!(exp, 4);
    assert_eq!(hand.len(), 1);
    assert_eq!(state.counters.get(&15001), Some(&3));
    assert!(matches!(
        use_with(&t, &mut state, 4, 15001, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, Some(&mut pool), None, Some(2), 1, &mut rng),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    assert_eq!(hand.len(), 1);
    assert_eq!(exp, 4);
    use_with(&t, &mut state, 5, 15001, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, Some(&mut pool), None, Some(2), 1, &mut rng).unwrap();
    assert_eq!(hand.len(), 2);
    assert_eq!(exp, 3);
    let mut state = held_state(15001);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 5;
    let mut grid: Vec<i64> = vec![];
    assert!(matches!(
        use_with(&t, &mut state, 5, 15001, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, None, Some(2), 1, &mut rng),
        Err(crate::global_env::GlobalError::Unmodeled(_))
    ));
    assert_eq!(exp, 5);
    assert!(hand.is_empty());
}

#[test]
fn normal_2014_24002_selectable_and_24002_select_grant() {
    let t = tables();
    let cards = card_table();
    for id in [2014, 24002, 2015] {
        assert!(
            check_selectable(&t, t.strategy(id).unwrap()).is_ok(),
            "check_selectable for {id} must pass"
        );
    }
    assert!(!UNMODELED_MATCH_EFFECT_STRATEGIES.contains(&2015));
    assert!(!UNMODELED_MATCH_EFFECT_STRATEGIES.contains(&7062));
    {
        let mut state = XianMoState {
            npc_display: vec![(24, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![24002, 24001, 24003, 24],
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
            &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 3, None,
        )
        .unwrap();
        assert_eq!(chance, 9);
        assert_eq!(state.temp_datas.get(&24002), Some(&1));
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(24, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![24002, 24001, 24003, 24],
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
            &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 2, None,
        )
        .unwrap();
        assert_eq!(chance, 3);
        assert_eq!(state.temp_datas.get(&24002), Some(&0));
    }
}

#[test]
fn npc40_holds_the_pick_until_an_explicit_activation() {
    // The R12 receipt used local config 27321790. NPC 40 has the same
    // count, category and effects in the fixed test tables (27235079).
    // Zero-use state persisted through R18. Inventory here is a test sentinel.
    let t = tables();
    let mut state = XianMoState {
        npc_display: vec![(40, 12)],
        strategies: vec![XianMoSelection {
            id: 12, pendings: vec![40008, 40010, 40001, 24], selected: 0,
        }],
        ..Default::default()
    };
    let (mut chance, mut life, mut hp, mut exp) = (3, 50, 0, 55);
    let mut hand = vec![4_000_006];
    let mut expected = state.clone();
    expected.strategies[0].selected = 40001;
    expected.counters.insert(40001, 0);
    expected.temp_datas.insert(40001, 0);
    apply_select(
        &t, &mut state, 12, 2, None, None, &mut hand, &[], &mut chance, &mut life,
        &mut hp, &mut exp, 5, Some(6),
    ).unwrap();
    assert_eq!(state, expected);
    assert_eq!(fixture_strategies(&state).unwrap().0, vec![40001]);
    let cards = card_table();
    let mut rng = crate::offers::OfferRng::new(1);
    for id in 40001..=40020 {
        let row = t.strategy(id).unwrap();
        assert_eq!((row.npc, row.category.as_str(), row.count_param), (40, "ActiveCountable", Some(1)));
        assert!(!row.is_battle_effect && row.effect_round.is_none());
        check_selectable(&t, row).unwrap();
        let mut held = held_state(id);
        let prev = held.clone();
        // Without attached card table/pool, active use still fails closed atomically.
        let result = apply_use(
            &t, &mut held, 12, id, &mut chance, &mut life, &mut hp, &mut hand,
            &mut exp, &mut [], None, None, Some(6), 5, row.sect.unwrap_or(1), &mut rng,
        );
        assert!(matches!(result, Err(crate::global_env::GlobalError::Unmodeled(_))));
        assert_eq!(held, prev);
        // With attached pool + cards, active use opens a 4-card (2 special + 2 normal) picker.
        let mut pool = pool_season10();
        apply_use(
            &t, &mut held, 12, id, &mut chance, &mut life, &mut hp, &mut hand,
            &mut exp, &mut [], Some(&mut pool), Some(&cards), Some(6), 5, row.sect.unwrap_or(1), &mut rng,
        ).unwrap();
        let pick = held.pending_card_pick.as_ref().expect("npc40 opens card pick");
        assert_eq!(pick.strategy_id, id);
        assert_eq!(pick.candidates.len(), 4, "npc40 {id} offers 2 special + 2 normal");
        assert_eq!(pick.choices().nth(4), Some(481));
        assert_eq!(held.counters.get(&id), Some(&1));
        held.temp_arr_datas.insert(id, vec![pick.candidates[0]]);
        assert!(fixture_strategies(&held).is_ok());
    }
    assert_eq!((chance, life, hp, exp, hand), (3, 50, 0, 55, vec![4_000_006]));
}
