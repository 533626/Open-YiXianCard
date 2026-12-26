//! Exhaustive protocol checks for the phase/action contract (split from `global_env`).
//!
//! Real-code half of the first formal promise, full statement in
//! `env-rust/formal/global-phase/README.md`: every check below executes the
//! actual `MatchState` API, so green proves the property of the code rather
//! than of a hand model. The TLA+ model covers event ordering under the
//! step atomicity this file proves.
//!
//! Bound: `MatchState` equality covers config/round/phase/seats and skips
//! card pools. Test pool initialization separately on a rejected selection.

use super::*;

fn config(seed: u64) -> MatchConfig {
    MatchConfig {
        seed,
        season_mechanism: 0,
        roster: (0..SEAT_COUNT)
            .map(|i| ProfileId::new(2_000_004, 2 + (i % 4) as i64).unwrap())
            .collect(),
        max_rounds: 2,
    }
}

fn all_phases() -> [GamePhase; 8] {
    [
        GamePhase::Lobby,
        GamePhase::CareerSelect,
        GamePhase::DaoyunSelect,
        GamePhase::TalentSelect,
        GamePhase::Arrange,
        GamePhase::Battle,
        GamePhase::RoundSettle,
        GamePhase::MatchEnd,
    ]
}

/// Every action kind with in-range and out-of-range parameters. No tables
/// are attached, so table-backed actions return `Unmodeled`: still an `Err`,
/// still atomic.
fn probe_actions() -> Vec<GlobalAction> {
    vec![
        GlobalAction::SelectCareer { career_id: 0 },
        GlobalAction::SelectCareer { career_id: 5 },
        GlobalAction::SelectDaoyun { choice_index: 0 },
        GlobalAction::SelectDaoyun { choice_index: 99 },
        GlobalAction::SelectTalent { choice_index: 0 },
        GlobalAction::SelectTalent { choice_index: 99 },
        GlobalAction::Refine { hand_index: 0 },
        GlobalAction::Refine { hand_index: 99 },
        GlobalAction::RefineProduct { hand_index: 0 },
        GlobalAction::Replace { hand_index: 0 },
        GlobalAction::Feed {
            hand_index: 0,
            grid_index: 0,
        },
        GlobalAction::Feed {
            hand_index: 99,
            grid_index: 99,
        },
        GlobalAction::Upgrade {
            hand_index: 0,
            grid_index: 0,
        },
        GlobalAction::SelectSwordEffect {
            talent_id: 1,
            choice_index: 0,
        },
        GlobalAction::SelectSwordEffect {
            talent_id: 93,
            choice_index: 0,
        },
        GlobalAction::FuseMemory {
            first: 0,
            second: 1,
        },
        GlobalAction::PutInBottle {
            hand_index: 0,
            slot: 0,
        },
        GlobalAction::PutInBottle {
            hand_index: 0,
            slot: 9,
        },
        GlobalAction::TakeOutBottle { slot: 0 },
        GlobalAction::TakeOutBottle { slot: 9 },
        GlobalAction::MoveToGrid {
            hand_index: 0,
            grid_index: 0,
        },
        GlobalAction::MoveToGrid {
            hand_index: 99,
            grid_index: 99,
        },
        GlobalAction::MoveToHand { grid_index: 0 },
        GlobalAction::MoveToHand { grid_index: 99 },
        GlobalAction::SwapGrid {
            first: 0,
            second: 1,
        },
        GlobalAction::SwapGrid {
            first: 0,
            second: 0,
        },
        GlobalAction::UseXianMo { strategy_id: 1001 },
        GlobalAction::UseXianMo { strategy_id: 999_999 },
        GlobalAction::PickXianMoCard { choice_index: 0 },
        GlobalAction::PickXianMoCard { choice_index: 99 },
        GlobalAction::Ready,
        GlobalAction::Pass,
    ]
}

fn fresh(phase: GamePhase) -> MatchState {
    let mut m = MatchState::new(config(11)).unwrap();
    m.phase = phase;
    m
}

/// Seat-state variants: 0 fresh, 1 career set, 2 seat 0 eliminated,
/// 3 pending candidates.
fn with_variant(phase: GamePhase, variant: usize) -> MatchState {
    let mut m = fresh(phase);
    match variant {
        1 => m.seats[0].career_id = Some(2),
        2 => m.seats[0].eliminated = true,
        3 => {
            m.seats[0].daoyun_candidates = vec![27];
            m.seats[0].talent_candidates = vec![199];
        }
        _ => {}
    }
    m
}

