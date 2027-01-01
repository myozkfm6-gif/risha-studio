package com.risha.bud;

import android.app.AlertDialog;
import android.app.ProgressDialog;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import android.text.InputType;
import android.widget.Button;
import android.widget.EditText;
import android.widget.GridLayout;
import android.widget.LinearLayout;
import java.io.File;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.util.Locale;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** أزرار ميزات النمذجة والعمارة والعظام والحركة والفيزياء والخامات والرندر والملفات */
final class Extras {
    static final int TRACE = 6, DECAL = 7, QUEUE = 8, REFERENCE = 9;
    private static int generation, samples = 64, traceW = 1280, traceH = 720;
    private static boolean denoise = true;
    private static final String[] ASSETS = {"طاولة", "كرسي", "سرير", "عمود", "مصباح شارع", "سياج", "رف", "كنبة", "دولاب", "نافورة"};

    private interface Args { void run(float[] v); }
    private interface Info { void add(JSONObject j) throws JSONException; }

    /** كل ما تنعرض لوحة من جديد تبطل الإضافات المؤجلة القديمة */
    static void show(MainActivity a, int tab) {
        generation++;
        switch (tab) {
            case 2: edit(a); break;
            case 3: object(a); break;
            case 4: scene(a); break;
            case 5: view(a); break;
            case 6: material(a); break;
            case 7: camera(a); break;
            case 8: render(a); break;
            case 10: bones(a); break;
            case 11: motion(a); break;
            case 12: physics(a); break;
            case 13: build(a); break;
            case 14: pro(a); break;
            default:
        }
    }

    // ───────────── احترافي ─────────────

    private static void pro(MainActivity a) {
        a.title("خصلات شعر وريش (على القناع أو الكل)");
        a.button("خصلات شعر…", () -> ask(a, "خصلات", new String[]{"العدد", "الطول", "الانسدال", "تمشيط يمين", "تمشيط فوق", "تمشيط أمام", "التجمع 0-1"},
            new float[]{900, 0.3f, 0.6f, 0, 0, 0, 0.5f}, v -> a.command("groom", v)));
        a.button("ريش…", () -> ask(a, "ريش", new String[]{"العدد", "الطول", "الانسدال", "تمشيط يمين", "تمشيط فوق", "تمشيط أمام", "التجمع 0-1"},
            new float[]{250, 0.35f, 0.6f, 0, 0, -0.6f, 0}, v -> a.command("feathers", v)));
        a.title("خصائص الهندسة");
        GridLayout g = a.grid(3);
        String[] kinds = {"ارتفاع", "انحناء", "قناع", "ضجيج", "بعد"};
        for (int i = 0; i < kinds.length; i++) a.commandCell(g, "+ " + kinds[i], "attr_new", i);
        info(a, j -> {
            JSONArray at = j.getJSONArray("attrs");
            for (int i = 0; i < at.length(); i++) {
                final int k = i;
                a.title("خاصية: " + at.getString(i));
                GridLayout r = a.grid(3);
                a.commandCell(r, "لوّنها", "attr_show", k);
                a.commandCell(r, "صيرها قناع", "attr_mask", k);
                a.commandCell(r, "برّز بيها", "attr_displace", k, 0.15f);
                a.commandCell(r, "غوّر بيها", "attr_displace", k, -0.15f);
                a.commandCell(r, "احذفها", "attr_delete", k);
                a.button("طبقة خامة على «" + at.getString(k) + "»…", () -> pick(a, "الخامة", MATERIALS, p -> a.command("material_layer", p, k, 1)));
            }
            a.title("خامات بطبقات");
            a.button("طبقة خامة على الكل…", () -> pick(a, "الخامة", MATERIALS, p -> ask(a, "قوة الطبقة", new String[]{"0 إلى 1"}, new float[]{0.5f}, v -> a.command("material_layer", p, -1, v[0]))));
            a.button("بروز من صورة النسيج…", () -> ask(a, "بروز من صورة", new String[]{"القوة"}, new float[]{0.15f}, v -> a.command("image_displace", v)));
            a.title("قيود دقيقة (اختار رؤوس بتبويب تحرير)");
            GridLayout c = a.grid(2);
            a.button("طول بين رأسين…", () -> ask(a, "الطول", new String[]{"الطول"}, new float[]{0.5f}, v -> a.command("cad_add", 0, v[0])));
            a.button("زاوية ثلاث رؤوس…", () -> ask(a, "الزاوية", new String[]{"بالدرجات"}, new float[]{90}, v -> a.command("cad_add", 2, v[0])));
            a.commandCell(c, "استقامة X", "cad_add", 1, 0);
            a.commandCell(c, "استقامة Y", "cad_add", 1, 1);
            a.commandCell(c, "استقامة Z", "cad_add", 1, 2);
            a.commandCell(c, "طولين متساويين", "cad_add", 3);
            a.commandCell(c, "أعد حل القيود (" + j.getInt("cad") + ")", "cad_solve");
            a.commandCell(c, "امسح القيود", "cad_clear");
            a.title("مزج طبقات النحت (الأشكال بتبويب عظام)");
            String[] modes = {"إضافة", "استبدال", "الأبعد", "طرح"};
            JSONArray shapes = j.getJSONArray("shapes"), m = j.getJSONArray("modes");
            for (int i = 0; i < shapes.length(); i++) {
                final int k = i;
                a.button(shapes.getString(i) + " — " + modes[m.getInt(i) % 4], () -> { a.command("shape_mode", k); a.show(14); });
            }
            a.commit("انزلاق الجلد عند المفاصل", (float) j.getDouble("slide"), 0, 1, v -> a.command("skin_slide", v));
            Pro.show(a, j);
        });
    }

    private static final String[] MATERIALS = {"بلاستك", "حديد", "ذهب", "زجاج", "بشرة", "خشب", "طابوق", "رخام", "مطاط", "قماش", "ماي", "كرتون", "عين", "شعر", "صدأ"};

