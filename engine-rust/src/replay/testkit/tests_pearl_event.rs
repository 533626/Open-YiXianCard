use super::test_support::{
    basic_attack_card, default_fixture, make_player, original_card, resize_deck,
};
use super::ReplayState;
use crate::model::PlayerSide::P1;

fn setup(ids: &[i64]) -> ReplayState {
    let cards = ids.iter().copied().map(original_card).collect();
    let mut actor = make_player(
        resize_deck(cards, basic_attack_card()),
        5,
        500,
        None,
        ids.len(),
        None,
    );
    actor.last_round_exp = 21;
    actor.character_id = Some(1_000_001);
    actor.career_id = Some(1);
    let foe = make_player(
        resize_deck(vec![], basic_attack_card()),
        5,
        500,
        None,
        1,
        None,
    );
    ReplayState::test_from_fixture(&default_fixture(actor, foe))
}

fn play(state: &mut ReplayState, id: i64, slot: usize) {
    state.test_apply_card_effect(P1, &original_card(id), slot);
}

#[test]
fn fish_uses_its_printed_attack_without_advancing_on_play() {
    for (id, damage) in [(78, 3), (10_078, 6), (20_078, 9)] {
        let mut state = setup(&[id]);
        let hp = state.p2.core.hp;
        play(&mut state, id, 0);
        play(&mut state, id, 0);
        assert_eq!(state.p2.core.hp, hp - 2 * damage);
    }
}

#[test]
fn event_angle_and_power_have_no_combat_effect() {
    for id in [326, 327] {
        let mut state = setup(&[id]);
        let hp = state.p2.core.hp;
        let defense = state.p1.core.defense;
        play(&mut state, id, 0);
        assert_eq!(state.p2.core.hp, hp);
        assert_eq!(state.p1.core.defense, defense);
        assert_eq!(
            super::card_effect_catalog::resolve_card_effect(&original_card(id), id),
            super::card_effect_catalog::CardEffectResolution::RecordOnly
        );
    }
}

#[test]
fn firecracker_skips_enemy_but_fireworks_grant_only_exorcism() {
    let mut s = setup(&[41, 80]);
    play(&mut s, 41, 0);
    play(&mut s, 80, 1);
    assert_eq!(s.p1.fate.exorcism, 3);
    assert_eq!(s.p2.astrology.star_chess_break, 1);
    assert_eq!(s.p1.astrology.star_chess_break, 0);
}

#[test]
fn abyss_pearl_sets_up_inner_injury_attack_and_costs_life_by_star() {
    let mut s = setup(&[10_061, 40]);
    let life = s.p1.core.temp_life;
    play(&mut s, 10_061, 0);
    assert_eq!(s.p1.core.temp_life, life - 1);
    assert_eq!(s.p2.status.internal_injury, 3);
    assert_eq!(s.p2.status.entangle, 2);
    let hp = s.p2.core.hp;
    play(&mut s, 40, 1);
    assert_eq!(hp - s.p2.core.hp, 32);
}

#[test]
fn active_pearl_uses_the_recorded_card_and_prevents_recursive_repeats() {
    let mut s = setup(&[60, 60, 64]);
    let life = s.p1.core.temp_life;
    play(&mut s, 60, 1);
    assert_eq!(s.p1.core.temp_life, life - 1);
    s.decision_tape = vec![68];
    play(&mut s, 64, 2);
    assert!(s.decision_tape.is_empty());
    assert_eq!(s.p1.core.guard, 1);
    assert_eq!(s.p2.status.flaw, 2);
}

#[test]
fn sustained_pearls_use_turn_start_and_actual_wounds() {
    let mut s = setup(&[65, 66]);
    play(&mut s, 65, 0);
    let anima = s.p1.core.anima;
    s.apply_turn_start_phases(P1);
    assert_eq!(s.p1.core.anima, anima + 1);
    play(&mut s, 66, 1);
    let before = s.p1.core.defense;
    s.apply_damage(P1, 10, false, false, false);
    assert_eq!(s.p1.core.defense, before);
    s.apply_attack(P1, 5, 0);
    assert_eq!(s.p1.core.defense, before + 2);
}

#[test]
fn dragon_claw_adds_one_injury_after_each_hit_and_dance_snapshots_stacks() {
    let mut s = setup(&[76, 77]);
    let hp = s.p2.core.hp;
    play(&mut s, 76, 0);
    assert_eq!(hp - s.p2.core.hp, 5);
    assert_eq!(s.p2.status.external_injury, 2);
    let hp = s.p2.core.hp;
    play(&mut s, 77, 1);
    assert_eq!(hp - s.p2.core.hp, 25);
}

#[test]
fn mirror_pearl_checks_real_sect_or_career_and_copy_star() {
    for (id, target, copy) in [
        (67, 1_020_001, 1_000_001),
        (20_067, 1_000_001, 1_010_001),
        (10_067, 2_000_001, 2_010_001),
        (67, 7_000_003, 0),
        (67, 0, 0),
    ] {
        let mut s = setup(&[id, target]);
        play(&mut s, id, 0);
        if copy == 0 {
            assert!(s.p1.chance.pearl_copies.is_empty());
            assert_eq!(s.p1.chance.pearl_exp_delta, 0);
        } else {
            assert_eq!(s.p1.chance.pearl_copies, vec![copy]);
            assert_eq!(s.p1.chance.pearl_exp_delta, -1);
        }
    }
}

#[test]
fn blood_pearl_temporary_effect_never_pays_a_second_round_reward() {
    let mut s = setup(&[20_069, 60]);
    let life = s.p1.core.temp_life;
    play(&mut s, 20_069, 0);
    play(&mut s, 60, 1);
    assert_eq!(s.p1.core.temp_life, life - 7);
    assert_eq!(s.p1.chance.pearl_exp_delta, 2);
    assert_eq!(s.p1.chance.pearl_temp_exp_delta, 4);
    assert_eq!(s.p1.chance.pearl_exchanges, 5);
}

#[test]
fn attack_and_health_pearls_apply_to_the_correct_sides() {
    let mut s = setup(&[62, 63]);
    let hp = s.p1.core.hp;
    play(&mut s, 62, 0);
    assert_eq!(s.p1.core.attack_bonus, 2);
    assert_eq!(s.p1.status.external_injury, 1);
    play(&mut s, 63, 1);
    assert_eq!(s.p1.core.hp, hp + 8);
    assert_eq!(s.p2.status.weakness, 1);
}
