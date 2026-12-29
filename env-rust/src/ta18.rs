//! Opt-in settlement for TA18's preparation layer. Normal match setup, pools and
//! battle play never call this module. Supply the pre-settlement snapshot and
//! recorded parameters, and refresh the snapshot before the next round.

use std::collections::{BTreeMap, VecDeque};

const MAX_INCOME: i64 = 88_888_888;
const MAX_BALANCE: i64 = 1_888_888_888;
const REPEAT: i64 = 205;
const BONUS: i64 = 463;
const PENALTY: i64 = 464;
const DOUBLE: i64 = 465;
const TRIPLE: i64 = 466;
const REST_BONUS: i64 = 467;
const FURNACE_BONUS: i64 = 468;
const REFINE_BONUS: i64 = 471;
const REFINE_DOUBLE: i64 = 472;
const BAT: i64 = 473;
const STAMINA: i64 = 10031;
const BALANCE: i64 = 10032;
const LIMIT: i64 = 10033;
const CHANT: i64 = 10034;
const BASE_REFINE: i64 = 10035;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// None is locked. Some(0) is unlocked and empty.
    pub slots: Vec<Option<i64>>,
    pub hand: Vec<i64>,
    pub talents: Vec<i64>,
    pub buffs: BTreeMap<i64, i64>,
}

impl Snapshot {
    fn get(&self, key: i64) -> i64 {
        self.buffs.get(&key).copied().unwrap_or(0)
    }
    fn add(&mut self, key: i64, delta: i64) {
        *self.buffs.entry(key).or_default() += delta;
    }
    fn take(&mut self, key: i64) -> i64 {
        self.buffs.remove(&key).unwrap_or(0)
    }
    pub fn balance(&self) -> i64 {
        self.get(BALANCE)
    }
    pub fn stamina(&self) -> i64 {
        self.get(STAMINA)
    }
    pub fn stamina_limit(&self) -> i64 {
        self.get(LIMIT)
    }

    fn restore(&mut self, amount: i64) {
        self.add(STAMINA, amount.min(self.stamina_limit() - self.stamina()));
    }
    fn pay(&mut self, cost: i64) -> bool {
        if self.stamina() < cost {
            return false;
        }
        self.add(STAMINA, -cost);
        true
    }
}

/// These effects need a server response. No random choices are made locally.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    RefineDraw { card: i64, expected: Option<usize> },
    EndDraw { card: i64, expected: usize },
    HandOverflow { card: i64 },
    NextRoundSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Income {
    pub card: i64,
    pub amount: i64,
    pub applied: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settlement {
    pub state: Snapshot,
    pub income: Vec<Income>,
    pub pending: Vec<Pending>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("unknown TA18 card or durability state {0}")]
    UnknownCard(i64),
    #[error("invalid TA18 stamina, balance or buff count")]
    InvalidState,
    #[error("invalid TA18 hand index {0}")]
    HandIndex(usize),
    #[error("TA18 card {0} needs a recorded card id")]
    MissingCard(i64),
    #[error("TA18 card {0} needs a recorded value")]
    MissingValue(i64),
    #[error("unused TA18 parameters: {cards} cards, {values} values")]
    Unused { cards: usize, values: usize },
}

pub fn is_event_card(id: i64) -> bool {
    matches!(id, 223..=257 | 10244..=10251 | 20251)
}

#[derive(Default)]
struct Tape {
    cards: VecDeque<i64>,
    values: VecDeque<i64>,
}

fn multiply(mut amount: i64, copies: i64, factor: i64) -> i64 {
    if amount <= 0 {
        return 0;
    }
    for _ in 0..copies {
        if amount >= MAX_INCOME {
            break;
        }
        amount *= factor;
    }
    amount.min(MAX_INCOME)
}

impl Settlement {
    fn new(before: &Snapshot) -> Result<Self, Error> {
        for &id in before
            .hand
            .iter()
            .chain(before.slots.iter().flatten().filter(|&&id| id != 0))
        {
            if !is_event_card(id) {
                return Err(Error::UnknownCard(id));
            }
        }
        if !(0..=MAX_BALANCE).contains(&before.balance())
            || !(0..=before.stamina_limit()).contains(&before.stamina())
            || before.buffs.iter().any(|(&key, &value)| {
                matches!(key, 205 | 463..=468 | 471..=473 | 10031..=10035)
                    && !(0..=i64::from(i32::MAX)).contains(&value)
            })
        {
            return Err(Error::InvalidState);
        }
        Ok(Self {
            state: before.clone(),
            income: vec![],
            pending: vec![],
        })
    }

