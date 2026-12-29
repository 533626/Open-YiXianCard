use super::test_support::{default_fixture, fill_deck, make_player, original_card};
use super::{Element, ReplayState};
use crate::fixture::BattleFixture;
use crate::model::PlayerSide::{P1, P2};

fn fixture(ids: &[i64], tape: &[i64]) -> BattleFixture {
    let player = |ids: &[i64]| {
        let cards = fill_deck(
            ids.iter().copied().map(original_card).collect(),
            original_card(0),
        );
        make_player(cards, 5, 120, Some(0), 8, Some(6))
    };
    let mut fixture = default_fixture(player(ids), player(&[]));
    fixture.decision_tape = tape.to_vec();
    fixture
}

#[test]
fn each_temporary_card_uses_recorded_ids_and_restores_the_physical_slot() {
    for base in [352, 353, 354, 355, 358, 359, 360, 361, 362, 363, 364, 365] {
        for level in 0..=if base == 363 { 0 } else { 2 } {
            let id = base + 10_000 * level;
            let tape = if matches!(base, 355 | 358 | 361 | 362) {
                vec![-1, 1_000_001, 77]
            } else {
                vec![1_000_001, 77]
            };
            let mut state = ReplayState::test_from_fixture(&fixture(&[id], &tape));
            state.test_apply_card_effect(P1, &original_card(id), 0);
            assert_eq!(
                state.p2.core.hp,
                114 - if base == 353 { 3 + level } else { 0 },
                "id {id}"
            );
            assert_eq!(
                state.p1.core.defense,
                if base == 354 { 5 + 2 * level } else { 0 },
                "id {id}"
            );
            assert_eq!(
                state.p1.turn.agility,
                if base == 359 { 5 + 5 * level } else { 0 },
                "id {id}"
            );
            assert_eq!(state.test_actor_card(P1, 0).id, id);
            assert_eq!(state.decision_tape, vec![77], "id {id}");
        }
    }
}

#[test]
fn draws_preserve_rear_move_state_and_pass_through_action_again() {
    let mut first = ReplayState::test_from_fixture(&fixture(&[355], &[446, 446]));
    first.test_execute_one_card(P1);
    assert_eq!(first.p2.core.hp, 120);
    assert_eq!(first.p2.status.weakness, 0);
    let mut repeat = ReplayState::test_from_fixture(&fixture(&[355], &[446, 446]));
    repeat.p1.deck.slots[0].used = true;
    repeat.test_execute_one_card(P1);
    assert_eq!(repeat.p2.core.hp, 108);
    let mut extra = ReplayState::test_from_fixture(&fixture(&[359], &[1_000_036]));
    extra.test_apply_card_effect(P1, &original_card(359), 0);
    assert_eq!(extra.p1.turn.extra_actions, 1);
    assert_eq!(extra.p1.core.anima, 0);
    assert_eq!(extra.p2.core.hp, 110);
}

#[test]
fn nested_draws_consume_their_own_parameters_before_the_next_id() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(&[355], &[352, 1_000_001, 1_000_001, 77]));
    state.test_execute_one_card(P1);
    assert_eq!(state.p2.core.hp, 108);
    assert_eq!(state.decision_tape, vec![77]);
    assert_eq!(state.test_actor_card(P1, 0).id, 355);
}

#[test]
fn zou_ma_damage_uses_recorded_side_and_bypasses_wound_bonus() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(&[356, 357, 357, 357], &[0, 1, -1, 77]));
    state.test_execute_one_card(P1);
    state.add_external_injury(P2, 3);
    state.gain_defense(P2, 2);
    state.test_play_actor_turn();
    assert_eq!(state.p2.core.hp, 112);
    state.test_play_actor_turn();
    assert_eq!(state.p1.core.hp, 113);
    state.test_play_actor_turn();
    assert_eq!((state.p1.core.hp, state.p2.core.hp), (113, 112));
    assert_eq!(state.decision_tape, vec![77]);
}

#[test]
fn missing_or_unknown_draw_fails_strict_replay_but_recorded_miss_does_not() {
    for (tape, missing) in [(vec![], true), (vec![999_999_990], true), (vec![-1], false)] {
        let mut state = ReplayState::test_from_fixture(&fixture(&[352], &tape));
        state.fail_on_missing_decision = true;
        state.test_execute_one_card(P1);
        assert_eq!(state.evaluation_error.is_some(), missing);
        assert_eq!(state.p2.core.hp, 120);
        assert_eq!(state.test_actor_card(P1, 0).id, 352);
    }
}

