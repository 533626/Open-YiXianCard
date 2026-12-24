use super::*;

#[test]
fn xian_mo_2011_held_runs_with_exact_triple_and_no_battle_effect() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![2011];
    battle.players.p2.xian_mo_strategies = vec![2011];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_3005_held_runs_with_exact_triple_and_no_battle_effect() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![3005];
    battle.players.p2.xian_mo_strategies = vec![3005];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_3013_held_runs_with_exact_triple_and_no_battle_effect() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![3013];
    battle.players.p2.xian_mo_strategies = vec![3013];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7121_held_runs_with_exact_triple_and_no_battle_effect() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7121];
    battle.players.p2.xian_mo_strategies = vec![7121];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7011_held_runs_with_exact_triple_and_no_battle_effect() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7011];
    battle.players.p2.xian_mo_strategies = vec![7011];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7134_held_runs_with_exact_triple_and_no_battle_effect() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7134];
    battle.players.p2.xian_mo_strategies = vec![7134];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7038_held_runs_with_exact_triple_and_no_battle_effect() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7038];
    battle.players.p2.xian_mo_strategies = vec![7038];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7062_held_runs_with_exact_triple_and_no_battle_effect() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7062];
    battle.players.p2.xian_mo_strategies = vec![7062];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7012_held_runs_with_exact_triple_and_no_battle_effect() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7012];
    battle.players.p2.xian_mo_strategies = vec![7012];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7114_held_runs_with_exact_triple_and_no_battle_effect() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7114];
    battle.players.p2.xian_mo_strategies = vec![7114];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_30014_fumo_grid_loses_hp_and_repeats_base_rank_sustain() {
    let ring2 = original_card_definition_by_id(10_038).unwrap();
    for (round, grid, triggered) in [(7, 0, false), (8, 1, false), (8, 0, true)] {
        let mut battle = fixture(deck(ring2.clone()), deck(basic_attack()));
        battle.players.p1.xian_mo_strategies = vec![30014];
        battle
            .players
            .p1
            .xian_mo_temp_datas
            .insert("30014".into(), grid);
        let mut state = ReplayState::test_from_fixture(&battle);
        state.battle_round = Some(round);
        assert!(!state.apply_xian_mo_30014_echo_setup(PlayerSide::P1, &basic_attack(), 0, false));
        assert!(!state.apply_xian_mo_30014_echo_setup(PlayerSide::P1, &ring2, 0, true));
        assert_eq!(
            state.apply_xian_mo_30014_echo_setup(PlayerSide::P1, &ring2, 0, false),
            triggered
        );
        assert_eq!(state.p1.core.max_hp, 30);
        assert_eq!(state.p1.core.hp, if triggered { 20 } else { 30 });
    }
}

#[test]
fn xian_mo_30014_post_execute_reads_live_had_used_matching_unity_27644787() {
    // CardActionBase.cs:2689 (build 27644787) checks !cardItem.hadUsed after
    // ExecuteEffect (:1571) -> OnAfterExecuted (:3435) sets hadUsed = true
    // (:6705), so 30014 does not fire on primary Sustain plays (verified on
    // Unity 27644787 oracle xm-30014-fumo-sustain).
    let fan2 = original_card_definition_by_id(10_023).unwrap();
    for echo in [false, true] {
        let mut battle = fixture(deck(fan2.clone()), deck(basic_attack()));
        battle.players.p1.initial_anima = 2;
        if echo {
            battle.players.p1.xian_mo_strategies = vec![30014];
            battle.players.p1.xian_mo_temp_datas.insert("30014".into(), 0);
        }
        let mut state = ReplayState::test_from_fixture(&battle);
        state.battle_round = Some(8);
        state.p1.astrology.star_power = 1;
        state.execute_card_transaction(PlayerSide::P1);
        assert_eq!(state.p1.status.cannot_act, 0);
        assert_eq!(state.p1.core.hp, 30);
        assert_eq!(state.p1.astrology.star_power, 3);
    }
}

#[test]
fn xian_mo_31048_recognizes_basic_attack_with_beng_tian_step() {
    let base = original_card_definition_by_id(0).unwrap();
    for (has_step, amount) in [(false, 0), (true, 7)] {
        let mut battle = fixture(deck(base.clone()), deck(basic_attack()));
        battle.players.p1.xian_mo_strategies = vec![31048];
        let mut state = ReplayState::test_from_fixture(&battle);
        state.battle_round = Some(8);
        state.p1.beng.beng_tian_step = i64::from(has_step);
        state.p1.core.anima = 14;
        let hp = state.p2.core.hp;
        state.execute_card_transaction(PlayerSide::P1);
        assert_eq!(state.p2.core.hp, hp - base.attack.unwrap_or(3) - amount);
    }
}

