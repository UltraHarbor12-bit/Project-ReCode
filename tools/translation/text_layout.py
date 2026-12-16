#!/usr/bin/env python3
"""
Project Re:Code — pixel-accurate line fitting for Spanish text (TNFO[0] advances).

Spanish is ~15-25 % longer than English. The game boxes are fixed, so for every string whose
English original is manually line-broken (contains "\\n"), we:
  1. measure each line in TNFO[0] pixels (tags: <n#>/<x#> = variable text, estimated width),
  2. if a Spanish line is wider than the box limit, re-wrap that page (greedy, word based),
  3. if a page then has more lines than the box allows and the container uses "<p>" pages,
     split it into extra "<p>\\n" pages (the game's own page break),
  4. anything that still cannot fit is written to the overflow report for manual shortening.

Box limits are learned from the English text itself, per family:
  * map/text/*.pack + BattleEvent/*.bin share the dialog box,
  * each LanguageKeep BTX table is one UI context (item descriptions, help, mails...).
"""

from __future__ import annotations

import re
import struct
from collections import Counter, defaultdict
from pathlib import Path

from btx_kcap import parse_kcap

TAG_RE = re.compile(r"<[^>]*>")
VAR_TAG = re.compile(r"<[nx]\d+>")
SPACE_ADV = 28          # TNFO[0] has no glyph for U+0020; the engine uses a fixed advance
UNKNOWN_ADV = 72
VAR_CHARS = 7           # estimated characters of a <n#> (name) / <x#> (value) placeholder
MANY_LINES = 8          # tables with more lines than this per page are scrolling lists: no line limit


def load_advances(gkr_path: Path) -> dict[int, int]:
    outer = parse_kcap(gkr_path.read_bytes())
    tn = parse_kcap(outer.entries[0]).entries[0]  # type: ignore[arg-type]
    first = struct.unpack_from("<I", tn, 0x14)[0]
    gt = struct.unpack_from("<I", tn, 0x34)[0]
    crel, ccnt = struct.unpack_from("<II", tn, gt + 4)
    adv = {}
    for k in range(ccnt):
        gi = struct.unpack_from("<H", tn, gt + crel + k * 2)[0]
        if gi != 0xFFFF:
            adv[first + k] = struct.unpack_from("<HbbBBBBHHHH", tn, gt + 0x10 + gi * 16)[5]
    adv[0x20] = SPACE_ADV
    return adv


