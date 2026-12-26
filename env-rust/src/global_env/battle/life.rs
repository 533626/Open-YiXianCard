//! Battle life settlement, life costs and their downstream effects.

use crate::global_env::{stream_seed, GamePhase, GlobalError, GlobalResult, MatchState};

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
            return Ok(0);
        }
        if self.seats[seat].xian_mo.held().contains(&23040) {
            self.seats[seat].xian_mo.curiosity_cap_bonus += 1;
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
        self.apply_talent_result(seat, false);
        Ok(damage)
    }

    pub(super) fn apply_talent_result(&mut self, seat: usize, won: bool) {
        if let Some(table) = &self.talents {
            let (dc, de, dh) =
                crate::talents::battle_result_effects(table, &self.seats[seat].talents, won);
            let s = &mut self.seats[seat];
            s.chance += dc;
            s.exp += de;
            s.extra_max_hp += dh;
        }
    }

    pub fn apply_life_damage(&mut self, seat: usize, damage: i64) -> GlobalResult<()> {
        let dealt = {
            let s = self
                .seats
                .get_mut(seat)
                .ok_or(GlobalError::SeatOutOfRange(seat))?;
            if s.eliminated {
                return Ok(());
            }
            let mut dealt = damage.max(0);
            if let Some(t) = self.talents.as_ref() {
                if dealt > 20 && t.held_has_talent_id(&s.talents, 27) {
                    dealt = 20;
                }
                if dealt > 0 && dealt % 2 == 0 && t.held_has_talent_id(&s.talents, 45) {
                    dealt /= 2;
                }
            }
            if dealt >= 15
                && !s.jiangsha_used
                && self
                    .talents
                    .as_ref()
                    .map(|t| t.held_has_talent_id(&s.talents, 105))
                    .unwrap_or(false)
            {
                s.jiangsha_used = true;
                dealt = 0;
            }
            s.life -= dealt;
            dealt
        };
        self.life_loss_downstream(seat, dealt, true);
        let lock_reward = {
            let s = &self.seats[seat];
            if s.life > 0 || s.life_lock_used {
                None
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
                    if !s.survival_used.contains(&tid) {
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
        end_life: i64,
        actual_dealt: i64,
        survival: Option<i64>,
        jiangsha: bool,
    ) -> GlobalResult<i64> {
        {
            let s = self
                .seats
                .get_mut(seat)
                .ok_or(GlobalError::SeatOutOfRange(seat))?;
            if s.eliminated {
                return Ok(0);
            }
            if s.xian_mo.held().contains(&23040) {
                s.xian_mo.curiosity_cap_bonus += 1;
            }
            s.life = end_life;
            if jiangsha {
                s.jiangsha_used = true;
            }
            if let Some(tid) = survival {
                if tid != 354 && !s.survival_used.contains(&tid) {
                    s.survival_used.push(tid);
                }
                s.life_lock_used = true;
            }
        }
        self.life_loss_downstream(seat, actual_dealt, true);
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
        self.apply_talent_result(seat, false);
        self.settle_match_end();
        Ok(actual_dealt)
    }

    /// Talent 27 (龙瑶金丹专属): after a battle ends, if own life is `<= 20`
    /// for the first time, permanently upgrade 1 random 1-star card in the
    /// deck (prioritizing character-exclusive cards).
    fn apply_talent_27_low_life_upgrade(&mut self, seat: usize) {
        let should_fire = {
            let s = &self.seats[seat];
            !s.eliminated
                && !s.talent_27_upgraded
                && self.talents.as_ref().is_some_and(|t| {
                    t.find_by_talent_id(&s.talents, 27).is_some_and(|info| {
                        let threshold = info.other_params.first().copied().unwrap_or(20);
                        s.life <= threshold
                    })
                })
        };
        if !should_fire {
            return;
        }
        self.seats[seat].talent_27_upgraded = true;
        let Some(ct) = &self.cards else { return };
        let char_id = self.seats[seat].profile.character_id;
        let mut owned_slots = Vec::new();
        let mut other_slots = Vec::new();
        for (idx, &cid) in self.seats[seat].grid.iter().enumerate() {
            if cid == 0
                || crate::cards::card_star(cid) != 1
                || !ct.contains(cid + 10_000)
                || ct.get(cid).is_none_or(|c| c.no_upgrade)
            {
                continue;
            }
            if ct.get(cid).is_some_and(|c| c.owner == Some(char_id)) {
                owned_slots.push(idx);
            } else {
                other_slots.push(idx);
            }
        }
        let choices = if !owned_slots.is_empty() {
            owned_slots
        } else {
            other_slots
        };
        if choices.is_empty() {
            return;
        }
        let roll = super::stream_seed(self.config.seed, seat, self.round, "talent27");
        let idx = choices[(roll % choices.len() as u64) as usize];
        self.seats[seat].grid[idx] += 10_000;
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
    /// every `op[0]` accumulated life draws 1 card; remainder kept
    /// in the row's accumulator field.
    pub(crate) fn accum_threshold_draws(&mut self, seat: usize, dealt: i64, id: i64, fb: i64) {
        if !self.seats[seat].xian_mo.held().contains(&id) {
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
        let cap = self
            .xianmo
            .as_ref()
            .and_then(|t| t.strategy(id))
            .and_then(|r| r.other_params.get(1).copied());
        let st = &mut self.seats[seat].xian_mo;
        let already = st.counters.get(&id).copied().unwrap_or(0);
        if let Some(limit) = cap {
            if already >= limit {
                return;
            }
        }
        let acc = st.temp_datas.entry(id).or_insert(0);
        *acc += dealt;
        let mut draws = *acc / threshold;
        if draws <= 0 {
            return;
        }
        *acc %= threshold;
        if let Some(limit) = cap {
            draws = draws.min((limit - already).max(0));
            if draws <= 0 {
                return;
            }
            st.counters.insert(id, already + draws);
        }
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
        let normal = self.config.season_mechanism == crate::global_env::NO_SEASON_MECHANISM;
        self.accum_threshold_draws(seat, dealt, 30002, 25);
        let Some(table) = &self.talents else { return };
        if let Some(n) = crate::talents::chance_per_life_lost(table, &self.seats[seat].talents) {
            if n > 0 {
                let granted = if normal {
                    let counter = &mut self.seats[seat].loss_chance_counter;
                    let total = *counter + dealt;
                    *counter = total % n;
                    total / n
                } else {
                    dealt / n
                };
                self.seats[seat].chance += granted;
                if self.seats[seat].xian_mo.held().contains(&23068) {
                    self.seats[seat].xian_mo.physique_cap_bonus += granted;
                }
            }
        }
        if let Some(info) = table.find_by_talent_id(&self.seats[seat].talents, 19) {
            let threshold = info.other_params.first().copied().unwrap_or(18);
            if threshold > 0 {
                self.seats[seat].blood_loss_counter += dealt;
                let draws = self.seats[seat].blood_loss_counter / threshold;
                if draws > 0 {
                    self.seats[seat].blood_loss_counter %= threshold;
                    if self.seats[seat].xian_mo.held().contains(&7119) {
                        *self.seats[seat]
                            .xian_mo
                            .counters
                            .entry(7119)
                            .or_insert(0) -= draws;
                    }
                    let mut opened = false;
                    if self.seats[seat].xian_mo.held().contains(&23041)
                        && self.seats[seat].xian_mo.pending_card_pick.is_none()
                    {
                        let count = self
                            .xianmo
                            .as_ref()
                            .and_then(|t| t.strategy(23041))
                            .and_then(|r| r.count_param)
                            .unwrap_or(3)
                            .max(1) as usize;
                        let level = self.seats[seat].level;
                        let mut rng = crate::offers::OfferRng::new(stream_seed(
                            self.config.seed,
                            seat,
                            self.round,
                            "talent19pick",
                        ));
                        let sect = self.seats[seat].profile.character_id / 1_000_000;
                        let career = self.seats[seat].pool_career();
                        let candidates = {
                            let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
                            match pool {
                                Some(pool) => {
                                    let avail: Vec<i64> = pool.live_entries()
                                        .filter(|e| {
                                            e.min_realm == level
                                                && ((e.sect == Some(sect) && e.career.is_none())
                                                    || (career.is_some() && e.career == career))
                                        })
                                        .map(|e| e.card_id)
                                        .collect();
                                    rng.sample_without_replacement(&avail, count)
                                }
                                None => Vec::new(),
                            }
                        };
                        if !candidates.is_empty() {
                            self.seats[seat].xian_mo.pending_card_pick =
                                Some(crate::xian_mo::PendingXianMoCardPick {
                                    strategy_id: 23041,
                                    candidates,
                                    remove_from_pool: true,
                                    grant_star_override: None,
                                });
                            opened = true;
                        }
                    }
                    if !opened {
                        if let Some(Some(pool)) = self.pools.get_mut(seat) {
                            let sect = self.seats[seat].profile.character_id / 1_000_000;
                            let career = self.seats[seat].career_id;
                            let level = self.seats[seat].level;
                            for _ in 0..draws {
                                self.seats[seat].hand.push(pool.ordinary(sect, career, level));
                                if normal && combat {
                                    self.seats[seat].battle_field_grants += 1;
                                }
                            }
                        }
                    }
                }
            }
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
                    let elements = ["metal", "wood", "water", "fire", "earth"];
                    for elem in elements {
                        if let Some(c) = pool.draw_talent(personal, |cid| {
                            self.card_traits
                                .get(&cid)
                                .map(|ts| ts.iter().any(|t| t == &format!("element:{elem}")))
                                .unwrap_or(false)
                                && self
                                    .cards
                                    .as_ref()
                                    .map(|ct| ct.realm(cid) >= 4)
                                    .unwrap_or(false)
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

    pub(in crate::global_env) fn apply_win(&mut self, seat: usize, exact_end: Option<i64>) {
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
                self.seats[seat].life = end;
                self.eliminate_if_dead(seat);
                self.settle_match_end();
            }
        }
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
