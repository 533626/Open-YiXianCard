use super::*;
use crate::fixture::{BattleFixture, FixturePlayer};
use crate::model::{CardDefinition, DECK_SIZE};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

/// Typed rows for the data-driven battle-start table: every loop iteration of
/// the migrated test below runs as an individually named `#[test]` with the
/// verbatim original body and assertions. The row identity is the generated
/// test name suffix (for example `stored_7000094`).
struct Talent199Case {
    stored_card_id: i64,
    expected_element: Option<Element>,
}

#[test]
fn resonance_116_uses_battle_flags_and_prefers_the_higher_attack_tier() {
    let mut fixture = minimal_fixture(
        filler_cards(basic_attack_test_card()),
        filler_cards(basic_attack_test_card()),
        FixtureExpected {
            winner_side: PlayerSide::P1,
            actor_turn_count: 1,
            hp_delta_p1_minus_p2: 0,
            final_hp: None,
            final_life: None,
            life_damage: None,
        },
    );
    fixture.players.p1.talent_resonance_id = Some(116);
    for (flags, bonus) in [(0, 0), (1, 1), (2, 2), (3, 2)] {
        fixture.players.p1.resonance_talent_flags.insert("116".into(), flags);
        let state = ReplayState::test_from_fixture(&fixture);
        assert_eq!(state.p1.core.attack_bonus, bonus);
        assert_eq!(state.p2.core.attack_bonus, 0);
    }
}

#[test]
fn fate_strategy_battle_start_hooks_apply_through_fixture_startup() {
    let mut fixture = minimal_fixture(
        filler_cards(basic_attack_test_card()),
        filler_cards(basic_attack_test_card()),
        FixtureExpected {
            winner_side: PlayerSide::P1,
            actor_turn_count: 1,
            hp_delta_p1_minus_p2: 0,
            final_hp: None,
            final_life: None,
            life_damage: None,
        },
    );
    fixture.players.p1.fate_strategies = vec![89, 138, 143, 146];

    let state = ReplayState::test_from_fixture(&fixture);

    assert_eq!(state.p1.sword.cloud_chain, 1);
    assert_eq!(state.p1.sword.cloud_sea, 2);
    assert!(state
        .p1
        .elements
        .activated_elements
        .contains(&Element::Wood));
    assert!(state
        .p1
        .elements
        .activated_elements
        .contains(&Element::Earth));
    assert!(state
        .p1
        .elements
        .activated_elements
        .contains(&Element::Fire));
    assert_eq!(state.p1.core.anima, 1);
    assert_eq!(state.p1.core.defense, 4);
    assert_eq!(state.p2.core.hp, 28);
    assert_eq!(state.p2.core.max_hp, 28);
}

#[test]
fn talent_199_activates_bottle_element_for_wood_spirit_revival() {
    let revival = CardDefinition {
        id: 7_000_018,
        base_id: Some(7_000_018),
        name: "木灵•复苏".to_string().into(),
        card_type: None,
        attack: None,
        random_attack: None,
        random_defense: None,
        attack_count: None,
        defense: None,
        damage: None,
        anima: Some(2),
        hp_cost: None,
        action_again: None,
        physique: None,
        sword_intent: None,
        hexagram: None,
        rarity: None,
        career_name: None,
        other_params: vec![3, 1].into(),
    };
    let mut fixture = minimal_fixture(
        filler_cards(crate::replay::support::basic_attack_card()),
        filler_cards(revival.clone()),
        FixtureExpected {
            winner_side: PlayerSide::P2,
            actor_turn_count: 1,
            hp_delta_p1_minus_p2: 0,
            final_hp: None,
            final_life: None,
            life_damage: None,
        },
    );
    fixture.first_player_side = PlayerSide::P2;
    fixture.players.p2.talents = vec![199];
    fixture
        .players
        .p2
        .talent_card_params
        .insert("199".to_string(), vec![7_000_018]);
    fixture.players.p2.active_slot_count = 1;
    let mut state = ReplayState::test_from_fixture(&fixture);
    assert!(state
        .p2
        .elements
        .activated_elements
        .contains(&super::super::Element::Wood));
    state.p2.core.hp = 92;
    state.p2.core.max_hp = 94;
    state.p2.core.anima = 1;
    state.p2.deck.queue = vec![0];
    state.current_actor = PlayerSide::P2;
    let _ = state.test_execute_one_card(PlayerSide::P2);
    assert_eq!(state.p2.core.hp, 94);
}

