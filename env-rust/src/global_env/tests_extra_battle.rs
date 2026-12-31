#[test]
fn battle_report_first_seat_tracks_native_initiative() {
    if !real_initiative_enabled() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .env("YIXIAN_REAL_INITIATIVE", "1")
            .args([
                "--exact",
                "global_env::tests::extra::battle_report_first_seat_tracks_native_initiative",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }

    let mut initial = MatchState::new(config(77)).unwrap();
    initial.phase = GamePhase::Arrange;
    let pair = initial.clone().pair_current_round().unwrap().remove(0);
    let plans = vec![SeatPlan::default(); SEAT_COUNT];
    for first_seat in [pair.p1, pair.p2] {
        let mut m = initial.clone();
        m.seats[first_seat].exp = 100;
        let report = m.finish_round(&plans).unwrap();
        let battle = report
            .battles
            .iter()
            .find(|b| (b.p1, b.p2) == (pair.p1, pair.p2))
            .unwrap();
        assert!(!battle.failed, "{}", battle.error);
        assert_eq!(battle.first_seat, first_seat);
        assert_eq!(serde_json::to_value(battle).unwrap()["firstSeat"], first_seat);
    }
}

#[test]
fn matchmaker_pairing_and_mirror_ghost_battle_isolation() {
    let mut m = MatchState::new(config(77)).unwrap();
    m.phase = GamePhase::Battle;
    for s in &mut m.seats {
        s.grid = vec![20000, 0, 0];
    }
    let pairs = m.pair_current_round().unwrap();
    assert_eq!(pairs.len(), 4);
    assert!(pairs.iter().all(|p| !p.is_mirror));

    m.seats[7].eliminated = true;

    let battle_results = m.run_round_battles().unwrap();
    assert_eq!(battle_results.len(), 4);

    let mirror = battle_results.iter().find(|(p, _)| p.is_mirror).unwrap();
    let ghost_seat = mirror.0.p2;
    let lone_seat = mirror.0.p1;
    assert_ne!(lone_seat, ghost_seat);
}

#[test]
fn resonance_113_wins_ties_and_adds_speed_only_from_round_eight() {
    let mut m = MatchState::new(config(886)).unwrap();
    m.seats[0].exp = 20;
    m.seats[1].exp = 20;
    m.seats[1].talent_resonance_id = Some(113);
    let first = |m: &MatchState| m.resolve_first_side_with(&m.seats[0], &[], &m.seats[1], &[], true);
    use yixian_engine::PlayerSide::{P1, P2};
    m.round = 7;
    assert_eq!(first(&m), P2);
    m.seats[0].exp += 3;
    assert_eq!(first(&m), P1);
    m.round = 8;
    assert_eq!(first(&m), P2);
    m.seats[1].perms.insert("369".to_string(), 3);
    m.seats[0].exp += 1;
    assert_eq!(first(&m), P1);
    m.seats[0].talent_resonance_id = Some(113);
    m.seats[0].exp = 20;
    assert_eq!(first(&m), P1);
}

#[test]
fn resolve_first_side_uses_exp_plus_speed_and_breaks_ties() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(886)).unwrap();
    m.attach(&mut tables).unwrap();
    m.round = 4;
    m.seats[0].exp = 20;
    m.seats[1].exp = 22;
    assert_eq!(
        m.resolve_first_side_with(&m.seats[0], &[], &m.seats[1], &[], true),
        yixian_engine::PlayerSide::P2
    );
    m.seats[0].perms.insert("10012".to_string(), 3);
    assert_eq!(
        m.resolve_first_side_with(&m.seats[0], &[], &m.seats[1], &[], false),
        yixian_engine::PlayerSide::P1
    );
    m.seats[1].exp = 23;
    assert_eq!(
        m.resolve_first_side_with(&m.seats[0], &[], &m.seats[1], &[], true),
        yixian_engine::PlayerSide::P1
    );
    assert_eq!(
        m.resolve_first_side_with(&m.seats[0], &[], &m.seats[1], &[], false),
        yixian_engine::PlayerSide::P2
    );
}

#[test]
fn exact_battle_loss_sets_absolute_life_and_flags() {
    let mut m = MatchState::new(config(101)).unwrap();
    m.seats[1].life = 100;
    let dealt = m.apply_exact_battle_loss(1, 88, 12, None, false).unwrap();
    assert_eq!(dealt, 12);
    assert_eq!(m.seats[1].life, 88);
    assert!(!m.seats[1].eliminated);
    let dealt = m.apply_exact_battle_loss(1, 0, 0, None, true).unwrap();
    assert_eq!(dealt, 0);
    assert!(m.seats[1].jiangsha_used);
    assert_eq!(m.seats[1].life, 0);
    assert!(m.seats[1].eliminated);
}

#[test]
fn role_bottle_keeps_empty_slots_ahead_of_later_elements() {
    let mut cfg = config(199);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(3_000_006, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    for slots in [[0, 7_000_029, 0], [0, 0, 7_000_109], [7_000_036, 0, 7_000_029]] {
        m.seats[0].bottle_cards = slots;
        let f = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
        assert_eq!(f.players.p1.talent_card_params["199"], slots);
        run_replay_fixture(&f).unwrap();
    }
}

#[test]
fn role_scales_apply_on_a_win_and_wait_for_an_eligible_card() {
    let mut cfg = config(27);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_003, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    m.seats[0].talents.push(27);
    m.seats[0].life = 4;
    m.seats[0].grid = vec![10_015, 0, 0];
    m.apply_win(0, Some(4), None);
    assert_eq!(m.preparation_counters(&m.seats[0])["27"], 1);
    m.seats[0].grid = vec![1_000_001, 16, 10_015];
    m.apply_win(0, Some(4), None);
    assert_eq!(m.seats[0].grid, [1_000_001, 10_016, 10_015]);
    assert_eq!(m.preparation_counters(&m.seats[0])["27"], 0);
    m.apply_win(0, Some(4), None);
    assert_eq!(m.seats[0].grid[0], 1_000_001);
}

#[test]
fn role_nourish_counts_upgraded_elements_and_replaces_the_opening_talent() {
    let mut cfg = config(133);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(3_000_003, 1).unwrap();
    cfg.max_rounds = 20;
    let mut m = attached_economy_match(cfg);
    m.seats[0].talents = vec![133, 98];
    m.seats[0].nourish_accumulated_life = 14;
    m.seats[0].grid = vec![7_010_001, 7_000_002, 7_020_021];
    let exp = m.seats[0].exp;
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[0].talents, [134, 98]);
    assert_eq!((m.seats[0].life, m.seats[0].exp), (102, exp + 3));
    assert!(!m.seats[0].perms.contains_key("10021"));
    let f = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
    assert_eq!(f.players.p1.talent_temp_datas["133"], 16);
    assert!(f.players.p1.talents.contains(&134));
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[0].life, 102);
}

#[test]
fn role_five_elements_draws_one_per_element_in_cycle_order() {
    let mut cfg = config(83);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(3_000_001, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    m.seats[0].level = 5;
    m.seats[0].talents.push(83);
    m.seats[0].life = 8;
    m.seats[0].hand.clear();
    m.seats[0].exp = 54;
    m.pools[0].as_mut().unwrap().unlock(3, None, 5);
    m.apply_exact_battle_loss(0, 1, 7, Some(83), false).unwrap();
    assert_eq!(m.seats[0].exp, 49);
    assert_eq!(m.seats[0].hand.len(), 5);
    let cards = m.cards.as_ref().unwrap();
    for (&card, name) in m.seats[0].hand.iter().zip(["木灵", "火灵", "土灵", "金灵", "水灵"]) {
        assert!(cards.get(card).unwrap().name.contains(name));
        assert!(cards.realm(card) >= 4);
    }
}

#[test]
fn role_recorded_speed_is_not_a_second_copy_of_the_character_bonus() {
    let mut m = attached_economy_match(config(178));
    for (id, round, expected) in [(178, 2, 3), (178, 3, 0), (270, 2, 3), (191, 3, 8)] {
        m.seats[0].talents = vec![id];
        m.seats[0].hand = vec![1_000_001; 9];
        m.seats[0].perms.clear();
        assert_eq!(m.seat_speed_for(&m.seats[0], &[], round), expected);
        m.seats[0].perms.insert("369".into(), expected);
        assert_eq!(m.seat_speed_for(&m.seats[0], &[], round), expected);
    }
}

#[test]
fn role_preparation_remainders_round_trip_to_the_fighter() {
    let mut m = attached_economy_match(config(151));
    let s = &mut m.seats[0];
    s.talents = vec![18, 29, 89, 129, 151, 204];
    s.first_replace_free = true;
    s.refine_count = 17;
    s.wood_body_extra_hp = 6;
    s.curiosity_triggers = 3;
    s.loss_chance_counter = 5;
    s.fanqu_skipped_exp = 13;
    let chance = s.chance;
    m.apply_life_damage(0, 8).unwrap();
    assert_eq!(m.seats[0].chance, chance + 2);
    let f = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
    for (id, value) in [("18", 1), ("29", 1), ("89", 6), ("129", 6), ("151", 1), ("204", 13)] {
        assert_eq!(f.players.p1.talent_temp_datas[id], value);
    }
}

#[test]
fn exact_battle_loss_applies_survival_rewards() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut m = MatchState::new(config(102)).unwrap();
    m.talents = Some(
        crate::talents::TalentTable::load(
            &root.join("..").join(crate::tables::TALENT_ARCHIVE),
        )
        .unwrap()
        .into(),
    );
    for (seat, tid, ai, cost) in [(3, 65, true, 0), (4, 83, true, 0),
                                  (5, 65, false, 1), (6, 83, false, 5)] {
        let s = &mut m.seats[seat];
        s.replay_ai = ai;
        s.exp = 43;
        s.life = 20;
        s.talents = vec![tid];
        s.hand.clear();
        m.apply_exact_battle_loss(seat, 1, 19, Some(tid), false).unwrap();
        let s = &m.seats[seat];
        assert_eq!((s.life, s.exp), (1, 43 - cost));
        assert_eq!(s.survival_used, [tid]);
        assert_eq!(s.hand.contains(&12), tid == 65 && !ai);
    }
    m.seats[1].replay_ai = true;
    m.seats[1].talents = vec![7];
    m.seats[1].life = 20;
    let chance0 = m.seats[1].chance;
    m.apply_exact_battle_loss(1, 1, 19, Some(7), false).unwrap();
    assert_eq!(m.seats[1].life, 1);
    assert_eq!(m.seats[1].survival_used, vec![7]);
    assert!(m.seats[1].chance > chance0);
    m.seats[2].talents = vec![154];
    m.seats[2].life = 30;
    m.apply_exact_battle_loss(2, 1, 29, Some(154), false)
        .unwrap();
    assert_eq!(m.seats[2].extra_max_hp, 4);
    assert_eq!(m.seats[2].perms.get("10024"), Some(&4));
}

