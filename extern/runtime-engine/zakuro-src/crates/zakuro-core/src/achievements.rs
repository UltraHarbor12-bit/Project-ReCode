//! Project Re:Code — Unified Achievements System ("Sistema de Logros") for PC & Android.
//!
//! Tracks real gameplay milestones in Digimon World Re:Digitize Decode (`P10_EXE`) with **0.00 ms GPU cost**:
//! - Live 3DS RAM Digivolution Raised Bitfield (`0x004F_DAE4`, 32 bytes / 256 species, verified from `CFEvolutionMenu @ 0x00334BD4`)
//! - Live 3DS RAM Map Code (`0x004F_B6DC`) & Bits (`0x004F_B678 + slot*4 + 0x3C`)
//! - `CampObjectManager` result screens (`BattleResult`, `TrainingResult`, `FoodResult`, `FishLog`, `TournamentResult`, `Endroll`)
//! - `d00.bin`/`d01.bin`/`d02.bin` Partner stats (`MaxHP +0x238C`, `ATK +0x2410`, `DEF +0x2426`, `SPD +0x243C`, `BRN +0x2452`)
//!
//! Secret/spoiler achievements (specific Mega forms, endgame areas, 999 stats, Ending Credits) carry
//! `hidden = true` so UIs display them as `???` until unlocked or explicitly revealed by clicking.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::decode_hud::DecodeSceneFlags;
use crate::memory::Memory;

/// Guest RAM address of current map code (`char[8]`, e.g. `tow01`, `tem01`, `dar01`, `mgm01`).
const MAP_CODE_ADDR: u32 = 0x004F_B6DC;
/// Guest RAM base of live `SaveData` (`0x4230` bytes).
const SAVE_DATA_BASE: u32 = 0x004F_B678;
/// Guest RAM active currency/slot index (`u32`, low byte).
const BIT_SLOT_ADDR: u32 = 0x004F_F2B8;
/// Guest RAM 256-bit bitfield of all Digimon species raised/evolved (`CFEvolutionMenu @ 0x00334BD4`, `d00.bin + 0x2468`).
const RAISED_DIGIMON_BITFIELD_ADDR: u32 = 0x004F_DAE4;

/// Supported UI languages across Windows, Linux, and Android frontends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiLang {
    Es,
    En,
    Ja,
}

impl UiLang {
    pub fn code(self) -> &'static str {
        match self {
            UiLang::Es => "es",
            UiLang::En => "en",
            UiLang::Ja => "ja",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "es" | "es-es" | "es-419" | "es-mx" | "es-ar" => Some(UiLang::Es),
            "en" | "en-us" | "en-gb" => Some(UiLang::En),
            "ja" | "jp" | "ja-jp" => Some(UiLang::Ja),
            _ => None,
        }
    }

    /// Detect UI language from host OS environment (`LC_ALL`/`LC_MESSAGES`/`LANG` on Unix, Win32 UI language on Windows).
    pub fn detect_system() -> Self {
        for var in ["RECODE_LANG", "LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(var) {
                let low = val.to_ascii_lowercase();
                if low.starts_with("ja") {
                    return UiLang::Ja;
                }
                if low.starts_with("es") {
                    return UiLang::Es;
                }
                if low.starts_with("en") {
                    return UiLang::En;
                }
            }
        }
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetUserDefaultUILanguage() -> u16;
            }
            let primary = unsafe { GetUserDefaultUILanguage() } & 0x03FF;
            return match primary {
                0x0A => UiLang::Es, // LANG_SPANISH
                0x11 => UiLang::Ja, // LANG_JAPANESE
                _ => UiLang::En,
            };
        }
        #[cfg(not(windows))]
        {
            UiLang::En
        }
    }

    pub fn resolve(override_code: &str) -> Self {
        Self::from_code(override_code).unwrap_or_else(Self::detect_system)
    }
}

/// Static metadata for a single Project Re:Code achievement.
#[derive(Debug, Clone, Copy)]
pub struct AchievementDef {
    pub id: &'static str,
    pub title_es: &'static str,
    pub desc_es: &'static str,
    pub title_en: &'static str,
    pub desc_en: &'static str,
    pub title_ja: &'static str,
    pub desc_ja: &'static str,
    pub category_es: &'static str,
    pub category_en: &'static str,
    pub category_ja: &'static str,
    pub icon: &'static str,
    pub points: u32,
    /// When true, UIs mask title & description as `???` until unlocked or revealed by user click.
    pub hidden: bool,
}

impl AchievementDef {
    pub fn title(&self, es: bool) -> &'static str {
        if es { self.title_es } else { self.title_en }
    }
    pub fn desc(&self, es: bool) -> &'static str {
        if es { self.desc_es } else { self.desc_en }
    }
    pub fn category(&self, es: bool) -> &'static str {
        if es { self.category_es } else { self.category_en }
    }
    pub fn title_lang(&self, lang: UiLang) -> &'static str {
        match lang {
            UiLang::Es => self.title_es,
            UiLang::En => self.title_en,
            UiLang::Ja => self.title_ja,
        }
    }
    pub fn desc_lang(&self, lang: UiLang) -> &'static str {
        match lang {
            UiLang::Es => self.desc_es,
            UiLang::En => self.desc_en,
            UiLang::Ja => self.desc_ja,
        }
    }
    pub fn category_lang(&self, lang: UiLang) -> &'static str {
        match lang {
            UiLang::Es => self.category_es,
            UiLang::En => self.category_en,
            UiLang::Ja => self.category_ja,
        }
    }
}

// Verified Digimon species ID tables from `Keep/LanguageKeep_jp.res` (`btx_11`) & `d00.bin` (`15 = Agumon`)
const CHAMPION_IDS: &[usize] = &[
    37, 38, 39, 40, 43, 45, 47, 48, 49, 50, 51, 53, 54, 55, 56, 57, 58, 59,
    61, 62, 63, 66, 67, 68, 69, 70, 82, 150, 153, 156, 158, 163, 164, 172,
    174, 176, 177, 178, 179, 180, 181, 182, 184, 186, 201, 202, 203, 204, 205, 206, 207, 217,
];

const ULTIMATE_IDS: &[usize] = &[
    72, 74, 75, 76, 77, 81, 83, 84, 85, 87, 88, 89, 90, 91, 92, 95, 97, 98,
    99, 100, 101, 142, 151, 154, 160, 168, 173, 183, 185, 187, 188, 189, 190,
    208, 209, 210, 211, 212, 213, 214, 215, 216, 218, 219, 220, 221, 222, 223,
];

