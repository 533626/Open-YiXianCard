use super::stratified::{
    collect_stratified_candidate_decks_parallel, collect_stratified_candidate_decks_single_thread,
};
use super::*;
use std::collections::BTreeSet;

// Must exceed STRATIFIED_SHARD_TARGET so parallel collection splits into multiple shards.
const TEST_POPULATION_LIMIT: usize = STRATIFIED_SHARD_TARGET + 257;
const TEST_MAX_EVALUATIONS: usize = 512;

struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[test]
fn prop_solver_normalizes_battle_seeds_and_rejects_empty_work() {
    let mut rng = SplitMix64(0x501F_E001);
    let mut options = SolveDeckOptions {
        max_evaluations: 0,
        ..SolveDeckOptions::default()
    };
    assert_eq!(
        normalize_solve_deck_options(options.clone())
            .expect_err("zero max evaluations must fail")
            .to_string(),
        "invalid fixture: maxEvaluations must be greater than zero"
    );

    options.max_evaluations = 1;
    options.battle_seeds = Some(Vec::new());
    assert_eq!(
        normalize_solve_deck_options(options.clone())
            .expect_err("empty battle seeds must fail")
            .to_string(),
        "invalid fixture: battleSeeds must not be empty"
    );

    for _ in 0..64 {
        let len = (rng.next_u64() as usize % 12) + 1;
        let raw: Vec<u32> = (0..len).map(|_| (rng.next_u64() % 7) as u32).collect();
        let expected: Vec<u32> = raw
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let normalized = normalize_solve_deck_options(SolveDeckOptions {
            max_evaluations: (rng.next_u64() as usize % 100) + 1,
            battle_seeds: Some(raw),
            ..SolveDeckOptions::default()
        })
        .expect("valid options normalize");
        assert_eq!(normalized.battle_seeds, Some(expected));
    }
}

#[test]
fn prop_stratified_parallel_matches_single_thread_order_and_hand() {
    let mut rng = SplitMix64(0x501F_E002);
    let cases: &[(SolverMode, &[(i64, usize)])] = &[
        (
            SolverMode::Order,
            &[
                (10_001, 1),
                (10_002, 1),
                (10_003, 1),
                (10_004, 1),
                (10_005, 1),
                (10_006, 1),
                (10_007, 1),
                (10_008, 1),
            ],
        ),
        (
            SolverMode::Hand,
            &[
                (20_001, 1),
                (20_002, 1),
                (20_003, 1),
                (20_004, 1),
                (20_005, 1),
                (20_006, 1),
                (20_007, 1),
                (20_008, 1),
                (20_009, 1),
            ],
        ),
        (
            SolverMode::Order,
            &[
                (30_001, 2),
                (30_002, 2),
                (30_003, 1),
                (30_004, 1),
                (30_005, 1),
                (30_006, 1),
            ],
        ),
    ];

    for (idx, &(mode, cards)) in cases.iter().enumerate() {
        let buckets = test_buckets(cards);
        let seeds = [0_u64, rng.next_u64()];
        for seed in seeds {
            let expected = collect_stratified_candidate_decks_single_thread(
                &buckets,
                mode,
                seed,
                TEST_MAX_EVALUATIONS,
                TEST_POPULATION_LIMIT,
            );
            let actual = collect_stratified_candidate_decks_parallel(
                &buckets,
                mode,
                seed,
                TEST_MAX_EVALUATIONS,
                TEST_POPULATION_LIMIT,
            );
            assert_eq!(
                actual.skipped_duplicate_count, expected.skipped_duplicate_count,
                "case {idx} seed={seed}"
            );
            assert_eq!(actual.truncated, expected.truncated, "case {idx} seed={seed}");
            assert_eq!(
                candidate_sequence(&actual),
                candidate_sequence(&expected),
                "case {idx} seed={seed}"
            );
            assert!(actual.decks.len() <= TEST_MAX_EVALUATIONS);
        }
    }
}

fn candidate_sequence(collection: &CandidateDeckCollection) -> Vec<(String, Vec<i64>)> {
    collection
        .decks
        .iter()
        .map(|deck| (deck.key.clone(), deck.leftover_hand_card_ids.clone()))
        .collect()
}

fn test_buckets(cards: &[(i64, usize)]) -> Vec<CandidateBucket> {
    cards
        .iter()
        .map(|(id, count)| CandidateBucket {
            card: CardDefinition {
                id: *id,
                base_id: None,
                name: format!("test-card-{id}").into(),
                card_type: None,
                attack: Some((*id % 13) + 1),
                random_attack: None,
                random_defense: None,
                attack_count: None,
                defense: None,
                damage: None,
                anima: None,
                hp_cost: None,
                action_again: None,
                physique: None,
                sword_intent: None,
                hexagram: None,
                rarity: None,
                career_name: None,
                other_params: Vec::new().into(),
            },
            count: *count,
        })
        .collect()
}
