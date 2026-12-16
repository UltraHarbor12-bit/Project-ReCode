#!/usr/bin/env python3
"""
Digimon World Re:Digitize Decode (3DS) — Original HUD Texture Extractor.

Extracts the original PICA200 3DS HUD icons (Digivice, Items, Praise, Scold, Sleep)
and official cyber-circuit Digivice UI frames directly from the game's decrypted ROM
(`ARCV0.BIN` -> `Keep/GlobalKeepRes.res` -> `GMIP/GMIO`) into `assets/hud/*.png`.
"""

from __future__ import annotations

import argparse
import struct
import sys
import zlib
from pathlib import Path


def decode_pica_surface(raw: bytes, pw: int, ph: int, pica_fmt: int) -> bytes:
    """Decode an 8x8 Morton-swizzled PICA200 texture of padded dimensions (pw x ph) to RGBA8."""
    out = bytearray(pw * ph * 4)
    tiles_x = pw // 8
    tiles_y = ph // 8
    for ty in range(tiles_y):
        for tx in range(tiles_x):
            t_idx = ty * tiles_x + tx
            for i in range(64):
                lx = (i & 1) | ((i >> 1) & 2) | ((i >> 2) & 4)
                ly = ((i >> 1) & 1) | ((i >> 2) & 2) | ((i >> 3) & 4)
                x = tx * 8 + lx
                y = ty * 8 + ly
                p_idx = t_idx * 64 + i
                if pica_fmt == 0:  # RGBA8 (ABGR)
                    o = p_idx * 4
                    a, b, g, r = raw[o], raw[o + 1], raw[o + 2], raw[o + 3]
                elif pica_fmt == 2:  # RGBA5551
                    v = struct.unpack_from("<H", raw, p_idx * 2)[0]
                    r = ((v >> 11) & 31) * 255 // 31
                    g = ((v >> 6) & 31) * 255 // 31
                    b = ((v >> 1) & 31) * 255 // 31
                    a = 255 if (v & 1) else 0
                elif pica_fmt == 4:  # RGBA4
                    v = struct.unpack_from("<H", raw, p_idx * 2)[0]
                    r = ((v >> 12) & 15) * 17
                    g = ((v >> 8) & 15) * 17
                    b = ((v >> 4) & 15) * 17
                    a = (v & 15) * 17
                else:
                    r = g = b = a = 0
                dst = (y * pw + x) * 4
                out[dst : dst + 4] = bytes((r, g, b, a))
    return bytes(out)


def crop_rgba(rgba: bytes, src_w: int, x0: int, y0: int, w: int, h: int) -> bytes:
    out = bytearray(w * h * 4)
    for y in range(h):
        s = ((y0 + y) * src_w + x0) * 4
        d = (y * w) * 4
        out[d : d + w * 4] = rgba[s : s + w * 4]
    return bytes(out)


def write_png(path: Path, w: int, h: int, rgba: bytes) -> None:
    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    rows = b"".join(b"\x00" + rgba[y * w * 4 : (y + 1) * w * 4] for y in range(h))
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(png)


