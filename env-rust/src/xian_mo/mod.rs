//! XianMo season (`seasonMechanism=10`, 百家之道) whole-match model.
//!
//! Battle-side effects live in `yixian-engine-rust` (the only battle
//! implementation); this module owns everything else: the NPC appearance
//! schedule, per-visit offers, selection / skip / suanNi flows, `counters` /
//! `tempDatas` / `tempArrDatas` persistence, evidenced non-battle effects
//! (pool adds, round grants, instant grants), and pass-through of held
//! strategies into battle fixtures. Anything without original-game
//! evidence fails closed with `GlobalError::Unmodeled`.
//!
//! Evidence base (Steam build 26776454): P3 `season-xianmo-collect-*`
//! (31 traces, 92 selections) + P1 probe (2 traces), `XianMoStrategyConfig`
//! / `XianMoNpcConfig`, and decompiled client code (`XianMoModule`,
//! `SelectedXianMoStrategyItem.Refresh` availability formulas,
//! `XianMoPanel` skip flow, `UseXianMoStrategyPanel` use requests).
//! Server-sampled quantities (schedule NPC/rounds, offer contents) are
//! marked HYPOTHESIS where the traces cannot pin the distribution.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::global_env::{GlobalError, GlobalResult};

/// XianMo 狻猊 NPC config id (`npcId == 48`, `XianMoModule.SUANNI_ID`).
pub const SUAN_NI_NPC_ID: i64 = 25;
/// NPC visits per match: exactly 3 in all 31 P3 traces.
pub const VISITS_PER_MATCH: usize = 3;
/// Latest visit round observed: all 93 P3 visits are `<= 13`.
pub const MAX_VISIT_ROUND: u32 = 13;
/// RongHui pool card: every `GetRongHuiCardOnRound` description adds
/// `otherParams[1]` copies of card 421 (融汇宝珠) to the pool.
pub const RONGHUI_POOL_CARD_ID: i64 = 421;

/// Battle-claimed (`isBattleEffect`) but zero client battle code, hence
/// unmodelable in the battle kernel: holding any of these fails closed
/// (`Unmodeled`) at battle-fixture build. `26001` is
/// `isAvailable=false` (unselectable) and fails closed if ever held.
pub const UNMODELED_BATTLE_STRATEGIES: &[i64] = &[];

/// Bare selection cannot establish a paid 34001 inventory transformation
/// or 39001 pool rotation. Require the corresponding landing, or a
/// recorded combat board. 39002 (`addReplaceChance = 5`) is modeled on select.
pub const UNMODELED_MATCH_EFFECT_STRATEGIES: &[i64] = &[34001, 39001];

/// Strategies implemented in combat despite having no `isBattleEffect` flag.
/// Both Shadow Owl choices bypass prevention even before the R13 reward.
pub const BATTLE_IMPLEMENTED_UNFLAGGED: &[i64] = &[16024, 17071, 23045, 23062, 27021, 27023, 28001, 28002];

/// Card granted at DaoYun `effectRound`: every one of the 21 `DaoYun`
/// rows (`4019..=4039`) shares the literal template
/// `减2修为获得1张【46】` (verified in `localization.json`), so the id is
/// a constant, not `other_params` data.
pub const DAOYUN_GRANT_CARD_ID: i64 = 46;

/// All 21 `FateStrategyMing` rows: the shared foresee template
/// (`每次突破时仙命选项必然包含【TALENT_{otherParams[0]}】…`, injected in
/// `ensure_talent_candidates`) plus the per-row miss / landing / pick /
/// refine tails in `check_selectable` / `apply_select` / `global_env`:
/// pure template (`4003, 4005, 4010, 4011, 4013, 4018, 4040`), `4002`
/// (half life cost), `4006` (miss `-3`), `4041` (landing `-3`), `4044`
/// (landing `+3`), `4001` (refine JiYuan `+5`), `4004` (per-round `+1`
/// chance, cap 1), `4015` (physique cap `+op[1]`), and the filtered-draw
/// rows (`4007` current-realm cloud sword, `4008` 剑意, `4009` 防 sect,
/// `4012` 生命, `4014` 五行 prefer-most-frequent, `4016` 气势, `4017`
/// 负面状态 sect — pick `-1` exp + trait draw via `fate.rs`, miss
/// `+countParam` chance in `global_env`). `4012` is `isAvailable=false`
/// in the config (never offered by `sample_offer`) but remains modeled
/// for completeness. Kept as an explicit allowlist-denylist pair so a row
/// can never silently become selectable by description drift.
pub const FATE_MODELED_IDS: &[i64] = &[
    4001, 4002, 4003, 4004, 4005, 4006, 4007, 4008, 4009, 4010, 4011, 4012, 4013, 4014, 4015,
    4016, 4017, 4018, 4040, 4041, 4044,
];

/// `FateStrategyMing` rows still without a model (empty: 21/21 modeled).
/// Kept so a future config row fails closed instead of silently passing.
pub const FATE_UNMODELED_IDS: &[i64] = &[];

/// `XianMoModule.IsSkipStrategy`: skip pendings are `id < 1000` (synthesized
/// per-NPC rows, `XianMoModule.cs:76-87`).
pub fn is_skip_strategy(id: i64) -> bool {
    id < 1000
}

/// An ordinary skip is recorded under the visitor's short ID. The two
/// SuanNi summons are replaced by a second menu, never by 24/25 themselves.
pub(crate) fn is_plain_skip(id: i64) -> bool {
    matches!(id, 1..=23 | 26..=40)
}

pub(crate) fn is_public_pick(id: i64) -> bool {
    id >= 1000 || is_plain_skip(id)
}

