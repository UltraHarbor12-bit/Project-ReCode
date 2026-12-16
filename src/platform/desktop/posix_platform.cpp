#include "platform/desktop/platform_desktop.hpp"

#include <iostream>
#include <sys/wait.h>
#include <unistd.h>

namespace dwrd::platform {

namespace fs = std::filesystem;

fs::path get_executable_dir() {
    char buf[4096] = {};
    ssize_t len = readlink("/proc/self/exe", buf, sizeof(buf) - 1);
    if (len > 0) {
        return fs::path(std::string(buf, static_cast<size_t>(len))).parent_path();
    }
    return fs::current_path();
}

int spawn_and_wait(const fs::path& exe,
                   const std::vector<std::string>& args,
                   const fs::path& working_dir) {
    pid_t pid = fork();
    if (pid < 0) {
        std::cerr << "[platform/posix] fork() failed\n";
        return 1;
    }
    if (pid == 0) {
        if (!working_dir.empty()) {
            (void)chdir(working_dir.c_str());
        }
        std::vector<char*> argv;
        std::string exe_s = exe.string();
        argv.push_back(exe_s.data());
        std::vector<std::string> copy = args;
        for (auto& a : copy) argv.push_back(a.data());
        argv.push_back(nullptr);
        execvp(exe_s.c_str(), argv.data());
        _exit(127);
    }
    int status = 0;
    waitpid(pid, &status, 0);
    return WIFEXITED(status) ? WEXITSTATUS(status) : 1;
}

} // namespace dwrd::platform
