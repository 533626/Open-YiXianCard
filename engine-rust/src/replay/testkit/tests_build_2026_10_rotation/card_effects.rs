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
    // HF b9654ae79 frozen run 35 selected blocked 均缺 457 可执行行为（oracle-batches hf-auto-8734e1e96c24-0000）。
    for (id, expected_weakness) in [(457, 1), (10_457, 2), (20_457, 3)] {
        let jade = original(id);
        assert_eq!(jade.action_again, Some(true), "id={id}");
        assert_eq!(other_param(&jade, 1), 2, "id={id}");
        assert_eq!(other_param(&jade, 2), 50, "id={id}");
        let battle = fixture(deck(jade.clone()), deck(basic_attack()));
        let mut state = ReplayState::test_from_fixture(&battle);
        let (hp, max_hp) = (state.p1.core.hp, state.p1.core.max_hp);
        // Set 语义：预置 30，打出后应覆写为 50 而非累加到 80。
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
    // Only metadata is needed for a card stored in the bottle.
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
    assert_eq!(state.p1.elements.wood_scattered_branches, 3);
    state.p1.core.attack_bonus = 2;
    state.p1.core.hp = 20;
    state.apply_before_execute_effect_hooks(PlayerSide::P1, &basic_attack(), 0, false);
    assert_eq!((state.p1.core.hp, state.p2.core.hp), (23, 27));
    assert_eq!(state.p1.elements.wood_scattered_branches, 2);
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
    // Build 25981480: base 9 + fire 2*2 + earth 9/3 + metal 4/2 = 18.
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
    assert_eq!(state.p1.core.defense, 4); // (2 + 7) / 2, after the heal.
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
    let follow = original(4_000_028); // 星弈•点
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
    // BattleCharacter.ApplyDamage:11202-11209: attacker's ZhuChenBu, num/3 after def.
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

    // Guard (HuTi) absorbs all HP damage: ZhuChenBu consumes, but grants 0 defense.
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

    // Damage multiplier (metal_cauldron_drop / 巨鼎落) doubles post-defense wound:
    // 9 atk against 7 def => 2 post-defense, doubled to 4 damage => 4 / 3 = 1 defense.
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
    // BattleCharacter.ModifyBuffValue:8681 delta==0 return.
    // 拨草寻蛇(4000105) otherParams[0]=0 internal injury must not trigger or consume BeiXingShi/StarErosion.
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

    // 无相生对照：相邻皆为普通攻击，不激活、不再动、不加防。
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
    // 开局双方画龙 =1（p2 的 1007 授予；缺 tempData 视为 0 即开启）。
    assert_eq!(state.p1.fate.paint_finishing_touch, 1);
    assert_eq!(state.p2.fate.paint_finishing_touch, 1);
    // t2：0 槽升阶到 4020027，画龙保留。
    state.test_execute_one_card(PlayerSide::P1);
    assert_eq!(state.test_actor_card(PlayerSide::P1, 0).id, 4020027);
    assert_eq!(state.p1.fate.paint_finishing_touch, 1);
    // t4：1 槽非伏魔格，13003 跳过，画龙消耗并升阶到 4010033。
    state.test_execute_one_card(PlayerSide::P1);
    assert_eq!(state.test_actor_card(PlayerSide::P1, 1).id, 4010033);
    assert_eq!(state.p1.fate.paint_finishing_touch, 0);
}
