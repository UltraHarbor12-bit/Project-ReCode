#!/usr/bin/env python3
"""
Project Re:Code — Multi-Platform Release Packager.

Builds three clean, standalone release ZIP archives under `dist/`:
  1. dist/ProjectReCode-Windows-x64.zip   (Ready-to-play Win64 Launcher + AOT DLL + Runtime)
  2. dist/ProjectReCode-Android-arm64.zip (Signed ARM64 APK with AOT .so + Optional ES Mod)
  3. dist/ProjectReCode-Linux.zip         (Complete Linux & Steam Deck x86_64/aarch64 Kit with 174 AOT C sources + 1-command build)

Zero copyrighted ROMs or user save files are ever bundled.
"""

from __future__ import annotations

import json
import os
import stat
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DIST = ROOT / "dist"


README_WINDOWS = """========================================================================
  PROJECT RE:CODE — Digimon World Re:Digitize Decode (Windows x64)
  Languages / Idiomas / 対応言語: Español | English | 日本語
  ROM Support: JP Original (CTR-P-ADJJ) + EN Operation Decoded v1.0
========================================================================

[ESPAÑOL]
1. Descomprime esta carpeta donde prefieras.
2. Coloca tu ROM descifrada (.3ds / .cxi) en la carpeta `roms/`
   (funciona con la ROM Japonesa original y con el parche EN Operation Decoded).
3. Abre `ProjectReCode.exe`.
   - Puedes cambiar el idioma de la interfaz arriba con [ES | EN | JP].
   - (Opcional) Para jugar en español, pulsa "+ Instalar mod (.recode)" y
     elige `optional-mods/project-recode-es.recode`.
4. Pulsa "JUGAR".
   Atajos: F4 (Gráficos/HUD) | F6 (Logros) | F7 (Save Editor) | F2/R3 (2da pantalla) | F11 (Pantalla completa)

[ENGLISH]
1. Extract this folder anywhere on your PC.
2. Place your decrypted .3ds / .cxi ROM inside `roms/`
   (supports both original Japanese ROM and EN Operation Decoded v1.0 at 99.9% native AOT).
3. Launch `ProjectReCode.exe`.
   - Switch UI language anytime in the top header with [ES | EN | JP].
   - (Optional) Install mods (.recode) from "+ Install mod (.recode)".
4. Click "PLAY".
   Shortcuts: F4 (Graphics/HUD) | F6 (Achievements) | F7 (Save Editor) | F2/R3 (2nd Screen) | F11 (Fullscreen)

[日本語]
1. このフォルダを任意の場所に展開してください。
2. 復号済みの .3ds / .cxi ROM を `roms/` フォルダに配置してください
   （日本版オリジナルROM・英語版 Operation Decoded の両方で 99.9% ネイティブAOT動作します）。
3. `ProjectReCode.exe` を起動します。
   - 上部の [ES | EN | JP] ボタンでいつでもUI言語を切り替えられます。
4. 「プレイ」をクリックして開始してください。
   ショートカット: F4 (グラフィック/HUD) | F6 (実績) | F7 (セーブ編集) | F2/R3 (下画面) | F11 (全画面)
"""

