//! Opt-in FateBranch preparation. Provide a player's real starting stock,
//! menus and draws. No ranked or XianMo rules are activated here. Ordinary
//! talent effects, battle metrics and candidate weights belong to the caller.

mod catalog;
pub use catalog::{rule, weights, Kind, Rule};

use crate::cards::{base_id, CardTable};
use crate::global_env::{GlobalError, GlobalResult};
use crate::talents::TalentTable;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Snapshot {
    pub sect: i64,
    pub round: i64,
    pub level: i64,
    pub life: i64,
    pub max_hp: i64,
    pub exp: i64,
    pub physique: i64,
    pub exchanges: i64,
    pub exchange_cap_bonus: i64,
    pub career: Option<i64>,
    /// Base stock including locked families, keyed by their base card ID.
    pub pool: BTreeMap<i64, i64>,
    pub hand: Vec<i64>,
    pub board: Vec<i64>,
    pub seen: BTreeSet<i64>,
    pub selected: Option<i64>,
    pub effective_counter: i64,
    pub refresh_talent_levels: BTreeSet<i64>,
    /// Last pick's modifier, not an additional life grant.
    pub waive_life: bool,
    pub waived_life: i64,
    pub trial_round: i64,
    pub last_battle: i64,
    pub dao_menu: Vec<i64>,
    pub prefer_realm_count: i64,
    pub exchanged_this_round: bool,
}

/// Battle facts, not estimates from net changes in end-of-battle resources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Battle {
    pub chases: i64,
    pub peak_anima: i64,
    pub peak_hexagram: i64,
    pub enemy_max_hp_lost: i64,
    pub healing: i64,
    pub peak_agility: i64,
    pub peak_debuffs: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "action")]
pub enum Action {
    /// Only imported historical menus can contain disabled branches.
    Select {
        menu: Vec<i64>,
        choice: i64,
        #[serde(default)]
        historical: bool,
    },
    /// Final menu after any refresh. Rewards are extra branch draws,
    /// except 14, which validates the ordinary talent's existing draws.
    Breakthrough {
        #[serde(default)]
        menu: Vec<i64>,
        choice: i64,
        #[serde(default)]
        refreshed: bool,
        #[serde(default)]
        rewards: Vec<i64>,
    },
    /// Record a card received outside this module (also counts for 24).
    Receive {
        card: i64,
    },
    Fuse {
        first: i64,
        second: i64,
    },
    /// Reward is the ordinary draw *before* a trial converts it. A nonempty
    /// candidate list is externally supplied and already accounts for stock.
    Exchange {
        card: i64,
        reward: i64,
        #[serde(default)]
        candidates: Vec<i64>,
    },
    Daoyun {
        menu: Vec<i64>,
    },
    Battle {
        board: Vec<i64>,
        #[serde(default)]
        facts: Battle,
    },
    NextRound {
        #[serde(default)]
        income: i64,
    },
}

fn invalid(reason: &str) -> GlobalError {
    GlobalError::IllegalAction(format!("fate branch: {reason}"))
}

fn add(value: &mut i64, delta: i64) -> GlobalResult<()> {
    *value = value
        .checked_add(delta)
        .ok_or_else(|| invalid("value overflow"))?;
    Ok(())
}

fn element(table: &CardTable, card: i64) -> Option<i64> {
    let name = &table.get(card)?.name;
    ["金灵", "木灵", "水灵", "火灵", "土灵"]
        .iter()
        .position(|s| name.contains(s))
        .map(|i| i as i64)
}

fn sword_intent(card: i64) -> bool {
    matches!(
        base_id(card),
        1_000_010
            | 1_000_011
            | 1_000_012
            | 1_000_015
            | 1_000_017
            | 1_000_031
            | 1_000_038
            | 1_000_044
    )
}

fn spirit_sword(table: &CardTable, card: i64) -> bool {
    base_id(card) == 213 || table.get(card).is_some_and(|c| c.name.contains("灵剑"))
}

impl Snapshot {
    pub fn start(sect: i64, life: i64, pool: BTreeMap<i64, i64>) -> Self {
        Self {
            sect,
            life,
            pool,
            level: 1,
            round: 1,
            ..Self::default()
        }
    }

    fn selected_rule(&self) -> GlobalResult<Rule> {
        self.selected
            .and_then(rule)
            .filter(|r| r.eligible(self.sect, true))
            .ok_or_else(|| invalid("no matching branch"))
    }

    pub fn increased_chance_draws(&self) -> bool {
        self.selected == Some(2)
    }

