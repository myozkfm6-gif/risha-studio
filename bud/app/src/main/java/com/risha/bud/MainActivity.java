package com.risha.bud;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.graphics.Color;
import android.opengl.GLSurfaceView;
import android.os.Build;
import android.os.Bundle;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.TextView;

public final class MainActivity extends Activity implements Sculpt.Out {
    private GLSurfaceView gl;
    private Sculpt sculpt;
    private TextView hud;
    private Button draw, smooth, sym, detail;
    private boolean sculpting, rotating;
    private float lastX, lastY, lastSpan;
    private int fingers;
    private static final String[] NAMES = {"20 ألف", "50 ألف", "100 ألف", "150 ألف", "300 ألف"};

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        sculpt = new Sculpt(this);
        gl = new GLSurfaceView(this);
        gl.setEGLContextClientVersion(3);
        gl.setEGLConfigChooser(8, 8, 8, 8, 24, 0);
        gl.setPreserveEGLContextOnPause(true);
        gl.setRenderer(sculpt);
        gl.setOnTouchListener(this::touch);

        LinearLayout side = new LinearLayout(this);
        side.setOrientation(LinearLayout.VERTICAL);
        side.setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
        side.setPadding(dp(6), dp(6), dp(6), dp(6));
        draw = button(side, "رفع", v -> pick(0));
        smooth = button(side, "تنعيم", v -> pick(1));
        sym = button(side, "تناظر: شغال", v -> {
            sculpt.mirror = !sculpt.mirror;
            sym.setText(sculpt.mirror ? "تناظر: شغال" : "تناظر: طافي");
        });
        slider(side, "حجم الفرشاة", 36, p -> sculpt.radius = 0.04f + p * 0.005f);
        slider(side, "القوة", 50, p -> sculpt.strength = 0.05f + p * 0.0095f);
        detail = button(side, "الدقة: " + NAMES[1], v -> {
            if (sculpt.benching()) return;
            gl.queueEvent(() -> {
                sculpt.build((sculpt.level() + 1) % Sculpt.LEVELS.length);
                int l = sculpt.level();
                runOnUiThread(() -> detail.setText("الدقة: " + NAMES[l]));
            });
        });
        button(side, "مجسم جديد", v -> { if (!sculpt.benching()) gl.queueEvent(() -> sculpt.build(sculpt.level())); });
        button(side, "فحص تلقائي", v -> gl.queueEvent(sculpt::startBench));
        pick(0);

