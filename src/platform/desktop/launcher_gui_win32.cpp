#include "platform/desktop/launcher_gui.hpp"

#include <windows.h>
#include <windowsx.h>
#include <commdlg.h>
#include <dwmapi.h>
#include <gdiplus.h>
#include <shellapi.h>
#include <bcrypt.h>

#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <mutex>
#include <thread>
#include <filesystem>
#include <memory>
#include <set>
#include <sstream>
#include <string>
#include <unordered_map>
#include <vector>

#include "platform/desktop/platform_desktop.hpp"

namespace dwrd::platform {

namespace fs = std::filesystem;
using namespace dwrd::runtime;

namespace {

constexpr int kWinW = 980;
constexpr int kWinH = 682;

std::wstring utf8_to_wide(const std::string& s) {
    if (s.empty()) return {};
    int needed = MultiByteToWideChar(CP_UTF8, 0, s.c_str(), static_cast<int>(s.size()), nullptr, 0);
    if (needed <= 0) {
        needed = MultiByteToWideChar(CP_ACP, 0, s.c_str(), static_cast<int>(s.size()), nullptr, 0);
        if (needed <= 0) return {};
        std::wstring out(needed, L'\0');
        MultiByteToWideChar(CP_ACP, 0, s.c_str(), static_cast<int>(s.size()), out.data(), needed);
        return out;
    }
    std::wstring out(needed, L'\0');
    MultiByteToWideChar(CP_UTF8, 0, s.c_str(), static_cast<int>(s.size()), out.data(), needed);
    return out;
}

std::string wide_to_utf8(const std::wstring& w) {
    if (w.empty()) return {};
    int needed = WideCharToMultiByte(CP_UTF8, 0, w.c_str(), static_cast<int>(w.size()), nullptr, 0, nullptr, nullptr);
    if (needed <= 0) return {};
    std::string out(needed, '\0');
    WideCharToMultiByte(CP_UTF8, 0, w.c_str(), static_cast<int>(w.size()), out.data(), needed, nullptr, nullptr);
    return out;
}

#include "platform/desktop/launcher_i18n.inc"

// ---------------- Sistema de Logros (sincronizado con zakuro_core::achievements) ----------------
struct AchDef {
    const char* id;
    const char* title_es;
    const char* desc_es;
    const char* title_en;
    const char* desc_en;
    const char* title_ja;
    const char* desc_ja;
    const char* category_es;
    const char* category_en;
    const char* category_ja;
    int points;
    bool hidden;
};

constexpr AchDef kAchievements[] = {
    { "feed_10", "Buen Apetito", "Dale de comer a tu compañero Digimon 10 veces.", "Good Appetite", "Feed your partner Digimon 10 times.", "腹ペコパートナー", "パートナーデジモンに食事を10回与える。", "Crianza", "Raising", "育成", 10, false },
    { "feed_50", "Chef de la Isla File", "Dale de comer a tu compañero Digimon 50 veces.", "File Island Chef", "Feed your partner Digimon 50 times.", "ファイル島の料理長", "パートナーデジモンに食事を50回与える。", "Crianza", "Raising", "育成", 20, false },
    { "gym_10", "Rutina de Gimnasio", "Completa 10 sesiones en el Gimnasio de Entrenamiento.", "Gym Routine", "Complete 10 sessions at the Training Gym.", "トレーニング日課", "トレーニングジムで10回トレーニングを完了する。", "Crianza", "Raising", "育成", 15, false },
    { "gym_50", "Disciplina de Hierro", "Completa 50 sesiones en el Gimnasio de Entrenamiento.", "Iron Discipline", "Complete 50 sessions at the Training Gym.", "鋼の鍛錬", "トレーニングジムで50回トレーニングを完了する。", "Crianza", "Raising", "育成", 30, false },
    { "stat_500", "Poder en Ascenso", "Alcanza 500 o más en ATK, DEF, VEL o INT (o 5,000+ HP) con tu compañero.", "Rising Power", "Reach 500+ in ATK, DEF, SPD, or BRN (or 5,000+ HP) with your partner.", "高まる力", "パートナーの攻撃・防御・素早さ・賢さを500以上（またはHP 5,000以上）にする。", "Crianza", "Raising", "育成", 20, false },
    { "stat_999", "Perfección Digital", "Lleva al máximo (999) una estadística de combate (o 9,999 HP) con tu compañero.", "Digital Perfection", "Max out a combat stat to 999 (or 9,999 HP) with your partner.", "デジタルの極致", "パートナーのいずれかの戦闘ステータスを999（またはHP 9,999）にする。", "Crianza", "Raising", "育成", 40, true },
    { "fish_1", "Primera Captura", "Pesca tu primer pez en la Isla File.", "First Catch", "Catch your first fish on File Island.", "初めての釣果", "ファイル島で初めて魚を釣り上げる。", "Pesca y Actividades", "Fishing & Activities", "釣り・アクティビティ", 10, false },
    { "fish_10", "Pescador Experto", "Pesca 10 peces en las costas y lagos del Mundo Digital.", "Expert Angler", "Catch 10 fish across the Digital World.", "熟練の釣り師", "デジタルワールドで魚を累計10匹釣り上げる。", "Pesca y Actividades", "Fishing & Activities", "釣り・アクティビティ", 20, false },
    { "fish_30", "Leyenda de la Caña", "Pesca 30 peces en total a lo largo de tu aventura.", "Rod Legend", "Catch 30 fish across your adventure.", "伝説の釣り人", "冒険を通じて魚を累計30匹釣り上げる。", "Pesca y Actividades", "Fishing & Activities", "釣り・アクティビティ", 30, false },
    { "colosseum_win", "Gladiador del Coliseo", "Completa un torneo en el Coliseo de la Digitorre.", "Colosseum Gladiator", "Complete a tournament at the Digimon Tower Colosseum.", "コロシアムの闘士", "デジタワーのコロシアム大会を制覇する。", "Pesca y Actividades", "Fishing & Activities", "釣り・アクティビティ", 20, false },
    { "tower_summit", "Cima de la Digitorre", "Alcanza los pisos altos (P50+) o la cima de la Digitorre.", "Digimon Tower Summit", "Reach the upper floors (50F+) or summit of Digimon Tower.", "デジタワー頂上", "デジタワーの上層階（50階以上）または最上階へ到達する。", "Pesca y Actividades", "Fishing & Activities", "釣り・アクティビティ", 35, true },
    { "battle_1", "Bautismo de Fuego", "Completa tu primer combate Digimon.", "Baptism of Fire", "Complete your first Digimon battle.", "初陣", "初めてのデジモンバトルを完了する。", "Combate", "Combat", "バトル", 10, false },
    { "battle_25", "Domador Veterano", "Completa 25 combates en el Mundo Digital.", "Veteran Tamer", "Complete 25 battles in the Digital World.", "歴戦のテイマー", "デジタルワールドでバトルを25回完了する。", "Combate", "Combat", "バトル", 20, false },
    { "battle_100", "Guerrero Imparable", "Completa 100 combates en el Mundo Digital.", "Unstoppable Warrior", "Complete 100 battles in the Digital World.", "不屈の戦士", "デジタルワールドでバトルを100回完了する。", "Combate", "Combat", "バトル", 35, false },
    { "bits_100k", "Fortuna Digital", "Acumula 100,000 Bit o más en tu cartera.", "Digital Fortune", "Hold 100,000 Bit or more in your wallet.", "デジタル長者", "所持金を100,000 Bit以上貯める。", "Combate", "Combat", "バトル", 25, false },
    { "evo_champion", "Primera Digievolución", "Evoluciona a tu compañero a fase Campeón.", "First Digivolution", "Digivolve your partner to Champion stage.", "初めての進化", "パートナーを成熟期へ進化させる。", "Digievolución", "Digivolution", "進化", 15, false },
    { "evo_ultimate", "Poder Definitivo", "Evoluciona a tu compañero a fase Definitivo (Ultimate).", "Ultimate Power", "Digivolve your partner to Ultimate stage.", "完全体への到達", "パートナーを完全体へ進化させる。", "Digievolución", "Digivolution", "進化", 20, false },
    { "evo_mega", "Despertar Mega", "Alcanza por primera vez la fase Mega con cualquier Digimon.", "Mega Awakening", "Reach Mega stage for the first time with any Digimon.", "究極体覚醒", "いずれかのデジモンを初めて究極体へ進化させる。", "Digievolución", "Digivolution", "進化", 30, false },
    { "evo_10_species", "Criador Versátil", "Cría 10 especies distintas de Digimon.", "Versatile Tamer", "Raise 10 different Digimon species.", "多彩なブリーダー", "異なる10種類のデジモンを育成する。", "Digievolución", "Digivolution", "進化", 25, false },
    { "evo_30_species", "Enciclopedia Viva", "Cría 30 especies distintas de Digimon.", "Living Encyclopedia", "Raise 30 different Digimon species.", "生きたデジモン図鑑", "異なる30種類のデジモンを育成する。", "Digievolución", "Digivolution", "進化", 40, false },
    { "mega_wargreymon", "Fuerza de Gaia", "Evoluciona a WarGreymon (o WarGreymon X / BlackWarGreymon / VictoryGreymon).", "Terra Force", "Digivolve into WarGreymon (or WarGreymon X / BlackWarGreymon / VictoryGreymon).", "ガイアフォース", "ウォーグレイモン（またはX抗体／ブラック／ビクトリーグレイモン）へ進化させる。", "Formas Mega", "Mega Forms", "究極体", 30, true },
    { "mega_metalgarurumon", "Cero Absoluto", "Evoluciona a MetalGarurumon (o MetalGarurumon X / BlackMetalGarurumon / ZeedGarurumon).", "Absolute Zero", "Digivolve into MetalGarurumon (or MetalGarurumon X / BlackMetalGarurumon / ZeedGarurumon).", "コキュートスブレス", "メタルガルルモン（またはX抗体／ブラック／ズィードガルルモン）へ進化させる。", "Formas Mega", "Mega Forms", "究極体", 30, true },
    { "mega_omegamon", "Caballero de la Esperanza", "Evoluciona al legendario Omegamon (u Omegamon X).", "Knight of Hope", "Digivolve into the legendary Omegamon (or Omegamon X).", "希望の聖騎士", "伝説のオメガモン（またはオメガモンX抗体）へ進化させる。", "Formas Mega", "Mega Forms", "究極体", 40, true },
    { "mega_dukemon", "Escudo Carmesí", "Evoluciona a Gallantmon / Dukemon (o Gallantmon X / ChaosGallantmon).", "Crimson Shield", "Digivolve into Gallantmon / Dukemon (or Gallantmon X / ChaosGallantmon).", "紅蓮の聖騎士", "デュークモン（またはX抗体／カオスデュークモン）へ進化させる。", "Formas Mega", "Mega Forms", "究極体", 30, true },
    { "mega_demon_lord", "Siete Pecados Digitales", "Evoluciona a uno de los Siete Grandes Señores Demonio (Beelzemon, Lilithmon, Barbamon, Leviamon, Daemon, Belphemon o Lucemon).", "Seven Digital Sins", "Digivolve into one of the Seven Great Demon Lords (Beelzemon, Lilithmon, Barbamon, Leviamon, Daemon, Belphemon, or Lucemon).", "七大魔王", "七大魔王のいずれかへ進化させる。", "Formas Mega", "Mega Forms", "究極体", 35, true },
    { "mega_royal_x", "Caballero Real / Anticuerpo X", "Evoluciona a Alphamon, UlforceVeedramon, Magnamon, Imperialdramon o Examon.", "Royal Knight / X-Antibody", "Digivolve into Alphamon, UlforceVeedramon, Magnamon, Imperialdramon, or Examon.", "ロイヤルナイツ / X抗体", "アルファモン、アルフォースブイドラモン、マグナモン、インペリアルドラモン、エグザモンのいずれかへ進化させる。", "Formas Mega", "Mega Forms", "究極体", 35, true },
    { "explorer_15", "Viajero de la Isla File", "Descubre 15 zonas distintas del Mundo Digital.", "File Island Traveler", "Discover 15 distinct areas of the Digital World.", "ファイル島の旅人", "デジタルワールドの異なる15エリアを発見する。", "Exploración", "Exploration", "探索", 15, false },
    { "explorer_40", "Cartógrafo Digital", "Descubre 40 zonas distintas del Mundo Digital.", "Digital Cartographer", "Discover 40 distinct areas of the Digital World.", "デジタル地図職人", "デジタルワールドの異なる40エリアを発見する。", "Exploración", "Exploration", "探索", 30, false },
    { "story_binary_castle", "Asalto al Castillo Binario", "Alcanza el Castillo Binario en la recta clave de la historia.", "Binary Castle Assault", "Reach Binary Castle during the main story.", "バイナリキャッスル突入", "メインストーリーでバイナリキャッスルへ到達する。", "Historia", "Story", "ストーリー", 25, true },
    { "story_dark_area", "Descenso al Abismo", "Adéntrate en el Área Oscura.", "Descent into the Abyss", "Venture into the Dark Area.", "ダークエリアへの降下", "ダークエリアの深淵へと足を踏み入れる。", "Historia", "Story", "ストーリー", 30, true },
    { "story_infinity_mt", "Desafío del Monte Infinito", "Llega al Monte Infinito y enfréntate a sus pruebas.", "Infinity Mountain Challenge", "Reach Infinity Mountain and face its trials.", "ムゲンマウンテンの試練", "ムゲンマウンテンへ到達し、その試練に挑む。", "Historia", "Story", "ストーリー", 35, true },
    { "story_credits", "Mundo Decodificado", "Completa la historia principal y llega hasta los créditos finales.", "World Decoded", "Complete the main story and reach the ending credits.", "デコードされし世界", "メインストーリーをクリアし、エンディングクレジットへ到達する。", "Historia", "Story", "ストーリー", 50, true },
};

struct AchSaveData {
    std::unordered_map<std::string, uint64_t> unlocked;
    uint32_t zones_visited = 0;
    uint32_t battles_completed = 0;
    uint32_t training_completed = 0;
    uint32_t foods_given = 0;
    uint32_t fish_caught = 0;
    uint32_t species_raised = 0;
    uint32_t max_bits_seen = 0;
    uint64_t playtime_secs = 0;
};

uint64_t parse_json_u64(const std::string& json, const char* key) {
    std::string pat = std::string("\"") + key + "\"";
    size_t pos = json.find(pat);
    if (pos == std::string::npos) return 0;
    pos = json.find(':', pos + pat.size());
    if (pos == std::string::npos) return 0;
    ++pos;
    while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t' || json[pos] == '\r' || json[pos] == '\n')) ++pos;
    uint64_t v = 0;
    while (pos < json.size() && json[pos] >= '0' && json[pos] <= '9') {
        v = v * 10 + static_cast<uint64_t>(json[pos] - '0');
        ++pos;
    }
    return v;
}

AchSaveData load_achievements_save(const fs::path& data_dir) {
    AchSaveData out;
    std::ifstream ifs(data_dir / "achievements.json");
    if (!ifs) return out;
    std::ostringstream ss;
    ss << ifs.rdbuf();
    std::string json = ss.str();

    // Parse "unlocked": { "id": 123456, ... }
    size_t u_pos = json.find("\"unlocked\"");
    if (u_pos != std::string::npos) {
        size_t ob = json.find('{', u_pos);
        size_t cb = (ob != std::string::npos) ? json.find('}', ob) : std::string::npos;
        if (ob != std::string::npos && cb != std::string::npos) {
            std::string block = json.substr(ob + 1, cb - ob - 1);
            size_t p = 0;
            while ((p = block.find('"', p)) != std::string::npos) {
                size_t q = block.find('"', p + 1);
                if (q == std::string::npos) break;
                std::string id = block.substr(p + 1, q - p - 1);
                size_t colon = block.find(':', q + 1);
                if (colon == std::string::npos) break;
                size_t np = colon + 1;
                while (np < block.size() && (block[np] == ' ' || block[np] == '\t' || block[np] == '\r' || block[np] == '\n')) ++np;
                uint64_t ts = 0;
                while (np < block.size() && block[np] >= '0' && block[np] <= '9') {
                    ts = ts * 10 + static_cast<uint64_t>(block[np] - '0');
                    ++np;
                }
                if (!id.empty()) out.unlocked[id] = ts;
                p = np;
            }
        }
    }

    // Count items inside "visited_zones": [ ... ]
    size_t z_pos = json.find("\"visited_zones\"");
    if (z_pos != std::string::npos) {
        size_t lb = json.find('[', z_pos);
        size_t rb = (lb != std::string::npos) ? json.find(']', lb) : std::string::npos;
        if (lb != std::string::npos && rb != std::string::npos) {
            std::string block = json.substr(lb + 1, rb - lb - 1);
            uint32_t quotes = 0;
            for (char c : block) if (c == '"') ++quotes;
            out.zones_visited = quotes / 2;
        }
    }

    out.battles_completed = static_cast<uint32_t>(parse_json_u64(json, "battles_completed"));
    out.training_completed = static_cast<uint32_t>(parse_json_u64(json, "training_completed"));
    out.foods_given = static_cast<uint32_t>(parse_json_u64(json, "foods_given"));
    out.fish_caught = static_cast<uint32_t>(parse_json_u64(json, "fish_caught"));
    out.species_raised = static_cast<uint32_t>(parse_json_u64(json, "species_raised"));
    out.max_bits_seen = static_cast<uint32_t>(parse_json_u64(json, "max_bits_seen"));
    out.playtime_secs = parse_json_u64(json, "playtime_secs");
    return out;
}

// ---------------- ROMs de referencia (dumps verificados del proyecto) ----------------
struct KnownRom {
    const char* label;
    const char* file;
    const char* variant;
    uint64_t size;
    const char* crc32;
    const char* sha1;
    const char* sha256;
};

constexpr KnownRom kKnownRoms[] = {
    { "rom_label_jp",
      "Digimon World Re-Digitize Decode (Japan).3ds", "jp", 1073741824ULL,
      "EBA2CE46",
      "b163bf1551ad19d80240498c09ab8154ac364464",
      "e83fff14a8e343119c72b4ec07f2d516663ad1447ac28caab5ef410c625b4fe4" },
    { "rom_label_en",
      "Digimon World Re-Digitize Decode (Japan) [T-En by Operation Decoded v1.0].3ds", "en", 1073741824ULL,
      "DC915711",
      "ceb8b4844aca1033ae8a600f9631684989949fa0",
      "af0ecf7278870b10a5084437a6180e19fde83d7d7c0fbd190f2f9daba09bc834" },
};

struct FileHashes {
    bool ok = false;
    uint64_t size = 0;
    std::string crc32, sha1, sha256, error;
};

std::string to_hex(const unsigned char* p, size_t n) {
    static const char* d = "0123456789abcdef";
    std::string out(n * 2, '0');
    for (size_t i = 0; i < n; ++i) {
        out[i * 2] = d[p[i] >> 4];
        out[i * 2 + 1] = d[p[i] & 15];
    }
    return out;
}

// SHA-256 + SHA-1 (Windows CNG) + CRC32 in one streaming pass; progress 0..100
FileHashes hash_file(const fs::path& path, std::atomic<int>& progress, const std::atomic<bool>& cancel) {
    FileHashes r;
    std::ifstream in(path, std::ios::binary);
    if (!in) { r.error = tr("e_open"); return r; }
    std::error_code ec;
    const uint64_t total = fs::file_size(path, ec);

    BCRYPT_ALG_HANDLE alg256 = nullptr, alg1 = nullptr;
    BCRYPT_HASH_HANDLE h256 = nullptr, h1 = nullptr;
    if (BCryptOpenAlgorithmProvider(&alg256, BCRYPT_SHA256_ALGORITHM, nullptr, 0) != 0 ||
        BCryptOpenAlgorithmProvider(&alg1, BCRYPT_SHA1_ALGORITHM, nullptr, 0) != 0 ||
        BCryptCreateHash(alg256, &h256, nullptr, 0, nullptr, 0, 0) != 0 ||
        BCryptCreateHash(alg1, &h1, nullptr, 0, nullptr, 0, 0) != 0) {
        r.error = tr("e_cng");
    } else {
        static uint32_t table[256];
        static bool table_ready = false;
        if (!table_ready) {
            for (uint32_t i = 0; i < 256; ++i) {
                uint32_t c = i;
                for (int k = 0; k < 8; ++k) c = (c & 1) ? (0xEDB88320u ^ (c >> 1)) : (c >> 1);
                table[i] = c;
            }
            table_ready = true;
        }
        uint32_t crc = 0xFFFFFFFFu;
        std::vector<unsigned char> buf(4 << 20);
        uint64_t done = 0;
        while (in && !cancel.load()) {
            in.read(reinterpret_cast<char*>(buf.data()), static_cast<std::streamsize>(buf.size()));
            const std::streamsize got = in.gcount();
            if (got <= 0) break;
            BCryptHashData(h256, buf.data(), static_cast<ULONG>(got), 0);
            BCryptHashData(h1, buf.data(), static_cast<ULONG>(got), 0);
            for (std::streamsize i = 0; i < got; ++i) crc = table[(crc ^ buf[static_cast<size_t>(i)]) & 0xFF] ^ (crc >> 8);
            done += static_cast<uint64_t>(got);
            if (total) progress.store(static_cast<int>(done * 100 / total));
        }
        if (cancel.load()) {
            r.error = tr("e_cancel");
        } else {
            unsigned char d256[32] = {}, d1[20] = {};
            BCryptFinishHash(h256, d256, sizeof(d256), 0);
            BCryptFinishHash(h1, d1, sizeof(d1), 0);
            char crc_txt[16];
            std::snprintf(crc_txt, sizeof(crc_txt), "%08X", crc ^ 0xFFFFFFFFu);
            r.ok = true;
            r.size = done;
            r.crc32 = crc_txt;
            r.sha1 = to_hex(d1, sizeof(d1));
            r.sha256 = to_hex(d256, sizeof(d256));
        }
    }
    if (h256) BCryptDestroyHash(h256);
    if (h1) BCryptDestroyHash(h1);
    if (alg256) BCryptCloseAlgorithmProvider(alg256, 0);
    if (alg1) BCryptCloseAlgorithmProvider(alg1, 0);
    return r;
}

constexpr UINT WM_APP_VERIFY_DONE = WM_APP + 7;
constexpr UINT_PTR kVerifyTimer = 77;

struct HitRect {
    std::string id;
    int x = 0;
    int y = 0;
    int w = 0;
    int h = 0;
    bool contains(int px, int py) const {
        return px >= x && px < x + w && py >= y && py < y + h;
    }
};

struct LauncherAssets {
    std::unique_ptr<Gdiplus::Image> agumon;
    std::unique_ptr<Gdiplus::Image> icon_digivice;
    std::unique_ptr<Gdiplus::Image> icon_items;
    std::unique_ptr<Gdiplus::Image> icon_map;
    std::unique_ptr<Gdiplus::Image> icon_battle;
    std::unique_ptr<Gdiplus::Image> cyber_bar;