const MEGA_IDS: &[usize] = &[
    102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 116, 117, 118,
    120, 121, 122, 123, 124, 125, 131, 132, 136, 137, 138, 139, 140, 141, 143, 148,
    155, 161, 166, 167, 175, 191, 192, 194, 224, 225, 226, 227, 228, 229, 230, 231,
    232, 233, 234, 235, 236, 237, 238, 239, 240, 241, 242, 243, 246, 247,
];

const WARGREYMON_IDS: &[usize] = &[103, 120, 124, 148, 132];
const METALGARURUMON_IDS: &[usize] = &[122, 241, 125, 131];
const OMEGAMON_IDS: &[usize] = &[116, 166];
const DUKEMON_IDS: &[usize] = &[121, 167, 123];
const DEMON_LORD_IDS: &[usize] = &[104, 105, 106, 107, 108, 109, 238, 246, 72, 243];
const ROYAL_KNIGHT_X_IDS: &[usize] = &[224, 225, 226, 191, 240, 227, 228, 136];

/// Complete catalog of 32 real gameplay Digimon World Re:Digitize Decode achievements (855 pts total).
pub const CATALOG: &[AchievementDef] = &[
    // --- Crianza y Cuidado ---
    AchievementDef {
        id: "feed_10",
        title_es: "Buen Apetito",
        desc_es: "Dale de comer a tu compañero Digimon 10 veces.",
        title_en: "Good Appetite",
        desc_en: "Feed your partner Digimon 10 times.",
        title_ja: "腹ペコパートナー",
        desc_ja: "パートナーデジモンに食事を10回与える。",
        category_es: "Crianza",
        category_en: "Raising",
        category_ja: "育成",
        icon: "FOOD",
        points: 10,
        hidden: false,
    },
    AchievementDef {
        id: "feed_50",
        title_es: "Chef de la Isla File",
        desc_es: "Dale de comer a tu compañero Digimon 50 veces.",
        title_en: "File Island Chef",
        desc_en: "Feed your partner Digimon 50 times.",
        title_ja: "ファイル島の料理長",
        desc_ja: "パートナーデジモンに食事を50回与える。",
        category_es: "Crianza",
        category_en: "Raising",
        category_ja: "育成",
        icon: "FOOD",
        points: 20,
        hidden: false,
    },
    AchievementDef {
        id: "gym_10",
        title_es: "Rutina de Gimnasio",
        desc_es: "Completa 10 sesiones en el Gimnasio de Entrenamiento.",
        title_en: "Gym Routine",
        desc_en: "Complete 10 sessions at the Training Gym.",
        title_ja: "トレーニング日課",
        desc_ja: "トレーニングジムで10回トレーニングを完了する。",
        category_es: "Crianza",
        category_en: "Raising",
        category_ja: "育成",
        icon: "GYM",
        points: 15,
        hidden: false,
    },
    AchievementDef {
        id: "gym_50",
        title_es: "Disciplina de Hierro",
        desc_es: "Completa 50 sesiones en el Gimnasio de Entrenamiento.",
        title_en: "Iron Discipline",
        desc_en: "Complete 50 sessions at the Training Gym.",
        title_ja: "鋼の鍛錬",
        desc_ja: "トレーニングジムで50回トレーニングを完了する。",
        category_es: "Crianza",
        category_en: "Raising",
        category_ja: "育成",
        icon: "GYM",
        points: 30,
        hidden: false,
    },
    AchievementDef {
        id: "stat_500",
        title_es: "Poder en Ascenso",
        desc_es: "Alcanza 500 o más en ATK, DEF, VEL o INT (o 5,000+ HP) con tu compañero.",
        title_en: "Rising Power",
        desc_en: "Reach 500+ in ATK, DEF, SPD, or BRN (or 5,000+ HP) with your partner.",
        title_ja: "高まる力",
        desc_ja: "パートナーの攻撃・防御・素早さ・賢さを500以上（またはHP 5,000以上）にする。",
        category_es: "Crianza",
        category_en: "Raising",
        category_ja: "育成",
        icon: "GYM",
        points: 20,
        hidden: false,
    },
    AchievementDef {
        id: "stat_999",
        title_es: "Perfección Digital",
        desc_es: "Lleva al máximo (999) una estadística de combate (o 9,999 HP) con tu compañero.",
        title_en: "Digital Perfection",
        desc_en: "Max out a combat stat to 999 (or 9,999 HP) with your partner.",
        title_ja: "デジタルの極致",
        desc_ja: "パートナーのいずれかの戦闘ステータスを999（またはHP 9,999）にする。",
        category_es: "Crianza",
        category_en: "Raising",
        category_ja: "育成",
        icon: "CROWN",
        points: 40,
        hidden: true,
    },
    // --- Pesca y Actividades ---
    AchievementDef {
        id: "fish_1",
        title_es: "Primera Captura",
        desc_es: "Pesca tu primer pez en la Isla File.",
        title_en: "First Catch",
        desc_en: "Catch your first fish on File Island.",
        title_ja: "初めての釣果",
        desc_ja: "ファイル島で初めて魚を釣り上げる。",
        category_es: "Pesca y Actividades",
        category_en: "Fishing & Activities",
        category_ja: "釣り・アクティビティ",
        icon: "FISH",
        points: 10,
        hidden: false,
    },
    AchievementDef {
        id: "fish_10",
        title_es: "Pescador Experto",
        desc_es: "Pesca 10 peces en las costas y lagos del Mundo Digital.",
        title_en: "Expert Angler",
        desc_en: "Catch 10 fish across the Digital World.",
        title_ja: "熟練の釣り師",
        desc_ja: "デジタルワールドで魚を累計10匹釣り上げる。",
        category_es: "Pesca y Actividades",
        category_en: "Fishing & Activities",
        category_ja: "釣り・アクティビティ",
        icon: "FISH",
        points: 20,
        hidden: false,
    },
    AchievementDef {
        id: "fish_30",
        title_es: "Leyenda de la Caña",
        desc_es: "Pesca 30 peces en total a lo largo de tu aventura.",
        title_en: "Rod Legend",
        desc_en: "Catch 30 fish across your adventure.",
        title_ja: "伝説の釣り人",
        desc_ja: "冒険を通じて魚を累計30匹釣り上げる。",
        category_es: "Pesca y Actividades",
        category_en: "Fishing & Activities",
        category_ja: "釣り・アクティビティ",
        icon: "FISH",
        points: 30,
        hidden: false,
    },
    AchievementDef {
        id: "colosseum_win",
        title_es: "Gladiador del Coliseo",
        desc_es: "Completa un torneo en el Coliseo de la Digitorre.",
        title_en: "Colosseum Gladiator",
        desc_en: "Complete a tournament at the Digimon Tower Colosseum.",
        title_ja: "コロシアムの闘士",
        desc_ja: "デジタワーのコロシアム大会を制覇する。",
        category_es: "Pesca y Actividades",
        category_en: "Fishing & Activities",
        category_ja: "釣り・アクティビティ",
        icon: "ARENA",
        points: 20,
        hidden: false,
    },
    AchievementDef {
        id: "tower_summit",
        title_es: "Cima de la Digitorre",
        desc_es: "Alcanza los pisos altos (P50+) o la cima de la Digitorre.",
        title_en: "Digimon Tower Summit",
        desc_en: "Reach the upper floors (50F+) or summit of Digimon Tower.",
        title_ja: "デジタワー頂上",
        desc_ja: "デジタワーの上層階（50階以上）または最上階へ到達する。",
        category_es: "Pesca y Actividades",
        category_en: "Fishing & Activities",
        category_ja: "釣り・アクティビティ",
        icon: "ARENA",
        points: 35,
        hidden: true,
    },
    // --- Combate y Economía ---
    AchievementDef {
        id: "battle_1",
        title_es: "Bautismo de Fuego",
        desc_es: "Completa tu primer combate Digimon.",
        title_en: "Baptism of Fire",
        desc_en: "Complete your first Digimon battle.",
        title_ja: "初陣",
        desc_ja: "初めてのデジモンバトルを完了する。",
        category_es: "Combate",
        category_en: "Combat",
        category_ja: "バトル",
        icon: "SWORD",
        points: 10,
        hidden: false,
    },
    AchievementDef {
        id: "battle_25",
        title_es: "Domador Veterano",
        desc_es: "Completa 25 combates en el Mundo Digital.",
        title_en: "Veteran Tamer",
        desc_en: "Complete 25 battles in the Digital World.",
        title_ja: "歴戦のテイマー",
        desc_ja: "デジタルワールドでバトルを25回完了する。",
        category_es: "Combate",
        category_en: "Combat",
        category_ja: "バトル",
        icon: "SWORD",
        points: 20,
        hidden: false,
    },
    AchievementDef {
        id: "battle_100",
        title_es: "Guerrero Imparable",
        desc_es: "Completa 100 combates en el Mundo Digital.",
        title_en: "Unstoppable Warrior",
        desc_en: "Complete 100 battles in the Digital World.",
        title_ja: "不屈の戦士",
        desc_ja: "デジタルワールドでバトルを100回完了する。",
        category_es: "Combate",
        category_en: "Combat",
        category_ja: "バトル",
        icon: "CROWN",
        points: 35,
        hidden: false,
    },
    AchievementDef {
        id: "bits_100k",
        title_es: "Fortuna Digital",
        desc_es: "Acumula 100,000 Bit o más en tu cartera.",
        title_en: "Digital Fortune",
        desc_en: "Hold 100,000 Bit or more in your wallet.",
        title_ja: "デジタル長者",
        desc_ja: "所持金を100,000 Bit以上貯める。",
        category_es: "Combate",
        category_en: "Combat",
        category_ja: "バトル",
        icon: "BITS",
        points: 25,
        hidden: false,
    },
    // --- Digievolución y Formas Mega ---
    AchievementDef {
        id: "evo_champion",
        title_es: "Primera Digievolución",
        desc_es: "Evoluciona a tu compañero a fase Campeón.",
        title_en: "First Digivolution",
        desc_en: "Digivolve your partner to Champion stage.",
        title_ja: "初めての進化",
        desc_ja: "パートナーを成熟期へ進化させる。",
        category_es: "Digievolución",
        category_en: "Digivolution",
        category_ja: "進化",
        icon: "EVO",
        points: 15,
        hidden: false,
    },
    AchievementDef {
        id: "evo_ultimate",
        title_es: "Poder Definitivo",
        desc_es: "Evoluciona a tu compañero a fase Definitivo (Ultimate).",
        title_en: "Ultimate Power",
        desc_en: "Digivolve your partner to Ultimate stage.",
        title_ja: "完全体への到達",
        desc_ja: "パートナーを完全体へ進化させる。",
        category_es: "Digievolución",
        category_en: "Digivolution",
        category_ja: "進化",
        icon: "EVO",
        points: 20,
        hidden: false,
    },
    AchievementDef {
        id: "evo_mega",
        title_es: "Despertar Mega",
        desc_es: "Alcanza por primera vez la fase Mega con cualquier Digimon.",
        title_en: "Mega Awakening",
        desc_en: "Reach Mega stage for the first time with any Digimon.",
        title_ja: "究極体覚醒",
        desc_ja: "いずれかのデジモンを初めて究極体へ進化させる。",
        category_es: "Digievolución",
        category_en: "Digivolution",
        category_ja: "進化",
        icon: "EVO",
        points: 30,
        hidden: false,
    },
    AchievementDef {
        id: "evo_10_species",
        title_es: "Criador Versátil",
        desc_es: "Cría 10 especies distintas de Digimon.",
        title_en: "Versatile Tamer",
        desc_en: "Raise 10 different Digimon species.",
        title_ja: "多彩なブリーダー",
        desc_ja: "異なる10種類のデジモンを育成する。",
        category_es: "Digievolución",
        category_en: "Digivolution",
        category_ja: "進化",
        icon: "EVO",
        points: 25,
        hidden: false,
    },
    AchievementDef {
        id: "evo_30_species",
        title_es: "Enciclopedia Viva",
        desc_es: "Cría 30 especies distintas de Digimon.",
        title_en: "Living Encyclopedia",
        desc_en: "Raise 30 different Digimon species.",
        title_ja: "生きたデジモン図鑑",
        desc_ja: "異なる30種類のデジモンを育成する。",
        category_es: "Digievolución",
        category_en: "Digivolution",
        category_ja: "進化",
        icon: "CROWN",
        points: 40,
        hidden: false,
    },
    AchievementDef {
        id: "mega_wargreymon",
        title_es: "Fuerza de Gaia",
        desc_es: "Evoluciona a WarGreymon (o WarGreymon X / BlackWarGreymon / VictoryGreymon).",
        title_en: "Terra Force",
        desc_en: "Digivolve into WarGreymon (or WarGreymon X / BlackWarGreymon / VictoryGreymon).",
        title_ja: "ガイアフォース",
        desc_ja: "ウォーグレイモン（またはX抗体／ブラック／ビクトリーグレイモン）へ進化させる。",
        category_es: "Formas Mega",
        category_en: "Mega Forms",
        category_ja: "究極体",
        icon: "EVO",
        points: 30,
        hidden: true,
    },
    AchievementDef {
        id: "mega_metalgarurumon",
        title_es: "Cero Absoluto",
        desc_es: "Evoluciona a MetalGarurumon (o MetalGarurumon X / BlackMetalGarurumon / ZeedGarurumon).",
        title_en: "Absolute Zero",
        desc_en: "Digivolve into MetalGarurumon (or MetalGarurumon X / BlackMetalGarurumon / ZeedGarurumon).",
        title_ja: "コキュートスブレス",
        desc_ja: "メタルガルルモン（またはX抗体／ブラック／ズィードガルルモン）へ進化させる。",
        category_es: "Formas Mega",
        category_en: "Mega Forms",
        category_ja: "究極体",
        icon: "EVO",
        points: 30,
        hidden: true,
    },
    AchievementDef {
        id: "mega_omegamon",
        title_es: "Caballero de la Esperanza",
        desc_es: "Evoluciona al legendario Omegamon (u Omegamon X).",
        title_en: "Knight of Hope",
        desc_en: "Digivolve into the legendary Omegamon (or Omegamon X).",
        title_ja: "希望の聖騎士",
        desc_ja: "伝説のオメガモン（またはオメガモンX抗体）へ進化させる。",
        category_es: "Formas Mega",
        category_en: "Mega Forms",
        category_ja: "究極体",
        icon: "CROWN",
        points: 40,
        hidden: true,
    },
    AchievementDef {
        id: "mega_dukemon",
        title_es: "Escudo Carmesí",
        desc_es: "Evoluciona a Gallantmon / Dukemon (o Gallantmon X / ChaosGallantmon).",
        title_en: "Crimson Shield",
        desc_en: "Digivolve into Gallantmon / Dukemon (or Gallantmon X / ChaosGallantmon).",
        title_ja: "紅蓮の聖騎士",
        desc_ja: "デュークモン（またはX抗体／カオスデュークモン）へ進化させる。",
        category_es: "Formas Mega",
        category_en: "Mega Forms",
        category_ja: "究極体",
        icon: "EVO",
        points: 30,
        hidden: true,
    },
    AchievementDef {
        id: "mega_demon_lord",
        title_es: "Siete Pecados Digitales",
        desc_es: "Evoluciona a uno de los Siete Grandes Señores Demonio (Beelzemon, Lilithmon, Barbamon, Leviamon, Daemon, Belphemon o Lucemon).",
        title_en: "Seven Digital Sins",
        desc_en: "Digivolve into one of the Seven Great Demon Lords (Beelzemon, Lilithmon, Barbamon, Leviamon, Daemon, Belphemon, or Lucemon).",
        title_ja: "七大魔王",
        desc_ja: "七大魔王（ベルゼブモン、リリスモン、バルバモン、リヴァイアモン、デーモン、ベルフェモン、ルーチェモン）のいずれかへ進化させる。",
        category_es: "Formas Mega",
        category_en: "Mega Forms",
        category_ja: "究極体",
        icon: "DARK",
        points: 35,
        hidden: true,
    },
    AchievementDef {
        id: "mega_royal_x",
        title_es: "Caballero Real / Anticuerpo X",
        desc_es: "Evoluciona a Alphamon, UlforceVeedramon, Magnamon, Imperialdramon o Examon.",
        title_en: "Royal Knight / X-Antibody",
        desc_en: "Digivolve into Alphamon, UlforceVeedramon, Magnamon, Imperialdramon, or Examon.",
        title_ja: "ロイヤルナイツ / X抗体",
        desc_ja: "アルファモン、アルフォースブイドラモン、マグナモン、インペリアルドラモン、エグザモンのいずれかへ進化させる。",
        category_es: "Formas Mega",
        category_en: "Mega Forms",
        category_ja: "究極体",
        icon: "CROWN",
        points: 35,
        hidden: true,
    },
    // --- Exploración e Historia ---
    AchievementDef {
        id: "explorer_15",
        title_es: "Viajero de la Isla File",
        desc_es: "Descubre 15 zonas distintas del Mundo Digital.",
        title_en: "File Island Traveler",
        desc_en: "Discover 15 distinct areas of the Digital World.",
        title_ja: "ファイル島の旅人",
        desc_ja: "デジタルワールドの異なる15エリアを発見する。",
        category_es: "Exploración",
        category_en: "Exploration",
        category_ja: "探索",
        icon: "MAP",
        points: 15,
        hidden: false,
    },
    AchievementDef {
        id: "explorer_40",
        title_es: "Cartógrafo Digital",
        desc_es: "Descubre 40 zonas distintas del Mundo Digital.",
        title_en: "Digital Cartographer",
        desc_en: "Discover 40 distinct areas of the Digital World.",
        title_ja: "デジタル地図職人",
        desc_ja: "デジタルワールドの異なる40エリアを発見する。",
        category_es: "Exploración",
        category_en: "Exploration",
        category_ja: "探索",
        icon: "MAP",
        points: 30,
        hidden: false,
    },
    AchievementDef {
        id: "story_binary_castle",
        title_es: "Asalto al Castillo Binario",
        desc_es: "Alcanza el Castillo Binario en la recta clave de la historia.",
        title_en: "Binary Castle Assault",
        desc_en: "Reach Binary Castle during the main story.",
        title_ja: "バイナリキャッスル突入",
        desc_ja: "メインストーリーでバイナリキャッスルへ到達する。",
        category_es: "Historia",
        category_en: "Story",
        category_ja: "ストーリー",
        icon: "DARK",
        points: 25,
        hidden: true,
    },
    AchievementDef {
        id: "story_dark_area",
        title_es: "Descenso al Abismo",
        desc_es: "Adéntrate en el Área Oscura.",
        title_en: "Descent into the Abyss",
        desc_en: "Venture into the Dark Area.",
        title_ja: "ダークエリアへの降下",
        desc_ja: "ダークエリアの深淵へと足を踏み入れる。",
        category_es: "Historia",
        category_en: "Story",
        category_ja: "ストーリー",
        icon: "DARK",
        points: 30,
        hidden: true,
    },
    AchievementDef {
        id: "story_infinity_mt",
        title_es: "Desafío del Monte Infinito",
        desc_es: "Llega al Monte Infinito y enfréntate a sus pruebas.",
        title_en: "Infinity Mountain Challenge",
        desc_en: "Reach Infinity Mountain and face its trials.",
        title_ja: "ムゲンマウンテンの試練",
        desc_ja: "ムゲンマウンテンへ到達し、その試練に挑む。",
        category_es: "Historia",
        category_en: "Story",
        category_ja: "ストーリー",
        icon: "DARK",
        points: 35,
        hidden: true,
    },
    AchievementDef {
        id: "story_credits",
        title_es: "Mundo Decodificado",
        desc_es: "Completa la historia principal y llega hasta los créditos finales.",
        title_en: "World Decoded",
        desc_en: "Complete the main story and reach the ending credits.",
        title_ja: "デコードされし世界",
        desc_ja: "メインストーリーをクリアし、エンディングクレジットへ到達する。",
        category_es: "Historia",
        category_en: "Story",
        category_ja: "ストーリー",
        icon: "CROWN",
        points: 50,
        hidden: true,
    },
];

