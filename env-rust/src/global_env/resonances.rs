//! Preparation effects. Explicit choices and crossing a gate are events.
//! A recorded seat already contains their results and never replays the choice.
use super::{GamePhase, GlobalError, GlobalResult, MatchState, SeatState};
use crate::cards::{base_id, CardInfo};

impl SeatState {
    pub(super) fn ensure_resonance_talent(&mut self) {
        // TalentResonanceConfig.relateTalentId for 61..=91, plus 95.
        const RELATED: [i64; 31] = [
            16, 55, 57, 69, 70, 119, 30, 31, 71, 103, 117, 120, 74, 76, 77, 73, 75, 128, 143, 144,
            145, 176, 150, 175, 4, 6, 8, 12, 13, 56, 188,
        ];
        let talent = match self.talent_resonance_id {
            Some(id @ 61..=91) => RELATED[(id - 61) as usize],
            Some(95) => 1,
            _ => return,
        };
        if !(1..=4).contains(&self.level) || self.talents.iter().any(|t| t % 10_000 == talent) {
            return;
        }
        let target = (self.level - 1) * 10_000 + talent;
        if !self.talent_candidates.contains(&target) {
            if let Some(last) = self.talent_candidates.last_mut() {
                *last = target;
            }
        }
    }

    pub(super) fn resonance_card(&self, id: i64) -> i64 {
        if self.talent_resonance_id == Some(123) && base_id(id) == 13 {
            id + (258 - 13)
        } else {
            id
        }
    }

    pub(super) fn sun_moon_income(&mut self, round: u32) {
        let odd = round % 2 == 1;
        self.chance = (self.chance + if odd { 4 } else { -3 }).max(0);
        self.exp += if odd { 2 } else { -2 };
        self.extra_max_hp += if odd { 2 } else { -2 };
    }

    pub(super) fn remaining_life_lock(&self, tid: i64) -> i64 {
        let charges = if tid == 154 && self.talent_resonance_id == Some(131) {
            2
        } else {
            1
        };
        (charges - self.survival_used.iter().filter(|&&id| id == tid).count() as i64).max(0)
    }
}

impl MatchState {
    /// Apply an explicitly supplied selection after attach. No automatic
    /// assignment or season change. Puppet overlays restore their own state.
    pub fn select_resonance(&mut self, seat: usize, id: i64) -> GlobalResult<()> {
        let s = self.seat(seat)?;
        if !(1..=137).contains(&id) {
            return Err(GlobalError::InvalidConfig(format!(
                "unknown resonance {id}"
            )));
        }
        if self.phase != GamePhase::Arrange
            || self.cards.is_none()
            || s.eliminated
            || s.talent_resonance_id.is_some()
        {
            return Err(GlobalError::IllegalAction(
                "cannot select resonance for this seat".into(),
            ));
        }
        if id == 16 {
            self.relearn_swords(seat)?;
        }
        let s = &mut self.seats[seat];
        s.talent_resonance_id = Some(id);
        match id {
            27 | 106 | 116 => self.select_blood_resonance(seat, id),
            37 if s.talents.iter().any(|t| t % 10_000 == 109) => {
                // A supplied seat may already contain a resolved 10109..50109.
                // Keep the chosen element in the same place as a fresh deal;
                // battle_talents resolves it when building the combat fixture.
                for talent in &mut s.talents {
                    if crate::talents::INNATE_MARKS
                        .iter()
                        .any(|(_, id)| id == talent)
                    {
                        *talent = 109;
                    }
                }
                let element = s
                    .grid
                    .iter()
                    .filter_map(|&cid| self.card_traits.get(&base_id(cid)))
                    .flatten()
                    .find_map(|tag| tag.strip_prefix("element:"));
                if let Some(mark) = element {
                    s.innate_element = Some(mark.into());
                } else {
                    Self::init_innate(s, 109, self.config.seed, seat, self.round);
                }
            }
            87 => s.life = s.life.max(30),
            103 if self.round % 2 == 1 => s.sun_moon_income(self.round),
            108 => self.pay_life_cost(seat, 10),
            137 => {
                s.exp += std::mem::take(&mut s.fanqu_skipped_exp);
            }
            123 => {
                for card in s.hand.iter_mut().chain(&mut s.grid) {
                    if base_id(*card) == 13 {
                        *card += 258 - 13;
                    }
                }
            }
            _ => {}
        }
        self.resonance_grants(seat, 0, 0, self.round);
        self.seats[seat].ensure_resonance_talent();
        Ok(())
    }

    fn resonance_draw(&mut self, seat: usize, count: usize, predicate: impl Fn(&CardInfo) -> bool) {
        let Some(cards) = &self.cards else { return };
        let Some(Some(pool)) = self.pools.get_mut(seat) else {
            return;
        };
        let s = &mut self.seats[seat];
        let personal = Some((s.profile.character_id / 1_000_000, s.pool_career()));
        for _ in 0..count {
            let Some(card) = pool.draw_talent(personal, |id| cards.get(id).is_some_and(&predicate))
            else {
                break;
            };
            s.exp -= 1;
            s.hand.push(card);
        }
    }

