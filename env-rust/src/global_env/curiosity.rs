//! Talent 129 (好奇心) across seasons. The surprise replaces the normal draw.
//! The category odds and cumulative tier weights below are simulation
//! assumptions from the v48 reconstruction, not verified server probabilities.
use crate::cards::{base_id, CardTable, SUBCAT_ARTIFACT, SUBCAT_PET};
use crate::offers::OfferRng;

const ARTIFACT: [&[usize]; 6] = [
    &[],
    &[7388],
    &[5805, 8883],
    &[5144, 7872, 9357],
    &[4771, 7301, 8678, 9573],
    &[4528, 6929, 8236, 9085, 9692],
];
const PET: [&[usize]; 6] = [
    &[],
    &[8093],
    &[6468, 8755],
    &[5659, 7660, 9293],
    &[5293, 7164, 8692, 9684],
    &[5032, 6811, 8264, 9208, 9658],
];

pub(super) fn reward(
    table: &CardTable,
    outgoing: i64,
    level: i64,
    seed: u64,
    guarantee: bool,
) -> i64 {
    if guarantee {
        return 34;
    }
    let mut rng = OfferRng::new(seed);
    let family = base_id(outgoing);
    let roll = rng.below(100);
    if roll >= 90 {
        let (category, thresholds, mut ids) = if roll < 95 {
            (SUBCAT_ARTIFACT, ARTIFACT, table.artifact_ids())
        } else {
            (SUBCAT_PET, PET, table.pet_ids())
        };
        let ceiling = if table
            .get(outgoing)
            .is_some_and(|c| c.subcategory == category)
        {
            level.max(table.realm(outgoing))
        } else {
            level
        };
        let ticket = rng.below(10_000);
        let tier = 1 + thresholds[ceiling.clamp(1, 6) as usize - 1]
            .partition_point(|&cut| ticket >= cut) as i64;
        ids.retain(|&id| base_id(id) != family && table.realm(id) == tier);
        if !ids.is_empty() {
            return ids[rng.below(ids.len())];
        }
    }
    // Also a deterministic fallback for a missing rare bucket in a reduced table.
    if (33..=37).contains(&family) {
        let id = 33 + rng.below(4) as i64;
        return if id >= family { id + 1 } else { id };
    }
    33 + rng.below(5) as i64
}
