use super::test_support::{default_fixture, fill_deck, make_player, original_card};
use super::{Element, ReplayState};
use crate::fixture::{BattleFixture, FixtureSource};
use crate::model::PlayerSide::{P1, P2};

fn opening(id: i64, round: i64, cards: &[i64]) -> BattleFixture {
    let deck = |ids: &[i64]| {
        let cards = fill_deck(
            ids.iter().copied().map(original_card).collect(),
            original_card(0),
        );
        make_player(cards, 5, 120, Some(0), 8, Some(6))
    };
    let mut f = default_fixture(deck(cards), deck(&[]));
    f.source = Some(FixtureSource {
        round: Some(round),
        ..Default::default()
    });
    f.players.p1.talent_resonance_id = Some(id);
    f.players.p1.last_round_life = Some(20);
    f
}

#[test]
fn resonance_opening_upgrades_scan_distinct_active_slots_and_keep_permanent_ids() {
    for (id, gate, card, count) in [
        (9, 14, 1_000_009, 2),
        (21, 0, 1_000_016, 2),
        (24, 13, 1_000_009, 2),
        (26, 4, 4_000_003, 1),
        (35, 0, 7_000_003, 1),
        (39, 6, 7_000_016, 2),
        (40, 13, 7_000_006, 1),
        (56, 11, 73, 1),
        (66, 12, 1_010_001, 1),
        (80, 9, 10_000_004, 1),
        (92, 3, 1_000_001, 2),
        (99, 14, 9, 1),
        (128, 13, 38, 1),
        (133, 12, 10_000_001, 2),
    ] {
        for enabled in [false, true] {
            let mut f = opening(id, if enabled { gate } else { gate - 1 }, &[card; 3]);
            f.players.p1.hand_cards = vec![1; 6];
            if !enabled && gate == 0 {
                f.players.p1.last_round_life = Some(31);
            }
            let state = ReplayState::test_from_fixture(&f);
            let n = if enabled {
                count
            } else {
                usize::from(id == 24)
            };
            for (i, slot) in state.p1.deck.slots.iter().take(3).enumerate() {
                assert_eq!(
                    slot.card.id,
                    if i < n { card + 10_000 } else { card },
                    "id={id}, slot={i}"
                );
                assert_eq!(slot.permanent_id, card);
            }
        }
    }
}

#[test]
fn resonance_opening_uses_life_round_and_the_actual_first_seat() {
    let start = |id, round| ReplayState::test_from_fixture(&opening(id, round, &[]));
    assert_eq!(start(2, 1).p1.sword.cloud_chain, 2);
    assert_eq!(start(8, 1).p1.core.defense, 30);
    let state = start(20, 1);
    assert_eq!((state.p1.core.hp, state.p1.core.max_hp), (120, 140));
    assert_eq!(start(45, 13).p1.elements.earth_eight_wastes, 2);
    assert_eq!(start(58, 11).p1.core.physique, 1);
    assert_eq!(start(58, 12).p1.core.physique, 4);
    let state = start(74, 13);
    assert_eq!((state.p2.core.hp, state.p2.core.max_hp), (110, 110));
    assert!(start(98, 1).is_element_activated(P1, Element::Fire));
    let state = start(31, 7);
    assert!([3, 4]
        .iter()
        .all(|slot| state.p1.astrology.star_slots.contains(slot)));
    for (first, round, ok) in [(P1, 10, false), (P2, 9, false), (P2, 10, true)] {
        let mut f = opening(69, round, &[]);
        f.first_player_side = first;
        let mut state = ReplayState::test_from_fixture(&f);
        assert!(state.check_rear_move(P1, true));
        assert_eq!(state.check_rear_move(P1, false), ok);
        assert!(!state.check_rear_move(P1, false));
    }
}

