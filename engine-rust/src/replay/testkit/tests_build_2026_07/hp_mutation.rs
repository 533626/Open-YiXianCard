use super::*;

#[test]
fn meditation_opening_heal_updates_all_hp_gain_ledgers() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.character_id = Some(4_000_003);
    battle.players.p1.talents = vec![179];
    battle
        .players
        .p1
        .permanent_buff_temp_datas
        .insert(super::support::permanent_physique_key().to_string(), 10);

    let state = ReplayState::test_from_fixture(&battle);

    assert_eq!(state.p1.core.hp, 33);
    assert_eq!(state.p1.core.max_hp, 40);
    assert_eq!(state.p1.status.meditation, 1);
    assert_eq!(state.p1.hp_mutation.add_hp_count, 3);
    assert_eq!(state.p1.dream_mirage.turn_hp_gained, 3);
    assert_eq!(state.p1.dream_mirage.hp_gain_event_count, 1);
}

#[test]
fn meditation_talent_and_fate_are_distinct_hp_mutations() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.character_id = Some(4_000_003);
    battle.players.p1.talents = vec![179];
    battle.players.p1.fate_strategies = vec![161];
    battle
        .players
        .p1
        .permanent_buff_temp_datas
        .insert(super::support::permanent_physique_key().to_string(), 10);

    let state = ReplayState::test_from_fixture(&battle);

    assert_eq!(state.p1.core.hp, 39);
    assert_eq!(state.p1.core.max_hp, 40);
    assert_eq!(state.p1.status.meditation, 3);
    assert_eq!(state.p1.hp_mutation.add_hp_count, 9);
    assert_eq!(state.p1.dream_mirage.turn_hp_gained, 9);
    assert_eq!(state.p1.dream_mirage.hp_gain_event_count, 2);
}

#[test]
fn hp_mutation_receipt_separates_request_resolution_application_and_ledger() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.core.hp = 29;
    state.p1.core.max_hp = 30;
    state.p1.turn.adaptation = 1;

    let receipt = state.mutate_actor_hp(PlayerSide::P1, 5, false, false);

    assert_eq!(
        receipt,
        HpMutationReceipt {
            requested: 5,
            resolved: 7,
            applied: 1,
            ledger: 7,
            prevention: None
        }
    );
    assert_eq!(state.p1.core.hp, 30);
    assert_eq!(state.p1.hp_mutation.add_hp_count, 7);
    assert_eq!(state.p1.dream_mirage.turn_hp_gained, 7);
    assert_eq!(state.p1.dream_mirage.hp_gain_event_count, 1);

    state.p1.core.guard = 1;
    let guarded = state.mutate_actor_hp(PlayerSide::P1, -10, false, false);
    assert_eq!(
        guarded,
        HpMutationReceipt {
            requested: -10,
            resolved: 0,
            applied: 0,
            ledger: 0,
            prevention: Some(HpMutationPrevention::Guard)
        }
    );
    assert_eq!(state.p1.core.guard, 0);
}

#[test]
fn hp_gain_interceptors_follow_original_cannot_gain_conversion_and_revive_order() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.core.hp = 10;
    state.p1.mirage_ronghui.cannot_gain_hp = 1;
    state.p1.mirage_ronghui.mirage_healing_conversion_turns = 1;

    let blocked = state.mutate_actor_hp(PlayerSide::P1, 6, false, false);
    assert_eq!(blocked, HpMutationReceipt::prevented(6));
    assert_eq!(state.p1.sword.sharpness, 0);

    state.p1.mirage_ronghui.cannot_gain_hp = 0;
    state.p1.core.hp = -3;
    state.p1.chance.cannot_revive = 1;
    let converted = state.mutate_actor_hp(PlayerSide::P1, 6, false, false);
    assert_eq!(converted, HpMutationReceipt::prevented(6));
    assert_eq!(state.p1.core.hp, -3);
    assert_eq!(state.p1.sword.sharpness, 6);

    state.p1.mirage_ronghui.mirage_healing_conversion_turns = 0;
    let cannot_revive = state.mutate_actor_hp(PlayerSide::P1, 6, false, false);
    assert_eq!(cannot_revive, HpMutationReceipt::prevented(6));
    assert_eq!(state.p1.core.hp, -3);
}

