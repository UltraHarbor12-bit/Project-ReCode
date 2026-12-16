package com.projectrecode.app;

import android.app.Activity;
import android.app.AlertDialog;
import android.graphics.Color;
import android.graphics.Typeface;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.WindowManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONObject;

import java.util.ArrayDeque;
import java.util.Deque;

/**
 * Project Re:Code — Fullscreen Landscape Vulkan Game Activity.
 * Drives `libproject_recode.so` (Vulkan zero-copy + ARM64 AOT + AAudio + 0-ms RAM 1-Screen HUD),
 * physical Bluetooth/USB gamepads, translucent Digivice touch controls, native Android keyboard (SWKBD),
 * and an in-game Quick Menu (equivalent to PC F4 + Save/Load States).
 */
public final class GameActivity extends Activity implements SurfaceHolder.Callback {
    private String romPath;
    private String aotSoPath;
    private String dataDir;
    private int resolution;
    private int aspectMode;
    private int hudMode;
    private boolean showFps;
    private boolean minimap;

    private boolean started = false;
    private boolean surfaceLost = false;
    private boolean forceBottomActive = false;
    private VirtualPadView padView;
    private TextView fpsBadge;
    private TextView forceBottomBtn;
    private LinearLayout achBanner;
    private TextView achBannerHeader;
    private TextView achBannerTitle;
    private TextView achBannerDesc;
    private TextView achBannerPts;
    private final Deque<String> pendingAchToasts = new ArrayDeque<>();
    private boolean showingAchBanner = false;

    // Combined input state (physical controller OR virtual touch pad)
    private int virtualButtons = 0;
    private float virtualStickX = 0f, virtualStickY = 0f;
    private int physButtons = 0;
    private float physStickX = 0f, physStickY = 0f;
    private boolean ltHeld = false;

    private final Handler uiHandler = new Handler(Looper.getMainLooper());
    private boolean keyboardDialogOpen = false;

    private final Runnable telemetryTick = new Runnable() {
        @Override
        public void run() {
            if (started) {
                int packed = NativeBridge.nativeGetTelemetry();
                int fps10 = (packed >>> 8) & 0xFFFF;
                boolean dig = ((packed >>> 4) & 1) != 0;
                int mode = packed & 0x0F;

                if (showFps) {
                    fpsBadge.setVisibility(View.VISIBLE);
                    fpsBadge.setText(String.format("%.0f fps", fps10 / 10.0));
                } else {
                    fpsBadge.setVisibility(View.GONE);
                }
                padView.updateHudState(mode, dig);

                if (!keyboardDialogOpen) {
                    String prompt = NativeBridge.nativePollKeyboardPrompt();
                    if (prompt != null) {
                        showNativeKeyboardDialog(prompt);
                    }
                }
                String achJson = NativeBridge.nativePollAchievementToast();
                while (achJson != null && !achJson.isEmpty()) {
                    pendingAchToasts.addLast(achJson);
                    achJson = NativeBridge.nativePollAchievementToast();
                }
                if (!showingAchBanner && !pendingAchToasts.isEmpty()) {
                    showNextAchievementBanner();
                }
                String err = NativeBridge.nativeGetLastError();
                if (err != null && !err.isEmpty()) {
                    Toast.makeText(GameActivity.this, err, Toast.LENGTH_LONG).show();
                }
            }
            uiHandler.postDelayed(this, 250);
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        enterImmersiveFullscreen();

        romPath = getIntent().getStringExtra("rom_path");
        aotSoPath = getIntent().getStringExtra("aot_so_path");
        dataDir = getIntent().getStringExtra("data_dir");
        resolution = getIntent().getIntExtra("resolution", 2);
        aspectMode = getIntent().getIntExtra("aspect_mode", 0);
        hudMode = getIntent().getIntExtra("hud_mode", 0);
        showFps = getIntent().getBooleanExtra("show_fps", true);
        minimap = getIntent().getBooleanExtra("minimap", true);
        boolean virtualPad = getIntent().getBooleanExtra("virtual_pad", true);

        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(Color.BLACK);

        SurfaceView sv = new SurfaceView(this);
        sv.getHolder().addCallback(this);
        root.addView(sv, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));

        padView = new VirtualPadView(this, new VirtualPadView.Listener() {
            @Override
            public void onVirtualInputChanged(int buttons, float cx, float cy) {
                virtualButtons = buttons;
                virtualStickX = cx;
                virtualStickY = cy;
                pushCombinedInput();
            }

            @Override
            public void onDirectTouch(boolean active, float normX, float normY) {
                NativeBridge.nativeSetTouch(active, normX, normY);
            }

            @Override
            public void onDockSlotTapped(int slotIdx) {
                NativeBridge.nativeTapHudSlot(slotIdx);
            }
        });
        padView.setShowControls(virtualPad);
        root.addView(padView, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));

