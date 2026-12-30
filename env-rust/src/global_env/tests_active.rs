#[test]
fn passive_learned_cards_keep_their_wire_shape_and_pay_once() {
    let mut template = audit_s10(9464, Some(1_000_002));
    template.seats[0].xian_mo.strategies.clear();
    for id in [30006, 38001] {
        for (level, auto) in [(1, false), (5, false), (5, true)] {
            let mut m = template.clone();
            m.phase = GamePhase::Arrange;
            m.round = 1;
            m.seats[0].level = level;
            m.seats[0].exp = 70;
            m.seats[0].hand.clear();
            push_xianmo(&mut m, 1, id, 0);
            if auto {
                let s = &mut m.seats[0];
                s.xian_mo.suan_ni = Some(s.xian_mo.strategies[0].clone());
                m.round = 2;
                m.xianmo_round_start().unwrap();
            } else {
                m.step(0, GlobalAction::SelectXianMo { choice_index: 0 })
                    .unwrap();
            }
            let learned = if id == 30006 {
                m.seats[0].xian_mo.temp_arr_datas[&id].clone()
            } else {
                vec![m.seats[0].xian_mo.temp_datas[&id]]
            };
            let table = m.cards.clone().unwrap();
            if id == 30006 {
                assert_eq!(
                    learned.iter().map(|&c| table.realm(c)).collect::<Vec<_>>(),
                    [3, 4, 5]
                );
            }
            for realm in level..=5 {
                let s = &mut m.seats[0];
                if realm != level {
                    s.xian_mo
                        .grant_learned_cards(id, realm, Some(&table), &mut s.exp, &mut s.hand);
                }
                let due = learned
                    .iter()
                    .copied()
                    .filter(|&c| table.realm(c) <= realm)
                    .collect::<Vec<_>>();
                assert_eq!(s.hand, due, "{id} realm {realm}");
                if id == 30006 {
                    assert_eq!(s.xian_mo.temp_arr_datas[&id], learned);
                    assert_eq!(s.xian_mo.temp_datas[&id], (1 << due.len()) - 1);
                    assert_eq!(s.exp, 70);
                } else {
                    assert_eq!(s.xian_mo.temp_datas[&id], learned[0]);
                    if due.is_empty() {
                        assert!(!s.xian_mo.temp_arr_datas.contains_key(&id));
                    } else {
                        assert_eq!(s.xian_mo.temp_arr_datas[&id], [1]);
                    }
                    assert_eq!(s.exp, 70 - due.len() as i64);
                }
                let exp = s.exp;
                s.xian_mo
                    .grant_learned_cards(id, realm, Some(&table), &mut s.exp, &mut s.hand);
                assert_eq!(s.hand, due);
                assert_eq!(s.exp, exp);
            }
        }
    }
}

