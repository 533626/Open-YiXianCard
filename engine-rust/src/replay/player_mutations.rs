//! ReplayPlayer deck selection and queue mutations.

use super::support::{basic_attack_card, is_pu_tong_gong_ji_base_id, normalized_base_id};
use super::{DrawnCard, ReplayPlayer};

impl ReplayPlayer {
    fn shift_next_non_skip(
        &mut self,
        skipped: &mut Vec<usize>,
        active: usize,
        last_break: usize,
        steps: &mut usize,
        max_steps: usize,
    ) -> Result<usize, Option<usize>> {
        // BattleCharacter.ShiftCard:8479-8497 — pop queue head, filtering skip=true
        // (used sustain/consume) via Push+Shift. Each filtered skip counts toward
        // fallback (skipped len - last_break >= active → basic attack).
        // Each pop counts toward max_draw_steps (Duan progress).
        // Ok(slot) = next non-skip, Err(Some(fallback_slot)) = fallback basic,
        // Err(None) = steps exhausted or empty queue.
        loop {
            if *steps >= max_steps {
                return Err(None);
            }
            if self.deck.queue.is_empty() {
                return Err(None);
            }
            let slot = self.deck.queue.remove(0);
            *steps += 1;
            let is_skipped = self.deck.slots.get(slot).is_some_and(|s| s.skipped);
            if !is_skipped {
                return Ok(slot);
            }
            skipped.push(slot);
            self.deck.queue.push(slot);
            if skipped.len().saturating_sub(last_break) >= active {
                return Err(Some(slot));
            }
        }
    }

