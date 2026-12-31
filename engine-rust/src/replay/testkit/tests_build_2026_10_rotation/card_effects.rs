use super::*;

#[test]
fn zhuan_shi_222_grants_base_agility_without_stance() {
    // Card_222.cs：先无条件 ShenFa += otherParams[0]；无拳/棍架势时不攻击、不切架势。
    let zhuan_shi = original(222);
    let battle = fixture(deck(zhuan_shi.clone()), deck(basic_attack()));
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.beng.quan_stance = 0;
    state.p1.beng.gun_stance = 0;
    let p2_hp = state.p2.core.hp;

    state.test_apply_card_effect(PlayerSide::P1, &zhuan_shi, 0);

    assert_eq!(state.p1.turn.agility, other_param(&zhuan_shi, 0));
    assert_eq!(state.p2.core.hp, p2_hp);
    assert_eq!(
        (state.p1.beng.quan_stance, state.p1.beng.gun_stance),
        (0, 0)
    );
}

#[test]
fn kuang_lei_29_gains_configured_anima_before_flaw() {
    // Card_29.cs：ModifyAnima(anima) 后给对方破绽 otherParams[0]。
    let thunder = original(29);
    let battle = fixture(deck(thunder.clone()), deck(basic_attack()));
    let mut state = ReplayState::test_from_fixture(&battle);
    let anima = state.p1.core.anima;

    state.test_apply_card_effect(PlayerSide::P1, &thunder, 0);

    assert_eq!(state.p1.core.anima, anima + thunder.anima.unwrap());
    assert_eq!(state.p2.status.flaw, other_param(&thunder, 0));
}

#[test]
fn yin_fu_214_raises_max_hp_and_hp_first() {
    // Card_214.cs：ModifyMaxHp / ModifyHp(otherParams[3]) → 虚弱 → 破绽 → 阴符玉简。
    let jade = original(214);
    let battle = fixture(deck(jade.clone()), deck(basic_attack()));
    let mut state = ReplayState::test_from_fixture(&battle);
    let (hp, max_hp) = (state.p1.core.hp, state.p1.core.max_hp);

    state.test_apply_card_effect(PlayerSide::P1, &jade, 0);

    let gain = other_param(&jade, 3);
    assert_eq!(gain, 3);
    assert_eq!(state.p1.core.max_hp, max_hp + gain);
    assert_eq!(state.p1.core.hp, hp + gain);
    assert_eq!(state.p2.status.weakness, other_param(&jade, 0));
    assert_eq!(state.p2.status.flaw, other_param(&jade, 1));
}

#[test]
fn extreme_yin_fu_457_sets_debuffs_and_extra_action() {
    // Card_457.cs：dst 虚弱(XuRuo 101)+otherParams[0] → dst 破绽(PoZhan 102)+otherParams[1]
    // → dst 阴符玉简(YinFuYuJian 440)=otherParams[2]（Set）→ src 再次行动(ExActionAgain 315)+1。
    // CardConfig 457/10457/20457 otherParams=[1,2,50]/[2,2,50]/[3,2,50]，actionAgain=true。
    for (id, expected_weakness) in [(457, 1), (10_457, 2), (20_457, 3)] {
        let jade = original(id);
        assert_eq!(jade.action_again, Some(true), "id={id}");
        assert_eq!(other_param(&jade, 1), 2, "id={id}");
        assert_eq!(other_param(&jade, 2), 50, "id={id}");
        let battle = fixture(deck(jade.clone()), deck(basic_attack()));
        let mut state = ReplayState::test_from_fixture(&battle);
        let (hp, max_hp) = (state.p1.core.hp, state.p1.core.max_hp);
        state.p2.status.yin_fu = 30;
        state.test_apply_card_effect(PlayerSide::P1, &jade, 0);
        assert_eq!(other_param(&jade, 0), expected_weakness, "id={id}");
        assert_eq!(state.p2.status.weakness, expected_weakness, "id={id}");
        assert_eq!(state.p2.status.flaw, 2, "id={id}");
        assert_eq!(state.p2.status.yin_fu, 50, "id={id}");
        assert_eq!(state.p1.turn.extra_actions, 1, "id={id}");
        assert_eq!(state.p1.core.hp, hp, "id={id}");
        assert_eq!(state.p1.core.max_hp, max_hp, "id={id}");
    }
}

