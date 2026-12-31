//! Synthetic counterexamples only. No player data is needed to exercise either rule set.
use super::effect_invocation::TemporaryInvocationSpec;
use super::test_support::{
    basic_attack_card, default_fixture, make_player, original_card, resize_deck,
};
use super::ReplayState;
use crate::fixture::{BattleFixture, FixturePlayerView, FixtureSource};
use crate::model::PlayerSide::P1;

fn fixture(ranked: bool) -> BattleFixture {
    let player = || {
        make_player(
            resize_deck(vec![], basic_attack_card()),
            5,
            100,
            None,
            8,
            None,
        )
    };
    let mut battle = default_fixture(player(), player());
    battle.source = Some(FixtureSource {
        game_mode: Some(3),
        round: Some(14),
        ranked_server_rules: ranked,
        ..Default::default()
    });
    battle
}

#[test]
fn card_resonance_sword_embryo_hooks_and_forging_round_thresholds() {
    for (id, round, gain, attacks) in [(15, 6, 0, 1), (15, 7, 1, 1), (15, 16, 2, 1),
                                        (14, 12, 0, 1), (14, 13, 0, 2)] {
        let mut battle = fixture(true);
        battle.source.as_mut().unwrap().round = Some(round);
        battle.players.p1.talent_resonance_id = Some(id);
        battle.players.p1.cards[0] = original_card(19);
        let mut state = ReplayState::test_from_fixture(&battle);
        let before = state.p1.core.anima;
        state.test_execute_one_card(P1);
        assert_eq!(state.p1.core.anima - before, gain);
        assert_eq!(state.p1.turn.turn_attack_segments, attacks);
    }
    let mut battle = fixture(true);
    battle.players.p1.talent_resonance_id = Some(111);
    battle.players.p1.talents = vec![10_093, 20_093];
    let mut state = ReplayState::test_from_fixture(&battle);
    let card = original_card(19);
    state.p1.status.attack_reduction = 30;
    state.p1.status.weakness = 1;
    let before = state.p2.core.hp;
    state.test_apply_card_effect(P1, &card, 0);
    assert_eq!(before - state.p2.core.hp, card.attack.unwrap());
    assert_eq!(state.p1.sword.water_month_sword_formation, 1);
    assert!(!state.p1.turn.ignore_attack_reduction);
    assert_eq!(state.p1.turn.ignore_weakness_attacks, 0);
}

#[test]
fn card_resonance_first_grid_formation_spirit_sword_and_realm_refunds() {
    for (id, card, slot, temporary, gain) in [
        (89, 0, 0, false, 2), (89, 0, 0, true, 0), (89, 0, 1, false, 0),
        (18, 1_000_051, 1, false, 1), (62, 1_000_007, 1, false, 2),
        (117, 1_000_042, 0, false, 2), (117, 1_000_001, 0, false, 0),
    ] {
        let mut battle = fixture(true);
        battle.players.p1.talent_resonance_id = Some(id);
        let mut state = ReplayState::test_from_fixture(&battle);
        let before = state.p1.core.anima;
        for _ in 0..2 {
            state.apply_before_execute_effect_hooks(P1, &original_card(card), slot, temporary);
        }
        assert_eq!(state.p1.core.anima - before, gain, "resonance {id}");
    }
}

#[test]
fn card_resonance_anima_shortage_with_or_without_talent_142() {
    for (round, talent, hp, anima, gua) in [(7, true, 3, 3, 3), (8, true, 7, 4, 4), (8, false, 3, 1, 0)] {
        let mut battle = fixture(true);
        battle.source.as_mut().unwrap().round = Some(round);
        battle.players.p1.talent_resonance_id = Some(33);
        if talent {
            battle.players.p1.talents.push(142);
        }
        let mut state = ReplayState::test_from_fixture(&battle);
        let before = (state.p1.core.max_hp, state.p1.core.anima);
        state.apply_anima_shortage_fallback(P1, &original_card(0));
        assert_eq!(state.p1.core.max_hp - before.0, hp);
        assert_eq!(state.p1.core.anima - before.1, anima);
        assert_eq!(state.p1.astrology.hexagram, gua);
    }
}

