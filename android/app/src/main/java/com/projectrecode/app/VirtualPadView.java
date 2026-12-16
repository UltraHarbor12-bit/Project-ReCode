package com.projectrecode.app;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.view.MotionEvent;
import android.view.View;

import java.io.InputStream;

/**
 * Ultra-responsive Digivice-themed Multi-Touch Virtual Controller + 6-Slot Exploration Quick Dock.
 *
 * Features:
 *  - Left analog Circle Pad + compact D-Pad + L shoulder
 *  - Right A/B/X/Y diamond + R shoulder + START/SELECT
 *  - Exploration-only 6-slot Digivice Quick Dock using real 3DS icons (Digivice, Items, Praise,
 *    Scold, Sleep, and dynamic DIGITTER / MAPA toggle!)
 *  - Direct touch pass-through for any tap outside virtual buttons -> interacts natively with the
 *    1-Screen HUD panels (Combat Orders, Item List, Digivice, Settings, Area Map, Digitter).
 */
public final class VirtualPadView extends View {
    public interface Listener {
        void onVirtualInputChanged(int buttons, float circleX, float circleY);
        void onDirectTouch(boolean active, float normX, float normY);
        void onDockSlotTapped(int slotIdx);
    }

    private final Listener listener;
    private boolean showControls = true;
    private int bottomMode = NativeBridge.MODE_EMPTY;
    private boolean digitterOpen = false;

    private final Paint circleBasePaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint circleKnobPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint btnFill = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint btnActiveFill = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint btnStroke = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint labelPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint dockBg = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint dockBorder = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint bmpPaint = new Paint(Paint.FILTER_BITMAP_FLAG);

    private final Bitmap[] dockIcons = new Bitmap[7]; // 0..4 + 5=mail, 6=map

    // Dynamic layout geometry recomputed on onSizeChanged
    private float stickCx, stickCy, stickR;
    private float dpadCx, dpadCy, dpadArm;
    private final float[][] faceCenters = new float[4][2]; // A, B, X, Y
    private float faceR;
    private final RectF rectL = new RectF();
    private final RectF rectR = new RectF();
    private final RectF rectStart = new RectF();
    private final RectF rectSelect = new RectF();
    private final RectF[] dockRects = new RectF[6];
    private final RectF dockFrame = new RectF();

    // Active pointer tracking (zero allocation during touches!)
    private int stickPointerId = -1;
    private float stickDx = 0f, stickDy = 0f;
    private int touchScreenPointerId = -1;
    private int activeButtons = 0;

    public VirtualPadView(Context ctx, Listener listener) {
        super(ctx);
        this.listener = listener;
        for (int i = 0; i < 6; i++) dockRects[i] = new RectF();

        circleBasePaint.setColor(Color.argb(68, 12, 38, 78));
        circleBasePaint.setStyle(Paint.Style.FILL);
        circleKnobPaint.setColor(Color.argb(148, 64, 212, 255));
        circleKnobPaint.setStyle(Paint.Style.FILL);

        btnFill.setColor(Color.argb(82, 12, 34, 72));
        btnActiveFill.setColor(Color.argb(165, 36, 178, 224));
        btnStroke.setColor(Color.argb(150, 96, 226, 255));
        btnStroke.setStyle(Paint.Style.STROKE);
        btnStroke.setStrokeWidth(2.4f);

        labelPaint.setColor(Color.argb(225, 235, 248, 255));
        labelPaint.setTextAlign(Paint.Align.CENTER);
        labelPaint.setTypeface(Typeface.DEFAULT_BOLD);

        dockBg.setColor(Color.argb(185, 8, 24, 54));
        dockBorder.setColor(Color.argb(210, 74, 216, 255));
        dockBorder.setStyle(Paint.Style.STROKE);
        dockBorder.setStrokeWidth(2.2f);

        String[] names = {
            "hud/icon_digivice.png", "hud/icon_items.png", "hud/icon_praise.png",
            "hud/icon_scold.png", "hud/icon_sleep.png", "hud/icon_mail.png", "hud/icon_map.png"
        };
        for (int i = 0; i < names.length; i++) {
            try (InputStream in = ctx.getAssets().open(names[i])) {
                dockIcons[i] = BitmapFactory.decodeStream(in);
            } catch (Exception ignored) {}
        }
    }

    public void setShowControls(boolean show) {
        if (this.showControls != show) {
            this.showControls = show;
            invalidate();
        }
    }

    public boolean isShowingControls() {
        return showControls;
    }

    public void updateHudState(int mode, boolean digitter) {
        if (this.bottomMode != mode || this.digitterOpen != digitter) {
            this.bottomMode = mode;
            this.digitterOpen = digitter;
            invalidate();
        }
    }

    private boolean isDockVisible() {
        return bottomMode == NativeBridge.MODE_EXPLORATION
                || bottomMode == NativeBridge.MODE_EXPLORATION_DIGITTER;
    }

