// Build 24610558 新卡（synthetic oracle batch-027 转正）：403 云剑•猫影、
// 407 雷闪二度、422 紫芒星爆、7000108 极•金灵阵。
//
// 证据链：四卡在 HF 最新 shard 32219000 与 yiwen 批次 0 出现，由
// synthetic-original-oracle（batch-027，客户端真实执行，forward/reverse 全
// passed，14 case 全 stable）提供 witness；源码证据见
// battle-evaluator/oracle/synthetic-batch-027-build-24610558-new-cards.ts
// （private）与 build-24610558 反编译：
//   Card_422.cs（星力+otherParams[0]、ZiMangXingBao+1）、
//   Card_403.cs（生命及上限+otherParams[0]、YunJianMaoYing+otherParams[1]）、
//   Card_407.cs（卦象+guaXiang、LeiShanErDu+1）、
//   Card_7000108.cs（JiHuoJinLing+1、JinLingZhen+otherParams[0]），
// 以及共享结算 hook（BattleCharacter.cs:8811-8816/:9332-9337、
// CardActionBase.cs:1506-1519/:4413-4427/:5127-5142/:2741-2743）。
//
// 422 同时是 capability hexagramLossDoesNotSpendCard422StarPower 的
// reverify 关键：三处共享结算触发点（CheckAnima 星力代替、星力流失→加攻、
// 卦象消耗先扣星力）从 HasCardInDeck(422) 改写为 HasBuff(ZiMangXingBao)
// （BUILD_24589371_RULE_DELTA §2，§3-b）。本文件测试全部锚定 batch-027
// 各 pair 的 witness 数值。
//
// 注：test_execute_one_card 返回「本牌是否触发再次行动」而非「是否出牌」；
// 出牌结果一律以状态断言。

use super::tests::test_card;
use super::*;
use crate::fixture::{BattleFixture, FixtureExpected, FixturePlayer, FixturePlayers};
use crate::model::{CardDefinition, PlayerSide, DECK_SIZE};

fn original_card(id: i64) -> CardDefinition {
    original_config::original_card_definition(id)
        .unwrap_or_else(|| panic!("missing original card {id}"))
}

fn basic_attack() -> CardDefinition {
    let mut attack = test_card(0, 0, "普通攻击");
    attack.attack = Some(3);
    attack
}

fn deck(ids: &[i64]) -> Vec<CardDefinition> {
    super::test_support::resize_deck(
        ids.iter().map(|id| original_card(*id)).collect(),
        basic_attack(),
    )
}

fn player(cards: Vec<CardDefinition>, active_slot_count: usize) -> FixturePlayer {
    FixturePlayer {
        level: 5,
        base_max_hp: 30,
        extra_max_hp: None,
        battle_start_hp: None,
        character_id: Some(1_000_001),
        talents: Vec::new(),
        fate_strategies: Vec::new(),
        fate_strategy_temp_datas: Default::default(),
        xian_mo_strategies: Vec::new(),
        xian_mo_temp_datas: Default::default(),
        xian_mo_temp_arr_datas: Default::default(),
        active_slot_count,
        initial_defense: 0,
        initial_anima: 0,
        initial_guard: 0,
        initial_momentum: 0,
        initial_momentum_limit: None,
        initial_agility: 0,
        initial_battle_buffs: Default::default(),
        permanent_buff_temp_datas: Default::default(),
        current_permanent_buff_temp_datas: None,
        current_talent_temp_datas: None,
        talent_resonance_id: None,
        used_ke_yin_cards: Vec::new(),
        is_mirror: false,
        resonance_talent_flags: Default::default(),
        talent_temp_datas: Default::default(),
        talent_card_params: Default::default(),
        last_round_used_card_base_ids: Vec::new(),
        last_round_life: None,
        last_round_exp: 0,
        hand_cards: Vec::new(),
        cards,
    }
}

fn fixture(p1_ids: &[i64], p1_active: usize, decisions: Vec<i64>) -> BattleFixture {
    BattleFixture {
        schema_version: 1,
        source: None,
        first_player_side: PlayerSide::P1,
        decision_tape: decisions,
        random_fallback_tape: Vec::new(),
        expected: FixtureExpected {
            winner_side: PlayerSide::P1,
            actor_turn_count: 1,
            hp_delta_p1_minus_p2: 0,
            final_hp: None,
            final_life: None,
            life_damage: None,
        },
        max_actor_turns: Some(1),
        historical_card_overrides: Vec::new(),
        catalog_cards: Vec::new(),
        players: FixturePlayers {
            p1: player(deck(p1_ids), p1_active),
            p2: player(vec![basic_attack(); DECK_SIZE], 1),
        },
    }
}

