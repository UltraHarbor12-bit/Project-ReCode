"""
Project Re:Code — Dynamic Workflow for Phase 4 (Resumable):
Translates remaining exclusive story & event dialogue strings from
all 174 `map/text/*_text.pack` files into Neutral Spanish using
efficient larger batches and automatic checkpointing.
"""

import json
import re
from collections import Counter
from pathlib import Path

WORK_DIR = Path("tools/translation/work")
CACHE_PATH = WORK_DIR / "translations_es.json"

TAG_RE = re.compile(r"<[^>]{1,24}>")
FMT_RE = re.compile(r"%[-+0-9.]*[sdifxXcu]")

SYSTEM_RULES = """Eres el localizador oficial al español neutro de *Digimon World Re:Digitize Decode* (Project Re:Code).
NO llames a ninguna herramienta excepto `finish`. Traduce inmediatamente el JSON de diálogos de historia/eventos recibido y devuelve el resultado en `finish`.

REGLAS OBLIGATORIAS:
1. Español neutro natural (tuteo "tú"), expresivo y fiel al tono de Digimon World. Usa tildes y puntuación completa (á é í ó ú ü ñ Á É Í Ó Ú Ü Ñ ¡ ¿).
2. GLOSARIO ESTRICTO:
   - MANTENER SIN CAMBIOS: Digimon, Digivice, Digitter, Tamer, Bit/Bits, Decode, File Island, GIGO, Vitium, Yggdrasil, nombres propios de personajes (Taiga, Mirei, Rina, Veevee, Niko, Nikolai, Akiho, Yuuya, Jijimon, Lili, Sebastian, Taichi, Yamato, Sora, Takato, etc.) y TODOS los nombres propios de Digimon (Agumon, Gabumon, Veedramon, WarGreymon, Omegamon, Angewomon, LadyDevimon, BanchoLeomon, Lucemon, Barbamon, etc.).
   - TRADUCIR SIEMPRE ASÍ:
     * Digivolution / Digivolve -> Digievolución / Digievolucionar
     * Digital World -> Mundo Digital | Real World -> Mundo Real
     * File City -> Ciudad File | Railroad Plains -> Llanuras del Ferrocarril
     * Signpost Forest -> Bosque de Señales | Fluorescent Cave -> Cueva Fluorescente
     * Binary Castle -> Castillo Binario | Submerged Ruins -> Ruinas Sumergidas
     * Night Canyon -> Cañón Nocturno | Powdered Snow -> Nieve en Polvo | Infinity Mountain -> Monte Infinito
     * Training Gym / Gym -> Gimnasio | Training -> Entrenamiento
     * Meat / Digi-Meat -> Carne / Digi-Carne | DigiEgg -> DigiHuevo
     * HP Disc -> Disco de HP | MP Disc -> Disco de MP | Recovery/Restore Disc -> Disco de Recuperación
     * Colosseum -> Coliseo | Memorial Stela -> Estela Memorial | Partner -> Compañero
     * Royal Knights -> Caballeros Reales | Seven Great Demon Lords -> Siete Grandes Señores Demonio
     * X-Antibody -> Anticuerpo X | X-Program -> Programa X
3. ETIQUETAS Y ANCHO DE CAJA 3DS (CRÍTICO):
   - CONSERVA EXACTAMENTE IGUAL toda etiqueta `<...>` (ej. `<n1001>`, `<n2001>`, `<p>`, `<c0>`, `<W500>`, `<a1>`) y todo `%s` en la misma cantidad exacta.
   - Respeta cada `<p>` y los saltos de línea reales (NO escribas `\\n` literal; usa saltos de línea JSON normales `\n`) con un ancho aproximado de 40-44 caracteres por línea.
4. Devuelve `{"items": [{"id": <int>, "es": "<traducción>"}, ...]}` con TODOS los IDs de entrada sin omitir ninguno."""

SCHEMA = {
    "type": "object",
    "properties": {
        "items": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "id": {"type": "integer"},
                    "es": {"type": "string"},
                },
                "required": ["id", "es"],
            },
        }
    },
    "required": ["items"],
}


def validate_translation(en: str, es: str) -> bool:
    if not isinstance(es, str) or not es.strip():
        return False
    if Counter(TAG_RE.findall(en)) != Counter(TAG_RE.findall(es)):
        return False
    if Counter(FMT_RE.findall(en)) != Counter(FMT_RE.findall(es)):
        return False
    return True


def build_batches(items: list[tuple[str, list[str]]], max_items: int = 120, max_chars: int = 9500):
    batches = []
    cur = []
    cur_chars = 0
    for text, ctxs in items:
        tlen = len(text)
        if cur and (len(cur) >= max_items or cur_chars + tlen > max_chars):
            batches.append(cur)
            cur = []
            cur_chars = 0
        cur.append((text, ctxs))
        cur_chars += tlen
    if cur:
        batches.append(cur)
    return batches


