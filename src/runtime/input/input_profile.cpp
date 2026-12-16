#include "runtime/input/input_profile.hpp"

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <xinput.h>
#elif defined(__linux__)
#include <filesystem>
#include <string>
#endif

namespace dwrd::runtime::input {

InputStatus probe_connected_inputs() {
    InputStatus status{};
    status.touch_via_mouse = true;

#ifdef _WIN32
    using PFN_XInputGetState = DWORD(WINAPI*)(DWORD, XINPUT_STATE*);
    HMODULE xinput_mod = LoadLibraryA("xinput1_4.dll");
    if (!xinput_mod) {
        xinput_mod = LoadLibraryA("xinput9_1_0.dll");
    }
    if (xinput_mod) {
        auto fn = reinterpret_cast<PFN_XInputGetState>(
            reinterpret_cast<void*>(GetProcAddress(xinput_mod, "XInputGetState")));
        if (fn) {
            for (DWORD i = 0; i < XUSER_MAX_COUNT; ++i) {
                XINPUT_STATE state{};
                if (fn(i, &state) == ERROR_SUCCESS) {
                    status.connected_gamepads++;
                }
            }
        }
        FreeLibrary(xinput_mod);
    }
#elif defined(__linux__)
    // Probe connected Linux evdev/joystick gamepads (/dev/input/js0..js7)
    for (int i = 0; i < 8; ++i) {
        std::error_code ec;
        if (std::filesystem::exists("/dev/input/js" + std::to_string(i), ec)) {
            status.connected_gamepads++;
        }
    }
#endif

    return status;
}

InputProfile default_pc_input_profile() {
    return InputProfile{};
}

} // namespace dwrd::runtime::input