#[test]
fn card_resonance_calculation_defends_or_chases_and_rewards_first_use() {
    for (life, defense, chase) in [(11, 12, 0), (10, 0, 1), (9, 0, 1)] {
        let mut battle = fixture(true);
        battle.players.p1.talent_resonance_id = Some(121);
        battle.players.p1.talents.push(274);
        let mut state = ReplayState::test_from_fixture(&battle);
        state.p1.core.temp_life = life;
        state.p2.core.temp_life = 10;
        state.test_apply_card_effect(P1, &original_card(22), 0);
        assert_eq!(state.p1.core.defense, defense);
        assert_eq!(state.p1.turn.extra_actions, chase);
        assert_eq!(state.p1.turn.agility, 10);
    }
}

#[test]
fn card_resonance_star_burst_and_cat_attacks_reset_per_turn() {
    for (id, card, attacks, wounds) in [(120, 10, 3, 0), (11, 8, 2, 2)] {
        let mut battle = fixture(true);
        battle.players.p1.talent_resonance_id = Some(id);
        let mut state = ReplayState::test_from_fixture(&battle);
        let mut attack = original_card(card);
        attack.attack_count = Some(1);
        for _ in 0..2 {
            state.test_apply_card_effect(P1, &attack, 0);
        }
        assert_eq!(state.p1.turn.turn_attack_segments, attacks, "resonance {id}");
        assert_eq!(state.p2.status.external_injury, wounds);
        state.apply_turn_end_phases(P1);
        assert!(!state.p1.identity.talent_resonance_temp_flags.contains(&id));
    }
}

#[test]
fn card_resonance_attack_carries_and_defense_decay_boundaries() {
    let mut battle = fixture(true);
    battle.players.p1.talent_resonance_id = Some(5);
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.sword.sword_intent = 8;
    let cap = state.p2.core.max_hp;
    state.test_apply_card_effect(P1, &original_card(0), 0);
    assert_eq!(state.p2.core.max_hp, cap - 4);
    assert_eq!(state.p1.sword.sword_intent, 5);
    state.test_apply_card_effect(P1, &original_card(0), 0);
    assert_eq!(state.p2.core.max_hp, cap - 6);

    battle.players.p1.talent_resonance_id = Some(6);
    for (defense, expected) in [(10, 10), (11, 5)] {
        let mut state = ReplayState::test_from_fixture(&battle);
        state.p1.core.defense = defense;
        state.apply_turn_start_phases(P1);
        assert_eq!(state.p1.core.defense, expected);
        state.test_apply_card_effect(P1, &original_card(0), 0);
        assert_eq!(state.p1.turn.next_turn_defense, 1);
    }
}

#[test]
fn card_resonance_wood_upgrade_and_mystic_heart_are_recorded_in_battle() {
    let mut battle = fixture(true);
    battle.players.p1.talent_resonance_id = Some(125);
    battle.players.p1.cards[0] = original_card(7_000_003);
    let mut state = ReplayState::test_from_fixture(&battle);
    state.test_apply_card_effect(P1, &original_card(20), 0);
    assert_eq!(state.p1.fate.next_wood_upgrades, 3);
    state.test_execute_one_card(P1);
    assert_eq!(state.p1.fate.next_wood_upgrades, 2);
    assert_eq!(state.p1.deck.slots[0].card.id, 7_010_003);
    assert_eq!(state.p1.deck.slots[0].permanent_id, 7_000_003);

    battle.players.p1.talent_resonance_id = Some(135);
    let mut state = ReplayState::test_from_fixture(&battle);
    state.test_apply_card_effect(P1, &original_card(81), 0);
    assert_eq!(state.p1.fate.resonance_mystic_heart_enter_profound, 1);
    assert_eq!(state.p2.fate.resonance_mystic_heart_enter_profound, 1);
}

