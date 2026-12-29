use super::*;
use crate::fixture::{BattleFixture, FixturePlayer};
use crate::model::{CardDefinition, PlayerSide};

fn original_card(id: i64) -> CardDefinition {
    super::test_support::original_card(id)
}

fn basic_attack() -> CardDefinition {
    super::test_support::original_card(0)
}

fn deck_with(cards: Vec<CardDefinition>) -> Vec<CardDefinition> {
    super::test_support::fill_deck(cards, basic_attack())
}

fn player(cards: Vec<CardDefinition>) -> FixturePlayer {
    super::test_support::make_player(cards, 5, 50, Some(0), 8, Some(6))
}

fn fixture(p1: FixturePlayer, p2: FixturePlayer) -> BattleFixture {
    super::test_support::default_fixture(p1, p2)
}

fn custom_card(id: i64, base_id: i64, name: &str) -> CardDefinition {
    super::test_support::test_card(id, base_id, name)
}

fn with_resonance(id: i64, round: i64) -> ReplayState {
    let mut p1 = player(deck_with(vec![basic_attack()]));
    p1.talent_resonance_id = Some(id);
    let mut state = ReplayState::test_from_fixture(&fixture(p1, player(deck_with(vec![basic_attack()]))));
    state.battle_round = Some(round);
    state
}

#[test]
fn resonance_resource_bonuses_respect_first_positive_gain_and_round() {
    let side = PlayerSide::P1;
    let mut attack = with_resonance(73, 13);
    assert_eq!(attack.gain_attack_bonus(side, 0), 0);
    assert_eq!(attack.gain_attack_bonus(side, 2), 3);
    assert_eq!(attack.gain_attack_bonus(side, 2), 2);
    let mut defense = with_resonance(75, 11);
    assert_eq!(defense.gain_defense(side, 0).visible_delta, 0);
    assert_eq!(defense.gain_defense(side, 1).visible_delta, 11);
    assert_eq!(defense.gain_defense(side, 1).visible_delta, 1);
    let mut small = with_resonance(20, 15);
    for _ in 0..2 {
        assert_eq!(small.gain_defense(side, 2).visible_delta, 3);
    }
    for (round, expected) in [(12, 2), (13, 4)] {
        let mut anima = with_resonance(77, round);
        let before = anima.p1.core.anima;
        anima.gain_anima(side, 1);
        anima.gain_anima(side, 1);
        assert_eq!(anima.p1.core.anima - before, expected);
    }
}

#[test]
fn resonance_30_resets_per_turn_and_119_uses_threshold_before_gain() {
    let side = PlayerSide::P1;
    let mut state = with_resonance(30, 6);
    let before = state.p1.core.anima;
    state.gain_hexagram(side, 1);
    state.gain_hexagram(side, 1);
    assert_eq!(state.p1.core.anima, before + 1);
    state.apply_turn_end_phases(side);
    state.gain_hexagram(side, 1);
    assert_eq!(state.p1.core.anima, before + 2);
    let mut star = with_resonance(119, 7);
    star.p1.identity.talents = vec![61].into();
    star.p1.astrology.star_power = 4;
    star.gain_hexagram(side, 2);
    assert_eq!(star.p1.astrology.star_power, 5);
    star.gain_hexagram(side, 1);
    assert_eq!(star.p1.astrology.star_power, 5);
}

#[test]
fn resonance_25_and_70_work_on_the_opponents_negative_status() {
    for (id, expected) in [(25, 4), (70, 3)] {
        let mut state = with_resonance(id, 13);
        state.add_actor_negative_status(PlayerSide::P2, 100, 1);
        state.add_actor_negative_status(PlayerSide::P2, 100, 1);
        assert_eq!(state.p2.status.internal_injury, expected);
        assert_eq!(state.p1.status.internal_injury, 0);
    }
}

#[test]
fn resonance_limit_increase_precedes_momentum_overflow_and_excess_physique_heals() {
    let side = PlayerSide::P1;
    let mut state = with_resonance(81, 8);
    state.p1.beng.momentum_limit = 3;
    state.p1.beng.momentum = 3;
    let before = state.p1.core.defense;
    state.modify_momentum(side, 3);
    assert_eq!(state.p1.beng.momentum_limit, 4);
    assert_eq!(state.p1.beng.momentum, 4);
    assert_eq!(state.p1.core.defense - before, 2);
    let mut body = with_resonance(82, 13);
    body.p1.core.hp = 20;
    body.p1.core.physique = body.p1.core.physique_limit;
    body.apply_physique_amount(side, 3);
    assert_eq!(body.p1.core.hp, 26);
}

