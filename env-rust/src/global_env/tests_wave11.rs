fn attached(seed: u64) -> MatchState {
    let mut c = config(seed);
    c.season_mechanism = 10;
    attach_wave11(c)
}

fn attach_wave11(c: MatchConfig) -> MatchState {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    m
}

fn hold(m: &mut MatchState, seat: usize, id: i64) {
    m.seats[seat].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![id, 2001, 2002, 2],
        selected: id,
    }];
    m.seats[seat].xian_mo.temp_datas.insert(id, 0);
    m.seats[seat].xian_mo.counters.insert(id, 0);
}

fn fusable_card(m: &MatchState) -> i64 {
    let table = m.cards.as_ref().unwrap();
    table
        .names_by_id()
        .keys()
        .copied()
        .filter(|&c| crate::cards::hand_fuse_valid(table, c))
        .min()
        .expect("a fusable card exists")
}

#[test]
fn wave11_relearn_16_multiple_lessons_retain_received_cards_and_defer_future_grants() {
    let mut cfg = config(16);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    cfg.roster[0] = ProfileId::new(1_000_006, 1).unwrap();
    let mut m = attach_wave11(cfg);
    m.phase = GamePhase::Arrange;
    let s = &mut m.seats[0];
    s.exp = 40;
    s.level = 4;
    s.talents = vec![189, 190];
    s.hand = vec![1_000_026, 1_000_028];
    s.xian_mo.wujian_learned = vec![1_000_026, 1_000_039, 1_000_042, 1_000_028];
    s.wujian_cards = [0, 0, 1_000_042];
    s.resonance_cards = vec![1_000_026, 1_000_043];
    assert!(m.select_resonance(0, 16).is_err());
    assert_eq!(m.seats[0].talent_resonance_id, None);
    m.seats[0].resonance_cards = vec![1_000_040, 1_000_043];
    m.select_resonance(0, 16).unwrap();
    let s = &m.seats[0];
    assert_eq!(s.exp, 38);
    assert_eq!(s.hand, vec![1_000_026, 1_000_028, 1_000_040]);
    assert_eq!(s.xian_mo.wujian_learned, vec![1_000_040, 1_000_039, 1_000_042, 1_000_043]);
    assert_eq!(s.xian_mo.wujian_pending, vec![1_000_043]);
    assert!(s.daoyun_owed.contains(&1_000_043));
}

#[test]
fn wave11_sever_115_removes_first_realm_from_both_zones_and_pays_only_for_missing_slots() {
    let mut cfg = config(115);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    cfg.roster[0] = ProfileId::new(1_000_001, 1).unwrap();
    let mut m = attach_wave11(cfg);
    m.phase = GamePhase::TalentSelect;
    let s = &mut m.seats[0];
    s.talent_resonance_id = Some(115);
    s.level = 4;
    s.career_id = Some(1);
    s.talents = vec![18];
    s.exp = 60;
    s.hand = vec![1_010_002];
    s.grid = vec![1_000_001, 1_000_039, 0];
    s.talent_candidates = vec![42];
    s.resonance_removals = vec![1_000_001, 1_010_002];
    s.resonance_cards = vec![1_010_039, 1_000_050];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    let s = &m.seats[0];
    assert_eq!(s.exp, 58);
    assert_eq!(s.grid, vec![0, 1_000_039, 0]);
    assert_eq!(&s.hand[..2], &[1_010_039, 1_000_050]);
    assert_eq!(s.hand.len(), 4);
    assert!(s.hand.iter().all(|&c| m.cards.as_ref().unwrap().realm(c) > 1));
    let owned = m.pools[0].as_ref().unwrap().remaining_for_seat(1, s.career_id);
    assert!(owned.iter().all(|(&id, &n)| m.cards.as_ref().unwrap().realm(id) != 1 || n == 0));
}

#[test]
fn passive_life_draws_count_unmitigated_wins_and_actual_losses() {
    use crate::matchmaking::MatchPair;
    use yixian_engine::PlayerSide::{P1, P2};
    let mut m = attached(30008);
    m.phase = GamePhase::Battle;
    for (seat, strategy) in [(0, 30008), (1, 30002)] {
        hold(&mut m, seat, strategy);
        m.seats[seat].talents.clear();
        m.seats[seat].grid = vec![2, 0, 0];
    }
    let mut report = m.run_battle(&m.build_battle_fixture(0, 1, P1).unwrap()).unwrap();
    report.winner_side = P1;
    let pair = MatchPair { p1: 0, p2: 1, is_mirror: false };
    let hands = [m.seats[0].hand.len(), m.seats[1].hand.len()];
    for (base, actual, unspent, draws, loss_rem) in [(25, 20, 25, 0, 20), (34, 17, 29, 1, 12)] {
        let detail = report.life_detail.as_mut().unwrap();
        detail.base_damage = base;
        detail.actual_dealt = actual;
        report.final_life.as_mut().unwrap().p2 = m.seats[1].life - actual;
        m.settle_battle_summary(pair, P1, &report).unwrap();
        assert_eq!(m.seats[0].xian_mo.counters[&30008], unspent);
        assert_eq!(m.seats[0].xian_mo.temp_datas[&30008], draws);
        assert_eq!(m.seats[1].xian_mo.counters[&30002], loss_rem);
        assert_eq!(m.seats[1].xian_mo.temp_datas[&30002], 0);
    }
    assert_eq!(m.seats[0].hand.len(), hands[0] + 1);
    assert_eq!(m.seats[1].hand.len(), hands[1] + 1);
    let mirror = MatchPair { is_mirror: true, ..pair };
    report.life_detail.as_mut().unwrap().base_damage = 9;
    report.life_detail.as_mut().unwrap().actual_dealt = 0;
    m.settle_battle_summary(mirror, P1, &report).unwrap();
    assert_eq!(m.seats[0].xian_mo.counters[&30008], 8);
    assert_eq!(m.seats[0].xian_mo.temp_datas[&30008], 2);
    assert_eq!(m.seats[0].hand.len(), hands[0] + 2);
    assert_eq!(m.seats[1].xian_mo.counters[&30002], 12);
    report.winner_side = P2;
    m.settle_battle_summary(mirror, P1, &report).unwrap();
    assert_eq!(m.seats[0].xian_mo.counters[&30008], 8);
}

#[test]
fn wave11_blood_damage_tracks_total_draws_and_uses_the_pre_win_tier() {
    let mut m = attached(116);
    let s = &mut m.seats[0];
    s.talents = vec![114, 115];
    s.blood_damage_draws = 2;
    s.blood_damage_counter = 18;
    s.talent_resonance_id = Some(116);
    m.select_blood_resonance(0, 116);
    m.trigger_blood_damage(0, 1);
    assert_eq!(m.seats[0].blood_damage_counter, 0);
    assert_eq!(m.seats[0].blood_damage_draws, 3);
    assert_eq!(m.seats[0].resonance_flags["116"], 1);
    m.trigger_blood_damage(0, 51);
    assert_eq!(m.seats[0].blood_damage_counter, 0);
    assert_eq!(m.seats[0].blood_damage_draws, 5);
    assert_eq!(m.seats[0].resonance_flags["116"], 2);
}

