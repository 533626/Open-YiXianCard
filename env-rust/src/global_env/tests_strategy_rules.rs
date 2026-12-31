fn rules_pick(m: &mut MatchState, id: i64, defaulted: bool) {
    m.seats[0].xian_mo.strategies.clear();
    m.phase = GamePhase::Arrange;
    push_xianmo(m, i64::from(m.round), id, 0);
    if defaulted {
        let xm = &mut m.seats[0].xian_mo;
        xm.suan_ni = Some(xm.strategies[0].clone());
        m.round += 1;
        m.xianmo_round_start().unwrap();
    } else {
        m.step(0, GlobalAction::SelectXianMo { choice_index: 0 })
            .unwrap();
    }
    assert!(m.seats[0].xian_mo.held().contains(&id));
}

#[test]
fn rules_s10_pills_use_the_two_specified_cards_at_all_stars_and_keep_normal_feeds() {
    let template = audit_s10(9701, Some(1_000_001));
    for (id, a, b, pill) in [
        (36001, 1_000_014, 1_000_016, 2_000_006),
        (36002, 1_000_042, 1_000_045, 2_000_015),
        (36003, 1_000_042, 1_000_045, 2_000_014),
    ] {
        for off in [0, 10_000, 20_000] {
            let mut m = template.clone();
            hold_xianmo(&mut m, 0, id);
            if id == 36002 {
                push_xianmo(&mut m, 3, 36003, 36003);
            }
            let (a, b, out) = (a + off, b + off, pill + off);
            m.seats[0].hand = vec![a, a, b, 19];
            let before = m.seats[0].exp;
            m.step(
                0,
                GlobalAction::FuseLinked {
                    source: 0,
                    target: 2,
                },
            )
            .unwrap();
            assert_eq!(m.seats[0].hand, [a, out, 19]);
            assert_eq!(m.seats[0].exp, before + 1);
            m.seats[0].hand = vec![a, b];
            m.step(
                0,
                GlobalAction::Feed {
                    hand_index: 0,
                    grid_index: 0,
                },
            )
            .unwrap();
            assert_eq!(m.seats[0].hand, [out]);
            if off == 0 {
                m.seats[0].hand = vec![a, a, b];
                m.step(
                    0,
                    GlobalAction::Feed {
                        hand_index: 0,
                        grid_index: 0,
                    },
                )
                .unwrap();
                assert_eq!(m.seats[0].hand, [a + 10_000, b]);
            }
        }
    }
    let mut m = template.clone();
    hold_xianmo(&mut m, 0, 36001);
    for other in [1_000_014, 1_010_016, 1_000_045, 9_000_006, 12] {
        let input = vec![1_000_014, other];
        m.seats[0].hand = input.clone();
        let exp = m.seats[0].exp;
        assert!(m
            .step(
                0,
                GlobalAction::FuseLinked {
                    source: 0,
                    target: 1
                }
            )
            .is_err());
        assert_eq!(m.seats[0].hand, input);
        assert_eq!(m.seats[0].exp, exp);
    }
}

#[test]
fn rules_s10_sword_upgrade_is_directional_and_refine_counts_learned_slots_only_for_189() {
    let mut m = audit_s10(9702, Some(1_000_006));
    hold_xianmo(&mut m, 0, 7014);
    m.seats[0].hand = vec![1_000_014, 1_010_016, 1_000_045];
    for (source, target) in [(0, 1), (1, 2)] {
        assert!(m
            .step(0, GlobalAction::FuseLinked { source, target })
            .is_err());
    }
    m.step(
        0,
        GlobalAction::FuseLinked {
            source: 1,
            target: 0,
        },
    )
    .unwrap();
    assert_eq!(m.seats[0].hand, [1_010_014, 1_000_045]);
    for (talents, n) in [(vec![], 0), (vec![189], 2)] {
        let mut trial = m.clone();
        trial.seats[0].talents = talents;
        trial.seats[0].xian_mo.wujian_learned = vec![1_000_014, 1_000_022, 1_000_014];
        let chance = trial.seats[0].chance;
        rules_pick(&mut trial, 23044, false);
        trial
            .step(0, GlobalAction::Refine { hand_index: 0 })
            .unwrap();
        assert_eq!(trial.seats[0].chance, chance + 5 + n);
    }
}

