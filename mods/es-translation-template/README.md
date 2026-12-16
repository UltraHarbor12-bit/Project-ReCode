# Plantilla de Mod de Traducción al Español (Project Re:Code)

Coloca los archivos traducidos en las siguientes subcarpetas dentro de tu carpeta de mod (`mods/es-translation/`):

- `arcv/Keep/LanguageKeep_jp.res` — Tablas `BTX ` globales (menús, objetos, técnicas, Digimon, Digitter, correos).
- `arcv/map/event/*.pack` — Diálogos e historia de eventos de mapa.
- `arcv/Keep/GlobalKeepRes.res` — Texturas UI traducidas (opcional).
- `romfs/library/font.img` — Atlas de fuente con glifos españoles (`á é í ó ú ñ Ñ ¡ ¿ ü`).
- `exefs/code.ips` o `exefs/code.bps` — Parche opcional de código (VWF / textos embebidos en `code.bin`).

Empaqueta tu mod como `.recode` exclusivo de Project Re:Code con:
```powershell
python tools\mod-tools\recode_mod_composer.py pack mods\es-translation dist\es-translation.recode
```