#[test]
fn ling_ping_activates_original_named_element_of_unimplemented_card() {
    // HF pa_90ce6396 cp0: 灵瓶 contains 木灵•散枝叶;
    // original ActiveWuXingInName activates wood, triggering 200/202.
    assert_eq!(
        super::support::element_from_card(&original(7_000_112)),
        Some(Element::Wood)
    );
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.talents = vec![199, 200, 202];
    battle
        .players
        .p1
        .talent_card_params
        .insert("199".into(), vec![7_000_112]);
    let state = ReplayState::test_from_fixture(&battle);
    assert_eq!(state.p1.core.max_hp, 32);
    assert_eq!(state.p1.core.hp, 30);
    assert_eq!(state.p1.core.anima, 1);
    assert!(state
        .p1
        .elements
        .activated_elements
        .contains(&Element::Wood));
}

#[test]
fn baicao_activation_runs_after_first_use_xian_mo_healing() {
    // CardActionBase.OnBeforeExecuted runs XianMo.OnPlayCard before its talent
    // loop. A first-use 13002 heal is capped at max HP 78 before talent 200
    // activates wood and raises max HP to 80 (HF pa_64e3e620).
    let calamity = original(11_010_023);
    let mut battle = fixture(deck(calamity), deck(basic_attack()));
    battle.players.p1.talents = vec![200];
    battle.players.p1.xian_mo_strategies = vec![13_002];
    battle
        .players
        .p1
        .xian_mo_temp_datas
        .insert("13002".into(), 0);
    battle.decision_tape = vec![-1; 4];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.core.hp = 74;
    state.p1.core.max_hp = 78;

    state.apply_before_execute_effect_hooks(PlayerSide::P1, &original(11_010_023), 0, false);

    assert_eq!((state.p1.core.hp, state.p1.core.max_hp), (78, 80));
    assert!(state
        .p1
        .elements
        .activated_elements
        .contains(&Element::Wood));
}

#[test]
fn fei_yan_ling_jian_receives_hundred_bird_spirit_sword_cost_reduction() {
    // HF pa_83159049 cp13: original spends zero anima.
    let swallow = original(1_000_101);
    let battle = fixture(deck(swallow.clone()), deck(basic_attack()));
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.sword.hundred_bird_spirit_sword_art = 1;
    assert_eq!(
        super::support::effective_anima_cost(&swallow, &state.p1, Some(0)),
        0
    );
}

#[test]
fn xian_mo_sword_bodies_preserve_cloud_count_and_defense_sampling() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    let sea = original(1_000_104);
    state.p1.sword.cloud_chain = 2;
    state.test_apply_card_effect(PlayerSide::P1, &sea, 0);
    assert_eq!(state.p1.sword.cloud_chain, 4);
    assert_eq!(state.p1.sword.cloud_sea, 2);
    assert_eq!(state.p1.core.anima, 3);
    let glow = original(1_000_107);
    state.p1.core.anima = 10;
    state.p1.sword.sword_intent = 2;
    state.test_apply_card_effect(PlayerSide::P1, &glow, 0);
    assert_eq!(state.p1.sword.sword_intent, 3);
    assert_eq!(state.p1.core.defense, 8);
    let blades = original(1_000_108);
    state.p1.core.defense = 15;
    state.p2.core.hp = 100;
    state.p2.core.max_hp = 100;
    state.p1.sword.sword_intent = 0;
    state.test_apply_card_effect(PlayerSide::P1, &blades, 0);
    assert_eq!(state.p2.core.hp, 84);
}

#[test]
fn san_zhi_ye_arms_only_in_wood_and_drains_before_the_next_body() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    let branches = original(7_000_112);
    state.test_apply_card_effect(PlayerSide::P1, &branches, 0);
    assert_eq!(state.p1.elements.wood_scattered_branches, 0);
    state.activate_element(PlayerSide::P1, Element::Wood);
    state.test_apply_card_effect(PlayerSide::P1, &branches, 0);
    assert_eq!(state.p1.elements.wood_scattered_branches, 2);
    state.p1.core.attack_bonus = 2;
    state.p1.core.hp = 20;
    state.apply_before_execute_effect_hooks(PlayerSide::P1, &basic_attack(), 0, false);
    assert_eq!((state.p1.core.hp, state.p2.core.hp), (23, 27));
    assert_eq!(state.p1.elements.wood_scattered_branches, 1);
}

