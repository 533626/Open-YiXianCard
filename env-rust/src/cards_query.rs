//! Precompiled O(1) card classification bitflags and declarative pool queries.
//!
//! Computed once at `CardTable::parse` time so hot paths do zero-allocation
//! bitmask checks instead of repeated HashMap lookups, string scans, or ad-hoc
//! ID lists.

use crate::cards::CardInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CardFlags(pub u64);

impl CardFlags {
    pub const EMPTY: Self = Self(0);
    pub const HIDDEN: Self = Self(1 << 0);
    pub const NO_UPGRADE: Self = Self(1 << 1);
    pub const HAS_OWNER: Self = Self(1 << 2);
    pub const LIMITED: Self = Self(1 << 3);
    pub const REFINE_TYPE: Self = Self(1 << 4);
    pub const CHANGE_TYPE: Self = Self(1 << 5);
    pub const TRANSFER: Self = Self(1 << 6);
    pub const GROWTH: Self = Self(1 << 7);
    pub const JIYUAN: Self = Self(1 << 8);
    pub const ARTIFACT: Self = Self(1 << 9);
    pub const PET: Self = Self(1 << 10);
    pub const MISHU: Self = Self(1 << 11);
    pub const BASIC_ATTACK: Self = Self(1 << 12);
    pub const HEART_BLOOD_SWORD: Self = Self(1 << 13);
    pub const UPGRADE_MATERIAL: Self = Self(1 << 14);
    pub const VOUCHER_NO_THIN: Self = Self(1 << 15);
    pub const FIVE_ELEMENTS_JADE: Self = Self(1 << 16);
    pub const JIAOZHU: Self = Self(1 << 17);
    pub const HAS_NEXT_STAR: Self = Self(1 << 18);
    pub const HAND_FUSE_VALID: Self = Self(1 << 19);
    pub const FUSE_GAME_VALID: Self = Self(1 << 20);
    pub const REFINABLE_NORMAL: Self = Self(1 << 21);
    pub const CLEANS_POOL: Self = Self(1 << 22);
    pub const PUBLIC_NON_HIDDEN: Self = Self(1 << 23);

    #[inline(always)]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline(always)]
    pub const fn contains(self, required: Self) -> bool {
        (self.0 & required.0) == required.0
    }

    #[inline(always)]
    pub const fn intersects(self, forbidden: Self) -> bool {
        (self.0 & forbidden.0) != 0
    }
}

/// Explicit stock-accounting contract for card draws and generated offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockMode {
    /// Decrements the seat's active card pool stock.
    DebitPool,
    /// Generates a card from the catalog without debiting pool stock.
    Virtual,
}

/// Declarative, zero-allocation filter for 1-star card catalog queries.
#[derive(Debug, Clone, Copy, Default)]
pub struct CardPoolQuery {
    pub required_flags: CardFlags,
    pub forbidden_flags: CardFlags,
    pub season: Option<i64>,
    pub sect: Option<i64>,
    pub career: Option<i64>,
    pub exact_realm: Option<i64>,
    pub max_realm: Option<i64>,
    pub subcategory: Option<i64>,
}

impl CardPoolQuery {
    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            required_flags: CardFlags::EMPTY,
            forbidden_flags: CardFlags::EMPTY,
            season: None,
            sect: None,
            career: None,
            exact_realm: None,
            max_realm: None,
            subcategory: None,
        }
    }

    #[inline(always)]
    pub const fn require(mut self, flags: CardFlags) -> Self {
        self.required_flags = self.required_flags.union(flags);
        self
    }

    #[inline(always)]
    pub const fn forbid(mut self, flags: CardFlags) -> Self {
        self.forbidden_flags = self.forbidden_flags.union(flags);
        self
    }

    #[inline(always)]
    pub const fn in_season(mut self, season: i64) -> Self {
        self.season = Some(season);
        self
    }

    #[inline(always)]
    pub const fn with_sect(mut self, sect: i64) -> Self {
        self.sect = Some(sect);
        self
    }

    #[inline(always)]
    pub const fn with_career(mut self, career: i64) -> Self {
        self.career = Some(career);
        self
    }

    #[inline(always)]
    pub const fn at_realm(mut self, realm: i64) -> Self {
        self.exact_realm = Some(realm);
        self
    }

    #[inline(always)]
    pub const fn up_to_realm(mut self, realm: i64) -> Self {
        self.max_realm = Some(realm);
        self
    }

    #[inline(always)]
    pub const fn with_subcategory(mut self, subcategory: i64) -> Self {
        self.subcategory = Some(subcategory);
        self
    }

    #[inline(always)]
    pub fn matches(&self, info: &CardInfo) -> bool {
        if !info.flags.contains(self.required_flags) || info.flags.intersects(self.forbidden_flags) {
            return false;
        }
        if let Some(season) = self.season {
            if !info.available_in_season(season) {
                return false;
            }
        }
        if let Some(sect) = self.sect {
            if info.sect != Some(sect) {
                return false;
            }
        }
        if let Some(career) = self.career {
            if info.career != Some(career) {
                return false;
            }
        }
        if let Some(realm) = self.exact_realm {
            if info.realm != realm {
                return false;
            }
        }
        if let Some(max_realm) = self.max_realm {
            if info.realm > max_realm {
                return false;
            }
        }
        if let Some(sub) = self.subcategory {
            if info.subcategory != sub {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::CardTable;
    use std::path::Path;

    fn load_cards() -> CardTable {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../shared/data/original-card-configs.json");
        CardTable::load(&path).expect("load card configs")
    }

    #[test]
    fn precompiled_flags_and_season_mask_match_raw_fields() {
        let table = load_cards();
        assert!(!table.star1_ids().is_empty());
        assert!(table.star1_ids().windows(2).all(|w| w[0] < w[1]));

        for &id in table.star1_ids() {
            let info = table.get(id).expect("star1 id present");
            assert_eq!(info.flags.contains(CardFlags::HIDDEN), info.hidden);
            assert_eq!(info.flags.contains(CardFlags::NO_UPGRADE), info.no_upgrade);
            assert_eq!(
                info.flags.contains(CardFlags::PUBLIC_NON_HIDDEN),
                !info.hidden && info.owner.is_none()
            );
            for season in [0, 3, 9, 10] {
                let raw = match &info.season_mechanics {
                    None => true,
                    Some(v) => v.contains(&season),
                };
                assert_eq!(info.available_in_season(season), raw, "id={id} season={season}");
            }
        }
    }

    #[test]
    fn card_pool_query_matches_equivalent_star1_predicate() {
        let table = load_cards();
        let q = CardPoolQuery::new()
            .require(CardFlags::PUBLIC_NON_HIDDEN)
            .in_season(10)
            .with_sect(1)
            .up_to_realm(3);
        let via_query = table.query_star1(&q);
        let via_pred = table.star1_ids_where(|c| {
            !c.hidden
                && c.owner.is_none()
                && c.available_in_season(10)
                && c.sect == Some(1)
                && c.realm <= 3
        });
        assert!(!via_query.is_empty());
        assert_eq!(via_query, via_pred);
    }
}
