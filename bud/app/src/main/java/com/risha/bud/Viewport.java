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
        /** إطار صورة الكاميرا على الشاشة أو null */
        void framing(float[] box);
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
    final float[] proj = new float[16], view = new float[16];
    private final float[] inv = new float[16];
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
    /** 0 صلب، 1 خامات، 2 مصير */
    int mode;
    /** ننظر من الكاميرا */
    boolean through;
    boolean quad;
    float frame;
    float[] state = new float[80];
    final float[] pivot = new float[3];
    final Shade shade = new Shade();
    /** الأضواء ونقاط المنحني على الشاشة */
    boolean marks;
    private float[] stage, lastBox;
    boolean playing;
    /** شغلة تحتاج سياق الرسم جاهز (التصيير)؛ تتنفذ ببداية إطار */
    volatile Runnable pending;
    volatile String rig = "{}";
    /** [عدد، أمام، لكل عظم 14 رقم، عدد نقاط المسار، النقاط] */
    private float[] bones = {0, 0, 0};
    boolean showBones;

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
        state = Core.state(core);
        bones = Core.bones(core);
        if (!playing) rig = Core.rig(core);
        if (!playing) frame = state[7];
        stage = null;
        String last = lines[lines.length - 1];
        history = last.isEmpty() ? new String[0] : last.split("\t");
        dirty = true;
    }

    /** بعد فتح مشروع: نرمي كل المخازن */
    void reset() {
        for (Gpu g : gpu.values()) release(g);
        gpu.clear();
        shade.forget();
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
        shade.create();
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
        Matrix.translateM(view, 0, -pivot[0], -pivot[1], -pivot[2]);
        if (through && !quad) cameraView(stageData(), aspect);
        Matrix.multiplyMM(mvp, 0, proj, 0, view, 0);
        Matrix.invertM(inv, 0, mvp, 0);
    }

    float[] stageData() {
        if (stage == null) stage = Core.scene(core, frame);
        return stage;
    }

    /** يعيد حساب بيانات الإطار بعد تغيير */
    void stale() { stage = null; }

    /** مستطيل صورة الكاميرا داخل الشاشة (x,y,w,h) بحسب نسبة التصيير */
    float[] passepartout() {
        float[] s = stageData();
        int at = 19 + (int) s[18] * 13;
        float want = s[at + 7] / s[at + 8], w = width, h = width / want;
        if (h > height) {
            h = height;
            w = h * want;
        }
        return new float[]{(width - w) / 2, (height - h) / 2, w, h};
    }

    /** مصفوفات الكاميرا من بيانات النواة. framed: نصغر حتى يبين إطار التصوير */
    private void cameraView(float[] s, float aspect) {
        Matrix.setLookAtM(view, 0, s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8]);
        float[] box = passepartout();
        float k = height / box[3];
        if (s[10] > 0.5f) {
            float half = s[11] / 2 * k;
            Matrix.orthoM(proj, 0, -half * aspect, half * aspect, -half, half, 0.05f, 60f);
        } else {
            float fov = (float) Math.toDegrees(2 * Math.atan(Math.tan(Math.toRadians(s[9]) / 2) * k));
            Matrix.perspectiveM(proj, 0, fov, aspect, 0.05f, 60f);
        }
    }

    /** عين وهدف العرض الحالي (لقفل الكاميرا على العرض) */
    float[] eyeTarget() {
        camera();
        float[] back = new float[16], e = new float[4], t = new float[4];
        Matrix.invertM(back, 0, view, 0);
        Matrix.multiplyMV(e, 0, back, 0, new float[]{0, 0, 0, 1}, 0);
        Matrix.multiplyMV(t, 0, back, 0, new float[]{0, 0, -dist, 1}, 0);
        return new float[]{e[0], e[1], e[2], t[0], t[1], t[2]};
    }

    /** يوسط العرض على المجسم النشط (all = الكل) */
    void frameObjects(boolean all) {
        int at = all ? 61 : 57;
        System.arraycopy(state, at, pivot, 0, 3);
        panX = panY = 0;
        dist = Math.max(1.2f, Math.min(20f, state[at + 3] * 2.6f));
    }

    private static final float[][] QUAD = {{0, 1.55f}, {0, 0}, {(float) -Math.PI / 2, 0}};

    /** بالعرض الرباعي: يضبط الكاميرا لربع ويرجع (x,y,w,h) من فوق */
    private int[] quadrant(int i) {
        int w = width / 2, h = height / 2;
        return new int[]{(i % 2) * w, (i / 2) * h, w, h};
    }

    /** شعاع من نقطة الشاشة: أصل واتجاه */
    float[] ray(float x, float y) {
        if (quad) {
            int i = (x >= width / 2 ? 1 : 0) + (y >= height / 2 ? 2 : 0);
            int[] q = quadrant(i);
            int fw = width, fh = height;
            float oy = yaw, op = pitch;
            boolean oo = ortho;
            if (i < 3) {
                yaw = QUAD[i][0];
                pitch = QUAD[i][1];
                ortho = true;
            }
            width = q[2];
            height = q[3];
            quad = false;
            float[] r = ray(x - q[0], y - q[1]);
            quad = true;
            width = fw;
            height = fh;
            yaw = oy;
            pitch = op;
            ortho = oo;
            return r;
        }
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

    /** تلوين بنقطة الشاشة */
    boolean paint(float x, float y, boolean start, int target) {
        if (!Core.paint(core, ray(x, y), start, target)) return false;
        shade.painted++;
        dirty = true;
        return true;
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
        Runnable job = pending;
        if (job != null) {
            pending = null;
            job.run();
        }
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, 0);
        if (quad) {
            int fw = width, fh = height;
            float oy = yaw, op = pitch;
            boolean oo = ortho;
            GLES30.glEnable(GLES30.GL_SCISSOR_TEST);
            for (int i = 0; i < 4; i++) {
                quad = false;
                width = fw;
                height = fh;
                quad = true;
                int[] q = quadrant(i);
                yaw = i < 3 ? QUAD[i][0] : oy;
                pitch = i < 3 ? QUAD[i][1] : op;
                ortho = i < 3 || oo;
                width = q[2];
                height = q[3];
                int gy = fh - q[1] - q[3];
                GLES30.glViewport(q[0], gy, q[2], q[3]);
                GLES30.glScissor(q[0] + 1, gy + 1, q[2] - 2, q[3] - 2);
                camera();
                solid();
                width = fw;
                height = fh;
            }
            GLES30.glDisable(GLES30.GL_SCISSOR_TEST);
            yaw = oy;
            pitch = op;
            ortho = oo;
            GLES30.glViewport(0, 0, width, height);
            camera();
        } else {
            GLES30.glViewport(0, 0, width, height);
            camera();
            if (mode == 0) solid();
            else shaded();
            drawOverlay();
            drawMarks();
            drawBones();
        }
        GLES30.glBindVertexArray(0);
        postHandles();
        float[] box = through && !quad ? passepartout() : null;
        if (!java.util.Arrays.equals(box, lastBox)) {
            lastBox = box;
            listener.framing(box);
        }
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

    /** يطلب رسمة كاملة بعد ما توقف الحركة */
    Runnable later;
    private long lastShade;

    private void shaded() {
        long now = System.nanoTime(), gap = now - lastShade;
        lastShade = now;
        // إطارات متتابعة وبطيئة = الجهاز متعب: نخفف ونكمل الجودة بعدين
        shade.lite = gap > 70_000_000L && gap < 400_000_000L;
        if (shade.lite && later != null) later.run();
        float[] eye = eyeTargetOnly();
        boolean cam = through;
        shade.draw(this, stageData(), view, proj, eye, 0.05f, 60f, cam ? stage[10] > 0.5f : ortho, 0, 0, 0, width, height, mode == 2, 1f);
        shade.lite = false;
    }

    private float[] eyeTargetOnly() {
        float[] back = new float[16], e = new float[4];
        Matrix.invertM(back, 0, view, 0);
        Matrix.multiplyMV(e, 0, back, 0, new float[]{0, 0, 0, 1}, 0);
        return e;
    }

    /** يصيّر إطار بحجم التصيير من الكاميرا ويرجع بكسلاته (السطر الأول جوه) */
    ByteBuffer render(float at, int w, int h) {
        int[] fbo = new int[1], tex = new int[1];
        GLES30.glGenFramebuffers(1, fbo, 0);
        GLES30.glGenTextures(1, tex, 0);
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, tex[0]);
        GLES30.glTexStorage2D(GLES30.GL_TEXTURE_2D, 1, GLES30.GL_RGBA8, w, h);
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, fbo[0]);
        GLES30.glFramebufferTexture2D(GLES30.GL_FRAMEBUFFER, GLES30.GL_COLOR_ATTACHMENT0, GLES30.GL_TEXTURE_2D, tex[0], 0);
        float[] first = Core.scene(core, at);
        int blur = (int) first[19 + (int) first[18] * 13 + 4];
        for (int k = 0; k < blur; k++) {
            float[] s = k == 0 ? first : Core.scene(core, at + k / (float) blur * 0.5f);
            Matrix.setLookAtM(view, 0, s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8]);
            if (s[10] > 0.5f) Matrix.orthoM(proj, 0, -s[11] / 2 * w / h, s[11] / 2 * w / h, -s[11] / 2, s[11] / 2, 0.05f, 60f);
            else Matrix.perspectiveM(proj, 0, s[9], w / (float) h, 0.05f, 60f);
            shade.draw(this, s, view, proj, new float[]{s[0], s[1], s[2]}, 0.05f, 60f, s[10] > 0.5f, fbo[0], 0, 0, w, h, true, 1f / (k + 1));
        }
        ByteBuffer out = direct(w * h * 4);
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, fbo[0]);
        GLES30.glReadPixels(0, 0, w, h, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, out);
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, 0);
        GLES30.glDeleteFramebuffers(1, fbo, 0);
        GLES30.glDeleteTextures(1, tex, 0);
        // عقد التركيب تنطبق على الصورة المصيرة
        if (new String(Core.panel(core)).contains("\"comp\":[{")) {
            byte[] rgba = new byte[w * h * 4];
            out.position(0);
            out.get(rgba);
            if (Core.composite(core, rgba, w, h)) {
                out.position(0);
                out.put(rgba);
            }
            out.position(0);
        }
        return out;
    }

    private void solid() {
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
    }

    /** أماكن الأضواء (أصفر) ونقاط المنحني (أزرق) */
    private void drawMarks() {
        if (!marks) return;
        float[] s = stageData();
        int lights = (int) s[18], curve = (int) state[67];
        if (lights + curve == 0) return;
        ByteBuffer b = direct((lights + curve) * 12);
        for (int i = 0; i < lights; i++) for (int k = 0; k < 3; k++) b.putFloat(s[19 + i * 13 + 1 + k]);
        for (int i = 0; i < curve * 3; i++) b.putFloat(state[68 + i]);
        b.flip();
        GLES30.glDisable(GLES30.GL_DEPTH_TEST);
        GLES30.glUseProgram(prog);
        GLES30.glUniformMatrix4fv(uMvp, 1, false, mvp, 0);
        GLES30.glBindVertexArray(overVao);
        GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, overBuf);
        GLES30.glBufferData(GLES30.GL_ARRAY_BUFFER, b.limit(), b, GLES30.GL_DYNAMIC_DRAW);
        GLES30.glEnableVertexAttribArray(0);
        GLES30.glVertexAttribPointer(0, 3, GLES30.GL_FLOAT, false, 12, 0);
        GLES30.glUniform1f(uSize, 22f);
        GLES30.glUniform4f(uFlat, 1f, 0.92f, 0.3f, 1);
        GLES30.glDrawArrays(GLES30.GL_POINTS, 0, lights);
        GLES30.glUniform4f(uFlat, 0.3f, 0.75f, 1f, 1);
        GLES30.glDrawArrays(GLES30.GL_POINTS, lights, curve);
    }

    private static void seg(ByteBuffer b, float[] a, float[] c) {
        for (float x : a) b.putFloat(x);
        for (float x : c) b.putFloat(x);
    }

    private static float[] mix(float[] o, float[] y, float[] x, float[] z, float u, float v, float w) {
        return new float[]{o[0] + y[0] * u + x[0] * v + z[0] * w, o[1] + y[1] * u + x[1] * v + z[1] * w, o[2] + y[2] * u + x[2] * v + z[2] * w};
    }

    private void lines(ByteBuffer b, float r, float g, float bl, int mode) {
        int n = b.position() / 12;
        if (n == 0) return;
        b.flip();
        GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, overBuf);
        GLES30.glBufferData(GLES30.GL_ARRAY_BUFFER, b.limit(), b, GLES30.GL_DYNAMIC_DRAW);
        GLES30.glVertexAttribPointer(0, 3, GLES30.GL_FLOAT, false, 12, 0);
        GLES30.glUniform4f(uFlat, r, g, bl, 1);
        GLES30.glDrawArrays(mode, 0, n);
        b.clear();
    }

    /** العظام بأشكالها ومسار الحركة */
    private void drawBones() {
        int count = (int) bones[0];
        if (!showBones || count == 0) return;
        if (bones[1] > 0.5f) GLES30.glDisable(GLES30.GL_DEPTH_TEST);
        else GLES30.glEnable(GLES30.GL_DEPTH_TEST);
        GLES30.glUseProgram(prog);
        GLES30.glUniformMatrix4fv(uMvp, 1, false, mvp, 0);
        GLES30.glBindVertexArray(overVao);
        GLES30.glEnableVertexAttribArray(0);
        ByteBuffer[] by = new ByteBuffer[5];
        for (int k = 0; k < 5; k++) by[k] = direct(count * 12 * 48);
        for (int i = 0; i < count; i++) {
            int at = 2 + i * 14;
            if (bones[at + 12] > 0.5f) continue;
            float[] h = {bones[at], bones[at + 1], bones[at + 2]}, t = {bones[at + 3], bones[at + 4], bones[at + 5]};
            float[] y = {t[0] - h[0], t[1] - h[1], t[2] - h[2]}, x = {bones[at + 6], bones[at + 7], bones[at + 8]};
            float len = (float) Math.sqrt(y[0] * y[0] + y[1] * y[1] + y[2] * y[2]) + 1e-6f;
            float[] z = {(x[1] * y[2] - x[2] * y[1]) / len, (x[2] * y[0] - x[0] * y[2]) / len, (x[0] * y[1] - x[1] * y[0]) / len};
            int color = bones[at + 13] > 0.5f ? 0 : bones[at + 9] > 0.5f ? 1 : bones[at + 10] > 1.5f ? 4 : bones[at + 10] > 0.5f ? 2 : 3;
            ByteBuffer b = by[color];
            int shape = (int) bones[at + 11];
            if (shape == 1) {
                for (int a = 0; a < 16; a++) {
                    double p = a * Math.PI / 8, q = (a + 1) * Math.PI / 8;
                    seg(b, mix(h, y, x, z, 0, .4f * (float) Math.cos(p), .4f * (float) Math.sin(p)), mix(h, y, x, z, 0, .4f * (float) Math.cos(q), .4f * (float) Math.sin(q)));
                }
                seg(b, h, t);
            } else if (shape == 2 || shape == 3) {
                float s = shape == 2 ? .25f : .18f;
                float[][] c = new float[8][];
                for (int a = 0; a < 8; a++) c[a] = mix(h, y, x, z, ((a & 1) == 0 ? -s : s), ((a & 2) == 0 ? -s : s), ((a & 4) == 0 ? -s : s));
                if (shape == 2) {
                    for (int a = 0; a < 8; a++) for (int d = 1; d < 8; d *= 2) if ((a & d) == 0) seg(b, c[a], c[a | d]);
                } else {
                    float[][] tips = {mix(h, y, x, z, s * 1.7f, 0, 0), mix(h, y, x, z, -s * 1.7f, 0, 0), mix(h, y, x, z, 0, s * 1.7f, 0), mix(h, y, x, z, 0, -s * 1.7f, 0), mix(h, y, x, z, 0, 0, s * 1.7f), mix(h, y, x, z, 0, 0, -s * 1.7f)};
                    for (int a = 0; a < 6; a++) for (int d = a + 1; d < 6; d++) if (d / 2 != a / 2) seg(b, tips[a], tips[d]);
                }
            } else if (shape == 4) {
                seg(b, h, t);
                seg(b, t, mix(h, y, x, z, .7f, .2f, 0));
                seg(b, t, mix(h, y, x, z, .7f, -.2f, 0));
                seg(b, t, mix(h, y, x, z, .7f, 0, .2f));
                seg(b, t, mix(h, y, x, z, .7f, 0, -.2f));
            } else {
                float[][] r = {mix(h, y, x, z, .18f, .12f, 0), mix(h, y, x, z, .18f, 0, .12f), mix(h, y, x, z, .18f, -.12f, 0), mix(h, y, x, z, .18f, 0, -.12f)};
                for (int a = 0; a < 4; a++) {
                    seg(b, h, r[a]);
                    seg(b, r[a], t);
                    seg(b, r[a], r[(a + 1) % 4]);
                }
            }
        }
        float[][] colors = {{1f, .65f, .1f}, {1f, .9f, .4f}, {.3f, .85f, 1f}, {.85f, .85f, .9f}, {.7f, .45f, .9f}};
        for (int k = 0; k < 5; k++) lines(by[k], colors[k][0], colors[k][1], colors[k][2], GLES30.GL_LINES);
        int path = 2 + count * 14;
        int points = (int) bones[path];
        if (points > 1) {
            ByteBuffer b = direct(points * 12);
            for (int i = 0; i < points * 3; i++) b.putFloat(bones[path + 1 + i]);
            lines(b, .3f, 1f, .5f, GLES30.GL_LINE_STRIP);
        }
    }

    private float[] screen(int at) {
        float[] p = new float[4];
        Matrix.multiplyMV(p, 0, mvp, 0, new float[]{bones[at], bones[at + 1], bones[at + 2], 1}, 0);
        if (p[3] <= 0) return null;
        return new float[]{(p[0] / p[3] + 1) * width / 2, (1 - p[1] / p[3]) * height / 2};
    }

    /** أقرب عظم للمسة: {رقمه، 0 رأسه أو 1 ذيله، x و y للرأس على الشاشة} أو null */
    float[] pickBone(float x, float y, float radius) {
        camera();
        float[] best = null;
        for (int i = 0; i < (int) bones[0]; i++) {
            int at = 2 + i * 14;
            if (bones[at + 12] > 0.5f) continue;
            float[] a = screen(at), b = screen(at + 3);
            if (a == null || b == null) continue;
            float dx = b[0] - a[0], dy = b[1] - a[1];
            float u = Math.max(0, Math.min(1, ((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy + 1e-6f)));
            float d = (float) Math.hypot(x - a[0] - dx * u, y - a[1] - dy * u);
            if (d < radius) {
                radius = d;
                best = new float[]{i, u > 0.5f ? 1 : 0, a[0], a[1]};
            }
        }
        return best;
    }

    /** اتجاه من الهدف نحو عينك (محور التدوير على الشاشة) */
    float[] toViewer() {
        camera();
        float[] back = new float[16], d = new float[4];
        Matrix.invertM(back, 0, view, 0);
        Matrix.multiplyMV(d, 0, back, 0, new float[]{0, 0, 1, 0}, 0);
        return d;
    }

    /** أقرب نقطة منحني للمسة، أو -1 */
    int curvePoint(float x, float y, float radius) {
        camera();
        int best = -1, n = (int) state[67];
        float[] p = new float[4];
        for (int i = 0; i < n; i++) {
            Matrix.multiplyMV(p, 0, mvp, 0, new float[]{state[68 + i * 3], state[69 + i * 3], state[70 + i * 3], 1}, 0);
            float d = (float) Math.hypot((p[0] / p[3] + 1) * width / 2 - x, (1 - p[1] / p[3]) * height / 2 - y);
            if (p[3] > 0 && d < radius) {
                radius = d;
                best = i;
            }
        }
        return best;
    }

    /** إزاحة بفضاء العالم لسحبة على الشاشة */
    float[] dragWorld(float dx, float dy) {
        camera();
        float k = dist * 0.63f / height;
        float[] back = new float[16], d = new float[4];
        Matrix.invertM(back, 0, view, 0);
        Matrix.multiplyMV(d, 0, back, 0, new float[]{dx * k, -dy * k, 0, 0}, 0);
        return d;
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
        GLES30.glUseProgram(prog);
        GLES30.glUniformMatrix4fv(uMvp, 1, false, mvp, 0);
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
        if (handles && !quad && over.length >= 4) {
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

    static int program(String vs, String fs) {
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
