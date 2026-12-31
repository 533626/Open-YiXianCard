//! `PickXianMoCard` protocol + the 43 interactive picker strategies
//! (`PickerId` lists in `picker.rs`).
//!
//! Every test uses the pinned original table projection and the real
//! season-10 pool, so candidate predicates are checked against
//! actual `CardConfig` rows (names, realms, sects, careers, stars).

use super::*;

use crate::global_env::{GamePhase, GlobalAction, GlobalError, MatchConfig, MatchState, ProfileId};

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
fn s10_picker_live_piles_include_added_jobs_and_exclude_locked_or_spent_cards() {
    let t = tables();
    let cards = card_table();
    let mut stock = pool_season10();
    stock.unlock(2, Some(1), 4);
    stock.add_fzjx_career(2, 2, 4);
    stock.add_copies(125, 1, Some(&cards)).unwrap();
    let live: Vec<_> = stock.live_entries().map(|e| e.card_id).collect();
    assert!(live.contains(&3_000_010));
    assert!(live.contains(&125));
    assert!(!live.contains(&3_000_013), "foreign job's L5 cards are still locked");
    for card in live {
        if !matches!(card, 3_000_010 | 125) {
            stock.delete_by_card_id(card, i64::MAX);
        }
    }
    for id in [15023, 16019, 23047, 25001, 25002, 26004] {
        let mut pool = stock.clone();
        let mut state = held_state(id);
        let mut rng = crate::offers::OfferRng::new(1);
        let mut hand = vec![];
        use_with(&t, &mut state, 8, id, &mut 100, &mut hand, &mut 35, &mut [],
            Some(&mut pool), Some(&cards), Some(1), 4, &mut rng).unwrap();
        let menu = state.pending_card_pick.as_ref().unwrap();
        assert!(menu.remove_from_pool);
        let mut options = menu.candidates.clone();
        options.sort_unstable();
        if id == 16019 {
            assert_eq!(options, [3_000_010], "added non-career cards aren't jobs");
        } else {
            assert_eq!(options, [125, 3_000_010], "strategy {id}");
        }
        let picked = options[0];
        let index = menu.candidates.iter().position(|&c| c == picked).unwrap();
        let before = pool.remaining_for_seat(2, Some(1))[&picked];
        assert_eq!(apply_card_pick(&mut state, index, &mut hand, Some(&mut pool)).unwrap(), picked);
        assert_eq!(hand, [picked]);
        assert_eq!(pool.remaining_for_seat(2, Some(1)).get(&picked).copied().unwrap_or(0), before - 1);
    }
    stock.unlock(2, Some(1), 5);
    assert!(stock.live_entries().any(|e| e.card_id == 3_000_013));
}

#[test]
fn s10_picker_scroll_catalogs_include_rotated_out_cards_and_keep_recorded_grade() {
    let cards = card_table();
    for (sect, n) in [(1, 29), (2, 28), (3, 26), (4, 24)] {
        let ids = picker::scroll_catalog(&cards, sect, false);
        assert_eq!(ids.len(), n);
        assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(ids.iter().all(|&id| cards.get(id).unwrap().sect == Some(sect)));
        let rotated = picker::scroll_catalog(&cards, sect, true);
        if sect == 1 {
            for menu in [[1_000_092, 50, 1_000_061], [1_000_051, 288, 1_000_092], [261, 1_000_095, 50]] {
                assert!(menu.iter().all(|id| rotated.contains(id)));
            }
        }
        for id in ids {
            let c = cards.get(id).unwrap();
            if c.subcategory == 0 {
                assert_eq!(c.season_mechanics.as_deref(), Some(&[9][..]));
                assert_eq!(rotated.contains(&id), matches!(id, 1_000_092 | 1_000_095));
            } else {
                assert!(matches!(c.subcategory, 4 | 6 | 12 | 16));
            }
        }
    }
    let ids = picker::scroll_catalog(&cards, 2, false);
    assert!(ids.contains(&4_020_119) && !ids.contains(&4_000_119));
    assert!(!ids.contains(&4_000_104));
    let rot_sect2 = picker::scroll_catalog(&cards, 2, true);
    assert!(rot_sect2.contains(&4_000_104));
    assert!(rot_sect2.contains(&4_020_119) && !rot_sect2.contains(&4_000_119));
}

