// Exercise the same action and settlement entry points used by the eight seats.
fn resonance_deal(m: &mut MatchState, next: u32) {
    m.config.max_rounds = 30;
    m.round = next - 1;
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
}

#[test]
fn resonance_1_and_104_separate_storage_and_income_from_first_replacement() {
    let base = role_match(1_000_001);
    for (id, life, unused, expected_cap, carry) in [
        (1, 51, true, 25, 25),
        (1, 50, true, 25, 27),
        (104, 100, false, i64::MAX, 33),
        (104, 100, true, i64::MAX, 35),
    ] {
        let mut m = base.clone();
        let s = &mut m.seats[0];
        s.talent_resonance_id = Some(id);
        s.chance = 33;
        s.life = life;
        s.first_replace_free = unused;
        assert_eq!(m.effective_chance_cap_for_seat(0), expected_cap);
        resonance_deal(&mut m, 2);
        assert_eq!(m.seats[0].chance, carry + crate::levels::chance_income(2));
        assert!(m.seats[0].first_replace_free);
    }
}

#[test]
fn resonance_42_and_95_check_the_incoming_round_and_distinct_elements() {
    let base = role_match(3_000_003);
    for (id, gate) in [(42, 7), (95, 6)] {
        let mut m = base.clone();
        let s = &mut m.seats[0];
        s.talents = vec![134];
        s.grid = vec![7_000_112, 7_010_112, 7_020_113, 0];
        s.talent_resonance_id = Some(id);
        let before = s.extra_max_hp;
        resonance_deal(&mut m, gate - 1);
        assert_eq!(m.seats[0].extra_max_hp, before + 2);
        resonance_deal(&mut m, gate);
        assert_eq!(m.seats[0].extra_max_hp, before + 5);
    }
}

#[test]
fn resonance_13_doubles_uncapped_forging_on_the_ninth_deal() {
    let mut m = role_match(1_000_005);
    m.seats[0].talent_resonance_id = Some(13);
    m.seats[0].sword_forging_attack = 18;
    for (next, expected) in [(8, 18), (9, 20), (10, 22)] {
        m.record_sword_forging_after_battle(0, false);
        resonance_deal(&mut m, next);
        assert_eq!(m.seats[0].sword_forging_attack, expected);
    }
}

#[test]
fn resonance_12_on_defeat_applies_to_both_settlement_paths() {
    let mut m = role_match(1_000_004);
    m.seats[0].talent_resonance_id = Some(12);
    m.round = 2;
    m.apply_exact_battle_loss(0, 95, 5, None, false).unwrap();
    assert_eq!(m.seats[0].xian_mo.curiosity_cap_bonus, 0);
    m.round = 3;
    m.apply_exact_battle_loss(0, 90, 5, None, false).unwrap();
    m.apply_battle_outcome(0, false, 2.0, 4, None).unwrap();
    m.record_battle_win(0);
    assert_eq!(m.seats[0].xian_mo.curiosity_cap_bonus, 2);
}

#[test]
fn resonance_49_counts_positive_losses_once_and_cap_only_on_defeat_from_round_six() {
    let mut m = role_match(4_000_001);
    m.seats[0].talent_resonance_id = Some(49);
    let chance = m.seats[0].chance;
    let cap = m.seats[0].effective_physique_cap();
    m.pay_life_cost(0, 2);
    assert_eq!(m.seats[0].loss_chance_counter, 5);
    m.apply_life_damage(0, 0).unwrap();
    assert_eq!(m.seats[0].loss_chance_counter, 5);
    m.apply_life_damage(0, 1).unwrap();
    assert_eq!(m.seats[0].chance, chance + 1);
    assert_eq!(m.seats[0].loss_chance_counter, 3);
    for (round, bonus) in [(5, 0), (6, 1)] {
        m.round = round;
        m.apply_exact_battle_loss(0, m.seats[0].life, 0, None, false)
            .unwrap();
        assert_eq!(m.seats[0].effective_physique_cap(), cap + bonus);
    }
}

