//! Battle-end life settlement: exact port of the original client's
//! `BattleExecuter.CalLifeDamage` + `BattleCharacter.ShowDeathDamage`
//! (anchored to original client life-settlement behavior).
//!
//! Inputs are battle-window facts (final HPs, end-of-battle tempLife and
//! CiNianQu stacks, pre-battle talents/strategies/tempDatas). Anything the
//! fixture cannot supply, or any mode whose rule lives outside these two
//! functions, returns `None` (fail closed) instead of guessing.

use std::collections::BTreeMap;

use crate::fixture::FinalLife;
use crate::model::PlayerSide;

const GAME_MODE_VERSUS: i64 = 13;
const GAME_MODE_ROGUE: i64 = 11;
const GAME_MODE_YUAN_GU: i64 = 16;
const GAME_MODE_FAST: i64 = 17;
const GAME_MODE_TA21: i64 = 121;
const GAME_MODE_TOWER: i64 = 14;

const BUFF_SHI_TAN_ZHI_JUAN: i64 = 10030;
const BUFF_TIAN_YAN_HUA_SHEN: i64 = 10053;
const BUFF_ZHAN_BAI_SHAO_KOU: i64 = 20040;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifeSettleSideInputs<'a> {
    pub talents: &'a [i64],
    pub talent_temp_datas: &'a BTreeMap<String, i64>,
    pub fate_strategies: &'a [i64],
    pub xian_mo_strategies: &'a [i64],
    pub permanent_buff_temp_datas: &'a BTreeMap<String, i64>,
    pub is_mirror: bool,
    pub pre_battle_life: Option<i64>,
    pub talent_resonance_id: Option<i64>,
    pub resonance_talent_flags: &'a BTreeMap<String, i64>,
    pub battle_end_temp_life: i64,
    pub battle_end_hp: i64,
    pub battle_end_ci_nian_qu: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifeSettleInputs<'a> {
    pub round: Option<i64>,
    pub game_mode: Option<i64>,
    pub ranked_server_rules: bool,
    pub winner_side: PlayerSide,
    pub p1: LifeSettleSideInputs<'a>,
    pub p2: LifeSettleSideInputs<'a>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LifeSettleDetail {
    pub base_damage: i64,
    pub actual_dealt: i64,
    pub survival_talent: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub winner_survival_talent: Option<i64>,
    pub jiangsha_105: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifeSettleOutcome {
    pub final_life: FinalLife,
    pub dealt_signed: i64,
    pub detail: LifeSettleDetail,
}

fn temp_count(map: &BTreeMap<String, i64>, key: i64) -> i64 {
    map.get(&key.to_string()).copied().unwrap_or(0)
}

fn ceil_div_positive(num: i64, denom: i64) -> i64 {
    debug_assert!(num >= 0 && denom > 0);
    (num + denom - 1) / denom
}

fn cal_base_damage(round: i64, hp_gap: i64, fast: bool, fate_21: bool, xm_2011: bool) -> i64 {
    let num = if hp_gap <= 20 {
        round + 1 + ceil_div_positive(hp_gap, 5)
    } else {
        let extra = ceil_div_positive(hp_gap - 20, 10).min(2 + round / 2);
        round + 5 + extra
    };
    let num = if round <= 9 { num - 1 } else { num };
    let num = if fast { num * 3 / 2 } else { num };
    let num = if fate_21 { (num - 1).max(1) } else { num };
    if xm_2011 {
        (num - 1).max(1)
    } else {
        num
    }
}

impl LifeSettleDetail {
    /// Standard, unmodified life debit for callers without final life endpoints.
    pub fn base_for_normal_round(round: i64, hp_gap: i64) -> i64 {
        cal_base_damage(round, hp_gap.abs(), false, false, false)
    }
}