async def translate_batch(batch_idx: int, batch: list[tuple[str, list[str]]], model_tier: str):
    payload = [{"id": i, "map": ",".join(ctxs[:2]), "en": en} for i, (en, ctxs) in enumerate(batch)]
    prompt = (
        f"Traduce el lote de historia #{batch_idx} ({len(payload)} diálogos) al español neutro.\n\n"
        f"{SYSTEM_RULES}\n\n"
        f"DIÁLOGOS JSON:\n{json.dumps(payload, ensure_ascii=False)}"
    )

    accepted: dict[str, str] = {}
    failed: list[tuple[str, list[str]]] = []
    quota_hit = False
    try:
        res = await agent(
            prompt=prompt,
            schema=SCHEMA,
            role=f"Historia #{batch_idx} ({len(payload)} txt, {model_tier})",
            model=model_tier,
        )
        by_id = {int(it["id"]): it["es"] for it in res.get("items", []) if "id" in it and "es" in it}
        for i, (en, ctxs) in enumerate(batch):
            es = by_id.get(i)
            if es is not None:
                if "\\n" not in en and "\\n" in es:
                    es = es.replace("\\n", "\n")
                if validate_translation(en, es):
                    accepted[en] = es
                    continue
            failed.append((en, ctxs))
    except Exception as exc:
        msg = str(exc)
        if "429" in msg or "RESOURCE_EXHAUSTED" in msg or "quota" in msg.lower():
            quota_hit = True
        log(f"[WARN] Batch #{batch_idx} ({model_tier}) error: {msg[:180]}")
        failed = list(batch)
    return accepted, failed, quota_hit


cache: dict[str, str] = json.loads(CACHE_PATH.read_text(encoding="utf-8")) if CACHE_PATH.exists() else {}
story_unique: dict[str, list[str]] = json.loads((WORK_DIR / "story_unique.json").read_text(encoding="utf-8"))
todo = [(k, v) for k, v in sorted(story_unique.items(), key=lambda kv: (kv[1][0] if kv[1] else "", kv[0])) if k not in cache]
log(f"Phase 4 Resume: {len(story_unique):,} total story unique, {len(story_unique)-len(todo):,} already done, {len(todo):,} remaining.")

phase("Traducir diálogos restantes de historia y eventos")

MODEL_TIERS = ["inherit", "flash_lite"]
WAVE_SIZE = 8

for tier in MODEL_TIERS:
    if not todo:
        break
    log(f"--- Using model tier: {tier} ({len(todo):,} remaining) ---")
    tier_exhausted = False
    for attempt in range(1, 3):
        if not todo or tier_exhausted:
            break
        max_it = 120 if (attempt == 1 and tier == "inherit") else 75
        max_ch = 9500 if (attempt == 1 and tier == "inherit") else 5500
        batches = build_batches(todo, max_items=max_it, max_chars=max_ch)
        log(f"[{tier}] Attempt {attempt}: {len(todo):,} strings -> {len(batches)} batches (wave {WAVE_SIZE})")
        next_todo: list[tuple[str, list[str]]] = []
        for w_start in range(0, len(batches), WAVE_SIZE):
            wave = list(enumerate(batches[w_start : w_start + WAVE_SIZE], start=w_start))
            results = await parallel(wave, lambda pair: translate_batch(pair[0], pair[1], tier))
            wave_ok = 0
            wave_fail = 0
            q_hits = 0
            for acc, fl, qh in results:
                cache.update(acc)
                wave_ok += len(acc)
                next_todo.extend(fl)
                wave_fail += len(fl)
                if qh:
                    q_hits += 1
            CACHE_PATH.write_text(json.dumps(cache, ensure_ascii=False, indent=2), encoding="utf-8")
            log(f"  [{tier}] Wave {w_start // WAVE_SIZE + 1}/{(len(batches) + WAVE_SIZE - 1) // WAVE_SIZE}: +{wave_ok} ok, {wave_fail} retry, {q_hits} quota_hits (total cache: {len(cache):,})")
            if q_hits >= max(1, len(wave) // 2):
                log(f"[STOP] Tier {tier} hit quota — switching tier immediately without wasting calls.")
                # Keep all unprocessed batches in next_todo
                for rem_b in batches[w_start + WAVE_SIZE :]:
                    next_todo.extend(rem_b)
                tier_exhausted = True
                break
        todo = next_todo

remaining = [k for k in story_unique if k not in cache]
log(f"Phase 4 DONE: {len(story_unique) - len(remaining):,}/{len(story_unique):,} story strings translated, {len(remaining)} remaining.")
print(json.dumps({"total": len(story_unique), "translated": len(story_unique) - len(remaining), "remaining": len(remaining)}))
