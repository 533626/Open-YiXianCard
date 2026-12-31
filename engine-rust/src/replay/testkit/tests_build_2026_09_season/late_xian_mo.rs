use super::*;

#[test]
fn xian_mo_31024_below_half_hp_turn_start_heals_by_anima_and_hexagram_once() {
    let mut state = xian_mo310_state(31024, 8);
    state.test_configure_p1(|p| {
        p.core.hp = 10;
        p.core.max_hp = 30;
        p.core.anima = 2;
        p.astrology.hexagram = 1;
    });
    state.apply_turn_start_phases(PlayerSide::P1);
    assert_eq!(state.actor(PlayerSide::P1).core.hp, 22);
    assert_eq!(state.actor(PlayerSide::P1).fate.xian_mo_31024_triggered, 1);
}

#[test]
fn xian_mo_31026_first_element_activation_costs_hp_and_grants_extra_action() {
    let mut state = xian_mo310_state(31026, 13);
    state.activate_element(PlayerSide::P1, Element::Wood);
    assert_eq!(state.actor(PlayerSide::P1).fate.xian_mo_31026_triggered, 1);
    assert_eq!(state.actor(PlayerSide::P1).core.hp, 25);
    assert_eq!(state.actor(PlayerSide::P1).turn.extra_actions, 1);
    state.activate_element(PlayerSide::P1, Element::Fire);
    assert_eq!(state.actor(PlayerSide::P1).turn.extra_actions, 1);
}

#[test]
fn xian_mo_31030_does_not_gate_existing_spring_flow_before_activation() {
    let mut state = xian_mo310_state(31030, 10);
    state.test_configure_p1(|p| p.elements.spring_flow = 1);
    let momentum0 = state.actor(PlayerSide::P1).elements.water_momentum;

    state.apply_attack(PlayerSide::P1, 10, 0);

    assert_eq!(state.actor(PlayerSide::P1).elements.spring_flow, 0);
    assert_eq!(state.actor(PlayerSide::P1).elements.water_momentum, momentum0 + 2);
}

#[test]
fn xian_mo_31030_spring_flow_threshold_gates_consumption() {
    let mut state = xian_mo310_state(31030, 11);
    state.test_configure_p1(|p| p.elements.spring_flow = 1);
    let momentum0 = state.actor(PlayerSide::P1).elements.water_momentum;
    state.apply_attack(PlayerSide::P1, 10, 0);
    assert_eq!(state.actor(PlayerSide::P1).elements.spring_flow, 1);
    assert_eq!(state.actor(PlayerSide::P1).elements.water_momentum, momentum0);
    state.apply_attack(PlayerSide::P1, 20, 0);
    assert_eq!(state.actor(PlayerSide::P1).elements.spring_flow, 0);
    assert_eq!(state.actor(PlayerSide::P1).elements.water_momentum, momentum0 + 4);
}

#[test]
fn xian_mo_31035_turn_end_converts_defense_to_max_hp() {
    let mut state = xian_mo310_state(31035, 10);
    state.test_configure_p1(|p| p.core.defense = 20);
    let (max0, hp0) = (
        state.actor(PlayerSide::P1).core.max_hp,
        state.actor(PlayerSide::P1).core.hp,
    );
    state.apply_turn_end_phases(PlayerSide::P1);
    assert_eq!(state.actor(PlayerSide::P1).core.defense, 8);
    assert_eq!(state.actor(PlayerSide::P1).core.max_hp, max0 + 12);
    assert_eq!(state.actor(PlayerSide::P1).core.hp, hp0 + 12);
}

#[test]
fn xian_mo_31041_turn_end_removes_taped_debuff_and_raises_limit() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![31041];
    battle.decision_tape = vec![105, 105];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.battle_round = Some(8);
    state.test_configure_p1(|p| p.status.external_injury = 2);
    let limit0 = state.actor(PlayerSide::P1).beng.momentum_limit;
    state.apply_turn_end_phases(PlayerSide::P1);
    assert_eq!(state.actor(PlayerSide::P1).status.external_injury, 0);
    assert_eq!(state.actor(PlayerSide::P1).beng.momentum_limit, limit0 + 2);
}

#[test]
fn xian_mo_31041_reads_final_entangle_before_natural_decay() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![31041];
    battle.decision_tape = vec![104];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.battle_round = Some(8);
    state.test_configure_p1(|p| p.status.entangle = 1);
    let limit = state.actor(PlayerSide::P1).beng.momentum_limit;
    state.apply_turn_end_phases(PlayerSide::P1);
    assert_eq!(state.actor(PlayerSide::P1).status.entangle, 0);
    assert_eq!(state.actor(PlayerSide::P1).beng.momentum_limit, limit + 1);
}

