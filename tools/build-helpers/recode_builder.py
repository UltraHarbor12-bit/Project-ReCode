#!/usr/bin/env python3
"""
Project Re:Code — Unified AOT Recompiler & Portable / Launcher Build Exporter.

Commands:
  1. Recompile any decrypted 3DS ROM (JP Original or EN Operation Decoded) into a native AOT DLL:
       python tools/build-helpers/recode_builder.py recompile --rom <rom.3ds> --variant <en|jp> [--pause]

  2. Export a clean distributable build:
       - Portable Direct Edition (no launcher window on double-click, 1-click straight into game):
           python tools/build-helpers/recode_builder.py export --mode portable --rom <rom.3ds> --out dist/ProjectReCode-Portable
       - Launcher Edition (full Digivice GUI Launcher + multi-ROM + .recode Mod Manager):
           python tools/build-helpers/recode_builder.py export --mode launcher --rom <rom.3ds> --out dist/ProjectReCode-Launcher [--include-rom]
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

TITLE_ID = "00040000000afc00"
TITLE_ID_UPPER = "00040000000AFC00"


def find_project_root() -> Path:
    return Path(__file__).resolve().parents[2]


def locate_winlibs_bin() -> Path | None:
    if os.name != "nt":
        return None
    local = os.environ.get("LOCALAPPDATA")
    if not local:
        return None
    pkg_root = Path(local) / "Microsoft" / "WinGet" / "Packages"
    if not pkg_root.is_dir():
        return None
    for d in sorted(pkg_root.glob("BrechtSanders.WinLibs*")):
        candidate = d / "mingw64" / "bin"
        if (candidate / "gcc.exe").is_file():
            return candidate
    return None


def build_toolchain_env() -> dict[str, str]:
    env = os.environ.copy()
    wl = locate_winlibs_bin()
    if wl:
        env["PATH"] = f"{wl};{env.get('PATH', '')}"
        env.setdefault("CC", str(wl / "gcc.exe"))
    return env


def find_3dsrecomp(root: Path) -> Path | None:
    exe = "3dsrecomp.exe" if os.name == "nt" else "3dsrecomp"
    for c in (
        root / "extern" / "third-party" / "3dsrecomp" / "target" / "release" / exe,
        root / "extern" / "runtime-engine" / exe,
        root / "tools" / "bin" / exe,
    ):
        if c.is_file():
            return c
    found = shutil.which("3dsrecomp")
    return Path(found) if found else None


def find_zakuro_exe(root: Path) -> Path | None:
    exe = "zakuro.exe" if os.name == "nt" else "zakuro"
    for c in (
        root / "extern" / "runtime-engine" / "zakuro" / exe,
        root / "runtime" / exe,
    ):
        if c.is_file():
            return c
    return None


def find_launcher_exe(root: Path) -> Path | None:
    exe = "ProjectReCode.exe" if os.name == "nt" else "ProjectReCode"
    for c in (
        root / "build" / "cmake" / "bin" / exe,
        root / exe,
    ):
        if c.is_file():
            return c
    return None


def copy_file_streaming(src: Path, dst: Path, label: str = "") -> None:
    """Stream-copy large files (e.g. 1 GB 3DS ROMs) in 2 MiB chunks for 4 GB RAM safety."""
    dst.parent.mkdir(parents=True, exist_ok=True)
    total = src.stat().st_size
    done = 0
    with src.open("rb") as fin, dst.open("wb") as fout:
        while True:
            buf = fin.read(2 * 1024 * 1024)
            if not buf:
                break
            fout.write(buf)
            done += len(buf)
    if label:
        print(f"  [COPY] {label} ({total / (1024 * 1024):.1f} MB)")


def cmd_recompile(args: argparse.Namespace) -> int:
    root = find_project_root()
    rom = args.rom.resolve()
    if not rom.is_file():
        print(f"[ERROR] ROM no encontrada: {rom}", file=sys.stderr)
        return 1

    recomp_bin = find_3dsrecomp(root)
    if not recomp_bin:
        print("[ERROR] No se encontro 3dsrecomp.exe en extern/third-party/3dsrecomp/target/release/", file=sys.stderr)
        return 1

    env = build_toolchain_env()
    is_jp = (args.variant.lower() == "jp")
    gen_dir = root / "src" / "recompiled" / ("generated_jp" if is_jp else "generated")
    patches_dir = root / "src" / "recompiled" / "patches"
    out_dir = root / "build" / "recompiled"
    out_dir.mkdir(parents=True, exist_ok=True)
    gen_dir.mkdir(parents=True, exist_ok=True)

    dll_ext = ".dll" if os.name == "nt" else ".so"
    target_dll = out_dir / (f"{TITLE_ID}_jp{dll_ext}" if is_jp else f"{TITLE_ID}{dll_ext}")

    print("============================================================")
    print("  PROJECT RE:CODE — Compilador AOT Estático (ARM11 -> PC)")
    print("============================================================")
    print(f"ROM        : {rom.name} [{args.variant.upper()}]")
    print(f"Destino DLL: {target_dll}")
    print(f"Gen Dir    : {gen_dir}")
    print(f"3dsrecomp  : {recomp_bin}")
    print()

    # Step 1: Lift ARM11 code -> C files (only if gen_dir has no .c files or --force)
    existing_c = list(gen_dir.glob("*.c"))
    if args.force or not existing_c:
        print("[1/3] Levantando binario ARM11 -> codigo C (3dsrecomp lift)...")
        lift_cmd = [str(recomp_bin), "lift", str(rom), str(gen_dir)]
        if patches_dir.is_dir():
            for cf in patches_dir.glob("*.c"):
                if "RECOMP_OVERRIDE" in cf.read_text(encoding="utf-8", errors="ignore"):
                    lift_cmd.extend(["--overrides", str(patches_dir)])
                    break
        rc = subprocess.run(lift_cmd, env=env).returncode
        if rc != 0:
            # Fallback to 3dsrecomp build if lift subcommand differs
            print("[INFO] Usando modo directo 3dsrecomp build...")
            build_cmd = [str(recomp_bin), "build", str(rom), str(gen_dir)]
            rc = subprocess.run(build_cmd, env=env).returncode
            if rc != 0:
                print(f"[ERROR] 3dsrecomp fallo con codigo {rc}", file=sys.stderr)
                return rc
    else:
        print(f"[1/3] Reutilizando {len(existing_c)} archivos C ya generados en {gen_dir.name} (usa --force para regenerar).")

    # Step 2: Incremental 4 GB RAM-safe Ninja + GCC build
    print("\n[2/3] Compilando codigo C nativo con Ninja + GCC (perfil seguro 4 GB RAM)...")
    compile_script = root / "tools" / "build-helpers" / "compile_generated.py"
    rc = subprocess.run(
        [sys.executable, str(compile_script), "--jobs", str(args.jobs), "--gen-dir", str(gen_dir)],
        env=env,
        cwd=root,
    ).returncode
    if rc != 0:
        print(f"[ERROR] Compilacion C fallo con codigo {rc}", file=sys.stderr)
        return rc

    # Step 3: Place DLL under the variant-specific name
    default_built = out_dir / f"{TITLE_ID}{dll_ext}"
    if is_jp and default_built.is_file() and default_built != target_dll:
        shutil.copy2(default_built, target_dll)
    elif not target_dll.is_file():
        built_in_gen = list(gen_dir.glob(f"*{dll_ext}"))
        if built_in_gen:
            shutil.copy2(built_in_gen[0], target_dll)

    if target_dll.is_file():
        print(f"\n[3/3] COMPLETADO: {target_dll} ({target_dll.stat().st_size / (1024 * 1024):.1f} MB)")
        return 0
    print(f"[ERROR] No se genero {target_dll}", file=sys.stderr)
    return 1


def cmd_export(args: argparse.Namespace) -> int:
    root = find_project_root()
    mode = args.mode.lower()  # "portable" | "launcher"
    out_dir = args.out.resolve()

    launcher_exe = find_launcher_exe(root)
    zakuro_exe = find_zakuro_exe(root)
    if not launcher_exe:
        print("[ERROR] No se encontro ProjectReCode.exe compilado.", file=sys.stderr)
        return 1
    if not zakuro_exe:
        print("[ERROR] No se encontro zakuro.exe.", file=sys.stderr)
        return 1

    print("============================================================")
    print(f"  PROJECT RE:CODE — Exportando Build ({mode.upper()})")
    print("============================================================")
    print(f"Destino : {out_dir}")

    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)

    # 1. Copy executable & runtime
    shutil.copy2(launcher_exe, out_dir / launcher_exe.name)
    (out_dir / "runtime").mkdir(parents=True, exist_ok=True)
    copy_file_streaming(zakuro_exe, out_dir / "runtime" / zakuro_exe.name, "runtime/zakuro.exe")

    # 2. Copy visual HUD & icon assets
    for sub in ("assets/hud", "assets/icons"):
        src_sub = root / sub
        if src_sub.is_dir():
            shutil.copytree(src_sub, out_dir / sub, dirs_exist_ok=True)
    print("  [COPY] assets/hud/ y assets/icons/")

    # 3. Copy AOT recompiled DLL(s)
    dll_ext = ".dll" if os.name == "nt" else ".so"
    recomp_out = out_dir / "recompiled"
    recomp_out.mkdir(parents=True, exist_ok=True)
    recomp_src = root / "build" / "recompiled"
    copied_dlls: list[str] = []
    if recomp_src.is_dir():
        for dll in sorted(recomp_src.glob(f"*{dll_ext}")):
            copy_file_streaming(dll, recomp_out / dll.name, f"recompiled/{dll.name}")
            copied_dlls.append(dll.name)

    # 4. Copy ROM (always for portable direct mode; optional for launcher mode)
    include_rom = (mode == "portable") or args.include_rom
    rom_rel = ""
    rom_variant = args.variant or "en"
    if include_rom and args.rom and args.rom.is_file():
        rom_dst = out_dir / "roms" / args.rom.name
        copy_file_streaming(args.rom, rom_dst, f"roms/{args.rom.name}")
        rom_rel = f"roms/{args.rom.name}"
    else:
        (out_dir / "roms").mkdir(parents=True, exist_ok=True)

    # 5. Stage enabled mods (portable) or copy full mods folder + composer (launcher)
    enabled_ids = [s.strip() for s in (args.enabled_mods or "").split(",") if s.strip()]
    data_out = out_dir / "data"
    data_out.mkdir(parents=True, exist_ok=True)

    if mode == "launcher":
        if (root / "mods").is_dir():
            shutil.copytree(root / "mods", out_dir / "mods", dirs_exist_ok=True)
            print("  [COPY] mods/")
        composer = root / "tools" / "mod-tools" / "recode_mod_composer.py"
        if composer.is_file():
            dst_comp = out_dir / "tools" / "mod-tools" / composer.name
            dst_comp.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(composer, dst_comp)
            print("  [COPY] tools/mod-tools/recode_mod_composer.py")

    if enabled_ids and args.rom and args.rom.is_file():
        composer = root / "tools" / "mod-tools" / "recode_mod_composer.py"
        if composer.is_file():
            print(f"  [MODS] Aplicando {len(enabled_ids)} mod(s) activos al build exportado...")
            subprocess.run(
                [
                    sys.executable,
                    str(composer),
                    "stage",
                    "--rom",
                    str(args.rom),
                    "--mods-dir",
                    str(root / "mods"),
                    "--data-dir",
                    str(data_out),
                    "--enabled",
                    ",".join(enabled_ids),
                ],
                check=False,
            )

    # 6. Pick DLL name for portable.json
    chosen_dll = ""
    if rom_variant == "jp" and f"{TITLE_ID}_jp{dll_ext}" in copied_dlls:
        chosen_dll = f"recompiled/{TITLE_ID}_jp{dll_ext}"
    elif f"{TITLE_ID}{dll_ext}" in copied_dlls:
        chosen_dll = f"recompiled/{TITLE_ID}{dll_ext}"
    elif copied_dlls:
        chosen_dll = f"recompiled/{copied_dlls[0]}"

    # 7. Write portable.json so ProjectReCode.exe knows whether to launch directly or open GUI Launcher
    portable_meta = {
        "brand": "Project Re:Code",
        "mode": "direct" if mode == "portable" else "launcher",
        "rom": rom_rel,
        "rom_variant": rom_variant,
        "recompiled": chosen_dll,
        "runtime": f"runtime/{zakuro_exe.name}",
        "data_dir": "data",
        "enabled_mods": enabled_ids,
    }
    (out_dir / "portable.json").write_text(json.dumps(portable_meta, indent=2), encoding="utf-8")

    # Save launcher_config.json inside data/ too so settings/mods stay remembered
    (data_out / "launcher_config.json").write_text(
        json.dumps(
            {
                "selected_rom": rom_rel,
                "fullscreen": bool(args.fullscreen),
                "extra_roms": [],
                "enabled_mods": enabled_ids,
            },
            indent=2,
        ),
        encoding="utf-8",
    )

    readme_name = "LEEME-PORTABLE.txt" if mode == "portable" else "LEEME-LAUNCHER.txt"
    readme_text = (
        "PROJECT RE:CODE — EDICION PORTABLE (SIN LAUNCHER)\n"
        "=================================================\n"
        "- Haz doble clic en ProjectReCode.exe para entrar DIRECTO al juego.\n"
        "- Si alguna vez quieres abrir el Launcher de graficos/mods, ejecuta:\n"
        "    ProjectReCode.exe --launcher\n"
        "- En juego: F4 = Graficos 1x-4x / 16:9 / HUD | 6 o LT+X = Mapa <-> Digitter | F11 = Fullscreen.\n"
        if mode == "portable"
        else
        "PROJECT RE:CODE — EDICION CON LAUNCHER (MULTI-ROM + MODS .recode)\n"
        "=================================================================\n"
        "- Haz doble clic en ProjectReCode.exe para abrir el Launcher Digivice.\n"
        "- Coloca tus ROMs 3DS descifradas (JP Original o EN Operation Decoded) en la carpeta roms/\n"
        "  o usa el boton '+ Anadir ROM' dentro del Launcher.\n"
        "- Coloca traducciones/mods (.recode) en mods/ o instalalos desde '+ Instalar Mod (.recode)'.\n"
    )
    (out_dir / readme_name).write_text(readme_text, encoding="utf-8")

    print(f"\n[OK] Build '{mode}' exportado exitosamente en: {out_dir}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Project Re:Code Builder & Exporter")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_rec = sub.add_parser("recompile")
    p_rec.add_argument("--rom", type=Path, required=True)
    p_rec.add_argument("--variant", type=str, default="en")
    p_rec.add_argument("--jobs", type=int, default=2)
    p_rec.add_argument("--force", action="store_true")
    p_rec.add_argument("--pause", action="store_true")

    p_exp = sub.add_parser("export")
    p_exp.add_argument("--mode", choices=["portable", "launcher"], required=True)
    p_exp.add_argument("--rom", type=Path, default=None)
    p_exp.add_argument("--variant", type=str, default="en")
    p_exp.add_argument("--out", type=Path, required=True)
    p_exp.add_argument("--enabled-mods", type=str, default="")
    p_exp.add_argument("--include-rom", action="store_true")
    p_exp.add_argument("--fullscreen", action="store_true")
    p_exp.add_argument("--pause", action="store_true")

    args = parser.parse_args()
    rc = cmd_recompile(args) if args.cmd == "recompile" else cmd_export(args)
    if getattr(args, "pause", False):
        print("\nPulsa ENTER para cerrar esta ventana...")
        try:
            input()
        except EOFError:
            pass
    return rc


if __name__ == "__main__":
    raise SystemExit(main())