#[test]
fn resonance_134_needs_a_basic_attack_on_defeat_and_removes_the_cap_from_round_nine() {
    let mut m = role_match(4_000_004);
    let cap = m.seats[0].effective_physique_cap();
    m.seats[0].talent_resonance_id = Some(134);
    m.seats[0].grid = vec![10_000_001];
    m.seats[0].physique_cap_wins = 3;
    m.round = 8;
    m.apply_exact_battle_loss(0, 95, 5, None, false).unwrap();
    assert_eq!(m.seats[0].physique_cap_wins, 3);
    m.seats[0].grid.push(0);
    m.apply_exact_battle_loss(0, 90, 5, None, false).unwrap();
    m.record_battle_win(0);
    assert_eq!(m.seats[0].effective_physique_cap(), cap + 1);
    m.round = 9;
    m.apply_exact_battle_loss(0, 85, 5, None, false).unwrap();
    m.record_battle_win(0);
    assert_eq!(m.seats[0].effective_physique_cap(), cap + 5);
    assert_eq!(m.seats[0].physique_cap_wins, 6);
}

#[test]
fn resonance_29_only_refines_three_star_sect_cards() {
    let mut m = role_match(2_000_004);
    let s = &mut m.seats[0];
    s.talent_resonance_id = Some(29);
    s.hand = vec![1_010_001, 2_020_001, 1_020_001];
    let chance = s.chance;
    for extra in [0, 0, 2] {
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].chance, chance + extra);
    }
}

#[test]
fn resonance_105_deposits_six_tea_in_personal_stock_and_rewards_refining_one() {
    let mut m = role_match(1_000_001);
    m.phase = GamePhase::TalentSelect;
    let s = &mut m.seats[0];
    s.level = 4;
    s.exp = 55;
    s.hand.clear();
    s.talent_resonance_id = Some(105);
    s.talent_candidates = vec![17];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].hand, [1, 1]);
    // The table also has six unowned copies outside this seat's pool.
    assert_eq!(
        m.pools[0]
            .as_ref()
            .unwrap()
            .remaining_for_seat(1, Some(1))
            .get(&1),
        Some(&6)
    );
    let hp = m.seats[0].extra_max_hp;
    let chance = m.seats[0].chance;
    m.phase = GamePhase::Arrange;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].extra_max_hp, hp + 4);
    assert_eq!(m.seats[0].chance, chance + 4);
}

#[test]
fn resonance_100_upgrades_existing_held_and_placed_cards_once_before_new_gift() {
    let mut m = role_match(2_000_002);
    m.phase = GamePhase::TalentSelect;
    let s = &mut m.seats[0];
    s.level = 2;
    s.exp = 21;
    s.talent_resonance_id = Some(100);
    s.hand = vec![28, 10_028, 20_028, 22];
    s.grid = vec![28, 10_028];
    s.talent_candidates = vec![121];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].hand, [10_028, 20_028, 20_028, 22, 28]);
    assert_eq!(m.seats[0].grid, [10_028, 20_028]);
}

#[test]
fn resonance_130_boosts_body_but_requires_cultivation_to_advance_and_grants_45_once() {
    let mut m = role_match(4_000_001);
    let s = &mut m.seats[0];
    s.talent_resonance_id = Some(130);
    s.perms.insert(PHYSIQUE_LIMIT.into(), 30);
    s.physique_noheal = 21;
    s.exp = 0;
    s.level = 2;
    assert_eq!(m.breakthrough_shortfall(&m.seats[0], 5), Some(21));
    resonance_deal(&mut m, 2);
    let s = &mut m.seats[0];
    assert_eq!(s.effective_physique(), 24);
    assert_eq!(s.effective_physique_cap(), 38);
    s.exp = 21;
    s.hand.clear();
    s.talent_candidates = vec![66];
    m.phase = GamePhase::TalentSelect;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].hand, [45]);
    assert_eq!(m.seats[0].exp, 20);
}

fn resonance_advance(m: &mut MatchState, talent: i64) {
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![talent, 0];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
        .unwrap();
    m.phase = GamePhase::Arrange;
}

#[test]
fn resonance_choice_is_explicit_and_does_not_replay_after_serialization() {
    let mut m = role_match(4_000_005);
    assert!(m.seats.iter().all(|s| s.talent_resonance_id.is_none()));
    assert!(m.select_resonance(0, 138).is_err());
    assert!(m.select_resonance(SEAT_COUNT, 1).is_err());
    m.seats[0].fanqu_skipped_exp = 7;
    let exp = m.seats[0].exp;
    m.select_resonance(0, 137).unwrap();
    assert_eq!((m.seats[0].exp, m.seats[0].fanqu_skipped_exp), (exp + 7, 0));
    assert!(m.select_resonance(0, 137).is_err());
    let serialized = serde_json::to_string(&m.seats[0]).unwrap();
    let restored: SeatState = serde_json::from_str(&serialized).unwrap();
    assert_eq!(
        (restored.exp, restored.talent_resonance_id),
        (exp + 7, Some(137))
    );
    let mut end = settle_side(vec![], 0);
    for (round, anima, bonus) in [(8, 4, 0), (9, 3, 0), (9, 4, 1)] {
        m.round = round;
        end.end_anima = anima;
        m.apply_battle_end_intents(0, &end, false);
        assert_eq!(m.seats[0].exp, exp + 7 + bonus);
    }
}