pub fn total_possible_points() -> u32 {
    CATALOG.iter().map(|a| a.points).sum()
}

pub fn find_def(id: &str) -> Option<&'static AchievementDef> {
    CATALOG.iter().find(|a| a.id == id)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AchievementStats {
    #[serde(default)]
    pub visited_zones: BTreeSet<String>,
    #[serde(default)]
    pub battles_completed: u32,
    #[serde(default)]
    pub training_completed: u32,
    #[serde(default)]
    pub foods_given: u32,
    #[serde(default)]
    pub fish_caught: u32,
    #[serde(default)]
    pub tournaments_completed: u32,
    #[serde(default)]
    pub species_raised: u32,
    #[serde(default)]
    pub max_stat_seen: u32,
    #[serde(default)]
    pub max_hp_seen: u32,
    #[serde(default)]
    pub max_bits_seen: u32,
    #[serde(default)]
    pub playtime_secs: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AchievementSave {
    #[serde(default = "default_version")]
    pub version: u32,
    /// Achievement ID -> UNIX unlock timestamp (seconds)
    #[serde(default)]
    pub unlocked: BTreeMap<String, u64>,
    #[serde(default)]
    pub stats: AchievementStats,
}

fn default_version() -> u32 {
    2
}

impl AchievementSave {
    pub fn load(path: &Path) -> Self {
        let mut loaded = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .unwrap_or_default();
        // Drop legacy v1 menu-filler IDs that are no longer in CATALOG so counts stay clean
        loaded.unlocked.retain(|id, _| find_def(id).is_some());
        loaded.version = 2;
        loaded
    }

    pub fn save_atomic(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, &json).is_ok() {
                if std::fs::rename(&tmp, path).is_err() {
                    let _ = std::fs::write(path, &json);
                    let _ = std::fs::remove_file(&tmp);
                }
            }
        }
    }

    pub fn earned_points(&self) -> u32 {
        CATALOG
            .iter()
            .filter(|d| self.unlocked.contains_key(d.id))
            .map(|d| d.points)
            .sum()
    }

    pub fn unlocked_count(&self) -> usize {
        CATALOG
            .iter()
            .filter(|d| self.unlocked.contains_key(d.id))
            .count()
    }
}