        hud = new TextView(this);
        hud.setTextColor(Color.WHITE);
        hud.setTextSize(13);
        hud.setPadding(dp(10), dp(6), dp(10), dp(6));
        hud.setBackgroundColor(0x66000000);
        hud.setTextDirection(View.TEXT_DIRECTION_RTL);

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(0xCC15171B);
        scroll.addView(side);
        FrameLayout root = new FrameLayout(this);
        FrameLayout.LayoutParams canvas = new FrameLayout.LayoutParams(-1, -1);
        canvas.rightMargin = dp(128);
        root.addView(gl, canvas);
        root.addView(hud, new FrameLayout.LayoutParams(-2, -2, Gravity.TOP | Gravity.LEFT));
        root.addView(scroll, new FrameLayout.LayoutParams(dp(128), -1, Gravity.RIGHT));
        setContentView(root);
        if (getIntent().getBooleanExtra("auto", false)) gl.postDelayed(() -> gl.queueEvent(sculpt::startBench), 2000);
    }

    private void pick(int b) {
        sculpt.brush = b;
        draw.setAlpha(b == 0 ? 1f : 0.45f);
        smooth.setAlpha(b == 1 ? 1f : 0.45f);
    }

    /** إصبع على المجسم = نحت، على الفراغ = دوران، إصبعين = دوران وتقريب */
    private boolean touch(View v, MotionEvent e) {
        if (sculpt.benching()) return true;
        float x = e.getX(), y = e.getY();
        int n = e.getPointerCount();
        float cx = x, cy = y, span = 0;
        if (n >= 2) {
            cx = (x + e.getX(1)) / 2;
            cy = (y + e.getY(1)) / 2;
            span = (float) Math.hypot(x - e.getX(1), y - e.getY(1));
        }
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                fingers = 1;
                sculpting = rotating = false;
                gl.queueEvent(() -> {
                    boolean hit = sculpt.begin(x, y);
                    runOnUiThread(() -> { if (fingers == 1) { sculpting = hit; rotating = !hit; } });
                });
                break;
            case MotionEvent.ACTION_POINTER_DOWN:
                fingers = 2;
                sculpting = false;
                rotating = true;
                lastSpan = span;
                break;
            case MotionEvent.ACTION_MOVE:
                if (sculpting && fingers == 1) {
                    synchronized (sculpt.touches) { sculpt.touches.add(new float[]{x, y}); }
                } else if (rotating) {
                    float dx = cx - lastX, dy = cy - lastY, s = span, prev = lastSpan;
                    boolean pinch = n >= 2 && prev > 0 && s > 0;
                    gl.queueEvent(() -> {
                        sculpt.yaw += dx * 0.008f;
                        sculpt.pitch = Math.max(-1.4f, Math.min(1.4f, sculpt.pitch + dy * 0.008f));
                        if (pinch) sculpt.dist = Math.max(1.8f, Math.min(9f, sculpt.dist * prev / s));
                    });
                    lastSpan = span;
                }
                break;
            case MotionEvent.ACTION_POINTER_UP:
                // بعد رفع إصبع نوقف لحين ترفع الكل، حتى ما تقفز الصورة
                rotating = false;
                break;
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_CANCEL:
                fingers = 0;
                sculpting = rotating = false;
                break;
        }
        lastX = cx;
        lastY = cy;
        return true;
    }

    @Override public void hud(String s) { runOnUiThread(() -> hud.setText(s)); }

    @Override public void results(String s) {
        String full = "\u200F" + Build.MANUFACTURER + " " + Build.MODEL + " (أندرويد " + Build.VERSION.RELEASE + ")\n"
            + "\u200Fإطارات بالثانية، والضربة بالمللي ثانية\n" + s;
        runOnUiThread(() -> {
            detail.setText("الدقة: " + NAMES[1]);
            new AlertDialog.Builder(this).setTitle("نتيجة الفحص — صوّرها ودزها").setMessage(full)
                .setPositiveButton("انسخ", (d, w) -> ((ClipboardManager) getSystemService(CLIPBOARD_SERVICE))
                    .setPrimaryClip(ClipData.newPlainText("bud", full)))
                .setNegativeButton("سد", null).show();
        });
    }

    private Button button(LinearLayout to, String text, View.OnClickListener l) {
        Button b = new Button(this);
        b.setText(text);
        b.setAllCaps(false);
        b.setTextSize(13);
        b.setOnClickListener(l);
        to.addView(b, new LinearLayout.LayoutParams(-1, dp(40)));
        return b;
    }

    private interface Value { void set(int p); }

    private void slider(LinearLayout to, String name, int start, Value v) {
        TextView t = new TextView(this);
        t.setText(name);
        t.setTextColor(Color.LTGRAY);
        t.setTextSize(12);
        to.addView(t);
        SeekBar s = new SeekBar(this);
        s.setProgress(start);
        s.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override public void onProgressChanged(SeekBar b, int p, boolean user) { v.set(p); }
            @Override public void onStartTrackingTouch(SeekBar b) {}
            @Override public void onStopTrackingTouch(SeekBar b) {}
        });
        v.set(start);
        to.addView(s);
    }

    private int dp(int v) { return Math.round(v * getResources().getDisplayMetrics().density); }

    @Override protected void onPause() { super.onPause(); gl.onPause(); }
    @Override protected void onResume() { super.onResume(); gl.onResume(); }
}
