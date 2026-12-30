use super::*;

impl SeatState {
    /// The two strategy counters are zero on the wire. The remaining
    /// charges live in ShuaXinDaoYunJiHui (20068) and ExDaoYunCard (20054).
    pub(super) fn sync_daoyun_charges(&mut self) {
        for (id, key, remaining) in [
            (4043, "20068", self.xian_mo.refresh_daoyun_remaining),
            (4045, "20054", self.xian_mo.daoyun_4045_remaining),
        ] {
            if self.xian_mo.strategies.iter().any(|s| s.selected == id) {
                if remaining > 0 {
                    self.perms.insert(key.into(), remaining);
                } else {
                    self.perms.remove(key);
                }
            }
        }
    }

    pub(super) fn daoyun_refreshes(&self) -> i64 {
        if self.xian_mo.refresh_daoyun_converted
            || !self.xian_mo.strategies.iter().any(|s| s.selected == 4043)
        {
            return 0;
        }
        self.xian_mo.refresh_daoyun_remaining.max(0)
    }

    fn grant_daoyun(&mut self, card: i64) {
        self.hand.push(card);
        self.xian_mo.note_card(card);
        if self.xian_mo.daoyun_4045_remaining > 0 {
            self.xian_mo.daoyun_4045_remaining -= 1;
            self.sync_daoyun_charges();
            self.exp -= 1;
            self.hand.push(card);
        }
    }

    /// Keep talent 189 parameters at base ids. Only its actual reward is upgraded.
    pub(super) fn lesson_grant(&self, cards: Option<&crate::cards::CardTable>, id: i64) -> i64 {
        let Some(table) = cards else { return id };
        let Some(card) = table.get(id) else { return id };
        let target = if self.talent_resonance_id == Some(112) {
            if card.card_type == crate::cards::CARD_TYPE_SUSTAIN { 2 } else { 1 }
        } else if self.xian_mo.held().contains(&23077) {
            1
        } else {
            return id;
        };
        let mut result = id;
        while table.get(result).is_some_and(|c| c.rarity < target && !c.no_upgrade)
            && table.contains(result + 10_000)
        {
            result += 10_000;
        }
        result
    }

    /// CardPanel.OnRefineSucceed: 137 disables the 204 conversion for
    /// subsequent refines without changing the amount already owed by 208.
    pub(super) fn refine_physique_gain(&self, talents: Option<&crate::talents::TalentTable>) -> Option<i64> {
        if self.talent_resonance_id == Some(137) {
            return None;
        }
        crate::talents::refine_physique_rewrite(talents?, &self.talents)
    }
}

