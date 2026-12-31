macro_rules! static_phases {
    ($phase:ident in $table:ident [$($index:literal),+ $(,)?] $body:block) => {
        const _: () = {
            let indices = [$($index),+];
            assert!(indices.len() == $table.len());
            let mut position = 0;
            while position < indices.len() {
                assert!(indices[position] == position);
                position += 1;
            }
        };
        $ (#[allow(unused_assignments)] { let $phase = $table[$index]; $body })+
    };
}

use crate::fixture::{load_fixture_file, BattleFixture};
use crate::model::{CardDefinition, PlayerSide};
use crate::{EngineError, Result};
use std::collections::BTreeMap;
use std::path::Path;

pub use engine_contract::engine_contract_fixture;
pub use hook_trace::{
    trace_replay_fixture_hooks, ReplayHookTrace, ReplayHookTraceChange, ReplayHookTraceStep,
};
pub use turn_end_trace::{
    ReplayTurnEndHookPair, ReplayTurnEndHookReceipt, ReplayTurnEndHookSnapshot,
};

mod action_again;
mod active_mechanisms;
mod api_types;
mod identity;
mod mechanism_state;
pub(crate) use active_mechanisms::ActiveMechanisms;
mod battle_start;
mod resonance_start;
mod body;
mod card_effect_catalog;
mod card_routing;
mod cards_dream_direct;
mod cards_dream_fate;
mod cards_dream_mirage;
mod cards_dream_mirage_direct;
mod cards_mirage_ronghui;
mod cards_missing;
mod cards_qixing;
mod cards_ronghui;
mod cards_ronghui_early;
#[path = "replay/synthetic/cards_synthetic_full_scope_candidates.rs"]
mod cards_synthetic_full_scope_candidates;
#[path = "replay/synthetic/cards_synthetic_oracle_dream_mirage_pilot.rs"]
mod cards_synthetic_oracle_dream_mirage_pilot;
#[path = "replay/synthetic/cards_synthetic_oracle_verified.rs"]
mod cards_synthetic_oracle_verified;
#[path = "replay/synthetic/cards_synthetic_oracle_verified_secret_extreme_remaining.rs"]
mod cards_synthetic_oracle_verified_secret_extreme_remaining;
#[path = "replay/synthetic/cards_synthetic_oracle_verified_secret_misc.rs"]
mod cards_synthetic_oracle_verified_secret_misc;
#[path = "replay/synthetic/cards_synthetic_oracle_verified_secret_sword.rs"]
mod cards_synthetic_oracle_verified_secret_sword;
mod chance_cards;
mod combat;
mod combat_core;
mod combat_core_outcome;
mod combat_core_status;
mod decisions;
mod deck_start;
mod dream_mirage_hooks;
mod effect_invocation;
mod elements;
mod elements_late;
mod engine_contract;
mod error;
mod observation;
mod original_build_profile;
mod original_config;
pub use original_config::original_card_has_hp_gain;
mod xian_mo;
mod xian_mo_310xx;
mod xian_mo_play;
#[cfg(test)]
#[path = "replay/testkit/tests_refine_products.rs"]
mod tests_refine_products;
pub use observation::{
    ReplayAttackSegment, ReplayDetailEntry, ReplayDetailedEvent, ReplayDetailedRun,
    ReplayDetailedSideState, ReplayDetailedStep, ReplayHookCategory, ReplayMutationKind,
    ReplayMutationReceipt, ReplayQueuedCard,
};

#[path = "replay/deck_index.rs"]
mod deck_index;
mod fate_strategy;
mod fate_strategy_elements;

mod flow;
mod flow_card_effect;
mod flow_card_effect_fallback;
mod flow_card_effect_primary;
mod flow_initialization;
mod flow_support;
mod flow_turns;
mod formations;
mod hexagram_cards;
mod hook_trace;
mod life_settle;
mod mechanic_cards_extra;
mod player;
mod player_mutations;
mod resources;
mod resources_extra;
mod snapshot;
mod machine_buffs;
mod state_impl;
mod support;
pub(crate) use support::normalize_base_id;
mod swords;
#[cfg(test)]
#[path = "replay/testkit/test_support.rs"]
mod test_support;
#[cfg(test)]
#[path = "replay/testkit/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "replay/testkit/tests_action_again.rs"]
mod tests_action_again;
#[cfg(test)]
#[path = "replay/testkit/tests_actual_damage_carry.rs"]
mod tests_actual_damage_carry;
#[cfg(test)]
#[path = "replay/testkit/tests_body.rs"]
mod tests_body;
#[cfg(test)]
#[path = "replay/testkit/tests_build_2026_07.rs"]
mod tests_build_2026_07;
#[cfg(test)]
#[path = "replay/testkit/tests_build_2026_08.rs"]
mod tests_build_2026_08;
#[cfg(test)]
#[path = "replay/testkit/tests_build_2026_08_oracle_batch_027.rs"]
mod tests_build_2026_08_oracle_batch_027;
#[cfg(test)]
#[path = "replay/testkit/tests_build_2026_09_season.rs"]
mod tests_build_2026_09_season;
#[cfg(test)]
#[path = "replay/testkit/tests_build_2026_10_rotation.rs"]
mod tests_build_2026_10_rotation;
#[cfg(test)]
#[path = "replay/testkit/tests_build_26477585.rs"]
mod tests_build_26477585;
#[cfg(test)]
#[path = "replay/testkit/tests_calamity_skip_mask.rs"]
mod tests_calamity_skip_mask;
#[cfg(test)]
#[path = "replay/testkit/tests_card19_fate387.rs"]
mod tests_card19_fate387;
#[cfg(test)]
#[path = "replay/testkit/tests_card9_hand_segments.rs"]
mod tests_card9_hand_segments;
#[cfg(test)]
#[path = "replay/testkit/tests_card_execution_lifecycle.rs"]
mod tests_card_execution_lifecycle;
#[cfg(test)]
#[path = "replay/testkit/tests_chance.rs"]
mod tests_chance;
#[cfg(test)]
#[path = "replay/testkit/tests_damage.rs"]
mod tests_damage;
#[cfg(test)]
#[path = "replay/testkit/tests_data_driven.rs"]
mod tests_data_driven;
#[cfg(test)]
#[path = "replay/testkit/tests_dream_five_elements_spike.rs"]
mod tests_dream_five_elements_spike;
#[cfg(test)]
#[path = "replay/testkit/tests_fate_strategy.rs"]
mod tests_fate_strategy;
#[cfg(test)]
#[path = "replay/testkit/tests_fate_strategy_batch_009.rs"]
mod tests_fate_strategy_batch_009;
#[cfg(test)]
#[path = "replay/testkit/tests_battle_interactions.rs"]
mod tests_battle_interactions;
#[cfg(test)]
#[path = "replay/testkit/tests_hold.rs"]
mod tests_hold;
#[cfg(test)]
#[path = "replay/testkit/tests_life_settle.rs"]
mod tests_life_settle;
#[cfg(test)]
#[path = "replay/testkit/tests_ranked_server.rs"]
mod tests_ranked_server;
#[cfg(test)]
#[path = "replay/testkit/tests_resonance_start.rs"]
mod tests_resonance_start;
#[cfg(test)]
#[path = "replay/testkit/tests_original_grants.rs"]
mod tests_original_grants;
#[cfg(test)]
#[path = "replay/testkit/tests_percent_roll_decisions.rs"]
mod tests_percent_roll_decisions;
#[cfg(test)]
#[path = "replay/testkit/tests_player.rs"]
mod tests_player;
#[cfg(test)]
#[path = "replay/testkit/tests_random_range_decisions.rs"]
mod tests_random_range_decisions;
#[cfg(test)]
#[path = "replay/testkit/tests_resource_mutation_contract.rs"]
mod tests_resource_mutation_contract;
#[cfg(test)]
#[path = "replay/testkit/tests_star_cards.rs"]
mod tests_star_cards;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_decisions.rs"]
mod tests_synthetic_decisions;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_full_scope_candidates.rs"]
mod tests_synthetic_full_scope_candidates;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_oracle_dream_mirage_pilot.rs"]
mod tests_synthetic_oracle_dream_mirage_pilot;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_oracle_verified.rs"]
mod tests_synthetic_oracle_verified;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_oracle_verified_secret_extreme_remaining.rs"]
mod tests_synthetic_oracle_verified_secret_extreme_remaining;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_oracle_verified_secret_misc.rs"]
mod tests_synthetic_oracle_verified_secret_misc;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_oracle_verified_secret_sword.rs"]
mod tests_synthetic_oracle_verified_secret_sword;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_oracle_wave011.rs"]
mod tests_synthetic_oracle_wave011;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_oracle_wave012.rs"]
mod tests_synthetic_oracle_wave012;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_oracle_wave013.rs"]
mod tests_synthetic_oracle_wave013;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_oracle_wave014.rs"]
mod tests_synthetic_oracle_wave014;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_oracle_waves015_017.rs"]
mod tests_synthetic_oracle_waves015_017;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_oracle_waves018_019.rs"]
mod tests_synthetic_oracle_waves018_019;
#[cfg(test)]
#[path = "replay/testkit/tests_synthetic_oracle_waves020_021.rs"]
mod tests_synthetic_oracle_waves020_021;
#[cfg(test)]
#[path = "replay/testkit/tests_talent_batch_010.rs"]
mod tests_talent_batch_010;
#[cfg(test)]
#[path = "replay/testkit/tests_talent_resource.rs"]
mod tests_talent_resource;
#[cfg(test)]
#[path = "replay/testkit/tests_turn_action_lifecycle.rs"]
mod tests_turn_action_lifecycle;
mod turn_end_trace;
mod types;
pub mod wire;

pub use api_types::{
    BattleEndIntents, ReplayEvaluationRun, ReplayRun, ReplaySummary, ReplayTerminationCause,
    CardRewards, ReplayFrameRun, SideEndIntents,
};
pub use decisions::{
    ReplayDecisionDomain, ReplayDecisionEvent, ReplayDecisionIntegerRange, ReplayDecisionKind,
    ReplayDecisionProvider,
};
pub use error::BattleError;
pub use life_settle::LifeSettleDetail;
pub(crate) use state_impl::ReplayState;
pub use types::*;

const DEFAULT_MAX_ACTOR_TURNS: i64 = 64;
const BASIC_ATTACK_ID: i64 = 0;
const BASIC_ATTACK_DAMAGE: i64 = 3;
const CARD_TYPE_CONSUME: i64 = 1;
const CARD_TYPE_REFINE: i64 = 2;
const CARD_TYPE_SUSTAIN: i64 = 3;
const CARD_TYPE_CHANGE: i64 = 4;
const PERMANENT_PHYSIQUE_KEY: &str = "10023";

#[derive(Debug, Clone, Default)]
pub(crate) struct ReplayPlayer {
    identity: identity::RuntimeIdentity,
    core: ReplayCoreVitals,
    sword: mechanism_state::MechanismState<ReplaySwordState>,
    elements: mechanism_state::MechanismState<ReplayElementState>,
    formations: mechanism_state::MechanismState<ReplayFormationState>,
    beng: mechanism_state::MechanismState<ReplayBengQuanState>,
    music: mechanism_state::MechanismState<ReplayMusicState>,
    astrology: mechanism_state::MechanismState<ReplayAstrologyState>,
    status: ReplayStatusState,
    hp_mutation: ReplayHpMutationState,
    fate: mechanism_state::MechanismState<ReplayFateTalentState>,
    chance: mechanism_state::MechanismState<ReplayChanceState>,
    dream_mirage: mechanism_state::MechanismState<ReplayDreamMirageState>,
    mirage_ronghui: mechanism_state::MechanismState<ReplayMirageRonghuiState>,
    ronghui: mechanism_state::MechanismState<ReplayRonghuiState>,
    turn: ReplayTurnState,
    deck: ReplayDeckState,
    hand_card_count: i64,
    prevention: ReplayPreventionState,
}

#[derive(Debug, Clone, Default)]
struct RuntimeIds {
    values: Vec<i64>,
    mask: [u64; 8],
    high_id_filter: u64,
}

impl RuntimeIds {
    #[inline(always)]
    fn contains(&self, id: &i64) -> bool {
        let index = *id as u64;
        if index < 512 {
            self.mask[index as usize / 64] & (1 << (index % 64)) != 0
        } else {
            self.high_id_filter & (1 << (index % 64)) != 0 && self.values.contains(id)
        }
    }

    #[cfg(test)]
    fn clear(&mut self) {
        self.values.clear();
        self.mask = [0; 8];
        self.high_id_filter = 0;
    }
    #[cfg(test)]
    fn extend(&mut self, values: impl IntoIterator<Item = i64>) {
        for id in values {
            self.push(id);
        }
    }

    #[cfg(test)]
    fn push(&mut self, id: i64) {
        if (0..512).contains(&id) {
            self.mask[id as usize / 64] |= 1 << (id % 64);
        } else {
            self.high_id_filter |= 1 << (id as u64 % 64);
        }
        self.values.push(id);
    }
}
impl From<Vec<i64>> for RuntimeIds {
    fn from(values: Vec<i64>) -> Self {
        let mut mask = [0; 8];
        let mut high_id_filter = 0;
        for &id in &values {
            if (0..512).contains(&id) {
                mask[id as usize / 64] |= 1 << (id % 64);
            } else {
                high_id_filter |= 1 << (id as u64 % 64);
            }
        }
        Self {
            values,
            mask,
            high_id_filter,
        }
    }
}
impl std::ops::Deref for RuntimeIds {
    type Target = [i64];
    fn deref(&self) -> &[i64] {
        &self.values
    }
}
impl<'a> IntoIterator for &'a RuntimeIds {
    type Item = &'a i64;
    type IntoIter = std::slice::Iter<'a, i64>;
    fn into_iter(self) -> Self::IntoIter {
        self.values.iter()
    }
}

#[derive(Debug, Clone, Default)]
struct ReplayPlayerIdentity {
    level: i64,
    character_id: Option<i64>,
    fate_strategies: RuntimeIds,
    fate_strategy_temp_datas: BTreeMap<String, i64>,
    xian_mo_strategies: RuntimeIds,
    xian_mo_temp_datas: BTreeMap<String, i64>,
    xian_mo_temp_arr_datas: BTreeMap<String, Vec<i64>>,
    talents: RuntimeIds,
    // / Card_19.UpdateCardInfo reads the copying actor's talentTempDatas[92].
    sword_forging_attack: i64,
    // / Card_19.UpdateCardFace (27200831) reads permanentBuffTempDatas[20088].
    permanent_attack_bonus: i64,
    current_sword_forging_attack: i64,
    current_permanent_attack_bonus: i64,
    talent_resonance_id: Option<i64>,
    talent_resonance_temp_flags: Vec<i64>,
    ke_yin_card_ids: Vec<i64>,
    last_round_exp: i64,
    last_round_life: i64,
    talent_199_card_ids: Vec<i64>,
}

#[derive(Debug, Clone, Default)]
struct ReplayCoreVitals {
    hp: i64,
    max_hp: i64,
    // ZhanDouKaiShiShengMing：战斗开始时的当前生命（Card_483 读取）。
    battle_start_hp_snapshot: i64,
    // DanCiShiQuZuiGaoShengMing：单次 ModifyHp 失去生命的最高值（Card_485 读取）。
    largest_single_hp_loss: i64,
    temp_life: i64,
    defense: i64,
    anima: i64,
    guard: i64,
    temporary_guard: i64,
    attack_bonus: i64,
    physique: i64,
    physique_limit: i64,
    lost_max_hp_count: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ReplaySwordState {
    sword_intent: i64,
    pending_sword_intent_outside_card: i64,
    sword_energy: i64,
    sharpness: i64,
    metal_ring: i64,
    cloud_chain: i64,
    cloud_sea: i64,
    cloud_sword_soft_heart: i64,
    cloud_sword_heart: i64,
    frenzy_dragon_swallows_cloud: i64,
    frenzy_sword: i64,
    frenzy_sword_zero: i64,
    upgrade_next_frenzy_sword: i64,
    sword_formation_count: i64,
    hundred_bird_spirit_sword_art: i64,
    hundred_bird_trailing_shadow_art: i64,
    hundred_beast_spirit_sword_formation: i64,
    hundred_beast_spirit_sword_formation_triggered: bool,
    water_month_sword_formation: i64,
    sword_intent_circulation: i64,
    dark_void_sword_formation_art: i64,
    spirit_sword_mindset: i64,
    cloud_step: i64,
    frenzy_sword_double_effect: i64,
    ling_wu_card_base_ids: Vec<i64>,
    cloud_sword_heaven_cycle: i64,
    all_cards_as_cloud_sword: i64,
    frenzy_sword_cloud_gathering: i64,
    all_purpose_sword: i64,
    all_purpose_sword_effective_count: i64,
    next_card_as_cloud_sword: i64,
    next_cards_as_frenzy_sword: i64,
    next_cards_as_frenzy_sword_effective_count: i64,
    yun_jian_mao_ying: i64,
    chain_sword_temporary_cursor: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ReplayElementState {
    water_momentum: i64,
    water_formation: i64,
    metal_formation: i64,
    earth_formation: i64,
    fire_formation: i64,
    spring_flow: i64,
    water_stealth: i64,
    metal_iron_bone: i64,
    xian_mo_ji_qu_xue: i64,
    swift_burn_seal: i64,
    metal_cauldron_drop: i64,
    no_sharpness_for_attack: i64,
    water_blade_seal: i64,
    earth_cliff_counter: i64,
    earth_eight_wastes: i64,
    dream_two_polarity_defense: i64,
    dream_two_polarity_hp: i64,
    primordial_infinity_formation: i64,
    five_elements_marrow_art: i64,
    wood_array: i64,
    wood_healing_formation: i64,
    wood_spirit_all_growth: i64,
    wood_spirit_all_growth_attack: i64,
    wood_thorn: i64,
    wood_scattered_branches: i64,
    attack_life_drain: i64,
    activated_metal: i64,
    activated_water: i64,
    activated_wood: i64,
    activated_fire: i64,
    activated_earth: i64,
    next_card_activate_element: i64,
    seal_suppressing_mindset: i64,
    water_momentum_gain_count: i64,
    five_elements_gourd: i64,
    activated_elements: Vec<Element>,
    last_element: Option<Element>,
    used_water_spirit_card: i64,
    long_ma_spirit: i64,
    synthetic_ding_feng_bo_candidate: i64,
    zhu_chen_bu: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ReplayFormationState {
    turtle_formation: i64,
    turtle_formation_defense: i64,
    hard_branch_bamboo: i64,
    hard_branch_bamboo_defense_per_damage: i64,
    forge_bone_attacks: i64,
    forge_bone_attack_bonus: i64,
    fortune_avoid_misfortune: i64,
    fortune_avoid_misfortune_defense: i64,
    fortune_avoid_misfortune_healing: i64,
    shatter_formation: i64,
    shatter_formation_bonus: i64,
    thunder_formation: i64,
    thunder_formation_damage: i64,
    evil_gu_formation: i64,
    evil_gu_formation_value: i64,
    spirit_gathering_formation: i64,
    spirit_gathering_formation_value: i64,
    heaven_cycle_sword_formation: i64,
    heaven_cycle_sword_formation_damage: i64,
    heaven_force_formation: i64,
    flower_maze_formation: i64,
    flower_maze_drain: i64,
    immovable_formation: i64,
    immovable_formation_value: i64,
    eight_gates_formation: i64,
    eight_gates_formation_damage: i64,
    array_echo_persistent_card: i64,
    body_observation: i64,
    soul_injury_curse_formation: i64,
    six_yao_formation: i64,
    spirit_formation_echo: i64,
    spirit_formation_echo_triggered: bool,
    xian_mo_30014_echo: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ReplayBengQuanState {
    next_beng_quan_hp_cost_damage: i64,
    beng_quan_double_shadow: i64,
    momentum: i64,
    momentum_limit: i64,
    pending_momentum_bonus: i64,
    momentum_multiplier: i64,
    momentum_gain_agility_triggered: i64,
    beng_quan_cun_jin: i64,
    beng_quan_bounce: i64,
    beng_quan_chan: i64,
    beng_quan_han: i64,
    beng_quan_flash_agility: i64,
    beng_quan_chuo: i64,
    consumed_beng_quan_chuo: i64,
    beng_quan_defense: i64,
    beng_quan_tu: i64,
    beng_quan_meridian: i64,
    beng_quan_startled_touch: i64,
    triggered_startled_touch: i64,
    beng_quan_return_profound: i64,
    beng_tian_step: i64,
    beng_mei_mindset: i64,
    momentum_before_attack: i64,
    unceasing_momentum: i64,
    return_to_simplicity: i64,
    dream_beng_quan_chain: i64,
    triggered_dream_beng_quan_chain: i64,
    beng_quan_fu_hu: i64,
    triggered_beng_quan_fu_hu: i64,
    beng_quan_fei_zhou: i64,
    quan_stance: i64,
    gun_stance: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ReplayMusicState {
    music_cards_played: i64,
    immortal_binding_tune: i64,
    immortal_binding_vine: i64,
    devouring_ancient_vine: i64,
    illusory_tune: i64,
    heartbreak_tune: i64,
    wild_dance_tune: i64,
    rejuvenation_tune: i64,
    xiaoyao_tune: i64,
    xiaoyao_xin_fa_bonus: i64,
    xiaoyao_guqin: i64,
    chaotic_mind_tune: i64,
    compassionate_tune: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ReplayAstrologyState {
    hexagram: i64,
    lost_hexagram: i64,
    hexagram_effective_count: i64,
    ling_gua_art: i64,
    star_power: i64,
    star_moon_fan: i64,
    anima_to_star_power: i64,
    pending_anima_hexagram: bool,
    star_chess_break: i64,
    infinite_hexagram_plate: i64,
    all_goes_well: i64,
    star_erosion: i64,
    thunder_mindset: i64,
    dream_thunder_hexagram: i64,
    dream_thunder_round_limit: i64,
    zi_mang_xing_bao: i64,
    lei_shan_er_du: i64,
    ling_yuan_wai_fang: i64,
    star_slots: StarSlots,
}

#[derive(Clone, Copy, Default)]
pub(super) struct StarSlots {
    slots: [usize; 8],
    len: u8,
}

impl StarSlots {
    #[inline]
    pub(super) const fn initial() -> Self {
        Self {
            slots: [2, 5, 0, 0, 0, 0, 0, 0],
            len: 2,
        }
    }

    #[inline]
    pub(super) fn push(&mut self, slot: usize) {
        let idx = self.len as usize;
        if idx < self.slots.len() {
            self.slots[idx] = slot;
            self.len += 1;
        }
    }

    #[cfg(test)]
    #[inline]
    pub(super) fn clear(&mut self) {
        self.len = 0;
    }
}

impl std::ops::Deref for StarSlots {
    type Target = [usize];
    #[inline]
    fn deref(&self) -> &[usize] {
        &self.slots[..self.len as usize]
    }
}

impl std::ops::DerefMut for StarSlots {
    #[inline]
    fn deref_mut(&mut self) -> &mut [usize] {
        &mut self.slots[..self.len as usize]
    }
}

impl PartialEq for StarSlots {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl Eq for StarSlots {}

impl PartialEq<Vec<usize>> for StarSlots {
    #[inline]
    fn eq(&self, other: &Vec<usize>) -> bool {
        **self == other[..]
    }
}

impl From<Vec<usize>> for StarSlots {
    fn from(v: Vec<usize>) -> Self {
        let mut out = Self::default();
        for slot in v {
            out.push(slot);
        }
        out
    }
}

impl FromIterator<usize> for StarSlots {
    fn from_iter<T: IntoIterator<Item = usize>>(iter: T) -> Self {
        let mut out = Self::default();
        for slot in iter {
            out.push(slot);
        }
        out
    }
}

impl std::fmt::Debug for StarSlots {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&**self, f)
    }
}

#[derive(Debug, Clone, Default)]
struct ReplayStatusState {
    external_injury: i64,
    internal_injury: i64,
    transient_internal_injury: i64,
    flame_heart_urging: i64,
    recovery: i64,
    meditation: i64,
    min_night: i64,
    mystic_soul: i64,
    weakness: i64,
    attack_reduction: i64,
    cannot_act: i64,
    flaw: i64,
    drunken_fist_stance: i64,
    drunken_leisure: i64,
    entangle: i64,
    yin_fu: i64,
    yin_fu_jue_zhen: i64,
    back_solitude: i64,
    strike_void: i64,
    blood_calamity: i64,
    lone_night_wolf: i64,
    leaf_pluck_flying_leaf: i64,
    leaf_blade_flower: i64,
    poison_immunity: i64,
    lost_mind: i64,
}

#[derive(Debug, Clone, Default)]
struct ReplayHpMutationState {
    add_hp_count: i64,
    no_hp_loss_before_next_turn: i64,
    appetite: i64,
    red_date_zongzi: i64,
    egg_yolk_zongzi: i64,
    immortal_egg_yolk_zongzi: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ReplayFateTalentState {
    quiet_mindset: i64,
    reflect_mindset: i64,
    graft_flowers_to_tree: i64,
    paint_finishing_touch: i64,
    generating_interaction_upgrade: i64,
    next_wood_upgrades: i64,
    tide: i64,
    spirit_gathering_mindset: i64,
    swift_sword_shadow: i64,
    mirror_shadow: i64,
    roaming_dragon_triggered: i64,
    five_elements_gathering_triggered: i64,
    half_anima: i64,
    mystic_heart_enter_profound: i64,
    dismantle_move: i64,
    dismantle_move_reflect: i64,
    all_things_inauspicious: i64,
    attached_anima_base_id: i64,
    last_stand_intent: i64,
    last_stand_unyielding: i64,
    flame_soul_return: i64,
    fire_phoenix_revive_hp: i64,
    qi_xing_jie_ming: i64,
    jie_quan_shi: i64,
    tian_yan_feng_ling_duan_qu: i64,
    next_anima_gain_bonus: i64,
    dragon_first_attack_stealth: i64,
    normal_attack_copy_previous: i64,
    normal_attack_guard_and_exhaust: i64,
    normal_attack_bonus_and_exhaust: i64,
    next_damage_internal_injury: i64,
    next_card_downgrade: i64,
    xian_mo_13006_triggered: i64,
    xian_mo_5011_pending_pu_gong: i64,
    xian_mo_5012_triggered: bool,
    xian_mo_5013_triggered: i64,
    xian_mo_5014_triggered: i64,
    xian_mo_33003_triggered: i64,
    xian_mo_33008_triggered: i64,
    xian_mo_30017_revive: i64,
    xian_mo_30025_chai_zhao: i64,
    xian_mo_31003_triggered: i64,
    xian_mo_31020_triggered: i64,
    xian_mo_31023_triggered: i64,
    xian_mo_31024_triggered: i64,
    xian_mo_31026_triggered: i64,
    xian_mo_31034_extra_actions: i64,
    xian_mo_31015_pending: i64,
    // / Card_486 魔剑•须臾 的后招临时升级标记（BuffType
    // / XiaZhangPaiLinShiShengJi）层数；下一张牌执行前消费（见取牌边界升级）。
    next_card_temporary_upgrade: i64,
    // / Card_488 魔剑•追魂 发放的魔剑追魂（BuffType 833）层数。
    mo_jian_zui_hun: i64,
    mo_jian_used_count: i64,
    // / Card_1000117 极•剑挡 首次使用标记（BuffType.JiJianDangYiChuFa = 880）。
    ji_jian_dang_triggered: i64,
    // / Card_475 云剑•百鸟 的持续标记（BuffType YunJianBaiNiao）：此后每次
    // / 正向加灵气时对对方追加 Damage（animaDelta × 该层数）。
    yun_jian_bai_niao: i64,
    // / Card_458 逍遥心法 的持续标记（BuffType XiaoYaoXinFa）：每次再次
    // / 行动后把该值累加进普通攻击加成（XiaoYaoXinFaJiaGong）。
    xiaoyao_xin_fa: i64,
    xian_mo_11003_wuxing_upgrades: i64,
    xian_mo_7110_upgrades: u8,
    skip_hp_deltas: Vec<i64>,
    cu_ju_fei_xi: i64,
    wu_you_ling_niang: i64,
    wu_jing_gua_yan: i64,
    xing_yuan: i64,
    fate_cycle: i64,
    fate_cycle_slots: [i64; 2],
    plum_blossom_twice: i64,
    qi_xing_lian_zhu: i64,
    // / Card_4000104 星弈•连 BuffType.XingYiLian 778.
    xing_yi_lian: i64,
    yellow_bird_behind: i64,
    reverse_card_direction: i64,
    sword_formation_guard: i64,
    next_rear_move_bypass: i64,
    used_rear_move_check: i64,
    rear_move_succeeded: bool,
    exorcism: i64,
    xian_guo_bao_zong: i64,
    heavenly_secret_reverse: i64,
    vitality_bloom: i64,
    first_strike: i64,
    mirage_vitality_bloom: i64,
    mirage_vitality_bloom_heal: i64,
    fortune_seek_auspicious: i64,
    fortune_seek_auspicious_damage: i64,
    ice_snow_lotus: i64,
    leaf_shield_flower: i64,
    sheng_qi_ling_ren: i64,
    wild_ferry_seal: i64,
    yan_qi: i64,
    feng_ling_zhan_yi: i64,
    chan_xin_ju_ling_triggered: i64,
    hot_blood_to_qi_triggered: i64,
    vermilion_bird_tear: i64,
    resonance_mystic_heart_enter_profound: i64,
    instant_shadow_strike: i64,
    ke_yin_jing_lei: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ReplayChanceState {
    cannot_revive: i64,
    po_kong_diao: i64,
    an_xing_bian_fu: i64,
    di_xuan_gui: i64,
    jin_mao_shu: i64,
    qi_cai_ling_he: i64,
    tun_tian_chi_yan_shou: i64,
    shi_xu_ling_shou: i64,
    pang_xian_li: i64,
    ying_xiao_tu: i64,
    you_ming_xu_hun_quan: i64,
    san_wei_huan: i64,
    san_wei_huan_replace: i64,
    card_rewards: CardRewards,
    huan_yu_ying_copy_guard: i64,
    repeated_settle_plays: Vec<(i64, i64)>,
    exhausted_slots: Vec<(usize, i64)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ReplayDreamMirageState {
    dream_unmoving_formation: i64,
    dream_dance_countdown: i64,
    dream_flying_cloud_pill: i64,
    dream_great_return_pill: i64,
    dream_tune_immunity: i64,
    dream_extra_action_lock: i64,
    half_anima_gain: i64,
    cannot_gain_defense: i64,
    calamity_skip_mask: i64,
    total_anima_gained: i64,
    cloud_sword_used_count: i64,
    sword_used_count: i64,
    formation_used_count: i64,
    anima_gain_defense: i64,
    sword_intent_gain_defense: i64,
    turn_start_defense: i64,
    cloud_sea_on_formation: i64,
    sword_energy_on_sword: i64,
    double_next_sword_intent_and_attack_bonus: i64,
    healing_turn_end_frenzy: i64,
    rear_move_card_used_count: i64,
    dream_reflection: i64,
    dream_star_board: i64,
    dream_star_board_low_realm: i64,
    snake_shadow: i64,
    snake_card_used_count: i64,
    withered_tree_used_count: i64,
    action_again_sharpness: i64,
    temporary_water_double: i64,
    unconditional_five_elements: i64,
    total_actual_damage: i64,
    attack_bonus_to_thorns: i64,
    lost_max_hp_event_count: i64,
    total_sharpness_gained: i64,
    total_water_momentum_gained: i64,
    dream_cliff: i64,
    five_elements_marrow: i64,
    five_elements_marrow_infinite: i64,
    consume_next_card: i64,
    dream_fire_formation: i64,
    used_five_elements_count: i64,
    dream_mystic_footwork: i64,
    dream_mystic_footwork_high: i64,
    defense_ledger: i64,
    total_momentum_gained: i64,
    flat_momentum_attack: i64,
    momentum_before_every_attack: i64,
    next_hp_cost_refund: i64,
    next_hp_gain_defense: i64,
    hp_gain_defense: i64,
    next_beng_quan_additional_attack: i64,
    next_beng_quan_physique: i64,
    dream_forge_fist: i64,
    defense_gain_damage_low: i64,
    dream_defense_gain_damage: i64,
    flowing_merciless: i64,
    star_shift: i64,
    star_shift_attack: i64,
    repeat_next_fire_or_earth: i64,
    extra_water_momentum_turn_end: i64,
    return_sharpness: i64,
    excess_physique_hp: i64,
    excess_physique_damage: i64,
    spirit_cat_cloud: i64,
    dragon_extra_action_immunity: i64,

    hp_gain_event_count: i64,
    defense_gain_event_count: i64,
    sharpness_gain_event_count: i64,

    dream_star_board_triggered: i64,
    temporary_water_ledger: i64,
    temporary_anima_ledger: i64,
    dream_forge_fist_consumed: i64,
    dream_defense_gain_damage_guard: i64,
    turn_hp_gained: i64,
    dream_mystic_footwork_blocked: i64,
    dream_mystic_footwork_triggered: i64,
    next_beng_quan_additional_attack_triggered: i64,
    action_again_limit: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ReplayMirageRonghuiState {
    mirage_anima_attack_cards: i64,
    mirage_internal_injury_amplifier_turns: i64,
    mirage_sword_intent_refund: i64,
    mirage_sharpness_conversion_turns: i64,
    mirage_healing_conversion_turns: i64,
    mirage_water_defense_cap: i64,
    mirage_water_defense_uncapped: i64,
    internal_injury_extra_triggers: i64,
    ordinary_sword_action_again_cards: i64,
    infinity_plate: i64,
    six_yao_fan_damage: i64,
    counter_element_anima: i64,
    counter_element_defense: i64,
    molten_ring: i64,
    first_hp_loss_reward: i64,
    first_hp_loss_reward_triggered: i64,
    crash_fist_star_seize: i64,
    crash_fist_star_seize_consumed: i64,
    bilateral_turn_end_growth: i64,
    bilateral_turn_end_loss: i64,
    hp_loss_attack_bonus_charges: i64,
    last_turn_start_hp: i64,
    this_turn_start_hp: i64,
    nine_heavens_revive: i64,
    double_hp_at_turn_start: i64,
    temporary_copy_depth: i64,
    action_again_ignores_binding: i64,
    five_elements_cards_used: i64,
    cannot_gain_hp: i64,
    pan_gu_fu: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ReplayRonghuiState {
    five_emperors_upgrade: i64,
    alchemy_pot: i64,
    earth_fiend_defense: i64,
    spirit_sparrow_behind: i64,
    yellow_bird_cost_reduction: i64,
    thunder_tune: i64,
    two_polarity_vajra: i64,
    two_polarity_anima_multiplier: i64,
    two_polarity_hexagram_multiplier: i64,
    star_chess_jump: i64,
    all_cards_action_again: i64,
    momentum_formation: i64,
    free_and_easy_tune: i64,
    reverse_gu_attack: i64,
    snow_lotus_mirror: i64,
    fu_xi_copy_guard: i64,
    dong_huang_copy_guard: i64,
    five_elements_dream_copy_guard: i64,
    five_elements_bottle_card_id: i64,
    ling_xuan_bu_xi: i64,
    tian_sui_ni_ke_jue: i64,
    fu_yun_lian_huan_bu: i64,
}

#[derive(Debug, Clone, Default)]
struct ReplayTurnState {
    lost_defense_count: i64,
    turn_attack_segments: i64,
    next_turn_defense: i64,
    spirit_control_anima_gain_defense: i64,
    spirit_control_anima_loss_defense: i64,
    attack_applies_internal_injury_turns: i64,
    wood_spring_turns: i64,
    blood_shadow: i64,
    hp_cost_cards_used: i64,
    used_card_count: i64,
    adaptation: i64,
    ignore_defense_attacks: i64,
    ignore_guard_attacks: i64,
    ignore_weakness_attacks: i64,
    ignore_attack_reduction: bool,
    next_attack_shatter_defense: i64,
    attack_segments_performed: i64,
    battle_attack_segments_total: i64,
    extra_actions: i64,
    agility: i64,
    action_again_count: i64,
    action_again_blocked_turns: i64,
    successful_action_again_total: i64,
    own_turn_count: i64,
    keyin_shan_feng: i64,
    wind_spirit_body_forge_count: i64,
    battle_physique_gain_count: i64,
    lose_hp_count: i64,
    lose_hp_times_count: i64,
    // ActualDamage(302)/WoundedCount(303) 持久计数：原版在攻击者身上跨卡。
    // 跨回合累计（BattleCharacter-10861 累加；CardActionBase.cs:
    // 4743-4745 该攻击者自己出牌完成时转入 JiLuZongJiShangZhi(644) 并清零
    // 302/303）。回合末攻击（fate 137 凝水化刃）等无 invocation 帧的路径
    // 也计入，玫刺(7000027) 等卡在自身攻击后读到的值 = 残留 + 本卡。
    actual_damage_carry: i64,
    // BenHuiHeJiShangZhi / ShangHuiHeJiShangZhi (Card_487)：本回合累计击伤
    // 与上回合击伤值；flush 时累加本段 carry，回合结束（LedgerReset）结转。
    turn_damage_total: i64,
    prev_turn_damage: i64,
    wounded_count_carry: i64,
    dan_ka_gong_ji_ji_shu: i64,
    ji_lu_zong_ji_shang_zhi: i64,
    spirit_turtle_footwork: i64,
    spirit_turtle_footwork_triggered: i64,
    next_card_action_again: i64,
    current_turn_ignore_defense: i64,
    agility_gain_damage: i64,
    anima_gain_count: i64,
    next_attack_bonus: i64,
    next_attack_wound_bonus: i64,
    guaranteed_wound: i64,
    next_card_anima_cost_reduction: i64,
    jump_to_previous_card: i64,
    last_round_used_card_base_ids: std::sync::Arc<[i64]>,
}

#[derive(Debug)]
struct ExecutedReplay<const OBSERVE: bool = true> {
    state: Box<ReplayState<OBSERVE>>,
    summary: ReplaySummary,
}

fn reject_perturbations_outside_analysis(
    fixture: &BattleFixture,
    observation_mode: ReplayObservationMode,
) -> std::result::Result<(), BattleError> {
    if observation_mode == ReplayObservationMode::Events {
        return Ok(());
    }
    let Some(source) = &fixture.source else {
        return Ok(());
    };
    if let Some(perturbation) = source.solver_starting_perturbations.first() {
        return Err(BattleError::Invariant {
            message: format!(
                "solver starting perturbations are analysis-only and cannot run under {observation_mode:?} observation: {} {}",
                format!("{:?}", perturbation.side).to_lowercase(),
                perturbation.field
            ),
        });
    }
    Ok(())
}

fn execute_replay_fixture<const OBSERVE: bool>(
    fixture: &BattleFixture,
    observation_mode: ReplayObservationMode,
) -> std::result::Result<ExecutedReplay<OBSERVE>, BattleError> {
    execute_replay_view::<OBSERVE>(
        &crate::fixture::BattleFixtureView::new(fixture),
        observation_mode,
    )
}

fn execute_replay_view<const OBSERVE: bool>(
    fixture: &crate::fixture::BattleFixtureView<'_>,
    observation_mode: ReplayObservationMode,
) -> std::result::Result<ExecutedReplay<OBSERVE>, BattleError> {
    execute_replay_view_inner(fixture, observation_mode, None, false)
}

fn execute_replay_view_with_prefix<const OBSERVE: bool>(
    fixture: &crate::fixture::BattleFixtureView<'_>,
    observation_mode: ReplayObservationMode,
    blocked_prefix: Option<&mut Vec<ReplayDetailedEvent>>,
) -> std::result::Result<ExecutedReplay<OBSERVE>, BattleError> {
    execute_replay_view_inner(fixture, observation_mode, blocked_prefix, false)
}

fn execute_replay_view_inner<const OBSERVE: bool>(
    fixture: &crate::fixture::BattleFixtureView<'_>,
    observation_mode: ReplayObservationMode,
    blocked_prefix: Option<&mut Vec<ReplayDetailedEvent>>,
    track_payment: bool,
) -> std::result::Result<ExecutedReplay<OBSERVE>, BattleError> {
    reject_perturbations_outside_analysis(fixture, observation_mode)?;
    let mut state = ReplayState::<OBSERVE>::from_fixture_view_with_mode_and_payment(
        fixture,
        true,
        observation_mode,
        track_payment,
    )?;
    state.observation.mode = observation_mode;
    state.record_event(
        ReplayEventKind::BattleStart,
        fixture.first_player_side,
        None,
        None,
    );
    state.record_detail_step(
        state.observation.events.len().saturating_sub(1),
        ReplayHookCategory::BattleStart,
        fixture.first_player_side,
        None,
        None,
    );
    let summary = state.run(fixture);
    if let Some(error) = state.evaluation_error.take() {
        if let (Some(prefix), BattleError::MissingDecision { turn, .. }) = (blocked_prefix, &error) {
            *prefix = std::mem::take(&mut state.observation.detailed_events)
                .into_iter()
                .filter(|row| {
                    row.event.kind == ReplayEventKind::CardCompleted && row.event.turn < *turn
                })
                .collect();
        }
        return Err(error);
    }
    state.record_event(ReplayEventKind::BattleEnd, summary.winner_side, None, None);
    state.record_detail_step(
        state.observation.events.len().saturating_sub(1),
        ReplayHookCategory::BattleEnd,
        summary.winner_side,
        None,
        None,
    );
    Ok(ExecutedReplay { state, summary })
}

pub fn run_replay_fixture_file(path: impl AsRef<Path>) -> Result<ReplaySummary> {
    let fixture = load_fixture_file(path)?;
    run_replay_fixture(&fixture)
}

pub fn run_replay_fixture(fixture: &BattleFixture) -> Result<ReplaySummary> {
    execute_replay_fixture::<false>(fixture, ReplayObservationMode::None)
        .map(|execution| execution.summary)
        .map_err(EngineError::Battle)
}

pub fn run_replay_fixture_with_p1_deck(
    base: &BattleFixture,
    p1_cards: &[CardDefinition],
    p1_active_slot_count: usize,
    first_player_side: PlayerSide,
    fallback_seed: Option<u32>,
) -> Result<ReplaySummary> {
    run_replay_fixture_with_p1_deck_and_hand(
        base, p1_cards, p1_active_slot_count, None, first_player_side, fallback_seed,
    )
}

pub fn run_replay_fixture_with_p1_deck_and_hand(
    base: &BattleFixture,
    p1_cards: &[CardDefinition],
    p1_active_slot_count: usize,
    p1_hand: Option<&[i64]>,
    first_player_side: PlayerSide,
    fallback_seed: Option<u32>,
) -> Result<ReplaySummary> {
    run_paid_replay(base, p1_cards, p1_active_slot_count, p1_hand, first_player_side, fallback_seed)
        .map(|(summary, _)| summary)
}

/// The flag certifies that changing only P1's hand and cultivation cannot
/// change this replay at the same initiative, seed and starting effects.
/// Seasonal opening rules may inspect the fixture directly, before cards run.
pub fn run_paid_replay(
    base: &BattleFixture,
    p1_cards: &[CardDefinition],
    p1_active_slot_count: usize,
    p1_hand: Option<&[i64]>,
    first_player_side: PlayerSide,
    fallback_seed: Option<u32>,
) -> Result<(ReplaySummary, bool)> {
    let mut view = crate::fixture::BattleFixtureView::with_players(
        base, &base.players.p1, &base.players.p2, first_player_side,
    );
    view.with_deck_and_slots(PlayerSide::P1, p1_cards, p1_active_slot_count);
    if let Some(hand) = p1_hand {
        view.players.p1.hand_cards = hand;
    }
    view.fallback_seed_override = fallback_seed;
    view.capture_decision_events = false;
    execute_replay_view_inner::<false>(&view, ReplayObservationMode::None, None, true)
        .map(|execution| {
            let independent = !execution
                .state
                .payment_read
                .as_ref()
                .is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Relaxed))
                && [&base.players.p1, &base.players.p2].iter().all(|p| {
                    p.fate_strategies.is_empty() && p.xian_mo_strategies.is_empty()
                })
                && !base.source.as_ref().is_some_and(|s| s.synthetic_hand_counts.is_some());
            (execution.summary, independent)
        })
        .map_err(EngineError::Battle)
}

struct FrozenPlayer(ReplayPlayer);

// SAFETY: FrozenPlayer is only constructed after warming all interior-mutable Cell caches
// (RuntimeIdentity, MechanismState, ReplaySlots) and is never mutated or queried through
// caching accessors afterwards; only Clone (pure Copy reads of warmed Cells) is called.
unsafe impl Sync for FrozenPlayer {}

/// Pre-prepared P1 pool cards shared across all opponents/sides for a single seat.
pub struct PreparedP1CardTable {
    entries: Vec<(i64, RuntimeCard)>,
}

impl PreparedP1CardTable {
    pub fn new(p1_fixture: &crate::fixture::FixturePlayer, pool_card_ids: &[i64]) -> Self {
        let mut uniq: Vec<i64> = Vec::with_capacity(pool_card_ids.len() + 1);
        uniq.push(0);
        uniq.extend_from_slice(pool_card_ids);
        uniq.sort_unstable();
        uniq.dedup();
        let mut entries = Vec::with_capacity(uniq.len());
        let p1_view = crate::fixture::FixturePlayerView::from(p1_fixture);
        for cid in uniq {
            if let Some(def) = original_config::original_card_definition(cid) {
                let prepared = player::prepare_fixture_deck_card(
                    &p1_view,
                    &[],
                    PlayerSide::P1,
                    0,
                    def,
                );
                entries.push((cid, prepared.into()));
            }
        }
        Self { entries }
    }

    #[inline]
    fn get(&self, cid: i64) -> Option<&RuntimeCard> {
        self.entries
            .binary_search_by_key(&cid, |&(id, _)| id)
            .ok()
            .map(|idx| &self.entries[idx].1)
    }
}

/// Pre-built duel template for evaluating many candidate P1 decks against a fixed opponent
/// and first-player side without rebuilding P2, identities, or card lookups.
pub struct PreparedP1DeckTemplate {
    base: BattleFixture,
    p1_base: FrozenPlayer,
    p2: FrozenPlayer,
    p1_has_talent_52: bool,
    p1_has_fate_120: bool,
    has_historical_overrides: bool,
    battle_round: Option<i64>,
    ranked_server_rules: bool,
    ranked_hexagram_protocol: crate::fixture::RankedHexagramProtocol,
    max_actor_turns: i64,
    synthetic_decision_seed: Option<u32>,
    synthetic_decision_sides: Vec<PlayerSide>,
    synthetic_decision_fallback_seed: Option<u32>,
    robust_decisions: bool,
}

impl PreparedP1DeckTemplate {
    pub fn new(base: BattleFixture) -> Result<Self> {
        let view = crate::fixture::BattleFixtureView::new(&base);
        reject_perturbations_outside_analysis(&view, ReplayObservationMode::None)
            .map_err(EngineError::Battle)?;
        if let Some(error) = xian_mo::unimplemented_xian_mo_strategy(&view) {
            return Err(EngineError::Battle(error));
        }
        if base
            .source
            .as_ref()
            .and_then(|source| source.synthetic_hand_counts)
            .is_some()
        {
            return Err(EngineError::Battle(BattleError::Invariant {
                message: "PreparedP1DeckTemplate does not support syntheticHandCounts".into(),
            }));
        }
        let p1_base = ReplayPlayer::from_fixture_view(
            PlayerSide::P1,
            &view.players.p1,
            &view.historical_card_overrides,
        );
        let p2 = ReplayPlayer::from_fixture_view(
            PlayerSide::P2,
            &view.players.p2,
            &view.historical_card_overrides,
        );
        Self::warm_player(&p1_base);
        Self::warm_player(&p2);
        let p1_has_talent_52 = base.players.p1.talents.contains(&52);
        let p1_has_fate_120 = base.players.p1.fate_strategies.contains(&120);
        let has_historical_overrides = !base.historical_card_overrides.is_empty();
        let battle_round = base.source.as_ref().and_then(|source| source.round);
        let ranked_server_rules = base
            .source
            .as_ref()
            .is_some_and(|source| source.ranked_server_rules && source.game_mode == Some(3));
        let ranked_hexagram_protocol = base
            .source
            .as_ref()
            .and_then(|s| s.ranked_hexagram_protocol)
            .unwrap_or(crate::fixture::RankedHexagramProtocol::Current);
        let max_actor_turns = base.max_actor_turns.unwrap_or(DEFAULT_MAX_ACTOR_TURNS);
        let synthetic_decision_seed = base
            .source
            .as_ref()
            .and_then(|source| source.synthetic_decision_seed);
        let synthetic_decision_sides = base
            .source
            .as_ref()
            .map(|source| source.synthetic_decision_sides.clone())
            .unwrap_or_default();
        let synthetic_decision_fallback_seed = base
            .source
            .as_ref()
            .and_then(|source| source.synthetic_decision_fallback_seed);
        let robust_decisions = base
            .source
            .as_ref()
            .is_some_and(|source| source.robust_decisions);
        Ok(Self {
            base,
            p1_base: FrozenPlayer(p1_base),
            p2: FrozenPlayer(p2),
            p1_has_talent_52,
            p1_has_fate_120,
            has_historical_overrides,
            battle_round,
            ranked_server_rules,
            ranked_hexagram_protocol,
            max_actor_turns,
            synthetic_decision_seed,
            synthetic_decision_sides,
            synthetic_decision_fallback_seed,
            robust_decisions,
        })
    }

    fn warm_player(player: &ReplayPlayer) {
        let _ = player.identity.mechanisms();
        let _ = player.sword.is_nondefault();
        let _ = player.elements.is_nondefault();
        let _ = player.formations.is_nondefault();
        let _ = player.beng.is_nondefault();
        let _ = player.music.is_nondefault();
        let _ = player.astrology.is_nondefault();
        let _ = player.fate.is_nondefault();
        let _ = player.chance.is_nondefault();
        let _ = player.dream_mirage.is_nondefault();
        let _ = player.mirage_ronghui.is_nondefault();
        let _ = player.ronghui.is_nondefault();
        player.deck.slots.warm();
    }

    fn resolve_p1_slot(
        &self,
        view: &crate::fixture::BattleFixtureView<'_>,
        card_table: Option<&PreparedP1CardTable>,
        slot_index: usize,
        active_slot_count: usize,
        cid: i64,
    ) -> Result<ReplayCardSlot> {
        let slot_independent = !self.p1_has_talent_52
            && !(self.p1_has_fate_120 && active_slot_count >= 8 && slot_index == 7)
            && !self.has_historical_overrides;
        if slot_independent {
            if let Some(card) = card_table.and_then(|t| t.get(cid)) {
                return Ok(ReplayCardSlot {
                    permanent_id: cid,
                    card: card.clone(),
                    skipped: false,
                    used: false,
                });
            }
        }
        let def = original_config::original_card_definition(cid).ok_or_else(|| {
            EngineError::Battle(BattleError::Invariant {
                message: format!("no battle definition for card {cid}"),
            })
        })?;
        let prepared = player::prepare_fixture_deck_card(
            &view.players.p1,
            &view.historical_card_overrides,
            PlayerSide::P1,
            slot_index,
            def,
        );
        Ok(ReplayCardSlot {
            permanent_id: cid,
            card: prepared.into(),
            skipped: false,
            used: false,
        })
    }

    pub fn run_p1_deck_ids(
        &self,
        p1_card_ids: &[i64],
        p1_hand: Option<&[i64]>,
        card_table: Option<&PreparedP1CardTable>,
    ) -> Result<ReplaySummary> {
        thread_local! {
            static STATE_SCRATCH: std::cell::RefCell<Option<Box<ReplayState<false>>>> =
                const { std::cell::RefCell::new(None) };
        }
        let mut view = crate::fixture::BattleFixtureView::with_players(
            &self.base,
            &self.base.players.p1,
            &self.base.players.p2,
            self.base.first_player_side,
        );
        view.players.p1.active_slot_count = p1_card_ids.len().max(1);
        if let Some(hand) = p1_hand {
            view.players.p1.hand_cards = hand;
        }
        view.capture_decision_events = false;

        STATE_SCRATCH.with(|cell| {
            let mut slot_opt = cell.borrow_mut();
            let (
                mut p1_slots_buf,
                p2_slots_buf,
                mut p1_queue_buf,
                mut p2_queue_buf,
                mut p1_hand_buf,
                mut p2_hand_buf,
            ) = if let Some(prev) = slot_opt.as_mut() {
                (
                    std::mem::take(&mut prev.p1.deck.slots).into_vec(),
                    std::mem::take(&mut prev.p2.deck.slots).into_vec(),
                    std::mem::take(&mut prev.p1.deck.queue),
                    std::mem::take(&mut prev.p2.deck.queue),
                    std::mem::take(&mut prev.initial_hand_card_ids[0]),
                    std::mem::take(&mut prev.initial_hand_card_ids[1]),
                )
            } else {
                (
                    Vec::with_capacity(8),
                    Vec::with_capacity(8),
                    Vec::with_capacity(8),
                    Vec::with_capacity(8),
                    Vec::new(),
                    Vec::new(),
                )
            };

            let active_slot_count = p1_card_ids.len().max(1);
            p1_slots_buf.clear();
            for (slot_index, &cid) in p1_card_ids.iter().enumerate() {
                p1_slots_buf.push(self.resolve_p1_slot(
                    &view,
                    card_table,
                    slot_index,
                    active_slot_count,
                    cid,
                )?);
            }
            p1_queue_buf.clear();
            p1_queue_buf.extend(0..active_slot_count);

            let mut p1 = self.p1_base.0.clone_with_deck(ReplayDeckState {
                slots: p1_slots_buf.into(),
                queue: p1_queue_buf,
                active_slot_count,
            });
            p1.hand_card_count = view.players.p1.hand_cards.len() as i64;

            p2_queue_buf.clear();
            p2_queue_buf.extend_from_slice(&self.p2.0.deck.queue);
            let p2 = self.p2.0.clone_with_deck(ReplayDeckState {
                slots: self.p2.0.deck.slots.clone_into(p2_slots_buf),
                queue: p2_queue_buf,
                active_slot_count: self.p2.0.deck.active_slot_count,
            });

            p1_hand_buf.clear();
            p1_hand_buf.extend_from_slice(view.players.p1.hand_cards);
            p2_hand_buf.clear();
            p2_hand_buf.extend_from_slice(view.players.p2.hand_cards);

            let fresh = ReplayState::<false> {
                p1,
                p2,
                first_player: self.base.first_player_side,
                battle_round: self.battle_round,
                ranked_server_rules: self.ranked_server_rules,
                ranked_hexagram_protocol: self.ranked_hexagram_protocol,
                current_actor: self.base.first_player_side,
                actor_turn: 0,
                max_actor_turns: self.max_actor_turns,
                decision_tape: self.base.decision_tape.clone(),
                random_fallback_tape: self.base.random_fallback_tape.clone(),
                payment_read: None,
                initial_hand_card_ids: [p1_hand_buf, p2_hand_buf],
                synthetic_decision_seed: self.synthetic_decision_seed,
                synthetic_decision_sides: self.synthetic_decision_sides.clone(),
                synthetic_decision_fallback_seed: self.synthetic_decision_fallback_seed,
                robust_decisions: self.robust_decisions,
                decision_occurrence: 0,
                card_execution_occurrence: 0,
                current_card_execution: None,
                decision_events: Vec::new(),
                capture_decision_events: false,
                uncaptured_synthetic_seeds: Vec::new(),
                effect_invocation_stack: Vec::new(),
                attribution_block: None,
                fail_on_missing_decision: true,
                evaluation_error: None,
                observation: ReplayObservationRuntime::default(),
                termination_cause: None,
                completed_checkpoint_count: 0,
                active_mechanisms: ActiveMechanisms::NONE,
            };
            let state = if let Some(boxed) = slot_opt.as_mut() {
                **boxed = fresh;
                boxed
            } else {
                slot_opt.insert(Box::new(fresh))
            };
            state.refresh_active_mechanisms();
            state
                .apply_battle_start_phase(&view)
                .map_err(EngineError::Battle)?;
            if let Some(error) = state.evaluation_error.take() {
                return Err(EngineError::Battle(error));
            }
            let summary = state.run(&view);
            if let Some(error) = state.evaluation_error.take() {
                return Err(EngineError::Battle(error));
            }
            Ok(summary)
        })
    }
}

pub fn run_replay_fixture_with_events(fixture: &BattleFixture) -> Result<ReplayRun> {
    run_replay_fixture_with_observation(fixture, ReplayObservationMode::Events)
}

/// Retain the opening, each completed action of one side, and the final state.
/// Chained cards in a single actor turn share the same turn-end checkpoint.
pub fn run_replay_fixture_with_turn_ends(
    fixture: &BattleFixture,
    side: PlayerSide,
) -> Result<ReplayRun> {
    run_replay_fixture_with_observation(
        fixture,
        ReplayObservationMode::Checkpoint(side, ReplayEventKind::TurnEnd),
    )
}

/// Keep only the opening, the selected player's turn starts and settlement.
/// An attack that kills before this side can act generates no further start.
pub fn run_replay_fixture_with_turn_starts(
    fixture: &BattleFixture,
    side: PlayerSide,
) -> Result<ReplayRun> {
    run_replay_fixture_with_observation(
        fixture,
        ReplayObservationMode::Checkpoint(side, ReplayEventKind::TurnStart),
    )
}

pub fn run_replay_fixture_with_parity_events(fixture: &BattleFixture) -> Result<ReplayRun> {
    run_replay_fixture_with_observation(fixture, ReplayObservationMode::Parity)
}

pub fn run_replay_fixture_with_frame_events(fixture: &BattleFixture) -> Result<ReplayFrameRun> {
    let execution = execute_replay_fixture::<true>(fixture, ReplayObservationMode::Frames)
        .map_err(EngineError::Battle)?;
    let summary = execution.summary;
    let state = execution.state;
    let termination_cause = state.termination_cause.ok_or_else(|| {
        EngineError::Battle(BattleError::Invariant {
            message: "replay has no termination cause".into(),
        })
    })?;
    if state.observation.frame_events.len() != state.observation.events.len() {
        return Err(EngineError::Battle(BattleError::Invariant {
            message: format!(
                "Frame telemetry is misaligned: {} entries for {} events",
                state.observation.frame_events.len(),
                state.observation.events.len()
            ),
        }));
    }
    Ok(ReplayFrameRun {
        summary,
        termination_cause,
        completed_checkpoint_count: state.completed_checkpoint_count,
        events: state.observation.frame_events,
        decision_events: state.decision_events,
    })
}

fn run_replay_fixture_with_observation(
    fixture: &BattleFixture,
    observation_mode: ReplayObservationMode,
) -> Result<ReplayRun> {
    let execution =
        execute_replay_fixture::<true>(fixture, observation_mode).map_err(EngineError::Battle)?;
    let summary = execution.summary;
    let state = execution.state;
    let termination_cause = state.termination_cause.ok_or_else(|| {
        EngineError::Battle(BattleError::Invariant {
            message: format!(
                "replay has no termination cause: actor_turn={} max_actor_turns={} p1_hp={} p2_hp={} winner={:?}",
                state.actor_turn,
                state.max_actor_turns,
                state.p1.core.hp,
                state.p2.core.hp,
                summary.winner_side,
            ),
        })
    })?;
    let events = state.observation.events;
    let prevention = state.observation.prevention;
    if prevention.len() != events.len() {
        return Err(EngineError::Battle(BattleError::Invariant {
            message: format!(
                "prevention telemetry is misaligned: {} entries for {} events",
                prevention.len(),
                events.len()
            ),
        }));
    }
    Ok(ReplayRun {
        summary,
        termination_cause,
        completed_checkpoint_count: state.completed_checkpoint_count,
        events,
        prevention,
        decision_events: state.decision_events,
    })
}

/// Diagnostic only: an aborted strict replay never produces a summary or admission result.
pub struct ReplayDiagnosticPrefix {
    pub checkpoints: Vec<ReplayDetailedEvent>,
    pub missing_decision: Option<BattleError>,
}

pub fn run_replay_diagnostic_prefix(fixture: &BattleFixture) -> Result<ReplayDiagnosticPrefix> {
    if fixture
        .source
        .as_ref()
        .is_some_and(|source| source.synthetic_decision_fallback_seed.is_some())
    {
        return Err(EngineError::InvalidFixture(
            "diagnostic prefix refuses synthetic decision fallback".into(),
        ));
    }
    let mut checkpoints = Vec::new();
    let execution = execute_replay_view_with_prefix::<true>(
        &crate::fixture::BattleFixtureView::new(fixture),
        ReplayObservationMode::Detailed,
        Some(&mut checkpoints),
    );
    match execution {
        Ok(run) => Ok(ReplayDiagnosticPrefix {
            checkpoints: run
                .state
                .observation
                .detailed_events
                .into_iter()
                .filter(|row| row.event.kind == ReplayEventKind::CardCompleted)
                .collect(),
            missing_decision: None,
        }),
        Err(error @ BattleError::MissingDecision { .. }) => Ok(ReplayDiagnosticPrefix {
            checkpoints,
            missing_decision: Some(error),
        }),
        Err(error) => Err(EngineError::Battle(error)),
    }
}

pub fn run_replay_fixture_with_detailed_events(
    fixture: &BattleFixture,
) -> Result<ReplayDetailedRun> {
    let execution = execute_replay_fixture::<true>(fixture, ReplayObservationMode::Detailed)
        .map_err(EngineError::Battle)?;
    let summary = execution.summary;
    let state = execution.state;
    Ok(ReplayDetailedRun {
        summary,
        events: state.observation.detailed_events,
        steps: state.observation.detailed_steps,
        decision_events: state.decision_events,
        attack_segments: state.observation.attack_segments,
        turn_end_hooks: state.observation.turn_end_hooks,
        mutation_receipts: state.observation.mutation_receipts,
        remaining_decision_params: state.decision_tape.len(),
    })
}

pub fn evaluate_replay_fixture_fallible(
    fixture: &BattleFixture,
) -> std::result::Result<ReplayEvaluationRun, String> {
    evaluate_replay_view_fallible(&crate::fixture::BattleFixtureView::new(fixture))
}

pub(crate) fn evaluate_replay_view_fallible(
    fixture: &crate::fixture::BattleFixtureView<'_>,
) -> std::result::Result<ReplayEvaluationRun, String> {
    let execution = execute_replay_view::<false>(fixture, ReplayObservationMode::None)
        .map_err(|error| error.to_string())?;
    let summary = execution.summary;
    let state = execution.state;
    Ok(ReplayEvaluationRun {
        summary,
        p1: state.p1.snapshot(),
        p2: state.p2.snapshot(),
        decision_events: state.decision_events,
    })
}

pub(crate) fn evaluate_replay_terminal_fallible(
    fixture: &crate::fixture::BattleFixtureView<'_>,
) -> std::result::Result<ReplayTerminalEvaluation, String> {
    let execution = execute_replay_view::<false>(fixture, ReplayObservationMode::None)
        .map_err(|error| error.to_string())?;
    let state = execution.state;
    Ok(ReplayTerminalEvaluation {
        summary: execution.summary,
        hp: [state.p1.core.hp, state.p2.core.hp],
        physique: [state.p1.core.physique, state.p2.core.physique],
        decision_events: state.decision_events,
        uncaptured_synthetic_seeds: state.uncaptured_synthetic_seeds,
    })
}

pub fn run_replay_fixture_with_events_fallible(
    fixture: &BattleFixture,
) -> std::result::Result<ReplayRun, String> {
    run_replay_fixture_with_events(fixture).map_err(|error| error.to_string())
}

pub fn original_card_definition_by_id(card_id: i64) -> Option<CardDefinition> {
    original_config::original_card_definition(card_id)
}

#[cfg(test)]
mod p1_deck_view_tests {
    use super::*;

    fn summary_key(summary: &ReplaySummary) -> (PlayerSide, i64, i64) {
        (
            summary.winner_side,
            summary.actor_turn_count,
            summary.hp_delta_p1_minus_p2,
        )
    }

    fn seeded_base() -> BattleFixture {
        let mut base = engine_contract_fixture().expect("contract fixture builds");
        base.source
            .as_mut()
            .expect("contract fixture has a source")
            .synthetic_decision_fallback_seed = Some(12345);
        base
    }

    #[test]
    fn p1_deck_view_matches_owned_fixture_for_shorter_and_longer_decks() {
        let base = seeded_base();
        let short_cards: Vec<CardDefinition> = base.players.p1.cards[..3].to_vec();
        let mut long_base = base.clone();
        long_base.players.p1.active_slot_count = 3;
        let long_cards: Vec<CardDefinition> = base.players.p1.cards.clone();
        for side in [PlayerSide::P1, PlayerSide::P2] {
            let mut owned_short = base.clone();
            owned_short.first_player_side = side;
            owned_short.players.p1.cards.clone_from(&short_cards);
            owned_short.players.p1.active_slot_count = short_cards.len();
            let expected_short = run_replay_fixture(&owned_short).expect("owned short runs");
            let viewed_short =
                run_replay_fixture_with_p1_deck(&base, &short_cards, short_cards.len(), side, Some(12345))
                    .expect("viewed short runs");
            assert_eq!(
                summary_key(&expected_short),
                summary_key(&viewed_short),
                "short deck must match owned fixture for {side:?}"
            );
            let viewed_short_none =
                run_replay_fixture_with_p1_deck(&base, &short_cards, short_cards.len(), side, None)
                    .expect("viewed short with None seed runs");
            assert_eq!(
                summary_key(&expected_short),
                summary_key(&viewed_short_none),
                "None seed must match base-carried seed for {side:?}"
            );

            let mut owned_long = base.clone();
            owned_long.first_player_side = side;
            let expected_long = run_replay_fixture(&owned_long).expect("owned long runs");
            let viewed_long =
                run_replay_fixture_with_p1_deck(&long_base, &long_cards, long_cards.len(), side, Some(12345))
                    .expect("viewed long runs");
            assert_eq!(
                summary_key(&expected_long),
                summary_key(&viewed_long),
                "long deck must match owned fixture for {side:?}"
            );
        }
    }

    #[test]
    fn ordinary_replay_reuse_requires_an_unread_bench_and_cultivation() {
        let mut base = seeded_base();
        base.decision_tape.clear();
        let plain = [super::support::basic_attack_card()];
        let dependent = [original_card_definition_by_id(1_000_054).unwrap()];
        for side in [PlayerSide::P1, PlayerSide::P2] {
            let (first, share) =
                run_paid_replay(&base, &plain, 1, Some(&[]), side, None).unwrap();
            assert!(share);
            let mut paid = base.clone();
            paid.players.p1.last_round_exp += 8;
            let (second, share) =
                run_paid_replay(&paid, &plain, 1, Some(&[9, 9]), side, None).unwrap();
            assert!(share);
            assert_eq!(summary_key(&first), summary_key(&second));
            let (_, share) = run_paid_replay(&paid, &dependent, 1, Some(&[]), side, None).unwrap();
            assert!(!share);
        }
    }

    #[test]
    fn candidate_bench_matches_played_hand_for_ling_mao_luan_jian() {
        let mut base = seeded_base();
        base.decision_tape.clear();
        let cat = original_card_definition_by_id(9).unwrap();
        base.players.p1.cards = vec![cat; 3];
        base.players.p1.active_slot_count = 3;
        base.players.p1.hand_cards = vec![9; 3];
        let retained = [1_000_001];
        for side in [PlayerSide::P1, PlayerSide::P2] {
            let mut played = base.clone();
            played.first_player_side = side;
            played.players.p1.hand_cards = retained.to_vec();
            let expected = run_replay_fixture(&played).unwrap();
            let (forecast, share) = run_paid_replay(
                &base, &played.players.p1.cards, 3, Some(&retained), side, None,
            ).unwrap();
            assert!(!share);
            assert_eq!(summary_key(&forecast), summary_key(&expected));
            played.players.p1.hand_cards.clone_from(&base.players.p1.hand_cards);
            assert_ne!(summary_key(&expected), summary_key(&run_replay_fixture(&played).unwrap()));
        }
    }

    #[test]
    fn p1_deck_view_matches_owned_fixture_on_talent_52_slot_7_replacement() {
        let mut base = seeded_base();
        base.players.p1.talents = vec![52];
        base.players.p1.cards[7] = super::support::basic_attack_card();
        assert_eq!(base.players.p1.active_slot_count, 8);
        let deck: Vec<CardDefinition> = base.players.p1.cards.clone();
        for side in [PlayerSide::P1, PlayerSide::P2] {
            let mut owned = base.clone();
            owned.first_player_side = side;
            let expected = run_replay_fixture(&owned).expect("owned talent-52 runs");
            let viewed =
                run_replay_fixture_with_p1_deck(&base, &deck, deck.len(), side, Some(12345))
                    .expect("viewed talent-52 runs");
            assert_eq!(
                summary_key(&expected),
                summary_key(&viewed),
                "talent-52 deck must match owned fixture for {side:?}"
            );
        }
    }
}
