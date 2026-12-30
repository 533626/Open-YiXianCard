#[test]
fn misc_s10_23049_stacks_with_jiang_ximings_48_from_the_next_deal() {
    let mut m = audit_s10(9491, Some(2_000_004));
    assert!(m.seats[0].talents.contains(&48));
    assert_eq!(m.seats[0].hand.len(), 6);
    let initial = m.seats[0].exp;
    let mut plain = m.clone();
    let cap = m.effective_hand_cap_for_seat(0);
    m.seats[0].xian_mo.strategies.clear();
    push_xianmo(&mut m, 1, 23049, 0);
    m.step(0, GlobalAction::SelectXianMo { choice_index: 0 })
        .unwrap();
    assert_eq!(m.effective_hand_cap_for_seat(0), cap + 10);
    m.xianmo_round_start().unwrap();
    assert_eq!((m.seats[0].hand.len(), m.seats[0].exp), (6, initial));
    for state in [&mut m, &mut plain] {
        state.phase = GamePhase::RoundSettle;
        state.settle_round().unwrap();
        state.xianmo_round_start().unwrap();
    }
    assert_eq!(
        (plain.seats[0].hand.len(), plain.seats[0].exp),
        (9, initial + 1)
    );
    assert_eq!((m.seats[0].hand.len(), m.seats[0].exp), (10, initial));
    assert_eq!(m.seats[0].xian_mo.temp_datas[&23049], 0);
}

#[test]
fn misc_s10_7045_selected_on_due_round_opens_only_once_and_recovers_old_state() {
    let mut m = audit_s10(9492, Some(3_000_001));
    m.round = 13;
    m.seats[0].xian_mo.strategies.clear();
    push_xianmo(&mut m, 13, 7045, 0);
    let exp = m.seats[0].exp;
    m.step(0, GlobalAction::SelectXianMo { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].xian_mo.temp_datas[&7045], 1);
    assert!(!m.seats[0].xian_mo.counters.contains_key(&7045));
    m.step(0, GlobalAction::PickXianMoCard { choice_index: 4 })
        .unwrap();
    assert_eq!(m.seats[0].hand.last(), Some(&377));
    m.xianmo_round_start().unwrap();
    assert!(m.seats[0].xian_mo.pending_card_pick.is_none());
    m.round = 14;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].xian_mo.counters[&7045], 0);
    m.seats[0].xian_mo.counters.insert(7045, 1);
    m.seats[0].xian_mo.temp_datas.insert(7045, 0);
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].xian_mo.counters[&7045], 0);
    assert_eq!(m.seats[0].xian_mo.temp_datas[&7045], 1);
    assert!(m.seats[0].xian_mo.pending_card_pick.is_none());
    assert_eq!(m.seats[0].exp, exp - 1);
}

#[test]
fn misc_s10_23053_awards_each_innate_two_star_formation_once() {
    let template = audit_s10(9493, Some(3_000_002));
    for (element, card) in [
        ("wood", 7_010_036),
        ("fire", 7_010_031),
        ("earth", 7_010_023),
        ("metal", 7_010_016),
        ("water", 7_010_029),
    ] {
        let mut m = template.clone();
        hold_xianmo(&mut m, 0, 23053);
        m.seats[0].innate_element = Some(element.into());
        m.seats[0].hand.clear();
        m.round = 5;
        m.xianmo_round_start().unwrap();
        assert!(m.seats[0].hand.is_empty());
        let exp = m.seats[0].exp;
        m.round = 6;
        m.xianmo_round_start().unwrap();
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[0].hand, [card]);
        assert_eq!(m.seats[0].exp, exp - 1);
        assert_eq!(m.seats[0].xian_mo.counters[&23053], 1);
        assert_eq!(m.seats[0].xian_mo.temp_datas[&23053], 0);
    }
}