    @Override
    protected void onSizeChanged(int w, int h, int oldw, int oldh) {
        super.onSizeChanged(w, h, oldw, oldh);
        float minDim = Math.min(w, h);
        stickR = minDim * 0.135f;
        stickCx = w * 0.125f;
        stickCy = h * 0.56f;

        dpadArm = minDim * 0.058f;
        dpadCx = w * 0.115f;
        dpadCy = h * 0.83f;

        faceR = minDim * 0.068f;
        float fCx = w * 0.865f;
        float fCy = h * 0.64f;
        float spread = faceR * 1.95f;
        faceCenters[0][0] = fCx + spread; faceCenters[0][1] = fCy;          // A (right)
        faceCenters[1][0] = fCx;          faceCenters[1][1] = fCy + spread; // B (bottom)
        faceCenters[2][0] = fCx;          faceCenters[2][1] = fCy - spread; // X (top)
        faceCenters[3][0] = fCx - spread; faceCenters[3][1] = fCy;          // Y (left)

        float shW = minDim * 0.19f;
        float shH = minDim * 0.085f;
        rectL.set(w * 0.03f, h * 0.14f, w * 0.03f + shW, h * 0.14f + shH);
        rectR.set(w * 0.97f - shW, h * 0.14f, w * 0.97f, h * 0.14f + shH);

        float smW = minDim * 0.16f;
        float smH = minDim * 0.065f;
        rectSelect.set(w * 0.38f - smW * 0.5f, h * 0.91f, w * 0.38f + smW * 0.5f, h * 0.91f + smH);
        rectStart.set(w * 0.62f - smW * 0.5f, h * 0.91f, w * 0.62f + smW * 0.5f, h * 0.91f + smH);

        // 6-slot Exploration Digivice Quick Dock (centered top-bottom? bottom-center above Start/Select!)
        float slotSz = minDim * 0.105f;
        float gap = slotSz * 0.16f;
        float totalW = slotSz * 6 + gap * 5;
        float sx = (w - totalW) * 0.5f;
        float sy = h * 0.025f;
        dockFrame.set(sx - gap, sy - gap * 0.5f, sx + totalW + gap, sy + slotSz + gap * 0.5f);
        for (int i = 0; i < 6; i++) {
            float x0 = sx + i * (slotSz + gap);
            dockRects[i].set(x0, sy, x0 + slotSz, sy + slotSz);
        }
        labelPaint.setTextSize(minDim * 0.044f);
    }

    @Override
    protected void onDraw(Canvas c) {
        super.onDraw(c);

        // 1. Always show Exploration 6-slot Digivice Quick Dock in Exploration mode (super clean tap access!)
        if (isDockVisible()) {
            c.drawRoundRect(dockFrame, 12f, 12f, dockBg);
            c.drawRoundRect(dockFrame, 12f, 12f, dockBorder);
            for (int i = 0; i < 6; i++) {
                RectF r = dockRects[i];
                c.drawRoundRect(r, 8f, 8f, btnFill);
                c.drawRoundRect(r, 8f, 8f, btnStroke);
                int iconIdx = (i == 5) ? (digitterOpen ? 6 : 5) : i;
                Bitmap bmp = dockIcons[iconIdx];
                if (bmp != null) {
                    float pad = r.width() * 0.16f;
                    RectF dst = new RectF(r.left + pad, r.top + pad, r.right - pad, r.bottom - pad);
                    c.drawBitmap(bmp, null, dst, bmpPaint);
                }
            }
        }

        if (!showControls) return;

        // 2. Left Analog Circle Pad
        c.drawCircle(stickCx, stickCy, stickR, circleBasePaint);
        c.drawCircle(stickCx, stickCy, stickR, btnStroke);
        c.drawCircle(stickCx + stickDx * stickR * 0.65f, stickCy - stickDy * stickR * 0.65f, stickR * 0.42f, circleKnobPaint);

        // 3. Compact D-Pad
        drawDpadDir(c, dpadCx, dpadCy - dpadArm, NativeBridge.BTN_UP, "▲");
        drawDpadDir(c, dpadCx, dpadCy + dpadArm, NativeBridge.BTN_DOWN, "▼");
        drawDpadDir(c, dpadCx - dpadArm, dpadCy, NativeBridge.BTN_LEFT, "◀");
        drawDpadDir(c, dpadCx + dpadArm, dpadCy, NativeBridge.BTN_RIGHT, "▶");

        // 4. Right Face Buttons (A/B/X/Y)
        String[] labels = {"A", "B", "X", "Y"};
        int[] bits = {NativeBridge.BTN_A, NativeBridge.BTN_B, NativeBridge.BTN_X, NativeBridge.BTN_Y};
        for (int i = 0; i < 4; i++) {
            boolean down = (activeButtons & bits[i]) != 0;
            c.drawCircle(faceCenters[i][0], faceCenters[i][1], faceR, down ? btnActiveFill : btnFill);
            c.drawCircle(faceCenters[i][0], faceCenters[i][1], faceR, btnStroke);
            c.drawText(labels[i], faceCenters[i][0], faceCenters[i][1] + labelPaint.getTextSize() * 0.35f, labelPaint);
        }

        // 5. L / R Shoulders + SELECT / START
        drawRectBtn(c, rectL, "L", (activeButtons & NativeBridge.BTN_L) != 0);
        drawRectBtn(c, rectR, "R", (activeButtons & NativeBridge.BTN_R) != 0);
        drawRectBtn(c, rectSelect, "SELECT", (activeButtons & NativeBridge.BTN_SELECT) != 0);
        drawRectBtn(c, rectStart, "START", (activeButtons & NativeBridge.BTN_START) != 0);
    }

