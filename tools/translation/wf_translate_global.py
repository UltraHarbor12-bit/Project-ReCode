"""
Project Re:Code — Dynamic Workflow for Phase 3:
Translates all unique strings in Keep/LanguageKeep_jp.res (43 BTX tables),
BattleEvent/*.bin, and camp/EndrollPack.pack into Neutral Spanish.
"""

import json
import re
from collections import Counter
from pathlib import Path

WORK_DIR = Path("tools/translation/work")
CACHE_PATH = WORK_DIR / "translations_es.json"

TAG_RE = re.compile(r"<[^>]{1,24}>")
FMT_RE = re.compile(r"%[-+0-9.]*[sdifxXcu]")

TABLE_DESCRIPTIONS = {
    "btx_00": "Nombre de objeto consumible (corto, para lista UI)",
    "btx_01": "Descripción de objeto",
    "btx_02": "Efecto corto de objeto",
    "btx_03": "Nombre de objeto clave (corto)",
    "btx_04": "Descripción de objeto clave",
    "btx_05": "Nombre de accesorio (corto)",
    "btx_06": "Descripción de accesorio",
    "btx_07": "Nombre de técnica básica de combate",
    "btx_08": "Descripción de técnica básica",
    "btx_09": "Nombre de técnica especial de Digimon",
    "btx_10": "Descripción de técnica especial",
    "btx_11": "Nombre de Digimon (MANTÉN nombres propios de Digimon intactos; solo traduce palabras genéricas como None->Ninguno)",
    "btx_12": "Pista de origen/Digievolución de Digimon",
    "btx_13": "Nombre de personaje principal (MANTÉN nombres propios intactos)",
    "btx_14": "Nombre/título de NPC o Tamer (mantén nombres propios, traduce títulos/apodos)",
    "btx_15": "Etiqueta de interfaz/menú/estadística (MUY CORTO, cabe en botones/celdas UI)",
    "btx_16": "Personalidad de Digimon (1 palabra)",
    "btx_17": "Título/Medalla de jugador",
    "btx_18": "Condición de medalla/título",
    "btx_19": "Remitente de correo (mantén nombres propios)",
    "btx_20": "Asunto de correo",
    "btx_21": "Cuerpo de correo del Digivice",
    "btx_22": "Mensaje de sistema, menú, tutorial o Digivice",
    "btx_23": "Titular de noticia",
    "btx_24": "Artículo de noticia",
    "btx_25": "Nombre de zona/lugar del Mundo Digital",
    "btx_26": "Descripción de zona/lugar",
    "btx_27": "Nombre de carta digital (MANTÉN nombres propios de Digimon; traduce None->Ninguno u objetos)",
    "btx_28": "Nombre corto de carta digital (MANTÉN nombres propios de Digimon)",
    "btx_29": "Perfil/enciclopedia de Digimon (carta)",
    "btx_30": "Nombre de colección de cartas",
    "btx_31": "Descripción de colección de cartas",
    "btx_33": "Comentario de Digimon residente en Ciudad File",
    "btx_34": "Mensaje de Digitter o estado del compañero Digimon",
    "btx_35": "Frase de presentación de Tamer en el Coliseo",
    "btx_36": "Perfil de Tamer en el Coliseo",
    "btx_37": "Regla/requisito de torneo del Coliseo",
    "btx_38": "Frase de derrota de Tamer en el Coliseo",
    "btx_39": "Frase de victoria/revancha de Tamer en el Coliseo",
    "btx_40": "Diálogo pre-combate en el Coliseo",
    "btx_41": "Diálogo al perder en el Coliseo",
    "btx_42": "Diálogo al ganar en el Coliseo",
    "BattleEvent/battleTutorial.bin": "Diálogo del tutorial de combate",
    "BattleEvent/finisherTutorial.bin": "Diálogo del tutorial de técnica especial",
    "camp/EndrollPack.pack": "Créditos finales (MANTÉN nombres de personas/estudios intactos; traduce solo cargos/roles)",
}