#[test]
fn resonance_first_resource_thresholds_are_not_repeated() {
    let side = PlayerSide::P1;
    for (id, round, expected) in [(52, 10, 3), (52, 11, 4), (55, 12, 3), (55, 13, 4), (67, 11, 3)] {
        let mut state = with_resonance(id, round);
        state.p1.beng.momentum = 0;
        state.p1.beng.momentum_limit = 10;
        for _ in 0..2 {
            match id {
                52 => { state.modify_momentum(side, 1); }
                55 => { state.add_actor_negative_status(side, 367, 1); }
                _ => state.gain_hexagram(side, 1),
            }
        }
        assert_eq!(state.p1.beng.momentum + state.p1.status.meditation + state.p1.astrology.hexagram, expected);
    }
}

#[test]
fn resonance_activation_counts_each_element_and_distinguishes_fire() {
    let side = PlayerSide::P1;
    let mut state = with_resonance(124, 1);
    state.p1.identity.talents = vec![112].into();
    for _ in 0..3 {
        state.activate_element(side, Element::Earth);
    }
    assert_eq!(state.p1.core.defense, 24);
    let mut state = with_resonance(47, 12);
    state.p1.identity.talents = vec![138].into();
    let before = state.p2.core.hp;
    state.activate_element(side, Element::Fire);
    state.activate_element(side, Element::Water);
    assert_eq!(before - state.p2.core.hp, 9 + 5);
    let mut state = with_resonance(34, 14);
    let before = state.p1.core.hp;
    state.activate_element(side, Element::Metal);
    state.activate_element(side, Element::Earth);
    assert_eq!(state.p1.core.hp, before - 5);
    assert_eq!(state.p1.turn.extra_actions, 1);
}

#[test]
fn resonance_attack_bonuses_and_defense_carry_are_gated() {
    let side = PlayerSide::P1;
    for id in [53, 68] {
        let mut state = with_resonance(id, 9);
        state.p1.status.external_injury = 2;
        state.p1.astrology.star_power = 2;
        state.p1.astrology.star_slots.clear();
        let before = state.p2.core.hp;
        state.apply_attack(side, 3, 0);
        assert_eq!(before - state.p2.core.hp, 5);
    }
    let mut state = with_resonance(63, 13);
    state.apply_turn_end_phases(side);
    assert_eq!(state.p1.core.defense, 0);
    state.gain_defense(side, 1);
    state.apply_turn_end_phases(side);
    assert_eq!(state.p1.core.defense, 4);
}

#[test]
fn resonance_72_below_half_heals_exactly_once() {
    let mut state = with_resonance(72, 13);
    state.p1.core.max_hp = 80;
    state.p1.core.hp = 40;
    state.apply_turn_start_phases(PlayerSide::P1);
    assert_eq!(state.p1.core.hp, 40);
    state.p1.core.hp = 10;
    state.apply_turn_start_phases(PlayerSide::P1);
    state.apply_turn_start_phases(PlayerSide::P1);
    assert_eq!(state.p1.core.hp, 30);
}

#[test]
fn drunken_fist_stance_flaw_consumes_star_erosion() {
    let p1 = player(deck_with(vec![original_card(10_000_090)]));
    let mut p2 = player(deck_with(vec![basic_attack()]));
    p2.talents = vec![103];
    let mut state = ReplayState::test_from_fixture(&fixture(p1, p2));

    state.test_execute_one_card(PlayerSide::P1);

    assert_eq!(state.p1.status.flaw, 3);
    assert_eq!(state.p1.astrology.star_erosion, 0);
}