    /// Does not reduce the separate physique requirement.
    pub fn exp_requirement(&self, ordinary: i64) -> i64 {
        if self.selected == Some(8) {
            ordinary.saturating_sub(3).max(0)
        } else {
            ordinary
        }
    }

    /// Guaranteed IDs for the next realm. There is no random sampling
    /// and no replacing a pre-existing personal candidate.
    pub fn guaranteed_talents(&self, table: &CardTable) -> Vec<i64> {
        let Ok(r) = self.selected_rule() else {
            return vec![];
        };
        if r.kind != Kind::Talent
            || !(1..=4).contains(&self.level)
            || (r.count > 0 && self.effective_counter >= r.count)
        {
            return vec![];
        }
        let mut ids = r.targets.to_vec();
        if r.id == 316 {
            if let Some(elem) = self.board.first().and_then(|&id| element(table, id)) {
                ids.push(73 + elem);
            }
        }
        for id in &mut ids {
            *id += 10_000 * (self.level - 1);
        }
        ids
    }

    /// Fixed offers plus any recorded pair for 108. Call on the round
    /// when the actual offer is made, including the level-two card on R15.
    pub fn daoyun_menu(&self, table: &CardTable, observed: &[i64]) -> GlobalResult<Vec<i64>> {
        let r = self.selected_rule()?;
        if r.kind != Kind::Daoyun
            || observed.iter().enumerate().any(|(i, &id)| {
                id <= 0 || !table.contains(id) || observed[..i].contains(&id)
            })
        {
            return Err(invalid("invalid daoyun offer"));
        }
        let mut cards = match r.id {
            108 => {
                for level in [4, 5] {
                    observed
                        .iter()
                        .copied()
                        .find(|id| r.targets.contains(id) && table.realm(*id) == level)
                        .ok_or_else(|| invalid("missing cloud sword for this realm"))?;
                }
                return Ok(observed.to_vec());
            }
            313 if self.round == 15 => vec![r.targets[0] + 10_000],
            _ => r.targets.to_vec(),
        };
        if cards.iter().any(|&id| !table.contains(id)) {
            return Err(invalid("unknown daoyun card"));
        }
        let guaranteed = cards.len();
        for &extra in observed {
            if !cards[..guaranteed]
                .iter()
                .any(|&id| base_id(extra) == base_id(id))
            {
                cards.push(extra);
            }
        }
        Ok(cards)
    }

    /// Filter live unlocked stock. No hidden distribution is assumed.
    pub fn exchange_candidates(
        &self,
        table: &CardTable,
        card: i64,
        external: &[i64],
    ) -> GlobalResult<Vec<i64>> {
        let r = self.selected_rule()?;
        if card <= 0
            || !table.contains(card)
            || !crate::cards::is_replaceable(base_id(card))
            || external.iter().any(|&id| id <= 0 || !table.contains(id))
        {
            return Err(invalid("invalid exchange input"));
        }
        let unlocked: Vec<_> = if external.is_empty() {
            self.pool
                .iter()
                .filter_map(|(&id, &count)| {
                    (count > 0 && table.realm(id) <= self.level).then_some(id)
                })
                .collect()
        } else {
            external.to_vec()
        };
        if r.id == 321
            && base_id(card) == 7_000_073
            && self.round >= 2
            && self.last_battle == self.round - 1
        {
            let set: BTreeSet<_> = self
                .board
                .iter()
                .filter_map(|&id| element(table, id))
                .collect();
            if set.len() == 1 {
                return Ok(unlocked
                    .into_iter()
                    .filter(|&id| element(table, id) == set.first().copied())
                    .collect());
            }
        }
        let choices: Vec<_> = unlocked
            .iter()
            .copied()
            .filter(|&id| match r.id {
                7 => table.get(id).is_some_and(|c| c.sect == Some(self.sect)),
                12 if self.prefer_realm_count > 0 => table.realm(id) == self.level,
                24 if !self.exchanged_this_round => !self.seen.contains(&base_id(id)),
                _ => true,
            })
            .collect();
        Ok(if choices.is_empty() {
            unlocked
        } else {
            choices
        })
    }

