//! Synthetic counterexamples only. No player data is needed to exercise either rule set.
use super::effect_invocation::TemporaryInvocationSpec;
use super::test_support::{
    basic_attack_card, default_fixture, make_player, original_card, resize_deck,
};
use super::ReplayState;
use crate::fixture::{BattleFixture, FixturePlayerView, FixtureSource};
use crate::model::PlayerSide::P1;

fn fixture(ranked: bool) -> BattleFixture {
    let player = || {
        make_player(
            resize_deck(vec![], basic_attack_card()),
            5,
            100,
            None,
            8,
            None,
        )
    };
    let mut battle = default_fixture(player(), player());
    battle.source = Some(FixtureSource {
        game_mode: Some(3),
        round: Some(14),
        ranked_server_rules: ranked,
        ..Default::default()
    });
    battle
}

#[test]
fn seven_wounds_samples_injury_between_hits() {
    let cast = |ranked| {
        let mut state = ReplayState::test_from_fixture(&fixture(ranked));
        state.p1.status.leaf_pluck_flying_leaf = 3;
        state.test_apply_card_effect(P1, &original_card(469), 0);
        assert_eq!(state.p2.status.internal_injury, 6);
        state.p2.core.hp
    };
    assert_eq!(cast(false) - cast(true), 3);
}

#[test]
fn chain_copy_preserves_the_outer_first_use_for_pursuit_only_once() {
    for (ranked, expected) in [(false, 0), (true, 1)] {
        let mut battle = fixture(ranked);
        let player = &mut battle.players.p1;
        player.cards[0] = original_card(1_000_051);
        player.cards[1] = original_card(1_000_064);
        player.cards[2] = original_card(1_000_064);
        player.xian_mo_strategies = vec![13006];
        player.xian_mo_temp_datas.insert("13006".into(), 2);
        let mut state = ReplayState::test_from_fixture(&battle);
        state.p1.deck.queue = vec![2];
        state.test_execute_one_card(P1);
        assert_eq!(state.p1.fate.xian_mo_13006_triggered, expected);
        assert!(state.p1.deck.slots[2].used);
        assert!(!state.p1.deck.slots[1].used);
        assert!(!state.p1.deck.slots[0].used);
    }
}

#[test]
fn card_262_preserves_outer_first_use_for_pursuit_only_on_ranked_server() {
    for (ranked, expected) in [(false, 0), (true, 1)] {
        let mut battle = fixture(ranked);
        battle.decision_tape = vec![1_000_063];
        let player = &mut battle.players.p1;
        player.cards[0] = original_card(262);
        player.xian_mo_strategies = vec![13006];
        player.xian_mo_temp_datas.insert("13006".into(), 0);
        let mut state = ReplayState::test_from_fixture(&battle);
        state.p1.deck.queue = vec![0];
        state.test_execute_one_card(P1);
        assert_eq!(state.p1.fate.xian_mo_13006_triggered, expected);
        assert!(state.p1.deck.slots[0].used);
    }
}

#[test]
fn strategy_7149_uses_live_physique_only_for_ranked_non_mirrors() {
    for (ranked, mirror, gain) in [(false, false, 2), (true, false, 3), (true, true, 2)] {
        let mut battle = fixture(ranked);
        let mut state = ReplayState::test_from_fixture(&battle);
        let player = &mut battle.players.p1;
        player.is_mirror = mirror;
        player.xian_mo_strategies = vec![7149];
        player.permanent_buff_temp_datas.insert("10023".into(), 74);
        state.p1.core.physique = 77;
        let before = state.p1.core.anima;
        state.apply_verified_xian_mo_battle_start_effects(P1, &FixturePlayerView::from(&*player));
        assert_eq!(state.p1.core.anima - before, gain);
    }
}

#[test]
fn strategy_31001_requires_an_equipped_match_even_inside_nested_copies() {
    for (ranked, equipped, matches) in [
        (false, false, true),
        (true, false, false),
        (true, true, true),
    ] {
        let mut battle = fixture(ranked);
        battle.players.p1.xian_mo_strategies = vec![31001];
        battle.players.p1.cards[0] = original_card(10_341);
        if equipped {
            battle.players.p1.cards[1] = original_card(1_010_051);
        }
        let mut state = ReplayState::test_from_fixture(&battle);
        let sword = original_card(1_000_051);
        let spec = TemporaryInvocationSpec::physical(0);
        state
            .with_temporary_effect_invocation(P1, &sword, spec, |state, _| {
                assert_eq!(state.xian_mo_31001_is_frenzy_sword(P1, &sword), matches);
                state
                    .with_temporary_effect_invocation(P1, &sword, spec, |state, _| {
                        assert_eq!(state.xian_mo_31001_is_frenzy_sword(P1, &sword), matches);
                    })
                    .unwrap();
            })
            .unwrap();
        assert_eq!(state.p1.deck.slots[0].card.id, 10_341);
    }
}