#[test]
fn fumo_and_switch_effect_catalog_reaches_the_battle_fixture() {
    let mut template = audit_s10(9462, Some(1_000_001));
    template.seats[0].xian_mo.strategies.clear();
    let tables = template.xianmo.as_ref().unwrap();
    let mut seen = [0; 2];
    for row in tables.strategies.iter().filter(|r| r.is_available) {
        let switch = match row.category.as_str() {
            "FuMo" => false,
            "SwitchEffect" => true,
            _ => continue,
        };
        seen[usize::from(switch)] += 1;
        let id = row.id;
        let mut m = template.clone();
        m.round = 1;
        m.phase = GamePhase::Arrange;
        m.seats[0].grid = vec![0; 8];
        push_xianmo(&mut m, 1, id, 0);
        let hp = m.seats[0].extra_max_hp;
        let exp = m.seats[0].exp;
        let stock = m.pools[0].as_ref().unwrap().remaining_total();
        m.step(0, GlobalAction::SelectXianMo { choice_index: 0 })
            .unwrap();
        assert_eq!(m.seats[0].xian_mo.temp_datas[&id], 0, "{id}");
        if id == 5001 {
            let pick = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap();
            assert_eq!(pick.strategy_id, id);
            let card = pick.candidates[0];
            assert_eq!(m.seats[0].exp, exp - 1);
            m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 })
                .unwrap();
            assert_eq!(m.seats[0].hand.last(), Some(&card));
            assert_eq!(m.pools[0].as_ref().unwrap().remaining_total(), stock);
        }
        if (35001..=35003).contains(&id) {
            assert_eq!(
                m.seats[0].extra_max_hp,
                hp + if id == 35001 { 10 } else { 30 }
            );
        }
        let expected = if switch {
            let action = GlobalAction::UseXianMo { strategy_id: id };
            m.seats[0].level = 3;
            if id == 30003 {
                assert!(m.step(0, action.clone()).is_err());
                m.seats[0].level = 4;
            }
            m.step(0, action.clone()).unwrap();
            m.step(0, action.clone()).unwrap();
            assert_eq!(m.seats[0].xian_mo.temp_datas[&id], 0);
            m.step(0, action).unwrap();
            1
        } else {
            for grid in 0..=8 {
                let valid = match id {
                    13008 => (2..8).contains(&grid),
                    13021 => (6..8).contains(&grid),
                    13022 | 13023 => grid < 6,
                    _ => grid < 8,
                };
                let act = GlobalAction::SelectFuMoGrid {
                    strategy_id: id,
                    grid,
                    effect: None,
                };
                assert_eq!(m.step(0, act).is_ok(), valid, "{id} grid {grid}");
            }
            if matches!(id, 13022 | 13023) {
                5
            } else {
                7
            }
        };
        if let Some(due) = row.effect_round {
            m.round = due - 1;
            m.xianmo_round_start().unwrap();
            assert!(!m.seats[0].xian_mo.counters.contains_key(&id), "{id}");
            m.round = due;
            m.xianmo_round_start().unwrap();
            assert_eq!(m.seats[0].xian_mo.counters.get(&id), Some(&0), "{id}");
        }
        if id == 30005 {
            m.step(
                0,
                GlobalAction::SelectFuMoGrid {
                    strategy_id: id,
                    grid: 0,
                    effect: Some(6),
                },
            )
            .unwrap();
        }
        m.phase = GamePhase::Battle;
        let p = m
            .build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1)
            .unwrap()
            .players
            .p1;
        assert!(p.xian_mo_strategies.contains(&id));
        assert_eq!(p.xian_mo_temp_datas[&id.to_string()], expected, "{id}");
        if id == 30005 {
            assert_eq!(p.xian_mo_temp_arr_datas["30005"], [6]);
        }
    }
    assert_eq!(seen, [34, 2]);
}

#[test]
fn fumo_auto_selection_applies_landing_rewards_once() {
    let mut template = audit_s10(9463, Some(1_000_001));
    template.seats[0].xian_mo.strategies.clear();
    for (id, gain) in [(5001, 0), (30005, 0), (35001, 10), (35002, 30), (35003, 30)] {
        let mut m = template.clone();
        push_xianmo(&mut m, 1, id, 0);
        let s = &mut m.seats[0];
        s.xian_mo.suan_ni = Some(s.xian_mo.strategies[0].clone());
        let (exp, hp) = (s.exp, s.extra_max_hp);
        for round in [2, 3] {
            m.round = round;
            m.xianmo_round_start().unwrap();
            let s = &m.seats[0];
            assert_eq!(s.extra_max_hp, hp + gain, "{id}");
            if id == 5001 {
                assert_eq!(s.exp, exp - 1);
                assert_eq!(
                    s.xian_mo.pending_card_pick.as_ref().unwrap().strategy_id,
                    id
                );
            }
            if id == 30005 {
                assert_eq!(s.xian_mo.temp_arr_datas[&id], [0]);
            }
        }
    }
}

