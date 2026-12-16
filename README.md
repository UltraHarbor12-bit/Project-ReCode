# Project Re:Code — Digimon World Re:Digitize Decode (Native Static Recompilation Port)

<p align="center">
  <strong>Windows (x64) · Android (ARM64) · Linux &amp; Steam Deck (x86_64 / aarch64)</strong><br>
  <a href="#español">🇪🇸 Español</a> &nbsp;|&nbsp;
  <a href="#english">🇬🇧 English</a> &nbsp;|&nbsp;
  <a href="#日本語">🇯🇵 日本語</a>
</p>

---

<a id="español"></a>
## 🇪🇸 Español

**Project Re:Code** es un port nativo de recompilación estática (**AOT**) de *Digimon World Re:Digitize Decode* (Nintendo 3DS, `CTR-P-ADJJ`) para **Windows, Android y Linux / Steam Deck**, diseñado para ofrecer **60 FPS estables incluso en equipos de gama baja** y una experiencia moderna de **1 sola pantalla**.

### ⚠️ Aviso Legal y de Copyright
> **Este repositorio NO aloja ningún archivo con copyright.**
> No contiene ROMs (`.3ds`/`.cxi`), BIOS, fuentes del sistema, texturas extraídas del juego ni código C recompilado/extraído del binario original.
> Solo incluye el código fuente propio del port, los launchers, el runtime, scripts de compilación y el paquete de parche de traducción comunitaria `.recode`. Necesitas aportar tu propia copia legal del juego para compilar y jugar.

### 🤖 Transparencia sobre el Desarrollo con IA
> Este port fue desarrollado con **asistencia de Inteligencia Artificial**.
> No obstante, cada característica y optimización fue **probada rigurosamente en hardware real y modesto** (PC gama de entrada de 4 GB de RAM y móvil gama media/baja) con el objetivo explícito de que funcione de forma fluida y disfrutable en dispositivos de bajos recursos.

---

### ✨ Mejoras y Características del Port
- **Recompilación Estática AOT (99.9% código nativo):** ejecuta la lógica ARM11 del juego compilada directamente a código nativo de tu CPU (`x86_64` / `ARM64`), tanto en la **ROM Japonesa original** como en el parche **EN de Operation Decoded** (99.86%–99.9% de cobertura nativa).
- **Fusión a 1 Sola Pantalla (Single-Screen HUD):**
  - Detección directa de contexto en RAM (`0.00 ms` de sobrecoste GPU, sin tirones).
  - Muestra automáticamente solo lo necesario en cada escena: **Dock rápido Digivice** en exploración, **órdenes y especiales en combate**, menús del **Digivice**, **Inventario**, **Tiendas / Digi-Intercambio**, **Correo/Digitter**, y se oculta en cinemáticas y diálogos.
  - Botón rápido para alternar **Mapa ↔ Digitter** (`LT + X` / botón en barra) y atajo **Forzar 2da pantalla** (`F2` / `R3` en mando / botón táctil `2P` en Android) para casos específicos.
- **Gráficos 3D Mejorados (Vulkan / OpenGL):** resolución interna ajustable en vivo de **1x a 4x (hasta 960p)** y soporte panorámico **16:9 / 21:9** (menú rápido `F4` en PC/Linux o menú pausa en Android).
- **Launchers Digivice Nativos (ES · EN · 日本語):**
  - **Windows:** Launcher Win32 nativo ultra-ligero (`< 15 MB` RAM) con selector `ES | EN | JP`, verificador SHA-256 de ROMs, compilador AOT y exportador portable.
  - **Linux / Steam Deck:** Launcher nativo en Rust (`egui`, sin GTK/Qt/Python) listo para **Steam Deck Game Mode**, Wayland y X11.
  - **Android:** Launcher nativo ARM64 con soporte Vulkan + AAudio, controles táctiles translúcidos y auto-ocultado al conectar mando.
