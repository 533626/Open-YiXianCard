use super::*;

mod life;

impl MatchState {
    /// Preparation progress shared by the seat view and the next battle.
    /// Public counters are separate from private hand and bottle contents.
    pub fn preparation_counters(&self, s: &SeatState) -> std::collections::BTreeMap<&'static str, i64> {
        let mut out = std::collections::BTreeMap::new();
        if s.sword_forging_attack > 0 || s.talents.contains(&92) {
            out.insert("92", s.sword_forging_attack);
        }
        if s.physique_cap_wins > 0 {
            out.insert("183", s.physique_cap_wins);
        }
        if s.nourish_accumulated_life > 0 {
            out.insert("133", s.nourish_accumulated_life);
        }
        for &id in &s.talents {
            let (key, value) = match id {
                18 => ("18", i64::from(s.first_replace_free)),
                19 => ("19", s.blood_loss_counter),
                27 => ("27", i64::from(!s.talent_27_upgraded)),
                29 => {
                    let Some(step) = self.talents.as_ref().and_then(|t| t.get(29))
                        .and_then(|t| t.other_params.first()).filter(|&&n| n > 0) else { continue };
                    ("29", s.refine_count % step)
                }
                89 => ("89", s.wood_body_extra_hp),
                114 => ("114", s.blood_damage_counter),
                129 => {
                    let Some(base) = self.talents.as_ref().and_then(|t| t.get(129))
                        .and_then(|t| t.other_params.first()) else { continue };
                    ("129", (base + s.xian_mo.curiosity_cap_bonus - s.curiosity_triggers).max(0))
                }
                141 => ("141", i64::from(s.first_replace_free)),
                151 => ("151", s.loss_chance_counter),
                204 => ("204", s.fanqu_skipped_exp),
                _ => continue,
            };
            out.insert(key, value);
        }
        out
    }
}

/// The two last-stand flags belong to one battle. Of 365 original
/// no-season fixtures, only the second actor on all 25 speed ties receives
/// 17 (analysis/campaign/gen2/README.md, 赛后输入核查).
pub fn set_no_season_initiative(
    players: &mut yixian_engine::fixture::FixturePlayers,
    first: yixian_engine::PlayerSide,
    tied: bool,
) {
    for p in [&mut players.p1, &mut players.p2] {
        p.permanent_buff_temp_datas.remove("17");
        p.permanent_buff_temp_datas.remove("18");
    }
    if tied {
        let second = if first == yixian_engine::PlayerSide::P1 {
            &mut players.p2
        } else {
            &mut players.p1
        };
        second.permanent_buff_temp_datas.insert("17".into(), 1);
    }
}

pub(super) struct ReadyStock {
    pub hand: Vec<i64>,
    pub grid: Vec<i64>,
    pub exp: i64,
}

fn public_board_from_player(
    round: u32,
    seat: usize,
    player: &yixian_engine::FixturePlayer,
    ready: &[Option<ReadyStock>],
) -> PublicRoundBoard {
    PublicRoundBoard {
        round,
        seat,
        stock_confirmed: ready.get(seat).and_then(Option::as_ref).map(|s| {
            s.exp == player.last_round_exp && s.hand == player.hand_cards
                && s.grid.len() == player.active_slot_count
                && s.grid.iter().copied().eq(player.cards.iter().map(|c| c.id))
        }),
        level: player.level,
        exp: player.last_round_exp,
        extra_max_hp: player.extra_max_hp.unwrap_or_default(),
        used: player
            .cards
            .iter()
            .take(player.active_slot_count)
            .map(|c| c.id)
            .collect(),
        talents: player.talents.clone(),
        talent_temp_datas: player.talent_temp_datas.clone(),
        xian_mo_strategies: player.xian_mo_strategies.clone(),
        xian_mo_temp_datas: player.xian_mo_temp_datas.clone(),
        perms: player.permanent_buff_temp_datas.clone(),
    }
}

pub(crate) type RoundBattlesWithCaptureResult = (
    Vec<(crate::matchmaking::MatchPair, ReplaySummary)>,
    Option<Box<yixian_engine::FixturePlayer>>,
);
pub(super) type RoundBattlesWithInitiativeCaptureResult = (
    Vec<(crate::matchmaking::MatchPair, ReplaySummary, usize)>,
    RoundBattleCapture,
);

impl MatchState {
    /// The same opponent panel as campaign.s10_public.visible_last_round.
    /// No fighter on the first turn or after a failed battle. Start with an
    /// empty board in those cases, never the live or pre-menu seat.
    pub(super) fn planning_rival(&self, seat: usize) -> SeatState {
        let live = &self.seats[seat];
        let mut rival = SeatState::new(ProfileId {
            character_id: live.profile.character_id,
            career_id: 0,
        });
        rival.life = live.life;
        rival.eliminated = live.eliminated;
        let Some(b) = self.last_fighters.iter().find(|b| b.seat == seat && b.round + 1 == self.round)
        else { return rival };
        rival.level = b.level;
        rival.exp = b.exp;
        rival.extra_max_hp = b.extra_max_hp;
        rival.grid.clone_from(&b.used);
        rival.talents.extend(b.talents.iter().take(5));
        if b.perms.contains_key(PHYSIQUE) {
            for key in [PHYSIQUE, PHYSIQUE_LIMIT] {
                if let Some(&value) = b.perms.get(key) {
                    rival.perms.insert(key.into(), value);
                }
            }
        }
        rival.xian_mo.strategies = b.xian_mo_strategies.iter().copied()
            .filter(|&id| crate::xian_mo::is_public_pick(id) && id != 26001)
            .map(|id| crate::xian_mo::XianMoSelection { id: 0, pendings: vec![id], selected: id })
            .collect();
        rival
    }

    pub(super) fn planning_rivals(&self) -> Vec<SeatState> {
        (0..SEAT_COUNT).map(|seat| self.planning_rival(seat)).collect()
    }

    /// Candidate plans within a round share random draws for a fair comparison.
    /// Settlement samples a separate stream, including when seat order matches.
    pub(super) fn planning_battle_seed(&self, seat: usize, opponent: usize) -> u32 {
        stream_seed(
            0,
            seat,
            self.round,
            &format!("planning-battle:{opponent}"),
        ) as u32
    }

    pub fn build_battle_fixture(
        &self,
        p1: usize,
        p2: usize,
        first: yixian_engine::PlayerSide,
    ) -> GlobalResult<BattleFixture> {
        self.build_battle_fixture_with_grid(p1, p2, first, None)
    }

    /// Battle fixture where seat p1's formation is replaced by
    /// `grid_override` (candidate evaluation for deployment lookahead).
    pub fn build_battle_fixture_with_grid(
        &self,
        p1: usize,
        p2: usize,
        first: yixian_engine::PlayerSide,
        grid_override: Option<&[i64]>,
    ) -> GlobalResult<BattleFixture> {
        self.seat(p2)?;
        let panel = grid_override.map(|_| self.planning_rival(p2));
        self.build_battle_fixture_with_seat_override(p1, p2, first, grid_override, panel.as_ref())
    }

    /// Battle fixture where seat p1's formation is replaced by `grid_override`
    /// and p2 optionally uses `p2_override` (pre-round public opponent state).
    pub fn build_battle_fixture_with_seat_override(
        &self,
        p1: usize,
        p2: usize,
        first: yixian_engine::PlayerSide,
        grid_override: Option<&[i64]>,
        p2_override: Option<&SeatState>,
    ) -> GlobalResult<BattleFixture> {
        let mut fixture = BattleFixture {
            schema_version: 1,
            source: Some(yixian_engine::fixture::FixtureSource {
                round: Some(self.round as i64),
                game_mode: Some(2),
                synthetic_decision_fallback_seed: Some(if grid_override.is_some() || p2_override.is_some() {
                    self.planning_battle_seed(p1, p2)
                } else {
                    stream_seed(self.config.seed, p1, self.round, &format!("battle:{p2}")) as u32
                }),
                ..Default::default()
            }),
            first_player_side: first,
            decision_tape: Vec::new(),
            random_fallback_tape: Vec::new(),
            expected: yixian_engine::FixtureExpected {
                winner_side: first,
                actor_turn_count: 0,
                hp_delta_p1_minus_p2: 0,
                final_hp: None,
                final_life: None,
                life_damage: None,
            },
            max_actor_turns: None,
            historical_card_overrides: Vec::new(),
            catalog_cards: Vec::new(),
            players: yixian_engine::fixture::FixturePlayers {
                p1: self.build_fixture_player_for_seat(
                    p1,
                    None,
                    p1,
                    p2,
                    p2_override,
                    grid_override,
                    first,
                    None,
                )?,
                p2: self.build_fixture_player_for_seat(
                    p2,
                    p2_override,
                    p1,
                    p2,
                    p2_override,
                    grid_override,
                    first,
                    (grid_override.is_some() || p2_override.is_some()).then_some(&[][..]),
                )?,
            },
        };
        // Only the referee can resolve a live tie. Planning has public
        // bounds and must supply its own conditional initiative scenarios.
        if self.config.season_mechanism == NO_SEASON_MECHANISM
            && real_initiative_enabled() && grid_override.is_none() && p2_override.is_none()
        {
            let a = &self.seats[p1];
            let b = &self.seats[p2];
            let tied = self.initiative(a, &a.grid) == self.initiative(b, &b.grid);
            set_no_season_initiative(&mut fixture.players, first, tied);
        }
        Ok(fixture)
    }

