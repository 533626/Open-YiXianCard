//! Seat plans, round reports and the batch step API (split from `global_env`).

use serde::{Deserialize, Serialize};

use super::{
    GlobalAction, GlobalError, GlobalResult, MatchConfig, MatchState, Observation, StepResult,
    SEAT_COUNT,
};

/// One seat's plan for a whole round, supplied by the training side.
/// Card-id lists are translated to index actions by `play_round`; the
/// micro-action `step` API stays available for finer control. Choice
/// fields are hooks: the env never invents a policy.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SeatPlan {
    pub career_id: Option<i64>,
    /// Optional talent 188 choices keyed by breakthrough level (2..=5).
    /// A career can repeat, including the primary career.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub fzjx_careers: std::collections::BTreeMap<i64, i64>,
    pub daoyun_choice: Option<usize>,
    /// Refresh the open DaoYun offer before applying daoyunChoice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daoyun_refreshes: Option<usize>,
    /// Index into the currently pending talent candidates.
    pub talent_choice: Option<usize>,
    /// Refresh the currently open breakthrough offer before resolving this
    /// plan's choice. With deferTalentSelect the new offer stays pending.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talent_refreshes: Option<usize>,
    /// Index into the current round's pending XianMo offers.
    #[serde(default)]
    pub xianmo_choice: Option<usize>,
    /// Held XianMo strategy IDs to activate during arrange.
    #[serde(default)]
    pub xianmo_uses: Vec<i64>,
    /// Pending-card-pick choices (`PickXianMoCard` indices), consumed
    /// in order before consulting the card rank.
    #[serde(default)]
    pub xianmo_card_picks: Vec<usize>,
    /// Ordered picker IDs, including retry (449) and decline (481) where offered.
    #[serde(default)]
    pub xianmo_card_rank: Vec<i64>,
    /// `(strategy_id, grid_index)` FuMo placements during arrange.
    #[serde(default)]
    pub xianmo_fumo_grids: Vec<(i64, usize)>,
    /// One-time 30005 effect (1..6), before any ordinary grid movement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xianmo_fumo_effect: Option<i64>,
    /// Ordered talent-id preference for windows whose candidates are only
    /// generated mid-round (post-arrange breakthrough); earliest wins.
    pub talent_rank: Vec<i64>,
    pub refine_products: Vec<i64>,
    pub feed: bool,
    pub refine_cards: Vec<i64>,
    pub replace_cards: Vec<i64>,
    pub upgrade: bool,
    /// Follow-up replace_wave only: one exact [source, target] hand-to-hand gesture.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "memory_pair")]
    pub memory_fuse: Option<[i64; 2]>,
    /// Desired grid card ids in battle order; the driver moves the current
    /// grid back to hand, then deploys these in order.
    pub deploy: Vec<i64>,
    /// Step 7/8 formation seed when `deploy` is empty; reserves no economy stock.
    #[serde(default)]
    pub beam_seed: Vec<i64>,
    /// If economy consumes a requested card, keep its slot empty.
    pub preserve_deploy_slots: bool,
    #[serde(default)]
    pub beam_opponents: Vec<usize>,
    /// Optional post-economy beam opponent list (e.g. `[next_opp]` for counter
    /// deployment against this round's paired opponent's public last-round board).
    /// When empty, `Step 8` falls back to `beam_opponents` (bit-identical legacy path).
    #[serde(default)]
    pub final_beam_opponents: Vec<usize>,
    /// Optional Step 8 post-economy beam search budget:
    /// - `None` or `Some("full")`: existing full 3-pass `beam_deploy_inner(..., fast=false)` (100% backward compatible).
    /// - `Some("lite")`: fast 1-pass polish around the policy's `working_deploy` seed (no 8-step greedy construction, 1 pairwise-swap/rotation pass + 1 optional single bench-swap pass, no short-deck drop pass).
    /// - `Some("none")`: skip Step 8 beam search completely and deploy `working_deploy` as-is.
    #[serde(default)]
    pub beam_budget: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beam_physique_weight: Option<f64>,
    /// Post-replace learnable bench-refine weights (12-dim `refine_ctrl`,
    /// evaluated by the Step 8.5 pass in `setup.rs` on surplus bench cards
    /// after `beam_deploy` finalizes the formation). `None` (or any length
    /// other than 12) disables the pass: legacy path unchanged.
    #[serde(default)]
    pub post_refine_weights: Option<Vec<f64>>,
    /// Deterministic (`p > 0.5`) post-replace refine decisions when true,
    /// Bernoulli sampling otherwise (mirrors the Python policy `greedy`).
    #[serde(default)]
    pub post_refine_greedy: bool,
    /// Pre-economy screening marker: when true, Phase 1 used the fast
    /// screening search, so Phase 2 always runs the full search.
    #[serde(default)]
    pub fast_beam: bool,
    /// When true, pause mid-round breakthrough talent selection once
    /// `talent_candidates` materializes so the caller can branch on the
    /// 3 offered talents and reply with `talentChoice` on a later wave.
    #[serde(default)]
    pub defer_talent_select: bool,
}

