// ---------------------------------------------------------------------------
// Launcher UI languages: Spanish, English, Japanese.
// Picked from the Windows display language (GetUserDefaultUILanguage); override with
// "ui_language": "es" | "en" | "ja" in data/launcher_config.json ("auto" = detect).
// ---------------------------------------------------------------------------
enum class UiLang { ES = 0, EN = 1, JA = 2 };

UiLang g_ui_lang = UiLang::EN;

struct TrEntry {
    const char* key;
    const char* text[3]; // es, en, ja
};

const TrEntry kTr[] = {
    // header / hardware pill
    { "subtitle", { "Digimon World Re:Digitize Decode  -  Recompilación estática nativa para PC",
                    "Digimon World Re:Digitize Decode  -  PC Native Static Recompilation",
                    "Digimon World Re:Digitize Decode  -  PCネイティブ静的リコンパイル" } },
    { "hw_pads", { "Mandos", "Pads", "コントローラー" } },
    { "hw_native", { "OK (nativo 99.9%)", "OK (99.9% native)", "OK（ネイティブ 99.9%）" } },
    { "hw_interp", { "Intérprete", "Interpreter", "インタプリタ" } },
    { "hw_missing", { "Falta", "Missing", "なし" } },
    // card 1: ROMs
    { "rom_title", { "ROM / VERSIÓN DEL JUEGO", "ROM / GAME VERSION", "ROM / ゲームバージョン" } },
    { "rom_badge", { "Soporta JP original + EN", "Supports JP original + EN", "JP版 + EN版に対応" } },
    { "rom_none", { "No se encontraron ROMs .3ds/.cxi en la raíz ni en roms/.\nPulsa «+ Añadir ROM» para elegir tu copia JP o EN.",
                    "No .3ds/.cxi ROMs found in the root folder or in roms/.\nClick '+ Add ROM' to choose your JP or EN copy.",
                    "ルートまたは roms/ に .3ds/.cxi ROM が見つかりません。\n「+ ROMを追加」でJP版またはEN版を選んでください。" } },
    { "rom_active", { "ACTIVA", "ACTIVE", "使用中" } },
    { "btn_add_rom", { "+ Añadir ROM (.3ds / .cxi)", "+ Add ROM (.3ds / .cxi)", "+ ROMを追加 (.3ds / .cxi)" } },
    { "btn_rescan", { "Re-escanear", "Rescan", "再スキャン" } },
    { "btn_open_roms", { "Carpeta roms/", "roms/ folder", "roms/ フォルダ" } },
    { "variant_jp", { "JP original", "JP original", "日本版（オリジナル）" } },
    { "variant_en", { "EN (Operation Decoded)", "EN (Operation Decoded)", "英語版（Operation Decoded）" } },
    { "variant_unknown", { "ROM de 3DS", "3DS ROM", "3DS ROM" } },
    // card 2: mods
    { "mods_title", { "MODS EXCLUSIVOS (.recode / TRADUCCIONES)", "EXCLUSIVE MODS (.recode / TRANSLATIONS)", "専用MOD（.recode / 翻訳）" } },
    { "mods_badge", { "Formato Re:Code v1", "Re:Code v1 format", "Re:Code v1 形式" } },
    { "mods_none", { "No hay mods instalados en mods/.\nUsa «+ Instalar mod» o coloca tu mod de traducción en mods/.",
                     "No mods installed in mods/.\nUse '+ Install mod' or put your translation mod in mods/.",
                     "mods/ にMODがありません。\n「+ MODをインストール」を使うか、翻訳MODを mods/ に置いてください。" } },
    { "tag_trans", { "TRAD", "TRANS", "翻訳" } },
    { "btn_install_mod", { "+ Instalar mod (.recode)", "+ Install mod (.recode)", "+ MODをインストール (.recode)" } },
    { "btn_open_mods", { "Abrir carpeta mods/", "Open mods/ folder", "mods/ フォルダを開く" } },
    // card 3: graphics
    { "gfx_title", { "GRÁFICOS 3D Y HUD (1 PANTALLA)", "3D GRAPHICS & HUD (1 SCREEN)", "3Dグラフィック & HUD（1画面）" } },
    { "gfx_badge", { "Sincronizado con F4", "Synced with F4", "F4 と同期" } },
    { "lbl_res", { "Resolución 3D:", "3D resolution:", "3D解像度:" } },
    { "lbl_aspect", { "Relación aspecto:", "Aspect ratio:", "アスペクト比:" } },
    { "aspect_169", { "16:9 Completo", "16:9 Full", "16:9 フル" } },
    { "aspect_53", { "5:3 Original", "5:3 Original", "5:3 オリジナル" } },
    { "aspect_219", { "21:9 Ultra", "21:9 Ultra", "21:9 ウルトラ" } },
    { "lbl_mode", { "Modo 1 pantalla:", "1-screen mode:", "1画面モード:" } },
    { "hud_custom", { "HUD para PC", "PC Custom HUD", "PC用HUD" } },
    { "hud_smart", { "Panel Smart", "Smart Panel", "スマートパネル" } },
    { "hud_classic", { "Clásico 3DS", "Classic 3DS", "3DSクラシック" } },
    { "lbl_engine", { "Motor gráfico:", "Graphics API:", "描画エンジン:" } },
    { "api_vulkan", { "Vulkan 1.4 (recomendado)", "Vulkan 1.4 (recommended)", "Vulkan 1.4（推奨）" } },
    { "chk_full", { "Iniciar en pantalla completa", "Start in fullscreen", "フルスクリーンで起動" } },
    { "chk_fps", { "Mostrar contador de FPS", "Show FPS counter", "FPSを表示" } },
    { "chk_minimap", { "Mini-radar / Digitter", "Mini-radar / Digitter", "ミニレーダー / Digitter" } },
    { "chk_pcbar", { "Dock rápido Digivice (6 slots)", "Digivice quick dock (6 slots)", "デジヴァイス クイックドック（6枠）" } },
    // card 4: build / export
    { "build_title", { "COMPILAR (AOT) Y EXPORTAR BUILD", "COMPILE (AOT) & EXPORT BUILD", "コンパイル（AOT）& ビルド書き出し" } },
    { "build_badge", { "Portable o con lanzador", "Portable or with launcher", "ポータブル / ランチャー付き" } },
    { "lbl_build", { "Tipo de build:", "Build type:", "ビルド形式:" } },
    { "exp_portable", { "Portable (sin lanzador)", "Portable (no launcher)", "ポータブル（ランチャーなし）" } },
    { "exp_launcher", { "Con lanzador (mods)", "With launcher (mods)", "ランチャー付き（MOD）" } },
    { "portable_hint", { "Modo portable: doble clic en ProjectReCode.exe abre el juego directo (incluye ROM + mods activos).",
                         "Portable mode: double-click ProjectReCode.exe to start the game directly (includes ROM + active mods).",
                         "ポータブル: ProjectReCode.exe をダブルクリックで直接起動（ROM + 有効なMODを同梱）。" } },
    { "chk_exp_rom", { "Incluir la ROM activa en la carpeta exportada (opcional)",
                       "Include the active ROM in the exported folder (optional)",
                       "書き出しフォルダに使用中のROMを含める（任意）" } },
    { "btn_compile", { "Compilar ROM (AOT)", "Compile ROM (AOT)", "ROMをコンパイル (AOT)" } },
    { "btn_export_portable", { "Exportar portable", "Export portable", "ポータブル書き出し" } },
    { "btn_export_launcher", { "Exportar lanzador", "Export launcher", "ランチャー書き出し" } },
    { "btn_open_dist", { "Abrir dist/", "Open dist/", "dist/ を開く" } },
    // shortcuts strip + footer
    { "shortcuts", { "Atajos en juego:   [F4] Gráficos y HUD   |   [F6] Logros   |   [F7] Save Editor   |   [1-6 / LT+A] Dock   |   [F2 / R3] Táctil   |   [F11] Pantalla completa",
                     "In-game shortcuts:   [F4] Graphics & HUD   |   [F6] Achievements   |   [F7] Save Editor   |   [1-6 / LT+A] Dock   |   [F2 / R3] Touch   |   [F11] Fullscreen",
                     "ゲーム中:   [F4] グラフィック   |   [F6] 実績   |   [F7] セーブ編集   |   [1-6 / LT+A] ドック   |   [F2 / R3] タッチ   |   [F11] 全画面" } },
    { "btn_save_editor", { "◈ Save Editor", "◈ Save Editor", "◈ セーブ編集" } },
    { "st_save_editor_open", { "Save Editor abierto (guarda cambios y carga tu ranura d00/d01/d02 en el juego).",
                               "Save Editor opened (save changes and load slot d00/d01/d02 in-game).",
                               "セーブエディタを開きました（保存後、ゲーム内でスロットを読み込んでください）。" } },
    { "btn_achievements", { "★ Logros", "★ Achievements", "★ 実績" } },
    { "ach_title", { "★ SISTEMA DE LOGROS — PROJECT RE:CODE", "★ ACHIEVEMENTS — PROJECT RE:CODE", "★ 実績システム — PROJECT RE:CODE" } },
    { "ach_stats", { "Especies: {0}  |  Comidas: {1}  |  Peces: {2}  |  Gym: {3}  |  Combates: {4}  |  Zonas: {5}",
                     "Species: {0}  |  Meals: {1}  |  Fish: {2}  |  Gym: {3}  |  Battles: {4}  |  Areas: {5}",
                     "種族: {0}  |  食事: {1}  |  釣り: {2}  |  ジム: {3}  |  バトル: {4}  |  エリア: {5}" } },
    { "ach_secret_title", { "???  (Logro Secreto)", "???  (Secret Achievement)", "???  （シークレット実績）" } },
    { "ach_secret_desc", { "Oculto para evitar spoilers. Haz clic aquí para revelar este logro.",
                           "Hidden to avoid spoilers. Click here to reveal this achievement.",
                           "ネタバレ防止のため非表示。クリックすると内容を表示します。" } },
    { "ach_reveal_title", { "Revelar logro secreto", "Reveal secret achievement", "シークレット実績を表示" } },
    { "ach_reveal_prompt", { "¿Quieres revelar este logro secreto?\n\nPuede contener spoilers de historia o evoluciones Mega.",
                             "Do you want to reveal this secret achievement?\n\nIt may contain story or Mega evolution spoilers.",
                             "このシークレット実績を表示しますか？\n\nストーリーや究極体進化のネタバレを含む場合があります。" } },
    { "ach_revealed_tag", { "REVELADO", "REVEALED", "表示済" } },
    { "btn_tools", { "Herramientas", "Tools", "ツール" } },
    { "btn_save", { "Guardar ajustes", "Save settings", "設定を保存" } },
    { "btn_play", { "JUGAR", "PLAY", "プレイ" } },
    { "btn_loading", { "CARGANDO...", "LOADING...", "読み込み中..." } },
    // status bar
    { "st_ready", { "Listo  |  ROM: {0}  |  {1} mod(s) activos  |  {2}x {3} ({4})",
                    "Ready  |  ROM: {0}  |  {1} active mod(s)  |  {2}x {3} ({4})",
                    "準備完了  |  ROM: {0}  |  有効なMOD: {1}  |  {2}x {3} ({4})" } },
    { "st_no_rom", { "Añade una ROM .3ds/.cxi descifrada (JP original o EN Operation Decoded) para jugar.",
                     "Add a decrypted .3ds/.cxi ROM (JP original or EN Operation Decoded) to play.",
                     "プレイするには復号済みの .3ds/.cxi ROM（JP版 または EN Operation Decoded）を追加してください。" } },
    { "st_save_err", { "Error guardando settings.toml: {0}", "Error saving settings.toml: {0}", "settings.toml の保存に失敗しました: {0}" } },
    { "st_saved", { "Ajustes guardados en launcher_config.json y settings.toml.",
                    "Settings saved to launcher_config.json and settings.toml.",
                    "設定を launcher_config.json と settings.toml に保存しました。" } },
    { "st_tools_saved", { "Herramientas: ajustes guardados.", "Tools: settings saved.", "ツール: 設定を保存しました。" } },
    { "st_deps_ok", { "Herramientas de compilación instaladas. Abre una consola nueva y sigue docs/build-guide.md.",
                      "Build tools installed. Open a new console and follow docs/build-guide.md.",
                      "ビルドツールをインストールしました。新しいコンソールを開き docs/build-guide.md に従ってください。" } },
    { "st_deps_fail", { "El instalador de herramientas terminó con código {0} (revisa la consola).",
                        "The tools installer exited with code {0} (check the console).",
                        "ツールのインストーラーがコード {0} で終了しました（コンソールを確認してください）。" } },
    { "st_installing_mod", { "Instalando paquete .recode...", "Installing .recode package...", ".recode パッケージをインストール中..." } },
    { "st_mod_installed", { "Mod instalado: {0}", "Mod installed: {0}", "MODをインストールしました: {0}" } },
    { "st_mod_install_err", { "Error al instalar el paquete .recode.", "Failed to install the .recode package.", ".recode パッケージのインストールに失敗しました。" } },
    { "st_compile_need_rom", { "Error: selecciona una ROM .3ds/.cxi para compilar (AOT).",
                               "Error: select a .3ds/.cxi ROM to compile (AOT).",
                               "エラー: コンパイル（AOT）する .3ds/.cxi ROM を選んでください。" } },
    { "st_no_compiler", { "Esta edición exportada no incluye el compilador (usa el repositorio de desarrollo).",
                          "This exported edition does not include the compiler (use the development repository).",
                          "この書き出し版にはコンパイラが含まれていません（開発用リポジトリを使ってください）。" } },
    { "st_compiling", { "Compilando código nativo AOT en la consola (seguro para 4 GB de RAM)...",
                        "Compiling native AOT code in the console (4 GB RAM safe)...",
                        "コンソールでネイティブAOTコードをコンパイル中（4GB RAM対応）..." } },
    { "st_compile_ok", { "¡Compilación AOT completada: DLL nativa lista para jugar!",
                         "AOT compilation finished: native DLL ready to play!",
                         "AOTコンパイル完了: ネイティブDLLの準備ができました！" } },
    { "st_compile_fail", { "La compilación AOT terminó con código {0}.", "AOT compilation exited with code {0}.", "AOTコンパイルがコード {0} で終了しました。" } },
    { "st_no_builder", { "Falta tools/build-helpers/recode_builder.py para exportar builds.",
                         "tools/build-helpers/recode_builder.py is missing; builds cannot be exported.",
                         "ビルド書き出しに必要な tools/build-helpers/recode_builder.py がありません。" } },
    { "st_portable_need_rom", { "Error: el modo portable requiere una ROM seleccionada.",
                                "Error: portable mode needs a selected ROM.",
                                "エラー: ポータブル形式にはROMの選択が必要です。" } },
    { "st_exporting", { "Exportando build en {0}...", "Exporting build to {0}...", "{0} に書き出し中..." } },
    { "st_export_ok", { "Build exportada en dist/{0}", "Build exported to dist/{0}", "dist/{0} に書き出しました" } },
    { "st_export_fail", { "Error al exportar la build (código {0}).", "Build export failed (code {0}).", "書き出しに失敗しました（コード {0}）。" } },
    { "st_play_need_rom", { "Error: primero selecciona una ROM .3ds/.cxi válida.", "Error: select a valid .3ds/.cxi ROM first.",
                            "エラー: まず有効な .3ds/.cxi ROM を選んでください。" } },
    { "st_no_runtime", { "Error: no se encuentra zakuro.exe en extern/runtime-engine/zakuro/",
                         "Error: zakuro.exe not found in extern/runtime-engine/zakuro/",
                         "エラー: extern/runtime-engine/zakuro/ に zakuro.exe がありません" } },
    { "st_composing", { "Componiendo los mods .recode activos (solo tarda la primera vez)...",
                        "Composing active .recode mods (slow only the first time)...",
                        "有効な .recode MODを構成中（初回のみ時間がかかります）..." } },
    { "st_mods_fail", { "Error al aplicar los mods .recode ({0}).", "Failed to apply .recode mods ({0}).", ".recode MODの適用に失敗しました（{0}）。" } },
    { "st_launching", { "Iniciando Project Re:Code...", "Starting Project Re:Code...", "Project Re:Code を起動中..." } },
    { "st_session_ok", { "Sesión finalizada correctamente. Listo para volver a jugar.",
                         "Session ended normally. Ready to play again.",
                         "セッションが正常に終了しました。もう一度プレイできます。" } },
    { "st_session_fail", { "El juego se cerró con código {0}.", "The game exited with code {0}.", "ゲームがコード {0} で終了しました。" } },
    // file dialogs
    { "dlg_rom_title", { "Seleccionar ROM de 3DS (JP original o EN Operation Decoded)",
                         "Select 3DS ROM (JP original or EN Operation Decoded)",
                         "3DS ROMを選択（JP版 または EN Operation Decoded）" } },
    { "dlg_mod_title", { "Instalar paquete de mod Project Re:Code (.recode)", "Install Project Re:Code mod package (.recode)",
                         "Project Re:Code MODパッケージ (.recode) をインストール" } },
    { "flt_rom", { "ROMs de Nintendo 3DS (*.3ds;*.cxi;*.cci)", "Nintendo 3DS ROMs (*.3ds;*.cxi;*.cci)", "ニンテンドー3DS ROM (*.3ds;*.cxi;*.cci)" } },
    { "flt_mod", { "Mod de Project Re:Code (*.recode;*.zip)", "Project Re:Code mod (*.recode;*.zip)", "Project Re:Code MOD (*.recode;*.zip)" } },
    { "flt_all", { "Todos los archivos (*.*)", "All files (*.*)", "すべてのファイル (*.*)" } },
    // tools panel
    { "tools_title", { "HERRAMIENTAS", "TOOLS", "ツール" } },
    { "btn_close", { "Cerrar", "Close", "閉じる" } },
    { "discord_badge", { "Juego + zona actual", "Game + current zone", "ゲーム + 現在のエリア" } },
    { "chk_discord", { "Mostrar en Discord que estás jugando y en qué zona estás",
                       "Show on Discord that you're playing and which zone you're in",
                       "プレイ中のゲームと現在のエリアをDiscordに表示" } },
    { "discord_lang", { "Idioma mostrado: {0}.  Necesita la app de Discord abierta en el PC.",
                        "Shown language: {0}.  Requires the Discord desktop app to be running.",
                        "表示言語: {0}。PCでDiscordアプリを起動しておく必要があります。" } },
    { "pres_jp", { "japonés (ROM JP original)", "Japanese (original JP ROM)", "日本語（JP版ROM）" } },
    { "pres_es", { "español (traducción Project Re:Code activa)", "Spanish (Project Re:Code translation active)", "スペイン語（Project Re:Code 翻訳が有効）" } },
    { "pres_en", { "inglés (Operation Decoded)", "English (Operation Decoded)", "英語（Operation Decoded）" } },
    { "roms_title", { "ROMS NECESARIAS (DUMPS DE REFERENCIA)", "REQUIRED ROMS (REFERENCE DUMPS)", "必要なROM（基準ダンプ）" } },
    { "rom_label_jp", { "JP original (sin parchear)", "JP original (unpatched)", "JP版オリジナル（未パッチ）" } },
    { "rom_label_en", { "EN Operation Decoded v1.0 (parche inglés aplicado a la JP anterior)",
                        "EN Operation Decoded v1.0 (English patch applied to the JP dump above)",
                        "EN Operation Decoded v1.0（上のJP版に英語パッチを適用）" } },
    { "lbl_size", { "Tamaño", "Size", "サイズ" } },
    { "btn_verify", { "Verificar ROM seleccionada", "Verify selected ROM", "選択中のROMを検証" } },
    { "btn_verifying", { "Verificando... {0}%", "Verifying... {0}%", "検証中... {0}%" } },
    { "btn_copy", { "Copiar hashes", "Copy hashes", "ハッシュをコピー" } },
    { "verify_hint", { "Calcula los hashes de la ROM activa y los compara con estos dumps (tarda unos segundos).",
                       "Computes the active ROM's hashes and compares them with these dumps (takes a few seconds).",
                       "使用中のROMのハッシュを計算し、これらのダンプと比較します（数秒かかります）。" } },
    { "v_need_rom", { "Primero selecciona una ROM en la tarjeta ROM / VERSIÓN DEL JUEGO.",
                      "Select a ROM in the ROM / GAME VERSION card first.",
                      "先に「ROM / ゲームバージョン」でROMを選んでください。" } },
    { "v_ok", { "Verificada: coincide exactamente con {0}.", "Verified: exact match with {0}.", "検証済み: {0} と完全に一致します。" } },
    { "v_nomatch", { "No coincide con ningún dump de referencia.  SHA-256 {0}...  CRC32 {1}.  Puede funcionar, pero no está verificada.",
                     "Does not match any reference dump.  SHA-256 {0}...  CRC32 {1}.  It may work, but it is not verified.",
                     "どの基準ダンプとも一致しません。 SHA-256 {0}...  CRC32 {1}。動作する可能性はありますが未検証です。" } },
    { "v_error", { "Error: {0}", "Error: {0}", "エラー: {0}" } },
    { "e_open", { "no se pudo abrir la ROM.", "could not open the ROM.", "ROMを開けませんでした。" } },
    { "e_cng", { "CNG (bcrypt) no disponible.", "CNG (bcrypt) not available.", "CNG (bcrypt) を利用できません。" } },
    { "e_cancel", { "cancelado.", "cancelled.", "キャンセルしました。" } },
    { "v_copied", { "Hashes de referencia copiados al portapapeles.", "Reference hashes copied to the clipboard.", "基準ハッシュをクリップボードにコピーしました。" } },
    { "v_no_script", { "Falta tools/build-helpers/setup_build_env.ps1", "tools/build-helpers/setup_build_env.ps1 is missing",
                       "tools/build-helpers/setup_build_env.ps1 がありません" } },
    { "tc_title", { "COMPILAR EL PORT DESDE EL CÓDIGO", "BUILD THE PORT FROM SOURCE", "ソースからポートをビルド" } },
    { "tc_text", { "Descarga e instala automáticamente: Git, Python 3.12 (+ Pillow, NumPy), CMake, Ninja, MinGW-w64 UCRT (GCC) y Rustup (stable + x86_64-pc-windows-gnu). Abre una consola y pide permiso de administrador solo si Windows lo necesita.",
                   "Automatically downloads and installs: Git, Python 3.12 (+ Pillow, NumPy), CMake, Ninja, MinGW-w64 UCRT (GCC) and Rustup (stable + x86_64-pc-windows-gnu). Opens a console and only asks for administrator rights if Windows needs them.",
                   "Git、Python 3.12（+ Pillow、NumPy）、CMake、Ninja、MinGW-w64 UCRT（GCC）、Rustup（stable + x86_64-pc-windows-gnu）を自動でダウンロード・インストールします。コンソールが開き、Windowsが必要とする場合のみ管理者権限を求めます。" } },
    { "btn_install_deps", { "Descargar e instalar herramientas", "Download and install tools", "ツールをダウンロードしてインストール" } },
    { "btn_guide", { "Abrir guía de compilación", "Open build guide", "ビルドガイドを開く" } },
    { "clip_title", { "Project Re:Code - ROMs de referencia (Digimon World Re:Digitize Decode, CTR-P-ADJJ)",
                      "Project Re:Code - reference ROMs (Digimon World Re:Digitize Decode, CTR-P-ADJJ)",
                      "Project Re:Code - 基準ROM（Digimon World Re:Digitize Decode, CTR-P-ADJJ）" } },
    { "clip_file", { "Archivo", "File", "ファイル" } },
};