#[test]
fn misc_s10_30021_debits_at_battle_entry_and_never_records_round_in_temp() {
    let mut m = audit_s10(9494, Some(1_000_001));
    hold_xianmo(&mut m, 0, 30021);
    m.seats[0].chance = 2;
    for (round, start, after) in [(2, 2, 1), (3, 3, 3), (4, 3, 2)] {
        m.phase = GamePhase::Arrange;
        m.round = round;
        m.xianmo_round_start().unwrap();
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[0].chance, start);
        assert_eq!(m.advance_phase().unwrap(), GamePhase::Battle);
        m.record_30021_battle_entry();
        assert_eq!(m.seats[0].chance, after);
        assert_eq!(m.seats[0].xian_mo.temp_datas[&30021], 0);
        assert_eq!(m.seats[0].xian_mo.counters[&30021], 0);
    }
    m.round = 6;
    m.seats[0].chance = 0;
    m.record_30021_battle_entry();
    assert_eq!(m.seats[0].chance, 0);
}

#[test]
fn misc_s10_8006_can_leave_the_board_and_upgrades_only_the_tracked_pet() {
    let mut m = audit_s10(9495, Some(2_000_001));
    hold_xianmo(&mut m, 0, 8006);
    m.seats[0].xian_mo.pet8006_base = 432;
    m.seats[0].hand = vec![432];
    m.round = 8;
    m.xianmo_round_start().unwrap();
    let pet = m.seats[0].hand[0];
    assert_ne!(pet, 432);
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].hand, [pet]);
    assert!(!m.seats[0].xian_mo.counters.contains_key(&8006));
    m.round = 9;
    let mut gone = m.clone();
    gone.seats[0].hand.clear();
    gone.xianmo_round_start().unwrap();
    assert_eq!(gone.seats[0].xian_mo.counters[&8006], 1);
    assert!(gone.seats[0].hand.is_empty());
    m.seats[0].grid[0] = m.seats[0].hand.pop().unwrap();
    m.xianmo_round_start().unwrap();
    let card = m.seats[0].grid[0];
    assert_eq!(card, m.seats[0].xian_mo.pet8006_base + 10_000);
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].grid[0], card);
    assert_eq!(m.seats[0].xian_mo.counters[&8006], 1);
    assert_eq!(m.seats[0].xian_mo.temp_datas[&8006], 0);
}

#[test]
fn misc_s10_23043_temp_reflects_only_the_latest_qualified_victory() {
    let mut m = audit_s10(9496, Some(1_000_005));
    hold_xianmo(&mut m, 0, 23043);
    m.seats[0].talents = vec![92];
    m.seats[0].sword_forging_attack = 18;
    for (round, won, temp, bonus) in [(2, true, 0, 0), (3, true, 1, 1), (4, false, 0, 1)] {
        m.round = round;
        m.record_sword_forging_after_battle(0, won);
        assert_eq!(m.seats[0].xian_mo.temp_datas[&23043], temp);
        m.settle_sword_forging(0);
        assert_eq!(m.seats[0].perms.get("20088").copied().unwrap_or(0), bonus);
    }
    assert_eq!(m.seats[0].sword_forging_attack, 21);
    assert_eq!(m.seats[0].xian_mo.counters[&23043], 0);
}

#[test]
fn misc_s10_study_replay_ai_contributes_but_does_not_receive_grants() {
    let mut m = audit_s10(19007, None);
    m.round = 7;
    for (seat, id) in [19001, 19001, 19002, 19002, 19002, 19003, 19004, 19002]
        .into_iter()
        .enumerate()
    {
        hold_xianmo(&mut m, seat, id);
        m.seats[seat].xian_mo.strategies[0].id = if seat == 7 { 3 } else { 6 };
        m.seats[seat].replay_ai = matches!(seat, 1 | 5);
    }
    let stock = |s: &SeatState| (s.life, s.chance, s.extra_max_hp, s.exp, s.hand.len());
    let before: Vec<_> = m.seats.iter().map(stock).collect();
    m.fire_1900_grants().unwrap();
    m.fire_1900_grants().unwrap();
    for (seat, s) in m.seats.iter().enumerate() {
        let (life, chance, hp, exp, count) = before[seat];
        if s.replay_ai {
            assert_eq!(stock(s), before[seat]);
        } else {
            assert_eq!(stock(s), (life + 4, chance + 3, hp + 1, exp - 1, count + 1));
            assert_eq!(s.hand.last(), Some(&5_020_003));
        }
    }
}

