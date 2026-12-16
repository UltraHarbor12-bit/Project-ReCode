cmake_minimum_required(VERSION 3.24)

project(project_recode
    VERSION 0.2.0
    DESCRIPTION "Project Re:Code — Static recompilation PC port & Digivice Launcher for Digimon World Re:Digitize Decode (3DS)"
    LANGUAGES C CXX
)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

# Hardware-aware build options (tuned for Intel N100 / 4 GB RAM)
option(DWRD_LOW_MEMORY_BUILD "Limit compiler memory usage (disable LTO, compact debug info)" ON)
option(DWRD_ENABLE_SDL3 "Enable SDL3 window/gamepad helper integration when available" ON)
option(DWRD_ENABLE_VULKAN "Enable Vulkan 1.4 capability probing and pipeline cache management" ON)

if(DWRD_LOW_MEMORY_BUILD)
    set(CMAKE_INTERPROCEDURAL_OPTIMIZATION OFF)
endif()

# Shared compiler flags
add_library(dwrd_build_options INTERFACE)
if(CMAKE_CXX_COMPILER_ID MATCHES "GNU|Clang")
    target_compile_options(dwrd_build_options INTERFACE
        -Wall -Wextra -Wno-unused-parameter
        $<$<CONFIG:Release>:-O2>
    )
    if(DWRD_LOW_MEMORY_BUILD AND CMAKE_CXX_COMPILER_ID STREQUAL "GNU")
        target_compile_options(dwrd_build_options INTERFACE
            --param=ggc-min-expand=20
            --param=ggc-min-heapsize=65536
        )
    endif()
endif()

# ---------------------------------------------------------------------------
# Runtime Layer (src/runtime/)
# ---------------------------------------------------------------------------
add_library(dwrd_runtime STATIC
    src/runtime/graphics/vulkan_profile.cpp
    src/runtime/audio/audio_config.cpp
    src/runtime/input/input_profile.cpp
    src/runtime/os/runtime_bridge.cpp
)

target_include_directories(dwrd_runtime PUBLIC
    ${CMAKE_CURRENT_SOURCE_DIR}/src
)

target_link_libraries(dwrd_runtime PUBLIC dwrd_build_options)

if(DWRD_ENABLE_VULKAN)
    target_compile_definitions(dwrd_runtime PUBLIC DWRD_HAS_VULKAN=1)
endif()

# Optional SDL3 discovery (local extern/third-party/SDL3 or system)
if(DWRD_ENABLE_SDL3)
    list(APPEND CMAKE_PREFIX_PATH "${CMAKE_CURRENT_SOURCE_DIR}/extern/third-party/SDL3")
    find_package(SDL3 QUIET)
    if(SDL3_FOUND)
        message(STATUS "SDL3 found: enabling native SDL3 gamepad & display integration")
        target_link_libraries(dwrd_runtime PUBLIC SDL3::SDL3)
        target_compile_definitions(dwrd_runtime PUBLIC DWRD_HAS_SDL3=1)
    else()
        message(STATUS "SDL3 CMake package not installed; using lightweight Win32/XInput + Zakuro backend bridge")
        target_compile_definitions(dwrd_runtime PUBLIC DWRD_HAS_SDL3=0)
    endif()
endif()

# ---------------------------------------------------------------------------
# Platform Layer (src/platform/) — Project Re:Code Executable + Agumon Icon
# ---------------------------------------------------------------------------
if(WIN32)
    set(PROJECT_RECODE_ICON_SRC "")
    if(EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/assets/icons/project-recode.ico")
        set(PROJECT_RECODE_RC_OBJ "${CMAKE_CURRENT_BINARY_DIR}/project_recode_res.o")
        if(MINGW)
            find_program(WINDRES_EXECUTABLE windres REQUIRED)
            add_custom_command(
                OUTPUT "${PROJECT_RECODE_RC_OBJ}"
                COMMAND "${WINDRES_EXECUTABLE}"
                    --use-temp-file
                    -O coff
                    -i "${CMAKE_CURRENT_SOURCE_DIR}/src/platform/desktop/project_recode.rc"
                    -o "${PROJECT_RECODE_RC_OBJ}"
                DEPENDS
                    "${CMAKE_CURRENT_SOURCE_DIR}/src/platform/desktop/project_recode.rc"
                    "${CMAKE_CURRENT_SOURCE_DIR}/assets/icons/project-recode.ico"
                WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}/src/platform/desktop"
                COMMENT "Embedding Project Re:Code 3DS Agumon icon resource"
            )
            set(PROJECT_RECODE_ICON_SRC "${PROJECT_RECODE_RC_OBJ}")
        else()
            set(PROJECT_RECODE_ICON_SRC src/platform/desktop/project_recode.rc)
        endif()
    else()
        message(STATUS "assets/icons/project-recode.ico not extracted yet; building without embedded 3DS icon (run tools/asset-extractors/extract_app_icon.py on your ROM to enable)")
    endif()

    add_executable(ProjectReCode
        src/platform/desktop/main_desktop.cpp
        src/platform/desktop/win32_platform.cpp
        src/platform/desktop/launcher_gui_win32.cpp
        ${PROJECT_RECODE_ICON_SRC}
    )
    target_link_libraries(ProjectReCode PRIVATE
        dwrd_runtime
        bcrypt
        gdiplus
        comdlg32
        dwmapi
        ole32
        shell32
    )
    if(MINGW)
        target_link_options(ProjectReCode PRIVATE -static -static-libgcc -static-libstdc++)
    endif()
    # Keep digimon-decode-pc.exe synced alongside ProjectReCode.exe for backwards compatibility
    add_custom_command(TARGET ProjectReCode POST_BUILD
        COMMAND ${CMAKE_COMMAND} -E copy_if_different
            "$<TARGET_FILE:ProjectReCode>"
            "${CMAKE_BINARY_DIR}/bin/digimon-decode-pc.exe"
    )
elseif(ANDROID)
    add_library(digimon-decode-android SHARED
        src/platform/android/android_stub.cpp
    )
    target_link_libraries(digimon-decode-android PRIVATE dwrd_runtime)
else()
    add_executable(ProjectReCode
        src/platform/desktop/main_desktop.cpp
        src/platform/desktop/posix_platform.cpp
    )
    target_link_libraries(ProjectReCode PRIVATE dwrd_runtime ${CMAKE_DL_LIBS})
endif()

set_target_properties(ProjectReCode PROPERTIES
    RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin"
)