#[test]
fn ran_jin_mie_uses_fire_earth_metal_bonuses_without_attack() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    for element in [Element::Fire, Element::Earth, Element::Metal] {
        state.activate_element(PlayerSide::P1, element);
    }
    state.p1.core.attack_bonus = 2;
    state.p1.core.defense = 9;
    state.p1.sword.sharpness = 4;
    state.p2.core.hp = 100;
    state.p2.core.max_hp = 100;
    state.p2.core.defense = 99;
    state.test_apply_card_effect(PlayerSide::P1, &original(7_000_113), 0);
    assert_eq!(
        (
            state.p2.core.hp,
            state.p2.core.max_hp,
            state.p2.core.defense
        ),
        (82, 82, 99)
    );
}

#[test]
fn ju_ling_zhen_heals_before_internal_injury_at_the_hp_cap() {
    // HF pa_b0e272bd cp7: original p2 def4 versus old Rust3.
    // OnTurnStarted JuLinZhen IL_0e56, NeiShang IL_1a4c;
    // ModifyAnima -> JingQiXinFa -> ModifyHp -> Talent64Defense.
    let mut battle = fixture(deck(original(12)), deck(basic_attack()));
    battle.players.p1.talents = vec![64];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.p1.core.hp = 28;
    state.p1.fate.quiet_mindset = 2;
    state.p1.formations.spirit_gathering_formation = 1;
    state.p1.formations.spirit_gathering_formation_value = 2;
    state.p1.status.internal_injury = 2;
    state.test_play_actor_turn();
    assert_eq!(state.p1.core.hp, 30);
    assert_eq!(state.p1.core.defense, 3);
}

#[test]
fn shen_long_bai_wei_heals_then_uses_first_strike_jump_or_turn_healing_defense() {
    let dragon = original(4_000_103);
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(dragon.clone()), deck(basic_attack())));
    state.p1.core.hp = 10;
    state.test_apply_card_effect(PlayerSide::P1, &dragon, 0);
    assert_eq!(state.p1.core.hp, 17);
    assert_eq!(state.p1.turn.jump_to_previous_card, 1);
    state.p1.core.hp = 10;
    state.p1.fate.next_rear_move_bypass = 1;
    state.p1.dream_mirage.turn_hp_gained = 2;
    state.test_apply_card_effect(PlayerSide::P1, &dragon, 0);
    assert_eq!(state.p1.core.defense, 4);
}

#[test]
fn ling_yuan_wai_fang_overflow_heal_damages_opponent() {
    // Card_4000106 then BattleCharacter.ModifyHp:10110 ReflectDamage.
    let card = original(4_000_106);
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(card.clone()), deck(basic_attack())));
    state.p1.core.hp = 30;
    state.p1.core.max_hp = 30;
    state.p1.core.anima = 0;
    state.p2.core.hp = 80;
    state.p2.core.max_hp = 80;
    state.p2.core.defense = 0;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    let heal = other_param(&card, 0) + card.anima.unwrap_or(0);
    assert_eq!(state.p1.astrology.ling_yuan_wai_fang, other_param(&card, 1));
    assert_eq!(state.p1.core.hp, 30);
    assert_eq!(state.p1.core.anima, card.anima.unwrap_or(0));
    assert_eq!(state.p2.core.hp, 80 - heal);
}

#[test]
fn xing_yi_lian_marks_current_star_grid_or_gains_star_power() {
    // CardActionBase.OnBeforeExecuted:3618-3629 and Card_4000104.
    let card = original(4_000_104);
    let follow = original(4_000_028);
    let mut state = ReplayState::test_from_fixture(&fixture(
        super::test_support::resize_deck(vec![card.clone(), follow.clone()], basic_attack()),
        deck(basic_attack()),
    ));
    state.p1.core.hp = 20;
    state.p1.core.max_hp = 40;
    state.p1.astrology.star_slots.clear();
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    assert_eq!(state.p1.fate.xing_yi_lian, other_param(&card, 0));
    let heal = other_param(&original(4_000_104), 1);
    state.apply_before_execute_effect_hooks(PlayerSide::P1, &follow, 1, true);
    assert_eq!(state.p1.astrology.star_slots, vec![1]);
    assert_eq!(state.p1.core.hp, 20 + heal);
    assert_eq!(state.p1.astrology.star_power, 0);
    state.apply_before_execute_effect_hooks(PlayerSide::P1, &follow, 1, true);
    assert_eq!(state.p1.astrology.star_power, 1);
    assert_eq!(state.p1.fate.xing_yi_lian, other_param(&card, 0) - 2);
}