#[test]
fn step_never_changes_phase_and_errors_are_atomic() {
    let actions = probe_actions();
    for phase in all_phases() {
        for variant in 0..4 {
            for seat in [0usize, 1, SEAT_COUNT] {
                for action in &actions {
                    let mut m = with_variant(phase, variant);
                    let before = m.clone();
                    let r = m.step(seat, action.clone());
                    assert_eq!(
                        m.phase, before.phase,
                        "step changed phase: {phase:?} {action:?} seat {seat}"
                    );
                    match r {
                        Err(_) => assert_eq!(
                            m, before,
                            "error path mutated state: {phase:?} v{variant} {action:?} seat {seat}"
                        ),
                        Ok(sr) => {
                            assert_eq!(sr.phase, m.phase);
                            assert_eq!(sr.done, m.phase == GamePhase::MatchEnd);
                            assert_eq!(sr.seat, seat);
                        }
                    }
                }
            }
        }
    }
}

fn representative(kind: ActionKind) -> GlobalAction {
    match kind {
        ActionKind::SelectCareer => GlobalAction::SelectCareer { career_id: 5 },
        ActionKind::SelectDaoyun => GlobalAction::SelectDaoyun { choice_index: 0 },
        ActionKind::SelectTalent => GlobalAction::SelectTalent { choice_index: 0 },
        ActionKind::Refine => GlobalAction::Refine { hand_index: 0 },
        ActionKind::RefineProduct => GlobalAction::RefineProduct { hand_index: 0 },
        ActionKind::Replace => GlobalAction::Replace { hand_index: 0 },
        ActionKind::Feed => GlobalAction::Feed {
            hand_index: 0,
            grid_index: 0,
        },
        ActionKind::Upgrade => GlobalAction::Upgrade {
            hand_index: 0,
            grid_index: 0,
        },
        ActionKind::SelectSwordEffect => GlobalAction::SelectSwordEffect {
            talent_id: 93,
            choice_index: 0,
        },
        ActionKind::FuseMemory => GlobalAction::FuseMemory {
            first: 0,
            second: 1,
        },
        ActionKind::PutInBottle => GlobalAction::PutInBottle {
            hand_index: 0,
            slot: 0,
        },
        ActionKind::TakeOutBottle => GlobalAction::TakeOutBottle { slot: 0 },
        ActionKind::MoveToGrid => GlobalAction::MoveToGrid {
            hand_index: 0,
            grid_index: 0,
        },
        ActionKind::MoveToHand => GlobalAction::MoveToHand { grid_index: 0 },
        ActionKind::SwapGrid => GlobalAction::SwapGrid {
            first: 0,
            second: 1,
        },
        ActionKind::SelectXianMo => GlobalAction::SelectXianMo { choice_index: 0 },
        ActionKind::SelectFuMoGrid => GlobalAction::SelectFuMoGrid {
            strategy_id: 5001,
            grid: 0,
            effect: None,
        },
        ActionKind::UseXianMo => GlobalAction::UseXianMo { strategy_id: 1001 },
        ActionKind::PickXianMoCard => GlobalAction::PickXianMoCard { choice_index: 0 },
        ActionKind::RefreshXianMoStrategy => {
            GlobalAction::RefreshXianMoStrategy { choice_index: 0 }
        }
        ActionKind::RefreshTalentOffer => GlobalAction::RefreshTalentOffer,
        ActionKind::RefreshDaoyunOffer => GlobalAction::RefreshDaoyunOffer,
        ActionKind::Ready => GlobalAction::Ready,
        ActionKind::Pass => GlobalAction::Pass,
    }
}

#[test]
fn mask_never_offers_phase_illegal_kinds() {
    for phase in all_phases() {
        for variant in 0..4 {
            for seat in [0usize, 1] {
                let kinds = with_variant(phase, variant).legal_actions(seat).unwrap();
                for kind in kinds {
                    let mut m = with_variant(phase, variant);
                    if let Err(GlobalError::WrongPhase { .. }) = m.step(seat, representative(kind)) {
                        panic!("mask offers phase-illegal kind: {phase:?} v{variant} {kind:?}")
                    }
                }
            }
        }
    }
}

