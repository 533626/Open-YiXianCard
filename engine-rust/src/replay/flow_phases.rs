// Ordered turn/card-play lifecycle phase tables (execution lives in flow.rs).
// The tables are `pub(in crate::replay)`-visible to `flow` and re-exported there; the
// enum+const-slice pattern mirrors `ORIGINAL_AFTER_HP_MODIFY_PHASES` in
// player.rs. Each entry carries the original (IL/method) anchor comment.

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
    // Card_208 OnTurnStarted follows defense decay and the two
    // spirit-gathering hooks (/), preserving new overflow defense.
    TurnStartPhase::RonghuiTurnStart,
    TurnStartPhase::TurnStartHealing,
    TurnStartPhase::DreamGreatReturnPill,
    TurnStartPhase::InfiniteHexagramPlate,
    // 梦•水灵波澜临时加倍（BattleCharacter.cs OnTurnStarted :4493-4504，内嵌的
    // ModifyAnima 连带静气心法治疗 :9729-9731）先于内伤 tick（:4273-4290 取值。
    // :4545-4558 循环结算）：治疗先落（可能触顶），再吃内伤。
    // oracle 锚点：pa_1bbf4b84 cp[22]（t24：+15 灵气 → 静气心法回 60
    // 触顶 124，再 -30 内伤到 94；旧顺序先 -30 再回满 124）。
    TurnStartPhase::DreamMirageTurnStartLate,
    TurnStartPhase::InternalInjuryTick,
    TurnStartPhase::PostInjuryFormations,
    TurnStartPhase::SpiritDrain,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::replay) enum TurnEndPhase {
    XianMo31041,
    XianMo31035,
    XianMo31050,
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
    XianMoTurnEnd,
}

pub(in crate::replay) const TURN_END_PHASES: [TurnEndPhase; 25] = [
    // BattleCharacter.cs:5435-5459 resolves 31020 and 330xx before
    // 31041. Their healing counts this turn, then buff 495 clears at 6286.
    TurnEndPhase::XianMoTurnEnd,
    TurnEndPhase::XianMo31041,
    TurnEndPhase::XianMo31035,
    TurnEndPhase::XianMo31050,
    TurnEndPhase::Talent66Defense,
    TurnEndPhase::FateStrategy84SwordIntent,
    TurnEndPhase::Ronghui,
    TurnEndPhase::MirageRonghui,
    TurnEndPhase::Formations,
    TurnEndPhase::ThunderTune,
    TurnEndPhase::FlowerMaze,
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
    TurnEndPhase::ResetSpiritTurtleFootwork,
    TurnEndPhase::LedgerReset,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::replay) enum CardPlayPhase {
    PreflightResolution,
    PrepareTransaction,
    ExternalRepeatSources,
    PrimaryEffect,
    SpiritFormationEcho,
    XianMo350Chain,
    FinishTransaction,
}

pub(in crate::replay) const CARD_PLAY_PHASES: [CardPlayPhase; 7] = [
    CardPlayPhase::PreflightResolution,
    CardPlayPhase::PrepareTransaction,
    CardPlayPhase::ExternalRepeatSources,
    CardPlayPhase::PrimaryEffect,
    CardPlayPhase::SpiritFormationEcho,
    CardPlayPhase::XianMo350Chain,
    CardPlayPhase::FinishTransaction,
];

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
    BeforeExecutePhase::XianMoBeforeStarHooks,
    BeforeExecutePhase::XianMoFirstUseBeforeStarHooks,
    BeforeExecutePhase::PendingNextBengQuanPhysique,
    BeforeExecutePhase::XingYiLian,
    BeforeExecutePhase::SelectedCardHooksAfterStart,
    BeforeExecutePhase::FateStrategy380CloudSea,
    BeforeExecutePhase::XianMoOnPlayCard,
    BeforeExecutePhase::FiveElementFormationBeforeCard,
    BeforeExecutePhase::CloudSwordSoftHeartAndHeart,
    BeforeExecutePhase::BengMeiMindset,
    BeforeExecutePhase::MulingHealingFormation,
    BeforeExecutePhase::TianSuiNiKeJue,
    BeforeExecutePhase::SelectedCardTalentLoop,
    BeforeExecutePhase::NextCardActionAgainConversion,
    BeforeExecutePhase::CounterElementBeforeCard,
    BeforeExecutePhase::XingYuan,
    BeforeExecutePhase::MuLingSanZhiYe,
    BeforeExecutePhase::ClearActualDamageBeforeExecute,
];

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
    AfterCardPhase::WanShiRuYiConversion,
    AfterCardPhase::MarkAfterHooksPhase,
    AfterCardPhase::OrdinaryOnlyHooks,
    AfterCardPhase::MirageRonghuiAnimaAttackCard,
    AfterCardPhase::XianMoAfterCard,
    AfterCardPhase::CommonAfterCardHooks,
    AfterCardPhase::CuJuFeiXi,
    AfterCardPhase::DreamMirageAdjacentHooks,
    AfterCardPhase::WoundedCardChase,
    AfterCardPhase::ClearAfterCardState,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::replay) enum OrdinaryAfterCardPhase {
    SecretSwordFormation,
    CloudSwordFollowUp,
    AfterAttackFormations,
    LingXuanBuXi,
    ChasingSoul,
    HundredBeastSpiritSwordFormation,
    SwordEnergyAfterCard,
    Physique173,
    AfterCardFortune,
    AfterCardSustain,
    YellowBird,
    RonghuiSpiritSparrow,
    DreamMirageOrdinaryAfter,
}

pub(in crate::replay) const ORDINARY_AFTER_CARD_PHASES: [OrdinaryAfterCardPhase; 13] = [
    OrdinaryAfterCardPhase::SecretSwordFormation,
    OrdinaryAfterCardPhase::CloudSwordFollowUp,
    OrdinaryAfterCardPhase::AfterAttackFormations,
    OrdinaryAfterCardPhase::LingXuanBuXi,
    OrdinaryAfterCardPhase::ChasingSoul,
    OrdinaryAfterCardPhase::HundredBeastSpiritSwordFormation,
    OrdinaryAfterCardPhase::SwordEnergyAfterCard,
    OrdinaryAfterCardPhase::Physique173,
    OrdinaryAfterCardPhase::AfterCardFortune,
    OrdinaryAfterCardPhase::AfterCardSustain,
    OrdinaryAfterCardPhase::YellowBird,
    OrdinaryAfterCardPhase::RonghuiSpiritSparrow,
    OrdinaryAfterCardPhase::DreamMirageOrdinaryAfter,
];
