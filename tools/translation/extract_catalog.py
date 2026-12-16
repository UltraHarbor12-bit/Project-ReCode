#!/usr/bin/env python3
"""
Project Re:Code — Extract all 178 BTX text files into structured JSON work files
and analyze translatable vs non-translatable strings.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from btx_kcap import ArcvReader, extract_file_btxs, list_all_text_files

EN_ROM = Path("Digimon World Re-Digitize Decode (Japan) [T-En by Operation Decoded v1.0].3ds")
WORK_DIR = Path("tools/translation/work")

# Regex for strings that need NO translation (pure numbers, symbols, placeholders, single tags)
NO_TRANSLATE_RE = re.compile(
    r"^[\s0-9\-\+\.,:;!\?\(\)\[\]\{\}\/\\\*\#\$\%\&\=\~\^\_\|\'\"<>a-zA-Z0-9]*$"
)


def needs_translation(text: str, table_hint: str = "") -> bool:
    s = text.strip()
    if not s:
        return False
    # Password/promo code table (LanguageKeep btx_32) -> NEVER translate!
    if table_hint == "Keep/LanguageKeep_jp.res:btx_32":
        return False
    # Strip control tags <...> and printf specs %s to see if any real letters remain
    stripped = re.sub(r"<[^>]+>", "", s)
    stripped = re.sub(r"%[-+0-9.]*[sdifxXcu]", "", stripped)
    # Must contain at least one letter (Latin or Japanese)
    if not any(ch.isalpha() for ch in stripped):
        return False
    return True


def main() -> int:
    WORK_DIR.mkdir(parents=True, exist_ok=True)
    reader = ArcvReader(EN_ROM)
    files = list_all_text_files(reader)

    lk_tables: dict[str, dict] = {}
    lk_unique: dict[str, list[str]] = {}  # text -> list of contexts (table names)
    story_unique: dict[str, list[str]] = {}
    special_unique: dict[str, list[str]] = {}

    manifest = []
    for fname in files:
        raw = reader.read_file(fname)
        blocks = extract_file_btxs(fname, raw)
        file_entries = 0
        file_trans = 0
        for bkey, blk in blocks:
            hint = f"{fname}:{bkey}"
            if fname == "Keep/LanguageKeep_jp.res":
                samples = []
                ne = 0
                for sid, txt in blk.entries:
                    file_entries += 1
                    if needs_translation(txt, hint):
                        file_trans += 1
                        ne += 1
                        lk_unique.setdefault(txt, [])
                        if bkey not in lk_unique[txt]:
                            lk_unique[txt].append(bkey)
                        if len(samples) < 5:
                            samples.append(txt.replace("\n", "\\n")[:60])
                lk_tables[bkey] = {"nstr": len(blk.entries), "translatable": ne, "samples": samples}
            elif fname.startswith("map/text/"):
                for sid, txt in blk.entries:
                    file_entries += 1
                    if needs_translation(txt, hint):
                        file_trans += 1
                        story_unique.setdefault(txt, [])
                        short_fn = fname.split("/")[-1].replace("_text.pack", "")
                        if len(story_unique[txt]) < 3 and short_fn not in story_unique[txt]:
                            story_unique[txt].append(short_fn)
            else:
                for sid, txt in blk.entries:
                    file_entries += 1
                    if needs_translation(txt, hint):
                        file_trans += 1
                        special_unique.setdefault(txt, [])
                        if fname not in special_unique[txt]:
                            special_unique[txt].append(fname)
        manifest.append({"file": fname, "blocks": len(blocks), "entries": file_entries, "translatable": file_trans})

    # Deduplicate overlap between story and LK (we'll translate LK + special first, then remaining story!)
    story_only = {k: v for k, v in story_unique.items() if k not in lk_unique and k not in special_unique}

    print("=== LanguageKeep_jp.res 43 BTX Tables ===")
    for k in sorted(lk_tables):
        t = lk_tables[k]
        print(f"  {k}: {t['nstr']:4d} entries, {t['translatable']:4d} translatable | {' / '.join(t['samples'][:3])}")

    print("\n=== Summary of Unique Translatable Strings ===")
    print(f"  LanguageKeep_jp.res unique : {len(lk_unique):6,d} strings ({sum(len(s) for s in lk_unique):9,d} chars)")
    print(f"  BattleEvent + EndrollPack  : {len(special_unique):6,d} strings ({sum(len(s) for s in special_unique):9,d} chars)")
    print(f"  map/text (exclusive)       : {len(story_only):6,d} strings ({sum(len(s) for s in story_only):9,d} chars)")
    total_u = len(set(lk_unique) | set(special_unique) | set(story_unique))
    print(f"  TOTAL UNIQUE TRANSLATABLE  : {total_u:6,d} strings")

    # Save structured JSONs for batch translation
    (WORK_DIR / "lk_tables_summary.json").write_text(json.dumps(lk_tables, ensure_ascii=False, indent=2), encoding="utf-8")
    (WORK_DIR / "lk_unique.json").write_text(json.dumps(lk_unique, ensure_ascii=False, indent=2), encoding="utf-8")
    (WORK_DIR / "special_unique.json").write_text(json.dumps(special_unique, ensure_ascii=False, indent=2), encoding="utf-8")
    (WORK_DIR / "story_unique.json").write_text(json.dumps(story_only, ensure_ascii=False, indent=2), encoding="utf-8")
    (WORK_DIR / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
