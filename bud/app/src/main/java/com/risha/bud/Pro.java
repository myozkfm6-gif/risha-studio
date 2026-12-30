package com.risha.bud;

import android.app.AlertDialog;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.net.Uri;
import android.opengl.Matrix;
import android.provider.DocumentsContract;
import android.widget.EditText;
import android.widget.GridLayout;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** العقد (خامة، محاكاة، تركيب)، التلوين الإسقاطي، UDIM، قناع المجسمات، كتالوج الأصول، والإضافات */
final class Pro {
    static final int PROJECT = 10, UDIM = 11, MATTES = 12, MAP = 13;

    private static void pick(MainActivity a, String title, String[] items, java.util.function.IntConsumer done) {
        if (items.length == 0) { a.toast("القائمة فارغة"); return; }
        new AlertDialog.Builder(a).setTitle(title).setItems(items, (d, i) -> done.accept(i)).show();
    }

    private static void ask(MainActivity a, String title, String now, java.util.function.Consumer<String> done, boolean lines) {
        EditText e = new EditText(a);
        e.setText(now);
        e.setSingleLine(!lines);
        if (lines) e.setMinLines(6);
        new AlertDialog.Builder(a).setTitle(title).setView(e).setPositiveButton("تمام", (d, w) -> done.accept(e.getText().toString())).show();
    }

    private static float number(String s, float fallback) {
        try {
            return Float.parseFloat(s.trim());
        } catch (NumberFormatException e) {
            return fallback;
        }
    }

    private static final String[] NODES = {"لون", "ضوضاء", "مربعات", "تدرج", "مزج", "ضرب", "جمع", "عكس", "منحدر ألوان", "خاصية"};
    private static final String[] COMP = {"تغويش", "توهج", "إطار مظلم", "إضاءة", "تباين", "إشباع", "دفء", "حبيبات", "حدة", "انزياح ألوان"};
    private static final String[] ZONES = {"ذوبان", "انجراف بالضوضاء", "تنعيم متزايد", "نمو", "تموج"};

