//! Trait-draw batch tests: 21 ZhuJi `ActiveCountable` draws
//! (2017-2039), 13 `ActiveCoolDown` draws (15002-15013, 15017),
//! `7013` four-way draw and `7072` upgrade-or-draw.
//!
//! Predicates are verified against the real `CardTable`
//! (`shared/data/original-card-configs.json`, non-empty match
//! per strategy), and every use is exercised end-to-end through
//! `apply_use` on a real season-10 pool.

use super::trait_draws::*;

use super::*;

const ZHUJI_IDS: [i64; 21] = [
    2017, 2018, 2019, 2020, 2021, 2022, 2023, 2024, 2025, 2026, 2027, 2028, 2029, 2030, 2031,
    2032, 2033, 2034, 2035, 2038, 2039,
];
const COOLDOWN_IDS: [i64; 13] = [
    15002, 15003, 15004, 15005, 15006, 15007, 15008, 15009, 15010, 15011, 15012, 15013, 15017,
];
const ALL_TRAIT_IDS: [i64; 36] = [
    2017, 2018, 2019, 2020, 2021, 2022, 2023, 2024, 2025, 2026, 2027, 2028, 2029, 2030, 2031,
    2032, 2033, 2034, 2035, 2038, 2039, 15002, 15003, 15004, 15005, 15006, 15007, 15008,
    15009, 15010, 15011, 15012, 15013, 15017, 7013, 7072,
];

fn tables() -> XianMoTables {
    let dir = crate::tables::fixed_config_dir();
    XianMoTables::load(dir).unwrap()
}

fn card_table() -> crate::cards::CardTable {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    crate::cards::CardTable::load(&path).unwrap()
}

/// Season-10 pool for one sect's character (1000005 = 陆剑心
/// sect 1, 2000004 = 姜袭明 sect 2, 3000001 = 吾行之 sect 3,
/// 4000001 = 小布 sect 4).
fn pool_for_sect(sect: i64) -> crate::card_pool::CardPool {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    let character_id = match sect {
        1 => 1_000_005,
        2 => 2_000_004,
        3 => 3_000_001,
        4 => 4_000_001,
        _ => panic!("unexpected sect {sect}"),
    };
    crate::card_pool::CardPool::from_card_configs_for_season(&path, character_id, 7, 10).unwrap()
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
    state.counters.insert(id, 0);
    state
}

#[allow(clippy::too_many_arguments)]
fn use_trait(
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
    sect: i64,
    rng: &mut crate::offers::OfferRng,
) -> crate::global_env::GlobalResult<()> {
    apply_use(
        t, state, round, id, chance, life, extra, hand, exp, grid, pool, cards, None, level,
        sect, rng,
    )
}

fn pool_sect_for(t: &XianMoTables, id: i64) -> i64 {
    t.strategy(id).and_then(|r| r.sect).unwrap_or(1)
}

fn find_id_by_name(table: &crate::cards::CardTable, name: &str) -> i64 {
    table
        .names_by_id()
        .into_iter()
        .find(|(_, n)| n == name)
        .map(|(id, _)| id)
        .expect("name must exist in the real card table")
}

#[test]
fn trait_config_rows_match_expected_categories() {
    let t = tables();
    for &id in &ZHUJI_IDS {
        let row = t.strategy(id).unwrap();
        assert_eq!(row.category, "ActiveCountable", "strategy {id}");
        assert_eq!(row.npc, 2, "strategy {id}");
        assert!(trait_requires_zhuji(id), "strategy {id}");
    }
    assert_eq!(t.strategy(2029).unwrap().count_param, Some(2));
    assert_eq!(t.strategy(2032).unwrap().count_param, Some(4));
    for &id in &ZHUJI_IDS {
        let cp = t.strategy(id).unwrap().count_param;
        assert!(matches!(cp, Some(2) | Some(3) | Some(4)), "strategy {id} cp {cp:?}");
    }
    for &id in &COOLDOWN_IDS {
        let row = t.strategy(id).unwrap();
        assert_eq!(row.category, "ActiveCoolDown", "strategy {id}");
        assert_eq!(row.npc, 15, "strategy {id}");
        assert_eq!(row.count_param, Some(2), "strategy {id}");
        assert!(!trait_requires_zhuji(id), "strategy {id}");
    }
    let row = t.strategy(7013).unwrap();
    assert_eq!(row.category, "ActiveCountable");
    assert_eq!(row.count_param, Some(2));
    let row = t.strategy(7072).unwrap();
    assert_eq!(row.category, "ActiveCoolDown");
    assert_eq!(row.count_param, Some(3));
    for &id in &ALL_TRAIT_IDS {
        assert!(
            check_selectable(&t, t.strategy(id).unwrap()).is_ok(),
            "check_selectable for {id} must pass"
        );
    }
}