#[test]
fn revive_preserves_last_stand_intent_until_the_next_lethal_checkpoint() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.core.hp = 0;
    state.p1.fate.flame_soul_return = 1;
    state.p1.fate.last_stand_intent = 1;

    assert_eq!(state.death_winner(), None);
    assert_eq!(state.p1.core.hp, 15);
    assert_eq!(state.p1.fate.flame_soul_return, 0);
    assert_eq!(state.p1.fate.last_stand_intent, 1);
    assert_eq!(state.p1.fate.last_stand_unyielding, 0);

    state.p1.core.hp = 0;
    assert_eq!(state.death_winner(), None);
    assert_eq!(state.p1.fate.last_stand_intent, 0);
    assert_eq!(state.p1.fate.last_stand_unyielding, 1);
}

#[test]
fn lethal_attack_converts_last_stand_intent_at_the_hit() {
    // BattleCharacter.ApplyDamage:11309 `hp > 0 || CanRevive() || CheckSiZhan()`：
    // 致命攻击当下即转换，不等 DeathCheck（synthetic batch-029 treatment 见证）。
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p2.core.hp = 5;
    state.p2.fate.last_stand_intent = 1;

    state.apply_attack_damage(PlayerSide::P1, 8, 0, 100, false, false, false);

    assert_eq!(state.p2.core.hp, -3);
    assert_eq!(state.p2.fate.last_stand_intent, 0);
    assert_eq!(state.p2.fate.last_stand_unyielding, 1);
}

#[test]
fn lethal_damage_converts_last_stand_intent_at_the_hit() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p2.core.hp = 5;
    state.p2.fate.last_stand_intent = 1;

    state.apply_damage(PlayerSide::P1, 8, false, false, false);

    assert_eq!(state.p2.core.hp, -3);
    assert_eq!(state.p2.fate.last_stand_intent, 0);
    assert_eq!(state.p2.fate.last_stand_unyielding, 1);
}

#[test]
fn lethal_reflect_damage_defers_last_stand_to_death_check() {
    // BattleCharacter.OnHit:11627：ReflectDamage 不求值 CheckSiZhan，留给
    // BattleExecuter.DeathCheck:2455-2470 转换（HF 10-12 簇 B，灵元外放溢出反伤）。
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.core.hp = 30;
    state.p1.core.max_hp = 30;
    state.p1.astrology.ling_yuan_wai_fang = 1;
    state.p2.core.hp = 5;
    state.p2.core.defense = 0;
    state.p2.fate.last_stand_intent = 1;

    state.modify_actor_hp(PlayerSide::P1, 8, false, false);

    assert_eq!(state.p2.core.hp, -3);
    assert_eq!(state.p2.fate.last_stand_intent, 1);
    assert_eq!(state.p2.fate.last_stand_unyielding, 0);
    assert_eq!(state.death_winner(), None);
    assert_eq!(state.p2.fate.last_stand_intent, 0);
    assert_eq!(state.p2.fate.last_stand_unyielding, 1);
}

#[test]
fn reflect_lethal_then_heal_keeps_last_stand_intent() {
    // 反震心法 ReflectDamage（BattleCharacter.cs:11295-11304）把攻击方打到 0，牌内回血
    // 后 DeathCheck 时 hp > 0，CheckSiZhan 不转换（hf-latest-33668000
    // pa_b51d76fe cp13：木灵•芽 攻击后回血，死战之志保留）。
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.core.hp = 2;
    state.p1.core.defense = 0;
    state.p1.fate.last_stand_intent = 1;
    state.p2.core.hp = 30;
    state.p2.core.defense = 0;
    state.p2.fate.reflect_mindset = 2;

    state.apply_attack(PlayerSide::P1, 3, 0);

    assert_eq!(state.p1.core.hp, 0);
    assert_eq!(state.p1.fate.last_stand_intent, 1);
    assert_eq!(state.p1.fate.last_stand_unyielding, 0);
    state.modify_actor_hp(PlayerSide::P1, 5, false, false);
    assert_eq!(state.death_winner(), None);
    assert_eq!(state.p1.fate.last_stand_intent, 1);
    assert_eq!(state.p1.fate.last_stand_unyielding, 0);
}

#[test]
fn lethal_attack_defers_last_stand_while_a_revive_is_available() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p2.core.hp = 5;
    state.p2.fate.last_stand_intent = 1;
    state.p2.fate.flame_soul_return = 1;

    state.apply_attack_damage(PlayerSide::P1, 8, 0, 100, false, false, false);

    assert_eq!(state.p2.fate.last_stand_intent, 1);
    assert_eq!(state.p2.fate.last_stand_unyielding, 0);
}