    pub(super) fn draw_next_card(
        &mut self,
        nameless_white_deer_skip_limit: i64,
    ) -> Option<DrawnCard> {
        // BattleExecuter.cs:1895-2048 outer while(flag) + inner whiles, current build.
        // Order: Duan → KeYin(99000214) → MengEJie → FS398 → 7116 → 5010 →
        // 9000015 → 202 → 350 → 11000017(ignored) → XingYiTiao(if+inner) →
        // DongZhu(while) → ShunYing(ignored).
        // Each inner while skips consecutive applicable slots without re-checking
        // earlier mechanisms in the same outer iteration; after all mechanisms,
        // outer repeats from the top if any skip occurred (flag).
        // XingYiTiao inner while skips non-stars with opening, then clears the
        // entire buff in the same outer iteration, before DongZhu (:1991-2013).
        // DongZhu inner while skips consecutive fate grids with opening, 1 per skip.
        // Anchors (all four require outer-loop, not single-loop fixed order):
        // - pa_f7c24edd #7 (consecutive fate 4→2, both openings):
        //   fate inner-while wins for grid3→grid4 without 7116 interleaving.
        // - pa_6cabbdea [7] (isolated overlap grid4, fate stays 4,
        //   no opening, anima 1 vs 2): 7116 before fate for isolated grid.
        // - pa_a66ce89f [7] (starting at star grid4 with jump,
        //   7116→jump→star): 7116 before jump in same iteration, jump preserved.
        // - pa_45faec9d [4] (jump landing on grid4 star, then 7116,
        //   jump cleared): jump landing clears before next outer iteration's 7116.
        let active_slot_count = self.deck.queue.len();
        if active_slot_count == 0 {
            return None;
        }
        let mut skipped_slot_indices = Vec::new();
        let mut skipped_opening_slot_indices = Vec::new();
        let mut fate_398_skipped_fifth_grid = false;
        // 每次星弈断消耗一层都是有限进展，允许 ShiftCard 再绕过已离场的牌。
        // 只有自上次消耗以来整圈都无法取牌，才可退化为普通攻击。
        let mut last_break_progress = 0usize;
        let max_draw_steps = active_slot_count
            .saturating_mul((self.astrology.star_chess_break.max(0) as usize).saturating_add(1));
        let mut steps: usize = 0;
        let mut current = match self.shift_next_non_skip(
            &mut skipped_slot_indices,
            active_slot_count,
            last_break_progress,
            &mut steps,
            max_draw_steps,
        ) {
            Ok(slot) => slot,
            Err(Some(fallback_slot)) => {
                return Some(DrawnCard {
                    source_slot: fallback_slot,
                    card: basic_attack_card().into(),
                    fallback_basic_attack: true,
                    skipped_slots: skipped_slot_indices,
                    skipped_opening_slots: skipped_opening_slot_indices,
                    fate_398_skipped_fifth_grid,
                });
            }
            Err(None) => return None,
        };
        loop {
            let mut flag = false;
            // XingYi_Duan while (:1898-1903).
            while self.astrology.star_chess_break > 0 {
                self.astrology.star_chess_break = (self.astrology.star_chess_break - 1).max(0);
                skipped_slot_indices.push(current);
                last_break_progress = skipped_slot_indices.len();
                self.deck.queue.push(current);
                flag = true;
                match self.shift_next_non_skip(
                    &mut skipped_slot_indices,
                    active_slot_count,
                    last_break_progress,
                    &mut steps,
                    max_draw_steps,
                ) {
                    Ok(slot) => current = slot,
                    Err(Some(fallback_slot)) => {
                        return Some(DrawnCard {
                            source_slot: fallback_slot,
                            card: basic_attack_card().into(),
                            fallback_basic_attack: true,
                            skipped_slots: skipped_slot_indices,
                            skipped_opening_slots: skipped_opening_slot_indices,
                            fate_398_skipped_fifth_grid,
                        });
                    }
                    Err(None) => return None,
                }
            }
            // KeYin 99000214 (nameless white deer) while (:1932-1936), before MengEJie.
            // Decompiled order restored (was last, after 7116); no oracle yet hits
            // KeYin+other overlap, faithful order is fail-closed for future.
            while nameless_white_deer_skip_limit > 0
                && (current as i64) < nameless_white_deer_skip_limit
                && self.deck.slots.get(current).is_some_and(|slot| {
                    slot.card
                        .card_type
                        .as_ref()
                        .is_some_and(|card_type| card_type.value == super::CARD_TYPE_SUSTAIN)
                })
            {
                skipped_slot_indices.push(current);
                self.deck.queue.push(current);
                flag = true;
                if skipped_slot_indices
                    .len()
                    .saturating_sub(last_break_progress)
                    >= active_slot_count
                {
                    return Some(DrawnCard {
                        source_slot: current,
                        card: basic_attack_card().into(),
                        fallback_basic_attack: true,
                        skipped_slots: skipped_slot_indices,
                        skipped_opening_slots: skipped_opening_slot_indices,
                        fate_398_skipped_fifth_grid,
                    });
                }
                match self.shift_next_non_skip(
                    &mut skipped_slot_indices,
                    active_slot_count,
                    last_break_progress,
                    &mut steps,
                    max_draw_steps,
                ) {
                    Ok(slot) => current = slot,
                    Err(Some(fallback_slot)) => {
                        return Some(DrawnCard {
                            source_slot: fallback_slot,
                            card: basic_attack_card().into(),
                            fallback_basic_attack: true,
                            skipped_slots: skipped_slot_indices,
                            skipped_opening_slots: skipped_opening_slot_indices,
                            fate_398_skipped_fifth_grid,
                        });
                    }
                    Err(None) => return None,
                }
            }
            // MengEJie (calamity) while (:1937-1942).
            while (self.dream_mirage.calamity_skip_mask & (1_i64 << current)) != 0 {
                self.dream_mirage.calamity_skip_mask &= !(1_i64 << current);
                skipped_slot_indices.push(current);
                self.deck.queue.push(current);
                flag = true;
                if skipped_slot_indices
                    .len()
                    .saturating_sub(last_break_progress)
                    >= active_slot_count
                {
                    return Some(DrawnCard {
                        source_slot: current,
                        card: basic_attack_card().into(),
                        fallback_basic_attack: true,
                        skipped_slots: skipped_slot_indices,
                        skipped_opening_slots: skipped_opening_slot_indices,
                        fate_398_skipped_fifth_grid,
                    });
                }
                match self.shift_next_non_skip(
                    &mut skipped_slot_indices,
                    active_slot_count,
                    last_break_progress,
                    &mut steps,
                    max_draw_steps,
                ) {
                    Ok(slot) => current = slot,
                    Err(Some(fallback_slot)) => {
                        return Some(DrawnCard {
                            source_slot: fallback_slot,
                            card: basic_attack_card().into(),
                            fallback_basic_attack: true,
                            skipped_slots: skipped_slot_indices,
                            skipped_opening_slots: skipped_opening_slot_indices,
                            fate_398_skipped_fifth_grid,
                        });
                    }
                    Err(None) => return None,
                }
            }
            // FS398 while (:1943-1951). HP+5 for star deferred to flow.rs via flag.
            while current == 4
                && self.identity.fate_strategies.contains(&398)
                && self
                    .identity
                    .fate_strategy_temp_datas
                    .get("398")
                    .copied()
                    .unwrap_or(0)
                    == 0
            {
                fate_398_skipped_fifth_grid = true;
                skipped_slot_indices.push(current);
                self.deck.queue.push(current);
                flag = true;
                if skipped_slot_indices
                    .len()
                    .saturating_sub(last_break_progress)
                    >= active_slot_count
                {
                    return Some(DrawnCard {
                        source_slot: current,
                        card: basic_attack_card().into(),
                        fallback_basic_attack: true,
                        skipped_slots: skipped_slot_indices,
                        skipped_opening_slots: skipped_opening_slot_indices,
                        fate_398_skipped_fifth_grid,
                    });
                }
                match self.shift_next_non_skip(
                    &mut skipped_slot_indices,
                    active_slot_count,
                    last_break_progress,
                    &mut steps,
                    max_draw_steps,
                ) {
                    Ok(slot) => current = slot,
                    Err(Some(fallback_slot)) => {
                        return Some(DrawnCard {
                            source_slot: fallback_slot,
                            card: basic_attack_card().into(),
                            fallback_basic_attack: true,
                            skipped_slots: skipped_slot_indices,
                            skipped_opening_slots: skipped_opening_slot_indices,
                            fate_398_skipped_fifth_grid,
                        });
                    }
                    Err(None) => return None,
                }
            }
            // 7116 while (:1952-1961), before 5010/spirit/jump/fate (decompiled).
            // Restored from after-fate (which broke ed491 isolated overlap).
            // Consecutive fate grids still fate-win via DongZhu inner-while batching.
            while current == 4 && self.xian_mo_switch_active(7116) {
                let is_star_chess = self
                    .deck
                    .slots
                    .get(current)
                    .is_some_and(|slot| slot.card.name.contains("星弈"));
                if is_star_chess {
                    self.fate.skip_hp_deltas.push(6);
                }
                skipped_slot_indices.push(current);
                self.deck.queue.push(current);
                flag = true;
                if skipped_slot_indices
                    .len()
                    .saturating_sub(last_break_progress)
                    >= active_slot_count
                {
                    return Some(DrawnCard {
                        source_slot: current,
                        card: basic_attack_card().into(),
                        fallback_basic_attack: true,
                        skipped_slots: skipped_slot_indices,
                        skipped_opening_slots: skipped_opening_slot_indices,
                        fate_398_skipped_fifth_grid,
                    });
                }
                match self.shift_next_non_skip(
                    &mut skipped_slot_indices,
                    active_slot_count,
                    last_break_progress,
                    &mut steps,
                    max_draw_steps,
                ) {
                    Ok(slot) => current = slot,
                    Err(Some(fallback_slot)) => {
                        return Some(DrawnCard {
                            source_slot: fallback_slot,
                            card: basic_attack_card().into(),
                            fallback_basic_attack: true,
                            skipped_slots: skipped_slot_indices,
                            skipped_opening_slots: skipped_opening_slot_indices,
                            fate_398_skipped_fifth_grid,
                        });
                    }
                    Err(None) => return None,
                }
            }
            // 5010 while (:1962-1966).
            while current >= 5
                && self.xian_mo_switch_active(5010)
                && self
                    .deck
                    .slots
                    .get(current)
                    .is_some_and(|slot| !is_pu_tong_gong_ji_base_id(normalized_base_id(&slot.card)))
            {
                skipped_slot_indices.push(current);
                self.deck.queue.push(current);
                flag = true;
                if skipped_slot_indices
                    .len()
                    .saturating_sub(last_break_progress)
                    >= active_slot_count
                {
                    return Some(DrawnCard {
                        source_slot: current,
                        card: basic_attack_card().into(),
                        fallback_basic_attack: true,
                        skipped_slots: skipped_slot_indices,
                        skipped_opening_slots: skipped_opening_slot_indices,
                        fate_398_skipped_fifth_grid,
                    });
                }
                match self.shift_next_non_skip(
                    &mut skipped_slot_indices,
                    active_slot_count,
                    last_break_progress,
                    &mut steps,
                    max_draw_steps,
                ) {
                    Ok(slot) => current = slot,
                    Err(Some(fallback_slot)) => {
                        return Some(DrawnCard {
                            source_slot: fallback_slot,
                            card: basic_attack_card().into(),
                            fallback_basic_attack: true,
                            skipped_slots: skipped_slot_indices,
                            skipped_opening_slots: skipped_opening_slot_indices,
                            fate_398_skipped_fifth_grid,
                        });
                    }
                    Err(None) => return None,
                }
            }
            // 9000015 while (:1967-1972, hadUsed gate).
            while self.deck.slots.get(current).is_some_and(|slot| {
                normalized_base_id(&slot.card) == 9_000_015
                    && current + 2 >= active_slot_count
                    && !slot.used
            }) {
                if let Some(slot) = self.deck.slots.get_mut(current) {
                    slot.used = true;
                }
                skipped_slot_indices.push(current);
                self.deck.queue.push(current);
                flag = true;
                if skipped_slot_indices
                    .len()
                    .saturating_sub(last_break_progress)
                    >= active_slot_count
                {
                    return Some(DrawnCard {
                        source_slot: current,
                        card: basic_attack_card().into(),
                        fallback_basic_attack: true,
                        skipped_slots: skipped_slot_indices,
                        skipped_opening_slots: skipped_opening_slot_indices,
                        fate_398_skipped_fifth_grid,
                    });
                }
                match self.shift_next_non_skip(
                    &mut skipped_slot_indices,
                    active_slot_count,
                    last_break_progress,
                    &mut steps,
                    max_draw_steps,
                ) {
                    Ok(slot) => current = slot,
                    Err(Some(fallback_slot)) => {
                        return Some(DrawnCard {
                            source_slot: fallback_slot,
                            card: basic_attack_card().into(),
                            fallback_basic_attack: true,
                            skipped_slots: skipped_slot_indices,
                            skipped_opening_slots: skipped_opening_slot_indices,
                            fate_398_skipped_fifth_grid,
                        });
                    }
                    Err(None) => return None,
                }
            }
            // 202 while (:1973-1978, no hadUsed gate).
            while self.deck.slots.get(current).is_some_and(|slot| {
                normalized_base_id(&slot.card) == 202 && current + 1 >= active_slot_count
            }) {
                if let Some(slot) = self.deck.slots.get_mut(current) {
                    slot.used = true;
                }
                skipped_slot_indices.push(current);
                self.deck.queue.push(current);
                flag = true;
                if skipped_slot_indices
                    .len()
                    .saturating_sub(last_break_progress)
                    >= active_slot_count
                {
                    return Some(DrawnCard {
                        source_slot: current,
                        card: basic_attack_card().into(),
                        fallback_basic_attack: true,
                        skipped_slots: skipped_slot_indices,
                        skipped_opening_slots: skipped_opening_slot_indices,
                        fate_398_skipped_fifth_grid,
                    });
                }
                match self.shift_next_non_skip(
                    &mut skipped_slot_indices,
                    active_slot_count,
                    last_break_progress,
                    &mut steps,
                    max_draw_steps,
                ) {
                    Ok(slot) => current = slot,
                    Err(Some(fallback_slot)) => {
                        return Some(DrawnCard {
                            source_slot: fallback_slot,
                            card: basic_attack_card().into(),
                            fallback_basic_attack: true,
                            skipped_slots: skipped_slot_indices,
                            skipped_opening_slots: skipped_opening_slot_indices,
                            fate_398_skipped_fifth_grid,
                        });
                    }
                    Err(None) => return None,
                }
            }
            // 350 while (:1979-1984, hadUsed gate).
            while self.deck.slots.get(current).is_some_and(|slot| {
                normalized_base_id(&slot.card) == 350
                    && current + 2 >= active_slot_count
                    && !slot.used
            }) {
                if let Some(slot) = self.deck.slots.get_mut(current) {
                    slot.used = true;
                }
                skipped_slot_indices.push(current);
                self.deck.queue.push(current);
                flag = true;
                if skipped_slot_indices
                    .len()
                    .saturating_sub(last_break_progress)
                    >= active_slot_count
                {
                    return Some(DrawnCard {
                        source_slot: current,
                        card: basic_attack_card().into(),
                        fallback_basic_attack: true,
                        skipped_slots: skipped_slot_indices,
                        skipped_opening_slots: skipped_opening_slot_indices,
                        fate_398_skipped_fifth_grid,
                    });
                }
                match self.shift_next_non_skip(
                    &mut skipped_slot_indices,
                    active_slot_count,
                    last_break_progress,
                    &mut steps,
                    max_draw_steps,
                ) {
                    Ok(slot) => current = slot,
                    Err(Some(fallback_slot)) => {
                        return Some(DrawnCard {
                            source_slot: fallback_slot,
                            card: basic_attack_card().into(),
                            fallback_basic_attack: true,
                            skipped_slots: skipped_slot_indices,
                            skipped_opening_slots: skipped_opening_slot_indices,
                            fate_398_skipped_fifth_grid,
                        });
                    }
                    Err(None) => return None,
                }
            }
            // 11000017 while (:1985-1990) not implemented (no fixture hits it).
            // XingYiTiao if + inner while (:1991-2013): skip non-stars with opening,
            // then clear entire buff in same outer iteration, before DongZhu.
            // Only XingYiTiao/DongZhu trigger opening (SkipCardAnim never does).
            if self.ronghui.star_chess_jump > 0 {
                while self
                    .deck
                    .slots
                    .get(current)
                    .is_some_and(|slot| !slot.card.name.contains("星弈"))
                {
                    skipped_slot_indices.push(current);
                    skipped_opening_slot_indices.push(current);
                    self.deck.queue.push(current);
                    flag = true;
                    if skipped_slot_indices
                        .len()
                        .saturating_sub(last_break_progress)
                        >= active_slot_count
                    {
                        return Some(DrawnCard {
                            source_slot: current,
                            card: basic_attack_card().into(),
                            fallback_basic_attack: true,
                            skipped_slots: skipped_slot_indices,
                            skipped_opening_slots: skipped_opening_slot_indices,
                            fate_398_skipped_fifth_grid,
                        });
                    }
                    match self.shift_next_non_skip(
                        &mut skipped_slot_indices,
                        active_slot_count,
                        last_break_progress,
                        &mut steps,
                        max_draw_steps,
                    ) {
                        Ok(slot) => current = slot,
                        Err(Some(fallback_slot)) => {
                            return Some(DrawnCard {
                                source_slot: fallback_slot,
                                card: basic_attack_card().into(),
                                fallback_basic_attack: true,
                                skipped_slots: skipped_slot_indices,
                                skipped_opening_slots: skipped_opening_slot_indices,
                                fate_398_skipped_fifth_grid,
                            });
                        }
                        Err(None) => return None,
                    }
                }
                let jump_value = self.ronghui.star_chess_jump;
                self.ronghui.star_chess_jump = (self.ronghui.star_chess_jump - jump_value).max(0);
            }
            // DongZhu (fate-cycle) while (:2014-2030): consecutive fate grids with
            // opening, 1 per skip. Inner-while batching preserves fc621a 4→2.
            while self.should_fate_cycle_skip(current) {
                self.fate.fate_cycle = (self.fate.fate_cycle - 1).max(0);
                skipped_slot_indices.push(current);
                skipped_opening_slot_indices.push(current);
                self.deck.queue.push(current);
                flag = true;
                if skipped_slot_indices
                    .len()
                    .saturating_sub(last_break_progress)
                    >= active_slot_count
                {
                    return Some(DrawnCard {
                        source_slot: current,
                        card: basic_attack_card().into(),
                        fallback_basic_attack: true,
                        skipped_slots: skipped_slot_indices,
                        skipped_opening_slots: skipped_opening_slot_indices,
                        fate_398_skipped_fifth_grid,
                    });
                }
                match self.shift_next_non_skip(
                    &mut skipped_slot_indices,
                    active_slot_count,
                    last_break_progress,
                    &mut steps,
                    max_draw_steps,
                ) {
                    Ok(slot) => current = slot,
                    Err(Some(fallback_slot)) => {
                        return Some(DrawnCard {
                            source_slot: fallback_slot,
                            card: basic_attack_card().into(),
                            fallback_basic_attack: true,
                            skipped_slots: skipped_slot_indices,
                            skipped_opening_slots: skipped_opening_slot_indices,
                            fate_398_skipped_fifth_grid,
                        });
                    }
                    Err(None) => return None,
                }
            }
            // ShunYingJi while (:2031-2047) not implemented (no fixture hits it).
            if !flag {
                let card = self.deck.slots[current].card.clone();
                return Some(DrawnCard {
                    source_slot: current,
                    card,
                    fallback_basic_attack: false,
                    skipped_slots: skipped_slot_indices,
                    skipped_opening_slots: skipped_opening_slot_indices,
                    fate_398_skipped_fifth_grid,
                });
            }
            // Outer repeats without extra pop (current already shifted); steps
            // bound pops inside shift_next_non_skip, no extra check here.
        }
    }

