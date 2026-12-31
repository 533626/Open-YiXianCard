//! Global-env smoke and captured-round validation entry.
//!
//! `smoke` exercises the batch self-play skeleton without any game client.
//! `validate <fixture.json>` replays one round captured from the headless
//! original client and requires the exact admission triple
//! (winner / actorTurn / hpDelta); live authority itself comes from the
//! client network layer.

#[path = "global_env/career.rs"]
mod career;

#[path = "global_env/arrange.rs"]
mod arrange;

use std::collections::BTreeMap;
use std::process::ExitCode;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use yixian_engine::{load_fixture_file, run_replay_fixture};
use yixian_env::global_env::{
    BatchEnv, GamePhase, GlobalAction, MatchConfig, MatchState, ProfileId, RoundReport, SeatPlan,
    SeatState, SEAT_COUNT,
};

// Optional per-seat private data in reset.configs[i].roster[j]. Keep
// ProfileId and MatchConfig unchanged for ordinary and older clients.
fn load_relic_types(game: &mut MatchState, config: &serde_json::Value) -> Result<(), String> {
    for (seat, state) in game.seats.iter_mut().enumerate() {
        if let Some(value) = config["roster"][seat].get("relicType") {
            state.relic_type = serde_json::from_value(value.clone())
                .map_err(|e| format!("roster[{seat}].relicType: {e}"))?;
        }
    }
    Ok(())
}

fn smoke() -> Result<(), String> {
    let roster = (0..SEAT_COUNT)
        .map(|i| ProfileId::new(2_000_004, 2 + (i % 4) as i64).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let cfg = MatchConfig {
        seed: 42,
        season_mechanism: 0,
        roster,
        max_rounds: 2,
    };
    let mut env = BatchEnv::reset(vec![cfg.clone(), cfg]).map_err(|e| e.to_string())?;
    let actions = vec![vec![GlobalAction::Pass; SEAT_COUNT]; 2];
    let out = env.step_batch(&actions).map_err(|e| e.to_string())?;
    let obs = env.observations().map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::json!({"smoke": "ok", "matches": out.len(), "seats": out[0].len(), "phase": format!("{:?}", obs[0][0].phase)})
    );
    Ok(())
}

fn validate(path: &str) -> Result<bool, String> {
    let fixture = load_fixture_file(path).map_err(|e| e.to_string())?;
    let summary = run_replay_fixture(&fixture).map_err(|e| e.to_string())?;
    let exact = summary.matches_fixture(&fixture);
    println!(
        "{}",
        serde_json::json!({
            "fixture": path,
            "winner": format!("{:?}", summary.winner_side),
            "actorTurn": summary.actor_turn_count,
            "hpDelta": summary.hp_delta_p1_minus_p2,
            "exact": exact,
        })
    );
    Ok(exact)
}

fn restore(paths: &[String]) -> Result<bool, String> {
    let xianmo = yixian_env::xian_mo::XianMoTables::load(std::path::Path::new(
        yixian_env::tables::CONFIG_DIR,
    ))
    .ok();
    let talents = yixian_env::talents::TalentTable::load(std::path::Path::new(
        yixian_env::tables::TALENT_ARCHIVE,
    ))
    .ok();
    let tables = xianmo.is_some() && talents.is_some();
    let mut all_ok = true;
    for path in paths {
        let trace = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let result = match (&xianmo, &talents) {
            (Some(x), Some(t)) => {
                yixian_env::headless_restore::restore_trace_with_tables(&trace, x, t)
            }
            _ => yixian_env::headless_restore::restore_trace(&trace),
        };
        match result {
            Ok(r) => println!(
                "{}",
                serde_json::json!({
                    "trace": path, "restored": true, "tables": tables,
                    "rounds": r.final_round, "battles": r.battles.len(),
                    "snapshots": r.snapshots.len(), "finalLife": r.final_life,
                    "eliminated": r.eliminated,
                    "daoyunPicks": r.daoyun_picks, "talentPicks": r.talent_picks,
                    "xianmoSelects": r.xianmo_selects.iter().map(|s| s.picked).collect::<Vec<_>>(),
                    "xianmoUses": r.xianmo_uses.len(), "xianmoFumos": r.xianmo_fumos.len(),
                    "xianmoSuanNi": r.xianmo_suan_ni,
                    "xianmoTriggerGaps": r.xianmo_trigger_gaps,
                    "bottleHeals": r.bottle_heals,
                })
            ),
            Err(d) => {
                all_ok = false;
                println!(
                    "{}",
                    serde_json::json!({
                        "trace": path, "restored": false, "tables": tables,
                        "divergence": {"event": d.event_index, "field": d.field, "expected": d.expected, "actual": d.actual},
                    })
                );
            }
        }
    }
    Ok(all_ok)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SeatView<'a> {
    #[serde(flatten)]
    seat: &'a SeatState,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    talent_temp_datas: BTreeMap<&'static str, i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pool_remaining: Option<BTreeMap<i64, i64>>,
    hand_cap: usize,
    chance_cap: i64,
    exp_to_next_breakthrough: i64,
}

fn seat_view(m: &MatchState, index: usize) -> SeatView<'_> {
    let seat = &m.seats[index];
    let pool_remaining = m.pools.get(index).and_then(Option::as_ref).map(|pool| {
        pool.remaining_for_seat(seat.profile.character_id / 1_000_000, seat.pool_career())
    });
    SeatView {
        seat,
        // Own preparation counters, including the one read by Card_19.UpdateCardFace.
        talent_temp_datas: m.preparation_counters(seat),
        pool_remaining,
        chance_cap: m.effective_chance_cap_for_seat(index),
        hand_cap: m.effective_hand_cap_for_seat(index),
        exp_to_next_breakthrough: m.breakthrough_shortfall(seat, m.round).unwrap_or(0),
    }
}