README_ANDROID = """========================================================================
  PROJECT RE:CODE — Digimon World Re:Digitize Decode (Android ARM64)
  Languages / Idiomas / 対応言語: Español | English | 日本語
  ROM Support: JP Original (CTR-P-ADJJ) + EN Operation Decoded v1.0
========================================================================

[ESPAÑOL]
1. Instala `ProjectReCode-Android-arm64.apk` en tu dispositivo Android (ARM64, Vulkan).
2. Abre la app Project Re:Code y cambia el idioma arriba si lo deseas [ES | EN | 日本語].
3. Pulsa "+ Importar ROM (.3ds / .cxi)" y elige tu copia JP original o EN.
4. (Opcional) Pulsa "+ Instalar Mod (.recode)" y elige `optional-mods/project-recode-es.recode`
   para aplicar la traducción al español.
5. Pulsa "JUGAR". Recomendado: 2x (480p) + 16:9 + HUD Custom PC.
   Usa el botón "2P" (o R3 en mando) para forzar la segunda pantalla cuando quieras.

[ENGLISH]
1. Install `ProjectReCode-Android-arm64.apk` on your Android device (ARM64, Vulkan).
2. Open Project Re:Code and select your UI language at the top [ES | EN | 日本語].
3. Tap "+ Import ROM (.3ds / .cxi)" and select your decrypted JP or EN ROM.
4. (Optional) Tap "+ Install Mod (.recode)" to install `.recode` mod packs.
5. Tap "PLAY". Recommended: 2x (480p) + 16:9 + PC Custom HUD.
   Bluetooth/USB gamepads (Xbox/PS/Backbone/Gamesir) are supported with auto-hide touch controls.

[日本語]
1. Android端末（ARM64 / Vulkan対応）に `ProjectReCode-Android-arm64.apk` をインストールしてください。
2. アプリを起動し、上部の [ES | EN | 日本語] から表示言語を選べます。
3. 「+ ROMを読み込む」から復号済み .3ds / .cxi ROM（日本版／英語版）を選択してください。
4. 「プレイ」で起動します（推奨: 2x解像度 + 16:9 + カスタムHUD）。
   Bluetooth / USBコントローラーにも対応しています（R3または画面上の2Pボタンで下画面切替）。
"""

README_LINUX = """========================================================================
  PROJECT RE:CODE — Digimon World Re:Digitize Decode (Linux & Steam Deck)
  Languages / Idiomas / 対応言語: Español | English | 日本語
  ROM Support: JP Original (CTR-P-ADJJ) + EN Operation Decoded v1.0
========================================================================

[ESPAÑOL]
Compilación nativa en 2 pasos (Ubuntu/Debian, Arch/SteamOS, Fedora, openSUSE):
  1. ./linux/install_deps.sh
  2. ./linux/build_linux.sh
  3. Coloca tu ROM (.3ds/.cxi JP o EN) en `dist/ProjectReCode-Linux-$(uname -m)/roms/`
  4. cd dist/ProjectReCode-Linux-$(uname -m) && ./run.sh

Incluye el Launcher Digivice nativo (ES | EN | 日本語), AOT `00040000000afc00.so`,
gestor de mods `.recode` (traducción en `optional-mods/project-recode-es.recode`),
Logros (F6), Save Editor (F7), Discord Rich Presence y soporte Steam Deck Game Mode.
Ver guía completa en `docs/linux-guide.md`.

[ENGLISH]
2-step native Linux / Steam Deck build (Ubuntu/Debian, Arch/SteamOS, Fedora, openSUSE):
  1. ./linux/install_deps.sh
  2. ./linux/build_linux.sh
  3. Place your decrypted .3ds/.cxi ROM (JP or EN) into `dist/ProjectReCode-Linux-$(uname -m)/roms/`
  4. cd dist/ProjectReCode-Linux-$(uname -m) && ./run.sh

Includes the native Digivice Launcher (ES | EN | 日本語), AOT `00040000000afc00.so`,
pure-Rust `.recode` mod manager, Achievements (F6), Save Editor (F7), Wayland/X11 Vulkan,
Discord Rich Presence, and Steam Deck Game Mode support.

[日本語]
Linux / Steam Deck ネイティブビルド手順（Ubuntu/Debian, Arch/SteamOS, Fedora, openSUSE対応）:
  1. ./linux/install_deps.sh
  2. ./linux/build_linux.sh
  3. 復号済み .3ds / .cxi ROM（日本版／英語版）を `dist/ProjectReCode-Linux-$(uname -m)/roms/` に配置
  4. cd dist/ProjectReCode-Linux-$(uname -m) && ./run.sh

ネイティブ デジヴァイスランチャー（ES | EN | 日本語）、静的AOTライブラリ、
実績（F6）、セーブエディタ（F7）、Steam Deck ゲームモードに完全対応しています。
"""

PUT_ROM_TXT = (
    "Place your decrypted Digimon World Re:Digitize Decode (.3ds / .cxi) ROM here.\n"
    "Supports both JP Original (CTR-P-ADJJ) and EN Operation Decoded v1.0.\n"
    "Coloca aqui tu ROM (.3ds / .cxi) JP original o EN Operation Decoded.\n"
    "復号済みの .3ds / .cxi ROM（日本版・英語版）をここに配置してください。\n"
)


