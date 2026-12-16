#!/usr/bin/env python3
"""
Project Re:Code — Incremental Native Linux AOT Recompiled Library Builder (x86_64 / aarch64).

Compiles the 3dsrecomp-generated C files (`src/recompiled/generated/*.c`) into a native
Linux shared library (`00040000000afc00.so`) using Clang or GCC + Ninja (with Python pool fallback),
preserving exact 3DS floating-point semantics (`-ffp-contract=off -fno-math-errno`) and RAM safety.

Outputs:
  - build/recompiled-linux/00040000000afc00.so (or `..._jp.so` with `--suffix _jp`)
"""

from __future__ import annotations

import argparse
import concurrent.futures
import os
import platform
import shutil
import subprocess
import sys
from pathlib import Path

TITLE_ID = "00040000000afc00"


def find_project_root() -> Path:
    return Path(__file__).resolve().parents[2]


def detect_ram_gb() -> float:
    meminfo = Path("/proc/meminfo")
    if meminfo.is_file():
        try:
            for line in meminfo.read_text(encoding="utf-8", errors="ignore").splitlines():
                if line.startswith("MemTotal:"):
                    parts = line.split()
                    if len(parts) >= 2:
                        return int(parts[1]) / (1024.0 * 1024.0)
        except OSError:
            pass
    return 4.0


def recommended_jobs() -> int:
    cpus = os.cpu_count() or 2
    ram_gb = detect_ram_gb()
    if ram_gb <= 6.5:
        return max(1, min(2, cpus))
    if ram_gb <= 12.0:
        return max(2, min(4, cpus))
    return max(2, min(8, cpus))


def find_compiler(preferred: str | None) -> tuple[str, bool]:
    """Returns `(compiler_path, is_gcc)`."""
    order = []
    if preferred:
        order.append(preferred)
    order.extend(["clang", "gcc", "cc"])
    for cand in order:
        found = shutil.which(cand)
        if found:
            base = Path(found).name.lower()
            return found, ("gcc" in base and "clang" not in base)
    raise FileNotFoundError("No C compiler found. Install clang or gcc (e.g. ./linux/install_deps.sh).")


def escape_ninja(path: str) -> str:
    return path.replace("$", "$$").replace(":", "$:").replace(" ", "$ ")


def build_cflags(gen_dir: Path, is_gcc: bool) -> list[str]:
    flags = [
        "-O2",
        "-fPIC",
        "-ffp-contract=off",
        "-fno-math-errno",
        "-w",
        f"-I{gen_dir}",
    ]
    if is_gcc:
        # Keep GCC memory usage low on 4-8 GB machines when compiling large generated C files
        flags.extend(["--param", "ggc-min-expand=20", "--param", "ggc-min-heapsize=65536"])
    return flags


def compile_with_ninja(
    ninja: str,
    cc: str,
    cflags: list[str],
    c_files: list[Path],
    obj_dir: Path,
    so_path: Path,
    jobs: int,
) -> int:
    ninja_file = obj_dir / "build.ninja"
    rsp_file = obj_dir / "objects.rsp"

    cflags_str = " ".join(f'"{f}"' if " " in f else f for f in cflags)
    lines = [
        f"cc = {escape_ninja(cc)}",
        f"cflags = {cflags_str}",
        "",
        "rule compile",
        "  command = $cc $cflags -c $in -o $out",
        "  description = CC $out",
        "",
        "rule link",
        f"  command = $cc -shared @{escape_ninja(str(rsp_file))} -lm -o $out",
        "  description = LINK $out",
        "",
    ]

    obj_paths: list[Path] = []
    for c_file in c_files:
        obj = obj_dir / f"{c_file.stem}.o"
        obj_paths.append(obj)
        lines.append(f"build {escape_ninja(str(obj))}: compile {escape_ninja(str(c_file))}")

    rsp_file.write_text("\n".join(f'"{p}"' for p in obj_paths) + "\n", encoding="utf-8")
    deps = " ".join(escape_ninja(str(p)) for p in obj_paths)
    lines.append(f"build {escape_ninja(str(so_path))}: link {deps}")
    lines.append(f"default {escape_ninja(str(so_path))}")
    ninja_file.write_text("\n".join(lines) + "\n", encoding="utf-8")

    cmd = [ninja, "-f", str(ninja_file), "-j", str(jobs)]
    return subprocess.run(cmd).returncode


