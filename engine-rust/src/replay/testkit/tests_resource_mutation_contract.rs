use super::cards_dream_mirage::DreamMirageValue;
use super::tests::{basic_attack_test_card, filler_cards, minimal_fixture};
use super::*;
use crate::fixture::FixtureExpected;
use crate::model::PlayerSide;

struct TestRng(u64);

impl TestRng {
    fn i64_range(&mut self, lo: i64, hi: i64) -> i64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        lo + ((self.0 >> 32) % (hi - lo + 1) as u64) as i64
    }
}

fn state() -> ReplayState {
    ReplayState::test_from_fixture(&minimal_fixture(
        filler_cards(basic_attack_test_card()),
        filler_cards(basic_attack_test_card()),
        FixtureExpected {
            winner_side: PlayerSide::P1,
            actor_turn_count: 1,
            hp_delta_p1_minus_p2: 0,
            final_hp: None,
            final_life: None,
            life_damage: None,
        },
    ))
}

#[test]
fn prop_momentum_mutation_kernel_receipts_caps_and_hooks() {
    let mut rng = TestRng(0xB0DE_0001);
    for _ in 0..80 {
        let mut s = state();
        s.p1.identity.talents = vec![209].into();
        s.p1.identity.ke_yin_card_ids = vec![50_109];
        s.p1.beng.quan_stance = 1;
        let limit = rng.i64_range(1, 6);
        let init = rng.i64_range(0, limit);
        let pending = rng.i64_range(0, 3);
        let gain = rng.i64_range(1, 5);
        s.p1.beng.momentum = init;
        s.p1.beng.momentum_limit = limit;
        s.p1.beng.pending_momentum_bonus = pending;
        s.p1.fate.sheng_qi_ling_ren = 10;

        let r = s.modify_momentum(PlayerSide::P1, gain);
        let expected_hook = gain + pending;
        let expected_after = (init + expected_hook).min(limit);
        assert_eq!(r.requested_delta, gain);
        assert_eq!(r.hook_delta, expected_hook);
        assert_eq!(r.before, init);
        assert_eq!(r.after, expected_after);
        assert_eq!(r.visible_delta, expected_after - init);
        assert_eq!(r.overflow_delta, expected_hook - r.visible_delta);
        assert_eq!(s.p1.beng.momentum, expected_after);
        assert_eq!(s.p1.beng.pending_momentum_bonus, 0);
        assert_eq!(s.p1.beng.momentum_gain_agility_triggered, 1);
        assert_eq!(
            s.dream_mirage_value(PlayerSide::P1, DreamMirageValue::TotalMomentumGained),
            expected_hook
        );

        let before = s.p1.beng.momentum;
        let drop = rng.i64_range(1, 8);
        let neg = s.modify_momentum(PlayerSide::P1, -drop);
        let exp_loss = before.min(drop);
        assert_eq!(neg.requested_delta, -drop);
        assert_eq!(neg.hook_delta, -exp_loss);
        assert_eq!(neg.visible_delta, -exp_loss);
        assert_eq!(neg.overflow_delta, 0);
        assert_eq!(neg.after, before - exp_loss);
        assert_eq!(s.p1.beng.momentum, before - exp_loss);
    }

    let mut s_atk = state();
    s_atk.p1.identity.ke_yin_card_ids = vec![50_109];
    s_atk.p1.beng.momentum = 1;
    s_atk.p1.fate.sheng_qi_ling_ren = 2;
    s_atk.apply_attack(PlayerSide::P1, 10, 0);
    assert_eq!((s_atk.p1.beng.momentum, s_atk.p1.core.defense, s_atk.p2.core.hp), (0, 1, 17));

    let mut s_lim = state();
    s_lim.p1.identity.ke_yin_card_ids = vec![50_109];
    s_lim.p1.beng.momentum = 1;
    s_lim.p1.beng.momentum_limit = 5;
    s_lim.p1.beng.unceasing_momentum = 4;
    s_lim.p1.fate.sheng_qi_ling_ren = 2;
    s_lim.modify_momentum_limit(PlayerSide::P1, -5);
    assert_eq!((s_lim.p1.beng.momentum, s_lim.p1.beng.momentum_limit), (0, 0));
    assert_eq!((s_lim.p1.core.defense, s_lim.p2.core.hp), (1, 28));
    assert_eq!(
        s_lim.dream_mirage_value(PlayerSide::P1, DreamMirageValue::TotalMomentumGained),
        0
    );
}

