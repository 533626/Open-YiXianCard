use super::deck_start::apply_deck_start_talent_effects;
use super::original_config::{
    can_upgrade_original_battle_deck_card, original_card_definition,
    original_card_desc_contains_action_again, upgrade_original_card,
};
use super::player::prepare_fixture_deck_card;
use super::support::{
    fate_strategy_131_elements, is_cloud_sword, normalized_base_id, opponent_side,
    wu_xing_count_in_deck,
};
use super::ReplayState;
use crate::model::{CardDefinition, PlayerSide};

fn dark_heart_mark_from_talent(talent: i64) -> Option<(i64, i64)> {
    match talent {
        150 => Some((1, 1)),
        10_150 => Some((2, 2)),
        20_150 => Some((2, 2)),
        30_150 => Some((3, 3)),
        _ => None,
    }
}

fn abundant_momentum_from_talent(talent: i64) -> Option<(i64, i64)> {
    match talent {
        145 => Some((1, 0)),
        10_145 => Some((1, 1)),
        20_145 => Some((1, 2)),
        30_145 => Some((1, 3)),
        _ => None,
    }
}

impl<const OBSERVE: bool> ReplayState<OBSERVE> {
    pub(super) fn apply_battle_start_opening_effects(
        &mut self,
        fixture: &crate::fixture::BattleFixtureView<'_>,
    ) {
        let first_side = fixture.first_player_side;
        let second_side_pre = opponent_side(first_side);
        let deferred_stance = {
            let second = self.actor(second_side_pre);
            (second.beng.quan_stance, second.beng.gun_stance)
        };
        {
            let second = self.actor_mut(second_side_pre);
            second.beng.quan_stance = 0;
            second.beng.gun_stance = 0;
        }
        for actor_side in [first_side, opponent_side(first_side)] {
            if actor_side == second_side_pre {
                let second = self.actor_mut(second_side_pre);
                second.beng.quan_stance = deferred_stance.0;
                second.beng.gun_stance = deferred_stance.1;
            }
            // LastTurnStartHp 由各 actor 在自身 OnBattleStarted 起点采样
            // （BattleCharacter，前置仅星位与 QiShiShangXian 等
            // HP-neutral setup）；次位开局在首位完整开局之后才启动
            // 故次位必须采
            // 首位开局伤害之后的 HP。两方 upfront 预采会在首位开局伤血
            // 时给次位留 stale 值。oracle：pa_5994d1c7
            // （首位 11000018 反射 6 点，原版 p2.Last=98，预采 104）。
            self.initialize_last_turn_start_hp(actor_side);
            let hp = self.actor(actor_side).core.hp;
            self.record_diagnostic(actor_side, |d| d.peak_hp = hp);
            let player_fixture = match actor_side {
                PlayerSide::P1 => &fixture.players.p1,
                PlayerSide::P2 => &fixture.players.p2,
            };
            // 梦·飞枭灵芝 guarantees the same last stand as 17 when going
            // second. A tie or an explicit 17 must not grant another charge.
            if actor_side != first_side
                && player_fixture.permanent_buff_temp_datas.get("20078").copied().unwrap_or(0) > 0
            {
                let intent = &mut self.actor_mut(actor_side).fate.last_stand_intent;
                *intent = (*intent).max(1);
            }
            // 牌组升级（虎体 talent 125 / 孤虚金书 talent 198 + FS338）在
            // 该 actor 自己的 OnBattleStarted 天赋循环里执行，早于本 actor
            // 的 [开局] 效果；而次位 actor 的整个 OnBattleStarted 晚于首位
            // actor（BattleExecuter-1721 await firstCharacter
            // .OnBattleStarted 之后才启动 secondCharacter）。因此首位
            // actor 的 [开局] 降级（369 梦•厄劫缠身 / 11000018 厄劫缠身）
            // 先作用于次位 actor 的牌组，被降级的牌随后被次位的虎体/孤虚
            // 金书再次升回。oracle 锚点：mirror-32299000
            // pa_5368cbb2 cp1（5010014 vs 引擎 5000014。
            // 虎体把 5000014 升回 5010014）、pa_856376b6
            // cp10（20215 vs 引擎 10215：厄劫缠身先降 215，孤虚金书再逐级
            // 升到 20215 停在 noUpgrade）。
            self.place_dream_star_shift_star_slots_at_battle_start(actor_side);
            self.apply_actor_deck_start_effects(actor_side, player_fixture, fixture);
            // BattleCharacter.OnBattleStarted applies each actor's opening
            // effects as one ordered boundary.
            // These talent families must follow the fixture's original
            // talent-list order. 储纳灵气 can therefore trigger 风灵锻躯
            // before a later 筋骨健壮 samples current physique. Grouping all
            // healthy-bones ranks ahead of all stored-anima ranks loses one HP
            // at the threshold (HF 6152/aa21/bf90).
            // Talent 179（入冥）belongs to the same OnBattleStarted talent switch
            // (case 179 / case 183) and must execute in talent order.
            // 冥心烙印（talent 150 系，case 150）与搏命之勇（171，case 171）同属该
            // switch（BattleCharacter-1160 `switch (current % 10000)`），必须按天赋表
            // 顺序内联执行，不能挪到循环后的独立 pass：其内伤/外伤经 415 疯魔架势
            // 钩子涨体魄，会被后位的筋骨健壮（176 系，case 176
            // FloorToInt(TiPo/otherParams[1])）采样。oracle 锚点。
            // pa_1eb91a7d（天赋 [178,179,10144,20150,30176]）：179 先
            // +1 体魄（70→71），20150 的内伤再 +2（71→73），30176 采样
            // floor(73/6)=12；循环后置只采到 71/6=11，少 1 血。
            // 150/171 仍先于 FateStrategyFunctions.OnBattleStart（天赋循环在命运函数
            // 之前）：其开局内伤触发 修玄不泯(177) 回血，会改变后续 fate 27
            // （生命+X%）采样的当前 HP。oracle 锚点：mirror-32299000
            // pa_b578c6b2 cp0（p2 maxHp 131 = 106+12 体魄
            // +13（27: 111×12/100），引擎原 130 = 106+12+12（27 误采样
            // 177 回血前的 106）；hp 124 vs 123）。
            for talent in &player_fixture.talents {
                match talent {
                    220 => {
                        let actor = self.actor(actor_side);
                        let board = super::support::active_deck_cards(actor)
                            .filter(|card| is_cloud_sword(actor, card)).count();
                        let hand = player_fixture.hand_cards.iter()
                            .filter_map(|id| original_card_definition(*id))
                            .filter(|card| is_cloud_sword(actor, card)).count();
                        let cap = if player_fixture.talents.contains(&222) { 5 } else { 3 };
                        self.gain_anima(actor_side, ((board + hand) / 2).min(cap) as i64);
                    }
                    273 => self.actor_mut(actor_side).fate.xing_yuan += 3,
                    277 => {
                        let gain = 3 * wu_xing_count_in_deck(self.actor(actor_side));
                        if gain > 0 {
                            self.modify_actor_max_hp(actor_side, gain);
                            self.modify_actor_hp(actor_side, gain, false, false);
                        }
                    }
                    279 => self.actor_mut(actor_side).formations.spirit_formation_echo += 1,
                    179 => {
                        self.apply_battle_start_meditation_healing(player_fixture, actor_side);
                    }
                    183 => {
                        let amount = 1
                            + i64::from(player_fixture.fate_strategies.contains(&166))
                            + i64::from(player_fixture.xian_mo_strategies.contains(&23062));
                        self.apply_physique_amount(actor_side, amount);
                    }
                    13 | 10_013 | 20_013 | 30_013 => {
                        let amount = match talent {
                            13 | 10_013 => 1,
                            20_013 => 2,
                            30_013 => 3,
                            _ => unreachable!(),
                        };
                        self.gain_anima(actor_side, amount);
                    }
                    16 | 10_016 | 20_016 | 30_016 => {
                        self.modify_sword_intent(actor_side, if *talent == 30_016 { 2 } else { 1 });
                    }
                    150 | 10_150 | 20_150 | 30_150 => {
                        if let Some((internal_injury, recovery)) =
                            dark_heart_mark_from_talent(*talent)
                        {
                            self.add_actor_negative_status(actor_side, 100, internal_injury);
                            let recovery_before = self.actor(actor_side).status.recovery;
                            self.actor_mut(actor_side).status.recovery += recovery;
                            self.record_counter_transition(
                                actor_side,
                                "状态",
                                "recovery",
                                "恢复",
                                recovery_before,
                                self.actor(actor_side).status.recovery,
                            );
                        }
                    }
                    171 => {
                        self.gain_attack_bonus(actor_side, 1);
                        self.add_actor_negative_status(actor_side, 105, 1);
                    }
                    176 | 10_176 | 20_176 | 30_176 => {
                        let divisor = match talent {
                            176 => 10,
                            10_176 => 9,
                            20_176 => 7,
                            30_176 => 6,
                            _ => unreachable!(),
                        };
                        let gain = self.actor(actor_side).core.physique / divisor;
                        if gain > 0 {
                            self.modify_actor_hp(actor_side, gain, false, false);
                        }
                    }
                    _ => {}
                }
            }
            self.apply_innate_mark_element_activation(player_fixture, actor_side);
            if player_fixture.talent_resonance_id == Some(116) {
                let flags = player_fixture.resonance_talent_flags.get("116").copied().unwrap_or(0);
                let gain = if flags & 2 != 0 { 2 } else { flags & 1 };
                if gain > 0 {
                    self.gain_attack_bonus(actor_side, gain);
                }
            }
            if player_fixture.talent_resonance_id == Some(122) {
                let saved = player_fixture.permanent_buff_temp_datas.get("10037").copied().unwrap_or(0);
                if saved > 0 {
                    self.gain_hexagram(actor_side, saved);
                }
            }
            if player_fixture.talents.contains(&134) {
                self.gain_guard(actor_side, 1);
            }
            let protective_talisman = player_fixture
                .permanent_buff_temp_datas
                .get("10047")
                .copied()
                .unwrap_or(0)
                .max(0);
            if protective_talisman > 0 {
                self.gain_guard(actor_side, protective_talisman);
            }
            if player_fixture.talents.contains(&3) {
                self.gain_defense(actor_side, 8);
            }
            if player_fixture.talents.contains(&26) {
                self.gain_guard(actor_side, 1);
            }
            if player_fixture.talents.contains(&33) {
                self.add_battle_start_talent_star_slot(actor_side, 6);
            }
            let dream_frenzy_sword_zero = self
                .actor(actor_side)
                .deck
                .slots
                .iter()
                .filter(|slot| matches!(slot.card.id, 1_030_076 | 1_040_076))
                .count() as i64;
            if dream_frenzy_sword_zero > 0 {
                self.actor_mut(actor_side).sword.upgrade_next_frenzy_sword +=
                    dream_frenzy_sword_zero;
            }
            self.apply_battle_start_divination(actor_side, player_fixture);
            if let Some(id) = player_fixture.talent_resonance_id {
                self.apply_opening_resonance(actor_side, player_fixture, id, actor_side != first_side);
            }
            if player_fixture.fate_strategies.contains(&342) {
                self.actor_mut(opponent_side(actor_side))
                    .status
                    .flame_heart_urging += 3;
            }
            if player_fixture.fate_strategies.contains(&379) {
                self.actor_mut(actor_side).sword.sword_energy += 1;
            }
            if player_fixture.fate_strategies.contains(&436) {
                self.actor_mut(actor_side).fate.qi_xing_jie_ming = 3;
            }
            if player_fixture.fate_strategies.contains(&430) {
                self.actor_mut(actor_side).fate.jie_quan_shi = 1;
            }
            if player_fixture.fate_strategies.contains(&431) {
                self.actor_mut(actor_side).fate.tian_yan_feng_ling_duan_qu = 5;
            }
            if player_fixture.fate_strategies.contains(&407) {
                self.actor_mut(actor_side).fate.wu_you_ling_niang = 3;
            }
            if player_fixture.fate_strategies.contains(&395) {
                self.actor_mut(actor_side).fate.wu_jing_gua_yan = 3;
            }
            if player_fixture.fate_strategies.contains(&402)
                && player_fixture
                    .fate_strategy_temp_datas
                    .get("402")
                    .copied()
                    .unwrap_or(0)
                    == 0
            {
                self.actor_mut(actor_side).fate.xing_yuan += 3;
            }
            if player_fixture.fate_strategies.contains(&437) {
                let disabled = player_fixture
                    .fate_strategy_temp_datas
                    .get("437")
                    .copied()
                    .unwrap_or(0)
                    != 0;
                if !disabled {
                    self.gain_attack_bonus(actor_side, 1);
                    self.add_actor_negative_status(actor_side, 100, 2);
                }
            }
            if player_fixture.fate_strategies.contains(&416) {
                // 促局飞袭。
                // CuJuFeiXi(768) += otherParams[0]=5；战斗中使用名字含「火灵」
                // 的牌（含 temp 执行）后，OnAfterExecuted 消耗全部层数并对
                // 对方追加一次 Attack(buffValue)（CardActionBase-4002。
                // flow_card_effect.rs 钩子）。oracle 锚点：mirror-32219000
                // pa_0a7d7655 t5u1（temp 烈燎原 768:5→消耗。
                // 第 4 攻击段 8 = 5+加攻3）、round-12 t7u1（temp 赤焰
                // 第 4 段 8 = 5+加攻4-减攻1）。
                self.actor_mut(actor_side).fate.cu_ju_fei_xi = 5;
            }
            if player_fixture.fate_strategies.contains(&397) {
                // 灯灵星耀。
                // 星力 +1；若自身 lastRoundExp ≥ 对方 lastRoundExp +
                // otherParams[0]=5 再 +1。oracle 锚点：mirror-32219000-human-01
                // pa_62c67ebb cp0（p2 星力 4 = 天元心法 2 +
                // 397×2，exp 61 ≥ 46+5）、pa_71aa57a0 cp0
                // （p1 星力 4，exp 72 ≥ 60+5）。
                self.modify_star_power(actor_side, 1);
                let opponent_fixture = match opponent_side(actor_side) {
                    PlayerSide::P1 => &fixture.players.p1,
                    PlayerSide::P2 => &fixture.players.p2,
                };
                if player_fixture.last_round_exp >= opponent_fixture.last_round_exp + 5 {
                    self.modify_star_power(actor_side, 1);
                }
            }
            if player_fixture.fate_strategies.contains(&396) {
                self.actor_mut(actor_side).fate.ke_yin_jing_lei = 1;
            }
            if player_fixture.fate_strategies.contains(&140) {
                // FateStrategy 140。
                // ModifyMaxHp(hp/10) + ModifyHp(hp/10)，hp 为执行时的当前生命。
                // 原版先手方开局伤害（11_000_001 天谕系扣血）先于本方
                // OnBattleStart，因此这里必须晚于对手开局结算（oracle 锚点。
                // mirror-32299000 pa_1c8ad428 cp0 p2.hp 97 vs 98
                // —— 100-3=97 → 97/10=9，引擎构造期 100/10=10 多 1）。
                let hp_gain = self.actor(actor_side).core.hp / 10;
                if hp_gain > 0 {
                    self.modify_actor_max_hp(actor_side, hp_gain);
                    self.modify_actor_hp(actor_side, hp_gain, false, false);
                }
            }
            if player_fixture.fate_strategies.contains(&27) && !player_fixture.hand_cards.is_empty()
            {
                // FateStrategyFunctions.OnBattleStart（decompiled build-24610558）。
                // 先执行 Fate 140（ModifyMaxHp(hp/10) + ModifyHp(hp/10)）。
                // 才执行 Fate 27 —— `num3 = src.battleTempData.hp *
                // otherParams[0] / 100` 采样的已是 140 增益后的当前 HP。
                // Fate 140 在 ReplayPlayer 构造期预置，故此处直接读 core.hp
                // （含 140 增益），不再回减。oracle 锚点：mirror-32219000
                // pa_84f495cd cp0（p2 107=62+45，fates
                // [140,9,27]）普通攻击后 hp 128 → 开局 hp 131 =
                // 107 + 10（140）+ 14（27: 117×12/100）；引擎原 129
                // = 107 + 10 + 12（27 误采样 140 前 107×12/100=12）。
                let hp_at_strategy = self.actor(actor_side).core.hp;
                let hp_gain = hp_at_strategy * 12 / 100;
                if hp_gain > 0 {
                    self.modify_actor_max_hp(actor_side, hp_gain);
                    self.modify_actor_hp(actor_side, hp_gain, false, false);
                }
            }
            if player_fixture.fate_strategies.contains(&326) {
                self.actor_mut(actor_side).fate.yan_qi += 1;
            }
            if player_fixture.fate_strategies.contains(&340) {
                self.modify_actor_max_hp(actor_side, 20);
            }
            // FateStrategy 161（天衍-入冥）在命运函数链中位于 FS 27 之后
            // （FateStrategyFunctions.cs < /）：先让
            // FS 27 按当前 HP 采样，再补 161 的冥 +2 回血（含 415 被动
            // ModifyTiPo(+2)）。
            self.apply_battle_start_fate_strategy_161_meditation(player_fixture, actor_side);
            // FS/天赋链（131、89、138、…、199 玉瓶、天赋 99）：原版单 actor
            // OnBattleStarted 顺序是天赋循环 → FateStrategy.OnBattleStart →
            // XianMo.OnBattleStart（talent switch case 199 等 → :2825 → :2849）。
            // 此处真顺序执行。199 玉瓶的五行激活经 talent 138 先扣对手血后。
            // XM-1003 采样看到的是扣后 HP（oracle pa_29e61b8c。
            // p1 80-3=77 → 77*15/100=11，原版 88/88）。旧 stash 模拟已删除。
            if player_fixture.fate_strategies.contains(&131) {
                for element in fate_strategy_131_elements(&player_fixture.talents) {
                    self.activate_element(actor_side, element);
                }
            }
            if player_fixture.fate_strategies.contains(&89) {
                self.gain_cloud_chain(actor_side, 1);
                self.actor_mut(actor_side).sword.cloud_sea += 2;
            }
            if player_fixture.fate_strategies.contains(&138) {
                self.activate_element(actor_side, super::Element::Wood);
                self.gain_anima(actor_side, 1);
            }
            if player_fixture.fate_strategies.contains(&143) {
                self.activate_element(actor_side, super::Element::Earth);
                self.gain_defense(actor_side, 4);
            }
            if player_fixture.fate_strategies.contains(&146) {
                self.activate_element(actor_side, super::Element::Fire);
                self.modify_target_hp(actor_side, -2);
                self.modify_target_max_hp(actor_side, -2);
            }
            if player_fixture.fate_strategies.contains(&135) {
                self.actor_mut(actor_side).formations.spirit_formation_echo += 1;
            }
            if player_fixture.fate_strategies.contains(&333) {
                self.activate_element(actor_side, super::Element::Metal);
                self.gain_sharpness(actor_side, 2);
            }
            if player_fixture.fate_strategies.contains(&331) {
                self.actor_mut(actor_side).fate.qi_xing_lian_zhu += 7;
            }
            if player_fixture.fate_strategies.contains(&164)
                && player_fixture
                    .fate_strategy_temp_datas
                    .get("164")
                    .copied()
                    .unwrap_or(0)
                    == 0
            {
                self.actor_mut(actor_side)
                    .fate
                    .resonance_mystic_heart_enter_profound += 1;
                self.actor_mut(opponent_side(actor_side))
                    .fate
                    .resonance_mystic_heart_enter_profound += 1;
            }
            if player_fixture.fate_strategies.contains(&109) {
                self.actor_mut(actor_side).fate.sword_formation_guard += 1;
            }
            if player_fixture.fate_strategies.contains(&322) {
                self.actor_mut(actor_side).sword.frenzy_sword += 1;
            }
            if player_fixture.fate_strategies.contains(&327) {
                self.upgrade_first_battle_deck_card(actor_side, |card| {
                    card.name.contains('雷') || original_card_desc_contains_action_again(card)
                });
            }
            if player_fixture.fate_strategies.contains(&334) {
                self.upgrade_first_battle_deck_card(actor_side, |card| card.name.contains("木灵"));
            }
            if player_fixture.fate_strategies.contains(&404) {
                self.upgrade_first_battle_deck_card(actor_side, |card| card.name.contains('卦'));
            }
            if player_fixture.fate_strategies.contains(&409) {
                let gain = 3 * wu_xing_count_in_deck(self.actor(actor_side)).max(0);
                if gain > 0 {
                    self.modify_actor_max_hp(actor_side, gain);
                    self.modify_actor_hp(actor_side, gain, false, false);
                }
            }
            if player_fixture.fate_strategies.contains(&412) {
                // 五行道盟 fate 412（FateStrategyFunctions-569。
                // OnBattleStart 内）：ModifyBuffValue(JiHuoMuLing, 1)，激活木灵。
                // oracle 锚点：mirror-32299000 pa_a22463f8 cp0
                // （p2 buffs 238:1）、pa_d9db0c4d cp0。
                // pa_c286cb21 cp0（p1 buffs 238:1）。
                self.activate_element(actor_side, super::Element::Wood);
            }
            if player_fixture.talents.contains(&106) {
                self.add_battle_start_talent_star_slot(actor_side, 6);
            }
            if player_fixture.talents.contains(&99) {
                self.activate_element(actor_side, super::Element::Water);
                self.gain_anima(actor_side, 1);
            }
            self.apply_abundant_momentum_talent(actor_side, player_fixture);
            if player_fixture.fate_strategies.contains(&423) {
                self.actor_mut(actor_side).beng.pending_momentum_bonus += 2;
            }
            if player_fixture.fate_strategies.contains(&428) {
                // 姬方生 锻玄宗 fate 428。
                // OnBattleStart 内 ModifyBuffValue(QiShiShangXian, 6)。
                // 气势上限 6 → 12。缺这条会让 冲霄破浪「每有1灵气加1气势」
                // 的溢出提前转防御（引擎把溢出 5/2 转成防御，原版上限 12 内
                // 不溢出）。oracle 锚点：mirror-32299000
                // pa_6e99b4c1 cp7（原版 p2 气势 11 上限 12。
                // 引擎上限 6 → 防御+5）、pa_1c13e8fc cp6
                // （原版 10/14，引擎 10/8 → 防御+2）。
                self.modify_momentum_limit(actor_side, 6);
            }
            if player_fixture.talents.contains(&203) {
                self.activate_element(actor_side, super::Element::Wood);
            }
            // FateStrategy 151：OnBattleStart
            // 内先发辟邪（IsSwitchActive 时 otherParams[0]）再
            // ModifyHp(otherParams[1])。24811621 otherParams=[2,9]
            // （24705509 为 [2,5]）。原版天赋 switch（OnBattleStarted，含冥心
            // 烙印 150 系开局内伤）先于 FateStrategyFunctions.OnBattleStart。
            // 辟邪必须晚于冥心烙印的内伤，否则会吞掉该开局内伤，导致首回合
            // 内伤 tick 缺失、玄灵愈体类加血被多算（oracle 锚点。
            // mirror-32299000 pa_2954af1e cp0 p1.hp 88 vs 90。
            // 351=2 内伤 tick 发生在 turn1 起始）。
            // 注：冥心烙印本身已在天赋段（fate 326 之前）执行。
            if player_fixture.fate_strategies.contains(&151) {
                if player_fixture
                    .fate_strategy_temp_datas
                    .get("151")
                    .copied()
                    .unwrap_or(0)
                    == 0
                {
                    self.actor_mut(actor_side).fate.exorcism += 2;
                }
                self.modify_actor_hp(actor_side, 9, false, false);
            }
            if player_fixture.talents.contains(&199) {
                self.apply_talent_199_bottle_elements(actor_side, player_fixture);
            }
            self.apply_verified_xian_mo_battle_start_effects(actor_side, player_fixture);
            self.apply_verified_xian_mo_late_battle_start_hp_sampling_effects(
                actor_side,
                player_fixture,
            );
            let return_origin_grass = player_fixture
                .permanent_buff_temp_datas
                .get("10008")
                .copied()
                .unwrap_or(0)
                .max(0);
            if return_origin_grass > 0 {
                self.modify_actor_max_hp(actor_side, return_origin_grass);
                self.modify_actor_hp(actor_side, return_origin_grass, false, false);
            }
            let golden_shuttle_orchid = player_fixture
                .permanent_buff_temp_datas
                .get("10009")
                .copied()
                .unwrap_or(0)
                .max(0);
            if golden_shuttle_orchid > 0 {
                // 原版 OnBattleStarted 的 10009 分支走
                // ApplyDamage(DamageType.ReflectDamage, skipWoundCheck: true)
                // 不是平扣：目标当前防御
                // 会吸收并消耗，铁骨对
                // ReflectDamage 同样减伤。oracle 锚点：mirror-32219000
                // pa_cfe25d33、round-15（受伤方 183+184
                // 开局 1 防，原版少扣 1）。
                self.apply_reflect_damage(actor_side, golden_shuttle_orchid);
            }
            let strength_grass = player_fixture
                .permanent_buff_temp_datas
                .get("10011")
                .copied()
                .unwrap_or(0)
                .max(0);
            if strength_grass > 0 {
                self.gain_attack_bonus(actor_side, strength_grass);
            }
            // 原版 BattleCharacter.cs OnBattleStarted 状态机（ ~ ）。
            // 灵植草药（permanentBuffTempDatas: 10011 神力草 -> 10013 穿肠紫蕨/内伤草 ->
            // 10014 龟甲草/加防 -> 10017 惑锁兰/减敌上限 -> 10018 失力草/减攻 ->
            // 10019 清心橘/辟邪 -> 10020 影消灵芝/扣血额外行动）严格在开局卡牌
            // TriggerOpening（ ~ ）之前结算。
            // 顺序关乎星蚀等首个负面状态增幅钩子被草药（如失力草 103）优先消耗。
            // oracle 锚点：hf-26315169-unverified pa_13fa2682（星蚀增幅失力草而非血光之灾）。
            if let Some(internal_injury_grass) =
                player_fixture.permanent_buff_temp_datas.get("10013")
            {
                let amount = (*internal_injury_grass).max(0);
                if amount > 0 {
                    self.add_actor_negative_status(opponent_side(actor_side), 100, amount);
                }
            }
            if let Some(turtle_face_grass) = player_fixture.permanent_buff_temp_datas.get("10014") {
                let amount = (*turtle_face_grass).max(0);
                if amount > 0 {
                    self.gain_defense(actor_side, amount);
                }
            }
            if let Some(amount) = player_fixture.permanent_buff_temp_datas.get("10017") {
                if *amount > 0 {
                    self.modify_target_max_hp(actor_side, -*amount);
                }
            }
            if let Some(power_loss_grass) = player_fixture.permanent_buff_temp_datas.get("10018") {
                let amount = (*power_loss_grass).max(0);
                if amount > 0 {
                    self.add_actor_negative_status(opponent_side(actor_side), 103, amount);
                }
            }
            if let Some(exorcism_grass) = player_fixture.permanent_buff_temp_datas.get("10019") {
                let amount = (*exorcism_grass).max(0);
                if amount > 0 {
                    self.actor_mut(actor_side).fate.exorcism += amount;
                }
            }
            if let Some(early_action_grass) = player_fixture.permanent_buff_temp_datas.get("10020")
            {
                let amount = (*early_action_grass).max(0);
                if amount > 0 {
                    self.modify_actor_hp(actor_side, -amount, false, false);
                    self.modify_extra_actions(actor_side, 1);
                }
            }
            // Opening health effects are ordered. 粽叶 heals only current HP,
            // after the losses and the separate max-HP increase have resolved.
            let opening = |key: &str| {
                player_fixture.permanent_buff_temp_datas.get(key).copied().unwrap_or(0).max(0)
            };
            for amount in [opening("20022"), opening("20044")] {
                if amount > 0 {
                    self.modify_actor_hp(actor_side, -amount, false, false);
                }
            }
            let gain = opening("20051");
            if gain > 0 {
                self.modify_actor_max_hp(actor_side, gain);
                self.modify_actor_hp(actor_side, gain, false, false);
            }
            let leaf = opening("499");
            if leaf > 0 {
                self.modify_actor_hp(actor_side, leaf, false, false);
            }
            if player_fixture.fate_strategies.contains(&384) {
                let yun_jian_count = player_fixture
                    .hand_cards
                    .iter()
                    .chain(player_fixture.last_round_used_card_base_ids.iter())
                    .filter_map(|card_id| original_card_definition(*card_id))
                    .filter(|card| is_cloud_sword(self.actor(actor_side), card))
                    .count() as i64;
                let cap = if player_fixture.talents.contains(&222) {
                    5
                } else {
                    3
                };
                let anima_gain = (yun_jian_count / 2).min(cap);
                if anima_gain > 0 {
                    self.gain_anima(actor_side, anima_gain);
                }
            }
            if player_fixture.fate_strategies.contains(&336) {
                self.actor_mut(actor_side).fate.feng_ling_zhan_yi += 5;
            }
            // BattleCharacter.TriggerOpening 读当前战斗牌组（GetBattleDeckIdList[grid]）。
            // 先手方的开局降级（厄劫缠身）已写回次位方牌组，次位方开局须读降级后的牌。
            // oracle：hf-latest-33333000 pa_9e7d3a51（吉运初显 11010005→11000005）。
            let active_slot_count = player_fixture.active_slot_count;
            let opening_cards: Vec<super::RuntimeCard> = self
                .actor(actor_side)
                .deck
                .slots
                .iter()
                .take(active_slot_count)
                .map(|slot| slot.card.clone())
                .collect();
            for (slot_index, card) in opening_cards.iter().enumerate() {
                let base_id = normalized_base_id(card);
                if !Self::card_has_opening_effect(base_id) {
                    continue;
                }
                let previous_card_execution = self.begin_card_execution(actor_side, card.id);
                self.dispatch_opening_effect(
                    actor_side,
                    card,
                    slot_index,
                    slot_index,
                    &fixture.catalog_cards,
                );
                self.finish_card_execution(previous_card_execution);
            }
            self.apply_verified_ke_yin_battle_start_max_hp(actor_side);
        }
        let second_side = opponent_side(first_side);
        if self
            .actor(second_side)
            .identity
            .fate_strategies
            .contains(&329)
        {
            self.actor_mut(second_side).fate.next_rear_move_bypass += 1;
        }
    }

