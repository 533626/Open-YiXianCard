//! Opening pools and selection windows for daoyun, talents and XianMo.

use crate::global_env::{
    stream_seed, GamePhase, GlobalAction, GlobalError, GlobalResult, MatchState, SeatPlan,
    TalentChoiceRecord, XianMoCardPickRecord, SEAT_COUNT, XIAN_MO_SEASON_MECHANISM,
};

impl MatchState {
    pub(in crate::global_env) fn init_innate(
        player: &mut crate::global_env::SeatState, talent: i64, seed: u64, seat: usize, round: u32,
    ) {
        use crate::talents::INNATE_MARKS;
        let mark = if talent == 109 {
            let n = stream_seed(seed, seat, round, "innate") % INNATE_MARKS.len() as u64;
            &INNATE_MARKS[n as usize]
        } else if let Some(mark) = INNATE_MARKS.iter().find(|(_, id)| *id == talent) {
            mark
        } else {
            return;
        };
        player.innate_element = Some(mark.0.into());
    }

    fn personal_swords(pool: &crate::card_pool::CardPool, sect: i64) -> Vec<i64> {
        // 189/190 teach ordinary swords, not arbitrary hidden, seasonal or
        // other players' cards from CardConfig. Learning never spends stock.
        pool.entries.iter()
            .filter(|e| e.sect == Some(sect) && e.min_realm >= 3 && e.name.contains('剑'))
            .map(|e| e.card_id)
            .collect()
    }

    pub(in crate::global_env) fn init_swords(
        player: &mut crate::global_env::SeatState, cards: &crate::cards::CardTable,
        seed: u64, seat: usize, pool: Option<&crate::card_pool::CardPool>,
    ) {
        let sect = player.profile.character_id / 1_000_000;
        let swords = match pool {
            Some(p) => Self::personal_swords(p, sect),
            None => cards.star1_ids_where(|c| {
                !c.hidden && c.subcategory == 0 && c.owner.is_none() && c.sect == Some(sect) && c.name.contains('剑')
            }),
        };
        for (i, slot) in player.wujian_cards.iter_mut().enumerate() {
            let level = 3 + i as i64;
            let mut eligible: Vec<_> = swords.iter().copied()
                .filter(|&id| cards.realm(id) == level).collect();
            // A HashMap's iteration order must never select a different sword on replay.
            eligible.sort_unstable();
            if !eligible.is_empty() {
                let roll = stream_seed(seed, seat, level as u32, "wujian");
                *slot = eligible[roll as usize % eligible.len()];
                player.xian_mo.wujian_learned.push(*slot);
            }
        }
    }

    pub(in crate::global_env) fn offer_sword(&mut self, seat: usize, count: usize) {
        let Some(pool) = self.pools[seat].as_ref() else { return };
        let s = &mut self.seats[seat];
        let mut swords = Self::personal_swords(pool, s.profile.character_id / 1_000_000);
        swords.retain(|id| !s.xian_mo.wujian_learned.contains(id));
        let mut rng = crate::offers::OfferRng::new(stream_seed(
            self.config.seed, seat, self.round, "wujian_record",
        ));
        let candidates = rng.sample_without_replacement(&swords, count);
        if !candidates.is_empty() {
            crate::xian_mo::open_static_pick(&mut s.xian_mo, 190, candidates);
        }
    }

    /// Attach the shared original-game tables and deal the opening:
    /// 5 sect draws at realm 1 plus the character opening talent
    /// (CharacterConfig.talents[0]) and its first-round extra draws.
    /// Fixed opening grants are separate from the pooled draws.
    pub fn attach(&mut self, tables: &mut crate::tables::EnvTables) -> GlobalResult<()> {
        tables.warm_season(self.config.season_mechanism)?;
        self.attach_warmed(tables)
    }

