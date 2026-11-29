//! Numeric original BuffType values at detailed replay boundaries.
//! Diagnostic counters are observed by the replay tooling only.
use super::{Element, ReplayPlayer};
use std::collections::BTreeMap;

#[derive(Default, Clone, Debug)]
pub(super) struct BuffCounters {
    pub(super) attacks_at_last_turn_end: i64,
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

impl ReplayPlayer {
    pub(super) fn machine_buffs(&self) -> BTreeMap<i64, i64> {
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
        BTreeMap::from([
            (200, self.sword.cloud_sword_soft_heart),  // YunJianRouXin
            (201, self.fate.spirit_gathering_mindset), // JuLingXinFa
            (205, self.fate.plum_blossom_twice),       // MeiKaiErDu
            (207, self.astrology.star_chess_break),    // XingYi_Duan
            (210, self.music.compassionate_tune),
            (218, self.chance.di_xuan_gui),             // DiXuanGui
            (219, self.fate.first_strike),              // XianFaZhiRen
            (220, self.fate.vitality_bloom),            // ShengJiZhanFang
            (222, self.chance.po_kong_diao),            // PoKongDiao
            (223, self.chance.an_xing_bian_fu),         // AnXingBianFu
            (224, self.chance.jin_mao_shu),             // JinMaoShu
            (225, self.chance.qi_cai_ling_he),          // QiCaiLingHe
            (226, self.chance.tun_tian_chi_yan_shou),   // TunTianChiYanShou
            (227, self.chance.shi_xu_ling_shou),        // ShiXuLingShou
            (228, self.sword.sword_intent_circulation), // JianYiLiuZhuan
            (229, self.sword.dark_void_sword_formation_art), // MingKongJianZhenJue
            (230, self.sword.spirit_sword_mindset),     // LingJianXinFa
            (231, self.fate.fire_phoenix_revive_hp),    // YuHuoFengHuang
            (232, self.sword.cloud_step),               // BuYueDengYun
            (233, self.chance.pang_xian_li),
            (235, self.chance.ying_xiao_tu),
            (236, self.chance.you_ming_xu_hun_quan), // YouMingXuHunQuan
            (249, self.elements.primordial_infinity_formation), // HunYuanWuJiZhen
            (261, self.sword.frenzy_sword_zero),     // KuangJianLingShi
            (262, self.sword.hundred_bird_spirit_sword_art),
            (263, self.astrology.thunder_mindset), // LeiTingXinFa
            (265, self.dream_mirage.spirit_cat_cloud), // LingMaoTaYun
            (267, self.elements.earth_cliff_counter), // DuanYa
            (268, self.mirage_ronghui.cannot_gain_hp), // WuFaJiaShengMing
            (269, self.fate.generating_interaction_upgrade), // XiangShengXiangCheng
            (272, self.elements.five_elements_marrow_art), // WuXingTianSuiJue
            (277, self.music.immortal_binding_vine), // FuXianGuTeng
            (279, self.music.devouring_ancient_vine), // ShiXianGuTeng
            (282, self.formations.hard_branch_bamboo), // YingZhiZhu
            (283, self.beng.beng_quan_chuo),
            (284, self.beng.beng_quan_defense),
            (285, self.beng.beng_quan_bounce),
            (286, self.beng.beng_quan_han),
            (287, self.beng.beng_quan_chan),
            (288, self.beng.beng_quan_tu),
            (289, self.beng.beng_quan_meridian), // BengQuanJieMai
            (293, self.beng.beng_quan_flash_agility), // BengQuanShanJi
            (294, self.beng.beng_quan_startled_touch),
            (295, self.beng.beng_mei_mindset),
            (296, self.turn.spirit_turtle_footwork), // LingGuiMiZongBu
            (297, self.beng.beng_tian_step),
            (299, self.status.poison_immunity), // BaiDuBuQin
            (305, self.sword.frenzy_sword),     // KuangJian
            (309, self.fate.half_anima),        // BanDianLingQi
            (310, self.turn.current_turn_ignore_defense), // BenLunWuShiFangYu
            (311, star_mask),
            (312, self.music.music_cards_played),
            (313, self.hp_mutation.add_hp_count),
            (314, self.fate.swift_sword_shadow), // JianLingJiYing
            (315, self.turn.extra_actions), // ExActionAgain (pending, before chase consumption)
            (317, self.astrology.star_erosion), // BeiXingShi
            (319, self.turn.next_card_anima_cost_reduction), // XiaZhangPaiLingQiJianHao
            (320, self.turn.next_card_action_again), // XiaZhangPaiZaiCiXingDong
            (321, self.status.cannot_act),  // WuFaXingDong
            (
                323,
                self.turn.attack_segments_performed - self.diagnostic.attacks_at_last_turn_end,
            ),
            (324, self.turn.lost_defense_count),
            (325, self.core.lost_max_hp_count),
            (326, self.diagnostic.attacks_received),
            (327, self.elements.next_card_activate_element), // XiaZhangPaiJiHuoWuXing
            (328, self.elements.metal_cauldron_drop),        // JuDingLuo
            (329, self.sword.frenzy_sword_double_effect),    // ShuangLong
            (330, element),
            (331, self.sword.next_cards_as_frenzy_sword), // XiaZhangPaiSuanZuoKuangJian
            (332, self.formations.array_echo_persistent_card),
            (333, self.turn.dan_ka_gong_ji_ji_shu), // DanKaGongJiJiShu
            (334, self.elements.no_sharpness_for_attack), // BuHaoFengRui
            (336, self.fate.reverse_card_direction),      // FanZhuanChuPai
            (339, self.astrology.hexagram_effective_count),
            (341, self.fate.flame_soul_return), // YanHunGuiFu
            (342, self.elements.swift_burn_seal),
            (343, self.sword.cloud_sword_heart), // YunJianZhiXin
            (346, self.beng.return_to_simplicity), // FanPuGuiZhen
            (347, self.beng.consumed_beng_quan_chuo), // XiaoHaoBengQuanChuo
            (348, self.beng.momentum_before_attack), // QiRuoXuanHe
            (349, self.beng.momentum_multiplier), // QiShiBeiLv
            (350, self.turn.spirit_turtle_footwork_triggered), // LingGuiMiZongBuShengXiao
            (353, self.beng.unceasing_momentum), // QiShiBuJue
            (354, self.status.drunken_leisure),  // ZuiWoXiaoYao
            (355, self.beng.beng_quan_double_shadow), // BengQuanShuangYing
            (356, self.sword.hundred_beast_spirit_sword_formation), // BaiShouLingJianZhen
            (357, self.sword.frenzy_dragon_swallows_cloud), // KuangLongTunYun
            (359, self.status.leaf_pluck_flying_leaf), // ZhaiHuaFeiYe
            (362, self.fate.sheng_qi_ling_ren),  // ShengQiLingRen
            (363, self.turn.used_card_count),
            (364, self.fate.wild_ferry_seal), // YeDuZhiYin
            (365, self.chance.san_wei_huan),  // SanWeiHuan
            (
                366,
                i64::from(self.sword.hundred_beast_spirit_sword_formation_triggered),
            ), // BaiShouLingJianZhenShengXiao
            (368, self.status.min_night),     // MinYe
            (371, self.turn.adaptation),      // ShunYing
            (373, self.fate.heavenly_secret_reverse), // NiShi
            (375, self.formations.body_observation), // ChaTi
            (377, self.formations.fortune_avoid_misfortune), // TianYunBiXiong
            (378, self.fate.fortune_seek_auspicious), // TianYunQuJi
            (384, self.formations.forge_bone_attacks), // DuanGu
            (385, self.turn.battle_physique_gain_count),
            (386, self.status.mystic_soul), // XuanXinZhanPo
            (388, self.dream_mirage.dragon_extra_action_immunity), // Long
            (389, self.turn.jump_to_previous_card), // TiaoZhiShangZhang
            (391, self.fate.mystic_heart_enter_profound), // MinXinRuXuan
            (392, self.hp_mutation.appetite), // ShiYu
            (399, self.fate.xian_guo_bao_zong), // XianGuoBaoZong
            (411, self.mirage_ronghui.infinity_plate),
            (412, self.mirage_ronghui.six_yao_fan_damage), // XingYueQianKunShan
            (413, self.elements.five_elements_gourd), // TianSuiHuLu
            (414, self.mirage_ronghui.counter_element_anima), // HunYuanNiKeZhen
            (
                415,
                self.elements.wood_spirit_all_growth * self.elements.wood_spirit_all_growth_attack,
            ), // WanWuShengZhang
            (416, self.mirage_ronghui.molten_ring), // KunWuRongHuoHuan
            (417, self.mirage_ronghui.first_hp_loss_reward), // MingYeMiZongBu
            (419, self.mirage_ronghui.first_hp_loss_reward_triggered), // MingYeMiZongBuShengXiao
            (420, self.mirage_ronghui.crash_fist_star_seize), // BengQuanDuoXing
            (422, self.diagnostic.star_forge_attack_bonus), // XingChengDuanGuJue
            (423, self.mirage_ronghui.counter_element_defense), // HunYuanNiKeZhenJiaFang
            (426, self.mirage_ronghui.last_turn_start_hp),
            (427, self.mirage_ronghui.this_turn_start_hp),
            (429, self.mirage_ronghui.nine_heavens_revive), // TianNvBaiYuLun
            (430, self.mirage_ronghui.pan_gu_fu),      // PanGuFu
            (431, self.mirage_ronghui.double_hp_at_turn_start), // NvWaShi
            (432, self.ronghui.alchemy_pot),           // LianYaoHu
            (434, self.ronghui.five_emperors_upgrade), // KongTongYin
            (439, i64::from(self.astrology.pending_anima_hexagram)), // LingGuaZiYanYiChuFa
            (440, self.status.yin_fu),                 // YinFuYuJian
            (441, self.status.back_solitude),          // BeiGu
            (442, self.status.strike_void),            // JiXu
            (445, self.diagnostic.spirit_control_tune), // YuLingQu
            (446, self.sword.cloud_sword_heaven_cycle), // YunJianZhouTian
            (447, self.ronghui.earth_fiend_defense),   // TianJiDiSha
            (448, self.ronghui.spirit_sparrow_behind), // LingQueZaiHou
            (449, self.ronghui.two_polarity_vajra),    // LiangYiJinGangZhen
            (450, self.ronghui.star_chess_jump),       // XingYiTiao
            (451, self.ronghui.all_cards_action_again), // TianSuiKuangWuQu
            (452, self.elements.wood_healing_formation), // MuLingLiaoYuZhen
            (453, self.ronghui.momentum_formation),    // ShiLingZhen
            (455, self.ronghui.free_and_easy_tune),    // BengTianXiaoYaoQu
            (457, self.ronghui.snow_lotus_mirror),     // XuanYuXueLian
            (458, self.ronghui.yellow_bird_cost_reduction), // LingQueZaiHouJiaLingQi
            (460, self.ronghui.thunder_tune),          // QinTianPiLiQu
            (462, self.mirage_ronghui.action_again_ignores_binding), // WuShiKunXianKunFu
            (477, self.fate.resonance_mystic_heart_enter_profound), // GongMingMingXinRuXuan
            (479, self.dream_mirage.flowing_merciless), // LiuShuiWuQin
            (480, self.dream_mirage.star_shift),       // HuanDouZhuanJiaXingWei
            (483, self.dream_mirage.repeat_next_fire_or_earth), // JvYan
            (484, self.dream_mirage.extra_water_momentum_turn_end), // BoLan
            (485, self.dream_mirage.return_sharpness), // FanHuanFengRui
            (487, self.dream_mirage.star_shift_attack), // DouZhuanPlus
            (488, self.dream_mirage.excess_physique_hp), // DuanGuPlusHp
            (489, self.dream_mirage.excess_physique_damage), // DuanGuPlusDmg
            (490, self.mirage_ronghui.mirage_anima_attack_cards), // QiChenDanTianPlus
            (492, self.sword.all_purpose_sword),       // WanNengJian
            (493, self.turn.attack_segments_performed),
            (494, self.diagnostic.chan_plus), // ChanPlus
            (495, self.dream_mirage.turn_hp_gained),
            (496, self.fate.five_elements_gathering_triggered), // WuXingJuLingYiChuFa
            (
                498,
                self.mirage_ronghui.mirage_internal_injury_amplifier_turns,
            ), // LuoHuaYouYiPlus
            (521, self.astrology.anima_to_star_power),          // LingQiGaiWeiXingLi
            (522, self.diagnostic.hexagram_gained),
            (
                523,
                self.turn.next_attack_bonus - self.diagnostic.star_forge_attack_bonus,
            ), // XiaCiGongJiDuoGong
            (543, self.fate.next_anima_gain_bonus), // XiaCiJiaLingQiDuoJia
            (544, self.fate.next_damage_internal_injury), // XiaCiGongJiShiJiaNeiShang
            (546, self.sword.next_cards_as_frenzy_sword_effective_count), // XiaZhangPaiSuanZuoKuangJianCengJi
            (560, self.fate.next_card_downgrade),                         // XiaCiPaiJiangJi
            (561, self.turn.action_again_blocked_turns), // BenHuiHeWuFaZaiCiXingDong
            (569, self.mirage_ronghui.mirage_sharpness_conversion_turns), // HuoLingYinPlus
            (570, self.mirage_ronghui.mirage_water_defense_cap), // TuLingZhenPlus
            (572, self.turn.keyin_shan_feng),            // KeYinShanFeng
            (574, self.fate.ke_yin_jing_lei),            // KeYinJingLei
            (578, self.turn.blood_shadow),               // KeYinXueYing
            (580, self.sword.sword_formation_count),
            (586, self.diagnostic.chan_plus_triggered), // ChanPlusChuFa
            (590, self.mirage_ronghui.internal_injury_extra_triggers), // NeiShangDuoChuFa
            (591, self.mirage_ronghui.ordinary_sword_action_again_cards), // HuanQinZhuoJianZaiCiXingDong
            (595, self.fate.mirage_vitality_bloom_heal),                  // HuanShengJiZhanFang
            (610, i64::from(self.diagnostic.momentum_agility_trigger)),
            (612, self.chance.cannot_revive), // JinZhiFuHuo
            (628, self.dream_mirage.anima_gain_defense), // JiaLingQiShiJiaFang
            (629, self.dream_mirage.defense_ledger),
            (631, self.elements.dream_two_polarity_hp), // MengLiangYiJiaShengMing
            (632, self.elements.dream_two_polarity_defense), // MengLiangYiJiaFang
            (634, self.dream_mirage.rear_move_card_used_count),
            (635, self.dream_mirage.dream_reflection), // MengFanZhenJianGong
            (637, self.dream_mirage.snake_shadow),     // SheYing
            (638, self.dream_mirage.dream_star_board), // MengXingLuoQiBu
            (639, self.dream_mirage.dream_star_board_low_realm), // MengXingLuoQiBuDiJingJie
            (640, self.dream_mirage.action_again_sharpness), // ZaiCiXingDongJiaFengRui
            (641, self.dream_mirage.temporary_water_double), // ShuiShiLinShiJiaBei
            (642, self.dream_mirage.temporary_water_ledger), // JiLuLinShiShuiShi
            (643, self.dream_mirage.temporary_anima_ledger), // JiLuLinShiLingQi
            (645, self.elements.wood_thorn),           // MuCi
            (646, self.dream_mirage.attack_bonus_to_thorns), // JiaGongZhuanMuCi
            (647, self.dream_mirage.dream_mystic_footwork), // MengLingXuan
            (648, self.dream_mirage.total_anima_gained),
            (649, self.dream_mirage.dream_cliff), // MengDuanYa
            (650, self.dream_mirage.turn_start_defense), // HuiHeKaiSHiJiaFang
            (652, self.dream_mirage.five_elements_marrow_infinite), // MengTianSui
            (653, self.dream_mirage.five_elements_marrow), // MengTianSuiDiJingJie
            (654, self.dream_mirage.dream_mystic_footwork_blocked), // MengLingXuanBuChuFa
            (655, self.dream_mirage.dream_mystic_footwork_triggered), // MengLingXuanChuFaCiShu
            (660, self.diagnostic.peak_hp),
            (661, self.diagnostic.momentum_lost),
            (663, self.dream_mirage.consume_next_card), // ShiYongXiaZhangPaiHouXiaoHao
            (664, self.dream_mirage.withered_tree_used_count), // MengKuMuJiShu
            (668, self.elements.attack_life_drain),     // GongJiXiQuShengMing
            (
                669,
                self.dream_mirage.double_next_sword_intent_and_attack_bonus,
            ), // XiaCiGongJiShouShuangBeiJianYiJiaGongJiaCheng
            (670, self.dream_mirage.cloud_sea_on_formation), // ShiYongJianZhenJiaYunHai
            (671, self.sword.upgrade_next_frenzy_sword), // ShengJiXiaCiKuangJian
            (672, self.dream_mirage.lost_max_hp_event_count),
            (673, self.dream_mirage.next_hp_gain_defense), // XiaCiHaoShengMingJiaFang
            (674, self.dream_mirage.hp_gain_defense),      // HaoShengMingJiaFang
            (675, self.dream_mirage.momentum_before_every_attack), // GongJiJiaQiSHi
            (676, self.dream_mirage.sword_used_count),
            (677, self.dream_mirage.dream_unmoving_formation), // MengBuDongJinGangZhen
            (678, self.beng.beng_quan_fu_hu),                  // BengQuanFuHu
            (680, self.fate.instant_shadow_strike),            // ShunYingJi
            (681, self.dream_mirage.dream_dance_countdown),    // MengKuangWuQu
            (682, self.dream_mirage.dream_flying_cloud_pill),  // MengFeiYunDan
            (683, self.dream_mirage.dream_extra_action_lock),  // MengKunXian
            (684, self.dream_mirage.dream_great_return_pill),  // MengDaHuanDan
            (685, self.dream_mirage.dream_tune_immunity),      // MengZhuanXian
            (686, self.dream_mirage.dream_star_board_triggered), // MengXingLuoHuaShenChuFaCiShu
            (
                687,
                self.dream_mirage.next_beng_quan_additional_attack - self.diagnostic.chan_plus,
            ), // XiaZhangBengQuanZhuiJiaGongJi
            (
                688,
                self.dream_mirage.next_beng_quan_additional_attack_triggered
                    - self.diagnostic.chan_plus_triggered,
            ), // XiaZhangBengQuanZhuiJiaGongJiYiChuFa
            (689, self.dream_mirage.sword_energy_on_sword),    // MengWanFa
            (690, self.dream_mirage.dream_fire_formation),     // MengHuoZhen
            (691, self.diagnostic.negative_status_lost),       // JiLuSHiQuFuMian
            (692, self.dream_mirage.sword_intent_gain_defense), // JiaJianYiJiaFang
            (695, self.fate.mirror_shadow), // JingZhongXuanYing
            (696, self.fate.roaming_dragon_triggered), // WanRuoYouLongShengXiao
            (700, self.astrology.lost_hexagram),
            (701, self.astrology.dream_thunder_hexagram), // MengYuLei
            (703, self.dream_mirage.snake_card_used_count), // SnakeCardUsed
            (704, self.dream_mirage.calamity_skip_mask),  // MengEJie
            (705, self.dream_mirage.dream_forge_fist),    // MengDuanQuan
            (707, self.dream_mirage.next_beng_quan_physique), // XiaZhangBengQuanJiaTiPo
            (709, self.dream_mirage.dream_mystic_footwork_high), // MengLingXuanHuaShenQi
            (710, self.dream_mirage.hp_gain_event_count),
            (711, self.dream_mirage.defense_gain_event_count),
            (712, self.dream_mirage.sharpness_gain_event_count),
            (713, self.turn.anima_gain_count),
            (714, self.elements.water_momentum_gain_count),
            (715, self.dream_mirage.defense_gain_damage_low), // JiaFangZaoChengShangHai
            (716, self.dream_mirage.dream_defense_gain_damage), // MengKuiRanBuDong
            (717, self.dream_mirage.used_five_elements_count),
            (718, self.dream_mirage.healing_turn_end_frenzy), // MengKuangEr
            (720, self.dream_mirage.cloud_sword_used_count),
            (721, self.dream_mirage.total_sharpness_gained),
            (722, self.dream_mirage.total_water_momentum_gained),
            (723, self.dream_mirage.total_momentum_gained),
            (724, self.turn.wind_spirit_body_forge_count), // FengLingDuanQuJiShu
            (
                727,
                self.turn.spirit_control_anima_gain_defense - self.diagnostic.spirit_control_tune,
            ), // YuLingXinFaJiaLingQiShiJiaFang
            (728, self.turn.spirit_control_anima_loss_defense), // YuLingXinFaHaoLingQiShiJiaFang
            (730, self.formations.soul_injury_curse_formation), // ShangHunZhouZhenShiJiaNeiShangCiShu
            (731, self.turn.attack_applies_internal_injury_turns), // GongJiShiShiJiaNeiShangHuiHeShu
            (732, self.elements.seal_suppressing_mindset),         // ZhenYinXinFa
            (733, self.turn.wood_spring_turns),                    // MuLingChunFengFuHuiHeShu
            (734, self.status.drunken_fist_stance),                // ZuiQuanJiaShi
            (735, self.beng.next_beng_quan_hp_cost_damage), // XiaCiBengQuanHaoShengMingShiZaoChengDengLiangShangHai
            (736, self.turn.hp_cost_cards_used),
            (738, self.turn.successful_action_again_total),
            (739, self.sword.hundred_bird_trailing_shadow_art), // BaiNiaoYeYingJue
            (740, self.turn.agility_gain_damage),               // PingXuYuFeng
            (741, self.fate.sword_formation_guard),             // JianZhenHuTi
            (742, self.formations.spirit_formation_echo),       // LingZhenHuiXiang
            (743, self.fate.chan_xin_ju_ling_triggered),        // ChanXinJuLingYiChuFa
            (744, self.fate.yan_qi),                            // YanQi
            (745, self.core.temporary_guard),                   // TempHuTi
            (746, self.fate.qi_xing_lian_zhu),                  // QiXingLianZhu
            (751, self.fate.feng_ling_zhan_yi),                 // FengLingZhanYi
            (752, self.fate.vermilion_bird_tear),               // ZhuQueZhiLei
            (753, self.status.flame_heart_urging),              // DengYanCuiXin
            (754, self.fate.hot_blood_to_qi_triggered),         // ReXueHuaQiYiChuFa
            (755, self.sword.frenzy_sword_cloud_gathering),     // KuangJianYunJi
            (756, self.ronghui.fu_yun_lian_huan_bu),            // FuYunLianHuanBu
            (757, self.sword.yun_jian_mao_ying),                // YunJianMaoYing
            (759, self.status.yin_fu_jue_zhen),                 // YinFuJueZhen
            (762, self.ronghui.ling_xuan_bu_xi),                // LingXuanBuXi
            (763, self.astrology.lei_shan_er_du),               // LeiShanErDu
            (764, self.fate.wu_jing_gua_yan),                   // WuJingGuaYan
            (765, self.fate.xing_yuan),                         // XingYuan
            (766, self.elements.used_water_spirit_card),
            (767, self.fate.wu_you_ling_niang), // WuYouLingNiang
            (768, self.fate.cu_ju_fei_xi),      // CuJuFeiXi
            (769, self.beng.pending_momentum_bonus),
            (770, self.fate.jie_quan_shi),      // JieQuanShi
            (771, self.fate.tian_yan_feng_ling_duan_qu), // TianYanFengLingDuanQu
            (772, self.fate.qi_xing_jie_ming),  // QiXingJieMing
            (773, self.astrology.zi_mang_xing_bao), // ZiMangXingBao
            (778, self.fate.xing_yi_lian),      // XingYiLian
            (780, self.beng.beng_quan_fei_zhou), // BengQuanFeiZhou
            (781, self.fate.normal_attack_copy_previous), // PuGongFuZhiShangYiZhangPai
            (
                782,
                i64::from(self.identity.xian_mo_strategies.contains(&5004)),
            ), // PuGongJiaShenFa
            (784, self.fate.dragon_first_attack_stealth), // LongYingQianDun
            (785, self.fate.normal_attack_bonus_and_exhaust), // XiaCiPuGongJiaGongXiaoHao
            (786, self.fate.normal_attack_guard_and_exhaust), // XiaCiPuGongHuTiXiaoHao
            (790, self.ronghui.tian_sui_ni_ke_jue), // TianSuiNiKeJue
            (791, self.mirage_ronghui.mirage_water_defense_uncapped), // HuanTuLingZhenYiChuShangXian
            (792, self.fate.xian_mo_11003_wuxing_upgrades),           // WuXingMiJuanShengJi
            (793, self.fate.xian_mo_5011_pending_pu_gong),            // XiaCiPuGongXiaoHao
            (794, self.fate.xian_mo_13006_triggered),                 // ZhuiJiKeWenYiChuFa
            (795, self.turn.own_turn_count),
            (806, self.diagnostic.defense_decay),
            (810, self.diagnostic.agility_gained),
            (9997, i64::from(self.diagnostic.own_turn)),
            (9900002, self.mirage_ronghui.temporary_copy_depth), // KunLunJingTimes
            (9900003, self.ronghui.dong_huang_copy_guard), // DongHuangZhongTimes
            (9900007, self.ronghui.five_elements_dream_copy_guard), // WuXingWangYouMengCiShu
        ])
    }
}
