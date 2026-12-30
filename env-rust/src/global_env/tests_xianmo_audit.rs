fn audit_s10(seed: u64, seat0_char: Option<i64>) -> MatchState {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut c = config(seed);
    c.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    if let Some(ch) = seat0_char {
        c.roster[0] = ProfileId::new(ch, 5).unwrap();
    }
    let mut m = MatchState::new(c).unwrap();
    m.attach(&mut tables).unwrap();
    m
}

fn push_xianmo(m: &mut MatchState, id: i64, strategy_id: i64, selected: i64) {
    m.seats[0].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id,
        pendings: vec![strategy_id, 24],
        selected,
    });
}

#[test]
fn batch3_7106_follows_scheduled_cards_and_drains_only_due_gifts() {
    let mut m = audit_s10(7106, Some(7_000_001));
    push_xianmo(&mut m, 3, 25008, 25008);
    m.round = 13;
    m.seats[0].hand = vec![7_000_115];
    m.seats[0].xian_mo.pending_grants = vec![(1, 13), (1, 14)];
    let exp = m.seats[0].exp;
    m.xianmo_round_start().unwrap();
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].hand, vec![7_000_115, 46, 46, 1]);
    assert_eq!(m.seats[0].exp, exp - 2);
    assert_eq!(m.seats[0].xian_mo.pending_grants, vec![(1, 14)]);
    m.round = 14;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].hand, vec![7_000_115, 46, 46, 1, 1]);
    assert!(m.seats[0].xian_mo.pending_grants.is_empty());
}

fn audit_find_card(
    m: &MatchState,
    pred: impl Fn(i64, &crate::cards::CardInfo) -> bool,
) -> i64 {
    let cards = m.cards.as_deref().unwrap();
    let mut ids: Vec<i64> = cards
        .names_by_id()
        .into_keys()
        .filter(|&id| cards.get(id).is_some_and(|c| pred(id, c)))
        .collect();
    ids.sort_unstable();
    ids[0]
}

fn audit_pool_copies(m: &MatchState, card_id: i64) -> i64 {
    m.pools[0]
        .as_ref()
        .unwrap()
        .entries
        .iter()
        .filter(|e| e.card_id == card_id)
        .map(|e| e.remaining)
        .sum()
}

fn audit_career_stock(m: &MatchState, career: i64, realm: i64, exact_realm: bool) -> i64 {
    m.pools[0]
        .as_ref()
        .unwrap()
        .live_entries()
        .filter(|e| {
            e.career == Some(career)
                && if exact_realm {
                    e.min_realm == realm
                } else {
                    e.min_realm <= realm
                }
        })
        .map(|e| e.remaining)
        .sum()
}

fn audit_unlock(m: &mut MatchState, sect: i64, career: Option<i64>, level: i64) {
    m.seats[0].level = level;
    if let Some(Some(pool)) = m.pools.get_mut(0) {
        pool.unlock(sect, career, level);
    }
}

#[test]
fn wanxiang_only_rotates_the_opening_sect_pool_after_a_paid_choice() {
    let mut m = audit_s10(39001, Some(4_000_004));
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
    assert_eq!(
        m.seats[0].xian_mo.temp_arr_datas[&39001],
        [10000097, 10000090, 10000091, 10000092, 10000093, 10000094, 10000095, 10000096]
    );
    assert_eq!((after[&10_000_090], after[&10_000_095]), (8, 6));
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
    let mut m = audit_s10(39002, Some(4_000_004));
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
    let mut m = audit_s10(1, None);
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
    let mut m = audit_s10(17, None);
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
    let strat = m.xianmo.as_ref().unwrap().strategy(shared_sid).unwrap();
    assert!(strat.visit_eligible_in_context(30, table_chars[0], 2, 1, &table_chars, &[], &[], &[]));
    for (seat, st) in m.seats.iter().enumerate().skip(1) {
        let ps = st.xian_mo.pending_round(2).unwrap();
        assert_eq!(ps.pendings.len(), 2);
        assert_eq!(ps.pendings[0], shared_sid, "seat {seat} must share single pending strategy");
    }
    let mut forked = m.clone();
    forked.sanitize_clone_for_seat(0, 9999).unwrap();
    for opp in forked.seats.iter().skip(1) {
        assert_eq!(opp.xian_mo.npc_display, m.seats[0].xian_mo.npc_display);
        assert_eq!(opp.xian_mo.pending_round(2).unwrap().pendings[0], shared_sid);
    }
}

#[test]
fn xianmo_round_start_enforces_career_round_and_card_check_exprs() {
    let mut m = audit_s10(29, None);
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
                    16, m.seats[seat].profile.character_id, 12, m.seats[seat].level,
                    &[], &careers, &[], &[],
                ),
                "seat {seat} offered ineligible strategy {sid} at R12"
            );
            assert!(!matches!(sid, 16003 | 16020 | 16023), "R12 must exclude <=11 strategy {sid}");
        }
    }
    // CardCheck (type=0): 7031 requires a card with "灵阵" in hand/grid.
    let s7031 = xm.strategy(7031).unwrap();
    let lingzhen_id = audit_find_card(&m, |_, c| c.name.contains("灵阵"));
    let cards = m.cards.as_deref().unwrap();
    let ctx_empty = crate::xian_mo::OfferContext { round: 6, level: 3, cards: Some(cards), ..Default::default() };
    let ctx_held = crate::xian_mo::OfferContext { round: 6, level: 3, cards: Some(cards), owned_cards: &[lingzhen_id], ..Default::default() };
    assert!(!s7031.visit_eligible_ctx(7, 3_000_002, &ctx_empty));
    assert!(s7031.visit_eligible_ctx(7, 3_000_002, &ctx_held));
}

