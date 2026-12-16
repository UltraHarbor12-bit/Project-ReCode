#pragma once

#include "runtime/graphics/vulkan_profile.hpp"
#include "runtime/input/input_profile.hpp"
#include "runtime/os/runtime_bridge.hpp"

namespace dwrd::platform {

/// Launches the native Project Re:Code Digivice Cyber-UI graphical launcher.
/// Returns process exit code (0 on normal close).
int run_project_recode_launcher(dwrd::runtime::os::LaunchOptions& opts,
                                const dwrd::runtime::graphics::HardwareGpuInfo& hw,
                                const dwrd::runtime::input::InputStatus& input_hw);

} // namespace dwrd::platform