#[test]
fn zhu_chen_bu_grants_defense_to_the_attacker() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.elements.zhu_chen_bu = 1;
    state.p1.core.defense = 0;
    state.p2.core.hp = 100;
    state.p2.core.max_hp = 100;
    state.p2.core.defense = 0;
    state.p2.status.external_injury = 0;
    state.apply_damage(PlayerSide::P1, 9, true, false, false);
    assert_eq!(state.p1.elements.zhu_chen_bu, 0);
    assert_eq!(state.p1.core.defense, 3);
    assert_eq!(state.p2.core.hp, 91);

    state.p1.elements.zhu_chen_bu = 1;
    state.p1.core.defense = 0;
    state.p2.core.defense = 20;
    state.apply_damage(PlayerSide::P1, 9, true, false, false);
    assert_eq!(state.p1.elements.zhu_chen_bu, 0);
    assert_eq!(state.p1.core.defense, 0);
    assert_eq!(state.p2.core.defense, 11);

    state.p1.elements.zhu_chen_bu = 1;
    state.p1.core.defense = 0;
    state.p2.core.hp = 100;
    state.p2.core.defense = 0;
    state.p2.core.guard = 1;
    state.apply_damage(PlayerSide::P1, 9, true, false, false);
    assert_eq!(state.p1.elements.zhu_chen_bu, 0);
    assert_eq!(state.p1.core.defense, 0);
    assert_eq!(state.p2.core.guard, 0);
    assert_eq!(state.p2.core.hp, 100);

    state.p1.elements.zhu_chen_bu = 1;
    state.p1.elements.metal_cauldron_drop = 1;
    state.p1.core.defense = 0;
    state.p2.core.defense = 7;
    state.apply_damage(PlayerSide::P1, 9, true, false, false);
    assert_eq!(state.p1.elements.zhu_chen_bu, 0);
    assert_eq!(state.p1.core.defense, 1);
    assert_eq!(state.p2.core.defense, 0);
    assert_eq!(state.p2.core.hp, 96);
}

#[test]
fn qian_ren_jian_zhen_is_a_sword_formation_for_shared_callbacks() {
    // HF pa_e7b91805 cp12: 连环剑阵 must copy 千刃剑阵,
    // not skip it and copy the earlier 御空剑阵.
    let battle = fixture(deck(basic_attack()), deck(basic_attack()));
    let state = ReplayState::test_from_fixture(&battle);
    assert!(super::support::is_sword_formation_card(
        &state.p1,
        &original(1_000_108)
    ));
}

#[test]
fn beng_quan_fei_zhou_inherits_flaw_on_effective_beng_quan() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p1.beng.beng_tian_step = 1;
    state.p1.beng.beng_quan_fei_zhou = 2;
    state.execute_card_transaction(PlayerSide::P1);
    assert_eq!(state.p2.status.flaw, 2);
    assert_eq!(state.p1.beng.beng_quan_fei_zhou, 0);
}

#[test]
fn zero_negative_status_does_not_trigger_star_erosion() {
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(basic_attack()), deck(basic_attack())));
    state.p2.astrology.star_erosion = 2;
    state.add_actor_negative_status(PlayerSide::P2, 100, 0);
    assert_eq!(state.p2.status.internal_injury, 0);
    assert_eq!(state.p2.astrology.star_erosion, 2);

    state.add_actor_negative_status(PlayerSide::P2, 100, 1);
    assert_eq!(state.p2.status.internal_injury, 3);
    assert_eq!(state.p2.astrology.star_erosion, 0);
}