#[derive(Debug, Clone, Deserialize)]
struct NpcRow {
    id: i64,
    #[serde(default)]
    weight: i64,
    #[serde(rename = "minRound", default)]
    min_round: u32,
    #[serde(rename = "maxRound", default)]
    max_round: u32,
    #[serde(rename = "skipGotReplaceChance", default)]
    skip_chance: i64,
    #[serde(rename = "npcId", default)]
    npc_id: i64,
    #[serde(rename = "specialSkip", default)]
    special_skip: i64,
    #[serde(rename = "isSinglePendingNpc", default)]
    is_single_pending_npc: bool,
    #[serde(rename = "refreshCount", default)]
    refresh_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
struct StrategyRow {
    id: i64,
    #[serde(default)]
    npc: i64,
    #[serde(default)]
    weight: i64,
    #[serde(default)]
    sect: Option<EnumValue>,
    #[serde(rename = "addReplaceChance", default)]
    add_replace_chance: i64,
    #[serde(rename = "excludeSects", default)]
    exclude_sects: Vec<i64>,
    #[serde(rename = "includeCharacters", default)]
    include_characters: Vec<i64>,
    #[serde(rename = "excludeCharacters", default)]
    exclude_characters: Vec<i64>,
    #[serde(rename = "countParam", default)]
    count_param: Option<i64>,
    #[serde(rename = "otherParams", default)]
    other_params: Vec<i64>,
    #[serde(rename = "freeParams", default)]
    free_params: Vec<i64>,
    #[serde(rename = "isBattleEffect", default)]
    is_battle_effect: bool,
    #[serde(rename = "isAvailable", default)]
    is_available: bool,
    #[serde(rename = "effectRound", default)]
    effect_round: Option<u32>,
    #[serde(default)]
    category: Option<EnumName>,
    #[serde(default)]
    exprs: Vec<StrategyExpr>,
}

#[derive(Debug, Clone, Deserialize)]
struct StrategyExpr {
    #[serde(rename = "type")]
    kind: Option<EnumName>,
    param: String,
}

#[derive(Debug, Clone, Deserialize)]
struct EnumValue {
    value: i64,
}

#[derive(Debug, Clone, Deserialize)]
struct EnumName {
    name: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Records<T> {
    records: Vec<T>,
}

/// NPC appearance + skip configuration, by NPC config id.
#[derive(Debug, Clone)]
pub struct XianMoNpc {
    pub id: i64,
    pub weight: i64,
    pub min_round: u32,
    pub max_round: u32,
    pub special_skip: i64,
    pub skip_chance: i64,
    pub npc_id: i64,
    pub is_single_pending_npc: bool,
    pub refresh_count: i64,
}

/// Strategy configuration subset used by the whole-match model.
#[derive(Debug, Clone)]
pub struct XianMoStrategy {
    pub id: i64,
    pub npc: i64,
    pub weight: i64,
    pub category: String,
    pub is_battle_effect: bool,
    pub is_available: bool,
    pub count_param: Option<i64>,
    pub other_params: Vec<i64>,
    pub free_params: Vec<i64>,
    pub add_replace_chance: i64,
    pub effect_round: Option<u32>,
    pub sect: Option<i64>,
    pub exclude_sects: Vec<i64>,
    pub include_characters: Vec<i64>,
    pub exclude_characters: Vec<i64>,
    exprs: Vec<StrategyExpr>,
}

/// Live table + seat context used to evaluate `XianMoStrategyConfig.exprs`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OfferContext<'a> {
    pub round: u32,
    pub level: i64,
    pub table_characters: &'a [i64],
    pub careers: &'a [i64],
    pub held_strategies: &'a [i64],
    pub held_talents: &'a [i64],
    pub cards: Option<&'a crate::cards::CardTable>,
    pub owned_cards: &'a [i64],
}

impl XianMoStrategy {
    fn visit_eligible(&self, npc: i64, character_id: i64) -> bool {
        let sect = character_id / 1_000_000;
        self.npc == npc
            && self.is_available
            && self.sect.is_none_or(|x| x == sect)
            && !self.exclude_sects.contains(&sect)
            && (self.include_characters.is_empty()
                || self.include_characters.contains(&character_id))
            && !self.exclude_characters.contains(&character_id)
    }

    fn expr_matches_table(expr: &StrategyExpr, round: u32, table_characters: &[i64]) -> Option<bool> {
        let p = expr.param.parse::<i64>();
        match expr.kind.as_ref().map(|k| k.name.as_str()) {
            Some("RoundLessOrEqual") => Some(p.is_ok_and(|l| i64::from(round) <= l)),
            Some("RoundOverOrEqual") => Some(p.is_ok_and(|l| i64::from(round) >= l)),
            Some("NoCharacter") => Some(p.is_ok_and(|c| !table_characters.contains(&c))),
            _ => None,
        }
    }

    pub fn visit_eligible_ctx(&self, npc: i64, character_id: i64, ctx: &OfferContext<'_>) -> bool {
        if !self.visit_eligible(npc, character_id) {
            return false;
        }
        self.exprs.iter().all(|expr| {
            if let Some(ok) = Self::expr_matches_table(expr, ctx.round, ctx.table_characters) {
                return ok;
            }
            let p = expr.param.parse::<i64>();
            match expr.kind.as_ref().map(|k| k.name.as_str()) {
                None | Some("CardCheck") => ctx.cards.is_none_or(|table| {
                    ctx.owned_cards.iter().any(|&c| {
                        c > 0 && table.get(c).is_some_and(|info| info.name.contains(&expr.param))
                    })
                }),
                Some("LevelLessOrEqual") => p.is_ok_and(|l| ctx.level <= l),
                Some("CareerCheck") => p.is_ok_and(|c| ctx.careers.contains(&c)),
                Some("MutualExclusion") => p.is_ok_and(|s| !ctx.held_strategies.contains(&s)),
                Some("TalentCheck") => p.is_ok_and(|t| ctx.held_talents.contains(&t)),
                Some("FateStrategyCheck") => p.is_ok_and(|s| ctx.held_strategies.contains(&s)),
                _ => true,
            }
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn visit_eligible_in_context(
        &self,
        npc: i64,
        character_id: i64,
        round: u32,
        level: i64,
        table_characters: &[i64],
        careers: &[i64],
        held_strategies: &[i64],
        held_talents: &[i64],
    ) -> bool {
        let ctx = OfferContext {
            round,
            level,
            table_characters,
            careers,
            held_strategies,
            held_talents,
            cards: None,
            owned_cards: &[],
        };
        self.visit_eligible_ctx(npc, character_id, &ctx)
    }

    fn suan_ni_eligible(&self, round: u32, level: i64) -> bool {
        self.exprs.iter().all(|expr| {
            let Ok(limit) = expr.param.parse::<i64>() else {
                return false;
            };
            match expr.kind.as_ref().map(|kind| kind.name.as_str()) {
                Some("LevelLessOrEqual") => level <= limit,
                Some("RoundLessOrEqual") => i64::from(round) <= limit,
                _ => false,
            }
        })
    }
}

/// Active-use life cost parsed from the strategy description
/// (`命元-{otherParams[0]}（…最低减至1）…`, 8 rows: 18001–18005,
/// 22001–22003). The nth use costs `base + extra_per_use * (n - 1)`,
/// floored at 1 life. Parsed (not hardcoded) so a description change
/// fails closed to no-cost instead of applying stale numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UseLifeCost {
    pub base: i64,
    pub extra_per_use: i64,
    pub floor_one: bool,
}

/// What a per-refine bonus grants (description suffix after the amount
/// ref: `命元` / `换牌机会` / `生命上限`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefineBonusKind {
    Life,
    Chance,
    MaxHp,
}

/// Per-refine bonus parsed by `XianMoTables::refine_bonus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefineBonus {
    /// Refines remaining this round when activated.
    pub refines: i64,
    /// Per-refine grant.
    pub amount: i64,
    pub kind: RefineBonusKind,
}

/// Loaded XianMo configuration from `env-rust/data`.
#[derive(Debug, Clone, Default)]
pub struct XianMoTables {
    pub npcs: Vec<XianMoNpc>,
    pub strategies: Vec<XianMoStrategy>,
    descs: std::collections::BTreeMap<i64, String>,
}

impl XianMoTables {
    pub fn load(dir: &std::path::Path) -> GlobalResult<Self> {
        let raw = std::fs::read_to_string(dir.join("XianMoNpcConfig.json"))
            .map_err(|e| GlobalError::InvalidConfig(format!("read XianMoNpcConfig: {e}")))?;
        let npcs: Records<NpcRow> = serde_json::from_str(&raw)
            .map_err(|e| GlobalError::InvalidConfig(format!("parse XianMoNpcConfig: {e}")))?;
        let raw = std::fs::read_to_string(dir.join("XianMoStrategyConfig.json"))
            .map_err(|e| GlobalError::InvalidConfig(format!("read XianMoStrategyConfig: {e}")))?;
        let strategies: Records<StrategyRow> = serde_json::from_str(&raw)
            .map_err(|e| GlobalError::InvalidConfig(format!("parse XianMoStrategyConfig: {e}")))?;
        #[derive(Deserialize)]
        struct LocFile {
            #[serde(default)]
            terms: std::collections::BTreeMap<String, String>,
        }
        let raw = std::fs::read_to_string(dir.join("localization.json"))
            .map_err(|e| GlobalError::InvalidConfig(format!("read localization: {e}")))?;
        let loc: LocFile = serde_json::from_str(&raw)
            .map_err(|e| GlobalError::InvalidConfig(format!("parse localization: {e}")))?;
        let mut descs = std::collections::BTreeMap::new();
        for (key, value) in loc.terms {
            if let Some(id) = key
                .strip_prefix("XianMoStrategyDesc_")
                .and_then(|s| s.parse::<i64>().ok())
            {
                descs.insert(id, value);
            }
        }
        Ok(Self {
            descs,
            npcs: npcs
                .records
                .into_iter()
                .map(|r| XianMoNpc {
                    id: r.id,
                    weight: r.weight,
                    min_round: r.min_round,
                    max_round: r.max_round,
                    special_skip: r.special_skip,
                    skip_chance: r.skip_chance,
                    npc_id: r.npc_id,
                    is_single_pending_npc: r.is_single_pending_npc,
                    refresh_count: r.refresh_count,
                })
                .collect(),
            strategies: strategies
                .records
                .into_iter()
                .map(|r| XianMoStrategy {
                    id: r.id,
                    npc: r.npc,
                    weight: r.weight,
                    category: r
                        .category
                        .map(|c| c.name)
                        .unwrap_or_else(|| "Normal".to_string()),
                    is_battle_effect: r.is_battle_effect,
                    is_available: r.is_available,
                    count_param: r.count_param,
                    other_params: r.other_params,
                    free_params: r.free_params,
                    add_replace_chance: r.add_replace_chance,
                    effect_round: r.effect_round,
                    sect: r.sect.map(|s| s.value),
                    exclude_sects: r.exclude_sects,
                    include_characters: r.include_characters,
                    exclude_characters: r.exclude_characters,
                    exprs: r.exprs,
                })
                .collect(),
        })
    }

