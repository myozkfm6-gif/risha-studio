package com.risha.bud;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Matrix;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;
import android.os.Handler;
import android.os.Looper;
import android.os.ParcelFileDescriptor;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.opengl.GLSurfaceView;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.GridLayout;
import android.widget.HorizontalScrollView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.TextView;
import android.widget.Toast;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Date;
import java.util.Locale;

public final class MainActivity extends Activity implements Viewport.Listener {
    private static final int ACCENT = 0xFF5B8CFF, PANEL = 0xF2171A20, KEY = 0xFF262B34;
    private static final String[] BRUSH = {"رفع", "حاد", "طين", "شرائط", "طبقة", "نفخ", "كتلة", "تجعيد", "قرص",
            "مسك", "مرن", "خطاف", "تنعيم", "تسوية", "كشط", "ملء", "قناع", "ثني", "قماش"};
    private static final String[] TEXTURE = {"بدون", "حبيبات", "خطوط", "مربعات", "ضوضاء"};
    private static final String[] TABS = {"نحت", "قناع", "تحرير", "مجسم", "مشهد", "عرض", "تلوين", "كاميرا", "إضاءة", "منحني", "عظام", "تحريك", "فيزياء", "بناء", "احترافي"};
    private static final String[] MODES = {"صلب", "خامات", "مصير"};
    private static final int[] SWATCH = {0xFFD9402E, 0xFFF28C28, 0xFFF2C744, 0xFF4CAF50, 0xFF2E86DE, 0xFF8E44AD, 0xFFF2C9A5, 0xFF8D5A3B, 0xFFFFFFFF, 0xFF9E9E9E, 0xFF424242, 0xFF101010};
    private static final String[] FALLOFF = {"ناعم", "كروي", "خطي", "حاد", "ثابت"};
    private static final String[] AXIS = {"X", "Y", "Z"};

    GLSurfaceView gl;
    Viewport vp;
    private Gesture lasso;
    TextView status;
    private LinearLayout panel, tabs;
    private int tab;

    // إعدادات الفرشاة (ترتيبها مثل ما تقراها النواة)
    private final float[] set = {0, 0.22f, 0.5f, 0, 0, 1, 0, 0, 1, 1, 0.25f, 0, 0, 0, 0, 0, 0, 0.08f, 0, 0, 0};
    /** 0 نحت، 1 تحديد وجه، 2 منطقة، 3 رأس، 4 حافة، 5 طوبولوجيا، 6 تحريك، 7 تدوير، 8 تكبير */
    private float snapStep, snapGrid = 0.1f;
    private int tool;
    private int regionKind, regionWhat;
    private float flatAngle = 0.1f, editAmount = 0.2f, voxel = 0.04f;
    private boolean addSelect = true;

    private boolean sculpting, rotating, dragging;
    private float lastX, lastY, lastSpan, downX, downY;
    private int fingers;
    private String exportName;
    private final Button[] tabKeys = new Button[TABS.length];
    private final float[] hsv = {6, 0.79f, 0.85f};
    private boolean follow;
    boolean rendering;
    private Timeline timeline;
    android.widget.ImageView reference;
    private int sheet, source = -1, wave;
    private float gain = 1, pivotX, pivotY;
    private boolean multi, adding, boneTail, restSent, weightsSent;
    private int curveAt;
    private final Handler clock = new Handler(Looper.getMainLooper());
    private Runnable playing;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        vp = new Viewport(this);
        vp.core = Core.open(read(autosave()));
        Core.set(vp.core, set);
        vp.refresh();

        gl = new GLSurfaceView(this);
        gl.setEGLContextClientVersion(3);
        gl.setEGLConfigChooser(8, 8, 8, 8, 24, 0);
        gl.setPreserveEGLContextOnPause(true);
        gl.setRenderer(vp);
        vp.later = () -> gl.postDelayed(gl::requestRender, 600);
        lasso = new Gesture(this);
        gl.setOnTouchListener(this::touch);

        FrameLayout stage = new FrameLayout(this);
        stage.addView(gl);
        reference = new android.widget.ImageView(this);
        reference.setAlpha(0.4f);
        reference.setVisibility(View.GONE);
        stage.addView(reference, new FrameLayout.LayoutParams(-1, -1));
        stage.addView(lasso);
        status = label("", 12, Color.WHITE);
        status.setPadding(dp(8), dp(4), dp(8), dp(4));
        status.setBackgroundColor(0x66000000);
        stage.addView(status, new FrameLayout.LayoutParams(-2, -2, Gravity.TOP | Gravity.LEFT));
        timeline = new Timeline(this, new Timeline.Listener() {
            @Override public void scrub(int f) { command("frame", f); }
            @Override public void moveKey(int channel, float from, float to, Float value) {
                if (value == null) command("key_move", channel, from, to);
                else command("key_move", channel, from, to, value);
            }
            @Override public void pickChannel(int channel) { show(tab); }
        });
        timeline.setVisibility(View.GONE);
        stage.addView(timeline, new FrameLayout.LayoutParams(-1, dp(150), Gravity.BOTTOM));

        LinearLayout top = new LinearLayout(this);
        top.setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
        top.setBackgroundColor(PANEL);
        bar(top, "تراجع", () -> command("undo"));
        bar(top, "إعادة", () -> command("redo"));
        bar(top, "السجل", this::showHistory);
        bar(top, "حفظ نسخة", this::saveVersion);
        bar(top, "النسخ", this::showVersions);
        bar(top, "مشروع جديد", this::newProject);
        bar(top, "استيراد", this::pickImport);
        bar(top, "تصدير", this::pickExport);
        bar(top, "إخفاء القوائم", () -> {
            View side = (View) panel.getParent().getParent();
            side.setVisibility(side.getVisibility() == View.VISIBLE ? View.GONE : View.VISIBLE);
        });
        HorizontalScrollView topScroll = new HorizontalScrollView(this);
        topScroll.setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
        topScroll.addView(top);

        tabs = new LinearLayout(this);
        tabs.setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
        tabs.setOrientation(LinearLayout.VERTICAL);
        LinearLayout row = null;
        for (int i = 0; i < TABS.length; i++) {
            final int k = i;
            if (i % 8 == 0) {
                row = new LinearLayout(this);
                row.setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
                tabs.addView(row);
            }
            Button t = key(TABS[i], v -> show(k));
            t.setTextSize(9);
            t.setIncludeFontPadding(false);
            t.setMaxLines(1);
            t.setPadding(0, dp(2), 0, dp(1));
            t.setCompoundDrawables(null, Icons.of(TABS[i], dp(14)), null, null);
            t.setCompoundDrawablePadding(0);
            row.addView(t, new LinearLayout.LayoutParams(0, dp(34), 1));
            tabKeys[i] = t;
        }
        // الصف الأخير ناقص تبويب: فراغ حتى يبقى العرض متساوي
        for (int i = TABS.length; i % 8 != 0; i++) row.addView(new View(this), new LinearLayout.LayoutParams(0, 1, 1));
        panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
        panel.setPadding(dp(6), dp(4), dp(6), dp(20));
        ScrollView scroll = new ScrollView(this);
        scroll.addView(panel);
        LinearLayout side = new LinearLayout(this);
        side.setOrientation(LinearLayout.VERTICAL);
        side.setBackgroundColor(PANEL);
        side.addView(tabs);
        side.addView(scroll);

