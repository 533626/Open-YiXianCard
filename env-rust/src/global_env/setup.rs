//! Round orchestration: economy, replacement waves, deployment and reporting.

use super::batch::InvalidActionEvent;
use super::{
    BattleReport, GamePhase, GlobalAction, GlobalError, GlobalResult, MatchState, RoundReport,
    SeatPlan, SeatState, TalentChoiceRecord, SEAT_COUNT,
};

mod windows;

type Reprice<'a> = dyn FnMut(&MatchState, usize, &mut SeatPlan, bool) + 'a;

fn paid_layout(plan: &SeatPlan, seat: &SeatState) -> bool {
    plan.beam_budget.as_deref() == Some("none")
        && !plan.feed && !plan.upgrade && plan.preserve_deploy_slots
        && plan.beam_opponents.is_empty() && plan.final_beam_opponents.is_empty()
        && plan.post_refine_weights.is_none() && plan.deploy == seat.grid
}

impl MatchState {
    /// Record one counted invalid: increments the existing counter (the
    /// sole source of `invalid_actions`) and appends its witness event.
    fn note_invalid(
        &mut self,
        invalid: &mut usize,
        seat: usize,
        field: &str,
        raw_id: Option<i64>,
        reason: impl Into<String>,
    ) {
        *invalid += 1;
        self.invalid_events.push(InvalidActionEvent {
            round: self.round,
            seat,
            wave: self.invalid_wave,
            field: field.to_string(),
            raw_id,
            reason: reason.into(),
        });
    }

    fn take_bench_card_to_hand(
        &mut self,
        seat: usize,
        card: i64,
        allow_product_upgrade: bool,
        deploy: &[i64],
        invalid: &mut usize,
        field: &str,
    ) -> Option<usize> {
        if card == 0 {
            self.note_invalid(invalid, seat, field, Some(card), "stock_missing");
            return None;
        }
        let mut targets = vec![card];
        if allow_product_upgrade {
            for delta in [10_000_i64, 20_000_i64] {
                let up = card + delta;
                let total_up = self.seats[seat].hand.iter().filter(|&&x| x == up).count()
                    + self.seats[seat].grid.iter().filter(|&&x| x == up).count();
                let dep_up = deploy.iter().filter(|&&x| x == up).count();
                if total_up > dep_up {
                    targets.push(up);
                }
            }
        }
        for target in targets {
            if let Some(i) = self.seats[seat].hand.iter().position(|&c| c == target) {
                return Some(i);
            }
            if let Some(g) = self.seats[seat].grid.iter().position(|&c| c == target) {
                // MoveToHand appends the selected physical card; conversion cards
                // change to their linked ID, so looking up the old ID is incorrect.
                let i = self.seats[seat].hand.len();
                if let Err(e) = self.step(seat, GlobalAction::MoveToHand { grid_index: g }) {
                    self.note_invalid(invalid, seat, field, Some(card), e.to_string());
                    return None;
                }
                return Some(i);
            }
        }
        self.note_invalid(invalid, seat, field, Some(card), "stock_missing");
        None
    }

    fn hand_fusion_index(&self, seat: usize) -> Option<usize> {
        let table = self.cards.as_ref()?;
        let hand = &self.seats[seat].hand;
        hand.iter().enumerate().position(|(i, &c)| {
            hand[i + 1..].contains(&c) && crate::cards::hand_fuse_valid(table, c)
        })
    }

    fn grid_fusion_pair(&self, seat: usize) -> Option<(usize, usize)> {
        let table = self.cards.as_ref()?;
        let s = &self.seats[seat];
        s.grid.iter().enumerate().find_map(|(g, &c)| {
            if c == 0 || !crate::cards::fuse_game_valid(table, c) {
                return None;
            }
            s.hand.iter().position(|&h| h == c).map(|h| (h, g))
        })
    }

    /// Exhaust current stock (hand pairs first), then resolve any breakthrough
    /// and scan its grants as fresh stock. Opening Step 4 also owes a window
    /// when no fusion occurred, e.g. after a refine product or active use.
    fn atomic_fusion_window(
        &mut self,
        seat: usize,
        plan: &SeatPlan,
        invalid: &mut usize,
        choices: &mut Vec<TalentChoiceRecord>,
        mut window_due: bool,
    ) {
        loop {
            let (action, field, h) = if let Some(h) = self.hand_fusion_index(seat) {
                (GlobalAction::Feed { hand_index: h, grid_index: 0 }, "feed", h)
            } else if let Some((h, g)) = self.grid_fusion_pair(seat) {
                (GlobalAction::Upgrade { hand_index: h, grid_index: g }, "upgrade", h)
            } else if window_due {
                self.seat_talent_window(seat, plan, invalid, choices, None);
                window_due = false;
                continue;
            } else {
                break;
            };
            let card = self.seats[seat].hand[h];
            if let Err(e) = self.step(seat, action) {
                self.note_invalid(invalid, seat, field, Some(card), e.to_string());
                break;
            }
            if plan.defer_talent_select {
                self.seat_talent_window(seat, plan, invalid, choices, None);
                if !self.seats[seat].talent_candidates.is_empty() {
                    break;
                }
                window_due = false;
            } else {
                window_due = true;
            }
        }
    }