#[test]
fn s10_picker_npc40_and_regular_scroll_open_fixed_s10_menus_before_and_after_rotation() {
    let t = tables();
    let cards = card_table();
    let mut pool = pool_season10();
    for id in (40001..=40020).chain([10003]) {
        for sect in 1..=4 {
            if t.strategy(id).unwrap().sect.is_some_and(|target| target != sect) {
                continue;
            }
            let open = |rotated, pool: &mut crate::card_pool::CardPool| {
                let mut state = held_state(id);
                state.wanxiang_rotated = rotated;
                let mut rng = crate::offers::OfferRng::new(8);
                picker::apply_picker_use(&t, &mut state, 5, id, &mut 100, &mut vec![],
                    &mut 20, &mut [], Some(pool), Some(&cards), Some(1), 1, sect, &mut rng, 0, &[]).unwrap();
                state.pending_card_pick.unwrap().candidates
            };
            let menu = open(false, &mut pool);
            assert_eq!(menu, open(true, &mut pool));
            assert_eq!(menu.len(), if id == 10003 { 3 } else { 4 }, "{id} sect {sect}");
            for (i, &card) in menu.iter().enumerate() {
                assert!(!menu[..i].contains(&card));
                assert_eq!(crate::cards::card_star(card), if id == 10003 { 2 } else { 1 });
                let c = cards.get(crate::cards::base_id(card)).unwrap();
                assert_eq!(c.sect, Some(sect));
                assert!(matches!(c.realm, 4 | 5));
                if id != 10003 && i < 2 {
                    assert!(picker::off_pool_card(c, false));
                } else {
                    assert!(!c.hidden && c.subcategory == 0 && c.available_in_season(10));
                }
            }
        }
    }
    // Card names alone miss e.g. 狂剑 on 50 and 崩拳 on 10000098.
    for (id, card) in [
        (40004, 50), (40012, 58), (40016, 10_000_098), (40015, 57), (40009, 4_000_066),
        (40001, 1_000_118), (40003, 50), (40001, 4_000_098), (40014, 56), (40015, 270),
    ] {
        assert!(picker::npc40_trait_matches(id, cards.get(card).unwrap()), "{id}: {card}");
    }
}

#[test]
fn s10_picker_regular_career_menus_skip_hidden_and_nonseason_cards() {
    let t = tables();
    let cards = card_table();
    for id in 21001..=21007 {
        let mut state = held_state(id);
        let mut rng = crate::offers::OfferRng::new(7);
        use_with(&t, &mut state, 8, id, &mut 100, &mut vec![], &mut 30, &mut [],
            None, Some(&cards), Some(1), 2, &mut rng).unwrap();
        let menu = state.pending_card_pick.unwrap();
        let job = t.strategy(id).unwrap().other_params[0];
        let mut other_jobs = 0;
        for card in menu.candidates {
            let c = cards.get(card).unwrap();
            assert!(!c.hidden && c.available_in_season(10) && c.rarity == 0);
            assert!(matches!(c.subcategory, 0 | 5 | 7) && c.sect.is_none());
            assert!(c.realm <= 2);
            if c.career != Some(job) {
                assert_eq!(id, 21004);
                other_jobs += 1;
            }
        }
        assert_eq!(other_jobs, if id == 21004 { 6 } else { 0 });
    }
}

#[test]
fn picker_id_lists_cover_all_evidenced_rows() {
    let all: Vec<i64> = (1..40_000)
        .filter(|&id| {
            matches!(
                picker_trigger(id),
                Some(
                    PickerTrigger::CountableUse
                        | PickerTrigger::CooldownUse
                        | PickerTrigger::OnSelect
                        | PickerTrigger::OnEffectRound
                )
            )
        })
        .collect();
    assert_eq!(
        all,
        vec![
            2007, 5003, 5006, 7015, 7029, 7045, 7073, 7114, 10001, 10003, 11001, 11002,
            11003, 11004, 15019, 15022, 15023, 15024, 16003, 16019, 18005, 19001, 19002,
            19003, 19004, 21001, 21002, 21003, 21004, 21005, 21006, 21007, 23047, 23056,
            23073, 23081, 23082, 23083, 23084, 24006, 25001, 25002, 26004, 28002, 31012, 33015, 37001
        ]
    );
    assert_eq!(all.len(), 47);
    let t = tables();
    let current = XianMoTables::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..").join(crate::tables::CONFIG_DIR)).unwrap();
    for &id in &all {
        let row = if id == 28002 { current.strategy(id) } else { t.strategy(id) };
        assert!(row.is_some(), "strategy {id} has a config row");
        assert!(row.unwrap().is_available, "{id} isAvailable");
    }
    assert!(!UNMODELED_MATCH_EFFECT_STRATEGIES.contains(&7114));
}

#[test]
fn fixed_set_pickers_pay_exp_and_grant_chosen() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = held_state(5003);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 5003, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
        assert_eq!(exp, 4);
        assert_eq!(state.counters.get(&5003), Some(&1));
        let pick = state.pending_card_pick.clone().unwrap();
        assert_eq!(pick.strategy_id, 5003);
        assert_eq!(pick.candidates, vec![280, 281, 322]);
        assert!(!pick.remove_from_pool);
        let granted = apply_card_pick(&mut state, 2, &mut hand, Some(&mut pool)).unwrap();
        assert_eq!(granted, 322);
        assert_eq!(hand, vec![322]);
        assert!(state.pending_card_pick.is_none());
        let mut rng = crate::offers::OfferRng::new(1);
        assert!(matches!(
            use_with(&t, &mut state, 5, 5003, &mut life, &mut hand, &mut exp, &mut grid,
                     Some(&mut pool), Some(&cards), None, 2, &mut rng),
            Err(GlobalError::IllegalAction(_))
        ));
    }
    {
        let mut state = held_state(7114);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(2);
        use_with(&t, &mut state, 5, 7114, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
        let pick = state.pending_card_pick.clone().unwrap();
        assert_eq!(pick.candidates, vec![7000068, 7000069, 7000070, 7000071, 7000072]);
        apply_card_pick(&mut state, 0, &mut hand, Some(&mut pool)).unwrap();
        assert_eq!(hand, vec![7000068]);
    }
}

