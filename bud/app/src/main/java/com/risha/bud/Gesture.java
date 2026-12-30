package com.risha.bud;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.DashPathEffect;
import android.graphics.Paint;
import android.graphics.Path;
import android.view.View;
import java.util.ArrayList;

/** يرسم خط التحديد (مستطيل، حر، خط) فوق المشهد */
final class Gesture extends View {
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    final ArrayList<float[]> points = new ArrayList<>();
    int kind;
    /** مقابض المجسم: المركز ثم رأس X وY وZ */
    float[] handles;
    /** المقبض المسحوب (0..2) وإزاحة السحب */
    int held = -1;
    float dragX, dragY;
    private final Paint arm = new Paint(Paint.ANTI_ALIAS_FLAG);

    Gesture(Context c) {
        super(c);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(3);
        paint.setColor(0xFFFFB020);
        paint.setPathEffect(new DashPathEffect(new float[]{14, 8}, 0));
    }

    /** أي مقبض تحت الإصبع */
    int hit(float x, float y, float radius) {
        if (handles == null) return -1;
        int best = -1;
        for (int i = 0; i < 3; i++) {
            float d = (float) Math.hypot(x - handles[2 + i * 2], y - handles[3 + i * 2]);
            if (d < radius) {
                radius = d;
                best = i;
            }
        }
        return best;
    }

    private void drawHandles(Canvas c) {
        int[] colors = {0xFFFF5252, 0xFF5CD65C, 0xFF4D8DFF};
        arm.setTextSize(30);
        for (int i = 0; i < 3; i++) {
            float x = handles[2 + i * 2], y = handles[3 + i * 2];
            if (i == held) {
                x += dragX;
                y += dragY;
            }
            arm.setColor(colors[i]);
            arm.setStrokeWidth(i == held ? 9 : 6);
            c.drawLine(handles[0], handles[1], x, y, arm);
            c.drawCircle(x, y, 20, arm);
            arm.setColor(0xFFFFFFFF);
            c.drawText(i == 0 ? "X" : i == 1 ? "Y" : "Z", x - 9, y + 10, arm);
        }
    }

    float[] flat() {
        float[] out = new float[points.size() * 2];
        for (int i = 0; i < points.size(); i++) {
            out[i * 2] = points.get(i)[0];
            out[i * 2 + 1] = points.get(i)[1];
        }
        return out;
    }

    @Override protected void onDraw(Canvas c) {
        if (handles != null) drawHandles(c);
        if (points.size() < 2) return;
        float[] a = points.get(0), b = points.get(points.size() - 1);
        if (kind == 0) {
            c.drawRect(Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1]), paint);
        } else if (kind == 2) {
            c.drawLine(a[0], a[1], b[0], b[1], paint);
        } else {
            Path p = new Path();
            p.moveTo(a[0], a[1]);
            for (float[] q : points) p.lineTo(q[0], q[1]);
            p.close();
            c.drawPath(p, paint);
        }
    }
}