#[test]
fn xianmo_npc_free_single_slot_refresh_consumes_charge_and_replaces_slot() {
    let mut m = audit_s10(41, None);
    m.round = 1;
    for st in &mut m.seats {
        st.xian_mo.npc_display = vec![(17, 1), (12, 6), (13, 10)];
        st.xian_mo.strategies.clear();
    }
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].xian_mo.remaining_refresh_count, 1);
    assert!(m.legal_actions(0).unwrap().contains(&ActionKind::RefreshXianMoStrategy));
    let before = m.seats[0].xian_mo.pending_round(1).unwrap().pendings.clone();
    assert!(m.step(0, GlobalAction::RefreshXianMoStrategy { choice_index: before.len() - 1 }).is_err());
    assert_eq!(m.seats[0].xian_mo.remaining_refresh_count, 1);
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
            let mut state = crate::xian_mo::XianMoState {
                strategies: vec![crate::xian_mo::XianMoSelection { id: 1, pendings: vec![sid, 25], selected: sid }],
                ..Default::default()
            };
            let mut hand = if sid == 18005 { vec![1_010_001] } else { vec![1_000_001] };
            let mut grid = vec![0; 8];
            let (mut life, mut exp) = (80, 10);
            let mut rng = crate::offers::OfferRng::new(seed * 97 + sid as u64);
            let mut pool = tables.pool_for_season(1_000_001, seed, XIAN_MO_SEASON_MECHANISM).unwrap();
            pool.unlock(1, Some(1), 5);
            crate::xian_mo::apply_picker_use_guarded(
                &xm, &mut state, 6, sid, &mut life, &mut hand, &mut exp, &mut grid,
                Some(&mut pool), Some(&cards), Some(1), 5, 1, &mut rng, &[],
            )
            .unwrap();
            let pick = state.pending_card_pick.as_ref().unwrap();
            assert!(!pick.candidates.is_empty(), "strategy {sid} produced candidates");
            for &cid in &pick.candidates {
                let base = cards.get(crate::cards::base_id(cid)).unwrap();
                // Only the six specific hidden rewards seen in S10 treasure chests.
                if sid == 15024 && matches!(cid, 10_033 | 20_035 | 9_000_024 | 9_020_016 | 9_020_021 | 9_020_022) {
                    assert!(base.hidden);
                } else {
                    assert!(!base.hidden, "strategy {sid} leaked hidden card {cid}");
                    assert!(base.owner.is_none(), "strategy {sid} leaked owner card {cid}");
                }
                assert!(base.available_in_season(XIAN_MO_SEASON_MECHANISM), "strategy {sid} leaked out-of-season card {cid}");
            }
        }
    }
}

#[test]
fn mingtu_27005_sword_expansion_and_counter_increment_on_child_pick() {
    let mut m = audit_s10(9301, None);
    hold_xianmo(&mut m, 0, 27005);
    m.seats[0].level = 3; // breaking through to L4 -> 95 -> [10095, 20095, 30095]
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![23, 20053, 20054, 20055];
    m.apply_mandatory_talents(0);
    let idx = m.seats[0].talent_candidates.iter().position(|&t| t == 10095).expect("27005 must expand 95 into 10095 at L4");
    m.step(0, GlobalAction::SelectTalent { choice_index: idx }).unwrap();
    assert_eq!(m.seats[0].xian_mo.counters.get(&27005), Some(&1));
}

#[test]
fn fate_strategy_ming_l3_tiered_miss_compensation_and_pick_effects() {
    let mut m = audit_s10(9302, Some(1_000_001));
    hold_xianmo(&mut m, 0, 4002);
    push_xianmo(&mut m, 3, 4008, 4008);
    m.seats[0].talents.push(59);
    audit_unlock(&mut m, 1, Some(1), 2);
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![68, 10001, 10004, 10008];
    m.apply_mandatory_talents(0);
    assert!(m.seats[0].talent_candidates.contains(&10059));
    let idx_10016 = m.seats[0].talent_candidates.iter().position(|&t| t == 10016).expect("4008 must inject tiered 10016 at L3");
    let (chance_before, exp_before, hand_before) = (m.seats[0].chance, m.seats[0].exp, m.seats[0].hand.len());
    m.step(0, GlobalAction::SelectTalent { choice_index: idx_10016 }).unwrap();
    assert_eq!(m.seats[0].exp, exp_before);
    assert_eq!(m.seats[0].hand.len(), hand_before + 1);
    assert_eq!(m.seats[0].chance, chance_before + 1);
}

#[test]
fn talent_refresh_preserves_mandatory_mingtu_and_fate_talents() {
    let mut m = audit_s10(9303, None);
    hold_xianmo(&mut m, 0, 27013); // [82 (L2), 81 (L3), 83 (L4), 123 (L5)]
    push_xianmo(&mut m, 3, 4002, 4002); // base 59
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
    let mut m = audit_s10(9304, Some(1_000_002));
    audit_unlock(&mut m, 1, Some(1), 4);
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![22, 30119, 30001, 30004];
    let (life_before, hand_before) = (m.seats[0].life, m.seats[0].hand.len());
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
    let mut m = audit_s10(9305, Some(1_000_006));
    audit_unlock(&mut m, 1, Some(1), 2);
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![190, 10001, 10004, 10008];
    let exp_before = m.seats[0].exp;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].exp, exp_before + 1, "190 must grant +1 exp once, not +2");
}

