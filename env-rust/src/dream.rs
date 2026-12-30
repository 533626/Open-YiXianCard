//! Opt-in preparation for the Dream season. The caller supplies the common
//! exploration menu and actual draws. This never draws from a ranked pool
//! or advances the match RNG. Slot and grid indices start at zero.

use crate::cards::{self, CardTable, SUBCAT_MISHU};
use crate::global_env::{GlobalError, GlobalResult, RefineResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const DREAM: i64 = 14;
const FREE_CHOICE: i64 = 347;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub sect: i64,
    pub round: i64,
    pub level: i64,
    pub coral: i64,
    pub exp: i64,
    pub max_hp: i64,
    pub hand: Vec<i64>,
    /// Zero is an empty slot. Storing a card contributes one cultivation.
    pub slots: [i64; 2],
    /// Full card IDs already taken by transformation, not fusion/exploration.
    #[serde(default)]
    pub drawn: Vec<i64>,
    #[serde(default)]
    pub ancient: bool,
    #[serde(default)]
    pub explored: bool,
    /// Ordinary replacement chances remaining.
    #[serde(default)]
    pub exchanges: i64,
    #[serde(default)]
    pub board: Vec<i64>,
    #[serde(default)]
    pub buffs: BTreeMap<i64, i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "action")]
pub enum Action {
    Store {
        card: i64,
        slot: usize,
    },
    Retrieve {
        slot: usize,
    },
    SwapSlots,
    Fuse,
    Transform {
        card: i64,
        reward: i64,
    },
    /// 347 selects the coral alternative directly, not a physical card.
    Explore {
        menu: Vec<i64>,
        choice: i64,
    },
    /// Supply Upgrade for 384 if eligible, Cards for 386/10386.
    Refine {
        card: i64,
        result: Option<RefineResult>,
    },
    Exchange {
        card: i64,
        reward: i64,
    },
    NextRound {
        level: Option<i64>,
    },
}

fn invalid(reason: &str) -> GlobalError {
    GlobalError::IllegalAction(format!("dream: {reason}"))
}

fn add(value: &mut i64, delta: i64) -> GlobalResult<()> {
    *value = value
        .checked_add(delta)
        .ok_or_else(|| invalid("value overflow"))?;
    Ok(())
}

fn dream(table: &CardTable, id: i64) -> bool {
    table.get(id).is_some_and(|c| c.subcategory == DREAM)
}

impl Snapshot {
    pub fn start(sect: i64, exp: i64, max_hp: i64, hand: Vec<i64>) -> Self {
        Self {
            sect,
            exp,
            max_hp,
            hand,
            round: 1,
            level: 1,
            coral: 2,
            slots: [0; 2],
            drawn: Vec::new(),
            ancient: false,
            explored: false,
            exchanges: 0,
            board: Vec::new(),
            buffs: BTreeMap::new(),
        }
    }

    pub fn unlocked(&self) -> i64 {
        if self.ancient {
            return self.level;
        }
        match self.round {
            ..=2 => 1,
            3..=4 => 2,
            5..=7 => 3,
            8..=11 => 4,
            _ => 5,
        }
    }

    /// Apply an ordered batch atomically. Restoring a snapshot does not
    /// reissue the initial two coral or clear earlier draws.
    pub fn run(&self, table: &CardTable, actions: &[Action]) -> GlobalResult<Self> {
        let valid = |id| id > 0 && table.contains(id);
        if !(1..=4).contains(&self.sect)
            || !(1..=5).contains(&self.level)
            || self.round < 1
            || self.coral < 0
            || self.exchanges < 0
            || self.hand.iter().any(|&id| !valid(id))
            || self
                .slots
                .iter()
                .chain(&self.board)
                .any(|&id| id != 0 && !valid(id))
            || self
                .drawn
                .iter()
                .enumerate()
                .any(|(i, &id)| !dream(table, id) || self.drawn[..i].contains(&id))
        {
            return Err(invalid("inconsistent snapshot"));
        }
        let mut s = self.clone();
        for action in actions {
            match *action {
                Action::Store { card, slot } => {
                    if slot >= 2 {
                        return Err(invalid("unknown slot"));
                    }
                    s.take(card)?;
                    if s.slots[slot] == 0 {
                        add(&mut s.exp, 1)?;
                    } else {
                        s.hand.push(s.slots[slot]);
                    }
                    s.slots[slot] = card;
                }
                Action::Retrieve { slot } => {
                    if slot >= 2 || s.slots[slot] == 0 {
                        return Err(invalid("no stored card"));
                    }
                    s.hand.push(std::mem::take(&mut s.slots[slot]));
                    add(&mut s.exp, -1)?;
                }
                Action::SwapSlots => s.slots.swap(0, 1),
                Action::Fuse => s.fuse(table)?,
                Action::Transform { card, reward } => {
                    if !cards::is_replaceable(card)
                        || s.drawn.contains(&reward)
                        || !table.get(reward).is_some_and(|c| {
                            c.subcategory == DREAM
                                && c.sect == Some(s.sect)
                                && c.realm == s.unlocked()
                        })
                    {
                        return Err(invalid("invalid dream pool draw"));
                    }
                    s.spend()?;
                    s.take(card)?;
                    if dream(table, card) && !s.ancient {
                        add(&mut s.max_hp, 1)?;
                    }
                    s.drawn.push(reward);
                    s.hand.push(reward);
                }
                Action::Explore { ref menu, choice } => {
                    if s.ancient
                        || s.explored
                        || !matches!(s.round, 10 | 13 | 16)
                        || menu.is_empty()
                        || menu.iter().any(|&id| {
                            !table
                                .get(id)
                                .is_some_and(|c| c.subcategory == DREAM && c.sect.unwrap_or(0) == 0)
                        })
                        || (choice != FREE_CHOICE && !menu.contains(&choice))
                    {
                        return Err(invalid("invalid exploration choice or round"));
                    }
                    if choice == FREE_CHOICE {
                        add(&mut s.coral, 1)?;
                    } else {
                        s.hand.push(choice);
                    }
                    s.explored = true;
                }
                Action::Refine { card, ref result } => {
                    if !dream(table, card) {
                        return Err(invalid("only dream refinements"));
                    }
                    s.take(card)?;
                    add(&mut s.exp, cards::refine_exp_gain(card))?;
                    if !s.ancient {
                        add(&mut s.max_hp, 1)?;
                    }
                    s.refine(table, card, result.as_ref())?;
                }
                Action::Exchange { card, reward } => {
                    if !dream(table, card) || !valid(reward) || s.exchanges == 0 {
                        return Err(invalid("invalid ordinary dream replacement"));
                    }
                    s.take(card)?;
                    s.exchanges -= 1;
                    if !s.ancient {
                        add(&mut s.max_hp, 1)?;
                    }
                    s.hand.push(reward);
                }
                Action::NextRound { level } => {
                    if let Some(level) = level {
                        if !(1..=5).contains(&level) {
                            return Err(invalid("invalid player level"));
                        }
                        s.level = level;
                    }
                    add(&mut s.round, 1)?;
                    s.explored = false;
                    if !s.ancient {
                        add(&mut s.max_hp, (s.coral - 3).max(0))?;
                        s.coral = s.coral.min(3) + 1;
                    }
                }
            }
        }
        Ok(s)
    }