    fn exec_plan_economy(
        &mut self,
        seat: usize,
        plan: &mut SeatPlan,
        pre_round_seats: &[SeatState],
        invalid: &mut usize,
        choices_out: &mut Vec<TalentChoiceRecord>,
        reprice: &mut Option<&mut Reprice<'_>>,
    ) -> usize {
        if self.seats[seat].eliminated {
            return 0;
        }
        let apply = |m: &mut Self,
                     action: GlobalAction,
                     invalid: &mut usize,
                     field: &str,
                     raw_id: Option<i64>| {
            if let Err(e) = m.step(seat, action) {
                m.note_invalid(invalid, seat, field, raw_id, e.to_string());
            }
        };
        self.drain_card_picks(seat, plan, invalid);
        for &strategy_id in &plan.xianmo_uses {
            apply(
                self,
                GlobalAction::UseXianMo { strategy_id },
                invalid,
                "xianmoUses",
                Some(strategy_id),
            );
            self.drain_card_picks(seat, plan, invalid);
        }
        if let Some(effect) = plan.xianmo_fumo_effect {
            apply(
                self,
                GlobalAction::SelectFuMoGrid { strategy_id: 30005, grid: 0, effect: Some(effect) },
                invalid,
                "xianmoFumoEffect",
                Some(effect),
            );
        }
        for &(strategy_id, grid) in &plan.xianmo_fumo_grids {
            apply(
                self,
                GlobalAction::SelectFuMoGrid { strategy_id, grid, effect: None },
                invalid,
                "xianmoFumoGrids",
                Some(strategy_id),
            );
        }
        if let Some(reprice) = reprice.as_deref_mut() {
            // A native policy selected physical hand slots. Product effects may
            // transform a later slot in place; pay its actual receipt, not a stale ID.
            let mut slots = Vec::new();
            let mut expected = self.seats[seat].hand.clone();
            let grid = self.seats[seat].grid.clone();
            for &card in &plan.refine_products {
                match expected.iter().position(|&c| c == card) {
                    Some(i) => { expected[i] = 0; slots.push(i); }
                    None => self.note_invalid(invalid, seat, "refineProducts", Some(card), "stock_missing"),
                }
            }
            expected.retain(|&c| c != 0);
            for n in 0..slots.len() {
                let i = slots[n];
                let card = self.seats[seat].hand[i];
                if self.cards.as_ref().is_some_and(|t| t.card_type(card) == crate::cards::CARD_TYPE_REFINE) {
                    if let Err(e) = self.step(seat, GlobalAction::RefineProduct { hand_index: i }) {
                        self.note_invalid(invalid, seat, "refineProducts", Some(card), e.to_string());
                    } else {
                        for j in &mut slots[n + 1..] { if *j > i { *j -= 1; } }
                    }
                }
            }
            if self.seats[seat].hand != expected || self.seats[seat].grid != grid {
                reprice(self, seat, plan, true);
            }
        } else {
        for &card in &plan.refine_products {
            match self.seats[seat].hand.iter().position(|&c| c == card) {
                Some(i) => apply(
                    self,
                    GlobalAction::RefineProduct { hand_index: i },
                    invalid,
                    "refineProducts",
                    Some(card),
                ),
                None => self.note_invalid(invalid, seat, "refineProducts", Some(card), "stock_missing"),
            }
        }
        }
        if plan.defer_talent_select {
            self.seat_talent_window(seat, plan, invalid, choices_out, None);
            if !self.seats[seat].talent_candidates.is_empty() {
                return 0;
            }
        }
        if plan.deploy.is_empty()
            && plan.feed
            && plan.upgrade
            && plan.refine_cards.is_empty()
            && plan.replace_cards.is_empty()
        {
            self.atomic_fusion_window(seat, plan, invalid, choices_out, true);
            return 0;
        }
        if plan.feed {
            for _ in 0..16 {
                let dup = (0..self.seats[seat].hand.len()).find(|&i| {
                    let c = self.seats[seat].hand[i];
                    let hand_c = self.seats[seat].hand.iter().filter(|&&x| x == c).count();
                    if hand_c < 2 {
                        return false;
                    }
                    let valid = self
                        .cards
                        .as_ref()
                        .map(|t| crate::cards::hand_fuse_valid(t, c))
                        .unwrap_or(false);
                    if !valid {
                        return false;
                    }
                    let grid_c = self.seats[seat].grid.iter().filter(|&&x| x == c).count();
                    let reserved = plan.refine_cards.iter().filter(|&&x| x == c).count()
                        + plan.replace_cards.iter().filter(|&&x| x == c).count();
                    hand_c + grid_c >= reserved + 2
                });
                match dup {
                    Some(i) => {
                        if self
                            .step(
                                seat,
                                GlobalAction::Feed {
                                    hand_index: i,
                                    grid_index: 0,
                                },
                            )
                            .is_err()
                        {
                            break;
                        }
                    }
                    None => break,
                }
            }
        }
        if plan.upgrade {
            for _ in 0..8 {
                let pair = (0..self.seats[seat].grid.len()).find_map(|g| {
                    let card = self.seats[seat].grid[g];
                    if card == 0 {
                        return None;
                    }
                    let valid = self
                        .cards
                        .as_ref()
                        .map(|t| crate::cards::fuse_game_valid(t, card))
                        .unwrap_or(false);
                    if !valid {
                        return None;
                    }
                    let h = self.seats[seat].hand.iter().position(|&c| c == card)?;
                    if !plan.deploy.is_empty() {
                        let s = &self.seats[seat];
                        let total_card = s.hand.iter().filter(|&&x| x == card).count()
                            + s.grid.iter().filter(|&&x| x == card).count();
                        let reserved = plan.refine_cards.iter().filter(|&&x| x == card).count()
                            + plan.replace_cards.iter().filter(|&&x| x == card).count();
                        if total_card < reserved + 2 {
                            return None;
                        }
                        let cur_up1 = s.hand.iter().filter(|&&x| x == card + 10_000).count()
                            + s.grid.iter().filter(|&&x| x == card + 10_000).count();
                        let cur_up2 = s.hand.iter().filter(|&&x| x == card + 20_000).count()
                            + s.grid.iter().filter(|&&x| x == card + 20_000).count();
                        let dep_up1 = plan.deploy.iter().filter(|&&x| x == card + 10_000).count();
                        let dep_up2 = plan.deploy.iter().filter(|&&x| x == card + 20_000).count();
                        let need_1 = dep_up1 > cur_up1;
                        let need_2 = dep_up2 > cur_up2 && (cur_up1 >= 1 || total_card >= 4);
                        if !need_1 && !need_2 {
                            return None;
                        }
                    }
                    Some((h, g))
                });
                match pair {
                    Some((h, g)) => {
                        if self
                            .step(
                                seat,
                                GlobalAction::Upgrade {
                                    hand_index: h,
                                    grid_index: g,
                                },
                            )
                            .is_err()
                        {
                            break;
                        }
                    }
                    None => break,
                }
            }
        }
        let allow_product_upgrade = !plan.refine_products.is_empty();
        for &card in &plan.refine_cards {
            if let Some(i) = self.take_bench_card_to_hand(
                seat,
                card,
                allow_product_upgrade,
                &plan.deploy,
                invalid,
                "refineCards",
            ) {
                apply(
                    self,
                    GlobalAction::Refine { hand_index: i },
                    invalid,
                    "refineCards",
                    Some(card),
                );
            }
        }
        self.seat_talent_window(seat, plan, invalid, choices_out, None);
        if plan.defer_talent_select && !self.seats[seat].talent_candidates.is_empty() {
            return 0;
        }
        if let Some(reprice) = reprice.as_deref_mut() {
            let mut stock = self.seats[seat].hand.clone();
            stock.extend_from_slice(&self.seats[seat].grid);
            if plan.replace_cards.iter().any(|card| match stock.iter().position(|c| c == card) {
                Some(i) => { stock.remove(i); false }
                None => true,
            }) {
                reprice(self, seat, plan, false);
            }
        }
        let bt_reduced_chance = self.seats[seat].chance < pre_round_seats[seat].chance;
        let mut executed = 0;
        for &card in &plan.replace_cards {
            if bt_reduced_chance && !self.can_replace(seat) {
                break;
            }
            if let Some(i) = self.take_bench_card_to_hand(
                seat,
                card,
                allow_product_upgrade,
                &plan.deploy,
                invalid,
                "replaceCards",
            ) {
                match self.step(seat, GlobalAction::Replace { hand_index: i }) {
                    Ok(_) => executed += 1,
                    Err(e) => {
                        self.note_invalid(invalid, seat, "replaceCards", Some(card), e.to_string())
                    }
                }
            }
        }
        executed
    }