#[test]
fn card_381_fuses_with_spirit_or_agility_card_for_talent_266_and_30024() {
    let mut m = audit_s10(9306, Some(4_000_006));
    let cards = m.cards.as_deref().unwrap();
    let spirit_card = audit_find_card(&m, |id, c| {
        crate::cards::card_star(id) == 1
            && cards.contains(id + 10_000)
            && !c.hidden
            && !c.no_upgrade
            && c.sect == Some(4)
            && (c.desc.contains("灵气") || c.desc.contains("身法"))
    });
    m.seats[0].talents.push(266);
    m.seats[0].hand = vec![10_381, spirit_card];
    m.seats[0].grid = vec![0; 4];
    m.phase = GamePhase::Arrange;
    let exp_before = m.seats[0].exp;
    m.step(0, GlobalAction::Feed { hand_index: 0, grid_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, vec![spirit_card + 10_000]);
    assert_eq!(m.seats[0].exp, exp_before + 1);
    m.seats[0].talents.clear();
    hold_xianmo(&mut m, 0, 30024);
    m.seats[0].hand = vec![10_381, spirit_card];
    m.step(0, GlobalAction::Feed { hand_index: 0, grid_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, vec![spirit_card + 10_000]);
}

#[test]
fn talent_27_low_life_upgrades_one_star_deck_card_once() {
    let mut m = audit_s10(9307, Some(1_000_003));
    m.seats[0].talents.push(27);
    m.seats[0].life = 25;
    let own_card = audit_find_card(&m, |id, c| crate::cards::card_star(id) == 1 && c.owner == Some(1_000_003));
    let normal_card = 1_000_001;
    m.seats[0].grid = vec![normal_card, own_card, 0];
    m.apply_life_damage(0, 7).unwrap();
    assert_eq!(m.seats[0].life, 18);
    assert!(m.seats[0].talent_27_upgraded);
    assert_eq!(m.seats[0].grid[1], own_card + 10_000);
    assert_eq!(m.seats[0].grid[0], normal_card);
    m.apply_life_damage(0, 5).unwrap();
    assert_eq!(m.seats[0].grid[0], normal_card);
}

#[test]
fn talent_188_fzjx_unlocks_secondary_and_duplicate_primary_career_pools() {
    let mut m = audit_s10(9308, Some(1_000_001));
    m.seats[0].career_id = Some(1);
    audit_unlock(&mut m, 1, Some(1), 2);
    let career1_before = audit_career_stock(&m, 1, 3, false);
    assert_eq!(audit_career_stock(&m, 2, 3, false), 0);
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![10_188, 10001, 10004, 10008];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].pending_fzjx_levels, vec![3]);
    m.phase = GamePhase::Arrange;
    assert!(m.legal_actions(0).unwrap().contains(&ActionKind::SelectCareer));
    m.step(0, GlobalAction::SelectCareer { career_id: 2 }).unwrap();
    assert_eq!(m.seats[0].career_id, Some(1), "primary career must stay 1");
    assert_eq!(m.seats[0].fzjx_careers.get(&3), Some(&2));
    assert!(m.seats[0].pending_fzjx_levels.is_empty());
    assert!(audit_career_stock(&m, 2, 3, false) > 0, "FZJX career 2 stock must be live in pool");
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![68, 10001, 10004, 10008];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert!(audit_career_stock(&m, 2, 4, true) > 0, "breakthrough to L4 must unlock L4 FZJX career 2 cards");
    m.phase = GamePhase::Arrange;
    m.seats[0].pending_fzjx_levels.push(4);
    m.step(0, GlobalAction::SelectCareer { career_id: 1 }).unwrap();
    assert!(audit_career_stock(&m, 1, 4, false) > career1_before, "duplicate primary FZJX must add stock");
}

#[test]
fn npc40_decline_481_spends_use_without_grant_or_pool_changes() {
    let mut m = audit_s10(9310, Some(1_000_001));
    audit_unlock(&mut m, 1, Some(1), 3);
    hold_xianmo(&mut m, 0, 40003);
    m.phase = GamePhase::Arrange;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 40003 }).unwrap();
    let pick = m.seats[0].xian_mo.pending_card_pick.clone().unwrap();
    assert_eq!(pick.choices().last(), Some(481));
    let invalid = GlobalAction::PickXianMoCard { choice_index: pick.candidates.len() + 1 };
    assert!(m.step(0, invalid).is_err());
    assert_eq!(m.seats[0].xian_mo.pending_card_pick.as_ref(), Some(&pick));
    let stock = audit_pool_copies(&m, pick.candidates[0]);
    let seat = &m.seats[0];
    let (hand, exp, life, chance) = (seat.hand.clone(), seat.exp, seat.life, seat.chance);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].xianmo_card_rank = vec![449, 481, pick.candidates[0]];
    m.apply_replace_wave(&plans).unwrap();
    let seat = &m.seats[0];
    assert_eq!((seat.chance, seat.exp, seat.life), (chance + 5, exp, life));
    assert_eq!(seat.hand, hand);
    assert_eq!(audit_pool_copies(&m, pick.candidates[0]), stock);
    assert!(seat.xian_mo.pending_card_pick.is_none());
    assert!(seat.xian_mo.scroll_retry_strategy.is_none());
    assert!(seat.xian_mo.scroll_pending_grants.is_empty());
    assert!(!seat.xian_mo.temp_arr_datas.contains_key(&40003));
    assert_eq!(seat.xian_mo.counters.get(&40003), Some(&1));
    assert_eq!(m.pending_round_card_picks.last().unwrap().chosen, 0);
    assert!(m.step(0, GlobalAction::UseXianMo { strategy_id: 40003 }).is_err());
}

