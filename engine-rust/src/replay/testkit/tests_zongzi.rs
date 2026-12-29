use super::test_support::{
    basic_attack_card, default_fixture, make_player, original_card, resize_deck,
};
use super::ReplayState;
use crate::model::PlayerSide::P1;

fn state(ids: &[i64]) -> ReplayState {
    let cards = ids.iter().copied().map(original_card).collect();
    let player = make_player(
        resize_deck(cards, basic_attack_card()),
        5,
        500,
        None,
        ids.len(),
        None,
    );
    let opponent = make_player(
        resize_deck(vec![], basic_attack_card()),
        5,
        500,
        None,
        1,
        None,
    );
    let mut state = ReplayState::test_from_fixture(&default_fixture(player, opponent));
    state.p1.core.hp = 50;
    state
}

#[test]
fn zongzi_config_and_flavors_cover_all_stars_without_tagging_white_or_trial_cards() {
    let config: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../shared/data/original-card-configs.json"
    ))
    .unwrap();
    for row in config.as_array().unwrap() {
        let id = row["id"].as_i64().unwrap();
        let base = super::support::normalize_base_id(id);
        let flavor = row["subcategory"]["name"].as_str();
        assert_eq!(
            super::zongzi::sweet(base),
            flavor == Some("TianZong"),
            "{id}"
        );
        assert_eq!(
            super::zongzi::savory(base),
            flavor == Some("XianZong"),
            "{id}"
        );
    }
}

#[test]
fn zongzi_played_stats_follow_config_and_each_individual_heal() {
    // Start with 4 anima. The actual turn path also pays the printed cost.
    for (id, hp, anima) in [
        (83, 10, 3),
        (84, 4, 5),
        (85, 3, 4),
        (86, 8, 3),
        (87, 6, 6),
        (88, 16, 5),
        (89, 2, 4),
        (90, 12, 4),
        (91, 7, 4),
        (92, 2, 4),
        (93, 0, 6),
        (95, 0, 6),
        (96, 25, 0),
        (97, 15, 3),
        (98, 6, 5),
        (99, 9, 3),
        (101, 3, 4),
        (104, 2, 4),
        (106, 6, 5),
        (107, 6, 4),
        (108, 20, 0),
        (109, 2, 4),
        (110, 10, 4),
        (111, 2, 4),
        (112, 6, 6),
        (113, 3, 4),
        (301, 0, 2),
        (302, 0, 4),
        (303, 2, 6),
        (306, 5, 4),
        (393, 0, 4),
        (394, 0, 4),
        (397, 14, 4),
        (398, 3, 7),
        (399, 150, 4),
    ] {
        let mut battle = state(&[id, 0]);
        battle.p1.core.anima = 4;
        battle.test_execute_one_card(P1);
        assert!(
            battle.evaluation_error.is_none(),
            "{id}: {:?}",
            battle.evaluation_error
        );
        assert_eq!(
            (battle.p1.core.hp - 50, battle.p1.core.anima),
            (hp, anima),
            "card {id}"
        );
    }
}

#[test]
fn zongzi_alkaline_pre_hooks_and_play_counts_exclude_current_card() {
    let mut battle = state(&[89, 86, 92, 98, 394]);
    battle.p1.core.anima = 1;
    battle.test_execute_one_card(P1);
    assert_eq!((battle.p1.core.hp, battle.p1.core.anima), (52, 1));
    battle.test_execute_one_card(P1);
    assert_eq!((battle.p1.core.hp, battle.p1.core.anima), (61, 1));
    battle.test_execute_one_card(P1);
    assert_eq!((battle.p1.core.hp, battle.p1.core.anima), (67, 4));
    battle.test_execute_one_card(P1);
    assert_eq!(battle.p1.core.hp, 75);
    battle.test_execute_one_card(P1);
    assert_eq!(battle.p1.core.hp, 80);
    assert_eq!(battle.p1.zongzi.sweet_used, 3);
    assert_eq!(battle.p1.zongzi.consecutive_sweet, 0);
    assert_eq!(battle.p1.zongzi.savory_used, 2);
}

#[test]
fn zongzi_seafood_cost_and_cleanses_use_exact_stack_sets() {
    let mut battle = state(&[108, 91, 393]);
    battle.p1.status.internal_injury = 1;
    battle.p1.status.lost_mind = 1;
    battle.p1.status.recovery = 1;
    battle.p1.hp_mutation.appetite = 1;
    battle.p1.status.weakness = 2;
    battle.test_execute_one_card(P1);
    assert_eq!((battle.p1.core.anima, battle.p1.core.hp), (0, 70));
    battle.test_execute_one_card(P1);
    assert_eq!(
        (battle.p1.status.internal_injury, battle.p1.status.lost_mind),
        (0, 0)
    );
    assert_eq!((battle.p1.core.hp, battle.p1.status.weakness), (82, 2));
    battle.test_execute_one_card(P1);
    assert_eq!(battle.p1.status.weakness, 0);
    assert_eq!((battle.p1.core.hp, battle.p1.status.recovery), (89, 5));
}

