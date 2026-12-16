#!/usr/bin/env python3
"""
Project Re:Code — Lossless BTX / KCAP / ARCV0 Text Parser & Rebuilder
for Digimon World Re:Digitize Decode (3DS, CTR-P-ADJJ).

Supports all 4 text container layouts in ARCV0.BIN:
  1. Keep/LanguageKeep_jp.res : Outer KCAP -> Inner KCAP -> 43 raw BTX blocks
  2. map/text/*_text.pack     : KCAP -> N entries of [u32 btx_sz][BTX][trailing data]
  3. BattleEvent/*.bin        : standalone [u32 btx_sz][BTX][trailing data]
  4. camp/EndrollPack.pack    : KCAP (with VRAM tail) -> entry[7] is raw BTX
"""

from __future__ import annotations

import struct
import sys
import zlib
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "mod-tools"))
from recode_mod_composer import find_romfs_files  # noqa: E402

BTX_MAGIC = b"BTX "
KCAP_MAGIC = b"KCAP"


def align_up(n: int, a: int) -> int:
    return (n + a - 1) & ~(a - 1)


@dataclass
class BtxBlock:
    header_prefix: bytes  # bytes [0 .. entries_off], including BTX magic, ver, sub_hdr_off, sub_ver, nstr
    sub_hdr_off: int
    entries: list[tuple[int, str]]  # [(str_id, text)]
    str_align: int = 4  # alignment of each string in the original pool (LanguageKeep uses 2)


def parse_btx(data: bytes) -> BtxBlock:
    if len(data) < 0x14 or data[:4] != BTX_MAGIC:
        raise ValueError(f"Not a BTX block: {data[:8]!r}")
    ver, sub_hdr_off = struct.unpack_from("<II", data, 4)
    if ver != 1 or sub_hdr_off not in (0x0C, 0x10):
        raise ValueError(f"Unsupported BTX ver={ver} sub_hdr_off=0x{sub_hdr_off:X}")
    sub_ver, nstr = struct.unpack_from("<II", data, sub_hdr_off)
    entries_off = sub_hdr_off + 8
    header_prefix = data[:entries_off]
    entries: list[tuple[int, str]] = []
    str_align = 4
    for i in range(nstr):
        epos = entries_off + i * 8
        sid, roff = struct.unpack_from("<II", data, epos)
        sp = epos + roff
        if sp % 4:
            str_align = 2
        if sp > len(data):
            raise ValueError(f"BTX string {i} OOB: 0x{sp:X} > 0x{len(data):X}")
        ep = sp
        while ep + 1 < len(data) and (data[ep] != 0 or data[ep + 1] != 0):
            ep += 2
        text = data[sp:ep].decode("utf-16le")
        entries.append((sid, text))
    return BtxBlock(header_prefix=header_prefix, sub_hdr_off=sub_hdr_off, entries=entries, str_align=str_align)


def build_btx(block: BtxBlock, pad_to: int = 4, str_align: int | None = None, dedup_empty: bool = False) -> bytes:
    """Rebuild a BTX block cleanly. Every entry offset is relative to its own table entry.
    String alignment defaults to the one detected in the original block (2 or 4)."""
    if str_align is None:
        str_align = block.str_align
    nstr = len(block.entries)
    entries_off = block.sub_hdr_off + 8
    hdr = bytearray(block.header_prefix)
    struct.pack_into("<I", hdr, block.sub_hdr_off + 4, nstr)

    # Build string pool sequentially with str_align-byte alignment per string
    str_pool = bytearray()
    offsets: list[int] = []
    pool_base = entries_off + nstr * 8
    seen: dict[str, int] = {}

    for _sid, text in block.entries:
        if dedup_empty and text == "" and "" in seen:
            offsets.append(seen[""])
            continue
        cur_abs = pool_base + len(str_pool)
        if str_align > 1 and (cur_abs % str_align) != 0:
            str_pool.extend(b"\x00" * (str_align - (cur_abs % str_align)))
            cur_abs = pool_base + len(str_pool)
        if dedup_empty and text == "":
            seen[""] = cur_abs
        offsets.append(cur_abs)
        str_pool.extend(text.encode("utf-16le"))
        str_pool.extend(b"\x00\x00")

    out = bytearray(hdr)
    for i, ((sid, _), abs_off) in enumerate(zip(block.entries, offsets)):
        epos = entries_off + i * 8
        rel_off = abs_off - epos
        out.extend(struct.pack("<II", sid, rel_off))
    out.extend(str_pool)
    if pad_to > 1:
        rem = len(out) % pad_to
        if rem:
            out.extend(b"\x00" * (pad_to - rem))
    return bytes(out)


