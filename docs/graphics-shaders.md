# Gráficos PICA200, Shaders y Renderizado Vulkan 1.4

Este documento explica cómo genera gráficos **Digimon World Re:Digitize Decode** en el hardware original de Nintendo 3DS (**DMP PICA200**) y cómo nuestro pipeline los traduce y renderiza de forma óptima en tu **Intel UHD Graphics (Xe-LP, Vulkan 1.4.323)** con **4 GB de RAM compartida**.

---

## 1. Arquitectura de la GPU original: DMP PICA200

A diferencia de las GPUs de PC modernas basadas en shaders completamente programables (Vertex + Fragment en GLSL/SPIR-V), la **PICA200** de Nintendo 3DS es una arquitectura híbrida única:

1. **Vertex & Geometry Shaders programables (bytecode propietario PICA):**
   * El juego carga binarios **DVLB / SHBIN** desde `/library/shaders.bin` (contenedor `MARV` de `28,540` bytes con exactamente **12 programas `DVLB`/`DVLP`** y **37 puntos de entrada `DVLE`**, librería interna `1.28.1`).
   * Al tener un conjunto tan compacto de 12 programas PICA200, la compilación a **SPIR-V** en Vulkan es casi instantánea y ocupa muy poca RAM en el Intel N100.
   * Procesan hasta 16 atributos de vértice, 96 constantes flotantes (`c0..c95`, matrices de vista/proyección/huesos de los Digimon), 4 constantes enteras y 16 booleanos de control de flujo.
2. **Etapa de Fragmento fija configurable (TEV — Texture Environment Combiners):**
   * **No existen fragment shaders programables en la 3DS.**
   * En su lugar, el hardware encadena **6 etapas TEV** (*combiners*) configuradas mediante registros MMIO de la PICA200. Cada etapa combina hasta 3 fuentes (`Texture0/1/2`, `PrimaryColor`, `FragmentPrimary/SecondaryColor`, `Previous`, `Constant`) mediante operaciones como `Replace`, `Modulate`, `Add`, `Interpolate`, `Dot3RGB`, etc.
3. **Iluminación por fragmento, LUTs y Niebla:**
   * La PICA200 calcula iluminación Phong/specular mediante **tablas de búsqueda (LUTs)** de 256 entradas cargadas en registros de GPU, además de soporte para *alpha test*, *fog* y *procedural textures (ProcTex)*.
4. **Doble pantalla y formato de Framebuffer:**
   * **Pantalla superior:** `400 × 240` (rotada 90° internamente en VRAM como `240 × 400`).
   * **Pantalla inferior táctil:** `320 × 240` (rotada como `240 × 320`).
   * **Texturas Morton-Swizzled (ETC1 / ETC1A4 / RGBA8 / RGB565 / A4):** Las texturas en FCRAM están ordenadas en bloques *Z-order* (Morton) de 8×8 píxeles, y muchas usan compresión **ETC1 / ETC1A4**.

---

## 2. Pipeline de Traducción PICA200 → Vulkan 1.4 (SPIR-V)

```mermaid
flowchart TD
    GAME["Código ARM11 Recompilado (DLL)<br/>Escribe Command List en FCRAM"] --> GSP["Servicio HLE gsp::Gpu<br/>Despacha Command Buffer"]
    GSP --> REG["Estado de Registros PICA200<br/>(VAO, 6 etapas TEV, LUTs, Blend, Depth)"]
    REG --> VS["Traductor de Vertex Shader PICA<br/>(Bytecode PICA → GLSL → Naga → SPIR-V)"]
    REG --> FS["Generador de Fragment Shader TEV<br/>(6 etapas TEV + Iluminación LUT + Fog → SPIR-V)"]
    REG --> TEX["Decodificador de Texturas<br/>(Deswizzle Morton + ETC1/ETC1A4 → VkImage)"]
    VS --> PIPE["VkGraphicsPipeline + Caché<br/>(Vulkan 1.4 en Intel UHD Xe-LP)"]
    FS --> PIPE
    TEX --> PIPE
    PIPE --> PRES["Presentación PC (Layout top_only / toggle táctil)<br/>Resolución interna 2x (800×480) sin stutter"]
```

### ¿Por qué Vulkan 1.4 nativo en Intel UHD Graphics (N100)?
Tu GPU integrada **Intel UHD Graphics (`0x8086:0x46d1`, driver `32.0.101.7080`)** expone **Vulkan 1.4.323**:
* **Menor carga de CPU en el Intel N100:** El driver OpenGL de Intel en Windows tiene mucho mayor overhead por draw call y suele producir *stuttering* al compilar combinaciones de TEV en tiempo real.
* **Compilación directa a SPIR-V vía `naga`:** El backend `zakuro-gpu` (basado en `ash` + `naga`) traduce los vertex shaders PICA y los estados TEV a **SPIR-V** nativo consumido directamente por el driver Vulkan de Intel.
* **Control eficiente de memoria compartida (4 GB RAM):** En una iGPU sin VRAM dedicada, cada textura o framebuffer gigante roba RAM del sistema operativo. Nuestro perfil desactiva *texture packs* descomprimidos y limita la escala interna a **2x (`800 × 480`)** (o **1x** si quieres el mínimo consumo absoluto).

