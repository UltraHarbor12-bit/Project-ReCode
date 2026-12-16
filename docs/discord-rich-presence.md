# Discord Rich Presence (Project Re:Code)

Muestra en tu perfil de Discord que juegas a *Digimon World Re:Digitize Decode*, **la zona en la que estás** y qué estás haciendo. El idioma se elige solo:

| ROM / mods activos | Idioma en Discord | Ejemplo |
|---|---|---|
| ROM JP original | Japonés | はじまりの街（南口） · 探索中 |
| ROM EN (Operation Decoded) | Inglés | File City (South Entrance) · Exploring |
| ROM EN + mod `es-translation` | Español | Ciudad File (Entrada Sur) · Explorando |

## Configuración
El port ya trae la aplicación oficial de Project Re:Code (**Application ID `1582220675429699656`**): solo hace falta tener Discord abierto y la casilla de **Herramientas → Discord** marcada.

### Para el dueño de la aplicación: iconos
En <https://discord.com/developers/applications> → tu aplicación → **Rich Presence → Art Assets**, sube las imágenes de `assets/discord/upload/` con el mismo nombre de archivo (sin `.png`): `recode_logo`, `explore`, `battle`, `items`, `digivice`, `menu` y `activity`.

### Usar una aplicación propia (opcional)
1. Entra en <https://discord.com/developers/applications> → **New Application**.
   - El nombre de la aplicación es lo que Discord muestra como *"Jugando a …"*: ponle **Digimon World Re:Digitize Decode**.
2. Copia el **Application ID** (pestaña *General Information*).
3. *(Opcional, para tener iconos)* Ve a **Rich Presence → Art Assets** y sube las imágenes de `assets/discord/upload/` **con el mismo nombre de archivo** (sin `.png`):
   - `recode_logo`: icono grande.
   - `explore`, `battle`, `items`, `digivice`, `menu`, `activity`: iconos pequeños según lo que estés haciendo.
4. Cierra el lanzador y cambia `discord_app_id` en `data/launcher_config.json` por tu ID (el lanzador ya no muestra este campo: viene el ID oficial por defecto).

Discord tiene que estar abierto en el PC (la app de escritorio). Si no lo está, el juego funciona igual y se conecta solo cuando abras Discord.

## Qué se muestra
- **Línea 1:** zona actual. Si estás en un menú o en combate, se mantiene la última zona.
- **Línea 2:** actividad, según el detector de escenas del port: explorando, en combate, usando objetos, en el Digivice, en un menú o en una actividad (entrenamiento, minijuegos…).
- Tiempo de sesión y texto de la edición (japonés original, Operation Decoded o traducción al español).

## Cómo funciona (técnico)
- **Código del mapa actual:** se lee de la RAM del juego en `0x004FB6DC` (por ejemplo `tow01`). Es el buffer que `P10_EXE` usa para cargar `map/%s.res` y `map/text/%s_text.pack` (`0x002C0B40`).
- **Nombres de zona:** `tools/discord/build_zone_table.py` lee el identificador de nombre de cada `map/<código>.res` (KCAP entrada 1 → subentrada 2, bloque de 52 bytes, `u32 @ +0x1C`) y busca ese identificador en `LanguageKeep btx_14` de cada idioma. El resultado está en `assets/discord/zones.toml` (123 mapas).
- **Runtime:** `extern/runtime-engine/zakuro-src/crates/zakuro/src/discord.rs` hace una lectura por segundo y habla con Discord por su conexión local (tubería con nombre `\\.\pipe\discord-ipc-N` en Windows, socket Unix en Linux), en un hilo propio. Envía como mucho una actualización cada 15 s.
- **Configuración:** el lanzador escribe `data/discord_presence.toml` antes de cada partida.

Si añades o cambias traducciones de nombres de zona, vuelve a generar la tabla:
```powershell
python tools\discord\build_zone_table.py
```