const ALL_KINDS: [ActionKind; 20] = [
    ActionKind::SelectCareer,
    ActionKind::SelectDaoyun,
    ActionKind::SelectTalent,
    ActionKind::Refine,
    ActionKind::RefineProduct,
    ActionKind::Replace,
    ActionKind::Feed,
    ActionKind::Upgrade,
    ActionKind::SelectSwordEffect,
    ActionKind::FuseMemory,
    ActionKind::PutInBottle,
    ActionKind::TakeOutBottle,
    ActionKind::MoveToGrid,
    ActionKind::MoveToHand,
    ActionKind::SwapGrid,
    ActionKind::SelectXianMo,
    ActionKind::SelectFuMoGrid,
    ActionKind::UseXianMo,
    ActionKind::Ready,
    ActionKind::Pass,
];

/// Class fix for the bottle-mask omission: every kind the phase gate admits
/// must be offered by the mask, except documented sampling exceptions.
/// `Pass` is admitted everywhere but sampled selectively (a no-op); a taken
/// career hides `SelectCareer` (re-select always errors). Anything else
/// admitted-but-unmasked is the F1 bug shape and fails here.
#[test]
fn admitted_kinds_are_masked_except_documented() {
    for phase in all_phases() {
        if phase == GamePhase::MatchEnd {
            continue;
        }
        for variant in [0usize, 1] {
            let m = with_variant(phase, variant);
            let mask = m.legal_actions(0).unwrap();
            for kind in ALL_KINDS {
                if m.require_phase(&representative(kind)).is_err() {
                    continue;
                }
                if mask.contains(&kind) {
                    continue;
                }
                let documented = kind == ActionKind::Pass
                    || (kind == ActionKind::SelectCareer
                        && (phase == GamePhase::CareerSelect
                            || phase == GamePhase::Arrange)
                        && variant == 1)
                    || (matches!(
                        kind,
                        ActionKind::SelectXianMo
                            | ActionKind::SelectFuMoGrid
                            | ActionKind::UseXianMo
                    ) && m.config.season_mechanism != XIAN_MO_SEASON_MECHANISM);
                assert!(
                    documented,
                    "admitted but unmasked: {phase:?} v{variant} {kind:?}"
                );
            }
        }
    }
}

#[test]
fn arrange_mask_offers_bottle_actions() {
    let m = fresh(GamePhase::Arrange);
    let kinds = m.legal_actions(0).unwrap();
    assert!(kinds.contains(&ActionKind::PutInBottle));
    assert!(kinds.contains(&ActionKind::TakeOutBottle));
}

#[test]
fn advance_chain_is_exact_and_terminates() {
    let mut m = MatchState::new(config(11)).unwrap();
    let mut seen = vec![m.phase];
    while let Ok(p) = m.advance_phase() {
        seen.push(p);
        assert!(seen.len() < 40, "advance chain did not terminate");
    }
    assert_eq!(
        seen,
        vec![
            GamePhase::Lobby,
            GamePhase::CareerSelect,
            GamePhase::DaoyunSelect,
            GamePhase::TalentSelect,
            GamePhase::Arrange,
            GamePhase::Battle,
            GamePhase::RoundSettle,
            GamePhase::Arrange,
            GamePhase::Battle,
            GamePhase::RoundSettle,
            GamePhase::MatchEnd,
        ]
    );
    assert_eq!(m.round, 2);
}

#[test]
fn settle_round_edges_and_ready_reset() {
    for phase in all_phases() {
        if phase == GamePhase::RoundSettle {
            continue;
        }
        let mut m = fresh(phase);
        let before = m.clone();
        assert!(
            matches!(m.settle_round(), Err(GlobalError::WrongPhase { .. })),
            "settle accepted outside RoundSettle: {phase:?}"
        );
        assert_eq!(m, before);
    }
    let mut m = fresh(GamePhase::RoundSettle);
    m.seats[0].ready = true;
    m.settle_round().unwrap();
    assert_eq!((m.phase, m.round), (GamePhase::Arrange, 2));
    assert!(m.seats.iter().all(|s| !s.ready));
    let mut m = fresh(GamePhase::RoundSettle);
    m.round = 2;
    m.settle_round().unwrap();
    assert_eq!(m.phase, GamePhase::MatchEnd);
}

#[test]
fn match_end_is_absorbing() {
    for action in probe_actions() {
        let mut m = fresh(GamePhase::MatchEnd);
        let before = m.clone();
        assert!(m.step(0, action).is_err());
        assert_eq!(m, before);
    }
    let mut m = fresh(GamePhase::MatchEnd);
    let before = m.clone();
    assert!(m.advance_phase().is_err());
    assert!(m.settle_round().is_err());
    assert_eq!(m, before);
    assert!(m.legal_actions(0).unwrap().is_empty());
}