#[test]
fn drunken_fist_stance_accumulates_before_each_flaw_loss() {
    // 原版 Card_10000090.cs:145-148 累加醉拳架势，BattleCharacter.cs:8684-8691
    // 在每次失去破绽时按层数结算一次加攻。
    let run = |card_ids: &[i64]| {
        let cards: Vec<_> = card_ids.iter().map(|id| original_card(*id)).collect();
        let mut state = ReplayState::test_from_fixture(&fixture(
            player(deck_with(cards.clone())),
            player(deck_with(vec![basic_attack()])),
        ));

        for (slot, card) in cards.iter().enumerate() {
            state.test_apply_card_effect(PlayerSide::P1, card, slot);
        }
        let stance_before_flaw_loss = state.p1.status.drunken_fist_stance;
        let flaw_before_loss = state.p1.status.flaw;

        state.p1.tick_turn_end_statuses();

        (
            stance_before_flaw_loss,
            flaw_before_loss,
            state.p1.status.flaw,
            state.p1.core.attack_bonus,
        )
    };

    assert_eq!(run(&[10_000_090]), (1, 2, 1, 1));
    assert_eq!(run(&[10_000_090, 10_020_090]), (2, 4, 3, 2));
}

#[test]
fn ming_ye_mi_zong_uses_current_stack_for_first_hp_loss_reward() {
    let card = original_card(139);
    assert_eq!((card.id, card.other_params.to_vec()), (139, vec![2, 2]));
    let mut state = ReplayState::test_from_fixture(&fixture(
        player(deck_with(vec![card.clone()])),
        player(deck_with(vec![basic_attack()])),
    ));

    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    state.modify_actor_hp(PlayerSide::P1, -1, true, true);

    assert_eq!(
        (
            state.p1.mirage_ronghui.first_hp_loss_reward,
            state.p1.core.anima,
            state.p1.turn.agility,
        ),
        (1, 1, 3)
    );
}

#[test]
fn dream_frenzy_sword_zero_upgrades_only_the_first_rank_zero_frenzy_sword() {
    // 原版 BattleCharacter.cs:2411-2415 按牌组里 1030076/1040076 的张数授予
    // ShengJiXiaCiKuangJian(671)；CardActionBase.cs:1187-1193 在打出 rarity=0 的
    // 狂剑时消耗一层、扣 1030076.otherParams[2]=8 生命并就地升阶。
    let p1 = player(deck_with(vec![
        original_card(1_000_035),
        original_card(1_000_035),
        original_card(1_040_076),
    ]));
    let mut state = ReplayState::test_from_fixture(&fixture(p1, player(deck_with(vec![]))));
    let start_hp = state.p1.core.hp;
    assert_eq!(state.p1.sword.upgrade_next_frenzy_sword, 1);

    state.test_play_actor_turn();

    assert_eq!(state.p1.deck.slots[0].card.id, 1_010_035);
    assert_eq!(state.p1.core.hp, start_hp - 8);
    assert_eq!(state.p1.sword.upgrade_next_frenzy_sword, 0);

    state.test_advance_actor();
    state.test_play_actor_turn();
    state.test_advance_actor();
    state.test_play_actor_turn();

    assert_eq!(state.p1.deck.slots[1].card.id, 1_000_035);
}

#[test]
fn xing_yi_duan_is_consumed_before_last_two_slot_skip() {
    // 原版 BattleExecuter.cs:1748 起的 while(flag) 循环里，1751-1755 的
    // XingYi_Duan 跳槽排在 1796-1800 的空间灵田（基础 id 9000015）跳槽之前。
    // 两者落在同一格时，先消费的必须是 XingYi_Duan。
    let mut p1 = player(deck_with(vec![
        original_card(9_000_015),
        original_card(1_020_010),
    ]));
    p1.active_slot_count = 2;
    let mut state = ReplayState::test_from_fixture(&fixture(p1, player(deck_with(vec![]))));
    state.p1.astrology.star_chess_break = 1;

    state.test_play_actor_turn();

    let first_p1_card = state
        .test_events()
        .iter()
        .find(|event| event.kind == ReplayEventKind::CardCompleted && event.actor == PlayerSide::P1)
        .map(|event| (event.slot, event.card_id));
    assert_eq!(first_p1_card, Some((Some(1), Some(1_020_010))));
    assert_eq!(state.p1.astrology.star_chess_break, 0);
}

#[test]
fn dark_heart_mark_start_talent_grants_internal_injury_and_recovery() {
    let mut p1 = player(deck_with(vec![basic_attack()]));
    let mut p2 = player(deck_with(vec![basic_attack()]));
    p1.talents = vec![30_103];
    p2.talents = vec![10_150, 30_150];

    let state = ReplayState::test_from_fixture(&fixture(p1, p2));

    assert_eq!(state.p2.status.internal_injury, 8);
    assert_eq!(state.p2.status.recovery, 5);
    assert_eq!(state.p2.astrology.star_erosion, 0);
}

