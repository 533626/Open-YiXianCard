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
    cfg.roster[0] = ProfileId::new(1_000_001, 1).unwrap();
    cfg.season_mechanism = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    // 4002 (base 59, miss +1 chance) + 4008 (base 16, pick -1 exp + draw sword-intent card):
    // Even after picking 59 at L2, breaking through to L3 offers 10059 and 10016.
    hold_xianmo(&mut m, 0, 4002);
    m.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: 3,
        pendings: vec![4008, 24],
        selected: 4008,
    });
    m.seats[0].talents.push(59);
    m.seats[0].level = 2; // breaking through to L3
    if let Some(Some(pool)) = m.pools.get_mut(0) {
        pool.unlock(1, Some(1), 2);
    }
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![68, 10001, 10004, 10008];
    m.apply_mandatory_talents(0);
    assert!(m.seats[0].talent_candidates.contains(&10059));
    let idx_10016 = m.seats[0]
        .talent_candidates
        .iter()
        .position(|&t| t == 10016)
        .expect("4008 must inject tiered 10016 at L3");
    let chance_before = m.seats[0].chance;
    let exp_before = m.seats[0].exp;
    let hand_before = m.seats[0].hand.len();
    // Picking 10016 (+1 exp itself) triggers 4008's pick effect (-1 exp + draw)
    // AND misses 4002's 10059 (+1 chance).
    m.step(0, GlobalAction::SelectTalent { choice_index: idx_10016 })
        .unwrap();
    assert_eq!(m.seats[0].exp, exp_before);
    assert_eq!(m.seats[0].hand.len(), hand_before + 1);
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

#[test]
fn card_381_fuses_with_spirit_or_agility_card_for_talent_266_and_30024() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9306);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(4_000_006, 1).unwrap();
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    let cards = m.cards.as_deref().unwrap();
    let spirit_card = cards
        .names_by_id()
        .into_keys()
        .find(|&id| {
            crate::cards::card_star(id) == 1
                && cards.contains(id + 10_000)
                && cards.get(id).is_some_and(|c| {
                    !c.hidden
                        && !c.no_upgrade
                        && c.sect == Some(4)
                        && (c.desc.contains("灵气") || c.desc.contains("身法"))
                })
        })
        .expect("must find 1-star sect-4 spirit/agility card");
    m.seats[0].talents.push(266);
    m.seats[0].hand = vec![10_381, spirit_card];
    m.seats[0].grid = vec![0; 4];
    m.phase = GamePhase::Arrange;
    let exp_before = m.seats[0].exp;
    // Feed 2-star 381 (hidden=true) into 1-star spirit/agility card in hand -> upgrades target to 2-star!
    m.step(0, GlobalAction::Feed { hand_index: 0, grid_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, vec![spirit_card + 10_000]);
    assert_eq!(m.seats[0].exp, exp_before + 1);
    // Also verify strategy 30024 works without Talent 266.
    m.seats[0].talents.clear();
    hold_xianmo(&mut m, 0, 30024);
    m.seats[0].hand = vec![10_381, spirit_card];
    m.step(0, GlobalAction::Feed { hand_index: 0, grid_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, vec![spirit_card + 10_000]);
}

#[test]
fn talent_27_low_life_upgrades_one_star_deck_card_once() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9307);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_003, 1).unwrap();
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].talents.push(27);
    m.seats[0].life = 25;
    let own_card = m
        .cards
        .as_deref()
        .unwrap()
        .names_by_id()
        .into_keys()
        .find(|&id| {
            crate::cards::card_star(id) == 1
                && m.cards
                    .as_deref()
                    .unwrap()
                    .get(id)
                    .is_some_and(|c| c.owner == Some(1_000_003))
        })
        .expect("Long Yao must have an owner card");
    let normal_card = 1_000_001;
    m.seats[0].grid = vec![normal_card, own_card, 0];
    // Drop life from 25 -> 18 (<= 20): upgrades owner card first, marks talent_27_upgraded = true.
    m.apply_life_damage(0, 7).unwrap();
    assert_eq!(m.seats[0].life, 18);
    assert!(m.seats[0].talent_27_upgraded);
    assert_eq!(m.seats[0].grid[1], own_card + 10_000);
    assert_eq!(m.seats[0].grid[0], normal_card);
    // Second damage below 20 must NOT trigger again.
    m.apply_life_damage(0, 5).unwrap();
    assert_eq!(m.seats[0].grid[0], normal_card);
}