fn state(p1_ids: &[i64], p1_active: usize) -> ReplayState {
    ReplayState::test_from_fixture(&fixture(p1_ids, p1_active, Vec::new()))
}


#[test]
fn new_cards_403_407_422_7000108_configs_match_build_24610558() {
    let base = original_card(403);
    assert_eq!(base.other_params, vec![4, 4]);
    assert_eq!(base.card_type.as_ref().map(|t| t.value), Some(3));
    assert_eq!(original_card(10_403).other_params, vec![8, 6]);
    assert_eq!(original_card(20_403).other_params, vec![12, 8]);

    let base = original_card(407);
    assert_eq!(base.hexagram, Some(2));
    assert_eq!(base.anima, Some(-1));
    assert_eq!(original_card(10_407).hexagram, Some(4));
    assert_eq!(original_card(20_407).hexagram, Some(6));

    let base = original_card(422);
    assert_eq!(base.other_params, vec![2]);
    assert_eq!(base.card_type.as_ref().map(|t| t.value), Some(3));
    assert_eq!(original_card(10_422).other_params, vec![3]);
    assert_eq!(original_card(20_422).other_params, vec![4]);

    let base = original_card(7_000_108);
    assert_eq!(base.other_params, vec![1]);
    assert_eq!(base.action_again, Some(true));
    assert_eq!(base.card_type.as_ref().map(|t| t.value), Some(3));
    assert_eq!(original_card(7_010_108).other_params, vec![2]);
    assert_eq!(original_card(7_020_108).other_params, vec![3]);
    assert_eq!(original_card(7_010_108).action_again, Some(true));
    assert_eq!(original_card(7_020_108).action_again, Some(true));
}


#[test]
fn cloud_sword_cat_shadow_granted_buff_attacks_after_each_cloud_sword() {
    let mut treatment = state(&[403, 8], 2);
    treatment.test_execute_one_card(PlayerSide::P1);
    treatment.test_execute_one_card(PlayerSide::P1);
    assert_eq!(treatment.p1.core.hp, 34);
    assert_eq!(treatment.p1.core.max_hp, 34);
    assert_eq!(treatment.p1.sword.yun_jian_mao_ying, 4);
    assert_eq!(treatment.p2.core.hp, 30 - 16);

    let mut control = state(&[0, 8], 2);
    control.test_execute_one_card(PlayerSide::P1);
    control.test_execute_one_card(PlayerSide::P1);
    assert_eq!(control.p1.core.hp, 30);
    assert_eq!(control.p1.core.max_hp, 30);
    assert_eq!(control.p1.sword.yun_jian_mao_ying, 0);
    assert_eq!(control.p2.core.hp, 30 - 11);
}

#[test]
fn cat_shadow_attack_triggers_heaven_cycle_formation_on_a_non_attacking_card() {
    // pa_52f9b21e, checkpoint 17: tier-two 猫影
    // attacks for 6, then 周天剑阵 consumes one stack and attacks for 5.
    let mut replay = state(&[8_010_008, 10_403], 2);
    replay.test_execute_one_card(PlayerSide::P1);
    assert_eq!(replay.p1.formations.heaven_cycle_sword_formation, 3);
    assert_eq!(replay.p2.core.hp, 30);

    replay.test_execute_one_card(PlayerSide::P1);
    assert_eq!(replay.p1.sword.yun_jian_mao_ying, 6);
    assert_eq!(replay.p1.formations.heaven_cycle_sword_formation, 2);
    assert_eq!(replay.p2.core.hp, 19);
}