#[test]
fn misc_s10_1900_series_mixes_fresh_contributors_with_older_recipients() {
    let mut m = audit_s10(9497, Some(1_000_001));
    m.round = 6;
    for (seat, id) in [19001, 19001, 19002, 19003, 19004, 19004, 19001, 19003]
        .into_iter()
        .enumerate()
    {
        hold_xianmo(&mut m, seat, id);
        m.seats[seat].xian_mo.strategies[0].id = if seat == 7 { 3 } else { 5 };
    }
    m.seats[5].eliminated = true;
    m.seats[6].life = 0;
    let stock = |s: &SeatState| (s.life, s.chance, s.extra_max_hp, s.exp, s.hand.len());
    let before: Vec<_> = m.seats.iter().map(stock).collect();
    m.fire_1900_grants().unwrap();
    m.fire_1900_grants().unwrap();
    for (seat, s) in m.seats.iter().enumerate() {
        let (life, chance, hp, exp, count) = before[seat];
        if matches!(seat, 5 | 6) {
            assert_eq!(stock(s), before[seat]);
        } else {
            assert_eq!(stock(s), (life + 4, chance + 1, hp + 1, exp - 1, count + 1));
            assert_eq!(s.hand.last(), Some(&5_020_003));
        }
    }
}

#[test]
fn misc_s10_28001_and_28002_reach_combat_before_their_round_13_reward() {
    let template = audit_s10(9498, Some(1_000_001));
    for (id, gain) in [(28001, 20), (28002, 30)] {
        let mut m = template.clone();
        hold_xianmo(&mut m, 0, id);
        audit_unlock(&mut m, 1, None, 5);
        assert!(crate::xian_mo::BATTLE_IMPLEMENTED_UNFLAGGED.contains(&id));
        let fx = m
            .build_battle_fixture(0, 1, yixian_engine::PlayerSide::P1)
            .unwrap();
        assert!(fx.players.p1.xian_mo_strategies.contains(&id));
        m.round = 12;
        m.xianmo_round_start().unwrap();
        let hp = m.seats[0].extra_max_hp;
        assert!(!m.seats[0].xian_mo.counters.contains_key(&id));
        m.round = 13;
        m.xianmo_round_start().unwrap();
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[0].extra_max_hp, hp + gain);
        assert_eq!(m.seats[0].xian_mo.counters[&id], 1);
        assert_eq!(m.seats[0].xian_mo.temp_datas[&id], 0);
        if id == 28001 {
            assert_eq!(m.seats[0].hand.last(), Some(&99_000_210));
        } else {
            let pick = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap();
            assert!(pick.remove_from_pool);
            let card = pick.candidates[0];
            let n = audit_pool_copies(&m, card);
            m.step(0, GlobalAction::PickXianMoCard { choice_index: 0 })
                .unwrap();
            assert_eq!(audit_pool_copies(&m, card), n - 1);
        }
    }
}

#[test]
fn misc_s10_30027_only_offers_the_next_sect_realm_on_pick_and_breakthrough() {
    let mut m = audit_s10(9499, Some(1_000_001));
    m.seats[0].xian_mo.strategies.clear();
    push_xianmo(&mut m, 1, 30027, 0);
    let exp = m.seats[0].exp;
    m.step(0, GlobalAction::SelectXianMo { choice_index: 0 })
        .unwrap();
    assert_eq!(m.seats[0].exp, exp - 1);
    for level in 1..=4 {
        let pick = m.seats[0].xian_mo.pending_card_pick.as_ref().unwrap();
        assert_eq!(pick.strategy_id, 30027);
        assert_eq!(pick.candidates.len(), 3);
        assert!(pick.candidates.iter().all(|&id| m
            .cards
            .as_ref()
            .unwrap()
            .get(id)
            .is_some_and(|info| info.sect == Some(1) && info.realm == level + 1)));
        let card = pick.candidates[1];
        let before = audit_pool_copies(&m, card);
        m.phase = GamePhase::Arrange;
        m.step(0, GlobalAction::PickXianMoCard { choice_index: 1 })
            .unwrap();
        assert_eq!(m.seats[0].hand.last(), Some(&card));
        assert_eq!(audit_pool_copies(&m, card), before);
        m.phase = GamePhase::TalentSelect;
        m.seats[0].talent_candidates = vec![71];
        m.step(0, GlobalAction::SelectTalent { choice_index: 0 })
            .unwrap();
    }
    assert_eq!(m.seats[0].level, 5);
    assert!(m.seats[0].xian_mo.pending_card_pick.is_none());
    assert_eq!(m.seats[0].exp, exp - 4);
}