#[test]
fn npc40_active_pick_adds_special_copies_and_defers_grant_until_realm() {
    let mut m = audit_s10(9309, Some(1_000_001));
    audit_unlock(&mut m, 1, Some(1), 3);
    m.seats[0].exp = 20;
    hold_xianmo(&mut m, 0, 40003);
    m.phase = GamePhase::Arrange;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 40003 }).unwrap();
    let pick = m.seats[0].xian_mo.pending_card_pick.clone().expect("40003 opens 4-card pick");
    assert_eq!(pick.candidates.len(), 4);
    let chosen = pick.candidates[0];
    let cards = m.cards.as_deref().unwrap();
    assert!(cards.get(chosen).unwrap().hidden);
    let card_realm = cards.realm(chosen);
    assert!(card_realm >= 4);
    let hand_before = m.seats[0].hand.len();
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand.len(), hand_before);
    assert_eq!(m.seats[0].xian_mo.temp_arr_datas.get(&40003), Some(&vec![chosen]));
    assert_eq!(m.seats[0].xian_mo.temp_datas.get(&40003), Some(&chosen));
    assert_eq!(audit_pool_copies(&m, chosen), 5, "special NPC#40 pick must inject 5 copies into pool");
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
    let mut m = audit_s10(9310, Some(3_000_001));
    audit_unlock(&mut m, 3, Some(1), 4);
    m.seats[0].level = 3; // JinDan (< 5) to verify 38001 works below HuaShen!
    m.phase = GamePhase::Arrange;
    hold_xianmo(&mut m, 0, 30007);
    push_xianmo(&mut m, 2, 33006, 33006);
    push_xianmo(&mut m, 3, 38001, 38001);
    m.seats[0].xian_mo.temp_datas.insert(38001, 33);
    m.seats[0].life = 20;
    let (max_hp_0, chance_0) = (m.seats[0].extra_max_hp, m.seats[0].chance);
    m.seats[0].hand = vec![33, 35, 4, 321, 31, 46];
    let cards_ref = m.cards.as_deref().unwrap();
    let water_card = audit_find_card(&m, |id, c| {
        crate::cards::card_star(id) == 1 && crate::cards::is_refinable_normal(cards_ref, id) && !c.hidden && c.name.contains("水灵")
    });
    m.seats[0].grid = vec![water_card + 10_000, 0, 0];
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].life, 22);
    assert_eq!(m.seats[0].extra_max_hp, max_hp_0 + 1 + 5 + 1);
    assert_eq!(m.seats[0].chance, chance_0 + 5);
    assert_eq!(m.seats[0].refine_count, 1);
    assert_eq!(m.seats[0].xian_mo.counters.get(&30007), Some(&1));

    let chance_before_35 = m.seats[0].chance;
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].chance, chance_before_35 + 1);

    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].life, 50);

    let exp_before_321 = m.seats[0].exp;
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].exp, exp_before_321);
    assert!(m.seats[0].hand.contains(&water_card));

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

    let idx_46 = m.seats[0].hand.iter().position(|&c| c == 46).unwrap();
    m.step(0, GlobalAction::RefineProduct { hand_index: idx_46 }).unwrap();
    assert!(m.seats[0].daoyun_immediate);
    assert!(!m.seats[0].daoyun_candidates.is_empty());
    let l5_card = audit_find_card(&m, |id, c| c.realm == 5 && crate::cards::card_star(id) == 1);
    m.seats[0].daoyun_candidates = vec![l5_card];
    m.phase = GamePhase::DaoyunSelect;
    m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 }).unwrap();
    assert!(m.seats[0].hand.contains(&l5_card), "Card 46 must grant L5 DaoYun card immediately at L3");
    assert!(m.seats[0].daoyun_owed.is_empty());
    assert!(!m.seats[0].daoyun_immediate);
}

#[test]
fn replace_7000109_prefers_first_element_and_card_421_refines_ronghui() {
    let mut m = audit_s10(9311, Some(3_000_001));
    let cards = m.cards.as_deref().unwrap();
    assert_eq!(crate::cards::replace_chance_gain(cards, 35), 0);
    assert_eq!(crate::cards::replace_chance_gain(cards, 69), 0);
    assert_eq!(crate::cards::refine_chance_gain(cards, 35), 1);
    assert_eq!(crate::cards::replace_chance_gain(cards, 421), 3);

    audit_unlock(&mut m, 3, Some(1), 4);
    let cards_ref = m.cards.as_deref().unwrap();
    let fire_card = audit_find_card(&m, |id, c| {
        crate::cards::card_star(id) == 1 && crate::cards::is_refinable_normal(cards_ref, id) && !c.hidden && c.name.contains("火灵")
    });
    m.seats[0].grid = vec![0, 7_000_014, fire_card, 7_000_003];
    m.seats[0].hand = vec![7_000_109];
    m.seats[0].chance = 2;
    m.phase = GamePhase::Arrange;
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    let replaced = m.seats[0].hand[0];
    let cards = m.cards.as_deref().unwrap();
    assert_eq!(
        crate::xian_mo::wuxing_element_index(cards.get(replaced).unwrap()),
        crate::xian_mo::wuxing_element_index(cards.get(fire_card).unwrap()),
        "Card 7000109 must draw the first element after blank and non-element cards"
    );

    let ronghui = audit_find_card(&m, |id, c| {
        crate::cards::card_star(id) == 1 && crate::cards::hand_fuse_valid(cards, id) && c.subcategory == 10
    });
    m.seats[0].hand = vec![421, ronghui];
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand, vec![ronghui + 10_000]);
}