#[test]
fn round_battles_consume_engine_life_ends() {
    let mut m = MatchState::new(config(103)).unwrap();
    m.phase = GamePhase::Battle;
    for s in &mut m.seats {
        s.grid = vec![20000, 0, 0];
    }
    let results = m.run_round_battles().unwrap();
    assert!(!results.is_empty());
    assert!(results.iter().any(|(_, s)| s.final_life.is_some()));
    for (pair, summary) in &results {
        let (Some(ends), Some(detail)) = (&summary.final_life, &summary.life_detail) else {
            continue;
        };
        let p1_won = summary.winner_side == yixian_engine::PlayerSide::P1;
        let (loser, winner, loser_end, winner_end) = if p1_won {
            (pair.p2, pair.p1, ends.p2, ends.p1)
        } else {
            (pair.p1, pair.p2, ends.p1, ends.p2)
        };
        if detail.survival_talent.is_some() {
            assert_eq!(loser_end, 1);
        }
        let expected_loser = if detail.survival_talent.is_none() && loser_end <= 0 {
            0
        } else {
            loser_end
        };
        if !pair.is_mirror {
            assert_eq!(m.seats[loser].life, expected_loser);
            assert_eq!(m.seats[winner].life, winner_end);
        } else {
            assert_eq!(
                m.seats[pair.p1].life,
                if p1_won { winner_end } else { expected_loser }
            );
        }
    }
}

fn settle_side(played: Vec<(i64, i64)>, jms: i64) -> yixian_engine::SideEndIntents {
    settle_side_doubled(played, Vec::new(), jms)
}

fn settle_side_doubled(
    played: Vec<(i64, i64)>,
    doubled: Vec<(i64, i64)>,
    jms: i64,
) -> yixian_engine::SideEndIntents {
    let (bases, stars): (Vec<i64>, Vec<i64>) = played.into_iter().unzip();
    let (dbases, dstars): (Vec<i64>, Vec<i64>) = doubled.into_iter().unzip();
    yixian_engine::SideEndIntents {
        played_base_ids: bases,
        played_card_stars: stars,
        doubled_effect_base_ids: dbases,
        doubled_effect_stars: dstars,
        jin_mao_shu_draws: jms,
        san_wei_huan_replace: 0,
        card_rewards: None,
        end_debuff_stacks: 0,
        end_anima: 0,
        end_hexagram: 0,
        end_7011_neighbor_mask: 0,
        end_7110_upgrades: 0,
        end_physique: 0,
        physique_cap_gain: 0,
        permanent_changes: Vec::new(),
        end_deck_ids: Vec::new(),
    }
}

fn settle_table() -> crate::cards::CardTable {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared/data/original-card-configs.json");
    crate::cards::CardTable::load(&path).unwrap()
}

#[test]
fn executed_rewards_pay_once_and_mouse_never_downgrades_the_draw() {
    use crate::card_pool::{CardPool, PoolEntry};
    let mut m = MatchState::new(config(23)).unwrap();
    m.cards = Some(settle_table().into());
    let sect = m.seats[0].profile.character_id / 1_000_000;
    let card = |id: i64, realm, sect| PoolEntry {
        name: id.to_string().into(), card_id: id, min_realm: realm,
        sect: Some(sect), career: None, remaining: 1, owner: None,
    };
    m.pools = vec![Some(CardPool::from_entries(vec![
        card(1_000_001, 1, sect), card(1_000_045, 5, sect), card(4_000_045, 5, sect + 1),
    ], 23))];
    let s = &mut m.seats[0];
    s.grid = vec![432, 434, 2_010_005];
    s.level = 5;
    s.hand.clear();
    let before = (s.extra_max_hp, s.chance, s.exp);
    let mut side = settle_side_doubled(vec![(432, 0), (434, 0)], vec![(434, 0)], 0);
    side.san_wei_huan_replace = 2;
    side.card_rewards = Some(yixian_engine::CardRewards {
        permanent_hp: 5, exchanges: 1, realm_draws: 2, copies: 2,
    });
    m.apply_battle_end_intents(0, &side, true);
    let s = &m.seats[0];
    assert!(s.hand.is_empty());
    assert_eq!((s.extra_max_hp, s.chance, s.exp), before);
    m.apply_battle_end_intents(0, &side, false);
    let s = &m.seats[0];
    assert_eq!((s.extra_max_hp, s.chance, s.exp), (before.0 + 5, before.1 + 3, before.2 - 4));
    assert_eq!(s.hand, [1_000_045, 2_000_005, 2_000_005]);
}

#[test]
fn settle_plan_lingtian_star_params_and_mouse_draws() {
    let table = settle_table();
    let side = settle_side(vec![(9_000_015, 2), (432, 0)], 2);
    let plan = MatchState::plan_settle(Some(&table), &[9_000_015 + 20_000, 432], &side);
    assert_eq!(plan.exp_pay, 3);
    assert_eq!(plan.grants, 2);
    assert_eq!(plan.draws, 3);
    assert_eq!(plan.copies, 0);
}

#[test]
fn settle_plan_space_field_passive_pays_even_when_unplayed() {
    let table = settle_table();
    let grid = [1_000_001, 9_010_015, 9_020_015];
    let unplayed = settle_side(vec![(1_000_001, 0)], 0);
    let plan = MatchState::plan_settle(Some(&table), &grid, &unplayed);
    assert_eq!((plan.exp_pay, plan.grants, plan.field_grants_before_repeats), (3, 3, 3));

    let partial = settle_side_doubled(vec![(9_000_015, 1)], vec![(9_000_015, 1)], 0);
    let plan = MatchState::plan_settle(Some(&table), &grid, &partial);
    assert_eq!((plan.exp_pay, plan.grants, plan.field_grants_before_repeats), (4, 4, 3));
}

#[test]
fn settle_plan_dream_field_needs_one_star_normal() {
    let table = settle_table();
    let side = settle_side(vec![(350, 0)], 0);
    let gated = MatchState::plan_settle(Some(&table), &[1_010_001], &side);
    assert_eq!((gated.copies, gated.exp_pay), (0, 0));
    let open = MatchState::plan_settle(Some(&table), &[1_000_001], &side);
    assert_eq!((open.copies, open.exp_pay), (1, 1));
}

#[test]
fn dream_field_copies_unplayed_slots_once_and_only_regular_grade_one_sources() {
    let mut m = MatchState::new(config(23)).unwrap();
    m.cards = Some(settle_table().into());
    for source in [1_000_001, 3_000_011, 4_000_045] {
        m.seats[0].grid = vec![350, source, 350, 0, 7_000_087, 1_010_001, 180];
        m.seats[0].exp = 10;
        m.seats[0].hand.clear();
        let side = settle_side_doubled(vec![(350, 0)], vec![(350, 0)], 0);
        m.apply_battle_end_intents(0, &side, false);
        assert_eq!(m.seats[0].exp, 8);
        assert_eq!(m.seats[0].hand.iter().filter(|&&id| id == source).count(), 2);
    }
    let unplayed = settle_side(vec![], 0);
    let plan = MatchState::plan_settle(m.cards.as_deref(), &[350, 434, 1_010_001, 286], &unplayed);
    assert_eq!((plan.exp_pay, plan.copies), (0, 0));
    let plan = MatchState::plan_settle(m.cards.as_deref(), &[350, 3_000_011], &unplayed);
    assert_eq!((plan.exp_pay, plan.copies), (1, 1));
}

#[test]
fn formation_seals_and_cauldron_are_gifts_even_before_the_first_play() {
    let mut c = config(23);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c).unwrap();
    let table = settle_table();
    let herbs = table.cauldron_refinables(10);
    assert_eq!(herbs.len(), 13);
    assert!(herbs.contains(&2_020_006) && herbs.contains(&9_020_014));
    m.cards = Some(table.into());
    m.seats[0].grid = vec![180, 7_000_087, 7_010_087, 7_020_087, 7_030_087, 7_040_087];
    m.seats[0].exp = 10;
    m.seats[0].hand = vec![180, 7_040_087];
    let side = settle_side(vec![], 0);
    m.apply_battle_end_intents(0, &side, true);
    assert_eq!(m.seats[0].hand.len(), 2);
    m.apply_battle_end_intents(0, &side, false);
    assert_eq!(m.seats[0].exp, 8);
    assert_eq!(m.seats[0].hand.len(), 6);
    let seals = [7_000_003, 7_000_009, 7_000_011, 7_000_001, 7_000_006];
    assert!(m.seats[0].hand[2..4].iter().all(|id| seals.contains(id)));
    assert!(m.seats[0].hand[4..6].iter().all(|id| herbs.contains(id)));
    let mut changed = settle_side(vec![(180, 0)], 0);
    changed.permanent_changes = vec![(0, 180, 286), (4, 7_030_087, 286)];
    m.apply_battle_end_intents(0, &changed, false);
    assert_eq!(m.seats[0].exp, 7);
    assert_eq!(m.seats[0].hand.len(), 7);
    assert!(seals.contains(&m.seats[0].hand[6]));
}