#[test]
fn active_strategy_catalog_accepts_current_manual_uses_and_enforces_limits() {
    let templates =
        [1_000_001, 2_000_001, 3_000_001, 4_000_001].map(|ch| audit_s10(9450, Some(ch)));
    let tables = templates[0].xianmo.as_ref().unwrap();
    let mut seen = [0; 2];
    let mut errors = Vec::new();
    for row in tables.strategies.iter().filter(|r| r.is_available) {
        let cd = match row.category.as_str() {
            "ActiveCountable" => false,
            "ActiveCoolDown" => true,
            _ => continue,
        };
        seen[usize::from(cd)] += 1;
        let id = row.id;
        let mut m = templates[row.sect.unwrap_or(1) as usize - 1].clone();
        m.round = 14;
        m.phase = GamePhase::Arrange;
        push_xianmo(&mut m, 14, id, 0);
        let s = &mut m.seats[0];
        s.career_id = Some(1);
        s.level = if id == 30028 { 2 } else { 5 };
        s.talents = vec![19, 66, 10066, 20066, 30066];
        s.life = 45;
        s.exp = 90;
        s.last_opponent_grid = vec![1_000_001];
        s.xian_mo.wujian_learned = vec![1_000_001];
        s.xian_mo.wins_23052 = 4;
        s.grid = vec![7_000_009, 1_000_026, 2_000_001, 1_000_042, 0, 0, 0, 0];
        s.hand = vec![12, 9_000_003, 216, 1_000_001, 2_000_001];
        let action = GlobalAction::UseXianMo { strategy_id: id };
        if let Err(e) = m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }) {
            errors.push((id, format!("select: {e}")));
            continue;
        }
        if id == 7044 {
            assert_eq!(m.seats[0].xian_mo.counters[&7044], 11);
        }
        if let Err(e) = m.step(0, action.clone()) {
            errors.push((id, e.to_string()));
            continue;
        }
        if crate::xian_mo::is_picker_id(id) {
            if let Err(e) = m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }) {
                errors.push((id, format!("pick: {e}")));
                continue;
            }
        }
        let v = &mut m.seats[0].xian_mo;
        assert!(v.pending_card_pick.is_none(), "{id}");
        assert_eq!(
            v.counters.get(&id).copied(),
            Some(if cd {
                14
            } else if id == 23052 {
                0
            } else {
                1
            }),
            "{id}"
        );
        if let Some(n) = row.count_param {
            if !cd {
                v.counters.insert(id, n);
            }
            assert!(
                matches!(m.step(0, action), Err(GlobalError::IllegalAction(_))),
                "{id}"
            );
        }
    }
    assert_eq!(seen, [120, 41]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn active_gifts_include_secret_swords_and_starred_refine_cards() {
    let template = audit_s10(9457, Some(1_000_001));
    let mut saw_secret = false;
    let mut saw_starred = false;
    for seed in 0..24 {
        let mut m = template.clone();
        m.config.seed = seed;
        m.phase = GamePhase::Arrange;
        m.round = 8;
        m.seats[0].level = 3;
        hold_xianmo(&mut m, 0, 7136);
        push_xianmo(&mut m, 6, 15024, 15024);
        let stock = m.pools[0].as_ref().unwrap().remaining_total();
        m.step(0, GlobalAction::UseXianMo { strategy_id: 7136 })
            .unwrap();
        let card = *m.seats[0].hand.last().unwrap();
        let info = m.cards.as_ref().unwrap().get(card).unwrap();
        assert!(info.name.contains("狂剑") && info.realm <= 3);
        saw_secret |= info.subcategory == crate::cards::SUBCAT_MISHU;
        assert_eq!(m.pools[0].as_ref().unwrap().remaining_total(), stock);
        m.step(0, GlobalAction::UseXianMo { strategy_id: 15024 })
            .unwrap();
        let menu = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap();
        saw_starred |= menu
            .candidates
            .iter()
            .any(|&c| crate::cards::card_star(c) > 1);
    }
    assert!(saw_secret && saw_starred);
}

#[test]
fn active_jade_pot_returns_after_scheduled_cards() {
    let template = audit_s10(9460, Some(4_000_001));
    for (id, source, scheduled) in [
        (7041, 10_000_105, vec![82]),
        (15016, 10_000_043, vec![46, 46]),
        (25008, 7_000_066, vec![46, 46]),
    ] {
        let mut m = template.clone();
        m.phase = GamePhase::Arrange;
        m.round = 11;
        m.seats[0].level = 5;
        hold_xianmo(&mut m, 0, 26005);
        push_xianmo(&mut m, 3, id, id);
        m.seats[0].hand = vec![source];
        m.step(0, GlobalAction::UseXianMo { strategy_id: 26005 }).unwrap();
        m.round = 12;
        m.xianmo_round_start().unwrap();
        assert!(m.seats[0].hand.is_empty());
        m.round = 13;
        m.xianmo_round_start().unwrap();
        m.xianmo_round_start().unwrap();
        let mut expected = scheduled;
        expected.push(source + 10_000);
        assert_eq!(m.seats[0].hand, expected, "strategy {id}");
        assert_eq!(m.seats[0].xian_mo.temp_datas[&26005], 0);
    }
}

#[test]
fn active_delayed_upgrades_use_the_recorded_return_card() {
    let template = audit_s10(9458, Some(2_000_001));
    for (id, source, stored, ret, delay) in [
        (7075, 10_012, 20_012, 20_012, 1),
        (26005, 2_010_001, 2_010_001, 2_020_001, 2),
        (26005, 9_020_003, 9_020_003, 9_020_003, 2),
    ] {
        let mut m = template.clone();
        m.phase = GamePhase::Arrange;
        m.round = 12;
        hold_xianmo(&mut m, 0, id);
        m.seats[0].hand = vec![source];
        m.step(0, GlobalAction::UseXianMo { strategy_id: id })
            .unwrap();
        assert_eq!(m.seats[0].xian_mo.temp_datas[&id], stored);
        assert!(m.seats[0].hand.is_empty());
        m.round += delay;
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[0].hand, [ret]);
        assert_eq!(m.seats[0].xian_mo.temp_datas[&id], 0);
    }
}

