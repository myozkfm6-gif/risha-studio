package com.risha.bud;

import android.opengl.GLES30;
import android.opengl.GLSurfaceView;
import android.opengl.Matrix;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.ArrayList;
import java.util.HashMap;
import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;

/** الرسم والكاميرا. كل الدوال تنستدعى من خيط الرسم. */
final class Viewport implements GLSurfaceView.Renderer {
    interface Listener {
        void changed(String info, float fps);
        /** مقابض وضع المجسم على الشاشة: المركز ثم رأس كل محور (x,y)، أو null */
        void gizmo(float[] points);
    }

    static final class Obj {
        int id, version, verts, tris;
        String name, collection;
        boolean visible;
    }

    private static final class Gpu {
        int version = -1;
        final int[] vao = new int[2], buf = new int[3];
        int tris;
        ByteBuffer vbo;
    }

    long core;
    float yaw = 0.5f, pitch = 0.2f, dist = 4f, panX, panY;
    boolean wire, xray, grid = true, ortho, matcap = true;
    int width = 1, height = 1, active;
    boolean local;
    int selected, steps;
    final ArrayList<Obj> objects = new ArrayList<>();
    String[] history = new String[0];
    private final Listener listener;
    private final HashMap<Integer, Gpu> gpu = new HashMap<>();
    private final float[] proj = new float[16], view = new float[16], inv = new float[16];
    final float[] mvp = new float[16];
    private ByteBuffer ids = direct(4096 * 4);
    private int prog, uMvp, uView, uFlat, uAlpha, uMode, gridVao, gridCount;
    private long since = System.nanoTime();
    private int frames;
    private float fps;
    private boolean dirty = true;
    /** نعرض مقابض المجسم */
    boolean handles;
    private float[] over = new float[4], lastHandles;
    private int overVao, overBuf, uSize;
    static final float ARM = 0.8f;

    Viewport(Listener l) { listener = l; }

    static ByteBuffer direct(int bytes) { return ByteBuffer.allocateDirect(Math.max(4, bytes)).order(ByteOrder.nativeOrder()); }

    /** يقرا حالة المشهد من النواة */
    void refresh() {
        String[] lines = Core.info(core).split("\n", -1);
        String[] head = lines[0].split("\t");
        active = Integer.parseInt(head[0]);
        local = head[1].equals("1");
        selected = Integer.parseInt(head[2]);
        steps = Integer.parseInt(head[3]);
        objects.clear();
        for (int i = 1; i < lines.length - 1; i++) {
            String[] f = lines[i].split("\t", -1);
            Obj o = new Obj();
            o.id = Integer.parseInt(f[0]);
            o.name = f[1];
            o.visible = f[2].equals("1");
            o.version = Integer.parseInt(f[3]);
            o.verts = Integer.parseInt(f[4]);
            o.tris = Integer.parseInt(f[5]);
            o.collection = f[6];
            objects.add(o);
        }
        over = Core.overlay(core);
        String last = lines[lines.length - 1];
        history = last.isEmpty() ? new String[0] : last.split("\t");
        dirty = true;
    }

    /** بعد فتح مشروع: نرمي كل المخازن */
    void reset() {
        for (Gpu g : gpu.values()) release(g);
        gpu.clear();
        refresh();
    }

