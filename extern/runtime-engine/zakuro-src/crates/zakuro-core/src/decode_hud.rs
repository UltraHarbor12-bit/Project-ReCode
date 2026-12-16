//! 0.00 ms GPU-cost 3DS RAM Scene Detector for Digimon World Re:Digitize Decode (`P10_EXE`).
//!
//! Mirrors `CampObjectManager::DrawAll` (`0x001EF420`) + `DrawOne` (`0x002CB888`) directly from
//! emulated FCRAM so both PC (Intel UHD / Vulkan) and Android (Adreno/Mali TBDR) never suffer GPU
//! readback stalls, while accurately classifying every bottom-screen scene and emitting lightweight
//! telemetry flags for the shared Achievements tracker in the exact same single RAM pass.

use bitflags::bitflags;
use zakuro_gpu::BottomMode;

use crate::memory::Memory;

bitflags! {
    /// Active UI/gameplay events observed during the single `CampObjectManager` pass.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct DecodeSceneFlags: u32 {
        const EXPLORATION       = 1 << 0;
        const DIGITTER          = 1 << 1;
        const COMBAT            = 1 << 2;
        const ITEMS             = 1 << 3;
        const DIGIVICE          = 1 << 4;
        const SHOP              = 1 << 5;
        const DIGITRADE         = 1 << 6;
        const RESTAURANT        = 1 << 7;
        const DIGISTORAGE       = 1 << 8;
        const TRAINING          = 1 << 9;
        const TRAINING_RESULT   = 1 << 10;
        const BATTLE_RESULT     = 1 << 11;
        const FISHING           = 1 << 12;
        const TOURNAMENT        = 1 << 13;
        const TOURNAMENT_RESULT = 1 << 14;
        const SAVE_MENU         = 1 << 15;
        const EVOLUTION_MENU    = 1 << 16;
        const CARD_MENU         = 1 << 17;
        const TROPHY_MENU       = 1 << 18;
        const FAST_TRAVEL       = 1 << 19;
        const FOOD_RESULT       = 1 << 20;
        const FISH_CAUGHT       = 1 << 21;
        const ENDROLL           = 1 << 22;
    }
}

