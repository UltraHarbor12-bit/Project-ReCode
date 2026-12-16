#!/usr/bin/env python3
"""
Project Re:Code — Exclusive Mod Format Composer, Installer & ROM Variant Detector.

Mod Format (`project-recode-mod-v1`):
  A mod is either a directory `mods/<mod-id>/` or a `.recode` archive (standard ZIP).
  Contents:
    - `mod.json`     : Manifest (id, name, version, author, type, language, compatible_roms, priority, description)
    - `arcv/...`     : Loose file overrides injected cleanly into `ARCV0.BIN` + `ARCVINFO.BIN` (e.g. `arcv/Keep/LanguageKeep_jp.res`)
    - `romfs/...`    : Direct LayeredFS RomFS replacements (e.g. `romfs/library/font.img`)
    - `romfs_ext/...`: `.bps` / `.ips` patches over RomFS files
    - `exefs/...`    : Optional `code.ips` / `code.bps` / `exheader.bin`
    - `textures/...` : Optional HD texture overrides

Usage:
  recode_mod_composer.py detect-rom <rom.3ds>
  recode_mod_composer.py install <package.recode> --mods-dir mods
  recode_mod_composer.py pack <mod_dir> <output.recode>
  recode_mod_composer.py stage --rom <rom.3ds> --mods-dir mods --data-dir data --enabled id1,id2
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import struct
import sys
import zipfile
import zlib
from pathlib import Path

TITLE_ID_UPPER = "00040000000AFC00"


def find_romfs_files(rom_path: Path) -> tuple[int, dict[str, tuple[int, int]]]:
    """Locate RomFS Level-3 data base and return {filename: (abs_offset, size)} for top-level & library files."""
    files: dict[str, tuple[int, int]] = {}
    with rom_path.open("rb") as f:
        magic = f.read(0x104)
        if len(magic) < 0x104:
            raise ValueError("File too small to be a 3DS ROM")
        if magic[0x100:0x104] == b"NCSD":
            f.seek(0x120)
            part0_off = struct.unpack("<I", f.read(4))[0] * 0x200
        elif magic[0x100:0x104] == b"NCCH":
            part0_off = 0
        else:
            raise ValueError(f"Unsupported 3DS container magic: {magic[0x100:0x104]!r}")

        f.seek(part0_off + 0x1B0)
        romfs_off, _ = struct.unpack("<II", f.read(8))
        l3 = part0_off + romfs_off * 0x200 + 0x1000

        f.seek(l3)
        hdr = struct.unpack("<10I", f.read(0x28))
        f_meta_o, f_meta_s, data_o = hdr[7], hdr[8], hdr[9]
        f.seek(l3 + f_meta_o)
        ftab = f.read(f_meta_s)
        pos = 0
        while pos + 0x20 <= len(ftab):
            _par, _sib, off, sz, _hnext, nlen = struct.unpack_from("<IIQQII", ftab, pos)
            name = ftab[pos + 0x20 : pos + 0x20 + nlen].decode("utf-16le", "replace")
            files[name] = (l3 + data_o + off, sz)
            pos += 0x20 + ((nlen + 3) & ~3)
    return part0_off, files


def detect_rom_variant(rom_path: Path) -> dict[str, object]:
    """Identify whether a 3DS ROM is JP Original or EN (Operation Decoded) by inspecting LanguageKeep_jp.res."""
    part0_off, romfs = find_romfs_files(rom_path)
    with rom_path.open("rb") as f:
        f.seek(part0_off + 0x108)
        program_id = struct.unpack("<Q", f.read(8))[0]
        f.seek(part0_off + 0x150)
        product_code = f.read(16).split(b"\x00", 1)[0].decode("ascii", "replace")

        variant = "unknown"
        label = "Desconocida"
        if "ARCVINFO.BIN" in romfs and "ARCV0.BIN" in romfs:
            info_off, info_sz = romfs["ARCVINFO.BIN"]
            arcv0_off, _ = romfs["ARCV0.BIN"]
            f.seek(info_off)
            info = f.read(info_sz)
            magic, _ver, count, align, _total = struct.unpack_from("<4sIIII", info, 0)
            if magic == b"VCRA":
                for i in range(count):
                    e = struct.unpack_from("<8I", info, 0x14 + i * 32)
                    noff = e[6]
                    name = info[noff : info.index(b"\x00", noff)].decode("ascii", "replace")
                    if name == "Keep/LanguageKeep_jp.res":
                        f.seek(arcv0_off + e[7] * align)
                        blob = f.read(e[4])
                        raw = zlib.decompress(blob) if e[4] != e[5] else blob  # e[2] is NOT the zlib flag
                        # Operation Decoded replaces JP text with English strings like "Railroad Plains" / "Meat" / "Digivice"
                        en_hits = sum(
                            1
                            for kw in (b"Railroad Plains", b"Restore Disc", b"Digi-Meat", b"Training Gym", b"File City")
                            if kw in raw or kw.decode().encode("utf-16le") in raw
                        )
                        if en_hits >= 2:
                            variant = "en"
                            label = "EN (Operation Decoded)"
                        else:
                            variant = "jp"
                            label = "JP (Original Japonesa)"
                        break

    return {
        "path": str(rom_path),
        "program_id": f"{program_id:016X}",
        "product_code": product_code,
        "variant": variant,
        "label": label,
    }


def load_mod_manifest(mod_dir: Path) -> dict[str, object]:
    mf = mod_dir / "mod.json"
    if not mf.is_file():
        return {
            "id": mod_dir.name,
            "name": mod_dir.name,
            "version": "1.0.0",
            "author": "Unknown",
            "type": "mod",
            "language": "",
            "compatible_roms": ["jp", "en"],
            "priority": 50,
            "description": "",
        }
    data = json.loads(mf.read_text(encoding="utf-8"))
    data.setdefault("id", mod_dir.name)
    data.setdefault("priority", 50)
    return data


def compute_fingerprint(rom_path: Path, mod_dirs: list[Path]) -> str:
    h = hashlib.sha256()
    st = rom_path.stat()
    h.update(f"rom:{rom_path.resolve()}:{st.st_size}:{st.st_mtime_ns}\n".encode())
    # a new composer version (e.g. MARV record handling) must re-stage
    h.update(hashlib.sha256(Path(__file__).read_bytes()).digest())
    for mdir in mod_dirs:
        h.update(f"mod:{mdir.name}\n".encode())
        for p in sorted(mdir.rglob("*")):
            if p.is_file():
                pst = p.stat()
                rel = p.relative_to(mdir).as_posix()
                h.update(f"  {rel}:{pst.st_size}:{pst.st_mtime_ns}\n".encode())
    return h.hexdigest()


# ---------------------------------------------------------------------------
# MARV memory-layout records (ARCVINFO.BIN, table of 0x20-byte records after the entry table):
#   "MARV", 1, main_size, main_align(0x10), vram_size, vram_align, count, end
# The game sizes its load buffers from these records and locates a KCAP's VRAM tail at
# align(main_size, vram_align), NOT from the file. Every override must update ITS record.
# The record usually sits at e[0] + 0x20, but NOT always (e.g. map/tow01.res's record sits in
# Apartment_text.pack's slot), so records are matched by CONTENT: the record whose
# (main_size, vram_size) equals the original file's layout. Never trust the slot position.
# ---------------------------------------------------------------------------
MARV_TABLE = 0x1D1E0


def _layout_from(head: bytes, raw_size: int) -> tuple[int, int]:
    """(main_size, vram_size) of a file from its first bytes and total size."""
    if head[:4] == b"KCAP" and len(head) >= 12:
        main = struct.unpack_from("<I", head, 8)[0]
        if raw_size > main:
            return main, raw_size - ((main + 0x7F) & ~0x7F)
        return main, 0
    return raw_size, 0


def _layout(raw: bytes) -> tuple[int, int]:
    return _layout_from(raw[:16], len(raw))


def all_layouts(src, arcv0_off: int, info: bytes, count: int, align: int) -> dict[str, tuple[int, int]]:
    """Layout of every file in the archive (reads only the first bytes of each file)."""
    out = {}
    for i in range(count):
        e = struct.unpack_from("<8I", info, 0x14 + i * 32)
        name = info[e[6] : info.index(b"\x00", e[6])].decode("ascii", "replace")
        src.seek(arcv0_off + e[7] * align)
        blob = src.read(min(e[4], 4096))
        try:
            head = zlib.decompressobj().decompress(blob, 16) if e[4] != e[5] else blob[:16]
        except zlib.error:
            head = blob[:16]
        out[name] = _layout_from(head, e[5])
    return out


def marv_records(info: bytes) -> dict[int, list[int]]:
    recs = {}
    off = MARV_TABLE
    while off + 0x20 <= len(info) and info[off : off + 4] == b"MARV":
        recs[off] = list(struct.unpack_from("<8I", info, off))
        off += 0x20
    return recs


def equalize_shared_layouts(raws: dict[str, bytes], layouts: dict[str, tuple[int, int]]) -> dict[str, bytes]:
    """Files that shared one MARV layout (and so possibly one record) must keep sharing it: pad the
    smaller KCAPs (no VRAM tail) with zeros after their last entry up to the largest new size."""
    groups: dict[tuple[int, int], list[str]] = {}
    for name, lay in layouts.items():
        groups.setdefault(lay, []).append(name)
    out = dict(raws)
    for lay, names in groups.items():
        if len(names) < 2 or not all(n in raws for n in names):
            continue
        sizes = {n: _layout(raws[n]) for n in names}
        if len(set(sizes.values())) == 1:
            continue
        if any(v[1] or raws[n][:4] != b"KCAP" or len(raws[n]) != v[0] for n, v in sizes.items()):
            continue  # only plain KCAPs without VRAM tail are padded
        target = max(v[0] for v in sizes.values())
        for n in names:
            b = bytearray(raws[n])
            if len(b) < target:
                b.extend(b"\x00" * (target - len(b)))
                struct.pack_into("<I", b, 8, target)
                out[n] = bytes(b)
        print(f"  [MARV] padded {', '.join(names)} to a common size {target:#x} (shared record)")
    return out


def apply_marv_updates(info: bytearray, orig_info: bytes, layouts: dict[str, tuple[int, int]],
                       new_layouts: dict[str, tuple[int, int]]) -> list[str]:
    """Update the record(s) describing each overridden file. Ambiguous cases are left untouched."""
    recs = marv_records(orig_info)
    by_layout: dict[tuple[int, int], list[str]] = {}
    for name, lay in layouts.items():
        by_layout.setdefault(lay, []).append(name)
    notes = []
    done: set[tuple[int, int]] = set()
    for name, new in sorted(new_layouts.items()):
        old = layouts[name]
        if old == new or old in done:
            continue
        cands = [off for off, r in recs.items() if (r[2], r[4]) == old]
        owners = by_layout.get(old, [name])
        news = {new_layouts.get(o) for o in owners}
        if not cands:
            notes.append(f"{name}: no MARV record with layout {old[0]:#x}/{old[1]:#x} (left as is)")
            continue
        if len(news) != 1 or None in news:
            notes.append(f"{name}: layout shared with non-overridden/different files {owners} (left as is)")
            continue
        for off in cands:
            r = list(recs[off])
            r[7] = new[0] + (r[7] - r[2])
            r[2], r[4] = new
            struct.pack_into("<8I", info, off, *r)
        done.add(old)
        notes.append(f"{name}: MARV {old[0]:#x}/{old[1]:#x} -> {new[0]:#x}/{new[1]:#x} ({len(cands)} record(s))")
    return notes


def build_patched_arcv(rom_path: Path, arcv_overrides: dict[str, Path], out_romfs_dir: Path) -> int:
    """Stream base ARCV0.BIN in 1 MiB chunks (< 4 MiB RAM!) and append sector-aligned overrides,
    updating ARCVINFO.BIN entry metadata cleanly."""
    _, romfs = find_romfs_files(rom_path)
    info_off, info_sz = romfs["ARCVINFO.BIN"]
    arcv0_off, arcv0_sz = romfs["ARCV0.BIN"]

    with rom_path.open("rb") as f:
        f.seek(info_off)
        info = bytearray(f.read(info_sz))

    magic, _ver, count, align, _total = struct.unpack_from("<4sIIII", info, 0)
    if magic != b"VCRA":
        raise RuntimeError(f"Unexpected ARCVINFO magic: {magic!r}")

    # Build lookup map: lowercase internal path -> entry index
    entry_index: dict[str, int] = {}
    for i in range(count):
        e = struct.unpack_from("<8I", info, 0x14 + i * 32)
        noff = e[6]
        name = info[noff : info.index(b"\x00", noff)].decode("ascii", "replace")
        entry_index[name.lower()] = i

    matched: list[tuple[int, str, Path]] = []
    for rel_path, disk_path in sorted(arcv_overrides.items()):
        idx = entry_index.get(rel_path.lower())
        if idx is None:
            print(f"[WARN] arcv override '{rel_path}' not found in ARCVINFO.BIN — skipping", file=sys.stderr)
            continue
        matched.append((idx, rel_path, disk_path))

    if not matched:
        return 0

    out_romfs_dir.mkdir(parents=True, exist_ok=True)
    out_arcv0 = out_romfs_dir / "ARCV0.BIN"
    out_info = out_romfs_dir / "ARCVINFO.BIN"

    # Stream copy original ARCV0.BIN in 1 MiB chunks (low RAM for 4 GB systems)
    with rom_path.open("rb") as src, out_arcv0.open("wb") as dst:
        src.seek(arcv0_off)
        remaining = arcv0_sz
        while remaining > 0:
            chunk = src.read(min(1024 * 1024, remaining))
            if not chunk:
                break
            dst.write(chunk)
            remaining -= len(chunk)

        # Pad to sector alignment (`align`, typically 0x800)
        cur_pos = dst.tell()
        pad = (align - (cur_pos % align)) % align
        if pad:
            dst.write(b"\x00" * pad)
            cur_pos += pad

        orig_info = bytes(info)
        layouts = all_layouts(src, arcv0_off, orig_info, count, align)
        new_layouts: dict[str, tuple[int, int]] = {}
        raws = equalize_shared_layouts({rel: disk.read_bytes() for _, rel, disk in matched}, layouts)
        for idx, rel_path, disk_path in matched:
            raw_bytes = raws[rel_path]
            e = list(struct.unpack_from("<8I", info, 0x14 + idx * 32))
            # The zlib flag is "comp_size != raw_size" (e[2] is not it: 39 entries have e[2]=0 and are zlib)
            was_compressed = e[4] != e[5]
            if was_compressed:
                payload = zlib.compress(raw_bytes, 6)
            else:
                payload = raw_bytes

            new_sector = cur_pos // align
            dst.write(payload)
            cur_pos += len(payload)
            pad = (align - (cur_pos % align)) % align
            if pad:
                dst.write(b"\x00" * pad)
                cur_pos += pad

            new_layouts[rel_path] = _layout(raw_bytes)

            # Update entry: comp_size (e[4]), raw_size (e[5]), sector_offset (e[7])
            e[4] = len(payload)
            e[5] = len(raw_bytes)
            e[7] = new_sector
            struct.pack_into("<8I", info, 0x14 + idx * 32, *e)
            print(f"  [ARCV] patched {rel_path} ({len(raw_bytes):,} B -> {len(payload):,} B @ sector 0x{new_sector:X})")

    notes = apply_marv_updates(info, orig_info, layouts, new_layouts)
    for n in notes:
        print(f"  [MARV] {n}")
    print(f"  [ARCV] MARV memory-layout records updated for {sum(1 for n in notes if ': MARV ' in n)} file layouts")
    out_info.write_bytes(info)
    return len(matched)


def stage_mods(rom_path: Path, mods_dir: Path, data_dir: Path, enabled_ids: list[str]) -> int:
    target_dir = data_dir / "mods" / TITLE_ID_UPPER
    state_file = target_dir / ".recode_state.json"

    # Resolve enabled mod directories sorted by priority ascending (higher priority wins on conflict)
    resolved: list[tuple[int, Path]] = []
    rom_variant = None
    for mod_id in enabled_ids:
        mod_id = mod_id.strip()
        if not mod_id:
            continue
        mdir = mods_dir / mod_id
        if mdir.is_dir():
            mf = load_mod_manifest(mdir)
            compat = [str(c).lower() for c in mf.get("compatible_roms", ["jp", "en"])]
            if rom_variant is None:
                try:
                    rom_variant = str(detect_rom_variant(rom_path).get("variant", "unknown"))
                except Exception:
                    rom_variant = "unknown"
            if rom_variant != "unknown" and rom_variant not in compat:
                print(f"[MODS][WARN] '{mod_id}' is not compatible with this ROM ({rom_variant.upper()}; "
                      f"mod supports {', '.join(c.upper() for c in compat)}) — skipped.", file=sys.stderr)
                continue
            resolved.append((int(mf.get("priority", 50)), mdir))
    resolved.sort(key=lambda pair: (pair[0], pair[1].name))
    ordered_dirs = [p for _, p in resolved]

    if not ordered_dirs:
        if target_dir.exists():
            shutil.rmtree(target_dir, ignore_errors=True)
        print("[MODS] 0 mods enabled — clean vanilla/base ROM.")
        return 0

    fp = compute_fingerprint(rom_path, ordered_dirs)
    if state_file.is_file():
        try:
            prev = json.loads(state_file.read_text(encoding="utf-8"))
            if prev.get("fingerprint") == fp:
                print(f"[MODS] Cache hit ({len(ordered_dirs)} mod(s) staged, 0 ms).")
                return 0
        except Exception:
            pass

    if target_dir.exists():
        shutil.rmtree(target_dir, ignore_errors=True)
    target_dir.mkdir(parents=True, exist_ok=True)

    arcv_overrides: dict[str, Path] = {}
    copied_files = 0

    for mdir in ordered_dirs:
        print(f"[MODS] Applying mod: {mdir.name}")
        for sub in ("romfs", "romfs_ext", "exefs", "textures"):
            src_sub = mdir / sub
            if not src_sub.is_dir():
                continue
            for p in src_sub.rglob("*"):
                if p.is_file():
                    rel = p.relative_to(src_sub)
                    dst = target_dir / sub / rel
                    dst.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(p, dst)
                    copied_files += 1
        exhdr = mdir / "exheader.bin"
        if exhdr.is_file():
            shutil.copy2(exhdr, target_dir / "exheader.bin")
            copied_files += 1

        arcv_dir = mdir / "arcv"
        if arcv_dir.is_dir():
            for p in arcv_dir.rglob("*"):
                if p.is_file():
                    rel = p.relative_to(arcv_dir).as_posix()
                    arcv_overrides[rel] = p

    arcv_count = 0
    if arcv_overrides:
        arcv_count = build_patched_arcv(rom_path, arcv_overrides, target_dir / "romfs")

    state_file.write_text(
        json.dumps(
            {
                "fingerprint": fp,
                "enabled": [p.name for p in ordered_dirs],
                "copied_files": copied_files,
                "arcv_overrides": arcv_count,
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    print(f"[MODS] Staged {len(ordered_dirs)} mod(s): {copied_files} direct files, {arcv_count} ARCV0 overrides.")
    return 0


def install_recode_package(pkg_path: Path, mods_dir: Path) -> int:
    if not pkg_path.is_file():
        print(f"[ERROR] Package not found: {pkg_path}", file=sys.stderr)
        return 1
    with zipfile.ZipFile(pkg_path, "r") as zf:
        names = zf.namelist()
        # Determine mod id from mod.json (either at zip root or inside a single top folder)
        manifest_member = next((n for n in names if n == "mod.json" or n.endswith("/mod.json")), None)
        strip_prefix = ""
        mod_id = pkg_path.stem
        if manifest_member:
            if "/" in manifest_member:
                strip_prefix = manifest_member.rsplit("/", 1)[0] + "/"
            mf = json.loads(zf.read(manifest_member).decode("utf-8"))
            mod_id = str(mf.get("id") or mod_id)

        dest = mods_dir / mod_id
        if dest.exists():
            shutil.rmtree(dest)
        dest.mkdir(parents=True, exist_ok=True)
        for info in zf.infolist():
            if info.is_dir():
                continue
            rel = info.filename
            if strip_prefix and rel.startswith(strip_prefix):
                rel = rel[len(strip_prefix) :]
            if not rel or rel.startswith("/") or ".." in Path(rel).parts:
                continue
            out = dest / rel
            out.parent.mkdir(parents=True, exist_ok=True)
            with zf.open(info, "r") as src, out.open("wb") as dst:
                shutil.copyfileobj(src, dst)

    print(f"[OK] Installed .recode mod '{mod_id}' into {dest}")
    return 0


def pack_recode_package(mod_dir: Path, out_path: Path) -> int:
    if not (mod_dir / "mod.json").is_file():
        print(f"[ERROR] Missing mod.json in {mod_dir}", file=sys.stderr)
        return 1
    out_path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(out_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
        for p in sorted(mod_dir.rglob("*")):
            if p.is_file():
                zf.write(p, p.relative_to(mod_dir).as_posix())
    print(f"[OK] Packed {mod_dir} -> {out_path} ({out_path.stat().st_size:,} bytes)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Project Re:Code Mod Composer & ROM Detector")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_det = sub.add_parser("detect-rom")
    p_det.add_argument("rom", type=Path)

    p_inst = sub.add_parser("install")
    p_inst.add_argument("package", type=Path)
    p_inst.add_argument("--mods-dir", type=Path, default=Path("mods"))

    p_pack = sub.add_parser("pack")
    p_pack.add_argument("mod_dir", type=Path)
    p_pack.add_argument("output", type=Path)

    p_stage = sub.add_parser("stage")
    p_stage.add_argument("--rom", type=Path, required=True)
    p_stage.add_argument("--mods-dir", type=Path, default=Path("mods"))
    p_stage.add_argument("--data-dir", type=Path, default=Path("data"))
    p_stage.add_argument("--enabled", type=str, default="")

    args = parser.parse_args()
    if args.cmd == "detect-rom":
        print(json.dumps(detect_rom_variant(args.rom), ensure_ascii=False))
        return 0
    if args.cmd == "install":
        return install_recode_package(args.package, args.mods_dir)
    if args.cmd == "pack":
        return pack_recode_package(args.mod_dir, args.output)
    if args.cmd == "stage":
        ids = [s for s in args.enabled.split(",") if s.strip()]
        return stage_mods(args.rom, args.mods_dir, args.data_dir, ids)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
