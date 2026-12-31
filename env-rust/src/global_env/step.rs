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

    pub(super) fn grant_daoyun(&mut self, card: i64) {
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
    pub(super) fn record_sword_effect(&mut self, seat: usize, parent: i64, choice: usize) {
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
        let grants_from = self.seats[seat].hand.len();
        let grants_cards = matches!(
            &action,
            GlobalAction::SelectCareer { .. }
                | GlobalAction::SelectTalent { .. }
                | GlobalAction::SelectXianMo { .. }
                | GlobalAction::UseXianMo { .. }
        );
        match action {
            GlobalAction::SelectCareer { career_id } => self.step_select_career(seat, career_id)?,
            GlobalAction::SelectDaoyun { choice_index } => self.step_select_daoyun(seat, choice_index)?,
            GlobalAction::SelectTalent { choice_index } => {
                if !self.step_select_talent(seat, choice_index, grants_from)? {
                    return Ok(StepResult { seat, phase: self.phase, reward: 0.0, done: false });
                }
            }
            GlobalAction::SelectSwordEffect { talent_id, choice_index } => {
                self.step_select_sword_effect(seat, talent_id, choice_index)?
            }
            GlobalAction::FuseMemory { first, second } => self.step_fuse_memory(seat, first, second)?,
            GlobalAction::PutInBottle { hand_index, slot } => self.step_put_in_bottle(seat, hand_index, slot)?,
            GlobalAction::TakeOutBottle { slot } => self.step_take_out_bottle(seat, slot)?,
            GlobalAction::RefineProduct { hand_index } => self.step_refine_product(seat, hand_index, None)?,
            GlobalAction::RefineProductWithResult { hand_index, result } => {
                self.step_refine_product(seat, hand_index, Some(result))?
            }
            GlobalAction::Refine { hand_index } => self.step_refine(seat, hand_index)?,
            GlobalAction::Replace { hand_index } => self.step_replace_action(seat, hand_index, None, false)?,
            GlobalAction::ReplaceTreasureMap { hand_index, reward } => {
                self.step_replace_action(seat, hand_index, Some((reward, ReplaceSource::Generated)), true)?
            }
            GlobalAction::ReplaceWithResult { hand_index, reward, source } => {
                self.step_replace_action(seat, hand_index, Some((reward, source)), false)?
            }
            GlobalAction::Feed { hand_index, .. } => self.step_feed(seat, hand_index, None)?,
            GlobalAction::FuseLinked { source, target } => self.step_feed(seat, source, Some(target))?,
            GlobalAction::Upgrade { hand_index, grid_index } => self.step_upgrade(seat, hand_index, grid_index)?,
            GlobalAction::SelectXianMo { choice_index } => self.step_select_xian_mo(seat, choice_index)?,
            GlobalAction::SelectFuMoGrid { strategy_id, grid, effect } => {
                self.step_select_fumo_grid(seat, strategy_id, grid, effect)?
            }
            GlobalAction::UseXianMo { strategy_id } => self.step_use_xian_mo(seat, strategy_id)?,
            GlobalAction::PickXianMoCard { choice_index } => {
                self.step_pick_xian_mo_card(seat, choice_index)?;
                self.resume_blood_picks(seat);
            }
            GlobalAction::RefreshXianMoStrategy { choice_index } => {
                self.step_refresh_xian_mo_strategy(seat, choice_index)?
            }
            GlobalAction::RefreshTalentOffer => self.step_refresh_talent_offer(seat)?,
            GlobalAction::RefreshDaoyunOffer => self.step_refresh_daoyun_offer(seat)?,
            GlobalAction::Ready => self.seats[seat].ready = true,
            GlobalAction::Pass => {}
            GlobalAction::MoveToGrid { hand_index, grid_index } => {
                self.step_move_to_grid(seat, hand_index, grid_index)?
            }
            GlobalAction::MoveToHand { grid_index } => self.step_move_to_hand(seat, grid_index)?,
            GlobalAction::SwapGrid { first, second } => self.step_swap_grid(seat, first, second)?,
        }
        if grants_cards {
            let s = &mut self.seats[seat];
            s.xian_mo.note_grants(&s.hand, grants_from);
        }
        Ok(StepResult { seat, phase: self.phase, reward: 0.0, done: self.phase == GamePhase::MatchEnd })
    }

    fn step_select_career(&mut self, seat: usize, career_id: i64) -> GlobalResult<()> {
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
        Ok(())
    }

    fn step_select_daoyun(&mut self, seat: usize, choice_index: usize) -> GlobalResult<()> {
        if choice_index >= 5 && self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM {
            return Err(GlobalError::IllegalAction("daoyun has at most five slots".into()));
        }
        let s = &mut self.seats[seat];
        let Some(&picked) = s.daoyun_candidates.get(choice_index) else {
            return Err(GlobalError::IllegalAction("daoyun choice out of range".into()));
        };
        if picked == 27 {
            if self.pools.get(seat).and_then(|p| p.as_ref()).is_none() {
                return Err(GlobalError::Unmodeled("daoyun draw needs an attached card pool".into()));
            }
        } else if self.cards.is_none() {
            return Err(GlobalError::Unmodeled("daoyun grant needs an attached card table".into()));
        }
        let immediate = std::mem::take(&mut s.daoyun_immediate);
        let extra = std::mem::take(&mut s.daoyun_from_refine);
        if extra { s.extra_daoyun_picks += 1; }
        s.selected_daoyun.push(picked);
        s.dao_yun = picked;
        s.daoyun_candidates.clear();
        if picked == 27 {
            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                let sect = self.seats[seat].profile.character_id / 1_000_000;
                let (career, level) = (self.seats[seat].career_id, self.seats[seat].level);
                let drawn = pool.ordinary(sect, career, level);
                self.seats[seat].grant_daoyun(drawn);
            }
        } else if let Some(table) = &self.cards {
            if !immediate && table.realm(picked) > self.seats[seat].level {
                let s = &mut self.seats[seat];
                if extra && self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM {
                    let realm = table.realm(picked);
                    s.xian_mo.daoyun_pending.retain(|&old| {
                        if table.realm(old) != realm { return true; }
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
        if !extra && self.round == 15 && self.seats[seat].xian_mo.held().contains(&4043)
            && !self.seats[seat].xian_mo.refresh_daoyun_converted
        {
            self.seats[seat].chance += self.seats[seat].xian_mo.refresh_daoyun_remaining;
            self.seats[seat].xian_mo.refresh_daoyun_remaining = 0;
            self.seats[seat].xian_mo.refresh_daoyun_converted = true;
            self.seats[seat].sync_daoyun_charges();
        }
        Ok(())
    }

    fn step_select_sword_effect(
        &mut self,
        seat: usize,
        talent_id: i64,
        choice_index: usize,
    ) -> GlobalResult<()> {
        let options = crate::offers::sword_effects(talent_id);
        let variant = options.get(choice_index).copied().ok_or_else(|| {
            GlobalError::IllegalAction("sword effect choice out of range".into())
        })?;
        if self.talents.is_none() {
            return Err(GlobalError::Unmodeled("sword effect needs an attached talent table".into()));
        }
        let s = &mut self.seats[seat];
        let slot = s.talents.iter_mut()
            .find(|id| **id == talent_id || options.contains(id))
            .ok_or_else(|| GlobalError::IllegalAction("sword effect requires a held 93-96 talent".into()))?;
        let recorded = s.sword_embryo_choices.iter().any(|&(t, _)| t == talent_id);
        if (*slot != talent_id || recorded) && !s.xian_mo.sword_repick_armed {
            return Err(GlobalError::IllegalAction("sword effect already selected".into()));
        }
        if !recorded {
            if let Some(previous) = options.iter().position(|&id| id == *slot) {
                s.sword_embryo_choices.push((talent_id, previous));
            }
        }
        *slot = variant;
        self.record_sword_effect(seat, talent_id, choice_index);
        Ok(())
    }

    fn step_fuse_memory(&mut self, seat: usize, first: usize, second: usize) -> GlobalResult<()> {
        let Some(table) = &self.talents else {
            return Err(GlobalError::Unmodeled("memory fuse needs an attached talent table".into()));
        };
        let s = &mut self.seats[seat];
        if first == second || first >= s.hand.len() || second >= s.hand.len() {
            return Err(GlobalError::IllegalAction("memory fuse invalid indices".into()));
        }
        let (a, b) = (s.hand[first], s.hand[second]);
        let (low, high) = if crate::cards::card_star(a) == 1 && crate::cards::card_star(b) == 2 {
            (a, b)
        } else if crate::cards::card_star(b) == 1 && crate::cards::card_star(a) == 2 {
            (b, a)
        } else {
            return Err(GlobalError::IllegalAction("memory fuse needs tier-1 and tier-2".into()));
        };
        if crate::cards::base_id(low) != crate::cards::base_id(high) {
            return Err(GlobalError::IllegalAction("memory fuse needs the same card".into()));
        }
        let cards = self.cards.as_ref().ok_or_else(|| {
            GlobalError::Unmodeled("memory fuse needs an attached card table".into())
        })?;
        if !crate::cards::hand_fuse_valid(cards, high) || !crate::cards::hand_fuse_valid(cards, b) {
            return Err(GlobalError::IllegalAction("ineligible memory fusion pair".into()));
        }
        let has186 = table.held_has_talent_id(&s.talents, 186);
        let has_strategy = |id| s.xian_mo.strategies.iter().any(|entry| entry.selected == id);
        let (has23078, has30022) = (has_strategy(23078), has_strategy(30022));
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
            return Err(GlobalError::IllegalAction("memory fuse unavailable (talent or physique)".into()));
        }
        s.hand[second] = crate::cards::base_id(low) + 20_000;
        s.hand.remove(first);
        s.exp += 1;
        self.fuse_study_hook(seat)
    }

    fn validate_bottle_slot(&self, seat: usize, slot: usize, expect_empty: bool) -> GlobalResult<()> {
        let s = &self.seats[seat];
        if slot >= 3 {
            return Err(GlobalError::IllegalAction("bottle slot index out of range (must be 0..3)".into()));
        }
        if expect_empty && s.bottle_cards[slot] != 0 {
            return Err(GlobalError::IllegalAction("bottle slot already occupied".into()));
        }
        if !expect_empty && s.bottle_cards[slot] == 0 {
            return Err(GlobalError::IllegalAction("bottle slot is empty".into()));
        }
        let Some(table) = &self.talents else {
            return Err(GlobalError::Unmodeled("jade bottle needs an attached talent table".into()));
        };
        if !table.held_has_talent_id(&s.talents, 199) {
            return Err(GlobalError::IllegalAction("five elements jade bottle requires talent 199".into()));
        }
        Ok(())
    }

    fn step_put_in_bottle(&mut self, seat: usize, hand_index: usize, slot: usize) -> GlobalResult<()> {
        self.validate_bottle_slot(seat, slot, true)?;
        let s = &mut self.seats[seat];
        if hand_index >= s.hand.len() {
            return Err(GlobalError::IllegalAction("bottle hand_index out of range".into()));
        }
        let card = s.hand.remove(hand_index);
        s.bottle_cards[slot] = card;
        s.exp += 1;
        Ok(())
    }

    fn step_take_out_bottle(&mut self, seat: usize, slot: usize) -> GlobalResult<()> {
        self.validate_bottle_slot(seat, slot, false)?;
        let s = &mut self.seats[seat];
        let card = s.bottle_cards[slot];
        s.bottle_cards[slot] = 0;
        s.hand.push(card);
        s.exp -= 1;
        Ok(())
    }

    fn step_refine_product(
        &mut self,
        seat: usize,
        hand_index: usize,
        result: Option<RefineResult>,
    ) -> GlobalResult<()> {
        let Some(table) = self.cards.clone() else {
            return Err(GlobalError::Unmodeled("refine-product needs an attached card table".into()));
        };
        let s = &self.seats[seat];
        let Some(&card) = s.hand.get(hand_index) else {
            return Err(GlobalError::IllegalAction("refine-product hand index out of range".into()));
        };
        if table.card_type(card) != crate::cards::CARD_TYPE_REFINE {
            return Err(GlobalError::IllegalAction(format!("card {card} is not a refine product")));
        }
        let effect = self.resolve_refine_result(seat, &table, card, result)?;
        let extra_menu = if crate::cards::daoyun_premonitions(&table, card) > 0 {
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
        self.seats[seat].hand.remove(hand_index);
        self.apply_refine_product_card_effects(seat, &table, card);
        self.apply_refine_product_growth_and_fruit(seat, &table, card, extra_menu);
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
        if let Some((thresh, bonus, base)) = crate::cards::storm_splash(&table, card) {
            for other in &mut self.seats {
                if !other.eliminated && other.life > 0 && other.life < thresh {
                    other.life += bonus;
                }
            }
            self.seats[seat].life += base;
        }
        self.apply_shared_refine_hooks(seat, card);
        Ok(())
    }

    fn apply_refine_product_card_effects(
        &mut self,
        seat: usize,
        table: &crate::cards::CardTable,
        card: i64,
    ) {
        let s = &mut self.seats[seat];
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
            let seed = stream_seed(self.config.seed, seat, self.round, "refine-upgrades");
            upgrade_random_owned(s, seed, upgrades as usize, |c| crate::cards::is_random_upgrade_target(table, c), None);
        }
    }

    fn apply_refine_product_growth_and_fruit(
        &mut self,
        seat: usize,
        table: &crate::cards::CardTable,
        card: i64,
        extra_menu: Option<Vec<i64>>,
    ) {
        let s = &mut self.seats[seat];
        let (times, mutate_pct) = crate::cards::growth_water(table, card);
        if times > 0 {
            for c in &mut s.hand {
                for _ in 0..times {
                    if crate::cards::is_lingzhi_growing(table, *c) && table.contains(*c + 10_000) {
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
        let (life_cost, exp_cost, demon_draws) = crate::cards::demon_fruit_params(table, card);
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
    }

    fn step_refine(&mut self, seat: usize, hand_index: usize) -> GlobalResult<()> {
        let Some(table) = &self.cards else {
            return Err(GlobalError::Unmodeled("refine needs an attached card table".into()));
        };
        let s = &mut self.seats[seat];
        let Some(&card) = s.hand.get(hand_index) else {
            return Err(GlobalError::IllegalAction("refine hand index out of range".into()));
        };
        if !crate::cards::is_refinable_normal(table, card) {
            return Err(GlobalError::IllegalAction(format!("card {card} is not refinable")));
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
                self.seats[seat].fanqu_skipped_exp += 1;
            }
            None => self.seats[seat].exp += crate::cards::refine_exp_gain(card),
        }
        Ok(())
    }

    fn step_replace_action(
        &mut self,
        seat: usize,
        hand_index: usize,
        receipt: Option<(i64, ReplaceSource)>,
        require_treasure_map: bool,
    ) -> GlobalResult<()> {
        if require_treasure_map
            && !self.seats[seat].hand.get(hand_index)
                .is_some_and(|&id| crate::cards::base_id(id) == 99_000_004)
        {
            return Err(GlobalError::IllegalAction("not a treasure map".into()));
        }
        let before = self.seats[seat].life;
        self.step_replace(seat, hand_index, receipt)?;
        self.trigger_life_loss_since(seat, before);
        Ok(())
    }

    fn step_upgrade(&mut self, seat: usize, hand_index: usize, grid_index: usize) -> GlobalResult<()> {
        let Some(table) = &self.cards else {
            return Err(GlobalError::Unmodeled("upgrade needs an attached card table".into()));
        };
        let s = &mut self.seats[seat];
        let Some(&card) = s.hand.get(hand_index) else {
            return Err(GlobalError::IllegalAction("upgrade hand index out of range".into()));
        };
        let target = s.grid.get(grid_index).copied().unwrap_or(0);
        if !crate::cards::fuse_game_valid(table, target)
            || !crate::policy::deployable(table, target)
            || (target != card && !crate::cards::material_pair(table, card, target))
        {
            return Err(GlobalError::IllegalAction(format!("card {card} cannot upgrade into grid")));
        }
        s.hand.remove(hand_index);
        self.fuse_into_grid(seat, grid_index);
        self.fuse_study_hook(seat)
    }

    fn step_move_to_grid(&mut self, seat: usize, hand_index: usize, grid_index: usize) -> GlobalResult<()> {
        let s = &self.seats[seat];
        if hand_index >= s.hand.len() || grid_index >= s.grid.len() {
            return Err(GlobalError::IllegalAction("move-to-grid index out of range".into()));
        }
        if crate::cards::upgrade_material(s.hand[hand_index]) {
            return Err(GlobalError::IllegalAction("upgrade material cannot be deployed".into()));
        }
        let displaced = s.grid[grid_index];
        if self.cards.as_ref().is_some_and(|cards| {
            cards.is_limited(s.hand[hand_index]) && !cards.is_limited(displaced)
                && s.grid.iter().filter(|&&c| cards.is_limited(c)).count() >= self.limited_deck_cap(seat)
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
            if displaced != 0 { s.hand.push(displaced); }
            s.grid[grid_index] = card;
            self.check_deck_limit(seat);
        }
        Ok(())
    }

    fn step_move_to_hand(&mut self, seat: usize, grid_index: usize) -> GlobalResult<()> {
        let s = &mut self.seats[seat];
        if grid_index >= s.grid.len() || s.grid[grid_index] == 0 {
            return Err(GlobalError::IllegalAction("move-to-hand on empty grid slot".into()));
        }
        let card = s.grid[grid_index];
        let returned = match self.cards.as_ref().and_then(|table| table.get(card)) {
            Some(info) if info.subcategory == crate::cards::TRANSFER => info.linkage_id.ok_or_else(|| {
                GlobalError::Unmodeled(format!("missing transfer partner for {card}"))
            })?,
            _ => card,
        };
        s.grid[grid_index] = 0;
        s.hand.push(returned);
        Ok(())
    }

    fn step_swap_grid(&mut self, seat: usize, first: usize, second: usize) -> GlobalResult<()> {
        let s = &mut self.seats[seat];
        if first >= s.grid.len() || second >= s.grid.len() || first == second || s.grid[first] == 0 {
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
        Ok(())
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
