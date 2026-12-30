//! A pile stores catalog indices, one per physical copy, front first.
//! The catalog also contains locked cards and supplies for unselected jobs.
use super::{splitmix64, CardPool, PoolEntry};
use std::collections::VecDeque;

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Order {
    piles: [VecDeque<usize>; 2],
    // Mixed draws use cumulative additions, even after thinning or switching jobs.
    added: [usize; 2],
    pub(super) sect: i64,
    career: Option<i64>,
    level: i64,
}

fn owner(e: &PoolEntry) -> usize {
    // Catnip and combined sect/job cards go in the sect pile.
    usize::from(e.sect.is_none() && e.career.is_some())
}

impl CardPool {
    fn below(&mut self, bound: usize) -> usize {
        self.rng_state = splitmix64(self.rng_state);
        (self.rng_state % bound as u64) as usize
    }

    /// A generated reward advances the draw stream without removing a copy.
    pub(crate) fn sample_gift(&mut self, candidates: &[i64]) -> Option<i64> {
        (!candidates.is_empty()).then(|| candidates[self.below(candidates.len())])
    }

    pub(super) fn start_if_needed(&mut self, sect: Option<i64>, job: Option<i64>, level: i64) {
        if self.order.level == 0 || self.order.sect == 0 {
            self.unlock(
                sect.unwrap_or(self.order.sect),
                job.or(self.order.career),
                level,
            );
        }
    }

    pub(super) fn replace_family(&mut self, i: usize, entry: PoolEntry) {
        self.remove_first(i, i64::MAX);
        self.entries[i] = entry;
        if self.order.level > 0 {
            self.introduce(i, self.available(i), false);
        }
    }

    pub(crate) fn belongs(&self, i: usize) -> bool {
        self.in_catalog(i) || self.foreign_copies.contains_key(&i)
    }

    // Generated cards use the seat's catalog, without foreign physical copies.
    pub(crate) fn in_catalog(&self, i: usize) -> bool {
        self.order.level == 0 || self.native(i)
    }

    fn native(&self, i: usize) -> bool {
        let e = &self.entries[i];
        e.owner.is_none()
            && (e.sect == Some(self.order.sect)
                || (e.career.is_some() && e.career == self.order.career && e.sect.is_none()))
    }

    // Before seat assignment a standalone catalog can be queried as supplied.
    fn available(&self, i: usize) -> i64 {
        let e = &self.entries[i];
        if self.order.level == 0 {
            return e.remaining;
        }
        if e.min_realm > self.order.level {
            return 0;
        }
        if self.native(i) {
            e.remaining
        } else {
            self.foreign_copies
                .get(&i)
                .copied()
                .unwrap_or(0)
                .min(e.remaining)
        }
    }

