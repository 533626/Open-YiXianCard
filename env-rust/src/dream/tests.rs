use super::Action::*;
use super::*;

fn table() -> CardTable {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    CardTable::load(&path).unwrap()
}

const D: i64 = 1_000_067;
const C: i64 = 1_000_001;

fn next() -> Action {
    NextRound { level: None }
}
fn refine(card: i64) -> Action {
    Refine { card, result: None }
}

#[test]
fn real_catalog_all_dreams_follow_sect_and_realm_or_general_exploration() {
    let t = table();
    let mut counts = [0; 5];
    let mut transfers = 0;
    for id in t.names_by_id().into_keys().filter(|&id| dream(&t, id)) {
        let info = t.get(id).unwrap();
        let sect = info.sect.unwrap_or(0);
        counts[sect as usize] += 1;
        let mut s = Snapshot::start(sect.max(1), 0, 20, vec![C]);
        s.round = 12;
        for material in [C, 1_000_016, 1_000_026, 1_000_039, 1_000_042] {
            let level = t.realm(material);
            let target = id + 10_000 * (level - info.realm);
            s.slots = [id, material];
            let out = s.run(&t, &[Fuse]);
            if level != info.realm && dream(&t, target) && t.realm(target) == level {
                assert_eq!(out.unwrap().slots, [target, 0]);
                transfers += 1;
            } else {
                assert!(out.is_err(), "invalid transfer from {id} to {level}");
            }
        }
        s.slots = [0, 0];
        if sect == 0 {
            s.round = 13;
            let a = Explore {
                menu: vec![id],
                choice: id,
            };
            let after = s.run(&t, &[a]).unwrap();
            if id == FREE_CHOICE {
                assert_eq!((after.coral, after.hand), (3, vec![C]));
            } else {
                assert_eq!(after.hand, [C, id]);
            }
            assert!(s
                .run(
                    &t,
                    &[Transform {
                        card: C,
                        reward: id
                    }]
                )
                .is_err());
        } else {
            s.round = [1, 3, 5, 8, 12][info.realm as usize - 1];
            let a = Transform {
                card: C,
                reward: id,
            };
            let out = s.run(&t, std::slice::from_ref(&a)).unwrap();
            assert_eq!(out.hand, [id]);
            assert_eq!(out.drawn, [id]);
            assert_eq!((out.coral, out.exchanges), (1, 0));
            s.sect = sect % 4 + 1;
            assert!(s.run(&t, &[a]).is_err());
        }
    }
    assert_eq!(counts, [33, 100, 100, 100, 100]);
    assert_eq!(transfers, 1622);
}

#[test]
fn serialized_round_ten_script_preserves_all_snapshot_fields() {
    let t = table();
    let s: Snapshot = serde_json::from_value(serde_json::json!({
        "sect":1, "round":10, "level":4, "coral":3, "exp":10, "maxHp":80,
        "hand":[1000067,1000015,347,1000002], "slots":[0,0]
    }))
    .unwrap();
    let actions: Vec<Action> = serde_json::from_value(serde_json::json!([
        {"action":"store","card":1000067,"slot":0},
        {"action":"store","card":1000015,"slot":1},
        {"action":"fuse"}, {"action":"retrieve","slot":0},
        {"action":"explore","choice":347,"menu":[333,335]},
        {"action":"refine","card":347},
        {"action":"transform","card":1000002,"reward":1030067},
        {"action":"nextRound"}
    ]))
    .unwrap();
    let result = serde_json::to_value(s.run(&t, &actions).unwrap()).unwrap();
    assert_eq!(
        result,
        serde_json::json!({
            "sect":1, "round":11, "level":4, "coral":4, "exp":12, "maxHp":81,
            "hand":[1010067,1030067], "slots":[0,0], "drawn":[1030067],
            "ancient":false, "explored":false, "exchanges":0, "board":[], "buffs":{}
        })
    );
}