#[test]
fn active_refine_counts_record_the_first_seven_uses() {
    let template = audit_s10(9459, None);
    for id in [22001, 22002, 22003] {
        let mut m = template.clone();
        m.phase = GamePhase::Arrange;
        m.round = 9;
        m.seats[0].hand = vec![1_000_001; 8];
        hold_xianmo(&mut m, 0, id);
        m.step(0, GlobalAction::UseXianMo { strategy_id: id })
            .unwrap();
        for n in 1..=8 {
            m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
            assert_eq!(m.seats[0].xian_mo.temp_datas[&id], n.min(7));
        }
    }
}

#[test]
fn active_3013_stacks_without_increasing_destiny() {
    let mut m = audit_s10(9454, None);
    hold_xianmo(&mut m, 0, 3013);
    m.phase = GamePhase::Arrange;
    m.round = 14;
    for _ in 0..2 {
        m.step(0, GlobalAction::UseXianMo { strategy_id: 3013 })
            .unwrap();
    }
    m.phase = GamePhase::Battle;
    let board = m
        .build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1)
        .unwrap();
    let p = board.players.p1;
    assert_eq!(p.permanent_buff_temp_datas["10060"], 20);
    assert_eq!(p.permanent_buff_temp_datas["20078"], 2);
    assert_eq!(p.last_round_life, Some(m.seats[0].life));
}

#[test]
fn active_scrolls_deliver_on_breakthrough_without_granting_twice() {
    let template = audit_s10(9455, Some(1_000_001));
    for id in [10001, 10003] {
        for immediate in [true, false] {
            let mut m = template.clone();
            m.phase = GamePhase::Arrange;
            m.round = 6;
            m.seats[0].level = if immediate { 5 } else { 1 };
            m.seats[0].exp = 80;
            hold_xianmo(&mut m, 0, id);
            m.step(0, GlobalAction::UseXianMo { strategy_id: id })
                .unwrap();
            let card = m.seats[0]
                .xian_mo
                .pending_card_pick
                .as_ref()
                .unwrap()
                .candidates[0];
            let realm = m.cards.as_ref().unwrap().realm(card);
            let stock = audit_pool_copies(&m, card);
            m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 })
                .unwrap();
            if !immediate {
                assert_eq!(m.seats[0].xian_mo.temp_datas[&id], card);
                assert_eq!(m.seats[0].exp, 80);
                assert!(!m.seats[0].hand.contains(&card));
                m.phase = GamePhase::TalentSelect;
                m.seats[0].level = realm - 1;
                m.seats[0].talent_candidates = vec![66];
                m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
                    .unwrap();
            }
            assert_eq!(
                m.seats[0].xian_mo.temp_datas[&id],
                if !immediate && id == 10001 { card } else { 0 }
            );
            assert!(m.seats[0].xian_mo.scroll_pending_grants.is_empty());
            assert_eq!(m.seats[0].exp, 79);
            assert!(m.seats[0].hand.contains(&card));
            m.round = 7;
            m.xianmo_round_start().unwrap();
            assert_eq!(m.seats[0].hand.iter().filter(|&&c| c == card).count(), 1);
            assert_eq!(
                audit_pool_copies(&m, card),
                stock + if id == 10001 { 5 } else { 0 }
            );
        }
    }
}