#[test]
fn xian_mo_31017_internal_injury_gain_grants_opponent_star_power() {
    let mut state = xian_mo310_state(31017, 12);
    state.test_configure_p2(|p| p.identity.xian_mo_strategies = vec![31017].into());
    state.test_configure_p1(|p| p.identity.xian_mo_strategies.clear());
    let sp0 = state.actor(PlayerSide::P2).astrology.star_power;
    state.add_actor_negative_status(PlayerSide::P1, 100, 1);
    assert_eq!(state.actor(PlayerSide::P2).astrology.star_power, sp0);
    state.battle_round = Some(13);
    state.add_actor_negative_status(PlayerSide::P1, 100, 1);
    assert_eq!(state.actor(PlayerSide::P2).astrology.star_power, sp0 + 1);
}

#[test]
fn xian_mo_31045_negative_gain_deals_raw_delta_to_opponent() {
    let mut state = xian_mo310_state(31045, 11);
    state.test_configure_p1(|p| p.turn.own_turn_count = 1);
    let foe_hp0 = state.actor(PlayerSide::P2).core.hp;
    state.add_actor_negative_status(PlayerSide::P1, 101, 2);
    assert_eq!(state.actor(PlayerSide::P2).core.hp, foe_hp0 - 2);
}

#[test]
fn xian_mo_31045_stays_inactive_before_first_own_turn() {
    let mut state = xian_mo310_state(31045, 11);
    let foe_hp = state.actor(PlayerSide::P2).core.hp;
    state.add_actor_negative_status(PlayerSide::P1, 101, 2);
    assert_eq!(state.actor(PlayerSide::P2).core.hp, foe_hp);
}

#[test]
fn xian_mo_31045_external_injury_triggers_through_defense() {
    let mut state = xian_mo310_state(31045, 11);
    state.test_configure_p1(|p| p.turn.own_turn_count = 1);
    state.test_configure_p2(|p| p.core.defense = 3);
    let hp = state.actor(PlayerSide::P2).core.hp;
    state.add_actor_negative_status(PlayerSide::P1, 105, 1);
    assert_eq!(state.actor(PlayerSide::P1).status.external_injury, 1);
    assert_eq!(state.actor(PlayerSide::P2).core.defense, 2);
    assert_eq!(state.actor(PlayerSide::P2).core.hp, hp);
}

#[test]
fn xian_mo_31045_min_367_triggers_damage_during_own_turn() {
    // BuffConfig.json (build 27644787): Min (367) has BuffCategory.Negative;
    // BattleCharacter.cs:9682 does not exempt Min from 31045.
    let mut state = xian_mo310_state(31045, 11);
    state.test_configure_p1(|p| p.turn.own_turn_count = 1);
    let hp = state.actor(PlayerSide::P2).core.hp;
    state.add_actor_negative_status(PlayerSide::P1, 367, 2);
    assert_eq!(state.actor(PlayerSide::P1).status.meditation, 2);
    assert_eq!(state.actor(PlayerSide::P2).core.hp, hp - 2);
}

#[test]
fn xian_mo_31003_sword_intent_loss_refunds_once_through_pipeline() {
    let mut state = xian_mo310_state(31003, 13);
    state.test_configure_p1(|p| p.sword.sword_intent = 3);
    state.modify_sword_intent(PlayerSide::P1, -2);
    assert_eq!(state.actor(PlayerSide::P1).fate.xian_mo_31003_triggered, 1);
    assert_eq!(state.actor(PlayerSide::P1).sword.sword_intent, 3);
    state.modify_sword_intent(PlayerSide::P1, -2);
    assert_eq!(state.actor(PlayerSide::P1).sword.sword_intent, 1);
}

#[test]
fn xian_mo_31006_attack_leg_reads_max_of_anima_and_sword_intent() {
    let sword = original_card_definition_by_id(15).expect("card 15");
    let mut state = xian_mo310_state(31006, 9);
    state.test_configure_p1(|p| {
        p.core.anima = 2;
        p.sword.sword_intent = 5;
    });
    state.test_configure_p2(|p| p.core.defense = 0);
    let kind = super::effect_invocation::EffectInvocationKind::Played;
    state.begin_effect_invocation(PlayerSide::P1, &sword, &sword, &sword, 0, 0, kind, false);
    let hp0 = state.actor(PlayerSide::P2).core.hp;
    state.apply_attack(PlayerSide::P1, 1, 0);
    state.end_effect_invocation(PlayerSide::P1, kind);
    assert_eq!(state.actor(PlayerSide::P2).core.hp, hp0 - 11);
}

