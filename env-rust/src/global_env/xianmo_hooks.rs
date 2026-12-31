//! XianMo step helpers (extracted from `step.rs` so no file exceeds
//! the 1550-line budget): `Replace` (with 7108 last-chance, 24008
//! career-prefer, 25012 same-realm-prefer, and 23037 TALENT_18
//! tracking), `Feed` (with 7014 sword fuse), refresh-offer resamples,
//! and round/battle-start hooks wired from `global_env.rs`.

use super::*;

enum Replacement {
    Free,
    Chance,
    Physique(i64),
    Life(i64),
}

impl MatchState {
    // ReplaceArea.ReplaceCard: a free use comes before chance. 化躯为风
    // can spend physique only when neither is available.
    fn replacement(&self, seat: usize) -> Option<Replacement> {
        let s = &self.seats[seat];
        let held = |kind| self.talents.as_ref()?.find_by_talent_id(&s.talents, kind);
        if s.first_replace_free && held(18).is_some() {
            return Some(Replacement::Free);
        }
        // ReplaceArea.cs:287-293 (build 27644787): an active 30019 switch
        // spends life before chance while life stays above the cost.
        let cost = self.xianmo.as_ref().map_or(2, |t| crate::xian_mo::op_param(t, 30019, 0, 2));
        let switch_30019 = s.xian_mo.held().contains(&30019)
            && s.xian_mo.temp_datas.get(&30019).copied().unwrap_or(0) == 0;
        if switch_30019 && s.life > cost {
            return Some(Replacement::Life(cost));
        }
        if s.chance > 0 {
            return Some(Replacement::Chance);
        }
        let &cost = held(270)?.other_params.get(1)?;
        (cost > 0 && s.effective_physique() >= cost).then_some(Replacement::Physique(cost))
    }

    pub(super) fn can_replace(&self, seat: usize) -> bool {
        self.replacement(seat).is_some()
    }