def load_global_keep_res(rom_path: Path) -> bytes:
    with rom_path.open("rb") as f:
        f.seek(0x120)
        part0_off, _ = struct.unpack("<II", f.read(8))
        ncch = part0_off * 0x200
        f.seek(ncch + 0x1B0)
        romfs_off, _ = struct.unpack("<II", f.read(8))
        l3 = ncch + romfs_off * 0x200 + 0x1000

        f.seek(l3)
        hdr = struct.unpack("<10I", f.read(0x28))
        f_meta_o, f_meta_s, data_o = hdr[7], hdr[8], hdr[9]
        f.seek(l3 + f_meta_o)
        ftab = f.read(f_meta_s)

        arcv0_abs = arcvinfo_abs = arcvinfo_sz = None
        pos = 0
        while pos + 0x20 <= len(ftab):
            _parent, _sib, off, sz, _hnext, nlen = struct.unpack_from("<IIQQII", ftab, pos)
            name = ftab[pos + 0x20 : pos + 0x20 + nlen].decode("utf-16le", "replace")
            if name == "ARCV0.BIN":
                arcv0_abs = l3 + data_o + off
            elif name == "ARCVINFO.BIN":
                arcvinfo_abs = l3 + data_o + off
                arcvinfo_sz = sz
            pos += 0x20 + ((nlen + 3) & ~3)

        if arcv0_abs is None or arcvinfo_abs is None:
            raise RuntimeError("ARCV0.BIN / ARCVINFO.BIN not found in RomFS")

        f.seek(arcvinfo_abs)
        info = f.read(arcvinfo_sz)
        magic, _ver, count, align, _total = struct.unpack_from("<4sIIII", info, 0)
        if magic != b"VCRA":
            raise RuntimeError(f"Unexpected ARCVINFO magic: {magic!r}")

        for i in range(count):
            e = struct.unpack_from("<8I", info, 0x14 + i * 32)
            noff = e[6]
            name = info[noff : info.index(b"\x00", noff)].decode("ascii", "replace")
            if name == "Keep/GlobalKeepRes.res":
                f.seek(arcv0_abs + e[7] * align)
                return zlib.decompress(f.read(e[4]))

    raise RuntimeError("Keep/GlobalKeepRes.res not found inside ARCVINFO.BIN")


def extract_sprite(data: bytes, sub: bytes, vram_base: int, index: int) -> tuple[int, int, int, int, bytes]:
    goff, _gsz = struct.unpack_from("<II", sub, 0x30 + index * 8)
    u32s = struct.unpack_from("<16I", sub, goff)
    w, h = struct.unpack_from("<HH", sub, goff + 0x14)
    pw, ph = struct.unpack_from("<HH", sub, goff + 0x24)
    pica_fmt = u32s[12]
    data_off = vram_base + u32s[3]
    rgba = decode_pica_surface(data[data_off:], pw, ph, pica_fmt)
    # In PICA200 GMIO, actual image occupies x in [0, w) and y in [ph - h, ph)
    y0 = ph - h
    return w, h, pw, ph, crop_rgba(rgba, pw, 0, y0, w, h)