#[test]
fn rules_s10_permanent_discounts_and_hand_allowance_are_counted_once() {
    let template = audit_s10(9703, Some(1_000_006));
    let need = crate::levels::need_exp_for(2, &template.levels).unwrap();
    for defaulted in [false, true] {
        for (id, value) in [(2008, 2), (30009, 4)] {
            let mut m = template.clone();
            rules_pick(&mut m, id, defaulted);
            m.seats[0].exp = need - value - 1;
            assert_eq!(m.seats[0].perms[LESS_EXP], value);
            assert_eq!(m.seats[0].perms[LESS_PHYSIQUE], value);
            assert_eq!(m.breakthrough_shortfall(&m.seats[0], m.round), Some(1));
            m.seats[0].perms.insert(PHYSIQUE.into(), need - value);
            assert_eq!(m.breakthrough_shortfall(&m.seats[0], m.round), Some(0));
        }
        for (id, bonus) in [(2009, 0), (29001, 4), (23049, 10)] {
            let mut m = template.clone();
            rules_pick(&mut m, id, defaulted);
            assert_eq!(
                m.seats[0].perms.get(HAND_CAP_BONUS).copied().unwrap_or(0),
                bonus
            );
            assert_eq!(m.effective_hand_cap_for_seat(0), 12 + bonus as usize);
            if id != 23049 {
                assert_eq!(m.seats[0].perms[STABLE_BREAKTHROUGH], 1);
                assert_eq!(m.breakthrough_shortfall(&m.seats[0], 3), Some(0));
            }
            if id == 29001 {
                m.seats[0].talents = vec![189, 191, 190, 192];
                assert_eq!(m.seat_speed_with_hand_size(&m.seats[0], &[], 9, 5), 6);
            }
        }
    }
}

#[test]
fn rules_s10_growth_follows_scheduled_cards_on_both_rounds() {
    let mut m = audit_s10(9705, Some(2_000_003));
    rules_pick(&mut m, 30018, false);
    push_xianmo(&mut m, 3, 25008, 25008);
    push_xianmo(&mut m, 7, 16006, 16006);
    m.seats[0].level = 5;
    for (round, scheduled) in [(12, vec![3_010_015]), (13, vec![46, 46])] {
        m.round = round;
        m.seats[0].hand.clear();
        let exp = m.seats[0].exp;
        m.xianmo_round_start().unwrap();
        m.xianmo_round_start().unwrap();
        let s = &m.seats[0];
        assert_eq!(s.hand.len(), scheduled.len() + 1);
        assert_eq!(&s.hand[..scheduled.len()], scheduled.as_slice());
        assert_eq!(s.exp, exp - scheduled.len() as i64 - 1);
        let herb = m.cards.as_ref().unwrap().get(*s.hand.last().unwrap()).unwrap();
        assert_eq!((herb.career, herb.rarity, herb.subcategory), (Some(6), 1, crate::cards::SUBCAT_GROWTH));
    }
}

#[test]
fn rules_s10_growth_at_round_12_and_roundly_health_use_private_guards() {
    let mut m = audit_s10(9704, Some(2_000_001));
    let life = m.seats[0].life;
    rules_pick(&mut m, 30018, false);
    assert_eq!(m.seats[0].life, life + 5);
    push_xianmo(&mut m, 3, 30020, 30020);
    m.seats[0].hand.clear();
    let exp = m.seats[0].exp;
    let hp = m.seats[0].extra_max_hp;
    for r in 11..=13 {
        m.round = r;
        m.xianmo_round_start().unwrap();
        m.xianmo_round_start().unwrap();
        let s = &m.seats[0];
        assert_eq!(s.extra_max_hp, hp + i64::from(r - 10));
        assert_eq!(s.xian_mo.temp_datas.get(&30020).copied().unwrap_or(0), 0);
        assert_eq!(s.exp, exp - i64::from(r - 11));
        assert_eq!(s.hand.len(), (r - 11) as usize);
        if r >= 12 {
            let info = m
                .cards
                .as_ref()
                .unwrap()
                .get(*s.hand.last().unwrap())
                .unwrap();
            assert_eq!(
                (info.career, info.rarity, info.subcategory),
                (Some(6), 1, crate::cards::SUBCAT_GROWTH)
            );
            assert!(!info.hidden);
            assert_eq!(s.xian_mo.counters[&30018], 0);
        }
    }
}