#[test]
fn talent_188_fzjx_unlocks_secondary_and_duplicate_primary_career_pools() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9308);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_001, 1).unwrap();
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].career_id = Some(1); // primary Elixirist
    m.seats[0].level = 2;
    if let Some(Some(pool)) = m.pools.get_mut(0) {
        pool.unlock(1, Some(1), 2);
    }
    let career1_before: i64 = m.pools[0]
        .as_ref()
        .unwrap()
        .live_entries()
        .filter(|e| e.career == Some(1) && e.min_realm <= 3)
        .map(|e| e.remaining)
        .sum();
    let career2_before: i64 = m.pools[0]
        .as_ref()
        .unwrap()
        .live_entries()
        .filter(|e| e.career == Some(2) && e.min_realm <= 3)
        .map(|e| e.remaining)
        .sum();
    assert_eq!(career2_before, 0);
    // Pick Talent 10188 (L3 FZJX) during breakthrough to L3.
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![10_188, 10001, 10004, 10008];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].pending_fzjx_levels, vec![3]);
    // In Arrange, SelectCareer is legal for FZJX! Pick secondary career 2 (Fuluist).
    m.phase = GamePhase::Arrange;
    assert!(m.legal_actions(0).unwrap().contains(&ActionKind::SelectCareer));
    m.step(0, GlobalAction::SelectCareer { career_id: 2 }).unwrap();
    assert_eq!(m.seats[0].career_id, Some(1), "primary career must stay 1");
    assert_eq!(m.seats[0].fzjx_careers.get(&3), Some(&2));
    assert!(m.seats[0].pending_fzjx_levels.is_empty());
    let career2_after: i64 = m.pools[0]
        .as_ref()
        .unwrap()
        .live_entries()
        .filter(|e| e.career == Some(2) && e.min_realm <= 3)
        .map(|e| e.remaining)
        .sum();
    assert!(career2_after > 0, "FZJX career 2 stock must be live in pool");
    // Breakthrough to L4 unlocks L4 cards of the secondary FZJX career 2!
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![68, 10001, 10004, 10008];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    let career2_l4: i64 = m.pools[0]
        .as_ref()
        .unwrap()
        .live_entries()
        .filter(|e| e.career == Some(2) && e.min_realm == 4)
        .map(|e| e.remaining)
        .sum();
    assert!(career2_l4 > 0, "breakthrough to L4 must unlock L4 FZJX career 2 cards");
    // Second FZJX pick (e.g. picking own career 1 again at L4) boosts primary career stock!
    m.phase = GamePhase::Arrange;
    m.seats[0].pending_fzjx_levels.push(4);
    m.step(0, GlobalAction::SelectCareer { career_id: 1 }).unwrap();
    let career1_after: i64 = m.pools[0]
        .as_ref()
        .unwrap()
        .live_entries()
        .filter(|e| e.career == Some(1) && e.min_realm <= 4)
        .map(|e| e.remaining)
        .sum();
    assert!(career1_after > career1_before, "duplicate primary FZJX must add stock");
}

#[test]
fn npc40_active_pick_adds_special_copies_and_defers_grant_until_realm() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9309);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_001, 1).unwrap();
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].level = 3; // JinDan: below L4/L5 card realm -> grant must defer!
    m.seats[0].exp = 20;
    if let Some(Some(pool)) = m.pools.get_mut(0) {
        pool.unlock(1, Some(1), 3);
    }
    hold_xianmo(&mut m, 0, 40003); // Cloud Sword NPC#40 strategy
    m.phase = GamePhase::Arrange;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 40003 }).unwrap();
    let pick = m.seats[0]
        .xian_mo
        .pending_card_pick
        .clone()
        .expect("40003 opens 4-card pick");
    assert_eq!(pick.candidates.len(), 4);
    let chosen = pick.candidates[0]; // first 2 are special (hidden=true) L4/L5 cards
    let cards = m.cards.as_deref().unwrap();
    assert!(cards.get(chosen).unwrap().hidden);
    let card_realm = cards.realm(chosen);
    assert!(card_realm >= 4);
    let hand_before = m.seats[0].hand.len();
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }).unwrap();
    // Deferred because seat level 3 < card_realm (4 or 5):
    assert_eq!(m.seats[0].hand.len(), hand_before);
    assert_eq!(m.seats[0].xian_mo.temp_arr_datas.get(&40003), Some(&vec![chosen]));
    assert_eq!(m.seats[0].xian_mo.temp_datas.get(&40003), Some(&chosen));
    // Pool must have gained 5 copies of the special hidden card!
    let pool_copies: i64 = m.pools[0]
        .as_ref()
        .unwrap()
        .entries
        .iter()
        .filter(|e| e.card_id == chosen)
        .map(|e| e.remaining)
        .sum();
    assert_eq!(pool_copies, 5, "special NPC#40 pick must inject 5 copies into pool");
    // Break through up to card_realm -> deferred card delivers immediately and temp_datas resets to 0!
    while m.seats[0].level < card_realm {
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![68, 10001, 10004, 10008];
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    }
    assert!(m.seats[0].hand.contains(&chosen), "deferred NPC#40 card must deliver on breakthrough");
    assert_eq!(m.seats[0].xian_mo.temp_datas.get(&40003), Some(&0));
}