#[test]
fn mirage_flow_activates_both_wrapped_neighbors_on_generation() {
    // Card_295.cs：相邻两名任一方向相生 → ActiveWuXingInName(prev) +
    // ActiveWuXingInName(next) + 再次行动；相邻按 unlockGrids 回绕。
    // HF pa_5be234ec cp2：0 槽 295 相邻 7 槽火（回绕）/1 槽木，
    // 木生火，原版火木双激活 + 防 +4（旧引擎只激活 next 的木）。
    let flow = original(295);
    let wood = card(7_010_061, 7_000_061, "木灵•暗香");
    let fire = card(7_000_113, 7_000_113, "火灵•燃烬灭");
    let filler = basic_attack();
    let mut battle = fixture(
        vec![
            flow.clone(),
            wood,
            filler.clone(),
            filler.clone(),
            filler.clone(),
            filler.clone(),
            filler.clone(),
            fire,
        ],
        deck(basic_attack()),
    );
    battle.players.p1.active_slot_count = 8;
    let mut state = ReplayState::test_from_fixture(&battle);
    state.test_apply_card_effect(PlayerSide::P1, &flow, 0);
    assert_eq!(state.p1.elements.activated_fire, 1);
    assert_eq!(state.p1.elements.activated_wood, 1);
    assert_eq!(state.p1.turn.extra_actions, 0); // Card_295 writes cardConfig.actionAgain, not Buff 315.
    assert!(ReplayState::test_from_fixture(&battle).execute_card_transaction(PlayerSide::P1));
    assert_eq!(
        state.p1.core.defense,
        2 * other_param(&flow, 0),
        "已激活数 2 × otherParams[0]"
    );

    let mut battle = fixture(deck(flow.clone()), deck(basic_attack()));
    battle.players.p1.active_slot_count = 8;
    let mut state = ReplayState::test_from_fixture(&battle);
    state.test_apply_card_effect(PlayerSide::P1, &flow, 0);
    assert_eq!(state.p1.elements.activated_fire, 0);
    assert_eq!(state.p1.elements.activated_wood, 0);
    assert_eq!(state.p1.turn.extra_actions, 0);
    assert!(!ReplayState::test_from_fixture(&battle).execute_card_transaction(PlayerSide::P1));
    assert_eq!(state.p1.core.defense, 0);
}

#[test]
fn dark_owl_sword_grants_uncapped_defense_at_each_rarity() {
    // Card_260.cs (26939223)：三档均取消防御上限。用 9 灵气越过前两档的旧上限。
    for (id, attack, defense) in [(260, 4, 9), (10260, 6, 18), (20260, 8, 27)] {
        let card = original(id);
        let mut state =
            ReplayState::test_from_fixture(&fixture(deck(card.clone()), deck(basic_attack())));
        let target_hp = state.p2.core.hp;
        state.p1.core.anima = 9;
        state.test_apply_card_effect(PlayerSide::P1, &card, 0);
        assert_eq!(state.p2.core.hp, target_hp - attack, "card {id}");
        assert_eq!(state.p1.core.defense, defense, "card {id}");
    }

    let base = original(260);
    let mut state =
        ReplayState::test_from_fixture(&fixture(deck(base.clone()), deck(basic_attack())));
    state.test_apply_card_effect(PlayerSide::P1, &base, 0);
    assert_eq!(state.p1.core.defense, 0);
}

#[test]
fn dream_heavenly_mandate_shifts_the_opponent_without_self_damage() {
    let card = original(335);
    let mut battle = fixture(deck(card.clone()), deck(basic_attack()));
    battle.players.p2.active_slot_count = 2;
    let mut state = ReplayState::test_from_fixture(&battle);
    let hp = state.p1.core.hp;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    assert_eq!(state.p1.core.hp, hp);
    assert_eq!(state.p2.deck.queue, vec![1, 0]);
}

#[test]
fn first_use_upgrade_runs_before_paint_finishing_touch() {
    // CardActionBase.cs Execute：13003 检查（IL_1816）在前，画龙检查（IL_1a01）
    // 在后。HF pa_86273610：t2 时 13003 先把 0 槽 4010027 升到
    // 4020027（noUpgrade），画龙检查失效、画龙层数保留；旧顺序误耗画龙，
    // t4 打不出 4010033。
    let calm = original(4010027);
    let moon = original(4000033);
    let filler = basic_attack();
    let mut battle = fixture(
        vec![
            calm,
            moon,
            filler.clone(),
            filler.clone(),
            filler.clone(),
            filler.clone(),
            filler.clone(),
            filler,
        ],
        deck(basic_attack()),
    );
    battle.players.p1.active_slot_count = 8;
    battle.players.p1.xian_mo_strategies = vec![13003];
    battle.players.p2.xian_mo_strategies = vec![1007];
    let mut state = ReplayState::test_from_fixture(&battle);
    assert_eq!(state.p1.fate.paint_finishing_touch, 1);
    assert_eq!(state.p2.fate.paint_finishing_touch, 1);
    state.test_execute_one_card(PlayerSide::P1);
    assert_eq!(state.test_actor_card(PlayerSide::P1, 0).id, 4020027);
    assert_eq!(state.p1.fate.paint_finishing_touch, 1);
    state.test_execute_one_card(PlayerSide::P1);
    assert_eq!(state.test_actor_card(PlayerSide::P1, 1).id, 4010033);
    assert_eq!(state.p1.fate.paint_finishing_touch, 0);
}

