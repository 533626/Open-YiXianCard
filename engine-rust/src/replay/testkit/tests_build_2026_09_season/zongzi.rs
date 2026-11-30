use super::*;

#[test]
fn zongzi_94_heals_and_grants_xian_guo_bao_zong() {
    let card = original_card_definition_by_id(94).unwrap();
    assert_eq!((card.id, card.other_params.to_vec()), (94, vec![8, 1]));
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(card.clone()), deck(basic_attack())));
    state.p1.core.hp = 10;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    assert_eq!(state.p1.core.hp, 18);
    assert_eq!(state.p1.fate.xian_guo_bao_zong, 1);
    assert_eq!(state.evaluation_error, None);
}

#[test]
fn zongzi_100_purges_selected_negative_status() {
    let card = original_card_definition_by_id(100).unwrap();
    assert_eq!((card.id, card.other_params.to_vec()), (100, vec![6, 1]));
    let mut battle = fixture(deck(card.clone()), deck(basic_attack()));
    battle.decision_tape = vec![100];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.core.hp = 10;
    state.p1.status.internal_injury = 3;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    assert_eq!(state.p1.core.hp, 16);
    assert_eq!(state.p1.status.internal_injury, 2);
    assert!(state.decision_tape.is_empty());
    assert_eq!(state.evaluation_error, None);
}

#[test]
fn zongzi_100_minus_one_param_is_heal_only() {
    let card = original_card_definition_by_id(100).unwrap();
    let mut battle = fixture(deck(card.clone()), deck(basic_attack()));
    battle.decision_tape = vec![-1];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.core.hp = 10;
    state.p1.status.internal_injury = 3;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    assert_eq!(state.p1.core.hp, 16);
    assert_eq!(state.p1.status.internal_injury, 3);
    assert_eq!(state.evaluation_error, None);
}

#[test]
fn zongzi_102_double_heal_then_anima_bonus_heal() {
    let card = original_card_definition_by_id(102).unwrap();
    assert_eq!((card.id, card.other_params.to_vec()), (102, vec![1, 5, 4]));
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(card.clone()), deck(basic_attack())));
    state.p1.core.hp = 10;
    state.p1.core.anima = 5;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    assert_eq!(state.p1.status.internal_injury, 1);
    assert_eq!(state.p1.core.anima, 4);
    assert_eq!(state.p1.core.hp, 10 + 5 + 5 + 4);
    assert_eq!(state.evaluation_error, None);
}

#[test]
fn zongzi_102_without_anima_skips_bonus_heal() {
    let card = original_card_definition_by_id(102).unwrap();
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(card.clone()), deck(basic_attack())));
    state.p1.core.hp = 10;
    state.p1.core.anima = 0;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    assert_eq!(state.p1.core.hp, 10 + 5 + 5);
    assert_eq!(state.evaluation_error, None);
}

#[test]
fn zongzi_103_grants_anima_hp_and_bixie() {
    let card = original_card_definition_by_id(103).unwrap();
    assert_eq!((card.id, card.other_params.to_vec()), (103, vec![3, 1]));
    assert_eq!(card.anima, Some(1));
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(card.clone()), deck(basic_attack())));
    state.p1.core.hp = 10;
    state.p1.core.anima = 0;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    assert_eq!(state.p1.core.anima, 1);
    assert_eq!(state.p1.core.hp, 13);
    assert_eq!(state.p1.fate.exorcism, 1);
    assert_eq!(state.evaluation_error, None);
}

#[test]
fn xian_guo_bao_zong_converts_negative_gain_to_recovery() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.fate.xian_guo_bao_zong = 1;
    state.p1.fate.exorcism = 2;
    let receipt = state.add_actor_negative_status(PlayerSide::P1, 100, 2);
    assert_eq!(receipt.applied, 0);
    assert_eq!(state.p1.status.internal_injury, 0);
    assert_eq!(state.p1.status.recovery, 2);
    assert_eq!(state.p1.fate.xian_guo_bao_zong, 0);
    // 转换 return 在辟邪之前：辟邪层数不动。
    assert_eq!(state.p1.fate.exorcism, 2);
}

#[test]
fn xian_guo_bao_zong_skips_meditation() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.fate.xian_guo_bao_zong = 1;
    let receipt = state.add_actor_negative_status(PlayerSide::P1, 367, 2);
    assert_eq!(receipt.applied, 2);
    assert_eq!(state.p1.status.meditation, 2);
    assert_eq!(state.p1.status.recovery, 0);
    assert_eq!(state.p1.fate.xian_guo_bao_zong, 1);
}