#[test]
fn prop_star_power_redirect_respects_ke_yin_29_and_fate_399_switch() {
    let mut rng = TestRng(0xB0DE_0002);
    for _ in 0..64 {
        let init = rng.i64_range(0, 5);
        let gain = rng.i64_range(1, 6);

        let mut s1 = state();
        s1.p1.identity.ke_yin_card_ids = vec![50_029];
        s1.p1.astrology.star_power = init;
        s1.p1.mirage_ronghui.six_yao_fan_damage = 10;
        assert_eq!(s1.modify_star_power(PlayerSide::P1, gain), 0);
        assert_eq!(s1.p1.astrology.star_power, init);
        assert_eq!(s1.p2.status.internal_injury, gain);
        assert_eq!(s1.p2.core.hp, 30);

        let mut s2 = state();
        s2.p1.identity.fate_strategies = vec![399].into();
        s2.p1.astrology.star_power = init;
        let disabled = rng.i64_range(0, 1) == 1;
        if disabled {
            s2.p1.identity.fate_strategy_temp_datas.insert("399".to_string(), 1);
        }
        let applied = s2.modify_star_power(PlayerSide::P1, gain);
        if disabled {
            assert_eq!(applied, gain);
            assert_eq!(s2.p1.astrology.star_power, init + gain);
            assert_eq!(s2.p2.status.internal_injury, 0);
        } else {
            assert_eq!(applied, 0);
            assert_eq!(s2.p1.astrology.star_power, init);
            assert_eq!(s2.p2.status.internal_injury, gain);
        }
    }
}

#[test]
fn prop_negative_status_kernel_receipts_stance_206_buff_691_and_blood_calamity() {
    let mut rng = TestRng(0xB0DE_0003);
    for _ in 0..80 {
        let mut s = state();
        let status = [100_i64, 101, 102, 103, 104][rng.i64_range(0, 4) as usize];
        let add_n = rng.i64_range(1, 6);
        let gun_206 = rng.i64_range(0, 1) == 1;
        if gun_206 {
            s.p1.identity.talents = vec![206].into();
            s.p1.beng.gun_stance = 1;
        }
        let r_add = s.add_actor_negative_status(PlayerSide::P1, status, add_n);
        let expected_add = if gun_206 && status == 103 { (add_n - 1).max(0) } else { add_n };
        assert_eq!(r_add.status, status);
        assert_eq!(r_add.requested, add_n);
        assert_eq!(r_add.before, 0);
        assert_eq!(r_add.applied, expected_add);
        assert_eq!(r_add.after, expected_add);

        let sub_n = rng.i64_range(1, 8);
        let r_sub = s.modify_actor_negative_status(PlayerSide::P1, status, -sub_n);
        let expected_after = (expected_add - sub_n).max(0);
        assert_eq!(r_sub.before, expected_add);
        assert_eq!(r_sub.after, expected_after);
        assert_eq!(r_sub.applied, expected_after - expected_add);
        assert_eq!(
            s.detailed_side_state(PlayerSide::P1).machine_buffs[&691],
            expected_add - expected_after
        );
    }

    let mut s = state();
    let grant = s.modify_blood_calamity(PlayerSide::P2, 2);
    assert_eq!(
        grant,
        NegativeStatusMutationReceipt {
            status: 379,
            requested: 2,
            applied: 2,
            before: 0,
            after: 2,
        }
    );
    s.p2.core.hp = 10;
    s.mutate_actor_hp(PlayerSide::P2, -1, false, false);
    assert_eq!((s.p2.status.blood_calamity, s.p2.status.external_injury), (1, 1));
    s.add_actor_negative_status(PlayerSide::P2, 101, 2);
    let before_691 = s.detailed_side_state(PlayerSide::P2).machine_buffs[&691];
    s.apply_turn_end_phases(PlayerSide::P2);
    assert_eq!(
        s.detailed_side_state(PlayerSide::P2).machine_buffs[&691],
        before_691 + 1
    );
    assert_eq!(s.detailed_side_state(PlayerSide::P1).machine_buffs[&691], 0);
}

