// Ordered turn/card-play lifecycle phase tables (execution lives in flow.rs).
//
// The tables are `pub(in crate::replay)`-visible to `flow` and re-exported there; the
// enum+const-slice pattern mirrors `ORIGINAL_AFTER_HP_MODIFY_PHASES` in
// player.rs. Each entry carries the original (IL/method) anchor comment.

/// BattleCharacter.OnTurnStarted turn-start sequence, in current-build source
/// order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::replay) enum TurnStartPhase {
    ResetActionAgain,
    ClearTurnHpGainedLedgers,
    MarkSpiritTurtleFootwork,
    MirageRonghuiTurnStart,
    DreamMirageDurationTicks,
    ResetTurnStartFlags,
    BuffDurationTicks,
    ResetFateTurnFlags,
    VermilionBirdTearGuard,
    DefenseDecay,
    TideWaterMomentum,
    InfiniteHexagramPlate,
    SpiritDrain,
    SecretSwordMindset,
    TurnStartTuneEffects,
    WoodSpiritAllGrowth,
    MysticHeartRecovery,
    TurnStartChanceHooks,
    NextTurnDefense,
    SpiritGatheringAnima,
    SpiritGatheringFormation,
    RonghuiTurnStart,
    TurnStartHealing,
    DreamGreatReturnPill,
    InternalInjuryTick,
    PostInjuryFormations,
    DreamMirageTurnStartLate,
}

pub(in crate::replay) const TURN_START_PHASES: [TurnStartPhase; 27] = [
    TurnStartPhase::ResetActionAgain,
    TurnStartPhase::ClearTurnHpGainedLedgers,
    // BattleCharacter.OnTurnStarted marks the opponent's 灵玄迷踪步 before
    // any later turn-start hook can make that opponent lose HP.
    TurnStartPhase::MarkSpiritTurtleFootwork,
    TurnStartPhase::MirageRonghuiTurnStart,
    TurnStartPhase::DreamMirageDurationTicks,
    TurnStartPhase::ResetTurnStartFlags,
    TurnStartPhase::BuffDurationTicks,
    TurnStartPhase::ResetFateTurnFlags,
    TurnStartPhase::VermilionBirdTearGuard,
    TurnStartPhase::DefenseDecay,
    TurnStartPhase::TideWaterMomentum,
    TurnStartPhase::SecretSwordMindset,
    TurnStartPhase::TurnStartTuneEffects,
    TurnStartPhase::WoodSpiritAllGrowth,
    TurnStartPhase::MysticHeartRecovery,
    TurnStartPhase::TurnStartChanceHooks,
    TurnStartPhase::NextTurnDefense,
    TurnStartPhase::SpiritGatheringAnima,
    TurnStartPhase::SpiritGatheringFormation,
    // Card_208 OnTurnStarted IL_0f04 follows defense decay and the two
    // spirit-gathering hooks (IL_0d84/IL_0e56), preserving new overflow defense.
    TurnStartPhase::RonghuiTurnStart,
    TurnStartPhase::TurnStartHealing,
    TurnStartPhase::DreamGreatReturnPill,
    // OnTurnStarted IL_1655 follows recovery IL_139a and 梦•大还丹 IL_14f3.
    TurnStartPhase::InfiniteHexagramPlate,
    // 梦•水灵波澜临时加倍（BattleCharacter.cs OnTurnStarted :4493-4504，内嵌的
    // ModifyAnima 连带静气心法治疗 :9729-9731）先于内伤 tick（:4273-4290 取值，
    // :4545-4558 循环结算）：治疗先落（可能触顶），再吃内伤。
    // oracle 锚点：pa_1bbf4b84 cp[22]（t24：+15 灵气 → 静气心法回 60
    // 触顶 124，再 -30 内伤到 94；旧顺序先 -30 再回满 124）。
    TurnStartPhase::DreamMirageTurnStartLate,
    // OnTurnStarted IL_0d84/IL_0e56/IL_0f04/IL_1448 all precede this
    // internal-injury tick at IL_1a4c.
    TurnStartPhase::InternalInjuryTick,
    TurnStartPhase::PostInjuryFormations,
    TurnStartPhase::SpiritDrain,
];

/// BattleCharacter.OnTurnEnded turn-end sequence, in current-build source
/// order. The hook-bearing variants map 1:1 onto `ReplayTurnEndHookReceipt`
/// keys; hook_trace.rs pins that receipt order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::replay) enum TurnEndPhase {
    Talent66Defense,
    FateStrategy84SwordIntent,
    Ronghui,
    MirageRonghui,
    Formations,
    ThunderTune,
    FlowerMaze,
    DreamBeforeWater,
    WaterMomentum,
    TemporaryResources,
    HardBranchBamboo,
    SanWeiHuan,
    PoisonImmunity,
    ResetSpiritTurtleFootwork,
    PendingHexagram,
    ResetHundredBeastSpiritSwordMarker,
    ClearDreamThunderRoundLimit,
    ResetActionAgain,
    StatusDecay,
    FengMoPhysique,
    LedgerReset,
}

