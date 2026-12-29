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