#[test]
fn misc_s10_7086_checks_capacity_at_round_start_and_7137_deletes_the_family() {
    let mut m = audit_s10(9500, Some(3_000_006));
    hold_xianmo(&mut m, 0, 7086);
    m.seats[0].talents = vec![199];
    m.seats[0].bottle_cards = [7_000_001, 7_000_002, 7_010_003];
    m.round = 9;
    m.xianmo_round_start().unwrap();
    m.seats[0].bottle_cards[0] = 0;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].bottle_cards[0], 0);
    m.round = 10;
    m.xianmo_round_start().unwrap();
    let card = m.seats[0].bottle_cards[0];
    assert!(crate::cards::is_lingzhi_growing(
        m.cards.as_ref().unwrap(),
        card
    ));
    assert_eq!(crate::cards::card_star(card), 1);
    hold_xianmo(&mut m, 0, 7137);
    assert!(audit_pool_copies(&m, 7_000_003) > 0);
    m.round = 11;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].bottle_cards, [card, 7_000_002, 0]);
    assert_eq!(audit_pool_copies(&m, 7_000_003), 0);
}

#[test]
fn active_stock_seals_share_all_five_transfer_families_and_preserve_the_jar_face() {
    let mut template = audit_s10(9530, Some(2_000_004));
    template.phase = GamePhase::Arrange;
    template.round = 11;
    template.seats[0].career_id = Some(7);
    audit_unlock(&mut template, 2, Some(7), 5);
    let unrelated = 11_000_001;
    let other_stock = audit_pool_copies(&template, unrelated);
    assert!(other_stock > 0);
    for reverse in [11_000_004, 11_000_008, 11_000_012, 11_000_020, 11_000_026] {
        let face = reverse + 10_000;
        let cards = template.cards.as_deref().unwrap();
        let front = crate::cards::pool_key(cards, face, 10);
        assert_eq!(front, reverse - 1);
        assert!(audit_pool_copies(&template, front) > 0);
        assert_eq!(audit_pool_copies(&template, reverse), 0);
        for id in [24009, 25009, 26005] {
            let mut m = template.clone();
            hold_xianmo(&mut m, 0, id);
            m.seats[0].hand = vec![unrelated, face];
            if id == 25009 {
                // A prior copy effect can put the second face into the same pile.
                m.pools[0].as_mut().unwrap().add_copies(reverse, 2, Some(cards)).unwrap();
                assert_eq!(audit_pool_copies(&m, reverse), 2);
            }
            m.step(0, GlobalAction::UseXianMo { strategy_id: id }).unwrap();
            assert_eq!(audit_pool_copies(&m, front), 0, "{id}: {face}");
            assert_eq!(audit_pool_copies(&m, reverse), 0);
            assert_eq!(audit_pool_copies(&m, unrelated), other_stock);
            if id != 26005 {
                assert_eq!(m.seats[0].hand, [unrelated, face]);
                continue;
            }
            assert_eq!(m.seats[0].hand, [unrelated]);
            assert_eq!(m.seats[0].xian_mo.temp_datas[&id], face);
            m.round += 1;
            m.xianmo_round_start().unwrap();
            assert_eq!(m.seats[0].hand, [unrelated]);
            m.round += 1;
            m.xianmo_round_start().unwrap();
            assert_eq!(m.seats[0].hand, [unrelated, face + 10_000]);
            assert_eq!(m.seats[0].xian_mo.temp_datas[&id], 0);
        }
    }
}