#[test]
fn s10_picker_three_star_scroll_grant_and_draw_preserve_grade_but_count_one_family() {
    let template = audit_s10(3002, Some(2_000_004));
    for immediate in [true, false] {
        let mut m = template.clone();
        m.phase = GamePhase::Arrange;
        m.round = 8;
        audit_unlock(&mut m, 2, Some(1), if immediate { 5 } else { 3 });
        m.seats[0].exp = 60;
        m.seats[0].hand.clear();
        hold_xianmo(&mut m, 0, 10001);
        crate::xian_mo::picker::open_static_pick(&mut m.seats[0].xian_mo, 10001, vec![4_020_119]);
        m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }).unwrap();
        if !immediate {
            assert_eq!(m.seats[0].exp, 60);
            assert!(m.seats[0].hand.is_empty());
            audit_unlock(&mut m, 2, Some(1), 5);
            m.round += 1;
            m.xianmo_round_start().unwrap();
        }
        assert_eq!(m.seats[0].xian_mo.temp_datas[&10001], if immediate { 0 } else { 4_020_119 });
        assert_eq!(m.seats[0].hand, [4_020_119]);
        assert_eq!(m.seats[0].exp, 59);
        assert!(m.seats[0].xian_mo.scroll_pending_grants.is_empty());
        let pool = m.pools[0].as_mut().unwrap();
        assert_eq!(pool.remaining_for_seat(2, Some(1))[&4_000_119], 5);
        assert!(!pool.remaining_for_seat(2, Some(1)).contains_key(&4_020_119));
        assert_eq!(pool.draw_by_card_id(4_000_119, 5), Some(4_020_119));
        pool.add_copies(4_000_119, 2, m.cards.as_deref()).unwrap();
        assert_eq!(pool.remaining_for_seat(2, Some(1))[&4_000_119], 6);
        assert_eq!(pool.draw_by_card_id(4_020_119, 5), Some(4_020_119));
        assert_eq!(pool.draw_by_card_id(4_000_119, 5), Some(4_000_119));
        // Deleting a specific grade debits that grade first before the 1-star sibling.
        pool.delete_by_card_id(4_020_119, 3);
        assert_eq!(pool.remaining_for_seat(2, Some(1))[&4_000_119], 1);
        assert_eq!(pool.draw_by_card_id(4_020_119, 5), Some(4_000_119));
        pool.delete_by_card_id(4_000_119, i64::MAX);
        assert_eq!(pool.remaining_for_seat(2, Some(1))[&4_000_119], 0);
        assert_eq!(pool.draw_by_card_id(4_020_119, 5), None);
    }
}

#[test]
fn s10_picker_npc40_adds_five_more_even_if_s9_card_already_in_own_stock() {
    let mut m = audit_s10(3004, Some(1_000_001));
    m.phase = GamePhase::Arrange;
    m.round = 12;
    audit_unlock(&mut m, 1, Some(1), 5);
    let card = 1_000_098;
    m.pools[0].as_mut().unwrap().add_copies(card, 2, m.cards.as_deref()).unwrap();
    assert_eq!(audit_pool_copies(&m, card), 2);
    hold_xianmo(&mut m, 0, 40003);
    crate::xian_mo::picker::open_static_pick(&mut m.seats[0].xian_mo, 40003, vec![card]);
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }).unwrap();
    assert_eq!(audit_pool_copies(&m, card), 7);
    assert_eq!(m.seats[0].hand.last(), Some(&card));
    assert_eq!(m.seats[0].xian_mo.temp_datas[&40003], 0);
    assert_eq!(m.seats[0].xian_mo.temp_arr_datas[&40003], [card]);
}