#[test]
fn wave11_blood_burn_at_floor_is_not_a_victory() {
    let mut m = attached(23);
    m.config.max_rounds = 20;
    m.phase = GamePhase::RoundSettle;
    let s = &mut m.seats[0];
    s.talents = vec![114, 115];
    s.life = 31;
    s.blood_damage_counter = 20;
    s.talent_resonance_id = Some(23);
    m.settle_round().unwrap();
    assert_eq!(m.seats[0].life, 30);
    assert_eq!(m.seats[0].blood_damage_draws, 1);
    assert_eq!(m.seats[0].blood_damage_counter, 0);
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[0].life, 30);
    assert_eq!(m.seats[0].blood_damage_counter, 8);
}

#[test]
fn wave11_blood_guards_expire_and_do_not_spend_ordinary_locks() {
    let mut m = attached(106);
    let s = &mut m.seats[0];
    s.life = 8;
    s.talents = vec![19, 7, 151];
    s.talent_resonance_id = Some(106);
    s.blood_loss_counter = 6;
    let size = s.hand.len();
    m.select_blood_resonance(0, 106);
    assert_eq!(m.apply_exact_battle_loss(0, 1, 7, Some(7), false).unwrap(), 0);
    let s = &m.seats[0];
    assert_eq!((s.life, s.blood_loss_counter, s.hand.len()), (8, 0, size + 2));
    assert_eq!(s.loss_chance_counter, 0);
    assert_eq!(s.resonance_flags["106"], 1);
    assert!(!s.life_lock_used);
    assert_eq!(m.apply_exact_battle_loss(0, 1, 7, Some(7), false).unwrap(), 7);
    assert!(m.seats[0].life_lock_used);
    m.seats[1].life = 90;
    m.seats[1].talent_resonance_id = Some(27);
    m.select_blood_resonance(1, 27);
    assert_eq!(m.seats[1].life, 110);
    m.apply_win(1, None, None);
    assert_eq!(m.seats[1].resonance_flags["27"], 0);
    m.apply_life_damage(1, 7).unwrap();
    assert_eq!(m.seats[1].life, 103);
}

#[test]
fn wave11_study_fourth_and_sixth_replacement() {
    let mut m = attached(114);
    m.phase = GamePhase::Arrange;
    m.seats[0].talents = vec![29];
    m.seats[0].talent_resonance_id = Some(114);
    for trigger in [4, 5, 6] {
        m.seats[0].refine_count = 8 * trigger - 1;
        m.seats[0].hand = vec![2];
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].hand.len(), 1);
        assert_eq!(m.seats[0].hand[0] == 12, trigger != 5);
    }
}

#[test]
fn wave11_lamp_28_awakening_only_replaces_the_recurring_draw() {
    for (round, strategy, fixed) in [(11, false, 0), (12, false, 1), (10, true, 0), (12, true, 1)] {
        let mut m = attached(118);
        m.config.max_rounds = 20;
        m.round = round;
        m.phase = GamePhase::TalentSelect;
        if strategy { hold(&mut m, 0, 7107); }
        let s = &mut m.seats[0];
        s.hand.clear();
        s.level = 5;
        // Isolate 28 from talent 37's separate breakthrough grant.
        s.talents.clear();
        s.talent_resonance_id = Some(118);
        s.talent_candidates = vec![28];
        s.exp = 90;
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].exp, 89);
        assert_eq!(m.seats[0].hand.len(), 1);
        assert_eq!(m.seats[0].hand.iter().filter(|&&c| c == 46).count(), fixed);
        m.phase = GamePhase::RoundSettle;
        m.settle_round().unwrap();
        assert_eq!(m.seats[0].hand.iter().filter(|&&c| c == 46).count(), fixed + 1);
        if strategy {
            assert_eq!(m.seats[0].hand.last(), Some(&46));
            assert_eq!(m.seats[0].exp, 90);
        }
    }
}

fn sword_base(m: &MatchState, realm: i64) -> i64 {
    let table = m.cards.as_ref().unwrap();
    table
        .names_by_id()
        .keys()
        .copied()
        .filter(|&c| {
            crate::cards::card_star(c) == 1
                && table.realm(c) == realm
                && table
                    .get(c)
                    .map(|i| i.name.contains('剑'))
                    .unwrap_or(false)
        })
        .min()
        .expect("a sword base exists")
}

#[test]
fn wave11_seen_opening_hand_and_23040_loss_bonus() {
    let mut m = attached(11001);
    for c in m.seats[0].hand.clone() {
        assert!(
            m.seats[0].xian_mo.seen_base_cards.contains(&crate::cards::base_id(c)),
            "opening card {c} seen"
        );
    }
    hold(&mut m, 0, 23040);
    m.apply_battle_outcome(0, false, 0.0, 1, None).unwrap();
    assert_eq!(m.seats[0].xian_mo.curiosity_cap_bonus, 1);
    m.apply_exact_battle_loss(0, 90, 10, None, false).unwrap();
    assert_eq!(m.seats[0].xian_mo.curiosity_cap_bonus, 2);
    m.apply_battle_outcome(0, true, 0.0, 1, None).unwrap();
    assert_eq!(m.seats[0].xian_mo.curiosity_cap_bonus, 2);
}

#[test]
fn wave11_23041_talent19_opens_pick_and_23068_cap_bonus() {
    let mut m = attached(11002);
    hold(&mut m, 0, 23041);
    m.seats[0].talents = vec![19];
    let hand0 = m.seats[0].hand.len();
    m.apply_life_damage(0, 36).unwrap();
    assert_eq!(m.seats[0].life, 64);
    let pick = m.seats[0].xian_mo.pending_card_pick.clone().unwrap();
    assert_eq!(pick.strategy_id, 23041);
    assert_eq!(pick.candidates.len(), 3);
    assert!(pick.remove_from_pool);
    assert_eq!(m.seats[0].hand.len(), hand0, "pick defers the draw");
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].hand.len(), hand0 + 1);
    let next = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap();
    assert_eq!(next.strategy_id, 23041);
    assert!(next.candidates.iter().all(|&id| m.pools[0].as_ref().unwrap()
        .live_entries().any(|entry| entry.card_id == id)));
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand.len(), hand0 + 2);
    assert!(m.seats[0].xian_mo.pending_card_pick.is_none());
    let mut m = attached(11003);
    hold(&mut m, 0, 23068);
    m.seats[0].talents = vec![151];
    let chance0 = m.seats[0].chance;
    m.apply_life_damage(0, 13).unwrap();
    assert_eq!(m.seats[0].chance, chance0 + 2);
    assert_eq!(m.seats[0].xian_mo.physique_cap_bonus, 2);
}

