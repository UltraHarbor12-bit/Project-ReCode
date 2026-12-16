#pragma once

#include <filesystem>
#include <string>
#include <vector>

namespace dwrd::platform {

std::filesystem::path get_executable_dir();
int spawn_and_wait(const std::filesystem::path& exe,
                   const std::vector<std::string>& args,
                   const std::filesystem::path& working_dir);
int spawn_in_new_console(const std::filesystem::path& exe,
                         const std::vector<std::string>& args,
                         const std::filesystem::path& working_dir);

} // namespace dwrd::platform