    fn exec_plan_deploy_and_post(
        &mut self,
        seat: usize,
        plan: &SeatPlan,
        pre_round_seats: &[SeatState],
        invalid: &mut usize,
        choices_out: &mut Vec<TalentChoiceRecord>,
    ) -> Option<[f64; 12]> {
        if self.seats[seat].eliminated || paid_layout(plan, &self.seats[seat]) {
            return None;
        }
        let apply = |m: &mut Self,
                     action: GlobalAction,
                     invalid: &mut usize,
                     field: &str,
                     raw_id: Option<i64>| {
            if let Err(e) = m.step(seat, action) {
                m.note_invalid(invalid, seat, field, raw_id, e.to_string());
            }
        };
        for g in 0..self.seats[seat].grid.len() {
            if self.seats[seat].grid[g] != 0 {
                apply(
                    self,
                    GlobalAction::MoveToHand { grid_index: g },
                    invalid,
                    "deploy",
                    Some(self.seats[seat].grid[g]),
                );
            }
        }
        if plan.feed || plan.upgrade || !plan.beam_opponents.is_empty() {
            let mut post_fused = false;
            for _ in 0..16 {
                let dup = (0..self.seats[seat].hand.len()).find(|&i| {
                    let c = self.seats[seat].hand[i];
                    let valid = self
                        .cards
                        .as_ref()
                        .map(|t| crate::cards::hand_fuse_valid(t, c))
                        .unwrap_or(false);
                    if !valid {
                        return false;
                    }
                    let hand_c = self.seats[seat].hand.iter().filter(|&&x| x == c).count();
                    let dep_c = plan.deploy.iter().filter(|&&x| x == c).count();
                    hand_c >= 2 + dep_c.saturating_sub(1)
                });
                match dup {
                    Some(i) => {
                        if self
                            .step(
                                seat,
                                GlobalAction::Feed {
                                    hand_index: i,
                                    grid_index: 0,
                                },
                            )
                            .is_err()
                        {
                            break;
                        }
                        post_fused = true;
                    }
                    None => break,
                }
            }
            if post_fused {
                self.seat_talent_window(seat, plan, invalid, choices_out, None);
            }
        }
        let mut working_deploy = if plan.deploy.is_empty() {
            plan.beam_seed.clone()
        } else {
            plan.deploy.clone()
        };
        let mut avail_hand = self.seats[seat].hand.clone();
        let mut claimed: Vec<bool> = vec![false; working_deploy.len()];
        for (slot, &c) in working_deploy.iter().enumerate() {
            if c == 0 {
                claimed[slot] = true;
                continue;
            }
            if let Some(pos) = avail_hand.iter().position(|&x| x == c) {
                avail_hand.remove(pos);
                claimed[slot] = true;
            }
        }
        for slot in 0..claimed.len() {
            if claimed[slot] {
                continue;
            }
            let c = working_deploy[slot];
            if let Some(pos) = avail_hand.iter().position(|&x| x == c + 10_000) {
                avail_hand.remove(pos);
                working_deploy[slot] = c + 10_000;
                claimed[slot] = true;
            } else if let Some(pos) = avail_hand.iter().position(|&x| x == c + 20_000) {
                avail_hand.remove(pos);
                working_deploy[slot] = c + 20_000;
                claimed[slot] = true;
            }
        }
        let mut working_deploy: Vec<i64> = working_deploy
            .into_iter()
            .zip(claimed.iter())
            .filter_map(|(c, &ok)| if ok { Some(c) } else { plan.preserve_deploy_slots.then_some(0) })
            .collect();
        let post_opps: &[usize] = if !plan.final_beam_opponents.is_empty() {
            &plan.final_beam_opponents
        } else {
            &plan.beam_opponents
        };
        let skip_beam = match plan.beam_budget.as_deref() {
            None | Some("full") | Some("lite") => false,
            Some("none") => true,
            Some(budget) => {
                self.note_invalid(
                    invalid,
                    seat,
                    "beamBudget",
                    None,
                    format!("invalid beamBudget: {budget}"),
                );
                true
            }
        };
        if !post_opps.is_empty() && !skip_beam {
            let pre = &pre_round_seats[seat];
            let cur = &self.seats[seat];
            let target_changed = !plan.final_beam_opponents.is_empty()
                && plan.final_beam_opponents != plan.beam_opponents;
            let changed = target_changed
                || plan.fast_beam
                || !plan.replace_cards.is_empty()
                || !plan.refine_products.is_empty()
                || self.round == 2
                || self.round == 4
                || self.round == 15
                || cur.level != pre.level
                || cur.talents != pre.talents
                || cur.extra_max_hp != pre.extra_max_hp
                || cur.perms != pre.perms
                || working_deploy != plan.deploy
                || working_deploy.is_empty()
                || working_deploy.len() < cur.grid.len();
            if changed {
                let deployable_hand: Vec<i64> = cur
                    .hand
                    .iter()
                    .copied()
                    .filter(|&c| {
                        yixian_engine::original_card_definition_by_id(c).is_some()
                            && self.cards.as_ref().map_or_else(
                                || !crate::cards::upgrade_material(c),
                                |ct| crate::policy::deployable(ct, c),
                            )
                    })
                    .collect();
                if !deployable_hand.is_empty() {
                    let mut rem_pool = deployable_hand.clone();
                    let mut front = Vec::with_capacity(working_deploy.len());
                    for &c in &working_deploy {
                        if let Some(pos) = rem_pool.iter().position(|&x| x == c) {
                            rem_pool.remove(pos);
                            front.push(c);
                        }
                    }
                    let mut post_pool = front.clone();
                    post_pool.extend(rem_pool);
                    let seed_opt = if front.is_empty() {
                        None
                    } else {
                        Some(front.as_slice())
                    };
                    let best = if plan.beam_budget.as_deref() == Some("lite") {
                        self.beam_deploy_lite_inner(
                            seat,
                            &post_pool,
                            cur.grid.len(),
                            post_opps,
                            None,
                            seed_opt,
                            Some(&cur.hand),
                            plan.beam_physique_weight.unwrap_or_default(),
                        )
                    } else {
                        self.beam_deploy_inner(
                            seat,
                            &post_pool,
                            cur.grid.len(),
                            post_opps,
                            None,
                            seed_opt,
                            false,
                            Some(&cur.hand),
                            plan.beam_physique_weight.unwrap_or_default(),
                        )
                    };
                    match best {
                        Ok(deploy) if !deploy.is_empty() => working_deploy = deploy,
                        Err(e) if super::robust_beam_enabled() => {
                            self.note_invalid(invalid, seat, "beamBudget", None, e.to_string());
                        }
                        _ => {}
                    }
                }
            }
        }
        let mut post_grad = [0.0f64; 12];
        let mut ran_post_refine = false;
        if let Some(w) = plan.post_refine_weights.as_ref().filter(|w| w.len() == 12) {
            if !plan.post_refine_greedy {
                ran_post_refine = true;
            }
            let mut rest = self.seats[seat].hand.clone();
            for &c in working_deploy.iter() {
                if let Some(pos) = rest.iter().position(|&x| x == c) {
                    rest.remove(pos);
                }
            }
            let mut bench: Vec<i64> = rest
                .into_iter()
                .filter(|&c| {
                    if c == 0 || c == crate::cards::HEART_BLOOD_SWORD_ID {
                        return false;
                    }
                    if crate::cards::card_star(c) >= 3 {
                        return false;
                    }
                    if let Some(table) = self.cards.as_ref() {
                        if table.card_type(c) == crate::cards::CARD_TYPE_REFINE
                            || table.card_type(c) == crate::cards::CARD_TYPE_CHANGE
                        {
                            return false;
                        }
                        if !crate::cards::is_refinable_normal(table, c) {
                            return false;
                        }
                    }
                    true
                })
                .collect();
            if let Some(table) = self.cards.as_ref() {
                bench.sort_by_key(|&c| (crate::cards::card_star(c), table.realm(c), c));
            } else {
                bench.sort_by_key(|&c| (crate::cards::card_star(c), 0, c));
            }
            if !bench.is_empty() {
                let level = self.seats[seat].level;
                let exp = self.seats[seat].exp;
                let chance = self.seats[seat].chance;
                let actor = &self.seats[seat];
                let refine_gives_exp = actor.refine_physique_gain(self.talents.as_deref()).is_none();
                let shortfall = self.breakthrough_shortfall(actor, self.round);
                let mut opp_exps: Vec<i64> = self.planning_rivals()
                    .iter()
                    .enumerate()
                    .filter(|(o, s)| *o != seat && !s.eliminated)
                    .map(|(_, s)| s.exp)
                    .collect();
                opp_exps.sort_unstable();
                let exp_def: f64 = if opp_exps.is_empty() {
                    0.0
                } else {
                    let med = opp_exps[opp_exps.len() / 2] as f64;
                    ((med - exp as f64) / 20.0).clamp(-1.0, 1.0)
                };
                let round_num = self.round as f64;
                let lv_f = level as f64 / crate::levels::LEVEL_HUA_SHEN as f64;
                let max_lv_f = if level >= crate::levels::LEVEL_HUA_SHEN { 1.0 } else { 0.0 };
                let fanqu_f = if refine_gives_exp { 0.0 } else { 1.0 };
                let ch_f = (chance.min(25) as f64) / 15.0;
                let rd_f = (round_num.min(20.0)) / 18.0;
                let mut cur_rem = bench.len();
                let denom = (bench.len().saturating_sub(1).max(1)) as f64;
                let deploy_bases: Vec<i64> = working_deploy
                    .iter()
                    .filter(|&&c| c != 0 && crate::cards::card_star(c) < 3)
                    .map(|&c| crate::cards::base_id(c))
                    .collect();
                let mut bench_base_counts: std::collections::HashMap<i64, usize> =
                    std::collections::HashMap::new();
                for &bc in bench.iter() {
                    if bc == crate::cards::HEART_BLOOD_SWORD_ID
                        || crate::cards::card_star(bc) >= 3
                    {
                        continue;
                    }
                    let bb = crate::cards::base_id(bc);
                    *bench_base_counts.entry(bb).or_insert(0) += 1;
                }
                let greedy = plan.post_refine_greedy;
                let mut refined_exp: i64 = 0;
                for (i, &c) in bench.iter().enumerate() {
                    let gain = if refine_gives_exp {
                        crate::cards::refine_exp_gain(c)
                    } else {
                        0
                    };
                    if refine_gives_exp && shortfall.is_some_and(|gap| refined_exp + gain >= gap) {
                        continue;
                    }
                    let star = crate::cards::card_star(c);
                    let base = crate::cards::base_id(c);
                    let has_pair = deploy_bases.contains(&base)
                        || bench_base_counts.get(&base).copied().unwrap_or(0) >= 2;
                    let realm = self
                        .cards
                        .as_ref()
                        .map(|t| t.realm(c))
                        .unwrap_or(1)
                        .clamp(1, 5);
                    let realm_frac = ((realm - 1) as f64) / 4.0;
                    let rank_q = (i as f64 / denom).max(2.0 * realm_frac);
                    let feat = [
                        1.0,
                        if star == 1 { 1.0 } else { 0.0 },
                        if star >= 2 { 1.0 } else { 0.0 },
                        if has_pair { 1.0 } else { 0.0 },
                        rank_q,
                        lv_f,
                        max_lv_f,
                        exp_def,
                        (cur_rem as f64) / 12.0,
                        fanqu_f,
                        ch_f,
                        rd_f,
                    ];
                    let logit: f64 =
                        w.iter().zip(feat.iter()).map(|(a, b)| a * b).sum();
                    let prob = 1.0 / (1.0 + (-logit).exp());
                    let take = if greedy {
                        prob > 0.5
                    } else {
                        let s = super::stream_seed(
                            self.config.seed,
                            seat,
                            self.round,
                            &format!("post_refine:{i}"),
                        );
                        (super::splitmix64(s) as f64) / (u64::MAX as f64) < prob
                    };
                    if !greedy {
                        let delta = (if take { 1.0 } else { 0.0 }) - prob;
                        for j in 0..12 {
                            post_grad[j] += delta * feat[j];
                        }
                    }
                    if !take {
                        continue;
                    }
                    cur_rem = cur_rem.saturating_sub(1);
                    if let Some(cnt) = bench_base_counts.get_mut(&base) {
                        *cnt = cnt.saturating_sub(1);
                    }
                    if let Some(h) = self.seats[seat].hand.iter().position(|&x| x == c) {
                        let _ = self.step(seat, GlobalAction::Refine { hand_index: h });
                        refined_exp += gain;
                    }
                }
            }
        }
        for (slot, &card) in working_deploy.iter().enumerate() {
            if slot >= self.seats[seat].grid.len() {
                break;
            }
            if card == 0 {
                continue;
            }
            if yixian_engine::original_card_definition_by_id(card).is_none() {
                self.note_invalid(invalid, seat, "deploy", Some(card), "no_battle_definition");
                continue;
            }
            match self.seats[seat].hand.iter().position(|&c| c == card) {
                Some(h) => apply(
                    self,
                    GlobalAction::MoveToGrid {
                        hand_index: h,
                        grid_index: slot,
                    },
                    invalid,
                    "deploy",
                    Some(card),
                ),
                None => self.note_invalid(invalid, seat, "deploy", Some(card), "stock_missing"),
            }
        }
        if ran_post_refine {
            Some(post_grad)
        } else {
            None
        }
    }

