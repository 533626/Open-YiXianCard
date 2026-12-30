use super::Action::{Breakthrough, Daoyun, Exchange, Fuse, NextRound, Receive, Select};
use super::*;

const C: i64 = 1_000_001;
const R2: i64 = 1_000_015;
const R4: i64 = 1_000_039;
const R5: i64 = 1_000_042;

fn talents() -> &'static TalentTable {
    static TALENTS: std::sync::OnceLock<TalentTable> = std::sync::OnceLock::new();
    TALENTS.get_or_init(|| {
        TalentTable::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../shared/data/talent-archive.json"),
        )
        .unwrap()
    })
}

fn table() -> CardTable {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    CardTable::load(&path).unwrap()
}

fn select(id: i64) -> Action {
    Select {
        menu: vec![id],
        choice: id,
        historical: matches!(id, 15 | 210 | 420),
    }
}
fn state(t: &CardTable, id: i64) -> Snapshot {
    Snapshot::start((id / 100).max(1), 100, BTreeMap::new())
        .run(t, talents(), &[select(id)])
        .unwrap()
}
fn round() -> Action {
    NextRound { income: 0 }
}
fn advance(id: i64, rewards: Vec<i64>) -> Action {
    Breakthrough {
        menu: vec![],
        choice: id,
        refreshed: false,
        rewards,
    }
}
fn exchange(card: i64, reward: i64, candidates: &[i64]) -> Action {
    Exchange {
        card,
        reward,
        candidates: candidates.to_vec(),
    }
}
fn battle(board: &[i64], facts: Battle) -> Action {
    Action::Battle {
        board: board.to_vec(),
        facts,
    }
}

#[test]
fn all_122_branches_life_targets_and_menus() {
    let t = table();
    let mut counts = [0; 7];
    let mut disabled = vec![];
    for r in (1..=425).filter_map(rule) {
        counts[r.kind as usize] += 1;
        let s = state(&t, r.id);
        assert_eq!((s.selected, s.life), (Some(r.id), 100 + r.life_delta));
        assert!(s.run(&t, talents(), &[select(r.id)]).is_err());
        if r.weight == 0 {
            disabled.push(r.id);
        }
        if r.kind == Kind::Talent {
            assert_eq!(s.guaranteed_talents(&t), r.targets);
        } else {
            assert!(r.targets.iter().all(|&i| t.contains(i)));
        }
        if r.sect > 0 {
            assert!(!r.eligible(r.sect % 4 + 1, true));
        }
    }
    assert_eq!(counts, [27, 34, 23, 20, 5, 9, 4]);
    assert_eq!(disabled, [1, 15, 210, 420]);
    for sect in 1..=4 {
        assert_eq!(weights(sect).len(), 46);
        assert!(!weights(sect).contains_key(&1));
    }
    let s = Snapshot::start(1, 100, BTreeMap::new());
    for (menu, choice) in [
        (vec![], 1),
        (vec![1, 1], 1),
        (vec![1, 201], 1),
        (vec![1, 15], 15),
        (vec![1, 2, 3, 4, 5], 3),
        (vec![1, 2], 8),
    ] {
        assert!(s
            .run(
                &t,
                talents(),
                &[Select {
                    menu,
                    choice,
                    historical: false
                }]
            )
            .is_err());
    }
    assert_eq!(
        s.run(
            &t,
            talents(),
            &[Select {
                menu: vec![1, 109, 4, 2],
                choice: 109,
                historical: false
            }]
        )
        .unwrap()
        .life,
        96
    );
}

