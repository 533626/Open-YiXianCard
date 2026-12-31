fn pick_daoyun_strategy(m: &mut MatchState, id: i64, auto: bool) {
    m.phase = GamePhase::Arrange;
    m.round = 1;
    m.seats[0].xian_mo.strategies.clear();
    push_xianmo(m, 1, id, 0);
    if auto {
        let xm = &mut m.seats[0].xian_mo;
        xm.suan_ni = Some(xm.strategies[0].clone());
        m.round = 2;
        m.xianmo_round_start().unwrap();
    } else {
        m.step(0, GlobalAction::SelectXianMo { choice_index: 0 })
            .unwrap();
    }
    assert!(m.seats[0].xian_mo.held().contains(&id));
}

#[test]
fn wanxiang_rotates_draws_but_not_the_regular_daoyun_catalog() {
    let mut m = audit_s10(39001, Some(4_000_004));
    m.seats[0].chance = 3;
    let mut baseline = m.clone();
    pick_daoyun_strategy(&mut m, 39001, false);
    assert!(m.seats[0].xian_mo.wanxiang_rotated);
    let mut seasonal = false;
    for round in [4, 15] {
        m.round = round;
        baseline.round = round;
        for seed in 0..32 {
            let offer = |state: &MatchState| {
                state.daoyun_offer(0, &mut crate::offers::OfferRng::new(seed), true).unwrap()
            };
            let menu = offer(&m);
            assert_eq!(menu, offer(&baseline));
            seasonal |= menu.iter().any(|id| (10_000_102..=10_000_109).contains(id));
        }
    }
    assert!(seasonal);
}

#[test]
fn round_15_first_daoyun_prioritizes_unseen_names_per_realm() {
    let mut m = audit_s10(9526, Some(1_000_001));
    m.round = 15;
    m.phase = GamePhase::DaoyunSelect;
    let stock = serde_json::to_value(&m.pools[0]).unwrap();
    let mut baseline = m.clone();
    baseline.ensure_windows_for([0].into_iter());
    let original = &baseline.seats[0].daoyun_candidates;
    let entries = &m.pools[0].as_ref().unwrap().entries;
    let mut fresh = Vec::new();
    for (realm, slots) in [(4, 2), (5, 1)] {
        fresh.extend(entries.iter().filter(|e| {
            e.sect == Some(1) && e.owner.is_none() && e.min_realm == realm
                && !original.contains(&e.card_id)
        }).map(|e| e.card_id).take(slots));
    }
    for e in entries {
        if !fresh.contains(&e.card_id) {
            m.seats[0].xian_mo.note_card(e.card_id);
        }
    }
    assert_eq!(fresh.len(), 3);
    // Neither a transformed card moved into the grid nor a fused card in
    // hand is a receipt. Both remain preferred at the next regular window.
    let s = &mut m.seats[0];
    s.xian_mo.note_derived(fresh[0]);
    s.xian_mo.note_derived(fresh[1]);
    s.grid[0] = fresh[0];
    s.hand.push(fresh[1] + 10_000);
    s.xian_mo.note_seen(&s.hand, &s.grid);
    assert!(fresh.iter().all(|id| !s.xian_mo.seen_base_cards.contains(id)));
    m.ensure_windows_for([0].into_iter());
    let menu = &m.seats[0].daoyun_candidates;
    assert_eq!(menu.len(), 5);
    assert_eq!(menu[0], 27);
    assert!(fresh.iter().all(|c| menu.contains(c)), "{menu:?} vs {fresh:?}");
    assert_eq!(menu.iter().collect::<std::collections::BTreeSet<_>>().len(), 5);
    assert_eq!(serde_json::to_value(&m.pools[0]).unwrap(), stock);
    // Same seed, different acquisition history. R4 and non-regular
    // windows still sample the same unrestricted candidate group.
    for (round, regular) in [(4, true), (15, false)] {
        m.round = round;
        baseline.round = round;
        let offer = |state: &MatchState| {
            state.daoyun_offer(0, &mut crate::offers::OfferRng::new(64), regular)
        };
        assert_eq!(offer(&m), offer(&baseline));
    }
}

