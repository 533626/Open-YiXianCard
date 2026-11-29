//! Decode the standalone Mono observer's single-case receipt.
use super::{checkpoint_from_record, terminal_from_record, OriginalOracleObservation};
use crate::oracle::full_state::ORIGINAL_ORACLE_FULL_STATE_CHECKPOINT_BOUNDARY;
use serde_json::Value;

pub const PRODUCER: &str = "original-headless-mono-v1";

pub fn observation(
    receipt: &Value,
    case: &str,
    fixture_sha256: &str,
    build: &str,
    witness: &Value,
) -> Result<OriginalOracleObservation, String> {
    if receipt["producer"] != PRODUCER
        || receipt["caseId"] != case
        || receipt["fixtureSha256"] != fixture_sha256
        || receipt["steamBuild"] != build
        || !witness.is_object()
        || receipt["calibration"] != *witness
        || receipt["hotUpdate"]["sha256"] != witness["hotUpdateSha256"]
    {
        return Err("headless receipt identity or build calibration differs".into());
    }
    for hash in [
        &receipt["inputSha256"],
        &receipt["runtimeFingerprint"],
        &receipt["observedAssemblySha256"],
        &witness["hotUpdateSha256"],
    ] {
        if !hash
            .as_str()
            .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err("missing headless capture fingerprint".into());
        }
    }
    let rows = receipt["checkpoints"]
        .as_array()
        .ok_or("missing headless checkpoints")?;
    let mut checkpoints = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        if row["kind"] != "cardCompleted"
            || row["checkpointBoundary"] != ORIGINAL_ORACLE_FULL_STATE_CHECKPOINT_BOUNDARY
        {
            return Err(format!("unexpected headless checkpoint at {index}"));
        }
        require_state(&row["src"])?;
        require_state(&row["dst"])?;
        let mut record = row.clone();
        record["seq"] = Value::from(index + 1);
        checkpoints.push(checkpoint_from_record(&record)?);
    }
    if receipt["terminal"]["kind"] != "originalOracleCaseCompleted"
        || !receipt["terminal"]["state"].is_object()
    {
        return Err("missing headless terminal state".into());
    }
    require_state(&receipt["terminal"]["state"]["left"])?;
    require_state(&receipt["terminal"]["state"]["right"])?;
    Ok(OriginalOracleObservation {
        case_id: case.into(),
        input_sha256: receipt["inputSha256"].as_str().unwrap().into(),
        checkpoints,
        terminal: Some(terminal_from_record(&receipt["terminal"])?),
        error: None,
        timeout: false,
    })
}

fn require_state(state: &Value) -> Result<(), String> {
    if [
        "hp",
        "maxHp",
        "def",
        "anima",
        "actionAgainPerRound",
        "activeSlotCount",
    ]
    .iter()
    .any(|key| !state[key].is_i64())
        || !state["buffs"].is_object()
        || !state["activeDeck"].is_array()
        || !state["cardQueue"].is_array()
    {
        return Err("incomplete headless character state".into());
    }
    Ok(())
}