#[test]
fn element_field_prefers_first_element_then_spends_only_eligible_stock() {
    let mut m = MatchState::new(config(23)).unwrap();
    m.cards = Some(settle_table().into());
    m.seats[0].level = 4;
    m.seats[0].grid = vec![0, 1_000_001, 7_000_030, 7_000_003, 20_202];
    m.seats[0].hand = vec![10_202];
    m.seats[0].exp = 10;
    let entry = |card_id: i64, min_realm: i64| crate::card_pool::PoolEntry {
        name: card_id.to_string().into(), card_id, sect: Some(3), career: None,
        min_realm, remaining: 1, owner: None,
    };
    m.pools = vec![Some(crate::card_pool::CardPool::from_entries(vec![
        entry(7_000_003, 1), entry(7_000_006, 1), entry(7_000_057, 5),
        entry(7_010_006, 1), entry(7_000_087, 1),
    ], 23))];
    let side = settle_side_doubled(vec![(202, 2)], vec![(202, 2)], 0);
    m.apply_battle_end_intents(0, &side, false);
    assert_eq!(m.seats[0].hand, [10_202, 7_000_006, 7_000_003]);
    assert_eq!(m.seats[0].exp, 7);
    assert_eq!(m.pools[0].as_ref().unwrap().remaining_total(), 3);
    let plan = MatchState::plan_settle(m.cards.as_deref(), &[202, 10_202, 20_202], &side);
    assert_eq!((plan.exp_pay, plan.element_draws), (6, 6));
}

#[test]
fn parrot_caps_the_copy_instead_of_filtering_the_source_star() {
    let mut m = MatchState::new(config(23)).unwrap();
    m.cards = Some(settle_table().into());
    let side = settle_side(vec![(434, 1)], 0);
    for (source, copied) in [(10_010_004, 10_000_004), (2_010_005, 2_000_005), (4_000_045, 4_000_045)] {
        m.seats[0].grid = vec![10434, source, 0];
        m.seats[0].hand.clear();
        m.seats[0].exp = 4;
        m.apply_battle_end_intents(0, &side, false);
        assert_eq!(m.seats[0].exp, 2);
        assert_eq!(m.seats[0].hand, [copied, copied]);
    }
    let closed = MatchState::plan_settle(m.cards.as_deref(), &[0, 434, 10434, 286], &side);
    assert_eq!((closed.copies, closed.exp_pay), (0, 0));
    let both = settle_side(vec![(350, 0), (434, 0)], 0);
    let only_parrot = MatchState::plan_settle(m.cards.as_deref(), &[10_010_004], &both);
    assert_eq!((only_parrot.copies, only_parrot.exp_pay), (1, 1));
}

#[test]
fn permanent_card_changes_keep_the_slot_and_ignore_ghosts_or_unrelated_cards() {
    let mut m = MatchState::new(config(23)).unwrap();
    let grid = vec![42, 42, 322, 1_000_001, 0];
    m.seats[0].grid = grid.clone();
    let mut side = settle_side(Vec::new(), 0);
    side.permanent_changes = vec![
        (1, 42, 99_000_210),
        (2, 322, 286),
        (3, 1_000_001, 1_010_001),
        (0, 322, 286),
        (99, 322, 286),
    ];
    m.apply_battle_end_intents(0, &side, true);
    assert_eq!(m.seats[0].grid, grid);
    m.apply_battle_end_intents(0, &side, false);
    assert_eq!(m.seats[0].grid, [42, 99_000_210, 286, 1_010_001, 0]);
}

#[test]
fn settle_preserves_consumed_cards_and_empty_slots_while_paying_draws() {
    let mut m = MatchState::new(config(23)).unwrap();
    m.cards = Some(settle_table().into());
    m.pools = vec![
        Some(crate::card_pool::CardPool::from_entries(
            vec![crate::card_pool::PoolEntry {
                name: "t".into(),
                card_id: 1_000_001,
                sect: Some(2),
                career: None,
                min_realm: 1,
                remaining: 10,
                owner: None,
            }],
            23,
        )),
    ];
    let grid = vec![432, 0, 2_010_002, 1_000_001, 2_000_002, 0];
    m.seats[0].grid = grid.clone();
    m.seats[0].exp = 1;
    m.seats[0].hand = vec![7; 12];
    let side = settle_side(vec![(432, 0), (2_000_002, 1), (2_000_002, 0)], 1);
    m.apply_battle_end_intents(1, &side, true);
    assert!(m.seats[1].hand.is_empty());
    m.apply_battle_end_intents(0, &side, false);
    assert_eq!(m.seats[0].grid, grid);
    assert_eq!(m.seats[0].exp, 0);
    assert_eq!(m.seats[0].hand.len(), 12);
    let side = settle_side(vec![(9_000_015, 0)], 0);
    m.apply_battle_end_intents(0, &side, false);
    assert_eq!(m.seats[0].hand.len(), 13);
    assert!(GROWTH_GRANT_POOL.contains(m.seats[0].hand.last().unwrap()));
    assert_eq!(m.seats[0].exp, -1);
}

#[test]
fn settle_doubled_copies_preserve_the_source_and_both_parrots() {
    let mut m = MatchState::new(config(23)).unwrap();
    m.cards = Some(settle_table().into());
    let grid = vec![1_000_001, 10434, 10434];
    m.seats[0].grid = grid.clone();
    m.seats[0].exp = 5;
    let side = settle_side_doubled(vec![(434, 1)], vec![(434, 1)], 0);
    let plan = MatchState::plan_settle(m.cards.as_deref(), &grid, &side);
    assert_eq!((plan.copies, plan.exp_pay), (4, 4));
    m.apply_battle_end_intents(0, &side, false);
    assert_eq!(m.seats[0].grid, grid);
    assert_eq!(m.seats[0].exp, 1);
    assert_eq!(m.seats[0].hand.len(), 4);
}

#[test]
fn use_xianmo_switch_and_active_via_step() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(11);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c.clone()).unwrap();
    m.attach(&mut tables).unwrap();
    assert!(m.legal_actions(0).unwrap().contains(&ActionKind::UseXianMo));
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![1001, 2001, 2002, 2],
        selected: 1001,
    }];
    m.seats[0].xian_mo.temp_datas.insert(1001, 0);
    m.seats[0].xian_mo.counters.insert(1001, 0);
    m.step(0, GlobalAction::UseXianMo { strategy_id: 1001 })
        .unwrap();
    assert_eq!(m.seats[0].xian_mo.temp_datas.get(&1001), Some(&1));
    m.step(0, GlobalAction::UseXianMo { strategy_id: 1001 })
        .unwrap();
    assert_eq!(m.seats[0].xian_mo.temp_datas.get(&1001), Some(&0));
    let before = m.seats[0].clone();
    assert!(matches!(
        m.step(0, GlobalAction::UseXianMo { strategy_id: 2001 }),
        Err(GlobalError::IllegalAction(_))
    ));
    assert_eq!(m.seats[0], before);
    assert!(matches!(
        m.step(0, GlobalAction::UseXianMo { strategy_id: 10002 }),
        Err(GlobalError::IllegalAction(_))
    ));
    assert_eq!(m.seats[0], before);
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![7119, 2001, 2002, 2],
        selected: 7119,
    }];
    m.seats[0].xian_mo.temp_datas.insert(7119, 0);
    m.seats[0].xian_mo.counters.insert(7119, 0);
    let life = m.seats[0].life;
    let chance = m.seats[0].chance;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 7119 })
        .unwrap();
    assert_eq!(m.seats[0].life, life + 3);
    assert_eq!(m.seats[0].chance, chance + 1);
    assert_eq!(m.seats[0].xian_mo.counters.get(&7119), Some(&1));
    m.phase = GamePhase::Battle;
    assert!(matches!(
        m.step(0, GlobalAction::UseXianMo { strategy_id: 7119 }),
        Err(GlobalError::WrongPhase { .. })
    ));
    let mut m0 = MatchState::new(config(11)).unwrap();
    m0.attach(&mut tables).unwrap();
    assert!(!m0.legal_actions(0).unwrap().contains(&ActionKind::UseXianMo));
    m0.phase = GamePhase::Arrange;
    assert!(matches!(
        m0.step(0, GlobalAction::UseXianMo { strategy_id: 1001 }),
        Err(GlobalError::IllegalAction(_))
    ));
}

#[test]
fn talent_19_recharges_7119_uses() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(11);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c.clone()).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].talents = vec![19];
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![7119, 2001, 2002, 2],
        selected: 7119,
    }];
    m.seats[0].xian_mo.temp_datas.insert(7119, 0);
    m.seats[0].xian_mo.counters.insert(7119, 1);
    let life = m.seats[0].life;
    m.apply_life_damage(0, 18).unwrap();
    assert_eq!(m.seats[0].life, life - 18);
    assert_eq!(m.seats[0].xian_mo.counters.get(&7119), Some(&0));
    m.step(0, GlobalAction::UseXianMo { strategy_id: 7119 })
        .unwrap();
    assert_eq!(m.seats[0].xian_mo.counters.get(&7119), Some(&1));
    m.apply_life_damage(0, 36).unwrap();
    assert_eq!(m.seats[0].xian_mo.counters.get(&7119), Some(&-1));
    m.step(0, GlobalAction::UseXianMo { strategy_id: 7119 })
        .unwrap();
    assert_eq!(m.seats[0].xian_mo.counters.get(&7119), Some(&0));
    m.step(0, GlobalAction::UseXianMo { strategy_id: 7119 })
        .unwrap();
    assert_eq!(m.seats[0].xian_mo.counters.get(&7119), Some(&1));
    assert!(matches!(
        m.step(0, GlobalAction::UseXianMo { strategy_id: 7119 }),
        Err(GlobalError::IllegalAction(_))
    ));
    let mut m = MatchState::new(config(11)).unwrap();
    let mut t2 = crate::tables::EnvTables::load_fixed(&root).unwrap();
    m.attach(&mut t2).unwrap();
    m.seats[0].talents = vec![19];
    m.apply_life_damage(0, 18).unwrap();
    assert!(!m.seats[0].xian_mo.counters.contains_key(&7119));
}

