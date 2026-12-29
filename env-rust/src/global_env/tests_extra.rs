#[test]
fn event_number_counts_for_fanqu_before_the_no_exp_rule_unless_137_is_active() {
    let mut m = attached_economy_match(config(403));
    m.phase = GamePhase::Arrange;
    m.seats[0].talents = vec![204];
    m.seats[0].hand = vec![115];
    let initial = m.seats[0].exp;
    let body = m.seats[0].physique_noheal;
    for resonance in [None, Some(137)] {
        m.seats[0].talent_resonance_id = resonance;
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].fanqu_skipped_exp, 1);
        assert_eq!(m.seats[0].physique_noheal, body + 1);
        assert_eq!(m.seats[0].exp, initial);
    }
    assert_eq!(m.seats[0].hand, [120]);
}

#[test]
fn event_numbers_rotate_both_ways_without_a_pool_draw_or_refine_exp() {
    let mut m = attached_economy_match(config(402));
    m.begin_round_economy(&vec![SeatPlan::default(); SEAT_COUNT]).unwrap();
    let s = &mut m.seats[0];
    s.hand = vec![2, 115];
    s.talents.clear();
    s.chance = 7;
    let exp = s.exp;
    for expected in [121, 120, 119, 118, 117, 116, 115] {
        m.step(0, GlobalAction::Refine { hand_index: 1 }).unwrap();
        assert_eq!(m.seats[0].hand, [2, expected]);
        assert_eq!((m.seats[0].exp, m.seats[0].chance), (exp, 7));
    }
    for expected in [116, 117, 118, 119, 120, 121, 115] {
        m.step(0, GlobalAction::Replace { hand_index: 1 }).unwrap();
        assert_eq!(m.seats[0].hand, [2, expected]);
    }
    assert_eq!((m.seats[0].exp, m.seats[0].chance), (exp, 0));
    assert!(m.step(0, GlobalAction::Replace { hand_index: 1 }).is_err());
    assert_eq!(m.seats[0].hand, [2, 115]);
    for id in 115..=121 {
        assert_eq!(crate::cards::replace_pool_debit(m.cards.as_ref().unwrap(), id, 10), 0);
    }
}

#[test]
fn upgrade_material_never_deploys_as_a_fighter() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    let mut m = MatchState::new(config(401)).unwrap();
    m.cards = Some(crate::cards::CardTable::load(&path).unwrap().into());
    m.phase = GamePhase::Arrange;
    m.seats[0].grid = vec![1_000_001, 0, 0];
    for card in [1, 59, 10_059, 299, 10_299] {
        m.seats[0].hand = vec![card];
        assert!(!crate::policy::deployable(m.cards.as_ref().unwrap(), card));
        let before = m.seats[0].clone();
        let result = m.step(0, GlobalAction::MoveToGrid { hand_index: 0, grid_index: 1 });
        assert!(matches!(result, Err(GlobalError::IllegalAction(_))));
        assert_eq!(m.seats[0].hand, before.hand);
        assert_eq!(m.seats[0].grid, before.grid);
        assert_eq!(m.seats[0].exp, before.exp);
    }
}

#[test]
fn kunlun_relic_fuses_only_known_pairs_in_either_order_at_fixed_tier() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    let mut m = MatchState::new(config(182)).unwrap();
    m.cards = Some(crate::cards::CardTable::load(&path).unwrap().into());
    m.phase = GamePhase::Arrange;
    m.seats[0].talent_resonance_id = Some(19);
    for (a, b, output) in [
        (1_000_037, 1_000_064, 167), (4_000_035, 4_000_066, 168),
        (7_000_066, 7_000_056, 169), (10_000_042, 10_000_052, 170),
        (1_000_045, 182, 171), (4_000_026, 182, 172), (7_000_058, 182, 173),
        (10_000_068, 182, 174), (2_000_013, 182, 175), (3_000_014, 182, 176),
        (5_000_014, 182, 177), (6_000_013, 182, 178), (8_000_012, 182, 179),
        (9_000_015, 182, 180), (11_000_018, 182, 181),
        (1_020_037, 1_010_064, 167), (1_020_045, 182, 171),
    ] {
        for (source, target) in [(0, 2), (2, 0)] {
            let mut trial = m.clone();
            trial.seats[0].hand = vec![a, 1_000_001, b, a];
            trial.seats[0].relic_type = Some(4);
            trial.step(0, GlobalAction::FuseLinked { source, target }).unwrap();
            let expected = if target == 2 {
                vec![1_000_001, output, a]
            } else {
                vec![output, 1_000_001, a]
            };
            assert_eq!(trial.seats[0].hand, expected);
            assert_eq!(trial.seats[0].exp, 1);
            assert_eq!(trial.seats[0].refine_count, 1);
        }
    }
    for (relic, a, b) in [
        (None, 182, 1_000_045), (Some(3), 182, 1_000_045),
        (Some(4), 471, 1_000_045), (Some(4), 182, 1_000_001),
        (Some(4), 10_182, 1_000_045), (None, 1_000_037, 1_000_064),
    ] {
        m.seats[0].hand = vec![a, b];
        m.seats[0].relic_type = relic;
        let before = m.seats[0].clone();
        let result = m.step(0, GlobalAction::FuseLinked { source: 0, target: 1 });
        assert!(matches!(result, Err(GlobalError::IllegalAction(_))));
        assert_eq!(m.seats[0], before);
    }
}

#[test]
fn upgrade_material_uses_the_target_tier_in_hand_or_on_grid() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    let mut m = MatchState::new(config(401)).unwrap();
    m.cards = Some(crate::cards::CardTable::load(&path).unwrap().into());
    m.phase = GamePhase::Arrange;
    for (src, dst, valid) in [
        (1, 1_000_001, true), (59, 60, true), (10_059, 10_061, true),
        (299, 83, true), (10_299, 10_098, true), (1, 0, false),
        (1, 1_010_001, false), (1, 19, false), (59, 83, false), (299, 60, false),
        (10_059, 60, false), (299, 10_083, false), (20_059, 10_060, false),
    ] {
        for grid in [false, true] {
            let mut trial = m.clone();
            trial.seats[0].hand = vec![src, dst, src];
            trial.seats[0].grid = vec![2, dst, 0];
            let before = trial.seats[0].clone();
            let action = if grid {
                GlobalAction::Upgrade { hand_index: 0, grid_index: 1 }
            } else {
                GlobalAction::FuseLinked { source: 0, target: 1 }
            };
            let result = trial.step(0, action);
            assert_eq!(result.is_ok(), valid, "{src}->{dst} grid={grid}: {result:?}");
            let seat = &trial.seats[0];
            if valid {
                assert_eq!(seat.exp, before.exp + 1);
                assert_eq!(seat.hand, vec![if grid { dst } else { dst + 10_000 }, src]);
                assert_eq!(seat.grid, vec![2, if grid { dst + 10_000 } else { dst }, 0]);
            } else {
                assert_eq!(seat, &before);
            }
        }
    }
}

#[test]
fn random_refine_upgrade_samples_physical_slots_after_debit() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    let mut m = MatchState::new(config(401)).unwrap();
    m.cards = Some(crate::cards::CardTable::load(&path).unwrap().into());
    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![2_000_015, 2, 2, 2_000_015];
    m.seats[0].grid = vec![1_000_001, 1_010_002, 0];
    let mut counts = [0; 4];
    for seed in 0..128 {
        let mut trial = m.clone();
        trial.config.seed = seed;
        let mut repeat = trial.clone();
        for game in [&mut trial, &mut repeat] {
            game.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
        }
        let s = &trial.seats[0];
        assert_eq!(s, &repeat.seats[0]);
        assert_eq!(s.hand.len(), 3);
        assert_eq!(s.grid[1..], [1_010_002, 0]);
        let row = [s.hand[0], s.hand[1], s.hand[2], s.grid[0]];
        let before = [2, 2, 2_000_015, 1_000_001];
        let mut delta = 0;
        for i in 0..4 {
            if row[i] != before[i] {
                assert_eq!(row[i], before[i] + 10_000);
                delta += 1;
                counts[i] += 1;
            }
        }
        assert_eq!(delta, 1);
    }
    assert!(counts.iter().all(|&x| x > 0), "{counts:?}");
}

#[test]
fn round_one_exchange_cannot_draw_from_a_preset_painter_job() {
    let mut cfg = config(42);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(4_000_002, 4).unwrap();
    let mut m = attached_economy_match(cfg);
    assert_eq!(m.seats[0].career_id, None);
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    let id = *m.seats[0].hand.last().unwrap();
    assert_eq!(m.cards.as_ref().unwrap().get(id).unwrap().sect, Some(4));
    assert!(m.pools[0].as_ref().unwrap().live_entries().all(|e| e.career != Some(4)));
}

#[test]
fn rotation_pool_replacement_debits_the_paid_family() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared/data/original-card-configs.json");
    for (source, season, level, expected) in [
        (10_010_016, 10, 1, 0), (9_010_008, 10, 1, 0),
        (10_010_016, 10, 2, 3), (9_010_008, 10, 2, 2), (10_010_016, 0, 2, 2),
    ] {
        let mut cfg = config(401);
        cfg.season_mechanism = season;
        cfg.roster[0].character_id = 4_000_005;
        let mut m = MatchState::new(cfg).unwrap();
        m.cards = Some(crate::cards::CardTable::load(&path).unwrap().into());
        let pool = crate::card_pool::CardPool::from_card_configs(&path, 4_000_005, 777).unwrap();
        let key = crate::cards::base_id(source);
        let before = pool.remaining_for_seat(4, Some(6))[&key];
        m.pools = vec![Some(pool); SEAT_COUNT];
        m.phase = GamePhase::Arrange;
        m.seats[0].level = level; // Both source families unlock at Foundation.
        m.seats[0].career_id = Some(6);
        m.seats[0].chance = 1;
        m.seats[0].hand = vec![source];
        m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        let remaining = m.pools[0].as_ref().unwrap().remaining_for_seat(4, Some(6));
        assert_eq!(remaining[&key], before - expected);
    }
}

#[test]
fn exchange_debit_checks_tiansui_permanent_buff_on_the_paid_family_only() {
    for (season, ordinary) in [(0, 2), (10, 3)] {
        let mut cfg = config(401);
        cfg.season_mechanism = season;
        cfg.roster[0] = ProfileId::new(1_000_004, 1).unwrap();
        let mut template = attached_economy_match(cfg);
        template.phase = GamePhase::Arrange;
        let s = &mut template.seats[0];
        s.level = 5;
        s.career_id = Some(1);
        // A final curiosity grant isolates the source debit from the reward draw.
        s.talents = vec![129];
        s.curiosity_triggers = 8;
        s.chance = 1;
        let pool = template.pools[0].as_mut().unwrap();
        pool.unlock(1, Some(1), 5);
        for id in [7_000_073, 7_000_109, 99_000_004] {
            pool.add_copies(id, 5, template.cards.as_deref()).unwrap();
        }
        for (id, buff, expected) in [
            (7_000_073, 0, ordinary),
            (7_010_073, -1, ordinary),
            (7_020_073, 0, ordinary),
            (7_000_073, 1, 0),
            (7_010_073, 1, 0),
            (7_020_073, 2, 0),
            (7_000_109, 1, ordinary),
            (99_010_004, 0, 0),
        ] {
            let mut m = template.clone();
            m.seats[0].perms.insert("20035".into(), buff);
            m.seats[0].hand = vec![id];
            let key = crate::cards::base_id(id);
            let copies = |m: &MatchState| m.pools[0].as_ref().unwrap().remaining_for_seat(1, Some(1))[&key];
            let before = copies(&m);
            assert!(before >= 5);
            m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
            assert_eq!(m.seats[0].hand, [34]);
            assert_eq!(copies(&m), before - expected, "season {season}, {id}, buff {buff}");
        }
    }
}