#[test]
fn trait_predicates_match_real_cards() {
    let table = card_table();
    for &id in &ALL_TRAIT_IDS {
        let mut matches = 0;
        for (cid, _) in table.names_by_id() {
            let Some(info) = table.get(cid) else { continue };
            if trait_sect_only(id) && info.sect.is_none() {
                continue;
            }
            if trait_matches(id, info) {
                matches += 1;
            }
        }
        assert!(matches > 0, "strategy {id} matches no real card");
    }
    let probe = table.get(find_id_by_name(&table, "云剑•探云")).unwrap();
    assert!(!trait_matches(9999, probe));
    assert!(trait_matches(2017, probe));
    assert!(!trait_matches(2018, probe));
    assert!(!trait_matches(15005, probe));
    for &id in &COOLDOWN_IDS {
        if !trait_prefers_yuanying(id) {
            continue;
        }
        let mut found = false;
        for (cid, _) in table.names_by_id() {
            let Some(info) = table.get(cid) else { continue };
            if trait_sect_only(id) && info.sect.is_none() {
                continue;
            }
            if trait_matches(id, info) && info.realm >= 4 {
                found = true;
                break;
            }
        }
        assert!(found, "strategy {id} has no YuanYing+ match");
    }
}

#[test]
fn zhuji_gate_blocks_lianqi_and_draws_at_zhuji() {
    let t = tables();
    let cards = card_table();
    for &id in &ZHUJI_IDS {
        let sect = pool_sect_for(&t, id);
        {
            let mut state = held_state(id);
            let mut pool = pool_for_sect(sect);
            let mut chance = 3;
            let mut life = 100;
            let mut extra = 0;
            let mut hand: Vec<i64> = Vec::new();
            let mut exp = 5;
            let mut grid: Vec<i64> = vec![];
            let mut rng = crate::offers::OfferRng::new(1);
            assert!(matches!(
                use_trait(
                    &t, &mut state, 5, id, &mut chance, &mut life, &mut extra, &mut hand,
                    &mut exp, &mut grid, Some(&mut pool), Some(&cards), 1, sect, &mut rng
                ),
                Err(crate::global_env::GlobalError::IllegalAction(_))
            ));
            assert_eq!((exp, chance, hand.len()), (5, 3, 0), "strategy {id}");
            assert_eq!(state.counters.get(&id), Some(&0), "strategy {id}");
        }
        {
            let mut state = held_state(id);
            let mut pool = pool_for_sect(sect);
            let mut chance = 3;
            let mut life = 100;
            let mut extra = 0;
            let mut hand: Vec<i64> = Vec::new();
            let mut exp = 5;
            let mut grid: Vec<i64> = vec![];
            let mut rng = crate::offers::OfferRng::new(1);
            use_trait(
                &t, &mut state, 5, id, &mut chance, &mut life, &mut extra, &mut hand,
                &mut exp, &mut grid, Some(&mut pool), Some(&cards), 2, sect, &mut rng,
            )
            .unwrap_or_else(|e| panic!("strategy {id} use failed: {e:?}"));
            assert_eq!((exp, chance, hand.len()), (4, 4, 1), "strategy {id}");
            assert_eq!(state.counters.get(&id), Some(&1), "strategy {id}");
            let info = cards.get(hand[0]).expect("drawn card must be known");
            assert!(
                trait_matches(id, info),
                "strategy {id} drew non-matching {}",
                info.name
            );
            if trait_sect_only(id) {
                assert_eq!(info.sect, Some(sect), "strategy {id} sect");
            }
        }
    }
}