#[inline]
fn push_i64(buf: &mut Vec<u8>, v: i64) {
    let mut n = if v < 0 {
        buf.push(b'-');
        v.wrapping_neg() as u64
    } else {
        v as u64
    };
    let mut tmp = [0u8; 20];
    let mut idx = 20;
    loop {
        idx -= 1;
        tmp[idx] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    buf.extend_from_slice(&tmp[idx..]);
}

fn write_seat_view_json(
    buf: &mut Vec<u8>,
    m: &MatchState,
    index: usize,
    pool_buf: &mut Vec<(i64, i64)>,
) -> serde_json::Result<()> {
    let seat = &m.seats[index];
    serde_json::to_writer(&mut *buf, seat)?;
    debug_assert_eq!(buf.last(), Some(&b'}'));
    buf.pop();
    let counters = m.preparation_counters(seat);
    if !counters.is_empty() {
        buf.extend_from_slice(b",\"talentTempDatas\":");
        serde_json::to_writer(&mut *buf, &counters)?;
    }
    if let Some(pool) = m.pools.get(index).and_then(Option::as_ref) {
        pool.remaining_for_seat_sorted(
            seat.profile.character_id / 1_000_000,
            seat.pool_career(),
            pool_buf,
        );
        buf.extend_from_slice(b",\"poolRemaining\":{");
        for (i, &(id, count)) in pool_buf.iter().enumerate() {
            if i > 0 {
                buf.push(b',');
            }
            buf.push(b'"');
            push_i64(buf, id);
            buf.extend_from_slice(b"\":");
            push_i64(buf, count);
        }
        buf.push(b'}');
    }
    let hand_cap = m.effective_hand_cap_for_seat(index) as i64;
    let chance_cap = m.effective_chance_cap_for_seat(index);
    let exp_to_next = m.breakthrough_shortfall(seat, m.round).unwrap_or(0);
    buf.extend_from_slice(b",\"handCap\":");
    push_i64(buf, hand_cap);
    buf.extend_from_slice(b",\"chanceCap\":");
    push_i64(buf, chance_cap);
    buf.extend_from_slice(b",\"expToNextBreakthrough\":");
    push_i64(buf, exp_to_next);
    buf.push(b'}');
    Ok(())
}

fn match_view_json(m: &MatchState) -> serde_json::Result<String> {
    use std::io::Write;
    let mut buf = Vec::with_capacity(56 * 1024);
    let mut pool_buf = Vec::with_capacity(128);
    let done = m.phase == GamePhase::MatchEnd;
    let _ = write!(
        buf,
        "{{\"round\":{},\"phase\":\"{:?}\",\"done\":{done},\"seats\":[",
        m.round, m.phase
    );
    for i in 0..m.seats.len() {
        if i > 0 {
            buf.push(b',');
        }
        write_seat_view_json(&mut buf, m, i, &mut pool_buf)?;
    }
    buf.extend_from_slice(b"],\"placements\":");
    serde_json::to_writer(&mut buf, &m.placements())?;
    buf.extend_from_slice(b",\"nextOpponents\":");
    serde_json::to_writer(&mut buf, &m.peek_next_opponents())?;
    buf.push(b'}');
    Ok(unsafe { String::from_utf8_unchecked(buf) })
}

fn seat_delta_json(m: &MatchState, match_index: usize, seat: usize) -> serde_json::Result<String> {
    let mut buf = Vec::with_capacity(8 * 1024);
    let mut pool_buf = Vec::with_capacity(128);
    buf.extend_from_slice(b"{\"matchIndex\":");
    push_i64(&mut buf, match_index as i64);
    buf.extend_from_slice(b",\"seat\":");
    push_i64(&mut buf, seat as i64);
    buf.extend_from_slice(b",\"data\":");
    write_seat_view_json(&mut buf, m, seat, &mut pool_buf)?;
    buf.push(b'}');
    Ok(unsafe { String::from_utf8_unchecked(buf) })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MatchView<T> {
    round: u32,
    phase: String,
    done: bool,
    seats: Vec<T>,
    placements: Vec<Option<u8>>,
    next_opponents: [Option<usize>; SEAT_COUNT],
}

fn match_view_with<T>(m: &MatchState, make_seat: impl FnMut(usize) -> T) -> MatchView<T> {
    MatchView {
        round: m.round,
        phase: format!("{:?}", m.phase),
        done: m.phase == GamePhase::MatchEnd,
        seats: (0..m.seats.len()).map(make_seat).collect(),
        placements: m.placements(),
        next_opponents: m.peek_next_opponents(),
    }
}

fn match_view(m: &MatchState) -> MatchView<SeatView<'_>> {
    match_view_with(m, |i| seat_view(m, i))
}

#[derive(Serialize)]
struct PolicyXianMoView<'a> {
    strategies: &'a [yixian_env::xian_mo::XianMoSelection],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PolicySeatView<'a> {
    round: u32,
    career_id: Option<i64>,
    level: i64,
    exp: i64,
    life: i64,
    chance: i64,
    eliminated: bool,
    hand: &'a [i64],
    grid: &'a [i64],
    xian_mo: PolicyXianMoView<'a>,
    exp_to_next_breakthrough: i64,
}

fn policy_match_view(m: &MatchState) -> MatchView<PolicySeatView<'_>> {
    match_view_with(m, |i| {
        let s = &m.seats[i];
        PolicySeatView {
            round: s.round, career_id: s.career_id, level: s.level,
            exp: s.exp, life: s.life, chance: s.chance, eliminated: s.eliminated,
            hand: &s.hand, grid: &s.grid,
            xian_mo: PolicyXianMoView { strategies: &s.xian_mo.strategies },
            exp_to_next_breakthrough: m.breakthrough_shortfall(s, m.round).unwrap_or(0),
        }
    })
}

fn view(m: &MatchState) -> serde_json::Value {
    serde_json::to_value(match_view(m)).expect("serializable match view")
}

enum ViewRows {
    Views(Vec<String>),
    SeatDeltas(Vec<String>),
}

#[derive(Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
enum Receipt<'a> {
    Reset {},
    Arrange { executed_steps: usize },
    Fork {
        workspace: &'a str,
        count: usize,
    },
    Economy {
        executed_replaces: &'a [[usize; SEAT_COUNT]],
    },
    Round {
        reports: &'a [RoundReport],
        #[serde(skip_serializing_if = "Option::is_none")]
        grads: Option<&'a [Vec<yixian_env::policy::SeatGrad>]>,
    },
}

impl ViewRows {
    fn full(batch: &BatchEnv) -> Result<Self, String> {
        Self::from_matches(batch, match_view_json)
    }

    fn for_policy(batch: &BatchEnv, req: &serde_json::Value) -> Result<Self, String> {
        Self::for_policy_flag(batch, req.get("policyViews").and_then(|v| v.as_bool()) == Some(true))
    }

