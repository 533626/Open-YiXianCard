//! Numeric original BuffType values at detailed replay boundaries.
//! Diagnostic counters are observed by the replay tooling only.
use super::{Element, PlayerSide, ReplayDetailedSideState, ReplayPlayer, ReplayState};
use std::collections::BTreeMap;

#[derive(Default, Clone, Copy, Debug)]
pub(super) struct BuffCounters {
    pub(super) momentum_agility_trigger: bool,
    pub(super) attacks_received: i64,
    pub(super) agility_gained: i64,
    pub(super) momentum_lost: i64,
    pub(super) negative_status_lost: i64,
    pub(super) hexagram_gained: i64,
    pub(super) peak_hp: i64,
    pub(super) defense_decay: i64,
    pub(super) own_turn: bool,
    pub(super) spirit_control_tune: i64,
    pub(super) star_forge_attack_bonus: i64,
    pub(super) chan_plus: i64,
    pub(super) chan_plus_triggered: i64,
}

pub(super) const ZERO_BUFF_COUNTERS: BuffCounters = BuffCounters {
    momentum_agility_trigger: false,
    attacks_received: 0,
    agility_gained: 0,
    momentum_lost: 0,
    negative_status_lost: 0,
    hexagram_gained: 0,
    peak_hp: 0,
    defense_decay: 0,
    own_turn: false,
    spirit_control_tune: 0,
    star_forge_attack_bonus: 0,
    chan_plus: 0,
    chan_plus_triggered: 0,
};

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    #[inline(always)]
    pub(super) fn record_diagnostic(
        &mut self,
        side: PlayerSide,
        f: impl FnOnce(&mut BuffCounters),
    ) {
        if OBSERVE {
            let pair = self
                .observation
                .diagnostic_buffs
                .get_or_insert_with(Default::default);
            let index = match side {
                PlayerSide::P1 => 0,
                PlayerSide::P2 => 1,
            };
            f(&mut pair[index]);
        }
    }

    pub(super) fn detailed_side_state(&self, side: PlayerSide) -> ReplayDetailedSideState {
        let index = match side {
            PlayerSide::P1 => 0,
            PlayerSide::P2 => 1,
        };
        let diagnostic = self
            .observation
            .diagnostic_buffs
            .as_deref()
            .map_or(&ZERO_BUFF_COUNTERS, |pair| &pair[index]);
        self.actor(side).detailed_side_state_with(diagnostic)
    }
}

