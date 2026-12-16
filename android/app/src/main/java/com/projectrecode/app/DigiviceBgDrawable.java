package com.projectrecode.app;

import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.ColorFilter;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.Shader;
import android.graphics.drawable.Drawable;

/**
 * Authentic Digimon World Re:Digitize Decode cyber-blue digital circuit grid background
 * and beveled chrome-cyan panel drawables matching the PC Project Re:Code Launcher.
 */
public final class DigiviceBgDrawable extends Drawable {
    private final Paint bgPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint gridFine = new Paint();
    private final Paint gridMajor = new Paint();
    private final Paint nodePaint = new Paint();
    private int lastH = -1;

    public DigiviceBgDrawable() {
        gridFine.setColor(Color.argb(26, 64, 180, 255));
        gridFine.setStrokeWidth(1.5f);
        gridMajor.setColor(Color.argb(48, 82, 212, 255));
        gridMajor.setStrokeWidth(2.0f);
        nodePaint.setColor(Color.argb(56, 95, 232, 255));
    }

    @Override
    public void draw(Canvas c) {
        Rect b = getBounds();
        int w = b.width();
        int h = b.height();
        if (w <= 0 || h <= 0) return;
        if (h != lastH) {
            bgPaint.setShader(new LinearGradient(
                    0, 0, 0, h,
                    Color.rgb(7, 20, 46),
                    Color.rgb(12, 36, 82),
                    Shader.TileMode.CLAMP));
            lastH = h;
        }
        c.drawRect(b, bgPaint);

        int step = 36;
        for (int x = 0; x < w; x += step) {
            c.drawLine(x, 0, x, h, (x % (step * 4) == 0) ? gridMajor : gridFine);
        }
        for (int y = 0; y < h; y += step) {
            c.drawLine(0, y, w, y, (y % (step * 4) == 0) ? gridMajor : gridFine);
        }
        for (int x = step * 4; x < w; x += step * 8) {
            for (int y = step * 4; y < h; y += step * 8) {
                c.drawRect(x - 3, y - 3, x + 3, y + 3, nodePaint);
            }
        }
    }

    @Override public void setAlpha(int alpha) {}
    @Override public void setColorFilter(ColorFilter cf) {}
    @Override public int getOpacity() { return PixelFormat.OPAQUE; }

    public static Drawable card(int topColor, int botColor, int borderColor, float cutPx) {
        return new Drawable() {
            private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
            private final Paint stroke = new Paint(Paint.ANTI_ALIAS_FLAG);
            private final Path path = new Path();
            private int cachedW = -1, cachedH = -1;

            {
                stroke.setStyle(Paint.Style.STROKE);
                stroke.setColor(borderColor);
                stroke.setStrokeWidth(2.2f);
            }

            @Override
            public void draw(Canvas c) {
                Rect r = getBounds();
                int w = r.width(), h = r.height();
                if (w <= 2 || h <= 2) return;
                if (w != cachedW || h != cachedH) {
                    cachedW = w;
                    cachedH = h;
                    float k = Math.min(cutPx, Math.min(w, h) * 0.25f);
                    path.reset();
                    path.moveTo(k, 1);
                    path.lineTo(w - k, 1);
                    path.lineTo(w - 1, k);
                    path.lineTo(w - 1, h - k);
                    path.lineTo(w - k, h - 1);
                    path.lineTo(k, h - 1);
                    path.lineTo(1, h - k);
                    path.lineTo(1, k);
                    path.close();
                    fill.setShader(new LinearGradient(0, 0, 0, h, topColor, botColor, Shader.TileMode.CLAMP));
                }
                c.drawPath(path, fill);
                c.drawPath(path, stroke);
            }

            @Override public void setAlpha(int alpha) {}
            @Override public void setColorFilter(ColorFilter cf) {}
            @Override public int getOpacity() { return PixelFormat.TRANSLUCENT; }
        };
    }

