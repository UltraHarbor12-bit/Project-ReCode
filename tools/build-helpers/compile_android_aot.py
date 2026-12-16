#!/usr/bin/env python3
"""
Project Re:Code — Incremental ARM64 Android AOT Recompiled Library Builder.

Compiles the 3dsrecomp-generated C files (`src/recompiled/generated/*.c`) into a native
AArch64 shared library (`lib00040000000afc00.so`) using Android NDK Clang + Ninja,
optimized for mobile ARM64 (NEON/CRC, -O2, -fPIC, stripped) and 4 GB RAM PC host safety (`-j 2`).

Outputs:
  - build/recompiled-android/arm64-v8a/lib00040000000afc00.so
  - android/app/src/main/jniLibs/arm64-v8a/lib00040000000afc00.so
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

TITLE_ID = "00040000000afc00"


def find_project_root() -> Path:
    return Path(__file__).resolve().parents[2]


def find_ndk_dir() -> Path:
    for var in ("ANDROID_NDK_HOME", "ANDROID_NDK_ROOT", "NDK_HOME"):
        val = os.environ.get(var)
        if val and Path(val).is_dir():
            return Path(val)
    sdk_candidates = [
        Path(os.environ.get("ANDROID_HOME", "")),
        Path(os.environ.get("ANDROID_SDK_ROOT", "")),
        Path(os.environ.get("LOCALAPPDATA", "")) / "Android" / "Sdk",
    ]
    for sdk in sdk_candidates:
        ndk_root = sdk / "ndk"
        if ndk_root.is_dir():
            versions = sorted([d for d in ndk_root.iterdir() if d.is_dir()], reverse=True)
            if versions:
                return versions[0]
    raise FileNotFoundError("Android NDK not found. Install ndk;26.3.11579264 via sdkmanager.")


def find_ninja() -> str:
    found = shutil.which("ninja")
    if found:
        return found
    local = os.environ.get("LOCALAPPDATA")
    if local:
        for d in sorted((Path(local) / "Microsoft" / "WinGet" / "Packages").glob("BrechtSanders.WinLibs*")):
            cand = d / "mingw64" / "bin" / "ninja.exe"
            if cand.is_file():
                return str(cand)
    raise FileNotFoundError("ninja executable not found on PATH or WinLibs")


def escape_ninja(path: str) -> str:
    return path.replace("$", "$$").replace(":", "$:").replace(" ", "$ ")


def main() -> int:
    parser = argparse.ArgumentParser(description="Compile 3dsrecomp C sources to Android arm64-v8a .so")
    parser.add_argument("--api", type=int, default=26, help="Android minSdk API level (default: 26)")
    parser.add_argument("--jobs", "-j", type=int, default=2, help="Parallel Clang jobs (default: 2 for 4 GB RAM)")
    parser.add_argument("--gen-dir", type=Path, default=None, help="Generated C sources directory")
    parser.add_argument("--suffix", type=str, default="", help="Optional suffix e.g. '_jp'")
    args = parser.parse_args()

    root = find_project_root()
    ndk = find_ndk_dir()
    ninja = find_ninja()

    host_tag = "windows-x86_64" if os.name == "nt" else "linux-x86_64"
    bin_dir = ndk / "toolchains" / "llvm" / "prebuilt" / host_tag / "bin"
    clang = bin_dir / ("clang.exe" if os.name == "nt" else "clang")
    llvm_strip = bin_dir / ("llvm-strip.exe" if os.name == "nt" else "llvm-strip")
    if not clang.is_file():
        raise FileNotFoundError(f"NDK clang not found at {clang}")

    gen_dir = (args.gen_dir or (root / "src" / "recompiled" / "generated")).resolve()
    obj_dir = (root / "build" / "recompiled-android" / f"obj-arm64{args.suffix}").resolve()
    out_dir = (root / "build" / "recompiled-android" / "arm64-v8a").resolve()
    jni_dir = (root / "android" / "app" / "src" / "main" / "jniLibs" / "arm64-v8a").resolve()

    obj_dir.mkdir(parents=True, exist_ok=True)
    out_dir.mkdir(parents=True, exist_ok=True)
    jni_dir.mkdir(parents=True, exist_ok=True)

    # Remove truncated/0-byte .o files from any interrupted run
    for obj in obj_dir.glob("*.o"):
        try:
            if obj.stat().st_size < 64:
                obj.unlink()
        except OSError:
            pass

    c_files = sorted(gen_dir.glob("*.c"), key=lambda p: p.stat().st_size, reverse=True)
    if not c_files:
        print(f"[ERROR] No .c files in {gen_dir}", file=sys.stderr)
        return 1

    so_name = f"lib{TITLE_ID}{args.suffix}.so"
    so_path = out_dir / so_name
    target_triple = f"aarch64-linux-android{args.api}"

    ninja_file = obj_dir / "build.ninja"
    rsp_file = obj_dir / "objects.rsp"

    cflags = (
        f"--target={target_triple} -O2 -march=armv8-a+simd+crc "
        f'-fPIC -ffp-contract=off -fno-math-errno -w -I"{gen_dir}"'
    )

    lines = [
        f"cc = {escape_ninja(str(clang))}",
        f"cflags = {cflags}",
        "",
        "rule cc",
        "  command = $cc $cflags -c $in -o $out",
        "  description = ARM64-CC $out",
        "",
    ]

    obj_names: list[str] = []
    for cf in c_files:
        oname = cf.with_suffix(".o").name
        obj_names.append(oname)
        lines.append(f"build {escape_ninja(oname)}: cc {escape_ninja(str(cf))}")

    lines.append("")
    lines.append(f"build all_objs: phony {' '.join(escape_ninja(o) for o in obj_names)}")
    lines.append("default all_objs")
    ninja_file.write_text("\n".join(lines) + "\n", encoding="utf-8")

    already_done = sum(1 for o in obj_names if (obj_dir / o).exists())
    print(f"[android-aot] NDK      : {ndk}")
    print(f"[android-aot] Target   : {target_triple}")
    print(f"[android-aot] Units    : {len(c_files)} C files ({already_done} already compiled)")
    print(f"[android-aot] Running ninja -j {args.jobs} ...")

    res = subprocess.run([ninja, "-j", str(args.jobs)], cwd=obj_dir)
    if res.returncode != 0:
        print(f"[ERROR] ARM64 Ninja compile failed (exit {res.returncode})", file=sys.stderr)
        return res.returncode

    rsp_file.write_text("\n".join(obj_names) + "\n", encoding="utf-8")
    link_cmd = [
        str(clang),
        f"--target={target_triple}",
        "-shared",
        "-Wl,--build-id=sha1",
        f"-Wl,-soname,{so_name}",
        "-lm",
        "-o",
        str(so_path),
        f"@{rsp_file.name}",
    ]
    print(f"[android-aot] Linking {so_name} ({len(obj_names)} ARM64 objects)...")
    res = subprocess.run(link_cmd, cwd=obj_dir)
    if res.returncode != 0:
        print(f"[ERROR] ARM64 link failed (exit {res.returncode})", file=sys.stderr)
        return res.returncode

    if llvm_strip.is_file():
        subprocess.run([str(llvm_strip), "--strip-unneeded", str(so_path)], check=False)

    shutil.copy2(so_path, jni_dir / so_name)
    print(f"[OK] Built ARM64 AOT library: {so_path} ({so_path.stat().st_size / (1024 * 1024):.1f} MB)")
    print(f"[OK] Staged into APK jniLibs: {jni_dir / so_name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