const TALENT_199_CASES: &[Talent199Case] = &[
    Talent199Case {
        stored_card_id: 7_000_094,
        expected_element: None,
    },
    Talent199Case {
        stored_card_id: 7_000_097,
        expected_element: Some(Element::Wood),
    },
];

fn run_talent_199_case(case: &Talent199Case) {
    let stored_card_id = case.stored_card_id;
    let expected_element = case.expected_element;
    let mut fixture = minimal_fixture(
        filler_cards(basic_attack_test_card()),
        filler_cards(basic_attack_test_card()),
        FixtureExpected {
            winner_side: PlayerSide::P1,
            actor_turn_count: 1,
            hp_delta_p1_minus_p2: 0,
            final_hp: None,
            final_life: None,
            life_damage: None,
        },
    );
    fixture.players.p1.talents = vec![199];
    fixture
        .players
        .p1
        .talent_card_params
        .insert("199".to_string(), vec![stored_card_id]);

    let state = ReplayState::test_from_fixture(&fixture);

    assert_eq!(
        state.p1.elements.activated_elements.first().copied(),
        expected_element,
        "stored card {stored_card_id} should resolve by original config name"
    );
}

crate::data_driven_cases! {
    table: TALENT_199_CASES,
    run: run_talent_199_case,
    suite: "replay::tests::battle_start_hooks::talent_199_resolves_out_of_deck_card_names_without_effect_dispatch",
    valid: talent_199_resolves_out_of_deck_case_table_is_valid,
    cases: [
        talent_199_resolves_out_of_deck_card_names_without_effect_dispatch_stored_7000094 => 0,
        talent_199_resolves_out_of_deck_card_names_without_effect_dispatch_stored_7000097 => 1,
    ]
}

#[test]
fn wood_spirit_all_growth_grants_hp_and_turn_start_attack_bonus() {
    let card = CardDefinition {
        id: 10_134,
        base_id: Some(134),
        name: "木灵•万物生".to_string().into(),
        card_type: Some(crate::model::OriginalEnumValue {
            value: 3,
            name: "Sustain".to_string().into(),
        }),
        attack: None,
        random_attack: None,
        random_defense: None,
        attack_count: None,
        defense: None,
        damage: None,
        anima: Some(-1),
        hp_cost: None,
        action_again: None,
        physique: None,
        sword_intent: None,
        hexagram: None,
        rarity: None,
        career_name: None,
        other_params: vec![9, 1].into(),
    };
    let mut fixture = minimal_fixture(
        filler_cards(card.clone()),
        filler_cards(crate::replay::support::basic_attack_card()),
        FixtureExpected {
            winner_side: PlayerSide::P1,
            actor_turn_count: 1,
            hp_delta_p1_minus_p2: 0,
            final_hp: None,
            final_life: None,
            life_damage: None,
        },
    );
    fixture.players.p1.active_slot_count = 1;
    let mut state = ReplayState::test_from_fixture(&fixture);
    state.p1.core.anima = 2;
    state.p1.deck.queue = vec![0];
    state.current_actor = PlayerSide::P1;
    state.test_apply_card_effect(PlayerSide::P1, &card, 0);
    assert_eq!(state.p1.core.hp, 39);
    assert_eq!(state.p1.core.max_hp, 39);
    assert_eq!(state.p1.elements.wood_spirit_all_growth, 1);
    assert_eq!(state.p1.elements.wood_spirit_all_growth_attack, 1);
    state.test_play_actor_turn();
    assert_eq!(state.p1.core.attack_bonus, 1);
}

