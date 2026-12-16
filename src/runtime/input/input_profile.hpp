#pragma once

#include <cstdint>
#include <string>

namespace dwrd::runtime::input {

struct InputStatus {
    uint32_t connected_gamepads = 0;
    bool touch_via_mouse = true;
};

struct InputProfile {
    // Mapeo PC ergonomico (WASD = Circle Pad, Flechas = D-Pad, J/K/U/I = B/A/Y/X)
    std::string key_a = "KeyK";
    std::string key_b = "KeyJ";
    std::string key_x = "KeyI";
    std::string key_y = "KeyU";
    std::string key_l = "KeyQ";
    std::string key_r = "KeyE";
    std::string key_start = "Enter";
    std::string key_select = "Backspace";
    std::string key_up = "ArrowUp";
    std::string key_down = "ArrowDown";
    std::string key_left = "ArrowLeft";
    std::string key_right = "ArrowRight";
    std::string key_circle_up = "KeyW";
    std::string key_circle_down = "KeyS";
    std::string key_circle_left = "KeyA";
    std::string key_circle_right = "KeyD";
};

InputStatus probe_connected_inputs();
InputProfile default_pc_input_profile();

} // namespace dwrd::runtime::input
