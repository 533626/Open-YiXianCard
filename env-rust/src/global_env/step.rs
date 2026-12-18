use super::*;

fn apply_refine_physique_hooks(
    seat: &mut SeatState,
    cards: &crate::cards::CardTable,
    card: i64,
    talents: Option<&crate::talents::TalentTable>,
    xianmo: Option<&crate::xian_mo::XianMoTables>,
) {
    // CardPanel.OnRefineSucceed tests numeric physique, then applies 23060 before 258.
    if !cards.get(card).is_some_and(|c| c.physique > 0.0) {
        return;
    }
    if seat.xian_mo.held().contains(&23060) {
        let gain = xianmo
            .and_then(|t| t.strategy(23060))
            .and_then(|r| r.other_params.first().copied())
            .unwrap_or(1);
        seat.add_clamped_physique(gain);
    }
    if talents.is_some_and(|t| t.held_has_talent_id(&seat.talents, 258)) {
        seat.apply_physique_gain(1, 1);
    }
}

impl MatchState {
    fn record_sword_effect(&mut self, seat: usize, parent: i64, choice: usize) {
        let s = &mut self.seats[seat];
        if let Some((_, current)) = s.sword_embryo_choices.iter_mut().find(|(t, _)| *t == parent) {
            *current = choice;
            s.xian_mo.sword_repick_armed = false;
            return;
        }
        s.sword_embryo_choices.push((parent, choice));
        if parent != 96 {
            return;
        }
        // TalentDesc_96. The two named paths prefer their own sword family.
        let (Some(Some(pool)), Some(cards)) = (self.pools.get_mut(seat), &self.cards) else {
            return;
        };
        let family = ["狂剑", "云剑", "剑"][choice];
        let eligible = |cid: i64, name: &str| {
            cards.get(cid).is_some_and(|c| c.realm >= 4 && c.name.contains(name))
        };
        for _ in 0..if choice == 2 { 2 } else { 1 } {
            let card = pool.draw_filtered(None, None, 5, |cid| eligible(cid, family))
                .or_else(|| pool.draw_filtered(None, None, 5, |cid| eligible(cid, "剑")));
            if let Some(card) = card {
                s.hand.push(card);
            }
        }
    }

    fn fuse_into_grid(&mut self, seat: usize, slot: usize) {
        let s = &mut self.seats[seat];
        s.grid[slot] += 10_000;
        s.exp += 1;
        self.check_deck_limit(seat);
    }

    // CardPanel.MoveToGrid calls CheckDeckLimit even on ordinary cards.
    // A prior transformation can already have put the board over its cap.
    fn check_deck_limit(&mut self, seat: usize) {
        let Some(cards) = &self.cards else { return };
        let cap = self.limited_deck_cap(seat);
        let s = &mut self.seats[seat];
        let mut count = 0;
        for card in &mut s.grid {
            if *card != 0 && cards.is_limited(*card) {
                count += 1;
                if count > cap {
                    // LocalMoveToHand does not flip transfer cards.
                    s.hand.push(std::mem::take(card));
                }
            }
        }
    }