#[test]
fn dark_heart_mark_physique_counts_before_healthy_bones_samples_it() {
    // 原版 BattleCharacter.OnBattleStarted 是单个天赋循环（switch (current % 10000)）：
    // case 150（冥心烙印）的内伤经 415 疯魔架势钩子涨体魄，case 176（筋骨健壮）按
    // FloorToInt(当前体魄/otherParams[1]) 回血。20150 排在 30176 之前时，30176 必须采到
    // 20150 的 +2 体魄；排在之后时则采不到。oracle 锚点：pa_1eb91a7d
    //（天赋 [178,179,10144,20150,30176]，永久体魄 70：179 先 +1（70→71），20150
    // 再 +2（71→73），30176 采样 floor(73/6)=12；循环后置只采到 71/6=11，少 1 血）。
    let run = |talents: Vec<i64>| {
        let mut p1 = player(deck_with(vec![original_card(415)]));
        p1.character_id = Some(4_000_003);
        p1.talents = talents;
        p1.permanent_buff_temp_datas
            .insert("10023".to_string(), 70);
        p1.permanent_buff_temp_datas
            .insert("10024".to_string(), 100);
        ReplayState::test_from_fixture(&fixture(p1, player(deck_with(vec![basic_attack()]))))
    };

    let state = run(vec![179, 20_150, 30_176]);
    assert_eq!(state.p1.core.physique, 73);
    assert_eq!(state.p1.core.hp, 65);
    assert_eq!(state.p1.status.internal_injury, 2);
    assert_eq!(state.p1.status.recovery, 2);

    let state = run(vec![179, 30_176, 20_150]);
    assert_eq!(state.p1.core.physique, 73);
    assert_eq!(state.p1.core.hp, 64);
    assert_eq!(state.p1.status.internal_injury, 2);
    assert_eq!(state.p1.status.recovery, 2);
}

#[test]
fn spirit_turtle_footwork_anima_reward_respects_talent_204() {
    let mut state = ReplayState::test_from_fixture(&fixture(
        player(deck_with(vec![basic_attack()])),
        player(deck_with(vec![basic_attack()])),
    ));
    state.p1.identity.talents = vec![204].into();
    state.p1.turn.spirit_turtle_footwork = 1;
    let max_hp_before = state.p1.core.max_hp;
    let hp_before = state.p1.core.hp;

    state.modify_actor_hp(PlayerSide::P1, -1, false, false);

    assert_eq!(state.p1.core.anima, 0);
    assert_eq!(state.p1.core.physique, 1);
    assert_eq!(state.p1.core.max_hp, max_hp_before + 1);
    assert_eq!(state.p1.core.hp, hp_before - 1);
    assert_eq!(state.p1.turn.agility, 1);
}

#[test]
fn gain_anima_pure_fan_qu_204_converts_to_physique() {
    let mut state = ReplayState::test_from_fixture(&fixture(
        player(deck_with(vec![basic_attack()])),
        player(deck_with(vec![basic_attack()])),
    ));
    state.p1.identity.talents = vec![204].into();
    let physique_before = state.p1.core.physique;

    state.gain_anima(PlayerSide::P1, 3);

    assert_eq!(state.p1.core.anima, 0, "凡躯把加灵转体魄，灵气不涨");
    assert_eq!(state.p1.core.physique, physique_before + 3);
}

#[test]
fn gain_anima_de_qi_208_stops_fan_qu_conversion() {
    let mut state = ReplayState::test_from_fixture(&fixture(
        player(deck_with(vec![basic_attack()])),
        player(deck_with(vec![basic_attack()])),
    ));
    state.p1.identity.talents = vec![204, 208].into();
    let physique_before = state.p1.core.physique;

    state.gain_anima(PlayerSide::P1, 3);

    assert_eq!(state.p1.core.anima, 3, "得炁后加灵正常进灵气池");
    assert_eq!(state.p1.core.physique, physique_before, "得炁后不再转体魄");
}

