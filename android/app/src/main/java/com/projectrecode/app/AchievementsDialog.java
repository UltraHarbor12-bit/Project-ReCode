package com.projectrecode.app;

import android.app.AlertDialog;
import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.ViewGroup;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;

/**
 * Project Re:Code — Digivice-styled Achievements ("Sistema de Logros") Viewer Dialog.
 * Supports spoiler-free secret achievements (`???`) with tap-to-reveal confirmation.
 */
public final class AchievementsDialog {
    // Remember revealed secret achievements during the current app session
    private static final Set<String> revealedSecrets = new HashSet<>();

    private AchievementsDialog() {}

    public static void show(Context ctx, String dataDir, Runnable onDismiss) {
        String raw = NativeBridge.nativeGetAchievementsJson(dataDir != null ? dataDir : "", true);
        float dp = ctx.getResources().getDisplayMetrics().density;

        LinearLayout root = new LinearLayout(ctx);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackground(new DigiviceBgDrawable());
        root.setPadding(Math.round(12 * dp), Math.round(10 * dp), Math.round(12 * dp), Math.round(10 * dp));

        int unlockedCount = 0;
        int totalCount = 0;
        int earnedPts = 0;
        int totalPts = 0;
        int zones = 0;
        int battles = 0;
        int training = 0;
        int foods = 0;
        int fish = 0;
        int species = 0;
        JSONArray items = new JSONArray();

        try {
            JSONObject obj = new JSONObject(raw);
            unlockedCount = obj.optInt("unlocked_count", 0);
            totalCount = obj.optInt("total_count", 0);
            earnedPts = obj.optInt("earned_points", 0);
            totalPts = obj.optInt("total_points", 0);
            zones = obj.optInt("zones_visited", 0);
            battles = obj.optInt("battles_completed", 0);
            training = obj.optInt("training_completed", 0);
            foods = obj.optInt("foods_given", 0);
            fish = obj.optInt("fish_caught", 0);
            species = obj.optInt("species_raised", 0);
            JSONArray arr = obj.optJSONArray("items");
            if (arr != null) items = arr;
        } catch (Exception ignored) {}

        // Summary Header Card
        LinearLayout header = new LinearLayout(ctx);
        header.setOrientation(LinearLayout.VERTICAL);
        header.setPadding(Math.round(10 * dp), Math.round(8 * dp), Math.round(10 * dp), Math.round(8 * dp));
        header.setBackground(DigiviceBgDrawable.card(
                Color.argb(242, 14, 48, 98), Color.argb(246, 8, 24, 56), Color.argb(235, 86, 224, 255), 8 * dp));

        int pct = totalCount > 0 ? Math.round((unlockedCount * 100f) / totalCount) : 0;
        String hdrPrefix = UiI18n.tr(ctx, "★ SISTEMA DE LOGROS — ", "★ ACHIEVEMENTS — ", "★ 実績システム — ");
        TextView hdrTitle = makeText(ctx,
                hdrPrefix + unlockedCount + "/" + totalCount + " (" + pct + "%) · " + earnedPts + "/" + totalPts + " pts",
                13, Color.rgb(255, 226, 110), true);
        header.addView(hdrTitle);

        TextView hdrSub = makeText(ctx, UiI18n.tr(ctx,
                "Especies: " + species + "  |  Comidas: " + foods + "  |  Peces: " + fish
                        + "  |  Gym: " + training + "  |  Combates: " + battles + "  |  Zonas: " + zones,
                "Species: " + species + "  |  Meals: " + foods + "  |  Fish: " + fish
                        + "  |  Gym: " + training + "  |  Battles: " + battles + "  |  Areas: " + zones,
                "種族: " + species + "  |  食事: " + foods + "  |  釣り: " + fish
                        + "  |  ジム: " + training + "  |  バトル: " + battles + "  |  エリア: " + zones),
                10, Color.rgb(165, 232, 255), false);
        hdrSub.setPadding(0, Math.round(3 * dp), 0, Math.round(5 * dp));
        header.addView(hdrSub);

        ProgressBar pb = new ProgressBar(ctx, null, android.R.attr.progressBarStyleHorizontal);
        pb.setMax(Math.max(1, totalCount));
        pb.setProgress(unlockedCount);
        header.addView(pb, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, Math.round(10 * dp)));
        root.addView(header);