#[test]
fn pending_23041_resolves_after_the_last_copy_is_spent() {
    let mut m = attached(11002);
    hold(&mut m, 0, 23041);
    m.seats[0].talents = vec![19];
    m.seats[0].hand.clear();
    let last = 4_000_002;
    let mut entry = m.pools[0]
        .as_ref()
        .unwrap()
        .live_entries()
        .find(|e| e.card_id == last)
        .unwrap()
        .clone();
    entry.remaining = 1;
    let mut pool = crate::card_pool::CardPool::from_entries(vec![entry], 11);
    pool.unlock(2, None, 1);
    m.pools[0] = Some(pool);
    m.apply_life_damage(0, 36).unwrap();
    let pick = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap();
    assert_eq!(pick.candidates, [last]);

    let mut exchange = m.clone();
    exchange.seats[0].hand.push(last);
    exchange.seats[0].chance = 2;
    exchange.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(exchange.seats[0].hand, [-1]);
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[0].hand, [last, -1]);
    for state in [&mut m, &mut exchange] {
        assert_eq!(state.pools[0].as_ref().unwrap().remaining_total(), 0);
        state.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }).unwrap();
        assert!(state.seats[0].xian_mo.pending_card_pick.is_none());
        assert_eq!(state.pools[0].as_ref().unwrap().remaining_total(), 0);
    }
    // Both the stale first offer and the second draw pay the exhausted-pool fallback.
    assert_eq!(m.seats[0].hand, [last, -1, -1, -1]);
    assert_eq!(exchange.seats[0].hand, [-1, -1, -1]);
}

#[test]
fn blood_loss_queues_behind_an_existing_pick_and_rechecks_stock() {
    let mut m = attached(11002);
    hold(&mut m, 0, 23041);
    m.seats[0].talents = vec![19];
    let mut entry = m.pools[0].as_ref().unwrap().live_entries()
        .find(|e| e.card_id == 4_000_002).unwrap().clone();
    entry.remaining = 1;
    let mut pool = crate::card_pool::CardPool::from_entries(vec![entry], 11);
    pool.unlock(2, None, 1);
    m.pools[0] = Some(pool);
    m.seats[0].hand.clear();
    crate::xian_mo::open_static_pick(&mut m.seats[0].xian_mo, 136, vec![22]);
    m.apply_life_damage(0, 18).unwrap();
    m.apply_life_damage(0, 19).unwrap();
    assert_eq!(m.seats[0].blood_loss_counter, 1);
    assert!(m.seats[0].hand.is_empty());
    assert!(m.step(0, GlobalAction::PickXianMoCard { choice_index: 1 }).is_err());
    assert_eq!(m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap().strategy_id, 136);
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap().strategy_id, 23041);
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, [22, 4_000_002, -1]);
    assert!(m.seats[0].xian_mo.pending_card_pick.is_none());
}

#[test]
fn blood_loss_counts_life_paid_instead_of_a_replacement_chance() {
    let mut m = attached(27646);
    hold(&mut m, 0, 30019);
    let s = &mut m.seats[0];
    s.talents = vec![19];
    s.blood_loss_counter = 17;
    s.first_replace_free = false;
    s.chance = 3;
    s.life = 20;
    let hand = s.hand.len();
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    let s = &m.seats[0];
    assert_eq!((s.life, s.chance, s.blood_loss_counter), (18, 3, 1));
    assert_eq!(s.hand.len(), hand + 1);
    m.step(0, GlobalAction::UseXianMo { strategy_id: 30019 }).unwrap();
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    let s = &m.seats[0];
    assert_eq!((s.life, s.chance, s.blood_loss_counter), (18, 2, 1));
    assert_eq!(s.hand.len(), hand + 1);
}

#[test]
fn wave11_refine_hooks_23044_and_23060() {
    let mut m = attached(11004);
    hold(&mut m, 0, 23044);
    m.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: 2,
        pendings: vec![23060, 2001, 2002, 2],
        selected: 23060,
    });
    m.seats[0].xian_mo.counters.insert(23060, 0);
    m.seats[0].talents.push(189);
    m.seats[0].hand = vec![10000004];
    m.seats[0].xian_mo.wujian_learned = vec![10000004];
    m.seats[0].physique_noheal = 5;
    let chance0 = m.seats[0].chance;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].chance, chance0 + 1, "23044 learned refine");
    assert_eq!(m.seats[0].physique_noheal, 6, "23060 physique refine");
    m.seats[0].hand = vec![10000005, 10000004];
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].physique_noheal, 6, "23060 excludes zero physique even if mentioned");
    m.seats[0].perms.insert("10024".into(), 6);
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].physique_noheal, 6, "23060 respects the physique cap");
    let mut m = attached(11005);
    hold(&mut m, 0, 23044);
    m.seats[0].hand = vec![10000004];
    let chance0 = m.seats[0].chance;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].chance, chance0);
}

#[test]
fn wave11_23046_fuse_counts_toward_talent29() {
    let mut m = attached(11006);
    hold(&mut m, 0, 23046);
    let c = fusable_card(&m);
    m.seats[0].talents = vec![29];
    m.seats[0].refine_count = 7;
    m.seats[0].hand = vec![c, c];
    m.step(0, GlobalAction::Feed { hand_index: 0, grid_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].refine_count, 8, "fuse counts as study");
    assert_eq!(m.seats[0].hand.len(), 2);
    assert!(m.seats[0].hand.contains(&(c + 10_000)));
    let mut m = attached(11007);
    let c = fusable_card(&m);
    m.seats[0].talents = vec![29];
    m.seats[0].hand = vec![c, c];
    m.step(0, GlobalAction::Feed { hand_index: 0, grid_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].refine_count, 0);
    assert_eq!(m.seats[0].hand.len(), 1);
}

#[test]
fn wave11_23048_breakthrough_pick_and_23077_star_up() {
    let mut m = attached(11008);
    hold(&mut m, 0, 23048);
    m.seats[0].talents = vec![37];
    m.seats[0].level = 1;
    m.seats[0].exp = 9;
    let hp0 = m.seats[0].extra_max_hp;
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].level, 2);
    assert_eq!(m.seats[0].extra_max_hp, hp0 - 1, "TALENT_37 penalty stands");
    let pick = m.seats[0].xian_mo.pending_card_pick.clone().unwrap();
    assert_eq!(pick.strategy_id, 23048);
    assert_eq!(pick.candidates.len(), 3);
    assert!(pick.remove_from_pool);
    let mut m = attached(11009);
    hold(&mut m, 0, 23077);
    let sword = sword_base(&m, 3);
    m.seats[0].wujian_cards[0] = sword;
    m.seats[0].level = 2;
    m.seats[0].exp = 9;
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].level, 3);
    assert!(m.seats[0].hand.contains(&(sword + 10_000)));
    assert_eq!(m.seats[0].wujian_cards[0], 0);
}