    /**
     * Authentic Digimon World Re:Digitize Decode "Achievement Unlocked" HUD banner:
     * beveled 45-degree cyber-blue frame with subtle digital circuit grid, left diagonal neon slash,
     * top/bottom luminous cyan accent lines, and double cyan/gold chrome border.
     */
    public static Drawable achievementToastBg(float dp) {
        return new Drawable() {
            private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
            private final Paint grid = new Paint();
            private final Paint slash = new Paint(Paint.ANTI_ALIAS_FLAG);
            private final Paint topGlow = new Paint(Paint.ANTI_ALIAS_FLAG);
            private final Paint outerStroke = new Paint(Paint.ANTI_ALIAS_FLAG);
            private final Paint innerStroke = new Paint(Paint.ANTI_ALIAS_FLAG);
            private final Path outer = new Path();
            private final Path inner = new Path();
            private final Path accent = new Path();
            private int cachedW = -1, cachedH = -1;

            {
                grid.setColor(Color.argb(36, 76, 214, 255));
                grid.setStrokeWidth(Math.max(1f, dp * 0.7f));
                outerStroke.setStyle(Paint.Style.STROKE);
                outerStroke.setColor(Color.argb(255, 86, 228, 255));
                outerStroke.setStrokeWidth(Math.max(2f, dp * 1.4f));
                innerStroke.setStyle(Paint.Style.STROKE);
                innerStroke.setColor(Color.argb(215, 255, 212, 78));
                innerStroke.setStrokeWidth(Math.max(1f, dp * 0.8f));
                topGlow.setColor(Color.argb(235, 110, 240, 255));
            }

            @Override
            public void draw(Canvas c) {
                Rect r = getBounds();
                int w = r.width(), h = r.height();
                if (w <= 8 || h <= 8) return;
                if (w != cachedW || h != cachedH) {
                    cachedW = w;
                    cachedH = h;
                    float k = Math.min(12f * dp, h * 0.30f);
                    outer.reset();
                    outer.moveTo(k, 1);
                    outer.lineTo(w - k, 1);
                    outer.lineTo(w - 1, k);
                    outer.lineTo(w - 1, h - k);
                    outer.lineTo(w - k, h - 1);
                    outer.lineTo(k, h - 1);
                    outer.lineTo(1, h - k);
                    outer.lineTo(1, k);
                    outer.close();

                    float m = 3.2f * dp;
                    float k2 = Math.max(2f, k - m * 0.65f);
                    inner.reset();
                    inner.moveTo(m + k2, m);
                    inner.lineTo(w - m - k2, m);
                    inner.lineTo(w - m, m + k2);
                    inner.lineTo(w - m, h - m - k2);
                    inner.lineTo(w - m - k2, h - m);
                    inner.lineTo(m + k2, h - m);
                    inner.lineTo(m, h - m - k2);
                    inner.lineTo(m, m + k2);
                    inner.close();

                    // Left cyber diagonal accent bar (just like Decode's talk/nameplate slash!)
                    accent.reset();
                    accent.moveTo(k, 2);
                    accent.lineTo(k + 7f * dp, 2);
                    accent.lineTo(7f * dp, h - 2);
                    accent.lineTo(2, h - k);
                    accent.lineTo(2, k);
                    accent.close();

                    fill.setShader(new LinearGradient(
                            0, 0, w, h,
                            Color.argb(244, 10, 42, 92),
                            Color.argb(248, 5, 18, 44),
                            Shader.TileMode.CLAMP));
                    slash.setShader(new LinearGradient(
                            0, 0, 0, h,
                            Color.argb(245, 92, 238, 255),
                            Color.argb(245, 255, 208, 72),
                            Shader.TileMode.CLAMP));
                }

                c.save();
                c.clipPath(outer);
                c.drawPath(outer, fill);
                // Digital circuit grid lines inside panel
                int step = Math.max(10, Math.round(11 * dp));
                for (int x = step; x < w; x += step) {
                    c.drawLine(x, 0, x, h, grid);
                }
                for (int y = step; y < h; y += step) {
                    c.drawLine(0, y, w, y, grid);
                }
                c.drawPath(accent, slash);
                // Top luminous cyan accent strip
                c.drawRect(w * 0.14f, 0, w * 0.86f, Math.max(2f, dp * 1.4f), topGlow);
                c.restore();

                c.drawPath(inner, innerStroke);
                c.drawPath(outer, outerStroke);
            }

            @Override public void setAlpha(int alpha) {}
            @Override public void setColorFilter(ColorFilter cf) {}
            @Override public int getOpacity() { return PixelFormat.TRANSLUCENT; }
        };
    }
}
