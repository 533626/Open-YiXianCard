//! New-batch tests for the `xianmo-active-normal-economy-batch`
//! (refine hooks, economy / upgrade / pool ActiveCountable rows and
//! Normal match effects). Split from `tests_use.rs` to respect the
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
fn use_22002_cap_and_refine_chance_set_expire() {
    let t = tables();
    assert_eq!(
        t.refine_bonus(22002),
        Some(RefineBonus {
            refines: 7,
            amount: 2,
            kind: RefineBonusKind::Chance
        })
    );
    assert_eq!(
        t.refine_bonus(22001),
        Some(RefineBonus {
            refines: 7,
            amount: 4,
            kind: RefineBonusKind::Life
        })
    );
    let mut state = held_state(22002);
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
        22002,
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
    assert_eq!(life, 98);
    assert_eq!(state.chance_cap_delta, 10);
    assert_eq!(state.refine_chance_remaining, 7);
    assert_eq!(state.refine_chance_round, 5);
    assert_eq!(state.counters.get(&22002), Some(&1));
    let cards = card_table();
    let mut pool = pool_season10();
    fire_round_start(
        &t,
        &mut state,
        2_000_004,
        5,
        Some(&mut pool),
        Some(&cards),
        &mut hand,
        &mut grid,
        &mut life,
        &mut extra,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(state.refine_chance_remaining, 7);
    fire_round_start(
        &t,
        &mut state,
        2_000_004,
        6,
        Some(&mut pool),
        Some(&cards),
        &mut hand,
        &mut grid,
        &mut life,
        &mut extra,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(state.refine_chance_remaining, 0);
    let mut state = held_state(22002);
    let mut chance = 3;
    let mut life = 1;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    use_with(
        &t,
        &mut state,
        5,
        22002,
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
    assert_eq!(life, 1);
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            22002,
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
}

#[test]
fn use_22003_refine_maxhp_set_expire() {
    let t = tables();
    assert_eq!(
        t.refine_bonus(22003),
        Some(RefineBonus {
            refines: 7,
            amount: 2,
            kind: RefineBonusKind::MaxHp
        })
    );
    let mut state = held_state(22003);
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
        22003,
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
    assert_eq!(life, 95);
    assert_eq!(state.chance_cap_delta, 0);
    assert_eq!(state.refine_maxhp_remaining, 7);
    assert_eq!(state.refine_maxhp_round, 5);
    assert_eq!(state.counters.get(&22003), Some(&1));
    let cards = card_table();
    let mut pool = pool_season10();
    fire_round_start(
        &t,
        &mut state,
        2_000_004,
        6,
        Some(&mut pool),
        Some(&cards),
        &mut hand,
        &mut grid,
        &mut life,
        &mut extra,
        &mut exp,
        &mut chance,
        1,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(state.refine_maxhp_remaining, 0);
    let mut state = held_state(22003);
    let mut chance = 3;
    let mut life = 3;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    use_with(
        &t,
        &mut state,
        5,
        22003,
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
    assert_eq!(life, 1);
}

#[test]
fn use_2002_chance_and_sect_draw() {
    let t = tables();
    let mut state = held_state(2002);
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
        2002,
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
    assert_eq!(chance, 4);
    assert_eq!(hand.len(), 1);
    let e = pool.entries.iter().find(|e| e.card_id == hand[0]).unwrap();
    assert_eq!(e.sect, Some(2));
    assert_eq!(e.min_realm, 2);
    assert_eq!(state.counters.get(&2002), Some(&1));
    let mut state = held_state(2002);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            2002,
            &mut chance,
            &mut life,
            &mut extra,
            &mut hand,
            &mut exp,
            &mut grid,
            None,
            None,
            None,
            2,
            &mut rng
        ),
        Err(crate::global_env::GlobalError::Unmodeled(_))
    ));
    assert_eq!(chance, 3);
    assert!(hand.is_empty());
    assert_eq!(state.counters.get(&2002), Some(&0));
}

#[test]
fn use_2012_pending_reduction() {
    let t = tables();
    let mut state = held_state(2012);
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
        2012,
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
    assert_eq!(state.next_breakthrough_reduction, 5);
    assert_eq!(state.counters.get(&2012), Some(&1));
    assert_eq!(exp, 0);
    assert_eq!(life, 100);
}

#[test]
fn use_2016_current_realm_pool_bump() {
    let t = tables();
    let mut state = held_state(2016);
    let mut pool = crate::card_pool::CardPool::from_entries(
        vec![
            entry("a", 101, Some(2), None, 1, 8),
            entry("b", 102, Some(2), None, 2, 8),
            entry("c", 103, Some(2), None, 3, 8),
            entry("d", 104, None, Some(4), 2, 8),
        ],
        7,
    );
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
        2016,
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
    let by_card = |id: i64| {
        pool.entries
            .iter()
            .find(|e| e.card_id == id)
            .unwrap()
            .remaining
    };
    assert_eq!(by_card(101), 8);
    assert_eq!(by_card(102), 12);
    assert_eq!(by_card(103), 8);
    assert_eq!(by_card(104), 12);
    assert_eq!(chance, 6);
    assert_eq!(state.counters.get(&2016), Some(&1));
    let mut state = held_state(2016);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            2016,
            &mut chance,
            &mut life,
            &mut extra,
            &mut hand,
            &mut exp,
            &mut grid,
            None,
            None,
            None,
            2,
            &mut rng
        ),
        Err(crate::global_env::GlobalError::Unmodeled(_))
    ));
}

