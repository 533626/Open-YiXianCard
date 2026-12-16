//! No-season profile roster from original-game configuration.
//!
//! Source of truth: `CharacterConfig` (24 characters, 4 sects x 6) crossed
//! with careers 1..=7 from `CardConfig.career` gives the 168 profiles.
//! Nothing here is hand-listed; characters are parsed from the config file
//! supplied by the caller.

use serde::Deserialize;

use crate::global_env::{GlobalError, GlobalResult, ProfileId};

pub const CAREER_IDS: [i64; 7] = [1, 2, 3, 4, 5, 6, 7];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterInfo {
    pub character_id: i64,
    pub sect: i64,
    pub opening_talents: Vec<i64>,
}

#[derive(Deserialize)]
struct CharacterFile {
    records: Vec<CharacterRecord>,
}

#[derive(Deserialize)]
struct CharacterRecord {
    id: i64,
    #[serde(default)]
    sect: Option<EnumValue>,
    #[serde(default)]
    talents: Vec<i64>,
}

#[derive(Deserialize)]
struct EnumValue {
    value: i64,
}

pub fn load_characters(path: &std::path::Path) -> GlobalResult<Vec<CharacterInfo>> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| GlobalError::InvalidConfig(format!("read {}: {e}", path.display())))?;
    let file: CharacterFile = serde_json::from_str(&raw)
        .map_err(|e| GlobalError::InvalidConfig(format!("parse CharacterConfig: {e}")))?;
    Ok(file
        .records
        .into_iter()
        .map(|r| CharacterInfo {
            character_id: r.id,
            sect: r.sect.map(|s| s.value).unwrap_or_else(|| r.id / 1_000_000),
            opening_talents: r.talents,
        })
        .collect())
}

/// Every character crossed with every career: 24 x 7 = 168 profiles.
pub fn all_profiles(characters: &[CharacterInfo]) -> GlobalResult<Vec<ProfileId>> {
    let mut out = Vec::with_capacity(characters.len() * CAREER_IDS.len());
    for c in characters {
        for career in CAREER_IDS {
            out.push(ProfileId::new(c.character_id, career)?);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roster_is_168_from_original_config() {
        let path = crate::tables::fixed_config_dir().join("CharacterConfig.json");
        let chars = load_characters(&path).unwrap();
        assert_eq!(chars.len(), 24);
        assert_eq!(all_profiles(&chars).unwrap().len(), 168);
    }
}