#[test]
fn resonance_51_counts_pairs_and_122_carries_only_the_last_battle() {
    let mut m = role_match(4_000_001);
    m.select_resonance(0, 51).unwrap();
    let mut end = settle_side(vec![], 0);
    end.end_debuff_stacks = 9;
    let hp = m.seats[0].extra_max_hp;
    m.seats[0].perms.insert(PHYSIQUE_LIMIT.into(), 30);
    m.seats[0].physique_noheal = 0;
    for (round, body, bonus) in [(8, 4, 0), (9, 8, 1)] {
        m.round = round;
        m.apply_battle_end_intents(0, &end, false);
        assert_eq!(m.seats[0].effective_physique(), body);
        assert_eq!(m.seats[0].extra_max_hp, hp + bonus);
    }

    let mut m = role_match(2_000_005);
    m.select_resonance(0, 122).unwrap();
    m.seats[0].talents.clear();
    m.seats[0].grid = vec![0; 8];
    m.seats[1].grid = vec![0; 8];
    end.end_hexagram = 11;
    m.apply_battle_end_intents(0, &end, true);
    assert!(!m.seats[0].perms.contains_key("10037"));
    m.apply_battle_end_intents(0, &end, false);
    m.phase = GamePhase::Battle;
    let f = m
        .build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1)
        .unwrap();
    let outcome = m.run_battle(&f).unwrap();
    assert_eq!(outcome.battle_end_intents.p1.end_hexagram, 8);
    end.end_hexagram = 0;
    m.apply_battle_end_intents(0, &end, false);
    assert_eq!(m.seats[0].perms["10037"], 0);
    m.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: 1, pendings: vec![7024], selected: 7024,
    });
    end.end_hexagram = 11;
    m.apply_battle_end_intents(0, &end, false);
    assert_eq!(m.seats[0].perms["10037"], 8);
    m.seats[0].talent_resonance_id = None;
    m.apply_battle_end_intents(0, &end, false);
    assert_eq!(m.seats[0].perms["10037"], 6);
    let f = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
    assert_eq!(m.run_battle(&f).unwrap().battle_end_intents.p1.end_hexagram, 6);
    end.end_hexagram = 0;
    m.apply_battle_end_intents(0, &end, false);
    assert!(!m.seats[0].perms.contains_key("10037"));
}

#[test]
fn hexagram_carry_is_opt_in_and_uses_the_highest_priority_holder() {
    let mut m = role_match(2_000_005);
    m.phase = GamePhase::Battle;
    for s in &mut m.seats[..2] {
        s.talents.clear();
        s.grid = vec![0; 8];
    }
    let mut end = settle_side(vec![], 0);
    end.end_hexagram = 11;
    let snapshot = serde_json::to_value(&m.seats[0]).unwrap();
    assert!(snapshot.get("fateStrategies").is_none());
    m.seats[0] = serde_json::from_value(snapshot).unwrap();
    m.apply_battle_end_intents(0, &end, false);
    assert!(!m.seats[0].perms.contains_key("10037"));

    m.seats[0].fate_strategies.push(126);
    let snapshot = serde_json::to_value(&m.seats[0]).unwrap();
    assert_eq!(snapshot["fateStrategies"], serde_json::json!([126]));
    m.seats[0] = serde_json::from_value(snapshot).unwrap();
    m.apply_battle_end_intents(0, &end, true);
    assert!(!m.seats[0].perms.contains_key("10037"));
    for (left, expected) in [(11, 4), (2, 2), (0, 0)] {
        end.end_hexagram = left;
        m.apply_battle_end_intents(0, &end, false);
        let f = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
        assert_eq!(f.players.p1.fate_strategies, [126]);
        assert_eq!(m.run_battle(&f).unwrap().battle_end_intents.p1.end_hexagram, expected);
    }
    assert!(!m.seats[0].perms.contains_key("10037"));
    m.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: 1, pendings: vec![7024], selected: 7024,
    });
    end.end_hexagram = 11;
    m.apply_battle_end_intents(0, &end, false);
    assert_eq!(m.seats[0].perms["10037"], 6);
    m.seats[0].talent_resonance_id = Some(122);
    m.apply_battle_end_intents(0, &end, false);
    assert_eq!(m.seats[0].perms["10037"], 8);
}