    /// Build one fixture player for a battle fixture (shared by the
    /// battle-fixture constructors and the beam-deploy fast path).
    /// `grid_override` replaces the formation only when `seat == p1_seat`;
    /// `p2_override` supplies seat `p2_seat`'s public snapshot and the
    /// `armed_3013` opponent-exp lookup. Extracted verbatim from the
    /// `build_battle_fixture_with_seat_override` closure: zero semantic change.
    pub(crate) fn build_fixture_player_for_seat(
        &self,
        seat: usize,
        seat_override: Option<&SeatState>,
        p1_seat: usize,
        p2_seat: usize,
        p2_override: Option<&SeatState>,
        grid_override: Option<&[i64]>,
        first: yixian_engine::PlayerSide,
        hand_override: Option<&[i64]>,
    ) -> GlobalResult<yixian_engine::FixturePlayer> {
        let s = match seat_override {
            Some(ov) => ov,
            None => self.seat(seat)?,
        };
        let hp_level = s.level.max(s.xian_mo.retrain_through_36004);
        let base_max_hp = if self.levels.is_empty() {
            40 + 5 * (hp_level - 1)
        } else {
            self.levels
                .iter()
                .find(|l| l.level == hp_level)
                .map(|l| l.base_max_hp)
                .unwrap_or(40)
        };
        let grid_cards: &[i64] = if seat == p1_seat {
            grid_override.unwrap_or(&s.grid)
        } else {
            &s.grid
        };
        // Physical formation contract (admission: private usedCards +
        // unlockGrids): every unlocked slot is a deck card, with id 0 =
        // normal attack preserving interior/leading/trailing empties.
        // Compacting non-zero cards would shorten the cycle and speed up
        // later slots, which the real battle never does. A shortened
        // candidate override is therefore priced as deployed on the
        // parent seat: padded with normal attacks to that seat's actual
        // grid length (starts at 3, grows to 8; capped at 8 slots).
        // Unknown ids fail closed instead of being dropped/shifted.
        // The loop only reads grid_cards/s.grid; no intermediate
        // physical-vector buffer is built on this hot path.
        let physical_width = if seat == p1_seat && grid_override.is_some() {
            grid_cards.len().max(s.grid.len()).min(8)
        } else {
            grid_cards.len().min(8)
        };
        let mut cards = Vec::with_capacity(physical_width.max(1));
        for slot in 0..physical_width {
            let cid = grid_cards.get(slot).copied().unwrap_or(0);
            let def = yixian_engine::original_card_definition_by_id(cid).ok_or_else(|| {
                GlobalError::Unmodeled(format!("no battle definition for card {cid}"))
            })?;
            cards.push(def);
        }
        if cards.is_empty() {
            if let Some(def) = yixian_engine::original_card_definition_by_id(0) {
                cards.push(def);
            }
        }
        let recorded = if seat_override.is_some() {
            s.xian_mo.strategies.iter().all(|choice| choice.id == 0)
        } else {
            self.recorded_board_round[seat] == Some(self.round)
        };
        let (xian_mo_strategies, xian_mo_temp_datas) =
            crate::xian_mo::combat_strategies(&s.xian_mo, recorded)?;
        let mark = s.innate_element.as_deref();
        let mut player = yixian_engine::FixturePlayer {
            level: s.level,
            base_max_hp,
            extra_max_hp: Some(s.extra_max_hp),
            battle_start_hp: None,
            character_id: Some(s.profile.character_id),
            talents: crate::talents::battle_talents(&s.talents, mark),
            talent_resonance_id: s.talent_resonance_id,
            fate_strategies: s.fate_strategies.clone(),
            fate_strategy_temp_datas: Default::default(),
            // XianMo pass-through: public selections + tempDatas; codeless
            // battle-claims fail closed (season 0 holds nothing).
            // Only the owner and the actual battle receive this private
            // selector. Never project card pools or active picker contents.
            xian_mo_temp_arr_datas: if hand_override.is_none() && xian_mo_strategies.contains(&30005) {
                s.xian_mo.temp_arr_datas.get(&30005).and_then(|v| v.first())
                    .map(|&choice| ("30005".into(), vec![choice])).into_iter().collect()
            } else {
                Default::default()
            },
            xian_mo_strategies,
            xian_mo_temp_datas,
            active_slot_count: cards.len().max(1),
            initial_defense: 0,
            initial_anima: 0,
            initial_guard: 0,
            initial_momentum: 0,
            initial_momentum_limit: None,
            initial_agility: 0,
            initial_battle_buffs: Default::default(),
            permanent_buff_temp_datas: s.perms.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            current_permanent_buff_temp_datas: None,
            current_talent_temp_datas: None,
            talent_temp_datas: {
                let mut tt: std::collections::BTreeMap<_, _> = self.preparation_counters(s)
                    .into_iter().map(|(k, v)| (k.to_owned(), v)).collect();
                if let Some(table) = &self.talents {
                    if table.held_has_talent_id(&s.talents, 105) {
                        tt.insert("105".to_string(), if s.jiangsha_used { 0 } else { 1 });
                    }
                    for tid in [7, 65, 83, 154] {
                        if table.held_has_talent_id(&s.talents, tid) {
                            tt.insert(
                                tid.to_string(),
                                s.remaining_life_lock(tid),
                            );
                        }
                    }
                }
                tt
            },
            talent_card_params: {
                let mut tcp = std::collections::BTreeMap::new();
                // BattleCharacter.GetLingWuCards reads 189.commonParams when
                // 192 is active. Only a real fight or the owner gets the list.
                if hand_override.is_none() && s.talents.contains(&192)
                    && !s.xian_mo.wujian_learned.is_empty()
                {
                    tcp.insert("189".into(), s.xian_mo.wujian_learned.clone());
                }
                // 199 reads slot one, plus slot two with 309/23058.
                // Empty slots must not shift later elements to the left.
                if s.bottle_cards.iter().any(|&c| c != 0) || s.talents.contains(&199) {
                    tcp.insert("199".to_string(), s.bottle_cards.to_vec());
                }
                tcp
            },
            last_round_used_card_base_ids: cards
                .iter()
                .map(|c| crate::cards::base_id(c.id))
                .collect(),
            last_round_life: Some(s.life),
            last_round_exp: s.exp,
            hand_cards: hand_override.unwrap_or(&s.hand).to_vec(),
            used_ke_yin_cards: Vec::new(),
            is_mirror: false,
            resonance_talent_flags: s.resonance_flags.clone(),
            cards,
        };
        if s.physique_noheal > 0 {
            let entry = player
                .permanent_buff_temp_datas
                .entry(PHYSIQUE.to_string())
                .or_insert(0);
            if *entry < s.physique_noheal {
                *entry = s.physique_noheal;
            }
        }
        if s.xian_mo.physique_cap_bonus > 0 {
            *player
                .permanent_buff_temp_datas
                .entry(PHYSIQUE_LIMIT.to_string())
                .or_insert(0) += s.xian_mo.physique_cap_bonus;
        }
        if s.xian_mo.armed_3013 && !recorded {
            let seat_first = if seat == p1_seat {
                first == yixian_engine::PlayerSide::P1
            } else {
                first == yixian_engine::PlayerSide::P2
            };
            let opp_exp = if seat == p1_seat {
                p2_override
                    .map(|o| o.exp)
                    .unwrap_or_else(|| self.seats.get(p2_seat).map(|o| o.exp).unwrap_or(s.exp))
            } else {
                self.seats.get(p1_seat).map(|o| o.exp).unwrap_or(s.exp)
            };
            let op = self
                .xianmo
                .as_ref()
                .and_then(|tb| tb.strategy(3013))
                .and_then(|r| r.other_params.first().copied())
                .unwrap_or(10);
            let charges = s.xian_mo.charges_3013.max(1);
            *player.permanent_buff_temp_datas.entry("20078".into()).or_default() += charges;
            if seat_first || s.exp == opp_exp {
                // The battle engine applies 10060 to HP and maximum HP on start.
                *player.permanent_buff_temp_datas.entry("10060".into()).or_default() += op * charges;
            } else {
                *player
                    .permanent_buff_temp_datas
                    .entry("17".to_string())
                    .or_insert(0) += 1;
            }
        }
        Ok(player)
    }

