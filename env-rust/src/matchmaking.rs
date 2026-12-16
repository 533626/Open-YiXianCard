//! 8人对局配对与镜像虚影（Ghost / Mirror Matching）算法。
//!
//! 原作机制（七傀儡房 472 局真实对局语料取证，docs/CAMPAIGN_SIM_RULES.md「人机配对」）：
//! 1. 全员存活（8人）的 R1–R7 为确定性固定有序配对模板 `PAIR_TEMPLATE`，仅座位随机；
//! 2. 之后（R8 起）或有玩家被淘汰后，在存活玩家中动态配对，惩罚最近交过手的对手（优先避开最近 2 轮交战者）；
//! 3. 存活人数为奇数时，在存活玩家中均匀随机选择 1 名落单者（Lone Player）；
//!    落单者对阵另一名存活玩家当轮阵面的【镜像虚影】（Ghost）。
//!    镜像战中：落单者若战败正常扣除命元并计负场；若落单者获胜，被镜像的目标玩家不受任何伤害与胜负影响。

use std::collections::HashMap;

use crate::global_env::GlobalResult;

/// R1–R7 全员存活时的确定性配对模板（以座位号 0..7 索引）。
/// 473/473 局语料精确同构。
pub const PAIR_TEMPLATE: [[(usize, usize); 4]; 7] = [
    [(0, 2), (1, 6), (3, 5), (4, 7)],
    [(0, 6), (1, 5), (2, 4), (3, 7)],
    [(0, 5), (1, 7), (2, 3), (4, 6)],
    [(0, 7), (1, 2), (3, 6), (4, 5)],
    [(0, 4), (1, 3), (2, 6), (5, 7)],
    [(0, 3), (1, 4), (2, 5), (6, 7)],
    [(0, 1), (2, 7), (3, 4), (5, 6)],
];

/// 单场对决配对。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchPair {
    /// 席位 1（若为镜像战，此方为承受真实胜负扣血的落单玩家）。
    pub p1: usize,
    /// 席位 2（若为镜像战，此方为被镜像的实体，不受此场战斗胜负损伤）。
    pub p2: usize,
    /// 是否为镜像战（true 表示 p2 为当轮虚影，p2 命元不扣、胜场不加）。
    pub is_mirror: bool,
}

/// 快速伪随机数生成器（SplitMix64），用于配对流分歧。
#[derive(Debug, Clone)]
pub struct PairRng(u64);

impl PairRng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn gen_range(&mut self, max: usize) -> usize {
        if max <= 1 {
            return 0;
        }
        (self.next_u64() % max as u64) as usize
    }

    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.gen_range(i + 1);
            slice.swap(i, j);
        }
    }
}

/// 8 人配对器状态机。
#[derive(Debug, Clone)]
pub struct Matchmaker {
    /// 座位随机置换映射（R1 开局播种后固定，将 0..7 座位映射为席位 ID）。
    pub seats_order: [usize; 8],
    /// 最近交手轮次记录：(min(a, b), max(a, b)) -> 最近交战 round。
    pub last_met: HashMap<(usize, usize), u32>,
    /// Set on forked rollout branches so unseen R1–R7 rounds use randomized
    /// dynamic matching instead of the authoritative `PAIR_TEMPLATE`.
    pub dynamic_only: bool,
    /// Optional `(round, seat, opponent, is_mirror)` constraint preserving the
    /// already-announced current-round pairing at the fork boundary only.
    pub pinned_pair: Option<(u32, usize, usize, bool)>,
}

impl Default for Matchmaker {
    fn default() -> Self {
        Self {
            seats_order: [0, 1, 2, 3, 4, 5, 6, 7],
            last_met: HashMap::new(),
            dynamic_only: false,
            pinned_pair: None,
        }
    }
}

impl Matchmaker {
    /// 开局初始化：按局种子随机打乱 8 个座位的对应席位。
    pub fn init_seats(&mut self, seed: u64) {
        let mut rng = PairRng::new(seed ^ 0x000A_11CE_B007);
        rng.shuffle(&mut self.seats_order);
        self.last_met.clear();
        self.dynamic_only = false;
        self.pinned_pair = None;
    }

