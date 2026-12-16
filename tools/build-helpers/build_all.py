#!/usr/bin/env python3
"""
Configure and build the C++20 PC runtime launcher using CMake + Ninja
with memory-safe parallelism (-j2) tuned for Intel N100 / 4 GB RAM.
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path


def _is_posix_layer_cmake(path: str) -> bool:
    """MSYS2/Cygwin 'usr/bin' cmake builds do not understand C:\\ paths (devkitPro ships one)."""
    low = path.replace("/", "\\").lower()
    return any(tag in low for tag in ("\\msys2\\usr\\bin", "\\msys64\\usr\\bin", "\\cygwin", "\\git\\usr\\bin"))


def find_native_cmake(build_dir: Path) -> str | None:
    candidates: list[str] = []
    # 1) the CMake that configured this build tree before (keeps the same toolchain)
    cache = build_dir / "CMakeCache.txt"
    if cache.is_file():
        for line in cache.read_text(encoding="utf-8", errors="replace").splitlines():
            if line.startswith("CMAKE_COMMAND:INTERNAL="):
                candidates.append(line.split("=", 1)[1].strip())
    # 2) every cmake on PATH
    for d in os.environ.get("PATH", "").split(os.pathsep):
        exe = Path(d) / "cmake.exe"
        if exe.is_file():
            candidates.append(str(exe))
    # 3) well-known install locations
    local = Path(os.environ.get("LOCALAPPDATA", ""))
    candidates += [str(p) for p in (local / "Microsoft" / "WinGet" / "Packages").glob("BrechtSanders.WinLibs*/mingw64/bin/cmake.exe")]
    candidates += [
        r"C:\Program Files\CMake\bin\cmake.exe",
        r"C:\devkitPro\msys2\mingw64\bin\cmake.exe",
        r"C:\msys64\ucrt64\bin\cmake.exe",
        r"C:\msys64\mingw64\bin\cmake.exe",
    ]
    for c in candidates:
        if c and Path(c).is_file() and not _is_posix_layer_cmake(c):
            return c
    return None


def main() -> int:
    parser = argparse.ArgumentParser(description="Build digimon-decode-pc via CMake + Ninja.")
    parser.add_argument("--config", default="Release", choices=["Release", "Debug"])
    parser.add_argument("--jobs", type=int, default=2, help="Max parallel compile jobs (default: 2 for 4GB RAM)")
    parser.add_argument("--clean", action="store_true", help="Remove build/cmake before configuring")
    args = parser.parse_args()

    root = Path(__file__).resolve().parents[2]
    build_dir = root / "build" / "cmake"

    if args.clean and build_dir.exists():
        shutil.rmtree(build_dir)

    cmake = find_native_cmake(build_dir)
    if not cmake:
        print("[build] ERROR: no se encontro un CMake nativo de Windows.")
        print("        Usa Herramientas -> 'Descargar e instalar herramientas' en el lanzador,")
        print("        o ejecuta tools\\build-helpers\\setup_build_env.ps1")
        return 1
    print(f"[build] CMake: {cmake}")
    # the toolchain that ships with this CMake (WinLibs: gcc, ninja, windres) goes first in PATH
    env = os.environ.copy()
    cmake_bin = str(Path(cmake).parent)
    if (Path(cmake_bin) / "gcc.exe").exists() or (Path(cmake_bin) / "ninja.exe").exists():
        env["PATH"] = cmake_bin + os.pathsep + env.get("PATH", "")
    generator = "Ninja" if (shutil.which("ninja", path=env["PATH"])) else "MinGW Makefiles"

    cfg_cmd = [
        cmake,
        "-S", str(root),
        "-B", str(build_dir),
        "-G", generator,
        f"-DCMAKE_BUILD_TYPE={args.config}",
        "-DDWRD_LOW_MEMORY_BUILD=ON",
    ]
    print("[build] Configuring:", " ".join(cfg_cmd))
    rc = subprocess.run(cfg_cmd, env=env).returncode
    if rc != 0:
        return rc

    build_cmd = [cmake, "--build", str(build_dir), "--parallel", str(args.jobs)]
    print("[build] Building:", " ".join(build_cmd))
    return subprocess.run(build_cmd, env=env).returncode


if __name__ == "__main__":
    sys.exit(main())