SYSTEM_RULES = """Eres el localizador oficial al español neutro de *Digimon World Re:Digitize Decode* (Project Re:Code).
NO llames a ninguna herramienta excepto `finish`. Traduce inmediatamente el JSON recibido y devuelve el resultado en `finish`.

REGLAS OBLIGATORIAS:
1. Español neutro natural (tuteo "tú"), fluido y fiel al tono de Digimon World. Usa tildes y puntuación completa española (á é í ó ú ü ñ Á É Í Ó Ú Ü Ñ ¡ ¿).
2. GLOSARIO ESTRICTO:
   - MANTENER SIN CAMBIOS: Digimon, Digivice, Digitter, Tamer, Bit/Bits, Decode, File Island, GIGO, Vitium, Yggdrasil, HP, MP, ATK, DEF, SPD, BRN, nombres propios de personajes (Taiga, Mirei, Rina, Veevee, Niko, Nikolai, Akiho, Yuuya, Jijimon, Lili, Sebastian, Taichi, Yamato, Sora, Takato, etc.) y TODOS los nombres propios de especies Digimon (Agumon, Gabumon, Botamon, Greymon, WarGreymon, Omegamon, Veedramon, BanchoLeomon, etc.).
   - TRADUCIR SIEMPRE ASÍ:
     * Digivolution / Digivolve -> Digievolución / Digievolucionar
     * Digital World -> Mundo Digital | Real World -> Mundo Real
     * File City -> Ciudad File | Railroad Plains -> Llanuras del Ferrocarril
     * Signpost Forest -> Bosque de Señales | Fluorescent Cave -> Cueva Fluorescente
     * Training Gym / Gym -> Gimnasio | Training -> Entrenamiento
     * Meat / Digi-Meat -> Carne / Digi-Carne | DigiEgg -> DigiHuevo
     * Small/Medium/Large/Super HP Disc -> Disco HP P. / Disco HP M. / Disco HP G. / Súper Disco HP
     * HP Disc -> Disco de HP | MP Disc -> Disco de MP | Recovery/Restore Disc -> Disco de Recuperación
     * Praise -> Elogiar | Scold -> Regañar | Sleep -> Dormir
     * Skills/Techniques -> Técnicas | Accessories -> Accesorios | Items -> Objetos | Key Items -> Objetos Clave
     * Colosseum -> Coliseo | Memorial Stela -> Estela Memorial | Partner -> Compañero
     * None -> Ninguno (o Nada según contexto) | Special Move -> Técnica Especial
3. ETIQUETAS Y FORMATO (CRÍTICO):
   - CONSERVA EXACTAMENTE IGUAL toda etiqueta `<...>` (ej. `<n1001>`, `<n2001>`, `<p>`, `<c0>`, `<W500>`, `<a1>`) y todo `%s` en la misma cantidad y orden lógico.
   - Respeta los saltos de línea `\\n` y el límite visual de 3DS (400x240): en menús/UI (`btx_00`, `btx_03`, `btx_05`, `btx_15`) mantén el texto tan conciso como el inglés; en párrafos conserva la estructura de líneas (`\\n`) y pausas (`<p>`).
   - Si una entrada es un nombre propio puro (Digimon o persona de créditos) o código/sigla sin nada que traducir, devuélvela EXACTAMENTE igual.
4. Devuelve un objeto JSON `{"items": [{"id": <int>, "es": "<traducción>"}, ...]}` con TODOS los IDs de entrada sin omitir ninguno."""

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


def validate_translation(en: str, es: str) -> tuple[bool, str]:
    if not isinstance(es, str) or not es.strip():
        return False, "empty"
    if Counter(TAG_RE.findall(en)) != Counter(TAG_RE.findall(es)):
        return False, f"tag_mismatch({TAG_RE.findall(en)} != {TAG_RE.findall(es)})"
    if Counter(FMT_RE.findall(en)) != Counter(FMT_RE.findall(es)):
        return False, f"fmt_mismatch({FMT_RE.findall(en)} != {FMT_RE.findall(es)})"
    return True, "ok"


def build_batches(items: list[tuple[str, list[str]]], max_items: int = 55, max_chars: int = 4800):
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


