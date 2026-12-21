//! New-batch tests (part 2) for the `xianmo-active-normal-economy-batch`
//! (economy / upgrade / pool ActiveCountable rows and Normal match
//! effects, continued from `tests_batch.rs`). Split to respect the
//! 1600-line file-health budget.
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
        t, state, round, id, chance, life, extra, hand, exp, grid, pool, cards, career, level, 2,
        rng,
    )
}

fn entry(
    name: &str,
    card_id: i64,
    sect: Option<i64>,
    career: Option<i64>,
    min_realm: i64,
    remaining: i64,
) -> crate::card_pool::PoolEntry {
    crate::card_pool::PoolEntry {
        name: name.to_string(),
        card_id,
        sect,
        career,
        min_realm,
        remaining,
        owner: None,
    }
}

#[test]
fn use_24005_draw() {
    let t = tables();
    let mut state = held_state(24005);
    let mut pool = pool_season10();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(
        &t,
        &mut state,
        5,
        24005,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        Some(&mut pool),
        None,
        None,
        2,
        &mut rng,
    )
    .unwrap();
    assert_eq!(hand.len(), 1);
    let e = pool.entries.iter().find(|e| e.card_id == hand[0]).unwrap();
    assert_eq!(e.sect, Some(2));
    assert_eq!(state.counters.get(&24005), Some(&1));
}

#[test]
fn use_24007_pool_add() {
    let t = tables();
    let cards = card_table();
    let mut state = held_state(24007);
    let mut pool = pool_season10();
    let total0 = pool.remaining_total();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![1000007, 0];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(
        &t,
        &mut state,
        5,
        24007,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        Some(&mut pool),
        Some(&cards),
        None,
        1,
        &mut rng,
    )
    .unwrap();
    assert_eq!(chance, 6);
    assert_eq!(pool.remaining_total() - total0, 6);
    assert_eq!(state.counters.get(&24007), Some(&1));
    let mut state = held_state(24007);
    let mut pool = pool_season10();
    let total0 = pool.remaining_total();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![430, 0];
    use_with(
        &t,
        &mut state,
        5,
        24007,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        Some(&mut pool),
        Some(&cards),
        None,
        1,
        &mut rng,
    )
    .unwrap();
    assert_eq!(chance, 6);
    assert_eq!(pool.remaining_total(), total0);
    let mut state = held_state(24007);
    let mut pool = pool_season10();
    let total0 = pool.remaining_total();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    use_with(
        &t,
        &mut state,
        5,
        24007,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        Some(&mut pool),
        Some(&cards),
        None,
        1,
        &mut rng,
    )
    .unwrap();
    assert_eq!(chance, 6);
    assert_eq!(pool.remaining_total(), total0);
    let mut state = held_state(24007);
    let mut pool = pool_season10();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![1000007];
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            24007,
            &mut chance,
            &mut life,
            &mut extra,
            &mut hand,
            &mut exp,
            &mut grid,
            Some(&mut pool),
            None,
            None,
            1,
            &mut rng
        ),
        Err(crate::global_env::GlobalError::Unmodeled(_))
    ));
    assert_eq!(chance, 3);
}