#[test]
fn pick_validates_index_and_pending_blocks_uses() {
    let t = tables();
    let cards = card_table();
    let mut state = held_state(5003);
    let mut pool = pool_season10();
    let mut life = 100;
    let mut hand = Vec::new();
    let mut exp = 5;
    let mut grid = vec![];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(&t, &mut state, 5, 5003, &mut life, &mut hand, &mut exp, &mut grid,
             Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
    assert!(matches!(
        apply_card_pick(&mut state, 3, &mut hand, Some(&mut pool)),
        Err(GlobalError::IllegalAction(_))
    ));
    assert!(state.pending_card_pick.is_some());
    assert!(hand.is_empty());
    let mut rng = crate::offers::OfferRng::new(1);
    assert!(matches!(
        use_with(&t, &mut state, 5, 5003, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 2, &mut rng),
        Err(GlobalError::IllegalAction(_))
    ));
    let mut state2 = held_state(5001);
    assert!(matches!(
        apply_card_pick(&mut state2, 0, &mut hand, Some(&mut pool)),
        Err(GlobalError::IllegalAction(_))
    ));
}

#[test]
fn trait_pair_pickers_sample_predicate_cards() {
    let t = tables();
    let cards = card_table();
    type CardPred = (i64, fn(&crate::cards::CardInfo) -> bool);
    let cases: &[CardPred] = &[
        (23056, |i| i.name.contains("土灵") || i.name.contains("金灵")),
        (23073, |i| i.name.contains("云剑") || i.name.contains("狂剑")),
        (23081, |i| i.name.contains("崩拳") || i.physique > 0.0),
        (23082, |i| i.desc.contains("灵气") || i.desc.contains("身法")),
        (23083, |i| i.name.contains("雷") || i.name.contains("卦")),
        (23084, |i| i.desc.contains("灵气") || i.desc.contains("生命")),
    ];
    for (id, pred) in cases {
        let mut state = held_state(*id);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(*id as u64);
        use_with(&t, &mut state, 5, *id, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 3, &mut rng).unwrap();
        assert_eq!(exp, 4, "{id} pays -1 exp");
        assert_eq!(state.counters.get(id), Some(&5), "{id} cooldown");
        let pick = state.pending_card_pick.clone().unwrap();
        assert_eq!(pick.candidates.len(), 3, "{id} 3 random");
        for c in &pick.candidates {
            let info = cards.get(*c).unwrap();
            assert!(pred(info), "{id} candidate {c} matches predicate ({})", info.name);
            assert!((2..=3).contains(&cards.realm(*c)), "{id} candidate {c} outside realms 2..=3");
        }
    }
}

#[test]
fn gift_menus_respect_current_realm_with_stock_and_catalog_fallback() {
    let t = tables();
    let cards = card_table();
    let stock = pool_season10();
    let empty = crate::card_pool::CardPool::from_entries(vec![], 7);
    for mut pool in [stock, empty] {
        let total = pool.remaining_total();
        for id in [16003, 23056, 23073, 23081, 23082, 23083, 23084] {
            for level in 1_i64..=5 {
                let mut state = held_state(id);
                let mut rng = crate::offers::OfferRng::new((id * 10 + level) as u64);
                use_with(&t, &mut state, 6, id, &mut 100, &mut vec![], &mut 10, &mut [],
                    Some(&mut pool), Some(&cards), Some(1), level, &mut rng).unwrap();
                let pick = state.pending_card_pick.unwrap();
                assert!(!pick.remove_from_pool);
                assert_eq!(pick.candidates.len(), if id == 16003 { 4 } else { 3 }, "{id} realm {level}");
                for c in pick.candidates {
                    let info = cards.get(c).unwrap();
                    assert!(((level - 1).max(1)..=level).contains(&info.realm),
                        "{id} offered {c} at realm {level}");
                    if total == 0 {
                        assert!(!info.hidden && info.owner.is_none() && info.available_in_season(10));
                        assert_eq!(crate::cards::card_star(c), 1);
                    }
                    if id == 16003 {
                        assert!(info.career.is_some() && info.career != Some(1));
                    } else {
                        let sect = match id {
                            23073 => 1,
                            23083 | 23084 => 2,
                            23056 => 3,
                            23081 | 23082 => 4,
                            _ => unreachable!(),
                        };
                        assert_eq!(info.sect, Some(sect), "{id} offered {c} at realm {level}");
                        assert_eq!(crate::cards::card_star(c), 1);
                    }
                }
                assert_eq!(pool.remaining_total(), total);
            }
        }
    }
}

#[test]
fn career_pickers_enumerate_realm_gated_career_cards() {
    let t = tables();
    let cards = card_table();
    for (id, career) in [(21001, 1), (21002, 2), (21003, 3), (21005, 5), (21006, 6), (21007, 7)] {
        let mut state = held_state(id);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, id, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), Some(career), 2, &mut rng).unwrap();
        assert_eq!(exp, 4, "{id} pays -1 exp");
        let pick = state.pending_card_pick.clone().unwrap();
        assert!(!pick.candidates.is_empty(), "{id} open pick non-empty");
        for c in &pick.candidates {
            let info = cards.get(*c).unwrap();
            assert_eq!(info.career, Some(career), "{id} candidate {c} career");
            assert!(info.realm <= 2, "{id} candidate {c} realm <= level");
            assert_eq!(crate::cards::card_star(*c), 1, "{id} candidate {c} star 1");
        }
    }
    {
        let mut state = held_state(21004);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(3);
        use_with(&t, &mut state, 5, 21004, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), Some(4), 5, &mut rng).unwrap();
        let pick = state.pending_card_pick.clone().unwrap();
        let career4: Vec<i64> = pick.candidates.iter().copied()
            .filter(|c| cards.get(*c).and_then(|i| i.career) == Some(4)).collect();
        assert!(!career4.is_empty(), "21004 includes career-4 cards");
        assert_eq!(pick.candidates.len(), career4.len() + 6, "21004 adds 6 random");
        for c in &pick.candidates {
            assert!(cards.get(*c).and_then(|i| i.career).is_some(), "21004 all career");
        }
    }
}