#[test]
fn wave11_112_lesson_uses_sustain_type_and_preserves_learned_ids() {
    let mut m = attached(11012);
    m.seats[0].level = 3;
    m.seats[0].talent_resonance_id = Some(112);
    m.seats[0].wujian_cards[1] = 1_000_065;
    m.seats[0].xian_mo.wujian_learned = vec![1_000_065];
    m.seats[0].hand.clear();
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, [1_020_065]);
    // 水月剑阵 mentions a duration, but is not a 持续 card.
    crate::xian_mo::open_static_pick(&mut m.seats[0].xian_mo, 190, vec![1_000_041]);
    m.phase = GamePhase::Arrange;
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, [1_020_065, 1_010_041]);
    assert_eq!(m.seats[0].xian_mo.wujian_learned, [1_000_065, 1_000_041]);
}

#[test]
fn wave11_23077_applies_when_190_is_delivered_but_not_to_an_unrelated_copy() {
    let mut m = attached(11013);
    let sword = 1_000_026;
    m.seats[0].hand.clear();
    m.seats[0].level = 2;
    m.seats[0].daoyun_owed = vec![sword];
    m.seats[0].wujian_cards = [0; 3];
    crate::xian_mo::open_static_pick(&mut m.seats[0].xian_mo, 190, vec![sword]);
    m.phase = GamePhase::Arrange;
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }).unwrap();
    assert!(m.seats[0].hand.is_empty());
    hold(&mut m, 0, 23077);
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    m.seats[0].hand.sort();
    assert_eq!(m.seats[0].hand, [sword, sword + 10_000]);
    assert!(m.seats[0].xian_mo.wujian_pending.is_empty());
    assert!(m.seats[0].daoyun_owed.is_empty());
}

#[test]
fn wave11_23051_breakthrough_extra_draw() {
    let mut m = attached(11010);
    hold(&mut m, 0, 23051);
    m.seats[0].talents = vec![194];
    m.seats[0].level = 1;
    m.seats[0].exp = 20;
    let hand0 = m.seats[0].hand.len();
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![66];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].level, 2);
    assert_eq!(m.seats[0].exp, 14);
    assert_eq!(m.seats[0].hand.len(), hand0 + 6);
}

#[test]
fn wave11_23078_memory_fuse_without_talent() {
    let mut m = attached(11011);
    hold(&mut m, 0, 23078);
    let c = fusable_card(&m);
    m.seats[0].hand = vec![c, c + 10_000];
    m.seats[0].physique_noheal = 3;
    m.step(0, GlobalAction::FuseMemory { first: 0, second: 1 })
        .unwrap();
    assert!(m.seats[0].hand.contains(&(c + 20_000)));
    assert_eq!(m.seats[0].physique_noheal, 0);
    let mut m = attached(11012);
    hold(&mut m, 0, 23078);
    let c = fusable_card(&m);
    m.seats[0].hand = vec![c, c + 10_000];
    m.seats[0].physique_noheal = 2;
    let before = m.seats[0].clone();
    assert!(m
        .step(0, GlobalAction::FuseMemory { first: 0, second: 1 })
        .is_err());
    assert_eq!(m.seats[0], before);
    let mut m = attached(11013);
    hold(&mut m, 0, 23078);
    let c = fusable_card(&m);
    m.seats[0].talents = vec![186];
    m.seats[0].hand = vec![c, c + 10_000];
    m.seats[0].physique_noheal = 0;
    m.step(0, GlobalAction::FuseMemory { first: 0, second: 1 })
        .unwrap();
    assert!(m.seats[0].hand.contains(&(c + 20_000)));
}

#[test]
fn memory_fuse_payment_and_cultivation() {
    for (talents, strategy, resonance, cost) in [
        (vec![186], 0, None, 3), (vec![], 23078, None, 3),
        (vec![186], 23078, None, 0), (vec![], 30022, None, 0),
        (vec![186], 0, Some(59), 0), (vec![], 23078, Some(59), 0),
    ] {
        let mut m = attached(11014);
        if strategy != 0 { hold(&mut m, 0, strategy); }
        let c = fusable_card(&m);
        m.seats[0].talents = talents;
        m.seats[0].talent_resonance_id = resonance;
        let filler = 4_000_013;
        for (first, second, expected) in [
            (0, 2, vec![filler, c + 20_000, filler]),
            (2, 0, vec![c + 20_000, filler, filler]),
        ] {
            let s = &mut m.seats[0];
            s.hand = vec![c + 10_000, filler, c, filler];
            s.physique_noheal = 3;
            s.perms.insert("10023".into(), 3);
            let exp = s.exp;
            m.step(0, GlobalAction::FuseMemory { first, second }).unwrap();
            let s = &m.seats[0];
            assert_eq!((&s.hand, s.exp, s.effective_physique()), (&expected, exp + 1, 3 - cost));
        }
    }
}

#[test]
fn victory_raises_physique_cap_before_carry_four_times() {
    let mut m = attached(11015);
    m.seats[0].talents = vec![183];
    m.seats[0].perms.insert("10024".into(), 23);
    let side = yixian_engine::SideEndIntents {
        played_base_ids: vec![], played_card_stars: vec![], doubled_effect_base_ids: vec![],
        doubled_effect_stars: vec![], jin_mao_shu_draws: 0, san_wei_huan_replace: 0,
        card_rewards: None,
        end_debuff_stacks: 0, end_anima: 0, end_hexagram: 0, end_7011_neighbor_mask: 0, end_7110_upgrades: 0, end_physique: 28,
        physique_cap_gain: 0,
        permanent_changes: Vec::new(),
        end_deck_ids: Vec::new(),
    };
    for (winner, expected) in [(0,24), (1,24), (0,25), (0,26), (0,27), (0,27)] {
        m.record_battle_win(winner);
        m.apply_battle_end_intents(0, &side, false);
        assert_eq!(m.seats[0].effective_physique(), expected);
        assert_eq!(m.seats[0].effective_physique_cap(), expected);
    }
}

#[test]
fn talent_draw_state_after_scroll_does_not_stack_lamp() {
    let mut m = attached(12031);
    hold(&mut m, 0, 10002);
    let s = &mut m.seats[0];
    s.level = 5;
    s.exp = 60;
    s.talents = vec![37, 105, 39, 40, 28];
    s.extra_draw_per_round = 1;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 10002 }).unwrap();
    assert_eq!(m.seats[0].extra_draw_per_round, 0);
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![28];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].extra_draw_per_round, 1);
}