    static std::unique_ptr<Gdiplus::Image> load_png(const fs::path& p) {
        if (!fs::exists(p)) return nullptr;
        auto img = std::make_unique<Gdiplus::Image>(p.wstring().c_str());
        if (img->GetLastStatus() != Gdiplus::Ok) return nullptr;
        return img;
    }

    void load(const fs::path& root) {
        agumon = load_png(root / "assets" / "icons" / "agumon-icon.png");
        icon_digivice = load_png(root / "assets" / "hud" / "icon_digivice.png");
        icon_items = load_png(root / "assets" / "hud" / "icon_items.png");
        icon_map = load_png(root / "assets" / "hud" / "icon_map.png");
        icon_battle = load_png(root / "assets" / "hud" / "icon_battle.png");
        cyber_bar = load_png(root / "assets" / "hud" / "hud_cyber_bar.png");
    }
};

struct LauncherState {
    HWND hwnd = nullptr;
    os::LaunchOptions* opts = nullptr;
    graphics::HardwareGpuInfo hw{};
    input::InputStatus input_hw{};
    os::LauncherConfig cfg{};
    std::vector<os::RomEntry> roms;
    std::vector<os::ModEntry> mods;
    int selected_rom_idx = -1;
    int selected_mod_idx = -1;
    bool export_portable = true;     // true = Portable (sin launcher), false = Con Launcher
    bool export_include_rom = false; // for "Con Launcher" mode (always true for Portable)
    std::string hover_id;
    std::string status_text;
    bool busy = false;
    LauncherAssets assets;
    std::vector<HitRect> hits;

    // ---- panel Herramientas (Discord, ROMs de referencia, toolchain) ----
    bool tools_open = false;
    // ---- panel Sistema de Logros (data/achievements.json) ----
    bool achievements_open = false;
    int ach_scroll = 0;
    AchSaveData ach_data{};
    std::set<std::string> ach_revealed;