    /// Run a battle without an expectation (env-generated fixtures).
    pub fn run_battle(&self, fixture: &BattleFixture) -> GlobalResult<ReplaySummary> {
        if self.phase != GamePhase::Battle {
            return Err(GlobalError::WrongPhase {
                action: ActionKind::Pass,
                phase: self.phase,
            });
        }
        run_replay_fixture(fixture).map_err(|e| GlobalError::Battle(e.to_string()))
    }

    /// Battle sub-state: delegate to the only battle implementation and,
    /// when the fixture carries an expectation, require the exact triple
    /// (winner / actorTurn / hpDelta) plus quad life fields when expected,
    /// used by replay admission.
    pub fn resolve_battle(&self, fixture: &BattleFixture) -> GlobalResult<ReplaySummary> {
        if self.phase != GamePhase::Battle {
            return Err(GlobalError::WrongPhase {
                action: ActionKind::Pass,
                phase: self.phase,
            });
        }
        let summary =
            run_replay_fixture(fixture).map_err(|e| GlobalError::Battle(e.to_string()))?;
        if !summary.matches_fixture(fixture) {
            return Err(GlobalError::Battle(format!(
                "battle triple mismatch: winner={:?} actorTurn={} hpDelta={}",
                summary.winner_side, summary.actor_turn_count, summary.hp_delta_p1_minus_p2
            )));
        }
        Ok(summary)
    }

    /// Replace marked seats with a recorded puppet board. Called after plans
    /// so beam still saw last round's public grid, and before battles so the
    /// fight uses this round's puppet formation. Life is left alone.
    pub fn apply_puppet_overlay(&mut self) {
        self.restore_puppet_seats();
        let snaps = std::mem::take(&mut self.puppet_overlay);
        if self.phase == GamePhase::MatchEnd {
            return;
        }
        for (seat, snap) in snaps.into_iter().enumerate() {
            let Some(snap) = snap else { continue };
            if seat >= self.seats.len() || self.seats[seat].eliminated {
                continue;
            }
            if snap
                .grid
                .iter()
                .take(8)
                .any(|&c| yixian_engine::original_card_definition_by_id(c).is_none())
            {
                continue;
            }
            let grid: Vec<i64> = snap.grid.iter().copied().take(8).collect();
            if grid.is_empty() {
                continue;
            }
            let hand: Vec<i64> = snap
                .hand
                .iter()
                .copied()
                .filter(|&c| c > 0 && yixian_engine::original_card_definition_by_id(c).is_some())
                .collect();
            let s = &mut self.seats[seat];
            // Even battle-end hooks can draw. A recorded fighter must never
            // consume the simulated seat's stock or unlock a different sect.
            let pool = self.pools.get_mut(seat).and_then(Option::take);
            let had_temp_datas = snap.talent_temp_datas.is_some();
            self.puppet_backups.push((seat, s.clone(), pool, had_temp_datas));
            s.level = snap.level.max(1);
            s.exp = snap.exp;
            s.extra_max_hp = snap.extra_max_hp;
            s.talents = snap.talents;
            s.innate_element = snap.innate_element;
            s.fzjx_careers = snap.fzjx_careers;
            s.wujian_cards = [0; 3];
            s.xian_mo.wujian_learned = snap.talent_card_params.get("189")
                .into_iter().flatten().copied().filter(|&id| id > 0)
                .map(crate::cards::base_id).collect();
            s.bottle_cards = [0; 3];
            if let Some(slots) = snap.talent_card_params.get("199") {
                for (slot, &id) in s.bottle_cards.iter_mut().zip(slots) {
                    *slot = id.max(0);
                }
            }
            s.fate_strategies = snap.fate_strategies;
            s.talent_resonance_id = snap.talent_resonance_id;
            s.resonance_flags = snap.resonance_talent_flags;
            s.xian_mo.retrain_through_36004 = 0;
            s.first_replace_free = false;
            s.curiosity_triggers = 0;
            s.xian_mo.curiosity_cap_bonus = 0;
            s.talent_27_upgraded = false;
            s.sword_forging_attack = 0;
            s.nourish_accumulated_life = 0;
            s.wood_body_extra_hp = 0;
            s.refine_count = 0;
            s.fanqu_skipped_exp = 0;
            s.physique_cap_wins = 0;
            s.blood_damage_counter = 0;
            s.blood_loss_counter = 0;
            s.loss_chance_counter = 0;
            if let Some(temp) = snap.talent_temp_datas {
                s.survival_used.clear();
                s.life_lock_used = false;
                s.jiangsha_used = false;
                for id in [7, 65, 83, 154] {
                    let Some(&left) = temp.get(&id.to_string()) else { continue };
                    s.survival_used.retain(|&used| used != id);
                    let max = s.remaining_life_lock(id);
                    s.survival_used.extend((left.clamp(0, max)..max).map(|_| id));
                    s.life_lock_used = !s.survival_used.is_empty();
                }
                if let Some(&left) = temp.get("105") {
                    s.jiangsha_used = left == 0;
                }
                if let Some(&v) = temp.get("18").or_else(|| temp.get("141")) {
                    s.first_replace_free = v == 1;
                }
                if let Some(&remaining) = temp.get("129") {
                    let base = self.talents.as_ref().and_then(|t| t.get(129))
                        .and_then(|t| t.other_params.first()).copied().unwrap_or(9);
                    s.xian_mo.curiosity_cap_bonus = (remaining - base).max(0);
                    s.curiosity_triggers = (base - remaining).max(0);
                }
                s.talent_27_upgraded = temp.get("27") == Some(&0);
                s.sword_forging_attack = temp.get("92").copied().unwrap_or(0);
                s.nourish_accumulated_life = temp.get("133").copied().unwrap_or(0);
                s.wood_body_extra_hp = temp.get("89").copied().unwrap_or(0);
                s.refine_count = temp.get("29").copied().unwrap_or(0);
                s.fanqu_skipped_exp = temp.get("204").copied().unwrap_or(0);
                s.physique_cap_wins = temp.get("183").copied().unwrap_or(0);
                s.blood_damage_counter = temp.get("114").copied().unwrap_or(0);
                s.blood_loss_counter = temp.get("19").copied().unwrap_or(0);
                s.loss_chance_counter = temp.get("151").copied().unwrap_or(0);
            }
            s.hand = hand;
            if snap.character_id > 0 {
                s.profile.character_id = snap.character_id;
            }
            if snap.career_id > 0 {
                s.profile.career_id = snap.career_id;
            }
            // The recorded board supersedes physique earned in the simulated fight.
            s.physique_noheal = snap.perms.get(PHYSIQUE).copied().unwrap_or(0);
            s.xian_mo.physique_cap_bonus = 0;
            s.perms = snap.perms.into_iter().collect();
            // Empty recorded selections must not inherit the displaced player's
            // enchantments or armed dragon soul. Recorded buffs already include it.
            {
                self.recorded_board_round[seat] = Some(self.round);
                s.xian_mo.strategies = snap
                    .xian_mo_strategies
                    .into_iter()
                    .filter(|&id| crate::xian_mo::is_public_pick(id) && id != 26001)
                    .map(|id| crate::xian_mo::XianMoSelection {
                        id: 0,
                        pendings: vec![id],
                        selected: id,
                    })
                    .collect();
                s.xian_mo.temp_datas = snap.xian_mo_temp_datas;
                // The replay already accounts for all refreshes and receipts.
                let held = s.xian_mo.held();
                let remaining = |id, key: &str| {
                    if held.contains(&id) { s.perms.get(key).copied().unwrap_or(0) } else { 0 }
                };
                s.xian_mo.refresh_daoyun_remaining = remaining(4043, "20068");
                s.xian_mo.daoyun_4045_remaining = remaining(4045, "20054");
                s.xian_mo.refresh_daoyun_converted = held.contains(&4043)
                    && self.round >= 15 && s.xian_mo.refresh_daoyun_remaining == 0;
                // A recorded board carries no payment from the simulated seat.
                s.xian_mo.transformed_34001 = false;
                s.xian_mo.temp_arr_datas.remove(&30005);
                if held.contains(&30005) {
                    if let Some(&choice) = snap.xian_mo_temp_arr_datas.get("30005")
                        .and_then(|v| v.first()).filter(|&&id| (1..=6).contains(&id))
                    {
                        s.xian_mo.temp_arr_datas.insert(30005, vec![choice]);
                    }
                }
            }
            let mut g = grid;
            if g.len() < s.grid.len() {
                g.resize(s.grid.len(), 0);
            }
            s.grid = g;
        }
    }

    pub(super) fn restore_puppet_seats(&mut self) {
        for (seat, original, pool, had_temp_datas) in self.puppet_backups.drain(..) {
            let s = &mut self.seats[seat];
            let fighter = std::mem::replace(s, original);
            // Keep the battle result, including spent one-shot protections
            // when the snapshot did not override them with recorded state.
            s.life = fighter.life;
            if !had_temp_datas {
                s.life_lock_used = fighter.life_lock_used;
                s.survival_used = fighter.survival_used;
                s.jiangsha_used = fighter.jiangsha_used;
            }
            s.xian_mo.armed_3013 = fighter.xian_mo.armed_3013;
            s.xian_mo.charges_3013 = fighter.xian_mo.charges_3013;
            s.eliminated = fighter.eliminated;
            s.placement = fighter.placement;
            s.last_opponent_grid = fighter.last_opponent_grid;
            if let Some(slot) = self.pools.get_mut(seat) {
                *slot = pool;
            }
            self.recorded_board_round[seat] = None;
        }
    }