    /// Phase A of `play_round`: run selection windows (career/daoyun/xianmo/talent)
    /// and Steps 0–4 of each seat plan (up through Wave-1 replaces). Leaves the match
    /// in `GamePhase::Arrange` so callers may inspect updated hands/pools and optionally
    /// issue follow-up `apply_replace_wave` calls before `finish_round`.
    pub fn begin_round_economy(&mut self, plans: &[SeatPlan]) -> GlobalResult<[usize; SEAT_COUNT]> {
        let before = self.begin_round_menus(plans)?;
        Ok(self.execute_round_economy(plans, before))
    }

    pub(crate) fn begin_round_menus(&mut self, plans: &[SeatPlan]) -> GlobalResult<Vec<SeatState>> {
        if plans.len() != SEAT_COUNT {
            return Err(GlobalError::IllegalAction(format!(
                "expected {SEAT_COUNT} seat plans, got {}",
                plans.len()
            )));
        }
        SeatPlan::reject_memory_outside_wave(plans)?;
        self.pending_round_invalid = 0;
        self.invalid_wave = 1;
        self.invalid_events.clear();
        self.pending_round_talent_choices.clear();
        self.pending_round_card_picks.clear();
        for (seat, plan) in plans.iter().enumerate() {
            self.pending_talent_ranks[seat].clone_from(&plan.talent_rank);
            self.pending_xianmo_card_ranks[seat].clone_from(&plan.xianmo_card_rank);
        }
        self.pending_pick_indices =
            std::array::from_fn(|s| plans[s].xianmo_card_picks.iter().copied().collect());
        if self.phase == GamePhase::MatchEnd {
            return Ok(Vec::new());
        }
        let round = self.round;
        let mut invalid = 0usize;
        let mut talent_choices = Vec::new();
        self.ensure_windows();
        let pre_round_seats = self.seats.clone();
        if round == 2 {
            self.phase = GamePhase::CareerSelect;
            for seat in 0..SEAT_COUNT {
                if self.seats[seat].eliminated || self.seats[seat].career_id.is_some() {
                    continue;
                }
                if let Some(career_id) = plans[seat].career_id {
                    if let Err(e) = self.step(seat, GlobalAction::SelectCareer { career_id }) {
                        self.note_invalid(&mut invalid, seat, "careerId", Some(career_id), e.to_string());
                    }
                }
            }
        }
        for (seat, plan) in plans.iter().enumerate() {
            if self.seats[seat].eliminated || !self.refresh_planned_daoyun(seat, plan, &mut invalid) {
                continue;
            }
            let n = self.seats[seat].daoyun_candidates.len();
            if n > 0 {
                self.daoyun_window(seat, plan.daoyun_choice.unwrap_or(0).min(n - 1), &mut invalid);
            }
        }
        self.phase = GamePhase::Arrange;
        if round >= 2 {
            for seat in 0..SEAT_COUNT {
                if self.seats[seat].eliminated || self.seats[seat].career_id.is_some() {
                    continue;
                }
                if let Some(career_id) = plans[seat].career_id {
                    if let Err(e) = self.step(seat, GlobalAction::SelectCareer { career_id }) {
                        self.note_invalid(&mut invalid, seat, "careerId", Some(career_id), e.to_string());
                    }
                }
            }
        }
        self.select_xianmo_windows(plans, &mut invalid);
        for (seat, plan) in plans.iter().enumerate() {
            self.refresh_planned_talents(seat, plan, &mut invalid);
        }
        self.talent_window(plans, &mut invalid, &mut talent_choices, true);
        for seat in 0..SEAT_COUNT {
            while !self.seats[seat].eliminated && !self.seats[seat].pending_fzjx_levels.is_empty() {
                let level = self.seats[seat].pending_fzjx_levels[0];
                if plans[seat].fzjx_careers.contains_key(&level) && self.seats[seat].career_id.is_some() {
                    // An invalid explicit choice must not be replaced by the default.
                    self.apply_planned_fzjx(seat, &plans[seat], &mut invalid);
                    break;
                }
                let career_id = plans[seat]
                    .career_id
                    .or(self.seats[seat].career_id)
                    .unwrap_or(1);
                if let Err(e) = self.step(seat, GlobalAction::SelectCareer { career_id }) {
                    self.note_invalid(&mut invalid, seat, "fzjxCareerId", Some(career_id), e.to_string());
                    break;
                }
            }
        }
        self.pending_round_invalid = invalid;
        self.pending_round_talent_choices = talent_choices;
        Ok(pre_round_seats)
    }

