package com.projectrecode.app;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.text.TextUtils;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Project Re:Code — Native Android Digivice Cyber-UI Launcher.
 * Supports JP Original + EN Operation Decoded ROMs, exclusive .recode mods (e.g. Spanish translation),
 * Vulkan 1x-4x graphics presets, and 1-Screen Custom HUD.
 */
public final class LauncherActivity extends Activity {
    private static final int REQ_PICK_ROM = 1001;
    private static final int REQ_PICK_MOD = 1002;
    private static final String PREFS = "project_recode_prefs";

    private SharedPreferences prefs;
    private final ExecutorService bg = Executors.newSingleThreadExecutor();

    private File romsDir;
    private File modsDir;
    private File dataDir;

    private String selectedRomPath = "";
    private final Set<String> enabledMods = new HashSet<>();
    private int resolution = 2;      // 2x default for crisp 60 FPS on mobile Vulkan
    private int aspectMode = 0;      // 0 = 16:9, 1 = 5:3, 2 = 21:9
    private int hudMode = 0;         // 0 = Custom 1-Screen, 1 = Smart, 2 = Top Only, 3 = SideBySide
    private boolean showFps = true;
    private boolean minimap = true;
    private boolean virtualPad = true;

    private LinearLayout romListContainer;
    private LinearLayout modListContainer;
    private TextView statusView;
    private Button playButton;
    private final List<Button> resButtons = new ArrayList<>();
    private final List<Button> aspectButtons = new ArrayList<>();
    private final List<Button> hudButtons = new ArrayList<>();

    private float dp;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        dp = getResources().getDisplayMetrics().density;
        prefs = getSharedPreferences(PREFS, MODE_PRIVATE);

        romsDir = new File(getFilesDir(), "roms");
        modsDir = new File(getFilesDir(), "mods");
        dataDir = new File(getFilesDir(), "data");
        romsDir.mkdirs();
        modsDir.mkdirs();
        dataDir.mkdirs();