#[test]
fn xian_mo_31006_applies_to_body_observation_followup_inside_card_15() {
    let sword = original_card_definition_by_id(15).expect("card 15");
    let mut state = xian_mo310_state(31006, 8);
    state.test_configure_p1(|p| {
        p.core.anima = 1;
        p.sword.sword_intent = 12;
        p.formations.body_observation = 8;
        p.turn.dan_ka_gong_ji_ji_shu = 1;
    });
    state.test_configure_p2(|p| p.core.defense = 0);
    let kind = super::effect_invocation::EffectInvocationKind::Played;
    state.begin_effect_invocation(PlayerSide::P1, &sword, &sword, &sword, 0, 0, kind, false);
    let hp0 = state.actor(PlayerSide::P2).core.hp;
    state.apply_attack_with_options(
        PlayerSide::P1,
        8,
        0,
        true,
        false,
        0,
        Some("buff:bodyObservation"),
    );
    state.end_effect_invocation(PlayerSide::P1, kind);
    assert_eq!(state.actor(PlayerSide::P2).core.hp, hp0 - 20);
}

#[test]
fn xian_mo_31039_attack_leg_scales_with_external_injury_on_negative_desc() {
    let card = original_card_definition_by_id(39).expect("card 39");
    let mut state = xian_mo310_state(31039, 10);
    state.test_configure_p1(|p| p.status.external_injury = 3);
    state.test_configure_p2(|p| p.core.defense = 0);
    let kind = super::effect_invocation::EffectInvocationKind::Played;
    state.begin_effect_invocation(PlayerSide::P1, &card, &card, &card, 0, 0, kind, false);
    let hp0 = state.actor(PlayerSide::P2).core.hp;
    state.apply_attack(PlayerSide::P1, 1, 0);
    state.end_effect_invocation(PlayerSide::P1, kind);
    assert_eq!(state.actor(PlayerSide::P2).core.hp, hp0 - 7);
    state.battle_round = Some(14);
    state.begin_effect_invocation(PlayerSide::P1, &card, &card, &card, 0, 0, kind, false);
    let hp1 = state.actor(PlayerSide::P2).core.hp;
    state.apply_attack(PlayerSide::P1, 1, 0);
    state.end_effect_invocation(PlayerSide::P1, kind);
    assert_eq!(state.actor(PlayerSide::P2).core.hp, hp1 - 10);
}

#[test]
fn xian_mo_31039_talent_173_attack_retains_the_card_context() {
    let card = original_card_definition_by_id(10_010_031).expect("荷重前行");
    let mut state = xian_mo310_state(31039, 11);
    state.test_configure_p1(|p| {
        p.identity.talents = vec![173].into();
        p.status.external_injury = 1;
    });
    state.test_configure_p2(|p| p.core.defense = 0);
    let kind = super::effect_invocation::EffectInvocationKind::Played;
    state.begin_effect_invocation(PlayerSide::P1, &card, &card, &card, 0, 0, kind, false);
    let hp = state.actor(PlayerSide::P2).core.hp;
    state.apply_physique_173_after_card_hook(PlayerSide::P1, &card, 0);
    state.end_effect_invocation(PlayerSide::P1, kind);
    assert_eq!(state.actor(PlayerSide::P2).core.hp, hp - 5);
}

#[test]
fn xian_mo_31039_applies_to_body_observation_followup_inside_negative_card() {
    let card = original_card_definition_by_id(39).expect("card 39");
    let mut state = xian_mo310_state(31039, 10);
    state.test_configure_p1(|p| {
        p.status.external_injury = 3;
        p.formations.body_observation = 8;
        p.turn.dan_ka_gong_ji_ji_shu = 1;
    });
    state.test_configure_p2(|p| p.core.defense = 0);
    let kind = super::effect_invocation::EffectInvocationKind::Played;
    state.begin_effect_invocation(PlayerSide::P1, &card, &card, &card, 0, 0, kind, false);
    let hp0 = state.actor(PlayerSide::P2).core.hp;
    state.apply_attack_with_options(
        PlayerSide::P1,
        8,
        0,
        true,
        false,
        0,
        Some("buff:bodyObservation"),
    );
    state.end_effect_invocation(PlayerSide::P1, kind);
    assert_eq!(state.actor(PlayerSide::P2).core.hp, hp0 - 14);
}

