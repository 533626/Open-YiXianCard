use super::super::{diverge, subset_sum_mask, Divergence};
use super::XianMoTracker;

impl XianMoTracker {
    /// Within-round life step, tables mode: a non-empty subset of the
    /// same-round pending deltas (use costs with floor-at-1, 22001-class
    /// refine-heal units, same-round talent picks via the same
    /// `immediate_life_delta` the env model uses) must sum to the step
    /// exactly. Single-frame combined landings (p9-turkey R3: 22001 -2
    /// cost + 4 heal in one +2 step) need the subset search. Floors are
    /// computed per cost against step-start life (combined-floor corners
    /// unobserved in P3). Without tables, the legacy post-pick band
    /// applies instead (documented approximation).
    /// Talent pick immediate delta at step-start life: raw template delta
    /// (4002-halved) with the written floor-at-1 applied to costs (14/15
    /// descs write 最低减到1, 31 silent; live demos 10059 5→1, 30059 1→1).
    fn floored_talent_delta(
        table: &crate::talents::TalentTable,
        held_4002: bool,
        picked: i64,
        before: i64,
    ) -> i64 {
        let raw = crate::talents::immediate_life_delta(table, picked);
        let d = crate::talents::halve_cost_for_fate_4002(table, held_4002, picked, raw);
        if d < 0 {
            -(before - (before + d).max(1))
        } else {
            d
        }
    }

    pub(in super::super) fn match_within_round_life(
        &mut self,
        index: usize,
        round: u32,
        before: i64,
        after: i64,
        talent_pending: &mut Vec<(u32, i64, usize)>,
    ) -> Result<(), Divergence> {
        let delta = after - before;
        if delta == 0 {
            if let Some(table) = self.talents.as_ref() {
                let held_4002 = self.ever_held.contains(&4002);
                talent_pending.retain(|(r, picked, _)| {
                    if *r != round {
                        return true;
                    }
                    Self::floored_talent_delta(table, held_4002, *picked, before) != 0
                });
            }
            return Ok(());
        }
        if self.xianmo.is_some() && self.talents.is_some() {
            let mut cands: Vec<(u8, usize, i64)> = Vec::new();
            for (i, (_, r, sid, ordinal)) in self.pending_costs.iter().enumerate() {
                if *r != round {
                    continue;
                }
                let cost = self
                    .xianmo
                    .as_ref()
                    .and_then(|t| t.use_life_cost(*sid))
                    .expect("pending cost has a cost template");
                let raw = cost.base + cost.extra_per_use * (ordinal - 1);
                let drop = if cost.floor_one {
                    before - (before - raw).max(1)
                } else {
                    raw
                };
                cands.push((0, i, -drop));
            }
            for (i, (r, amount)) in self.pending_grants.iter().enumerate() {
                if *r == round {
                    cands.push((3, i, *amount));
                }
            }
            for (i, (r, add, floor)) in self.pending_floor_grants.iter().enumerate() {
                if *r == round {
                    cands.push((4, i, (*add).max(floor - before)));
                }
            }
            for (i, (r, picked, _)) in talent_pending.iter().enumerate() {
                if *r != round {
                    continue;
                }
                let d = self.talents.as_ref().map(|t| {
                    Self::floored_talent_delta(
                        t,
                        self.ever_held.contains(&4002),
                        *picked,
                        before,
                    )
                });
                if let Some(d) = d {
                    if d != 0 {
                        cands.push((2, i, d));
                    }
                }
            }
            for (i, (r, left, amt)) in self.pending_heals.iter().enumerate() {
                if *r == round {
                    for _ in 0..(*left).max(0) {
                        cands.push((1, i, *amt));
                    }
                }
            }
            if let Some(mask) =
                subset_sum_mask(&cands.iter().map(|(_, _, d)| *d).collect::<Vec<_>>(), delta)
            {
                let mut costs = Vec::new();
                let mut talents = Vec::new();
                let mut grants = Vec::new();
                let mut floor_grants = Vec::new();
                for (j, (kind, pos, _)) in cands.iter().enumerate() {
                    if mask & (1 << j) != 0 {
                        match kind {
                            0 => costs.push(*pos),
                            2 => talents.push(*pos),
                            3 => grants.push(*pos),
                            4 => floor_grants.push(*pos),
                            _ => {}
                        }
                    }
                }
                for i in costs.into_iter().rev() {
                    self.pending_costs.remove(i);
                }
                for i in grants.into_iter().rev() {
                    self.pending_grants.remove(i);
                }
                for i in floor_grants.into_iter().rev() {
                    self.pending_floor_grants.remove(i);
                }
                let mut used_units: std::collections::BTreeMap<usize, i64> =
                    std::collections::BTreeMap::new();
                for (j, (kind, pos, _)) in cands.iter().enumerate() {
                    if *kind == 1 && mask & (1 << j) != 0 {
                        *used_units.entry(*pos).or_insert(0) += 1;
                    }
                }
                let mut used_units: Vec<(usize, i64)> = used_units.into_iter().collect();
                used_units.sort_unstable_by_key(|(i, _)| std::cmp::Reverse(*i));
                for (i, n) in used_units {
                    self.pending_heals[i].1 -= n;
                    if self.pending_heals[i].1 <= 0 {
                        self.pending_heals.remove(i);
                    }
                }
                for i in talents.into_iter().rev() {
                    talent_pending.remove(i);
                }
                return Ok(());
            }
            return diverge(index, "life", before, after);
        }
        if !talent_pending.is_empty() && (-20..=20).contains(&delta) {
            talent_pending.clear();
            return Ok(());
        }
        diverge(index, "life", before, after)
    }

    /// Post-battle gap, tables mode: `heal - sum(unconsumed talent deltas
    /// from rounds <= battled) - sum(landing grants)` must sit in the
    /// requested residual band. Complete 19001 evidence requires zero residual.
    /// Consumes the counted picks and grants.
    pub(in super::super) fn match_post_battle_heal(
        battled_round: u32,
        heal: i64,
        max_unmodeled_heal: i64,
        talent_pending: &mut Vec<(u32, i64, usize)>,
        talents: Option<&crate::talents::TalentTable>,
        grants: &mut Vec<(u32, i64)>,
        floor_grants: &mut Vec<(u32, i64, i64)>,
        base_life: i64,
    ) -> Result<(), Divergence> {
        if let Some(table) = talents {
            let mut sum = 0;
            let mut keep = Vec::new();
            for (r, picked, idx) in talent_pending.drain(..) {
                if r <= battled_round {
                    sum += crate::talents::immediate_life_delta(table, picked);
                } else {
                    keep.push((r, picked, idx));
                }
            }
            *talent_pending = keep;
            let mut gsum: i64 = grants.iter().map(|(_, a)| *a).sum();
            grants.clear();
            for (_, add, floor) in floor_grants.drain(..) {
                gsum += add.max(floor - base_life);
            }
            if !(0..=max_unmodeled_heal).contains(&(heal - sum - gsum)) {
                return diverge(
                    0,
                    "life",
                    format!("talent {sum} + grant {gsum} + heal 0..={max_unmodeled_heal}"),
                    heal,
                );
            }
            return Ok(());
        }
        let max_heal = if talent_pending.is_empty() { 5 } else { 20 };
        talent_pending.clear();
        if !(0..=max_heal).contains(&heal) {
            return diverge(0, "life", format!("base + heal 0..={max_heal}"), heal);
        }
        Ok(())
    }
}