    pub fn npc(&self, id: i64) -> Option<&XianMoNpc> {
        self.npcs.iter().find(|n| n.id == id)
    }

    pub fn strategy(&self, id: i64) -> Option<&XianMoStrategy> {
        self.strategies.iter().find(|s| s.id == id)
    }

    /// `XianMoModule.IsSuanNiSkipStrategy`: skip whose NPC config has
    /// `npcId == 48` (ids 24/25 in this build).
    pub fn is_suan_ni_skip(&self, id: i64) -> bool {
        is_skip_strategy(id) && self.npc(id).map(|n| n.npc_id == 48).unwrap_or(false)
    }

    pub fn desc(&self, id: i64) -> Option<&str> {
        self.descs.get(&id).map(String::as_str)
    }

    /// Select-time `addReplaceChance` (field #5 of `Proto/XianMoStrategyConfig.cs`).
    /// Falls back to Build 27685464 values for snapshots omitting field #5.
    pub fn effective_add_replace_chance(&self, id: i64) -> i64 {
        if let Some(v) = self.strategy(id).map(|r| r.add_replace_chance).filter(|&v| v > 0) {
            return v;
        }
        match id {
            16007 | 16010 | 16016 | 16017 | 23061 | 23069 => 3,
            23042 | 23063 | 23064 | 23070 | 23071 | 23088 | 39001 | 39002 => 5,
            _ => 0,
        }
    }

    /// `FuMo` slot-range `freeParams` (`IsGridInFreeParams`).
    /// Falls back to Build 27685464 values for snapshots omitting `freeParams`.
    pub fn fumo_free_params(&self, id: i64) -> Option<(i64, i64)> {
        if let Some(r) = self.strategy(id).filter(|r| r.free_params.len() >= 2 && r.free_params[1] > 0) {
            return Some((r.free_params[0], r.free_params[1]));
        }
        match id {
            13008 => Some((-1, 6)),
            13021 => Some((-1, 2)),
            13022 | 13023 => Some((0, 6)),
            _ => None,
        }
    }