#[test]
fn use_2036_random_lanqi_normal_upgrade() {
    let t = tables();
    let cards = card_table();
    let mut state = held_state(2036);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = vec![430, 1000007];
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![1_010_007];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(
        &t,
        &mut state,
        5,
        2036,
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
    assert_eq!(hand, vec![430, 1000007]);
    assert_eq!(grid, vec![1_020_007]);
    assert_eq!(state.counters.get(&2036), Some(&1));
    let mut state = held_state(2036);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = vec![430];
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![0];
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            2036,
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
    assert_eq!(state.counters.get(&2036), Some(&0));
    let mut state = held_state(2036);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = vec![1000007];
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            2036,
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
        Err(crate::global_env::GlobalError::Unmodeled(_))
    ));
    assert_eq!(hand, vec![1000007]);
}

#[test]
fn use_7062_halve_and_purge() {
    let t = tables();
    let mut state = held_state(7062);
    let mut pool = crate::card_pool::CardPool::from_entries(
        vec![
            entry("a", 101, Some(2), None, 1, 8),
            entry("b", 102, Some(2), None, 2, 8),
            entry("c", 103, Some(2), None, 2, 5),
            entry("d", 104, None, Some(4), 3, 8),
        ],
        7,
    );
    let mut chance = 7;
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
        7062,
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
    assert_eq!(chance, 3);
    let by_card = |id: i64| {
        pool.entries
            .iter()
            .find(|e| e.card_id == id)
            .unwrap()
            .remaining
    };
    assert_eq!(by_card(101), 8);
    assert_eq!(by_card(102), 0);
    assert_eq!(by_card(103), 0);
    assert_eq!(by_card(104), 8);
    assert_eq!(state.counters.get(&7062), Some(&1));
    let mut state = held_state(7062);
    let mut chance = 0;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    use_with(
        &t,
        &mut state,
        5,
        7062,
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
    assert_eq!(chance, 0);
}

#[test]
fn use_7070_grants() {
    let t = tables();
    let mut state = held_state(7070);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 10;
    let mut grid: Vec<i64> = vec![];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(
        &t,
        &mut state,
        5,
        7070,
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
    assert_eq!(exp, 7);
    assert_eq!(hand, vec![33, 34, 35]);
    assert_eq!(state.counters.get(&7070), Some(&1));
}

#[test]
fn use_15014_25007_prefer_yuanying() {
    let t = tables();
    for id in [15014, 25007] {
        let mut state = held_state(id);
        let mut pool = crate::card_pool::CardPool::from_entries(
            vec![
                entry("low", 101, Some(2), None, 1, 8),
                entry("high", 102, Some(2), None, 5, 8),
            ],
            7,
        );
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 10;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(
            &t,
            &mut state,
            5,
            id,
            &mut chance,
            &mut life,
            &mut extra,
            &mut hand,
            &mut exp,
            &mut grid,
            Some(&mut pool),
            None,
            None,
            5,
            &mut rng,
        )
        .unwrap();
        assert_eq!(exp, 9);
        assert_eq!(chance, 4);
        assert_eq!(hand, vec![102]);
        assert_eq!(pool.entries[1].remaining, 7);
        assert_eq!(state.counters.get(&id), Some(&1));
    }
    let mut state = held_state(15014);
    let mut pool =
        crate::card_pool::CardPool::from_entries(vec![entry("low", 101, Some(2), None, 1, 8)], 7);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 10;
    let mut grid: Vec<i64> = vec![];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(
        &t,
        &mut state,
        5,
        15014,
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
    assert_eq!(hand, vec![101]);
}

#[test]
fn use_15020_realm_upgrade() {
    let t = tables();
    let cards = card_table();
    let mut state = held_state(15020);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = vec![49];
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![47];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(
        &t,
        &mut state,
        5,
        15020,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        None,
        Some(&cards),
        None,
        4,
        &mut rng,
    )
    .unwrap();
    let upgraded = (hand[0] == 10049) as usize + (grid[0] == 10047) as usize;
    assert_eq!(upgraded, 1);
    assert_eq!(state.counters.get(&15020), Some(&1));
    let mut state = held_state(15020);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = vec![1000007];
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![0];
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            15020,
            &mut chance,
            &mut life,
            &mut extra,
            &mut hand,
            &mut exp,
            &mut grid,
            None,
            Some(&cards),
            None,
            4,
            &mut rng
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    assert_eq!(state.counters.get(&15020), Some(&0));
}

#[test]
fn use_15025_and_15026_round_grants() {
    let t = tables();
    let mut rng = crate::offers::OfferRng::new(1);
    let mut state = held_state(15025);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    use_with(
        &t,
        &mut state,
        7,
        15025,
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
    assert_eq!(extra, 7);
    assert_eq!(state.counters.get(&15025), Some(&1));
    let mut state = held_state(15026);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    use_with(
        &t,
        &mut state,
        10,
        15026,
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
    assert_eq!(chance, 10);
    assert_eq!(state.counters.get(&15026), Some(&1));
    let mut state = held_state(15026);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    use_with(
        &t,
        &mut state,
        2,
        15026,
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
    assert_eq!(chance, 3);
}

#[test]
fn use_16013_first_sustain_grid() {
    let t = tables();
    let cards = card_table();
    let mut state = held_state(16013);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![1000007, 17, 10017];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(
        &t,
        &mut state,
        5,
        16013,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        None,
        Some(&cards),
        None,
        4,
        &mut rng,
    )
    .unwrap();
    assert_eq!(grid, vec![1000007, 10017, 10017]);
    assert_eq!(state.counters.get(&16013), Some(&1));
    let mut state = held_state(16013);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![1000007, 0, 0];
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            16013,
            &mut chance,
            &mut life,
            &mut extra,
            &mut hand,
            &mut exp,
            &mut grid,
            None,
            Some(&cards),
            None,
            4,
            &mut rng
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    assert_eq!(state.counters.get(&16013), Some(&0));
}

#[test]
fn use_16018_first_career_grid() {
    let t = tables();
    let cards = card_table();
    let mut state = held_state(16018);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![1000007, 157];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(
        &t,
        &mut state,
        5,
        16018,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        None,
        Some(&cards),
        None,
        4,
        &mut rng,
    )
    .unwrap();
    assert_eq!(grid, vec![1000007, 10157]);
    assert_eq!(state.counters.get(&16018), Some(&1));
    let mut state = held_state(16018);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![1000007, 0];
    assert!(matches!(
        use_with(
            &t,
            &mut state,
            5,
            16018,
            &mut chance,
            &mut life,
            &mut extra,
            &mut hand,
            &mut exp,
            &mut grid,
            None,
            Some(&cards),
            None,
            4,
            &mut rng
        ),
        Err(crate::global_env::GlobalError::IllegalAction(_))
    ));
    assert_eq!(state.counters.get(&16018), Some(&0));
}

#[test]
fn use_16021_grants() {
    let t = tables();
    let mut state = held_state(16021);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 10;
    let mut grid: Vec<i64> = vec![];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(
        &t,
        &mut state,
        5,
        16021,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        None,
        None,
        None,
        4,
        &mut rng,
    )
    .unwrap();
    assert_eq!(exp, 6);
    assert_eq!(hand, vec![6000002, 6000009, 6000010, 6000015]);
    assert_eq!(state.counters.get(&16021), Some(&1));
}

#[test]
fn use_16025_rng_range() {
    let t = tables();
    let mut state = held_state(16025);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 0;
    let mut grid: Vec<i64> = vec![];
    let mut rng = crate::offers::OfferRng::new(42);
    let mut replica = crate::offers::OfferRng::new(42);
    let expected = 5 + replica.below((10 - 5 + 1) as usize) as i64;
    use_with(
        &t,
        &mut state,
        5,
        16025,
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
    assert_eq!(chance - 3, expected);
    assert!((5..=10).contains(&(chance - 3)));
    assert_eq!(state.counters.get(&16025), Some(&1));
}

#[test]
fn use_23067_half_cap() {
    let t = tables();
    let mut rng = crate::offers::OfferRng::new(1);
    for (chance0, want_gain) in [(10, 5), (40, 15), (7, 3), (0, 0), (29, 14)] {
        let mut state = held_state(23067);
        let mut chance = chance0;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid: Vec<i64> = vec![];
        use_with(
            &t,
            &mut state,
            5,
            23067,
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
        assert_eq!(chance, chance0 + want_gain, "chance {chance0}");
        assert_eq!(state.counters.get(&23067), Some(&1));
    }
}

#[test]
fn use_24001_jindan_pending_vs_huashen() {
    let t = tables();
    let mut rng = crate::offers::OfferRng::new(1);
    let mut state = held_state(24001);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 10;
    let mut grid: Vec<i64> = vec![];
    use_with(
        &t,
        &mut state,
        5,
        24001,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        None,
        None,
        None,
        3,
        &mut rng,
    )
    .unwrap();
    assert_eq!(state.next_breakthrough_reduction, 5);
    assert_eq!(exp, 10);
    assert_eq!(state.physique_cap_bonus, 0);
    assert_eq!(state.counters.get(&24001), Some(&1));
    let mut state = held_state(24001);
    let mut chance = 3;
    let mut life = 100;
    let mut extra = 0;
    let mut hand: Vec<i64> = Vec::new();
    let mut exp = 10;
    let mut grid: Vec<i64> = vec![];
    use_with(
        &t,
        &mut state,
        5,
        24001,
        &mut chance,
        &mut life,
        &mut extra,
        &mut hand,
        &mut exp,
        &mut grid,
        None,
        None,
        None,
        5,
        &mut rng,
    )
    .unwrap();
    assert_eq!(exp, 11);
    assert_eq!(state.physique_cap_bonus, 4);
    assert_eq!(state.next_breakthrough_reduction, 0);
}

