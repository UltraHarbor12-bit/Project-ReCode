package com.projectrecode.app;

import android.app.Dialog;
import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

import java.text.NumberFormat;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * Full Digivice-styled Save Editor dialog for Digimon World Re:Digitize Decode (d00.bin..d02.bin).
 * Uses authentic cyber-blue circuit grid, beveled cyan/gold cards, color-coded stage/category chips,
 * live stat bars, heart toggles, and the shared Rust `zakuro_core::save_editor` backend via JNI.
 */
public final class SaveEditorDialog {
    private SaveEditorDialog() {}

    private static final class DigiEntry {
        final int id;
        final String name;
        final String stage;
        DigiEntry(int id, String name, String stage) {
            this.id = id; this.name = name; this.stage = stage;
        }
    }

    private static final class ItemEntry {
        final int id;
        final String name;
        final String category;
        ItemEntry(int id, String name, String category) {
            this.id = id; this.name = name; this.category = category;
        }
    }

    private static int stageColor(String stage) {
        if ("Mega".equals(stage)) return Color.rgb(255, 214, 78);
        if ("Definitivo".equals(stage)) return Color.rgb(204, 152, 255);
        if ("Campeón".equals(stage)) return Color.rgb(96, 224, 255);
        if ("Novato".equals(stage)) return Color.rgb(112, 245, 178);
        return Color.rgb(156, 212, 255);
    }

    private static int catColor(String cat) {
        if ("Curación".equals(cat)) return Color.rgb(112, 245, 168);
        if ("Plugins y Chips".equals(cat)) return Color.rgb(98, 228, 255);
        if ("Comida".equals(cat)) return Color.rgb(255, 198, 96);
        if ("Peces".equals(cat)) return Color.rgb(118, 198, 255);
        if ("Digievolución".equals(cat)) return Color.rgb(212, 156, 255);
        if ("Utilidad".equals(cat)) return Color.rgb(124, 245, 226);
        return Color.rgb(175, 204, 232);
    }

    private static String fmtBits(int n) {
        return NumberFormat.getIntegerInstance(Locale.US).format(n);
    }