#[test]
fn borrowed_stance_switch_finishes_post_attack_cleanup() {
    for (ranked, remaining) in [(false, 2), (true, 0)] {
        let mut battle = fixture(ranked);
        battle.players.p1.character_id = Some(4_000_003);
        battle.players.p1.xian_mo_strategies = vec![27023];
        battle.players.p1.cards[0] = original_card(222);
        let mut state = ReplayState::test_from_fixture(&battle);
        state.p1.beng.quan_stance = 0;
        state.p1.beng.gun_stance = 1;
        state.p1.beng.beng_tian_step = 1;
        state.p1.beng.beng_quan_chuo = 2;
        state.test_execute_one_card(P1);
        assert_eq!(state.p1.beng.quan_stance, 1);
        assert_eq!(state.p1.beng.beng_quan_chuo, remaining);
        assert_eq!(state.p1.beng.consumed_beng_quan_chuo, remaining);
    }
}

#[test]
fn strategy_30014_consumes_echo_buff_in_both_modes() {
    for (ranked, round, grid, echo_stacks, echo) in [
        (false, 8, 0, 1, true),
        (true, 7, 0, 1, false),
        (true, 8, 1, 1, false),
        (true, 8, 0, 0, false),
        (true, 8, 0, 1, true),
    ] {
        let mut battle = fixture(ranked);
        battle.players.p1.cards[0] = original_card(10_023);
        battle.players.p1.initial_anima = 2;
        battle.players.p1.xian_mo_strategies = vec![30014];
        battle
            .players
            .p1
            .xian_mo_temp_datas
            .insert("30014".into(), grid);
        let mut state = ReplayState::test_from_fixture(&battle);
        state.battle_round = Some(round);
        state.p1.astrology.star_power = 1;
        state.p1.formations.xian_mo_30014_echo = echo_stacks;
        let before = state.p1.core.hp;
        state.test_execute_one_card(P1);
        assert_eq!(before - state.p1.core.hp, if echo { 10 } else { 0 });
        assert_eq!(state.p1.astrology.star_power, if echo { 4 } else { 3 });
        assert_eq!(
            state.p1.formations.xian_mo_30014_echo,
            echo_stacks - i64::from(echo)
        );
    }
}

#[test]
fn card_4000063_checks_pre_roll_hexagram_only_for_ranked_server() {
    let cast = |ranked, xianmo_31014: bool, zm_stars: i64, hexagram: i64, anima: i64| {
        let mut battle = fixture(ranked);
        battle.source.as_mut().unwrap().round = Some(10);
        battle.decision_tape = vec![13, 13];
        battle.players.p1.cards[0] = original_card(4_010_063);
        battle.players.p1.initial_anima = anima;
        if xianmo_31014 {
            battle.players.p1.xian_mo_strategies = vec![31014];
        }
        let mut state = ReplayState::test_from_fixture(&battle);
        state.battle_round = Some(10);
        state.p1.astrology.hexagram = hexagram;
        if zm_stars > 0 {
            state.p1.astrology.zi_mang_xing_bao = 1;
            state.p1.astrology.star_power = zm_stars;
        }
        state.test_execute_one_card(P1);
        (
            state.p1.core.anima,
            state.p1.astrology.hexagram,
            state.p1.astrology.star_power,
        )
    };

    // Under 31014 with no hexagram: client (Build 27685464) refunds +1 anima per
    // hit via ConsumeGuaXiangForRandom(); ranked server (Build 27644787) checks
    // pre-roll HasBuff(GuaXiang) and spends both anima without refund.
    assert_eq!(cast(false, true, 0, 0, 2), (2, 0, 0));
    assert_eq!(cast(true, true, 0, 0, 2), (0, 0, 0));

    // Under ZiMangXingBao with star power and hexagram: client returns false
    // without refunding anima; ranked server saw pre-roll hexagram and refunds.
    assert_eq!(cast(false, false, 2, 1, 0), (0, 1, 0));
    assert_eq!(cast(true, false, 2, 1, 0), (2, 1, 0));

    // With ordinary hexagram stacks, both modes refund +1 anima per hit.
    assert_eq!(cast(false, false, 0, 2, 0), (2, 0, 0));
    assert_eq!(cast(true, false, 0, 2, 0), (2, 0, 0));
}
