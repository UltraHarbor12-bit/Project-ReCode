# Project Re:Code — Guía de Linux y Steam Deck

**Project Re:Code** (port nativo de recompilación estática AOT de *Digimon World Re:Digitize Decode*) soporta **Linux nativo** (`x86_64` y `aarch64`) incluyendo **Ubuntu/Debian, Arch Linux, Fedora, openSUSE y SteamOS / Steam Deck**.

---

## Características de la rama Linux

- **AOT Nativo (`00040000000afc00.so`)**: compila los 174 archivos C de 3dsrecomp con Clang/GCC + Ninja (`-O2 -fPIC -ffp-contract=off -fno-math-errno`), exactamente igual que en Windows y Android.
- **Launcher Digivice Nativo (`zakuro --launcher`)**: interfaz completa con la estética ciber-azul de Decode en `egui` (sin dependencias de GTK, Qt ni Python en ejecución), ideal para escritorio Linux y **Steam Deck Game Mode**.
- **Gestor de Mods `.recode` 100% Rust**: instala y aplica tu traducción al español (`.recode`) con parches streaming de `ARCV0.BIN` + tabla `MARV` en `< 4 MB` de RAM y caché SHA-256 instantánea.
- **Renderizado GPU Vulkan (y fallback OpenGL)** con soporte nativo para **Wayland** y **X11**, audio ALSA/PipeWire/PulseAudio, mandos Xbox/DualSense/Steam Deck (`evdev`/`gilrs`), **Discord Rich Presence** vía Unix socket (`$XDG_RUNTIME_DIR/discord-ipc-*`), **Sistema de Logros** (`F6`, anti-spoiler `???`) y **Save Editor Digivice** (`F7`).

---

## 1. Instalar dependencias

Desde la raíz del proyecto:

```bash
chmod +x linux/install_deps.sh linux/build_linux.sh linux/AppRun
./linux/install_deps.sh
```

El script detecta automáticamente **apt** (Ubuntu/Debian/Mint/Pop!_OS), **pacman** (Arch/Manjaro/SteamOS), **dnf** (Fedora/Nobara/Bazzite) o **zypper** (openSUSE) e instala Rust si no está presente.

---

## 2. Compilar y empaquetar en 1 comando

```bash
./linux/build_linux.sh
```

Opciones útiles:
- `./linux/build_linux.sh --jobs 2` — limita hilos en PCs con 4 GB de RAM (el script ya lo ajusta automáticamente leyendo `/proc/meminfo`).
- `./linux/build_linux.sh --skip-aot` — omite recompilar `00040000000afc00.so` si ya está generado.
- `./linux/build_linux.sh --appimage` — además genera `dist/ProjectReCode-<arch>.AppImage` (requiere `appimagetool`).

Al terminar obtendrás:
- Carpeta portable: `dist/ProjectReCode-Linux-<arch>/`
- Archivo comprimido: `dist/ProjectReCode-Linux-<arch>.tar.gz`

---

## 3. Ejecutar el juego

1. Coloca tu ROM de *Digimon World Re:Digitize Decode* (versión **JP** o **EN**, `.3ds`/`.cxi`) en `dist/ProjectReCode-Linux-<arch>/roms/` (o selecciónala desde el Launcher con `+ Añadir ROM`).
2. Ejecuta:

```bash
cd dist/ProjectReCode-Linux-$(uname -m)
./run.sh
```

3. *(Opcional)* Para instalar la traducción al español, pulsa **`+ Instalar .recode`** en el Launcher y elige tu paquete `.recode`.
4. Pulsa **`» JUGAR`** — el juego arranca directamente en la misma ventana con HUD de 1 pantalla (16:9), Vulkan y AOT.

---

## 4. Steam Deck (SteamOS / Game Mode)

1. Copia la carpeta `dist/ProjectReCode-Linux-x86_64/` (o el `.AppImage`) a tu Steam Deck (por ejemplo `~/Games/ProjectReCode/`).
2. En **Modo Escritorio**, abre Steam → **Añadir un juego que no es de Steam** → elige `run.sh` (o el `.AppImage`).
3. En Propiedades de Steam NO hace falta activar Proton (es **100% nativo de Linux**).
4. En **Game Mode**, el Launcher Digivice abre a pantalla completa y el botón **`» JUGAR`** entra directo al juego en la misma ventana.
5. Activa el preset de mando **Gamepad with Joystick Trackpad** (el trackpad derecho también sirve como pantalla táctil instantánea).

---

## 5. Atajos útiles en Linux

| Tecla / Mando | Función |
|---|---|
| `F4` | Menú de Gráficos 3D y HUD (1x–4x, 16:9, posición HUD) |
| `F6` | Sistema de Logros (32 logros con anti-spoiler `???`) |
| `F7` | Save Editor Digivice (Digimon, Mochila, Bits) |
| `F2` / `R3` | Forzar / expandir 2da pantalla (tiendas, menús especiales) |
| `F3` / `L3` | Ocultar / mostrar HUD en cinemáticas |
| `F11` | Pantalla completa |
| `LT + D-Pad / A` | Navegar y activar botones del Dock Digivice en exploración |
| `Esc` / Botón Guía | Menú de pausa y Save States (`F5` guardar / `F8` cargar) |

---

## 6. Solución rápida de problemas

- **Wayland vs X11**: si tu compositor Wayland tiene algún problema con Vulkan, fuerza XWayland con `WINIT_UNIX_BACKEND=x11 ./run.sh`.
- **Vulkan no inicia**: verifica `vulkaninfo --summary` e instala `mesa-vulkan-drivers` (Ubuntu/Debian) o `vulkan-radeon` / `vulkan-intel` (Arch). Si tu GPU no soporta Vulkan, el port hace fallback automático a OpenGL.
- **Audio en PipeWire**: instala `pipewire-alsa` para que el backend ALSA enrute directamente por PipeWire con latencia mínima.