#[test]
fn thunder_twice_makes_thunder_card_execute_effect_twice() {
    let mut treatment = state(&[15, 407, 4_000_071], 3);
    treatment.test_execute_one_card(PlayerSide::P1);
    treatment.test_execute_one_card(PlayerSide::P1);
    treatment.test_execute_one_card(PlayerSide::P1);
    assert_eq!(treatment.p1.astrology.hexagram, 2);
    assert_eq!(treatment.p1.core.anima, 0);
    assert_eq!(treatment.p1.astrology.lei_shan_er_du, 0);
    assert_eq!(treatment.p2.core.hp, 30 - (6 + 18));

    let mut control = state(&[15, 0, 4_000_071], 3);
    control.test_execute_one_card(PlayerSide::P1);
    control.test_execute_one_card(PlayerSide::P1);
    control.test_execute_one_card(PlayerSide::P1);
    assert_eq!(control.p1.astrology.hexagram, 0);
    assert_eq!(control.p1.core.anima, 1);
    assert_eq!(control.p1.astrology.lei_shan_er_du, 0);
    assert_eq!(control.p2.core.hp, 30 - 16);
}


#[test]
fn star_power_pays_anima_shortage_for_card_72() {
    let mut treatment = state(&[422, 72], 2);
    treatment.test_execute_one_card(PlayerSide::P1);
    treatment.test_execute_one_card(PlayerSide::P1);
    eprintln!("DBG p1 hp={} maxHp={} star={} ab={} anima={} neiShang={} sharp={} swordIntent={} p2hp={} p2def={}",
        treatment.p1.core.hp, treatment.p1.core.max_hp, treatment.p1.astrology.star_power,
        treatment.p1.core.attack_bonus, treatment.p1.core.anima, treatment.p1.status.internal_injury,
        treatment.p1.sword.sharpness, treatment.p1.sword.sword_intent, treatment.p2.core.hp, treatment.p2.core.defense);
    assert_eq!(treatment.p1.astrology.star_power, 1);
    assert_eq!(treatment.p1.core.attack_bonus, 1);
    assert_eq!(treatment.p1.astrology.zi_mang_xing_bao, 1);
    assert_eq!(treatment.p1.core.anima, 0);
    assert_eq!(treatment.p2.core.hp, 30 - 14);
    assert_eq!(treatment.p1.status.internal_injury, 1);

    let mut control = state(&[0, 72], 2);
    control.test_execute_one_card(PlayerSide::P1);
    control.test_execute_one_card(PlayerSide::P1);
    assert_eq!(control.p1.astrology.star_power, 0);
    assert_eq!(control.p1.core.attack_bonus, 0);
    assert_eq!(control.p1.core.anima, 1);
    assert_eq!(control.p2.core.hp, 30 - 3);
    control.test_execute_one_card(PlayerSide::P1);
    assert_eq!(control.p2.core.hp, 30 - 3 - 13);
}


#[test]
fn star_power_loss_grants_attack_bonus_only_with_zi_mang_xing_bao() {
    // batch-027 pair 4（star-power-loss-grants-attack-bonus）：预置
    // ZiMangXingBao 1 层 + 星力 2 → 72 灵气不足星力代替 → 星力 2→1、
    // 加攻+1。control 无 773 → 72 打不出。加攻转换取实际（clamp 后）流失值
    // （BattleCharacter.cs:8615-8617 delta 同步为实际值后 :8811-8816 转换）。
    let mut treatment = state(&[72], 1);
    treatment.p1.astrology.zi_mang_xing_bao = 1;
    treatment.p1.astrology.star_power = 2;
    treatment.test_execute_one_card(PlayerSide::P1);
    assert_eq!(treatment.p1.astrology.star_power, 1);
    assert_eq!(treatment.p1.core.attack_bonus, 1);
    assert_eq!(treatment.p2.core.hp, 30 - 14);

    let mut control = state(&[0], 1);
    control.p1.astrology.star_power = 2;
    control.test_execute_one_card(PlayerSide::P1);
    assert_eq!(control.p1.astrology.star_power, 2);
    assert_eq!(control.p1.core.attack_bonus, 0);
}

#[test]
fn star_power_loss_conversion_uses_clamped_actual_delta() {
    let mut treatment = state(&[], 1);
    treatment.p1.astrology.zi_mang_xing_bao = 1;
    treatment.p1.astrology.star_power = 2;
    assert_eq!(treatment.modify_star_power(PlayerSide::P1, -5), -2);
    assert_eq!(treatment.p1.astrology.star_power, 0);
    assert_eq!(treatment.p1.core.attack_bonus, 2);
}


