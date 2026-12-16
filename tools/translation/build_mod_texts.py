#!/usr/bin/env python3
"""
Project Re:Code — Spanish Mod Builder & QA Validator
Injects translated strings from `tools/translation/work/translations_es.json` into
all 178 BTX containers inside `mods/es-translation/arcv/` and runs strict QA checks:
  1. Control tag (<...>) & printf (%s) multiset preservation
  2. 100% TNFO[0] font glyph coverage check (zero missing characters!)
  3. Lossless KCAP / BTX re-parse verification on every written binary
  4. Pixel-accurate line fitting (text_layout.py): re-wraps lines wider than the box, splits
     overflowing dialog pages with <p>, and writes work/overflow_report.md for what still
     needs manual shortening.
  5. Original string alignment is preserved (LanguageKeep uses 2-byte alignment).
"""

from __future__ import annotations

import argparse
import json
import re
import struct
import sys
from collections import Counter, defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from btx_kcap import (  # noqa: E402
    ArcvReader,
    BtxBlock,
    extract_file_btxs,
    list_all_text_files,
    parse_kcap,
    rebuild_file_btxs,
)
from text_layout import Layout, load_advances  # noqa: E402

EN_ROM = Path("Digimon World Re-Digitize Decode (Japan) [T-En by Operation Decoded v1.0].3ds")
WORK_DIR = Path("tools/translation/work")
CACHE_PATH = WORK_DIR / "translations_es.json"
MOD_DIR = Path("mods/es-translation")

TAG_RE = re.compile(r"<[^>]{1,24}>")
FMT_RE = re.compile(r"%[-+0-9.]*[sdifxXcu]")

# Characters that are safe control/whitespace or rendered specially (not looked up as normal glyphs)
SAFE_CHARS = set("\r\n\t \u3000")

# Normalize any rare non-Spanish diacritic / typographic symbol absent from TNFO[0]
CHAR_NORMALIZE = {
    "\u00ab": '"',
    "\u00bb": '"',
    "\u00ba": "°",
    "\u00aa": "a",
    "\u00a0": " ",
    "\u2026": "...",
    "\u2122": "(TM)",
    "\u00e0": "a", "\u00e2": "a", "\u00e4": "a", "\u00e3": "a",
    "\u00e8": "e", "\u00ea": "e", "\u00eb": "e",
    "\u00ec": "i", "\u00ee": "i", "\u00ef": "i",
    "\u00f2": "o", "\u00f4": "o", "\u00f6": "o", "\u00f5": "o",
    "\u00f9": "u", "\u00fb": "u", "\u016b": "u", "\u014d": "o", "\u0101": "a",
    "\u00c0": "A", "\u00c2": "A", "\u00c4": "A",
    "\u00c8": "E", "\u00ca": "E", "\u00cb": "E",
    "\u00cc": "I", "\u00ce": "I", "\u00cf": "I",
    "\u00d2": "O", "\u00d4": "O", "\u00d6": "O",
    "\u00d9": "U", "\u00db": "U",
    "\u00e7": "c", "\u00c7": "C",
    "\u1e47": "n", "\u03c2": "s",
}


def load_tnfo0_supported_chars(gkr_path: Path) -> set[str]:
    outer = parse_kcap(gkr_path.read_bytes())
    sub0 = parse_kcap(outer.entries[0])  # type: ignore[arg-type]
    tnfo0 = sub0.entries[0]  # type: ignore[arg-type]
    first_ch = struct.unpack_from("<I", tnfo0, 0x14)[0]
    last_ch = struct.unpack_from("<I", tnfo0, 0x18)[0]
    gtbl = struct.unpack_from("<I", tnfo0, 0x34)[0]
    _esz, crel, _ccnt, cesz = struct.unpack_from("<IIII", tnfo0, gtbl)
    assert cesz == 2
    coff = gtbl + crel
    supported = set(SAFE_CHARS)
    for cp in range(first_ch, last_ch + 1):
        idx = struct.unpack_from("<H", tnfo0, coff + (cp - first_ch) * 2)[0]
        if idx != 0xFFFF:
            supported.add(chr(cp))
    return supported


def sanitize_for_font(en: str, text: str, supported: set[str]) -> tuple[str, set[str]]:
    """Fix any accidental literal \\n and replace rare typographic chars absent from TNFO[0]."""
    if "\\n" not in en and "\\n" in text:
        text = text.replace("\\n", "\n")
    out_chars = []
    missing = set()
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch in supported:
            out_chars.append(ch)
        else:
            repl = CHAR_NORMALIZE.get(ch)
            if repl and all(c in supported for c in repl):
                out_chars.append(repl)
            elif ch in ("\u2018", "\u2019"):
                out_chars.append("'")
            elif ch in ("\u201c", "\u201d"):
                out_chars.append('"')
            elif ch in ("\u2013", "\u2014", "\u2212"):
                out_chars.append("-")
            else:
                out_chars.append(ch)
                missing.add(ch)
        i += 1
    return "".join(out_chars), missing


def validate_pair(en: str, es: str) -> bool:
    if not es or not es.strip():
        return False
    if Counter(TAG_RE.findall(en)) != Counter(TAG_RE.findall(es)):
        return False
    if Counter(FMT_RE.findall(en)) != Counter(FMT_RE.findall(es)):
        return False
    return True