const char* tr(const char* key) {
    for (const auto& e : kTr) {
        if (std::strcmp(e.key, key) == 0) return e.text[static_cast<int>(g_ui_lang)];
    }
    return key; // missing key shows itself, easy to spot
}

// tr() with {0}, {1}... placeholders
std::string trf(const char* key, std::initializer_list<std::string> args) {
    std::string s = tr(key);
    int i = 0;
    for (const auto& a : args) {
        const std::string tag = "{" + std::to_string(i++) + "}";
        for (size_t pos = s.find(tag); pos != std::string::npos; pos = s.find(tag, pos + a.size())) {
            s.replace(pos, tag.size(), a);
        }
    }
    return s;
}

UiLang detect_ui_language(const std::string& override_code) {
    if (override_code == "es") return UiLang::ES;
    if (override_code == "en") return UiLang::EN;
    if (override_code == "ja" || override_code == "jp") return UiLang::JA;
    const LANGID id = GetUserDefaultUILanguage();
    switch (PRIMARYLANGID(id)) {
    case LANG_SPANISH: return UiLang::ES;
    case LANG_JAPANESE: return UiLang::JA;
    default: return UiLang::EN;
    }
}

// Segoe UI has no Japanese glyphs; GDI+ does not fall back, so Japanese needs a CJK UI font.
const wchar_t* ui_font_family() {
    if (g_ui_lang == UiLang::JA) {
        static const wchar_t* ja_font = nullptr;
        if (!ja_font) {
            ja_font = L"Segoe UI";
            for (const wchar_t* name : { L"Yu Gothic UI", L"Meiryo UI", L"MS UI Gothic" }) {
                Gdiplus::FontFamily ff(name);
                if (ff.IsAvailable()) { ja_font = name; break; }
            }
        }
        return ja_font;
    }
    return L"Segoe UI";
}

std::string variant_label_for(const std::string& variant) {
    if (variant == "jp") return tr("variant_jp");
    if (variant == "en") return tr("variant_en");
    return tr("variant_unknown");
}

std::wstring dialog_filter(const char* key, const wchar_t* patterns) {
    std::wstring f = utf8_to_wide(tr(key));
    f.push_back(L'\0');
    f += patterns;
    f.push_back(L'\0');
    f += utf8_to_wide(tr("flt_all"));
    f.push_back(L'\0');
    f += L"*.*";
    f.push_back(L'\0');
    f.push_back(L'\0');
    return f;
}
