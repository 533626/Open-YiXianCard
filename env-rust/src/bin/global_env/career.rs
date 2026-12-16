use super::view;
use serde_json::{json, Value};
use yixian_env::global_env::{stream_seed, BatchEnv, GamePhase, GlobalAction, SEAT_COUNT};

pub fn run(batch: Option<&mut BatchEnv>, req: &Value) -> Result<Value, String> {
    let batch = batch.ok_or("request before reset")?;
    if req["cmd"] == "continuation_seeds" {
        let seeds: Vec<u64> =
            serde_json::from_value(req["seeds"].clone()).map_err(|e| e.to_string())?;
        if seeds.len() != batch.matches.len() || batch.matches.iter().any(|m| m.round != 3) {
            return Err("continuations require one seed per round-three opening".into());
        }
        for (m, seed) in batch.matches.iter_mut().zip(seeds) {
            m.config.seed = seed;
            for (seat, pool) in m.pools.iter_mut().enumerate() {
                if let Some(pool) = pool {
                    pool.reseed(stream_seed(seed, seat, m.round, "draw"));
                }
            }
        }
    } else {
        let choices: Vec<[Option<i64>; SEAT_COUNT]> =
            serde_json::from_value(req["choices"].clone()).map_err(|e| e.to_string())?;
        if choices.len() != batch.matches.len() {
            return Err("expected one choice row per match".into());
        }
        for (m, row) in batch.matches.iter().zip(&choices) {
            for (seat, choice) in row.iter().enumerate() {
                if let Some(id) = choice {
                    let s = &m.seats[seat];
                    if !(1..=7).contains(id)
                        || m.round < 2
                        || m.phase == GamePhase::MatchEnd
                        || s.eliminated
                        || s.career_id.is_some()
                        || m.pools[seat].is_none()
                    {
                        return Err(format!("invalid career window for seat {seat}"));
                    }
                }
            }
        }
        for (m, row) in batch.matches.iter_mut().zip(choices) {
            let saved = m.phase;
            m.phase = GamePhase::Arrange;
            for (seat, choice) in row.into_iter().enumerate() {
                if let Some(career_id) = choice {
                    m.step(seat, GlobalAction::SelectCareer { career_id })
                        .map_err(|e| e.to_string())?;
                }
            }
            m.phase = saved;
        }
    }
    Ok(json!({"ok": true, "views": batch.matches.iter().map(view).collect::<Vec<_>>()}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use yixian_env::global_env::{MatchConfig, ProfileId, SeatPlan};

    #[test]
    fn career_grant_is_atomic_and_visible_before_any_economy() {
        let config = MatchConfig {
            seed: 431,
            roster: vec![ProfileId::new(2_000_006, 0).unwrap(); SEAT_COUNT],
            season_mechanism: 10,
            max_rounds: 5,
        };
        let mut env = BatchEnv::reset(vec![config]).unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = crate::fixed_tables(&root).unwrap();
        env.matches[0].attach(&mut tables).unwrap();
        let plans = vec![vec![SeatPlan::default(); SEAT_COUNT]];
        let choice =
            json!({"cmd":"choose_careers","choices":[[5,null,null,null,null,null,null,null]]});
        assert!(run(Some(&mut env), &choice).is_err());
        env.play_round_batch(&plans).unwrap();
        let before = view(&env.matches[0]);
        let bad = json!({"cmd":"choose_careers","choices":[[5,null,null,null,null,null,null,9]]});
        assert!(run(Some(&mut env), &bad).is_err());
        assert_eq!(view(&env.matches[0]), before);
        let after = run(Some(&mut env), &choice).unwrap();
        let seat = &after["views"][0]["seats"][0];
        assert_eq!(after["views"][0]["round"], 2);
        assert_eq!(seat["careerId"], 5);
        assert_eq!(
            seat["hand"].as_array().unwrap().len(),
            before["seats"][0]["hand"].as_array().unwrap().len() + 1
        );
        assert!(run(Some(&mut env), &choice).is_err());
    }
}