#[test]
fn batch3_fate_4004_settle_cap_and_29001_speed() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(21);
    c.season_mechanism = 10;
    {
        let mut m = MatchState::new(c.clone()).unwrap();
        m.attach(&mut tables).unwrap();
        m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![4004, 4003, 4005, 4],
            selected: 4004,
        }];
        m.seats[0].chance = 5;
        m.phase = GamePhase::RoundSettle;
        m.round = 1;
        m.settle_round().unwrap();
        assert_eq!(m.seats[0].chance, 5);
    }
    {
        let mut m = MatchState::new(c.clone()).unwrap();
        m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![29001, 2001, 2002, 2],
            selected: 29001,
        }];
        m.seats[0].hand = vec![1000001, 1000048, 7000009];
        assert_eq!(m.seat_speed_for(&m.seats[0], &[], 4), 3);
        m.seats[0].perms.insert("369".into(), 3);
        assert_eq!(m.seat_speed_for(&m.seats[0], &[], 4), 3);
        assert_eq!(m.seat_speed_with_hand_size(&m.seats[0], &[], 4, 1), 1);
        let (low, high) = m.public_rival_initiative_bounds(&m.seats[0]);
        assert_eq!((low, high), (m.seats[0].exp, i64::MAX));
        m.seats[1].perms.insert("369".into(), 3);
        assert_eq!(m.seat_speed_for(&m.seats[1], &[], 4), 3);
    }
}

#[test]
fn batch3_fate_pick_via_talent_step() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    {
        let mut c = config(31);
        c.season_mechanism = 10;
        let mut m = MatchState::new(c.clone()).unwrap();
        m.attach(&mut tables).unwrap();
        m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![4007, 4003, 4005, 4],
            selected: 4007,
        }];
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![100, 101, 102, 103];
        let chance0 = m.seats[0].chance;
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].chance, chance0 + 1);
        assert!(m.seats[0].talents.contains(&100));
    }
    {
        let mut c = config(32);
        c.season_mechanism = 10;
        let mut m = MatchState::new(c.clone()).unwrap();
        m.attach(&mut tables).unwrap();
        m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![4015, 4003, 4005, 4],
            selected: 0,
        }];
        m.phase = GamePhase::Arrange;
        m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].xian_mo.physique_cap_bonus, 1);
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![100, 101, 102, 103];
        let exp0 = m.seats[0].exp;
        m.step(0, GlobalAction::SelectTalent { choice_index: 3 }).unwrap();
        assert!(m.seats[0].talents.contains(&146));
        assert_eq!(m.seats[0].xian_mo.physique_cap_bonus, 1);
        assert_eq!(m.seats[0].exp, exp0);
    }
}

#[test]
fn batch3_23039_and_4045_via_steps() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    {
        let mut c = config(41);
        c.season_mechanism = 10;
        let mut m = MatchState::new(c.clone()).unwrap();
        m.attach(&mut tables).unwrap();
        m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![23039, 2001, 2002, 2],
            selected: 23039,
        }];
        m.phase = GamePhase::TalentSelect;
        m.seats[0].level = 1;
        m.seats[0].exp = 10;
        m.seats[0].talent_candidates = vec![100, 101, 102, 103];
        let hand0 = m.seats[0].hand.len();
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].level, 2);
        assert_eq!(m.seats[0].exp, 7);
        let new_cards = &m.seats[0].hand[hand0..];
        let ct = m.cards.as_ref().unwrap();
        assert!(
            new_cards.iter().filter(|&&id| ct.realm(id) == 2).count() >= 2,
            "23039 must draw 2 realm-2 cards, got {new_cards:?}"
        );
    }
    {
        let mut c = config(42);
        c.season_mechanism = 10;
        let mut m = MatchState::new(c.clone()).unwrap();
        m.attach(&mut tables).unwrap();
        m.round = 1;
        m.phase = GamePhase::Arrange;
        m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![4045, 4003, 4005, 4],
            selected: 0,
        }];
        m.seats[0].exp = 10;
        m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].xian_mo.daoyun_4045_remaining, 2);
        assert_eq!(m.seats[0].perms["20054"], 2);
        // A higher-realm choice does not change cultivation until delivery.
        let exp0 = m.seats[0].exp;
        m.seats[0].level = 1;
        m.seats[0].hand.clear();
        m.seats[0].daoyun_owed = vec![8]; // identical, unrelated talent grant
        m.phase = GamePhase::DaoyunSelect;
        m.seats[0].daoyun_candidates = vec![8];
        m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].exp, exp0);
        assert_eq!(m.seats[0].xian_mo.daoyun_4045_remaining, 2);
        assert_eq!(m.seats[0].daoyun_owed, [8, 8]);
        assert!(m.seats[0].hand.is_empty());
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![71];
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].hand.iter().filter(|&&id| id == 8).count(), 3);
        assert!(m.seats[0].daoyun_owed.is_empty());
        assert!(m.seats[0].xian_mo.daoyun_pending.is_empty());
        assert_eq!(m.seats[0].exp, exp0 - 1);
        assert_eq!(m.seats[0].xian_mo.daoyun_4045_remaining, 1);
        assert_eq!(m.seats[0].perms["20054"], 1);
        for copies in [2, 1] {
            m.phase = GamePhase::DaoyunSelect;
            m.seats[0].daoyun_candidates = vec![46];
            m.seats[0].daoyun_immediate = true;
            let before = m.seats[0].hand.len();
            m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 }).unwrap();
            assert_eq!(m.seats[0].exp, exp0 - 2);
            assert_eq!(m.seats[0].xian_mo.daoyun_4045_remaining, 0);
            assert!(!m.seats[0].perms.contains_key("20054"));
            assert_eq!(&m.seats[0].hand[before..], vec![46; copies]);
        }
    }
}

#[test]
fn batch3_7106_cross_seat_pending_grants() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(51);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c.clone()).unwrap();
    m.attach(&mut tables).unwrap();
    m.round = 5;
    m.phase = GamePhase::Arrange;
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 5,
        pendings: vec![7106, 2001, 2002, 7],
        selected: 7106,
    }];
    m.seats[0].xian_mo.counters.insert(7106, 0);
    m.seats[0].hand = Vec::new();
    for (s, seat) in m.seats.iter_mut().enumerate().skip(1) {
        seat.hand = Vec::new();
        seat.eliminated = s == 7;
    }
    m.step(0, GlobalAction::UseXianMo { strategy_id: 7106 }).unwrap();
    assert_eq!(m.seats[0].hand, vec![1, 1]);
    for seat in &m.seats[1..7] {
        assert_eq!(seat.xian_mo.pending_grants, vec![(1, 6)]);
    }
    assert!(m.seats[7].xian_mo.pending_grants.is_empty());
    m.round = 6;
    m.xianmo_round_start().unwrap();
    for seat in &m.seats[1..7] {
        assert_eq!(seat.hand, vec![1]);
        assert!(seat.xian_mo.pending_grants.is_empty());
    }
    assert_eq!(m.seats[0].hand, vec![1, 1]);
}

#[test]
fn batch3_23052_wins_and_post_battle_via_hooks() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(61);
    c.season_mechanism = 10;
    let mut m = MatchState::new(c.clone()).unwrap();
    m.attach(&mut tables).unwrap();
    m.round = 5;
    m.phase = GamePhase::Arrange;
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 5,
        pendings: vec![23052, 2001, 2002, 2],
        selected: 23052,
    }];
    m.seats[0].xian_mo.counters.insert(23052, 0);
    m.seats[0].grid = vec![1000001, 0, 0];
    assert_eq!(m.seats[0].xian_mo.wins_23052, 0);
    m.record_battle_win(0);
    assert_eq!(m.seats[0].xian_mo.wins_23052, 1);
    m.seats[0].xian_mo.wins_23052 = 6;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 23052 }).unwrap();
    assert_eq!(m.seats[0].grid[0], 1010001);
    assert!(m.seats[0].xian_mo.used_23052);
    let mut m2 = MatchState::new(c.clone()).unwrap();
    {
        let mut t2 = crate::tables::EnvTables::load_fixed(&root).unwrap();
        m2.attach(&mut t2).unwrap();
    }
    m2.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 5,
        pendings: vec![7038, 2001, 2002, 7],
        selected: 7038,
    }];
    m2.seats[0].grid = vec![4000004, 0, 0];
    m2.apply_post_battle_hooks(0, 0);
    assert_eq!(m2.seats[0].grid[0], 4010004);
}

#[test]
fn space_field_battle_grant_grows_once_and_does_not_displace_natural_draws() {
    check_space_field_growth(vec![(9_000_015, 0)]);
}

#[test]
fn unplayed_space_field_pays_before_round_growth_and_only_once() {
    check_space_field_growth(vec![]);
}

fn check_space_field_growth(played: Vec<(i64, i64)>) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(43);
    cfg.roster[0] = ProfileId::new(4_000_005, 6).unwrap();
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.round = 12;
    m.seats[0].grid = vec![9_000_015];
    m.seats[0].talents = vec![209, 205, 206, 207, 208];
    m.seats[0].career_id = Some(6);
    m.seats[0].level = 5;
    m.seats[0].hand = (10_000_001..=10_000_012).collect();
    m.seats[0].exp = 45;
    let side = settle_side(played, 0);
    m.apply_battle_end_intents(0, &side, false);
    assert_eq!((m.seats[0].hand.len(), m.seats[0].exp), (13, 44));
    let gift = m.seats[0].hand[12];
    assert!(GROWTH_GRANT_POOL.contains(&gift));
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!((m.seats[0].hand.len(), m.seats[0].exp), (17, 46));
    assert_eq!(m.seats[0].hand[12], gift + 10_000);

    m.seats[0].hand.truncate(13);
    m.seats[0].grid.clear();
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!((m.seats[0].hand.len(), m.seats[0].exp), (13, 52));
}

