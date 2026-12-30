//! Match phase transitions and round settlement.

use super::{stream_seed, ActionKind, GamePhase, GlobalError, GlobalResult, MatchState, SEAT_COUNT};

impl MatchState {
    pub fn advance_phase(&mut self) -> GlobalResult<GamePhase> {
        let next = self
            .phase
            .next()
            .ok_or_else(|| GlobalError::IllegalAction("match already ended".into()))?;
        if next == GamePhase::Battle {
            self.record_2014_battle_entry();
            self.record_30021_battle_entry();
            self.record_23086_battle_entry()?;
        }
        if next == GamePhase::RoundSettle {
            self.restore_puppet_seats();
        }
        if next == GamePhase::Arrange && self.phase == GamePhase::RoundSettle {
            if self.round + 1 > self.config.max_rounds {
                self.phase = GamePhase::MatchEnd;
                return Ok(self.phase);
            }
            self.round += 1;
            for s in &mut self.seats {
                s.round = self.round;
                s.ready = false;
            }
            self.xianmo_round_start()?;
        }
        self.phase = next;
        Ok(self.phase)
    }

    /// Hand threshold observed by the owner and checked by the two draw windows.
    pub fn effective_hand_cap_for_seat(&self, seat: usize) -> usize {
        let s = &self.seats[seat];
        let base = crate::xian_mo::effective_hand_cap(self.xianmo.as_deref(), &s.xian_mo);
        // 10044 already includes the 29001/23049 hand allowance.
        let bonus = s.perms.get(super::HAND_CAP_BONUS).copied().unwrap_or(0);
        base.max((12 + bonus).max(0) as usize)
    }

    /// Storage cap on leftover chances, before next round's income.
    /// Matches live/HF `replaceCardChanceLimit`: `23037` or resonance 104 → unlimited,
    /// otherwise `(base + xianmo.chance_cap_delta + talent_bonus).max(1)`
    /// where `base` is `1` when holding `4004` else `25`.
    pub fn effective_chance_cap_for_seat(&self, seat: usize) -> i64 {
        let s = &self.seats[seat];
        if s.talent_resonance_id == Some(104) {
            return i64::MAX;
        }
        let bonus = self
            .talents
            .as_ref()
            .map_or(0, |t| crate::talents::chance_cap_bonus(t, &s.talents));
        crate::xian_mo::effective_chance_cap_with_bonus(&s.xian_mo, bonus)
    }