    pub(super) fn step_replace(
        &mut self,
        seat: usize,
        hand_index: usize,
        receipt: Option<(i64, ReplaceSource)>,
    ) -> GlobalResult<()> {
        let Some(table) = &self.cards else {
            return Err(GlobalError::Unmodeled(
                "replace needs an attached card table".into(),
            ));
        };
        if self.pools.get(seat).and_then(|p| p.as_ref()).is_none() {
            return Err(GlobalError::Unmodeled(
                "replace needs an attached card pool".into(),
            ));
        }
        let Some(&card) = self.seats[seat].hand.get(hand_index) else {
            return Err(GlobalError::IllegalAction("replace hand index out of range".into()));
        };
        let payment = self.replacement(seat).filter(|_| crate::cards::is_replaceable(card))
            .ok_or_else(|| GlobalError::IllegalAction(format!("card {card} is not replaceable")))?;
        let gain = crate::cards::replace_chance_gain(table, card);
        let s = &mut self.seats[seat];
        let family = crate::cards::base_id(card);
        // 天髓专精大成 protects only 五行天髓诀, at any star.
        let pool_debit = if family == 7_000_073 && s.perms.get("20035").copied().unwrap_or(0) > 0 {
            0
        } else {
            crate::cards::replace_pool_debit(table, card, self.config.season_mechanism)
        };
        // Practice and analogy refund before the zero-chance check.
        // 融汇宝珠, 玄冥之水 and 算无遗策 pay out after that check.
        let late = if matches!(family, 421 | 155) { gain } else { 0 };
        let remaining = s.chance - i64::from(matches!(payment, Replacement::Chance)) + gain - late;
        let curiosity_cap = self.talents.as_ref()
            .filter(|_| remaining == 0)
            .and_then(|t| t.find_by_talent_id(&s.talents, 129))
            .map(|info| info.other_params.first().copied().unwrap_or(9) + s.xian_mo.curiosity_cap_bonus)
            .filter(|&cap| s.curiosity_triggers < cap);
        // CardPanel.ApplyReplacement receives the new card from the server.
        // Validate before spending. Without a receipt keep the legacy fallback.
        let recorded_pool = if let Some((reward, source)) = receipt {
            if curiosity_cap.is_some() {
                return Err(GlobalError::IllegalAction("curiosity overrides the replacement".into()));
            }
            exchange_result::validate(
                s, table, self.pools[seat].as_ref().unwrap(), self.config.season_mechanism,
                card, pool_debit, reward, source,
            )?
        } else { None };
        let paid_last = matches!(payment, Replacement::Chance) && s.chance == 1;
        let has_141 = self.talents.as_ref().is_some_and(|t| t.held_has_talent_id(&s.talents, 141));
        let first_141 = s.first_replace_free && has_141;
        let resonance_32 = s.talent_resonance_id == Some(32);
        match payment {
            Replacement::Free => s.xian_mo.talent18_used_round = self.round,
            Replacement::Chance => s.chance -= 1,
            Replacement::Physique(cost) => {
                if !s.spend_physique(cost) {
                    return Err(GlobalError::IllegalAction("insufficient physique".into()));
                }
            }
            Replacement::Life(cost) => s.life -= cost,
        }
        // Acquiring 141 later this round cannot make another swap the first.
        s.first_replace_free = false;
        s.hand.remove(hand_index);
        s.chance += gain - late;
        // Life, physique and early refunds cannot spend the last chance.
        let last = paid_last && s.chance == 0;
        // Only the second clause of resonance 32 requires 141 and round 12.
        let prefer_same_realm = first_141 || (last && (resonance_32 || s.xian_mo.held().contains(&7108)));
        let upgrade_first = first_141 && resonance_32 && self.round >= 12;
        // ReplaceArea.ReplaceCard checks the card family, then resonance 121.
        let strategy_refund = if family == 22 {
            self.talents.as_ref()
                .and_then(|t| t.get(104))
                .and_then(|info| info.other_params.get(1).copied())
                .unwrap_or_default()
                * if s.talent_resonance_id == Some(121) { 3 } else { 1 }
        } else { 0 };
        let surprise = curiosity_cap.map(|cap| {
            s.curiosity_triggers += 1;
            s.chance += 1;
            let seed = stream_seed(self.config.seed, seat, self.round,
                &format!("curiosity:{}", s.curiosity_triggers));
            let mut reward = curiosity::reward(table, card, s.level, seed,
                s.curiosity_triggers == cap && !s.received_catnip_by_exchange);
            if s.talent_resonance_id == Some(110) && s.curiosity_upgrade_round != Some(self.round) {
                s.curiosity_upgrade_round = Some(self.round);
                if crate::cards::is_random_upgrade_target(table, reward) {
                    reward += 10_000;
                }
            }
            reward
        });
        s.chance += late + strategy_refund;
        let prefer_realm_xianmo = self.seats[seat].xian_mo.prefer_realm_remaining > 0
            && self.seats[seat].xian_mo.prefer_realm_round == self.round;
        let prefer_career_xianmo = self.seats[seat].xian_mo.prefer_career_remaining > 0
            && self.seats[seat].xian_mo.prefer_career_round == self.round;
        if prefer_realm_xianmo && surprise.is_none() {
            self.seats[seat].xian_mo.prefer_realm_remaining -= 1;
        }
        if prefer_career_xianmo && surprise.is_none() {
            self.seats[seat].xian_mo.prefer_career_remaining -= 1;
        }
        let is_first_exchange = self.seats[seat].xian_mo.replaced_round != self.round;
        let pool = self.pools[seat].as_mut().unwrap();
        if let Some(updated) = recorded_pool {
            *pool = updated;
        } else if pool_debit > 0 {
            let key = crate::cards::pool_key(table, card, self.config.season_mechanism);
            pool.delete_by_card_id(key, pool_debit);
        }
        let sect = self.seats[seat].profile.character_id / 1_000_000;
        let career = self.seats[seat].career_id;
        let level = self.seats[seat].level;
        let generated: Option<i64> = if surprise.is_some() || receipt.is_some() {
            surprise.or(receipt.map(|(id, _)| id))
        } else if self.seats[seat].xian_mo.armed_7081 {
            let elem = table
                .get(card)
                .and_then(crate::xian_mo::wuxing_element_index);
            match elem {
                Some(e) => {
                    let next = match e {
                        0 => 2,
                        1 => 3,
                        2 => 1,
                        3 => 4,
                        _ => 0,
                    };
                    let realm = table.realm(card);
                    let star = crate::cards::card_star(card);
                    let from_pool = pool.draw_filtered(None, None, 5, |cid| {
                        table
                            .get(cid)
                            .and_then(crate::xian_mo::wuxing_element_index)
                            == Some(next)
                            && table.realm(cid) == realm
                            && crate::cards::card_star(cid) == star
                    });
                    let pick = match from_pool {
                        Some(c) => Some(c),
                        None => {
                            let all: Vec<i64> = table
                                .all_ids()
                                .iter()
                                .copied()
                                .filter(|&c| {
                                    table.get(c).is_some_and(|info| {
                                        info.flags.contains(crate::cards::CardFlags::PUBLIC_NON_HIDDEN)
                                            && info.sect == Some(3)
                                            && info.subcategory == 0
                                            && info.card_type != crate::cards::CARD_TYPE_REFINE
                                            && info.available_in_season(
                                                crate::global_env::XIAN_MO_SEASON_MECHANISM,
                                            )
                                            && info.rarity == star - 1
                                            && info.realm == realm
                                            && crate::xian_mo::wuxing_element_index(info)
                                                == Some(next)
                                    })
                                })
                                .collect();
                            if all.is_empty() {
                                None
                            } else {
                                let mut rng = crate::offers::OfferRng::new(stream_seed(
                                    self.config.seed,
                                    seat,
                                    self.round,
                                    "wuxing7081",
                                ));
                                Some(all[rng.below(all.len())])
                            }
                        }
                    };
                    self.seats[seat].xian_mo.armed_7081 = false;
                    pick
                }
                None => None,
            }
        } else {
            None
        };
        let desc = table.get(card).map(|c| c.desc.as_str()).unwrap_or("");
        let card_realm = table.realm(card).clamp(1, 6);
        // 机缘 voucher family (descs are the original card text;
        // printed extra and pool-untouched like the other replace gifts).
        // Real headless traces (59 receipts: 48 same-realm / 11 +1 realm, 0 >=+2)
        // + 56k ladder fixtures (lv5->lv6 返虚 across Artifact/Pet/MiShu,
        // 6814/6814 own-sect MiShu) prove output realm is anchored to `card_realm`
        // in `{card_realm, (card_realm+1).min(6)}`. Keep the earlier 20%
        // estimate outside S10. S10 reconstructed exchanges show 29/339
        // higher-realm gifts (27/298 counting one per recording).
        let higher_realm_pct = if self.config.season_mechanism == 10 { 10 } else { 20 };
        let chance_gift_exact: Option<Vec<i64>> = if desc.contains("获得一张机缘牌") {
            Some(table.chance_voucher_ids_for_realm(card_realm))
        } else if desc.contains("获得一张更高境界的副职牌") {
            career.map(|cr| table.career_realm_ids(cr, (card_realm + 1).min(5)))
        } else {
            None
        };
        let chance_gift_tiered: Option<Vec<i64>> = if desc.contains("获得一张法宝牌") {
            Some(table.artifact_ids())
        } else if desc.contains("获得一张灵宠牌") {
            Some(table.pet_ids())
        } else if desc.contains("获得一张门派秘术牌") {
            Some(table.sect_mishu_ids(sect))
        } else {
            None
        };
        let gift = if generated.is_some() {
            None
        } else if let Some(pool_ids) = chance_gift_exact {
            if pool_ids.is_empty() {
                None
            } else {
                let roll = stream_seed(
                    self.config.seed,
                    seat,
                    self.round,
                    &format!("gift:{card}:{}", self.seats[seat].hand.len()),
                );
                Some(pool_ids[(roll % pool_ids.len() as u64) as usize])
            }
        } else if let Some(base_ids) = chance_gift_tiered {
            if base_ids.is_empty() {
                None
            } else {
                let same_r: Vec<i64> = base_ids
                    .iter()
                    .copied()
                    .filter(|&id| table.realm(id) == card_realm)
                    .collect();
                let hi_r: Vec<i64> = if card_realm < 6 {
                    base_ids
                        .iter()
                        .copied()
                        .filter(|&id| table.realm(id) == card_realm + 1)
                        .collect()
                } else {
                    Vec::new()
                };
                let tier_roll = stream_seed(
                    self.config.seed,
                    seat,
                    self.round,
                    &format!("gift-tier:{card}:{}", self.seats[seat].hand.len()),
                );
                let bucket: &[i64] = if !hi_r.is_empty() && (same_r.is_empty() || tier_roll % 100 < higher_realm_pct)
                {
                    &hi_r
                } else if !same_r.is_empty() {
                    &same_r
                } else {
                    &base_ids
                };
                let roll = stream_seed(
                    self.config.seed,
                    seat,
                    self.round,
                    &format!("gift:{card}:{}", self.seats[seat].hand.len()),
                );
                Some(bucket[(roll % bucket.len() as u64) as usize])
            }
        } else if desc.contains("获得1张自身境界的门派牌") {
            pool.draw_gift_sect_same_realm(sect, level)
        } else if desc.contains("获得1张升级后的牌（金丹期以上）") {
            pool.draw_gift_upgraded(
                sect,
                career,
                level,
                3,
                &[(3, 20), (4, 5), (5, 6)],
                |cid| crate::cards::is_random_upgrade_target(table, cid),
            )
        } else if desc.contains("获得1张画师以外副职业的牌") {
            // 触类旁通 excludes the painter even if another career obtained it.
            pool.draw_gift_other_career(Some(4), 2, level)
        } else if family == 7_000_109 && self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM {
            // S10 五行璞玉 can give an exhausted face. Only the outgoing jade thins stock.
            let candidates = super::exchange_result::jade_candidates(
                &self.seats[seat], table, self.config.season_mechanism,
            );
            pool.sample_gift(&candidates)
        } else if desc.contains("随机获得1张[五行]牌") {
            let preferred_elem = crate::xian_mo::first_grid_element(&self.seats[seat].grid, table);
            let personal = (self.config.season_mechanism == NO_SEASON_MECHANISM)
                .then_some((sect, career));
            draw_wuxing_cards(pool, table, personal, 1, preferred_elem, true, 1)
                .into_iter()
                .next()
        } else {
            None
        };
        if let Some(gen) = generated {
            self.seats[seat].hand.push(gen);
        } else if let Some(gifted) = gift {
            self.seats[seat].hand.push(gifted);
        } else if prefer_career_xianmo || prefer_realm_xianmo || prefer_same_realm {
            let drawn = if prefer_career_xianmo {
                match career {
                    Some(c) => pool.draw(None, Some(c), level),
                    None => None,
                }
                .or_else(|| pool.draw_any(sect, career, level))
            } else {
                let personal = (self.config.season_mechanism == NO_SEASON_MECHANISM)
                    .then_some((sect, career));
                pool.draw_talent(personal, |cid| table.realm(cid) == level)
                    .or_else(|| pool.draw_any(sect, career, level))
            };
            // The round-12 upgrade applies to the ordinary exchange only.
            let mut card = drawn.unwrap_or(-1);
            if upgrade_first && crate::cards::is_random_upgrade_target(table, card) {
                card += 10_000;
            }
            self.seats[seat].hand.push(card);
        } else {
            self.seats[seat]
                .hand
                .push(pool.exchange_ordinary(sect, career, level, is_first_exchange));
        }
        if let Some(&id) = self.seats[seat].hand.last() {
            // A card can be refined again before 23051 next inspects the hand.
            self.seats[seat].xian_mo.note_card(id);
            if crate::cards::base_id(id) == 34 {
                self.seats[seat].received_catnip_by_exchange = true;
            }
        }
        if table.card_type(card) != crate::cards::CARD_TYPE_CHANGE || gain > 0 {
            *self.seats[seat].perms.entry("10000".into()).or_default() += 1;
        }
        self.seats[seat].xian_mo.replaced_round = self.round;
        Ok(())
    }