#[test]
fn xian_mo_35001_fu_mo_grid_executes_taped_card_as_temporary() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![35001];
    battle.decision_tape = vec![7];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.battle_round = Some(1);
    let runtime_card: super::RuntimeCard = basic_attack().into();
    let repetition_ctx = super::flow::EffectRepetitionContext {
        physical_card: &runtime_card,
        origin_card: &runtime_card,
        source_slot: 0,
        was_slot_used: false,
        public_adjacent_beng_quan: false,
        card_completed_event_index: 0,
    };
    state.apply_xian_mo_350xx_chain(
        PlayerSide::P1,
        &basic_attack(),
        0,
        &repetition_ctx,
        0,
        &runtime_card,
    );
    assert!(state.decision_tape.is_empty());
}

#[test]
fn xian_mo_35002_non_fu_mo_grid_skips_tape() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![35002];
    battle.players.p1.xian_mo_temp_datas.insert("35002".to_string(), 3);
    battle.decision_tape = vec![1];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.battle_round = Some(1);
    let runtime_card: super::RuntimeCard = basic_attack().into();
    let repetition_ctx = super::flow::EffectRepetitionContext {
        physical_card: &runtime_card,
        origin_card: &runtime_card,
        source_slot: 0,
        was_slot_used: false,
        public_adjacent_beng_quan: false,
        card_completed_event_index: 0,
    };
    state.apply_xian_mo_350xx_chain(
        PlayerSide::P1,
        &basic_attack(),
        0,
        &repetition_ctx,
        0,
        &runtime_card,
    );
    assert_eq!(state.decision_tape, vec![1]);
}

#[test]
fn xian_mo_5012_first_use_at_fu_mo_grid_loses_hp_and_jumps() {
    // CardActionBase.cs:6303: Has(5012) && !isTempCard && battle-local flag == 0
    // && gridNumber == GetFuMoGrid(5012) && gridNumber > 0 ->
    // ModifyHp(-otherParams[0]=-8) + ModifyBuffValue(389 TiaoZhiShangZhang, 1).
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![5012];
    battle.players.p1.xian_mo_temp_datas.insert("5012".to_string(), 1);
    let mut state = ReplayState::test_from_fixture(&battle);
    let hp_before = state.actor(PlayerSide::P1).core.hp;
    state.apply_xian_mo_5012_after_follow_ups(PlayerSide::P1, 1, false);
    assert_eq!(state.actor(PlayerSide::P1).core.hp, hp_before - 8);
    assert_eq!(state.actor(PlayerSide::P1).turn.jump_to_previous_card, 1);
    state.apply_xian_mo_5012_after_follow_ups(PlayerSide::P1, 1, false);
    assert_eq!(state.actor(PlayerSide::P1).core.hp, hp_before - 8);
    assert_eq!(state.actor(PlayerSide::P1).turn.jump_to_previous_card, 1);
    let mut state = ReplayState::test_from_fixture(&battle);
    let hp_before = state.actor(PlayerSide::P1).core.hp;
    state.apply_xian_mo_5012_after_follow_ups(PlayerSide::P1, 1, true);
    assert_eq!(state.actor(PlayerSide::P1).core.hp, hp_before);
    assert_eq!(state.actor(PlayerSide::P1).turn.jump_to_previous_card, 0);
    let mut battle0 = fixture(deck(basic_attack()), deck(basic_attack()));
    battle0.players.p1.xian_mo_strategies = vec![5012];
    let mut state = ReplayState::test_from_fixture(&battle0);
    let hp_before = state.actor(PlayerSide::P1).core.hp;
    state.apply_xian_mo_5012_after_follow_ups(PlayerSide::P1, 0, false);
    assert_eq!(state.actor(PlayerSide::P1).core.hp, hp_before);
    assert_eq!(state.actor(PlayerSide::P1).turn.jump_to_previous_card, 0);
}

