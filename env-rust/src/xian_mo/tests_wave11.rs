//! Wave-11 tests: exact `seen_base_cards` preference, the new
//! picker rows (`7015` / `7029` / `7073` / `10001` / `10003`),
//! scroll retry, talent-hook landings, and `2013` selectable.

use super::*;

use crate::global_env::{GlobalAction, GlobalError};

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

#[allow(clippy::too_many_arguments)]
fn use_with(
    t: &XianMoTables,
    state: &mut XianMoState,
    round: u32,
    id: i64,
    life: &mut i64,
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
        t, state, round, id, &mut 3, life, &mut 0, hand, exp, grid, pool, cards, career, level,
        2, rng,
    )
}

#[test]
fn seen_exact_prefers_never_obtained_pool_cards() {
    let t = tables();
    let cards = card_table();
    let mut pool = pool_season10();
    let bases: Vec<i64> = pool
        .entries
        .iter()
        .filter(|e| e.remaining > 0 && e.min_realm <= 1 && e.sect == Some(2) && e.career.is_none())
        .map(|e| crate::cards::base_id(e.card_id))
        .collect();
    assert!(bases.len() >= 3);
    let unseen: Vec<i64> = bases[..3].to_vec();
    let mut state = held_state(15023);
    for b in &bases[3..] {
        state.seen_base_cards.insert(*b);
    }
    // One of the only three fresh names is already held via a transformation.
    state.note_derived(unseen[0] + 10_000);
    let mut state: XianMoState = serde_json::from_value(serde_json::to_value(state).unwrap()).unwrap();
    let mut life = 100;
    let mut hand = vec![unseen[0] + 10_000];
    let mut exp = 5;
    let mut grid = vec![];
    let mut rng = crate::offers::OfferRng::new(42);
    use_with(
        &t,
        &mut state,
        5,
        15023,
        &mut life,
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
    let pick = state.pending_card_pick.clone().unwrap();
    let mut got = pick.candidates.clone();
    let mut want = unseen.clone();
    got.sort_unstable();
    want.sort_unstable();
    assert_eq!(got, want, "15023 prefers never-obtained bases");
    assert!(unseen.iter().all(|b| !state.seen_base_cards.contains(b)));
    let slot = pick.candidates.iter().position(|&c| c == unseen[0]).unwrap();
    apply_card_pick(&mut state, slot, &mut hand, Some(&mut pool)).unwrap();
    assert!(state.seen_base_cards.contains(&unseen[0]));
    assert!(!state.derived_only.contains(&unseen[0]));
    state.note_derived(unseen[0]);
    assert!(!state.derived_only.contains(&unseen[0]));
}

#[test]
fn picker_entry_syncs_seen_from_hand_and_grid() {
    let t = tables();
    let cards = card_table();
    let mut pool = pool_season10();
    let mut state = held_state(25002);
    let mut life = 100;
    let mut hand = vec![1000004];
    let mut exp = 5;
    let mut grid = vec![1000005, 0, 0];
    let mut rng = crate::offers::OfferRng::new(7);
    use_with(
        &t,
        &mut state,
        5,
        25002,
        &mut life,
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
    assert!(state.seen_base_cards.contains(&1000004));
    assert!(state.seen_base_cards.contains(&1000005));
    let pick = state.pending_card_pick.clone().unwrap();
    for c in &pick.candidates {
        assert!(
            !state.seen_base_cards.contains(&crate::cards::base_id(*c))
                || !pool
                    .entries
                    .iter()
                    .any(|e| e.card_id == crate::cards::base_id(*c) && e.min_realm >= 3),
            "candidate {c} should prefer unseen"
        );
    }
}

#[test]
fn wujian_picker_7015_swords_and_learned_add() {
    let t = tables();
    let cards = card_table();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    let mut pool = crate::card_pool::CardPool::from_card_configs_for_season(
        &path, 1_000_006, 7, 10,
    ).unwrap();
    let before = pool.entries.clone();
    let mut state = held_state(7015);
    let mut life = 100;
    let mut hand = Vec::new();
    let mut exp = 5;
    let mut grid = vec![];
    let mut rng = crate::offers::OfferRng::new(11);
    apply_use(
        &t,
        &mut state,
        5,
        7015,
        &mut 3,
        &mut life,
        &mut 0,
        &mut hand,
        &mut exp,
        &mut grid,
        Some(&mut pool),
        Some(&cards),
        None,
        3,
        1,
        &mut rng,
    )
    .unwrap();
    assert_eq!(exp, 4, "7015 pays -1 exp at use");
    let pick = state.pending_card_pick.clone().unwrap();
    assert_eq!(pick.candidates.len(), 4);
    assert!(pick.remove_from_pool);
    assert_eq!(pool.entries, before);
    for c in &pick.candidates {
        let info = cards.get(*c).unwrap();
        assert_eq!(info.sect, Some(1));
        assert_eq!(crate::cards::card_star(*c), 1);
        assert!(info.name.contains('剑'), "sword candidate {c}");
        assert!(info.realm == 3 || info.realm == 2, "realm level/prev");
    }
    let chosen = pick.candidates[0];
    let mut empty = pool.clone();
    empty.entries.iter_mut().find(|e| e.card_id == chosen).unwrap().remaining = 0;
    assert!(apply_card_pick(&mut state, 0, &mut hand, Some(&mut empty)).is_err());
    assert!(hand.is_empty() && state.wujian_learned.is_empty());
    apply_card_pick(&mut state, 0, &mut hand, Some(&mut pool)).unwrap();
    for (old, new) in before.iter().zip(&pool.entries) {
        assert_eq!(old.remaining - new.remaining, i64::from(old.card_id == chosen));
    }
    assert_eq!(hand, vec![chosen]);
    assert!(state.wujian_learned.contains(&crate::cards::base_id(chosen)));
}

#[test]
fn wujian_7015_excludes_old_lessons_and_career_swords_and_upgrades_only_the_grant() {
    let t = tables();
    let cards = card_table();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    let mut pool = crate::card_pool::CardPool::from_card_configs_for_season(
        &path, 1_000_006, 7, 10,
    ).unwrap();
    let sword = 1_000_008;
    let learned = 1_000_011;
    let career = 8_000_008;
    for e in &mut pool.entries {
        e.remaining = if [sword, learned, career].contains(&e.card_id) { 2 } else { 0 };
    }
    let mut state = held_state(7015);
    state.strategies.extend(held_state(23077).strategies);
    state.wujian_learned.push(learned);
    let mut hand = vec![];
    let mut exp = 1;
    apply_use(
        &t, &mut state, 6, 7015, &mut 3, &mut 100, &mut 0, &mut hand, &mut exp, &mut [],
        Some(&mut pool), Some(&cards), Some(5), 3, 1, &mut crate::offers::OfferRng::new(11),
    ).unwrap();
    assert_eq!(state.pending_card_pick.as_ref().unwrap().candidates, [sword]);
    let mut stale = state.clone();
    stale.wujian_learned.push(sword);
    assert!(apply_card_pick(&mut stale, 0, &mut hand, Some(&mut pool)).is_err());
    apply_card_pick(&mut state, 0, &mut hand, Some(&mut pool)).unwrap();
    assert_eq!(exp, 0);
    assert_eq!(hand, [sword + 10_000]);
    assert_eq!(state.wujian_learned, [learned, sword]);
    for (id, n) in [(sword, 1), (learned, 2), (career, 2)] {
        assert_eq!(pool.entries.iter().find(|e| e.card_id == id).unwrap().remaining, n);
    }
}

#[test]
fn wujian_pick_7073_learned_only_and_fail_closed() {
    let t = tables();
    let cards = card_table();
    let sword3 = cards
        .names_by_id()
        .keys()
        .copied()
        .filter(|&c| {
            crate::cards::card_star(c) == 1
                && cards.realm(c) == 3
                && cards.get(c).map(|i| i.name.contains('剑')).unwrap_or(false)
        })
        .min()
        .expect("realm-3 sword exists");
    let mut pool = pool_season10();
    let mut state = held_state(7073);
    state.wujian_learned.push(sword3);
    let mut life = 100;
    let mut hand = Vec::new();
    let mut exp = 5;
    let mut grid = vec![];
    let mut rng = crate::offers::OfferRng::new(13);
    use_with(
        &t,
        &mut state,
        5,
        7073,
        &mut life,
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
    assert_eq!(exp, 4);
    let pick = state.pending_card_pick.clone().unwrap();
    assert_eq!(pick.candidates, vec![sword3]);
    let mut state = held_state(7073);
    let mut exp = 5;
    let mut rng = crate::offers::OfferRng::new(13);
    let err = use_with(
        &t,
        &mut state,
        5,
        7073,
        &mut life,
        &mut hand,
        &mut exp,
        &mut grid,
        Some(&mut pool),
        Some(&cards),
        None,
        3,
        &mut rng,
    )
    .unwrap_err();
    assert!(matches!(err, GlobalError::IllegalAction(_)));
    assert_eq!(exp, 5, "fail-closed pays nothing");
    assert!(state.pending_card_pick.is_none());
}

#[test]
fn wuxing_pick_7029_covers_five_elements() {
    let t = tables();
    let cards = card_table();
    let mut pool = pool_season10();
    let mut state = held_state(7029);
    let mut life = 100;
    let mut hand = Vec::new();
    let mut exp = 5;
    let mut grid = vec![];
    let mut rng = crate::offers::OfferRng::new(17);
    use_with(
        &t,
        &mut state,
        5,
        7029,
        &mut life,
        &mut hand,
        &mut exp,
        &mut grid,
        Some(&mut pool),
        Some(&cards),
        None,
        2,
        &mut rng,
    )
    .unwrap();
    assert_eq!(exp, 5, "7029 has no exp cost");
    let pick = state.pending_card_pick.clone().unwrap();
    assert_eq!(pick.candidates.len(), 5);
    let mut elems: Vec<usize> = pick
        .candidates
        .iter()
        .map(|c| {
            trait_draws::wuxing_element_index(cards.get(*c).unwrap())
                .expect("element candidate")
        })
        .collect();
    elems.sort_unstable();
    assert_eq!(elems, vec![0, 1, 2, 3, 4], "one per element");
    let chosen = pick.candidates[0];
    apply_card_pick(&mut state, 0, &mut hand, Some(&mut pool)).unwrap();
    assert_eq!(hand, vec![chosen]);
}

#[test]
fn scroll_picks_candidates_and_retry() {
    let t = tables();
    let cards = card_table();
    {
        let mut pool = pool_season10();
        let mut state = held_state(10001);
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(19);
        use_with(
            &t,
            &mut state,
            5,
            10001,
            &mut life,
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
        assert_eq!(exp, 5, "scroll pays no exp at use");
        let pick = state.pending_card_pick.clone().unwrap();
        assert_eq!(pick.candidates.len(), 3);
        for c in &pick.candidates {
            let info = cards.get(*c).unwrap();
            assert_eq!(info.sect, Some(2));
            assert!(picker::off_pool_card(info, false), "special sect card {c}");
            assert_eq!(crate::cards::card_star(*c), if *c == 4020119 { 3 } else { 1 });
        }
        let granted = apply_card_pick(&mut state, 3, &mut hand, Some(&mut pool)).unwrap();
        assert_eq!(granted, 0);
        assert!(hand.is_empty());
        assert_eq!(state.scroll_retry_strategy, Some(10001));
        assert!(state.pending_card_pick.is_none());
        assert_eq!(state.counters.get(&10001), Some(&1), "use consumed");
        let mut life2 = 100;
        let mut exp2 = 0;
        let mut chance = 3;
        let mut extra = 0;
        fire_round_start(
            &t,
            &mut state,
            2_000_004,
            6,
            Some(&mut pool),
            Some(&cards),
            &mut hand,
            &mut grid,
            &mut life2,
            &mut extra,
            &mut exp2,
            &mut chance,
            1,
            None,
            &mut rng,
        )
        .unwrap();
        assert_eq!(state.scroll_retry_strategy, None);
        assert_eq!(state.counters.get(&10001), None, "restored use");
        assert_eq!(life2, 100, "retry pays no life");
    }
    {
        let mut pool = pool_season10();
        let mut state = held_state(10003);
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(23);
        use_with(
            &t,
            &mut state,
            5,
            10003,
            &mut life,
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
        let pick = state.pending_card_pick.clone().unwrap();
        assert_eq!(pick.candidates.len(), 3);
        for c in &pick.candidates {
            assert_eq!(crate::cards::card_star(*c), 2, "Lv2 candidate");
            assert!((4..=5).contains(&cards.realm(*c)), "Yuanying/Huashen realm");
            assert_eq!(cards.get(*c).unwrap().sect, Some(2));
        }
    }
}

#[test]
fn talent_hook_landings_and_2013_selectable() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![23040, 2001, 2002, 2],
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
        )
        .unwrap();
        assert_eq!(out, XianMoSelectOutcome::Strategy { id: 23040 });
        assert_eq!(state.curiosity_cap_bonus, 1);
        assert_eq!(chance, 3);
    }
    {
        let mut state = XianMoState {
            strategies: vec![XianMoSelection {
                id: 1,
                pendings: vec![23044, 2001, 2002, 2],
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
        assert_eq!(chance, 8, "23044 landing +5 chance");
    }
    // 2013 selects cleanly; its use is step-level (physique in
    // `global_env`, `step_2013_physique_use`), so `apply_use`
    // itself stays fail-closed for it (10002 pattern).
    assert!(check_selectable(&t, t.strategy(2013).unwrap()).is_ok());
    let mut state = held_state(2013);
    let mut life = 100;
    let mut hand = Vec::new();
    let mut exp = 0;
    let mut grid = vec![];
    let mut rng = crate::offers::OfferRng::new(29);
    assert!(use_with(
        &t,
        &mut state,
        5,
        2013,
        &mut life,
        &mut hand,
        &mut exp,
        &mut grid,
        None,
        Some(&cards),
        None,
        2,
        &mut rng,
    )
    .is_err());
    for id in [
        23040, 23041, 23044, 23046, 23048, 23051, 23060, 23068, 23077, 23078, 7015, 7029, 7073,
        10001, 10002, 10003, 16001,
    ] {
        assert!(
            check_selectable(&t, t.strategy(id).unwrap()).is_ok(),
            "check_selectable for {id} must pass"
        );
    }
    let _ = GlobalAction::Pass;
}

#[test]
fn final_wave_uses_arm_flags_and_draws() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = held_state(3013);
        let mut life = 100;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(41);
        use_with(&t, &mut state, 5, 3013, &mut life, &mut hand, &mut exp, &mut grid, None, Some(&cards), None, 2, &mut rng).unwrap();
        assert!(state.armed_3013);
        assert_eq!(state.counters.get(&3013), Some(&1));
    for used in [2, 3] {
        use_with(&t, &mut state, 5, 3013, &mut life, &mut hand, &mut exp, &mut grid, None, Some(&cards), None, 2, &mut rng).unwrap();
        assert_eq!(state.charges_3013, used);
        assert_eq!(state.counters[&3013], used);
    }
    assert!(use_with(&t, &mut state, 5, 3013, &mut life, &mut hand, &mut exp, &mut grid, None, Some(&cards), None, 2, &mut rng).is_err());
    }
    {
        let mut state = held_state(7081);
        let mut life = 100;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(42);
        use_with(&t, &mut state, 5, 7081, &mut life, &mut hand, &mut exp, &mut grid, None, Some(&cards), None, 2, &mut rng).unwrap();
        assert!(state.armed_7081);
        assert_eq!(state.counters.get(&7081), Some(&1));
        assert!(use_with(&t, &mut state, 5, 7081, &mut life, &mut hand, &mut exp, &mut grid, None, Some(&cards), None, 2, &mut rng).is_err());
    }
    {
        let mut state = held_state(7012);
        let mut life = 100;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 0;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(43);
        use_with(&t, &mut state, 5, 7012, &mut life, &mut hand, &mut exp, &mut grid, None, Some(&cards), None, 2, &mut rng).unwrap();
        assert!(state.sword_repick_armed);
        assert_eq!(state.counters.get(&7012), Some(&5));
        assert!(use_with(&t, &mut state, 5, 7012, &mut life, &mut hand, &mut exp, &mut grid, None, Some(&cards), None, 2, &mut rng).is_err());
    }
    {
        let mut state = held_state(7136);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(44);
        use_with(&t, &mut state, 5, 7136, &mut life, &mut hand, &mut exp, &mut grid, Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
        assert_eq!(exp, 4);
        assert_eq!(state.counters.get(&7136), Some(&5));
        for c in &hand {
            assert!(cards.get(*c).map(|i| i.name.contains("狂剑")).unwrap_or(false));
        }
    }
    {
        let mut state = held_state(11001);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(45);
        use_with(&t, &mut state, 5, 11001, &mut life, &mut hand, &mut exp, &mut grid, Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
        assert_eq!(exp, 4);
        let pick = state.pending_card_pick.clone().unwrap();
        assert_eq!(pick.strategy_id, 11001);
        assert!(!pick.candidates.is_empty() && pick.candidates.len() <= 7);
    }
}