- **Sistema de Logros Integrado (`F6` / Launcher):** **32 logros** reales de gameplay (crianza, pesca, gimnasio, combates, evolución a formas Mega icónicas y créditos) con sistema **anti-spoiler `???`** (clic/toque para revelar si lo deseas) y banners de notificación estilo Digivice.
- **Save Editor Digivice (`F7` / Launcher):** edita tus ranuras `d00.bin`–`d02.bin` (especie y etapa evolutiva entre **210 Digimon** incluyendo Omegamon, estadísiticas, vidas, mochila de **30 slots / 399 objetos** y **Bits**) con copia de seguridad automática `.bin.bak`.
- **Discord Rich Presence:** muestra automáticamente en Discord en qué zona de la Isla File te encuentras y tu actividad actual (compatible con Windows y Linux vía Unix socket).
- **Soporte Total de Mandos y Teclado Virtual (OSK):** compatible con Xbox, PlayStation, Steam Deck y mandos Bluetooth/USB en Android (Backbone, GameSir, etc.) + teclado en pantalla manejable con mando.
- **Sistema Exclusivo de Mods `.recode`:** gestor puro en Rust con composición streaming de `ARCV0.BIN` (`< 4 MB` RAM pico) y caché SHA-256 instantánea.
- **Soporte Trilingüe Completo:** interfaz en **Español, Inglés y Japonés** + soporte total para **ROM JP Original** y **ROM EN Operation Decoded**.

---

### 📱 Dispositivos de Prueba y Rendimiento (Specs de Referencia)

| Plataforma | Dispositivo de Prueba | Especificaciones | Rendimiento Verificado |
|---|---|---|---|
| **PC (Windows x64)** | Mini-PC / Gama baja | **Intel Processor N100** (4C/4T) · **4 GB RAM** (~3.78 GB utilizables) · **Intel UHD Graphics** (Vulkan 1.4) · Windows 64-bit | **60 FPS estables hasta 4x (960p)** en 16:9 |
| **Android (ARM64)** | **Samsung Galaxy A72** (`SM-A725M`) | **Qualcomm Snapdragon 720G** · **Adreno 618** (Vulkan) · **Android 14** (API 34) | **60 FPS estables a 2x (480p)** en zonas abiertas y Digivice |

> **Nota sobre Android y carga de shaders:** en la versión de Android, al entrar por primera vez a una zona nueva o ver un efecto/menú nuevo, el juego puede experimentar pequeños tirones o bajadas momentáneas de FPS mientras Vulkan compila los shaders en segundo plano. **En cuanto se cargan esos shaders, el framerate se estabiliza de inmediato a 60 FPS.**

---

### 🇪🇸 Mod de Traducción al Español (`mods/project-recode-es.recode`)
Incluimos en la carpeta [`mods/project-recode-es.recode`](mods/project-recode-es.recode) el mod exclusivo con la traducción al español listo para usar:
- **IMPORTANTE:** Esta traducción **SOLO funciona usando como base la ROM parcheada al inglés por Operation Decoded v1.0**. No funcionará si intentas aplicarla sobre la ROM japonesa sin parchear.
- **Instalación:** en el Launcher (Windows, Android o Linux), selecciona tu ROM **EN (Operation Decoded v1.0)**, pulsa **`+ Instalar mod (.recode)`**, elige `mods/project-recode-es.recode`, actívalo y pulsa **`JUGAR`**.

---

### 🔑 Hashes de Referencia de las ROMs Requeridas

Usa estos hashes para verificar que tus copias descifradas (`.3ds` / `.cxi`) coinciden exactamente con las probadas (también puedes verificarlas desde *Herramientas → Verificar ROM* en el Launcher de Windows):

| Versión | Archivo de Referencia | Tamaño | CRC32 | SHA-1 | SHA-256 |
|---|---|---|---|---|---|
| **JP Original** *(sin parchear)* | `Digimon World Re-Digitize Decode (Japan).3ds` | `1,073,741,824` bytes (1 GiB) | `EBA2CE46` | `b163bf1551ad19d80240498c09ab8154ac364464` | `e83fff14a8e343119c72b4ec07f2d516663ad1447ac28caab5ef410c625b4fe4` |
| **EN Operation Decoded v1.0** *(requerida para el mod ES)* | `Digimon World Re-Digitize Decode (Japan) [T-En by Operation Decoded v1.0].3ds` | `1,073,741,824` bytes (1 GiB) | `DC915711` | `ceb8b4844aca1033ae8a600f9631684989949fa0` | `af0ecf7278870b10a5084437a6180e19fde83d7d7c0fbd190f2f9daba09bc834` |

*(Title ID: `00040000000AFC00` · Product Code: `CTR-P-ADJJ`)*

---

### 🛠️ Compilación Rápida
- **Windows:** revisa [`docs/build-guide.md`](docs/build-guide.md) (o ejecuta `tools/build-helpers/setup_build_env.ps1`).
- **Linux / Steam Deck:** ejecuta `./linux/install_deps.sh && ./linux/build_linux.sh` (ver [`docs/linux-guide.md`](docs/linux-guide.md)).
- **Android:** ejecuta `python tools/build-helpers/compile_android_aot.py` y `python tools/build-helpers/build_android_apk.py`.
- *(Opcional)* Para extraer el icono de Agumon y los iconos originales del HUD desde tu propia ROM, usa los scripts de `tools/asset-extractors/`.