#[test]
fn zongzi_chestnut_tape_is_consumed_only_after_payment() {
    for (anima, decision, hp, injury, rest) in [
        (0, 100, 59, 1, vec![100, 77]),
        (1, -1, 59, 1, vec![77]),
        (1, 100, 62, 0, vec![77]),
    ] {
        let mut battle = state(&[105, 0]);
        battle.p1.core.anima = anima;
        battle.p1.status.internal_injury = 1;
        battle.decision_tape = vec![decision, 77];
        battle.test_execute_one_card(P1);
        assert_eq!(battle.decision_tape, rest);
        assert_eq!(
            (battle.p1.core.hp, battle.p1.status.internal_injury),
            (hp, injury)
        );
    }
}

#[test]
fn zongzi_grain_and_ham_use_final_positive_changes_after_prevention() {
    let mut battle = state(&[306, 95, 94, 0]);
    battle.test_execute_one_card(P1);
    battle.test_execute_one_card(P1);
    assert_eq!((battle.p1.core.hp, battle.p1.core.anima), (59, 2));
    battle.gain_anima(P1, 2);
    assert_eq!((battle.p1.core.hp, battle.p1.core.anima), (67, 5));
    battle.test_execute_one_card(P1);
    battle.add_actor_negative_status(P1, 100, 2);
    assert_eq!((battle.p1.core.hp, battle.p1.status.recovery), (75, 2));
    battle.p1.fate.exorcism = 1;
    battle.add_actor_negative_status(P1, 100, 3);
    assert_eq!(
        (battle.p1.core.hp, battle.p1.status.internal_injury),
        (79, 2)
    );
}

#[test]
fn zongzi_plum_repeats_independently_before_normal_plum_blossom() {
    let mut battle = state(&[111, 113]);
    battle.test_execute_one_card(P1);
    battle.p1.fate.plum_blossom_twice = 1;
    battle.test_execute_one_card(P1);
    assert_eq!(battle.p1.core.hp, 61);
    assert_eq!(
        (
            battle.p1.zongzi.plum_repeat,
            battle.p1.fate.plum_blossom_twice
        ),
        (0, 0)
    );
}

#[test]
fn zongzi_healing_chase_requires_room_and_no_intrinsic_chase() {
    let mut battle = state(&[301, 302, 113]);
    battle.p1.core.anima = 2;
    assert!(!battle.test_execute_one_card(P1));
    assert_eq!(battle.p1.zongzi.healing_chase, 2);
    battle.modify_actor_hp(P1, 1, false, false);
    assert!(battle.test_execute_one_card(P1));
    assert_eq!(battle.p1.zongzi.healing_chase, 2);
    assert!(!battle.test_execute_one_card(P1));
    assert_eq!(battle.p1.zongzi.healing_chase, 2);
    battle.p1.turn.action_again_count = 0;
    battle.test_apply_card_effect(P1, &original_card(113), 0);
    assert_eq!(
        (battle.p1.zongzi.healing_chase, battle.p1.turn.extra_actions),
        (1, 1)
    );
}

#[test]
fn zongzi_egg_yolk_upgrades_the_next_two_cards_and_pickles_skip_a_slot() {
    let mut battle = state(&[107, 113, 20_113]);
    battle.test_execute_one_card(P1);
    battle.test_execute_one_card(P1);
    assert_eq!(battle.p1.deck.slots[1].card.id, 10_113);
    assert_eq!(battle.p1.deck.slots[1].permanent_id, 113);
    battle.test_execute_one_card(P1);
    assert_eq!(battle.p1.hp_mutation.immortal_egg_yolk_zongzi, 0);
    assert_eq!(battle.p1.hp_mutation.appetite, 2);
    assert_eq!(battle.p1.core.hp, 73);

    let mut pickle = state(&[109, 0, 113]);
    pickle.test_execute_one_card(P1);
    pickle.test_execute_one_card(P1);
    assert!(!pickle.p1.deck.slots[1].used);
    assert!(pickle.p1.deck.slots[2].used);
    assert_eq!(pickle.p1.core.hp, 57);
}

#[test]
fn zongzi_state_changes_follow_the_order_of_healing_and_anima_gain() {
    let mut battle = state(&[303, 398, 397]);
    battle.p1.core.anima = 1;
    battle.test_execute_one_card(P1);
    assert_eq!(battle.p1.status.recovery, 1);
    battle.test_execute_one_card(P1);
    assert_eq!(battle.p1.core.hp, 55);
    assert_eq!(battle.p1.hp_mutation.appetite, 3);
    assert_eq!(battle.p1.status.internal_injury, 3);
    battle.test_execute_one_card(P1);
    assert_eq!((battle.p1.core.hp, battle.p1.turn.agility), (76, 5));

    let mut seafood = state(&[108]);
    seafood.p1.core.anima = 1;
    seafood.p1.status.weakness = 5;
    seafood.p1.status.internal_injury = 2;
    assert_eq!(
        super::support::effective_anima_cost(&original_card(108), &seafood.p1, Some(0)),
        2
    );
}

#[test]
fn zongzi_trial_uses_target_max_hp_and_exhaust_is_physical_only() {
    let mut battle = state(&[114, 0]);
    battle.p1.core.anima = 8;
    battle.test_execute_one_card(P1);
    assert_eq!((battle.p1.core.anima, battle.p2.core.hp), (0, 0));
    let mut battle = state(&[399, 0]);
    battle.test_execute_one_card(P1);
    assert!(battle.p1.deck.slots[0].skipped);
    battle.apply_temporary_card_effect(P1, &original_card(399), 1);
    assert!(!battle.p1.deck.slots[1].skipped);
}