    pub(crate) fn execute_round_economy(
        &mut self, plans: &[SeatPlan], pre_round_seats: Vec<SeatState>,
    ) -> [usize; SEAT_COUNT] {
        self.execute_round_economy_inner(&mut plans.to_vec(), pre_round_seats, None)
    }

    pub(crate) fn execute_round_economy_reprice(
        &mut self, plans: &mut [SeatPlan], pre_round_seats: Vec<SeatState>,
        reprice: &mut Reprice<'_>,
    ) -> [usize; SEAT_COUNT] {
        self.execute_round_economy_inner(plans, pre_round_seats, Some(reprice))
    }

    fn execute_round_economy_inner(
        &mut self, plans: &mut [SeatPlan], pre_round_seats: Vec<SeatState>,
        mut reprice: Option<&mut Reprice<'_>>,
    ) -> [usize; SEAT_COUNT] {
        let mut executed = [0; SEAT_COUNT];
        if self.phase == GamePhase::MatchEnd {
            return executed;
        }
        let mut invalid = self.pending_round_invalid;
        let mut talent_choices = std::mem::take(&mut self.pending_round_talent_choices);
        for seat in 0..SEAT_COUNT {
            executed[seat] = self.exec_plan_economy(
                seat,
                &mut plans[seat],
                &pre_round_seats,
                &mut invalid,
                &mut talent_choices,
                &mut reprice,
            );
        }
        self.pending_round_invalid = invalid;
        self.pending_round_talent_choices = talent_choices;
        self.pending_pre_round_seats = pre_round_seats;
        executed
    }

    fn refresh_planned_daoyun(&mut self, seat: usize, plan: &SeatPlan, invalid: &mut usize) -> bool {
        let count = plan.daoyun_refreshes.unwrap_or(0);
        if count == 0 {
            return true;
        }
        if count > self.seats[seat].daoyun_refreshes() as usize {
            self.note_invalid(invalid, seat, "daoyunRefreshes", None, "insufficient daoyun refreshes");
            return false;
        }
        let previous = self.phase;
        self.phase = GamePhase::DaoyunSelect;
        let result = (0..count).try_for_each(|_| self.step(seat, GlobalAction::RefreshDaoyunOffer).map(|_| ()));
        self.phase = previous;
        if let Err(error) = result {
            self.note_invalid(invalid, seat, "daoyunRefreshes", None, error.to_string());
            return false;
        }
        true
    }

    fn daoyun_window(&mut self, seat: usize, choice_index: usize, invalid: &mut usize) {
        let raw = self.seats[seat].daoyun_candidates.get(choice_index).copied();
        let phase = self.phase;
        self.phase = GamePhase::DaoyunSelect;
        if let Err(e) = self.step(seat, GlobalAction::SelectDaoyun { choice_index }) {
            self.note_invalid(invalid, seat, "daoyunChoice", raw, e.to_string());
        }
        self.phase = phase;
    }

    fn memory_fuse_wave(
        &mut self,
        seat: usize,
        plan: &SeatPlan,
        [source, target]: [i64; 2],
        invalid: &mut usize,
    ) {
        let s = &self.seats[seat];
        let field = "memoryFuse";
        if plan.conflicts_with_memory_fuse() {
            self.note_invalid(invalid, seat, field, Some(source), "requires_single_action");
            return;
        }
        if s.eliminated || !s.talent_candidates.is_empty() || s.xian_mo.pending_card_pick.is_some() {
            self.note_invalid(invalid, seat, field, Some(source), "seat_window_unavailable");
            return;
        }
        let Some(first) = s.hand.iter().position(|&c| c == source) else {
            self.note_invalid(invalid, seat, field, Some(source), "stock_missing");
            return;
        };
        let Some(second) = s.hand.iter().enumerate().position(|(i, &c)| i != first && c == target) else {
            self.note_invalid(invalid, seat, field, Some(target), "stock_missing");
            return;
        };
        if let Err(e) = self.step(seat, GlobalAction::FuseMemory { first, second }) {
            self.note_invalid(invalid, seat, field, Some(source), e.to_string());
        }
    }