    // ───────────── أدوات ─────────────

    private static void info(MainActivity a, Info add) {
        int mine = generation;
        a.gl.queueEvent(() -> {
            String text = Core.panel(a.vp.core);
            a.runOnUiThread(() -> {
                if (mine != generation) return;
                try { add.add(new JSONObject(text)); } catch (JSONException ignored) { a.toast("ما انقرت البيانات"); }
            });
        });
    }

    /** مربع أرقام دقيقة */
    private static void ask(MainActivity a, String title, String[] names, float[] now, Args done) {
        LinearLayout box = new LinearLayout(a);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(a.dp(16), a.dp(4), a.dp(16), 0);
        EditText[] fields = new EditText[names.length];
        for (int i = 0; i < names.length; i++) {
            box.addView(a.label(names[i], 12, Color.LTGRAY));
            EditText e = new EditText(a);
            e.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL | InputType.TYPE_NUMBER_FLAG_SIGNED);
            e.setText(now[i] == Math.rint(now[i]) ? String.valueOf((int) now[i]) : String.valueOf(now[i]));
            e.setSingleLine(true);
            box.addView(e);
            fields[i] = e;
        }
        android.widget.ScrollView s = new android.widget.ScrollView(a);
        s.addView(box);
        new AlertDialog.Builder(a).setTitle(title).setView(s).setPositiveButton("طبّق", (d, w) -> {
            float[] v = new float[now.length];
            for (int i = 0; i < v.length; i++) {
                try { v[i] = Float.parseFloat(fields[i].getText().toString().trim()); }
                catch (NumberFormatException e) { v[i] = now[i]; }
            }
            done.run(v);
        }).setNegativeButton("إلغاء", null).show();
    }

    private static void numbers(MainActivity a, String text, String command, String[] names, float... now) {
        a.button(text + "…", () -> ask(a, text, names, now, v -> a.command(command, v)));
    }

    private static void numberCell(MainActivity a, GridLayout g, String text, String command, String[] names, float... now) {
        a.cell(g, text, g.getColumnCount(), v -> ask(a, text, names, now, x -> a.command(command, x)));
    }

    private static void pick(MainActivity a, String title, String[] items, java.util.function.IntConsumer done) {
        if (items.length == 0) { a.toast("القائمة فارغة"); return; }
        new AlertDialog.Builder(a).setTitle(title).setItems(items, (d, i) -> done.accept(i)).show();
    }

    private static String[] strings(JSONArray list) {
        String[] out = new String[list.length()];
        for (int i = 0; i < out.length; i++) out[i] = (i + 1) + ". " + list.optString(i);
        return out;
    }

    private static void pickObject(MainActivity a, String title, java.util.function.IntConsumer done) {
        info(a, j -> pick(a, title, strings(j.getJSONArray("objects")), done));
    }

    // ───────────── بناء ─────────────

    private static void build(MainActivity a) {
        a.title("أشكال بأرقام دقيقة");
        GridLayout g = a.grid(2);
        numberCell(a, g, "سطح", "gen_plane", new String[]{"الحجم", "التقسيمات"}, 2, 20);
        numberCell(a, g, "أسطوانة", "gen_cylinder", new String[]{"عدد الأضلاع"}, 40);
        numberCell(a, g, "مخروط", "gen_cone", new String[]{"عدد الأضلاع"}, 40);
        numberCell(a, g, "حلقة", "gen_torus", new String[]{"عدد الأضلاع"}, 48);
        a.title("قوالب جاهزة ملونة بأضوائها");
        GridLayout tp = a.grid(3);
        String[] ready = {"بيت", "سيارة", "طيارة", "أشجار", "حديقة", "غرفة نوم", "صالة", "قارب", "صاروخ"};
        for (int i = 0; i < ready.length; i++) a.commandCell(tp, ready[i], "template", i);
        privateTemplate(a, tp, "ذئب", "wolf.budt");
        a.title("العمارة");
        GridLayout b = a.grid(2);
        numberCell(a, b, "جدار", "gen_wall", new String[]{"الطول", "الارتفاع", "السمك"}, 3, 1.6f, 0.15f);
        numberCell(a, b, "باب", "gen_door", new String[]{"العرض", "الارتفاع"}, 0.8f, 1.4f);
        numberCell(a, b, "شباك", "gen_window", new String[]{"العرض", "الارتفاع", "أعمدة", "صفوف"}, 0.9f, 0.8f, 2, 2);
        numberCell(a, b, "درج", "gen_stairs", new String[]{"عدد الدرجات", "العرض", "مسند (1 أو 0)"}, 10, 1, 1);
        numberCell(a, b, "سقف", "gen_roof", new String[]{"العرض", "العمق", "الارتفاع", "النوع: 0 جملون، 1 هرم، 2 مسطح"}, 3, 2.4f, 1, 0);
        numberCell(a, b, "غرفة", "gen_room", new String[]{"العرض", "العمق", "الارتفاع"}, 3, 2.6f, 1.6f);
        numberCell(a, b, "جدران على منحني", "gen_walls_path", new String[]{"الارتفاع", "السمك"}, 1.4f, 0.12f);
        numberCell(a, b, "مدينة", "gen_city", new String[]{"حجم الشبكة", "رقم العشوائية"}, 3, 1);
        a.title("الطبيعة");
        GridLayout n = a.grid(2);
        numberCell(a, n, "تضاريس", "gen_terrain", new String[]{"الحجم", "الدقة", "الارتفاع", "رقم العشوائية"}, 8, 90, 1.6f, 1);
        numberCell(a, n, "شجرة", "gen_tree", new String[]{"التفرع", "الحجم", "رقم العشوائية"}, 4, 1, 1);
        numberCell(a, n, "صخرة", "gen_rock", new String[]{"رقم العشوائية"}, 1);
        a.cell(n, "انثر على أرض…", 2, v -> pickObject(a, "اختار الأرض (النشط هو الي ينتثر)",
            ground -> ask(a, "نثر", new String[]{"العدد", "رقم العشوائية", "اختلاف الحجم"}, new float[]{40, 1, 0.3f},
                x -> a.command("gen_scatter", ground, x[0], x[1], x[2]))));
        a.title("مكتبة الأثاث");
        GridLayout f = a.grid(2);
        for (int i = 0; i < ASSETS.length; i++) a.commandCell(f, ASSETS[i], "gen_asset", i);
        a.title("المؤشر ثلاثي الأبعاد");
        info(a, j -> {
            JSONArray c = j.getJSONArray("cursor");
            a.title(String.format(Locale.US, "مكانه: %.2f  %.2f  %.2f", c.optDouble(0), c.optDouble(1), c.optDouble(2)));
        });
        GridLayout c = a.grid(2);
        numberCell(a, c, "حط المؤشر", "cursor_set", new String[]{"X", "Y", "Z"}, 0, 0, 0);
        a.commandCell(c, "للرأس المختار", "cursor_to_picked");
        a.commandCell(c, "لمركز المجسم", "cursor_to_object");
        a.commandCell(c, "المجسم للمؤشر", "to_cursor");
        numberCell(a, c, "لف حوله", "rotate_cursor", new String[]{"المحور 0/1/2", "الزاوية (راديان)"}, 1, 0.2618f);
        numberCell(a, c, "كبّر حوله", "scale_cursor", new String[]{"المعامل"}, 1.2f);
        numbers(a, "قياسات دقيقة", "dimensions", new String[]{"العرض", "الارتفاع", "العمق"}, 1, 1, 1);
    }

    // ───────────── تحرير الشبكة ─────────────

    private static void edit(MainActivity a) {
        a.title("أدوات الشبكة");
        GridLayout g = a.grid(2);
        a.commandCell(g, "اقلب الأوجه", "flip_normals");
        a.commandCell(g, "احسب الاتجاهات", "recalc_normals");
        a.commandCell(g, "جسر", "bridge");
        a.commandCell(g, "دمج الرؤوس", "merge_picked");
        a.commandCell(g, "إذابة", "dissolve");
        a.cell(g, "انزلاق…", 2, v -> ask(a, "انزلاق", new String[]{"المقدار من -1 إلى 1"}, new float[]{0.3f}, x -> a.command("slide", x)));
        a.commandCell(g, "سكين", "knife");
        a.commandCell(g, "أخفِ المحدد", "hide_sel");
        a.commandCell(g, "أظهر الكل", "reveal_all");
        a.commandCell(g, "تعبئة شبكية", "grid_fill");
        a.commandCell(g, "قص المقنّع", "trim_masked", 1);
        a.commandCell(g, "تظليل مسطح", "shade_flat");
        a.commandCell(g, "تظليل ناعم", "shade_smooth");
        a.cell(g, "لفّ على مجسم…", 2, v -> pickObject(a, "لف النشط على", t -> ask(a, "البعد", new String[]{"المسافة"}, new float[]{0.02f}, x -> a.command("shrinkwrap", t, x[0]))));
        numberCell(a, g, "قفص تشويه", "lattice", new String[]{"نقطة X (0-2)", "نقطة Y (0-2)", "نقطة Z (0-2)", "إزاحة X", "إزاحة Y", "إزاحة Z"}, 1, 2, 1, 0, 0.3f, 0);
        a.title("فرد UV");
        GridLayout u = a.grid(2);
        a.commandCell(u, "فرد ذكي", "smart_uv");
        a.commandCell(u, "إرخاء", "uv_relax", 20);
        a.commandCell(u, "خزّن مجموعة", "uv_keep");
        a.commandCell(u, "بدّل المجموعة", "uv_swap", 0);
    }

    private static void object(MainActivity a) {
        a.title("محاذاة");
        GridLayout g = a.grid(2);
        a.commandCell(g, "على الأرض", "align", 0);
        a.commandCell(g, "بالمركز", "align", 1);
        a.commandCell(g, "وسط X", "align", 2);
        a.cell(g, "على مجسم…", 2, v -> pickObject(a, "حاذي على", t -> a.command("align", 3, t)));
        a.title("نسخ مرتبطة");
        GridLayout l = a.grid(2);
        numberCell(a, l, "نسخ مرتبطة", "link_add", new String[]{"العدد", "المسافة"}, 3, 2.2f);
        a.commandCell(l, "حدّث النسخ", "link_update");
        a.commandCell(l, "فك الارتباط", "link_break");
        a.title("المعدلات (مكدس)");
        String[] kinds = {"تقسيم", "ضوضاء", "مصفوفة", "مرآة", "لف", "ثني", "سمك", "فوكسل", "موج"};
        a.button("+ أضف معدل…", () -> pick(a, "معدل", kinds, k -> a.command("node_add", k)));
        info(a, j -> {
            JSONArray nodes = j.getJSONArray("nodes");
            for (int i = 0; i < nodes.length(); i++) {
                final int k = i;
                JSONObject n = nodes.getJSONObject(i);
                float amount = (float) n.getDouble("amount");
                String name = kinds[Math.min(8, n.getInt("kind"))];
                GridLayout row = a.grid(2);
                a.cell(row, name + String.format(Locale.US, " %.2f", amount), 2, v -> ask(a, name, new String[]{"المقدار"}, new float[]{amount}, x -> a.command("node_set", k, x[0])));
                a.commandCell(row, "شيل", "node_delete", k);
            }
            if (nodes.length() > 0) a.commandButton("ثبّت المعدلات", "node_apply");
        });
    }

    // ───────────── المشهد والملفات ─────────────

    private static File folder(MainActivity a, String name) {
        File d = new File(a.getFilesDir(), name);
        d.mkdirs();
        return d;
    }

    // قالب من ملف خاص ينحط بـ private-assets وقت البناء (ما بالمستودع)
    private static void privateTemplate(MainActivity a, GridLayout g, String text, String file) {
        byte[] data;
        try (java.io.InputStream in = a.getAssets().open(file)) {
            java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
            byte[] part = new byte[65536];
            for (int n; (n = in.read(part)) > 0; ) out.write(part, 0, n);
            data = out.toByteArray();
        } catch (java.io.IOException e) {
            return;
        }
        a.cell(g, text, g.getColumnCount(), v -> a.gl.queueEvent(() -> {
            String error = Core.importFile(a.vp.core, file, data);
            a.vp.refresh();
            a.runOnUiThread(() -> { a.toast(error.isEmpty() ? "انضاف" : error); a.show(4); });
        }));
    }

    private static void library(MainActivity a, String dir, String title, boolean whole) {
        File[] files = folder(a, dir).listFiles((d, n) -> n.endsWith(".bud"));
        if (files == null || files.length == 0) { a.toast("ماكو شي محفوظ"); return; }
        java.util.Arrays.sort(files);
        String[] names = new String[files.length];
        for (int i = 0; i < files.length; i++) names[i] = files[i].getName().replace(".bud", "");
        pick(a, title, names, i -> new AlertDialog.Builder(a).setTitle(names[i]).setItems(new String[]{whole ? "افتح" : "ضيف للمشهد", "احذف"}, (d, k) -> {
            if (k == 1) {
                new AlertDialog.Builder(a).setTitle("تمسح " + names[i] + "؟").setPositiveButton("إي", (x, w) -> files[i].delete()).setNegativeButton("لا", null).show();
                return;
            }
            byte[] data = MainActivity.read(files[i]);
            if (data == null) { a.toast("ما انقرا الملف"); return; }
            if (whole) a.open(data);
            else a.gl.queueEvent(() -> {
                String error = Core.importFile(a.vp.core, "asset.bud", data);
                a.vp.refresh();
                a.runOnUiThread(() -> { a.toast(error.isEmpty() ? "انضاف" : error); a.show(4); });
            });
        }).show());
    }

    private static void store(MainActivity a, String dir, boolean whole) {
        EditText e = new EditText(a);
        e.setSingleLine(true);
        new AlertDialog.Builder(a).setTitle("الاسم").setView(e).setPositiveButton("خزّن", (d, w) -> {
            String name = e.getText().toString().trim().replaceAll("[/\\\\:*?\"<>|.]", " ");
            if (name.isEmpty()) return;
            a.gl.queueEvent(() -> {
                byte[] data = whole ? Core.save(a.vp.core) : Core.exportFile(a.vp.core, "asset.bud");
                boolean ok = data.length > 0 && MainActivity.write(new File(folder(a, dir), name + ".bud"), data);
                a.runOnUiThread(() -> a.toast(ok ? "انخزن" : "ما انخزن"));
            });
        }).setNegativeButton("إلغاء", null).show();
    }

    private static void scene(MainActivity a) {
        a.title("المشاهد");
        GridLayout s = a.grid(2);
        a.cell(s, "خزّن المشهد", 2, v -> store(a, "scenes", true));
        a.cell(s, "بدّل مشهد…", 2, v -> library(a, "scenes", "المشاهد", true));
        a.title("مكتبة الأصول");
        GridLayout l = a.grid(2);
        a.cell(l, "خزّن المجسم", 2, v -> store(a, "assets", false));
        a.cell(l, "استدعي…", 2, v -> library(a, "assets", "الأصول", false));
        a.title("اللقطات");
        numbers(a, "+ لقطة جديدة", "shot_add", new String[]{"من إطار", "إلى إطار"}, a.vp.state[7], a.vp.state[7] + 48);
        info(a, j -> {
            JSONArray shots = j.getJSONArray("shots");
            String[] status = {"مسودة", "للمراجعة", "معتمدة"};
            for (int i = 0; i < shots.length(); i++) {
                final int k = i;
                JSONObject q = shots.getJSONObject(i);
                String text = q.getString("name") + "  " + q.getInt("start") + "–" + q.getInt("end");
                a.button(text + "  •  " + status[Math.min(2, q.getInt("status"))], () ->
                    new AlertDialog.Builder(a).setTitle(text).setItems(new String[]{"روح للقطة", "بدّل حالة المراجعة", "احذف"}, (d, x) ->
                        a.command(x == 0 ? "shot_pick" : x == 1 ? "shot_status" : "shot_delete", k)).show());
            }
            if (shots.length() > 0) a.button("صيّر كل اللقطات (طابور)…", () ->
                a.startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), QUEUE));
            a.title("معلومات المشروع");
            String title = j.getString("title"), author = j.getString("author"), note = j.getString("note");
            a.button(title.isEmpty() ? "اكتب المعلومات…" : title + " — " + author, () -> {
                LinearLayout box = new LinearLayout(a);
                box.setOrientation(LinearLayout.VERTICAL);
                EditText[] f = new EditText[3];
                String[] hints = {"اسم المشروع", "صاحبه", "ملاحظات المراجعة"}, now = {title, author, note};
                for (int i = 0; i < 3; i++) {
                    f[i] = new EditText(a);
                    f[i].setHint(hints[i]);
                    f[i].setText(now[i]);
                    box.addView(f[i]);
                }
                new AlertDialog.Builder(a).setTitle("معلومات المشروع").setView(box).setPositiveButton("خزّن", (d, w) -> {
                    String t = f[0].getText().toString(), u = f[1].getText().toString(), n = f[2].getText().toString();
                    a.gl.queueEvent(() -> {
                        Core.info3(a.vp.core, t, u, n);
                        a.runOnUiThread(() -> a.show(4));
                    });
                }).setNegativeButton("إلغاء", null).show();
            });
        });
        a.title("سكربت");
        a.button("اكتب سكربت…", () -> script(a));
    }

    private static void script(MainActivity a) {
        EditText e = new EditText(a);
        e.setMinLines(8);
        e.setTextDirection(android.view.View.TEXT_DIRECTION_LTR);
        e.setText(a.getPreferences(0).getString("script", "# سطر لكل أمر\ngen_asset 0\ncursor_set 1.5 0 0\ngen_asset 1\nكرر 3\n  light_add 1\nانتهى\n"));
        new AlertDialog.Builder(a).setTitle("سكربت «بُعد»").setView(e).setPositiveButton("شغّل", (d, w) -> {
            String text = e.getText().toString();
            a.getPreferences(0).edit().putString("script", text).apply();
            a.gl.queueEvent(() -> {
                String report = Core.script(a.vp.core, text);
                a.vp.refresh();
                a.runOnUiThread(() -> { a.toast(report); a.show(4); });
            });
        }).setNegativeButton("إلغاء", null).show();
    }

    // ───────────── العرض ─────────────

    private static void view(MainActivity a) {
        a.title("مستوى التفاصيل (للسلاسة)");
        GridLayout g = a.grid(3);
        a.commandCell(g, "كامل", "lod_show", 0);
        a.commandCell(g, "نص", "lod_show", 1);
        a.commandCell(g, "خفيف", "lod_show", 2);
        a.title("صورة مرجعية (تشريح أو رسمة تنحت عليها)");
        a.button("اختار صورة…", () -> a.startActivityForResult(
            new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*"), REFERENCE));
        if (a.reference.getVisibility() == android.view.View.VISIBLE) {
            a.commit("شفافيتها", a.reference.getAlpha(), 0.05f, 1, v -> a.reference.setAlpha(v));
            a.button("شيلها", () -> { a.reference.setImageDrawable(null); a.reference.setVisibility(android.view.View.GONE); a.show(5); });
        }
        a.title("ظلال الحركة");
        GridLayout o = a.grid(2);
        numberCell(a, o, "ظلال", "onion_add", new String[]{"الخطوة بالإطارات", "العدد كل جهة"}, 6, 2);
        a.commandCell(o, "شيل الظلال", "onion_clear");
        a.commandCell(o, "مسار العظم", "trail_add");
    }

    // ───────────── الخامات ─────────────

    private static void material(MainActivity a) {
        a.title("خامات جاهزة");
        String[] names = {"بلاستك", "حديد", "ذهب", "زجاج", "بشرة", "خشب", "طابوق", "رخام", "مطاط", "قماش", "ماي", "كرتون", "عين", "شعر", "صدأ"};
        GridLayout g = a.grid(3);
        for (int i = 0; i < names.length; i++) a.commandCell(g, names[i], "material_preset", i);
        info(a, j -> {
            JSONArray m = j.getJSONArray("material");
            a.title("خصائص الخامة");
            String[] what = {"الخشونة", "المعدنية", "اللمعة", "النقش", "حجم النقش", "لون النقش أحمر", "لون النقش أخضر", "لون النقش أزرق", "البروز", "إضاءة الحافة", "تشتت البشرة", "طلاء لماع", "الشفافية (1 معتم)", "اتجاه الشعر"};
            float[] max = {1, 1, 1, 9, 30, 1, 1, 1, 1, 1, 1, 1, 1, 1};
            for (int i = 0; i < what.length && i < m.length(); i++) {
                final int key = 26 + i;
                if (i == 3) {
                    String[] patterns = {"بدون", "مربعات", "ضوضاء", "طابوق", "خشب", "رخام", "خلايا", "صورة ثلاثية", "وسخ وتآكل", "خطوط"};
                    int now = Math.max(0, Math.min(9, (int) m.getDouble(3)));
                    a.button("النقش: " + patterns[now], () -> pick(a, "النقش", patterns, p -> a.command("material_set", key, p)));
                } else a.commit(what[i], (float) m.getDouble(i), 0, max[i], v -> a.command("material_set", key, v));
            }
            GridLayout b = a.grid(2);
            a.commandCell(b, "اخبز النقش", "pattern_bake");
            a.commandCell(b, "اخبز ظل الزوايا", "occlusion_bake");
        });
        a.title("ملصقات ونص");
        a.button("الصق صورة على المجسم…", () -> a.startActivityForResult(
            new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*"), DECAL));
        a.button("نص مجسم…", () -> text(a));
    }

    /** أندرويد يرسم النص (فيطلع العربي متصل) والمحرك يجسمه */
    private static void text(MainActivity a) {
        EditText e = new EditText(a);
        e.setHint("اكتب هنا");
        new AlertDialog.Builder(a).setTitle("نص مجسم (ينحط عند المؤشر)").setView(e).setPositiveButton("جسّم", (d, w) -> {
            String s = e.getText().toString().trim();
            if (s.isEmpty()) return;
            if (s.length() > 40) s = s.substring(0, 40);
            Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
            p.setTextSize(96);
            p.setTypeface(Typeface.DEFAULT_BOLD);
            p.setTextAlign(Paint.Align.CENTER);
            p.setColor(Color.WHITE);
            int width = Math.min(1000, (int) p.measureText(s) + 24), height = 150;
            float wide = p.measureText(s);
            if (wide > width - 24) p.setTextSize(96 * (width - 24) / wide);
            Bitmap b = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
            new Canvas(b).drawText(s, width / 2f, height / 2f - (p.ascent() + p.descent()) / 2, p);
            int[] px = new int[width * height];
            b.getPixels(px, 0, width, 0, 0, width, height);
            byte[] mask = new byte[px.length];
            for (int i = 0; i < px.length; i++) mask[i] = (byte) (px[i] >>> 24);
            a.gl.queueEvent(() -> {
                boolean ok = Core.relief(a.vp.core, mask, width, height, 0.25f);
                a.vp.refresh();
                a.runOnUiThread(() -> a.toast(ok ? "انضاف النص" : "ما انضاف"));
            });
        }).setNegativeButton("إلغاء", null).show();
    }

    // ───────────── الكاميرا والرندر ─────────────

    private static void slider(MainActivity a, JSONArray grade, String name, int index, float min, float max) {
        a.commit(name, (float) grade.optDouble(index), min, max, v -> a.command("grade_set", index, v));
    }

    private static void camera(MainActivity a) {
        info(a, j -> {
            JSONArray g = j.getJSONArray("grade");
            a.title("الحساس والعدسة (تبين بالمصير)");
            slider(a, g, "عرض الحساس (ملم)", 0, 6, 65);
            slider(a, g, "تشوه العدسة", 1, -0.5f, 0.5f);
            slider(a, g, "أنامورفيك", 2, 1, 2);
            slider(a, g, "الغالق المتدحرج", 3, 0, 1);
            slider(a, g, "تعتيم الأطراف", 6, 0, 1);
            slider(a, g, "انحراف الألوان", 7, 0, 1);
        });
    }

    private static void render(MainActivity a) {
        info(a, j -> {
            JSONArray g = j.getJSONArray("grade");
            a.title("الألوان");
            String[] views = {"عادي", "فيلمي", "ACES"};
            a.button("تحويل الألوان: " + views[Math.min(2, (int) g.getDouble(5))], () -> pick(a, "تحويل الألوان", views, v -> a.command("grade_set", 5, v)));
            slider(a, g, "التعريض", 4, -4, 4);
            slider(a, g, "التباين", 14, 0.5f, 2);
            slider(a, g, "التشبع", 15, 0, 2);
            slider(a, g, "التوهج", 13, 0, 1);
            a.title("الجو");
            String[] envs = {"لون العالم", "استوديو", "غروب", "ليل"};
            a.button("البيئة: " + envs[Math.min(3, (int) g.getDouble(8))], () -> pick(a, "البيئة", envs, v -> a.command("grade_set", 8, v)));
            slider(a, g, "الضباب", 9, 0, 1);
            slider(a, g, "أشعة الضوء", 10, 0, 1);
            slider(a, g, "انعكاس الإضاءة (تقريبي)", 11, 0, 1);
            String[] passes = {"النهائي", "العمق", "ظل الزوايا", "الاتجاهات", "رقم المجسم", "الضباب", "اللون الأصلي", "الظل", "ألوان التعريض"};
            a.button("طبقة العرض: " + passes[Math.min(8, (int) g.getDouble(12))], () -> pick(a, "طبقة العرض", passes, v -> a.command("grade_set", 12, v)));
            a.commandButton("رجّع الإعدادات", "grade_reset");
        });
        if (a.vp.state[10] > 0) {
            a.title("ربط ومجاميع الأضواء");
            GridLayout l = a.grid(2);
            a.commandCell(l, "بس على النشط", "light_link", 1);
            a.commandCell(l, "على الكل", "light_link", 0);
            for (int i = 0; i < 4; i++) a.commandCell(l, "حطه بمجموعة " + (i + 1), "light_group", i);
            a.button("قوة مجموعة…", () -> ask(a, "قوة مجموعة أضواء", new String[]{"المجموعة (1-4)", "القوة (0-4)"}, new float[]{1, 1},
                v -> a.command("lamp_gain", v[0] - 1, v[1])));
        }
        a.title("تتبع الأشعة (على المعالج)");
        a.button("العينات: " + samples, () -> { samples = samples >= 256 ? 16 : samples * 2; a.show(8); });
        a.button("القياس: " + traceW + "×" + traceH, () -> {
            if (traceW == 1280) { traceW = 1920; traceH = 1080; }
            else if (traceW == 1920) { traceW = 640; traceH = 360; }
            else { traceW = 1280; traceH = 720; }
            a.show(8);
        });
        a.button(denoise ? "تنعيم الضوضاء: شغال" : "تنعيم الضوضاء: طافي", () -> { denoise = !denoise; a.show(8); });
        a.button("صيّر بتتبع الأشعة…", () -> a.create("image/png", "bud-rt.png", TRACE));
    }

    // ───────────── العظام والحركة ─────────────

    private static void bones(MainActivity a) {
        a.title("هياكل جاهزة");
        String[] kinds = {"إنسان", "ذراع/رجل", "جذع", "وجه", "أصابع", "حيوان رباعي", "طير", "كائن", "آلي"};
        a.button("هيكل جاهز…", () -> pick(a, "نوع الهيكل", kinds, k -> a.command("rig_template", k)));
        a.button("افحص الهيكل", () -> a.gl.queueEvent(() -> {
            Core.command(a.vp.core, "rig_check", new float[0]);
            a.vp.refresh();
            a.runOnUiThread(() -> info(a, j -> new AlertDialog.Builder(a).setTitle("فحص الهيكل").setMessage(j.getString("report")).setPositiveButton("تمام", null).show()));
        }));
        info(a, j -> {
            boolean dual = j.getBoolean("dual");
            a.button(dual ? "ربط محافظ على الحجم: شغال" : "ربط محافظ على الحجم: طافي", () -> a.command("dual_quat"));
        });
        a.title("تشويه طبيعي");
        GridLayout g = a.grid(2);
        a.commandCell(g, "عضلة للعظم", "muscle_add");
        a.commandCell(g, "شيل العضلات", "muscle_clear");
        numberCell(a, g, "عظم التواء", "twist_bone", new String[]{"الحصة (0-1)"}, 0.5f);
        a.commandCell(g, "تعابير الوجه", "facs_make");
        a.commandCell(g, "اهتزاز ناعم", "jiggle", 0.25f, 0.3f);
        a.title("أشكال تصحيحية");
        info(a, j -> {
            String[] shapes = strings(j.getJSONArray("shapes"));
            a.button("اربط شكل بانثناء العظم…", () -> pick(a, "الشكل", shapes, i -> ask(a, "زاوية الامتلاء (راديان)", new String[]{"الزاوية"}, new float[]{1.57f},
                v -> a.command("shape_drive", i, v[0]))));
            a.commandButton("فك الأشكال المربوطة", "shape_undrive");
        });
    }

    private static void motion(MainActivity a) {
        a.title("حركات جاهزة (للهيكل الإنساني)");
        String[] kinds = {"مشي", "ركض", "قفز", "وقوع", "وقوف حي", "تلويح"};
        GridLayout g = a.grid(3);
        for (int i = 0; i < kinds.length; i++) {
            final int k = i;
            a.cell(g, kinds[i], 3, v -> ask(a, kinds[k], new String[]{"طول الخطوة", "يتقدم (1 أو 0)"}, new float[]{0.9f, 0},
                x -> a.command("cycle", k, x[0], x[1])));
        }
        numbers(a, "خطوات على الأرض", "footsteps", new String[]{"عدد الخطوات", "طول الخطوة"}, 6, 0.8f);
        a.title("دمج الحركات (طبقات)");
        info(a, j -> {
            JSONArray actions = j.getJSONArray("actions"), strips = j.getJSONArray("strips");
            a.button("+ حط حركة بالشريط…", () -> pick(a, "الحركة", strings(actions), i -> ask(a, "الشريط",
                new String[]{"من إطار", "التكرار", "السرعة", "الوزن (0-1)", "إضافة فوق (1 أو 0)"}, new float[]{a.vp.state[7], 1, 1, 1, 0},
                v -> a.command("nla_add", i, v[0], v[1], v[2], v[3], v[4]))));
            for (int i = 0; i < strips.length(); i++) {
                final int k = i;
                JSONObject s = strips.getJSONObject(i);
                String name = actions.optString(s.getInt("action")) + " @" + (int) s.getDouble("start");
                a.button(name, () -> ask(a, name, new String[]{"من إطار", "التكرار", "السرعة", "الوزن"},
                    new float[]{(float) s.optDouble("start"), (float) s.optDouble("repeat"), (float) s.optDouble("speed"), (float) s.optDouble("weight")},
                    v -> a.gl.queueEvent(() -> {
                        for (int f = 0; f < 4; f++) Core.command(a.vp.core, "nla_set", new float[]{k, f, v[f]});
                        a.vp.refresh();
                        a.runOnUiThread(() -> a.show(11));
                    })));
                a.commandButton("شيل " + name, "nla_delete", k);
            }
            a.button(j.getBoolean("nla") ? "الشرائط: شغالة" : "الشرائط: طافية", () -> a.command("nla_toggle"));
        });
        a.title("كاش الرؤوس");
        a.commandButton("خزّن الحركة كاش", "cache_anim");
    }

    private static void physics(MainActivity a) {
        a.title("سوائل ودخان (مبسّطة: جسيمات)");
        GridLayout g = a.grid(2);
        numberCell(a, g, "سائل من المؤشر", "fluid_sim", new String[]{"عدد القطرات", "نصف الحوض", "حجم القطرة"}, 500, 1, 0.06f);
        a.commandCell(g, "سطح السائل", "liquid_mesh");
        numberCell(a, g, "دخان", "smoke_sim", new String[]{"العدد", "الانتشار"}, 140, 0.25f);
        numberCell(a, g, "نار", "fire_sim", new String[]{"العدد", "الانتشار"}, 140, 0.25f);
        numberCell(a, g, "غيمة", "cloud_add", new String[]{"الحجم", "رقم العشوائية"}, 2, 1);
        a.title("تكسير وزحمة وسيارات");
        GridLayout d = a.grid(2);
        numberCell(a, d, "تكسير", "fracture", new String[]{"عدد القطع", "رقم العشوائية"}, 12, 1);
        numberCell(a, d, "زحمة", "crowd_add", new String[]{"العدد", "المسافة", "سرعة المشي"}, 9, 1.6f, 0);
        numberCell(a, d, "سوق السيارة", "vehicle_add", new String[]{"السرعة", "المقود"}, 2.5f, 0);
        a.title("الكاش");
        GridLayout c = a.grid(2);
        a.commandCell(c, "حوّله مفاتيح", "phys_keys");
        numberCell(a, c, "سرعة الكاش", "cache_time", new String[]{"أكبر من 1 أبطأ"}, 2);
        numberCell(a, c, "أزح الكاش", "cache_shift", new String[]{"كم إطار"}, 12);
        a.commandCell(c, "كرره", "cache_loop");
        a.commandCell(c, "امسحه", "cache_clear");
    }

    // ───────────── نتائج اختيار الملفات ─────────────

    static void result(MainActivity a, int request, Uri uri) {
        if (request == TRACE) trace(a, uri);
        else if (request == DECAL) decal(a, uri);
        else if (request == QUEUE) queue(a, uri);
        else if (request == REFERENCE) reference(a, uri);
    }

    private static void reference(MainActivity a, Uri uri) {
        try (InputStream in = a.getContentResolver().openInputStream(uri)) {
            byte[] bytes = MainActivity.all(in);
            BitmapFactory.Options o = new BitmapFactory.Options();
            o.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(bytes, 0, bytes.length, o);
            o.inSampleSize = 1;
            while (Math.max(o.outWidth, o.outHeight) / o.inSampleSize > 1600) o.inSampleSize *= 2;
            o.inJustDecodeBounds = false;
            Bitmap b = BitmapFactory.decodeByteArray(bytes, 0, bytes.length, o);
            if (b == null) { a.toast("مو صورة"); return; }
            a.reference.setImageBitmap(b);
            a.reference.setVisibility(android.view.View.VISIBLE);
            a.show(5);
        } catch (java.io.IOException e) {
            a.toast("ما انقرا الملف");
        }
    }

    private static void decal(MainActivity a, Uri uri) {
        try (InputStream in = a.getContentResolver().openInputStream(uri)) {
            byte[] bytes = MainActivity.all(in);
            BitmapFactory.Options o = new BitmapFactory.Options();
            o.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(bytes, 0, bytes.length, o);
            o.inSampleSize = 1;
            while (Math.max(o.outWidth, o.outHeight) / o.inSampleSize > 1024) o.inSampleSize *= 2;
            o.inJustDecodeBounds = false;
            Bitmap b = BitmapFactory.decodeByteArray(bytes, 0, bytes.length, o);
            if (b == null) { a.toast("مو صورة"); return; }
            int side = 512;
            // نحافظ على النسبة داخل مربع شفاف
            float k = Math.min(side / (float) b.getWidth(), side / (float) b.getHeight());
            Bitmap square = Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888);
            android.graphics.Matrix m = new android.graphics.Matrix();
            m.postScale(k, k);
            m.postTranslate((side - b.getWidth() * k) / 2, (side - b.getHeight() * k) / 2);
            new Canvas(square).drawBitmap(b, m, new Paint(Paint.FILTER_BITMAP_FLAG));
            int[] px = new int[side * side];
            square.getPixels(px, 0, side, 0, 0, side, side);
            byte[] rgba = new byte[px.length * 4];
            for (int i = 0; i < px.length; i++) {
                rgba[i * 4] = (byte) (px[i] >> 16);
                rgba[i * 4 + 1] = (byte) (px[i] >> 8);
                rgba[i * 4 + 2] = (byte) px[i];
                rgba[i * 4 + 3] = (byte) (px[i] >>> 24);
            }
            ask(a, "حجم الملصق (ينحط على الرأس المختار أو الواجهة)", new String[]{"الحجم"}, new float[]{0.8f}, v -> a.gl.queueEvent(() -> {
                boolean ok = Core.decal(a.vp.core, rgba, side, v[0]);
                a.vp.refresh();
                a.runOnUiThread(() -> a.toast(ok ? "انلصق" : "ما لقى سطح يلصق عليه"));
            }));
        } catch (java.io.IOException e) {
            a.toast("ما انقرا الملف");
        }
    }

    private static void trace(MainActivity a, Uri uri) {
        int w = traceW, h = traceH, total = samples;
        boolean clean = denoise;
        ProgressDialog dialog = new ProgressDialog(a);
        dialog.setTitle("تتبع الأشعة " + w + "×" + h);
        dialog.setProgressStyle(ProgressDialog.STYLE_HORIZONTAL);
        dialog.setMax(total);
        dialog.setCancelable(false);
        boolean[] stop = {false};
        dialog.setButton(AlertDialog.BUTTON_NEGATIVE, "وقّف واحفظ", (d, k) -> stop[0] = true);
        dialog.show();
        a.gl.queueEvent(() -> {
            // المتتبع ياخذ نسخة من المشهد، وبعدها يشتغل بخيط لحاله
            long t = Core.traceBegin(a.vp.core, a.vp.frame, w, h);
            new Thread(() -> {
                String done;
                try {
                    for (int n = 0; n < total && !stop[0]; n += 4) {
                        Core.traceStep(t, Math.min(4, total - n));
                        int now = Math.min(total, n + 4);
                        a.runOnUiThread(() -> dialog.setProgress(now));
                    }
                    Bitmap b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
                    b.copyPixelsFromBuffer(ByteBuffer.wrap(Core.traceImage(t, clean)));
                    try (OutputStream out = a.getContentResolver().openOutputStream(uri, "wt")) {
                        b.compress(Bitmap.CompressFormat.PNG, 100, out);
                    }
                    done = "انحفظت الصورة";
                } catch (Exception | OutOfMemoryError e) {
                    done = "ما خلص التصيير: " + e.getClass().getSimpleName();
                } finally {
                    Core.traceEnd(t);
                }
                String message = done;
                a.runOnUiThread(() -> { dialog.dismiss(); a.toast(message); });
            }).start();
        });
    }

    /** طابور: فيديو لكل لقطة داخل المجلد المختار */
    private static void queue(MainActivity a, Uri tree) {
        if (a.rendering) return;
        a.rendering = true;
        a.toast("بدا الطابور…");
        a.vp.pending = () -> {
            String done;
            int made = 0;
            try {
                JSONArray shots = new JSONObject(Core.panel(a.vp.core)).getJSONArray("shots");
                float[] s = Core.scene(a.vp.core, a.vp.frame);
                int at = 19 + (int) s[18] * 13, w = (int) s[at + 7], h = (int) s[at + 8];
                Uri dir = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree));
                float back = a.vp.frame;
                for (int i = 0; i < shots.length(); i++) {
                    JSONObject q = shots.getJSONObject(i);
                    Uri file = DocumentsContract.createDocument(a.getContentResolver(), dir, "video/mp4", "shot_" + (i + 1) + ".mp4");
                    if (file == null) throw new java.io.IOException("ما انعمل الملف");
                    try (ParcelFileDescriptor fd = a.getContentResolver().openFileDescriptor(file, "rwt")) {
                        Video out = new Video(fd.getFileDescriptor(), w, h, 24);
                        for (int f = q.getInt("start"); f <= q.getInt("end"); f++) {
                            Core.command(a.vp.core, "frame", new float[]{f});
                            a.vp.refresh();
                            out.frame(a.vp.render(f, w, h), w, h);
                            if (f % 6 == 0) {
                                String text = "لقطة " + (i + 1) + "/" + shots.length() + " إطار " + f;
                                a.runOnUiThread(() -> a.status.setText(text));
                            }
                        }
                        out.finish();
                    }
                    made++;
                }
                Core.command(a.vp.core, "frame", new float[]{back});
                a.vp.refresh();
                done = "خلص الطابور: " + made + " فيديو";
            } catch (Exception | OutOfMemoryError e) {
                done = "وقف الطابور بعد " + made + ": " + e.getClass().getSimpleName();
            }
            String message = done;
            a.vp.stale();
            a.runOnUiThread(() -> { a.rendering = false; a.toast(message); a.status.setText(message); });
        };
    }
}