    @Override public void onSurfaceCreated(GL10 gl, EGLConfig c) {
        gpu.clear();
        prog = program(
            "#version 300 es\nlayout(location=0) in vec3 p; layout(location=1) in vec3 n; layout(location=2) in vec2 a;\n" +
            "uniform mat4 mvp; uniform mat4 view; uniform float size; out vec3 vn; out vec2 va;\n" +
            "void main(){ vn = mat3(view) * n; va = a; gl_PointSize = size; gl_Position = mvp * vec4(p,1.0); }",
            "#version 300 es\nprecision mediump float; in vec3 vn; in vec2 va; uniform vec4 flatColor; uniform float alpha; uniform int mode; out vec4 o;\n" +
            "void main(){\n" +
            " if (flatColor.a > 0.0) { o = flatColor; return; }\n" +
            " vec3 n = normalize(vn); if (!gl_FrontFacing) n = -n;\n" +
            " vec3 base = vec3(0.62,0.60,0.58);\n" +
            " if (va.y > 0.5) { float h = fract(va.y * 0.61803); base = 0.45 + 0.3 * cos(6.2831 * (h + vec3(0.0,0.33,0.67))); }\n" +
            " if (va.y < -0.5) base = vec3(0.95,0.62,0.22);\n" +
            " float d = max(dot(n, normalize(vec3(0.4,0.55,0.75))), 0.0);\n" +
            " vec3 c = base * (0.30 + 0.72*d);\n" +
            " if (mode == 1) { c *= 0.6 + 0.4*clamp(n.z*1.6, 0.0, 1.0); c += pow(max(dot(n, normalize(vec3(0.25,0.45,1.0))),0.0), 24.0) * 0.18; }\n" +
            " c *= 1.0 - 0.55 * va.x;\n" +
            " o = vec4(c, alpha); }");
        uMvp = GLES30.glGetUniformLocation(prog, "mvp");
        uView = GLES30.glGetUniformLocation(prog, "view");
        uFlat = GLES30.glGetUniformLocation(prog, "flatColor");
        uAlpha = GLES30.glGetUniformLocation(prog, "alpha");
        uMode = GLES30.glGetUniformLocation(prog, "mode");
        uSize = GLES30.glGetUniformLocation(prog, "size");
        int[] id = new int[2];
        GLES30.glGenVertexArrays(1, id, 0);
        GLES30.glGenBuffers(1, id, 1);
        overVao = id[0];
        overBuf = id[1];
        buildGrid();
        dirty = true;
    }

