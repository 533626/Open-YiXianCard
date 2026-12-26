#[test]
fn wanxiang_only_rotates_the_opening_sect_pool_after_a_paid_choice() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(39001);
    c.season_mechanism = 10;
    c.roster[0] = ProfileId::new(4_000_004, 5).unwrap();
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    let before = m.pools[0].as_ref().unwrap().remaining_for_seat(4, None);
    let other = m.pools[0].as_ref().unwrap().remaining_for_seat(2, Some(5));
    m.seats[0].chance = 3;
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1, pendings: vec![39002, 39001, 24], selected: 0,
    }];
    let hand = m.seats[0].hand.clone();
    let pool = m.pools[0].take();
    assert!(m.step_select_xian_mo(0, 1).is_err());
    assert_eq!(m.seats[0].chance, 3);
    assert!(m.seats[0].xian_mo.held().is_empty());
    m.pools[0] = pool;
    m.step_select_xian_mo(0, 1).unwrap();
    let after = m.pools[0].as_ref().unwrap().remaining_for_seat(4, None);
    for (&id, &count) in &before {
        if (10_000_102..=10_000_109).contains(&id) {
            assert!(!after.contains_key(&id));
        } else {
            assert_eq!(after.get(&id), Some(&count));
        }
    }
    assert_eq!(before.len(), after.len());
    for id in 10_000_090..=10_000_097 {
        assert!(!before.contains_key(&id));
        assert!(matches!(after.get(&id), Some(6 | 8)));
    }
    assert_eq!(m.seats[0].xian_mo.temp_arr_datas[&39001],
        [10000097, 10000090, 10000091, 10000092, 10000093, 10000094, 10000095, 10000096]);
    assert_eq!(after[&10_000_090], 8);
    assert_eq!(after[&10_000_095], 6);
    assert_eq!(other, m.pools[0].as_ref().unwrap().remaining_for_seat(2, Some(5)));
    assert_eq!(m.seats[0].hand, hand);
    assert_eq!(m.seats[0].chance, 8);
    assert_eq!(crate::xian_mo::fixture_strategies(&m.seats[0].xian_mo).unwrap().0, vec![39001]);
    assert!(m.step_select_xian_mo(0, 1).is_err());
    assert_eq!(m.seats[0].chance, 8);

    // A sanitized opponent gets its public rotation, never private debits.
    m.seats[0].hand.clear();
    m.seats[0].grid.fill(0);
    m.pools[0].as_mut().unwrap().delete_by_card_id(10_000_090, 4);
    m.sanitize_clone_for_seat(1, 9876).unwrap();
    let public = m.pools[0].as_ref().unwrap().remaining_for_seat(4, None);
    assert_eq!(public[&10_000_090], 8);
    assert!(!public.contains_key(&10_000_102));
    assert!(crate::xian_mo::fixture_strategies(&m.seats[0].xian_mo).is_ok());
}

#[test]
fn shunqiziran_39002_grants_five_replace_chances_without_rotating_pool() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(39002);
    c.season_mechanism = 10;
    c.roster[0] = ProfileId::new(4_000_004, 5).unwrap();
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    let before = m.pools[0].as_ref().unwrap().remaining_for_seat(4, None);
    let hand = m.seats[0].hand.clone();
    m.seats[0].chance = 3;
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1, pendings: vec![39002, 39001, 24], selected: 0,
    }];
    m.step_select_xian_mo(0, 0).unwrap();
    assert_eq!(m.seats[0].chance, 8);
    assert_eq!(m.seats[0].hand, hand);
    assert!(!m.seats[0].xian_mo.wanxiang_rotated);
    assert!(!m.seats[0].xian_mo.temp_arr_datas.contains_key(&39001));
    assert_eq!(m.pools[0].as_ref().unwrap().remaining_for_seat(4, None), before);
    assert_eq!(crate::xian_mo::fixture_strategies(&m.seats[0].xian_mo).unwrap().0, vec![39002]);
}

#[test]
fn issue_2_and_4_regression_caps_and_shared_schedule() {
    let mut cfg = config(1);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    let mut m = MatchState::new(cfg).unwrap();
    let mut tables = crate::tables::EnvTables::load_fixed(std::path::Path::new("..")).unwrap();
    m.attach(&mut tables).unwrap();
    let s0 = &m.seats[0].xian_mo.npc_display;
    for (seat, st) in m.seats.iter().enumerate().skip(1) {
        assert_eq!(&st.xian_mo.npc_display, s0, "seat {seat} schedule must be shared");
    }
    for (seat, st) in m.seats.iter().enumerate() {
        assert_eq!(st.perms.get(PHYSIQUE_LIMIT), Some(&6), "seat {seat} R1 cap");
    }
    let non_dx = (0..SEAT_COUNT).find(|&i| m.seats[i].profile.character_id / 1_000_000 != 4).unwrap();
    m.seats[non_dx].perms.insert(PHYSIQUE_LIMIT.into(), 6);
    m.seats[non_dx].physique_noheal = 4;
    m.seats[non_dx].perms.insert(PHYSIQUE.into(), 4);
    m.seats[non_dx].add_clamped_physique(10);
    assert_eq!(m.seats[non_dx].effective_physique(), 6);
}