    pub fn run(
        &self,
        table: &CardTable,
        talents: &TalentTable,
        actions: &[Action],
    ) -> GlobalResult<Self> {
        let valid = |id| id > 0 && table.contains(id);
        if !(1..=4).contains(&self.sect)
            || self.round < 1
            || !(1..=5).contains(&self.level)
            || self.exchanges < 0
            || self.exchange_cap_bonus < 0
            || self.effective_counter < 0
            || self.physique < 0
            || self.prefer_realm_count < 0
            || self.waived_life < 0
            || self.trial_round < 0
            || self.trial_round > self.round.saturating_add(1)
            || !(0..=self.round).contains(&self.last_battle)
            || self.refresh_talent_levels.iter().any(|&lv| !(2..=5).contains(&lv))
            || (self.selected.is_none()
                && (self.effective_counter != 0
                    || self.prefer_realm_count != 0
                    || self.trial_round != 0
                    || self.waive_life
                    || self.waived_life != 0
                    || self.exchanged_this_round
                    || !self.refresh_talent_levels.is_empty()))
            || (self.trial_round > 0
                && self
                    .selected
                    .and_then(rule)
                    .is_some_and(|r| r.kind != Kind::Trial))
            || self.hand.iter().any(|&id| !valid(id))
            || self.seen.iter().any(|&id| !valid(id))
            || self.board.iter().any(|&id| id != 0 && !valid(id))
            || self
                .pool
                .iter()
                .any(|(&id, &count)| !valid(id) || id != base_id(id) || count < 0)
            || (self.selected.is_some() && self.selected_rule().is_err())
        {
            return Err(invalid("inconsistent snapshot"));
        }
        let mut s = self.clone();
        s.seen = self.seen.iter().copied().map(base_id).collect();
        s.seen.extend(
            s.hand
                .iter()
                .chain(&s.board)
                .filter(|&&id| id != 0)
                .copied()
                .map(base_id),
        );
        for a in actions {
            if s.last_battle == s.round && !matches!(a, Action::NextRound { .. }) {
                return Err(invalid("battle has closed this preparation round"));
            }
            if let Action::Select {
                menu,
                choice,
                historical,
            } = a
            {
                if s.selected.is_some()
                    || s.round != 1
                    || s.level != 1
                    || menu.is_empty()
                    || menu.len() > 4
                    || !menu.contains(choice)
                    || menu.iter().enumerate().any(|(i, &id)| {
                        menu[..i].contains(&id)
                            || !rule(id).is_some_and(|r| r.eligible(s.sect, *historical))
                    })
                {
                    return Err(invalid("invalid opening menu or choice"));
                }
                s.selected = Some(*choice);
                let r = s.selected_rule()?;
                add(&mut s.life, r.life_delta)?;
                if !(17..=23).contains(choice) {
                    s.expand_stock(table, r)?;
                }
                continue;
            }
            let r = s.selected_rule()?;
            match a {
                Action::Select { .. } => unreachable!(),
                Action::Breakthrough {
                    menu,
                    choice,
                    refreshed,
                    rewards,
                } => {
                    s.breakthrough((table, talents), r, menu, *choice, *refreshed, rewards)?;
                }
                Action::NextRound { income } => s.next_round(table, r, *income)?,
                Action::Battle { board, facts } => s.battle(table, r, board, *facts)?,
                Action::Daoyun { menu } => s.dao_menu = s.daoyun_menu(table, menu)?,
                Action::Receive { card } => s.receive(table, *card)?,
                Action::Fuse { first, second } => {
                    let pair = [base_id(*first), base_id(*second)];
                    if r.kind != Kind::Fusion
                        || s.effective_counter >= r.count
                        || (pair != [r.targets[0], r.targets[1]]
                            && pair != [r.targets[1], r.targets[0]])
                    {
                        return Err(invalid("invalid fusion pair or exhausted branch"));
                    }
                    s.take(*first)?;
                    s.take(*second)?;
                    s.receive(table, r.targets[2])?;
                    s.effective_counter += 1;
                }
                Action::Exchange {
                    card,
                    reward,
                    candidates,
                } => {
                    if s.exchanges <= 0
                        || !s
                            .exchange_candidates(table, *card, candidates)?
                            .contains(reward)
                    {
                        return Err(invalid("invalid exchange outcome or no chance"));
                    }
                    s.take(*card)?;
                    if candidates.is_empty() {
                        *s.pool
                            .get_mut(reward)
                            .ok_or_else(|| invalid("missing stock"))? -= 1;
                    }
                    s.exchanges -= 1;
                    s.exchanged_this_round = true;
                    if s.prefer_realm_count > 0 {
                        s.prefer_realm_count -= 1;
                    }
                    let out = if r.kind == Kind::Trial
                        && s.trial_round == s.round
                        && s.effective_counter < r.count
                        && table.realm(*reward) == table.realm(r.targets[0])
                    {
                        s.trial_round = 0;
                        s.effective_counter += 1;
                        r.targets[0]
                    } else {
                        *reward
                    };
                    s.receive(table, out)?;
                }
            }
        }
        Ok(s)
    }