    fn key(a: usize, b: usize) -> (usize, usize) {
        (a.min(b), a.max(b))
    }

    fn rounds_since(&self, a: usize, b: usize, current_round: u32) -> u32 {
        match self.last_met.get(&Self::key(a, b)) {
            Some(&last) => current_round.saturating_sub(last),
            None => 1 << 20,
        }
    }

    fn append_dynamic_pairs(
        &mut self,
        round: u32,
        pool: &[usize],
        rng: &mut PairRng,
        pairs: &mut Vec<MatchPair>,
    ) {
        if pool.len() < 2 {
            return;
        }
        if pool.len().is_multiple_of(2) {
            let matched = self.best_even_matching(round, pool, rng);
            for (p1, p2) in matched {
                self.last_met.insert(Self::key(p1, p2), round);
                pairs.push(MatchPair {
                    p1,
                    p2,
                    is_mirror: false,
                });
            }
        } else {
            let lone_idx = rng.gen_range(pool.len());
            let lone = pool[lone_idx];
            let rest: Vec<usize> = pool.iter().copied().filter(|&x| x != lone).collect();
            let matched = self.best_even_matching(round, &rest, rng);
            for (p1, p2) in matched {
                self.last_met.insert(Self::key(p1, p2), round);
                pairs.push(MatchPair {
                    p1,
                    p2,
                    is_mirror: false,
                });
            }
            let mirror_target_idx = rng.gen_range(rest.len());
            let mirror_target = rest[mirror_target_idx];
            self.last_met.insert(Self::key(lone, mirror_target), round);
            pairs.push(MatchPair {
                p1: lone,
                p2: mirror_target,
                is_mirror: true,
            });
        }
    }

    /// 生成当轮全房对决配对。
    ///
    /// - `round`: 当前轮次（1-indexed）。
    /// - `alive`: 当前存活的席位列表。
    /// - `seed`: 本轮配对随机种子。
    pub fn pair_round(
        &mut self,
        round: u32,
        alive: &[usize],
        seed: u64,
    ) -> GlobalResult<Vec<MatchPair>> {
        if alive.len() < 2 {
            return Ok(Vec::new());
        }

        let mut rng = PairRng::new(seed ^ (round as u64).wrapping_mul(0x517C_C1B7_2722_0A95));

        if let Some((pin_round, p1, p2, is_mirror)) = self.pinned_pair {
            if pin_round == round && p1 != p2 && alive.contains(&p1) && alive.contains(&p2) {
                let mut pairs = Vec::with_capacity(alive.len().div_ceil(2));
                if is_mirror {
                    let rest: Vec<usize> = alive.iter().copied().filter(|&x| x != p1).collect();
                    self.append_dynamic_pairs(round, &rest, &mut rng, &mut pairs);
                    self.last_met.insert(Self::key(p1, p2), round);
                    pairs.push(MatchPair {
                        p1,
                        p2,
                        is_mirror: true,
                    });
                    return Ok(pairs);
                } else {
                    self.last_met.insert(Self::key(p1, p2), round);
                    pairs.push(MatchPair {
                        p1,
                        p2,
                        is_mirror: false,
                    });
                    let rest: Vec<usize> = alive
                        .iter()
                        .copied()
                        .filter(|&x| x != p1 && x != p2)
                        .collect();
                    self.append_dynamic_pairs(round, &rest, &mut rng, &mut pairs);
                    return Ok(pairs);
                }
            }
        }

        if !self.dynamic_only
            && alive.len() == 8
            && round >= 1
            && (round as usize) <= PAIR_TEMPLATE.len()
        {
            let tmpl = PAIR_TEMPLATE[(round - 1) as usize];
            let mut pairs = Vec::with_capacity(4);
            for &(s_a, s_b) in &tmpl {
                let p1 = self.seats_order[s_a];
                let p2 = self.seats_order[s_b];
                self.last_met.insert(Self::key(p1, p2), round);
                pairs.push(MatchPair {
                    p1,
                    p2,
                    is_mirror: false,
                });
            }
            return Ok(pairs);
        }

        let mut pairs = Vec::new();
        self.append_dynamic_pairs(round, alive, &mut rng, &mut pairs);
        Ok(pairs)
    }