#[test]
fn refine_product_fires_shared_hooks_and_special_cards_4_31_33_34_35_46_321() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9310);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(3_000_001, 1).unwrap();
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].level = 3; // JinDan (< 5) to verify 38001 works below HuaShen!
    if let Some(Some(pool)) = m.pools.get_mut(0) {
        pool.unlock(3, Some(1), 4);
    }
    m.phase = GamePhase::Arrange;
    hold_xianmo(&mut m, 0, 30007);
    m.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: 2,
        pendings: vec![33006, 24],
        selected: 33006,
    });
    m.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: 3,
        pendings: vec![38001, 24],
        selected: 38001,
    });
    m.seats[0].xian_mo.temp_datas.insert(38001, 33); // 小鱼干 tracked by 38001
    m.seats[0].life = 20;
    let max_hp_0 = m.seats[0].extra_max_hp;
    let chance_0 = m.seats[0].chance;
    // Refine Card 33 (小鱼干: +1 maxHp, +2 life) -> ALSO triggers 38001 (+5 maxHp, +5 chance),
    // 33006 (+1 maxHp because desc contains 生命), 30007 (+1 counter), and refine_count +1!
    m.seats[0].hand = vec![33, 35, 4, 321, 31, 46];
    let water_card = {
        let cards = m.cards.as_deref().unwrap();
        let mut ids: Vec<i64> = cards
            .names_by_id()
            .into_keys()
            .filter(|&id| {
                crate::cards::card_star(id) == 1
                    && crate::cards::is_refinable_normal(cards, id)
                    && cards.get(id).is_some_and(|c| !c.hidden && c.name.contains("水灵"))
            })
            .collect();
        ids.sort_unstable();
        ids[0]
    };
    m.seats[0].grid = vec![water_card + 10_000, 0, 0];
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].life, 22);
    assert_eq!(m.seats[0].extra_max_hp, max_hp_0 + 1 + 5 + 1);
    assert_eq!(m.seats[0].chance, chance_0 + 5);
    assert_eq!(m.seats[0].refine_count, 1);
    assert_eq!(m.seats[0].xian_mo.counters.get(&30007), Some(&1));

    // Refine Card 35 (逗猫棒): +1 chance!
    let chance_before_35 = m.seats[0].chance;
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].chance, chance_before_35 + 1);

    // Refine Card 4 (七星灯): sets life to 50!
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].life, 50);

    // Refine Card 321 (幻•镜像鲛珠): exp -1 (+1 base = net 0) and copies base_id(grid[0]) to hand!
    let exp_before_321 = m.seats[0].exp;
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].exp, exp_before_321);
    assert!(m.seats[0].hand.contains(&water_card));

    // Refine Card 31 (五行传承): draws 2 JinDan+ water cards!
    let hand_before_31 = m.seats[0].hand.len();
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    let drawn_31 = &m.seats[0].hand[hand_before_31 - 1..];
    assert_eq!(drawn_31.len(), 2);
    let cards = m.cards.as_deref().unwrap();
    for &c in drawn_31 {
        assert!(cards.realm(c) >= 3);
        assert_eq!(
            crate::xian_mo::wuxing_element_index(cards.get(c).unwrap()),
            crate::xian_mo::wuxing_element_index(cards.get(water_card).unwrap())
        );
    }

    // Refine Card 46 (道韵气息): triggers DaoYun AND grants chosen higher-realm card immediately!
    let idx_46 = m.seats[0].hand.iter().position(|&c| c == 46).unwrap();
    m.step(0, GlobalAction::RefineProduct { hand_index: idx_46 }).unwrap();
    assert!(m.seats[0].daoyun_immediate);
    assert!(!m.seats[0].daoyun_candidates.is_empty());
    let l5_card = m
        .cards
        .as_deref()
        .unwrap()
        .names_by_id()
        .into_keys()
        .find(|&id| m.cards.as_deref().unwrap().realm(id) == 5 && crate::cards::card_star(id) == 1)
        .unwrap();
    m.seats[0].daoyun_candidates = vec![l5_card];
    m.phase = GamePhase::DaoyunSelect;
    m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 }).unwrap();
    assert!(m.seats[0].hand.contains(&l5_card), "Card 46 must grant L5 DaoYun card immediately at L3");
    assert!(m.seats[0].daoyun_owed.is_empty());
    assert!(!m.seats[0].daoyun_immediate);
}