#[test]
fn xian_mo_30003_switch_effect_and_30015_water_momentum_at_battle_start() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![30003, 30015];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.battle_round = Some(8);
    state.apply_verified_xian_mo_battle_start_effects(
        PlayerSide::P1,
        &crate::fixture::FixturePlayerView::from(&battle.players.p1),
    );
    assert_eq!(state.p1.core.anima, 2);
    assert_eq!(state.p1.core.guard, 0);
    assert_eq!(state.p1.elements.water_momentum, 2);
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![30003];
    battle.players.p1.xian_mo_temp_datas.insert("30003".to_string(), 1);
    let mut state = ReplayState::test_from_fixture(&battle);
    state.apply_verified_xian_mo_battle_start_effects(
        PlayerSide::P1,
        &crate::fixture::FixturePlayerView::from(&battle.players.p1),
    );
    assert_eq!(state.p1.status.recovery, 4);
}

#[test]
fn xian_mo_30017_revive_sets_hp_and_max_hp_to_5() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![30017];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.apply_verified_xian_mo_battle_start_effects(
        PlayerSide::P1,
        &crate::fixture::FixturePlayerView::from(&battle.players.p1),
    );
    assert_eq!(state.p1.fate.xian_mo_30017_revive, 0);
    state.battle_round = Some(8);
    state.apply_verified_xian_mo_battle_start_effects(
        PlayerSide::P1,
        &crate::fixture::FixturePlayerView::from(&battle.players.p1),
    );
    assert_eq!(state.p1.fate.xian_mo_30017_revive, 1);
    state.test_configure_p1(|player| {
        player.core.hp = 0;
        player.core.max_hp = 40;
    });
    assert!(state.check_xian_mo_30017_revive(PlayerSide::P1).is_some());
    assert_eq!(state.p1.core.hp, 5);
    assert_eq!(state.p1.core.max_hp, 5);
    assert_eq!(state.p1.fate.xian_mo_30017_revive, 0);
}

#[test]
fn xian_mo_31050_heals_from_round_twelve_at_eight_hexagram() {
    for (round, hexagrams, expected) in [(11, 8, 0), (12, 7, 0), (12, 8, 16), (14, 9, 18)] {
        let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
        battle.players.p1.xian_mo_strategies = vec![31050];
        battle.source = Some(crate::fixture::FixtureSource {
            round: Some(round),
            ..Default::default()
        });
        let mut state = ReplayState::test_from_fixture(&battle);
        state.p1.core.hp = 1;
        state.p1.astrology.hexagram = hexagrams;
        state.apply_turn_end_phases(PlayerSide::P1);
        assert_eq!(state.p1.core.hp, 1 + expected);
    }
}

#[test]
fn fire_seals_gain_def_and_reduce_life_by_anima_after_play_from_round_six() {
    let fire = original_card_definition_by_id(7_000_069).unwrap();
    let mut battle = fixture(deck(fire.clone()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![31033];
    for (round, expected) in [(5, 0), (6, 2)] {
        let mut state = ReplayState::test_from_fixture(&battle);
        state.battle_round = Some(round);
        state.p1.core.anima = 2;
        state.p1.core.defense = 3;
        state.apply_verified_xian_mo_after_card(PlayerSide::P1, 0, &fire, false);
        assert_eq!(state.p1.core.defense, 3 + expected);
        assert_eq!((state.p2.core.hp, state.p2.core.max_hp), (30 - expected, 30 - expected));
    }
}

#[test]
fn xian_mo_31001_matches_base_ids_only_from_the_first_two_slots() {
    let mut battle = fixture(vec![basic_attack(); 8], deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![31001];
    battle.players.p1.cards[1] = original_card_definition_by_id(1_000_002).unwrap();
    battle.players.p1.cards[2] = original_card_definition_by_id(1_000_003).unwrap();
    battle.players.p1.hand_cards = vec![1_000_003];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.battle_round = Some(6);
    for (id, matches) in [(1_020_002, true), (1_000_003, false)] {
        let card = original_card_definition_by_id(id).unwrap();
        assert_eq!(state.xian_mo_31001_is_frenzy_sword(PlayerSide::P1, &card), matches);
    }
}

#[test]
fn xian_mo_7155_grid0_grants_hexagram_at_round_12() {
    // XianMoStrategyFunctions.cs:2161: Effective(12) + Switch + !temp grid 0.
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7155];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.battle_round = Some(12);
    let card = basic_attack();
    state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &card, 0, false);
    assert_eq!(state.p1.astrology.hexagram, 5);
    let mut state = ReplayState::test_from_fixture(&battle);
    state.battle_round = Some(11);
    state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &card, 0, false);
    assert_eq!(state.p1.astrology.hexagram, 0);
}

