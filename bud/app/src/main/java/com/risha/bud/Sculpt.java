package com.risha.bud;

import android.opengl.GLES30;
import android.opengl.GLSurfaceView;
import android.opengl.Matrix;
import android.os.SystemClock;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.ArrayList;
import java.util.Locale;
import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;

/** كل الشغل (المجسم والرسم) على خيط الرسم، فما يحتاج أقفال. */
final class Sculpt implements GLSurfaceView.Renderer {
    interface Out { void hud(String s); void results(String s); }

    // عدد تقسيمات وجه المكعب ← المثلثات = 12·n²
    static final int[] LEVELS = {41, 65, 91, 112, 158};

    volatile int brush = 0;           // 0 رفع، 1 تنعيم
    volatile boolean mirror = true;
    volatile float radius = 0.22f, strength = 0.5f;
    float yaw = 0.5f, pitch = 0.15f, dist = 3.6f;
    final ArrayList<float[]> touches = new ArrayList<>();
    private float dabX, dabY;         // آخر مكان انضربت بيه

    private final Out out;
    private long mesh;
    private int level = 1, width = 1, height = 1, prog, vao, vbo, ibo, count, uMvp, uView;
    private ByteBuffer vdata, ids;
    private final float[] proj = new float[16], view = new float[16], mvp = new float[16], inv = new float[16];
    private long frames, since = SystemClock.elapsedRealtime();
    private float strokeMs, fps;

    // الفحص التلقائي
    private int bench = -1, phase;
    private long phaseStart, phaseFrames, dabs;
    private float dabTotal, dabWorst, rotFps;
    private StringBuilder report;

    Sculpt(Out out) { this.out = out; }

    @Override public void onSurfaceCreated(GL10 gl, EGLConfig c) {
        prog = program(
            "#version 300 es\nlayout(location=0) in vec3 p; layout(location=1) in vec3 n;\n" +
            "uniform mat4 mvp; uniform mat4 view; out vec3 vn;\n" +
            "void main(){ vn = mat3(view) * n; gl_Position = mvp * vec4(p,1.0); }",
            "#version 300 es\nprecision mediump float; in vec3 vn; out vec4 o;\n" +
            "void main(){ vec3 n = normalize(vn); float d = max(dot(n, normalize(vec3(0.4,0.55,0.75))), 0.0);\n" +
            " vec3 c = vec3(0.62,0.60,0.58) * (0.32 + 0.72*d); c *= 0.6 + 0.4*clamp(n.z*1.6, 0.0, 1.0);\n" +
            " o = vec4(c, 1.0); }");
        uMvp = GLES30.glGetUniformLocation(prog, "mvp");
        uView = GLES30.glGetUniformLocation(prog, "view");
        int[] id = new int[3];
        GLES30.glGenVertexArrays(1, id, 0);
        vao = id[0];
        GLES30.glGenBuffers(2, id, 1);
        vbo = id[1];
        ibo = id[2];
        build(level);
    }

    @Override public void onSurfaceChanged(GL10 gl, int w, int h) {
        width = w;
        height = h;
        GLES30.glViewport(0, 0, w, h);
    }

