//! Complete restoration of a headless practice match trace.
//!
//! Authority is the pure headless network driver
//! (`research/original-game/headless_driver/`): its per-round `GameStatus`,
//! `PendingDaoYun/Talent` and `BattleResult` frames are the authoritative
//! log. This module rebuilds the self-seat trajectory event by event and
//! requires every recorded field to match exactly; the first divergence
//! stops the restoration and is reported, never widened into a range.
//! Design: `docs/RUST_GLOBAL_RL.md`.

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoredBattle {
    pub round: u32,
    pub winner_id: String,
    pub first_player_id: String,
    pub actor_turn_count: i64,
    pub hp_delta: i64,
    pub life_damage: i64,
    pub self_won: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoredSnapshot {
    pub round: u32,
    pub life: i64,
    pub exp: i64,
    /// Battle realm level (0 when the trace omits it; gates 10002 costs).
    pub level: i64,
    pub hand: Vec<i64>,
    pub next_opponent: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoredXianMoSelect {
    pub round: u32,
    pub candidates: Vec<i64>,
    pub picked: i64,
    pub skip: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoredXianMoUse {
    pub round: u32,
    pub strategy: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoredXianMoFumo {
    pub round: u32,
    pub strategy: i64,
    pub grid: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoredSuanNi {
    pub round: u32,
    pub pendings: Vec<i64>,
    pub selected: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreReport {
    pub snapshots: Vec<RestoredSnapshot>,
    pub battles: Vec<RestoredBattle>,
    pub daoyun_picks: Vec<i64>,
    pub talent_picks: Vec<i64>,
    pub final_round: u32,
    pub final_life: i64,
    pub eliminated: bool,
    pub xianmo_selects: Vec<RestoredXianMoSelect>,
    pub xianmo_uses: Vec<RestoredXianMoUse>,
    pub xianmo_fumos: Vec<RestoredXianMoFumo>,
    pub xianmo_suan_ni: Option<RestoredSuanNi>,
    /// `(battled round, observed heal)` gaps skipped by exact verification:
    /// 逍遥修行 (19001-19005) next-round-start trigger gaps preserved
    /// when `xianMoTriggerPublic` is absent/incomplete (cross-seat
    /// 5020003s reached a non-19004 holder, p11-zhang R7; p1-turkey +6,
    /// p11-zhang +4). When the optional anonymized public field proves
    /// the exact 19001 grant (fresh seats of the next round, stable
    /// numeric seat ids), the heal is checked exactly instead and no
    /// gap is recorded.
    pub xianmo_trigger_gaps: Vec<(u32, i64)>,
    /// `(battled round, observed heal)` bottle-explained battle heals: even
    /// heal with a deployed known healer (user-expert confirmed 2026-11-20).
    /// Odd/benched/no-healer heals still take the legacy path below.
    pub bottle_heals: Vec<(u32, i64)>,
    /// 7119 counter gaps: always empty under the exact TALENT_19 model
    /// (see `XianMoTracker::check_7119_frame`); kept as a report field so
    /// season-trace verification can assert emptiness strictly.
    pub xianmo_7119_gaps: Vec<(u32, String)>,
    /// First-seen (pre-rewrite) `(npc, round)` display schedule.
    pub xianmo_schedule: Vec<(i64, u32)>,
    pub xianmo_final_counters: std::collections::BTreeMap<String, i64>,
    pub xianmo_final_temp_datas: std::collections::BTreeMap<String, i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Divergence {
    pub event_index: usize,
    pub field: String,
    pub expected: String,
    pub actual: String,
}

impl std::fmt::Display for Divergence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "divergence at event {} field {}: expected {} actual {}",
            self.event_index, self.field, self.expected, self.actual
        )
    }
}
impl std::error::Error for Divergence {}

fn diverge<T>(
    event_index: usize,
    field: &str,
    expected: impl std::fmt::Display,
    actual: impl std::fmt::Display,
) -> Result<T, Divergence> {
    Err(Divergence {
        event_index,
        field: field.to_string(),
        expected: expected.to_string(),
        actual: actual.to_string(),
    })
}

/// Trace integers were recorded as raw u64; negative values appear wrapped.
fn signed(value: &Value) -> i64 {
    if let Some(v) = value.as_i64() {
        return v;
    }
    if let Some(v) = value.as_u64() {
        return v as i64;
    }
    0
}

fn int(value: &Value) -> i64 {
    signed(value)
}

fn ints(value: &Value) -> Vec<i64> {
    value
        .as_array()
        .map(|a| a.iter().map(int).collect())
        .unwrap_or_default()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

fn parse_npc_display(value: &Value) -> Vec<(i64, u32)> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .map(|d| (int(&d["id"]), int(&d["round"]) as u32))
                .collect()
        })
        .unwrap_or_default()
}

fn parse_suan_ni(value: &Value) -> Option<RestoredSuanNi> {
    let obj = value.as_object().filter(|o| !o.is_empty())?;
    let null = Value::Null;
    Some(RestoredSuanNi {
        round: int(obj.get("id").unwrap_or(&null)) as u32,
        pendings: ints(obj.get("pendings").unwrap_or(&null)),
        selected: int(obj.get("selected").unwrap_or(&null)),
    })
}

/// First non-empty subset mask whose values sum to `target` (brute force;
/// candidate counts here stay below a dozen).
fn subset_sum_mask(values: &[i64], target: i64) -> Option<u64> {
    if values.is_empty() || values.len() > 20 {
        return None;
    }
    for mask in 1..(1u64 << values.len()) {
        let mut sum = 0;
        for (j, v) in values.iter().enumerate() {
            if mask & (1 << j) != 0 {
                sum += v;
            }
        }
        if sum == target {
            return Some(mask);
        }
    }
    None
}

/// Additive product refine-time life grants, mirroring
/// `cards::refine_life_grant` (restore carries no CardTable; pinned by the
/// crosscheck test below — parser and const must agree on all 13 points).
const PRODUCT_REFINE_LIFE: &[(i64, i64)] = &[
    (33, 2),
    (10033, 4),
    (20033, 8),
    (2000009, 2),
    (2010009, 4),
    (2020009, 8),
];

fn product_refine_life_grant(card_id: i64) -> Option<i64> {
    PRODUCT_REFINE_LIFE
        .iter()
        .find(|(id, _)| *id == card_id)
        .map(|(_, amt)| *amt)
}

/// 天降甘霖 259 conditional splash (threshold, bonus, base), mirroring
/// `cards::storm_splash` (pinned by the crosscheck test below).
const STORM_REFINE_259: (i64, i64, i64) = (90, 5, 20);

fn storm_refine_grant(card_id: i64, refiner_life: i64) -> Option<i64> {
    if card_id != 259 {
        return None;
    }
    let (thresh, bonus, base) = STORM_REFINE_259;
    Some(base + if refiner_life < thresh { bonus } else { 0 })
}

/// Battle-window +命元 cards (no `[炼化]` marker; 38-desc audit 2026-11-20).
/// Residuals: consumed 狸之力 lingers in membership; 133-holder even heals
/// are indistinguishable from bottle plays (no trace exhibits either).
const BATTLE_LIFE_HEALERS: &[(i64, i64)] = &[
    (433, 2),
    (10433, 6),
    (20433, 10),
    (99000101, 2),
    (99010101, 3),
    (99020101, 4),
];

fn battle_life_healer(card_id: i64) -> bool {
    BATTLE_LIFE_HEALERS.iter().any(|(id, _)| *id == card_id)
}

fn str_int_map(value: &Value) -> std::collections::BTreeMap<i64, i64> {
    value
        .as_object()
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| k.parse::<i64>().ok().map(|id| (id, int(v))))
                .collect()
        })
        .unwrap_or_default()
}