    /// Consume two hand slots, push `out`, exp+1, study hook.
    pub(super) fn fuse_consume(
        &mut self,
        seat: usize,
        a: usize,
        b: usize,
        out: i64,
    ) -> GlobalResult<()> {
        let s = &mut self.seats[seat];
        let (lo, hi) = if a < b { (a, b) } else { (b, a) };
        s.hand.remove(hi);
        s.hand.remove(lo);
        s.hand.push(out);
        s.exp += 1;
        if self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM {
            s.xian_mo.note_derived(out);
        } else {
            s.xian_mo.note_card(out);
        }
        self.fuse_study_hook(seat)
    }

    pub(super) fn step_feed(
        &mut self,
        seat: usize,
        hand_index: usize,
        linked_target: Option<usize>,
    ) -> GlobalResult<()> {
        let Some(table) = &self.cards else {
            return Err(GlobalError::Unmodeled(
                "feed needs an attached card table".into(),
            ));
        };
        let s = &mut self.seats[seat];
        let Some(&card) = s.hand.get(hand_index) else {
            return Err(GlobalError::IllegalAction(
                "feed hand index out of range".into(),
            ));
        };
        let held = s.xian_mo.held();
        // CardItem.TryDropOnHandCard checks the feather itself. This material
        // only works in hand, never on a deployed target.
        let feather_target = |other: i64| {
            matches!(card, 10_381 | 20_381)
                && crate::cards::card_star(other) == 1
                && crate::cards::hand_fuse_valid(table, other)
                && table.get(other).is_some_and(|c| c.desc.contains("灵气") || c.desc.contains("身法"))
        };
        // CardItem.TryDropOnHandCard resolves a linked face or a directed upgrade material.
        // A duplicate of the source must never redirect the gesture to a same-face pair.
        if let Some(target) = linked_target {
            let &other = s.hand.get(target).ok_or_else(|| {
                GlobalError::IllegalAction("linked target index out of range".into())
            })?;
            if let Some(output) = crate::cards::kunlun_fusion(table, s.relic_type, card, other)
                .or_else(|| crate::cards::pill_fusion(table, &held, card, other))
            {
                s.hand[target] = output;
                s.hand.remove(hand_index);
                s.exp += 1;
                if self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM {
                    s.xian_mo.note_derived(output);
                } else {
                    s.xian_mo.note_card(output);
                }
                return self.fuse_study_hook(seat);
            }
            let linked = card != other
                && table.get(card).is_some_and(|c| {
                    c.subcategory == 7 && c.linkage_id == Some(other)
                })
                && crate::cards::hand_fuse_valid(table, other);
            let sword = held.contains(&7014)
                && table.realm(card) == table.realm(other)
                && table.get(card).is_some_and(|c| c.rarity == 1 && c.name.contains('剑'))
                && table.get(other).is_some_and(|c| c.rarity == 0 && c.name.contains('剑'))
                && crate::cards::hand_fuse_valid(table, other);
            if !linked && !sword && !feather_target(other) && !crate::cards::material_pair(table, card, other) {
                return Err(GlobalError::IllegalAction(format!(
                    "invalid linked hand fusion {card}->{other}"
                )));
            }
            s.hand[target] += 10_000;
            s.hand.remove(hand_index);
            s.exp += 1;
            return self.fuse_study_hook(seat);
        }
        if s.hand.iter().filter(|&&c| c == card).count() < 2
            || !crate::cards::hand_fuse_valid(table, card)
        {
            {
                let realm = table.realm(card);
                let find = |pred: &dyn Fn(i64) -> bool| {
                    s.hand
                        .iter()
                        .enumerate()
                        .find(|(i, c)| *i != hand_index && **c != 0 && pred(**c))
                        .map(|(i, _)| i)
                };
                if let Some((pi, out)) = s.hand.iter().enumerate().find_map(|(i, &other)| {
                    crate::cards::pill_fusion(table, &held, card, other).map(|out| (i, out))
                }) {
                    return self.fuse_consume(seat, hand_index, pi, out);
                }
                if let Some(ti) = find(&feather_target) {
                    let target = s.hand[ti];
                    self.fuse_consume(seat, hand_index, ti, target + 10_000)?;
                    return Ok(());
                }
                if held.contains(&7014)
                    && crate::cards::card_star(card) == 1
                    && table.get(card).map(|i| !i.no_upgrade && i.name.contains('剑')).unwrap_or(false)
                    && table.contains(card + 10_000)
                {
                    let src = find(&|c| {
                        crate::cards::card_star(c) == 2
                            && table.realm(c) == realm
                            && table.get(c).map(|i| i.name.contains('剑')).unwrap_or(false)
                    });
                    if let Some(src) = src {
                        self.fuse_consume(seat, hand_index, src, card + 10_000)?;
                        return Ok(());
                    }
                }
            }
            return Err(GlobalError::IllegalAction(format!(
                "card {card} cannot be fed/fused"
            )));
        }
        let first = s.hand.iter().position(|&c| c == card).unwrap();
        s.hand.remove(first);
        let second = s.hand.iter().position(|&c| c == card).unwrap();
        s.hand[second] = card + 10_000;
        s.exp += 1;
        self.fuse_study_hook(seat)?;
        Ok(())
    }
}

pub(super) struct SeatOfferInputs {
    careers: Vec<i64>,
    held_strategies: Vec<i64>,
    held_talents: Vec<i64>,
    owned_cards: Vec<i64>,
}

impl SeatOfferInputs {
    pub(super) fn from_parts(
        s: &SeatState,
        xian_mo: &crate::xian_mo::XianMoState,
        talents: Option<&crate::talents::TalentTable>,
        include_hand: bool,
    ) -> Self {
        let mut careers: Vec<i64> = s.career_id.into_iter().collect();
        for &fz_c in s.fzjx_careers.values() {
            if !careers.contains(&fz_c) {
                careers.push(fz_c);
            }
        }
        let held_talents = match talents {
            Some(tt) => s.talents.iter().filter_map(|&id| tt.get(id).map(|t| t.talent_id)).collect(),
            None => s.talents.clone(),
        };
        let mut owned_cards = Vec::with_capacity(s.grid.len() + if include_hand { s.hand.len() } else { 0 });
        if include_hand {
            owned_cards.extend_from_slice(&s.hand);
        }
        owned_cards.extend_from_slice(&s.grid);
        Self {
            careers,
            held_strategies: xian_mo.held(),
            held_talents,
            owned_cards,
        }
    }

    pub(super) fn ctx<'a>(
        &'a self,
        round: u32,
        level: i64,
        table_characters: &'a [i64],
        cards: Option<&'a crate::cards::CardTable>,
    ) -> crate::xian_mo::OfferContext<'a> {
        crate::xian_mo::OfferContext {
            round,
            level,
            table_characters,
            careers: &self.careers,
            held_strategies: &self.held_strategies,
            held_talents: &self.held_talents,
            cards,
            owned_cards: &self.owned_cards,
        }
    }
}

pub(super) fn grid0_wuxing(s: &SeatState, table: &crate::cards::CardTable) -> Option<usize> {
    s.grid
        .first()
        .copied()
        .filter(|&c| c != 0)
        .and_then(|c| table.get(c))
        .and_then(crate::xian_mo::wuxing_element_index)
}