#[test]
fn card_resonance_ignore_defense_only_after_successful_chase_and_no_attack_sword_intent() {
    let mut battle = fixture(true);
    battle.players.p1.talent_resonance_id = Some(7);
    let mut chase = original_card(0);
    chase.action_again = Some(true);
    battle.players.p1.cards[0] = chase;
    let mut state = ReplayState::test_from_fixture(&battle);
    assert!(state.test_execute_one_card(P1));
    assert_eq!(state.p1.turn.ignore_defense_attacks, 1);
    state.p2.core.defense = 20;
    let hp = state.p2.core.hp;
    state.test_execute_one_card(P1);
    assert_eq!(hp - state.p2.core.hp, 4);
    assert_eq!(state.p1.turn.ignore_defense_attacks, 0);

    battle.players.p1.talent_resonance_id = Some(3);
    let mut state = ReplayState::test_from_fixture(&battle);
    state.apply_turn_end_phases(P1);
    assert_eq!(state.p1.sword.sword_intent, 1);
}

#[test]
fn card_resonance_cloud_conversion_survives_other_cards_and_stance_switch_rewards() {
    let mut battle = fixture(true);
    battle.players.p1.talent_resonance_id = Some(109);
    let mut state = ReplayState::test_from_fixture(&battle);
    state.test_apply_card_effect(P1, &original_card(15), 0);
    state.test_apply_card_effect(P1, &original_card(0), 0);
    assert_eq!(state.p1.sword.cloud_chain, 2);

    battle.players.p1.talent_resonance_id = Some(94);
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.beng.quan_stance = 1;
    state.test_apply_card_effect(P1, &original_card(222), 0);
    assert_eq!(state.p1.core.defense, 5);
    state.test_apply_card_effect(P1, &original_card(222), 0);
    assert_eq!(state.p1.core.physique, 2);
}

#[test]
fn card_resonance_before_card_debuffs_healing_and_thunder_flag_follow_the_active_card() {
    let mut battle = fixture(true);
    battle.players.p1.talent_resonance_id = Some(22);
    let mut state = ReplayState::test_from_fixture(&battle);
    state.apply_before_execute_effect_hooks(P1, &original_card(5), 0, false);
    assert_eq!(state.p2.status.internal_injury, 1);
    assert_eq!(state.p2.status.entangle, 1);

    battle.players.p1.talent_resonance_id = Some(79);
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.core.hp = 50;
    state.apply_before_execute_effect_hooks(P1, &original_card(10_000_001), 0, false);
    assert_eq!(state.p1.core.hp, 53);

    battle.players.p1.talent_resonance_id = Some(126);
    let mut state = ReplayState::test_from_fixture(&battle);
    let before = state.p1.core.max_hp;
    state.apply_before_execute_effect_hooks(P1, &original_card(42), 0, true);
    state.apply_before_execute_effect_hooks(P1, &original_card(81), 0, false);
    state.apply_before_execute_effect_hooks(P1, &original_card(0), 0, false);
    assert_eq!(state.p1.core.max_hp - before, 14);

    battle.players.p1.talent_resonance_id = Some(71);
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.core.anima = 2;
    state.apply_before_execute_effect_hooks(P1, &original_card(29), 0, false);
    assert!(!state.consume_original_random_hexagram_side_effects(P1));
    assert_eq!(state.p1.core.anima, 1);
    state.apply_before_execute_effect_hooks(P1, &original_card(0), 0, false);
    assert!(!state.consume_original_random_hexagram_side_effects(P1));
    assert_eq!(state.p1.core.anima, 1);
}