/// Toast notification queued whenever an achievement unlocks.
#[derive(Debug, Clone, Serialize)]
pub struct AchievementToast {
    pub id: String,
    pub title_es: String,
    pub desc_es: String,
    pub title_en: String,
    pub desc_en: String,
    pub title_ja: String,
    pub desc_ja: String,
    pub category_es: String,
    pub category_en: String,
    pub category_ja: String,
    pub icon: String,
    pub points: u32,
}

impl AchievementToast {
    pub fn title_lang(&self, lang: UiLang) -> &str {
        match lang {
            UiLang::Es => &self.title_es,
            UiLang::En => &self.title_en,
            UiLang::Ja => &self.title_ja,
        }
    }
    pub fn desc_lang(&self, lang: UiLang) -> &str {
        match lang {
            UiLang::Es => &self.desc_es,
            UiLang::En => &self.desc_en,
            UiLang::Ja => &self.desc_ja,
        }
    }
}

impl From<&'static AchievementDef> for AchievementToast {
    fn from(d: &'static AchievementDef) -> Self {
        Self {
            id: d.id.to_owned(),
            title_es: d.title_es.to_owned(),
            desc_es: d.desc_es.to_owned(),
            title_en: d.title_en.to_owned(),
            desc_en: d.desc_en.to_owned(),
            title_ja: d.title_ja.to_owned(),
            desc_ja: d.desc_ja.to_owned(),
            category_es: d.category_es.to_owned(),
            category_en: d.category_en.to_owned(),
            category_ja: d.category_ja.to_owned(),
            icon: d.icon.to_owned(),
            points: d.points,
        }
    }
}