@dataclass
class KcapArchive:
    header_raw: bytes  # bytes [0 .. off1]
    off1: int
    off2: int
    entry_align: int
    entries: list[bytes | None]  # None means empty slot (off=0, sz=0)
    tail_vram: bytes  # non-empty for containers like EndrollPack.pack / GlobalKeepRes.res
    vram_align: int
    orig_total: int = 0  # original header total_sz; with a VRAM tail the game expects the tail at the SAME offset


def parse_kcap(data: bytes) -> KcapArchive:
    if len(data) < 0x20 or data[:4] != KCAP_MAGIC:
        raise ValueError(f"Not a KCAP: {data[:8]!r}")
    ver, total_sz, unk, cnt, f1, off1, off2 = struct.unpack_from("<7I", data, 4)
    if ver != 1:
        raise ValueError(f"Unsupported KCAP version {ver}")
    entries: list[bytes | None] = []
    min_nonzero_off = None
    entry_offs: list[int] = []
    for i in range(cnt):
        eo, es = struct.unpack_from("<II", data, off1 + i * 8)
        if eo == 0 and es == 0:
            entries.append(None)
        else:
            entries.append(data[eo : eo + es])
            entry_offs.append(eo)
            if min_nonzero_off is None or eo < min_nonzero_off:
                min_nonzero_off = eo

    # Detect entry alignment (16 if all non-zero offsets are 16-byte aligned, else 8 or 4)
    if entry_offs and all((o % 16) == 0 for o in entry_offs):
        entry_align = 16
    elif entry_offs and all((o % 8) == 0 for o in entry_offs):
        entry_align = 8
    else:
        entry_align = 4

    # Detect VRAM tail (bytes after total_sz aligned to 0x80)
    tail_vram = b""
    vram_align = 0x80
    if len(data) > total_sz:
        # Find exact VRAM start (usually align_up(total_sz, 0x80))
        vstart = align_up(total_sz, 0x80)
        if vstart <= len(data) and all(b == 0 for b in data[total_sz:vstart]):
            tail_vram = data[vstart:]
        else:
            vram_align = 1
            tail_vram = data[total_sz:]

    return KcapArchive(
        header_raw=data[:off1],
        off1=off1,
        off2=off2,
        entry_align=entry_align,
        entries=entries,
        tail_vram=tail_vram,
        vram_align=vram_align,
        orig_total=total_sz,
    )


def build_kcap(arc: KcapArchive) -> bytes:
    cnt = len(arc.entries)
    table_end = arc.off1 + cnt * 8
    data_start = align_up(table_end, arc.entry_align)
    if data_start == table_end and arc.entry_align == 16 and (table_end % 16) == 0:
        pass

    buf = bytearray(arc.header_raw)
    buf.extend(b"\x00" * (data_start - len(buf)))

    meta: list[tuple[int, int]] = []
    for idx, entry in enumerate(arc.entries):
        if entry is None:
            meta.append((0, 0))
            continue
        cur = align_up(len(buf), arc.entry_align)
        if cur > len(buf):
            buf.extend(b"\x00" * (cur - len(buf)))
        meta.append((len(buf), len(entry)))
        buf.extend(entry)

    if arc.tail_vram and arc.orig_total:
        # The game locates the VRAM tail at its ORIGINAL position (verified in-game: growing the
        # data area by 0x400 shifted every font texture). Keep total_sz / tail offset identical.
        if len(buf) > arc.orig_total:
            raise ValueError(f"KCAP data area grew {len(buf) - arc.orig_total:#x} bytes; the VRAM tail would move")
        buf.extend(b"\x00" * (arc.orig_total - len(buf)))
    total_sz = len(buf)
    # Write total_sz and count into header
    struct.pack_into("<I", buf, 8, total_sz)
    struct.pack_into("<I", buf, 16, cnt)
    for i, (eo, es) in enumerate(meta):
        struct.pack_into("<II", buf, arc.off1 + i * 8, eo, es)

    if arc.tail_vram:
        vstart = align_up(len(buf), arc.vram_align)
        if vstart > len(buf):
            buf.extend(b"\x00" * (vstart - len(buf)))
        buf.extend(arc.tail_vram)

    return bytes(buf)