        // Scrollable list (unlocked first, then visible locked, then secret ???)
        ScrollView sv = new ScrollView(ctx);
        LinearLayout list = new LinearLayout(ctx);
        list.setOrientation(LinearLayout.VERTICAL);
        list.setPadding(0, Math.round(8 * dp), 0, Math.round(4 * dp));

        SimpleDateFormat fmt = new SimpleDateFormat("dd/MM/yyyy HH:mm", Locale.getDefault());
        for (int pass = 0; pass < 3; pass++) {
            for (int i = 0; i < items.length(); i++) {
                JSONObject it = items.optJSONObject(i);
                if (it == null) continue;
                boolean unlocked = it.optBoolean("unlocked", false);
                boolean hidden = it.optBoolean("hidden", false);
                if (pass == 0 && !unlocked) continue;
                if (pass == 1 && (unlocked || hidden)) continue;
                if (pass == 2 && (unlocked || !hidden)) continue;

                final String id = it.optString("id", "");
                int curLang = UiI18n.lang(ctx);
                final String realTitle = curLang == UiI18n.JA
                        ? it.optString("title_ja", it.optString("title_en", it.optString("title", "")))
                        : (curLang == UiI18n.EN ? it.optString("title_en", it.optString("title", "")) : it.optString("title_es", it.optString("title", "")));
                final String realDesc = curLang == UiI18n.JA
                        ? it.optString("desc_ja", it.optString("desc_en", it.optString("desc", "")))
                        : (curLang == UiI18n.EN ? it.optString("desc_en", it.optString("desc", "")) : it.optString("desc_es", it.optString("desc", "")));
                final String category = curLang == UiI18n.JA
                        ? it.optString("category_ja", it.optString("category_en", it.optString("category", "")))
                        : (curLang == UiI18n.EN ? it.optString("category_en", it.optString("category", "")) : it.optString("category_es", it.optString("category", "")));
                final int points = it.optInt("points", 10);
                final long ts = it.optLong("unlocked_at", 0);
                boolean masked = !unlocked && hidden && !revealedSecrets.contains(id);

                LinearLayout row = new LinearLayout(ctx);
                row.setOrientation(LinearLayout.HORIZONTAL);
                row.setGravity(Gravity.CENTER_VERTICAL);
                row.setPadding(Math.round(10 * dp), Math.round(7 * dp), Math.round(10 * dp), Math.round(7 * dp));
                applyRowStyle(row, unlocked, masked, dp);

                TextView badge = makeText(ctx, unlocked ? "★" : (masked ? "?" : "·"), 17,
                        unlocked ? Color.rgb(255, 218, 88) : (masked ? Color.rgb(122, 210, 255) : Color.rgb(110, 145, 180)), true);
                badge.setPadding(0, 0, Math.round(10 * dp), 0);
                row.addView(badge);

                LinearLayout col = new LinearLayout(ctx);
                col.setOrientation(LinearLayout.VERTICAL);
                TextView titleView = makeText(ctx,
                        masked ? UiI18n.tr(ctx, "???  (Logro Secreto)", "???  (Secret Achievement)", "???  （シークレット実績）") : realTitle,
                        13,
                        unlocked ? Color.rgb(240, 252, 255) : (masked ? Color.rgb(168, 222, 255) : Color.rgb(155, 185, 215)),
                        true);
                TextView descView = makeText(ctx,
                        masked ? UiI18n.tr(ctx,
                                "Toca aquí para revelar este logro (puede contener spoilers).",
                                "Tap here to reveal this achievement (may contain spoilers).",
                                "タップして実績を表示（ネタバレを含む場合があります）。") : realDesc,
                        11,
                        unlocked ? Color.rgb(175, 232, 255) : (masked ? Color.rgb(122, 178, 215) : Color.rgb(115, 145, 175)),
                        false);
                col.addView(titleView);
                col.addView(descView);

                String metaText = unlocked
                        ? (category + (ts > 0 ? "  ·  " + fmt.format(new Date(ts * 1000L)) : ""))
                        : (masked ? UiI18n.tr(ctx, "Logro oculto  ·  Toca para revelar", "Hidden  ·  Tap to reveal", "非表示  ·  タップで表示") : category);
                TextView metaView = makeText(ctx, metaText, 10,
                        unlocked ? Color.rgb(125, 246, 200) : Color.rgb(100, 142, 178), false);
                col.addView(metaView);
                row.addView(col, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

                TextView pts = makeText(ctx, "+" + points + " pts", 11,
                        unlocked ? Color.rgb(255, 224, 102) : Color.rgb(112, 152, 188), true);
                pts.setPadding(Math.round(8 * dp), 0, 0, 0);
                row.addView(pts);

                if (!unlocked && hidden) {
                    row.setOnClickListener(v -> {
                        if (revealedSecrets.contains(id)) return;
                        new AlertDialog.Builder(ctx, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                                .setTitle(UiI18n.tr(ctx, "¿Revelar logro secreto?", "Reveal secret achievement?", "シークレット実績を表示？"))
                                .setMessage(UiI18n.tr(ctx,
                                        "Este logro está oculto para evitar spoilers de historia o evoluciones Mega.\n\n¿Deseas revelarlo?",
                                        "This achievement is hidden to avoid story or Mega evolution spoilers.\n\nReveal it?",
                                        "この実績はストーリーや究極体のネタバレ防止のため非表示です。\n\n表示しますか？"))
                                .setPositiveButton(UiI18n.tr(ctx, "Revelar logro", "Reveal", "表示する"), (d2, w2) -> {
                                    revealedSecrets.add(id);
                                    badge.setText("·");
                                    badge.setTextColor(Color.rgb(130, 185, 225));
                                    titleView.setText(realTitle);
                                    titleView.setTextColor(Color.rgb(195, 228, 255));
                                    descView.setText(realDesc);
                                    descView.setTextColor(Color.rgb(142, 185, 215));
                                    metaView.setText(category + "  ·  " + UiI18n.tr(ctx, "Revelado", "Revealed", "表示済"));
                                    applyRowStyle(row, false, false, dp);
                                })
                                .setNegativeButton(UiI18n.tr(ctx, "Cancelar", "Cancel", "キャンセル"), null)
                                .show();
                    });
                }

                LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
                lp.bottomMargin = Math.round(6 * dp);
                list.addView(row, lp);
            }
        }
        sv.addView(list);
        LinearLayout.LayoutParams svLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, Math.round(255 * dp));
        root.addView(sv, svLp);

        AlertDialog dlg = new AlertDialog.Builder(ctx, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                .setView(root)
                .setPositiveButton(UiI18n.tr(ctx, "Cerrar", "Close", "閉じる"), (d, w) -> {
                    if (onDismiss != null) onDismiss.run();
                })
                .setOnCancelListener(d -> {
                    if (onDismiss != null) onDismiss.run();
                })
                .create();
        dlg.show();
    }

    private static void applyRowStyle(LinearLayout row, boolean unlocked, boolean masked, float dp) {
        if (unlocked) {
            row.setBackground(DigiviceBgDrawable.card(
                    Color.argb(235, 16, 62, 118), Color.argb(240, 10, 34, 74),
                    Color.argb(235, 255, 212, 82), 6 * dp));
        } else if (masked) {
            row.setBackground(DigiviceBgDrawable.card(
                    Color.argb(205, 12, 26, 56), Color.argb(215, 7, 16, 38),
                    Color.argb(175, 86, 178, 238), 6 * dp));
        } else {
            row.setBackground(DigiviceBgDrawable.card(
                    Color.argb(190, 8, 20, 44), Color.argb(200, 5, 14, 30),
                    Color.argb(130, 52, 118, 168), 6 * dp));
        }
    }

    private static TextView makeText(Context ctx, String text, int sp, int color, boolean bold) {
        TextView tv = new TextView(ctx);
        tv.setText(text);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
        tv.setTextColor(color);
        if (bold) tv.setTypeface(Typeface.DEFAULT_BOLD);
        return tv;
    }
}