#[test]
fn xian_mo_7103_samples_hp_before_11004_physique() {
    // 26315169 OnBattleStart goto 链：7103(IL_15e9…)→…→7123→IL_1fdb(11004)，
    // 7103 先采样开局 HP(+hp/10)，11004 后加体魄(+3 HP/max)。反例：4809
    // (pa_1e09f55f) p2 开局 98→110/110(AddHpCount=12，
    // 11004 +3 then 7103 +9)；若 11004 先则 98→101→111/111。
    // 最小契约(28 HP)：7103 先 28+2=30 再 11004 +3=33；反之 28+3=31
    // 再 7103 +3=34。
    let mut fixture = minimal_fixture(
        filler_cards(basic_attack_test_card()),
        filler_cards(basic_attack_test_card()),
        FixtureExpected {
            winner_side: PlayerSide::P1,
            actor_turn_count: 1,
            hp_delta_p1_minus_p2: 0,
            final_hp: None,
            final_life: None,
            life_damage: None,
        },
    );
    fixture.players.p2.base_max_hp = 28;
    fixture.players.p2.permanent_buff_temp_datas = Default::default();
    fixture.players.p2.xian_mo_strategies = vec![7103, 11004];

    let state = ReplayState::test_from_fixture(&fixture);

    assert_eq!(state.p2.core.physique, 3);
    assert_eq!(state.p2.core.hp, 33);
    assert_eq!(state.p2.core.max_hp, 33);
}

#[test]
fn xian_mo_16024_battle_start_param_branches() {
    // XianMoStrategyFunctions.cs:598-617：16024 开局 switch(GetNextParam())，
    // 0 → 当前血 10% 加血加血上限，1 → 10% 加防，3 → 1 层虚弱(101)，
    // 2 → 战后换牌机会 +1，其余（含空队列 -1）无效果。
    // 最小契约(30 HP)：0 → 33/33，1 → 防+3，3 → 虚弱 1。
    for (tape, hp, max_hp, def, weakness) in [
        (vec![0], 33, 33, 0, 0),
        (vec![1], 30, 30, 3, 0),
        (vec![3], 30, 30, 0, 1),
        (Vec::new(), 30, 30, 0, 0),
        (vec![2], 30, 30, 0, 0),
        (vec![8], 30, 30, 0, 0),
        (vec![-1], 30, 30, 0, 0),
    ] {
        let mut fixture = minimal_fixture(
            filler_cards(basic_attack_test_card()),
            filler_cards(basic_attack_test_card()),
            FixtureExpected {
                winner_side: PlayerSide::P1,
                actor_turn_count: 1,
                hp_delta_p1_minus_p2: 0,
                final_hp: None,
                final_life: None,
                life_damage: None,
            },
        );
        fixture.players.p1.xian_mo_strategies = vec![16024];
        fixture.decision_tape = tape.clone();
        let state = ReplayState::test_from_fixture(&fixture);
        assert_eq!(state.p1.core.hp, hp, "tape {tape:?}");
        assert_eq!(state.p1.core.max_hp, max_hp, "tape {tape:?}");
        assert_eq!(state.p1.core.defense, def, "tape {tape:?}");
        assert_eq!(state.p1.status.weakness, weakness, "tape {tape:?}");
        assert_eq!(state.p1.chance.card_rewards.exchanges, i64::from(tape == [2]));
        let expected_remaining = tape.len().saturating_sub(1);
        assert_eq!(
            state.decision_tape.len(),
            expected_remaining,
            "tape {tape:?}"
        );
    }
}