    void reload_achievements() {
        if (opts) {
            ach_data = load_achievements_save(opts->data_dir);
        }
    }
    std::atomic<int> verify_pct{ -1 };   // -1 = idle, 0..100 = hashing
    std::atomic<bool> verify_cancel{ false };
    std::thread verify_thread;
    std::mutex verify_mx;
    std::string verify_result;
    bool verify_match = false;

    void refresh_roms_and_mods() {
        roms = os::scan_available_roms(opts->project_root, cfg.extra_roms);
        selected_rom_idx = -1;
        if (!cfg.selected_rom.empty()) {
            for (size_t i = 0; i < roms.size(); ++i) {
                if (roms[i].path.string() == cfg.selected_rom) {
                    selected_rom_idx = static_cast<int>(i);
                    break;
                }
            }
        }
        if (selected_rom_idx < 0 && !roms.empty()) {
            selected_rom_idx = 0;
            cfg.selected_rom = roms[0].path.string();
        }
        if (selected_rom_idx >= 0) {
            opts->rom_path = roms[selected_rom_idx].path;
            opts->rom_variant = roms[selected_rom_idx].variant;
            opts->recompiled_lib_path = os::select_recompiled_lib_for_rom(opts->project_root, opts->rom_variant);
        }

        mods = os::scan_installed_mods(opts->project_root / "mods", cfg.enabled_mods);
        if (selected_mod_idx >= static_cast<int>(mods.size())) {
            selected_mod_idx = mods.empty() ? -1 : 0;
        }
        if (selected_mod_idx < 0 && !mods.empty()) {
            selected_mod_idx = 0;
        }
        sync_enabled_mods_to_cfg();
    }

    void sync_enabled_mods_to_cfg() {
        cfg.enabled_mods.clear();
        opts->enabled_mods.clear();
        for (const auto& m : mods) {
            if (m.enabled) {
                cfg.enabled_mods.push_back(m.id);
                opts->enabled_mods.push_back(m.id);
            }
        }
        cfg.fullscreen = opts->fullscreen;
    }

    void update_ready_status() {
        int active_mods = static_cast<int>(opts->enabled_mods.size());
        if (selected_rom_idx >= 0) {
            status_text = trf("st_ready", {
                variant_label_for(roms[selected_rom_idx].variant),
                std::to_string(active_mods),
                std::to_string(opts->gfx.internal_resolution_scale),
                opts->gfx.backend == graphics::Backend::Vulkan ? "Vulkan" : "OpenGL",
                opts->gfx.top_shape == "wide16x9" ? "16:9" : opts->gfx.top_shape == "wide21x9" ? "21:9" : "5:3" });
        } else {
            status_text = tr("st_no_rom");
        }
    }