#[test]
fn daoyun_pairs_in_all_21_offers_and_single_payment_at_the_configured_round() {
    let matches = [1_000_001, 2_000_001, 3_000_001, 4_000_001].map(|ch| audit_s10(9481, Some(ch)));
    for id in 4019..=4039 {
        let row = matches[0].xianmo.as_ref().unwrap().strategy(id).unwrap();
        let mut m = matches[row.sect.unwrap() as usize - 1].clone();
        pick_daoyun_strategy(&mut m, id, false);
        let due = row.effect_round.unwrap();
        assert_eq!(due, if id == 4033 { 12 } else if matches!(id, 4022 | 4024 | 4036) { 13 } else { 14 });
        for round in [4, 15] {
            let mut window = m.clone();
            push_xianmo(&mut window, 3, 4043, 4043);
            window.seats[0].xian_mo.refresh_daoyun_remaining = 5;
            window.round = round;
            window.phase = GamePhase::DaoyunSelect;
            window.ensure_windows_for(std::iter::once(0));
            for refresh in [false, true] {
                if refresh {
                    window.step(0, GlobalAction::RefreshDaoyunOffer).unwrap();
                }
                let menu = &window.seats[0].daoyun_candidates;
                assert_eq!(menu.len(), 5, "{id}");
                assert_eq!(menu[0], 27);
                assert!(
                    row.other_params.iter().all(|c| menu.contains(c)),
                    "{id} {menu:?}"
                );
                let realms: Vec<_> = menu[1..]
                    .iter()
                    .map(|&c| window.cards.as_ref().unwrap().realm(c))
                    .collect();
                assert_eq!(
                    realms,
                    if id == 4032 {
                        [2, 4, 5, 5]
                    } else {
                        [4, 4, 5, 5]
                    },
                    "{id}"
                );
            }
        }
        m.seats[0].hand.clear();
        m.round = due - 1;
        m.xianmo_round_start().unwrap();
        assert!(m.seats[0].hand.is_empty());
        let exp = m.seats[0].exp;
        m.round = due;
        m.xianmo_round_start().unwrap();
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[0].hand, [46], "{id}");
        assert_eq!(m.seats[0].exp, exp - 2);
        assert_eq!(m.seats[0].xian_mo.counters[&id], 1);
    }
}

#[test]
fn daoyun_manual_and_default_picks_write_remaining_charges_not_strategy_counts() {
    let template = audit_s10(9482, Some(1_000_001));
    for (id, key, n) in [(4043, "20068", 5), (4045, "20054", 2)] {
        for auto in [false, true] {
            let mut m = template.clone();
            pick_daoyun_strategy(&mut m, id, auto);
            let s = &m.seats[0];
            assert_eq!(s.perms[key], n, "{id} auto={auto}");
            assert_eq!(s.xian_mo.counters.get(&id).copied().unwrap_or(0), 0);
        }
    }
}

#[test]
fn daoyun_wave_refreshes_pay_on_success_preserve_27_and_convert_at_round_15() {
    let mut m = audit_s10(9483, Some(1_000_001));
    pick_daoyun_strategy(&mut m, 4043, false);
    m.round = 4;
    m.ensure_windows_for(std::iter::once(0));
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0] = serde_json::from_value(serde_json::json!({"daoyunRefreshes":2})).unwrap();
    m.apply_replace_wave(&plans).unwrap();
    assert_eq!(m.seats[0].perms["20068"], 3);
    let menu = m.seats[0].daoyun_candidates.clone();
    assert_eq!(menu[0], 27);
    plans[0].daoyun_refreshes = Some(4);
    plans[0].daoyun_choice = Some(0);
    m.apply_replace_wave(&plans).unwrap();
    assert_eq!(m.seats[0].perms["20068"], 3);
    assert_eq!(m.seats[0].daoyun_candidates, menu);
    m.phase = GamePhase::DaoyunSelect;
    m.seats[0].daoyun_candidates.push(46);
    assert!(m
        .step(0, GlobalAction::SelectDaoyun { choice_index: 5 })
        .is_err());
    let n = m.seats[0].hand.len();
    m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].hand.len(), n + 1);
    assert!(m.step(0, GlobalAction::RefreshDaoyunOffer).is_err());
    assert_eq!(m.seats[0].perms["20068"], 3);
    m.round = 15;
    m.ensure_windows_for(std::iter::once(0));
    let chance = m.seats[0].chance;
    m.step(0, GlobalAction::RefreshDaoyunOffer).unwrap();
    assert_eq!(m.seats[0].perms["20068"], 2);
    m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].chance, chance + 2);
    assert!(!m.seats[0].perms.contains_key("20068"));
    assert_eq!(m.seats[0].daoyun_refreshes(), 0);
}

#[test]
fn round_four_regular_daoyun_still_opens_after_early_card_46_refine() {
    let mut m = audit_s10(4046, Some(1_000_001));
    m.round = 3;
    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![46];
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
    assert!(m.seats[0].daoyun_from_refine);
    assert!(!m.seats[0].daoyun_candidates.is_empty());
    m.phase = GamePhase::DaoyunSelect;
    m.step(0, GlobalAction::SelectDaoyun { choice_index: 0 }).unwrap();
    assert_eq!(m.seats[0].extra_daoyun_picks, 1);
    assert_ne!(m.seats[0].dao_yun, 0);

    // Entering Round 4 must clear dao_yun and open the regular Round 4 window.
    m.round = 4;
    m.ensure_windows_for(std::iter::once(0));
    assert_eq!(m.seats[0].dao_yun, 0);
    assert_eq!(m.seats[0].daoyun_candidates.len(), 5);
}