pub(in crate::replay) const TURN_END_PHASES: [TurnEndPhase; 21] = [
    TurnEndPhase::Talent66Defense,
    TurnEndPhase::FateStrategy84SwordIntent,
    TurnEndPhase::Ronghui,
    TurnEndPhase::MirageRonghui,
    TurnEndPhase::Formations,
    // QinTianPiLiQu (IL_1742) follows BuDongJinGangZhen and precedes
    // WanHuaMiHunZhen (IL_18b5), whose HP drain can grant the target defense.
    TurnEndPhase::ThunderTune,
    TurnEndPhase::FlowerMaze,
    // HuiChunQu (IL_0b61) updates the turn healing ledger before MengKuangEr
    // (IL_18c6) tests it; both still precede ordinary water damage (IL_1cd0).
    TurnEndPhase::DreamBeforeWater,
    TurnEndPhase::WaterMomentum,
    TurnEndPhase::TemporaryResources,
    TurnEndPhase::HardBranchBamboo,
    TurnEndPhase::SanWeiHuan,
    TurnEndPhase::PoisonImmunity,
    TurnEndPhase::PendingHexagram,
    TurnEndPhase::ResetHundredBeastSpiritSwordMarker,
    TurnEndPhase::ClearDreamThunderRoundLimit,
    TurnEndPhase::ResetActionAgain,
    TurnEndPhase::StatusDecay,
    TurnEndPhase::FengMoPhysique,
    // OnTurnEnded:6350-6401 decays negative statuses before clearing 350.
    TurnEndPhase::ResetSpiritTurtleFootwork,
    TurnEndPhase::LedgerReset,
];

/// BattleExecuter/CardActionBase.Execute per-card-transaction sequence, in
/// source order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::replay) enum CardPlayPhase {
    PreflightResolution,
    PrepareTransaction,
    ExternalRepeatSources,
    PrimaryEffect,
    SpiritFormationEcho,
    FinishTransaction,
}

// 伏魔 5009 不是纯装饰：CardActionBase.cs:1470 块经 IL_3658→IL_3703→IL_37d2
// 把伏魔格上的筑基及以下非隐藏牌再执行一次（R-855f195a 取证）。再执行并入
// SpiritFormationEcho 阶段尾部（原版 1470-流程落子晚于灵阵回响），不另增阶段。
pub(in crate::replay) const CARD_PLAY_PHASES: [CardPlayPhase; 6] = [
    CardPlayPhase::PreflightResolution,
    CardPlayPhase::PrepareTransaction,
    CardPlayPhase::ExternalRepeatSources,
    CardPlayPhase::PrimaryEffect,
    CardPlayPhase::SpiritFormationEcho,
    CardPlayPhase::FinishTransaction,
];

/// CardActionBase.ExecuteEffect per-invocation sequence, in source order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::replay) enum CardEffectPhase {
    OpenInvocation,
    PlayCardEntry,
    PreBodyHooks,
    Body,
    ActionAgain,
    AfterCardHooks,
    CloseInvocation,
}

pub(in crate::replay) const CARD_EFFECT_PHASES: [CardEffectPhase; 7] = [
    CardEffectPhase::OpenInvocation,
    CardEffectPhase::PlayCardEntry,
    CardEffectPhase::PreBodyHooks,
    CardEffectPhase::Body,
    CardEffectPhase::ActionAgain,
    CardEffectPhase::AfterCardHooks,
    CardEffectPhase::CloseInvocation,
];

/// CardActionBase.OnBeforeExecuted pre-body hook sequence, in current-build
/// source order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::replay) enum BeforeExecutePhase {
    DreamMirageSelectedCard,
    DreamMirageBeforeCard,
    QiXingLianZhu,
    XianMoBeforeStarHooks,
    XianMoFirstUseBeforeStarHooks,
    PendingNextBengQuanPhysique,
    XingYiLian,
    SelectedCardHooksAfterStart,
    FateStrategy380CloudSea,
    XianMoOnPlayCard,
    FiveElementFormationBeforeCard,
    CloudSwordSoftHeartAndHeart,
    BengMeiMindset,
    MulingHealingFormation,
    TianSuiNiKeJue,
    SelectedCardTalentLoop,
    NextCardActionAgainConversion,
    CounterElementBeforeCard,
    XingYuan,
    MuLingSanZhiYe,
    ClearActualDamageBeforeExecute,
}

