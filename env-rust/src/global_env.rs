//! Global (whole-match) state machine for RL self-play.
//!
//! The battle kernel (`run_replay_fixture`) stays the only battle
//! implementation; this module owns match phases, per-seat state, legal
//! action structure, deterministic RNG streams and the batch step API.
//! Rules whose whole-match effects are not yet migrated with original-game
//! evidence fail closed with `GlobalError::Unmodeled` instead of guessing.

use serde::{Deserialize, Serialize};

use yixian_engine::fixture::BattleFixture;
use yixian_engine::replay::run_replay_fixture;
use yixian_engine::ReplaySummary;

pub const SEAT_COUNT: usize = 8;
pub const NO_SEASON_MECHANISM: i64 = 0;
/// XianMo season (百家之道), whole-match model in `crate::xian_mo`.
pub const XIAN_MO_SEASON_MECHANISM: i64 = 10;

pub fn real_initiative_enabled() -> bool {
    static FLAG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FLAG.get_or_init(|| std::env::var("YIXIAN_REAL_INITIATIVE").ok().as_deref() == Some("1"))
}

/// Use the solver's robust decision mode for planning fixtures only.
pub fn robust_beam_enabled() -> bool {
    static FLAG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FLAG.get_or_init(|| std::env::var("YIXIAN_ROBUST_BEAM").ok().as_deref() == Some("1"))
}