#[test]
fn stream_seeds_are_isolated() {
    assert_ne!(
        stream_seed(11, 0, 1, "mutate:0"),
        stream_seed(11, 1, 1, "mutate:0")
    );
    assert_ne!(stream_seed(11, 0, 1, "draw"), stream_seed(11, 0, 2, "draw"));
    let mut seen = std::collections::HashSet::new();
    for seat in 0..8usize {
        for round in 1..=3u32 {
            for purpose in ["draw", "talent", "pool", "mutate:0", "initiative", "daoyun"] {
                assert!(
                    seen.insert(stream_seed(11, seat, round, purpose)),
                    "seed collision"
                );
            }
        }
    }
}

fn mutate_cards() -> crate::cards::CardTable {
    crate::cards::CardTable::parse(r#"[
  {"id": 9000001, "name": "mutant-a", "subcategory": {"value": 5}, "level": {"value": 1}, "hidden": true},
  {"id": 9000002, "name": "mutant-b", "subcategory": {"value": 5}, "level": {"value": 1}, "hidden": true},
  {"id": 9020001, "name": "mutant-a-tier2"},
  {"id": 9020002, "name": "mutant-b-tier2"}
]"#).unwrap()
}

/// Settle-time growth mutation must draw from each seat's own stream.
/// Pre-fix all seats shared `(seed, 0, round, mutate:pos)` and mutated
/// identically; fixed seed 11 makes the divergence exact, not statistical.
#[test]
fn settle_mutation_uses_per_seat_streams() {
    let mut m = MatchState::new(config(11)).unwrap();
    m.cards = Some(mutate_cards().into());
    m.seats[0].hand = vec![9_010_006];
    m.seats[1].hand = vec![9_010_006];
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_ne!(
        m.seats[0].hand, m.seats[1].hand,
        "seats mutated identically: shared stream"
    );
    assert!(m.seats[0].hand[0] == 9_020_001 || m.seats[0].hand[0] == 9_020_002);
    assert!(m.seats[1].hand[0] == 9_020_001 || m.seats[1].hand[0] == 9_020_002);
}

fn observed() -> MatchState {
    let mut m = MatchState::new(config(11)).unwrap();
    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![101, 102];
    m.seats[1].hand = vec![201, 202, 203];
    m.seats[1].talents = vec![19];
    m.seats[1].daoyun_candidates = vec![27];
    m.seats[1].talent_candidates = vec![199];
    m
}

