#!/usr/bin/env python3
"""
Project Re:Code — Clean GitHub Repository Assembler (`github-repo/`).

Copies ONLY copyright-free port source code, build scripts, documentation, and the
Spanish `.recode` translation patch (`mods/project-recode-es.recode`) into `github-repo/`,
ready to open and publish directly with GitHub Desktop.

NEVER copies:
  - 3DS ROMs (.3ds, .cxi, .cci, .cia)
  - Lifted game C files (`src/recompiled/generated/*.c`) or compiled AOT libs (.dll/.so/.o)
  - Extracted copyrighted game textures/icons (`assets/hud/`, `assets/icons/`, `extracted/`)
  - User save files (`d00.bin`..`d02.bin`), logs, or build outputs (`build/`, `target/`, `dist/`)
"""

from __future__ import annotations

import os
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REPO = ROOT / "github-repo"

LF_EXTS = {
    ".sh", ".py", ".rs", ".toml", ".c", ".h", ".cpp", ".hpp", ".inc",
    ".java", ".xml", ".md", ".txt", ".json", ".desktop", ".cmake",
    ".gitignore", ".gitattributes", ".patch",
}


def copy_file(src: Path, dst: Path) -> None:
    dst.parent.mkdir(parents=True, exist_ok=True)
    if src.suffix.lower() in LF_EXTS or src.name in {"AppRun", "CMakeLists.txt", "LICENSE"}:
        raw = src.read_bytes().replace(b"\r\n", b"\n")
        dst.write_bytes(raw)
    else:
        shutil.copy2(src, dst)


def copy_tree_filtered(
    src_dir: Path,
    dst_dir: Path,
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
            rel = p.relative_to(src_dir)
            copy_file(p, dst_dir / rel)
            count += 1
    return count


def make_cmake_copyright_safe(cmake_path: Path) -> None:
    """Make embedding the extracted 3DS Agumon .ico optional so a fresh clone compiles out-of-the-box."""
    text = cmake_path.read_text(encoding="utf-8")
    old = '''if(WIN32)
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
    endif()'''
    new = '''if(WIN32)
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
    endif()'''
    if old in text:
        cmake_path.write_text(text.replace(old, new), encoding="utf-8", newline="\n")


def main() -> int:
    if REPO.exists():
        # Preserve .git if re-running, clean everything else
        for child in list(REPO.iterdir()):
            if child.name == ".git":
                continue
            if child.is_dir():
                shutil.rmtree(child)
            else:
                child.unlink()
    else:
        REPO.mkdir(parents=True)

    n = 0
    # 1. Root CMakeLists.txt
    copy_file(ROOT / "CMakeLists.txt", REPO / "CMakeLists.txt")
    make_cmake_copyright_safe(REPO / "CMakeLists.txt")
    n += 1

    # 2. C++ platform, runtime & recompiled patches (NO lifted generated/*.c files!)
    n += copy_tree_filtered(
        ROOT / "src" / "platform",
        REPO / "src" / "platform",
        exclude_exts={".o", ".obj", ".dll", ".exe"},
    )
    n += copy_tree_filtered(
        ROOT / "src" / "runtime",
        REPO / "src" / "runtime",
        exclude_exts={".o", ".obj", ".dll", ".exe"},
    )
    if (ROOT / "src" / "recompiled" / "patches").is_dir():
        n += copy_tree_filtered(ROOT / "src" / "recompiled" / "patches", REPO / "src" / "recompiled" / "patches")
    (REPO / "src" / "recompiled" / "generated").mkdir(parents=True, exist_ok=True)
    (REPO / "src" / "recompiled" / "generated" / "README.md").write_text(
        "# Generated AOT C Sources (Not Tracked in Git)\n\n"
        "This repository does **not** host lifted/decompiled game code.\n"
        "Generate `code*.c`, `entries.c`, and headers locally from your own legally dumped\n"
        "*Digimon World Re:Digitize Decode* 3DS ROM using `3dsrecomp` or `tools/build-helpers/recode_builder.py`.\n",
        encoding="utf-8",
        newline="\n",
    )

    # 3. Rust runtime engine (NO target/, NO .git/, NO third-party game screenshots)
    n += copy_tree_filtered(
        ROOT / "extern" / "runtime-engine" / "zakuro-src",
        REPO / "extern" / "runtime-engine" / "zakuro-src",
        exclude_dirs={"target", ".git", "__pycache__", "screenshots"},
        exclude_exts={".exe", ".dll", ".so", ".o", ".pdb"},
    )

    # 4. Android native project (NO compiled .so / .apk / build)
    n += copy_tree_filtered(
        ROOT / "android",
        REPO / "android",
        exclude_dirs={"build", ".gradle", "jniLibs", "assets"},
        exclude_exts={".so", ".apk", ".dex", ".o", ".keystore"},
    )

    # 5. Linux scripts & desktop entry
    n += copy_tree_filtered(ROOT / "linux", REPO / "linux")

    # 6. Tools (build helpers, asset extractors, mod tools, symbol scripts)
    n += copy_tree_filtered(
        ROOT / "tools",
        REPO / "tools",
        exclude_dirs={"__pycache__", "legacy"},
        exclude_exts={".pyc", ".exe", ".dll", ".so"},
    )

    # 7. Copyright-free metadata assets ONLY (Discord zone names JSON/TOML)
    for fname in ("zones.json", "zones.toml"):
        p = ROOT / "assets" / "discord" / fname
        if p.is_file():
            copy_file(p, REPO / "assets" / "discord" / fname)
            n += 1

    # 8. Docs (exclude internal handoffs & agent prompt if desired? Keep user-facing guides!)
    for doc_name in (
        "architecture.md",
        "build-guide.md",
        "linux-guide.md",
        "graphics-shaders.md",
        "discord-rich-presence.md",
        "hardware-profile.md",
    ):
        p = ROOT / "docs" / doc_name
        if p.is_file():
            copy_file(p, REPO / "docs" / doc_name)
            n += 1

    # 9. Spanish `.recode` translation mod + template
    es_mod = ROOT / "dist" / "project-recode-es.recode"
    if es_mod.is_file():
        copy_file(es_mod, REPO / "mods" / "project-recode-es.recode")
        n += 1
    if (ROOT / "mods" / "es-translation-template").is_dir():
        n += copy_tree_filtered(ROOT / "mods" / "es-translation-template", REPO / "mods" / "es-translation-template")

    print(f"[OK] Staged {n} clean files into {REPO}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
