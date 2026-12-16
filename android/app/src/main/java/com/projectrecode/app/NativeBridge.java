package com.projectrecode.app;

import android.view.Surface;

public final class NativeBridge {
    static {
        System.loadLibrary("project_recode");
    }

    private NativeBridge() {}

    // 3DS HID PadState bitmasks (identical to zakuro_core::services::hid::PadState)
    public static final int BTN_A      = 1 << 0;
    public static final int BTN_B      = 1 << 1;
    public static final int BTN_SELECT = 1 << 2;
    public static final int BTN_START  = 1 << 3;
    public static final int BTN_RIGHT  = 1 << 4;
    public static final int BTN_LEFT   = 1 << 5;
    public static final int BTN_UP     = 1 << 6;
    public static final int BTN_DOWN   = 1 << 7;
    public static final int BTN_R      = 1 << 8;
    public static final int BTN_L      = 1 << 9;
    public static final int BTN_X      = 1 << 10;
    public static final int BTN_Y      = 1 << 11;

    // BottomMode codes returned by nativeGetTelemetry() low nibble
    public static final int MODE_EMPTY                = 0;
    public static final int MODE_EXPLORATION          = 1;
    public static final int MODE_EXPLORATION_DIGITTER = 2;
    public static final int MODE_COMBAT               = 3;
    public static final int MODE_ITEMS                = 4;
    public static final int MODE_DIGIVICE             = 5;
    public static final int MODE_CENTER_MENU          = 6;
    public static final int MODE_OTHER                = 7;

    public static native boolean nativeStartGame(
            Surface surface,
            String romPath,
            String recompiledSoPath,
            String dataDir,
            int resolution,
            int aspectMode,
            int hudMode,
            boolean showFps,
            boolean minimap);

    public static native void nativeStopGame();
    public static native void nativeSetPaused(boolean paused);
    public static native void nativeSurfaceChanged(Surface surface, int width, int height);
    public static native void nativeSurfaceDestroyed();

    public static native void nativeSetInput(int buttons, float circleX, float circleY);
    public static native void nativeSetTouch(boolean active, float normX, float normY);
    public static native void nativeTapHudSlot(int slotIndex);

    public static native void nativeSetGraphics(
            int resolution,
            int aspectMode,
            int hudMode,
            boolean showFps,
            boolean minimap);

    public static native void nativeStateAction(boolean isSave, int slot);
    public static native int nativeGetTelemetry();
    public static native String nativePollKeyboardPrompt();
    public static native void nativeSubmitKeyboard(boolean accepted, String text);
    public static native String nativeGetLastError();

    // R3 equivalent: Force 2nd Screen (MergedFocus) + Achievements ("Sistema de Logros")
    public static native boolean nativeToggleForceBottom();
    public static native void nativeSetForceBottom(boolean force);
    public static native String nativePollAchievementToast();
    public static native String nativeGetAchievementsJson(String dataDir, boolean spanish);

    // Save Editor (d00.bin..d02.bin: Digimon species/stats, 30-slot Bag inventory, Bits)
    public static native String nativeGetSaveCatalogJson();
    public static native String nativeGetSaveSlotsJson(String dataDir);
    public static native String nativeLoadSaveSlotJson(String dataDir, int slotIndex);
    public static native String nativeApplySaveSlotJson(String dataDir, int slotIndex, String json);

    // Pure-Rust .recode Mod Manager & ROM Variant Detector
    public static native String nativeDetectRomVariant(String romPath);
    public static native String nativeInstallRecodeMod(String pkgPath, String modsDir);
    public static native String nativeStageMods(String romPath, String modsDir, String dataDir, String enabledCsv);
}
