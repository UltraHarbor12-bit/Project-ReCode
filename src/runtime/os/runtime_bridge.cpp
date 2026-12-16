#include "runtime/os/runtime_bridge.hpp"

#include <algorithm>
#include <cctype>
#include <cstdint>
#include <cstdlib>
#include <fstream>
#include <set>
#include <sstream>

#include "platform/desktop/platform_desktop.hpp"

namespace dwrd::runtime::os {

namespace fs = std::filesystem;

namespace {

fs::path get_zakuro_settings_path() {
#ifdef _WIN32
    if (const char* appdata = std::getenv("APPDATA")) {
        return fs::path(appdata) / "zakuro" / "settings.toml";
    }
#else
    if (const char* xdg = std::getenv("XDG_CONFIG_HOME")) {
        return fs::path(xdg) / "zakuro" / "settings.toml";
    }
    if (const char* home = std::getenv("HOME")) {
        return fs::path(home) / ".config" / "zakuro" / "settings.toml";
    }
#endif
    return fs::path("data") / "settings.toml";
}

std::string to_lower_ascii(std::string s) {
    for (char& ch : s) ch = static_cast<char>(std::tolower(static_cast<unsigned char>(ch)));
    return s;
}

std::string trim_ws(const std::string& s) {
    size_t a = 0;
    while (a < s.size() && std::isspace(static_cast<unsigned char>(s[a]))) ++a;
    size_t b = s.size();
    while (b > a && std::isspace(static_cast<unsigned char>(s[b - 1]))) --b;
    return s.substr(a, b - a);
}

std::string json_escape(const std::string& in) {
    std::string out;
    out.reserve(in.size() + 8);
    for (char c : in) {
        if (c == '\\') out += "\\\\";
        else if (c == '"') out += "\\\"";
        else if (c == '\n') out += "\\n";
        else if (c == '\r') out += "\\r";
        else out.push_back(c);
    }
    return out;
}

std::string json_unescape(const std::string& in) {
    std::string out;
    out.reserve(in.size());
    for (size_t i = 0; i < in.size(); ++i) {
        if (in[i] == '\\' && i + 1 < in.size()) {
            char n = in[++i];
            if (n == 'n') out.push_back('\n');
            else if (n == 'r') out.push_back('\r');
            else if (n == 't') out.push_back('\t');
            else out.push_back(n);
        } else {
            out.push_back(in[i]);
        }
    }
    return out;
}

std::string json_extract_string(const std::string& json, const std::string& key, const std::string& fallback = "") {
    const std::string needle = "\"" + key + "\"";
    size_t pos = json.find(needle);
    if (pos == std::string::npos) return fallback;
    pos = json.find(':', pos + needle.size());
    if (pos == std::string::npos) return fallback;
    pos = json.find('"', pos + 1);
    if (pos == std::string::npos) return fallback;
    ++pos;
    std::string raw;
    while (pos < json.size()) {
        if (json[pos] == '\\' && pos + 1 < json.size()) {
            raw.push_back(json[pos]);
            raw.push_back(json[pos + 1]);
            pos += 2;
        } else if (json[pos] == '"') {
            break;
        } else {
            raw.push_back(json[pos++]);
        }
    }
    return json_unescape(raw);
}

int json_extract_int(const std::string& json, const std::string& key, int fallback) {
    const std::string needle = "\"" + key + "\"";
    size_t pos = json.find(needle);
    if (pos == std::string::npos) return fallback;
    pos = json.find(':', pos + needle.size());
    if (pos == std::string::npos) return fallback;
    ++pos;
    while (pos < json.size() && std::isspace(static_cast<unsigned char>(json[pos]))) ++pos;
    size_t end = pos;
    if (end < json.size() && (json[end] == '-' || json[end] == '+')) ++end;
    while (end < json.size() && std::isdigit(static_cast<unsigned char>(json[end]))) ++end;
    if (end == pos) return fallback;
    try {
        return std::stoi(json.substr(pos, end - pos));
    } catch (...) {
        return fallback;
    }
}

bool json_extract_bool(const std::string& json, const std::string& key, bool fallback) {
    const std::string needle = "\"" + key + "\"";
    size_t pos = json.find(needle);
    if (pos == std::string::npos) return fallback;
    pos = json.find(':', pos + needle.size());
    if (pos == std::string::npos) return fallback;
    std::string rest = trim_ws(json.substr(pos + 1, 16));
    if (rest.rfind("true", 0) == 0) return true;
    if (rest.rfind("false", 0) == 0) return false;
    return fallback;
}

std::vector<std::string> json_extract_string_array(const std::string& json, const std::string& key) {
    std::vector<std::string> out;
    const std::string needle = "\"" + key + "\"";
    size_t pos = json.find(needle);
    if (pos == std::string::npos) return out;
    pos = json.find('[', pos + needle.size());
    if (pos == std::string::npos) return out;
    size_t end = json.find(']', pos + 1);
    if (end == std::string::npos) return out;
    size_t i = pos + 1;
    while (i < end) {
        size_t q1 = json.find('"', i);
        if (q1 == std::string::npos || q1 >= end) break;
        ++q1;
        std::string raw;
        while (q1 < end) {
            if (json[q1] == '\\' && q1 + 1 < end) {
                raw.push_back(json[q1]);
                raw.push_back(json[q1 + 1]);
                q1 += 2;
            } else if (json[q1] == '"') {
                ++q1;
                break;
            } else {
                raw.push_back(json[q1++]);
            }
        }
        out.push_back(json_unescape(raw));
        i = q1;
    }
    return out;
}

bool is_3ds_rom_ext(const fs::path& p) {
    std::string ext = to_lower_ascii(p.extension().string());
    return ext == ".3ds" || ext == ".cxi" || ext == ".cci";
}

uint32_t read_le32(const uint8_t* p) {
    return static_cast<uint32_t>(p[0]) | (static_cast<uint32_t>(p[1]) << 8)
           | (static_cast<uint32_t>(p[2]) << 16) | (static_cast<uint32_t>(p[3]) << 24);
}

uint64_t read_le64(const uint8_t* p) {
    return static_cast<uint64_t>(read_le32(p)) | (static_cast<uint64_t>(read_le32(p + 4)) << 32);
}

} // namespace

fs::path detect_default_rom(const fs::path& root) {
    const std::vector<fs::path> search_dirs = { root, root / "roms" };
    for (const auto& dir : search_dirs) {
        if (!fs::exists(dir) || !fs::is_directory(dir)) continue;
        for (const auto& entry : fs::directory_iterator(dir)) {
            if (entry.is_regular_file() && is_3ds_rom_ext(entry.path())) {
                return entry.path();
            }
        }
    }
    return {};
}

fs::path detect_default_recompiled_lib(const fs::path& root) {
    return select_recompiled_lib_for_rom(root, "en");
}

fs::path select_recompiled_lib_for_rom(const fs::path& root, const std::string& variant) {
#ifdef _WIN32
    const std::string ext = ".dll";
#elif defined(__APPLE__)
    const std::string ext = ".dylib";
#else
    const std::string ext = ".so";
#endif
    if (variant == "jp") {
        for (const auto& jp_dll : {
                 root / "recompiled" / (std::string(kTitleIdHex) + "_jp" + ext),
                 root / "build" / "recompiled-linux" / (std::string(kTitleIdHex) + "_jp" + ext),
                 root / "build" / "recompiled-linux" / ("lib" + std::string(kTitleIdHex) + "_jp" + ext),
                 root / "build" / "recompiled" / (std::string(kTitleIdHex) + "_jp" + ext),
             }) {
            if (fs::exists(jp_dll) && fs::is_regular_file(jp_dll)) {
                return jp_dll;
            }
        }
    }
    const std::string filename = std::string(kTitleIdHex) + ext;
    const std::string lib_filename = "lib" + filename;
    const std::vector<fs::path> candidates = {
        root / "recompiled" / filename,
        root / "recompiled" / lib_filename,
        root / "build" / "recompiled-linux" / filename,
        root / "build" / "recompiled-linux" / lib_filename,
        root / "build" / "recompiled" / filename,
        root / "build" / "recompiled" / lib_filename,
        root / "src" / "recompiled" / "generated" / filename,
    };
    for (const auto& cand : candidates) {
        if (fs::exists(cand) && fs::is_regular_file(cand)) {
            return cand;
        }
    }
    return root / "build" / "recompiled" / filename;
}

fs::path detect_default_zakuro_exe(const fs::path& root) {
#ifdef _WIN32
    const char* exe = "zakuro.exe";
#else
    const char* exe = "zakuro";
#endif
    const std::vector<fs::path> candidates = {
        root / "runtime" / exe,
        root / "extern" / "runtime-engine" / "zakuro" / exe,
        root / "extern" / "runtime-engine" / exe,
    };
    for (const auto& cand : candidates) {
        if (fs::exists(cand)) return cand;
    }
    return candidates.front();
}

RomEntry inspect_rom_file(const fs::path& rom_path) {
    RomEntry entry;
    entry.path = rom_path;
    entry.display_name = rom_path.filename().string();
    entry.variant = "unknown";
    entry.variant_label = "3DS ROM";

    std::ifstream f(rom_path, std::ios::binary);
    if (!f) return entry;

    uint8_t hdr[0x200] = {};
    f.read(reinterpret_cast<char*>(hdr), sizeof(hdr));
    if (f.gcount() < 0x200) return entry;

    uint64_t ncch_off = 0;
    if (hdr[0x100] == 'N' && hdr[0x101] == 'C' && hdr[0x102] == 'S' && hdr[0x103] == 'D') {
        ncch_off = static_cast<uint64_t>(read_le32(hdr + 0x120)) * 0x200ULL;
        f.seekg(static_cast<std::streamoff>(ncch_off));
        f.read(reinterpret_cast<char*>(hdr), sizeof(hdr));
        if (f.gcount() < 0x200) return entry;
    }

    if (hdr[0x100] == 'N' && hdr[0x101] == 'C' && hdr[0x102] == 'C' && hdr[0x103] == 'H') {
        uint64_t tid = read_le64(hdr + 0x108);
        std::ostringstream hex_tid;
        hex_tid << std::uppercase << std::hex;
        hex_tid.width(16);
        hex_tid.fill('0');
        hex_tid << tid;
        entry.program_id = hex_tid.str();
        entry.valid_decode = (entry.program_id == kTitleIdUpper);

        // Distinguish Operation Decoded English patch vs Original Japanese dump quickly via ExeFS SMDH / filename
        // Operation Decoded v1.0 patches SMDH English short title to ASCII "Digimon World Re:Digiti..."
        // whereas unmodified JP ROM uses Japanese UTF-16LE "デジモンワールド..." in SMDH slot 0.
        uint32_t exefs_off_units = read_le32(hdr + 0x1A0);
        uint32_t exefs_sz_units = read_le32(hdr + 0x1A4);
        bool detected_from_smdh = false;
        if (exefs_off_units > 0 && exefs_sz_units > 0) {
            uint64_t exefs_abs = ncch_off + static_cast<uint64_t>(exefs_off_units) * 0x200ULL;
            uint8_t exefs_hdr[0x200] = {};
            f.seekg(static_cast<std::streamoff>(exefs_abs));
            f.read(reinterpret_cast<char*>(exefs_hdr), sizeof(exefs_hdr));
            for (int i = 0; i < 10; ++i) {
                const uint8_t* slot = exefs_hdr + i * 16;
                if (slot[0] == 'i' && slot[1] == 'c' && slot[2] == 'o' && slot[3] == 'n' && slot[4] == 0) {
                    uint32_t rel_off = read_le32(slot + 8);
                    uint8_t smdh_head[0x40] = {};
                    f.seekg(static_cast<std::streamoff>(exefs_abs + 0x200 + rel_off));
                    f.read(reinterpret_cast<char*>(smdh_head), sizeof(smdh_head));
                    if (smdh_head[0] == 'S' && smdh_head[1] == 'M' && smdh_head[2] == 'D' && smdh_head[3] == 'H') {
                        // Check first UTF-16LE char of JP title at offset 0x08
                        uint16_t ch0 = static_cast<uint16_t>(smdh_head[8]) | (static_cast<uint16_t>(smdh_head[9]) << 8);
                        if (ch0 >= 0x3000) {
                            entry.variant = "jp";
                            entry.variant_label = "JP Original";
                            detected_from_smdh = true;
                        } else if (ch0 == 'D') {
                            entry.variant = "en";
                            entry.variant_label = "EN (Operation Decoded)";
                            detected_from_smdh = true;
                        }
                    }
                    break;
                }
            }
        }
        if (!detected_from_smdh) {
            std::string low = to_lower_ascii(entry.display_name);
            if (low.find("t-en") != std::string::npos || low.find("decoded") != std::string::npos
                || low.find("english") != std::string::npos || low.find("eng") != std::string::npos) {
                entry.variant = "en";
                entry.variant_label = "EN (Operation Decoded)";
            } else {
                entry.variant = "jp";
                entry.variant_label = "JP Original";
            }
        }
    }
    return entry;
}

std::vector<RomEntry> scan_available_roms(const fs::path& root, const std::vector<std::string>& extra_paths) {
    std::vector<RomEntry> out;
    std::set<std::string> seen;

    auto try_add = [&](const fs::path& p) {
        if (p.empty() || !fs::exists(p) || !fs::is_regular_file(p) || !is_3ds_rom_ext(p)) return;
        std::error_code ec;
        fs::path canon = fs::weakly_canonical(p, ec);
        std::string key = to_lower_ascii((ec ? p : canon).string());
        if (!seen.insert(key).second) return;
        out.push_back(inspect_rom_file(p));
    };

    for (const auto& dir : { root, root / "roms" }) {
        if (!fs::exists(dir) || !fs::is_directory(dir)) continue;
        for (const auto& e : fs::directory_iterator(dir)) {
            try_add(e.path());
        }
    }
    for (const auto& extra : extra_paths) {
        try_add(fs::path(extra));
    }

    std::sort(out.begin(), out.end(), [](const RomEntry& a, const RomEntry& b) {
        if (a.valid_decode != b.valid_decode) return a.valid_decode > b.valid_decode;
        return a.display_name < b.display_name;
    });
    return out;
}

std::vector<ModEntry> scan_installed_mods(const fs::path& mods_dir, const std::vector<std::string>& enabled_ids) {
    std::vector<ModEntry> out;
    if (!fs::exists(mods_dir) || !fs::is_directory(mods_dir)) return out;

    std::set<std::string> enabled_set(enabled_ids.begin(), enabled_ids.end());

    for (const auto& entry : fs::directory_iterator(mods_dir)) {
        if (!entry.is_directory()) continue;
        const fs::path dir = entry.path();
        const fs::path mf_path = dir / "mod.json";
        ModEntry m;
        m.dir_path = dir;
        m.id = dir.filename().string();
        m.name = m.id;
        m.version = "1.0.0";
        m.author = "Community";
        m.type = "mod";
        m.compatible_roms = { "jp", "en" };

        if (fs::exists(mf_path) && fs::is_regular_file(mf_path)) {
            std::ifstream in(mf_path, std::ios::binary);
            std::ostringstream ss;
            ss << in.rdbuf();
            const std::string j = ss.str();
            m.id = json_extract_string(j, "id", m.id);
            m.name = json_extract_string(j, "name", m.name);
            m.version = json_extract_string(j, "version", m.version);
            m.author = json_extract_string(j, "author", m.author);
            m.type = json_extract_string(j, "type", m.type);
            m.language = json_extract_string(j, "language", "");
            m.priority = json_extract_int(j, "priority", 50);
            m.description = json_extract_string(j, "description", "");
            auto compat = json_extract_string_array(j, "compatible_roms");
            if (!compat.empty()) m.compatible_roms = compat;
        }
        m.enabled = enabled_set.count(m.id) > 0 || enabled_set.count(dir.filename().string()) > 0;
        out.push_back(std::move(m));
    }

    std::sort(out.begin(), out.end(), [](const ModEntry& a, const ModEntry& b) {
        if (a.priority != b.priority) return a.priority > b.priority;
        return a.name < b.name;
    });
    return out;
}

LauncherConfig load_launcher_config(const fs::path& data_dir) {
    LauncherConfig cfg;
    const fs::path path = data_dir / "launcher_config.json";
    if (!fs::exists(path)) return cfg;
    std::ifstream in(path, std::ios::binary);
    if (!in) return cfg;
    std::ostringstream ss;
    ss << in.rdbuf();
    const std::string j = ss.str();
    cfg.selected_rom = json_extract_string(j, "selected_rom", "");
    cfg.extra_roms = json_extract_string_array(j, "extra_roms");
    cfg.enabled_mods = json_extract_string_array(j, "enabled_mods");
    cfg.fullscreen = json_extract_bool(j, "fullscreen", false);
    cfg.discord_enabled = json_extract_bool(j, "discord_enabled", true);
    cfg.discord_app_id = json_extract_string(j, "discord_app_id", kDefaultDiscordAppId);
    if (cfg.discord_app_id.empty()) cfg.discord_app_id = kDefaultDiscordAppId;
    cfg.ui_language = json_extract_string(j, "ui_language", "auto");
    return cfg;
}

bool save_launcher_config(const fs::path& data_dir, const LauncherConfig& cfg) {
    std::error_code ec;
    fs::create_directories(data_dir, ec);
    const fs::path path = data_dir / "launcher_config.json";
    std::ofstream out(path, std::ios::binary | std::ios::trunc);
    if (!out) return false;
    out << "{\n";
    out << "  \"selected_rom\": \"" << json_escape(cfg.selected_rom) << "\",\n";
    out << "  \"fullscreen\": " << (cfg.fullscreen ? "true" : "false") << ",\n";
    out << "  \"discord_enabled\": " << (cfg.discord_enabled ? "true" : "false") << ",\n";
    out << "  \"discord_app_id\": \"" << json_escape(cfg.discord_app_id) << "\",\n";
    out << "  \"ui_language\": \"" << json_escape(cfg.ui_language) << "\",\n";
    out << "  \"extra_roms\": [";
    for (size_t i = 0; i < cfg.extra_roms.size(); ++i) {
        if (i > 0) out << ", ";
        out << "\"" << json_escape(cfg.extra_roms[i]) << "\"";
    }
    out << "],\n";
    out << "  \"enabled_mods\": [";
    for (size_t i = 0; i < cfg.enabled_mods.size(); ++i) {
        if (i > 0) out << ", ";
        out << "\"" << json_escape(cfg.enabled_mods[i]) << "\"";
    }
    out << "]\n}\n";
    return true;
}

PortableMeta load_portable_meta(const fs::path& root) {
    PortableMeta meta;
    const fs::path p = root / "portable.json";
    if (!fs::exists(p) || !fs::is_regular_file(p)) return meta;
    std::ifstream in(p, std::ios::binary);
    if (!in) return meta;
    std::ostringstream ss;
    ss << in.rdbuf();
    const std::string j = ss.str();
    meta.found = true;
    meta.direct_launch = (json_extract_string(j, "mode", "launcher") == "direct");
    meta.rom_rel = json_extract_string(j, "rom", "");
    meta.rom_variant = json_extract_string(j, "rom_variant", "en");
    meta.recompiled_rel = json_extract_string(j, "recompiled", "");
    meta.runtime_rel = json_extract_string(j, "runtime", "");
    meta.enabled_mods = json_extract_string_array(j, "enabled_mods");
    return meta;
}

bool load_existing_zakuro_settings(LaunchOptions& opts) {
    const fs::path settings_path = get_zakuro_settings_path();
    if (!fs::exists(settings_path)) return false;
    std::ifstream in(settings_path);
    if (!in) return false;

    std::string line;
    bool in_top_section = true;
    while (std::getline(in, line)) {
        std::string s = trim_ws(line);
        if (s.empty() || s[0] == '#') continue;
        if (s[0] == '[') {
            in_top_section = false;
            continue;
        }
        if (!in_top_section) continue;
        size_t eq = s.find('=');
        if (eq == std::string::npos) continue;
        std::string k = trim_ws(s.substr(0, eq));
        std::string v = trim_ws(s.substr(eq + 1));
        if (v.size() >= 2 && v.front() == '"' && v.back() == '"') {
            v = v.substr(1, v.size() - 2);
        }
        if (k == "resolution") {
            try {
                int r = std::stoi(v);
                if (r >= 1 && r <= 4) {
                    opts.gfx.internal_resolution_scale = static_cast<uint32_t>(r);
                    opts.gfx.window_scale = static_cast<uint32_t>(r);
                }
            } catch (...) {}
        } else if (k == "top_shape") {
            if (v == "wide16x9" || v == "wide21x9" || v == "console") opts.gfx.top_shape = v;
        } else if (k == "layout") {
            if (v == "merged_hud") opts.gfx.layout = graphics::ScreenLayoutMode::MergedHud;
            else if (v == "merged_focus") opts.gfx.layout = graphics::ScreenLayoutMode::MergedFocus;
            else if (v == "top_only") opts.gfx.layout = graphics::ScreenLayoutMode::TopOnly;
            else if (v == "side_by_side") opts.gfx.layout = graphics::ScreenLayoutMode::SideBySide;
            else if (v == "stacked") opts.gfx.layout = graphics::ScreenLayoutMode::Stacked;
            else if (v == "large_top") opts.gfx.layout = graphics::ScreenLayoutMode::LargeTop;
        } else if (k == "hud_crop") {
            if (!v.empty()) opts.gfx.hud_crop = v;
        } else if (k == "renderer") {
            if (v == "vulkan") {
                opts.gfx.backend = graphics::Backend::Vulkan;
                opts.gfx.hardware_rasterizer = true;
            } else if (v == "opengl" || v == "gl") {
                opts.gfx.backend = graphics::Backend::OpenGL;
                opts.gfx.hardware_rasterizer = false;
            }
        } else if (k == "show_fps") {
            opts.gfx.show_fps = (v == "true");
        } else if (k == "hud_minimap") {
            opts.gfx.hud_minimap = (v == "true");
        } else if (k == "hud_pc_bar") {
            opts.gfx.hud_pc_bar = (v == "true");
        }
    }
    return true;
}

bool write_optimized_zakuro_settings(const LaunchOptions& opts, bool& out_written, std::string& out_error) {
    const fs::path settings_path = get_zakuro_settings_path();
    out_written = false;
    if (!opts.force_sync_settings && fs::exists(settings_path)) {
        return true;
    }

    std::error_code ec;
    fs::create_directories(settings_path.parent_path(), ec);
    if (ec) {
        out_error = "No se pudo crear el directorio de configuracion: " + ec.message();
        return false;
    }

    const char* lang = (opts.rom_variant == "jp") ? "japanese" : "english";
    std::ostringstream toml;
    toml << "# Auto-generated by Project Re:Code (Intel N100 / 4 GB RAM / Vulkan / 16:9 / Smart 1-Screen HUD)\n";
    toml << "language = \"" << lang << "\"\n";
    toml << "renderer = \"" << graphics::backend_to_zakuro_str(opts.gfx.backend) << "\"\n";
    toml << "hardware_rasterizer = " << (opts.gfx.hardware_rasterizer ? "true" : "false") << "\n";
    toml << "resolution = " << opts.gfx.internal_resolution_scale << "\n";
    toml << "texture_packs = " << (opts.gfx.texture_packs ? "true" : "false") << "\n";
    toml << "frame_interpolation = " << (opts.gfx.frame_interpolation ? "true" : "false") << "\n";
    toml << "recompiled = " << (opts.interpreter_only ? "false" : "true") << "\n";
    toml << "scale = " << opts.gfx.window_scale << "\n";
    toml << "layout = \"" << graphics::layout_to_zakuro_str(opts.gfx.layout) << "\"\n";
    toml << "orientation = \"north\"\n";
    toml << "filter = \"" << opts.gfx.filter << "\"\n";
    toml << "integer_scale = false\n";
    toml << "top_shape = \"" << opts.gfx.top_shape << "\"\n";
    toml << "stereo = \"off\"\n";
    toml << "depth_3d = 0\n";
    toml << "swap_eyes = false\n";
    toml << "volume = " << opts.audio.volume << "\n";
    toml << "mute = " << (opts.audio.mute ? "true" : "false") << "\n";
    toml << "show_fps = " << (opts.gfx.show_fps ? "true" : "false") << "\n";
    toml << "camera = \"Nothing\"\n";
    toml << "microphone = \"" << (opts.audio.enable_microphone ? "Computer" : "Nothing") << "\"\n";
    toml << "hud_corner = \"" << opts.gfx.hud_corner << "\"\n";
    toml << "hud_crop = \"" << opts.gfx.hud_crop << "\"\n";
    toml << "hud_scale = " << opts.gfx.hud_scale << "\n";
    toml << "hud_opacity = " << opts.gfx.hud_opacity << "\n";
    toml << "hud_minimap = " << (opts.gfx.hud_minimap ? "true" : "false") << "\n";
    toml << "hud_pc_bar = " << (opts.gfx.hud_pc_bar ? "true" : "false") << "\n";
    toml << "hud_hide_blue_bg = " << (opts.gfx.hud_hide_blue_bg ? "true" : "false") << "\n";
    toml << "ui_language = \"" << (opts.ui_language.empty() ? "auto" : opts.ui_language) << "\"\n\n";

    toml << "[keys]\n";
    toml << "a = \"" << opts.input.key_a << "\"\n";
    toml << "b = \"" << opts.input.key_b << "\"\n";
    toml << "x = \"" << opts.input.key_x << "\"\n";
    toml << "y = \"" << opts.input.key_y << "\"\n";
    toml << "l = \"" << opts.input.key_l << "\"\n";
    toml << "r = \"" << opts.input.key_r << "\"\n";
    toml << "start = \"" << opts.input.key_start << "\"\n";
    toml << "select = \"" << opts.input.key_select << "\"\n";
    toml << "up = \"" << opts.input.key_up << "\"\n";
    toml << "down = \"" << opts.input.key_down << "\"\n";
    toml << "left = \"" << opts.input.key_left << "\"\n";
    toml << "right = \"" << opts.input.key_right << "\"\n";
    toml << "circle_up = \"" << opts.input.key_circle_up << "\"\n";
    toml << "circle_down = \"" << opts.input.key_circle_down << "\"\n";
    toml << "circle_left = \"" << opts.input.key_circle_left << "\"\n";
    toml << "circle_right = \"" << opts.input.key_circle_right << "\"\n\n";

    toml << "[per_game." << kTitleIdUpper << "]\n";
    toml << "hardware_rasterizer = " << (opts.gfx.hardware_rasterizer ? "true" : "false") << "\n";
    toml << "resolution = " << opts.gfx.internal_resolution_scale << "\n";
    toml << "texture_packs = " << (opts.gfx.texture_packs ? "true" : "false") << "\n";
    toml << "scale = " << opts.gfx.window_scale << "\n";
    toml << "layout = \"" << graphics::layout_to_zakuro_str(opts.gfx.layout) << "\"\n";
    toml << "top_shape = \"" << opts.gfx.top_shape << "\"\n";
    toml << "recompiled = " << (opts.interpreter_only ? "false" : "true") << "\n";

    std::ofstream out(settings_path, std::ios::binary | std::ios::trunc);
    if (!out) {
        out_error = "No se pudo escribir " + settings_path.string();
        return false;
    }
    out << toml.str();
    out_written = true;
    return true;
}

std::vector<std::string> build_runtime_arguments(const LaunchOptions& opts) {
    std::vector<std::string> args;
    args.push_back(opts.rom_path.string());

    args.push_back("--renderer");
    args.push_back(opts.gfx.backend == graphics::Backend::OpenGL ? "gl"
                   : opts.gfx.backend == graphics::Backend::Software ? "software"
                                                                     : "vulkan");

    args.push_back("--rasterizer");
    args.push_back(opts.gfx.hardware_rasterizer ? "hardware" : "software");

    if (opts.explicit_scale) {
        args.push_back("--scale");
        args.push_back(std::to_string(opts.gfx.window_scale));
    }

    if (!opts.data_dir.empty()) {
        args.push_back("--data");
        args.push_back(opts.data_dir.string());
    }

    if (opts.interpreter_only) {
        args.push_back("--interpreter");
    } else if (!opts.recompiled_lib_path.empty() && fs::exists(opts.recompiled_lib_path)) {
        args.push_back("--recompiled");
        args.push_back(opts.recompiled_lib_path.string());
    }

    if (opts.audio.mute) args.push_back("--mute");
    if (opts.fullscreen) args.push_back("--fullscreen");
    if (opts.profile) args.push_back("--profile");
    if (opts.headless_frames > 0) {
        args.push_back("--headless");
        args.push_back(std::to_string(opts.headless_frames));
    }
    return args;
}

bool stage_enabled_mods(const LaunchOptions& opts, std::string& out_status) {
    const fs::path target_dir = opts.data_dir / "mods" / kTitleIdUpper;
    if (opts.enabled_mods.empty()) {
        std::error_code ec;
        if (fs::exists(target_dir)) fs::remove_all(target_dir, ec);
        out_status = "Sin mods activos (ROM base).";
        return true;
    }

    const fs::path script = opts.project_root / "tools" / "mod-tools" / "recode_mod_composer.py";
    if (!fs::exists(script)) {
        out_status = "Falta tools/mod-tools/recode_mod_composer.py";
        return false;
    }

    std::string enabled_csv;
    for (size_t i = 0; i < opts.enabled_mods.size(); ++i) {
        if (i > 0) enabled_csv.push_back(',');
        enabled_csv += opts.enabled_mods[i];
    }

    std::vector<std::string> args = {
        script.string(),
        "stage",
        "--rom", opts.rom_path.string(),
        "--mods-dir", (opts.project_root / "mods").string(),
        "--data-dir", opts.data_dir.string(),
        "--enabled", enabled_csv,
    };

#ifdef _WIN32
    const char* py_exe = "python";
#else
    const char* py_exe = "python3";
#endif
    int rc = dwrd::platform::spawn_and_wait(py_exe, args, opts.project_root);
    if (rc != 0) {
        out_status = "Error al aplicar mods (.recode) [codigo " + std::to_string(rc) + "]";
        return false;
    }
    out_status = std::to_string(opts.enabled_mods.size()) + " mod(s) aplicados correctamente.";
    return true;
}

std::string presence_language(const LaunchOptions& opts, const std::vector<ModEntry>& mods) {
    if (opts.rom_variant == "jp") return "jp";
    for (const auto& m : mods) {
        if (m.enabled && m.type == "translation" && !m.language.empty()) {
            bool compatible = m.compatible_roms.empty();
            for (const auto& r : m.compatible_roms) compatible = compatible || r == opts.rom_variant;
            if (compatible) return m.language;   // e.g. "es"
        }
    }
    return "en";
}

bool write_discord_presence_config(const LaunchOptions& opts, const LauncherConfig& cfg,
                                   const std::vector<ModEntry>& mods) {
    std::error_code ec;
    fs::create_directories(opts.data_dir, ec);
    const fs::path path = opts.data_dir / "discord_presence.toml";
    std::ofstream out(path, std::ios::binary | std::ios::trunc);
    if (!out) return false;

    std::string id;
    for (char ch : cfg.discord_app_id) if (ch >= '0' && ch <= '9') id.push_back(ch);
    if (id.empty()) id = kDefaultDiscordAppId;
    const std::string lang = presence_language(opts, mods);
    std::string edition;
    if (lang == "jp") edition = "\u65E5\u672C\u8A9E\u7248 (Original)";
    else if (lang == "es") edition = "Traducci\u00F3n al espa\u00F1ol (Project Re:Code)";
    else edition = "English (Operation Decoded)";
    std::string zones = (opts.project_root / "assets" / "discord" / "zones.toml").generic_string();

    out << "# Auto-generated by Project Re:Code launcher (Discord Rich Presence)\n";
    out << "enabled = " << ((cfg.discord_enabled && !id.empty()) ? "true" : "false") << "\n";
    out << "application_id = \"" << id << "\"\n";
    out << "language = \"" << lang << "\"\n";
    out << "edition = \"" << edition << "\"\n";
    out << "zones_file = '" << zones << "'\n";
    out << "large_image = \"recode_logo\"\n";
    return true;
}

bool install_recode_mod_package(const fs::path& root, const fs::path& pkg_path, std::string& out_status) {
    const fs::path script = root / "tools" / "mod-tools" / "recode_mod_composer.py";
    if (!fs::exists(script)) {
        out_status = "Falta tools/mod-tools/recode_mod_composer.py";
        return false;
    }
    std::vector<std::string> args = {
        script.string(),
        "install",
        pkg_path.string(),
        "--mods-dir", (root / "mods").string(),
    };
#ifdef _WIN32
    const char* py_exe = "python";
#else
    const char* py_exe = "python3";
#endif
    int rc = dwrd::platform::spawn_and_wait(py_exe, args, root);
    if (rc != 0) {
        out_status = "Error al instalar paquete .recode";
        return false;
    }
    out_status = "Mod instalado: " + pkg_path.filename().string();
    return true;
}

} // namespace dwrd::runtime::os