    pub fn step(&mut self, seat: usize, action: GlobalAction) -> GlobalResult<StepResult> {
        self.require_phase(&action)?;
        if self.seat(seat)?.eliminated {
            return Err(GlobalError::IllegalAction(format!(
                "seat {seat} is eliminated"
            )));
        }
        match action {
            GlobalAction::SelectCareer { career_id } => {
                if career_id <= 0 {
                    return Err(GlobalError::IllegalAction("career_id must be > 0".into()));
                }
                let s = &mut self.seats[seat];
                if s.career_id.is_some() {
                    return Err(GlobalError::IllegalAction("career already selected".into()));
                }
                if self.pools.get(seat).and_then(|p| p.as_ref()).is_none() {
                    return Err(GlobalError::Unmodeled(
                        "career select needs an attached card pool".into(),
                    ));
                }
                s.career_id = Some(career_id);
                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                    pool.add_other_career_huashen(Some(career_id), 0);
                    let level = self.seats[seat].level;
                    if let Some(drawn) = pool.draw(None, Some(career_id), level) {
                        self.seats[seat].hand.push(drawn);
                    }
                }
            }
            GlobalAction::SelectDaoyun { choice_index } => {
                let s = &mut self.seats[seat];
                let Some(&picked) = s.daoyun_candidates.get(choice_index) else {
                    return Err(GlobalError::IllegalAction(
                        "daoyun choice out of range".into(),
                    ));
                };
                if picked == 27 {
                    if self.pools.get(seat).and_then(|p| p.as_ref()).is_none() {
                        return Err(GlobalError::Unmodeled(
                            "daoyun draw needs an attached card pool".into(),
                        ));
                    }
                } else if self.cards.is_none() {
                    return Err(GlobalError::Unmodeled(
                        "daoyun grant needs an attached card table".into(),
                    ));
                }
                let daoyun_4045 = s.xian_mo.daoyun_4045_remaining > 0;
                s.selected_daoyun.push(picked);
                s.dao_yun = picked;
                s.daoyun_candidates.clear();
                let mut granted: Option<i64> = None;
                let mut granted_owed = false;
                if picked == 27 {
                    if let Some(Some(pool)) = self.pools.get_mut(seat) {
                        let sect = self.seats[seat].profile.character_id / 1_000_000;
                        let career = self.seats[seat].career_id;
                        let level = self.seats[seat].level;
                        if let Some(drawn) = pool.draw_any(sect, career, level) {
                            self.seats[seat].hand.push(drawn);
                            granted = Some(drawn);
                        }
                    }
                } else if let Some(table) = &self.cards {
                    if table.realm(picked) > self.seats[seat].level {
                        self.seats[seat].daoyun_owed.push(picked);
                        granted_owed = true;
                    } else {
                        self.seats[seat].hand.push(picked);
                    }
                    granted = Some(picked);
                }
                if daoyun_4045 {
                    self.seats[seat].xian_mo.daoyun_4045_remaining -= 1;
                    self.seats[seat].exp -= 1;
                    if let Some(card) = granted {
                        if granted_owed {
                            self.seats[seat].daoyun_owed.push(card);
                        } else {
                            self.seats[seat].hand.push(card);
                        }
                    }
                }
                if self.round == 15
                    && self.seats[seat].xian_mo.held().contains(&4043)
                    && !self.seats[seat].xian_mo.refresh_daoyun_converted
                {
                    self.seats[seat].chance +=
                        self.seats[seat].xian_mo.refresh_daoyun_remaining;
                    self.seats[seat].xian_mo.refresh_daoyun_remaining = 0;
                    self.seats[seat].xian_mo.refresh_daoyun_converted = true;
                }
            }
            GlobalAction::SelectTalent { choice_index } => {
                if self.upgrades_dream_cards(seat) && self.cards.is_none() {
                    return Err(GlobalError::Unmodeled(
                        "dream breakthrough upgrade needs an attached card table".into(),
                    ));
                }
                if self.held_xianmo_has(seat, "GetManyCardsOnRound") {
                    let Some(tables) = self.xianmo.as_ref() else {
                        return Err(GlobalError::Unmodeled(
                            "breakthrough with GetManyCardsOnRound needs attached xianmo tables"
                                .into(),
                        ));
                    };
                    let Some(cards_table) = self.cards.as_ref() else {
                        return Err(GlobalError::Unmodeled(
                            "xianmo GetManyCardsOnRound grant needs an attached card table"
                                .into(),
                        ));
                    };
                    for id in self.seats[seat].xian_mo.held() {
                        if let Some(row) = tables.strategy(id) {
                            if row.category == "GetManyCardsOnRound" {
                                for &cid in &row.other_params {
                                    if cards_table.get(cid).is_none() {
                                        return Err(GlobalError::Unmodeled(format!(
                                            "xianmo GetMany grant card {cid} unknown"
                                        )));
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(tables) = self.xianmo.clone() {
                    let held = self.seats[seat].xian_mo.held();
                    let talents_held = self.seats[seat].talents.clone();
                    let counters = self.seats[seat].xian_mo.counters.clone();
                    crate::xian_mo::ensure_talent_candidates(
                        &mut self.seats[seat].talent_candidates,
                        &held,
                        &talents_held,
                        &tables,
                        &counters,
                    );
                }
                let offered = self.seats[seat].talent_candidates.clone();
                let xianmo_for_miss = self.xianmo.clone();
                let held_for_miss = self.seats[seat].xian_mo.held();
                let s = &mut self.seats[seat];
                let Some(&picked) = s.talent_candidates.get(choice_index) else {
                    return Err(GlobalError::IllegalAction(
                        "talent choice out of range".into(),
                    ));
                };
                let talent_table = self.talents.as_ref().ok_or_else(|| {
                    GlobalError::Unmodeled("talent select needs an attached talent table".into())
                })?;
                let draw_effect = crate::talents::select_draw_effect(talent_table, picked);
                let mut opportunity_grants = Vec::new();
                if let Some(crate::talents::DrawEffectOnSelect::Opportunity(count, realm)) = draw_effect {
                    let cards = self.cards.as_ref().ok_or_else(|| {
                        GlobalError::Unmodeled("opportunity talent needs the card table".into())
                    })?;
                    let pool = cards.exact_chance_voucher_ids(realm);
                    if pool.is_empty() {
                        return Err(GlobalError::Unmodeled(format!(
                            "opportunity talent {picked} has no vouchers in realm {realm}"
                        )));
                    }
                    let mut rng = crate::offers::OfferRng::new(stream_seed(
                        self.config.seed, seat, self.round, "talent-opportunity",
                    ));
                    for _ in 0..count {
                        opportunity_grants.push(pool[rng.below(pool.len())]);
                    }
                }
                {
                    let new_level = s.level + 1;
                    let needs_fate = self.xianmo.as_ref().map(|tables| {
                        crate::xian_mo::fate_pick_needs_infra(
                            tables,
                            &s.xian_mo,
                            picked,
                            new_level,
                        )
                    }).unwrap_or(false);
                    let needs_23039 = s.xian_mo.held().contains(&23039)
                        && (2..=4).contains(&new_level);
                    if (needs_fate || needs_23039) && self.pools.get(seat).and_then(|p| p.as_ref()).is_none() {
                        return Err(GlobalError::Unmodeled(
                            "xianmo breakthrough draw needs an attached card pool".into(),
                        ));
                    }
                    if (needs_fate || needs_23039) && self.cards.is_none() {
                        return Err(GlobalError::Unmodeled(
                            "xianmo breakthrough draw needs an attached card table".into(),
                        ));
                    }
                }
                // Check the pre-payment threshold even when exp also qualifies.
                if s.talents.contains(&183) && crate::xian_mo::breakthrough_threshold(
                    self.xianmo.as_deref(), &s.xian_mo, s.level, &self.levels,
                ).is_some_and(|need| s.effective_physique() >= need) {
                    s.extra_max_hp += 1;
                }
                s.talents.push(picked);
                s.level += 1;
                if held_for_miss.contains(&27005) {
                    // XianMoStrategyDesc_27005, freeParams[0] in build 27467814.
                    s.sword_forging_attack += 3;
                }
                s.talent_candidates.clear();
                if let Some(tables) = &xianmo_for_miss {
                    for &id in &held_for_miss {
                        let Some(row) = tables.strategy(id) else {
                            continue;
                        };
                        match row.category.as_str() {
                            "MingTuGongMing" => {
                                if !row.other_params.contains(&picked) {
                                    continue;
                                }
                                let used =
                                    s.xian_mo.counters.get(&id).copied().unwrap_or(0);
                                let limit = row.count_param.unwrap_or(0);
                                if used < limit {
                                    s.xian_mo.counters.insert(id, used + 1);
                                }
                            }
                            "FateStrategyMing" => {
                                if !crate::xian_mo::FATE_MODELED_IDS.contains(&id) {
                                    continue;
                                }
                                let Some(&t0) = row.other_params.first() else {
                                    continue;
                                };
                                if offered.contains(&t0) && picked != t0 {
                                    if id == 4006 {
                                        let cost =
                                            row.other_params.get(1).copied().unwrap_or(3);
                                        s.chance = (s.chance - cost).max(0);
                                    } else {
                                        s.chance += row.count_param.unwrap_or(0);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if self.xianmo.is_some() {
                    let tables = self.xianmo.clone().expect("fate tables pre-validated");
                    let new_level = s.level;
                    let sect = s.profile.character_id / 1_000_000;
                    let grid = s.grid.clone();
                    let mut rng = crate::offers::OfferRng::new(stream_seed(
                        self.config.seed,
                        seat,
                        self.round,
                        "fate",
                    ));
                    let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
                    crate::xian_mo::apply_fate_pick_effects(
                        &tables,
                        &mut s.xian_mo,
                        picked,
                        new_level,
                        pool,
                        self.cards.as_deref(),
                        &mut s.hand,
                        &grid,
                        &mut s.exp,
                        sect,
                        &mut rng,
                    )?;
                    let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
                    crate::xian_mo::apply_23039_breakthrough(
                        &tables,
                        &s.xian_mo,
                        new_level,
                        pool,
                        self.cards.as_deref(),
                        &mut s.hand,
                        &mut s.exp,
                        &mut rng,
                    )?;
                }
                if let Some(table) = &self.talents {
                    let raw = crate::talents::immediate_life_delta(table, picked);
                    let life_delta = crate::talents::halve_cost_for_fate_4002(
                        table,
                        s.xian_mo.held().contains(&4002),
                        picked,
                        raw,
                    );
                    if life_delta > 0 {
                        self.seats[seat].life += life_delta;
                    } else if life_delta < 0 {
                        self.pay_life_cost(seat, -life_delta);
                    }
                }
                if let Some(table) = &self.talents {
                    if let Some((count, card_id)) =
                        crate::talents::grant_card_on_select(table, picked)
                    {
                        for _ in 0..count {
                            self.seats[seat].hand.push(card_id);
                        }
                    }
                    if table.held_has_talent_id(&[picked], 42) {
                        if let Some(Some(pool)) = self.pools.get_mut(seat) {
                            pool.exclude_realm = Some(1);
                        }
                    }
                    let element = match picked {
                        10109 => Some("metal"),
                        20109 => Some("water"),
                        30109 => Some("wood"),
                        40109 => Some("fire"),
                        50109 => Some("earth"),
                        109 => Some(
                            ["metal", "wood", "water", "fire", "earth"][(stream_seed(
                                self.config.seed,
                                seat,
                                self.round,
                                "innate",
                            ) % 5)
                                as usize],
                        ),
                        _ => None,
                    };
                    if let Some(element) = element {
                        self.seats[seat].innate_element = Some(element.to_string());
                    }
                    if let Some(info) = table.find_by_talent_id(&[picked], 119) {
                        let cost = info.other_params.first().copied().unwrap_or(0);
                        let count = info.other_params.get(1).copied().unwrap_or(0);
                        self.pay_life_cost(seat, cost);
                        if let Some(ct) = &self.cards {
                            let names = ct.names_by_id();
                            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                for _ in 0..count {
                                    if let Some(drawn) = pool.draw_filtered(None, None, 5, |cid| {
                                        crate::cards::card_star(cid) == 2
                                            && names
                                                .get(&cid)
                                                .map(|n| n.contains('剑'))
                                                .unwrap_or(false)
                                    }) {
                                        self.seats[seat].hand.push(drawn);
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(table) = &self.talents {
                    if table.held_has_talent_id(&[picked], 111) {
                        if let Some(element) = self.seats[seat].innate_element.clone() {
                            let grant = match element.as_str() {
                                "wood" => 7_000_036,
                                "fire" => 7_000_031,
                                "earth" => 7_000_023,
                                "metal" => 7_000_016,
                                "water" => 7_000_029,
                                _ => 0,
                            };
                            if grant != 0 {
                                self.seats[seat].hand.push(grant);
                            }
                        }
                    }
                    if table.held_has_talent_id(&[picked], 144) {
                        let info = table.find_by_talent_id(&[picked], 144).unwrap();
                        let count = info.other_params.first().copied().unwrap_or(1);
                        let min_realm = if info.desc.contains("筑基期以上") {
                            2
                        } else {
                            1
                        };
                        if let Some(ct) = &self.cards {
                            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                let level = self.seats[seat].level;
                                for _ in 0..count {
                                    if let Some(drawn) =
                                        pool.draw_filtered(None, None, level.max(5), |cid| {
                                            ct.get(cid).is_some_and(|c| c.physique > 0.0 && c.realm >= min_realm)
                                        })
                                    {
                                        self.seats[seat].hand.push(drawn);
                                    }
                                }
                            }
                        }
                    }

                    if table.held_has_talent_id(&[picked], 28) {
                        if let Some(info) = table.find_by_talent_id(&[picked], 28) {
                            self.seats[seat].extra_draw_per_round +=
                                info.other_params.get(1).copied().unwrap_or(1);
                        }
                    }
                    if table.held_has_talent_id(&[picked], 189) {
                        if let Some(ct) = &self.cards {
                            let names = ct.names_by_id();
                            let sword_cards: Vec<i64> = names
                                .into_iter()
                                .filter(|(id, name)| {
                                    name.contains('剑') && crate::cards::card_star(*id) == 1
                                })
                                .map(|(id, _)| id)
                                .collect();
                            for target_realm in 3..=5 {
                                let eligible: Vec<i64> = sword_cards
                                    .iter()
                                    .copied()
                                    .filter(|&c| ct.realm(c) == target_realm)
                                    .collect();
                                if !eligible.is_empty() {
                                    let seed = stream_seed(
                                        self.config.seed,
                                        seat,
                                        target_realm as u32,
                                        "wujian",
                                    );
                                    let card = eligible[(seed as usize) % eligible.len()];
                                    self.seats[seat].wujian_cards[(target_realm - 3) as usize] =
                                        card;
                                    self.seats[seat].xian_mo.wujian_learned.push(card);
                                }
                            }
                        }
                    }
                    if table.held_has_talent_id(&[picked], 190) {
                        self.seats[seat].exp += 1;
                        if let Some(ct) = &self.cards {
                            let names = ct.names_by_id();
                            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                if let Some(drawn) = pool.draw_filtered(None, None, 5, |cid| {
                                    ct.realm(cid) >= 3
                                        && names
                                            .get(&cid)
                                            .map(|n| n.contains('剑'))
                                            .unwrap_or(false)
                                }) {
                                    self.seats[seat].hand.push(drawn);
                                }
                            }
                        }
                    }
                    if let Some(draw_fx) = draw_effect {
                        let sect = self.seats[seat].profile.character_id / 1_000_000;
                        let career = self.seats[seat].career_id;
                        let level = self.seats[seat].level;
                        match draw_fx {
                            crate::talents::DrawEffectOnSelect::Any(count) => {
                                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                    for _ in 0..count {
                                        if let Some(c) = pool.draw_any(sect, career, level) {
                                            self.seats[seat].hand.push(c);
                                        }
                                    }
                                }
                            }
                            crate::talents::DrawEffectOnSelect::Sect(count) => {
                                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                    for _ in 0..count {
                                        if let Some(c) = pool.draw(Some(sect), None, level) {
                                            self.seats[seat].hand.push(c);
                                        }
                                    }
                                }
                            }
                            crate::talents::DrawEffectOnSelect::Career(count) => {
                                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                    for _ in 0..count {
                                        if let Some(c) = pool.draw(None, career, level) {
                                            self.seats[seat].hand.push(c);
                                        }
                                    }
                                }
                            }
                            crate::talents::DrawEffectOnSelect::ExactRealm { count, realm } => {
                                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                    for _ in 0..count {
                                        if let Some(c) = pool.draw_filtered(None, None, 5, |cid| {
                                            self.cards
                                                .as_ref()
                                                .map(|ct| ct.realm(cid) == realm)
                                                .unwrap_or(false)
                                        }) {
                                            self.seats[seat].hand.push(c);
                                        }
                                    }
                                }
                            }
                            crate::talents::DrawEffectOnSelect::Opportunity(_, _) => {
                                self.seats[seat].hand.extend(opportunity_grants);
                            }
                            crate::talents::DrawEffectOnSelect::Named {
                                count,
                                fragment,
                                life_cost,
                                min_realm,
                            } => {
                                if life_cost > 0 {
                                    self.pay_life_cost(seat, life_cost);
                                }
                                if let Some(ct) = &self.cards {
                                    let names = ct.names_by_id();
                                    if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                        for _ in 0..count {
                                            if let Some(c) = pool.draw_filtered(
                                                None,
                                                None,
                                                level.max(5),
                                                |cid| {
                                                    names
                                                        .get(&cid)
                                                        .map(|n| n.contains(&fragment))
                                                        .unwrap_or(false)
                                                        && ct.realm(cid) >= min_realm
                                                },
                                            ) {
                                                self.seats[seat].hand.push(c);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(table) = &self.talents {
                    if table.held_has_talent_id(&self.seats[seat].talents.clone(), 194) {
                        if let Some(info) = table.find_by_talent_id(&self.seats[seat].talents, 194)
                        {
                            let n = info.other_params.first().copied().unwrap_or(4);
                            self.seats[seat].exp -= n;
                            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                let sect = self.seats[seat].profile.character_id / 1_000_000;
                                let career = self.seats[seat].career_id;
                                let level = self.seats[seat].level;
                                for _ in 0..n {
                                    if let Some(c) = pool.draw_any(sect, career, level) {
                                        self.seats[seat].hand.push(c);
                                    }
                                }
                            }
                            if self.seats[seat].xian_mo.held().contains(&23051) {
                                self.seats[seat].exp -= 1;
                                let hand = self.seats[seat].hand.clone();
                                let grid = self.seats[seat].grid.clone();
                                self.seats[seat].xian_mo.note_seen(&hand, &grid);
                                let seen = self.seats[seat].xian_mo.seen_base_cards.clone();
                                let prev_realm = self.seats[seat].level - 1;
                                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                    let drawn = pool
                                        .draw_filtered(None, None, 5, |cid| {
                                            self.cards
                                                .as_ref()
                                                .map(|ct| ct.realm(cid) >= prev_realm)
                                                .unwrap_or(false)
                                                && !seen.contains(&crate::cards::base_id(cid))
                                        })
                                        .or_else(|| {
                                            pool.draw_filtered(None, None, 5, |cid| {
                                                self.cards
                                                    .as_ref()
                                                    .map(|ct| ct.realm(cid) >= prev_realm)
                                                    .unwrap_or(false)
                                            })
                                        });
                                    if let Some(c) = drawn {
                                        self.seats[seat].hand.push(c);
                                    }
                                }
                            }
                        }
                    }
                    if table.held_has_talent_id(&self.seats[seat].talents, 136) {
                        let s = &mut self.seats[seat];
                        let seals = [7000068, 7000069, 7000070, 7000071, 7000072];
                        if s.level == 5 && s.xian_mo.pending_card_pick.is_none() {
                            let mut candidates = seals.to_vec();
                            let roll = stream_seed(self.config.seed, seat, self.round, "seal_lv2");
                            let lv2_idx = (roll % candidates.len() as u64) as usize;
                            candidates[lv2_idx] += 10_000;
                            crate::xian_mo::open_static_pick(&mut s.xian_mo, 136, candidates);
                        } else {
                            let roll = stream_seed(self.config.seed, seat, self.round, "seal");
                            let seal = seals[(roll % seals.len() as u64) as usize];
                            s.hand.push(seal);
                        }
                    }
                    if self.seats[seat].level >= 5
                        && table.held_has_talent_id(&self.seats[seat].talents.clone(), 24)
                    {
                        if let Some(info) = table.find_by_talent_id(&self.seats[seat].talents, 24) {
                            let n = info.other_params.get(1).copied().unwrap_or(2);
                            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                let sect = self.seats[seat].profile.character_id / 1_000_000;
                                let career = self.seats[seat].career_id;
                                for _ in 0..n {
                                    if let Some(c) = pool.draw_any(sect, career, 5) {
                                        self.seats[seat].hand.push(c);
                                    }
                                }
                            }
                        }
                    }
                    if table.held_has_talent_id(&self.seats[seat].talents.clone(), 266) {
                        let s = &mut self.seats[seat];
                        s.exp -= 1;
                        if let Some(ct) = &self.cards {
                            if ct.contains(381) {
                                s.hand.push(381);
                            }
                        }
                    }
                    if table.held_has_talent_id(&self.seats[seat].talents.clone(), 104) {
                        if let Some(ct) = &self.cards {
                            let s = &mut self.seats[seat];
                            for row in [&mut s.hand, &mut s.grid] {
                                for c in row.iter_mut() {
                                    if crate::cards::base_id(*c) == 22 && ct.contains(*c + 10_000) {
                                        *c += 10_000;
                                    }
                                }
                            }
                        }
                    }
                    if self.seats[seat].innate_element.is_some() {
                        let element = self.seats[seat].innate_element.clone().unwrap();
                        let prev_realm = self.seats[seat].level - 1;
                        if let Some(Some(pool)) = self.pools.get_mut(seat) {
                            let traits = &self.card_traits;
                            if let Some(drawn) = pool.draw_filtered(None, None, 5, |cid| {
                                traits
                                    .get(&cid)
                                    .map(|ts| ts.iter().any(|t| t == &format!("element:{element}")))
                                    .unwrap_or(false)
                                    && self
                                        .cards
                                        .as_ref()
                                        .map(|ct| ct.realm(cid) >= prev_realm)
                                        .unwrap_or(false)
                            }) {
                                self.seats[seat].hand.push(drawn);
                            }
                        }
                    }
                    let bt = crate::talents::breakthrough_effects(
                        table,
                        &self.seats[seat].talents,
                        self.seats[seat].level,
                    );
                    self.seats[seat].extra_max_hp += bt.max_hp_delta;
                    if let Some(draw_realm) = bt.innate_physique_draw_realm {
                        let mut opened = false;
                        if self.seats[seat].xian_mo.held().contains(&23048)
                            && self.seats[seat].xian_mo.pending_card_pick.is_none()
                        {
                            let n = self
                                .xianmo
                                .as_ref()
                                .and_then(|t| t.strategy(23048))
                                .and_then(|r| r.other_params.first().copied())
                                .unwrap_or(3)
                                .max(1) as usize;
                            let mut rng = crate::offers::OfferRng::new(stream_seed(
                                self.config.seed,
                                seat,
                                self.round,
                                "talent37",
                            ));
                            let candidates = {
                                let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
                                match pool {
                                    Some(pool) => {
                                        let avail: Vec<i64> = pool
                                            .entries
                                            .iter()
                                            .filter(|e| e.remaining > 0 && e.min_realm == draw_realm)
                                            .map(|e| e.card_id)
                                            .collect();
                                        rng.sample_without_replacement(&avail, n)
                                    }
                                    None => Vec::new(),
                                }
                            };
                            if !candidates.is_empty() {
                                self.seats[seat].xian_mo.pending_card_pick =
                                    Some(crate::xian_mo::PendingXianMoCardPick {
                                        strategy_id: 23048,
                                        candidates,
                                        remove_from_pool: true,
                                        grant_star_override: None,
                                    });
                                opened = true;
                            }
                        }
                        if !opened {
                            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                if let Some(c) = pool.draw_filtered(None, None, 5, |cid| {
                                    self.cards
                                        .as_ref()
                                        .map(|ct| ct.realm(cid) == draw_realm)
                                        .unwrap_or(false)
                                }) {
                                    self.seats[seat].hand.push(c);
                                }
                            }
                        }
                    }
                    if bt.life_gain > 0 {
                        self.seats[seat].life += bt.life_gain;
                    }
                    let lvl = self.seats[seat].level;
                    if (3..=5).contains(&lvl) {
                        let card = self.seats[seat].wujian_cards[(lvl - 3) as usize];
                        if card != 0 {
                            let grant = if self.seats[seat].xian_mo.held().contains(&23077) {
                                card + 10_000
                            } else {
                                card
                            };
                            self.seats[seat].hand.push(grant);
                            self.seats[seat].wujian_cards[(lvl - 3) as usize] = 0;
                        }
                    }
                    if self.seats[seat].level >= 5
                        && table.held_has_talent_id(&self.seats[seat].talents, 204)
                    {
                        let s = &mut self.seats[seat];
                        for row in [&mut s.hand, &mut s.grid] {
                            for c in row.iter_mut() {
                                if *c == 219 {
                                    *c = 220;
                                }
                            }
                        }
                    }
                    let (de, dc, dh, dp, dcap) =
                        crate::talents::immediate_gains_with_physique_cap(table, picked);
                    let s = &mut self.seats[seat];
                    s.exp += de;
                    s.chance += dc;
                    s.extra_max_hp += dh;
                    s.apply_physique_gain(dcap, dp);
                    if picked == 208 {
                        if let Some(fanqu) = s.talents.iter_mut().find(|id| **id == 204) {
                            *fanqu = 209;
                        }
                        s.exp += s.fanqu_skipped_exp;
                        s.fanqu_skipped_exp = 0;
                    }
                }
                if let Some(ct) = &self.cards {
                    let level = self.seats[seat].level;
                    let (due, keep): (Vec<i64>, Vec<i64>) = self.seats[seat]
                        .daoyun_owed
                        .iter()
                        .partition(|&&c| ct.realm(c) <= level);
                    self.seats[seat].daoyun_owed = keep;
                    self.seats[seat].hand.extend(due);
                }
                if self.upgrades_dream_cards(seat) {
                    let tables = self.xianmo.clone().expect("dream tables pre-validated");
                    let level = self.seats[seat].level;
                    let cards = self.cards.clone();
                    let s = &mut self.seats[seat];
                    crate::xian_mo::upgrade_dream_cards_on_breakthrough(
                        &tables,
                        &s.xian_mo,
                        level,
                        cards.as_deref(),
                        &mut s.hand,
                        &mut s.grid,
                    )?;
                }
                if self.seats[seat].level >= 3
                    && self.seats[seat].xian_mo.held().contains(&24002)
                    && self.seats[seat].xian_mo.temp_datas.get(&24002) != Some(&1)
                {
                    let gain = self
                        .xianmo
                        .as_ref()
                        .and_then(|t| t.strategy(24002))
                        .and_then(|r| r.other_params.first().copied())
                        .unwrap_or(6);
                    let s = &mut self.seats[seat];
                    s.chance += gain;
                    s.xian_mo.temp_datas.insert(24002, 1);
                }
                if self.seats[seat].level >= 5
                    && self.seats[seat].xian_mo.held().contains(&7044)
                    && self.seats[seat].xian_mo.temp_datas.get(&7044) != Some(&1)
                {
                    let card = self
                        .xianmo
                        .as_ref()
                        .and_then(|t| t.strategy(7044))
                        .and_then(|r| r.other_params.first().copied())
                        .unwrap_or(216);
                    let s = &mut self.seats[seat];
                    s.exp -= 2;
                    s.hand.push(card);
                    s.hand.push(card);
                    s.xian_mo.temp_datas.insert(7044, 1);
                }
                if self.xianmo.is_some() {
                    let tables = self.xianmo.clone().expect("breakthrough grant tables pre-validated");
                    let level = self.seats[seat].level;
                    let hook_draws: Vec<i64> = {
                        let held = self.seats[seat].xian_mo.held();
                        let mut n_draws = 0i64;
                        if held.contains(&30012) {
                            n_draws += crate::xian_mo::op_param(&tables, 30012, 0, 4);
                        }
                        for id in [31049i64, 37002] {
                            if held.contains(&id) {
                                n_draws += crate::xian_mo::op_param(&tables, id, 2, 1);
                            }
                        }
                        let mut out = Vec::new();
                        if n_draws > 0 {
                            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                let sect = self.seats[seat].profile.character_id / 1_000_000;
                                let career = self.seats[seat].career_id;
                                for _ in 0..n_draws {
                                    if let Some(c) = pool.draw_any(sect, career, level) {
                                        out.push(c);
                                    }
                                }
                            }
                        }
                        out
                    };
                    let cards_ref = self.cards.as_deref();
                    let character_id = self.seats[seat].profile.character_id;
                    let s = &mut self.seats[seat];
                    crate::xian_mo::grant_realm_gated_normal_effects(
                        &tables,
                        &mut s.xian_mo,
                        level,
                        &mut s.chance,
                        &mut s.extra_max_hp,
                    );
                    s.xian_mo.next_breakthrough_reduction = 0;
                    let mut pick_rng = crate::offers::OfferRng::new(stream_seed(
                        self.config.seed,
                        seat,
                        self.round,
                        "xianmo30027",
                    ));
                    let hook_pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
                    crate::xian_mo::apply_breakthrough_hooks_27200831(
                        &tables,
                        &mut s.xian_mo,
                        character_id,
                        level,
                        cards_ref,
                        &mut s.exp,
                        &mut s.chance,
                        &mut s.extra_max_hp,
                        &mut s.hand,
                        hook_pool,
                        hook_draws,
                        &mut pick_rng,
                    );
                }
                if self.seats[seat].xian_mo.held().contains(&26004) {
                    self.seats[seat].xian_mo.counters.insert(26004, 0);
                }
                if self.held_xianmo_has(seat, "GetManyCardsOnRound") {
                    let tables = self.xianmo.clone().expect("GetMany tables pre-validated");
                    let level = self.seats[seat].level;
                    let cards = self.cards.clone();
                    let s = &mut self.seats[seat];
                    crate::xian_mo::grant_realm_gated_cards(
                        &tables,
                        &mut s.xian_mo,
                        level,
                        cards.as_deref(),
                        &mut s.hand,
                        &mut s.exp,
                    )?;
                }
                let parent = picked % 10_000;
                if let Some(choice) = crate::offers::sword_effects(parent).iter().position(|&id| id == picked) {
                    self.record_sword_effect(seat, parent, choice);
                }
            }
            GlobalAction::SelectSwordEffect { talent_id, choice_index } => {
                let options = crate::offers::sword_effects(talent_id);
                let variant = options.get(choice_index).copied().ok_or_else(|| {
                    GlobalError::IllegalAction("sword effect choice out of range".into())
                })?;
                if self.talents.is_none() {
                    return Err(GlobalError::Unmodeled(
                        "sword effect needs an attached talent table".into(),
                    ));
                }
                let s = &mut self.seats[seat];
                let slot = s.talents.iter_mut()
                    .find(|id| **id == talent_id || options.contains(id))
                    .ok_or_else(|| GlobalError::IllegalAction(
                        "sword effect requires a held 93-96 talent".into(),
                    ))?;
                if (*slot != talent_id || s.sword_embryo_choices.iter().any(|&(t, _)| t == talent_id))
                    && !s.xian_mo.sword_repick_armed
                {
                    return Err(GlobalError::IllegalAction("sword effect already selected".into()));
                }
                *slot = variant;
                self.record_sword_effect(seat, talent_id, choice_index);
            }
            GlobalAction::FuseMemory { first, second } => {
                let Some(table) = &self.talents else {
                    return Err(GlobalError::Unmodeled(
                        "memory fuse needs an attached talent table".into(),
                    ));
                };
                let s = &mut self.seats[seat];
                if first == second || first >= s.hand.len() || second >= s.hand.len() {
                    return Err(GlobalError::IllegalAction(
                        "memory fuse invalid indices".into(),
                    ));
                }
                let (a, b) = (s.hand[first], s.hand[second]);
                let (low, high) =
                    if crate::cards::card_star(a) == 1 && crate::cards::card_star(b) == 2 {
                        (a, b)
                    } else if crate::cards::card_star(b) == 1 && crate::cards::card_star(a) == 2 {
                        (b, a)
                    } else {
                        return Err(GlobalError::IllegalAction(
                            "memory fuse needs tier-1 and tier-2".into(),
                        ));
                    };
                if crate::cards::base_id(low) != crate::cards::base_id(high) {
                    return Err(GlobalError::IllegalAction(
                        "memory fuse needs the same card".into(),
                    ));
                }
                let cards = self.cards.as_ref().ok_or_else(|| {
                    GlobalError::Unmodeled("memory fuse needs an attached card table".into())
                })?;
                if !crate::cards::hand_fuse_valid(cards, high) || !crate::cards::hand_fuse_valid(cards, b) {
                    return Err(GlobalError::IllegalAction("ineligible memory fusion pair".into()));
                }
                let has186 = table.held_has_talent_id(&s.talents, 186);
                let has_strategy = |id| s.xian_mo.strategies.iter().any(|entry| entry.selected == id);
                let has23078 = has_strategy(23078);
                let has30022 = has_strategy(30022);
                if !has186 && !has23078 && !has30022 {
                    return Err(GlobalError::IllegalAction("memory fuse unavailable".into()));
                }
                let cost = if has30022 || s.talent_resonance_id == Some(59) || (has23078 && has186) {
                    0
                } else {
                    table.get(186).and_then(|t| t.other_params.first()).copied().ok_or_else(|| {
                        GlobalError::Unmodeled("missing memory fusion physique cost".into())
                    })?
                };
                let physique = s.effective_physique();
                if physique < cost {
                    return Err(GlobalError::IllegalAction(
                        "memory fuse unavailable (talent or physique)".into(),
                    ));
                }
                s.physique_noheal = physique - cost;
                if let Some(permanent) = s.perms.get_mut("10023") {
                    *permanent = s.physique_noheal;
                }
                s.hand[second] = crate::cards::base_id(low) + 20_000;
                s.hand.remove(first);
                s.exp += 1;
            }
            GlobalAction::PutInBottle { hand_index, slot } => {
                let s = &mut self.seats[seat];
                if slot >= 3 {
                    return Err(GlobalError::IllegalAction(
                        "bottle slot index out of range (must be 0..3)".into(),
                    ));
                }
                if s.bottle_cards[slot] != 0 {
                    return Err(GlobalError::IllegalAction(
                        "bottle slot already occupied".into(),
                    ));
                }
                let Some(table) = &self.talents else {
                    return Err(GlobalError::Unmodeled(
                        "jade bottle needs an attached talent table".into(),
                    ));
                };
                if !table.held_has_talent_id(&s.talents, 199) {
                    return Err(GlobalError::IllegalAction(
                        "five elements jade bottle requires talent 199".into(),
                    ));
                }
                if hand_index >= s.hand.len() {
                    return Err(GlobalError::IllegalAction(
                        "bottle hand_index out of range".into(),
                    ));
                }
                let card = s.hand.remove(hand_index);
                s.bottle_cards[slot] = card;
                s.exp += 1;
            }
            GlobalAction::TakeOutBottle { slot } => {
                let s = &mut self.seats[seat];
                if slot >= 3 {
                    return Err(GlobalError::IllegalAction(
                        "bottle slot index out of range (must be 0..3)".into(),
                    ));
                }
                if s.bottle_cards[slot] == 0 {
                    return Err(GlobalError::IllegalAction("bottle slot is empty".into()));
                }
                let Some(table) = &self.talents else {
                    return Err(GlobalError::Unmodeled(
                        "jade bottle needs an attached talent table".into(),
                    ));
                };
                if !table.held_has_talent_id(&s.talents, 199) {
                    return Err(GlobalError::IllegalAction(
                        "five elements jade bottle requires talent 199".into(),
                    ));
                }
                let card = s.bottle_cards[slot];
                s.bottle_cards[slot] = 0;
                s.hand.push(card);
                s.exp -= 1;
            }
            GlobalAction::RefineProduct { hand_index } => {
                let Some(table) = &self.cards else {
                    return Err(GlobalError::Unmodeled(
                        "refine-product needs an attached card table".into(),
                    ));
                };
                let s = &mut self.seats[seat];
                let Some(&card) = s.hand.get(hand_index) else {
                    return Err(GlobalError::IllegalAction(
                        "refine-product hand index out of range".into(),
                    ));
                };
                if table.card_type(card) != crate::cards::CARD_TYPE_REFINE {
                    return Err(GlobalError::IllegalAction(format!(
                        "card {card} is not a refine product"
                    )));
                }
                s.hand.remove(hand_index);
                apply_refine_physique_hooks(s, table, card, self.talents.as_deref(), self.xianmo.as_deref());
                if crate::cards::base_id(card) == 10_000_058 {
                    let gain = table.get(card).map_or(0, |c| c.physique as i64);
                    s.apply_physique_gain(gain, gain);
                }
                if let Some((key, value)) = crate::cards::herb_buff(table, card) {
                    *s.perms.entry(key).or_insert(0) += value;
                }
                s.extra_max_hp += crate::cards::permanent_max_hp_gain(table, card);
                s.life += crate::cards::refine_life_grant(table, card);
                let upgrades = crate::cards::random_upgrade_count(table, card);
                if upgrades > 0 {
                    // The client applies the server's resCards (CardPanel.cs:2434).
                    // For simulation only, sample eligible physical slots without replacement.
                    let seed = stream_seed(self.config.seed, seat, self.round, "refine-upgrades");
                    let mut rng = crate::offers::OfferRng::new(seed ^ splitmix64(s.product_upgrade_calls as u64));
                    s.product_upgrade_calls += 1;
                    let mut targets: Vec<_> = s
                        .hand
                        .iter_mut()
                        .chain(&mut s.grid)
                        .filter(|c| crate::cards::is_random_upgrade_target(table, **c))
                        .collect();
                    for _ in 0..targets.len().min(upgrades as usize) {
                        let i = rng.below(targets.len());
                        *targets.swap_remove(i) += 10_000;
                    }
                }
                let (times, mutate_pct) = crate::cards::growth_water(table, card);
                if times > 0 {
                    for c in &mut s.hand {
                        for _ in 0..times {
                            if crate::cards::is_lingzhi_growing(table, *c)
                                && table.contains(*c + 10_000)
                            {
                                *c += 10_000;
                            }
                        }
                    }
                }
                if mutate_pct > 0 {
                    let level = s.level;
                    let mutants = table.growth_mutants(level);
                    for (pos, c) in s.hand.iter_mut().enumerate() {
                        let is_lingzhi = table
                            .get(*c)
                            .map(|info| info.subcategory == 5)
                            .unwrap_or(false)
                            || crate::cards::is_lingzhi_growing(table, *c);
                        if is_lingzhi && !mutants.is_empty() {
                            let roll = stream_seed(
                                self.config.seed,
                                seat,
                                self.round,
                                &format!("water_mutate:{pos}"),
                            );
                            if (roll % 100) < (mutate_pct as u64) {
                                let mutant_card =
                                    mutants[(roll / 100 % mutants.len() as u64) as usize];
                                let tier = ((*c / 10_000 % 100) + 1).min(2) * 10_000;
                                if table.contains(mutant_card + tier) {
                                    *c = mutant_card + tier;
                                }
                            }
                        }
                    }
                }
                if crate::cards::daoyun_premonitions(table, card) > 0 {
                    s.dao_yun = 0;
                    s.daoyun_candidates.clear();
                    if let Some(Some(pool)) = self.pools.get_mut(seat) {
                        let sect = s.profile.character_id / 1_000_000;
                        let career = s.career_id;
                        let level = s.level;
                        let mut candidates = vec![27];
                        for _ in 0..3 {
                            if let Some(c) = pool.draw_any(sect, career, level) {
                                candidates.push(c);
                            }
                        }
                        s.daoyun_candidates = candidates;
                    }
                    if let Some(xt) = self.xianmo.clone() {
                        let held = s.xian_mo.held();
                        crate::xian_mo::ensure_daoyun_candidates(
                            &mut s.daoyun_candidates,
                            &held,
                            &xt,
                        );
                    }
                }
                let (life_cost, exp_cost, demon_draws) =
                    crate::cards::demon_fruit_params(table, card);
                let storm_splash = crate::cards::storm_splash(table, card);
                if life_cost > 0 {
                    self.pay_life_cost(seat, life_cost);
                    let s = &mut self.seats[seat];
                    s.exp -= exp_cost;
                    if demon_draws > 0 {
                        if let Some(Some(pool)) = self.pools.get_mut(seat) {
                            let sect = s.profile.character_id / 1_000_000;
                            let career = s.career_id;
                            for _ in 0..demon_draws {
                                if let Some(c) = pool.draw_any(sect, career, 5) {
                                    s.hand.push(c);
                                }
                            }
                        }
                    }
                }
                let base_exp = crate::cards::refine_base_exp_gain(card);
                match self.talents.as_ref().and_then(|t| {
                    crate::talents::refine_physique_rewrite(t, &self.seats[seat].talents)
                }) {
                    Some(n) => {
                        self.seats[seat].add_clamped_physique(n);
                        self.seats[seat].fanqu_skipped_exp += base_exp;
                    }
                    None => self.seats[seat].exp += base_exp,
                }
                self.seats[seat].exp += crate::cards::refine_product_bonus_exp(card);
                if let Some((thresh, bonus, base)) = storm_splash {
                    for (o, other) in self.seats.iter_mut().enumerate() {
                        if o != seat && other.life < thresh {
                            other.life += bonus;
                        }
                    }
                    let r = &mut self.seats[seat];
                    r.life += base + if r.life < thresh { bonus } else { 0 };
                }
            }
            GlobalAction::Refine { hand_index } => {
                let Some(table) = &self.cards else {
                    return Err(GlobalError::Unmodeled(
                        "refine needs an attached card table".into(),
                    ));
                };
                let s = &mut self.seats[seat];
                let Some(&card) = s.hand.get(hand_index) else {
                    return Err(GlobalError::IllegalAction(
                        "refine hand index out of range".into(),
                    ));
                };
                if !crate::cards::is_refinable_normal(table, card) {
                    return Err(GlobalError::IllegalAction(format!(
                        "card {card} is not refinable"
                    )));
                }
                if table.get(card).is_some_and(|c| c.subcategory == 14 && c.sect.is_some())
                    && s.xian_mo.held().contains(&37001)
                {
                    // Only 梦境门派牌, not career cards such as 梦•空间灵田.
                    *s.xian_mo.temp_datas.entry(37001).or_default() += 1;
                    s.xian_mo.dream_charge_round = self.round;
                }
                s.hand.remove(hand_index);
                apply_refine_physique_hooks(s, table, card, self.talents.as_deref(), self.xianmo.as_deref());
                if s.xian_mo.held().contains(&4001)
                    && table.get(card).is_some_and(|c| matches!(
                        c.subcategory,
                        crate::cards::SUBCAT_JIYUAN | crate::cards::SUBCAT_ARTIFACT
                            | crate::cards::SUBCAT_PET | crate::cards::SUBCAT_MISHU
                    ))
                {
                    if let Some(row) = self.xianmo.as_ref().and_then(|t| t.strategy(4001)) {
                        s.chance += row.other_params.get(1).copied().unwrap_or(5);
                    }
                }
                s.refine_count += 1;
                if s.xian_mo.held().contains(&23044)
                    && s.xian_mo.wujian_learned.contains(&crate::cards::base_id(card))
                {
                    s.chance += 1;
                }
                let mut draw_from_study = 0;
                if let Some(table_t) = &self.talents {
                    if let Some(info) = table_t.find_by_talent_id(&s.talents, 29) {
                        let threshold = info.other_params.first().copied().unwrap_or(8);
                        let count = info.other_params.get(1).copied().unwrap_or(1);
                        if threshold > 0 && s.refine_count % threshold == 0 {
                            draw_from_study = count;
                        }
                    }
                    if let Some(info) = table_t.find_by_talent_id(&s.talents, 89) {
                        let cap = info.other_params.first().copied().unwrap_or(8);
                        let is_wood = table
                            .get(card)
                            .map(|c| c.name.contains("木灵"))
                            .unwrap_or(false)
                            || self
                                .card_traits
                                .get(&card)
                                .map(|ts| ts.iter().any(|t| t == "element:wood"))
                                .unwrap_or(false);
                        if is_wood && s.wood_body_extra_hp < cap {
                            let gain = 2.min(cap - s.wood_body_extra_hp);
                            s.wood_body_extra_hp += gain;
                            s.extra_max_hp += gain;
                        }
                    }
                    if crate::cards::base_id(card) == 22
                        && table_t.held_has_talent_id(&s.talents, 104)
                    {
                        s.life += 16;
                    }
                }
                if s.xian_mo.held().iter().any(|id| (9001..=9011).contains(id)) {
                    let is_fanxu_ronghui = table
                        .get(card)
                        .map(|c| c.realm == 6 && c.subcategory == 10)
                        .unwrap_or(false)
                        || table
                            .get(crate::cards::base_id(card))
                            .map(|c| c.realm == 6 && c.subcategory == 10)
                            .unwrap_or(false);
                    if is_fanxu_ronghui {
                        s.extra_max_hp += 8;
                        s.chance += 8;
                    }
                }
                if table
                    .get(card)
                    .map(|c| c.subcategory == 14 && c.realm == 5)
                    .unwrap_or(false)
                {
                    let has_dream = self.xianmo.as_ref().map(|t| {
                        s.xian_mo
                            .held()
                            .iter()
                            .any(|id| crate::xian_mo::is_dream_instant(t, *id))
                    }).unwrap_or(false);
                    if has_dream {
                        s.extra_max_hp += 5;
                        s.chance += 5;
                    }
                }
                if s.xian_mo.refine_heal_remaining > 0
                    && s.xian_mo.held().contains(&22001)
                {
                    let per = self
                        .xianmo
                        .as_ref()
                        .and_then(|t| t.refine_life_heal(22001))
                        .map(|(_, amount)| amount);
                    s.life += per.unwrap_or(4);
                    s.xian_mo.refine_heal_remaining -= 1;
                }
                if let Some(xt) = &self.xianmo {
                    let info = table.get(card);
                    let refined_desc = info.map(|c| c.desc.as_str());
                    let refined_name = info.map(|c| c.name.as_str());
                    let refined_realm = info.map(|c| c.realm).unwrap_or(0);
                    crate::xian_mo::apply_refine_active_bonuses_for_card(
                        xt,
                        &mut s.xian_mo,
                        &mut s.chance,
                        &mut s.extra_max_hp,
                        refined_desc,
                        refined_name,
                        refined_realm,
                        crate::cards::base_id(card),
                        s.level,
                    );
                    if s.xian_mo.held().contains(&33015)
                        && crate::xian_mo::picker::PICKER_33015_IDS
                            .contains(&crate::cards::base_id(card))
                    {
                        s.xian_mo.temp_datas.insert(33015, 1);
                    }
                }
                if s.xian_mo.held().contains(&26002)
                    && s.xian_mo.refine_26002_round == self.round
                    && crate::xian_mo::is_26002_qualifying_refine(table, card)
                {
                    let grid = &mut self.seats[seat].grid;
                    crate::xian_mo::apply_26002_refine_upgrade(table, card, grid);
                    self.seats[seat].xian_mo.refine_26002_round = 0;
                }
                match self.talents.as_ref().and_then(|t| {
                    crate::talents::refine_physique_rewrite(t, &self.seats[seat].talents)
                }) {
                    Some(n) => {
                        self.seats[seat].add_clamped_physique(n);
                        self.seats[seat].fanqu_skipped_exp += crate::cards::refine_exp_gain(card);
                    }
                    None => self.seats[seat].exp += crate::cards::refine_exp_gain(card),
                }
                if draw_from_study > 0 {
                    if let Some(Some(pool)) = self.pools.get_mut(seat) {
                        let sect = self.seats[seat].profile.character_id / 1_000_000;
                        let career = self.seats[seat].career_id;
                        let level = self.seats[seat].level;
                        for _ in 0..draw_from_study {
                            if let Some(c) = pool.draw_any(sect, career, level) {
                                self.seats[seat].hand.push(c);
                            }
                        }
                    }
                }
            }
            GlobalAction::Replace { hand_index } => {
                self.step_replace(seat, hand_index)?;
            }
            GlobalAction::Feed { hand_index, .. } => self.step_feed(seat, hand_index, None)?,
            GlobalAction::FuseLinked { source, target } => {
                self.step_feed(seat, source, Some(target))?;
            }
            GlobalAction::Upgrade {
                hand_index,
                grid_index,
            } => {
                let Some(table) = &self.cards else {
                    return Err(GlobalError::Unmodeled(
                        "upgrade needs an attached card table".into(),
                    ));
                };
                let s = &mut self.seats[seat];
                let Some(&card) = s.hand.get(hand_index) else {
                    return Err(GlobalError::IllegalAction(
                        "upgrade hand index out of range".into(),
                    ));
                };
                let target = s.grid.get(grid_index).copied().unwrap_or(0);
                if !crate::cards::fuse_game_valid(table, target)
                    || !crate::policy::deployable(table, target)
                    || (target != card && !crate::cards::material_pair(table, card, target))
                {
                    return Err(GlobalError::IllegalAction(format!(
                        "card {card} cannot upgrade into grid"
                    )));
                }
                s.hand.remove(hand_index);
                self.fuse_into_grid(seat, grid_index);
                self.fuse_study_hook(seat)?;
            }
            GlobalAction::SelectXianMo { choice_index } => {
                self.step_select_xian_mo(seat, choice_index)?;
            }
            GlobalAction::SelectFuMoGrid { strategy_id, grid, effect } => {
                self.step_select_fumo_grid(seat, strategy_id, grid, effect)?;
            }
            GlobalAction::UseXianMo { strategy_id } => {
                self.step_use_xian_mo(seat, strategy_id)?;
            }
            GlobalAction::PickXianMoCard { choice_index } => {
                self.step_pick_xian_mo_card(seat, choice_index)?;
            }
            GlobalAction::RefreshTalentOffer => {
                self.step_refresh_talent_offer(seat)?;
            }
            GlobalAction::RefreshDaoyunOffer => {
                self.step_refresh_daoyun_offer(seat)?;
            }
            GlobalAction::Ready => self.seats[seat].ready = true,
            GlobalAction::Pass => {}
            GlobalAction::MoveToGrid {
                hand_index,
                grid_index,
            } => {
                let s = &self.seats[seat];
                if hand_index >= s.hand.len() || grid_index >= s.grid.len() {
                    return Err(GlobalError::IllegalAction(
                        "move-to-grid index out of range".into(),
                    ));
                }
                if crate::cards::upgrade_material(s.hand[hand_index]) {
                    return Err(GlobalError::IllegalAction(
                        "upgrade material cannot be deployed".into(),
                    ));
                }
                let displaced = s.grid[grid_index];
                if self.cards.as_ref().is_some_and(|cards| {
                    cards.is_limited(s.hand[hand_index])
                        && !cards.is_limited(displaced)
                        && s.grid.iter().filter(|&&c| cards.is_limited(c)).count()
                            >= self.limited_deck_cap(seat)
                }) {
                    return Err(GlobalError::IllegalAction("consume/sustain limit reached".into()));
                }
                let s = &mut self.seats[seat];
                let card = s.hand.remove(hand_index);
                if displaced == card {
                    self.fuse_into_grid(seat, grid_index);
                } else {
                    if displaced != 0 {
                        s.hand.push(displaced);
                    }
                    s.grid[grid_index] = card;
                    self.check_deck_limit(seat);
                }
            }
            GlobalAction::MoveToHand { grid_index } => {
                let s = &mut self.seats[seat];
                if grid_index >= s.grid.len() || s.grid[grid_index] == 0 {
                    return Err(GlobalError::IllegalAction(
                        "move-to-hand on empty grid slot".into(),
                    ));
                }
                let card = s.grid[grid_index];
                // CardPanel.MoveToHand flips ZhuanHuan to its linked form
                // at the same star tier. Displacement is a separate gesture.
                let returned = match self.cards.as_ref().and_then(|table| table.get(card)) {
                    Some(info) if info.subcategory == 7 => info.linkage_id.ok_or_else(|| {
                        GlobalError::Unmodeled(format!("missing transfer partner for {card}"))
                    })?,
                    _ => card,
                };
                s.grid[grid_index] = 0;
                s.hand.push(returned);
            }
            GlobalAction::SwapGrid { first, second } => {
                let s = &mut self.seats[seat];
                if first >= s.grid.len()
                    || second >= s.grid.len()
                    || first == second
                    || s.grid[first] == 0
                {
                    return Err(GlobalError::IllegalAction("swap-grid invalid slots".into()));
                }
                if s.grid[first] == s.grid[second] {
                    s.grid[first] = 0;
                    self.fuse_into_grid(seat, second);
                } else {
                    s.grid.swap(first, second);
                    self.check_deck_limit(seat);
                }
            }
        }
        Ok(StepResult {
            seat,
            phase: self.phase,
            reward: 0.0,
            done: self.phase == GamePhase::MatchEnd,
        })
    }

}