    pub(super) fn upgrade_first_battle_deck_card(
        &mut self,
        actor_side: PlayerSide,
        matches: impl Fn(&CardDefinition) -> bool,
    ) {
        let upgrade = self
            .actor(actor_side)
            .deck
            .queue
            .iter()
            .filter_map(|slot_index| {
                self.actor(actor_side)
                    .deck
                    .slots
                    .get(*slot_index)
                    .map(|slot| (*slot_index, slot))
            })
            .find(|(_, slot)| {
                matches(&slot.card) && can_upgrade_original_battle_deck_card(slot.card.id)
            })
            .map(|(slot_index, slot)| (slot_index, upgrade_original_card(&slot.card, 1)));
        if let Some((slot_index, upgraded)) = upgrade {
            self.actor_mut(actor_side).deck.slots[slot_index].card = upgraded.into();
        }
    }

    // / BattleCharacter.AddXingWei（:10633）：已是星位时改为「星位聚灵」加 1 灵气。
    // / 天赋 33/106 无条件 AddXingWei(6)，排在开头梦•斗转星移补星位之后
    // / （oracle pa_57eb5dec：p2 第 7 格已是星位，开局 +1 灵气）。
    pub(super) fn add_battle_start_talent_star_slot(&mut self, actor_side: PlayerSide, grid: usize) {
        if self.actor(actor_side).astrology.star_slots.contains(&grid) {
            self.gain_anima(actor_side, 1);
        } else {
            self.actor_mut(actor_side).astrology.star_slots.push(grid);
        }
    }