#[test]
fn s10_picker_npc40_injection_uses_live_rotation_not_hidden_flag() {
    let template = audit_s10(3003, Some(2_000_004));
    // 星弈•劫争 (S9), 星弈•连 (S10), 星弈•双飞燕 (special), and 星弈•飞 (common).
    for (card, special) in [(4_000_094, true), (4_000_104, false), (53, true), (4_000_038, false)] {
        for rotated in [false, true] {
            let mut m = template.clone();
            m.phase = GamePhase::Arrange;
            m.round = 8;
            m.seats[0].xian_mo.wanxiang_rotated = rotated;
            m.seats[0].exp = 60;
            m.seats[0].hand.clear();
            hold_xianmo(&mut m, 0, 40007);
            crate::xian_mo::picker::open_static_pick(&mut m.seats[0].xian_mo, 40007, vec![card]);
            let stock = audit_pool_copies(&m, card);
            m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }).unwrap();
            assert_eq!(m.seats[0].xian_mo.temp_datas[&40007], card);
            assert_eq!(m.seats[0].xian_mo.temp_arr_datas[&40007], [card]);
            let add = special ^ (rotated && matches!(card, 4_000_094 | 4_000_104));
            let expected = stock + if add { 5 } else { 0 };
            assert_eq!(audit_pool_copies(&m, card), expected);
            m.seats[0].level = 5;
            m.round += 1;
            m.xianmo_round_start().unwrap();
            assert_eq!(m.seats[0].hand, [card]);
            assert_eq!(m.seats[0].exp, 59);
            assert_eq!(audit_pool_copies(&m, card), expected);
            assert_eq!(m.seats[0].xian_mo.temp_datas[&40007], 0);
            assert_eq!(m.seats[0].xian_mo.temp_arr_datas[&40007], [card]);
        }
    }
}

#[test]
fn active_16023_prefers_unlocked_high_realms_without_consuming_stock() {
    for level in 1..=5 {
        let mut m = audit_s10(9456, Some(1_000_001));
        m.phase = GamePhase::Arrange;
        m.round = 1;
        m.seats[0].level = level;
        m.seats[0].hand = vec![2_000_001, 2_000_003];
        hold_xianmo(&mut m, 0, 16023);
        m.seats[0].xian_mo.seen_base_cards.clear();
        let before = m.pools[0].as_ref().unwrap().remaining_total();
        m.step(0, GlobalAction::UseXianMo { strategy_id: 16023 })
            .unwrap();
        assert_eq!(m.seats[0].hand[0], 2_000_001);
        let granted = m.seats[0].hand[1];
        assert_eq!(crate::cards::card_star(granted), 2);
        let realm = m.cards.as_ref().unwrap().realm(granted);
        assert!(realm <= level && (level < 3 || realm >= 3));
        let s = &mut m.seats[0];
        s.xian_mo.note_seen(&s.hand, &s.grid);
        assert!(s.xian_mo.seen_base_cards.contains(&2_000_003));
        assert!(!s.xian_mo.seen_base_cards.contains(&crate::cards::base_id(granted)));
        assert_eq!(m.pools[0].as_ref().unwrap().remaining_total(), before);
    }
}

#[test]
fn scroll_repick_checks_183_without_repeating_31049() {
    for (body, bonus) in [(55, 1), (54, 0)] {
        let mut m = audit_s10(9452, Some(4_000_004));
        m.phase = GamePhase::Arrange;
        hold_xianmo(&mut m, 0, 10002);
        push_xianmo(&mut m, 2, 31049, 31049);
        let s = &mut m.seats[0];
        s.level = 5;
        s.talents = vec![183, 184, 186, 185, 30008];
        s.physique_noheal = body;
        s.exp = 34;
        s.life = 60;
        let (hp, chance, count) = (s.extra_max_hp, s.chance, s.hand.len());
        m.step(0, GlobalAction::UseXianMo { strategy_id: 10002 }).unwrap();
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![187];
        assert!(m.step(0, GlobalAction::SelectTalent { choice_index: 1 }).is_err());
        assert!(m.seats[0].xian_mo.scroll_repick_pending);
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        let s = &m.seats[0];
        assert_eq!((s.level, s.exp, s.life, s.chance), (5, 32, 50, chance));
        assert_eq!(s.extra_max_hp, hp + bonus);
        assert_eq!(s.hand.len(), count + 1, "only the selected talent's card");
        assert!(!s.xian_mo.scroll_repick_pending);
    }
}