#[test]
fn hexagram_consumption_drains_star_power_first() {
    // batch-027 pair 5（hexagram-consumption-drains-star-power）：
    // 24589371/24610558 的 GetNextRandomValue（BC :9332-9337）中星力消耗
    // 与卦象消耗是两条独立 if（星力先扣、卦象照扣）。build 24646245 起
    // 星力分支改为 else-if 互斥（当前反编译证据），星力命中后不再扣卦象。
    // oracle 锚点：hf-32308000 pa_fe5e36fb cp9（五雷轰顶
    // 5 次随机持 773+星力 8 → 星力 8→2、卦象保持 1）。此处按当前 build
    // 改写：treatment [422, 4040073]：422 → 星力 2（24705509 起）、773+1；
    // 4040073 化神档 GetNextRandomValue（decisionTape [0]）→ 星力 2→1
    // （加攻+1）、卦象 2→2 不动。control 无 773 → 星力不动、卦象 2→1、无加攻。
    let mut treatment = ReplayState::test_from_fixture(&fixture(&[422, 4_040_073], 2, vec![0]));
    treatment.p1.astrology.hexagram = 2;
    treatment.p1.astrology.star_power = 1;
    treatment.test_execute_one_card(PlayerSide::P1);
    treatment.test_execute_one_card(PlayerSide::P1);
    assert_eq!(treatment.p1.astrology.star_power, 2);
    assert_eq!(treatment.p1.core.attack_bonus, 1);
    assert_eq!(treatment.p1.astrology.hexagram, 2);
    assert_eq!(treatment.p2.core.hp, 30 - 21);

    let mut control = ReplayState::test_from_fixture(&fixture(&[0, 4_040_073], 2, vec![0]));
    control.p1.astrology.hexagram = 2;
    control.p1.astrology.star_power = 1;
    control.test_execute_one_card(PlayerSide::P1);
    control.test_execute_one_card(PlayerSide::P1);
    assert_eq!(control.p1.astrology.star_power, 1);
    assert_eq!(control.p1.core.attack_bonus, 0);
    assert_eq!(control.p1.astrology.hexagram, 1);
    assert_eq!(control.p2.core.hp, 30 - 23);
}


#[test]
fn hexagram_loss_does_not_overlap_star_power_spend() {
    let mut treatment = ReplayState::test_from_fixture(&fixture(&[422, 4_040_073], 2, vec![0]));
    treatment.p1.astrology.hexagram = 2;
    treatment.p1.astrology.star_power = 2;
    treatment.test_execute_one_card(PlayerSide::P1);
    treatment.test_execute_one_card(PlayerSide::P1);
    assert_eq!(treatment.p1.astrology.star_power, 3);
    assert_eq!(treatment.p1.core.attack_bonus, 1);
    assert_eq!(treatment.p1.astrology.hexagram, 2);

    let mut control = ReplayState::test_from_fixture(&fixture(&[0, 4_040_073], 2, vec![0]));
    control.p1.astrology.hexagram = 2;
    control.p1.astrology.star_power = 2;
    control.test_execute_one_card(PlayerSide::P1);
    control.test_execute_one_card(PlayerSide::P1);
    assert_eq!(control.p1.astrology.star_power, 2);
    assert_eq!(control.p1.core.attack_bonus, 0);
    assert_eq!(control.p1.astrology.hexagram, 1);
}


#[test]
fn extreme_metal_formation_grants_sharpness_on_jin_ling_card() {
    let mut treatment = state(&[7_000_108, 18], 2);
    let action_again = treatment.test_execute_one_card(PlayerSide::P1);
    assert!(action_again);
    treatment.test_execute_one_card(PlayerSide::P1);
    assert_eq!(treatment.p1.elements.activated_metal, 1);
    assert_eq!(treatment.p1.elements.metal_formation, 1);
    assert_eq!(treatment.p1.sword.sharpness, 1);
    assert_eq!(treatment.p1.turn.action_again_count, 1);
    assert_eq!(treatment.p2.core.hp, 30 - 6);

    let mut control = state(&[0, 18], 2);
    control.test_execute_one_card(PlayerSide::P1);
    control.test_execute_one_card(PlayerSide::P1);
    assert_eq!(control.p1.elements.activated_metal, 0);
    assert_eq!(control.p1.elements.metal_formation, 0);
    assert_eq!(control.p1.sword.sharpness, 0);
    assert_eq!(control.p2.core.hp, 30 - (3 + 5));
}