/// Real-time 3DS RAM, scene-flag & savedata achievement tracker (shared by PC and Android).
pub struct AchievementTracker {
    data_dir: PathBuf,
    save_path: PathBuf,
    save: AchievementSave,
    toasts: VecDeque<AchievementToast>,
    frame_counter: u32,
    pending_flags: DecodeSceneFlags,
    in_battle_result: bool,
    in_training_result: bool,
    in_food_result: bool,
    in_fish_caught: bool,
    in_tournament_result: bool,
    battle_cd: u8,
    training_cd: u8,
    food_cd: u8,
    fish_cd: u8,
    tournament_cd: u8,
    save_scan_secs: u8,
    last_d00_mtime: u64,
    dirty_stats: bool,
    secs_since_flush: u32,
}

impl AchievementTracker {
    pub fn open(data_dir: &Path) -> Self {
        let save_path = data_dir.join("achievements.json");
        let save = AchievementSave::load(&save_path);
        let mut tracker = Self {
            data_dir: data_dir.to_path_buf(),
            save_path,
            save,
            toasts: VecDeque::new(),
            frame_counter: 0,
            pending_flags: DecodeSceneFlags::empty(),
            in_battle_result: false,
            in_training_result: false,
            in_food_result: false,
            in_fish_caught: false,
            in_tournament_result: false,
            battle_cd: 0,
            training_cd: 0,
            food_cd: 0,
            fish_cd: 0,
            tournament_cd: 0,
            save_scan_secs: 0,
            last_d00_mtime: 0,
            dirty_stats: false,
            secs_since_flush: 0,
        };
        // Retroactively check existing d00..d02 saves silently on boot (no toast spam on startup)
        tracker.scan_savedata_files(false);
        tracker.flush();
        tracker
    }

    pub fn save_data(&self) -> &AchievementSave {
        &self.save
    }