pub(super) fn draw_wuxing_cards(
    pool: &mut crate::card_pool::CardPool,
    table: &crate::cards::CardTable,
    personal: Option<(i64, Option<i64>)>,
    min_realm: i64,
    pref_elem: Option<usize>,
    fallback_any: bool,
    count: usize,
) -> Vec<i64> {
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let drawn = pref_elem
            .and_then(|elem| {
                pool.draw_talent(personal, |cid| {
                    table.realm(cid) >= min_realm
                        && table.get(cid).and_then(crate::xian_mo::wuxing_element_index) == Some(elem)
                })
            })
            .or_else(|| {
                fallback_any.then(|| {
                    pool.draw_talent(personal, |cid| {
                        table.realm(cid) >= min_realm
                            && table.get(cid).and_then(crate::xian_mo::wuxing_element_index).is_some()
                    })
                })?
            });
        if let Some(c) = drawn {
            out.push(c);
        }
    }
    out
}

impl MatchState {
    /// Unified `CardPanel.OnRefineSucceed` hooks shared by both `Refine`
    /// and `RefineProduct` (T29/T84/T89/T104/T126, 4001/22001..22003/23044/
    /// 23087/26002/30007/33006/33015/37001/38001, NPC#9 FanXu RongHui,
    /// NPC#20 HuaShen DreamCard).
    pub(super) fn apply_shared_refine_hooks(&mut self, seat: usize, card: i64) {
        let Some(table) = self.cards.clone() else {
            return;
        };
        let mut draw_from_study = 0;
        let mut draw_t84: Option<(i64, usize)> = None;
        {
            let s = &mut self.seats[seat];
            if table.get(card).is_some_and(|c| c.subcategory == 14 && c.sect.is_some())
                && s.xian_mo.held().contains(&37001)
            {
                // Only 梦境门派牌, not career cards such as 梦•空间灵田.
                *s.xian_mo.temp_datas.entry(37001).or_default() += 1;
                s.xian_mo.dream_charge_round = self.round;
            }
            if s.xian_mo.held().contains(&4001)
                && table.get(card).is_some_and(|c| {
                    matches!(
                        c.subcategory,
                        crate::cards::SUBCAT_JIYUAN
                            | crate::cards::SUBCAT_ARTIFACT
                            | crate::cards::SUBCAT_PET
                            | crate::cards::SUBCAT_MISHU
                    )
                })
            {
                if let Some(row) = self.xianmo.as_ref().and_then(|t| t.strategy(4001)) {
                    s.chance += row.other_params.get(1).copied().unwrap_or(5);
                }
            }
            s.refine_count += 1;
        if s.xian_mo.held().contains(&23044) && s.talents.contains(&189) {
            // CardPanel walks the learned slots, including repeated entries.
            let base = crate::cards::base_id(card);
            s.chance += s.xian_mo.wujian_learned.iter().filter(|&&id| id == base).count() as i64;
            }
            if let Some(table_t) = &self.talents {
                if let Some(info) = table_t.find_by_talent_id(&s.talents, 29) {
                    let threshold = info.other_params.first().copied().unwrap_or(8);
                    let count = info.other_params.get(1).copied().unwrap_or(1);
                    if threshold > 0 && s.refine_count % threshold == 0 {
                        if s.talent_resonance_id == Some(114) && matches!(s.refine_count / threshold, 4 | 6) {
                            s.hand.push(12);
                        } else {
                            draw_from_study = count;
                        }
                    }
                }
                for (tid, default_cap, name_tok, trait_tok, step_gain) in [
                    (89, 8, "木灵", "element:wood", 2),
                    (126, 7, "火灵", "element:fire", 1),
                ] {
                    if let Some(info) = table_t.find_by_talent_id(&s.talents, tid) {
                        let cap = info.other_params.first().copied().unwrap_or(default_cap);
                        let matches = table.get(card).is_some_and(|c| c.name.contains(name_tok))
                            || self.card_traits.get(&crate::cards::base_id(card))
                                .is_some_and(|ts| ts.iter().any(|t| t == trait_tok));
                        let acc = if tid == 89 { &mut s.wood_body_extra_hp } else { &mut s.fire_body_extra_hp };
                        if matches && *acc < cap {
                            let gain = step_gain.min(cap - *acc);
                            *acc += gain;
                            s.extra_max_hp += gain;
                        }
                    }
                }
                if s.talent_84_ready {
                    if let Some(info) = table_t.find_by_talent_id(&s.talents, 84) {
                        if let Some(elem) =
                            table.get(card).and_then(crate::xian_mo::wuxing_element_index)
                        {
                            s.talent_84_ready = false;
                            let count = info.other_params.first().copied().unwrap_or(3).max(0);
                            draw_t84 = Some((count, elem));
                        }
                    }
                }
                if crate::cards::base_id(card) == 22 {
                    if let Some(info) = table_t.get(104) {
                        let multiplier = if s.talent_resonance_id == Some(121) { 3 } else { 1 };
                        s.life += info.other_params.first().copied().unwrap_or_default() * multiplier;
                    }
                }
            }
            if s.xian_mo.held().iter().any(|id| (9001..=9011).contains(id)) {
                let is_fanxu_ronghui = table
                    .get(card)
                    .map(|c| c.realm == 6 && c.subcategory == 10)
                    .unwrap_or(false)
                    || table
                        .get(crate::cards::base_id(card))
                        .map(|c| c.realm == 6 && c.subcategory == 10)
                        .unwrap_or(false);
                if is_fanxu_ronghui {
                    s.extra_max_hp += 8;
                    s.chance += 8;
                }
            }
            if table
                .get(card)
                .map(|c| c.subcategory == 14 && c.realm == 5)
                .unwrap_or(false)
            {
                let has_dream = self
                    .xianmo
                    .as_ref()
                    .map(|t| {
                        s.xian_mo
                            .held()
                            .iter()
                            .any(|id| crate::xian_mo::is_dream_instant(t, *id))
                    })
                    .unwrap_or(false);
                if has_dream {
                    s.extra_max_hp += 5;
                    s.chance += 5;
                }
            }
            if s.xian_mo.refine_heal_remaining > 0 && s.xian_mo.held().contains(&22001) {
                let per = self
                    .xianmo
                    .as_ref()
                    .and_then(|t| t.refine_life_heal(22001))
                    .map(|(_, amount)| amount);
                s.life += per.unwrap_or(4);
                s.xian_mo.refine_heal_remaining -= 1;
                *s.xian_mo.temp_datas.entry(22001).or_default() += 1;
            }
            if let Some(xt) = &self.xianmo {
                let info = table.get(card);
                let refined_desc = info.map(|c| c.desc.as_str());
                let refined_name = info.map(|c| c.name.as_str());
                let refined_realm = info.map(|c| c.realm).unwrap_or(0);
                crate::xian_mo::apply_refine_active_bonuses_for_card(
                    xt,
                    &mut s.xian_mo,
                    &mut s.chance,
                    &mut s.extra_max_hp,
                    refined_desc,
                    refined_name,
                    refined_realm,
                    crate::cards::base_id(card),
                );
                if s.xian_mo.held().contains(&33015)
                    && crate::xian_mo::picker::PICKER_33015_IDS.contains(&card)
                {
                    *s.xian_mo.temp_datas.entry(33015).or_default() += 1;
                }
            }
            if s.xian_mo.held().contains(&26002)
                && s.xian_mo.refine_26002_round == self.round
                && crate::xian_mo::is_26002_qualifying_refine(&table, card)
            {
                let grid = &mut s.grid;
                crate::xian_mo::apply_26002_refine_upgrade(&table, card, grid);
                s.xian_mo.refine_26002_round = 0;
            }
        }
        if let Some((count, elem)) = draw_t84 {
            let personal = self.seats[seat].talent_pool(self.config.season_mechanism);
            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                let drawn = draw_wuxing_cards(pool, &table, personal, 3, Some(elem), false, count as usize);
                self.seats[seat].hand.extend(drawn);
            }
        }
        if draw_from_study > 0 {
            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                let sect = self.seats[seat].profile.character_id / 1_000_000;
                let career = self.seats[seat].career_id;
                let level = self.seats[seat].level;
                for _ in 0..draw_from_study {
                    self.seats[seat].hand.push(pool.ordinary(sect, career, level));
                }
            }
        }
    }

    /// 23046 or resonance 19: card fusion also counts toward TALENT_29
    /// (勤学苦练) — `refine_count +1`, drawing at the threshold
    /// exactly like a refine.
    pub(super) fn fuse_study_hook(&mut self, seat: usize) -> GlobalResult<()> {
        if self.seats[seat].talent_resonance_id != Some(19)
            && !self.seats[seat].xian_mo.held().contains(&23046)
        {
            return Ok(());
        }
        self.seats[seat].refine_count += 1;
        let mut draws = 0;
        if let Some(table) = &self.talents {
            if let Some(info) = table.find_by_talent_id(&self.seats[seat].talents, 29) {
                let threshold = info.other_params.first().copied().unwrap_or(8);
                if threshold > 0 && self.seats[seat].refine_count % threshold == 0 {
                    let s = &mut self.seats[seat];
                    if s.talent_resonance_id == Some(114) && matches!(s.refine_count / threshold, 4 | 6) {
                        s.hand.push(12);
                    } else {
                        draws = info.other_params.get(1).copied().unwrap_or(1);
                    }
                }
            }
        }
        if draws > 0 {
            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                let sect = self.seats[seat].profile.character_id / 1_000_000;
                let career = self.seats[seat].career_id;
                let level = self.seats[seat].level;
                for _ in 0..draws {
                    self.seats[seat].hand.push(pool.ordinary(sect, career, level));
                }
            }
        }
        Ok(())
    }

    /// Talent-offer refresh: resample candidates, consume one charge.
    /// Validated before any mutation (protocol.rs error-path purity).
    pub(super) fn step_refresh_talent_offer(
        &mut self,
        seat: usize,
    ) -> GlobalResult<()> {
        if self.config.season_mechanism != XIAN_MO_SEASON_MECHANISM {
            return Err(GlobalError::IllegalAction(
                "xianmo actions need season 10".into(),
            ));
        }
        if self.seats[seat].talent_candidates.is_empty() {
            return Err(GlobalError::IllegalAction(
                "no pending talent offer to refresh".into(),
            ));
        }
        if self.seats[seat].xian_mo.refresh_talent_remaining <= 0 {
            return Err(GlobalError::IllegalAction(
                "no talent-refresh charges remain".into(),
            ));
        }
        let Some(offers) = self.offers.clone() else {
            return Err(GlobalError::Unmodeled(
                "talent refresh needs an attached talent pool".into(),
            ));
        };
        let level_to = self.seats[seat].level + 1;
        let remaining = self.seats[seat].xian_mo.refresh_talent_remaining;
        let mut rng = crate::offers::OfferRng::new(stream_seed(
            self.config.seed,
            seat,
            self.round,
            &format!("refreshTalent:{remaining}"),
        ));
        let character = self.seats[seat].profile.character_id;
        let candidates = crate::offers::sample_talent(&offers, character, level_to, &mut rng);
        if candidates.is_empty() {
            return Err(GlobalError::Unmodeled(
                "talent refresh produced no candidates".into(),
            ));
        }
        self.seats[seat].xian_mo.refresh_talent_remaining -= 1;
        self.seats[seat].talent_candidates = candidates;
        self.apply_mandatory_talents(seat);
        Ok(())
    }

    /// Daoyun-offer refresh: resample candidates, consume one charge.
    pub(super) fn step_refresh_daoyun_offer(
        &mut self,
        seat: usize,
    ) -> GlobalResult<()> {
        if self.config.season_mechanism != XIAN_MO_SEASON_MECHANISM {
            return Err(GlobalError::IllegalAction(
                "xianmo actions need season 10".into(),
            ));
        }
        if self.seats[seat].daoyun_candidates.is_empty() {
            return Err(GlobalError::IllegalAction("no open daoyun offer".into()));
        }
        if self.seats[seat].daoyun_refreshes() <= 0 {
            return Err(GlobalError::IllegalAction(
                "no daoyun-refresh charges remain".into(),
            ));
        }
        let remaining = self.seats[seat].xian_mo.refresh_daoyun_remaining;
        let mut rng = crate::offers::OfferRng::new(stream_seed(
            self.config.seed,
            seat,
            self.round,
            &format!("refreshDaoyun:{remaining}"),
        ));
        let candidates = self.daoyun_offer(seat, &mut rng, false).ok_or_else(|| {
            GlobalError::Unmodeled("daoyun refresh needs an attached card pool".into())
        })?;
        if candidates.is_empty() {
            return Err(GlobalError::Unmodeled(
                "daoyun refresh produced no candidates".into(),
            ));
        }
        self.seats[seat].xian_mo.refresh_daoyun_remaining -= 1;
        self.seats[seat].sync_daoyun_charges();
        self.seats[seat].daoyun_candidates = candidates;
        Ok(())
    }
}

