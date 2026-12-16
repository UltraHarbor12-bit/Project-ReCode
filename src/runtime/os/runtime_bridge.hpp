#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "runtime/audio/audio_config.hpp"
#include "runtime/graphics/vulkan_profile.hpp"
#include "runtime/input/input_profile.hpp"

namespace dwrd::runtime::os {

constexpr const char* kTitleIdHex = "00040000000afc00";
constexpr const char* kTitleIdUpper = "00040000000AFC00";
constexpr const char* kProductCode = "CTR-P-ADJJ";
// Official Project Re:Code Discord application ("Jugando a Digimon World Re:Digitize Decode").
// Public identifier (not a secret); users can override it in Herramientas -> Discord.
constexpr const char* kDefaultDiscordAppId = "1582220675429699656";

struct RomEntry {
    std::filesystem::path path;
    std::string display_name;
    std::string variant;      // "jp", "en", "unknown"
    std::string variant_label;
    std::string program_id;
    bool valid_decode = false;
};

struct ModEntry {
    std::string id;
    std::string name;
    std::string version;
    std::string author;
    std::string type;          // "translation", "texture", "gameplay", "mod"
    std::string language;      // "es", "en", "jp", ""
    std::vector<std::string> compatible_roms;
    int priority = 50;
    std::string description;
    std::filesystem::path dir_path;
    bool enabled = false;
};

struct LauncherConfig {
    std::string selected_rom;
    std::vector<std::string> extra_roms;
    std::vector<std::string> enabled_mods;
    bool fullscreen = false;
    bool discord_enabled = true;      // Discord Rich Presence (needs discord_app_id)
    std::string discord_app_id = kDefaultDiscordAppId;  // Application ID (discord.com/developers)
    std::string ui_language = "auto";  // launcher language: "auto" (Windows display language), "es", "en", "ja"
};

struct PortableMeta {
    bool found = false;
    bool direct_launch = false; // true = portable sin launcher; false = con launcher
    std::string rom_rel;
    std::string rom_variant;
    std::string recompiled_rel;
    std::string runtime_rel;
    std::vector<std::string> enabled_mods;
};

struct LaunchOptions {
    std::filesystem::path project_root;
    std::filesystem::path rom_path;
    std::string rom_variant = "en";
    std::filesystem::path recompiled_lib_path;
    std::filesystem::path runtime_exe_path;
    std::filesystem::path data_dir;
    graphics::GraphicsProfile gfx;
    audio::AudioProfile audio;
    input::InputProfile input;
    std::vector<std::string> enabled_mods;
    bool fullscreen = false;
    bool interpreter_only = false;
    bool profile = false;
    bool force_sync_settings = false;
    bool explicit_scale = false;
    int headless_frames = 0;
    std::string ui_language = "auto";
};

std::filesystem::path detect_default_rom(const std::filesystem::path& root);
std::filesystem::path detect_default_recompiled_lib(const std::filesystem::path& root);
std::filesystem::path select_recompiled_lib_for_rom(const std::filesystem::path& root, const std::string& variant);
std::filesystem::path detect_default_zakuro_exe(const std::filesystem::path& root);

RomEntry inspect_rom_file(const std::filesystem::path& rom_path);
std::vector<RomEntry> scan_available_roms(const std::filesystem::path& root,
                                          const std::vector<std::string>& extra_paths);
std::vector<ModEntry> scan_installed_mods(const std::filesystem::path& mods_dir,
                                          const std::vector<std::string>& enabled_ids);

LauncherConfig load_launcher_config(const std::filesystem::path& data_dir);
bool save_launcher_config(const std::filesystem::path& data_dir, const LauncherConfig& cfg);
PortableMeta load_portable_meta(const std::filesystem::path& root);

bool load_existing_zakuro_settings(LaunchOptions& opts);
bool write_optimized_zakuro_settings(const LaunchOptions& opts, bool& out_written, std::string& out_error);
std::vector<std::string> build_runtime_arguments(const LaunchOptions& opts);

bool stage_enabled_mods(const LaunchOptions& opts, std::string& out_status);

// Discord Rich Presence: "jp" (JP ROM), "es" (EN ROM + Spanish translation mod) or "en"
std::string presence_language(const LaunchOptions& opts, const std::vector<ModEntry>& mods);
// writes <data>/discord_presence.toml, read by the runtime (zakuro/src/discord.rs)
bool write_discord_presence_config(const LaunchOptions& opts, const LauncherConfig& cfg,
                                   const std::vector<ModEntry>& mods);
bool install_recode_mod_package(const std::filesystem::path& root,
                                const std::filesystem::path& pkg_path,
                                std::string& out_status);

} // namespace dwrd::runtime::os