    fn post(&mut self, card: i64, amount: i64) {
        let applied = amount.min(MAX_BALANCE - self.state.balance());
        self.state.add(BALANCE, applied);
        self.income.push(Income {
            card,
            amount,
            applied,
        });
    }

    fn credit(&mut self, card: i64, amount: i64, spell: bool) {
        if amount <= 0 {
            return;
        }
        let net = (amount + self.state.get(BONUS) - self.state.take(PENALTY)).max(1);
        let doubled = multiply(net, self.state.take(DOUBLE), 2);
        let mut value = multiply(doubled, self.state.take(TRIPLE), 3) as f32;
        // Round after each individual talent, in this order, using single precision.
        if spell {
            for talent in [9005, 19005, 29005, 39005] {
                if self.state.talents.contains(&talent) {
                    value = (value * if talent < 29005 { 1.2 } else { 1.5 }).ceil();
                }
            }
        }
        self.post(card, (value as i64).min(MAX_INCOME));
    }

    fn deal(&mut self, tape: &mut Tape, card: i64, count: i64) -> Result<(), Error> {
        // The displayed hand is refreshed once at the end of the batch.
        let before = self.state.hand.len();
        for _ in 0..count {
            let next = tape.cards.pop_front().ok_or(Error::MissingCard(card))?;
            if next != 223 && before < 50 {
                self.state.hand.push(next);
            }
        }
        if before < 50 && self.state.hand.len() > 50 {
            self.pending.push(Pending::HandOverflow { card });
        }
        Ok(())
    }

    fn execute(
        &mut self,
        tape: &mut Tape,
        slot: usize,
        id: i64,
        repeat: bool,
    ) -> Result<(), Error> {
        let family = id % 10000;
        let stamina = self.state.stamina();
        match family {
            223 => {
                self.state.restore(2);
                if self.state.get(REST_BONUS) > 0 {
                    self.state
                        .restore(self.state.stamina_limit() - self.state.stamina());
                    self.credit(id, self.state.get(REST_BONUS), false);
                }
            }
            224 | 228 | 233 => {
                let count = match family {
                    224 => 1,
                    228 => 2,
                    _ => 3,
                };
                if self.state.pay(2 * count) {
                    let extra = self.state.take(FURNACE_BONUS);
                    self.deal(tape, id, count + extra)?;
                }
            }
            225..=227 | 229..=232 => {
                let sale = match family {
                    225 => 14,
                    226 | 227 => 18,
                    229 => 24,
                    230 | 231 => 30,
                    _ => 40,
                };
                self.credit(id, sale, false);
                if !repeat {
                    self.state.slots[slot] = Some(0);
                }
            }
            234 => {
                let roll = tape.values.pop_front().ok_or(Error::MissingValue(id))?;
                if i32::try_from(roll).is_err() {
                    return Err(Error::InvalidState);
                }
                self.credit(id, roll, true);
            }
            235 => {
                if self.state.pay(1) {
                    self.credit(id, 8, true);
                }
            }
            236 => {
                if self.state.pay(2) {
                    self.state.add(BONUS, 2);
                }
            }
            237 => {
                self.state.restore(2);
                self.credit(id, 4, true);
            }
            238 => self
                .state
                .restore((self.state.stamina_limit() - stamina) / 2),
            239 => {
                for _ in 0..3 {
                    self.credit(id, 4, true);
                }
            }
            240 => self.credit(id, 2 * (self.state.stamina_limit() - stamina), true),
            241 => {
                self.credit(id, 3 + self.state.get(CHANT), true);
                self.state.add(CHANT, 3);
            }
            242 => {
                self.state.pay(stamina);
                self.credit(id, 4 * stamina, true);
            }
            243 => self.state.add(DOUBLE, 1),
            244 => self.credit(id, 12, false),
            245 => self.credit(id, (self.state.balance() / 3).min(14), false),
            246 => self.state.restore(8),
            247 => {
                self.credit(id, 9, false);
                if stamina < 3 {
                    self.credit(id, 9, false);
                }
            }
            248 => {
                self.state.restore(4);
                self.credit(id, self.state.stamina(), false);
            }
            249 => {
                if !self.state.pay(2) {
                    return Ok(());
                }
                self.state.add(BONUS, 4);
            }
            250 => self.state.add(REST_BONUS, 10),
            251 => self.credit(
                id,
                match id {
                    251 => 15,
                    10251 => 30,
                    _ => 60,
                },
                false,
            ),
            252 => self.deal(tape, id, 1)?,
            253 => self.state.add(TRIPLE, 1),
            254..=256 => {}
            257 => self.state.add(REPEAT, 1),
            _ => return Err(Error::UnknownCard(id)),
        }
        if !repeat && (244..=253).contains(&family) {
            if self.state.talents.contains(&9006)
                && tape.values.pop_front().ok_or(Error::MissingValue(id))? < 50
            {
                return Ok(());
            }
            self.state.slots[slot] = Some(if is_event_card(id + 10000) {
                id + 10000
            } else {
                0
            });
        }
        Ok(())
    }
}