#[test]
fn xian_mo_16024_generated_games_use_a_seed_only_when_the_tape_is_empty() {
    let mut fixture = minimal_fixture(
        filler_cards(basic_attack_test_card()),
        filler_cards(basic_attack_test_card()),
        FixtureExpected {
            winner_side: PlayerSide::P1,
            actor_turn_count: 1,
            hp_delta_p1_minus_p2: 0,
            final_hp: None,
            final_life: None,
            life_damage: None,
        },
    );
    fixture.players.p1.xian_mo_strategies = vec![16024];
    let outcome = |f: &BattleFixture| {
        let state = ReplayState::test_from_fixture(f);
        let p = state.p1;
        (
            p.core.hp,
            p.core.defense,
            p.chance.card_rewards.exchanges,
            p.status.weakness,
        )
    };
    let options = [(33, 0, 0, 0), (30, 3, 0, 0), (30, 0, 1, 0), (30, 0, 0, 1)];
    let mut seen = [false; 4];
    for seed in 0..64 {
        fixture.source.get_or_insert_with(Default::default)
            .synthetic_decision_fallback_seed = Some(seed);
        fixture.decision_tape.clear();
        let choice = outcome(&fixture);
        assert_eq!(choice, outcome(&fixture));
        seen[options.iter().position(|&option| option == choice).unwrap()] = true;
        fixture.decision_tape.push(2);
        assert_eq!(outcome(&fixture), options[2]);
    }
    assert_eq!(seen, [true; 4]);
}

#[test]
fn xian_mo_16024_two_sided_consumes_in_first_player_order() {
    // 首位完整开局先于次位（BattleExecuter.cs:1800-1801），双 16024 按
    // [first, second] 顺序各消费一个参数：tape [0,1] 首位取 0、次位取 1。
    let mut fixture = minimal_fixture(
        filler_cards(basic_attack_test_card()),
        filler_cards(basic_attack_test_card()),
        FixtureExpected {
            winner_side: PlayerSide::P1,
            actor_turn_count: 1,
            hp_delta_p1_minus_p2: 0,
            final_hp: None,
            final_life: None,
            life_damage: None,
        },
    );
    fixture.players.p1.xian_mo_strategies = vec![16024];
    fixture.players.p2.xian_mo_strategies = vec![16024];
    fixture.decision_tape = vec![0, 1];
    let state = ReplayState::test_from_fixture(&fixture);
    assert_eq!(state.p1.core.hp, 33);
    assert_eq!(state.p1.core.max_hp, 33);
    assert_eq!(state.p2.core.defense, 3);
    assert_eq!(state.decision_tape.len(), 0);
}


fn original_card(id: i64) -> CardDefinition {
    super::super::test_support::original_card(id)
}

fn basic_attack() -> CardDefinition {
    super::super::test_support::original_card(0)
}

fn full_deck(first: CardDefinition, second: CardDefinition) -> Vec<CardDefinition> {
    let mut cards = vec![first, second];
    cards.resize_with(DECK_SIZE, basic_attack);
    cards
}

fn player(cards: Vec<CardDefinition>, active_slot_count: usize) -> FixturePlayer {
    super::super::test_support::make_player(cards, 5, 100, None, active_slot_count, None)
}

fn fixture(p1: FixturePlayer, p2: FixturePlayer) -> BattleFixture {
    super::super::test_support::default_fixture(p1, p2)
}

fn special_setup(talents: &[i64], first: i64) -> BattleFixture {
    let mut p = player(full_deck(original_card(first), basic_attack()), 2);
    p.talents = talents.to_vec();
    fixture(p, player(full_deck(basic_attack(), basic_attack()), 2))
}

#[test]
fn special_220_counts_active_cloud_swords_and_hand_without_needing_fate_384() {
    for (talents, expected, defense_hits) in [(vec![25, 220], 3, 2), (vec![25, 220, 222], 5, 9)] {
        let mut setup = special_setup(&talents, 1_000_001);
        setup.players.p1.hand_cards = vec![1_000_002; 9];
        let state = ReplayState::test_from_fixture(&setup);
        assert_eq!(state.p1.core.anima, expected);
        assert_eq!(state.p1.turn.ignore_defense_attacks, defense_hits);
    }
}

