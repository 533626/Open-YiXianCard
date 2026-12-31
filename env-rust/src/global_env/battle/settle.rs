//! Post-battle settlement: summary application, end intents, formation grants,
//! win/forging/physique hooks, and blood-resonance carryover.

use super::super::*;

impl MatchState {
    /// The caller supplies an independently computed engine summary; no
    /// round advancement, new matchmaking or observed after-state is used.
    pub fn settle_battle_summary(
        &mut self,
        pair: crate::matchmaking::MatchPair,
        first_side: yixian_engine::PlayerSide,
        summary: &ReplaySummary,
    ) -> GlobalResult<()> {
        let current_round = self.round;
        let first_seat = match first_side {
            yixian_engine::PlayerSide::P1 => pair.p1,
            yixian_engine::PlayerSide::P2 => pair.p2,
        };
        if (!pair.is_mirror || first_side == yixian_engine::PlayerSide::P1)
            && self.seats[first_seat]
                .xian_mo
                .strategies
                .iter()
                .any(|selection| selection.selected == 7110)
        {
            self.seats[first_seat].chance += 1;
        }
        let p1_won = summary.winner_side == yixian_engine::PlayerSide::P1;
        let hp_delta_abs = summary.hp_delta_p1_minus_p2.abs() as f64;
        let exact = match (&summary.final_life, &summary.life_detail) {
            (Some(ends), Some(detail)) => Some((ends.p1, ends.p2, detail)),
            _ => None,
        };

        let winner = if p1_won { pair.p1 } else { pair.p2 };
        let fighters = [
            (
                pair.p1,
                p1_won,
                exact.map(|(end, _, detail)| (end, detail)),
                &summary.battle_end_intents.p1,
            ),
            (
                pair.p2,
                !p1_won,
                exact.map(|(_, end, detail)| (end, detail)),
                &summary.battle_end_intents.p2,
            ),
        ];
        let real = &fighters[..if pair.is_mirror { 1 } else { 2 }];
        let mut dealt = 0;
        for &(seat, won, life, _) in real {
            if won {
                self.apply_win(
                    seat,
                    life.map(|(end, _)| end),
                    life.and_then(|(_, detail)| detail.winner_survival_talent),
                );
            } else {
                dealt = self.apply_loss(
                    seat,
                    life,
                    hp_delta_abs,
                    current_round,
                    (!pair.is_mirror).then_some(winner),
                )?;
            }
        }
        if !pair.is_mirror || p1_won {
            self.apply_2011_win_chance_bonus(winner);
            self.record_battle_win(winner);
            // 30008 counts the winner's pre-mitigation damage even if
            // the opponent is a mirror and its real seat loses no life.
            let base = summary.life_detail.as_ref().map_or(dealt, |detail| detail.base_damage);
            self.accum_threshold_draws(winner, base, 30008, 30);
            // The real winner's 114 uses damage before the loser's mitigation,
            // even against a mirror. A copied fighter never receives a draw.
            self.trigger_blood_damage(winner, base);
        }
        for &(seat, _, _, intents) in real {
            self.apply_battle_end_intents(seat, intents, false);
        }
        for &(seat, _, _, intents) in real {
            self.apply_post_battle_hooks(seat, intents.end_7011_neighbor_mask);
        }
        for &(seat, won, _, _) in real {
            self.record_sword_forging_after_battle(seat, won);
        }
        self.apply_23054_chance_bonus(&pair);
        for &(seat, _, _, _) in real {
            self.seats[seat].xian_mo.armed_3013 = false;
            self.seats[seat].xian_mo.charges_3013 = 0;
        }
        Ok(())
    }

    /// 2011 winner half: `自身加1次换牌机会` on every win (exact and
    /// fallback alike). Mirror ghost wins grant nothing.
    pub(in crate::global_env) fn apply_2011_win_chance_bonus(&mut self, winner: usize) {
        if self
            .seats
            .get(winner)
            .map(|s| s.xian_mo.held().contains(&2011))
            .unwrap_or(false)
        {
            self.seats[winner].chance += 1;
        }
    }

    /// 有缘人 benefits both fighters even when the holder is the mirror.
    /// Only the real participant receives resources in a mirror fight.
    pub(in crate::global_env) fn apply_23054_chance_bonus(&mut self, pair: &crate::matchmaking::MatchPair) {
        if [pair.p1, pair.p2].into_iter().any(|seat| {
            self.seats[seat].xian_mo.strategies.iter().any(|s| s.selected == 23054)
        }) {
            self.seats[pair.p1].chance += 1;
            if !pair.is_mirror {
                self.seats[pair.p2].chance += 1;
            }
        }
    }