#[test]
fn startled_touch_reads_hp_loss_before_5012_payment() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![5012];
    battle.players.p1.xian_mo_temp_datas.insert("5012".to_string(), 1);
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.turn.lose_hp_count = 22;
    state.p1.beng.triggered_startled_touch = 1;
    let (p1, p2) = (state.p1.core.hp, state.p2.core.hp);
    state.apply_regular_after_card_effect_hooks(PlayerSide::P1, &basic_attack(), 1, false);
    assert_eq!(state.p2.core.hp, p2 - 5);
    assert_eq!(state.p1.core.hp, p1 - 8);
    assert_eq!(state.p1.turn.lose_hp_count, 30);
    assert_eq!(state.p1.turn.jump_to_previous_card, 1);
}

#[test]
fn chasing_soul_does_not_arm_earlier_attack_follow_ups() {
    let battle = fixture(deck(basic_attack()), deck(basic_attack()));
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.fate.mo_jian_zui_hun = 3;
    state.p1.formations.heaven_cycle_sword_formation = 2;
    state.p1.formations.heaven_cycle_sword_formation_damage = 5;
    state.p1.formations.body_observation = 11;
    let hp_before = state.p2.core.hp;
    state.apply_regular_after_card_effect_hooks(PlayerSide::P1, &basic_attack(), 0, false);
    assert_eq!(state.p2.core.hp, hp_before - 3);
    assert_eq!(state.p1.formations.heaven_cycle_sword_formation, 2);
    assert_eq!(state.p1.formations.body_observation, 11);
}

#[test]
fn xian_mo_5013_first_normal_attack_becomes_last_hand_card() {
    // CardActionBase.cs:1921 (27200831): Has(5013) && IsPuTongGongJi(id) &&
    // buff819 == 0 -> identity := last non-Refine/non-Change hand card id.
    let cloud = original_card_definition_by_id(1_020_002).unwrap();
    let refine = original_card_definition_by_id(4).unwrap();
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![5013];
    battle.players.p1.hand_cards = vec![101, cloud.id, refine.id];
    let mut state = ReplayState::test_from_fixture(&battle);
    let mut drawn = super::DrawnCard {
        source_slot: 0,
        card: basic_attack().into(),
        fallback_basic_attack: false,
        skipped_slots: Vec::new(),
        skipped_opening_slots: Vec::new(),
        fate_398_skipped_fifth_grid: false,
    };
    state.apply_verified_xian_mo_5013_transform(PlayerSide::P1, &mut drawn);
    assert_eq!(drawn.card.id, cloud.id);
    assert_eq!(state.test_actor_card(PlayerSide::P1, 0).id, cloud.id);
    assert_eq!(state.p1.fate.xian_mo_5013_triggered, 1);
    let mut drawn2 = super::DrawnCard {
        source_slot: 1,
        card: basic_attack().into(),
        fallback_basic_attack: false,
        skipped_slots: Vec::new(),
        skipped_opening_slots: Vec::new(),
        fate_398_skipped_fifth_grid: false,
    };
    state.apply_verified_xian_mo_5013_transform(PlayerSide::P1, &mut drawn2);
    assert_eq!(drawn2.card.id, super::BASIC_ATTACK_ID);
}

#[test]
fn xian_mo_5014_second_use_at_fu_mo_grid_becomes_last_hand_card() {
    // CardActionBase.cs:2093 (27200831): Has(5014) && hadUsed && buff820 == 0;
    // inner fuMoGrid < unlockGrids - 1 && gridNumber == fuMoGrid ->
    // identity := three-star hand card (reverse index scan), buff820 = 1.
    let cloud = original_card_definition_by_id(1_000_002).unwrap();
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![5014];
    battle.players.p1.xian_mo_temp_datas.insert("5014".to_string(), 2);
    battle.players.p1.active_slot_count = 8;
    battle.players.p1.hand_cards = vec![cloud.id, -2];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.test_configure_p1(|player| player.deck.slots[2].used = true);
    let mut drawn = super::DrawnCard {
        source_slot: 2,
        card: basic_attack().into(),
        fallback_basic_attack: false,
        skipped_slots: Vec::new(),
        skipped_opening_slots: Vec::new(),
        fate_398_skipped_fifth_grid: false,
    };
    state.apply_verified_xian_mo_5014_transform(PlayerSide::P1, &mut drawn);
    assert_eq!(drawn.card.id, cloud.id + 20_000);
    assert_eq!(state.test_actor_card(PlayerSide::P1, 2).id, cloud.id + 20_000);
    assert_eq!(state.p1.fate.xian_mo_5014_triggered, 1);
    let mut state = ReplayState::test_from_fixture(&battle);
    let mut drawn_first = super::DrawnCard {
        source_slot: 2,
        card: basic_attack().into(),
        fallback_basic_attack: false,
        skipped_slots: Vec::new(),
        skipped_opening_slots: Vec::new(),
        fate_398_skipped_fifth_grid: false,
    };
    state.apply_verified_xian_mo_5014_transform(PlayerSide::P1, &mut drawn_first);
    assert_eq!(drawn_first.card.id, super::BASIC_ATTACK_ID);
    assert_eq!(state.p1.fate.xian_mo_5014_triggered, 0);
}