def main() -> int:
    parser = argparse.ArgumentParser(description="Extract original HUD icons & frames from Digimon World Re:Digitize Decode.")
    parser.add_argument(
        "rom",
        type=Path,
        nargs="?",
        default=Path("Digimon World Re-Digitize Decode (Japan) [T-En by Operation Decoded v1.0].3ds"),
        help="Path to decrypted .3ds ROM",
    )
    parser.add_argument("-o", "--out", type=Path, default=Path("assets/hud"), help="Output directory (default: assets/hud)")
    args = parser.parse_args()

    if not args.rom.exists():
        print(f"[ERROR] ROM not found: {args.rom}", file=sys.stderr)
        return 1

    res = load_global_keep_res(args.rom)
    meta_sz = struct.unpack_from("<I", res, 8)[0]
    vram_base = (meta_sz + 0x7F) & ~0x7F
    off, sz = struct.unpack_from("<II", res, 0x20 + 7 * 8)
    sub = res[off : off + sz]

    # 1. Sprite #102 (104x20): All 5 original exploration HUD icons side by side!
    #    Inspect non-transparent X bands cleanly so each icon is perfectly centered in 20x20.
    w102, h102, _pw, _ph, strip102 = extract_sprite(res, sub, vram_base, 102)
    write_png(args.out / "hud_icons_strip.png", w102, h102, strip102)
    print(f"[ok] hud_icons_strip.png ({w102}x{h102})")

    # Find exact X-spans of each of the 5 icons in strip102 (104x20)
    col_has = []
    for x in range(w102):
        has = any(strip102[(y * w102 + x) * 4 + 3] > 0 for y in range(h102))
        col_has.append(has)
    spans = []
    in_span = False
    start = 0
    for x, has in enumerate(col_has):
        if has and not in_span:
            start = x
            in_span = True
        elif not has and in_span:
            spans.append((start, x))
            in_span = False
    if in_span:
        spans.append((start, w102))
    print(f"     detected {len(spans)} icon spans: {spans}")

    icon_names = ["icon_digivice.png", "icon_items.png", "icon_praise.png", "icon_scold.png", "icon_sleep.png"]
    if len(spans) == 5:
        for name, (x0, x1) in zip(icon_names, spans):
            iw = x1 - x0
            # Place centered into a clean 22x22 square with 1px transparent padding
            box = 22
            out_buf = bytearray(box * box * 4)
            ox = (box - iw) // 2
            oy = (box - h102) // 2
            for y in range(h102):
                for x in range(iw):
                    src = (y * w102 + (x0 + x)) * 4
                    dst = ((oy + y) * box + (ox + x)) * 4
                    out_buf[dst : dst + 4] = strip102[src : src + 4]
            write_png(args.out / name, box, box, bytes(out_buf))
            print(f"[ok] {name} ({box}x{box}, src x={x0}..{x1})")
    else:
        # Fallback fixed 21px stride if spans ever merge
        for idx, name in enumerate(icon_names):
            x0 = idx * 21
            iw = min(20, w102 - x0)
            icon_rgba = crop_rgba(strip102, w102, x0, 0, iw, h102)
            write_png(args.out / name, iw, h102, icon_rgba)
            print(f"[ok] {name} ({iw}x{h102}, fallback x={x0})")

    # 2. Sprite #117 (188x32): Official Digivice metallic cyber-circuit HUD bar
    w117, h117, _, _, bar117 = extract_sprite(res, sub, vram_base, 117)
    write_png(args.out / "hud_cyber_bar.png", w117, h117, bar117)
    print(f"[ok] hud_cyber_bar.png ({w117}x{h117})")

    # 3. Sprite #136 (200x22): Official sleek metallic cyan accent strip
    w136, h136, _, _, bar136 = extract_sprite(res, sub, vram_base, 136)
    write_png(args.out / "hud_accent_bar.png", w136, h136, bar136)
    print(f"[ok] hud_accent_bar.png ({w136}x{h136})")

    # 4. Sprite #1 (452x254): Official beveled metallic slot button box (bottom-right square, auto-trimmed)
    w1, h1, _, _, atlas1 = extract_sprite(res, sub, vram_base, 1)
    slot_x0, slot_y0, slot_w, slot_h = 378, 160, 52, 52
    slot_raw = crop_rgba(atlas1, w1, slot_x0, slot_y0, slot_w, slot_h)
    xs = [x for y in range(slot_h) for x in range(slot_w) if slot_raw[(y * slot_w + x) * 4 + 3] > 16]
    ys = [y for y in range(slot_h) for x in range(slot_w) if slot_raw[(y * slot_w + x) * 4 + 3] > 16]
    tx0, tx1 = min(xs), max(xs) + 1
    ty0, ty1 = min(ys), max(ys) + 1
    slot_rgba = crop_rgba(slot_raw, slot_w, tx0, ty0, tx1 - tx0, ty1 - ty0)
    write_png(args.out / "hud_slot_frame.png", tx1 - tx0, ty1 - ty0, slot_rgba)
    print(f"[ok] hud_slot_frame.png ({tx1 - tx0}x{ty1 - ty0})")

    # 5. Sprite #1 (atlas_1): Original Battle Glove icon (row 4 col 2, 49x47)
    glove_rgba = crop_rgba(atlas1, w1, 56, 158, 49, 47)
    write_png(args.out / "icon_battle.png", 49, 47, glove_rgba)
    print("[ok] icon_battle.png (49x47)")

    # 6. Sprite #104 (128x128): Original Digivice 3x3 icons -> Mail/Digitter (r1c2) & Map Globe (r2c0)
    w104, h104, _, _, atlas104 = extract_sprite(res, sub, vram_base, 104)
    mail_rgba = crop_rgba(atlas104, w104, 85, 42, 43, 43)
    write_png(args.out / "icon_mail.png", 43, 43, mail_rgba)
    print("[ok] icon_mail.png (43x43)")
    map_rgba = crop_rgba(atlas104, w104, 0, 85, 43, 43)
    write_png(args.out / "icon_map.png", 43, 43, map_rgba)
    print("[ok] icon_map.png (43x43)")

    return 0


if __name__ == "__main__":
    sys.exit(main())