#[test]
fn use_24012_jindan_gate_upgrade_fallback() {
    let t = tables();
    let cards = card_table();
    let mut rng = crate::offers::OfferRng::new(1);
    let mut state = held_state(24012);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = vec![151];
    let mut exp = 10;
    let mut grid: Vec<i64> = vec![];
    use_with(
        &t,
        &mut state,
        5,
        24012,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        None,
        Some(&cards),
        None,
        3,
        &mut rng,
    )
    .unwrap();
    assert_eq!(hand, vec![10151]);
    assert_eq!(exp, 10);
    assert_eq!(state.counters.get(&24012), Some(&1));
    let mut state = held_state(24012);
    let mut pool = pool_season10();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = vec![1000007];
    let mut exp = 10;
    let mut grid: Vec<i64> = vec![];
    use_with(
        &t,
        &mut state,
        5,
        24012,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        Some(&mut pool),
        Some(&cards),
        None,
        3,
        &mut rng,
    )
    .unwrap();
    assert_eq!(exp, 7);
    assert_eq!(hand.len(), 4);
    for &c in &hand[1..] {
        let e = pool.entries.iter().find(|e| e.card_id == c).unwrap();
        assert_eq!(e.min_realm, 3, "drawn Jindan card {c}");
    }
    assert_eq!(state.counters.get(&24012), Some(&1));
    let mut state = held_state(24012);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = vec![1000007];
    let mut exp = 10;
    let mut grid: Vec<i64> = vec![];
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            24012,
            &mut chance,
            &mut life,
            &mut extra,
            &mut hand,
            &mut exp,
            &mut grid,
            None,
            Some(&cards),
            None,
            3,
            &mut rng
        ),
        Err(crate::global_env::GlobalError::Unmodeled(_))
    ));
    assert_eq!(exp, 10);
    assert_eq!(state.counters.get(&24012), Some(&0));
    let mut state = held_state(24012);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = vec![151];
    let mut exp = 10;
    let mut grid: Vec<i64> = vec![];
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            24012,
            &mut chance,
            &mut life,
            &mut extra,
            &mut hand,
            &mut exp,
            &mut grid,
            None,
            Some(&cards),
            None,
            2,
            &mut rng
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    assert_eq!(hand, vec![151]);
    assert_eq!(exp, 10);
}

#[test]
fn use_25004_first_lv1_grid() {
    let t = tables();
    let cards = card_table();
    let mut state = held_state(25004);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![430, 431, 0];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(
        &t,
        &mut state,
        5,
        25004,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        None,
        Some(&cards),
        None,
        1,
        &mut rng,
    )
    .unwrap();
    assert_eq!(grid, vec![10430, 431, 0]);
    assert_eq!(state.counters.get(&25004), Some(&1));
    let mut state = held_state(25004);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![0, 999_999, 0];
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            25004,
            &mut chance,
            &mut life,
            &mut extra,
            &mut hand,
            &mut exp,
            &mut grid,
            None,
            Some(&cards),
            None,
            1,
            &mut rng
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
}

#[test]
fn use_25009_remove_rightmost() {
    let t = tables();
    let mut state = held_state(25009);
    let mut pool = pool_season10();
    let before = pool
        .entries
        .iter()
        .find(|e| e.card_id == 1000007)
        .map(|e| e.remaining);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = vec![430, 1000007];
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(
        &t,
        &mut state,
        5,
        25009,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        Some(&mut pool),
        None,
        None,
        1,
        &mut rng,
    )
    .unwrap();
    if let Some(b) = before {
        assert_eq!(
            pool.entries
                .iter()
                .find(|e| e.card_id == 1000007)
                .unwrap()
                .remaining,
            0
        );
        let _ = b;
    }
    assert_eq!(state.counters.get(&25009), Some(&1));
    let mut state = held_state(25009);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = vec![];
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            25009,
            &mut chance,
            &mut life,
            &mut extra,
            &mut hand,
            &mut exp,
            &mut grid,
            Some(&mut pool),
            None,
            None,
            1,
            &mut rng
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
}

#[test]
fn use_25010_life_gate() {
    let t = tables();
    let mut rng = crate::offers::OfferRng::new(1);
    let mut state = held_state(25010);
    let mut chance = 3;
    let mut life = 51;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            25010,
            &mut chance,
            &mut life,
            &mut extra,
            &mut hand,
            &mut exp,
            &mut grid,
            None,
            None,
            None,
            1,
            &mut rng
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    assert_eq!(chance, 3);
    assert_eq!(extra, 0);
    assert_eq!(state.counters.get(&25010), Some(&0));
    let mut state = held_state(25010);
    let mut chance = 3;
    let mut life = 50;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    use_with(
        &t,
        &mut state,
        5,
        25010,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        None,
        None,
        None,
        1,
        &mut rng,
    )
    .unwrap();
    assert_eq!(chance, 9);
    assert_eq!(extra, 6);
    assert_eq!(state.counters.get(&25010), Some(&1));
}

