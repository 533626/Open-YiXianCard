#[test]
fn fate_catalog_mingtu_matches_each_realm_and_stops_at_the_paid_limit() {
    let template = audit_s10(9470, Some(1_000_001));
    let xm = template.xianmo.as_ref().unwrap();
    let pools = template.offers.as_ref().unwrap();
    for id in 27001..=27024 {
        let row = xm.strategy(id).unwrap();
        let limit = row.count_param.unwrap();
        assert_eq!(limit, if id == 27005 { 4 } else { 2 });
        let mut picked = false;
        for realm in 2..=5 {
            let mut m = template.clone();
            m.phase = GamePhase::TalentSelect;
            hold_xianmo(&mut m, 0, id);
            let original = vec![1, 4, 6, 8];
            m.seats[0].level = realm - 1;
            m.seats[0].talent_candidates = original.clone();
            m.apply_mandatory_talents(0);
            let mut no_table = original.clone();
            crate::xian_mo::ensure_talent_candidates(
                &mut no_table,
                &[id],
                &[],
                xm,
                &Default::default(),
                realm,
                None,
            );
            assert_eq!(m.seats[0].talent_candidates, no_table, "{id} L{realm}");
            let target = row
                .other_params
                .iter()
                .copied()
                .find(|&t| pools.character_talent_realm(t) == Some(realm));
            let Some(target) = target else {
                assert_eq!(no_table, original);
                continue;
            };
            let sword = crate::offers::sword_effects(target);
            if sword.is_empty() {
                assert_eq!(&no_table[3..], &[target]);
            } else {
                assert_eq!(&no_table[3..], sword);
            }
            let mut exhausted = m.clone();
            exhausted.seats[0].talent_candidates = original.clone();
            exhausted.seats[0].xian_mo.counters.insert(id, limit);
            exhausted.apply_mandatory_talents(0);
            assert_eq!(exhausted.seats[0].talent_candidates, original);
            if !picked || id == 27005 {
                m.seats[0].xian_mo.counters.insert(id, limit - 1);
                m.step(0, GlobalAction::SelectTalent { choice_index: 3 })
                    .unwrap();
                assert_eq!(m.seats[0].xian_mo.counters[&id], limit);
                if id == 27005 {
                    assert_eq!(m.seats[0].perms["20088"], 3);
                    assert_eq!(m.seats[0].sword_embryo_choices, [(target, 0)]);
                }
                picked = true;
            }
        }
        assert!(picked, "{id}");
    }
}

#[test]
fn fate_catalog_tiered_guarantees_and_miss_effects() {
    let template = audit_s10(9471, Some(1_000_001));
    let xm = template.xianmo.as_ref().unwrap();
    for id in (4001..=4018).chain([4040, 4041, 4044]) {
        let row = xm.strategy(id).unwrap();
        assert_eq!(row.is_available, id != 4012);
        let base = row.other_params[0];
        let mut m = template.clone();
        m.phase = GamePhase::Arrange;
        m.seats[0].xian_mo.strategies.clear();
        m.seats[0].chance = 10;
        push_xianmo(&mut m, 1, id, 0);
        m.seats[0].talent_candidates = vec![66, 4, 5, 8];
        let physique = m.seats[0].effective_physique();
        let cap = m.seats[0].effective_physique_cap();
        m.step(0, GlobalAction::SelectXianMo { choice_index: 0 })
            .unwrap();
        assert!(m.seats[0].talent_candidates.contains(&base));
        if id == 4015 {
            assert_eq!(m.seats[0].effective_physique(), physique);
            assert_eq!(m.seats[0].effective_physique_cap(), cap + 1);
        }
        let chance = m.seats[0].chance;
        assert_eq!(chance, if id == 4044 { 13 } else { 10 }, "{id}");
        m.phase = GamePhase::TalentSelect;
        for level in 1..=4 {
            m.seats[0].level = level;
            m.seats[0].talent_candidates = vec![66, 4, 5, 8];
            m.apply_mandatory_talents(0);
            let target = (level - 1) * 10_000 + base;
            assert!(m.seats[0].talent_candidates.contains(&target), "{id}");
            if level == 1 {
                let mut miss = m.clone();
                miss.step(0, GlobalAction::SelectTalent { choice_index: 0 })
                    .unwrap();
                let delta = if id == 4006 {
                    -3
                } else {
                    row.count_param.unwrap()
                };
                assert_eq!(miss.seats[0].chance, chance + delta, "{id}");
            }
            m.seats[0].talents.push(target);
        }
    }
}