#[test]
fn seven_wounds_samples_injury_between_hits() {
    let cast = |ranked| {
        let mut state = ReplayState::test_from_fixture(&fixture(ranked));
        state.p1.status.leaf_pluck_flying_leaf = 3;
        state.test_apply_card_effect(P1, &original_card(469), 0);
        assert_eq!(state.p2.status.internal_injury, 6);
        state.p2.core.hp
    };
    assert_eq!(cast(false) - cast(true), 3);
}

#[test]
fn chain_copy_preserves_the_outer_first_use_for_pursuit_only_once() {
    for (ranked, expected) in [(false, 1), (true, 1)] {
        let mut battle = fixture(ranked);
        let player = &mut battle.players.p1;
        player.cards[0] = original_card(1_000_051);
        player.cards[1] = original_card(1_000_064);
        player.cards[2] = original_card(1_000_064);
        player.xian_mo_strategies = vec![13006];
        player.xian_mo_temp_datas.insert("13006".into(), 2);
        let mut state = ReplayState::test_from_fixture(&battle);
        state.p1.deck.queue = vec![2];
        state.test_execute_one_card(P1);
        assert_eq!(state.p1.fate.xian_mo_13006_triggered, expected);
        assert!(state.p1.deck.slots[2].used);
        assert!(!state.p1.deck.slots[1].used);
        assert!(!state.p1.deck.slots[0].used);
    }
}

#[test]
fn card_262_preserves_outer_first_use_for_pursuit_only_on_ranked_server() {
    for (ranked, expected) in [(false, 1), (true, 1)] {
        let mut battle = fixture(ranked);
        battle.decision_tape = vec![1_000_063];
        let player = &mut battle.players.p1;
        player.cards[0] = original_card(262);
        player.xian_mo_strategies = vec![13006];
        player.xian_mo_temp_datas.insert("13006".into(), 0);
        let mut state = ReplayState::test_from_fixture(&battle);
        state.p1.deck.queue = vec![0];
        state.test_execute_one_card(P1);
        assert_eq!(state.p1.fate.xian_mo_13006_triggered, expected);
        assert!(state.p1.deck.slots[0].used);
    }
}

#[test]
fn strategy_7149_uses_live_physique_only_for_ranked_non_mirrors() {
    for (ranked, mirror, gain) in [(false, false, 3), (true, false, 3), (true, true, 2)] {
        let mut battle = fixture(ranked);
        let mut state = ReplayState::test_from_fixture(&battle);
        let player = &mut battle.players.p1;
        player.is_mirror = mirror;
        player.xian_mo_strategies = vec![7149];
        player.permanent_buff_temp_datas.insert("10023".into(), 74);
        state.p1.core.physique = 77;
        let before = state.p1.core.anima;
        state.apply_verified_xian_mo_battle_start_effects(P1, &FixturePlayerView::from(&*player));
        assert_eq!(state.p1.core.anima - before, gain);
    }
}

#[test]
fn strategy_31001_requires_an_equipped_match_even_inside_nested_copies() {
    for (ranked, equipped, matches) in [
        (false, false, false),
        (true, false, false),
        (true, true, true),
    ] {
        let mut battle = fixture(ranked);
        battle.source.as_mut().unwrap().round = Some(10);
        battle.players.p1.xian_mo_strategies = vec![31001];
        battle.players.p1.cards[0] = original_card(10_341);
        if equipped {
            battle.players.p1.cards[1] = original_card(1_010_051);
        }
        let mut state = ReplayState::test_from_fixture(&battle);
        let sword = original_card(1_000_051);
        let spec = TemporaryInvocationSpec::physical(0);
        state
            .with_temporary_effect_invocation(P1, &sword, spec, |state, _| {
                assert_eq!(state.xian_mo_31001_is_frenzy_sword(P1, &sword), matches);
                state
                    .with_temporary_effect_invocation(P1, &sword, spec, |state, _| {
                        assert_eq!(state.xian_mo_31001_is_frenzy_sword(P1, &sword), matches);
                    })
                    .unwrap();
            })
            .unwrap();
        assert_eq!(state.p1.deck.slots[0].card.id, 10_341);
    }
}