#[test]
fn ordinary_replace_count_tracks_accepted_sources_until_settlement() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = root.join("../shared/data/original-card-configs.json");
    let mut m = MatchState::new(config(401)).unwrap();
    m.cards = Some(crate::cards::CardTable::load(&path).unwrap().into());
    let pool = crate::card_pool::CardPool::from_card_configs(&path, 2_000_004, 777).unwrap();
    m.pools = vec![Some(pool); SEAT_COUNT];
    m.phase = GamePhase::Arrange;
    m.seats[0].chance = 3;
    m.seats[0].hand = vec![4_000_001, 99_000_002, 6_000_002];
    assert!(m.step(0, GlobalAction::Replace { hand_index: 3 }).is_err());
    assert!(!m.seats[0].perms.contains_key("10000"));
    for expected in [1, 1, 2] {
        m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        assert_eq!(m.seats[0].perms.get("10000"), Some(&expected));
    }
    assert!(!m.seats[1].perms.contains_key("10000"));
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert!(!m.seats[0].perms.contains_key("10000"));
}

#[test]
fn chance_voucher_replace_gifts() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut m = MatchState::new(config(401)).unwrap();
    let card_config_path = root.join("../shared/data/original-card-configs.json");
    m.cards = Some(crate::cards::CardTable::load(&card_config_path).unwrap().into());
    let pool =
        crate::card_pool::CardPool::from_card_configs(&card_config_path, 2000004, 777).unwrap();
    m.pools = vec![Some(pool); SEAT_COUNT];
    m.phase = GamePhase::Arrange;
    m.seats[0].chance = 5;

    m.seats[0].hand = vec![99_000_003];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand.len(), 1);
    let gifted = m.seats[0].hand[0];
    let info = m.cards.as_ref().unwrap().get(gifted).unwrap();
    assert_eq!(info.subcategory, crate::cards::SUBCAT_MISHU);
    assert_eq!(info.sect, Some(2));

    m.seats[0].hand = vec![99_000_000];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand.len(), 1);
    assert!(m
        .cards
        .as_ref()
        .unwrap()
        .chance_voucher_ids()
        .contains(&m.seats[0].hand[0]));

    m.seats[0].career_id = Some(2);
    m.seats[0].hand = vec![99_000_005];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand.len(), 1);
    let lg = m.cards.as_ref().unwrap().get(m.seats[0].hand[0]).unwrap();
    assert_eq!(lg.career, Some(2));
    assert_eq!(lg.realm, 2);

    // Real-game JiYuan tiering across seeds: lv1 重宝现世 -> {1,2}, lv5 重宝现世 -> {5,6 返虚},
    // lv5 秘术传承 -> own-sect {5,6 返虚}, never >= +2 or < card_lv.
    let mut lv1_out = std::collections::BTreeSet::new();
    let mut lv5_art_out = std::collections::BTreeSet::new();
    let mut lv5_mishu_out = std::collections::BTreeSet::new();
    for s in 0..80u64 {
        let mut ms = MatchState::new(config(1000 + s)).unwrap();
        ms.cards = m.cards.clone();
        ms.pools = m.pools.clone();
        ms.phase = GamePhase::Arrange;
        ms.seats[0].chance = 10;
        ms.seats[0].hand = vec![99_000_001];
        ms.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        lv1_out.insert(ms.cards.as_ref().unwrap().realm(ms.seats[0].hand[0]));

        ms.seats[0].hand = vec![99_040_001];
        ms.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        let a5 = ms.cards.as_ref().unwrap().get(ms.seats[0].hand[0]).unwrap();
        assert_eq!(a5.subcategory, crate::cards::SUBCAT_ARTIFACT);
        lv5_art_out.insert(a5.realm);

        ms.seats[0].hand = vec![99_040_003];
        ms.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        let m5 = ms.cards.as_ref().unwrap().get(ms.seats[0].hand[0]).unwrap();
        assert_eq!(m5.subcategory, crate::cards::SUBCAT_MISHU);
        assert_eq!(m5.sect, Some(2));
        lv5_mishu_out.insert(m5.realm);
    }
    assert_eq!(lv1_out, [1, 2].into_iter().collect());
    assert_eq!(lv5_art_out, [5, 6].into_iter().collect());
    assert_eq!(lv5_mishu_out, [5, 6].into_iter().collect());
}

#[test]
fn draw_any_respects_fitted_weights_and_remaining_for_seat_tracks_cleans() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let card_config_path = root.join("../shared/data/original-card-configs.json");
    let table = crate::cards::CardTable::load(&card_config_path).unwrap();
    let mut hi_unweighted = 0usize;
    let mut hi_weighted = 0usize;
    for seed in 0..80u64 {
        let mut p_off =
            crate::card_pool::CardPool::from_card_configs(&card_config_path, 2_000_004, seed)
                .unwrap();
        let mut p_on = p_off.clone();
        p_on.fitted_weights = true;
        for _ in 0..20 {
            if let Some(c) = p_off.draw_any(2, Some(2), 5) {
                if table.realm(c) >= 4 {
                    hi_unweighted += 1;
                }
            }
            if let Some(c) = p_on.draw_any(2, Some(2), 5) {
                if table.realm(c) >= 4 {
                    hi_weighted += 1;
                }
            }
        }
    }
    assert!(
        hi_weighted > hi_unweighted + 40,
        "fitted_weights should boost high-realm draw_any share ({hi_weighted} vs {hi_unweighted})"
    );

    let mut p =
        crate::card_pool::CardPool::from_card_configs(&card_config_path, 2_000_004, 42).unwrap();
    let before = p.remaining_for_seat(2, Some(2));
    let sample_id = *before.keys().next().unwrap();
    let count0 = before[&sample_id];
    p.delete_by_card_id(sample_id, 2);
    let after = p.remaining_for_seat(2, Some(2));
    assert_eq!(after[&sample_id], (count0 - 2).max(0));
}

#[test]
fn observation_hides_other_hands() {
    let mut m = MatchState::new(config(5)).unwrap();
    m.seats[1].hand = vec![101, 102];
    let obs = m.observation(0).unwrap();
    assert!(obs.own_hand.is_empty());
    assert_eq!(obs.public_seats[1].hand_count, 2);
    assert_eq!(obs.public_seats.len(), SEAT_COUNT);
}

#[test]
fn talent_triggers_breakthrough_and_refine() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut m = MatchState::new(config(88)).unwrap();
    m.cards = Some(
        crate::cards::CardTable::load(&root.join("../shared/data/original-card-configs.json"))
            .unwrap()
            .into(),
    );
    m.talents = Some(
        crate::talents::TalentTable::load(
            &root.join("..").join(crate::tables::TALENT_ARCHIVE),
        )
        .unwrap()
        .into(),
    );

    m.seats[0].talents = vec![29];
    m.seats[0].hand = vec![2; 9];
    m.phase = GamePhase::Arrange;
    let card_config_path = root.join("../shared/data/original-card-configs.json");
    let pool =
        crate::card_pool::CardPool::from_card_configs(&card_config_path, 2000004, 12345).unwrap();
    m.pools = vec![Some(pool); SEAT_COUNT];

    for _ in 0..8 {
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    }
    assert_eq!(m.seats[0].refine_count, 8);
    assert_eq!(m.seats[0].hand.len(), 2);

    m.seats[1].talents = vec![89];
    m.seats[1].hand = vec![20];
    let extra_before = m.seats[1].extra_max_hp;
    m.step(1, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[1].extra_max_hp, extra_before + 2);
}

#[test]
fn lingzhi_tier3_field_and_water() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut m = MatchState::new(config(99)).unwrap();
    let card_config_path = root.join("../shared/data/original-card-configs.json");
    m.cards = Some(crate::cards::CardTable::load(&card_config_path).unwrap().into());
    let pool =
        crate::card_pool::CardPool::from_card_configs(&card_config_path, 2000004, 54321).unwrap();
    m.pools = vec![Some(pool); SEAT_COUNT];

    m.seats[0].hand = vec![9000001, 9020007];
    m.phase = GamePhase::Arrange;
    m.step(0, GlobalAction::RefineProduct { hand_index: 1 })
        .unwrap();
    assert_eq!(m.seats[0].hand.len(), 1);
    let transformed = m.seats[0].hand[0];
    assert_ne!(transformed, 9000001);
    assert_eq!(transformed / 10000 % 100, 2, "must be tier 3 (20000)");

    m.seats[0].career_id = Some(6);
    m.seats[0].grid[0] = 9020015;
    m.seats[0].exp = 10;
    let hand_before = m.seats[0].hand.len();
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[0].exp, 10 + 2 - 2);
    assert_eq!(
        m.seats[0].hand.len(),
        hand_before + 3 + 2,
        "2 sect draws + 1 job draw + 2 field growth cards"
    );
    assert!(m.seats[0].hand[hand_before..hand_before + 2].iter()
        .all(|&id| crate::cards::is_lingzhi_growing(m.cards.as_ref().unwrap(), id)));

    m.phase = GamePhase::Arrange;
    m.seats[0].hand = vec![9020014];
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].daoyun_candidates.len(), 4);
    assert_eq!(m.seats[0].daoyun_candidates[0], 27);
    let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
    wave[0].daoyun_choice = Some(0);
    assert!(wave[0].wave_action());
    let invalid = m.pending_round_invalid;
    m.apply_replace_wave(&wave).unwrap();
    assert_eq!(m.phase, GamePhase::Arrange);
    assert_eq!(m.pending_round_invalid, invalid);
    assert_eq!(m.seats[0].selected_daoyun.last(), Some(&27));
    assert!(m.seats[0].daoyun_candidates.is_empty());
    assert_eq!(m.seats[0].hand.len(), 1);
    m.apply_replace_wave(&wave).unwrap();
    assert_eq!(m.pending_round_invalid, invalid + 1);
    assert_eq!(m.seats[0].hand.len(), 1);

    m.seats[0].hand = vec![9010025];
    m.seats[0].level = crate::levels::LEVEL_HUA_SHEN;
    m.seats[0].life = 50;
    m.seats[0].exp = 10;
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].life, 35);
    assert_eq!(m.seats[0].exp, 10);
    assert_eq!(
        m.seats[0].hand.len(),
        2,
        "must draw 2 tier-5 cards from pool"
    );
    assert!(m.seats[0].hand.iter().all(|&id| m.cards.as_ref().unwrap().realm(id) == 5));

    m.seats[0].hand = vec![33];
    m.seats[0].life = 50;
    m.seats[0].exp = 10;
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].life, 52);
    assert_eq!(m.seats[0].exp, 11);
    assert!(m.seats[0].hand.is_empty());

    m.seats[0].hand = vec![259];
    m.seats[0].life = 98;
    m.seats[1].life = 80;
    m.seats[2].life = 0;
    m.seats[3].life = 40;
    m.seats[3].eliminated = true;
    m.seats[4].life = 90;
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].life, 118);
    assert_eq!(m.seats[1].life, 85);
    assert_eq!(m.seats[2].life, 0);
    assert_eq!(m.seats[3].life, 40);
    assert_eq!(m.seats[4].life, 90);
    m.seats[0].hand = vec![259];
    m.seats[0].life = 80;
    m.seats[1].life = 95;
    m.step(0, GlobalAction::RefineProduct { hand_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].life, 105);
    assert_eq!(m.seats[1].life, 95);
}