    pub(super) fn peek_unskipped_next_slot(
        &self,
        nameless_white_deer_skip_limit: i64,
    ) -> Option<usize> {
        let active_slot_count = self.deck.queue.len();
        // Ordinary exhausted slots rotate to the tail without opening effects.
        // The first remaining slot still goes through every special skip check.
        let &source_slot = self.deck.queue.iter().find(|&&i| {
            self.deck.slots.get(i).is_none_or(|slot| !slot.skipped)
        })?;
        let slot = self.deck.slots.get(source_slot)?;
        let base_id = normalized_base_id(&slot.card);
        let simple =
            self.astrology.star_chess_break <= 0
                && !(matches!(base_id, 350 | 9_000_015)
                    && source_slot + 2 >= active_slot_count
                    && !slot.used)
                && (self.dream_mirage.calamity_skip_mask & (1_i64 << source_slot)) == 0
                && !(base_id == 202 && source_slot + 1 >= active_slot_count)
                && !(source_slot == 4 && self.identity.fate_strategies.contains(&398))
                && !(source_slot == 4 && self.xian_mo_switch_active(7116))
                && !(source_slot >= 5 && self.xian_mo_switch_active(5010))
                && !(self.fate.fate_cycle > 0
                    && self.fate.fate_cycle_slots.iter().any(|&cycle_slot| {
                        cycle_slot > 0 && cycle_slot == (source_slot + 1) as i64
                    }))
                && self.ronghui.star_chess_jump <= 0
                && !(nameless_white_deer_skip_limit > 0
                    && (source_slot as i64) < nameless_white_deer_skip_limit
                    && slot
                        .card
                        .card_type
                        .as_ref()
                        .is_some_and(|card_type| card_type.value == super::CARD_TYPE_SUSTAIN));
        simple.then_some(source_slot)
    }