async def translate_batch(batch_idx: int, batch: list[tuple[str, list[str]]]) -> tuple[dict[str, str], list[tuple[str, list[str]]]]:
    payload = []
    for i, (en, ctxs) in enumerate(batch):
        ctx_desc = "; ".join(TABLE_DESCRIPTIONS.get(c, c) for c in ctxs[:2])
        payload.append({"id": i, "ctx": ctx_desc, "en": en})

    prompt = (
        f"Traduce el lote #{batch_idx} ({len(payload)} entradas) al español neutro.\n\n"
        f"{SYSTEM_RULES}\n\n"
        f"ENTRADAS JSON:\n{json.dumps(payload, ensure_ascii=False)}"
    )

    accepted: dict[str, str] = {}
    failed: list[tuple[str, list[str]]] = []
    try:
        res = await agent(
            prompt=prompt,
            schema=SCHEMA,
            role=f"Traducir lote global #{batch_idx} ({len(payload)} txt)",
            model="flash",
        )
        by_id = {int(it["id"]): it["es"] for it in res.get("items", []) if "id" in it and "es" in it}
        for i, (en, ctxs) in enumerate(batch):
            es = by_id.get(i)
            if es is not None:
                ok, _reason = validate_translation(en, es)
                if ok:
                    accepted[en] = es
                    continue
            failed.append((en, ctxs))
    except Exception as exc:
        log(f"[WARN] Batch #{batch_idx} error: {exc}")
        failed = list(batch)
    return accepted, failed


# Load existing translation cache
if CACHE_PATH.exists():
    cache: dict[str, str] = json.loads(CACHE_PATH.read_text(encoding="utf-8"))
else:
    cache = {}

lk_unique: dict[str, list[str]] = json.loads((WORK_DIR / "lk_unique.json").read_text(encoding="utf-8"))
sp_unique: dict[str, list[str]] = json.loads((WORK_DIR / "special_unique.json").read_text(encoding="utf-8"))

# Merge preserving context order (sort by context so similar tables batch together!)
combined: dict[str, list[str]] = {}
for src in (sp_unique, lk_unique):
    for k, v in src.items():
        combined.setdefault(k, [])
        for c in v:
            if c not in combined[k]:
                combined[k].append(c)

todo = [(k, v) for k, v in sorted(combined.items(), key=lambda kv: (kv[1][0] if kv[1] else "", kv[0])) if k not in cache]
log(f"Phase 3 Global texts: {len(combined):,} total unique, {len(cache):,} cached, {len(todo):,} to translate.")

phase("Traducir LanguageKeep + BattleEvent + EndrollPack")

WAVE_SIZE = 12
for attempt in range(1, 4):
    if not todo:
        break
    batches = build_batches(todo, max_items=55 if attempt == 1 else 30, max_chars=4800 if attempt == 1 else 2800)
    log(f"Attempt {attempt}: {len(todo):,} strings -> {len(batches)} batches (wave size {WAVE_SIZE})")
    next_todo: list[tuple[str, list[str]]] = []
    for w_start in range(0, len(batches), WAVE_SIZE):
        wave = list(enumerate(batches[w_start : w_start + WAVE_SIZE], start=w_start))
        results = await parallel(wave, lambda pair: translate_batch(pair[0], pair[1]))
        wave_ok = 0
        wave_fail = 0
        for acc, fl in results:
            cache.update(acc)
            wave_ok += len(acc)
            next_todo.extend(fl)
            wave_fail += len(fl)
        CACHE_PATH.write_text(json.dumps(cache, ensure_ascii=False, indent=2), encoding="utf-8")
        log(f"  Wave {w_start // WAVE_SIZE + 1}/{(len(batches) + WAVE_SIZE - 1) // WAVE_SIZE}: +{wave_ok} ok, {wave_fail} retry (total cached: {len(cache):,}/{len(combined):,})")
    todo = next_todo

remaining = [k for k in combined if k not in cache]
log(f"Phase 3 DONE: {len(combined) - len(remaining):,}/{len(combined):,} translated, {len(remaining)} remaining.")
print(json.dumps({"total": len(combined), "translated": len(combined) - len(remaining), "remaining": len(remaining)}))