#[test]
fn lost_mind_rewrites_healing_before_adaptation_and_ledger_projection() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.core.hp = 5;
    state.p1.core.max_hp = 30;
    state.p1.status.lost_mind = 6;
    state.p1.turn.adaptation = 1;

    let receipt = state.mutate_actor_hp(PlayerSide::P1, 4, false, false);

    assert_eq!(
        receipt,
        HpMutationReceipt {
            requested: 4,
            resolved: 2,
            applied: 2,
            ledger: 2,
            prevention: None
        }
    );
    assert_eq!(state.p1.core.hp, 7);
    assert_eq!(state.p1.hp_mutation.add_hp_count, 2);
    assert_eq!(state.p1.dream_mirage.turn_hp_gained, 2);
    assert_eq!(state.p1.dream_mirage.hp_gain_event_count, 1);
}

#[test]
fn resolved_overheal_consumes_wild_ferry_before_after_hp_hooks() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.core.hp = 30;
    state.p1.core.max_hp = 30;
    state.p1.fate.wild_ferry_seal = 1;

    let receipt = state.mutate_actor_hp(PlayerSide::P1, 5, false, false);

    assert_eq!(
        receipt,
        HpMutationReceipt {
            requested: 5,
            resolved: 5,
            applied: 0,
            ledger: 5,
            prevention: None
        }
    );
    assert_eq!(state.p1.fate.wild_ferry_seal, 0);
    assert_eq!(state.p1.turn.extra_actions, 1);
}

#[test]
fn wild_ferry_seal_hp_gain_consumes_only_on_own_turn() {
    // BattleCharacter.cs:10124: YeDuZhiYin(364) -> ExActionAgain requires
    // ZiShenHuiHe(9997), i.e. the gaining side must be the acting side.
    // oracle: pa_6f7c9169 [7] own-turn heal converts the seal.
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    // Default test fixture acts first as P1, so P2 gains are opponent-turn gains.
    assert_eq!(state.current_actor, PlayerSide::P1);
    state.p2.core.hp = 10;
    state.p2.core.max_hp = 30;
    state.p2.fate.wild_ferry_seal = 1;

    state.mutate_actor_hp(PlayerSide::P2, 5, false, false);

    assert_eq!(state.p2.core.hp, 15);
    assert_eq!(state.p2.fate.wild_ferry_seal, 1);
    assert_eq!(state.p2.turn.extra_actions, 0);

    state.current_actor = PlayerSide::P2;
    state.mutate_actor_hp(PlayerSide::P2, 5, false, false);

    assert_eq!(state.p2.core.hp, 20);
    assert_eq!(state.p2.fate.wild_ferry_seal, 0);
    assert_eq!(state.p2.turn.extra_actions, 1);
}

#[test]
fn wild_ferry_seal_anima_gain_consumes_only_on_own_turn() {
    // BattleCharacter.cs:9802 mirrors the HP gate for ModifyAnima.
    // oracle: pa_6f7c9169 [2] opponent-turn anima (T3 兑卦)
    // preserves p2's seal, [7] own-turn anima (T8 飞云丹) converts it.
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    assert_eq!(state.current_actor, PlayerSide::P1);
    state.p2.fate.wild_ferry_seal = 1;

    state.gain_anima(PlayerSide::P2, 2);

    assert_eq!(state.p2.core.anima, 2);
    assert_eq!(state.p2.fate.wild_ferry_seal, 1);
    assert_eq!(state.p2.turn.extra_actions, 0);

    state.current_actor = PlayerSide::P2;
    state.gain_anima(PlayerSide::P2, 2);

    assert_eq!(state.p2.core.anima, 4);
    assert_eq!(state.p2.fate.wild_ferry_seal, 0);
    assert_eq!(state.p2.turn.extra_actions, 1);
}

#[test]
fn ke_yin_50147_rewards_each_actual_hp_change_but_not_pure_overheal() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.core.hp = 10;
    state.p1.core.max_hp = 30;
    state.p1.identity.ke_yin_card_ids = vec![50_147];

    state.mutate_actor_hp(PlayerSide::P1, 5, false, false);
    assert_eq!(state.p1.core.defense, 1);

    state.p1.core.hp = state.p1.core.max_hp;
    state.mutate_actor_hp(PlayerSide::P1, 5, false, false);
    assert_eq!(state.p1.core.defense, 1);
}