def compile_with_pool(
    cc: str,
    cflags: list[str],
    c_files: list[Path],
    obj_dir: Path,
    so_path: Path,
    jobs: int,
) -> int:
    obj_paths: list[Path] = []
    todo: list[tuple[Path, Path]] = []
    for c_file in c_files:
        obj = obj_dir / f"{c_file.stem}.o"
        obj_paths.append(obj)
        if not obj.is_file() or obj.stat().st_mtime < c_file.stat().st_mtime:
            todo.append((c_file, obj))

    print(f"[AOT-Linux] Compiling {len(todo)}/{len(c_files)} C files with {jobs} worker(s)...")

    def compile_one(pair: tuple[Path, Path]) -> tuple[Path, int, str]:
        src, dst = pair
        proc = subprocess.run([cc, *cflags, "-c", str(src), "-o", str(dst)], capture_output=True, text=True)
        return src, proc.returncode, proc.stderr

    done = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as ex:
        for src, rc, err in ex.map(compile_one, todo):
            done += 1
            if rc != 0:
                print(f"[ERROR] Failed compiling {src.name}:\n{err}", file=sys.stderr)
                return rc
            if done % 10 == 0 or done == len(todo):
                print(f"  [{done}/{len(todo)}] {src.name}")

    rsp_file = obj_dir / "objects.rsp"
    rsp_file.write_text("\n".join(f'"{p}"' for p in obj_paths) + "\n", encoding="utf-8")
    print(f"[AOT-Linux] Linking {so_path.name}...")
    return subprocess.run([cc, "-shared", f"@{rsp_file}", "-lm", "-o", str(so_path)]).returncode


def main() -> int:
    parser = argparse.ArgumentParser(description="Compile 3dsrecomp C sources to native Linux .so")
    parser.add_argument("--jobs", "-j", type=int, default=0, help="Parallel compile jobs (0 = RAM-aware auto)")
    parser.add_argument("--cc", type=str, default=None, help="Explicit C compiler (clang or gcc)")
    parser.add_argument("--gen-dir", type=Path, default=None, help="Generated C sources directory")
    parser.add_argument("--suffix", type=str, default="", help="Optional suffix e.g. '_jp'")
    parser.add_argument("--no-strip", action="store_true", help="Keep debug symbols in output .so")
    args = parser.parse_args()

    root = find_project_root()
    cc, is_gcc = find_compiler(args.cc)
    jobs = args.jobs if args.jobs > 0 else recommended_jobs()
    arch = platform.machine() or "x86_64"

    gen_dir = (args.gen_dir or (root / "src" / "recompiled" / "generated")).resolve()
    obj_dir = (root / "build" / "recompiled-linux" / f"obj-{arch}{args.suffix}").resolve()
    out_dir = (root / "build" / "recompiled-linux").resolve()

    obj_dir.mkdir(parents=True, exist_ok=True)
    out_dir.mkdir(parents=True, exist_ok=True)

    # Clean truncated/0-byte objects left by any interrupted build
    for obj in obj_dir.glob("*.o"):
        try:
            if obj.stat().st_size < 64:
                obj.unlink()
        except OSError:
            pass

    c_files = sorted(gen_dir.glob("*.c"), key=lambda p: p.stat().st_size, reverse=True)
    if not c_files:
        print(f"[ERROR] No .c files found in {gen_dir}", file=sys.stderr)
        return 1

    so_name = f"{TITLE_ID}{args.suffix}.so"
    so_path = out_dir / so_name
    cflags = build_cflags(gen_dir, is_gcc)

    print(f"[AOT-Linux] Compiler : {cc} ({'GCC' if is_gcc else 'Clang'})")
    print(f"[AOT-Linux] Arch     : {arch} | Jobs: {jobs} | Files: {len(c_files)}")
    print(f"[AOT-Linux] Output   : {so_path}")

    ninja = shutil.which("ninja")
    if ninja:
        rc = compile_with_ninja(ninja, cc, cflags, c_files, obj_dir, so_path, jobs)
    else:
        rc = compile_with_pool(cc, cflags, c_files, obj_dir, so_path, jobs)

    if rc != 0:
        return rc

    if not args.no_strip:
        strip_bin = shutil.which("strip")
        if strip_bin:
            subprocess.run([strip_bin, "--strip-unneeded", str(so_path)], check=False)

    size_mb = so_path.stat().st_size / (1024.0 * 1024.0)
    print(f"[AOT-Linux] OK! Built {so_path} ({size_mb:.1f} MB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
