use crate::id_hash::BaseIdFlags;
use crate::model::CardDefinition;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CardEffectResolution {
    // / A typed Card_* handler or another explicit behavior arm exists.
    Executable,
    // / The original Card_* body consists only of the audited printed fields.
    VerifiedPrintedFallback,
    RecordOnly,
    Missing,
}

impl CardEffectResolution {
    pub(super) fn executes_printed_follow_ups(self) -> bool {
        matches!(self, Self::Executable | Self::VerifiedPrintedFallback)
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CardEffectCatalog {
    schema_version: u32,
    executable_base_ids: Vec<i64>,
}

static EXECUTABLE_BASE_IDS: OnceLock<BTreeSet<i64>> = OnceLock::new();
static EXECUTABLE_FLAGS: OnceLock<BaseIdFlags> = OnceLock::new();

pub(super) const RECORD_ONLY_CARD_BASE_IDS: &[i64] = &[
    1,
    // Number cards rotate on refine or exchange, never in battle.
    115, 116, 117, 118, 119, 120, 121,
    293,
    // Angle and power adjust the event UI. Both OnExecuted methods return immediately.
    326,
    327,
    9_000_006,
    99_000_006,
];

// Every entry is backed by the current-build Card_* source. The listed class
// (catalog refreshed for the current HF season unlock pass).
// does no more than the printed attack/anima/defense/sword-intent fields (or
// the same random range). Unknown cards must not grow this list just to make a
// replay pass.
pub(super) const VERIFIED_PRINTED_FALLBACK_BASE_IDS: &[i64] = &[
    24, // 瞒天过海：无 Card_24；FallbackCardAction=灵气+防御（TS deceiveHeavenCrossSeaCurrentFallback）
    30, // 符刀•斩怨：无 Card_30；FallbackCardAction=配置攻击（TS talismanBladeGrudgeCurrentFallback）
    145,
    146,
    147,
    148,
    149,
    150,
    367,
    432, // 鼠之力：无 Card_432；CardFactory → FallbackCardAction（灵气、防御）。
    1_000_001,
    1_000_005,
    1_000_007,
    1_000_010,
    1_000_012,
    1_000_013,
    1_000_017,
    1_000_019,
    1_000_031,
    1_000_032,
    1_000_037,
    4_000_006,
    4_000_055,
    6_000_001,
    7_000_055,
    9_000_003,
    9_000_015,
    10_000_029,
    10_000_035,
    11_000_009,
];

// These Card_* bodies predate the split typed modules but still have explicit,
// audited implementations in flow_card_effect_fallback.rs.
#[cfg(test)]
pub(super) const EXPLICIT_FALLBACK_BASE_IDS: &[i64] = &[
    409, 420, 458, 1_000_117, 1_000_118, 4_000_020, 4_000_021, 4_000_023, 4_000_024, 4_000_027, 4_000_028,
    4_000_029, 4_000_032, 4_000_033, 4_000_038, 4_000_039, 4_000_061, 4_000_062, 4_000_068,
    4_000_118, 4_000_119, 10_000_119,
];

fn executable_base_ids() -> &'static BTreeSet<i64> {
    EXECUTABLE_BASE_IDS.get_or_init(|| {
        let catalog: CardEffectCatalog =
            serde_json::from_str(include_str!("../../data/card-effect-catalog.json"))
                .expect("Rust card-effect catalog parses");
        assert_eq!(catalog.schema_version, 1, "Rust card-effect catalog schema");
        let ids = catalog
            .executable_base_ids
            .into_iter()
            .collect::<BTreeSet<_>>();
        assert!(!ids.is_empty(), "Rust card-effect catalog is non-empty");
        ids
    })
}

fn executable_flags() -> &'static BaseIdFlags {
    EXECUTABLE_FLAGS.get_or_init(|| {
        let mut flags = BaseIdFlags::default();
        for &id in executable_base_ids() {
            flags.insert(id, 1);
        }
        flags
    })
}

pub(super) fn resolve_card_effect(card: &CardDefinition, base_id: i64) -> CardEffectResolution {
    let record_only_type = card.card_type.as_ref().is_some_and(|card_type| {
        card_type.name.eq_ignore_ascii_case("refine")
            || card_type.name.eq_ignore_ascii_case("change")
    });
    if record_only_type || RECORD_ONLY_CARD_BASE_IDS.contains(&base_id) {
        CardEffectResolution::RecordOnly
    } else if VERIFIED_PRINTED_FALLBACK_BASE_IDS.contains(&base_id) {
        CardEffectResolution::VerifiedPrintedFallback
    } else if executable_flags().get(base_id) != 0 {
        CardEffectResolution::Executable
    } else {
        CardEffectResolution::Missing
    }
}

#[cfg(test)]
pub(super) fn catalog_executable_base_ids() -> &'static BTreeSet<i64> {
    executable_base_ids()
}