#[test]
fn prop_defense_and_max_hp_mutation_kernels_clamp_and_scale() {
    let mut rng = TestRng(0xB0DE_0004);
    for _ in 0..80 {
        let mut s = state();
        let has_382 = rng.i64_range(0, 1) == 1;
        let blocked = rng.i64_range(0, 1) == 1;
        if has_382 {
            s.p1.identity.fate_strategies = vec![382].into();
        }
        if blocked {
            s.p1.dream_mirage.cannot_gain_defense = 1;
        }
        let gain = rng.i64_range(1, 10);
        let r_def = s.gain_defense(PlayerSide::P1, gain);
        let exp_def = if blocked { 0 } else { gain + i64::from(has_382) };
        assert_eq!(r_def.requested, gain);
        assert_eq!(r_def.before, 0);
        assert_eq!(r_def.applied, exp_def);
        assert_eq!(r_def.visible_delta, exp_def);
        assert_eq!(r_def.after, exp_def);
        assert_eq!(s.p1.core.defense, exp_def);

        let loss = rng.i64_range(1, 12);
        let r_loss = s.lose_defense(PlayerSide::P1, loss);
        let exp_lost = exp_def.min(loss);
        assert_eq!(r_loss.applied, exp_lost);
        assert_eq!(r_loss.visible_delta, -exp_lost);
        assert_eq!(r_loss.after, exp_def - exp_lost);
        assert_eq!(s.p1.turn.lost_defense_count, exp_lost);

        let mut sm = state();
        let adapt = rng.i64_range(0, 1) == 1;
        if adapt {
            sm.p1.turn.adaptation = 1;
        }
        let base_max = sm.p1.core.max_hp;
        let m_gain = rng.i64_range(1, 20);
        let rm = sm.modify_actor_max_hp(PlayerSide::P1, m_gain);
        let exp_resolved = if adapt { m_gain + (m_gain * 40 + 99) / 100 } else { m_gain };
        assert_eq!(rm.requested, m_gain);
        assert_eq!(rm.resolved, exp_resolved);
        assert_eq!(rm.applied, exp_resolved);
        assert_eq!(rm.after, base_max + exp_resolved);

        sm.p1.core.hp = sm.p1.core.max_hp;
        let drop = rng.i64_range(1, rm.after + 15);
        let r_drop = sm.modify_actor_max_hp(PlayerSide::P1, -drop);
        let exp_max_after = (rm.after - drop).max(0);
        assert_eq!(r_drop.after, exp_max_after);
        assert_eq!(r_drop.applied, exp_max_after - rm.after);
        assert_eq!(sm.p1.core.max_hp, exp_max_after);
        assert!(sm.p1.core.hp <= sm.p1.core.max_hp);
    }
}