fn resonance_effective_84(round: i64) -> Option<i64> {
    if round >= 6 {
        Some(2)
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_death_damage(
    base: i64,
    loser: &LifeSettleSideInputs<'_>,
    round: i64,
) -> Option<(i64, i64, Option<i64>, bool)> {
    if loser.is_mirror {
        return Some((base, loser.battle_end_temp_life, None, false));
    }
    if temp_count(loser.permanent_buff_temp_datas, BUFF_SHI_TAN_ZHI_JUAN) > 0 {
        return None;
    }
    let mut damage = base;
    if loser.battle_end_ci_nian_qu > 0 && damage > 0 {
        damage = (damage - loser.battle_end_ci_nian_qu).max(1);
    }
    if loser.talent_resonance_id == Some(84) && damage > 0 {
        if let Some(reduction) = resonance_effective_84(round) {
            damage = (damage - reduction).max(1);
        }
    }
    if loser.talents.contains(&27) && damage > 20 {
        damage = 20;
    }
    if loser.talents.contains(&45) && damage > 0 && damage % 2 == 0 {
        damage /= 2;
    }
    let temp = loser.battle_end_temp_life;
    if temp_count(loser.permanent_buff_temp_datas, BUFF_ZHAN_BAI_SHAO_KOU) > 0 {
        return None;
    }
    if let Some(selected) = loser.talent_resonance_id {
        if selected == 27 || selected == 106 {
            let key = selected.to_string();
            if !loser.resonance_talent_flags.contains_key(&key) {
                return None;
            }
            let bit = if selected == 106 { 1 } else { 0 };
            if temp_count(loser.resonance_talent_flags, selected) & (1 << bit) != 0 {
                return Some((0, loser.battle_end_temp_life, None, false));
            }
        }
    }
    let has = |id: i64| {
        loser.talents.contains(&id)
            && loser.talent_temp_datas.contains_key(&id.to_string())
            && temp_count(loser.talent_temp_datas, id) > 0
    };
    // Starting at zero still allows damage reduction, but cannot arm a
    // survival effect. A positive start and negative temp life can still revive.
    let can_survive = loser.pre_battle_life.is_some_and(|life| life > 0) && damage >= temp;
    let survival = [7, 65, 83, 154]
        .into_iter()
        .find(|id| can_survive && has(*id));
    if survival.is_some()
        || (temp_count(loser.permanent_buff_temp_datas, BUFF_TIAN_YAN_HUA_SHEN) > 0
            && can_survive)
    {
        let id = survival.or(Some(354));
        return Some((temp - 1, 1, id, false));
    }
    if loser.talents.contains(&105)
        && loser.talent_temp_datas.contains_key("105")
        && damage >= 15
        && temp_count(loser.talent_temp_datas, 105) > 0
    {
        return Some((0, loser.battle_end_temp_life, None, true));
    }
    Some((damage, loser.battle_end_temp_life - damage, None, false))
}

pub fn settle_battle_life(inputs: &LifeSettleInputs<'_>) -> Option<LifeSettleOutcome> {
    let round = inputs.round?;
    let game_mode = inputs.game_mode?;
    if game_mode == GAME_MODE_VERSUS
        || game_mode == GAME_MODE_TA21
        || game_mode == GAME_MODE_YUAN_GU
        || game_mode == GAME_MODE_TOWER
    {
        return None;
    }
    let (winner, loser) = match inputs.winner_side {
        PlayerSide::P1 => (&inputs.p1, &inputs.p2),
        PlayerSide::P2 => (&inputs.p2, &inputs.p1),
    };
    winner.pre_battle_life?;
    let starting_life = loser.pre_battle_life?;
    if starting_life < 0 || (starting_life == 0 && !inputs.ranked_server_rules) {
        return None;
    }
    let hp_gap = winner.battle_end_hp - loser.battle_end_hp;
    if hp_gap < 0 {
        return None;
    }
    let base = cal_base_damage(
        round,
        hp_gap,
        game_mode == GAME_MODE_FAST,
        winner.fate_strategies.contains(&21),
        winner.xian_mo_strategies.contains(&2011),
    );
    if game_mode == GAME_MODE_ROGUE {
        return None;
    }
    let (dealt, loser_end, survival, jiangsha) = apply_death_damage(base, loser, round)?;
    let (winner_end, winner_survival) = if winner.battle_end_temp_life <= 0
        && !winner.is_mirror
        && winner.pre_battle_life.is_some_and(|life| life > 0)
    {
        let (_, end, winner_survival, _) = apply_death_damage(0, winner, round)?;
        (end, winner_survival)
    } else {
        (winner.battle_end_temp_life, None)
    };
    let (p1_end, p2_end) = match inputs.winner_side {
        PlayerSide::P1 => (winner_end, loser_end),
        PlayerSide::P2 => (loser_end, winner_end),
    };
    let dealt_signed = match inputs.winner_side {
        PlayerSide::P1 => dealt,
        PlayerSide::P2 => -dealt,
    };
    let actual_dealt = if loser.is_mirror { 0 } else { dealt };
    Some(LifeSettleOutcome {
        final_life: FinalLife {
            p1: p1_end,
            p2: p2_end,
        },
        dealt_signed,
        detail: LifeSettleDetail {
            base_damage: base,
            actual_dealt,
            survival_talent: survival,
            winner_survival_talent: winner_survival,
            jiangsha_105: jiangsha,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct LifeRng(u64);

    impl LifeRng {
        fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            self.0 >> 32
        }
        fn i64_range(&mut self, lo: i64, hi: i64) -> i64 {
            lo + (self.next_u64() % (hi - lo + 1) as u64) as i64
        }
        fn bit(&mut self, num: u64, den: u64) -> bool {
            self.next_u64() % den < num
        }
    }

    fn side<'a>(
        talents: &'a [i64],
        temp: &'a BTreeMap<String, i64>,
        fate: &'a [i64],
        xm: &'a [i64],
        perms: &'a BTreeMap<String, i64>,
        flags: &'a BTreeMap<String, i64>,
    ) -> LifeSettleSideInputs<'a> {
        LifeSettleSideInputs {
            talents,
            talent_temp_datas: temp,
            fate_strategies: fate,
            xian_mo_strategies: xm,
            permanent_buff_temp_datas: perms,
            is_mirror: false,
            pre_battle_life: Some(100),
            talent_resonance_id: None,
            resonance_talent_flags: flags,
            battle_end_temp_life: 100,
            battle_end_hp: 0,
            battle_end_ci_nian_qu: 0,
        }
    }

    fn inputs<'a>(
        round: i64,
        game_mode: i64,
        p1: LifeSettleSideInputs<'a>,
        p2: LifeSettleSideInputs<'a>,
    ) -> LifeSettleInputs<'a> {
        LifeSettleInputs {
            round: Some(round),
            game_mode: Some(game_mode),
            ranked_server_rules: false,
            winner_side: PlayerSide::P1,
            p1,
            p2,
        }
    }

    #[test]
    fn prop_base_damage_monotonicity_caps_and_modifiers() {
        let mut rng = LifeRng(0x11FE_5E77_1E01);
        for _ in 0..600 {
            let round = rng.i64_range(1, 25);
            let gap = rng.i64_range(0, 220);
            let fast = rng.bit(1, 3);
            let fate_21 = rng.bit(1, 3);
            let xm_2011 = rng.bit(1, 3);

            let d = cal_base_damage(round, gap, fast, fate_21, xm_2011);
            assert!(d >= 1, "base damage must stay positive: r={round} gap={gap}");
            // Monotone in hp_gap.
            let d_next = cal_base_damage(round, gap + 1, fast, fate_21, xm_2011);
            assert!(d_next >= d, "non-monotone in hp_gap at r={round} gap={gap}");
            // Large gap saturates once ceil((gap - 20) / 10) hits 2 + round / 2.
            let cap_gap = 20 + 10 * (2 + round / 2);
            assert_eq!(
                cal_base_damage(round, cap_gap, fast, fate_21, xm_2011),
                cal_base_damage(round, cap_gap + rng.i64_range(1, 500), fast, fate_21, xm_2011)
            );
            // Early round -1, fast *3/2, and winner reductions floored at 1.
            let plain = cal_base_damage(round, gap, false, false, false);
            assert_eq!(LifeSettleDetail::base_for_normal_round(round, gap), plain);
            assert_eq!(LifeSettleDetail::base_for_normal_round(round, -gap), plain);
            assert_eq!(
                cal_base_damage(round, gap, true, false, false),
                plain * 3 / 2
            );
            let scaled = if fast { plain * 3 / 2 } else { plain };
            let after_21 = if fate_21 { (scaled - 1).max(1) } else { scaled };
            let expected = if xm_2011 { (after_21 - 1).max(1) } else { after_21 };
            assert_eq!(d, expected);
            // Round 9 vs 10 discontinuity at small gap (<=20): +2 (round +1 and dropping -1).
            if gap <= 20 {
                assert_eq!(
                    cal_base_damage(10, gap, false, false, false)
                        - cal_base_damage(9, gap, false, false, false),
                    2
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ref_loser_outcome(
        base: i64,
        round: i64,
        l_mirror: bool,
        l_cini: i64,
        l_res: Option<i64>,
        l_talents: &[i64],
        l_temp: &BTreeMap<String, i64>,
        l_perms: &BTreeMap<String, i64>,
        l_flags: &BTreeMap<String, i64>,
        l_pre: i64,
        l_temp_life: i64,
    ) -> (i64, i64, Option<i64>, bool) {
        if l_mirror {
            return (base, l_temp_life, None, false);
        }
        let mut dmg = base;
        if l_cini > 0 && dmg > 0 {
            dmg = (dmg - l_cini).max(1);
        }
        if l_res == Some(84) && round >= 6 && dmg > 0 {
            dmg = (dmg - 2).max(1);
        }
        if l_talents.contains(&27) {
            dmg = dmg.min(20);
        }
        if l_talents.contains(&45) && dmg > 0 && dmg % 2 == 0 {
            dmg /= 2;
        }
        let res_immune = match l_res {
            Some(27) => temp_count(l_flags, 27) & 1 != 0,
            Some(106) => temp_count(l_flags, 106) & 2 != 0,
            _ => false,
        };
        if res_immune {
            return (0, l_temp_life, None, false);
        }
        let can_surv = l_pre > 0 && dmg >= l_temp_life;
        let surv = [7_i64, 65, 83, 154]
            .into_iter()
            .find(|&id| can_surv && l_talents.contains(&id) && temp_count(l_temp, id) > 0);
        let tyhs = temp_count(l_perms, BUFF_TIAN_YAN_HUA_SHEN) > 0 && can_surv;
        if surv.is_some() || tyhs {
            (l_temp_life - 1, 1, surv.or(Some(354)), false)
        } else if l_talents.contains(&105) && dmg >= 15 && temp_count(l_temp, 105) > 0 {
            (0, l_temp_life, None, true)
        } else {
            (dmg, l_temp_life - dmg, None, false)
        }
    }

    fn assert_settle_swap_symmetry(req: &LifeSettleInputs<'_>, out: &LifeSettleOutcome) {
        let mut swapped = req.clone();
        std::mem::swap(&mut swapped.p1, &mut swapped.p2);
        swapped.winner_side = match req.winner_side {
            PlayerSide::P1 => PlayerSide::P2,
            PlayerSide::P2 => PlayerSide::P1,
        };
        let out_swapped = settle_battle_life(&swapped).unwrap();
        assert_eq!(out_swapped.detail, out.detail);
        assert_eq!(out_swapped.dealt_signed, -out.dealt_signed);
        assert_eq!(
            out_swapped.final_life,
            FinalLife { p1: out.final_life.p2, p2: out.final_life.p1 }
        );
    }

    #[test]
    fn prop_settle_life_pipeline_priority_and_symmetry() {
        let mut rng = LifeRng(0x11FE_5E77_1E02);
        let survival_ids = [7_i64, 65, 83, 154];

        for trial in 0..700 {
            let round = rng.i64_range(1, 22);
            let game_mode = [2, 3, 17][rng.i64_range(0, 2) as usize];
            let ranked = rng.bit(1, 2);
            let winner_side = if rng.bit(1, 2) { PlayerSide::P1 } else { PlayerSide::P2 };
            let loser_hp = rng.i64_range(-40, 40);
            let hp_gap = rng.i64_range(0, 160);
            let winner_hp = loser_hp + hp_gap;

            let w_fate = if rng.bit(1, 4) { vec![21] } else { vec![] };
            let w_xm = if rng.bit(1, 4) { vec![2011] } else { vec![] };
            let mut w_talents = Vec::new();
            let mut w_temp = BTreeMap::new();
            if rng.bit(1, 3) {
                let sid = survival_ids[rng.i64_range(0, 3) as usize];
                w_talents.push(sid);
                if rng.bit(2, 3) { w_temp.insert(sid.to_string(), 1); }
            }
            let (w_pre, w_temp_life, w_mirror) =
                (rng.i64_range(0, 100), rng.i64_range(-20, 100), rng.bit(1, 6));

            let mut l_talents = Vec::new();
            let (mut l_temp, mut l_perms, mut l_flags) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
            if rng.bit(1, 3) { l_talents.push(27); }
            if rng.bit(1, 3) { l_talents.push(45); }
            if rng.bit(1, 3) {
                let sid = survival_ids[rng.i64_range(0, 3) as usize];
                l_talents.push(sid);
                if rng.bit(2, 3) { l_temp.insert(sid.to_string(), rng.i64_range(0, 2)); }
            }
            if rng.bit(1, 4) { l_perms.insert(BUFF_TIAN_YAN_HUA_SHEN.to_string(), 1); }
            if rng.bit(1, 3) {
                l_talents.push(105);
                if rng.bit(2, 3) { l_temp.insert("105".to_string(), rng.i64_range(0, 2)); }
            }
            let l_res = match rng.i64_range(0, 5) {
                0 => Some(84),
                1 => { l_flags.insert("27".to_string(), rng.i64_range(0, 3)); Some(27) }
                2 => { l_flags.insert("106".to_string(), rng.i64_range(0, 3)); Some(106) }
                _ => None,
            };
            let l_pre = if ranked && rng.bit(1, 5) { 0 } else { rng.i64_range(1, 100) };
            let (l_temp_life, l_mirror, l_cini) =
                (rng.i64_range(-20, 60), rng.bit(1, 6), rng.i64_range(0, 8));

            let empty = BTreeMap::new();
            let mut w_side = side(&w_talents, &w_temp, &w_fate, &w_xm, &empty, &empty);
            w_side.is_mirror = w_mirror;
            w_side.pre_battle_life = Some(w_pre);
            w_side.battle_end_temp_life = w_temp_life;
            w_side.battle_end_hp = winner_hp;

            let mut l_side = side(&l_talents, &l_temp, &[], &[], &l_perms, &l_flags);
            l_side.is_mirror = l_mirror;
            l_side.pre_battle_life = Some(l_pre);
            l_side.talent_resonance_id = l_res;
            l_side.battle_end_temp_life = l_temp_life;
            l_side.battle_end_hp = loser_hp;
            l_side.battle_end_ci_nian_qu = l_cini;

            let (p1, p2) = match winner_side {
                PlayerSide::P1 => (w_side.clone(), l_side.clone()),
                PlayerSide::P2 => (l_side.clone(), w_side.clone()),
            };
            let mut req = inputs(round, game_mode, p1, p2);
            req.ranked_server_rules = ranked;
            req.winner_side = winner_side;

            let out = settle_battle_life(&req).unwrap_or_else(|| panic!("trial {trial}: None"));
            let base = cal_base_damage(round, hp_gap, game_mode == GAME_MODE_FAST, !w_fate.is_empty(), !w_xm.is_empty());
            assert_eq!(out.detail.base_damage, base);

            let (exp_dealt, exp_loser_end, exp_surv, exp_js) = ref_loser_outcome(
                base, round, l_mirror, l_cini, l_res, &l_talents, &l_temp, &l_perms, &l_flags, l_pre, l_temp_life,
            );
            let w_revive = !w_mirror && w_pre > 0 && w_temp_life <= 0
                && survival_ids.iter().any(|&id| w_talents.contains(&id) && temp_count(&w_temp, id) > 0);
            let exp_winner_end = if w_revive { 1 } else { w_temp_life };

            assert_eq!((out.detail.survival_talent, out.detail.jiangsha_105), (exp_surv, exp_js), "trial {trial}");
            assert_eq!(out.detail.actual_dealt, if l_mirror { 0 } else { exp_dealt }, "trial {trial}");
            let (exp_p1, exp_p2, exp_signed) = match winner_side {
                PlayerSide::P1 => (exp_winner_end, exp_loser_end, exp_dealt),
                PlayerSide::P2 => (exp_loser_end, exp_winner_end, -exp_dealt),
            };
            assert_eq!(out.final_life, FinalLife { p1: exp_p1, p2: exp_p2 }, "trial {trial}");
            assert_eq!(out.dealt_signed, exp_signed, "trial {trial}");
            if l_pre == 0 { assert_eq!(out.detail.survival_talent, None); }
            assert_settle_swap_symmetry(&req, &out);
        }
    }

    #[test]
    fn prop_settle_life_fail_closed_domains() {
        let mut rng = LifeRng(0x11FE_5E77_1E03);
        let empty = BTreeMap::new();
        let unsupported_modes = [11, 13, 14, 16, 121];
        for _ in 0..120 {
            let round = rng.i64_range(1, 20);
            let mut p1 = side(&[], &empty, &[], &[], &empty, &empty);
            let mut p2 = side(&[], &empty, &[], &[], &empty, &empty);
            p1.battle_end_hp = rng.i64_range(20, 100);
            p2.battle_end_hp = rng.i64_range(-20, 19);

            // Unsupported game modes.
            let bad_mode = unsupported_modes[rng.i64_range(0, 4) as usize];
            assert!(settle_battle_life(&inputs(round, bad_mode, p1.clone(), p2.clone())).is_none());

            // Missing round / mode / pre_battle_life.
            let mut req = inputs(round, 2, p1.clone(), p2.clone());
            req.round = None;
            assert!(settle_battle_life(&req).is_none());
            req.round = Some(round);
            req.game_mode = None;
            assert!(settle_battle_life(&req).is_none());
            req.game_mode = Some(2);
            req.p1.pre_battle_life = None;
            assert!(settle_battle_life(&req).is_none());
            req.p1.pre_battle_life = Some(100);
            req.p2.pre_battle_life = None;
            assert!(settle_battle_life(&req).is_none());

            // Negative or non-ranked zero pre_battle_life on loser.
            req.p2.pre_battle_life = Some(-rng.i64_range(1, 20));
            assert!(settle_battle_life(&req).is_none());
            req.p2.pre_battle_life = Some(0);
            req.ranked_server_rules = false;
            assert!(settle_battle_life(&req).is_none());

            // Negative HP gap (winner HP < loser HP).
            let mut neg_gap = inputs(round, 2, p1.clone(), p2.clone());
            neg_gap.p1.battle_end_hp = neg_gap.p2.battle_end_hp - rng.i64_range(1, 30);
            assert!(settle_battle_life(&neg_gap).is_none());

            // Unmodeled permanent buffs (10030, 20040) and missing resonance 27/106 flags.
            for buff in [BUFF_SHI_TAN_ZHI_JUAN, BUFF_ZHAN_BAI_SHAO_KOU] {
                let mut perms = BTreeMap::new();
                perms.insert(buff.to_string(), rng.i64_range(1, 5));
                let mut l = p2.clone();
                l.permanent_buff_temp_datas = &perms;
                assert!(settle_battle_life(&inputs(round, 2, p1.clone(), l)).is_none());
            }
            for res_id in [27, 106] {
                let mut l = p2.clone();
                l.talent_resonance_id = Some(res_id);
                assert!(settle_battle_life(&inputs(round, 2, p1.clone(), l)).is_none());
            }
        }
    }

    #[test]
    fn survival_talent_recovers_negative_temp_life_loser() {
        // Mirror case pa_f2a56505: p2 starts at life=6, PanGuFu
        // deducts 20 to tempLife=-14, talent 65 triggers ShowDeathDamage ->
        // finalLife.p2=1 and dealt = -14 - 1 = -15.
        let t = BTreeMap::new();
        let mut tt = BTreeMap::new();
        tt.insert("65".to_string(), 1);
        let mut p1 = side(&[], &t, &[], &[], &t, &t);
        let mut p2 = side(&[65], &tt, &[], &[], &t, &t);
        p1.pre_battle_life = Some(40);
        p1.battle_end_temp_life = 40;
        p1.battle_end_hp = 119;
        p2.pre_battle_life = Some(6);
        p2.battle_end_temp_life = -14;
        p2.battle_end_hp = 0;
        let out = settle_battle_life(&inputs(18, 3, p1, p2)).unwrap();
        assert_eq!(out.final_life, FinalLife { p1: 40, p2: 1 });
        assert_eq!(out.dealt_signed, -15);
        assert_eq!(out.detail.survival_talent, Some(65));
    }

    #[test]
    fn winner_negative_temp_life_triggers_survival_via_show_death_damage_zero() {
        // Mirror case pa_384a1c27 + BattleCharacter-8342:
        // winner p1 drops to tempLife=-16 in battle with talent 65 active ->
        // OnBattleWin calls ShowDeathDamage(0) -> finalLife.p1=1 while loser
        // p2 still takes normal battle lifeDamage.
        let t = BTreeMap::new();
        let mut tt = BTreeMap::new();
        tt.insert("65".to_string(), 1);
        let mut p1 = side(&[65], &tt, &[], &[], &t, &t);
        let mut p2 = side(&[], &t, &[], &[], &t, &t);
        p1.pre_battle_life = Some(44);
        p1.battle_end_temp_life = -16;
        p1.battle_end_hp = -2;
        p2.pre_battle_life = Some(44);
        p2.battle_end_temp_life = 44;
        p2.battle_end_hp = -32;
        let out = settle_battle_life(&inputs(15, 3, p1, p2.clone())).unwrap();
        assert_eq!(out.final_life, FinalLife { p1: 1, p2: 23 });
        assert_eq!(out.dealt_signed, 21);
        assert_eq!(out.detail.winner_survival_talent, Some(65));

        let mut p1_plain = side(&[], &t, &[], &[], &t, &t);
        p1_plain.pre_battle_life = Some(44);
        p1_plain.battle_end_temp_life = -16;
        p1_plain.battle_end_hp = -2;
        let out_plain = settle_battle_life(&inputs(15, 3, p1_plain, p2)).unwrap();
        assert_eq!(out_plain.final_life, FinalLife { p1: -16, p2: 23 });
        assert_eq!(out_plain.dealt_signed, 21);
        assert_eq!(out_plain.detail.winner_survival_talent, None);
    }
}