    void save_all_settings(bool show_toast) {
        sync_enabled_mods_to_cfg();
        os::save_launcher_config(opts->data_dir, cfg);
        opts->force_sync_settings = true;
        bool written = false;
        std::string err;
        if (!os::write_optimized_zakuro_settings(*opts, written, err)) {
            status_text = trf("st_save_err", { err });
        } else if (show_toast) {
            status_text = tr("st_saved");
        }
    }
};

// ---------------- GDI+ Digivice Cyber-UI Drawing Helpers ----------------

void fill_beveled_rect(Gdiplus::Graphics& g,
                       int x, int y, int w, int h, int cut,
                       Gdiplus::Color top_col, Gdiplus::Color bot_col,
                       Gdiplus::Color border_col, float border_w = 1.4f) {
    Gdiplus::Point pts[8] = {
        { x + cut, y },
        { x + w - cut, y },
        { x + w, y + cut },
        { x + w, y + h - cut },
        { x + w - cut, y + h },
        { x + cut, y + h },
        { x, y + h - cut },
        { x, y + cut }
    };
    Gdiplus::GraphicsPath path;
    path.AddPolygon(pts, 8);
    Gdiplus::LinearGradientBrush grad(
        Gdiplus::Point(x, y), Gdiplus::Point(x, y + h), top_col, bot_col);
    g.FillPath(&grad, &path);
    Gdiplus::Pen pen(border_col, border_w);
    g.DrawPath(&pen, &path);
}

void draw_text(Gdiplus::Graphics& g, const std::string& text,
               const Gdiplus::Font& font, Gdiplus::Color col,
               int x, int y, int w, int h,
               Gdiplus::StringAlignment h_align = Gdiplus::StringAlignmentNear,
               Gdiplus::StringAlignment v_align = Gdiplus::StringAlignmentCenter,
               bool ellipsis = true) {
    Gdiplus::SolidBrush br(col);
    Gdiplus::StringFormat fmt;
    fmt.SetAlignment(h_align);
    fmt.SetLineAlignment(v_align);
    if (ellipsis) {
        fmt.SetTrimming(Gdiplus::StringTrimmingEllipsisCharacter);
        fmt.SetFormatFlags(Gdiplus::StringFormatFlagsNoWrap);
    }
    Gdiplus::RectF rect(static_cast<Gdiplus::REAL>(x), static_cast<Gdiplus::REAL>(y),
                        static_cast<Gdiplus::REAL>(w), static_cast<Gdiplus::REAL>(h));
    std::wstring wt = utf8_to_wide(text);
    g.DrawString(wt.c_str(), -1, &font, rect, &fmt, &br);
}

void draw_cyber_background(Gdiplus::Graphics& g, int w, int h) {
    // Deep cobalt-navy Digivice background gradient
    Gdiplus::LinearGradientBrush bg(
        Gdiplus::Point(0, 0), Gdiplus::Point(0, h),
        Gdiplus::Color(255, 7, 20, 46),
        Gdiplus::Color(255, 11, 34, 78));
    g.FillRectangle(&bg, 0, 0, w, h);

    // Subtle glowing radial highlight at top-left
    Gdiplus::GraphicsPath glow_path;
    glow_path.AddEllipse(-120, -120, 560, 420);
    Gdiplus::PathGradientBrush pgb(&glow_path);
    pgb.SetCenterColor(Gdiplus::Color(52, 40, 175, 255));
    Gdiplus::Color surround = Gdiplus::Color(0, 7, 20, 46);
    int sc = 1;
    pgb.SetSurroundColors(&surround, &sc);
    g.FillPath(&pgb, &glow_path);

    // Digital circuit grid (authentic Re:Digitize Decode blue bottom screen motif)
    Gdiplus::Pen grid_fine(Gdiplus::Color(24, 64, 175, 255), 1.0f);
    Gdiplus::Pen grid_major(Gdiplus::Color(42, 72, 200, 255), 1.0f);
    for (int x = 0; x < w; x += 24) {
        g.DrawLine((x % 96 == 0) ? &grid_major : &grid_fine, x, 0, x, h);
    }
    for (int y = 0; y < h; y += 24) {
        g.DrawLine((y % 96 == 0) ? &grid_major : &grid_fine, 0, y, w, y);
    }

    // Subtle glowing digital square accents
    Gdiplus::SolidBrush node_br(Gdiplus::Color(45, 78, 224, 255));
    for (int x = 96; x < w; x += 192) {
        for (int y = 96; y < h; y += 192) {
            g.FillRectangle(&node_br, x - 2, y - 2, 5, 5);
        }
    }
}

void draw_card_frame(Gdiplus::Graphics& g,
                     int x, int y, int w, int h,
                     const std::string& title,
                     const std::string& badge,
                     Gdiplus::Image* icon,
                     const Gdiplus::Font& f_title,
                     const Gdiplus::Font& f_small) {
    // Card body
    fill_beveled_rect(
        g, x, y, w, h, 8,
        Gdiplus::Color(225, 10, 28, 62),
        Gdiplus::Color(235, 6, 18, 42),
        Gdiplus::Color(200, 56, 188, 245), 1.5f);

    // Metallic Digivice header strip
    fill_beveled_rect(
        g, x + 2, y + 2, w - 4, 30, 5,
        Gdiplus::Color(240, 20, 68, 132),
        Gdiplus::Color(240, 12, 42, 88),
        Gdiplus::Color(150, 95, 220, 255), 1.0f);

    // Glowing cyan top accent line
    Gdiplus::Pen glow(Gdiplus::Color(220, 90, 232, 255), 1.5f);
    g.DrawLine(&glow, x + 10, y + 2, x + w - 10, y + 2);

    int tx = x + 12;
    if (icon) {
        g.SetInterpolationMode(Gdiplus::InterpolationModeHighQualityBicubic);
        g.DrawImage(icon, x + 10, y + 6, 22, 22);
        tx = x + 38;
    }
    draw_text(g, title, f_title, Gdiplus::Color(255, 232, 248, 255), tx, y + 2, w - 140, 30);
    if (!badge.empty()) {
        draw_text(g, badge, f_small, Gdiplus::Color(255, 120, 228, 255),
                  x + w - 150, y + 2, 138, 30, Gdiplus::StringAlignmentFar);
    }
}

void draw_button(Gdiplus::Graphics& g, LauncherState& st,
                 const std::string& id, const std::string& label,
                 int x, int y, int w, int h,
                 const Gdiplus::Font& font,
                 bool active = false, bool primary = false) {
    st.hits.push_back({ id, x, y, w, h });
    bool hov = (st.hover_id == id);

    Gdiplus::Color top_c, bot_c, brd_c, txt_c;
    if (primary) {
        top_c = hov ? Gdiplus::Color(255, 42, 215, 195) : Gdiplus::Color(255, 22, 178, 168);
        bot_c = hov ? Gdiplus::Color(255, 18, 148, 162) : Gdiplus::Color(255, 12, 112, 135);
        brd_c = Gdiplus::Color(255, 165, 255, 245);
        txt_c = Gdiplus::Color(255, 255, 255, 255);
    } else if (active) {
        top_c = Gdiplus::Color(255, 34, 136, 220);
        bot_c = Gdiplus::Color(255, 18, 86, 162);
        brd_c = Gdiplus::Color(255, 120, 238, 255);
        txt_c = Gdiplus::Color(255, 245, 252, 255);
    } else {
        top_c = hov ? Gdiplus::Color(255, 26, 68, 124) : Gdiplus::Color(255, 16, 44, 88);
        bot_c = hov ? Gdiplus::Color(255, 18, 48, 92) : Gdiplus::Color(255, 10, 28, 60);
        brd_c = hov ? Gdiplus::Color(255, 100, 220, 255) : Gdiplus::Color(180, 56, 140, 200);
        txt_c = hov ? Gdiplus::Color(255, 240, 250, 255) : Gdiplus::Color(255, 185, 218, 242);
    }

    fill_beveled_rect(g, x, y, w, h, primary ? 8 : 5, top_c, bot_c, brd_c, primary ? 2.0f : 1.2f);
    draw_text(g, label, font, txt_c, x + 4, y, w - 8, h, Gdiplus::StringAlignmentCenter);
}

void draw_checkbox(Gdiplus::Graphics& g, LauncherState& st,
                   const std::string& id, const std::string& label,
                   int x, int y, int w, int h,
                   bool checked, const Gdiplus::Font& font) {
    st.hits.push_back({ id, x, y, w, h });
    bool hov = (st.hover_id == id);

    int bx = x + 2;
    int by = y + (h - 16) / 2;
    fill_beveled_rect(
        g, bx, by, 16, 16, 3,
        checked ? Gdiplus::Color(255, 32, 188, 198) : Gdiplus::Color(255, 12, 32, 64),
        checked ? Gdiplus::Color(255, 14, 118, 145) : Gdiplus::Color(255, 8, 20, 44),
        hov || checked ? Gdiplus::Color(255, 125, 242, 255) : Gdiplus::Color(180, 62, 148, 208), 1.2f);

    if (checked) {
        Gdiplus::Pen chk(Gdiplus::Color(255, 255, 255, 255), 2.2f);
        g.DrawLine(&chk, bx + 3, by + 8, bx + 6, by + 12);
        g.DrawLine(&chk, bx + 6, by + 12, bx + 13, by + 4);
    }
    draw_text(g, label, font,
              hov ? Gdiplus::Color(255, 245, 252, 255) : Gdiplus::Color(255, 200, 228, 248),
              bx + 22, y, w - 24, h);
}

std::string presence_language_label(const LauncherState& st) {
    const std::string lang = os::presence_language(*st.opts, st.mods);
    if (lang == "jp") return tr("pres_jp");
    if (lang == "es") return tr("pres_es");
    return tr("pres_en");
}

void render_achievements_panel(Gdiplus::Graphics& g, LauncherState& st, int w, int h,
                               const Gdiplus::Font& f_logo, const Gdiplus::Font& f_card,
                               const Gdiplus::Font& f_body, const Gdiplus::Font& f_bold,
                               const Gdiplus::Font& f_small) {
    st.hits.clear();
    Gdiplus::SolidBrush dim(Gdiplus::Color(192, 2, 8, 20));
    g.FillRectangle(&dim, 0, 0, w, h);

    const int px = 34, py = 24, pw = w - 68, ph = h - 48;
    fill_beveled_rect(g, px, py, pw, ph, 12,
                      Gdiplus::Color(250, 10, 30, 66), Gdiplus::Color(250, 6, 18, 42),
                      Gdiplus::Color(255, 255, 214, 82), 2.0f);

    const bool es = (g_ui_lang == UiLang::ES);
    constexpr int kTotal = static_cast<int>(sizeof(kAchievements) / sizeof(kAchievements[0]));
    int unlocked_cnt = 0;
    int earned_pts = 0;
    int total_pts = 0;
    std::vector<int> order;
    order.reserve(kTotal);
    for (int i = 0; i < kTotal; ++i) {
        total_pts += kAchievements[i].points;
        if (st.ach_data.unlocked.count(kAchievements[i].id)) {
            ++unlocked_cnt;
            earned_pts += kAchievements[i].points;
            order.push_back(i);
        }
    }
    for (int i = 0; i < kTotal; ++i) {
        if (!st.ach_data.unlocked.count(kAchievements[i].id) && !kAchievements[i].hidden) {
            order.push_back(i);
        }
    }
    for (int i = 0; i < kTotal; ++i) {
        if (!st.ach_data.unlocked.count(kAchievements[i].id) && kAchievements[i].hidden) {
            order.push_back(i);
        }
    }

    const int pct = kTotal > 0 ? (unlocked_cnt * 100) / kTotal : 0;
    draw_text(g, tr("ach_title"), f_logo, Gdiplus::Color(255, 255, 226, 106), px + 20, py + 10, 560, 30);
    draw_button(g, st, "ach:close", tr("btn_close"), px + pw - 120, py + 12, 100, 28, f_bold, false, true);

    // Summary & Progress card
    const int sum_y = py + 48;
    const int sum_h = 74;
    fill_beveled_rect(g, px + 16, sum_y, pw - 32, sum_h, 8,
                      Gdiplus::Color(235, 14, 48, 96), Gdiplus::Color(240, 8, 26, 56),
                      Gdiplus::Color(220, 82, 224, 255), 1.4f);

    std::ostringstream hdr;
    hdr << unlocked_cnt << " / " << kTotal << " (" << pct << "%)     |     "
        << earned_pts << " / " << total_pts << " pts";
    draw_text(g, hdr.str(), f_card, Gdiplus::Color(255, 255, 224, 102), px + 30, sum_y + 8, pw - 140, 22);

    // Progress bar
    const int pb_x = px + 30, pb_y = sum_y + 34, pb_w = pw - 60, pb_h = 10;
    Gdiplus::SolidBrush pb_bg(Gdiplus::Color(220, 8, 18, 38));
    g.FillRectangle(&pb_bg, pb_x, pb_y, pb_w, pb_h);
    const int fill_w = (kTotal > 0) ? (pb_w * unlocked_cnt) / kTotal : 0;
    if (fill_w > 0) {
        Gdiplus::LinearGradientBrush pb_fg(
            Gdiplus::Point(pb_x, pb_y), Gdiplus::Point(pb_x + pb_w, pb_y),
            Gdiplus::Color(255, 76, 228, 255), Gdiplus::Color(255, 255, 214, 82));
        g.FillRectangle(&pb_fg, pb_x, pb_y, fill_w, pb_h);
    }
    Gdiplus::Pen pb_pen(Gdiplus::Color(180, 96, 218, 255), 1.0f);
    g.DrawRectangle(&pb_pen, pb_x, pb_y, pb_w, pb_h);

    draw_text(g, trf("ach_stats", {
        std::to_string(st.ach_data.species_raised),
        std::to_string(st.ach_data.foods_given),
        std::to_string(st.ach_data.fish_caught),
        std::to_string(st.ach_data.training_completed),
        std::to_string(st.ach_data.battles_completed),
        std::to_string(st.ach_data.zones_visited)
    }), f_small, Gdiplus::Color(255, 168, 232, 255), px + 30, sum_y + 49, pw - 60, 20);

    // Scrollable 2-column grid (5 rows x 2 cols = 10 visible cards per page)
    constexpr int kCols = 2;
    constexpr int kVisRows = 5;
    const int total_rows = (kTotal + kCols - 1) / kCols;
    const int max_scroll = std::max(0, total_rows - kVisRows);
    st.ach_scroll = std::clamp(st.ach_scroll, 0, max_scroll);

    const int grid_y = sum_y + sum_h + 12;
    const int grid_w = pw - 32;
    const int gap = 10;
    const int card_w = (grid_w - gap) / kCols;
    const int card_h = 84;

    for (int r = 0; r < kVisRows; ++r) {
        const int row_idx = st.ach_scroll + r;
        if (row_idx >= total_rows) break;
        for (int c = 0; c < kCols; ++c) {
            const int list_idx = row_idx * kCols + c;
            if (list_idx >= kTotal) break;
            const AchDef& def = kAchievements[order[list_idx]];
            const bool is_unlocked = st.ach_data.unlocked.count(def.id) > 0;
            const bool is_revealed = st.ach_revealed.count(def.id) > 0;
            const bool masked = (!is_unlocked && def.hidden && !is_revealed);

            const int cx = px + 16 + c * (card_w + gap);
            const int cy = grid_y + r * (card_h + 8);
            const std::string reveal_hit_id = std::string("ach_reveal:") + def.id;
            bool hov_secret = false;
            if (masked) {
                st.hits.push_back({ reveal_hit_id, cx, cy, card_w, card_h });
                hov_secret = (st.hover_id == reveal_hit_id);
            }

            if (is_unlocked) {
                fill_beveled_rect(g, cx, cy, card_w, card_h, 7,
                                  Gdiplus::Color(238, 18, 60, 114), Gdiplus::Color(242, 10, 34, 72),
                                  Gdiplus::Color(245, 255, 214, 82), 1.6f);
            } else if (masked) {
                fill_beveled_rect(g, cx, cy, card_w, card_h, 7,
                                  hov_secret ? Gdiplus::Color(225, 34, 24, 72) : Gdiplus::Color(210, 20, 16, 48),
                                  hov_secret ? Gdiplus::Color(230, 22, 16, 52) : Gdiplus::Color(215, 12, 10, 32),
                                  hov_secret ? Gdiplus::Color(255, 196, 152, 255) : Gdiplus::Color(175, 124, 98, 196),
                                  hov_secret ? 1.6f : 1.2f);
            } else {
                fill_beveled_rect(g, cx, cy, card_w, card_h, 7,
                                  Gdiplus::Color(200, 9, 22, 46), Gdiplus::Color(210, 6, 14, 32),
                                  Gdiplus::Color(135, 52, 116, 166), 1.1f);
            }

            std::string title = masked
                ? std::string(tr("ach_secret_title"))
                : std::string(g_ui_lang == UiLang::ES ? def.title_es : (g_ui_lang == UiLang::JA ? def.title_ja : def.title_en));
            std::string desc = masked
                ? std::string(tr("ach_secret_desc"))
                : std::string(g_ui_lang == UiLang::ES ? def.desc_es : (g_ui_lang == UiLang::JA ? def.desc_ja : def.desc_en));
            const char* cat = (g_ui_lang == UiLang::ES ? def.category_es : (g_ui_lang == UiLang::JA ? def.category_ja : def.category_en));

            draw_text(g, is_unlocked ? "★" : (masked ? "?" : "·"), f_logo,
                      is_unlocked ? Gdiplus::Color(255, 255, 218, 86)
                                  : (masked ? Gdiplus::Color(255, 196, 158, 255) : Gdiplus::Color(255, 92, 128, 162)),
                      cx + 10, cy + 10, 26, 28);
            draw_text(g, title, f_bold,
                      is_unlocked ? Gdiplus::Color(255, 240, 252, 255)
                                  : (masked ? Gdiplus::Color(255, 216, 194, 255) : Gdiplus::Color(255, 148, 178, 208)),
                      cx + 36, cy + 8, card_w - 110, 22);

            std::string pts_lbl = "+" + std::to_string(def.points) + " pts";
            draw_text(g, pts_lbl, f_bold,
                      is_unlocked ? Gdiplus::Color(255, 255, 224, 102)
                                  : (masked ? Gdiplus::Color(255, 182, 158, 238) : Gdiplus::Color(255, 102, 136, 168)),
                      cx + card_w - 74, cy + 8, 64, 22, Gdiplus::StringAlignmentFar);

            draw_text(g, desc, f_small,
                      is_unlocked ? Gdiplus::Color(255, 182, 234, 255)
                                  : (masked ? Gdiplus::Color(255, 166, 154, 212) : Gdiplus::Color(255, 112, 142, 172)),
                      cx + 36, cy + 31, card_w - 48, 32, Gdiplus::StringAlignmentNear, Gdiplus::StringAlignmentNear, false);

            std::string cat_tag;
            if (masked) {
                cat_tag = (g_ui_lang == UiLang::ES)
                    ? "SECRETO  ·  CLIC PARA REVELAR"
                    : (g_ui_lang == UiLang::JA ? "シークレット  ·  クリックで表示" : "SECRET  ·  CLICK TO REVEAL");
            } else {
                cat_tag = std::string(cat);
                if (is_unlocked) {
                    cat_tag += (g_ui_lang == UiLang::ES)
                        ? "  ·  DESBLOQUEADO"
                        : (g_ui_lang == UiLang::JA ? "  ·  解除済み" : "  ·  UNLOCKED");
                } else if (def.hidden && is_revealed) {
                    cat_tag += std::string("  ·  ") + tr("ach_revealed_tag");
                }
            }
            draw_text(g, cat_tag, f_small,
                      is_unlocked ? Gdiplus::Color(255, 118, 248, 198)
                                  : (masked ? Gdiplus::Color(255, 188, 156, 255) : Gdiplus::Color(255, 88, 118, 148)),
                      cx + 36, cy + 63, card_w - 48, 16);
        }
    }

    // Bottom scroll bar controls
    const int bar_y = py + ph - 38;
    std::ostringstream pg;
    pg << (es ? "Mostrando filas " : "Showing rows ") << (st.ach_scroll + 1) << "-"
       << std::min(total_rows, st.ach_scroll + kVisRows) << " / " << total_rows
       << (es ? "   (Rueda del ratón o botones para desplazarse)" : "   (Mouse wheel or buttons to scroll)");
    draw_text(g, pg.str(), f_small, Gdiplus::Color(255, 148, 212, 245), px + 20, bar_y + 4, 520, 22);
    draw_button(g, st, "ach:up", es ? "▲ Subir" : "▲ Up", px + pw - 230, bar_y, 100, 26, f_small, st.ach_scroll > 0, false);
    draw_button(g, st, "ach:down", es ? "▼ Bajar" : "▼ Down", px + pw - 120, bar_y, 100, 26, f_small, st.ach_scroll < max_scroll, false);
    (void)f_body;
}

void render_tools_panel(Gdiplus::Graphics& g, LauncherState& st, int w, int h,
                        const Gdiplus::Font& f_logo, const Gdiplus::Font& f_card,
                        const Gdiplus::Font& f_body, const Gdiplus::Font& f_bold,
                        const Gdiplus::Font& f_small) {
    // The panel is modal: only its own controls are clickable while it is open.
    st.hits.clear();
    Gdiplus::SolidBrush dim(Gdiplus::Color(185, 2, 8, 20));
    g.FillRectangle(&dim, 0, 0, w, h);

    const int px = 34, py = 26, pw = w - 68, ph = h - 52;
    fill_beveled_rect(g, px, py, pw, ph, 12,
                      Gdiplus::Color(250, 10, 30, 66), Gdiplus::Color(250, 6, 18, 42),
                      Gdiplus::Color(255, 90, 230, 255), 2.0f);
    draw_text(g, tr("tools_title"), f_logo, Gdiplus::Color(255, 235, 250, 255), px + 20, py + 10, 400, 30);
    draw_button(g, st, "tools:close", tr("btn_close"), px + pw - 120, py + 12, 100, 28, f_bold, false, true);

    Gdiplus::FontFamily mono_ff(L"Consolas");
    Gdiplus::Font f_mono(&mono_ff, 11.5f, Gdiplus::FontStyleRegular, Gdiplus::UnitPixel);
    const Gdiplus::Color c_txt(255, 200, 228, 248), c_dim(255, 142, 208, 240), c_ok(255, 115, 255, 190),
        c_bad(255, 255, 196, 120);

    // ---------- 1. Discord ----------
    int y = py + 52;
    draw_card_frame(g, px + 16, y, pw - 32, 96, "DISCORD RICH PRESENCE", tr("discord_badge"),
                    st.assets.icon_map.get(), f_card, f_small);
    draw_checkbox(g, st, "tools:discord", tr("chk_discord"),
                  px + 30, y + 38, 470, 24, st.cfg.discord_enabled, f_body);
    draw_text(g, trf("discord_lang", { presence_language_label(st) }),
              f_small, c_dim, px + 30, y + 66, pw - 80, 22);

    // ---------- 2. ROMs de referencia ----------
    y += 108;
    const int rom_h = 252;
    draw_card_frame(g, px + 16, y, pw - 32, rom_h, tr("roms_title"), "SHA-256 / SHA-1 / CRC32",
                    st.assets.icon_digivice.get(), f_card, f_small);
    int ry = y + 38;
    for (const auto& k : kKnownRoms) {
        draw_text(g, tr(k.label), f_bold, c_txt, px + 30, ry, pw - 80, 18);
        draw_text(g, k.file, f_small, c_dim, px + 30, ry + 17, pw - 80, 16);
        std::ostringstream l1;
        l1 << tr("lbl_size") << "  " << k.size << " bytes      CRC32  " << k.crc32 << "      SHA-1  " << k.sha1;
        draw_text(g, l1.str(), f_mono, c_txt, px + 30, ry + 34, pw - 60, 16);
        draw_text(g, std::string("SHA-256 ") + k.sha256, f_mono, c_txt, px + 30, ry + 50, pw - 60, 16);
        ry += 76;
    }
    const int vb_y = y + rom_h - 46;
    const int pct = st.verify_pct.load();
    draw_button(g, st, "tools:verify", pct >= 0 ? trf("btn_verifying", { std::to_string(pct) }) : std::string(tr("btn_verify")),
                px + 30, vb_y, 210, 30, f_bold, pct >= 0, false);
    draw_button(g, st, "tools:copy", tr("btn_copy"), px + 248, vb_y, 120, 30, f_small);
    {
        std::lock_guard<std::mutex> lock(st.verify_mx);
        if (!st.verify_result.empty()) {
            draw_text(g, st.verify_result, f_small, st.verify_match ? c_ok : c_bad,
                      px + 378, vb_y - 6, pw - 420, 42, Gdiplus::StringAlignmentNear, Gdiplus::StringAlignmentCenter, false);
        } else {
            draw_text(g, tr("verify_hint"),
                      f_small, c_dim, px + 378, vb_y - 6, pw - 420, 42, Gdiplus::StringAlignmentNear,
                      Gdiplus::StringAlignmentCenter, false);
        }
    }

    // ---------- 3. Toolchain ----------
    y += rom_h + 12;
    const int tc_h = py + ph - y - 16;
    draw_card_frame(g, px + 16, y, pw - 32, tc_h, tr("tc_title"), "Windows 10/11 (winget)",
                    st.assets.icon_battle.get(), f_card, f_small);
    draw_text(g, tr("tc_text"),
              f_small, c_txt, px + 30, y + 36, pw - 70, 40, Gdiplus::StringAlignmentNear, Gdiplus::StringAlignmentNear, false);
    draw_button(g, st, "tools:install_deps", tr("btn_install_deps"), px + 30, y + tc_h - 42, 270, 32, f_bold, false, true);
    draw_button(g, st, "tools:build_guide", tr("btn_guide"), px + 310, y + tc_h - 42, 210, 32, f_small);
}

void render_launcher(LauncherState& st, HDC hdc, int w, int h) {
    st.hits.clear();

    // Double-buffered bitmap for flicker-free Digivice UI
    HDC mem_dc = CreateCompatibleDC(hdc);
    HBITMAP bmp = CreateCompatibleBitmap(hdc, w, h);
    HGDIOBJ old_bmp = SelectObject(mem_dc, bmp);

    {
        Gdiplus::Graphics g(mem_dc);
        g.SetSmoothingMode(Gdiplus::SmoothingModeAntiAlias);
        g.SetTextRenderingHint(Gdiplus::TextRenderingHintClearTypeGridFit);

        Gdiplus::FontFamily ff(ui_font_family());
        Gdiplus::Font f_logo(&ff, 21.0f, Gdiplus::FontStyleBold, Gdiplus::UnitPixel);
        Gdiplus::Font f_sub(&ff, 12.0f, Gdiplus::FontStyleRegular, Gdiplus::UnitPixel);
        Gdiplus::Font f_card(&ff, 13.5f, Gdiplus::FontStyleBold, Gdiplus::UnitPixel);
        Gdiplus::Font f_body(&ff, 12.5f, Gdiplus::FontStyleRegular, Gdiplus::UnitPixel);
        Gdiplus::Font f_bold(&ff, 12.5f, Gdiplus::FontStyleBold, Gdiplus::UnitPixel);
        Gdiplus::Font f_small(&ff, 11.0f, Gdiplus::FontStyleRegular, Gdiplus::UnitPixel);
        Gdiplus::Font f_play(&ff, 16.0f, Gdiplus::FontStyleBold, Gdiplus::UnitPixel);

        draw_cyber_background(g, w, h);

        // ================= TOP DIGIVICE HEADER BAR =================
        fill_beveled_rect(
            g, 14, 12, w - 28, 72, 10,
            Gdiplus::Color(240, 14, 48, 98),
            Gdiplus::Color(245, 8, 24, 56),
            Gdiplus::Color(235, 76, 214, 255), 1.8f);

        // Crisp vector Digivice top/bottom glow accent lines (no stretched bitmap artifact)
        {
            Gdiplus::Pen glow_top(Gdiplus::Color(230, 120, 242, 255), 2.0f);
            g.DrawLine(&glow_top, 30, 13, w - 30, 13);
            Gdiplus::Pen glow_inner(Gdiplus::Color(70, 90, 224, 255), 1.0f);
            g.DrawLine(&glow_inner, 26, 81, w - 26, 81);
        }

        // Agumon pixel-art emblem frame
        fill_beveled_rect(
            g, 28, 20, 56, 56, 8,
            Gdiplus::Color(255, 12, 34, 72),
            Gdiplus::Color(255, 6, 18, 40),
            Gdiplus::Color(255, 96, 232, 255), 1.6f);
        if (st.assets.agumon) {
            g.SetInterpolationMode(Gdiplus::InterpolationModeNearestNeighbor);
            g.SetPixelOffsetMode(Gdiplus::PixelOffsetModeHalf);
            g.DrawImage(st.assets.agumon.get(), 32, 24, 48, 48);
            g.SetPixelOffsetMode(Gdiplus::PixelOffsetModeDefault);
        }

        draw_text(g, "PROJECT RE:CODE", f_logo, Gdiplus::Color(255, 235, 250, 255), 98, 22, 260, 28);
        draw_text(g, tr("subtitle"),
                  f_sub, Gdiplus::Color(255, 125, 215, 252), 98, 50, 385, 20);

        // Quick Language Switcher pills (ES | EN | JP)
        draw_button(g, st, "lang:es", "ES", w - 472, 34, 34, 26, f_small, g_ui_lang == UiLang::ES);
        draw_button(g, st, "lang:en", "EN", w - 434, 34, 34, 26, f_small, g_ui_lang == UiLang::EN);
        draw_button(g, st, "lang:ja", "JP", w - 396, 34, 46, 26, f_small, g_ui_lang == UiLang::JA);

        // Hardware Status Pill on top-right
        fill_beveled_rect(
            g, w - 340, 24, 310, 48, 6,
            Gdiplus::Color(220, 9, 26, 56),
            Gdiplus::Color(220, 6, 16, 38),
            Gdiplus::Color(170, 62, 186, 240), 1.1f);
        std::ostringstream hw1, hw2;
        hw1 << "Vulkan " << (st.hw.vulkan_available ? (std::to_string(st.hw.vulkan_major) + "." + std::to_string(st.hw.vulkan_minor)) : "Off")
            << "  |  RAM: " << st.hw.total_ram_mb << " MB  |  " << tr("hw_pads") << ": " << st.input_hw.connected_gamepads;
        hw2 << "AOT DLL: " << (fs::exists(st.opts->recompiled_lib_path) ? tr("hw_native") : tr("hw_interp"))
            << "  |  Runtime: " << (fs::exists(st.opts->runtime_exe_path) ? "OK" : tr("hw_missing"));
        draw_text(g, hw1.str(), f_small, Gdiplus::Color(255, 160, 235, 255), w - 332, 27, 294, 19, Gdiplus::StringAlignmentCenter);
        draw_text(g, hw2.str(), f_small, Gdiplus::Color(255, 120, 242, 198), w - 332, 47, 294, 19, Gdiplus::StringAlignmentCenter);

        // ================= TWO-COLUMN BODY =================
        const int col_l = 16;
        const int col_w = 466;
        const int col_r = col_l + col_w + 16;
        const int top_y = 98;

        // ---------- CARD 1 (Left-Top): ROM / VERSION DEL JUEGO ----------
        const int c1_h = 205;
        draw_card_frame(g, col_l, top_y, col_w, c1_h,
                        tr("rom_title"), tr("rom_badge"),
                        st.assets.icon_digivice.get(), f_card, f_small);

        int ry = top_y + 40;
        const int max_roms = 3;
        if (st.roms.empty()) {
            draw_text(g, tr("rom_none"),
                      f_body, Gdiplus::Color(255, 255, 188, 120), col_l + 16, ry + 18, col_w - 32, 60,
                      Gdiplus::StringAlignmentCenter, Gdiplus::StringAlignmentCenter, false);
        } else {
            for (int i = 0; i < static_cast<int>(st.roms.size()) && i < max_roms; ++i) {
                const auto& r = st.roms[i];
                std::string rid = "rom:" + std::to_string(i);
                int row_y = ry + i * 38;
                st.hits.push_back({ rid, col_l + 12, row_y, col_w - 24, 34 });
                bool sel = (i == st.selected_rom_idx);
                bool hov = (st.hover_id == rid);

                fill_beveled_rect(
                    g, col_l + 12, row_y, col_w - 24, 34, 5,
                    sel ? Gdiplus::Color(235, 24, 96, 168) : (hov ? Gdiplus::Color(210, 18, 54, 102) : Gdiplus::Color(180, 10, 30, 62)),
                    sel ? Gdiplus::Color(235, 14, 62, 124) : Gdiplus::Color(180, 7, 20, 44),
                    sel ? Gdiplus::Color(255, 115, 240, 255) : Gdiplus::Color(140, 48, 125, 185),
                    sel ? 1.6f : 1.0f);

                // Variant pill ([JP] amber vs [EN] cyan)
                bool is_jp = (r.variant == "jp");
                fill_beveled_rect(
                    g, col_l + 20, row_y + 6, 44, 22, 4,
                    is_jp ? Gdiplus::Color(255, 198, 92, 34) : Gdiplus::Color(255, 22, 148, 168),
                    is_jp ? Gdiplus::Color(255, 142, 52, 18) : Gdiplus::Color(255, 12, 92, 118),
                    is_jp ? Gdiplus::Color(255, 255, 188, 112) : Gdiplus::Color(255, 120, 245, 255), 1.0f);
                draw_text(g, is_jp ? "JP" : (r.variant == "en" ? "EN" : "3DS"),
                          f_small, Gdiplus::Color(255, 255, 255, 255),
                          col_l + 20, row_y + 6, 44, 22, Gdiplus::StringAlignmentCenter);

                draw_text(g, r.display_name, sel ? f_bold : f_body,
                          Gdiplus::Color(255, 238, 248, 255),
                          col_l + 72, row_y + 2, col_w - 175, 18);
                draw_text(g, variant_label_for(r.variant) + "  -  TID " + r.program_id,
                          f_small, Gdiplus::Color(255, 138, 212, 245),
                          col_l + 72, row_y + 18, col_w - 175, 14);
                if (sel) {
                    draw_text(g, tr("rom_active"), f_small, Gdiplus::Color(255, 115, 255, 210),
                              col_l + col_w - 92, row_y, 70, 34, Gdiplus::StringAlignmentFar);
                }
            }
        }

        draw_button(g, st, "btn:add_rom", tr("btn_add_rom"), col_l + 12, top_y + c1_h - 38, 226, 28, f_small);
        draw_button(g, st, "btn:rescan", tr("btn_rescan"), col_l + 246, top_y + c1_h - 38, 104, 28, f_small);
        draw_button(g, st, "btn:open_roms", tr("btn_open_roms"), col_l + 358, top_y + c1_h - 38, 96, 28, f_small);

        // ---------- CARD 2 (Left-Bottom): GESTOR DE MODS (.recode) ----------
        const int c2_y = top_y + c1_h + 14;
        const int c2_h = 248;
        draw_card_frame(g, col_l, c2_y, col_w, c2_h,
                        tr("mods_title"), tr("mods_badge"),
                        st.assets.icon_items.get(), f_card, f_small);

        int my = c2_y + 40;
        const int max_mods = 4;
        if (st.mods.empty()) {
            draw_text(g, tr("mods_none"),
                      f_body, Gdiplus::Color(255, 175, 212, 240), col_l + 16, my + 24, col_w - 32, 60,
                      Gdiplus::StringAlignmentCenter, Gdiplus::StringAlignmentCenter, false);
        } else {
            for (int i = 0; i < static_cast<int>(st.mods.size()) && i < max_mods; ++i) {
                const auto& m = st.mods[i];
                std::string mid = "mod_toggle:" + std::to_string(i);
                int row_y = my + i * 36;
                st.hits.push_back({ mid, col_l + 12, row_y, col_w - 24, 32 });
                bool hov = (st.hover_id == mid);

                fill_beveled_rect(
                    g, col_l + 12, row_y, col_w - 24, 32, 5,
                    m.enabled ? Gdiplus::Color(225, 16, 82, 118) : (hov ? Gdiplus::Color(210, 18, 52, 98) : Gdiplus::Color(175, 10, 28, 58)),
                    m.enabled ? Gdiplus::Color(225, 10, 54, 86) : Gdiplus::Color(175, 7, 18, 42),
                    m.enabled ? Gdiplus::Color(255, 92, 245, 218) : Gdiplus::Color(135, 48, 122, 182),
                    m.enabled ? 1.5f : 1.0f);

                // ON / OFF pill
                fill_beveled_rect(
                    g, col_l + 18, row_y + 6, 44, 20, 4,
                    m.enabled ? Gdiplus::Color(255, 28, 198, 165) : Gdiplus::Color(255, 40, 58, 86),
                    m.enabled ? Gdiplus::Color(255, 14, 126, 112) : Gdiplus::Color(255, 24, 36, 58),
                    m.enabled ? Gdiplus::Color(255, 165, 255, 238) : Gdiplus::Color(150, 95, 125, 165), 1.0f);
                draw_text(g, m.enabled ? "ON" : "OFF", f_small, Gdiplus::Color(255, 255, 255, 255),
                          col_l + 18, row_y + 6, 44, 20, Gdiplus::StringAlignmentCenter);

                std::string tag = (m.type == "translation") ? ("[" + std::string(tr("tag_trans")) + " " + m.language + "] ") : "";
                draw_text(g, tag + m.name, m.enabled ? f_bold : f_body,
                          Gdiplus::Color(255, 238, 248, 255),
                          col_l + 70, row_y + 1, col_w - 155, 17);
                draw_text(g, "v" + m.version + "  -  " + m.author,
                          f_small, Gdiplus::Color(255, 142, 208, 240),
                          col_l + 70, row_y + 17, col_w - 155, 13);

                std::string compat_str;
                for (size_t c = 0; c < m.compatible_roms.size(); ++c) {
                    if (c > 0) compat_str += "/";
                    for (char ch : m.compatible_roms[c]) compat_str.push_back(static_cast<char>(std::toupper(static_cast<unsigned char>(ch))));
                }
                draw_text(g, compat_str, f_small, Gdiplus::Color(255, 125, 232, 255),
                          col_l + col_w - 78, row_y, 58, 32, Gdiplus::StringAlignmentFar);
            }

            // Show description of hovered/selected mod
            int desc_idx = st.selected_mod_idx;
            if (desc_idx >= 0 && desc_idx < static_cast<int>(st.mods.size())) {
                draw_text(g, st.mods[desc_idx].description, f_small,
                          Gdiplus::Color(255, 165, 212, 240),
                          col_l + 14, c2_y + c2_h - 62, col_w - 28, 20);
            }
        }

        draw_button(g, st, "btn:install_mod", tr("btn_install_mod"), col_l + 12, c2_y + c2_h - 36, 226, 28, f_small);
        draw_button(g, st, "btn:open_mods", tr("btn_open_mods"), col_l + 246, c2_y + c2_h - 36, 208, 28, f_small);

        // ---------- CARD 3 (Right-Top): GRAFICOS 3D Y HUD (1 PANTALLA) ----------
        const int c3_h = 285;
        draw_card_frame(g, col_r, top_y, col_w, c3_h,
                        tr("gfx_title"), tr("gfx_badge"),
                        st.assets.icon_map.get(), f_card, f_small);

        int gy = top_y + 42;
        // Resolution row
        draw_text(g, tr("lbl_res"), f_bold, Gdiplus::Color(255, 195, 230, 255), col_r + 14, gy, 130, 28);
        for (int s = 1; s <= 4; ++s) {
            std::string lbl = std::to_string(s) + "x";
            if (s == 1) lbl += " (240p)";
            else if (s == 2) lbl += " (480p)";
            else if (s == 3) lbl += " (720p)";
            else lbl += " (960p)";
            draw_button(g, st, "res:" + std::to_string(s), lbl,
                        col_r + 146 + (s - 1) * 77, gy, 73, 28, f_small,
                        st.opts->gfx.internal_resolution_scale == static_cast<uint32_t>(s));
        }

        // Aspect Ratio row
        gy += 40;
        draw_text(g, tr("lbl_aspect"), f_bold, Gdiplus::Color(255, 195, 230, 255), col_r + 14, gy, 130, 28);
        draw_button(g, st, "aspect:wide16x9", tr("aspect_169"), col_r + 146, gy, 99, 28, f_small, st.opts->gfx.top_shape == "wide16x9");
        draw_button(g, st, "aspect:console", tr("aspect_53"), col_r + 250, gy, 99, 28, f_small, st.opts->gfx.top_shape == "console");
        draw_button(g, st, "aspect:wide21x9", tr("aspect_219"), col_r + 354, gy, 99, 28, f_small, st.opts->gfx.top_shape == "wide21x9");

        // HUD Mode row
        gy += 40;
        draw_text(g, tr("lbl_mode"), f_bold, Gdiplus::Color(255, 195, 230, 255), col_r + 14, gy, 130, 28);
        bool is_custom = (st.opts->gfx.layout == graphics::ScreenLayoutMode::MergedHud && st.opts->gfx.hud_crop == "custom_pc");
        bool is_smart = (st.opts->gfx.layout == graphics::ScreenLayoutMode::MergedHud && st.opts->gfx.hud_crop == "smart_full");
        bool is_classic = (st.opts->gfx.layout == graphics::ScreenLayoutMode::SideBySide || st.opts->gfx.layout == graphics::ScreenLayoutMode::Stacked);
        draw_button(g, st, "hud:custom", tr("hud_custom"), col_r + 146, gy, 102, 28, f_small, is_custom);
        draw_button(g, st, "hud:smart", tr("hud_smart"), col_r + 252, gy, 98, 28, f_small, is_smart);
        draw_button(g, st, "hud:classic", tr("hud_classic"), col_r + 354, gy, 99, 28, f_small, is_classic);

        // Backend row
        gy += 40;
        draw_text(g, tr("lbl_engine"), f_bold, Gdiplus::Color(255, 195, 230, 255), col_r + 14, gy, 130, 28);
        draw_button(g, st, "api:vulkan", tr("api_vulkan"), col_r + 146, gy, 186, 28, f_small,
                    st.opts->gfx.backend == graphics::Backend::Vulkan);
        draw_button(g, st, "api:opengl", "OpenGL", col_r + 338, gy, 115, 28, f_small,
                    st.opts->gfx.backend == graphics::Backend::OpenGL);

        // Toggles grid
        gy += 42;
        draw_checkbox(g, st, "chk:fullscreen", tr("chk_full"), col_r + 14, gy, 215, 26, st.opts->fullscreen, f_body);
        draw_checkbox(g, st, "chk:fps", tr("chk_fps"), col_r + 240, gy, 210, 26, st.opts->gfx.show_fps, f_body);
        gy += 30;
        draw_checkbox(g, st, "chk:minimap", tr("chk_minimap"), col_r + 14, gy, 215, 26, st.opts->gfx.hud_minimap, f_body);
        draw_checkbox(g, st, "chk:pcbar", tr("chk_pcbar"), col_r + 240, gy, 215, 26, st.opts->gfx.hud_pc_bar, f_body);

        // ---------- CARD 4 (Right-Bottom): COMPILAR (AOT) Y EXPORTAR BUILD ----------
        const int c4_y = top_y + c3_h + 14;
        const int c4_h = 168;
        draw_card_frame(g, col_r, c4_y, col_w, c4_h,
                        tr("build_title"), tr("build_badge"),
                        st.assets.icon_battle.get(), f_card, f_small);

        int by = c4_y + 40;
        draw_text(g, tr("lbl_build"), f_bold, Gdiplus::Color(255, 195, 230, 255), col_r + 14, by, 106, 28);
        draw_button(g, st, "exp:portable", tr("exp_portable"), col_r + 122, by, 164, 28, f_small, st.export_portable);
        draw_button(g, st, "exp:launcher", tr("exp_launcher"), col_r + 292, by, 160, 28, f_small, !st.export_portable);

        by += 36;
        if (st.export_portable) {
            draw_text(g, tr("portable_hint"),
                      f_small, Gdiplus::Color(255, 142, 232, 218), col_r + 14, by, col_w - 28, 26);
        } else {
            draw_checkbox(g, st, "chk:exp_rom", tr("chk_exp_rom"),
                          col_r + 14, by, col_w - 28, 26, st.export_include_rom, f_small);
        }

        by += 38;
        draw_button(g, st, "btn:compile_aot", tr("btn_compile"), col_r + 14, by, 152, 34, f_bold, false, false);
        draw_button(g, st, "btn:export_build",
                    st.export_portable ? tr("btn_export_portable") : tr("btn_export_launcher"),
                    col_r + 174, by, 168, 34, f_bold, true, false);
        draw_button(g, st, "btn:open_dist", tr("btn_open_dist"), col_r + 350, by, 102, 34, f_small, false, false);

        // ================= CONCISE PC SHORTCUTS STRIP =================
        const int tip_y = h - 108;
        fill_beveled_rect(
            g, 14, tip_y, w - 28, 24, 5,
            Gdiplus::Color(200, 9, 28, 60),
            Gdiplus::Color(210, 6, 18, 42),
            Gdiplus::Color(130, 56, 162, 224), 1.0f);
        draw_text(g,
                  tr("shortcuts"),
                  f_small, Gdiplus::Color(255, 158, 224, 255), 24, tip_y, w - 48, 24, Gdiplus::StringAlignmentCenter);

        // ================= BOTTOM ACTION DOCK =================
        const int foot_y = h - 76;
        fill_beveled_rect(
            g, 14, foot_y, w - 28, 62, 8,
            Gdiplus::Color(240, 12, 38, 78),
            Gdiplus::Color(245, 7, 22, 48),
            Gdiplus::Color(215, 68, 204, 255), 1.6f);

        draw_text(g, st.status_text, f_body, Gdiplus::Color(255, 175, 232, 255),
                  28, foot_y + 10, w - 716, 42, Gdiplus::StringAlignmentNear, Gdiplus::StringAlignmentCenter, false);

        draw_button(g, st, "btn:save_editor", tr("btn_save_editor"), w - 674, foot_y + 13, 114, 36, f_bold, false, false);
        draw_button(g, st, "btn:achievements", tr("btn_achievements"), w - 554, foot_y + 13, 98, 36, f_bold, st.achievements_open, false);
        draw_button(g, st, "btn:tools", tr("btn_tools"), w - 450, foot_y + 13, 116, 36, f_bold, st.tools_open, false);
        draw_button(g, st, "btn:save", tr("btn_save"), w - 328, foot_y + 13, 126, 36, f_bold, false, false);
        draw_button(g, st, "btn:play", st.busy ? tr("btn_loading") : tr("btn_play"), w - 196, foot_y + 10, 168, 42, f_play, false, true);

        if (st.achievements_open) {
            render_achievements_panel(g, st, w, h, f_logo, f_card, f_body, f_bold, f_small);
        } else if (st.tools_open) {
            render_tools_panel(g, st, w, h, f_logo, f_card, f_body, f_bold, f_small);
        }
    }

    BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(bmp);
    DeleteDC(mem_dc);
}

std::string open_file_dialog(HWND owner, const wchar_t* filter, const wchar_t* title) {
    wchar_t buf[MAX_PATH * 2] = {};
    OPENFILENAMEW ofn{};
    ofn.lStructSize = sizeof(ofn);
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter;
    ofn.lpstrFile = buf;
    ofn.nMaxFile = static_cast<DWORD>(sizeof(buf) / sizeof(buf[0]));
    ofn.lpstrTitle = title;
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if (GetOpenFileNameW(&ofn)) {
        return wide_to_utf8(buf);
    }
    return {};
}

void show_tools_panel(LauncherState& st, bool show) {
    st.tools_open = show;
    if (!show) os::save_launcher_config(st.opts->data_dir, st.cfg);
}

std::string known_roms_text() {
    std::ostringstream ss;
    ss << tr("clip_title") << "\r\n\r\n";
    for (const auto& k : kKnownRoms) {
        ss << tr(k.label) << "\r\n  " << tr("clip_file") << ": " << k.file << "\r\n  " << tr("lbl_size") << ": " << k.size << " bytes\r\n  CRC32:   " << k.crc32
           << "\r\n  SHA-1:   " << k.sha1 << "\r\n  SHA-256: " << k.sha256 << "\r\n\r\n";
    }
    return ss.str();
}

void copy_to_clipboard(HWND hwnd, const std::string& text) {
    const std::wstring w = utf8_to_wide(text);
    if (!OpenClipboard(hwnd)) return;
    EmptyClipboard();
    HGLOBAL mem = GlobalAlloc(GMEM_MOVEABLE, (w.size() + 1) * sizeof(wchar_t));
    if (mem) {
        void* dst = GlobalLock(mem);
        std::memcpy(dst, w.c_str(), (w.size() + 1) * sizeof(wchar_t));
        GlobalUnlock(mem);
        SetClipboardData(CF_UNICODETEXT, mem);
    }
    CloseClipboard();
}

void start_rom_verification(LauncherState& st) {
    if (st.verify_pct.load() >= 0) return;
    if (st.opts->rom_path.empty() || !fs::exists(st.opts->rom_path)) {
        std::lock_guard<std::mutex> lock(st.verify_mx);
        st.verify_result = tr("v_need_rom");
        st.verify_match = false;
        return;
    }
    if (st.verify_thread.joinable()) st.verify_thread.join();
    {
        std::lock_guard<std::mutex> lock(st.verify_mx);
        st.verify_result.clear();
    }
    st.verify_pct.store(0);
    st.verify_cancel.store(false);
    SetTimer(st.hwnd, kVerifyTimer, 250, nullptr);
    const fs::path rom = st.opts->rom_path;
    LauncherState* sp = &st;
    st.verify_thread = std::thread([sp, rom]() {
        FileHashes hsh = hash_file(rom, sp->verify_pct, sp->verify_cancel);
        std::string msg;
        bool match = false;
        if (!hsh.ok) {
            msg = trf("v_error", { hsh.error });
        } else {
            for (const auto& k : kKnownRoms) {
                if (hsh.sha256 == k.sha256) {
                    msg = trf("v_ok", { tr(k.label) });
                    match = true;
                    break;
                }
            }
            if (!match) {
                msg = trf("v_nomatch", { hsh.sha256.substr(0, 16), hsh.crc32 });
            }
        }
        {
            std::lock_guard<std::mutex> lock(sp->verify_mx);
            sp->verify_result = msg;
            sp->verify_match = match;
        }
        sp->verify_pct.store(-1);
        PostMessageW(sp->hwnd, WM_APP_VERIFY_DONE, 0, 0);
    });
}

void handle_click(LauncherState& st, const std::string& id) {
    if (st.busy) return;

    if (id == "btn:save_editor") {
        if (!fs::exists(st.opts->runtime_exe_path)) {
            st.status_text = tr("st_no_runtime");
        } else {
            std::wstring exe = st.opts->runtime_exe_path.wstring();
            std::wstring params = L"--save-editor --data \"" + st.opts->data_dir.wstring() + L"\"";
            std::wstring cwd = st.opts->project_root.wstring();
            ShellExecuteW(st.hwnd, L"open", exe.c_str(), params.c_str(), cwd.c_str(), SW_SHOWNORMAL);
            st.status_text = tr("st_save_editor_open");
        }
    } else if (id == "btn:achievements") {
        st.tools_open = false;
        st.achievements_open = !st.achievements_open;
        if (st.achievements_open) {
            st.reload_achievements();
            st.ach_scroll = 0;
        }
    } else if (id == "ach:close") {
        st.achievements_open = false;
    } else if (id == "ach:up") {
        if (st.ach_scroll > 0) --st.ach_scroll;
    } else if (id == "ach:down") {
        ++st.ach_scroll;
    } else if (id.rfind("ach_reveal:", 0) == 0) {
        std::string ach_id = id.substr(11);
        int ans = MessageBoxW(
            st.hwnd,
            utf8_to_wide(tr("ach_reveal_prompt")).c_str(),
            utf8_to_wide(tr("ach_reveal_title")).c_str(),
            MB_YESNO | MB_ICONQUESTION);
        if (ans == IDYES) {
            st.ach_revealed.insert(ach_id);
        }
    } else if (id == "btn:tools") {
        st.achievements_open = false;
        show_tools_panel(st, !st.tools_open);
    } else if (id == "tools:close") {
        show_tools_panel(st, false);
        st.status_text = tr("st_tools_saved");
    } else if (id == "tools:discord") {
        st.cfg.discord_enabled = !st.cfg.discord_enabled;
    } else if (id == "tools:verify") {
        start_rom_verification(st);
    } else if (id == "tools:copy") {
        copy_to_clipboard(st.hwnd, known_roms_text());
        std::lock_guard<std::mutex> lock(st.verify_mx);
        st.verify_result = tr("v_copied");
        st.verify_match = true;
    } else if (id == "tools:build_guide") {
        fs::path guide = st.opts->project_root / "docs" / "build-guide.md";
        ShellExecuteW(st.hwnd, L"open", guide.wstring().c_str(), nullptr, nullptr, SW_SHOWNORMAL);
    } else if (id == "tools:install_deps") {
        fs::path script = st.opts->project_root / "tools" / "build-helpers" / "setup_build_env.ps1";
        if (!fs::exists(script)) {
            std::lock_guard<std::mutex> lock(st.verify_mx);
            st.verify_result = tr("v_no_script");
            st.verify_match = false;
        } else {
            st.busy = true;
            InvalidateRect(st.hwnd, nullptr, FALSE);
            UpdateWindow(st.hwnd);
            std::vector<std::string> args = { "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script.string() };
            int rc = spawn_in_new_console("powershell", args, st.opts->project_root);
            st.busy = false;
            show_tools_panel(st, false);
            st.status_text = (rc == 0)
                ? std::string(tr("st_deps_ok"))
                : trf("st_deps_fail", { std::to_string(rc) });
        }
    } else if (id == "lang:es" || id == "lang:en" || id == "lang:ja") {
        const std::string code = id.substr(5);
        st.cfg.ui_language = code;
        st.opts->ui_language = code;
        g_ui_lang = detect_ui_language(code);
        os::save_launcher_config(st.opts->data_dir, st.cfg);
        st.opts->force_sync_settings = true;
        bool written = false;
        std::string err;
        os::write_optimized_zakuro_settings(*st.opts, written, err);
        st.update_ready_status();
    } else if (id.rfind("rom:", 0) == 0) {
        int idx = std::stoi(id.substr(4));
        if (idx >= 0 && idx < static_cast<int>(st.roms.size())) {
            st.selected_rom_idx = idx;
            st.cfg.selected_rom = st.roms[idx].path.string();
            st.opts->rom_path = st.roms[idx].path;
            st.opts->rom_variant = st.roms[idx].variant;
            st.opts->recompiled_lib_path = os::select_recompiled_lib_for_rom(st.opts->project_root, st.opts->rom_variant);
            st.update_ready_status();
        }
    } else if (id.rfind("mod_toggle:", 0) == 0) {
        int idx = std::stoi(id.substr(11));
        if (idx >= 0 && idx < static_cast<int>(st.mods.size())) {
            st.selected_mod_idx = idx;
            st.mods[idx].enabled = !st.mods[idx].enabled;
            st.sync_enabled_mods_to_cfg();
            st.update_ready_status();
        }
    } else if (id == "btn:add_rom") {
        const std::wstring filter = dialog_filter("flt_rom", L"*.3ds;*.cxi;*.cci");
        const std::wstring title = utf8_to_wide(tr("dlg_rom_title"));
        std::string chosen = open_file_dialog(st.hwnd, filter.c_str(), title.c_str());
        if (!chosen.empty()) {
            st.cfg.extra_roms.push_back(chosen);
            st.cfg.selected_rom = chosen;
            st.refresh_roms_and_mods();
            os::save_launcher_config(st.opts->data_dir, st.cfg);
            st.update_ready_status();
        }
    } else if (id == "btn:rescan") {
        st.refresh_roms_and_mods();
        st.update_ready_status();
    } else if (id == "btn:open_roms") {
        fs::path d = st.opts->project_root / "roms";
        std::error_code ec;
        fs::create_directories(d, ec);
        ShellExecuteW(st.hwnd, L"open", d.wstring().c_str(), nullptr, nullptr, SW_SHOWNORMAL);
    } else if (id == "btn:open_mods") {
        fs::path d = st.opts->project_root / "mods";
        std::error_code ec;
        fs::create_directories(d, ec);
        ShellExecuteW(st.hwnd, L"open", d.wstring().c_str(), nullptr, nullptr, SW_SHOWNORMAL);
    } else if (id == "btn:install_mod") {
        const std::wstring filter = dialog_filter("flt_mod", L"*.recode;*.zip");
        const std::wstring title = utf8_to_wide(tr("dlg_mod_title"));
        std::string chosen = open_file_dialog(st.hwnd, filter.c_str(), title.c_str());
        if (!chosen.empty()) {
            st.busy = true;
            st.status_text = tr("st_installing_mod");
            InvalidateRect(st.hwnd, nullptr, FALSE);
            UpdateWindow(st.hwnd);
            std::string msg;
            const bool ok = os::install_recode_mod_package(st.opts->project_root, fs::path(chosen), msg);
            st.busy = false;
            st.refresh_roms_and_mods();
            st.status_text = ok ? trf("st_mod_installed", { fs::path(chosen).filename().string() })
                                : std::string(tr("st_mod_install_err"));
        }
    } else if (id.rfind("res:", 0) == 0) {
        uint32_t s = static_cast<uint32_t>(std::stoi(id.substr(4)));
        st.opts->gfx.internal_resolution_scale = s;
        st.opts->gfx.window_scale = s;
        st.update_ready_status();
    } else if (id.rfind("aspect:", 0) == 0) {
        st.opts->gfx.top_shape = id.substr(7);
        st.update_ready_status();
    } else if (id == "hud:custom") {
        st.opts->gfx.layout = graphics::ScreenLayoutMode::MergedHud;
        st.opts->gfx.hud_crop = "custom_pc";
        st.update_ready_status();
    } else if (id == "hud:smart") {
        st.opts->gfx.layout = graphics::ScreenLayoutMode::MergedHud;
        st.opts->gfx.hud_crop = "smart_full";
        st.update_ready_status();
    } else if (id == "hud:classic") {
        st.opts->gfx.layout = graphics::ScreenLayoutMode::SideBySide;
        st.update_ready_status();
    } else if (id == "api:vulkan") {
        st.opts->gfx.backend = graphics::Backend::Vulkan;
        st.opts->gfx.hardware_rasterizer = true;
        st.update_ready_status();
    } else if (id == "api:opengl") {
        st.opts->gfx.backend = graphics::Backend::OpenGL;
        st.opts->gfx.hardware_rasterizer = false;
        st.update_ready_status();
    } else if (id == "chk:fullscreen") {
        st.opts->fullscreen = !st.opts->fullscreen;
        st.update_ready_status();
    } else if (id == "chk:fps") {
        st.opts->gfx.show_fps = !st.opts->gfx.show_fps;
        st.update_ready_status();
    } else if (id == "chk:minimap") {
        st.opts->gfx.hud_minimap = !st.opts->gfx.hud_minimap;
        st.update_ready_status();
    } else if (id == "chk:pcbar") {
        st.opts->gfx.hud_pc_bar = !st.opts->gfx.hud_pc_bar;
        st.update_ready_status();
    } else if (id == "exp:portable") {
        st.export_portable = true;
    } else if (id == "exp:launcher") {
        st.export_portable = false;
    } else if (id == "chk:exp_rom") {
        st.export_include_rom = !st.export_include_rom;
    } else if (id == "btn:open_dist") {
        fs::path d = st.opts->project_root / "dist";
        std::error_code ec;
        fs::create_directories(d, ec);
        ShellExecuteW(st.hwnd, L"open", d.wstring().c_str(), nullptr, nullptr, SW_SHOWNORMAL);
    } else if (id == "btn:compile_aot") {
        if (st.opts->rom_path.empty() || !fs::exists(st.opts->rom_path)) {
            st.status_text = tr("st_compile_need_rom");
            InvalidateRect(st.hwnd, nullptr, FALSE);
            return;
        }
        fs::path builder = st.opts->project_root / "tools" / "build-helpers" / "recode_builder.py";
        if (!fs::exists(builder)) {
            st.status_text = tr("st_no_compiler");
            InvalidateRect(st.hwnd, nullptr, FALSE);
            return;
        }
        st.busy = true;
        st.status_text = tr("st_compiling");
        InvalidateRect(st.hwnd, nullptr, FALSE);
        UpdateWindow(st.hwnd);

        std::vector<std::string> args = {
            builder.string(),
            "recompile",
            "--rom", st.opts->rom_path.string(),
            "--variant", st.opts->rom_variant.empty() ? "en" : st.opts->rom_variant,
            "--jobs", "2",
            "--pause",
        };
        int rc = spawn_in_new_console("python", args, st.opts->project_root);
        st.busy = false;
        st.refresh_roms_and_mods();
        st.status_text = (rc == 0)
            ? std::string(tr("st_compile_ok"))
            : trf("st_compile_fail", { std::to_string(rc) });
    } else if (id == "btn:export_build") {
        fs::path builder = st.opts->project_root / "tools" / "build-helpers" / "recode_builder.py";
        if (!fs::exists(builder)) {
            st.status_text = tr("st_no_builder");
            InvalidateRect(st.hwnd, nullptr, FALSE);
            return;
        }
        if (st.export_portable && (st.opts->rom_path.empty() || !fs::exists(st.opts->rom_path))) {
            st.status_text = tr("st_portable_need_rom");
            InvalidateRect(st.hwnd, nullptr, FALSE);
            return;
        }
        st.save_all_settings(false);
        st.busy = true;
        fs::path out_dir = st.opts->project_root / "dist"
            / (st.export_portable ? "ProjectReCode-Portable" : "ProjectReCode-Launcher");
        st.status_text = trf("st_exporting", { out_dir.string() });
        InvalidateRect(st.hwnd, nullptr, FALSE);
        UpdateWindow(st.hwnd);

        std::string enabled_csv;
        for (size_t i = 0; i < st.opts->enabled_mods.size(); ++i) {
            if (i > 0) enabled_csv.push_back(',');
            enabled_csv += st.opts->enabled_mods[i];
        }

        std::vector<std::string> args = {
            builder.string(),
            "export",
            "--mode", st.export_portable ? "portable" : "launcher",
            "--out", out_dir.string(),
            "--variant", st.opts->rom_variant.empty() ? "en" : st.opts->rom_variant,
            "--pause",
        };
        if (!st.opts->rom_path.empty() && fs::exists(st.opts->rom_path)) {
            args.push_back("--rom");
            args.push_back(st.opts->rom_path.string());
        }
        if (!enabled_csv.empty()) {
            args.push_back("--enabled-mods");
            args.push_back(enabled_csv);
        }
        if (!st.export_portable && st.export_include_rom) {
            args.push_back("--include-rom");
        }
        if (st.opts->fullscreen) {
            args.push_back("--fullscreen");
        }

        int rc = spawn_in_new_console("python", args, st.opts->project_root);
        st.busy = false;
        if (rc == 0) {
            st.status_text = trf("st_export_ok", { st.export_portable ? "ProjectReCode-Portable" : "ProjectReCode-Launcher" });
            ShellExecuteW(st.hwnd, L"open", out_dir.wstring().c_str(), nullptr, nullptr, SW_SHOWNORMAL);
        } else {
            st.status_text = trf("st_export_fail", { std::to_string(rc) });
        }
    } else if (id == "btn:save") {
        st.save_all_settings(true);
    } else if (id == "btn:play") {
        if (st.opts->rom_path.empty() || !fs::exists(st.opts->rom_path)) {
            st.status_text = tr("st_play_need_rom");
            InvalidateRect(st.hwnd, nullptr, FALSE);
            return;
        }
        if (!fs::exists(st.opts->runtime_exe_path)) {
            st.status_text = tr("st_no_runtime");
            InvalidateRect(st.hwnd, nullptr, FALSE);
            return;
        }

        st.busy = true;
        st.save_all_settings(false);

        if (!st.opts->enabled_mods.empty()) {
            st.status_text = tr("st_composing");
            InvalidateRect(st.hwnd, nullptr, FALSE);
            UpdateWindow(st.hwnd);
        }
        std::string mod_status;
        if (!os::stage_enabled_mods(*st.opts, mod_status)) {
            st.busy = false;
            st.status_text = trf("st_mods_fail", { mod_status });
            InvalidateRect(st.hwnd, nullptr, FALSE);
            return;
        }

        st.status_text = tr("st_launching");
        InvalidateRect(st.hwnd, nullptr, FALSE);
        UpdateWindow(st.hwnd);

        std::error_code ec;
        fs::create_directories(st.opts->data_dir, ec);
        os::write_discord_presence_config(*st.opts, st.cfg, st.mods);
        const auto args = os::build_runtime_arguments(*st.opts);

        ShowWindow(st.hwnd, SW_HIDE);
        int rc = spawn_and_wait(st.opts->runtime_exe_path, args, st.opts->project_root);
        ShowWindow(st.hwnd, SW_SHOW);
        SetForegroundWindow(st.hwnd);

        // Reload live F4 changes made in-game back into the launcher UI!
        os::load_existing_zakuro_settings(*st.opts);
        st.busy = false;
        st.status_text = (rc == 0)
            ? std::string(tr("st_session_ok"))
            : trf("st_session_fail", { std::to_string(rc) });
    }

    InvalidateRect(st.hwnd, nullptr, FALSE);
}

LRESULT CALLBACK launcher_wnd_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    auto* st = reinterpret_cast<LauncherState*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));