    /// Apply win-triggered resources before battle-end physique is carried.
    pub(in crate::global_env) fn record_battle_win(&mut self, winner: usize) {
        let Some(s) = self.seats.get_mut(winner) else { return };
        if s.xian_mo.held().contains(&23052) {
            s.xian_mo.wins_23052 += 1;
            *s.xian_mo.temp_datas.entry(23052).or_default() += 1;
        }
        self.apply_talent_result(winner, true, self.round);
    }

    /// 92 and 23043 appear on the next deal. The battle-end snapshot
    /// still has the old 92 value, even when 31010 paid immediately.
    pub(in crate::global_env) fn settle_sword_forging(&mut self, seat: usize) {
        let Some(won) = self.seats[seat].pending_forging_win.take() else { return };
        let has92 = self
            .talents
            .as_ref()
            .map(|tb| tb.held_has_talent_id(&self.seats[seat].talents, 92))
            .unwrap_or(false);
        let uncapped = self.seats[seat]
            .xian_mo
            .held()
            .iter()
            .any(|id| matches!(id, 7012 | 7134 | 23043));
        if has92 {
            if self.seats[seat].talent_resonance_id == Some(13) && self.round + 1 >= 9 {
                self.seats[seat].sword_forging_attack += 2;
            } else if uncapped {
                self.seats[seat].sword_forging_attack += 1;
            } else {
                let cap = self
                    .talents
                    .as_ref()
                    .and_then(|tb| tb.find_by_talent_id(&self.seats[seat].talents, 92))
                    .and_then(|i| i.other_params.first().copied())
                    .unwrap_or(18);
                self.seats[seat].sword_forging_attack =
                    (self.seats[seat].sword_forging_attack + 1).min(cap);
            }
        }
        let from_round = if won && self.seats[seat].xian_mo.held().contains(&23043) {
            self.xianmo
                .as_ref()
                .and_then(|tb| tb.strategy(23043))
                .and_then(|r| r.effect_round)
                .unwrap_or(3)
        } else {
            u32::MAX
        };
        if self.round >= from_round {
            *self.seats[seat].perms.entry("20088".into()).or_default() += 1;
        }
    }

    pub(in crate::global_env) fn record_sword_forging_after_battle(&mut self, seat: usize, won: bool) {
        let Some(s) = self.seats.get_mut(seat).filter(|s| !s.eliminated) else { return };
        let has_23043 = s.xian_mo.held().contains(&23043);
        if has_23043 {
            let from = self.xianmo.as_ref().and_then(|t| t.strategy(23043))
                .and_then(|row| row.effect_round).unwrap_or(3);
            if self.round >= from {
                s.xian_mo.temp_datas.insert(23043, i64::from(won));
                s.xian_mo.counters.entry(23043).or_insert(0);
            }
        }
        if s.talents.contains(&92) || has_23043 {
            s.pending_forging_win = Some(won);
        }
        // XianMoStrategyDesc_31010 (build 27644787): from round 6, if card 19 is
        // still unnamed (none of talents 10096/20096/30096), permanently +otherParams[0]
        // attack at battle end.
        if self.round >= 6 && self.seats[seat].xian_mo.held().contains(&31010) {
            let named = self.seats[seat]
                .talents
                .iter()
                .any(|t| matches!(t, 10_096 | 20_096 | 30_096));
            if !named {
                let gain = self
                    .xianmo
                    .as_ref()
                    .and_then(|tb| tb.strategy(31010))
                    .and_then(|r| r.other_params.first().copied())
                    .unwrap_or(1);
                *self.seats[seat].perms.entry("20088".into()).or_default() += gain;
            }
        }
    }

