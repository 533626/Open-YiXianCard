// ActualDamage(302) 持久计数语义契约测试。
//
// 原版语义（pa_5b7e5aad 玫刺回血 mismatch 根因，报告
// DIAG_20260809_8aff_meici_heal.md §2/§3）：
// - 302 是攻击者身上跨卡、跨回合持久累计的计数：凡走 ApplyDamage 的
//   Attack 型实际伤害都累加（BattleCharacter.cs:10858-10861），包括无
//   invocation 帧的回合末攻击（fate 137 凝水化刃，flow.rs 水势钩子）。
// - 只有该攻击者自己出牌完成时（OnAfterExecuted，CardActionBase.cs:
//   4743-4745）才把 302 转入 644(JiLuZongJiShangZhi) 并清零 302/303。
// - OnBeforeExecuted 末尾（CardActionBase.cs:3221-3222）先清零 302/303（不转 644），
//   回合末攻击等残留不会被下一张牌读到；玫刺(7000027) 等家族卡在自身攻击后读 302，
//   读到的是本卡（执行前钩子之后）累计的实际伤害。
// 引擎以 turn 级 actual_damage_carry / wounded_count_carry /
// ji_lu_zong_ji_shang_zhi 表达，每次 effect invocation 完成时 flush。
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
    super::test_support::make_player(cards, 5, 30, Some(0), 8, Some(6))
}

fn fixture(p1_cards: Vec<CardDefinition>, p2_cards: Vec<CardDefinition>) -> BattleFixture {
    super::test_support::make_fixture(player(p1_cards), player(p2_cards), PlayerSide::P1, 1, 0, 4)
}

fn activate(state: &mut ReplayState, element: Element) {
    state.p1.elements.activated_elements.push(element);
}

#[test]
fn meici_no_residue_heals_own_damage_only() {
    let mut state = ReplayState::test_from_fixture(&fixture(
        deck_with(vec![original_card(7_000_027)]),
        deck_with(vec![basic_attack()]),
    ));
    activate(&mut state, Element::Wood);
    state.p1.core.hp = 20;
    let meici = original_card(7_000_027);
    state.test_apply_card_effect(PlayerSide::P1, &meici, 0);

    assert_eq!(state.p2.core.hp, 30 - 12);
    assert_eq!(state.p1.core.hp, 24);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 12);
    assert_eq!(state.p1.turn.actual_damage_carry, 0);
    assert_eq!(state.p1.turn.wounded_count_carry, 0);
}

#[test]
fn wounded_count_carry_accumulates_per_wounding_attack_and_flushes() {
    let mut state = ReplayState::test_from_fixture(&fixture(
        deck_with(vec![basic_attack()]),
        deck_with(vec![basic_attack()]),
    ));
    state.test_apply_card_effect(PlayerSide::P1, &basic_attack(), 0);
    assert_eq!(state.p1.turn.actual_damage_carry, 0);
    assert_eq!(state.p1.turn.wounded_count_carry, 0);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 3);

    state.p1.elements.water_blade_seal = 1;
    state.apply_attack(PlayerSide::P1, 4, usize::MAX);
    state.p1.elements.water_blade_seal = 0;
    assert_eq!(state.p1.turn.actual_damage_carry, 6);
    assert_eq!(state.p1.turn.wounded_count_carry, 1);
}


#[test]
fn fen_hua_yin_413_reads_carry_with_residue() {
    // 原版 Card_413.cs:96 减对方生命上限 302×otherParams[0]（残留 + 本卡）。
    let card = original_card(413);
    let mut state = ReplayState::test_from_fixture(&fixture(
        deck_with(vec![card.clone()]),
        deck_with(vec![basic_attack()]),
    ));
    activate(&mut state, Element::Fire);
    state.p1.turn.actual_damage_carry = 2;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p2.core.max_hp, 30 - 30);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 10);
    assert_eq!(state.p1.turn.actual_damage_carry, 0);
}

#[test]
fn mu_ling_zhan_373_reads_carry_with_residue() {
    // 原版 Card_373.cs:81-83 回血 302/otherParams[1]（残留 + 本卡）。
    let card = original_card(373);
    let mut state = ReplayState::test_from_fixture(&fixture(
        deck_with(vec![card.clone()]),
        deck_with(vec![basic_attack()]),
    ));
    activate(&mut state, Element::Wood);
    state.p1.core.hp = 20;
    state.p1.turn.actual_damage_carry = 2;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.core.hp, 24);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 12);
}

#[test]
fn tu_ling_zhan_375_reads_carry_with_residue() {
    // 原版 Card_375.cs:81-83 加防 302/otherParams[1]（残留 + 本卡）。
    let card = original_card(375);
    let mut state = ReplayState::test_from_fixture(&fixture(
        deck_with(vec![card.clone()]),
        deck_with(vec![basic_attack()]),
    ));
    activate(&mut state, Element::Earth);
    state.p1.turn.actual_damage_carry = 2;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.core.defense, 4);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 12);
}

#[test]
fn jin_ling_zhan_376_reads_carry_with_residue() {
    // 原版 Card_376.cs:81-83 加锋锐 302/otherParams[1]（残留 + 本卡）。
    let card = original_card(376);
    let mut state = ReplayState::test_from_fixture(&fixture(
        deck_with(vec![card.clone()]),
        deck_with(vec![basic_attack()]),
    ));
    activate(&mut state, Element::Metal);
    state.p1.turn.actual_damage_carry = 2;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.sword.sharpness, 3);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 12);
}