#[test]
fn hexagram_carry_puppet_uses_only_the_recorded_strategies() {
    let mut m = role_match(2_000_005);
    m.puppet_overlay = vec![None; SEAT_COUNT];
    m.puppet_overlay[1] = Some(serde_json::from_value(serde_json::json!({
        "level": 4, "exp": 40, "characterId": 2000005, "extraMaxHp": 0,
        "talents": [], "grid": [0,0,0], "fateStrategies": [126, 166],
        "perms": { "10037": 3 }
    })).unwrap());
    m.apply_puppet_overlay();
    let f = m.build_battle_fixture(1, 0, yixian_engine::PlayerSide::P1).unwrap();
    assert_eq!(f.players.p1.fate_strategies, [126, 166]);
    assert_eq!(f.players.p1.permanent_buff_temp_datas["10037"], 3);
    m.apply_puppet_overlay();
    assert!(m.seats[1].fate_strategies.is_empty());
}

#[test]
fn prop_hexagram_carry_priority_and_mirror_isolation() {
    for mask in 0u32..16 {
        let has_126 = (mask & 1) != 0;
        let has_7024 = (mask & 2) != 0;
        let has_122 = (mask & 4) != 0;
        let is_mirror = (mask & 8) != 0;
        for end_hex in [0, 1, 4, 6, 8, 12] {
            let mut m = role_match(2_000_005);
            m.phase = GamePhase::Battle;
            m.seats[0].talents.clear();
            m.seats[0].grid = vec![0; 8];
            if has_126 {
                m.seats[0].fate_strategies.push(126);
            }
            if has_7024 {
                m.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
                    id: 1,
                    pendings: vec![7024],
                    selected: 7024,
                });
            }
            if has_122 {
                m.seats[0].talent_resonance_id = Some(122);
            }
            let mut end = settle_side(vec![], 0);
            end.end_hexagram = end_hex;
            m.apply_battle_end_intents(0, &end, is_mirror);
            let got = m.seats[0].perms.get("10037").copied();
            if is_mirror {
                assert_eq!(got, None, "mask={mask} end_hex={end_hex}: mirror must not save");
            } else if has_122 {
                assert_eq!(got, Some(end_hex.clamp(0, 8)));
            } else if has_7024 {
                assert_eq!(got, (end_hex > 0).then_some(end_hex.clamp(0, 6)));
            } else if has_126 {
                assert_eq!(got, (end_hex > 0).then_some(end_hex.clamp(0, 4)));
            } else {
                assert_eq!(got, None);
            }
        }
    }
}

#[test]
fn resonance_131_consumes_two_154_charges_across_both_life_paths() {
    let mut m = role_match(4_000_001);
    m.seats[0].talents = vec![154];
    m.select_resonance(0, 131).unwrap();
    let charges = |m: &MatchState| {
        m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1)
            .unwrap()
            .players
            .p1
            .talent_temp_datas["154"]
    };
    assert_eq!(charges(&m), 2);
    let hp = m.seats[0].extra_max_hp;
    m.apply_exact_battle_loss(0, 1, 99, Some(154), false)
        .unwrap();
    assert_eq!(charges(&m), 1);
    m.apply_life_damage(0, 5).unwrap();
    assert_eq!(charges(&m), 0);
    assert_eq!(m.seats[0].life, 1);
    assert_eq!(m.seats[0].extra_max_hp, hp + 8);
    m.apply_life_damage(0, 5).unwrap();
    assert!(m.seats[0].eliminated);
}

#[test]
fn resonance_all_related_talents_guarantee_current_tier_only_until_picked() {
    let base = role_match(1_000_001);
    for (id, related) in (61..=91).chain([95]).zip([
        16, 55, 57, 69, 70, 119, 30, 31, 71, 103, 117, 120, 74, 76, 77, 73, 75, 128, 143, 144, 145,
        176, 150, 175, 4, 6, 8, 12, 13, 56, 188, 1,
    ]) {
        let mut m = base.clone();
        m.select_resonance(0, id).unwrap();
        for level in 1..=4 {
            m.seats[0].level = level;
            m.seats[0].talent_candidates = vec![66, 9, 5, 53];
            m.apply_mandatory_talents(0);
            m.apply_mandatory_talents(0);
            let tier = (level - 1) * 10_000 + related;
            assert_eq!(m.seats[0].talent_candidates, [66, 9, 5, tier]);
            assert!(m.talents.as_ref().unwrap().get(tier).is_some());
        }
        m.seats[0].talents.push(10_000 + related);
        m.seats[0].talent_candidates = vec![66, 9, 5, 53];
        m.apply_mandatory_talents(0);
        assert_eq!(m.seats[0].talent_candidates, [66, 9, 5, 53]);
    }
}