/// Replay one TA18 business round. Extra or missing parameters reject the
/// entire result, leaving the caller's snapshot untouched.
pub fn run(before: &Snapshot, battle_params: &[i64]) -> Result<Settlement, Error> {
    let mut out = Settlement::new(before)?;
    let mut tape = Tape::default();
    for &n in battle_params {
        if is_event_card(n) {
            tape.cards.push_back(n);
        } else {
            tape.values.push_back(n);
        }
    }
    let bonus: i64 = before
        .talents
        .iter()
        .map(|&t| match t {
            9004 | 19004 => 1,
            29004 | 39004 => 2,
            _ => 0,
        })
        .sum();
    if bonus > 0 {
        out.state.add(FURNACE_BONUS, bonus);
    }
    for slot in &before.slots {
        if *slot == Some(254) {
            out.state.add(BAT, 1);
        }
    }
    for slot in 0..out.state.slots.len() {
        let Some(physical) = out.state.slots[slot] else {
            continue;
        };
        let id = if physical == 0 { 223 } else { physical };
        if physical != 0 && out.state.get(REPEAT) > 0 {
            out.state.add(REPEAT, -1);
            out.execute(&mut tape, slot, id, true)?;
        }
        out.execute(&mut tape, slot, id, false)?;
        out.credit(id, out.state.get(BAT), false);
    }
    for slot in 0..out.state.slots.len() {
        match out.state.slots[slot] {
            Some(255) => out.pending.push(Pending::EndDraw {
                card: 255,
                expected: 2,
            }),
            Some(256) => out.credit(256, (out.state.balance() / 5).min(200), false),
            _ => {}
        }
    }
    if bonus > 0 {
        out.state.take(FURNACE_BONUS);
    }
    if !tape.values.is_empty() || !tape.cards.is_empty() {
        return Err(Error::Unused {
            cards: tape.cards.len(),
            values: tape.values.len(),
        });
    }
    out.pending.push(Pending::NextRoundSnapshot);
    Ok(out)
}