impl ReplayPlayer {
    #[inline(always)]
    fn machine_buff_entries(&self, diagnostic: &BuffCounters) -> [(i64, i64); 329] {
        let star_mask = self
            .astrology
            .star_slots
            .iter()
            .fold(0, |mask, &slot| mask | (1 << slot));
        let element = match self.elements.last_element {
            Some(Element::Metal) => 237,
            Some(Element::Wood) => 238,
            Some(Element::Water) => 239,
            Some(Element::Fire) => 240,
            Some(Element::Earth) => 241,
            None => 0,
        };
        [
            (200, self.sword.cloud_sword_soft_heart),
            (201, self.fate.spirit_gathering_mindset),
            (204, self.formations.six_yao_formation),
            (205, self.fate.plum_blossom_twice),
            (207, self.astrology.star_chess_break),
            (210, self.music.compassionate_tune),
            (218, self.chance.di_xuan_gui),
            (219, self.fate.first_strike),
            (220, self.fate.vitality_bloom),
            (222, self.chance.po_kong_diao),
            (223, self.chance.an_xing_bian_fu),
            (224, self.chance.jin_mao_shu),
            (225, self.chance.qi_cai_ling_he),
            (226, self.chance.tun_tian_chi_yan_shou),
            (227, self.chance.shi_xu_ling_shou),
            (228, self.sword.sword_intent_circulation),
            (229, self.sword.dark_void_sword_formation_art),
            (230, self.sword.spirit_sword_mindset),
            (231, self.fate.fire_phoenix_revive_hp),
            (232, self.sword.cloud_step),
            (233, self.chance.pang_xian_li),
            (235, self.chance.ying_xiao_tu),
            (236, self.chance.you_ming_xu_hun_quan),
            (249, self.elements.primordial_infinity_formation),
            (261, self.sword.frenzy_sword_zero),
            (262, self.sword.hundred_bird_spirit_sword_art),
            (263, self.astrology.thunder_mindset),
            (265, self.dream_mirage.spirit_cat_cloud),
            (267, self.elements.earth_cliff_counter),
            (268, self.mirage_ronghui.cannot_gain_hp),
            (269, self.fate.generating_interaction_upgrade),
            (272, self.elements.five_elements_marrow_art),
            (277, self.music.immortal_binding_vine),
            (279, self.music.devouring_ancient_vine),
            (282, self.formations.hard_branch_bamboo),
            (283, self.beng.beng_quan_chuo),
            (284, self.beng.beng_quan_defense),
            (285, self.beng.beng_quan_bounce),
            (286, self.beng.beng_quan_han),
            (287, self.beng.beng_quan_chan),
            (288, self.beng.beng_quan_tu),
            (289, self.beng.beng_quan_meridian),
            (293, self.beng.beng_quan_flash_agility),
            (294, self.beng.beng_quan_startled_touch),
            (295, self.beng.beng_mei_mindset),
            (296, self.turn.spirit_turtle_footwork),
            (297, self.beng.beng_tian_step),
            (299, self.status.poison_immunity),
            (305, self.sword.frenzy_sword),
            (309, self.fate.half_anima),
            (310, self.turn.current_turn_ignore_defense),
            (311, star_mask),
            (312, self.music.music_cards_played),
            (313, self.hp_mutation.add_hp_count),
            (314, self.fate.swift_sword_shadow),
            (315, self.turn.extra_actions),
            (317, self.astrology.star_erosion),
            (319, self.turn.next_card_anima_cost_reduction),
            (320, self.turn.next_card_action_again),
            (321, self.status.cannot_act),
            (323, if diagnostic.own_turn { self.turn.turn_attack_segments } else { 0 }),
            (324, self.turn.lost_defense_count),
            (325, self.core.lost_max_hp_count),
            (326, diagnostic.attacks_received),
            (327, self.elements.next_card_activate_element),
            (328, self.elements.metal_cauldron_drop),
            (329, self.sword.frenzy_sword_double_effect),
            (330, element),
            (331, self.sword.next_cards_as_frenzy_sword),
            (332, self.formations.array_echo_persistent_card),
            (333, self.turn.dan_ka_gong_ji_ji_shu),
            (334, self.elements.no_sharpness_for_attack),
            (336, self.fate.reverse_card_direction),
            (339, self.astrology.hexagram_effective_count),
            (341, self.fate.flame_soul_return),
            (342, self.elements.swift_burn_seal),
            (343, self.sword.cloud_sword_heart),
            (346, self.beng.return_to_simplicity),
            (347, self.beng.consumed_beng_quan_chuo),
            (348, self.beng.momentum_before_attack),
            (349, self.beng.momentum_multiplier),
            (350, self.turn.spirit_turtle_footwork_triggered),
            (353, self.beng.unceasing_momentum),
            (354, self.status.drunken_leisure),
            (355, self.beng.beng_quan_double_shadow),
            (356, self.sword.hundred_beast_spirit_sword_formation),
            (357, self.sword.frenzy_dragon_swallows_cloud),
            (358, self.astrology.ling_gua_art),
            (359, self.status.leaf_pluck_flying_leaf),
            (362, self.fate.sheng_qi_ling_ren),
            (363, self.turn.used_card_count),
            (364, self.fate.wild_ferry_seal),
            (365, self.chance.san_wei_huan),
            (
                366,
                i64::from(self.sword.hundred_beast_spirit_sword_formation_triggered),
            ),
            (368, self.status.min_night),
            (371, self.turn.adaptation),
            (373, self.fate.heavenly_secret_reverse),
            (375, self.formations.body_observation),
            (377, self.formations.fortune_avoid_misfortune),
            (378, self.fate.fortune_seek_auspicious),
            (384, self.formations.forge_bone_attacks),
            (385, self.turn.battle_physique_gain_count),
            (386, self.status.mystic_soul),
            (388, self.dream_mirage.dragon_extra_action_immunity),
            (389, self.turn.jump_to_previous_card),
            (391, self.fate.mystic_heart_enter_profound),
            (392, self.hp_mutation.appetite),
            (399, self.fate.xian_guo_bao_zong),
            (411, self.mirage_ronghui.infinity_plate),
            (412, self.mirage_ronghui.six_yao_fan_damage),
            (413, self.elements.five_elements_gourd),
            (414, self.mirage_ronghui.counter_element_anima),
            (
                415,
                self.elements.wood_spirit_all_growth * self.elements.wood_spirit_all_growth_attack,
            ),
            (416, self.mirage_ronghui.molten_ring),
            (417, self.mirage_ronghui.first_hp_loss_reward),
            (419, self.mirage_ronghui.first_hp_loss_reward_triggered),
            (420, self.mirage_ronghui.crash_fist_star_seize),
            (422, diagnostic.star_forge_attack_bonus),
            (423, self.mirage_ronghui.counter_element_defense),
            (426, self.mirage_ronghui.last_turn_start_hp),
            (427, self.mirage_ronghui.this_turn_start_hp),
            (429, self.mirage_ronghui.nine_heavens_revive),
            (430, self.mirage_ronghui.pan_gu_fu),
            (431, self.mirage_ronghui.double_hp_at_turn_start),
            (432, self.ronghui.alchemy_pot),
            (434, self.ronghui.five_emperors_upgrade),
            (439, i64::from(self.astrology.pending_anima_hexagram)),
            (440, self.status.yin_fu),
            (441, self.status.back_solitude),
            (442, self.status.strike_void),
            (445, diagnostic.spirit_control_tune),
            (446, self.sword.cloud_sword_heaven_cycle),
            (447, self.ronghui.earth_fiend_defense),
            (448, self.ronghui.spirit_sparrow_behind),
            (449, self.ronghui.two_polarity_vajra),
            (450, self.ronghui.star_chess_jump),
            (451, self.ronghui.all_cards_action_again),
            (452, self.elements.wood_healing_formation),
            (453, self.ronghui.momentum_formation),
            (455, self.ronghui.free_and_easy_tune),
            (457, self.ronghui.snow_lotus_mirror),
            (458, self.ronghui.yellow_bird_cost_reduction),
            (460, self.ronghui.thunder_tune),
            (462, self.mirage_ronghui.action_again_ignores_binding),
            (477, self.fate.resonance_mystic_heart_enter_profound),
            (479, self.dream_mirage.flowing_merciless),
            (480, self.dream_mirage.star_shift),
            (483, self.dream_mirage.repeat_next_fire_or_earth),
            (484, self.dream_mirage.extra_water_momentum_turn_end),
            (485, self.dream_mirage.return_sharpness),
            (487, self.dream_mirage.star_shift_attack),
            (488, self.dream_mirage.excess_physique_hp),
            (489, self.dream_mirage.excess_physique_damage),
            (490, self.mirage_ronghui.mirage_anima_attack_cards),
            (492, self.sword.all_purpose_sword),
            (493, self.turn.battle_attack_segments_total),
            (494, diagnostic.chan_plus),
            (495, self.dream_mirage.turn_hp_gained),
            (496, self.fate.five_elements_gathering_triggered),
            (
                498,
                self.mirage_ronghui.mirage_internal_injury_amplifier_turns,
            ),
            (521, self.astrology.anima_to_star_power),
            (522, diagnostic.hexagram_gained),
            (
                523,
                self.turn.next_attack_bonus - diagnostic.star_forge_attack_bonus,
            ),
            (543, self.fate.next_anima_gain_bonus),
            (544, self.fate.next_damage_internal_injury),
            (546, self.sword.next_cards_as_frenzy_sword_effective_count),
            (560, self.fate.next_card_downgrade),
            (561, self.turn.action_again_blocked_turns),
            (569, self.mirage_ronghui.mirage_sharpness_conversion_turns),
            (570, self.mirage_ronghui.mirage_water_defense_cap),
            (572, self.turn.keyin_shan_feng),
            (574, self.fate.ke_yin_jing_lei),
            (578, self.turn.blood_shadow),
            (580, self.sword.sword_formation_count),
            (586, diagnostic.chan_plus_triggered),
            (590, self.mirage_ronghui.internal_injury_extra_triggers),
            (591, self.mirage_ronghui.ordinary_sword_action_again_cards),
            (595, self.fate.mirage_vitality_bloom_heal),
            (610, i64::from(diagnostic.momentum_agility_trigger)),
            (612, self.chance.cannot_revive),
            (628, self.dream_mirage.anima_gain_defense),
            (629, self.dream_mirage.defense_ledger),
            (631, self.elements.dream_two_polarity_hp),
            (632, self.elements.dream_two_polarity_defense),
            (634, self.dream_mirage.rear_move_card_used_count),
            (635, self.dream_mirage.dream_reflection),
            (637, self.dream_mirage.snake_shadow),
            (638, self.dream_mirage.dream_star_board),
            (639, self.dream_mirage.dream_star_board_low_realm),
            (640, self.dream_mirage.action_again_sharpness),
            (641, self.dream_mirage.temporary_water_double),
            (642, self.dream_mirage.temporary_water_ledger),
            (643, self.dream_mirage.temporary_anima_ledger),
            (645, self.elements.wood_thorn),
            (646, self.dream_mirage.attack_bonus_to_thorns),
            (647, self.dream_mirage.dream_mystic_footwork),
            (648, self.dream_mirage.total_anima_gained),
            (649, self.dream_mirage.dream_cliff),
            (650, self.dream_mirage.turn_start_defense),
            (652, self.dream_mirage.five_elements_marrow_infinite),
            (653, self.dream_mirage.five_elements_marrow),
            (654, self.dream_mirage.dream_mystic_footwork_blocked),
            (655, self.dream_mirage.dream_mystic_footwork_triggered),
            (660, diagnostic.peak_hp),
            (661, diagnostic.momentum_lost),
            (663, self.dream_mirage.consume_next_card),
            (664, self.dream_mirage.withered_tree_used_count),
            (668, self.elements.attack_life_drain),
            (
                669,
                self.dream_mirage.double_next_sword_intent_and_attack_bonus,
            ),
            (670, self.dream_mirage.cloud_sea_on_formation),
            (671, self.sword.upgrade_next_frenzy_sword),
            (672, self.dream_mirage.lost_max_hp_event_count),
            (673, self.dream_mirage.next_hp_gain_defense),
            (674, self.dream_mirage.hp_gain_defense),
            (675, self.dream_mirage.momentum_before_every_attack),
            (676, self.dream_mirage.sword_used_count),
            (677, self.dream_mirage.dream_unmoving_formation),
            (678, self.beng.beng_quan_fu_hu),
            (680, self.fate.instant_shadow_strike),
            (681, self.dream_mirage.dream_dance_countdown),
            (682, self.dream_mirage.dream_flying_cloud_pill),
            (683, self.dream_mirage.dream_extra_action_lock),
            (684, self.dream_mirage.dream_great_return_pill),
            (685, self.dream_mirage.dream_tune_immunity),
            (686, self.dream_mirage.dream_star_board_triggered),
            (
                687,
                self.dream_mirage.next_beng_quan_additional_attack - diagnostic.chan_plus,
            ),
            (
                688,
                self.dream_mirage.next_beng_quan_additional_attack_triggered
                    - diagnostic.chan_plus_triggered,
            ),
            (689, self.dream_mirage.sword_energy_on_sword),
            (690, self.dream_mirage.dream_fire_formation),
            (691, diagnostic.negative_status_lost),
            (692, self.dream_mirage.sword_intent_gain_defense),
            (695, self.fate.mirror_shadow),
            (696, self.fate.roaming_dragon_triggered),
            (700, self.astrology.lost_hexagram),
            (701, self.astrology.dream_thunder_hexagram),
            (703, self.dream_mirage.snake_card_used_count),
            (704, self.dream_mirage.calamity_skip_mask),
            (705, self.dream_mirage.dream_forge_fist),
            (707, self.dream_mirage.next_beng_quan_physique),
            (709, self.dream_mirage.dream_mystic_footwork_high),
            (710, self.dream_mirage.hp_gain_event_count),
            (711, self.dream_mirage.defense_gain_event_count),
            (712, self.dream_mirage.sharpness_gain_event_count),
            (713, self.turn.anima_gain_count),
            (714, self.elements.water_momentum_gain_count),
            (715, self.dream_mirage.defense_gain_damage_low),
            (716, self.dream_mirage.dream_defense_gain_damage),
            (717, self.dream_mirage.used_five_elements_count),
            (718, self.dream_mirage.healing_turn_end_frenzy),
            (720, self.dream_mirage.cloud_sword_used_count),
            (721, self.dream_mirage.total_sharpness_gained),
            (722, self.dream_mirage.total_water_momentum_gained),
            (723, self.dream_mirage.total_momentum_gained),
            (724, self.turn.wind_spirit_body_forge_count),
            (
                727,
                self.turn.spirit_control_anima_gain_defense - diagnostic.spirit_control_tune,
            ),
            (728, self.turn.spirit_control_anima_loss_defense),
            (730, self.formations.soul_injury_curse_formation),
            (731, self.turn.attack_applies_internal_injury_turns),
            (732, self.elements.seal_suppressing_mindset),
            (733, self.turn.wood_spring_turns),
            (734, self.status.drunken_fist_stance),
            (735, self.beng.next_beng_quan_hp_cost_damage),
            (736, self.turn.hp_cost_cards_used),
            (738, self.turn.successful_action_again_total),
            (739, self.sword.hundred_bird_trailing_shadow_art),
            (740, self.turn.agility_gain_damage),
            (741, self.fate.sword_formation_guard),
            (742, self.formations.spirit_formation_echo),
            (743, self.fate.chan_xin_ju_ling_triggered),
            (744, self.fate.yan_qi),
            (745, self.core.temporary_guard),
            (746, self.fate.qi_xing_lian_zhu),
            (751, self.fate.feng_ling_zhan_yi),
            (752, self.fate.vermilion_bird_tear),
            (753, self.status.flame_heart_urging),
            (754, self.fate.hot_blood_to_qi_triggered),
            (755, self.sword.frenzy_sword_cloud_gathering),
            (756, self.ronghui.fu_yun_lian_huan_bu),
            (757, self.sword.yun_jian_mao_ying),
            (759, self.status.yin_fu_jue_zhen),
            (762, self.ronghui.ling_xuan_bu_xi),
            (763, self.astrology.lei_shan_er_du),
            (764, self.fate.wu_jing_gua_yan),
            (765, self.fate.xing_yuan),
            (766, self.elements.used_water_spirit_card),
            (767, self.fate.wu_you_ling_niang),
            (768, self.fate.cu_ju_fei_xi),
            (769, self.beng.pending_momentum_bonus),
            (770, self.fate.jie_quan_shi),
            (771, self.fate.tian_yan_feng_ling_duan_qu),
            (772, self.fate.qi_xing_jie_ming),
            (773, self.astrology.zi_mang_xing_bao),
            (780, self.beng.beng_quan_fei_zhou),
            (781, self.fate.normal_attack_copy_previous),
            (
                782,
                i64::from(self.identity.xian_mo_strategies.contains(&5004)),
            ),
            (784, self.fate.dragon_first_attack_stealth),
            (785, self.fate.normal_attack_bonus_and_exhaust),
            (786, self.fate.normal_attack_guard_and_exhaust),
            (790, self.ronghui.tian_sui_ni_ke_jue),
            (791, self.mirage_ronghui.mirage_water_defense_uncapped),
            (792, self.fate.xian_mo_11003_wuxing_upgrades),
            (793, self.fate.xian_mo_5011_pending_pu_gong),
            (794, self.fate.xian_mo_13006_triggered),
            (795, self.turn.own_turn_count),
            (819, self.fate.xian_mo_5013_triggered),
            (820, self.fate.xian_mo_5014_triggered),
            (825, self.fate.mo_jian_used_count),
            (833, self.fate.mo_jian_zui_hun),
            (826, self.elements.xian_mo_ji_qu_xue),
            (827, self.fate.xian_mo_33003_triggered),
            (828, self.fate.xian_mo_33008_triggered),
            (829, self.core.battle_start_hp_snapshot),
            (830, self.core.largest_single_hp_loss),
            (831, self.turn.prev_turn_damage),
            (832, self.turn.turn_damage_total),
            (811, self.fate.xian_mo_30017_revive),
            (813, self.fate.xian_mo_31003_triggered),
            (814, self.fate.xian_mo_31015_pending),
            (815, self.fate.xian_mo_31023_triggered),
            (816, self.fate.xian_mo_31020_triggered),
            (817, self.fate.xian_mo_31024_triggered),
            (818, self.fate.xian_mo_31026_triggered),
            (822, self.fate.xian_mo_30025_chai_zhao),
            (806, diagnostic.defense_decay),
            (810, diagnostic.agility_gained),
            (9997, i64::from(diagnostic.own_turn)),
            (9900002, self.mirage_ronghui.temporary_copy_depth),
            (9900003, self.ronghui.dong_huang_copy_guard),
            (9900007, self.ronghui.five_elements_dream_copy_guard),
        ]
    }

