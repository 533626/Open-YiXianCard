//! Realm (level) thresholds from the original `LevelConfig`.
//!
//! `needExp` is the cumulative exp required to *enter* that level:
//! 筑基 9 / 金丹 21 / 元婴 36 / 化神 55（返虚 75 仅在配置中，对局内最高到化神、不可进入）

use serde::Deserialize;

use crate::global_env::{GlobalError, GlobalResult};

pub const LEVEL_HUA_SHEN: i64 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelInfo {
    pub level: i64,
    pub need_exp: Option<i64>,
    pub base_max_hp: i64,
}

#[derive(Deserialize)]
struct LevelFile {
    records: Vec<LevelRecord>,
}

#[derive(Deserialize)]
struct LevelRecord {
    level: EnumValue,
    #[serde(rename = "needExp", default)]
    need_exp: Option<i64>,
    #[serde(rename = "baseMaxHp", default)]
    base_max_hp: i64,
}

#[derive(Deserialize)]
struct EnumValue {
    value: i64,
}

pub fn load_levels(path: &std::path::Path) -> GlobalResult<Vec<LevelInfo>> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| GlobalError::InvalidConfig(format!("read {}: {e}", path.display())))?;
    let file: LevelFile = serde_json::from_str(&raw)
        .map_err(|e| GlobalError::InvalidConfig(format!("parse LevelConfig: {e}")))?;
    Ok(file
        .records
        .into_iter()
        .map(|r| LevelInfo {
            level: r.level.value,
            need_exp: r.need_exp,
            base_max_hp: r.base_max_hp,
        })
        .collect())
}

/// Cumulative exp required to enter `level` (None at/below level 1 or past cap).
pub fn need_exp_for(level: i64, levels: &[LevelInfo]) -> Option<i64> {
    levels
        .iter()
        .find(|l| l.level == level)
        .and_then(|l| l.need_exp)
}

/// Breakthrough availability by the exp path only (the physique path needs
/// permanent-buff state that is not migrated yet and stays unchecked).
pub fn breakthrough_available(level: i64, exp: i64, levels: &[LevelInfo]) -> bool {
    if level >= LEVEL_HUA_SHEN {
        return false;
    }
    match need_exp_for(level + 1, levels) {
        Some(need) => exp >= need,
        None => false,
    }
}

/// Per-round replace-chance income when entering `next_round`
/// (live-witnessed: R<=9 +3, then +1 per 5 rounds).
pub fn chance_income(next_round: u32) -> i64 {
    3 + i64::from(next_round.saturating_sub(5) / 5)
}

/// Natural draws after finishing `done_round`: (sect draws, career draws).
/// The late-game 4th-card career flip is a fitted probability in the Python
/// stack; here the deterministic base counts are returned.
pub fn natural_draws(done_round: u32, has_career: bool) -> (usize, usize) {
    let late = done_round >= 11;
    ((2 + usize::from(late)), usize::from(has_career))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_match_original_config() {
        let path = crate::tables::fixed_config_dir().join("LevelConfig.json");
        let levels = load_levels(&path).unwrap();
        assert_eq!(need_exp_for(2, &levels), Some(9));
        assert_eq!(need_exp_for(3, &levels), Some(21));
        assert_eq!(need_exp_for(4, &levels), Some(36));
        assert_eq!(need_exp_for(5, &levels), Some(55));
        assert!(breakthrough_available(1, 9, &levels));
        assert!(!breakthrough_available(1, 8, &levels));
        assert!(!breakthrough_available(5, 999, &levels));
        assert_eq!(chance_income(9), 3);
        assert_eq!(chance_income(10), 4);
        assert_eq!(natural_draws(10, true), (2, 1));
        assert_eq!(natural_draws(11, true), (3, 1));
    }
}