#[test]
fn pre_borrowed_hexagram_prices_other_slots_without_overriding_replay() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7155];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.battle_round = Some(12);
    state.synthetic_decision_fallback_seed = Some(42);
    state.robust_decisions = true;
    state.fail_on_missing_decision = true;
    let hp = state.p1.core.hp;
    let card = basic_attack();
    state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &card, 0, false);
    state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &card, 1, false);
    assert!(state.evaluation_error.is_none());
    assert_eq!((state.p1.astrology.hexagram, state.p1.core.hp), (4, hp));
    state.decision_tape = vec![1, 0];
    state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &card, 1, false);
    state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &card, 1, false);
    assert!(state.decision_tape.is_empty());
    assert_eq!((state.p1.astrology.hexagram, state.p1.core.hp), (2, hp - 8));
    state.test_configure_p1(|actor| actor.astrology.hexagram = 0);
    state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &card, 2, false);
    assert_eq!(state.p1.core.hp, hp - 16);
    assert!(state.evaluation_error.is_none());
    assert!(state.current_card_execution.is_none());
    state.synthetic_decision_fallback_seed = None;
    state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &card, 2, false);
    assert!(state.evaluation_error.is_some());
}

#[test]
fn xian_mo_31013_and_31044_ignore_temporary_plays() {
    for (id, card_id) in [(31013, 1000002), (31044, 463)] {
        let mut state = xian_mo310_state(id, 11);
        let card = original_card_definition_by_id(card_id).unwrap();
        for (temporary, expected) in [(true, 0), (false, 1), (false, 2)] {
            state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &card, 0, temporary);
            let count = if id == 31013 {
                state.p2.dream_mirage.snake_shadow
            } else {
                state.p1.status.recovery
            };
            assert_eq!(count, expected);
        }
    }
}

#[test]
fn xian_mo_31023_triggers_multiple_times_in_same_turn() {
    let rear_move = original_card_definition_by_id(485).unwrap();
    let mut state = xian_mo310_state(31023, 10);
    state.p2.status.internal_injury = 3;
    let hp0 = state.p2.core.hp;
    state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &rear_move, 0, false);
    state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &rear_move, 1, false);
    assert_eq!(state.p2.core.hp, hp0 - 6);
}

#[test]
fn xian_mo_31022_rounds_both_gains_up_without_randomness() {
    let side = PlayerSide::P1;
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![31022];
    let mut s = ReplayState::test_from_fixture(&battle);
    s.battle_round = Some(8);
    s.test_configure_p1(|p| {
        p.core.hp = 1;
        p.astrology.hexagram = 1;
    });
    s.decision_tape = vec![1, 0];
    let max = s.p1.core.max_hp;
    s.modify_actor_max_hp(side, 6);
    assert_eq!(s.p1.core.max_hp, max + 8);
    s.modify_actor_hp(side, 3, false, false);
    assert_eq!(s.p1.core.hp, 5);
    s.modify_actor_hp(side, 12, false, false);
    assert_eq!(s.p1.core.hp, 20);
    assert_eq!(s.decision_tape, vec![1, 0]);
    assert_eq!(s.p1.astrology.hexagram, 1);
}

fn marked_play(state: &mut ReplayState, card: &CardDefinition, slot: usize, used: bool) {
    let runtime: crate::replay::RuntimeCard = card.clone().into();
    let context = crate::replay::flow::EffectRepetitionContext {
        physical_card: &runtime,
        origin_card: &runtime,
        source_slot: slot,
        was_slot_used: used,
        public_adjacent_beng_quan: false,
        card_completed_event_index: 0,
    };
    state.apply_xian_mo_350xx_chain(PlayerSide::P2, card, slot, &context, 1, &runtime);
}