#[test]
fn last_opponent_grid_records_pre_battle_consume_and_hook_grids_and_protects_mirror_ghost() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9378401);
    cfg.season_mechanism = crate::global_env::XIAN_MO_SEASON_MECHANISM;
    cfg.max_rounds = 19;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.phase = GamePhase::Battle;
    m.round = 1;
    for seat in &mut m.seats[3..SEAT_COUNT] {
        seat.eliminated = true;
    }
    m.seats[0].grid = vec![431, 4_000_008, 4_000_006];
    m.seats[1].grid = vec![431, 4_000_004, 0];
    m.seats[1].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![7038, 2001, 2002, 7],
        selected: 7038,
    }];
    m.seats[2].grid = vec![4_000_001, 0, 0];

    let pre_grids: Vec<Vec<i64>> = m.seats.iter().map(|s| s.grid.clone()).collect();
    let expected_pairs = m.clone().pair_current_round().unwrap();
    assert_eq!(expected_pairs.len(), 2);
    let real_pair = expected_pairs.iter().find(|p| !p.is_mirror).expect("real pair");
    let mirror_pair = expected_pairs.iter().find(|p| p.is_mirror).expect("mirror pair");

    let (results, capture) = m.run_round_battles_with_capture_options(true, true).unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(m.seats[0].grid, pre_grids[0]);
    assert_eq!(m.seats[1].grid, vec![431, 4_010_004, 0]);

    assert_eq!(m.seats[real_pair.p1].last_opponent_grid, pre_grids[real_pair.p2]);
    assert_eq!(m.seats[real_pair.p2].last_opponent_grid, pre_grids[real_pair.p1]);
    assert_eq!(
        m.seats[mirror_pair.p1].last_opponent_grid,
        pre_grids[mirror_pair.p2]
    );
    let ghost_real_opp = if real_pair.p1 == mirror_pair.p2 {
        real_pair.p2
    } else {
        real_pair.p1
    };
    assert_eq!(
        m.seats[mirror_pair.p2].last_opponent_grid,
        pre_grids[ghost_real_opp]
    );

    let seats: Vec<usize> = capture.public_boards.iter().map(|b| b.seat).collect();
    assert_eq!(seats, vec![0, 1, 2]);
    for board in &capture.public_boards {
        assert_eq!(board.round, 1);
        assert_eq!(board.used, pre_grids[board.seat]);
    }
    let own = capture.own_board.expect("seat 0 fought");
    let own_used: Vec<i64> = own
        .cards
        .iter()
        .take(own.active_slot_count)
        .map(|c| c.id)
        .collect();
    assert_eq!(own_used, pre_grids[0]);
}

#[test]
fn public_boards_capture_wire_contract_excludes_mirrors_eliminated_and_private_fields() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(777);
    cfg.season_mechanism = crate::global_env::XIAN_MO_SEASON_MECHANISM;
    cfg.max_rounds = 6;
    let plans = vec![SeatPlan::default(); SEAT_COUNT];

    let mut off = MatchState::new(cfg.clone()).unwrap();
    off.attach(&mut tables).unwrap();
    off.phase = GamePhase::Arrange;
    let mut on = off.clone();
    on.seats[1].extra_max_hp = -15;
    off.seats[1].extra_max_hp = -15;
    on.seats[1].talents = vec![19];
    off.seats[1].talents = vec![19];
    on.seats[1].perms.insert("10008".to_string(), 2);
    off.seats[1].perms.insert("10008".to_string(), 2);
    on.seats[1].xian_mo.temp_datas.insert(2001, 0);
    off.seats[1].xian_mo.temp_datas.insert(2001, 0);

    let report_off = off.play_round(&plans).unwrap();
    let report_on = on.play_round_with_capture_options(&plans, true, true).unwrap();

    assert!(report_off.public_boards.is_empty());
    let wire_off = serde_json::to_string(&report_off).unwrap();
    assert!(!wire_off.contains("\"publicBoards\""));
    assert_eq!(off, on, "capture_public_boards must not mutate MatchState");
    assert_eq!(report_off.placements, report_on.placements);

    assert_eq!(report_on.public_boards.len(), SEAT_COUNT);
    let wire_on = serde_json::to_string(&report_on).unwrap();
    assert!(wire_on.contains("\"publicBoards\""));
    let back: RoundReport = serde_json::from_str(&wire_on).unwrap();
    assert_eq!(back.public_boards, report_on.public_boards);

    let val: serde_json::Value = serde_json::from_str(&wire_on).unwrap();
    let expected_keys: std::collections::BTreeSet<&str> = [
        "round",
        "seat",
        "level",
        "exp",
        "used",
        "extraMaxHp",
        "talents",
        "talentTempDatas",
        "xianMoStrategies",
        "xianMoTempDatas",
        "perms",
    ]
    .into_iter()
    .collect();
    for (idx, row) in val["publicBoards"].as_array().unwrap().iter().enumerate() {
        assert_eq!(row["seat"].as_u64().unwrap() as usize, idx);
        let obj = row.as_object().unwrap();
        let keys: std::collections::BTreeSet<&str> = obj.keys().map(String::as_str).collect();
        assert_eq!(keys, expected_keys);
    }
    let own = report_on.own_board.as_ref().unwrap();
    assert_eq!(report_on.public_boards[0].exp, own.last_round_exp);
    assert_eq!(report_on.public_boards[0].level, own.level);
    assert_eq!(report_on.public_boards[1].extra_max_hp, -15);
    assert_eq!(report_on.public_boards[1].perms.get("10008"), Some(&2));
    assert_eq!(
        report_on.public_boards[1].xian_mo_temp_datas.get("2001"),
        Some(&0)
    );

    let mut elim = MatchState::new(config(778)).unwrap();
    elim.phase = GamePhase::Arrange;
    for s in [0usize, 4, 5, 6, 7] {
        elim.seats[s].eliminated = true;
    }
    elim.begin_round_economy(&plans).unwrap();
    let elim_report = elim
        .finish_round_with_capture_options(&plans, true, true)
        .unwrap();
    assert!(elim_report.own_board.is_none());
    let elim_wire = serde_json::to_string(&elim_report).unwrap();
    assert!(!elim_wire.contains("\"ownBoard\""));
    assert!(elim_wire.contains("\"publicBoards\""));
    let pub_seats: Vec<usize> = elim_report.public_boards.iter().map(|b| b.seat).collect();
    assert_eq!(pub_seats, vec![1, 2, 3]);

    elim.phase = GamePhase::MatchEnd;
    let end_report = elim
        .finish_round_with_capture_options(&plans, true, true)
        .unwrap();
    assert!(end_report.done);
    assert!(end_report.own_board.is_none());
    assert!(end_report.public_boards.is_empty());

    let mut batch = BatchEnv {
        matches: vec![{
            let mut m = MatchState::new(config(779)).unwrap();
            m.phase = GamePhase::Arrange;
            m
        }],
    };
    batch.begin_round_batch(std::slice::from_ref(&plans)).unwrap();
    let breps = batch
        .finish_round_batch_with_capture_options(std::slice::from_ref(&plans), true, true)
        .unwrap();
    assert!(breps[0].own_board.is_some());
    assert_eq!(breps[0].public_boards.len(), SEAT_COUNT);

    let mut failed = MatchState::new(config(780)).unwrap();
    failed.phase = GamePhase::Battle;
    for seat in &mut failed.seats[2..SEAT_COUNT] {
        seat.eliminated = true;
    }
    failed.seats[0].grid = vec![999_999_999];
    failed.seats[1].grid = vec![0];
    let (f_res, f_cap) = failed
        .run_round_battles_with_capture_options(true, true)
        .unwrap();
    assert_eq!(f_res[0].1.actor_turn_count, -1);
    assert!(f_cap.own_board.is_none());
    assert!(f_cap.public_boards.is_empty());
}

#[test]
fn fork_samples_hand_without_front_thinning_visible_cards() {
    let mut m = MatchState::new(config(11)).unwrap();
    m.pools = vec![None; SEAT_COUNT];
    m.pool_templates = vec![None; SEAT_COUNT];
    let (a, b) = (4_000_001, 4_000_002);
    m.seats[1].grid = vec![a];
    m.seats[1].hand = vec![b];
    let entries = [(a, 2), (b, 1)]
        .map(|(card_id, remaining)| crate::card_pool::PoolEntry {
            name: card_id.to_string().into(),
            card_id,
            sect: Some(2),
            career: None,
            min_realm: 1,
            remaining,
            owner: None,
        });
    m.pool_templates[1] = Some(std::sync::Arc::new(entries.into()));

    // Given one visible A, both remaining copies (A, B) are equally likely.
    // Removing the first A from a shuffled AAB would give A only 1/3 of the time.
    let mut count = 0;
    for seed in 0..4096 {
        let mut branch = m.clone();
        branch.sanitize_clone_for_seat(0, seed).unwrap();
        assert_eq!(branch.seats[1].hand.len(), 1);
        count += usize::from(branch.seats[1].hand[0] == a);
    }
    assert!((1888..=2208).contains(&count), "sampled A {count}/4096 times");
}