    fn apply_verified_ke_yin_battle_start_max_hp(&mut self, actor_side: PlayerSide) {
        let max_hp = self
            .actor(actor_side)
            .identity
            .ke_yin_card_ids
            .iter()
            .map(|card_id| super::support::verified_ke_yin_max_hp(*card_id))
            .sum::<i64>();
        if max_hp <= 0 {
            return;
        }
        let actor = self.actor_mut(actor_side);
        actor.core.max_hp += max_hp;
        actor.core.hp += max_hp;
    }

    fn apply_actor_deck_start_effects(
        &mut self,
        actor_side: PlayerSide,
        player_fixture: &crate::fixture::FixturePlayerView<'_>,
        fixture: &crate::fixture::BattleFixtureView<'_>,
    ) {
        let mut cards: Vec<CardDefinition> = self
            .actor(actor_side)
            .deck
            .slots
            .iter()
            .map(|slot| slot.card.definition().clone())
            .collect();
        // 虎体 talent 125 的阈值取该 actor 自己 OnBattleStarted 边界时的
        // battleTempData.hp（BattleCharacter.cs ）：次位 actor 的
        // 整个 OnBattleStarted 晚于首位 actor，其 hp 已含首位开局效果。
        // 首位 actor 则优先用持久化采样 battleStartHp（构造期 hp 可能
        // 低估持久生命，oracle：mirror-32308000 pa_e7b398dd
        // cp1 原版 117 < 120 不升 vs 引擎按 maxHp 124 误升）。
        let boundary_hp = if actor_side == fixture.first_player_side {
            player_fixture
                .battle_start_hp
                .unwrap_or(self.actor(actor_side).core.hp)
        } else {
            self.actor(actor_side).core.hp
        };
        // Tiger Body samples HP after its own resonance, before picking a card.
        let boundary_hp = if player_fixture.talents.contains(&125)
            && self.resonance_active(actor_side, 127, 0)
        {
            let gain = boundary_hp / 12 * if self.resonance_active(actor_side, 127, 15) { 2 } else { 1 };
            self.modify_actor_max_hp(actor_side, gain);
            self.modify_actor_hp(actor_side, gain, false, false);
            boundary_hp + gain
        } else {
            boundary_hp
        };
        apply_deck_start_talent_effects(&mut cards, player_fixture, boundary_hp);
        for (slot_index, card) in cards.into_iter().enumerate() {
            let before = self.actor(actor_side).deck.slots[slot_index].card.id;
            if before == card.id {
                continue;
            }
            let prepared = prepare_fixture_deck_card(
                player_fixture,
                &fixture.historical_card_overrides,
                actor_side,
                slot_index,
                card,
            );
            self.actor_mut(actor_side).deck.slots[slot_index].card = prepared.into();
        }
    }

