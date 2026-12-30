//! Battle life settlement, life costs and their downstream effects.

use crate::global_env::{
    stream_seed, GamePhase, GlobalError, GlobalResult, MatchState, XIAN_MO_SEASON_MECHANISM,
};

impl MatchState {
    /// In normal games use the engine's unmodified debit. Preserve the
    /// separate seasonal fallback for historical trajectories.
    /// Fallback for battles the engine could not settle; prefer
    /// [`Self::apply_exact_battle_loss`] with the summary's life ends.
    /// Returns the dealt damage.
    pub fn apply_battle_outcome(
        &mut self,
        seat: usize,
        won: bool,
        hp_delta_abs: f64,
        round: u32,
        winner: Option<usize>,
    ) -> GlobalResult<i64> {
        if won {
            if let Some(s) = self.seats.get_mut(seat) {
                Self::take_red_guard(s);
            }
            return Ok(0);
        }
        let mut damage = if self.config.season_mechanism == crate::global_env::NO_SEASON_MECHANISM {
            yixian_engine::replay::LifeSettleDetail::base_for_normal_round(
                round as i64, hp_delta_abs as i64,
            )
        } else {
            let cap = (1.5 * round as f64 + 7.0).floor() as i64;
            ((1.44 + 0.1159 * hp_delta_abs + 1.071 * round as f64).round() as i64)
                .clamp(1, cap.max(1))
        };
        if let Some(w) = winner {
            if self
                .seats
                .get(w)
                .map(|s| s.xian_mo.held().contains(&2011))
                .unwrap_or(false)
            {
                let reduction = self
                    .xianmo
                    .as_ref()
                    .and_then(|t| t.strategy(2011))
                    .and_then(|r| r.other_params.first().copied())
                    .unwrap_or(1);
                if damage >= 1 {
                    damage = (damage - reduction).max(1);
                }
            }
        }
        self.apply_life_damage(seat, damage)?;
        self.apply_talent_result(seat, false, round);
        Ok(damage)
    }

    pub(super) fn apply_talent_result(&mut self, seat: usize, won: bool, round: u32) {
        let s = &mut self.seats[seat];
        if !won {
            if s.xian_mo.held().contains(&23040)
                || (s.talent_resonance_id == Some(12) && round >= 3 && s.talents.contains(&129))
            {
                s.xian_mo.curiosity_cap_bonus += 1;
            }
            if s.talent_resonance_id == Some(49) && round >= 6 {
                s.apply_physique_gain(1, 0);
            }
            if s.talent_resonance_id == Some(97) && s.chance <= 5 {
                s.chance += 2;
            }
        }
        if let Some(table) = &self.talents {
            let enhanced = s.talent_resonance_id == Some(134) && round >= 9;
            if won || (s.talent_resonance_id == Some(134) && s.grid.contains(&0)) {
                if let Some(info) = table.find_by_talent_id(&s.talents, 183) {
                    if let [gain, limit, ..] = info.other_params.as_slice() {
                        if enhanced || s.physique_cap_wins < *limit || s.xian_mo.held().contains(&23062) {
                            s.physique_cap_wins += 1;
                            s.apply_physique_gain(gain + i64::from(enhanced), 0);
                        }
                    }
                }
            }
            let (dc, de, dh) = crate::talents::battle_result_effects(table, &s.talents, won);
            s.chance += dc;
            s.exp += de;
            s.extra_max_hp += dh;
        }
    }

    fn take_red_guard(s: &mut super::SeatState) -> bool {
        if s.talent_resonance_id != Some(27) { return false; }
        let flags = s.resonance_flags.entry("27".into()).or_default();
        let armed = *flags & 1 != 0;
        *flags &= !1;
        armed
    }

    fn take_blood_guard(s: &mut super::SeatState, lethal: bool) -> bool {
        if s.talent_resonance_id != Some(106) { return false; }
        let flags = s.resonance_flags.entry("106".into()).or_default();
        // Bit 1 is a recorded battle trigger. Bit 0 persists once it has been spent.
        if *flags & 1 != 0 || !lethal && *flags & 2 == 0 { return false; }
        *flags = 1;
        true
    }