#[test]
fn painter_extras_prefer_high_realms_within_the_current_realm_cap() {
    let t = tables();
    let cards = card_table();
    for (level, seed) in (3..=5).flat_map(|level| (0..12).map(move |seed| (level, seed))) {
        let mut state = held_state(21004);
        use_with(&t, &mut state, 9, 21004, &mut 100, &mut vec![], &mut 30, &mut [],
            None, Some(&cards), Some(1), level, &mut crate::offers::OfferRng::new(seed)).unwrap();
        let pick = state.pending_card_pick.unwrap();
        let extras: Vec<_> = pick.candidates.iter().map(|c| cards.get(*c).unwrap())
            .filter(|card| card.career != Some(4)).collect();
        assert_eq!(extras.len(), 6);
        assert!(extras.iter().all(|card| card.realm <= level && (level < 4 || card.realm >= 4)));
        assert_eq!(pick.candidates.len(), 3 * level as usize + 6);
    }
}

#[test]
fn pool_pickers_sample_and_remove_from_pool() {
    let t = tables();
    let cards = card_table();
    for id in [2007, 15023, 25002] {
        let mut state = held_state(id);
        let mut pool = pool_season10();
        let total0 = pool.remaining_total();
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(id as u64);
        use_with(&t, &mut state, 5, id, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
        assert_eq!(exp, 4, "{id} pays -1 exp");
        let pick = state.pending_card_pick.clone().unwrap();
        assert_eq!(pick.candidates.len(), 3, "{id} 3 random");
        assert_eq!(pick.remove_from_pool, id != 2007);
        assert_eq!(pool.remaining_total(), total0, "{id} sampling is copy-free");
        let chosen = pick.candidates[0];
        apply_card_pick(&mut state, 0, &mut hand, Some(&mut pool)).unwrap();
        assert_eq!(hand, vec![chosen]);
        assert_eq!(pool.remaining_total(), total0 - i64::from(id != 2007), "{id} remaining stock");
    }
}

#[test]
fn open_pool_pickers_list_current_pool() {
    let t = tables();
    let cards = card_table();
    {
        let mut state = held_state(15022);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 15022, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
        let pick = state.pending_card_pick.clone().unwrap();
        assert!(pick.remove_from_pool);
        assert!(!pick.candidates.is_empty());
        for c in &pick.candidates {
            let e = pool.entries.iter().find(|e| e.card_id == *c).unwrap();
            assert_eq!(e.sect, Some(2), "15022 sect");
        }
    }
    {
        let mut state = held_state(25001);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 25001, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
        let pick = state.pending_card_pick.clone().unwrap();
        assert_eq!(pick.candidates.len(), pool.entries.iter().filter(|e| e.remaining > 0 && e.min_realm <= 2 && e.sect == Some(2) && e.career.is_none()).count());
    }
    {
        let mut state = held_state(26004);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 26004, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 1, &mut rng).unwrap();
        let pick = state.pending_card_pick.clone().unwrap();
        assert!(!pick.candidates.is_empty());
        for c in &pick.candidates {
            assert_eq!(cards.realm(*c), 1, "26004 current realm");
        }
    }
    {
        let mut state = held_state(23047);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 23047, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 3, &mut rng).unwrap();
        let pick = state.pending_card_pick.clone().unwrap();
        assert_eq!(pick.candidates.len(), 3);
        for c in &pick.candidates {
            let e = pool.entries.iter().find(|e| e.card_id == *c).unwrap();
            assert!(e.min_realm == 3 || e.min_realm == 2, "23047 realm/prev");
        }
    }
}