#[test]
fn removing_sword_intent_buff_does_not_trigger_xian_mo_31003() {
    let mut state = xian_mo310_state(31003, 13);
    state.test_configure_p1(|p| p.sword.sword_intent = 3);
    state.remove_sword_intent_buff(PlayerSide::P1);
    assert_eq!(state.p1.sword.sword_intent, 0);
    assert_eq!(state.p1.fate.xian_mo_31003_triggered, 0);
}

#[test]
fn xian_mo_33003_first_defense_gain_floors_to_20_once() {
    // BattleCharacter.cs:10777: flag set before threshold; shortfall topped up.
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![33003];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.gain_defense(PlayerSide::P1, 5);
    assert_eq!(state.p1.core.defense, 20);
    assert_eq!(state.p1.fate.xian_mo_33003_triggered, 1);
    state.test_configure_p1(|player| player.core.defense = 4);
    state.gain_defense(PlayerSide::P1, 2);
    assert_eq!(state.p1.core.defense, 6);
}

#[test]
fn first_defense_floor_uses_talent_order_for_grid_and_cloud_sword() {
    let cloud = original_card_definition_by_id(1_000_039).unwrap();
    for (talents, defense) in [(vec![69, 20_057], 26), (vec![20_057, 69], 21)] {
        let mut battle = fixture(deck(cloud.clone()), deck(basic_attack()));
        battle.players.p1.talents = talents;
        battle.players.p1.xian_mo_strategies = vec![33003];
        let mut state = ReplayState::test_from_fixture(&battle);
        state.apply_selected_card_hooks(PlayerSide::P1, &cloud, 0);
        assert_eq!(state.p1.core.defense, defense);
    }
}

#[test]
fn cloud_dance_keeps_two_sword_intent_gains_for_31008() {
    let cloud_dance = original_card_definition_by_id(309).unwrap();
    let mut battle = fixture(deck(cloud_dance), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![31008];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.turn.own_turn_count = 1;
    state.p1.turn.used_card_count = 3;
    state.execute_card_transaction(PlayerSide::P1);
    assert_eq!(state.p1.sword.sword_intent, 5);
    assert_eq!(state.p1.sword.frenzy_sword, 2);
}

#[test]
fn xian_mo_33003_floors_only_after_regular_defense_modifiers() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![33003];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.sword.metal_ring = 2;
    state.gain_defense(PlayerSide::P1, 6);
    assert_eq!(state.p1.core.defense, 20);
    assert_eq!(state.p1.fate.xian_mo_33003_triggered, 1);
    state.gain_defense(PlayerSide::P1, 6);
    assert_eq!(state.p1.core.defense, 28);

    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.sword.metal_ring = 2;
    state.gain_defense(PlayerSide::P1, 21);
    assert_eq!(state.p1.core.defense, 23);
    assert_eq!(state.p1.fate.xian_mo_33003_triggered, 1);
}

#[test]
fn xian_mo_33001_third_slot_and_33008_once_on_first_sustain_card() {
    // XianMoStrategyFunctions.cs:2122 (33001): slot 2 refires; :2128 (33008):
    // once on first Consume/Sustain card, +12 MaxHp/Hp.
    let sustain = original_card_definition_by_id(17).unwrap();
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![33001, 33008];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.test_configure_p1(|player| player.core.hp -= 10);
    let (hp0, max0) = (state.p1.core.hp, state.p1.core.max_hp);
    state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &basic_attack(), 2, false);
    assert_eq!(state.p1.core.hp, hp0 + 5);
    assert_eq!(state.p1.core.defense, 5);
    state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &sustain, 0, false);
    assert_eq!(state.p1.core.max_hp, max0 + 12);
    assert_eq!(state.p1.core.hp, hp0 + 5 + 12);
    assert_eq!(state.p1.fate.xian_mo_33008_triggered, 1);
    state.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &sustain, 0, false);
    assert_eq!(state.p1.core.max_hp, max0 + 12);
}
