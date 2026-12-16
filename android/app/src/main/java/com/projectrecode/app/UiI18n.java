package com.projectrecode.app;

import android.content.Context;
import android.content.SharedPreferences;

import java.util.Locale;

/**
 * Project Re:Code — Trilingual UI localization helper (Español / English / 日本語) for Android.
 * Auto-detects the device locale by default; user can switch anytime via the ES | EN | 日本語 pill.
 */
public final class UiI18n {
    public static final int ES = 0;
    public static final int EN = 1;
    public static final int JA = 2;

    private static final String PREFS = "project_recode_prefs";
    private static final String KEY_LANG = "ui_language";

    private UiI18n() {}

    public static int lang(Context ctx) {
        SharedPreferences prefs = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        String code = prefs.getString(KEY_LANG, "auto");
        if ("es".equals(code)) return ES;
        if ("en".equals(code)) return EN;
        if ("ja".equals(code) || "jp".equals(code)) return JA;
        String sys = Locale.getDefault().getLanguage().toLowerCase(Locale.ROOT);
        if (sys.startsWith("es")) return ES;
        if (sys.startsWith("ja")) return JA;
        return EN;
    }

    public static void setLang(Context ctx, String code) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .edit()
                .putString(KEY_LANG, code)
                .apply();
    }

    public static String tr(Context ctx, String es, String en, String ja) {
        switch (lang(ctx)) {
            case ES: return es;
            case JA: return ja;
            default: return en;
        }
    }

    public static String stageLabel(Context ctx, String stage) {
        if ("Todos".equals(stage)) return tr(ctx, "Todos", "All", "すべて");
        if ("Mega".equals(stage)) return tr(ctx, "Mega", "Mega", "究極体");
        if ("Definitivo".equals(stage)) return tr(ctx, "Definitivo", "Ultimate", "完全体");
        if ("Campeón".equals(stage)) return tr(ctx, "Campeón", "Champion", "成熟期");
        if ("Novato".equals(stage)) return tr(ctx, "Novato", "Rookie", "成長期");
        if ("Bebé II".equals(stage)) return tr(ctx, "Bebé II", "In-Training", "幼年期II");
        if ("Bebé I".equals(stage)) return tr(ctx, "Bebé I", "Fresh", "幼年期I");
        return stage;
    }

    public static String catLabel(Context ctx, String cat) {
        if ("Todos".equals(cat)) return tr(ctx, "Todos", "All", "すべて");
        if ("Curación".equals(cat)) return tr(ctx, "Curación", "Healing", "回復");
        if ("Plugins y Chips".equals(cat)) return tr(ctx, "Plugins y Chips", "Plugins & Chips", "プラグイン");
        if ("Comida".equals(cat)) return tr(ctx, "Comida", "Food", "食べ物");
        if ("Peces".equals(cat)) return tr(ctx, "Peces", "Fish", "魚");
        if ("Digievolución".equals(cat)) return tr(ctx, "Digievolución", "Digivolution", "進化アイテム");
        if ("Utilidad".equals(cat)) return tr(ctx, "Utilidad", "Utility", "便利");
        return cat;
    }
}