    /// 2013 step-level use: raise physique to `cap - op[0]` (never
    /// decreases). `cap = effective_physique_cap()`.
    pub(in crate::global_env) fn step_2013_physique_use(&mut self, seat: usize) -> GlobalResult<()> {
        let Some(tables) = self.xianmo.clone() else {
            return Err(GlobalError::Unmodeled(
                "xianmo use needs attached xianmo tables".into(),
            ));
        };
        let row = tables.strategy(2013).ok_or_else(|| {
            GlobalError::Unmodeled("xianmo strategy 2013 has no config row".into())
        })?;
        if self.seats[seat].xian_mo.pending_card_pick.is_some() {
            return Err(GlobalError::IllegalAction(
                "xianmo card pick is still pending; resolve it before using another strategy"
                    .into(),
            ));
        }
        if !self.seats[seat].xian_mo.held().contains(&2013) {
            return Err(GlobalError::IllegalAction(
                "xianmo 2013 is not held".into(),
            ));
        }
        let limit = row.count_param.ok_or_else(|| {
            GlobalError::Unmodeled("xianmo strategy 2013 has no countParam".into())
        })?;
        let used = self.seats[seat]
            .xian_mo
            .counters
            .get(&2013)
            .copied()
            .unwrap_or(0);
        if used >= limit {
            return Err(GlobalError::IllegalAction(format!(
                "xianmo 2013 uses exhausted ({used} >= {limit})"
            )));
        }
        let op0 = row.other_params.first().copied().unwrap_or(5);
        let s = &mut self.seats[seat];
        let cap = s.effective_physique_cap();
        let target = (cap - op0).max(0);
        if s.physique_noheal < target {
            s.physique_noheal = target;
        }
        let cur = s.perms.entry(PHYSIQUE.to_string()).or_insert(0);
        if *cur < target {
            *cur = target;
        }
        s.xian_mo.counters.insert(2013, used + 1);
        Ok(())
    }

    /// Post-battle hooks for one real fighter: `7038` Lv1 palm upgrade
    /// and `7011` adjacent-sword draws. Mirror ghosts (p2) never call
    /// this (they did not fight).
    pub(in crate::global_env) fn apply_post_battle_hooks(
        &mut self,
        seat: usize,
        engine_7011_mask: i64,
    ) {
        let cards = self.cards.clone();
        let cards_ref = cards.as_deref();
        {
            let held_7038 = self.seats[seat].xian_mo.held().contains(&7038);
            if held_7038 {
                let s = &mut self.seats[seat];
                crate::xian_mo::apply_post_battle_7038(
                    &s.xian_mo,
                    cards_ref,
                    &mut s.grid,
                );
            }
        }
        let mut rng = crate::offers::OfferRng::new(stream_seed(
            self.config.seed,
            seat,
            self.round,
            "settle",
        ));
        let hand_cap = self.effective_hand_cap_for_seat(seat);
        let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
        if !self.seats[seat].replay_ai {
            let s = &mut self.seats[seat];
            crate::xian_mo::apply_post_battle_7011_resolved(
                &s.xian_mo,
                cards_ref,
                pool,
                &s.grid,
                &mut s.hand,
                &mut s.exp,
                &mut rng,
                hand_cap,
                engine_7011_mask,
            );
        }
    }