def write_zip_bytes(zf: zipfile.ZipFile, arcname: str, data: bytes, executable: bool = False) -> None:
    zi = zipfile.ZipInfo(arcname)
    zi.compress_type = zipfile.ZIP_DEFLATED
    mode = 0o755 if executable else 0o644
    zi.external_attr = (stat.S_IFREG | mode) << 16
    zf.writestr(zi, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=6)


def write_zip_file(zf: zipfile.ZipFile, src: Path, arcname: str, executable: bool = False, force_lf: bool = False) -> None:
    if force_lf:
        raw = src.read_bytes().replace(b"\r\n", b"\n")
        write_zip_bytes(zf, arcname, raw, executable=executable)
        return
    if executable:
        write_zip_bytes(zf, arcname, src.read_bytes(), executable=True)
        return
    zf.write(src, arcname, compress_type=zipfile.ZIP_DEFLATED)


def add_dir_filtered(
    zf: zipfile.ZipFile,
    src_dir: Path,
    arc_prefix: str,
    exclude_dirs: set[str] | None = None,
    exclude_exts: set[str] | None = None,
    exclude_names: set[str] | None = None,
) -> int:
    exclude_dirs = exclude_dirs or set()
    exclude_exts = exclude_exts or set()
    exclude_names = exclude_names or set()
    count = 0
    for cur, dirs, files in os.walk(src_dir):
        dirs[:] = [d for d in sorted(dirs) if d not in exclude_dirs]
        for fname in sorted(files):
            if fname in exclude_names:
                continue
            p = Path(cur) / fname
            if p.suffix.lower() in exclude_exts:
                continue
            rel = p.relative_to(src_dir).as_posix()
            write_zip_file(zf, p, f"{arc_prefix}/{rel}")
            count += 1
    return count