#[test]
fn gain_anima_resonance_137_stops_fan_qu_conversion() {
    let mut state = ReplayState::test_from_fixture(&fixture(
        player(deck_with(vec![basic_attack()])),
        player(deck_with(vec![basic_attack()])),
    ));
    state.p1.identity.talents = vec![204].into();
    state.p1.identity.talent_resonance_id = Some(137);
    let physique_before = state.p1.core.physique;

    state.gain_anima(PlayerSide::P1, 3);

    assert_eq!(state.p1.core.anima, 3, "共鸣137 关闭凡躯转换，灵气正常");
    assert_eq!(state.p1.core.physique, physique_before);
}

#[test]
fn peiyuandan_2010002_applies_printed_anima_and_defense() {
    // The printed gain is independent of any selected enchantment.
    let card = original_card(2_010_002);
    let mut state = ReplayState::test_from_fixture(&fixture(
        player(deck_with(vec![card])),
        player(deck_with(vec![basic_attack()])),
    ));
    let anima_before = state.p1.core.anima;
    let defense_before = state.p1.core.defense;
    state.test_execute_one_card(PlayerSide::P1);
    assert_eq!(state.p1.core.anima, anima_before + 3);
    assert_eq!(state.p1.core.defense, defense_before + 5);

    let mut p2 = player(deck_with(vec![original_card(2_010_002)]));
    p2.talents = vec![266, 267, 268, 269];
    p2.xian_mo_strategies = vec![30005, 21001, 18001];
    p2.xian_mo_temp_datas.insert("18001".to_string(), 3);
    p2.xian_mo_temp_datas.insert("21001".to_string(), 0);
    p2.xian_mo_temp_datas.insert("30005".to_string(), 3);
    let mut state = ReplayState::test_from_fixture(&fixture(
        player(deck_with(vec![basic_attack()])),
        p2,
    ));
    let anima_before = state.p2.core.anima;
    let defense_before = state.p2.core.defense;
    state.test_execute_one_card(PlayerSide::P2);
    assert_eq!(state.p2.core.anima, anima_before + 3);
    assert_eq!(state.p2.core.defense, defense_before + 5);
}

#[test]
fn xian_mo_30005_enchants_visible_lianqi_consumables() {
    let mut p = player(deck_with(vec![original_card(2_010_002)]));
    p.xian_mo_strategies = vec![30005];
    p.xian_mo_temp_arr_datas.insert("30005".into(), vec![1]);
    for (round, grid, gain) in [(9, 0, 3), (10, 1, 3), (10, 0, 7)] {
        p.xian_mo_temp_datas.insert("30005".into(), grid);
        let mut state = ReplayState::test_from_fixture(&fixture(
            p.clone(),
            player(deck_with(vec![basic_attack()])),
        ));
        state.battle_round = Some(round);
        let before = state.p1.core.anima;
        state.test_execute_one_card(PlayerSide::P1);
        assert_eq!(state.p1.core.anima - before, gain, "round={round} grid={grid}");
    }
    let mut state = ReplayState::test_from_fixture(&fixture(
        p,
        player(deck_with(vec![basic_attack()])),
    ));
    state.battle_round = Some(10);
    for (id, temporary) in [(99_000_208, false), (2_010_002, true)] {
        assert!(!state.apply_xian_mo_30005_on_play(PlayerSide::P1, &original_card(id), 0, temporary));
    }
}

#[test]
fn card_219_stance_defense_respects_cannot_gain_defense() {
    let card = original_card(219);
    let mut state = ReplayState::test_from_fixture(&fixture(
        player(deck_with(vec![card.clone()])),
        player(deck_with(vec![basic_attack()])),
    ));
    state.p1.core.physique = 100;
    state.p1.beng.quan_stance = 1;
    state.p1.dream_mirage.cannot_gain_defense = 1;

    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.core.defense, 0);
    assert_eq!(state.p1.beng.quan_stance, 0);
    assert_eq!(state.p1.beng.gun_stance, 1);
}