#[test]
fn fork_shares_arc_tables_and_scrubs_all_opponent_private_state_without_starving() {
    use std::sync::Arc;

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(8801);
    cfg.season_mechanism = crate::global_env::XIAN_MO_SEASON_MECHANISM;
    cfg.max_rounds = 19;
    cfg.roster[2] = ProfileId::new(4_000_005, 6).unwrap();

    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.round = 5;
    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![4_000_001, 4_000_002];
    m.seats[0].talents = vec![19];
    m.seats[0].talent_candidates = vec![12, 13, 14];
    m.seats[0].daoyun_candidates = vec![27, 4_000_003];
    m.seats[1].career_id = Some(5);
    m.seats[1].level = 3;
    m.seats[1].exp = 24;
    m.seats[1].life = 77;
    m.seats[1].grid = vec![4_000_008, 4_000_006, 0, 0, 0];
    let sentinel_hand = vec![9_010_015, 9_020_015, 301, 302, 303];
    m.seats[1].hand = sentinel_hand.clone();
    m.seats[1].daoyun_candidates = vec![27, 100];
    m.seats[1].talent_candidates = vec![7, 8, 9];
    m.seats[1].selected_daoyun = vec![100];
    m.seats[1].dao_yun = 100;
    m.seats[1].daoyun_owed = vec![4_000_035];
    m.seats[1].extra_max_hp = 999;
    m.seats[1].physique_noheal = 55;
    m.seats[1].talent_resonance_id = Some(59);
    m.seats[1].physique_cap_wins = 3;
    m.seats[1].fanqu_skipped_exp = 7;
    m.seats[1].battle_field_grants = 4;
    m.seats[1].battle_field_base_grants = 3;
    m.seats[1].life_lock_used = true;
    m.seats[1].innate_element = Some("fire".into());
    m.seats[1].curiosity_triggers = 5;
    m.seats[1].sword_embryo_choices = vec![(93, 1)];
    m.seats[1].sword_forging_attack = 11;
    m.seats[1].refine_count = 9;
    m.seats[1].wood_body_extra_hp = 12;
    m.seats[1].blood_damage_counter = 6;
    m.seats[1].blood_loss_counter = 8;
    m.seats[1].nourish_accumulated_life = 10;
    m.seats[1].bottle_cards = [11, 22, 33];
    m.seats[1].first_replace_free = false;
    m.seats[1].jiangsha_used = true;
    m.seats[1].survival_used = vec![7];
    m.seats[1].extra_draw_per_round = 3;
    m.seats[1].wujian_cards = [101, 102, 103];
    m.seats[1].perms.insert("10008".into(), 12);
    m.seats[1].last_opponent_grid = vec![4_000_001, 0, 0];
    m.seats[1].xian_mo.strategies = vec![
        crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![2001, 7038, 7011, 2],
            selected: 7038,
        },
        crate::xian_mo::XianMoSelection {
            id: 5,
            pendings: vec![2002, 2003, 2004, 5],
            selected: 0,
        },
    ];
    m.seats[1].xian_mo.counters.insert(7038, 1);
    m.seats[1].xian_mo.temp_datas.insert(2001, 9);
    m.seats[1].xian_mo.suan_ni = Some(crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![2001, 24],
        selected: 24,
    });
    m.seats[1].xian_mo.suan_ni_used = true;
    m.seats[1].xian_mo.seen_base_cards.insert(9_999);
    m.seats[1].xian_mo.armed_3013 = true;
    m.seats[1].xian_mo.npc_display = vec![(2, 1), (9, 9), (12, 13)];
    m.pending_talent_ranks[1] = vec![42];
    m.pending_xianmo_card_ranks[1] = vec![42];
    m.pending_pick_indices[1].push_back(1);
    m.pending_round_invalid = 2;

    let mut fork = m.clone();
    assert!(Arc::ptr_eq(
        fork.cards.as_ref().unwrap(),
        m.cards.as_ref().unwrap()
    ));
    assert!(Arc::ptr_eq(
        fork.talents.as_ref().unwrap(),
        m.talents.as_ref().unwrap()
    ));
    assert!(Arc::ptr_eq(&fork.levels, &m.levels));
    assert!(Arc::ptr_eq(
        fork.offers.as_ref().unwrap(),
        m.offers.as_ref().unwrap()
    ));
    assert!(Arc::ptr_eq(&fork.card_traits, &m.card_traits));
    assert!(Arc::ptr_eq(
        fork.xianmo.as_ref().unwrap(),
        m.xianmo.as_ref().unwrap()
    ));
    assert!(Arc::ptr_eq(
        fork.pool_templates[1].as_ref().unwrap(),
        m.pool_templates[1].as_ref().unwrap()
    ));

    let own_pool_before = fork.pools[0]
        .as_ref()
        .unwrap()
        .remaining_for_seat(2, fork.seats[0].pool_career());
    fork.sanitize_clone_for_seat(0, 555_123).unwrap();

    assert_eq!(fork.config.seed, 555_123);
    assert_ne!(fork.config.seed, m.config.seed);
    assert_eq!(fork.seats[0], m.seats[0]);
    assert_eq!(
        fork.pools[0]
            .as_ref()
            .unwrap()
            .remaining_for_seat(2, fork.seats[0].pool_career()),
        own_pool_before
    );
    assert!(fork.pending_pre_round_seats.is_empty());
    assert_eq!(fork.pending_round_invalid, 0);
    assert!(fork.pending_talent_ranks[1].is_empty());
    assert!(fork.pending_xianmo_card_ranks[1].is_empty());
    assert!(fork.pending_pick_indices[1].is_empty());

    let opp = &fork.seats[1];
    assert_eq!(opp.career_id, Some(5));
    assert_eq!(opp.level, 3);
    assert_eq!(opp.exp, 24);
    assert_eq!(opp.life, 77);
    assert_eq!(opp.grid, vec![4_000_008, 4_000_006, 0, 0, 0]);
    assert_eq!(opp.hand.len(), sentinel_hand.len());
    assert_ne!(opp.hand, sentinel_hand);
    assert_eq!(opp.extra_max_hp, 8);
    assert_eq!(opp.chance, 3);
    assert!(opp.first_replace_free);
    assert!(opp.perms.keys().all(|k| k == "10024"));
    assert!(opp.daoyun_candidates.is_empty());
    assert!(opp.talent_candidates.is_empty());
    assert!(opp.selected_daoyun.is_empty());
    assert_eq!(opp.dao_yun, 0);
    assert!(opp.daoyun_owed.is_empty());
    assert_eq!(opp.physique_noheal, 0);
    assert!(opp.talent_resonance_id.is_none());
    assert_eq!(opp.bottle_cards, [0; 3]);
    assert_eq!(opp.wujian_cards, [0; 3]);
    assert!(!opp.jiangsha_used);
    assert!(opp.survival_used.is_empty());
    assert!(opp.last_opponent_grid.is_empty());
    assert_eq!(opp.xian_mo.strategies[0].selected, 7038);
    assert_eq!(opp.xian_mo.strategies[0].pendings, vec![7038]);
    assert!(!opp.xian_mo.strategies.iter().any(|s| s.id == 5 && s.selected == 0));
    assert!(opp.xian_mo.counters.is_empty());
    assert!(opp.xian_mo.temp_datas.is_empty());
    assert!(opp.xian_mo.suan_ni.is_none());
    assert!(!opp.xian_mo.suan_ni_used);
    assert!(opp.xian_mo.seen_base_cards.is_empty());
    assert!(!opp.xian_mo.armed_3013);
    assert_eq!(fork.seats[2].perms.get("10024"), Some(&(6 + 5 * 4)));

    // Mid-round rewind test: opp's current-round secret actions via begin_round are undone.
    let mut mid = MatchState::new(config(8802)).unwrap();
    mid.attach(&mut tables).unwrap();
    mid.ensure_windows();
    let opp_pre_exp = mid.seats[1].exp;
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    let opp_refine_card = mid.seats[1].hand[0];
    plans[1].refine_cards = vec![opp_refine_card];
    mid.begin_round_economy(&plans).unwrap();
    assert_eq!(mid.seats[1].exp, opp_pre_exp + 1);
    let mut mid_fork = mid.clone();
    mid_fork.sanitize_clone_for_seat(0, 777_888).unwrap();
    assert_eq!(mid_fork.seats[1].exp, opp_pre_exp);
    assert!(mid_fork.pending_pre_round_seats.is_empty());
}

#[test]
fn fork_decouples_r1_to_r7_matchmaker_while_pinning_current_opponent() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(8803);
    cfg.season_mechanism = crate::global_env::XIAN_MO_SEASON_MECHANISM;
    cfg.max_rounds = 10;
    let mut src = MatchState::new(cfg).unwrap();
    src.attach(&mut tables).unwrap();

    let r1_opp = src.peek_next_opponents()[0].expect("R1 opponent announced");
    let mut fork_a = src.clone();
    fork_a.sanitize_clone_for_seat(0, 100_001).unwrap();
    let mut fork_b = src.clone();
    fork_b.sanitize_clone_for_seat(0, 200_002).unwrap();

    assert_eq!(fork_a.peek_next_opponents()[0], Some(r1_opp));
    assert_eq!(fork_b.peek_next_opponents()[0], Some(r1_opp));
    assert!(fork_a.matchmaker.dynamic_only);

    let trace = |m: &mut MatchState| -> Vec<Option<usize>> {
        let mut opps = Vec::new();
        for rd in 1..=7 {
            m.round = rd;
            m.phase = GamePhase::Battle;
            let pairs = m.pair_current_round().unwrap();
            let opp = pairs
                .into_iter()
                .find_map(|p| {
                    if p.p1 == 0 {
                        Some(p.p2)
                    } else if p.p2 == 0 {
                        Some(p.p1)
                    } else {
                        None
                    }
                });
            opps.push(opp);
        }
        opps
    };
    let s_opps = trace(&mut src);
    let a_opps = trace(&mut fork_a);
    let b_opps = trace(&mut fork_b);
    assert_eq!(a_opps[0], Some(r1_opp));
    assert_eq!(b_opps[0], Some(r1_opp));
    assert_ne!(a_opps[1..], s_opps[1..]);
    assert_ne!(a_opps[1..], b_opps[1..]);
}