#[test]
fn hua_dian_retrigger_uses_trigger_grid_not_source_slot() {
    let mut state = ReplayState::test_from_fixture(&fixture(&[0, 7_000_003, 0, 7_000_006], &[]));
    let card = original_card(447);
    state.dispatch_opening_effect(P1, &card, 6, 2, &[]);
    assert!(state.is_element_activated(P1, Element::Wood));
    assert!(state.is_element_activated(P1, Element::Water));
}

#[test]
fn ce_ma_records_minimum_realm_stack_without_rerolling_the_tape() {
    for (id, stacks) in [(357, 2), (10_357, 3), (20_357, 5)] {
        let mut state = ReplayState::test_from_fixture(&fixture(&[id], &[77]));
        state.test_execute_one_card(P1);
        assert_eq!(state.p1.chance.ce_ma_yang_bian, stacks);
        assert_eq!(state.decision_tape, vec![77]);
    }
}

#[test]
fn zhu_si_ma_ji_caps_life_after_either_matching_effect_without_healing() {
    for (id, cap) in [(360, 10), (10_360, 5), (20_360, 1)] {
        for tape in [vec![10_000_017, 77], vec![4_000_006, 3, 77]] {
            let mut state = ReplayState::test_from_fixture(&fixture(&[id], &tape));
            state.test_execute_one_card(P1);
            assert_eq!(state.p2.core.hp, cap);
            assert_eq!(state.decision_tape, vec![77]);
        }
    }
    let mut state = ReplayState::test_from_fixture(&fixture(&[360], &[10_000_017]));
    state.p2.core.hp = 12;
    state.test_execute_one_card(P1);
    assert_eq!(state.p2.core.hp, 5);
}

#[test]
fn raw_percentile_is_strictly_below_threshold_and_keeps_hexagrams() {
    for (id, threshold, attack) in [(368, 10, 20), (10_368, 15, 26), (20_368, 25, 26)] {
        for (roll, bonus) in [(threshold - 1, 2026), (threshold, 0)] {
            let mut fixture = fixture(&[id], &[roll, 77]);
            fixture.players.p2.base_max_hp = 2500;
            let mut state = ReplayState::test_from_fixture(&fixture);
            state.gain_hexagram(P1, 1);
            state.test_execute_one_card(P1);
            assert_eq!(state.p2.core.hp, 2500 - attack - bonus);
            assert_eq!(state.p1.astrology.hexagram, 1);
            assert_eq!(state.decision_tape, vec![77]);
        }
    }
}

#[test]
fn long_ma_fills_physique_and_refills_emptied_hexagrams_only() {
    let mut state = ReplayState::test_from_fixture(&fixture(&[370], &[]));
    state.test_execute_one_card(P1);
    assert_eq!(state.p1.core.physique, 5);
    assert_eq!(state.p1.elements.long_ma_spirit, 1);
    assert_eq!(state.p1.astrology.hexagram, 1);
    state.gain_hexagram(P1, 1);
    assert_eq!(state.modify_hexagram(P1, -1), -1);
    assert_eq!(state.p1.astrology.hexagram, 1);
    assert_eq!(state.modify_hexagram(P1, -1), -1);
    assert_eq!(state.p1.astrology.hexagram, 1);

    state.p1.astrology.dream_thunder_hexagram = 1;
    assert_eq!(state.modify_hexagram(P1, -1), -1);
    assert_eq!(state.p1.astrology.hexagram, 2);
    assert_eq!(state.p1.astrology.lost_hexagram, 3);
}

#[test]
fn diao_hu_opens_with_enemy_weakness_and_only_attacks_on_rear_move() {
    for (id, weakness, attack) in [(446, 3, 6), (10_446, 4, 8), (20_446, 5, 10)] {
        for used in [false, true] {
            let mut state = ReplayState::test_from_fixture(&fixture(&[id], &[]));
            assert_eq!(state.p2.status.weakness, weakness);
            state.p1.deck.slots[0].used = used;
            let again = state.test_execute_one_card(P1);
            assert_eq!(state.p2.core.hp, 120 - if used { attack } else { 0 });
            assert_eq!(again, used);
        }
    }
}

#[test]
fn hua_dian_opens_on_both_active_neighbors_and_counts_distinct_elements() {
    for (id, gain) in [(447, 2), (10_447, 3), (20_447, 4)] {
        let mut fixture = fixture(&[id, 7_000_003, 7_000_003, 7_000_006], &[]);
        fixture.players.p1.active_slot_count = 4;
        let mut state = ReplayState::test_from_fixture(&fixture);
        assert!(state.is_element_activated(P1, Element::Wood));
        assert!(state.is_element_activated(P1, Element::Water));
        state.test_execute_one_card(P1);
        assert_eq!(state.p1.core.anima, gain);
        assert_eq!(state.p1.core.hp, 120 + 2 * gain);
        assert_eq!(state.p1.core.max_hp, 120 + 2 * gain);
    }
}