    pub fn apply_life_damage(&mut self, seat: usize, damage: i64) -> GlobalResult<()> {
        let blood_guard;
        let dealt = {
            let s = self
                .seats
                .get_mut(seat)
                .ok_or(GlobalError::SeatOutOfRange(seat))?;
            if s.eliminated {
                return Ok(());
            }
            let mut dealt = damage.max(0);
            if s.talent_resonance_id == Some(84) && self.round >= 6 && dealt > 0 {
                dealt = (dealt - 2).max(1);
            }
            if let Some(t) = self.talents.as_ref() {
                if dealt > 20 && t.held_has_talent_id(&s.talents, 27) {
                    dealt = 20;
                }
                if dealt > 0 && dealt % 2 == 0 && t.held_has_talent_id(&s.talents, 45) {
                    dealt /= 2;
                }
            }
            if Self::take_red_guard(s) {
                dealt = 0;
                blood_guard = false;
            } else if dealt >= 15
                && !s.jiangsha_used
                && self
                    .talents
                    .as_ref()
                    .map(|t| t.held_has_talent_id(&s.talents, 105))
                    .unwrap_or(false)
            {
                s.jiangsha_used = true;
                dealt = 0;
                blood_guard = false;
            } else {
                blood_guard = Self::take_blood_guard(s, s.life > 0 && dealt >= s.life);
                if blood_guard {
                    dealt = 0;
                }
            }
            s.life -= dealt;
            dealt
        };
        self.life_loss_downstream(seat, dealt, true);
        if blood_guard { self.trigger_blood_loss(seat, 30, true); }
        let lock_reward = {
            let s = &self.seats[seat];
            if s.life > 0 {
                None
            } else if s.life_lock_used {
                self.talents.as_ref().and_then(|t| {
                    (s.talent_resonance_id == Some(131) && s.remaining_life_lock(154) > 0
                        && t.held_has_talent_id(&s.talents, 154))
                        .then(|| crate::talents::life_lock_reward_for(t, &s.talents, 154))
                })
            } else {
                self.talents.as_ref().and_then(|t| {
                    if crate::talents::has_life_lock(t, &s.talents) {
                        Some(crate::talents::life_lock_reward(t, &s.talents))
                    } else {
                        None
                    }
                })
            }
        };
        match lock_reward {
            Some(reward) => {
                if let Some(tid) = crate::talents::life_lock_reward_talent(&reward) {
                    let s = &mut self.seats[seat];
                    if s.remaining_life_lock(tid) > 0 {
                        s.survival_used.push(tid);
                    }
                }
                {
                    let s = &mut self.seats[seat];
                    s.life = 1;
                    s.life_lock_used = true;
                }
                self.apply_life_lock_reward(seat, reward);
            }
            None => self.eliminate_if_dead(seat),
        }
        self.apply_talent_27_low_life_upgrade(seat);
        self.settle_match_end();
        Ok(())
    }

    /// Exact battle loss from the engine's life settlement: absolute end life
    /// (battle-window heals included), engine-verdict flags. Returns the
    /// battle damage actually deducted, for damage counters.
    pub fn apply_exact_battle_loss(
        &mut self,
        seat: usize,
        mut end_life: i64,
        mut actual_dealt: i64,
        mut survival: Option<i64>,
        mut jiangsha: bool,
    ) -> GlobalResult<i64> {
        let spent_in_combat;
        let blood_guard;
        {
            let s = self
                .seats
                .get_mut(seat)
                .ok_or(GlobalError::SeatOutOfRange(seat))?;
            if s.eliminated {
                return Ok(0);
            }
            // Undo only the settlement debit. A prior heal must not reduce
            // that debit, and an in-battle cost is not damage by the winner.
            let temp_life = end_life + actual_dealt;
            spent_in_combat = s.life - temp_life;
            blood_guard = Self::take_blood_guard(s, temp_life > 0 && (end_life <= 0 || survival.is_some()));
            if Self::take_red_guard(s) || blood_guard {
                end_life = temp_life;
                actual_dealt = 0;
                survival = None;
                jiangsha = false;
            }
            s.life = end_life;
            if jiangsha {
                s.jiangsha_used = true;
            }
            if let Some(tid) = survival {
                if tid != 354 && s.remaining_life_lock(tid) > 0 {
                    s.survival_used.push(tid);
                }
                s.life_lock_used = true;
            }
        }
        if spent_in_combat > 0 {
            self.trigger_blood_loss(seat, spent_in_combat, true);
        }
        self.life_loss_downstream(seat, actual_dealt, true);
        if blood_guard { self.trigger_blood_loss(seat, 30, true); }
        // Native replay AI seats consume the lock, but the replay window
        // shows neither the card grant nor its cultivation cost for 65/83.
        if let Some(tid) = survival.filter(|id| {
            !self.seats[seat].replay_ai || !matches!(id, 65 | 83)
        }) {
            let reward = self
                .talents
                .as_ref()
                .map(|t| crate::talents::life_lock_reward_for(t, &self.seats[seat].talents, tid));
            if let Some(reward) = reward {
                self.apply_life_lock_reward(seat, reward);
            }
        } else {
            self.eliminate_if_dead(seat);
        }
        self.apply_talent_27_low_life_upgrade(seat);
        self.apply_talent_result(seat, false, self.round);
        self.settle_match_end();
        Ok(actual_dealt)
    }