#[test]
fn borrowed_stance_switch_finishes_post_attack_cleanup() {
    for (ranked, remaining) in [(false, 0), (true, 0)] {
        let mut battle = fixture(ranked);
        battle.players.p1.character_id = Some(4_000_003);
        battle.players.p1.xian_mo_strategies = vec![27023];
        battle.players.p1.cards[0] = original_card(222);
        let mut state = ReplayState::test_from_fixture(&battle);
        state.p1.beng.quan_stance = 0;
        state.p1.beng.gun_stance = 1;
        state.p1.beng.beng_tian_step = 1;
        state.p1.beng.beng_quan_chuo = 2;
        state.test_execute_one_card(P1);
        assert_eq!(state.p1.beng.quan_stance, 1);
        assert_eq!(state.p1.beng.beng_quan_chuo, remaining);
        assert_eq!(state.p1.beng.consumed_beng_quan_chuo, remaining);
    }
}

#[test]
fn strategy_30014_consumes_echo_buff_in_both_modes() {
    for (ranked, round, grid, echo_stacks, echo) in [
        (false, 8, 0, 1, true),
        (true, 7, 0, 1, false),
        (true, 8, 1, 1, false),
        (true, 8, 0, 0, false),
        (true, 8, 0, 1, true),
    ] {
        let mut battle = fixture(ranked);
        battle.players.p1.cards[0] = original_card(10_023);
        battle.players.p1.initial_anima = 2;
        battle.players.p1.xian_mo_strategies = vec![30014];
        battle
            .players
            .p1
            .xian_mo_temp_datas
            .insert("30014".into(), grid);
        let mut state = ReplayState::test_from_fixture(&battle);
        state.battle_round = Some(round);
        state.p1.astrology.star_power = 1;
        state.p1.formations.xian_mo_30014_echo = echo_stacks;
        let before = state.p1.core.hp;
        state.test_execute_one_card(P1);
        assert_eq!(before - state.p1.core.hp, if echo { 10 } else { 0 });
        assert_eq!(state.p1.astrology.star_power, if echo { 4 } else { 3 });
        assert_eq!(
            state.p1.formations.xian_mo_30014_echo,
            echo_stacks - i64::from(echo)
        );
    }
}

#[test]
fn hexagram_formats_preserve_subsequent_rolls_and_distinguish_conversion() {
    use crate::fixture::RankedHexagramProtocol::{Current, Flagged, Legacy};
    for (format, expected_refund) in [(Legacy, 0), (Current, 2), (Flagged, 2)] {
        for (card, roll) in [(4_000_063, 10), (4_010_091, 9)] {
            let mut battle = fixture(true);
            let source = battle.source.as_mut().unwrap();
            // Before the round-11 enhancement each conversion makes just one hexagram.
            source.round = Some(10);
            source.ranked_hexagram_protocol = Some(format);
            battle.players.p1.initial_anima = 2;
            battle.players.p1.xian_mo_strategies = vec![31014];
            battle.players.p1.cards[0] = original_card(card);
            battle.decision_tape = if format == Flagged {
                vec![roll, 1, roll, 1, 77]
            } else {
                vec![roll, roll, 77]
            };
            let mut state = ReplayState::test_from_fixture(&battle);
            state.test_execute_one_card(P1);
            let received = if card == 4_000_063 {
                state.p1.core.anima
            } else {
                state.p1.astrology.hexagram
            };
            assert_eq!(received, expected_refund, "{format:?} {card}");
            assert_eq!(state.decision_tape, [77]);
        }
    }
}