#[test]
fn analogy_excludes_painter_even_when_held_by_another_career() {
    let mut m = attached_economy_match(config(105));
    m.seats[0].career_id = Some(1);
    m.seats[0].level = 4;
    m.seats[0].chance = 5;
    let mut received_own = false;
    for _ in 0..32 {
        m.seats[0].hand = vec![6_000_010];
        m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
        let gift = m.seats[0].hand[0];
        let table = m.cards.as_ref().unwrap();
        let job = table.get(gift).unwrap().career.unwrap();
        assert_ne!(job, 4);
        assert!((2..=4).contains(&table.realm(gift)));
        received_own |= job == 1;
    }
    assert!(received_own);
    assert_eq!(m.seats[0].chance, 5);
}

#[test]
fn huashi_replace_gifts_and_sword_naming() {
    let mut cfg = config(105);
    cfg.roster[1] = ProfileId::new(1_000_005, 4).unwrap();
    let mut m = attached_economy_match(cfg);
    m.seats[0].chance = 5;

    m.seats[0].hand = vec![6000002];
    let ch_before = m.seats[0].chance;
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].chance, ch_before - 1 + 2);

    m.seats[0].hand = vec![6000009];
    m.seats[0].level = 3;
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand.len(), 1);
    let gifted = m.seats[0].hand[0];
    assert_eq!(m.cards.as_ref().unwrap().realm(gifted), 3);

    m.seats[0].career_id = Some(4);
    m.seats[0].hand = vec![6000010];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand.len(), 1);

    m.seats[0].hand = vec![6000015];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].hand.len(), 1);
    let up_card = m.seats[0].hand[0];
    assert_eq!(up_card / 10000 % 100, 1, "must be tier 2 (+10000)");

    m.seats[1].level = 5;
    m.seats[1].talents = vec![96];
    let h_before = m.seats[1].hand.len();
    m.step(
        1,
        GlobalAction::SelectSwordEffect {
            talent_id: 96,
            choice_index: 2,
        },
    )
    .unwrap();
    assert_eq!(m.seats[1].hand.len(), h_before + 2);
    for &id in &m.seats[1].hand[h_before..] {
        let card = m.cards.as_ref().unwrap().get(id).unwrap();
        assert_eq!(card.sect, Some(1));
        assert!(card.realm >= 4 && card.name.contains('剑'));
    }

    m.seats[0].grid = vec![6000011, 6000014, 0, 0, 0, 0, 0, 0];
    let fixture = m
        .build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1)
        .unwrap();
    assert_eq!(fixture.players.p1.cards.len(), 8);
    assert_eq!(fixture.players.p1.active_slot_count, 8);
    let ids: Vec<i64> = fixture.players.p1.cards.iter().map(|c| c.id).collect();
    assert_eq!(ids, vec![6000011, 6000014, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn qi_wangyou_jade_bottle_lifecycle_and_battle_injection() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut m = MatchState::new(config(201)).unwrap();
    let card_config_path = root.join("../shared/data/original-card-configs.json");
    m.cards = Some(crate::cards::CardTable::load(&card_config_path).unwrap().into());
    m.talents = Some(
        crate::talents::TalentTable::load(
            &root.join("..").join(crate::tables::TALENT_ARCHIVE),
        )
        .unwrap()
        .into(),
    );
    m.phase = GamePhase::Arrange;

    m.seats[0].talents = vec![199];
    m.seats[0].hand = vec![7000036];
    m.seats[0].exp = 5;

    m.step(
        0,
        GlobalAction::PutInBottle {
            hand_index: 0,
            slot: 0,
        },
    )
    .unwrap();
    assert_eq!(m.seats[0].bottle_cards[0], 7000036);
    assert_eq!(m.seats[0].hand.len(), 0);
    assert_eq!(m.seats[0].exp, 6);

    m.seats[0].hand = vec![7000031];
    assert!(matches!(
        m.step(
            0,
            GlobalAction::PutInBottle {
                hand_index: 0,
                slot: 0
            }
        ),
        Err(GlobalError::IllegalAction(_))
    ));

    let _fixture = m
        .build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1)
        .unwrap();
    assert_eq!(m.seats[0].bottle_cards[0], 7000036);
    m.step(0, GlobalAction::TakeOutBottle { slot: 0 }).unwrap();
    assert_eq!(m.seats[0].bottle_cards[0], 0);
    assert!(m.seats[0].hand.contains(&7000036));
    assert_eq!(m.seats[0].exp, 5);

    assert!(matches!(
        m.step(0, GlobalAction::TakeOutBottle { slot: 0 }),
        Err(GlobalError::IllegalAction(_))
    ));
}

#[test]
fn comprehensive_talents_coverage_draws_breakthrough_and_locks() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut m = MatchState::new(config(301)).unwrap();
    let card_config_path = root.join("../shared/data/original-card-configs.json");
    m.cards = Some(crate::cards::CardTable::load(&card_config_path).unwrap().into());
    m.talents = Some(
        crate::talents::TalentTable::load(
            &root.join("..").join(crate::tables::TALENT_ARCHIVE),
        )
        .unwrap()
        .into(),
    );
    let pool =
        crate::card_pool::CardPool::from_card_configs(&card_config_path, 2000004, 8888).unwrap();
    m.pools = vec![Some(pool); SEAT_COUNT];

    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![12];
    m.seats[0].exp = 5;
    m.seats[0].chance = 5;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].exp, 7);
    assert_eq!(m.seats[0].chance, 2);

    m.seats[0].talents = vec![105];
    m.seats[0].life = 40;
    m.seats[0].jiangsha_used = false;
    m.apply_life_damage(0, 16).unwrap();
    assert_eq!(m.seats[0].life, 40, "first >=15 damage must be nullified");
    assert!(m.seats[0].jiangsha_used);
    m.apply_life_damage(0, 16).unwrap();
    assert_eq!(
        m.seats[0].life, 24,
        "second >=15 damage must not be nullified"
    );

    m.phase = GamePhase::Arrange;
    m.seats[0].talents = vec![18];
    m.seats[0].first_replace_free = true;
    m.seats[0].chance = 3;
    m.seats[0].hand = vec![2000010, 2000011];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(
        m.seats[0].chance, 3,
        "first replace must not spend replace chance"
    );
    assert!(!m.seats[0].first_replace_free);

    m.seats[0].talents = vec![104];
    m.seats[0].life = 30;
    m.seats[0].hand = vec![22];
    m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].life, 46);

    m.seats[0].chance = 2;
    m.seats[0].hand = vec![22];
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].chance, 2 - 1 + 7);

    m.seats[0].talents = vec![129];
    m.seats[0].chance = 1;
    m.seats[0].curiosity_triggers = 0;
    m.seats[0].hand = vec![2000011];
    let h_len_before = m.seats[0].hand.len();
    m.step(0, GlobalAction::Replace { hand_index: 0 }).unwrap();
    assert_eq!(m.seats[0].chance, 1, "curiosity must refund 1 chance");
    assert_eq!(m.seats[0].curiosity_triggers, 1);
    assert_eq!(
        m.seats[0].hand.len(),
        h_len_before,
        "curiosity replaces the outgoing card 1-for-1"
    );
    let reward_id = m.seats[0].hand[0];
    let reward_base = crate::cards::base_id(reward_id);
    let reward_card = m.cards.as_ref().unwrap().get(reward_id).unwrap();
    assert!(
        (33..=37).contains(&reward_base)
            || reward_card.subcategory == crate::cards::SUBCAT_ARTIFACT
            || reward_card.subcategory == crate::cards::SUBCAT_PET,
        "unexpected curiosity reward {reward_id}"
    );

    m.seats[0].talents = vec![7];
    m.seats[0].life = 5;
    m.seats[0].chance = 1;
    m.seats[0].life_lock_used = false;
    m.apply_life_damage(0, 10).unwrap();
    assert_eq!(m.seats[0].life, 1);
    assert!(!m.seats[0].eliminated);
    assert_eq!(m.seats[0].chance, 6);
}

#[test]
fn midround_breakthrough_releases_daoyun_owed_before_deploy() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(777)).unwrap();
    m.attach(&mut tables).unwrap();
    let c_r2: i64 = 8;
    assert!(yixian_engine::original_card_definition_by_id(c_r2).is_some());
    let r1: i64 = 20;
    let r2: i64 = 45;
    {
        let ct = m.cards.as_ref().unwrap();
        assert_eq!(ct.realm(c_r2), 2);
        assert!(crate::cards::is_refinable_normal(ct, r1));
        assert!(crate::cards::is_refinable_normal(ct, r2));
        assert_eq!(crate::cards::refine_exp_gain(r1), 1);
        assert_eq!(crate::cards::refine_exp_gain(r2), 1);
    }
    m.seats[0].level = 1;
    m.seats[0].exp = 7;
    m.seats[0].hand = vec![r1, r2];
    m.seats[0].daoyun_owed = vec![c_r2];
    m.seats[0].talent_candidates = Vec::new();
    m.seats[0].grid = vec![0; m.seats[0].grid.len()];
    let mut plans: Vec<SeatPlan> = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].talent_choice = Some(0);
    plans[0].refine_cards = vec![r1, r2];
    plans[0].deploy = vec![c_r2];
    let report = m.play_round(&plans).unwrap();
    assert_eq!(
        report.invalid_actions, 0,
        "mid-round breakthrough deploy must be legal"
    );
    assert_eq!(
        m.seats[0].level, 2,
        "SelectTalent must fire immediately after refine_cards"
    );
    assert!(
        !m.seats[0].daoyun_owed.contains(&c_r2),
        "daoyun_owed must release c_r2 on breakthrough"
    );
    assert!(
        m.seats[0].grid.contains(&c_r2),
        "c_r2 must be deployed in the same round, got {:?}",
        m.seats[0].grid
    );
}