    /// BattleExecuter marks a Consume card skipped for this fight. The next
    /// CardPanel reloads the paid slots unchanged, including duplicates and
    /// gaps. Only real seats pay exp, draw (12-cap), then gain uncapped cards.
    pub(in crate::global_env) fn apply_battle_end_intents(
        &mut self,
        seat: usize,
        side: &yixian_engine::SideEndIntents,
        ghost: bool,
    ) {
        if ghost || seat >= self.seats.len() {
            return;
        }
        if self.seats[seat].talent_resonance_id == Some(96)
            && self.seats[seat].talents.contains(&10_096) && side.played_base_ids.contains(&19)
        {
            self.resonance_named(seat, "狂剑", 1, 1);
        }
        let s = &mut self.seats[seat];
        if s.xian_mo.held().contains(&7110) {
            // The engine counts actual upgrades, not cards attempted.
            s.xian_mo.temp_datas.insert(7110, side.end_7110_upgrades);
        }
        let rewards = side.card_rewards.unwrap_or_default();
        s.extra_max_hp += rewards.permanent_hp;
        s.chance += side.san_wei_huan_replace + rewards.exchanges;
        // Keep only explicit, slot-matched changes. Temporary copies and
        // ordinary combat upgrades are absent from this list.
        for &(slot, from, to) in &side.permanent_changes {
            if let Some(id) = s.grid.get_mut(slot) {
                if *id == from {
                    *id = to;
                }
            }
        }
        let planned = Self::plan_settle(self.cards.as_deref(), &s.grid, side);
        let grants_from = s.hand.len();
        s.exp -= planned.exp_pay;
        if planned.draws > 0 {
            let limit = self.effective_hand_cap_for_seat(seat);
            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                let s = &mut self.seats[seat];
                let sect = s.profile.character_id / 1_000_000;
                let (career, level) = (s.career_id, s.level);
                for index in 0..planned.draws {
                    if s.hand.len() >= limit {
                        break;
                    }
                    if index < planned.realm_draws {
                        if let Some(id) = pool.draw_current_realm(sect, career, level) {
                            s.hand.push(id);
                        }
                    } else {
                        s.hand.push(pool.ordinary(sect, career, level));
                    }
                }
            }
        }
        if planned.element_draws > 0 || planned.seal_grants > 0 || planned.herb_grants > 0 {
            self.settle_formation_cards(seat, &planned, &side.end_deck_ids);
        }
        if planned.grants > 0 || planned.copies > 0 {
            let mut rng = crate::offers::OfferRng::new(stream_seed(
                self.config.seed,
                seat,
                self.round,
                "settle",
            ));
            let s = &mut self.seats[seat];
            s.battle_field_grants += planned.grants as usize;
            s.battle_field_base_grants += planned.field_grants_before_repeats;
            for _ in 0..planned.grants {
                s.hand
                    .push(GROWTH_GRANT_POOL[rng.below(GROWTH_GRANT_POOL.len())]);
            }
            for (count, candidates) in planned.copy_pools {
                for _ in 0..count {
                    s.hand.push(candidates[rng.below(candidates.len())]);
                }
            }
        }
        let s = &mut self.seats[seat];
        s.xian_mo.note_grants(&s.hand, grants_from);
        self.apply_battle_end_carryover(seat, side);
    }

    fn apply_battle_end_carryover(&mut self, seat: usize, side: &yixian_engine::SideEndIntents) {
        let s = &mut self.seats[seat];
        s.apply_physique_gain(side.physique_cap_gain, 0);
        if side.end_physique > 0 {
            let carried = s.carried_physique(side.end_physique);
            s.physique_noheal = carried;
            s.perms.insert(PHYSIQUE.into(), carried);
        }
        let stacks = side.end_debuff_stacks.max(0);
        match s.talent_resonance_id {
            Some(51) => {
                s.add_clamped_physique(stacks / 2);
                if self.round >= 9 && stacks >= 9 {
                    s.extra_max_hp += 1;
                }
            }
            Some(122) => {
                s.perms.insert("10037".into(), side.end_hexagram.clamp(0, 8));
            }
            Some(137) if self.round >= 9 && side.end_anima >= 4 => s.exp += 1,
            _ => {}
        }
        // 122 above owns the same saved hexagram counter as both strategies.
        // Only settle an explicit holder, and never add their caps together.
        let strategy_cap = if s.talent_resonance_id == Some(122) {
            None
        } else if s.xian_mo.held().contains(&7024) {
            Some(self.xianmo.as_ref().and_then(|t| t.strategy(7024))
                .and_then(|row| row.other_params.first()).copied().unwrap_or(6))
        } else if s.fate_strategies.contains(&126) {
            Some(4) // FateStrategyConfig 126 (天衍-卜卦), otherParams[0].
        } else {
            None
        };
        if let Some(cap) = strategy_cap {
            let saved = side.end_hexagram.clamp(0, cap);
            if saved > 0 {
                s.perms.insert("10037".into(), saved);
            } else {
                s.perms.remove("10037");
            }
        }
        if self.seats[seat].xian_mo.held().contains(&7121) {
            let per = self
                .xianmo
                .as_ref()
                .and_then(|tb| tb.strategy(7121))
                .and_then(|r| r.other_params.first().copied())
                .unwrap_or(2)
                .max(1);
            self.seats[seat].add_clamped_physique(stacks / per);
            let thresh = self
                .xianmo
                .as_ref()
                .and_then(|tb| tb.strategy(7121))
                .and_then(|r| r.other_params.get(1).copied())
                .unwrap_or(10);
            if stacks >= thresh {
                self.seats[seat].extra_max_hp += 1;
            }
        }
    }

    fn settle_formation_cards(&mut self, seat: usize, plan: &SettlePlan, end_deck_ids: &[i64]) {
        let Some(table) = self.cards.as_deref() else { return };
        let s = &mut self.seats[seat];
        if plan.element_draws > 0 {
            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                let element = |id| table.get(id).and_then(crate::xian_mo::wuxing_element_index);
                let field_grid = if end_deck_ids.is_empty() { s.grid.as_slice() } else { end_deck_ids };
                let first = field_grid.iter().copied().find_map(element);
                let eligible = |id| table.get(id).is_some_and(|c| {
                    !c.hidden && c.rarity == 0 && c.sect == Some(3)
                        && crate::xian_mo::wuxing_element_index(c).is_some()
                });
                for _ in 0..plan.element_draws {
                    let hit = first.and_then(|wanted| {
                        pool.draw_filtered(Some(3), None, s.level, |id| {
                            eligible(id) && element(id) == Some(wanted)
                        })
                    }).or_else(|| pool.draw_filtered(Some(3), None, s.level, eligible));
                    if let Some(card) = hit {
                        s.hand.push(card);
                    }
                }
            }
        }
        // Both are gifts. Unlike 五行灵田, they never debit the draw pool.
        let mut grant = |stream: &str, count: i64, ids: &[i64]| {
            if count == 0 || ids.is_empty() { return; }
            let mut rng = crate::offers::OfferRng::new(stream_seed(
                self.config.seed, seat, self.round, stream,
            ));
            for _ in 0..count {
                s.hand.push(ids[rng.below(ids.len())]);
            }
        };
        grant("dream-seal", plan.seal_grants, &[7_000_003, 7_000_009, 7_000_011, 7_000_001, 7_000_006]);
        if plan.herb_grants > 0 {
            grant("settle-cauldron", plan.herb_grants, &table.cauldron_refinables(self.config.season_mechanism));
        }
    }

    fn apply_settle_trigger(
        cards: Option<&crate::cards::CardTable>,
        grid: &[i64],
        side: &yixian_engine::SideEndIntents,
        plan: &mut SettlePlan,
        base: i64,
        star: i64,
        copies: Option<i64>,
    ) {
        let starred = base + star.max(0) * 10_000;
        let param = |index: usize, fallback: &[i64]| -> i64 {
            cards
                .and_then(|t| t.get(starred).or_else(|| t.get(base)))
                .and_then(|info| info.other_params.get(index).copied())
                .unwrap_or_else(|| fallback.get(star.max(0) as usize).copied().unwrap_or(0))
                .max(0)
        };
        match base {
            9_000_015 => {
                let n = param(0, &[1, 1, 2]);
                plan.exp_pay += n;
                plan.grants += n;
            }
            432 => {
                if side.card_rewards.is_some() {
                    return;
                }
                let n = param(0, &[1, 2, 3]);
                plan.exp_pay += n;
                plan.draws += n;
                plan.realm_draws += n;
            }
            350 | 434 => {
                let Some(table) = cards else { return };
                let candidates: Vec<_> = grid.iter().filter_map(|&id| {
                    let card = table.get(id)?;
                    let regular = (matches!(card.sect, Some(1..=4)) && card.subcategory == 0)
                        || (matches!(card.career, Some(1..=7)) && matches!(card.subcategory, 0 | 5 | 7));
                    if id == 0 || card.hidden || !regular || !matches!(card.card_type, 0 | 1 | 3) {
                        return None;
                    }
                    // 350 requires a level-one source. 434 caps the result and
                    // can also copy visible pills and continuous cards.
                    if base == 350 {
                        return (card.rarity == 0).then_some(id);
                    }
                    let copy = crate::cards::base_id(id);
                    (copy != 0 && table.contains(copy)).then_some(copy)
                }).collect();
                if !candidates.is_empty() {
                    let n = if base == 350 {
                        1
                    } else if let Some(count) = copies {
                        count
                    } else if side.card_rewards.is_some() {
                        return;
                    } else {
                        param(1, &[1, 2, 3])
                    };
                    plan.copies += n;
                    plan.exp_pay += n;
                    plan.copy_pools.push((n, candidates));
                }
            }
            _ => {}
        }
    }

    /// Pure settle planner: intents + grid -> actions. Separated for tests.
    pub(in crate::global_env) fn plan_settle(
        cards: Option<&crate::cards::CardTable>,
        grid: &[i64],
        side: &yixian_engine::SideEndIntents,
    ) -> SettlePlan {
        let mut plan = SettlePlan::default();
        let field_grid = if side.end_deck_ids.is_empty() {
            grid
        } else {
            side.end_deck_ids.as_slice()
        };
        plan.draws += side.jin_mao_shu_draws.max(0);
        // Older and manually supplied summaries only have slot/star lists.
        // Engine summaries carry actual amounts for copied and repeated effects.
        if let Some(rewards) = side.card_rewards {
            plan.realm_draws = rewards.realm_draws;
            plan.draws += rewards.realm_draws;
            plan.exp_pay += rewards.realm_draws;
            if rewards.copies > 0 {
                Self::apply_settle_trigger(cards, field_grid, side, &mut plan, 434, 0, Some(rewards.copies));
            }
        }
        for (&base, &star) in side
            .played_base_ids
            .iter()
            .zip(side.played_card_stars.iter())
        {
            Self::apply_settle_trigger(cards, field_grid, side, &mut plan, base, star, None);
        }
        if let Some(table) = cards {
            // Missing a turn, or being in a skip slot, does not disable a
            // formation passive. Account only for 350s not already paid above.
            let mut paid_dreams = side.played_base_ids.iter().filter(|&&id| id == 350).count();
            for &id in field_grid {
                let param = |i: usize| table.get(id)
                    .and_then(|c| c.other_params.get(i).copied()).unwrap_or(0).max(0);
                match id {
                    180 => plan.herb_grants += param(1),
                    202 | 10_202 | 20_202 => plan.element_draws += param(0),
                    7_030_087 | 7_040_087 => plan.seal_grants += 1,
                    350 if paid_dreams > 0 => paid_dreams -= 1,
                    350 => Self::apply_settle_trigger(cards, field_grid, side, &mut plan, 350, 0, None),
                    _ => {}
                }
            }
            plan.exp_pay += plan.element_draws + plan.seal_grants;
            let formation_grants: i64 = field_grid
                .iter()
                .map(|&cid| crate::cards::space_field_gain(table, cid))
                .sum();
            let unpaid = (formation_grants - plan.grants).max(0);
            plan.exp_pay += unpaid;
            plan.grants += unpaid;
        }
        plan.field_grants_before_repeats = plan.grants;
        for (&base, &star) in side
            .doubled_effect_base_ids
            .iter()
            .zip(side.doubled_effect_stars.iter())
        {
            // 梦•空间灵田 is paid by formation slot, not action count.
            if base != 350 {
                Self::apply_settle_trigger(cards, field_grid, side, &mut plan, base, star, None);
            }
        }
        plan
    }

    pub(in crate::global_env) fn select_blood_resonance(&mut self, seat: usize, id: i64) {
        let s = &mut self.seats[seat];
        match id {
            27 => {
                s.life += 20;
                s.resonance_flags.insert("27".into(), 1);
            }
            106 => { s.resonance_flags.insert("106".into(), 0); }
            116 => Self::refresh_blood_attack(s),
            _ => {}
        }
    }

    fn refresh_blood_attack(s: &mut SeatState) {
        if s.talent_resonance_id == Some(116) {
            let flag = match s.blood_damage_draws { 0..=2 => 0, 3..=4 => 1, _ => 2 };
            s.resonance_flags.insert("116".into(), flag);
        }
    }

    pub(crate) fn trigger_blood_damage(&mut self, seat: usize, base: i64) {
        self.advance_blood_damage(seat, base, true);
    }

    pub(in crate::global_env) fn advance_blood_damage(&mut self, seat: usize, base: i64, victory: bool) {
        if self.seats[seat].replay_ai && self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM {
            return;
        }
        if let Some(table) = &self.talents {
            let s = &mut self.seats[seat];
            if let Some(info) = table.find_by_talent_id(&s.talents, 114) {
                let threshold = info.other_params.first().copied().unwrap_or(28);
                if threshold > 0 {
                    let bonus = table
                        .find_by_talent_id(&s.talents, 115)
                        .and_then(|t| t.other_params.first())
                        .copied()
                        .unwrap_or(0);
                    // 23 advances the same remainder without awarding victory bonuses.
                    let extra = if s.talent_resonance_id == Some(116) && s.blood_damage_draws < 3 { 4 } else { 0 };
                    s.blood_damage_counter += base + if victory { bonus + extra } else { 0 };
                    let draws = s.blood_damage_counter / threshold;
                    if draws > 0 {
                        s.blood_damage_counter %= threshold;
                        s.blood_damage_draws += draws;
                        Self::refresh_blood_attack(s);
                        if let Some(Some(pool)) = self.pools.get_mut(seat) {
                            let sect = s.profile.character_id / 1_000_000;
                            let career = s.career_id;
                            let level = s.level;
                            for _ in 0..draws {
                                let card = pool.ordinary(sect, career, level);
                                s.hand.push(card);
                                s.xian_mo.note_card(card);
                            }
                        }
                        if s.xian_mo.held().contains(&23047) {
                            s.xian_mo.counters.insert(23047, 0);
                        }
                    }
                }
            }
        }
    }

}