    pub(super) fn machine_buffs_with(&self, diagnostic: &BuffCounters) -> BTreeMap<i64, i64> {
        BTreeMap::from(self.machine_buff_entries(diagnostic))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::FixtureExpected;
    use crate::replay::tests::{basic_attack_test_card, filler_cards, minimal_fixture};
    use std::collections::HashSet;

    fn machine_buff_ids() -> Vec<i64> {
        let fixture = minimal_fixture(
            filler_cards(basic_attack_test_card()),
            filler_cards(basic_attack_test_card()),
            FixtureExpected {
                winner_side: PlayerSide::P1,
                actor_turn_count: 1,
                hp_delta_p1_minus_p2: 0,
                final_hp: None,
                final_life: None,
                life_damage: None,
            },
        );
        let state = ReplayState::test_from_fixture(&fixture);
        let entries = state
            .actor(PlayerSide::P1)
            .machine_buff_entries(&ZERO_BUFF_COUNTERS);

        entries.into_iter().map(|(buff_id, _)| buff_id).collect()
    }

    #[test]
    fn machine_buff_ids_are_unique() {
        let mut seen_ids = HashSet::new();
        for buff_id in machine_buff_ids() {
            assert!(
                seen_ids.insert(buff_id),
                "duplicate machine_buffs entry for BuffType ID {buff_id}"
            );
        }
    }

    #[cfg(feature = "private-fixtures")]
    #[test]
    fn machine_buff_ids_match_archive_without_key_map_overlap() {
        use serde_json::Value;

        const POST_ARCHIVE_ORIGINAL_BUFF_IDS: [i64; 25] = [
            792, 793, 794, 795, 806, 810, 811, 813, 814, 815, 816, 817, 818, 819, 820, 822, 825, 826, 827,
            828, 829, 830, 831, 832, 833,
        ];

        let seen_ids: HashSet<_> = machine_buff_ids().into_iter().collect();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("engine-rust has repo root parent");
        let key_map: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join("battle-evaluator/generated/buff-id-rust-key-map.json"))
                .expect("read buff-id-rust-key-map.json"),
        )
        .expect("parse buff-id-rust-key-map.json");
        let mapped_ids: HashSet<i64> = key_map["entries"]
            .as_array()
            .expect("buff-id-rust-key-map.entries array")
            .iter()
            .map(|entry| entry["buffTypeId"].as_i64().expect("entry.buffTypeId"))
            .collect();
        const SHARED_WITH_KEY_MAP: [i64; 2] = [204, 358];
        let overlaps: Vec<i64> = seen_ids
            .iter()
            .copied()
            .filter(|id| mapped_ids.contains(id) && !SHARED_WITH_KEY_MAP.contains(id))
            .collect();
        assert!(
            overlaps.is_empty(),
            "machine_buffs overlaps buff-id-rust-key-map.json IDs: {overlaps:?}"
        );