    pub fn save_path(&self) -> &Path {
        &self.save_path
    }

    pub fn pop_toast(&mut self) -> Option<AchievementToast> {
        self.toasts.pop_front()
    }

    pub fn flush(&mut self) {
        if self.dirty_stats {
            self.save.save_atomic(&self.save_path);
            self.dirty_stats = false;
            self.secs_since_flush = 0;
        }
    }

    /// Accumulates per-frame scene flags and evaluates RAM + milestones once every 60 frames (~1 Hz).
    pub fn tick(&mut self, memory: &mut Memory, scene_flags: DecodeSceneFlags) {
        self.pending_flags |= scene_flags;

        // Edge-detect result screens per frame so fast A-button skips always count cleanly (4s debounce).
        let now_battle = scene_flags.contains(DecodeSceneFlags::BATTLE_RESULT);
        if now_battle && !self.in_battle_result && self.battle_cd == 0 {
            self.save.stats.battles_completed = self.save.stats.battles_completed.saturating_add(1);
            self.battle_cd = 4;
            self.dirty_stats = true;
        }
        self.in_battle_result = now_battle;

        let now_train = scene_flags.contains(DecodeSceneFlags::TRAINING_RESULT);
        if now_train && !self.in_training_result && self.training_cd == 0 {
            self.save.stats.training_completed = self.save.stats.training_completed.saturating_add(1);
            self.training_cd = 4;
            self.dirty_stats = true;
        }
        self.in_training_result = now_train;

        let now_food = scene_flags.contains(DecodeSceneFlags::FOOD_RESULT);
        if now_food && !self.in_food_result && self.food_cd == 0 {
            self.save.stats.foods_given = self.save.stats.foods_given.saturating_add(1);
            self.food_cd = 3;
            self.dirty_stats = true;
        }
        self.in_food_result = now_food;

        let now_fish = scene_flags.contains(DecodeSceneFlags::FISH_CAUGHT);
        if now_fish && !self.in_fish_caught && self.fish_cd == 0 {
            self.save.stats.fish_caught = self.save.stats.fish_caught.saturating_add(1);
            self.fish_cd = 4;
            self.dirty_stats = true;
        }
        self.in_fish_caught = now_fish;

        let now_tourn = scene_flags.contains(DecodeSceneFlags::TOURNAMENT_RESULT);
        if now_tourn && !self.in_tournament_result && self.tournament_cd == 0 {
            self.save.stats.tournaments_completed = self.save.stats.tournaments_completed.saturating_add(1);
            self.tournament_cd = 5;
            self.dirty_stats = true;
        }
        self.in_tournament_result = now_tourn;

        self.frame_counter = self.frame_counter.wrapping_add(1);
        if self.frame_counter % 60 != 0 {
            return;
        }

        self.battle_cd = self.battle_cd.saturating_sub(1);
        self.training_cd = self.training_cd.saturating_sub(1);
        self.food_cd = self.food_cd.saturating_sub(1);
        self.fish_cd = self.fish_cd.saturating_sub(1);
        self.tournament_cd = self.tournament_cd.saturating_sub(1);

        let flags = self.pending_flags;
        self.pending_flags = DecodeSceneFlags::empty();

        let map_code = read_map_code(memory);
        let in_world = map_code.is_some();

        let mut unlocked_any = false;

        if in_world {
            self.save.stats.playtime_secs = self.save.stats.playtime_secs.saturating_add(1);
            self.dirty_stats = true;
        }

        // Story / Ending Credits (`Camp_EndrollObject`)
        if flags.contains(DecodeSceneFlags::ENDROLL) {
            unlocked_any |= self.unlock("story_credits", true);
        }

        if let Some(ref code) = map_code {
            if self.save.stats.visited_zones.insert(code.clone()) {
                self.dirty_stats = true;
            }
            if code.starts_with("tem") {
                unlocked_any |= self.unlock("story_binary_castle", true);
            }
            if code.starts_with("dar") {
                unlocked_any |= self.unlock("story_dark_area", true);
            }
            if code.starts_with("mgm") {
                unlocked_any |= self.unlock("story_infinity_mt", true);
            }
            if matches!(
                code.as_str(),
                "are11" | "are12" | "are13" | "are50" | "are60" | "are70" | "are80" | "are90"
            ) {
                unlocked_any |= self.unlock("tower_summit", true);
            }
        }

        // Live Bits + Live Digivolution Raised Bitfield (0x004F_DAE4, 32 bytes) ONLY when in-world
        if in_world {
            if let Some(bits) = read_bits(memory) {
                if bits > self.save.stats.max_bits_seen {
                    self.save.stats.max_bits_seen = bits;
                    self.dirty_stats = true;
                }
                if bits >= 100_000 {
                    unlocked_any |= self.unlock("bits_100k", true);
                }
            }

            if let Some(bitfield) = read_raised_bitfield(memory) {
                unlocked_any |= self.eval_raised_bitfield(&bitfield, true);
            }
        }

        // Check d00..d02 saves every 4 seconds for Partner MaxHP / ATK / DEF / SPD / BRN milestones
        self.save_scan_secs = self.save_scan_secs.saturating_add(1);
        if self.save_scan_secs >= 4 {
            self.save_scan_secs = 0;
            unlocked_any |= self.scan_savedata_files(true);
        }

        // Evaluate cumulative gameplay counters
        if self.save.stats.foods_given >= 10 {
            unlocked_any |= self.unlock("feed_10", true);
        }
        if self.save.stats.foods_given >= 50 {
            unlocked_any |= self.unlock("feed_50", true);
        }
        if self.save.stats.training_completed >= 10 {
            unlocked_any |= self.unlock("gym_10", true);
        }
        if self.save.stats.training_completed >= 50 {
            unlocked_any |= self.unlock("gym_50", true);
        }
        if self.save.stats.fish_caught >= 1 {
            unlocked_any |= self.unlock("fish_1", true);
        }
        if self.save.stats.fish_caught >= 10 {
            unlocked_any |= self.unlock("fish_10", true);
        }
        if self.save.stats.fish_caught >= 30 {
            unlocked_any |= self.unlock("fish_30", true);
        }
        if self.save.stats.tournaments_completed >= 1 {
            unlocked_any |= self.unlock("colosseum_win", true);
        }
        if self.save.stats.battles_completed >= 1 {
            unlocked_any |= self.unlock("battle_1", true);
        }
        if self.save.stats.battles_completed >= 25 {
            unlocked_any |= self.unlock("battle_25", true);
        }
        if self.save.stats.battles_completed >= 100 {
            unlocked_any |= self.unlock("battle_100", true);
        }
        let zones = self.save.stats.visited_zones.len();
        if zones >= 15 {
            unlocked_any |= self.unlock("explorer_15", true);
        }
        if zones >= 40 {
            unlocked_any |= self.unlock("explorer_40", true);
        }

        self.secs_since_flush = self.secs_since_flush.saturating_add(1);
        if unlocked_any || (self.dirty_stats && self.secs_since_flush >= 45) {
            self.save.save_atomic(&self.save_path);
            self.dirty_stats = false;
            self.secs_since_flush = 0;
        }
    }