    fn receive(&mut self, table: &CardTable, id: i64) -> GlobalResult<()> {
        if id <= 0 || !table.contains(id) {
            return Err(invalid("unknown received card"));
        }
        self.hand.push(id);
        self.seen.insert(base_id(id));
        Ok(())
    }
    fn take(&mut self, id: i64) -> GlobalResult<()> {
        let pos = self
            .hand
            .iter()
            .position(|&x| x == id)
            .ok_or_else(|| invalid("card not in hand"))?;
        self.hand.remove(pos);
        Ok(())
    }

    fn expand_stock(&mut self, table: &CardTable, r: Rule) -> GlobalResult<()> {
        let ids = match r.id {
            3 => table
                .pet_ids()
                .into_iter()
                .filter(|&id| (1..=5).contains(&table.realm(id)))
                .collect(),
            10 | 11 | 110 | 113 | 207 | 410 => self
                .pool
                .iter()
                .filter_map(|(&id, &count)| (count > 0).then_some(base_id(id)))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .filter(|&id| {
                    let Some(c) = table.get(id) else { return false };
                    if matches!(r.id, 10 | 11) {
                        return c.realm == r.id - 6;
                    }
                    if c.sect != Some(self.sect) || c.hidden || c.subcategory != 0 {
                        return false;
                    }
                    match r.id {
                        110 => {
                            c.realm >= 3
                                && (spirit_sword(table, id)
                                    || c.anima > 0.0
                                    || matches!(id, 1_000_043 | 1_000_063))
                        }
                        113 => sword_intent(id) || c.attack_count >= 3.0,
                        207 => c.name.contains("星弈") || id == 4_000_045,
                        410 => c.realm >= 3 && c.name.contains("崩拳"),
                        _ => false,
                    }
                })
                .collect(),
            _ if matches!(r.kind, Kind::Add | Kind::Specialize) => r.targets.to_vec(),
            _ => return Ok(()),
        };
        for id in ids {
            if !table.contains(id) {
                return Err(invalid("unknown branch stock"));
            }
            add(self.pool.entry(id).or_default(), r.count)?;
        }
        Ok(())
    }

