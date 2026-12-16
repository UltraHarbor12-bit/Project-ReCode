#include "runtime/graphics/vulkan_profile.hpp"

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#elif defined(__linux__)
#include <dlfcn.h>
#include <fstream>
#include <string>
#endif

namespace dwrd::runtime::graphics {

namespace {
using PFN_vkEnumerateInstanceVersion = int (*)(uint32_t*);
}

HardwareGpuInfo probe_host_hardware() {
    HardwareGpuInfo info{};

#ifdef _WIN32
    MEMORYSTATUSEX mem{};
    mem.dwLength = sizeof(mem);
    if (GlobalMemoryStatusEx(&mem)) {
        info.total_ram_mb = static_cast<uint64_t>(mem.ullTotalPhys / (1024ULL * 1024ULL));
        info.low_memory_mode = info.total_ram_mb <= 6144;
    }

#if DWRD_HAS_VULKAN
    // Dynamically probe vulkan-1.dll without hard-linking Vulkan SDK
    HMODULE vk = LoadLibraryA("vulkan-1.dll");
    if (vk != nullptr) {
        auto enum_ver = reinterpret_cast<PFN_vkEnumerateInstanceVersion>(
            reinterpret_cast<void*>(GetProcAddress(vk, "vkEnumerateInstanceVersion")));
        if (enum_ver != nullptr) {
            uint32_t api_ver = 0;
            if (enum_ver(&api_ver) == 0) {
                info.vulkan_available = true;
                info.vulkan_major = (api_ver >> 22) & 0x7FU;
                info.vulkan_minor = (api_ver >> 12) & 0x3FFU;
                info.vulkan_patch = api_ver & 0xFFFU;
            }
        } else {
            // Vulkan 1.0 loader present
            info.vulkan_available = true;
            info.vulkan_major = 1;
            info.vulkan_minor = 0;
        }
        FreeLibrary(vk);
    }
#endif
#elif defined(__linux__)
    // Read real physical RAM from /proc/meminfo
    if (std::ifstream meminfo("/proc/meminfo"); meminfo) {
        std::string key;
        uint64_t kb = 0;
        std::string unit;
        while (meminfo >> key >> kb >> unit) {
            if (key == "MemTotal:") {
                info.total_ram_mb = kb / 1024ULL;
                info.low_memory_mode = info.total_ram_mb > 0 && info.total_ram_mb <= 6144;
                break;
            }
        }
    }

#if DWRD_HAS_VULKAN
    // Dynamically probe libvulkan.so.1 without hard-linking Vulkan loader
    void* vk = dlopen("libvulkan.so.1", RTLD_LAZY | RTLD_LOCAL);
    if (!vk) {
        vk = dlopen("libvulkan.so", RTLD_LAZY | RTLD_LOCAL);
    }
    if (vk != nullptr) {
        auto enum_ver = reinterpret_cast<PFN_vkEnumerateInstanceVersion>(
            dlsym(vk, "vkEnumerateInstanceVersion"));
        if (enum_ver != nullptr) {
            uint32_t api_ver = 0;
            if (enum_ver(&api_ver) == 0) {
                info.vulkan_available = true;
                info.vulkan_major = (api_ver >> 22) & 0x7FU;
                info.vulkan_minor = (api_ver >> 12) & 0x3FFU;
                info.vulkan_patch = api_ver & 0xFFFU;
            }
        } else {
            info.vulkan_available = true;
            info.vulkan_major = 1;
            info.vulkan_minor = 0;
        }
        dlclose(vk);
    }
#endif
#else
    info.vulkan_available = true;
    info.vulkan_major = 1;
    info.vulkan_minor = 3;
    info.low_memory_mode = false;
#endif

    return info;
}

GraphicsProfile build_recommended_profile(const HardwareGpuInfo& hw) {
    GraphicsProfile p{};
    p.backend = hw.vulkan_available ? Backend::Vulkan : Backend::OpenGL;
    p.hardware_rasterizer = hw.vulkan_available;

    // Equilibrado para Intel N100 + 4 GB RAM compartida:
    // 2x en Vulkan (800x480) mantiene consumo bajo de VRAM compartida sin stutter.
    if (hw.low_memory_mode) {
        p.internal_resolution_scale = hw.vulkan_available ? 2 : 1;
        p.window_scale = 2;
        p.texture_packs = false;
    } else {
        p.internal_resolution_scale = 3;
        p.window_scale = 3;
        p.texture_packs = true;
    }

    p.layout = ScreenLayoutMode::MergedHud;
    p.frame_interpolation = false;
    p.show_fps = true;
    return p;
}

const char* backend_to_zakuro_str(Backend backend) {
    switch (backend) {
        case Backend::Vulkan:   return "vulkan";
        case Backend::OpenGL:   return "opengl";
        case Backend::Software: return "software";
    }
    return "vulkan";
}

const char* layout_to_zakuro_str(ScreenLayoutMode layout) {
    switch (layout) {
        case ScreenLayoutMode::MergedHud:   return "merged_hud";
        case ScreenLayoutMode::MergedFocus: return "merged_focus";
        case ScreenLayoutMode::TopOnly:     return "top_only";
        case ScreenLayoutMode::LargeTop:    return "large_top";
        case ScreenLayoutMode::SideBySide:  return "side_by_side";
        case ScreenLayoutMode::Stacked:     return "stacked";
    }
    return "merged_hud";
}

} // namespace dwrd::runtime::graphics