#[test]
fn card_4000063_defaults_to_current_and_supports_explicit_legacy_protocol() {
    use crate::fixture::RankedHexagramProtocol::Legacy;
    let cast = |ranked,
                protocol: Option<crate::fixture::RankedHexagramProtocol>,
                xianmo_31014: bool,
                zm_stars: i64,
                hexagram: i64,
                anima: i64| {
        let mut battle = fixture(ranked);
        let source = battle.source.as_mut().unwrap();
        source.round = Some(10);
        source.ranked_hexagram_protocol = protocol;
        battle.decision_tape = vec![13, 13];
        battle.players.p1.cards[0] = original_card(4_010_063);
        battle.players.p1.initial_anima = anima;
        if xianmo_31014 {
            battle.players.p1.xian_mo_strategies = vec![31014];
        }
        let mut state = ReplayState::test_from_fixture(&battle);
        state.battle_round = Some(10);
        state.p1.astrology.hexagram = hexagram;
        if zm_stars > 0 {
            state.p1.astrology.zi_mang_xing_bao = 1;
            state.p1.astrology.star_power = zm_stars;
        }
        state.test_execute_one_card(P1);
        (
            state.p1.core.anima,
            state.p1.astrology.hexagram,
            state.p1.astrology.star_power,
        )
    };

    // Both client and current ranked server (Build 27685464) use
    // ConsumeGuaXiangForRandom() by default; historical pre-roll replays
    // opt into Legacy explicitly via rankedHexagramProtocol.
    assert_eq!(cast(false, None, true, 0, 0, 2), (2, 0, 0));
    assert_eq!(cast(true, None, true, 0, 0, 2), (2, 0, 0));
    assert_eq!(cast(true, Some(Legacy), true, 0, 0, 2), (0, 0, 0));

    // Under ZiMangXingBao with star power and hexagram: default returns false
    // without refunding anima; explicit Legacy saw pre-roll hexagram and refunds.
    assert_eq!(cast(false, None, false, 2, 1, 0), (0, 1, 0));
    assert_eq!(cast(true, None, false, 2, 1, 0), (0, 1, 0));
    assert_eq!(cast(true, Some(Legacy), false, 2, 1, 0), (2, 1, 0));

    // With ordinary hexagram stacks, all modes refund +1 anima per hit.
    assert_eq!(cast(false, None, false, 0, 2, 0), (2, 0, 0));
    assert_eq!(cast(true, None, false, 0, 2, 0), (2, 0, 0));
    assert_eq!(cast(true, Some(Legacy), false, 0, 2, 0), (2, 0, 0));
}

#[test]
fn explicit_flagged_hexagram_protocol_works_across_game_modes_1_2_3_and_single_empty_tape_error() {
    use crate::fixture::RankedHexagramProtocol::Flagged;
    for game_mode in [1, 2, 3] {
        let mut battle = fixture(false);
        let source = battle.source.as_mut().unwrap();
        source.game_mode = Some(game_mode);
        source.round = Some(10);
        source.ranked_hexagram_protocol = Some(Flagged);
        battle.players.p1.initial_anima = 2;
        battle.players.p1.cards[0] = original_card(4_000_063);
        battle.decision_tape = vec![10, 1, 10, 0, 77];
        let mut state = ReplayState::test_from_fixture(&battle);
        state.test_execute_one_card(P1);
        assert_eq!(state.p1.core.anima, 3, "game_mode={game_mode}");
        assert_eq!(state.decision_tape, [77], "game_mode={game_mode}");
    }
    // Empty tape in Flagged mode reports missing hexagram consumption flag cleanly.
    let mut battle = fixture(true);
    let source = battle.source.as_mut().unwrap();
    source.round = Some(10);
    source.ranked_hexagram_protocol = Some(Flagged);
    battle.players.p1.cards[0] = original_card(4_000_063);
    battle.decision_tape = vec![10];
    let mut state = ReplayState::<true>::from_fixture(&battle, true).unwrap();
    state.test_execute_one_card(P1);
    let err = state.evaluation_error.expect("missing flag must fail closed").to_string();
    assert!(err.contains("hexagram consumption flag"), "unexpected error: {err}");
    assert!(!err.contains("invalid hexagram consumption flag"));
}