---

## 3. Parche de Fusión a 1 Sola Pantalla (`MergedHud` + `MergedFocus`)

Para que *Digimon World Re:Digitize Decode* sea **100 % jugable en una sola pantalla de PC** (recuperando la sensación nativa de un port PC/PSP sin franjas negras desperdiciadas), implementamos un parche de composición en GPU ([`zakuro-single-screen.patch`](../src/runtime/graphics/single_screen_patch/zakuro-single-screen.patch)) sobre `zakuro-gpu` (Vulkan + OpenGL) y `zakuro`:

### Cómo funciona el HUD Custom PC en GPU + UI Nativa (`present.frag` + `egui`)
1. **Viewport único 16:9 (`top_shape = "wide16x9"`):** Ocupa toda la pantalla del monitor sin franjas negras laterales (también alternable en vivo a `5:3` o `21:9` con `F4`).
2. **Detector determinista por RAM de 3DS (`CampObjectManager @ 0x0052672C` — 0.00 ms GPU, < 2 µs CPU):**
   * En lugar de leer píxeles de vuelta desde la GPU (lo que introducía render passes extra y micro-tirones en la iGPU N100), `zakuro` lee directamente el árbol vivo de escenas `tc::obj::IObject` de `P10_EXE` en la memoria del juego (`UpdateAll @ 0x001EF420`, `UpdateOne @ 0x002CB888`, `DrawOne @ 0x002CB5EC`) recorriendo listas de prioridad (`+0x30`), hermanos (`+0x2C`) e hijos (`+0x24`):
     * **Vacío / Diálogos / Cinemáticas (`Empty`):** `Talk::Main`/`Text`, `Loading` (visible), `TitleControl`, `LogoWarning` → oculta el 100 % de las capas (`0` draw calls de HUD).
     * **Exploración (`Exploration` / `ExplorationDigitter`):** `camp::cf::TopMenu` (`0x004D4A04`) distingue exactamente si el panel derecho dibuja `CFTopMapSlot`/`MiniMap` (**Area Map**) o `CFTopLogSlot`/`News` (**Digitter**).
     * **Combate (`Combat`):** `camp::battle::BattleMenu` (`0x004D65EC`) — inmune a parpadeos o saltos hacia el mapa.
     * **Inventario (`Items`):** `camp::cf::ItemMenu` (`0x004D4A5C`) y `camp::battle::BattleItemMenu` (`0x004D6618`) — nunca desaparece al pasar el cursor sobre ítems como *Meat* ni se confunde con *Digitter*.
     * **Menús Centrados (`CenterMenu`):** `SystemMenu` (`0x004D4820`), `OptionMenu` (*Settings*, `0x004D47C8`), `SaveMenu` (`0x004D4AE0`), tiendas y cría — donde la pantalla superior solo muestra engranajes azules, el menú aparece centrado y grande (56 % del ancho).
     * **Digivice (`Digivice`):** `MainMenu` (`0x004D4AB4`) y los 20 submenús (`DigimonSelectMenu`, `SkillMenu`, `MailMenu`, `MapMenu`, `TamerMenu`, `CardMenu`, etc.).
3. **Suite de 6 HUDs PC con Texturas Originales (`hud_crop = "custom_pc"`, `assets/hud/*.png`):**
   * Extraídas de `ARCV0.BIN` → `Keep/GlobalKeepRes.res` mediante [`extract_hud_icons.py`](../tools/asset-extractors/extract_hud_icons.py) (`icon_digivice.png`, `icon_items.png`, `icon_praise.png`, `icon_scold.png`, `icon_sleep.png`, `icon_mail.png`, `icon_map.png`, `icon_battle.png`, `hud_cyber_bar.png`, `hud_accent_bar.png`, `hud_slot_frame.png`):
   * **1) Exploración (Area Map):** Oculta el bloque 3DS y muestra el **Dock Digivice de 6 ranuras** abajo-izquierda (`Digivice`, `Items`, `Praise`, `Scold`, `Sleep` + **toggle `DIGITTER` / `MAPA`**) controlable con mando (`Stick Derecho ◀/▶`, `LT + ◀▶/LB·RB/A`, `LT + X`), mouse o `1`–`6`, junto al **Mini-Radar `AREA MAP`** arriba-derecha.
   * **2) Exploración (Digitter):** Panel compacto y legible (28 % del ancho) arriba-derecha con la lista de mensajes Digitter y acceso rápido `[6 / LT+X] Mapa` para volver al radar.
   * **3) Combate (`BATTLE ORDERS`):** Recorta la franja superior `CAMERA L/R`, coloca las órdenes + carta `SPECIAL` **abajo a la derecha** (simétrico con la barra HP/MP/SP de abajo-izquierda para despejar el 100 % de la arena 3D) dentro de un chasis metálico con `icon_battle.png` y leyenda de mando (`D-Pad: Orden · [A]: Usar · [Y]: SPECIAL · [L/R]: Cámara`).
   * **4) Inventario (`ITEM LIST`):** Recorta **todo** el fondo azul 3DS dejando solo la grilla oscura `2×5` envuelta en un marco metálico verde-cian con `icon_items.png` y controles de mando (`D-Pad: Elegir · [A]: Usar · [L/R]: Página · [Y]: Ordenar · [B]: Salir`).
   * **5) Digivice (`DIGIVICE` y submenús como `DIGIMON`):** Posicionado limpio **arriba a la derecha** (sin tapar a tu Digimon ni los corazones `LIFE`), envuelto en el marco metálico azul cian con `icon_digivice.png` y controles (`D-Pad: Mover · [A]: Abrir · [X]: Vista · [B]: Volver`).
   * **6) Sistema / Ajustes (`DIGIVICE SYSTEM`):** Menú centrado en grande (56 % del ancho) para *System*, *Settings*, *Save/Load* y tiendas, con chasis metálico azul y controles (`D-Pad: Elegir · [A]: Confirmar · [B]: Volver`).