    /// Execute one follow-up replace wave (Wave 2..N) after `begin_round_economy`,
    /// resolving refine breakthroughs before replacements and fusing the resulting stock.
    pub fn apply_replace_wave(&mut self, plans: &[SeatPlan]) -> GlobalResult<[usize; SEAT_COUNT]> {
        if plans.len() != SEAT_COUNT {
            return Err(GlobalError::IllegalAction(format!(
                "expected {SEAT_COUNT} seat plans, got {}",
                plans.len()
            )));
        }
        self.check_memory_wave(plans)?;
        let mut executed = [0; SEAT_COUNT];
        if self.phase == GamePhase::MatchEnd {
            return Ok(executed);
        }
        self.invalid_wave += 1;
        let mut invalid = self.pending_round_invalid;
        let mut talent_choices = std::mem::take(&mut self.pending_round_talent_choices);
        for (seat, plan) in plans.iter().enumerate() {
            if let Some(pair) = plan.memory_fuse {
                self.memory_fuse_wave(seat, plan, pair, &mut invalid);
                continue;
            }
            if self.seats[seat].eliminated {
                continue;
            }
            // Refining 9020014 opens a new menu. Only act on an explicit follow-up.
            if self.refresh_planned_daoyun(seat, plan, &mut invalid) {
                if let Some(choice_index) = plan.daoyun_choice {
                    self.daoyun_window(seat, choice_index, &mut invalid);
                }
            }
            let xian_mo = &self.seats[seat].xian_mo;
            if let Some(choice_index) = plan.xianmo_choice {
                if xian_mo.suan_ni.as_ref().is_some_and(|visit| visit.id == i64::from(self.round)) {
                    if let Err(e) = self.step(seat, GlobalAction::SelectXianMo { choice_index }) {
                        self.note_invalid(&mut invalid, seat, "xianmoChoice", Some(choice_index as i64), e.to_string());
                    } else {
                        // A second offer can unlock a breakthrough immediately
                        // (XianMoStrategyDesc_25011), even in an otherwise idle wave.
                        self.ensure_windows_for(std::iter::once(seat));
                    }
                }
            }
            self.pending_pick_indices[seat].extend(plan.xianmo_card_picks.iter().copied());
            self.drain_card_picks(seat, plan, &mut invalid);
            let reduction = self.seats[seat].xian_mo.next_breakthrough_reduction;
            for &strategy_id in &plan.xianmo_uses {
                if let Err(e) = self.step(seat, GlobalAction::UseXianMo { strategy_id }) {
                    self.note_invalid(&mut invalid, seat, "xianmoUses", Some(strategy_id), e.to_string());
                }
                self.drain_card_picks(seat, plan, &mut invalid);
            }
            // 2012/24001 can cross a threshold without any cultivation gain.
            // Offer the choice on this receipt, even in a use-only wave.
            if self.seats[seat].xian_mo.next_breakthrough_reduction != reduction {
                self.ensure_windows_for(std::iter::once(seat));
            }
            self.apply_planned_fzjx(seat, plan, &mut invalid);
            self.refresh_planned_talents(seat, plan, &mut invalid);
            if !self.seats[seat].talent_candidates.is_empty()
                && (plan.talent_choice.is_some()
                    || !plan.defer_talent_select
                    || !plan.talent_rank.is_empty())
            {
                self.seat_talent_window(
                    seat,
                    plan,
                    &mut invalid,
                    &mut talent_choices,
                    plan.talent_choice,
                );
            }
            if plan.defer_talent_select && !self.seats[seat].talent_candidates.is_empty() {
                continue;
            }
            if !plans[seat].upgrade
                && plans[seat].refine_products.is_empty()
                && plans[seat].refine_cards.is_empty()
                && plans[seat].replace_cards.is_empty()
            {
                continue;
            }
            let allow_product_upgrade = !plans[seat].refine_products.is_empty();
            for &card in &plans[seat].refine_products {
                match self.seats[seat].hand.iter().position(|&c| c == card) {
                    Some(i) => {
                        if let Err(e) = self.step(seat, GlobalAction::RefineProduct { hand_index: i })
                        {
                            self.note_invalid(&mut invalid, seat, "refineProducts", Some(card), e.to_string());
                        }
                    }
                    None => {
                        self.note_invalid(&mut invalid, seat, "refineProducts", Some(card), "stock_missing")
                    }
                }
            }
            if plans[seat].defer_talent_select {
                self.seat_talent_window(seat, &plans[seat], &mut invalid, &mut talent_choices, None);
                if !self.seats[seat].talent_candidates.is_empty() {
                    continue;
                }
            }
            for &card in &plans[seat].refine_cards {
                if let Some(i) = self.take_bench_card_to_hand(
                    seat,
                    card,
                    allow_product_upgrade,
                    &plans[seat].deploy,
                    &mut invalid,
                    "refineCards",
                ) {
                    if let Err(e) = self.step(seat, GlobalAction::Refine { hand_index: i }) {
                        self.note_invalid(&mut invalid, seat, "refineCards", Some(card), e.to_string());
                    }
                }
            }
            if !plans[seat].refine_cards.is_empty() || !plans[seat].refine_products.is_empty() {
                self.seat_talent_window(seat, &plans[seat], &mut invalid, &mut talent_choices, None);
            }
            if plans[seat].defer_talent_select && !self.seats[seat].talent_candidates.is_empty() {
                continue;
            }
            for &card in &plans[seat].replace_cards {
                if !self.can_replace(seat) {
                    break;
                }
                if let Some(i) = self.take_bench_card_to_hand(
                    seat,
                    card,
                    allow_product_upgrade,
                    &plans[seat].deploy,
                    &mut invalid,
                    "replaceCards",
                ) {
                    match self.step(seat, GlobalAction::Replace { hand_index: i }) {
                        Ok(_) => {
                            executed[seat] += 1;
                            if plans[seat].defer_talent_select {
                                self.seat_talent_window(
                                    seat,
                                    &plans[seat],
                                    &mut invalid,
                                    &mut talent_choices,
                                    None,
                                );
                                if !self.seats[seat].talent_candidates.is_empty() {
                                    break;
                                }
                            }
                        }
                        Err(e) => {
                            self.note_invalid(&mut invalid, seat, "replaceCards", Some(card), e.to_string())
                        }
                    }
                }
            }
            if plans[seat].defer_talent_select && !self.seats[seat].talent_candidates.is_empty() {
                continue;
            }
            if plans[seat].upgrade {
                self.atomic_fusion_window(seat, &plans[seat], &mut invalid, &mut talent_choices, false);
            } else if plans[seat].feed || !plans[seat].beam_opponents.is_empty() {
                let mut fused = false;
                for _ in 0..16 {
                    match self.hand_fusion_index(seat) {
                        Some(i) => {
                            if self
                                .step(
                                    seat,
                                    GlobalAction::Feed {
                                        hand_index: i,
                                        grid_index: 0,
                                    },
                                )
                                .is_err()
                            {
                                break;
                            }
                            fused = true;
                        }
                        None => break,
                    }
                }
                if fused {
                    self.seat_talent_window(seat, &plans[seat], &mut invalid, &mut talent_choices, None);
                }
            }
        }
        self.pending_round_invalid = invalid;
        self.pending_round_talent_choices = talent_choices;
        Ok(executed)
    }

    /// Phase B of `play_round`: run Steps 5–8.5 (post-draw fuse, final beam,
    /// deploy, post-refine), paired battles, and round settlement.
    pub fn finish_round(&mut self, plans: &[SeatPlan]) -> GlobalResult<RoundReport> {
        self.finish_round_with_capture(plans, false)
    }

    /// Same as [`Self::finish_round`], optionally capturing seat 0's
    /// played fixture player into the report's `ownBoard`.
    pub fn finish_round_with_capture(
        &mut self,
        plans: &[SeatPlan],
        capture_own_board: bool,
    ) -> GlobalResult<RoundReport> {
        self.finish_round_with_capture_options(plans, capture_own_board, false)
    }