    fn should_fate_cycle_skip(&mut self, source_slot: usize) -> bool {
        if self.fate.fate_cycle <= 0 {
            return false;
        }
        let slot_index = (source_slot + 1) as i64;
        self.fate
            .fate_cycle_slots
            .iter()
            .copied()
            .any(|slot| slot > 0 && slot == slot_index)
    }

    pub(super) fn complete_drawn_card(&mut self, drawn: &DrawnCard, skipped: bool) {
        if let Some(slot) = self.deck.slots.get_mut(drawn.source_slot) {
            if drawn.fallback_basic_attack {
                slot.card = basic_attack_card().into();
                slot.skipped = false;
            } else {
                slot.skipped = skipped;
                slot.used = true;
            }
        }
        self.deck.queue.push(drawn.source_slot);
    }

    pub(super) fn complete_drawn_card_with_jump(
        &mut self,
        drawn: &DrawnCard,
        skipped: bool,
        jump_distance: i64,
    ) {
        if let Some(slot) = self.deck.slots.get_mut(drawn.source_slot) {
            if drawn.fallback_basic_attack {
                slot.card = basic_attack_card().into();
                slot.skipped = false;
            } else {
                slot.skipped = skipped;
                slot.used = true;
            }
        }
        self.deck.queue.insert(0, drawn.source_slot);
        self.right_move_card_queue(jump_distance.max(0));
    }