        let archive: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join("battle-evaluator/generated/buff-category-archive.json"))
                .expect("read buff-category-archive.json"),
        )
        .expect("parse buff-category-archive.json");
        let archive_ids: HashSet<i64> = archive["buffs"]
            .as_object()
            .expect("buff-category-archive.buffs object")
            .values()
            .map(|entry| entry["id"].as_i64().expect("archive entry id"))
            .collect();

        let current_buff_config: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join("research/original-game/extracted/current/BuffConfig.json"))
                .expect("read extracted/current/BuffConfig.json"),
        )
        .expect("parse extracted/current/BuffConfig.json");
        let current_config_ids: HashSet<i64> = current_buff_config["records"]
            .as_array()
            .expect("BuffConfig.records array")
            .iter()
            .filter_map(|record| record.get("type")?.get("value")?.as_i64())
            .collect();

        let allowlist: HashSet<i64> = POST_ARCHIVE_ORIGINAL_BUFF_IDS.into_iter().collect();
        for &buff_id in &seen_ids {
            if archive_ids.contains(&buff_id) {
                continue;
            }
            assert!(
                allowlist.contains(&buff_id) && current_config_ids.contains(&buff_id),
                "machine_buffs ID {buff_id} missing from buff-category-archive.json and not an allowlisted current BuffConfig.json ID"
            );
        }
        for &allowed_id in &POST_ARCHIVE_ORIGINAL_BUFF_IDS {
            assert!(
                seen_ids.contains(&allowed_id),
                "stale POST_ARCHIVE_ORIGINAL_BUFF_IDS allowlist entry {allowed_id}"
            );
        }
    }
}