    /// Active-use life cost of a strategy, if its description carries the
    /// `命元-{otherParams[0]}` cost template.
    pub fn use_life_cost(&self, id: i64) -> Option<UseLifeCost> {
        let row = self.strategy(id)?;
        let desc = self.desc(id)?;
        if !desc.contains("命元-{otherParams[0]}") {
            return Self::jian_life_cost(row, desc);
        }
        let base = row.other_params.first().copied().unwrap_or(0);
        let mut extra_per_use = 0;
        if let Some(pos) = desc.find("每用过一次") {
            let tail = &desc[pos..];
            if let Some(mpos) = tail.find("多减{otherParams[") {
                let digits: String = tail[mpos + "多减{otherParams[".len()..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if let Ok(k) = digits.parse::<usize>() {
                    extra_per_use = row.other_params.get(k).copied().unwrap_or(0);
                }
            }
        }
        Some(UseLifeCost {
            base,
            extra_per_use,
            floor_one: desc.contains("最低减至1"),
        })
    }

    /// `命元减{otherParams[K]}` cost template (10002 observed 2/2 at level
    /// 3: -10 with no floor phrase, so no floor is modeled; 15019 shares
    /// the template with 最低减至1, never used in traces). No escalation
    /// phrase on either row. Only two rows match in this build.
    fn jian_life_cost(row: &XianMoStrategy, desc: &str) -> Option<UseLifeCost> {
        let pos = desc.find("命元减{otherParams[")?;
        let digits: String = desc[pos + "命元减{otherParams[".len()..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        let k: usize = digits.parse().ok()?;
        Some(UseLifeCost {
            base: row.other_params.get(k).copied().unwrap_or(0),
            extra_per_use: 0,
            floor_one: desc.contains("最低减至1"),
        })
    }

    /// Landing life grant of a strategy, if its description OPENS with an
    /// unconditional `命元+{otherParams[K]}` clause (15015/24004/25003; only
    /// Normal rows match in this build). Observed anchor: 25003 +12 on
    /// landing 2/2 (R2 suanNi defaults); 15015/24004 share the template,
    /// never held. Later conditional clauses (25003 at Jindan) are
    /// settled separately by `grant_realm_gated_normal_effects`.
    pub fn landing_life_grant(&self, id: i64) -> Option<i64> {
        let row = self.strategy(id)?;
        if row.category != "Normal" {
            return None;
        }
        let desc = self.desc(id)?;
        let tail = desc.strip_prefix("命元+{otherParams[")?;
        let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
        let k: usize = digits.parse().ok()?;
        Some(row.other_params.get(k).copied().unwrap_or(0))
    }

    /// Floor landing (34001/34002): apply the minimum after adding life.
    pub fn landing_life_floor(&self, id: i64) -> Option<(i64, i64)> {
        let row = self.strategy(id)?;
        if row.category != "Normal" {
            return None;
        }
        let desc = self.desc(id)?;
        let marker = "（若不足{otherParams[";
        let pos = desc.find(marker)?;
        let after = &desc[pos + marker.len()..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        let k: usize = digits.parse().ok()?;
        let add = self.landing_life_grant(id)?;
        let floor_v = *row.other_params.get(k)?;
        Some((add, floor_v))
    }

    /// Refine-triggered life heal of a strategy, if its description carries
    /// the `下{otherParams[K]}次炼化…加{otherParams[J]}命元` template (22001
    /// only in this build; 22002/22003 grant chances/maxHp, untracked):
    /// `(refines, per_refine)`.
    pub fn refine_life_heal(&self, id: i64) -> Option<(i64, i64)> {
        let row = self.strategy(id)?;
        let desc = self.desc(id)?;
        let pos = desc.find("次炼化卡牌时加")?;
        let after = &desc[pos + "次炼化卡牌时加".len()..];
        let amount_k = Self::first_ref_index(after)?;
        let after_ref = &after[after.find("{otherParams[")?..];
        let after_close = after_ref.find("]}")?;
        if !after_ref[after_close + "]}".len()..].starts_with("命元") {
            return None;
        }
        let before = &desc[..pos];
        let count_k = before.rfind("{otherParams[").and_then(|p| {
            before[p + "{otherParams[".len()..]
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<usize>()
                .ok()
        })?;
        Some((
            row.other_params.get(count_k).copied().unwrap_or(0),
            row.other_params.get(amount_k).copied().unwrap_or(0),
        ))
    }

    /// Refine-triggered per-refine bonus of a strategy, if its
    /// description carries the `下{otherParams[K]}次炼化卡牌时加
    /// {otherParams[J]}{reward}` template (22001 命元 / 22002 换牌机会 /
    /// 22003 生命上限 — `CardPanel.cs` refine hooks grant per refine
    /// and count down a per-round buff; consumption mirrors the 22001
    /// `refine_heal_*` pattern in `global_env`).
    pub fn refine_bonus(&self, id: i64) -> Option<RefineBonus> {
        let row = self.strategy(id)?;
        let desc = self.desc(id)?;
        let pos = desc.find("次炼化卡牌时加")?;
        let after = &desc[pos + "次炼化卡牌时加".len()..];
        let amount_k = Self::first_ref_index(after)?;
        let after_ref = &after[after.find("{otherParams[")?..];
        let after_close = after_ref.find("]}")?;
        let reward = &after_ref[after_close + "]}".len()..];
        let kind = if reward.starts_with("命元") {
            RefineBonusKind::Life
        } else if reward.starts_with("换牌机会") {
            RefineBonusKind::Chance
        } else if reward.starts_with("生命上限") {
            RefineBonusKind::MaxHp
        } else {
            return None;
        };
        let before = &desc[..pos];
        let count_k = before.rfind("{otherParams[").and_then(|p| {
            before[p + "{otherParams[".len()..]
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<usize>()
                .ok()
        })?;
        Some(RefineBonus {
            refines: row.other_params.get(count_k).copied().unwrap_or(0),
            amount: row.other_params.get(amount_k).copied().unwrap_or(0),
            kind,
        })
    }

    fn first_ref_index(s: &str) -> Option<usize> {
        let pos = s.find("{otherParams[")?;
        s[pos + "{otherParams[".len()..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<usize>()
            .ok()
    }
}

/// One `SelectionData`: `id` is the visit round, `pendings` the offer,
/// `selected` the pick (`0` = pending, `<1000` = skip).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XianMoSelection {
    pub id: i64,
    pub pendings: Vec<i64>,
    pub selected: i64,
}

/// Per-seat XianMo match state, mirroring wire `XianMoData`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XianMoState {
    /// `(npc, round)` display schedule; the suanNi-skip round entry is
    /// rewritten to the picked skip id (24/25 by NPC, 12/12 P3).
    pub npc_display: Vec<(i64, u32)>,
    pub strategies: Vec<XianMoSelection>,
    pub counters: BTreeMap<i64, i64>,
    pub temp_datas: BTreeMap<i64, i64>,
    pub temp_arr_datas: BTreeMap<i64, Vec<i64>>,
    /// Echo of the skipped offer (`{id, pendings, selected}`), persists all
    /// game once set (observed 12/12).
    pub suan_ni: Option<XianMoSelection>,
    pub suan_ni_used: bool,
    /// Explicit selection takes effect on the menu round, unlike the fallback.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub suan_ni_explicit: bool,
    /// The last visit's remaining free refreshes persist until a new offer
    /// (including SuanNi). Spending one still requires a pending choice.
    #[serde(default)]
    pub remaining_refresh_count: i64,
    /// 22001 per-round refine heal: remaining refines this round and the
    /// round it was activated in (cleared at the next round start).
    #[serde(default)]
    pub refine_heal_remaining: i64,
    #[serde(default)]
    pub refine_heal_round: u32,
    /// 2014: set at battle start when the seat entered with
    /// `chance == 0`; the pending +1 is granted at the next round start
    /// (global_env `xianmo_round_start`).
    #[serde(default)]
    pub chance_zero_at_battle: bool,
    /// 22002 per-round refine chance grant: remaining refines this
    /// round and the round it was activated in (cleared at the next
    /// round start, mirroring `refine_heal_*`).
    #[serde(default)]
    pub refine_chance_remaining: i64,
    #[serde(default)]
    pub refine_chance_round: u32,
    /// 22003 per-round refine max-HP grant (same pattern).
    #[serde(default)]
    pub refine_maxhp_remaining: i64,
    #[serde(default)]
    pub refine_maxhp_round: u32,
    /// Net replace-chance storage-cap delta from held `Normal` /
    /// `ActiveCountable` effects (2009/2010/16002 landings, 25005
    /// realm grant, 22002 use). `settle_round` clamps chance at
    /// `25 + delta` before adding income, matching the base cap 25
    /// the campaign model hardcodes.
    #[serde(default)]
    pub chance_cap_delta: i64,
    /// Pending exp and physique threshold reduction (2012 / 24001).
    /// Consumed on the next breakthrough.
    #[serde(default)]
    pub next_breakthrough_reduction: i64,
    /// One-time grants already paid. The client's tempDatas stays zero.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub realm_grants: BTreeSet<i64>,
    /// 24001 HuaShen branch `体魄上限` grant.
    #[serde(default)]
    pub physique_cap_bonus: i64,
    /// 2010: the last round in which the seat replaced a card
    /// (0 = never; rounds are 1-based), set by
    /// `GlobalAction::Replace`. The `+1` no-replace bonus at the
    /// next round start derives from `replaced_round != round - 1`.
    #[serde(default)]
    pub replaced_round: u32,
    /// Last round the 2010 no-replace bonus fired (idempotence
    /// guard: `fire_round_start` may run twice for one round).
    #[serde(default)]
    pub replace_bonus_round: u32,
    /// Last round the 4004 `每轮多加1次换牌机会` bonus fired
    /// (idempotence guard, mirroring `replace_bonus_round`).
    #[serde(default)]
    pub fate4004_bonus_round: u32,
    /// Last round the 23049 `每轮少加1修为` penalty fired
    /// (idempotence guard, mirroring `replace_bonus_round`).
    #[serde(default)]
    pub penalty23049_round: u32,
    /// Odd rounds credit at deal time, even rounds debit on battle entry.
    #[serde(default)]
    pub chance30021_round: u32,
    #[serde(default)]
    pub bonus30020_round: u32,
    #[serde(default)]
    pub growth30018_round: u32,
    #[serde(default)]
    pub bottle31036_round: u32,
    /// 23052 `选择后累计胜利{otherParams[0]}场战斗可使用`: cumulative
    /// battle wins since 23052 was selected (incremented in
    /// `global_env/battle.rs` per real win).
    #[serde(default)]
    pub wins_23052: i64,
    /// 23052 `整局限1次`: set at the single successful use.
    #[serde(default)]
    pub used_23052: bool,
    /// Previous realm retained for 36004. Repeated breakthroughs only
    /// reselect talents, without granting another set of realm bonuses.
    #[serde(default)]
    pub retrain_through_36004: i64,
    /// 10002 reopens one realm. Unlike 36004, 183 still checks physique.
    #[serde(default)]
    pub scroll_repick_pending: bool,
    /// 4045 `下{otherParams[0]}次通过道韵预感获得牌时`: remaining
    /// DaoYun charges consumed on receipt, not on a deferred selection.
    #[serde(default)]
    pub daoyun_4045_remaining: i64,
    /// Actual DaoYun choices in the shared owed queue. Lessons and talent
    /// rewards can have the same card ID but never consume 4045.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub daoyun_pending: Vec<i64>,
    /// 7106 cross-seat pending grants: `(card_id, due_round)` queued
    /// on OTHER seats at use time, granted at the due round start in
    /// `fire_round_start` (self grants land immediately at use).
    #[serde(default)]
    pub pending_grants: Vec<(i64, u32)>,
    /// 31030 pays once at round six, before the separate battle activation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spring_granted: bool,
    /// Only a verified opening exchange covers 39001's match effect.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wanxiang_rotated: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub transformed_34001: bool,
    /// 8006 灵宠之力 tracked card base id (`430..=434`, 0 = none):
    /// the granted card, whose round-start transforms and R10 Lv2
    /// upgrade are followed by base id in hand/grid.
    #[serde(default)]
    pub pet8006_base: i64,
    /// Internal guard only. The wire counter is reserved for the R9 upgrade.
    #[serde(default)]
    pub pet8006_round: u32,
    /// Last round the seat used 【TALENT_18】 free replace (0 = never),
    /// set by `GlobalAction::Replace` (23037 round-start check).
    #[serde(default)]
    pub talent18_used_round: u32,
    /// Last round the 23037 round-start bonus fired (idempotence guard).
    #[serde(default)]
    pub bonus23037_round: u32,
    /// Last round the 23075 round-start bonus fired (idempotence guard).
    #[serde(default)]
    pub bonus23075_round: u32,
    /// Last round the 23076 round-start bonus fired (idempotence guard).
    #[serde(default)]
    pub bonus23076_round: u32,
    /// Last round the 7107 round-start override fired (idempotence guard).
    #[serde(default)]
    pub bonus7107_round: u32,
    /// Last round the 7086 bottle generation fired (idempotence guard).
    #[serde(default)]
    pub bottle7086_round: u32,
    /// Last round the 7137 bottle removal fired (idempotence guard).
    #[serde(default)]
    pub bottle7137_round: u32,
    /// Last round the 23086 battle-start bonus fired (idempotence guard).
    #[serde(default)]
    pub bonus23086_round: u32,
    /// 37001 free and refunded uses are settled once at round start.
    #[serde(default)]
    pub dream_charge_round: u32,
    /// 24008 `下{otherParams[0]}次换牌优先换出副职牌`: remaining
    /// career-prefer replaces this round (expiring next round).
    #[serde(default)]
    pub prefer_career_remaining: i64,
    #[serde(default)]
    pub prefer_career_round: u32,
    /// 25012 `下{otherParams[1]}次换牌优先换出自身境界的牌`: remaining
    /// same-realm-prefer replaces this round (expiring next round).
    #[serde(default)]
    pub prefer_realm_remaining: i64,
    #[serde(default)]
    pub prefer_realm_round: u32,
    /// 26002 armed refine round (0 = inactive): the next qualifying
    /// refine this round upgrades the grid.
    #[serde(default)]
    pub refine_26002_round: u32,
    /// Remaining talent-offer refresh charges (4042/24011/25013, cumulative).
    #[serde(default)]
    pub refresh_talent_remaining: i64,
    /// Remaining daoyun-offer refresh charges (4043).
    #[serde(default)]
    pub refresh_daoyun_remaining: i64,
    /// Whether the R13 talent-refresh conversion fired.
    #[serde(default)]
    pub refresh_talent_converted: bool,
    /// Whether the R15 daoyun-refresh conversion fired.
    #[serde(default)]
    pub refresh_daoyun_converted: bool,
    /// Unified interactive card picker (`picker.rs`): the pending
    /// `PickXianMoCard` choice, if any. Skipped in serde when `None`
    /// so season-0 serialization stays unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_card_pick: Option<picker::PendingXianMoCardPick>,
    /// 23041: realm at each unoffered blood draw. Sample after the preceding
    /// choice has consumed its copy, including when another picker was open.
    #[serde(default, skip_serializing_if = "std::collections::VecDeque::is_empty")]
    pub pending_blood_realms: std::collections::VecDeque<i64>,
    /// Last round the 19001..=19004 "逍遥修行" next-round grants
    /// fired (idempotence guard, mirroring `replace_bonus_round`).
    #[serde(default)]
    pub bonus1900_round: u32,
    /// Ever received (opening deal, draws, grants and picker resolves).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub seen_base_cards: BTreeSet<i64>,
    /// A transformed or fused card can be held without having been received.
    /// Keep that distinction when syncing older snapshots and crossing rounds.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub derived_only: BTreeSet<i64>,
    /// TALENT_189 learned card base ids (talent-189 select + `7015`
    /// picks): the 23044 refine hook and the `7073` pick read this.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wujian_learned: Vec<i64>,
    /// Extra lessons (190) still waiting in daoyun_owed. Other grants can
    /// owe the same sword but must not receive the lesson's star bonus.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wujian_pending: Vec<i64>,
    /// 23040 bonus trigger charges for TALENT_129 (`+op[0]` at
    /// select, `+1` after every battle loss), added to the talent's
    /// own trigger cap in `step_replace`.
    #[serde(default)]
    pub curiosity_cap_bonus: i64,
    /// Scroll retry (`10001` / `10003`): strategy id whose single
    /// use is restored at the next round start (cleared there).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_retry_strategy: Option<i64>,
    /// Scroll realm-gated deferred grants `(card, strategy)`:
    /// granted (with `-1` exp, plus 5 pool copies for `10001`) at
    /// the first round start with `level >= realm(card)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scroll_pending_grants: Vec<(i64, i64)>,
    /// 3013 armed one-battle flag: next battle start grants
    /// `+otherParams[0]` HP/maxHp (first or equal exp) or 死战之志
    /// (second and `exp` differs), settled in `global_env/battle.rs`
    /// and cleared after the round's battles.
    #[serde(default)]
    pub armed_3013: bool,
    /// Number of charges armed for this battle. Legacy saves only have the flag.
    #[serde(default)]
    pub charges_3013: i64,
    /// 7081 armed WuXing-generating-replace flag: next WuXing
    /// `Replace` draws the generating element at the same realm/star.
    #[serde(default)]
    pub armed_7081: bool,
    /// 7012 armed sword-embryo re-pick flag: next `SelectSwordEffect`
    /// may overwrite an existing `sword_embryo_choices` entry.
    #[serde(default)]
    pub sword_repick_armed: bool,
    /// Last round the 7134 round-start sword-forging bonus fired
    /// (idempotence guard, mirroring `bonus23086_round`).
    #[serde(default)]
    pub bonus7134_round: u32,
}

/// 先天灵阵 (talent 111) / 23053 innate formation card by innate element:
/// wood 木灵阵 7000036, fire 火灵阵 7000031, earth 土灵阵 7000023,
/// metal 金灵阵 7000016, water 水灵阵 7000029 (`TalentDesc_111` literal
/// list, `CardConfig` names; `step.rs` talent-111 grant shares this map).
pub fn innate_lingzhen_card(element: &str) -> Option<i64> {
    match element {
        "wood" => Some(7_000_036),
        "fire" => Some(7_000_031),
        "earth" => Some(7_000_023),
        "metal" => Some(7_000_016),
        "water" => Some(7_000_029),
        _ => None,
    }
}

/// Hand-cap bonus from held `23049` (`手牌上限+{otherParams[0]}`) and
/// `29001` (`手牌上限+{otherParams[0]}`), non-stacking per row (held
/// is a boolean). Effective cap is base 12 + bonus; the bonus is read
/// from the config (fallbacks are the shipped params 10/4).
pub fn hand_cap_bonus(tables: Option<&XianMoTables>, state: &XianMoState) -> i64 {
    let held = state.held();
    let mut bonus = 0;
    if held.contains(&23049) {
        bonus += tables
            .and_then(|t| t.strategy(23049))
            .and_then(|r| r.other_params.first().copied())
            .unwrap_or(10);
    }
    if held.contains(&29001) {
        bonus += tables
            .and_then(|t| t.strategy(29001))
            .and_then(|r| r.other_params.first().copied())
            .unwrap_or(4);
    }
    bonus
}

/// Effective hand cap (base 12 + `hand_cap_bonus`): the settle-round
/// skip-draw threshold and the battle-end deck-draw cap.
pub fn effective_hand_cap(tables: Option<&XianMoTables>, state: &XianMoState) -> usize {
    (12 + hand_cap_bonus(tables, state)).max(0) as usize
}

/// Effective replace-chance storage cap: base `25` (or `1` when holding
/// `4004`, `换牌机会储存上限变为1`) plus `chance_cap_delta` and `bonus`
/// (evidenced across 48 HF S10 observations). Holding `23037` overrides to unlimited.
pub fn effective_chance_cap_with_bonus(state: &XianMoState, bonus: i64) -> i64 {
    if state.held().contains(&23037) {
        return i64::MAX;
    }
    let base: i64 = if state.held().contains(&4004) { 1 } else { 25 };
    base.saturating_add(state.chance_cap_delta)
        .saturating_add(bonus)
        .max(1)
}

pub fn effective_chance_cap(state: &XianMoState) -> i64 {
    effective_chance_cap_with_bonus(state, 0)
}

impl XianMoState {
    pub(crate) fn needs_fumo_effect(&self, round: u32) -> bool {
        round >= 10
            && self.strategies.iter().any(|s| s.selected == 30005)
            && self.temp_arr_datas.get(&30005).and_then(|v| v.first()).copied().unwrap_or(0) == 0
    }

    /// Held (selected, non-skip) strategy ids in selection order.
    pub fn held(&self) -> Vec<i64> {
        self.strategies
            .iter()
            .filter(|s| s.selected >= 1000)
            .map(|s| s.selected)
            .collect()
    }

    /// Record one card as obtained (exact `seen_base_cards`).
    pub fn note_card(&mut self, card: i64) {
        if card != 0 {
            let base = crate::cards::base_id(card);
            self.derived_only.remove(&base);
            self.seen_base_cards.insert(base);
        }
    }

    pub(crate) fn note_derived(&mut self, card: i64) {
        let base = crate::cards::base_id(card);
        if card > 0 && !self.seen_base_cards.contains(&base) {
            self.derived_only.insert(base);
        }
    }

    /// Reconcile actual grants with any prior transformations of the same name.
    pub(crate) fn note_grants(&mut self, hand: &[i64], from: usize) {
        if !self.derived_only.is_empty() {
            for &card in hand.get(from..).unwrap_or_default() {
                self.note_card(card);
            }
        }
    }

    /// Preserve the existing inference for hands imported without a history.
    fn held_receipt(&self, card: i64) -> Option<i64> {
        let base = crate::cards::base_id(card);
        (card != 0 && !self.derived_only.contains(&base)).then_some(base)
    }

    pub fn note_seen(&mut self, hand: &[i64], grid: &[i64]) {
        for &card in hand.iter().chain(grid.iter()) {
            if let Some(base) = self.held_receipt(card) {
                self.seen_base_cards.insert(base);
            }
        }
    }

    pub fn pending_round(&self, round: u32) -> Option<&XianMoSelection> {
        self.strategies
            .iter()
            .find(|s| s.id == round as i64 && s.selected <= 0)
    }

    /// Return the original visitor and first card of their menu. SuanNi
    /// overwrites the live entry but keeps the original menu in its echo.
    pub(crate) fn original_offer(
        &self, tables: &XianMoTables, round: u32,
    ) -> Option<(i64, i64)> {
        let visit = i64::from(round);
        let menu = self.suan_ni.as_ref().filter(|s| s.id == visit)
            .or_else(|| self.strategies.iter().find(|s| s.id == visit))?;
        let id = menu.pendings.iter().copied().find(|&id| !is_skip_strategy(id))?;
        let row = tables.strategy(id).filter(|row| row.is_available)?;
        Some((row.npc, id))
    }

    fn pending_round_mut(&mut self, round: u32) -> Option<&mut XianMoSelection> {
        self.strategies
            .iter_mut()
            .find(|s| s.id == round as i64 && s.selected <= 0)
    }

    /// Selection round of a held strategy: the entry round, except suanNi
    /// picks which default at the next round start.
    pub(crate) fn selection_round(&self, id: i64) -> Option<u32> {
        for entry in &self.strategies {
            if entry.selected == id {
                if let Some(suan) = &self.suan_ni {
                    if entry.id == suan.id && !self.suan_ni_explicit {
                        return Some((suan.id + 1) as u32);
                    }
                }
                return Some(entry.id.max(0) as u32);
            }
        }
        None
    }
}

/// Sample the 3-visit `(npc, round)` schedule.
///
/// Evidenced across 2,183 S10 ranked games: first visit is round 1, `r2` is
/// drawn from `{3, 5, 6, 7, 8, 9}`, `r3` is drawn from `r2+2..=13` (exact
/// 34-tuple support), NPCs are distinct with `weight > 0` (`NPC#24`/`NPC#25`
/// have `weight == 0` and only appear in `npcDisplayDatas` when a seat
/// invokes SuanNi), and visit selection is proportional to `XianMoNpcConfig.weight`
/// within each NPC's `[minRound, maxRound]` window.
pub(crate) const SECOND_VISIT_ROUNDS: &[u32] = &[3, 5, 6, 7, 8, 9];

fn pick_weighted(items: &[(i64, i64)], rng: &mut crate::offers::OfferRng) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let total: u64 = items.iter().map(|(_, w)| (*w).max(0) as u64).sum();
    if total == 0 {
        return Some(rng.below(items.len()));
    }
    let mut roll = rng.below(total as usize) as u64;
    for (idx, (_, w)) in items.iter().enumerate() {
        let weight = (*w).max(0) as u64;
        if roll < weight {
            return Some(idx);
        }
        roll -= weight;
    }
    Some(items.len() - 1)
}

pub(crate) fn weighted_sample_without_replacement(
    mut items: Vec<(i64, i64)>,
    n: usize,
    rng: &mut crate::offers::OfferRng,
) -> Vec<i64> {
    let mut out = Vec::with_capacity(n.min(items.len()));
    while out.len() < n && !items.is_empty() {
        let Some(idx) = pick_weighted(&items, rng) else { break };
        out.push(items.swap_remove(idx).0);
    }
    out
}

/// Sample the single room-wide strategy for an `isSinglePendingNpc` visit
/// (`NPC#26/#29/#30/#35/#36/#38`: all 8 seats see the exact same strategy).
pub fn sample_shared_single_pending(
    tables: &XianMoTables,
    npc: i64,
    round: u32,
    table_characters: &[i64],
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<Option<i64>> {
    let npc_cfg = tables
        .npc(npc)
        .ok_or_else(|| GlobalError::InvalidConfig(format!("unknown xianmo npc {npc}")))?;
    if !npc_cfg.is_single_pending_npc {
        return Ok(None);
    }
    let eligible: Vec<(i64, i64)> = tables
        .strategies
        .iter()
        .filter(|s| {
            s.npc == npc
                && s.is_available
                && s.exprs.iter().all(|expr| {
                    XianMoStrategy::expr_matches_table(expr, round, table_characters).unwrap_or(true)
                })
        })
        .map(|s| (s.id, s.weight))
        .collect();
    Ok(weighted_sample_without_replacement(eligible, 1, rng).into_iter().next())
}

pub(crate) fn sample_offer_inner(
    tables: &XianMoTables,
    npc: i64,
    character_id: i64,
    suan_ni_used: bool,
    ctx: Option<&OfferContext<'_>>,
    shared_single: Option<i64>,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<Vec<i64>> {
    let npc_cfg = tables
        .npc(npc)
        .ok_or_else(|| GlobalError::InvalidConfig(format!("unknown xianmo npc {npc}")))?;
    let skip = if suan_ni_used { npc } else { npc_cfg.special_skip };
    let mut pendings = if npc_cfg.is_single_pending_npc {
        if let Some(sid) = shared_single {
            vec![sid]
        } else {
            let eligible = tables
                .strategies
                .iter()
                .filter(|s| ctx.map_or_else(|| s.visit_eligible(npc, character_id), |c| s.visit_eligible_ctx(npc, character_id, c)))
                .map(|s| (s.id, s.weight))
                .collect();
            weighted_sample_without_replacement(eligible, 1, rng)
        }
    } else {
        let eligible = tables
            .strategies
            .iter()
            .filter(|s| ctx.map_or_else(|| s.visit_eligible(npc, character_id), |c| s.visit_eligible_ctx(npc, character_id, c)))
            .map(|s| (s.id, s.weight))
            .collect();
        let mut p = weighted_sample_without_replacement(eligible, 3, rng);
        // Live menus keep slot order for selection and refresh. Preserve
        // the historical sorted output of the context-free pool sampler.
        if ctx.is_none() {
            p.sort_unstable();
        }
        p
    };
    pendings.push(skip);
    Ok(pendings)
}

/// Offer for one NPC visit using full table/seat context (`exprs` gating,
/// `weight`-weighted sampling without replacement, and room-wide single
/// pending strategy for `isSinglePendingNpc`).
pub fn sample_offer_in_context(
    tables: &XianMoTables,
    npc: i64,
    character_id: i64,
    suan_ni_used: bool,
    ctx: &OfferContext<'_>,
    shared_single: Option<i64>,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<Vec<i64>> {
    sample_offer_inner(tables, npc, character_id, suan_ni_used, Some(ctx), shared_single, rng)
}

/// Replace one non-skip strategy slot in `round`'s pending offer using a
/// single-slot free refresh (`XianMoNpcConfig.refreshCount`, wire type 55).
/// Validated before mutating.
pub fn refresh_pending_slot(
    tables: &XianMoTables,
    state: &mut XianMoState,
    npc: i64,
    character_id: i64,
    round: u32,
    choice_index: usize,
    ctx: &OfferContext<'_>,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<i64> {
    if state.remaining_refresh_count <= 0 {
        return Err(GlobalError::IllegalAction(
            "no xianmo strategy refresh charges remain".into(),
        ));
    }
    let Some(entry) = state.pending_round(round) else {
        return Err(GlobalError::IllegalAction(format!(
            "no pending xianmo offer at round {round}"
        )));
    };
    let &current = entry.pendings.get(choice_index).ok_or_else(|| {
        GlobalError::IllegalAction(format!("xianmo refresh index {choice_index} out of range"))
    })?;
    if is_skip_strategy(current) {
        return Err(GlobalError::IllegalAction(
            "cannot refresh a skip strategy slot".into(),
        ));
    }
    let existing = entry.pendings.clone();
    let eligible: Vec<(i64, i64)> = tables
        .strategies
        .iter()
        .filter(|s| s.visit_eligible_ctx(npc, character_id, ctx) && !existing.contains(&s.id))
        .map(|s| (s.id, s.weight))
        .collect();
    let Some(replacement) = weighted_sample_without_replacement(eligible, 1, rng)
        .into_iter()
        .next()
    else {
        return Err(GlobalError::IllegalAction(
            "no alternative eligible xianmo strategy to refresh into".into(),
        ));
    };
    let entry = state.pending_round_mut(round).expect("pending offer reborrow");
    entry.pendings[choice_index] = replacement;
    state.remaining_refresh_count -= 1;
    Ok(replacement)
}

pub(crate) fn sample_visit_npc(
    tables: &XianMoTables,
    round: u32,
    used: &[i64],
    special_skip: Option<i64>,
    rng: &mut crate::offers::OfferRng,
) -> Option<i64> {
    let eligible: Vec<_> = tables.npcs.iter()
        .filter(|n| n.weight > 0 && n.id != SUAN_NI_NPC_ID
            && special_skip.is_none_or(|skip| n.special_skip == skip)
            && n.min_round <= round && round <= n.max_round && !used.contains(&n.id))
        .map(|n| (n.id, n.weight))
        .collect();
    pick_weighted(&eligible, rng).map(|idx| eligible[idx].0)
}

pub fn sample_schedule(
    tables: &XianMoTables,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<Vec<(i64, u32)>> {
    for _ in 0..64 {
        let r2 = SECOND_VISIT_ROUNDS[rng.below(SECOND_VISIT_ROUNDS.len())];
        let r3_start = r2 + 2;
        let r3 = r3_start + rng.below((MAX_VISIT_ROUND - r3_start + 1) as usize) as u32;
        let rounds = [1u32, r2, r3];
        let mut npcs = Vec::with_capacity(VISITS_PER_MATCH);
        let mut ok = true;
        for &round in &rounds {
            let Some(npc) = sample_visit_npc(tables, round, &npcs, None, rng) else {
                ok = false;
                break;
            };
            npcs.push(npc);
        }
        if ok {
            return Ok(npcs.into_iter().zip(rounds).collect());
        }
    }
    Err(GlobalError::Unmodeled(
        "xianmo schedule sampling exhausted".into(),
    ))
}

/// Offer for one NPC visit: up to 3 distinct strategies from the NPC pool
/// plus the skip (`specialSkip` while suanNi is unused, else the plain NPC
/// id — 92/92 P3 selections).
///
/// Pool gating (270/270 P3 offers + 2,183 S10 ranked games): NPC match,
/// `isAvailable`, sect in `{None, character sect}`, `includeCharacters` /
/// `excludeCharacters` / `excludeSects`, sampled without replacement
/// proportional to `XianMoStrategyConfig.weight`.
pub fn sample_offer(
    tables: &XianMoTables,
    npc: i64,
    character_id: i64,
    suan_ni_used: bool,
    rng: &mut crate::offers::OfferRng,
) -> GlobalResult<Vec<i64>> {
    sample_offer_inner(tables, npc, character_id, suan_ni_used, None, None, rng)
}

/// Whether `id` is a dream-template `GetCardInstant` (description carries
/// `梦境牌`). The 50 available rows (20001..=20061 subset) share the exact
/// template `修为减{countParam}，获得{countParam}张【{otherParams[0]}】；
/// 每次突破境界时，自动提升手牌或卡组中梦境牌的境界。` with
/// `炼化化神期梦境牌时加5生命上限和5换牌机会。` as the refine tail.
pub fn is_dream_instant(tables: &XianMoTables, id: i64) -> bool {
    let Some(row) = tables.strategy(id) else {
        return false;
    };
    row.category == "GetCardInstant"
        && tables
            .desc(id)
            .map(|d| d.contains("梦境牌"))
            .unwrap_or(false)
}

/// Dream grant card at `level`: `base + (level - 1).clamp(0, 4) * 10000`
/// where `base` is `other_params[0]` (the realm-1 id; every dream chain
/// is `base + (level - 1) * 10000` for `level = 1..=5`). Falls back to
/// `base` when the realm card is missing from `CardTable`.
pub fn dream_grant_card(
    row: &XianMoStrategy,
    level: i64,
    cards: Option<&crate::cards::CardTable>,
) -> i64 {
    let base = row.other_params.first().copied().unwrap_or(0);
    let candidate = base + (level - 1).clamp(0, 4) * 10_000;
    match cards {
        Some(table) if !table.contains(candidate) => base,
        _ => candidate,
    }
}

/// Level-1 base id of a `DreamCard` (`noUpgrade == true`): its realm
/// chain is `base + (realm - 1) * 10000`, so
/// `base = card - (realm - 1) * 10000` (unlike `cards::base_id`, which
/// strips the star digit).
pub fn dream_base_id(card_id: i64, realm: i64) -> i64 {
    card_id - (realm - 1) * 10_000
}

pub(crate) fn upgrades_dream_cards(tables: &XianMoTables, state: &XianMoState) -> bool {
    state.held().iter().any(|&id| id == 37001 || is_dream_instant(tables, id))
}

/// With a dream upgrade on breakthrough, every `DreamCard`
/// (`subcategory == 14`) in `hand`/`grid` with `realm < new_level` is
/// promoted to `dream_base_id + (new_level - 1).clamp(0, 4) * 10000`
/// (only when that id exists in `CardTable`). Requires an attached
/// card table; validates before mutating.
pub fn upgrade_dream_cards_on_breakthrough(
    tables: &XianMoTables,
    state: &XianMoState,
    new_level: i64,
    cards: Option<&crate::cards::CardTable>,
    hand: &mut [i64],
    grid: &mut [i64],
) -> GlobalResult<()> {
    if !upgrades_dream_cards(tables, state) {
        return Ok(());
    }
    let Some(table) = cards else {
        return Err(GlobalError::Unmodeled(
            "dream breakthrough upgrade needs an attached card table".into(),
        ));
    };
    let target_offset = (new_level - 1).clamp(0, 4) * 10_000;
    for slice in [hand, grid] {
        for card in slice.iter_mut() {
            if *card == 0 {
                continue;
            }
            let Some(info) = table.get(*card) else {
                continue;
            };
            if info.subcategory != 14 || info.realm >= new_level {
                continue;
            }
            let target = dream_base_id(*card, info.realm) + target_offset;
            if table.contains(target) {
                *card = target;
            }
        }
    }
    Ok(())
}

/// Battle-fixture pass-through: selections (including plain skips) plus the
/// full `tempDatas` map. Battle-claimed but codeless strategies (see
/// `UNMODELED_BATTLE_STRATEGIES`) and strategies with unmodeled match
/// effects (see `UNMODELED_MATCH_EFFECT_STRATEGIES`) fail closed here; the
/// kernel's own gate covers the rest (dead refs -> MissingRule).
pub fn fixture_strategies(state: &XianMoState) -> GlobalResult<(Vec<i64>, BTreeMap<String, i64>)> {
    combat_strategies(state, false)
}

pub(crate) fn combat_strategies(
    state: &XianMoState,
    recorded_board: bool,
) -> GlobalResult<(Vec<i64>, BTreeMap<String, i64>)> {
    let selected: Vec<_> = state.strategies.iter().map(|s| s.selected)
        .filter(|&id| is_public_pick(id)).collect();
    for &id in &selected {
        // Recorded boards already account for the landing. Synthetic
        // inventories need to have executed it themselves.
        let landing_paid = (recorded_board && matches!(id, 34001 | 39001))
            || (id == 34001 && state.transformed_34001)
            || (id == 39001 && state.wanxiang_rotated);
        if !landing_paid && UNMODELED_MATCH_EFFECT_STRATEGIES.contains(&id) {
            return Err(GlobalError::Unmodeled(format!(
                "xianmo strategy {id} match effects are unmodeled"
            )));
        }
        if UNMODELED_BATTLE_STRATEGIES.contains(&id) || id == 26001 {
            return Err(GlobalError::Unmodeled(format!(
                "xianmo strategy {id} claims a battle effect but has no client code"
            )));
        }
    }
    let temp = state
        .temp_datas
        .iter()
        .map(|(k, v)| (k.to_string(), *v))
        .collect();
    Ok((selected, temp))
}

mod actions;
mod fate;
pub mod picker;
mod round;
pub(crate) use round::deliver_scrolls;
mod trait_draws;
mod transforms;
mod use_effects;
pub(crate) use use_effects::{
    breakthrough_shortfall, breakthrough_threshold, stable_breakthrough_open,
    strategy_breakthrough_discount,
};

pub(crate) use actions::{ensure_talent_candidates_with_resonance, foreseen_daoyun};
pub use actions::{
    XianMoSelectOutcome, apply_fumo_grid, apply_select, apply_use, ensure_daoyun_candidates,
    ensure_talent_candidates, replace_with_suan_ni_offer,
};
pub use fate::{apply_fate_pick_effects, apply_23039_breakthrough, fate_pick_needs_infra};
pub use picker::{
    apply_card_pick, apply_picker_use, apply_picker_use_guarded, is_1900_id, is_picker_id,
    open_static_pick,
    PendingXianMoCardPick, PICKER_COOLDOWN_IDS, PICKER_COUNTABLE_IDS, PICKER_EFFEFFECT_IDS,
    PICKER_SELECT_IDS,
};
pub use round::{
    fire_round_start, fire_round_start_in_context, grant_realm_gated_cards,
    normal_effr_counter_value,
};
pub use trait_draws::wuxing_element_index;
pub(crate) use trait_draws::first_grid_element;
pub(crate) use transforms::{apply_post_battle_7011_with_frenzy, transform_34001};
pub use transforms::{
    apply_post_battle_7011, apply_post_battle_7038, apply_transform_active,
    apply_transform_cooldown, apply_8006_round_start, apply_8006_effect_round, is_transform_active_id,
    is_transform_cooldown_id,
};
pub use use_effects::{
    apply_26002_refine_upgrade, apply_breakthrough_hooks_27200831, apply_refine_active_bonuses,
    apply_refine_active_bonuses_for_card, apply_select_sampling_27200831,
    grant_realm_gated_normal_effects, open_30027_pick, op_param, sample_30027_candidates,
    is_26002_qualifying_refine, xianmo_breakthrough_available, xianmo_exp_to_next_breakthrough,
    xianmo_breakthrough_available_with_physique, xianmo_exp_to_next_breakthrough_with_physique,
};

#[cfg(test)]
pub(crate) use actions::check_selectable;
#[cfg(test)]
pub(crate) use round::fire_effect_round;

#[cfg(test)]
mod tests_picker;
#[cfg(test)]
mod tests_wave11;
#[cfg(test)]
mod tests_wave9;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_batch;
#[cfg(test)]
mod tests_batch2;
#[cfg(test)]
mod tests_batch3;
#[cfg(test)]
mod tests_templates;
#[cfg(test)]
mod tests_traits;
#[cfg(test)]
mod tests_use;
