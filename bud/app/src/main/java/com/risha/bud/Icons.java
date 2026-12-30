package com.risha.bud;

import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PixelFormat;
import android.graphics.drawable.Drawable;

/** أيقونات خطية مرسومة بالكود على شبكة 24×24: M انتقال، L خط، C منحني، Z إغلاق، O دائرة */
final class Icons extends Drawable {
    private final Path path = new Path();
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final int size;

    private Icons(String spec, int size) {
        this.size = size;
        String[] t = spec.split(" ");
        for (int i = 0; i < t.length; ) {
            switch (t[i++]) {
                case "M": path.moveTo(f(t[i++]), f(t[i++])); break;
                case "L": path.lineTo(f(t[i++]), f(t[i++])); break;
                case "C": path.cubicTo(f(t[i++]), f(t[i++]), f(t[i++]), f(t[i++]), f(t[i++]), f(t[i++])); break;
                case "O": path.addCircle(f(t[i++]), f(t[i++]), f(t[i++]), Path.Direction.CW); break;
                default: path.close();
            }
        }
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(1.8f);
        paint.setStrokeCap(Paint.Cap.ROUND);
        paint.setStrokeJoin(Paint.Join.ROUND);
        paint.setColor(0xFFFFFFFF);
        setBounds(0, 0, size, size);
    }

    private static float f(String s) { return Float.parseFloat(s); }

    static Drawable of(String name, int size) {
        String s = spec(name);
        return s == null ? null : new Icons(s, size);
    }

    private static String spec(String name) {
        switch (name) {
            case "نحت": return "M 4 20 L 10 14 M 9 11 C 12 5 18 3 21 3 C 21 6 19 12 13 15 Z";
            case "قناع": return "M 3 8 C 9 5 15 5 21 8 C 21 16 16 19 12 15 C 8 19 3 16 3 8 Z O 8 11 1.5 O 16 11 1.5";
            case "تحرير": return "O 5 18 2 O 19 18 2 O 12 5 2 M 6 16 L 11 7 M 13 7 L 18 16 M 7 18 L 17 18";
            case "مجسم": return "M 12 3 L 20 7 L 20 17 L 12 21 L 4 17 L 4 7 Z M 4 7 L 12 11 L 20 7 M 12 11 L 12 21";
            case "مشهد": return "M 3 7 L 12 3 L 21 7 L 12 11 Z M 3 12 L 12 16 L 21 12 M 3 17 L 12 21 L 21 17";
            case "عرض": return "M 2 12 C 7 4 17 4 22 12 C 17 20 7 20 2 12 Z O 12 12 3";
            case "تلوين": return "M 12 3 C 17 9 19 12 19 15 C 19 19 16 21 12 21 C 8 21 5 19 5 15 C 5 12 7 9 12 3 Z";
            case "كاميرا": return "M 3 8 L 7 8 L 9 5 L 15 5 L 17 8 L 21 8 L 21 19 L 3 19 Z O 12 13 3.5";
            case "إضاءة": return "O 12 10 6 M 9 19 L 15 19 M 10 22 L 14 22 M 10 15 L 10 19 M 14 15 L 14 19";
            case "منحني": return "M 3 18 C 9 18 7 6 12 6 C 17 6 15 18 21 6 O 3 18 1.5 O 21 6 1.5";
            case "عظام": return "M 8 14 L 14 8 O 6 14 2.3 O 10 18 2.3 O 14 6 2.3 O 18 10 2.3";
            case "تحريك": return "M 4 5 L 20 5 L 20 19 L 4 19 Z M 10 8 L 16 12 L 10 16 Z";
            case "احترافي": return "M 12 3 L 14.5 9 L 21 9.5 L 16 14 L 17.5 20.5 L 12 17 L 6.500 20.500 L 8 14 L 3 9.5 L 9.500 9 Z";
            case "بناء": return "M 4 20 L 4 10 L 12 4 L 20 10 L 20 20 Z M 10 20 L 10 14 L 14 14 L 14 20";
            case "فيزياء": return "O 12 12 2 M 3 12 C 3 7 21 7 21 12 C 21 17 3 17 3 12 Z M 7 4 C 12 1 21 17 17 20 C 12 23 3 7 7 4 Z";
            case "تراجع": return "M 9 5 L 4 10 L 9 15 M 4 10 L 14 10 C 21 10 21 19 14 19 L 11 19";
            case "إعادة": return "M 15 5 L 20 10 L 15 15 M 20 10 L 10 10 C 3 10 3 19 10 19 L 13 19";
            case "السجل": return "O 12 12 9 M 12 7 L 12 12 L 16 14";
            case "حفظ نسخة": return "M 4 4 L 17 4 L 20 7 L 20 20 L 4 20 Z M 8 4 L 8 9 L 15 9 L 15 4 M 8 20 L 8 14 L 16 14 L 16 20";
            case "النسخ": return "M 8 8 L 20 8 L 20 20 L 8 20 Z M 4 16 L 4 4 L 16 4";
            case "مشروع جديد": return "M 6 3 L 14 3 L 19 8 L 19 21 L 6 21 Z M 12 10 L 12 18 M 8 14 L 16 14";
            case "استيراد": return "M 12 3 L 12 15 M 7 10 L 12 15 L 17 10 M 4 16 L 4 20 L 20 20 L 20 16";
            case "تصدير": return "M 12 15 L 12 3 M 7 8 L 12 3 L 17 8 M 4 16 L 4 20 L 20 20 L 20 16";
            case "إخفاء القوائم": return "M 3 4 L 21 4 L 21 20 L 3 20 Z M 15 4 L 15 20";
            default: return null;
        }
    }

    @Override public void draw(Canvas c) {
        c.save();
        c.translate(getBounds().left, getBounds().top);
        c.scale(getBounds().width() / 24f, getBounds().height() / 24f);
        c.drawPath(path, paint);
        c.restore();
    }

    @Override public int getIntrinsicWidth() { return size; }
    @Override public int getIntrinsicHeight() { return size; }
    @Override public void setAlpha(int a) { paint.setAlpha(a); }
    @Override public void setColorFilter(ColorFilter f) { paint.setColorFilter(f); }
    @Override public int getOpacity() { return PixelFormat.TRANSLUCENT; }
}