    fn for_policy_flag(batch: &BatchEnv, policy_views: bool) -> Result<Self, String> {
        if policy_views {
            Self::from_matches(batch, |m| serde_json::to_string(&policy_match_view(m)))
        } else {
            Self::full(batch)
        }
    }

    fn from_matches(
        batch: &BatchEnv,
        encode: impl Fn(&MatchState) -> serde_json::Result<String> + Sync + Send,
    ) -> Result<Self, String> {
        batch.matches.par_iter().map(encode).collect::<serde_json::Result<_>>()
            .map(Self::Views).map_err(|e| e.to_string())
    }

    fn response(self, receipt: Receipt<'_>) -> Result<String, String> {
        use std::io::Write;
        let (key, items) = match &self {
            ViewRows::Views(v) => ("views", v.as_slice()),
            ViewRows::SeatDeltas(v) => ("seatDeltas", v.as_slice()),
        };
        let approx_len: usize = items.iter().map(|r| r.len() + 1).sum::<usize>() + 256;
        let mut buf = Vec::with_capacity(approx_len);
        let _ = write!(buf, "{{\"ok\":true,\"{key}\":[");
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                buf.push(b',');
            }
            buf.extend_from_slice(item.as_bytes());
        }
        buf.push(b']');
        match receipt {
            Receipt::Reset {} => {}
            Receipt::Arrange { executed_steps } => {
                let _ = write!(buf, ",\"executedSteps\":{executed_steps}");
            }
            Receipt::Fork { workspace, count } => {
                buf.extend_from_slice(b",\"workspace\":");
                serde_json::to_writer(&mut buf, workspace).map_err(|e| e.to_string())?;
                let _ = write!(buf, ",\"count\":{count}");
            }
            Receipt::Economy { executed_replaces } => {
                buf.extend_from_slice(b",\"executedReplaces\":");
                serde_json::to_writer(&mut buf, executed_replaces).map_err(|e| e.to_string())?;
            }
            Receipt::Round { reports, grads } => {
                buf.extend_from_slice(b",\"reports\":");
                serde_json::to_writer(&mut buf, reports).map_err(|e| e.to_string())?;
                if let Some(g) = grads {
                    buf.extend_from_slice(b",\"grads\":");
                    serde_json::to_writer(&mut buf, g).map_err(|e| e.to_string())?;
                }
            }
        }
        buf.push(b'}');
        Ok(unsafe { String::from_utf8_unchecked(buf) })
    }
}

#[cfg(test)]
fn workspace_name(req: &serde_json::Value) -> &str {
    req.get("workspace")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("main")
}

fn fork_workspace(
    workspaces: &mut std::collections::HashMap<String, BatchEnv>,
    req: &serde_json::Value,
) -> Result<String, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct ForkSpec {
        match_index: usize,
        branch_seed: u64,
    }
    let src_name = req
        .get("src")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("main");
    let dst_name = req
        .get("dst")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("branch")
        .to_string();
    let seat = req
        .get("seat")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize)
        .unwrap_or(0);
    if seat >= SEAT_COUNT {
        return Err(format!("seat {seat} out of range"));
    }
    let sanitize_private = req
        .get("sanitizePrivate")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let return_views = req
        .get("returnViews")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let specs: Vec<ForkSpec> =
        serde_json::from_value(req["specs"].clone()).map_err(|e| e.to_string())?;
    let forked_matches: Vec<MatchState> = {
        let src_batch = workspaces
            .get(src_name)
            .ok_or_else(|| format!("fork before reset (missing workspace '{src_name}')"))?;
        for spec in &specs {
            if spec.match_index >= src_batch.matches.len() {
                return Err(format!(
                    "matchIndex {} out of range ({})",
                    spec.match_index,
                    src_batch.matches.len()
                ));
            }
        }
        specs
            .par_iter()
            .map(|spec| {
                let mut m = src_batch.matches[spec.match_index].clone();
                if sanitize_private {
                    m.sanitize_clone_for_seat(seat, spec.branch_seed)
                        .map_err(|e| e.to_string())?;
                } else {
                    m.reseed_branch(spec.branch_seed);
                }
                Ok(m)
            })
            .collect::<Result<Vec<_>, String>>()?
    };
    let count = forked_matches.len();
    workspaces.insert(
        dst_name.clone(),
        BatchEnv {
            matches: forked_matches,
        },
    );
    if return_views {
        let dst_batch = &workspaces[&dst_name];
        ViewRows::full(dst_batch)?.response(Receipt::Fork {
            workspace: &dst_name,
            count,
        })
    } else {
        Ok(serde_json::json!({
            "ok": true,
            "workspace": dst_name,
            "count": count,
        })
        .to_string())
    }
}

#[cfg(test)]
fn capture_flags(req: &serde_json::Value) -> (bool, bool) {
    let capture_own_board = req
        .get("captureOwnBoard")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let capture_public_boards = req
        .get("capturePublicBoards")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    (capture_own_board, capture_public_boards)
}