#[test]
fn resonance_opening_uses_original_hand_and_talent_inputs() {
    let mut f = opening(38, 1, &[]);
    f.players.p1.talents = vec![10_109];
    let state = ReplayState::test_from_fixture(&f);
    assert!(state.is_element_activated(P1, Element::Water));
    assert!(state.is_element_activated(P1, Element::Wood));
    let mut f = opening(128, 13, &[]);
    f.players.p1.hand_cards = vec![10_038];
    let state = ReplayState::test_from_fixture(&f);
    assert!(state.is_element_activated(P1, Element::Metal));
    assert!(state.is_element_activated(P1, Element::Earth));
    let mut f = opening(129, 1, &[]);
    assert_eq!(
        ReplayState::test_from_fixture(&f)
            .p1
            .elements
            .swift_burn_seal,
        0
    );
    f.players.p1.talents = vec![140];
    assert_eq!(
        ReplayState::test_from_fixture(&f)
            .p1
            .elements
            .swift_burn_seal,
        2
    );
    for (round, hp) in [(14, 123), (15, 132)] {
        let mut f = opening(127, round, &[38]);
        f.players.p1.talents = vec![125];
        f.players.p1.base_max_hp = 114;
        let state = ReplayState::test_from_fixture(&f);
        assert_eq!((state.p1.core.hp, state.p1.core.max_hp), (hp, hp));
        assert_eq!(state.p1.deck.slots[0].card.id, 10_038);
    }
}

#[test]
fn resonance_28_prefers_first_empty_slot_and_penalizes_the_opponent() {
    for (first, expected) in [(0, [11, 0]), (1_000_001, [1_000_001, 11])] {
        let mut f = opening(28, 10, &[first]);
        f.players.p1.talents = vec![52];
        let mut state = ReplayState::test_from_fixture(&f);
        let slots = &state.p1.deck.slots;
        assert_eq!([slots[0].card.id, slots[7].card.id], expected);
        state.apply_anima_shortage_fallback(P2, &original_card(1_000_009));
        assert_eq!(state.p2.status.internal_injury, 1);
    }
}

#[test]
fn resonance_43_56_99_and_133_keep_in_battle_conditions_separate() {
    let mut state = ReplayState::test_from_fixture(&opening(43, 1, &[7_000_017]));
    assert!(state.is_element_activated(P1, Element::Wood));
    state.test_execute_one_card(P1);
    assert_eq!((state.p1.core.hp, state.p1.core.anima), (117, 0));
    for (round, gain) in [(4, 2), (5, 3)] {
        let mut state = ReplayState::test_from_fixture(&opening(56, round, &[]));
        state.apply_physique_amount(P1, 2);
        assert_eq!(state.p1.core.physique, gain);
    }
    let mut state = ReplayState::test_from_fixture(&opening(99, 9, &[9]));
    state.test_execute_one_card(P1);
    assert_eq!(state.p2.core.hp, 110);
    for (other, uncapped) in [(0, true), (38, false)] {
        let state = ReplayState::test_from_fixture(&opening(133, 12, &[74, other]));
        assert_eq!(
            state.p1.identity.talent_resonance_temp_flags.contains(&133),
            uncapped
        );
    }
}

#[test]
fn resonance_48_revive_and_54_cost_keep_the_talent_precondition() {
    for (round, expected) in [(12, 15), (13, 25)] {
        let mut f = opening(48, round, &[]);
        f.players.p1.talents = vec![139];
        let mut state = ReplayState::test_from_fixture(&f);
        state.p1.core.hp = -9;
        state.check_flame_soul_return(P1).unwrap();
        assert_eq!(
            (state.p1.core.hp, state.p1.core.max_hp),
            (expected, expected)
        );
        state.p1.core.hp = 0;
        assert!(state.check_flame_soul_return(P1).is_none());
    }
    for (talents, max_hp) in [(vec![], 120), (vec![174], 117)] {
        let mut f = opening(54, 1, &[10_000_001]);
        f.players.p1.talents = talents;
        let mut state = ReplayState::test_from_fixture(&f);
        state.test_execute_one_card(P1);
        assert_eq!(
            (state.p1.core.max_hp, state.p2.core.max_hp),
            (max_hp, max_hp)
        );
    }
}

#[test]
fn resonance_64_counts_each_talent_but_only_one_formation_per_cloud_sword() {
    for (round, duration) in [(7, 0), (8, 1)] {
        let mut f = opening(64, round, &[1_000_001]);
        f.players.p1.talents = vec![69, 10_069];
        let mut state = ReplayState::test_from_fixture(&f);
        state.test_execute_one_card(P1);
        assert_eq!(state.p1.core.defense, 5);
        assert_eq!(state.p1.sword.water_month_sword_formation, duration);
    }
}

#[test]
fn resonance_93_and_132_trigger_from_the_sixth_round() {
    for (round, extra) in [(5, 0), (6, 1)] {
        let mut state = ReplayState::test_from_fixture(&opening(93, round, &[221]));
        state.test_execute_one_card(P1);
        assert_eq!(state.p1.fate.dismantle_move, 1 + extra);
        let mut state = ReplayState::test_from_fixture(&opening(132, round, &[10_000_005]));
        state.test_execute_one_card(P1);
        assert_eq!(state.p2.core.hp, 110 - 3 * extra);
    }
}