#[test]
fn refine_31_skips_non_elements_and_gaps_before_the_first_element() {
    let mut m = audit_s10(9313, Some(3_000_001));
    audit_unlock(&mut m, 3, Some(1), 5);
    m.phase = GamePhase::Arrange;
    m.seats[0].grid = vec![7_000_111, 0, 0, 0, 0, 0, 7_010_029, 7_000_009];
    m.seats[0].hand = vec![31];
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    let cards = m.cards.as_deref().unwrap();
    assert_eq!(m.seats[0].hand.len(), 2);
    assert!(m.seats[0].hand.iter().all(|&id| {
        cards.realm(id) >= 3 && cards.get(id).unwrap().name.contains("水灵")
    }));
}

#[test]
fn talents_84_and_126_trigger_on_wuxing_and_fire_refines() {
    let mut m = audit_s10(9312, Some(3_000_001));
    audit_unlock(&mut m, 3, Some(1), 4);
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![84];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert!(m.seats[0].talent_84_ready);
    m.seats[0].talents.push(126);
    let cards_ref = m.cards.as_deref().unwrap();
    let fire_card = audit_find_card(&m, |id, c| {
        crate::cards::card_star(id) == 1 && crate::cards::is_refinable_normal(cards_ref, id) && !c.hidden && c.name.contains("火灵")
    });
    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![fire_card; 8];
    let hp_before = m.seats[0].extra_max_hp;
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert!(!m.seats[0].talent_84_ready);
    assert_eq!(m.seats[0].hand.len(), 7 + 3);
    assert_eq!(m.seats[0].extra_max_hp, hp_before + 1);
    for _ in 0..7 {
        let pos = m.seats[0].hand.iter().position(|&c| c == fire_card).unwrap();
        m.step(0, GlobalAction::Refine { hand_index: pos }).unwrap();
    }
    assert_eq!(m.seats[0].extra_max_hp, hp_before + 7, "Talent 126 must cap at 7 maxHp");
}

#[test]
fn grid_and_memory_fusions_trigger_23046_and_never_upgrade_three_star() {
    let mut m = audit_s10(9313, Some(1_000_001));
    hold_xianmo(&mut m, 0, 23046);
    m.seats[0].talents.extend([29, 186]);
    m.seats[0].perms.insert("10023".into(), 10);
    m.phase = GamePhase::Arrange;

    m.seats[0].hand = vec![1_000_001];
    m.seats[0].grid = vec![1_000_001, 0, 0];
    m.step(0, GlobalAction::MoveToGrid { hand_index: 0, grid_index: 0 }).unwrap();
    assert_eq!((m.seats[0].grid[0], m.seats[0].refine_count), (1_010_001, 1));

    m.seats[0].grid = vec![1_000_001, 1_000_001, 0];
    m.step(0, GlobalAction::SwapGrid { first: 0, second: 1 }).unwrap();
    assert_eq!((m.seats[0].grid[1], m.seats[0].refine_count), (1_010_001, 2));

    m.seats[0].hand = vec![1_000_001, 1_010_001];
    m.step(0, GlobalAction::FuseMemory { first: 0, second: 1 }).unwrap();
    assert_eq!(m.seats[0].hand, vec![1_020_001]);
    assert_eq!(m.seats[0].refine_count, 3);

    m.seats[0].hand = vec![1_020_001];
    m.seats[0].grid = vec![1_020_001, 1_020_001, 0];
    m.step(0, GlobalAction::MoveToGrid { hand_index: 0, grid_index: 0 }).unwrap();
    assert_eq!((m.seats[0].grid[0], m.seats[0].hand.clone()), (1_020_001, vec![1_020_001]));
    m.step(0, GlobalAction::SwapGrid { first: 0, second: 1 }).unwrap();
    assert_eq!((m.seats[0].grid[0], m.seats[0].grid[1], m.seats[0].refine_count), (1_020_001, 1_020_001, 3));
}

#[test]
fn xianmo_add_replace_chance_landing_grants_and_cap_deltas() {
    for (sid, d_chance, d_hp, d_life, d_cap) in [
        (16007, 3, 0, 0, 0), (23088, 5, 0, 0, 0), (2013, 0, 2, 0, 0), (3002, 0, 4, 0, 0),
        (15015, 2, 2, 18, 0), (23080, 5, 0, 0, 0), (35001, 0, 10, 0, 0), (35002, 0, 30, 0, 0),
        (35003, 0, 30, 0, 0), (24002, 6, 0, 0, 6),
    ] {
        let mut m = audit_s10(9320 + sid as u64, None);
        m.seats[0].level = 3;
        m.phase = GamePhase::Arrange;
        m.seats[0].xian_mo.strategies.clear();
        push_xianmo(&mut m, 1, sid, 0);
        let s = &m.seats[0];
        let (ch0, hp0, life0, cap0) = (s.chance, s.extra_max_hp, s.life, s.xian_mo.chance_cap_delta);
        m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
        let s = &m.seats[0];
        assert_eq!(s.chance - ch0, d_chance, "strategy {sid} chance delta");
        assert_eq!(s.extra_max_hp - hp0, d_hp, "strategy {sid} maxHp delta");
        assert_eq!(s.life - life0, d_life, "strategy {sid} life delta");
        assert_eq!(s.xian_mo.chance_cap_delta - cap0, d_cap, "strategy {sid} cap delta");
    }
    let mut m = audit_s10(9321, None);
    hold_xianmo(&mut m, 0, 18001);
    m.phase = GamePhase::Arrange;
    let cap0 = m.seats[0].xian_mo.chance_cap_delta;
    m.step(0, GlobalAction::UseXianMo { strategy_id: 18001 }).unwrap();
    assert_eq!(m.seats[0].xian_mo.chance_cap_delta, cap0 + 5);
}