#[test]
fn all_specializations_and_secrets_use_the_actual_families_once() {
    let t = table();
    for r in (1..=425)
        .filter_map(rule)
        .filter(|r| matches!(r.kind, Kind::Add | Kind::Specialize))
    {
        let mut s = state(&t, r.id);
        if (17..=23).contains(&r.id) {
            assert!(s.career.is_none() && s.pool.is_empty());
            s = s.run(&t, talents(), &[round(), round()]).unwrap();
            assert_eq!(s.career, Some([1, 2, 4, 3, 5, 6, 7][(r.id - 17) as usize]));
        }
        if r.id == 3 {
            assert_eq!(s.pool.len(), 12);
            assert!(s
                .pool
                .keys()
                .all(|&id| t.realm(id) <= 5 && t.get(id).unwrap().subcategory == 3));
        } else if matches!(r.id, 10 | 11 | 110 | 113 | 207 | 410) {
            assert!(s.pool.is_empty());
        } else {
            assert_eq!(s.pool.len(), r.targets.len());
            assert!(r.targets.iter().all(|id| s.pool[id] == r.count));
        }
    }
    for (id, yes, no) in [
        (10, R4, R5),
        (11, R5, R4),
        (110, 1_000_063, R2),
        (113, 1_000_032, C),
        (207, 4_000_011, 4_000_004),
        (207, 4_000_045, 4_000_034),
        (410, 10_000_024, 10_000_014),
    ] {
        let s = Snapshot::start((id / 100).max(1), 100, [(yes, 2), (no, 1)].into());
        let a = s.run(&t, talents(), &[select(id)]).unwrap();
        assert_eq!(a.pool[&yes], 2 + rule(id).unwrap().count);
        assert_eq!(a.pool[&no], 1);
    }
}

#[test]
fn all_27_talent_paths_match_both_tiers_and_aggregate_limited_picks() {
    let t = table();
    for r in (1..=425)
        .filter_map(rule)
        .filter(|r| r.kind == Kind::Talent)
    {
        let mut s = state(&t, r.id);
        for tier in 0..4 {
            let target = r.targets[tier % r.targets.len()] + tier as i64 * 10_000;
            let menu = s.guaranteed_talents(&t);
            let active = r.count == 0 || tier < (r.count as usize);
            assert_eq!(menu.contains(&target), active);
            let reward = match r.id {
                14 => vec![[R2, 1_000_026, R4, R5][tier]],
                105 => vec![R2],
                109 => vec![1_000_019],
                112 => vec![1_000_017],
                409 => vec![10_000_014],
                _ => vec![],
            };
            s = s.run(&t, talents(), &[advance(target, reward)]).unwrap();
            assert_eq!(s.effective_counter, r.count.min((tier + 1) as i64));
            if matches!(r.id, 4 | 119) {
                assert!(s.waive_life);
                assert_eq!(
                    s.waived_life,
                    if r.id == 4 {
                        [4, 6, 8, 10]
                    } else {
                        [4, 8, 9, 10]
                    }[tier]
                );
            }
        }
        assert!(s.guaranteed_talents(&t).is_empty());
        assert!(s.run(&t, talents(), &[advance(1, vec![])]).is_err());
        if matches!(r.id, 105 | 109 | 112 | 409) {
            assert_eq!((s.exp, s.hand.len()), (-4, 4));
        }
        if r.id == 212 {
            assert_eq!(s.max_hp, 16);
        }
    }
}

#[test]
fn talent_menu_refresh_cost_floor_and_pick_only_modifiers() {
    let t = table();
    let mut s = state(&t, 1);
    let refresh = Breakthrough {
        menu: vec![5],
        choice: 5,
        refreshed: true,
        rewards: vec![],
    };
    let a = s
        .run(&t, talents(), &[refresh.clone(), advance(5, vec![])])
        .unwrap();
    assert_eq!((a.exchanges, a.refresh_talent_levels), (1, [2].into()));
    s.refresh_talent_levels.insert(2);
    assert!(s.run(&t, talents(), &[refresh]).is_err());
    let mut s = state(&t, 4);
    s.life = 2;
    let a = s.run(&t, talents(), &[advance(59, vec![])]).unwrap();
    assert_eq!((a.waived_life, a.life), (1, 2));
    let b = a.run(&t, talents(), &[advance(5, vec![])]).unwrap();
    assert_eq!(
        (b.waive_life, b.waived_life, b.effective_counter),
        (false, 0, 1)
    );
    assert!(b.run(&t, talents(), &[advance(10059, vec![])]).is_err());
    assert!(b
        .run(
            &t,
            talents(),
            &[Breakthrough {
                menu: vec![5],
                choice: 5,
                refreshed: false,
                rewards: vec![]
            }]
        )
        .is_err());
    let s = state(&t, 14);
    assert!(s.run(&t, talents(), &[advance(56, vec![C])]).is_err());
    assert!(s
        .run(&t, talents(), &[advance(56, vec![R2, C])])
        .unwrap()
        .hand
        .is_empty());
    for (id, pick) in [(105, 69), (109, 55), (112, 16), (409, 143)] {
        assert!(state(&t, id)
            .run(&t, talents(), &[advance(pick, vec![C])])
            .is_err());
    }
    for (life, expected) in [(30, 39), (31, 31)] {
        let mut s = state(&t, 220);
        s.life = life;
        assert_eq!(
            s.run(&t, talents(), &[advance(72, vec![])]).unwrap().life,
            expected
        );
    }
    for (p, after) in [(7, (7, 0)), (8, (0, 2))] {
        let mut s = state(&t, 413);
        s.physique = p;
        let a = s.run(&t, talents(), &[advance(150, vec![])]).unwrap();
        assert_eq!((a.physique, a.exp), after);
    }
    for (i, id) in [7_000_016, 7_000_018, 7_000_059, 7_000_031, 7_000_023]
        .into_iter()
        .enumerate()
    {
        let mut s = state(&t, 316);
        s.board = vec![id];
        assert_eq!(s.guaranteed_talents(&t), [128, 73 + i as i64]);
    }
    assert!(state(&t, 2).increased_chance_draws());
    assert_eq!(state(&t, 8).exp_requirement(18), 15);
    let mut s = state(&t, 9);
    s.exchanges = 8;
    assert_eq!(
        s.run(&t, talents(), &[NextRound { income: 3 }])
            .unwrap()
            .exchanges,
        5
    );
}