---

### 🙏 Créditos
- **Operation Decoded:** créditos totales y agradecimiento especial por su fantástica traducción al inglés de *Digimon World Re:Digitize Decode*, la cual sirve tanto para jugar en inglés como de base indispensable para el mod de traducción al español.
- **3dsrecomp** y **Zakuro:** por las herramientas de recompilación estática y el motor runtime HLE de Nintendo 3DS sobre los que se construyó este port.
- **Bandai Namco Entertainment / Tri-Crescendo / Akiyoshi Hongo / Toei Animation:** creadores originales de *Digimon World Re:Digitize Decode*.

---
---

<a id="english"></a>
## 🇬🇧 English

**Project Re:Code** is a native static recompilation (**AOT**) port of *Digimon World Re:Digitize Decode* (Nintendo 3DS, `CTR-P-ADJJ`) for **Windows, Android, and Linux / Steam Deck**, engineered to deliver **locked 60 FPS even on low-end hardware** with a seamless **Single-Screen experience**.

### ⚠️ Copyright & Legal Notice
> **This repository does NOT host any copyrighted files.**
> No ROMs (`.3ds`/`.cxi`), BIOS/system fonts, extracted game assets, or lifted game C sources are included.
> It only provides the port's source code, native launchers, build scripts, and the community `.recode` Spanish translation patch. You must supply your own legally dumped copy of the game to build and play.

### 🤖 AI Development Transparency
> This port was built with **AI assistance**.
> However, every feature and optimization was **rigorously tested on real modest / low-end devices** with the goal of achieving smooth, stable performance on budget hardware.

---

### ✨ Key Enhancements
- **Native AOT Static Recompilation (~99.9% native code):** compiles the 3DS ARM11 game logic straight to native `x86_64` / `ARM64` code for both the **Original Japanese ROM** and the **Operation Decoded English Patch** (99.86%–99.9% native coverage).
- **Single-Screen HUD Fusion (0.00 ms GPU overhead):**
  - Reads exact UI context directly from guest RAM with zero micro-stutters.
  - Dynamically renders only relevant bottom-screen elements: **Digivice Quick Dock** while exploring, **Battle Orders & Finishers**, **Digivice Menu**, **Inventory**, **Shops / Digi-Exchange**, and **Mail/Digitter**, automatically hiding during cutscenes and dialogue.
  - Quick **Map ↔ Digitter** toggle (`LT + X` / HUD button) and **Force 2nd Screen** toggle (`F2` / `R3` / Android `2P` button) for special screens.
- **Upgraded 3D Graphics (Vulkan / OpenGL):** live **1x–4x internal resolution (up to 960p)** + **16:9 / 21:9 Widescreen** (`F4` live menu on PC/Linux, Quick Menu on Android).
- **Native Digivice Launchers (`ES | EN | 日本語`):**
  - **Windows:** Lightweight Win32 Launcher (`< 15 MB` RAM) with live language switcher, built-in SHA-256 ROM verifier, AOT compiler, and portable exporter.
  - **Linux / Steam Deck:** Zero-dependency native Rust `egui` Launcher tailored for **Steam Deck Game Mode**, Wayland, and X11.
  - **Android:** Native ARM64 Launcher (Vulkan + AAudio) with translucent touch controls and automatic hide when using a physical controller.
- **Built-in Achievements System (`F6` / Launcher):** **32 gameplay achievements** (raising, fishing, gym, combat, iconic Mega evolutions, ending credits) with **spoiler-free `???` masking** (click/tap to reveal) and Digivice-styled unlock banners.
- **Digivice Save Editor (`F7` / Launcher):** edit `d00.bin`–`d02.bin` slots (partner species/stage across **210 Digimon**, stats, lives, **30-slot / 399-item bag**, and **Bits**) with automatic `.bin.bak` backup.
- **Discord Rich Presence:** displays live File Island zone and current activity on Windows and Linux (Unix IPC socket).
- **Full Gamepad & Virtual Keyboard (OSK) Support:** plug-and-play Xbox, PlayStation, Steam Deck, and Bluetooth/USB Android controllers + gamepad-driven On-Screen Keyboard.
- **Exclusive `.recode` Mod System:** pure-Rust streaming `ARCV0.BIN` composer (`< 4 MB` peak RAM) with instant SHA-256 caching.
- **Full Trilingual Support:** **English, Japanese, and Spanish** UI across all platforms + full **JP Original** and **EN Operation Decoded** ROM support.