#[test]
fn use_25014_grid01_pool_adds() {
    let t = tables();
    let cards = card_table();
    let mut rng = crate::offers::OfferRng::new(1);
    let mut state = held_state(25014);
    let mut pool = pool_season10();
    let total0 = pool.remaining_total();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![1000007, 430, 1000007];
    use_with(
        &t,
        &mut state,
        5,
        25014,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        Some(&mut pool),
        Some(&cards),
        None,
        1,
        &mut rng,
    )
    .unwrap();
    assert_eq!(chance, 7);
    assert_eq!(pool.remaining_total() - total0, 4);
    assert_eq!(state.counters.get(&25014), Some(&1));
    let mut state = held_state(25014);
    let mut pool = pool_season10();
    let total0 = pool.remaining_total();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![1000007, 1000007];
    use_with(
        &t,
        &mut state,
        5,
        25014,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        Some(&mut pool),
        Some(&cards),
        None,
        1,
        &mut rng,
    )
    .unwrap();
    assert_eq!(chance, 7);
    assert_eq!(pool.remaining_total() - total0, 8);
    let mut state = held_state(25014);
    let mut pool = pool_season10();
    let total0 = pool.remaining_total();
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![430, 430];
    use_with(
        &t,
        &mut state,
        5,
        25014,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        Some(&mut pool),
        Some(&cards),
        None,
        1,
        &mut rng,
    )
    .unwrap();
    assert_eq!(chance, 7);
    assert_eq!(pool.remaining_total(), total0);
}

#[test]
fn normal_landings_2015_2009_2010_16002() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = XianMoState {
            npc_display: vec![(2, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![2015, 2001, 2002, 2],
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
            1,
            None,
        );
        assert_eq!(out, Ok(XianMoSelectOutcome::Strategy { id: 2015 }));
        assert_eq!(extra, 0);
        assert_eq!(state.chance_cap_delta, 0);
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(2, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![2009, 2001, 2002, 2],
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
            1,
            None,
        )
        .unwrap();
        assert_eq!(state.chance_cap_delta, -12);
        assert_eq!(chance, 3);
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(2, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![2010, 2001, 2002, 2],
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
            1,
            None,
        )
        .unwrap();
        assert_eq!(state.chance_cap_delta, 10);
        assert_eq!(chance, 3);
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(16, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![16002, 2001, 2002, 2],
                selected: 0,
            }],
            ..Default::default()
        };
        let mut pool = crate::card_pool::CardPool::from_entries(
            vec![
                entry("other_huashen", 101, None, Some(1), 5, 8),
                entry("own_huashen", 102, None, Some(4), 5, 8),
                entry("other_yuanying", 103, None, Some(2), 4, 8),
                entry("sect_huashen", 104, Some(2), None, 5, 8),
            ],
            7,
        );
        let mut hand = Vec::new();
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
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
            &mut extra,
            &mut exp,
            5,
            Some(4),
        )
        .unwrap();
        assert_eq!(chance, 13);
        assert_eq!(state.chance_cap_delta, 10);
        let by_card = |id: i64| {
            pool.entries
                .iter()
                .find(|e| e.card_id == id)
                .unwrap()
                .remaining
        };
        assert_eq!(by_card(101), 12);
        assert_eq!(by_card(102), 8);
        assert_eq!(by_card(103), 8);
        assert_eq!(by_card(104), 8);
        let initial = pool.remaining_for_seat(2, Some(4));
        assert_eq!(initial.get(&101), Some(&4));
        assert_eq!(initial.get(&102), Some(&8));
        assert_eq!(initial.get(&103), None);
        assert_eq!(pool.draw_natural_career(4, 4), None);
        // Future copies cannot be thinned before Incarnation.
        pool.delete_by_card_id(102, 8);
        assert_eq!(pool.entries[1].remaining, 8);
        pool.unlock(2, Some(4), 5);
        pool.delete_by_card_id(102, 8);
        pool.delete_by_card_id(104, 8);
        assert_eq!(pool.draw(None, Some(4), 5), None);
        pool.exclude_realm = Some(5);
        assert_eq!(pool.draw_any(2, Some(4), 5), None);
        pool.exclude_realm = None;
        assert_eq!(pool.draw_any(2, Some(4), 5), Some(101));
        assert_eq!(pool.draw_natural_career(4, 5), Some(101));
        pool.delete_by_card_id(101, 2);
        assert_eq!(pool.draw_any(2, Some(4), 5), None);
        assert_eq!(pool.remaining_for_seat(2, Some(4))[&101], 0);
        assert_eq!(pool.entries[0].remaining, 8);
        pool.delete_by_card_id(101, 2);
        assert_eq!(pool.entries[0].remaining, 8);
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(16, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![16002, 2001, 2002, 2],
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
                &t,
                &mut state,
                1,
                0,
                None,
                Some(&cards),
                &mut hand, &[],
                &mut chance,
                &mut life,
                &mut extra,
                &mut exp,
                5,
                Some(4),
            ),
            Err(crate::global_env::GlobalError::Unmodeled(_))
        ));
        assert_eq!(state.strategies[0].selected, 0);
        assert_eq!(chance, 3);
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(2, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![2008, 2001, 2002, 2],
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
            1,
            None,
        )
        .unwrap();
        assert_eq!(extra, 0);
        assert_eq!(state.chance_cap_delta, 0);
        assert_eq!(state.next_breakthrough_reduction, 0);
        assert_eq!(state.strategies[0].selected, 2008);
    }
}