#[test]
fn all_23_daoyun_offers_preserve_observed_cloud_swords_and_round_15_upgrade() {
    let t = table();
    for r in (1..=425)
        .filter_map(rule)
        .filter(|r| r.kind == Kind::Daoyun)
    {
        let mut s = state(&t, r.id);
        if r.id == 108 {
            assert!(s.daoyun_menu(&t, &[R4, 1_000_040]).is_err());
            let menu = vec![C, R5, R4];
            assert_eq!(s.daoyun_menu(&t, &menu).unwrap(), menu);
        } else {
            let a = s
                .run(
                    &t,
                    talents(),
                    &[Daoyun {
                        menu: vec![C, r.targets[0]],
                    }],
                )
                .unwrap();
            assert_eq!(a.dao_menu, [r.targets, &[C]].concat());
            if r.id == 313 {
                s.round = 15;
                assert_eq!(s.daoyun_menu(&t, &[C, 7_000_066]).unwrap(), [7_010_066, C]);
            }
        }
    }
    assert_eq!(
        state(&t, 214).daoyun_menu(&t, &[]).unwrap(),
        [4_000_027, 4_000_060]
    );
}

#[test]
fn all_four_fusions_consume_actual_materials_and_return_one_star_at_most_the_limit() {
    let t = table();
    for id in [124, 225, 324, 425] {
        let mut s = state(&t, id);
        let r = rule(id).unwrap();
        let a = r.targets[0] + 10_000;
        let b = r.targets[1];
        let action = Fuse {
            first: b,
            second: a,
        };
        assert!(s.run(&t, talents(), std::slice::from_ref(&action)).is_err());
        for _ in 0..r.count {
            s.hand.extend([a, b]);
            s = s.run(&t, talents(), std::slice::from_ref(&action)).unwrap();
        }
        assert_eq!(s.hand, vec![r.targets[2]; r.count as usize]);
        s.hand.extend([a, b]);
        assert!(s.run(&t, talents(), &[action]).is_err());
    }
}