    fn apply_abundant_momentum_talent(
        &mut self,
        actor_side: PlayerSide,
        player_fixture: &crate::fixture::FixturePlayerView<'_>,
    ) {
        for talent in &player_fixture.talents {
            let Some((momentum, limit)) = abundant_momentum_from_talent(*talent) else {
                continue;
            };
            if limit > 0 {
                self.modify_momentum_limit(actor_side, limit);
            }
            self.modify_momentum(actor_side, momentum);
        }
    }

    fn apply_battle_start_divination(
        &mut self,
        actor_side: PlayerSide,
        player_fixture: &crate::fixture::FixturePlayerView<'_>,
    ) {
        for talent in &player_fixture.talents {
            match talent {
                30 | 10_030 | 20_030 | 30_030 => {
                    let amount = match talent {
                        30 | 10_030 => 1,
                        20_030 => 2,
                        30_030 => 3,
                        _ => unreachable!(),
                    };
                    self.gain_hexagram(actor_side, amount);
                }
                103 | 10_103 | 20_103 | 30_103 => {
                    let amount = match talent {
                        103 | 10_103 => 1,
                        20_103 => 2,
                        30_103 => 3,
                        _ => unreachable!(),
                    };
                    self.actor_mut(opponent_side(actor_side))
                        .astrology
                        .star_erosion += amount;
                }
                31 | 10_031 | 20_031 | 30_031 => {
                    self.modify_star_power(actor_side, 1);
                }
                _ => {}
            }
        }

        let saved_hexagram = if player_fixture.fate_strategies.contains(&126) {
            player_fixture
                .permanent_buff_temp_datas
                .get("10037")
                .copied()
                .unwrap_or(0)
                .max(0)
        } else {
            0
        };
        self.gain_hexagram(actor_side, saved_hexagram);
    }

    fn apply_talent_199_bottle_elements(
        &mut self,
        actor_side: PlayerSide,
        player_fixture: &crate::fixture::FixturePlayerView<'_>,
    ) {
        let bottle_cards = player_fixture
            .talent_card_params
            .get("199")
            .into_iter()
            .flatten()
            .copied()
            .collect::<Vec<_>>();
        let count = if player_fixture.fate_strategies.contains(&309)
            || player_fixture.xian_mo_strategies.contains(&23058)
        {
            2
        } else {
            1
        };
        for card_id in bottle_cards.into_iter().take(count) {
            if let Some(card) = original_card_definition(card_id).or_else(|| {
                player_fixture
                    .cards
                    .iter()
                    .find(|card| card.id == card_id)
                    .cloned()
            }) {
                self.activate_element_by_card(actor_side, &card);
            }
        }
    }
}