---

### 📱 Tested Hardware & Reference Specs

| Platform | Reference Device | Specifications | Verified Performance |
|---|---|---|---|
| **PC (Windows x64)** | Budget Mini-PC / Laptop | **Intel Processor N100** (4C/4T) · **4 GB RAM** (~3.78 GB usable) · **Intel UHD Graphics** (Vulkan 1.4) · Windows 64-bit | **Locked 60 FPS up to 4x (960p)** in 16:9 |
| **Android (ARM64)** | **Samsung Galaxy A72** (`SM-A725M`) | **Qualcomm Snapdragon 720G** · **Adreno 618** (Vulkan) · **Android 14** (API 34) | **Locked 60 FPS at 2x (480p)** in open areas & Digivice |

> **Android Shader Compilation Note:** On Android, entering a new area or triggering new effects for the first time may cause brief frame drops while Vulkan compiles shaders on the fly. **Once those shaders are loaded and cached, the framerate immediately stabilizes at 60 FPS.**

---

### 📦 Spanish Translation Mod (`mods/project-recode-es.recode`)
Included in [`mods/project-recode-es.recode`](mods/project-recode-es.recode) for Spanish-speaking players:
- **IMPORTANT:** This mod **ONLY works using the Operation Decoded v1.0 English-patched ROM as its base ROM** (it will not work on the unpatched Japanese dump).

---

### 🔑 Required Reference ROM Hashes

| Variant | Reference Filename | Size | CRC32 | SHA-1 | SHA-256 |
|---|---|---|---|---|---|
| **JP Original** *(unpatched)* | `Digimon World Re-Digitize Decode (Japan).3ds` | `1,073,741,824` bytes (1 GiB) | `EBA2CE46` | `b163bf1551ad19d80240498c09ab8154ac364464` | `e83fff14a8e343119c72b4ec07f2d516663ad1447ac28caab5ef410c625b4fe4` |
| **EN Operation Decoded v1.0** *(required base for ES mod)* | `Digimon World Re-Digitize Decode (Japan) [T-En by Operation Decoded v1.0].3ds` | `1,073,741,824` bytes (1 GiB) | `DC915711` | `ceb8b4844aca1033ae8a600f9631684989949fa0` | `af0ecf7278870b10a5084437a6180e19fde83d7d7c0fbd190f2f9daba09bc834` |

*(Title ID: `00040000000AFC00` · Product Code: `CTR-P-ADJJ`)*

---

### 🙏 Credits
- **Operation Decoded:** huge credit and thanks for their phenomenal English translation of *Digimon World Re:Digitize Decode*, which powers English gameplay and serves as the required base for the Spanish `.recode` mod.
- **3dsrecomp** & **Zakuro:** static recompilation toolchain and Nintendo 3DS HLE runtime foundation.
- **Bandai Namco Entertainment / Tri-Crescendo / Akiyoshi Hongo / Toei Animation:** original creators of *Digimon World Re:Digitize Decode*.

---
---

<a id="日本語"></a>
## 🇯🇵 日本語

**Project Re:Code** は、ニンテンドー3DS用ソフト『デジモンワールド リ：デジタイズ デコード』（`CTR-P-ADJJ`）を **Windows / Android / Linux・Steam Deck** 向けにネイティブ静的リコンパイル（**AOT**）移植したプロジェクトです。**ローエンド端末でも安定60FPS**かつ快適な**1画面プレイ**を目指して最適化されています。

### ⚠️ 著作権・免責事項
> **本リポジトリには著作権保護されたファイルは一切含まれていません。**
> ゲームROM（`.3ds`/`.cxi`）、BIOS・システムフォント、抽出済みアセット、ゲーム本体から生成されたCコードは配布していません。
> ビルドおよびプレイには、ご自身で適法に吸い出したROMをご用意ください。

### 🤖 AI活用に関するお知らせ
> 本ポートの開発には **AI（人工知能）** を活用しています。
> その上で、低スペック環境でも快適に動作させることを目的に、**実際のローエンドPCおよびミドルレンジスマートフォン上で徹底的な実機テストと最適化**を行っています。

---

