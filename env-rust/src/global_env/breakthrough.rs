//! Breakthrough and talent-selection pipeline (`GlobalAction::SelectTalent`).
//!
//! Explicit execution phases (verified against live/HF replays):
//! 1. Pre-validation (`validate_select_talent`, `validate_breakthrough_infra`).
//! 2. Breakthrough advance (`apply_breakthrough_advance`).
//! 3. Strategy breakthrough draws (`apply_breakthrough_xianmo_draws`).
//! 4. Selected talent rewards (`apply_selected_talent_rewards`, `apply_selected_talent_draw_effect`).
//! 5. Held-talent breakthrough grants & innate element (`apply_breakthrough_held_talents`).
//! 6. Immediate gains & post-breakthrough S10 hooks (`apply_breakthrough_post_hooks`).

use super::*;

struct BreakthroughPlan {
    pill_retraining: bool,
    retraining: bool,
    picked: i64,
    offered: Vec<i64>,
    held_for_miss: Vec<i64>,
    personal: Option<(i64, Option<i64>)>,
    draw_effect: Option<crate::talents::DrawEffectOnSelect>,
    opportunity_grants: Vec<i64>,
}

impl MatchState {
    pub(super) fn step_select_talent(
        &mut self,
        seat: usize,
        choice_index: usize,
        grants_from: usize,
    ) -> GlobalResult<bool> {
        let mut plan = self.validate_select_talent(seat, choice_index)?;
        self.apply_breakthrough_advance(seat, &plan);
        self.apply_breakthrough_xianmo_draws(seat, &plan)?;
        self.apply_selected_talent_rewards(seat, &mut plan)?;
        if !plan.retraining {
            self.apply_breakthrough_held_talents(seat, plan.personal, grants_from);
        }
        self.apply_selected_talent_immediate_gains(seat, plan.picked);
        if plan.retraining {
            self.finish_retraining_select(seat, plan.picked);
            return Ok(false);
        }
        self.apply_breakthrough_post_hooks(seat, plan.picked)?;
        Ok(true)
    }