    /// Same as [`Self::finish_round`], allowing callers to opt into
    /// `ownBoard` and/or `publicBoards` capture.
    pub fn finish_round_with_capture_options(
        &mut self,
        plans: &[SeatPlan],
        capture_own_board: bool,
        capture_public_boards: bool,
    ) -> GlobalResult<RoundReport> {
        if plans.len() != SEAT_COUNT {
            return Err(GlobalError::IllegalAction(format!(
                "expected {SEAT_COUNT} seat plans, got {}",
                plans.len()
            )));
        }
        SeatPlan::reject_memory_outside_wave(plans)?;
        for seat in 0..SEAT_COUNT {
            self.pending_talent_ranks[seat].clear();
            self.pending_xianmo_card_ranks[seat].clear();
        }
        let round = self.round;
        let mut invalid = self.pending_round_invalid;
        let mut talent_choices = std::mem::take(&mut self.pending_round_talent_choices);
        self.pending_round_invalid = 0;
        if self.phase == GamePhase::MatchEnd {
            return Ok(RoundReport {
                round,
                battles: Vec::new(),
                invalid_actions: 0,
                invalid_events: {
                    self.invalid_events.clear();
                    Vec::new()
                },
                placements: self.placements(),
                done: true,
                talent_choices,
                xianmo_card_picks: std::mem::take(&mut self.pending_round_card_picks),
                post_refine_grads: Vec::new(),
                own_board: None,
                public_boards: Vec::new(),
            });
        }
        let pre_round_seats = if self.pending_pre_round_seats.len() == SEAT_COUNT {
            std::mem::take(&mut self.pending_pre_round_seats)
        } else {
            self.seats.clone()
        };
        let ready = if capture_public_boards {
            self.seats.iter().zip(plans).map(|(s, p)| {
                (!s.eliminated && paid_layout(p, s)).then(|| super::battle::ReadyStock {
                    hand: s.hand.clone(), grid: s.grid.clone(), exp: s.exp,
                })
            }).collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let mut post_grads: Vec<Option<[f64; 12]>> = vec![None; SEAT_COUNT];
        for seat in 0..SEAT_COUNT {
            post_grads[seat] = self.exec_plan_deploy_and_post(
                seat,
                &plans[seat],
                &pre_round_seats,
                &mut invalid,
                &mut talent_choices,
            );
        }
        self.talent_window_with_defer(plans, &mut invalid, &mut talent_choices, false, false);
        self.apply_puppet_overlay();
        let mut battles = Vec::new();
        let mut own_board: Option<Box<yixian_engine::FixturePlayer>> = None;
        let mut public_boards = Vec::new();
        if self.seats.iter().filter(|s| !s.eliminated).count() >= 2
            && self.phase != GamePhase::MatchEnd
        {
            self.phase = GamePhase::Battle;
            let (battle_results, capture) = self.run_round_battles_with_initiative_options(
                capture_own_board,
                capture_public_boards,
                &ready,
            )?;
            own_board = capture.own_board;
            public_boards = capture.public_boards;
            for (idx, (pair, summary, first_seat)) in battle_results.into_iter().enumerate() {
                let failed = summary.actor_turn_count < 0;
                battles.push(BattleReport {
                    p1: pair.p1,
                    p2: pair.p2,
                    mirror: pair.is_mirror,
                    winner: if summary.winner_side == yixian_engine::PlayerSide::P1 {
                        pair.p1
                    } else {
                        pair.p2
                    },
                    hp_delta: summary.hp_delta_p1_minus_p2,
                    first_seat,
                    turns: summary.actor_turn_count.max(0),
                    failed,
                    error: if failed {
                        self.last_battle_errors
                            .get(idx)
                            .cloned()
                            .unwrap_or_default()
                    } else {
                        String::new()
                    },
                });
            }
        }
        if self.phase != GamePhase::MatchEnd {
            self.phase = GamePhase::RoundSettle;
            self.settle_round()?;
        }
        if self.phase != GamePhase::MatchEnd {
            self.ensure_windows();
        }
        let post_refine_grads = if post_grads
            .iter()
            .any(|g| g.is_some_and(|a| a.iter().any(|&x| x != 0.0)))
        {
            post_grads
                .iter()
                .map(|g| g.unwrap_or([0.0f64; 12]))
                .collect()
        } else {
            Vec::new()
        };
        let invalid_events = std::mem::take(&mut self.invalid_events);
        debug_assert_eq!(
            invalid_events.len(),
            invalid,
            "invalid event witness must cover every counted invalid"
        );
        Ok(RoundReport {
            round,
            battles,
            invalid_actions: invalid,
            invalid_events,
            placements: self.placements(),
            done: self.phase == GamePhase::MatchEnd,
            talent_choices,
            xianmo_card_picks: std::mem::take(&mut self.pending_round_card_picks),
            post_refine_grads,
            own_board,
            public_boards,
        })
    }

    /// Play one full round from per-seat plans: selection windows,
    /// arrange, paired battles, round settlement. Illegal plan actions
    /// are counted in the report, never abort the match.
    pub fn play_round(&mut self, plans: &[SeatPlan]) -> GlobalResult<RoundReport> {
        self.play_round_with_capture(plans, false)
    }

    /// Same as [`Self::play_round`], optionally capturing seat 0's
    /// played fixture player into the report's `ownBoard`.
    pub fn play_round_with_capture(
        &mut self,
        plans: &[SeatPlan],
        capture_own_board: bool,
    ) -> GlobalResult<RoundReport> {
        self.play_round_with_capture_options(plans, capture_own_board, false)
    }

    /// Same as [`Self::play_round`], allowing callers to opt into
    /// `ownBoard` and/or `publicBoards` capture.
    pub fn play_round_with_capture_options(
        &mut self,
        plans: &[SeatPlan],
        capture_own_board: bool,
        capture_public_boards: bool,
    ) -> GlobalResult<RoundReport> {
        self.begin_round_economy(plans)?;
        self.finish_round_with_capture_options(plans, capture_own_board, capture_public_boards)
    }
}

#[cfg(test)]
mod post_refine_grad_tests {
    use super::*;
    use crate::global_env::{MatchConfig, ProfileId};

    fn test_config(seed: u64) -> MatchConfig {
        MatchConfig {
            seed,
            season_mechanism: 0,
            roster: (0..SEAT_COUNT)
                .map(|i| ProfileId::new(2_000_004, 2 + (i % 4) as i64).unwrap())
                .collect(),
            max_rounds: 2,
        }
    }

    fn arrange_with_bench(seed: u64) -> MatchState {
        let mut m = MatchState::new(test_config(seed)).unwrap();
        m.phase = GamePhase::Arrange;
        m.seats[0].hand = vec![2, 3, 12, 24, 47];
        m.seats[0].level = 5;
        m
    }

    #[test]
    fn bench_conversion_uses_the_moved_physical_card_for_economy() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
        let mut m = MatchState::new(test_config(9103)).unwrap();
        m.attach(&mut tables).unwrap();
        m.phase = GamePhase::Arrange;
        for (source, linked) in [(11_000_004, 11_000_003), (11_000_025, 11_000_026), (11_000_007, 11_000_008)] {
            m.seats[0].hand = vec![linked, 20];
            m.seats[0].grid[0] = source;
            let mut invalid = 0;
            let i = m.take_bench_card_to_hand(0, source, false, &[], &mut invalid, "refineCards").unwrap();
            assert_eq!(invalid, 0);
            assert_eq!(i, 2);
            assert_eq!(m.seats[0].hand, vec![linked, 20, linked]);
            assert_eq!(m.seats[0].grid[0], 0);
            m.step(0, GlobalAction::Refine { hand_index: i }).unwrap();
            assert_eq!(m.seats[0].hand, vec![linked, 20]);
        }
    }

    fn refine_plan(greedy: bool) -> SeatPlan {
        SeatPlan {
            post_refine_weights: Some(vec![0.0; 12]),
            post_refine_greedy: greedy,
            ..Default::default()
        }
    }