    /// Talent 27 (龙瑶金丹专属): after a battle ends, if own life is `<= 20`
    /// for the first time, permanently upgrade 1 random 1-star card in the
    /// deck (prioritizing character-exclusive cards).
    fn apply_talent_27_low_life_upgrade(&mut self, seat: usize) {
        let s = &self.seats[seat];
        let should_fire = !s.eliminated && s.life > 0
            && !s.talent_27_upgraded
            && self.talents.as_ref().is_some_and(|t| {
                t.find_by_talent_id(&s.talents, 27).is_some_and(|info| {
                    s.life <= info.other_params.first().copied().unwrap_or(20)
                })
            });
        if !should_fire {
            return;
        }
        let Some(ct) = &self.cards else { return };
        let char_id = self.seats[seat].profile.character_id;
        let (mut owned_slots, mut other_slots) = (Vec::new(), Vec::new());
        for (idx, &cid) in self.seats[seat].grid.iter().enumerate() {
            let Some(info) = ct.get(cid).filter(|c| {
                cid != 0 && crate::cards::card_star(cid) == 1
                    && ct.contains(cid + 10_000) && !c.no_upgrade
            }) else {
                continue;
            };
            if info.owner == Some(char_id) {
                owned_slots.push(idx);
            } else {
                other_slots.push(idx);
            }
        }
        let choices = if owned_slots.is_empty() { other_slots } else { owned_slots };
        if choices.is_empty() {
            return;
        }
        let roll = super::stream_seed(self.config.seed, seat, self.round, "talent27");
        self.seats[seat].grid[choices[(roll % choices.len() as u64) as usize]] += 10_000;
        self.seats[seat].talent_27_upgraded = true;
    }

    pub(in crate::global_env) fn trigger_life_loss_since(&mut self, seat: usize, before: i64) {
        let lost = before - self.seats[seat].life;
        if lost > 0 {
            self.life_loss_downstream(seat, lost, false);
        }
    }

    pub(in crate::global_env) fn pay_life_cost(&mut self, seat: usize, cost: i64) {
        let before = self.seats[seat].life;
        self.seats[seat].life = (before - cost).max(1);
        self.trigger_life_loss_since(seat, before);
    }

    /// Shared threshold-draw hook (30002 loss / 30008 dealt):
    /// counters retains unspent damage. Only 30008 records the
    /// cumulative draw count in tempDatas, capped at otherParams[1].
    pub(crate) fn accum_threshold_draws(&mut self, seat: usize, dealt: i64, id: i64, fb: i64) {
        if dealt <= 0 || !self.seats[seat].xian_mo.held().contains(&id) {
            return;
        }
        let threshold = self
            .xianmo
            .as_ref()
            .map(|t| crate::xian_mo::op_param(t, id, 0, fb))
            .unwrap_or(fb);
        if threshold <= 0 {
            return;
        }
        let cap = self.xianmo.as_ref().map_or(3, |t| crate::xian_mo::op_param(t, id, 1, 3));
        let st = &mut self.seats[seat].xian_mo;
        let acc = st.counters.entry(id).or_insert(0);
        *acc += dealt;
        let mut draws = *acc / threshold;
        if id == 30008 {
            let already = st.temp_datas.entry(id).or_insert(0);
            draws = draws.min((cap - *already).max(0));
            *already += draws;
        }
        if draws <= 0 {
            return;
        }
        // Once all three draws have been paid, even full thresholds accumulate.
        *acc -= draws * threshold;
        if let Some(Some(pool)) = self.pools.get_mut(seat) {
            let sect = self.seats[seat].profile.character_id / 1_000_000;
            let career = self.seats[seat].career_id;
            let level = self.seats[seat].level;
            for _ in 0..draws {
                self.seats[seat].hand.push(pool.ordinary(sect, career, level));
            }
        }
    }

