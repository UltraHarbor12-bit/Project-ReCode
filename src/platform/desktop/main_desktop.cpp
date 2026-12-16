#include <filesystem>
#include <iostream>
#include <string>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include "platform/desktop/launcher_gui.hpp"
#endif

#include "platform/desktop/platform_desktop.hpp"
#include "runtime/audio/audio_config.hpp"
#include "runtime/graphics/vulkan_profile.hpp"
#include "runtime/input/input_profile.hpp"
#include "runtime/os/runtime_bridge.hpp"

namespace fs = std::filesystem;

namespace {

fs::path locate_project_root() {
    fs::path cur = dwrd::platform::get_executable_dir();
    if (fs::exists(cur / "portable.json")) {
        return cur;
    }
    for (int i = 0; i < 6; ++i) {
        if (fs::exists(cur / "CMakeLists.txt") || fs::exists(cur / "portable.json")) {
            return cur;
        }
        if (!cur.has_parent_path() || cur == cur.parent_path()) break;
        cur = cur.parent_path();
    }
    return fs::current_path();
}

void print_usage() {
    std::cout
        << "Project Re:Code — Digimon World Re:Digitize Decode PC Port\n"
        << "Uso: ProjectReCode [opciones]\n"
        << "Sin argumentos: abre el Launcher grafico Digivice de Project Re:Code.\n\n"
        << "Opciones:\n"
        << "  --launcher             Abrir el Launcher grafico de Project Re:Code\n"
        << "  --save-editor          Abrir el Save Editor grafico de Project Re:Code\n"
        << "  --play                 Lanzar directamente el juego sin abrir la ventana del Launcher\n"
        << "  --rom <ruta>           Ruta a la ROM .3ds/.cxi descifrada (JP Original o EN)\n"
        << "  --recompiled <ruta>    Ruta a la DLL recompilada (00040000000afc00.dll)\n"
        << "  --scale <1|2|3|4>      Escala de resolucion interna (cambiable en vivo con F4)\n"
        << "  --aspect <16:9|5:3>    Relacion de aspecto (defecto: 16:9; en vivo con F4)\n"
        << "  --layout <modo>        merged_hud | merged_focus | top_only | large_top | side_by_side | stacked\n"
        << "  --hud <modo>           custom_pc | smart_full | widgets_split | minimap_only | orders_bar\n"
        << "  --reset-config         Restablecer settings.toml al perfil optimizado PC\n"
        << "  --renderer <api>       vulkan | opengl | software (defecto: vulkan)\n"
        << "  --fullscreen           Iniciar en pantalla completa\n"
        << "  --mute                 Desactivar audio\n"
        << "  --interpreter          Forzar interprete (solo depuracion)\n"
        << "  --headless <frames>    Ejecutar sin ventana N frames y reportar estadisticas\n"
        << "  --profile              Mostrar perfilado al terminar\n"
        << "  --check-env            Verificar hardware, Vulkan, ROMs, mods y rutas sin lanzar el juego\n"
        << "  -h, --help             Mostrar esta ayuda\n";
}

} // namespace