#[test]
fn talent_draw_state_after_scroll_keeps_earned_career_and_other_realms() {
    for (lost, pending) in [(84, false), (30188, true), (30188, false)] {
        let mut m = attached(12034);
        hold(&mut m, 0, 10002);
        let s = &mut m.seats[0];
        s.level = 5;
        s.exp = 60;
        s.talents = vec![37, 188, 10188, 40, lost];
        s.talent_84_ready = lost == 84;
        s.fzjx_careers.insert(2, 1);
        s.pending_fzjx_levels = vec![3];
        if pending {
            s.pending_fzjx_levels.push(5);
        } else if lost == 30188 {
            s.fzjx_careers.insert(5, 2);
        }
        m.step(0, GlobalAction::UseXianMo { strategy_id: 10002 }).unwrap();
        let s = &m.seats[0];
        assert!(!s.talent_84_ready);
        assert_eq!(s.fzjx_careers.get(&2), Some(&1));
        assert_eq!(s.fzjx_careers.get(&5).copied(), (lost == 30188 && !pending).then_some(2));
        assert_eq!(s.pending_fzjx_levels, [3]);
    }
}

#[test]
fn talent_draw_state_after_fork_uses_public_lamp_only() {
    let mut m = attached(12032);
    m.round = 11;
    for seat in [1, 2] {
        let s = &mut m.seats[seat];
        s.career_id = Some(1);
        s.level = 5;
        s.hand.clear();
        s.talents = vec![37, 105, 39, 40, if seat == 1 { 28 } else { 30008 }];
        s.extra_draw_per_round = 9;
    }
    m.sanitize_clone_for_seat(0, 12033).unwrap();
    assert_eq!(m.seats[1].extra_draw_per_round, 1);
    assert_eq!(m.seats[2].extra_draw_per_round, 0);
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[1].hand.len(), 5);
    assert_eq!(m.seats[2].hand.len(), 4);
}

#[test]
fn wave11_10002_talent_repick_and_16001_career_reselect() {
    let mut m = attached(11014);
    hold(&mut m, 0, 10002);
    m.seats[0].level = 1;
    m.seats[0].talents = vec![66, 9];
    let before = m.seats[0].clone();
    assert!(m.step(0, GlobalAction::UseXianMo { strategy_id: 10002 }).is_err());
    assert_eq!(m.seats[0], before, "LianQi gate fails closed");
    m.seats[0].level = 2;
    let exp0 = m.seats[0].exp;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 10002 })
        .unwrap();
    assert_eq!(m.seats[0].level, 1, "the pending re-pick drops the current realm");
    assert_eq!(m.seats[0].talents, vec![66], "current-realm talent lost");
    assert!(!m.seats[0].talent_candidates.is_empty(), "fresh offer");
    let cost = 2;
    assert_eq!(m.seats[0].exp, exp0 - cost);
    assert_eq!(m.seats[0].life, 90);
    assert_eq!(m.seats[0].xian_mo.counters.get(&10002), Some(&1));
    let offered = m.seats[0].talent_candidates[0];
    m.phase = GamePhase::TalentSelect;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 2);
    assert_eq!(m.seats[0].talents, vec![66, offered]);
    let mut m = attached(11015);
    hold(&mut m, 0, 16001);
    m.seats[0].career_id = Some(2);
    m.seats[0].level = 3;
    let remaining_before: i64 = m.pools[0]
        .as_ref()
        .unwrap()
        .entries
        .iter()
        .filter(|e| e.career == Some(2))
        .map(|e| e.remaining)
        .sum();
    assert!(remaining_before > 0);
    m.step(0, GlobalAction::UseXianMo { strategy_id: 16001 })
        .unwrap();
    assert_eq!(m.seats[0].career_id, None);
    let remaining_after: i64 = m.pools[0]
        .as_ref()
        .unwrap()
        .entries
        .iter()
        .filter(|e| e.career == Some(2))
        .map(|e| e.remaining)
        .sum();
    assert_eq!(remaining_after, 0, "old-career copies purged");
    m.step(0, GlobalAction::SelectCareer { career_id: 3 })
        .unwrap();
    assert_eq!(m.seats[0].career_id, Some(3));
}

#[test]
fn wave11_picker_resolve_extras() {
    let mut cfg = config(11016);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    cfg.roster[0] = ProfileId::new(1_000_006, 1).unwrap();
    let mut m = attach_wave11(cfg);
    hold(&mut m, 0, 7015);
    m.step(0, GlobalAction::UseXianMo { strategy_id: 7015 })
        .unwrap();
    let pick = m.seats[0].xian_mo.pending_card_pick.clone().unwrap();
    assert_eq!(pick.candidates.len(), 4);
    let chosen = pick.candidates[0];
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 })
        .unwrap();
    assert!(m.seats[0].hand.contains(&chosen));
    assert!(m
        .seats[0]
        .xian_mo
        .wujian_learned
        .contains(&crate::cards::base_id(chosen)));
    let mut m = attached(11017);
    hold(&mut m, 0, 7029);
    m.step(0, GlobalAction::UseXianMo { strategy_id: 7029 })
        .unwrap();
    let pick = m.seats[0].xian_mo.pending_card_pick.clone().unwrap();
    assert_eq!(pick.candidates.len(), 5);
    let chosen = pick.candidates[1];
    let table = m.cards.clone().unwrap();
    let idx = crate::xian_mo::wuxing_element_index(table.get(chosen).unwrap()).unwrap();
    let want = ["metal", "wood", "water", "fire", "earth"][idx];
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 1 })
        .unwrap();
    assert_eq!(m.seats[0].hand.last(), Some(&chosen));
    assert_eq!(m.seats[0].innate_element.as_deref(), Some(want));
}

#[test]
fn wave11_scroll_retry_and_deferred_grant() {
    let mut m = attached(11018);
    hold(&mut m, 0, 10001);
    m.step(0, GlobalAction::UseXianMo { strategy_id: 10001 })
        .unwrap();
    let n = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap().candidates.len();
    assert_eq!(n, 3);
    let hand0 = m.seats[0].hand.len();
    m.step(0, GlobalAction::PickXianMoCard { choice_index: n })
        .unwrap();
    assert_eq!(m.seats[0].hand.len(), hand0, "retry grants nothing");
    assert_eq!(m.seats[0].life, 100, "retry pays no life");
    assert_eq!(m.seats[0].xian_mo.scroll_retry_strategy, Some(10001));
    assert_eq!(m.seats[0].xian_mo.counters.get(&10001), Some(&1));
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].life, 99, "449 charges at the next round start");
    assert_eq!(m.seats[0].xian_mo.scroll_retry_strategy, None);
    assert_eq!(m.seats[0].xian_mo.counters.get(&10001), None);
    let mut m = attached(11019);
    hold(&mut m, 0, 10001);
    m.seats[0].level = 1;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 10001 })
        .unwrap();
    let chosen = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap().candidates[0];
    let hand0 = m.seats[0].hand.len();
    let exp0 = m.seats[0].exp;
    let pool_before: i64 = m.pools[0]
        .as_ref()
        .unwrap()
        .entries
        .iter()
        .find(|e| e.card_id == chosen)
        .map(|e| e.remaining)
        .unwrap_or(0);
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].life, 90, "choose pays 10 life");
    assert_eq!(m.seats[0].hand.len(), hand0, "realm not reached: deferred");
    assert_eq!(m.seats[0].xian_mo.scroll_pending_grants, vec![(chosen, 10001)]);
    m.round = 2;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].hand.len(), hand0);
    m.seats[0].level = 5;
    m.round = 3;
    m.xianmo_round_start().unwrap();
    assert!(m.seats[0].hand.contains(&chosen));
    assert_eq!(m.seats[0].exp, exp0 - 1, "grant pays 1 exp");
    let pool_after: i64 = m.pools[0]
        .as_ref()
        .unwrap()
        .entries
        .iter()
        .find(|e| e.card_id == chosen)
        .map(|e| e.remaining)
        .unwrap_or(0);
    if pool_before > 0 {
        assert_eq!(pool_after, pool_before + 5, "5 pool copies added");
    } else {
        assert_eq!(pool_after, 5);
    }
    let mut m = attached(11020);
    hold(&mut m, 0, 10003);
    m.seats[0].level = 5;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 10003 })
        .unwrap();
    let chosen = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap().candidates[0];
    let exp0 = m.seats[0].exp;
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].life, 90);
    assert!(m.seats[0].hand.contains(&chosen));
    assert_eq!(m.seats[0].exp, exp0 - 1);
    assert!(m.seats[0].xian_mo.scroll_pending_grants.is_empty());
}

