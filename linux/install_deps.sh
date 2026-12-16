#!/usr/bin/env bash
# Project Re:Code — Automatic Linux Dependency Installer
# Supports Ubuntu/Debian, Arch/SteamOS, Fedora/Nobara, and openSUSE.
set -euo pipefail

echo "================================================================"
echo "  Project Re:Code — Instalador de Dependencias para Linux"
echo "================================================================"

if command -v apt-get >/dev/null 2>&1; then
    echo "[1/2] Detectado Debian / Ubuntu / Mint / Pop!_OS (apt-get)..."
    sudo apt-get update
    sudo apt-get install -y \
        build-essential clang cmake ninja-build pkg-config python3 curl git \
        libvulkan-dev vulkan-tools \
        libasound2-dev libudev-dev libdbus-1-dev \
        libwayland-dev libxkbcommon-dev \
        libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
        libegl1-mesa-dev libgl1-mesa-dev \
        libv4l-dev libclang-dev
elif command -v pacman >/dev/null 2>&1; then
    echo "[1/2] Detectado Arch / Manjaro / EndeavourOS / SteamOS (pacman)..."
    sudo pacman -S --needed --noconfirm \
        base-devel clang cmake ninja pkgconf python curl git \
        vulkan-headers vulkan-icd-loader vulkan-tools \
        alsa-lib systemd-libs dbus \
        wayland libxkbcommon \
        libx11 libxcursor libxrandr libxi \
        mesa v4l-utils
elif command -v dnf >/dev/null 2>&1; then
    echo "[1/2] Detectado Fedora / Nobara / Bazzite (dnf)..."
    sudo dnf install -y \
        gcc gcc-c++ clang cmake ninja-build pkgconf-pkg-config python3 curl git \
        vulkan-loader-devel vulkan-headers vulkan-tools \
        alsa-lib-devel systemd-devel dbus-devel \
        wayland-devel libxkbcommon-devel \
        libX11-devel libXcursor-devel libXrandr-devel libXi-devel \
        mesa-libEGL-devel mesa-libGL-devel libv4l-devel
elif command -v zypper >/dev/null 2>&1; then
    echo "[1/2] Detectado openSUSE (zypper)..."
    sudo zypper install -y \
        gcc gcc-c++ clang cmake ninja pkg-config python3 curl git \
        vulkan-devel vulkan-tools \
        alsa-devel libudev-devel dbus-1-devel \
        wayland-devel libxkbcommon-devel \
        libX11-devel libXcursor-devel libXrandr-devel libXi-devel \
        Mesa-libEGL-devel Mesa-libGL-devel libv4l-devel
else
    echo "[WARN] Gestor de paquetes no reconocido."
    echo "Instala manualmente: clang/gcc, cmake, ninja, pkg-config, python3, vulkan, alsa, udev, wayland, x11, egl, v4l2."
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo "[2/2] Instalando toolchain de Rust (rustup)..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    # shellcheck disable=SC1091
    source "$HOME/.cargo/env"
else
    echo "[2/2] Rust detectado: $(rustc --version)"
fi

echo ""
echo "[OK] Dependencias listas. Ahora ejecuta:"
echo "     ./linux/build_linux.sh"