#[test]
fn build_27644787_card_updates_201_413_485_1000117() {
    // Card_201 木灵天罡阵: anima += 2 before attack bonus & wood_healing_formation.
    let c201 = original(201);
    let mut s201 = ReplayState::test_from_fixture(&fixture(deck(c201.clone()), deck(basic_attack())));
    s201.test_apply_card_effect(PlayerSide::P1, &c201, 0);
    assert_eq!(s201.p1.core.anima, 2);
    assert_eq!(s201.p1.elements.wood_healing_formation, 1);

    // Card_413 火灵•焚花印: reduces both HP and MaxHP by actual_damage * otherParams[0].
    let c413 = original(413);
    let mut s413 = ReplayState::test_from_fixture(&fixture(deck(c413.clone()), deck(basic_attack())));
    s413.p2.core.max_hp = 100;
    s413.p2.core.hp = 100;
    s413.test_apply_card_effect(PlayerSide::P1, &c413, 0);
    let hit = c413.attack.unwrap_or(0);
    let extra = hit * other_param(&c413, 0);
    assert_eq!(s413.p2.core.hp, 100 - hit - extra);
    assert_eq!(s413.p2.core.max_hp, 100 - extra);

    // Card_485 魔剑•吞岳: grants def (+ extra on rear move) alongside attack and maxHp/hp.
    let c485 = original(485);
    let mut s485 = ReplayState::test_from_fixture(&fixture(deck(c485.clone()), deck(basic_attack())));
    s485.p2.core.largest_single_hp_loss = 4;
    s485.p1.deck.slots[0].used = true;
    s485.test_execute_one_card(PlayerSide::P1);
    assert_eq!(s485.p1.core.defense, c485.defense.unwrap_or(0) + 4);
    assert_eq!(s485.p1.core.max_hp, 30 + other_param(&c485, 0) + 4);

    // Card_1000117 极•剑挡: once per battle (BuffType 880 JiJianDangYiChuFa), even with two copies.
    let c117 = original(1_000_117);
    let mut b117 = fixture(
        vec![c117.clone(), c117.clone(), basic_attack(), basic_attack(), basic_attack(), basic_attack(), basic_attack(), basic_attack()],
        deck(basic_attack()),
    );
    b117.players.p1.active_slot_count = 8;
    let mut s117 = ReplayState::test_from_fixture(&b117);
    s117.test_apply_card_effect(PlayerSide::P1, &c117, 0);
    assert_eq!(s117.p1.core.guard, other_param(&c117, 0));
    assert_eq!(s117.p1.fate.ji_jian_dang_triggered, 1);
    s117.p1.core.guard = 0;
    s117.test_apply_card_effect(PlayerSide::P1, &c117, 1);
    assert_eq!(s117.p1.core.guard, 0);
}

#[test]
fn temporary_upgrade_precedes_pending_downgrade_on_a_one_star_card() {
    let mut battle = fixture(deck(basic_attack()), deck(original(11_000_020)));
    battle.source = Some(crate::fixture::FixtureSource {
        round: Some(6),
        ..Default::default()
    });
    battle.players.p1.xian_mo_strategies = vec![13007];
    battle.players.p2.xian_mo_strategies = vec![31010];
    battle.players.p2.talents = vec![30_096];
    let mut state = ReplayState::test_from_fixture(&battle);
    state.test_execute_one_card(PlayerSide::P1);
    assert_eq!(state.p2.fate.next_card_temporary_upgrade, 1);
    assert_eq!(state.p2.fate.next_card_downgrade, 1);

    state.test_execute_one_card(PlayerSide::P2);
    assert_eq!(state.test_events().last().unwrap().card_id, Some(11_000_020));
    assert_eq!(state.p2.fate.next_card_temporary_upgrade, 0);
    assert_eq!(state.p2.fate.next_card_downgrade, 0);
}