#[test]
fn storage_swaps_and_fusion_keep_the_dream_slot_and_cultivation() {
    let t = table();
    let mut s = Snapshot::start(1, 5, 20, vec![D, C, 1_000_016]);
    s.round = 3;
    let a = s
        .run(
            &t,
            &[
                Store { card: D, slot: 0 },
                Store { card: C, slot: 1 },
                Store {
                    card: 1_000_016,
                    slot: 1,
                },
                SwapSlots,
                Fuse,
            ],
        )
        .unwrap();
    assert_eq!((a.slots, a.exp, a.coral), ([0, D + 10_000], 7, 1));
    assert_eq!(a.hand, [C]);
    let b = a
        .run(
            &t,
            &[Store { card: C, slot: 0 }, Fuse, Retrieve { slot: 1 }],
        )
        .unwrap();
    assert_eq!((b.slots, b.exp, b.coral, b.hand), ([0, 0], 7, 0, vec![D]));
    assert_eq!(s.hand, [D, C, 1_000_016]);
    for action in [
        Store { card: D, slot: 2 },
        Store { card: 19, slot: 0 },
        Retrieve { slot: 0 },
        Retrieve { slot: 2 },
    ] {
        assert!(s.run(&t, &[action]).is_err());
    }
}

#[test]
fn fusion_rejects_same_locked_hidden_missing_and_unavailable_targets() {
    let t = table();
    let mut s = Snapshot::start(1, 0, 20, vec![]);
    for slots in [
        [0, D],
        [D, D],
        [C, C],
        [D, C],
        [D, 1_000_016],
        [D, 1_000_048],
        [D, 99_050_001],
        [347, C],
    ] {
        s.slots = slots;
        assert!(s.run(&t, &[Fuse]).is_err(), "{slots:?}");
    }
    s.round = 12;
    s.coral = 0;
    s.slots = [D, 1_000_016];
    assert!(s.run(&t, &[Fuse]).is_err());
    s.coral = 1;
    s.slots = [333, 1_000_042];
    assert_eq!(s.run(&t, &[Fuse]).unwrap().slots, [10333, 0]);
}

#[test]
fn transformation_and_ordinary_exchange_have_distinct_costs_and_draw_history() {
    let t = table();
    let mut s = Snapshot::start(1, 0, 20, vec![19, 99_000_001, 347]);
    s.exchanges = 1;
    assert!(s
        .run(
            &t,
            &[Transform {
                card: 19,
                reward: D
            }]
        )
        .is_err());
    assert!(s
        .run(
            &t,
            &[Transform {
                card: 347,
                reward: D + 10_000
            }]
        )
        .is_err());
    let a = s
        .run(
            &t,
            &[
                Transform {
                    card: 99_000_001,
                    reward: D,
                },
                next(),
            ],
        )
        .unwrap();
    assert_eq!((a.exchanges, a.coral, a.max_hp), (1, 2, 20));
    assert_eq!(a.hand, [19, 347, D]);
    let restored: Snapshot = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
    assert!(restored
        .run(
            &t,
            &[Transform {
                card: 347,
                reward: D
            }]
        )
        .is_err());
    let b = restored
        .run(
            &t,
            &[
                next(),
                Transform {
                    card: D,
                    reward: D + 10_000,
                },
                Exchange {
                    card: 347,
                    reward: C,
                },
            ],
        )
        .unwrap();
    assert_eq!(b.hand, [19, D + 10_000, C]);
    assert_eq!(
        (b.drawn.clone(), b.exchanges, b.max_hp, b.coral),
        (vec![D, D + 10_000], 0, 22, 2)
    );
    assert!(b
        .run(
            &t,
            &[Exchange {
                card: D + 10_000,
                reward: C
            }]
        )
        .is_err());
    assert!(s
        .run(
            &t,
            &[Exchange {
                card: 347,
                reward: 999_999_999
            }]
        )
        .is_err());
}