4. **Otros modos seleccionables en vivo (`F4`):**
   * **`Panel Inteligente Completo` (`smart_full`):** Panel unificado completo sin cortes; soporta esquinas fijas y posicionamiento libre `Personalizada (X/Y)` inspirado en *MH4U Project Zax*.
   * **`Widgets Separados` (`widgets_split`)**, **`Solo Minimapa` (`minimap_only`)** y **`Solo Barra Órdenes / Digivice` (`orders_bar`)**.
5. **Menú en vivo de Gráficos y HUD (`F4`) + Teclado Virtual para Mando (OSK):**
   * `F4` permite cambiar **sin reiniciar**: **Resolución interna 3D (`1x` / `2x` / `3x` / `4x`)**, **Aspecto (`5:3` / `16:9` / `21:9`)**, filtro, interpolación 60 FPS, modo HUD, posición/escala/opacidad, Mini-Radar y Barra Rápida PC.
   * Cuando el juego abre el applet de teclado (`SWKBD`, p. ej. para nombrar al protagonista o al Digimon), aparece un **Teclado Virtual QWERTY** controlable íntegramente con **mando** (D-Pad/Stick + `A`/`B`/`X`/`Y`/`Start`/`Select`), mouse o teclado físico.

### Atajos en caliente (Teclado y Mando)
| Acción | Teclado | Mando (XInput / Xbox / PS) |
|---|---|---|
| **Acciones rápidas HUD de exploración (Digivice / Items / Praise / Scold / Sleep / Digitter)** | `1`–`6` o clic sobre los iconos | `Stick Derecho ◀/▶` o `LT + ◀▶/LB·RB` para elegir · **`LT + A`** para usar |
| **Alternar al instante Area Map ↔ Digitter** | `6` o clic en la 6.ª ranura / botón superior | **`LT + X`** (o elegir la 6.ª ranura) |
| **Abrir menú en vivo de Gráficos 3D (1x–4x, 16:9) y HUD** | `F4` | Menú `Esc`/`Home` → *PC Graphics & HUD* |
| **Expandir / colapsar menú táctil al centro (`merged_hud` ↔ `merged_focus`)** | `F2` | `R3` (clic stick derecho) |
| **Ocultar / mostrar HUD fundido (`merged_hud` ↔ `top_only`)** | `F3` | `L3` (clic stick izquierdo) |
| **Pantalla completa** | `F11` | Menú `Esc`/`Home` |
| **Teclado Virtual (SWKBD)** | Teclado físico o clic | D-Pad/Stick + `A` escribir · `B` borrar · `X` espacio · `Y`/`L` mayús · `Start` OK · `Select` cancelar |

---

## 4. Perfiles de Renderizado Recomendados para Intel N100 / 4 GB RAM

| Perfil | Comando | Resolución Interna | Uso estimado RAM/VRAM | Uso recomendado |
|---|---|---|---:|---|
| **1 Pantalla HUD Fundido (Defecto)** | `digimon-decode-pc.exe` | **2x** (`800×480` / 720p ventana) | ~450–700 MB | Mejor experiencia PC en 1 sola pantalla (`F2`/`R3` expande menús) |
| **Ultra ligero (1x)** | `digimon-decode-pc.exe --scale 1` | **1x** (`400×240`) | ~300–450 MB | Máxima estabilidad si tienes otras apps abiertas en 4 GB RAM |
| **1 Pantalla Menú Expandido** | `digimon-decode-pc.exe --layout merged_focus` | **2x** | ~450–700 MB | Arranca directamente con la táctil centrada y grande |
| **Depuración / Benchmark** | `digimon-decode-pc.exe --headless 300 --profile` | Sin ventana | Mínimo | Mide FPS, cobertura recompilada y funciones calientes |