    static void show(MainActivity a, JSONObject j) throws JSONException {
        a.title("عقد الخامة (الناتج آخر عقدة)");
        JSONArray nodes = j.getJSONArray("shader");
        for (int i = 0; i < nodes.length(); i++) {
            JSONObject n = nodes.getJSONObject(i);
            final int k = i;
            String text = i + ") " + NODES[n.getInt("kind") % NODES.length] + "  أ=" + n.getInt("a") + " ب=" + n.getInt("b") + " قيمة=" + n.getDouble("value");
            a.button(text, () -> pick(a, "العقدة " + k, new String[]{"المدخل أ…", "المدخل ب…", "القيمة…", "خذ لون الفرشاة", "احذف"}, what -> {
                if (what == 3) a.command("sh_set", k, 3);
                else if (what == 4) a.command("sh_delete", k);
                else ask(a, what == 2 ? "القيمة" : "رقم العقدة (-1 بدون)", "", s -> a.command("sh_set", k, what, number(s, -1)), false);
            }));
        }
        GridLayout g = a.grid(2);
        a.cell(g, "+ عقدة…", 2, v -> pick(a, "نوع العقدة", NODES, x -> a.command("sh_add", x)));
        a.commandCell(g, "طبّق على المجسم", "shader_apply", 0);

        a.title("منطقة محاكاة (كل إطار يبني على قبله)");
        GridLayout z = a.grid(2);
        for (int i = 0; i < ZONES.length; i++) {
            final int k = i;
            a.cell(z, ZONES[i], 2, v -> ask(a, "القوة (0 إلى 2)", "0.6", s -> a.command("sim_zone", k, number(s, 0.6f)), false));
        }
        a.commandCell(z, "ثبّت الإطار الحالي", "sim_zone_apply");

        a.title("عقد التركيب (على التصيير)");
        JSONArray comp = j.getJSONArray("comp");
        for (int i = 0; i < comp.length(); i++) {
            final int k = i;
            a.button(COMP[comp.getJSONObject(i).getInt("kind") % COMP.length] + " " + comp.getJSONObject(i).getDouble("amount") + "  (اضغط للحذف)", () -> a.command("comp_delete", k));
        }
        a.button("+ عقدة تركيب…", () -> pick(a, "نوع العقدة", COMP, x -> ask(a, "القوة", "0.5", s -> a.command("comp_add", x, number(s, 0.5f)), false)));

        a.title("تلوين إسقاطي ونسيج");
        a.button("أسقط صورة من هذي الزاوية…", () -> a.startActivityForResult(
            new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*"), PROJECT));
        a.button("صدّر قطع UDIM (أربع صور)…", () -> a.startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), UDIM));
        a.button("صدّر قناع لكل مجسم (Cryptomatte)…", () -> a.startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), MATTES));

        a.title("خامات متقدمة (المجسم النشط)");
        int res = j.getInt("texres");
        a.button("دقة النسيج: " + (res == 0 ? "ماكو نسيج" : res + "×" + res), () -> {
            String[] sizes = {"256", "512", "1024", "2048"};
            pick(a, "دقة النسيج", sizes, i -> a.command("texture_res", Integer.parseInt(sizes[i])));
        });
        String[] maps = {"خشونة", "معدنية", "عمودي (Normal)"};
        a.button("خريطة من صورة…", () -> pick(a, "أي خريطة؟", maps, i -> {
            mapKind = i;
            a.startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*"), MAP);
        }));
        a.button("خريطة من سطوع النسيج…", () -> pick(a, "أي خريطة؟", maps, i -> a.command("map_make", i, 3)));
        a.commandButton("امسح الخرائط", "map_clear");
        a.commit("نفاذ الضوء (الشفافية الجلدية)", (float) j.getDouble("translucency"), 0, 1, v -> a.command("translucency", v));

        a.title("نسخ خفيفة (Instancing): " + j.getInt("instances"));
        a.button("انثر نسخ…", () -> ask(a, "العدد ثم المسافة", "12 1.5", s -> {
            String[] p = s.trim().split("\\s+");
            a.command("instance_add", number(p[0], 12), p.length > 1 ? number(p[1], 1.5f) : 1.5f, 1, 0.2f);
        }, false));
        GridLayout c = a.grid(2);
        a.commandCell(c, "حوّلها مجسمات", "instance_realize");
        a.commandCell(c, "امسح النسخ", "instance_clear");

        library(a, j.getString("source"));
        plugins(a);
    }

    // ───────────── كتالوج الأصول ─────────────

    private static File folder(MainActivity a, String name) {
        File f = new File(a.getFilesDir(), name);
        f.mkdirs();
        return f;
    }

    private static String clean(String name) {
        String s = name.trim().replaceAll("[/\\\\:\\u0000]", "_");
        while (s.startsWith(".")) s = s.substring(1);
        return s.length() > 40 ? s.substring(0, 40) : s;
    }

    private static String[] list(File dir) {
        String[] names = dir.list();
        if (names == null) return new String[0];
        Arrays.sort(names);
        return names;
    }

    private static byte[] read(File f) throws IOException {
        try (InputStream in = new FileInputStream(f)) {
            return MainActivity.all(in);
        }
    }

    private static void write(File f, byte[] data) throws IOException {
        try (OutputStream out = new FileOutputStream(f)) {
            out.write(data);
        }
    }

    private static void library(MainActivity a, String source) {
        a.title("كتالوج الأصول (مكتبة مربوطة)");
        if (!source.isEmpty()) {
            a.button("حدّث «" + source + "» من المكتبة", () -> bring(a, source));
        }
        a.button("احفظ المجسم النشط بالكتالوج…", () -> ask(a, "القسم/الاسم", "عام/أصل", s -> {
            String[] parts = s.split("/", 2);
            String group = clean(parts.length > 1 ? parts[0] : "عام"), name = clean(parts[parts.length - 1]);
            if (group.isEmpty() || name.isEmpty()) { a.toast("الاسم فارغ"); return; }
            a.gl.queueEvent(() -> {
                byte[] bytes = Core.exportFile(a.vp.core, "asset.bud");
                String done = "انحفظ بالكتالوج: " + group + "/" + name;
                try {
                    write(new File(folder(a, "library/" + group), name + ".bud"), bytes);
                } catch (IOException e) {
                    done = "ما انحفظ";
                }
                String message = done;
                a.runOnUiThread(() -> { a.toast(message); a.show(14); });
            });
        }, false));
        String[] groups = list(folder(a, "library"));
        for (String group : groups) {
            String[] names = list(folder(a, "library/" + group));
            if (names.length == 0) continue;
            a.button("قسم: " + group + " (" + names.length + ")", () -> pick(a, group, names, i ->
                bring(a, group + "/" + names[i].replaceAll("\\.bud$", ""))));
        }
    }

    private static void bring(MainActivity a, String source) {
        byte[] data;
        try {
            data = read(new File(folder(a, "library"), source + ".bud"));
        } catch (IOException e) {
            a.toast("الأصل مو موجود بالمكتبة");
            return;
        }
        a.gl.queueEvent(() -> {
            String error = Core.link(a.vp.core, source, data);
            a.vp.refresh();
            a.runOnUiThread(() -> { a.toast(error.isEmpty() ? "تمام: " + source : error); a.show(14); });
        });
    }

    // ───────────── الإضافات (سكربتات محفوظة) ─────────────

    private static void plugins(MainActivity a) {
        a.title("الإضافات");
        a.button("إضافة جديدة…", () -> ask(a, "اسم الإضافة", "", s -> {
            String name = clean(s);
            if (name.isEmpty()) return;
            ask(a, "أوامرها (سطر لكل أمر)", "gen_asset 0\n", text -> {
                try {
                    write(new File(folder(a, "plugins"), name), text.getBytes(StandardCharsets.UTF_8));
                    a.show(14);
                } catch (IOException e) {
                    a.toast("ما انحفظت");
                }
            }, true);
        }, false));
        for (String name : list(folder(a, "plugins"))) {
            a.button("▸ " + name, () -> pick(a, name, new String[]{"شغّلها", "عدّلها", "احذفها"}, what -> {
                File f = new File(folder(a, "plugins"), name);
                try {
                    if (what == 2) {
                        if (!f.delete()) a.toast("ما انحذفت");
                        a.show(14);
                        return;
                    }
                    String text = new String(read(f), StandardCharsets.UTF_8);
                    if (what == 1) {
                        ask(a, name, text, t -> {
                            try { write(f, t.getBytes(StandardCharsets.UTF_8)); } catch (IOException e) { a.toast("ما انحفظت"); }
                        }, true);
                        return;
                    }
                    a.gl.queueEvent(() -> {
                        String report = Core.script(a.vp.core, text);
                        a.vp.refresh();
                        a.runOnUiThread(() -> { a.toast(report); a.show(14); });
                    });
                } catch (IOException e) {
                    a.toast("ما انقرت");
                }
            }));
        }
    }

    // ───────────── نتائج اختيار الملفات ─────────────

    static void result(MainActivity a, int request, Uri uri) {
        if (request == PROJECT) project(a, uri);
        else if (request == UDIM) udim(a, uri);
        else if (request == MATTES) mattes(a, uri);
        else if (request == MAP) map(a, uri);
    }

    /** صورة من ملف بحجم معقول، أو null */
    private static Bitmap picture(MainActivity a, Uri uri) {
        Bitmap b;
        try (InputStream in = a.getContentResolver().openInputStream(uri)) {
            byte[] bytes = MainActivity.all(in);
            BitmapFactory.Options o = new BitmapFactory.Options();
            o.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(bytes, 0, bytes.length, o);
            o.inSampleSize = 1;
            while (Math.max(o.outWidth, o.outHeight) / o.inSampleSize > 1600) o.inSampleSize *= 2;
            o.inJustDecodeBounds = false;
            o.inPreferredConfig = Bitmap.Config.ARGB_8888;
            b = BitmapFactory.decodeByteArray(bytes, 0, bytes.length, o);
        } catch (IOException e) {
            a.toast("ما انقرا الملف");
            return null;
        }
        if (b == null) { a.toast("مو صورة"); return null; }
        return b;
    }

    private static int mapKind;

    private static void map(MainActivity a, Uri uri) {
        Bitmap b = picture(a, uri);
        if (b == null) return;
        ByteBuffer pixels = ByteBuffer.allocate(b.getWidth() * b.getHeight() * 4);
        b.copyPixelsToBuffer(pixels);
        int w = b.getWidth(), h = b.getHeight(), kind = mapKind;
        a.gl.queueEvent(() -> {
            boolean done = Core.setMap(a.vp.core, kind, pixels.array(), w, h);
            a.vp.refresh();
            a.runOnUiThread(() -> { a.toast(done ? "انضافت الخريطة" : "ما انضافت"); a.show(14); });
        });
    }

    private static void project(MainActivity a, Uri uri) {
        Bitmap b = picture(a, uri);
        if (b == null) return;
        ByteBuffer pixels = ByteBuffer.allocate(b.getWidth() * b.getHeight() * 4);
        b.copyPixelsToBuffer(pixels);
        int w = b.getWidth(), h = b.getHeight();
        a.gl.queueEvent(() -> {
            float[] mvp = new float[16], back = new float[16], eye = new float[4];
            Matrix.multiplyMM(mvp, 0, a.vp.proj, 0, a.vp.view, 0);
            Matrix.invertM(back, 0, a.vp.view, 0);
            Matrix.multiplyMV(eye, 0, back, 0, new float[]{0, 0, 0, 1}, 0);
            int n = Core.project(a.vp.core, pixels.array(), w, h, mvp, eye);
            a.vp.refresh();
            a.runOnUiThread(() -> a.toast(n > 0 ? "انرسمت على النسيج" : "ما وقعت على المجسم"));
        });
    }

    private static void png(MainActivity a, Uri dir, String name, Bitmap b) throws IOException {
        Uri file = DocumentsContract.createDocument(a.getContentResolver(), dir, "image/png", name);
        if (file == null) throw new IOException("ما انعمل الملف");
        try (OutputStream out = a.getContentResolver().openOutputStream(file, "wt")) {
            b.compress(Bitmap.CompressFormat.PNG, 100, out);
        }
    }

    private static Uri root(Uri tree) {
        return DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree));
    }

    /** الصف الأول بالبيانات جوه، فنقلبه حتى تطلع الصورة عدلة */
    private static Bitmap upright(byte[] rgba, int w, int h) {
        byte[] flipped = new byte[rgba.length];
        for (int y = 0; y < h; y++) System.arraycopy(rgba, (h - 1 - y) * w * 4, flipped, y * w * 4, w * 4);
        Bitmap b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
        b.copyPixelsFromBuffer(ByteBuffer.wrap(flipped));
        return b;
    }

    private static void udim(MainActivity a, Uri tree) {
        a.gl.queueEvent(() -> {
            String done = "انحفظت أربع قطع UDIM";
            try {
                String[] names = {"1001", "1002", "1011", "1012"};
                for (int i = 0; i < 4; i++) {
                    byte[] data = Core.udim(a.vp.core, i);
                    int side = (int) Math.sqrt(data.length / 4);
                    if (side == 0) { done = "المجسم ما إله نسيج"; break; }
                    png(a, root(tree), "texture." + names[i] + ".png", upright(data, side, side));
                }
            } catch (IOException | SecurityException e) {
                done = "ما انحفظت";
            }
            String message = done;
            a.runOnUiThread(() -> a.toast(message));
        });
    }

    private static void mattes(MainActivity a, Uri tree) {
        a.vp.pending = () -> {
            String done;
            try {
                float[] s = Core.scene(a.vp.core, a.vp.frame);
                int at = 19 + (int) s[18] * 13, w = (int) s[at + 7], h = (int) s[at + 8];
                double before = new JSONObject(Core.panel(a.vp.core)).getJSONArray("grade").getDouble(12);
                Core.command(a.vp.core, "grade_set", new float[]{12, 4});
                ByteBuffer pixels = a.vp.render(a.vp.frame, w, h);
                Core.command(a.vp.core, "grade_set", new float[]{12, (float) before});
                byte[] rgba = new byte[w * h * 4];
                pixels.position(0);
                pixels.get(rgba);
                HashMap<Integer, Integer> count = new HashMap<>();
                int[] color = new int[w * h];
                for (int i = 0; i < w * h; i++) {
                    color[i] = (rgba[i * 4] & 255) << 16 | (rgba[i * 4 + 1] & 255) << 8 | (rgba[i * 4 + 2] & 255);
                    count.merge(color[i], 1, Integer::sum);
                }
                // الخلفية أول بكسل، وحواف التنعيم أعدادها قليلة
                int background = color[0];
                List<Integer> ids = new ArrayList<>();
                for (int key : count.keySet()) if (key != background && count.get(key) > w * h / 2000) ids.add(key);
                for (int n = 0; n < ids.size() && n < 64; n++) {
                    byte[] mask = new byte[w * h * 4];
                    for (int i = 0; i < w * h; i++) {
                        byte v = (byte) (color[i] == ids.get(n) ? 255 : 0);
                        mask[i * 4] = mask[i * 4 + 1] = mask[i * 4 + 2] = v;
                        mask[i * 4 + 3] = (byte) 255;
                    }
                    png(a, root(tree), "matte_" + (n + 1) + ".png", upright(mask, w, h));
                }
                done = ids.isEmpty() ? "ماكو مجسمات بالكاميرا" : "انحفظ " + Math.min(64, ids.size()) + " قناع";
            } catch (IOException | JSONException | SecurityException | OutOfMemoryError e) {
                done = "ما انحفظت: " + e.getClass().getSimpleName();
            }
            String message = done;
            a.runOnUiThread(() -> a.toast(message));
        };
        a.gl.requestRender();
    }
}