    private void drawDpadDir(Canvas c, float cx, float cy, int bit, String sym) {
        float r = dpadArm * 0.56f;
        boolean down = (activeButtons & bit) != 0;
        c.drawCircle(cx, cy, r, down ? btnActiveFill : btnFill);
        c.drawCircle(cx, cy, r, btnStroke);
        c.drawText(sym, cx, cy + labelPaint.getTextSize() * 0.32f, labelPaint);
    }

    private void drawRectBtn(Canvas c, RectF r, String text, boolean down) {
        c.drawRoundRect(r, 12f, 12f, down ? btnActiveFill : btnFill);
        c.drawRoundRect(r, 12f, 12f, btnStroke);
        c.drawText(text, r.centerX(), r.centerY() + labelPaint.getTextSize() * 0.35f, labelPaint);
    }

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        int action = e.getActionMasked();
        int idx = e.getActionIndex();
        int pid = e.getPointerId(idx);

        // Quick tap on Exploration 6-slot Digivice Dock
        if (action == MotionEvent.ACTION_DOWN || action == MotionEvent.ACTION_POINTER_DOWN) {
            float tx = e.getX(idx), ty = e.getY(idx);
            if (isDockVisible()) {
                for (int i = 0; i < 6; i++) {
                    if (dockRects[i].contains(tx, ty)) {
                        listener.onDockSlotTapped(i);
                        return true;
                    }
                }
            }
            if (showControls && stickPointerId == -1 && dist(tx, ty, stickCx, stickCy) <= stickR * 1.35f) {
                stickPointerId = pid;
            } else if (touchScreenPointerId == -1 && (!showControls || hitVirtualButton(tx, ty) == 0)) {
                touchScreenPointerId = pid;
            }
        }

        if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_POINTER_UP || action == MotionEvent.ACTION_CANCEL) {
            if (pid == stickPointerId || action == MotionEvent.ACTION_CANCEL) {
                stickPointerId = -1;
                stickDx = 0f;
                stickDy = 0f;
            }
            if (pid == touchScreenPointerId || action == MotionEvent.ACTION_CANCEL) {
                touchScreenPointerId = -1;
                listener.onDirectTouch(false, 0f, 0f);
            }
        }

        int newButtons = 0;
        boolean directTouchStillActive = false;
        float dtX = 0f, dtY = 0f;

        for (int i = 0; i < e.getPointerCount(); i++) {
            int p = e.getPointerId(i);
            if ((action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_POINTER_UP) && i == idx) {
                continue;
            }
            float x = e.getX(i), y = e.getY(i);
            if (p == stickPointerId) {
                float dx = (x - stickCx) / stickR;
                float dy = (stickCy - y) / stickR;
                float len = (float) Math.hypot(dx, dy);
                if (len > 1f) { dx /= len; dy /= len; }
                stickDx = dx;
                stickDy = dy;
            } else if (p == touchScreenPointerId) {
                directTouchStillActive = true;
                dtX = x / Math.max(1, getWidth());
                dtY = y / Math.max(1, getHeight());
            } else if (showControls) {
                newButtons |= hitVirtualButton(x, y);
            }
        }

        activeButtons = newButtons;
        listener.onVirtualInputChanged(activeButtons, stickDx, stickDy);
        if (directTouchStillActive) {
            listener.onDirectTouch(true, dtX, dtY);
        }
        invalidate();
        return true;
    }

    private int hitVirtualButton(float x, float y) {
        int[] bits = {NativeBridge.BTN_A, NativeBridge.BTN_B, NativeBridge.BTN_X, NativeBridge.BTN_Y};
        for (int i = 0; i < 4; i++) {
            if (dist(x, y, faceCenters[i][0], faceCenters[i][1]) <= faceR * 1.25f) return bits[i];
        }
        if (rectL.contains(x, y)) return NativeBridge.BTN_L;
        if (rectR.contains(x, y)) return NativeBridge.BTN_R;
        if (rectStart.contains(x, y)) return NativeBridge.BTN_START;
        if (rectSelect.contains(x, y)) return NativeBridge.BTN_SELECT;

        float dHit = dpadArm * 0.72f;
        if (dist(x, y, dpadCx, dpadCy - dpadArm) <= dHit) return NativeBridge.BTN_UP;
        if (dist(x, y, dpadCx, dpadCy + dpadArm) <= dHit) return NativeBridge.BTN_DOWN;
        if (dist(x, y, dpadCx - dpadArm, dpadCy) <= dHit) return NativeBridge.BTN_LEFT;
        if (dist(x, y, dpadCx + dpadArm, dpadCy) <= dHit) return NativeBridge.BTN_RIGHT;
        return 0;
    }

    private static float dist(float x1, float y1, float x2, float y2) {
        return (float) Math.hypot(x1 - x2, y1 - y2);
    }
}