        float dp = getResources().getDisplayMetrics().density;
        fpsBadge = new TextView(this);
        fpsBadge.setText("60 fps");
        fpsBadge.setTextColor(Color.rgb(160, 240, 255));
        fpsBadge.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        fpsBadge.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        fpsBadge.setPadding(Math.round(8 * dp), Math.round(4 * dp), Math.round(8 * dp), Math.round(4 * dp));
        fpsBadge.setBackgroundColor(Color.argb(150, 8, 22, 46));
        FrameLayout.LayoutParams fpsLp = new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.TOP | Gravity.START);
        fpsLp.setMargins(Math.round(10 * dp), Math.round(8 * dp), 0, 0);
        root.addView(fpsBadge, fpsLp);

        // Top-right toolbar: [R3 · 2P] Force 2nd Screen pill + [⚙] Quick Menu gear
        LinearLayout topRight = new LinearLayout(this);
        topRight.setOrientation(LinearLayout.HORIZONTAL);
        topRight.setGravity(Gravity.CENTER_VERTICAL);

        forceBottomBtn = new TextView(this);
        forceBottomBtn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        forceBottomBtn.setTypeface(Typeface.DEFAULT_BOLD);
        forceBottomBtn.setPadding(Math.round(9 * dp), Math.round(5 * dp), Math.round(9 * dp), Math.round(5 * dp));
        forceBottomBtn.setOnClickListener(v -> toggleForceBottom());
        updateForceBottomButtonStyle(dp);
        LinearLayout.LayoutParams fbLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        fbLp.rightMargin = Math.round(7 * dp);
        topRight.addView(forceBottomBtn, fbLp);

        TextView gear = new TextView(this);
        gear.setText(" ⚙ ");
        gear.setTextColor(Color.rgb(215, 246, 255));
        gear.setTextSize(TypedValue.COMPLEX_UNIT_SP, 16);
        gear.setBackground(DigiviceBgDrawable.card(
                Color.argb(180, 14, 48, 98), Color.argb(190, 8, 24, 56), Color.argb(200, 86, 224, 255), 8f));
        gear.setPadding(Math.round(6 * dp), Math.round(3 * dp), Math.round(6 * dp), Math.round(3 * dp));
        gear.setOnClickListener(v -> showQuickMenu());
        topRight.addView(gear);

        FrameLayout.LayoutParams trLp = new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.TOP | Gravity.END);
        trLp.setMargins(0, Math.round(8 * dp), Math.round(10 * dp), 0);
        root.addView(topRight, trLp);

        // Authentic Digimon World Re:Digitize Decode Achievement Unlock Banner (top-center, slide+fade)
        achBanner = new LinearLayout(this);
        achBanner.setOrientation(LinearLayout.HORIZONTAL);
        achBanner.setGravity(Gravity.CENTER_VERTICAL);
        achBanner.setPadding(Math.round(18 * dp), Math.round(9 * dp), Math.round(14 * dp), Math.round(9 * dp));
        achBanner.setBackground(DigiviceBgDrawable.achievementToastBg(dp));

        TextView achIcon = new TextView(this);
        achIcon.setText("★");
        achIcon.setTextColor(Color.rgb(255, 224, 92));
        achIcon.setTextSize(TypedValue.COMPLEX_UNIT_SP, 19);
        achIcon.setTypeface(Typeface.DEFAULT_BOLD);
        achIcon.setGravity(Gravity.CENTER);
        achIcon.setBackground(DigiviceBgDrawable.card(
                Color.argb(240, 26, 78, 148), Color.argb(245, 10, 32, 70), Color.argb(255, 255, 214, 78), 7 * dp));
        LinearLayout.LayoutParams iconLp = new LinearLayout.LayoutParams(Math.round(36 * dp), Math.round(36 * dp));
        iconLp.rightMargin = Math.round(10 * dp);
        achBanner.addView(achIcon, iconLp);

        LinearLayout achTextCol = new LinearLayout(this);
        achTextCol.setOrientation(LinearLayout.VERTICAL);
        achBannerHeader = new TextView(this);
        achBannerHeader.setText("DIGIVICE // LOGRO DESBLOQUEADO");
        achBannerHeader.setTextColor(Color.rgb(108, 238, 255));
        achBannerHeader.setTextSize(TypedValue.COMPLEX_UNIT_SP, 9);
        achBannerHeader.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        achBannerTitle = new TextView(this);
        achBannerTitle.setTextColor(Color.rgb(255, 246, 200));
        achBannerTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        achBannerTitle.setTypeface(Typeface.DEFAULT_BOLD);
        achBannerDesc = new TextView(this);
        achBannerDesc.setTextColor(Color.rgb(186, 234, 255));
        achBannerDesc.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10);
        achTextCol.addView(achBannerHeader);
        achTextCol.addView(achBannerTitle);
        achTextCol.addView(achBannerDesc);
        achBanner.addView(achTextCol);

        achBannerPts = new TextView(this);
        achBannerPts.setTextColor(Color.rgb(255, 224, 96));
        achBannerPts.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        achBannerPts.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        achBannerPts.setPadding(Math.round(8 * dp), Math.round(4 * dp), Math.round(8 * dp), Math.round(4 * dp));
        achBannerPts.setBackground(DigiviceBgDrawable.card(
                Color.argb(220, 14, 42, 86), Color.argb(230, 6, 20, 44), Color.argb(230, 255, 212, 82), 5 * dp));
        LinearLayout.LayoutParams ptsLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        ptsLp.leftMargin = Math.round(12 * dp);
        achBanner.addView(achBannerPts, ptsLp);

        achBanner.setVisibility(View.GONE);
        FrameLayout.LayoutParams achLp = new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.TOP | Gravity.CENTER_HORIZONTAL);
        achLp.setMargins(Math.round(12 * dp), Math.round(8 * dp), Math.round(12 * dp), 0);
        root.addView(achBanner, achLp);

        setContentView(root);
        uiHandler.postDelayed(telemetryTick, 250);
    }

    private void enterImmersiveFullscreen() {
        getWindow().getDecorView().setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                        | View.SYSTEM_UI_FLAG_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                        | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) enterImmersiveFullscreen();
    }

    @Override
    protected void onPause() {
        super.onPause();
        NativeBridge.nativeSetPaused(true);
    }

    @Override
    protected void onResume() {
        super.onResume();
        enterImmersiveFullscreen();
        NativeBridge.nativeSetPaused(false);
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        uiHandler.removeCallbacks(telemetryTick);
        NativeBridge.nativeStopGame();
        started = false;
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        if (!started) {
            surfaceLost = false;
            started = NativeBridge.nativeStartGame(
                    holder.getSurface(),
                    romPath != null ? romPath : "",
                    aotSoPath != null ? aotSoPath : "",
                    dataDir != null ? dataDir : getFilesDir().getAbsolutePath(),
                    resolution, aspectMode, hudMode, showFps, minimap);
        } else if (surfaceLost) {
            surfaceLost = false;
            NativeBridge.nativeSurfaceChanged(holder.getSurface(), 0, 0);
        }
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        if (started && !surfaceLost) {
            // Same Surface: pass null so Vulkan resizes swapchain without recreating the GPU device/renderer
            NativeBridge.nativeSurfaceChanged(null, width, height);
        }
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        if (started) {
            surfaceLost = true;
            NativeBridge.nativeSurfaceDestroyed();
        }
    }

    private void pushCombinedInput() {
        float cx = (Math.abs(physStickX) > Math.abs(virtualStickX)) ? physStickX : virtualStickX;
        float cy = (Math.abs(physStickY) > Math.abs(virtualStickY)) ? physStickY : virtualStickY;
        NativeBridge.nativeSetInput(physButtons | virtualButtons, cx, cy);
    }

    // ---------------- Physical Bluetooth / USB Gamepad Support ----------------

    @Override
    public boolean onKeyDown(int keyCode, KeyEvent event) {
        if (keyCode == KeyEvent.KEYCODE_BACK) {
            showQuickMenu();
            return true;
        }
        if (keyCode == KeyEvent.KEYCODE_BUTTON_L2) {
            ltHeld = true;
            return true;
        }
        // PC parity shortcut: R3 (Right Stick click) toggles Force 2nd Screen (MergedFocus)!
        if (keyCode == KeyEvent.KEYCODE_BUTTON_THUMBR) {
            toggleForceBottom();
            return true;
        }
        // PC parity shortcut: LT + X toggles Area Map <-> Digitter instantly!
        if (ltHeld && keyCode == KeyEvent.KEYCODE_BUTTON_X) {
            NativeBridge.nativeTapHudSlot(5);
            return true;
        }
        int bit = mapKeyCodeTo3ds(keyCode);
        if (bit != 0) {
            if (padView.isShowingControls() && (event.getSource() & InputDevice.SOURCE_GAMEPAD) == InputDevice.SOURCE_GAMEPAD) {
                padView.setShowControls(false); // Auto-hide virtual buttons when physical gamepad is used!
            }
            physButtons |= bit;
            pushCombinedInput();
            return true;
        }
        return super.onKeyDown(keyCode, event);
    }

    @Override
    public boolean onKeyUp(int keyCode, KeyEvent event) {
        if (keyCode == KeyEvent.KEYCODE_BUTTON_L2) {
            ltHeld = false;
            return true;
        }
        int bit = mapKeyCodeTo3ds(keyCode);
        if (bit != 0) {
            physButtons &= ~bit;
            pushCombinedInput();
            return true;
        }
        return super.onKeyUp(keyCode, event);
    }

    @Override
    public boolean onGenericMotionEvent(MotionEvent event) {
        if ((event.getSource() & InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK
                && event.getAction() == MotionEvent.ACTION_MOVE) {
            float x = deadzone(event.getAxisValue(MotionEvent.AXIS_X));
            float y = deadzone(-event.getAxisValue(MotionEvent.AXIS_Y));
            physStickX = x;
            physStickY = y;

            float hatX = event.getAxisValue(MotionEvent.AXIS_HAT_X);
            float hatY = event.getAxisValue(MotionEvent.AXIS_HAT_Y);
            physButtons &= ~(NativeBridge.BTN_LEFT | NativeBridge.BTN_RIGHT | NativeBridge.BTN_UP | NativeBridge.BTN_DOWN);
            if (hatX < -0.5f) physButtons |= NativeBridge.BTN_LEFT;
            if (hatX > 0.5f) physButtons |= NativeBridge.BTN_RIGHT;
            if (hatY < -0.5f) physButtons |= NativeBridge.BTN_UP;
            if (hatY > 0.5f) physButtons |= NativeBridge.BTN_DOWN;

            ltHeld = event.getAxisValue(MotionEvent.AXIS_LTRIGGER) > 0.4f
                    || event.getAxisValue(MotionEvent.AXIS_BRAKE) > 0.4f;

            if (padView.isShowingControls() && (Math.abs(x) > 0.25f || Math.abs(y) > 0.25f)) {
                padView.setShowControls(false);
            }
            pushCombinedInput();
            return true;
        }
        return super.onGenericMotionEvent(event);
    }

    private static float deadzone(float v) {
        return Math.abs(v) < 0.14f ? 0f : v;
    }

    private static int mapKeyCodeTo3ds(int kc) {
        switch (kc) {
            case KeyEvent.KEYCODE_BUTTON_B:      return NativeBridge.BTN_A;
            case KeyEvent.KEYCODE_BUTTON_A:      return NativeBridge.BTN_B;
            case KeyEvent.KEYCODE_BUTTON_Y:      return NativeBridge.BTN_X;
            case KeyEvent.KEYCODE_BUTTON_X:      return NativeBridge.BTN_Y;
            case KeyEvent.KEYCODE_BUTTON_L1:     return NativeBridge.BTN_L;
            case KeyEvent.KEYCODE_BUTTON_R1:     return NativeBridge.BTN_R;
            case KeyEvent.KEYCODE_BUTTON_START:  return NativeBridge.BTN_START;
            case KeyEvent.KEYCODE_BUTTON_SELECT: return NativeBridge.BTN_SELECT;
            case KeyEvent.KEYCODE_DPAD_UP:       return NativeBridge.BTN_UP;
            case KeyEvent.KEYCODE_DPAD_DOWN:     return NativeBridge.BTN_DOWN;
            case KeyEvent.KEYCODE_DPAD_LEFT:     return NativeBridge.BTN_LEFT;
            case KeyEvent.KEYCODE_DPAD_RIGHT:    return NativeBridge.BTN_RIGHT;
            default: return 0;
        }
    }

    private void toggleForceBottom() {
        forceBottomActive = NativeBridge.nativeToggleForceBottom();
        float dp = getResources().getDisplayMetrics().density;
        updateForceBottomButtonStyle(dp);
    }

    private void updateForceBottomButtonStyle(float dp) {
        if (forceBottomBtn == null) return;
        if (forceBottomActive) {
            forceBottomBtn.setText("2P ON");
            forceBottomBtn.setTextColor(Color.rgb(8, 24, 48));
            forceBottomBtn.setBackground(DigiviceBgDrawable.card(
                    Color.argb(235, 92, 236, 255), Color.argb(240, 48, 198, 245),
                    Color.argb(255, 225, 252, 255), 8 * dp));
        } else {
            forceBottomBtn.setText("R3 · 2P");
            forceBottomBtn.setTextColor(Color.rgb(190, 238, 255));
            forceBottomBtn.setBackground(DigiviceBgDrawable.card(
                    Color.argb(180, 14, 48, 98), Color.argb(190, 8, 24, 56),
                    Color.argb(200, 86, 224, 255), 8 * dp));
        }
    }

    private void showNextAchievementBanner() {
        String raw = pendingAchToasts.pollFirst();
        if (raw == null) {
            showingAchBanner = false;
            return;
        }
        showingAchBanner = true;
        String title = UiI18n.tr(this, "Logro desbloqueado", "Achievement Unlocked", "実績解除");
        String desc = "";
        String cat = UiI18n.tr(this, "LOGRO", "TROPHY", "実績");
        int pts = 10;
        int curLang = UiI18n.lang(this);
        try {
            JSONObject obj = new JSONObject(raw);
            if (curLang == UiI18n.JA) {
                title = obj.optString("title_ja", obj.optString("title_en", title));
                desc = obj.optString("desc_ja", obj.optString("desc_en", ""));
                cat = obj.optString("category_ja", obj.optString("category_en", cat));
            } else if (curLang == UiI18n.EN) {
                title = obj.optString("title_en", title);
                desc = obj.optString("desc_en", "");
                cat = obj.optString("category_en", cat).toUpperCase();
            } else {
                title = obj.optString("title_es", title);
                desc = obj.optString("desc_es", "");
                cat = obj.optString("category_es", cat).toUpperCase();
            }
            pts = obj.optInt("points", 10);
        } catch (Exception ignored) {}

        float dp = getResources().getDisplayMetrics().density;
        achBannerHeader.setText(UiI18n.tr(this,
                "DIGIVICE // LOGRO DESBLOQUEADO · ",
                "DIGIVICE // ACHIEVEMENT UNLOCKED · ",
                "DIGIVICE // 実績解除 · ") + cat);
        achBannerTitle.setText(title);
        achBannerDesc.setText(desc);
        achBannerPts.setText("+" + pts + " PTS");
        achBanner.setAlpha(0f);
        achBanner.setTranslationY(-32f * dp);
        achBanner.setVisibility(View.VISIBLE);
        achBanner.animate()
                .alpha(1f)
                .translationY(0f)
                .setDuration(320)
                .start();

        uiHandler.postDelayed(() -> {
            achBanner.animate()
                    .alpha(0f)
                    .translationY(-24f * dp)
                    .setDuration(320)
                    .withEndAction(() -> {
                        achBanner.setVisibility(View.GONE);
                        if (!pendingAchToasts.isEmpty()) {
                            showNextAchievementBanner();
                        } else {
                            showingAchBanner = false;
                        }
                    })
                    .start();
        }, 4300);
    }

    // ---------------- In-Game Quick Menu (PC F4 equivalent) & Android OSK ----------------

    private void showQuickMenu() {
        NativeBridge.nativeSetPaused(true);
        String[] items = {
            UiI18n.tr(this, "Resolucion 3D: ", "3D Resolution: ", "3D解像度: ") + resolution + "x",
            UiI18n.tr(this, "Aspecto: ", "Aspect Ratio: ", "アスペクト比: ") + (aspectMode == 0 ? "16:9" : aspectMode == 1 ? "5:3" : "21:9"),
            UiI18n.tr(this, "Modo HUD: ", "HUD Mode: ", "HUDモード: ") + (hudMode == 0 ? "Custom 1P" : hudMode == 1 ? "Smart" : hudMode == 2 ? "Top" : "2P"),
            UiI18n.tr(this, "Forzar 2da Pantalla (R3): ", "Force 2nd Screen (R3): ", "下画面を強制表示 (R3): ")
                    + (forceBottomActive ? "ON" : "AUTO"),
            UiI18n.tr(this, "Controles Tactiles: ", "Touch Controls: ", "タッチ操作: ")
                    + (padView.isShowingControls() ? "ON" : "OFF"),
            UiI18n.tr(this, "Alternar Area Map <-> Digitter", "Toggle Area Map <-> Digitter", "マップ <-> Digitter 切替"),
            UiI18n.tr(this, "★ Ver Logros (Project Re:Code)", "★ Achievements (Project Re:Code)", "★ 実績を見る (Project Re:Code)"),
            UiI18n.tr(this, "Guardar Estado (Slot 1)", "Save State (Slot 1)", "ステートセーブ (Slot 1)"),
            UiI18n.tr(this, "Cargar Estado (Slot 1)", "Load State (Slot 1)", "ステートロード (Slot 1)"),
            UiI18n.tr(this, "Volver al Launcher Project Re:Code", "Return to Launcher", "ランチャーに戻る")
        };
        new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                .setTitle(UiI18n.tr(this, "Project Re:Code — Menu Rapido", "Project Re:Code — Quick Menu", "Project Re:Code — クイックメニュー"))
                .setItems(items, (d, which) -> {
                    switch (which) {
                        case 0:
                            resolution = (resolution % 4) + 1;
                            NativeBridge.nativeSetGraphics(resolution, aspectMode, hudMode, showFps, minimap);
                            break;
                        case 1:
                            aspectMode = (aspectMode + 1) % 3;
                            NativeBridge.nativeSetGraphics(resolution, aspectMode, hudMode, showFps, minimap);
                            break;
                        case 2:
                            hudMode = (hudMode + 1) % 4;
                            NativeBridge.nativeSetGraphics(resolution, aspectMode, hudMode, showFps, minimap);
                            break;
                        case 3:
                            toggleForceBottom();
                            break;
                        case 4:
                            padView.setShowControls(!padView.isShowingControls());
                            break;
                        case 5:
                            NativeBridge.nativeTapHudSlot(5);
                            break;
                        case 6:
                            AchievementsDialog.show(this,
                                    dataDir != null ? dataDir : getFilesDir().getAbsolutePath(),
                                    () -> {
                                        NativeBridge.nativeSetPaused(false);
                                        enterImmersiveFullscreen();
                                    });
                            return;
                        case 7:
                            NativeBridge.nativeStateAction(true, 0);
                            Toast.makeText(this, "Estado guardado en Slot 1", Toast.LENGTH_SHORT).show();
                            break;
                        case 8:
                            NativeBridge.nativeStateAction(false, 0);
                            Toast.makeText(this, "Estado cargado desde Slot 1", Toast.LENGTH_SHORT).show();
                            break;
                        case 9:
                            finish();
                            return;
                    }
                    NativeBridge.nativeSetPaused(false);
                    enterImmersiveFullscreen();
                })
                .setOnCancelListener(d -> {
                    NativeBridge.nativeSetPaused(false);
                    enterImmersiveFullscreen();
                })
                .show();
    }

    private void showNativeKeyboardDialog(String hint) {
        keyboardDialogOpen = true;
        EditText input = new EditText(this);
        input.setHint(hint != null && !hint.isEmpty() ? hint : "Escribe el nombre...");
        new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                .setTitle("Teclado 3DS — Project Re:Code")
                .setView(input)
                .setCancelable(false)
                .setPositiveButton("OK", (d, w) -> {
                    NativeBridge.nativeSubmitKeyboard(true, input.getText().toString());
                    keyboardDialogOpen = false;
                    enterImmersiveFullscreen();
                })
                .setNegativeButton("Cancelar", (d, w) -> {
                    NativeBridge.nativeSubmitKeyboard(false, "");
                    keyboardDialogOpen = false;
                    enterImmersiveFullscreen();
                })
                .show();
    }
}