#[test]
fn replace_7000109_prefers_grid0_wuxing_and_card_421_refines_ronghui() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9311);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(3_000_001, 1).unwrap();
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    let cards = m.cards.as_deref().unwrap();
    // replace_chance_gain must NOT fire on Card 35 (逗猫棒 refine-only) or Card 69 (battle-only).
    assert_eq!(crate::cards::replace_chance_gain(cards, 35), 0);
    assert_eq!(crate::cards::replace_chance_gain(cards, 69), 0);
    assert_eq!(crate::cards::refine_chance_gain(cards, 35), 1);
    assert_eq!(crate::cards::replace_chance_gain(cards, 421), 3);

    m.seats[0].level = 4;
    if let Some(Some(pool)) = m.pools.get_mut(0) {
        pool.unlock(3, Some(1), 4);
    }
    let fire_card = {
        let mut ids: Vec<i64> = cards
            .names_by_id()
            .into_keys()
            .filter(|&id| {
                crate::cards::card_star(id) == 1
                    && crate::cards::is_refinable_normal(cards, id)
                    && cards.get(id).is_some_and(|c| !c.hidden && c.name.contains("火灵"))
            })
            .collect();
        ids.sort_unstable();
        ids[0]
    };
    m.seats[0].grid = vec![fire_card, 0, 0];
    m.seats[0].hand = vec![7_000_109];
    m.seats[0].chance = 2;
    m.phase = GamePhase::Arrange;
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    let replaced = m.seats[0].hand[0];
    let cards = m.cards.as_deref().unwrap();
    assert_eq!(
        crate::xian_mo::wuxing_element_index(cards.get(replaced).unwrap()),
        crate::xian_mo::wuxing_element_index(cards.get(fire_card).unwrap()),
        "Card 7000109 must draw a WuXing card matching grid[0]'s element"
    );

    // Card 421 (融汇宝珠) refined upgrades a 1-star RongHui (subcategory == 10) card!
    let ronghui = cards
        .names_by_id()
        .into_keys()
        .find(|&id| {
            crate::cards::card_star(id) == 1
                && crate::cards::hand_fuse_valid(cards, id)
                && cards.get(id).is_some_and(|c| c.subcategory == 10)
        })
        .expect("must find 1-star upgradeable RongHui card");
    m.seats[0].hand = vec![421, ronghui];
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, vec![ronghui + 10_000]);
}

#[test]
fn talents_84_and_126_trigger_on_wuxing_and_fire_refines() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9312);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(3_000_001, 1).unwrap();
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].level = 4;
    if let Some(Some(pool)) = m.pools.get_mut(0) {
        pool.unlock(3, Some(1), 4);
    }
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![84];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert!(m.seats[0].talent_84_ready);
    m.seats[0].talents.push(126);
    let fire_card = {
        let cards = m.cards.as_deref().unwrap();
        let mut ids: Vec<i64> = cards
            .names_by_id()
            .into_keys()
            .filter(|&id| {
                crate::cards::card_star(id) == 1
                    && crate::cards::is_refinable_normal(cards, id)
                    && cards.get(id).is_some_and(|c| !c.hidden && c.name.contains("火灵"))
            })
            .collect();
        ids.sort_unstable();
        ids[0]
    };
    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![fire_card; 8];
    let hp_before = m.seats[0].extra_max_hp;
    // First fire refine triggers Talent 84 (+3 JinDan+ fire cards) AND Talent 126 (+1 maxHp).
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert!(!m.seats[0].talent_84_ready);
    assert_eq!(m.seats[0].hand.len(), 7 + 3);
    assert_eq!(m.seats[0].extra_max_hp, hp_before + 1);
    // Refine 7 more fire cards -> Talent 126 caps at +7 total!
    for _ in 0..7 {
        let pos = m.seats[0].hand.iter().position(|&c| c == fire_card).unwrap();
        m.step(0, GlobalAction::Refine { hand_index: pos }).unwrap();
    }
    assert_eq!(m.seats[0].extra_max_hp, hp_before + 7, "Talent 126 must cap at 7 maxHp");
}