fn memory_pair<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<[i64; 2]>, D::Error> {
    <[i64; 2]>::deserialize(d).map(Some)
}

impl SeatPlan {
    fn ordinary_wave_action(&self) -> bool {
        self.talent_choice.is_some()
            || !self.fzjx_careers.is_empty()
            || self.talent_refreshes.unwrap_or(0) > 0
            || self.daoyun_choice.is_some()
            || self.daoyun_refreshes.unwrap_or(0) > 0
            || self.xianmo_choice.is_some()
            || self.upgrade
            || !self.refine_products.is_empty()
            || !self.refine_cards.is_empty()
            || !self.replace_cards.is_empty()
            || !self.xianmo_card_picks.is_empty()
            || !self.xianmo_uses.is_empty()
            || !self.xianmo_fumo_grids.is_empty()
            || self.xianmo_fumo_effect.is_some()
            || !self.deploy.is_empty()
    }

    /// Seat to include when the caller requests inferred replace_wave deltas.
    pub fn wave_action(&self) -> bool {
        self.memory_fuse.is_some() || self.ordinary_wave_action()
    }

    pub(super) fn conflicts_with_memory_fuse(&self) -> bool {
        self.ordinary_wave_action()
            || self.feed
            || self.career_id.is_some()
            || !self.beam_opponents.is_empty()
            || !self.final_beam_opponents.is_empty()
            || self.post_refine_weights.is_some()
    }