pub fn fitted_pool_weights_enabled() -> bool {
    static FLAG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FLAG.get_or_init(|| std::env::var("YIXIAN_FITTED_POOL_WEIGHTS").ok().as_deref() == Some("1"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GamePhase {
    Lobby,
    CareerSelect,
    DaoyunSelect,
    TalentSelect,
    Arrange,
    Battle,
    RoundSettle,
    MatchEnd,
}

impl GamePhase {
    pub fn next(self) -> Option<Self> {
        Some(match self {
            Self::Lobby => Self::CareerSelect,
            Self::CareerSelect => Self::DaoyunSelect,
            Self::DaoyunSelect => Self::TalentSelect,
            Self::TalentSelect => Self::Arrange,
            Self::Arrange => Self::Battle,
            Self::Battle => Self::RoundSettle,
            Self::RoundSettle => Self::Arrange,
            Self::MatchEnd => return None,
        })
    }
}

/// One seat identity: character is fixed for the whole match, the career
/// (sub-job) is only decided in round 2, so it starts unset in `SeatState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileId {
    pub character_id: i64,
    pub career_id: i64,
}

impl ProfileId {
    fn natural_physique_limit(self, round: u32) -> Option<i64> {
        Some(OPENING_CAP + CAP_PER_ROUND * i64::from(round.saturating_sub(1)))
    }

    pub fn new(character_id: i64, career_id: i64) -> Result<Self, GlobalError> {
        if character_id <= 0 || career_id < 0 {
            return Err(GlobalError::InvalidConfig(format!(
                "invalid profile character={character_id} career={career_id}"
            )));
        }
        Ok(Self {
            character_id,
            career_id,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchConfig {
    pub seed: u64,
    pub season_mechanism: i64,
    /// Explicit roster supplied by the caller. No authoritative full
    /// character x career enumeration is assumed, so the skeleton never
    /// invents one.
    pub roster: Vec<ProfileId>,
    pub max_rounds: u32,
}

impl MatchConfig {
    pub fn validate(&self) -> Result<(), GlobalError> {
        if self.season_mechanism != NO_SEASON_MECHANISM
            && self.season_mechanism != XIAN_MO_SEASON_MECHANISM
        {
            return Err(GlobalError::InvalidConfig(format!(
                "only no-season (0) and xianmo (10) are supported, got {}",
                self.season_mechanism
            )));
        }
        if self.roster.len() != SEAT_COUNT {
            return Err(GlobalError::InvalidConfig(format!(
                "roster must have {SEAT_COUNT} seats, got {}",
                self.roster.len()
            )));
        }
        if self.max_rounds == 0 {
            return Err(GlobalError::InvalidConfig("max_rounds must be >= 1".into()));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum GlobalAction {
    SelectCareer {
        career_id: i64,
    },
    SelectDaoyun {
        choice_index: usize,
    },
    SelectTalent {
        choice_index: usize,
    },
    Refine {
        hand_index: usize,
    },
    RefineProduct {
        hand_index: usize,
    },
    /// Recorded result or player selection for a single refine operation.
    RefineProductWithResult {
        hand_index: usize,
        result: RefineResult,
    },
    Replace {
        hand_index: usize,
    },
    /// One recorded newCard.id for 神秘宝图. No ordinary draw is made.
    ReplaceTreasureMap {
        hand_index: usize,
        reward: i64,
    },
    /// A recorded gift, with explicit stock provenance for 五行璞玉.
    ReplaceWithResult {
        hand_index: usize,
        reward: i64,
        source: ReplaceSource,
    },
    Feed {
        hand_index: usize,
        grid_index: usize,
    },
    /// Fuse two hand indices, including an explicitly enabled relic recipe.
    FuseLinked {
        source: usize,
        target: usize,
    },
    Upgrade {
        hand_index: usize,
        grid_index: usize,
    },
    SelectSwordEffect {
        talent_id: i64,
        choice_index: usize,
    },
    FuseMemory {
        first: usize,
        second: usize,
    },
    PutInBottle {
        hand_index: usize,
        slot: usize,
    },
    TakeOutBottle {
        slot: usize,
    },
    MoveToGrid {
        hand_index: usize,
        grid_index: usize,
    },
    MoveToHand {
        grid_index: usize,
    },
    SwapGrid {
        first: usize,
        second: usize,
    },
    /// XianMo visit offer pick (Arrange only, season 10).
    SelectXianMo {
        choice_index: usize,
    },
    /// XianMo FuMo grid assignment, type-51 (Arrange only, season 10).
    SelectFuMoGrid {
        strategy_id: i64,
        grid: usize,
        /// BattleManager.OnZhuJianShiEffectSelected sends [0, index + 1].
        /// The ordinary grid selector sends only [grid].
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effect: Option<i64>,
    },
    /// XianMo active use / Switch toggle, wire type 50 (Arrange only, season 10).
    UseXianMo {
        strategy_id: i64,
    },
    /// XianMo interactive card-picker resolution (Arrange only, season 10):
    /// index into `PendingXianMoCardPick::choices()`, which may append a
    /// retry (449) or decline (481) after the sampled cards.
    PickXianMoCard {
        choice_index: usize,
    },
    /// XianMo single-slot strategy refresh, wire type 55 (Arrange only, season 10):
    /// replaces `pendings[choice_index]` on the current round's pending offer
    /// using an NPC free refresh charge (`XianMoNpcConfig.refreshCount`).
    RefreshXianMoStrategy {
        choice_index: usize,
    },
    /// XianMo pending-talent offer refresh (TalentSelect, season 10):
    /// resamples talent candidates, consuming one refresh charge
    /// (4042 / 24011 / 25013).
    RefreshTalentOffer,
    /// XianMo pending-daoyun offer refresh (DaoyunSelect, season 10):
    /// resamples daoyun candidates, consuming one refresh charge (4043).
    RefreshDaoyunOffer,
    Ready,
    Pass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionKind {
    SelectSwordEffect,
    FuseMemory,
    PutInBottle,
    TakeOutBottle,
    RefineProduct,
    SelectCareer,
    SelectDaoyun,
    SelectTalent,
    Refine,
    Replace,
    Feed,
    Upgrade,
    SelectXianMo,
    SelectFuMoGrid,
    UseXianMo,
    PickXianMoCard,
    RefreshXianMoStrategy,
    RefreshTalentOffer,
    RefreshDaoyunOffer,
    MoveToGrid,
    MoveToHand,
    SwapGrid,
    Ready,
    Pass,
}

impl GlobalAction {
    pub fn kind(&self) -> ActionKind {
        match self {
            Self::SelectCareer { .. } => ActionKind::SelectCareer,
            Self::SelectDaoyun { .. } => ActionKind::SelectDaoyun,
            Self::SelectTalent { .. } => ActionKind::SelectTalent,
            Self::Refine { .. } => ActionKind::Refine,
            Self::RefineProduct { .. } | Self::RefineProductWithResult { .. } => {
                ActionKind::RefineProduct
            }
            Self::FuseMemory { .. } => ActionKind::FuseMemory,
            Self::PutInBottle { .. } => ActionKind::PutInBottle,
            Self::TakeOutBottle { .. } => ActionKind::TakeOutBottle,
            Self::SelectSwordEffect { .. } => ActionKind::SelectSwordEffect,
            Self::Replace { .. } | Self::ReplaceTreasureMap { .. }
            | Self::ReplaceWithResult { .. } => ActionKind::Replace,
            Self::Feed { .. } | Self::FuseLinked { .. } => ActionKind::Feed,
            Self::Upgrade { .. } => ActionKind::Upgrade,
            Self::MoveToGrid { .. } => ActionKind::MoveToGrid,
            Self::MoveToHand { .. } => ActionKind::MoveToHand,
            Self::SwapGrid { .. } => ActionKind::SwapGrid,
            Self::SelectXianMo { .. } => ActionKind::SelectXianMo,
            Self::SelectFuMoGrid { .. } => ActionKind::SelectFuMoGrid,
            Self::UseXianMo { .. } => ActionKind::UseXianMo,
            Self::PickXianMoCard { .. } => ActionKind::PickXianMoCard,
            Self::RefreshXianMoStrategy { .. } => ActionKind::RefreshXianMoStrategy,
            Self::RefreshTalentOffer => ActionKind::RefreshTalentOffer,
            Self::RefreshDaoyunOffer => ActionKind::RefreshDaoyunOffer,
            Self::Ready => ActionKind::Ready,
            Self::Pass => ActionKind::Pass,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GlobalError {
    #[error("invalid match config: {0}")]
    InvalidConfig(String),
    #[error("action {action:?} is not legal in phase {phase:?}")]
    WrongPhase {
        action: ActionKind,
        phase: GamePhase,
    },
    #[error("illegal action: {0}")]
    IllegalAction(String),
    #[error("rule not yet modeled in Rust global env: {0}")]
    Unmodeled(String),
    #[error("seat index out of range: {0}")]
    SeatOutOfRange(usize),
    #[error("battle error: {0}")]
    Battle(String),
}

pub type GlobalResult<T> = std::result::Result<T, GlobalError>;

/// Deterministic per-stream seed, mirroring the campaign sync_rng idea:
/// one seat spending extra draws never shifts another seat's sequence.
pub fn stream_seed(match_seed: u64, seat: usize, round: u32, purpose: &str) -> u64 {
    let mut x = match_seed ^ (seat as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= (round as u64 + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    for b in purpose.bytes() {
        x ^= b as u64;
        x = x.wrapping_mul(0x100_0000_01B3);
    }
    splitmix64(x)
}

pub fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Battle-end settle plan (pure; see `apply_battle_end_intents`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettlePlan {
    pub exp_pay: i64,
    pub draws: i64,
    realm_draws: i64,
    pub grants: i64,
    pub field_grants_before_repeats: i64,
    pub copies: i64,
    element_draws: i64,
    seal_grants: i64,
    herb_grants: i64,
    /// Each trigger draws from its own pre-settlement grid candidates.
    copy_pools: Vec<(i64, Vec<i64>)>,
}

/// 灵田 growth-grant pool: 1-star ids observed granted (2237 grants,
/// uniform over these 13; 9000007/9000015 appear only via co-occurring
/// draws/copies and stay out).
pub const GROWTH_GRANT_POOL: [i64; 13] = [
    9_000_001, 9_000_002, 9_000_003, 9_000_004, 9_000_005, 9_000_006, 9_000_008, 9_000_009,
    9_000_010, 9_000_011, 9_000_012, 9_000_013, 9_000_014,
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeatState {
    pub profile: ProfileId,
    pub career_id: Option<i64>,
    /// Known private relic selection. No relic is inferred from the hand or season.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relic_type: Option<i64>,
    /// Private 织梦珊瑚 count. A refinement can take it above the usual three.
    #[serde(default, skip_serializing_if = "special_refine::no_coral")]
    pub dream_coral: u32,
    pub round: u32,
    pub level: i64,
    pub exp: i64,
    pub life: i64,
    pub hand: Vec<i64>,
    pub grid: Vec<i64>,
    pub ready: bool,
    pub eliminated: bool,
    pub placement: Option<u8>,
    pub chance: i64,
    pub talents: Vec<i64>,
    pub daoyun_candidates: Vec<i64>,
    pub talent_candidates: Vec<i64>,
    pub selected_daoyun: Vec<i64>,
    pub dao_yun: i64,
    pub daoyun_owed: Vec<i64>,
    pub extra_max_hp: i64,
    pub physique_noheal: i64,
    /// Recorded FateStrategy picks, independent of XianMo and resonances.
    /// No FateStrategy season is sampled by this environment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fate_strategies: Vec<i64>,
    #[serde(default)]
    pub talent_resonance_id: Option<i64>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub resonance_flags: std::collections::BTreeMap<String, i64>,
    /// Optional known results for 16 (new lessons) or 115 (generated high-realm cards).
    /// Leave empty to use the seeded ordinary-card sampler.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resonance_cards: Vec<i64>,
    /// Optional realm-one cards to remove for 115, one entry per copy.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resonance_removals: Vec<i64>,
    #[serde(default)]
    pub physique_cap_wins: i64,
    /// 凡躯(204) 炼化跳过的修为累计，选得炁(208) 时一次性返还。
    pub fanqu_skipped_exp: i64,
    /// Cards already delivered during combat and excluded from the natural draw limit.
    #[serde(default)]
    pub battle_field_grants: usize,
    /// Ordinary field payouts already charged, excluding repeated battle effects.
    #[serde(default)]
    pub battle_field_base_grants: i64,
    /// Original replay seat identity, independent of simulated policy control.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replay_ai: bool,
    pub life_lock_used: bool,
    pub innate_element: Option<String>,
    pub curiosity_triggers: i64,
    /// Resonance 110 only upgrades the first surprise of a round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curiosity_upgrade_round: Option<u32>,
    /// Only a replacement receipt counts, even if the card later leaves the hand.
    #[serde(default)]
    pub received_catnip_by_exchange: bool,
    /// 澄心剑胚选效: (talentId, choice index) recorded at breakthrough.
    pub sword_embryo_choices: Vec<(i64, usize)>,
    /// Personal forging (92, including 7134). External attack belongs to
    /// permanent buff 20088, which also works on seats without talent 92.
    #[serde(default)]
    pub sword_forging_attack: i64,
    /// A real fight is pending the next deal. None for ghosts and skipped fights.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_forging_win: Option<bool>,
    /// 勤学苦练 (29): 炼化计数统计
    pub refine_count: i64,
    /// Private RNG stream position for product upgrades, independent of talent 29.
    #[serde(skip)]
    product_upgrade_calls: u32,
    /// 木灵炼体 (89): 已累积获得的生命上限
    pub wood_body_extra_hp: i64,
    /// 火灵炼体 (126): 已累积获得的生命上限
    #[serde(default)]
    pub fire_body_extra_hp: i64,
    /// 五行凝炼 (84): 是否尚未触发首次五行牌炼化抽牌
    #[serde(default)]
    pub talent_84_ready: bool,
    /// 道韵气息 (46): 下一次道韵选择是否无视境界立刻获得所选卡牌
    #[serde(default)]
    pub daoyun_immediate: bool,
    /// A refinement opens an extra window, independent of the R4/R15 choices.
    #[serde(default)]
    pub daoyun_from_refine: bool,
    /// Completed extra choices in the common selected_daoyun history.
    #[serde(default)]
    pub extra_daoyun_picks: usize,
    /// 血脉威能 (114): 命元伤害累积计数
    pub blood_damage_counter: i64,
    /// Full 114 triggers, independent of the remainder and of 23047.
    #[serde(default)]
    pub blood_damage_draws: i64,
    /// 血脉潜能 (19): 命元损失累积计数
    pub blood_loss_counter: i64,
    /// 磨砺不止 (151). Never share remainders between different thresholds.
    #[serde(default)]
    pub loss_chance_counter: i64,
    /// 五行润养 (133): 命元累积计数
    pub nourish_accumulated_life: i64,
    /// 祁忘忧五行玉瓶 (199): 存放3张牌槽位
    pub bottle_cards: [i64; 3],
    /// 云雾变幻 (18) / 计出万全 (141): 每轮首次换牌免费 / 优先出本境
    pub first_replace_free: bool,
    /// 绛纱守护 (105): 战败受到的命元伤害>=15单次免疫
    pub jiangsha_used: bool,
    /// 化身/生机类保命 (7/65/83/154): 已消耗的 talent_id
    pub survival_used: Vec<i64>,
    /// 灯灵觉醒 (28): 每轮多抽牌计数
    pub extra_draw_per_round: i64,
    /// 悟剑天赋 (189): 随机领悟的3张剑牌（金丹、元婴、化神）
    pub wujian_cards: [i64; 3],
    /// 副职兼修 (188/10188/20188/30188): breakthrough level -> chosen career_id.
    #[serde(default)]
    pub fzjx_careers: std::collections::BTreeMap<i64, i64>,
    /// Pending breakthrough levels awaiting a `SelectCareer` choice for 副职兼修.
    #[serde(default)]
    pub pending_fzjx_levels: Vec<i64>,
    /// 龙瑶金丹仙命 (27): whether the first-time `life <= 20` deck upgrade has fired.
    #[serde(default)]
    pub talent_27_upgraded: bool,
    pub perms: std::collections::HashMap<String, i64>,
    /// XianMo match state (season 10 only; stays default otherwise).
    pub xian_mo: crate::xian_mo::XianMoState,
    /// Last round's opponent grid (for the `5006` picker): the
    /// opposing seat's `grid` at the last battle, recorded by
    /// `run_round_battles`. Skipped when empty so season-0
    /// serialization stays unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last_opponent_grid: Vec<i64>,
}

pub const PHYSIQUE: &str = "10023";
pub const PHYSIQUE_LIMIT: &str = "10024";
const OPENING_CAP: i64 = 6;
const CAP_PER_ROUND: i64 = 5;
const LESS_EXP: &str = "10041";
const LESS_PHYSIQUE: &str = "10042";
const STABLE_BREAKTHROUGH: &str = "10043";
const HAND_CAP_BONUS: &str = "10044";
const LIN_ZHEN_DUN_WU: &str = "10052";

/// An absent limit is distinct from a limit of zero, including in search fixtures.
pub fn battle_physique(end: i64, limit: Option<i64>) -> i64 {
    limit.map_or(end, |cap| end.min(cap.max(0)))
}

impl SeatState {
    pub fn effective_physique(&self) -> i64 {
        self.physique_noheal.max(self.perms.get(PHYSIQUE).copied().unwrap_or(0))
    }

    fn carried_physique(&self, end: i64) -> i64 {
        battle_physique(end, self.has_physique_cap().then(|| self.effective_physique_cap()))
    }

    /// PlayerSelfInfoItem checks the two positive reductions independently,
    /// with LinZhenDunWu on both paths. This does not grant actual resources.
    fn breakthrough_inputs(&self, tables: Option<&crate::xian_mo::XianMoTables>) -> (i64, i64) {
        let physique = self.effective_physique();
        let reduction = |key: &str| self.perms.get(key).copied().unwrap_or(0).max(0);
        let shared = reduction(LIN_ZHEN_DUN_WU);
        // The strategy threshold also supports legacy states without 10041/10042.
        // Only the excess of a recorded permanent over that discount is additive.
        let discount = crate::xian_mo::strategy_breakthrough_discount(tables, &self.xian_mo);
        // Resonance 130 blocks only the physique path, including its discounts.
        let body = if self.talent_resonance_id == Some(130) {
            0
        } else {
            physique + shared + (reduction(LESS_PHYSIQUE) - discount).max(0)
        };
        let insight = i64::from(self.talent_resonance_id == Some(88));
        (self.exp + shared + (reduction(LESS_EXP) - discount).max(0) + insight, body)
    }

    fn spend_physique(&mut self, cost: i64) -> bool {
        let before = self.effective_physique();
        if !(0..=before).contains(&cost) {
            return false;
        }
        self.physique_noheal = before - cost;
        if let Some(current) = self.perms.get_mut(PHYSIQUE) {
            *current = self.physique_noheal;
        }
        true
    }

    pub fn effective_physique_cap(&self) -> i64 {
        self.perms.get(PHYSIQUE_LIMIT).copied().unwrap_or(0) + self.xian_mo.physique_cap_bonus
    }

    fn has_physique_cap(&self) -> bool {
        self.perms.contains_key(PHYSIQUE_LIMIT) || self.xian_mo.physique_cap_bonus > 0
    }

    fn apply_physique_gain(&mut self, cap: i64, physique: i64) {
        if cap > 0 {
            let current = self.perms.entry(PHYSIQUE_LIMIT.into()).or_default();
            *current = (*current + cap).max(0);
        } else if cap < 0 {
            if let Some(current) = self.perms.get_mut(PHYSIQUE_LIMIT) {
                *current = (*current + cap).max(0);
            }
        }
        self.add_clamped_physique(physique);
    }

    pub fn add_clamped_physique(&mut self, delta: i64) -> i64 {
        if delta <= 0 {
            return 0;
        }
        let cur = self.effective_physique();
        let gain = if self.has_physique_cap() {
            delta.min((self.effective_physique_cap() - cur).max(0))
        } else {
            delta
        };
        let physique = cur + gain;
        self.physique_noheal = physique;
        if physique > 0 || self.perms.contains_key(PHYSIQUE) {
            self.perms.insert(PHYSIQUE.to_string(), physique);
        }
        gain
    }

    /// Ordinary talent draws use the active personal pool, even when a
    /// realm or trait filter replaces the normal draw ceiling.
    fn talent_pool(&self, season: i64) -> Option<(i64, Option<i64>)> {
        (season == NO_SEASON_MECHANISM).then_some((self.profile.character_id / 1_000_000, self.career_id))
    }

    /// A zero roster career defers the choice to the policy's selection window.
    pub fn pool_career(&self) -> Option<i64> {
        self.career_id.or_else(|| (self.profile.career_id > 0).then_some(self.profile.career_id))
    }

    fn new(profile: ProfileId) -> Self {
        Self {
            profile,
            career_id: None,
            relic_type: None,
            dream_coral: 0,
            round: 1,
            level: 1,
            exp: 0,
            life: 100,
            hand: Vec::new(),
            grid: vec![0; 3],
            ready: false,
            eliminated: false,
            placement: None,
            chance: 3,
            talents: Vec::new(),
            daoyun_candidates: Vec::new(),
            talent_candidates: Vec::new(),
            selected_daoyun: Vec::new(),
            dao_yun: 0,
            daoyun_owed: Vec::new(),
            extra_max_hp: 0,
            physique_noheal: 0,
            fate_strategies: Vec::new(),
            talent_resonance_id: None,
            resonance_flags: Default::default(),
            resonance_cards: Vec::new(),
            resonance_removals: Vec::new(),
            physique_cap_wins: 0,
            fanqu_skipped_exp: 0,
            battle_field_grants: 0,
            battle_field_base_grants: 0,
            replay_ai: false,
            life_lock_used: false,
            innate_element: None,
            curiosity_triggers: 0,
            curiosity_upgrade_round: None,
            received_catnip_by_exchange: false,
            sword_embryo_choices: Vec::new(),
            sword_forging_attack: 0,
            pending_forging_win: None,
            refine_count: 0,
            product_upgrade_calls: 0,
            wood_body_extra_hp: 0,
            fire_body_extra_hp: 0,
            talent_84_ready: false,
            daoyun_immediate: false,
            daoyun_from_refine: false,
            extra_daoyun_picks: 0,
            blood_damage_counter: 0,
            blood_damage_draws: 0,
            blood_loss_counter: 0,
            loss_chance_counter: 0,
            nourish_accumulated_life: 0,
            bottle_cards: [0; 3],
            first_replace_free: false,
            jiangsha_used: false,
            survival_used: Vec::new(),
            extra_draw_per_round: 0,
            wujian_cards: [0; 3],
            fzjx_careers: std::collections::BTreeMap::new(),
            pending_fzjx_levels: Vec::new(),
            talent_27_upgraded: false,
            perms: std::collections::HashMap::new(),
            xian_mo: crate::xian_mo::XianMoState::default(),
            last_opponent_grid: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicSeat {
    pub seat: usize,
    pub character_id: i64,
    pub career_id: Option<i64>,
    pub level: i64,
    pub life: i64,
    pub grid: Vec<i64>,
    pub hand_count: usize,
    pub eliminated: bool,
    pub placement: Option<u8>,
}

/// Per-seat observation: own private fields plus every seat's public fields,
/// matching the campaign `wire_state` information boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Observation {
    pub seat: usize,
    pub round: u32,
    pub phase: GamePhase,
    pub own_hand: Vec<i64>,
    pub legal_actions: Vec<ActionKind>,
    pub public_seats: Vec<PublicSeat>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepResult {
    pub seat: usize,
    pub phase: GamePhase,
    pub reward: f64,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchState {
    pub config: MatchConfig,
    pub round: u32,
    pub phase: GamePhase,
    pub seats: Vec<SeatState>,
    #[serde(skip)]
    pub cards: Option<std::sync::Arc<crate::cards::CardTable>>,
    #[serde(skip)]
    pub pools: Vec<Option<crate::card_pool::CardPool>>,
    #[serde(skip)]
    pub(crate) pool_templates: Vec<Option<std::sync::Arc<Vec<crate::card_pool::PoolEntry>>>>,
    #[serde(skip)]
    pub levels: std::sync::Arc<Vec<crate::levels::LevelInfo>>,
    #[serde(skip)]
    pub talents: Option<std::sync::Arc<crate::talents::TalentTable>>,
    #[serde(skip)]
    pub mutation_links: std::collections::HashMap<i64, i64>,
    #[serde(skip)]
    pub card_traits: std::sync::Arc<std::collections::HashMap<i64, Vec<String>>>,
    #[serde(skip)]
    pub matchmaker: crate::matchmaking::Matchmaker,
    #[serde(skip)]
    pub offers: Option<std::sync::Arc<crate::offers::TalentPools>>,
    #[serde(skip)]
    pub last_battle_errors: Vec<String>,
    /// Temporary scripted opponent. Set for one round, applied after plans
    /// and before battles, then cleared. Empty means self-play.
    #[serde(skip)]
    pub puppet_overlay: Vec<Option<PuppetSnap>>,
    /// Real seats and their pools set aside while recorded boards fight.
    #[serde(skip)]
    puppet_backups: Vec<(usize, SeatState, Option<crate::card_pool::CardPool>, bool)>,
    /// A recorded post-economy board replaces only this seat in this round.
    #[serde(skip)]
    recorded_board_round: [Option<u32>; SEAT_COUNT],
    /// XianMo configuration (season 10 only; `None` otherwise).
    #[serde(skip)]
    pub xianmo: Option<std::sync::Arc<crate::xian_mo::XianMoTables>>,
    /// Multi-wave round state accumulated between `begin_round_economy` and `finish_round`.
    #[serde(skip)]
    pub pending_round_invalid: usize,
    // Arrange commits a cloned match. Keep witnesses with the count across that commit.
    #[serde(skip)]
    invalid_wave: u32,
    #[serde(skip)]
    invalid_events: Vec<batch::InvalidActionEvent>,
    #[serde(skip)]
    pub pending_round_talent_choices: Vec<TalentChoiceRecord>,
    #[serde(skip)]
    pub pending_round_card_picks: Vec<XianMoCardPickRecord>,
    #[serde(skip)]
    pending_talent_ranks: [Vec<i64>; SEAT_COUNT],
    #[serde(skip)]
    pending_xianmo_card_ranks: [Vec<i64>; SEAT_COUNT],
    #[serde(skip)]
    pending_pick_indices: [std::collections::VecDeque<usize>; SEAT_COUNT],
    #[serde(skip)]
    pub pending_pre_round_seats: Vec<SeatState>,
    // A compact record of successful fighters, independent of optional tracing.
    #[serde(skip)]
    last_fighters: Vec<PublicRoundBoard>,
}

/// One recorded hell-puppet combat state. Life is not copied: the seat's
/// own life persists so it can be eliminated. Cards the battle kernel does
/// not know are dropped.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PuppetSnap {
    /// Same card arrays as the battle fixture. 189 is the learned list (not
    /// the three pending breakthrough awards), 199 preserves empty slots.
    #[serde(default)]
    pub talent_card_params: std::collections::BTreeMap<String, Vec<i64>>,
    #[serde(default)]
    pub xian_mo_temp_arr_datas: std::collections::BTreeMap<String, Vec<i64>>,
    #[serde(default)]
    pub innate_element: Option<String>,
    #[serde(default)]
    pub fzjx_careers: std::collections::BTreeMap<i64, i64>,
    pub level: i64,
    pub exp: i64,
    pub extra_max_hp: i64,
    pub character_id: i64,
    #[serde(default)]
    pub career_id: i64,
    pub talents: Vec<i64>,
    #[serde(default)]
    pub talent_resonance_id: Option<i64>,
    #[serde(default)]
    pub resonance_talent_flags: std::collections::BTreeMap<String, i64>,
    #[serde(default)]
    pub talent_temp_datas: Option<std::collections::BTreeMap<String, i64>>,
    pub grid: Vec<i64>,
    #[serde(default)]
    pub hand: Vec<i64>,
    #[serde(default)]
    pub perms: std::collections::BTreeMap<String, i64>,
    #[serde(default)]
    pub fate_strategies: Vec<i64>,
    #[serde(default)]
    pub xian_mo_strategies: Vec<i64>,
    #[serde(default)]
    pub xian_mo_temp_datas: std::collections::BTreeMap<i64, i64>,
}

impl PartialEq for MatchState {
    fn eq(&self, other: &Self) -> bool {
        self.config == other.config
            && self.round == other.round
            && self.phase == other.phase
            && self.seats == other.seats
    }
}
impl Eq for MatchState {}

impl MatchState {
    /// No target means the menu is closed, including at max level.
    pub fn breakthrough_shortfall(&self, s: &SeatState, round: u32) -> Option<i64> {
        if s.perms.get(STABLE_BREAKTHROUGH).copied().unwrap_or(0) > 0
            && crate::xian_mo::stable_breakthrough_open(s.level, round)
        {
            return Some(0);
        }
        let (exp, physique) = s.breakthrough_inputs(self.xianmo.as_deref());
        crate::xian_mo::breakthrough_shortfall(
            self.xianmo.as_deref(), &s.xian_mo, s.level, exp, &self.levels, round, physique,
        )
    }

    pub fn new(config: MatchConfig) -> GlobalResult<Self> {
        config.validate()?;
        let seats = config.roster.iter().map(|p| SeatState::new(*p)).collect();
        let mut matchmaker = crate::matchmaking::Matchmaker::default();
        matchmaker.init_seats(config.seed);
        Ok(Self {
            config,
            round: 1,
            phase: GamePhase::Lobby,
            seats,
            cards: None,
            pools: Vec::new(),
            pool_templates: Vec::new(),
            levels: Default::default(),
            talents: None,
            mutation_links: Default::default(),
            card_traits: Default::default(),
            matchmaker,
            offers: None,
            last_battle_errors: Vec::new(),
            puppet_overlay: Vec::new(),
            puppet_backups: Vec::new(),
            recorded_board_round: [None; SEAT_COUNT],
            xianmo: None,
            pending_round_invalid: 0,
            invalid_wave: 1,
            invalid_events: Vec::new(),
            pending_round_talent_choices: Vec::new(),
            pending_round_card_picks: Vec::new(),
            pending_talent_ranks: Default::default(),
            pending_xianmo_card_ranks: Default::default(),
            pending_pick_indices: Default::default(),
            pending_pre_round_seats: Vec::new(),
            last_fighters: Vec::new(),
        })
    }

    pub fn seat(&self, seat: usize) -> GlobalResult<&SeatState> {
        self.seats
            .get(seat)
            .ok_or(GlobalError::SeatOutOfRange(seat))
    }

    /// Structural legality only: which action kinds the phase allows.
    /// Numeric/economy preconditions are checked again in `step`, and
    /// unmigrated effects fail closed there.
    pub fn legal_actions(&self, seat: usize) -> GlobalResult<Vec<ActionKind>> {
        let s = self.seat(seat)?;
        if s.eliminated || self.phase == GamePhase::MatchEnd {
            return Ok(Vec::new());
        }
        Ok(match self.phase {
            GamePhase::Lobby => vec![ActionKind::Ready, ActionKind::Pass],
            GamePhase::CareerSelect => {
                if s.career_id.is_none() {
                    vec![ActionKind::SelectCareer]
                } else {
                    vec![ActionKind::Pass]
                }
            }
            GamePhase::DaoyunSelect => {
                let mut kinds = vec![ActionKind::SelectDaoyun, ActionKind::Pass];
                if self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM
                    && !s.daoyun_candidates.is_empty() && s.daoyun_refreshes() > 0
                {
                    kinds.insert(1, ActionKind::RefreshDaoyunOffer);
                }
                kinds
            }
            GamePhase::TalentSelect => {
                let mut kinds = vec![ActionKind::SelectTalent, ActionKind::Pass];
                if self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM
                    && !s.talent_candidates.is_empty()
                    && s.xian_mo.refresh_talent_remaining > 0
                {
                    kinds.insert(1, ActionKind::RefreshTalentOffer);
                }
                kinds
            }
            GamePhase::Arrange => {
                let mut kinds = vec![
                    ActionKind::SelectSwordEffect,
                    ActionKind::FuseMemory,
                    ActionKind::PutInBottle,
                    ActionKind::TakeOutBottle,
                    ActionKind::Refine,
                    ActionKind::RefineProduct,
                    ActionKind::Replace,
                    ActionKind::Feed,
                    ActionKind::Upgrade,
                    ActionKind::MoveToGrid,
                    ActionKind::MoveToHand,
                    ActionKind::SwapGrid,
                    ActionKind::Ready,
                    ActionKind::Pass,
                ];
                if self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM {
                    kinds.push(ActionKind::SelectXianMo);
                    kinds.push(ActionKind::SelectFuMoGrid);
                    kinds.push(ActionKind::UseXianMo);
                    if s.xian_mo.remaining_refresh_count > 0
                        && s.xian_mo.pending_round(self.round).is_some()
                    {
                        kinds.push(ActionKind::RefreshXianMoStrategy);
                    }
                }
                if self.config.season_mechanism == XIAN_MO_SEASON_MECHANISM
                    || s.xian_mo.pending_card_pick.as_ref().is_some_and(|p| p.strategy_id == 136)
                {
                    kinds.push(ActionKind::PickXianMoCard);
                }
                if s.career_id.is_none() || !s.pending_fzjx_levels.is_empty() {
                    kinds.push(ActionKind::SelectCareer);
                }
                kinds
            }
            GamePhase::Battle | GamePhase::RoundSettle => vec![ActionKind::Pass],
            GamePhase::MatchEnd => Vec::new(),
        })
    }

    pub fn observation(&self, seat: usize) -> GlobalResult<Observation> {
        let s = self.seat(seat)?;
        Ok(Observation {
            seat,
            round: self.round,
            phase: self.phase,
            own_hand: s.hand.clone(),
            legal_actions: self.legal_actions(seat)?,
            public_seats: self
                .seats
                .iter()
                .enumerate()
                .map(|(i, x)| PublicSeat {
                    seat: i,
                    character_id: x.profile.character_id,
                    career_id: x.career_id,
                    level: x.level,
                    life: x.life,
                    grid: x.grid.clone(),
                    hand_count: x.hand.len(),
                    eliminated: x.eliminated,
                    placement: x.placement,
                })
                .collect(),
        })
    }

    pub fn step(&mut self, seat: usize, action: GlobalAction) -> GlobalResult<StepResult> {
        self.require_phase(&action)?;
        if self.seat(seat)?.eliminated {
            return Err(GlobalError::IllegalAction(format!(
                "seat {seat} is eliminated"
            )));
        }
        // Normally attach, career selection and breakthroughs keep the pool in sync.
        // Only a manually supplied state needs a provisional unlock.
        if let Some(Some(pool)) = self.pools.get_mut(seat) {
            let s = &self.seats[seat];
            let sect = s.profile.character_id / 1_000_000;
            if pool.needs_unlock(sect, s.career_id, s.level) {
                let saved = pool.clone();
                pool.unlock(sect, s.career_id, s.level);
                return self
                    .apply_action(seat, action)
                    .inspect_err(|_| self.pools[seat] = Some(saved));
            }
        }
        self.apply_action(seat, action)
    }

    fn require_phase(&self, action: &GlobalAction) -> GlobalResult<()> {
        let ok = match (self.phase, action.kind()) {
            (GamePhase::MatchEnd, _) => false,
            (GamePhase::CareerSelect, ActionKind::SelectCareer) => true,
            (GamePhase::DaoyunSelect, ActionKind::SelectDaoyun) => true,
            (GamePhase::TalentSelect, ActionKind::SelectTalent) => true,
            (
                GamePhase::DaoyunSelect,
                ActionKind::RefreshDaoyunOffer,
            ) => true,
            (
                GamePhase::TalentSelect,
                ActionKind::RefreshTalentOffer,
            ) => true,
            (
                GamePhase::Arrange,
                ActionKind::SelectSwordEffect
                | ActionKind::FuseMemory
                | ActionKind::PutInBottle
                | ActionKind::TakeOutBottle
                | ActionKind::Refine
                | ActionKind::RefineProduct
                | ActionKind::Replace
                | ActionKind::Feed
                | ActionKind::Upgrade
                | ActionKind::MoveToGrid
                | ActionKind::MoveToHand
                | ActionKind::SwapGrid
                | ActionKind::SelectXianMo
                | ActionKind::SelectFuMoGrid
                | ActionKind::UseXianMo
                | ActionKind::PickXianMoCard
                | ActionKind::RefreshXianMoStrategy
                | ActionKind::SelectCareer,
            ) => true,
            (GamePhase::Lobby | GamePhase::Arrange, ActionKind::Ready) => true,
            (_, ActionKind::Pass) => true,
            _ => false,
        };
        if ok {
            Ok(())
        } else {
            Err(GlobalError::WrongPhase {
                action: action.kind(),
                phase: self.phase,
            })
        }
    }

    /// Whether a seat holds a XianMo strategy of `category` (false without
    /// season-10 tables or holdings; season 0 always false).
    fn held_xianmo_has(&self, seat: usize, category: &str) -> bool {
        let (Some(tables), Some(s)) = (self.xianmo.as_ref(), self.seats.get(seat)) else {
            return false;
        };
        s.xian_mo.held().iter().any(|id| {
            tables
                .strategy(*id)
                .map(|r| r.category == category)
                .unwrap_or(false)
        })
    }

    fn upgrades_dream_cards(&self, seat: usize) -> bool {
        let (Some(tables), Some(s)) = (self.xianmo.as_ref(), self.seats.get(seat)) else {
            return false;
        };
        crate::xian_mo::upgrades_dream_cards(tables, &s.xian_mo)
    }

    /// 30021 credits odd rounds on deal. Even rounds only pay after preparation.
    fn record_30021_battle_entry(&mut self) {
        if !self.round.is_multiple_of(2) {
            return;
        }
        let cost = self.xianmo.as_ref().and_then(|t| t.strategy(30021))
            .and_then(|row| row.other_params.get(1)).copied().unwrap_or(1);
        for s in &mut self.seats {
            if !s.eliminated && s.xian_mo.chance30021_round != self.round
                && s.xian_mo.strategies.iter().any(|p| p.selected == 30021)
            {
                s.chance = (s.chance - cost).max(0);
                s.xian_mo.chance30021_round = self.round;
            }
        }
    }

    /// 23086 record at battle start: seats holding 23086 whose grid
    /// contains at least one LianQi (realm 1) card gain +1 chance.
    /// Guarded per round (`bonus23086_round`) so the advance-phase and
    /// battle-run records never double-grant. Needs the card table to
    /// read realms (Unmodeled without it when held).
    fn record_23086_battle_entry(&mut self) -> GlobalResult<()> {
        for seat in 0..SEAT_COUNT {
            if self.seats[seat].eliminated {
                continue;
            }
            if !self.seats[seat].xian_mo.held().contains(&23086) {
                continue;
            }
            if self.seats[seat].xian_mo.bonus23086_round == self.round {
                continue;
            }
            let Some(table) = &self.cards else {
                return Err(GlobalError::Unmodeled(
                    "xianmo 23086 needs an attached card table".into(),
                ));
            };
            let has_lianqi = self.seats[seat]
                .grid
                .iter()
                .any(|&c| c != 0 && table.realm(c) == 1);
            if has_lianqi {
                self.seats[seat].chance += 1;
            }
            self.seats[seat].xian_mo.bonus23086_round = self.round;
        }
        Ok(())
    }

    /// 2014 换牌之道 record at battle start: seats holding 2014 that
    /// enter with `chance == 0` owe +1 chance at the next round start
    /// (granted in `xianmo_round_start`).
    fn record_2014_battle_entry(&mut self) {
        for seat in &mut self.seats {
            if seat.eliminated {
                continue;
            }
            if seat.xian_mo.held().contains(&2014) && seat.chance == 0 {
                seat.xian_mo.chance_zero_at_battle = true;
            }
        }
    }

    fn step_select_xian_mo(&mut self, seat: usize, choice_index: usize) -> GlobalResult<()> {
        if self.config.season_mechanism != XIAN_MO_SEASON_MECHANISM {
            return Err(GlobalError::IllegalAction(
                "xianmo actions need season 10".into(),
            ));
        }
        let Some(tables) = self.xianmo.clone() else {
            return Err(GlobalError::Unmodeled(
                "xianmo select needs attached xianmo tables".into(),
            ));
        };
        let round = self.round;
        let character = self.seat(seat)?.profile.character_id;
        let level = self.seat(seat)?.level;
        let career = self.seat(seat)?.career_id;
        if let Some(&picked_candidate) = self
            .seats[seat]
            .xian_mo
            .pending_round(round)
            .and_then(|e| e.pendings.get(choice_index))
        {
            self.validate_strategy_selection(seat, picked_candidate, &tables)?;
        }
        let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
        let cards = self.cards.as_deref();
        let s = &mut self.seats[seat];
        let before = s.life;
        if s.xian_mo.pending_round(round).and_then(|e| e.pendings.get(choice_index)) == Some(&34001) {
            let mut rng = crate::offers::OfferRng::new(stream_seed(self.config.seed, seat, round, "xianmo34001"));
            crate::xian_mo::transform_34001(
                &tables, &mut s.xian_mo, character, cards, &mut s.hand, &mut s.grid, &mut rng,
            )?;
        }
        let outcome = crate::xian_mo::apply_select(
            &tables,
            &mut s.xian_mo,
            round,
            choice_index,
            pool,
            cards,
            &mut s.hand,
            &s.grid,
            &mut s.chance,
            &mut s.life,
            &mut s.extra_max_hp,
            &mut s.exp,
            level,
            career,
        )?;
        self.trigger_life_loss_since(seat, before);
        let picked_id = match &outcome {
            crate::xian_mo::XianMoSelectOutcome::Strategy { id } => *id,
            _ => 0,
        };
        if matches!(picked_id, 4043 | 4045) {
            self.seats[seat].sync_daoyun_charges();
        }
        if picked_id == 2015 {
            // CardPanel.Get_MAX_CONSUMED_CONTINUOUS_CARD_COUNT reads this
            // permanent bonus. Publish the same allowance as native arrange.
            let extra = self.limited_deck_cap(seat) - 2;
            self.seats[seat].perms.insert("10049".to_string(), extra as i64);
        }
        if tables.strategy(picked_id).is_some_and(|row| {
            matches!(row.category.as_str(), "MingTuGongMing" | "FateStrategyMing")
        }) {
            // A breakthrough window may already be visible before strategy
            // selection. Expose the guarantee before the caller picks an index.
            self.apply_mandatory_talents(seat);
        }
        self.apply_strategy_selection(seat, picked_id, &tables)?;
        if picked_id == 7102 {
            if let Some(&gain) = tables.strategy(7102).and_then(|r| r.other_params.first()) {
                self.seats[seat].apply_physique_gain(gain, gain);
            }
        }
        if picked_id == 7012 {
            let gain = tables
                .strategy(7012)
                .and_then(|r| r.other_params.first().copied())
                .unwrap_or(4);
            *self.seats[seat].perms.entry("20088".into()).or_default() += gain;
        }
        if picked_id == 11004 {
            let per = tables
                .strategy(11004)
                .and_then(|r| r.other_params.get(1).copied())
                .unwrap_or(5);
            let gain = round as i64 * per;
            self.seats[seat].add_clamped_physique(gain);
        }
        if matches!(picked_id, 30006 | 38001) {
            let mut rng =
                crate::offers::OfferRng::new(stream_seed(self.config.seed, seat, round, "xianmoSelect27200831"));
            let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
            let cards = self.cards.as_deref();
            let s = &mut self.seats[seat];
            crate::xian_mo::apply_select_sampling_27200831(
                &tables,
                &mut s.xian_mo,
                picked_id,
                character,
                pool,
                cards,
                &mut rng,
            )?;
            s.xian_mo.grant_learned_cards(picked_id, s.level, cards, &mut s.exp, &mut s.hand);
        }
        if picked_id == 30027 {
            let level = self.seats[seat].level;
            let mut rng = crate::offers::OfferRng::new(stream_seed(
                self.config.seed, seat, round, "xianmo30027sel",
            ));
            let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
            let s = &mut self.seats[seat];
            crate::xian_mo::open_30027_pick(
                &tables,
                &mut s.xian_mo,
                character,
                level,
                pool,
                &mut s.exp,
                &mut rng,
            );
        }
        if matches!(
            outcome,
            crate::xian_mo::XianMoSelectOutcome::SuanNiSkip { .. }
        ) {
            let mut rng =
                crate::offers::OfferRng::new(stream_seed(self.config.seed, seat, round, "suanNi"));
            let s = &mut self.seats[seat];
            crate::xian_mo::replace_with_suan_ni_offer(
                &tables,
                &mut s.xian_mo,
                round,
                character,
                level,
                &mut rng,
            )?;
        }
        Ok(())
    }

    fn step_select_fumo_grid(
        &mut self,
        seat: usize,
        strategy_id: i64,
        grid: usize,
        effect: Option<i64>,
    ) -> GlobalResult<()> {
        if self.config.season_mechanism != XIAN_MO_SEASON_MECHANISM {
            return Err(GlobalError::IllegalAction(
                "xianmo actions need season 10".into(),
            ));
        }
        let Some(tables) = self.xianmo.clone() else {
            return Err(GlobalError::Unmodeled(
                "xianmo fumo needs attached xianmo tables".into(),
            ));
        };
        let cap = self.seat(seat)?.grid.len();
        let s = &mut self.seats[seat];
        if let Some(choice) = effect {
            if strategy_id != 30005 || grid != 0 || !(1..=6).contains(&choice)
                || !s.xian_mo.needs_fumo_effect(self.round)
            {
                return Err(GlobalError::IllegalAction("invalid 30005 effect selection".into()));
            }
            // The effect command's grid=0 is a placeholder, not a move.
            s.xian_mo.temp_arr_datas.insert(strategy_id, vec![choice]);
            return Ok(());
        }
        crate::xian_mo::apply_fumo_grid(&tables, &mut s.xian_mo, strategy_id, grid, cap)
    }

    fn step_use_xian_mo(&mut self, seat: usize, strategy_id: i64) -> GlobalResult<()> {
        if self.config.season_mechanism != XIAN_MO_SEASON_MECHANISM {
            return Err(GlobalError::IllegalAction(
                "xianmo actions need season 10".into(),
            ));
        }
        let Some(tables) = self.xianmo.clone() else {
            return Err(GlobalError::Unmodeled(
                "xianmo use needs attached xianmo tables".into(),
            ));
        };
        let round = self.round;
        let career = self.seat(seat)?.career_id;
        let level = self.seat(seat)?.level;
        let sect = self.seat(seat)?.profile.character_id / 1_000_000;
        let mut rng = crate::offers::OfferRng::new(stream_seed(
            self.config.seed,
            seat,
            round,
            "useXianMo",
        ));
        if strategy_id == 16014 {
            if !self.seats[seat].xian_mo.held().contains(&16014) {
                return Err(GlobalError::IllegalAction(
                    "xianmo 16014 is not held".into(),
                ));
            }
            let limit = tables
                .strategy(16014)
                .and_then(|r| r.count_param)
                .unwrap_or(2);
            let used = self.seats[seat].xian_mo.counters.get(&16014).copied().unwrap_or(0);
            if used >= limit {
                return Err(GlobalError::IllegalAction(format!(
                    "xianmo 16014 uses exhausted ({used} >= {limit})"
                )));
            }
            let Some(table) = &self.cards else {
                return Err(GlobalError::Unmodeled(
                    "xianmo 16014 mutation needs an attached card table".into(),
                ));
            };
            let slots: Vec<_> = self.seats[seat]
                .hand
                .iter()
                .enumerate()
                .filter_map(|(i, &c)| table.growth_mutation(c, &self.mutation_links).map(|out| (i, out)))
                .collect();
            if slots.is_empty() {
                return Err(GlobalError::IllegalAction(
                    "xianmo 16014 needs a mutable LingZhi card in hand".into(),
                ));
            }
            let (pick, mutated) = slots[rng.below(slots.len())];
            self.seats[seat].hand[pick] = mutated;
            let used = self.seats[seat].xian_mo.counters.get(&16014).copied().unwrap_or(0);
            self.seats[seat]
                .xian_mo
                .counters
                .insert(16014, used + 1);
            return Ok(());
        }
        if strategy_id == 10002 {
            return self.step_scroll_talent_repick(seat);
        }
        if strategy_id == 16001 {
            return self.step_career_reselect(seat);
        }
        if strategy_id == 2013 {
            return self.step_2013_physique_use(seat);
        }
        if self.seats[seat].xian_mo.pending_card_pick.is_some() {
            return Err(GlobalError::IllegalAction(
                "xianmo card pick is still pending; resolve it before using another strategy".into(),
            ));
        }
        if strategy_id == 36004 {
            let row = tables.strategy(strategy_id).ok_or_else(|| {
                GlobalError::Unmodeled("xianmo 36004 needs strategy data".into())
            })?;
            let s = &mut self.seats[seat];
            if !s.xian_mo.held().contains(&strategy_id)
                || s.xian_mo.counters.get(&strategy_id).copied().unwrap_or(0) != 0
                || level <= 1 || round < row.effect_round.unwrap_or(14)
            {
                return Err(GlobalError::IllegalAction(
                    "xianmo 36004 needs an unused charge, ZhuJi or above and the unlock round".into(),
                ));
            }
            // The opening talent precedes the one selection per realm.
            s.talents.truncate(s.talents.len().saturating_sub((level - 1) as usize));
            if let Some(t) = self.talents.as_deref() {
                if !t.held_has_talent_id(&s.talents, 28) {
                    s.extra_draw_per_round = 0;
                }
                if !t.held_has_talent_id(&s.talents, 84) {
                    s.talent_84_ready = false;
                }
                if !t.held_has_talent_id(&s.talents, 188) {
                    s.pending_fzjx_levels.clear();
                }
            }
            s.talent_candidates.clear();
            s.sword_embryo_choices.clear();
            s.xian_mo.sword_repick_armed = false;
            s.xian_mo.scroll_repick_pending = false;
            s.xian_mo.retrain_through_36004 = level;
            s.xian_mo.counters.insert(strategy_id, 1);
            s.level = 1;
            self.ensure_windows_for(std::iter::once(seat));
            return Ok(());
        }
        if crate::xian_mo::is_picker_id(strategy_id) {
            let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
            let cards = self.cards.as_deref();
            let grid: Vec<i64> = self.seats[seat].last_opponent_grid.clone();
            let s = &mut self.seats[seat];
            let before = s.life;
            crate::xian_mo::apply_picker_use_guarded(
                &tables,
                &mut s.xian_mo,
                round,
                strategy_id,
                &mut s.life,
                &mut s.hand,
                &mut s.exp,
                &mut s.grid,
                pool,
                cards,
                career,
                level,
                sect,
                &mut rng,
                &grid,
            )?;
            self.trigger_life_loss_since(seat, before);
            return Ok(());
        }
        let pool = self.pools.get_mut(seat).and_then(|p| p.as_mut());
        let cards = self.cards.as_deref();
        let s = &mut self.seats[seat];
        let before = s.life;
        crate::xian_mo::apply_use(
            &tables,
            &mut s.xian_mo,
            round,
            strategy_id,
            &mut s.chance,
            &mut s.life,
            &mut s.extra_max_hp,
            &mut s.hand,
            &mut s.exp,
            &mut s.grid,
            pool,
            cards,
            career,
            level,
            sect,
            &mut rng,
        )?;
        self.trigger_life_loss_since(seat, before);
        if strategy_id == 7106 {
            let due = round + 1;
            for (other, s) in self.seats.iter_mut().enumerate() {
                if other != seat && !s.eliminated {
                    s.xian_mo.pending_grants.push((1, due));
                }
            }
        }
        Ok(())
    }

    pub fn all_ready(&self) -> bool {
        self.seats.iter().filter(|s| !s.eliminated).all(|s| s.ready)
    }

    /// Build a battle fixture for two seats from their current global
    /// state (grid = deployed deck). Card definitions come from the battle
    /// crate's original registry; unknown cards fail closed.
    pub fn placements(&self) -> Vec<Option<u8>> {
        self.seats.iter().map(|s| s.placement).collect()
    }
}

mod breakthrough;
mod step;
mod special_refine;
mod exchange_result;
pub use exchange_result::ReplaceSource;
pub use special_refine::RefineResult;
mod battle;
pub use battle::set_no_season_initiative;
mod deploy;
mod batch;
mod fork;
mod setup;
mod phases;
mod resonances;
mod role_resonances;
mod strategy_rewards;
mod xianmo_hooks;
mod curiosity;

pub use batch::{
    BatchEnv, BattleReport, PublicRoundBoard, RoundBattleCapture, RoundReport, SeatPlan,
    TalentChoiceRecord, XianMoCardPickRecord,
};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod protocol;