#[test]
fn treasure_chest_samples_fixed_grades_including_hidden_items() {
    let t = tables();
    let cards = card_table();
    let mut seen = std::collections::BTreeSet::new();
    let mut rng = crate::offers::OfferRng::new(24);
    for _ in 0..128 {
        let mut state = held_state(15024);
        let mut hand = Vec::new();
        let mut exp = 1;
        use_with(&t, &mut state, 6, 15024, &mut 100, &mut hand, &mut exp, &mut [],
            None, Some(&cards), None, 3, &mut rng).unwrap();
        let pick = state.pending_card_pick.as_ref().unwrap();
        assert!(!pick.remove_from_pool);
        assert_eq!(exp, 0);
        let menu: std::collections::BTreeSet<_> = pick.candidates.iter().copied().collect();
        assert_eq!(menu.len(), 3);
        seen.extend(menu);
        let chosen = pick.candidates[0];
        apply_card_pick(&mut state, 0, &mut hand, None).unwrap();
        assert_eq!(hand, [chosen]);
    }
    assert_eq!(seen.len(), 15);
    for id in [10_033, 20_035, 9_000_024, 9_020_016, 9_020_021, 9_020_022, 2_010_014] {
        assert!(seen.contains(&id));
    }
    assert!(!seen.contains(&9_000_004) && !seen.contains(&2_020_015));
}

#[test]
fn other_career_and_refine_pickers() {
    let t = tables();
    let cards = card_table();
    for (id, foreign_card, count) in [(16003, 6_000_004, 4), (11001, 1_000_016, 7)] {
        let mut state = held_state(id);
        let mut pool = pool_season10();
        pool.unlock(2, Some(2), 3);
        // One foreign card in the live piles must not limit a generated offer to that name.
        pool.add_copies(foreign_card, 1, Some(&cards)).unwrap();
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, id, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), Some(2), 3, &mut rng).unwrap();
        let pick = state.pending_card_pick.clone().unwrap();
        assert!(!pick.remove_from_pool);
        assert_eq!(pick.candidates.len(), count);
        for c in &pick.candidates {
            let info = cards.get(*c).unwrap();
            if id == 16003 {
                assert!(info.career.is_some() && info.career != Some(2), "16003 other career");
            } else {
                assert_eq!(info.sect, Some(1));
            }
            assert!((2..=3).contains(&cards.realm(*c)), "{id} realm outside 2..=3");
        }
    }
    {
        let mut state = held_state(16019);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 16019, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), Some(1), 3, &mut rng).unwrap();
        let pick = state.pending_card_pick.clone().unwrap();
        assert!(!pick.candidates.is_empty());
        for c in &pick.candidates {
            assert_eq!(cards.get(*c).and_then(|i| i.career), Some(1), "16019 career");
            assert!(cards.realm(*c) <= 3, "16019 realm <= level");
        }
    }
    {
        let mut state = held_state(15024);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = Vec::new();
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 15024, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
        let pick = state.pending_card_pick.clone().unwrap();
        assert_eq!(pick.candidates.len(), 3);
        for c in &pick.candidates {
            let info = cards.get(*c).unwrap();
            assert!(
                cards.card_type(*c) == crate::cards::CARD_TYPE_REFINE || info.desc.contains("[炼化]"),
                "15024 refine predicate {c}"
            );
        }
    }
}