    fn life_loss_downstream(&mut self, seat: usize, dealt: i64, combat: bool) {
        // See 2026-11-campaign-sim-evidence: 151 accumulates across losses,
        // and the 19 combat draw does not block the regular settlement deal.
        self.accum_threshold_draws(seat, dealt, 30002, 25);
        let Some(table) = &self.talents else { return };
        if let Some(n) = crate::talents::chance_per_life_lost(table, &self.seats[seat].talents) {
            if n > 0 {
                let bonus = if dealt > 0 && self.seats[seat].talent_resonance_id == Some(49) { 3 } else { 0 };
                let counter = &mut self.seats[seat].loss_chance_counter;
                let total = *counter + dealt + bonus;
                *counter = total % n;
                let granted = total / n;
                self.seats[seat].chance += granted;
                if self.seats[seat].xian_mo.held().contains(&23068) {
                    self.seats[seat].xian_mo.physique_cap_bonus += granted;
                }
            }
        }
        self.trigger_blood_loss(seat, dealt, combat);
    }

    fn trigger_blood_loss(&mut self, seat: usize, lost: i64, combat: bool) {
        let s = &mut self.seats[seat];
        // The recorded Baijia AI seats keep their opening counters on both sides.
        if lost <= 0
            || (combat && s.replay_ai && self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM)
        {
            return;
        }
        let Some(threshold) = self
            .talents
            .as_ref()
            .and_then(|t| t.find_by_talent_id(&s.talents, 19))
            .and_then(|info| info.other_params.first().copied())
            .filter(|&n| n > 0)
        else {
            return;
        };
        s.blood_loss_counter += lost;
        let draws = s.blood_loss_counter / threshold;
        s.blood_loss_counter %= threshold;
        if draws == 0 {
            return;
        }
        if s.xian_mo.held().contains(&7119) {
            *s.xian_mo.counters.entry(7119).or_default() -= draws;
        }
        if s.xian_mo.held().contains(&23041) {
            s.xian_mo.pending_blood_realms.extend((0..draws).map(|_| s.level));
            self.resume_blood_picks(seat);
        } else if let Some(Some(pool)) = self.pools.get_mut(seat) {
            let sect = s.profile.character_id / 1_000_000;
            for _ in 0..draws {
                s.hand.push(pool.ordinary(sect, s.career_id, s.level));
            }
            if combat {
                s.battle_field_grants += draws as usize;
            }
        }
    }

    pub(in crate::global_env) fn resume_blood_picks(&mut self, seat: usize) {
        let s = &mut self.seats[seat];
        while s.xian_mo.pending_card_pick.is_none() {
            let Some(level) = s.xian_mo.pending_blood_realms.pop_front() else { break };
            let Some(Some(pool)) = self.pools.get_mut(seat) else { continue };
            let sect = s.profile.character_id / 1_000_000;
            let career = s.pool_career();
            let available: Vec<_> = pool
                .live_entries()
                .filter(|e| {
                    e.min_realm == level
                        && ((e.sect == Some(sect) && e.career.is_none())
                            || (career.is_some() && e.career == career))
                })
                .map(|e| e.card_id)
                .collect();
            if available.is_empty() {
                s.hand.push(pool.ordinary(sect, s.career_id, level));
                continue;
            }
            let count = self
                .xianmo
                .as_ref()
                .and_then(|t| t.strategy(23041))
                .and_then(|r| r.count_param)
                .unwrap_or(3)
                .max(1) as usize;
            // Vary successive rolls even if taking a copy did not remove a
            // card name from the live entries. A single pick keeps its seed.
            let seed = stream_seed(self.config.seed, seat, self.round, "talent19pick");
            let mut rng = crate::offers::OfferRng::new(
                seed.wrapping_add(s.xian_mo.pending_blood_realms.len() as u64),
            );
            s.xian_mo.pending_card_pick = Some(crate::xian_mo::PendingXianMoCardPick {
                strategy_id: 23041,
                candidates: rng.sample_without_replacement(&available, count),
                remove_from_pool: true,
                grant_star_override: None,
            });
        }
    }