#[test]
fn single_pending_npc_shares_one_strategy_across_all_seats_and_enforces_no_character() {
    let mut cfg = config(17);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    let mut m = MatchState::new(cfg).unwrap();
    let mut tables = crate::tables::EnvTables::load_fixed(std::path::Path::new("..")).unwrap();
    m.attach(&mut tables).unwrap();
    let table_chars: Vec<i64> = m.seats.iter().map(|s| s.profile.character_id).collect();
    // Force NPC#30 (isSinglePendingNpc=true, all 27 strategies gated by NoCharacter) on R2.
    m.round = 2;
    for st in &mut m.seats {
        st.xian_mo.npc_display = vec![(2, 1), (30, 2), (12, 7)];
        st.xian_mo.strategies.retain(|s| s.id != 2);
    }
    m.xianmo_round_start().unwrap();
    let p0 = m.seats[0].xian_mo.pending_round(2).unwrap();
    assert_eq!(p0.pendings.len(), 2, "single pending + skip");
    let shared_sid = p0.pendings[0];
    assert!((30001..=30028).contains(&shared_sid));
    // Verify all 8 seats received the exact same strategy and NoCharacter excluded table characters.
    let xm = m.xianmo.as_ref().unwrap();
    let strat = xm.strategy(shared_sid).unwrap();
    assert!(strat.visit_eligible_in_context(30, table_chars[0], 2, 1, &table_chars, &[], &[], &[]));
    for (seat, st) in m.seats.iter().enumerate().skip(1) {
        let ps = st.xian_mo.pending_round(2).unwrap();
        assert_eq!(ps.pendings.len(), 2);
        assert_eq!(ps.pendings[0], shared_sid, "seat {seat} must share single pending strategy");
    }
    // Verify fork preserves the shared schedule and single-pending strategy.
    let mut forked = m.clone();
    forked.sanitize_clone_for_seat(0, 9999).unwrap();
    for opp in forked.seats.iter().skip(1) {
        assert_eq!(opp.xian_mo.npc_display, m.seats[0].xian_mo.npc_display);
        let op = opp.xian_mo.pending_round(2).unwrap();
        assert_eq!(op.pendings[0], shared_sid);
    }
}

#[test]
fn xianmo_round_start_enforces_career_round_and_card_check_exprs() {
    let mut cfg = config(29);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    let mut m = MatchState::new(cfg).unwrap();
    let mut tables = crate::tables::EnvTables::load_fixed(std::path::Path::new("..")).unwrap();
    m.attach(&mut tables).unwrap();
    // NPC#16 has CareerCheck strategies (16004..=16017) + RoundLessOrEqual <=11 (16003/16020/16023).
    m.round = 12;
    m.seats[0].career_id = None;
    m.seats[1].career_id = Some(1);
    for st in &mut m.seats {
        st.xian_mo.npc_display = vec![(2, 1), (16, 12), (12, 13)];
        st.xian_mo.strategies.retain(|s| s.id != 12);
    }
    m.xianmo_round_start().unwrap();
    let xm = m.xianmo.as_ref().unwrap();
    for seat in [0usize, 1usize] {
        let p = m.seats[seat].xian_mo.pending_round(12).unwrap();
        let careers: Vec<i64> = m.seats[seat].career_id.into_iter().collect();
        for &sid in p.pendings.iter().filter(|&&id| id >= 1000) {
            let row = xm.strategy(sid).unwrap();
            assert!(
                row.visit_eligible_in_context(
                    16,
                    m.seats[seat].profile.character_id,
                    12,
                    m.seats[seat].level,
                    &[],
                    &careers,
                    &[],
                    &[],
                ),
                "seat {seat} offered ineligible strategy {sid} at R12"
            );
            assert!(!matches!(sid, 16003 | 16020 | 16023), "R12 must exclude <=11 strategy {sid}");
        }
    }
    // CardCheck (type=0): 7031 requires a card with "灵阵" in hand/grid.
    let s7031 = xm.strategy(7031).unwrap();
    let cards = m.cards.as_deref().unwrap();
    let lingzhen_id = cards
        .names_by_id()
        .into_iter()
        .find_map(|(id, name)| name.contains("灵阵").then_some(id))
        .expect("lingzhen card exists");
    let ctx_empty = crate::xian_mo::OfferContext {
        round: 6,
        level: 3,
        cards: Some(cards),
        owned_cards: &[],
        ..Default::default()
    };
    let ctx_held = crate::xian_mo::OfferContext {
        round: 6,
        level: 3,
        cards: Some(cards),
        owned_cards: &[lingzhen_id],
        ..Default::default()
    };
    assert!(!s7031.visit_eligible_ctx(7, 3_000_002, &ctx_empty));
    assert!(s7031.visit_eligible_ctx(7, 3_000_002, &ctx_held));
}

