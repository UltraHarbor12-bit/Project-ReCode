#!/usr/bin/env bash
# Project Re:Code — 1-Command Native Linux Build & Packaging Script (x86_64 / aarch64)
# Builds:
#   1) AOT Recompiled shared library (`00040000000afc00.so`)
#   2) Native Rust runtime + Cross-Platform Digivice Launcher (`zakuro`)
#   3) Native C++ host binary (`ProjectReCode`)
#   4) Self-contained portable bundle (`dist/ProjectReCode-Linux-<arch>/` + `.tar.gz`)
#   5) Optional AppImage (`dist/ProjectReCode-<arch>.AppImage`) if `appimagetool` is installed.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ARCH="$(uname -m)"
SKIP_AOT=0
BUILD_APPIMAGE=0
JOBS=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --skip-aot) SKIP_AOT=1; shift ;;
        --appimage) BUILD_APPIMAGE=1; shift ;;
        -j|--jobs) JOBS="$2"; shift 2 ;;
        -h|--help)
            echo "Uso: ./linux/build_linux.sh [--jobs N] [--skip-aot] [--appimage]"
            exit 0
            ;;
        *)
            echo "Opción desconocida: $1" >&2
            exit 2
            ;;
    esac
done

# RAM-aware default parallelism so 4-8 GB Linux PCs never OOM
if [[ "$JOBS" -le 0 ]]; then
    MEM_KB="$(awk '/MemTotal/ {print $2}' /proc/meminfo 2>/dev/null || echo 4194304)"
    NPROC="$(nproc 2>/dev/null || echo 2)"
    if [[ "$MEM_KB" -le 6800000 ]]; then
        JOBS=$(( NPROC < 2 ? NPROC : 2 ))
    elif [[ "$MEM_KB" -le 12500000 ]]; then
        JOBS=$(( NPROC < 4 ? NPROC : 4 ))
    else
        JOBS=$(( NPROC < 8 ? NPROC : 8 ))
    fi
fi

echo "================================================================"
echo "  Project Re:Code — Compilación Nativa Linux ($ARCH)"
echo "  Directorio : $ROOT_DIR"
echo "  Hilos (-j) : $JOBS"
echo "================================================================"

# Ensure cargo is on PATH if installed via rustup
if [[ -f "$HOME/.cargo/env" ]]; then
    # shellcheck disable=SC1091
    source "$HOME/.cargo/env"
fi

# 1) Compile AOT 00040000000afc00.so
if [[ "$SKIP_AOT" -eq 0 ]]; then
    echo ""
    echo "[1/4] Compilando librería AOT estática (00040000000afc00.so)..."
    python3 "$ROOT_DIR/tools/build-helpers/compile_linux_aot.py" --jobs "$JOBS"
else
    echo "[1/4] Omitiendo compilación AOT (--skip-aot)."
fi

# 2) Build Rust Zakuro runtime + Digivice Launcher
echo ""
echo "[2/4] Compilando motor Rust + Digivice Launcher (zakuro)..."
CARGO_BUILD_JOBS="$JOBS" \
CARGO_PROFILE_RELEASE_LTO=false \
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=4 \
cargo build --release \
    --manifest-path "$ROOT_DIR/extern/runtime-engine/zakuro-src/Cargo.toml" \
    --bin zakuro

ZAKURO_BIN="$ROOT_DIR/extern/runtime-engine/zakuro-src/target/release/zakuro"
if [[ ! -f "$ZAKURO_BIN" ]]; then
    echo "[ERROR] No se generó $ZAKURO_BIN" >&2
    exit 1
fi
strip --strip-unneeded "$ZAKURO_BIN" 2>/dev/null || true

# 3) Build C++ ProjectReCode host
echo ""
echo "[3/4] Compilando host C++ (ProjectReCode)..."
CMAKE_GEN="Unix Makefiles"
if command -v ninja >/dev/null 2>&1; then
    CMAKE_GEN="Ninja"
fi
cmake -S "$ROOT_DIR" -B "$ROOT_DIR/build/cmake-linux" -G "$CMAKE_GEN" -DCMAKE_BUILD_TYPE=Release
cmake --build "$ROOT_DIR/build/cmake-linux" --parallel "$JOBS"

HOST_BIN="$ROOT_DIR/build/cmake-linux/bin/ProjectReCode"
strip --strip-unneeded "$HOST_BIN" 2>/dev/null || true

