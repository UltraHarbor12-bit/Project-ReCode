#!/usr/bin/env python3
"""
Digimon World Re:Digitize Decode (3DS) — ROM, ExHeader & RomFS Inspector.

Inspects a decrypted .3ds (NCSD/NCCH) image without modifying it and reports:
- NCSD/NCCH headers, Title ID, Product Code, crypto flags
- ExHeader virtual memory layout (.text, .ro, .data, .bss, stack)
- Horizon OS Service Access Control list
- RomFS IVFC level-3 directory & file tree summary (including CRO/CRS detection)
- Optionally dumps a JSON symbol/memory map report to docs/ or stdout.
"""

from __future__ import annotations

import argparse
import json
import struct
import sys
from pathlib import Path
from typing import Any


def read_u32(buf: bytes, off: int) -> int:
    return struct.unpack_from("<I", buf, off)[0]


def read_u64(buf: bytes, off: int) -> int:
    return struct.unpack_from("<Q", buf, off)[0]


def parse_romfs_listing(f, romfs_base: int, max_entries: int = 50000) -> dict[str, Any]:
    """Parse 3DS IVFC Level 3 RomFS header and enumerate directories/files."""
    f.seek(romfs_base)
    ivfc = f.read(0x80)
    if ivfc[:4] != b"IVFC":
        return {"valid": False, "error": "Missing IVFC magic"}

    # Master hash size at 0x08; level 1/2/3 descriptors at 0x0C, 0x24, 0x3C
    # Level 3 logical offset at 0x3C (u64), size at 0x44 (u64), block_size_log2 at 0x4C (u32)
    master_hash_sz = read_u32(ivfc, 0x08)
    lvl1_block_log2 = read_u32(ivfc, 0x1C)
    lvl2_block_log2 = read_u32(ivfc, 0x34)
    lvl3_block_log2 = read_u32(ivfc, 0x4C)
    lvl1_sz = read_u64(ivfc, 0x14)
    lvl2_sz = read_u64(ivfc, 0x2C)

    def align_up(v: int, align: int) -> int:
        return (v + align - 1) & ~(align - 1)

    lvl1_off = align_up(0x60 + master_hash_sz, 1 << lvl1_block_log2)
    lvl2_off = align_up(lvl1_off + lvl1_sz, 1 << lvl2_block_log2)
    # In 3DS RomFS IVFC, level 3 sits at 0x1000 alignment after level 2, OR directly at 0x1000
    # Scan for RomFS header (header_len == 0x28) near expected offset
    candidates = [
        align_up(lvl2_off + lvl2_sz, 1 << lvl3_block_log2),
        0x1000,
    ]
    lvl3_off = None
    for cand in candidates:
        f.seek(romfs_base + cand)
        hdr = f.read(0x28)
        if len(hdr) == 0x28 and read_u32(hdr, 0x00) == 0x28:
            lvl3_off = cand
            break

    if lvl3_off is None:
        # Fallback: scan 4KiB aligned offsets up to 8 MiB
        for off in range(0x1000, 0x800000, 0x1000):
            f.seek(romfs_base + off)
            hdr = f.read(0x28)
            if len(hdr) == 0x28 and read_u32(hdr, 0x00) == 0x28:
                dir_hash_off = read_u32(hdr, 0x04)
                if dir_hash_off == 0x28:
                    lvl3_off = off
                    break

    if lvl3_off is None:
        return {"valid": False, "error": "Could not locate RomFS Level 3 header"}

    f.seek(romfs_base + lvl3_off)
    hdr = f.read(0x28)
    (
        hdr_len,
        dir_hash_off,
        dir_hash_len,
        dir_meta_off,
        dir_meta_len,
        file_hash_off,
        file_hash_len,
        file_meta_off,
        file_meta_len,
        file_data_off,
    ) = struct.unpack("<10I", hdr)

    f.seek(romfs_base + lvl3_off + dir_meta_off)
    dir_meta = f.read(dir_meta_len)
    f.seek(romfs_base + lvl3_off + file_meta_off)
    file_meta = f.read(file_meta_len)

    SENTINEL = 0xFFFFFFFF
    files: list[dict[str, Any]] = []
    dirs: list[str] = []
    ext_counts: dict[str, int] = {}
    cro_files: list[str] = []

    def walk_dir(off: int, prefix: str) -> None:
        if off == SENTINEL or len(files) >= max_entries:
            return
        parent, sibling, child_dir, child_file, _hash_next, name_len = struct.unpack_from(
            "<6I", dir_meta, off
        )
        name = dir_meta[off + 24 : off + 24 + name_len].decode("utf-16-le", "replace")
        cur_path = f"{prefix}/{name}" if name else ""
        if cur_path:
            dirs.append(cur_path)

        # Walk files in this directory
        foff = child_file
        while foff != SENTINEL and len(files) < max_entries:
            _fparent, fsibling, data_off, data_sz, _fhash, fname_len = struct.unpack_from(
                "<IIQQII", file_meta, foff
            )
            fname = file_meta[foff + 32 : foff + 32 + fname_len].decode("utf-16-le", "replace")
            full_path = f"{cur_path}/{fname}" if cur_path else f"/{fname}"
            ext = Path(fname).suffix.lower() or "(no-ext)"
            ext_counts[ext] = ext_counts.get(ext, 0) + 1
            if ext in (".cro", ".crs", ".crr"):
                cro_files.append(full_path)
            files.append({
                "path": full_path,
                "offset": romfs_base + lvl3_off + file_data_off + data_off,
                "size": data_sz,
            })
            foff = fsibling

        if child_dir != SENTINEL:
            walk_dir(child_dir, cur_path)
        if sibling != SENTINEL:
            walk_dir(sibling, prefix)

    walk_dir(0, "")
    top_dirs = sorted({d.split("/")[1] for d in dirs if len(d.split("/")) >= 2})
    return {
        "valid": True,
        "level3_offset": hex(romfs_base + lvl3_off),
        "file_data_offset": hex(romfs_base + lvl3_off + file_data_off),
        "dir_count": len(dirs),
        "file_count": len(files),
        "top_level_dirs": top_dirs,
        "extensions": dict(sorted(ext_counts.items(), key=lambda kv: -kv[1])[:25]),
        "cro_modules": cro_files,
        "sample_files": [x["path"] for x in files[:25]],
    }