#[test]
fn defer_talent_select_pauses_cleanly_before_post_refine_and_allows_talent_only_wave() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(8804);
    cfg.season_mechanism = crate::global_env::XIAN_MO_SEASON_MECHANISM;
    cfg.max_rounds = 6;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    let begin_plans = vec![SeatPlan::default(); SEAT_COUNT];
    m.begin_round_economy(&begin_plans).unwrap();
    m.seats[0].exp = 8;
    let refine_card = *m.seats[0]
        .hand
        .iter()
        .find(|&&c| {
            c != 19
                && crate::cards::is_refinable_normal(m.cards.as_deref().unwrap(), c)
                && crate::cards::refine_exp_gain(c) > 0
        })
        .unwrap();
    let replace_card = *m.seats[0]
        .hand
        .iter()
        .find(|&&c| c != refine_card && crate::cards::is_replaceable(c))
        .unwrap();

    let mut ref_m = m.clone();
    let mut ref_wave = vec![SeatPlan::default(); SEAT_COUNT];
    ref_wave[0].refine_cards = vec![refine_card];
    ref_wave[0].talent_choice = Some(1);
    ref_wave[0].replace_cards = vec![replace_card];
    let ref_exec = ref_m.apply_replace_wave(&ref_wave).unwrap();
    assert_eq!(ref_exec[0], 1);
    assert_eq!(ref_m.seats[0].level, 2);

    let mut wave1 = vec![SeatPlan::default(); SEAT_COUNT];
    wave1[0].refine_cards = vec![refine_card];
    wave1[0].replace_cards = vec![replace_card];
    wave1[0].upgrade = true;
    wave1[0].defer_talent_select = true;
    let exec1 = m.apply_replace_wave(&wave1).unwrap();
    assert_eq!(exec1[0], 0, "coalesced replace must pause before talent select");
    assert_eq!(m.phase, GamePhase::Arrange, "phase must not leak TalentSelect");
    assert_eq!(m.seats[0].level, 1);
    assert!(
        m.seats[0].talent_candidates.len() >= 3,
        "unexpected talent candidates: {:?}",
        m.seats[0].talent_candidates
    );
    assert!(m.seats[0].hand.contains(&replace_card));

    let mut wave2 = vec![SeatPlan::default(); SEAT_COUNT];
    wave2[0].talent_choice = Some(1);
    wave2[0].defer_talent_select = true;
    let exec2 = m.apply_replace_wave(&wave2).unwrap();
    assert_eq!(exec2[0], 0);
    assert_eq!(m.phase, GamePhase::Arrange);
    assert_eq!(m.seats[0].level, 2);
    assert!(m.seats[0].talent_candidates.is_empty());

    let mut wave3 = vec![SeatPlan::default(); SEAT_COUNT];
    wave3[0].replace_cards = vec![replace_card];
    wave3[0].defer_talent_select = true;
    let exec3 = m.apply_replace_wave(&wave3).unwrap();
    assert_eq!(exec3[0], 1);
    assert_eq!(m.seats[0].talents, ref_m.seats[0].talents);
    assert_eq!(m.seats[0].hand, ref_m.seats[0].hand);
}

#[test]
fn blood_loss_counts_in_battle_debits_without_netting_heals() {
    let mut cfg = config(19);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_002, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    assert_eq!(m.seats[0].talents, [19]);
    m.seats[0].blood_loss_counter = 17;
    m.seats[0].grid = vec![2, 0, 0];
    m.seats[1].grid = vec![2, 0, 0];
    let f = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
    assert_eq!(f.players.p1.talent_temp_datas["19"], 17);
    let hand = m.seats[0].hand.len();
    let mut winner = m.clone();
    winner.apply_win(0, Some(99), None);
    assert_eq!(winner.seats[0].blood_loss_counter, 0);
    assert_eq!(winner.seats[0].hand.len(), hand + 1);
    winner.apply_win(0, Some(105), None);
    assert_eq!(winner.seats[0].blood_loss_counter, 0);
    // A heal of 6 before a 26-point loss must not reduce the debit to 20.
    m.seats[0].life = 57;
    assert_eq!(m.apply_exact_battle_loss(0, 37, 26, None, false).unwrap(), 26);
    assert_eq!(m.seats[0].blood_loss_counter, 7);
    assert_eq!(m.seats[0].hand.len(), hand + 2);
    // A separate 4-point battle cost followed by 31 damage counts as 35.
    m.seats[0].life = 1;
    m.seats[0].blood_loss_counter = 9;
    assert_eq!(m.apply_exact_battle_loss(0, -34, 31, None, false).unwrap(), 31);
    assert_eq!(m.seats[0].blood_loss_counter, 8);
    assert_eq!(m.seats[0].hand.len(), hand + 4);
}

#[test]
fn blood_victory_adds_five_to_progress_not_to_the_opponents_loss() {
    use crate::matchmaking::MatchPair;
    use yixian_engine::PlayerSide::P1;
    let mut cfg = config(115);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(2_000_002, 1).unwrap();
    cfg.roster[1] = ProfileId::new(1_000_002, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![115];
    let exp = m.seats[0].exp;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].exp, exp + 1);
    m.seats[0].blood_damage_counter = 22;
    m.seats[1].life = 101;
    m.seats[0].grid = vec![2, 0, 0];
    m.seats[1].grid = vec![2, 0, 0];
    let f = m.build_battle_fixture(0, 1, P1).unwrap();
    let mut report = run_replay_fixture(&f).unwrap();
    report.winner_side = P1;
    report.final_life.as_mut().unwrap().p1 = m.seats[0].life;
    report.final_life.as_mut().unwrap().p2 = 90;
    let detail = report.life_detail.as_mut().unwrap();
    detail.base_damage = 11;
    detail.actual_dealt = 11;
    let pair = MatchPair { p1: 0, p2: 1, is_mirror: false };
    let hand = m.seats[0].hand.len();
    let mut ai = m.clone();
    m.settle_battle_summary(pair, P1, &report).unwrap();
    assert_eq!((m.seats[1].life, m.seats[1].blood_loss_counter), (90, 11));
    assert_eq!((m.seats[0].blood_damage_counter, m.seats[0].hand.len()), (10, hand + 1));

    // Recorded AI boards have no after-battle blood progression.
    ai.seats[0].replay_ai = true;
    ai.seats[1].replay_ai = true;
    ai.settle_battle_summary(pair, P1, &report).unwrap();
    assert_eq!((ai.seats[1].life, ai.seats[1].blood_loss_counter), (90, 0));
    assert_eq!((ai.seats[0].blood_damage_counter, ai.seats[0].hand.len()), (22, hand));
}