#[test]
fn resonance_fixed_rewards_pay_once_on_the_later_gate() {
    let base = role_match(1_000_001);
    for (id, gate, card, n) in [
        (4, 11, 2, 1),
        (60, 13, 82, 1),
        (101, 12, 32, 2),
        (123, 14, 258, 1),
    ] {
        for early in [true, false] {
            let mut m = base.clone();
            m.select_resonance(0, id).unwrap();
            m.seats[0].level = 4;
            m.seats[0].talents.clear();
            m.seats[0].hand.clear();
            m.seats[0].exp = 80;
            m.round = gate - 1;
            if early {
                resonance_advance(&mut m, 66);
                assert!(m.seats[0].hand.is_empty());
            }
            resonance_deal(&mut m, gate);
            if !early {
                assert!(!m.seats[0].hand.contains(&card));
                resonance_advance(&mut m, 66);
            }
            resonance_deal(&mut m, gate + 1);
            assert_eq!(m.seats[0].exp, 84 - n);
            assert_eq!(
                m.seats[0].hand.iter().filter(|&&c| c == card).count(),
                n as usize
            );
        }
    }
}

#[test]
fn resonance_17_and_96_use_sword_family_and_actual_plays() {
    let mut m = role_match(1_000_005);
    m.seats[0].talents.clear();
    m.select_resonance(0, 17).unwrap();
    for level in [1, 4] {
        m.seats[0].level = level;
        m.seats[0].exp = 60;
        m.seats[0].hand.clear();
        resonance_advance(&mut m, 66);
        assert_eq!(m.seats[0].exp, 56);
        assert_eq!(m.seats[0].hand.len(), 4);
        for (cid, word) in m.seats[0].hand.iter().zip(["云剑", "狂剑", "灵剑", "剑阵"]) {
            assert!(m
                .cards
                .as_ref()
                .unwrap()
                .get(*cid)
                .unwrap()
                .name
                .contains(word));
        }
    }
    let mut m = role_match(1_000_005);
    m.select_resonance(0, 96).unwrap();
    m.seats[0].level = 3;
    m.seats[0].exp = 60;
    m.seats[0].hand.clear();
    resonance_advance(&mut m, 66);
    assert_eq!(m.seats[0].hand.len(), 2);
    let played = settle_side(vec![(19, 0), (19, 0)], 0);
    m.apply_battle_end_intents(0, &played, false);
    assert_eq!(m.seats[0].hand.len(), 2);
    m.seats[0].talents.push(10_096);
    m.apply_battle_end_intents(0, &played, false);
    assert_eq!(m.seats[0].hand.len(), 3);
    assert_eq!(m.seats[0].exp, 57);
}

#[test]
fn resonance_37_46_78_distinguish_first_element_first_slot_and_one_element() {
    let mut m = role_match(3_000_002);
    assert_eq!(m.seats[0].talents, [109]);
    m.seats[0].grid = vec![0, 7_000_003, 7_000_069];
    m.select_resonance(0, 37).unwrap();
    assert_eq!(m.seats[0].innate_element.as_deref(), Some("wood"));
    m.seats[0].level = 4;
    m.seats[0].hand.clear();
    resonance_advance(&mut m, 66);
    assert_eq!(m.seats[0].hand.len(), 4);
    for &cid in &m.seats[0].hand {
        assert!(m
            .cards
            .as_ref()
            .unwrap()
            .get(cid)
            .unwrap()
            .name
            .contains("木灵"));
    }
    let base = role_match(3_000_005);
    assert_eq!(base.seats[0].talents, [136]);
    for seal in 7_000_068..=7_000_072 {
        let mut m = base.clone();
        m.seats[0].level = 2;
        m.seats[0].hand.clear();
        m.seats[0].grid = vec![seal, 7_000_003];
        m.select_resonance(0, 46).unwrap();
        let hp = m.seats[0].extra_max_hp;
        for i in 1..=2 {
            resonance_advance(&mut m, 66);
            assert_eq!(m.seats[0].hand.last(), Some(&seal));
            assert_eq!(m.seats[0].extra_max_hp, hp - 3 * i);
        }
        resonance_advance(&mut m, 66);
        assert_eq!(m.seats[0].extra_max_hp, hp - 6);
        assert!(m.seats[0].xian_mo.pending_card_pick.is_some());
    }
    let mut m = base;
    m.seats[0].talents.clear();
    m.seats[0].grid = vec![7_000_003, 7_000_004, 0];
    m.select_resonance(0, 78).unwrap();
    let exp = m.seats[0].exp;
    resonance_deal(&mut m, 9);
    resonance_deal(&mut m, 10);
    assert_eq!(m.seats[0].exp, exp + 3);
    m.seats[0].grid.push(7_000_069);
    resonance_deal(&mut m, 11);
    assert_eq!(m.seats[0].exp, exp + 5);
}