#[test]
fn painter_random_cards_empty_param_queue_is_no_op() {
    // 原版 GetNextParam()（BattleCharacter.cs:9316）空队列 catch 返回 -1：
    // 挥毫泼墨 `nextParam != -1` 不成立、落纸云烟 switch 无匹配，两张牌都无效果。
    let ink_run = evaluate_replay_fixture_fallible(&fixture(
        player(deck_with(vec![original_card(6_000_007)])),
        player(deck_with(vec![basic_attack()])),
    ))
    .expect("挥毫泼墨 empty param queue");
    assert_eq!(ink_run.p2.internal_injury, 0);
    assert_eq!(ink_run.p2.external_injury, 0);

    let mut explicit_ink = fixture(
        player(deck_with(vec![original_card(6_000_007)])),
        player(deck_with(vec![basic_attack()])),
    );
    explicit_ink.decision_tape = vec![105];
    let explicit_ink_run =
        evaluate_replay_fixture_fallible(&explicit_ink).expect("explicit debuff id");
    assert_eq!(explicit_ink_run.p2.external_injury, 2);

    let mut no_roll_ink = fixture(
        player(deck_with(vec![original_card(6_000_007)])),
        player(deck_with(vec![basic_attack()])),
    );
    no_roll_ink.decision_tape = vec![-1];
    let no_roll_ink_run = evaluate_replay_fixture_fallible(&no_roll_ink).expect("-1 debuff no-op");
    assert_eq!(no_roll_ink_run.p2.internal_injury, 0);
    assert_eq!(no_roll_ink_run.p2.external_injury, 0);

    let smoke_run = evaluate_replay_fixture_fallible(&fixture(
        player(deck_with(vec![original_card(6_000_014)])),
        player(deck_with(vec![basic_attack()])),
    ))
    .expect("落纸云烟 empty param queue");
    assert_eq!(smoke_run.p1.defense, 0);
    assert_eq!(smoke_run.p1.guard, 0);

    let mut guard_smoke = fixture(
        player(deck_with(vec![original_card(6_000_014)])),
        player(deck_with(vec![basic_attack()])),
    );
    guard_smoke.decision_tape = vec![2];
    let guard_smoke_run =
        evaluate_replay_fixture_fallible(&guard_smoke).expect("explicit smoke branch");
    assert_eq!(guard_smoke_run.p1.guard, 1);

    let mut no_roll_smoke = fixture(
        player(deck_with(vec![original_card(6_000_014)])),
        player(deck_with(vec![basic_attack()])),
    );
    no_roll_smoke.decision_tape = vec![-1];
    let no_roll_smoke_run =
        evaluate_replay_fixture_fallible(&no_roll_smoke).expect("-1 smoke no-op");
    assert_eq!(no_roll_smoke_run.p1.defense, 0);
    assert_eq!(no_roll_smoke_run.p1.guard, 0);
    assert_eq!(no_roll_smoke_run.p1.hp, 50);
}

#[test]
fn card_6000007_records_unknown_buff_id_in_extra_buffs() {
    let card = original_card(6_000_007);
    let mut b = fixture(
        player(deck_with(vec![card.clone(), card.clone()])),
        player(deck_with(vec![basic_attack()])),
    );
    b.decision_tape = vec![21, 21];
    let mut state = ReplayState::<true>::test_from_fixture(&b);
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    assert_eq!(
        state.detailed_side_state(PlayerSide::P2).machine_buffs.get(&21),
        Some(&2)
    );
    assert_eq!(state.negative_status_stack_count(PlayerSide::P2), 0);
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    assert_eq!(
        state.detailed_side_state(PlayerSide::P2).machine_buffs.get(&21),
        Some(&4)
    );
    assert_eq!(state.negative_status_stack_count(PlayerSide::P2), 0);
}

#[test]
fn carry_weight_forward_counts_entangle_after_star_erosion() {
    let mut card = custom_card(10_010_031, 10_000_031, "荷重前行");
    card.defense = Some(11);
    card.physique = Some(3);
    card.other_params = vec![3, 1].into();
    let mut state = ReplayState::test_from_fixture(&fixture(
        player(deck_with(vec![basic_attack()])),
        player(deck_with(vec![basic_attack()])),
    ));
    state.p1.core.defense = 4;
    state.p1.core.physique = 54;
    state.p1.core.max_hp = 135;
    state.p1.core.physique_limit = 50;
    state.p1.status.flaw = 2;
    state.p1.astrology.star_erosion = 1;

    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.status.entangle, 4);
    assert_eq!(state.p1.astrology.star_erosion, 0);
    assert_eq!(state.p1.core.defense, 21);
}

