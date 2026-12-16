# Arquitectura del Proyecto — Digimon World Re:Digitize Decode Recomp

Este documento explica cómo funciona internamente la recompilación estática de **Digimon World Re:Digitize Decode** (`CTR-P-ADJJ`, Title ID `00040000000afc00`) de Nintendo 3DS hacia PC Windows 64-bit, qué responsabilidad cumple cada carpeta y qué reglas deben respetarse al mantener o extender el proyecto.

---

## 1. ¿Qué es la recompilación estática (AOT) frente a la emulación tradicional?

Un emulador tradicional de 3DS (como Citra o Azahar) traduce el código máquina **ARM11 (ARMv6K / Thumb / VFPv2)** del juego a instrucciones x86-64 **en tiempo real** mediante un compilador JIT (*Just-In-Time*) mientras juegas. En un procesador de bajo consumo como un **Intel N100** con **4 GB de RAM**, el JIT consume CPU adicional en picos de compilación dinámica y memoria extra para sus bloques de caché.

En este proyecto empleamos **recompilación estática Ahead-Of-Time (AOT)** con el ecosistema **`fearkov/3dsrecomp` + `fearkov/zakuro`**:

```mermaid
flowchart LR
    ROM["ROM .3ds descifrada<br/>(ExHeader + ExeFS/.code BLZ)"] --> RECOMP["fearkov/3dsrecomp<br/>(Descubrimiento ARM11/Thumb/VFP)"]
    RECOMP --> GEN["src/recompiled/generated/<br/>(Unidades .c + tabla de entradas)"]
    PATCH["src/recompiled/patches/<br/>(RECOMP_OVERRIDE manuales)"] --> CC["Compilador C nativo<br/>(MinGW-w64 GCC/Clang -O2)"]
    GEN --> CC
    CC --> DLL["build/recompiled/00040000000afc00.dll<br/>(Código nativo x86-64)"]
    SHELL["digimon-decode-pc.exe<br/>(src/platform + src/runtime)"] --> ZAK["extern/runtime-engine/zakuro.exe<br/>(Horizon OS HLE + PICA200 Vulkan + DSP)"]
    DLL --> ZAK
    ROM --> ZAK
```

1. **Descompresión y análisis estático (`3dsrecomp`):** Lee el ejecutable `.code` (comprimido con BLZ en el ExeFS), sigue el punto de entrada (`0x00100000`), llamadas directas, punteros en tablas de datos, tablas de salto (`switch`) y escaneo de prólogos para descubrir funciones ARM y Thumb.
2. **Emisión de código C (`src/recompiled/generated/`):** Traduce las instrucciones ARM11/Thumb/VFP a funciones C estándar que operan sobre una estructura `Context` (`r0..r15`, flags `N/Z/C/V/Q`, registros VFP `s0..s31`, punteros directos a páginas de memoria de 4 KiB).
3. **Sustituciones nativas y parches (`src/recompiled/patches/`):**
   * `3dsrecomp` reemplaza automáticamente divisiones de software de RVCT 4.1 (`__aeabi_uidivmod`, `__aeabi_idivmod`, etc.) por divisiones nativas x86-64.
   * Cualquier fix, mod o parche manual se escribe en `src/recompiled/patches/` mediante `RECOMP_OVERRIDE(0xADDR)` sin tocar el código generado.
4. **Compilación nativa a DLL:** MinGW-w64 (`gcc` o `clang`) compila todas las unidades C con `-O2 -ffp-contract=off -fno-math-errno` (preservando redondeo IEEE-754 exacto del hardware 3DS) a `00040000000afc00.dll`.
5. **Ejecución sobre Runtime HLE (`zakuro`) + Capa Modular PC (`digimon-decode-pc.exe`):**
   * Al ejecutarse, casi el **100 % de las instrucciones de CPU** se ejecutan como código máquina x86-64 nativo desde la DLL.
   * Las llamadas al sistema (`SVC`), servicios IPC de Horizon OS (`gsp::Gpu`, `dsp::DSP`, `fs:USER`, `hid:USER`, `APT:U`, etc.), la GPU **PICA200** (vía **Vulkan 1.4**) y el audio **DSP** se ejecutan en el runtime HLE (`zakuro`).
   * Si el juego realiza un salto indirecto hacia una dirección no descubierta en el primer paso, el runtime cae de forma segura al intérprete y registra la dirección como *hint* para incluirla en la siguiente recompilación.