fn apply_refine_hooks(
    seat: &mut SeatState,
    cards: &crate::cards::CardTable,
    card: i64,
    talents: Option<&crate::talents::TalentTable>,
    xianmo: Option<&crate::xian_mo::XianMoTables>,
) {
    // CardPanel.OnRefineSucceed uses the exact tea ID and the printed sect/rarity.
    match seat.talent_resonance_id {
        Some(29) if cards.get(card).is_some_and(|c| c.sect.unwrap_or(0) > 0 && c.rarity == 2) => {
            seat.chance += 2;
        }
        Some(105) if card == 1 => {
            seat.chance += 4;
            seat.extra_max_hp += 4;
        }
        _ => {}
    }
    // Only a card with a positive physique stat triggers these effects.
    if !cards.get(card).is_some_and(|c| c.physique > 0.0) {
        return;
    }
    if seat.talent_resonance_id == Some(102) {
        seat.add_clamped_physique(2);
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
        let personal = s.talent_pool(self.config.season_mechanism);
        let family = ["狂剑", "云剑", "剑"][choice];
        let eligible = |cid: i64, name: &str| {
            cards.get(cid).is_some_and(|c| c.realm >= 4 && c.name.contains(name))
        };
        for _ in 0..if choice == 2 { 2 } else { 1 } {
            let card = pool.draw_talent(personal, |cid| eligible(cid, family))
                .or_else(|| pool.draw_talent(personal, |cid| eligible(cid, "剑")));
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

    pub(super) fn apply_action(
        &mut self,
        seat: usize,
        action: GlobalAction,
    ) -> GlobalResult<StepResult> {
        // These actions append grants. Moving a card back from the grid or
        // bottle, or replacing a slot in place, is not a new receipt.
        let grants_from = self.seats[seat].hand.len();
        let grants_cards = matches!(&action,
            GlobalAction::SelectCareer { .. } | GlobalAction::SelectTalent { .. }
            | GlobalAction::SelectXianMo { .. } | GlobalAction::UseXianMo { .. }
        );
        match action {
            GlobalAction::SelectCareer { career_id } => {
                if career_id <= 0 {
                    return Err(GlobalError::IllegalAction("career_id must be > 0".into()));
                }
                let s = &mut self.seats[seat];
                let is_primary = s.career_id.is_none();
                if !is_primary && s.pending_fzjx_levels.is_empty() {
                    return Err(GlobalError::IllegalAction("career already selected".into()));
                }
                if !is_primary && career_id > 7 {
                    return Err(GlobalError::IllegalAction("secondary career must be 1..=7".into()));
                }
                let pool = self.pools.get_mut(seat).and_then(Option::as_mut).ok_or_else(|| {
                    GlobalError::Unmodeled(if is_primary {
                        "career select needs an attached card pool"
                    } else {
                        "fzjx career select needs an attached card pool"
                    }.into())
                })?;
                if is_primary {
                    s.career_id = Some(career_id);
                    let sect = s.profile.character_id / 1_000_000;
                    pool.unlock(sect, s.career_id, s.level);
                    pool.add_other_career_huashen(Some(career_id), 0);
                    s.hand.push(pool.job_slot(sect, career_id, s.level));
                } else {
                    let min_realm = s.pending_fzjx_levels.remove(0);
                    s.fzjx_careers.insert(min_realm, career_id);
                    pool.add_fzjx_career(career_id, min_realm, s.level);
                }
            }
            GlobalAction::SelectDaoyun { choice_index } => {
                if choice_index >= 5 && self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM {
                    return Err(GlobalError::IllegalAction("daoyun has at most five slots".into()));
                }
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
                let immediate = std::mem::take(&mut s.daoyun_immediate);
                let extra = std::mem::take(&mut s.daoyun_from_refine);
                if extra {
                    s.extra_daoyun_picks += 1;
                }
                s.selected_daoyun.push(picked);
                s.dao_yun = picked;
                s.daoyun_candidates.clear();
                if picked == 27 {
                    if let Some(Some(pool)) = self.pools.get_mut(seat) {
                        let sect = self.seats[seat].profile.character_id / 1_000_000;
                        let career = self.seats[seat].career_id;
                        let level = self.seats[seat].level;
                        let drawn = pool.ordinary(sect, career, level);
                        self.seats[seat].grant_daoyun(drawn);
                    }
                } else if let Some(table) = &self.cards {
                    if !immediate && table.realm(picked) > self.seats[seat].level {
                        let s = &mut self.seats[seat];
                        if extra && self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM {
                            // 玄韵道果 replaces the deferred choice for this realm. The
                            // shared delivery queue can also contain unrelated lessons.
                            let realm = table.realm(picked);
                            s.xian_mo.daoyun_pending.retain(|&old| {
                                if table.realm(old) != realm {
                                    return true;
                                }
                                if let Some(i) = s.daoyun_owed.iter().position(|&id| id == old) {
                                    s.daoyun_owed.remove(i);
                                }
                                false
                            });
                        }
                        s.daoyun_owed.push(picked);
                        s.xian_mo.daoyun_pending.push(picked);
                    } else {
                        self.seats[seat].grant_daoyun(picked);
                    }
                }
                if !extra && self.round == 15
                    && self.seats[seat].xian_mo.held().contains(&4043)
                    && !self.seats[seat].xian_mo.refresh_daoyun_converted
                {
                    self.seats[seat].chance +=
                        self.seats[seat].xian_mo.refresh_daoyun_remaining;
                    self.seats[seat].xian_mo.refresh_daoyun_remaining = 0;
                    self.seats[seat].xian_mo.refresh_daoyun_converted = true;
                    self.seats[seat].sync_daoyun_charges();
                }
            }
            GlobalAction::SelectTalent { choice_index } => {
                let s = &self.seats[seat];
                let pill_retraining = s.level < s.xian_mo.retrain_through_36004;
                let retraining = pill_retraining || s.xian_mo.scroll_repick_pending;
                if !retraining && self.upgrades_dream_cards(seat) && self.cards.is_none() {
                    return Err(GlobalError::Unmodeled(
                        "dream breakthrough upgrade needs an attached card table".into(),
                    ));
                }
                if !retraining && self.held_xianmo_has(seat, "GetManyCardsOnRound") {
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
                self.apply_mandatory_talents(seat);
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
                let personal = s.talent_pool(self.config.season_mechanism);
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
                    let needs_23039 = !retraining && s.xian_mo.held().contains(&23039)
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
                let new_level = self.seats[seat].level + 1;
                if self.talents.as_ref().is_some_and(|t| t.held_has_talent_id(&[picked], 42))
                    && self.seats[seat].talent_resonance_id == Some(115)
                    && new_level >= 5
                {
                    self.validate_sever_low_cards(seat)?;
                }
                if picked == 17 && self.seats[seat].talent_resonance_id == Some(105) {
                    if let Some(Some(pool)) = self.pools.get(seat) {
                        let has_entry = pool.entries.iter().any(|e| e.card_id == 1);
                        if !has_entry {
                            let cards = self.cards.as_deref().ok_or_else(|| {
                                GlobalError::Unmodeled(
                                    "pool add of unknown card 1 needs an attached card table".into(),
                                )
                            })?;
                            if cards.get(1).is_none() {
                                return Err(GlobalError::Unmodeled(
                                    "pool add of unknown card 1".into(),
                                ));
                            }
                        }
                    }
                }
                if !retraining {
                    if let Some(ct) = &self.cards {
                        let due_10001 = self.seats[seat]
                            .xian_mo
                            .scroll_pending_grants
                            .iter()
                            .any(|&(card, sid)| sid == 10001 && new_level >= ct.realm(card));
                        if due_10001 {
                            let pool = self
                                .pools
                                .get(seat)
                                .and_then(|p| p.as_ref())
                                .ok_or_else(|| {
                                    GlobalError::Unmodeled(
                                        "xianmo 10001 pool add needs an attached card pool".into(),
                                    )
                                })?;
                            for &(card, sid) in &self.seats[seat].xian_mo.scroll_pending_grants {
                                if sid == 10001 && new_level >= ct.realm(card) {
                                    let base = crate::cards::base_id(card);
                                    let exists = pool
                                        .entries
                                        .iter()
                                        .any(|e| e.card_id == card || e.card_id == base);
                                    if !exists && ct.get(card).or_else(|| ct.get(base)).is_none() {
                                        return Err(GlobalError::Unmodeled(format!(
                                            "pool add of unknown card {card}"
                                        )));
                                    }
                                }
                            }
                        }
                    }
                }
                let s = &mut self.seats[seat];
                // Check the pre-payment threshold even when exp also qualifies.
                // 10002 still pays 183 on a qualifying re-pick (r-10836d14e0ec7b2e, step 244).
                if !pill_retraining && s.talents.contains(&183) && crate::xian_mo::breakthrough_threshold(
                    self.xianmo.as_deref(), &s.xian_mo, s.level, &self.levels,
                ).is_some_and(|need| s.breakthrough_inputs(self.xianmo.as_deref()).1 >= need) {
                    s.extra_max_hp += 1;
                }
                s.talents.push(picked);
                s.level += 1;
                // Upgrade existing copies once, before this breakthrough's rewards.
                if !retraining && s.talent_resonance_id == Some(100) {
                    for card in s.hand.iter_mut().chain(&mut s.grid) {
                        if matches!(*card, 28 | 10_028) {
                            *card += 10_000;
                        }
                    }
                }
                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                    pool.unlock(s.profile.character_id / 1_000_000, s.career_id, s.level);
                }
                if !retraining && held_for_miss.contains(&27005) {
                    // XianMoStrategyDesc_27005, freeParams[0] in build 27467814.
                    *s.perms.entry("20088".into()).or_default() += 3;
                }
                s.talent_candidates.clear();
                if let Some(tables) = &xianmo_for_miss {
                    for &id in &held_for_miss {
                        let Some(row) = tables.strategy(id) else {
                            continue;
                        };
                        match row.category.as_str() {
                            "MingTuGongMing" => {
                                if !row.other_params.contains(&picked)
                                    && !row.other_params.contains(&(picked % 10_000))
                                {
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
                                let tiered = (s.level - 2).max(0) * 10_000 + t0;
                                let offered_match =
                                    offered.contains(&tiered) || offered.contains(&t0);
                                let picked_match = picked == tiered || picked == t0;
                                if offered_match && !picked_match {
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
                    if !retraining {
                        let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
                        crate::xian_mo::apply_23039_breakthrough(
                            &tables, &s.xian_mo, new_level, pool, self.cards.as_deref(),
                            &mut s.hand, &mut s.exp, &mut rng,
                        )?;
                        // Ordinary breakthrough draws consume the pile before the selected
                        // talent and innate draws. The later hook still settles their cost.
                        if let Some(Some(pool)) = self.pools.get_mut(seat) {
                            let held = s.xian_mo.held();
                            let mut count = 0;
                            if held.contains(&30012) {
                                count += crate::xian_mo::op_param(&tables, 30012, 0, 4);
                            }
                            for id in [31049, 37002] {
                                if held.contains(&id) {
                                    count += tables.breakthrough_draw_reward(id).2;
                                }
                            }
                            for _ in 0..count {
                                s.hand.push(pool.ordinary(sect, s.career_id, new_level));
                            }
                        }
                        // 道途 cards arrive before the selected talent. A matching
                        // deferred 道韵 card is a separate, later grant.
                        crate::xian_mo::grant_realm_gated_cards(
                            &tables, &mut s.xian_mo, new_level, self.cards.as_deref(),
                            &mut s.hand, &mut s.exp,
                        )?;
                    }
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
                if self.talents.as_ref().is_some_and(|t| t.held_has_talent_id(&[picked], 42)) {
                    if self.seats[seat].talent_resonance_id == Some(115) && self.seats[seat].level >= 5 {
                        self.sever_low_cards(seat)?;
                    } else if let Some(Some(pool)) = self.pools.get_mut(seat) {
                        pool.remove_realm(1);
                    }
                }
                if let Some(table) = &self.talents {
                    if let Some((card_id, target_realm, pool_copies)) =
                        crate::talents::realm_gated_talent_card(table, picked)
                    {
                        if self.seats[seat].level >= target_realm {
                            self.seats[seat].hand.push(card_id);
                        } else {
                            self.seats[seat].daoyun_owed.push(card_id);
                        }
                        if pool_copies > 0 {
                            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                let _ = pool.add_copies(card_id, pool_copies, self.cards.as_deref());
                            }
                        }
                    } else if let Some((count, card_id)) =
                        crate::talents::grant_card_on_select(table, picked)
                    {
                        let card_id = self.seats[seat].resonance_card(card_id);
                        if picked == 17 && self.seats[seat].talent_resonance_id == Some(105) {
                            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                pool.add_copies(1, 6, self.cards.as_deref())?;
                            }
                        }
                        for _ in 0..count {
                            self.seats[seat].hand.push(card_id);
                        }
                    }
                    if table.held_has_talent_id(&[picked], 188) {
                        let lvl = self.seats[seat].level;
                        self.seats[seat].pending_fzjx_levels.push(lvl);
                    }
                    if table.held_has_talent_id(&[picked], 84) {
                        self.seats[seat].talent_84_ready = true;
                    }
                    Self::init_innate(&mut self.seats[seat], picked, self.config.seed, seat, self.round);
                    if let Some(info) = table.find_by_talent_id(&[picked], 119) {
                        // Life cost (`命元减{otherParams[0]}`) is already paid by `immediate_life_delta`.
                        let count = info.other_params.get(1).copied().unwrap_or(0);
                        let min_realm = if info.desc.contains("金丹期以上") {
                            3
                        } else if info.desc.contains("筑基期以上") {
                            2
                        } else {
                            1
                        };
                        if let Some(ct) = &self.cards {
                            let names = ct.names_by_id();
                            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                for _ in 0..count {
                                    if let Some(drawn) = pool.draw_talent(personal, |cid| {
                                        ct.realm(cid) >= min_realm
                                            && ct.contains(cid + 10_000)
                                            && names
                                                .get(&cid)
                                                .map(|n| n.contains('剑'))
                                                .unwrap_or(false)
                                    }) {
                                        self.seats[seat].hand.push(drawn + 10_000);
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(table) = &self.talents {
                    if let Some(info) = table.find_by_talent_id(&[picked], 111) {
                        let s = &mut self.seats[seat];
                        if let Some(grant) = s.innate_element.as_deref().and_then(|element|
                            crate::talents::innate_grant(info, element))
                        {
                            s.hand.push(grant);
                        }
                    }
                    if let Some(info) = table.get(picked).filter(|info| matches!(info.talent_id, 144 | 258)) {
                        let count = info.other_params.first().copied().unwrap_or(1);
                        let min_realm = if info.desc.contains("筑基期以上") {
                            2
                        } else {
                            1
                        };
                        if let Some(ct) = &self.cards {
                            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                for _ in 0..count {
                                    if let Some(drawn) =
                                        pool.draw_talent(personal, |cid| {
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
                        self.seats[seat].extra_draw_per_round = table.lamp_draws(&[picked]);
                    }
                    if table.held_has_talent_id(&[picked], 189) {
                        if let Some(cards) = &self.cards {
                            let pool = self.pools[seat].as_ref();
                            Self::init_swords(&mut self.seats[seat], cards, self.config.seed, seat, pool);
                        }
                    }
                    let from_foundation = table.get(picked)
                        .is_some_and(|info| info.desc.contains("筑基期以上"));
                    if let Some(count) = crate::talents::sword_offer_count(table, picked) {
                        // 190 adds a lesson, not a random draw from the live deck.
                        self.offer_sword(seat, count);
                    }
                    if let Some(draw_fx) = draw_effect {
                        let sect = self.seats[seat].profile.character_id / 1_000_000;
                        let career = self.seats[seat].career_id;
                        let level = self.seats[seat].level;
                        match draw_fx {
                            crate::talents::DrawEffectOnSelect::Any(count) => {
                                // 7107 changes subsequent round starts, not the selection draw.
                                if picked == 28 && self.seats[seat].talent_resonance_id == Some(118) && self.round >= 12 {
                                    self.seats[seat].hand.push(46);
                                } else if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                    let guaranteed = picked % 10_000 == 56
                                        && self.seats[seat].talent_resonance_id == Some(90);
                                    for i in 0..count {
                                        let card = if guaranteed && i < 4 {
                                            pool.draw_talent(Some((sect, career)), |id| {
                                                self.cards.as_ref().is_some_and(|t| t.realm(id) == level)
                                            })
                                        } else {
                                            None
                                        };
                                        self.seats[seat].hand.push(card.unwrap_or_else(|| pool.ordinary(sect, career, level)));
                                    }
                                }
                            }
                            crate::talents::DrawEffectOnSelect::Sect(count) => {
                                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                    for _ in 0..count {
                                        let card = if from_foundation {
                                            pool.draw_from_foundation(sect, None, level)
                                        } else {
                                            pool.draw(Some(sect), None, level)
                                        };
                                        self.seats[seat].hand.push(card.unwrap_or(-1));
                                    }
                                }
                            }
                            crate::talents::DrawEffectOnSelect::Career(count) => {
                                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                    for _ in 0..count {
                                        let card = if from_foundation {
                                            career.and_then(|job| pool.draw_from_foundation(sect, Some(job), level))
                                        } else {
                                            pool.draw(None, career, level)
                                        };
                                        if let Some(c) = card {
                                            self.seats[seat].hand.push(c);
                                        }
                                    }
                                }
                            }
                            crate::talents::DrawEffectOnSelect::ExactRealm { count, realm } => {
                                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                    for _ in 0..count {
                                        if let Some(c) = pool.draw_talent(personal, |cid| {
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
                            crate::talents::DrawEffectOnSelect::HealingSect(count)
                            | crate::talents::DrawEffectOnSelect::Activation(count) => {
                                let heal = matches!(draw_fx, crate::talents::DrawEffectOnSelect::HealingSect(_));
                                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                    for _ in 0..count {
                                        let card = pool.draw_talent(personal, |cid| {
                                            if heal {
                                                yixian_engine::replay::original_card_has_hp_gain(cid)
                                                    && self.cards.as_ref().and_then(|ct| ct.get(cid))
                                                        .is_some_and(|card| card.sect == Some(sect))
                                            } else {
                                                self.cards.as_ref().and_then(|ct| ct.get(cid))
                                                    .is_some_and(|card| card.desc.contains("[激活]"))
                                            }
                                        });
                                        if let Some(c) = card {
                                            self.seats[seat].hand.push(c);
                                        }
                                    }
                                }
                            }
                            crate::talents::DrawEffectOnSelect::Named {
                                count,
                                fragment,
                                life_cost: _,
                                min_realm,
                            } => {
                                // Any `命元减` cost is already paid by `immediate_life_delta`.
                                if let Some(ct) = &self.cards {
                                    let names = ct.names_by_id();
                                    if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                        for _ in 0..count {
                                            if let Some(c) = pool.draw_talent(personal, |cid| {
                                                names.get(&cid).is_some_and(|n| n.contains(&fragment))
                                                    && ct.realm(cid) >= min_realm
                                            }) {
                                                self.seats[seat].hand.push(c);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(table) = self.talents.as_ref().filter(|_| !retraining) {
                    if table.held_has_talent_id(&self.seats[seat].talents.clone(), 194) {
                        if let Some(info) = table.find_by_talent_id(&self.seats[seat].talents, 194)
                        {
                            let n = info.other_params.get(1).copied().unwrap_or(4);
                            self.seats[seat].exp -= info.other_params.first().copied().unwrap_or(4);
                            if self.seats[seat].xian_mo.held().contains(&23051) {
                                self.seats[seat].exp -= 2;
                                let s = &mut self.seats[seat];
                                s.xian_mo.note_grants(&s.hand, grants_from);
                                s.xian_mo.note_seen(&s.hand, &s.grid);
                                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                    let sect = s.profile.character_id / 1_000_000;
                                    let realms = (s.level - 1).max(1)..=s.level;
                                    let eligible = |cid| self.cards.as_ref()
                                        .is_some_and(|ct| realms.contains(&ct.realm(cid)));
                                    // 23051 prioritizes the whole breakthrough batch.
                                    // Prefer fresh sect cards, then relax as stock runs out.
                                    for _ in 0..n + 2 {
                                        let fresh = |cid| {
                                            eligible(cid) && !s.xian_mo.seen_base_cards
                                                .contains(&crate::cards::base_id(cid))
                                        };
                                        let c = pool.draw_talent(Some((sect, None)), fresh)
                                            .or_else(|| pool.draw_talent(personal, fresh))
                                            .or_else(|| pool.draw_talent(personal, eligible))
                                            .unwrap_or_else(|| pool.ordinary(sect, s.career_id, s.level));
                                        s.hand.push(c);
                                        s.xian_mo.note_card(c);
                                    }
                                }
                            } else if let Some(Some(pool)) = self.pools.get_mut(seat) {
                                let s = &mut self.seats[seat];
                                let sect = s.profile.character_id / 1_000_000;
                                for _ in 0..n {
                                    s.hand.push(pool.ordinary(sect, s.career_id, s.level));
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
                            let preferred = if s.talent_resonance_id == Some(46) && matches!(s.level, 3 | 4) {
                                s.extra_max_hp -= 3;
                                // Element indices are metal/wood/water/fire/earth, unlike seal IDs.
                                self.cards.as_ref().and_then(|cards| super::xianmo_hooks::grid0_wuxing(s, cards))
                                    .map(|i| seals[[3, 0, 4, 1, 2][i]])
                            } else {
                                None
                            };
                            let seal = preferred.unwrap_or(seals[(roll % seals.len() as u64) as usize]);
                            s.hand.push(seal);
                        }
                    }
                    // Deliver pending 道韵 after selection, before starting talent grants.
                    let mut extra_lessons = Vec::new();
                    if let Some(ct) = &self.cards {
                        let level = self.seats[seat].level;
                        let (due, keep): (Vec<i64>, Vec<i64>) = self.seats[seat]
                            .daoyun_owed
                            .iter()
                            .partition(|&&c| ct.realm(c) <= level);
                        self.seats[seat].daoyun_owed = keep;
                        let s = &mut self.seats[seat];
                        for card in due {
                            if let Some(i) = s.xian_mo.wujian_pending.iter().position(|&id| id == card) {
                                s.xian_mo.wujian_pending.remove(i);
                                extra_lessons.push(card);
                            } else if let Some(i) = s.xian_mo.daoyun_pending.iter().position(|&id| id == card) {
                                s.xian_mo.daoyun_pending.remove(i);
                                s.grant_daoyun(card);
                            } else {
                                s.hand.push(card);
                            }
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
                                    self.seats[seat].hand.push(pool.ordinary(sect, career, 5));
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
                    if let Some(element) = &self.seats[seat].innate_element {
                        let tag = format!("element:{element}");
                        let prev_realm = self.seats[seat].level - 1;
                        if let Some(Some(pool)) = self.pools.get_mut(seat) {
                            let traits = &self.card_traits;
                            let drawn = pool.draw_talent(personal, |cid| {
                                traits
                                    .get(&crate::cards::base_id(cid))
                                    .map(|ts| ts.contains(&tag))
                                    .unwrap_or(false)
                                    && self
                                        .cards
                                        .as_ref()
                                        .map(|ct| ct.realm(cid) >= prev_realm)
                                        .unwrap_or(false)
                            });
                            self.seats[seat].hand.push(drawn.unwrap_or(-1));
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
                                        let avail: Vec<i64> = pool.live_entries()
                                            .filter(|e| e.min_realm == draw_realm)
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
                                let c = pool.draw_talent(personal, |cid| {
                                    self.cards
                                        .as_ref()
                                        .map(|ct| ct.realm(cid) == draw_realm)
                                        .unwrap_or(false)
                                });
                                self.seats[seat].hand.push(c.unwrap_or(-1));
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
                            let grant = self.seats[seat].lesson_grant(self.cards.as_deref(), card);
                            self.seats[seat].hand.push(grant);
                            self.seats[seat].wujian_cards[(lvl - 3) as usize] = 0;
                        }
                    }
                    // Later lessons (e.g. 190) follow the original sword for this realm.
                    for card in extra_lessons {
                        let grant = self.seats[seat].lesson_grant(self.cards.as_deref(), card);
                        self.seats[seat].hand.push(grant);
                    }
                    crate::talents::transform_on_breakthrough(
                        table, self.cards.as_deref(), &mut self.seats[seat],
                    );
                }
                // Retraining still pays a newly selected talent's immediate effects.
                if let Some(table) = &self.talents {
                    let (de, dc, dh, dp, dcap) =
                        crate::talents::immediate_gains_with_physique_cap(table, picked);
                    let s = &mut self.seats[seat];
                    s.exp += de;
                    s.chance = (s.chance + dc).max(0);
                    s.extra_max_hp += dh;
                    s.apply_physique_gain(dcap, dp);
                    if crate::talents::apply_conversion(table, &mut s.talents, picked) {
                        s.exp += s.fanqu_skipped_exp;
                        s.fanqu_skipped_exp = 0;
                    }
                }
                if retraining {
                    let s = &mut self.seats[seat];
                    s.xian_mo.scroll_repick_pending = false;
                    s.xian_mo.next_breakthrough_reduction = 0;
                    if s.level == s.xian_mo.retrain_through_36004 {
                        s.xian_mo.retrain_through_36004 = 0;
                    }
                    let parent = picked % 10_000;
                    if let Some(choice) = crate::offers::sword_effects(parent).iter().position(|&id| id == picked) {
                        self.record_sword_effect(seat, parent, choice);
                    }
                    return Ok(StepResult { seat, phase: self.phase, reward: 0.0, done: false });
                }
                if let Some(ct) = &self.cards {
                    let s = &mut self.seats[seat];
                    crate::xian_mo::deliver_scrolls(
                        &mut s.xian_mo, s.level, self.pools.get_mut(seat).and_then(Option::as_mut),
                        Some(ct), &mut s.hand, &mut s.exp,
                    )?;
                }
                self.resonance_grants(seat, self.seats[seat].level - 1, self.round, self.round);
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
                    s.xian_mo.chance_cap_delta += gain;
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
                        Vec::new(),
                        &mut pick_rng,
                    );
                }
                if self.seats[seat].xian_mo.held().contains(&26004) {
                    self.seats[seat].xian_mo.counters.insert(26004, 0);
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
                let recorded = s.sword_embryo_choices.iter().any(|&(t, _)| t == talent_id);
                if (*slot != talent_id || recorded) && !s.xian_mo.sword_repick_armed {
                    return Err(GlobalError::IllegalAction("sword effect already selected".into()));
                }
                // A sanitized fork keeps the visible variant but clears the choice log.
                // Restore that entry so 7012 consumes one re-pick without a second 96 grant.
                if !recorded {
                    if let Some(previous) = options.iter().position(|&id| id == *slot) {
                        s.sword_embryo_choices.push((talent_id, previous));
                    }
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
                if !s.spend_physique(cost) {
                    return Err(GlobalError::IllegalAction(
                        "memory fuse unavailable (talent or physique)".into(),
                    ));
                }
                s.hand[second] = crate::cards::base_id(low) + 20_000;
                s.hand.remove(first);
                s.exp += 1;
                self.fuse_study_hook(seat)?;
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
            GlobalAction::RefineProduct { hand_index }
            | GlobalAction::RefineProductWithResult { hand_index, .. } => {
                let Some(table) = &self.cards else {
                    return Err(GlobalError::Unmodeled(
                        "refine-product needs an attached card table".into(),
                    ));
                };
                let s = &self.seats[seat];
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
                let result = match action {
                    GlobalAction::RefineProductWithResult { result, .. } => Some(result),
                    _ => None,
                };
                let effect = self.resolve_refine_result(seat, table, card, result)?;
                // Refining 46 or 9020014 opens a DaoYun menu. Merely displaying
                // choices must not draw ordinary stock or advance the draw RNG.
                let extra_menu = if crate::cards::daoyun_premonitions(table, card) > 0 {
                    if !s.daoyun_candidates.is_empty() {
                        return Err(GlobalError::IllegalAction("daoyun offer still pending".into()));
                    }
                    let mut rng = crate::offers::OfferRng::new(stream_seed(
                        self.config.seed, seat, self.round,
                        &format!("refine-daoyun:{}", s.extra_daoyun_picks),
                    ));
                    Some(self.daoyun_offer(seat, &mut rng, false).ok_or_else(|| {
                        GlobalError::Unmodeled("refined daoyun needs an attached card pool".into())
                    })?)
                } else {
                    None
                };
                let s = &mut self.seats[seat];
                s.hand.remove(hand_index);
                apply_refine_hooks(s, table, card, self.talents.as_deref(), self.xianmo.as_deref());
                if crate::cards::base_id(card) == 10_000_058 {
                    let gain = table.get(card).map_or(0, |c| c.physique as i64);
                    s.apply_physique_gain(gain, gain);
                }
                s.extra_max_hp += crate::cards::refine_max_hp_gain(table, card);
                s.chance += crate::cards::refine_chance_gain(table, card);
                s.life += crate::cards::refine_life_grant(table, card);
                if crate::cards::base_id(card) == 4 {
                    if let Some(target_life) = table.get(card).and_then(|c| c.other_params.first().copied()) {
                        s.life = target_life;
                    }
                }
                if let Some((count, target_star)) = crate::cards::catnip_upgrade_params(table, card) {
                    let seed = stream_seed(self.config.seed, seat, self.round, "catnip-upgrades");
                    let is_cat = |c: i64| table.get(c).is_some_and(|i| i.name.contains('猫'));
                    upgrade_random_owned(
                        s, seed, count.max(0) as usize,
                        |c| c != 0 && crate::cards::card_star(c) == target_star && crate::cards::hand_fuse_valid(table, c),
                        Some(&is_cat),
                    );
                }
                if crate::cards::base_id(card) == 31 {
                    let count = table.get(card).and_then(|c| c.other_params.first().copied()).unwrap_or(2).max(0) as usize;
                    let pref_elem = crate::xian_mo::first_grid_element(&s.grid, table);
                    let personal = s.talent_pool(self.config.season_mechanism);
                    if let Some(Some(pool)) = self.pools.get_mut(seat) {
                        for c in super::xianmo_hooks::draw_wuxing_cards(pool, table, personal, 3, pref_elem, true, count) {
                            s.hand.push(c);
                            s.xian_mo.note_card(c);
                        }
                    }
                }
                if crate::cards::base_id(card) == 321 {
                    s.exp -= 1;
                    if let Some(&first) = s.grid.first().filter(|&&c| c != 0) {
                        let copied = crate::cards::base_id(first);
                        s.hand.push(copied);
                        s.xian_mo.note_card(copied);
                    }
                }
                let upgrades = crate::cards::random_upgrade_count(table, card);
                if upgrades > 0 {
                    // The client applies the server's resCards (CardPanel.cs:2434).
                    // For simulation only, sample eligible physical slots without replacement.
                    let seed = stream_seed(self.config.seed, seat, self.round, "refine-upgrades");
                    upgrade_random_owned(s, seed, upgrades as usize, |c| crate::cards::is_random_upgrade_target(table, c), None);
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
                    let seed = stream_seed(self.config.seed, seat, self.round, "water-mutate")
                        ^ splitmix64(s.refine_count as u64);
                    for (pos, c) in s.hand.iter_mut().enumerate() {
                        if let Some(linked) = table.growth_mutation(*c, &self.mutation_links) {
                            if splitmix64(seed ^ pos as u64) % 100 < mutate_pct as u64 {
                                *c = linked;
                            }
                        }
                    }
                }
                if let Some(menu) = extra_menu {
                    s.dao_yun = 0;
                    s.daoyun_candidates = menu;
                    s.daoyun_from_refine = true;
                    s.daoyun_immediate = crate::cards::daoyun_is_immediate(table, card);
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
                            for _ in 0..demon_draws {
                                if let Some(c) = pool.mixed_at_realm(crate::levels::LEVEL_HUA_SHEN) {
                                    s.hand.push(c);
                                    s.xian_mo.note_card(c);
                                }
                            }
                        }
                    }
                }
                let base_exp = crate::cards::refine_base_exp_gain(card);
                match self.seats[seat].refine_physique_gain(self.talents.as_deref()) {
                    Some(n) => {
                        self.seats[seat].add_clamped_physique(n);
                        self.seats[seat].fanqu_skipped_exp += base_exp;
                    }
                    None => self.seats[seat].exp += base_exp,
                }
                self.seats[seat].exp += crate::cards::refine_product_bonus_exp(card);
                self.apply_refine_result(seat, effect);
                if let Some((thresh, bonus, base)) = storm_splash {
                    for other in &mut self.seats {
                        if !other.eliminated && other.life > 0 && other.life < thresh {
                            other.life += bonus;
                        }
                    }
                    self.seats[seat].life += base;
                }
                self.apply_shared_refine_hooks(seat, card);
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
                s.hand.remove(hand_index);
                apply_refine_hooks(s, table, card, self.talents.as_deref(), self.xianmo.as_deref());
                s.extra_max_hp += crate::cards::refine_max_hp_gain(table, card);
                if let Some(target_star) = crate::cards::ronghui_orb_upgrade_star(table, card) {
                    let seed = stream_seed(self.config.seed, seat, self.round, "ronghui-orb");
                    upgrade_random_owned(
                        s, seed, 1,
                        |c| c != 0 && crate::cards::card_star(c) == target_star
                            && crate::cards::hand_fuse_valid(table, c)
                            && table.get(c).is_some_and(|i| i.subcategory == 10),
                        None,
                    );
                }
                self.apply_shared_refine_hooks(seat, card);
                match self.seats[seat].refine_physique_gain(self.talents.as_deref()) {
                    Some(n) => {
                        self.seats[seat].add_clamped_physique(n);
                        // CardPanel updates 204 before excluding event numbers
                        // from normal cultivation. Each normal refine counts once.
                        self.seats[seat].fanqu_skipped_exp += 1;
                    }
                    None => self.seats[seat].exp += crate::cards::refine_exp_gain(card),
                }
            }
            GlobalAction::Replace { hand_index }
            | GlobalAction::ReplaceTreasureMap { hand_index, .. }
            | GlobalAction::ReplaceWithResult { hand_index, .. } => {
                let receipt = match action {
                    GlobalAction::ReplaceTreasureMap { reward, .. } => {
                        if !self.seats[seat].hand.get(hand_index)
                            .is_some_and(|&id| crate::cards::base_id(id) == 99_000_004)
                        {
                            return Err(GlobalError::IllegalAction("not a treasure map".into()));
                        }
                        Some((reward, ReplaceSource::Generated))
                    }
                    GlobalAction::ReplaceWithResult { reward, source, .. } => Some((reward, source)),
                    _ => None,
                };
                let before = self.seats[seat].life;
                self.step_replace(seat, hand_index, receipt)?;
                // Active 30019 can spend life instead of one chance.
                self.trigger_life_loss_since(seat, before);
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
                self.resume_blood_picks(seat);
            }
            GlobalAction::RefreshXianMoStrategy { choice_index } => {
                self.step_refresh_xian_mo_strategy(seat, choice_index)?;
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
                let card = s.hand[hand_index];
                let can_fuse = self.can_fuse_cards(displaced, card);
                let s = &mut self.seats[seat];
                s.hand.remove(hand_index);
                if can_fuse {
                    self.fuse_into_grid(seat, grid_index);
                    self.fuse_study_hook(seat)?;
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
                    Some(info) if info.subcategory == crate::cards::TRANSFER => info.linkage_id.ok_or_else(|| {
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
                let (a, b) = (s.grid[first], s.grid[second]);
                if self.can_fuse_cards(a, b) {
                    self.seats[seat].grid[first] = 0;
                    self.fuse_into_grid(seat, second);
                    self.fuse_study_hook(seat)?;
                } else {
                    self.seats[seat].grid.swap(first, second);
                    self.check_deck_limit(seat);
                }
            }
        }
        if grants_cards {
            let s = &mut self.seats[seat];
            s.xian_mo.note_grants(&s.hand, grants_from);
        }
        Ok(StepResult {
            seat,
            phase: self.phase,
            reward: 0.0,
            done: self.phase == GamePhase::MatchEnd,
        })
    }

    fn can_fuse_cards(&self, a: i64, b: i64) -> bool {
        a == b && self.cards.as_ref().is_none_or(|t| crate::cards::fuse_game_valid(t, a))
    }
}

fn upgrade_random_owned(
    s: &mut SeatState,
    seed: u64,
    want: usize,
    pred: impl Fn(i64) -> bool,
    priority: Option<&dyn Fn(i64) -> bool>,
) {
    let mut rng = crate::offers::OfferRng::new(seed ^ splitmix64(s.product_upgrade_calls as u64));
    s.product_upgrade_calls += 1;
    let (mut prio, mut rest) = (Vec::new(), Vec::new());
    for slot in s.hand.iter_mut().chain(&mut s.grid) {
        if !pred(*slot) {
            continue;
        }
        if priority.is_some_and(|p| p(*slot)) {
            prio.push(slot);
        } else {
            rest.push(slot);
        }
    }
    let mut done = 0;
    for pool in [&mut prio, &mut rest] {
        while done < want && !pool.is_empty() {
            let i = rng.below(pool.len());
            *pool.swap_remove(i) += 10_000;
            done += 1;
        }
    }
}