#[test]
fn hp_cost_runs_resonance_50_healing_before_fate_149_physique() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.core.hp = 10;
    state.p1.core.max_hp = 30;
    state.p1.identity.talent_resonance_id = Some(50);
    state.p1.identity.fate_strategies.push(149);

    let receipt = state.mutate_actor_hp(PlayerSide::P1, -5, true, false);

    assert_eq!(
        receipt,
        HpMutationReceipt {
            requested: -5,
            resolved: -5,
            applied: -5,
            ledger: -5,
            prevention: None
        }
    );
    assert_eq!(state.p1.core.hp, 7);
    assert_eq!(state.p1.hp_mutation.add_hp_count, 2);
    assert_eq!(state.p1.dream_mirage.turn_hp_gained, 2);
    assert_eq!(state.p1.turn.lose_hp_count, 5);
    assert_eq!(state.p1.core.physique, 1);
}

#[test]
fn nested_yan_qi_heal_projects_each_receipt_once() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.core.hp = 10;
    state.p1.core.max_hp = 100;
    state.p1.fate.yan_qi = 1;

    let receipt = state.mutate_actor_hp(PlayerSide::P1, 5, false, false);

    assert_eq!(
        receipt,
        HpMutationReceipt {
            requested: 5,
            resolved: 5,
            applied: 5,
            ledger: 5,
            prevention: None
        }
    );
    assert_eq!(state.p1.core.hp, 35);
    assert_eq!(state.p1.hp_mutation.add_hp_count, 25);
    assert_eq!(state.p1.dream_mirage.turn_hp_gained, 25);
    assert_eq!(state.p1.dream_mirage.hp_gain_event_count, 2);
}

#[test]
fn negative_after_hp_modify_pipeline_dispatches_every_outcome_hook_once() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.core.hp = 100;
    state.p1.core.max_hp = 100;
    state.p1.turn.spirit_turtle_footwork = 2;
    state.p1.mirage_ronghui.first_hp_loss_reward = 3;
    state.p1.identity.talents.push(64);
    state.p1.identity.ke_yin_card_ids = vec![50_147, 50_147];
    state.p1.fate.ice_snow_lotus = 1;
    state.p1.dream_mirage.dream_cliff = 1;
    state.p1.status.blood_calamity = 1;
    state.p1.mirage_ronghui.hp_loss_attack_bonus_charges = 1;

    let receipt = state.mutate_actor_hp(PlayerSide::P1, -5, false, false);

    assert_eq!(receipt.applied, -5);
    assert_eq!(state.p1.core.anima, 5);
    assert_eq!(state.p1.turn.agility, 5);
    assert_eq!(state.p1.core.defense, 8);
    assert_eq!(state.p1.turn.next_turn_defense, 5);
    assert_eq!(state.p1.status.external_injury, 1);
    assert_eq!(state.p1.status.blood_calamity, 0);
    assert_eq!(state.p1.core.attack_bonus, 1);
    assert_eq!(state.p1.mirage_ronghui.hp_loss_attack_bonus_charges, 0);
    assert_eq!(state.p1.turn.lose_hp_times_count, 1);
    assert_eq!(state.p1.turn.lose_hp_count, 5);
}

#[test]
fn blood_calamity_external_injury_consumes_star_erosion() {
    // BattleCharacter.cs:9902-9905：血光之灾在失去生命后通过
    // ModifyBuffValue(WaiShang, 1) 发放外伤，因此会先吃掉星蚀。
    // oracle 锚点：hf-latest-32336000-fd629abd
    // pa_250126f0 checkpoint[5]，星弈•虎首次攻击后
    // 外伤 3、星蚀清零；随后卡牌自身的虚弱只加 1。
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.status.blood_calamity = 1;
    state.p1.astrology.star_erosion = 2;

    state.mutate_actor_hp(PlayerSide::P1, -1, false, false);

    assert_eq!(state.p1.status.external_injury, 3);
    assert_eq!(state.p1.status.blood_calamity, 0);
    assert_eq!(state.p1.astrology.star_erosion, 0);
}

#[test]
fn buff_598_blocks_repeated_losses_without_consuming_guard_until_owner_turn_start() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.initial_guard = 1;
    battle
        .players
        .p1
        .initial_battle_buffs
        .insert("XiaHuiHeKaiShiQianBuZaiSunShiShengMing".to_string(), 1);
    let mut state = ReplayState::test_from_fixture(&battle);

    for _ in 0..2 {
        let receipt = state.mutate_actor_hp(PlayerSide::P1, -8, false, false);
        assert_eq!((receipt.resolved, receipt.applied), (0, 0));
        assert_eq!(state.p1.core.hp, 30);
        assert_eq!(state.p1.core.guard, 1);
        assert_eq!(state.p1.hp_mutation.no_hp_loss_before_next_turn, 1);
    }

    state.apply_turn_start_buff_decrements(PlayerSide::P1);
    assert_eq!(state.p1.hp_mutation.no_hp_loss_before_next_turn, 0);

    assert_eq!(
        state
            .mutate_actor_hp(PlayerSide::P1, -8, false, false)
            .applied,
        0
    );
    assert_eq!(state.p1.core.guard, 0);
    assert_eq!(
        state
            .mutate_actor_hp(PlayerSide::P1, -8, false, false)
            .applied,
        -8
    );
    assert_eq!(state.p1.core.hp, 22);
}