/// Observation isolation: another seat's private fields never leak into my
/// observation, and every public field does (positive control). `hand_count`
/// is public by design, hand contents are not.
#[test]
fn observation_hides_private_fields() {
    let base = observed().observation(0).unwrap();
    type StateMutator = (&'static str, Box<dyn Fn(&mut MatchState)>);
    let mut privates: Vec<StateMutator> = vec![
        (
            "profile.career",
            Box::new(|m| m.seats[1].profile.career_id = 99),
        ),
        ("seat.round", Box::new(|m| m.seats[1].round = 9)),
        ("exp", Box::new(|m| m.seats[1].exp = 99)),
        (
            "hand-contents",
            Box::new(|m| m.seats[1].hand = vec![301, 302, 303]),
        ),
        ("ready", Box::new(|m| m.seats[1].ready = true)),
        ("chance", Box::new(|m| m.seats[1].chance = 99)),
        ("talents", Box::new(|m| m.seats[1].talents = vec![104, 105])),
        (
            "daoyun_candidates",
            Box::new(|m| m.seats[1].daoyun_candidates = vec![1, 2]),
        ),
        (
            "talent_candidates",
            Box::new(|m| m.seats[1].talent_candidates = vec![3]),
        ),
        (
            "selected_daoyun",
            Box::new(|m| m.seats[1].selected_daoyun = vec![7]),
        ),
        ("dao_yun", Box::new(|m| m.seats[1].dao_yun = 7)),
        (
            "daoyun_owed",
            Box::new(|m| m.seats[1].daoyun_owed = vec![8]),
        ),
        ("extra_max_hp", Box::new(|m| m.seats[1].extra_max_hp = 9)),
        (
            "physique_noheal",
            Box::new(|m| m.seats[1].physique_noheal = 9),
        ),
        (
            "life_lock_used",
            Box::new(|m| m.seats[1].life_lock_used = true),
        ),
        (
            "innate_element",
            Box::new(|m| m.seats[1].innate_element = Some("fire".into())),
        ),
        (
            "curiosity_triggers",
            Box::new(|m| m.seats[1].curiosity_triggers = 9),
        ),
        (
            "sword_embryo",
            Box::new(|m| m.seats[1].sword_embryo_choices = vec![(93, 1)]),
        ),
        ("refine_count", Box::new(|m| m.seats[1].refine_count = 9)),
        ("wood_body", Box::new(|m| m.seats[1].wood_body_extra_hp = 9)),
        (
            "blood_damage",
            Box::new(|m| m.seats[1].blood_damage_counter = 9),
        ),
        (
            "loss_chance",
            Box::new(|m| m.seats[1].loss_chance_counter = 2),
        ),
        (
            "blood_loss",
            Box::new(|m| m.seats[1].blood_loss_counter = 9),
        ),
        (
            "nourish",
            Box::new(|m| m.seats[1].nourish_accumulated_life = 9),
        ),
        ("bottle", Box::new(|m| m.seats[1].bottle_cards = [5, 0, 0])),
        (
            "first_replace_free",
            Box::new(|m| m.seats[1].first_replace_free = true),
        ),
        (
            "jiangsha_used",
            Box::new(|m| m.seats[1].jiangsha_used = true),
        ),
        (
            "extra_draw",
            Box::new(|m| m.seats[1].extra_draw_per_round = 9),
        ),
        ("wujian", Box::new(|m| m.seats[1].wujian_cards = [6, 0, 0])),
        (
            "perms",
            Box::new(|m| {
                m.seats[1].perms.insert("10008".into(), 3);
            }),
        ),
    ];
    for (name, mutate) in privates.drain(..) {
        let mut m = observed();
        mutate(&mut m);
        assert_eq!(
            m.observation(0).unwrap(),
            base,
            "private field leaked: {name}"
        );
    }
    let mut publics: Vec<StateMutator> = vec![
        (
            "character",
            Box::new(|m| m.seats[1].profile.character_id = 1_000_002),
        ),
        ("career_id", Box::new(|m| m.seats[1].career_id = Some(3))),
        ("level", Box::new(|m| m.seats[1].level = 5)),
        ("life", Box::new(|m| m.seats[1].life = 55)),
        ("grid", Box::new(|m| m.seats[1].grid = vec![11, 0, 0])),
        ("hand_count", Box::new(|m| m.seats[1].hand = vec![301, 302])),
        ("eliminated", Box::new(|m| m.seats[1].eliminated = true)),
        ("placement", Box::new(|m| m.seats[1].placement = Some(4))),
    ];
    for (name, mutate) in publics.drain(..) {
        let mut m = observed();
        mutate(&mut m);
        assert_ne!(
            m.observation(0).unwrap(),
            base,
            "public field invisible: {name}"
        );
    }
    assert_eq!(observed().observation(0).unwrap().own_hand, vec![101, 102]);
}

#[test]
fn table_gated_actions_fail_closed_without_tables() {
    let unmodeled = [
        GlobalAction::Refine { hand_index: 0 },
        GlobalAction::RefineProduct { hand_index: 0 },
        GlobalAction::Replace { hand_index: 0 },
        GlobalAction::Feed {
            hand_index: 0,
            grid_index: 0,
        },
        GlobalAction::Upgrade {
            hand_index: 0,
            grid_index: 0,
        },
        GlobalAction::FuseMemory {
            first: 0,
            second: 1,
        },
        GlobalAction::SelectSwordEffect {
            talent_id: 93,
            choice_index: 0,
        },
        GlobalAction::PutInBottle {
            hand_index: 0,
            slot: 0,
        },
        GlobalAction::TakeOutBottle { slot: 0 },
    ];
    for action in unmodeled {
        let mut m = fresh(GamePhase::Arrange);
        if matches!(action, GlobalAction::TakeOutBottle { .. }) {
            m.seats[0].bottle_cards[0] = 7000036;
        }
        assert!(
            matches!(m.step(0, action.clone()), Err(GlobalError::Unmodeled(_))),
            "not fail-closed without tables: {action:?}"
        );
    }
}

fn empty_pool() -> crate::card_pool::CardPool {
    crate::card_pool::CardPool::from_entries(vec![], 11)
}

#[test]
fn rejected_career_does_not_initialize_the_pool() {
    let mut m = fresh(GamePhase::CareerSelect);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    let pool = crate::card_pool::CardPool::from_card_configs(&path, 2_000_004, 11).unwrap();
    m.pools = vec![Some(pool)];
    let before = serde_json::to_value(&m.pools).unwrap();
    assert!(matches!(
        m.step(0, GlobalAction::SelectCareer { career_id: 0 }),
        Err(GlobalError::IllegalAction(_))
    ));
    assert_eq!(serde_json::to_value(&m.pools).unwrap(), before);
}

/// Selections require their tables: without them the grant cannot be
/// computed, so the step fails closed instead of recording a selection
/// with a dropped grant. Each case also succeeds with a minimal fixture
/// to prove the gate is about setup, not a blanket rejection.
#[test]
fn selections_require_tables() {
    let mut m = fresh(GamePhase::CareerSelect);
    assert!(matches!(
        m.step(0, GlobalAction::SelectCareer { career_id: 5 }),
        Err(GlobalError::Unmodeled(_))
    ));
    assert_eq!(m.seats[0].career_id, None);
    m.pools = vec![Some(empty_pool())];
    m.step(0, GlobalAction::SelectCareer { career_id: 5 })
        .unwrap();
    assert_eq!(m.seats[0].career_id, Some(5));

    let mut m = fresh(GamePhase::DaoyunSelect);
    m.seats[0].daoyun_candidates = vec![27, 100];
    assert!(matches!(
        m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 }),
        Err(GlobalError::Unmodeled(_))
    ));
    assert!(m.seats[0].selected_daoyun.is_empty());
    m.pools = vec![Some(empty_pool())];
    m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].selected_daoyun, vec![27]);

    let mut m = fresh(GamePhase::DaoyunSelect);
    m.seats[0].daoyun_candidates = vec![100];
    assert!(matches!(
        m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 }),
        Err(GlobalError::Unmodeled(_))
    ));
    m.cards = Some(mutate_cards().into());
    m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].selected_daoyun, vec![100]);
    assert!(m.seats[0].hand.contains(&100));

    let mut m = fresh(GamePhase::TalentSelect);
    m.seats[0].talent_candidates = vec![66, 9];
    assert!(matches!(
        m.step(0, GlobalAction::SelectTalent { choice_index: 1 }),
        Err(GlobalError::Unmodeled(_))
    ));
    assert!(m.seats[0].talents.is_empty());
    m.talents = Some(crate::talents::TalentTable::default().into());
    m.step(0, GlobalAction::SelectTalent { choice_index: 1 })
        .unwrap();
    assert_eq!(m.seats[0].talents, vec![9]);
    assert_eq!(m.seats[0].level, 2);
}