    #[test]
    fn step_85_sampling_reports_nonzero_8x12_grads() {
        let mut m = arrange_with_bench(7);
        let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
        plans[0] = refine_plan(false);
        let report = m.play_round(&plans).unwrap();
        assert_eq!(report.post_refine_grads.len(), SEAT_COUNT);
        for row in &report.post_refine_grads {
            assert_eq!(row.len(), 12);
        }
        assert!(report.post_refine_grads[0].iter().any(|&x| x != 0.0));
        for row in &report.post_refine_grads[1..] {
            assert!(row.iter().all(|&x| x == 0.0));
        }
    }

    #[test]
    fn policy_empty_slot_preserves_the_following_card_position() {
        let mut m = arrange_with_bench(13);
        let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
        plans[0].deploy = vec![0, 3, 0];
        plans[0].beam_budget = Some("none".into());
        let report = m.play_round(&plans).unwrap();
        assert_eq!(report.invalid_actions, 0);
        assert_eq!(m.seats[0].grid[..3], [0, 3, 0]);
    }

    #[test]
    fn step_85_greedy_leaves_grads_empty() {
        let mut m = arrange_with_bench(7);
        let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
        plans[0] = refine_plan(true);
        let report = m.play_round(&plans).unwrap();
        assert!(report.post_refine_grads.is_empty());
    }

    #[test]
    fn replace_wave_refines_even_with_zero_chance_and_no_replace() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
        let mut m = MatchState::new(test_config(91)).unwrap();
        m.attach(&mut tables).unwrap();
        m.begin_round_economy(&vec![SeatPlan::default(); SEAT_COUNT])
            .unwrap();
        assert_eq!(m.pending_round_invalid, 0);
        m.seats[0].chance = 0;
        m.seats[0].hand = vec![2, 3];
        m.seats[0].grid = vec![0, 0, 0];
        m.seats[0].level = 1;
        m.seats[0].exp = 0;
        let exp0 = m.seats[0].exp;
        let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
        wave[0].deploy = vec![3];
        wave[0].refine_cards = vec![2];
        wave[0].replace_cards = vec![];
        m.apply_replace_wave(&wave).unwrap();
        assert_eq!(m.pending_round_invalid, 0);
        assert!(m.seats[0].exp > exp0);
        assert!(!m.seats[0].hand.contains(&2));
        assert!(m.seats[0].hand.contains(&3));
        assert_eq!(m.seats[0].chance, 0);
        assert_eq!(m.seats[0].grid, vec![0, 0, 0]);
        let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
        plans[0].deploy = vec![3];
        let rep = m.finish_round(&plans).unwrap();
        assert_eq!(rep.invalid_actions, 0);
    }

    #[test]
    fn replace_wave_executes_refine_and_replace_together() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
        let mut m = MatchState::new(test_config(92)).unwrap();
        m.attach(&mut tables).unwrap();
        m.begin_round_economy(&vec![SeatPlan::default(); SEAT_COUNT])
            .unwrap();
        assert_eq!(m.pending_round_invalid, 0);
        m.seats[0].chance = 5;
        m.seats[0].hand = vec![2, 3, 12];
        m.seats[0].grid = vec![0, 0, 0];
        m.seats[0].level = 1;
        m.seats[0].exp = 0;
        let exp0 = m.seats[0].exp;
        let chance0 = m.seats[0].chance;
        let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
        wave[0].deploy = vec![12];
        wave[0].refine_cards = vec![2];
        wave[0].replace_cards = vec![3];
        m.apply_replace_wave(&wave).unwrap();
        assert_eq!(m.pending_round_invalid, 0);
        assert!(m.seats[0].exp > exp0);
        assert!(!m.seats[0].hand.contains(&2));
        assert!(!m.seats[0].hand.contains(&3));
        assert!(m.seats[0].hand.contains(&12));
        assert_eq!(m.seats[0].chance, chance0 - 1);
        let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
        plans[0].deploy = vec![12];
        let rep = m.finish_round(&plans).unwrap();
        assert_eq!(rep.invalid_actions, 0);
    }

    #[test]
    fn begin_replace_wave_and_finish_round_spends_second_wave_chances() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
        let mut m = MatchState::new(test_config(79)).unwrap();
        m.attach(&mut tables).unwrap();
        m.seats[0].chance = 5;
        let hand0 = m.seats[0].hand.clone();
        assert!(hand0.len() >= 2);
        let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
        plans[0].replace_cards = vec![hand0[0]];
        m.begin_round_economy(&plans).unwrap();
        assert_eq!(m.seats[0].chance, 4);
        let newly_drawn = *m.seats[0].hand.last().unwrap();
        let mut wave2 = vec![SeatPlan::default(); SEAT_COUNT];
        wave2[0].replace_cards = vec![newly_drawn];
        m.apply_replace_wave(&wave2).unwrap();
        assert_eq!(m.seats[0].chance, 3);
        let rep = m.finish_round(&plans).unwrap();
        assert_eq!(rep.invalid_actions, 0);
        assert_eq!(m.round, 2);
    }

    #[test]
    fn on_grid_replace_wave_with_empty_deploy_fills_grid_via_beam() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
        let mut m = MatchState::new(test_config(93)).unwrap();
        m.attach(&mut tables).unwrap();
        m.begin_round_economy(&vec![SeatPlan::default(); SEAT_COUNT])
            .unwrap();
        assert_eq!(m.pending_round_invalid, 0);
        m.seats[0].chance = 5;
        m.seats[0].hand = vec![2, 3, 24];
        m.seats[0].grid = vec![47, 0, 0];
        m.seats[0].level = 1;
        m.seats[0].exp = 0;
        let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
        wave[0].replace_cards = vec![47];
        m.apply_replace_wave(&wave).unwrap();
        assert_eq!(m.pending_round_invalid, 0);
        assert_eq!(m.seats[0].grid, vec![0, 0, 0]);
        let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
        plans[0].beam_opponents = vec![1];
        let rep = m.finish_round(&plans).unwrap();
        assert_eq!(rep.invalid_actions, 0);
        assert!(m.seats[0].grid.len() >= 3);
        assert!(
            m.seats[0].grid[..3].iter().all(|&c| c != 0),
            "grid {:?}",
            m.seats[0].grid
        );
    }

    #[test]
    fn replace_wave_executes_refine_products_cleanly() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = crate::tables::EnvTables::load_fixed(&root).unwrap();
        let mut m = MatchState::new(test_config(94)).unwrap();
        m.attach(&mut tables).unwrap();
        m.begin_round_economy(&vec![SeatPlan::default(); SEAT_COUNT])
            .unwrap();
        assert_eq!(m.pending_round_invalid, 0);
        m.seats[0].hand = vec![2_000_015, 12, 24];
        m.seats[0].grid = vec![0, 0, 0];
        m.seats[0].level = 1;
        m.seats[0].exp = 0;
        let mut wave = vec![SeatPlan::default(); SEAT_COUNT];
        wave[0].refine_products = vec![2_000_015];
        m.apply_replace_wave(&wave).unwrap();
        assert_eq!(m.pending_round_invalid, 0);
        // Seed 94 selects the second eligible slot after paying the pill.
        assert_eq!(m.seats[0].hand, [12, 10_024]);
        assert_eq!(m.seats[0].grid, [0, 0, 0]);
        assert_eq!(m.seats[0].exp, 1);
        let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
        plans[0].deploy = vec![10_024];
        let rep = m.finish_round(&plans).unwrap();
        assert_eq!(rep.invalid_actions, 0);
        assert_eq!(m.seats[0].grid[0], 10_024);
    }

}