#[test]
fn food_hp_modifiers_follow_original_order_and_one_shot_consumption() {
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle
        .players
        .p1
        .initial_battle_buffs
        .insert("ShiYu".to_string(), 2);
    battle
        .players
        .p1
        .initial_battle_buffs
        .insert("HongZaoZong".to_string(), 3);
    battle
        .players
        .p1
        .initial_battle_buffs
        .insert("DanHuangZong".to_string(), 1);
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.core.hp = 10;
    state.p1.core.max_hp = 100;
    state.p1.status.lost_mind = 4;

    let first = state.mutate_actor_hp(PlayerSide::P1, 5, false, false);
    assert_eq!((first.resolved, first.applied), (7, 7));
    assert_eq!(state.p1.hp_mutation.appetite, 3);
    assert_eq!(state.p1.hp_mutation.egg_yolk_zongzi, 0);
    assert_eq!(state.p1.hp_mutation.red_date_zongzi, 0);

    let second = state.mutate_actor_hp(PlayerSide::P1, 5, false, false);
    assert_eq!((second.resolved, second.applied), (4, 4));
}

#[test]
fn immortal_egg_yolk_zongzi_consumes_per_selected_card_then_converts_at_max_rank() {
    let mut battle = fixture(
        deck(original_card_definition_by_id(0).expect("missing basic attack")),
        deck(basic_attack()),
    );
    battle.players.p1.base_max_hp = 100;
    battle.players.p2.base_max_hp = 100;
    battle
        .players
        .p1
        .initial_battle_buffs
        .insert("XianDanHuangZong".to_string(), 3);
    let mut state = ReplayState::test_from_fixture(&battle);

    state.test_execute_one_card(PlayerSide::P1);
    assert_eq!(state.p1.deck.slots[0].card.id, 10_000);
    state.test_execute_one_card(PlayerSide::P1);
    assert_eq!(state.p1.deck.slots[0].card.id, 20_000);
    state.test_execute_one_card(PlayerSide::P1);

    assert_eq!(state.p1.deck.slots[0].card.id, 20_000);
    assert_eq!(state.p1.hp_mutation.immortal_egg_yolk_zongzi, 0);
    assert_eq!(state.p1.hp_mutation.appetite, 2);
}

#[test]
fn card_324_max_hp_and_healing_both_enter_adaptation_kernels() {
    let mut vitality = card(324, 324, "幻生机绽放");
    vitality.other_params = vec![10, 1].into();
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(vitality.clone()), deck(basic_attack())));
    state.p1.turn.adaptation = 1;

    state.test_apply_card_effect(PlayerSide::P1, &vitality, 0);

    assert_eq!(state.p1.core.max_hp, 44);
    assert_eq!(state.p1.core.hp, 44);
    assert_eq!(state.p1.fate.mirage_vitality_bloom, 1);
}

#[test]
fn mirage_vitality_bloom_heal_accumulates_across_casts() {
    // Card_324 ModifyBuffValue adds otherParams[1]. A second cast (回响再执行)
    // must not overwrite the first. Turn end spends the summed buff value.
    let mut vitality = card(20_324, 324, "幻•生机绽放");
    vitality.other_params = vec![20, 16].into();
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(vitality.clone()), deck(basic_attack())));
    state.test_apply_card_effect(PlayerSide::P1, &vitality, 0);
    state.test_apply_card_effect(PlayerSide::P1, &vitality, 0);
    assert_eq!(state.p1.fate.mirage_vitality_bloom, 2);
    assert_eq!(state.p1.fate.mirage_vitality_bloom_heal, 32);
    let max_before = state.p1.core.max_hp;
    assert_eq!(state.p1.core.hp, max_before);
    state.trigger_turn_end_formations(PlayerSide::P1);
    assert_eq!(state.p1.core.max_hp, max_before + 32);
    assert_eq!(state.p1.core.hp, max_before);
}