    public static void show(Context ctx, String dataDir) {
        final float dp = ctx.getResources().getDisplayMetrics().density;
        final List<DigiEntry> digimonCatalog = new ArrayList<>();
        final List<ItemEntry> itemCatalog = new ArrayList<>();
        final Map<Integer, DigiEntry> digiMap = new HashMap<>();
        final Map<Integer, ItemEntry> itemMap = new HashMap<>();

        try {
            JSONObject cat = new JSONObject(NativeBridge.nativeGetSaveCatalogJson());
            JSONArray dArr = cat.optJSONArray("digimon");
            if (dArr != null) {
                for (int i = 0; i < dArr.length(); i++) {
                    JSONObject o = dArr.getJSONObject(i);
                    DigiEntry e = new DigiEntry(o.getInt("id"), o.getString("name"), o.getString("stage"));
                    digimonCatalog.add(e);
                    digiMap.put(e.id, e);
                }
            }
            JSONArray iArr = cat.optJSONArray("items");
            if (iArr != null) {
                for (int i = 0; i < iArr.length(); i++) {
                    JSONObject o = iArr.getJSONObject(i);
                    ItemEntry e = new ItemEntry(o.getInt("id"), o.getString("name"), o.getString("category"));
                    itemCatalog.add(e);
                    itemMap.put(e.id, e);
                }
            }
        } catch (Throwable ignored) {}

        final int[] curSlot = {0};
        final int[] curTab = {0};
        final JSONObject[] curDoc = {null};

        try {
            JSONArray slots = new JSONArray(NativeBridge.nativeGetSaveSlotsJson(dataDir));
            for (int i = 0; i < slots.length(); i++) {
                if (slots.getJSONObject(i).optBoolean("exists", false)) {
                    curSlot[0] = i;
                    break;
                }
            }
        } catch (Throwable ignored) {}

        Dialog dlg = new Dialog(ctx);
        dlg.requestWindowFeature(Window.FEATURE_NO_TITLE);

        LinearLayout outer = new LinearLayout(ctx);
        outer.setOrientation(LinearLayout.VERTICAL);
        outer.setBackground(new DigiviceBgDrawable());
        outer.setPadding((int) (12 * dp), (int) (10 * dp), (int) (12 * dp), (int) (10 * dp));

        // ================= DIGIVICE HEADER BAR =================
        LinearLayout header = new LinearLayout(ctx);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setBackground(DigiviceBgDrawable.card(
                Color.argb(245, 14, 48, 98), Color.argb(248, 8, 26, 58),
                Color.rgb(86, 226, 255), 10 * dp));
        header.setPadding((int) (12 * dp), (int) (8 * dp), (int) (10 * dp), (int) (8 * dp));

        TextView emblem = new TextView(ctx);
        emblem.setText("✎");
        emblem.setTextSize(18f);
        emblem.setTextColor(Color.rgb(255, 224, 102));
        emblem.setGravity(Gravity.CENTER);
        emblem.setBackground(DigiviceBgDrawable.card(
                Color.rgb(12, 34, 72), Color.rgb(6, 18, 40), Color.rgb(255, 214, 82), 6 * dp));
        header.addView(emblem, new LinearLayout.LayoutParams((int) (34 * dp), (int) (34 * dp)));

        LinearLayout titleCol = new LinearLayout(ctx);
        titleCol.setOrientation(LinearLayout.VERTICAL);
        titleCol.setPadding((int) (10 * dp), 0, (int) (8 * dp), 0);
        TextView title = new TextView(ctx);
        title.setText("DIGIVICE // SAVE EDITOR");
        title.setTextSize(15f);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        title.setTextColor(Color.rgb(235, 250, 255));
        TextView sub = new TextView(ctx);
        sub.setText("Project Re:Code  ·  Digimon, Inventario y Bits");
        sub.setTextSize(10.5f);
        sub.setTextColor(Color.rgb(126, 222, 255));
        titleCol.addView(title);
        titleCol.addView(sub);
        header.addView(titleCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        Button closeBtn = makeBtn(ctx, dp, "✕", false, false);
        closeBtn.setBackground(DigiviceBgDrawable.card(
                Color.rgb(148, 36, 58), Color.rgb(98, 20, 38), Color.rgb(255, 138, 158), 6 * dp));
        closeBtn.setOnClickListener(v -> dlg.dismiss());
        header.addView(closeBtn, new LinearLayout.LayoutParams((int) (36 * dp), (int) (34 * dp)));
        outer.addView(header);

        // ================= SLOT SELECTOR & HERO SUMMARY =================
        LinearLayout slotRow = new LinearLayout(ctx);
        slotRow.setOrientation(LinearLayout.HORIZONTAL);
        slotRow.setPadding(0, (int) (8 * dp), 0, (int) (6 * dp));
        Button[] slotBtns = new Button[3];

        LinearLayout heroCard = new LinearLayout(ctx);
        heroCard.setOrientation(LinearLayout.HORIZONTAL);
        heroCard.setGravity(Gravity.CENTER_VERTICAL);
        heroCard.setBackground(DigiviceBgDrawable.card(
                Color.argb(235, 12, 36, 78), Color.argb(242, 7, 22, 48),
                Color.argb(200, 255, 214, 82), 8 * dp));
        heroCard.setPadding((int) (12 * dp), (int) (8 * dp), (int) (12 * dp), (int) (8 * dp));
        TextView heroLeft = new TextView(ctx);
        heroLeft.setTextSize(13f);
        heroLeft.setTypeface(Typeface.DEFAULT_BOLD);
        heroLeft.setTextColor(Color.WHITE);
        TextView heroRight = new TextView(ctx);
        heroRight.setTextSize(12.5f);
        heroRight.setTypeface(Typeface.DEFAULT_BOLD);
        heroRight.setTextColor(Color.rgb(255, 224, 102));
        heroRight.setGravity(Gravity.END);
        heroCard.addView(heroLeft, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        heroCard.addView(heroRight, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        // ================= CYBER NAVIGATION TABS =================
        LinearLayout tabRow = new LinearLayout(ctx);
        tabRow.setOrientation(LinearLayout.HORIZONTAL);
        tabRow.setPadding(0, (int) (8 * dp), 0, (int) (6 * dp));
        String[] tabNames = {
            UiI18n.tr(ctx, "⚡ Digimon", "⚡ Digimon", "⚡ デジモン"),
            UiI18n.tr(ctx, "◈ Inventario", "◈ Inventory", "◈ 持ち物"),
            UiI18n.tr(ctx, "★ Bits", "★ Bits", "★ Bit")
        };
        Button[] tabBtns = new Button[3];

        // ================= SCROLLABLE BODY =================
        ScrollView bodyScroll = new ScrollView(ctx);
        LinearLayout body = new LinearLayout(ctx);
        body.setOrientation(LinearLayout.VERTICAL);
        bodyScroll.addView(body);

        TextView statusView = new TextView(ctx);
        statusView.setTextSize(11.5f);
        statusView.setTextColor(Color.rgb(156, 228, 255));
        statusView.setPadding((int) (2 * dp), (int) (4 * dp), (int) (2 * dp), (int) (4 * dp));

        final Runnable[] renderAll = {null};

        Runnable loadCurrentSlot = () -> {
            String raw = NativeBridge.nativeLoadSaveSlotJson(dataDir, curSlot[0]);
            if (raw != null && raw.startsWith("OK:")) {
                try {
                    curDoc[0] = new JSONObject(raw.substring(3));
                    statusView.setTextColor(Color.rgb(122, 250, 192));
                    statusView.setText("✔ Ranura " + (curSlot[0] + 1) + " (d0" + curSlot[0] + ".bin) lista para editar.");
                } catch (Throwable e) {
                    curDoc[0] = null;
                    statusView.setTextColor(Color.rgb(255, 130, 130));
                    statusView.setText("Error leyendo partida: " + e.getMessage());
                }
            } else {
                curDoc[0] = null;
                statusView.setTextColor(Color.rgb(255, 206, 118));
                statusView.setText("Sin partida en d0" + curSlot[0] + ".bin (guarda primero en el juego).");
            }
        };

        for (int i = 0; i < 3; i++) {
            final int s = i;
            Button b = makeBtn(ctx, dp, "Slot " + (s + 1) + " (d0" + s + ")", false, false);
            b.setTextSize(11.5f);
            b.setOnClickListener(v -> {
                curSlot[0] = s;
                loadCurrentSlot.run();
                if (renderAll[0] != null) renderAll[0].run();
            });
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, (int) (34 * dp), 1f);
            if (i > 0) lp.leftMargin = (int) (6 * dp);
            slotRow.addView(b, lp);
            slotBtns[i] = b;
        }
        outer.addView(slotRow);
        outer.addView(heroCard);

        for (int i = 0; i < 3; i++) {
            final int t = i;
            Button b = makeBtn(ctx, dp, tabNames[i], false, false);
            b.setOnClickListener(v -> {
                curTab[0] = t;
                if (renderAll[0] != null) renderAll[0].run();
            });
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, (int) (38 * dp), 1f);
            if (i > 0) lp.leftMargin = (int) (6 * dp);
            tabRow.addView(b, lp);
            tabBtns[i] = b;
        }
        outer.addView(tabRow);

        outer.addView(bodyScroll, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        outer.addView(statusView);

        // ================= BOTTOM SAVE ACTION BUTTON =================
        Button saveBtn = makeBtn(ctx, dp, UiI18n.tr(ctx,
                "★  GUARDAR CAMBIOS EN PARTIDA",
                "★  SAVE CHANGES TO SLOT",
                "★  セーブデータに保存"), false, true);
        saveBtn.setTextSize(13.5f);
        saveBtn.setOnClickListener(v -> {
            if (curDoc[0] == null) {
                Toast.makeText(ctx, UiI18n.tr(ctx,
                        "No hay partida cargada en esta ranura.",
                        "No save loaded in this slot.",
                        "このスロットにセーブデータがありません。"), Toast.LENGTH_SHORT).show();
                return;
            }
            String res = NativeBridge.nativeApplySaveSlotJson(dataDir, curSlot[0], curDoc[0].toString());
            if ("OK".equals(res)) {
                statusView.setTextColor(Color.rgb(120, 252, 190));
                statusView.setText(UiI18n.tr(ctx,
                        "★ ¡Guardado en d0" + curSlot[0] + ".bin! (.bak creado). Carga la ranura en el juego.",
                        "★ Saved to d0" + curSlot[0] + ".bin! (.bak created). Load slot in-game.",
                        "★ d0" + curSlot[0] + ".bin に保存しました（.bak作成済）。ゲーム内で読み込んでください。"));
                Toast.makeText(ctx, UiI18n.tr(ctx, "¡Partida guardada!", "Save updated!", "保存しました！"), Toast.LENGTH_SHORT).show();
            } else {
                statusView.setTextColor(Color.rgb(255, 130, 130));
                statusView.setText("Error: " + res);
            }
        });
        outer.addView(saveBtn, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, (int) (44 * dp)));

        renderAll[0] = () -> {
            for (int i = 0; i < 3; i++) {
                slotBtns[i].setBackground(btnBg(dp, curSlot[0] == i, false));
                tabBtns[i].setBackground(btnBg(dp, curTab[0] == i, false));
            }
            body.removeAllViews();
            JSONObject doc = curDoc[0];
            if (doc == null) {
                heroLeft.setText(UiI18n.tr(ctx, "Sin partida en esta ranura", "Empty slot", "データなし"));
                heroRight.setText("");
                LinearLayout emptyCard = makeSectionCard(ctx, dp);
                TextView empty = new TextView(ctx);
                empty.setText(UiI18n.tr(ctx,
                        "Guarda primero tu partida dentro del juego en esta ranura (d00.bin, d01.bin o d02.bin) y vuelve a abrirla aquí.",
                        "Save your game in-game to this slot (d00.bin, d01.bin, or d02.bin) and reopen it here.",
                        "ゲーム内でこのスロット（d00.bin / d01.bin / d02.bin）にセーブしてから再度開いてください。"));
                empty.setTextColor(Color.rgb(195, 224, 248));
                empty.setTextSize(13f);
                emptyCard.addView(empty);
                body.addView(emptyCard);
                return;
            }

            int spId = doc.optInt("species_id", 15);
            DigiEntry curD = digiMap.get(spId);
            String spName = curD != null ? curD.name : ("Digimon #" + spId);
            String spStage = curD != null ? curD.stage : "Otro";
            String spStageLoc = UiI18n.stageLabel(ctx, spStage);
            heroLeft.setText(doc.optString("partner_name") + "  ·  " + spName + " [" + spStageLoc + "]");
            heroRight.setText(fmtBits(doc.optInt("bits", 0)) + " Bit");

            if (curTab[0] == 0) {
                // -------- DIGIMON & EVOLUTION --------
                LinearLayout evoCard = makeSectionCard(ctx, dp);
                evoCard.addView(makeSectionTitle(ctx, UiI18n.tr(ctx,
                        "ESPECIE Y ETAPA EVOLUTIVA",
                        "SPECIES & EVOLUTION STAGE",
                        "デジモン種族・進化段階"), Color.rgb(112, 236, 255)));

                Button pickDigiBtn = makeBtn(ctx, dp, UiI18n.tr(ctx,
                        "⚡ Cambiar Digimon:  ",
                        "⚡ Change Digimon:  ",
                        "⚡ デジモン変更:  ") + spName + " [" + spStageLoc + "]  ▼", true, false);
                pickDigiBtn.setTextColor(stageColor(spStage));
                pickDigiBtn.setOnClickListener(v -> showDigimonPicker(ctx, dp, digimonCatalog, chosen -> {
                    try { doc.put("species_id", chosen.id); } catch (Throwable ignored) {}
                    renderAll[0].run();
                }));
                LinearLayout.LayoutParams pLp = new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, (int) (42 * dp));
                pLp.topMargin = (int) (6 * dp);
                evoCard.addView(pickDigiBtn, pLp);

                // Quick Mega favorites (2 rows x 4)
                int[][] favIds = {{116, 166, 103, 122}, {121, 224, 238, 104}};
                String[][] favNames = {{"★ Omegamon", "★ Omegamon X", "WarGreymon", "MetalGaruru"}, {"Gallantmon", "Alphamon", "Beelzemon X", "Lilithmon"}};
                for (int r = 0; r < favIds.length; r++) {
                    LinearLayout row = new LinearLayout(ctx);
                    row.setOrientation(LinearLayout.HORIZONTAL);
                    row.setPadding(0, (int) (6 * dp), 0, 0);
                    for (int c = 0; c < favIds[r].length; c++) {
                        final int qid = favIds[r][c];
                        Button qb = makeBtn(ctx, dp, favNames[r][c], spId == qid, false);
                        qb.setTextSize(10.5f);
                        qb.setTextColor(spId == qid ? Color.rgb(255, 232, 120) : Color.rgb(225, 242, 255));
                        qb.setOnClickListener(v -> {
                            try { doc.put("species_id", qid); } catch (Throwable ignored) {}
                            renderAll[0].run();
                        });
                        LinearLayout.LayoutParams qlp = new LinearLayout.LayoutParams(0, (int) (32 * dp), 1f);
                        if (c > 0) qlp.leftMargin = (int) (4 * dp);
                        row.addView(qb, qlp);
                    }
                    evoCard.addView(row);
                }
                body.addView(evoCard);

                // Stats & Profile Card
                LinearLayout stCard = makeSectionCard(ctx, dp);
                LinearLayout.LayoutParams stCardLp = new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
                stCardLp.topMargin = (int) (8 * dp);
                stCard.setLayoutParams(stCardLp);
                stCard.addView(makeSectionTitle(ctx, "PERFIL Y ESTADÍSTICAS", Color.rgb(112, 236, 255)));

                addTextField(ctx, dp, stCard, "Nombre compañero", doc.optString("partner_name"), val -> {
                    try { doc.put("partner_name", val); } catch (Throwable ignored) {}
                });

                // Hearts row
                LinearLayout lifeRow = new LinearLayout(ctx);
                lifeRow.setOrientation(LinearLayout.HORIZONTAL);
                lifeRow.setGravity(Gravity.CENTER_VERTICAL);
                lifeRow.setPadding(0, (int) (4 * dp), 0, (int) (6 * dp));
                TextView lLbl = new TextView(ctx);
                lLbl.setText("Vidas:");
                lLbl.setTextColor(Color.rgb(185, 228, 255));
                lLbl.setTextSize(12.5f);
                lifeRow.addView(lLbl, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
                int life = doc.optInt("life", 3);
                for (int h = 1; h <= 3; h++) {
                    final int hv = h;
                    TextView heart = new TextView(ctx);
                    heart.setText("♥");
                    heart.setTextSize(22f);
                    heart.setTextColor(life >= h ? Color.rgb(255, 92, 136) : Color.rgb(74, 96, 126));
                    heart.setPadding((int) (6 * dp), 0, (int) (6 * dp), 0);
                    heart.setOnClickListener(v -> {
                        try { doc.put("life", hv); } catch (Throwable ignored) {}
                        renderAll[0].run();
                    });
                    lifeRow.addView(heart);
                }
                stCard.addView(lifeRow);

                // Preset buttons
                LinearLayout prRow = new LinearLayout(ctx);
                prRow.setOrientation(LinearLayout.HORIZONTAL);
                prRow.setPadding(0, 0, 0, (int) (8 * dp));
                Button maxBtn = makeBtn(ctx, dp, "★ Máximo 999 / 9999 HP", false, false);
                maxBtn.setTextColor(Color.rgb(255, 226, 108));
                maxBtn.setOnClickListener(v -> {
                    try {
                        doc.put("max_hp", 9999); doc.put("cur_hp", 9999);
                        doc.put("max_mp", 9999); doc.put("cur_mp", 9999);
                        doc.put("atk", 999); doc.put("def", 999);
                        doc.put("spd", 999); doc.put("brn", 999);
                        doc.put("life", 3);
                    } catch (Throwable ignored) {}
                    renderAll[0].run();
                });
                Button midBtn = makeBtn(ctx, dp, "⚡ Mega 550 / 5000 HP", false, false);
                midBtn.setOnClickListener(v -> {
                    try {
                        doc.put("max_hp", 5000); doc.put("cur_hp", 5000);
                        doc.put("max_mp", 5000); doc.put("cur_mp", 5000);
                        doc.put("atk", 550); doc.put("def", 550);
                        doc.put("spd", 550); doc.put("brn", 550);
                        doc.put("life", 3);
                    } catch (Throwable ignored) {}
                    renderAll[0].run();
                });
                LinearLayout.LayoutParams p1 = new LinearLayout.LayoutParams(0, (int) (34 * dp), 1f);
                LinearLayout.LayoutParams p2 = new LinearLayout.LayoutParams(0, (int) (34 * dp), 1f);
                p2.leftMargin = (int) (6 * dp);
                prRow.addView(maxBtn, p1);
                prRow.addView(midBtn, p2);
                stCard.addView(prRow);

                addStatBarField(ctx, dp, stCard, "HP Máx", doc.optInt("max_hp", 1000), 9999, Color.rgb(82, 235, 148), v -> {
                    try { doc.put("max_hp", v); doc.put("cur_hp", v); } catch (Throwable ignored) {}
                });
                addStatBarField(ctx, dp, stCard, "MP Máx", doc.optInt("max_mp", 500), 9999, Color.rgb(76, 212, 255), v -> {
                    try { doc.put("max_mp", v); doc.put("cur_mp", v); } catch (Throwable ignored) {}
                });
                addStatBarField(ctx, dp, stCard, "ATK", doc.optInt("atk", 100), 999, Color.rgb(255, 152, 82), v -> {
                    try { doc.put("atk", v); } catch (Throwable ignored) {}
                });
                addStatBarField(ctx, dp, stCard, "DEF", doc.optInt("def", 100), 999, Color.rgb(92, 182, 255), v -> {
                    try { doc.put("def", v); } catch (Throwable ignored) {}
                });
                addStatBarField(ctx, dp, stCard, "VEL", doc.optInt("spd", 100), 999, Color.rgb(108, 245, 206), v -> {
                    try { doc.put("spd", v); } catch (Throwable ignored) {}
                });
                addStatBarField(ctx, dp, stCard, "INT", doc.optInt("brn", 100), 999, Color.rgb(198, 142, 255), v -> {
                    try { doc.put("brn", v); } catch (Throwable ignored) {}
                });
                body.addView(stCard);
            } else if (curTab[0] == 1) {
                // -------- INVENTORY (30 VISUAL CARDS) --------
                LinearLayout invCard = makeSectionCard(ctx, dp);
                invCard.addView(makeSectionTitle(ctx, "MOCHILA DIGIVICE (TOCA UN HUECO PARA EDITAR)", Color.rgb(112, 248, 178)));

                Button packBtn = makeBtn(ctx, dp, "★ Aplicar Pack Útil x99 (Curación + Solomillo + Chips)", false, false);
                packBtn.setTextColor(Color.rgb(255, 226, 108));
                packBtn.setOnClickListener(v -> {
                    try {
                        JSONArray bag = doc.getJSONArray("bag");
                        int[][] pack = {
                                {4, 99}, {7, 99}, {10, 99}, {13, 99}, {23, 20},
                                {33, 20}, {41, 99}, {24, 20}, {25, 20}, {28, 20}
                        };
                        for (int i = 0; i < pack.length && i < bag.length(); i++) {
                            JSONObject sl = new JSONObject();
                            sl.put("item_id", pack[i][0]);
                            sl.put("quantity", pack[i][1]);
                            bag.put(i, sl);
                        }
                    } catch (Throwable ignored) {}
                    renderAll[0].run();
                });
                LinearLayout.LayoutParams pkLp = new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, (int) (36 * dp));
                pkLp.topMargin = (int) (6 * dp);
                pkLp.bottomMargin = (int) (6 * dp);
                invCard.addView(packBtn, pkLp);

                JSONArray bag = doc.optJSONArray("bag");
                int count = bag != null ? Math.min(30, bag.length()) : 0;
                for (int i = 0; i < count; i++) {
                    final int slotIdx = i;
                    JSONObject sl = bag.optJSONObject(i);
                    int iid = sl != null ? sl.optInt("item_id", 0) : 0;
                    int qty = sl != null ? sl.optInt("quantity", 0) : 0;
                    ItemEntry ie = itemMap.get(iid);
                    boolean empty = (iid == 0 || qty == 0);

                    LinearLayout row = new LinearLayout(ctx);
                    row.setOrientation(LinearLayout.HORIZONTAL);
                    row.setGravity(Gravity.CENTER_VERTICAL);
                    row.setPadding((int) (10 * dp), (int) (8 * dp), (int) (10 * dp), (int) (8 * dp));
                    row.setBackground(DigiviceBgDrawable.card(
                            empty ? Color.argb(190, 9, 22, 46) : Color.argb(232, 16, 46, 92),
                            empty ? Color.argb(200, 6, 15, 34) : Color.argb(238, 10, 28, 60),
                            empty ? Color.argb(100, 56, 118, 168) : Color.argb(200, 84, 212, 255),
                            6 * dp));

                    TextView num = new TextView(ctx);
                    num.setText(String.format(Locale.US, "#%02d", slotIdx + 1));
                    num.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
                    num.setTextSize(11.5f);
                    num.setTextColor(Color.rgb(108, 224, 255));
                    row.addView(num, new LinearLayout.LayoutParams((int) (34 * dp), ViewGroup.LayoutParams.WRAP_CONTENT));

                    TextView nm = new TextView(ctx);
                    nm.setText(empty ? "(Vacío — tocar para añadir)" : (ie != null ? ie.name : ("Objeto #" + iid)));
                    nm.setTextSize(13f);
                    nm.setTypeface(empty ? Typeface.DEFAULT : Typeface.DEFAULT_BOLD);
                    nm.setTextColor(empty ? Color.rgb(122, 148, 178) : (ie != null ? catColor(ie.category) : Color.WHITE));
                    row.addView(nm, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

                    if (!empty) {
                        TextView qv = new TextView(ctx);
                        qv.setText("×" + qty);
                        qv.setTextSize(12.5f);
                        qv.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
                        qv.setTextColor(Color.rgb(255, 224, 102));
                        row.addView(qv);
                    }

                    row.setOnClickListener(v -> showItemSlotEditor(ctx, dp, itemCatalog, iid, qty, (newId, newQty) -> {
                        try {
                            JSONObject upd = new JSONObject();
                            upd.put("item_id", newId);
                            upd.put("quantity", newQty);
                            bag.put(slotIdx, upd);
                        } catch (Throwable ignored) {}
                        renderAll[0].run();
                    }));
                    LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
                    rlp.topMargin = (int) (5 * dp);
                    invCard.addView(row, rlp);
                }
                body.addView(invCard);
            } else {
                // -------- BITS DIGITAL WALLET CARD --------
                LinearLayout wallet = makeSectionCard(ctx, dp);
                wallet.setGravity(Gravity.CENTER_HORIZONTAL);
                wallet.addView(makeSectionTitle(ctx, "CARTERA DIGITAL — BITS", Color.rgb(255, 224, 102)));

                int bits = doc.optInt("bits", 0);
                TextView bigBits = new TextView(ctx);
                bigBits.setText(fmtBits(bits) + " Bit");
                bigBits.setTextSize(26f);
                bigBits.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
                bigBits.setTextColor(Color.rgb(255, 226, 102));
                bigBits.setGravity(Gravity.CENTER);
                bigBits.setPadding((int) (18 * dp), (int) (12 * dp), (int) (18 * dp), (int) (12 * dp));
                bigBits.setBackground(DigiviceBgDrawable.card(
                        Color.rgb(16, 40, 80), Color.rgb(9, 24, 52), Color.rgb(255, 214, 82), 9 * dp));
                LinearLayout.LayoutParams bbLp = new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
                bbLp.topMargin = (int) (10 * dp);
                bbLp.bottomMargin = (int) (10 * dp);
                wallet.addView(bigBits, bbLp);

                addIntField(ctx, dp, wallet, "Cantidad exacta (0 - 9,999,999)", bits, v -> {
                    int clamped = Math.max(0, Math.min(9999999, v));
                    try { doc.put("bits", clamped); } catch (Throwable ignored) {}
                    bigBits.setText(fmtBits(clamped) + " Bit");
                    heroRight.setText(fmtBits(clamped) + " Bit");
                });

                LinearLayout bRow = new LinearLayout(ctx);
                bRow.setOrientation(LinearLayout.HORIZONTAL);
                bRow.setPadding(0, (int) (10 * dp), 0, (int) (8 * dp));
                int[] presets = {50000, 999999, 9999999};
                String[] plbls = {"50,000 Bit", "999,999 Bit", "★ 9,999,999"};
                for (int i = 0; i < presets.length; i++) {
                    final int pv = presets[i];
                    Button pb = makeBtn(ctx, dp, plbls[i], false, false);
                    pb.setTextColor(i == 2 ? Color.rgb(255, 226, 102) : Color.rgb(220, 244, 255));
                    pb.setOnClickListener(v -> {
                        try { doc.put("bits", pv); } catch (Throwable ignored) {}
                        renderAll[0].run();
                    });
                    LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, (int) (36 * dp), 1f);
                    if (i > 0) lp.leftMargin = (int) (6 * dp);
                    bRow.addView(pb, lp);
                }
                wallet.addView(bRow);

                TextView safe = new TextView(ctx);
                safe.setText("✔ Al guardar por primera vez se crea un respaldo automático (.bin.bak) de tu partida original.");
                safe.setTextColor(Color.rgb(154, 248, 212));
                safe.setTextSize(11.5f);
                safe.setPadding((int) (10 * dp), (int) (8 * dp), (int) (10 * dp), (int) (8 * dp));
                safe.setBackground(DigiviceBgDrawable.card(
                        Color.argb(200, 12, 50, 48), Color.argb(210, 8, 34, 34), Color.rgb(92, 232, 184), 6 * dp));
                wallet.addView(safe);
                body.addView(wallet);
            }
        };

        loadCurrentSlot.run();
        renderAll[0].run();

        dlg.setContentView(outer);
        Window win = dlg.getWindow();
        if (win != null) {
            win.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
            win.setLayout(WindowManager.LayoutParams.MATCH_PARENT, WindowManager.LayoutParams.MATCH_PARENT);
        }
        dlg.show();
    }