#[test]
fn all_nine_trials_trigger_on_the_incoming_realm_next_round_only() {
    let t = table();
    let cases = [
        (
            16,
            vec![],
            Battle {
                chases: 3,
                ..Battle::default()
            },
        ),
        (122, vec![213, 1_000_019], Battle::default()),
        (
            123,
            vec![],
            Battle {
                peak_anima: 5,
                ..Battle::default()
            },
        ),
        (
            223,
            vec![],
            Battle {
                peak_hexagram: 3,
                ..Battle::default()
            },
        ),
        (224, vec![4_000_004; 4], Battle::default()),
        (
            322,
            vec![],
            Battle {
                enemy_max_hp_lost: 16,
                ..Battle::default()
            },
        ),
        (
            323,
            vec![],
            Battle {
                healing: 12,
                ..Battle::default()
            },
        ),
        (
            423,
            vec![],
            Battle {
                peak_agility: 10,
                ..Battle::default()
            },
        ),
        (
            424,
            vec![],
            Battle {
                peak_debuffs: 8,
                ..Battle::default()
            },
        ),
    ];
    for (id, board, b) in cases {
        let mut s = state(&t, id);
        let r = rule(id).unwrap();
        let target = r.targets[0];
        let hit = if t.realm(target) == 4 { R4 } else { R5 };
        s.exchanges = 4;
        s.level = 5;
        s.pool = [(hit, 3), (C, 1)].into();
        s.hand = vec![R2; 4];
        let record = battle(&board, b);
        let s = s
            .run(&t, talents(), &[exchange(R2, hit, &[]), record.clone()])
            .unwrap();
        assert!(s.run(&t, talents(), std::slice::from_ref(&record)).is_err());
        assert!(s.run(&t, talents(), &[exchange(R2, hit, &[])]).is_err());
        assert_eq!(s.trial_round, 2);
        let late = s
            .run(&t, talents(), &[round(), round(), exchange(R2, hit, &[])])
            .unwrap();
        assert_eq!(late.effective_counter, 0);
        let mut a = s
            .run(
                &t,
                talents(),
                &[
                    round(),
                    exchange(R2, C, &[]),
                    exchange(R2, hit, &[]),
                    exchange(R2, hit, &[]),
                ],
            )
            .unwrap();
        assert_eq!(a.hand, [hit, C, target, hit]);
        assert_eq!(
            (
                a.pool[&hit],
                a.exchanges,
                a.trial_round,
                a.effective_counter
            ),
            (0, 0, 0, 1)
        );
        a.effective_counter = r.count;
        assert_eq!(a.run(&t, talents(), &[record]).unwrap().trial_round, 0);
    }
}

#[test]
fn prioritized_exchanges_use_unlocked_stock_or_optional_external_outcomes() {
    let t = table();
    let job = 2_000_001;
    let mut s = state(&t, 7);
    s.exchanges = 2;
    s.pool = [(C, 1), (job, 3), (R2, 1)].into();
    s.hand = vec![C, job];
    assert!(s.run(&t, talents(), &[exchange(C, job, &[])]).is_err());
    assert!(s.run(&t, talents(), &[exchange(C, R2, &[])]).is_err());
    let a = s
        .run(&t, talents(), &[exchange(C, C, &[]), exchange(C, job, &[])])
        .unwrap();
    assert_eq!((a.pool[&C], a.pool[&job]), (0, 2));
    let mut s = state(&t, 12);
    s.exchanges = 3;
    s.hand = vec![C; 3];
    let a = s
        .run(&t, talents(), &[advance(5, vec![]), round()])
        .unwrap();
    let menu = [C, R2];
    assert!(a.run(&t, talents(), &[exchange(C, C, &menu)]).is_err());
    let b = a
        .run(
            &t,
            talents(),
            &[
                exchange(C, R2, &menu),
                exchange(C, R2, &menu),
                exchange(C, C, &menu),
            ],
        )
        .unwrap();
    assert_eq!(
        (b.hand, b.exchanges, b.prefer_realm_count),
        (vec![R2, R2, C], 0, 0)
    );
    let mut s = state(&t, 24);
    s.exchanges = 4;
    s.hand = vec![C; 4];
    let s = s
        .run(&t, talents(), &[Receive { card: R2 + 10_000 }])
        .unwrap();
    let menu = [R2, R4];
    assert!(s.run(&t, talents(), &[exchange(C, R2, &menu)]).is_err());
    let a = s
        .run(
            &t,
            talents(),
            &[exchange(C, R4, &menu), exchange(C, R2, &[R2, R5]), round()],
        )
        .unwrap();
    assert!(a.run(&t, talents(), &[exchange(C, R2, &[R2, R5])]).is_err());
    assert!(a.run(&t, talents(), &[exchange(C, R2, &menu)]).is_ok());
}