int main(int argc, char** argv) {
    using namespace dwrd::runtime;

    const fs::path root = locate_project_root();
    const graphics::HardwareGpuInfo hw = graphics::probe_host_hardware();
    const input::InputStatus input_hw = input::probe_connected_inputs();

    os::LaunchOptions opts{};
    opts.project_root = root;
    opts.data_dir = root / "data";
    opts.runtime_exe_path = os::detect_default_zakuro_exe(root);
    opts.gfx = graphics::build_recommended_profile(hw);
    opts.audio = audio::default_audio_profile();
    opts.input = input::default_pc_input_profile();

    // Load portable.json (if exported as Portable Direct or Launcher Edition) + launcher_config.json
    const auto portable = os::load_portable_meta(root);
    const auto saved_cfg = os::load_launcher_config(opts.data_dir);

    auto resolve_rel = [&](const std::string& p) -> fs::path {
        if (p.empty()) return {};
        fs::path fp(p);
        if (fp.is_relative() && fs::exists(root / fp)) return root / fp;
        return fp;
    };

    if (portable.found && !portable.runtime_rel.empty()) {
        fs::path p_rt = resolve_rel(portable.runtime_rel);
        if (fs::exists(p_rt)) opts.runtime_exe_path = p_rt;
    }

    fs::path saved_rom = resolve_rel(saved_cfg.selected_rom);
    fs::path port_rom = resolve_rel(portable.rom_rel);
    if (!saved_rom.empty() && fs::exists(saved_rom)) {
        opts.rom_path = saved_rom;
    } else if (!port_rom.empty() && fs::exists(port_rom)) {
        opts.rom_path = port_rom;
    } else {
        opts.rom_path = os::detect_default_rom(root);
    }
    opts.enabled_mods = !saved_cfg.enabled_mods.empty() ? saved_cfg.enabled_mods : portable.enabled_mods;
    opts.fullscreen = saved_cfg.fullscreen;

    bool check_only = false;
    bool open_save_editor = false;
    // In Portable Direct mode (`portable.json` mode="direct"), double-clicking launches STRAIGHT into the game!
    bool open_launcher = (argc == 1) && !(portable.found && portable.direct_launch);
    bool explicit_recompiled = false;

    for (int i = 1; i < argc; ++i) {
        std::string arg = argv[i];
        auto need_val = [&](const char* flag) -> std::string {
            if (i + 1 >= argc) {
                std::cerr << "Falta valor para " << flag << "\n";
                std::exit(2);
            }
            return argv[++i];
        };

        if (arg == "-h" || arg == "--help") {
            print_usage();
            return 0;
        } else if (arg == "--launcher") {
            open_launcher = true;
        } else if (arg == "--save-editor") {
            open_save_editor = true;
            open_launcher = false;
        } else if (arg == "--play") {
            open_launcher = false;
        } else if (arg == "--rom") {
            opts.rom_path = need_val("--rom");
            open_launcher = false;
        } else if (arg == "--recompiled") {
            opts.recompiled_lib_path = need_val("--recompiled");
            explicit_recompiled = true;
        } else if (arg == "--scale") {
            int s = std::stoi(need_val("--scale"));
            if (s < 1) s = 1;
            if (s > 4) s = 4;
            opts.gfx.internal_resolution_scale = static_cast<uint32_t>(s);
            opts.gfx.window_scale = static_cast<uint32_t>(s);
            opts.explicit_scale = true;
            opts.force_sync_settings = true;
        } else if (arg == "--aspect") {
            std::string a = need_val("--aspect");
            if (a == "16:9" || a == "wide16x9") opts.gfx.top_shape = "wide16x9";
            else if (a == "21:9" || a == "wide21x9") opts.gfx.top_shape = "wide21x9";
            else if (a == "5:3" || a == "console") opts.gfx.top_shape = "console";
            else {
                std::cerr << "Aspecto invalido: " << a << "\n";
                return 2;
            }
            opts.force_sync_settings = true;
        } else if (arg == "--hud") {
            std::string h = need_val("--hud");
            if (h == "custom_pc" || h == "smart_full" || h == "widgets_split" || h == "minimap_only" || h == "orders_bar") {
                opts.gfx.hud_crop = h;
                opts.force_sync_settings = true;
            } else {
                std::cerr << "Modo HUD invalido: " << h << "\n";
                return 2;
            }
        } else if (arg == "--reset-config") {
            opts.force_sync_settings = true;
        } else if (arg == "--layout") {
            std::string l = need_val("--layout");
            if (l == "merged_hud") opts.gfx.layout = graphics::ScreenLayoutMode::MergedHud;
            else if (l == "merged_focus") opts.gfx.layout = graphics::ScreenLayoutMode::MergedFocus;
            else if (l == "top_only") opts.gfx.layout = graphics::ScreenLayoutMode::TopOnly;
            else if (l == "large_top") opts.gfx.layout = graphics::ScreenLayoutMode::LargeTop;
            else if (l == "side_by_side") opts.gfx.layout = graphics::ScreenLayoutMode::SideBySide;
            else if (l == "stacked") opts.gfx.layout = graphics::ScreenLayoutMode::Stacked;
            else {
                std::cerr << "Layout invalido: " << l << "\n";
                return 2;
            }
            opts.force_sync_settings = true;
        } else if (arg == "--renderer") {
            std::string r = need_val("--renderer");
            if (r == "vulkan") {
                opts.gfx.backend = graphics::Backend::Vulkan;
                opts.gfx.hardware_rasterizer = true;
            } else if (r == "opengl" || r == "gl") {
                opts.gfx.backend = graphics::Backend::OpenGL;
                opts.gfx.hardware_rasterizer = false;
            } else if (r == "software") {
                opts.gfx.backend = graphics::Backend::Software;
                opts.gfx.hardware_rasterizer = false;
            } else {
                std::cerr << "Renderer invalido: " << r << "\n";
                return 2;
            }
        } else if (arg == "--fullscreen") {
            opts.fullscreen = true;
        } else if (arg == "--mute") {
            opts.audio.mute = true;
        } else if (arg == "--interpreter") {
            opts.interpreter_only = true;
        } else if (arg == "--profile") {
            opts.profile = true;
        } else if (arg == "--headless") {
            opts.headless_frames = std::stoi(need_val("--headless"));
            open_launcher = false;
        } else if (arg == "--check-env") {
            check_only = true;
            open_launcher = false;
        } else {
            std::cerr << "Argumento desconocido: " << arg << "\n";
            return 2;
        }
    }

    if (!opts.rom_path.empty() && fs::exists(opts.rom_path)) {
        const auto info = os::inspect_rom_file(opts.rom_path);
        opts.rom_variant = info.variant;
    }
    if (!explicit_recompiled) {
        opts.recompiled_lib_path = os::select_recompiled_lib_for_rom(root, opts.rom_variant);
    }

    if (open_save_editor) {
        if (!fs::exists(opts.runtime_exe_path)) {
            std::cerr << "[ERROR] Runtime Zakuro no encontrado en " << opts.runtime_exe_path.string() << "\n";
            return 1;
        }
        return dwrd::platform::spawn_and_wait(
            opts.runtime_exe_path,
            { "--save-editor", "--data", opts.data_dir.string() },
            opts.project_root);
    }

#ifdef _WIN32
    if (open_launcher) {
        // Hide auto-created console window when double-clicked from Windows Explorer
        DWORD pids[2] = {};
        if (GetConsoleProcessList(pids, 2) == 1) {
            if (HWND con = GetConsoleWindow()) {
                ShowWindow(con, SW_HIDE);
            }
        }
        return dwrd::platform::run_project_recode_launcher(opts, hw, input_hw);
    }
    // Also hide auto-created console when double-clicking a Portable Direct build!
    if (portable.found && portable.direct_launch && argc == 1) {
        DWORD pids[2] = {};
        if (GetConsoleProcessList(pids, 2) == 1) {
            if (HWND con = GetConsoleWindow()) {
                ShowWindow(con, SW_HIDE);
            }
        }
    }
#else
    if (open_launcher && fs::exists(opts.runtime_exe_path)) {
        // Launch the cross-platform Digivice egui Launcher built directly into the Zakuro runtime!
        return dwrd::platform::spawn_and_wait(
            opts.runtime_exe_path,
            { "--launcher", "--data", opts.data_dir.string() },
            opts.project_root);
    }
#endif

    std::cout << "=== Project Re:Code — Digimon World Re:Digitize Decode PC ===\n";
    std::cout << "RAM Total       : " << hw.total_ram_mb << " MB"
              << (hw.low_memory_mode ? " [Perfil Bajo Consumo 4GB]\n" : "\n");
    std::cout << "Vulkan Host     : "
              << (hw.vulkan_available
                      ? (std::to_string(hw.vulkan_major) + "." + std::to_string(hw.vulkan_minor) + "." + std::to_string(hw.vulkan_patch))
                      : std::string("No detectado"))
              << "\n";
    std::cout << "Mandos XInput   : " << input_hw.connected_gamepads << " (Mouse tactil activo)\n";
    std::cout << "ROM             : " << (opts.rom_path.empty() ? "(no encontrada)" : opts.rom_path.string())
              << " [" << opts.rom_variant << "]\n";
    std::cout << "Mods Activos    : " << opts.enabled_mods.size() << "\n";
    std::cout << "DLL Recompilada : " << opts.recompiled_lib_path.string()
              << (fs::exists(opts.recompiled_lib_path) ? " [OK]\n" : " [NO COMPILADA]\n");
    std::cout << "Runtime Zakuro  : " << opts.runtime_exe_path.string()
              << (fs::exists(opts.runtime_exe_path) ? " [OK]\n" : " [NO INSTALADO]\n");

    std::string err;
    bool written = false;
    if (!os::write_optimized_zakuro_settings(opts, written, err)) {
        std::cerr << "[WARN] " << err << "\n";
    } else if (written) {
        std::cout << "Config Zakuro   : settings.toml actualizado (16:9 + HUD Custom PC)\n";
    } else {
        std::cout << "Config Zakuro   : conservando tus ajustes guardados (usa F4 en juego o --reset-config)\n";
    }

    if (check_only) {
        return 0;
    }

    if (opts.rom_path.empty() || !fs::exists(opts.rom_path)) {
        std::cerr << "[ERROR] No se encontro la ROM .3ds descifrada. Usa --rom <ruta> o abre --launcher.\n";
        return 1;
    }
    if (!fs::exists(opts.runtime_exe_path)) {
        std::cerr << "[ERROR] Runtime Zakuro no encontrado en " << opts.runtime_exe_path.string() << "\n";
        return 1;
    }

    std::error_code ec;
    fs::create_directories(opts.data_dir, ec);

    std::string mod_status;
    if (!os::stage_enabled_mods(opts, mod_status)) {
        std::cerr << "[WARN] " << mod_status << "\n";
    }

    const auto runtime_args = os::build_runtime_arguments(opts);
    std::cout << "\nLanzando Project Re:Code con codigo recompilado...\n";
    return dwrd::platform::spawn_and_wait(opts.runtime_exe_path, runtime_args, opts.project_root);
}
