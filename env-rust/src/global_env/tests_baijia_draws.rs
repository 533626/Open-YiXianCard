fn baijia_draw_match(sect: i64) -> MatchState {
    let mut cfg = config(481);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    cfg.roster[0] = ProfileId::new(sect * 1_000_000 + 1, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    m.seats[0].hand.clear();
    m.seats[0].talents.clear();
    m
}

#[test]
fn common_talent_selection_respects_printed_realm_and_life_gain() {
    let base = baijia_draw_match(1);
    for (talent, realm, count) in [
        (10_004, 3, 2), (10_005, 3, 2), (20_004, 4, 2),
        (20_005, 4, 2), (30_004, 5, 3), (30_005, 5, 3),
    ] {
        let job = talent % 10_000 == 5;
        let mut m = base.clone();
        m.phase = GamePhase::TalentSelect;
        m.seats[0].career_id = Some(1);
        m.seats[0].level = realm - 1;
        m.seats[0].talent_candidates = vec![talent];
        m.seats[0].exp = 60;
        let (low, high) = if job { (2_000_001, 2_000_006) } else { (1_000_001, 1_000_016) };
        let mut entries = vec![];
        for (card_id, min_realm) in [(low, 1), (high, 2)] {
            entries.push(crate::card_pool::PoolEntry {
                card_id, min_realm, name: card_id.to_string(), sect: (!job).then_some(1),
                career: job.then_some(1), owner: None,
                remaining: if min_realm == 1 { 20 } else if realm == 3 { 0 } else { count },
            });
        }
        m.pools[0] = Some(crate::card_pool::CardPool::from_entries(entries, 1));
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        let expected = if realm == 3 { low } else { high };
        assert_eq!(m.seats[0].hand, vec![expected; count as usize], "talent {talent}");
        if realm >= 4 {
            assert_eq!(m.pools[0].as_ref().unwrap().entries[0].remaining, 20);
        }
    }
    for (talent, level, gain) in [(10_069, 2, 0), (20_069, 3, 6), (30_069, 4, 0)] {
        let mut m = base.clone();
        m.phase = GamePhase::TalentSelect;
        let seat = &mut m.seats[0];
        seat.level = level;
        seat.talent_candidates = vec![talent];
        seat.life = 40;
        seat.exp = 60;
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        assert_eq!(m.seats[0].life, 40 + gain, "talent {talent}");
    }
}

#[test]
fn baijia_character_talents_draw_the_qualified_cards_on_selection() {
    for (id, sect, name, min, count) in [
        (14, 1, "云剑", 1, 1),
        (15, 1, "云剑", 3, 1),
        (62, 2, "星弈", 3, 1),
        (64, 1, "", 1, 1),
        (137, 3, "火灵", 1, 1),
        (202, 3, "", 1, 1),
        (247, 1, "灵剑", 1, 1),
        (258, 4, "", 1, 2),
    ] {
        let mut m = baijia_draw_match(sect);
        m.phase = GamePhase::TalentSelect;
        m.seats[0].level = 3;
        m.seats[0].talent_candidates = vec![id];
        m.seats[0].exp = 40;
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
            .unwrap();
        let s = &m.seats[0];
        assert_eq!(s.hand.len(), count, "talent {id}: {:?}", s.hand);
        if id == 62 {
            assert_eq!(s.exp, 39);
        }
        for &card in &s.hand {
            let c = m.cards.as_ref().unwrap().get(card).unwrap();
            assert!((min..=4).contains(&c.realm), "talent {id}, card {card}");
            match id {
                64 => {
                    assert_eq!(c.sect, Some(sect));
                    assert!(yixian_engine::replay::original_card_has_hp_gain(card));
                }
                202 => assert!(c.desc.contains("[激活]")),
                258 => assert!(c.physique > 0.0),
                _ => assert!(c.name.contains(name), "talent {id}, card {card}"),
            }
        }
    }
}

#[test]
fn baijia_natural_voucher_uses_only_the_career_slot() {
    let base = baijia_draw_match(1);
    let deal = |season, round, level, roll, career, count| {
        let mut m = base.clone();
        m.config.season_mechanism = season;
        m.config.seed = (0..10_000)
            .find(|&seed| stream_seed(seed, 0, round, "natural-voucher") % 100 == roll)
            .unwrap();
        m.round = round - 1;
        m.phase = GamePhase::RoundSettle;
        m.seats[0].career_id = career;
        m.seats[0].level = level;
        m.seats[0].hand = vec![1_000_001; count];
        let pool = m.pools[0].as_ref().unwrap();
        let before = pool.remaining_total();
        m.settle_round().unwrap();
        let after = m.pools[0].as_ref().unwrap().remaining_total();
        (m.seats[0].hand.clone(), before - after)
    };
    for (round, level, roll) in [(3, 1, 1), (6, 3, 0), (12, 5, 0)] {
        let (hand, used) = deal(10, round, level, roll, Some(1), 0);
        assert_eq!(hand.len(), if round == 12 { 4 } else { 3 });
        let vouchers = base.cards.as_ref().unwrap().exact_chance_voucher_ids(level);
        assert!(vouchers.contains(&hand[2]), "{hand:?}");
        assert_eq!(used, hand.len() as i64 - 1);
    }
    for (season, round, level, roll) in [(10, 2, 1, 0), (0, 3, 1, 0), (10, 3, 1, 2), (10, 6, 5, 1)] {
        let (hand, used) = deal(season, round, level, roll, Some(1), 0);
        assert_eq!((hand.len(), used), (3, 3));
        assert_eq!(base.cards.as_ref().unwrap().get(hand[2]).unwrap().career, Some(1));
    }
    let (hand, used) = deal(10, 3, 1, 0, None, 0);
    assert_eq!((hand.len(), used), (2, 2));
    assert_eq!(deal(10, 3, 1, 0, Some(1), 13), (vec![1_000_001; 13], 0));
}

#[test]
fn baijia_late_and_bonus_slots_can_draw_from_the_career_pile() {
    for (round, talent, lamp, expected) in [(2, 48, 0, 4), (11, 0, 0, 4), (11, 48, 1, 6)] {
        let mut m = baijia_draw_match(1);
        m.round = round;
        m.phase = GamePhase::RoundSettle;
        let s = &mut m.seats[0];
        if talent > 0 {
            s.talents.push(talent);
        }
        s.extra_draw_per_round = lamp;
        s.career_id = Some(1);
        let a = 1_000_001;
        let b = 5_000_001;
        let entries = [(a, Some(1), None, 2), (b, None, Some(1), 8)]
            .into_iter()
            .map(
                |(card_id, sect, career, remaining)| crate::card_pool::PoolEntry {
                    card_id,
                    sect,
                    career,
                    name: card_id.to_string(),
                    owner: None,
                    min_realm: 1,
                    remaining,
                },
            )
            .collect();
        m.pools[0] = Some(crate::card_pool::CardPool::from_entries(entries, 1));
        m.settle_round().unwrap();
        let hand = &m.seats[0].hand;
        assert_eq!(hand.len(), expected);
        assert_eq!(&hand[..2], &[a, a]);
        assert!(hand[2..].iter().all(|&id| id == b), "{hand:?}");
    }
}

#[test]
fn baijia_opening_and_breakthrough_rules_use_character_logic() {
    use yixian_engine::PlayerSide;
    let mut cfg = config(109);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    for (i, id) in [
        2_000_005, 3_000_002, 1_000_006, 1_000_001, 1_000_005, 4_000_005,
    ]
    .into_iter()
    .enumerate()
    {
        cfg.roster[i] = ProfileId::new(id, 1).unwrap();
    }
    let mut m = attached_economy_match(cfg);
    for (seat, id) in [(0, 22), (4, 19), (5, 219)] {
        assert_eq!(m.seats[seat].hand.len(), 6);
        assert_eq!(m.seats[seat].hand.iter().filter(|&&c| c == id).count(), 1);
    }
    assert!(m.seats[3].first_replace_free);
    let element = m.seats[1].innate_element.clone().unwrap();
    let learned = m.seats[2].xian_mo.wujian_learned.clone();
    assert_eq!(learned.len(), 3);
    m.seats[2].talents.push(192);
    let pair = m
        .build_battle_fixture(1, 2, PlayerSide::P1)
        .unwrap()
        .players;
    assert_eq!(
        pair.p1.talents,
        crate::talents::battle_talents(&[109], Some(&element))
    );
    assert_ne!(pair.p1.talents, vec![109]);
    assert_eq!(pair.p2.talent_card_params["189"], learned);
    m.seats[2].xian_mo.wujian_learned.push(1_000_001); // Prior lesson from another source.
    for (i, id) in [(0, 1), (1, 111), (2, 190)] {
        m.phase = GamePhase::TalentSelect;
        m.seats[i].talent_candidates = vec![id];
        m.step(i, GlobalAction::SelectTalent { choice_index: 0 })
            .unwrap();
    }
    assert!(m.seats[0].hand.contains(&10_022));
    let formation = crate::xian_mo::innate_lingzhen_card(&element).unwrap() + 10_000;
    assert!(m.seats[1].hand.contains(&formation));
    let choices = m.seats[2]
        .xian_mo
        .pending_card_pick
        .as_ref()
        .unwrap()
        .candidates
        .clone();
    assert_eq!(choices.len(), 2);
    assert!(choices.iter().all(|c| !learned.contains(c)));
    m.phase = GamePhase::Arrange;
    m.step(2, GlobalAction::PickXianMoCard { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[2].xian_mo.wujian_learned.last(), Some(&choices[0]));
    assert_eq!(m.seats[2].hand.len(), 5);
    assert_eq!(m.seats[2].daoyun_owed, [choices[0]]);
    for level in 3..=5 {
        m.phase = GamePhase::TalentSelect;
        m.seats[2].talent_candidates = vec![if level == 3 {
            1
        } else if level == 4 {
            10001
        } else {
            20001
        }];
        m.step(2, GlobalAction::SelectTalent { choice_index: 0 })
            .unwrap();
        assert!(m.seats[2].hand.contains(&learned[level - 3]));
    }
    assert_eq!(
        m.seats[2].hand.iter().filter(|&&c| c == choices[0]).count(),
        1
    );
}

#[test]
fn baijia_unifies_hand_cap_breakthrough_perms_151_19_and_189_pool() {
    let mut cfg = config(15119);
    cfg.season_mechanism = XIAN_MO_SEASON_MECHANISM;
    cfg.roster[0] = ProfileId::new(1_000_006, 1).unwrap();
    let mut m = attached_economy_match(cfg);
    // 10044 hand cap bonus applies in Baijia.
    let base_cap = m.effective_hand_cap_for_seat(0);
    m.seats[0].perms.insert(HAND_CAP_BONUS.into(), 2);
    assert_eq!(m.effective_hand_cap_for_seat(0), base_cap + 2);
    // 10052 / LESS_EXP / LESS_PHYSIQUE apply in Baijia breakthrough_shortfall.
    let need = crate::levels::need_exp_for(2, &m.levels).unwrap();
    let s = &mut m.seats[0];
    s.exp = need - 3;
    s.physique_noheal = need - 2;
    s.perms.insert(LESS_EXP.into(), 1);
    s.perms.insert(LIN_ZHEN_DUN_WU.into(), 1);
    assert_eq!(m.breakthrough_shortfall(&m.seats[0], m.round), Some(1));
    m.seats[0].perms.insert(LESS_PHYSIQUE.into(), 1);
    assert_eq!(m.breakthrough_shortfall(&m.seats[0], m.round), Some(0));
    // 151 accumulates remainders across losses and 19 combat grants survive settlement.
    m.seats[0].talents = vec![19, 151];
    m.seats[0].blood_loss_counter = 0;
    m.seats[0].loss_chance_counter = 0;
    m.seats[0].chance = 0;
    let step = m.talents.as_ref().unwrap().get(151).unwrap().other_params[0];
    let blood = m.talents.as_ref().unwrap().get(19).unwrap().other_params[0];
    m.apply_life_damage(0, step - 1).unwrap();
    assert_eq!(m.seats[0].chance, 0);
    m.apply_life_damage(0, step + 2).unwrap();
    assert_eq!(m.seats[0].chance, 2);
    assert_eq!(m.seats[0].loss_chance_counter, 1);
    m.seats[0].hand = vec![1_000_001; 12];
    m.seats[0].battle_field_grants = 0;
    m.apply_exact_battle_loss(0, 100 - blood, blood, None, false).unwrap();
    assert_eq!(m.seats[0].battle_field_grants, 1);
    // Selecting 189 in Baijia populates wujian_learned from the player's sect pool.
    m.seats[0].xian_mo.wujian_learned.clear();
    m.seats[0].wujian_cards = [0; 3];
    m.phase = GamePhase::TalentSelect;
    m.seats[0].talent_candidates = vec![189];
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    let pool = m.pools[0].as_ref().unwrap();
    assert!(!m.seats[0].xian_mo.wujian_learned.is_empty());
    assert!(m.seats[0].xian_mo.wujian_learned.iter().all(|id| {
        pool.entries.iter().any(|e| e.card_id == *id && e.sect == Some(1))
    }));
}