#[test]
fn fate_catalog_base_talent_payments_are_independent_of_strategy_rewards() {
    let template = audit_s10(9472, Some(1_000_001));
    for base in [16, 30, 31, 102, 120, 103, 12, 188] {
        for i in 0..4 {
            let mut m = template.clone();
            m.phase = GamePhase::TalentSelect;
            let id = base + 10_000 * i as i64;
            let s = &mut m.seats[0];
            s.level = 1 + i as i64;
            s.career_id = Some(1);
            s.talents.clear();
            s.talent_candidates = vec![id];
            s.chance = 10;
            let before = (s.exp, s.life, s.chance, s.extra_max_hp);
            m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
                .unwrap();
            let s = &m.seats[0];
            let expected = match base {
                16 => ([0, 1, 2, 2][i], 0, 0, 0),
                30 | 103 => (0, [0, 4, 0, 0][i], 0, 0),
                31 => (0, [-6, 0, 6, 12][i], 0, 0),
                102 => (0, 0, [3, 4, 5, 5][i], 0),
                120 => (0, 0, 0, [3, 4, 5, 6][i]),
                12 => ([2, 3, 4, 6][i], 0, -3, 0),
                188 => ([1, 2, 2, 2][i], 0, 0, 0),
                _ => unreachable!(),
            };
            assert_eq!(
                (
                    s.exp - before.0,
                    s.life - before.1,
                    s.chance - before.2,
                    s.extra_max_hp - before.3
                ),
                expected,
                "{id}"
            );
            if base == 188 {
                let min = s.level;
                assert_eq!(s.pending_fzjx_levels, [min]);
                m.phase = GamePhase::Arrange;
                assert!(m
                    .step(0, GlobalAction::SelectCareer { career_id: 8 })
                    .is_err());
                assert_eq!(m.seats[0].pending_fzjx_levels, [min]);
                m.step(0, GlobalAction::SelectCareer { career_id: 2 })
                    .unwrap();
                assert_eq!(m.seats[0].fzjx_careers[&min], 2);
                audit_unlock(&mut m, 1, Some(1), 5);
                for realm in 1..=5 {
                    let gained = audit_career_stock(&m, 2, realm, true);
                    assert_eq!(gained > 0, realm >= min, "{id} L{realm}");
                }
            }
        }
    }
}

#[test]
fn fate_catalog_fzjx_wave_stacks_same_career_and_unlocks_at_each_realm() {
    let mut m = audit_s10(9474, Some(1_000_001));
    m.phase = GamePhase::Arrange;
    m.seats[0].career_id = Some(1);
    m.seats[0].exp = 0;
    m.seats[0].talents.clear();
    hold_xianmo(&mut m, 0, 4044);
    audit_unlock(&mut m, 1, Some(1), 1);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0] = serde_json::from_value(serde_json::json!({
        "fzjxCareers": {"2": 1, "3": 1, "4": 2, "5": 2},
        "deferTalentSelect": true, "talentChoice": 0
    }))
    .unwrap();
    for level in 2..=5 {
        m.seats[0].talent_candidates = vec![188 + (level - 2) * 10_000];
        m.apply_replace_wave(&plans).unwrap();
        assert_eq!(m.pending_round_invalid, 0);
        assert_eq!(m.seats[0].career_id, Some(1));
        assert!(m.seats[0].pending_fzjx_levels.is_empty());
        assert_eq!(
            m.seats[0].fzjx_careers[&level],
            if level <= 3 { 1 } else { 2 }
        );
    }
    for card in [2_000_012, 2_000_014, 2_000_015] {
        assert_eq!(audit_pool_copies(&m, card), 9);
    }
    assert!(m.pools[0]
        .as_ref()
        .unwrap()
        .live_entries()
        .any(|e| e.career == Some(2) && e.min_realm == 5 && e.remaining == 12));
}