#[test]
fn build_27644787_xianmo_31003_31005_31010_31011_31025_31029_31034_31045_33007() {
    // 31003: round 6 refunds 20% (floor), round 13 refunds 100%.
    let mut b3 = fixture(deck(basic_attack()), deck(basic_attack()));
    b3.players.p1.xian_mo_strategies = vec![31003];
    let mut s3 = ReplayState::test_from_fixture(&b3);
    s3.battle_round = Some(6);
    s3.p1.sword.sword_intent = 10;
    s3.modify_sword_intent(PlayerSide::P1, -5);
    assert_eq!(s3.p1.sword.sword_intent, 6);
    assert_eq!(s3.p1.fate.xian_mo_31003_triggered, 1);

    // 31005: turn start grants ignore_defense_attacks at round 8; 20% bonus rounds up (ceil).
    let mut b5 = fixture(deck(basic_attack()), deck(basic_attack()));
    b5.players.p1.xian_mo_strategies = vec![31005];
    let mut s5 = ReplayState::test_from_fixture(&b5);
    s5.battle_round = Some(8);
    s5.apply_turn_start_phases(PlayerSide::P1);
    assert_eq!(s5.p1.turn.ignore_defense_attacks, 1);
    s5.p2.core.defense = 10;
    let hp0 = s5.p2.core.hp;
    s5.apply_attack(PlayerSide::P1, 3, 0);
    // ceil(3 * 120 / 100) = 4, ignoring defense.
    assert_eq!(s5.p2.core.hp, hp0 - 4);
    assert_eq!(s5.p2.core.defense, 10);

    // 31010: naming talents grant KuangJian / LianYun / XiaZhangPaiLinShiShengJi from round 6.
    for (talent, expect) in [(10_096, (1, 0, 0)), (20_096, (0, 2, 0)), (30_096, (0, 0, 1))] {
        let mut b10 = fixture(deck(basic_attack()), deck(basic_attack()));
        b10.players.p1.talents = vec![talent];
        b10.players.p1.xian_mo_strategies = vec![31010];
        b10.source = Some(crate::fixture::FixtureSource { round: Some(6), ..Default::default() });
        let s10 = ReplayState::test_from_fixture(&b10);
        assert_eq!(
            (s10.p1.sword.frenzy_sword, s10.p1.sword.cloud_chain, s10.p1.fate.next_card_temporary_upgrade),
            expect
        );
    }

    // 31011: 3 dmg at round 8, 5 dmg at round 14.
    for (round, dmg) in [(8, 3), (14, 5)] {
        let mut b11 = fixture(deck(basic_attack()), deck(basic_attack()));
        b11.players.p1.xian_mo_strategies = vec![31011];
        let mut s11 = ReplayState::test_from_fixture(&b11);
        s11.battle_round = Some(round);
        let hp0 = s11.p2.core.hp;
        s11.modify_sword_intent(PlayerSide::P1, 1);
        assert_eq!(s11.p2.core.hp, hp0 - dmg);
    }

    // 31025: activates card element and deals 3 (+ 3 * WuXingActiveNumber from round 13).
    let fire = original(7_000_069);
    for (round, dmg) in [(12, 3), (13, 6)] {
        let mut b25 = fixture(deck(fire.clone()), deck(basic_attack()));
        b25.players.p1.xian_mo_strategies = vec![31025];
        b25.players.p1.xian_mo_temp_datas.insert("31025".into(), 0);
        let mut s25 = ReplayState::test_from_fixture(&b25);
        s25.battle_round = Some(round);
        let hp0 = s25.p2.core.hp;
        s25.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &fire, 0, false);
        assert_eq!(s25.p2.core.hp, hp0 - dmg);
    }

    // 31029: round 11 turn 1 start activates all 5 elements when anima >= 5.
    let mut b29 = fixture(deck(basic_attack()), deck(basic_attack()));
    b29.players.p1.xian_mo_strategies = vec![31029];
    b29.players.p1.initial_anima = 5;
    b29.source = Some(crate::fixture::FixtureSource { round: Some(11), ..Default::default() });
    let mut s29 = ReplayState::test_from_fixture(&b29);
    assert!(s29.p1.elements.activated_elements.is_empty());
    s29.apply_turn_start_phases(PlayerSide::P1);
    assert_eq!(s29.p1.elements.activated_elements.len(), 5);

    // 31034: round 11 battle start upgrades first 秘印 card when deck has 1 element.
    let mut b34 = fixture(deck(fire.clone()), deck(basic_attack()));
    b34.players.p1.xian_mo_strategies = vec![31034];
    b34.source = Some(crate::fixture::FixtureSource { round: Some(11), ..Default::default() });
    let s34 = ReplayState::test_from_fixture(&b34);
    assert_eq!(s34.test_actor_card(PlayerSide::P1, 0).id, 7_010_069);

    // 31045: on-play hpCost deals hpCost / 2 damage from round 8.
    let cost_card = original(10_000_005); // hpCost > 0
    if cost_card.hp_cost.unwrap_or(0) >= 2 {
        let mut b45 = fixture(deck(cost_card.clone()), deck(basic_attack()));
        b45.players.p1.xian_mo_strategies = vec![31045];
        let mut s45 = ReplayState::test_from_fixture(&b45);
        s45.battle_round = Some(11);
        let hp0 = s45.p2.core.hp;
        s45.apply_verified_xian_mo_on_play_card(PlayerSide::P1, &cost_card, 0, false);
        assert_eq!(s45.p2.core.hp, hp0 - cost_card.hp_cost.unwrap_or(0) / 2);
    }

    // 33007: turn 3 grants temporary guard 2 (survives turn 3 start, clears on turn 4 start).
    let mut b07 = fixture(deck(basic_attack()), deck(basic_attack()));
    b07.players.p1.xian_mo_strategies = vec![33007];
    let mut s07 = ReplayState::test_from_fixture(&b07);
    s07.apply_turn_start_phases(PlayerSide::P1);
    s07.apply_turn_start_phases(PlayerSide::P1);
    assert_eq!((s07.p1.core.guard, s07.p1.core.temporary_guard), (0, 0));
    s07.apply_turn_start_phases(PlayerSide::P1);
    assert_eq!((s07.p1.core.guard, s07.p1.core.temporary_guard), (2, 2));
    assert_eq!(s07.p1.core.hp, 18);
    s07.apply_turn_start_phases(PlayerSide::P1);
    assert_eq!((s07.p1.core.guard, s07.p1.core.temporary_guard), (0, 0));
}