#[test]
fn special_222_rain_sword_adds_anima_before_its_own_gain_to_every_cloud_chain_hit() {
    let played = |chain: i64, anima: i64| {
        let mut state = ReplayState::test_from_fixture(&special_setup(&[222], 15));
        state.p1.sword.cloud_chain = chain;
        state.p1.core.anima = anima;
        state.test_apply_card_effect(PlayerSide::P1, &original_card(15), 0);
        state.p2.core.hp
    };
    let hits = original_card(15).attack_count.unwrap_or(1);
    assert_eq!(played(0, 0), played(0, 3));
    assert_eq!(played(1, 0) - played(1, 3), hits * 3);
    assert_eq!(played(0, 0), played(1, 0));
}

#[test]
fn special_261_rewards_each_positive_anima_gain_without_a_charge_limit() {
    let mut state = ReplayState::test_from_fixture(&special_setup(&[261], 0));
    let before = (state.p1.core.max_hp, state.p1.core.hp);
    for amount in [0, 1, 3, 2, 5] {
        state.gain_anima(PlayerSide::P1, amount);
    }
    assert_eq!(state.p1.core.max_hp, before.0 + 20);
    assert_eq!(state.p1.core.hp, before.1 + 8);
    state.p1.core.hp = state.p1.core.max_hp;
    state.p1.fate.quiet_mindset = 4;
    state.gain_anima(PlayerSide::P1, 1);
    assert_eq!(state.p1.core.hp, state.p1.core.max_hp - 3);
}

#[test]
fn special_263_checks_the_seal_name_and_also_fires_for_temporary_cards() {
    let mut state = ReplayState::test_from_fixture(&special_setup(&[263], 7_000_003));
    state.p1.core.hp -= 5;
    let hp = state.p1.core.hp;
    let max = state.p2.core.max_hp;
    for (id, temp) in [(7_000_002, false), (7_000_003, false), (7_020_009, true)] {
        state.apply_selected_card_talent_loop_hooks(PlayerSide::P1, &original_card(id), 0, temp);
    }
    assert_eq!(state.p1.core.hp, hp + 2);
    assert_eq!(state.p1.core.anima, 2);
    assert_eq!(state.p1.core.defense, 2);
    assert_eq!(state.p1.sword.sharpness, 2);
    assert_eq!(state.p2.core.max_hp, max - 2);
}

#[test]
fn special_273_charges_require_a_star_position_and_work_without_fate_strategies() {
    let mut state = ReplayState::test_from_fixture(&special_setup(&[273], 0));
    assert_eq!(state.p1.fate.xing_yuan, 3);
    state.apply_xing_yuan_before_card_hook(PlayerSide::P1, 0);
    assert_eq!(state.p1.fate.xing_yuan, 3);
    state.p1.astrology.star_slots.push(0);
    state.test_play_actor_turn();
    assert_eq!(state.p1.fate.xing_yuan, 2);
    state.p1.elements.long_ma_spirit = 1;
    for _ in 0..3 {
        state.apply_xing_yuan_before_card_hook(PlayerSide::P1, 1);
    }
    assert_eq!(state.p1.fate.xing_yuan, 0);
    assert_eq!(state.p2.status.internal_injury, 3);
}

#[test]
fn special_275_and_278_bypass_element_checks_without_adding_activation_stacks() {
    for id in [275, 278] {
        let state = ReplayState::test_from_fixture(&special_setup(&[id], 0));
        assert!(state.check_wu_xing(PlayerSide::P1, Element::Water));
        assert_eq!(state.wu_xing_active_number(PlayerSide::P1), 0);
        assert_eq!(super::super::support::has_cloud_chain(&state.p1), id == 275);
    }
}

#[test]
fn special_277_distinct_elements_use_278_count_when_present() {
    let mut setup = special_setup(&[277], 7_000_003);
    let one = ReplayState::test_from_fixture(&setup);
    setup.players.p1.talents.push(278);
    let all = ReplayState::test_from_fixture(&setup);
    assert_eq!(all.p1.core.max_hp - one.p1.core.max_hp, 12);
    assert_eq!(all.p1.core.hp - one.p1.core.hp, 12);
}