#[test]
fn xian_mo_35001_and_35002_only_synthesize_missing_first_use_with_a_seed() {
    use crate::replay::{original_config as cfg, ReplayDecisionDomain};
    // The marked card may be a profession card. The caster supplies the sect.
    for (strategy, actor, source, observed) in [
        (35001, 1000005, 1010065, 1010035),
        (35001, 1000003, 1010034, 1010037),
        (35001, 1000004, 2000008, 1000032),
        (35001, 2000003, 4020014, 4020038),
        (35002, 2000003, 0, 1),
    ] {
        let card = cfg::original_card_definition(source).unwrap();
        let mut battle = fixture(deck(basic_attack()), deck(card.clone()));
        battle.players.p2.character_id = Some(actor);
        battle.players.p2.xian_mo_strategies = vec![strategy];
        let mut s = ReplayState::test_from_fixture(&battle);
        s.fail_on_missing_decision = true;
        s.capture_decision_events = true;
        s.battle_round = Some(13);
        s.synthetic_decision_fallback_seed = Some(17);
        marked_play(&mut s, &card, 1, false);
        assert!(s.decision_events.is_empty());
        marked_play(&mut s, &card, 0, false);
        assert!(s.evaluation_error.is_none(), "{:?}", s.evaluation_error);
        let event = &s.decision_events[0];
        let ReplayDecisionDomain::Discrete { legal_options } = &event.domain else {
            panic!()
        };
        assert_eq!(event.card_id, strategy);
        assert!(
            legal_options.contains(&observed)
                && legal_options.contains(&event.selected_option.unwrap())
        );
        if strategy == 35001 {
            assert!(legal_options.windows(2).all(|w| w[0] < w[1]));
            assert!(legal_options.iter().all(|&id| {
                cfg::original_card_sect_name(id).as_deref() == cfg::sect_name_of_character(actor)
                    && cfg::original_card_realm_level(id) == cfg::original_card_realm_level(source)
                    && cfg::original_config_rarity(id) == cfg::original_config_rarity(source)
                    && !cfg::original_card_is_hidden_or_mi_shu(id)
            }));
        } else {
            assert_eq!(legal_options, &[1]);
        }
        marked_play(&mut s, &card, 0, true);
        assert_eq!(s.decision_events.last().unwrap().selected_option, Some(0));
        let n = s.decision_events.len();
        s.decision_tape = vec![0];
        marked_play(&mut s, &card, 0, false);
        assert!(s.decision_tape.is_empty() && s.evaluation_error.is_none());
        assert_eq!(s.decision_events.len(), n);
        s.synthetic_decision_fallback_seed = None;
        marked_play(&mut s, &card, 0, true);
        assert!(s.evaluation_error.is_some());
    }
}

#[test]
fn xian_mo_35001_fanxu_empty_domain_is_seeded_only() {
    use crate::replay::{original_config as cfg, ReplayDecisionDomain};
    let card = cfg::original_card_definition(171).unwrap();
    let mut battle = fixture(deck(basic_attack()), deck(card.clone()));
    battle.players.p2.character_id = Some(4_000_004);
    battle.players.p2.xian_mo_strategies = vec![35001];
    let mut s = ReplayState::test_from_fixture(&battle);
    s.fail_on_missing_decision = true;
    s.capture_decision_events = true;
    s.battle_round = Some(17);
    s.synthetic_decision_fallback_seed = Some(17);
    marked_play(&mut s, &card, 0, false);
    assert!(s.evaluation_error.is_none());
    let e = &s.decision_events[0];
    assert_eq!(e.selected_option, Some(0));
    assert_eq!(e.domain, ReplayDecisionDomain::Discrete { legal_options: vec![0] });
    s.synthetic_decision_fallback_seed = None;
    marked_play(&mut s, &card, 0, false);
    assert!(s.evaluation_error.is_some());
}

