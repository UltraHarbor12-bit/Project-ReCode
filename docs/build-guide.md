# Guía de Compilación, Instalación y Uso (Optimizada para 4 GB RAM)

Esta guía documenta paso a paso cómo preparar el entorno ligero en Windows 64-bit, recompilar estáticamente **Digimon World Re:Digitize Decode**, compilar el lanzador C++20 y ejecutar/depurar el port sin saturar los **4 GB de RAM** de un equipo Intel N100.

---

## 1. Requisitos de Software (Toolchain Ligera)

En lugar de instalar Visual Studio completo (que consume >6 GB en disco y mucha RAM), usamos una toolchain 100 % ligera basada en **MinGW-w64 (UCRT) + Ninja + CMake + Rust GNU**:

1. **MinGW-w64 UCRT (`gcc`/`g++`/`ar`)** — vía `winget install BrechtSanders.WinLibs.POSIX.UCRT` (o `MartinStorsjo.LLVM-MinGW.UCRT`).
2. **Ninja** — vía `winget install Ninja-build.Ninja`.
3. **CMake** — ya disponible (`cmake 4.0.2`).
4. **Rustup (target `x86_64-pc-windows-gnu`)** — solo necesario para compilar `extern/third-party/3dsrecomp` (crate pequeño que compila en segundos sin dependencias pesadas).
5. **Runtime Zakuro v0.2.33 (binario precompilado Windows x86-64)** — se descarga directamente en `extern/runtime-engine/zakuro/` para **evitar** compilar un workspace Rust grande en 4 GB de RAM.

---

## 2. Protecciones de Memoria para 4 GB de RAM

Al compilar varios megabytes de código C generado por `3dsrecomp` en 4 GB de RAM:

1. **Límite de GC en GCC:** Tanto `CMakeLists.txt` (`DWRD_LOW_MEMORY_BUILD=ON`) como `3dsrecomp` aplican:
   ```text
   --param ggc-min-expand=20 --param ggc-min-heapsize=65536
   ```
   Esto obliga a GCC a recolectar basura frecuentemente y evita picos de varios GB por archivo.
2. **Control dinámico de RAM física:** `3dsrecomp/src/compile.rs` consulta `GlobalMemoryStatusEx` en Windows antes de lanzar cada proceso de compilación en paralelo y reserva 1 GiB libre para el sistema operativo.
3. **Sin LTO (`CMAKE_INTERPROCEDURAL_OPTIMIZATION OFF`) y `-j2`:** En `tools/build-helpers/build_all.py` limitamos el paralelismo de CMake/Ninja a 2 hilos para evitar *swapping* en disco.
4. **Nivel de optimización `-O2` con redondeo exacto (`-ffp-contract=off -fno-math-errno`):** Evita que el compilador fusione multiplicaciones/sumas en FMA que rompan la fidelidad matemática de la CPU ARM11/VFPv2.

---

## 3. Paso a Paso: Compilar Todo el Proyecto

### Paso A — Inspeccionar y/o extraer la ROM
```powershell
python tools\symbol-scripts\inspect_rom.py "Digimon World Re-Digitize Decode (Japan) [T-En by Operation Decoded v1.0].3ds" --json docs\rom-report.json
```
*(Opcional, solo si quieres abrir `.code` descomprimido en Ghidra/radare2)*:
```powershell
python tools\asset-extractors\extract_exefs_romfs.py "Digimon World Re-Digitize Decode (Japan) [T-En by Operation Decoded v1.0].3ds"
```

### Paso B — Compilar `3dsrecomp` (una sola vez)
```powershell
cd extern\third-party\3dsrecomp
cargo build --release -j 2
cd ..\..\..
```

### Paso C — Analizar y recompilar estáticamente el juego a DLL nativa
```powershell
python tools\build-helpers\recompile.py
```
Esto realiza automáticamente:
1. `3dsrecomp analyze` → guarda estadísticas de cobertura en `docs/recomp-analysis.txt`.
2. `3dsrecomp build` → genera los archivos C en `src/recompiled/generated/`, inyecta cualquier `RECOMP_OVERRIDE` de `src/recompiled/patches/` y compila `build/recompiled/00040000000afc00.dll`.

