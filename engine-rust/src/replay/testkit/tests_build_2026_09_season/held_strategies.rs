use super::*;

#[test]
fn xian_mo_2011_held_runs_with_exact_triple_and_no_battle_effect() {
    // 2011 广结善缘：全树唯一调用点 BattleExecuter.CalLifeDamage:2800（战后命元
    // -otherParams[0]，下限 1），不进 winner/actorTurn/hpDelta 三元；同址 fate 21
    // 亦不建模。P1 probe turkey R5 选中（season-xianmo-probe-turkey），P3 未再选中。
    // 持有 2011 的 fixture 必须正常跑完且三元与无策略完全一致。
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![2011];
    battle.players.p2.xian_mo_strategies = vec![2011];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_3005_held_runs_with_exact_triple_and_no_battle_effect() {
    // 3005：全树零客户端代码引用；R5b 两局九轮实战（G2-p64 R9–R15 七轮、
    // W5-p1 R13/R15 两轮，L4–L5，4 轮带磁带，多轮因对手温敏仙魔过滤，
    // xianmo_battle_prove 剔除重放）三元全 exact → 战斗惰性。持有 3005
    // 的 fixture 必须正常跑完且三元与无策略完全一致。
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![3005];
    battle.players.p2.xian_mo_strategies = vec![3005];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_3013_held_runs_with_exact_triple_and_no_battle_effect() {
    // 3013：全树零客户端代码引用；R5a 两局十二轮实战（V2-p4 R9–R15、
    // V4-p4 R8–R15，4 轮因对手温敏仙魔过滤，xianmo_battle_prove 剔除重放）
    // 三元全 exact → 战斗惰性。持有 3013 的 fixture 必须正常跑完且三元
    // 与无策略完全一致。
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![3013];
    battle.players.p2.xian_mo_strategies = vec![3013];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7121_held_runs_with_exact_triple_and_no_battle_effect() {
    // 7121：全树零客户端代码引用；R4a zhang R10–R19 十轮实战（L4–L5，
    // 2 轮带磁带，xianmo_battle_prove 剔除重放）三元全 exact → 战斗惰性。
    // 持有 7121 的 fixture 必须正常跑完且三元与无策略完全一致。
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7121];
    battle.players.p2.xian_mo_strategies = vec![7121];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7011_held_runs_with_exact_triple_and_no_battle_effect() {
    // 7011：全树零引用；R12 H1-p0-zhang R8–R14 七轮实战持/剔全 exact → 战斗惰性。
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7011];
    battle.players.p2.xian_mo_strategies = vec![7011];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7134_held_runs_with_exact_triple_and_no_battle_effect() {
    // 7134：全树零引用；R12 H1-p2-zhang R9–R10 两轮实战持/剔全 exact → 战斗惰性。
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7134];
    battle.players.p2.xian_mo_strategies = vec![7134];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7038_held_runs_with_exact_triple_and_no_battle_effect() {
    // 7038：全树零引用；R12 H2-p2-turkey R8–R18 十轮实战持/剔全 exact → 战斗惰性。
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7038];
    battle.players.p2.xian_mo_strategies = vec![7038];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7062_held_runs_with_exact_triple_and_no_battle_effect() {
    // 7062：全树零引用；R12 H3-p0-turkey R7–R11 四轮实战持/剔全 exact → 战斗惰性。
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7062];
    battle.players.p2.xian_mo_strategies = vec![7062];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7012_held_runs_with_exact_triple_and_no_battle_effect() {
    // 7012：全树零引用；R13 V1-p0-turkey R7–R13 七轮实战持/剔全 exact → 战斗惰性。
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7012];
    battle.players.p2.xian_mo_strategies = vec![7012];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}

#[test]
fn xian_mo_7114_held_runs_with_exact_triple_and_no_battle_effect() {
    // 7114：全树零引用；R12 H4 双局二十轮实战持/剔全 exact → 战斗惰性。
    let mut battle = fixture(deck(basic_attack()), deck(basic_attack()));
    battle.players.p1.xian_mo_strategies = vec![7114];
    battle.players.p2.xian_mo_strategies = vec![7114];
    let with = run_replay_fixture(&battle).unwrap();
    let plain = fixture(deck(basic_attack()), deck(basic_attack()));
    let without = run_replay_fixture(&plain).unwrap();
    assert_eq!(
        (
            with.winner_side,
            with.actor_turn_count,
            with.hp_delta_p1_minus_p2
        ),
        (
            without.winner_side,
            without.actor_turn_count,
            without.hp_delta_p1_minus_p2
        )
    );
    assert_eq!(with.winner_side, PlayerSide::P1);
    assert_eq!(with.actor_turn_count, 1);
    assert_eq!(with.hp_delta_p1_minus_p2, 3);
}