#[test]
fn scroll_retry_449_charges_actual_loss_once_and_preserves_last_life() {
    for life in [1, 2] {
        let mut m = attached(11021);
        hold(&mut m, 0, 10003);
        let threshold = m.talents.as_ref().unwrap().get(19).unwrap().other_params[0];
        m.seats[0].life = life;
        m.seats[0].talents = vec![19];
        m.seats[0].blood_loss_counter = threshold - 1;
        m.step(0, GlobalAction::UseXianMo { strategy_id: 10003 }).unwrap();
        let pick = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap();
        assert_eq!(pick.choices().last(), Some(449));
        let hand = m.seats[0].hand.len();
        let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
        plans[0].xianmo_card_rank = vec![481, 449];
        m.apply_replace_wave(&plans).unwrap();
        assert_eq!(m.seats[0].xian_mo.scroll_retry_strategy, Some(10003));
        assert_eq!(m.seats[0].life, life);
        assert_eq!(m.seats[0].hand.len(), hand);
        m.phase = GamePhase::RoundSettle;
        m.advance_phase().unwrap();
        assert_eq!(m.seats[0].life, 1);
        assert_eq!(m.seats[0].hand.len(), hand + usize::from(life == 2));
        assert_eq!(m.seats[0].blood_loss_counter, if life == 2 { 0 } else { threshold - 1 });
        assert!(!m.seats[0].xian_mo.counters.contains_key(&10003));
        assert!(m.seats[0].xian_mo.scroll_retry_strategy.is_none());
        m.step(0, GlobalAction::UseXianMo { strategy_id: 10003 }).unwrap();
    }
}

#[test]
fn final_wave_3013_fixture_branches() {
    let mut m = attached(12001);
    hold(&mut m, 0, 3013);
    m.phase = GamePhase::Battle;
    m.round = 5;
    m.seats[0].xian_mo.armed_3013 = true;
    let extra0 = m.seats[0].extra_max_hp;
    let life0 = m.seats[0].life;
    let f = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
    assert_eq!(f.players.p1.extra_max_hp, Some(extra0));
    assert_eq!(f.players.p1.last_round_life, Some(life0));
    assert_eq!(f.players.p1.permanent_buff_temp_datas.get("10060"), Some(&10));
    assert_eq!(f.players.p1.permanent_buff_temp_datas.get("20078"), Some(&1));
    m.seats[1].exp = m.seats[0].exp + 3;
    let f2 = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P2).unwrap();
    assert_eq!(f2.players.p1.permanent_buff_temp_datas.get("17"), Some(&1));
    assert_eq!(f2.players.p1.extra_max_hp, Some(extra0));
    m.seats[1].exp = m.seats[0].exp;
    let f3 = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P2).unwrap();
    assert_eq!(f3.players.p1.extra_max_hp, Some(extra0));
    assert_eq!(f3.players.p1.permanent_buff_temp_datas.get("10060"), Some(&10));
    let mut m2 = attached(12002);
    hold(&mut m2, 0, 3013);
    m2.phase = GamePhase::Battle;
    m2.round = 5;
    m2.seats[0].xian_mo.armed_3013 = true;
    let _ = m2.run_round_battles().unwrap();
    assert!(!m2.seats[0].xian_mo.armed_3013);
}

#[test]
fn final_wave_7121_post_battle_and_cap() {
    let mut m = attached(12003);
    hold(&mut m, 0, 7121);
    m.phase = GamePhase::Battle;
    let side = yixian_engine::SideEndIntents {
        played_base_ids: Vec::new(),
        played_card_stars: Vec::new(),
        doubled_effect_base_ids: Vec::new(),
        doubled_effect_stars: Vec::new(),
        jin_mao_shu_draws: 0,
        san_wei_huan_replace: 0,
        card_rewards: None,
        end_debuff_stacks: 10,
        end_anima: 0,
        end_hexagram: 0,
        end_7011_neighbor_mask: 0,
        end_7110_upgrades: 0,
        end_physique: 0,
        physique_cap_gain: 0,
        permanent_changes: Vec::new(),
        end_deck_ids: Vec::new(),
    };
    let hp0 = m.seats[0].extra_max_hp;
    m.apply_battle_end_intents(0, &side, false);
    assert_eq!(m.seats[0].physique_noheal, 5);
    assert_eq!(m.seats[0].perms.get("10023"), Some(&5));
    assert_eq!(m.seats[0].extra_max_hp, hp0 + 1);
    let side4 = yixian_engine::SideEndIntents { end_debuff_stacks: 4, ..side.clone() };
    let hp1 = m.seats[0].extra_max_hp;
    m.apply_battle_end_intents(0, &side4, false);
    assert_eq!(m.seats[0].physique_noheal, 6);
    assert_eq!(m.seats[0].extra_max_hp, hp1);
    m.seats[0].perms.insert("10024".to_string(), 8);
    m.apply_battle_end_intents(0, &side, false);
    assert_eq!(m.seats[0].physique_noheal, 8);
}