#[test]
fn special_279_uses_one_first_star_echo_without_fate_135() {
    let mut state = ReplayState::test_from_fixture(&special_setup(&[279], 7_020_036));
    state.test_play_actor_turn();
    assert_eq!(state.p1.formations.spirit_formation_echo, 0);
    assert_eq!(state.p1.elements.wood_array, 4 + 2);
}

#[test]
fn special_280_spends_only_one_matching_activation_and_repeats_the_original_star() {
    for (wood, expected, remaining) in [(1, 6, 1), (2, 10, 1), (4, 10, 3)] {
        let mut state = ReplayState::test_from_fixture(&special_setup(&[279, 280], 7_020_036));
        state.p1.elements.activated_wood = wood;
        state.p1.elements.activated_fire = 4;
        state.test_play_actor_turn();
        assert_eq!(state.p1.elements.wood_array, expected);
        assert_eq!(state.p1.elements.activated_wood, remaining);
        assert_eq!(state.p1.elements.activated_fire, 4);
    }
}

fn missing_opponent_grid_fixture() -> BattleFixture {
    fixture(
        player(vec![basic_attack(), original_card(369)], 2),
        player(vec![basic_attack()], 1),
    )
}

fn missing_opening_config_fixture() -> BattleFixture {
    let mut star_chess = original_card(389);
    star_chess.rarity = Some(99);
    fixture(
        player(full_deck(star_chess, basic_attack()), 2),
        player(full_deck(basic_attack(), basic_attack()), 2),
    )
}

fn assert_all_strict_replay_surfaces_reject(fixture: &BattleFixture, expected: &str) {
    let errors = [
        (
            "strict constructor",
            ReplayState::<true>::from_fixture(fixture, true)
                .unwrap_err()
                .to_string(),
        ),
        (
            "summary",
            run_replay_fixture(fixture).unwrap_err().to_string(),
        ),
        (
            "raw events",
            run_replay_fixture_with_events(fixture)
                .unwrap_err()
                .to_string(),
        ),
        (
            "parity events",
            run_replay_fixture_with_parity_events(fixture)
                .unwrap_err()
                .to_string(),
        ),
        (
            "detailed events",
            run_replay_fixture_with_detailed_events(fixture)
                .unwrap_err()
                .to_string(),
        ),
        (
            "fallible evaluation",
            evaluate_replay_fixture_fallible(fixture).unwrap_err(),
        ),
        (
            "fallible events",
            run_replay_fixture_with_events_fallible(fixture).unwrap_err(),
        ),
    ];

    for (surface, error) in errors {
        assert!(
            error.contains(expected),
            "{surface} returned an unrelated error: {error}"
        );
        assert!(
            error.contains("turn=0"),
            "{surface} continued beyond battle-start: {error}"
        );
    }
}

#[test]
fn every_public_replay_surface_rejects_battle_start_missing_grid_decision() {
    assert_all_strict_replay_surfaces_reject(
        &missing_opponent_grid_fixture(),
        "card:369:opponent same-grid card",
    );
}

#[test]
fn every_public_replay_surface_rejects_battle_start_missing_card_config() {
    assert_all_strict_replay_surfaces_reject(
        &missing_opening_config_fixture(),
        "card:389:opening replacement definition",
    );
}

#[test]
fn fixture_file_entry_rejects_opening_error_before_the_cli_can_run_a_turn() {
    let fixture = missing_opening_config_fixture();
    fixture
        .validate()
        .expect("file fixture must be structurally valid");
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock after epoch")
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "yixian-strict-battle-start-{}-{nonce}.json",
        std::process::id()
    ));
    fs::write(
        &path,
        serde_json::to_vec(&fixture).expect("serialize fixture"),
    )
    .expect("write temporary fixture");

    let result = run_replay_fixture_file(&path);
    fs::remove_file(&path).expect("remove temporary fixture");

    let error = result.expect_err("CLI fixture entry must reject opening config gaps");
    assert!(error
        .to_string()
        .contains("card:389:opening replacement definition"));
    assert!(error.to_string().contains("turn=0"));
}
