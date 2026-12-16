#pragma once

#include <cstdint>
#include <string>

namespace dwrd::runtime::graphics {

enum class Backend {
    Vulkan,
    OpenGL,
    Software
};

enum class ScreenLayoutMode {
    MergedHud,   // Pantalla unica PC: superior 100% + inferior fundida como HUD translucido clicable
    MergedFocus, // Pantalla unica PC: superior 100% + inferior expandida centrada para menus (F2 / R3)
    TopOnly,     // Solo pantalla superior (F3 / L3 para cinematicas limpias)
    LargeTop,    // Principal grande + tactil pequena al lado
    SideBySide,  // Lado a lado
    Stacked      // Clasico 3DS arriba/abajo
};

struct HardwareGpuInfo {
    bool vulkan_available = false;
    uint32_t vulkan_major = 0;
    uint32_t vulkan_minor = 0;
    uint32_t vulkan_patch = 0;
    uint64_t total_ram_mb = 0;
    bool low_memory_mode = true;
};

struct GraphicsProfile {
    Backend backend = Backend::Vulkan;
    bool hardware_rasterizer = true;
    uint32_t internal_resolution_scale = 2;  // 1x = 240p, 2x = 480p, 3x = 720p, 4x = 960p (en vivo via F4)
    uint32_t window_scale = 2;
    ScreenLayoutMode layout = ScreenLayoutMode::MergedHud;
    bool frame_interpolation = false;        // Opcional: interpolacion 30->60 FPS
    bool texture_packs = false;              // Desactivado por defecto en 4 GB RAM
    bool show_fps = true;
    std::string filter = "smooth";
    std::string top_shape = "wide16x9";      // 16:9 pantalla completa sin franjas negras
    std::string hud_corner = "middle_right"; // Centro derecha para menus/combate (debajo de zona y sobre barras)
    std::string hud_crop = "custom_pc";      // HUD Custom PC: sin bloque 3DS en exploracion + mini-radar + barra rapida 1-5
    float hud_scale = 0.35f;                 // 35% nitido para combate y menus del Digivice
    float hud_opacity = 0.92f;
    bool hud_minimap = true;                 // Mini-radar compacto en exploracion (configurable con F4)
    bool hud_pc_bar = true;                  // Barra rapida nativa PC abajo-izquierda (1-5)
    bool hud_hide_blue_bg = true;            // Auto-oculta tactil vacia en dialogos sin manchar iconos
};

HardwareGpuInfo probe_host_hardware();
GraphicsProfile build_recommended_profile(const HardwareGpuInfo& hw);
const char* backend_to_zakuro_str(Backend backend);
const char* layout_to_zakuro_str(ScreenLayoutMode layout);

} // namespace dwrd::runtime::graphics