    switch (msg) {
    case WM_CREATE: {
        auto* cs = reinterpret_cast<CREATESTRUCTW*>(lp);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(cs->lpCreateParams));
        return 0;
    }
    case WM_ERASEBKGND:
        return 1; // Double-buffered in WM_PAINT
    case WM_TIMER:
        if (st && wp == kVerifyTimer) {
            if (st->verify_pct.load() < 0) KillTimer(hwnd, kVerifyTimer);
            InvalidateRect(hwnd, nullptr, FALSE);
        }
        return 0;
    case WM_APP_VERIFY_DONE:
        if (st) {
            KillTimer(hwnd, kVerifyTimer);
            InvalidateRect(hwnd, nullptr, FALSE);
        }
        return 0;
    case WM_PAINT: {
        PAINTSTRUCT ps;
        HDC hdc = BeginPaint(hwnd, &ps);
        if (st) {
            RECT rc{};
            GetClientRect(hwnd, &rc);
            render_launcher(*st, hdc, rc.right - rc.left, rc.bottom - rc.top);
        }
        EndPaint(hwnd, &ps);
        return 0;
    }
    case WM_MOUSEMOVE: {
        if (st) {
            int px = GET_X_LPARAM(lp);
            int py = GET_Y_LPARAM(lp);
            std::string found;
            for (const auto& hr : st->hits) {
                if (hr.contains(px, py)) {
                    found = hr.id;
                    break;
                }
            }
            if (found != st->hover_id) {
                st->hover_id = found;
                if (found.rfind("mod_toggle:", 0) == 0) {
                    st->selected_mod_idx = std::stoi(found.substr(11));
                }
                SetCursor(LoadCursorA(nullptr, found.empty() ? IDC_ARROW : IDC_HAND));
                InvalidateRect(hwnd, nullptr, FALSE);
            }
        }
        return 0;
    }
    case WM_MOUSEWHEEL: {
        if (st && st->achievements_open) {
            int delta = GET_WHEEL_DELTA_WPARAM(wp);
            if (delta > 0 && st->ach_scroll > 0) {
                --st->ach_scroll;
                InvalidateRect(hwnd, nullptr, FALSE);
            } else if (delta < 0) {
                ++st->ach_scroll;
                InvalidateRect(hwnd, nullptr, FALSE);
            }
            return 0;
        }
        return 0;
    }
    case WM_KEYDOWN: {
        if (st && wp == VK_ESCAPE) {
            if (st->achievements_open) {
                st->achievements_open = false;
                InvalidateRect(hwnd, nullptr, FALSE);
                return 0;
            }
            if (st->tools_open) {
                show_tools_panel(*st, false);
                InvalidateRect(hwnd, nullptr, FALSE);
                return 0;
            }
        }
        return 0;
    }
    case WM_LBUTTONDOWN: {
        if (st) {
            int px = GET_X_LPARAM(lp);
            int py = GET_Y_LPARAM(lp);
            for (const auto& hr : st->hits) {
                if (hr.contains(px, py)) {
                    handle_click(*st, hr.id);
                    break;
                }
            }
        }
        return 0;
    }
    case WM_DESTROY:
        PostQuitMessage(0);
        return 0;
    default:
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
}

} // namespace