impl MatchState {
    /// `PickXianMoCard` resolution (Arrange, season 10): grants the
    /// pending pick's chosen candidate to hand via `xian_mo::apply_card_pick`.
    /// Scroll picks (`10001` / `10003`) and `7029` carry resolve-time
    /// extras (life pay + realm-gated deferred grant; innate-element
    /// switch) applied here, after the generic grant, with every
    /// fallible infra check done before mutating.
    pub(super) fn step_pick_xian_mo_card(
        &mut self,
        seat: usize,
        choice_index: usize,
    ) -> GlobalResult<()> {
        let peeked = self.seats[seat].xian_mo.pending_card_pick.clone();
        if let Some(p) = peeked.as_ref().filter(|p| p.strategy_id == 190) {
            let &chosen = p.candidates.get(choice_index).ok_or_else(|| {
                GlobalError::IllegalAction("sword choice out of range".into())
            })?;
            let s = &mut self.seats[seat];
            s.xian_mo.wujian_learned.push(chosen);
            if self.cards.as_ref().is_some_and(|ct| ct.realm(chosen) <= s.level) {
                s.hand.push(s.lesson_grant(self.cards.as_deref(), chosen));
            } else {
                // Release this exact choice on reaching its realm. Other lessons
                // (e.g. 7015) may already occupy the fourth learned-sword slot.
                s.daoyun_owed.push(chosen);
                s.xian_mo.wujian_pending.push(chosen);
            }
            s.xian_mo.pending_card_pick = None;
            return Ok(());
        }
        if self.config.season_mechanism != XIAN_MO_SEASON_MECHANISM
            && !peeked.as_ref().is_some_and(|p| p.strategy_id == 136)
        {
            return Err(GlobalError::IllegalAction(
                "xianmo actions need season 10".into(),
            ));
        }
        let is_scroll = peeked
            .as_ref()
            .map(|p| matches!(p.strategy_id, 10001 | 10003))
            .unwrap_or(false);
        let is_npc40 = peeked
            .as_ref()
            .map(|p| (40001..=40020).contains(&p.strategy_id))
            .unwrap_or(false);
        let mut add_copies = false;
        if is_scroll || is_npc40 {
            let pending = peeked.clone().expect("is_scroll or is_npc40 implies pending");
            if choice_index < pending.candidates.len() {
                let chosen = pending.candidates[choice_index];
                let table = self.cards.as_ref().ok_or_else(|| {
                    GlobalError::Unmodeled(
                        "xianmo scroll pick needs an attached card table".into(),
                    )
                })?;
                let Some(info) = table.get(chosen) else {
                    return Err(GlobalError::Unmodeled(format!(
                        "xianmo scroll grant card {chosen} unknown"
                    )));
                };
                add_copies = (pending.strategy_id == 10001 && self.seats[seat].level >= info.realm)
                    || (is_npc40 && crate::xian_mo::picker::off_pool_card(
                        info, self.seats[seat].xian_mo.wanxiang_rotated,
                    ));
                if add_copies && self.pools.get(seat).and_then(|p| p.as_ref()).is_none() {
                    return Err(GlobalError::Unmodeled(format!(
                        "xianmo {} pool add needs an attached card pool",
                        pending.strategy_id
                    )));
                }
            }
        }
        let granted = {
            let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
            let s = &mut self.seats[seat];
            crate::xian_mo::apply_card_pick(
                &mut s.xian_mo,
                choice_index,
                &mut s.hand,
                pool,
            )?
        };
        if granted == 0 {
            // 481 consumes the use without a grant, cultivation cost or pool injection.
            if is_npc40 {
                self.seats[seat].chance += 5;
            }
            return Ok(());
        }
        if is_scroll || is_npc40 {
            let pending = peeked.clone().expect("is_scroll or is_npc40 implies pending");
            let sid = pending.strategy_id;
            let realm = self.cards.as_ref().expect("validated pick table").realm(granted);
            let s = &mut self.seats[seat];
            if is_npc40 {
                s.xian_mo.temp_arr_datas.insert(sid, vec![granted]);
            }
            if s.level >= realm {
                s.exp -= 1;
                s.xian_mo.temp_datas.insert(sid, 0);
            } else {
                s.hand.pop();
                s.xian_mo.temp_datas.insert(sid, granted);
                s.xian_mo.scroll_pending_grants.push((granted, sid));
            }
            if add_copies {
                let n = if is_npc40 {
                    self.xianmo
                        .as_ref()
                        .and_then(|xm| xm.strategy(sid))
                        .and_then(|r| r.other_params.get(1).copied())
                        .unwrap_or(5)
                } else {
                    5
                };
                if let Some(Some(pool)) = self.pools.get_mut(seat) {
                    let cards = self.cards.clone();
                    pool.add_scroll_copies(granted, n, cards.as_deref())?;
                }
            }
            if is_scroll {
                self.pay_life_cost(seat, 10);
            }
        }
        if peeked.map(|p| p.strategy_id) == Some(7029) {
            let base = crate::cards::base_id(granted);
            let element = self
                .cards
                .as_ref()
                .and_then(|t| t.get(base))
                .and_then(crate::xian_mo::wuxing_element_index)
                .map(|idx| ["metal", "wood", "water", "fire", "earth"][idx].to_string());
            if let Some(element) = element {
                self.seats[seat].innate_element = Some(element);
            }
        }
        Ok(())
    }