#[test]
fn xian_mo_35003_prices_only_first_use_of_the_marked_slot_from_its_own_hand() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p2.xian_mo_strategies = vec![35003];
    battle
        .players
        .p2
        .xian_mo_temp_datas
        .insert("35003".into(), 2);
    battle.players.p2.hand_cards = vec![4000062, 7000016];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.battle_round = Some(12);
    state.synthetic_decision_fallback_seed = Some(42);
    state.capture_decision_events = true;
    state.fail_on_missing_decision = true;
    let play = |s: &mut ReplayState, slot, used| marked_play(s, &basic_attack(), slot, used);
    play(&mut state, 0, false);
    assert!(state.decision_events.is_empty());
    play(&mut state, 2, false);
    assert!(state.evaluation_error.is_none());
    assert!(matches!(
        state.decision_events[0].selected_option,
        Some(4000062 | 7000016)
    ));
    play(&mut state, 2, true);
    assert_eq!(
        state.decision_events.last().unwrap().selected_option,
        Some(-1)
    );
    state.initial_hand_card_ids[1].clear();
    play(&mut state, 2, false);
    assert_eq!(
        state.decision_events.last().unwrap().selected_option,
        Some(-1)
    );
    let n = state.decision_events.len();
    state.initial_hand_card_ids[1] = vec![0];
    state.decision_tape = vec![-1, 0];
    play(&mut state, 2, false);
    assert_eq!(state.decision_tape, vec![0]);
    assert_eq!(state.decision_events.len(), n);
    state.synthetic_decision_fallback_seed = None;
    play(&mut state, 2, true);
    assert!(state.decision_tape.is_empty() && state.evaluation_error.is_none());
    let mut masked = ReplayState::test_from_fixture(&battle);
    masked.synthetic_decision_fallback_seed = Some(42);
    masked.initial_hand_card_ids[1] = vec![0];
    masked.fail_on_missing_decision = true;
    play(&mut masked, 2, false);
    assert!(masked.evaluation_error.is_some());
    play(&mut state, 2, false);
    assert!(state.evaluation_error.is_some());
}

#[test]
fn xian_mo_7141_physique_gain_heals_and_7145_hexagram_gain_grants_star_power() {
    // BattleCharacter.cs:10919 (7141): positive TiPo also ModifyHp(delta*1).
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7141, 7145];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.test_configure_p1(|player| {
        player.core.hp -= 5;
        player.core.physique_limit = 10;
    });
    let hp0 = state.p1.core.hp;
    state.apply_physique_amount(PlayerSide::P1, 3);
    assert_eq!(state.p1.core.hp, hp0 + 3);
    assert_eq!(state.p1.core.physique, 3);
    // BattleCharacter.cs:9027 (7145): GuaXiang gain >= 3 -> XingLi += 2.
    state.gain_hexagram(PlayerSide::P1, 3);
    assert_eq!(state.p1.astrology.hexagram, 3);
    assert_eq!(state.p1.astrology.star_power, 2);
    state.gain_hexagram(PlayerSide::P1, 2);
    assert_eq!(state.p1.astrology.star_power, 2);
}

#[test]
fn xian_mo_7141_heals_into_the_new_physique_hp_capacity() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7141];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.test_configure_p1(|p| {
        p.core.hp = p.core.max_hp;
        p.core.physique_limit = 10;
    });
    let before = state.p1.core.hp;
    state.apply_physique_amount(PlayerSide::P1, 3);
    assert_eq!((state.p1.core.hp, state.p1.core.max_hp), (before + 3, before + 3));
}

#[test]
fn xian_mo_7148_chai_zhao_gain_increments_by_one() {
    // BattleCharacter.cs:8920: delta++ for ChaiZhao gains under 7148.
    let cheng_xin = original_card_definition_by_id(221).unwrap();
    let mut battle = fixture(deck(cheng_xin.clone()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7148];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.test_apply_card_effect(PlayerSide::P1, &cheng_xin, 0);
    assert_eq!(state.p1.fate.dismantle_move, 2);
    let battle = fixture(deck(cheng_xin.clone()), deck(basic_attack()));
    let mut state = ReplayState::test_from_fixture(&battle);
    state.test_apply_card_effect(PlayerSide::P1, &cheng_xin, 0);
    assert_eq!(state.p1.fate.dismantle_move, 1);
}

#[test]
fn xian_mo_7147_slot7_spends_anima_and_hexagram_for_scaled_attack() {
    // CardActionBase.cs:5986: captures anima+GuaXiang, clears both, attacks.
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7147];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.test_configure_p1(|player| {
        player.core.anima = 2;
        player.astrology.hexagram = 1;
    });
    let foe_hp = state.p2.core.hp;
    let card = basic_attack();
    state.apply_verified_xian_mo_after_card(PlayerSide::P1, 7, &card, false);
    assert_eq!(state.p1.core.anima, 0);
    assert_eq!(state.p1.astrology.hexagram, 0);
    assert_eq!(state.p2.core.hp, foe_hp - 14);
}