#[test]
fn resonance_37_maps_all_five_seals_to_the_109_combat_variants() {
    let base = role_match(3_000_002);
    for (seal, variant) in [
        (7_000_068, 30_109),
        (7_000_069, 40_109),
        (7_000_070, 50_109),
        (7_000_071, 10_109),
        (7_000_072, 20_109),
    ] {
        let mut m = base.clone();
        m.seats[0].grid = vec![0, seal, 7_000_003];
        m.seats[0].talents = vec![10_109];
        m.select_resonance(0, 37).unwrap();
        let f = m
            .build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1)
            .unwrap();
        assert_eq!(f.players.p1.talents, [variant]);
    }
}

#[test]
fn resonance_54_and_90_debit_the_personal_pool_in_both_supported_modes() {
    for season in [NO_SEASON_MECHANISM, XIAN_MO_SEASON_MECHANISM] {
        let mut cfg = config(384);
        cfg.season_mechanism = season;
        cfg.roster[0] = ProfileId::new(4_000_002, 1).unwrap();
        let mut m = attached_economy_match(cfg);
        let stock = |s: &MatchState| {
            s.pools[0]
                .as_ref()
                .unwrap()
                .remaining_for_seat(4, Some(1))
                .values()
                .sum::<i64>()
        };
        let (n, exp, pool) = (m.seats[0].hand.len(), m.seats[0].exp, stock(&m));
        let mut other = m.clone();
        m.select_resonance(0, 54).unwrap();
        assert_eq!(
            (m.seats[0].hand.len(), m.seats[0].exp, stock(&m)),
            (n + 1, exp - 1, pool - 1)
        );
        let card = m.cards.as_ref().unwrap().get(m.seats[0].hand[n]).unwrap();
        assert!(card.hp_cost > 0 && card.realm == 1 && card.sect == Some(4));
        other.select_resonance(0, 90).unwrap();
        other.seats[0].career_id = Some(1);
        resonance_advance(&mut other, 56);
        assert_eq!(other.seats[0].hand.len(), n + 6);
        assert!(other.seats[0].hand[n..n + 4].iter().all(|&id| other
            .cards
            .as_ref()
            .unwrap()
            .realm(id)
            == 2));
    }
}

#[test]
fn resonance_random_realm_grants_respect_realm_and_family() {
    let base = role_match(1_000_001);
    for (id, level, n, word, min_level) in [
        (2, 5, 3, "云剑", 1),
        (10, 4, 3, "灵剑", 3),
        (10, 5, 3, "灵剑", 4),
        (30, 5, 2, "星弈", 3),
        (65, 5, 1, "狂剑", 1),
        (98, 4, 2, "火灵", 1),
        (98, 5, 2, "火灵", 1),
        (107, 4, 2, "云剑", 1),
    ] {
        let mut m = match id {
            30 => role_match(2_000_004),
            98 => role_match(3_000_005),
            _ => base.clone(),
        };
        m.select_resonance(0, id).unwrap();
        let s = &mut m.seats[0];
        s.hand.clear();
        s.talents.clear();
        s.exp = 60;
        s.level = level - 1;
        resonance_advance(&mut m, 66);
        assert_eq!(m.seats[0].exp, 60 - n, "id={id} level={level}");
        assert_eq!(m.seats[0].hand.len(), n as usize);
        for &cid in &m.seats[0].hand {
            let card = m.cards.as_ref().unwrap().get(cid).unwrap();
            assert!(card.name.contains(word) && card.realm >= min_level);
        }
    }
}