        LinearLayout body = new LinearLayout(this);
        body.setLayoutDirection(View.LAYOUT_DIRECTION_LTR);
        body.addView(stage, new LinearLayout.LayoutParams(0, -1, 1));
        body.addView(side, new LinearLayout.LayoutParams(dp(226), -1));
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.addView(topScroll, new LinearLayout.LayoutParams(-1, dp(36)));
        root.addView(body, new LinearLayout.LayoutParams(-1, 0, 1));
        setContentView(root);
        show(0);
    }

    // ───────────── اللمس ─────────────

    private boolean touch(View v, MotionEvent e) {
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
                sculpting = rotating = dragging = false;
                downX = x;
                downY = y;
                if (tool == 9 || tool == 10) {
                    int target = tool - 9;
                    gl.queueEvent(() -> {
                        boolean hit = vp.paint(x, y, true, target);
                        runOnUiThread(() -> { if (fingers == 1) { sculpting = hit; rotating = !hit; } });
                    });
                } else if (tool >= 16) {
                    int target = tool - 14;
                    gl.queueEvent(() -> {
                        boolean hit = vp.paint(x, y, true, target);
                        runOnUiThread(() -> { if (fingers == 1) { sculpting = hit; rotating = !hit; } });
                    });
                } else if (tool >= 12) {
                    int current = tool;
                    boolean add = multi;
                    gl.queueEvent(() -> {
                        float[] b = vp.pickBone(x, y, dp(28));
                        if (b != null) {
                            Core.command(vp.core, "bone_pick", new float[]{b[0], add ? 1 : 0});
                            vp.refresh();
                        }
                        runOnUiThread(() -> {
                            if (b == null) rotating = true;
                            else if (current != 12) {
                                dragging = true;
                                boneTail = b[1] > 0.5f;
                                pivotX = b[2];
                                pivotY = b[3];
                            }
                        });
                    });
                } else if (tool == 11) {
                    gl.queueEvent(() -> {
                        int p = vp.curvePoint(x, y, dp(32));
                        runOnUiThread(() -> {
                            if (p >= 0) { curveAt = p; dragging = true; show(tab); }
                            else rotating = true;
                        });
                    });
                } else if (tool >= 6) {
                    lasso.held = lasso.hit(x, y, dp(30));
                    lasso.dragX = lasso.dragY = 0;
                    rotating = lasso.held < 0;
                } else if (tool == 2) {
                    lasso.kind = regionKind;
                    lasso.points.clear();
                    lasso.points.add(new float[]{x, y});
                } else if (tool == 0) {
                    float pressure = e.getPressure(), tilt = e.getAxisValue(MotionEvent.AXIS_TILT);
                    gl.queueEvent(() -> {
                        boolean hit = vp.stroke(0, x, y, pressure, tilt);
                        runOnUiThread(() -> { if (fingers == 1) { sculpting = hit; rotating = !hit; } });
                    });
                } else {
                    rotating = true;
                }
                break;
            case MotionEvent.ACTION_POINTER_DOWN:
                fingers = 2;
                if (sculpting && tool == 0) gl.queueEvent(() -> vp.stroke(2, 0, 0, 0, 0));
                sculpting = dragging = false;
                lasso.held = -1;
                rotating = true;
                lasso.points.clear();
                lasso.invalidate();
                lastSpan = span;
                break;
            case MotionEvent.ACTION_MOVE:
                if (lasso.held >= 0 && fingers == 1) {
                    lasso.dragX = x - downX;
                    lasso.dragY = y - downY;
                    lasso.invalidate();
                } else if (tool == 2 && fingers == 1 && !lasso.points.isEmpty()) {
                    lasso.points.add(new float[]{x, y});
                    lasso.invalidate();
                } else if (sculpting && fingers == 1 && (tool == 9 || tool == 10)) {
                    int target = tool - 9;
                    gl.queueEvent(() -> vp.paint(x, y, false, target));
                } else if (sculpting && fingers == 1 && tool >= 16) {
                    int target = tool - 14;
                    gl.queueEvent(() -> vp.paint(x, y, false, target));
                } else if (dragging && fingers == 1 && tool >= 13) {
                    dragBone(x, y);
                } else if (sculpting && fingers == 1) {
                    float pressure = e.getPressure(), tilt = e.getAxisValue(MotionEvent.AXIS_TILT);
                    gl.queueEvent(() -> vp.stroke(1, x, y, pressure, tilt));
                } else if (rotating) {
                    float dx = cx - lastX, dy = cy - lastY, s = span, prev = lastSpan;
                    boolean two = n >= 2;
                    gl.queueEvent(() -> {
                        if (two) {
                            float k = vp.dist * 0.63f / vp.height;
                            vp.panX += dx * k;
                            vp.panY -= dy * k;
                            if (prev > 0 && s > 0) vp.dist = Math.max(1.2f, Math.min(20f, vp.dist * prev / s));
                        } else {
                            vp.yaw += dx * 0.008f;
                            vp.pitch = Math.max(-1.55f, Math.min(1.55f, vp.pitch + dy * 0.008f));
                        }
                    });
                    lastSpan = span;
                }
                break;
            case MotionEvent.ACTION_POINTER_UP:
                rotating = false;
                break;
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_CANCEL:
                boolean turned = rotating;
                if (dragging && tool == 11) {
                    float dx = x - downX, dy = y - downY;
                    int point = curveAt;
                    gl.queueEvent(() -> {
                        float[] d = vp.dragWorld(dx, dy);
                        Core.command(vp.core, "curve_point_move", new float[]{point, d[0], d[1], d[2]});
                        vp.refresh();
                    });
                } else if (sculpting && (tool == 9 || tool == 10 || tool >= 16)) gl.queueEvent(vp::refresh);
                else if (sculpting) gl.queueEvent(() -> { vp.stroke(2, 0, 0, 0, 0); vp.refresh(); });
                else if (lasso.held >= 0) applyHandle();
                else if (tool >= 3 && tool <= 5 && fingers == 1 && Math.hypot(x - downX, y - downY) < dp(8)) {
                    int mode = tool - 3;
                    boolean add = addSelect;
                    gl.queueEvent(() -> {
                        Core.pickPoint(vp.core, vp.ray(x, y), mode, add);
                        vp.refresh();
                    });
                }
                else if (tool == 2 && fingers == 1 && lasso.points.size() > 1) applyRegion();
                else if (tool == 1 && fingers == 1 && Math.hypot(x - downX, y - downY) < dp(8)) {
                    boolean add = addSelect;
                    float angle = flatAngle;
                    gl.queueEvent(() -> {
                        Core.pick(vp.core, vp.ray(x, y), add, angle);
                        vp.refresh();
                    });
                }
                if (follow && turned) gl.queueEvent(() -> {
                    Core.command(vp.core, "cam_view", vp.eyeTarget());
                    vp.refresh();
                });
                fingers = 0;
                sculpting = rotating = dragging = false;
                break;
        }
        lastX = cx;
        lastY = cy;
        return true;
    }

    /** نطبق سحب المقبض مرة وحدة من يرفع الإصبع (خطوة تراجع وحدة) */
    private void applyHandle() {
        float[] h = lasso.handles;
        int axis = lasso.held;
        float dx = lasso.dragX, dy = lasso.dragY;
        lasso.held = -1;
        lasso.invalidate();
        if (h == null || Math.hypot(dx, dy) < dp(4)) return;
        float ax = h[2 + axis * 2] - h[0], ay = h[3 + axis * 2] - h[1];
        float len = Math.max(dp(24), (float) Math.hypot(ax, ay));
        float along = (dx * ax + dy * ay) / len;
        if (tool == 6) command("obj_move", axis, along / len * Viewport.ARM, snapStep);
        else if (tool == 7) command("obj_rotate", axis, (dx - dy) * 0.008f);
        else command("obj_scale", axis, Math.max(0.1f, 1 + along / len));
    }

    private void applyRegion() {
        float[] pts = lasso.flat();
        int kind = regionKind, what = regionWhat;
        lasso.points.clear();
        lasso.invalidate();
        gl.queueEvent(() -> {
            vp.camera();
            Core.region(vp.core, kind, pts, vp.mvp, vp.width, vp.height, what);
            vp.refresh();
        });
    }

    // ───────────── الأوامر ─────────────

    void command(String name, float... args) {
        gl.queueEvent(() -> {
            boolean ok = Core.command(vp.core, name, args);
            vp.refresh();
            runOnUiThread(() -> {
                if (!ok) toast("ما انطبق الأمر");
                if (tab > 0) show(tab);
            });
        });
    }

    private void apply() {
        float[] copy = set.clone();
        gl.queueEvent(() -> Core.set(vp.core, copy));
    }

    // ───────────── اللوحة الجانبية ─────────────

    void show(int which) {
        if (which != tab) tool = 0;
        tab = which;
        for (int i = 0; i < tabKeys.length; i++) paint(tabKeys[i], i == which);
        panel.removeAllViews();
        handles();
        switch (which) {
            case 0: sculptTab(); break;
            case 1: maskTab(); break;
            case 2: editTab(); break;
            case 3: objectTab(); break;
            case 4: sceneTab(); break;
            case 5: viewTab(); break;
            case 6: paintTab(); break;
            case 7: cameraTab(); break;
            case 8: lightTab(); break;
            case 9: curveTab(); break;
            case 10: boneTab(); break;
            case 11: animTab(); break;
            case 12: physicsTab(); break;
            default:
        }
        Extras.show(this, which);
        sync();
        boolean marks = which == 8 || which == 9;
        gl.queueEvent(() -> vp.marks = marks);
    }

    private void handles() {
        boolean on = tool >= 6 && tool <= 8;
        gl.queueEvent(() -> vp.handles = on);
    }

    private Button toolButton(String text, int which) {
        Button b = button(text, () -> { tool = tool == which ? 0 : which; show(tab); });
        paint(b, tool == which);
        return b;
    }

    private void sculptTab() {
        GridLayout g = grid(3);
        for (int i = 0; i < BRUSH.length; i++) {
            final int k = i;
            Button b = cell(g, BRUSH[i], 3, v -> { set[0] = k; apply(); show(0); });
            paint(b, (int) set[0] == i);
        }
        slider("حجم الفرشاة", 1, 0.03f, 1.0f);
        slider("القوة", 2, 0.02f, 1f);
        choice("التناقص", FALLOFF, 3);
        toggle("عكس (حفر)", 4);
        choice("نسيج الفرشاة", TEXTURE, 16);
        if (set[16] > 0) slider("حجم النسيج", 17, 0.02f, 0.5f);
        title("القلم");
        toggle("الضغط يغير الحجم", 18);
        toggle("الضغط يغير القوة", 19);
        toggle("الميل يخفف القوة", 20);
        title("التناظر");
        GridLayout s = grid(3);
        for (int i = 0; i < 3; i++) {
            final int k = 5 + i;
            Button b = cell(s, AXIS[i], 3, v -> { set[k] = 1 - set[k]; apply(); show(0); });
            paint(b, set[k] > 0.5f);
        }
        slider("تناظر دائري (العدد)", 8, 1, 16);
        choice("محور الدائري", AXIS, 9);
        slider("تباعد الضربات", 10, 0.05f, 1f);
        slider("عشوائية المكان", 11, 0, 0.6f);
        title("حصر التأثير");
        toggle("المتصل بس", 12);
        toggle("مجموعة الأوجه بس", 13);
        slider("التجاويف (−بروزات / +تجاويف)", 14, -1, 1);
        title("تفاصيل ديناميكية");
        button(set[15] > 0 ? "شغالة — اطفيها" : "طافية — شغلها", () -> { set[15] = set[15] > 0 ? 0 : 0.04f; apply(); show(0); });
        if (set[15] > 0) slider("حجم التفصيل (أصغر = أدق)", 15, 0.015f, 0.12f);
    }

    private void maskTab() {
        title("ارسم قناع بالفرشاة");
        button((int) set[0] == 16 && tool == 0 ? "✓ فرشاة القناع" : "فرشاة القناع", () -> { tool = 0; set[0] = 16; apply(); show(1); });
        toggle("مسح بدل رسم", 4);
        title("قناع بمنطقة (اسحب على الشاشة)");
        region("مستطيل", 0, 0);
        region("تحديد حر", 1, 0);
        region("خط", 2, 0);
        region("مسح بمستطيل", 0, 1);
        if (tool == 2) button("إلغاء التحديد بالمنطقة", () -> { tool = 0; show(1); });
        title("أدوات القناع");
        GridLayout g = grid(2);
        commandCell(g, "مسح الكل", "mask_clear");
        commandCell(g, "عكس", "mask_invert");
        commandCell(g, "توسيع", "mask_expand");
        commandCell(g, "تقليص", "mask_contract");
        commandCell(g, "تنعيم", "mask_smooth");
        commandCell(g, "استخراج", "mask_extract", 0.05f);
        commandCell(g, "قص", "mask_slice");
        commandCell(g, "مجموعة أوجه", "faceset_from_mask");
        region("مجموعة أوجه بمستطيل", 0, 2);
        title("الارتكاز (تحريك غير المقنّع)");
        GridLayout p = grid(3);
        for (int i = 0; i < 3; i++) {
            commandCell(p, "لف " + AXIS[i] + " +", "pose", i, 0.25f, 1f);
            commandCell(p, "لف " + AXIS[i] + " −", "pose", i, -0.25f, 1f);
        }
        commandCell(p, "كبّر", "pose", 0, 0, 1.15f);
        commandCell(p, "صغّر", "pose", 0, 0, 0.87f);
    }

    private void editTab() {
        title("تحديد أوجه");
        button(tool == 1 ? "✓ اضغط على المجسم" : "تحديد بالضغط", () -> { tool = 1; show(2); });
        region("تحديد بمستطيل", 0, 3);
        region("تحديد حر", 1, 3);
        button(addSelect ? "يضيف للتحديد" : "تحديد جديد كل مرة", () -> { addSelect = !addSelect; show(2); });
        free("زاوية التوسيع", flatAngle, 0.02f, 1.4f, v -> flatAngle = v);
        commandButton("إلغاء التحديد", "select_clear");
        free("مقدار العملية", editAmount, 0.02f, 0.8f, v -> editAmount = v);
        GridLayout g = grid(2);
        amountCell(g, "سحب", "extrude");
        amountCell(g, "سحب بالعمودي", "extrude_normals");
        amountCell(g, "إدخال", "inset");
        amountCell(g, "نفخ", "shrink_fatten");
        amountCell(g, "حلقة قطع", "loop_cut");
        title("تحريك المحدد (ويا الجوار)");
        GridLayout m = grid(3);
        for (int i = 0; i < 3; i++) {
            for (int sign = 1; sign >= -1; sign -= 2) {
                final int axis = i, k = sign;
                cell(m, AXIS[i] + (sign > 0 ? " +" : " −"), 3, v -> {
                    float[] d = {0, 0, 0, editAmount * 2};
                    d[axis] = k * editAmount;
                    command(tool == 3 || tool == 4 ? "move_picked" : "move", d);
                });
            }
        }
        commandButton("فصل المحدد لمجسم", "separate");
        commandButton("حذف الأوجه المحددة", "delete_faces");
        title("رؤوس وحواف (اضغط على المجسم)");
        toolButton("تحديد رأس", 3);
        toolButton("تحديد حافة", 4);
        commandButton("وجه جديد من 3 أو 4 رؤوس", "make_face");
        free("خطوة الشبكة", snapGrid, 0.02f, 0.5f, v -> snapGrid = v);
        button("محاذاة المحدد للشبكة", () -> command("snap", snapGrid));
        title("كل المجسم");
        GridLayout a = grid(3);
        for (int i = 0; i < 3; i++) commandCell(a, "قطع " + AXIS[i], "bisect", i, 0, 1);
        commandButton("شطف الحواف الحادة", "bevel", 0.08f);
    }

    private void objectTab() {
        title("وضع المجسم (اسحب المقبض الملون)");
        toolButton("تحريك المجسم", 6);
        toolButton("تدوير المجسم", 7);
        toolButton("تكبير المجسم", 8);
        button(snapStep > 0 ? "المحاذاة شغالة" : "المحاذاة طافية", () -> { snapStep = snapStep > 0 ? 0 : snapGrid; show(3); });
        title("دقة متعددة");
        GridLayout r = grid(2);
        commandCell(r, "مستوى أعلى", "multires_up");
        commandCell(r, "مستوى أوطى", "multires_down");
        title("أوجه رباعية");
        commandButton("دمج المثلثات لرباعية", "quads");
        button("شبكة رباعية جديدة", () -> command("quad_remesh", voxel));
        title("إعادة طوبولوجيا (4 ضغطات = وجه)");
        toolButton("ارسم على المجسم", 5);
        GridLayout t = grid(2);
        commandCell(t, "خلص وضيفه", "retopo_finish");
        commandCell(t, "من جديد", "retopo_new");
        title("إعادة بناء الشبكة");
        free("حجم الخلية (أصغر = أدق)", voxel, 0.015f, 0.12f, v -> voxel = v);
        button("إعادة بناء", () -> command("remesh", voxel));
        GridLayout g = grid(2);
        commandCell(g, "تقسيم ناعم", "subdivide", 1);
        commandCell(g, "تقسيم مستوي", "subdivide", 0);
        commandCell(g, "تقليل للنصف", "decimate", 0.5f);
        commandCell(g, "تقليل للربع", "decimate", 0.25f);
        commandCell(g, "دمج القريب", "merge", 0.01f);
        commandCell(g, "سد الفتحات", "fill_holes");
        commandCell(g, "سماكة", "solidify", 0.05f);
        commandCell(g, "فصل الأجزاء", "separate_loose");
        commandCell(g, "تظليل موزون", "weighted_normals");
        title("معدّلات");
        GridLayout m = grid(3);
        for (int i = 0; i < 3; i++) commandCell(m, "مرآة " + AXIS[i], "mirror", i);
        for (int i = 0; i < 3; i++) commandCell(m, "تكرار " + AXIS[i], "array", 3, i, 2.3f);
        for (int i = 0; i < 3; i++) commandCell(m, "ثني " + AXIS[i], "bend", i, 1, 0.6f);
        for (int i = 0; i < 3; i++) commandCell(m, "لف " + AXIS[i], "twist", i, 0.8f);
        title("مرشحات (تحترم القناع)");
        GridLayout f = grid(2);
        String[] names = {"تنعيم", "نفخ", "حدة", "خشونة", "ترتيب", "تكبير", "تكوير", "تدوير X", "تدوير Y", "تدوير Z"};
        for (int i = 0; i < names.length; i++) commandCell(f, names[i], "filter", i, i == 5 ? 0.15f : 0.4f);
        commandCell(f, "انفخ سالب", "filter", 1, -0.4f);
        commandCell(f, "قماش ينزل", "cloth_filter", 0.05f);
    }

    private void sceneTab() {
        GridLayout g = grid(2);
        commandCell(g, "+ كرة", "add_sphere", 65);
        commandCell(g, "+ مكعب", "add_cube", 24);
        commandCell(g, "نسخ", "duplicate");
        commandCell(g, "حذف", "delete");
        commandCell(g, "إخفاء/إظهار", "visible");
        commandCell(g, "عزل", "local");
        commandCell(g, "رجّع المحذوف", "restore");
        commandCell(g, "نقل لمجموعة", "collection_next");
        commandCell(g, "طي المجموعة", "collection_toggle");
        title("المجسمات");
        gl.queueEvent(() -> {
            ArrayList<Viewport.Obj> list = new ArrayList<>(vp.objects);
            int active = vp.active;
            runOnUiThread(() -> {
                if (tab != 4) return;
                String group = null;
                for (int i = 0; i < list.size(); i++) {
                    Viewport.Obj o = list.get(i);
                    if (!o.collection.equals(group)) {
                        group = o.collection;
                        title("▸ " + group);
                    }
                    Button b = button((o.visible ? "" : "(مخفي) ") + o.name + " — " + o.tris, () -> select(o.id));
                    paint(b, i == active);
                }
                if (list.size() > 1) {
                    title("دمج النشط ويا…");
                    for (int i = 0; i < list.size(); i++) {
                        if (i == active) continue;
                        Viewport.Obj o = list.get(i);
                        title(o.name);
                        GridLayout m = grid(2);
                        commandCell(m, "اتحاد", "union", o.id, voxel);
                        commandCell(m, "طرح", "difference", o.id, voxel);
                        commandCell(m, "تقاطع", "intersect", o.id, voxel);
                        commandCell(m, "ضم", "join", o.id);
                    }
                }
            });
        });
    }

    private void select(int id) {
        gl.queueEvent(() -> {
            Core.command(vp.core, "activate", new float[]{id});
            vp.refresh();
            runOnUiThread(() -> show(4));
        });
    }

    private void view(Runnable change) {
        gl.queueEvent(() -> {
            change.run();
            runOnUiThread(() -> { show(tab); lasso.invalidate(); });
        });
    }

    private void viewTab() {
        title("طريقة العرض");
        GridLayout modes = grid(3);
        for (int i = 0; i < 3; i++) {
            final int k = i;
            paint(cell(modes, MODES[i], 3, v -> view(() -> vp.mode = k)), vp.mode == i);
        }
        Button four = button("عرض رباعي", () -> { lasso.quadLines = !vp.quad; view(() -> vp.quad = !vp.quad); });
        paint(four, vp.quad);
        GridLayout f = grid(2);
        cell(f, "وسّط المجسم", 2, v -> gl.queueEvent(() -> vp.frameObjects(false)));
        cell(f, "وسّط الكل", 2, v -> gl.queueEvent(() -> vp.frameObjects(true)));
        flag("عرض سلكي", vp.wire, () -> vp.wire = !vp.wire);
        flag("أشعة سينية", vp.xray, () -> vp.xray = !vp.xray);
        flag("شبكة الأرض", vp.grid, () -> vp.grid = !vp.grid);
        flag("منظور متوازي", vp.ortho, () -> vp.ortho = !vp.ortho);
        flag("لمعة الطين", vp.matcap, () -> vp.matcap = !vp.matcap);
        title("الزوايا");
        GridLayout g = grid(2);
        angle(g, "أمام", 0, 0);
        angle(g, "خلف", (float) Math.PI, 0);
        angle(g, "يمين", (float) -Math.PI / 2, 0);
        angle(g, "يسار", (float) Math.PI / 2, 0);
        angle(g, "فوق", 0, 1.55f);
        angle(g, "تحت", 0, -1.55f);
        button("رجّع العرض", () -> gl.queueEvent(() -> { vp.panX = vp.panY = 0; vp.dist = 4; vp.pivot[0] = vp.pivot[1] = vp.pivot[2] = 0; }));
    }

    // ───────────── التلوين ─────────────

    /** مزلاج ينطبق من ترفع إصبعك (خطوة تراجع وحدة) */
    void commit(String name, float now, float min, float max, Value value) {
        TextView t = label(String.format(Locale.US, "%s: %.2f", name, now), 11, Color.LTGRAY);
        panel.addView(t);
        SeekBar s = new SeekBar(this);
        s.setMax(400);
        s.setProgress(Math.round((now - min) / (max - min) * 400));
        s.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            float v = now;
            @Override public void onProgressChanged(SeekBar b, int p, boolean user) {
                v = min + (max - min) * p / 400f;
                t.setText(String.format(Locale.US, "%s: %.2f", name, v));
            }
            @Override public void onStartTrackingTouch(SeekBar b) {}
            @Override public void onStopTrackingTouch(SeekBar b) { value.set(v); }
        });
        panel.addView(s);
    }

    private void flip(String name, boolean on, String command, float key) {
        paint(button(name, () -> command(command, key, on ? 0 : 1)), on);
    }

    private void useColor() {
        int c = Color.HSVToColor(hsv);
        command("color", Color.red(c) / 255f, Color.green(c) / 255f, Color.blue(c) / 255f);
    }

    private void colorPicker() {
        float[] st = vp.state;
        View sample = new View(this);
        sample.setBackgroundColor(Color.rgb(Math.round(st[2] * 255), Math.round(st[3] * 255), Math.round(st[4] * 255)));
        panel.addView(sample, new LinearLayout.LayoutParams(-1, dp(22)));
        GridLayout g = grid(6);
        for (int c : SWATCH) {
            Button b = cell(g, "", 6, v -> { Color.colorToHSV(c, hsv); useColor(); });
            b.setBackgroundColor(c);
        }
        commit("الصبغة", hsv[0], 0, 359, v -> { hsv[0] = v; useColor(); });
        commit("الإشباع", hsv[1], 0, 1, v -> { hsv[1] = v; useColor(); });
        commit("الإضاءة", hsv[2], 0, 1, v -> { hsv[2] = v; useColor(); });
    }

    private void paintTool(String name, int which) {
        paint(button(name, () -> {
            tool = tool == which ? 0 : which;
            gl.queueEvent(() -> { if (vp.mode == 0) vp.mode = 1; });
            show(tab);
        }), tool == which);
    }

    private void paintTab() {
        float[] st = vp.state;
        title("اللون");
        colorPicker();
        title("تلوين بالإصبع");
        paintTool("على الرؤوس", 9);
        paintTool("على الصورة", 10);
        slider("حجم الفرشاة", 1, 0.03f, 1.0f);
        slider("القوة", 2, 0.02f, 1f);
        GridLayout f = grid(2);
        commandCell(f, "عبّي اللون", "color_fill");
        commandCell(f, "امسح الألوان", "color_clear");
        title("صورة المجسم");
        commandButton("صورة جديدة بهذا اللون", "texture_new");
        button("استيراد صورة", () -> startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE).setType("image/*"), 5));
        commandButton("احذف الصورة", "texture_remove");
        title("فرد UV");
        commandButton("فرد ذكي", "smart_uv");
        commandButton("فرد حسب الدرزات", "unwrap");
        GridLayout u = grid(2);
        commandCell(u, "علّم درز", "seam_mark");
        commandCell(u, "امسح الدرز", "seam_clear");
        title("خانات الخامة");
        GridLayout m = grid(4);
        int slots = Math.max(1, (int) st[1]);
        for (int i = 0; i < slots; i++) {
            final int k = i;
            paint(cell(m, String.valueOf(i + 1), 4, v -> command("slot", k)), (int) st[0] == i);
        }
        cell(m, "+", 4, v -> command("material_add"));
        commandButton("أسند للمحدد (أو الكل)", "material_assign");
        title("خاصية الخامة (اللون من فوق)");
        GridLayout c = grid(2);
        String[] keys = {"لون الأساس", "لون الإشعاع", "تدرج: ظل", "تدرج: وسط", "تدرج: ضوء", "لون المزج"};
        for (int i = 0; i < keys.length; i++) commandCell(c, keys[i], "material_color", i);
        int at = 11;
        commit("قوة الإشعاع", st[at + 18], 0, 3, v -> command("material_set", 18, v));
        commit("درجات كرتونية (0 = ناعم)", st[at + 19], 0, 6, v -> command("material_set", 19, Math.round(v)));
        flip("تدرج لوني شغال", st[at + 20] > 0.5f, "material_set", 20);
        commit("وسط التدرج", st[at + 21], 0.05f, 0.95f, v -> command("material_set", 21, v));
        commit("تغيير الصبغة", st[at + 22], -0.5f, 0.5f, v -> command("material_set", 22, v));
        commit("الإشباع", st[at + 23], 0, 2, v -> command("material_set", 23, v));
        commit("السطوع", st[at + 24], 0, 2, v -> command("material_set", 24, v));
        commit("نسبة المزج", st[at + 25], 0, 1, v -> command("material_set", 25, v));
    }

    // ───────────── الكاميرا والخط الزمني ─────────────

    private void pair(GridLayout g, String name, int kind, float amount) {
        commandCell(g, name + " −", "cam_rig", kind, -amount);
        commandCell(g, name + " +", "cam_rig", kind, amount);
    }

    private void stop() {
        if (playing == null) return;
        clock.removeCallbacks(playing);
        playing = null;
        gl.queueEvent(() -> {
            vp.playing = false;
            Core.command(vp.core, "frame", new float[]{vp.frame});
            vp.refresh();
            runOnUiThread(() -> show(tab));
        });
    }

    private void play() {
        if (playing != null) { stop(); return; }
        int end = (int) vp.state[8];
        playing = new Runnable() {
            @Override public void run() {
                JSONArray range = rig().optJSONArray("range");
                int lo = 0, hi = end;
                if (range != null && range.optDouble(1) > range.optDouble(0)) {
                    lo = (int) range.optDouble(0);
                    hi = (int) range.optDouble(1);
                }
                int from = lo, to = hi;
                gl.queueEvent(() -> {
                    vp.playing = true;
                    vp.frame = vp.frame >= to || vp.frame < from ? from : vp.frame + 1;
                    Core.command(vp.core, "frame", new float[]{vp.frame});
                    vp.refresh();
                });
                clock.postDelayed(this, 42);
            }
        };
        clock.post(playing);
        show(tab);
    }

    private void cameraTab() {
        float[] st = vp.state;
        Button see = button("منظور الكاميرا", () -> view(() -> vp.through = !vp.through));
        paint(see, vp.through);
        lasso.dim = true;
        Button lock = button("الكاميرا تتبع العرض", () -> { follow = !follow; if (follow) gl.queueEvent(() -> vp.through = false); show(tab); });
        paint(lock, follow);
        button("خلي الكاميرا مكان العرض", () -> gl.queueEvent(() -> {
            Core.command(vp.core, "cam_view", vp.eyeTarget());
            vp.refresh();
        }));
        GridLayout guides = grid(2);
        paint(cell(guides, "قاعدة الثلث", 2, v -> { lasso.thirds = !lasso.thirds; lasso.invalidate(); show(tab); }), lasso.thirds);
        paint(cell(guides, "خطوط التكوين", 2, v -> { lasso.cross = !lasso.cross; lasso.invalidate(); show(tab); }), lasso.cross);
        title("الخط الزمني — إطار " + (int) st[7] + " من " + (int) st[8]);
        commit("الإطار", st[7], 0, st[8], v -> command("frame", Math.round(v)));
        commit("طول المشهد", st[8], 1, 480, v -> command("frame_end", Math.round(v)));
        button(playing != null ? "وقّف" : "شغّل", this::play);
        GridLayout t = grid(2);
        commandCell(t, "مفتاح كاميرا", "cam_key");
        commandCell(t, "امسح المفتاح", "cam_key_delete");
        commandCell(t, "علامة تبديل", "marker_set");
        commandCell(t, "امسح العلامة", "marker_delete");
        title("مفاتيح: " + (int) st[65] + " • علامات: " + (int) st[66]);
        title("الكاميرات");
        GridLayout c = grid(4);
        for (int i = 0; i < (int) st[6]; i++) {
            final int k = i;
            paint(cell(c, String.valueOf(i + 1), 4, v -> command("cam_pick", k)), (int) st[5] == i);
        }
        cell(c, "+", 4, v -> command("cam_add"));
        commandButton("احذف الكاميرا", "cam_remove");
        title("العدسة");
        commit("البعد البؤري (ملم)", st[37], 12, 200, v -> command("cam_set", 0, v));
        flip("منظور متوازي", st[38] > 0.5f, "cam_set", 1);
        commit("مقياس المتوازي", st[39], 0.5f, 10, v -> command("cam_set", 2, v));
        flip("عمق الميدان (يبين بالمصير)", st[40] > 0.5f, "cam_set", 3);
        commit("فتحة العدسة", st[41], 0, 2, v -> command("cam_set", 4, v));
        GridLayout l = grid(2);
        commandCell(l, "ركز على النشط", "cam_link", 0, 1);
        commandCell(l, "فك التركيز", "cam_link", 0, 0);
        commandCell(l, "تتبع النشط", "cam_link", 1, 1);
        commandCell(l, "فك التتبع", "cam_link", 1, 0);
        title("مسار (المنحني النشط)");
        GridLayout p = grid(2);
        commandCell(p, "امشي عليه", "cam_link", 2, 1);
        commandCell(p, "فك المسار", "cam_link", 2, 0);
        commandButton("مشّيها من البداية للنهاية", "cam_follow_keys");
        commit("مكانها على المسار", st[44], 0, 1, v -> command("cam_set", 7, v));
        title("اهتزاز");
        commit("قوة الاهتزاز", st[42], 0, 0.2f, v -> command("cam_set", 5, v));
        commit("سرعة الاهتزاز", st[43], 0.1f, 6, v -> command("cam_set", 6, v));
        title("حركات");
        GridLayout r = grid(2);
        pair(r, "دولي", 0, 0.3f);
        pair(r, "جانبي", 1, 0.2f);
        pair(r, "رافعة", 2, 0.2f);
        pair(r, "استدارة", 3, 0.12f);
        pair(r, "إمالة", 4, 0.1f);
        pair(r, "ميلان", 5, 0.1f);
    }

    // ───────────── الإضاءة والتصيير ─────────────

    private void lightTab() {
        float[] st = vp.state;
        button("وضع المصير", () -> view(() -> vp.mode = 2));
        title("أضف ضوء");
        GridLayout a = grid(2);
        String[] kinds = {"شمس", "نقطة", "موجه", "مساحة"};
        for (int i = 0; i < 4; i++) commandCell(a, kinds[i], "light_add", i);
        title("الأضواء (النقاط الصفرة)");
        GridLayout l = grid(4);
        for (int i = 0; i < (int) st[10]; i++) {
            final int k = i;
            paint(cell(l, String.valueOf(i + 1), 4, v -> command("light_pick", k)), (int) st[9] == i);
        }
        if (st[10] > 0) {
            commit("القوة", st[45], 0, 30, v -> command("light_set", 0, v));
            commit("نصف القطر", st[46], 0.01f, 3, v -> command("light_set", 1, v));
            commit("زاوية الموجه", st[47], 0.05f, 1.5f, v -> command("light_set", 2, v));
            flip("يرمي ظل", st[48] > 0.5f, "light_set", 3);
            GridLayout m = grid(3);
            for (int i = 0; i < 3; i++) {
                commandCell(m, AXIS[i] + " +", "light_move", i, 0.4f);
            }
            for (int i = 0; i < 3; i++) {
                commandCell(m, AXIS[i] + " −", "light_move", i, -0.4f);
            }
            commandButton("احذف الضوء", "light_remove");
        }
        title("اللون");
        colorPicker();
        commandButton("لوّن الضوء المختار", "light_color");
        commandButton("لوّن العالم", "world_color");
        commit("إضاءة العالم", st[56], 0, 4, v -> command("render_set", 7, v));
        title("التصيير");
        flip("ظلال محيطة", st[49] > 0.5f, "render_set", 0);
        flip("ظل التماس", st[50] > 0.5f, "render_set", 1);
        flip("خرائط الظل", st[51] > 0.5f, "render_set", 2);
        commit("نعومة الظل", st[52], 0, 4, v -> command("render_set", 3, v));
        commit("ضبابية الحركة (عينات)", st[53], 1, 16, v -> command("render_set", 4, Math.round(v)));
        flip("خلفية شفافة (للصورة)", st[54] > 0.5f, "render_set", 5);
        flip("خطوط رسم", st[55] > 0.5f, "render_set", 6);
        title("قياس الناتج");
        GridLayout size = grid(2);
        String[] sizes = {"720 عرضي", "1080 عرضي", "720 طولي", "مربع", "480"};
        for (int i = 0; i < sizes.length; i++) commandCell(size, sizes[i], "render_set", 8, i);
        button("صيّر صورة PNG", () -> create("image/png", "bud.png", 3));
        button("صيّر فيديو MP4", () -> create("video/mp4", "bud.mp4", 4));
    }

    void create(String type, String name, int request) {
        stop();
        startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
            .setType(type).putExtra(Intent.EXTRA_TITLE, name), request);
    }

    private void curveTab() {
        float[] st = vp.state;
        int points = (int) st[67];
        GridLayout g = grid(2);
        commandCell(g, "+ بيزيه", "add_curve", 1);
        commandCell(g, "+ مسار", "add_curve", 0);
        if (points == 0) {
            title("اختار منحني من «مشهد» أو ضيف واحد");
            return;
        }
        curveAt = Math.min(curveAt, points - 1);
        paint(button("اسحب النقاط بإصبعك", () -> { tool = tool == 11 ? 0 : 11; show(tab); }), tool == 11);
        title("النقطة " + (curveAt + 1) + " من " + points);
        GridLayout p = grid(2);
        cell(p, "السابقة", 2, v -> { curveAt = (curveAt + points - 1) % points; show(tab); });
        cell(p, "التالية", 2, v -> { curveAt = (curveAt + 1) % points; show(tab); });
        commandCell(p, "زيد نقطة", "curve_point_add", curveAt);
        commandCell(p, "احذف النقطة", "curve_point_remove", curveAt);
        commit("نصف القطر", 1, 0, 4, v -> command("curve_point", curveAt, 0, v));
        commit("الميلان", 0, -3.14f, 3.14f, v -> command("curve_point", curveAt, 1, v));
        title("شكل المنحني");
        commit("السمك", 0.08f, 0.01f, 0.5f, v -> command("curve_set", 0, v));
        commit("السحب (شريط)", 0, 0, 0.6f, v -> command("curve_set", 1, v));
        GridLayout o = grid(2);
        commandCell(o, "سكّره", "curve_set", 2, 1);
        commandCell(o, "افتحه", "curve_set", 2, 0);
        commandButton("حوّله لمجسم", "curve_to_mesh");
    }

    // ───────────── العظام والتحريك ─────────────

    private static final String[] CONSTRAINTS = {"IK", "IK على منحني", "تمدد نحو", "نسخ الموقع", "نسخ الدوران", "نسخ الحجم",
        "نسخ التحويل", "تابع لـ", "تتبع", "تتبع مخمد", "حد الموقع", "حد الدوران", "حد الحجم", "حد المسافة", "حفظ الحجم",
        "قيد الحركة", "قيد التحويل", "أرضية", "تثبيت على منحني"};
    private static final String[] BONE_KINDS = {"تشويه", "تحكم", "آلية"};
    private static final String[] SHAPES = {"مثمن", "دائرة", "مكعب", "كرة", "سهم"};
    private static final String[] BONE_GROUPS = {"بدون", "الجسم", "الأطراف", "الوجه", "التحكم"};
    private static final String[] INTERP = {"ناعم (بيزيه)", "خطي", "ثابت"};
    private static final String[] EASE = {"تلقائي", "بطيء بالبداية", "بطيء بالنهاية", "بطيء بالطرفين"};

    private JSONObject rig() {
        try {
            return new JSONObject(vp.rig);
        } catch (JSONException e) {
            return new JSONObject();
        }
    }

    /** يبلغ النواة: وضع الراحة والأوزان، ويظهر العظام والشريط حسب اللسان */
    private void sync() {
        boolean rest = tab <= 3 || tab == 13 || (tab == 10 && (tool == 15 || tool >= 16));
        boolean weights = tab == 10 && tool >= 16;
        boolean bones = tab == 10 || tab == 11;
        if (rest != restSent || weights != weightsSent) {
            restSent = rest;
            weightsSent = weights;
            gl.queueEvent(() -> {
                Core.showWeights(vp.core, weights);
                Core.command(vp.core, "show_rest", new float[]{rest ? 1 : 0});
                vp.refresh();
            });
        }
        gl.queueEvent(() -> vp.showBones = bones);
        timeline.setVisibility(tab == 11 && sheet > 0 ? View.VISIBLE : View.GONE);
        timeline.graph = sheet == 2;
        if (tab == 11) timeline.set(rig(), (int) vp.state[7], (int) vp.state[8]);
    }

    private void dragBone(float x, float y) {
        float px = lastX, py = lastY, cx = pivotX, cy = pivotY;
        lastX = x;
        lastY = y;
        int current = tool;
        boolean tail = boneTail;
        gl.queueEvent(() -> {
            if (current == 13) {
                float turn = (float) (Math.atan2(cy - y, x - cx) - Math.atan2(cy - py, px - cx));
                if (turn > Math.PI) turn -= (float) (2 * Math.PI);
                if (turn < -Math.PI) turn += (float) (2 * Math.PI);
                float[] a = vp.toViewer();
                Core.command(vp.core, "pose_rotate", new float[]{a[0], a[1], a[2], turn});
            } else {
                float[] d = vp.dragWorld(x - px, y - py);
                Core.command(vp.core, current == 14 ? "pose_move" : tail ? "bone_tail" : "bone_head", new float[]{d[0], d[1], d[2]});
            }
            vp.refresh();
        });
    }

    private void boneTool(String name, int which) {
        paint(button(name, () -> { tool = tool == which ? 0 : which; show(tab); }), tool == which);
    }

    private void boneTab() {
        JSONObject r = rig();
        JSONObject b = r.optJSONObject("bone");
        JSONArray names = r.optJSONArray("bones");
        int count = names == null ? 0 : names.length();
        title(count == 0 ? "ماكو عظام بعد" : "عظام: " + count + (b != null ? " • النشط: " + b.optString("name") : ""));
        title("هياكل جاهزة (على قياس المجسم)");
        GridLayout g = grid(2);
        String[] templates = {"هيكل بشري", "ذراع", "جذع", "وجه", "أصابع"};
        for (int i = 0; i < templates.length; i++) commandCell(g, templates[i], "rig_template", i);
        commandCell(g, "ولّد أدوات التحكم", "rig_generate");
        GridLayout e = grid(2);
        commandCell(e, "عظم جديد", "bone_add");
        commandCell(e, "مد من النشط", "bone_extrude");
        commandCell(e, "قسّم", "bone_subdivide");
        commandCell(e, "اعكس للجهة الثانية", "bone_mirror");
        commandCell(e, "احذف المحدد", "bone_delete");
        commandCell(e, "امسح كل الهيكل", "bone_clear");
        title("بالإصبع");
        boneTool("اختيار عظم", 12);
        boneTool("تدوير (وضعية)", 13);
        boneTool("تحريك (وضعية)", 14);
        boneTool("تعديل رأس وذيل", 15);
        paint(button("تحديد متعدد", () -> { multi = !multi; show(tab); }), multi);
        commandButton("حدد الكل / فك", "bone_select_all");
        flip("العظام قدام المجسم", r.optBoolean("front"), "bone_front", 0);
        commandButton(r.optBoolean("off") ? "شغّل التشويه" : "طفي التشويه", "deform_toggle");
        commandButton(r.optBoolean("free") ? "المجسم النشط ما يتشوه ✓" : "استثني المجسم النشط من التشويه", "free_toggle");

        if (b != null) {
            title("الأب: " + (b.isNull("parent") ? "بدون" : b.optString("parent")));
            GridLayout p = grid(2);
            commandCell(p, "اربط المحدد بالنشط", "bone_parent", 0);
            commandCell(p, "اربط متصل", "bone_parent", 1);
            commandCell(p, "فك الأب", "bone_unparent");
            flip("متصل", b.optBoolean("connected"), "bone_set_8", 0);
            cycle("النوع", BONE_KINDS, b.optInt("kind"), 1);
            cycle("الشكل", SHAPES, b.optInt("shape"), 7);
            button("المجموعة: " + (b.optString("group").isEmpty() ? "بدون" : b.optString("group")), () -> {
                int now = java.util.Arrays.asList(BONE_GROUPS).indexOf(b.optString("group"));
                command("bone_group", (Math.max(0, now) + 1) % BONE_GROUPS.length);
            });
            GridLayout h = grid(2);
            JSONArray hidden = r.optJSONArray("hiddenGroups");
            for (int i = 1; i < BONE_GROUPS.length; i++) {
                int k = i;
                boolean off = false;
                for (int j = 0; hidden != null && j < hidden.length(); j++) off |= BONE_GROUPS[k].equals(hidden.optString(j));
                paint(cell(h, (off ? "أظهر " : "أخفي ") + BONE_GROUPS[k], 2, v -> command("bone_group_toggle", k)), off);
            }
            commit("لفة العظم", (float) b.optDouble("roll"), -3.14f, 3.14f, v -> command("bone_set", 0, v));
            commit("مقاطع الانحناء", b.optInt("segments"), 1, 16, v -> command("bone_set", 2, Math.round(v)));
            commit("نعومة البداية", (float) b.optDouble("easeIn"), 0, 3, v -> command("bone_set", 3, v));
            commit("نعومة النهاية", (float) b.optDouble("easeOut"), 0, 3, v -> command("bone_set", 4, v));
            flip("غلاف تأثير", b.optBoolean("envelope"), "bone_set", 5);
            commit("نصف قطر الغلاف", (float) b.optDouble("radius"), 0.02f, 1f, v -> command("bone_set", 6, v));
            constraints(b);
        }

        title("الأوزان");
        commandButton("أوزان تلقائية لكل المجسمات", "weight_auto");
        commandButton("مجموعات فارغة", "weight_empty");
        boneTool("ارسم وزن", 16);
        boneTool("امسح وزن", 17);
        slider("حجم الفرشاة", 1, 0.03f, 1.0f);
        slider("القوة", 2, 0.02f, 1f);
        GridLayout w = grid(2);
        commandCell(w, "تدرج", "weight_gradient");
        commandCell(w, "تغويش", "weight_blur");
        commandCell(w, "تنعيم الكل", "weight_smooth");
        commandCell(w, "طبّع", "weight_normalize");
        commandCell(w, "نظّف الصغير", "weight_clean");
        commandCell(w, "حد 4 عظام", "weight_limit", 4);
        commandCell(w, "مرآة", "weight_mirror");
        commandCell(w, "انقل للمجسمات", "weight_transfer");
        JSONArray groups = r.optJSONArray("groups");
        title("مجموعات الرؤوس");
        for (int i = 0; groups != null && i < groups.length(); i++) {
            int k = i;
            JSONObject x = groups.optJSONObject(i);
            paint(button((x.optBoolean("locked") ? "(مقفولة) " : "") + x.optString("name"), () -> command("group_pick", k)), r.optInt("group") == i);
        }
        GridLayout v = grid(2);
        commandCell(v, "مجموعة جديدة", "group_new");
        commandCell(v, "أسند المحدد", "group_assign", 1);
        commandCell(v, "شيل المحدد", "group_remove");
        commandCell(v, "حدد رؤوسها", "group_select");
        commandCell(v, "قفل / فتح", "group_lock");
        commandCell(v, "احذفها", "group_delete");
        title("مجموعات تحديد");
        commandButton("احفظ التحديد", "set_save");
        JSONArray sets = r.optJSONArray("sets");
        for (int i = 0; sets != null && i < sets.length(); i++) commandButton(sets.optString(i), "set_pick", i);
    }

    private void cycle(String name, String[] items, int now, int field) {
        button(name + ": " + items[Math.max(0, Math.min(items.length - 1, now))], () -> command("bone_set", field, (now + 1) % items.length));
    }

    private void constraints(JSONObject b) {
        title("القيود (الهدف = العظم المحدد الثاني)");
        button(adding ? "سد قائمة القيود" : "+ أضف قيد", () -> { adding = !adding; show(tab); });
        if (adding) {
            GridLayout g = grid(2);
            for (int i = 0; i < CONSTRAINTS.length; i++) {
                int k = i;
                cell(g, CONSTRAINTS[i], 2, v -> { adding = false; command("con_add", k); });
            }
        }
        JSONArray list = b.optJSONArray("constraints");
        for (int i = 0; list != null && i < list.length(); i++) {
            int k = i;
            JSONObject c = list.optJSONObject(i);
            int kind = c.optInt("kind");
            title(CONSTRAINTS[Math.max(0, Math.min(CONSTRAINTS.length - 1, kind))] + (c.isNull("target") ? "" : " ← " + c.optString("target")));
            commit("التأثير", (float) c.optDouble("influence"), 0, 1, v -> command("con_set", k, 0, v));
            GridLayout g = grid(2);
            commandCell(g, "خذ الهدف", "con_target", k);
            commandCell(g, "احذف القيد", "con_remove", k);
            if (kind <= 1) {
                commit("طول السلسلة", c.optInt("chain"), 0, 12, v -> command("con_set", k, 1, Math.round(v)));
                paint(button("تمدد", () -> command("con_set", k, 2, c.optBoolean("stretch") ? 0 : 1)), c.optBoolean("stretch"));
                commandButton("القطب: " + (c.isNull("pole") ? "خذه من المحدد" : c.optString("pole")), "con_pole", k);
                commit("زاوية القطب", (float) c.optDouble("poleAngle"), -3.14f, 3.14f, v -> command("con_set", k, 3, v));
                if (kind == 0) paint(button(c.optDouble("influence") > 0.5 ? "الوضع: IK (اضغط FK)" : "الوضع: FK (اضغط IK)",
                    () -> command("con_set", k, 0, c.optDouble("influence") > 0.5 ? 0 : 1)), true);
            }
            if ((kind >= 10 && kind <= 13) || kind >= 15) {
                if (kind <= 12 || kind == 16) button("المحور: " + AXIS[Math.min(2, c.optInt("axis"))], () -> command("con_set", k, 6, (c.optInt("axis") + 1) % 3));
                commit("الأدنى", (float) c.optDouble("min"), -3, 3, v -> command("con_set", k, 4, v));
                commit("الأعلى", (float) c.optDouble("max"), -3, 3, v -> command("con_set", k, 5, v));
                if (kind == 15) commit("رقم الحركة", c.optInt("chain"), 0, 10, v -> command("con_set", k, 1, Math.round(v)));
            }
        }
    }

    private void animTab() {
        JSONObject r = rig();
        float[] st = vp.state;
        title("إطار " + (int) st[7] + " من " + (int) st[8]);
        commit("الإطار", st[7], 0, st[8], v -> command("frame", Math.round(v)));
        commit("طول المشهد", st[8], 1, 480, v -> command("frame_end", Math.round(v)));
        button(playing != null ? "وقّف" : "شغّل", this::play);
        GridLayout s = grid(2);
        paint(cell(s, "دوب شيت", 2, v -> { sheet = sheet == 1 ? 0 : 1; show(tab); }), sheet == 1);
        paint(cell(s, "محرر المنحنيات", 2, v -> { sheet = sheet == 2 ? 0 : 2; show(tab); }), sheet == 2);

        title("مفاتيح");
        flip("تسجيل تلقائي", r.optBoolean("autoKey"), "auto_key", 0);
        GridLayout k = grid(2);
        commandCell(k, "مفتاح (الكل)", "key", 0);
        commandCell(k, "موقع", "key", 1);
        commandCell(k, "دوران", "key", 2);
        commandCell(k, "حجم", "key", 3);
        commandCell(k, "كل الشخصية", "key", 4);
        commandCell(k, "المجسم", "key_object");
        commandCell(k, "الضوء المختار", "key_light");
        commandCell(k, "الكاميرا", "cam_key");
        commandCell(k, "امسح مفاتيح الإطار", "key_delete");
        commandCell(k, "امسح الكل", "key_clear_all");

        title("وضعية العظام");
        boneTool("تدوير", 13);
        boneTool("تحريك", 14);
        GridLayout p = grid(2);
        commandCell(p, "كبّر", "pose_scale", 1.1f);
        commandCell(p, "صغّر", "pose_scale", 0.9f);
        commandCell(p, "صفّر المحدد", "pose_clear");
        commandCell(p, "صفّر الكل", "pose_clear_all");
        commandCell(p, "انسخ", "pose_copy");
        commandCell(p, "الصق", "pose_paste");
        commandCell(p, "الصق معكوس", "pose_paste_mirror");
        commandCell(p, "اعكس للجهة", "pose_mirror");
        commandButton("احفظ الوضعية بالمكتبة", "pose_save");
        JSONArray library = r.optJSONArray("library");
        for (int i = 0; library != null && i < library.length(); i++) {
            GridLayout g = grid(2);
            commandCell(g, library.optString(i), "pose_apply", i);
            commandCell(g, "احذف", "pose_delete", i);
        }

        channelPanel(r);

        title("الحركات");
        JSONArray actions = r.optJSONArray("actions");
        for (int i = 0; actions != null && i < actions.length(); i++) {
            int n = i;
            paint(button(actions.optString(i), () -> command("action_pick", n)), r.optInt("action") == i);
        }
        GridLayout a = grid(3);
        commandCell(a, "جديدة", "action_new");
        commandCell(a, "نسخة", "action_copy");
        commandCell(a, "احذف", "action_delete");
        title("علامات ومدى");
        GridLayout m = grid(2);
        commandCell(m, "علامة هنا", "anim_marker");
        commandCell(m, "مسار الحركة", "motion_path");
        commandCell(m, "المدى يبدأ هنا", "range_start");
        commandCell(m, "المدى ينتهي هنا", "range_end");
        commandCell(m, "الغي المدى", "range_clear");
        title("التوقيت");
        GridLayout t = grid(2);
        commandCell(t, "أسرع ×2", "retime", 0.5f);
        commandCell(t, "أبطأ ×2", "retime", 2);
        commandCell(t, "مفاتيح كل 4", "sample", 4);
        commandCell(t, "اخبز القيود", "bake");
        commit("إعادة تعيين الزمن: هذا الإطار يعرض", st[7], 0, st[8], v -> command("remap_add", Math.round(v)));
        commandButton("الغي تعيين الزمن (" + r.optInt("remap") + ")", "remap_clear");

        title("أشكال المجسم");
        if (r.optInt("editing") > 0) {
            title("انحت الشكل بلسان «نحت» وارجع اضغط:");
            commandButton("خلّص الشكل", "shape_done");
        } else commandButton("شكل جديد (انحته بعدين)", "shape_new");
        JSONArray shapes = r.optJSONArray("shapes");
        for (int i = 0; shapes != null && i < shapes.length(); i++) {
            int n = i;
            JSONObject x = shapes.optJSONObject(i);
            commit(x.optString("name"), (float) x.optDouble("value"), 0, 1, v -> command("shape_value", n, v));
            GridLayout g = grid(3);
            commandCell(g, "عدّل", "shape_edit", i);
            commandCell(g, "مفتاح", "shape_key", i);
            commandCell(g, "احذف", "shape_delete", i);
        }

        title("المجسم على مسار");
        GridLayout o = grid(2);
        commandCell(o, "امشي على المنحني", "obj_path", 1);
        commandCell(o, "فك المسار", "obj_path", 0);
        if (r.optBoolean("onPath")) commit("مكانه على المسار", (float) r.optDouble("pathT"), 0, 1, v -> command("obj_path_t", v));
        for (int i = 0; i < 3; i++) {
            commandCell(o, AXIS[i] + " +", "obj_offset", i == 0 ? 0.2f : 0, i == 1 ? 0.2f : 0, i == 2 ? 0.2f : 0);
            commandCell(o, AXIS[i] + " −", "obj_offset", i == 0 ? -0.2f : 0, i == 1 ? -0.2f : 0, i == 2 ? -0.2f : 0);
        }
    }

    /** إعدادات المنحني المختار بالدوب شيت */
    private void channelPanel(JSONObject r) {
        JSONArray channels = r.optJSONArray("channels");
        if (channels == null || channels.length() == 0) return;
        int i = Math.max(0, Math.min(channels.length() - 1, timeline.channel));
        JSONObject c = channels.optJSONObject(i);
        title("المنحني: " + c.optString("label"));
        GridLayout n = grid(2);
        cell(n, "السابق", 2, v -> { timeline.channel = (i + channels.length() - 1) % channels.length(); show(tab); });
        cell(n, "التالي", 2, v -> { timeline.channel = (i + 1) % channels.length(); show(tab); });
        title("مفتاح الإطار الحالي");
        GridLayout g = grid(2);
        for (int k = 0; k < INTERP.length; k++) commandCell(g, INTERP[k], "interp", k, i);
        for (int k = 0; k < EASE.length; k++) commandCell(g, EASE[k], "ease", k, i);
        commandCell(g, "مماس مستوي", "slope", 0, i);
        commandCell(g, "مماس تلقائي", "slope", 1000, i);
        title("معدلات المنحني");
        paint(button("تكرار", () -> command("curve_flags", i, 0, c.optBoolean("cycle") ? 0 : 1)), c.optBoolean("cycle"));
        paint(button("استمرار خطي خارج المفاتيح", () -> command("curve_flags", i, 4, c.optBoolean("extrapolate") ? 0 : 1)), c.optBoolean("extrapolate"));
        commit("ضوضاء", (float) c.optDouble("noise"), 0, 1, v -> command("curve_flags", i, 1, v));
        commit("سرعة الضوضاء", (float) c.optDouble("noiseSpeed"), 0.05f, 3, v -> command("curve_flags", i, 2, v));
        commit("متقطع كل (إطار)", (float) c.optDouble("step"), 0, 12, v -> command("curve_flags", i, 3, Math.round(v)));
        if (c.optBoolean("driven")) commandButton("فك الرابط", "driver", i, -1);
        else {
            button(source < 0 || source == i ? "اربطه: أول شي علّم المصدر" : "اربطه بالمصدر: " + channels.optJSONObject(Math.min(source, channels.length() - 1)).optString("label"),
                () -> { if (source >= 0 && source != i) command("driver", i, source, gain, 0, wave); });
            button("هذا هو المصدر", () -> { source = i; show(tab); });
            commit("معامل الرابط", gain, -3, 3, v -> { gain = v; show(tab); });
            button("الرابط: " + new String[]{"خطي", "موجة جيب", "موجة جيب تمام"}[wave], () -> { wave = (wave + 1) % 3; show(tab); });
        }
        commandButton("احذف المنحني", "curve_delete", i);
    }

    // ───────────── الفيزياء ─────────────

    private static final String[] PHYSICS = {"بدون", "صلب فعال", "صلب ثابت", "جسم مرن", "قماش"};
    private static final String[] COLLIDERS = {"كرة", "صندوق", "غلاف محدب", "الشبكة نفسها"};
    private static final String[] FIELDS = {"رياح", "اضطراب", "دوامة", "دفع من نقطة"};

    private void phys(JSONObject set, String name, String key, int field, float min, float max) {
        commit(name, (float) set.optDouble(key), min, max, v -> command("phys_set", field, v));
    }

    private void physSwitch(JSONObject set, String name, String key, int field) {
        boolean on = set.optBoolean(key);
        paint(button(name, () -> command("phys_set", field, on ? 0 : 1)), on);
    }

    private void physicsTab() {
        JSONObject info = rig().optJSONObject("physics");
        if (info == null) return;
        JSONObject set = info.optJSONObject("set");
        if (set == null) return;
        int kind = set.optInt("kind");
        if (info.optBoolean("tooBig")) title("المشهد كبير على الذاكرة: قلّل طول المشهد أو المثلثات");
        button(info.optBoolean("baked") ? "احسب المحاكاة من جديد" : "احسب المحاكاة", () -> {
            stop();
            toast("دا يحسب…");
            command("phys_bake");
        });
        GridLayout top = grid(2);
        cell(top, playing != null ? "وقّف" : "شغّل", 2, v -> play());
        commandCell(top, "امسح النتيجة", "phys_free");
        commit("الإطار", vp.state[7], 0, vp.state[8], v -> command("frame", Math.round(v)));
        commit("طول المشهد", vp.state[8], 1, 480, v -> command("frame_end", Math.round(v)));
        if (kind < 5) {
            title("نوع المجسم النشط");
            GridLayout g = grid(2);
            for (int i = 0; i < PHYSICS.length; i++) {
                int k = i;
                paint(cell(g, PHYSICS[i], 2, v -> command("phys_type", k)), kind == i);
            }
        } else title(kind == 5 ? "مجسم جسيمات" : "مجسم شعر");
        if (kind >= 1 && kind <= 4) {
            button("شكل التصادم: " + COLLIDERS[Math.min(3, set.optInt("shape"))], () -> command("phys_set", 3, (set.optInt("shape") + 1) % 4));
            phys(set, "الاحتكاك", "friction", 1, 0, 1);
        }
        if (kind == 0) physSwitch(set, "القماش يصطدم بيه", "collide", 13);
        if (kind == 1 || kind == 2) {
            phys(set, "الكتلة", "mass", 0, 0.1f, 20);
            phys(set, "الارتداد", "bounce", 2, 0, 1);
        }
        if (kind == 3 || kind == 4) {
            title("التثبيت: ارسم قناع على الأجزاء الثابتة");
            phys(set, "دقة الحساب (خطوات)", "quality", 10, 2, 40);
            phys(set, "مقاومة الشد", "tension", 4, 0, 1);
            phys(set, "مقاومة الانضغاط", "compression", 5, 0, 1);
            phys(set, "مقاومة القص", "shear", 6, 0, 1);
            phys(set, "مقاومة الانثناء", "bending", 7, 0, 1);
            phys(set, "يحافظ على الشكل (هدف)", "goal", 8, 0, 1);
            phys(set, "لزوجة الهواء", "air", 9, 0, 5);
            phys(set, "نوابض الخياطة", "sewing", 12, 0, 1);
            physSwitch(set, "ما يخترق نفسه", "self_collision", 11);
        }
        if (kind == 5) {
            phys(set, "العدد", "count", 14, 1, 2000);
            phys(set, "العمر (إطار)", "lifetime", 15, 1, 240);
            phys(set, "السرعة", "speed", 16, 0, 8);
            phys(set, "العشوائية", "random", 17, 0, 2);
            phys(set, "الحجم", "size", 18, 0.005f, 0.3f);
            phys(set, "الدوران", "spin", 19, 0, 30);
            phys(set, "يبدي بالإطار", "from", 20, 0, vp.state[8]);
            phys(set, "ينتهي بالإطار", "to", 21, 0, vp.state[8]);
            phys(set, "الارتداد", "bounce", 2, 0, 1);
        }
        if (kind == 6) {
            phys(set, "عدد الخصل", "count", 14, 1, 1500);
            phys(set, "الطول", "length", 22, 0.02f, 2);
            phys(set, "المقاطع", "segments", 23, 2, 12);
            phys(set, "السمك", "size", 18, 0.005f, 0.2f);
            phys(set, "التجمع", "clump", 24, 0, 1);
        }
        title("أضف على المجسم النشط");
        GridLayout add = grid(2);
        commandCell(add, "جسيمات", "phys_particles");
        commandCell(add, "شعر", "phys_hair");

        if (kind == 1) {
            title("مفاصل ونوابض");
            JSONArray others = info.optJSONArray("others");
            commandButton("مفصل ويا العالم", "joint_add", 0, 0);
            commandButton("نابض ويا العالم", "joint_add", 1, 0);
            for (int i = 0; others != null && i < others.length(); i++) {
                JSONObject o = others.optJSONObject(i);
                GridLayout g = grid(2);
                commandCell(g, "مفصل ← " + o.optString("name"), "joint_add", 0, o.optInt("id"));
                commandCell(g, "نابض ← " + o.optString("name"), "joint_add", 1, o.optInt("id"));
            }
        }
        JSONArray joints = info.optJSONArray("joints");
        for (int i = 0; joints != null && i < joints.length(); i++) {
            int n = i;
            JSONObject j = joints.optJSONObject(i);
            title((j.optInt("kind") == 0 ? "مفصل: " : "نابض: ") + j.optString("a") + " ← " + j.optString("b"));
            if (j.optInt("kind") == 0) button("المحور: " + AXIS[Math.min(2, j.optInt("axis"))], () -> command("joint_set", n, 0, (j.optInt("axis") + 1) % 3));
            else commit("قوة النابض", (float) j.optDouble("stiffness"), 0, 3, v -> command("joint_set", n, 1, v));
            commandButton("احذفه", "joint_remove", i);
        }

        title("العالم");
        commit("الجاذبية", (float) info.optDouble("gravity"), 0, 12, v -> command("phys_world", 0, v));
        commit("مستوى الأرضية", (float) info.optDouble("floor"), -4, 1, v -> command("phys_world", 1, v));
        boolean floor = info.optBoolean("floorOn");
        paint(button("الأرضية", () -> command("phys_world", 2, floor ? 0 : 1)), floor);
        title("مجالات القوة");
        GridLayout f = grid(2);
        for (int i = 0; i < FIELDS.length; i++) commandCell(f, "+ " + FIELDS[i], "field_add", i);
        JSONArray fields = info.optJSONArray("fields");
        for (int i = 0; fields != null && i < fields.length(); i++) {
            int n = i;
            JSONObject x = fields.optJSONObject(i);
            title(FIELDS[Math.min(3, x.optInt("kind"))]);
            commit("القوة", (float) x.optDouble("strength"), -10, 10, v -> command("field_set", n, 0, v));
            if (x.optInt("kind") == 0) commit("الاتجاه", (float) x.optDouble("angle"), -3.14f, 3.14f, v -> command("field_set", n, 1, v));
            if (x.optInt("kind") >= 2) {
                JSONArray at = x.optJSONArray("pos");
                for (int a = 0; a < 3; a++) {
                    int axis = a;
                    commit("مكانه " + AXIS[a], (float) at.optDouble(a), -3, 3, v -> command("field_set", n, 2 + axis, v));
                }
            }
            commandButton("احذف المجال", "field_remove", i);
        }
    }

    // ───────────── تصيير الناتج ─────────────

    private void save(Uri uri, boolean video) {
        if (rendering) return;
        rendering = true;
        toast("بدا التصيير…");
        vp.pending = () -> {
            String done;
            try {
                float[] s = Core.scene(vp.core, vp.frame);
                int at = 19 + (int) s[18] * 13, w = (int) s[at + 7], h = (int) s[at + 8];
                if (!video) {
                    Bitmap b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
                    b.copyPixelsFromBuffer(vp.render(vp.frame, w, h));
                    Matrix flip = new Matrix();
                    flip.postScale(1, -1);
                    Bitmap up = Bitmap.createBitmap(b, 0, 0, w, h, flip, false);
                    try (OutputStream out = getContentResolver().openOutputStream(uri, "wt")) {
                        up.compress(Bitmap.CompressFormat.PNG, 100, out);
                    }
                    done = "انحفظت الصورة";
                } else {
                    int end = (int) vp.state[8];
                    try (ParcelFileDescriptor fd = getContentResolver().openFileDescriptor(uri, "rwt")) {
                        Video out = new Video(fd.getFileDescriptor(), w, h, 24);
                        for (int f = 0; f <= end; f++) {
                            Core.command(vp.core, "frame", new float[]{f});
                            vp.refresh();
                            out.frame(vp.render(f, w, h), w, h);
                            if (f % 6 == 0) {
                                int now = f;
                                runOnUiThread(() -> status.setText("تصيير " + now + " / " + end));
                            }
                        }
                        out.finish();
                        Core.command(vp.core, "frame", new float[]{vp.frame});
                        vp.refresh();
                    }
                    done = "انحفظ الفيديو";
                }
            } catch (Exception | OutOfMemoryError e) {
                done = "ما خلص التصيير: " + e.getClass().getSimpleName();
            }
            String message = done;
            vp.stale();
            runOnUiThread(() -> { rendering = false; toast(message); status.setText(message); });
        };
    }

    private void importImage(Uri uri) {
        try {
            BitmapFactory.Options o = new BitmapFactory.Options();
            o.inJustDecodeBounds = true;
            try (InputStream in = getContentResolver().openInputStream(uri)) { BitmapFactory.decodeStream(in, null, o); }
            o.inSampleSize = 1;
            while (Math.max(o.outWidth, o.outHeight) / o.inSampleSize > 1024) o.inSampleSize *= 2;
            o.inJustDecodeBounds = false;
            Bitmap b;
            try (InputStream in = getContentResolver().openInputStream(uri)) { b = BitmapFactory.decodeStream(in, null, o); }
            if (b == null) { toast("مو صورة"); return; }
            int w = b.getWidth(), h = b.getHeight();
            int[] px = new int[w * h];
            b.getPixels(px, 0, w, 0, 0, w, h);
            byte[] rgba = new byte[w * h * 4];
            for (int i = 0; i < px.length; i++) {
                rgba[i * 4] = (byte) (px[i] >> 16);
                rgba[i * 4 + 1] = (byte) (px[i] >> 8);
                rgba[i * 4 + 2] = (byte) px[i];
                rgba[i * 4 + 3] = (byte) (px[i] >> 24);
            }
            gl.queueEvent(() -> {
                boolean ok = Core.setTexture(vp.core, rgba, w, h);
                vp.mode = Math.max(1, vp.mode);
                vp.refresh();
                runOnUiThread(() -> toast(ok ? "انحطت الصورة" : "ما انحطت"));
            });
        } catch (IOException e) {
            toast("ما انقرا الملف");
        }
    }

    // ───────────── المشاريع والملفات ─────────────

    private File autosave() { return new File(getFilesDir(), "last.bud"); }

    private File versions() {
        File d = new File(getFilesDir(), "versions");
        d.mkdirs();
        return d;
    }

    static byte[] read(File f) {
        if (!f.isFile()) return null;
        try (InputStream in = new FileInputStream(f)) {
            return all(in);
        } catch (IOException e) {
            return null;
        }
    }

    static byte[] all(InputStream in) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[65536];
        for (int n; (n = in.read(buf)) > 0; ) {
            out.write(buf, 0, n);
            if (out.size() > 200_000_000) throw new IOException("الملف كبير");
        }
        return out.toByteArray();
    }

    /** نكتب بملف مؤقت وبعدين نبدله، حتى ما يتلف المشروع إذا طفى الجهاز */
    static boolean write(File f, byte[] data) {
        File tmp = new File(f.getPath() + ".tmp");
        try (FileOutputStream out = new FileOutputStream(tmp)) {
            out.write(data);
            out.getFD().sync();
        } catch (IOException e) {
            return false;
        }
        return tmp.renameTo(f);
    }

    private void saveVersion() {
        String name = new SimpleDateFormat("yyyy-MM-dd HH-mm-ss", Locale.US).format(new Date()) + ".bud";
        gl.queueEvent(() -> {
            boolean ok = write(new File(versions(), name), Core.save(vp.core));
            File[] all = versions().listFiles();
            if (all != null && all.length > 20) {
                Arrays.sort(all);
                for (int i = 0; i < all.length - 20; i++) all[i].delete();
            }
            runOnUiThread(() -> toast(ok ? "انحفظت النسخة" : "ما انحفظت"));
        });
    }

    private void showVersions() {
        File[] own = versions().listFiles((d, n) -> n.endsWith(".bud"));
        // القوالب المنشورة من ريشة تظهر بأول القائمة
        File[] pub = new File(getFilesDir(), "published").listFiles((d, n) -> n.endsWith(".bud"));
        java.util.ArrayList<File> list = new java.util.ArrayList<>();
        if (own != null) { Arrays.sort(own, (a, b) -> b.getName().compareTo(a.getName())); }
        if (pub != null) list.addAll(Arrays.asList(pub));
        if (own != null) list.addAll(Arrays.asList(own));
        if (list.isEmpty()) { toast("ماكو نسخ محفوظة"); return; }
        File[] all = list.toArray(new File[0]);
        String[] names = new String[all.length];
        for (int i = 0; i < all.length; i++) names[i] = all[i].getName().replace(".bud", "");
        new AlertDialog.Builder(this).setTitle("النسخ المحفوظة").setItems(names, (d, i) -> open(read(all[i]))).show();
    }

    void open(byte[] data) {
        if (data == null) { toast("ما انقرا الملف"); return; }
        gl.queueEvent(() -> {
            boolean ok = Core.load(vp.core, data);
            if (ok) vp.reset();
            runOnUiThread(() -> { if (!ok) toast("ملف المشروع تالف"); show(tab); });
        });
    }

    private void newProject() {
        new AlertDialog.Builder(this).setTitle("مشروع جديد؟").setMessage("ينحفظ الحالي بالنسخ أول.")
            .setPositiveButton("إي", (d, w) -> {
                saveVersion();
                gl.queueEvent(() -> {
                    long fresh = Core.open(null), old = vp.core;
                    byte[] data = Core.save(fresh);
                    Core.close(fresh);
                    Core.load(old, data);
                    vp.reset();
                });
            }).setNegativeButton("لا", null).show();
    }

    private void showHistory() {
        gl.queueEvent(() -> {
            String[] h = vp.history;
            runOnUiThread(() -> {
                String[] items = new String[h.length + 1];
                items[0] = "البداية";
                for (int i = 0; i < h.length; i++) items[i + 1] = (i + 1) + ". " + h[i];
                new AlertDialog.Builder(this).setTitle("ارجع لخطوة").setItems(items, (d, i) -> gl.queueEvent(() -> {
                    Core.history(vp.core, i);
                    vp.refresh();
                })).show();
            });
        });
    }

    private void pickImport() {
        Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        toast("مجسم وياه صور؟ اختارهم سوية، أو ملف zip");
        startActivityForResult(i, 1);
    }

    private String nameOf(Uri uri) {
        try (Cursor c = getContentResolver().query(uri, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst() && c.getString(0) != null) return c.getString(0);
        } catch (RuntimeException ignored) {
        }
        String last = uri.getLastPathSegment();
        return last == null ? "" : last;
    }

    /** هل الملف مجسم لو مجرد مرفق (صورة، خامة، bin) */
    private static boolean isModel(String name) {
        return !name.toLowerCase(java.util.Locale.ROOT).matches(".*\\.(png|jpe?g|tga|bmp|webp|gif|mtl|bin|txt|tif|tiff|dds|hdr|exr)");
    }

    /** يقرا الملفات بعيد عن الواجهة: كل مجسم ينفتح وياه صوره وخاماته */
    private void importAll(java.util.List<Uri> uris) {
        toast("جاي أفتح الملف…");
        new Thread(() -> {
            java.util.LinkedHashMap<String, byte[]> files = new java.util.LinkedHashMap<>();
            try {
                for (Uri u : uris) {
                    try (InputStream in = getContentResolver().openInputStream(u)) {
                        files.put(nameOf(u), all(in));
                    }
                }
            } catch (IOException | RuntimeException | OutOfMemoryError e) {
                runOnUiThread(() -> toast(e instanceof OutOfMemoryError ? "الملف أكبر من ذاكرة التلفون" : "ما انقرا الملف"));
                return;
            }
            java.util.List<String> models = new java.util.ArrayList<>();
            for (String n : files.keySet()) if (isModel(n)) models.add(n);
            if (models.isEmpty()) {
                runOnUiThread(() -> toast("اختار المجسم وياهم (obj أو gltf مثلاً)"));
                return;
            }
            StringBuilder errors = new StringBuilder();
            for (String m : models) {
                byte[] body = files.get(m);
                String name = m;
                if (files.size() > models.size()) {
                    java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
                    try (java.util.zip.ZipOutputStream zip = new java.util.zip.ZipOutputStream(out)) {
                        zip.setLevel(0);
                        for (java.util.Map.Entry<String, byte[]> f : files.entrySet()) {
                            if (isModel(f.getKey()) && !f.getKey().equals(m)) continue;
                            zip.putNextEntry(new java.util.zip.ZipEntry(f.getKey()));
                            zip.write(f.getValue());
                            zip.closeEntry();
                        }
                    } catch (IOException e) {
                        continue;
                    }
                    body = out.toByteArray();
                    name = m + ".zip";
                }
                byte[] data = body;
                String file = name;
                gl.queueEvent(() -> {
                    String error = Core.importFile(vp.core, file, data);
                    if (!error.isEmpty()) errors.append(models.size() > 1 ? m + ": " : "").append(error).append('\n');
                });
            }
            gl.queueEvent(() -> {
                vp.refresh();
                runOnUiThread(() -> toast(errors.length() == 0 ? "انضاف للمشهد" : errors.toString().trim()));
            });
        }).start();
    }

    private void pickExport() {
        String[] names = {"OBJ", "STL (طباعة ثلاثية)", "GLB (glTF)", "3MF (طباعة ثلاثية)", "FBX (مجسمات وعظام وحركة وأوزان)", "USDA", "USDZ (للآيفون والواقع المعزز)", "MDD (كاش المجسم النشط)", "BUD (المجسم النشط)"};
        String[] ext = {"obj", "stl", "glb", "3mf", "fbx", "usda", "usdz", "mdd", "bud"};
        new AlertDialog.Builder(this).setTitle("تصدير").setItems(names, (d, k) -> {
            exportName = "bud." + ext[k];
            startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/octet-stream").putExtra(Intent.EXTRA_TITLE, exportName), 2);
        }).show();
    }

    @Override protected void onActivityResult(int request, int result, Intent data) {
        if (result != RESULT_OK || data == null) return;
        if (request == 1) {
            java.util.List<Uri> uris = new java.util.ArrayList<>();
            android.content.ClipData clip = data.getClipData();
            if (clip != null) for (int i = 0; i < clip.getItemCount(); i++) if (clip.getItemAt(i).getUri() != null) uris.add(clip.getItemAt(i).getUri());
            if (uris.isEmpty() && data.getData() != null) uris.add(data.getData());
            if (!uris.isEmpty()) importAll(uris);
            return;
        }
        if (data.getData() == null) return;
        Uri uri = data.getData();
        if (request >= Pro.PROJECT) {
            Pro.result(this, request, uri);
        } else if (request >= Extras.TRACE) {
            Extras.result(this, request, uri);
        } else if (request == 3 || request == 4) {
            save(uri, request == 4);
        } else if (request == 5) {
            importImage(uri);
        } else if (request == 2) {
            String name = exportName;
            gl.queueEvent(() -> {
                byte[] bytes = Core.exportFile(vp.core, name);
                boolean ok;
                try (OutputStream out = getContentResolver().openOutputStream(uri, "wt")) {
                    out.write(bytes);
                    ok = true;
                } catch (IOException e) {
                    ok = false;
                }
                boolean done = ok;
                runOnUiThread(() -> toast(done ? "انحفظ الملف" : "ما انحفظ"));
            });
        }
    }

    @Override public void framing(float[] box) {
        runOnUiThread(() -> {
            lasso.box = box;
            lasso.invalidate();
        });
    }

    @Override public void gizmo(float[] points) {
        runOnUiThread(() -> {
            lasso.handles = points;
            lasso.invalidate();
        });
    }

    @Override public void changed(String info, float fps) {
        runOnUiThread(() -> status.setText(String.format(Locale.US, "%s  •  %.0f إطار/ث", info, fps)));
    }

    @Override protected void onPause() {
        stop();
        // حفظ تلقائي: يرجع نفس المشهد من تفتح التطبيق
        gl.queueEvent(() -> write(autosave(), Core.save(vp.core)));
        super.onPause();
        gl.onPause();
    }

    @Override protected void onResume() { super.onResume(); gl.onResume(); }

    // ───────────── عناصر الواجهة ─────────────

    int dp(int v) { return Math.round(v * getResources().getDisplayMetrics().density); }

    void toast(String s) { Toast.makeText(this, s, Toast.LENGTH_SHORT).show(); }

    TextView label(String s, int size, int color) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(size);
        t.setTextColor(color);
        t.setTextDirection(View.TEXT_DIRECTION_RTL);
        return t;
    }

    private Button key(String text, View.OnClickListener l) {
        Button b = new Button(this);
        b.setText(text);
        b.setAllCaps(false);
        b.setTextSize(12);
        b.setTextColor(Color.WHITE);
        b.setMinHeight(0);
        b.setMinimumHeight(0);
        b.setMinWidth(0);
        b.setMinimumWidth(0);
        b.setStateListAnimator(null);
        b.setOnClickListener(l);
        paint(b, false);
        return b;
    }

    private void paint(Button b, boolean on) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(on ? ACCENT : KEY);
        d.setCornerRadius(dp(6));
        d.setStroke(dp(1), 0xFF12141A);
        b.setBackground(d);
    }

    private void bar(LinearLayout to, String text, Runnable r) {
        Button b = key(text, v -> r.run());
        b.setPadding(dp(12), 0, dp(12), 0);
        android.graphics.drawable.Drawable icon = Icons.of(text, dp(16));
        if (icon != null) b.setCompoundDrawablesRelative(icon, null, null, null);
        b.setCompoundDrawablePadding(dp(6));
        to.addView(b, new LinearLayout.LayoutParams(-2, dp(36)));
    }

    void title(String s) {
        TextView t = label(s, 11, 0xFF9AA4B5);
        t.setPadding(0, dp(8), 0, dp(3));
        panel.addView(t);
    }

    Button button(String text, Runnable r) {
        Button b = key(text, v -> r.run());
        panel.addView(b, new LinearLayout.LayoutParams(-1, dp(36)));
        return b;
    }

    GridLayout grid(int columns) {
        GridLayout g = new GridLayout(this);
        g.setColumnCount(columns);
        g.setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
        panel.addView(g);
        return g;
    }

    Button cell(GridLayout g, String text, int columns, View.OnClickListener l) {
        Button b = key(text, l);
        b.setPadding(0, 0, 0, 0);
        GridLayout.LayoutParams p = new GridLayout.LayoutParams();
        p.width = dp(214) / columns;
        p.height = dp(36);
        g.addView(b, p);
        return b;
    }

    void commandCell(GridLayout g, String text, String name, float... args) {
        cell(g, text, g.getColumnCount(), v -> command(name, args));
    }

    private void amountCell(GridLayout g, String text, String name) {
        cell(g, text, g.getColumnCount(), v -> command(name, name.equals("loop_cut") ? 0.5f : editAmount));
    }

    void commandButton(String text, String name, float... args) { button(text, () -> command(name, args)); }

    private void region(String text, int kind, int what) {
        boolean on = tool == 2 && regionKind == kind && regionWhat == what;
        Button b = button(text, () -> { tool = 2; regionKind = kind; regionWhat = what; show(tab); });
        paint(b, on);
    }

    private void flag(String text, boolean on, Runnable r) {
        Button b = button(text, () -> gl.queueEvent(() -> {
            r.run();
            runOnUiThread(() -> show(5));
        }));
        paint(b, on);
    }

    private void angle(GridLayout g, String text, float yaw, float pitch) {
        cell(g, text, 2, v -> gl.queueEvent(() -> { vp.yaw = yaw; vp.pitch = pitch; }));
    }

    interface Value { void set(float v); }

    private void free(String name, float now, float min, float max, Value value) {
        TextView t = label(String.format(Locale.US, "%s: %.2f", name, now), 11, Color.LTGRAY);
        panel.addView(t);
        SeekBar s = new SeekBar(this);
        s.setMax(200);
        s.setProgress(Math.round((now - min) / (max - min) * 200));
        s.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override public void onProgressChanged(SeekBar b, int p, boolean user) {
                if (!user) return;
                float v = min + (max - min) * p / 200f;
                value.set(v);
                t.setText(String.format(Locale.US, "%s: %.2f", name, v));
            }
            @Override public void onStartTrackingTouch(SeekBar b) {}
            @Override public void onStopTrackingTouch(SeekBar b) {}
        });
        panel.addView(s);
    }

    private void slider(String name, int index, float min, float max) {
        free(name, set[index], min, max, v -> { set[index] = v; apply(); });
    }

    private void choice(String name, String[] items, int index) {
        button(name + ": " + items[(int) set[index]], () -> {
            set[index] = ((int) set[index] + 1) % items.length;
            apply();
            show(tab);
        });
    }

    private void toggle(String name, int index) {
        Button b = button(name, () -> { set[index] = set[index] > 0.5f ? 0 : 1; apply(); show(tab); });
        paint(b, set[index] > 0.5f);
    }
}