#[test]
fn grid_cards_can_be_refined_and_replaced_via_plan() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(778)).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].level = 1;
    m.seats[0].exp = 0;
    m.seats[0].hand = vec![20000];
    m.seats[0].grid = vec![8, 0, 0];
    m.seats[0].talent_candidates = Vec::new();
    m.seats[0].refine_count = 0;
    m.seats[1].level = 1;
    m.seats[1].exp = 0;
    m.seats[1].hand = vec![20000];
    m.seats[1].grid = vec![20, 0, 0];
    m.seats[1].talent_candidates = Vec::new();
    let mut plans: Vec<SeatPlan> = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].talent_choice = Some(0);
    plans[0].refine_cards = vec![8];
    plans[1].talent_choice = Some(0);
    plans[1].replace_cards = vec![20];
    let report = m.play_round(&plans).unwrap();
    assert_eq!(
        report.invalid_actions, 0,
        "grid refine/replace via plan must be legal"
    );
    assert!(
        !m.seats[0].grid.contains(&8),
        "refined grid card must leave grid, got {:?}",
        m.seats[0].grid
    );
    assert!(
        !m.seats[0].hand.contains(&8),
        "refined grid card must be gone from hand, got {:?}",
        m.seats[0].hand
    );
    assert_eq!(
        m.seats[0].refine_count, 1,
        "grid card refine must have executed"
    );
    assert!(
        !m.seats[1].grid.contains(&20),
        "replaced grid card must leave grid, got {:?}",
        m.seats[1].grid
    );
    assert!(
        !m.seats[1].hand.contains(&20),
        "replaced grid card must be gone from hand, got {:?}",
        m.seats[1].hand
    );
}

#[test]
fn r15_daoyun_does_not_repeat_after_selection() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(880);
    cfg.max_rounds = 20;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.round = 15;
    for s in &mut m.seats {
        s.round = 15;
        s.selected_daoyun = vec![27];
        s.dao_yun = 27;
        s.daoyun_candidates.clear();
    }
    m.seats[0].level = 1;
    m.seats[0].exp = 9;
    m.ensure_windows();
    assert_eq!(m.seats[0].dao_yun, 0);
    assert_eq!(m.seats[0].daoyun_candidates.len(), 4);
    let mut plans: Vec<SeatPlan> = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].daoyun_choice = Some(0);
    plans[0].talent_choice = Some(0);
    let report = m.play_round(&plans).unwrap();
    assert_eq!(report.round, 15);
    assert_eq!(m.round, 16);
    assert_eq!(
        m.seats[0].selected_daoyun.len(),
        2,
        "R15 must pick once for total 2"
    );
    assert!(
        m.seats[0].daoyun_candidates.is_empty(),
        "R16 must not re-open daoyun after R15 selection"
    );
    m.ensure_windows();
    assert!(
        m.seats[0].daoyun_candidates.is_empty(),
        "ensure_windows in R16 must stay empty"
    );
}

#[test]
fn post_replace_fuse_upgrades_deploy_without_holes_or_invalids() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(881);
    cfg.max_rounds = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.pools[0] = Some(crate::card_pool::CardPool::from_entries(
        vec![crate::card_pool::PoolEntry {
            name: "test4".into(),
            card_id: 4_000_004,
            sect: Some(2),
            career: None,
            min_realm: 1,
            remaining: 4,
            owner: None,
        }],
        1,
    ));
    m.seats[0].level = 1;
    m.seats[0].exp = 0;
    m.seats[0].chance = 3;
    m.seats[0].hand = vec![4_000_001];
    m.seats[0].grid = vec![4_000_004, 4_000_005, 0];
    m.seats[0].talent_candidates = Vec::new();
    let mut plans: Vec<SeatPlan> = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].feed = true;
    plans[0].upgrade = true;
    plans[0].replace_cards = vec![4_000_001];
    plans[0].deploy = vec![4_000_004, 4_000_005];
    let report = m.play_round(&plans).unwrap();
    assert_eq!(
        report.invalid_actions, 0,
        "post-replace fuse must not cause invalid deploy"
    );
    assert_eq!(
        m.seats[0].grid[0], 4_010_004,
        "upgraded copy must fill slot 0 cleanly"
    );
    assert_eq!(
        m.seats[0].grid[1], 4_000_005,
        "remaining slot must stay intact without holes"
    );
    assert_eq!(
        m.seats[0].exp, 2,
        "post-draw fuse (+1) + settle (+2 - 1 from opening talent 48) must apply"
    );
}

#[test]
fn post_economy_beam_deploy_uses_drawn_card_and_preround_opponents() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(882);
    cfg.max_rounds = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.pools[0] = Some(crate::card_pool::CardPool::from_entries(
        vec![crate::card_pool::PoolEntry {
            name: "test13".into(),
            card_id: 4_000_013,
            sect: Some(2),
            career: None,
            min_realm: 1,
            remaining: 4,
            owner: None,
        }],
        1,
    ));
    m.seats[0].level = 1;
    m.seats[0].exp = 0;
    m.seats[0].chance = 3;
    m.seats[0].hand = vec![4_000_001];
    m.seats[0].grid = vec![4_000_005, 0, 0];
    m.seats[0].talent_candidates = Vec::new();
    m.seats[1].grid = vec![4_000_005, 4_000_005, 0];
    let mut plans: Vec<SeatPlan> = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].replace_cards = vec![4_000_001];
    plans[0].deploy = vec![4_000_005];
    plans[0].beam_opponents = vec![1];
    let report = m.play_round(&plans).unwrap();
    assert_eq!(report.invalid_actions, 0);
    assert!(
        m.seats[0].grid.contains(&4_000_013),
        "post-economy beam must deploy drawn 4_000_013, got {:?}",
        m.seats[0].grid
    );
    assert!(m.seats[0].grid.contains(&4_000_005));

    let mut opp_snap = m.seats.clone();
    opp_snap[1].eliminated = true;
    let skipped = m
        .beam_deploy_with_opponents(
            0,
            &[4_000_013, 4_000_005],
            3,
            &[1],
            Some(&opp_snap),
            Some(&[4_000_005]),
        )
        .unwrap();
    assert!(
        skipped.is_empty(),
        "eliminated pre-round opponent snapshot must be respected"
    );
}

#[test]
fn post_economy_beam_short_seed_does_not_double_drop_and_can_grow() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(883);
    cfg.max_rounds = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].level = 5;
    m.seats[0].grid = vec![0; 8];
    m.seats[1].grid = vec![4_000_005; 8];
    let pool = vec![
        4_000_001, 4_000_002, 4_000_003, 4_000_004, 4_000_005, 4_000_006, 4_000_013, 4_000_014,
    ];
    let short_seed = vec![
        4_000_001, 4_000_002, 4_000_003, 4_000_004, 4_000_005, 4_000_006,
    ];
    let chosen = m
        .beam_deploy_with_opponents(0, &pool, 8, &[1], None, Some(&short_seed))
        .unwrap();
    assert!(
        chosen.len() >= 6,
        "6-card extra_seed on 8-slot grid must never double-drop below 6: got {:?}",
        chosen
    );
}

#[test]
fn beam_deploy_enforces_two_limited_card_cap() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(884);
    cfg.max_rounds = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].level = 5;
    m.seats[0].grid = vec![0; 5];
    m.seats[1].grid = vec![4_000_005; 5];
    let pool = vec![
        8_000_005, 8_000_011, 8_000_013, 8_000_016, 4_000_001, 4_000_002, 4_000_003,
    ];
    let chosen = m
        .beam_deploy_with_opponents(0, &pool, 5, &[1], None, None)
        .unwrap();
    let ct = m.cards.as_ref().unwrap();
    let limited_count = chosen.iter().filter(|&&c| ct.is_limited(c)).count();
    assert!(
        limited_count <= 2,
        "beam_deploy must obey CheckCardToDeckLimit <= 2 limited cards: got {} in {:?}",
        limited_count,
        chosen
    );
}

#[test]
fn wave_receipts_count_executed_replacements_not_requests_or_chance_delta() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(79)).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].chance = 1;
    m.seats[0].hand = vec![6_000_002, 2, 3];
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].replace_cards = vec![6_000_002];
    let mut expected = [0; SEAT_COUNT];
    expected[0] = 1;
    assert_eq!(m.begin_round_economy(&plans).unwrap(), expected);
    assert_eq!(m.seats[0].chance, 2);
    plans[0].replace_cards = vec![2, 3, 2];
    expected[0] = 2;
    assert_eq!(m.apply_replace_wave(&plans).unwrap(), expected);
    assert_eq!(m.pending_round_invalid, 0);
    assert_eq!(m.apply_replace_wave(&plans).unwrap(), [0; SEAT_COUNT]);
}

#[test]
fn ranked_card_picks_and_queued_overrides_survive_replace_waves() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(8104);
    cfg.season_mechanism = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    for seat in &mut m.seats[1..] {
        seat.eliminated = true;
    }
    let candidates = vec![280, 281, 322];
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].xianmo_card_rank = vec![999, 322, 280];
    plans[0].xianmo_card_picks = vec![1];
    crate::xian_mo::picker::open_static_pick(&mut m.seats[0].xian_mo, 5003, candidates.clone());
    m.begin_round_economy(&plans).unwrap();
    assert!(m.seats[0].hand.contains(&281));

    plans[0].xianmo_card_picks.clear();
    crate::xian_mo::picker::open_static_pick(&mut m.seats[0].xian_mo, 5003, candidates.clone());
    m.apply_replace_wave(&plans).unwrap();
    assert!(m.seats[0].hand.contains(&322));
    let report = m.finish_round(&plans).unwrap();
    assert_eq!(report.invalid_actions, 0);
    assert_eq!(report.xianmo_card_picks, [281, 322].map(|chosen| XianMoCardPickRecord {
        seat: 0, strategy_id: 5003, candidates: candidates.clone(), chosen,
    }));
}

#[test]
fn play_round_records_mid_round_talent_choices() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(885);
    cfg.max_rounds = 4;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    let refine_card = *m.seats[0].hand.iter().find(|&&c| c != 19).unwrap();
    m.seats[0].exp = 8;
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].refine_cards = vec![refine_card];
    let report = m.play_round(&plans).unwrap();
    let mid: Vec<_> = report
        .talent_choices
        .iter()
        .filter(|r| r.seat == 0)
        .collect();
    assert!(
        !mid.is_empty(),
        "expected mid-round talent choice recorded for seat 0"
    );
    assert!(mid[0].candidates.contains(&mid[0].chosen));
    assert!(m.seats[0].talents.contains(&mid[0].chosen));
}

include!("tests_extra_battle.rs");

