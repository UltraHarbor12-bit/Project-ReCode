#include "platform/desktop/platform_desktop.hpp"

#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include <iostream>
#include <sstream>

namespace dwrd::platform {

namespace fs = std::filesystem;

namespace {

std::string quote_win32_arg(const std::string& arg) {
    if (arg.empty()) return "\"\"";
    if (arg.find_first_of(" \t\n\v\"") == std::string::npos) {
        return arg;
    }
    std::string out = "\"";
    size_t backslashes = 0;
    for (char ch : arg) {
        if (ch == '\\') {
            ++backslashes;
        } else if (ch == '"') {
            out.append(backslashes * 2 + 1, '\\');
            out.push_back('"');
            backslashes = 0;
        } else {
            out.append(backslashes, '\\');
            backslashes = 0;
            out.push_back(ch);
        }
    }
    out.append(backslashes * 2, '\\');
    out.push_back('"');
    return out;
}

} // namespace

fs::path get_executable_dir() {
    char buffer[MAX_PATH] = {};
    DWORD len = GetModuleFileNameA(nullptr, buffer, MAX_PATH);
    if (len == 0 || len >= MAX_PATH) {
        return fs::current_path();
    }
    return fs::path(buffer).parent_path();
}

int spawn_and_wait(const fs::path& exe,
                   const std::vector<std::string>& args,
                   const fs::path& working_dir) {
    std::ostringstream cmd;
    cmd << quote_win32_arg(exe.string());
    for (const auto& a : args) {
        cmd << ' ' << quote_win32_arg(a);
    }

    std::string cmdline = cmd.str();
    std::string workdir = working_dir.empty() ? std::string() : working_dir.string();

    STARTUPINFOA si{};
    si.cb = sizeof(si);
    PROCESS_INFORMATION pi{};

    const bool has_dir = exe.has_parent_path();
    const std::string exe_str = exe.string();
    BOOL ok = CreateProcessA(
        has_dir ? exe_str.c_str() : nullptr,
        cmdline.data(),
        nullptr,
        nullptr,
        TRUE,
        0,
        nullptr,
        workdir.empty() ? nullptr : workdir.c_str(),
        &si,
        &pi);

    if (!ok) {
        std::cerr << "[platform/win32] CreateProcessA failed (error " << GetLastError()
                  << ") for: " << exe.string() << "\n";
        return 1;
    }

    WaitForSingleObject(pi.hProcess, INFINITE);
    DWORD exit_code = 0;
    GetExitCodeProcess(pi.hProcess, &exit_code);
    CloseHandle(pi.hThread);
    CloseHandle(pi.hProcess);
    return static_cast<int>(exit_code);
}

int spawn_in_new_console(const fs::path& exe,
                         const std::vector<std::string>& args,
                         const fs::path& working_dir) {
    std::ostringstream cmd;
    cmd << quote_win32_arg(exe.string());
    for (const auto& a : args) {
        cmd << ' ' << quote_win32_arg(a);
    }

    std::string cmdline = cmd.str();
    std::string workdir = working_dir.empty() ? std::string() : working_dir.string();

    STARTUPINFOA si{};
    si.cb = sizeof(si);
    PROCESS_INFORMATION pi{};

    const bool has_dir = exe.has_parent_path();
    const std::string exe_str = exe.string();
    BOOL ok = CreateProcessA(
        has_dir ? exe_str.c_str() : nullptr,
        cmdline.data(),
        nullptr,
        nullptr,
        FALSE,
        CREATE_NEW_CONSOLE,
        nullptr,
        workdir.empty() ? nullptr : workdir.c_str(),
        &si,
        &pi);

    if (!ok) {
        return 1;
    }

    WaitForSingleObject(pi.hProcess, INFINITE);
    DWORD exit_code = 0;
    GetExitCodeProcess(pi.hProcess, &exit_code);
    CloseHandle(pi.hThread);
    CloseHandle(pi.hProcess);
    return static_cast<int>(exit_code);
}

} // namespace dwrd::platform
