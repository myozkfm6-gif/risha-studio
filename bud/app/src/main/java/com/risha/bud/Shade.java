package com.risha.bud;

import android.opengl.GLES30;
import android.opengl.Matrix;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

/**
 * مصير الخامات والإضاءة: خريطة ظل، خامات (كرتوني وتدرج وإشعاع ونسيج)، وبعدها طبقة
 * للظلال المحيطة وظل التماس وعمق الميدان والخطوط. كل الدوال بخيط الرسم.
 * بيانات المشهد: [15 لقطة، 3 عالم، عدد الأضواء، 13 لكل ضوء، 9 إعدادات]
 */
final class Shade {
    static final int SHADOW = 1024;

    private static final class Item {
        int id;
        int version = -1, paint = -1, vao, buf, tex;
        float[] data, inst, rot;
        final float[] box = new float[6];
        final int[] maps = new int[3];
        float trans;
        int count = 1;
    }

    private final HashMap<Integer, Item> items = new HashMap<>();
    /** يزيد مع كل تلوين حتى نعيد الرفع */
    int painted;
    private int main, post, depth, shadowFbo, shadowTex, fbo, colorTex, depthTex, quad, fboW, fboH;
    private final HashMap<String, Integer> locations = new HashMap<>();

    private int loc(int program, String name) {
        String key = program + name;
        Integer v = locations.get(key);
        if (v == null) locations.put(key, v = GLES30.glGetUniformLocation(program, name));
        return v;
    }