#[test]
fn myriad_mystic_palm_converts_tape_selected_negative_statuses() {
    // 万玄破魔掌 Card_82.cs：每有 otherParams[0] 体魄读 1 个战斗参数
    // （GetNextParam），参数为要移除的负面状态 id，取尽（-1）提前结束，
    // 每消耗 1 个参数计 1 加攻。参数必须来自回放带，不带启发式兜底。
    // oracle 锚点：hf-32308000 pa_a459f081 cp25（turn14
    // 已耗尽带内 [100,103,100,103]，turn26 再出时队列空 → 0 转化）。
    let mut card = custom_card(82, 82, "万玄破魔掌");
    card.attack = Some(1);
    card.attack_count = Some(1);
    card.other_params = vec![20].into();
    let mut state = ReplayState::test_from_fixture(&fixture(
        player(deck_with(vec![basic_attack()])),
        player(deck_with(vec![basic_attack()])),
    ));
    state.p1.core.physique = 60;
    state.p1.status.flaw = 2;
    state.p1.status.entangle = 1;
    state.decision_tape.extend([102, 104]);

    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.status.flaw, 1);
    assert_eq!(state.p1.status.entangle, 0);
    assert_eq!(state.p1.core.attack_bonus, 2);
    assert_eq!(state.p2.core.hp, 47);

    state.decision_tape.clear();
    state.p1.core.attack_bonus = 0;
    state.p1.core.physique = 60;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    assert_eq!(state.p1.status.flaw, 1);
    assert_eq!(state.p1.core.attack_bonus, 0);
    assert_eq!(state.p2.core.hp, 46);
}

#[test]
fn thousand_weight_fall_does_not_inherit_beng_quan_chan() {
    let card = original_card(10_000_009);
    let mut state = ReplayState::test_from_fixture(&fixture(
        player(deck_with(vec![basic_attack()])),
        player(deck_with(vec![basic_attack()])),
    ));
    state.p1.beng.beng_quan_chan = 1;

    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.beng.beng_quan_chan, 1);
    assert_eq!(state.p2.status.external_injury, 0);
}

#[test]
fn extreme_windward_palm_uses_physique_after_card_gain_for_attack_bonus() {
    let palm = original_card(10_010_099);
    let mut p1 = player(deck_with(vec![palm.clone()]));
    p1.permanent_buff_temp_datas
        .insert(super::support::permanent_physique_key().to_string(), 14);
    let mut state =
        ReplayState::test_from_fixture(&fixture(p1, player(deck_with(vec![basic_attack()]))));

    state.test_apply_card_effect(PlayerSide::P1, &palm, 0);

    assert_eq!(state.p1.core.physique, 17);
    assert_eq!(state.p2.core.hp, 38);
}

#[test]
fn mirage_flying_fang_sword_restores_consumed_sword_intent_plus_extra() {
    let mirage_fang = original_card(263);
    let mut p1 = player(deck_with(vec![mirage_fang]));
    p1.initial_anima = 1;
    let mut state =
        ReplayState::test_from_fixture(&fixture(p1, player(deck_with(vec![basic_attack()]))));
    state.p1.sword.sword_intent = 3;

    state.test_execute_one_card(PlayerSide::P1);

    assert_eq!(state.p2.core.hp, 43);
    assert_eq!(state.p1.sword.sword_intent, 4);
    assert_eq!(state.active_effect_pending_sword_intent(), 0);
}

#[test]
fn real_beng_quan_inherits_beng_quan_chan() {
    let card = original_card(10_000_013);
    let mut state = ReplayState::test_from_fixture(&fixture(
        player(deck_with(vec![basic_attack()])),
        player(deck_with(vec![basic_attack()])),
    ));
    state.p1.beng.beng_quan_chan = 1;

    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.beng.beng_quan_chan, 0);
    assert_eq!(state.p2.status.external_injury, 1);
}

#[test]
fn inherited_beng_quan_chan_is_prevented_by_exorcism() {
    let card = original_card(10_000_013);
    let mut state = ReplayState::test_from_fixture(&fixture(
        player(deck_with(vec![basic_attack()])),
        player(deck_with(vec![basic_attack()])),
    ));
    state.p1.beng.beng_quan_chan = 2;
    state.p2.fate.exorcism = 2;

    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.beng.beng_quan_chan, 0);
    assert_eq!(state.p2.fate.exorcism, 0);
    assert_eq!(state.p2.status.external_injury, 0);
}