#[test]
fn final_wave_sword_forging_cap_and_exports() {
    let mut m = attached(12004);
    m.seats[0].talents = vec![92];
    m.seats[0].sword_forging_attack = 18;
    m.phase = GamePhase::Battle;
    m.record_sword_forging_after_battle(0, false);
    m.settle_sword_forging(0);
    assert_eq!(m.seats[0].sword_forging_attack, 18);
    hold(&mut m, 0, 7134);
    m.record_sword_forging_after_battle(0, false);
    assert_eq!(m.seats[0].sword_forging_attack, 18);
    m.settle_sword_forging(0);
    assert_eq!(m.seats[0].sword_forging_attack, 19);
    let mut m2 = attached(12005);
    hold(&mut m2, 0, 23043);
    m2.seats[0].talents = vec![92];
    m2.round = 3;
    m2.phase = GamePhase::Battle;
    m2.record_sword_forging_after_battle(0, true);
    assert_eq!(m2.seats[0].sword_forging_attack, 0);
    assert!(!m2.seats[0].perms.contains_key("20088"));
    m2.phase = GamePhase::RoundSettle;
    m2.settle_round().unwrap();
    m2.settle_sword_forging(0); // the same result cannot pay twice
    assert_eq!(m2.seats[0].sword_forging_attack, 1);
    assert_eq!(m2.seats[0].perms["20088"], 1);
    let mut m3 = attached(12006);
    hold(&mut m3, 0, 23043);
    m3.seats[0].talents = vec![92];
    m3.round = 2;
    m3.phase = GamePhase::Battle;
    m3.record_sword_forging_after_battle(0, true);
    m3.settle_sword_forging(0);
    assert!(!m3.seats[0].perms.contains_key("20088"));
    assert_eq!(m3.seats[0].sword_forging_attack, 1);
    let mut m4 = attached(12007);
    m4.seats[0].sword_forging_attack = 4;
    m4.phase = GamePhase::Battle;
    let f = m4.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
    assert_eq!(f.players.p1.talent_temp_datas.get("92"), Some(&4));
    let mut m5 = attached(12008);
    m5.phase = GamePhase::Battle;
    let f5 = m5.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
    assert!(!f5.players.p1.talent_temp_datas.contains_key("92"));
    let mut m6 = attached(12009);
    hold(&mut m6, 0, 7134);
    m6.round = 4;
    m6.phase = GamePhase::Arrange;
    m6.xianmo_round_start().unwrap();
    assert_eq!(m6.seats[0].sword_forging_attack, 1);
    m6.xianmo_round_start().unwrap();
    assert_eq!(m6.seats[0].sword_forging_attack, 1);
}

#[test]
fn sword_7012_repick_after_fork_does_not_grant_another_huashen_reward() {
    let mut cfg = config(12012);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    cfg.roster[1] = ProfileId::new(1_000_005, 1).unwrap();
    let mut m = attach_wave11(cfg);
    m.phase = GamePhase::Arrange;
    m.round = 13;
    m.seats[1].level = 5;
    m.seats[1].career_id = Some(1);
    m.seats[1].talents = vec![92, 10_093, 20_094, 10_095, 30_096];
    hold(&mut m, 1, 7012);
    m.sanitize_clone_for_seat(0, 12013).unwrap();
    let hand = m.seats[1].hand.clone();
    let stock = m.pools[1].as_ref().unwrap().remaining_for_seat(1, Some(1));
    m.step(1, GlobalAction::UseXianMo { strategy_id: 7012 }).unwrap();
    m.step(1, GlobalAction::SelectSwordEffect { talent_id: 96, choice_index: 1 }).unwrap();
    assert_eq!(m.seats[1].talents, [92, 10_093, 20_094, 10_095, 20_096]);
    assert_eq!(m.seats[1].sword_embryo_choices, [(96, 1)]);
    assert_eq!(m.seats[1].hand, hand);
    assert_eq!(m.pools[1].as_ref().unwrap().remaining_for_seat(1, Some(1)), stock);
    assert!(!m.seats[1].xian_mo.sword_repick_armed);
    assert!(m.step(1, GlobalAction::SelectSwordEffect { talent_id: 95, choice_index: 1 }).is_err());
}

#[test]
fn final_wave_7012_select_and_repick() {
    let mut m = attached(12010);
    m.phase = GamePhase::Arrange;
    m.round = 1;
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![7012, 2001, 2002, 2],
        selected: 0,
    }];
    m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].sword_forging_attack, 0);
    assert_eq!(m.seats[0].perms["20088"], 4);
    m.seats[0].talents = vec![93];
    m.seats[0].sword_embryo_choices = vec![(93, 0)];
    m.step(0, GlobalAction::UseXianMo { strategy_id: 7012 }).unwrap();
    m.step(0, GlobalAction::SelectSwordEffect { talent_id: 93, choice_index: 1 }).unwrap();
    assert_eq!(m.seats[0].sword_embryo_choices, vec![(93, 1)]);
    assert!(!m.seats[0].xian_mo.sword_repick_armed);
    assert!(matches!(
        m.step(0, GlobalAction::SelectSwordEffect { talent_id: 93, choice_index: 0 }),
        Err(GlobalError::IllegalAction(_))
    ));
    let mut m2 = attached(12011);
    hold(&mut m2, 0, 7012);
    m2.phase = GamePhase::Arrange;
    m2.seats[0].talents = vec![93];
    m2.seats[0].sword_embryo_choices = Vec::new();
    m2.seats[0].xian_mo.sword_repick_armed = true;
    m2.step(0, GlobalAction::SelectSwordEffect { talent_id: 93, choice_index: 0 }).unwrap();
    assert_eq!(m2.seats[0].sword_embryo_choices, vec![(93, 0)]);
    assert!(m2.seats[0].xian_mo.sword_repick_armed);
}

#[test]
fn final_wave_7081_and_2013() {
    let mut m = attached(12012);
    hold(&mut m, 0, 7081);
    m.phase = GamePhase::Arrange;
    m.round = 5;
    m.seats[0].chance = 3;
    let table = m.cards.clone().unwrap();
    let wuxing: i64 = table.names_by_id().into_keys().find(|&c| {
        table.get(c).and_then(crate::xian_mo::wuxing_element_index).is_some()
            && crate::cards::card_star(c) == 1
    }).unwrap();
    let elem = table.get(wuxing).and_then(crate::xian_mo::wuxing_element_index).unwrap();
    let next = match elem { 0 => 2, 1 => 3, 2 => 1, 3 => 4, _ => 0 };
    let realm = table.realm(wuxing);
    m.seats[0].hand = vec![wuxing];
    m.step(0, GlobalAction::UseXianMo { strategy_id: 7081 }).unwrap();
    assert!(m.seats[0].xian_mo.armed_7081);
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert!(!m.seats[0].xian_mo.armed_7081);
    let got = m.seats[0].hand[0];
    assert_eq!(table.get(got).and_then(crate::xian_mo::wuxing_element_index), Some(next));
    assert_eq!(table.realm(got), realm);
    assert_eq!(crate::cards::card_star(got), 1);
    m.step(0, GlobalAction::UseXianMo { strategy_id: 7081 }).unwrap();
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].xian_mo.counters[&7081], 2);
    assert!(!m.seats[0].xian_mo.armed_7081);
    let mut m2 = attached(12013);
    hold(&mut m2, 0, 7081);
    m2.phase = GamePhase::Arrange;
    m2.round = 5;
    m2.seats[0].chance = 3;
    m2.seats[0].hand = vec![1];
    m2.seats[0].xian_mo.armed_7081 = true;
    m2.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert!(m2.seats[0].xian_mo.armed_7081);
    let mut m3 = attached(12014);
    hold(&mut m3, 0, 2013);
    m3.phase = GamePhase::Arrange;
    m3.round = 5;
    m3.seats[0].perms.insert("10024".to_string(), 20);
    m3.seats[0].physique_noheal = 3;
    m3.step(0, GlobalAction::UseXianMo { strategy_id: 2013 }).unwrap();
    assert_eq!(m3.seats[0].physique_noheal, 15);
    assert_eq!(m3.seats[0].perms.get("10023"), Some(&15));
    assert_eq!(m3.seats[0].xian_mo.counters.get(&2013), Some(&1));
    assert!(matches!(
        m3.step(0, GlobalAction::UseXianMo { strategy_id: 2013 }),
        Err(GlobalError::IllegalAction(_))
    ));
    m3.seats[0].xian_mo.physique_cap_bonus = 2;
    m3.phase = GamePhase::Battle;
    let f = m3.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
    assert_eq!(f.players.p1.permanent_buff_temp_datas.get("10024"), Some(&22));
}