#[test]
fn owned_copy_pickers_grant_level1_copies() {
    let t = tables();
    let cards = card_table();
    let owned = 1000007;
    assert!(cards.contains(owned));
    {
        let mut state = held_state(24006);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = vec![owned];
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 24006, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
        assert_eq!(exp, 4);
        assert_eq!(life, 100);
        let pick = state.pending_card_pick.clone().unwrap();
        assert_eq!(pick.grant_star_override, Some(1));
        assert!(pick.candidates.contains(&owned));
        let n = hand.len();
        apply_card_pick(&mut state, 0, &mut hand, Some(&mut pool)).unwrap();
        assert_eq!(hand.len(), n + 1);
        assert_eq!(*hand.last().unwrap(), owned);
    }
    {
        let mut state = held_state(15019);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = vec![owned];
        let mut exp = 5;
        let mut grid = vec![];
        let mut rng = crate::offers::OfferRng::new(1);
        use_with(&t, &mut state, 5, 15019, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
        assert_eq!(exp, 4);
        assert_eq!(life, 94);
        let pick = state.pending_card_pick.clone().unwrap();
        assert!(pick.candidates.contains(&owned));
    }
    // No owned normal card: fail closed.
    {
        let mut state = held_state(24006);
        let mut pool = pool_season10();
        let mut life = 100;
        let mut hand = vec![];
        let mut exp = 5;
        let mut grid = vec![0];
        let mut rng = crate::offers::OfferRng::new(1);
        assert!(matches!(
            use_with(&t, &mut state, 5, 24006, &mut life, &mut hand, &mut exp, &mut grid,
                     Some(&mut pool), Some(&cards), None, 2, &mut rng),
            Err(GlobalError::IllegalAction(_))
        ));
        assert_eq!(exp, 5, "failed use does not pay");
    }
}

#[test]
fn transform_career_menu_can_return_the_same_card_after_payment() {
    let t = tables();
    let cards = card_table();
    for (source, mut expected) in [
        (3_000_001, vec![3_000_001, 3_000_002, 3_000_003]),
        (2_010_011, vec![2_010_010, 2_010_011, 2_010_012]),
    ] {
        let mut state = held_state(18005);
        let mut life = 100;
        let mut hand = vec![source];
        use_with(&t, &mut state, 12, 18005, &mut life, &mut hand, &mut 5, &mut [],
            None, Some(&cards), None, 5, &mut crate::offers::OfferRng::new(1)).unwrap();
        let menu = &state.pending_card_pick.as_ref().unwrap().candidates;
        let pos = menu.iter().position(|c| *c == source).unwrap();
        let mut actual = menu.clone();
        actual.sort_unstable();
        expected.sort_unstable();
        assert_eq!(actual, expected);
        assert!(hand.is_empty());
        apply_card_pick(&mut state, pos, &mut hand, None).unwrap();
        assert_eq!(hand, [source]);
        assert_eq!(life, 97);
    }
}

#[test]
fn picker_18005_sacrifices_rightmost_and_matches_type_star_realm() {
    let t = tables();
    let cards = card_table();
    let mut state = held_state(18005);
    let mut pool = pool_season10();
    let mut life = 100;
    let mut hand = vec![1000007];
    let mut exp = 5;
    let mut grid = vec![];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(&t, &mut state, 5, 18005, &mut life, &mut hand, &mut exp, &mut grid,
             Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
    assert_eq!(life, 97, "18005 pays op[0]=3");
    assert_eq!(exp, 5, "18005 has no exp cost");
    assert!(hand.is_empty(), "18005 lost the sacrificed card");
    let pick = state.pending_card_pick.clone().unwrap();
    assert!(!pick.candidates.is_empty());
    for c in &pick.candidates {
        let info = cards.get(*c).unwrap();
        assert_eq!(info.sect, Some(1), "18005 sect match");
        assert_eq!(crate::cards::card_star(*c), 1, "18005 star match");
        assert_eq!(cards.realm(*c), 1, "18005 realm match");
    }
    let mut state = held_state(18005);
    let mut life = 100;
    let mut hand: Vec<i64> = vec![];
    let mut exp = 5;
    let mut grid = vec![];
    let mut rng = crate::offers::OfferRng::new(1);
    assert!(matches!(
        use_with(&t, &mut state, 5, 18005, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 2, &mut rng),
        Err(GlobalError::IllegalAction(_))
    ));
}

#[test]
fn select_time_1900x_opens_fixed_pick_and_grants_next_round() {
    let t = tables();
    let cards = card_table();
    let mut state = XianMoState {
        npc_display: vec![(19, 1)],
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![19001, 19002, 19003, 19004],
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
        &t, &mut state, 1, 0, Some(&mut pool), Some(&cards), &mut hand, &[], &mut chance,
        &mut life, &mut extra_max_hp, &mut exp, 1, None,
    )
    .unwrap();
    assert_eq!(out, XianMoSelectOutcome::Strategy { id: 19001 });
    let pick = state.pending_card_pick.clone().unwrap();
    assert_eq!(pick.candidates, vec![282, 283, 284, 285]);
    apply_card_pick(&mut state, 1, &mut hand, Some(&mut pool)).unwrap();
    assert_eq!(hand, vec![283]);
}

#[test]
fn effect_round_7045_opens_wuxing_pick() {
    let t = tables();
    let cards = card_table();
    let mut state = XianMoState {
        npc_display: vec![],
        strategies: vec![XianMoSelection {
            id: 1,
            pendings: vec![7045, 2001, 2002, 2],
            selected: 7045,
        }],
        ..Default::default()
    };
    let mut pool = pool_season10();
    let mut hand = Vec::new();
    let mut grid = vec![0, 0, 0];
    let mut life = 100;
    let mut extra_max_hp = 0;
    let mut exp = 5;
    let mut chance = 3;
    let mut rng = crate::offers::OfferRng::new(1);
    fire_round_start(
        &t, &mut state, 3_000_001, 13, Some(&mut pool), Some(&cards), &mut hand, &mut grid,
        &mut life, &mut extra_max_hp, &mut exp, &mut chance, 5, None, &mut rng,
    )
    .unwrap();
    assert_eq!(exp, 4, "7045 pays -1 exp at effectRound");
    let pick = state.pending_card_pick.clone().unwrap();
    assert_eq!(pick.candidates, vec![373, 374, 375, 376, 377]);
    assert_eq!(state.counters.get(&7045), Some(&0));
    assert_eq!(state.temp_datas.get(&7045), Some(&1));
}


#[test]
fn effect_round_28002_opens_paid_personal_pool_pick_once() {
    let t = XianMoTables::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..").join(crate::tables::CONFIG_DIR)).unwrap();
    let cards = card_table();
    super::actions::check_selectable(&t, t.strategy(28002).unwrap()).unwrap();
    let mut state = held_state(28002);
    let mut pool = pool_season10();
    pool.unlock(2, Some(2), 4);
    let mut hand = Vec::new();
    let mut grid = vec![0; 3];
    let (mut life, mut hp, mut exp, mut chance) = (100, 0, 5, 3);
    let mut rng = crate::offers::OfferRng::new(1);
    let before = pool.remaining_for_seat(2, Some(2));
    for _ in 0..2 {
        fire_round_start(&t, &mut state, 2_000_004, 13, Some(&mut pool), Some(&cards),
            &mut hand, &mut grid, &mut life, &mut hp, &mut exp, &mut chance, 4, Some(2), &mut rng).unwrap();
    }
    assert_eq!((hp, exp, chance), (30, 5, 3));
    let pick = state.pending_card_pick.clone().unwrap();
    assert_eq!(pick.strategy_id, 28002);
    assert!(pick.remove_from_pool && !pick.candidates.is_empty());
    assert!(pick.candidates.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(pick.candidates.iter().all(|&id| cards.realm(id) <= 4));
    assert!(pick.candidates.iter().all(|id| before[id] > 0 && cards.get(*id).is_some_and(|c| c.desc.contains("再次行动") || c.desc.contains("身法"))));
    let chosen = apply_card_pick(&mut state, 0, &mut hand, Some(&mut pool)).unwrap();
    assert_eq!(hand, vec![chosen]);
    assert_eq!(pool.remaining_for_seat(2, Some(2))[&chosen], before[&chosen] - 1);
    assert!(state.pending_card_pick.is_none());
}

fn config(seed: u64) -> MatchConfig {
    MatchConfig {
        seed,
        season_mechanism: 10,
        roster: (0..8)
            .map(|i| ProfileId::new(2_000_004, 2 + (i % 4) as i64).unwrap())
            .collect(),
        max_rounds: 2,
    }
}

fn attached(seed: u64) -> MatchState {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(seed)).unwrap();
    m.attach(&mut tables).unwrap();
    m.phase = GamePhase::Arrange;
    m
}

fn hold(m: &mut MatchState, seat: usize, id: i64) {
    m.seats[seat].xian_mo.strategies = vec![XianMoSelection {
        id: 1,
        pendings: vec![id, 2001, 2002, 2],
        selected: id,
    }];
    m.seats[seat].xian_mo.temp_datas.insert(id, 0);
    m.seats[seat].xian_mo.counters.insert(id, 0);
}

#[test]
fn step_pick_lifecycle_and_pending_blocks_use() {
    let mut m = attached(8101);
    hold(&mut m, 0, 5003);
    let exp0 = m.seats[0].exp;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 5003 }).unwrap();
    assert_eq!(m.seats[0].exp, exp0 - 1);
    let pick = m.seats[0].xian_mo.pending_card_pick.clone().unwrap();
    assert_eq!(pick.candidates, vec![280, 281, 322]);
    assert!(matches!(
        m.step(0, GlobalAction::UseXianMo { strategy_id: 5003 }),
        Err(GlobalError::IllegalAction(_))
    ));
    assert!(m.seats[0].xian_mo.pending_card_pick.is_some());
    assert!(matches!(
        m.step(0, GlobalAction::PickXianMoCard { choice_index: 9 }),
        Err(GlobalError::IllegalAction(_))
    ));
    assert!(m.seats[0].xian_mo.pending_card_pick.is_some());
    let n = m.seats[0].hand.len();
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 1 }).unwrap();
    assert_eq!(m.seats[0].hand.len(), n + 1);
    assert_eq!(*m.seats[0].hand.last().unwrap(), 281);
    assert!(m.seats[0].xian_mo.pending_card_pick.is_none());
    let mut m2 = attached(8102);
    hold(&mut m2, 0, 5003);
    m2.phase = GamePhase::Battle;
    assert!(matches!(
        m2.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }),
        Err(GlobalError::WrongPhase { .. })
    ));
}