#[test]
fn xianmo_7049_switches_career_to_qinshi_and_adds_pool_copies() {
    let mut m = audit_s10(9322, Some(1_000_001));
    m.seats[0].career_id = Some(1);
    audit_unlock(&mut m, 1, Some(1), 5);
    let before_1000035 = audit_pool_copies(&m, 1_000_035);
    m.phase = GamePhase::Arrange;
    m.seats[0].xian_mo.strategies.clear();
    push_xianmo(&mut m, 1, 7049, 0);
    m.step(0, GlobalAction::SelectXianMo { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].career_id, Some(3), "7049 must switch career to QinShi (3)");
    assert_eq!(audit_pool_copies(&m, 1_000_035), before_1000035 + 4);
}

#[test]
fn fumo_free_params_enforces_slot_ranges_for_13008_13021_13022_13023() {
    let mut m = audit_s10(9323, None);
    m.seats[0].grid = vec![0; 8];
    m.phase = GamePhase::Arrange;
    for (sid, bad, good) in [(13008, 1, 2), (13021, 5, 6), (13022, 6, 5), (13023, 7, 0)] {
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
    let mut m = audit_s10(9324, Some(1_000_001));
    audit_unlock(&mut m, 1, Some(1), 2);
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![10_158];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 3);
    assert!(!m.seats[0].hand.contains(&48), "10158 must defer L4 card 48 at L3");
    assert!(m.seats[0].daoyun_owed.contains(&48));
    assert_eq!(audit_pool_copies(&m, 48), 1, "10158 must add 1 copy of card 48 to pool");
    m.seats[0].talent_candidates = vec![68];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].level, 4);
    assert!(m.seats[0].hand.contains(&48), "deferred card 48 must deliver at L4");
    assert!(!m.seats[0].daoyun_owed.contains(&48));
}

#[test]
fn talent_27_cap_20_and_talent_45_halve_even_damage_in_fallback_life_damage() {
    let mut m = audit_s10(9325, None);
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

#[test]
fn eligibility_s10_refresh_balance_persists_but_only_a_pending_menu_can_spend_it() {
    let mut template = audit_s10(9811, None);
    template.phase = GamePhase::Arrange;
    template.round = 7;
    for s in &mut template.seats {
        s.xian_mo = crate::xian_mo::XianMoState {
            npc_display: vec![(5, 7), (3, 9)],
            ..Default::default()
        };
    }
    template.seats[1].xian_mo.suan_ni_used = true;
    template.xianmo_round_start().unwrap();
    for (seat, skip, left) in [(0, false, 1), (1, true, 1), (2, true, 0)] {
        let mut m = template.clone();
        let state = &mut m.seats[seat].xian_mo;
        assert_eq!(state.remaining_refresh_count, 1);
        let p = &mut state.strategies[0].pendings;
        let choice_index = if skip { p.len() - 1 } else { p[0] = 5003; 0 };
        m.step(seat, GlobalAction::SelectXianMo { choice_index }).unwrap();
        assert_eq!(m.seats[seat].xian_mo.remaining_refresh_count, left);
        assert!(!m.legal_actions(seat).unwrap().contains(&ActionKind::RefreshXianMoStrategy));
        assert!(m.step(seat, GlobalAction::RefreshXianMoStrategy { choice_index: 0 }).is_err());
        m.round = 8;
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[seat].xian_mo.remaining_refresh_count, left);
        m.round = 9;
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[seat].xian_mo.remaining_refresh_count, 0);
    }
}

#[test]
fn eligibility_s10_live_menus_keep_draw_order_and_explicit_offers_keep_their_slots() {
    use crate::xian_mo::{sample_offer, sample_offer_in_context, OfferContext, XianMoSelection};
    let mut m = audit_s10(9812, None);
    let xm = m.xianmo.as_ref().unwrap();
    let ctx = OfferContext { round: 1, level: 1, ..Default::default() };
    let mut first = std::collections::BTreeSet::new();
    for seed in 1..=32 {
        let mut rng = crate::offers::OfferRng::new(seed);
        let offer = sample_offer_in_context(xm, 39, 1_000_001, false, &ctx, None, &mut rng).unwrap();
        first.insert(offer[0]);
        assert_eq!(offer[2], 24);
        assert_eq!(sample_offer(xm, 39, 1_000_001, false, &mut rng).unwrap(), [39001, 39002, 24]);
    }
    assert_eq!(first, [39001, 39002].into_iter().collect());

    // Eligibility is checked when sampled. A realm change after the
    // offer cannot invalidate a recorded slot or reorder a custom menu.
    m.phase = GamePhase::Arrange;
    m.round = 9;
    m.seats[0].level = 5;
    m.seats[0].xian_mo.strategies = vec![XianMoSelection {
        id: 9, pendings: vec![24006, 24001, 24002], selected: 0,
    }];
    m.step(0, GlobalAction::SelectXianMo { choice_index: 1 }).unwrap();
    assert_eq!(m.seats[0].xian_mo.strategies[0].selected, 24001);
}