#[test]
fn countable_counter_exhaustion_counts_from_config() {
    let t = tables();
    let cards = card_table();
    for (id, uses) in [(2017, 3), (2029, 2), (2032, 4)] {
        let sect = pool_sect_for(&t, id);
        let mut state = held_state(id);
        let mut pool = pool_for_sect(sect);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 10;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        for _ in 0..uses {
            use_trait(
                &t, &mut state, 5, id, &mut chance, &mut life, &mut extra, &mut hand,
                &mut exp, &mut grid, Some(&mut pool), Some(&cards), 2, sect, &mut rng,
            )
            .unwrap_or_else(|e| panic!("strategy {id} use failed: {e:?}"));
        }
        assert_eq!(hand.len(), uses as usize, "strategy {id}");
        assert_eq!(state.counters.get(&id), Some(&uses), "strategy {id}");
        assert!(matches!(
            use_trait(
                &t, &mut state, 5, id, &mut chance, &mut life, &mut extra, &mut hand,
                &mut exp, &mut grid, Some(&mut pool), Some(&cards), 2, sect, &mut rng
            ),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
    }
}

#[test]
fn cooldown_draws_prefer_yuanying_and_enforce_cooldown() {
    let t = tables();
    let cards = card_table();
    for &id in &COOLDOWN_IDS {
        let sect = pool_sect_for(&t, id);
        let mut state = held_state(id);
        state.counters.remove(&id);
        let mut pool = pool_for_sect(sect);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 5;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(3);
        use_trait(
            &t, &mut state, 5, id, &mut chance, &mut life, &mut extra, &mut hand,
            &mut exp, &mut grid, Some(&mut pool), Some(&cards), 2, sect, &mut rng,
        )
        .unwrap_or_else(|e| panic!("strategy {id} use failed: {e:?}"));
        assert_eq!((exp, chance, hand.len()), (4, 3, 1), "strategy {id}");
        assert_eq!(state.counters.get(&id), Some(&5), "strategy {id}");
        let info = cards.get(hand[0]).expect("drawn card must be known");
        assert!(
            trait_matches(id, info),
            "strategy {id} drew non-matching {}",
            info.name
        );
        if trait_sect_only(id) {
            assert_eq!(info.sect, Some(sect), "strategy {id} sect");
        }
        if id == 15006 {
            assert_eq!(info.realm, 2);
        }
        if trait_prefers_yuanying(id) {
            let entry = pool
                .entries
                .iter()
                .find(|e| e.card_id == hand[0])
                .expect("drawn entry must exist in the pool");
            assert!(
                entry.min_realm >= 4,
                "strategy {id} preferred draw {} has min_realm {}",
                info.name,
                entry.min_realm
            );
        }
        assert!(matches!(
            use_trait(
                &t, &mut state, 6, id, &mut chance, &mut life, &mut extra, &mut hand,
                &mut exp, &mut grid, Some(&mut pool), Some(&cards), 2, sect, &mut rng
            ),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
        assert_eq!((exp, hand.len()), (4, 1), "strategy {id}");
        use_trait(
            &t, &mut state, 7, id, &mut chance, &mut life, &mut extra, &mut hand,
            &mut exp, &mut grid, Some(&mut pool), Some(&cards), 2, sect, &mut rng,
        )
        .unwrap_or_else(|e| panic!("strategy {id} reuse failed: {e:?}"));
        assert_eq!((exp, hand.len()), (3, 2), "strategy {id}");
        assert_eq!(state.counters.get(&id), Some(&7), "strategy {id}");
    }
}

#[test]
fn cooldown_15004_matches_grid0_element() {
    let t = tables();
    let cards = card_table();
    let wood = find_id_by_name(&cards, "木灵•芽");
    let fire = find_id_by_name(&cards, "火灵•窜");
    let plain = find_id_by_name(&cards, "狂剑•炎舞");
    assert_eq!(
        wuxing_element_index(cards.get(wood).unwrap()),
        Some(1),
        "wood is token index 1"
    );
    assert_eq!(
        wuxing_element_index(cards.get(fire).unwrap()),
        Some(3),
        "fire is token index 3"
    );
    assert_eq!(wuxing_element_index(cards.get(plain).unwrap()), None);
    assert!(is_wuxing_card(cards.get(wood).unwrap()));
    assert!(!is_wuxing_card(cards.get(plain).unwrap()));

    {
        let mut state = held_state(15004);
        state.counters.remove(&15004);
        let mut pool = pool_for_sect(3);
        for e in pool.entries.iter_mut() {
            if let Some(info) = cards.get(e.card_id) {
                if is_wuxing_card(info) && wuxing_element_index(info) != Some(1) {
                    e.remaining = 0;
                }
            }
        }
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 5;
        let mut grid: Vec<i64> = vec![wood];
        let mut rng = crate::offers::OfferRng::new(1);
        use_trait(
            &t, &mut state, 5, 15004, &mut chance, &mut life, &mut extra, &mut hand,
            &mut exp, &mut grid, Some(&mut pool), Some(&cards), 2, 3, &mut rng,
        )
        .unwrap();
        assert_eq!(hand.len(), 1);
        let info = cards.get(hand[0]).unwrap();
        assert_eq!(wuxing_element_index(info), Some(1), "drew {}", info.name);
    }
    {
        let mut state = held_state(15004);
        state.counters.remove(&15004);
        let mut pool = pool_for_sect(3);
        for e in pool.entries.iter_mut() {
            if let Some(info) = cards.get(e.card_id) {
                if is_wuxing_card(info) && wuxing_element_index(info) != Some(3) {
                    e.remaining = 0;
                }
            }
        }
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 5;
        let mut grid: Vec<i64> = vec![wood];
        let mut rng = crate::offers::OfferRng::new(1);
        use_trait(
            &t, &mut state, 5, 15004, &mut chance, &mut life, &mut extra, &mut hand,
            &mut exp, &mut grid, Some(&mut pool), Some(&cards), 2, 3, &mut rng,
        )
        .unwrap();
        assert_eq!(hand.len(), 1);
        let info = cards.get(hand[0]).unwrap();
        assert_eq!(wuxing_element_index(info), Some(3), "drew {}", info.name);
    }
    {
        let mut state = held_state(15004);
        state.counters.remove(&15004);
        let mut pool = pool_for_sect(3);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 5;
        let mut grid: Vec<i64> = vec![plain];
        let mut rng = crate::offers::OfferRng::new(1);
        use_trait(
            &t, &mut state, 5, 15004, &mut chance, &mut life, &mut extra, &mut hand,
            &mut exp, &mut grid, Some(&mut pool), Some(&cards), 2, 3, &mut rng,
        )
        .unwrap();
        assert_eq!(hand.len(), 1);
        let info = cards.get(hand[0]).unwrap();
        assert!(is_wuxing_card(info), "drew {}", info.name);
    }
}

#[test]
fn use_7013_four_way_partial_and_fail_closed() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = held_state(7013);
        let mut pool = pool_for_sect(1);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 5;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_trait(
            &t, &mut state, 5, 7013, &mut chance, &mut life, &mut extra, &mut hand,
            &mut exp, &mut grid, Some(&mut pool), Some(&cards), 2, 1, &mut rng,
        )
        .unwrap();
        assert_eq!((exp, chance, hand.len()), (1, 3, 4));
        assert_eq!(state.counters.get(&7013), Some(&1));
        for &cid in &hand {
            let info = cards.get(cid).unwrap();
            assert!(
                trait_matches(7013, info),
                "7013 drew non-four-way {}",
                info.name
            );
        }
    }
    {
        let mut state = held_state(7013);
        let mut pool = pool_for_sect(1);
        for e in pool.entries.iter_mut() {
            if let Some(info) = cards.get(e.card_id) {
                if !info.name.contains("云剑") {
                    e.remaining = 0;
                }
            }
        }
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 5;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_trait(
            &t, &mut state, 5, 7013, &mut chance, &mut life, &mut extra, &mut hand,
            &mut exp, &mut grid, Some(&mut pool), Some(&cards), 2, 1, &mut rng,
        )
        .unwrap();
        assert_eq!((exp, hand.len()), (1, 1));
        assert!(cards.get(hand[0]).unwrap().name.contains("云剑"));
    }
    // Empty of all four: fail closed BEFORE paying exp.
    {
        let mut state = held_state(7013);
        let mut pool = pool_for_sect(1);
        for e in pool.entries.iter_mut() {
            if let Some(info) = cards.get(e.card_id) {
                if trait_matches(7013, info) {
                    e.remaining = 0;
                }
            }
        }
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 5;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        assert!(matches!(
            use_trait(
                &t, &mut state, 5, 7013, &mut chance, &mut life, &mut extra, &mut hand,
                &mut exp, &mut grid, Some(&mut pool), Some(&cards), 2, 1, &mut rng
            ),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
        assert_eq!((exp, hand.len()), (5, 0));
        assert_eq!(state.counters.get(&7013), Some(&0));
    }
}

/// A real upgradeable `云剑` card id from the card table
/// (name holds 云剑, not `noUpgrade`, `+10000` tier present).
fn upgradeable_yunjian(table: &crate::cards::CardTable) -> i64 {
    let mut ids: Vec<i64> = table.names_by_id().keys().copied().collect();
    ids.sort_unstable();
    ids.into_iter()
        .find(|&cid| {
            table.contains(cid + 10_000)
                && table
                    .get(cid)
                    .map(|i| i.name.contains("云剑") && !i.no_upgrade)
                    .unwrap_or(false)
        })
        .expect("real table must hold an upgradeable cloud sword")
}

#[test]
fn use_7072_upgrade_choice_and_fallback_draw() {
    let t = tables();
    let cards = card_table();
    let upgradeable = upgradeable_yunjian(&cards);
    {
        let mut state = held_state(7072);
        state.counters.remove(&7072);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = vec![upgradeable];
        let mut exp = 5;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_trait(
            &t, &mut state, 5, 7072, &mut chance, &mut life, &mut extra, &mut hand,
            &mut exp, &mut grid, None, Some(&cards), 2, 1, &mut rng,
        )
        .unwrap();
        assert_eq!(hand, vec![upgradeable + 10_000]);
        assert_eq!(exp, 5);
        assert_eq!(state.counters.get(&7072), Some(&5));
        assert!(matches!(
            use_trait(
                &t, &mut state, 7, 7072, &mut chance, &mut life, &mut extra, &mut hand,
                &mut exp, &mut grid, None, Some(&cards), 2, 1, &mut rng
            ),
            Err(crate::global_env::GlobalError::IllegalAction(_))
        ));
        let mut hand2: Vec<i64> = vec![upgradeable];
        use_trait(
            &t, &mut state, 8, 7072, &mut chance, &mut life, &mut extra, &mut hand2,
            &mut exp, &mut grid, None, Some(&cards), 2, 1, &mut rng,
        )
        .unwrap();
        assert_eq!(hand2, vec![upgradeable + 10_000]);
    }
    {
        let mut state = held_state(7072);
        state.counters.remove(&7072);
        let mut pool = pool_for_sect(1);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 5;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_trait(
            &t, &mut state, 5, 7072, &mut chance, &mut life, &mut extra, &mut hand,
            &mut exp, &mut grid, Some(&mut pool), Some(&cards), 2, 1, &mut rng,
        )
        .unwrap();
        assert_eq!((exp, hand.len()), (4, 1));
        assert!(cards.get(hand[0]).unwrap().name.contains("云剑"));
        assert_eq!(state.counters.get(&7072), Some(&5));
    }
    {
        let mut state = held_state(7072);
        state.counters.remove(&7072);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 5;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        assert!(matches!(
            use_trait(
                &t, &mut state, 5, 7072, &mut chance, &mut life, &mut extra, &mut hand,
                &mut exp, &mut grid, None, Some(&cards), 2, 1, &mut rng
            ),
            Err(crate::global_env::GlobalError::Unmodeled(_))
        ));
        assert_eq!((exp, hand.len()), (5, 0));
    }
}

#[test]
fn trait_uses_require_pool_and_table() {
    let t = tables();
    for (id, sect) in [(2017, 1), (15002, 1), (7013, 1)] {
        let mut state = held_state(id);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 5;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        assert!(matches!(
            use_trait(
                &t, &mut state, 5, id, &mut chance, &mut life, &mut extra, &mut hand,
                &mut exp, &mut grid, None, Some(&card_table()), 2, sect, &mut rng
            ),
            Err(crate::global_env::GlobalError::Unmodeled(_))
        ));
        assert_eq!((exp, chance, hand.len()), (5, 3, 0), "strategy {id}");
    }
    {
        let mut state = held_state(2017);
        let mut pool = pool_for_sect(1);
        let mut chance = 3;
        let mut life = 100;
        let mut extra = 0;
        let mut hand: Vec<i64> = Vec::new();
        let mut exp = 5;
        let mut grid: Vec<i64> = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        assert!(matches!(
            use_trait(
                &t, &mut state, 5, 2017, &mut chance, &mut life, &mut extra, &mut hand,
                &mut exp, &mut grid, Some(&mut pool), None, 2, 1, &mut rng
            ),
            Err(crate::global_env::GlobalError::Unmodeled(_))
        ));
        assert_eq!((exp, chance, hand.len()), (5, 3, 0));
    }
}