    fn take(&mut self, card: i64) -> GlobalResult<()> {
        let index = self
            .hand
            .iter()
            .position(|&id| id == card)
            .ok_or_else(|| invalid("card not in hand"))?;
        self.hand.remove(index);
        Ok(())
    }

    fn spend(&mut self) -> GlobalResult<()> {
        if self.coral == 0 {
            return Err(invalid("no coral left"));
        }
        self.coral -= 1;
        Ok(())
    }

    fn fuse(&mut self, table: &CardTable) -> GlobalResult<()> {
        let src = match self.slots.map(|id| dream(table, id)) {
            [true, false] => 0,
            [false, true] => 1,
            _ => return Err(invalid("need one dream and one material")),
        };
        let old = self.slots[src];
        let material = table
            .get(self.slots[1 - src])
            .filter(|_| self.slots[1 - src] != 0)
            .ok_or_else(|| invalid("missing material"))?;
        let level = material.realm;
        if material.hidden
            || material.subcategory == SUBCAT_MISHU
            || !(1..=5).contains(&level)
            || level > self.unlocked()
            || level == table.realm(old)
        {
            return Err(invalid("invalid fusion material or realm"));
        }
        // Transfer the material's realm in either direction, retaining
        // the dream's position. Some general dreams have no lower realm.
        let target = old + (level - table.realm(old)) * 10_000;
        if !dream(table, target) || table.realm(target) != level {
            return Err(invalid("missing dream at target realm"));
        }
        if !self.ancient {
            self.spend()?;
        }
        self.slots[src] = target;
        self.slots[1 - src] = 0;
        Ok(())
    }

    fn refine(
        &mut self,
        table: &CardTable,
        card: i64,
        result: Option<&RefineResult>,
    ) -> GlobalResult<()> {
        let param = || {
            table
                .get(card)
                .and_then(|c| c.other_params.first().copied())
                .ok_or_else(|| invalid("missing refinement parameters"))
        };
        match (card, result) {
            (FREE_CHOICE, None) => add(&mut self.coral, 1)?,
            (384, receipt) => {
                let eligible = |&id: &i64| {
                    table.get(id).is_some_and(|c| {
                        c.career.unwrap_or(0) > 0 && !c.no_upgrade && table.contains(id + 10_000)
                    })
                };
                match receipt {
                    Some(RefineResult::Upgrade { grid_index })
                        if self.board.get(*grid_index).is_some_and(eligible) =>
                    {
                        self.board[*grid_index] += 10_000
                    }
                    None if !self.board.iter().any(eligible) => {}
                    _ => return Err(invalid("expected an upgradeable profession slot")),
                }
            }
            (385, None) => {
                add(self.buffs.entry(10012).or_default(), param()?)?;
                self.buffs.insert(20078, 1);
            }
            (386 | 10_386, Some(RefineResult::Cards { cards })) => {
                let count = param()?;
                if cards.len() as i64 != count
                    || !cards.iter().all(|&id| {
                        table.get(id).is_some_and(|c| {
                            !c.hidden
                                && c.rarity == 0
                                && c.subcategory == 0
                                && matches!(c.sect, Some(1..=4))
                                && c.sect != Some(self.sect)
                                && c.realm == table.realm(card)
                        })
                    })
                {
                    return Err(invalid("expected other-sect draws at the printed realm"));
                }
                add(&mut self.exp, -count)?;
                self.hand.extend_from_slice(cards);
            }
            (386 | 10_386, None) | (_, Some(_)) => return Err(invalid("wrong refinement receipt")),
            (_, None) => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