def inspect_rom(rom_path: Path) -> dict[str, Any]:
    with rom_path.open("rb") as f:
        f.seek(0x100)
        ncsd_magic = f.read(4)
        if ncsd_magic != b"NCSD":
            raise ValueError(f"Expected NCSD magic at 0x100, got {ncsd_magic!r}")

        f.seek(0x120)
        part0_off, part0_len = struct.unpack("<II", f.read(8))
        ncch_base = part0_off * 0x200

        f.seek(ncch_base + 0x100)
        ncch_magic = f.read(4)
        if ncch_magic != b"NCCH":
            raise ValueError(f"Expected NCCH magic at {hex(ncch_base + 0x100)}, got {ncch_magic!r}")

        f.seek(ncch_base + 0x108)
        title_id = struct.unpack("<Q", f.read(8))[0]
        f.seek(ncch_base + 0x150)
        product_code = f.read(16).rstrip(b"\x00").decode("ascii", "replace")
        f.seek(ncch_base + 0x180)
        exhdr_sz = struct.unpack("<I", f.read(4))[0]
        f.seek(ncch_base + 0x188)
        flags = list(f.read(8))
        f.seek(ncch_base + 0x1A0)
        (
            exefs_off,
            exefs_sz,
            exefs_hash_sz,
            _res,
            romfs_off,
            romfs_sz,
            romfs_hash_sz,
        ) = struct.unpack("<7I", f.read(28))

        # ExHeader
        f.seek(ncch_base + 0x200)
        exhdr = f.read(0x800)
        app_title = exhdr[0:8].rstrip(b"\x00").decode("ascii", "replace")
        sci_flags = exhdr[0x0D]
        text_addr, text_pages, text_sz = struct.unpack_from("<3I", exhdr, 0x10)
        stack_sz = struct.unpack_from("<I", exhdr, 0x1C)[0]
        ro_addr, ro_pages, ro_sz = struct.unpack_from("<3I", exhdr, 0x20)
        data_addr, data_pages, data_sz = struct.unpack_from("<3I", exhdr, 0x30)
        bss_sz = struct.unpack_from("<I", exhdr, 0x3C)[0]

        arm11_caps = exhdr[0x200:0x370]
        services = []
        for i in range(34):
            s = arm11_caps[0x50 + i * 8 : 0x50 + (i + 1) * 8].rstrip(b"\x00")
            if s:
                services.append(s.decode("ascii", "replace"))

        # ExeFS files
        exefs_base = ncch_base + exefs_off * 0x200
        f.seek(exefs_base)
        exefs_entries = []
        for _ in range(10):
            name = f.read(8).rstrip(b"\x00").decode("ascii", "replace")
            off, sz = struct.unpack("<II", f.read(8))
            if name:
                exefs_entries.append({"name": name, "offset": hex(off), "size": sz})

        romfs_info = parse_romfs_listing(f, ncch_base + romfs_off * 0x200)

    return {
        "rom_file": rom_path.name,
        "rom_size_bytes": rom_path.stat().st_size,
        "title_id": f"{title_id:016x}",
        "product_code": product_code,
        "app_title": app_title,
        "decrypted": bool(flags[7] & 0x04),
        "code_compressed": bool(sci_flags & 0x01),
        "sd_application": bool(sci_flags & 0x02),
        "sections": {
            "text": {"addr": hex(text_addr), "pages": text_pages, "size": hex(text_sz)},
            "ro": {"addr": hex(ro_addr), "pages": ro_pages, "size": hex(ro_sz)},
            "data": {"addr": hex(data_addr), "pages": data_pages, "size": hex(data_sz)},
            "bss": {"addr": hex(data_addr + data_pages * 0x1000), "size": hex(bss_sz)},
            "stack": {"size": hex(stack_sz)},
        },
        "services": services,
        "exefs": {
            "offset": hex(exefs_base),
            "size": hex(exefs_sz * 0x200),
            "entries": exefs_entries,
        },
        "romfs": {
            "offset": hex(ncch_base + romfs_off * 0x200),
            "size": hex(romfs_sz * 0x200),
            **romfs_info,
        },
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Inspect 3DS ROM ExHeader, ExeFS, and RomFS.")
    parser.add_argument("rom", type=Path, help="Path to decrypted .3ds ROM")
    parser.add_argument("--json", type=Path, default=None, help="Optional output JSON path")
    args = parser.parse_args()

    info = inspect_rom(args.rom)
    rendered = json.dumps(info, indent=2, ensure_ascii=False)
    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(rendered, encoding="utf-8")
        print(f"Wrote ROM report to {args.json}")
    else:
        print(rendered)
    return 0


if __name__ == "__main__":
    sys.exit(main())
