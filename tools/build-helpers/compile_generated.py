#!/usr/bin/env python3
"""
Incremental, 4 GB-RAM-safe Ninja builder for 3dsrecomp-generated C files.

Uses the EXACT compiler & linker flags required by fearkov/3dsrecomp ABI v8:
  Compile: gcc -O2 -ffp-contract=off -fno-math-errno -w
               --param ggc-min-expand=20 --param ggc-min-heapsize=65536
               -I <gen_dir> -c <file.c> -o <file.o>
  Link:    gcc -static-libgcc -shared -o <out.dll> @objects.rsp

Unlike single-threaded fallback on 4 GB boxes, Ninja preserves already-compiled
.o files across runs and runs -j 3 (approx. 450 MB peak RAM for normal chunks),
cutting full compilation time on Intel N100 by ~3x while keeping edits instant.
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


def clean_corrupt_objects(gen_dir: Path) -> int:
    """Remove any 0-byte or truncated .o files left from an interrupted build."""
    removed = 0
    for obj in gen_dir.glob("*.o"):
        try:
            if obj.stat().st_size < 64:
                obj.unlink()
                removed += 1
        except OSError:
            pass
    return removed


def escape_ninja(path: str) -> str:
    return path.replace("$", "$$").replace(":", "$:").replace(" ", "$ ")


def main() -> int:
    parser = argparse.ArgumentParser(description="Incrementally compile generated C -> DLL via Ninja.")
    parser.add_argument("--jobs", "-j", type=int, default=3, help="Parallel GCC jobs (default: 3)")
    parser.add_argument("--gen-dir", type=Path, default=None, help="Generated C directory")
    args = parser.parse_args()

    root = find_project_root()
    gen_dir = (args.gen_dir or (root / "src" / "recompiled" / "generated")).resolve()
    out_dir = (root / "build" / "recompiled").resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    gcc = shutil.which("gcc")
    ninja = shutil.which("ninja")
    if not gcc or not ninja:
        print("[ERROR] gcc and ninja must be on PATH", file=sys.stderr)
        return 1

    removed = clean_corrupt_objects(gen_dir)
    if removed:
        print(f"[ninja-recomp] Removed {removed} incomplete .o file(s)")

    c_files = sorted(gen_dir.glob("*.c"), key=lambda p: p.stat().st_size, reverse=True)
    if not c_files:
        print(f"[ERROR] No .c files found in {gen_dir}", file=sys.stderr)
        return 1

    # Write build.ninja inside gen_dir so all paths are short and relative
    ninja_file = gen_dir / "build.ninja"
    dll_name = f"{TITLE_ID}.dll" if os.name == "nt" else f"{TITLE_ID}.so"
    dll_path = out_dir / dll_name
    rsp_file = gen_dir / "objects.rsp"

    lines = [
        f"cc = {escape_ninja(gcc)}",
        "cflags = -O2 -ffp-contract=off -fno-math-errno -w "
        "--param ggc-min-expand=20 --param ggc-min-heapsize=65536 -I.",
        "",
        "rule cc",
        "  command = $cc $cflags -c $in -o $out",
        "  description = CC $in",
        "",
    ]

    obj_names: list[str] = []
    for cf in c_files:
        oname = cf.with_suffix(".o").name
        obj_names.append(oname)
        lines.append(f"build {escape_ninja(oname)}: cc {escape_ninja(cf.name)}")

    lines.append("")
    lines.append(f"build all_objs: phony {' '.join(escape_ninja(o) for o in obj_names)}")
    lines.append("default all_objs")
    ninja_file.write_text("\n".join(lines) + "\n", encoding="utf-8")

    already_done = sum(1 for o in obj_names if (gen_dir / o).exists())
    print(f"[ninja-recomp] Total C units: {len(c_files)} ({already_done} already compiled)")
    print(f"[ninja-recomp] Running ninja -j {args.jobs} ...")

    res = subprocess.run([ninja, "-j", str(args.jobs)], cwd=gen_dir)
    if res.returncode != 0:
        print(f"[ERROR] Ninja compile failed (exit {res.returncode})", file=sys.stderr)
        return res.returncode

    # Link DLL using response file (avoids Windows 32K command line limit)
    rsp_file.write_text("\n".join(obj_names) + "\n", encoding="utf-8")
    link_cmd = [gcc, "-static-libgcc", "-shared", "-o", str(dll_path), f"@{rsp_file.name}"]
    print(f"[ninja-recomp] Linking {dll_path.name} ({len(obj_names)} objects)...")
    res = subprocess.run(link_cmd, cwd=gen_dir)
    if res.returncode != 0:
        print(f"[ERROR] Linking failed (exit {res.returncode})", file=sys.stderr)
        return res.returncode

    # Also copy next to generated dir for parity with 3dsrecomp build
    shutil.copy2(dll_path, gen_dir / dll_name)
    print(f"[OK] Built native recompiled library: {dll_path} ({dll_path.stat().st_size:,} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