#[test]
fn grid_and_memory_fusions_trigger_23046_and_never_upgrade_three_star() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9313);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_001, 1).unwrap();
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 23046);
    m.seats[0].talents.push(29); // 勤学苦练
    m.seats[0].talents.push(186); // memory fuse
    m.seats[0].perms.insert("10023".into(), 10); // physique for memory fuse
    m.phase = GamePhase::Arrange;

    // 1. MoveToGrid same-card fuse increments refine_count under 23046.
    m.seats[0].hand = vec![1_000_001];
    m.seats[0].grid = vec![1_000_001, 0, 0];
    m.step(0, GlobalAction::MoveToGrid { hand_index: 0, grid_index: 0 }).unwrap();
    assert_eq!(m.seats[0].grid[0], 1_010_001);
    assert_eq!(m.seats[0].refine_count, 1);

    // 2. SwapGrid same-card fuse increments refine_count under 23046.
    m.seats[0].grid = vec![1_000_001, 1_000_001, 0];
    m.step(0, GlobalAction::SwapGrid { first: 0, second: 1 }).unwrap();
    assert_eq!(m.seats[0].grid[1], 1_010_001);
    assert_eq!(m.seats[0].refine_count, 2);

    // 3. FuseMemory increments refine_count under 23046.
    m.seats[0].hand = vec![1_000_001, 1_010_001];
    m.step(0, GlobalAction::FuseMemory { first: 0, second: 1 }).unwrap();
    assert_eq!(m.seats[0].hand, vec![1_020_001]);
    assert_eq!(m.seats[0].refine_count, 3);

    // 4. Two identical 3-star cards must NEVER fuse into an invalid 4-star card!
    m.seats[0].hand = vec![1_020_001];
    m.seats[0].grid = vec![1_020_001, 1_020_001, 0];
    m.step(0, GlobalAction::MoveToGrid { hand_index: 0, grid_index: 0 }).unwrap();
    assert_eq!(m.seats[0].grid[0], 1_020_001);
    assert_eq!(m.seats[0].hand, vec![1_020_001]);
    m.step(0, GlobalAction::SwapGrid { first: 0, second: 1 }).unwrap();
    assert_eq!(m.seats[0].grid[0], 1_020_001);
    assert_eq!(m.seats[0].grid[1], 1_020_001);
    assert_eq!(m.seats[0].refine_count, 3);
}

#[test]
fn xianmo_add_replace_chance_landing_grants_and_cap_deltas() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    // Verify addReplaceChance (Build 27685464 field #5) on 16007 (+3) and 23088 (+5),
    // select-time landing grants (2013/3002/4015/15015/23080/35001/35002/35003),
    // and chance_cap_delta on 18001 (+5) and 24002 (+6).
    for (sid, d_chance, d_hp, d_life, d_cap) in [
        (16007, 3, 0, 0, 0),
        (23088, 5, 0, 0, 0),
        (2013, 0, 2, 0, 0),
        (3002, 0, 4, 0, 0),
        (15015, 2, 2, 18, 0),
        (23080, 5, 0, 0, 0),
        (35001, 0, 10, 0, 0),
        (35002, 0, 30, 0, 0),
        (35003, 0, 30, 0, 0),
        (24002, 6, 0, 0, 6),
    ] {
        let mut cfg = config(9320 + sid as u64);
        cfg.season_mechanism = 10;
        let mut m = MatchState::new(cfg).unwrap();
        m.attach(&mut tables).unwrap();
        m.seats[0].level = 3;
        m.phase = GamePhase::Arrange;
        m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
            id: 1,
            pendings: vec![sid, 24],
            selected: 0,
        }];
        let (ch0, hp0, life0, cap0) = (
            m.seats[0].chance,
            m.seats[0].extra_max_hp,
            m.seats[0].life,
            m.seats[0].xian_mo.chance_cap_delta,
        );
        m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].chance - ch0, d_chance, "strategy {sid} chance delta");
        assert_eq!(m.seats[0].extra_max_hp - hp0, d_hp, "strategy {sid} maxHp delta");
        assert_eq!(m.seats[0].life - life0, d_life, "strategy {sid} life delta");
        assert_eq!(m.seats[0].xian_mo.chance_cap_delta - cap0, d_cap, "strategy {sid} cap delta");
    }
    // 18001 active use raises BOTH chance and chance_cap_delta by +5!
    let mut cfg = config(9321);
    cfg.season_mechanism = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    hold_xianmo(&mut m, 0, 18001);
    m.phase = GamePhase::Arrange;
    let cap0 = m.seats[0].xian_mo.chance_cap_delta;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 18001 }).unwrap();
    assert_eq!(m.seats[0].xian_mo.chance_cap_delta, cap0 + 5);
}