    fn eval_raised_bitfield(&mut self, bf: &[u8; 32], emit_toast: bool) -> bool {
        let mut unlocked_any = false;
        let has_id = |id: usize| -> bool { id < 248 && ((bf[id / 8] >> (id % 8)) & 1) != 0 };
        let has_any = |ids: &[usize]| -> bool { ids.iter().any(|&id| has_id(id)) };

        let count = (1..248usize).filter(|&id| has_id(id)).count() as u32;
        if count > self.save.stats.species_raised {
            self.save.stats.species_raised = count;
            self.dirty_stats = true;
        }

        if has_any(CHAMPION_IDS) || has_any(ULTIMATE_IDS) || has_any(MEGA_IDS) {
            unlocked_any |= self.unlock("evo_champion", emit_toast);
        }
        if has_any(ULTIMATE_IDS) || has_any(MEGA_IDS) {
            unlocked_any |= self.unlock("evo_ultimate", emit_toast);
        }
        if has_any(MEGA_IDS) {
            unlocked_any |= self.unlock("evo_mega", emit_toast);
        }
        if count >= 10 {
            unlocked_any |= self.unlock("evo_10_species", emit_toast);
        }
        if count >= 30 {
            unlocked_any |= self.unlock("evo_30_species", emit_toast);
        }
        if has_any(WARGREYMON_IDS) {
            unlocked_any |= self.unlock("mega_wargreymon", emit_toast);
        }
        if has_any(METALGARURUMON_IDS) {
            unlocked_any |= self.unlock("mega_metalgarurumon", emit_toast);
        }
        if has_any(OMEGAMON_IDS) {
            unlocked_any |= self.unlock("mega_omegamon", emit_toast);
        }
        if has_any(DUKEMON_IDS) {
            unlocked_any |= self.unlock("mega_dukemon", emit_toast);
        }
        if has_any(DEMON_LORD_IDS) {
            unlocked_any |= self.unlock("mega_demon_lord", emit_toast);
        }
        if has_any(ROYAL_KNIGHT_X_IDS) {
            unlocked_any |= self.unlock("mega_royal_x", emit_toast);
        }
        unlocked_any
    }

    /// Reads verified `d00.bin..d02.bin` (`DXDR`) saves when modified to check Partner stat milestones.
    fn scan_savedata_files(&mut self, emit_toast: bool) -> bool {
        let save_dir = self.data_dir.join("user").join("savedata").join("00040000000AFC00");
        let mut newest_mtime = 0u64;
        for name in ["d00.bin", "d01.bin", "d02.bin"] {
            let p = save_dir.join(name);
            if let Ok(meta) = std::fs::metadata(&p) {
                if let Ok(mt) = meta.modified() {
                    let secs = mt.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                    newest_mtime = newest_mtime.max(secs);
                }
            }
        }
        if newest_mtime == 0 || newest_mtime == self.last_d00_mtime {
            return false;
        }
        self.last_d00_mtime = newest_mtime;

        let mut unlocked_any = false;
        for name in ["d00.bin", "d01.bin", "d02.bin"] {
            let p = save_dir.join(name);
            let Ok(bytes) = std::fs::read(&p) else { continue };
            if bytes.len() < 0x2490 || &bytes[0..4] != b"DXDR" {
                continue;
            }
            let r16 = |off: usize| -> u32 { u16::from_le_bytes([bytes[off], bytes[off + 1]]) as u32 };
            let bits = u32::from_le_bytes([bytes[0x24], bytes[0x25], bytes[0x26], bytes[0x27]]);
            let max_hp = r16(0x238C);
            let atk = r16(0x2410);
            let def = r16(0x2426);
            let spd = r16(0x243C);
            let brn = r16(0x2452);
            let best_stat = atk.max(def).max(spd).max(brn);

            if bits <= 9_999_999 && bits > self.save.stats.max_bits_seen {
                self.save.stats.max_bits_seen = bits;
                self.dirty_stats = true;
            }
            if max_hp <= 9_999 && max_hp > self.save.stats.max_hp_seen {
                self.save.stats.max_hp_seen = max_hp;
                self.dirty_stats = true;
            }
            if best_stat <= 999 && best_stat > self.save.stats.max_stat_seen {
                self.save.stats.max_stat_seen = best_stat;
                self.dirty_stats = true;
            }
            if (best_stat >= 500 && best_stat <= 999) || (max_hp >= 5_000 && max_hp <= 9_999) {
                unlocked_any |= self.unlock("stat_500", emit_toast);
            }
            if best_stat == 999 || max_hp == 9_999 {
                unlocked_any |= self.unlock("stat_999", emit_toast);
            }
            if bits >= 100_000 && bits <= 9_999_999 {
                unlocked_any |= self.unlock("bits_100k", emit_toast);
            }
            let mut bf = [0u8; 32];
            bf.copy_from_slice(&bytes[0x2468..0x2488]);
            unlocked_any |= self.eval_raised_bitfield(&bf, emit_toast);
        }
        unlocked_any
    }