/// Refine one hand card. Draw requests are reported for server reconciliation.
pub fn refine(before: &Snapshot, index: usize) -> Result<Settlement, Error> {
    let mut out = Settlement::new(before)?;
    if index >= out.state.hand.len() {
        return Err(Error::HandIndex(index));
    }
    let card = out.state.hand.remove(index);
    let family = card % 10000;
    let extra = match family {
        225 => 6,
        231 => 8 + before.stamina(),
        _ => 0,
    };
    out.post(
        card,
        multiply(
            extra + before.get(BASE_REFINE) + before.get(REFINE_BONUS),
            before.get(REFINE_DOUBLE),
            2,
        ),
    );
    match family {
        226 | 230 | 232 => {
            let expected = match family {
                226 => Some(1),
                230 => Some(2),
                _ => None,
            };
            if family == 232 {
                out.state.restore(before.stamina_limit() - before.stamina());
            }
            out.pending.push(Pending::RefineDraw { card, expected });
        }
        227 => out.state.restore(4),
        229 => {
            out.state.add(LIMIT, 1);
            out.state.restore(3);
        }
        249 => out.state.add(REFINE_BONUS, 4),
        253 => out.state.add(REFINE_DOUBLE, 1),
        _ => {}
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(ids: &[i64]) -> Snapshot {
        Snapshot {
            slots: ids.iter().copied().map(Some).collect(),
            buffs: BTreeMap::from([(LIMIT, 8)]),
            ..Snapshot::default()
        }
    }

    fn amounts(out: &Settlement) -> Vec<i64> {
        out.income.iter().map(|i| i.amount).collect()
    }

    #[test]
    fn event_domain_is_exactly_44_states() {
        let ids: Vec<_> = (0..=30258).filter(|&n| is_event_card(n)).collect();
        assert_eq!(
            ids,
            (223..=257)
                .chain(10244..=10251)
                .chain([20251])
                .collect::<Vec<_>>()
        );
        for id in [222, 258, 10252, 20244, 30251, 1000223] {
            assert_eq!(run(&start(&[id]), &[]), Err(Error::UnknownCard(id)));
        }
    }

    #[test]
    fn bat_follows_each_unlocked_slot_and_can_consume_the_new_multiplier() {
        let mut s = start(&[243, 254, 0, 0, 244]);
        s.slots[3] = None;
        let out = run(&s, &[]).unwrap();
        assert_eq!(amounts(&out), [2, 1, 1, 12, 1]);
        assert_eq!(out.state.stamina(), 2);
        assert_eq!(out.state.slots[4], Some(10244));
        assert_eq!(s.slots[4], Some(244));
    }

    #[test]
    fn repeat_skips_empty_slots_but_is_spent_on_a_passive() {
        let out = run(&start(&[257, 0, 225, 257, 255, 241]), &[]).unwrap();
        assert_eq!(amounts(&out), [14, 14, 3]);
        assert_eq!(out.state.slots[2], Some(0));
        assert_eq!(
            out.pending,
            [
                Pending::EndDraw {
                    card: 255,
                    expected: 2
                },
                Pending::NextRoundSnapshot
            ]
        );
    }

    #[test]
    fn all_pills_use_distinct_sale_prices() {
        let out = run(&start(&[225, 226, 227, 229, 230, 231, 232]), &[]).unwrap();
        assert_eq!(amounts(&out), [14, 18, 18, 24, 30, 30, 40]);
        assert!(out.state.slots.iter().all(|&c| c == Some(0)));
    }

    #[test]
    fn first_affordable_furnace_uses_the_bonus_and_only_consumes_card_parameters() {
        let mut s = start(&[233, 224, 234, 252, 246, 228]);
        s.talents = vec![9004, 29004];
        s.add(STAMINA, 2);
        let out = run(&s, &[225, 7, 227, 223, 230, 223, 231, 229]).unwrap();
        assert_eq!(amounts(&out), [7]);
        assert_eq!(out.state.hand, [225, 227, 230, 231, 229]);
        assert_eq!(out.state.get(FURNACE_BONUS), 0);
        assert_eq!(out.state.stamina(), 4);
        let out = run(&start(&[246, 233, 235, 235, 234]), &[225, 6, 226, 227]).unwrap();
        assert_eq!(amounts(&out), [8, 8, 6]);
        assert_eq!(out.state.stamina(), 0);
        assert_eq!(out.state.hand, [225, 226, 227]);
    }

    #[test]
    fn incomplete_or_leftover_tapes_are_errors_and_leave_the_input_untouched() {
        let s = start(&[246, 233]);
        assert_eq!(run(&s, &[225, 226]), Err(Error::MissingCard(233)));
        assert_eq!(
            run(&s, &[225, 226, 227, 9]),
            Err(Error::Unused {
                cards: 0,
                values: 1
            })
        );
        assert_eq!(run(&start(&[234]), &[]), Err(Error::MissingValue(234)));
        assert_eq!(s.stamina(), 0);
        assert_eq!(s.slots[0], Some(246));
    }

    #[test]
    fn refinement_grants_are_applied_after_the_current_card() {
        let mut s = start(&[]);
        s.hand = vec![10249, 253, 225, 231, 229, 232];
        s.add(BASE_REFINE, 1);
        s.add(STAMINA, 2);
        s.add(DOUBLE, 1);
        for expected in [1, 5, 22, 30, 10, 10] {
            let out = refine(&s, 0).unwrap();
            assert_eq!(out.state.hand.len() + 1, s.hand.len());
            assert_eq!(amounts(&out), [expected]);
            if out.state.hand.is_empty() {
                assert_eq!(
                    out.pending,
                    [Pending::RefineDraw {
                        card: 232,
                        expected: None
                    }]
                );
            }
            s = out.state;
        }
        assert_eq!((s.stamina_limit(), s.stamina(), s.get(DOUBLE)), (9, 9, 1));
    }

    #[test]
    fn refinement_requires_authoritative_draws() {
        for (card, n) in [(226, 1), (230, 2)] {
            let mut s = start(&[]);
            s.hand = vec![227, card];
            let out = refine(&s, 1).unwrap();
            assert_eq!(
                out.pending,
                [Pending::RefineDraw {
                    card,
                    expected: Some(n)
                }]
            );
            assert_eq!(out.state.hand, [227]);
            assert_eq!(refine(&out.state, 0).unwrap().state.stamina(), 4);
        }
    }

    #[test]
    fn spell_rounding_is_per_transaction_and_per_talent() {
        let mut s = start(&[239]);
        s.talents = vec![9005, 19005];
        s.buffs
            .extend([(BONUS, 2), (PENALTY, 3), (DOUBLE, 1), (TRIPLE, 1)]);
        assert_eq!(amounts(&run(&s, &[]).unwrap()), [27, 10, 10]);
    }

    #[test]
    fn durability_uses_one_roll_per_completed_activation_and_tracks_current_tier() {
        let mut s = start(&[257, 251, 10251, 20251]);
        s.talents = vec![9006];
        let out = run(&s, &[49, 50, 99]).unwrap();
        assert_eq!(amounts(&out), [15, 15, 30, 60]);
        assert_eq!(out.state.slots, [257, 251, 20251, 0].map(Some));
        assert_eq!(run(&s, &[]), Err(Error::MissingValue(251)));
        let mut s = start(&[257, 249, 245]);
        s.add(STAMINA, 2);
        s.talents = vec![9006];
        let out = run(&s, &[60]).unwrap();
        assert_eq!(out.state.get(BONUS), 4);
        assert_eq!(out.state.slots, [257, 249, 10245].map(Some));
    }

    #[test]
    fn each_end_effect_uses_the_updated_balance() {
        let mut s = start(&[256, 256]);
        s.add(BALANCE, 100);
        assert_eq!(amounts(&run(&s, &[]).unwrap()), [20, 24]);
    }

    #[test]
    fn stamina_and_persistent_chant_progress_in_slot_order() {
        let mut s = start(&[238, 248, 242, 250, 0, 257, 241]);
        s.add(STAMINA, 1);
        let out = run(&s, &[]).unwrap();
        assert_eq!(amounts(&out), [8, 32, 10, 3, 6]);
        assert_eq!((out.state.stamina(), out.state.get(CHANT)), (8, 6));
        let out = run(&start(&[237, 236, 235, 240, 253, 247]), &[]).unwrap();
        assert_eq!(amounts(&out), [4, 18, 33, 11]);
        assert_eq!(out.state.balance(), 66);
    }

    #[test]
    fn capped_income_and_full_hands_still_consume_parameters() {
        let mut s = start(&[244, 252]);
        s.hand = vec![225; 50];
        s.add(BALANCE, MAX_BALANCE - 1);
        s.add(DOUBLE, 30);
        let out = run(&s, &[225]).unwrap();
        assert_eq!(
            out.income,
            [Income {
                card: 244,
                amount: MAX_INCOME,
                applied: 1
            }]
        );
        assert_eq!(out.state.balance(), MAX_BALANCE);
        assert_eq!(out.state.hand.len(), 50);
        let mut s = start(&[246, 228]);
        s.hand = vec![225; 49];
        let out = run(&s, &[226, 227]).unwrap();
        assert!(out.pending.contains(&Pending::HandOverflow { card: 228 }));
    }
}
