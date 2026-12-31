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
                card_id, min_realm, name: card_id.to_string().into(), sect: (!job).then_some(1),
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
fn breakthrough_strategy_draws_before_selected_and_innate_talents() {
    let mut base = baijia_draw_match(2);
    base.phase = GamePhase::TalentSelect;
    base.seats[0].level = 2;
    base.seats[0].talents = vec![37];
    base.seats[0].talent_candidates = vec![10117];
    base.seats[0].exp = 21;
    for (id, count) in [(31049, 1), (37002, 1), (30012, 4)] {
        let mut m = base.clone();
        m.seats[0].xian_mo.strategies = vec![strategy_pick(id)];
        // Same breakthrough with no other draw sources must take the same prefix.
        let mut control = m.clone();
        control.seats[0].talents.clear();
        control.seats[0].talent_candidates = vec![10012];
        control.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        let hand = &m.seats[0].hand;
        let cards = m.cards.as_ref().unwrap();
        assert_eq!(m.seats[0].exp, 21 - count as i64);
        assert_eq!(hand.len(), count + 3);
        assert_eq!(hand[..count], control.seats[0].hand, "strategy {id}");
        for &card in &hand[count..count + 2] {
            assert!(cards.get(card).unwrap().name.contains('雷'));
        }
        assert_eq!(cards.realm(hand[count + 2]), 3);
    }
}

#[test]
fn breakthrough_innate_element_follows_both_copies_of_the_realm_grant() {
    let mut m = baijia_draw_match(3);
    m.phase = GamePhase::TalentSelect;
    let s = &mut m.seats[0];
    s.level = 3;
    s.exp = 36;
    s.talents = vec![109, 110, 10077];
    s.innate_element = Some("metal".into());
    s.talent_candidates = vec![20127];
    s.xian_mo.strategies = vec![strategy_pick(23016)];
    s.xian_mo.temp_arr_datas.insert(23016, vec![7000060]);
    s.daoyun_owed.push(7000066);
    s.xian_mo.daoyun_pending.push(7000066);
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    let s = &m.seats[0];
    assert_eq!(s.exp, 37);
    assert_eq!(s.hand.len(), 3);
    assert_eq!(s.hand[..2], [7000066, 7000066]);
    let card = m.cards.as_ref().unwrap().get(s.hand[2]).unwrap();
    assert!(card.realm >= 3 && card.name.contains("金灵"));
}

#[test]
fn breakthrough_inheritance_separates_matching_path_and_dao_yun_grants() {
    let mut m = baijia_draw_match(3);
    m.phase = GamePhase::TalentSelect;
    let s = &mut m.seats[0];
    s.level = 3;
    s.exp = 36;
    s.talents = vec![109, 110, 111];
    s.innate_element = Some("water".into());
    s.talent_candidates = vec![20073];
    s.xian_mo.strategies = vec![strategy_pick(23015)];
    s.xian_mo.temp_arr_datas.insert(23015, vec![7000007, 7000029]);
    s.daoyun_owed.push(7000030);
    s.xian_mo.daoyun_pending.push(7000030);
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    let s = &m.seats[0];
    let cards = m.cards.as_ref().unwrap();
    assert_eq!(s.exp, 35);
    assert_eq!(s.hand.len(), 5);
    assert_eq!(s.hand[0], 7000030);
    assert!(s.hand[1..3].iter().all(|&c| cards.get(c).unwrap().name.contains("金灵")));
    assert_eq!(s.hand[3], 7000030);
    assert!(cards.get(s.hand[4]).unwrap().name.contains("水灵"));
}

#[test]
fn breakthrough_dao_yun_precedes_innate_body_but_follows_selection() {
    let mut m = baijia_draw_match(2);
    m.phase = GamePhase::TalentSelect;
    let s = &mut m.seats[0];
    s.level = 3;
    s.exp = 36;
    s.talents = vec![37];
    s.talent_candidates = vec![20117];
    s.daoyun_owed.push(4000059);
    s.xian_mo.daoyun_pending.push(4000059);
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    let hand = &m.seats[0].hand;
    let cards = m.cards.as_ref().unwrap();
    assert_eq!(hand.len(), 5);
    assert!(hand[..3].iter().all(|&c| cards.get(c).unwrap().name.contains('雷')));
    assert_eq!(hand[3], 4000059);
    assert_eq!(cards.realm(hand[4]), 4);
}

#[test]
fn breakthrough_dao_yun_precedes_dragon_wing_and_sword_lesson() {
    let base = baijia_draw_match(1);
    for (starter, level, dao, tail) in [(24, 4, 1000042, 2), (189, 3, 1000038, 1), (266, 3, 10000042, 1)] {
        let mut m = if starter == 266 { baijia_draw_match(4) } else { base.clone() };
        m.phase = GamePhase::TalentSelect;
        let s = &mut m.seats[0];
        s.level = level;
        s.exp = 55;
        s.talents = vec![starter];
        s.talent_candidates = vec![(level - 1) * 10000 + 4];
        if starter == 189 {
            s.wujian_cards[1] = 1000035;
        }
        s.daoyun_owed.push(dao);
        s.xian_mo.daoyun_pending.push(dao);
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
        let hand = &m.seats[0].hand;
        assert_eq!(hand.len(), level as usize + tail);
        assert_eq!(hand[level as usize - 1], dao);
        if starter == 189 {
            assert_eq!(hand.last(), Some(&1000035));
        } else if starter == 266 {
            assert_eq!(hand.last(), Some(&381));
            assert_eq!(m.seats[0].exp, 54);
        }
    }
}

#[test]
fn breakthrough_dao_yun_then_original_sword_then_additional_lesson() {
    let mut m = baijia_draw_match(1);
    m.phase = GamePhase::TalentSelect;
    let s = &mut m.seats[0];
    s.level = 3;
    s.exp = 36;
    s.talents = vec![189, 191, 190];
    s.talent_candidates = vec![192];
    s.wujian_cards[1] = 1000035;
    s.daoyun_owed = vec![1000039, 1000035];
    s.xian_mo.wujian_pending.push(1000039);
    s.xian_mo.daoyun_pending.push(1000035);
    m.step(0, GlobalAction::SelectTalent { choice_index: 0 }).unwrap();
    let s = &m.seats[0];
    assert_eq!(s.hand, [1000035, 1000035, 1000039]);
    assert!(s.daoyun_owed.is_empty() && s.xian_mo.wujian_pending.is_empty());
    assert!(s.xian_mo.daoyun_pending.is_empty());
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
                    name: card_id.to_string().into(),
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