    /// 19001..=19004 逍遥修行 next-round grants: at the round after a
    /// 19xxx selection, each surviving non-replay-AI holder receives
    /// each newly activated effect (`+op[0]` life / chance /
    /// extra_max_hp, or `-1 exp` + one `5020003`) once per alive seat
    /// that newly selected it on `round - 1` (proved across all 4 IDs
    /// on 2,183 S10 ranked matches: `19001/19002/19003/19004` all stack
    /// linearly with the number of fresh pickers).
    pub(super) fn fire_1900_grants(&mut self) -> GlobalResult<()> {
        let round = self.round;
        let Some(tables) = self.xianmo.clone() else {
            return Ok(());
        };
        let mut fresh_counts: std::collections::BTreeMap<i64, i64> =
            std::collections::BTreeMap::new();
        for seat in &self.seats {
            if seat.eliminated || seat.life <= 0 {
                continue;
            }
            for id in seat.xian_mo.held() {
                if crate::xian_mo::is_1900_id(id)
                    && seat.xian_mo.selection_round(id) == Some(round - 1)
                {
                    *fresh_counts.entry(id).or_insert(0) += 1;
                }
            }
        }
        if fresh_counts.is_empty() {
            return Ok(());
        }
        for seat in &mut self.seats {
            // Native replay AI picks still contribute to the counts above.
            if seat.eliminated || seat.life <= 0 || seat.replay_ai {
                continue;
            }
            let holder = seat
                .xian_mo
                .held()
                .iter()
                .any(|id| crate::xian_mo::is_1900_id(*id));
            if !holder || seat.xian_mo.bonus1900_round == round {
                continue;
            }
            for (&id, &count) in &fresh_counts {
                let op = tables
                    .strategy(id)
                    .and_then(|r| r.other_params.first().copied())
                    .unwrap_or(0);
                match id {
                    19001 => seat.life += op * count,
                    19002 => seat.chance += op * count,
                    19003 => seat.extra_max_hp += op * count,
                    _ => {
                        seat.exp -= op * count;
                        for _ in 0..count {
                            seat.hand.push(5020003);
                        }
                    }
                }
            }
            seat.xian_mo.bonus1900_round = round;
        }
        Ok(())
    }
}

impl MatchState {
    /// `10002` scroll use (step-level: it rewrites the seat's
    /// talent offer, which `xian_mo::apply_use` cannot reach):
    /// ZhuJi+ only, `-op[0]` exp `-op[1]` life, the current-realm
    /// realm and its talent are lost; a fresh offer for that realm
    /// opens. Validated before any mutation.
    pub(super) fn step_scroll_talent_repick(&mut self, seat: usize) -> GlobalResult<()> {
        let strategy_id = 10002;
        let Some(tables) = self.xianmo.clone() else {
            return Err(GlobalError::Unmodeled(
                "xianmo use needs attached xianmo tables".into(),
            ));
        };
        let row = tables
            .strategy(strategy_id)
            .ok_or_else(|| GlobalError::Unmodeled(format!("xianmo strategy {strategy_id} has no config row")))?;
        if !self.seats[seat].xian_mo.held().contains(&strategy_id) {
            return Err(GlobalError::IllegalAction(format!("xianmo {strategy_id} is not held")));
        }
        let limit = row.count_param.ok_or_else(|| {
            GlobalError::Unmodeled(format!("xianmo strategy {strategy_id} has no countParam"))
        })?;
        let used = self.seats[seat].xian_mo.counters.get(&strategy_id).copied().unwrap_or(0);
        if used >= limit {
            return Err(GlobalError::IllegalAction(format!(
                "xianmo {strategy_id} uses exhausted ({used} >= {limit})"
            )));
        }
        if self.seats[seat].level < 2 {
            return Err(GlobalError::IllegalAction(
                "xianmo 10002 needs ZhuJi or above".into(),
            ));
        }
        if self.seats[seat].talents.is_empty() {
            return Err(GlobalError::IllegalAction(
                "xianmo 10002 needs a current-realm talent to lose".into(),
            ));
        }
        let Some(offers) = self.offers.clone() else {
            return Err(GlobalError::Unmodeled(
                "talent re-pick needs an attached talent pool".into(),
            ));
        };
        let mut rng = crate::offers::OfferRng::new(stream_seed(
            self.config.seed,
            seat,
            self.round,
            "scroll10002",
        ));
        let character = self.seats[seat].profile.character_id;
        let level = self.seats[seat].level;
        let candidates = crate::offers::sample_talent(&offers, character, level, &mut rng);
        if candidates.is_empty() {
            return Err(GlobalError::Unmodeled(
                "talent re-pick produced no candidates".into(),
            ));
        }
        let exp_cost = row.other_params.first().copied().unwrap_or(1);
        let life_cost = row.other_params.get(1).copied().unwrap_or(10);
        self.seats[seat].exp -= exp_cost;
        self.pay_life_cost(seat, life_cost);
        let s = &mut self.seats[seat];
        if let (Some(removed), Some(t)) = (s.talents.pop(), self.talents.as_deref()) {
            match t.get(removed).map(|info| info.talent_id) {
                Some(28) => s.extra_draw_per_round = t.lamp_draws(&s.talents),
                Some(84) if !t.held_has_talent_id(&s.talents, 84) => s.talent_84_ready = false,
                // Only the unclaimed prompt belongs to this realm. Already chosen
                // careers and their remaining cards survive loss of 188.
                Some(188) => s.pending_fzjx_levels.retain(|&realm| realm != level),
                _ => {}
            }
        }
        s.level -= 1;
        s.xian_mo.scroll_repick_pending = true;
        s.talent_candidates = candidates;
        s.xian_mo.counters.insert(strategy_id, used + 1);
        self.apply_mandatory_talents(seat);
        Ok(())
    }