/// Walks `CampObjectManager @ 0x0052_672C` in guest RAM and returns `(BottomMode, DecodeSceneFlags)`.
pub fn read_decode_bottom_mode_with_flags(
    memory: &mut Memory,
    digitter_toggled: &mut bool,
) -> (BottomMode, DecodeSceneFlags) {
    let read_u32 = |mem: &mut Memory, addr: u32| -> Option<u32> {
        if addr < 0x0010_0000 || (addr & 3) != 0 || !mem.is_readable(addr, 4) {
            return None;
        }
        let mut buf = [0u8; 4];
        mem.read_bytes(addr, &mut buf);
        Some(u32::from_le_bytes(buf))
    };

    const CAMP_MGR: u32 = 0x0052_672C;
    let num_lists = read_u32(memory, CAMP_MGR + 0x10).unwrap_or(0).min(64);
    let prio_heads = read_u32(memory, CAMP_MGR + 0x30).unwrap_or(0);
    if num_lists == 0 || prio_heads == 0 {
        return (BottomMode::Empty, DecodeSceneFlags::empty());
    }

    let mut has_top_menu = false;
    let mut has_minimap_visible = false;
    let mut has_digitter_visible = false;
    let mut has_battle_menu = false;
    let mut has_item_menu = false;
    let mut has_center_menu = false;
    let mut has_digivice_menu = false;
    let mut has_loading = false;
    let mut has_other_ui = false;
    let mut scene_flags = DecodeSceneFlags::empty();

    // Generous stack (48) and node cap (2048) so deep Shop / GroupObject / DigiTrade trees never truncate.
    let mut stack: [(u32, u32); 48] = [(0, 0); 48];
    let mut visited: usize = 0;

    for list_idx in 0..num_lists {
        if visited >= 2048 {
            break;
        }
        let Some(head) = read_u32(memory, prio_heads.wrapping_add(list_idx * 4)) else {
            continue;
        };
        if head == 0 {
            continue;
        }
        let mut sp: usize = 1;
        stack[0] = (head, head);

        while sp > 0 && visited < 2048 {
            let (list_head, cur) = stack[sp - 1];
            visited += 1;

            let next_sib = read_u32(memory, cur.wrapping_add(0x2C)).unwrap_or(0);
            if next_sib == 0 || next_sib == list_head {
                sp -= 1;
            } else {
                stack[sp - 1].1 = next_sib;
            }

            let Some(vtable) = read_u32(memory, cur) else {
                continue;
            };
            let flags = read_u32(memory, cur.wrapping_add(0x04)).unwrap_or(0);

            // Dynamically-spawned shop/trade containers (`vtable[3] = bx lr`) may have only bit 5
            // (`draw_children = 0x20`) or bit 2 (`draw = 0x04`) set while active; detect both the
            // inner state objects AND the top-level `CFUI_*` / `camp::obj::*` / `camp::shop::*`
            // controllers on `(flags & 0x24) != 0` so Shop, Store, CardShop, AttachmentShop,
            // Restaurant & Digi-Intercambio (DigiTrade) ALWAYS display on the first frame!
            if (flags & 0x24) != 0 {
                match vtable {
                    0x004B_1528 // Camp_ShopEntranceMenu::Select (Buy / Sell / Exit)
                    | 0x004B_15A0 // Camp_ShopMainMenu::Shopping
                    | 0x004A_9030 // Camp_CardShopObject::Shopping
                    | 0x004D_36A8 // CFUI_CardShopObject
                    | 0x004D_384C // CFUI_ItemSelectObject
                    | 0x004D_38E8 // CFUI_GenericReelObject
                    | 0x004D_3C50 // CFUI_AttachmentShopObject
                    | 0x004D_3EAC // CFUI_GenericAttachmentReelObject
                    | 0x004D_4E94 // camp::obj::ShopCommon
                    | 0x004D_5098 // camp::obj::GenericReel
                    | 0x004D_5424 // camp::obj::AttachmentShop
                    | 0x004D_57D4 // camp::obj::GenericAttachmentReel
                    | 0x004D_591C // camp::obj::Shop
                    | 0x004D_59D0 // camp::obj::Store
                    | 0x004D_5F48 // camp::obj::CardShop
                    | 0x004D_64C8 // camp::shop::EntranceMenu
                    | 0x004D_64F4 // camp::shop::MainMenu
                    | 0x004D_65AC // camp::store::MainMenu
                    => {
                        has_center_menu = true;
                        scene_flags |= DecodeSceneFlags::SHOP;
                    }
                    0x004D_3CB8 // CFUI_RestaurantMenuObject
                    | 0x004D_4E6C // camp::obj::Restaurant
                    => {
                        has_center_menu = true;
                        scene_flags |= DecodeSceneFlags::SHOP | DecodeSceneFlags::RESTAURANT;
                    }
                    0x004A_AC8C // Camp_DigiTradeObject::Shopping (Digi-Intercambio)
                    | 0x004D_3778 // CFUI_DigiTradeObject
                    | 0x004D_62A0 // camp::obj::DigiTrade
                    | 0x004D_3D50 // CFUI_CardCollectListObject (CardTrade)
                    | 0x004D_6280 // camp::obj::CardTrade
                    => {
                        has_center_menu = true;
                        scene_flags |= DecodeSceneFlags::SHOP | DecodeSceneFlags::DIGITRADE;
                    }
                    _ => {}
                }
            }

            if (flags & 0x04) != 0 {
                match vtable {
                    // Inventory (`CFItemMenu` & `BattleItemMenu` Drawer slots)
                    0x004A_578C | 0x004A_57C4 | 0x004A_57FC
                    | 0x004A_3268 | 0x004A_32A0 | 0x004A_32D8 => {
                        has_item_menu = true;
                        scene_flags |= DecodeSceneFlags::ITEMS;
                    }

                    // Combat Orders (`BattleMenu` Drawer slots)
                    0x004A_3540 | 0x004A_3578 | 0x004A_35B0 | 0x004A_35E8
                    | 0x004A_3620 | 0x004A_3658 | 0x004A_3690 | 0x004A_36C8 => {
                        has_battle_menu = true;
                        scene_flags |= DecodeSceneFlags::COMBAT;
                    }

                    // Save menu
                    0x004A_703C | 0x004A_7074 | 0x004A_70AC | 0x004A_70E4 => {
                        has_center_menu = true;
                        scene_flags |= DecodeSceneFlags::SAVE_MENU;
                    }

                    // Shops, Stores, CardShop, AttachmentShop, GenericReel (all large centered menus!)
                    0x004B_15CC | 0x004B_1604 | 0x004B_163C // ShopMainMenu slots
                    | 0x004B_1864 | 0x004B_189C | 0x004B_18D4 | 0x004B_190C | 0x004B_1944 // StoreMainMenu
                    | 0x004A_F524 | 0x004A_F55C | 0x004A_F69C | 0x004A_FBF0 // ShopCommon / Shop / Store
                    | 0x004A_8120 | 0x004A_8158 // AttachmentShop
                    | 0x004A_905C | 0x004A_9094 | 0x004A_90CC // CardShop slots
                    | 0x004A_C394 | 0x004A_C294 // GenericReelObject & GenericAttachmentReelObject
                    => {
                        has_center_menu = true;
                        scene_flags |= DecodeSceneFlags::SHOP;
                    }

                    // Digi-Intercambio (`DigiTrade`) & `CardTrade` (large centered menus!)
                    0x004A_ACB8 | 0x004A_ACF0 | 0x004A_AD28 // DigiTrade slots
                    | 0x004A_92E8 | 0x004A_9320 | 0x004A_9358 | 0x004A_9390
                    | 0x004A_93C8 | 0x004A_9400 | 0x004A_9438 | 0x004A_9470 // CardTrade
                    => {
                        has_center_menu = true;
                        scene_flags |= DecodeSceneFlags::SHOP | DecodeSceneFlags::DIGITRADE;
                    }

                    // Restaurant
                    0x004A_ED74 | 0x004A_EDAC | 0x004A_EDE4 => {
                        has_center_menu = true;
                        scene_flags |= DecodeSceneFlags::SHOP | DecodeSceneFlags::RESTAURANT;
                    }

                    // Digistorage / Bank & Digistorage sub-screens
                    0x004A_A7AC | 0x004A_A7E4 | 0x004A_A81C | 0x004A_A854
                    | 0x004A_A88C | 0x004A_A8C4 | 0x004A_A8FC | 0x004A_A934
                    | 0x004A_A214 | 0x004A_A24C // DigistorageCardCheck
                    | 0x004A_A3A0 | 0x004A_A3C0 // DigistorageIndex
                    => {
                        has_center_menu = true;
                        scene_flags |= DecodeSceneFlags::DIGISTORAGE;
                    }

                    // Full-bottom menus over blue gears: System, Settings (`CFOptionMenu`), Card lists, SelectIndex
                    0x004A_786C // CFSystemMenu::operate::Slot
                    | 0x004A_6A04 | 0x004A_6A3C // CFOptionMenu (Settings)
                    | 0x004A_8A1C | 0x004A_8A54 // CardCollectList
                    | 0x004A_8B90 | 0x004A_8BC8 | 0x004A_8C00 // CardResult
                    | 0x004A_8D9C | 0x004A_8DD4 | 0x004A_8E0C | 0x004A_8E44 // CardSetList
                    | 0x004D_51DC // SelectIndex (bottom-screen menu index — never dialogue Choice!)
                    => {
                        has_center_menu = true;
                    }

                    // Digivice Evolution Menu
                    0x004A_5000 | 0x004A_5038 | 0x004A_5070 | 0x004A_50A8 => {
                        has_digivice_menu = true;
                        scene_flags |= DecodeSceneFlags::DIGIVICE | DecodeSceneFlags::EVOLUTION_MENU;
                    }

                    // Digivice Card Menu
                    0x004A_3D50 | 0x004A_3D88 | 0x004A_3DC0 | 0x004A_3DF8 | 0x004A_3E30
                    | 0x004A_3E68 | 0x004A_3EA0 | 0x004A_3ED8 | 0x004A_3F10 | 0x004A_3F48 => {
                        has_digivice_menu = true;
                        scene_flags |= DecodeSceneFlags::DIGIVICE | DecodeSceneFlags::CARD_MENU;
                    }

                    // Digivice Trophy / Medals Menu
                    0x004A_7DE0 | 0x004A_7E30 | 0x004A_7E68 => {
                        has_digivice_menu = true;
                        scene_flags |= DecodeSceneFlags::DIGIVICE | DecodeSceneFlags::TROPHY_MENU;
                    }

                    // Digivice 3x3 (`CFMainMenu`) & ALL split-screen Digivice submenus
                    0x004A_6118 | 0x004A_6198 | 0x004A_61D0 | 0x004A_6208 | 0x004A_6240 | 0x004A_6278 // CFMainMenu
                    | 0x004A_4CDC // CFDigimonSelectMenu::operate::Slot
                    | 0x004A_72CC | 0x004A_7304 | 0x004A_733C | 0x004A_7374 | 0x004A_73AC
                    | 0x004A_73FC | 0x004A_7434 | 0x004A_746C | 0x004A_74A4 // CFSkillMenu
                    | 0x004A_3A0C | 0x004A_3A44 | 0x004A_3A7C | 0x004A_3AB4 | 0x004A_3AEC // CFAttachMenu
                    | 0x004A_4A24 | 0x004A_4A6C | 0x004A_4AA4 | 0x004A_4ADC // CFDigimemoryMenu
                    | 0x004A_5F28 | 0x004A_5F60 | 0x004A_5F98 // CFMailMenu
                    | 0x004A_6538 | 0x004A_6570 // CFMapMenu
                    | 0x004A_67D4 | 0x004A_680C | 0x004A_6844 // CFMapSubMenu
                    | 0x004A_66B0 // CFMapSelectMenu::operate::Slot
                    | 0x004A_79A8 // CFTamerMenu::operate::Slot
                    | 0x004A_6B64 | 0x004A_6B9C | 0x004A_6BBC | 0x004A_6BF4 // CFRecordMenu
                    | 0x004A_54A4 | 0x004A_54F4 | 0x004A_552C | 0x004A_5564 // CFHistoryMenu
                    | 0x004A_599C // CFKeyDataMenu::operate::Slot
                    | 0x004A_5AEC | 0x004A_5B3C | 0x004A_5B74 // CFKeyItemMenu
                    | 0x004A_5D28 | 0x004A_5D78 | 0x004A_5DB0 // CFKeyWordMenu
                    | 0x004A_7FD4 | 0x004A_800C // CFViewMenu
                    | 0x004A_4530 | 0x004A_4580 | 0x004A_45B8 // CFChartMenu
                    | 0x004A_4770 | 0x004A_47A8 | 0x004A_47E0 | 0x004A_4818 // CFDFileMenu
                    | 0x004A_97D4 // CFKeyDataDetailObject
                    | 0x004A_98AC | 0x004A_98E4 // CFTamerMenuObject
                    | 0x004A_9EFC // DFileDetailObject
                    | 0x004A_A058 | 0x004A_A090 // DigimonExplanationObject
                    | 0x004A_CF1C // MailDetailObject
                    | 0x004A_D140 // MapMenuObject
                    | 0x004A_F860 | 0x004A_F898 | 0x004A_F918 | 0x004A_F950 | 0x004A_F988 // StatusViewerObject
                    => {
                        has_digivice_menu = true;
                        scene_flags |= DecodeSceneFlags::DIGIVICE;
                    }

                    // Overworld Exploration (`CFTopMenu` Drawer slots)
                    0x004A_7B04 | 0x004A_7BE4 => {
                        has_top_menu = true;
                        scene_flags |= DecodeSceneFlags::EXPLORATION;
                    }
                    0x004A_7B3C | 0x004A_DA7C => {
                        has_top_menu = true;
                        has_minimap_visible = true;
                        scene_flags |= DecodeSceneFlags::EXPLORATION;
                    }
                    0x004A_7B74 | 0x004A_DB9C | 0x004A_DBD4 | 0x004A_DC0C => {
                        has_top_menu = true;
                        has_digitter_visible = true;
                        scene_flags |= DecodeSceneFlags::EXPLORATION | DecodeSceneFlags::DIGITTER;
                    }

                    // Loading screen Drawer
                    0x004D_5D40 => has_loading = true,

                    // Telemetry-only result/story overlays (drawn on top screen, so do NOT pop bottom overlay)
                    0x004A_854C => scene_flags |= DecodeSceneFlags::BATTLE_RESULT,
                    0x004B_0B9C => scene_flags |= DecodeSceneFlags::TRAINING_RESULT,
                    0x004B_0980 => scene_flags |= DecodeSceneFlags::TOURNAMENT_RESULT,
                    0x004A_BC5C => scene_flags |= DecodeSceneFlags::FOOD_RESULT,
                    0x004A_BB84 => scene_flags |= DecodeSceneFlags::FISHING | DecodeSceneFlags::FISH_CAUGHT,
                    0x004A_B884 | 0x004A_B8BC | 0x004A_B8F4 | 0x004A_B92C => {
                        scene_flags |= DecodeSceneFlags::ENDROLL;
                    }

                    // Training Gym selector
                    0x004B_0C5C | 0x004B_0C94 => {
                        has_other_ui = true;
                        scene_flags |= DecodeSceneFlags::TRAINING;
                    }

                    // Fishing bait selector
                    0x004A_82F0 | 0x004A_8328 | 0x004A_8360 => {
                        has_other_ui = true;
                        scene_flags |= DecodeSceneFlags::FISHING;
                    }

                    // Colosseum Tournament menus
                    0x004B_07C4 | 0x004B_07E8 | 0x004B_0820
                    | 0x004B_045C | 0x004B_0494 | 0x004B_0354 => {
                        has_other_ui = true;
                        scene_flags |= DecodeSceneFlags::TOURNAMENT;
                    }

                    // Fast Travel Bus / Birdramon Transport
                    0x004A_8834 | 0x004A_886C | 0x004A_88A4 // BusObject
                    | 0x004B_0DDC | 0x004B_0E14 | 0x004B_0E4C // TransportObject
                    => {
                        has_other_ui = true;
                        scene_flags |= DecodeSceneFlags::FAST_TRAVEL;
                    }

                    // Title menu (`New Game / Load Game / Local Play`), EggSelect, BattleSpGame,
                    // Elevators, Lobby/Ranking/Room menus
                    // (Note: `Choice` 0x004D_5A48 & `TalkSelect` 0x004D_6560 draw on TOP screen -> `Empty`!)
                    0x004B_00B4 // TitleControlObject::Slot
                    | 0x004A_B1F0 | 0x004A_B228 | 0x004A_B260 | 0x004A_B298 | 0x004A_B2D0 // EggSelectObject
                    | 0x004A_C720 // ItemTargetObject
                    | 0x004A_8654 | 0x004A_868C // BattleSpGameObject
                    | 0x004A_B50C | 0x004A_B544 | 0x004A_CFEC | 0x004A_D024 // Elevators
                    | 0x004A_D39C | 0x004A_D3D4 | 0x004A_D40C | 0x004A_D444 // MgmElevator
                    | 0x004A_F330 | 0x004A_F368 | 0x004A_F3A0 // RoomListObject
                    | 0x004A_EFAC | 0x004A_EFCC // RoomIndexObject
                    | 0x004A_9D08 | 0x004A_9D40 | 0x004A_9D78 // CrossBattleListObject
                    | 0x004A_BF50 | 0x004A_BF88 | 0x004A_BFC0 | 0x004A_BFF8 | 0x004A_C030 // FriendListObject
                    | 0x004A_C810 | 0x004A_C8D8 | 0x004A_C9BC | 0x004A_CC90 | 0x004A_CCC8 // Lobby*
                    | 0x004A_DFC0 | 0x004A_DFE0
                    | 0x004A_E33C | 0x004A_E374 | 0x004A_E3AC | 0x004A_E3E4 | 0x004A_E41C
                    | 0x004A_E67C | 0x004A_E734
                    | 0x004A_EA28 | 0x004A_EA60 | 0x004A_EA98 | 0x004A_EAD0 | 0x004A_EB08 // Ranking*
                    => has_other_ui = true,

                    _ => {}
                }
            }

            // Descend into attached child list (`+0x24`) ONLY when `draw_children` (bit 5 = 0x20) is set,
            // matching `0x002CB8DC: TST flags, #0x20` in `DrawOne`.
            if (flags & 0x20) != 0 && sp < stack.len() {
                if let Some(child_head) = read_u32(memory, cur.wrapping_add(0x24)) {
                    if child_head != 0 {
                        stack[sp] = (child_head, child_head);
                        sp += 1;
                    }
                }
            }

            // CRITICAL: `tc::obj::GroupObject` (`0x004D_23E8`, `vtable[3] = 0x001E_EF58`) hosts dynamic
            // subtrees (including Shops, Stores, Digi-Intercambio, CardShop, Restaurant) in a SECONDARY
            // circular child list at `+0x6C`, guarded by `flags & 0x04` (Draw) AND `flags & 0x80` (bit 7)!
            // Mirroring `0x001EEF60: LDR r4, [r0, #0x6C] ; TST flags, #0x80 ; BL DrawOne`.
            if vtable == 0x004D_23E8 && (flags & 0x84) == 0x84 && sp < stack.len() {
                if let Some(group_head) = read_u32(memory, cur.wrapping_add(0x6C)) {
                    if group_head != 0 {
                        stack[sp] = (group_head, group_head);
                        sp += 1;
                    }
                }
            }
        }
    }

    let mode = if has_loading {
        BottomMode::Empty
    } else if has_item_menu {
        BottomMode::Items
    } else if has_battle_menu {
        BottomMode::Combat
    } else if has_center_menu {
        BottomMode::CenterMenu
    } else if has_digivice_menu {
        BottomMode::Digivice
    } else if has_other_ui {
        BottomMode::Other
    } else if has_top_menu {
        let digitter = match (has_digitter_visible, has_minimap_visible) {
            (true, false) => {
                *digitter_toggled = true;
                true
            }
            (false, true) => {
                *digitter_toggled = false;
                false
            }
            _ => *digitter_toggled,
        };
        if digitter {
            BottomMode::ExplorationDigitter
        } else {
            BottomMode::Exploration
        }
    } else {
        BottomMode::Empty
    };

    (mode, scene_flags)
}

pub fn read_decode_bottom_mode(memory: &mut Memory, digitter_toggled: &mut bool) -> BottomMode {
    read_decode_bottom_mode_with_flags(memory, digitter_toggled).0
}

pub fn bottom_mode_code(mode: BottomMode) -> i32 {
    match mode {
        BottomMode::Empty => 0,
        BottomMode::Exploration => 1,
        BottomMode::ExplorationDigitter => 2,
        BottomMode::Combat => 3,
        BottomMode::Items => 4,
        BottomMode::Digivice => 5,
        BottomMode::CenterMenu => 6,
        BottomMode::Other => 7,
    }
}