def build_windows_zip() -> Path:
    out_zip = DIST / "ProjectReCode-Windows-x64.zip"
    prefix = "ProjectReCode-Windows-x64"
    exe = ROOT / "build" / "cmake" / "bin" / "ProjectReCode.exe"
    zakuro = ROOT / "extern" / "runtime-engine" / "zakuro" / "zakuro.exe"
    aot_dll = ROOT / "build" / "recompiled" / "00040000000afc00.dll"
    es_mod = DIST / "project-recode-es.recode"

    for req in (exe, zakuro, aot_dll):
        if not req.is_file():
            raise FileNotFoundError(f"Missing Windows artifact: {req}")

    with zipfile.ZipFile(out_zip, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
        write_zip_file(zf, exe, f"{prefix}/ProjectReCode.exe")
        write_zip_file(zf, zakuro, f"{prefix}/runtime/zakuro.exe")
        write_zip_file(zf, aot_dll, f"{prefix}/recompiled/00040000000afc00.dll")

        add_dir_filtered(zf, ROOT / "assets", f"{prefix}/assets")
        add_dir_filtered(zf, ROOT / "tools" / "mod-tools", f"{prefix}/tools/mod-tools", exclude_dirs={"__pycache__"})

        if es_mod.is_file():
            write_zip_file(zf, es_mod, f"{prefix}/optional-mods/project-recode-es.recode")

        portable_meta = {
            "direct_launch": False,
            "runtime_rel": "runtime/zakuro.exe",
            "recompiled_rel": "recompiled/00040000000afc00.dll",
        }
        launcher_cfg = {
            "selected_rom": "",
            "fullscreen": False,
            "discord_enabled": True,
            "ui_language": "auto",
            "extra_roms": [],
            "enabled_mods": [],
        }
        write_zip_bytes(zf, f"{prefix}/portable.json", (json.dumps(portable_meta, indent=2) + "\n").encode("utf-8"))
        write_zip_bytes(zf, f"{prefix}/data/launcher_config.json", (json.dumps(launcher_cfg, indent=2) + "\n").encode("utf-8"))
        write_zip_bytes(zf, f"{prefix}/roms/PUT_ROM_HERE.txt", PUT_ROM_TXT.encode("utf-8"))
        write_zip_bytes(zf, f"{prefix}/mods/.gitkeep", b"")
        write_zip_bytes(zf, f"{prefix}/README-ES-EN-JA.txt", README_WINDOWS.encode("utf-8"))

    print(f"[OK] {out_zip.name}: {out_zip.stat().st_size / (1024*1024):.1f} MB")
    return out_zip


def build_android_zip() -> Path:
    out_zip = DIST / "ProjectReCode-Android-arm64.zip"
    prefix = "ProjectReCode-Android-arm64"
    apk = DIST / "ProjectReCode-Android-arm64.apk"
    es_mod = DIST / "project-recode-es.recode"

    if not apk.is_file():
        raise FileNotFoundError(f"Missing Android APK: {apk}")

    with zipfile.ZipFile(out_zip, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
        # APK is already zip-compressed; store to avoid double-compress CPU waste
        zf.write(apk, f"{prefix}/ProjectReCode-Android-arm64.apk", compress_type=zipfile.ZIP_STORED)
        if es_mod.is_file():
            zf.write(es_mod, f"{prefix}/optional-mods/project-recode-es.recode", compress_type=zipfile.ZIP_STORED)
        write_zip_bytes(zf, f"{prefix}/README-ES-EN-JA.txt", README_ANDROID.encode("utf-8"))

    print(f"[OK] {out_zip.name}: {out_zip.stat().st_size / (1024*1024):.1f} MB")
    return out_zip


def build_linux_zip() -> Path:
    out_zip = DIST / "ProjectReCode-Linux.zip"
    prefix = "ProjectReCode-Linux"
    es_mod = DIST / "project-recode-es.recode"

    with zipfile.ZipFile(out_zip, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
        # Linux scripts (force LF + executable bits 0755)
        for rel, exe_flag in [
            ("linux/install_deps.sh", True),
            ("linux/build_linux.sh", True),
            ("linux/AppRun", True),
            ("linux/project-recode.desktop", False),
            ("tools/build-helpers/compile_linux_aot.py", True),
        ]:
            write_zip_file(zf, ROOT / rel, f"{prefix}/{rel}", executable=exe_flag, force_lf=True)

        write_zip_file(zf, ROOT / "CMakeLists.txt", f"{prefix}/CMakeLists.txt", force_lf=True)
        write_zip_file(zf, ROOT / "docs" / "linux-guide.md", f"{prefix}/docs/linux-guide.md", force_lf=True)

        # C++ desktop/POSIX sources + 174 pre-generated AOT C sources (exclude Windows .o/.dll/ninja logs)
        add_dir_filtered(
            zf,
            ROOT / "src",
            f"{prefix}/src",
            exclude_dirs={"__pycache__"},
            exclude_exts={".o", ".obj", ".dll", ".exe", ".pdb", ".lib", ".a"},
            exclude_names={".ninja_log", ".ninja_deps", "build.ninja", "objects.rsp"},
        )

        # Rust runtime workspace (exclude target/ & .git/)
        add_dir_filtered(
            zf,
            ROOT / "extern" / "runtime-engine" / "zakuro-src",
            f"{prefix}/extern/runtime-engine/zakuro-src",
            exclude_dirs={"target", ".git", "__pycache__"},
            exclude_exts={".exe", ".dll", ".pdb", ".so", ".o"},
        )

        # Assets & optional ES .recode mod
        add_dir_filtered(zf, ROOT / "assets", f"{prefix}/assets")
        if es_mod.is_file():
            zf.write(es_mod, f"{prefix}/optional-mods/project-recode-es.recode", compress_type=zipfile.ZIP_STORED)

        write_zip_bytes(zf, f"{prefix}/roms/PUT_ROM_HERE.txt", PUT_ROM_TXT.encode("utf-8"))
        write_zip_bytes(zf, f"{prefix}/README-ES-EN-JA.txt", README_LINUX.encode("utf-8"))

    print(f"[OK] {out_zip.name}: {out_zip.stat().st_size / (1024*1024):.1f} MB")
    return out_zip


def main() -> int:
    DIST.mkdir(parents=True, exist_ok=True)
    print("================================================================")
    print("  Project Re:Code — Packaging Releases (Windows, Android, Linux)")
    print("================================================================")
    build_windows_zip()
    build_android_zip()
    build_linux_zip()
    print("[DONE] All 3 platform release ZIPs created under dist/.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