#[test]
fn rules_s10_metal_bottle_transforms_only_slot_two_and_caps_the_star() {
    let template = audit_s10(9705, Some(3_000_006));
    for (source, rarity) in [(7_000_061, 0), (7_010_061, 1), (7_020_061, 1), (0, 0)] {
        let mut m = template.clone();
        hold_xianmo(&mut m, 0, 31036);
        m.seats[0].bottle_cards = [7_000_004, source, 7_000_008];
        m.round = 2;
        m.xianmo_round_start().unwrap();
        let [a, b, c] = m.seats[0].bottle_cards;
        assert_eq!((a, c), (7_000_004, 7_000_008));
        if source == 0 {
            assert_eq!(b, 0);
            continue;
        }
        let card = m.cards.as_ref().unwrap().get(b).unwrap();
        assert_eq!(card.rarity, rarity);
        assert_eq!(card.realm, m.cards.as_ref().unwrap().realm(source));
        assert!(card.name.contains("金灵"));
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[0].bottle_cards[1], b);
    }
}

#[test]
fn rules_s10_7122_7148_and_7049_pay_on_both_manual_and_default_paths() {
    for (id, hero) in [(7122, 3_000_003), (7148, 4_000_005), (7049, 1_000_001)] {
        let template = audit_s10(9706, Some(hero));
        for defaulted in [false, true] {
            let mut m = template.clone();
            audit_unlock(&mut m, hero / 1_000_000, Some(5), 4);
            m.seats[0].career_id = Some(5);
            m.seats[0].hand.clear();
            let exp = m.seats[0].exp;
            let before = [1_000_035, 5_000_014].map(|c| audit_pool_copies(&m, c));
            m.round = 6;
            rules_pick(&mut m, id, defaulted);
            if id == 7049 {
                assert_eq!(m.seats[0].career_id, Some(3));
                assert_eq!(
                    [1_000_035, 5_000_014].map(|c| audit_pool_copies(&m, c)),
                    before.map(|n| n + 4)
                );
            } else {
                assert_eq!(m.seats[0].exp, exp - 1);
                assert_eq!(m.seats[0].hand.len(), 1);
                let card = m.seats[0].hand[0];
                if id == 7148 {
                    assert_eq!(card, 10_221);
                } else {
                    assert!(m
                        .cards
                        .as_ref()
                        .unwrap()
                        .get(card)
                        .unwrap()
                        .name
                        .contains("水灵"));
                    assert_eq!(
                        audit_pool_copies(&m, card),
                        audit_pool_copies(&template, card) - 1
                    );
                }
            }
        }
    }
}

#[test]
fn rules_s10_7011_wraps_the_full_board_and_7049_counts_qin_as_crazy_sword() {
    let template = audit_s10(9707, Some(1_000_005));
    for (first, last, token, qin) in [
        (19, 1_000_002, "云剑", false),
        (1_020_022, 19, "狂剑", false),
        (19, 5_000_014, "狂剑", true),
    ] {
        let mut m = template.clone();
        hold_xianmo(&mut m, 0, 7011);
        if qin {
            push_xianmo(&mut m, 3, 7049, 7049);
        }
        audit_unlock(&mut m, 1, Some(3), 5);
        m.seats[0].grid = vec![first, 1_010_103, 0, 0, 0, 0, 0, last];
        m.seats[0].hand.clear();
        let exp = m.seats[0].exp;
        m.apply_post_battle_hooks(0, 0);
        assert_eq!(m.seats[0].exp, exp - 1);
        assert_eq!(m.seats[0].hand.len(), 1);
        let card = m.cards.as_ref().unwrap().get(m.seats[0].hand[0]).unwrap();
        assert!(card.name.contains(token) || (qin && card.career == Some(3)));
    }
}