#[test]
fn beam_physical_pricing_matches_reference_widths_all_empty_and_unknown() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config(946)).unwrap();
    m.attach(&mut tables).unwrap();
    let strong = 1_020_001;
    let filler = 4_000_003;
    m.seats[0].level = 3;
    m.seats[0].life = 60;
    m.seats[0].grid = vec![0, 0, 0];
    m.seats[1].level = 3;
    m.seats[1].life = 22;
    m.seats[1].grid = vec![strong, strong, strong];
    publish_previous_fighters(&mut m);
    let ref_score = |m: &MatchState, formation: &[i64]| -> f64 {
        let real_init = real_initiative_enabled();
        let sides: Vec<yixian_engine::PlayerSide> = if !real_init {
            vec![yixian_engine::PlayerSide::P1, yixian_engine::PlayerSide::P2]
        } else {
            let s1 = &m.seats[0];
            let s2 = &m.seats[1];
            let sc1 = s1.exp + m.seat_speed_for(s1, formation, m.round);
            let sc2 = s2.exp + m.seat_speed_for(s2, &s2.grid, m.round);
            if sc1 > sc2 {
                vec![yixian_engine::PlayerSide::P1]
            } else if sc2 > sc1 {
                vec![yixian_engine::PlayerSide::P2]
            } else {
                vec![yixian_engine::PlayerSide::P1, yixian_engine::PlayerSide::P2]
            }
        };
        let mut sub = 0.0;
        for side in &sides {
            let (won, hp) = m.eval_duel_with_side(0, 1, formation, None, *side).unwrap();
            sub += (if won { 1.0 } else { 0.0 }) + hp as f64 / 1000.0;
        }
        sub / sides.len() as f64
    };
    let cands: Vec<Vec<i64>> = vec![
        vec![],
        vec![0, 0, 0],
        vec![strong],
        vec![strong, strong],
        vec![strong, strong, filler],
        vec![strong, 0, filler],
    ];
    for cand in &cands {
        let fixture = m
            .build_battle_fixture_with_grid(0, 1, yixian_engine::PlayerSide::P1, Some(cand))
            .unwrap();
        let ids: Vec<i64> = fixture.players.p1.cards.iter().map(|c| c.id).collect();
        let expected: Vec<i64> = (0..3)
            .map(|i| cand.get(i).copied().unwrap_or(0))
            .collect();
        assert_eq!(ids, expected, "reference width for {cand:?}");
        assert_eq!(fixture.players.p1.active_slot_count, 3);
    }
    let pool = vec![strong, strong, filler];
    let chosen = m.beam_deploy(0, &pool, 3, &[1]).unwrap();
    let mut sorted = chosen.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, pool);
    let chosen_score = ref_score(&m, &chosen);
    for cand in &cands {
        let sc = ref_score(&m, cand);
        assert!(
            chosen_score + 1e-9 >= sc,
            "beam pick {chosen:?} ({chosen_score}) must match/beat candidate {cand:?} ({sc}) under reference pricing"
        );
    }
    let empty_pick = m.beam_deploy(0, &[0], 3, &[1]).unwrap();
    assert_eq!(empty_pick, vec![0]);
    // Unknown ids fail closed identically in both paths.
    let beam_err = m.beam_deploy(0, &[9_999_999], 3, &[1]).unwrap_err();
    assert!(
        format!("{beam_err}").contains("no battle definition for card 9999999"),
        "beam unknown-id error: {beam_err}"
    );
    let ref_err = m.eval_duel(0, 1, &[9_999_999]).unwrap_err();
    assert!(format!("{ref_err}").contains("no battle definition for card 9999999"));
}

#[test]
fn missing_exact_id_refine_reports_one_witness_event_and_next_round_is_clean() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9101);
    cfg.max_rounds = 4;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].hand = vec![20];
    m.seats[0].grid = vec![0; m.seats[0].grid.len()];
    m.seats[0].talent_candidates = Vec::new();
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].refine_cards = vec![45];
    let report = m.play_round(&plans).unwrap();
    assert_eq!(report.invalid_actions, 1);
    assert_eq!(report.invalid_events.len(), 1);
    let event = &report.invalid_events[0];
    assert_eq!(event.round, 1);
    assert_eq!(event.seat, 0);
    assert_eq!(event.wave, 1);
    assert_eq!(event.field, "refineCards");
    assert_eq!(event.raw_id, Some(45));
    assert_eq!(event.reason, "stock_missing");
    let clean = vec![SeatPlan::default(); SEAT_COUNT];
    let report = m.play_round(&clean).unwrap();
    assert_eq!(report.invalid_actions, 0);
    assert!(report.invalid_events.is_empty());
}

#[test]
fn missing_exact_id_refine_in_replace_wave_reports_wave_two_witness() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(9102);
    cfg.max_rounds = 4;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();
    m.seats[0].hand = vec![20];
    m.seats[0].grid = vec![0; m.seats[0].grid.len()];
    m.seats[0].talent_candidates = Vec::new();
    let plans = vec![SeatPlan::default(); SEAT_COUNT];
    assert_eq!(m.begin_round_economy(&plans).unwrap(), [0; SEAT_COUNT]);
    let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
    wave[0].refine_cards = vec![45];
    assert_eq!(m.apply_replace_wave(&wave).unwrap(), [0; SEAT_COUNT]);
    let report = m.finish_round(&plans).unwrap();
    assert_eq!(report.invalid_actions, 1);
    assert_eq!(report.invalid_events.len(), 1);
    let event = &report.invalid_events[0];
    assert_eq!(event.round, 1);
    assert_eq!(event.seat, 0);
    assert_eq!(event.wave, 2);
    assert_eq!(event.field, "refineCards");
    assert_eq!(event.raw_id, Some(45));
    assert_eq!(event.reason, "stock_missing");
}

#[test]
fn replace_wave_inherits_round_ranks_but_explicit_ranks_win() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut cfg = config(8104);
    cfg.season_mechanism = 10;
    let mut m = MatchState::new(cfg).unwrap();
    m.attach(&mut tables).unwrap();

    let seat = 3;
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    let mut preview = m.clone();
    preview.begin_round_economy(&plans).unwrap();
    preview.seats[seat].exp = 9;
    preview.ensure_windows();
    let offer = &preview.seats[seat].talent_candidates;
    plans[seat].talent_rank = vec![offer[1]];
    plans[seat].xianmo_card_rank = vec![322];
    m.begin_round_economy(&plans).unwrap();
    m.seats[seat].hand = vec![2];
    m.seats[seat].exp = 8;
    assert!(m.seats[seat].talent_candidates.is_empty());
    crate::xian_mo::picker::open_static_pick(&mut m.seats[seat].xian_mo, 5003, vec![280, 281, 322]);

    let run = |mut wave: Vec<SeatPlan>, talent, card| {
        let mut state = m.clone();
        wave[seat].refine_cards = vec![2];
        state.apply_replace_wave(&wave).unwrap();
        assert_eq!(state.pending_round_invalid, 0);
        let choice = state.pending_round_talent_choices.last().unwrap();
        assert_eq!((choice.seat, &choice.candidates, choice.chosen), (seat, offer, talent));
        let pick = state.pending_round_card_picks.last().unwrap();
        assert_eq!((pick.seat, pick.chosen), (seat, card));
        assert!(state.seats[seat].talents.contains(&talent));
        assert!(state.seats[seat].hand.contains(&card));
        state
    };
    let cached = run(vec![SeatPlan::default(); SEAT_COUNT], offer[1], 322);
    let explicit = run(plans.clone(), offer[1], 322);
    assert_eq!(cached.seats, explicit.seats);
    assert_eq!(cached.pending_round_card_picks, explicit.pending_round_card_picks);
    assert_eq!(cached.pending_round_talent_choices, explicit.pending_round_talent_choices);

    plans[seat].talent_rank = vec![offer[2]];
    plans[seat].xianmo_card_rank = vec![281];
    run(plans, offer[2], 281);
}

fn economy_match(seed: u64) -> MatchState {
    attached_economy_match(config(seed))
}

fn attached_economy_match(config: MatchConfig) -> MatchState {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut m = MatchState::new(config).unwrap();
    m.attach(&mut tables).unwrap();
    m
}

fn strategy_pick(id: i64) -> crate::xian_mo::XianMoSelection {
    crate::xian_mo::XianMoSelection { id: 1, pendings: vec![id], selected: id }
}

#[test]
fn native_opening_chengxin_is_a_grant_outside_the_pool() {
    let mut cfg = config(92);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_005, 4).unwrap();
    let m = attached_economy_match(cfg);
    let s = &m.seats[0];
    assert_eq!(s.talents, [92]);
    assert_eq!(s.hand.len(), 6);
    assert_eq!(s.hand.iter().filter(|&&id| id == 19).count(), 1);
    assert!(s.hand.iter().filter(|&&id| id != 19).all(|&id| id / 1_000_000 == 1));
    assert!(!crate::cards::is_refinable_normal(m.cards.as_ref().unwrap(), 19));
    assert!(!crate::cards::is_replaceable(19));
}

#[test]
fn chengxin_submenus_submit_variant_ids_and_draw_once_on_naming() {
    let mut cfg = config(96);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_005, 4).unwrap();
    let mut m = attached_economy_match(cfg);
    m.seats[0].exp = 55;
    let mut chosen = vec![92];
    for (parent, options, pick) in [(93, 2, 1), (94, 3, 0), (95, 3, 1), (96, 3, 2)] {
        m.ensure_windows();
        let cands = &m.seats[0].talent_candidates;
        let ids: Vec<_> = (1..=options).map(|i| parent + 10_000 * i).collect();
        assert_eq!(cands.len(), ids.len() + 3);
        assert!(cands.starts_with(&ids));
        assert!(!cands.contains(&parent));
        let before = m.seats[0].hand.len();
        m.phase = GamePhase::TalentSelect;
        m.step(0, GlobalAction::SelectTalent { choice_index: pick }).unwrap();
        chosen.push(ids[pick]);
        assert_eq!(m.seats[0].talents, chosen);
        assert_eq!(m.seats[0].hand.len(), before + if parent == 96 { 2 } else { 0 });
    }
    m.seats[0].sword_forging_attack = 7;
    m.seats[0].grid = vec![19, 0, 0];
    let fixture = m.build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1).unwrap();
    assert_eq!(fixture.players.p1.talents, chosen);
    assert_eq!(fixture.players.p1.talent_temp_datas["92"], 7);
    m.phase = GamePhase::Arrange;
    let repick = GlobalAction::SelectSwordEffect { talent_id: 96, choice_index: 1 };
    assert!(m.step(0, repick.clone()).is_err());
    m.seats[0].xian_mo.sword_repick_armed = true;
    let hand = m.seats[0].hand.clone();
    m.step(0, repick).unwrap();
    assert_eq!(m.seats[0].hand, hand);
    assert_eq!(m.seats[0].talents.last(), Some(&20_096));
}

#[test]
fn native_opening_tiger_body_adds_max_hp_at_each_breakthrough() {
    let mut cfg = config(125);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(3_000_004, 4).unwrap();
    let mut m = attached_economy_match(cfg);
    assert_eq!(m.seats[0].talents, [125]);
    m.seats[0].exp = 55;
    for (level, talent, hp) in [(2, 89, 2), (3, 132, 5), (4, 91, 9), (5, 100, 14)] {
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![talent];
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].level, level);
        assert_eq!(m.seats[0].extra_max_hp, hp);
    }
}