    /// Issue the next deal and report either legal breakthrough path.
    pub fn settle_round(&mut self) -> GlobalResult<Vec<bool>> {
        if self.phase != GamePhase::RoundSettle {
            return Err(GlobalError::WrongPhase {
                action: ActionKind::Pass,
                phase: self.phase,
            });
        }
        // Callers may apply an overlay and then skip the battle.
        self.restore_puppet_seats();
        let done_round = self.round;
        let next_round = done_round + 1;
        let income = crate::levels::chance_income(next_round);
        const HERB_KEYS: [&str; 12] = [
            "10008", "10009", "10010", "10011", "10012", "10013", "10014", "10017", "10018",
            "10019", "10020", "20078",
        ];
        for (seat_idx, seat) in self.seats.iter_mut().enumerate() {
            if let Some(Some(pool)) = self.pools.get_mut(seat_idx) {
                pool.unlock(seat.profile.character_id / 1_000_000, seat.career_id, seat.level);
            }
            for key in HERB_KEYS {
                seat.perms.remove(key);
            }
            seat.perms.remove("10000");
            // Check the previous round before rearming the free replacement.
            // The seasonal 23037 hook pays the same bonus separately.
            if seat.talent_resonance_id == Some(104) && seat.first_replace_free
                && seat.talents.contains(&18) && !seat.xian_mo.held().contains(&23037)
            {
                seat.chance += 2;
            }
            seat.first_replace_free = true;
            seat.extra_max_hp += 2;
            if let Some(table) = &self.cards {
                let level = seat.level;
                let mutants = table.growth_mutants(level);
                for (pos, card) in seat.hand.iter_mut().enumerate() {
                    if crate::cards::base_id(*card) == 9_000_006 && !mutants.is_empty() {
                        let roll = stream_seed(
                            self.config.seed,
                            seat_idx,
                            self.round,
                            &format!("mutate:{pos}"),
                        );
                        let picked = mutants[(roll % mutants.len() as u64) as usize];
                        let tier = ((*card / 10_000 % 100) + 1).min(2) * 10_000;
                        if table.contains(picked + tier) {
                            *card = picked + tier;
                        }
                    } else if crate::cards::is_lingzhi_growing(table, *card)
                        && table.contains(*card + 10_000)
                    {
                        *card += 10_000;
                    }
                }
            }
        }
        for seat in 0..SEAT_COUNT {
            if self.seats[seat].eliminated {
                continue;
            }
            let grants_from = self.seats[seat].hand.len();
            self.settle_sword_forging(seat);
            if let Some(base) = self.seats[seat].profile.natural_physique_limit(done_round) {
                *self.seats[seat].perms.entry(super::PHYSIQUE_LIMIT.into()).or_insert(base)
                    += super::CAP_PER_ROUND;
            }
            let fx = self
                .talents
                .as_ref()
                .map(|t| crate::talents::per_round_effects(t, &self.seats[seat].talents))
                .unwrap_or_default();
            self.seats[seat].exp += 2 - fx.less_exp;
            if self.seats[seat].xian_mo.held().contains(&23059) {
                let cap = self
                    .xianmo
                    .as_ref()
                    .and_then(|t| t.strategy(23059))
                    .and_then(|r| r.other_params.first().copied())
                    .unwrap_or(3);
                let chance = self.seats[seat].chance;
                self.seats[seat].chance += (chance / 10).min(cap);
            }
            let had_zero_chance = self.seats[seat].chance <= 0;
            let cap = self.effective_chance_cap_for_seat(seat);
            let s = &mut self.seats[seat];
            let saved = s.chance.min(cap);
            s.chance = saved + income;
            match s.talent_resonance_id {
                Some(1) if s.life <= 50 => s.chance += 2,
                Some(42) if next_round >= 7 => {
                    let elements: std::collections::HashSet<_> = s.grid.iter()
                        .filter_map(|&id| self.card_traits.get(&crate::cards::base_id(id)))
                        .flatten().filter(|tag| tag.starts_with("element:")).collect();
                    s.extra_max_hp += (elements.len() / 2) as i64;
                }
                Some(86) if saved >= 10 => s.chance += 1,
                Some(95) if next_round >= 6 => s.extra_max_hp += 1,
                Some(103) => s.sun_moon_income(next_round),
                Some(130) => s.apply_physique_gain(3, 3),
                _ => {}
            }
            self.resonance_grants(seat, self.seats[seat].level, done_round, next_round);
            if next_round % 2 == 1 {
                self.seats[seat].chance += fx.odd_chance;
            }
            if had_zero_chance
                && self
                    .talents
                    .as_ref()
                    .map(|t| t.held_has_talent_id(&self.seats[seat].talents, 107))
                    .unwrap_or(false)
            {
                let seed = stream_seed(self.config.seed, seat, next_round, "wuzhong");
                self.seats[seat].chance += (seed % 2 + 1) as i64;
            }
            let baijia = self.config.season_mechanism == super::XIAN_MO_SEASON_MECHANISM;
            if self.seats[seat].talent_resonance_id == Some(23) {
                if self.seats[seat].life > 30 {
                    self.pay_life_cost(seat, 1);
                }
                self.advance_blood_damage(seat, 8, false);
            }
            let lamp = if self.seats[seat].xian_mo.held().contains(&7107) {
                0
            } else if self.seats[seat].talent_resonance_id == Some(118) && next_round >= 12 {
                for _ in 0..self.seats[seat].extra_draw_per_round {
                    self.seats[seat].hand.push(46);
                }
                0
            } else {
                self.seats[seat].extra_draw_per_round
            };
            if !baijia && lamp > 0 {
                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                    let sect = self.seats[seat].profile.character_id / 1_000_000;
                    let career = self.seats[seat].career_id;
                    let level = self.seats[seat].level;
                    for _ in 0..lamp {
                        self.seats[seat].hand.push(pool.ordinary(sect, career, level));
                    }
                }
            }
            if let Some(table_t) = &self.talents {
                if let Some(info) = table_t.find_by_talent_id(&self.seats[seat].talents, 133) {
                    let threshold = info.other_params.first().copied().unwrap_or(15);
                    let mut elements = std::collections::HashSet::new();
                    for &cid in self.seats[seat].grid.iter().filter(|&&c| c != 0) {
                        if let Some(traits) = self.card_traits.get(&crate::cards::base_id(cid)) {
                            for tr in traits {
                                if tr.starts_with("element:") {
                                    elements.insert(tr.clone());
                                }
                            }
                        }
                    }
                    // 混元归一 treats the board as having all five elements.
                    let count = if self.seats[seat].talents.contains(&278) {
                        5
                    } else {
                        elements.len() as i64
                    };
                    if count > 0 {
                        self.seats[seat].life += count;
                        self.seats[seat].nourish_accumulated_life += count;
                        if self.seats[seat].nourish_accumulated_life >= threshold {
                            self.seats[seat].exp += 1;
                            // The engine checks 134 at battle start. Keep the
                            // earned total under 133, including any overshoot.
                            if let Some(slot) = self.seats[seat].talents.iter_mut()
                                .find(|id| table_t.get(**id).is_some_and(|t| t.talent_id == 133))
                            {
                                *slot = 134;
                            }
                        }
                    }
                }
            }
            let s = &mut self.seats[seat];
            let hand_for_natural_draws = s.hand.len()
                .saturating_sub(std::mem::take(&mut s.battle_field_grants));
            let paid_field_grants = std::mem::take(&mut s.battle_field_base_grants);
            if let Some(ct) = &self.cards {
                let n_field: i64 = self.seats[seat]
                    .grid
                    .iter()
                    .map(|&c| crate::cards::space_field_gain(ct, c))
                    .sum();
                let n_field = n_field - paid_field_grants;
                if n_field > 0 {
                    self.seats[seat].exp -= n_field;
                    if let Some(Some(pool)) = self.pools.get_mut(seat) {
                        let career = self.seats[seat].career_id.or(Some(6));
                        let level = self.seats[seat].level;
                        for _ in 0..n_field {
                            if let Some(drawn) = pool.draw_filtered(None, career, level, |cid| {
                                crate::cards::is_lingzhi_growing(ct, cid)
                            }) {
                                self.seats[seat].hand.push(drawn);
                            }
                        }
                    }
                }
            }
            let skip_draws = hand_for_natural_draws > self.effective_hand_cap_for_seat(seat);
            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                let sect = self.seats[seat].profile.character_id / 1_000_000;
                let career = self.seats[seat].career_id;
                let level = self.seats[seat].level;
                let (sect_n, career_n) = crate::levels::natural_draws(done_round, career.is_some());
                let (sect_n, career_n) = if skip_draws {
                    self.seats[seat].exp += (sect_n + career_n) as i64;
                    (0, 0)
                } else {
                    (sect_n, career_n)
                };
                // An exhausted job slot can consume the next sect card.
                let hand = &mut self.seats[seat].hand;
                let first = sect_n.min(2);
                for _ in 0..first {
                    hand.push(pool.draw(Some(sect), None, level).unwrap_or(-1));
                }
                // Baijia: round two's bonus precedes career installation.
                if baijia && next_round == 2 {
                    for _ in 0..fx.sect_draws {
                        hand.push(pool.draw(Some(sect), None, level).unwrap_or(-1));
                    }
                }
                if let Some(career_id) = career {
                    for _ in 0..career_n {
                        // S10 natural vouchers replace the career slot. The rates
                        // are estimates shared with V48, not server constants.
                        let pct = if level == 5 { 1 } else { 2 };
                        let voucher = self.cards.as_ref().and_then(|table| {
                            if !baijia || next_round < 3 || career_id <= 0 {
                                return None;
                            }
                            let roll = stream_seed(self.config.seed, seat, next_round, "natural-voucher");
                            if roll % 100 >= pct {
                                return None;
                            }
                            let ids = table.exact_chance_voucher_ids(level);
                            let kind = stream_seed(self.config.seed, seat, next_round, "natural-voucher-kind");
                            (!ids.is_empty()).then(|| ids[(kind % ids.len() as u64) as usize])
                        });
                        hand.push(voucher.unwrap_or_else(|| pool.job_slot(sect, career_id, level)));
                    }
                }
                // The late fourth slot and subsequent 运筹帷幄 draws are mixed.
                if baijia {
                    for _ in first..sect_n {
                        hand.push(pool.ordinary(sect, career, level));
                    }
                } else {
                    for _ in first..sect_n + fx.sect_draws.max(0) as usize {
                        hand.push(pool.draw(Some(sect), None, level).unwrap_or(-1));
                    }
                }
                if let Some(ct) = &self.cards {
                    for _ in 0..fx.phys_draws {
                        if let Some(c) = pool.draw_filtered(Some(sect), None, level, |cid| {
                            ct.get(cid).is_some_and(|c| c.physique > 0.0)
                        }) {
                            hand.push(c);
                        }
                    }
                }
                if baijia {
                    // Lamp and talent draws survive the natural hand cap.
                    let extra = if next_round >= 3 { fx.sect_draws } else { 0 };
                    for _ in 0..extra + lamp {
                        hand.push(pool.ordinary(sect, career, level));
                    }
                }
            }
            let s = &mut self.seats[seat];
            s.xian_mo.note_grants(&s.hand, grants_from);
        }
        let breakthrough: Vec<bool> = self.seats.iter()
            .map(|s| !self.levels.is_empty() && self.breakthrough_shortfall(s, next_round) == Some(0))
            .collect();
        if next_round > self.config.max_rounds {
            self.phase = GamePhase::MatchEnd;
        } else {
            self.round = next_round;
            let cap = (next_round + 2).min(8) as usize;
            for s in &mut self.seats {
                s.round = next_round;
                s.ready = false;
                if s.grid.len() < cap {
                    s.grid.resize(cap, 0);
                }
            }
            self.phase = GamePhase::Arrange;
            self.xianmo_round_start()?;
        }
        Ok(breakthrough)
    }
}