def parse_wrapped_btx(data: bytes) -> tuple[BtxBlock, bytes]:
    """Parse [u32 btx_sz][BTX block][trailing bytes]."""
    btx_sz = struct.unpack_from("<I", data, 0)[0]
    btx_raw = data[4 : 4 + btx_sz]
    trailing = data[4 + btx_sz :]
    return parse_btx(btx_raw), trailing


def build_wrapped_btx(block: BtxBlock, trailing: bytes) -> bytes:
    btx_raw = build_btx(block, pad_to=4)
    return struct.pack("<I", len(btx_raw)) + btx_raw + trailing


class ArcvReader:
    """Streaming reader for ARCVINFO.BIN + ARCV0.BIN inside a .3ds ROM."""

    def __init__(self, rom_path: Path):
        self.rom_path = rom_path
        _, rf = find_romfs_files(rom_path)
        self.info_off, self.info_sz = rf["ARCVINFO.BIN"]
        self.arcv0_off, _ = rf["ARCV0.BIN"]
        with rom_path.open("rb") as f:
            f.seek(self.info_off)
            info = f.read(self.info_sz)
        magic, _ver, count, align, _total = struct.unpack_from("<4sIIII", info, 0)
        if magic != b"VCRA":
            raise RuntimeError(f"Bad ARCVINFO magic: {magic!r}")
        self.align = align
        self.entries: dict[str, tuple[int, tuple[int, ...]]] = {}
        for i in range(count):
            e = struct.unpack_from("<8I", info, 0x14 + i * 32)
            noff = e[6]
            name = info[noff : info.index(b"\x00", noff)].decode("ascii", "replace")
            self.entries[name] = (i, e)

    def read_file(self, name: str) -> bytes:
        _, e = self.entries[name]
        with self.rom_path.open("rb") as f:
            f.seek(self.arcv0_off + e[7] * self.align)
            blob = f.read(e[4])
        return zlib.decompress(blob) if e[4] != e[5] else blob


def extract_file_btxs(name: str, raw: bytes) -> list[tuple[str, BtxBlock]]:
    """Extract all BtxBlocks from a supported ARCV file, tagged with stable sub-keys."""
    if name == "Keep/LanguageKeep_jp.res":
        outer = parse_kcap(raw)
        inner = parse_kcap(outer.entries[0])  # type: ignore[arg-type]
        return [(f"btx_{i:02d}", parse_btx(e)) for i, e in enumerate(inner.entries) if e is not None]
    if name.startswith("BattleEvent/") and name.endswith(".bin"):
        blk, _ = parse_wrapped_btx(raw)
        return [("btx_00", blk)]
    if name == "camp/EndrollPack.pack":
        outer = parse_kcap(raw)
        out = []
        for i, e in enumerate(outer.entries):
            if e is not None and e[:4] == BTX_MAGIC:
                out.append((f"btx_{i:02d}", parse_btx(e)))
        return out
    if name.startswith("map/text/") and name.endswith(".pack"):
        outer = parse_kcap(raw)
        out = []
        for i, e in enumerate(outer.entries):
            if e is not None and len(e) >= 12 and e[4:8] == BTX_MAGIC:
                blk, _ = parse_wrapped_btx(e)
                out.append((f"e_{i:04d}", blk))
        return out
    raise ValueError(f"Unsupported text container: {name}")