#[test]
fn step_5006_uses_last_opponent_grid() {
    let mut m = attached(8103);
    hold(&mut m, 0, 5006);
    let owned = 1000007;
    // No opponent grid yet: fail closed.
    m.seats[0].last_opponent_grid = vec![];
    assert!(matches!(
        m.step(0, GlobalAction::UseXianMo { strategy_id: 5006 }),
        Err(GlobalError::IllegalAction(_))
    ));
    m.seats[0].last_opponent_grid = vec![owned, 0];
    let exp0 = m.seats[0].exp;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 5006 }).unwrap();
    assert_eq!(m.seats[0].exp, exp0 - 1);
    let pick = m.seats[0].xian_mo.pending_card_pick.clone().unwrap();
    assert_eq!(pick.candidates, vec![owned]);
    let n = m.seats[0].hand.len();
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand.len(), n + 1);
    assert_eq!(*m.seats[0].hand.last().unwrap(), owned);
}

#[test]
fn play_round_auto_resolves_pending_with_plan_picks() {
    let mut m = attached(8104);
    m.config.max_rounds = 2;
    m.round = 1;
    for seat in &mut m.seats[1..8] {
        seat.eliminated = true;
    }
    m.seats[0].xian_mo.pending_card_pick = Some(PendingXianMoCardPick {
        strategy_id: 5003,
        candidates: vec![280, 281, 322],
        remove_from_pool: false,
        grant_star_override: None,
    });
    let mut plans: Vec<crate::global_env::SeatPlan> = vec![Default::default(); 8];
    plans[0].xianmo_card_picks = vec![2];
    let n = m.seats[0].hand.len();
    let report = m.play_round(&plans).unwrap();
    assert_eq!(report.invalid_actions, 0);
    assert!(m.seats[0].xian_mo.pending_card_pick.is_none());
    assert!(m.seats[0].hand.len() > n);
    assert!(m.seats[0].hand.contains(&322), "plan pick 2 grants 322");
    let mut m2 = attached(8105);
    m2.config.max_rounds = 2;
    m2.round = 1;
    for seat in &mut m2.seats[1..8] {
        seat.eliminated = true;
    }
    m2.seats[0].xian_mo.pending_card_pick = Some(PendingXianMoCardPick {
        strategy_id: 5003,
        candidates: vec![280, 281, 322],
        remove_from_pool: false,
        grant_star_override: None,
    });
    let plans: Vec<crate::global_env::SeatPlan> = vec![Default::default(); 8];
    let report = m2.play_round(&plans).unwrap();
    assert_eq!(report.invalid_actions, 0);
    assert!(m2.seats[0].hand.contains(&280), "default pick 0 grants 280");
}