#[test]
fn active_36004_retrains_only_previous_realms_and_keeps_the_opening_talent() {
    let mut m = audit_s10(9451, Some(1_000_001));
    m.phase = GamePhase::Arrange;
    m.round = 13;
    hold_xianmo(&mut m, 0, 36004);
    push_xianmo(&mut m, 6, 26004, 26004);
    let action = GlobalAction::UseXianMo { strategy_id: 36004 };
    m.seats[0].exp = 90;
    m.seats[0].level = 3;
    m.seats[0].talents = vec![19, 66, 10066];
    m.seats[0].xian_mo.counters.insert(26004, 1);
    assert!(m.step(0, action.clone()).is_err());
    assert_eq!(m.seats[0].talents, [19, 66, 10066]);
    m.round = 14;
    m.seats[0].level = 1;
    assert!(m.step(0, action.clone()).is_err());
    m.seats[0].level = 3;
    m.step(0, action.clone()).unwrap();
    assert_eq!(m.seats[0].talents, [19]);
    assert_eq!(m.seats[0].level, 1);
    assert!(!m.seats[0].talent_candidates.is_empty());
    let hp = m.seats[0].extra_max_hp;
    for level in 2..=4 {
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![66];
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
            .unwrap();
        assert_eq!(m.seats[0].level, level);
        assert_eq!(m.seats[0].xian_mo.counters[&26004], i64::from(level <= 3));
        if level <= 3 {
            assert_eq!(m.seats[0].extra_max_hp, hp);
        }
    }
    m.phase = GamePhase::Arrange;
    assert!(m.step(0, action).is_err());
    assert_eq!(m.seats[0].xian_mo.retrain_through_36004, 0);
}

#[test]
fn active_strategy_23052_converts_four_wins_into_one_use_next_round() {
    let mut m = audit_s10(9452, Some(3_000_001));
    hold_xianmo(&mut m, 0, 23052);
    m.seats[0].xian_mo.counters.insert(23052, 0);
    m.seats[0].grid = vec![1_020_001, 1_010_001, 1_000_001];
    for _ in 0..4 {
        m.record_battle_win(0);
    }
    assert_eq!(m.seats[0].xian_mo.temp_datas[&23052], 4);
    assert_eq!(m.seats[0].xian_mo.counters[&23052], 0);
    m.phase = GamePhase::Arrange;
    m.round = 5;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].xian_mo.counters[&23052], -1);
    assert_eq!(m.seats[0].xian_mo.temp_datas[&23052], 99);
    let action = GlobalAction::UseXianMo { strategy_id: 23052 };
    m.step(0, action.clone()).unwrap();
    assert_eq!(m.seats[0].grid, [1_020_001, 1_020_001, 1_000_001]);
    assert_eq!(m.seats[0].xian_mo.counters[&23052], 0);
    m.record_battle_win(0);
    m.round = 6;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].xian_mo.temp_datas[&23052], 100);
    assert!(m.step(0, action).is_err());
}

#[test]
fn active_33015_counts_only_the_listed_third_star_refinements() {
    let mut m = audit_s10(9453, None);
    hold_xianmo(&mut m, 0, 33015);
    m.phase = GamePhase::Arrange;
    m.round = 10;
    m.seats[0].hand = vec![2_010_011, 2_020_011, 3_020_012];
    m.seats[0].xian_mo.counters.insert(33015, 1);
    for expected in [0, 1, 2] {
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].xian_mo.temp_datas[&33015], expected);
        assert_eq!(m.seats[0].xian_mo.counters[&33015], 1);
    }
    m.round = 11;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].xian_mo.temp_datas[&33015], 0);
    assert_eq!(m.seats[0].xian_mo.counters[&33015], 0);
}