    /// Pair the current round among all non-eliminated seats using the internal Matchmaker.
    pub fn pair_current_round(&mut self) -> GlobalResult<Vec<crate::matchmaking::MatchPair>> {
        let alive: Vec<usize> = self
            .seats
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.eliminated)
            .map(|(i, _)| i)
            .collect();
        let pair_seed = stream_seed(self.config.seed, 0, self.round, "matchmaking");
        self.matchmaker.pair_round(self.round, &alive, pair_seed)
    }

    /// Public preview of each seat's upcoming opponent for the current round
    /// (matches live `GameStatus.next_opp` UI; does not mutate matchmaker state
    /// and never peeks at opponent current-round actions).
    pub fn peek_next_opponents(&self) -> [Option<usize>; SEAT_COUNT] {
        let mut out = [None; SEAT_COUNT];
        if self.phase == GamePhase::MatchEnd {
            return out;
        }
        let alive: Vec<usize> = self
            .seats
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.eliminated)
            .map(|(i, _)| i)
            .collect();
        if alive.len() < 2 {
            return out;
        }
        let pair_seed = stream_seed(self.config.seed, 0, self.round, "matchmaking");
        if let Ok(pairs) = self
            .matchmaker
            .clone()
            .pair_round(self.round, &alive, pair_seed)
        {
            for pair in pairs {
                if pair.is_mirror {
                    out[pair.p1] = Some(pair.p2);
                } else {
                    out[pair.p1] = Some(pair.p2);
                    out[pair.p2] = Some(pair.p1);
                }
            }
        }
        out
    }

    /// Run all paired battles for the current round and settle damage/eliminations.
    /// In mirror battles (is_mirror == true), p1 is the live lone player and p2 is
    /// the ghost copy: p1 takes damage and triggers talent draws if losing, while p2
    /// is completely immune to damage and life changes.
    pub fn run_round_battles(
        &mut self,
    ) -> GlobalResult<Vec<(crate::matchmaking::MatchPair, ReplaySummary)>> {
        Ok(self.run_round_battles_with_capture(false)?.0)
    }

    /// Same as [`Self::run_round_battles`], optionally capturing the
    /// learner seat's (seat 0) real played `FixturePlayer`.
    ///
    /// When `capture_own_board` is false this is exactly
    /// `run_round_battles`: no fixture is inspected or moved after the
    /// replay. When true, the side is moved out of the fixture that
    /// was actually passed to `run_replay_fixture` (after entry hooks,
    /// deployment, overlay and tie initiative) — never rebuilt — and
    /// returned as the second element. It is seat 0's p1 side, or its
    /// p2 side only in a non-mirror battle; a mirror ghost (p2) is
    /// never captured, and there is no capture when seat 0 does not
    /// fight or its battle fails.
    pub fn run_round_battles_with_capture(
        &mut self,
        capture_own_board: bool,
    ) -> GlobalResult<RoundBattlesWithCaptureResult> {
        let (results, capture) =
            self.run_round_battles_with_capture_options(capture_own_board, false)?;
        Ok((results, capture.own_board))
    }

    /// Same as [`Self::run_round_battles_with_capture`], allowing callers to
    /// also capture per-fighter public combat configurations (`publicBoards`)
    /// from the exact `FixturePlayer` instances passed to `run_replay_fixture`.
    pub fn run_round_battles_with_capture_options(
        &mut self,
        capture_own_board: bool,
        capture_public_boards: bool,
    ) -> GlobalResult<(
        Vec<(crate::matchmaking::MatchPair, ReplaySummary)>,
        RoundBattleCapture,
    )> {
        let (results, capture) = self.run_round_battles_with_initiative_options(
            capture_own_board,
            capture_public_boards,
            &[],
        )?;
        Ok((
            results
                .into_iter()
                .map(|(pair, summary, _)| (pair, summary))
                .collect(),
            capture,
        ))
    }

    pub(super) fn run_round_battles_with_initiative_options(
        &mut self,
        capture_own_board: bool,
        capture_public_boards: bool,
        ready: &[Option<ReadyStock>],
    ) -> GlobalResult<RoundBattlesWithInitiativeCaptureResult> {
        let result = self.fight_round(capture_own_board, capture_public_boards, ready);
        self.restore_puppet_seats();
        result
    }

    fn fight_round(
        &mut self,
        capture_own_board: bool,
        capture_public_boards: bool,
        ready: &[Option<ReadyStock>],
    ) -> GlobalResult<RoundBattlesWithInitiativeCaptureResult> {
        if self.phase != GamePhase::Battle {
            return Err(GlobalError::WrongPhase {
                action: ActionKind::Pass,
                phase: self.phase,
            });
        }
        self.record_2014_battle_entry();
        self.record_30021_battle_entry();
        self.record_23086_battle_entry()?;
        let pairs = self.pair_current_round()?;
        let mut results = Vec::with_capacity(pairs.len());
        let current_round = self.round;

        let pre_battle_grids: Vec<Vec<i64>> = self
            .seats
            .iter()
            .map(|s| if s.eliminated { Vec::new() } else { s.grid.clone() })
            .collect();

        use rayon::prelude::*;
        let computed: Vec<GlobalResult<_>> =
            pairs
                .par_iter()
                .map(|pair| {
                    let tie_p1 =
                        stream_seed(self.config.seed, pair.p1, current_round, "initiative").is_multiple_of(2);
                    let first_side = if real_initiative_enabled() {
                        let s1 = &self.seats[pair.p1];
                        let s2 = &self.seats[pair.p2];
                        self.resolve_first_side_with(s1, &s1.grid, s2, &s2.grid, tie_p1)
                    } else if tie_p1 {
                        yixian_engine::PlayerSide::P1
                    } else {
                        yixian_engine::PlayerSide::P2
                    };
                    let mut fixture = self.build_battle_fixture(pair.p1, pair.p2, first_side)?;
                    fixture.players.p2.is_mirror = pair.is_mirror;
                    let summary = run_replay_fixture(&fixture)
                        .map_err(|e| GlobalError::Battle(e.to_string()))?;
                    let mut captured_public = vec![public_board_from_player(
                        current_round, pair.p1, &fixture.players.p1, ready,
                    )];
                    if !pair.is_mirror {
                        captured_public.push(public_board_from_player(
                            current_round, pair.p2, &fixture.players.p2, ready,
                        ));
                    }
                    let own = if capture_own_board && pair.p1 == 0 {
                        Some(Box::new(fixture.players.p1))
                    } else if capture_own_board && pair.p2 == 0 && !pair.is_mirror {
                        Some(Box::new(fixture.players.p2))
                    } else {
                        None
                    };
                    Ok((first_side, summary, own, captured_public))
                })
                .collect();
        let mut capture = RoundBattleCapture::default();
        self.last_battle_errors = vec![String::new(); pairs.len()];
        for (idx, (pair, computed)) in pairs.into_iter().zip(computed).enumerate() {
            let (first_side, summary, captured, captured_public) = match computed {
                Ok(pair_result) => pair_result,
                Err(e) => {
                    self.last_battle_errors[idx] = e.to_string();
                    let first_seat = pair.p1;
                    results.push((
                        pair,
                        ReplaySummary {
                            winner_side: yixian_engine::PlayerSide::P1,
                            actor_turn_count: -1,
                            hp_delta_p1_minus_p2: 0,
                            final_life: None,
                            life_damage: None,
                            life_detail: None,
                            battle_end_intents: yixian_engine::BattleEndIntents {
                                p1: yixian_engine::SideEndIntents {
                                    played_base_ids: Vec::new(),
                                    played_card_stars: Vec::new(),
                                    doubled_effect_base_ids: Vec::new(),
                                    doubled_effect_stars: Vec::new(),
                                    jin_mao_shu_draws: 0,
                                    san_wei_huan_replace: 0,
                                    card_rewards: None,
                                    end_debuff_stacks: 0,
                                    end_anima: 0,
                                    end_hexagram: 0,
                                    end_7011_frenzy: 0,
                                    end_7110_upgrades: 0,
                                    end_physique: 0,
                                    physique_cap_gain: 0,
                                    permanent_changes: Vec::new(),
                                    end_deck_ids: Vec::new(),
                                },
                                p2: yixian_engine::SideEndIntents {
                                    played_base_ids: Vec::new(),
                                    played_card_stars: Vec::new(),
                                    doubled_effect_base_ids: Vec::new(),
                                    doubled_effect_stars: Vec::new(),
                                    jin_mao_shu_draws: 0,
                                    san_wei_huan_replace: 0,
                                    card_rewards: None,
                                    end_debuff_stacks: 0,
                                    end_anima: 0,
                                    end_hexagram: 0,
                                    end_7011_frenzy: 0,
                                    end_7110_upgrades: 0,
                                    end_physique: 0,
                                    physique_cap_gain: 0,
                                    permanent_changes: Vec::new(),
                                    end_deck_ids: Vec::new(),
                                },
                            },
                        },
                        first_seat,
                    ));
                    continue;
                }
            };

            if let Some(captured) = captured {
                capture.own_board = Some(captured);
            }
            capture.public_boards.extend(captured_public);
            let first_seat = match first_side {
                yixian_engine::PlayerSide::P1 => pair.p1,
                yixian_engine::PlayerSide::P2 => pair.p2,
            };
            self.settle_battle_summary(pair, first_side, &summary)?;
            self.seats[pair.p1].last_opponent_grid = pre_battle_grids[pair.p2].clone();
            if !pair.is_mirror {
                self.seats[pair.p2].last_opponent_grid = pre_battle_grids[pair.p1].clone();
            }
            results.push((pair, summary, first_seat));
        }

        capture.public_boards.sort_by_key(|b| b.seat);
        self.last_fighters = if capture_public_boards {
            capture.public_boards.clone()
        } else {
            std::mem::take(&mut capture.public_boards)
        };
        Ok((results, capture))
    }

    /// Hydrate pre-battle `talentTempDatas` counters onto a seat (used by
    /// battle-window verification so already-triggered one-shot talents such as
    /// 27 龙鳞 do not re-fire during settlement).
    pub fn hydrate_talent_temp_datas(
        &mut self,
        seat: usize,
        temp: &std::collections::BTreeMap<String, i64>,
    ) {
        let Some(s) = self.seats.get_mut(seat) else { return };
        if let Some(&left) = temp.get("105") {
            s.jiangsha_used = left == 0;
        }
        if let Some(&v) = temp.get("18").or_else(|| temp.get("141")) {
            s.first_replace_free = v == 1;
        }
        if let Some(&remaining) = temp.get("129") {
            let base = self
                .talents
                .as_ref()
                .and_then(|t| t.get(129))
                .and_then(|t| t.other_params.first())
                .copied()
                .unwrap_or(9);
            s.xian_mo.curiosity_cap_bonus = (remaining - base).max(0);
            s.curiosity_triggers = (base - remaining).max(0);
        }
        s.talent_27_upgraded = temp.get("27") == Some(&0);
        s.sword_forging_attack = temp.get("92").copied().unwrap_or(0);
        s.nourish_accumulated_life = temp.get("133").copied().unwrap_or(0);
        s.wood_body_extra_hp = temp.get("89").copied().unwrap_or(0);
        s.refine_count = temp.get("29").copied().unwrap_or(0);
        s.fanqu_skipped_exp = temp.get("204").copied().unwrap_or(0);
        s.physique_cap_wins = temp.get("183").copied().unwrap_or(0);
        s.blood_damage_counter = temp.get("114").copied().unwrap_or(0);
        s.blood_loss_counter = temp.get("19").copied().unwrap_or(0);
        s.loss_chance_counter = temp.get("151").copied().unwrap_or(0);
    }

    /// Apply the production battle-window settlement to a recorded pair.
    /// The caller supplies an independently computed engine summary; no
    /// round advancement, new matchmaking or observed after-state is used.
    pub fn settle_battle_summary(
        &mut self,
        pair: crate::matchmaking::MatchPair,
        first_side: yixian_engine::PlayerSide,
        summary: &ReplaySummary,
    ) -> GlobalResult<()> {
        let current_round = self.round;
        let first_seat = match first_side {
            yixian_engine::PlayerSide::P1 => pair.p1,
            yixian_engine::PlayerSide::P2 => pair.p2,
        };
        if (!pair.is_mirror || first_side == yixian_engine::PlayerSide::P1)
            && self.seats[first_seat]
                .xian_mo
                .strategies
                .iter()
                .any(|selection| selection.selected == 7110)
        {
            self.seats[first_seat].chance += 1;
        }
        let p1_won = summary.winner_side == yixian_engine::PlayerSide::P1;
        let hp_delta_abs = summary.hp_delta_p1_minus_p2.abs() as f64;
        let exact = match (&summary.final_life, &summary.life_detail) {
            (Some(ends), Some(detail)) => Some((ends.p1, ends.p2, detail)),
            _ => None,
        };

        let winner = if p1_won { pair.p1 } else { pair.p2 };
        let fighters = [
            (
                pair.p1,
                p1_won,
                exact.map(|(end, _, detail)| (end, detail)),
                &summary.battle_end_intents.p1,
            ),
            (
                pair.p2,
                !p1_won,
                exact.map(|(_, end, detail)| (end, detail)),
                &summary.battle_end_intents.p2,
            ),
        ];
        let real = &fighters[..if pair.is_mirror { 1 } else { 2 }];
        let mut dealt = 0;
        for &(seat, won, life, _) in real {
            if won {
                self.apply_win(
                    seat,
                    life.map(|(end, _)| end),
                    life.and_then(|(_, detail)| detail.winner_survival_talent),
                );
            } else {
                dealt = self.apply_loss(
                    seat,
                    life,
                    hp_delta_abs,
                    current_round,
                    (!pair.is_mirror).then_some(winner),
                )?;
            }
        }
        if !pair.is_mirror || p1_won {
            self.apply_2011_win_chance_bonus(winner);
            self.record_battle_win(winner);
            // 30008 counts the winner's pre-mitigation damage even if
            // the opponent is a mirror and its real seat loses no life.
            let base = summary.life_detail.as_ref().map_or(dealt, |detail| detail.base_damage);
            self.accum_threshold_draws(winner, base, 30008, 30);
            // The real winner's 114 uses damage before the loser's mitigation,
            // even against a mirror. A copied fighter never receives a draw.
            self.trigger_blood_damage(winner, base);
        }
        for &(seat, _, _, intents) in real {
            self.apply_battle_end_intents(seat, intents, false);
        }
        for &(seat, _, _, intents) in real {
            self.apply_post_battle_hooks(seat, intents.end_7011_frenzy > 0);
        }
        for &(seat, won, _, _) in real {
            self.record_sword_forging_after_battle(seat, won);
        }
        self.apply_23054_chance_bonus(&pair);
        for &(seat, _, _, _) in real {
            self.seats[seat].xian_mo.armed_3013 = false;
            self.seats[seat].xian_mo.charges_3013 = 0;
        }
        Ok(())
    }

    /// 2011 winner half: `自身加1次换牌机会` on every win (exact and
    /// fallback alike). Mirror ghost wins grant nothing.
    pub(super) fn apply_2011_win_chance_bonus(&mut self, winner: usize) {
        if self
            .seats
            .get(winner)
            .map(|s| s.xian_mo.held().contains(&2011))
            .unwrap_or(false)
        {
            self.seats[winner].chance += 1;
        }
    }

    /// 有缘人 benefits both fighters even when the holder is the mirror.
    /// Only the real participant receives resources in a mirror fight.
    pub(super) fn apply_23054_chance_bonus(&mut self, pair: &crate::matchmaking::MatchPair) {
        if [pair.p1, pair.p2].into_iter().any(|seat| {
            self.seats[seat].xian_mo.strategies.iter().any(|s| s.selected == 23054)
        }) {
            self.seats[pair.p1].chance += 1;
            if !pair.is_mirror {
                self.seats[pair.p2].chance += 1;
            }
        }
    }

    /// Apply win-triggered resources before battle-end physique is carried.
    pub(super) fn record_battle_win(&mut self, winner: usize) {
        let Some(s) = self.seats.get_mut(winner) else { return };
        if s.xian_mo.held().contains(&23052) {
            s.xian_mo.wins_23052 += 1;
            *s.xian_mo.temp_datas.entry(23052).or_default() += 1;
        }
        self.apply_talent_result(winner, true, self.round);
    }

    /// 92 and 23043 appear on the next deal. The battle-end snapshot
    /// still has the old 92 value, even when 31010 paid immediately.
    pub(super) fn settle_sword_forging(&mut self, seat: usize) {
        let Some(won) = self.seats[seat].pending_forging_win.take() else { return };
        let has92 = self
            .talents
            .as_ref()
            .map(|tb| tb.held_has_talent_id(&self.seats[seat].talents, 92))
            .unwrap_or(false);
        let uncapped = self.seats[seat]
            .xian_mo
            .held()
            .iter()
            .any(|id| matches!(id, 7012 | 7134 | 23043));
        if has92 {
            if self.seats[seat].talent_resonance_id == Some(13) && self.round + 1 >= 9 {
                self.seats[seat].sword_forging_attack += 2;
            } else if uncapped {
                self.seats[seat].sword_forging_attack += 1;
            } else {
                let cap = self
                    .talents
                    .as_ref()
                    .and_then(|tb| tb.find_by_talent_id(&self.seats[seat].talents, 92))
                    .and_then(|i| i.other_params.first().copied())
                    .unwrap_or(18);
                self.seats[seat].sword_forging_attack =
                    (self.seats[seat].sword_forging_attack + 1).min(cap);
            }
        }
        let from_round = if won && self.seats[seat].xian_mo.held().contains(&23043) {
            self.xianmo
                .as_ref()
                .and_then(|tb| tb.strategy(23043))
                .and_then(|r| r.effect_round)
                .unwrap_or(3)
        } else {
            u32::MAX
        };
        if self.round >= from_round {
            *self.seats[seat].perms.entry("20088".into()).or_default() += 1;
        }
    }

    pub(super) fn record_sword_forging_after_battle(&mut self, seat: usize, won: bool) {
        let Some(s) = self.seats.get_mut(seat).filter(|s| !s.eliminated) else { return };
        let has_23043 = s.xian_mo.held().contains(&23043);
        if has_23043 {
            let from = self.xianmo.as_ref().and_then(|t| t.strategy(23043))
                .and_then(|row| row.effect_round).unwrap_or(3);
            if self.round >= from {
                s.xian_mo.temp_datas.insert(23043, i64::from(won));
                s.xian_mo.counters.entry(23043).or_insert(0);
            }
        }
        if s.talents.contains(&92) || has_23043 {
            s.pending_forging_win = Some(won);
        }
        // XianMoStrategyDesc_31010 (build 27644787): from round 6, if card 19 is
        // still unnamed (none of talents 10096/20096/30096), permanently +otherParams[0]
        // attack at battle end.
        if self.round >= 6 && self.seats[seat].xian_mo.held().contains(&31010) {
            let named = self.seats[seat]
                .talents
                .iter()
                .any(|t| matches!(t, 10_096 | 20_096 | 30_096));
            if !named {
                let gain = self
                    .xianmo
                    .as_ref()
                    .and_then(|tb| tb.strategy(31010))
                    .and_then(|r| r.other_params.first().copied())
                    .unwrap_or(1);
                *self.seats[seat].perms.entry("20088".into()).or_default() += gain;
            }
        }
    }

    /// 2013 step-level use: raise physique to `cap - op[0]` (never
    /// decreases). `cap = effective_physique_cap()`.
    pub(super) fn step_2013_physique_use(&mut self, seat: usize) -> GlobalResult<()> {
        let Some(tables) = self.xianmo.clone() else {
            return Err(GlobalError::Unmodeled(
                "xianmo use needs attached xianmo tables".into(),
            ));
        };
        let row = tables.strategy(2013).ok_or_else(|| {
            GlobalError::Unmodeled("xianmo strategy 2013 has no config row".into())
        })?;
        if self.seats[seat].xian_mo.pending_card_pick.is_some() {
            return Err(GlobalError::IllegalAction(
                "xianmo card pick is still pending; resolve it before using another strategy"
                    .into(),
            ));
        }
        if !self.seats[seat].xian_mo.held().contains(&2013) {
            return Err(GlobalError::IllegalAction(
                "xianmo 2013 is not held".into(),
            ));
        }
        let limit = row.count_param.ok_or_else(|| {
            GlobalError::Unmodeled("xianmo strategy 2013 has no countParam".into())
        })?;
        let used = self.seats[seat]
            .xian_mo
            .counters
            .get(&2013)
            .copied()
            .unwrap_or(0);
        if used >= limit {
            return Err(GlobalError::IllegalAction(format!(
                "xianmo 2013 uses exhausted ({used} >= {limit})"
            )));
        }
        let op0 = row.other_params.first().copied().unwrap_or(5);
        let s = &mut self.seats[seat];
        let cap = s.effective_physique_cap();
        let target = (cap - op0).max(0);
        if s.physique_noheal < target {
            s.physique_noheal = target;
        }
        let cur = s.perms.entry(PHYSIQUE.to_string()).or_insert(0);
        if *cur < target {
            *cur = target;
        }
        s.xian_mo.counters.insert(2013, used + 1);
        Ok(())
    }

    /// Post-battle hooks for one real fighter: `7038` Lv1 palm upgrade
    /// and `7011` adjacent-sword draws. Mirror ghosts (p2) never call
    /// this (they did not fight).
    pub(super) fn apply_post_battle_hooks(&mut self, seat: usize, pending_frenzy: bool) {
        let cards = self.cards.clone();
        let cards_ref = cards.as_deref();
        {
            let held_7038 = self.seats[seat].xian_mo.held().contains(&7038);
            if held_7038 {
                let s = &mut self.seats[seat];
                crate::xian_mo::apply_post_battle_7038(
                    &s.xian_mo,
                    cards_ref,
                    &mut s.grid,
                );
            }
        }
        let mut rng = crate::offers::OfferRng::new(stream_seed(
            self.config.seed,
            seat,
            self.round,
            "settle",
        ));
        let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
        {
            let s = &mut self.seats[seat];
            crate::xian_mo::apply_post_battle_7011_with_frenzy(
                &s.xian_mo,
                cards_ref,
                pool,
                &s.grid,
                &mut s.hand,
                &mut s.exp,
                &mut rng,
                pending_frenzy,
            );
        }
    }

    /// BattleExecuter marks a Consume card skipped for this fight. The next
    /// CardPanel reloads the paid slots unchanged, including duplicates and
    /// gaps. Only real seats pay exp, draw (12-cap), then gain uncapped cards.
    pub(super) fn apply_battle_end_intents(
        &mut self,
        seat: usize,
        side: &yixian_engine::SideEndIntents,
        ghost: bool,
    ) {
        if ghost || seat >= self.seats.len() {
            return;
        }
        if self.seats[seat].talent_resonance_id == Some(96)
            && self.seats[seat].talents.contains(&10_096) && side.played_base_ids.contains(&19)
        {
            self.resonance_named(seat, "狂剑", 1, 1);
        }
        let s = &mut self.seats[seat];
        if s.xian_mo.held().contains(&7110) {
            // The engine counts actual upgrades, not cards attempted.
            s.xian_mo.temp_datas.insert(7110, side.end_7110_upgrades);
        }
        let rewards = side.card_rewards.unwrap_or_default();
        s.extra_max_hp += rewards.permanent_hp;
        s.chance += side.san_wei_huan_replace + rewards.exchanges;
        // Keep only explicit, slot-matched changes. Temporary copies and
        // ordinary combat upgrades are absent from this list.
        for &(slot, from, to) in &side.permanent_changes {
            if let Some(id) = s.grid.get_mut(slot) {
                if *id == from {
                    *id = to;
                }
            }
        }
        let planned = Self::plan_settle(self.cards.as_deref(), &s.grid, side);
        let grants_from = s.hand.len();
        s.exp -= planned.exp_pay;
        if planned.draws > 0 {
            let limit = self.effective_hand_cap_for_seat(seat);
            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                let s = &mut self.seats[seat];
                let sect = s.profile.character_id / 1_000_000;
                let (career, level) = (s.career_id, s.level);
                for index in 0..planned.draws {
                    if s.hand.len() >= limit {
                        break;
                    }
                    if index < planned.realm_draws {
                        if let Some(id) = pool.draw_current_realm(sect, career, level) {
                            s.hand.push(id);
                        }
                    } else {
                        s.hand.push(pool.ordinary(sect, career, level));
                    }
                }
            }
        }
        if planned.element_draws > 0 || planned.seal_grants > 0 || planned.herb_grants > 0 {
            self.settle_formation_cards(seat, &planned);
        }
        if planned.grants > 0 || planned.copies > 0 {
            let mut rng = crate::offers::OfferRng::new(stream_seed(
                self.config.seed,
                seat,
                self.round,
                "settle",
            ));
            let s = &mut self.seats[seat];
            s.battle_field_grants += planned.grants as usize;
            s.battle_field_base_grants += planned.field_grants_before_repeats;
            for _ in 0..planned.grants {
                s.hand
                    .push(GROWTH_GRANT_POOL[rng.below(GROWTH_GRANT_POOL.len())]);
            }
            for (count, candidates) in planned.copy_pools {
                for _ in 0..count {
                    s.hand.push(candidates[rng.below(candidates.len())]);
                }
            }
        }
        let s = &mut self.seats[seat];
        s.xian_mo.note_grants(&s.hand, grants_from);
        s.apply_physique_gain(side.physique_cap_gain, 0);
        if side.end_physique > 0 {
            let s = &mut self.seats[seat];
            let carried = s.carried_physique(side.end_physique);
            s.physique_noheal = carried;
            s.perms.insert(PHYSIQUE.into(), carried);
        }
        let stacks = side.end_debuff_stacks.max(0);
        let s = &mut self.seats[seat];
        match s.talent_resonance_id {
            Some(51) => {
                s.add_clamped_physique(stacks / 2);
                if self.round >= 9 && stacks >= 9 {
                    s.extra_max_hp += 1;
                }
            }
            Some(122) => {
                s.perms.insert("10037".into(), side.end_hexagram.clamp(0, 8));
            }
            Some(137) if self.round >= 9 && side.end_anima >= 4 => s.exp += 1,
            _ => {}
        }
        // 122 above owns the same saved hexagram counter as both strategies.
        // Only settle an explicit holder, and never add their caps together.
        let strategy_cap = if s.talent_resonance_id == Some(122) {
            None
        } else if s.xian_mo.held().contains(&7024) {
            Some(self.xianmo.as_ref().and_then(|t| t.strategy(7024))
                .and_then(|row| row.other_params.first()).copied().unwrap_or(6))
        } else if s.fate_strategies.contains(&126) {
            Some(4) // FateStrategyConfig 126 (天衍-卜卦), otherParams[0].
        } else {
            None
        };
        if let Some(cap) = strategy_cap {
            let saved = side.end_hexagram.clamp(0, cap);
            if saved > 0 {
                s.perms.insert("10037".into(), saved);
            } else {
                s.perms.remove("10037");
            }
        }
        if self.seats[seat].xian_mo.held().contains(&7121) {
            let per = self
                .xianmo
                .as_ref()
                .and_then(|tb| tb.strategy(7121))
                .and_then(|r| r.other_params.first().copied())
                .unwrap_or(2)
                .max(1);
            self.seats[seat].add_clamped_physique(stacks / per);
            let thresh = self
                .xianmo
                .as_ref()
                .and_then(|tb| tb.strategy(7121))
                .and_then(|r| r.other_params.get(1).copied())
                .unwrap_or(10);
            if stacks >= thresh {
                self.seats[seat].extra_max_hp += 1;
            }
        }
    }

    fn settle_formation_cards(&mut self, seat: usize, plan: &SettlePlan) {
        let Some(table) = self.cards.as_deref() else { return };
        let s = &mut self.seats[seat];
        if plan.element_draws > 0 {
            if let Some(Some(pool)) = self.pools.get_mut(seat) {
                let element = |id| table.get(id).and_then(crate::xian_mo::wuxing_element_index);
                let first = s.grid.iter().copied().find_map(element);
                let eligible = |id| table.get(id).is_some_and(|c| {
                    !c.hidden && c.rarity == 0 && c.sect == Some(3)
                        && crate::xian_mo::wuxing_element_index(c).is_some()
                });
                for _ in 0..plan.element_draws {
                    let hit = first.and_then(|wanted| {
                        pool.draw_filtered(Some(3), None, s.level, |id| {
                            eligible(id) && element(id) == Some(wanted)
                        })
                    }).or_else(|| pool.draw_filtered(Some(3), None, s.level, eligible));
                    if let Some(card) = hit {
                        s.hand.push(card);
                    }
                }
            }
        }
        // Both are gifts. Unlike 五行灵田, they never debit the draw pool.
        let mut grant = |stream: &str, count: i64, ids: &[i64]| {
            if count == 0 || ids.is_empty() { return; }
            let mut rng = crate::offers::OfferRng::new(stream_seed(
                self.config.seed, seat, self.round, stream,
            ));
            for _ in 0..count {
                s.hand.push(ids[rng.below(ids.len())]);
            }
        };
        grant("dream-seal", plan.seal_grants, &[7_000_003, 7_000_009, 7_000_011, 7_000_001, 7_000_006]);
        if plan.herb_grants > 0 {
            grant("settle-cauldron", plan.herb_grants, &table.cauldron_refinables(self.config.season_mechanism));
        }
    }

    /// Pure settle planner: intents + grid -> actions. Separated for tests.
    pub(super) fn plan_settle(
        cards: Option<&crate::cards::CardTable>,
        grid: &[i64],
        side: &yixian_engine::SideEndIntents,
    ) -> SettlePlan {
        let mut plan = SettlePlan::default();
        plan.draws += side.jin_mao_shu_draws.max(0);
        let trigger = |plan: &mut SettlePlan, base: i64, star: i64, copies: Option<i64>| {
            let starred = base + star.max(0) * 10_000;
            let param = |index: usize, fallback: &[i64]| -> i64 {
                cards
                    .and_then(|t| t.get(starred).or_else(|| t.get(base)))
                    .and_then(|info| info.other_params.get(index).copied())
                    .unwrap_or_else(|| fallback.get(star.max(0) as usize).copied().unwrap_or(0))
                    .max(0)
            };
            match base {
                9_000_015 => {
                    let n = param(0, &[1, 1, 2]);
                    plan.exp_pay += n;
                    plan.grants += n;
                }
                432 => {
                    if side.card_rewards.is_some() {
                        return;
                    }
                    let n = param(0, &[1, 2, 3]);
                    plan.exp_pay += n;
                    plan.draws += n;
                    plan.realm_draws += n;
                }
                350 | 434 => {
                    let Some(table) = cards else { return };
                    let candidates: Vec<_> = grid.iter().filter_map(|&id| {
                        let card = table.get(id)?;
                        let regular = (matches!(card.sect, Some(1..=4)) && card.subcategory == 0)
                            || (matches!(card.career, Some(1..=7)) && matches!(card.subcategory, 0 | 5 | 7));
                        if id == 0 || card.hidden || !regular || !matches!(card.card_type, 0 | 1 | 3) {
                            return None;
                        }
                        // 350 requires a level-one source. 434 caps the result and
                        // can also copy visible pills and continuous cards.
                        if base == 350 {
                            return (card.rarity == 0).then_some(id);
                        }
                        let copy = crate::cards::base_id(id);
                        (copy != 0 && table.contains(copy)).then_some(copy)
                    }).collect();
                    if !candidates.is_empty() {
                        let n = if base == 350 {
                            1
                        } else if let Some(count) = copies {
                            count
                        } else if side.card_rewards.is_some() {
                            return;
                        } else {
                            param(1, &[1, 2, 3])
                        };
                        plan.copies += n;
                        plan.exp_pay += n;
                        plan.copy_pools.push((n, candidates));
                    }
                }
                _ => {}
            }
        };
        // Older and manually supplied summaries only have slot/star lists.
        // Engine summaries carry actual amounts for copied and repeated effects.
        if let Some(rewards) = side.card_rewards {
            plan.realm_draws = rewards.realm_draws;
            plan.draws += rewards.realm_draws;
            plan.exp_pay += rewards.realm_draws;
            if rewards.copies > 0 {
                trigger(&mut plan, 434, 0, Some(rewards.copies));
            }
        }
        for (&base, &star) in side
            .played_base_ids
            .iter()
            .zip(side.played_card_stars.iter())
        {
            trigger(&mut plan, base, star, None);
        }
        if let Some(table) = cards {
            // Missing a turn, or being in a skip slot, does not disable a
            // formation passive. Account only for 350s not already paid above.
            let mut paid_dreams = side.played_base_ids.iter().filter(|&&id| id == 350).count();
            for &id in grid {
                let param = |i: usize| table.get(id)
                    .and_then(|c| c.other_params.get(i).copied()).unwrap_or(0).max(0);
                match id {
                    180 => plan.herb_grants += param(1),
                    202 | 10_202 | 20_202 => plan.element_draws += param(0),
                    7_030_087 | 7_040_087 => plan.seal_grants += 1,
                    350 if paid_dreams > 0 => paid_dreams -= 1,
                    350 => trigger(&mut plan, 350, 0, None),
                    _ => {}
                }
            }
            plan.exp_pay += plan.element_draws + plan.seal_grants;
            let field_grid = if side.end_deck_ids.is_empty() {
                grid
            } else {
                side.end_deck_ids.as_slice()
            };
            let formation_grants: i64 = field_grid
                .iter()
                .map(|&cid| crate::cards::space_field_gain(table, cid))
                .sum();
            let unpaid = (formation_grants - plan.grants).max(0);
            plan.exp_pay += unpaid;
            plan.grants += unpaid;
        }
        plan.field_grants_before_repeats = plan.grants;
        for (&base, &star) in side
            .doubled_effect_base_ids
            .iter()
            .zip(side.doubled_effect_stars.iter())
        {
            // 梦•空间灵田 is paid by formation slot, not action count.
            if base != 350 {
            trigger(&mut plan, base, star, None);
            }
        }
        plan
    }

    pub(in crate::global_env) fn select_blood_resonance(&mut self, seat: usize, id: i64) {
        let s = &mut self.seats[seat];
        match id {
            27 => {
                s.life += 20;
                s.resonance_flags.insert("27".into(), 1);
            }
            106 => { s.resonance_flags.insert("106".into(), 0); }
            116 => Self::refresh_blood_attack(s),
            _ => {}
        }
    }

    fn refresh_blood_attack(s: &mut SeatState) {
        if s.talent_resonance_id == Some(116) {
            let flag = match s.blood_damage_draws { 0..=2 => 0, 3..=4 => 1, _ => 2 };
            s.resonance_flags.insert("116".into(), flag);
        }
    }

    pub(crate) fn trigger_blood_damage(&mut self, seat: usize, base: i64) {
        self.advance_blood_damage(seat, base, true);
    }

    pub(super) fn advance_blood_damage(&mut self, seat: usize, base: i64, victory: bool) {
        if self.seats[seat].replay_ai && self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM {
            return;
        }
        if let Some(table) = &self.talents {
            let s = &mut self.seats[seat];
            if let Some(info) = table.find_by_talent_id(&s.talents, 114) {
                let threshold = info.other_params.first().copied().unwrap_or(28);
                if threshold > 0 {
                    let bonus = table
                        .find_by_talent_id(&s.talents, 115)
                        .and_then(|t| t.other_params.first())
                        .copied()
                        .unwrap_or(0);
                    // 23 advances the same remainder without awarding victory bonuses.
                    let extra = if s.talent_resonance_id == Some(116) && s.blood_damage_draws < 3 { 4 } else { 0 };
                    s.blood_damage_counter += base + if victory { bonus + extra } else { 0 };
                    let draws = s.blood_damage_counter / threshold;
                    if draws > 0 {
                        s.blood_damage_counter %= threshold;
                        s.blood_damage_draws += draws;
                        Self::refresh_blood_attack(s);
                        if let Some(Some(pool)) = self.pools.get_mut(seat) {
                            let sect = s.profile.character_id / 1_000_000;
                            let career = s.career_id;
                            let level = s.level;
                            for _ in 0..draws {
                                let card = pool.ordinary(sect, career, level);
                                s.hand.push(card);
                                s.xian_mo.note_card(card);
                            }
                        }
                        if s.xian_mo.held().contains(&23047) {
                            s.xian_mo.counters.insert(23047, 0);
                        }
                    }
                }
            }
        }
    }

    /// Evaluate one candidate formation for seat `a` against seat `b`'s
    /// last published formation. Returns (a_won, hp_delta).
    pub fn eval_duel(&self, a: usize, b: usize, grid_a: &[i64]) -> GlobalResult<(bool, i64)> {
        self.seat(a)?;
        self.seat(b)?;
        self.eval_duel_with_opp_override(a, b, grid_a, Some(&self.planning_rival(b)))
    }

    pub fn eval_duel_with_side(
        &self,
        a: usize,
        b: usize,
        grid_a: &[i64],
        opp_override: Option<&SeatState>,
        first_side: yixian_engine::PlayerSide,
    ) -> GlobalResult<(bool, i64)> {
        let fixture = self.build_battle_fixture_with_seat_override(
            a,
            b,
            first_side,
            Some(grid_a),
            opp_override,
        )?;
        let summary =
            run_replay_fixture(&fixture).map_err(|e| GlobalError::Battle(e.to_string()))?;
        Ok((
            summary.winner_side == yixian_engine::PlayerSide::P1,
            summary.hp_delta_p1_minus_p2,
        ))
    }

    pub fn seat_speed_for(&self, seat: &SeatState, grid: &[i64], round: u32) -> i64 {
        self.seat_speed_with_hand_size(seat, grid, round, seat.hand.len() as i64)
    }

    pub(super) fn public_rival_initiative_bounds(&self, rival: &SeatState) -> (i64, i64) {
        let low = rival.exp + self.seat_speed_with_hand_size(rival, &rival.grid, self.round, 0);
        let high = if rival.xian_mo.held().contains(&29001) {
            i64::MAX
        } else {
            rival.exp + self.seat_speed_with_hand_size(rival, &rival.grid, self.round, i64::MAX)
        };
        (low, high)
    }

    pub(super) fn seat_speed_with_hand_size(
        &self,
        seat: &SeatState,
        grid: &[i64],
        round: u32,
        hand_size: i64,
    ) -> i64 {
        let mut speed: i64 = ["10012", "10045"]
            .iter()
            .filter_map(|k| seat.perms.get(*k))
            .sum();
        // The client records LongXingPoKong (3005) as 10056 on settled boards.
        if let Some(&recorded) = seat.perms.get("10056") {
            speed += recorded;
        } else if seat.xian_mo.held().contains(&3005) {
            let bonus = self
                .xianmo
                .as_ref()
                .and_then(|t| t.strategy(3005))
                .and_then(|r| r.other_params.first().copied())
                .unwrap_or(3);
            speed += bonus;
        }
        // A recorded 369 already includes the character bonus. For a
        // hypothetical hand under 29001, recompute both parts together.
        let dynamic_hand = seat.xian_mo.held().contains(&29001);
        let recorded_speed = !dynamic_hand && seat.perms.contains_key("369");
        if !recorded_speed && seat.talent_resonance_id == Some(113) && round >= 8 {
            speed += 3;
        }
        speed += if dynamic_hand {
            hand_size
        } else {
            seat.perms.get("369").copied().unwrap_or(0)
        };
        let Some(talents_table) = &self.talents else {
            return speed;
        };
        for &tid in &seat.talents {
            let kind = tid % 10_000;
            let Some(info) = talents_table.get(tid).or_else(|| talents_table.get(kind)) else {
                continue;
            };
            match kind {
                128 => {
                    let mut elem: Option<&str> = None;
                    let mut pure = true;
                    for &cid in grid {
                        if cid <= 0 {
                            continue;
                        }
                        let base = crate::cards::base_id(cid);
                        let tr = self
                            .card_traits
                            .get(&cid)
                            .or_else(|| self.card_traits.get(&base));
                        if let Some(traits) = tr {
                            if let Some(el) = traits.iter().find(|t| t.starts_with("element:")) {
                                match elem {
                                    None => elem = Some(el.as_str()),
                                    Some(prev) if prev != el.as_str() => {
                                        pure = false;
                                        break;
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    if seat.talents.contains(&278) || (pure && elem.is_some()) {
                        speed += info.other_params.first().copied().unwrap_or(0);
                    }
                }
                270 if !recorded_speed => {
                    speed += info.other_params.first().copied().unwrap_or(0);
                }
                191 if !recorded_speed => {
                    let p0 = info.other_params.first().copied().unwrap_or(0);
                    let p1 = info.other_params.get(1).copied().unwrap_or(0);
                    // 29001 already counted every retained card. Only 191's flat point stacks.
                    speed += p0 + if dynamic_hand { 0 } else { hand_size.min(p1) };
                }
                178
                    if !recorded_speed && round.is_multiple_of(2) => {
                        speed += info.other_params.get(1).copied().unwrap_or(0);
                    }
                _ => {}
            }
        }
        speed
    }

    fn initiative(&self, seat: &SeatState, grid: &[i64]) -> i64 {
        seat.exp + self.seat_speed_for(seat, grid, self.round)
    }

    fn initiative_tie(s1: &SeatState, s2: &SeatState, tie_p1: bool) -> bool {
        match (s1.talent_resonance_id == Some(113), s2.talent_resonance_id == Some(113)) {
            (true, false) => true,
            (false, true) => false,
            _ => tie_p1,
        }
    }

    pub fn resolve_first_side_with(
        &self,
        s1: &SeatState,
        g1: &[i64],
        s2: &SeatState,
        g2: &[i64],
        tie_p1: bool,
    ) -> yixian_engine::PlayerSide {
        let sc1 = self.initiative(s1, g1);
        let sc2 = self.initiative(s2, g2);
        if sc1 > sc2 {
            yixian_engine::PlayerSide::P1
        } else if sc2 > sc1 {
            yixian_engine::PlayerSide::P2
        } else if Self::initiative_tie(s1, s2, tie_p1) {
            yixian_engine::PlayerSide::P1
        } else {
            yixian_engine::PlayerSide::P2
        }
    }

    /// Evaluate one candidate formation for seat `a` against seat `b` (optionally
    /// using pre-round public snapshot `opp_override`). Returns (a_won, hp_delta).
    pub fn eval_duel_with_opp_override(
        &self,
        a: usize,
        b: usize,
        grid_a: &[i64],
        opp_override: Option<&SeatState>,
    ) -> GlobalResult<(bool, i64)> {
        let tie_p1 = stream_seed(0, a, self.round, "planning-initiative").is_multiple_of(2);
        let first_side = if real_initiative_enabled() {
            let s2 = opp_override.unwrap_or(&self.seats[b]);
            let own = self.seats[a].exp + self.seat_speed_for(&self.seats[a], grid_a, self.round);
            let (low, high) = self.public_rival_initiative_bounds(s2);
            let wins_tie = Self::initiative_tie(&self.seats[a], s2, tie_p1);
            if own > high
                || (own == high && (wins_tie || (own > low && tie_p1)))
                || (own < high && (own > low || (own == low && wins_tie)) && tie_p1)
            {
                yixian_engine::PlayerSide::P1
            } else {
                yixian_engine::PlayerSide::P2
            }
        } else if tie_p1 {
            yixian_engine::PlayerSide::P1
        } else {
            yixian_engine::PlayerSide::P2
        };
        self.eval_duel_with_side(a, b, grid_a, opp_override, first_side)
    }

}