# 4) Stage Portable Linux Bundle
echo ""
echo "[4/4] Empaquetando distribución portable Linux..."
BUNDLE_DIR="$ROOT_DIR/dist/ProjectReCode-Linux-$ARCH"
rm -rf "$BUNDLE_DIR"
mkdir -p "$BUNDLE_DIR/runtime" "$BUNDLE_DIR/recompiled" "$BUNDLE_DIR/mods" "$BUNDLE_DIR/roms" "$BUNDLE_DIR/data"

cp "$HOST_BIN" "$BUNDLE_DIR/ProjectReCode"
cp "$ZAKURO_BIN" "$BUNDLE_DIR/runtime/zakuro"
chmod +x "$BUNDLE_DIR/ProjectReCode" "$BUNDLE_DIR/runtime/zakuro"

if [[ -f "$ROOT_DIR/build/recompiled-linux/00040000000afc00.so" ]]; then
    cp "$ROOT_DIR/build/recompiled-linux/00040000000afc00.so" "$BUNDLE_DIR/recompiled/"
fi
if [[ -f "$ROOT_DIR/build/recompiled-linux/00040000000afc00_jp.so" ]]; then
    cp "$ROOT_DIR/build/recompiled-linux/00040000000afc00_jp.so" "$BUNDLE_DIR/recompiled/"
fi

if [[ -d "$ROOT_DIR/assets" ]]; then
    cp -r "$ROOT_DIR/assets" "$BUNDLE_DIR/assets"
fi

# Copy any pre-built .recode mods (e.g., Spanish translation) if present
if [[ -d "$ROOT_DIR/mods" ]]; then
    cp -r "$ROOT_DIR/mods/." "$BUNDLE_DIR/mods/" 2>/dev/null || true
fi

cp "$ROOT_DIR/linux/project-recode.desktop" "$BUNDLE_DIR/project-recode.desktop"
cp "$ROOT_DIR/linux/AppRun" "$BUNDLE_DIR/run.sh"
chmod +x "$BUNDLE_DIR/run.sh"

# Create portable .tar.gz archive
TAR_OUT="$ROOT_DIR/dist/ProjectReCode-Linux-$ARCH.tar.gz"
tar -czf "$TAR_OUT" -C "$ROOT_DIR/dist" "ProjectReCode-Linux-$ARCH"

echo ""
echo "================================================================"
echo "  [OK] Project Re:Code Linux compilado y empaquetado!"
echo "  Carpeta : $BUNDLE_DIR"
echo "  Archivo : $TAR_OUT"
echo "  Ejecutar: cd \"$BUNDLE_DIR\" && ./run.sh"
echo "================================================================"

# Optional AppImage packaging
if [[ "$BUILD_APPIMAGE" -eq 1 ]] || command -v appimagetool >/dev/null 2>&1; then
    if command -v appimagetool >/dev/null 2>&1; then
        echo ""
        echo "[AppImage] Generando AppImage..."
        APPDIR="$ROOT_DIR/build/ProjectReCode.AppDir"
        rm -rf "$APPDIR"
        mkdir -p "$APPDIR/usr/bin"
        cp -r "$BUNDLE_DIR/." "$APPDIR/usr/bin/"
        cp "$ROOT_DIR/linux/AppRun" "$APPDIR/AppRun"
        chmod +x "$APPDIR/AppRun"
        cp "$ROOT_DIR/linux/project-recode.desktop" "$APPDIR/project-recode.desktop"
        if [[ -f "$ROOT_DIR/assets/icons/agumon-icon.png" ]]; then
            cp "$ROOT_DIR/assets/icons/agumon-icon.png" "$APPDIR/project-recode.png"
            cp "$ROOT_DIR/assets/icons/agumon-icon.png" "$APPDIR/.DirIcon"
        fi
        ARCH="$ARCH" appimagetool "$APPDIR" "$ROOT_DIR/dist/ProjectReCode-$ARCH.AppImage"
        echo "[AppImage] OK -> $ROOT_DIR/dist/ProjectReCode-$ARCH.AppImage"
    elif [[ "$BUILD_APPIMAGE" -eq 1 ]]; then
        echo "[WARN] --appimage pedido pero 'appimagetool' no está en PATH."
    fi
fi