#[test]
fn active_stock_bottle_7137_clears_only_slot_three_family_starting_round_ten() {
    let mut m = audit_s10(9531, Some(3_000_006));
    m.seats[0].career_id = Some(7);
    audit_unlock(&mut m, 3, Some(7), 3);
    hold_xianmo(&mut m, 0, 7137);
    m.seats[0].talents = vec![199];
    m.seats[0].bottle_cards = [11_000_001, 11_000_004, 11_010_008];
    let saved = audit_pool_copies(&m, 11_000_003);
    m.round = 9;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].bottle_cards[2], 11_010_008);
    assert!(audit_pool_copies(&m, 11_000_007) > 0);
    m.round = 10;
    m.xianmo_round_start().unwrap();
    assert_eq!(m.seats[0].bottle_cards, [11_000_001, 11_000_004, 0]);
    assert_eq!(audit_pool_copies(&m, 11_000_007), 0);
    assert_eq!(audit_pool_copies(&m, 11_000_003), saved);
}

#[test]
fn active_stock_24012_distinguishes_capped_jindan_from_no_jindan() {
    let mut m = audit_s10(9532, Some(2_000_004));
    m.phase = GamePhase::Arrange;
    m.round = 7;
    m.seats[0].career_id = Some(1);
    audit_unlock(&mut m, 2, Some(1), 3);
    hold_xianmo(&mut m, 0, 24012);
    m.seats[0].exp = 30;
    m.seats[0].grid.fill(0);
    let capped = 4_020_032;
    let table = m.cards.clone().unwrap();
    assert_eq!(table.realm(capped), 3);
    assert!(table.get(capped).unwrap().no_upgrade);
    for from_hand in [false, true] {
        let mut s = m.clone();
        s.seats[0].hand = vec![if from_hand { capped } else { 4_000_001 }];
        if !from_hand {
            s.seats[0].grid[0] = capped;
        }
        let before = s.seats[0].clone();
        let pool = s.pools[0].as_ref().unwrap().remaining_for_seat(2, Some(1));
        let action = GlobalAction::UseXianMo { strategy_id: 24012 };
        assert!(matches!(s.step(0, action), Err(GlobalError::IllegalAction(_))));
        assert_eq!(s.seats[0].exp, before.exp);
        assert_eq!(s.seats[0].hand, before.hand);
        assert_eq!(s.seats[0].grid, before.grid);
        assert_eq!(s.seats[0].xian_mo.counters, before.xian_mo.counters);
        assert_eq!(s.pools[0].as_ref().unwrap().remaining_for_seat(2, Some(1)), pool);
    }
    for ticket in [true, false] {
        let mut s = m.clone();
        s.seats[0].exp = if ticket { 21 } else { 22 };
        s.seats[0].hand.clear();
        if ticket {
            s.seats[0].hand.push(99_020_001);
        } else {
            s.seats[0].grid[0] = 4_020_072;
        }
        let before = s.seats[0].clone();
        s.step(0, GlobalAction::UseXianMo { strategy_id: 24012 }).unwrap();
        let seat = &s.seats[0];
        assert_eq!(seat.exp, before.exp - 3);
        assert_eq!(seat.grid, before.grid);
        assert!(seat.hand.starts_with(&before.hand));
        let draws = &seat.hand[before.hand.len()..];
        assert_eq!(draws.len(), 3);
        assert!(draws.iter().all(|&c| table.realm(c) == 3));
        assert_eq!(seat.xian_mo.counters[&24012], 1);
    }
    m.seats[0].hand = vec![capped, 4_010_032];
    m.step(0, GlobalAction::UseXianMo { strategy_id: 24012 }).unwrap();
    assert_eq!(m.seats[0].hand, [capped, capped]);
    assert_eq!(m.seats[0].exp, 30);
}

#[test]
fn misc_s10_23075_uses_an_inclusive_life_boundary_once_per_deal() {
    let mut m = audit_s10(9501, Some(1_000_001));
    hold_xianmo(&mut m, 0, 23075);
    let chance = m.seats[0].chance;
    for (round, life, bonus) in [(2, 51, 0), (3, 50, 2), (4, 49, 4)] {
        m.round = round;
        m.seats[0].life = life;
        m.xianmo_round_start().unwrap();
        m.xianmo_round_start().unwrap();
        assert_eq!(m.seats[0].chance, chance + bonus);
    }
}