#[test]
fn native_victory_blood_uses_base_damage_and_only_the_real_winner() {
    use crate::matchmaking::MatchPair;
    use yixian_engine::PlayerSide::P1;
    let mut cfg = config(114);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(2_000_002, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    assert_eq!(m.seats[0].talents, [114]);
    assert_eq!(m.seats[0].blood_damage_counter, 20);
    m.seats[0].talents.push(115);
    m.seats[0].grid = vec![2, 0, 0];
    m.seats[1].grid = vec![2, 0, 0];
    let f = m.build_battle_fixture(0, 1, P1).unwrap();
    assert_eq!(f.players.p1.talent_temp_datas["114"], 20);
    let mut report = run_replay_fixture(&f).unwrap();
    report.winner_side = P1;
    let detail = report.life_detail.as_mut().unwrap();
    // R10, HP gap 68. Reduction changes the loss to 14 but the counter uses 20.
    detail.base_damage = 20;
    detail.actual_dealt = 14;
    let hand = m.seats[0].hand.len();
    m.seats[0].blood_damage_counter = 2;
    let pair = MatchPair { p1: 0, p2: 1, is_mirror: false };
    m.settle_battle_summary(pair, P1, &report).unwrap();
    assert_eq!(m.seats[0].blood_damage_counter, 27);
    assert_eq!(m.seats[0].hand.len(), hand);
    // R19 vs mirror. 2 + 30 + 5 reaches one draw even with no real loser.
    m.seats[0].blood_damage_counter = 2;
    report.life_detail.as_mut().unwrap().base_damage = 30;
    let ghost = MatchPair { is_mirror: true, ..pair };
    m.settle_battle_summary(ghost, P1, &report).unwrap();
    assert_eq!(m.seats[0].blood_damage_counter, 9);
    assert_eq!(m.seats[0].hand.len(), hand + 1);
    let ghost_wins = MatchPair { p1: 1, p2: 0, is_mirror: true };
    report.winner_side = yixian_engine::PlayerSide::P2;
    m.settle_battle_summary(ghost_wins, P1, &report).unwrap();
    assert_eq!(m.seats[0].blood_damage_counter, 9);
    assert_eq!(m.seats[0].hand.len(), hand + 1);
}

#[test]
fn native_victory_training_80_rewards_only_the_real_winner() {
    let mut cfg = config(80);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(3_000_001, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    assert_eq!(m.seats[0].talents, [80]);
    let before = m.seats[0].chance;
    m.record_battle_win(1);
    assert_eq!(m.seats[0].chance, before);
    m.record_battle_win(0);
    assert_eq!(m.seats[0].chance, before + 2);
}

#[test]
fn post_battle_physique_carries_back_from_engine_for_real_fighters_not_ghost() {
    let mut cfg = config(11004);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(4000002, 5).unwrap();
    cfg.roster[1] = ProfileId::new(1000002, 5).unwrap();
    cfg.roster[2] = cfg.roster[1];
    let mut m = attached_economy_match(cfg);
    for (seat, s) in m.seats.iter_mut().enumerate() {
        s.talents.clear();
        s.xian_mo.strategies.clear();
        s.grid = vec![if seat == 0 { 10000004 } else { 2 }, 0, 0];
        s.eliminated = seat > 2;
    }
    let pairs = m.clone().pair_current_round().unwrap();
    let mirror = pairs.iter().find(|p| p.is_mirror).unwrap();
    let yanxue_with_physique = if mirror.p2 == 2 { 2 } else { 1 };
    let plain_yanxue = 3 - yanxue_with_physique;
    m.seats[0].physique_noheal = 5;
    let s = &mut m.seats[yanxue_with_physique];
    s.perms.insert("10023".into(), 6);
    s.perms.insert("10024".into(), 11);
    s.xian_mo.strategies = vec![strategy_pick(11004)];
    m.phase = GamePhase::Battle;
    let results = m.run_round_battles().unwrap();
    let (mirror, replay) = results.iter().find(|(p, _)| p.is_mirror).unwrap();
    assert_eq!(m.seats[0].physique_noheal, 6);
    assert_eq!(m.seats[0].perms.get("10023"), Some(&6));
    assert_eq!(m.seats[yanxue_with_physique].physique_noheal, 9);
    assert_eq!(m.seats[yanxue_with_physique].perms.get("10023"), Some(&9));
    assert_eq!(m.seats[plain_yanxue].physique_noheal, 0);
    assert_eq!(m.seats[plain_yanxue].perms.get("10023"), None);
    assert_eq!(m.seats[plain_yanxue].perms.get("10024"), Some(&6));

    let s = &mut m.seats[mirror.p2];
    s.physique_noheal = 0;
    s.perms.remove("10023");
    let ghost_owner = s.clone();
    assert!(replay.battle_end_intents.p2.end_physique > 0);
    m.apply_battle_end_intents(mirror.p2, &replay.battle_end_intents.p2, true);
    assert_eq!(m.seats[mirror.p2], ghost_owner);
}

#[test]
fn physique_cap_battle_intent_carries_207_and_7150_without_changing_ghost() {
    let mut cfg = config(7150);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(4_000_001, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    m.phase = GamePhase::Battle;
    m.seats[1].grid = vec![2];
    for (life, card, expected) in [
        (51, 2, 0), (50, 2, 3), (51, 207, 3), (50, 10207, 6), (50, 20207, 6),
    ] {
        let s = &mut m.seats[0];
        s.life = life;
        s.talents.clear();
        s.physique_noheal = 50;
        s.perms.insert("10023".into(), 50);
        s.perms.insert("10024".into(), 50);
        s.xian_mo.strategies = vec![strategy_pick(7150)];
        s.grid = vec![card];
        let f = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
        let outcome = m.run_battle(&f).unwrap();
        let side = &outcome.battle_end_intents.p1;
        assert_eq!(side.physique_cap_gain, expected, "life={life} card={card}");
        assert_eq!(outcome.battle_end_intents.p2.physique_cap_gain, 0);
        let ghost = m.seats[0].clone();
        m.apply_battle_end_intents(0, side, true);
        assert_eq!(m.seats[0], ghost);
        m.apply_battle_end_intents(0, side, false);
        assert_eq!(m.seats[0].perms["10024"], 50 + expected);
    }
}

#[test]
fn battle_end_intents_still_pay_exp_and_grant_for_seat_eliminated_in_battle() {
    let mut m = MatchState::new(config(900015)).unwrap();
    m.cards = Some(settle_table().into());
    m.seats[0].eliminated = true;
    m.seats[0].exp = 80;
    m.seats[0].grid = vec![9_000_015, 0, 0];
    let hand_before = m.seats[0].hand.len();
    let side = settle_side(vec![(9_000_015, 1)], 0);
    m.apply_battle_end_intents(0, &side, false);
    assert_eq!(m.seats[0].exp, 79);
    assert_eq!(m.seats[0].hand.len(), hand_before + 1);
}

#[test]
fn plan_settle_uses_end_deck_ids_for_in_battle_upgraded_unplayed_space_field() {
    let table = settle_table();
    let mut side = settle_side(vec![], 0);
    // Pre-battle grid holds two 1-star 9000015 (gain 1 each), but 1009 upgraded
    // the back 2 slots to 3-star 9020015 (gain 2 each) and neither was played.
    side.end_deck_ids = vec![19, 0, 0, 0, 0, 0, 9_020_015, 9_020_015];
    let plan = MatchState::plan_settle(
        Some(&table),
        &[19, 0, 0, 0, 0, 0, 9_000_015, 9_000_015],
        &side,
    );
    assert_eq!(plan.grants, 4);
    assert_eq!(plan.exp_pay, 4);
}

fn load_fixed_battle_tables() -> crate::tables::EnvTables {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    crate::tables::EnvTables::load_fixed(root).unwrap()
}

#[test]
fn hydrate_talent_temp_datas_prevents_spent_talent_27_from_retriggering() {
    let mut m = MatchState::new(config(270350)).unwrap();
    let tables = load_fixed_battle_tables();
    m.cards = Some(tables.cards.clone());
    m.talents = Some(tables.talents.clone());
    m.seats[0].talents = vec![27];
    m.seats[0].life = 4;
    m.seats[0].grid = vec![1_000_064, 350];
    let mut temp = std::collections::BTreeMap::new();
    temp.insert("27".into(), 0);
    m.hydrate_talent_temp_datas(0, &temp);
    assert!(m.seats[0].talent_27_upgraded);
    m.apply_win(0, Some(4), None);
    // Talent 27 was already spent (temp["27"] == 0), so 1000064 stays 1-star for 350.
    assert_eq!(m.seats[0].grid[0], 1_000_064);
}


#[test]
fn plan_settle_350_reads_end_deck_ids_after_in_battle_upgrades() {
    let table = settle_table();
    let mut side = settle_side(vec![], 0);
    // Pre-battle grid has 1-star 1000040, but in-battle upgrade (e.g. 画龙点睛)
    // leaves only 2-star 1010040 in end_deck_ids, so 350 finds no Lv1 card.
    side.end_deck_ids = vec![1_010_040, 350];
    let plan = MatchState::plan_settle(Some(&table), &[1_000_040, 350], &side);
    assert_eq!(plan.copies, 0);
    assert_eq!(plan.exp_pay, 0);
}

#[test]
fn post_battle_7011_skips_replay_ai_seats() {
    let mut m = MatchState::new(config(701101)).unwrap();
    let tables = load_fixed_battle_tables();
    m.cards = Some(tables.cards.clone());
    m.seats[0].replay_ai = true;
    m.seats[0].exp = 30;
    m.seats[0].grid = vec![19, 1_000_042, 0, 0, 0, 0, 0, 0];
    m.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![7011],
        selected: 7011,
    });
    m.apply_post_battle_hooks(0, 0);
    assert_eq!(m.seats[0].exp, 30, "replay_ai seat must not pay 7011 exp");
}

#[test]
fn plan_settle_202_reads_end_deck_ids_after_1009_upgrade() {
    let tables = load_fixed_battle_tables();
    let mut side = settle_side(vec![], 0);
    // 1009 (升阶之音) upgrades 202 (Lv1, param0=1) or 10202 (Lv2, param0=2)
    // to 20202 (Lv3, param0=3) during battle; settle must read end_deck_ids.
    side.end_deck_ids = vec![20_202];
    let plan_from_lv1 = MatchState::plan_settle(Some(&tables.cards), &[202], &side);
    assert_eq!(plan_from_lv1.element_draws, 3);
    assert_eq!(plan_from_lv1.exp_pay, 3);
    let plan_from_lv2 = MatchState::plan_settle(Some(&tables.cards), &[10_202], &side);
    assert_eq!(plan_from_lv2.element_draws, 3);
    assert_eq!(plan_from_lv2.exp_pay, 3);
}

#[test]
fn post_battle_7011_uses_engine_neighbor_mask_and_unified_seat_hand_cap() {
    let tables = load_fixed_battle_tables();
    let run = |grid: Vec<i64>, hand_len: usize, perm_cap_bonus: i64, mask: i64| -> i64 {
        let mut m = MatchState::new(config(701150)).unwrap();
        m.cards = Some(tables.cards.clone());
        m.seats[0].exp = 50;
        m.seats[0].grid = grid;
        m.seats[0].hand = vec![4_000_015; hand_len];
        if perm_cap_bonus != 0 {
            m.seats[0].perms.insert(super::super::HAND_CAP_BONUS.to_string(), perm_cap_bonus);
        }
        m.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![7011],
            selected: 7011,
        });
        m.apply_post_battle_hooks(0, mask);
        50 - m.seats[0].exp
    };
    // Authoritative engine mask overrides static grid classification:
    // mask = 4 | 1 | 2 pays 2 even on non-sword static grid (e.g. 50 swap / 万能剑).
    assert_eq!(run(vec![19, 4_000_015, 0, 0, 0, 0, 0, 0], 0, 0, 4 | 1 | 2), 2);
    // Authoritative mask = 4 (neither matched) pays 0 even if static grid had 云剑.
    assert_eq!(run(vec![19, 1_010_040, 0, 0, 0, 0, 0, 0], 0, 0, 4), 0);
    // Unified seat hand cap respects perms[10044] (HAND_CAP_BONUS):
    // inclusive cap: at 12 cards without bonus -> 1 paid; with +2 perm bonus -> 2 paid.
    assert_eq!(run(vec![19, 1_010_040, 0, 0, 0, 0, 0, 0], 12, 0, 4 | 1 | 2), 1);
    assert_eq!(run(vec![19, 1_010_040, 0, 0, 0, 0, 0, 0], 12, 2, 4 | 1 | 2), 2);
}

#[test]
fn settle_formation_202_element_draw_reads_end_deck_ids() {
    let tables = load_fixed_battle_tables();
    let mut m = MatchState::new(config(202099)).unwrap();
    m.cards = Some(tables.cards.clone());
    let entry = |card_id: i64| crate::card_pool::PoolEntry {
        name: card_id.to_string().into(), card_id, sect: Some(3), career: None,
        min_realm: 1, remaining: 4, owner: None,
    };
    // 7000003 = 木灵•芽 (wood), 7000006 = 火灵•灼心 (fire).
    m.pools = vec![Some(crate::card_pool::CardPool::from_entries(
        vec![entry(7_000_003), entry(7_000_006)],
        202099,
    ))];
    m.seats[0].level = 5;
    m.seats[0].grid = vec![7_000_003, 202];
    let mut side = settle_side(vec![], 0);
    side.end_deck_ids = vec![7_000_006, 20_202];
    m.apply_battle_end_intents(0, &side, false);
    assert_eq!(m.seats[0].hand, [7_000_006, 7_000_006, 7_000_006]);
}
