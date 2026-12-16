#!/usr/bin/env python3
"""
Digimon World Re:Digitize Decode (3DS) — ExeFS & BLZ Code Extractor.

Extracts ExeFS entries (.code, banner, icon, logo) and decompresses Nintendo
backwards-LZSS (BLZ) `.code` into a flat binary (`extracted/code_decompressed.bin`)
for static analysis (Ghidra, radare2, symbol scripts) without touching the ROM.
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path


def blz_decompress(data: bytes) -> bytes:
    """Decompress Nintendo 3DS ExeFS .code backwards-LZSS (BLZ) format."""
    if len(data) < 8:
        raise ValueError("Input too small for BLZ footer")

    extra_size = struct.unpack_from("<I", data, len(data) - 4)[0]
    if extra_size == 0:
        return data

    comp_and_hdr = struct.unpack_from("<I", data, len(data) - 8)[0]
    header_size = (comp_and_hdr >> 24) & 0xFF
    buffer_top_and_bottom = comp_and_hdr & 0x00FFFFFF

    if header_size < 8 or buffer_top_and_bottom > len(data):
        raise ValueError("Invalid BLZ footer parameters")

    out_len = len(data) + extra_size
    out = bytearray(out_len)

    prefix_len = len(data) - buffer_top_and_bottom
    out[:prefix_len] = data[:prefix_len]

    in_pos = len(data) - header_size
    out_pos = out_len
    stop_pos = prefix_len

    while in_pos > stop_pos:
        in_pos -= 1
        flags = data[in_pos]
        for _ in range(8):
            if in_pos <= stop_pos:
                break
            if flags & 0x80:
                if in_pos < 2:
                    raise ValueError("Truncated BLZ back-reference")
                in_pos -= 2
                b1 = data[in_pos + 1]
                b0 = data[in_pos]
                length = ((b1 >> 4) & 0x0F) + 3
                disp = (((b1 & 0x0F) << 8) | b0) + 3
                if out_pos < length:
                    raise ValueError("BLZ output underflow")
                for _ in range(length):
                    out_pos -= 1
                    out[out_pos] = out[out_pos + disp]
            else:
                in_pos -= 1
                out_pos -= 1
                out[out_pos] = data[in_pos]
            flags = (flags << 1) & 0xFF

    return bytes(out)


def extract_exefs(rom_path: Path, out_dir: Path) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)
    with rom_path.open("rb") as f:
        f.seek(0x120)
        part0_off, _ = struct.unpack("<II", f.read(8))
        ncch = part0_off * 0x200

        f.seek(ncch + 0x200 + 0x0D)
        sci_flags = f.read(1)[0]
        code_compressed = bool(sci_flags & 0x01)

        f.seek(ncch + 0x1A0)
        exefs_off, _exefs_sz = struct.unpack("<II", f.read(8))
        exefs_base = ncch + exefs_off * 0x200

        f.seek(exefs_base)
        entries = []
        for _ in range(10):
            name = f.read(8).rstrip(b"\x00").decode("ascii", "replace")
            off, sz = struct.unpack("<II", f.read(8))
            if name:
                entries.append((name, off, sz))

        data_base = exefs_base + 0x200
        for name, off, sz in entries:
            f.seek(data_base + off)
            blob = f.read(sz)
            safe_name = name.lstrip(".") + ".bin" if name.startswith(".") else f"{name}.bin"
            dst = out_dir / safe_name
            dst.write_bytes(blob)
            print(f"Extracted {name:8s} -> {dst} ({sz:,} bytes)")

            if name == ".code":
                if code_compressed:
                    raw = blz_decompress(blob)
                    raw_dst = out_dir / "code_decompressed.bin"
                    raw_dst.write_bytes(raw)
                    print(f"Decompressed BLZ .code -> {raw_dst} ({len(raw):,} bytes)")
                else:
                    raw_dst = out_dir / "code_decompressed.bin"
                    raw_dst.write_bytes(blob)
                    print(f"Copied uncompressed .code -> {raw_dst} ({len(blob):,} bytes)")


def main() -> int:
    parser = argparse.ArgumentParser(description="Extract ExeFS & decompress .code from .3ds ROM.")
    parser.add_argument("rom", type=Path, help="Path to decrypted .3ds ROM")
    parser.add_argument("-o", "--out", type=Path, default=Path("extracted/exefs"), help="Output dir")
    args = parser.parse_args()
    extract_exefs(args.rom, args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