#[test]
fn eligibility_s10_shared_menus_restore_the_original_visitor_and_stay_separate() {
    use crate::xian_mo::{XianMoSelection, XianMoState};
    let mut m = audit_s10(9813, None);
    m.round = 1;
    for (seat, s) in m.seats.iter_mut().enumerate() {
        s.xian_mo = XianMoState {
            npc_display: vec![(if seat < 4 { 29 } else { 36 }, 1)],
            ..Default::default()
        };
    }
    m.seats[4].xian_mo.strategies.push(XianMoSelection {
        id: 1, pendings: vec![36003, 25], selected: 0,
    });
    m.xianmo_round_start().unwrap();
    for (seat, s) in m.seats.iter().enumerate() {
        let expected = if seat < 4 { 29001 } else { 36003 };
        assert_eq!(s.xian_mo.pending_round(1).unwrap().pendings, [expected, 25]);
    }
    // The observer summoned SuanNi. Only its own echo, not private
    // opponent choices, tells us which visitor made the original offer.
    let own = &mut m.seats[0].xian_mo;
    own.npc_display = vec![(25, 1), (7, 6), (3, 11)];
    own.suan_ni_used = true;
    own.suan_ni = Some(XianMoSelection { id: 1, pendings: vec![29001, 25], selected: 25 });
    own.strategies = vec![XianMoSelection {
        id: 1, pendings: vec![25009, 25002, 25006], selected: 25002,
    }];
    m.sanitize_clone_for_seat(0, 9814).unwrap();
    for s in &m.seats[1..] {
        assert_eq!(s.xian_mo.npc_display[0], (29, 1));
        assert_eq!(s.xian_mo.pending_round(1).unwrap().pendings, [29001, 25]);
        assert!(!s.xian_mo.suan_ni_used);
    }
}

#[test]
fn eligibility_s10_public_suanni_pick_proves_spent_summon_without_reading_private_data() {
    let mut m = audit_s10(9815, None);
    m.round = 3;
    m.seats[0].xian_mo.npc_display = vec![(9, 1), (36, 3), (3, 11)];
    m.seats[0].xian_mo.strategies = vec![crate::xian_mo::XianMoSelection {
        id: 3, pendings: vec![36002, 25], selected: 0,
    }];
    hold_xianmo(&mut m, 1, 24002);
    hold_xianmo(&mut m, 2, 9002);
    m.seats[2].xian_mo.suan_ni_used = true; // private field must be scrubbed
    m.sanitize_clone_for_seat(0, 9816).unwrap();
    let used = &m.seats[1].xian_mo;
    assert!(used.suan_ni_used && used.suan_ni.is_none());
    assert_eq!(used.npc_display[0], (24, 1));
    assert_eq!(used.pending_round(3).unwrap().pendings, [36002, 36]);
    let unused = &m.seats[2].xian_mo;
    assert!(!unused.suan_ni_used);
    assert_eq!(unused.pending_round(3).unwrap().pendings, [36002, 25]);
}

#[test]
fn eligibility_s10_plain_skip_round_trips_without_becoming_a_held_strategy() {
    use yixian_engine::PlayerSide::P1;
    let mut m = audit_s10(9817, None);
    m.round = 3;
    m.phase = GamePhase::Arrange;
    m.seats[0].xian_mo.npc_display = vec![(9, 1), (30, 3), (3, 9)];
    m.seats[0].xian_mo.strategies.clear();
    hold_xianmo(&mut m, 1, 24002);
    m.seats[1].xian_mo.npc_display = vec![(24, 1), (30, 3), (3, 9)];
    m.seats[1].xian_mo.suan_ni_used = true;
    m.xianmo_round_start().unwrap();
    let chance = m.seats[1].chance;
    m.step(1, GlobalAction::SelectXianMo { choice_index: 1 }).unwrap();
    let state = &m.seats[1].xian_mo;
    assert_eq!(m.seats[1].chance, chance + 3);
    assert_eq!(state.held(), [24002]);
    assert!(!state.temp_datas.contains_key(&30));
    assert!(!state.counters.contains_key(&30));
    let f = m.build_battle_fixture(0, 1, P1).unwrap();
    assert_eq!(f.players.p2.xian_mo_strategies, [24002, 30]);
    m.phase = GamePhase::Battle;
    m.run_battle(&f).unwrap();
    m.phase = GamePhase::Arrange;
    let mut branch = m.clone();
    branch.sanitize_clone_for_seat(0, 9818).unwrap();
    let public = &branch.seats[1].xian_mo;
    assert_eq!(public.strategies[1].pendings, [30]);
    assert!(public.pending_round(3).is_none());
    assert!(public.suan_ni_used);
    m.round = 4;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[1].xian_mo.counters[&30], 0);
    assert_eq!(m.seats[1].xian_mo.temp_datas[&30], 0);

    m.puppet_overlay = vec![None; SEAT_COUNT];
    m.puppet_overlay[2] = Some(serde_json::from_value(serde_json::json!({
        "characterId": 2000004, "level": 3, "exp": 31, "extraMaxHp": 0,
        "grid": [4000001], "talents": [],
        "xianMoStrategies": [0, 24, 24002, 30, 25, 5]
    })).unwrap());
    m.apply_puppet_overlay();
    let restored = m.build_battle_fixture(0, 2, P1).unwrap();
    assert_eq!(m.seats[2].xian_mo.held(), [24002]);
    assert_eq!(restored.players.p2.xian_mo_strategies, [24002, 30, 5]);
}

