    use super::*;

    const TRACE: &str = r#"{"type": "GameStatus", "round": 1, "realm": "练气", "life": 100, "exp": 0, "hand": [1, 2], "next_opp": "ai1-lv1"}
{"type": "BattleResult", "result": {"round": 1, "winnerId": "ai1-lv1", "firstPlayerId": "ai1-lv1", "hpDelta": 18446744073709551610, "lifeDamage": 18446744073709551613, "huiHeCount": 14}}
{"type": "GameStatus", "round": 2, "realm": "练气", "life": 97, "exp": 2, "hand": [3], "next_opp": "ai2-lv1"}
{"type": "BattleResult", "result": {"round": 2, "winnerId": "ai2-lv1", "firstPlayerId": "me", "hpDelta": 50, "lifeDamage": 18446744073709551516, "huiHeCount": 9}}
{"type": "GameStatus", "round": 2, "realm": "练气", "life": -3, "exp": 2, "hand": [], "next_opp": "ai2-lv1"}"#;

    #[test]
    fn restores_wrapped_signed_values() {
        let report = restore_trace(TRACE).unwrap();
        assert_eq!(report.battles[0].hp_delta, -6);
        assert_eq!(report.battles[0].life_damage, -3);
        assert_eq!(report.final_life, -3);
        assert!(report.eliminated);
    }

    #[test]
    fn restores_ignores_opponent_tracks_record() {
        let with_opp = format!(
            "{TRACE}\n{{\"type\": \"OpponentTracks\", \"tracks\": {{\"ai1\": {{\"life\": 90, \"boards\": {{\"1\": [1]}}, \"lives\": {{\"1\": 100, \"2\": 90}}}}}}}}"
        );
        let report = restore_trace(&with_opp).unwrap();
        assert_eq!(report.final_life, -3);
        assert!(report.eliminated);
    }

    #[test]
    fn first_divergence_stops_restoration() {
        let bad = TRACE.replace("\"life\": 97", "\"life\": 96");
        let err = restore_trace(&bad).unwrap_err();
        assert_eq!(err.field, "life");
    }

    /// Minimal skip -> suanNi echo + replacement -> pendings[0] default.
    const TRACE_SUANNI: &str = r#"{"type": "GameStatus", "round": 1, "life": 100, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {"strategies": [{"id": 1, "pendings": [20022, 20025, 20026, 25], "selected": 0}], "counters": {}, "tempDatas": {}, "npcDisplayDatas": [{"id": 20, "round": 1}, {"id": 7, "round": 6}, {"id": 5, "round": 11}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "XianMoSelect", "round": 1, "candidates": [20022, 20025, 20026, 25], "picked": 25, "skip": true}
{"type": "XianMoSuanNi", "round": 1, "suanNi": {"id": 1, "pendings": [20022, 20025, 20026, 25], "selected": 25}}
{"type": "GameStatus", "round": 1, "life": 100, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {"strategies": [{"id": 1, "pendings": [25002, 25013, 25014], "selected": 0}], "counters": {}, "tempDatas": {}, "npcDisplayDatas": [{"id": 25, "round": 1}, {"id": 7, "round": 6}, {"id": 5, "round": 11}], "suanNiSelectionData": {"id": 1, "pendings": [20022, 20025, 20026, 25], "selected": 25}, "tempArrDatas": {}}}
{"type": "GameStatus", "round": 2, "life": 100, "exp": 2, "hand": [], "next_opp": "ai2", "xianMo": {"strategies": [{"id": 1, "pendings": [25002, 25013, 25014], "selected": 25002}], "counters": {"25002": 0}, "tempDatas": {"25002": 0}, "npcDisplayDatas": [{"id": 25, "round": 1}, {"id": 7, "round": 6}, {"id": 5, "round": 11}], "suanNiSelectionData": {"id": 1, "pendings": [20022, 20025, 20026, 25], "selected": 25}, "tempArrDatas": {}}}
{"type": "BattleResult", "result": {"round": 2, "winnerId": "ai2", "firstPlayerId": "me", "hpDelta": -50, "lifeDamage": -100, "huiHeCount": 9}}
{"type": "GameStatus", "round": 2, "life": 0, "exp": 2, "hand": [], "next_opp": "ai2", "xianMo": {}}"#;

    #[test]
    fn restores_suan_ni_skip_and_default() {
        let report = restore_trace(TRACE_SUANNI).unwrap();
        assert_eq!(report.xianmo_selects.len(), 1);
        assert_eq!(
            report.xianmo_suan_ni,
            Some(RestoredSuanNi {
                round: 1,
                pendings: vec![20022, 20025, 20026, 25],
                selected: 25
            })
        );
        assert_eq!(report.xianmo_schedule, vec![(20, 1), (7, 6), (5, 11)]);
        assert!(report.eliminated);
    }

    #[test]
    fn suan_ni_non_default_choice_diverges() {
        let bad = TRACE_SUANNI.replace("\"selected\": 25002", "\"selected\": 25013");
        let err = restore_trace(&bad).unwrap_err();
        assert_eq!(err.field, "xianmoSuanNiDefault");
    }

    #[test]
    fn suan_ni_explicit_pick_before_echo_requires_matching_offer_and_ack() {
        let event = r#"{"type":"XianMoSelect","round":1,"candidates":[25002,25013,25014],"picked":25013,"skip":false}"#;
        let trace = TRACE_SUANNI.replace(r#"{"type": "XianMoSuanNi""#,
            &format!("{event}\n{}", r#"{"type": "XianMoSuanNi""#));
        assert_eq!(restore_trace(&trace).unwrap_err().field, "xianmoSuanNiChoice");
        let trace = trace.replace(r#""selected": 25002"#, r#""selected": 25013"#)
            .replace(r#""25002": 0"#, r#""25013": 0"#);
        assert_eq!(restore_trace(&trace).unwrap().xianmo_selects.len(), 2);
        let bad = trace.replace("[25002,25013,25014]", "[25014,25013,25002]");
        assert_eq!(restore_trace(&bad).unwrap_err().field, "xianmoSuanNiChoice");
    }

    /// 18004 use (-5 first-use cost) with exact counter ack.
    const TRACE_USE_COST: &str = r#"{"type": "GameStatus", "round": 1, "life": 100, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {"strategies": [{"id": 1, "pendings": [18004, 18001, 18002, 24], "selected": 0}], "counters": {}, "tempDatas": {}, "npcDisplayDatas": [{"id": 18, "round": 1}, {"id": 7, "round": 6}, {"id": 5, "round": 11}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "XianMoSelect", "round": 1, "candidates": [18004, 18001, 18002, 24], "picked": 18004, "skip": false}
{"type": "GameStatus", "round": 1, "life": 100, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {"strategies": [{"id": 1, "pendings": [18004, 18001, 18002, 24], "selected": 18004}], "counters": {"18004": 0}, "tempDatas": {"18004": 0}, "npcDisplayDatas": [{"id": 18, "round": 1}, {"id": 7, "round": 6}, {"id": 5, "round": 11}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "XianMoUse", "round": 1, "strategy": 18004, "counters": {"18004": 0}, "tempDatas": {"18004": 0}}
{"type": "GameStatus", "round": 1, "life": 95, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {"strategies": [{"id": 1, "pendings": [18004, 18001, 18002, 24], "selected": 18004}], "counters": {"18004": 1}, "tempDatas": {"18004": 0}, "npcDisplayDatas": [{"id": 18, "round": 1}, {"id": 7, "round": 6}, {"id": 5, "round": 11}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "BattleResult", "result": {"round": 1, "winnerId": "ai1", "firstPlayerId": "me", "hpDelta": -50, "lifeDamage": -95, "huiHeCount": 9}}
{"type": "GameStatus", "round": 1, "life": 0, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {}}"#;

    const TRACE_USE_GRANT: &str = r#"{"type": "GameStatus", "round": 1, "life": 100, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {"strategies": [{"id": 1, "pendings": [2001, 2002, 2003, 24], "selected": 0}], "counters": {}, "tempDatas": {}, "npcDisplayDatas": [{"id": 2, "round": 1}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "XianMoSelect", "round": 1, "candidates": [2001, 2002, 2003, 24], "picked": 2001, "skip": false}
{"type": "GameStatus", "round": 1, "life": 100, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {"strategies": [{"id": 1, "pendings": [2001, 2002, 2003, 24], "selected": 2001}], "counters": {"2001": 0}, "tempDatas": {"2001": 0}, "npcDisplayDatas": [{"id": 2, "round": 1}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "XianMoUse", "round": 1, "strategy": 2001, "counters": {"2001": 0}, "tempDatas": {"2001": 0}}
{"type": "GameStatus", "round": 1, "life": 109, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {"strategies": [{"id": 1, "pendings": [2001, 2002, 2003, 24], "selected": 2001}], "counters": {"2001": 1}, "tempDatas": {"2001": 0}, "npcDisplayDatas": [{"id": 2, "round": 1}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "BattleResult", "result": {"round": 1, "winnerId": "ai1", "firstPlayerId": "me", "hpDelta": -50, "lifeDamage": -109, "huiHeCount": 9}}
{"type": "GameStatus", "round": 1, "life": 0, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {}}"#;

    fn test_tables() -> (crate::xian_mo::XianMoTables, crate::talents::TalentTable) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let xianmo_dir = crate::tables::fixed_config_dir();
        let xianmo = crate::xian_mo::XianMoTables::load(xianmo_dir)
            .unwrap_or_else(|err| panic!("{}: {err}", xianmo_dir.display()));
        let talents = crate::talents::TalentTable::load(
            &root.join("shared/data/talent-archive.json"),
        )
        .unwrap();
        (xianmo, talents)
    }

    #[test]
    fn restores_use_cost_exactly_with_tables() {
        let (xianmo, talents) = test_tables();
        let report = restore_trace_with_tables(TRACE_USE_COST, &xianmo, &talents).unwrap();
        assert_eq!(report.xianmo_uses.len(), 1);
        assert_eq!(report.xianmo_final_counters.get("18004"), Some(&1));
        let bad = TRACE_USE_COST.replace("\"life\": 95", "\"life\": 94");
        let err = restore_trace_with_tables(&bad, &xianmo, &talents).unwrap_err();
        assert_eq!(err.field, "life");
    }

    /// Talent life cost with floor-at-1: 10059 (-6) picked at life 5 lands
    /// 5->1 (strategy_2000004_5_1794671963 ev55), not -6 raw.
    const TRACE_TALENT_COST_FLOOR: &str = r#"{"type": "GameStatus", "round": 1, "life": 5, "exp": 0, "hand": [], "next_opp": "ai1"}
{"type": "PendingTalent", "candidates": [50, 10005, 10071, 10059], "picked": 10059}
{"type": "GameStatus", "round": 1, "life": 1, "exp": 0, "hand": [], "next_opp": "ai1"}
{"type": "BattleResult", "result": {"round": 1, "winnerId": "ai1", "firstPlayerId": "me", "hpDelta": 10, "lifeDamage": 1, "huiHeCount": 9}}
{"type": "GameStatus", "round": 1, "life": 0, "exp": 0, "hand": [], "next_opp": "ai1"}"#;

    #[test]
    fn restores_talent_cost_floor_at_1_with_tables() {
        let (xianmo, talents) = test_tables();
        let report = restore_trace_with_tables(TRACE_TALENT_COST_FLOOR, &xianmo, &talents).unwrap();
        assert_eq!(report.talent_picks, vec![10059]);
        assert!(report.eliminated);
        let bad = TRACE_TALENT_COST_FLOOR.replace(
            "{\"type\": \"GameStatus\", \"round\": 1, \"life\": 1,",
            "{\"type\": \"GameStatus\", \"round\": 1, \"life\": 2,",
        );
        let err = restore_trace_with_tables(&bad, &xianmo, &talents).unwrap_err();
        assert_eq!(err.field, "life");
    }

    /// Floor no-op at pick time: 30059 (-10, floor 1) picked at life 1
    /// stays 1, consumed as 0 at the delta-0 step (R7 Y1-p1-zhang R12);
    /// without the drain it leaks into post-battle double-count.
    const TRACE_TALENT_FLOOR_NOOP: &str = r#"{"type": "GameStatus", "round": 1, "life": 1, "exp": 0, "hand": [], "next_opp": "ai1"}
{"type": "PendingTalent", "candidates": [17, 30059], "picked": 30059}
{"type": "GameStatus", "round": 1, "life": 1, "exp": 0, "hand": [], "next_opp": "ai1"}
{"type": "BattleResult", "result": {"round": 1, "winnerId": "ai1", "firstPlayerId": "me", "hpDelta": 10, "lifeDamage": 18, "huiHeCount": 9}}
{"type": "GameStatus", "round": 1, "life": -17, "exp": 0, "hand": [], "next_opp": "ai1"}"#;

    #[test]
    fn restores_talent_floor_noop_consumed_at_pick() {
        let (xianmo, talents) = test_tables();
        let report =
            restore_trace_with_tables(TRACE_TALENT_FLOOR_NOOP, &xianmo, &talents).unwrap();
        assert_eq!(report.talent_picks, vec![30059]);
        assert!(report.eliminated);
        let bad = TRACE_TALENT_FLOOR_NOOP.replacen(
            "{\"type\": \"GameStatus\", \"round\": 1, \"life\": 1, \"exp\": 0, \"hand\": [], \"next_opp\": \"ai1\"}\n{\"type\": \"BattleResult\"",
            "{\"type\": \"GameStatus\", \"round\": 1, \"life\": 0, \"exp\": 0, \"hand\": [], \"next_opp\": \"ai1\"}\n{\"type\": \"BattleResult\"",
            1,
        );
        let err = restore_trace_with_tables(&bad, &xianmo, &talents).unwrap_err();
        assert_eq!(err.field, "life");
    }

    #[test]
    fn restores_use_grant_2001_with_tables() {
        let (xianmo, talents) = test_tables();
        let report = restore_trace_with_tables(TRACE_USE_GRANT, &xianmo, &talents).unwrap();
        assert_eq!(report.xianmo_uses.len(), 1);
        let bad = TRACE_USE_GRANT.replace("\"life\": 109", "\"life\": 108");
        let err = restore_trace_with_tables(&bad, &xianmo, &talents).unwrap_err();
        assert_eq!(err.field, "life");
    }

    /// Unused ActiveCoolDown 11003 (npc 11) selected at R3 materializes
    /// counters 0 at R4 and holds 0 without ever being used
    /// (strategy_2000004_2_1795314162). A 0 key already at the select
    /// round, or a non-zero key without use, still diverges.
    const TRACE_UNUSED_COOLDOWN: &str = r#"{"type": "GameStatus", "round": 3, "life": 100, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {"strategies": [{"id": 3, "pendings": [11001, 11004, 11003, 24], "selected": 0}], "counters": {}, "tempDatas": {}, "npcDisplayDatas": [{"id": 11, "round": 3}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "XianMoSelect", "round": 3, "candidates": [11001, 11004, 11003, 24], "picked": 11003, "skip": false}
{"type": "GameStatus", "round": 3, "life": 100, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {"strategies": [{"id": 3, "pendings": [11001, 11004, 11003, 24], "selected": 11003}], "counters": {}, "tempDatas": {"11003": 0}, "npcDisplayDatas": [{"id": 11, "round": 3}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "BattleResult", "result": {"round": 3, "winnerId": "me", "firstPlayerId": "me", "hpDelta": 0, "lifeDamage": 0, "huiHeCount": 9}}
{"type": "GameStatus", "round": 4, "life": 100, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {"strategies": [{"id": 3, "pendings": [11001, 11004, 11003, 24], "selected": 11003}], "counters": {"11003": 0}, "tempDatas": {"11003": 0}, "npcDisplayDatas": [{"id": 11, "round": 3}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "BattleResult", "result": {"round": 4, "winnerId": "ai1", "firstPlayerId": "ai1", "hpDelta": -50, "lifeDamage": 100, "huiHeCount": 9}}
{"type": "GameStatus", "round": 4, "life": 0, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {}}"#;

    #[test]
    fn restores_unused_active_cooldown_zero_at_select_plus_one() {
        let (xianmo, talents) = test_tables();
        let report =
            restore_trace_with_tables(TRACE_UNUSED_COOLDOWN, &xianmo, &talents).unwrap();
        assert_eq!(report.xianmo_selects.len(), 1);
        assert!(report.xianmo_uses.is_empty());
        assert_eq!(report.xianmo_final_counters.get("11003"), Some(&0));
        assert!(report.eliminated);
        let early = TRACE_UNUSED_COOLDOWN.replace(
            r#""selected": 11003}], "counters": {}, "tempDatas": {"11003": 0}, "npcDisplayDatas": [{"id": 11, "round": 3}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "BattleResult", "result": {"round": 3,"#,
            r#""selected": 11003}], "counters": {"11003": 0}, "tempDatas": {"11003": 0}, "npcDisplayDatas": [{"id": 11, "round": 3}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "BattleResult", "result": {"round": 3,"#,
        );
        assert_ne!(early, TRACE_UNUSED_COOLDOWN);
        let err = restore_trace_with_tables(&early, &xianmo, &talents).unwrap_err();
        assert_eq!(err.field, "xianmoCounter");
        let nonzero = TRACE_UNUSED_COOLDOWN.replace(
            r#""counters": {"11003": 0}, "tempDatas": {"11003": 0}, "npcDisplayDatas": [{"id": 11, "round": 3}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "BattleResult", "result": {"round": 4,"#,
            r#""counters": {"11003": 5}, "tempDatas": {"11003": 0}, "npcDisplayDatas": [{"id": 11, "round": 3}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "BattleResult", "result": {"round": 4,"#,
        );
        assert_ne!(nonzero, TRACE_UNUSED_COOLDOWN);
        let err = restore_trace_with_tables(&nonzero, &xianmo, &talents).unwrap_err();
        assert_eq!(err.field, "xianmoCounter");
    }

    /// 19004 trigger gap: recorded, never asserted.
    const TRACE_TRIGGER: &str = r#"{"type": "GameStatus", "round": 3, "life": 96, "exp": 9, "hand": [], "next_opp": "ai2", "xianMo": {"strategies": [{"id": 3, "pendings": [19004, 19003, 19001, 24], "selected": 0}], "counters": {}, "tempDatas": {}, "npcDisplayDatas": [{"id": 19, "round": 3}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "XianMoSelect", "round": 3, "candidates": [19004, 19003, 19001, 24], "picked": 19004, "skip": false}
{"type": "GameStatus", "round": 3, "life": 96, "exp": 9, "hand": [], "next_opp": "ai2", "xianMo": {"strategies": [{"id": 3, "pendings": [19004, 19003, 19001, 24], "selected": 19004}], "counters": {}, "tempDatas": {"19004": 0}, "npcDisplayDatas": [{"id": 19, "round": 3}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "BattleResult", "result": {"round": 3, "winnerId": "me", "firstPlayerId": "me", "hpDelta": 12, "lifeDamage": -6, "huiHeCount": 22}}
{"type": "GameStatus", "round": 4, "life": 102, "exp": 8, "hand": [], "next_opp": "ai1", "xianMo": {"strategies": [{"id": 3, "pendings": [19004, 19003, 19001, 24], "selected": 19004}], "counters": {"19004": 0}, "tempDatas": {"19004": 0}, "npcDisplayDatas": [{"id": 19, "round": 3}], "suanNiSelectionData": {}, "tempArrDatas": {}}}
{"type": "BattleResult", "result": {"round": 4, "winnerId": "ai1", "firstPlayerId": "me", "hpDelta": -50, "lifeDamage": -102, "huiHeCount": 9}}
{"type": "GameStatus", "round": 4, "life": 0, "exp": 8, "hand": [], "next_opp": "ai1", "xianMo": {}}"#;

    #[test]
    fn restores_trigger_gap_as_recorded_not_asserted() {
        let (xianmo, talents) = test_tables();
        let report = restore_trace_with_tables(TRACE_TRIGGER, &xianmo, &talents).unwrap();
        assert_eq!(report.xianmo_trigger_gaps, vec![(3, 6)]);
    }

    fn pub_seat(seat: i64, life: i64, triggers: &str) -> String {
        let is_self = seat == 0;
        format!(
            r#"{{"seat": {seat}, "isSelf": {is_self}, "life": {life}, "hasLastRound": true, "xianMoTriggerIds": [{triggers}]}}"#
        )
    }
    fn pub_json(round: u32, roster: bool, seats: &[String]) -> String {
        format!(
            r#", "xianMoTriggerPublic": {{"round": {round}, "rosterComplete": {roster}, "seatCount": 8, "seats": [{}]}}"#,
            seats.join(",")
        )
    }
    fn pub_seats(lives: &[i64], triggers: &[&str]) -> Vec<String> {
        (0usize..8)
            .map(|seat| pub_seat(seat as i64, lives[seat], triggers[seat]))
            .collect()
    }
    fn trace_19001_exact(
        prior: Option<&str>,
        next: Option<&str>,
        next_life: i64,
        with_talent: bool,
    ) -> String {
        let prior = prior.unwrap_or("");
        let next = next.unwrap_or("");
        let talent = if with_talent {
            r#"{"type": "PendingTalent", "candidates": [1, 8], "picked": 8}
"#
        } else {
            ""
        };
        format!(
            r#"{{"type": "GameStatus", "round": 3, "life": 96, "exp": 9, "hand": [], "next_opp": "ai2", "xianMo": {{"strategies": [{{"id": 3, "pendings": [19001, 19003, 19004, 24], "selected": 0}}], "counters": {{}}, "tempDatas": {{}}, "npcDisplayDatas": [{{"id": 19, "round": 3}}], "suanNiSelectionData": {{}}, "tempArrDatas": {{}}}}{prior}}}
{{"type": "XianMoSelect", "round": 3, "candidates": [19001, 19003, 19004, 24], "picked": 19001, "skip": false}}
{{"type": "GameStatus", "round": 3, "life": 96, "exp": 9, "hand": [], "next_opp": "ai2", "xianMo": {{"strategies": [{{"id": 3, "pendings": [19001, 19003, 19004, 24], "selected": 19001}}], "counters": {{}}, "tempDatas": {{"19001": 0}}, "npcDisplayDatas": [{{"id": 19, "round": 3}}], "suanNiSelectionData": {{}}, "tempArrDatas": {{}}}}}}
{talent}{{"type": "BattleResult", "result": {{"round": 3, "winnerId": "me", "firstPlayerId": "me", "hpDelta": 12, "lifeDamage": -6, "huiHeCount": 22}}}}
{{"type": "GameStatus", "round": 4, "life": {next_life}, "exp": 8, "hand": [], "next_opp": "ai1", "xianMo": {{"strategies": [{{"id": 3, "pendings": [19001, 19003, 19004, 24], "selected": 19001}}], "counters": {{"19001": 0}}, "tempDatas": {{"19001": 0}}, "npcDisplayDatas": [{{"id": 19, "round": 3}}], "suanNiSelectionData": {{}}, "tempArrDatas": {{}}}}{next}}}
{{"type": "BattleResult", "result": {{"round": 4, "winnerId": "ai1", "firstPlayerId": "me", "hpDelta": -50, "lifeDamage": -{next_life}, "huiHeCount": 9}}}}
{{"type": "GameStatus", "round": 4, "life": 0, "exp": 8, "hand": [], "next_opp": "ai1", "xianMo": {{}}}}"#
        )
    }
    fn prior_empty_pub() -> String {
        pub_json(3, true, &pub_seats(&[96, 80, 80, 80, 80, 80, 80, 80], &["", "", "", "", "", "", "", ""]))
    }
    fn next_3x_pub() -> String {
        pub_json(4, true, &pub_seats(&[102, 80, 80, 80, 80, 80, 80, 80], &["19001", "19001", "19001", "19002", "19003", "19002", "19003", "19003"]))
    }

    #[test]
    fn restores_19001_exact_from_trigger_public() {
        let (xianmo, talents) = test_tables();
        let trace = trace_19001_exact(
            Some(&prior_empty_pub()),
            Some(&next_3x_pub()),
            102,
            false,
        );
        let report = restore_trace_with_tables(&trace, &xianmo, &talents).unwrap();
        assert!(report.xianmo_trigger_gaps.is_empty());
        let mut rev = pub_seats(&[102, 80, 80, 80, 80, 80, 80, 80], &["19001", "19001", "19001", "19002", "19003", "19002", "19003", "19003"]);
        rev.reverse();
        let next_rev = pub_json(4, true, &rev);
        let report = restore_trace_with_tables(
            &trace_19001_exact(Some(&prior_empty_pub()), Some(&next_rev), 102, false),
            &xianmo,
            &talents,
        )
        .unwrap();
        assert!(report.xianmo_trigger_gaps.is_empty());
        let err = restore_trace_with_tables(
            &trace_19001_exact(Some(&prior_empty_pub()), Some(&next_3x_pub()), 103, false),
            &xianmo,
            &talents,
        )
        .unwrap_err();
        assert_eq!(err.field, "life");
        let report = restore_trace_with_tables(
            &trace_19001_exact(Some(&prior_empty_pub()), Some(&next_3x_pub()), 116, true),
            &xianmo,
            &talents,
        )
        .unwrap();
        assert!(report.xianmo_trigger_gaps.is_empty());
    }

    #[test]
    fn preserves_gap_when_trigger_public_incomplete() {
        let (xianmo, talents) = test_tables();
        let report = restore_trace_with_tables(
            &trace_19001_exact(None, Some(&next_3x_pub()), 102, false),
            &xianmo,
            &talents,
        )
        .unwrap();
        assert_eq!(report.xianmo_trigger_gaps, vec![(3, 6)]);
        let bad = pub_json(4, false, &pub_seats(&[102, 80, 80, 80, 80, 80, 80, 80], &["19001", "19001", "19001", "19002", "19003", "19002", "19003", "19003"]));
        let report = restore_trace_with_tables(
            &trace_19001_exact(Some(&prior_empty_pub()), Some(&bad), 102, false),
            &xianmo,
            &talents,
        )
        .unwrap();
        assert_eq!(report.xianmo_trigger_gaps, vec![(3, 6)]);
        let mismatch = pub_json(4, true, &[
            pub_seat(0, 102, "19001"),
            pub_seat(1, 80, "19001"),
            pub_seat(2, 80, "19001"),
            pub_seat(3, 80, "19002"),
            pub_seat(4, 80, "19003"),
            pub_seat(5, 80, "19002"),
            pub_seat(6, 80, "19003"),
            pub_seat(8, 80, "19003"),
        ]);
        let report = restore_trace_with_tables(
            &trace_19001_exact(Some(&prior_empty_pub()), Some(&mismatch), 102, false),
            &xianmo,
            &talents,
        )
        .unwrap();
        assert_eq!(report.xianmo_trigger_gaps, vec![(3, 6)]);
        let no_self = pub_json(4, true, &pub_seats(&[102, 80, 80, 80, 80, 80, 80, 80], &["", "19001", "19001", "19001", "19002", "19003", "19002", "19003"]));
        let report = restore_trace_with_tables(
            &trace_19001_exact(Some(&prior_empty_pub()), Some(&no_self), 102, false),
            &xianmo,
            &talents,
        )
        .unwrap();
        assert_eq!(report.xianmo_trigger_gaps, vec![(3, 6)]);
    }

    #[test]
    fn derives_19001_fresh_diff_alive_only() {
        let (xianmo, talents) = test_tables();
        let prior_old = pub_json(3, true, &pub_seats(&[96, 80, 80, 80, 80, 80, 80, 80], &["", "19001", "", "", "", "", "", ""]));
        let next_old = pub_json(4, true, &pub_seats(&[100, 80, 80, 80, 80, 80, 80, 80], &["19001", "19001", "19001", "19002", "19003", "19002", "19003", "19003"]));
        let report = restore_trace_with_tables(
            &trace_19001_exact(Some(&prior_old), Some(&next_old), 100, false),
            &xianmo,
            &talents,
        )
        .unwrap();
        assert!(report.xianmo_trigger_gaps.is_empty());
        let err = restore_trace_with_tables(
            &trace_19001_exact(Some(&prior_old), Some(&next_old), 106, false),
            &xianmo,
            &talents,
        )
        .unwrap_err();
        assert_eq!(err.field, "life");
        let next_dead = pub_json(4, true, &pub_seats(&[100, 80, 0, 80, 80, 80, 80, 80], &["19001", "19001", "19001", "19002", "19003", "19002", "19003", "19003"]));
        let report = restore_trace_with_tables(
            &trace_19001_exact(Some(&prior_empty_pub()), Some(&next_dead), 100, false),
            &xianmo,
            &talents,
        )
        .unwrap();
        assert!(report.xianmo_trigger_gaps.is_empty());
    }


    /// Deployed bottle + battle-window +6 → bottle-explained; benched and
    /// odd-heal controls still diverge.
    const TRACE_BOTTLE_HEAL: &str = r#"{"type": "GameStatus", "round": 1, "life": 93, "exp": 0, "hand": [99000101], "next_opp": "ai1"}
{"type": "GameStatus", "round": 1, "life": 93, "exp": 0, "hand": [], "next_opp": "ai1"}
{"type": "BattleResult", "result": {"round": 1, "winnerId": "me", "firstPlayerId": "me", "hpDelta": -12, "lifeDamage": -12, "huiHeCount": 39}}
{"type": "GameStatus", "round": 2, "life": 99, "exp": 0, "hand": [], "next_opp": "ai1"}
{"type": "BattleResult", "result": {"round": 2, "winnerId": "ai1", "firstPlayerId": "me", "hpDelta": 50, "lifeDamage": -99, "huiHeCount": 9}}
{"type": "GameStatus", "round": 2, "life": 0, "exp": 0, "hand": [], "next_opp": "ai1"}"#;

    #[test]
    fn restores_bottle_heal_explained() {
        let (xianmo, talents) = test_tables();
        let report = restore_trace_with_tables(TRACE_BOTTLE_HEAL, &xianmo, &talents).unwrap();
        assert_eq!(report.bottle_heals, vec![(1, 6)]);
        assert!(report.eliminated);
        let bad = TRACE_BOTTLE_HEAL.replace(
            "{\"type\": \"GameStatus\", \"round\": 1, \"life\": 93, \"exp\": 0, \"hand\": [], \"next_opp\": \"ai1\"}\n",
            "",
        );
        let err = restore_trace_with_tables(&bad, &xianmo, &talents).unwrap_err();
        assert_eq!(err.field, "life");
        let odd = TRACE_BOTTLE_HEAL.replace(
            "{\"type\": \"GameStatus\", \"round\": 2, \"life\": 99,",
            "{\"type\": \"GameStatus\", \"round\": 2, \"life\": 100,",
        );
        let err = restore_trace_with_tables(&odd, &xianmo, &talents).unwrap_err();
        assert_eq!(err.field, "life");
    }

    #[test]
    fn battle_healer_const_matches_card_config() {
        let raw = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared/data/original-card-configs.json"),
        )
        .unwrap();
        let config: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let records = config.as_array().unwrap();
        for (id, amt) in BATTLE_LIFE_HEALERS {
            let rec = records
                .iter()
                .find(|r| r["id"] == *id)
                .unwrap_or_else(|| panic!("card {id} missing from CardConfig"));
            let desc = rec["desc"].as_str().unwrap();
            assert!(
                desc.contains("[命元]+"),
                "card {id} lost its additive life text: {desc}"
            );
            assert!(
                !desc.contains("[炼化]"),
                "card {id} gained a refine marker: {desc}"
            );
            assert!(
                !desc.contains("变为"),
                "card {id} gained a set-to marker: {desc}"
            );
            assert_eq!(rec["otherParams"][1], *amt, "card {id} amount moved");
        }
        assert_eq!(BATTLE_LIFE_HEALERS.len(), 6);
    }

    #[test]
    fn restores_bottle_windows_with_exact_heal_ledger() {
        let (xianmo, talents) = test_tables();
        // Synthetic inputs preserve the exact ledgers formerly pinned from
        // traces 1794711446 and 1794672319, not the original match frames.
        for heals in [
            &[(8, 4), (9, 6), (10, 2), (11, 4), (12, 4), (16, 6)][..],
            &[(10, 2), (11, 2)][..],
        ] {
            use serde_json::json;
            let first = heals[0].0;
            let last = heals.last().unwrap().0;
            let status = |round, life, hand: &[i64]| {
                json!({"type":"GameStatus", "round":round, "life":life, "exp":0,
                       "hand":hand, "next_opp":"ai1"})
                .to_string()
            };
            let battle = |round, damage| {
                json!({"type":"BattleResult", "result":{"round":round, "winnerId":"ai1",
                    "firstPlayerId":"me", "hpDelta":-12, "lifeDamage":damage, "huiHeCount":9}})
                .to_string()
            };
            let mut life = 100;
            let mut frames = vec![status(first, life, &[99000101])];
            for round in first..=last {
                frames.push(status(round, life, &[]));
                frames.push(battle(round, -3));
                life += heals.iter().find(|(r, _)| *r == round).map_or(0, |(_, d)| *d) - 3;
            }
            frames.extend([status(last + 1, life, &[]), battle(last + 1, -life), status(last + 1, 0, &[])]);
            let report = restore_trace_with_tables(&frames.join("\n"), &xianmo, &talents).unwrap();
            assert_eq!(report.bottle_heals, heals);
            assert!(report.xianmo_trigger_gaps.is_empty());
            assert_eq!(report.battles.len(), (last - first + 2) as usize);
            assert_eq!(report.final_life, 0);
            assert!(report.eliminated);
        }
    }

    /// 7119 synthetic trace builder (exact TALENT_19 model): contiguous
    /// rounds 1..=max_round starting at `start_life`. `uses`: (round,
    /// pre-counter) XianMoUse events, each preceded by a pre-use frame
    /// (life before the +3 grant, counter before the +1). `counters`:
    /// explicit per-round post-frame key values (rounds without an entry
    /// show keyless frames). `drops`: (round, damage) lost battles —
    /// that round's battle is lost to ai1 for `damage` life, so the next
    /// round starts that much lower (cumulative gross loss grows by
    /// `damage` at the next round's first frame; a single step can cross
    /// two multiples of 18). Full-valid xianMo shape mirrored from real
    /// traces (3 visits R1/R6/R10, npc pools, skip ids).
    fn trace_7119(
        max_round: u32,
        uses: &[(u32, i64)],
        counters: &[(u32, i64)],
        drops: &[(u32, i64)],
        start_life: i64,
    ) -> String {
        fn gs(
            round: u32,
            life: i64,
            counter: &str,
            selected: bool,
        ) -> String {
            // Entries accumulate like real traces (current visit only).
            let entries = if round < 6 {
                r#"[{"id": 1, "pendings": [20007, 20009, 20003, 25], "selected": 0}]"#
                    .to_string()
            } else if round < 10 {
                let sel = if selected { "7119" } else { "0" };
                format!(
                    r#"[{{"id": 1, "pendings": [20007, 20009, 20003, 25], "selected": 0}}, {{"id": 6, "pendings": [7119, 7068, 7050, 25], "selected": {sel}}}]"#
                )
            } else {
                let sel = if selected { "7119" } else { "0" };
                format!(
                    r#"[{{"id": 1, "pendings": [20007, 20009, 20003, 25], "selected": 0}}, {{"id": 6, "pendings": [7119, 7068, 7050, 25], "selected": {sel}}}, {{"id": 10, "pendings": [18002, 18004, 18001, 24], "selected": 0}}]"#
                )
            };
            let temps = if round >= 6 {
                r#"{"7119": 0}"#
            } else {
                "{}"
            };
            format!(
                r#"{{"type": "GameStatus", "round": {round}, "life": {life}, "exp": 0, "hand": [], "next_opp": "ai1", "xianMo": {{"strategies": {entries}, "counters": {counter}, "tempDatas": {temps}, "npcDisplayDatas": [{{"id": 20, "round": 1}}, {{"id": 7, "round": 6}}, {{"id": 18, "round": 10}}], "suanNiSelectionData": {{}}, "tempArrDatas": {{}}}}}}"#,
            )
        }
        fn battle(round: u32, damage: i64) -> String {
            if damage > 0 {
                format!(
                    r#"{{"type": "BattleResult", "result": {{"round": {round}, "winnerId": "ai1", "firstPlayerId": "ai1", "hpDelta": 0, "lifeDamage": {damage}, "huiHeCount": 9}}}}"#,
                )
            } else {
                format!(
                    r#"{{"type": "BattleResult", "result": {{"round": {round}, "winnerId": "me", "firstPlayerId": "me", "hpDelta": 0, "lifeDamage": 0, "huiHeCount": 9}}}}"#,
                )
            }
        }
        let mut out = Vec::new();
        let mut start = start_life;
        for round in 1..=max_round {
            if round == 6 {
                out.push(
                    r#"{"type": "XianMoSelect", "round": 6, "candidates": [7119, 7068, 7050, 25], "picked": 7119, "skip": false}"#
                        .to_string(),
                );
            }
            let mut round_uses = 0;
            for (r, pre) in uses {
                if *r == round {
                    out.push(gs(
                        round,
                        start,
                        &format!(r#"{{"7119": {pre}}}"#),
                        true,
                    ));
                    out.push(format!(
                        r#"{{"type": "XianMoUse", "round": {round}, "strategy": 7119, "counters": {{"7119": {pre}}}, "tempDatas": {{"7119": 0}}}}"#,
                    ));
                    round_uses += 1;
                }
            }
            let post_life = start + 3 * round_uses;
            let key = counters
                .iter()
                .find(|(r, _)| *r == round)
                .map(|(_, v)| format!(r#"{{"7119": {v}}}"#))
                .unwrap_or_else(|| "{}".to_string());
            out.push(gs(round, post_life, &key, round >= 6));
            let damage = drops
                .iter()
                .find(|(r, _)| *r == round)
                .map(|(_, d)| *d)
                .unwrap_or(0);
            out.push(battle(round, damage));
            start = post_life - damage;
        }
        out.join("\n")
    }

    #[test]
    fn model_7119_use_then_single_talent_crossing() {
        let (xianmo, talents) = test_tables();
        let trace = trace_7119(
            9,
            &[(6, 0)],
            &[(6, 1), (7, 0), (8, 0), (9, 0)],
            &[(6, 20)],
            100,
        );
        let report = restore_trace_with_tables(&trace, &xianmo, &talents).unwrap();
        assert!(report.xianmo_7119_gaps.is_empty());
        let bad = trace_7119(
            9,
            &[(6, 0)],
            &[(6, 1), (7, 1), (8, 1), (9, 1)],
            &[(6, 20)],
            100,
        );
        let err = restore_trace_with_tables(&bad, &xianmo, &talents).unwrap_err();
        assert_eq!(err.field, "xianmoCounter7119");
    }

    #[test]
    fn model_7119_multi_trigger_minus_two_in_one_round() {
        let (xianmo, talents) = test_tables();
        let trace = trace_7119(
            9,
            &[(6, 0)],
            &[(6, 1), (7, 1), (8, -1), (9, -1)],
            &[(6, 10), (7, 29)],
            100,
        );
        let report = restore_trace_with_tables(&trace, &xianmo, &talents).unwrap();
        assert!(report.xianmo_7119_gaps.is_empty());
        let bad = trace_7119(
            9,
            &[(6, 0)],
            &[(6, 1), (7, 1), (8, 0), (9, 0)],
            &[(6, 10), (7, 29)],
            100,
        );
        let err = restore_trace_with_tables(&bad, &xianmo, &talents).unwrap_err();
        assert_eq!(err.field, "xianmoCounter7119");
    }

    #[test]
    fn model_7119_pre_selection_drop_excluded_and_no_floor() {
        let (xianmo, talents) = test_tables();
        let trace = trace_7119(
            8,
            &[],
            &[(6, 0), (7, 0), (8, 0)],
            &[(5, 20)],
            100,
        );
        let report = restore_trace_with_tables(&trace, &xianmo, &talents).unwrap();
        assert!(report.xianmo_7119_gaps.is_empty());
        let trace = trace_7119(
            8,
            &[(6, 0)],
            &[(6, 1), (7, -6), (8, -6)],
            &[(6, 126)],
            200,
        );
        let report = restore_trace_with_tables(&trace, &xianmo, &talents).unwrap();
        assert!(report.xianmo_7119_gaps.is_empty());
        let bad = trace_7119(
            8,
            &[(6, 0)],
            &[(6, 1), (7, -5), (8, -5)],
            &[(6, 126)],
            200,
        );
        let err = restore_trace_with_tables(&bad, &xianmo, &talents).unwrap_err();
        assert_eq!(err.field, "xianmoCounter7119");
    }

    #[test]
    fn model_7119_use_grant_and_unexplained_step() {
        let (xianmo, talents) = test_tables();
        let trace = trace_7119(
            8,
            &[(6, 0)],
            &[(6, 1), (7, 1), (8, 1)],
            &[],
            100,
        );
        let report = restore_trace_with_tables(&trace, &xianmo, &talents).unwrap();
        assert!(report.xianmo_7119_gaps.is_empty());
        let good = trace_7119(7, &[], &[(6, 0), (7, 0)], &[], 100);
        let frame7 = good
            .lines()
            .find(|l| l.contains("\"round\": 7, \"life\": 100"))
            .unwrap()
            .to_string();
        let bad = good.replacen(
            &frame7,
            &format!("{frame7}\n{}", frame7.replace("\"life\": 100", "\"life\": 103")),
            1,
        );
        let err = restore_trace_with_tables(&bad, &xianmo, &talents).unwrap_err();
        assert_eq!(err.field, "life");
    }

    #[test]
    fn model_7119_elim_delete() {
        let (xianmo, talents) = test_tables();
        let mut elim = trace_7119(9, &[], &[(6, 0), (7, 0), (8, 0), (9, 0)], &[], 100);
        elim.push_str(
            "\n{\"type\": \"GameStatus\", \"round\": 10, \"life\": 100, \"exp\": 0, \"hand\": [], \"next_opp\": \"ai1\", \"xianMo\": {\"strategies\": [{\"id\": 1, \"pendings\": [20007, 20009, 20003, 25], \"selected\": 0}, {\"id\": 6, \"pendings\": [7119, 7068, 7050, 25], \"selected\": 7119}, {\"id\": 10, \"pendings\": [18002, 18004, 18001, 24], \"selected\": 0}], \"counters\": {\"7119\": 0}, \"tempDatas\": {\"7119\": 0}, \"npcDisplayDatas\": [{\"id\": 20, \"round\": 1}, {\"id\": 7, \"round\": 6}, {\"id\": 18, \"round\": 10}], \"suanNiSelectionData\": {}, \"tempArrDatas\": {}}}",
        );
        elim.push_str(
            "\n{\"type\": \"BattleResult\", \"result\": {\"round\": 10, \"winnerId\": \"ai1\", \"firstPlayerId\": \"ai1\", \"hpDelta\": -107, \"lifeDamage\": -107, \"huiHeCount\": 9}}",
        );
        elim.push_str(
            "\n{\"type\": \"GameStatus\", \"round\": 10, \"life\": -7, \"exp\": 0, \"hand\": [], \"next_opp\": \"ai1\", \"xianMo\": {\"strategies\": [{\"id\": 1, \"pendings\": [20007, 20009, 20003, 25], \"selected\": 0}, {\"id\": 6, \"pendings\": [7119, 7068, 7050, 25], \"selected\": 7119}, {\"id\": 10, \"pendings\": [18002, 18004, 18001, 24], \"selected\": 0}], \"counters\": {\"7119\": 0}, \"tempDatas\": {\"7119\": 0}, \"npcDisplayDatas\": [{\"id\": 20, \"round\": 1}, {\"id\": 7, \"round\": 6}, {\"id\": 18, \"round\": 10}], \"suanNiSelectionData\": {}, \"tempArrDatas\": {}}}",
        );
        let err = restore_trace_with_tables(&elim, &xianmo, &talents).unwrap_err();
        assert_eq!(err.field, "xianmoCounter7119Delete");
    }

    #[test]
    fn product_refine_map_matches_card_parser() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let cards =
            crate::cards::CardTable::load(&root.join("shared/data/original-card-configs.json"))
                .unwrap();
        for (id, amt) in PRODUCT_REFINE_LIFE {
            assert_eq!(crate::cards::refine_life_grant(&cards, *id), *amt);
        }
        for id in [4, 259, 366, 9000025, 9010025, 9020025, 4000023] {
            assert_eq!(crate::cards::refine_life_grant(&cards, id), 0);
            assert_eq!(product_refine_life_grant(id), None);
        }
        assert_eq!(
            crate::cards::storm_splash(&cards, 259),
            Some((STORM_REFINE_259.0, STORM_REFINE_259.1, STORM_REFINE_259.2))
        );
        assert_eq!(storm_refine_grant(259, 98), Some(20));
        assert_eq!(storm_refine_grant(259, 80), Some(25));
        assert_eq!(storm_refine_grant(33, 80), None);
    }

    #[test]
    fn restores_season_trigger_gaps_without_promoting_them_to_bottle_heals() {
        let (xianmo, talents) = test_tables();
        // Synthetic variants of the fixed 19004 trace; the historical corpus
        // includes zero, even and odd unexplained deltas. A deployed bottle
        // must not turn any of them into explained battle-window healing.
        for delta in [0, 2, 4, 5, 6, 7, 8, 10, 12] {
            let after = 96 + delta;
            let trace = TRACE_TRIGGER
                .replacen(r#""hand": []"#, r#""hand": [99000101]"#, 1)
                .replace(r#""life": 102"#, &format!(r#""life": {after}"#))
                .replace(r#""lifeDamage": -102"#, &format!(r#""lifeDamage": -{after}"#));
            let report = restore_trace_with_tables(&trace, &xianmo, &talents).unwrap();
            assert_eq!(report.xianmo_trigger_gaps, [(3, delta)]);
            assert!(report.bottle_heals.is_empty());
            assert_eq!(report.battles.len(), 2);
            assert_eq!(report.final_life, 0);
            assert!(report.eliminated);
        }
    }