    /// `16001` use (step-level: it clears the seat's career so
    /// `SelectCareer` can fire again in Arrange): purge remaining
    /// old-career pool copies and below-prev-realm career copies.
    /// Validated before any mutation.
    pub(super) fn step_career_reselect(&mut self, seat: usize) -> GlobalResult<()> {
        let strategy_id = 16001;
        let Some(tables) = self.xianmo.clone() else {
            return Err(GlobalError::Unmodeled(
                "xianmo use needs attached xianmo tables".into(),
            ));
        };
        let row = tables
            .strategy(strategy_id)
            .ok_or_else(|| GlobalError::Unmodeled(format!("xianmo strategy {strategy_id} has no config row")))?;
        if !self.seats[seat].xian_mo.held().contains(&strategy_id) {
            return Err(GlobalError::IllegalAction(format!("xianmo {strategy_id} is not held")));
        }
        let limit = row.count_param.ok_or_else(|| {
            GlobalError::Unmodeled(format!("xianmo strategy {strategy_id} has no countParam"))
        })?;
        let used = self.seats[seat].xian_mo.counters.get(&strategy_id).copied().unwrap_or(0);
        if used >= limit {
            return Err(GlobalError::IllegalAction(format!(
                "xianmo {strategy_id} uses exhausted ({used} >= {limit})"
            )));
        }
        let Some(old) = self.seats[seat].career_id else {
            return Err(GlobalError::IllegalAction(
                "xianmo 16001 needs a selected career to abandon".into(),
            ));
        };
        if self.pools.get(seat).and_then(|p| p.as_ref()).is_none() {
            return Err(GlobalError::Unmodeled(
                "career re-select needs an attached card pool".into(),
            ));
        }
        if let Some(Some(pool)) = self.pools.get_mut(seat) {
            pool.abandon_job(old, self.seats[seat].level);
        }
        self.seats[seat].career_id = None;
        self.seats[seat].xian_mo.counters.insert(strategy_id, used + 1);
        Ok(())
    }

    /// Single-slot free refresh of a pending XianMo strategy offer (wire type 55,
    /// `XianMoNpcConfig.refreshCount`). Validated before any mutation.
    pub(super) fn step_refresh_xian_mo_strategy(
        &mut self,
        seat: usize,
        choice_index: usize,
    ) -> GlobalResult<()> {
        if self.config.season_mechanism != XIAN_MO_SEASON_MECHANISM {
            return Err(GlobalError::IllegalAction(
                "xianmo actions need season 10".into(),
            ));
        }
        let Some(tables) = self.xianmo.clone() else {
            return Err(GlobalError::Unmodeled(
                "xianmo refresh needs attached xianmo tables".into(),
            ));
        };
        let round = self.round;
        let npc = self.seats[seat]
            .xian_mo
            .npc_display
            .iter()
            .find(|(_, r)| *r == round)
            .map(|(n, _)| *n)
            .ok_or_else(|| {
                GlobalError::IllegalAction(format!("no xianmo visit at round {round}"))
            })?;
        let table_characters: Vec<i64> = self.seats.iter().map(|s| s.profile.character_id).collect();
        let s = &self.seats[seat];
        let character = s.profile.character_id;
        let level = s.level;
        let remaining = s.xian_mo.remaining_refresh_count;
        let inputs = SeatOfferInputs::from_parts(s, &s.xian_mo, self.talents.as_deref(), true);
        let ctx = inputs.ctx(round, level, &table_characters, self.cards.as_deref());
        let mut rng = crate::offers::OfferRng::new(stream_seed(
            self.config.seed,
            seat,
            round,
            &format!("refreshXianMo:{choice_index}:{remaining}"),
        ));
        crate::xian_mo::refresh_pending_slot(
            &tables,
            &mut self.seats[seat].xian_mo,
            npc,
            character,
            round,
            choice_index,
            &ctx,
            &mut rng,
        )?;
        Ok(())
    }

    /// Season-10 round-start fire for every live seat (offers with full
    /// table/seat `exprs` context and room-wide `isSinglePendingNpc`, suanNi
    /// default, effectRound arms, counter keys). No-op for season 0.
    /// Explicit S10 round-start execution order (verified against live/HF replays):
    /// 1. `xianmo_round_pre_offer`: per-seat pre-offer hooks (`chance_zero_at_battle`,
    ///    `7134`, `23053`, `prepare_strategy_cards`, `7137`, `7107`, `7086`, `7075`,
    ///    R13 refresh-talent conversion, `449` retry life cost).
    /// 2. `fire_round_start_in_context`: NPC offers, SuanNi default, scheduled round grants.
    /// 3. `xianmo_round_post_scheduled`: grants that MUST follow scheduled round cards
    ///    (`30018` growth after `16006`/`25008`, defaulted SuanNi DaoYun charge sync,
    ///    `26005` jade pot return after `7041`/`15016`/`25008`).
    /// 4. `apply_strategy_selection`: apply any strategy defaulted by SuanNi in step 2.
    /// 5. `fire_1900_grants`: table-wide post-seat grants.
    pub(crate) fn xianmo_round_start(&mut self) -> GlobalResult<()> {
        if self.config.season_mechanism != XIAN_MO_SEASON_MECHANISM {
            return Ok(());
        }
        let Some(tables) = self.xianmo.clone() else {
            return Err(GlobalError::Unmodeled(
                "season 10 needs attached xianmo tables".into(),
            ));
        };
        let round = self.round;
        let table_characters: Vec<i64> = self.seats.iter().map(|s| s.profile.character_id).collect();
        // A restored seat can already have the room-wide offer, or have
        // replaced it with SuanNi. Never reuse it for a different visitor.
        let mut shared = std::collections::BTreeMap::new();
        for s in self.seats.iter().filter(|s| !s.eliminated) {
            if let Some((npc, id)) = s.xian_mo.original_offer(&tables, round) {
                if tables.npc(npc).is_some_and(|n| n.is_single_pending_npc) {
                    shared.entry(npc).or_insert(id);
                }
            }
        }
        for seat in 0..SEAT_COUNT {
            if self.seats[seat].eliminated {
                continue;
            }
            if self.seats[seat].xian_mo.chance_zero_at_battle {
                self.seats[seat].xian_mo.chance_zero_at_battle = false;
                self.seats[seat].chance += 1;
            }
            let character = self.seats[seat].profile.character_id;
            let visitor = self.seats[seat].xian_mo.npc_display.iter()
                .find(|(_, r)| *r == round).map(|&(npc, _)| npc);
            let mut shared_single = None;
            if let Some(npc) = visitor.filter(|&n| tables.npc(n).is_some_and(|v| v.is_single_pending_npc)) {
                shared_single = shared.get(&npc).copied();
                if shared_single.is_none() {
                    let mut trng = crate::offers::OfferRng::new(stream_seed(
                        self.config.seed, 0, round, "xianmo-single",
                    ));
                    shared_single = crate::xian_mo::sample_shared_single_pending(
                        &tables, npc, round, &table_characters, &mut trng,
                    )?;
                    if let Some(id) = shared_single {
                        shared.insert(npc, id);
                    }
                }
            }
            let level = self.seats[seat].level;
            let career = self.seats[seat].career_id;
            let held = self.seats[seat].xian_mo.held();
            // Phase 1: pre-offer seat hooks (ordered before NPC offers & scheduled cards).
            let growth = self.xianmo_round_pre_offer_seat(seat, round, &held, &tables)?;
            let inputs = SeatOfferInputs::from_parts(
                &self.seats[seat],
                &self.seats[seat].xian_mo,
                self.talents.as_deref(),
                true,
            );
            let mut rng =
                crate::offers::OfferRng::new(stream_seed(self.config.seed, seat, round, "xianmo"));
            let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
            let cards = self.cards.as_deref();
            let offer_ctx = inputs.ctx(round, level, &table_characters, cards);
            let s = &mut self.seats[seat];
            let prior = (s.xian_mo.refresh_daoyun_remaining, s.xian_mo.daoyun_4045_remaining);
            crate::xian_mo::fire_round_start_in_context(
                &tables,
                &mut s.xian_mo,
                character,
                round,
                pool,
                cards,
                &mut s.hand,
                &mut s.grid,
                &mut s.life,
                &mut s.extra_max_hp,
                &mut s.exp,
                &mut s.chance,
                level,
                career,
                Some(&offer_ctx),
                shared_single,
                &mut rng,
            )?;
            // Phase 3: post-scheduled grants (must run after fire_round_start_in_context).
            Self::xianmo_round_post_scheduled_seat(s, round, &held, growth, prior, cards);
            if let Some(picked) = s.xian_mo.strategies.iter()
                .map(|entry| entry.selected).find(|id| *id >= 1000 && !held.contains(id))
            {
                self.apply_strategy_selection(seat, picked, &tables)?;
            }
        }
        self.fire_1900_grants()?;
        Ok(())
    }