class Layout:
    def __init__(self, adv: dict[int, int]):
        self.adv = adv
        self.var_w = VAR_CHARS * adv.get(ord("n"), UNKNOWN_ADV)
        self.width_samples: dict[str, list[int]] = defaultdict(list)
        self.lines_per_page: dict[str, Counter] = defaultdict(Counter)
        self.uses_pages: dict[str, bool] = defaultdict(bool)
        self.limits: dict[str, tuple[int, int | None, bool]] = {}

    # -- measurement -------------------------------------------------------
    def width(self, line: str) -> int:
        w = len(VAR_TAG.findall(line)) * self.var_w
        return w + sum(self.adv.get(ord(c), UNKNOWN_ADV) for c in TAG_RE.sub("", line))

    @staticmethod
    def family(fname: str, bkey: str) -> str:
        if fname.startswith(("map/text/", "BattleEvent/")):
            return "dialog"
        return f"{fname}#{bkey}"

    @staticmethod
    def pages(text: str) -> list[list[str]]:
        return [p[1:].split("\n") if p.startswith("\n") else p.split("\n") for p in text.split("<p>")]

    def learn(self, fam: str, en: str) -> None:
        if "\n" not in en:
            return
        if "<p>" in en:
            self.uses_pages[fam] = True
        for lines in self.pages(en):
            if lines == [""]:
                continue
            self.lines_per_page[fam][len(lines)] += 1
            self.width_samples[fam].extend(self.width(line) for line in lines)

    def finalize(self) -> None:
        for fam, ws in self.width_samples.items():
            ws.sort()
            box_w = ws[min(len(ws) - 1, int(len(ws) * 0.995))]
            lpp = self.lines_per_page[fam]
            total = sum(lpp.values())
            common = [n for n, c in lpp.items() if c >= max(2, total * 0.01)] or list(lpp)
            max_lines = max(common)
            self.limits[fam] = (box_w, None if max_lines > MANY_LINES else max_lines, self.uses_pages[fam])

    # -- fitting -----------------------------------------------------------
    def _wrap(self, words: list[str], limit: int) -> list[str]:
        lines, cur = [], ""
        for w in words:
            cand = w if not cur else cur + " " + w
            if cur and self.width(cand) > limit:
                lines.append(cur)
                cur = w
            else:
                cur = cand
        if cur:
            lines.append(cur)
        return lines

    def _paginate(self, words: list[str], limit: int, line_cap: int) -> list[list[str]]:
        """Split into pages of <= line_cap lines, preferring sentence boundaries over orphan words."""
        sentences, cur = [], []
        for w in words:
            cur.append(w)
            if re.search(r"[.!?…:)」』]$|\.\.\.$", TAG_RE.sub("", w)):
                sentences.append(cur)
                cur = []
        if cur:
            sentences.append(cur)
        pages: list[list[str]] = []
        acc: list[str] = []
        for sent in sentences:
            if len(self._wrap(acc + sent, limit)) <= line_cap:
                acc = acc + sent
                continue
            if acc:
                pages.append(self._wrap(acc, limit))
                acc = []
            if len(self._wrap(sent, limit)) <= line_cap:
                acc = list(sent)
            else:  # one sentence longer than a page: plain line chunks
                lines = self._wrap(sent, limit)
                pages.extend(lines[j : j + line_cap] for j in range(0, len(lines), line_cap))
        if acc:
            pages.append(self._wrap(acc, limit))
        return pages

    def fit(self, fam: str, en: str, es: str) -> tuple[str, list[str]]:
        """Return (fitted_text, problems). Only strings whose English is manually broken are touched."""
        if "\n" not in en or fam not in self.limits:
            return es, []
        box_w, max_lines, can_page = self.limits[fam]
        en_pages = [p for p in self.pages(en) if p != [""]]
        limit = max([box_w] + [self.width(l) for p in en_pages for l in p])
        line_cap = None if max_lines is None else max([max_lines] + [len(p) for p in en_pages])
        page_sep = "<p>\n" if "<p>\n" in en or "<p>" not in en else "<p>"
        parts = re.split(r"(<p>\n?)", es)  # [page, sep, page, sep, ...]
        problems: list[str] = []
        changed = False
        for i in range(0, len(parts), 2):
            lines = parts[i].split("\n")
            if all(self.width(l) <= limit for l in lines) and (line_cap is None or len(lines) <= line_cap):
                continue
            words = " ".join(l.strip() for l in lines if l.strip()).split(" ")
            new = self._wrap(words, limit)
            if any(self.width(l) > limit for l in new):
                problems.append("palabra más ancha que la caja")
            if line_cap is not None and len(new) > line_cap:
                if can_page:
                    chunks = ["\n".join(c) for c in self._paginate(words, limit, line_cap)]
                    parts[i] = page_sep.join(chunks)
                    changed = True
                    continue
                problems.append(f"{len(new)} líneas (máx. {line_cap})")
            parts[i] = "\n".join(new)
            changed = True
        return ("".join(parts) if changed else es), problems

    def label_overflow(self, fam_max: dict[str, int], fam: str, en: str, es: str) -> bool:
        """Single-line labels in tables that never use manual breaks: wider than any English label?"""
        if "\n" in en or "\n" in es or fam in self.limits:
            return False
        lim = fam_max.get(fam, 0)
        return lim > 0 and self.width(es) > lim * 1.02