#[test]
fn exploration_is_once_per_milestone_and_overflow_expires_before_income() {
    let t = table();
    let mut s = Snapshot::start(1, 1, 20, vec![347]);
    let choose = |choice| Explore {
        menu: vec![333, 385],
        choice,
    };
    for round in 1..=17 {
        s.round = round;
        if matches!(round, 10 | 13 | 16) {
            let a = s.run(&t, &[choose(333)]).unwrap();
            assert_eq!(a.hand, [347, 333]);
            assert!(a.run(&t, &[choose(347)]).is_err());
            assert!(s.run(&t, &[choose(384)]).is_err());
            assert!(s
                .run(
                    &t,
                    &[Explore {
                        menu: vec![D],
                        choice: 347
                    }]
                )
                .is_err());
        } else {
            assert!(s.run(&t, &[choose(347)]).is_err());
        }
    }
    s.round = 10;
    s.coral = 3;
    let a = s.run(&t, &[choose(347), refine(347)]).unwrap();
    assert!(a.hand.is_empty());
    assert_eq!((a.exp, a.coral, a.max_hp), (2, 5, 21));
    let b = a.run(&t, &[next()]).unwrap();
    assert_eq!((b.explored, b.round, b.coral, b.max_hp), (false, 11, 4, 23));
    assert_eq!(b.run(&t, &[next()]).unwrap().max_hp, 24);
}

#[test]
fn refinement_receipts_upgrade_the_grid_and_grant_next_battle_buffs() {
    let t = table();
    let mut s = Snapshot::start(1, 0, 20, vec![384, 385]);
    s.board = vec![C, 2_010_001];
    let upgrade = |grid_index| Refine {
        card: 384,
        result: Some(RefineResult::Upgrade { grid_index }),
    };
    assert!(s.run(&t, &[refine(384)]).is_err());
    assert!(s.run(&t, &[upgrade(0)]).is_err());
    let mut a = s.run(&t, &[upgrade(1), refine(385)]).unwrap();
    assert_eq!(a.board, [C, 2_020_001]);
    assert_eq!(
        (a.buffs[&10012], a.buffs[&20078], a.exp, a.max_hp),
        (3, 1, 2, 22)
    );
    a.hand.push(384);
    assert!(a.run(&t, &[refine(384)]).is_ok());
}

#[test]
fn other_sect_dream_draws_validate_all_four_cards_before_debit() {
    let t = table();
    for (card, correct) in [(386, 4_000_038), (10_386, 4_000_045)] {
        let s = Snapshot::start(1, 5, 20, vec![card]);
        let grant = |cards| Refine {
            card,
            result: Some(RefineResult::Cards { cards }),
        };
        assert!(s.run(&t, &[refine(card)]).is_err());
        for cards in [
            vec![correct; 3],
            vec![correct + 10_000; 4],
            vec![1_000_039; 4],
            vec![C; 4],
            vec![333; 4],
        ] {
            assert!(s.run(&t, &[grant(cards)]).is_err());
        }
        let a = s.run(&t, &[grant(vec![correct; 4])]).unwrap();
        assert_eq!((a.hand, a.exp, a.max_hp), (vec![correct; 4], 2, 21));
    }
}

#[test]
fn ancient_uses_player_level_free_fusion_and_no_automatic_coral_or_feedback() {
    let t = table();
    let mut s = Snapshot::start(1, 3, 20, vec![D, 347]);
    s.ancient = true;
    s.exchanges = 1;
    s.round = 10;
    s.coral = 0;
    s.slots = [1_000_016, D];
    assert!(s.run(&t, &[Fuse]).is_err());
    assert!(s
        .run(
            &t,
            &[Explore {
                menu: vec![333],
                choice: 347
            }]
        )
        .is_err());
    assert!(s.run(&t, &[Transform { card: D, reward: D }]).is_err());
    let a = s.run(&t, &[NextRound { level: Some(2) }, Fuse]).unwrap();
    assert_eq!((a.slots, a.coral, a.unlocked()), ([0, D + 10_000], 0, 2));
    let b = a
        .run(
            &t,
            &[
                refine(347),
                Transform {
                    card: D,
                    reward: D + 10_000,
                },
                Exchange {
                    card: D + 10_000,
                    reward: C,
                },
                next(),
            ],
        )
        .unwrap();
    assert_eq!(
        (b.coral, b.max_hp, b.exchanges, b.hand),
        (0, 20, 0, vec![C])
    );
}

#[test]
fn inconsistent_snapshots_and_invalid_batches_do_not_partially_apply() {
    let t = table();
    let mut s = Snapshot::start(1, 3, 20, vec![D]);
    let a = s.clone();
    assert!(s.run(&t, &[refine(D), refine(D)]).is_err());
    assert_eq!(a, s);
    s.drawn = vec![D, D];
    assert!(s.run(&t, &[]).is_err());
    s.drawn = vec![C];
    assert!(s.run(&t, &[]).is_err());
    s.drawn.clear();
    s.slots = [0, 999_999_999];
    assert!(s.run(&t, &[]).is_err());
    s.slots = [0, 0];
    s.max_hp = i64::MAX;
    assert!(s.run(&t, &[refine(D)]).is_err());
}

