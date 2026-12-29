use super::test_support::{basic_attack_card, basic_deck, default_fixture, make_player, test_card};
use super::ReplayState;
use crate::model::PlayerSide::{P1, P2};

fn player() -> crate::fixture::FixturePlayer {
    make_player(basic_deck(basic_attack_card()), 1, 30, None, 1, None)
}

#[test]
fn leaf_heals_after_opening_losses_and_does_not_raise_the_health_cap() {
    for (leaf, hp) in [(0, 16), (10, 26), (20, 35), (40, 35)] {
        let mut fixture = default_fixture(player(), player());
        for (key, amount) in [("20022", 3), ("20044", 16), ("20051", 5), ("499", leaf)] {
            fixture.players.p1.permanent_buff_temp_datas.insert(key.into(), amount);
        }
        let state = ReplayState::test_from_fixture(&fixture);
        assert_eq!((state.p1.core.hp, state.p1.core.max_hp), (hp, 35));
        assert_eq!((state.p2.core.hp, state.p2.core.max_hp), (30, 30));
    }
}

#[test]
fn refine_products_attached_anima_matches_all_stars_and_temporary_plays() {
    let mut fixture = default_fixture(player(), player());
    fixture
        .players
        .p1
        .permanent_buff_temp_datas
        .insert("20055".into(), 1_000_001);
    let mut state = ReplayState::test_from_fixture(&fixture);
    let upgraded = test_card(1_010_001, 1_000_001, "云剑·探云");
    let before = state.p1.core.anima;
    state.apply_before_execute_effect_hooks(P1, &upgraded, 0, false);
    state.apply_before_execute_effect_hooks(P1, &upgraded, 0, true);
    state.apply_before_execute_effect_hooks(P1, &basic_attack_card(), 0, false);
    assert_eq!(state.p1.core.anima, before + 2);
    let other_before = state.p2.core.anima;
    state.apply_before_execute_effect_hooks(P2, &upgraded, 0, false);
    assert_eq!(state.p2.core.anima, other_before);
}

#[test]
fn refine_products_last_stand_only_when_second_and_does_not_stack() {
    for first in [P1, P2] {
        for tied in [false, true] {
            let mut fixture = default_fixture(player(), player());
            fixture.first_player_side = first;
            for p in [&mut fixture.players.p1, &mut fixture.players.p2] {
                p.permanent_buff_temp_datas.insert("20078".into(), 1);
            }
            if tied {
                let second = if first == P1 {
                    &mut fixture.players.p2
                } else {
                    &mut fixture.players.p1
                };
                second.permanent_buff_temp_datas.insert("17".into(), 1);
            }
            let state = ReplayState::test_from_fixture(&fixture);
            assert_eq!(state.p1.fate.last_stand_intent, i64::from(first == P2));
            assert_eq!(state.p2.fate.last_stand_intent, i64::from(first == P1));
        }
    }
}