#[test]
fn resonance_136_reduces_odd_injury_and_unbinds_for_life_only_in_staff_stance() {
    for (round, active) in [(5, false), (6, true)] {
        let mut f = opening(136, round, &[]);
        f.players.p1.talents = vec![206];
        let mut state = ReplayState::test_from_fixture(&f);
        state.p1.status.internal_injury = 5;
        state.p1.beng.quan_stance = 1;
        state.test_play_actor_turn();
        assert_eq!(state.p1.core.hp, if active { 117 } else { 115 });
        let mut state = ReplayState::test_from_fixture(&f);
        state.p1.status.entangle = 1;
        state.p1.beng.gun_stance = 1;
        state.p1.turn.extra_actions = 1;
        let ok = state.consume_action_again(P1, &original_card(0), 0, false, false, false);
        assert_eq!(ok, active);
        assert_eq!(state.p1.status.entangle, 0);
        assert_eq!(state.p1.core.hp, if active { 105 } else { 120 });
    }
}

#[test]
fn resonance_72_heals_on_odd_max_hp_half_boundary() {
    // BattleCharacter.cs:3960: (double)hp < (double)(maxHp * 50) / 100.0
    // max_hp = 81 => 40.0 < 40.5 triggers (+20); 41.0 < 40.5 does not.
    for (hp, expected_hp) in [(40, 60), (41, 41)] {
        let mut f = opening(72, 13, &[]);
        f.players.p1.base_max_hp = 81;
        f.players.p1.extra_max_hp = Some(0);
        let mut state = ReplayState::test_from_fixture(&f);
        state.p1.core.hp = hp;
        state.test_play_actor_turn();
        assert_eq!(state.p1.core.hp, expected_hp, "hp={hp}");
    }
}

#[test]
fn resonance_126_reduces_anima_cost_for_consume_and_sustain_cards_only() {
    let f = opening(126, 1, &[]);
    let state = ReplayState::test_from_fixture(&f);
    let mut consume = original_card(0);
    consume.card_type = Some(crate::model::OriginalEnumValue { value: 1, name: "Consume".into() });
    consume.anima = Some(-2);
    let mut sustain = original_card(0);
    sustain.card_type = Some(crate::model::OriginalEnumValue { value: 3, name: "Sustain".into() });
    sustain.anima = Some(-1);
    let mut normal = original_card(0);
    normal.card_type = Some(crate::model::OriginalEnumValue { value: 0, name: "Normal".into() });
    normal.anima = Some(-2);
    assert_eq!(super::support::effective_anima_cost(&consume, &state.p1, Some(0)), 1);
    assert_eq!(super::support::effective_anima_cost(&sustain, &state.p1, Some(0)), 0);
    assert_eq!(super::support::effective_anima_cost(&normal, &state.p1, Some(0)), 2);
}

#[test]
fn resonance_136_unbinding_kunfu_skips_dream_mirage_lock() {
    // BattleExecuter.cs:2389-2416: MengKunXian is in the `else` branch of KunFu.
    let mut f = opening(136, 6, &[]);
    f.players.p1.talents = vec![206];
    let mut state = ReplayState::test_from_fixture(&f);
    state.p1.status.entangle = 1;
    state.p1.beng.gun_stance = 1;
    state.p1.turn.extra_actions = 1;
    state.modify_dream_mirage_value(P1, super::cards_dream_mirage::DreamMirageValue::DreamExtraActionLock, 1);
    let ok = state.consume_action_again(P1, &original_card(0), 0, false, false, false);
    assert!(ok, "breaking KunFu via R136 must skip MengKunXian");
    assert_eq!(state.p1.core.hp, 105);
}

#[test]
fn side_end_intents_permanent_changes_are_empty_for_mirrors() {
    use crate::fixture::BattleFixtureView;
    let mut f = opening(0, 10, &[42, 178, 322]);
    f.players.p1.is_mirror = true;
    f.decision_tape = vec![0]; // trigger 42 transform
    let mut state = ReplayState::test_from_fixture(&f);
    state.p1.deck.slots[0].permanent_id = 99_000_210;
    state.p1.deck.slots[1].permanent_id = 10_178;
    let summary = state.summary(P1, &BattleFixtureView::new(&f));
    assert!(summary.battle_end_intents.p1.permanent_changes.is_empty());
}