fn assert_dream_invariants(s: &Snapshot, base_exp: i64, fused: i64) {
    assert!(s.coral >= 0 && s.exchanges >= 0);
    assert!((1..=5).contains(&s.unlocked()));
    if s.explored {
        assert!(!s.ancient && matches!(s.round, 10 | 13 | 16));
    }
    let occupied = s.slots.iter().filter(|&&id| id != 0).count() as i64;
    assert_eq!(s.exp, base_exp + occupied + fused);
    let unique: std::collections::BTreeSet<i64> = s.drawn.iter().copied().collect();
    assert_eq!(unique.len(), s.drawn.len());
}

#[test]
fn prop_dream_state_machine_invariants_and_batch_atomicity() {
    let t = table();
    let materials = [C, 1_000_016, 1_000_026, 1_000_039, 1_000_042];
    for seed_idx in 0..24_u64 {
        let mut st = seed_idx.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1);
        let mut pick = |n: usize| -> usize {
            st = st.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((st >> 32) as usize) % n
        };
        let mut s = Snapshot::start(1, 4, 30, vec![D, C, 1_000_016, 1_000_026, 347]);
        s.ancient = seed_idx % 2 == 1;
        s.exchanges = 2;
        let mut fused = 0_i64;
        for _ in 0..48 {
            assert_dream_invariants(&s, 4, fused);
            let prev = s.clone();
            match pick(8) {
                0 if !s.hand.is_empty() => {
                    let card = s.hand[pick(s.hand.len())];
                    let slot = pick(2);
                    s = s.run(&t, &[Store { card, slot }]).unwrap();
                }
                1 if s.slots[0] != 0 || s.slots[1] != 0 => {
                    let slot = if s.slots[0] != 0 { 0 } else { 1 };
                    s = s.run(&t, &[Retrieve { slot }]).unwrap();
                }
                2 => s = s.run(&t, &[SwapSlots]).unwrap(),
                3 => {
                    if let Ok(next_s) = s.run(&t, &[Fuse]) {
                        fused += 1;
                        s = next_s;
                    }
                }
                4 if s.coral > 0 && !s.hand.is_empty() => {
                    let reward = D + 10_000 * (s.unlocked() - 1);
                    let card = s.hand[pick(s.hand.len())];
                    if let Ok(next_s) = s.run(&t, &[Transform { card, reward }]) {
                        assert_eq!(next_s.drawn.len(), prev.drawn.len() + 1);
                        s = next_s;
                    }
                }
                5 if !s.ancient && !s.explored && matches!(s.round, 10 | 13 | 16) => {
                    let choice = if pick(2) == 0 { FREE_CHOICE } else { 333 };
                    s = s.run(&t, &[Explore { menu: vec![333, 385], choice }]).unwrap();
                    assert!(s.explored);
                }
                6 if s.exchanges > 0 => {
                    if let Some(&card) = s.hand.iter().find(|&&id| dream(&t, id)) {
                        let reward = materials[pick(materials.len())];
                        s = s.run(&t, &[Exchange { card, reward }]).unwrap();
                    }
                }
                _ => {
                    let next_lv = (s.level + 1).min(5);
                    s = s.run(&t, &[NextRound { level: Some(next_lv) }]).unwrap();
                    assert!(!s.explored);
                    assert_eq!(s.drawn, prev.drawn);
                    if !s.ancient {
                        assert_eq!(s.coral, prev.coral.min(3) + 1);
                        assert_eq!(s.max_hp, prev.max_hp + (prev.coral - 3).max(0));
                    } else {
                        assert_eq!((s.coral, s.max_hp), (prev.coral, prev.max_hp));
                    }
                }
            }
            // Batch atomicity: valid op followed by invalid op must leave state untouched.
            assert!(s.run(&t, &[SwapSlots, Retrieve { slot: 2 }]).is_err());
        }
        assert_dream_invariants(&s, 4, fused);
    }
}