> **Consejo para Intel N100 / 4 GB RAM (3x más rápido e incremental):**
> Una vez que los `.c` están generados en `src/recompiled/generated/`, puedes compilarlos y enlazarlos de forma incremental con Ninja en 3 hilos (~450 MB de RAM pico):
> ```powershell
> python tools\build-helpers\compile_generated.py --jobs 3
> ```
> Las recompilaciones posteriores tras editar parches solo recompilan los archivos modificados.

### Paso D — Compilar el lanzador y capa runtime en C++20
```powershell
python tools\build-helpers\build_all.py
```
Genera `build/cmake/bin/digimon-decode-pc.exe`.

---

## 4. Ejecutar y Verificar

* **Comprobar hardware, Vulkan 1.4, mandos XInput y rutas:**
  ```powershell
  .\build\cmake\bin\digimon-decode-pc.exe --check-env
  ```
* **Prueba automatizada sin ventana (benchmark de arranque + porcentaje de código recompilado):**
  ```powershell
  .\build\cmake\bin\digimon-decode-pc.exe --headless 180 --profile
  ```
* **Jugar en PC en 1 sola pantalla con HUD fundido (defecto: Vulkan 1.4, 2x, `merged_hud`):**
  ```powershell
  .\build\cmake\bin\digimon-decode-pc.exe
  ```
* **Alternar en juego sin reiniciar:**
  * `F2` (o `R3` en mando): expande/colapsa la pantalla inferior centrada para menús, Digivice e inventario (`merged_hud` ↔ `merged_focus`).
  * `F3` (o `L3` en mando): oculta/muestra el HUD fundido durante cinemáticas (`merged_hud` ↔ `top_only`).
* **Recompilar el runtime parcheado con el parche de 1 pantalla (4 GB RAM-safe):**
  ```powershell
  $env:CARGO_BUILD_JOBS = "2"
  $env:CARGO_PROFILE_RELEASE_LTO = "false"
  $env:CARGO_PROFILE_RELEASE_DEBUG = "0"
  cd extern\runtime-engine\zakuro-src
  cargo build --release --bin zakuro
  Copy-Item target\release\zakuro.exe ..\zakuro\zakuro.exe -Force
  ```

---

## 5. Controles por Defecto en PC

| Botón 3DS | Teclado PC | Mando XInput / Xbox / PS |
|---|---|---|
| **Circle Pad (Movimiento)** | `W` `A` `S` `D` | Stick Izquierdo |
| **D-Pad** | Flechas | Cruceta (D-Pad) |
| **A / B / X / Y** | `K` / `J` / `I` / `U` | Botones frontales (posición 3DS) |
| **L / R** | `Q` / `E` | `LB` / `RB` (`L1` / `R1`) |
| **Start / Select** | `Enter` / `Backspace` | `Start` / `Back` (`Select`) |
| **Pantalla táctil** | Clic izquierdo sobre HUD/menú | Mouse |
| **Expandir/colapsar táctil al centro (`merged_focus`)** | `F2` | `R3` (clic stick derecho) |
| **Ocultar/mostrar HUD (`top_only`)** | `F3` | `L3` (clic stick izquierdo) |
| **Menú / Pausa / Pantalla completa** | `Esc` / `F1` / `F11` | Botón Home |

---

## 6. Cómo añadir parches u optimizaciones manuales (`src/recompiled/patches/`)

1. Edita [`src/recompiled/patches/decode_overrides.c`](../src/recompiled/patches/decode_overrides.c) agregando un bloque `RECOMP_OVERRIDE(0xDIRECCION)`:
   ```c
   RECOMP_OVERRIDE(0x00123450) {
       /* Tu lógica nativa o parche */
       TAIL_CALL(RECOMP_ORIGINAL(0x00123450));
   }
   ```
2. Vuelve a ejecutar `python tools\build-helpers\recompile.py`.
3. `src/recompiled/generated/` se regenera limpio y tus parches en `patches/` se compilan encima sin conflictos.