#[test]
fn single_element_321_constrains_both_sources_only_after_a_qualifying_battle() {
    let t = table();
    let old = 7_010_073;
    let metal = 7_000_035;
    let wood = 7_000_018;
    let mut s = state(&t, 321);
    assert_eq!(s.pool[&7_000_073], 8);
    s.level = 5;
    s.hand = vec![old];
    s.exchanges = 1;
    s.pool.extend([(wood, 1), (metal, 1)]);
    let a = s
        .run(
            &t,
            talents(),
            &[
                battle(&[0, C, metal, 7_000_016], Battle::default()),
                round(),
            ],
        )
        .unwrap();
    for menu in [vec![], vec![metal, wood]] {
        assert!(a.run(&t, talents(), &[exchange(old, wood, &menu)]).is_err());
        let b = a
            .run(&t, talents(), &[exchange(old, metal, &menu)])
            .unwrap();
        assert_eq!(
            (b.exchanges, b.pool[&metal], b.hand),
            (0, i64::from(!menu.is_empty()), vec![metal])
        );
    }
    assert!(a
        .run(&t, talents(), &[exchange(old, wood, &[wood])])
        .is_err());
    assert!(a
        .run(&t, talents(), &[round(), exchange(old, wood, &[])])
        .is_ok());
    assert!(s
        .run(
            &t,
            talents(),
            &[
                battle(&[metal, wood], Battle::default()),
                round(),
                exchange(old, wood, &[])
            ]
        )
        .is_ok());
}

#[test]
fn same_serialized_merge_and_exchange_sequences_restore_expected_state() {
    let t = table();
    let actions = |json| serde_json::from_value::<Vec<Action>>(json).unwrap();
    let s = Snapshot {
        hand: vec![1_010_046, 1_020_038],
        ..Snapshot::start(1, 100, BTreeMap::new())
    };
    let script = actions(serde_json::json!([
        {"action":"select","choice":124,"menu":[1,101,124,105]},
        {"action":"fuse","first":1020038,"second":1010046}
    ]));
    let a = s.run(&t, talents(), &script).unwrap();
    assert_eq!(
        (a.life, a.hand, a.effective_counter, a.seen),
        (106, vec![48], 1, [48, 1_000_038, 1_000_046].into())
    );
    let s = Snapshot {
        hand: vec![7_000_073],
        exchanges: 1,
        ..Snapshot::start(3, 100, [(7_000_002, 1), (7_000_009, 1)].into())
    };
    let script = actions(serde_json::json!([
        {"action":"select","choice":321,"menu":[1,321]},
        {"action":"battle","board":[7000001,0,7000035]},
        {"action":"nextRound"},{"action":"exchange","card":7000073,"reward":7000002}
    ]));
    let a = s.run(&t, talents(), &script[..2]).unwrap();
    let restored: Snapshot = serde_json::from_value(serde_json::to_value(a).unwrap()).unwrap();
    let b = restored.run(&t, talents(), &script[2..]).unwrap();
    assert_eq!(
        (b.round, b.exchanges, b.life, b.hand, b.last_battle),
        (2, 0, 100, vec![7_000_002], 1)
    );
    assert_eq!(
        (b.pool[&7_000_073], b.pool[&7_000_009], b.pool[&7_000_002]),
        (8, 1, 0)
    );
    assert_eq!(b.seen, [7_000_001, 7_000_002, 7_000_035, 7_000_073].into());
}

#[test]
fn talent_menus_distinguish_real_tiers_from_singletons_and_variants() {
    let t = table();
    let pick = |choice, menu| Breakthrough {
        choice,
        menu,
        refreshed: false,
        rewards: vec![],
    };
    let s = state(&t, 2);
    for menu in [vec![53, 53], vec![53, 10_053]] {
        assert!(s.run(&t, talents(), &[pick(53, menu)]).is_err());
    }
    let a = s.run(&t, talents(), &[pick(53, vec![53])]).unwrap();
    for choice in [10_053, 53, 14, 20_094] {
        assert!(a
            .run(&t, talents(), &[pick(choice, vec![10_053, 14, 20_094])])
            .is_ok());
    }
    assert!(a
        .run(&t, talents(), &[pick(14, vec![14, 53, 10_053])])
        .is_err());
    let s = state(&t, 1);
    for variant in [20_093, 30_094, 20_095, 30_096, 50_109] {
        assert!(s
            .run(&t, talents(), &[pick(variant, vec![variant])])
            .is_ok());
    }
}