    fn apply_life_lock_reward(&mut self, seat: usize, reward: crate::talents::LifeLockReward) {
        match reward {
            crate::talents::LifeLockReward::CloudShadow(n) => self.seats[seat].chance += n,
            crate::talents::LifeLockReward::WildGoose => {
                self.seats[seat].exp -= 1;
                self.seats[seat].hand.push(12);
            }
            crate::talents::LifeLockReward::FiveElements => {
                let personal = self.seats[seat].talent_pool(self.config.season_mechanism);
                self.seats[seat].exp -= 5;
                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                    // Restore in wood, fire, earth, metal, water order. The
                    // base trait list omits some rotation cards (7000112..116).
                    for element in [1, 3, 4, 0, 2] {
                        if let Some(c) = pool.draw_talent(personal, |cid| {
                            self.cards.as_ref().is_some_and(|ct| {
                                ct.realm(cid) >= 4 && ct.get(cid)
                                    .and_then(crate::xian_mo::wuxing_element_index) == Some(element)
                            })
                        }) {
                            self.seats[seat].hand.push(c);
                        }
                    }
                }
            }
            crate::talents::LifeLockReward::UndyingVitality(n) => {
                self.seats[seat].extra_max_hp += n;
                *self.seats[seat]
                    .perms
                    .entry(crate::global_env::PHYSIQUE_LIMIT.to_string())
                    .or_insert(0) += n;
            }
            crate::talents::LifeLockReward::None => {}
        }
    }

    fn eliminate_if_dead(&mut self, seat: usize) {
        if self.seats[seat].life > 0 {
            return;
        }
        let alive_before = self.seats.iter().filter(|s| !s.eliminated).count();
        let s = &mut self.seats[seat];
        s.life = 0;
        s.eliminated = true;
        s.placement = Some(alive_before as u8);
    }

    fn settle_match_end(&mut self) {
        if self.seats.iter().filter(|s| !s.eliminated).count() <= 1 {
            if let Some(w) = self.seats.iter_mut().find(|s| !s.eliminated) {
                w.placement = Some(1);
            }
            self.phase = GamePhase::MatchEnd;
        }
    }

    pub(in crate::global_env) fn apply_win(
        &mut self,
        seat: usize,
        exact_end: Option<i64>,
        winner_survival: Option<i64>,
    ) {
        Self::take_red_guard(&mut self.seats[seat]);
        if self.seats[seat].xian_mo.held().contains(&30013) {
            let (gain, cap) = self
                .xianmo
                .as_ref()
                .and_then(|t| t.strategy(30013))
                .map(|r| {
                    (
                        r.other_params.first().copied().unwrap_or(2),
                        r.other_params.get(1).copied(),
                    )
                })
                .unwrap_or((2, None));
            let already = self.seats[seat]
                .xian_mo
                .counters
                .get(&30013)
                .copied()
                .unwrap_or(0);
            let actual = match cap {
                Some(limit) => gain.min((limit - already).max(0)),
                None => gain,
            };
            if actual > 0 {
                self.seats[seat].chance += actual;
                self.seats[seat]
                    .xian_mo
                    .counters
                    .insert(30013, already + actual);
            }
        }
        if let Some(end) = exact_end {
            if !self.seats[seat].eliminated {
                let spent = self.seats[seat].life - end;
                let mut survived_reward = None;
                if let Some(tid) = winner_survival {
                    if tid != 354 && self.seats[seat].remaining_life_lock(tid) > 0 {
                        self.seats[seat].survival_used.push(tid);
                        self.seats[seat].life_lock_used = true;
                        if !(self.seats[seat].replay_ai && matches!(tid, 65 | 83)) {
                            survived_reward = Some(tid);
                        }
                    }
                }
                if spent > 0 {
                    self.trigger_blood_loss(seat, spent, true);
                }
                self.seats[seat].life = end;
                if let Some(tid) = survived_reward {
                    let reward = self.talents.as_ref().map(|t| {
                        crate::talents::life_lock_reward_for(t, &self.seats[seat].talents, tid)
                    });
                    if let Some(reward) = reward {
                        self.apply_life_lock_reward(seat, reward);
                    }
                }
                self.eliminate_if_dead(seat);
                self.settle_match_end();
            }
        }
        // Preparation can already have brought a winner down to 20 or less.
        self.apply_talent_27_low_life_upgrade(seat);
    }

    pub(super) fn apply_loss(
        &mut self,
        seat: usize,
        exact: Option<(i64, &yixian_engine::LifeSettleDetail)>,
        hp_delta_abs: f64,
        round: u32,
        winner: Option<usize>,
    ) -> GlobalResult<i64> {
        if let Some((end, detail)) = exact {
            return self.apply_exact_battle_loss(
                seat,
                end,
                detail.actual_dealt,
                detail.survival_talent,
                detail.jiangsha_105,
            );
        }
        self.apply_battle_outcome(seat, false, hp_delta_abs, round, winner)
    }
}