#[test]
fn talent_136_huashen_opens_five_seal_pick_with_one_lv2() {
    let seals = [7000068, 7000069, 7000070, 7000071, 7000072];
    for season in [0, 10] {
        let mut cfg = config(136);
        cfg.season_mechanism = season;
        cfg.roster[0] = ProfileId::new(3000005, 5).unwrap();
        let mut m = attached_economy_match(cfg);
        let select = GlobalAction::SelectTalent { choice_index: 0 };
        assert!(m.seats[0].talents.contains(&136));
        for level in 2..=4 {
            m.seats[0].hand.clear();
            m.seats[0].talent_candidates = vec![8];
            m.phase = GamePhase::TalentSelect;
            m.step(0, select.clone()).unwrap();
            assert_eq!(m.seats[0].level, level);
            let roll = stream_seed(m.config.seed, 0, m.round, "seal");
            assert_eq!(m.seats[0].hand, [seals[(roll % 5) as usize]]);
            assert!(m.seats[0].xian_mo.pending_card_pick.is_none());
        }
        m.seats[0].hand.clear();
        m.seats[0].talent_candidates = vec![8];
        m.phase = GamePhase::TalentSelect;
        let mut scripted = m.clone();
        let mut occupied = m.clone();
        crate::xian_mo::open_static_pick(&mut occupied.seats[0].xian_mo, 5003, vec![280]);
        let existing = occupied.seats[0].xian_mo.pending_card_pick.clone();
        occupied.step(0, select.clone()).unwrap();
        assert_eq!(occupied.seats[0].xian_mo.pending_card_pick, existing);
        let roll = stream_seed(m.config.seed, 0, m.round, "seal");
        assert_eq!(occupied.seats[0].hand, [seals[(roll % 5) as usize]]);

        m.step(0, select.clone()).unwrap();
        assert_eq!(m.seats[0].level, 5);
        assert!(m.seats[0].hand.is_empty());
        let roll = stream_seed(m.config.seed, 0, m.round, "seal_lv2");
        let choice_index = (roll % 5) as usize;
        let mut expected = seals;
        expected[choice_index] += 10_000;
        let lv2 = expected[choice_index];
        let pending = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap();
        assert_eq!(pending.strategy_id, 136);
        assert_eq!(pending.candidates, expected);
        assert!(!pending.remove_from_pool);
        assert_eq!(pending.grant_star_override, None);
        assert!(expected.iter().all(|&card| m.cards.as_ref().unwrap().contains(card)));
        m.phase = GamePhase::Arrange;
        assert!(m.legal_actions(0).unwrap().contains(&ActionKind::PickXianMoCard));
        m.step(0, GlobalAction::PickXianMoCard { choice_index }).unwrap();
        assert_eq!(m.seats[0].hand, [lv2]);
        assert!(m.seats[0].xian_mo.pending_card_pick.is_none());

        let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
        plans[0].xianmo_card_rank = vec![lv2];
        scripted.begin_round_economy(&plans).unwrap();
        assert_eq!(scripted.pending_round_invalid, 0);
        let pick = scripted.pending_round_card_picks.last().unwrap();
        assert_eq!((pick.seat, pick.strategy_id, pick.chosen), (0, 136, lv2));
        assert_eq!(scripted.seats[0].hand, [lv2]);
        assert!(scripted.seats[0].xian_mo.pending_card_pick.is_none());
    }
}

#[test]
fn duanxuanzong_physique_cap_lifecycle_and_171_gain() {
    let mut cfg = config(171);
    cfg.max_rounds = 3;
    cfg.roster[0] = ProfileId::new(4000002, 5).unwrap();
    cfg.roster[1] = ProfileId::new(1000002, 5).unwrap();
    let mut m = attached_economy_match(cfg);
    let hand = &m.seats[0].hand;
    assert_eq!(hand.len(), 5);
    assert!(hand.iter().any(|&id| m.cards.as_ref().unwrap().get(id).unwrap().physique > 0.0));
    for (round, cap) in [(1, 6), (2, 11), (3, 16)] {
        assert_eq!(m.round, round);
        assert_eq!(m.seats[0].perms.get("10024"), Some(&cap));
        assert_eq!(m.seats[1].perms.get("10024"), Some(&cap));
        if round < 3 {
            m.phase = GamePhase::RoundSettle;
            m.settle_round().unwrap();
        }
    }
    let s = &mut m.seats[0];
    s.perms.insert("10023".into(), 16);
    s.level = 2;
    s.talent_candidates = vec![171];
    m.phase = GamePhase::TalentSelect;
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    let s = &m.seats[0];
    assert_eq!(s.level, 3);
    assert_eq!(s.perms.get("10024"), Some(&19));
    assert_eq!(s.perms.get("10023"), Some(&19));
    assert_eq!(s.physique_noheal, 19);
}