    void build(int l) {
        level = l;
        if (mesh != 0) Core.free(mesh);
        mesh = Core.create(LEVELS[l]);
        int verts = Core.vertices(mesh), tris = Core.triangles(mesh);
        vdata = direct(verts * 24);
        ids = direct((verts / Core.CHUNK + 2) * 4);
        ByteBuffer index = direct(tris * 12);
        Core.fill(mesh, vdata, index);
        count = tris * 3;
        GLES30.glBindVertexArray(vao);
        GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, vbo);
        GLES30.glBufferData(GLES30.GL_ARRAY_BUFFER, verts * 24, vdata, GLES30.GL_DYNAMIC_DRAW);
        GLES30.glBindBuffer(GLES30.GL_ELEMENT_ARRAY_BUFFER, ibo);
        GLES30.glBufferData(GLES30.GL_ELEMENT_ARRAY_BUFFER, tris * 12, index, GLES30.GL_STATIC_DRAW);
        for (int a = 0; a < 2; a++) {
            GLES30.glEnableVertexAttribArray(a);
            GLES30.glVertexAttribPointer(a, 3, GLES30.GL_FLOAT, false, 24, a * 12);
        }
        GLES30.glBindVertexArray(0);
    }

    int level() { return level; }

    private void camera() {
        float aspect = width / (float) height;
        Matrix.perspectiveM(proj, 0, 35f, aspect, 0.1f, 20f);
        Matrix.setIdentityM(view, 0);
        Matrix.translateM(view, 0, 0, 0, -dist);
        Matrix.rotateM(view, 0, (float) Math.toDegrees(pitch), 1, 0, 0);
        Matrix.rotateM(view, 0, (float) Math.toDegrees(yaw), 0, 1, 0);
        Matrix.multiplyMM(mvp, 0, proj, 0, view, 0);
        Matrix.invertM(inv, 0, mvp, 0);
    }

    /** ضربة تحت نقطة الشاشة؛ ترجع false إذا ما لمست المجسم */
    boolean dab(float x, float y, float r, float s, int kind) {
        camera();
        float nx = 2 * x / width - 1, ny = 1 - 2 * y / height;
        float[] a = new float[4], b = new float[4];
        Matrix.multiplyMV(a, 0, inv, 0, new float[]{nx, ny, -1, 1}, 0);
        Matrix.multiplyMV(b, 0, inv, 0, new float[]{nx, ny, 1, 1}, 0);
        float ox = a[0] / a[3], oy = a[1] / a[3], oz = a[2] / a[3];
        float dx = b[0] / b[3] - ox, dy = b[1] / b[3] - oy, dz = b[2] / b[3] - oz;
        float len = (float) Math.sqrt(dx * dx + dy * dy + dz * dz);
        long t = System.nanoTime();
        int n = Core.stroke(mesh, ox, oy, oz, dx / len, dy / len, dz / len, r, s, kind, mirror, vdata, ids);
        if (n > 0) {
            GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, vbo);
            int size = Core.CHUNK * 24;
            for (int i = 0; i < n; i++) {
                int from = ids.getInt(i * 4) * size;
                vdata.limit(Math.min(from + size, vdata.capacity()));
                vdata.position(from);
                GLES30.glBufferSubData(GLES30.GL_ARRAY_BUFFER, from, vdata.remaining(), vdata);
                vdata.clear();
            }
        }
        strokeMs = (System.nanoTime() - t) / 1e6f;
        return n >= 0;
    }

    /** أول لمسة: ضربة وحدة ونحفظ مكانها */
    boolean begin(float x, float y) {
        dabX = x;
        dabY = y;
        return dab(x, y, radius, strength, brush);
    }

    /** ضربات بمسافة ثابتة (ربع نصف قطر الفرشاة على الشاشة) حتى ما تتكدس وتطلع حادة */
    private void drag(float x, float y) {
        float onScreen = radius * height / 2f / (0.315f * Math.max(dist - 1f, 0.5f));
        float step = Math.max(4f, onScreen * 0.25f);
        float d = (float) Math.hypot(x - dabX, y - dabY);
        for (int k = 0; k < 8 && d >= step; k++) {
            dabX += (x - dabX) * step / d;
            dabY += (y - dabY) * step / d;
            dab(dabX, dabY, radius, strength, brush);
            d -= step;
        }
    }

    void startBench() {
        report = new StringBuilder();
        bench = 0;
        nextPhase(0);
    }

    private void nextPhase(int p) {
        phase = p;
        if (p == 0) {
            long t = System.nanoTime();
            yaw = 0.5f;
            pitch = 0.15f;
            dist = 3.6f;
            build(bench);
            report.append(String.format(Locale.US, "\u200F%d ألف — بناء %.0f", Core.triangles(mesh) / 1000, (System.nanoTime() - t) / 1e6f));
        }
        phaseStart = SystemClock.elapsedRealtime();
        phaseFrames = 0;
        dabs = 0;
        dabTotal = 0;
        dabWorst = 0;
    }

    private void benchStep() {
        long ms = SystemClock.elapsedRealtime() - phaseStart;
        phaseFrames++;
        if (phase == 0) {                     // دوران
            yaw += 0.03f;
        } else {                              // نحت متواصل بدائرة على وجه المجسم
            double a = ms / 260.0;
            if (dab(width / 2f + (float) Math.cos(a) * height * 0.17f, height / 2f + (float) Math.sin(a) * height * 0.17f,
                    0.16f, 0.25f, (ms / 1500) % 2 == 0 ? 0 : 1)) {
                dabs++;
                dabTotal += strokeMs;
                dabWorst = Math.max(dabWorst, strokeMs);
            }
        }
        if (ms < 4000) return;
        float f = phaseFrames * 1000f / ms;
        if (phase == 0) {
            rotFps = f;
            nextPhase(1);
            return;
        }
        report.append(String.format(Locale.US, " — دوران %.0f — نحت %.0f — ضربة %.1f\n",
                rotFps, f, dabs > 0 ? dabTotal / dabs : -1f));
        android.util.Log.i("BUD", report.toString());
        if (++bench < LEVELS.length) {
            nextPhase(0);
        } else {
            bench = -1;
            build(1);
            out.results(report.toString());
        }
    }

    @Override public void onDrawFrame(GL10 gl) {
        ArrayList<float[]> now;
        synchronized (touches) {
            now = new ArrayList<>(touches);
            touches.clear();
        }
        if (bench >= 0) benchStep();
        else {
            for (float[] p : now) drag(p[0], p[1]);
        }
        camera();
        GLES30.glClearColor(0.11f, 0.12f, 0.14f, 1);
        GLES30.glEnable(GLES30.GL_DEPTH_TEST);
        GLES30.glEnable(GLES30.GL_CULL_FACE);
        GLES30.glClear(GLES30.GL_COLOR_BUFFER_BIT | GLES30.GL_DEPTH_BUFFER_BIT);
        GLES30.glUseProgram(prog);
        GLES30.glUniformMatrix4fv(uMvp, 1, false, mvp, 0);
        GLES30.glUniformMatrix4fv(uView, 1, false, view, 0);
        GLES30.glBindVertexArray(vao);
        GLES30.glDrawElements(GLES30.GL_TRIANGLES, count, GLES30.GL_UNSIGNED_INT, 0);
        GLES30.glBindVertexArray(0);

        frames++;
        long t = SystemClock.elapsedRealtime();
        if (t - since >= 500) {
            fps = frames * 1000f / (t - since);
            frames = 0;
            since = t;
            out.hud(String.format(Locale.US, "%.0f إطار/ث  •  %d ألف مثلث  •  ضربة %.1f ms%s", fps, count / 3000, strokeMs,
                    bench >= 0 ? "  •  الفحص " + (bench + 1) + "/" + LEVELS.length : ""));
        }
    }

    boolean benching() { return bench >= 0; }

    private static ByteBuffer direct(int bytes) { return ByteBuffer.allocateDirect(bytes).order(ByteOrder.nativeOrder()); }

    private static int program(String vs, String fs) {
        int p = GLES30.glCreateProgram();
        for (int k = 0; k < 2; k++) {
            int s = GLES30.glCreateShader(k == 0 ? GLES30.GL_VERTEX_SHADER : GLES30.GL_FRAGMENT_SHADER);
            GLES30.glShaderSource(s, k == 0 ? vs : fs);
            GLES30.glCompileShader(s);
            int[] ok = new int[1];
            GLES30.glGetShaderiv(s, GLES30.GL_COMPILE_STATUS, ok, 0);
            if (ok[0] == 0) throw new IllegalStateException(GLES30.glGetShaderInfoLog(s));
            GLES30.glAttachShader(p, s);
        }
        GLES30.glLinkProgram(p);
        return p;
    }
}