---

## 2. Separación estricta de capas

Siguiendo la estructura diseñada para evitar colisiones entre código generado, runtime y plataforma:

| Capa | Carpeta | Responsabilidad | Regla de mantenimiento |
|---|---|---|---|
| **Código Recompilado** | `src/recompiled/generated/` | Código C crudo generado por `3dsrecomp`. | **Solo lectura manual.** Se regenera con `recompile.py`. |
| **Parches / Overrides** | `src/recompiled/patches/` | Hooks, fixes y versiones nativas (`RECOMP_OVERRIDE`). | Todo ajuste al comportamiento del juego va aquí. |
| **Runtime PC** | `src/runtime/graphics/` | Detección de Vulkan 1.4 y perfil de VRAM compartida (1x–2x). | Sin llamadas Win32/POSIX fuera de helpers aislados. |
| **Runtime Audio** | `src/runtime/audio/` | Parámetros de volumen, silencio y desactivación de micrófono. | Aislado de gráficos y CPU. |
| **Runtime Input** | `src/runtime/input/` | Sondeo de mandos XInput + mapeo WASD/teclado + táctil por mouse. | Mapeos configurables sin tocar el juego. |
| **Runtime OS** | `src/runtime/os/` | Sincronización de `settings.toml`, resolución de ROM/DLL y CLI del runtime. | Gestiona rutas de guardado en `data/`. |
| **Plataforma** | `src/platform/desktop/` | Punto de entrada (`main_desktop.cpp`) y procesos nativos (`win32_platform.cpp` / `posix_platform.cpp`). | Cero `#ifdef` dispersos en la lógica común. |
| **Externos** | `extern/` | Binario precompilado de `zakuro` (`runtime-engine/`) y código fuente de `3dsrecomp` (`third-party/`). | Separado del código propio para actualizar upstream fácilmente. |
| **Herramientas** | `tools/` | Scripts Python de análisis de ROM, extracción ExeFS/BLZ y automatización de compilación. | Nunca contaminan el target CMake del juego. |

---

## 3. Contrato ABI entre el código recompilado y el runtime (`RECOMP_ABI v8`)

Cada función generada por `3dsrecomp` tiene la firma:

```c
typedef uint32_t (*Code)(Context *ctx);
```

* **Memoria rápida por tabla de páginas:** `ctx->read_pages[addr >> 12]` y `ctx->write_pages[addr >> 12]` apuntan directamente a bloques de 4 KiB en RAM host. Los accesos a RAM normal (`FCRAM` / `LINEAR`) no requieren llamada a función; solo los registros MMIO o páginas especiales caen a `ctx->host->read32/write32`.
* **Presupuesto de ciclos (`ctx->budget`):** Cada bloque descuenta ciclos estimados; al agotarse retorna `RECOMP_STOPPED` con `ctx->exit = EXIT_BUDGET` para que el planificador de hilos de Horizon OS ceda tiempo a otros hilos o procese `VBlank`/`GSP`.
* **Atajos de SVC (ABI v7/v8):** Llamadas ultra-frecuentes como `GetSystemTick` y mutex no contendidos (`WaitSynchronizationN` / `ReleaseMutex`) se resuelven directamente en línea en C sin salir del código nativo.

---

## 4. Ventajas específicas en Digimon World Re:Digitize Decode

Según el análisis automatizado de la ROM ([`docs/rom-report.json`](rom-report.json)):

* **Sin módulos dinámicos `.cro`:** `cro_modules = []`. Todo el código ejecutable ARM11 reside de forma estática en `.code` (`0x00100000`–`0x004A05B8`). Esto elimina las reubicaciones dinámicas y simplifica tanto el descubrimiento de funciones como la escritura de `RECOMP_OVERRIDE`.
* **Fuente tipográfica propia (`/library/font.img`):** El juego trae su propia fuente de mapa de bits en RomFS, reduciendo la dependencia de `shared_font.bin` del sistema 3DS.
* **Shaders empaquetados (`/library/shaders.bin`):** Todos los shaders PICA200 del motor Tri-Crescendo están centralizados, facilitando la caché persistente y el análisis de renderizado.