pub(in crate::replay) const BEFORE_EXECUTE_PHASES: [BeforeExecutePhase; 21] = [
    BeforeExecutePhase::DreamMirageSelectedCard,
    BeforeExecutePhase::DreamMirageBeforeCard,
    BeforeExecutePhase::QiXingLianZhu,
    // 7022 七星伤魂先于 13017（XianMo OnPlayCard :1304 先于 :1386），且二者
    // 皆先于星弈连（CardActionBase :3300 先于 :3676）；7057/13014/13017 皆在
    // IL_119a 段内先于星弈连，707 紧随 OnPlayCard 早调段之后、星弈连之前（:3365）。
    BeforeExecutePhase::XianMoBeforeStarHooks,
    BeforeExecutePhase::XianMoFirstUseBeforeStarHooks,
    BeforeExecutePhase::PendingNextBengQuanPhysique,
    BeforeExecutePhase::XingYiLian,
    BeforeExecutePhase::SelectedCardHooksAfterStart,
    BeforeExecutePhase::FateStrategy380CloudSea,
    BeforeExecutePhase::XianMoOnPlayCard,
    // CardActionBase.OnBeforeExecuted IL_0a66 / :3319 / :3369: five-element
    // formations, cloud-sword hooks, and 崩灭心法 follow XianMo.OnPlayCard.
    BeforeExecutePhase::FiveElementFormationBeforeCard,
    BeforeExecutePhase::CloudSwordSoftHeartAndHeart,
    BeforeExecutePhase::BengMeiMindset,
    BeforeExecutePhase::MulingHealingFormation,
    BeforeExecutePhase::TianSuiNiKeJue,
    BeforeExecutePhase::SelectedCardTalentLoop,
    BeforeExecutePhase::NextCardActionAgainConversion,
    BeforeExecutePhase::CounterElementBeforeCard,
    // 星缘（IL_245a）必须在牌体改变星位前检查当前槽位；木灵散枝叶（BuffType 777）
    // 随后扣血回复并重置 actual damage 记录。
    BeforeExecutePhase::XingYuan,
    BeforeExecutePhase::MuLingSanZhiYe,
    BeforeExecutePhase::ClearActualDamageBeforeExecute,
];

/// CardActionBase.OnAfterExecuted top-level hook sequence, in current-build
/// source order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::replay) enum AfterCardPhase {
    EnterAfterPhase,
    EarlyCleanup,
    WanShiRuYiConversion,
    MarkAfterHooksPhase,
    OrdinaryOnlyHooks,
    MirageRonghuiAnimaAttackCard,
    XianMoAfterCard,
    CommonAfterCardHooks,
    CuJuFeiXi,
    DreamMirageAdjacentHooks,
    WoundedCardChase,
    ClearAfterCardState,
}

pub(in crate::replay) const AFTER_CARD_PHASES: [AfterCardPhase; 12] = [
    AfterCardPhase::EnterAfterPhase,
    AfterCardPhase::EarlyCleanup,
    // 万世如意转灵（OnAfterExecuted :4354-4365）紧随清理块、先于全部 after 钩子。
    AfterCardPhase::WanShiRuYiConversion,
    AfterCardPhase::MarkAfterHooksPhase,
    AfterCardPhase::OrdinaryOnlyHooks,
    AfterCardPhase::MirageRonghuiAnimaAttackCard,
    AfterCardPhase::XianMoAfterCard,
    AfterCardPhase::CommonAfterCardHooks,
    // Execute IL_1abe -> 1be0/common -> 213c/CuJuFeiXi -> adjacent -> IL_254b chase.
    AfterCardPhase::CuJuFeiXi,
    AfterCardPhase::DreamMirageAdjacentHooks,
    AfterCardPhase::WoundedCardChase,
    AfterCardPhase::ClearAfterCardState,
];

/// CardActionBase.OnAfterExecuted `!isTempCard` hook sequence, in exact
/// source order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::replay) enum OrdinaryAfterCardPhase {
    SecretSwordFormation,
    CloudSwordFollowUp,
    AfterAttackFormations,
    LingXuanBuXi,
    HundredBeastSpiritSwordFormation,
    SwordEnergyAfterCard,
    Physique173,
    AfterCardFortune,
    AfterCardSustain,
    YellowBird,
    RonghuiSpiritSparrow,
    DreamMirageOrdinaryAfter,
}

pub(in crate::replay) const ORDINARY_AFTER_CARD_PHASES: [OrdinaryAfterCardPhase; 12] = [
    OrdinaryAfterCardPhase::SecretSwordFormation,
    OrdinaryAfterCardPhase::CloudSwordFollowUp,
    // IL_066f 周天剑阵 / IL_078b 察体 先于 IL_0f82 灵玄不息。
    OrdinaryAfterCardPhase::AfterAttackFormations,
    OrdinaryAfterCardPhase::LingXuanBuXi,
    OrdinaryAfterCardPhase::HundredBeastSpiritSwordFormation,
    OrdinaryAfterCardPhase::SwordEnergyAfterCard,
    OrdinaryAfterCardPhase::Physique173,
    OrdinaryAfterCardPhase::AfterCardFortune,
    OrdinaryAfterCardPhase::AfterCardSustain,
    OrdinaryAfterCardPhase::YellowBird,
    OrdinaryAfterCardPhase::RonghuiSpiritSparrow,
    OrdinaryAfterCardPhase::DreamMirageOrdinaryAfter,
];