#[test]
fn normal_realm_gate_at_select() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = XianMoState {
            npc_display: vec![(24, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![24003, 2001, 2002, 2],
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
            3,
            None,
        )
        .unwrap();
        assert_eq!(extra, 6);
        assert_eq!(state.temp_datas.get(&24003), Some(&0));
        assert!(state.realm_grants.contains(&24003));
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(24, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![24003, 2001, 2002, 2],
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
            2,
            None,
        )
        .unwrap();
        assert_eq!(extra, 0);
        assert_eq!(state.temp_datas.get(&24003), Some(&0));
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(25, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![25005, 2001, 2002, 2],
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
            3,
            None,
        )
        .unwrap();
        assert_eq!(chance, 12);
        assert_eq!(state.chance_cap_delta, 9);
        assert_eq!(state.temp_datas.get(&25005), Some(&0));
        assert!(state.realm_grants.contains(&25005));
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(25, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![25006, 2001, 2002, 2],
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
            4,
            None,
        )
        .unwrap();
        assert_eq!(extra, 10);
        assert_eq!(state.temp_datas.get(&25006), Some(&0));
        assert!(state.realm_grants.contains(&25006));
    }
    {
        let mut state = XianMoState {
            npc_display: vec![(25, 1)],
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![25011, 2001, 2002, 2],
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
            5,
            None,
        )
        .unwrap();
        assert_eq!(chance, 6);
        assert_eq!(state.temp_datas.get(&25011), Some(&0));
        assert!(state.realm_grants.contains(&25011));
    }
}

#[test]
fn new_batch_selectable_matrix() {
    let t = tables();
    for id in [
        22002, 22003, 2002, 2012, 2016, 2036, 7062, 7070, 15014, 15020, 15025, 15026, 16013, 16018,
        16021, 16025, 23067, 24001, 24005, 24007, 24012, 25004, 25007, 25009, 25010, 25014,
    ]
    .into_iter()
    .chain([2008, 2009, 2010, 2015, 24003, 25005, 25006, 25011, 16002])
    {
        assert!(
            check_selectable(&t, t.strategy(id).unwrap()).is_ok(),
            "check_selectable for {id} must pass"
        );
    }
}
