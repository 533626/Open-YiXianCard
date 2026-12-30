use serde_json::Value;

use super::{
    diverge, int, signed, text, Divergence, RestoreReport, RestoredSuanNi, RestoredXianMoFumo,
    RestoredXianMoSelect, RestoredXianMoUse,
};

mod life;

/// Observed trajectory of one `strategies` entry (keyed by visit round).
struct EntryTrack {
    last_pendings: Vec<i64>,
    last_selected: i64,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct TriggerSeat {
    seat: usize,
    is_self: bool,
    life: i64,
    has_last_round: bool,
    #[serde(rename = "xianMoTriggerIds")]
    triggers: Vec<i64>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TriggerCapture {
    round: u32,
    roster_complete: bool,
    seats: Vec<TriggerSeat>,
}

/// XianMo exactness tracker. Structural rules (both modes) cover offers,
/// acks, suanNi echo/rewrite/default, npcDisplay constancy, and key
/// membership; with `XianMoTables` it additionally pins pool membership,
/// skip form, and per-category counter semantics. Elimination frames
/// (`life <= 0`, server-cleared maps) are skipped.
pub(super) struct XianMoTracker {
    pub(super) xianmo: Option<crate::xian_mo::XianMoTables>,
    pub(super) talents: Option<crate::talents::TalentTable>,
    pub(super) original_schedule: Option<Vec<(i64, u32)>>,
    entries: std::collections::BTreeMap<i64, EntryTrack>,
    ever_held: std::collections::BTreeSet<i64>,
    select_round: std::collections::BTreeMap<i64, u32>,
    first_use_round: std::collections::BTreeMap<i64, u32>,
    use_rounds: std::collections::BTreeMap<i64, Vec<u32>>,
    suan: Option<RestoredSuanNi>,
    pending_selects: Vec<(usize, u32, i64, Vec<i64>)>,
    /// `(event, use round, strategy, pre-use counter, pre-use tempDatas)`.
    /// Switch acks flip tempDatas (counter stays 0); other actives move
    /// the counter.
    pending_uses: Vec<(usize, u32, i64, i64, Option<i64>)>,
    pending_fumos: Vec<(usize, u32, i64, i64)>,
    /// `(event, use round, strategy, use ordinal)` life costs not yet seen.
    pending_costs: Vec<(usize, u32, i64, i64)>,
    /// `(landing round, amount)` selection-landing life grants not yet seen.
    pub(super) pending_grants: Vec<(u32, i64)>,
    /// `(landing round, add, floor)` floor-variant landing grants
    /// (34001/34002) not yet seen; delta computed at the life step.
    pub(super) pending_floor_grants: Vec<(u32, i64, i64)>,
    /// Held ids whose landing grant was already queued (dedups re-frames).
    grant_applied: std::collections::BTreeSet<i64>,
    /// Held ids that landed via suanNi default (no select event).
    suan_defaulted: std::collections::BTreeSet<i64>,
    /// `(use round, refines left, per-refine)` 22001-class heals.
    pub(super) pending_heals: Vec<(u32, i64, i64)>,
    /// Most recent complete capture, for the next post-battle check.
    trigger_public: Option<TriggerCapture>,
    /// Skip picks `(skip id -> round)`; plain skips grow counter/temp keys.
    skip_picks: std::collections::BTreeMap<i64, u32>,
    temp_first: std::collections::BTreeMap<i64, (u32, i64, usize)>,
    counter_first: std::collections::BTreeMap<i64, (u32, i64, usize)>,
    rounds_seen: std::collections::BTreeSet<u32>,
    last_counters: std::collections::BTreeMap<String, i64>,
    last_temp: std::collections::BTreeMap<String, i64>,
    /// 7119 exact counter model (`天衍-血脉潜能`, `XianMoStrategyDesc_7119`):
    /// `counters["7119"]` is signed uses-consumed (remaining =
    /// `countParam - counters["7119"]`). It starts at 0 on selection,
    /// +1 per active `XianMoUse` (round `7119`), and -1 per `TALENT_19`
    /// (血脉潜能, `TalentDesc_19`: every `otherParams[0]` life lost draws
    /// a card) trigger after selection, i.e. each time cumulative gross
    /// life loss crosses a multiple of the TalentTable threshold (18):
    /// `cum / threshold` increments (a single step losing 29 can cross
    /// two multiples and decrement by -2). `t7119_uses` is the prescanned
    /// per-round use count (kept for the post-elim scan); the live check
    /// counts uses already processed in file order (`use_rounds`) so
    /// pre-use/post-use frames in a round are both exact. Cumulative loss
    /// is the sum of positive drops between consecutive `GameStatus`
    /// life values; the baseline is the cumulative loss at the selection
    /// round's first frame (the pre-selection round-opening drop from
    /// the previous battle is excluded, so the first key frame reads 0).
    /// Elim round + post-elim key deletion are prescanned.
    t7119_sel: Option<u32>,
    t7119_uses: std::collections::BTreeMap<u32, i64>,
    t7119_elim: Option<u32>,
    t7119_elim_battle_idx: Option<usize>,
    t7119_threshold: i64,
    t7119_cum_loss: i64,
    t7119_prev_life: Option<i64>,
    t7119_baseline_cum: Option<i64>,
    t7119_vpre: Option<i64>,
    t7119_vpost: Option<i64>,
    t7119_gaps: Vec<(u32, String)>,
}

impl XianMoTracker {
    pub(super) fn new(
        xianmo: Option<crate::xian_mo::XianMoTables>,
        talents: Option<crate::talents::TalentTable>,
    ) -> Self {
        let t7119_threshold = talents
            .as_ref()
            .and_then(|t| t.get(19))
            .map(|info| info.other_params.first().copied().unwrap_or(18))
            .filter(|v| *v > 0)
            .unwrap_or(18);
        Self {
            xianmo,
            talents,
            original_schedule: None,
            entries: Default::default(),
            ever_held: Default::default(),
            select_round: Default::default(),
            first_use_round: Default::default(),
            use_rounds: Default::default(),
            suan: None,
            pending_selects: Vec::new(),
            pending_uses: Vec::new(),
            pending_fumos: Vec::new(),
            pending_costs: Vec::new(),
            pending_grants: Vec::new(),
            pending_floor_grants: Vec::new(),
            trigger_public: Default::default(),
            grant_applied: Default::default(),
            suan_defaulted: Default::default(),
            pending_heals: Vec::new(),
            skip_picks: Default::default(),
            temp_first: Default::default(),
            counter_first: Default::default(),
            rounds_seen: Default::default(),
            last_counters: Default::default(),
            last_temp: Default::default(),
            t7119_sel: None,
            t7119_uses: Default::default(),
            t7119_elim: None,
            t7119_elim_battle_idx: None,
            t7119_threshold,
            t7119_cum_loss: 0,
            t7119_prev_life: None,
            t7119_baseline_cum: None,
            t7119_vpre: None,
            t7119_vpost: None,
            t7119_gaps: Vec::new(),
        }
    }

    /// Pre-scan 7119 model inputs (order-free): select round from the
    /// authoritative XianMoSelect event, per-round use counts from
    /// XianMoUse events, elim round (last life<=0 GameStatus round) and
    /// its BattleResult event index. Post-elim frames must drop the key
    /// (server-cleared maps skip the xianmo arms upstream, so the
    /// key-delete rule asserts here).
    pub(super) fn prescan_7119(&mut self, trace: &str) -> Result<(), Divergence> {
        for (index, line) in trace.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let Ok(event) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            match text(&event["type"]).as_str() {
                "XianMoSelect" => {
                    if int(&event["picked"]) == 7119 && self.t7119_sel.is_none() {
                        self.t7119_sel = Some(int(&event["round"]) as u32);
                    }
                }
                "XianMoUse" => {
                    if int(&event["strategy"]) == 7119 {
                        *self
                            .t7119_uses
                            .entry(int(&event["round"]) as u32)
                            .or_insert(0) += 1;
                    }
                }
                "GameStatus"
                    if signed(&event["life"]) <= 0 => {
                        self.t7119_elim = Some(int(&event["round"]) as u32);
                    }
                _ => {}
            }
            let _ = index;
        }
        if self.t7119_elim.is_some() {
            for (index, line) in trace.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let Ok(event) = serde_json::from_str::<Value>(line) else {
                    continue;
                };
                if text(&event["type"]) == "BattleResult"
                    && Some(int(&event["result"]["round"]) as u32)
                        == self.t7119_elim
                {
                    self.t7119_elim_battle_idx = Some(index);
                    break;
                }
            }
        }
        if self.t7119_sel.is_some() {
            if let Some(battle_idx) = self.t7119_elim_battle_idx {
                for (index, line) in trace.lines().enumerate() {
                    if index <= battle_idx {
                        continue;
                    }
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }
                    let Ok(event) = serde_json::from_str::<Value>(line) else {
                        continue;
                    };
                    if text(&event["type"]) != "GameStatus" {
                        continue;
                    }
                    let has_key = event["xianMo"]["counters"]
                        .as_object()
                        .is_some_and(|o| o.contains_key("7119"));
                    if has_key {
                        let shown = event["xianMo"]["counters"]["7119"].to_string();
                        return diverge(
                            index,
                            "xianmoCounter7119Delete",
                            "key absent post-elim",
                            shown,
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// 7119 exact counter check for one keyed frame. `value` arrives
    /// signed-converted (`signed()` via `str_int_map`), so wrapped
    /// negatives compare directly. The frame must show the pre-use
    /// value `uses_before - triggers` or the post-use value
    /// `pre + uses_so_far_this_round`, where triggers are the
    /// `TALENT_19` crossings (`cum/threshold` increments since the
    /// selection baseline) and uses are those already processed in
    /// file order. Any other value diverges strictly (no floor, no
    /// whitelist, no career gate).
    fn t7119_use_counts(&self, round: u32) -> (i64, i64) {
        let sel = self.t7119_sel.unwrap_or(u32::MAX);
        let mut before = 0;
        let mut so_far = 0;
        if let Some(rounds) = self.use_rounds.get(&7119) {
            for r in rounds {
                if *r >= sel && *r < round {
                    before += 1;
                } else if *r == round {
                    so_far += 1;
                }
            }
        }
        (before, so_far)
    }

    fn check_7119_frame(
        &mut self,
        index: usize,
        round: u32,
        value: i64,
    ) -> Result<(), Divergence> {
        let Some(sel) = self.t7119_sel else {
            return diverge(index, "xianmoCounter7119", "selected 7119", "key without select");
        };
        if round < sel {
            return diverge(index, "xianmoCounter7119", format!("round >= {sel}"), round);
        }
        let Some(baseline) = self.t7119_baseline_cum else {
            return diverge(
                index,
                "xianmoCounter7119",
                "selection-round baseline frame",
                format!("round {round} before baseline"),
            );
        };
        let threshold = self.t7119_threshold;
        let triggers = self.t7119_cum_loss / threshold - baseline / threshold;
        let (uses_before, uses_so_far) = self.t7119_use_counts(round);
        let vpre = uses_before - triggers;
        let vpost = vpre + uses_so_far;
        self.t7119_vpre = Some(vpre);
        self.t7119_vpost = Some(vpost);
        if value == vpre || value == vpost {
            Ok(())
        } else {
            diverge(
                index,
                "xianmoCounter7119",
                format!("{vpre} or {vpost}"),
                value,
            )
        }
    }

    pub(super) fn on_select_event(
        &mut self,
        index: usize,
        round: u32,
        candidates: Vec<i64>,
        picked: i64,
        skip: bool,
    ) -> Result<RestoredXianMoSelect, Divergence> {
        if !candidates.contains(&picked) {
            return diverge(
                index,
                "xianmoPicked",
                format!("one of {candidates:?}"),
                picked,
            );
        }
        if skip != crate::xian_mo::is_skip_strategy(picked) {
            return diverge(
                index,
                "xianmoSkipFlag",
                crate::xian_mo::is_skip_strategy(picked),
                skip,
            );
        }
        if let Some(tables) = &self.xianmo {
            let Some(sched) = &self.original_schedule else {
                return diverge(
                    index,
                    "xianmoSchedule",
                    "known visit schedule",
                    "no npcDisplay yet",
                );
            };
            let Some(npc) = sched.iter().find(|(_, r)| *r == round).map(|(n, _)| *n) else {
                return diverge(
                    index,
                    "xianmoSelectRound",
                    format!("visit round in {sched:?}"),
                    round,
                );
            };
            let npc_cfg = tables.npc(npc).ok_or_else(|| Divergence {
                event_index: index,
                field: "xianmoNpc".into(),
                expected: "configured npc".into(),
                actual: npc.to_string(),
            })?;
            let replacement = self.skip_picks.get(&npc_cfg.special_skip) == Some(&round)
                && tables.is_suan_ni_skip(npc_cfg.special_skip);
            let npc = if replacement { npc_cfg.special_skip } else { npc };
            if replacement && (candidates.len() != 3 || candidates.iter().any(|&id| crate::xian_mo::is_skip_strategy(id))) {
                return diverge(index, "xianmoReplacementOffer", "three non-skip strategies", format!("{candidates:?}"));
            }
            let mut strategies = 0;
            for &id in &candidates {
                if crate::xian_mo::is_skip_strategy(id) {
                    let expected = if self.suan.is_some() {
                        npc
                    } else {
                        npc_cfg.special_skip
                    };
                    if id != expected {
                        return diverge(index, "xianmoSkipForm", expected, id);
                    }
                    continue;
                }
                strategies += 1;
                let row = tables.strategy(id);
                if row.map(|r| r.npc != npc || !r.is_available).unwrap_or(true) {
                    return diverge(
                        index,
                        "xianmoOfferPool",
                        format!("npc {npc} available pool"),
                        id,
                    );
                }
            }
            if !(1..=3).contains(&strategies) {
                return diverge(index, "xianmoOfferSize", "1..=3 strategies", strategies);
            }
        }
        self.pending_selects.push((index, round, picked, candidates.clone()));
        if picked >= 1000 {
            self.select_round.insert(picked, round);
            self.ever_held.insert(picked);
        } else {
            self.skip_picks.insert(picked, round);
        }
        Ok(RestoredXianMoSelect {
            round,
            candidates,
            picked,
            skip,
        })
    }

    pub(super) fn on_use_event(
        &mut self,
        index: usize,
        round: u32,
        strategy: i64,
        pre: Option<i64>,
        pre_temp: Option<i64>,
        level: i64,
        life: Option<i64>,
    ) -> Result<RestoredXianMoUse, Divergence> {
        let held = !crate::xian_mo::is_skip_strategy(strategy)
            && (self.ever_selected(strategy) || self.suan_pending_default() == Some(strategy));
        if !held {
            return diverge(index, "xianmoUseUnheld", "held non-skip strategy", strategy);
        }
        if let Some(tables) = &self.xianmo {
            let category = tables
                .strategy(strategy)
                .map(|r| r.category.as_str())
                .unwrap_or("?");
            if !matches!(
                category,
                "ActiveCountable" | "ActiveCoolDown" | "JiCard" | "Switch" | "SwitchEffect"
            ) {
                return diverge(
                    index,
                    "xianmoUseCategory",
                    "active-category strategy",
                    strategy,
                );
            }
        }
        self.first_use_round.entry(strategy).or_insert(round);
        let ordinal = {
            let uses = self.use_rounds.entry(strategy).or_default();
            uses.push(round);
            uses.len() as i64
        };
        self.pending_uses
            .push((index, round, strategy, pre.unwrap_or(0), pre_temp));
        if let Some(tables) = self.xianmo.as_ref() {
            let gated = strategy == 10002 && level < 2;
            if !gated {
                if let Some(cost) = tables.use_life_cost(strategy) {
                    let raw = cost.base + cost.extra_per_use * (ordinal - 1);
                    let live = life.unwrap_or(100);
                    let drop = if cost.floor_one {
                        live - (live - raw).max(1)
                    } else {
                        raw
                    };
                    if drop != 0 {
                        self.pending_costs.push((index, round, strategy, ordinal));
                    }
                }
            }
            if let Some((count, amount)) = tables.refine_life_heal(strategy) {
                self.pending_heals.push((round, count, amount));
            }
            if strategy == 2001 {
                if let Some(row) = tables.strategy(2001) {
                    let base = row.other_params.first().copied().unwrap_or(0);
                    self.pending_heals.push((round, 1, round as i64 + base));
                }
            }
            if strategy == 7119 {
                if let Some(row) = tables.strategy(7119) {
                    let base = row.other_params.first().copied().unwrap_or(0);
                    self.pending_heals.push((round, 1, base));
                }
            }
        }
        Ok(RestoredXianMoUse { round, strategy })
    }

    /// Rounds whose next-round-start fires an 逍遥修行 cross-seat trigger
    /// (entry selected 19001-19005): the following gap is unverifiable
    /// unless `xianMoTriggerPublic` proves the exact 19001 grant (see
    /// `derived_19001_grant`).
    pub(super) fn trigger_rounds(&self) -> Vec<u32> {
        self.entries
            .iter()
            .filter(|(_, e)| (19001..=19005).contains(&e.last_selected))
            .map(|(id, _)| (*id).max(0) as u32)
            .collect()
    }

    /// Require complete public captures before using a cross-seat grant as evidence.
    pub(super) fn parse_trigger_public(event: &Value) -> Option<TriggerCapture> {
        let mut capture: TriggerCapture =
            serde_json::from_value(event.get("xianMoTriggerPublic")?.clone()).ok()?;
        if u64::from(capture.round) != event.get("round")?.as_u64()?
            || !capture.roster_complete
            || capture.seats.len() != 8
            || capture.seats.iter().filter(|seat| seat.is_self).count() != 1
            || capture.seats.iter().any(|seat| !seat.has_last_round)
        {
            return None;
        }
        capture.seats.sort_unstable_by_key(|seat| seat.seat);
        if capture.seats.windows(2).any(|seats| seats[0].seat == seats[1].seat) {
            return None;
        }
        Some(capture)
    }

    pub(super) fn record_trigger_public(&mut self, capture: TriggerCapture) {
        self.trigger_public = Some(capture);
    }

    /// Build 26776454, 19001: every fresh selector alive after battle adds
    /// otherParams[0] life to each surviving 逍遥修行 holder.
    pub(super) fn derived_19001_grant(
        &self,
        battled_round: u32,
        next: &TriggerCapture,
    ) -> Option<i64> {
        let prior = self.trigger_public.as_ref()?;
        if prior.round != battled_round || next.round != battled_round.checked_add(1)? {
            return None;
        }
        let mut fresh = 0i64;
        for (before, after) in prior.seats.iter().zip(&next.seats) {
            if before.seat != after.seat || before.is_self != after.is_self {
                return None;
            }
            let alive = before.life > 0 && after.life > 0;
            let holder = after.triggers.iter().any(|id| (19001..=19004).contains(id));
            if after.is_self && (!alive || !holder) {
                return None;
            }
            if alive && after.triggers.contains(&19001) && !before.triggers.contains(&19001) {
                fresh += 1;
            }
        }
        let op = self.xianmo.as_ref()?.strategy(19001)?.other_params.first()?;
        Some(op * fresh)
    }

    /// Queue landing life grants for newly-landed holdings (called before
    /// the frame's life check: the grant lands in the same frame as the
    /// selection, e.g. 25003 +12 in the R2 landing frame).
    pub(super) fn note_landing_grants(&mut self, round: u32, strategies: &[(i64, Vec<i64>, i64)]) {
        let Some(tables) = &self.xianmo else { return };
        for (_, _, selected) in strategies {
            if *selected < 1000 || self.grant_applied.contains(selected) {
                continue;
            }
            self.grant_applied.insert(*selected);
            if let Some((add, floor)) = tables.landing_life_floor(*selected) {
                self.pending_floor_grants.push((round, add, floor));
            } else if let Some(amount) = tables.landing_life_grant(*selected) {
                self.pending_grants.push((round, amount));
            }
        }
    }

    /// Known suanNi replacement offer not yet defaulted in frames.
    fn suan_pending_default(&self) -> Option<i64> {
        let suan = self.suan.as_ref()?;
        let entry = self.entries.get(&(suan.round as i64))?;
        if entry.last_selected <= 0
            && entry.last_pendings.len() == 3
            && entry.last_pendings.iter().all(|p| *p >= 1000)
        {
            entry.last_pendings.first().copied()
        } else {
            None
        }
    }

    fn ever_selected(&self, id: i64) -> bool {
        self.ever_held.contains(&id) || self.entries.values().any(|e| e.last_selected == id)
    }

    /// Counter/tempDatas key allowed: a held (non-skip) strategy or a
    /// plain-skip pick (the suanNi skip grows no keys).
    fn key_allowed(&self, id: i64) -> bool {
        if id >= 1000 {
            return self.ever_selected(id);
        }
        if !self.skip_picks.contains_key(&id) {
            return false;
        }
        if let Some(suan) = &self.suan {
            if id == suan.selected && self.skip_picks.get(&id) == Some(&suan.round) {
                return false;
            }
        }
        true
    }

    pub(super) fn on_fumo_event(
        &mut self,
        index: usize,
        round: u32,
        strategy: i64,
        grid: i64,
    ) -> Result<RestoredXianMoFumo, Divergence> {
        if !self.ever_selected(strategy) && self.suan_pending_default() != Some(strategy) {
            return diverge(index, "xianmoFumoUnheld", "held strategy", strategy);
        }
        if let Some(tables) = &self.xianmo {
            let category = tables
                .strategy(strategy)
                .map(|r| r.category.as_str())
                .unwrap_or("?");
            if category != "FuMo" {
                return diverge(index, "xianmoFumoCategory", "FuMo strategy", strategy);
            }
        }
        self.pending_fumos.push((index, round, strategy, grid));
        Ok(RestoredXianMoFumo {
            round,
            strategy,
            grid,
        })
    }

    pub(super) fn on_suanni_event(
        &mut self,
        index: usize,
        round: u32,
        suan: RestoredSuanNi,
    ) -> Result<(), Divergence> {
        if suan.round != round {
            return diverge(index, "xianmoSuanNiRound", round, suan.round);
        }
        if !suan.pendings.contains(&suan.selected) {
            return diverge(
                index,
                "xianmoSuanNiEcho",
                format!("selected in {:?}", suan.pendings),
                suan.selected,
            );
        }
        self.suan = Some(suan);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn on_status(
        &mut self,
        index: usize,
        round: u32,
        life: i64,
        strategies: &[(i64, Vec<i64>, i64)],
        counters: &std::collections::BTreeMap<i64, i64>,
        temp_datas: &std::collections::BTreeMap<i64, i64>,
        npc_display: &[(i64, u32)],
        suan_frame: Option<&RestoredSuanNi>,
    ) -> Result<(), Divergence> {
        if let Some(prev) = self.t7119_prev_life {
            if life < prev {
                self.t7119_cum_loss += prev - life;
            }
        }
        self.t7119_prev_life = Some(life);
        if self.t7119_baseline_cum.is_none() {
            if let Some(sel) = self.t7119_sel {
                if round == sel {
                    self.t7119_baseline_cum = Some(self.t7119_cum_loss);
                }
            }
        }
        if life <= 0 {
            return Ok(());
        }
        self.rounds_seen.insert(round);
        if let Some(frame) = suan_frame {
            if let Some(known) = &self.suan {
                if known != frame {
                    return diverge(
                        index,
                        "xianmoSuanNi",
                        format!("{known:?}"),
                        format!("{frame:?}"),
                    );
                }
            } else {
                self.suan = Some((*frame).clone());
            }
        }
        if !npc_display.is_empty() {
            let mut rounds: Vec<u32> = npc_display.iter().map(|(_, r)| *r).collect();
            rounds.sort_unstable();
            rounds.dedup();
            if rounds.len() != npc_display.len() {
                return diverge(
                    index,
                    "xianmoNpcRounds",
                    "distinct rounds",
                    format!("{npc_display:?}"),
                );
            }
            if self.original_schedule.is_none() {
                self.original_schedule = Some(npc_display.to_vec());
            } else if let Some(orig) = &self.original_schedule {
                for (id, r) in npc_display {
                    let expected = if let Some(suan) = self.suan.as_ref().filter(|s| s.round == *r)
                    {
                        suan.selected
                    } else {
                        orig.iter()
                            .find(|(_, or)| or == r)
                            .map(|(n, _)| *n)
                            .unwrap_or(-1)
                    };
                    if *id != expected {
                        return diverge(
                            index,
                            "xianmoNpcDisplay",
                            format!("{orig:?} + suanNi rewrite"),
                            format!("{npc_display:?}"),
                        );
                    }
                }
            }
        }
        for (id, pendings, selected) in strategies {
            if *selected != 0 && !pendings.contains(selected) {
                return diverge(
                    index,
                    "xianmoSelected",
                    format!("0 or one of {pendings:?}"),
                    selected,
                );
            }
            let skip_count = pendings
                .iter()
                .filter(|p| crate::xian_mo::is_skip_strategy(**p))
                .count();
            let strat_count = pendings.len() - skip_count;
            if skip_count > 1 || !(1..=3).contains(&strat_count) {
                return diverge(
                    index,
                    "xianmoPendings",
                    "1..=3 strategies + <=1 skip",
                    format!("{pendings:?}"),
                );
            }
            match self.entries.get_mut(id) {
                None => {
                    self.entries.insert(
                        *id,
                        EntryTrack {
                            last_pendings: pendings.clone(),
                            last_selected: *selected,
                        },
                    );
                }
                Some(track) => {
                    if *pendings != track.last_pendings {
                        let suan_ok = self
                            .suan
                            .as_ref()
                            .map(|s| {
                                s.round as i64 == *id
                                    && *selected == 0
                                    && strat_count == 3
                                    && skip_count == 0
                                    && s.pendings == track.last_pendings
                            })
                            .unwrap_or(false);
                        if !suan_ok {
                            return diverge(
                                index,
                                "xianmoPendings",
                                format!("{:?}", track.last_pendings),
                                format!("{pendings:?}"),
                            );
                        }
                        track.last_pendings = pendings.clone();
                    }
                    if *selected != track.last_selected {
                        if track.last_selected != 0 {
                            return diverge(index, "xianmoSelected", track.last_selected, selected);
                        }
                        if self.suan.as_ref().is_some_and(|s| i64::from(s.round) == *id) {
                            let explicit = self.pending_selects.iter().find(|(_, r, pick, _)| {
                                i64::from(*r) == *id && !crate::xian_mo::is_skip_strategy(*pick)
                            });
                            if let Some((_, _, pick, offer)) = explicit {
                                if pick != selected || offer != pendings {
                                    return diverge(index, "xianmoSuanNiChoice",
                                        format!("{pick} from {offer:?}"), format!("{selected} from {pendings:?}"));
                                }
                            } else if Some(selected) != pendings.first() {
                                return diverge(index, "xianmoSuanNiDefault",
                                    format!("{:?}", pendings.first()), selected);
                            }
                        }
                    }
                    track.last_selected = *selected;
                }
            }
            if *selected >= 1000 {
                self.ever_held.insert(*selected);
            }
        }
        for (id, value) in temp_datas {
            if !self.key_allowed(*id) {
                return diverge(index, "xianmoTempKey", "held strategy or plain skip", id);
            }
            if self.temp_first.contains_key(id) {
                continue;
            }
            if *value != 0 {
                return diverge(index, "xianmoTempInit", 0, value);
            }
            self.temp_first.insert(*id, (round, *value, index));
        }
        for (id, value) in counters {
            if !self.key_allowed(*id) {
                return diverge(index, "xianmoCounterKey", "held strategy or plain skip", id);
            }
            self.counter_first
                .entry(*id)
                .or_insert((round, *value, index));
        }
        self.pending_selects.retain(|(_, r, picked, offer)| {
            let acked = strategies
                .iter()
                .any(|(id, menu, s)| *id == *r as i64 && s == picked && menu == offer)
                || self.suan.as_ref().is_some_and(|s| s.selected == *picked && s.round == *r && s.pendings == *offer);
            !acked
        });
        if let Some((idx, r, _, _)) = self.pending_selects.iter().find(|(_, r, _, _)| round > *r) {
            return diverge(
                *idx,
                "xianmoSelectAck",
                format!("ack in round {r}"),
                "never acked",
            );
        }
        if let Some(suan) = &self.suan {
            for (id, _, selected) in strategies {
                if *id == suan.round as i64 && *selected >= 1000 {
                    if let std::collections::btree_map::Entry::Vacant(entry) = self.select_round.entry(*selected) {
                        entry.insert(suan.round + 1);
                        self.suan_defaulted.insert(*selected);
                    }
                }
            }
        }
        if self.xianmo.is_some() {
            self.ack_pending_uses(index, round, counters, temp_datas)?;
        } else {
            self.pending_uses.retain(|(_, r, _, _, _)| round <= *r);
        }
        self.pending_fumos
            .retain(|(_, _, strategy, grid)| temp_datas.get(strategy) != Some(grid));
        if let Some((idx, r, _, _)) = self.pending_fumos.iter().find(|(_, r, _, _)| round > *r) {
            return diverge(
                *idx,
                "xianmoFumoAck",
                format!("ack in round {r}"),
                "never acked",
            );
        }
        if let Some((idx, r, sid, ordinal)) =
            self.pending_costs.iter().find(|(_, r, _, _)| round > *r)
        {
            return diverge(
                *idx,
                "xianmoUseCost",
                format!("{sid} use #{ordinal} cost in round {r}"),
                "never landed",
            );
        }
        self.pending_heals.retain(|(r, _, _)| *r == round);
        if let Some(tables) = &self.xianmo {
            for (id, value) in counters {
                let Some(row) = tables.strategy(*id) else {
                    continue;
                };
                if row.category == "GetRongHuiCardOnRound" {
                    if let Some(eff) = row.effect_round {
                        let selected_in_time = self.select_round.get(id).is_none_or(|&s| s <= eff);
                        let expected = i64::from(round >= eff && selected_in_time);
                        if *value != expected {
                            return diverge(index, "xianmoCounter", expected, value);
                        }
                    }
                }
                if row.category == "GetCardOnRound" {
                    if let Some(eff) = row.effect_round {
                        let armed = row.count_param.unwrap_or(1);
                        let expected = if round >= eff { armed } else { 0 };
                        if *value != expected {
                            return diverge(index, "xianmoCounter", expected, value);
                        }
                    }
                }
            }
        }
        self.last_counters = counters.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        self.last_temp = temp_datas
            .iter()
            .map(|(k, v)| (k.to_string(), *v))
            .collect();
        Ok(())
    }

    /// Tables-mode use acks: ActiveCountable `min(pre + 1, limit)`,
    /// cooldown-family `use round`, Switch tempDatas flip. Also pins
    /// per-frame evolution for used actives.
    fn ack_pending_uses(
        &mut self,
        index: usize,
        round: u32,
        counters: &std::collections::BTreeMap<i64, i64>,
        temp_datas: &std::collections::BTreeMap<i64, i64>,
    ) -> Result<(), Divergence> {
        if let Some(value) = counters.get(&7119) {
            self.check_7119_frame(index, round, *value)?;
        }
        let tables = self.xianmo.as_ref().expect("tables mode");
        for (id, value) in counters {
            if *id == 7119 {
                continue;
            }
            let Some(row) = tables.strategy(*id) else {
                continue;
            };
            match row.category.as_str() {
                "ActiveCountable" => {
                    if *value < 0 {
                        continue;
                    }
                    let uses_before = self
                        .use_rounds
                        .get(id)
                        .map(|v| v.iter().filter(|u| **u <= round).count() as i64)
                        .unwrap_or(0);
                    let expected = match row.count_param {
                        // Four wins grant one charge by changing 0 to -1.
                        None if *id == 23052 => 0,
                        Some(limit) => uses_before.min(limit),
                        None => uses_before,
                    };
                    let pending_here = self
                        .pending_uses
                        .iter()
                        .any(|(_, r, s, _, _)| *r == round && s == id);
                    // A cooldown reset can happen without a strategy-use event.
                    let recharged = matches!(*id, 23047 | 26004 | 33015 | 37001) && *value == 0;
                    if !pending_here && *value != expected && !recharged {
                        return diverge(index, "xianmoCounter", expected, value);
                    }
                }
                "Switch" | "SwitchEffect" => {
                    if *value != 0 {
                        return diverge(index, "xianmoCounter", 0, value);
                    }
                }
                "ActiveCoolDown" => {
                    let pending_here = self
                        .pending_uses
                        .iter()
                        .any(|(_, r, s, _, _)| *r == round && s == id);
                    if pending_here {
                        continue;
                    }
                    if let Some(last) = self
                        .use_rounds
                        .get(id)
                        .and_then(|v| v.iter().filter(|u| **u <= round).max())
                    {
                        if *value != *last as i64 {
                            return diverge(index, "xianmoCounter", last, value);
                        }
                    } else {
                        let initial = if *id == 7044 { i64::from(row.effect_round.unwrap_or(11)) } else { 0 };
                        if *value != initial {
                            return diverge(index, "xianmoCounter", initial, value);
                        }
                    }
                }
                "JiCard" => {
                    let pending_here = self
                        .pending_uses
                        .iter()
                        .any(|(_, r, s, _, _)| *r == round && s == id);
                    if pending_here {
                        continue;
                    }
                    if let Some(last) = self
                        .use_rounds
                        .get(id)
                        .and_then(|v| v.iter().filter(|u| **u <= round).max())
                    {
                        if *value != *last as i64 {
                            return diverge(index, "xianmoCounter", last, value);
                        }
                    }
                }
                _ => {}
            }
        }
        let mut still: Vec<(usize, u32, i64, i64, Option<i64>)> = Vec::new();
        for (idx, r, strategy, pre, pre_temp) in std::mem::take(&mut self.pending_uses) {
            let category = tables
                .strategy(strategy)
                .map(|row| row.category.as_str())
                .unwrap_or("?");
            if matches!(category, "Switch" | "SwitchEffect") {
                let flipped = 1 - pre_temp.unwrap_or(0);
                if temp_datas.get(&strategy) == Some(&flipped) {
                    continue;
                }
                if round > r {
                    return diverge(
                        idx,
                        "xianmoUseAck",
                        format!("{strategy} temp flip in round {r}"),
                        "never acked",
                    );
                }
                still.push((idx, r, strategy, pre, pre_temp));
                continue;
            }
            if strategy == 7119 {
                if let (Some(vpost), Some(vpre)) = (self.t7119_vpost, self.t7119_vpre) {
                    if vpost != vpre && counters.get(&strategy) == Some(&vpost) {
                        continue;
                    }
                }
                if round > r {
                    return diverge(
                        idx,
                        "xianmoUseAck",
                        format!("{strategy} post-use counter in round {r}"),
                        "never acked",
                    );
                }
                still.push((idx, r, strategy, pre, pre_temp));
                continue;
            }
            let expected = match category {
                "ActiveCountable" => {
                    match tables.strategy(strategy).and_then(|row| row.count_param) {
                        Some(limit) => (pre + 1).min(limit),
                        None => pre + 1,
                    }
                }
                _ => r as i64,
            };
            if counters.get(&strategy) == Some(&expected) {
                continue;
            }
            if round > r {
                return diverge(
                    idx,
                    "xianmoUseAck",
                    format!("{strategy}={expected} in round {r}"),
                    "never acked",
                );
            }
            still.push((idx, r, strategy, pre, pre_temp));
        }
        self.pending_uses = still;
        Ok(())
    }

    /// End-of-trace sweep: counter first-appearance exactness per category
    /// (tables mode) + leftover pending acks. `eliminated` tolerates
    /// final-round pending acks (server may never ack a dead seat).
    pub(super) fn finalize(
        &self,
        report: &mut RestoreReport,
        final_round: u32,
        eliminated: bool,
        talent_pending: &[(u32, i64, usize)],
    ) -> Result<(), Divergence> {
        for (idx, r, _, _) in &self.pending_selects {
            if eliminated && *r == final_round {
                continue;
            }
            return diverge(
                *idx,
                "xianmoSelectAck",
                format!("ack in round {r}"),
                "never acked",
            );
        }
        for (idx, r, _, _, _) in &self.pending_uses {
            if eliminated && *r == final_round {
                continue;
            }
            return diverge(
                *idx,
                "xianmoUseAck",
                format!("ack in round {r}"),
                "never acked",
            );
        }
        for (idx, r, _, _) in &self.pending_fumos {
            if eliminated && *r == final_round {
                continue;
            }
            return diverge(
                *idx,
                "xianmoFumoAck",
                format!("ack in round {r}"),
                "never acked",
            );
        }
        for (idx, r, sid, ordinal) in &self.pending_costs {
            if eliminated && *r == final_round {
                continue;
            }
            return diverge(
                *idx,
                "xianmoUseCost",
                format!("{sid} use #{ordinal} cost in round {r}"),
                "never landed",
            );
        }
        if let Some(table) = &self.talents {
            for (r, picked, idx) in talent_pending {
                let d = crate::talents::immediate_life_delta(table, *picked);
                if d == 0 {
                    continue;
                }
                if eliminated && *r == final_round {
                    continue;
                }
                return diverge(
                    *idx,
                    "talentDelta",
                    format!("talent {picked} delta {d} landed"),
                    "never landed",
                );
            }
        }
        if let Some(tables) = &self.xianmo {
            for id in &self.ever_held {
                let Some(row) = tables.strategy(*id) else {
                    continue;
                };
                let select_round = self.select_round.get(id).copied();
                let due: Option<(u32, i64)> = match row.category.as_str() {
                    "ActiveCountable" => select_round.map(|s| (s, 0)),
                    "GetRongHuiCardOnRound" => select_round.map(|s| (s, i64::from(row.effect_round == Some(s)))),
                    "JiCard" | "ActiveCoolDown" if row.category == "JiCard" || *id == 7044 => {
                        select_round.map(|s| (s, row.effect_round.unwrap_or(0) as i64))
                    }
                    "GetCardOnRound" => select_round.and_then(|s| {
                        row.effect_round.map(|e| {
                            (
                                s,
                                if s >= e {
                                    row.count_param.unwrap_or(1)
                                } else {
                                    0
                                },
                            )
                        })
                    }),
                    "Switch" => select_round.map(|s| (s + 1, 0)),
                    "SwitchEffect" | "FuMo" => select_round.map(|s| {
                        (row.effect_round.map_or(s + 1, |due| due.max(s)), 0)
                    }),
                    "ActiveCoolDown" => None,
                    "AddCardPool" if select_round.zip(row.effect_round).is_some_and(|(s, e)| s >= e) => {
                        select_round.map(|round| (round, 1))
                    }
                    _ if row.effect_round.is_some() => row.effect_round.map(|e| {
                        let s1 = select_round.map(|s| s + 1).unwrap_or(0);
                        (e.max(s1), crate::xian_mo::normal_effr_counter_value(row))
                    }),
                    _ => select_round.map(|s| {
                        if self.suan_defaulted.contains(id) {
                            (s, 0)
                        } else {
                            (s + 1, 0)
                        }
                    }),
                };
                if row.category == "ActiveCoolDown" && *id != 7044 {
                    if let Some((first_round, first_val, first_idx)) = self.counter_first.get(id) {
                        if *first_val == 0 {
                            let at_select_plus_one =
                                matches!(self.select_round.get(id), Some(s) if *first_round == s + 1);
                            if !at_select_plus_one {
                                return diverge(
                                    *first_idx,
                                    "xianmoCounter",
                                    format!("{id} unused key first (round select+1, value 0)"),
                                    format!("appeared round {first_round} value {first_val}"),
                                );
                            }
                            if let Some(first_use) = self.first_use_round.get(id) {
                                if !(*first_round < *first_use) {
                                    return diverge(
                                        *first_idx,
                                        "xianmoCounter",
                                        format!("{id} zero key before first use {first_use}"),
                                        format!("appeared round {first_round}"),
                                    );
                                }
                            }
                        } else if let Some(first_use) = self.first_use_round.get(id) {
                            if *first_round < *first_use {
                                return diverge(
                                    *first_idx,
                                    "xianmoCounter",
                                    format!("{id} key no earlier than first use {first_use}"),
                                    format!("appeared round {first_round}"),
                                );
                            }
                        } else {
                            return diverge(
                                *first_idx,
                                "xianmoCounter",
                                format!("{id} key only after use"),
                                "appeared without use",
                            );
                        }
                    }
                    continue;
                }
                let Some((due_round, due_value)) = due else {
                    continue;
                };
                if due_round > final_round || !self.rounds_seen.contains(&due_round) {
                    continue;
                }
                match self.counter_first.get(id) {
                    Some((first_round, first_value, _))
                        if *first_round == due_round && *first_value == due_value => {}
                    Some((first_round, first_value, first_idx)) => {
                        return diverge(
                            *first_idx,
                            "xianmoCounterFirst",
                            format!("{id} first (round {due_round}, value {due_value})"),
                            format!("round {first_round} value {first_value}"),
                        );
                    }
                    None => {
                        return diverge(
                            0,
                            "xianmoCounterFirst",
                            format!("{id} first (round {due_round}, value {due_value})"),
                            "never appeared",
                        );
                    }
                }
            }
        }
        for (skip, round) in &self.skip_picks {
            let is_suan = self
                .suan
                .as_ref()
                .map(|s| s.selected == *skip && s.round == *round)
                .unwrap_or(false);
            if is_suan {
                if self.counter_first.contains_key(skip) || self.temp_first.contains_key(skip) {
                    return diverge(
                        0,
                        "xianmoSkipKey",
                        format!("no keys for suanNi skip {skip}"),
                        "keys present",
                    );
                }
                continue;
            }
            let due_round = round + 1;
            if due_round > final_round || !self.rounds_seen.contains(&due_round) {
                continue;
            }
            match self.counter_first.get(skip) {
                Some((r, v, _)) if *r == due_round && *v == 0 => {}
                other => {
                    return diverge(
                        0,
                        "xianmoCounterFirst",
                        format!("skip {skip} counter first (round {due_round}, value 0)"),
                        format!("{other:?}"),
                    );
                }
            }
            match self.temp_first.get(skip) {
                Some((r, v, _)) if *r == due_round && *v == 0 => {}
                other => {
                    return diverge(
                        0,
                        "xianmoTempFirst",
                        format!("skip {skip} temp first (round {due_round}, value 0)"),
                        format!("{other:?}"),
                    );
                }
            }
        }
        report.xianmo_schedule = self.original_schedule.clone().unwrap_or_default();
        report.xianmo_7119_gaps = self.t7119_gaps.clone();
        report.xianmo_final_counters = self.last_counters.clone();
        report.xianmo_final_temp_datas = self.last_temp.clone();
        report.xianmo_suan_ni = self.suan.clone();
        Ok(())
    }
}
