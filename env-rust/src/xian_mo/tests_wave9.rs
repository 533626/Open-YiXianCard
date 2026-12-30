//! Non-picker wave-9 tests: the 25 implemented strategies (7081
//! stays fail-closed: no explicit WuXing transform mapping / trigger
//! ambiguity). Covers Normal landings/round-starts, Active
//! prefers/transforms/removals, and refresh grants at the
//! `xian_mo` boundary (whole-match Replace/Refine/battle wiring is
//! covered in `global_env` wave-9 tests).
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

fn select_with(
    t: &XianMoTables,
    state: &mut XianMoState,
    round: u32,
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    hand: &mut Vec<i64>,
    chance: &mut i64,
    life: &mut i64,
    extra: &mut i64,
    exp: &mut i64,
) -> GlobalResult<XianMoSelectOutcome> {
    apply_select(
        t, state, round, 0, pool, cards, hand, &[], chance, life, extra, exp, 1, None,
    )
}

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
    level: i64,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<()> {
    apply_use(
        t, state, round, id, chance, life, extra, hand, exp, grid, pool, cards, None, level, 2,
        rng,
    )
}

fn fire_at(
    t: &XianMoTables,
    state: &mut XianMoState,
    round: u32,
    pool: Option<&mut crate::card_pool::CardPool>,
    cards: Option<&crate::cards::CardTable>,
    hand: &mut Vec<i64>,
    grid: &mut [i64],
    life: &mut i64,
    extra: &mut i64,
    exp: &mut i64,
    chance: &mut i64,
) {
    let mut rng = crate::offers::OfferRng::new(10_000 + round as u64);
    fire_round_start(
        t, state, 2_000_004, round, pool, cards, hand, grid, life, extra, exp, chance, 1, None,
        &mut rng,
    )
    .unwrap();
}

#[test]
fn wave9_select_pool_add_and_landing_grants() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![23085, 2001, 2002, 2],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = pool_season10();
        let total0 = pool.remaining_total();
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        select_with(&t, &mut state, 1, Some(&mut pool), Some(&cards), &mut hand, &mut chance, &mut life, &mut extra, &mut exp).unwrap();
        assert_eq!(pool.remaining_total(), total0 + 6);
        let mut state2 = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![23085, 2001, 2002, 2],
                selected: 0,
            }],
            ..Default::default()
        };
        assert!(matches!(
            select_with(&t, &mut state2, 1, None, Some(&cards), &mut hand, &mut chance, &mut life, &mut extra, &mut exp),
            Err(GlobalError::Unmodeled(_))
        ));
    }
    {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![7108, 2001, 2002, 2],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        select_with(&t, &mut state, 1, None, Some(&cards), &mut hand, &mut chance, &mut life, &mut extra, &mut exp).unwrap();
        assert_eq!(chance, 8);
    }
    for (id, expected) in [(4042, 5), (24011, 3), (25013, 5)] {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![id, 2001, 2002, 2],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        select_with(&t, &mut state, 1, None, Some(&cards), &mut hand, &mut chance, &mut life, &mut extra, &mut exp).unwrap();
        assert_eq!(state.refresh_talent_remaining, expected, "strategy {id}");
    }
    {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![4043, 2001, 2002, 2],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        select_with(&t, &mut state, 1, None, Some(&cards), &mut hand, &mut chance, &mut life, &mut extra, &mut exp).unwrap();
        assert_eq!(state.refresh_daoyun_remaining, 5);
    }
    {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![7044, 2001, 2002, 2],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 10;
        apply_select(&t, &mut state, 1, 0, None, Some(&cards), &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 5, None).unwrap();
        assert_eq!(hand, vec![216, 216]);
        assert_eq!(exp, 8);
        assert_eq!(state.temp_datas.get(&7044), Some(&1));
    }
    {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![7044, 2001, 2002, 2],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 10;
        apply_select(&t, &mut state, 1, 0, None, Some(&cards), &mut hand, &[], &mut chance, &mut life, &mut extra, &mut exp, 4, None).unwrap();
        assert!(hand.is_empty());
        assert_eq!(exp, 10);
    }
    for id in [23085, 23054, 23059, 23075, 23076, 23086, 7108, 7107, 7086, 7137, 23037, 23053, 7014, 4042, 24011, 25013, 4043] {
        assert!(check_selectable(&t, t.strategy(id).unwrap()).is_ok(), "strategy {id}");
    }
    assert!(check_selectable(&t, t.strategy(7081).unwrap()).is_ok());
}