        loadPrefs();
        setContentView(buildUi());
        refreshRomsAndMods();
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        bg.shutdownNow();
    }

    private int px(float v) {
        return Math.round(v * dp);
    }

    private void loadPrefs() {
        selectedRomPath = prefs.getString("selected_rom", "");
        resolution = prefs.getInt("resolution", 2);
        aspectMode = prefs.getInt("aspect_mode", 0);
        hudMode = prefs.getInt("hud_mode", 0);
        showFps = prefs.getBoolean("show_fps", true);
        minimap = prefs.getBoolean("minimap", true);
        virtualPad = prefs.getBoolean("virtual_pad", true);
        enabledMods.clear();
        String csv = prefs.getString("enabled_mods", "");
        if (!csv.isEmpty()) {
            for (String s : csv.split(",")) {
                if (!s.trim().isEmpty()) enabledMods.add(s.trim());
            }
        }
    }

    private void savePrefs() {
        StringBuilder sb = new StringBuilder();
        for (String id : enabledMods) {
            if (sb.length() > 0) sb.append(',');
            sb.append(id);
        }
        prefs.edit()
                .putString("selected_rom", selectedRomPath)
                .putInt("resolution", resolution)
                .putInt("aspect_mode", aspectMode)
                .putInt("hud_mode", hudMode)
                .putBoolean("show_fps", showFps)
                .putBoolean("minimap", minimap)
                .putBoolean("virtual_pad", virtualPad)
                .putString("enabled_mods", sb.toString())
                .apply();
    }

    private View buildUi() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackground(new DigiviceBgDrawable());
        root.setPadding(px(12), px(10), px(12), px(10));

        // ================= HEADER BAR =================
        LinearLayout header = new LinearLayout(this);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setPadding(px(12), px(8), px(12), px(8));
        header.setBackground(DigiviceBgDrawable.card(
                Color.argb(242, 14, 48, 98),
                Color.argb(246, 8, 24, 56),
                Color.argb(235, 86, 224, 255), px(9)));

        ImageView iconView = new ImageView(this);
        Bitmap agumon = loadAssetBitmap("icons/agumon-icon.png");
        if (agumon != null) {
            iconView.setImageBitmap(agumon);
        } else {
            iconView.setImageResource(R.mipmap.ic_launcher);
        }
        iconView.setScaleType(ImageView.ScaleType.FIT_CENTER);
        iconView.setPadding(px(4), px(4), px(4), px(4));
        iconView.setBackground(DigiviceBgDrawable.card(
                Color.rgb(12, 34, 72), Color.rgb(6, 18, 40), Color.rgb(96, 232, 255), px(6)));
        header.addView(iconView, new LinearLayout.LayoutParams(px(44), px(44)));

        LinearLayout titleCol = new LinearLayout(this);
        titleCol.setOrientation(LinearLayout.VERTICAL);
        titleCol.setPadding(px(12), 0, 0, 0);
        TextView title = makeText("PROJECT RE:CODE", 18, Color.rgb(236, 250, 255), true);
        TextView sub = makeText(UiI18n.tr(this,
                "Digimon World Re:Digitize Decode  -  Android ARM64 Nativo AOT",
                "Digimon World Re:Digitize Decode  -  Android ARM64 Native AOT",
                "Digimon World Re:Digitize Decode  -  Android ARM64 ネイティブAOT"),
                11, Color.rgb(125, 218, 255), false);
        titleCol.addView(title);
        titleCol.addView(sub);
        header.addView(titleCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        // Quick ES | EN | 日本語 language switcher
        int curLang = UiI18n.lang(this);
        String[][] langBtns = {{"es", "ES"}, {"en", "EN"}, {"ja", "日本語"}};
        for (int i = 0; i < langBtns.length; i++) {
            final String code = langBtns[i][0];
            Button lb = makeDigiviceButton(langBtns[i][1], curLang == i, false);
            lb.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10);
            lb.setPadding(px(6), 0, px(6), 0);
            lb.setOnClickListener(v -> {
                UiI18n.setLang(this, code);
                setContentView(buildUi());
                refreshRomsAndMods();
            });
            LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, px(28));
            llp.rightMargin = px(4);
            header.addView(lb, llp);
        }

        boolean hasAot = new File(getApplicationInfo().nativeLibraryDir, "lib00040000000afc00.so").isFile();
        TextView hwBadge = makeText(
                (hasAot ? "AOT ARM64: OK  |  " : "AOT: Interp  |  ") + "Vulkan",
                10, Color.rgb(125, 248, 205), true);
        hwBadge.setPadding(px(8), px(6), px(8), px(6));
        hwBadge.setBackground(DigiviceBgDrawable.card(
                Color.argb(215, 9, 26, 56), Color.argb(220, 6, 16, 38), Color.argb(175, 68, 195, 245), px(5)));
        header.addView(hwBadge);

        root.addView(header, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        // ================= TWO-COLUMN BODY =================
        ScrollView scroll = new ScrollView(this);
        LinearLayout cols = new LinearLayout(this);
        cols.setOrientation(LinearLayout.HORIZONTAL);
        cols.setPadding(0, px(8), 0, px(8));

        LinearLayout leftCol = new LinearLayout(this);
        leftCol.setOrientation(LinearLayout.VERTICAL);
        leftCol.addView(buildRomCard());
        View spL = new View(this);
        leftCol.addView(spL, new LinearLayout.LayoutParams(1, px(8)));
        leftCol.addView(buildModsCard());

        LinearLayout rightCol = new LinearLayout(this);
        rightCol.setOrientation(LinearLayout.VERTICAL);
        rightCol.setPadding(px(10), 0, 0, 0);
        rightCol.addView(buildGraphicsCard());

        cols.addView(leftCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        cols.addView(rightCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        scroll.addView(cols);

        root.addView(scroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // ================= BOTTOM ACTION DOCK =================
        LinearLayout dock = new LinearLayout(this);
        dock.setOrientation(LinearLayout.HORIZONTAL);
        dock.setGravity(Gravity.CENTER_VERTICAL);
        dock.setPadding(px(12), px(8), px(12), px(8));
        dock.setBackground(DigiviceBgDrawable.card(
                Color.argb(242, 12, 38, 78),
                Color.argb(248, 7, 22, 48),
                Color.argb(220, 74, 212, 255), px(8)));

        statusView = makeText(UiI18n.tr(this,
                "Listo para iniciar Project Re:Code.",
                "Ready to launch Project Re:Code.",
                "Project Re:Code 起動準備完了。"), 12, Color.rgb(175, 234, 255), false);
        statusView.setMaxLines(2);
        statusView.setEllipsize(TextUtils.TruncateAt.END);
        dock.addView(statusView, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        Button saveEdButton = makeDigiviceButton(UiI18n.tr(this, "◈ Save", "◈ Save", "◈ セーブ"), false, false);
        saveEdButton.setOnClickListener(v -> SaveEditorDialog.show(this, dataDir.getAbsolutePath()));
        LinearLayout.LayoutParams seLp = new LinearLayout.LayoutParams(px(86), px(42));
        seLp.leftMargin = px(6);
        dock.addView(saveEdButton, seLp);

        Button achButton = makeDigiviceButton(UiI18n.tr(this, "★ Logros", "★ Trophies", "★ 実績"), false, false);
        achButton.setOnClickListener(v -> AchievementsDialog.show(this, dataDir.getAbsolutePath(), null));
        LinearLayout.LayoutParams achLp = new LinearLayout.LayoutParams(px(94), px(42));
        achLp.leftMargin = px(6);
        dock.addView(achButton, achLp);

        Button logButton = makeDigiviceButton(UiI18n.tr(this, "Ver Log", "Logs", "ログ"), false, false);
        logButton.setOnClickListener(v -> showLogDialog());
        LinearLayout.LayoutParams logLp = new LinearLayout.LayoutParams(px(76), px(42));
        logLp.leftMargin = px(8);
        dock.addView(logButton, logLp);

        playButton = makeDigiviceButton(UiI18n.tr(this, "  JUGAR  ", "  PLAY  ", "  プレイ  "), true, true);
        playButton.setOnClickListener(v -> launchSelectedGame());
        LinearLayout.LayoutParams playLp = new LinearLayout.LayoutParams(px(155), px(42));
        playLp.leftMargin = px(8);
        dock.addView(playButton, playLp);

        root.addView(dock, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        return root;
    }

    private LinearLayout buildCardShell(String title, String badge) {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(px(10), px(8), px(10), px(10));
        card.setBackground(DigiviceBgDrawable.card(
                Color.argb(228, 10, 28, 62),
                Color.argb(238, 6, 18, 42),
                Color.argb(200, 56, 188, 245), px(8)));

        LinearLayout hdr = new LinearLayout(this);
        hdr.setOrientation(LinearLayout.HORIZONTAL);
        hdr.setGravity(Gravity.CENTER_VERTICAL);
        hdr.setPadding(px(8), px(4), px(8), px(4));
        hdr.setBackground(DigiviceBgDrawable.card(
                Color.argb(240, 20, 68, 132),
                Color.argb(240, 12, 42, 88),
                Color.argb(150, 95, 220, 255), px(4)));
        hdr.addView(makeText(title, 12, Color.rgb(235, 248, 255), true),
                new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        hdr.addView(makeText(badge, 10, Color.rgb(120, 230, 255), false));
        card.addView(hdr, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        return card;
    }

    private View buildRomCard() {
        LinearLayout card = buildCardShell(
                UiI18n.tr(this, "ROM / VERSION DEL JUEGO", "ROM / GAME VERSION", "ROM / ゲームバージョン"),
                "JP + EN");
        romListContainer = new LinearLayout(this);
        romListContainer.setOrientation(LinearLayout.VERTICAL);
        romListContainer.setPadding(0, px(6), 0, px(6));
        card.addView(romListContainer);

        Button addRom = makeDigiviceButton(UiI18n.tr(this,
                "+ Importar ROM (.3ds / .cxi)",
                "+ Import ROM (.3ds / .cxi)",
                "+ ROMを読み込む (.3ds / .cxi)"), false, false);
        addRom.setOnClickListener(v -> {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("*/*");
            startActivityForResult(intent, REQ_PICK_ROM);
        });
        card.addView(addRom, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, px(34)));
        return card;
    }

    private View buildModsCard() {
        LinearLayout card = buildCardShell(
                UiI18n.tr(this, "MODS EXCLUSIVOS (.recode)", "EXCLUSIVE MODS (.recode)", "専用MOD (.recode)"),
                UiI18n.tr(this, "Traduccion / Mods", "Translations / Mods", "翻訳 / MOD"));
        modListContainer = new LinearLayout(this);
        modListContainer.setOrientation(LinearLayout.VERTICAL);
        modListContainer.setPadding(0, px(6), 0, px(6));
        card.addView(modListContainer);

        Button addMod = makeDigiviceButton(UiI18n.tr(this,
                "+ Instalar Mod (.recode / .zip)",
                "+ Install Mod (.recode / .zip)",
                "+ MODをインストール (.recode / .zip)"), false, false);
        addMod.setOnClickListener(v -> {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("*/*");
            startActivityForResult(intent, REQ_PICK_MOD);
        });
        card.addView(addMod, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, px(34)));
        return card;
    }

    private View buildGraphicsCard() {
        LinearLayout card = buildCardShell(
                UiI18n.tr(this, "GRAFICOS VULKAN Y HUD (1 PANTALLA)", "VULKAN GRAPHICS & HUD (1 SCREEN)", "Vulkanグラフィック & HUD (1画面)"),
                UiI18n.tr(this, "Optimizado Movil", "Mobile Optimized", "モバイル最適化"));

        // Resolution 1x..4x
        card.addView(sectionLabel(UiI18n.tr(this, "Resolucion Interna 3D:", "3D Internal Resolution:", "3D内部解像度:")));
        LinearLayout rRow = new LinearLayout(this);
        rRow.setOrientation(LinearLayout.HORIZONTAL);
        String[] rLabels = {"1x (240p)", "2x (480p)", "3x (720p)", "4x (960p)"};
        resButtons.clear();
        for (int i = 0; i < 4; i++) {
            final int scale = i + 1;
            Button b = makeDigiviceButton(rLabels[i], resolution == scale, false);
            b.setOnClickListener(v -> {
                resolution = scale;
                savePrefs();
                updateToggleStyles();
            });
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, px(32), 1f);
            if (i > 0) lp.leftMargin = px(4);
            rRow.addView(b, lp);
            resButtons.add(b);
        }
        card.addView(rRow);

        // Aspect Ratio
        card.addView(sectionLabel(UiI18n.tr(this, "Relacion de Aspecto:", "Aspect Ratio:", "アスペクト比:")));
        LinearLayout aRow = new LinearLayout(this);
        aRow.setOrientation(LinearLayout.HORIZONTAL);
        String[] aLabels = {
            UiI18n.tr(this, "16:9 Full", "16:9 Full", "16:9 フル"),
            UiI18n.tr(this, "5:3 Original", "5:3 Original", "5:3 原寸"),
            UiI18n.tr(this, "21:9 Movil", "21:9 Wide", "21:9 ワイド")
        };
        aspectButtons.clear();
        for (int i = 0; i < 3; i++) {
            final int mode = i;
            Button b = makeDigiviceButton(aLabels[i], aspectMode == mode, false);
            b.setOnClickListener(v -> {
                aspectMode = mode;
                savePrefs();
                updateToggleStyles();
            });
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, px(32), 1f);
            if (i > 0) lp.leftMargin = px(4);
            aRow.addView(b, lp);
            aspectButtons.add(b);
        }
        card.addView(aRow);

        // HUD Mode
        card.addView(sectionLabel(UiI18n.tr(this, "Modo 1 Pantalla / HUD:", "1-Screen / HUD Mode:", "1画面 / HUDモード:")));
        LinearLayout hRow = new LinearLayout(this);
        hRow.setOrientation(LinearLayout.HORIZONTAL);
        String[] hLabels = {
            UiI18n.tr(this, "Custom PC", "PC Custom", "カスタム"),
            UiI18n.tr(this, "Panel Smart", "Smart Panel", "スマート"),
            UiI18n.tr(this, "Solo Top", "Top Only", "上画面のみ"),
            UiI18n.tr(this, "Clasico", "Classic", "2画面")
        };
        hudButtons.clear();
        for (int i = 0; i < 4; i++) {
            final int mode = i;
            Button b = makeDigiviceButton(hLabels[i], hudMode == mode, false);
            b.setOnClickListener(v -> {
                hudMode = mode;
                savePrefs();
                updateToggleStyles();
            });
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, px(32), 1f);
            if (i > 0) lp.leftMargin = px(4);
            hRow.addView(b, lp);
            hudButtons.add(b);
        }
        card.addView(hRow);

        // Checkboxes
        LinearLayout cRow = new LinearLayout(this);
        cRow.setOrientation(LinearLayout.HORIZONTAL);
        cRow.setPadding(0, px(8), 0, 0);

        CheckBox cbFps = makeCheck(UiI18n.tr(this, "Mostrar FPS", "Show FPS", "FPS表示"), showFps, checked -> { showFps = checked; savePrefs(); });
        CheckBox cbMap = makeCheck(UiI18n.tr(this, "Mini-Radar", "Mini-Radar", "ミニレーダー"), minimap, checked -> { minimap = checked; savePrefs(); });
        CheckBox cbPad = makeCheck(UiI18n.tr(this, "Controles Tactiles", "Touch Controls", "タッチ操作"), virtualPad, checked -> { virtualPad = checked; savePrefs(); });
        cRow.addView(cbFps, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        cRow.addView(cbMap, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        cRow.addView(cbPad, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1.2f));
        card.addView(cRow);

        TextView tip = makeText(UiI18n.tr(this,
                "Tip: Soporta mando Bluetooth/USB (Xbox/PS/Backbone/Gamesir) con auto-ocultado tactil y L2+X para Mapa <-> Digitter.",
                "Tip: Supports Bluetooth/USB gamepads (Xbox/PS/Backbone/Gamesir) with auto-hide touch controls & L2+X for Map <-> Digitter.",
                "ヒント: Bluetooth/USBコントローラー対応（タッチ操作自動非表示、L2+Xでマップ/Digitter切替）。"),
                10, Color.rgb(148, 212, 245), false);
        tip.setPadding(0, px(8), 0, 0);
        card.addView(tip);
        return card;
    }

    private void updateToggleStyles() {
        for (int i = 0; i < resButtons.size(); i++) styleButton(resButtons.get(i), resolution == (i + 1), false);
        for (int i = 0; i < aspectButtons.size(); i++) styleButton(aspectButtons.get(i), aspectMode == i, false);
        for (int i = 0; i < hudButtons.size(); i++) styleButton(hudButtons.get(i), hudMode == i, false);
        updateReadyStatus();
    }

    private void refreshRomsAndMods() {
        romListContainer.removeAllViews();
        File[] romFiles = romsDir.listFiles((dir, name) -> {
            String low = name.toLowerCase();
            return low.endsWith(".3ds") || low.endsWith(".cxi") || low.endsWith(".cci");
        });
        if (romFiles == null || romFiles.length == 0) {
            romListContainer.addView(makeText(UiI18n.tr(this,
                    "No hay ROMs importadas aun.\nPulsa '+ Importar ROM' para elegir tu copia JP o EN.",
                    "No ROMs imported yet.\nTap '+ Import ROM' to choose your JP or EN copy.",
                    "ROMがまだありません。\n「+ ROMを読み込む」からJP版またはEN版を選択してください。"),
                    11, Color.rgb(255, 196, 130), false));
        } else {
            Arrays.sort(romFiles);
            boolean selValid = false;
            for (File f : romFiles) {
                if (f.getAbsolutePath().equals(selectedRomPath)) selValid = true;
            }
            if (!selValid) selectedRomPath = romFiles[0].getAbsolutePath();

            for (File f : romFiles) {
                String variant = NativeBridge.nativeDetectRomVariant(f.getAbsolutePath());
                boolean isSel = f.getAbsolutePath().equals(selectedRomPath);
                String tag = "jp".equals(variant) ? "[JP] " : ("en".equals(variant) ? "[EN] " : "[3DS] ");
                Button row = makeDigiviceButton(tag + f.getName(), isSel, false);
                row.setGravity(Gravity.CENTER_VERTICAL | Gravity.START);
                row.setPadding(px(10), 0, px(10), 0);
                row.setOnClickListener(v -> {
                    selectedRomPath = f.getAbsolutePath();
                    savePrefs();
                    refreshRomsAndMods();
                });
                LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, px(34));
                lp.bottomMargin = px(4);
                romListContainer.addView(row, lp);
            }
        }

        modListContainer.removeAllViews();
        File[] modDirs = modsDir.listFiles(File::isDirectory);
        if (modDirs == null || modDirs.length == 0) {
            modListContainer.addView(makeText(UiI18n.tr(this,
                    "Sin mods instalados.\nPulsa '+ Instalar Mod (.recode)' para cargar packs o traducciones.",
                    "No mods installed.\nTap '+ Install Mod (.recode)' to add translation or mod packs.",
                    "MODはありません。\n「+ MODをインストール (.recode)」から翻訳MOD等を追加できます。"),
                    11, Color.rgb(168, 212, 240), false));
        } else {
            Arrays.sort(modDirs);
            for (File d : modDirs) {
                String id = d.getName();
                String displayName = id;
                String ver = "1.0";
                File mf = new File(d, "mod.json");
                if (mf.isFile()) {
                    try {
                        String raw = new String(Files.readAllBytes(mf.toPath()), StandardCharsets.UTF_8);
                        JSONObject j = new JSONObject(raw);
                        id = j.optString("id", id);
                        displayName = j.optString("name", displayName);
                        ver = j.optString("version", ver);
                    } catch (Exception ignored) {}
                }
                final String modId = id;
                boolean on = enabledMods.contains(modId) || enabledMods.contains(d.getName());
                Button row = makeDigiviceButton((on ? "[ON]  " : "[OFF] ") + displayName + " (v" + ver + ")", on, false);
                row.setGravity(Gravity.CENTER_VERTICAL | Gravity.START);
                row.setPadding(px(10), 0, px(10), 0);
                row.setOnClickListener(v -> {
                    if (enabledMods.contains(modId)) enabledMods.remove(modId);
                    else enabledMods.add(modId);
                    savePrefs();
                    refreshRomsAndMods();
                });
                LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, px(34));
                lp.bottomMargin = px(4);
                modListContainer.addView(row, lp);
            }
        }
        updateReadyStatus();
    }

    private void updateReadyStatus() {
        if (selectedRomPath.isEmpty() || !new File(selectedRomPath).isFile()) {
            statusView.setText(UiI18n.tr(this,
                    "Importa una ROM .3ds/.cxi (JP Original o EN) para comenzar.",
                    "Import a .3ds/.cxi ROM (JP Original or EN) to begin.",
                    "開始するには .3ds / .cxi ROM（JP版 または EN版）を読み込んでください。"));
        } else {
            String romName = new File(selectedRomPath).getName();
            String ready = UiI18n.tr(this, "Listo", "Ready", "準備完了");
            statusView.setText(ready + " | " + romName + " | " + enabledMods.size() + " mod(s) | " + resolution + "x Vulkan");
        }
    }

    private void showLogDialog() {
        File aot = new File(getApplicationInfo().nativeLibraryDir, "lib00040000000afc00.so");
        StringBuilder sb = new StringBuilder();
        sb.append("=== DEVICE ===\n");
        sb.append("Model: ").append(Build.MANUFACTURER).append(" ").append(Build.MODEL)
                .append(" (Android ").append(Build.VERSION.RELEASE).append(", API ").append(Build.VERSION.SDK_INT).append(")\n");
        sb.append("Hardware: ").append(Build.HARDWARE).append(" | Board: ").append(Build.BOARD)
                .append(" | ABI: ").append(Arrays.toString(Build.SUPPORTED_ABIS)).append("\n");
        sb.append("AOT .so: ").append(aot.isFile() ? ("OK (" + (aot.length() / (1024 * 1024)) + " MB)") : "MISSING").append("\n");
        sb.append("Prefs: res=").append(resolution).append("x | aspect=").append(aspectMode)
                .append(" | hud=").append(hudMode).append(" | mods=").append(enabledMods.size()).append("\n\n");

        File logFile = new File(dataDir, "project_recode.log");
        if (logFile.isFile()) {
            try {
                byte[] bytes = Files.readAllBytes(logFile.toPath());
                String content = new String(bytes, StandardCharsets.UTF_8);
                if (content.length() > 16000) {
                    String head = content.substring(0, 3500);
                    String tail = content.substring(content.length() - 12000);
                    content = head + "\n... (intermedio recortado) ...\n" + tail;
                }
                sb.append(content);
            } catch (Exception e) {
                sb.append("Error leyendo log: ").append(e.getMessage());
            }
        } else {
            sb.append("(Aun no hay log de ejecucion. Pulsa JUGAR unos segundos y vuelve aqui para verlo.)\n");
        }

        final String fullLog = sb.toString();
        ScrollView sv = new ScrollView(this);
        sv.setBackgroundColor(Color.rgb(6, 14, 30));
        sv.setPadding(px(10), px(8), px(10), px(8));
        TextView tv = new TextView(this);
        tv.setText(fullLog);
        tv.setTextColor(Color.rgb(190, 238, 255));
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10.5f);
        tv.setTypeface(Typeface.MONOSPACE);
        tv.setTextIsSelectable(true);
        sv.addView(tv);

        new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                .setTitle("Diagnostico Project Re:Code")
                .setView(sv)
                .setPositiveButton("Copiar Log", (d, w) -> {
                    ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
                    if (cm != null) {
                        cm.setPrimaryClip(ClipData.newPlainText("ProjectReCode Log", fullLog));
                        Toast.makeText(this, "Log copiado al portapapeles", Toast.LENGTH_SHORT).show();
                    }
                })
                .setNegativeButton("Cerrar", null)
                .show();
    }

    @Override
    protected void onActivityResult(int reqCode, int resCode, Intent data) {
        super.onActivityResult(reqCode, resCode, data);
        if (resCode != RESULT_OK || data == null || data.getData() == null) return;
        Uri uri = data.getData();
        String name = queryDisplayName(uri, reqCode == REQ_PICK_ROM ? "game.3ds" : "mod.recode");

        if (reqCode == REQ_PICK_ROM) {
            playButton.setEnabled(false);
            statusView.setText("Importando ROM " + name + " (streaming 1 MB)...");
            bg.execute(() -> {
                File dst = new File(romsDir, name);
                boolean ok = copyUriStreaming(uri, dst);
                runOnUiThread(() -> {
                    playButton.setEnabled(true);
                    if (ok) {
                        selectedRomPath = dst.getAbsolutePath();
                        savePrefs();
                        refreshRomsAndMods();
                        statusView.setText("ROM importada: " + name);
                    } else {
                        statusView.setText("Error al copiar ROM.");
                    }
                });
            });
        } else if (reqCode == REQ_PICK_MOD) {
            playButton.setEnabled(false);
            statusView.setText("Instalando paquete .recode " + name + "...");
            bg.execute(() -> {
                File tmp = new File(getCacheDir(), name);
                boolean ok = copyUriStreaming(uri, tmp);
                String result = ok
                        ? NativeBridge.nativeInstallRecodeMod(tmp.getAbsolutePath(), modsDir.getAbsolutePath())
                        : "ERR:No se pudo leer el archivo";
                tmp.delete();
                runOnUiThread(() -> {
                    playButton.setEnabled(true);
                    if (result != null && result.startsWith("OK:")) {
                        String installedId = result.substring(3);
                        enabledMods.add(installedId);
                        savePrefs();
                        refreshRomsAndMods();
                        statusView.setText("Mod instalado y activado: " + installedId);
                    } else {
                        statusView.setText("Error instalando mod: " + result);
                    }
                });
            });
        }
    }

    private void launchSelectedGame() {
        if (selectedRomPath.isEmpty() || !new File(selectedRomPath).isFile()) {
            Toast.makeText(this, "Primero importa una ROM .3ds o .cxi", Toast.LENGTH_SHORT).show();
            return;
        }
        savePrefs();
        playButton.setEnabled(false);
        StringBuilder csv = new StringBuilder();
        for (String id : enabledMods) {
            if (csv.length() > 0) csv.append(',');
            csv.append(id);
        }
        final String enabledCsv = csv.toString();
        statusView.setText(enabledMods.isEmpty() ? "Iniciando Vulkan ARM64..." : "Aplicando mods .recode (solo tarda la primera vez)...");

        bg.execute(() -> {
            String stageRes = NativeBridge.nativeStageMods(
                    selectedRomPath, modsDir.getAbsolutePath(), dataDir.getAbsolutePath(), enabledCsv);
            runOnUiThread(() -> {
                playButton.setEnabled(true);
                if (stageRes != null && stageRes.startsWith("ERR:")) {
                    statusView.setText("Error en mods: " + stageRes.substring(4));
                    return;
                }
                String variant = NativeBridge.nativeDetectRomVariant(selectedRomPath);
                File nativeDir = new File(getApplicationInfo().nativeLibraryDir);
                File jpSo = new File(nativeDir, "lib00040000000afc00_jp.so");
                File mainSo = new File(nativeDir, "lib00040000000afc00.so");
                String aotPath = ("jp".equals(variant) && jpSo.isFile())
                        ? jpSo.getAbsolutePath()
                        : (mainSo.isFile() ? mainSo.getAbsolutePath() : "");

                Intent i = new Intent(this, GameActivity.class);
                i.putExtra("rom_path", selectedRomPath);
                i.putExtra("aot_so_path", aotPath);
                i.putExtra("data_dir", dataDir.getAbsolutePath());
                i.putExtra("resolution", resolution);
                i.putExtra("aspect_mode", aspectMode);
                i.putExtra("hud_mode", hudMode);
                i.putExtra("show_fps", showFps);
                i.putExtra("minimap", minimap);
                i.putExtra("virtual_pad", virtualPad);
                startActivity(i);
            });
        });
    }

    private boolean copyUriStreaming(Uri uri, File dst) {
        try (InputStream in = getContentResolver().openInputStream(uri);
             FileOutputStream out = new FileOutputStream(dst)) {
            if (in == null) return false;
            byte[] buf = new byte[1024 * 1024];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    private String queryDisplayName(Uri uri, String fallback) {
        try (Cursor c = getContentResolver().query(uri, null, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                int idx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (idx >= 0) {
                    String n = c.getString(idx);
                    if (n != null && !n.trim().isEmpty()) return n;
                }
            }
        } catch (Exception ignored) {}
        return fallback;
    }

    private Bitmap loadAssetBitmap(String path) {
        try (InputStream in = getAssets().open(path)) {
            return BitmapFactory.decodeStream(in);
        } catch (Exception e) {
            return null;
        }
    }

    private TextView sectionLabel(String txt) {
        TextView tv = makeText(txt, 11, Color.rgb(185, 226, 255), true);
        tv.setPadding(0, px(7), 0, px(3));
        return tv;
    }

    private TextView makeText(String txt, float sp, int color, boolean bold) {
        TextView tv = new TextView(this);
        tv.setText(txt);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
        tv.setTextColor(color);
        if (bold) tv.setTypeface(Typeface.DEFAULT_BOLD);
        return tv;
    }

    private CheckBox makeCheck(String txt, boolean init, java.util.function.Consumer<Boolean> onChange) {
        CheckBox cb = new CheckBox(this);
        cb.setText(txt);
        cb.setChecked(init);
        cb.setTextColor(Color.rgb(215, 236, 255));
        cb.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        cb.setOnCheckedChangeListener((b, c) -> onChange.accept(c));
        return cb;
    }

    private Button makeDigiviceButton(String label, boolean active, boolean primary) {
        Button b = new Button(this);
        b.setText(label);
        b.setAllCaps(false);
        b.setTextSize(TypedValue.COMPLEX_UNIT_SP, primary ? 14 : 11);
        b.setTypeface(Typeface.DEFAULT_BOLD);
        b.setSingleLine(true);
        b.setEllipsize(TextUtils.TruncateAt.END);
        styleButton(b, active, primary);
        return b;
    }

    private void styleButton(Button b, boolean active, boolean primary) {
        if (primary) {
            b.setBackground(DigiviceBgDrawable.card(
                    Color.rgb(24, 188, 174), Color.rgb(12, 116, 140), Color.rgb(168, 255, 245), px(7)));
            b.setTextColor(Color.WHITE);
        } else if (active) {
            b.setBackground(DigiviceBgDrawable.card(
                    Color.rgb(34, 136, 220), Color.rgb(18, 84, 162), Color.rgb(124, 240, 255), px(5)));
            b.setTextColor(Color.WHITE);
        } else {
            b.setBackground(DigiviceBgDrawable.card(
                    Color.rgb(16, 44, 88), Color.rgb(10, 28, 60), Color.argb(185, 58, 146, 208), px(5)));
            b.setTextColor(Color.rgb(192, 224, 246));
        }
    }
}