def rebuild_file_btxs(name: str, raw: bytes, updated_blocks: dict[str, BtxBlock]) -> bytes:
    """Rebuild an ARCV file cleanly with updated BtxBlocks, preserving all non-text data."""
    if name == "Keep/LanguageKeep_jp.res":
        outer = parse_kcap(raw)
        inner = parse_kcap(outer.entries[0])  # type: ignore[arg-type]
        for i, e in enumerate(inner.entries):
            key = f"btx_{i:02d}"
            if e is not None and key in updated_blocks:
                inner.entries[i] = build_btx(updated_blocks[key], pad_to=2)
        outer.entries[0] = build_kcap(inner)
        return build_kcap(outer)
    if name.startswith("BattleEvent/") and name.endswith(".bin"):
        _, trailing = parse_wrapped_btx(raw)
        return build_wrapped_btx(updated_blocks["btx_00"], trailing)
    if name == "camp/EndrollPack.pack":
        outer = parse_kcap(raw)
        for i, e in enumerate(outer.entries):
            key = f"btx_{i:02d}"
            if e is not None and key in updated_blocks:
                outer.entries[i] = build_btx(updated_blocks[key], pad_to=2)
        return build_kcap(outer)
    if name.startswith("map/text/") and name.endswith(".pack"):
        outer = parse_kcap(raw)
        for i, e in enumerate(outer.entries):
            key = f"e_{i:04d}"
            if e is not None and key in updated_blocks:
                _, trailing = parse_wrapped_btx(e)
                outer.entries[i] = build_wrapped_btx(updated_blocks[key], trailing)
        return build_kcap(outer)
    raise ValueError(f"Unsupported text container: {name}")


def list_all_text_files(reader: ArcvReader) -> list[str]:
    files = [
        "Keep/LanguageKeep_jp.res",
        "BattleEvent/battleTutorial.bin",
        "BattleEvent/finisherTutorial.bin",
        "camp/EndrollPack.pack",
    ]
    for name in sorted(reader.entries):
        if name.startswith("map/text/") and name.endswith(".pack"):
            raw = reader.read_file(name)
            if raw[:4] == KCAP_MAGIC and b"BTX \x01\x00\x00\x00" in raw:
                files.append(name)
    return files


def verify_roundtrip(rom_path: Path) -> int:
    reader = ArcvReader(rom_path)
    files = list_all_text_files(reader)
    print(f"Testing lossless round-trip on {len(files)} text files from {rom_path.name}...")
    total_blocks = 0
    total_strings = 0
    mismatches = 0
    for name in files:
        raw = reader.read_file(name)
        blocks = extract_file_btxs(name, raw)
        rebuilt = rebuild_file_btxs(name, raw, dict(blocks))
        # Re-parse rebuilt and verify 100% identical (id, text) tuples + trailing bytes + container integrity!
        blocks2 = extract_file_btxs(name, rebuilt)
        if len(blocks) != len(blocks2):
            print(f"  [FAIL] {name}: block count mismatch {len(blocks)} != {len(blocks2)}")
            mismatches += 1
            continue
        for (k1, b1), (k2, b2) in zip(blocks, blocks2):
            if k1 != k2 or b1.entries != b2.entries or b1.header_prefix != b2.header_prefix:
                print(f"  [FAIL] {name}/{k1}: content mismatch!")
                mismatches += 1
                break
        # Also verify non-BTX data in EndrollPack / BattleEvent / map/text preserved byte-for-byte
        if name == "camp/EndrollPack.pack":
            o1, o2 = parse_kcap(raw), parse_kcap(rebuilt)
            assert o1.tail_vram == o2.tail_vram, "EndrollPack VRAM tail changed!"
            for idx in range(7):
                assert o1.entries[idx] == o2.entries[idx], f"EndrollPack entry {idx} changed!"
        elif name.startswith("BattleEvent/"):
            _, t1 = parse_wrapped_btx(raw)
            _, t2 = parse_wrapped_btx(rebuilt)
            assert t1 == t2, f"{name} trailing script changed!"
        elif name.startswith("map/text/"):
            o1, o2 = parse_kcap(raw), parse_kcap(rebuilt)
            for idx, (e1, e2) in enumerate(zip(o1.entries, o2.entries)):
                if e1 is None:
                    assert e2 is None
                else:
                    _, t1 = parse_wrapped_btx(e1)
                    _, t2 = parse_wrapped_btx(e2)
                    assert t1 == t2, f"{name}[{idx}] trailing script changed!"

        total_blocks += len(blocks)
        total_strings += sum(len(b.entries) for _, b in blocks)

    print(f"Round-trip complete: {len(files)} files, {total_blocks:,} BTX blocks, {total_strings:,} strings, {mismatches} mismatches.")
    return 0 if mismatches == 0 else 1


if __name__ == "__main__":
    rom = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("Digimon World Re-Digitize Decode (Japan) [T-En by Operation Decoded v1.0].3ds")
    raise SystemExit(verify_roundtrip(rom))
