use super::*;
use crate::global_env::{MatchConfig, ProfileId};

fn fixed_tables() -> crate::tables::EnvTables {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    crate::tables::EnvTables::load_fixed(&root).unwrap()
}

fn test_config(seed: u64) -> MatchConfig {
    MatchConfig {
        seed,
        season_mechanism: 0,
        roster: (0..SEAT_COUNT)
            .map(|i| ProfileId::new(2_000_004, 2 + (i % 4) as i64).unwrap())
            .collect(),
        max_rounds: 2,
    }
}

fn arrange_with_bench(seed: u64) -> MatchState {
    let mut m = MatchState::new(test_config(seed)).unwrap();
    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![2, 3, 12, 24, 47];
    m.seats[0].level = 5;
    m
}

#[test]
fn bench_conversion_uses_the_moved_physical_card_for_economy() {
    let mut tables = fixed_tables();
    let mut m = MatchState::new(test_config(9103)).unwrap();
    m.attach(&mut tables).unwrap();
    m.phase = GamePhase::Arrange;
    for (source, linked) in [(11_000_004, 11_000_003), (11_000_025, 11_000_026), (11_000_007, 11_000_008)] {
        m.seats[0].hand = vec![linked, 20];
        m.seats[0].grid[0] = source;
        let mut invalid = 0;
        let i = m.take_bench_card_to_hand(0, source, false, &[], &mut invalid, "refineCards").unwrap();
        assert_eq!(invalid, 0);
        assert_eq!(i, 2);
        assert_eq!(m.seats[0].hand, vec![linked, 20, linked]);
        assert_eq!(m.seats[0].grid[0], 0);
        m.step(0, GlobalAction::Refine { hand_index: i }).unwrap();
        assert_eq!(m.seats[0].hand, vec![linked, 20]);
    }
}

fn refine_plan(greedy: bool) -> SeatPlan {
    SeatPlan {
        post_refine_weights: Some(vec![0.0; 12]),
        post_refine_greedy: greedy,
        ..Default::default()
    }
}

#[test]
fn step_85_sampling_reports_nonzero_8x12_grads() {
    let mut m = arrange_with_bench(7);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0] = refine_plan(false);
    let report = m.play_round(&plans).unwrap();
    assert_eq!(report.post_refine_grads.len(), SEAT_COUNT);
    for row in &report.post_refine_grads {
        assert_eq!(row.len(), 12);
    }
    assert!(report.post_refine_grads[0].iter().any(|&x| x != 0.0));
    for row in &report.post_refine_grads[1..] {
        assert!(row.iter().all(|&x| x == 0.0));
    }
}

#[test]
fn policy_empty_slot_preserves_the_following_card_position() {
    let mut m = arrange_with_bench(13);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].deploy = vec![0, 3, 0];
    plans[0].beam_budget = Some("none".into());
    let report = m.play_round(&plans).unwrap();
    assert_eq!(report.invalid_actions, 0);
    assert_eq!(m.seats[0].grid[..3], [0, 3, 0]);
}

#[test]
fn step_85_greedy_leaves_grads_empty() {
    let mut m = arrange_with_bench(7);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0] = refine_plan(true);
    let report = m.play_round(&plans).unwrap();
    assert!(report.post_refine_grads.is_empty());
}

#[test]
fn replace_wave_refines_even_with_zero_chance_and_no_replace() {
    let mut tables = fixed_tables();
    let mut m = MatchState::new(test_config(91)).unwrap();
    m.attach(&mut tables).unwrap();
    m.begin_round_economy(&vec![SeatPlan::default(); SEAT_COUNT])
        .unwrap();
    assert_eq!(m.pending_round_invalid, 0);
    m.seats[0].chance = 0;
    m.seats[0].hand = vec![2, 3];
    m.seats[0].grid = vec![0, 0, 0];
    m.seats[0].level = 1;
    m.seats[0].exp = 0;
    let exp0 = m.seats[0].exp;
    let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
    wave[0].deploy = vec![3];
    wave[0].refine_cards = vec![2];
    wave[0].replace_cards = vec![];
    m.apply_replace_wave(&wave).unwrap();
    assert_eq!(m.pending_round_invalid, 0);
    assert!(m.seats[0].exp > exp0);
    assert!(!m.seats[0].hand.contains(&2));
    assert!(m.seats[0].hand.contains(&3));
    assert_eq!(m.seats[0].chance, 0);
    assert_eq!(m.seats[0].grid, vec![0, 0, 0]);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].deploy = vec![3];
    let rep = m.finish_round(&plans).unwrap();
    assert_eq!(rep.invalid_actions, 0);
}