#[cfg(test)]
fn replace_wave(batch: &mut BatchEnv, req: &serde_json::Value) -> Result<String, String> {
    let plans = Vec::<Vec<SeatPlan>>::deserialize(&req["plans"]).map_err(|e| e.to_string())?;
    let keys = if req
        .get("deltaViews")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        Some(if let Some(keys) = req.get("changedKeys") {
            let mut keys = Vec::<[usize; 2]>::deserialize(keys).map_err(|e| e.to_string())?;
            let mut seen = std::collections::HashSet::new();
            keys.retain(|&[m, s]| {
                m < batch.matches.len() && s < batch.matches[m].seats.len() && seen.insert([m, s])
            });
            keys
        } else {
            plans
                .iter()
                .enumerate()
                .flat_map(|(m, row)| {
                    row.iter()
                        .enumerate()
                        .filter(|(_, plan)| plan.wave_action())
                        .map(move |(s, _)| [m, s])
                })
                .collect()
        })
    } else {
        None
    };
    let executed = batch
        .replace_wave_batch(&plans)
        .map_err(|e| e.to_string())?;
    let rows = match keys {
        Some(keys) => ViewRows::SeatDeltas(
            keys.par_iter()
                .map(|&[m, s]| seat_delta_json(&batch.matches[m], m, s))
                .collect::<serde_json::Result<_>>()
                .map_err(|e| e.to_string())?,
        ),
        None => ViewRows::full(batch)?,
    };
    rows.response(Receipt::Economy {
        executed_replaces: &executed,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServeEnvelope<'a> {
    cmd: Option<&'a str>,
    workspace: Option<&'a str>,
    #[serde(borrow)]
    memory_fuse: Option<&'a RawValue>,
    #[serde(borrow)]
    plans: Option<&'a RawValue>,
    #[serde(borrow)]
    requests: Option<&'a RawValue>,
    #[serde(borrow)]
    configs: Option<&'a RawValue>,
    #[serde(borrow)]
    puppet_overlays: Option<&'a RawValue>,
    #[serde(borrow)]
    changed_keys: Option<&'a RawValue>,
    #[serde(default)]
    delta_views: Option<bool>,
    #[serde(default)]
    policy_views: Option<bool>,
    #[serde(default)]
    fitted_weights: Option<bool>,
    #[serde(default)]
    capture_own_board: Option<bool>,
    #[serde(default)]
    capture_public_boards: Option<bool>,
}

fn apply_puppet_overlays_raw(batch: &mut BatchEnv, raw: Option<&RawValue>) -> Result<(), String> {
    if let Some(overlays_raw) = raw {
        let overlays: Vec<Vec<Option<yixian_env::global_env::PuppetSnap>>> =
            serde_json::from_str(overlays_raw.get()).map_err(|e| e.to_string())?;
        for (mi, snaps) in overlays.into_iter().enumerate() {
            if mi < batch.matches.len() {
                batch.matches[mi].puppet_overlay = snaps;
            }
        }
    }
    Ok(())
}

fn replace_wave_fast(batch: &mut BatchEnv, env: &ServeEnvelope<'_>) -> Result<String, String> {
    let plans_raw = env.plans.ok_or_else(|| "missing plans".to_string())?;
    let plans: Vec<Vec<SeatPlan>> =
        serde_json::from_str(plans_raw.get()).map_err(|e| e.to_string())?;
    let keys = if env.delta_views.unwrap_or(false) {
        Some(if let Some(keys_raw) = env.changed_keys {
            let mut keys: Vec<[usize; 2]> =
                serde_json::from_str(keys_raw.get()).map_err(|e| e.to_string())?;
            let mut seen = std::collections::HashSet::with_capacity(keys.len());
            keys.retain(|&[m, s]| {
                m < batch.matches.len() && s < batch.matches[m].seats.len() && seen.insert([m, s])
            });
            keys
        } else {
            plans
                .iter()
                .enumerate()
                .flat_map(|(m, row)| {
                    row.iter()
                        .enumerate()
                        .filter(|(_, plan)| plan.wave_action())
                        .map(move |(s, _)| [m, s])
                })
                .collect()
        })
    } else {
        None
    };
    let executed = batch.replace_wave_batch(&plans).map_err(|e| e.to_string())?;
    let rows = match keys {
        Some(keys) => ViewRows::SeatDeltas(
            keys.par_iter()
                .map(|&[m, s]| seat_delta_json(&batch.matches[m], m, s))
                .collect::<serde_json::Result<_>>()
                .map_err(|e| e.to_string())?,
        ),
        None => ViewRows::full(batch)?,
    };
    rows.response(Receipt::Economy { executed_replaces: &executed })
}

/// NDJSON batch serve for the Python training loop: tables load once,
/// then one JSON command per line (`reset` / `round` / `round_policies` / `ping`).
fn serve(root: &str) -> Result<(), String> {
    use std::io::{BufRead, BufWriter, Write};
    if let Some(threads) = std::env::var("RAYON_NUM_THREADS")
        .ok()
        .and_then(|n| n.parse::<usize>().ok())
        .filter(|&n| n > 0)
    {
        yixian_env::workers::init_search_workers(threads).map_err(|e| e.to_string())?;
    }
    let root_path = std::path::Path::new(root);
    let mut tables = yixian_env::tables::EnvTables::load(root_path).map_err(|e| e.to_string())?;
    let mut workspaces: std::collections::HashMap<String, BatchEnv> =
        std::collections::HashMap::new();
    let stdin = std::io::stdin();
    let mut stdout = BufWriter::with_capacity(64 * 1024, std::io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let trimmed = line.trim_start_matches('\u{feff}').trim();
        if trimmed.is_empty() {
            continue;
        }
        let env: ServeEnvelope<'_> = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                writeln!(stdout, "{}", serde_json::json!({"ok": false, "error": e.to_string()}))
                    .map_err(|e| e.to_string())?;
                stdout.flush().map_err(|e| e.to_string())?;
                continue;
            }
        };
        let ws = env.workspace.filter(|s| !s.is_empty()).unwrap_or("main").to_string();
        let err_json = |msg: &str| serde_json::json!({"ok": false, "error": msg}).to_string();
        let has_plan_memory_fuse = env.cmd != Some("replace_wave")
            && env.plans.is_some_and(|p| p.get().contains("\"memoryFuse\""))
            && serde_json::from_str::<serde_json::Value>(env.plans.unwrap().get())
                .ok()
                .and_then(|v| v.as_array().cloned())
                .is_some_and(|rows| {
                    rows.iter()
                        .filter_map(|row| row.as_array())
                        .flatten()
                        .any(|p| p.get("memoryFuse").is_some())
                });
        let resp = match env.cmd {
            _ if env.memory_fuse.is_some() => {
                err_json("memoryFuse belongs in a replace_wave seat plan")
            }
            _ if has_plan_memory_fuse => err_json("memoryFuse requires replace_wave"),
            Some("choose_careers" | "continuation_seeds") => {
                let req: serde_json::Value =
                    serde_json::from_str(trimmed).map_err(|e| e.to_string())?;
                career::run(workspaces.get_mut(&ws), &req)
                    .unwrap_or_else(|error| serde_json::json!({"ok": false, "error": error}))
                    .to_string()
            }
            Some("ping") => serde_json::json!({
                "ok": true,
                "pong": true,
                "robustBeam": yixian_env::global_env::robust_beam_enabled(),
                "capabilities": ["deltaViews", "cachedRanks", "publicBoards", "fork", "workspaces", "memoryFuse", "policyViews"]
            })
            .to_string(),
            Some("arrange") => {
                let req: serde_json::Value =
                    serde_json::from_str(trimmed).map_err(|e| e.to_string())?;
                arrange::run(workspaces.get_mut(&ws), &req).unwrap_or_else(|error| err_json(&error))
            }
            Some("reset") => (|| -> Result<String, String> {
                let configs_raw = env.configs.ok_or_else(|| "missing configs".to_string())?;
                let configs: Vec<MatchConfig> =
                    serde_json::from_str(configs_raw.get()).map_err(|e| e.to_string())?;
                let need_extra = configs_raw.get().contains("\"relicType\"")
                    || configs_raw.get().contains("\"talentResonances\"");
                let raw_configs: Option<Vec<serde_json::Value>> = if need_extra {
                    Some(serde_json::from_str(configs_raw.get()).map_err(|e| e.to_string())?)
                } else {
                    None
                };
                let fitted_weights = env
                    .fitted_weights
                    .unwrap_or_else(yixian_env::global_env::fitted_pool_weights_enabled);
                for c in &configs {
                    tables.warm_season(c.season_mechanism).map_err(|e| e.to_string())?;
                }
                let mut batch = BatchEnv::reset(configs).map_err(|e| e.to_string())?;
                let tables_ref = &tables;
                batch.matches.par_iter_mut().enumerate().try_for_each(|(idx, m)| -> Result<(), String> {
                    m.attach_warmed(tables_ref).map_err(|e| e.to_string())?;
                    if let Some(rc) = raw_configs.as_ref().and_then(|v| v.get(idx)) {
                        load_relic_types(m, rc)?;
                        if let Some(ids) = rc.get("talentResonances") {
                            let ids: [i64; SEAT_COUNT] = serde_json::from_value(ids.clone())
                                .map_err(|e| format!("configs[{idx}].talentResonances: {e}"))?;
                            for (seat, id) in ids.into_iter().enumerate() {
                                if id != 0 {
                                    m.select_resonance(seat, id).map_err(|e| e.to_string())?;
                                }
                            }
                        }
                    }
                    if fitted_weights {
                        for p in m.pools.iter_mut().flatten() {
                            p.fitted_weights = true;
                        }
                    }
                    m.ensure_windows();
                    Ok(())
                })?;
                let rows = ViewRows::for_policy_flag(&batch, env.policy_views == Some(true))?;
                workspaces.insert(ws, batch);
                rows.response(Receipt::Reset {})
            })().unwrap_or_else(|e| err_json(&e)),
            Some("fork") => {
                let req: serde_json::Value =
                    serde_json::from_str(trimmed).map_err(|e| e.to_string())?;
                fork_workspace(&mut workspaces, &req).unwrap_or_else(|e| err_json(&e))
            }
            Some("drop_workspace") => {
                let dropped = workspaces.remove(&ws).is_some();
                serde_json::json!({"ok": true, "workspace": ws, "dropped": dropped}).to_string()
            }
            Some("duel") => match workspaces.get(&ws) {
                None => err_json("duel before reset"),
                Some(batch) => {
                    #[derive(serde::Deserialize)]
                    #[serde(rename_all = "camelCase")]
                    struct DuelReq {
                        match_index: usize,
                        a: usize,
                        b: usize,
                        grid_a: Vec<i64>,
                    }
                    let reqs_raw = env.requests.ok_or_else(|| "missing requests".to_string())?;
                    let reqs: Vec<DuelReq> =
                        serde_json::from_str(reqs_raw.get()).map_err(|e| e.to_string())?;
                    let results: Vec<serde_json::Value> = reqs
                        .par_iter()
                        .map(|r| {
                            match batch
                                .matches
                                .get(r.match_index)
                                .ok_or_else(|| "match index out of range".to_string())
                                .and_then(|m| {
                                    m.eval_duel(r.a, r.b, &r.grid_a).map_err(|e| e.to_string())
                                }) {
                                Ok((won, hp_delta)) => {
                                    serde_json::json!({"ok": true, "won": won, "hpDelta": hp_delta})
                                }
                                Err(e) => serde_json::json!({"ok": false, "error": e}),
                            }
                        })
                        .collect();
                    serde_json::json!({"ok": true, "results": results}).to_string()
                }
            },
            Some("beam") => match workspaces.get(&ws) {
                None => err_json("beam before reset"),
                Some(batch) => {
                    #[derive(serde::Deserialize)]
                    #[serde(rename_all = "camelCase")]
                    struct BeamReq {
                        match_index: usize,
                        seat: usize,
                        pool: Vec<i64>,
                        cap: usize,
                        opponents: Vec<usize>,
                        #[serde(default)]
                        fast: bool,
                        #[serde(default)]
                        budget: Option<String>,
                        #[serde(default)]
                        payment_hint: bool,
                        beam_physique_weight: Option<f64>,
                    }
                    let reqs_raw = env.requests.ok_or_else(|| "missing requests".to_string())?;
                    let reqs: Vec<BeamReq> =
                        serde_json::from_str(reqs_raw.get()).map_err(|e| e.to_string())?;
                    let results: Vec<serde_json::Value> = reqs
                        .par_iter()
                        .map(|r| {
                            match batch
                                .matches
                                .get(r.match_index)
                                .ok_or_else(|| "match index out of range".to_string())
                                .and_then(|mm| {
                                    mm.beam_deploy_weighted(
                                        r.seat, &r.pool, r.cap, &r.opponents,
                                        r.budget.as_deref() == Some("lite"),
                                        r.fast || r.budget.as_deref() == Some("fast"),
                                        r.payment_hint, r.beam_physique_weight.unwrap_or_default(),
                                    ).map_err(|e| e.to_string())
                                }) {
                                Ok(deploy) if r.payment_hint => serde_json::json!({
                                    "ok": true, "deploy": deploy, "paymentHint": true
                                }),
                                Ok(deploy) => serde_json::json!({"ok": true, "deploy": deploy}),
                                Err(e) => serde_json::json!({"ok": false, "error": e}),
                            }
                        })
                        .collect();
                    serde_json::json!({"ok": true, "results": results}).to_string()
                }
            },
            Some("round_policies") | Some("batch_plan") => {
                let req: serde_json::Value =
                    serde_json::from_str(trimmed).map_err(|e| e.to_string())?;
                match round_policies(workspaces.get_mut(&ws), &req) {
                    Ok(v) => v,
                    Err(e) => err_json(&e),
                }
            }
            Some("round") => match workspaces.get_mut(&ws) {
                None => err_json("round before reset"),
                Some(batch) => {
                    apply_puppet_overlays_raw(batch, env.puppet_overlays)?;
                    let plans_raw = env.plans.ok_or_else(|| "missing plans".to_string())?;
                    let plans: Vec<Vec<SeatPlan>> =
                        serde_json::from_str(plans_raw.get()).map_err(|e| e.to_string())?;
                    let reports = batch
                        .play_round_batch_with_capture_options(
                            &plans,
                            env.capture_own_board.unwrap_or(false),
                            env.capture_public_boards.unwrap_or(false),
                        )
                        .map_err(|e| e.to_string())?;
                    ViewRows::full(batch)?.response(Receipt::Round {
                        reports: &reports,
                        grads: None,
                    })?
                }
            },
            Some("begin_round") => match workspaces.get_mut(&ws) {
                None => err_json("begin_round before reset"),
                Some(batch) => {
                    apply_puppet_overlays_raw(batch, env.puppet_overlays)?;
                    let plans_raw = env.plans.ok_or_else(|| "missing plans".to_string())?;
                    let plans: Vec<Vec<SeatPlan>> =
                        serde_json::from_str(plans_raw.get()).map_err(|e| e.to_string())?;
                    let executed = batch.begin_round_batch(&plans).map_err(|e| e.to_string())?;
                    ViewRows::full(batch)?.response(Receipt::Economy {
                        executed_replaces: &executed,
                    })?
                }
            },
            Some("replace_wave") => match workspaces.get_mut(&ws) {
                None => err_json("replace_wave before reset"),
                Some(batch) => replace_wave_fast(batch, &env).unwrap_or_else(|e| err_json(&e)),
            },
            Some("finish_round") => match workspaces.get_mut(&ws) {
                None => err_json("finish_round before reset"),
                Some(batch) => {
                    let plans_raw = env.plans.ok_or_else(|| "missing plans".to_string())?;
                    let plans: Vec<Vec<SeatPlan>> =
                        serde_json::from_str(plans_raw.get()).map_err(|e| e.to_string())?;
                    let reports = batch
                        .finish_round_batch_with_capture_options(
                            &plans,
                            env.capture_own_board.unwrap_or(false),
                            env.capture_public_boards.unwrap_or(false),
                        )
                        .map_err(|e| e.to_string())?;
                    ViewRows::full(batch)?.response(Receipt::Round {
                        reports: &reports,
                        grads: None,
                    })?
                }
            },
            _ => err_json("unknown cmd"),
        };
        stdout.write_all(resp.as_bytes()).map_err(|e| e.to_string())?;
        stdout.write_all(b"\n").map_err(|e| e.to_string())?;
        stdout.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}