#[test]
fn physique_grants_exclude_cards_that_only_scale_with_physique() {
    let mut cfg = config(619903000);
    cfg.season_mechanism = 10;
    cfg.roster[1] = ProfileId::new(4_000_002, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    let cards = m.cards.as_ref().unwrap();
    assert!(m.seats[1].hand.iter().any(|&id| cards.get(id).unwrap().physique > 0.0));

    // 劈山掌 costs less life with physique. Only 锻拳 grants it.
    let pool = || crate::card_pool::CardPool::from_entries(
        [10_000_005, 10_000_004].into_iter().map(|id| crate::card_pool::PoolEntry {
            card_id: id, name: id.to_string(), sect: Some(4), career: None,
            min_realm: 1, remaining: if id == 10_000_005 { 50 } else { 3 }, owner: None,
        }).collect(), 1,
    );
    m.pools[1] = Some(pool());
    m.seats[1].hand = vec![10_000_001; 13];
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(m.seats[1].hand[13..], [10_000_004]);
    m.pools[1] = Some(pool());
    m.seats[1].hand.clear();
    m.seats[1].talent_candidates = vec![144];
    m.phase = GamePhase::TalentSelect;
    m.step(1, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    assert!(!m.seats[1].hand.is_empty());
    assert!(m.seats[1].hand.iter().all(|&id| id == 10_000_004));
}

#[test]
fn physique_breakthrough_thresholds_and_2008_2012_24001_discounts() {
    let mut cfg = config(2008);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(4000002, 5).unwrap();
    let base = attached_economy_match(cfg);
    for (id, reduction, thresholds) in [
        (0, 0, [9, 21, 36, 55]),
        (2008, 2, [7, 19, 34, 53]),
        (2012, 5, [4, 16, 31, 50]),
        (24001, 5, [4, 16, 31, 50]),
    ] {
        for (level, threshold) in (1..=4).zip(thresholds) {
            let mut m = base.clone();
            let s = &mut m.seats[0];
            s.level = level;
            s.exp = 0;
            if id != 0 {
                s.xian_mo.strategies = vec![strategy_pick(id)];
            }
            if matches!(id, 2012 | 24001) {
                m.step(0, GlobalAction::UseXianMo { strategy_id: id }).unwrap();
                assert_eq!(m.seats[0].xian_mo.next_breakthrough_reduction, reduction);
            }
            let remaining = |m: &MatchState| {
                let s = &m.seats[0];
                crate::xian_mo::xianmo_exp_to_next_breakthrough_with_physique(
                    m.xianmo.as_deref(), &s.xian_mo, s.level, s.exp, &m.levels, m.round,
                    s.effective_physique(),
                )
            };
            m.seats[0].perms.insert("10023".into(), threshold - 1);
            m.ensure_windows();
            assert!(m.seats[0].talent_candidates.is_empty());
            assert_eq!(remaining(&m), threshold);
            m.seats[0].perms.insert("10023".into(), threshold);
            m.ensure_windows();
            assert_eq!(m.seats[0].exp, 0);
            assert!(!m.seats[0].talent_candidates.is_empty());
            assert_eq!(remaining(&m), 0);
            m.phase = GamePhase::RoundSettle;
            assert!(m.settle_round().unwrap()[0]);
        }
    }
}

#[test]
fn fanqu_204_refine_and_refine_product_clamp_at_physique_cap() {
    let mut m = economy_match(204);
    for (action, card, bonus_exp) in [
        (GlobalAction::Refine { hand_index: 0 }, 51, 0),
        (GlobalAction::RefineProduct { hand_index: 0 }, 2_000_012, 1),
    ] {
        for (cap, bonus, before, after) in [(4, 2, 5, 6), (4, 2, 6, 6), (0, 0, 0, 0)] {
            let s = &mut m.seats[0];
            s.hand = vec![card];
            s.talents = vec![204];
            s.exp = 0;
            s.fanqu_skipped_exp = 0;
            s.physique_noheal = before;
            s.perms.insert("10023".into(), before);
            s.perms.insert("10024".into(), cap);
            s.xian_mo.physique_cap_bonus = bonus;
            m.step(0, action.clone()).unwrap();
            let s = &m.seats[0];
            assert_eq!(s.physique_noheal, after);
            assert_eq!(s.perms.get("10023"), Some(&after));
            assert_eq!(s.exp, bonus_exp);
            assert_eq!(s.fanqu_skipped_exp, 1);
        }
    }
}

#[test]
fn atomic_xisuidan_redirects_only_base_exp() {
    let mut m = economy_match(3);
    for (card, bonus) in [(2_000_012, 1), (2_010_012, 2), (2_020_012, 4)] {
        assert_eq!(crate::cards::refine_exp_gain(card), 1 + bonus);
        for fanqu in [false, true] {
            let s = &mut m.seats[0];
            s.hand = vec![card];
            s.talents = if fanqu { vec![204] } else { vec![] };
            s.exp = 63;
            s.fanqu_skipped_exp = 7;
            s.physique_noheal = 4;
            s.perms.remove("10023");
            m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
            let s = &m.seats[0];
            assert!(s.hand.is_empty());
            assert_eq!(s.exp, 63 + bonus + i64::from(!fanqu));
            assert_eq!(s.fanqu_skipped_exp, 7 + i64::from(fanqu));
            assert_eq!(s.physique_noheal, 4 + i64::from(fanqu));
        }
    }
}

#[test]
fn grid_fusion_returns_excess_limited_cards_in_slot_order() {
    let mut m = economy_match(8);
    let flower = 9_010_009; // 叶盾花 becomes Sustain only at the third tier.
    for action in [
        GlobalAction::Upgrade { hand_index: 0, grid_index: 0 },
        GlobalAction::MoveToGrid { hand_index: 0, grid_index: 0 },
    ] {
        m.seats[0].grid = vec![flower, 214, 4_010_027];
        m.seats[0].hand = vec![flower, 2];
        m.step(0, action).unwrap();
        assert_eq!(m.seats[0].grid, [flower + 10_000, 214, 0]);
        assert_eq!(m.seats[0].hand, [2, 4_010_027]);
    }
    m.seats[0].grid = vec![214, flower, 4_010_027, flower];
    m.step(0, GlobalAction::SwapGrid { first: 1, second: 3 }).unwrap();
    assert_eq!(m.seats[0].grid, [214, 0, 4_010_027, 0]);
    assert_eq!(m.seats[0].hand, [2, 4_010_027, flower + 10_000]);
    assert_eq!(m.seats[0].exp, 3);
}

#[test]
fn grid_move_rechecks_existing_excess_even_for_ordinary_cards() {
    let mut m = economy_match(8);
    let grid = [8_010_005, 8_000_004, 7_000_070, 7_030_090];
    m.seats[0].grid = grid.to_vec();
    m.seats[0].hand = vec![7_000_070];
    m.step(0, GlobalAction::Upgrade { hand_index: 0, grid_index: 2 }).unwrap();
    assert_eq!(m.seats[0].grid, [8_010_005, 8_000_004, 7_010_070, 0]);
    assert_eq!(m.seats[0].hand, [7_030_090]);
    m.seats[0].grid = grid.to_vec();
    m.step(0, GlobalAction::SwapGrid { first: 0, second: 3 }).unwrap();
    assert_eq!(m.seats[0].grid, [7_030_090, 8_000_004, 7_000_070, 0]);
    assert_eq!(m.seats[0].hand, [7_030_090, 8_010_005]);
    m.seats[0].grid = grid.to_vec();
    m.seats[0].hand = vec![214];
    assert!(m.step(0, GlobalAction::MoveToGrid { hand_index: 0, grid_index: 2 }).is_err());
    m.step(0, GlobalAction::MoveToGrid { hand_index: 0, grid_index: 0 }).unwrap();
    assert_eq!(m.seats[0].grid, [214, 8_000_004, 7_000_070, 0]);
    assert_eq!(m.seats[0].hand, [8_010_005, 7_030_090]);
}

#[test]
fn atomic_grid_upgrade_counts_towards_study_draw() {
    let mut m = economy_match(8);
    let s = &mut m.seats[0];
    s.xian_mo.strategies = vec![strategy_pick(23046)];
    s.talents = vec![29];
    s.refine_count = 6;
    s.grid = vec![2, 0, 0];
    s.hand = vec![2, 10_002];
    let draw = m.pools[0].clone().unwrap().draw_any(2, None, 1).unwrap();
    let upgrade = GlobalAction::Upgrade { hand_index: 0, grid_index: 0 };
    m.step(0, upgrade.clone()).unwrap();
    assert_eq!(m.seats[0].refine_count, 7);
    assert_eq!(m.seats[0].hand, [10_002]);
    m.step(0, upgrade).unwrap();
    let s = &m.seats[0];
    assert_eq!((s.refine_count, s.exp), (8, 2));
    assert_eq!(s.grid, [20_002, 0, 0]);
    assert_eq!(s.hand, [draw]);
}

#[test]
fn atomic_product_window_releases_grant_and_replaces_at_new_realm() {
    let mut m = economy_match(4);
    let mut opening = vec![SeatPlan::default(); SEAT_COUNT];
    opening[0].talent_rank = vec![71];
    m.begin_round_economy(&opening).unwrap();
    m.seats[0].exp = 7;
    m.seats[0].hand = vec![2_000_012, 6_000_009];
    m.seats[0].daoyun_owed = vec![8];
    for same_wave in [true, false] {
        for explicit_rank in [true, false] {
            let mut state = m.clone();
            let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
            wave[0].refine_products = vec![2_000_012];
            if explicit_rank {
                wave[0].talent_rank = vec![103];
            }
            if same_wave {
                wave[0].replace_cards = vec![6_000_009];
            }
            let replaces = state.apply_replace_wave(&wave).unwrap();
            assert_eq!(replaces[0], usize::from(same_wave));
            let s = &state.seats[0];
            let chosen = if explicit_rank { 103 } else { 71 };
            assert_eq!((s.level, s.exp), (2, 9));
            assert_eq!(s.talents, [48, chosen]);
            assert!(s.daoyun_owed.is_empty());
            let choices = &state.pending_round_talent_choices;
            assert_eq!(choices.len(), 1);
            assert_eq!(choices[0].candidates, [61, 103, 71, 8]);
            assert_eq!(choices[0].chosen, chosen);
            if !same_wave {
                assert_eq!(s.hand, [6_000_009, 8]);
                wave[0] = SeatPlan { replace_cards: vec![6_000_009], ..Default::default() };
                assert_eq!(state.apply_replace_wave(&wave).unwrap()[0], 1);
            }
            let s = &state.seats[0];
            assert_eq!(s.hand.len(), 2);
            assert_eq!(s.hand[0], 8);
            assert_eq!(state.cards.as_ref().unwrap().realm(s.hand[1]), 2);
            assert_eq!(s.chance, 2);
            assert_eq!(state.pending_round_invalid, 0);
        }
    }
}

#[test]
fn atomic_upgrade_wave_exhausts_stock_then_fuses_breakthrough_grants() {
    let mut m = economy_match(4);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0].talent_rank = vec![71];
    m.begin_round_economy(&plans).unwrap();
    let s = &mut m.seats[0];
    s.exp = 6;
    s.grid = vec![19, 2, 0];
    s.hand = vec![19, 19, 2, 2, 2, 8];
    s.daoyun_owed = vec![8];
    plans[0] = SeatPlan { feed: true, upgrade: true, ..Default::default() };
    assert_eq!(m.apply_replace_wave(&plans).unwrap(), [0; SEAT_COUNT]);
    let s = &m.seats[0];
    assert_eq!(s.grid, [19, 20_002, 0]);
    assert_eq!(s.hand, [19, 19, 10_008]);
    assert!(s.daoyun_owed.is_empty());
    assert_eq!((s.level, s.exp), (2, 10));
    assert_eq!(s.talents, [48, 71]);
    assert_eq!(m.pending_round_invalid, 0);
}

#[test]
fn atomic_begin_fuses_again_after_opening_grants() {
    let mut m = economy_match(4);
    m.round = 4;
    let seal = 7_000_068 + (stream_seed(4, 0, 4, "seal") % 5) as i64;
    let s = &mut m.seats[0];
    s.level = 3;
    s.exp = 35;
    s.talents = vec![136];
    s.daoyun_candidates = vec![3];
    s.grid = vec![3, 0, 0];
    s.hand = vec![seal, 8, 8];
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    plans[0] = SeatPlan {
        feed: true,
        upgrade: true,
        beam_seed: vec![seal, 8, 8],
        ..Default::default()
    };
    assert_eq!(m.begin_round_economy(&plans).unwrap(), [0; SEAT_COUNT]);
    let s = &m.seats[0];
    assert_eq!(s.selected_daoyun, [3]);
    assert!(s.daoyun_owed.is_empty());
    assert_eq!(s.talents, [136, 52]);
    assert_eq!((s.level, s.exp), (4, 38));
    assert_eq!(s.grid, [10_003, 0, 0]);
    assert_eq!(s.hand, [10_008, seal + 10_000]);
    assert_eq!(m.pending_round_invalid, 0);
}

#[test]
fn atomic_finish_beam_seed_does_not_reserve_stock() {
    let mut m = economy_match(4);
    let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
    m.begin_round_economy(&plans).unwrap();
    m.seats[0].grid = vec![3, 0, 0];
    m.seats[0].hand = vec![2, 2, 4];
    plans[0] = serde_json::from_value(serde_json::json!({
        "beamSeed": [3, 2, 2], "beamOpponents": [1], "beamBudget": "none"
    })).unwrap();
    let mut fallback = m.clone();
    let report = fallback.finish_round(&plans).unwrap();
    assert_eq!(report.invalid_actions, 0);
    assert_eq!(fallback.seats[0].grid, [3, 10_002, 0, 0]);

    plans[0].beam_budget = Some("lite".into());
    let report = m.finish_round(&plans).unwrap();
    assert_eq!(report.invalid_actions, 0);
    assert_eq!(m.seats[0].grid, [10_002, 3, 0, 0]);
}

#[test]
fn atomic_exp_shortfall_uses_the_live_breakthrough_rules() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
    let mut state = crate::xian_mo::XianMoState::default();
    let remaining = |s: &crate::xian_mo::XianMoState, level, exp, round| crate::xian_mo::xianmo_exp_to_next_breakthrough(
        Some(&tables.xianmo), s, level, exp, &tables.levels, round,
    );
    assert_eq!(remaining(&state, 1, 4, 1), 5);
    assert_eq!(remaining(&state, 1, 9, 1), 0);
    assert_eq!(remaining(&state, 5, 0, 1), 0);
    state.strategies = vec![strategy_pick(2008)];
    assert_eq!(remaining(&state, 1, 4, 1), 3);
    state.next_breakthrough_reduction = 2;
    assert_eq!(remaining(&state, 1, 4, 1), 1);
    assert_eq!(remaining(&state, 1, 6, 1), 0);
    state.next_breakthrough_reduction = 0;
    for id in [2009, 25011, 29001] {
        state.strategies = vec![strategy_pick(id)];
        for (level, round, need) in [(1, 3, 9), (2, 5, 21), (3, 8, 36), (4, 11, 55)] {
            assert_eq!(remaining(&state, level, 0, round - 1), need);
            assert_eq!(remaining(&state, level, 0, round), 0);
        }
    }
}

#[test]
fn non_battle_life_payments_trigger_talent_draws_and_recharge_7119() {
    let mut cfg = config(19);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(1_000_002, 5).unwrap();
    let mut m = attached_economy_match(cfg);
    let s = &mut m.seats[0];
    s.life = 38;
    s.talents = vec![19, 151];
    s.xian_mo.strategies = vec![strategy_pick(18004), strategy_pick(7119)];
    s.xian_mo.counters.insert(7119, 1);
    let hand = s.hand.len();
    let chance = s.chance;
    for (life, remainder, draws, chances) in [(33, 5, 0, 0), (23, 15, 0, 2), (8, 12, 1, 5)] {
        m.step(0, GlobalAction::UseXianMo { strategy_id: 18004 })
            .unwrap();
        let s = &m.seats[0];
        assert_eq!((s.life, s.blood_loss_counter), (life, remainder));
        assert_eq!(s.hand.len(), hand + draws);
        assert_eq!(s.xian_mo.counters[&7119], 1 - draws as i64);
        assert_eq!(s.chance, chance + chances);
    }
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![9];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
        .unwrap();
    let s = &m.seats[0];
    assert_eq!((s.life, s.blood_loss_counter), (1, 1));
    assert_eq!(s.hand.len(), hand + 4);
    assert_eq!(s.xian_mo.counters[&7119], -1);
}