    private interface DigiPicked { void onPick(DigiEntry e); }
    private interface ItemPicked { void onPick(int itemId, int qty); }
    private interface IntCb { void onVal(int v); }
    private interface StrCb { void onVal(String v); }

    private static void showDigimonPicker(Context ctx, float dp, List<DigiEntry> all, DigiPicked cb) {
        Dialog dlg = new Dialog(ctx);
        dlg.requestWindowFeature(Window.FEATURE_NO_TITLE);

        LinearLayout box = new LinearLayout(ctx);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding((int) (12 * dp), (int) (10 * dp), (int) (12 * dp), (int) (10 * dp));
        box.setBackground(new DigiviceBgDrawable());

        box.addView(makeSectionTitle(ctx, "⚡ ELEGIR DIGIMON / ETAPA EVOLUTIVA", Color.rgb(112, 236, 255)));

        EditText search = makeStyledEdit(ctx, dp, "🔍 Buscar entre 210 Digimon...", false);
        box.addView(search);

        final String[] stageFilter = {"Mega"};
        LinearLayout stRow = new LinearLayout(ctx);
        stRow.setOrientation(LinearLayout.HORIZONTAL);
        stRow.setPadding(0, (int) (6 * dp), 0, (int) (6 * dp));
        String[] stages = {"Todos", "Mega", "Definitivo", "Campeón", "Novato"};
        Button[] sBtns = new Button[stages.length];

        ScrollView sc = new ScrollView(ctx);
        LinearLayout list = new LinearLayout(ctx);
        list.setOrientation(LinearLayout.VERTICAL);
        sc.addView(list);

        Runnable rebuild = () -> {
            for (int i = 0; i < stages.length; i++) {
                sBtns[i].setBackground(btnBg(dp, stageFilter[0].equals(stages[i]), false));
            }
            list.removeAllViews();
            String q = search.getText().toString().trim().toLowerCase(Locale.ROOT);
            for (DigiEntry d : all) {
                if (!"Todos".equals(stageFilter[0]) && !stageFilter[0].equals(d.stage)) continue;
                if (!q.isEmpty() && !d.name.toLowerCase(Locale.ROOT).contains(q)) continue;
                LinearLayout itemRow = new LinearLayout(ctx);
                itemRow.setOrientation(LinearLayout.HORIZONTAL);
                itemRow.setGravity(Gravity.CENTER_VERTICAL);
                itemRow.setPadding((int) (10 * dp), (int) (8 * dp), (int) (10 * dp), (int) (8 * dp));
                itemRow.setBackground(DigiviceBgDrawable.card(
                        Color.argb(225, 13, 36, 74), Color.argb(232, 8, 22, 48),
                        Color.argb(150, 74, 180, 240), 6 * dp));
                TextView tv = new TextView(ctx);
                tv.setText(d.name);
                tv.setTextColor(Color.WHITE);
                tv.setTypeface(Typeface.DEFAULT_BOLD);
                tv.setTextSize(13.5f);
                TextView st = new TextView(ctx);
                st.setText(d.stage.toUpperCase(Locale.ROOT));
                st.setTextColor(stageColor(d.stage));
                st.setTypeface(Typeface.DEFAULT_BOLD);
                st.setTextSize(10.5f);
                itemRow.addView(tv, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
                itemRow.addView(st);
                itemRow.setOnClickListener(v -> { cb.onPick(d); dlg.dismiss(); });
                LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
                rlp.topMargin = (int) (4 * dp);
                list.addView(itemRow, rlp);
            }
        };

        for (int i = 0; i < stages.length; i++) {
            final String st = stages[i];
            Button b = makeBtn(ctx, dp, st, false, false);
            b.setTextSize(10.5f);
            b.setOnClickListener(v -> { stageFilter[0] = st; rebuild.run(); });
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, (int) (32 * dp), 1f);
            if (i > 0) lp.leftMargin = (int) (4 * dp);
            stRow.addView(b, lp);
            sBtns[i] = b;
        }
        box.addView(stRow);
        box.addView(sc, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        Button cancel = makeBtn(ctx, dp, "Cancelar", false, false);
        cancel.setOnClickListener(v -> dlg.dismiss());
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, (int) (38 * dp));
        clp.topMargin = (int) (8 * dp);
        box.addView(cancel, clp);

        search.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) { rebuild.run(); }
            @Override public void afterTextChanged(Editable s) {}
        });

        rebuild.run();
        dlg.setContentView(box);
        Window win = dlg.getWindow();
        if (win != null) {
            win.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
            win.setLayout(WindowManager.LayoutParams.MATCH_PARENT, WindowManager.LayoutParams.MATCH_PARENT);
        }
        dlg.show();
    }

    private static void showItemSlotEditor(Context ctx, float dp, List<ItemEntry> all, int curId, int curQty, ItemPicked cb) {
        Dialog dlg = new Dialog(ctx);
        dlg.requestWindowFeature(Window.FEATURE_NO_TITLE);

        LinearLayout box = new LinearLayout(ctx);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding((int) (12 * dp), (int) (10 * dp), (int) (12 * dp), (int) (10 * dp));
        box.setBackground(new DigiviceBgDrawable());

        box.addView(makeSectionTitle(ctx, "◈ EDITAR HUECO DEL INVENTARIO", Color.rgb(112, 248, 178)));

        LinearLayout qtyRow = new LinearLayout(ctx);
        qtyRow.setOrientation(LinearLayout.HORIZONTAL);
        qtyRow.setGravity(Gravity.CENTER_VERTICAL);
        qtyRow.setPadding(0, (int) (6 * dp), 0, (int) (6 * dp));
        TextView qLbl = new TextView(ctx);
        qLbl.setText("Cantidad (1-99):");
        qLbl.setTextColor(Color.rgb(190, 232, 255));
        EditText qtyEdit = makeStyledEdit(ctx, dp, "20", true);
        qtyEdit.setText(String.valueOf(curQty > 0 ? curQty : 20));
        qtyEdit.setTextColor(Color.rgb(255, 224, 102));
        Button x99 = makeBtn(ctx, dp, "×99", false, false);
        x99.setOnClickListener(v -> qtyEdit.setText("99"));
        Button clearBtn = makeBtn(ctx, dp, "Vaciar", false, false);
        clearBtn.setOnClickListener(v -> { cb.onPick(0, 0); dlg.dismiss(); });
        qtyRow.addView(qLbl, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        qtyRow.addView(qtyEdit, new LinearLayout.LayoutParams((int) (68 * dp), (int) (36 * dp)));
        LinearLayout.LayoutParams xlp = new LinearLayout.LayoutParams((int) (52 * dp), (int) (34 * dp));
        xlp.leftMargin = (int) (6 * dp);
        qtyRow.addView(x99, xlp);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams((int) (66 * dp), (int) (34 * dp));
        clp.leftMargin = (int) (6 * dp);
        qtyRow.addView(clearBtn, clp);
        box.addView(qtyRow);

        EditText search = makeStyledEdit(ctx, dp, "🔍 Buscar objeto (Disco, Carne, Chip, Omega...)", false);
        box.addView(search);

        ScrollView sc = new ScrollView(ctx);
        LinearLayout list = new LinearLayout(ctx);
        list.setOrientation(LinearLayout.VERTICAL);
        sc.addView(list);
        LinearLayout.LayoutParams scLp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f);
        scLp.topMargin = (int) (6 * dp);
        box.addView(sc, scLp);

        Button cancel = makeBtn(ctx, dp, "Cancelar", false, false);
        cancel.setOnClickListener(v -> dlg.dismiss());
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, (int) (38 * dp));
        blp.topMargin = (int) (8 * dp);
        box.addView(cancel, blp);

        Runnable rebuild = () -> {
            list.removeAllViews();
            String q = search.getText().toString().trim().toLowerCase(Locale.ROOT);
            for (ItemEntry it : all) {
                if (!q.isEmpty() && !it.name.toLowerCase(Locale.ROOT).contains(q)
                        && !it.category.toLowerCase(Locale.ROOT).contains(q)) continue;
                LinearLayout itemRow = new LinearLayout(ctx);
                itemRow.setOrientation(LinearLayout.HORIZONTAL);
                itemRow.setGravity(Gravity.CENTER_VERTICAL);
                itemRow.setPadding((int) (10 * dp), (int) (8 * dp), (int) (10 * dp), (int) (8 * dp));
                itemRow.setBackground(DigiviceBgDrawable.card(
                        it.id == curId ? Color.rgb(22, 68, 128) : Color.argb(225, 13, 36, 74),
                        Color.argb(232, 8, 22, 48),
                        it.id == curId ? Color.rgb(255, 214, 82) : Color.argb(140, 74, 180, 240),
                        6 * dp));
                TextView tv = new TextView(ctx);
                tv.setText(it.name);
                tv.setTextColor(it.id == curId ? Color.rgb(255, 228, 112) : Color.WHITE);
                tv.setTypeface(Typeface.DEFAULT_BOLD);
                tv.setTextSize(13f);
                TextView ct = new TextView(ctx);
                ct.setText(it.category);
                ct.setTextColor(catColor(it.category));
                ct.setTextSize(10.5f);
                itemRow.addView(tv, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
                itemRow.addView(ct);
                itemRow.setOnClickListener(v -> {
                    int qv = 10;
                    try { qv = Integer.parseInt(qtyEdit.getText().toString().trim()); } catch (Throwable ignored) {}
                    cb.onPick(it.id, Math.max(1, Math.min(99, qv)));
                    dlg.dismiss();
                });
                LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
                rlp.topMargin = (int) (4 * dp);
                list.addView(itemRow, rlp);
            }
        };

        search.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) { rebuild.run(); }
            @Override public void afterTextChanged(Editable s) {}
        });

        rebuild.run();
        dlg.setContentView(box);
        Window win = dlg.getWindow();
        if (win != null) {
            win.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
            win.setLayout(WindowManager.LayoutParams.MATCH_PARENT, WindowManager.LayoutParams.MATCH_PARENT);
        }
        dlg.show();
    }

    private static LinearLayout makeSectionCard(Context ctx, float dp) {
        LinearLayout c = new LinearLayout(ctx);
        c.setOrientation(LinearLayout.VERTICAL);
        c.setBackground(DigiviceBgDrawable.card(
                Color.argb(232, 10, 30, 66), Color.argb(240, 6, 18, 42),
                Color.argb(185, 68, 196, 255), 8 * dp));
        c.setPadding((int) (12 * dp), (int) (10 * dp), (int) (12 * dp), (int) (10 * dp));
        return c;
    }

    private static TextView makeSectionTitle(Context ctx, String text, int col) {
        TextView tv = new TextView(ctx);
        tv.setText(text);
        tv.setTextSize(12f);
        tv.setTypeface(Typeface.DEFAULT_BOLD);
        tv.setTextColor(col);
        return tv;
    }

    private static EditText makeStyledEdit(Context ctx, float dp, String hint, boolean numeric) {
        EditText et = new EditText(ctx);
        if (numeric) et.setInputType(InputType.TYPE_CLASS_NUMBER);
        et.setHint(hint);
        et.setTextColor(Color.WHITE);
        et.setHintTextColor(Color.rgb(132, 178, 214));
        et.setTextSize(13f);
        et.setPadding((int) (10 * dp), (int) (6 * dp), (int) (10 * dp), (int) (6 * dp));
        et.setBackground(DigiviceBgDrawable.card(
                Color.rgb(7, 19, 44), Color.rgb(5, 14, 34), Color.argb(170, 74, 186, 245), 6 * dp));
        return et;
    }

    private static void addStatBarField(Context ctx, float dp, LinearLayout parent, String label, int val, int max, int barColor, IntCb cb) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(0, (int) (3 * dp), 0, (int) (3 * dp));

        TextView tv = new TextView(ctx);
        tv.setText(label);
        tv.setTextColor(Color.rgb(185, 228, 255));
        tv.setTypeface(Typeface.DEFAULT_BOLD);
        tv.setTextSize(12f);
        row.addView(tv, new LinearLayout.LayoutParams((int) (58 * dp), ViewGroup.LayoutParams.WRAP_CONTENT));

        FrameLayout track = new FrameLayout(ctx);
        track.setBackgroundColor(Color.rgb(6, 16, 36));
        View fill = new View(ctx);
        fill.setBackgroundColor(barColor);
        track.addView(fill, new FrameLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT));
        LinearLayout.LayoutParams trLp = new LinearLayout.LayoutParams(0, (int) (10 * dp), 1f);
        trLp.leftMargin = (int) (6 * dp);
        trLp.rightMargin = (int) (8 * dp);
        row.addView(track, trLp);

        Runnable updateBar = () -> track.post(() -> {
            int w = track.getWidth();
            if (w <= 0) return;
            float frac = Math.max(0f, Math.min(1f, (float) val / (float) max));
            ViewGroup.LayoutParams flp = fill.getLayoutParams();
            flp.width = Math.max(2, (int) (w * frac));
            fill.setLayoutParams(flp);
        });
        updateBar.run();

        EditText et = makeStyledEdit(ctx, dp, "", true);
        et.setText(String.valueOf(val));
        et.setGravity(Gravity.CENTER);
        et.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) {
                try {
                    int nv = Integer.parseInt(s.toString().trim());
                    cb.onVal(nv);
                    int w = track.getWidth();
                    if (w > 0) {
                        float frac = Math.max(0f, Math.min(1f, (float) nv / (float) max));
                        ViewGroup.LayoutParams flp = fill.getLayoutParams();
                        flp.width = Math.max(2, (int) (w * frac));
                        fill.setLayoutParams(flp);
                    }
                } catch (Throwable ignored) {}
            }
            @Override public void afterTextChanged(Editable s) {}
        });
        row.addView(et, new LinearLayout.LayoutParams((int) (78 * dp), (int) (34 * dp)));
        parent.addView(row);
    }

    private static void addIntField(Context ctx, float dp, LinearLayout parent, String label, int val, IntCb cb) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        TextView tv = new TextView(ctx);
        tv.setText(label);
        tv.setTextColor(Color.rgb(185, 228, 255));
        tv.setTextSize(12.5f);
        EditText et = makeStyledEdit(ctx, dp, "", true);
        et.setText(String.valueOf(val));
        et.setGravity(Gravity.CENTER);
        et.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) {
                try { cb.onVal(Integer.parseInt(s.toString().trim())); } catch (Throwable ignored) {}
            }
            @Override public void afterTextChanged(Editable s) {}
        });
        row.addView(tv, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(et, new LinearLayout.LayoutParams((int) (120 * dp), (int) (36 * dp)));
        parent.addView(row);
    }

    private static void addTextField(Context ctx, float dp, LinearLayout parent, String label, String val, StrCb cb) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(0, (int) (6 * dp), 0, (int) (4 * dp));
        TextView tv = new TextView(ctx);
        tv.setText(label);
        tv.setTextColor(Color.rgb(185, 228, 255));
        tv.setTextSize(12.5f);
        EditText et = makeStyledEdit(ctx, dp, "", false);
        et.setText(val);
        et.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) { cb.onVal(s.toString()); }
            @Override public void afterTextChanged(Editable s) {}
        });
        row.addView(tv, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(et, new LinearLayout.LayoutParams((int) (140 * dp), (int) (36 * dp)));
        parent.addView(row);
    }

    private static Drawable btnBg(float dp, boolean active, boolean primary) {
        if (primary) {
            return DigiviceBgDrawable.card(
                    Color.rgb(26, 186, 174), Color.rgb(14, 118, 142),
                    Color.rgb(155, 255, 245), 7 * dp);
        }
        if (active) {
            return DigiviceBgDrawable.card(
                    Color.rgb(34, 136, 220), Color.rgb(18, 86, 162),
                    Color.rgb(120, 238, 255), 6 * dp);
        }
        return DigiviceBgDrawable.card(
                Color.rgb(16, 44, 88), Color.rgb(10, 28, 60),
                Color.argb(190, 66, 162, 224), 6 * dp);
    }

    private static Button makeBtn(Context ctx, float dp, String text, boolean active, boolean primary) {
        Button b = new Button(ctx);
        b.setText(text);
        b.setAllCaps(false);
        b.setTextSize(12f);
        b.setTypeface(Typeface.DEFAULT_BOLD);
        b.setTextColor(Color.rgb(232, 248, 255));
        b.setBackground(btnBg(dp, active, primary));
        b.setPadding((int) (8 * dp), 0, (int) (8 * dp), 0);
        return b;
    }
}