    /// 对偶数个存活者执行 32 次随机打乱，选取“最近交手惩罚代价”最小的一组配对。
    fn best_even_matching(
        &self,
        round: u32,
        pool: &[usize],
        rng: &mut PairRng,
    ) -> Vec<(usize, usize)> {
        let n = pool.len();
        debug_assert_eq!(n % 2, 0);

        let mut best_pairs = Vec::new();
        let mut best_cost = i64::MAX;
        let mut candidate = pool.to_vec();

        for _ in 0..32 {
            rng.shuffle(&mut candidate);
            let mut cost: i64 = 0;
            let mut cur_pairs = Vec::with_capacity(n / 2);

            for chunk in candidate.as_chunks::<2>().0 {
                let a = chunk[0];
                let b = chunk[1];
                cur_pairs.push((a, b));
                let since = self.rounds_since(a, b, round);
                if (since as usize) < n {
                    cost += (n as i64) - (since as i64);
                }
            }

            if cost < best_cost {
                best_cost = cost;
                best_pairs = cur_pairs;
                if best_cost == 0 {
                    break;
                }
            }
        }

        best_pairs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pair_template_structure() {
        let mut seen = std::collections::HashSet::new();
        for rd in &PAIR_TEMPLATE {
            let mut round_seats = Vec::new();
            for &(a, b) in rd {
                assert_ne!(a, b);
                round_seats.push(a);
                round_seats.push(b);
                let key = (a.min(b), a.max(b));
                assert!(seen.insert(key), "pair template duplicate: {:?}", key);
            }
            round_seats.sort_unstable();
            assert_eq!(round_seats, (0..8).collect::<Vec<_>>());
        }
        assert_eq!(
            seen.len(),
            28,
            "7 rounds of 4 pairs must cover all 28 pairs"
        );
    }

    #[test]
    fn test_r1_to_r7_full_field_pairing() {
        let mut mm = Matchmaker::default();
        mm.init_seats(42);
        let alive: Vec<usize> = (0..8).collect();

        let mut met_counts = HashMap::new();
        for r in 1..=7 {
            let pairs = mm.pair_round(r, &alive, 100 + r as u64).unwrap();
            assert_eq!(pairs.len(), 4);
            for p in pairs {
                assert!(!p.is_mirror);
                let k = (p.p1.min(p.p2), p.p1.max(p.p2));
                *met_counts.entry(k).or_insert(0) += 1;
            }
        }
        assert_eq!(met_counts.len(), 28);
        for count in met_counts.values() {
            assert_eq!(*count, 1);
        }
    }

    #[test]
    fn test_odd_players_generates_exactly_one_mirror_pair() {
        let mut mm = Matchmaker::default();
        mm.init_seats(12345);
        let alive = vec![0, 1, 2, 4, 5, 6, 7];

        for r in 8..=12 {
            let pairs = mm.pair_round(r, &alive, 1000 + r as u64).unwrap();
            assert_eq!(pairs.len(), 4);
            let mirrors: Vec<_> = pairs.iter().filter(|p| p.is_mirror).collect();
            assert_eq!(mirrors.len(), 1, "exactly 1 mirror pair for 7 players");
            let lone = mirrors[0].p1;
            let target = mirrors[0].p2;
            assert!(alive.contains(&lone));
            assert!(alive.contains(&target));
            assert_ne!(lone, target);
        }
    }

    #[test]
    fn test_even_players_generates_zero_mirror_pairs() {
        let mut mm = Matchmaker::default();
        mm.init_seats(999);
        let alive = vec![0, 2, 4, 6];

        let pairs = mm.pair_round(9, &alive, 8888).unwrap();
        assert_eq!(pairs.len(), 2);
        assert!(pairs.iter().all(|p| !p.is_mirror));
    }
}