    pub(super) fn right_move_card_queue(&mut self, distance: i64) {
        if distance <= 0 {
            return;
        }
        let mut moved_active_cards = 0_i64;
        let mut rotations = 0_i64;
        let limit = (self.deck.queue.len() as i64) * (distance + 1).max(1);
        while moved_active_cards < distance && rotations < limit {
            let Some(slot_index) = self.deck.queue.pop() else {
                break;
            };
            self.deck.queue.insert(0, slot_index);
            rotations += 1;
            if self
                .deck
                .slots
                .get(slot_index)
                .is_some_and(|slot| !slot.skipped)
            {
                moved_active_cards += 1;
            }
        }
    }

    pub(super) fn return_card_to_front(&mut self, source_slot: usize) {
        self.deck.queue.insert(0, source_slot);
    }

    pub(super) fn return_card_to_tail(&mut self, source_slot: usize) {
        self.deck.queue.push(source_slot);
    }

    pub(super) fn shift_next_raw_card(&mut self) -> Option<DrawnCard> {
        let active_slot_count = self.deck.queue.len();
        if active_slot_count == 0 {
            return None;
        }
        let mut skipped_slot_indices = Vec::new();
        for _ in 0..active_slot_count {
            let source_slot = self.deck.queue.remove(0);
            let was_skipped = self
                .deck
                .slots
                .get(source_slot)
                .is_some_and(|slot| slot.skipped);
            if was_skipped {
                skipped_slot_indices.push(source_slot);
                self.deck.queue.push(source_slot);
                continue;
            }
            let card = self.deck.slots[source_slot].card.clone();
            return Some(DrawnCard {
                source_slot,
                card,
                fallback_basic_attack: false,
                skipped_slots: skipped_slot_indices,
                skipped_opening_slots: Vec::new(),
                fate_398_skipped_fifth_grid: false,
            });
        }
        Some(DrawnCard {
            source_slot: 0,
            card: basic_attack_card().into(),
            fallback_basic_attack: true,
            skipped_slots: skipped_slot_indices,
            skipped_opening_slots: Vec::new(),
            fate_398_skipped_fifth_grid: false,
        })
    }
}
