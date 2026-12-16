#!/usr/bin/env python3
"""
Project Re:Code — Original 3DS SMDH Application Icon Extractor.

Decodes the 48x48 Morton-swizzled RGB565 icon directly from `extracted/exefs/icon.bin`
(or directly from a decrypted `.3ds` ROM's ExeFS/icon) and generates:
  - `assets/icons/agumon-icon-48.png`  (exact 48x48 pixel-art RGBA)
  - `assets/icons/agumon-icon.png`     (crisp 256x256 nearest-neighbor RGBA for GUI)
  - `assets/icons/project-recode.ico`  (multi-size Windows .ico: 16, 32, 48, 256)
"""

from __future__ import annotations

import argparse
import struct
import zlib
from collections import deque
from pathlib import Path


def decode_smdh_48x48(smdh: bytes) -> tuple[int, int, bytearray]:
    """Decode the large 48x48 RGB565 Morton-tiled icon at SMDH offset 0x24C0."""
    if len(smdh) < 0x24C0 + 48 * 48 * 2 or smdh[:4] != b"SMDH":
        raise ValueError("Invalid SMDH icon.bin (expected magic 'SMDH' and >= 0x36C0 bytes)")

    raw = smdh[0x24C0 : 0x24C0 + 48 * 48 * 2]
    w, h = 48, 48
    rgba = bytearray(w * h * 4)

    tiles_x, tiles_y = w // 8, h // 8
    for ty in range(tiles_y):
        for tx in range(tiles_x):
            t_idx = ty * tiles_x + tx
            for i in range(64):
                lx = (i & 1) | ((i >> 1) & 2) | ((i >> 2) & 4)
                ly = ((i >> 1) & 1) | ((i >> 2) & 2) | ((i >> 3) & 4)
                x = tx * 8 + lx
                y = ty * 8 + ly
                v = struct.unpack_from("<H", raw, (t_idx * 64 + i) * 2)[0]
                r = ((v >> 11) & 31) * 255 // 31
                g = ((v >> 5) & 63) * 255 // 63
                b = (v & 31) * 255 // 31
                dst = (y * w + x) * 4
                rgba[dst : dst + 4] = bytes((r, g, b, 255))

    return w, h, rgba


def key_outer_white_background(w: int, h: int, rgba: bytearray) -> None:
    """Flood-fill pure/near-white background pixels connected to the border -> transparent alpha,
    preserving any bright highlights enclosed inside Agumon's dark outline."""
    visited = bytearray(w * h)
    q: deque[tuple[int, int]] = deque()

    def is_bg(x: int, y: int) -> bool:
        o = (y * w + x) * 4
        return rgba[o] >= 245 and rgba[o + 1] >= 245 and rgba[o + 2] >= 245

    for x in range(w):
        for y in (0, h - 1):
            if is_bg(x, y) and not visited[y * w + x]:
                visited[y * w + x] = 1
                q.append((x, y))
    for y in range(h):
        for x in (0, w - 1):
            if is_bg(x, y) and not visited[y * w + x]:
                visited[y * w + x] = 1
                q.append((x, y))

    while q:
        cx, cy = q.popleft()
        o = (cy * w + cx) * 4
        rgba[o + 3] = 0
        for nx, ny in ((cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)):
            if 0 <= nx < w and 0 <= ny < h and not visited[ny * w + nx] and is_bg(nx, ny):
                visited[ny * w + nx] = 1
                q.append((nx, ny))


def trim_and_pad_square(w: int, h: int, rgba: bytearray, pad: int = 2) -> tuple[int, int, bytes]:
    """Center the non-transparent Agumon sprite cleanly inside a square canvas so it fills Windows icons."""
    min_x, min_y, max_x, max_y = w, h, -1, -1
    for y in range(h):
        for x in range(w):
            if rgba[(y * w + x) * 4 + 3] > 0:
                if x < min_x: min_x = x
                if y < min_y: min_y = y
                if x > max_x: max_x = x
                if y > max_y: max_y = y
    if max_x < min_x:
        return w, h, bytes(rgba)

    cw = max_x - min_x + 1
    ch = max_y - min_y + 1
    side = max(cw, ch) + pad * 2
    out = bytearray(side * side * 4)
    ox = (side - cw) // 2
    oy = (side - ch) // 2
    for y in range(ch):
        for x in range(cw):
            src = ((min_y + y) * w + (min_x + x)) * 4
            dst = ((oy + y) * side + (ox + x)) * 4
            out[dst : dst + 4] = rgba[src : src + 4]
    return side, side, bytes(out)


def scale_nearest(src_w: int, src_h: int, rgba: bytes, dst_w: int, dst_h: int) -> bytes:
    """Crisp pixel-art nearest-neighbor scaling."""
    out = bytearray(dst_w * dst_h * 4)
    for y in range(dst_h):
        sy = min(src_h - 1, (y * src_h) // dst_h)
        for x in range(dst_w):
            sx = min(src_w - 1, (x * src_w) // dst_w)
            s = (sy * src_w + sx) * 4
            d = (y * dst_w + x) * 4
            out[d : d + 4] = rgba[s : s + 4]
    return bytes(out)


def encode_png(w: int, h: int, rgba: bytes) -> bytes:
    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    rows = b"".join(b"\x00" + rgba[y * w * 4 : (y + 1) * w * 4] for y in range(h))
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")


def encode_ico(images: list[tuple[int, bytes]]) -> bytes:
    """Build a modern multi-size Windows .ICO containing PNG-compressed RGBA frames."""
    count = len(images)
    header = struct.pack("<HHH", 0, 1, count)
    entries = bytearray()
    payload = bytearray()
    offset = 6 + count * 16
    for size, png_data in images:
        dim = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png_data), offset)
        payload += png_data
        offset += len(png_data)
    return bytes(header + entries + payload)


def main() -> int:
    parser = argparse.ArgumentParser(description="Extract 3DS Agumon SMDH icon for Project Re:Code")
    parser.add_argument("--smdh", type=Path, default=Path("extracted/exefs/icon.bin"))
    parser.add_argument("--out-dir", type=Path, default=Path("assets/icons"))
    args = parser.parse_args()

    smdh = args.smdh.read_bytes()
    w, h, rgba = decode_smdh_48x48(smdh)
    key_outer_white_background(w, h, rgba)

    args.out_dir.mkdir(parents=True, exist_ok=True)
    # Save exact 48x48 original sprite
    (args.out_dir / "agumon-icon-48.png").write_bytes(encode_png(w, h, bytes(rgba)))

    # Centered square pixel-art canvas for crisp desktop & launcher scaling
    sw, sh, sq = trim_and_pad_square(w, h, rgba, pad=2)
    png_256 = encode_png(256, 256, scale_nearest(sw, sh, sq, 256, 256))
    (args.out_dir / "agumon-icon.png").write_bytes(png_256)

    ico_frames = []
    for sz in (16, 32, 48, 64, 128, 256):
        scaled = scale_nearest(sw, sh, sq, sz, sz)
        ico_frames.append((sz, encode_png(sz, sz, scaled)))
    (args.out_dir / "project-recode.ico").write_bytes(encode_ico(ico_frames))

    print(f"[OK] Extracted 3DS Agumon icon ({w}x{h} -> cropped {sw}x{sh}) into {args.out_dir}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