    void create() {
        items.clear();
        locations.clear();
        fboW = fboH = 0;
        main = Viewport.program(
            "#version 300 es\nlayout(location=0) in vec3 p; layout(location=1) in vec3 n; layout(location=2) in vec3 c; layout(location=3) in vec2 t;\n" +
            "uniform mat4 mvp; out vec3 wp; out vec3 wn; out vec3 vc; out vec2 uv; uniform vec4 inst[64]; uniform float irot[64];\n" +
            "vec3 turn(vec3 a, float r){ float s = sin(r), c = cos(r); return vec3(a.x*c + a.z*s, a.y, -a.x*s + a.z*c); }\n" +
            "void main(){ vec4 q = inst[gl_InstanceID]; float r = irot[gl_InstanceID]; wp = turn(p, r) * q.w + q.xyz; wn = turn(n, r); vc = c; uv = t; gl_Position = mvp * vec4(wp,1.0); }",
            "#version 300 es\nprecision highp float; in vec3 wp; in vec3 wn; in vec3 vc; in vec2 uv; out vec4 o;\n" +
            "uniform vec3 eye; uniform vec3 base; uniform vec3 emission; uniform vec3 r0; uniform vec3 r1; uniform vec3 r2;\n" +
            "uniform float glow; uniform float toon; uniform float rampOn; uniform float rampMid; uniform float hasTex;\n" +
            "uniform sampler2D tex; uniform sampler2D shadowMap; uniform mat4 lightMat; uniform int shadowLight; uniform float soft;\n" +
            "uniform vec3 world; uniform int count; uniform vec4 lp[8]; uniform vec4 ld[8]; uniform vec4 lc[8];\n" +
            "uniform vec4 m0; uniform vec4 m1; uniform vec4 m2; uniform vec2 m3; uniform float envKind; uniform int mask; uniform int passKind; uniform vec3 idColor;\n" +
            "uniform sampler2D roughMap; uniform sampler2D metalMap; uniform sampler2D normalMap; uniform vec3 has; uniform float trans;\n" +
            "vec3 bump(vec3 n){ vec3 d1 = dFdx(wp), d2 = dFdy(wp); vec2 a = dFdx(uv), b = dFdy(uv);\n" +
            " vec3 p1 = cross(d2, n), p2 = cross(n, d1); vec3 t = p1*a.x + p2*b.x, bt = p1*a.y + p2*b.y;\n" +
            " float m = max(dot(t,t), dot(bt,bt)); if (m <= 0.0) return n; vec3 s = texture(normalMap, uv).rgb * 2.0 - 1.0;\n" +
            " float k = inversesqrt(m); return normalize(t*k*s.x + bt*k*s.y + n*s.z); }\n" +
            "float h3(vec3 p){ p = fract(p*0.3183099 + 0.1); p *= 17.0; return fract(p.x*p.y*p.z*(p.x+p.y+p.z)); }\n" +
            "float vn3(vec3 p){ vec3 i=floor(p), f=fract(p); f=f*f*(3.0-2.0*f);\n" +
            " return mix(mix(mix(h3(i),h3(i+vec3(1,0,0)),f.x), mix(h3(i+vec3(0,1,0)),h3(i+vec3(1,1,0)),f.x), f.y),\n" +
            "  mix(mix(h3(i+vec3(0,0,1)),h3(i+vec3(1,0,1)),f.x), mix(h3(i+vec3(0,1,1)),h3(i+vec3(1,1,1)),f.x), f.y), f.z); }\n" +
            "float fbm(vec3 p){ return vn3(p)*0.6 + vn3(p*2.7)*0.3 + vn3(p*6.1)*0.1; }\n" +
            "float pattern(int k, vec3 q, vec3 n){\n" +
            " if (k==1) return mod(floor(q.x)+floor(q.y)+floor(q.z), 2.0);\n" +
            " if (k==2) return clamp((fbm(q)-0.35)*2.5, 0.0, 1.0);\n" +
            " if (k==3) { float row = floor(q.y*2.0); float u = fract(q.x+q.z+row*0.5), v = fract(q.y*2.0); return (u<0.06||v<0.12) ? 1.0 : 0.0; }\n" +
            " if (k==4) return fract(length(q.xz)*2.0 + fbm(q)*1.5);\n" +
            " if (k==5) return pow(1.0 - abs(sin(q.x + fbm(q)*5.0)), 3.0);\n" +
            " if (k==6) { vec3 i = floor(q); float best = 9.0; for (int x=-1;x<2;x++) for (int y=-1;y<2;y++) for (int z=-1;z<2;z++) {\n" +
            "   vec3 c = i + vec3(x,y,z); best = min(best, distance(c + vec3(h3(c), h3(c.yzx), h3(c.zxy)), q)); } return clamp(best, 0.0, 1.0); }\n" +
            " if (k==8) return clamp((fbm(q)-0.5)*3.0 - n.y*0.6, 0.0, 1.0);\n" +
            " if (k==9) return pow(sin(q.x*6.0 + fbm(q)*2.0)*0.5+0.5, 2.0);\n" +
            " return 0.0; }\n" +
            "vec3 sky(vec3 d){ float u = clamp(d.y*0.5+0.5, 0.0, 1.0);\n" +
            " if (envKind < 0.5) return mix(world*0.5, world*2.2 + 0.25, u);\n" +
            " if (envKind < 1.5) return mix(vec3(0.25,0.24,0.26), vec3(1.0), u) + vec3(0.8)*pow(max(dot(d, normalize(vec3(0.5,0.6,0.6))),0.0), 24.0);\n" +
            " if (envKind < 2.5) return mix(vec3(0.2,0.1,0.12), mix(vec3(1.0,0.5,0.2), vec3(0.2,0.25,0.55), clamp(d.y*2.0,0.0,1.0)), smoothstep(0.35,0.6,u));\n" +
            " return mix(vec3(0.02,0.02,0.04), vec3(0.08,0.11,0.25), u) + vec3(0.6,0.65,0.8)*pow(max(dot(d, normalize(vec3(-0.4,0.7,0.3))),0.0), 80.0); }\n" +
            "float shadowAt(vec3 q, float slope){\n" +
            " vec4 s = lightMat * vec4(q,1.0); vec3 k = s.xyz / s.w * 0.5 + 0.5;\n" +
            " if (s.w <= 0.0 || k.x < 0.0 || k.x > 1.0 || k.y < 0.0 || k.y > 1.0 || k.z > 1.0) return 1.0;\n" +
            " float bias = 0.0015 + 0.004 * slope, sum = 0.0;\n" +
            " for (int y=-2; y<=2; y++) for (int x=-2; x<=2; x++)\n" +
            "  sum += texture(shadowMap, k.xy + vec2(x,y) * soft / 1024.0).r < k.z - bias ? 0.0 : 1.0;\n" +
            " return sum / 25.0; }\n" +
            "void main(){\n" +
            " vec3 n = normalize(wn); if (!gl_FrontFacing) n = -n;\n" +
            " vec3 v = normalize(eye - wp);\n" +
            " if (has.z > 0.5) n = bump(n);\n" +
            " float rough = m0.x, metal = m0.y, gloss = m0.z; int pat = int(m0.w + 0.5); vec3 q = wp * m1.x;\n" +
            " if (has.x > 0.5) rough = texture(roughMap, uv).r; if (has.y > 0.5) metal = texture(metalMap, uv).r;\n" +
            " float alpha = m3.x; if (alpha < 0.999 && fract(52.98 * fract(dot(gl_FragCoord.xy, vec2(0.0671,0.0058)))) > alpha) discard;\n" +
            " float pk = pat > 0 ? pattern(pat, q, n) : 0.0;\n" +
            " if (m2.x > 0.0) { float e = 0.02; float h0 = pat > 0 && pat != 7 ? pk : fbm(q*2.0);\n" +
            "  vec3 g = vec3((pat>0&&pat!=7 ? pattern(pat, q+vec3(e,0,0), n) : fbm(q*2.0+vec3(e*2.0,0,0))) - h0,\n" +
            "   (pat>0&&pat!=7 ? pattern(pat, q+vec3(0,e,0), n) : fbm(q*2.0+vec3(0,e*2.0,0))) - h0,\n" +
            "   (pat>0&&pat!=7 ? pattern(pat, q+vec3(0,0,e), n) : fbm(q*2.0+vec3(0,0,e*2.0))) - h0) / e;\n" +
            "  n = normalize(n - (g - n*dot(g,n)) * m2.x * 0.12); }\n" +
            " vec3 surface = mix(base, m1.yzw, pk) * vc; if (hasTex > 0.5) surface *= texture(tex, uv).rgb;\n" +
            " if (pat == 7) { vec3 w3 = pow(abs(n), vec3(4.0)); w3 /= w3.x+w3.y+w3.z; surface = base * vc * (texture(tex, fract(q.zy*0.25)).rgb*w3.x + texture(tex, fract(q.xz*0.25)).rgb*w3.y + texture(tex, fract(q.xy*0.25)).rgb*w3.z); }\n" +
            " float shine = exp2(mix(8.0, 2.0, rough));\n" +
            " vec3 light = world * (0.65 + 0.35 * n.y); vec3 spec = vec3(0.0); float key = 0.0;\n" +
            " for (int i = 0; i < count; i++) {\n" +
            "  if (i < 8 && ((mask >> i) & 1) == 0) continue;\n" +
            "  int kind = int(lp[i].w); vec3 l; float fall = 1.0;\n" +
            "  if (kind == 0) l = -ld[i].xyz;\n" +
            "  else { vec3 d = lp[i].xyz - wp; float len = length(d); l = d / max(len, 1e-4); fall = 1.0 / (1.0 + len * len * 0.35); }\n" +
            "  if (kind == 2) fall *= smoothstep(lc[i].w, mix(lc[i].w, 1.0, 0.25), dot(-l, ld[i].xyz));\n" +
            "  float wrap = (kind == 3 ? 0.35 * clamp(ld[i].w, 0.0, 1.0) : 0.0) + m2.z * 0.5;\n" +
            "  float diff = clamp((dot(n,l) + wrap) / (1.0 + wrap), 0.0, 1.0);\n" +
            "  float vis = i == shadowLight ? shadowAt(wp + n * 0.01, 1.0 - diff) : 1.0;\n" +
            "  vec3 e = lc[i].rgb * fall * vis;\n" +
            "  key += diff * fall * vis * max(lc[i].r, max(lc[i].g, lc[i].b));\n" +
            "  light += e * diff;\n" +
            "  if (trans > 0.0) light += lc[i].rgb * fall * trans * clamp(dot(-n,l), 0.0, 1.0);\n" +
            "  if (m2.z > 0.0) light += e * vec3(0.35, 0.08, 0.04) * m2.z * (1.0 - smoothstep(0.0, 0.45, abs(dot(n,l))));\n" +
            "  vec3 h = normalize(l+v); float nh = max(dot(n, h), 0.0); float s_ = pow(nh, shine);\n" +
            "  if (m3.y > 0.0) { vec3 t = normalize(vec3(0.0,1.0,0.0) - n*n.y + 1e-4); float th = dot(t, h); s_ = mix(s_, pow(sqrt(max(1.0 - th*th, 0.0)), shine*2.0) * step(0.0, dot(n,l)), m3.y); }\n" +
            "  spec += e * (s_ * gloss + pow(nh, 300.0) * m2.w * 0.6); }\n" +
            " vec3 c;\n" +
            " float k = clamp(key, 0.0, 1.0);\n" +
            " if (toon > 1.5) { float step_ = floor(k * toon) / (toon - 1.0); k = clamp(step_, 0.0, 1.0); light = world + vec3(k); spec = vec3(0.0); }\n" +
            " if (rampOn > 0.5) c = (k < rampMid ? mix(r0, r1, k / max(rampMid,1e-3)) : mix(r1, r2, (k - rampMid) / max(1.0 - rampMid,1e-3))) * (hasTex > 0.5 ? texture(tex, uv).rgb : vec3(1.0)) * vc;\n" +
            " else { vec3 refl = sky(reflect(-v, n)); float fr = pow(1.0 - max(dot(n,v),0.0), 5.0);\n" +
            "  c = surface * light * (1.0 - metal*0.85) + spec * mix(vec3(1.0), surface*2.0, metal)\n" +
            "   + refl * surface * metal * (1.0 - rough*0.6) + refl * (fr * (m2.w*0.5 + (1.0-rough)*gloss*0.3)); }\n" +
            " c += light * m2.y * pow(1.0 - max(dot(n,v),0.0), 2.0) * 0.7;\n" +
            " c += emission * glow;\n" +
            // الضوء العالي ينضغط بنعومة بدل ما يحترق أبيض
            " c = mix(c, 0.75 + 0.25 * (1.0 - exp(-(c - 0.75) / 0.25)), step(0.75, c));\n" +
            " if (passKind == 3) c = n * 0.5 + 0.5; else if (passKind == 4) c = idColor; else if (passKind == 6) c = surface;\n" +
            " else if (passKind == 7) c = vec3(shadowLight >= 0 ? shadowAt(wp + n * 0.01, 1.0 - max(dot(n, lp[shadowLight].w < 0.5 ? -ld[shadowLight].xyz : normalize(lp[shadowLight].xyz - wp)), 0.0)) : 1.0);\n" +
            " o = vec4(c, 1.0); }");
        depth = Viewport.program(
            "#version 300 es\nlayout(location=0) in vec3 p; uniform mat4 mvp; uniform vec4 inst[64]; uniform float irot[64];\n" +
            "vec3 turn(vec3 a, float r){ float s = sin(r), c = cos(r); return vec3(a.x*c + a.z*s, a.y, -a.x*s + a.z*c); }\n" +
            "void main(){ vec4 q = inst[gl_InstanceID]; gl_Position = mvp * vec4(turn(p, irot[gl_InstanceID]) * q.w + q.xyz,1.0); }",
            "#version 300 es\nprecision mediump float; void main(){}");
        post = Viewport.program(
            "#version 300 es\nlayout(location=0) in vec2 p; out vec2 uv; void main(){ uv = p * 0.5 + 0.5; gl_Position = vec4(p,0.0,1.0); }",
            "#version 300 es\nprecision highp float; in vec2 uv; out vec4 o;\n" +
            "uniform sampler2D color; uniform sampler2D depth; uniform vec2 px; uniform float near; uniform float far; uniform float ortho;\n" +
            "uniform float ao; uniform float contact; uniform float lines; uniform float dof; uniform float focus; uniform float aperture;\n" +
            "uniform float transparent; uniform vec3 sky; uniform vec3 sun;\n" +
            "uniform float distort; uniform float chroma; uniform float squeeze; uniform float skew; uniform float exposure; uniform float tone;\n" +
            "uniform float vignette; uniform float fog; uniform float rays; uniform float bounce; uniform float glowAmt; uniform float contrast; uniform float satur;\n" +
            "uniform int passKind; uniform vec3 sunPos;\n" +
            "float lin(vec2 q){ float d = texture(depth, q).r; if (ortho > 0.5) return near + d * (far - near);\n" +
            " return 2.0*near*far / (far + near - (d*2.0-1.0)*(far-near)); }\n" +
            "void main(){\n" +
            " vec2 centered = uv - 0.5;\n" +
            " vec2 p = 0.5 + centered * (1.0 + distort * dot(centered, centered) * 2.0) / (1.0 + max(distort, 0.0) * 0.5);\n" +
            " p.x += skew * (p.y - 0.5);\n" +
            " if (p.x < 0.0 || p.x > 1.0 || p.y < 0.0 || p.y > 1.0) { o = vec4(0.0, 0.0, 0.0, 1.0); return; }\n" +
            " float z = texture(depth, p).r; vec4 c = texture(color, p); float d = lin(p);\n" +
            " if (chroma > 0.0) { vec2 off = centered * chroma * 0.02; c.r = texture(color, p + off).r; c.b = texture(color, p - off).b; }\n" +
            " if (dof > 0.5) { float coc = clamp(abs(d - focus) / max(d, 0.1) * aperture * 24.0, 0.0, 14.0);\n" +
            "  vec4 sum = c; for (int i=1; i<=24; i++) { float a = float(i)*2.39996, r = sqrt(float(i)/24.0)*coc; sum += texture(color, p + vec2(cos(a)/squeeze,sin(a))*r*px); }\n" +
            "  c = sum / 25.0; }\n" +
            " bool solid = z < 0.99999;\n" +
            " if (solid && ao > 0.5) { float occ = 0.0;\n" +
            "  for (int i=0; i<12; i++) { float a = float(i)*2.39996, r = 3.0 + float(i)*2.0; vec2 off = vec2(cos(a),sin(a))*r*px;\n" +
            "   float m = (lin(p+off) + lin(p-off)) * 0.5; float diff = d - m; occ += smoothstep(0.004, 0.06, diff) * (1.0 - smoothstep(0.3, 0.8, diff)); }\n" +
            "  c.rgb *= 1.0 - 0.6 * occ / 12.0; }\n" +
            " if (solid && contact > 0.5) { float hit = 0.0;\n" +
            "  for (int i=1; i<=12; i++) { vec2 q = p + sun.xy * float(i) * 3.0 * px; float behind = d - float(i) * 0.012 * sun.z - lin(q);\n" +
            "   if (behind > 0.02 && behind < 0.25) { hit = 1.0; break; } }\n" +
            "  c.rgb *= 1.0 - 0.35 * hit; }\n" +
            " if (lines > 0.5) { float e = abs(lin(p+vec2(px.x,0.0)) + lin(p-vec2(px.x,0.0)) - 2.0*d) + abs(lin(p+vec2(0.0,px.y)) + lin(p-vec2(0.0,px.y)) - 2.0*d);\n" +
            "  float ink = smoothstep(0.012, 0.04, e / max(d,0.5)*4.0); c.rgb = mix(c.rgb, vec3(0.05,0.04,0.07), ink); c.a = max(c.a, ink); }\n" +
            " if (c.a < 1.0 && transparent < 0.5) c = vec4(mix(sky, c.rgb, c.a), 1.0);\n" +
            " if (solid && bounce > 0.0) { vec3 sum = vec3(0.0); float w = 0.0;\n" +
            "  for (int i=1; i<=16; i++) { float a = float(i)*2.39996, r = sqrt(float(i)/16.0)*60.0; vec2 q = p + vec2(cos(a),sin(a))*r*px;\n" +
            "   float near_ = 1.0 - smoothstep(0.05, 0.6, abs(lin(q)-d)); sum += texture(color, q).rgb * near_; w += near_; }\n" +
            "  if (w > 0.0) c.rgb += c.rgb * (sum / w) * bounce * 0.8; }\n" +
            " if (fog > 0.0 && solid) c.rgb = mix(c.rgb, max(sky, vec3(0.35)), 1.0 - exp(-d * fog * 0.25));\n" +
            " if (rays > 0.0 && sunPos.z > 0.0) { vec2 step_ = (sunPos.xy - p) / 24.0; vec2 q = p; float acc = 0.0, fade = 1.0;\n" +
            "  for (int i=0; i<24; i++) { q += step_; if (texture(depth, q).r >= 0.99999) acc += fade; fade *= 0.93; }\n" +
            "  c.rgb += vec3(1.0, 0.9, 0.7) * acc / 24.0 * rays * clamp(1.2 - distance(p, sunPos.xy), 0.0, 1.0); }\n" +
            " if (glowAmt > 0.0) { vec3 g = vec3(0.0);\n" +
            "  for (int i=1; i<=16; i++) { float a = float(i)*2.39996, r = sqrt(float(i)/16.0)*26.0;\n" +
            "   g += max(texture(color, p + vec2(cos(a),sin(a))*r*px).rgb - 0.75, 0.0);\n" +
            "   if (squeeze > 1.01) g += max(texture(color, p + vec2((float(i)-8.5)*14.0*(squeeze-1.0), 0.0)*px).rgb - 0.75, 0.0) * vec3(0.3, 0.5, 1.0); }\n" +
            "  c.rgb += g / 16.0 * glowAmt * 4.0; }\n" +
            " if (passKind == 1) c = vec4(vec3(solid ? clamp(1.0 - d / (focus * 2.0), 0.0, 1.0) : 0.0), 1.0);\n" +
            " else if (passKind == 2) { float occ = 0.0; for (int i=0; i<12; i++) { float a = float(i)*2.39996, r = 3.0 + float(i)*2.0; vec2 off = vec2(cos(a),sin(a))*r*px;\n" +
            "   float diff = d - (lin(p+off) + lin(p-off)) * 0.5; occ += smoothstep(0.004, 0.06, diff) * (1.0 - smoothstep(0.3, 0.8, diff)); }\n" +
            "  c = vec4(vec3(solid ? 1.0 - occ / 12.0 : 1.0), 1.0); }\n" +
            " else if (passKind == 5) c = vec4(vec3(solid ? clamp((d - focus * 0.5) / focus, 0.0, 1.0) : 1.0), 1.0);\n" +
            " if (passKind == 0 || passKind == 8) {\n" +
            "  if (exposure != 0.0 || tone > 0.5) { vec3 x = pow(max(c.rgb, 0.0), vec3(2.2)) * exp2(exposure);\n" +
            "   if (tone > 1.5) x = (x*(2.51*x+0.03)) / (x*(2.43*x+0.59)+0.14); else if (tone > 0.5) x = x / (1.0 + x) * 1.25;\n" +
            "   c.rgb = pow(clamp(x, 0.0, 1.0), vec3(1.0/2.2)); }\n" +
            "  float l = dot(c.rgb, vec3(0.2126, 0.7152, 0.0722)); c.rgb = mix(vec3(l), c.rgb, satur);\n" +
            "  c.rgb = (c.rgb - 0.5) * contrast + 0.5;\n" +
            "  c.rgb *= 1.0 - vignette * smoothstep(0.25, 0.75, length(centered)); }\n" +
            " if (passKind == 8) { float l = dot(c.rgb, vec3(0.2126, 0.7152, 0.0722));\n" +
            "  c.rgb = l < 0.04 ? vec3(0.2,0.0,0.5) : l < 0.18 ? vec3(0.0,0.3,0.9) : l < 0.42 ? vec3(0.35) : l < 0.55 ? vec3(0.1,0.75,0.2) : l < 0.8 ? vec3(0.6) : l < 0.95 ? vec3(1.0,0.85,0.0) : vec3(1.0,0.05,0.0); }\n" +
            " o = c; }");
        int[] id = new int[2];
        GLES30.glGenFramebuffers(2, id, 0);
        shadowFbo = id[0];
        fbo = id[1];
        shadowTex = texture(SHADOW, SHADOW, GLES30.GL_DEPTH_COMPONENT24, GLES30.GL_NEAREST);
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, shadowFbo);
        GLES30.glFramebufferTexture2D(GLES30.GL_FRAMEBUFFER, GLES30.GL_DEPTH_ATTACHMENT, GLES30.GL_TEXTURE_2D, shadowTex, 0);
        GLES30.glDrawBuffers(1, new int[]{GLES30.GL_NONE}, 0);
        GLES30.glReadBuffer(GLES30.GL_NONE);
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, 0);
        int[] b = new int[1], a = new int[1];
        GLES30.glGenVertexArrays(1, a, 0);
        GLES30.glGenBuffers(1, b, 0);
        quad = a[0];
        ByteBuffer q = Viewport.direct(48);
        for (float v : new float[]{-1, -1, 1, -1, 1, 1, -1, -1, 1, 1, -1, 1}) q.putFloat(v);
        q.flip();
        GLES30.glBindVertexArray(quad);
        GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, b[0]);
        GLES30.glBufferData(GLES30.GL_ARRAY_BUFFER, 48, q, GLES30.GL_STATIC_DRAW);
        GLES30.glEnableVertexAttribArray(0);
        GLES30.glVertexAttribPointer(0, 2, GLES30.GL_FLOAT, false, 8, 0);
        GLES30.glBindVertexArray(0);
    }

    private static int texture(int w, int h, int format, int filter) {
        int[] t = new int[1];
        GLES30.glGenTextures(1, t, 0);
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, t[0]);
        GLES30.glTexStorage2D(GLES30.GL_TEXTURE_2D, 1, format, w, h);
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, filter);
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, filter);
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE);
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE);
        return t[0];
    }

    private void size(int w, int h) {
        if (w == fboW && h == fboH) return;
        if (fboW > 0) GLES30.glDeleteTextures(2, new int[]{colorTex, depthTex}, 0);
        fboW = w;
        fboH = h;
        colorTex = texture(w, h, GLES30.GL_RGBA8, GLES30.GL_LINEAR);
        depthTex = texture(w, h, GLES30.GL_DEPTH_COMPONENT24, GLES30.GL_NEAREST);
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, fbo);
        GLES30.glFramebufferTexture2D(GLES30.GL_FRAMEBUFFER, GLES30.GL_COLOR_ATTACHMENT0, GLES30.GL_TEXTURE_2D, colorTex, 0);
        GLES30.glFramebufferTexture2D(GLES30.GL_FRAMEBUFFER, GLES30.GL_DEPTH_ATTACHMENT, GLES30.GL_TEXTURE_2D, depthTex, 0);
    }

    private void upload(Item it, int kind, byte[] map) {
        if (map == null) {
            if (it.maps[kind] != 0) GLES30.glDeleteTextures(1, it.maps, kind);
            it.maps[kind] = 0;
            return;
        }
        if (it.maps[kind] == 0) GLES30.glGenTextures(1, it.maps, kind);
        ByteBuffer px = Viewport.direct(map.length);
        px.put(map);
        px.flip();
        int side = (int) Math.round(Math.sqrt(map.length / 4.0));
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, it.maps[kind]);
        GLES30.glTexImage2D(GLES30.GL_TEXTURE_2D, 0, GLES30.GL_RGBA, side, side, 0, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, px);
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR);
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR);
    }

    private void instances(int program, Item it) {
        GLES30.glUniform4fv(loc(program, "inst"), 64, it.inst, 0);
        GLES30.glUniform1fv(loc(program, "irot"), 64, it.rot, 0);
    }

    /** قصّ خارج مجال الرؤية: المجسم (وكل نسخه) خارج مستوى واحد من مستويات الكاميرا */
    private static boolean outside(Item it, float[] mvp) {
        float[] p = new float[4], in = new float[4];
        for (int k = 0; k < it.count; k++) {
            int out = 0x3f;
            float sin = (float) Math.sin(it.rot[k]), cos = (float) Math.cos(it.rot[k]), size = it.inst[k * 4 + 3];
            for (int c = 0; c < 8 && out != 0; c++) {
                float x = it.box[(c & 1) == 0 ? 0 : 3], y = it.box[(c & 2) == 0 ? 1 : 4], z = it.box[(c & 4) == 0 ? 2 : 5];
                in[0] = (x * cos + z * sin) * size + it.inst[k * 4];
                in[1] = y * size + it.inst[k * 4 + 1];
                in[2] = (-x * sin + z * cos) * size + it.inst[k * 4 + 2];
                in[3] = 1;
                Matrix.multiplyMV(p, 0, mvp, 0, in, 0);
                int bits = 0;
                for (int a = 0; a < 3; a++) {
                    if (p[a] < -p[3]) bits |= 1 << (a * 2);
                    if (p[a] > p[3]) bits |= 2 << (a * 2);
                }
                out &= bits;
            }
            if (out == 0) return false;
        }
        return true;
    }

    private static float away(Item it, float[] eye) {
        float x = (it.box[0] + it.box[3]) / 2 - eye[0], y = (it.box[1] + it.box[4]) / 2 - eye[1], z = (it.box[2] + it.box[5]) / 2 - eye[2];
        return x * x + y * y + z * z;
    }

    private Item item(long core, int index, Viewport.Obj o) {
        Item it = items.get(o.id);
        if (it == null) {
            it = new Item();
            int[] a = new int[1], b = new int[1], t = new int[1];
            GLES30.glGenVertexArrays(1, a, 0);
            GLES30.glGenBuffers(1, b, 0);
            GLES30.glGenTextures(1, t, 0);
            it.vao = a[0];
            it.buf = b[0];
            it.tex = t[0];
            items.put(o.id, it);
        }
        it.id = o.id;
        if (it.version == o.version && it.paint == painted) return it;
        float[] more = Core.extra(core, index);
        it.trans = more[0];
        int copies = (int) more[1];
        it.count = 1 + copies;
        it.inst = new float[64 * 4];
        it.rot = new float[64];
        it.inst[3] = 1;
        for (int k = 0; k < copies; k++) {
            System.arraycopy(more, 2 + k * 5, it.inst, (k + 1) * 4, 3);
            it.rot[k + 1] = more[2 + k * 5 + 3];
            it.inst[(k + 1) * 4 + 3] = more[2 + k * 5 + 4];
        }
        System.arraycopy(more, 2 + copies * 5, it.box, 0, 6);
        for (int k = 0; k < 3; k++) upload(it, k, Core.map(core, index, k));
        it.version = o.version;
        it.paint = painted;
        it.data = Core.preview(core, index);
        int groups = (int) it.data[0], start = 1 + groups * 41, floats = it.data.length - start;
        ByteBuffer v = Viewport.direct(floats * 4);
        v.asFloatBuffer().put(it.data, start, floats);
        GLES30.glBindVertexArray(it.vao);
        GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, it.buf);
        GLES30.glBufferData(GLES30.GL_ARRAY_BUFFER, floats * 4, v, GLES30.GL_DYNAMIC_DRAW);
        int[] size = {3, 3, 3, 2}, off = {0, 12, 24, 36};
        for (int a = 0; a < 4; a++) {
            GLES30.glEnableVertexAttribArray(a);
            GLES30.glVertexAttribPointer(a, size[a], GLES30.GL_FLOAT, false, 44, off[a]);
        }
        GLES30.glBindVertexArray(0);
        byte[] rgba = Core.texture(core, index);
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, it.tex);
        ByteBuffer px = Viewport.direct(rgba == null ? 4 : rgba.length);
        if (rgba == null) px.putInt(-1);
        else px.put(rgba);
        px.flip();
        int side = rgba == null ? 1 : (int) Math.round(Math.sqrt(rgba.length / 4.0));
        GLES30.glTexImage2D(GLES30.GL_TEXTURE_2D, 0, GLES30.GL_RGBA, side, side, 0, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, px);
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR);
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR);
        return it;
    }

    /** عرض خفيف (بدون ظلال) وقت الحركة البطيئة */
    boolean lite;

    void forget() {
        for (Item i : items.values()) {
            GLES30.glDeleteVertexArrays(1, new int[]{i.vao}, 0);
            GLES30.glDeleteBuffers(1, new int[]{i.buf}, 0);
            GLES30.glDeleteTextures(1, new int[]{i.tex}, 0);
            GLES30.glDeleteTextures(3, i.maps, 0);
        }
        items.clear();
    }

    private final float[] last = new float[3];

    private static int settings(float[] s) { return 19 + (int) s[18] * 13; }

    /**
     * يرسم المشهد بالإطار المطلوب. target = المخزن النهائي، (x,y,w,h) مكانه.
     * blend أقل من 1 يراكم فوق الموجود (ضبابية الحركة).
     */
    void draw(Viewport vp, float[] s, float[] view, float[] proj, float[] eye, float near, float far, boolean ortho,
              int target, int x, int y, int w, int h, boolean rendered, float blend) {
        int lights = (int) s[18], at = settings(s);
        float[] grade = new float[16];
        if (rendered) System.arraycopy(s, at + 9, grade, 0, 16);
        else {
            grade[2] = 1;
            grade[14] = 1;
            grade[15] = 1;
        }
        int passKind = (int) grade[12];
        boolean plain = passKind == 3 || passKind == 4 || passKind == 6 || passKind == 7;
        boolean shadows = rendered && !lite && s[at + 2] > 0.5f, transparent = rendered && s[at + 5] > 0.5f;
        float softness = s[at + 3];
        float[] mvp = new float[16], lightMat = new float[16];
        Matrix.multiplyMM(mvp, 0, proj, 0, view, 0);
        Item[] drawn = new Item[vp.objects.size()];
        for (int i = 0; i < drawn.length; i++) {
            Viewport.Obj o = vp.objects.get(i);
            if (o.visible && (!vp.local || i == vp.active)) drawn[i] = item(vp.core, i, o);
        }
        // خريطة الظل لأول ضوء يرمي ظل
        int caster = -1;
        for (int i = 0; i < lights && shadows; i++) {
            if (s[19 + i * 13 + 12] > 0.5f) {
                caster = i;
                break;
            }
        }
        if (caster >= 0) {
            int p = 19 + caster * 13;
            float[] lv = new float[16], lp = new float[16];
            float dx = s[p + 4], dy = s[p + 5], dz = s[p + 6];
            boolean sun = s[p] == 0;
            float ex = sun ? -dx * 6 : s[p + 1], ey = sun ? -dy * 6 : s[p + 2], ez = sun ? -dz * 6 : s[p + 3];
            float ux = Math.abs(dy) > 0.98f ? 1 : 0, uy = 1 - ux;
            Matrix.setLookAtM(lv, 0, ex, ey, ez, ex + dx, ey + dy, ez + dz, ux, uy, 0);
            if (sun) Matrix.orthoM(lp, 0, -3, 3, -3, 3, 0.1f, 14f);
            else Matrix.perspectiveM(lp, 0, 100f, 1f, 0.1f, 20f);
            Matrix.multiplyMM(lightMat, 0, lp, 0, lv, 0);
            GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, shadowFbo);
            GLES30.glViewport(0, 0, SHADOW, SHADOW);
            GLES30.glDisable(GLES30.GL_SCISSOR_TEST);
            GLES30.glEnable(GLES30.GL_DEPTH_TEST);
            GLES30.glClear(GLES30.GL_DEPTH_BUFFER_BIT);
            GLES30.glUseProgram(depth);
            GLES30.glUniformMatrix4fv(loc(depth, "mvp"), 1, false, lightMat, 0);
            for (Item it : drawn) {
                if (it == null) continue;
                GLES30.glBindVertexArray(it.vao);
                instances(depth, it);
                GLES30.glDrawArraysInstanced(GLES30.GL_TRIANGLES, 0, (it.data.length - 1 - (int) it.data[0] * 41) / 11, it.count);
            }
        }
        size(w, h);
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, fbo);
        GLES30.glViewport(0, 0, w, h);
        GLES30.glEnable(GLES30.GL_DEPTH_TEST);
        GLES30.glClearColor(0, 0, 0, 0);
        GLES30.glClear(GLES30.GL_COLOR_BUFFER_BIT | GLES30.GL_DEPTH_BUFFER_BIT);
        GLES30.glUseProgram(main);
        GLES30.glUniformMatrix4fv(loc(main, "mvp"), 1, false, mvp, 0);
        GLES30.glUniformMatrix4fv(loc(main, "lightMat"), 1, false, lightMat, 0);
        GLES30.glUniform3f(loc(main, "eye"), eye[0], eye[1], eye[2]);
        GLES30.glUniform1i(loc(main, "shadowLight"), caster);
        GLES30.glUniform1f(loc(main, "soft"), softness * 1.5f);
        GLES30.glActiveTexture(GLES30.GL_TEXTURE1);
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, shadowTex);
        GLES30.glUniform1i(loc(main, "shadowMap"), 1);
        GLES30.glActiveTexture(GLES30.GL_TEXTURE0);
        GLES30.glUniform1i(loc(main, "tex"), 0);
        if (rendered) {
            GLES30.glUniform3f(loc(main, "world"), s[15], s[16], s[17]);
            GLES30.glUniform1i(loc(main, "count"), lights);
            float[] lp = new float[32], ld = new float[32], lc = new float[32];
            for (int i = 0; i < lights; i++) {
                int p = 19 + i * 13;
                System.arraycopy(s, p + 1, lp, i * 4, 3);
                lp[i * 4 + 3] = s[p];
                System.arraycopy(s, p + 4, ld, i * 4, 3);
                ld[i * 4 + 3] = s[p + 10];
                System.arraycopy(s, p + 7, lc, i * 4, 3);
                lc[i * 4 + 3] = s[p + 11];
            }
            GLES30.glUniform4fv(loc(main, "lp"), 8, lp, 0);
            GLES30.glUniform4fv(loc(main, "ld"), 8, ld, 0);
            GLES30.glUniform4fv(loc(main, "lc"), 8, lc, 0);
        } else {
            // معاينة الخامات: ضوء استوديو ثابت ويا الكاميرا
            float[] inv = new float[16], dir = new float[4];
            Matrix.invertM(inv, 0, view, 0);
            Matrix.multiplyMV(dir, 0, inv, 0, new float[]{-0.4f, -0.55f, -0.75f, 0}, 0);
            GLES30.glUniform3f(loc(main, "world"), 0.35f, 0.35f, 0.37f);
            GLES30.glUniform1i(loc(main, "count"), 1);
            GLES30.glUniform4f(loc(main, "lp"), 0, 0, 0, 0);
            GLES30.glUniform4f(loc(main, "ld"), dir[0], dir[1], dir[2], 0);
            GLES30.glUniform4f(loc(main, "lc"), 0.75f, 0.73f, 0.7f, 0);
        }
        GLES30.glUniform1i(loc(main, "passKind"), passKind);
        GLES30.glUniform1f(loc(main, "envKind"), grade[8]);
        // من القريب للبعيد حتى يرفض اختبار العمق البكسلات المخفية بدري
        List<Item> order = new ArrayList<>();
        for (Item it : drawn) if (it != null && !outside(it, mvp)) order.add(it);
        order.sort((a, b) -> Float.compare(away(a, eye), away(b, eye)));
        String[] samplers = {"roughMap", "metalMap", "normalMap"};
        for (int k = 0; k < 3; k++) GLES30.glUniform1i(loc(main, samplers[k]), 2 + k);
        for (Item it : order) {
            for (int k = 0; k < 3; k++) {
                GLES30.glActiveTexture(GLES30.GL_TEXTURE2 + k);
                GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, it.maps[k] != 0 ? it.maps[k] : it.tex);
            }
            GLES30.glActiveTexture(GLES30.GL_TEXTURE0);
            GLES30.glUniform3f(loc(main, "has"), it.maps[0] != 0 ? 1 : 0, it.maps[1] != 0 ? 1 : 0, it.maps[2] != 0 ? 1 : 0);
            GLES30.glUniform1f(loc(main, "trans"), it.trans);
            instances(main, it);
            GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, it.tex);
            GLES30.glBindVertexArray(it.vao);
            GLES30.glUniform1f(loc(main, "hasTex"), 1f);
            int mask = 0xff;
            for (int i = 0; i < 8 && rendered; i++) {
                int link = (int) s[at + 25 + i];
                if (link != 0 && link != it.id) mask &= ~(1 << i);
            }
            GLES30.glUniform1i(loc(main, "mask"), mask);
            int hash = it.id * 0x9E3779B1;
            GLES30.glUniform3f(loc(main, "idColor"), ((hash >>> 24) & 255) / 255f, ((hash >>> 16) & 255) / 255f, ((hash >>> 8) & 255) / 255f);
            int first = 0, groups = (int) it.data[0];
            for (int g = 0; g < groups; g++) {
                int p = 1 + g * 41, count = (int) it.data[p];
                p++;
                float[] m = it.data;
                GLES30.glUniform3f(loc(main, "base"), m[p], m[p + 1], m[p + 2]);
                GLES30.glUniform3f(loc(main, "emission"), m[p + 3], m[p + 4], m[p + 5]);
                GLES30.glUniform3f(loc(main, "r0"), m[p + 6], m[p + 7], m[p + 8]);
                GLES30.glUniform3f(loc(main, "r1"), m[p + 9], m[p + 10], m[p + 11]);
                GLES30.glUniform3f(loc(main, "r2"), m[p + 12], m[p + 13], m[p + 14]);
                GLES30.glUniform1f(loc(main, "glow"), m[p + 18]);
                GLES30.glUniform1f(loc(main, "toon"), m[p + 19]);
                GLES30.glUniform1f(loc(main, "rampOn"), m[p + 20]);
                GLES30.glUniform1f(loc(main, "rampMid"), m[p + 21]);
                GLES30.glUniform4f(loc(main, "m0"), m[p + 26], m[p + 27], m[p + 28], m[p + 29]);
                GLES30.glUniform4f(loc(main, "m1"), m[p + 30], m[p + 31], m[p + 32], m[p + 33]);
                GLES30.glUniform4f(loc(main, "m2"), m[p + 34], m[p + 35], m[p + 36], m[p + 37]);
                GLES30.glUniform2f(loc(main, "m3"), m[p + 38], m[p + 39]);
                GLES30.glDrawArraysInstanced(GLES30.GL_TRIANGLES, first, count, it.count);
                first += count;
            }
        }
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, target);
        GLES30.glViewport(x, y, w, h);
        GLES30.glDisable(GLES30.GL_DEPTH_TEST);
        if (blend < 1) {
            GLES30.glEnable(GLES30.GL_BLEND);
            GLES30.glBlendColor(0, 0, 0, blend);
            GLES30.glBlendFunc(GLES30.GL_CONSTANT_ALPHA, GLES30.GL_ONE_MINUS_CONSTANT_ALPHA);
        }
        GLES30.glUseProgram(post);
        GLES30.glActiveTexture(GLES30.GL_TEXTURE1);
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, depthTex);
        GLES30.glActiveTexture(GLES30.GL_TEXTURE0);
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, colorTex);
        GLES30.glUniform1i(loc(post, "color"), 0);
        GLES30.glUniform1i(loc(post, "depth"), 1);
        GLES30.glUniform2f(loc(post, "px"), 1f / w, 1f / h);
        GLES30.glUniform1f(loc(post, "near"), near);
        GLES30.glUniform1f(loc(post, "far"), far);
        GLES30.glUniform1f(loc(post, "ortho"), ortho ? 1 : 0);
        GLES30.glUniform1f(loc(post, "ao"), rendered && !plain ? s[at] : 0);
        GLES30.glUniform1f(loc(post, "contact"), rendered && !plain ? s[at + 1] : 0);
        GLES30.glUniform1f(loc(post, "lines"), rendered && !plain ? s[at + 6] : 0);
        GLES30.glUniform1f(loc(post, "dof"), rendered && !plain ? s[12] : 0);
        GLES30.glUniform1f(loc(post, "focus"), s[13]);
        GLES30.glUniform1f(loc(post, "aperture"), s[14]);
        GLES30.glUniform1f(loc(post, "transparent"), transparent ? 1 : 0);
        GLES30.glUniform3f(loc(post, "sky"), rendered ? s[15] * 0.55f : 0.11f, rendered ? s[16] * 0.55f : 0.12f, rendered ? s[17] * 0.55f : 0.14f);
        // اتجاه أول ضوء بفضاء الشاشة لظل التماس
        float[] sun = {0, 0, 1, 0};
        if (lights > 0) Matrix.multiplyMV(sun, 0, view, 0, new float[]{-s[23], -s[24], -s[25], 0}, 0);
        GLES30.glUniform3f(loc(post, "sun"), sun[0], sun[1], sun[2]);
        GLES30.glUniform1i(loc(post, "passKind"), passKind);
        String[] names = {"distort", "squeeze", "exposure", "tone", "vignette", "chroma", "fog", "rays", "bounce", "glowAmt", "contrast", "satur"};
        int[] slot = {1, 2, 4, 5, 6, 7, 9, 10, 11, 13, 14, 15};
        for (int i = 0; i < names.length; i++) GLES30.glUniform1f(loc(post, names[i]), plain ? (i == 1 || i >= 10 ? 1 : 0) : grade[slot[i]]);
        // الغالق المتدحرج: ميل حسب سرعة دوران الكاميرا بين إطارين
        float[] forward = {-view[2], -view[6], -view[10]};
        float swing = (forward[0] - last[0]) * view[0] + (forward[1] - last[1]) * view[4] + (forward[2] - last[2]) * view[8];
        if (rendered) System.arraycopy(forward, 0, last, 0, 3);
        GLES30.glUniform1f(loc(post, "skew"), Math.max(-0.25f, Math.min(0.25f, swing * grade[3] * 4f)));
        // موقع الشمس على الشاشة للإضاءة الحجمية
        float[] spot = {0, 0, -1};
        if (lights > 0) {
            boolean directional = s[19] == 0;
            float[] world = {directional ? eye[0] - s[23] * 40 : s[20], directional ? eye[1] - s[24] * 40 : s[21], directional ? eye[2] - s[25] * 40 : s[22], 1};
            float[] clip = new float[4];
            Matrix.multiplyMV(clip, 0, mvp, 0, world, 0);
            if (clip[3] > 0) spot = new float[]{clip[0] / clip[3] * 0.5f + 0.5f, clip[1] / clip[3] * 0.5f + 0.5f, 1};
        }
        GLES30.glUniform3f(loc(post, "sunPos"), spot[0], spot[1], spot[2]);
        GLES30.glBindVertexArray(quad);
        GLES30.glDrawArrays(GLES30.GL_TRIANGLES, 0, 6);
        GLES30.glBindVertexArray(0);
        GLES30.glDisable(GLES30.GL_BLEND);
    }
}