    /// Parallel-safe variant of [`Self::attach`] requiring `tables.warm_season(season)` first.
    pub fn attach_warmed(&mut self, tables: &crate::tables::EnvTables) -> GlobalResult<()> {
        self.cards = Some(std::sync::Arc::clone(&tables.cards));
        self.talents = Some(std::sync::Arc::clone(&tables.talents));
        self.levels = std::sync::Arc::clone(&tables.levels);
        let season = self.config.season_mechanism;
        let offers = tables.cached_offers(season).ok_or_else(|| {
            GlobalError::InvalidConfig(format!("season {season} offers not warmed"))
        })?;
        self.offers = Some(std::sync::Arc::clone(offers));
        self.card_traits = std::sync::Arc::clone(&tables.card_traits);
        if season == XIAN_MO_SEASON_MECHANISM {
            self.xianmo = Some(std::sync::Arc::clone(&tables.xianmo));
        }
        let tpl = tables.cached_pool_template(season).ok_or_else(|| {
            GlobalError::InvalidConfig(format!("season {season} pool template not warmed"))
        })?;
        let mut pools = Vec::with_capacity(SEAT_COUNT);
        let mut pool_templates = Vec::with_capacity(SEAT_COUNT);
        for seat in 0..SEAT_COUNT {
            let character = self.seats[seat].profile.character_id;
            let seed = stream_seed(self.config.seed, seat, 0, "pool");
            let pool = tables.cached_pool_for_season(character, seed, season).ok_or_else(|| {
                GlobalError::InvalidConfig(format!("season {season} pool not warmed"))
            })?;
            pools.push(Some(pool));
            pool_templates.push(Some(std::sync::Arc::clone(&tpl)));
        }
        self.pools = pools;
        self.pool_templates = pool_templates;
        if season == XIAN_MO_SEASON_MECHANISM {
            let xianmo = self.xianmo.clone().ok_or_else(|| {
                GlobalError::Unmodeled("season 10 needs attached xianmo tables".into())
            })?;
            let mut rng = crate::offers::OfferRng::new(stream_seed(
                self.config.seed,
                0,
                0,
                "xianmo-schedule",
            ));
            let shared_schedule = crate::xian_mo::sample_schedule(&xianmo, &mut rng)?;
            for seat in &mut self.seats {
                seat.xian_mo.npc_display = shared_schedule.clone();
            }
        }
        for seat in 0..SEAT_COUNT {
            let character = self.seats[seat].profile.character_id;
            let sect = character / 1_000_000;
            if let Some(cap) = self.seats[seat].profile.natural_physique_limit(self.round) {
                self.seats[seat].perms.entry(crate::global_env::PHYSIQUE_LIMIT.into()).or_insert(cap);
            }
            let opening = self
                .offers
                .as_ref()
                .and_then(|o| o.opening_talent(character));
            if let Some(opening) = opening {
                self.seats[seat].talents.push(opening);
                if let Some(t) = self.talents.as_ref() {
                    let (_de, _dc, dh, _dp) = crate::talents::immediate_gains(t, opening);
                    if dh != 0 {
                        self.seats[seat].extra_max_hp += dh;
                    }
                    // The opening deal does not pass through settle_round.
                    if self.round == 1 {
                        self.seats[seat].chance += crate::talents::per_round_effects(t, &[opening]).odd_chance;
                    }
                }
            }
            let extra = self
                .talents
                .as_ref()
                .map(|t| crate::talents::first_round_extra_draws(t, &self.seats[seat].talents))
                .unwrap_or(0);
            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                pool.unlock(sect, None, 1);
                let is_physique = |cid| tables.cards.get(cid).is_some_and(|card| card.physique > 0.0);
                for draw in 0..5 + extra {
                    let guaranteed = if draw == 4 && opening == Some(170)
                        && !self.seats[seat].hand.iter().copied().any(is_physique)
                    {
                        pool.draw_filtered(Some(sect), None, 1, is_physique)
                    } else {
                        None
                    };
                    let draw = guaranteed.or_else(|| pool.draw(Some(sect), None, 1));
                    self.seats[seat].hand.push(draw.unwrap_or(-1));
                }
            }
            // The opening talent belongs to the character in both modes.
            // Fixed cards and learned sword IDs never consume natural draw slots.
            if let Some(tid) = opening {
                let s = &mut self.seats[seat];
                Self::init_innate(s, tid, self.config.seed, seat, self.round);
                if tid == 189 {
                    Self::init_swords(s, &tables.cards, self.config.seed, seat, self.pools[seat].as_ref());
                }
                if tid == 18 {
                    s.first_replace_free = true;
                }
                if let Some(id) = crate::talents::opening_card(&tables.talents, tid) {
                    s.hand.push(id);
                }
            }
            if let Some(114) = opening {
                self.seats[seat].blood_damage_counter = self
                    .talents
                    .as_ref()
                    .and_then(|t| t.get(114))
                    .and_then(|t| t.other_params.get(1))
                    .copied()
                    .ok_or_else(|| GlobalError::Unmodeled("missing 114 initial count".into()))?;
            }
            let hand = self.seats[seat].hand.clone();
            let grid = self.seats[seat].grid.clone();
            self.seats[seat].xian_mo.note_seen(&hand, &grid);
        }
        self.phase = GamePhase::Arrange;
        self.xianmo_round_start()?;
        Ok(())
    }

    /// Materialize the menu before the policy receives its observation.
    pub(in crate::global_env) fn daoyun_offer(
        &self, seat: usize, rng: &mut crate::offers::OfferRng, regular: bool,
    ) -> Option<Vec<i64>> {
        let pool = self.pools.get(seat)?.as_ref()?;
        let player = &self.seats[seat];
        let seen = (regular && self.round == 15 && self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM)
            .then_some(&player.xian_mo.seen_base_cards);
        // 39001 rotates the physical pile, not the seasonal DaoYun catalog.
        let entries = if player.xian_mo.wanxiang_rotated {
            self.pool_templates.get(seat).and_then(Option::as_deref).unwrap_or(&pool.entries)
        } else {
            &pool.entries
        };
        let mut menu = crate::offers::sample_daoyun_for_season(
            entries, player.profile.character_id, player.career_id, self.config.season_mechanism, seen, rng,
        );
        if let (Some(xm), Some(cards)) = (&self.xianmo, &self.cards) {
            let guaranteed = crate::xian_mo::foreseen_daoyun(&player.xian_mo.held(), xm);
            for &card in &guaranteed {
                if menu.contains(&card) {
                    continue;
                }
                let free = |id: &i64| *id != 27 && !guaranteed.contains(id);
                let group = cards.realm(card).max(4);
                let slot = menu.iter().position(|id| free(id) && cards.realm(*id).max(4) == group)
                    .or_else(|| menu.iter().position(free));
                if let Some(i) = slot {
                    menu[i] = card;
                } else if menu.len() < 5 {
                    menu.push(card);
                }
            }
            if !guaranteed.is_empty() {
                menu[1..].sort_by_key(|id| cards.realm(*id));
            }
        }
        Some(menu)
    }

    /// Generate pending selection windows for the current round
    /// (career needs no generation; daoyun at R4/R15, talent on
    /// breakthrough). Idempotent: existing candidates are kept.
    pub fn ensure_windows(&mut self) {
        self.ensure_windows_for(0..SEAT_COUNT);
    }

    /// Refresh only the owners whose payments can open a menu.
    pub fn ensure_windows_for(&mut self, seats: impl Iterator<Item = usize>) {
        let Some(offers) = self.offers.clone() else {
            return;
        };
        for seat in seats {
            if self.seats[seat].eliminated {
                continue;
            }
            let regular_picks = self.seats[seat].selected_daoyun.len()
                .saturating_sub(self.seats[seat].extra_daoyun_picks);
            if ((self.round == 4 && regular_picks == 0)
                || (self.round == 15 && regular_picks < 2))
                && self.seats[seat].dao_yun != 0
            {
                self.seats[seat].dao_yun = 0;
            }
            if ((self.round == 4 && regular_picks == 0)
                || (self.round == 15 && regular_picks < 2))
                && self.seats[seat].dao_yun == 0
                && self.seats[seat].daoyun_candidates.is_empty()
            {
                let mut rng = crate::offers::OfferRng::new(stream_seed(
                    self.config.seed, seat, self.round, "daoyun",
                ));
                if let Some(menu) = self.daoyun_offer(seat, &mut rng, true) {
                    self.seats[seat].daoyun_candidates = menu;
                }
            }
            if !self.levels.is_empty()
                && self.seats[seat].talent_candidates.is_empty()
                && self.breakthrough_shortfall(&self.seats[seat], self.round) == Some(0)
            {
                let level_to = self.seats[seat].level + 1;
                let mut rng = crate::offers::OfferRng::new(stream_seed(
                    self.config.seed,
                    seat,
                    self.round,
                    &format!("talent:{level_to}"),
                ));
                let character = self.seats[seat].profile.character_id;
                self.seats[seat].talent_candidates =
                    crate::offers::sample_talent(&offers, character, level_to, &mut rng);
                if !self.seats[seat].talent_candidates.is_empty() {
                    self.apply_mandatory_talents(seat);
                }
            }
        }
    }

    pub(in crate::global_env) fn resolved_mandatory_talents(&self, seat: usize) -> Vec<i64> {
        let s = &self.seats[seat];
        let mut candidates = s.talent_candidates.clone();
        if candidates.is_empty() {
            return candidates;
        }
        let resonance = s.resonance_talent();
        let native = self.offers.as_ref()
            .and_then(|pools| pools.character_talents.get(&s.profile.character_id))
            .and_then(|talents| talents.get(s.level as usize))
            .copied();
        if let Some(tables) = &self.xianmo {
            let level_to = s.level + 1;
            crate::xian_mo::ensure_talent_candidates_with_resonance(
                &mut candidates,
                &s.xian_mo.held(),
                &s.talents,
                tables,
                &s.xian_mo.counters,
                level_to,
                self.offers.as_deref(),
                resonance,
                native,
            );
        } else if let Some(target) = resonance {
            if !candidates.contains(&target) {
                if let Some(slot) = candidates.iter_mut().rev().find(|t| {
                    Some(**t) != native && !crate::offers::sword_effects(**t % 10_000).contains(*t)
                }) {
                    *slot = target;
                }
            }
        }
        candidates
    }

    pub(in crate::global_env) fn apply_mandatory_talents(&mut self, seat: usize) {
        if !self.seats[seat].talent_candidates.is_empty() {
            self.seats[seat].talent_candidates = self.resolved_mandatory_talents(seat);
        }
    }

    /// Spend the requested charges once per plan, not on every subsequent
    /// breakthrough that the automatic loop may unlock in the same round.
    pub(super) fn refresh_planned_talents(&mut self, seat: usize, plan: &SeatPlan, invalid: &mut usize) {
        let count = plan.talent_refreshes.unwrap_or(0);
        if count == 0 || self.seats[seat].eliminated || self.phase == GamePhase::MatchEnd {
            return;
        }
        let remaining = self.seats[seat].xian_mo.refresh_talent_remaining.max(0) as usize;
        if count > remaining {
            self.note_invalid(invalid, seat, "talentRefreshes", None, "insufficient talent refreshes");
            return;
        }
        if self.seats[seat].talent_candidates.is_empty() {
            self.ensure_windows_for(std::iter::once(seat));
        }
        let previous = self.phase;
        self.phase = GamePhase::TalentSelect;
        for _ in 0..count {
            if let Err(error) = self.step(seat, GlobalAction::RefreshTalentOffer) {
                self.note_invalid(invalid, seat, "talentRefreshes", None, error.to_string());
                break;
            }
        }
        self.phase = previous;
    }

    pub(super) fn apply_planned_fzjx(&mut self, seat: usize, plan: &SeatPlan, invalid: &mut usize) {
        if plan.fzjx_careers.is_empty() || self.invalid_events.iter().any(|e| {
            e.seat == seat && e.wave == self.invalid_wave && e.field == "fzjxCareers"
        }) {
            return;
        }
        while let Some(level) = self.seats[seat].pending_fzjx_levels.first() {
            let Some(&career_id) = plan.fzjx_careers.get(level) else { break };
            if self.seats[seat].career_id.is_none() {
                break;
            }
            let previous = self.phase;
            self.phase = GamePhase::Arrange;
            let result = self.step(seat, GlobalAction::SelectCareer { career_id });
            self.phase = previous;
            if let Err(error) = result {
                self.note_invalid(invalid, seat, "fzjxCareers", Some(career_id), error.to_string());
                break;
            }
        }
    }

    pub(super) fn seat_talent_window(
        &mut self,
        seat: usize,
        plan: &SeatPlan,
        invalid: &mut usize,
        choices_out: &mut Vec<TalentChoiceRecord>,
        initial_choice: Option<usize>,
    ) {
        self.seat_talent_window_with_defer(seat, plan, invalid, choices_out, initial_choice, true);
    }

    pub(super) fn seat_talent_window_with_defer(
        &mut self,
        seat: usize,
        plan: &SeatPlan,
        invalid: &mut usize,
        choices_out: &mut Vec<TalentChoiceRecord>,
        mut initial_choice: Option<usize>,
        allow_defer: bool,
    ) {
        if self.phase != GamePhase::MatchEnd {
            self.phase = GamePhase::TalentSelect;
        }
        for _ in 0..4 {
            if self.seats[seat].eliminated || self.phase == GamePhase::MatchEnd {
                break;
            }
            if self.seats[seat].talent_candidates.is_empty() {
                self.ensure_windows_for(std::iter::once(seat));
            }
            if self.seats[seat].talent_candidates.is_empty() {
                break;
            }
            self.apply_mandatory_talents(seat);
            let candidates = self.seats[seat].talent_candidates.clone();
            let explicit = initial_choice.take();
            if allow_defer && plan.defer_talent_select && explicit.is_none() {
                break;
            }
            let rank = if plan.talent_rank.is_empty() {
                &self.pending_talent_ranks[seat]
            } else {
                &plan.talent_rank
            };
            let choice = if let Some(index) = explicit {
                index.min(candidates.len() - 1)
            } else if !rank.is_empty() {
                candidates
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, c)| {
                        rank.iter()
                            .position(|r| r == *c)
                            .unwrap_or(usize::MAX)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            } else {
                plan.talent_choice.unwrap_or(0).min(candidates.len() - 1)
            };
            match self.step(
                seat,
                GlobalAction::SelectTalent {
                    choice_index: choice,
                },
            ) {
                Ok(_) => {
                    choices_out.push(TalentChoiceRecord {
                        seat,
                        chosen: candidates[choice],
                        candidates,
                    });
                    self.apply_planned_fzjx(seat, plan, invalid);
                    if self.seats[seat].xian_mo.pending_card_pick.is_some() {
                        self.phase = GamePhase::Arrange;
                        self.drain_card_picks(seat, plan, invalid);
                        self.phase = GamePhase::TalentSelect;
                    }
                }
                Err(e) => {
                    self.note_invalid(
                        invalid,
                        seat,
                        "talentChoice",
                        Some(candidates[choice]),
                        e.to_string(),
                    );
                    break;
                }
            }
        }
        if self.phase != GamePhase::MatchEnd {
            self.phase = GamePhase::Arrange;
        }
    }

    pub(super) fn talent_window(
        &mut self,
        plans: &[SeatPlan],
        invalid: &mut usize,
        choices_out: &mut Vec<TalentChoiceRecord>,
        initial_window: bool,
    ) {
        self.talent_window_with_defer(plans, invalid, choices_out, initial_window, true);
    }

    pub(super) fn talent_window_with_defer(
        &mut self,
        plans: &[SeatPlan],
        invalid: &mut usize,
        choices_out: &mut Vec<TalentChoiceRecord>,
        initial_window: bool,
        allow_defer: bool,
    ) {
        for seat in 0..SEAT_COUNT {
            let choice = if initial_window && !self.seats[seat].talent_candidates.is_empty() {
                plans[seat].talent_choice
            } else {
                None
            };
            self.seat_talent_window_with_defer(
                seat,
                &plans[seat],
                invalid,
                choices_out,
                choice,
                allow_defer,
            );
        }
    }

    pub(super) fn drain_card_picks(&mut self, seat: usize, plan: &SeatPlan, invalid: &mut usize) {
        while let Some(pending) = &self.seats[seat].xian_mo.pending_card_pick {
            let choice = self.pending_pick_indices[seat].pop_front().unwrap_or_else(|| {
                let rank = if plan.xianmo_card_rank.is_empty() {
                    &self.pending_xianmo_card_ranks[seat]
                } else {
                    &plan.xianmo_card_rank
                };
                rank.iter()
                    .find_map(|id| pending.choices().position(|candidate| candidate == *id))
                    .unwrap_or(0)
            });
            let record = XianMoCardPickRecord {
                seat,
                strategy_id: pending.strategy_id,
                chosen: pending.candidates.get(choice).copied().unwrap_or(0),
                candidates: pending.candidates.clone(),
            };
            if let Err(e) = self.step(seat, GlobalAction::PickXianMoCard { choice_index: choice })
            {
                self.note_invalid(invalid, seat, "xianmoCardPicks", Some(record.chosen), e.to_string());
                return;
            }
            self.pending_round_card_picks.push(record);
        }
    }

    pub(super) fn select_xianmo_windows(&mut self, plans: &[SeatPlan], invalid: &mut usize) {
        if self.config.season_mechanism != XIAN_MO_SEASON_MECHANISM {
            return;
        }
        for seat in 0..SEAT_COUNT {
            if self.seats[seat].eliminated {
                continue;
            }
            let Some(pending) = self.seats[seat]
                .xian_mo
                .pending_round(self.round)
                .cloned()
            else {
                continue;
            };
            let suan_ni = self.seats[seat]
                .xian_mo
                .suan_ni
                .as_ref()
                .is_some_and(|suan| suan.id == self.round as i64);
            let requested = plans[seat].xianmo_choice;
            if suan_ni && requested.is_none() {
                continue;
            }
            if let Some(choice_index) = requested {
                let raw = pending
                    .pendings
                    .get(choice_index)
                    .copied()
                    .unwrap_or(choice_index as i64);
                match self.step(seat, GlobalAction::SelectXianMo { choice_index }) {
                    Ok(_) => continue,
                    Err(e @ GlobalError::Unmodeled(_)) => {
                        self.note_invalid(invalid, seat, "xianmoChoice", Some(raw), e.to_string());
                    }
                    Err(e) => {
                        self.note_invalid(invalid, seat, "xianmoChoice", Some(raw), e.to_string());
                        continue;
                    }
                }
            }

            if suan_ni {
                continue;
            }
            let skip_index = pending
                .pendings
                .iter()
                .position(|&id| crate::xian_mo::is_skip_strategy(id));
            let mut selected = false;
            for (choice_index, &strategy_id) in pending.pendings.iter().enumerate() {
                if Some(choice_index) == requested
                    || crate::xian_mo::is_skip_strategy(strategy_id)
                {
                    continue;
                }
                if self
                    .step(seat, GlobalAction::SelectXianMo { choice_index })
                    .is_ok()
                {
                    selected = true;
                    break;
                }
            }
            if !selected {
                if let Some(choice_index) = skip_index {
                    let _ = self.step(seat, GlobalAction::SelectXianMo { choice_index });
                }
            }
        }
    }
}