#[test]
fn xianmo_7049_switches_career_to_qinshi_and_adds_pool_copies() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9322);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_001, 1).unwrap();
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].career_id = Some(1);
    m.seats[0].level = 5;
    if let Some(Some(pool)) = m.pools.get_mut(0) {
        pool.unlock(1, Some(1), 5);
    }
    let before_1000035: i64 = m.pools[0]
        .as_ref()
        .unwrap()
        .entries
        .iter()
        .filter(|e| e.card_id == 1_000_035)
        .map(|e| e.remaining)
        .sum();
    m.phase = GamePhase::Arrange;
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 1,
        pendings: vec![7049, 24],
        selected: 0,
    }];
    m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].career_id, Some(3), "7049 must switch career to QinShi (3)");
    let after_1000035: i64 = m.pools[0]
        .as_ref()
        .unwrap()
        .entries
        .iter()
        .filter(|e| e.card_id == 1_000_035)
        .map(|e| e.remaining)
        .sum();
    assert_eq!(after_1000035, before_1000035 + 4);
}

#[test]
fn fumo_free_params_enforces_slot_ranges_for_13008_13021_13022_13023() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9323);
    cfg.season_mechanism = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].grid = vec![0; 8];
    m.phase = GamePhase::Arrange;
    for (sid, bad, good) in [
        (13008, 1, 2),  // last 6 of 8: [2..=7]
        (13021, 5, 6),  // last 2 of 8: [6..=7]
        (13022, 6, 5),  // first 6 of 8: [0..=5]
        (13023, 7, 0),  // first 6 of 8: [0..=5]
    ] {
        hold_xianmo(&mut m, 0, sid);
        assert!(
            m.step(0, GlobalAction::SelectFuMoGrid { strategy_id: sid, grid: bad, effect: None }).is_err(),
            "FuMo {sid} must reject slot {bad} on 8-slot board"
        );
        m.step(0, GlobalAction::SelectFuMoGrid { strategy_id: sid, grid: good, effect: None }).unwrap();
        assert_eq!(m.seats[0].xian_mo.temp_datas.get(&sid), Some(&(good as i64)));
    }
}

#[test]
fn talents_157_to_168_defer_card_until_realm_and_inject_pool_copies() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9324);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_001, 1).unwrap();
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].level = 2; // breaking through to L3 JinDan with 10158 (青龙剑阵: card 48, realm 4, +1 pool copy)
    if let Some(Some(pool)) = m.pools.get_mut(0) {
        pool.unlock(1, Some(1), 2);
    }
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![10_158];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 3);
    assert!(!m.seats[0].hand.contains(&48), "10158 must defer L4 card 48 at L3");
    assert!(m.seats[0].daoyun_owed.contains(&48));
    let pool_copies_48: i64 = m.pools[0]
        .as_ref()
        .unwrap()
        .entries
        .iter()
        .filter(|e| e.card_id == 48)
        .map(|e| e.remaining)
        .sum();
    assert_eq!(pool_copies_48, 1, "10158 must add 1 copy of card 48 to pool");
    // Break through to L4 -> card 48 delivers immediately!
    m.seats[0].talent_candidates = vec![68];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 4);
    assert!(m.seats[0].hand.contains(&48), "deferred card 48 must deliver at L4");
    assert!(!m.seats[0].daoyun_owed.contains(&48));
}

#[test]
fn talent_27_cap_20_and_talent_45_halve_even_damage_in_fallback_life_damage() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9325);
    cfg.season_mechanism = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].talents.push(27);
    m.seats[0].life = 100;
    m.apply_life_damage(0, 26).unwrap();
    assert_eq!(m.seats[0].life, 80, "Talent 27 caps defeat damage at 20");
    m.seats[1].talents.push(45);
    m.seats[1].life = 100;
    m.apply_life_damage(1, 14).unwrap();
    assert_eq!(m.seats[1].life, 93, "Talent 45 halves even damage 14 -> 7");
    m.apply_life_damage(1, 13).unwrap();
    assert_eq!(m.seats[1].life, 80, "Talent 45 leaves odd damage 13 unchanged");
}