    pub(super) fn resonance_named(
        &mut self,
        seat: usize,
        word: &str,
        count: usize,
        min_level: i64,
    ) {
        let sect = self.seats[seat].profile.character_id / 1_000_000;
        self.resonance_draw(seat, count, |c| {
            c.sect == Some(sect) && c.realm >= min_level && c.name.contains(word)
        });
    }

    fn resonance_element(&mut self, seat: usize, count: usize, element: &str) {
        let word = match element {
            "wood" => "木灵",
            "fire" => "火灵",
            "earth" => "土灵",
            "metal" => "金灵",
            "water" => "水灵",
            _ => return,
        };
        self.resonance_named(seat, word, count, 1);
    }

    pub(super) fn resonance_grants(
        &mut self,
        seat: usize,
        before: i64,
        prev_round: u32,
        round: u32,
    ) {
        let s = &self.seats[seat];
        let Some(id) = s.talent_resonance_id else {
            return;
        };
        let level = s.level;
        let selected = before == 0;
        // For a combined requirement, only the later crossing grants the card.
        let reached =
            |realm, gate| level >= realm && round >= gate && (before < realm || prev_round < gate);
        let fixed = match id {
            4 if reached(5, 11) => Some((2, 1)),
            41 if reached(5, 0) => Some((10_020, 1)),
            60 if reached(5, 13) => Some((82, 1)),
            101 if reached(5, 12) => Some((32, 2)),
            107 if reached(5, 0) => Some((3, 1)),
            123 if reached(5, 14) => Some((258, 1)),
            130 if reached(3, 0) => Some((45, 1)),
            _ => None,
        };
        match id {
            2 if reached(5, 0) => self.resonance_named(seat, "云剑", 3, 1),
            10 => {
                for realm in [4, 5] {
                    if reached(realm, 0) {
                        self.resonance_named(seat, "灵剑", 3, realm - 1);
                    }
                }
            }
            17 => {
                for realm in [2, 5] {
                    if reached(realm, 0) {
                        for word in ["云剑", "狂剑", "灵剑", "剑阵"] {
                            self.resonance_named(seat, word, 1, 1);
                        }
                    }
                }
            }
            30 if reached(5, 0) => self.resonance_named(seat, "星弈", 2, 3),
            37 if reached(5, 0) => {
                if let Some(element) = s.innate_element.clone() {
                    self.resonance_element(seat, 3, &element);
                }
            }
            40 if selected => self.resonance_named(seat, "水灵", 1, 1),
            44 if selected => self.resonance_named(seat, "金灵", 1, 1),
            45 if selected => self.resonance_named(seat, "土灵", 1, 1),
            54 if before < level => {
                self.resonance_draw(seat, 1, |c| c.realm == level && c.hp_cost > 0)
            }
            65 if reached(5, 0) => self.resonance_named(seat, "狂剑", 1, 1),
            78 if !selected && prev_round < round && round >= 10 => {
                let mut elements = s
                    .grid
                    .iter()
                    .filter_map(|&cid| self.card_traits.get(&base_id(cid)))
                    .flatten()
                    .filter_map(|tag| tag.strip_prefix("element:"));
                if let Some(first) = elements.next() {
                    if elements.all(|element| element == first) {
                        self.resonance_element(seat, 1, &first.to_owned());
                    }
                }
            }
            85 if reached(5, 0) => {
                let sect = s.profile.character_id / 1_000_000;
                self.resonance_draw(seat, 2, |c| c.realm == 5 && c.sect == Some(sect));
            }
            91 if reached(5, 0) => {
                if let Some(career) = s.pool_career() {
                    self.resonance_draw(seat, 2, |c| c.realm == 5 && c.career == Some(career));
                }
            }
            96 if reached(4, 0) => self.resonance_named(seat, "狂剑", 2, 1),
            98 => {
                for realm in [4, 5] {
                    if reached(realm, 0) {
                        self.resonance_named(seat, "火灵", 2, 1);
                    }
                }
            }
            107 if reached(4, 0) => self.resonance_named(seat, "云剑", 2, 1),
            108 if selected && level == 5 => {
                if round < 17 {
                    self.seats[seat].hand.push(50);
                } else {
                    self.seats[seat].exp -= 4;
                    self.seats[seat].hand.push(79);
                }
            }
            108 if reached(4, 0) => self.seats[seat].hand.push(48),
            _ => {}
        }
        if let Some((card, count)) = fixed {
            self.seats[seat].exp -= count;
            for _ in 0..count {
                self.seats[seat].hand.push(card);
            }
        }
    }
}