#[test]
fn cooldown_pickers_gate_reuse() {
    let t = tables();
    let cards = card_table();
    let mut state = held_state(2007);
    let mut pool = pool_season10();
    let mut life = 100;
    let mut hand = Vec::new();
    let mut exp = 5;
    let mut grid = vec![];
    let mut rng = crate::offers::OfferRng::new(1);
    use_with(&t, &mut state, 5, 2007, &mut life, &mut hand, &mut exp, &mut grid,
             Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
    assert_eq!(state.counters.get(&2007), Some(&5));
    apply_card_pick(&mut state, 0, &mut hand, Some(&mut pool)).unwrap();
    let mut rng = crate::offers::OfferRng::new(1);
    assert!(matches!(
        use_with(&t, &mut state, 6, 2007, &mut life, &mut hand, &mut exp, &mut grid,
                 Some(&mut pool), Some(&cards), None, 2, &mut rng),
        Err(GlobalError::IllegalAction(_))
    ));
    use_with(&t, &mut state, 7, 2007, &mut life, &mut hand, &mut exp, &mut grid,
             Some(&mut pool), Some(&cards), None, 2, &mut rng).unwrap();
    assert_eq!(state.counters.get(&2007), Some(&7));
}

#[test]
fn breakthrough_resets_26004() {
    let mut m = attached(8106);
    hold(&mut m, 0, 26004);
    m.seats[0].xian_mo.counters.insert(26004, 1);
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![8];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].xian_mo.counters.get(&26004), Some(&0));
}

#[test]
fn blood_draws_reset_23047() {
    let mut m = attached(8107);
    hold(&mut m, 0, 23047);
    m.seats[0].xian_mo.counters.insert(23047, 1);
    m.seats[0].talents.push(114);
    m.seats[0].blood_damage_counter = 20;
    m.trigger_blood_damage(0, 10);
    assert_eq!(m.seats[0].blood_damage_counter, 2);
    assert_eq!(m.seats[0].xian_mo.counters.get(&23047), Some(&0));
}

#[test]
fn xiu_xing_grants_fire_once_at_next_round() {
    let mut m = attached(8108);
    m.round = 2;
    for seat in [1, 2] {
        m.seats[seat].xian_mo.strategies = vec![XianMoSelection {
            id: 1,
            pendings: vec![19001, 19002, 19003, 19004],
            selected: 19001,
        }];
        m.seats[seat].xian_mo.temp_datas.insert(19001, 0);
    }
    let life0 = m.seats[0].life;
    let life1 = m.seats[1].life;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].life, life0);
    assert_eq!(m.seats[1].life, life1 + 4);
    let life2 = m.seats[1].life;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[1].life, life2);
}

#[test]
fn xiu_xing_19001_to_19004_count_per_fresh_seat() {
    {
        let mut m = attached(8114);
        m.round = 2;
        for seat in [1usize, 2, 3] {
            hold(&mut m, seat, 19001);
        }
        hold(&mut m, 4, 19001);
        m.seats[4].eliminated = true;
        let life0 = m.seats[0].life;
        let (life1, life3, life4) = (m.seats[1].life, m.seats[3].life, m.seats[4].life);
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[0].life, life0, "non-holder gets no grant");
        assert_eq!(m.seats[1].life, life1 + 6, "3 alive fresh picks * op 2");
        assert_eq!(m.seats[3].life, life3 + 6, "every holder gains equally");
        assert_eq!(m.seats[4].life, life4, "eliminated seat never receives");
    }
    {
        let mut m = attached(8115);
        m.round = 2;
        for seat in [1usize, 2] {
            hold(&mut m, seat, 19002);
        }
        let chance1 = m.seats[1].chance;
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[1].chance, chance1 + 2, "2 alive fresh picks * op 1");
        assert_eq!(m.seats[2].chance, chance1 + 2);
    }
    {
        let mut m = attached(8116);
        m.round = 2;
        for seat in [1usize, 2] {
            hold(&mut m, seat, 19003);
        }
        let hp1 = m.seats[1].extra_max_hp;
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[1].extra_max_hp, hp1 + 2, "2 alive fresh picks * op 1");
    }
    {
        let mut m = attached(8117);
        m.round = 2;
        for seat in [1usize, 2] {
            hold(&mut m, seat, 19004);
        }
        let (exp1, hand1) = (m.seats[1].exp, m.seats[1].hand.len());
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[1].exp, exp1 - 2, "2 alive fresh picks * -1 exp");
        assert_eq!(m.seats[1].hand.len(), hand1 + 2, "2 alive fresh picks * 1 card");
        assert_eq!(&m.seats[1].hand[hand1..], &[5020003, 5020003]);
    }
}