#[test]
fn talent_19_pick_filters_realm_stock_sect_and_pool_career() {
    let mut m = economy_match(23041);
    let s = &mut m.seats[0];
    s.talents = vec![19];
    s.xian_mo.strategies = vec![strategy_pick(23041)];
    s.level = 2;
    s.career_id = None;
    let entries = [
        (1, Some(2), None, 2, 1),
        (2, None, Some(2), 2, 1),
        (3, Some(1), None, 2, 1),
        (4, Some(2), Some(3), 2, 1),
        (5, None, Some(2), 1, 1),
        (6, Some(2), None, 2, 0),
    ]
    .into_iter()
    .map(
        |(card_id, sect, career, min_realm, remaining)| crate::card_pool::PoolEntry {
            card_id,
            sect,
            career,
            min_realm,
            remaining,
            owner: None,
            name: card_id.to_string(),
        },
    )
    .collect();
    m.pools[0] = Some(crate::card_pool::CardPool::from_entries(entries, 1));
    m.apply_life_damage(0, 18).unwrap();
    let pick = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap();
    assert_eq!(pick.strategy_id, 23041);
    let mut candidates = pick.candidates.clone();
    candidates.sort_unstable();
    assert_eq!(candidates, [1, 2]);
}

#[test]
fn talent_6_extends_storage_before_income_including_4004_base_1() {
    let mut cfg = config(6);
    cfg.season_mechanism = 10;
    let mut m = attached_economy_match(cfg);
    for (seat, talent) in [6, 10006, 20006, 6, 6].into_iter().enumerate() {
        m.seats[seat].talents = vec![talent];
        m.seats[seat].chance = 50;
    }
    m.seats[3].xian_mo.strategies = vec![strategy_pick(4004)];
    m.seats[4].xian_mo.strategies = vec![strategy_pick(23037), strategy_pick(4004)];
    m.seats[5].xian_mo.strategies = vec![strategy_pick(4004)];
    m.seats[5].chance = 50;
    // 4004 lowers base storage cap from 25 -> 1; Talent 6 (+6) stacks on top -> 7;
    // 4004 alone stays 1; 23037 overrides both to unlimited.
    assert_eq!(m.effective_chance_cap_for_seat(3), 7);
    assert_eq!(m.effective_chance_cap_for_seat(4), i64::MAX);
    assert_eq!(m.effective_chance_cap_for_seat(5), 1);
    m.phase = GamePhase::RoundSettle;
    m.settle_round().unwrap();
    assert_eq!(
        m.seats[..4].iter().map(|s| s.chance).collect::<Vec<_>>(),
        [34, 36, 38, 11]
    );
    assert_eq!(m.seats[5].chance, 5);
}

#[test]
fn over_cap_converts_natural_draws_but_keeps_the_round_talent_draw() {
    for (character, talent, card) in [(2_000_004, 48, 4_000_016), (4_000_002, 170, 10_000_031)] {
        let mut cfg = config(418);
        cfg.roster[0].character_id = character;
        let mut m = attached_economy_match(cfg);
        m.round = 11;
        m.phase = GamePhase::RoundSettle;
        let seat = &mut m.seats[0];
        seat.talents = vec![talent];
        seat.level = 5;
        seat.career_id = Some(5);
        let base = if character == 2_000_004 { 4_000_000 } else { 10_000_000 };
        let opening: Vec<_> = (1..=13).map(|slot| base + slot).collect();
        seat.hand = opening.clone();
        seat.grid.clear();
        seat.exp = 12;
        m.pools[0] = Some(crate::card_pool::CardPool::from_entries(
            vec![crate::card_pool::PoolEntry {
                card_id: card, name: card.to_string(), sect: Some(character / 1_000_000),
                career: None, min_realm: 1, remaining: 2, owner: None,
            }],
            1,
        ));
        m.settle_round().unwrap();
        assert_eq!(m.seats[0].exp, 17);
        let mut expected = opening;
        expected.push(card);
        assert_eq!(m.seats[0].hand, expected);
        assert_eq!(m.pools[0].as_ref().unwrap().entries[0].remaining, 1);
    }
}

#[test]
fn empty_job_uses_the_third_sect_card_in_a_late_deal() {
    let mut m = attached_economy_match(config(412));
    m.round = 12;
    m.phase = GamePhase::RoundSettle;
    let seat = &mut m.seats[0];
    seat.hand.clear();
    seat.grid.clear();
    seat.talents.clear();
    seat.career_id = Some(5);
    let entries = (4_000_001..=4_000_004).map(|id: i64| crate::card_pool::PoolEntry {
        card_id: id, sect: Some(2), career: None, name: id.to_string(), owner: None,
        min_realm: 1, remaining: 1,
    }).collect();
    let mut pool = crate::card_pool::CardPool::from_entries(entries, 1);
    pool.unlock(2, Some(5), 1);
    m.pools[0] = Some(pool.clone());
    let expected: Vec<_> = (0..4).map(|_| pool.draw(Some(2), None, 1).unwrap()).collect();
    m.settle_round().unwrap();
    assert_eq!(m.seats[0].hand, expected);
}

#[test]
fn freely_dealt_career_card_precedes_late_and_talent_draws() {
    let sect_card = 4_000_016;
    let career_card = 8_000_001;
    for (round, expected) in [
        (8, vec![sect_card, sect_card, career_card, sect_card]),
        (12, vec![sect_card, sect_card, career_card, sect_card, sect_card]),
    ] {
        let mut m = attached_economy_match(config(412));
        m.round = round;
        m.phase = GamePhase::RoundSettle;
        let s = &mut m.seats[0];
        s.hand.clear();
        s.grid.clear();
        s.talents = vec![48];
        s.career_id = Some(5);
        let entries = [(sect_card, Some(2), None), (career_card, None, Some(5))]
            .into_iter().map(|(card_id, sect, career)| crate::card_pool::PoolEntry {
                card_id, sect, career, name: card_id.to_string(), owner: None,
                min_realm: 1, remaining: 8,
            }).collect();
        m.pools[0] = Some(crate::card_pool::CardPool::from_entries(entries, 1));
        m.settle_round().unwrap();
        assert_eq!(m.seats[0].hand, expected);
    }
}

#[test]
fn physique_cap_talent_selection_is_signed_and_precedes_physique() {
    for (id, delta_cap, gain) in [
        (176, 2, 0), (10176, 2, 0), (20176, 3, 0), (30176, 4, 0),
        (146, 2, 5), (10146, 3, 6), (20146, 4, 8), (30146, 8, 12),
        (118, -1, 0), (10118, -1, 0), (20118, -2, 0), (30118, -3, 0),
    ] {
        let mut m = economy_match(146);
        m.phase = GamePhase::TalentSelect;
        let s = &mut m.seats[0];
        s.level = 2;
        s.exp = 40;
        let start_cap = if id == 30118 { 1 } else { 50 };
        s.perms.insert("10024".into(), start_cap);
        s.perms.insert("10023".into(), start_cap);
        s.physique_noheal = start_cap;
        s.talent_candidates = vec![id];
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        let s = &m.seats[0];
        assert_eq!(s.effective_physique_cap(), (start_cap + delta_cap).max(0), "{id}");
        let physique = start_cap + gain.min(delta_cap.max(0));
        assert_eq!((s.physique_noheal, s.perms["10023"]), (physique, physique), "{id}");
    }
}

#[test]
fn physique_cap_23062_unlimits_only_the_183_win_reward() {
    let mut cfg = config(183);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(4_000_004, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    assert!(m.seats[0].talents.contains(&183));
    let before = m.seats[0].effective_physique_cap();
    for _ in 0..6 {
        m.record_battle_win(0);
    }
    assert_eq!(m.seats[0].effective_physique_cap(), before + 4);
    m.seats[0].xian_mo.strategies = vec![strategy_pick(23062)];
    m.record_battle_win(0);
    assert_eq!(m.seats[0].effective_physique_cap(), before + 5);
    assert_eq!(m.seats[0].physique_cap_wins, 5);
    m.seats[0].talents.clear();
    m.record_battle_win(0);
    assert_eq!(m.seats[0].effective_physique_cap(), before + 5);
}

#[test]
fn physique_cap_herbal_bath_and_refine_talent_apply_before_clamping() {
    let mut m = economy_match(258);
    for (card, gain) in [(10_000_058, 4), (10_010_058, 8), (10_020_058, 16)] {
        for with_258 in [false, true] {
            let s = &mut m.seats[0];
            s.perms.insert("10024".into(), 50);
            s.perms.insert("10023".into(), 50);
            s.physique_noheal = 50;
            s.talents = if with_258 { vec![258] } else { vec![] };
            s.hand = vec![card];
            m.step(0, GlobalAction::RefineProduct { hand_index: 0 }).unwrap();
            let expected = 50 + gain + i64::from(with_258);
            let s = &m.seats[0];
            assert_eq!((s.perms["10024"], s.perms["10023"]), (expected, expected));
        }
    }
    for (card, cap) in [(10_000_004, 51), (51, 50)] {
        let s = &mut m.seats[0];
        s.perms.insert("10024".into(), 50);
        s.perms.insert("10023".into(), 50);
        s.physique_noheal = 50;
        s.hand = vec![card];
        m.step(0, GlobalAction::Refine { hand_index: 0 }).unwrap();
        assert_eq!((m.seats[0].perms["10024"], m.seats[0].perms["10023"]), (cap, cap));
    }
}

#[test]
fn physique_cap_7102_selection_grants_once() {
    let mut cfg = config(7102);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(4_000_001, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    let s = &mut m.seats[0];
    s.perms.insert("10024".into(), 50);
    s.perms.insert("10023".into(), 50);
    s.physique_noheal = 50;
    s.xian_mo.strategies = vec![crate::xian_mo::XianMoSelection { id: i64::from(m.round), pendings: vec![7102], selected: 0 }];
    m.step_select_xian_mo(0, 0).unwrap();
    assert!(m.step_select_xian_mo(0, 0).is_err());
    assert_eq!((m.seats[0].perms["10024"], m.seats[0].perms["10023"]), (54, 54));
}

#[test]
fn physique_cap_plus_five_allows_round_ten_huashen_by_physique() {
    let mut cfg = config(4000004);
    cfg.season_mechanism = 10;
    cfg.roster[0] = ProfileId::new(4_000_004, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    for (level, talent, cap) in [(2, 10176, 52), (3, 20176, 55)] {
        let s = &mut m.seats[0];
        s.level = level;
        s.exp = 40;
        s.perms.entry("10024".into()).and_modify(|n| *n = (*n).max(50)).or_insert(50);
        s.talent_candidates = vec![talent];
        m.phase = GamePhase::TalentSelect;
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].effective_physique_cap(), cap);
    }
    m.round = 10;
    let s = &mut m.seats[0];
    assert_eq!(s.level, 4);
    s.exp = 36;
    s.physique_noheal = 50;
    s.perms.insert("10023".into(), 50);
    let available = |m: &MatchState| {
        let s = &m.seats[0];
        crate::xian_mo::xianmo_breakthrough_available_with_physique(
            m.xianmo.as_deref(), &s.xian_mo, s.level, s.exp, &m.levels, m.round, s.effective_physique(),
        )
    };
    assert!(!available(&m));
    assert_eq!(m.seats[0].add_clamped_physique(5), 5);
    assert!(available(&m));
}