    fn validate_select_talent(
        &self,
        seat: usize,
        choice_index: usize,
    ) -> GlobalResult<BreakthroughPlan> {
        let s = &self.seats[seat];
        let pill_retraining = s.level < s.xian_mo.retrain_through_36004;
        let retraining = pill_retraining || s.xian_mo.scroll_repick_pending;
        if !retraining && self.upgrades_dream_cards(seat) && self.cards.is_none() {
            return Err(GlobalError::Unmodeled(
                "dream breakthrough upgrade needs an attached card table".into(),
            ));
        }
        if !retraining && self.held_xianmo_has(seat, "GetManyCardsOnRound") {
            self.validate_get_many_cards_on_round(seat)?;
        }
        let offered = self.resolved_mandatory_talents(seat);
        let held_for_miss = self.seats[seat].xian_mo.held();
        let s = &self.seats[seat];
        let Some(&picked) = offered.get(choice_index) else {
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
                self.config.seed,
                seat,
                self.round,
                "talent-opportunity",
            ));
            for _ in 0..count {
                opportunity_grants.push(pool[rng.below(pool.len())]);
            }
        }
        self.validate_breakthrough_infra(seat, picked, retraining)?;
        Ok(BreakthroughPlan {
            pill_retraining,
            retraining,
            picked,
            offered,
            held_for_miss,
            personal,
            draw_effect,
            opportunity_grants,
        })
    }

    fn validate_get_many_cards_on_round(&self, seat: usize) -> GlobalResult<()> {
        let Some(tables) = self.xianmo.as_ref() else {
            return Err(GlobalError::Unmodeled(
                "breakthrough with GetManyCardsOnRound needs attached xianmo tables".into(),
            ));
        };
        let Some(cards_table) = self.cards.as_ref() else {
            return Err(GlobalError::Unmodeled(
                "xianmo GetManyCardsOnRound grant needs an attached card table".into(),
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
        Ok(())
    }

    fn validate_breakthrough_infra(
        &self,
        seat: usize,
        picked: i64,
        retraining: bool,
    ) -> GlobalResult<()> {
        let s = &self.seats[seat];
        let new_level = s.level + 1;
        let needs_fate = self
            .xianmo
            .as_ref()
            .map(|tables| {
                crate::xian_mo::fate_pick_needs_infra(tables, &s.xian_mo, picked, new_level)
            })
            .unwrap_or(false);
        let needs_23039 =
            !retraining && s.xian_mo.held().contains(&23039) && (2..=4).contains(&new_level);
        if (needs_fate || needs_23039)
            && self.pools.get(seat).and_then(|p| p.as_ref()).is_none()
        {
            return Err(GlobalError::Unmodeled(
                "xianmo breakthrough draw needs an attached card pool".into(),
            ));
        }
        if (needs_fate || needs_23039) && self.cards.is_none() {
            return Err(GlobalError::Unmodeled(
                "xianmo breakthrough draw needs an attached card table".into(),
            ));
        }
        if self.talents.as_ref().is_some_and(|t| t.held_has_talent_id(&[picked], 42))
            && s.talent_resonance_id == Some(115)
            && new_level >= 5
        {
            self.validate_sever_low_cards(seat)?;
        }
        if picked == 17 && s.talent_resonance_id == Some(105) {
            if let Some(Some(pool)) = self.pools.get(seat) {
                if !pool.entries.iter().any(|e| e.card_id == 1) {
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
                let due_10001 = s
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
                    for &(card, sid) in &s.xian_mo.scroll_pending_grants {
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
        Ok(())
    }

    fn apply_breakthrough_advance(&mut self, seat: usize, plan: &BreakthroughPlan) {
        let xianmo_for_miss = self.xianmo.clone();
        let s = &mut self.seats[seat];
        // Check the pre-payment threshold even when exp also qualifies.
        // 10002 still pays 183 on a qualifying re-pick (r-10836d14e0ec7b2e, step 244).
        if !plan.pill_retraining
            && s.talents.contains(&183)
            && crate::xian_mo::breakthrough_threshold(
                self.xianmo.as_deref(),
                &s.xian_mo,
                s.level,
                &self.levels,
            )
            .is_some_and(|need| s.breakthrough_inputs(self.xianmo.as_deref()).1 >= need)
        {
            s.extra_max_hp += 1;
        }
        s.talents.push(plan.picked);
        s.level += 1;
        // Upgrade existing copies once, before this breakthrough's rewards.
        if !plan.retraining && s.talent_resonance_id == Some(100) {
            for card in s.hand.iter_mut().chain(&mut s.grid) {
                if matches!(*card, 28 | 10_028) {
                    *card += 10_000;
                }
            }
        }
        if let Some(Some(pool)) = self.pools.get_mut(seat) {
            pool.unlock(s.profile.character_id / 1_000_000, s.career_id, s.level);
        }
        if !plan.retraining && plan.held_for_miss.contains(&27005) {
            // XianMoStrategyDesc_27005, freeParams[0] in build 27467814.
            *s.perms.entry("20088".into()).or_default() += 3;
        }
        s.talent_candidates.clear();
        if let Some(tables) = &xianmo_for_miss {
            for &id in &plan.held_for_miss {
                let Some(row) = tables.strategy(id) else {
                    continue;
                };
                match row.category.as_str() {
                    "MingTuGongMing" => {
                        if !row.other_params.contains(&plan.picked)
                            && !row.other_params.contains(&(plan.picked % 10_000))
                        {
                            continue;
                        }
                        let used = s.xian_mo.counters.get(&id).copied().unwrap_or(0);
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
                            plan.offered.contains(&tiered) || plan.offered.contains(&t0);
                        let picked_match = plan.picked == tiered || plan.picked == t0;
                        if offered_match && !picked_match {
                            if id == 4006 {
                                let cost = row.other_params.get(1).copied().unwrap_or(3);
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
    }

    fn apply_breakthrough_xianmo_draws(
        &mut self,
        seat: usize,
        plan: &BreakthroughPlan,
    ) -> GlobalResult<()> {
        let Some(tables) = self.xianmo.clone() else {
            return Ok(());
        };
        let s = &mut self.seats[seat];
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
            plan.picked,
            new_level,
            pool,
            self.cards.as_deref(),
            &mut s.hand,
            &grid,
            &mut s.exp,
            sect,
            &mut rng,
        )?;
        if !plan.retraining {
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
                &tables,
                &mut s.xian_mo,
                new_level,
                self.cards.as_deref(),
                &mut s.hand,
                &mut s.exp,
            )?;
        }
        Ok(())
    }

    fn apply_selected_talent_rewards(
        &mut self,
        seat: usize,
        plan: &mut BreakthroughPlan,
    ) -> GlobalResult<()> {
        let picked = plan.picked;
        let personal = plan.personal;
        if let Some(table) = &self.talents {
            let raw = crate::talents::immediate_life_delta(table, picked);
            let life_delta = crate::talents::halve_cost_for_fate_4002(
                table,
                self.seats[seat].xian_mo.held().contains(&4002),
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
        self.apply_selected_talent_grants(seat, picked, personal)?;
        let Some(table) = &self.talents else {
            return Ok(());
        };
        if let Some(info) = table.find_by_talent_id(&[picked], 111) {
            let s = &mut self.seats[seat];
            if let Some(grant) = s
                .innate_element
                .as_deref()
                .and_then(|element| crate::talents::innate_grant(info, element))
            {
                s.hand.push(grant);
            }
        }
        if let Some(info) = table.get(picked).filter(|info| matches!(info.talent_id, 144 | 258)) {
            let count = info.other_params.first().copied().unwrap_or(1);
            let min_realm = if info.desc.contains("筑基期以上") { 2 } else { 1 };
            if let Some(ct) = &self.cards {
                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                    for _ in 0..count {
                        if let Some(drawn) = pool.draw_talent(personal, |cid| {
                            ct.get(cid).is_some_and(|c| c.physique > 0.0 && c.realm >= min_realm)
                        }) {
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
        let from_foundation = table
            .get(picked)
            .is_some_and(|info| info.desc.contains("筑基期以上"));
        if let Some(count) = crate::talents::sword_offer_count(table, picked) {
            // 190 adds a lesson, not a random draw from the live deck.
            self.offer_sword(seat, count);
        }
        if let Some(draw_fx) = plan.draw_effect.take() {
            let opp = std::mem::take(&mut plan.opportunity_grants);
            self.apply_selected_talent_draw_effect(
                seat, picked, personal, from_foundation, draw_fx, opp,
            );
        }
        Ok(())
    }

    fn apply_selected_talent_grants(
        &mut self,
        seat: usize,
        picked: i64,
        personal: Option<(i64, Option<i64>)>,
    ) -> GlobalResult<()> {
        let Some(table) = &self.talents else {
            return Ok(());
        };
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
        } else if let Some((count, card_id)) = crate::talents::grant_card_on_select(table, picked) {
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
                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                    for _ in 0..count {
                        if let Some(drawn) = pool.draw_talent(personal, |cid| {
                            ct.get(cid).is_some_and(|info| {
                                info.realm >= min_realm
                                    && info.flags.contains(crate::cards::CardFlags::HAS_NEXT_STAR)
                                    && info.name.contains('剑')
                            })
                        }) {
                            self.seats[seat].hand.push(drawn + 10_000);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn draw_matching_to_hand(
        &mut self,
        seat: usize,
        personal: Option<(i64, Option<i64>)>,
        count: i64,
        pred: impl Fn(i64, Option<&crate::cards::CardTable>) -> bool,
    ) {
        if let Some(Some(pool)) = self.pools.get_mut(seat) {
            let cards = self.cards.as_deref();
            for _ in 0..count {
                if let Some(c) = pool.draw_talent(personal, |cid| pred(cid, cards)) {
                    self.seats[seat].hand.push(c);
                }
            }
        }
    }

    fn apply_selected_talent_draw_effect(
        &mut self,
        seat: usize,
        picked: i64,
        personal: Option<(i64, Option<i64>)>,
        from_foundation: bool,
        draw_fx: crate::talents::DrawEffectOnSelect,
        opportunity_grants: Vec<i64>,
    ) {
        let sect = self.seats[seat].profile.character_id / 1_000_000;
        let career = self.seats[seat].career_id;
        let level = self.seats[seat].level;
        match draw_fx {
            crate::talents::DrawEffectOnSelect::Any(count) => {
                // 7107 changes subsequent round starts, not the selection draw.
                if picked == 28 && self.seats[seat].talent_resonance_id == Some(118) && self.round >= 12 {
                    self.seats[seat].hand.push(46);
                } else if let Some(Some(pool)) = self.pools.get_mut(seat) {
                    let guaranteed = picked % 10_000 == 56 && self.seats[seat].talent_resonance_id == Some(90);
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
                self.draw_matching_to_hand(seat, personal, count, |cid, ct| {
                    ct.is_some_and(|t| t.realm(cid) == realm)
                });
            }
            crate::talents::DrawEffectOnSelect::Opportunity(_, _) => {
                self.seats[seat].hand.extend(opportunity_grants);
            }
            crate::talents::DrawEffectOnSelect::HealingSect(count) => {
                self.draw_matching_to_hand(seat, personal, count, |cid, ct| {
                    yixian_engine::replay::original_card_has_hp_gain(cid)
                        && ct.and_then(|t| t.get(cid)).is_some_and(|c| c.sect == Some(sect))
                });
            }
            crate::talents::DrawEffectOnSelect::Activation(count) => {
                self.draw_matching_to_hand(seat, personal, count, |cid, ct| {
                    ct.and_then(|t| t.get(cid)).is_some_and(|c| c.desc.contains("[激活]"))
                });
            }
            crate::talents::DrawEffectOnSelect::Named { count, fragment, life_cost: _, min_realm } => {
                // Any `命元减` cost is already paid by `immediate_life_delta`.
                self.draw_matching_to_hand(seat, personal, count, |cid, ct| {
                    ct.and_then(|t| t.get(cid))
                        .is_some_and(|info| info.realm >= min_realm && info.name.contains(&fragment))
                });
            }
        }
    }

    fn apply_breakthrough_held_talents(
        &mut self,
        seat: usize,
        personal: Option<(i64, Option<i64>)>,
        grants_from: usize,
    ) {
        if self.talents.is_none() {
            return;
        }
        self.apply_breakthrough_talent_194(seat, personal, grants_from);
        self.apply_breakthrough_talent_136(seat);
        // Deliver pending 道韵 after selection, before starting talent grants.
        let extra_lessons = self.deliver_due_daoyun(seat);
        self.apply_breakthrough_talent_24_and_266(seat);
        self.apply_innate_element_draw(seat, personal);
        let bt = {
            let table = self.talents.as_ref().expect("talents checked above");
            crate::talents::breakthrough_effects(
                table,
                &self.seats[seat].talents,
                self.seats[seat].level,
            )
        };
        self.seats[seat].extra_max_hp += bt.max_hp_delta;
        if let Some(draw_realm) = bt.innate_physique_draw_realm {
            self.apply_innate_physique_draw(seat, personal, draw_realm);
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
        if let Some(table) = &self.talents {
            crate::talents::transform_on_breakthrough(
                table,
                self.cards.as_deref(),
                &mut self.seats[seat],
            );
        }
    }

    fn apply_breakthrough_talent_194(
        &mut self,
        seat: usize,
        personal: Option<(i64, Option<i64>)>,
        grants_from: usize,
    ) {
        let Some(table) = &self.talents else { return };
        if !table.held_has_talent_id(&self.seats[seat].talents, 194) {
            return;
        }
        let Some(info) = table.find_by_talent_id(&self.seats[seat].talents, 194) else {
            return;
        };
        let n = info.other_params.get(1).copied().unwrap_or(4);
        let exp_cost = info.other_params.first().copied().unwrap_or(4);
        self.seats[seat].exp -= exp_cost;
        if self.seats[seat].xian_mo.held().contains(&23051) {
            self.seats[seat].exp -= 2;
            let s = &mut self.seats[seat];
            s.xian_mo.note_grants(&s.hand, grants_from);
            s.xian_mo.note_seen(&s.hand, &s.grid);
            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                let sect = s.profile.character_id / 1_000_000;
                let realms = (s.level - 1).max(1)..=s.level;
                let eligible = |cid| {
                    self.cards
                        .as_ref()
                        .is_some_and(|ct| realms.contains(&ct.realm(cid)))
                };
                // 23051 prioritizes the whole breakthrough batch.
                // Prefer fresh sect cards, then relax as stock runs out.
                for _ in 0..n + 2 {
                    let fresh = |cid| {
                        eligible(cid)
                            && !s
                                .xian_mo
                                .seen_base_cards
                                .contains(&crate::cards::base_id(cid))
                    };
                    let c = pool
                        .draw_talent(Some((sect, None)), fresh)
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

    fn apply_breakthrough_talent_136(&mut self, seat: usize) {
        let Some(table) = &self.talents else { return };
        if !table.held_has_talent_id(&self.seats[seat].talents, 136) {
            return;
        }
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
                self.cards
                    .as_ref()
                    .and_then(|cards| super::xianmo_hooks::grid0_wuxing(s, cards))
                    .map(|i| seals[[3, 0, 4, 1, 2][i]])
            } else {
                None
            };
            let seal = preferred.unwrap_or(seals[(roll % seals.len() as u64) as usize]);
            s.hand.push(seal);
        }
    }

    fn deliver_due_daoyun(&mut self, seat: usize) -> Vec<i64> {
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
        extra_lessons
    }

    fn apply_breakthrough_talent_24_and_266(&mut self, seat: usize) {
        let Some(table) = &self.talents else { return };
        if self.seats[seat].level >= 5 && table.held_has_talent_id(&self.seats[seat].talents, 24) {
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
        if table.held_has_talent_id(&self.seats[seat].talents, 266) {
            let s = &mut self.seats[seat];
            s.exp -= 1;
            if let Some(ct) = &self.cards {
                if ct.contains(381) {
                    s.hand.push(381);
                }
            }
        }
    }

    fn apply_innate_element_draw(
        &mut self,
        seat: usize,
        personal: Option<(i64, Option<i64>)>,
    ) {
        if let Some(element) = &self.seats[seat].innate_element {
            let tag = format!("element:{element}");
            let prev_realm = self.seats[seat].level - 1;
            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                let traits = &self.card_traits;
                let drawn = pool.draw_talent(personal, |cid| {
                    traits
                        .get(&crate::cards::base_id(cid))
                        .is_some_and(|ts| ts.contains(&tag))
                        && self
                            .cards
                            .as_ref()
                            .is_some_and(|ct| ct.realm(cid) >= prev_realm)
                });
                self.seats[seat].hand.push(drawn.unwrap_or(-1));
            }
        }
    }

    fn apply_innate_physique_draw(
        &mut self,
        seat: usize,
        personal: Option<(i64, Option<i64>)>,
        draw_realm: i64,
    ) {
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
                            .live_entries()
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
                        .is_some_and(|ct| ct.realm(cid) == draw_realm)
                });
                self.seats[seat].hand.push(c.unwrap_or(-1));
            }
        }
    }

    fn apply_selected_talent_immediate_gains(&mut self, seat: usize, picked: i64) {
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
    }

    fn finish_retraining_select(&mut self, seat: usize, picked: i64) {
        let s = &mut self.seats[seat];
        s.xian_mo.scroll_repick_pending = false;
        s.xian_mo.next_breakthrough_reduction = 0;
        if s.level == s.xian_mo.retrain_through_36004 {
            s.xian_mo.retrain_through_36004 = 0;
        }
        let parent = picked % 10_000;
        if let Some(choice) = crate::offers::sword_effects(parent)
            .iter()
            .position(|&id| id == picked)
        {
            self.record_sword_effect(seat, parent, choice);
        }
    }

    fn apply_breakthrough_post_hooks(&mut self, seat: usize, picked: i64) -> GlobalResult<()> {
        if let Some(ct) = &self.cards {
            let s = &mut self.seats[seat];
            crate::xian_mo::deliver_scrolls(
                &mut s.xian_mo,
                s.level,
                self.pools.get_mut(seat).and_then(Option::as_mut),
                Some(ct),
                &mut s.hand,
                &mut s.exp,
            )?;
        }
        self.resonance_grants(seat, self.seats[seat].level - 1, self.round, self.round);
        if self.upgrades_dream_cards(seat) {
            let tables = self.xianmo.clone().expect("dream tables pre-validated");
            let level = self.seats[seat].level;
            let cards = self.cards.clone();
            let s = &mut self.seats[seat];
            crate::xian_mo::upgrade_dream_cards_on_breakthrough(
                &tables, &s.xian_mo, level, cards.as_deref(), &mut s.hand, &mut s.grid,
            )?;
        }
        if self.seats[seat].level >= 3
            && self.seats[seat].xian_mo.held().contains(&24002)
            && self.seats[seat].xian_mo.temp_datas.get(&24002) != Some(&1)
        {
            let gain = self.xianmo.as_ref().and_then(|t| t.strategy(24002))
                .and_then(|r| r.other_params.first().copied()).unwrap_or(6);
            let s = &mut self.seats[seat];
            s.chance += gain;
            s.xian_mo.chance_cap_delta += gain;
            s.xian_mo.temp_datas.insert(24002, 1);
        }
        if self.seats[seat].level >= 5
            && self.seats[seat].xian_mo.held().contains(&7044)
            && self.seats[seat].xian_mo.temp_datas.get(&7044) != Some(&1)
        {
            let card = self.xianmo.as_ref().and_then(|t| t.strategy(7044))
                .and_then(|r| r.other_params.first().copied()).unwrap_or(216);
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
                &tables, &mut s.xian_mo, level, &mut s.chance, &mut s.extra_max_hp,
            );
            s.xian_mo.next_breakthrough_reduction = 0;
            let mut pick_rng = crate::offers::OfferRng::new(stream_seed(
                self.config.seed, seat, self.round, "xianmo30027",
            ));
            let hook_pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
            crate::xian_mo::apply_breakthrough_hooks_27200831(
                &tables, &mut s.xian_mo, character_id, level, cards_ref, &mut s.exp,
                &mut s.chance, &mut s.extra_max_hp, &mut s.hand, hook_pool, Vec::new(), &mut pick_rng,
            );
        }
        if self.seats[seat].xian_mo.held().contains(&26004) {
            self.seats[seat].xian_mo.counters.insert(26004, 0);
        }
        let parent = picked % 10_000;
        if let Some(choice) = crate::offers::sword_effects(parent).iter().position(|&id| id == picked) {
            self.record_sword_effect(seat, parent, choice);
        }
        Ok(())
    }
}