def main() -> int:
    parser = argparse.ArgumentParser(description="Inject Spanish translations into mods/es-translation/arcv/")
    parser.add_argument("--scope", choices=["global", "all"], default="all")
    parser.add_argument("--no-fit", action="store_true", help="disable automatic line fitting")
    args = parser.parse_args()

    cache: dict[str, str] = json.loads(CACHE_PATH.read_text(encoding="utf-8"))
    gkr_path = MOD_DIR / "arcv" / "Keep" / "GlobalKeepRes.res"
    supported_chars = load_tnfo0_supported_chars(gkr_path)
    layout = Layout(load_advances(gkr_path))
    print(f"Loaded {len(cache):,} Spanish translations and {len(supported_chars):,} TNFO[0] font glyphs.")

    reader = ArcvReader(EN_ROM)
    all_files = list_all_text_files(reader)
    target_files = [f for f in all_files if not f.startswith("map/text/")] if args.scope == "global" else all_files

    # Pass 1: learn box sizes from the English text
    loaded = []
    label_max: dict[str, int] = defaultdict(int)
    for fname in target_files:
        raw = reader.read_file(fname)
        blocks = extract_file_btxs(fname, raw)
        loaded.append((fname, raw, blocks))
        for bkey, blk in blocks:
            fam = Layout.family(fname, bkey)
            for _sid, en in blk.entries:
                layout.learn(fam, en)
                if "\n" not in en:
                    label_max[fam] = max(label_max[fam], layout.width(en))
    layout.finalize()

    written_files = total_replaced = total_translatable = tag_fallback = refitted = 0
    all_missing_chars: Counter[str] = Counter()
    report: list[dict] = []

    # Pass 2: translate, sanitize, fit, rebuild
    for fname, raw, blocks in loaded:
        updated: dict[str, BtxBlock] = {}
        file_changed = False
        for bkey, blk in blocks:
            if fname == "Keep/LanguageKeep_jp.res" and bkey == "btx_32":  # password/promo codes
                updated[bkey] = blk
                continue
            fam = Layout.family(fname, bkey)
            new_entries: list[tuple[int, str]] = []
            for sid, en in blk.entries:
                if en not in cache:
                    new_entries.append((sid, en))
                    continue
                total_translatable += 1
                es = cache[en]
                if es == en:  # untranslated (names, credits, engine character tables): keep bit-exact
                    new_entries.append((sid, en))
                    continue
                if not validate_pair(en, es):
                    tag_fallback += 1
                    new_entries.append((sid, en))
                    continue
                clean_es, miss = sanitize_for_font(en, es, supported_chars)
                for mc in miss:
                    all_missing_chars[mc] += 1
                if not args.no_fit:
                    fitted, problems = layout.fit(fam, en, clean_es)
                    if fitted != clean_es:
                        refitted += 1
                    clean_es = fitted
                    if not problems and layout.label_overflow(label_max, fam, en, clean_es):
                        problems = [f"etiqueta {layout.width(clean_es)} px > {label_max[fam]} px"]
                    if problems:
                        report.append({"file": fname, "block": bkey, "id": sid, "problems": problems,
                                       "en": en, "es": clean_es})
                # page splitting may add "<p>" page breaks; every other tag/format must be identical
                assert validate_pair(en.replace("<p>", ""), clean_es.replace("<p>", "")), \
                    f"fitting broke tags in {fname}/{bkey}/{sid}"
                new_entries.append((sid, clean_es))
                if clean_es != en:
                    file_changed = True
                total_replaced += 1
            updated[bkey] = BtxBlock(header_prefix=blk.header_prefix, sub_hdr_off=blk.sub_hdr_off,
                                     entries=new_entries, str_align=blk.str_align)

        if file_changed:
            rebuilt = rebuild_file_btxs(fname, raw, updated)
            verify_blocks = extract_file_btxs(fname, rebuilt)
            assert len(verify_blocks) == len(blocks), f"Block count mismatch in {fname}"
            for (k1, b1), (k2, b2) in zip(verify_blocks, updated.items()):
                assert k1 == k2 and b1.entries == b2.entries, f"Re-parse mismatch in {fname}/{k1}"
            out_path = MOD_DIR / "arcv" / fname
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_bytes(rebuilt)
            written_files += 1
            if len(rebuilt) > len(raw) * 1.10 and len(raw) > 0x10000:
                print(f"     [WARN] {fname} grew {len(raw):,} -> {len(rebuilt):,} bytes")

    write_report(report)
    print(f"[OK] Built {written_files}/{len(target_files)} translated ARCV files.")
    print(f"     Strings translated: {total_replaced:,} (tag-safety fallbacks: {tag_fallback})")
    print(f"     Line fitting: {refitted:,} strings re-wrapped/re-paged; {len(report):,} still need manual review "
          f"-> {WORK_DIR / 'overflow_report.md'}")
    if all_missing_chars:
        print(f"     [WARN] Unmapped font chars remaining: {dict(all_missing_chars)}")
    else:
        print("     [OK] 100.0% of all translated characters exist in TNFO[0] font!")
    return 0


def write_report(report: list[dict]) -> None:
    WORK_DIR.mkdir(parents=True, exist_ok=True)
    (WORK_DIR / "overflow_report.json").write_text(json.dumps(report, ensure_ascii=False, indent=1), encoding="utf-8")
    lines = ["# Textos que no caben (revisión manual)", "",
             f"Total: {len(report)}. Acorta la traducción en `translations_es.json` y vuelve a ejecutar build_mod_texts.py.", ""]
    for r in report:
        lines.append(f"## {r['file']} · {r['block']} · id {r['id']} — {', '.join(r['problems'])}")
        lines.append("```")
        lines.append("EN: " + r["en"].replace("\n", "⏎"))
        lines.append("ES: " + r["es"].replace("\n", "⏎"))
        lines.append("```")
    (WORK_DIR / "overflow_report.md").write_text("\n".join(lines), encoding="utf-8")


if __name__ == "__main__":
    raise SystemExit(main())