#[test]
fn reject_unknown_talents_missing_guarantees_and_heart_swords_of_any_grade() {
    let t = table();
    let s = state(&t, 101);
    for (choice, menu) in [(9999, vec![]), (5, vec![5]), (70, vec![5, 70, 9999])] {
        assert!(s
            .run(
                &t,
                talents(),
                &[Breakthrough {
                    menu,
                    choice,
                    refreshed: false,
                    rewards: vec![]
                }]
            )
            .is_err());
    }
    let s = s
        .run(
            &t,
            talents(),
            &[Breakthrough {
                menu: vec![5, 70],
                choice: 5,
                refreshed: false,
                rewards: vec![],
            }],
        )
        .unwrap();
    assert_eq!(s.guaranteed_talents(&t), [10070]);
    for id in [19, 10_019, 20_019] {
        assert!(s.exchange_candidates(&t, id, &[C]).is_err());
    }
}

#[test]
fn branch_9_stacks_talent_6_cap_and_rejects_bad_rewards_and_stale_boards() {
    let t = table();
    // Major #2: Branch 9 stacks Talent 6 (变换之道) storage cap bonus on top of base 1.
    let mut s = state(&t, 9);
    s = s.run(&t, talents(), &[advance(6, vec![])]).unwrap();
    assert_eq!(s.exchange_cap_bonus, 6);
    s.exchanges = 10;
    let next = s.run(&t, talents(), &[NextRound { income: 2 }]).unwrap();
    assert_eq!(next.exchanges, 1 + 6 + 1 + 2);
    let s2 = next.run(&t, talents(), &[advance(10006, vec![])]).unwrap();
    assert_eq!(s2.exchange_cap_bonus, 14);
    let mut s2_cap = s2;
    s2_cap.exchanges = 20;
    assert_eq!(
        s2_cap
            .run(&t, talents(), &[NextRound { income: 0 }])
            .unwrap()
            .exchanges,
        1 + 14 + 1
    );

    // Major #3: 105/109/112/409 reject 2★/3★ cards and out-of-season S9/S10 cards.
    for (bid, pick, bad_cards) in [
        (105, 69, &[1_010_015, 1_020_042, 1_000_091, 1_000_104][..]),
        (109, 55, &[1_010_019, 1_000_089, 1_000_101][..]),
        (112, 16, &[1_010_017, 1_020_017][..]),
        (409, 143, &[10_010_014, 10_000_093, 10_000_105][..]),
    ] {
        let base_s = state(&t, bid);
        for &bad in bad_cards {
            assert!(
                base_s.run(&t, talents(), &[advance(pick, vec![bad])]).is_err(),
                "branch {bid} must reject invalid reward {bad}"
            );
        }
    }

    // Major #4: Branch 1 does not grant +1 exchange if refresh_talent_levels already contains level.
    let mut s1 = state(&t, 1);
    s1.refresh_talent_levels.insert(2);
    let after = s1.run(&t, talents(), &[advance(5, vec![])]).unwrap();
    assert_eq!(after.exchanges, 0);

    // Minor #1: exchange_candidates rejects card == 0 (普通攻击).
    assert!(s1.exchange_candidates(&t, 0, &[C]).is_err());

    // Minor #2: Branch 321 does not trigger from a round-1 pre-battle board.
    let mut s321 = state(&t, 321);
    s321.level = 5;
    s321.board = vec![7_000_035];
    let cands = s321
        .exchange_candidates(&t, 7_000_073, &[7_000_035, 7_000_018])
        .unwrap();
    assert_eq!(cands, [7_000_035, 7_000_018]);

    // Minor #3: run() rejects non-base pool keys and dirty unselected state.
    let mut bad_pool = state(&t, 1);
    bad_pool.pool.insert(1_010_001, 2);
    assert!(bad_pool.run(&t, talents(), &[]).is_err());
    let mut dirty = Snapshot::start(1, 100, BTreeMap::new());
    dirty.prefer_realm_count = 1;
    assert!(dirty.run(&t, talents(), &[]).is_err());

    // Minor #4: Branch 14 caps rewards by talent.other_params[1] and rejects 2★ draws;
    // daoyun_menu rejects duplicate observed ids.
    let s14 = state(&t, 14);
    assert!(s14.run(&t, talents(), &[advance(56, vec![R2, C, C, C, C, C, C])]).is_err());
    assert!(s14.run(&t, talents(), &[advance(56, vec![1_010_015])]).is_err());
    let s108 = state(&t, 108);
    assert!(s108.daoyun_menu(&t, &[R4, R5, R4]).is_err());
}