    private void buildGrid() {
        ByteBuffer b = direct(21 * 2 * 2 * 12);
        for (int i = -10; i <= 10; i++) {
            float k = i * 0.25f;
            for (float v : new float[]{k, -1.3f, -2.5f, k, -1.3f, 2.5f, -2.5f, -1.3f, k, 2.5f, -1.3f, k}) b.putFloat(v);
        }
        gridCount = b.position() / 12;
        b.flip();
        int[] id = new int[2];
        GLES30.glGenVertexArrays(1, id, 0);
        GLES30.glGenBuffers(1, id, 1);
        gridVao = id[0];
        GLES30.glBindVertexArray(gridVao);
        GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, id[1]);
        GLES30.glBufferData(GLES30.GL_ARRAY_BUFFER, b.limit(), b, GLES30.GL_STATIC_DRAW);
        GLES30.glEnableVertexAttribArray(0);
        GLES30.glVertexAttribPointer(0, 3, GLES30.GL_FLOAT, false, 12, 0);
        GLES30.glBindVertexArray(0);
    }

    @Override public void onSurfaceChanged(GL10 gl, int w, int h) {
        width = w;
        height = h;
        GLES30.glViewport(0, 0, w, h);
    }

    void camera() {
        float aspect = width / (float) height;
        if (ortho) {
            float s = dist * 0.315f;
            Matrix.orthoM(proj, 0, -s * aspect, s * aspect, -s, s, 0.05f, 60f);
        } else {
            Matrix.perspectiveM(proj, 0, 35f, aspect, 0.05f, 60f);
        }
        Matrix.setIdentityM(view, 0);
        Matrix.translateM(view, 0, panX, panY, -dist);
        Matrix.rotateM(view, 0, (float) Math.toDegrees(pitch), 1, 0, 0);
        Matrix.rotateM(view, 0, (float) Math.toDegrees(yaw), 0, 1, 0);
        Matrix.multiplyMM(mvp, 0, proj, 0, view, 0);
        Matrix.invertM(inv, 0, mvp, 0);
    }

    /** شعاع من نقطة الشاشة: أصل واتجاه */
    float[] ray(float x, float y) {
        camera();
        float nx = 2 * x / width - 1, ny = 1 - 2 * y / height;
        float[] a = new float[4], b = new float[4];
        Matrix.multiplyMV(a, 0, inv, 0, new float[]{nx, ny, -1, 1}, 0);
        Matrix.multiplyMV(b, 0, inv, 0, new float[]{nx, ny, 1, 1}, 0);
        float[] r = new float[6];
        float len = 0;
        for (int i = 0; i < 3; i++) {
            r[i] = a[i] / a[3];
            r[i + 3] = b[i] / b[3] - r[i];
            len += r[i + 3] * r[i + 3];
        }
        for (int i = 3; i < 6; i++) r[i] /= (float) Math.sqrt(len);
        return r;
    }

    /** ضربة لمس: ترفع للكرت بس الدفعات الي تغيرت */
    boolean stroke(int phase, float x, float y, float pressure, float tilt) {
        Obj o = objects.get(active);
        Gpu g = gpu.get(o.id);
        if (g == null || g.version != o.version) g = upload(active, o);
        float[] r = new float[0];
        if (phase != 2) {
            r = java.util.Arrays.copyOf(ray(x, y), 8);
            r[6] = pressure;
            r[7] = tilt;
        }
        int n = Core.stroke(core, phase, r, g.vbo, ids);
        if (n > 0) {
            GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, g.buf[0]);
            int size = Core.CHUNK * Core.STRIDE;
            for (int i = 0; i < n; i++) {
                int from = ids.getInt(i * 4) * size;
                g.vbo.limit(Math.min(from + size, g.vbo.capacity()));
                g.vbo.position(from);
                GLES30.glBufferSubData(GLES30.GL_ARRAY_BUFFER, from, g.vbo.remaining(), g.vbo);
                g.vbo.clear();
            }
        } else if (n == 0) {
            refresh();
        }
        return n >= 0;
    }

    private void release(Gpu g) {
        GLES30.glDeleteVertexArrays(2, g.vao, 0);
        GLES30.glDeleteBuffers(3, g.buf, 0);
    }

    private Gpu upload(int index, Obj o) {
        Gpu g = gpu.get(o.id);
        if (g == null) {
            g = new Gpu();
            GLES30.glGenVertexArrays(2, g.vao, 0);
            GLES30.glGenBuffers(3, g.buf, 0);
            gpu.put(o.id, g);
        }
        g.vbo = direct(o.verts * Core.STRIDE);
        ByteBuffer ibo = direct(o.tris * 12), lines = direct(o.tris * 24);
        Core.fill(core, index, g.vbo, ibo, lines);
        if (ids.capacity() < (o.verts / Core.CHUNK + 2) * 4) ids = direct((o.verts / Core.CHUNK + 2) * 8);
        GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, g.buf[0]);
        GLES30.glBufferData(GLES30.GL_ARRAY_BUFFER, o.verts * Core.STRIDE, g.vbo, GLES30.GL_DYNAMIC_DRAW);
        for (int k = 0; k < 2; k++) {
            GLES30.glBindVertexArray(g.vao[k]);
            GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, g.buf[0]);
            int[] size = {3, 3, 2}, off = {0, 12, 24};
            for (int a = 0; a < 3; a++) {
                GLES30.glEnableVertexAttribArray(a);
                GLES30.glVertexAttribPointer(a, size[a], GLES30.GL_FLOAT, false, Core.STRIDE, off[a]);
            }
            GLES30.glBindBuffer(GLES30.GL_ELEMENT_ARRAY_BUFFER, g.buf[k + 1]);
            ByteBuffer e = k == 0 ? ibo : lines;
            GLES30.glBufferData(GLES30.GL_ELEMENT_ARRAY_BUFFER, e.capacity(), e, GLES30.GL_STATIC_DRAW);
        }
        GLES30.glBindVertexArray(0);
        g.tris = o.tris;
        g.version = o.version;
        return g;
    }

    @Override public void onDrawFrame(GL10 gl) {
        camera();
        GLES30.glClearColor(0.11f, 0.12f, 0.14f, 1);
        GLES30.glClear(GLES30.GL_COLOR_BUFFER_BIT | GLES30.GL_DEPTH_BUFFER_BIT);
        GLES30.glEnable(GLES30.GL_DEPTH_TEST);
        GLES30.glUseProgram(prog);
        GLES30.glUniformMatrix4fv(uMvp, 1, false, mvp, 0);
        GLES30.glUniformMatrix4fv(uView, 1, false, view, 0);
        GLES30.glUniform1i(uMode, matcap ? 1 : 0);
        if (grid) {
            GLES30.glUniform4f(uFlat, 0.24f, 0.26f, 0.30f, 1);
            GLES30.glBindVertexArray(gridVao);
            GLES30.glDrawArrays(GLES30.GL_LINES, 0, gridCount);
        }
        if (xray) {
            GLES30.glEnable(GLES30.GL_BLEND);
            GLES30.glBlendFunc(GLES30.GL_SRC_ALPHA, GLES30.GL_ONE_MINUS_SRC_ALPHA);
            GLES30.glDisable(GLES30.GL_DEPTH_TEST);
        }
        GLES30.glEnable(GLES30.GL_POLYGON_OFFSET_FILL);
        GLES30.glPolygonOffset(1, 1);
        for (int i = 0; i < objects.size(); i++) {
            Obj o = objects.get(i);
            if (!o.visible || (local && i != active)) continue;
            Gpu g = gpu.get(o.id);
            if (g == null || g.version != o.version) g = upload(i, o);
            GLES30.glUniform4f(uFlat, 0, 0, 0, 0);
            GLES30.glUniform1f(uAlpha, xray ? 0.35f : (i == active ? 1f : 0.999f));
            GLES30.glBindVertexArray(g.vao[0]);
            GLES30.glDrawElements(GLES30.GL_TRIANGLES, g.tris * 3, GLES30.GL_UNSIGNED_INT, 0);
            if (wire) {
                GLES30.glUniform4f(uFlat, 0.05f, 0.06f, 0.08f, 1);
                GLES30.glBindVertexArray(g.vao[1]);
                GLES30.glDrawElements(GLES30.GL_LINES, g.tris * 6, GLES30.GL_UNSIGNED_INT, 0);
            }
        }
        GLES30.glDisable(GLES30.GL_POLYGON_OFFSET_FILL);
        GLES30.glDisable(GLES30.GL_BLEND);
        drawOverlay();
        GLES30.glBindVertexArray(0);
        postHandles();
        frames++;
        long t = System.nanoTime();
        if (dirty || t - since > 1_000_000_000L) {
            if (t - since > 200_000_000L) {
                fps = frames * 1e9f / (t - since);
                frames = 0;
                since = t;
            }
            dirty = false;
            listener.changed(summary(), fps);
        }
    }

    /** خطوط الطوبولوجيا الجديدة والرؤوس المحددة، فوق كل شي */
    private void drawOverlay() {
        int floats = over.length - 4;
        if (floats <= 0) return;
        ByteBuffer b = direct(floats * 4);
        for (int i = 4; i < over.length; i++) b.putFloat(over[i]);
        b.flip();
        int lines = (int) over[0], total = floats / 3;
        GLES30.glDisable(GLES30.GL_DEPTH_TEST);
        GLES30.glBindVertexArray(overVao);
        GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, overBuf);
        GLES30.glBufferData(GLES30.GL_ARRAY_BUFFER, floats * 4, b, GLES30.GL_DYNAMIC_DRAW);
        GLES30.glEnableVertexAttribArray(0);
        GLES30.glVertexAttribPointer(0, 3, GLES30.GL_FLOAT, false, 12, 0);
        GLES30.glUniform4f(uFlat, 0.2f, 0.95f, 0.6f, 1);
        GLES30.glDrawArrays(GLES30.GL_LINES, 0, lines);
        GLES30.glUniform1f(uSize, 14f);
        GLES30.glUniform4f(uFlat, 1f, 0.7f, 0.15f, 1);
        GLES30.glDrawArrays(GLES30.GL_POINTS, lines, total - lines);
        GLES30.glEnable(GLES30.GL_DEPTH_TEST);
    }

    private void postHandles() {
        float[] out = null;
        if (handles && over.length >= 4) {
            out = new float[8];
            float[] p = new float[4];
            for (int i = 0; i < 4; i++) {
                float[] w = {over[1], over[2], over[3], 1};
                if (i > 0) w[i - 1] += ARM;
                Matrix.multiplyMV(p, 0, mvp, 0, w, 0);
                float k = Math.max(p[3], 1e-4f);
                out[i * 2] = (p[0] / k + 1) * 0.5f * width;
                out[i * 2 + 1] = (1 - p[1] / k) * 0.5f * height;
            }
        }
        if (!java.util.Arrays.equals(out, lastHandles)) {
            lastHandles = out;
            listener.gizmo(out);
        }
    }

    private String summary() {
        if (objects.isEmpty()) return "";
        Obj o = objects.get(active);
        return o.name + "  •  " + o.tris + " مثلث" + (selected > 0 ? "  •  محدد " + selected : "");
    }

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