#[test]
fn physique_noheal_syncs_into_battle_fixture_10023() {
    let mut m = attached(12015);
    m.phase = GamePhase::Battle;
    m.seats[0].physique_noheal = 7;
    let f = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
    assert_eq!(f.players.p1.permanent_buff_temp_datas.get("10023"), Some(&7));
}

#[test]
fn opportunity_talent_draws_one_voucher_from_its_printed_realm() {
    let base = attached(53);
    for (talent, realm) in [(53, 2), (10053, 3), (20053, 4), (30053, 5)] {
        let prefix = 99_000_000 + (realm - 1) * 10_000;
        let expected = std::collections::BTreeSet::from([prefix + 1, prefix + 2, prefix + 3]);
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..32 {
            let mut m = base.clone();
            m.config.seed = seed;
            m.seats[0].level = realm - 1;
            m.seats[0].talent_candidates = vec![talent];
            m.seats[0].hand.clear();
            m.phase = GamePhase::TalentSelect;
            m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
            assert_eq!(m.seats[0].hand.len(), 1);
            seen.insert(m.seats[0].hand[0]);
        }
        assert_eq!(seen, expected);
    }
}

#[test]
fn build_27644787_env_xianmo_30008_30013_30018_30019_31006_31010_31019() {
    // 30008 cap: at most 3 cards drawn cumulatively.
    let mut m = attached(27644);
    hold(&mut m, 0, 30008);
    let h0 = m.seats[0].hand.len();
    m.accum_threshold_draws(0, 150, 30008, 30);
    assert_eq!(m.seats[0].hand.len(), h0 + 3);
    assert_eq!(m.seats[0].xian_mo.temp_datas.get(&30008), Some(&3));
    assert_eq!(m.seats[0].xian_mo.counters.get(&30008), Some(&60));
    m.accum_threshold_draws(0, 60, 30008, 30);
    assert_eq!(m.seats[0].hand.len(), h0 + 3);
    assert_eq!(m.seats[0].xian_mo.counters.get(&30008), Some(&120));

    // 30013 cap: at most +12 replace chances cumulatively.
    let mut m = attached(27645);
    hold(&mut m, 0, 30013);
    let c0 = m.seats[0].chance;
    for _ in 0..8 {
        m.apply_win(0, None, None);
    }
    assert_eq!(m.seats[0].chance, c0 + 12);
    assert_eq!(m.seats[0].xian_mo.counters.get(&30013), Some(&12));

    // 30019: Switch active prioritizes spending 2 life instead of chance; disabled uses chance.
    let mut m = attached(27646);
    hold(&mut m, 0, 30019);
    m.phase = GamePhase::Arrange;
    m.seats[0].chance = 5;
    m.seats[0].life = 20;
    m.seats[0].first_replace_free = false;
    let card = m.seats[0].hand[0];
    let _ = card;
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].life, 18);
    assert_eq!(m.seats[0].chance, 5);
    m.step(0, GlobalAction::UseXianMo { strategy_id: 30019 }).unwrap();
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].life, 18);
    assert_eq!(m.seats[0].chance, 4);

    // 31006: round 14 upgrades card 15 to 10015.
    let mut m = attached(27647);
    hold(&mut m, 0, 31006);
    m.seats[0].hand = vec![15];
    m.seats[0].grid = vec![15, 0, 0];
    let mut hand = m.seats[0].hand.clone();
    let mut grid = m.seats[0].grid.clone();
    let (mut life, mut extra, mut exp, mut chance) = (50, 0, 10, 3);
    let mut rng = crate::offers::OfferRng::new(1);
    crate::xian_mo::fire_round_start(
        m.xianmo.as_deref().unwrap(),
        &mut m.seats[0].xian_mo,
        1_000_003,
        14,
        None,
        None,
        &mut hand,
        &mut grid,
        &mut life,
        &mut extra,
        &mut exp,
        &mut chance,
        5,
        None,
        &mut rng,
    )
    .unwrap();
    assert_eq!(hand, vec![10_015]);
    assert_eq!(grid[0], 10_015);
    assert_eq!(m.seats[0].xian_mo.temp_datas[&31006], 1);

    // 31010: external attack also works without the personal forging talent.
    let mut m = attached(27648);
    hold(&mut m, 0, 31010);
    m.round = 6;
    m.seats[0].talents.clear();
    m.record_sword_forging_after_battle(0, false);
    assert_eq!(m.seats[0].sword_forging_attack, 0);
    assert_eq!(m.seats[0].perms["20088"], 1);
    m.seats[0].talents.push(10_096);
    m.record_sword_forging_after_battle(0, false);
    assert_eq!(m.seats[0].perms["20088"], 1);

    // 31019: ActiveCountable draws 1 current-realm 后招 card and spends 1 exp (max 1 use).
    let mut m = attached(27649);
    hold(&mut m, 0, 31019);
    m.phase = GamePhase::Arrange;
    m.seats[0].level = 3;
    m.seats[0].exp = 10;
    let h0 = m.seats[0].hand.len();
    m.step(0, GlobalAction::UseXianMo { strategy_id: 31019 }).unwrap();
    assert_eq!(m.seats[0].exp, 9);
    assert_eq!(m.seats[0].xian_mo.counters.get(&31019), Some(&1));
    assert_eq!(m.seats[0].hand.len(), h0 + 1);
    let drawn = *m.seats[0].hand.last().unwrap();
    let info = m.cards.as_ref().unwrap().get(drawn).unwrap();
    assert!(info.desc.contains("[后招]"));
    assert!(matches!(
        m.step(0, GlobalAction::UseXianMo { strategy_id: 31019 }),
        Err(GlobalError::IllegalAction(_))
    ));
}