    fn breakthrough(
        &mut self,
        (table, talents): (&CardTable, &TalentTable),
        r: Rule,
        menu: &[i64],
        choice: i64,
        refreshed: bool,
        rewards: &[i64],
    ) -> GlobalResult<()> {
        let tier = self.level - 1;
        // Sword crafting and innate element variants use the same stride
        // as realm tiers but are distinct choices within a single realm.
        let tiered = |id: i64| {
            let family = id % 10_000;
            !matches!(family, 93..=96 | 109) && talents.get(family + 10_000).is_some()
        };
        let choice = if (1..10_000).contains(&choice) && tiered(choice) {
            choice + tier * 10_000
        } else {
            choice
        };
        let talent = talents
            .get(choice)
            .ok_or_else(|| invalid("unknown talent"))?;
        if self.level >= 5
            || choice <= 0
            || (tiered(choice) && choice / 10_000 != tier)
            || (!menu.is_empty()
                && (menu.iter().enumerate().any(|(i, &id)| {
                    id <= 0
                        || menu[..i].contains(&id)
                        || talents.get(id).is_none()
                        || (tiered(id) && id / 10_000 != tier)
                }) || !menu.contains(&choice)
                    || self
                        .guaranteed_talents(table)
                        .iter()
                        .any(|req| !menu.contains(req))))
        {
            return Err(invalid(
                "invalid breakthrough choice or missing guaranteed talent",
            ));
        }
        self.level += 1;
        self.waive_life = false;
        self.waived_life = 0;
        if refreshed {
            if r.id != 1 || !self.refresh_talent_levels.insert(self.level) {
                return Err(invalid("refresh unavailable"));
            }
        } else if r.id == 1 && !self.refresh_talent_levels.contains(&self.level) {
            add(&mut self.exchanges, r.count)?;
        }
        if choice % 10_000 == 6 {
            if let Some(&cap_bonus) = talent.other_params.get(1) {
                add(&mut self.exchange_cap_bonus, cap_bonus.max(0))?;
            }
        }
        if r.id == 12 {
            self.prefer_realm_count = 2;
        }
        // Losing the guarantee does not disable an on-pick modifier
        // when the same talent independently appears again.
        let picked = r.kind == Kind::Talent && r.targets.contains(&(choice % 10_000));
        let effect = if picked { r.id } else { 0 };
        if !rewards.is_empty() && !matches!(effect, 14 | 105 | 109 | 112 | 409) {
            return Err(invalid("unexpected branch reward"));
        }
        if picked && r.count > 0 && self.effective_counter < r.count {
            self.effective_counter += 1;
        }
        match effect {
            4 | 119 => {
                let price = talent
                    .other_params
                    .first()
                    .copied()
                    .ok_or_else(|| invalid("missing talent life cost"))?;
                self.waive_life = true;
                self.waived_life = price.min(self.life.saturating_sub(1).max(0));
            }
            14 => {
                let max_draws = talent.other_params.get(1).copied().unwrap_or(0).max(0) as usize;
                if rewards.len() > max_draws
                    || !rewards
                        .iter()
                        .all(|&id| id > 0 && crate::cards::card_star(id) == 1 && table.contains(id))
                    || !rewards.iter().any(|&id| table.realm(id) == self.level)
                {
                    return Err(invalid("missing own-realm talent draw"));
                }
                self.seen.extend(rewards.iter().copied().map(base_id));
            }
            105 | 109 | 112 | 409 => {
                let [id] = rewards else {
                    return Err(invalid("expected one extra card"));
                };
                if !table.get(*id).is_some_and(|c| {
                    crate::cards::card_star(*id) == 1
                        && c.rarity == 0
                        && c.available_in_season(3)
                        && c.sect == Some(self.sect)
                        && (1..=5).contains(&c.realm)
                        && c.subcategory == 0
                        && !c.hidden
                        && match effect {
                            105 => c.realm >= 2 && c.name.contains("云剑"),
                            109 => c.realm >= 2 && spirit_sword(table, *id),
                            409 => c.realm >= 2 && c.name.contains("崩拳"),
                            _ => sword_intent(*id),
                        }
                }) {
                    return Err(invalid("wrong branch reward"));
                }
                add(&mut self.exp, -1)?;
                self.receive(table, *id)?;
            }
            212 => add(&mut self.max_hp, 4)?,
            220 if self.life <= 30 => add(&mut self.life, 9)?,
            413 if self.physique >= 8 => {
                self.physique -= 8;
                add(&mut self.exp, 2)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn battle(&mut self, table: &CardTable, r: Rule, board: &[i64], b: Battle) -> GlobalResult<()> {
        if self.last_battle == self.round
            || board.iter().any(|&id| id != 0 && !table.contains(id))
            || [
                b.chases,
                b.peak_anima,
                b.peak_hexagram,
                b.enemy_max_hp_lost,
                b.healing,
                b.peak_agility,
                b.peak_debuffs,
            ]
            .iter()
            .any(|&n| n < 0)
        {
            return Err(invalid("invalid or repeated battle"));
        }
        self.board = board.to_vec();
        self.seen
            .extend(board.iter().filter(|&&id| id > 0).copied().map(base_id));
        self.last_battle = self.round;
        let met = r.kind == Kind::Trial
            && self.effective_counter < r.count
            && match r.id {
                16 => b.chases >= 3,
                122 => board.iter().filter(|&&id| spirit_sword(table, id)).count() >= 2,
                123 => b.peak_anima >= 5,
                223 => b.peak_hexagram >= 3,
                224 => {
                    board
                        .iter()
                        .filter(|&&id| table.get(id).is_some_and(|c| c.name.contains("雷")))
                        .count()
                        >= 4
                }
                322 => b.enemy_max_hp_lost >= 16,
                323 => b.healing >= 12,
                423 => b.peak_agility >= 10,
                424 => b.peak_debuffs >= 8,
                _ => false,
            };
        self.trial_round = if met {
            self.round
                .checked_add(1)
                .ok_or_else(|| invalid("round overflow"))?
        } else {
            0
        };
        Ok(())
    }

    fn next_round(&mut self, table: &CardTable, r: Rule, income: i64) -> GlobalResult<()> {
        if income < 0 {
            return Err(invalid("invalid exchange income"));
        }
        if self.last_battle != self.round {
            self.board.clear();
        }
        add(&mut self.round, 1)?;
        if self.trial_round < self.round {
            self.trial_round = 0;
        }
        self.exchanged_this_round = false;
        if r.id == 9 {
            let cap = 1i64
                .checked_add(self.exchange_cap_bonus)
                .ok_or_else(|| invalid("value overflow"))?;
            self.exchanges = self.exchanges.min(cap) + 1;
        }
        add(&mut self.exchanges, income)?;
        if self.round == 2 && (17..=23).contains(&r.id) {
            let job = table
                .get(r.targets[0])
                .and_then(|c| c.career)
                .ok_or_else(|| invalid("missing branch career"))?;
            self.career = Some(job);
            self.expand_stock(table, r)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