### ✨ 主な機能・強化ポイント
- **静的リコンパイル AOT（約99.9% ネイティブ動作）:** 日本版オリジナルROM・英語版（Operation Decoded）ともにネイティブ実行に対応。
- **1画面統合HUD（GPU負荷 0.00ms）:** RAMからUI状態を直接読み取り、探索・バトル・デジヴァイス・アイテム・ショップ画面を1画面へ自動最適化。`F2` / `R3`（Androidは `2P` ボタン）でいつでも下画面を強制表示可能。
- **高解像度3D & ワイド画面:** **1x〜4x（最大960p）**、**16:9 / 21:9** ワイド表示、**Vulkan**（OpenGLフォールバック対応）。
- **マルチプラットフォーム・デジヴァイスランチャー（ES | EN | 日本語）:** Windows（Win32）、Linux / Steam Deck（Rust `egui`）、Android（ネイティブARM64）すべてで日本語UIに完全対応。
- **実績システム（`F6` / ランチャー）:** 育成・釣り・ジム・バトル・究極体進化・エンディングなど**全32実績**を搭載。ネタバレ防止の `???` 表示（クリックで開示可能）＆デジヴァイス風解除バナー付き。
- **デジヴァイス セーブエディタ（`F7` / ランチャー）:** `d00.bin`〜`d02.bin` のパートナー種族（全210体）・ステータス・持ち物（30枠／399種）・Bitを編集可能（自動 `.bak` バックアップ付き）。
- **Discord Rich Presence:** 現在のエリアやプレイ状況をDiscordへリアルタイム表示（Windows / Linux対応）。
- **コントローラー完全対応 & 仮想キーボード（OSK）:** Xbox / PlayStation / Steam Deck / Android Bluetooth・USBコントローラー対応。
- **専用MOD形式 `.recode`:** 省メモリ（`< 4 MB` RAM）・SHA-256キャッシュ対応の高速MOD管理。

---

### 📱 実機テスト環境（リファレンススペック）

| プラットフォーム | テスト端末 | スペック | 確認済みパフォーマンス |
|---|---|---|---|
| **PC（Windows x64）** | エントリーPC | **Intel Processor N100** (4C/4T) · **RAM 4 GB**（利用可能 約3.78 GB） · **Intel UHD Graphics** (Vulkan 1.4) · Windows 64-bit | **4x解像度（960p）16:9 で 60 FPS 安定** |
| **Android（ARM64）** | **Samsung Galaxy A72** (`SM-A725M`) | **Qualcomm Snapdragon 720G** · **Adreno 618** (Vulkan) · **Android 14** (API 34) | **2x解像度（480p）で 60 FPS 安定** |

> **Android版のシェーダー読み込みについて:** Android版では、新しいエリアやエフェクトを初回表示する際、Vulkanシェーダーのコンパイルにより一時的にフレームレートが低下することがあります。**シェーダーの読み込みが完了すると、すぐに60 FPSで安定します。**

---

### 📦 スペイン語翻訳MOD（`mods/project-recode-es.recode`）
- 同梱の [`mods/project-recode-es.recode`](mods/project-recode-es.recode) はスペイン語翻訳MODです。
- **注意:** このMODは **Operation Decoded v1.0 英語版パッチ済みROMをベースとした場合のみ動作します**（未パッチの日本版ROMでは動作しません）。

---

### 🔑 対応ROMハッシュ一覧（参照用）

| バージョン | ファイル名（参照） | サイズ | CRC32 | SHA-1 | SHA-256 |
|---|---|---|---|---|---|
| **日本版オリジナル**（未パッチ） | `Digimon World Re-Digitize Decode (Japan).3ds` | `1,073,741,824` bytes (1 GiB) | `EBA2CE46` | `b163bf1551ad19d80240498c09ab8154ac364464` | `e83fff14a8e343119c72b4ec07f2d516663ad1447ac28caab5ef410c625b4fe4` |
| **英語版 Operation Decoded v1.0**（スペイン語MODのベースに必須） | `Digimon World Re-Digitize Decode (Japan) [T-En by Operation Decoded v1.0].3ds` | `1,073,741,824` bytes (1 GiB) | `DC915711` | `ceb8b4844aca1033ae8a600f9631684989949fa0` | `af0ecf7278870b10a5084437a6180e19fde83d7d7c0fbd190f2f9daba09bc834` |

*(Title ID: `00040000000AFC00` · Product Code: `CTR-P-ADJJ`)*

---

### 🙏 クレジット
- **Operation Decoded:** 英語版ファン翻訳パッチを制作されたチームの皆様に深く感謝いたします（英語プレイおよびスペイン語 `.recode` MODのベースとして使用）。
- **3dsrecomp** & **Zakuro:** 静的リコンパイラおよび3DS HLEランタイム基盤の制作者・コントリビューターの皆様。
- **株式会社バンダイナムコエンターテインメント / トライクレッシェンド / 本郷あきよし・東映アニメーション:** 原作『デジモンワールド リ：デジタイズ デコード』の権利者の皆様。