#[test]
fn xianmo_npc_free_single_slot_refresh_consumes_charge_and_replaces_slot() {
    let mut cfg = config(41);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    let mut m = MatchState::new(cfg).unwrap();
    let mut tables = crate::tables::EnvTables::load_fixed(std::path::Path::new("..")).unwrap();
    m.attach(&mut tables).unwrap();
    // NPC#17 has refreshCount = 1 and a large strategy pool on R1.
    m.round = 1;
    for st in &mut m.seats {
        st.xian_mo.npc_display = vec![(17, 1), (12, 6), (13, 10)];
        st.xian_mo.strategies.clear();
    }
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].xian_mo.remaining_refresh_count, 1);
    assert!(m.legal_actions(0).unwrap().contains(&ActionKind::RefreshXianMoStrategy));
    let before = m.seats[0].xian_mo.pending_round(1).unwrap().pendings.clone();
    let skip_idx = before.len() - 1;
    // Refreshing the skip slot fails atomically without spending the charge.
    assert!(m.step(0, GlobalAction::RefreshXianMoStrategy { choice_index: skip_idx }).is_err());
    assert_eq!(m.seats[0].xian_mo.remaining_refresh_count, 1);
    // Refreshing slot 0 swaps in a distinct strategy and spends the single charge.
    m.step(0, GlobalAction::RefreshXianMoStrategy { choice_index: 0 }).unwrap();
    let after = m.seats[0].xian_mo.pending_round(1).unwrap().pendings.clone();
    assert_eq!(after.len(), before.len());
    assert_ne!(after[0], before[0]);
    assert!(!before.contains(&after[0]));
    assert_eq!(&after[1..], &before[1..]);
    assert_eq!(m.seats[0].xian_mo.remaining_refresh_count, 0);
    assert!(!m.legal_actions(0).unwrap().contains(&ActionKind::RefreshXianMoStrategy));
    assert!(m.step(0, GlobalAction::RefreshXianMoStrategy { choice_index: 0 }).is_err());
}

#[test]
fn picker_table_strategies_exclude_hidden_owner_and_non_s10_cards() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let cards = std::sync::Arc::clone(&tables.cards);
    let xm = std::sync::Arc::clone(&tables.xianmo);
    for sid in [7015i64, 7029, 10003, 15024, 18005] {
        for seed in 1u64..=12 {
            let mut state = crate::xian_mo::XianMoState::default();
            state.strategies.push(crate::xian_mo::XianMoSelection {
                id: 1,
                pendings: vec![sid, 25],
                selected: sid,
            });
            let mut hand = if sid == 18005 { vec![1_010_001] } else { vec![1_000_001] };
            let mut grid = vec![0; 8];
            let mut life = 80;
            let mut exp = 10;
            let mut rng = crate::offers::OfferRng::new(seed * 97 + sid as u64);
            let mut pool = tables.pool_for_season(1_000_001, seed, XIAN_MO_SEASON_MECHANISM).unwrap();
            pool.unlock(1, Some(1), 5);
            crate::xian_mo::apply_picker_use_guarded(
                &xm,
                &mut state,
                6,
                sid,
                &mut life,
                &mut hand,
                &mut exp,
                &mut grid,
                Some(&mut pool),
                Some(&cards),
                Some(1),
                5,
                1,
                &mut rng,
                &[],
            )
            .unwrap();
            let pick = state.pending_card_pick.as_ref().unwrap();
            assert!(!pick.candidates.is_empty(), "strategy {sid} produced candidates");
            for &cid in &pick.candidates {
                let base = cards.get(crate::cards::base_id(cid)).unwrap();
                assert!(!base.hidden, "strategy {sid} leaked hidden card {cid}");
                assert!(base.owner.is_none(), "strategy {sid} leaked owner card {cid}");
                assert!(
                    base.available_in_season(XIAN_MO_SEASON_MECHANISM),
                    "strategy {sid} leaked out-of-season card {cid}"
                );
            }
        }
    }
}

