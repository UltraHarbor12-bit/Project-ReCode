#!/usr/bin/env python3
"""
Digimon World Re:Digitize Decode — Static Recompilation Pipeline Helper.

Runs fearkov/3dsrecomp cleanly while respecting our modular repo layout:
  - Generated C code   -> src/recompiled/generated/
  - Manual overrides   -> src/recompiled/patches/
  - Built native DLL   -> build/recompiled/00040000000afc00.dll
  - Analysis report    -> docs/recomp-analysis.txt

Optimized for 4 GB RAM systems: sets CC to MinGW-w64 gcc/clang and lets
3dsrecomp's built-in physical-memory guard throttle parallel C compilation.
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


def find_rom(root: Path, explicit: Path | None) -> Path:
    if explicit:
        return explicit.resolve()
    for base in (root, root / "roms"):
        if not base.exists():
            continue
        for ext in ("*.3ds", "*.cxi", "*.cci"):
            matches = sorted(base.glob(ext))
            if matches:
                return matches[0].resolve()
    raise FileNotFoundError("No decrypted .3ds/.cxi ROM found in project root or roms/")


def find_3dsrecomp(root: Path) -> Path:
    exe = "3dsrecomp.exe" if os.name == "nt" else "3dsrecomp"
    candidates = [
        root / "extern" / "third-party" / "3dsrecomp" / "target" / "release" / exe,
        root / "extern" / "runtime-engine" / exe,
    ]
    for c in candidates:
        if c.exists():
            return c
    on_path = shutil.which("3dsrecomp")
    if on_path:
        return Path(on_path)
    raise FileNotFoundError(
        f"3dsrecomp binary not found. Checked: {', '.join(str(c) for c in candidates)}"
    )


def has_real_overrides(patches_dir: Path) -> bool:
    if not patches_dir.exists():
        return False
    for cfile in patches_dir.glob("*.c"):
        text = cfile.read_text(encoding="utf-8", errors="ignore")
        for line in text.splitlines():
            stripped = line.strip()
            if stripped.startswith("RECOMP_OVERRIDE"):
                return True
    return False


def main() -> int:
    parser = argparse.ArgumentParser(description="Analyze and statically recompile Decode ROM.")
    parser.add_argument("--rom", type=Path, default=None, help="Path to decrypted .3ds ROM")
    parser.add_argument("--cc", type=str, default=None, help="Explicit C compiler for CC env var")
    parser.add_argument("--analyze-only", action="store_true", help="Only run 3dsrecomp analyze")
    args = parser.parse_args()

    root = find_project_root()
    rom = find_rom(root, args.rom)
    recomp_bin = find_3dsrecomp(root)

    gen_dir = root / "src" / "recompiled" / "generated"
    patches_dir = root / "src" / "recompiled" / "patches"
    out_lib_dir = root / "build" / "recompiled"
    report_path = root / "docs" / "recomp-analysis.txt"

    gen_dir.mkdir(parents=True, exist_ok=True)
    out_lib_dir.mkdir(parents=True, exist_ok=True)

    env = os.environ.copy()
    if args.cc:
        env["CC"] = args.cc

    print(f"[recomp] ROM       : {rom}")
    print(f"[recomp] 3dsrecomp : {recomp_bin}")
    print(f"[recomp] Generated : {gen_dir}")
    print(f"[recomp] Patches   : {patches_dir}")

    # 1. Analyze code coverage & function discovery
    print("\n[1/2] Running 3dsrecomp analyze...")
    res = subprocess.run(
        [str(recomp_bin), "analyze", str(rom)],
        capture_output=True,
        text=True,
        env=env,
    )
    output = (res.stdout or "") + ("\n" + res.stderr if res.stderr else "")
    print(output)
    if res.returncode != 0:
        print(f"[ERROR] analyze failed with exit code {res.returncode}", file=sys.stderr)
        return res.returncode

    report_path.write_text(output, encoding="utf-8")
    print(f"[recomp] Saved analysis report to {report_path}")

    if args.analyze_only:
        return 0

    # 2. Generate C and compile native shared library
    cmd = [str(recomp_bin), "build", str(rom), str(gen_dir)]
    if has_real_overrides(patches_dir):
        cmd.extend(["--overrides", str(patches_dir)])
        print(f"[recomp] Active C overrides detected in {patches_dir}")
    else:
        print("[recomp] No active RECOMP_OVERRIDE blocks yet; building clean baseline")

    print("\n[2/2] Running 3dsrecomp build (4 GB RAM-safe throttling active)...")
    res = subprocess.run(cmd, env=env)
    if res.returncode != 0:
        print(f"[ERROR] build failed with exit code {res.returncode}", file=sys.stderr)
        return res.returncode

    # Locate compiled DLL/SO and copy to build/recompiled/<title_id>.<ext>
    lib_ext = ".dll" if os.name == "nt" else ".so"
    built_libs = list(gen_dir.glob(f"*{lib_ext}"))
    if not built_libs:
        print(f"[WARN] No {lib_ext} found inside {gen_dir}; check 3dsrecomp output above.")
        return 1

    target = out_lib_dir / f"{TITLE_ID}{lib_ext}"
    shutil.copy2(built_libs[0], target)
    print(f"\n[OK] Recompiled library installed -> {target} ({target.stat().st_size:,} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