#[test]
fn wave9_round_start_chance_bonuses() {
    let t = tables();
    {
        let mut state = held_state(23075);
        let mut hand = Vec::new();
        let mut grid: Vec<i64> = vec![];
        let mut life = 50;
        let mut extra = 0;
        let mut exp = 0;
        let mut chance = 0;
        fire_at(&t, &mut state, 2, None, None, &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance);
        assert_eq!(chance, 2);
        fire_at(&t, &mut state, 2, None, None, &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance);
        assert_eq!(chance, 2);
        let mut state2 = held_state(23075);
        let mut life2 = 51;
        let mut chance2 = 0;
        fire_at(&t, &mut state2, 2, None, None, &mut hand, &mut grid, &mut life2, &mut extra, &mut exp, &mut chance2);
        assert_eq!(chance2, 0);
    }
    {
        let mut state = held_state(23076);
        let mut hand = Vec::new();
        let mut grid: Vec<i64> = vec![];
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        let mut chance = 0;
        fire_at(&t, &mut state, 3, None, None, &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance);
        assert_eq!((chance, extra, exp), (4, 2, 2));
        fire_at(&t, &mut state, 4, None, None, &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance);
        assert_eq!((chance, extra, exp), (1, 0, 0));
    }
    {
        let cards = card_table();
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 3,
                pendings: vec![23076, 2001, 2002, 2],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        select_with(&t, &mut state, 3, None, Some(&cards), &mut hand, &mut chance, &mut life, &mut extra, &mut exp).unwrap();
        assert_eq!((chance, extra, exp), (7, 2, 2));
        let mut state2 = XianMoState {
            strategies: vec![XianMoSelection {
                id: 4,
                pendings: vec![23076, 2001, 2002, 2],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut chance2 = 3;
        let mut extra2 = 0;
        let mut exp2 = 0;
        select_with(&t, &mut state2, 4, None, Some(&cards), &mut hand, &mut chance2, &mut life, &mut extra2, &mut exp2).unwrap();
        assert_eq!((chance2, extra2, exp2), (3, 0, 0));
    }
    {
        let state = held_state(23037);
        assert_eq!(crate::xian_mo::effective_chance_cap(&state), i64::MAX);
        let mut state2 = held_state(23037);
        state2.talent18_used_round = 1;
        let mut hand = Vec::new();
        let mut grid: Vec<i64> = vec![];
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        let mut chance = 0;
        fire_at(&t, &mut state2, 2, None, None, &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance);
        assert_eq!(chance, 0);
        let mut state3 = held_state(23037);
        fire_at(&t, &mut state3, 2, None, None, &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance);
        assert_eq!(chance, 2);
    }
    {
        let mut state = held_state(24008);
        state.prefer_career_remaining = 6;
        state.prefer_career_round = 2;
        let mut hand = Vec::new();
        let mut grid: Vec<i64> = vec![];
        let mut life = 100;
        let mut extra = 0;
        let mut exp = 0;
        let mut chance = 0;
        fire_at(&t, &mut state, 3, None, None, &mut hand, &mut grid, &mut life, &mut extra, &mut exp, &mut chance);
        assert_eq!(state.prefer_career_remaining, 0);
    }
}

#[test]
fn wave9_active_prefers_transform_and_removals() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = held_state(24008);
        let mut chance = 0;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 2, 24008, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, Some(&cards), 1, &mut rng).unwrap();
        assert_eq!(chance, 3);
        assert_eq!(state.prefer_career_remaining, 6);
        assert_eq!(state.counters.get(&24008), Some(&1));
    }
    {
        let mut state = held_state(25012);
        let mut chance = 0;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 2, 25012, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, Some(&cards), 1, &mut rng).unwrap();
        assert_eq!(chance, 4);
        assert_eq!(state.prefer_realm_remaining, 3);
    }
    {
        let mut state = held_state(23057);
        let mut chance = 0;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![7000009, 0];
        let mut rng = crate::offers::OfferRng::new(1);
        assert!(matches!(
            use_with(&t, &mut state, 2, 23057, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, Some(&cards), 2, &mut rng),
            Err(GlobalError::IllegalAction(_))
        ));
        use_with(&t, &mut state, 2, 23057, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, Some(&cards), 3, &mut rng).unwrap();
        assert_eq!(grid[0], 7000069);
        let mut state2 = held_state(23057);
        let mut grid2: Vec<i64> = vec![1000007];
        let mut rng2 = crate::offers::OfferRng::new(1);
        assert!(matches!(
            use_with(&t, &mut state2, 2, 23057, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid2, None, Some(&cards), 3, &mut rng2),
            Err(GlobalError::IllegalAction(_))
        ));
    }
    {
        let mut state = held_state(26002);
        let mut chance = 0;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 2, 26002, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, Some(&cards), 1, &mut rng).unwrap();
        assert_eq!(state.refine_26002_round, 2);
        let mut grid2: Vec<i64> = vec![1000010, 1010010];
        assert!(crate::xian_mo::apply_26002_refine_upgrade(&cards, 1010010, &mut grid2));
        assert_eq!(grid2[0], 1010010);
        let mut grid3: Vec<i64> = vec![1000010];
        assert!(!crate::xian_mo::apply_26002_refine_upgrade(&cards, 1000010, &mut grid3));
    }
    {
        let mut state = held_state(26005);
        let mut chance = 0;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = vec![1000007, 8000002, 1000007];
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        let mut pool = pool_season10();
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 26005, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, Some(&mut pool), Some(&cards), 1, &mut rng).unwrap();
        assert_eq!(hand, vec![1000007, 8000002]);
        assert_eq!(state.temp_datas.get(&26005), Some(&1000007));
        let mut state2 = held_state(26005);
        let mut hand2: Vec<i64> = vec![];
        let mut rng2 = crate::offers::OfferRng::new(1);
        assert!(matches!(
            use_with(&t, &mut state2, 5, 26005, &mut chance, &mut life, &mut extra, &mut hand2, &mut exp, &mut grid, Some(&mut pool), Some(&cards), 1, &mut rng2),
            Err(GlobalError::IllegalAction(_))
        ));
        for id in [12, 46] {
            let mut jar = held_state(26005);
            let mut special = vec![id];
            let mut activate = |state: &mut XianMoState, round, hand: &mut Vec<i64>| {
                use_with(&t, state, round, 26005, &mut chance, &mut life, &mut extra, hand, &mut exp,
                    &mut grid, Some(&mut pool), Some(&cards), 1, &mut rng2)
            };
            activate(&mut jar, 3, &mut special).unwrap();
            assert_eq!(jar.counters[&26005], 3);
            assert_eq!(jar.temp_datas.get(&26005).copied().unwrap_or(0), 0);
            assert_eq!(special, [id]);
            assert!(activate(&mut jar, 4, &mut special).is_err());
            activate(&mut jar, 12, &mut special).unwrap();
            assert!(special.is_empty());
            assert_eq!(jar.temp_datas[&26005], id);
        }
    }
    {
        let mut state = held_state(7075);
        let mut chance = 0;
        let mut life = 100;
        let mut extra = 0;
        let hou = cards.names_by_id().into_iter().find_map(|(id, _)| {
            cards.get(id)
                .filter(|i| !i.no_upgrade && i.desc.contains("后招"))
                .map(|_| id)
        }).expect("a 后招 upgradeable card must exist");
        let mut hand: Vec<i64> = vec![1000007, hou];
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 7075, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, Some(&cards), 1, &mut rng).unwrap();
        assert_eq!(hand, vec![1000007]);
        assert_eq!(state.temp_datas.get(&7075), Some(&(hou + 10_000)));
        let mut state2 = held_state(7075);
        let mut hand2: Vec<i64> = vec![1000007];
        let mut rng2 = crate::offers::OfferRng::new(1);
        assert!(matches!(
            use_with(&t, &mut state2, 5, 7075, &mut chance, &mut life, &mut extra, &mut hand2, &mut exp, &mut grid, None, Some(&cards), 1, &mut rng2),
            Err(GlobalError::IllegalAction(_))
        ));
    }
    {
        let mut state = held_state(7044);
        let mut chance = 0;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = vec![216, 217, 1000007];
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        assert!(matches!(
            use_with(&t, &mut state, 10, 7044, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, Some(&cards), 5, &mut rng),
            Err(GlobalError::IllegalAction(_))
        ));
        use_with(&t, &mut state, 11, 7044, &mut chance, &mut life, &mut extra, &mut hand, &mut exp, &mut grid, None, Some(&cards), 5, &mut rng).unwrap();
        assert_eq!(hand, vec![217, 216, 1000007]);
        assert_eq!(state.counters.get(&7044), Some(&11));
    }
    {
        let mut hand: Vec<i64> = Vec::new();
        let mut grid: Vec<i64> = vec![];
        let mut extra = 0;
        let mut exp = 0;
        let mut chance = 0;
        fire_effect_round(t.strategy(23053).unwrap(), None, None, &mut hand, &mut grid, &mut extra, &mut exp, &mut chance, 1, None, 2).unwrap();
        fire_effect_round(t.strategy(7137).unwrap(), None, None, &mut hand, &mut grid, &mut extra, &mut exp, &mut chance, 1, None, 2).unwrap();
        assert!(hand.is_empty());
        assert_eq!(normal_effr_counter_value(t.strategy(23053).unwrap()), 1);
        assert_eq!(normal_effr_counter_value(t.strategy(7137).unwrap()), 0);
    }
    assert!(check_selectable(&t, t.strategy(16014).unwrap()).is_ok());
}