#[test]
fn resonance_85_90_91_draw_from_the_correct_pool_and_realm() {
    let base = role_match(1_000_001);
    for (id, career) in [(85, false), (91, true)] {
        let mut m = base.clone();
        m.select_resonance(0, id).unwrap();
        let s = &mut m.seats[0];
        s.career_id = Some(1);
        s.level = 4;
        s.exp = 80;
        s.hand.clear();
        resonance_advance(&mut m, 66);
        assert_eq!((m.seats[0].exp, m.seats[0].hand.len()), (78, 2));
        for &cid in &m.seats[0].hand {
            let card = m.cards.as_ref().unwrap().get(cid).unwrap();
            assert_eq!(card.realm, 5);
            assert_eq!(if career { card.career } else { card.sect }, Some(1));
        }
    }
    let mut m = base;
    m.select_resonance(0, 90).unwrap();
    m.seats[0].hand.clear();
    resonance_advance(&mut m, 56);
    assert_eq!(m.seats[0].hand.len(), 6);
    assert!(
        m.seats[0]
            .hand
            .iter()
            .filter(|&&id| m.cards.as_ref().unwrap().realm(id) == 2)
            .count()
            >= 4
    );
}

#[test]
fn resonance_40_44_45_54_and_123_grants_on_explicit_choice() {
    let base = role_match(3_000_001);
    for (id, word) in [(40, "水灵"), (44, "金灵"), (45, "土灵")] {
        let mut m = base.clone();
        m.seats[0].hand.clear();
        m.select_resonance(0, id).unwrap();
        assert_eq!(m.seats[0].hand.len(), 1);
        assert!(m
            .cards
            .as_ref()
            .unwrap()
            .get(m.seats[0].hand[0])
            .unwrap()
            .name
            .contains(word));
    }
    let mut m = role_match(4_000_002);
    m.seats[0].hand.clear();
    m.seats[0].talents.clear();
    m.select_resonance(0, 54).unwrap();
    resonance_advance(&mut m, 66);
    assert_eq!(m.seats[0].hand.len(), 2);
    for (i, &cid) in m.seats[0].hand.iter().enumerate() {
        let card = m.cards.as_ref().unwrap().get(cid).unwrap();
        assert!(card.hp_cost > 0);
        assert_eq!(card.realm, i as i64 + 1);
    }
    let mut m = base;
    m.seats[0].hand = vec![10_013, 13, 1];
    m.seats[0].grid = vec![20_013];
    m.seats[0].talents.clear();
    m.select_resonance(0, 123).unwrap();
    resonance_advance(&mut m, 81);
    assert_eq!(m.seats[0].hand, [10_258, 258, 1, 258]);
    assert_eq!(m.seats[0].grid, [20_258]);
}

#[test]
fn resonance_86_87_88_97_and_103_thresholds_and_parity() {
    let base = role_match(1_000_001);
    for (saved, gain) in [(9, 0), (10, 1)] {
        let mut m = base.clone();
        m.select_resonance(0, 86).unwrap();
        m.seats[0].chance = saved;
        resonance_deal(&mut m, 2);
        assert_eq!(
            m.seats[0].chance,
            saved + crate::levels::chance_income(2) + gain
        );
    }
    for life in [12, 30, 60] {
        let mut m = base.clone();
        m.seats[0].life = life;
        m.select_resonance(0, 87).unwrap();
        assert_eq!(m.seats[0].life, life.max(30));
    }
    let mut m = base.clone();
    let (exp, body) = m.seats[0].breakthrough_inputs(m.xianmo.as_deref());
    m.select_resonance(0, 88).unwrap();
    assert_eq!(m.seats[0].breakthrough_inputs(m.xianmo.as_deref()), (exp + 1, body));
    for (saved, expected) in [(5, 7), (6, 6)] {
        let mut m = base.clone();
        m.select_resonance(0, 97).unwrap();
        m.seats[0].chance = saved;
        m.apply_exact_battle_loss(0, 95, 5, None, false).unwrap();
        assert_eq!(m.seats[0].chance, expected);
    }
    let mut m = base;
    let s = &m.seats[0];
    let (exp, hp, chance) = (s.exp, s.extra_max_hp, s.chance);
    m.select_resonance(0, 103).unwrap();
    let s = &m.seats[0];
    assert_eq!(
        (s.exp, s.extra_max_hp, s.chance),
        (exp + 2, hp + 2, chance + 4)
    );
    resonance_deal(&mut m, 2);
    let s = &m.seats[0];
    let after_even = chance + crate::levels::chance_income(2) + 1;
    assert_eq!(
        (s.exp, s.extra_max_hp, s.chance),
        (exp + 2, hp + 2, after_even)
    );
    resonance_deal(&mut m, 3);
    let s = &m.seats[0];
    assert_eq!(
        (s.exp, s.extra_max_hp, s.chance),
        (
            exp + 6,
            hp + 6,
            after_even + crate::levels::chance_income(3) + 4
        )
    );
}