#[test]
fn build_27685464_cards_4000063_and_4000091_use_consume_guaxiang_for_random() {
    // Build 27685464 ConsumeGuaXiangForRandom(): false under ZiMangXingBao
    // (spends star_power), true under 31014 (converts anima into hexagram).
    let run_case = |card: &CardDefinition, tape: Vec<i64>, anima: i64, use_31014: bool, stars: i64| {
        let mut b = fixture(deck(card.clone()), deck(basic_attack()));
        b.decision_tape = tape;
        b.players.p1.initial_anima = anima;
        if use_31014 {
            b.players.p1.xian_mo_strategies = vec![31014];
        }
        let mut s = ReplayState::test_from_fixture(&b);
        if use_31014 {
            s.battle_round = Some(10);
        } else {
            s.p1.astrology.zi_mang_xing_bao = 1;
            s.p1.astrology.star_power = stars;
            s.p1.astrology.hexagram = 1;
        }
        s.test_execute_one_card(PlayerSide::P1);
        s
    };

    let card_63 = original(4_000_063);
    let hits = card_63.attack_count.unwrap_or(1).max(1);
    let tape_63 = vec![card_63.attack.unwrap_or(1); hits as usize];
    let base_anima = card_63.anima.unwrap_or(0).abs();
    let s_zm = run_case(&card_63, tape_63.clone(), base_anima, false, hits);
    assert_eq!((s_zm.p1.astrology.star_power, s_zm.p1.astrology.hexagram, s_zm.p1.core.anima), (0, 1, 0));
    let s_31014 = run_case(&card_63, tape_63, base_anima + 1, true, 0);
    assert_eq!((s_31014.p1.core.anima, s_31014.p1.astrology.hexagram), (1, 0));

    let card_91 = original(4_000_091);
    let tape_91 = vec![card_91.attack.unwrap_or(1), 5];
    let s91_zm = run_case(&card_91, tape_91.clone(), 0, false, 2);
    assert_eq!((s91_zm.p1.astrology.star_power, s91_zm.p1.astrology.hexagram), (0, 1));
    let s91_31014 = run_case(&card_91, tape_91, 2, true, 0);
    assert_eq!((s91_31014.p1.core.anima, s91_31014.p1.astrology.hexagram), (0, 2));
}

#[test]
fn card_4000063_counts_zero_attack_segment() {
    // Card_4000063.cs calls src.Attack(context, num2) unconditionally even when
    // num2 == 0, and CalculateAttack increments 323/493/326.
    let card_63 = original(4_000_063);
    let mut b = fixture(deck(card_63), deck(basic_attack()));
    b.decision_tape = vec![1, 0];
    let mut s = ReplayState::test_from_fixture(&b);
    s.test_execute_one_card(PlayerSide::P1);
    assert_eq!(s.p1.turn.turn_attack_segments, 2);
    assert_eq!(s.p1.turn.battle_attack_segments_total, 2);
    assert_eq!(s.p2.core.hp, 29);
}