    pub(super) fn reject_memory_outside_wave(plans: &[Self]) -> GlobalResult<()> {
        if plans.iter().any(|p| p.memory_fuse.is_some()) {
            return Err(GlobalError::IllegalAction("memoryFuse requires replace_wave".into()));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BattleReport {
    pub p1: usize,
    pub p2: usize,
    pub mirror: bool,
    /// Winner seat; for a failed battle this is p1 by convention and
    /// `failed` is set (no outcome is applied, see `run_round_battles`).
    pub winner: usize,
    /// First-acting seat, including the source seat of a mirror ghost.
    #[serde(default)]
    pub first_seat: usize,
    pub hp_delta: i64,
    pub turns: i64,
    pub failed: bool,
    /// Engine error for failed battles (diagnostics; must stay empty in
    /// a complete env - the audit asserts zero failed battles).
    pub error: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TalentChoiceRecord {
    pub seat: usize,
    pub candidates: Vec<i64>,
    pub chosen: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XianMoCardPickRecord {
    pub seat: usize,
    pub strategy_id: i64,
    pub candidates: Vec<i64>,
    /// Raw selected card, or zero for a scroll retry or NPC #40 decline.
    pub chosen: i64,
}

/// Opt-in witness for one rejected plan action in a round. `raw_id` is
/// the plan/entity id that was attempted when the failure has one (card
/// id for card-list fields, choice/entity id for choice fields, career
/// id for `careerId`); `reason` is the Rust `GlobalError` display text,
/// or `"stock_missing"` for bench/hand lookup misses.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InvalidActionEvent {
    pub round: u32,
    pub seat: usize,
    pub wave: u32,
    pub field: String,
    pub raw_id: Option<i64>,
    pub reason: String,
}

/// Opt-in post-battle record for one real fighter from the exact
/// `FixturePlayer` passed to `run_replay_fixture`. Excludes mirror ghosts
/// (`p2` when `is_mirror`), eliminated seats, hands, pools and pending
/// choices. Actor adapters must project the visible opponent panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicRoundBoard {
    pub round: u32,
    pub seat: usize,
    /// For a paid ready plan, compare the actual fighter with the stock
    /// before finish_round. No private inventory goes into public boards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock_confirmed: Option<bool>,
    #[serde(default)]
    pub level: i64,
    #[serde(default)]
    pub exp: i64,
    pub used: Vec<i64>,
    #[serde(default)]
    pub extra_max_hp: i64,
    pub talents: Vec<i64>,
    pub talent_temp_datas: std::collections::BTreeMap<String, i64>,
    pub xian_mo_strategies: Vec<i64>,
    pub xian_mo_temp_datas: std::collections::BTreeMap<String, i64>,
    pub perms: std::collections::BTreeMap<String, i64>,
}

/// Optional per-round fixture captures returned alongside battle results.
#[derive(Debug, Default)]
pub struct RoundBattleCapture {
    pub own_board: Option<Box<yixian_engine::FixturePlayer>>,
    pub public_boards: Vec<PublicRoundBoard>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundReport {
    pub round: u32,
    pub battles: Vec<BattleReport>,
    pub invalid_actions: usize,
    /// Witness trace for `invalid_actions`, one entry per rejection in
    /// order. Omitted from the wire when empty, so clean rounds stay
    /// identical to pre-witness reports.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invalid_events: Vec<InvalidActionEvent>,
    pub placements: Vec<Option<u8>>,
    pub done: bool,
    #[serde(default)]
    pub talent_choices: Vec<TalentChoiceRecord>,
    #[serde(default)]
    pub xianmo_card_picks: Vec<XianMoCardPickRecord>,
    /// Step 8.5 post-refine score-function gradient, one 12-dim row per
    /// seat (zeros for seats without an active non-greedy pass). Empty
    /// when no seat ran a non-greedy `post_refine` pass.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub post_refine_grads: Vec<[f64; 12]>,
    /// Opt-in capture of the learner seat's (seat 0) real played
    /// `FixturePlayer`, moved out of the fixture actually passed to
    /// `run_replay_fixture` for that seat's battle. `None` unless the
    /// caller requested capture for this round and seat 0 fought a
    /// real, non-failed battle as p1 (or as p2 in a non-mirror
    /// battle); omitted from the wire when `None` so default reports
    /// stay byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_board: Option<Box<yixian_engine::FixturePlayer>>,
    /// Opt-in public combat configurations for real fighters in this
    /// round, sorted by `seat`. Empty unless requested via
    /// `capturePublicBoards`; omitted from the wire when empty so
    /// default reports stay byte-identical.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub public_boards: Vec<PublicRoundBoard>,
}

/// Batch of independent matches: the RL sampling surface. One `step_batch`
/// advances every match by one action per seat; training algorithms and
/// weight updates stay on the Python side.
#[derive(Debug, Clone, Default)]
pub struct BatchEnv {
    pub matches: Vec<MatchState>,
}

impl MatchState {
    pub(super) fn check_memory_wave(&self, plans: &[SeatPlan]) -> GlobalResult<()> {
        if (self.phase != super::GamePhase::Arrange || self.pending_pre_round_seats.len() != SEAT_COUNT)
            && plans.iter().any(|p| p.memory_fuse.is_some())
        {
            return Err(GlobalError::IllegalAction(
                "memoryFuse requires an open begin_round in Arrange".into(),
            ));
        }
        Ok(())
    }
}

impl BatchEnv {
    pub fn reset(configs: Vec<MatchConfig>) -> GlobalResult<Self> {
        let matches = if configs.len() > 1 {
            use rayon::prelude::*;
            configs
                .into_par_iter()
                .map(MatchState::new)
                .collect::<GlobalResult<Vec<_>>>()?
        } else {
            let mut matches = Vec::with_capacity(configs.len());
            for c in configs {
                matches.push(MatchState::new(c)?);
            }
            matches
        };
        Ok(Self { matches })
    }

    pub fn observations(&self) -> GlobalResult<Vec<Vec<Observation>>> {
        self.matches
            .iter()
            .map(|m| (0..SEAT_COUNT).map(|s| m.observation(s)).collect())
            .collect()
    }

    fn run_round_batch_with<F>(
        &mut self,
        plans: &[Vec<SeatPlan>],
        op: F,
    ) -> GlobalResult<Vec<RoundReport>>
    where
        F: Fn(&mut MatchState, &[SeatPlan]) -> GlobalResult<RoundReport> + Sync,
    {
        if plans.len() != self.matches.len() {
            return Err(GlobalError::IllegalAction(format!(
                "expected {} match plan rows, got {}",
                self.matches.len(),
                plans.len()
            )));
        }
        use rayon::prelude::*;
        self.matches
            .par_iter_mut()
            .zip(plans.par_iter())
            .map(|(m, row)| op(m, row))
            .collect()
    }

    /// Play one round in every match in parallel (matches are
    /// independent; battle computation inside a match is parallel too).
    pub fn play_round_batch(&mut self, plans: &[Vec<SeatPlan>]) -> GlobalResult<Vec<RoundReport>> {
        self.play_round_batch_with_capture(plans, false)
    }

    /// Same as [`Self::play_round_batch`], optionally capturing seat 0's
    /// played fixture player into each report's `ownBoard`.
    pub fn play_round_batch_with_capture(
        &mut self,
        plans: &[Vec<SeatPlan>],
        capture_own_board: bool,
    ) -> GlobalResult<Vec<RoundReport>> {
        self.play_round_batch_with_capture_options(plans, capture_own_board, false)
    }

    /// Same as [`Self::play_round_batch`], allowing callers to opt into
    /// `ownBoard` and/or `publicBoards` capture.
    pub fn play_round_batch_with_capture_options(
        &mut self,
        plans: &[Vec<SeatPlan>],
        capture_own_board: bool,
        capture_public_boards: bool,
    ) -> GlobalResult<Vec<RoundReport>> {
        self.run_round_batch_with(plans, |m, row| {
            m.play_round_with_capture_options(row, capture_own_board, capture_public_boards)
        })
    }

    pub fn begin_round_batch(&mut self, plans: &[Vec<SeatPlan>]) -> GlobalResult<Vec<[usize; SEAT_COUNT]>> {
        if plans.len() != self.matches.len() {
            return Err(GlobalError::IllegalAction(format!(
                "expected {} match plan rows, got {}",
                self.matches.len(),
                plans.len()
            )));
        }
        use rayon::prelude::*;
        self.matches
            .par_iter_mut()
            .zip(plans.par_iter())
            .map(|(m, row)| m.begin_round_economy(row))
            .collect()
    }

    pub fn replace_wave_batch(&mut self, plans: &[Vec<SeatPlan>]) -> GlobalResult<Vec<[usize; SEAT_COUNT]>> {
        if plans.len() != self.matches.len() {
            return Err(GlobalError::IllegalAction(format!(
                "expected {} match plan rows, got {}",
                self.matches.len(),
                plans.len()
            )));
        }
        for (m, row) in self.matches.iter().zip(plans) {
            if row.len() != SEAT_COUNT {
                return Err(GlobalError::IllegalAction(format!(
                    "expected {SEAT_COUNT} seat plans, got {}", row.len()
                )));
            }
            m.check_memory_wave(row)?;
        }
        use rayon::prelude::*;
        self.matches
            .par_iter_mut()
            .zip(plans.par_iter())
            .map(|(m, row)| m.apply_replace_wave(row))
            .collect()
    }

    pub fn finish_round_batch(&mut self, plans: &[Vec<SeatPlan>]) -> GlobalResult<Vec<RoundReport>> {
        self.finish_round_batch_with_capture(plans, false)
    }

    /// Same as [`Self::finish_round_batch`], optionally capturing seat 0's
    /// played fixture player into each report's `ownBoard`.
    pub fn finish_round_batch_with_capture(
        &mut self,
        plans: &[Vec<SeatPlan>],
        capture_own_board: bool,
    ) -> GlobalResult<Vec<RoundReport>> {
        self.finish_round_batch_with_capture_options(plans, capture_own_board, false)
    }

    /// Same as [`Self::finish_round_batch`], allowing callers to opt into
    /// `ownBoard` and/or `publicBoards` capture.
    pub fn finish_round_batch_with_capture_options(
        &mut self,
        plans: &[Vec<SeatPlan>],
        capture_own_board: bool,
        capture_public_boards: bool,
    ) -> GlobalResult<Vec<RoundReport>> {
        self.run_round_batch_with(plans, |m, row| {
            m.finish_round_with_capture_options(row, capture_own_board, capture_public_boards)
        })
    }

    /// `actions[m][s]` is seat s's action in match m. Shape errors are
    /// rejected before any mutation; a rule error aborts the batch at the
    /// offending seat (earlier seats in that batch stay applied).
    pub fn step_batch(
        &mut self,
        actions: &[Vec<GlobalAction>],
    ) -> GlobalResult<Vec<Vec<StepResult>>> {
        if actions.len() != self.matches.len() {
            return Err(GlobalError::IllegalAction(format!(
                "expected {} match action rows, got {}",
                self.matches.len(),
                actions.len()
            )));
        }
        for row in actions {
            if row.len() != SEAT_COUNT {
                return Err(GlobalError::IllegalAction(format!(
                    "expected {SEAT_COUNT} seat actions, got {}",
                    row.len()
                )));
            }
        }
        let mut out = Vec::with_capacity(actions.len());
        for (m, row) in self.matches.iter_mut().zip(actions.iter()) {
            let mut results = Vec::with_capacity(SEAT_COUNT);
            for (seat, action) in row.iter().enumerate() {
                results.push(m.step(seat, action.clone())?);
            }
            out.push(results);
        }
        Ok(out)
    }
}