#[test]
fn play_round_progresses_without_tables() {
    let mut m = MatchState::new(config(11)).unwrap();
    m.phase = GamePhase::Arrange;
    let plans = vec![SeatPlan::default(); SEAT_COUNT];
    let report = m.play_round(&plans).unwrap();
    assert_eq!(report.round, 1);
    assert_eq!((m.phase, m.round), (GamePhase::Arrange, 2));
}

#[test]
fn memory_fuse_wave_exclusivity_is_atomic() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(21)).unwrap();
    m.attach(&mut tables).unwrap();
    m.phase = GamePhase::Arrange;
    let open = vec![SeatPlan::default(); SEAT_COUNT];
    m.begin_round_economy(&open).unwrap();
    let hand_before = m.seats[0].hand.clone();
    let exp_before = m.seats[0].exp;
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].memory_fuse = Some([101, 102]);
    plans[0].feed = true;
    assert!(plans[0].conflicts_with_memory_fuse());
    m.apply_replace_wave(&plans).unwrap();
    assert_eq!(m.seats[0].hand, hand_before);
    assert_eq!(m.seats[0].exp, exp_before);
    assert!(m.pending_round_invalid > 0);
}

#[test]
fn xianmo_menu_single_consumption_and_settle_resets_replace_count() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(22);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.phase = GamePhase::Arrange;
    m.seats[0].chance = 3;
    m.seats[0].hand = vec![4_000_001];

    // Replace updates BUFF_REPLACE_COUNT ("10000"), cleared on settle_round.
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].perms.get("10000"), Some(&1));

    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: m.round as i64,
        pendings: vec![2001, 2002],
        selected: 0,
    }];
    m.step(0, GlobalAction::SelectXianMo { choice_index: 0 })
        .unwrap();
    let snapshot = m.clone();
    let second = m.step(0, GlobalAction::SelectXianMo { choice_index: 1 });
    assert!(second.is_err());
    assert_eq!(m, snapshot, "double SelectXianMo must leave state untouched");

    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert!(!m.seats[0].perms.contains_key("10000"));
}