    fn matching_stock<'a>(
        &'a self,
        matches: impl Fn(&PoolEntry) -> bool + 'a,
    ) -> impl Iterator<Item = (usize, usize)> + 'a {
        self.entries.iter().enumerate().filter_map(move |(i, e)| {
            let n = self.available(i);
            (n > 0 && self.exclude_realm != Some(e.min_realm) && matches(e))
                .then_some((i, n as usize))
        })
    }

    pub(crate) fn live_entries(&self) -> impl Iterator<Item = &PoolEntry> {
        self.matching_stock(|_| true).map(|(i, _)| &self.entries[i])
    }

    // Fisher–Yates on entry to a phase. Insertions at other times preserve
    // the order of everything already in the pile.
    fn shuffle(&mut self, side: usize) {
        for i in (1..self.order.piles[side].len()).rev() {
            let j = self.below(i + 1);
            self.order.piles[side].swap(i, j);
        }
    }

    /// Sample unseen order from remaining counts for a branch. This is an
    /// approximation after front deletion. Canonicalize before shuffling so
    /// a fixed branch seed cannot depend on the live match's hidden order.
    pub fn reseed(&mut self, seed: u64) {
        self.rng_state = seed ^ 0x51AB_C0DE;
        for side in 0..2 {
            self.order.piles[side].make_contiguous().sort_unstable();
            self.shuffle(side);
        }
    }

    fn introduce(&mut self, i: usize, count: i64, shuffle_later: bool) {
        let side = owner(&self.entries[i]);
        for _ in 0..count {
            let end = self.order.piles[side].len();
            let pos = if shuffle_later {
                end
            } else {
                self.below(end + 1)
            };
            self.order.piles[side].insert(pos, i);
            self.order.added[side] += 1;
        }
    }

    pub(crate) fn needs_unlock(&self, sect: i64, career: Option<i64>, level: i64) -> bool {
        self.order.sect != sect
            || level > self.order.level
            || (career.is_some() && career != self.order.career)
    }

    /// Bind a seat, add its first job, or advance to a new phase. Repeated calls
    /// for the same state consume no randomness and cannot restore spent cards.
    ///
    /// # Panics
    /// A catalog built for one sect cannot be rebound to another.
    pub fn unlock(&mut self, sect: i64, career: Option<i64>, level: i64) {
        assert!(
            self.order.sect == 0 || self.order.sect == sect,
            "cannot rebind a seat's sect"
        );
        if !self.needs_unlock(sect, career, level) {
            return;
        }
        if let Some(prev) = self.order.career {
            if career.is_some() && career != Some(prev) {
                self.abandon_job(prev, level);
            }
        }
        let old = self.order.level;
        let level = level.max(old);
        let new_job = career.is_some() && career != self.order.career;
        let new_sect = self.order.sect == 0 && sect > 0;
        self.order.sect = sect;
        self.order.level = level;
        self.order.career = career.or(self.order.career);
        for i in 0..self.entries.len() {
            let e = &self.entries[i];
            let joins = (new_job && e.career == career && e.sect.is_none())
                || (new_sect && e.sect == Some(sect));
            let already_live = if joins {
                self.foreign_copies.remove(&i).unwrap_or(0)
            } else {
                0
            };
            if old == 0 || e.min_realm > old {
                self.introduce(i, self.available(i), level > old);
            } else if joins {
                self.introduce(i, e.remaining - already_live, false);
            }
        }
        if level > old {
            self.shuffle(0);
            self.shuffle(1);
        }
    }

    pub(crate) fn abandon_job(&mut self, old: i64, level: i64) {
        for i in 0..self.entries.len() {
            let e = &self.entries[i];
            if owner(e) == 1 && (e.career == Some(old) || e.min_realm < level - 1) {
                self.remove_first(i, i64::MAX);
                self.entries[i].remaining = 0;
                self.foreign_copies.remove(&i);
            }
        }
        self.order.career = None;
    }

    pub(crate) fn remove_realm(&mut self, realm: i64) {
        for i in 0..self.entries.len() {
            if self.entries[i].min_realm == realm {
                self.remove_first(i, i64::MAX);
            }
        }
    }

    /// Seal the current personal stock, including both faces of a transfer
    /// card. A strategy can have added physical copies of the reverse face.
    pub(crate) fn remove_family(&mut self, card: i64, table: Option<&crate::cards::CardTable>) {
        let key = |id| match table {
            Some(t) => crate::cards::pool_key(t, id, crate::global_env::XIAN_MO_SEASON_MECHANISM),
            None => crate::cards::base_id(id),
        };
        let target = key(card);
        for i in 0..self.entries.len() {
            if key(self.entries[i].card_id) == target {
                self.remove_first(i, i64::MAX);
            }
        }
    }

    pub(crate) fn add_stock(&mut self, i: usize, count: i64) {
        self.entries[i].remaining += count;
        if !self.native(i) {
            *self.foreign_copies.entry(i).or_default() += count;
        }
        if self.order.level > 0 && self.entries[i].min_realm <= self.order.level {
            self.introduce(i, count, false);
        }
    }

    /// Add `count` copies for `Talent 188` (`FZJXCareers`). Native entries
    /// simply gain extra stock; non-native career entries already start with
    /// an untouched catalog count in `entries[i].remaining` (`foreign_copies == 0`),
    /// so we track exact accessible copies in `foreign_copies` and keep
    /// `entries[i].remaining >= foreign_copies` without double-counting.
    pub(crate) fn add_fzjx_stock(&mut self, i: usize, count: i64, current_level: i64) {
        if self.native(i) {
            self.add_stock(i, count);
            return;
        }
        let new_foreign = {
            let slot = self.foreign_copies.entry(i).or_default();
            *slot += count;
            *slot
        };
        if self.entries[i].remaining < new_foreign {
            self.entries[i].remaining = new_foreign;
        }
        let active_level = self.order.level.max(current_level);
        if self.order.level > 0 && self.entries[i].min_realm <= active_level {
            self.introduce(i, count, false);
        }
    }

    fn debit(&mut self, i: usize, n: i64) {
        self.entries[i].remaining -= n;
        if let Some(extra) = self.foreign_copies.get_mut(&i) {
            *extra -= n.min(*extra);
        }
    }

    /// Return a just-drawn physical copy uniformly into its pile for an exchange
    /// low-realm redraw without altering cumulative `order.added` weights.
    fn put_back(&mut self, i: usize, side: usize) {
        self.entries[i].remaining += 1;
        if !self.native(i) {
            *self.foreign_copies.entry(i).or_default() += 1;
        }
        let pos = self.below(self.order.piles[side].len() + 1);
        self.order.piles[side].insert(pos, i);
    }

    pub(super) fn remove_first(&mut self, i: usize, limit: i64) {
        let mut left = limit.min(self.available(i));
        if left <= 0 {
            return;
        }
        if self.order.level == 0 {
            self.debit(
                i,
                left.min(self.foreign_copies.get(&i).copied().unwrap_or(left)),
            );
            return;
        }
        let pile = &mut self.order.piles[owner(&self.entries[i])];
        let before = pile.len();
        pile.retain(|&idx| {
            let remove = idx == i && left > 0;
            left -= i64::from(remove);
            !remove
        });
        let n = before - pile.len();
        self.debit(i, n as i64);
    }

    fn top_entry(&mut self, side: usize, max: i64, job: Option<i64>) -> Option<usize> {
        self.top_entry_from(side, 0, max, job)
    }

    fn top_entry_from(&mut self, side: usize, min: i64, max: i64, job: Option<i64>) -> Option<usize> {
        let eligible = |i: usize| {
            let e = &self.entries[i];
            self.exclude_realm != Some(e.min_realm)
                && (min..=max).contains(&e.min_realm)
                && self.available(i) > 0
                && (job.is_none() || e.career == job)
        };
        let pile = &self.order.piles[side];
        let pos = if self.fitted_weights {
            // Retain the explicit legacy option for existing training clients.
            let weight = |i| {
                if eligible(i) {
                    (super::fitted_realm_weight(max, self.entries[i].min_realm) * 1000.0) as usize
                } else {
                    0
                }
            };
            let total: usize = pile.iter().map(|&i| weight(i)).sum();
            if total == 0 {
                return None;
            }
            let next = splitmix64(self.rng_state);
            let mut roll = next % total as u64;
            let p = pile.iter().position(|&i| {
                let w = weight(i) as u64;
                if roll < w {
                    return true;
                }
                roll -= w;
                false
            })?;
            self.rng_state = next;
            p
        } else {
            pile.iter().position(|&i| eligible(i))?
        };
        let i = self.order.piles[side].remove(pos)?;
        self.debit(i, 1);
        Some(i)
    }

    pub(super) fn top(&mut self, side: usize, max: i64, job: Option<i64>) -> Option<i64> {
        self.top_entry(side, max, job).map(|i| self.entries[i].card_id)
    }

    /// Higher-tier sect and career talent draws skip Qi Refining copies in place.
    pub(crate) fn draw_from_foundation(
        &mut self, sect: i64, job: Option<i64>, level: i64,
    ) -> Option<i64> {
        self.start_if_needed(Some(sect), job, level);
        if self.order.sect != sect {
            return None;
        }
        self.top_entry_from(usize::from(job.is_some()), 2, level, job)
            .map(|i| self.entries[i].card_id)
    }

    pub(super) fn mixed(&mut self, max: i64) -> Option<i64> {
        let [sect, job] = self.order.added;
        if sect + job == 0 {
            return None;
        }
        let side = usize::from(self.below(sect + job) >= sect);
        self.top(side, max, None)
            .or_else(|| self.top(1 - side, max, None))
    }

    /// Restricted mixed draws take the last matching copy in the chosen
    /// pile. Try the other pile without unlocking cards or lowering the realm.
    pub(crate) fn mixed_at_realm(&mut self, realm: i64) -> Option<i64> {
        let [sect, job] = self.order.added;
        if sect + job == 0 || self.exclude_realm == Some(realm) {
            return None;
        }
        let first = usize::from(self.below(sect + job) >= sect);
        for side in [first, 1 - first] {
            if let Some(pos) = self.order.piles[side].iter().rposition(|&i| {
                self.entries[i].min_realm == realm && self.available(i) > 0
            }) {
                let i = self.order.piles[side].remove(pos)?;
                self.debit(i, 1);
                return Some(self.entries[i].card_id);
            }
        }
        None
    }

    /// Ordinary card-exchange draw with live-evidenced single-step low-realm
    /// redraw (1,420 live server receipts, LR = 2.54e6 on first exchange):
    /// - First exchange of the round: ZhuJi R1 or JinDan+ R1/R2 redraws 100%
    ///   (re-picking pile); other below-level draws redraw in the same pile
    ///   with probability `min(1, N / 1024)`.
    /// - Subsequent exchanges: below-level draws redraw in the same pile with
    ///   probability `min(1, N / 512)` (ZhuJi) or `min(1, N / 1024)` (JinDan+).
    ///
    /// Legacy opt-in `fitted_weights` callers keep `mixed()` untouched.
    pub(super) fn mixed_exchange(&mut self, max: i64, first_exchange: bool) -> Option<i64> {
        if self.fitted_weights || max <= 1 {
            return self.mixed(max);
        }
        let [sect, job] = self.order.added;
        if sect + job == 0 {
            return None;
        }
        let chosen = usize::from(self.below(sect + job) >= sect);
        let (drawn_side, i) = if let Some(i) = self.top_entry(chosen, max, None) {
            (chosen, i)
        } else {
            (1 - chosen, self.top_entry(1 - chosen, max, None)?)
        };
        let card_realm = self.entries[i].min_realm;
        if card_realm >= max {
            return Some(self.entries[i].card_id);
        }
        let guaranteed_repick = first_exchange
            && ((max == 2 && card_realm == 1) || (max >= 3 && card_realm <= 2));
        if guaranteed_repick {
            self.put_back(i, drawn_side);
            return self.mixed(max);
        }
        let n_pile = self.order.piles[drawn_side].len() + 1;
        let denom = if !first_exchange && max == 2 { 512 } else { 1024 };
        if self.below(denom) < n_pile.min(denom) {
            self.put_back(i, drawn_side);
            return self
                .top(drawn_side, max, None)
                .or_else(|| self.top(1 - drawn_side, max, None));
        }
        Some(self.entries[i].card_id)
    }

    // Remove exactly the selected physical copy, leaving all other cards in order.
    fn take_copy(&mut self, i: usize, rank: usize) -> Option<i64> {
        if self.order.level != 0 {
            let pile = &mut self.order.piles[owner(&self.entries[i])];
            let pos = pile
                .iter()
                .enumerate()
                .filter(|&(_, &idx)| idx == i)
                .nth(rank)?
                .0;
            pile.remove(pos);
        }
        self.debit(i, 1);
        Some(self.entries[i].card_id)
    }

    /// AddCardPool and JiCard draws can arrive before this realm is unlocked.
    /// Debit a reserved copy without unlocking the pile or touching other jobs.
    pub(crate) fn take_strategy_guarantee(&mut self, card: i64) {
        let base = crate::cards::base_id(card);
        if self.order.level > 0 {
            if let Some(i) = self.entries.iter().position(|e| {
                e.card_id == base && e.min_realm > self.order.level && e.remaining > 0
            }) {
                if self.native(i) || self.foreign_copies.get(&i).copied().unwrap_or(0) > 0 {
                    self.debit(i, 1);
                }
                return;
            }
        }
        let _ = self.draw_by_card_id(card, i64::MAX);
    }

    /// Prefer the physical grade chosen from a picker; ordinary family
    /// requests still resolve against the base catalog entry.
    pub(crate) fn draw_by_card_id(&mut self, card_id: i64, level: i64) -> Option<i64> {
        let base = crate::cards::base_id(card_id);
        let (i, count) = self
            .matching_stock(|e| e.card_id == card_id && e.min_realm <= level)
            .next()
            .or_else(|| self.matching_stock(|e| {
                crate::cards::base_id(e.card_id) == base && e.min_realm <= level
            }).next())?;
        let rank = self.below(count);
        self.take_copy(i, rank)
    }

    /// Pick by physical copy. Seasonal effects supply their own RNG stream.
    pub(crate) fn draw_matching(
        &mut self,
        rng: Option<&mut crate::offers::OfferRng>,
        matches: impl Fn(&PoolEntry) -> bool,
    ) -> Option<i64> {
        let total = self.matching_stock(&matches).map(|(_, n)| n).sum();
        if total == 0 {
            return None;
        }
        let mut rank = match rng {
            Some(rng) => rng.below(total),
            None => self.below(total),
        };
        let (i, _) = self.matching_stock(matches).find(|&(_, n)| {
            if rank < n {
                return true;
            }
            rank -= n;
            false
        })?;
        self.take_copy(i, rank)
    }
}

#[cfg(test)]
mod tests;