#[test]
fn replace_wave_executes_refine_and_replace_together() {
    let mut tables = fixed_tables();
    let mut m = MatchState::new(test_config(92)).unwrap();
    m.attach(&mut tables).unwrap();
    m.begin_round_economy(&vec![SeatPlan::default(); SEAT_COUNT])
        .unwrap();
    assert_eq!(m.pending_round_invalid, 0);
    m.seats[0].chance = 5;
    m.seats[0].hand = vec![2, 3, 12];
    m.seats[0].grid = vec![0, 0, 0];
    m.seats[0].level = 1;
    m.seats[0].exp = 0;
    let exp0 = m.seats[0].exp;
    let chance0 = m.seats[0].chance;
    let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
    wave[0].deploy = vec![12];
    wave[0].refine_cards = vec![2];
    wave[0].replace_cards = vec![3];
    m.apply_replace_wave(&wave).unwrap();
    assert_eq!(m.pending_round_invalid, 0);
    assert!(m.seats[0].exp > exp0);
    assert!(!m.seats[0].hand.contains(&2));
    assert!(!m.seats[0].hand.contains(&3));
    assert!(m.seats[0].hand.contains(&12));
    assert_eq!(m.seats[0].chance, chance0 - 1);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].deploy = vec![12];
    let rep = m.finish_round(&plans).unwrap();
    assert_eq!(rep.invalid_actions, 0);
}

#[test]
fn begin_replace_wave_and_finish_round_spends_second_wave_chances() {
    let mut tables = fixed_tables();
    let mut m = MatchState::new(test_config(79)).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].chance = 5;
    let hand0 = m.seats[0].hand.clone();
    assert!(hand0.len() >= 2);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].replace_cards = vec![hand0[0]];
    m.begin_round_economy(&plans).unwrap();
    assert_eq!(m.seats[0].chance, 4);
    let newly_drawn = *m.seats[0].hand.last().unwrap();
    let mut wave2 = vec![SeatPlan::default(); SEAT_COUNT];
    wave2[0].replace_cards = vec![newly_drawn];
    m.apply_replace_wave(&wave2).unwrap();
    assert_eq!(m.seats[0].chance, 3);
    let rep = m.finish_round(&plans).unwrap();
    assert_eq!(rep.invalid_actions, 0);
    assert_eq!(m.round, 2);
}

#[test]
fn on_grid_replace_wave_with_empty_deploy_fills_grid_via_beam() {
    let mut tables = fixed_tables();
    let mut m = MatchState::new(test_config(93)).unwrap();
    m.attach(&mut tables).unwrap();
    m.begin_round_economy(&vec![SeatPlan::default(); SEAT_COUNT])
        .unwrap();
    assert_eq!(m.pending_round_invalid, 0);
    m.seats[0].chance = 5;
    m.seats[0].hand = vec![2, 3, 24];
    m.seats[0].grid = vec![47, 0, 0];
    m.seats[0].level = 1;
    m.seats[0].exp = 0;
    let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
    wave[0].replace_cards = vec![47];
    m.apply_replace_wave(&wave).unwrap();
    assert_eq!(m.pending_round_invalid, 0);
    assert_eq!(m.seats[0].grid, vec![0, 0, 0]);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].beam_opponents = vec![1];
    let rep = m.finish_round(&plans).unwrap();
    assert_eq!(rep.invalid_actions, 0);
    assert!(m.seats[0].grid.len() >= 3);
    assert!(
        m.seats[0].grid[..3].iter().all(|&c| c != 0),
        "grid {:?}",
        m.seats[0].grid
    );
}

#[test]
fn replace_wave_executes_refine_products_cleanly() {
    let mut tables = fixed_tables();
    let mut m = MatchState::new(test_config(94)).unwrap();
    m.attach(&mut tables).unwrap();
    m.begin_round_economy(&vec![SeatPlan::default(); SEAT_COUNT])
        .unwrap();
    assert_eq!(m.pending_round_invalid, 0);
    m.seats[0].hand = vec![2_000_015, 12, 24];
    m.seats[0].grid = vec![0, 0, 0];
    m.seats[0].level = 1;
    m.seats[0].exp = 0;
    let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
    wave[0].refine_products = vec![2_000_015];
    m.apply_replace_wave(&wave).unwrap();
    assert_eq!(m.pending_round_invalid, 0);
    // Seed 94 selects the second eligible slot after paying the pill.
    assert_eq!(m.seats[0].hand, [12, 10_024]);
    assert_eq!(m.seats[0].grid, [0, 0, 0]);
    assert_eq!(m.seats[0].exp, 1);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].deploy = vec![10_024];
    let rep = m.finish_round(&plans).unwrap();
    assert_eq!(rep.invalid_actions, 0);
    assert_eq!(m.seats[0].grid[0], 10_024);
}

