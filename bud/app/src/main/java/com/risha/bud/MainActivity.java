package com.risha.bud;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.database.Cursor;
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
    private static final String[] TABS = {"نحت", "قناع", "تحرير", "مجسم", "مشهد", "عرض"};
    private static final String[] FALLOFF = {"ناعم", "كروي", "خطي", "حاد", "ثابت"};
    private static final String[] AXIS = {"X", "Y", "Z"};

    private GLSurfaceView gl;
    private Viewport vp;
    private Gesture lasso;
    private TextView status;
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

    private boolean sculpting, rotating;
    private float lastX, lastY, lastSpan, downX, downY;
    private int fingers;
    private String exportName;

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
        lasso = new Gesture(this);
        gl.setOnTouchListener(this::touch);

        FrameLayout stage = new FrameLayout(this);
        stage.addView(gl);
        stage.addView(lasso);
        status = label("", 12, Color.WHITE);
        status.setPadding(dp(8), dp(4), dp(8), dp(4));
        status.setBackgroundColor(0x66000000);
        stage.addView(status, new FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM | Gravity.LEFT));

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
        for (int i = 0; i < TABS.length; i++) {
            final int k = i;
            Button t = key(TABS[i], v -> show(k));
            t.setTextSize(11);
            t.setPadding(0, 0, 0, 0);
            tabs.addView(t, new LinearLayout.LayoutParams(0, dp(34), 1));
        }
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
                sculpting = rotating = false;
                downX = x;
                downY = y;
                if (tool >= 6) {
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
                if (sculpting) gl.queueEvent(() -> vp.stroke(2, 0, 0, 0, 0));
                sculpting = false;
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
                if (sculpting) gl.queueEvent(() -> { vp.stroke(2, 0, 0, 0, 0); vp.refresh(); });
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
                fingers = 0;
                sculpting = rotating = false;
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

    private void command(String name, float... args) {
        gl.queueEvent(() -> {
            boolean ok = Core.command(vp.core, name, args);
            vp.refresh();
            runOnUiThread(() -> {
                if (!ok) toast("ما انطبق الأمر");
                if (tab == 4 || tab == 2) show(tab);
            });
        });
    }

    private void apply() {
        float[] copy = set.clone();
        gl.queueEvent(() -> Core.set(vp.core, copy));
    }

    // ───────────── اللوحة الجانبية ─────────────

    private void show(int which) {
        if (which != tab) tool = 0;
        tab = which;
        for (int i = 0; i < tabs.getChildCount(); i++) paint((Button) tabs.getChildAt(i), i == which);
        panel.removeAllViews();
        handles();
        switch (which) {
            case 0: sculptTab(); break;
            case 1: maskTab(); break;
            case 2: editTab(); break;
            case 3: objectTab(); break;
            case 4: sceneTab(); break;
            default: viewTab();
        }
    }

    private void handles() {
        boolean on = tool >= 6;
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

    private void viewTab() {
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
        button("توسيط", () -> gl.queueEvent(() -> { vp.panX = vp.panY = 0; vp.dist = 4; }));
    }

    // ───────────── المشاريع والملفات ─────────────

    private File autosave() { return new File(getFilesDir(), "last.bud"); }

    private File versions() {
        File d = new File(getFilesDir(), "versions");
        d.mkdirs();
        return d;
    }

    private static byte[] read(File f) {
        if (!f.isFile()) return null;
        try (InputStream in = new FileInputStream(f)) {
            return all(in);
        } catch (IOException e) {
            return null;
        }
    }

    private static byte[] all(InputStream in) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[65536];
        for (int n; (n = in.read(buf)) > 0; ) {
            out.write(buf, 0, n);
            if (out.size() > 200_000_000) throw new IOException("الملف كبير");
        }
        return out.toByteArray();
    }

    /** نكتب بملف مؤقت وبعدين نبدله، حتى ما يتلف المشروع إذا طفى الجهاز */
    private static boolean write(File f, byte[] data) {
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
        File[] all = versions().listFiles((d, n) -> n.endsWith(".bud"));
        if (all == null || all.length == 0) { toast("ماكو نسخ محفوظة"); return; }
        Arrays.sort(all, (a, b) -> b.getName().compareTo(a.getName()));
        String[] names = new String[all.length];
        for (int i = 0; i < all.length; i++) names[i] = all[i].getName().replace(".bud", "");
        new AlertDialog.Builder(this).setTitle("النسخ المحفوظة").setItems(names, (d, i) -> open(read(all[i]))).show();
    }

    private void open(byte[] data) {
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
        Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
        startActivityForResult(i, 1);
    }

    private void pickExport() {
        String[] names = {"OBJ", "STL (طباعة ثلاثية)", "GLB (glTF)"};
        String[] ext = {"obj", "stl", "glb"};
        new AlertDialog.Builder(this).setTitle("تصدير").setItems(names, (d, k) -> {
            exportName = "bud." + ext[k];
            startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/octet-stream").putExtra(Intent.EXTRA_TITLE, exportName), 2);
        }).show();
    }

    @Override protected void onActivityResult(int request, int result, Intent data) {
        if (result != RESULT_OK || data == null || data.getData() == null) return;
        Uri uri = data.getData();
        if (request == 1) {
            String name = "";
            try (Cursor c = getContentResolver().query(uri, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
                if (c != null && c.moveToFirst()) name = c.getString(0);
            }
            try (InputStream in = getContentResolver().openInputStream(uri)) {
                byte[] bytes = all(in);
                String file = name;
                gl.queueEvent(() -> {
                    String error = Core.importFile(vp.core, file, bytes);
                    vp.refresh();
                    runOnUiThread(() -> toast(error.isEmpty() ? "انضاف للمشهد" : error));
                });
            } catch (IOException e) {
                toast("ما انقرا الملف");
            }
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
        // حفظ تلقائي: يرجع نفس المشهد من تفتح التطبيق
        gl.queueEvent(() -> write(autosave(), Core.save(vp.core)));
        super.onPause();
        gl.onPause();
    }

    @Override protected void onResume() { super.onResume(); gl.onResume(); }

    // ───────────── عناصر الواجهة ─────────────

    private int dp(int v) { return Math.round(v * getResources().getDisplayMetrics().density); }

    private void toast(String s) { Toast.makeText(this, s, Toast.LENGTH_SHORT).show(); }

    private TextView label(String s, int size, int color) {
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
        to.addView(b, new LinearLayout.LayoutParams(-2, dp(36)));
    }

    private void title(String s) {
        TextView t = label(s, 11, 0xFF9AA4B5);
        t.setPadding(0, dp(8), 0, dp(3));
        panel.addView(t);
    }

    private Button button(String text, Runnable r) {
        Button b = key(text, v -> r.run());
        panel.addView(b, new LinearLayout.LayoutParams(-1, dp(36)));
        return b;
    }

    private GridLayout grid(int columns) {
        GridLayout g = new GridLayout(this);
        g.setColumnCount(columns);
        g.setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
        panel.addView(g);
        return g;
    }

    private Button cell(GridLayout g, String text, int columns, View.OnClickListener l) {
        Button b = key(text, l);
        b.setPadding(0, 0, 0, 0);
        GridLayout.LayoutParams p = new GridLayout.LayoutParams();
        p.width = dp(214) / columns;
        p.height = dp(36);
        g.addView(b, p);
        return b;
    }

    private void commandCell(GridLayout g, String text, String name, float... args) {
        cell(g, text, g.getColumnCount(), v -> command(name, args));
    }

    private void amountCell(GridLayout g, String text, String name) {
        cell(g, text, g.getColumnCount(), v -> command(name, name.equals("loop_cut") ? 0.5f : editAmount));
    }

    private void commandButton(String text, String name, float... args) { button(text, () -> command(name, args)); }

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

    private interface Value { void set(float v); }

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