#[test]
fn shui_ling_zhan_377_reads_carry_with_residue() {
    // 原版 Card_377.cs:81-83 加水势 302/otherParams[1]（残留 + 本卡）。
    let card = original_card(377);
    let mut state = ReplayState::test_from_fixture(&fixture(
        deck_with(vec![card.clone()]),
        deck_with(vec![basic_attack()]),
    ));
    activate(&mut state, Element::Water);
    state.p1.turn.actual_damage_carry = 5;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.elements.water_momentum, 3);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 15);
}

#[test]
fn jin_ling_feng_mang_7000026_reads_carry_with_residue() {
    // 原版 Card_7000026.cs:62-64 锋锐 +302/2（残留 + 本卡）。
    let card = original_card(7_000_026);
    let mut state = ReplayState::test_from_fixture(&fixture(
        deck_with(vec![card.clone()]),
        deck_with(vec![basic_attack()]),
    ));
    activate(&mut state, Element::Metal);
    state.p1.turn.actual_damage_carry = 2;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.sword.sharpness, 4);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 8);
}

#[test]
fn huo_ling_zhuo_xin_7000039_reads_carry_with_residue() {
    // 原版 Card_7000039.cs:95-108 减对方生命上限 302×otherParams[0]
    //（残留 + 本卡），与 413 焚花印同构。
    let card = original_card(7_000_039);
    let mut state = ReplayState::test_from_fixture(&fixture(
        deck_with(vec![card.clone()]),
        deck_with(vec![basic_attack()]),
    ));
    activate(&mut state, Element::Fire);
    state.p1.turn.actual_damage_carry = 2;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p2.core.max_hp, 30 - 20);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 10);
}

#[test]
fn dream_jin_ling_feng_mang_7030085_reads_carry_with_residue() {
    // 原版 Card_7000085.cs:63-71 水势 +302/otherParams[0]；7030085 为
    // 返虚/元婴 realm 4 版本，走 302 读取分支（realm > 3）。
    let card = original_card(7_030_085);
    assert_eq!(card.other_params, vec![3]);
    let mut state = ReplayState::test_from_fixture(&fixture(
        deck_with(vec![card.clone()]),
        deck_with(vec![basic_attack()]),
    ));
    state.p1.turn.actual_damage_carry = 4;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.elements.water_momentum, 3);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 10);
}

#[test]
fn dream_shui_ling_xiong_yong_7030103_reads_carry_with_residue() {
    // 原版 Card_7000103.cs:84-92 生命及上限 +302/otherParams[0]；7030103
    // 为 realm 4 版本，走 302 读取分支（realm >= 4）。
    let card = original_card(7_030_103);
    assert_eq!(card.other_params, vec![3]);
    let mut state = ReplayState::test_from_fixture(&fixture(
        deck_with(vec![card.clone()]),
        deck_with(vec![basic_attack()]),
    ));
    state.p1.core.hp = 20;
    state.p1.turn.actual_damage_carry = 4;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.core.max_hp, 33);
    assert_eq!(state.p1.core.hp, 23);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 9);
}

#[test]
fn di_sha_jian_1000030_reads_carry_with_residue() {
    // 原版 Card_1000030.cs 击伤且 302 > 0 时防御 + 完整 302（残留 + 本卡），
    // 不再用 invocation-local 差值 hack。
    let card = original_card(1_000_030);
    let mut state = ReplayState::test_from_fixture(&fixture(
        deck_with(vec![card.clone()]),
        deck_with(vec![basic_attack()]),
    ));
    state.p1.turn.actual_damage_carry = 2;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);

    assert_eq!(state.p1.core.defense, 10);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 10);
}


fn meici_state() -> ReplayState {
    ReplayState::test_from_fixture(&fixture(
        deck_with(vec![original_card(7_000_027)]),
        deck_with(vec![basic_attack()]),
    ))
}

#[test]
fn before_execute_clears_residue_without_ledger() {
    let mut state = meici_state();
    state.p1.turn.actual_damage_carry = 10;
    state.p1.turn.wounded_count_carry = 2;
    state.p1.turn.ji_lu_zong_ji_shang_zhi = 3;
    state.apply_before_execute_effect_hooks(PlayerSide::P1, &basic_attack(), 0, false);
    assert_eq!(state.p1.turn.actual_damage_carry, 0);
    assert_eq!(state.p1.turn.wounded_count_carry, 0);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 3);
}

#[test]
fn meici_heals_own_damage_only_when_residue_is_cleared() {
    let mut state = meici_state();
    state.p1.turn.actual_damage_carry = 10;
    state.p1.core.hp = 20;
    state.p2.core.defense = 9;
    activate(&mut state, Element::Wood);
    let meici = original_card(7_000_027);
    state.apply_before_execute_effect_hooks(PlayerSide::P1, &meici, 0, false);
    state.test_apply_card_effect(PlayerSide::P1, &meici, 0);
    assert_eq!(state.p2.core.hp, 30 - 3);
    assert_eq!(state.p1.core.hp, 21);
    assert_eq!(state.p1.turn.ji_lu_zong_ji_shang_zhi, 3);
    assert_eq!(state.p1.turn.actual_damage_carry, 0);
}