fn assert_fate_invariants(s: &Snapshot, branch_id: i64) {
    let r = rule(branch_id).unwrap();
    assert!(s.last_battle <= s.round);
    assert!(s.exchanges >= 0 && s.prefer_realm_count >= 0);
    assert!(s.trial_round == 0 || s.trial_round == s.round || s.trial_round == s.round + 1);
    if s.trial_round > 0 {
        assert_eq!(r.kind, Kind::Trial);
    }
    if r.count > 0 && matches!(r.kind, Kind::Fusion | Kind::Trial) {
        assert!(s.effective_counter <= r.count);
    }
    if (17..=23).contains(&branch_id) {
        assert_eq!(s.career.is_some(), s.round >= 2);
    }
    assert!(s.refresh_talent_levels.iter().all(|&lv| lv <= s.level));
}

#[test]
fn prop_fate_branch_state_machine_invariants_and_atomicity() {
    let t = table();
    let branches = [1_i64, 2, 9, 12, 16, 17, 124];
    for (idx, &bid) in branches.iter().enumerate() {
        let mut st = (idx as u64 + 1).wrapping_mul(0xD1B5_4A32_D192_ED03);
        let mut pick = |n: usize| -> usize {
            st = st.wrapping_mul(2862933555777941757).wrapping_add(3037000493);
            ((st >> 33) as usize) % n
        };
        let mut s = Snapshot::start(1, 100, [(C, 4), (R2, 4), (R4, 4)].into());
        s.hand = vec![C, 1_000_046, 1_000_038];
        s.exchanges = 2;
        s = s.run(&t, talents(), &[select(bid)]).unwrap();
        for _ in 0..24 {
            assert_fate_invariants(&s, bid);
            let prev = s.clone();
            if s.last_battle == s.round {
                assert!(s.run(&t, talents(), &[battle(&[C], Battle::default())]).is_err());
                let income = (pick(2)) as i64;
                s = s.run(&t, talents(), &[NextRound { income }]).unwrap();
                assert!(!s.exchanged_this_round);
                if bid == 9 {
                    let cap = 1 + prev.exchange_cap_bonus;
                    assert_eq!(s.exchanges, prev.exchanges.min(cap) + 1 + income);
                }
                continue;
            }
            match pick(5) {
                0 if s.level < 5 => {
                    let refreshed = bid == 1 && pick(2) == 0 && !s.refresh_talent_levels.contains(&(s.level + 1));
                    let choice = if bid == 9 && pick(2) == 0 { 6 } else { 5 };
                    let act = Breakthrough { menu: vec![], choice, refreshed, rewards: vec![] };
                    if let Ok(ns) = s.run(&t, talents(), &[act]) {
                        assert_eq!(ns.level, prev.level + 1);
                        if bid == 12 {
                            assert_eq!(ns.prefer_realm_count, 2);
                        }
                        s = ns;
                    }
                }
                1 if bid == 124 => {
                    let act = Fuse { first: 1_000_046, second: 1_000_038 };
                    if let Ok(ns) = s.run(&t, talents(), &[act]) {
                        assert_eq!(ns.effective_counter, prev.effective_counter + 1);
                        s = ns;
                    }
                }
                2 if s.exchanges > 0 && !s.hand.is_empty() => {
                    let card = s.hand[0];
                    let reward = if s.trial_round == s.round { R2 } else { C };
                    if let Ok(ns) = s.run(&t, talents(), &[exchange(card, reward, &[reward])]) {
                        assert_eq!(ns.exchanges, prev.exchanges - 1);
                        assert!(ns.exchanged_this_round);
                        s = ns;
                    }
                }
                3 => {
                    let facts = Battle { chases: if pick(2) == 0 { 3 } else { 0 }, ..Battle::default() };
                    s = s.run(&t, talents(), &[battle(&[C], facts)]).unwrap();
                    assert_eq!(s.last_battle, s.round);
                }
                _ => {
                    let income = (pick(2)) as i64;
                    s = s.run(&t, talents(), &[NextRound { income }]).unwrap();
                }
            }
            assert!(prev.seen.is_subset(&s.seen));
            assert!(s.run(&t, talents(), &[Receive { card: C }, Receive { card: 999_999_999 }]).is_err());
        }
        assert_fate_invariants(&s, bid);
    }
}