/// Sample every seat plan from the sent population and play the round.
/// `batch_plan` is an alias: plans are not returned, the round is.
fn round_policies(
    env: Option<&mut yixian_env::global_env::BatchEnv>,
    req: &serde_json::Value,
) -> Result<String, String> {
    let Some(batch) = env else {
        return Ok(
            serde_json::json!({"ok": false, "error": "round_policies before reset"}).to_string(),
        );
    };
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Req {
        #[serde(default)]
        policies: Vec<yixian_env::policy::PolicyParams>,
        #[serde(default)]
        assignment: Vec<Vec<usize>>,
        #[serde(default)]
        collect_grads: bool,
        #[serde(default)]
        beam: bool,
        #[serde(default)]
        seed: u64,
        #[serde(default)]
        puppet_overlays: Vec<Vec<Option<yixian_env::global_env::PuppetSnap>>>,
        #[serde(default)]
        beam_opponent_cap: usize,
    }
    let body: Req = serde_json::from_value(req.clone()).map_err(|e| e.to_string())?;
    let (reports, grads) = yixian_env::policy::play_round_with_policies(
        batch,
        &body.policies,
        &body.assignment,
        body.collect_grads,
        body.beam,
        body.seed,
        &body.puppet_overlays,
        body.beam_opponent_cap,
    )
    .map_err(|e| e.to_string())?;
    ViewRows::for_policy(batch, req)?.response(Receipt::Round {
        reports: &reports,
        grads: body.collect_grads.then_some(&grads),
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("serve") => match serve(args.get(1).map(String::as_str).unwrap_or(".")) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("serve failed: {e}");
                ExitCode::FAILURE
            }
        },
        Some("smoke") => match smoke() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("smoke failed: {e}");
                ExitCode::FAILURE
            }
        },
        Some("restore") if args.len() > 1 => match restore(&args[1..]) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(e) => {
                eprintln!("restore failed: {e}");
                ExitCode::FAILURE
            }
        },
        Some("validate") => match args.get(1) {
            Some(path) => match validate(path) {
                Ok(true) => ExitCode::SUCCESS,
                Ok(false) => ExitCode::FAILURE,
                Err(e) => {
                    eprintln!("validate failed: {e}");
                    ExitCode::FAILURE
                }
            },
            None => {
                eprintln!("usage: global_env validate <fixture.json>");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("usage: global_env <smoke|serve [root]|validate <fixture.json>|restore <trace.jsonl>...>");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
fn fixed_tables(root: &std::path::Path) -> yixian_env::global_env::GlobalResult<yixian_env::tables::EnvTables> {
    yixian_env::tables::EnvTables::load_from(
        root, &root.join(yixian_env::tables::CONFIG_DIR),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    #[test]
    fn kunlun_relic_reset_is_explicit_per_seat_and_survives_snapshot() {
        let mut raw = json!({
            "seed": 42, "seasonMechanism": 0, "maxRounds": 2,
            "roster": vec![ProfileId::new(2_000_004, 2).unwrap(); SEAT_COUNT],
        });
        raw["roster"][1]["relicType"] = json!(4);
        let mut m = MatchState::new(serde_json::from_value(raw.clone()).unwrap()).unwrap();
        load_relic_types(&mut m, &raw).unwrap();
        let seats = serde_json::to_value(&m.seats).unwrap();
        assert!(seats[0].get("relicType").is_none());
        assert_eq!(seats[1]["relicType"], 4);
        let restored: Vec<SeatState> = serde_json::from_value(seats).unwrap();
        assert_eq!(restored[0].relic_type, None);
        assert_eq!(restored[1].relic_type, Some(4));
        raw["roster"][1]["relicType"] = json!("invalid");
        assert!(load_relic_types(&mut m, &raw).is_err());
    }

    #[test]
    fn upgrade_only_wave_reports_updated_seat_limits() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = fixed_tables(&root).unwrap();
        let mut batch = BatchEnv::reset(vec![MatchConfig {
            seed: 7,
            season_mechanism: 10,
            max_rounds: 2,
            roster: vec![ProfileId::new(2_000_004, 2).unwrap(); SEAT_COUNT],
        }]).unwrap();
        let m = &mut batch.matches[0];
        m.attach(&mut tables).unwrap();
        let mut plans = vec![SeatPlan::default(); SEAT_COUNT];
        m.begin_round_economy(&plans).unwrap();
        m.seats[0].talents.push(114);
        m.seats[0].blood_damage_counter = 20;
        m.seats[3].talents.push(19);
        m.seats[3].blood_loss_counter = 17;
        let s = &mut m.seats[2];
        s.grid = vec![2, 0, 0];
        s.hand = vec![2];
        s.exp = 3;
        s.sword_forging_attack = 4;
        s.xian_mo.strategies = vec![yixian_env::xian_mo::XianMoSelection {
            id: 1, pendings: vec![29001], selected: 29001,
        }];
        s.xian_mo.next_breakthrough_reduction = 2;
        let before = view(m);
        assert_eq!(before["seats"][0]["talentTempDatas"]["114"], 20);
        assert_eq!(before["seats"][3]["talentTempDatas"]["19"], 17);
        assert_eq!(before["seats"][2]["talentTempDatas"]["92"], 4);
        assert!(before["seats"][1].get("talentTempDatas").is_none());
        assert_eq!(before["seats"][2]["handCap"], 16);
        assert_eq!(before["seats"][2]["expToNextBreakthrough"], 4);
        plans[2].upgrade = true;
        let req = json!({"plans": [plans], "deltaViews": true});
        let delta: Value = serde_json::from_str(&replace_wave(&mut batch, &req).unwrap()).unwrap();
        let rows = delta["seatDeltas"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["seat"], 2);
        assert_eq!(rows[0]["data"]["grid"], json!([10002, 0, 0]));
        assert_eq!(rows[0]["data"]["expToNextBreakthrough"], 3);
        assert_eq!(rows[0]["data"]["handCap"], 16);
    }

    #[test]
    fn policy_view_projects_exactly_the_fields_used_by_native_training() {
        fn subset(small: &Value, full: &Value) {
            match small {
                Value::Object(fields) => for (key, value) in fields { subset(value, &full[key]); },
                Value::Array(items) => {
                    assert_eq!(items.len(), full.as_array().unwrap().len());
                    for (a, b) in items.iter().zip(full.as_array().unwrap()) { subset(a, b); }
                }
                _ => assert_eq!(small, full),
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = fixed_tables(&root).unwrap();
        let mut batch = BatchEnv::reset(vec![MatchConfig {
            seed: 31, season_mechanism: 10, max_rounds: 36,
            roster: vec![ProfileId::new(2_000_004, 2).unwrap(); SEAT_COUNT],
        }]).unwrap();
        for m in &mut batch.matches { m.attach(&mut tables).unwrap(); m.ensure_windows(); }
        let mut req = json!({"policies":[{"greedy":true}], "assignment":[[0,0,0,0,0,0,0,0]], "collectGrads":true, "seed":42});
        for _ in 0..3 {
            let full = serde_json::to_value(match_view(&batch.matches[0])).unwrap();
            let lean = serde_json::to_value(policy_match_view(&batch.matches[0])).unwrap();
            subset(&lean, &full);
            assert!(lean["seats"][0].get("poolRemaining").is_none());
            assert!(full["seats"][0].get("poolRemaining").is_some());
            req["policyViews"] = json!(true);
            let response: Value = serde_json::from_str(&round_policies(Some(&mut batch), &req).unwrap()).unwrap();
            assert!(response["reports"].is_array() && response["grads"].is_array());
            subset(&response["views"][0], &serde_json::to_value(match_view(&batch.matches[0])).unwrap());
        }
    }

    #[test]
    fn replace_wave_deltas_reconstruct_the_full_views() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = fixed_tables(&root).unwrap();
        let mut batch = BatchEnv::reset(
            (31..33)
                .map(|seed| MatchConfig {
                    seed,
                    season_mechanism: 0,
                    max_rounds: 2,
                    roster: vec![ProfileId::new(2_000_004, 2).unwrap(); SEAT_COUNT],
                })
                .collect(),
        )
        .unwrap();
        for m in &mut batch.matches {
            m.attach(&mut tables).unwrap();
        }
        let mut plans = vec![vec![SeatPlan::default(); SEAT_COUNT]; 2];
        batch.begin_round_batch(&plans).unwrap();
        batch.matches[1].pools[7] = None;
        batch.matches[0].seats[4].talents = vec![6, 19];
        batch.matches[0].seats[4].blood_loss_counter = 12;
        let pre: Value = serde_json::from_str(
            &ViewRows::full(&batch)
                .unwrap()
                .response(Receipt::Reset {})
                .unwrap(),
        )
        .unwrap();
        for (m, s) in [(0, 4), (1, 2)] {
            plans[m][s]
                .replace_cards
                .push(batch.matches[m].seats[s].hand[0]);
        }
        plans[1][7].talent_rank = vec![42];
        let mut req = json!({"plans": plans, "deltaViews": false});
        let mut legacy = batch.clone();
        let full: Value = serde_json::from_str(&replace_wave(&mut legacy, &req).unwrap()).unwrap();
        assert!(full.get("seatDeltas").is_none());
        for (mi, m) in legacy.matches.iter().enumerate() {
            for (si, seat) in m.seats.iter().enumerate() {
                let mut expected = serde_json::to_value(seat).unwrap();
                expected["handCap"] = json!(12);
                expected["chanceCap"] = json!(if (mi, si) == (0, 4) { 31 } else { 25 });
                assert_eq!(expected["bloodLossCounter"], seat.blood_loss_counter);
                if (mi, si) == (0, 4) {
                    expected["talentTempDatas"] = json!({"19": 12});
                }
                expected["expToNextBreakthrough"] = json!(9 - seat.exp);
                if let Some(pool) = &m.pools[si] {
                    expected["poolRemaining"] = json!(pool.remaining_for_seat(2, Some(2)));
                }
                assert_eq!(full["views"][mi]["seats"][si], expected);
            }
        }
        for (m, s) in [(0, 4), (1, 2)] {
            assert_eq!(full["executedReplaces"][m][s], 1);
            assert_ne!(
                pre["views"][m]["seats"][s]["poolRemaining"],
                full["views"][m]["seats"][s]["poolRemaining"]
            );
        }
        req["deltaViews"] = json!(true);
        for explicit in [false, true] {
            if explicit {
                req["changedKeys"] = json!([[1, 7], [1, 2], [0, 4], [2, 0], [0, 8], [1, 7]]);
            }
            let delta: Value =
                serde_json::from_str(&replace_wave(&mut batch.clone(), &req).unwrap()).unwrap();
            assert_eq!(delta["ok"], true);
            assert!(delta.get("views").is_none());
            assert_eq!(delta["executedReplaces"], full["executedReplaces"]);
            let rows = delta["seatDeltas"].as_array().unwrap();
            let mut patched = pre["views"].clone();
            let mut keys = Vec::new();
            for row in rows {
                let m = row["matchIndex"].as_u64().unwrap() as usize;
                let s = row["seat"].as_u64().unwrap() as usize;
                keys.push([m, s]);
                patched[m]["seats"][s] = row["data"].clone();
            }
            let mut expected = vec![[0, 4], [1, 2]];
            if explicit {
                expected.push([1, 7]);
            }
            keys.sort_unstable();
            assert_eq!(keys, expected);
            assert_eq!(patched, full["views"]);
        }
    }

    #[test]
    fn finish_round_protocol_honors_capture_public_boards_flag() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = fixed_tables(&root).unwrap();
        let mut batch = BatchEnv::reset(vec![MatchConfig {
            seed: 901,
            season_mechanism: 0,
            max_rounds: 2,
            roster: vec![ProfileId::new(2_000_004, 2).unwrap(); SEAT_COUNT],
        }])
        .unwrap();
        batch.matches[0].attach(&mut tables).unwrap();
        let plans = vec![vec![SeatPlan::default(); SEAT_COUNT]];

        assert_eq!(capture_flags(&json!({"cmd": "finish_round"})), (false, false));
        assert_eq!(
            capture_flags(&json!({"cmd": "finish_round", "captureOwnBoard": true, "capturePublicBoards": true})),
            (true, true)
        );

        let mut off_batch = batch.clone();
        off_batch.begin_round_batch(&plans).unwrap();
        let (off_own, off_pub) = capture_flags(&json!({"cmd": "finish_round"}));
        let off_reports = off_batch
            .finish_round_batch_with_capture_options(&plans, off_own, off_pub)
            .unwrap();
        let off_wire = serde_json::to_string(&off_reports[0]).unwrap();
        assert!(!off_wire.contains("\"publicBoards\""));
        assert!(!off_wire.contains("\"ownBoard\""));

        batch.begin_round_batch(&plans).unwrap();
        let (on_own, on_pub) = capture_flags(&json!({
            "cmd": "finish_round",
            "captureOwnBoard": true,
            "capturePublicBoards": true
        }));
        let on_reports = batch
            .finish_round_batch_with_capture_options(&plans, on_own, on_pub)
            .unwrap();
        assert!(on_reports[0].own_board.is_some());
        assert_eq!(on_reports[0].public_boards.len(), SEAT_COUNT);
    }

    #[test]
    fn workspaces_fork_and_talent_only_delta_wave_protocol() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = fixed_tables(&root).unwrap();
        let mut main_batch = BatchEnv::reset(vec![MatchConfig {
            seed: 915,
            season_mechanism: 10,
            max_rounds: 6,
            roster: vec![ProfileId::new(2_000_004, 2).unwrap(); SEAT_COUNT],
        }])
        .unwrap();
        main_batch.matches[0].attach(&mut tables).unwrap();
        main_batch.matches[0].ensure_windows();

        let mut workspaces = std::collections::HashMap::new();
        workspaces.insert("main".to_string(), main_batch);
        assert_eq!(workspace_name(&json!({})), "main");
        assert_eq!(workspace_name(&json!({"workspace": "branch"})), "branch");

        let before_main = view(&workspaces["main"].matches[0]);
        let resp: Value = serde_json::from_str(
            &fork_workspace(
                &mut workspaces,
                &json!({
                    "cmd": "fork",
                    "src": "main",
                    "dst": "branch",
                    "seat": 0,
                    "sanitizePrivate": true,
                    "specs": [{"matchIndex": 0, "branchSeed": 112233}]
                }),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(resp["ok"], true);
        assert_eq!(resp["workspace"], "branch");
        assert_eq!(resp["count"], 1);
        assert_eq!(resp["views"].as_array().unwrap().len(), 1);

        let mut plans = vec![vec![SeatPlan::default(); SEAT_COUNT]];
        workspaces
            .get_mut("branch")
            .unwrap()
            .play_round_batch(&plans)
            .unwrap();
        assert_eq!(workspaces["main"].matches[0].round, 1);
        assert_eq!(workspaces["branch"].matches[0].round, 2);
        assert_eq!(view(&workspaces["main"].matches[0]), before_main);

        let self_fork: Value = serde_json::from_str(
            &fork_workspace(
                &mut workspaces,
                &json!({
                    "cmd": "fork",
                    "src": "branch",
                    "dst": "branch",
                    "seat": 0,
                    "returnViews": false,
                    "specs": [{"matchIndex": 0, "branchSeed": 445566}]
                }),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(self_fork["ok"], true);
        assert!(self_fork.get("views").is_none());
        assert!(fork_workspace(
            &mut workspaces,
            &json!({"cmd": "fork", "src": "missing", "dst": "b", "specs": []}),
        )
        .is_err());

        let mut p = SeatPlan::default();
        assert!(!p.wave_action());
        p.talent_choice = Some(1);
        assert!(p.wave_action());
        plans[0][0] = p;
        workspaces.get_mut("branch").unwrap().matches[0].phase = GamePhase::Arrange;
        workspaces.get_mut("branch").unwrap().matches[0].seats[0].talent_candidates =
            vec![12, 19, 24];
        let delta_raw = replace_wave(workspaces.get_mut("branch").unwrap(), &json!({"plans": plans, "deltaViews": true})).unwrap();
        let delta: Value = serde_json::from_str(&delta_raw).unwrap();
        assert_eq!(delta["seatDeltas"].as_array().unwrap().len(), 1);
        assert_eq!(delta["seatDeltas"][0]["seat"], 0);
        assert!(delta["seatDeltas"][0]["data"]["talents"]
            .as_array()
            .unwrap()
            .contains(&json!(19)));
    }
}