#[test]
fn rules_s10_7011_pending_frenzy_checks_real_neighbors_only_and_expires() {
    use crate::matchmaking::MatchPair;
    use yixian_engine::PlayerSide::P1;

    let mut template = audit_s10(9710, Some(1_000_005));
    hold_xianmo(&mut template, 0, 7011);
    audit_unlock(&mut template, 1, None, 5);
    template.seats[0].hand.clear();
    template.seats[0].talents = vec![10_096];
    template.seats[1].grid = vec![0; 8];
    template.phase = GamePhase::Battle;
    for (hp, neighbor, pending, draws) in [
        (7, 1_000_004, 1, 1),  // 19 ends the fight with 331 active.
        (12, 1_000_004, 0, 0), // The next card consumes it.
        (7, 0, 0, 0),          // A missing neighbor never gains an identity.
        (7, 1_000_002, 1, 2),  // Both cloud and frenzy apply.
    ] {
        let mut m = template.clone();
        m.seats[0].grid = vec![19, neighbor, 0, 0, 0, 0, 0, 0];
        let mut fixture = m.build_battle_fixture(0, 1, P1).unwrap();
        fixture.players.p2.base_max_hp = hp;
        fixture.players.p2.extra_max_hp = Some(0);
        let report = m.run_battle(&fixture).unwrap();
        assert_eq!(
            i64::from((report.battle_end_intents.p1.end_7011_neighbor_mask & 2) != 0),
            pending,
            "hp={hp}"
        );
        let pair = MatchPair {
            p1: 0,
            p2: 1,
            is_mirror: false,
        };
        let exp = m.seats[0].exp;
        m.settle_battle_summary(pair, P1, &report).unwrap();
        assert_eq!(m.seats[0].exp, exp - draws);
        assert_eq!(m.seats[0].hand.len(), draws as usize);
        if draws > 0 {
            let last = *m.seats[0].hand.last().unwrap();
            assert!(m
                .cards
                .as_ref()
                .unwrap()
                .get(last)
                .unwrap()
                .name
                .contains("狂剑"));
        }
    }
}

#[test]
fn rules_s10_7110_writes_the_real_remaining_upgrades_even_when_zero() {
    use yixian_engine::PlayerSide::{P1, P2};
    let template = audit_s10(9709, Some(2_000_005));
    for (first, upgradeable, expected) in [(P1, 0, 0), (P2, 0, 2), (P2, 1, 1), (P2, 2, 0)] {
        let mut m = template.clone();
        hold_xianmo(&mut m, 0, 7110);
        m.seats[0].grid = vec![1_020_001; 8];
        m.seats[0].grid[..upgradeable].fill(1_000_001);
        m.seats[1].grid = vec![0; 8];
        m.seats[0].xian_mo.temp_datas.insert(7110, 7);
        m.phase = GamePhase::Battle;
        let fixture = m.build_battle_fixture(0, 1, first).unwrap();
        let report = m.run_battle(&fixture).unwrap();
        let end = &report.battle_end_intents.p1;
        assert_eq!(end.end_7110_upgrades, expected);
        m.apply_battle_end_intents(0, end, true);
        assert_eq!(m.seats[0].xian_mo.temp_datas[&7110], 7);
        m.apply_battle_end_intents(0, end, false);
        assert_eq!(m.seats[0].xian_mo.temp_datas[&7110], expected);
    }
}

#[test]
fn rules_s10_spring_grant_is_not_the_later_battle_gate() {
    let mut m = audit_s10(9708, Some(3_000_003));
    hold_xianmo(&mut m, 0, 31030);
    m.seats[0].hand.clear();
    let exp = m.seats[0].exp;
    for round in [5, 6, 6, 11] {
        m.round = round;
        m.xianmo_round_start().unwrap();
        let s = &m.seats[0];
        assert_eq!(s.xian_mo.temp_datas[&31030], i64::from(round >= 6));
        assert_eq!(
            s.xian_mo.counters.get(&31030).copied(),
            (round >= 11).then_some(0)
        );
    }
    assert_eq!(m.seats[0].exp, exp - 1);
    assert_eq!(m.seats[0].hand, [7_000_059]);
}