#[test]
fn prop_revive_kernels_receipts_and_non_lethal_none_invariants() {
    let mut rng = TestRng(0xB0DE_0005);
    for _ in 0..48 {
        let neg_hp = -rng.i64_range(1, 25);
        let max_hp = rng.i64_range(20, 90);

        let mut s0 = state();
        s0.p1.core.hp = neg_hp;
        assert_eq!(s0.check_flame_soul_return(PlayerSide::P1), None);
        assert_eq!(s0.check_fire_phoenix_revive(PlayerSide::P1), None);
        assert_eq!(s0.check_nine_heavens_revive(PlayerSide::P1), None);
        assert_eq!(s0.check_qi_xing_jie_ming(PlayerSide::P1), None);
        s0.p1.core.hp = rng.i64_range(1, 20);
        s0.p1.fate.fire_phoenix_revive_hp = 10;
        assert_eq!(s0.check_fire_phoenix_revive(PlayerSide::P1), None);

        let mut s1 = state();
        s1.p1.core.hp = neg_hp;
        s1.p1.core.max_hp = max_hp;
        s1.p1.fate.flame_soul_return = 1;
        let r1 = s1.check_flame_soul_return(PlayerSide::P1).expect("flame revive");
        assert_eq!(
            r1,
            ReviveReceipt { kind: ReviveKind::FlameSoulReturn, hp_after: 15, max_hp_after: 15 }
        );
        assert_eq!(s1.p1.fate.flame_soul_return, 0);

        let mut s2 = state();
        let fp = rng.i64_range(5, 25);
        s2.p1.core.hp = neg_hp;
        s2.p1.core.max_hp = max_hp;
        s2.p1.fate.fire_phoenix_revive_hp = fp;
        let r2 = s2.check_fire_phoenix_revive(PlayerSide::P1).expect("phoenix revive");
        assert_eq!(
            r2,
            ReviveReceipt { kind: ReviveKind::FirePhoenix, hp_after: fp, max_hp_after: max_hp + fp }
        );
        assert_eq!(s2.p1.fate.fire_phoenix_revive_hp, 0);

        let mut s3 = state();
        s3.p1.core.hp = neg_hp;
        s3.p1.core.max_hp = max_hp;
        s3.p1.mirage_ronghui.nine_heavens_revive = 1;
        let r3 = s3.check_nine_heavens_revive(PlayerSide::P1).expect("nine heavens revive");
        assert_eq!(
            r3,
            ReviveReceipt { kind: ReviveKind::NineHeavens, hp_after: 64.min(max_hp), max_hp_after: max_hp }
        );
        assert_eq!(s3.p1.mirage_ronghui.nine_heavens_revive, 0);

        let mut s4 = state();
        let qx = rng.i64_range(1, 4);
        let hex = rng.i64_range(1, 4);
        let star = rng.i64_range(1, 4);
        s4.p1.core.hp = neg_hp;
        s4.p1.core.max_hp = max_hp;
        s4.p1.fate.qi_xing_jie_ming = qx;
        s4.p1.astrology.hexagram = hex;
        s4.p1.astrology.star_power = star;
        let r4 = s4.check_qi_xing_jie_ming(PlayerSide::P1).expect("qixing revive");
        let bonus = (hex + star) * qx;
        assert_eq!(r4.kind, ReviveKind::QiXingJieMing);
        assert_eq!(r4.max_hp_after, max_hp + bonus);
        assert_eq!(r4.hp_after, (neg_hp + bonus).min(r4.max_hp_after));
        assert_eq!(s4.p1.fate.qi_xing_jie_ming, 0);
    }

    // Oracle anchor pa_a2697535: 顺应下浴火凤凰 +10 上限变 +14，
    // 负 19 血的复活治疗经顺应加成后被 14 的上限截断。
    let mut s = state();
    s.p1.core.hp = -19;
    s.p1.core.max_hp = 0;
    s.p1.fate.fire_phoenix_revive_hp = 10;
    s.p1.turn.adaptation = 1;
    let receipt = s.check_fire_phoenix_revive(PlayerSide::P1).expect("revive");
    assert_eq!((receipt.hp_after, receipt.max_hp_after), (14, 14));
    assert_eq!(s.p1.fate.fire_phoenix_revive_hp, 0);
}