#[test]
fn eligibility_s10_fork_missing_schedule_respects_room_windows_and_visible_history() {
    let mut template = audit_s10(9819, None);
    for s in &mut template.seats {
        s.xian_mo = Default::default();
    }
    for seed in 1..=48 {
        for round in [1, 2, 4, 7] {
            let mut m = template.clone();
            m.round = round;
            if round > 1 {
                hold_xianmo(&mut m, 1, 9002);
            }
            if round == 7 {
                m.seats[1].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
                    id: 6, pendings: vec![7011], selected: 7011,
                });
            }
            // Neither an opponent's private schedule nor a pending choice
            // provides public evidence for a fourth-round visit.
            m.seats[2].xian_mo.npc_display = vec![(9, 1), (5, 4), (3, 5)];
            m.seats[2].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
                id: 4, pendings: vec![5002, 5003, 24], selected: 0,
            });
            let own = m.seats[0].clone();
            m.sanitize_clone_for_seat(0, seed).unwrap();
            assert_eq!(m.seats[0], own);
            let schedule = &m.seats[1].xian_mo.npc_display;
            assert!(m.seats[2..].iter().all(|s| &s.xian_mo.npc_display == schedule));
            assert_eq!(schedule.len(), 3);
            assert_eq!(schedule[0].1, 1);
            assert!(matches!(schedule[1].1, 3 | 5 | 6 | 7 | 8 | 9));
            assert!((schedule[1].1 + 2..=13).contains(&schedule[2].1));
            if round > 1 {
                assert_eq!(schedule[0].0, 9);
            }
            if round == 4 {
                assert!(schedule[1].1 >= 5);
            }
            if round == 7 {
                assert_eq!(schedule[1], (7, 6));
            }
            for (i, &(id, r)) in schedule.iter().enumerate() {
                let npc = m.xianmo.as_ref().unwrap().npc(id).unwrap();
                assert!(npc.weight > 0 && (npc.min_round..=npc.max_round).contains(&r));
                assert!(!schedule[..i].iter().any(|&(other, _)| id == other));
            }
        }
    }
}

#[test]
fn eligibility_s10_fork_does_not_invent_past_visits_or_rewrite_custom_rounds() {
    let mut template = audit_s10(9820, None);
    for s in &mut template.seats {
        s.xian_mo = Default::default();
    }
    let mut m = template.clone();
    m.round = 5;
    hold_xianmo(&mut m, 1, 9002);
    m.pending_pre_round_seats = m.seats.clone();
    m.sanitize_clone_for_seat(0, 9821).unwrap();
    let schedule = &m.seats[1].xian_mo.npc_display;
    assert_eq!(schedule.len(), 3);
    assert!(schedule[1].1 >= 6);

    let mut late = template.clone();
    late.round = 12;
    late.sanitize_clone_for_seat(0, 9822).unwrap();
    let schedule = &late.seats[1].xian_mo.npc_display;
    assert_eq!(schedule.len(), 1);
    assert!((12..=13).contains(&schedule[0].1));

    let mut custom = template.clone();
    custom.round = 6;
    hold_xianmo(&mut custom, 1, 9002);
    custom.seats[1].xian_mo.strategies.push(crate::xian_mo::XianMoSelection {
        id: 4, pendings: vec![5002], selected: 5002,
    });
    custom.sanitize_clone_for_seat(0, 9823).unwrap();
    assert_eq!(custom.seats[1].xian_mo.npc_display, [(9, 1), (5, 4)]);

    template.round = 3;
    template.seats[0].xian_mo.npc_display = vec![(9, 1), (5, 4), (3, 5)];
    template.sanitize_clone_for_seat(0, 9824).unwrap();
    assert_eq!(template.seats[1].xian_mo.npc_display, [(9, 1), (5, 4), (3, 5)]);
}

#[test]
fn round_start_grants_do_not_falsely_trip_natural_hand_cap() {
    let mut m = audit_s10(9830, Some(1_000_003));
    m.round = 11;
    m.seats[0].round = 11;
    m.seats[0].talent_resonance_id = Some(118);
    m.seats[0].extra_draw_per_round = 1;
    let cap = m.effective_hand_cap_for_seat(0);
    m.seats[0].hand = vec![1_000_001; cap];
    let exp_before = m.seats[0].exp;
    let (sect, job) = crate::levels::natural_draws(m.round, m.seats[0].career_id.is_some());
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[0].exp - exp_before, 2);
    assert!(m.seats[0].hand.len() >= cap + 1 + sect + job);
}

#[test]
fn refine_31_and_321_record_s10_granted_cards() {
    let mut m = audit_s10(9831, Some(3_000_001));
    audit_unlock(&mut m, 3, Some(1), 4);
    m.seats[0].level = 3;
    m.seats[0].grid = vec![7_000_001, 0, 0, 0];
    m.seats[0].hand = vec![31, 321];
    m.phase = GamePhase::Arrange;
    m.step(0, GlobalAction::RefineProduct { hand_index: 1 }).unwrap();
    assert!(m.seats[0].xian_mo.seen_base_cards.contains(&7_000_001));
    m.seats[0].xian_mo.seen_base_cards.clear();
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    assert!(!m.seats[0].xian_mo.seen_base_cards.is_empty());
}

#[test]
fn init_swords_without_pool_excludes_hidden_and_other_sect_swords() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut seat = SeatState::new(ProfileId::new(1_000_003, 5).unwrap());
    MatchState::init_swords(&mut seat, &tables.cards, 9832, 0, None);
    for &cid in &seat.wujian_cards {
        assert_ne!(cid, 0);
        let info = tables.cards.get(cid).unwrap();
        assert!(!info.hidden);
        assert_eq!(info.subcategory, 0);
        assert!(info.owner.is_none());
        assert_eq!(info.sect, Some(1));
    }
}