mod xian_mo_tracker;

#[cfg(test)]
mod tests;

use xian_mo_tracker::XianMoTracker;

/// Restore one trace (JSONL). Returns the full report or the first
/// divergence; there is no partial-pass state.
pub fn restore_trace(trace: &str) -> Result<RestoreReport, Divergence> {
    restore_trace_impl(trace, None, None)
}

/// Restore with tables: additionally pins XianMo offer pool membership,
/// skip form, per-category counter semantics, use costs, and exact
/// per-talent life deltas (same `immediate_life_delta` the env model uses).
pub fn restore_trace_with_tables(
    trace: &str,
    xianmo: &crate::xian_mo::XianMoTables,
    talents: &crate::talents::TalentTable,
) -> Result<RestoreReport, Divergence> {
    restore_trace_impl(trace, Some(xianmo.clone()), Some(talents.clone()))
}

fn restore_trace_impl(
    trace: &str,
    xianmo: Option<crate::xian_mo::XianMoTables>,
    talents: Option<crate::talents::TalentTable>,
) -> Result<RestoreReport, Divergence> {
    let mut report = RestoreReport {
        snapshots: Vec::new(),
        battles: Vec::new(),
        daoyun_picks: Vec::new(),
        talent_picks: Vec::new(),
        final_round: 0,
        final_life: 0,
        eliminated: false,
        xianmo_selects: Vec::new(),
        xianmo_uses: Vec::new(),
        xianmo_fumos: Vec::new(),
        xianmo_suan_ni: None,
        xianmo_trigger_gaps: Vec::new(),
        xianmo_7119_gaps: Vec::new(),
        bottle_heals: Vec::new(),
        xianmo_schedule: Vec::new(),
        xianmo_final_counters: Default::default(),
        xianmo_final_temp_datas: Default::default(),
    };
    let mut current: Option<RestoredSnapshot> = None;
    let mut pending_battle: Option<RestoredBattle> = None;
    let mut talent_pending: Vec<(u32, i64, usize)> = Vec::new();
    let mut deck_healers: std::collections::BTreeSet<i64> = std::collections::BTreeSet::new();
    let mut tracker = XianMoTracker::new(xianmo, talents);
    for line in trace.lines() {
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
        let npc = parse_npc_display(&event["xianMo"]["npcDisplayDatas"]);
        if !npc.is_empty() {
            tracker.original_schedule = Some(npc);
            break;
        }
    }
    if tracker.xianmo.is_some() {
        tracker.prescan_7119(trace)?;
    }

    for (index, line) in trace.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let event: Value = serde_json::from_str(line).map_err(|e| Divergence {
            event_index: index,
            field: "json".into(),
            expected: "valid json".into(),
            actual: e.to_string(),
        })?;
        match text(&event["type"]).as_str() {
            "GameStatus" => {
                let snap = RestoredSnapshot {
                    round: int(&event["round"]) as u32,
                    life: signed(&event["life"]),
                    exp: int(&event["exp"]),
                    level: event.get("level").map(signed).unwrap_or(0),
                    hand: ints(&event["hand"]),
                    next_opponent: text(&event["next_opp"]),
                };
                for c in &snap.hand {
                    if battle_life_healer(*c) {
                        deck_healers.insert(*c);
                    }
                }
                let xm_early = &event["xianMo"];
                let entries_early: Vec<(i64, Vec<i64>, i64)> = xm_early["strategies"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|s| (int(&s["id"]), ints(&s["pendings"]), int(&s["selected"])))
                            .collect()
                    })
                    .unwrap_or_default();
                tracker.note_landing_grants(snap.round, &entries_early);
                let current_pub = XianMoTracker::parse_trigger_public(&event);
                let overdue_round = tracker
                    .pending_grants
                    .iter()
                    .find(|(r, _)| *r != snap.round)
                    .map(|(r, _)| *r)
                    .or_else(|| {
                        tracker
                            .pending_floor_grants
                            .iter()
                            .find(|(r, _, _)| *r != snap.round)
                            .map(|(r, _, _)| *r)
                    });
                if let Some(r) = overdue_round {
                    return diverge(
                        index,
                        "xianmoGrant",
                        format!("grant landed in round {r}"),
                        "never landed",
                    );
                }
                if let (Some(prev), Some(battle)) = (&current, &pending_battle) {
                    let base = if battle.self_won {
                        prev.life
                    } else {
                        prev.life - battle.life_damage.abs()
                    };
                    let heal = snap.life - base;
                    if tracker.trigger_rounds().contains(&prev.round) {
                        let derived = current_pub
                            .as_ref()
                            .and_then(|next| tracker.derived_19001_grant(prev.round, next));
                        if let Some(grant) = derived {
                            if grant != 0 {
                                tracker.pending_grants.push((snap.round, grant));
                            }
                            XianMoTracker::match_post_battle_heal(
                                prev.round,
                                heal,
                                0,
                                &mut talent_pending,
                                tracker.talents.as_ref(),
                                &mut tracker.pending_grants,
                                &mut tracker.pending_floor_grants,
                                base,
                            )
                            .map_err(|mut d| {
                                d.event_index = index;
                                d.expected = format!("{base} + {}", d.expected);
                                d.actual = snap.life.to_string();
                                d
                            })?;
                            pending_battle = None;
                        } else {
                            report.xianmo_trigger_gaps.push((prev.round, heal));
                            talent_pending.retain(|(r, _, _)| *r > prev.round);
                            tracker.pending_grants.clear();
                            tracker.pending_floor_grants.clear();
                            pending_battle = None;
                        }
                    } else if heal > 0
                        && heal % 2 == 0
                        && deck_healers.iter().any(|h| !prev.hand.contains(h))
                    {
                        report.bottle_heals.push((prev.round, heal));
                        talent_pending.retain(|(r, _, _)| *r > prev.round);
                        tracker.pending_grants.clear();
                        tracker.pending_floor_grants.clear();
                        pending_battle = None;
                    } else {
                        XianMoTracker::match_post_battle_heal(
                            prev.round,
                            heal,
                            5,
                            &mut talent_pending,
                            tracker.talents.as_ref(),
                            &mut tracker.pending_grants,
                            &mut tracker.pending_floor_grants,
                            base,
                        )
                        .map_err(|mut d| {
                            d.event_index = index;
                            d.expected = format!("{base} + {}", d.expected);
                            d.actual = snap.life.to_string();
                            d
                        })?;
                        pending_battle = None;
                    }
                } else if let Some(prev) = &current {
                    if snap.round < prev.round {
                        return diverge(index, "round", format!(">= {}", prev.round), snap.round);
                    }
                    if snap.round == prev.round {
                        if snap.life != prev.life {
                            let mut counts: std::collections::BTreeMap<i64, i64> =
                                std::collections::BTreeMap::new();
                            for c in &prev.hand {
                                *counts.entry(*c).or_insert(0) += 1;
                            }
                            for c in &snap.hand {
                                *counts.entry(*c).or_insert(0) -= 1;
                            }
                            for (id, n) in counts.into_iter().filter(|(_, n)| *n > 0) {
                                if let Some(amt) = product_refine_life_grant(id) {
                                    for _ in 0..n {
                                        tracker.pending_heals.push((snap.round, 1, amt));
                                    }
                                }
                                if let Some(amt) = storm_refine_grant(id, prev.life) {
                                    for _ in 0..n {
                                        tracker.pending_heals.push((snap.round, 1, amt));
                                    }
                                }
                            }
                        }
                        tracker.match_within_round_life(
                            index,
                            snap.round,
                            prev.life,
                            snap.life,
                            &mut talent_pending,
                        )?;
                    }
                }
                if let Some(cap) = current_pub {
                    tracker.record_trigger_public(cap);
                }
                report.final_round = snap.round;
                report.final_life = snap.life;
                let xm = &event["xianMo"];
                tracker.on_status(
                    index,
                    snap.round,
                    snap.life,
                    &entries_early,
                    &str_int_map(&xm["counters"]),
                    &str_int_map(&xm["tempDatas"]),
                    &parse_npc_display(&xm["npcDisplayDatas"]),
                    parse_suan_ni(&xm["suanNiSelectionData"]).as_ref(),
                )?;
                current = Some(snap.clone());
                report.snapshots.push(snap);
            }
            "BattleResult" => {
                let r = &event["result"];
                let Some(prev) = &current else {
                    return diverge(
                        index,
                        "battleWithoutStatus",
                        "GameStatus first",
                        "BattleResult",
                    );
                };
                let round = int(&r["round"]) as u32;
                if round != prev.round {
                    return diverge(index, "battleRound", prev.round, round);
                }
                let winner = text(&r["winnerId"]);
                let battle = RestoredBattle {
                    round,
                    self_won: winner != prev.next_opponent,
                    winner_id: winner,
                    first_player_id: text(&r["firstPlayerId"]),
                    actor_turn_count: int(&r["huiHeCount"]),
                    hp_delta: signed(&r["hpDelta"]),
                    life_damage: signed(&r["lifeDamage"]),
                };
                pending_battle = Some(battle.clone());
                report.battles.push(battle);
            }
            "XianMoSelect" => {
                let round = int(&event["round"]) as u32;
                let candidates = ints(&event["candidates"]);
                let picked = int(&event["picked"]);
                let skip = event["skip"].as_bool().unwrap_or(picked < 1000);
                let sel = tracker.on_select_event(index, round, candidates, picked, skip)?;
                report.xianmo_selects.push(sel);
            }
            "XianMoUse" => {
                let round = int(&event["round"]) as u32;
                let strategy = int(&event["strategy"]);
                let pre = event["counters"]
                    .as_object()
                    .and_then(|o| o.get(&strategy.to_string()))
                    .map(int);
                let pre_temp = event["tempDatas"]
                    .as_object()
                    .and_then(|o| o.get(&strategy.to_string()))
                    .map(int);
                let level = current.as_ref().map(|s| s.level).unwrap_or(0);
                let life = current.as_ref().map(|s| {
                    let mut l = s.life;
                    if let Some(b) = pending_battle.as_ref() {
                        if !b.self_won {
                            l -= b.life_damage.abs();
                        }
                    }
                    l
                });
                let use_event =
                    tracker.on_use_event(index, round, strategy, pre, pre_temp, level, life)?;
                report.xianmo_uses.push(use_event);
            }
            "XianMoFuMo" => {
                let fumo = tracker.on_fumo_event(
                    index,
                    int(&event["round"]) as u32,
                    int(&event["strategy"]),
                    int(&event["grid"]),
                )?;
                report.xianmo_fumos.push(fumo);
            }
            "XianMoSuanNi" => {
                let round = int(&event["round"]) as u32;
                let suan = parse_suan_ni(&event["suanNi"]).ok_or_else(|| Divergence {
                    event_index: index,
                    field: "xianmoSuanNi".into(),
                    expected: "non-empty suanNiSelectionData".into(),
                    actual: "empty".into(),
                })?;
                tracker.on_suanni_event(index, round, suan)?;
            }
            "PendingDaoYun" | "PendingTalent" => {
                let candidates = ints(&event["candidates"]);
                let picked = int(&event["picked"]);
                if !candidates.contains(&picked) {
                    return diverge(index, "picked", format!("one of {candidates:?}"), picked);
                }
                if text(&event["type"]) == "PendingDaoYun" {
                    report.daoyun_picks.push(picked);
                } else {
                    report.talent_picks.push(picked);
                    talent_pending.push((report.final_round, picked, index));
                }
            }
            _ => {}
        }
    }

    let (final_round, eliminated) = (report.final_round, report.final_life <= 0);
    tracker.finalize(&mut report, final_round, eliminated, &talent_pending)?;
    if report.snapshots.is_empty() {
        return diverge(0, "snapshots", ">= 1 GameStatus", 0);
    }
    if report.battles.len() as u32 != report.final_round && report.final_life > 0 {
        return diverge(
            report.snapshots.len(),
            "battles",
            format!("{} battles for final round", report.battles.len()),
            format!(
                "final round {} with life {}",
                report.final_round, report.final_life
            ),
        );
    }
    report.eliminated = report.final_life <= 0;
    Ok(report)
}