    fn unlock(&mut self, id: &str, emit_toast: bool) -> bool {
        if self.save.unlocked.contains_key(id) {
            return false;
        }
        let Some(def) = find_def(id) else {
            return false;
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.save.unlocked.insert(id.to_owned(), now);
        self.dirty_stats = true;
        log::info!("Achievement unlocked: {} (+{} pts)", def.title_es, def.points);
        if emit_toast {
            self.toasts.push_back(AchievementToast::from(def));
        }
        true
    }
}

fn read_map_code(memory: &mut Memory) -> Option<String> {
    if !memory.is_readable(MAP_CODE_ADDR, 8) {
        return None;
    }
    let mut buf = [0u8; 8];
    memory.read_bytes(MAP_CODE_ADDR, &mut buf);
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    if end < 4 || end > 7 {
        return None;
    }
    let slice = &buf[..end];
    if !slice[0..3].iter().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    if !slice[3..].iter().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    std::str::from_utf8(slice).ok().map(|s| s.to_owned())
}

fn read_bits(memory: &mut Memory) -> Option<u32> {
    if !memory.is_readable(BIT_SLOT_ADDR, 4) {
        return None;
    }
    let mut sbuf = [0u8; 4];
    memory.read_bytes(BIT_SLOT_ADDR, &mut sbuf);
    let slot = u32::from_le_bytes(sbuf) & 0xFF;
    if slot > 4 {
        return None;
    }
    let addr = SAVE_DATA_BASE.wrapping_add(slot * 4).wrapping_add(0x3C);
    if !memory.is_readable(addr, 4) {
        return None;
    }
    let mut bbuf = [0u8; 4];
    memory.read_bytes(addr, &mut bbuf);
    let bits = u32::from_le_bytes(bbuf);
    if bits <= 9_999_999 {
        Some(bits)
    } else {
        None
    }
}

fn read_raised_bitfield(memory: &mut Memory) -> Option<[u8; 32]> {
    if !memory.is_readable(RAISED_DIGIMON_BITFIELD_ADDR, 32) {
        return None;
    }
    let mut bf = [0u8; 32];
    memory.read_bytes(RAISED_DIGIMON_BITFIELD_ADDR, &mut bf);
    // Sanity: at least 1 species raised (and not all 0xFF garbage)
    let ones: u32 = bf.iter().map(|b| b.count_ones()).sum();
    if ones >= 1 && ones < 248 {
        Some(bf)
    } else {
        None
    }
}

#[derive(Serialize)]
struct ExportItem<'a> {
    id: &'a str,
    title: &'a str,
    desc: &'a str,
    category: &'a str,
    title_es: &'a str,
    desc_es: &'a str,
    category_es: &'a str,
    title_en: &'a str,
    desc_en: &'a str,
    category_en: &'a str,
    title_ja: &'a str,
    desc_ja: &'a str,
    category_ja: &'a str,
    icon: &'a str,
    points: u32,
    hidden: bool,
    unlocked: bool,
    unlocked_at: u64,
}

#[derive(Serialize)]
struct ExportPayload<'a> {
    unlocked_count: usize,
    total_count: usize,
    earned_points: u32,
    total_points: u32,
    zones_visited: usize,
    battles_completed: u32,
    training_completed: u32,
    foods_given: u32,
    fish_caught: u32,
    species_raised: u32,
    max_bits_seen: u32,
    playtime_secs: u64,
    items: Vec<ExportItem<'a>>,
}

/// Exports the complete catalog + unlock status as JSON for Android Java UI or PC Launchers.
pub fn export_catalog_json(data_dir: &Path, spanish: bool) -> String {
    let save = AchievementSave::load(&data_dir.join("achievements.json"));
    export_catalog_json_from_save(&save, spanish)
}

pub fn export_catalog_json_from_save(save: &AchievementSave, spanish: bool) -> String {
    let items: Vec<ExportItem<'_>> = CATALOG
        .iter()
        .map(|d| {
            let ts = save.unlocked.get(d.id).copied().unwrap_or(0);
            ExportItem {
                id: d.id,
                title: d.title(spanish),
                desc: d.desc(spanish),
                category: d.category(spanish),
                title_es: d.title_es,
                desc_es: d.desc_es,
                category_es: d.category_es,
                title_en: d.title_en,
                desc_en: d.desc_en,
                category_en: d.category_en,
                title_ja: d.title_ja,
                desc_ja: d.desc_ja,
                category_ja: d.category_ja,
                icon: d.icon,
                points: d.points,
                hidden: d.hidden,
                unlocked: ts > 0 || save.unlocked.contains_key(d.id),
                unlocked_at: ts,
            }
        })
        .collect();
    let payload = ExportPayload {
        unlocked_count: save.unlocked_count(),
        total_count: CATALOG.len(),
        earned_points: save.earned_points(),
        total_points: total_possible_points(),
        zones_visited: save.stats.visited_zones.len(),
        battles_completed: save.stats.battles_completed,
        training_completed: save.stats.training_completed,
        foods_given: save.stats.foods_given,
        fish_caught: save.stats.fish_caught,
        species_raised: save.stats.species_raised,
        max_bits_seen: save.stats.max_bits_seen,
        playtime_secs: save.stats.playtime_secs,
        items,
    };
    serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_ids_are_unique_and_hidden_secrets_exist() {
        let mut seen = HashSet::new();
        assert_eq!(CATALOG.len(), 32);
        let hidden_count = CATALOG.iter().filter(|a| a.hidden).count();
        assert!(hidden_count >= 10, "expected secret spoiler achievements");
        for d in CATALOG {
            assert!(seen.insert(d.id), "duplicate achievement id: {}", d.id);
            assert!(!d.title_es.is_empty());
            assert!(!d.title_en.is_empty());
            assert!(d.points > 0);
        }
        assert_eq!(total_possible_points(), 855);
    }

    #[test]
    fn raised_bitfield_unlocks_mega_forms() {
        let dir = std::env::temp_dir().join("recode_ach_test_mega");
        let _ = std::fs::remove_dir_all(&dir);
        let mut tracker = AchievementTracker::open(&dir);

        let mut bf = [0u8; 32];
        // Set Agumon (15), WarGreymon (103), Omegamon (116)
        for id in [15usize, 103, 116] {
            bf[id / 8] |= 1 << (id % 8);
        }
        assert!(tracker.eval_raised_bitfield(&bf, true));
        assert!(tracker.save_data().unlocked.contains_key("evo_mega"));
        assert!(tracker.save_data().unlocked.contains_key("mega_wargreymon"));
        assert!(tracker.save_data().unlocked.contains_key("mega_omegamon"));
        assert!(!tracker.save_data().unlocked.contains_key("mega_dukemon"));
        assert_eq!(tracker.save_data().stats.species_raised, 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_round_trip_and_export_json_includes_hidden() {
        let dir = std::env::temp_dir().join("recode_ach_test_rt2");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("achievements.json");

        let mut save = AchievementSave::default();
        save.unlocked.insert("fish_1".to_owned(), 1_700_000_000);
        save.stats.fish_caught = 1;
        save.stats.foods_given = 7;
        save.save_atomic(&path);

        let loaded = AchievementSave::load(&path);
        assert_eq!(loaded.unlocked_count(), 1);
        assert_eq!(loaded.stats.fish_caught, 1);
        assert_eq!(loaded.stats.foods_given, 7);

        let json = export_catalog_json(&dir, true);
        assert!(json.contains("\"hidden\":true"));
        assert!(json.contains("Primera Captura"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