#[test]
fn fate_catalog_reordered_native_and_sword_slots_are_never_displaced() {
    let mut m = audit_s10(9475, Some(1_000_001));
    hold_xianmo(&mut m, 0, 4001);
    m.seats[0].talent_candidates = vec![4, 6, 8, 66];
    m.apply_mandatory_talents(0);
    assert_eq!(m.seats[0].talent_candidates, [4, 6, 66, 53]);
    push_xianmo(&mut m, 3, 4002, 4002);
    push_xianmo(&mut m, 5, 4003, 4003);
    push_xianmo(&mut m, 7, 4005, 4005);
    m.apply_mandatory_talents(0);
    m.apply_mandatory_talents(0);
    assert_eq!(m.seats[0].talent_candidates, [66, 53, 59, 9]);
    m.seats[0].profile = ProfileId::new(1_000_005, 5).unwrap();
    m.seats[0].talent_candidates = vec![4, 6, 8, 10_093, 20_093];
    m.apply_mandatory_talents(0);
    assert_eq!(m.seats[0].talent_candidates, [10_093, 20_093, 53, 59, 9]);
}

#[test]
fn fate_catalog_refresh_requires_a_window_and_preserves_all_guarantees() {
    let template = audit_s10(9473, Some(1_000_001));
    for (id, count) in [(4042, 5), (24011, 3), (25013, 5)] {
        let mut m = template.clone();
        m.phase = GamePhase::Arrange;
        m.seats[0].xian_mo.strategies.clear();
        push_xianmo(&mut m, 1, id, 0);
        m.step(0, GlobalAction::SelectXianMo { choice_index: 0 })
            .unwrap();
        push_xianmo(&mut m, 3, 27005, 27005);
        push_xianmo(&mut m, 5, 4001, 4001);
        m.seats[0].talent_resonance_id = Some(61);
        m.seats[0].level = 2;
        m.phase = GamePhase::TalentSelect;
        assert!(!m
            .legal_actions(0)
            .unwrap()
            .contains(&ActionKind::RefreshTalentOffer));
        assert!(m.step(0, GlobalAction::RefreshTalentOffer).is_err());
        assert!(m
            .step(0, GlobalAction::SelectTalent { choice_index: 0 })
            .is_err());
        assert_eq!(m.seats[0].xian_mo.refresh_talent_remaining, count);
        m.seats[0].talent_candidates = vec![14, 10001, 10004, 10005];
        let mut wave = m.clone();
        m.step(0, GlobalAction::RefreshTalentOffer).unwrap();
        let offer = m.seats[0].talent_candidates.clone();
        assert_eq!(offer.len(), 6);
        for t in [14, 10053, 10016, 10094, 20094, 30094] {
            assert!(offer.contains(&t), "{id} missing {t}");
        }
        m.apply_mandatory_talents(0);
        assert_eq!(m.seats[0].talent_candidates, offer);
        let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
        plans[0] = serde_json::from_value(serde_json::json!({
            "talentRefreshes": 1, "deferTalentSelect": true
        }))
        .unwrap();
        assert!(plans[0].wave_action());
        wave.phase = GamePhase::Arrange;
        wave.apply_replace_wave(&plans).unwrap();
        assert_eq!(wave.pending_round_invalid, 0);
        assert_eq!(wave.seats[0].talent_candidates, offer);
        assert_eq!(wave.seats[0].xian_mo.refresh_talent_remaining, count - 1);
        let chance = m.seats[0].chance;
        m.round = 13;
        m.xianmo_round_start().unwrap();
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[0].chance, chance + count - 1);
        assert!(m.step(0, GlobalAction::RefreshTalentOffer).is_err());
    }
}
