use serde_json::json;
use yixian_engine::replay::{run_replay_diagnostic_prefix, BattleError};
use yixian_engine::{load_fixture_file, EngineError, Result};

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [fixture] = args.as_slice() else {
        return Err(EngineError::InvalidFixture(
            "usage: replay_diagnostic_prefix <strict-fixture.json>".into(),
        ));
    };
    let run = run_replay_diagnostic_prefix(&load_fixture_file(fixture)?)?;
    let failure = if let Some(BattleError::MissingDecision { reason, turn }) = run.missing_decision
    {
        Some(json!({"kind":"missingDecision", "reason":reason, "turn":turn}))
    } else {
        None
    };
    let checkpoints: Vec<_> = run
        .checkpoints
        .into_iter()
        .map(|row| {
            json!({
                "turn": row.event.turn,
                "actor": row.event.actor,
                "cardId": row.event.card_id,
                "p1": {
                    "hp": row.event.p1.hp, "maxHp": row.event.p1.max_hp,
                    "def": row.event.p1.defense, "anima": row.event.p1.anima,
                    "machineBuffs": row.p1_state.machine_buffs,
                },
                "p2": {
                    "hp": row.event.p2.hp, "maxHp": row.event.p2.max_hp,
                    "def": row.event.p2.defense, "anima": row.event.p2.anima,
                    "machineBuffs": row.p2_state.machine_buffs,
                },
            })
        })
        .collect();
    println!(
        "{}",
        json!({"diagnosticOnly":true, "admissionPass":false, "failure":failure, "checkpoints":checkpoints})
    );
    if failure.is_some() {
        std::process::exit(2);
    }
    Ok(())
}