#[test]
fn resonance_41_107_108_distinguish_early_and_late_selection() {
    let base = role_match(1_000_003);
    for (id, card) in [(41, 10_020), (107, 3), (108, 48)] {
        let mut m = base.clone();
        m.seats[0].talents.clear();
        m.seats[0].hand.clear();
        m.select_resonance(0, id).unwrap();
        m.seats[0].level = if id == 108 { 3 } else { 4 };
        resonance_advance(&mut m, 66);
        assert_eq!(m.seats[0].hand, [card]);
    }
    for (round, card, cost) in [(16, 50, 0), (17, 79, 4)] {
        let mut m = base.clone();
        m.round = round;
        let s = &mut m.seats[0];
        s.level = 5;
        s.life = 7;
        s.exp = 63;
        s.hand.clear();
        m.select_resonance(0, 108).unwrap();
        assert_eq!(m.seats[0].hand, [card]);
        assert_eq!((m.seats[0].life, m.seats[0].exp), (1, 63 - cost));
    }
}

#[test]
fn review_fixes_atomic_errors_retrain_36004_life_parity_and_25011_perm() {
    // 1. SelectTalent with invalid R115 removal must not partially mutate seat state.
    let mut m = role_match(2_000_002);
    m.select_resonance(0, 115).unwrap();
    m.phase = GamePhase::TalentSelect;
    m.seats[0].level = 4;
    m.seats[0].hand = vec![4_000_001]; // realm 1
    m.seats[0].talent_candidates = vec![42];
    m.seats[0].resonance_removals = vec![999_999]; // invalid
    let snap = m.seats[0].clone();
    assert!(m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).is_err());
    assert_eq!(m.seats[0], snap);

    // 2. SelectXianMo 7049 without pool must not leave strategy recorded.
    let mut xm = role_match(1_000_001);
    xm.config.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    xm.phase = GamePhase::Arrange;
    xm.pools[0] = None;
    let r = xm.round as i64;
    xm.seats[0].xian_mo.strategies.clear();
    xm.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: r,
        pendings: vec![7049, 24],
        selected: 0,
    });
    let snap_xm = xm.seats[0].clone();
    assert!(xm.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).is_err());
    assert_eq!(xm.seats[0], snap_xm);

    // 3. 36004 retraining clears cached derived talent fields.
    let mut rt = role_match(1_000_001);
    rt.config.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    rt.phase = GamePhase::Arrange;
    rt.round = 14;
    rt.seats[0].level = 4;
    rt.seats[0].talents = vec![1, 28, 84, 188];
    rt.seats[0].extra_draw_per_round = 1;
    rt.seats[0].talent_84_ready = true;
    rt.seats[0].pending_fzjx_levels = vec![4];
    rt.seats[0].xian_mo.strategies.clear();
    rt.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: 14,
        pendings: vec![36004, 24],
        selected: 36004,
    });
    rt.step(0, GlobalAction::UseXianMo { strategy_id: 36004 }).unwrap();
    assert_eq!(rt.seats[0].extra_draw_per_round, 0);
    assert!(!rt.seats[0].talent_84_ready);
    assert!(rt.seats[0].pending_fzjx_levels.is_empty());

    // 4. Fallback apply_life_damage honors R84 (round >= 6, -2 min 1) and consumes 105 before R106.
    let mut lf = role_match(1_000_001);
    lf.round = 6;
    lf.select_resonance(0, 84).unwrap();
    lf.seats[0].life = 50;
    lf.apply_life_damage(0, 10).unwrap();
    assert_eq!(lf.seats[0].life, 42);
    lf.apply_life_damage(0, 1).unwrap();
    assert_eq!(lf.seats[0].life, 41);

    let mut lf2 = role_match(1_000_001);
    lf2.select_resonance(0, 106).unwrap();
    lf2.seats[0].talents = vec![105];
    lf2.seats[0].life = 15;
    lf2.apply_life_damage(0, 15).unwrap();
    assert_eq!(lf2.seats[0].life, 15);
    assert!(lf2.seats[0].jiangsha_used, "105 must trigger before R106 to match exact settlement");
    assert_eq!(lf2.seats[0].resonance_flags.get("106").copied().unwrap_or(0) & 2, 0);

    // 5. 25011 publishes STABLE_BREAKTHROUGH perm.
    let mut st = role_match(1_000_001);
    let tables = st.xianmo.clone().unwrap();
    st.apply_strategy_selection(0, 25011, &tables).unwrap();
    assert_eq!(st.seats[0].perms.get(STABLE_BREAKTHROUGH), Some(&1));
}