    /// Phase 1 of `xianmo_round_start`: per-seat pre-offer hooks.
    fn xianmo_round_pre_offer_seat(
        &mut self,
        seat: usize,
        round: u32,
        held: &[i64],
        tables: &crate::xian_mo::XianMoTables,
    ) -> GlobalResult<Option<i64>> {
        if held.contains(&7134) && self.seats[seat].xian_mo.bonus7134_round != round {
            let gain = tables
                .strategy(7134)
                .and_then(|r| r.other_params.first().copied())
                .unwrap_or(1);
            self.seats[seat].sword_forging_attack += gain;
            self.seats[seat].xian_mo.bonus7134_round = round;
        }
        if held.contains(&23053)
            && tables.strategy(23053).and_then(|r| r.effect_round) == Some(round)
            && self.seats[seat].xian_mo.counters.get(&23053) != Some(&1)
        {
            let s = &mut self.seats[seat];
            if let Some(element) = s.innate_element.as_deref() {
                if let Some(base) = crate::xian_mo::innate_lingzhen_card(element) {
                    s.exp -= 1;
                    s.hand.push(base + 10_000);
                }
            }
            s.xian_mo.counters.insert(23053, 1);
        }
        let growth = self.prepare_strategy_cards(seat, held, tables)?;
        if held.contains(&7137) && self.seats[seat].xian_mo.bottle7137_round != round {
            let from = tables
                .strategy(7137)
                .and_then(|r| r.effect_round)
                .unwrap_or(10);
            if round >= from {
                let removed = self.seats[seat].bottle_cards[2];
                if removed != 0 {
                    if self.pools.get(seat).and_then(|p| p.as_ref()).is_none() {
                        return Err(GlobalError::Unmodeled(
                            "xianmo 7137 pool removal needs an attached card pool".into(),
                        ));
                    }
                    if let Some(Some(pool)) = self.pools.get_mut(seat) {
                        pool.remove_family(removed, self.cards.as_deref());
                    }
                    self.seats[seat].bottle_cards[2] = 0;
                }
            }
            self.seats[seat].xian_mo.bottle7137_round = round;
        }
        if held.contains(&7107) && self.seats[seat].xian_mo.bonus7107_round != round {
            let Some(talents) = &self.talents else {
                return Err(GlobalError::Unmodeled(
                    "xianmo 7107 needs an attached talent table".into(),
                ));
            };
            if talents.held_has_talent_id(&self.seats[seat].talents, 28) {
                self.seats[seat].exp -= 1;
                self.seats[seat].hand.push(46);
            }
            self.seats[seat].xian_mo.bonus7107_round = round;
        }
        if held.contains(&7086) && !self.seats[seat].bottle_cards.contains(&0) {
            // A full bottle cannot be refilled later in the same preparation.
            self.seats[seat].xian_mo.bottle7086_round = round;
        }
        if held.contains(&7086)
            && self.seats[seat].xian_mo.bottle7086_round != round
            && self.seats[seat].bottle_cards.contains(&0)
        {
            let Some(talents) = &self.talents else {
                return Err(GlobalError::Unmodeled(
                    "xianmo 7086 needs an attached talent table".into(),
                ));
            };
            let Some(table) = &self.cards else {
                return Err(GlobalError::Unmodeled(
                    "xianmo 7086 needs an attached card table".into(),
                ));
            };
            if talents.held_has_talent_id(&self.seats[seat].talents, 199) {
                let candidates: Vec<i64> = table.star1_ids_where(|i| {
                    i.career == Some(6)
                        && !i.flags.contains(crate::cards::CardFlags::HIDDEN)
                        && i.desc.contains("[成长]")
                });
                if !candidates.is_empty() {
                    let mut rng2 = crate::offers::OfferRng::new(stream_seed(
                        self.config.seed,
                        seat,
                        round,
                        "bottle7086",
                    ));
                    let card = candidates[rng2.below(candidates.len())];
                    let s = &mut self.seats[seat];
                    let slot = s
                        .bottle_cards
                        .iter()
                        .position(|&c| c == 0)
                        .expect("empty bottle slot checked");
                    s.bottle_cards[slot] = card;
                }
            }
            self.seats[seat].xian_mo.bottle7086_round = round;
        }
        if held.contains(&7075) {
            let s = &mut self.seats[seat];
            let last = s.xian_mo.counters.get(&7075).copied().unwrap_or(0);
            let stored = s.xian_mo.temp_datas.get(&7075).copied().unwrap_or(0);
            if last != 0 && stored != 0 && i64::from(round) == last + 1 {
                s.hand.push(stored); // 7075 already stores the upgraded face.
                s.xian_mo.temp_datas.insert(7075, 0);
            }
        }
        if round == 13 && !self.seats[seat].xian_mo.refresh_talent_converted {
            if held.contains(&4042) || held.contains(&24011) || held.contains(&25013) {
                self.seats[seat].chance += self.seats[seat].xian_mo.refresh_talent_remaining;
                self.seats[seat].xian_mo.refresh_talent_remaining = 0;
            }
            self.seats[seat].xian_mo.refresh_talent_converted = true;
        }
        // 449 is free when chosen. The round hook below restores the use;
        // charge here so the actual loss also reaches life-loss talents.
        if self.seats[seat].xian_mo.scroll_retry_strategy.is_some() {
            self.pay_life_cost(seat, 1);
        }
        Ok(growth)
    }

    /// Phase 3 of `xianmo_round_start`: grants that must follow scheduled round cards.
    fn xianmo_round_post_scheduled_seat(
        s: &mut super::SeatState,
        round: u32,
        held: &[i64],
        growth: Option<i64>,
        prior: (i64, i64),
        cards: Option<&crate::cards::CardTable>,
    ) {
        // S10 r-28cdd6182b515b98: 16006 and 25008 precede the growth card.
        if let Some(card) = growth {
            s.exp -= 1;
            s.hand.push(card);
            s.xian_mo.note_card(card);
            s.xian_mo.growth30018_round = round;
        }
        // A defaulted SuanNi pick also grants charges.
        if prior != (s.xian_mo.refresh_daoyun_remaining, s.xian_mo.daoyun_4045_remaining) {
            s.sync_daoyun_charges();
        }
        // The jade pot returns after scheduled cards (e.g. 7041, 15016, 25008).
        if held.contains(&26005) {
            let last = s.xian_mo.counters.get(&26005).copied().unwrap_or(0);
            let stored = s.xian_mo.temp_datas.get(&26005).copied().unwrap_or(0);
            if last != 0 && stored != 0 && i64::from(round) - last >= 2 {
                let upgrade = cards.is_some_and(|cards| {
                    cards.get(stored).is_some_and(|info| {
                        info.flags.contains(crate::cards::CardFlags::HAS_NEXT_STAR)
                            && !info.flags.contains(crate::cards::CardFlags::NO_UPGRADE)
                    })
                });
                s.hand.push(if upgrade { stored + 10_000 } else { stored });
                s.xian_mo.temp_datas.insert(26005, 0);
            }
        }
    }
}