int run_project_recode_launcher(os::LaunchOptions& opts,
                                const graphics::HardwareGpuInfo& hw,
                                const input::InputStatus& input_hw) {
    Gdiplus::GdiplusStartupInput gdi_in;
    ULONG_PTR gdi_token = 0;
    Gdiplus::GdiplusStartup(&gdi_token, &gdi_in, nullptr);

    LauncherState st;
    st.opts = &opts;
    st.hw = hw;
    st.input_hw = input_hw;
    st.cfg = os::load_launcher_config(opts.data_dir);
    g_ui_lang = detect_ui_language(st.cfg.ui_language);
    opts.ui_language = st.cfg.ui_language;
    opts.fullscreen = st.cfg.fullscreen;
    os::load_existing_zakuro_settings(opts);
    st.assets.load(opts.project_root);
    st.refresh_roms_and_mods();
    st.update_ready_status();

    HINSTANCE hinst = GetModuleHandleW(nullptr);
    HICON app_icon = LoadIconW(hinst, MAKEINTRESOURCEW(1));

    WNDCLASSEXW wc{};
    wc.cbSize = sizeof(wc);
    wc.lpfnWndProc = launcher_wnd_proc;
    wc.hInstance = hinst;
    wc.hIcon = app_icon;
    wc.hIconSm = app_icon;
    wc.hCursor = LoadCursorA(nullptr, IDC_ARROW);
    wc.lpszClassName = L"ProjectReCodeLauncherWnd";
    RegisterClassExW(&wc);

    DWORD style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    RECT rc{ 0, 0, kWinW, kWinH };
    AdjustWindowRect(&rc, style, FALSE);
    int win_w = rc.right - rc.left;
    int win_h = rc.bottom - rc.top;
    int scr_w = GetSystemMetrics(SM_CXSCREEN);
    int scr_h = GetSystemMetrics(SM_CYSCREEN);

    HWND hwnd = CreateWindowExW(
        0, wc.lpszClassName,
        L"Project Re:Code  \u2014  Digimon World Re:Digitize Decode PC",
        style,
        (scr_w - win_w) / 2, (scr_h - win_h) / 2,
        win_w, win_h,
        nullptr, nullptr, hinst, &st);

    if (!hwnd) {
        Gdiplus::GdiplusShutdown(gdi_token);
        return 1;
    }
    st.hwnd = hwnd;

    // Enable Windows 10/11 dark cyber titlebar matching the Digivice theme
    BOOL dark = TRUE;
    DwmSetWindowAttribute(hwnd, 20 /* DWMWA_USE_IMMERSIVE_DARK_MODE */, &dark, sizeof(dark));

    ShowWindow(hwnd, SW_SHOW);
    UpdateWindow(hwnd);

    MSG msg{};
    while (GetMessageW(&msg, nullptr, 0, 0) > 0) {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    st.verify_cancel.store(true);
    if (st.verify_thread.joinable()) st.verify_thread.join();
    Gdiplus::GdiplusShutdown(gdi_token);
    return 0;
}

} // namespace dwrd::platform