#[test]
fn mingtu_27005_sword_expansion_and_counter_increment_on_child_pick() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9301);
    cfg.season_mechanism = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 27005);
    m.seats[0].level = 3; // breaking through to L4 -> 95 -> [10095, 20095, 30095]
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![23, 20053, 20054, 20055];
    m.apply_mandatory_talents(0);
    let idx = m.seats[0]
        .talent_candidates
        .iter()
        .position(|&t| t == 10095)
        .expect("27005 must expand 95 into 10095 at L4");
    m.step(0, GlobalAction::SelectTalent { choice_index: idx })
        .unwrap();
    assert_eq!(m.seats[0].xian_mo.counters.get(&27005), Some(&1));
}

#[test]
fn fate_strategy_ming_l3_tiered_miss_compensation_and_pick_effects() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9302);
    cfg.season_mechanism = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    // 4002 (base 59, miss +1 chance) + 4015 (base 146, pick +1 physique_cap_bonus):
    // Even after picking 59 at L2, breaking through to L3 offers 10059 and 10146.
    hold_xianmo(&mut m, 0, 4002);
    m.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: 3,
        pendings: vec![4015, 24],
        selected: 4015,
    });
    m.seats[0].talents.push(59);
    m.seats[0].level = 2; // breaking through to L3
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![68, 10001, 10004, 10008];
    m.apply_mandatory_talents(0);
    assert!(m.seats[0].talent_candidates.contains(&10059));
    let idx_10146 = m.seats[0]
        .talent_candidates
        .iter()
        .position(|&t| t == 10146)
        .expect("4015 must inject tiered 10146 at L3");
    let chance_before = m.seats[0].chance;
    let cap_before = m.seats[0].xian_mo.physique_cap_bonus;
    // Picking 10146 triggers 4015's pick effect AND misses 4002's 10059 (+1 chance).
    m.step(0, GlobalAction::SelectTalent { choice_index: idx_10146 })
        .unwrap();
    assert_eq!(m.seats[0].xian_mo.physique_cap_bonus, cap_before + 1);
    assert_eq!(m.seats[0].chance, chance_before + 1);
}

#[test]
fn talent_refresh_preserves_mandatory_mingtu_and_fate_talents() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9303);
    cfg.season_mechanism = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 27013); // [82 (L2), 81 (L3), 83 (L4), 123 (L5)]
    m.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: 3,
        pendings: vec![4002, 24],
        selected: 4002,
    }); // base 59
    m.seats[0].level = 2; // breaking through to L3 -> 81 and 10059
    m.seats[0].xian_mo.refresh_talent_remaining = 1;
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![68, 10001, 10004, 10008];
    m.step(0, GlobalAction::RefreshTalentOffer).unwrap();
    assert!(m.seats[0].talent_candidates.contains(&81));
    assert!(m.seats[0].talent_candidates.contains(&10059));
}

#[test]
fn talent_119_charges_life_once_and_grants_two_star_sword_cards() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9304);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_002, 1).unwrap();
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].level = 4; // breaking through to L5 with 30119 (cost -10 life, 3x Lv2 sword >= JinDan)
    if let Some(Some(pool)) = m.pools.get_mut(0) {
        pool.unlock(1, Some(1), 4);
    }
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![22, 30119, 30001, 30004];
    let life_before = m.seats[0].life;
    let hand_before = m.seats[0].hand.len();
    m.step(0, GlobalAction::SelectTalent { choice_index: 1 }).unwrap();
    assert_eq!(m.seats[0].life, life_before - 10, "30119 must pay -10 life once, not -20");
    let granted = &m.seats[0].hand[hand_before..];
    assert_eq!(granted.len(), 3, "30119 must grant 3 two-star sword cards");
    let cards = m.cards.as_deref().unwrap();
    for &cid in granted {
        assert_eq!(crate::cards::card_star(cid), 2, "granted card {cid} must be 2-star");
        let base = cards.get(crate::cards::base_id(cid)).unwrap();
        assert!(base.name.contains('剑'), "granted card {} must contain 剑", base.name);
        assert!(base.realm >= 3, "30119 card {} must be JinDan+ (realm >= 3)", base.name);
    }
}

#[test]
fn talent_190_grants_exp_once_in_season_ten() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9305);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_006, 1).unwrap();
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].level = 2; // breaking through to L3 with native 190 (+1 exp)
    if let Some(Some(pool)) = m.pools.get_mut(0) {
        pool.unlock(1, Some(1), 2);
    }
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![190, 10001, 10004, 10008];
    let exp_before = m.seats[0].exp;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].exp, exp_before + 1, "190 must grant +1 exp once, not +2");
}
