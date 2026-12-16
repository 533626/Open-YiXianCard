//! Execute a witnessed sequence on a copy. A disagreement at any step leaves
//! the match (including its pools and pending windows) untouched.
use super::*;
use yixian_env::cards::fuse_game_valid;

#[derive(Deserialize)]
struct Stock {
    hand: Vec<i64>,
    grid: Vec<i64>,
    exp: i64,
}

impl Stock {
    fn matches(&self, seat: &SeatState) -> bool {
        self.grid == seat.grid && self.hand == seat.hand && self.exp == seat.exp
    }
}

#[derive(Deserialize)]
struct Gesture {
    action: GlobalAction,
    after: Stock,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    match_index: usize,
    seat: usize,
    round: u32,
    before: Stock,
    steps: Vec<Gesture>,
}

pub(super) fn run(batch: Option<&mut BatchEnv>, req: &serde_json::Value) -> Result<String, String> {
    let req = Request::deserialize(req).map_err(|e| e.to_string())?;
    let batch = batch.ok_or("arrange before reset")?;
    let game = batch
        .matches
        .get_mut(req.match_index)
        .ok_or("unknown match")?;
    let own = game.seats.get(req.seat).ok_or("unknown seat")?;
    if game.pending_pre_round_seats.len() != SEAT_COUNT
        || req.steps.is_empty()
        || game.round != req.round
        || !req.before.matches(own)
        || !own.talent_candidates.is_empty()
        || own.xian_mo.pending_card_pick.is_some()
    {
        return Err("arrange requires matching own stock and an open arrange window".into());
    }
    let mut trial = game.clone();
    let cards = trial.cards.clone().ok_or("arrange requires card table")?;
    let mut executed_steps = 0;
    let total = req.steps.len();
    for (i, gesture) in req.steps.into_iter().enumerate() {
        let own = &trial.seats[req.seat];
        let exp_before = own.exp;
        if gesture.after.matches(own) {
            return Err(format!("arrange step {i} has no effect"));
        }
        // 34001 can leave the board above its cap. CardPanel.MoveToHand
        // removes one card without running CheckDeckLimit. Only a witnessed
        // withdrawal may continue that repair, and the batch must finish legal.
        let withdrawing = i + 1 < total
            && matches!(gesture.action, GlobalAction::MoveToHand { grid_index }
                if own.grid.get(grid_index).is_some_and(|&id| cards.is_limited(id)));
        match gesture.action {
            GlobalAction::MoveToGrid {
                hand_index,
                grid_index,
            } => {
                let card = *own.hand.get(hand_index).ok_or("missing source card")?;
                let target = *own.grid.get(grid_index).ok_or("missing destination slot")?;
                if !yixian_env::policy::deployable(&cards, card) || card == target {
                    return Err(format!("illegal move at step {i}"));
                }
            }
            GlobalAction::SwapGrid { first, second } => {
                let source = *own.grid.get(first).ok_or("missing source slot")?;
                if own.grid.get(second) == Some(&source) && !fuse_game_valid(&cards, source) {
                    return Err(format!("unsupported grid fusion at step {i}"));
                }
            }
            GlobalAction::Feed { .. }
            | GlobalAction::FuseLinked { .. }
            | GlobalAction::Upgrade { .. }
            | GlobalAction::MoveToHand { .. } => {}
            _ => return Err(format!("unsupported arrange gesture at step {i}")),
        }
        trial
            .step(req.seat, gesture.action)
            .map_err(|e| format!("arrange step {i}: {e}"))?;
        let own = &trial.seats[req.seat];
        if !gesture.after.matches(own)
            || !withdrawing
                && own
                    .grid
                    .iter()
                    .filter(|&&c| c != 0 && cards.is_limited(c))
                    .count()
                    > trial.limited_deck_cap(req.seat)
        {
            return Err(format!(
                "arrange stock, slots, cultivation or deck limit mismatch at step {i}"
            ));
        }
        executed_steps += 1;
        if own.exp != exp_before {
            trial.ensure_windows_for(std::iter::once(req.seat));
            if !trial.seats[req.seat].talent_candidates.is_empty() {
                break;
            }
        }
    }
    *game = trial;
    ViewRows::full(batch)?.response(Receipt::Arrange { executed_steps })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn opened() -> BatchEnv {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut tables = fixed_tables(&root).unwrap();
        let mut batch = BatchEnv::reset(vec![MatchConfig {
            seed: 19670000,
            season_mechanism: 0,
            max_rounds: 40,
            roster: vec![ProfileId::new(4000005, 6).unwrap(); SEAT_COUNT],
        }])
        .unwrap();
        batch.matches[0].attach(&mut tables).unwrap();
        batch.matches[0]
            .begin_round_economy(&vec![SeatPlan::default(); SEAT_COUNT])
            .unwrap();
        batch
    }

    #[test]
    fn linked_fusion_pays_exact_hand_slots_in_both_directions() {
        for (a, b) in [(11010019, 11010020), (11010020, 11010019)] {
            let mut batch = opened();
            let m = &mut batch.matches[0];
            m.round = 15;
            m.phase = GamePhase::Arrange;
            let seat = &mut m.seats[0];
            seat.level = 5;
            seat.exp = 49;
            seat.talent_candidates.clear();
            seat.hand = vec![a, 221, b, a, b, b - 10000];
            seat.grid = vec![0; 8];
            let paid = vec![221, b, a, b + 10000, b - 10000];
            let req = json!({"seat":0,"matchIndex":0,"round":15,
                "before":{"hand":seat.hand,"grid":seat.grid,"exp":49},
                "steps":[{"action":{"kind":"fuseLinked","source":0,"target":4},
                          "after":{"hand":paid,"grid":seat.grid,"exp":50}}]});
            let original = m.clone();
            for target in [0, 1, 3, 5, 6] {
                assert!(original
                    .clone()
                    .step(0, GlobalAction::FuseLinked { source: 0, target })
                    .is_err());
            }
            let mut maxed = original.clone();
            maxed.seats[0].hand = vec![a + 10000, b + 10000];
            let linked = GlobalAction::FuseLinked {
                source: 0,
                target: 1,
            };
            assert!(maxed.step(0, linked).is_err());
            let mut bad = req.clone();
            bad["steps"][0]["action"]["target"] = json!(2);
            assert!(run(Some(&mut batch), &bad).is_err());
            assert_eq!(batch.matches[0], original);
            run(Some(&mut batch), &req).unwrap();
            assert_eq!(batch.matches[0].seats[0].hand, paid);
        }
    }

    #[test]
    fn transformed_overflow_requires_a_complete_repair() {
        let mut batch = opened();
        let m = &mut batch.matches[0];
        m.round = 13;
        m.phase = GamePhase::Arrange;
        let seat = &mut m.seats[0];
        seat.level = 5;
        seat.exp = 49;
        seat.talent_candidates.clear();
        seat.hand.clear();
        seat.grid = vec![10000050, 10010090, 10000044, 10000050, 10000036, 0, 0, 0];
        let mut req = json!({"seat":0,"matchIndex":0,"round":13,
            "before":{"hand":[],"grid":seat.grid,"exp":49},
            "steps":[{"action":{"kind":"moveToHand","grid_index":3},
                      "after":{"hand":[10000050],"grid":[10000050,10010090,10000044,0,10000036,0,0,0],"exp":49}}]});
        let original = m.clone();
        assert!(run(Some(&mut batch), &req).is_err());
        assert_eq!(batch.matches[0], original);
        req["steps"].as_array_mut().unwrap().push(json!({
            "action":{"kind":"moveToHand","grid_index":2},
            "after":{"hand":[10000050,10000044],"grid":[10000050,10010090,0,0,10000036,0,0,0],"exp":49}
        }));
        let mut bad = req.clone();
        bad["steps"].as_array_mut().unwrap().insert(0, json!({
            "action":{"kind":"moveToHand","grid_index":4},
            "after":{"hand":[10000036],"grid":[10000050,10010090,10000044,10000050,0,0,0,0],"exp":49}
        }));
        assert!(run(Some(&mut batch), &bad).unwrap_err().ends_with("step 0"));
        assert_eq!(batch.matches[0], original);
        run(Some(&mut batch), &req).unwrap();
        assert_eq!(batch.matches[0].seats[0].hand, [10000050, 10000044]);
    }

}
