use super::{
    active_mechanisms, deck_index, machine_buffs, original_config, ReplayAttackSegment,
    ReplayDecisionEvent, ReplayDetailedEvent, ReplayDetailedStep, ReplayMutationReceipt,
    ReplayQueuedCard, ReplaySummary, ReplayTurnEndHookReceipt,
};
use crate::model::{CardDefinition, PlayerSide};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Element {
    Metal,
    Water,
    Wood,
    Fire,
    Earth,
}

/// The solver's HpDelta projection reads four terminal counters. Keeping this
/// internal surface small avoids building two full observation snapshots.
pub(crate) struct ReplayTerminalEvaluation {
    pub summary: ReplaySummary,
    pub hp: [i64; 2],
    pub physique: [i64; 2],
    pub decision_events: Vec<ReplayDecisionEvent>,
    pub uncaptured_synthetic_seeds: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayEvent {
    pub turn: i64,
    pub kind: ReplayEventKind,
    pub actor: PlayerSide,
    pub slot: Option<usize>,
    pub card_id: Option<i64>,
    pub card_name: Option<String>,
    pub p1: ReplayPlayerSnapshot,
    pub p2: ReplayPlayerSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayUiEvent {
    pub turn: i64,
    pub kind: ReplayEventKind,
    pub actor: PlayerSide,
    pub slot: Option<usize>,
    pub card_id: Option<i64>,
    pub card_name: Option<String>,
    pub p1: ReplayUiPlayerSnapshot,
    pub p2: ReplayUiPlayerSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ReplayEventKind {
    BattleStart,
    TurnStart,
    CardCompleted,
    TurnEnd,
    BattleEnd,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayPlayerSnapshot {
    pub hp: i64,
    pub max_hp: i64,
    pub defense: i64,
    pub anima: i64,
    pub guard: i64,
    pub physique: i64,
    pub sword_intent: i64,
    pub sharpness: i64,
    pub cloud_chain: i64,
    pub cloud_sea: i64,
    pub momentum: i64,
    pub agility: i64,
    pub water_momentum: i64,
    pub activated_metal: i64,
    pub activated_water: i64,
    pub activated_wood: i64,
    pub activated_fire: i64,
    pub activated_earth: i64,
    pub hexagram: i64,
    pub star_power: i64,
    pub attack_bonus: i64,
    pub internal_injury: i64,
    pub weakness: i64,
    pub flaw: i64,
    pub attack_reduction: i64,
    pub entangle: i64,
    pub external_injury: i64,
    pub lost_mind: i64,
    pub action_again_count: i64,
    /// 李㵘锻玄架势：互斥拳/棍标记，与 detail_entries 同口径暴露。
    pub quan_stance: i64,
    pub gun_stance: i64,
    /// 档 1a/1b 缺口：与 detail_entries 同口径，锚定见 build_display_gap_report.py。
    /// 剑系
    pub metal_ring: i64, // KunWuJinHuan(273) 锟铻金环 Neutral
    pub sword_energy: i64,                // JianQi(625) 剑气 Positive
    pub water_month_sword_formation: i64, // ShuiYueJianZhen(202) 水月剑阵 Neutral
    /// 五行
    pub water_formation: i64, // ShuiLingZhen(244) 水灵阵 Neutral
    pub metal_formation: i64,             // JinLingZhen(242) 金灵阵 Neutral
    pub earth_formation: i64,             // TuLingZhen(246) 土灵阵 Neutral
    pub fire_formation: i64,              // HuoLingZhen(245) 火灵阵 Neutral
    pub spring_flow: i64,                 // QuanYong(270) 泉涌 Neutral
    pub water_stealth: i64,               // QianDun(12) 潜遁 Positive
    pub metal_iron_bone: i64,             // TieGu(9) 铁骨 Positive
    pub earth_eight_wastes: i64,          // HeBaHuang(11) 合八荒 Positive
    pub wood_scattered_branches: i64,
    pub zhu_chen_bu: i64,  // ZhuChenBu(779) 土灵•逐尘步 Neutral
    pub xing_yi_lian: i64, // XingYiLian(778) 星弈•连 Neutral
    pub wood_array: i64,   // MuLingZhen(243) 木灵阵 Neutral
    /// 阵法
    pub turtle_formation: i64, // GuiJiaZhen(252) 龟甲阵 Neutral
    pub shatter_formation: i64, // SuiShaZhen(251) 碎杀阵 Neutral
    pub thunder_formation: i64, // YinLeiZhen(250) 引雷阵 Neutral
    pub evil_gu_formation: i64, // XieGuZhen(253) 邪蛊阵 Neutral
    pub spirit_gathering_formation: i64, // JuLinZhen(254) 聚灵阵 Neutral
    pub heaven_cycle_sword_formation: i64, // ZhouTianJianZhen(255) 周天剑阵 Neutral
    pub heaven_force_formation: i64, // TianGangJuLiZhen(257) 天罡聚力阵 Neutral
    pub flower_maze_formation: i64, // WanHuaMiHunZhen(258) 万花迷魂阵 Neutral
    pub immovable_formation: i64, // BuDongJinGangZhen(271) 不动金刚阵 Neutral
    pub eight_gates_formation: i64, // BaMenJinSuoZhen(256) 八门金锁阵 Neutral
    pub six_yao_formation: i64, // LiuYaoShaZhen(204) 六爻煞阵 Neutral
    /// 锻玄
    pub beng_quan_cun_jin: i64, // BengQuanCunJin(290) 崩拳寸劲 Neutral
    pub beng_quan_return_profound: i64, // BengQuanFanXuan(418) 崩拳返玄 Neutral
    pub dream_beng_quan_chain: i64, // MengLianBeng(725) 梦崩拳连崩 Neutral
    /// 琴曲
    pub immortal_binding_tune: i64, // TianYinKunXianQu(215) 天音困仙曲 Neutral
    pub illusory_tune: i64, // HuanYinQu(209) 幻音曲 Neutral
    pub heartbreak_tune: i64, // DuanChangQu(211) 断肠曲 Neutral
    pub wild_dance_tune: i64, // KuangWuQu(212) 狂舞曲 Neutral
    pub rejuvenation_tune: i64, // HuiChunQu(213) 回春曲 Neutral
    pub xiaoyao_tune: i64, // XiaoYaoQu(208) 逍遥曲 Neutral
    pub xiaoyao_guqin: i64, // XiaoYaoGuQin(274) 逍遥古琴 Neutral
    pub chaotic_mind_tune: i64, // WanMoShiXinQu(214) 万魔蚀心曲 Neutral
    /// 卦星
    pub ling_gua_art: i64, // LingGuaShu(358) 灵卦术 Neutral
    pub star_moon_fan: i64, // XingYueYuShan(260) 星月折扇 Neutral
    pub infinite_hexagram_plate: i64, // WuJiGuaPan(266) 无极卦盘 Neutral
    pub all_goes_well: i64, // WanShiRuYi(387) 万事如意 Neutral
    pub ling_yuan_wai_fang: i64, // LingYuanWaiFang(787) 灵元外放 Positive
    /// 状态
    pub recovery: i64, // HuiFu(248) 恢复 Positive
    pub meditation: i64,   // Min(367) 冥 Negative（detail_entries 同口径 label「冥」）
    pub blood_calamity: i64, // XueGuangZhiZai(379) 血光之灾 Neutral
    pub lone_night_wolf: i64, // GuYeLang(234) 孤夜狼 Neutral
    pub leaf_blade_flower: i64, // YeRenHua(278) 叶刃花 Neutral
    /// 仙命
    pub quiet_mindset: i64, // JingQiXinFa(203) 静气心法 Neutral
    pub reflect_mindset: i64, // FanZhenXinFa(217) 反震心法 Neutral
    pub graft_flowers_to_tree: i64, // YiHuaJieMu(216) 移花接木 Neutral
    pub tide: i64,         // HaiChao(247) 海潮 Neutral
    pub dismantle_move: i64, // ChaiZhao(459) 拆招 Neutral
    pub all_things_inauspicious: i64, // ZhuShiBuYi(381) 诸事不宜 Neutral
    pub fate_cycle: i64,   // DongZhuJiXian(390) 命运轮回 Neutral
    pub yellow_bird_behind: i64, // HuangQueZaiHou(264) 黄雀在后 Neutral
    pub exorcism: i64,     // BiXie(13) 辟邪 Positive
    pub ice_snow_lotus: i64, // BingFengXueLian(14) 冰封雪莲 Positive
    pub leaf_shield_flower: i64, // YeDunHua(276) 叶盾花 Neutral
    pub paint_finishing_touch: i64, // HuaLongDianJing(281) 画龙点睛 Neutral
    /// 回合
    pub next_turn_defense: i64, // XiaHuiHeJiaFang(7) 下回合加防 Positive
    pub ignore_defense_attacks: i64, // WuShiFangYu(4) 无视防御 Positive
    pub next_attack_shatter_defense: i64, // XiaCiGongJiSuiFang(383) 下次攻击碎防 Neutral
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayUiPlayerSnapshot {
    #[serde(flatten)]
    pub parity: ReplayPlayerSnapshot,
    pub momentum_limit: i64,
    pub last_element: Option<&'static str>,
    pub card_queue: Vec<usize>,
    pub slots: Vec<ReplayUiCardSlotSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayUiCardSlotSnapshot {
    pub index: usize,
    pub card_id: i64,
    pub base_id: i64,
    pub name: String,
    pub skipped: bool,
    pub had_used: bool,
}

/// Derived telemetry, not battle state: excluded from the 29-field oracle parity
/// snapshot (`ORIGINAL_ORACLE_PROTOCOL_SNAPSHOT_FIELDS`); rules never read it back.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayPreventionState {
    /// Requested HP loss cancelled by a guard stack.
    pub hp_loss_prevented_by_guard: i64,
    /// Incoming damage absorbed by defense before it could become HP loss.
    pub hp_loss_prevented_by_defense: i64,
}

impl ReplayPreventionState {
    /// 两个累计量之差，也就是这一段里新增的吸收量。
    pub fn saturating_sub_state(self, earlier: Self) -> Self {
        Self {
            hp_loss_prevented_by_guard: (self.hp_loss_prevented_by_guard
                - earlier.hp_loss_prevented_by_guard)
                .max(0),
            hp_loss_prevented_by_defense: (self.hp_loss_prevented_by_defense
                - earlier.hp_loss_prevented_by_defense)
                .max(0),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplayPreventionPair {
    pub p1: ReplayPreventionState,
    pub p2: ReplayPreventionState,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ReplayObservationMode {
    #[default]
    None,
    Events,
    Parity,
    Ui,
    Detailed,
}

impl ReplayObservationMode {
    pub(super) fn emits_events(self) -> bool {
        self != Self::None
    }

    pub(super) fn is_parity(self) -> bool {
        matches!(self, Self::Parity | Self::Ui)
    }

    pub(super) fn is_ui(self) -> bool {
        self == Self::Ui
    }

    pub(super) fn is_detailed(self) -> bool {
        self == Self::Detailed
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ReplayObservationRuntime {
    pub(super) prevention: Vec<ReplayPreventionPair>,
    pub(super) mode: ReplayObservationMode,
    pub(super) events: Vec<ReplayEvent>,
    pub(super) ui_events: Vec<ReplayUiEvent>,
    pub(super) detailed_events: Vec<ReplayDetailedEvent>,
    pub(super) detailed_steps: Vec<ReplayDetailedStep>,
    /// Per-hit attack segments sampled inside `attack_by_config`'s loop in
    /// Detailed mode only. Each segment records the target's hp/def before and
    /// after one hit, so the browser can show per-hit damage the way the
    /// original client's `TmpFloatingText` does (百杀 4 段 8 攻 → 4 个独立数字)
    /// instead of a single net diff. Observation-only: sampling never changes
    /// the battle, so `winner / actorTurn / hpDelta` are unaffected.
    pub(super) attack_segments: Vec<ReplayAttackSegment>,
    /// Detailed-only, observation-only receipts for stable OnTurnEnded phases.
    pub(super) turn_end_hooks: Vec<ReplayTurnEndHookReceipt>,
    /// Detailed-only, observation-only mirror of the typed mutation receipts,
    /// stamped with the attribution context active at the mutation site.
    pub(super) mutation_receipts: Vec<ReplayMutationReceipt>,
    /// The event index of the card currently being executed, set before the
    /// card effect body runs and cleared after. Attack segments use this to
    /// join onto the matching MainEffect hook step by event_index rather than
    /// by turn (a turn can have multiple cards via 再动).
    pub(super) current_card_event_index: Option<usize>,
    /// 0-based counter for attack segments within the current card effect.
    /// Reset when the effect body starts; every sampled hit takes the current
    /// value and increments, so a card that attacks several times (循环多段、
    /// 追加攻击、百杀概率段) gets one continuous numbering (第 1 段…第 N 段).
    pub(super) current_attack_segment_index: usize,
    /// Detailed-only：卡牌放回队列之前的行动方出牌队列。原版稳定 checkpoint
    /// （cardExecuteCompletedBeforeAwaitContinuation）在在途卡重新入队之前采样，
    /// CardCompleted 事件的 side state 用它代替放回后的队列。
    pub(super) card_completed_queue: Option<(PlayerSide, Vec<ReplayQueuedCard>)>,
    /// Detailed-only：仅观测模式启用的原生 BuffType 辅助计数，快速路径保持 None。
    pub(super) diagnostic_buffs: Option<Box<[machine_buffs::BuffCounters; 2]>>,
}

/// Semantic result of one atomic HP mutation.
///
/// `requested` is the caller's input, `resolved` is the accepted delta after
/// rule rewrites but before the HP cap, and `applied` is the visible HP
/// change. `ledger` is the signed amount projected into HP-gain/loss ledgers:
/// accepted healing records its resolved amount (including overheal), while
/// HP loss records only the amount actually applied.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct HpMutationReceipt {
    pub(super) requested: i64,
    pub(super) resolved: i64,
    pub(super) applied: i64,
    pub(super) ledger: i64,
    pub(super) prevention: Option<HpMutationPrevention>,
}

impl HpMutationReceipt {
    /// Original ModifyHp's num3, passed to AfterHpModifyEffect and returned
    /// to the caller. ShengJiZhanFang + ShunYing can fill more HP than the
    /// accepted healing delta; that extra fill is only a visible change.
    pub(super) fn effect_delta(self) -> i64 {
        self.applied.min(self.resolved)
    }

    pub(super) fn prevented(requested: i64) -> Self {
        Self {
            requested,
            ..Self::default()
        }
    }

    pub(super) fn prevented_by(requested: i64, prevention: HpMutationPrevention) -> Self {
        Self {
            requested,
            prevention: Some(prevention),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HpMutationPrevention {
    Guard,
}

/// Semantic result of one original ModifyBuffValue(QiShi) call.
///
/// `hook_delta` is the lower-clamped delta observed by ordinary momentum
/// hooks. `visible_delta` is the final panel change after the later
/// upper-limit Set and can therefore differ from `hook_delta`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct MomentumMutationReceipt {
    pub(super) requested_delta: i64,
    pub(super) hook_delta: i64,
    pub(super) visible_delta: i64,
    pub(super) overflow_delta: i64,
    pub(super) before: i64,
    pub(super) after: i64,
}

/// Semantic result of one atomic negative-status mutation (original
/// ModifyBuffValue on a Negative-class buff). `requested` is the signed
/// caller delta, `applied` the signed stacks actually changed after
/// mitigation (206 stance, 辟邪), `before`/`after` the stack counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct NegativeStatusMutationReceipt {
    pub(super) status: i64,
    pub(super) requested: i64,
    pub(super) applied: i64,
    pub(super) before: i64,
    pub(super) after: i64,
}

/// Semantic result of one defense (ModifyDef) mutation. `applied` is the
/// amount this mutation added/removed; `visible_delta` is the final panel
/// change, which can differ when gain-damage or 八荒 earth re-gain runs.
/// Unlike the signed deltas of the other receipt families, `requested` and
/// `applied` are positive magnitudes — the direction lives in
/// `visible_delta`/`before`/`after`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct DefenseMutationReceipt {
    pub(super) requested: i64,
    pub(super) applied: i64,
    pub(super) visible_delta: i64,
    pub(super) before: i64,
    pub(super) after: i64,
}

/// Semantic result of one atomic max-HP (ModifyMaxHp) mutation.
/// `resolved` is the post-modifier delta before the zero clamp, `applied`
/// the accepted max-HP change.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct MaxHpMutationReceipt {
    pub(super) requested: i64,
    pub(super) resolved: i64,
    pub(super) applied: i64,
    pub(super) before: i64,
    pub(super) after: i64,
}

/// Which original revive path produced a `ReviveReceipt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ReviveKind {
    FlameSoulReturn,
    FirePhoenix,
    NineHeavens,
    QiXingJieMing,
}

/// Semantic result of one completed revive body: the vitals the character
/// ends with after the revive's own max-HP/HP replacement or healing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ReviveReceipt {
    pub(super) kind: ReviveKind,
    pub(super) hp_after: i64,
    pub(super) max_hp_after: i64,
}

/// Explicit phase table used to attribute
/// mutations that run outside any card effect invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TraceAttributionBlock {
    BattleStart,
    TurnStart,
    ActionAgain,
    TurnEnd,
}

/// A stable immutable definition shared by selections, transactions and frames.
/// Original definitions borrow the finite catalog; fixture patches stay owned
/// by the battle and never enter a process-global intern table.
#[derive(Debug, Clone)]
pub(super) struct RuntimeCard(RuntimeCardStorage, pub(super) active_mechanisms::ActiveMechanisms);

#[derive(Debug, Clone)]
enum RuntimeCardStorage {
    Original(&'static CardDefinition),
    Patched(std::sync::Arc<CardDefinition>),
}

impl RuntimeCard {
    pub(super) fn mechanisms(&self) -> active_mechanisms::ActiveMechanisms {
        self.1
    }

    pub(super) fn definition(&self) -> &CardDefinition {
        match &self.0 {
            RuntimeCardStorage::Original(card) => card,
            RuntimeCardStorage::Patched(card) => card,
        }
    }
}

impl std::ops::Deref for RuntimeCard {
    type Target = CardDefinition;
    fn deref(&self) -> &Self::Target {
        self.definition()
    }
}

impl From<CardDefinition> for RuntimeCard {
    fn from(card: CardDefinition) -> Self {
        // RuntimeCard exposes only shared references. Every replacement must
        // pass this constructor; clones keep the same immutable definition.
        if let Some(entry) = original_config::catalog_card(card.id) {
            if entry.definition == card {
                return Self(RuntimeCardStorage::Original(&entry.definition), entry.mechanisms());
            }
        }
        let mechanisms = active_mechanisms::card_active_mechanisms(&card);
        Self(RuntimeCardStorage::Patched(std::sync::Arc::new(card)), mechanisms)
    }
}

impl PartialEq for RuntimeCard {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.definition(), other.definition())
            || self.definition() == other.definition()
    }
}
impl Eq for RuntimeCard {}

#[derive(Debug, Clone)]
pub(super) struct ReplayCardSlot {
    pub(super) card: RuntimeCard,
    pub(super) skipped: bool,
    pub(super) used: bool,
}

#[derive(Debug, Clone, Default)]
pub(super) struct ReplayDeckState {
    pub(super) slots: deck_index::ReplaySlots,
    pub(super) queue: Vec<usize>,
    pub(super) active_slot_count: usize,
}

#[derive(Debug, Clone)]
pub(super) struct DrawnCard {
    pub(super) source_slot: usize,
    pub(super) card: RuntimeCard,
    pub(super) fallback_basic_attack: bool,
    #[allow(dead_code)]
    pub(super) skipped_slots: Vec<usize>,
    pub(super) skipped_opening_slots: Vec<usize>,
    /// BattleExecuter.cs:1857-1864：FS398（老鼠偷油/星弈跳牌）的 while 循环
    /// 跳过第 5 格时先按 otherParams[0] 加血。只有该循环自己跳过第 5 格才
    /// 加血——若第 5 格是被更靠前的星弈断等机制跳掉的，FS398 循环根本不会
    /// 触发（原版 while 链按 星弈断→梦EJie→FS398→… 顺序重入）。
    pub(super) fate_398_skipped_fifth_grid: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReplayCardExecution {
    pub(super) occurrence: u64,
    pub(super) side: PlayerSide,
    pub(super) card_id: i64,
    pub(super) percent_roll_ordinal: i64,
    pub(super) random_range_ordinal: i64,
}
