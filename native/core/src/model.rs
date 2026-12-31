//! نموذج مشروع ريشة. كل عنصر له معرّف رقمي ثابت داخل المشروع (لا نعتمد على الأسماء كمفاتيح).
use crate::geom::Fcmp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SCHEMA_VERSION: u32 = 1;

pub type Id = u64;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Document {
    pub schema: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// عدد الإطارات في المشهد.
    pub frames: u32,
    /// لون الخلفية ARGB.
    pub background: u32,
    pub next_id: Id,
    /// الطبقات من الأسفل إلى الأعلى.
    pub layers: Vec<Layer>,
    pub bones: Vec<Bone>,
    pub tracks: Vec<Track>,
    /// الأصول (صور) — البيانات نفسها محفوظة خارج JSON داخل حاوية .risha.
    pub assets: Vec<AssetRef>,
    #[serde(default)]
    pub ik_chains: Vec<IkChain>,
    #[serde(default)]
    pub meta: BTreeMap<String, String>,
    /// نوع الشخصية المعتمد (human, dog, bird...) بعد التحليل أو اختيار المستخدم.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character: Option<String>,
    /// وحدات التحكم الدائرية.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controllers: Vec<Controller>,
    /// مجموعات الاتجاهات (رسومات أمام/جانب/خلف لنفس الجزء).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub view_sets: Vec<ViewSet>,
    /// عظام ذكية مثل موهو: تدوير العظمة المحركة يشغّل حركة (عظام، شكل نقاط، تبديل، ظهور) بشكل حي.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub smart_bones: Vec<SmartBone>,
    /// طبقات التبديل: كل خيار مجموعة طبقات، ويظهر خيار واحد بس (مثل أشكال الإيد بموهو).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub switches: Vec<SwitchSet>,
    /// الفيزياء والمؤثرات الحية (نوابض، نظر، اهتزاز، جسيمات، اهتزاز كاميرا، عمق طبقات...).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fx: Vec<crate::fx::Fx>,
    /// الكاميرا الأساسية (تتحرك بمسارات Target::Camera).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<crate::fx::Camera>,
    /// مقاطع الصوت على الخط الزمني (الملف الصوتي محفوظ كأصل داخل المشروع).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<AudioClip>,
    /// أصوات يحتاجها ملف مستورد بس ما كانت ويا الملف (مسار بحاسبة صاحبه): الاسم وإطار البداية، حتى المستخدم يختارها.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_audio: Vec<MissingAudio>,
    /// أهداف حركتها تتكرر (مثل Cycles ببلندر): بعد آخر مفتاح ترجع تعيد من أول مفتاح.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cycles: Vec<Target>,
    /// أداء الكاميرا أو المايك هاللحظة: يغلب المفاتيح بالمعاينة، وما ينحفظ.
    #[serde(skip)]
    pub live: Option<Box<crate::perform::Live>>,
    /// طبقات الحركة (NLA): حركات محفوظة تنحط على الخط الزمني فوق المفاتيح بدون ما تغيّرها.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strips: Vec<Strip>,
    /// أدراج العظام (مثل إضافة Smart Bone Drawers بموهو): شخصيات ← أدراج ← عظام، تنحفظ ويا المشروع.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drawers: Vec<DrawerSet>,
    /// ظل أو تحديد ورا مجموعة طبقات كاملة (كأنها قطعة وحدة).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub backs: Vec<GroupBack>,
    /// أنماط موحدة ومجموعات عظام بديلة وإعداد فيزياء الأجسام.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plus: Option<Box<crate::plus::DocPlus>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Strip {
    pub id: Id,
    pub name: String,
    pub start: f32,
    pub length: f32,
    #[serde(default = "one_u")]
    pub repeat: u32,
    #[serde(default = "one_f")]
    pub speed: f32,
    #[serde(default = "one_f")]
    pub influence: f32,
    /// add: تنضاف فوق الحركة الموجودة (مثل تنفّس فوق مشي)، وإلا تحل محلها.
    #[serde(default)]
    pub additive: bool,
    #[serde(default)]
    pub muted: bool,
    pub tracks: Vec<Track>,
    /// مسار الشريط (NLA): الأعلى يغلب الأوطى.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<u32>,
    /// دخول وخروج تدريجي بالإطارات (مزج بين الحركات).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_in: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_out: Option<f32>,
    /// طبقة حركة: المستخدم يسجّل بيها فوق المفاتيح الأساسية.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub layer: bool,
}

fn one_u() -> u32 { 1 }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MissingAudio { pub name: String, pub start: f32 }

/// مقطع صوت: يبدي بإطار معيّن، بمستوى صوت، ويمكن قصّ بدايته.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AudioClip {
    pub id: Id,
    pub asset: Id,
    pub name: String,
    /// إطار البداية على الخط الزمني.
    pub start: f32,
    #[serde(default = "one")]
    pub volume: f32,
    /// ثواني تنقص من بداية الملف.
    #[serde(default)]
    pub trim: f32,
    #[serde(default)]
    pub muted: bool,
    /// طول المقطع المسموع بالثواني من بعد القص (0 = لآخر الملف).
    #[serde(default, skip_serializing_if = "zero")]
    pub len: f32,
    /// تلاشي بالبداية والنهاية بالثواني.
    #[serde(default, skip_serializing_if = "zero")]
    pub fade_in: f32,
    #[serde(default, skip_serializing_if = "zero")]
    pub fade_out: f32,
    /// السرعة (1 = طبيعي).
    #[serde(default = "one", skip_serializing_if = "unit")]
    pub speed: f32,
    /// اسم الشخصية صاحبة الصوت (فارغ = عام).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub owner: String,
    /// "voice" كلام، "music" موسيقى (تنخفض تحت الكلام)، "sfx" مؤثر.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub role: String,
}

impl Default for AudioClip {
    fn default() -> Self {
        AudioClip { id: 0, asset: 0, name: String::new(), start: 0.0, volume: 1.0, trim: 0.0, muted: false,
            len: 0.0, fade_in: 0.0, fade_out: 0.0, speed: 1.0, owner: String::new(), role: String::new() }
    }
}

fn one() -> f32 { 1.0 }
fn zero(v: &f32) -> bool { *v == 0.0 }
fn unit(v: &f32) -> bool { *v == 1.0 }

/// محور قراءة عصا التحكم.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    X,
    Y,
    /// زاوية المقبض بالراديان (0 = يمين، باتجاه عقارب الساعة على الشاشة).
    Angle,
    /// بُعد المقبض عن المركز 0..1.
    Dist,
}

/// ربط خطي: قيمة القناة += محور × scale + offset.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CtlBinding {
    pub target: Target,
    pub channel: Channel,
    pub axis: Axis,
    pub scale: f32,
    #[serde(default)]
    pub offset: f32,
}

/// حالة مسجّلة (Smart Action): عند موضع المقبض `at` تكون الإزاحات هذه، وبين الحالات يمزج النظام.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CtlAction {
    pub at: [f32; 2],
    pub deltas: Vec<ActionDelta>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct ActionDelta {
    pub target: Target,
    pub channel: Channel,
    pub value: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Controller {
    pub id: Id,
    pub name: String,
    /// head, body, face, eye, mouth, eyebrow, arm_l, arm_r, leg_l, leg_r, hand, finger, tail, wing, hair, turn, custom
    pub kind: String,
    /// القيمة الافتراضية للمقبض [-1..1, -1..1].
    #[serde(default)]
    pub value: [f32; 2],
    /// مكان الدائرة على الشاشة كنسبة من مساحة العمل + نصف القطر بالبكسل المستقل (dp).
    #[serde(default = "default_ui")]
    pub ui: [f32; 3],
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub bindings: Vec<CtlBinding>,
    #[serde(default)]
    pub actions: Vec<CtlAction>,
}

/// خيال مجموعة طبقات ينرسم وراها: ظل (إزاحة وتنعيم) أو تحديد خارجي (توسيع بدون إزاحة).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroupBack {
    pub layers: Vec<Id>,
    #[serde(default)]
    pub dx: f32,
    #[serde(default)]
    pub dy: f32,
    #[serde(default)]
    pub blur: f32,
    /// كم بكسل يتوسع الخيال من كل جهة
    #[serde(default)]
    pub grow: f32,
    pub color: u32,
}

fn default_ui() -> [f32; 3] { [0.85, 0.8, 56.0] }
fn yes() -> bool { true }

/// شخصية بلوحة الأدراج: اسمها وأدراجها.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct DrawerSet {
    pub name: String,
    #[serde(default = "yes")]
    pub open: bool,
    #[serde(default)]
    pub drawers: Vec<Drawer>,
}

/// درج: مجموعة عظام بإسم (الوجه، الإيدين...).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Drawer {
    pub name: String,
    #[serde(default = "yes")]
    pub open: bool,
    #[serde(default)]
    pub bones: Vec<Id>,
}

/// عظمة ذكية: زاوية العظمة المحركة تتحول لوقت t عبر `curve`، والحالات `samples` تنمزج خطياً حسب t.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SmartBone {
    pub bone: Id,
    pub name: String,
    /// (زاوية العظمة بالراديان، وقت الحركة) مرتبة حسب الوقت.
    pub curve: Vec<[f32; 2]>,
    pub samples: Vec<SmartSample>,
    /// ألوان خطوط تتغير بالعظمة (ليل ونهار، خدود تحمر): الخط ← (وقت، [لون الخط، التعبئة، لون التدرج الثاني، الوسطية…]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paint: Vec<(Id, Vec<(f32, Vec<u32>)>)>,
    /// شفافية طبقات تتغير بالعظمة (النجوم تطلع بالليل): الطبقة ← (وقت، فرق الشفافية).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alpha: Vec<(Id, Vec<(f32, f32)>)>,
    /// مقبض التدرج يتحرك بالعظمة: الخط ← (وقت، [x0, y0, x1, y1]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grad: Vec<(Id, Vec<(f32, [f32; 4])>)>,
}

/// حالة العظمة الذكية بوقت t: إزاحات عظام [x, y, دوران, حجم]، إزاحة نقاط خطوط، اختيار تبديل، ظهور طبقات.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SmartSample {
    pub t: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bones: Vec<(Id, [f32; 4])>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<(Id, Vec<[f32; 2]>)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub switch: Vec<(Id, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vis: Vec<(Id, bool)>,
    /// تغيير ترتيب رسم الطبقات (مثل الشعر قدام/ورا الوجه وقت لفة الراس).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub z: Vec<(Id, f32)>,
}

/// طبقة تبديل: خيارات بأسماء، كل خيار طبقاته (مع المتداخلة)، والمختار بكل إطار من `keys` (إطار، خيار).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SwitchSet {
    pub id: Id,
    pub name: String,
    pub options: Vec<SwitchOption>,
    #[serde(default)]
    pub keys: Vec<[u32; 2]>,
    #[serde(default)]
    pub default: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SwitchOption {
    pub name: String,
    pub layers: Vec<Id>,
}

/// رسمة اتجاه واحد داخل مجموعة اتجاهات.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct View {
    pub name: String,
    /// زاوية الالتفاف بالدرجات: 0 أمام، 90 يمين، 180 خلف، -90 يسار.
    pub yaw: f32,
    /// الطبقات التي تظهر بهذا الاتجاه.
    pub layers: Vec<Id>,
    /// ترتيب رسم خاص بهذا الاتجاه: (طبقة، إزاحة z).
    #[serde(default)]
    pub z: Vec<(Id, f32)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ViewSet {
    pub id: Id,
    pub name: String,
    /// العصا التي تقود الالتفاف: محور X من -1..1 يقابل -180..180 درجة.
    pub controller: Option<Id>,
    pub views: Vec<View>,
    /// عرض منطقة المزج بين اتجاهين متجاورين (درجات). 0 = تبديل حاد.
    #[serde(default = "default_blend")]
    pub blend: f32,
}

fn default_blend() -> f32 { 20.0 }

const HINTS: usize = 4096;
thread_local! {
    /// آخر مكان معروف لكل رقم. مجرد تلميح: يتأكد منه قبل ما ينستعمل، فما يصير غلط لو تغيّر المشروع.
    static BONE_AT: Vec<std::cell::Cell<u32>> = vec![std::cell::Cell::new(0); HINTS];
    static LAYER_AT: Vec<std::cell::Cell<u32>> = vec![std::cell::Cell::new(0); HINTS];
}
/// مكان عنصر برقمه بدون المرور على كل القائمة (الملفات الثقيلة بيها مئات العظام والطبقات).
fn hinted<T>(at: &'static std::thread::LocalKey<Vec<std::cell::Cell<u32>>>, list: &[T], id: Id, idof: impl Fn(&T) -> Id) -> Option<usize> {
    at.with(|h| {
        let c = &h[id as usize % HINTS];
        let i = c.get() as usize;
        if list.get(i).is_some_and(|x| idof(x) == id) { return Some(i); }
        let i = list.iter().position(|x| idof(x) == id)?;
        c.set(i as u32);
        Some(i)
    })
}

impl Document {
    pub fn controller(&self, id: Id) -> Option<&Controller> {
        self.controllers.iter().find(|c| c.id == id)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AssetRef {
    pub id: Id,
    pub name: String,
    pub mime: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LayerKind {
    Draw,
    Image,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Blend {
    Normal,
    Multiply,
    Screen,
    Add,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Layer {
    pub id: Id,
    pub name: String,
    pub kind: LayerKind,
    pub visible: bool,
    pub locked: bool,
    pub opacity: f32,
    pub blend: Blend,
    /// العظمة التي يتبعها كامل محتوى الطبقة (ربط صلب) — اختياري.
    #[serde(default)]
    pub bone: Option<Id>,
    /// خلايا الرسم إطاراً بإطار: الخلية تبقى معروضة حتى الخلية التالية (hold).
    #[serde(default)]
    pub cells: Vec<Cell>,
    /// جزء صورة (قطعة شخصية أو خلفية) لطبقات الصور.
    #[serde(default)]
    pub image: Option<ImagePart>,
    /// جزء الجسم الذي تمثله الطبقة (head, torso, leg_front_l, tail...) — يحدده المستخدم أو التعرف التلقائي.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// اتجاه الرسمة (front, front_left, left, back_left, back, back_right, right, front_right أو اسم مخصص).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// مركز دوران الجزء بإحداثيات المشهد (نقطة المفصل).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pivot: Option<[f32; 2]>,
    /// مجموعة/مجلد الطبقة (مسار بأسماء مفصولة بـ /).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// قناع: الطبقة تنقص بشكل طبقة ثانية (تظهر داخلها فقط، أو خارجها إذا `clip_invert`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<Id>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub clip_invert: bool,
    /// أقنعة زيادة تنجمع ويا `clip` (الراس + اللحية)، وأقنعة تنطرح منه (فتحة الحلگ من الوجه). تشتغل بس إذا `clip` موجود.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clip_add: Vec<Id>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clip_sub: Vec<Id>,
    /// لما تصير هالطبقة قناع: تعبئتها بس تقص، حتى خطها الخارجي يبقى ظاهر فوق المقنّع.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mask_no_lines: bool,
    /// لما تصير قناع: يتوسع كم بكسل من كل جهة.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub mask_grow: f32,
    /// رمز (Symbol): هذي الطبقة نسخة حيّة من رسمة طبقة ثانية؛ تعديل الأصل يبين بكل النسخ، وكل نسخة تتحرك لوحدها.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol_of: Option<Id>,
    /// أكثر من أب بأوزان (مثل Moho/Toon Boom): الطبقة تتبع خليط حركة كذا عظمة، مثلاً كوب بإيدين.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parents: Vec<(Id, f32)>,
    /// عمق ثلاثي الأبعاد (بكسل): موجب = أبعد عن الكاميرا، سالب = أقرب. صفر = مستوى المسرح.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub z3d: f32,
    /// مؤثرات الطبقة (ظل، توهج، ضبابية، ضبط ألوان) تنطبق على الطبقة كلها وقت الرسم.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<LayerFx>,
    /// معدّلات الخطوط (ما تغيّر الرسمة الأصلية): سُمك، رجفة الخط (boil)، أطراف رفيعة.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub line_mods: Vec<LineMod>,
    /// شبكة تشويه (Lattice): قفص نقاط حول الرسمة، تسحب نقاطه فتنثني الرسمة؛ كل سحبة مفتاح بإطار.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lattice: Option<Lattice>,
    /// محرر العقد: مؤثر مطفي (نفس ترتيب effects). الناقص يعتبر شغّال.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects_off: Vec<bool>,
    /// خطافات (Hooks): نقاط على الرسمة لكل إطار، طبقات ثانية تربط بيها وتتبعها.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<Hook>,
    /// هالطبقة مربوطة بخطاف بطبقة ثانية (تمشي ويا حركته).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook_to: Option<HookLink>,
    /// ظل أرضي: يمشي ويا الشخصية يمين ويسار ويبقى مسطح على الأرض (ما ينعوج ويا القدم ولا يطير بالقفز).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ground: bool,
    /// تشويه ورقعة وسائل وعمق ومجسم (شوف plus.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plus: Option<Box<crate::plus::LayerPlus>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Hook {
    pub id: Id,
    pub name: String,
    /// مفاتيح [إطار, x, y] مرتبة بالإطار؛ بين المفتاحين خطي.
    pub keys: Vec<[f32; 3]>,
}

impl Hook {
    pub fn at(&self, f: f32) -> Option<(f32, f32)> {
        let k = &self.keys;
        if k.is_empty() { return None; }
        if f <= k[0][0] { return Some((k[0][1], k[0][2])); }
        for w in k.windows(2) {
            if f <= w[1][0] {
                let t = ((f - w[0][0]) / (w[1][0] - w[0][0]).max(1e-6)).clamp(0.0, 1.0);
                return Some((w[0][1] + (w[1][1] - w[0][1]) * t, w[0][2] + (w[1][2] - w[0][2]) * t));
            }
        }
        let l = k[k.len() - 1];
        Some((l[1], l[2]))
    }
    pub fn set(&mut self, f: f32, x: f32, y: f32) {
        let f = f.round();
        if let Some(k) = self.keys.iter_mut().find(|k| (k[0] - f).abs() < 1e-4) { k[1] = x; k[2] = y; } else { self.keys.push([f, x, y]); }
        self.keys.sort_by(|a, b| a[0].total_cmp(&b[0]));
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct HookLink {
    pub layer: Id,
    pub hook: Id,
    /// الإطار الي انربطت بيه: الإزاحة = مكان الخطاف الآن − مكانه بهذا الإطار.
    #[serde(default)]
    pub ref_frame: f32,
}

impl Document {
    /// إزاحة الطبقة من الخطاف الي مربوطة بيه (ويا خطاف أبوه إذا هو هم مربوط).
    pub fn hook_offset(&self, layer: &Layer, frame: f32) -> (f32, f32) {
        let (mut ox, mut oy) = (0.0, 0.0);
        let mut cur = layer.hook_to;
        for _ in 0..8 {
            let Some(h) = cur else { break };
            let Some(pl) = self.layer(h.layer) else { break };
            let Some(hk) = pl.hooks.iter().find(|k| k.id == h.hook) else { break };
            if let (Some(a), Some(b)) = (hk.at(frame), hk.at(h.ref_frame)) { ox += a.0 - b.0; oy += a.1 - b.1; }
            if pl.id == layer.id { break; }
            cur = pl.hook_to;
        }
        (ox, oy)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Lattice {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// عدد النقاط بكل اتجاه (≥2).
    pub cols: u32,
    pub rows: u32,
    /// قوة المشوه (0 مطفي .. 1 كامل). الفارغ = 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength: Option<f32>,
    /// مفاتيح الإزاحات: لكل إطار إزاحة كل نقطة (cols*rows).
    pub keys: Vec<LatticeKey>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LatticeKey {
    pub frame: f32,
    pub offs: Vec<[f32; 2]>,
}

impl Lattice {
    pub fn count(&self) -> usize { (self.cols * self.rows) as usize }
    /// الإزاحات بإطار: بين مفتاحين بتنعيم، وقبل الأول/بعد الأخير ثابتة.
    pub fn offsets_at(&self, frame: f32) -> Vec<[f32; 2]> {
        let n = self.count();
        let ks = &self.keys;
        if ks.is_empty() { return vec![[0.0; 2]; n]; }
        let k = self.strength.unwrap_or(1.0);
        if k != 1.0 { return Lattice { strength: None, ..self.clone() }.offsets_at(frame).into_iter().map(|o| [o[0] * k, o[1] * k]).collect(); }
        if frame <= ks[0].frame { return ks[0].offs.clone(); }
        if frame >= ks[ks.len() - 1].frame { return ks[ks.len() - 1].offs.clone(); }
        let i = ks.iter().position(|k| k.frame > frame).unwrap_or(ks.len() - 1);
        let (a, b) = (&ks[i - 1], &ks[i]);
        let t = ((frame - a.frame) / (b.frame - a.frame).max(1e-6)).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        (0..n).map(|j| { let p = a.offs.get(j).copied().unwrap_or_default(); let q = b.offs.get(j).copied().unwrap_or_default(); [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t] }).collect()
    }
    /// النقطة الأصلية رقم i.
    pub fn rest_point(&self, i: usize) -> (f32, f32) {
        let (c, r) = (i as u32 % self.cols, i as u32 / self.cols);
        (self.x + self.w * c as f32 / (self.cols - 1).max(1) as f32, self.y + self.h * r as f32 / (self.rows - 1).max(1) as f32)
    }
    /// تشويه نقطة بالإزاحات (استيفاء ثنائي داخل الخلية؛ برّة القفص تاخذ إزاحة الحافة).
    pub fn deform(&self, offs: &[[f32; 2]], x: f32, y: f32) -> (f32, f32) {
        let (cm, rm) = ((self.cols - 1).max(1) as f32, (self.rows - 1).max(1) as f32);
        let u = ((x - self.x) / self.w.max(1e-3) * cm).clamp(0.0, cm);
        let v = ((y - self.y) / self.h.max(1e-3) * rm).clamp(0.0, rm);
        let (c0, r0) = ((u.floor() as u32).min(self.cols.saturating_sub(2)), (v.floor() as u32).min(self.rows.saturating_sub(2)));
        let (fu, fv) = (u - c0 as f32, v - r0 as f32);
        let g = |c: u32, r: u32| offs.get((r * self.cols + c) as usize).copied().unwrap_or_default();
        let (c1, r1) = ((c0 + 1).min(self.cols - 1), (r0 + 1).min(self.rows - 1));
        let (a, b, cc, d) = (g(c0, r0), g(c1, r0), g(c0, r1), g(c1, r1));
        let ox = (a[0] * (1.0 - fu) + b[0] * fu) * (1.0 - fv) + (cc[0] * (1.0 - fu) + d[0] * fu) * fv;
        let oy = (a[1] * (1.0 - fu) + b[1] * fu) * (1.0 - fv) + (cc[1] * (1.0 - fu) + d[1] * fu) * fv;
        (x + ox, y + oy)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LineMod {
    /// يضرب سُمك كل الخطوط.
    Thickness { factor: f32 },
    /// رجفة الخط: النقاط تتهز شوية وتتغير كل `every` إطار (مثل الرسم اليدوي).
    Boil { amount: f32, #[serde(default = "two")] every: u32,
        /// بس من تتحرك الشخصية (الرسم الواقف يبقى ثابت).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")] moving: bool,
        /// تموّج ناعم على طول الخط بدل رجفة كل نقطة لوحدها.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")] smooth: bool },
    /// أطراف الخط ترفع تدريجياً (نسبة طول الخط من كل طرف).
    Taper { amount: f32 },
    /// قلم خط عربي/حبر: السُمك حسب اتجاه الخط عن زاوية رأس القلم. ratio = أرفع جزء.
    Calligraphy { angle: f32, ratio: f32 },
    /// فرشاة صينية: الخط ينتفخ بالنص ويرفع بالأطراف، ويه تموّج طبيعي بالسُمك.
    InkBrush { amount: f32 },
    /// نمط الخط: 0 متقطع، 1 منقّط، 2 شرطة ونقطة، 3 متعرج، 4 متموّج، 5 خشن. size = طول القطعة/الموجة، gap = الفراغ.
    Style { style: u8, size: f32, #[serde(default = "gap_default")] gap: f32 },
}

fn gap_default() -> f32 { 8.0 }

/// يعيد تقسيم النقاط بمسافات متساوية (حتى المتعرج والمتموّج يطلع منتظم).
fn resample(pts: &[(f32, f32, f32)], step: f32) -> Vec<(f32, f32, f32)> {
    if pts.len() < 2 || step <= 0.0 { return pts.to_vec(); }
    let mut out = vec![pts[0]];
    let mut carry = 0.0f32;
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        if len <= 1e-6 { continue; }
        let mut t = step - carry;
        while t <= len {
            let k = t / len;
            out.push((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k));
            t += step;
        }
        carry = len - (t - step);
    }
    let last = *pts.last().unwrap();
    if out.last().map_or(true, |p| (p.0 - last.0).abs() + (p.1 - last.1).abs() > 1e-3) { out.push(last); }
    out
}

/// يقطع الخط لقطع حسب نمط التقطيع (متقطع، منقّط، شرطة ونقطة). يرجع None إذا النمط مو تقطيع.
pub fn dash_split(mods: &[LineMod], pts: &[(f32, f32, f32)], width: f32) -> Option<Vec<Vec<(f32, f32, f32)>>> {
    let (style, size, gap) = mods.iter().rev().find_map(|m| match *m { LineMod::Style { style, size, gap } if style <= 2 => Some((style, size, gap)), _ => None })?;
    // نمط القطع: أطوال (مرسوم، فراغ) تتكرر
    let dot = (width * 0.35).max(0.5);
    let pattern: Vec<(f32, f32)> = match style {
        0 => vec![(size.max(1.0), gap.max(1.0))],
        1 => vec![(dot, gap.max(width * 0.6).max(1.0))],
        _ => vec![(size.max(1.0), gap.max(1.0)), (dot, gap.max(1.0))],
    };
    let fine = resample(pts, (dot * 0.5).max(0.5));
    let mut segs = vec![];
    let mut cur: Vec<(f32, f32, f32)> = vec![];
    let (mut pi, mut on, mut left) = (0usize, true, pattern[0].0);
    for w in fine.windows(2) {
        let (a, b) = (w[0], w[1]);
        let mut len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let mut from = a;
        if on && cur.is_empty() { cur.push(from); }
        while len > left {
            let k = left / len;
            let p = (from.0 + (b.0 - from.0) * k, from.1 + (b.1 - from.1) * k, from.2 + (b.2 - from.2) * k);
            if on { cur.push(p); if cur.len() >= 2 { segs.push(std::mem::take(&mut cur)); } else { cur.clear(); } }
            else { cur = vec![p]; }
            len -= left; from = p; on = !on;
            if on { pi = (pi + 1) % pattern.len(); left = pattern[pi].0; } else { left = pattern[pi].1; }
        }
        left -= len;
        if on { cur.push(b); }
    }
    if on && cur.len() >= 2 { segs.push(cur); }
    Some(segs)
}

fn two() -> u32 { 2 }

/// يطبّق معدّلات الخطوط على نقاط خط (x, y, ضغط) وعرضه.
pub fn apply_line_mods(mods: &[LineMod], frame: u32, stroke_id: Id, pts: &mut Vec<(f32, f32, f32)>, width: &mut f32, mul: &mut Vec<f32>) {
    for m in mods {
        match *m {
            LineMod::Style { style, size, .. } if style >= 3 => {
                // متعرج / متموّج / خشن: نزيح النقاط يمين ويسار الخط
                let step = (size.max(2.0)) * 0.5;
                let base = resample(pts, if style == 4 { step / 4.0 } else { step });
                if base.len() < 2 { continue; }
                let amp = (size * 0.35).max(*width).max(2.0);
                let mut seed = (stroke_id as u32).wrapping_mul(2654435761) ^ 0x51ED_270B;
                let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed as f32 / u32::MAX as f32) * 2.0 - 1.0 };
                let n = base.len();
                let mut out = Vec::with_capacity(n);
                let mut dist = 0.0f32;
                for i in 0..n {
                    let a = base[i.saturating_sub(1)]; let b = base[(i + 1).min(n - 1)];
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let l = (dx * dx + dy * dy).sqrt().max(1e-6);
                    let (nx, ny) = (-dy / l, dx / l);
                    if i > 0 { dist += ((base[i].0 - base[i - 1].0).powi(2) + (base[i].1 - base[i - 1].1).powi(2)).sqrt(); }
                    let off = if i == 0 || i == n - 1 { 0.0 } else {
                        match style {
                            3 => if i % 2 == 0 { amp } else { -amp },
                            4 => amp * (dist / size.max(2.0) * std::f32::consts::TAU).sin(),
                            _ => amp * 0.6 * rnd(),
                        }
                    };
                    out.push((base[i].0 + nx * off, base[i].1 + ny * off, base[i].2));
                }
                *pts = out;
                mul.clear();
            }
            LineMod::Thickness { factor } => *width *= factor.max(0.0),
            LineMod::Boil { amount, every, smooth, .. } => {
                let step = frame / every.max(1);
                let mut s = (stroke_id as u32).wrapping_mul(2654435761) ^ step.wrapping_mul(40503) ^ 0x9E37_79B9;
                let mut rnd = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s as f32 / u32::MAX as f32) * 2.0 - 1.0 };
                if smooth {
                    // موجتين بطول الخط بطور وتردد يتغيرون كل خطوة: الخط يتنفس بدون خشونة
                    let (a, b, c, d) = (rnd(), rnd(), rnd() * 3.14, rnd() * 3.14);
                    let mut len = 0.0f32; let mut last = None::<(f32, f32)>;
                    for p in pts.iter_mut() {
                        if let Some(q) = last { len += (p.0 - q.0).hypot(p.1 - q.1); }
                        last = Some((p.0, p.1));
                        let k = len / 38.0;
                        p.0 += amount * (0.6 * (k * (1.3 + 0.3 * a) + c).sin() + 0.4 * (k * 2.7 + d).sin());
                        p.1 += amount * (0.6 * (k * (1.6 + 0.3 * b) + d).sin() + 0.4 * (k * 2.3 + c).sin());
                    }
                } else {
                    for p in pts.iter_mut() { p.0 += rnd() * amount; p.1 += rnd() * amount; }
                }
            }
            LineMod::Taper { amount } => {
                let n = pts.len();
                if n < 3 { continue; }
                let k = (amount.clamp(0.0, 0.5) * n as f32).max(1.0);
                if mul.len() != n { *mul = vec![1.0; n]; }
                for i in 0..n {
                    let d = (i as f32).min((n - 1 - i) as f32);
                    if d < k { mul[i] *= (d / k).max(0.05); }
                }
            }
            LineMod::Calligraphy { angle, ratio } => {
                let n = pts.len();
                if n < 2 { continue; }
                if mul.len() != n { *mul = vec![1.0; n]; }
                let nib = angle.to_radians();
                let r = ratio.clamp(0.02, 1.0);
                for i in 0..n {
                    let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(n - 1)]);
                    let dir = (b.1 - a.1).atan2(b.0 - a.0);
                    mul[i] *= r + (1.0 - r) * (dir - nib).sin().abs();
                }
            }
            LineMod::InkBrush { amount } => {
                let n = pts.len();
                if n < 2 { continue; }
                if mul.len() != n { *mul = vec![1.0; n]; }
                let a = amount.clamp(0.0, 1.0);
                let seed = (stroke_id as u32).wrapping_mul(2654435761);
                let h = |k: u32| { let mut x = seed ^ k.wrapping_mul(0x9E37_79B9); x ^= x >> 15; x = x.wrapping_mul(0x2C1B_3C6D); x ^= x >> 12; (x & 0xFFFF) as f32 / 65535.0 };
                for i in 0..n {
                    let t = i as f32 / (n - 1) as f32;
                    // الحبر يبدي بضغطة (عريض شوية) ويخلص برفعة رفيعة
                    let swell = (std::f32::consts::PI * t.powf(0.8)).sin().max(0.0).powf(0.6);
                    let q = t * 5.0; let k = q.floor() as u32; let fr = q - q.floor(); let fr = fr * fr * (3.0 - 2.0 * fr);
                    let noise = h(k) + (h(k + 1) - h(k)) * fr;
                    mul[i] *= (1.0 - a) + a * (0.15 + 0.85 * swell) * (0.7 + 0.6 * noise);
                }
            }
            LineMod::Style { .. } => {} // التقطيع ينطبق وقت الرسم (dash_split)
        }
    }
}

/// مؤثر طبقة غير مدمّر (الرسم الأصلي ما يتغير).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LayerFx {
    /// ظل مسقط: إزاحة + ضبابية + لون.
    Shadow { dx: f32, dy: f32, blur: f32, color: u32 },
    /// توهج حول الرسمة.
    Glow { radius: f32, color: u32, #[serde(default = "one_f")] strength: f32 },
    /// ضبابية للطبقة كلها.
    Blur { radius: f32 },
    /// ضبابية حركة باتجاه (درجات) وطول (بكسل).
    MotionBlur { angle: f32, length: f32 },
    /// بكسلة: مربعات بحجم size.
    Pixelate { size: f32 },
    /// موجة/تموّج: إزاحة أفقية جيبية (ماء، حرارة، علم). speed = دورات بالإطار.
    Wave { amplitude: f32, wavelength: f32, #[serde(default)] speed: f32 },
    /// ضجيج حبيبي (فيلم قديم/تلفزيون)؛ يتغير كل إطار إذا animated.
    Noise { amount: f32, #[serde(default)] mono: bool, #[serde(default = "yes")] animated: bool },
    /// شيل لون (الخلفية الخضرة): color، والسماح tolerance (0..1)، والنعومة softness.
    ChromaKey { color: u32, tolerance: f32, #[serde(default = "soft")] softness: f32 },
    /// تبلور: خلايا غير منتظمة (فورونوي) كل وحدة بلون مركزها.
    Crystallize { size: f32 },
    /// تقليل الألوان (ملصق): كل قناة تصير levels درجات.
    Posterize { levels: f32 },
    /// وهج العدسة: مصدر ضوء بنقطة (x,y) وحلقات على الخط المار بمنتصف الصورة.
    LensFlare { x: f32, y: f32, size: f32, #[serde(default = "one_f")] strength: f32 },
    /// قوس قزح: حلقة ألوان بمركز وقطر وعرض وشفافية.
    Rainbow { x: f32, y: f32, radius: f32, width: f32, #[serde(default = "half")] opacity: f32 },
    /// سطوع وتباين وتشبع (0 = بدون تغيير) ودوران اللون بالدرجات.
    Adjust { #[serde(default)] brightness: f32, #[serde(default)] contrast: f32, #[serde(default)] saturation: f32, #[serde(default)] hue: f32 },
}

fn one_f() -> f32 { 1.0 }
fn half() -> f32 { 0.5 }

impl LayerFx {
    /// ترميز ثابت لقائمة الرسم: نوع + 6 قيم.
    pub fn encode(&self) -> [f32; 7] { self.encode_at(0.0) }
    /// مثل encode بس بإطار (للمؤثرات المتحركة: الموجة والضجيج).
    pub fn encode_at(&self, frame: f32) -> [f32; 7] {
        let c = |v: u32| [(v >> 16) as f32, (v & 0xFFFF) as f32];
        match *self {
            LayerFx::Shadow { dx, dy, blur, color } => { let k = c(color); [1.0, dx, dy, blur, k[0], k[1], 0.0] }
            LayerFx::Glow { radius, color, strength } => { let k = c(color); [2.0, radius, strength, 0.0, k[0], k[1], 0.0] }
            LayerFx::Blur { radius } => [3.0, radius, 0.0, 0.0, 0.0, 0.0, 0.0],
            LayerFx::Adjust { brightness, contrast, saturation, hue } => [4.0, brightness, contrast, saturation, hue, 0.0, 0.0],
            LayerFx::MotionBlur { angle, length } => [5.0, angle, length, 0.0, 0.0, 0.0, 0.0],
            LayerFx::Pixelate { size } => [6.0, size, 0.0, 0.0, 0.0, 0.0, 0.0],
            LayerFx::Wave { amplitude, wavelength, speed } => [7.0, amplitude, wavelength, speed * frame, 0.0, 0.0, 0.0],
            LayerFx::Noise { amount, mono, animated } => [8.0, amount, if mono { 1.0 } else { 0.0 }, if animated { frame.floor() } else { 0.0 }, 0.0, 0.0, 0.0],
            LayerFx::ChromaKey { color, tolerance, softness } => { let k = c(color); [9.0, k[0], k[1], tolerance, softness, 0.0, 0.0] }
            LayerFx::Crystallize { size } => [10.0, size, 0.0, 0.0, 0.0, 0.0, 0.0],
            LayerFx::Posterize { levels } => [11.0, levels, 0.0, 0.0, 0.0, 0.0, 0.0],
            LayerFx::LensFlare { x, y, size, strength } => [12.0, x, y, size, strength, 0.0, 0.0],
            LayerFx::Rainbow { x, y, radius, width, opacity } => [13.0, x, y, radius, width, opacity, 0.0],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Cell {
    pub frame: u32,
    pub strokes: Vec<Stroke>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ImagePart {
    pub asset: Id,
    /// مناطق بديلة داخل الصورة [x,y,w,h]. المنطقة المعروضة تُختار بقناة "frame" (تبديل التعابير).
    pub regions: Vec<[f32; 4]>,
    pub region: u32,
    /// موضع مركز الصورة بإحداثيات العظمة (أو المشهد إن لم تُربط).
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub sx: f32,
    pub sy: f32,
    /// شبكة تشويه (مثل Plastic): الصورة تنقسم مربعات، ونقاطها تتبع العظام بأوزان، والصلابة تمنع الطيّ.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh: Option<ImageMesh>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ImageMesh {
    pub cols: u32,
    pub rows: u32,
    /// مكان كل نقطة بوضع الراحة (إحداثيات المشهد)، صفاً بصف: (cols+1)×(rows+1).
    pub rest: Vec<[f32; 2]>,
    pub skin: Vec<SkinW>,
    /// صلابة كل نقطة 0..1: 1 = تتحرك ويا العظمة الأقوى بس (ما تنعوج).
    #[serde(default)]
    pub rigid: Vec<f32>,
    /// أماكن خطوط الشبكة على الصورة (0..1). فارغة = متساوية. تتغير بإضافة/حذف خط أو الكثافة المتكيفة.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub us: Vec<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vs: Vec<f32>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Brush {
    Pen,
    Pencil,
    Marker,
    Ink,
    /// فرش بملمس (حبيبات الورق تبين بالخط): طباشير، فحم، ألوان مائية، بخاخ، شمع.
    Chalk,
    Charcoal,
    Watercolor,
    Spray,
    Crayon,
}

impl Brush {
    /// رقم الملمس (0 = خط ناعم بدون ملمس).
    pub fn texture(self) -> u8 {
        match self { Brush::Chalk => 1, Brush::Charcoal => 2, Brush::Watercolor => 3, Brush::Spray => 4, Brush::Crayon => 5, _ => 0 }
    }
}

/// حجم مربع الملمس المتكرر (بكسل).
pub const GRAIN_TILE: usize = 128;

fn hash2(x: i32, y: i32, k: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6b343) ^ (y as u32).wrapping_mul(0xd8163841) ^ k.wrapping_mul(0xcb1ab31f);
    h ^= h >> 13; h = h.wrapping_mul(0x5bd1e995); h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65535.0
}

/// ضجيج ناعم يتكرر كل GRAIN_TILE بكسل (حتى المربع يتلاصق بدون حدود).
fn vnoise(x: f32, y: f32, cell: f32, k: u32) -> f32 {
    let n = (GRAIN_TILE as f32 / cell).round().max(1.0) as i32;
    let (fx, fy) = (x / cell, y / cell);
    let (x0, y0) = (fx.floor() as i32, fy.floor() as i32);
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let h = |a: i32, b: i32| hash2(a.rem_euclid(n), b.rem_euclid(n), k);
    let a = h(x0, y0) + (h(x0 + 1, y0) - h(x0, y0)) * sx;
    let b = h(x0, y0 + 1) + (h(x0 + 1, y0 + 1) - h(x0, y0 + 1)) * sx;
    a + (b - a) * sy
}

/// كثافة الملمس (0..1) بنقطة من الشاشة. نفس الدالة تبني مربع الملمس للتطبيق، فالشكل واحد بالمعاينة والتصدير.
pub fn grain(kind: u8, x: f32, y: f32) -> f32 {
    let (xi, yi) = ((x.floor() as i32).rem_euclid(GRAIN_TILE as i32), (y.floor() as i32).rem_euclid(GRAIN_TILE as i32));
    let (x, y) = (xi as f32, yi as f32);
    let fine = hash2(xi, yi, kind as u32 * 7 + 1);
    match kind {
        // طباشير: حبيبات خشنة وفراغات بيضاء صغيرة
        1 => { let v = vnoise(x, y, 4.0, 11) * 0.55 + fine * 0.45; ((v - 0.28) * 2.4).clamp(0.0, 1.0) }
        // فحم: خطوط مسحوبة بالطول وحبيبات
        2 => { let v = vnoise(x, y * 0.25, 2.0, 23) * 0.5 + vnoise(x, y, 8.0, 29) * 0.25 + fine * 0.25; ((v - 0.22) * 2.0).clamp(0.12, 1.0) }
        // ألوان مائية: بقع ناعمة شفافة متفاوتة
        3 => { let v = vnoise(x, y, 32.0, 41) * 0.6 + vnoise(x, y, 8.0, 43) * 0.3 + fine * 0.1; (0.1 + (v - 0.25) * 1.6).clamp(0.2, 0.95) }
        // بخاخ: نقاط متفرقة
        4 => if fine > 0.62 { 0.55 + fine * 0.45 } else { 0.0 },
        // شمع: ملمس ورق بارز (فراغات بالحفر)
        5 => { let v = vnoise(x, y, 3.0, 53) * 0.7 + fine * 0.3; if v < 0.34 { 0.0 } else { (0.55 + v * 0.5).min(1.0) } }
        _ => 1.0,
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
    /// الضغط 0..1 (1 عندما لا يبلّغ الجهاز عن ضغط).
    pub p: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct SkinW {
    pub b0: Id,
    pub w0: f32,
    pub b1: Id,
    pub w1: f32,
    /// تأثيرات إضافية (حتى 4 عظام لكل نقطة). صفر = لا تأثير.
    #[serde(default, skip_serializing_if = "is_zero_id")]
    pub b2: Id,
    #[serde(default, skip_serializing_if = "is_zero_f")]
    pub w2: f32,
    #[serde(default, skip_serializing_if = "is_zero_id")]
    pub b3: Id,
    #[serde(default, skip_serializing_if = "is_zero_f")]
    pub w3: f32,
    /// إزاحة موضع الراحة لكل من العظمتين الأوليين (منحنيات بيزيه بين نقطتين على عظمتين: نصف المنحني
    /// يمشي ويا العظمة الأولى ونصّه ويا الثانية، فالركبة تنثني بنعومة مثل موهو بدل ما تنكسر). صفر = عادي.
    #[serde(default, skip_serializing_if = "is_zero_v")]
    pub d0: [f32; 2],
    #[serde(default, skip_serializing_if = "is_zero_v")]
    pub d1: [f32; 2],
}
fn is_zero_v(v: &[f32; 2]) -> bool { v[0] == 0.0 && v[1] == 0.0 }

fn is_zero_id(v: &Id) -> bool { *v == 0 }
fn is_zero_f(v: &f32) -> bool { *v == 0.0 }

impl SkinW {
    pub fn two(b0: Id, w0: f32, b1: Id, w1: f32) -> SkinW {
        SkinW { b0, w0, b1, w1, b2: 0, w2: 0.0, b3: 0, w3: 0.0, d0: [0.0; 2], d1: [0.0; 2] }
    }
    /// إزاحة موضع الراحة الخاصة بهاي العظمة (صفر لغير b0/b1).
    pub fn off(&self, b: Id) -> [f32; 2] {
        if b == self.b0 { self.d0 } else if b == self.b1 { self.d1 } else { [0.0; 2] }
    }
    /// أزواج (عظمة، وزن) غير الصفرية.
    pub fn pairs(&self) -> Vec<(Id, f32)> {
        [(self.b0, self.w0), (self.b1, self.w1), (self.b2, self.w2), (self.b3, self.w3)]
            .into_iter().filter(|(b, w)| *b != 0 && *w > 0.0).collect()
    }
    /// من قائمة أزواج: أكبر 4 أوزان ثم تطبيع المجموع إلى 1.
    pub fn from_pairs(mut v: Vec<(Id, f32)>) -> SkinW {
        let mut merged: Vec<(Id, f32)> = vec![];
        for (b, w) in v.drain(..) {
            if b == 0 || !(w > 0.0) { continue; }
            match merged.iter_mut().find(|e| e.0 == b) { Some(e) => e.1 += w, None => merged.push((b, w)) }
        }
        merged.sort_by(|a, b| b.1.fcmp(&a.1));
        merged.truncate(4);
        let sum: f32 = merged.iter().map(|e| e.1).sum();
        let mut out = SkinW::two(0, 0.0, 0, 0.0);
        if sum <= 0.0 { return out; }
        let g = |i: usize| merged.get(i).map_or((0, 0.0), |e| (e.0, e.1 / sum));
        (out.b0, out.w0) = g(0); (out.b1, out.w1) = g(1); (out.b2, out.w2) = g(2); (out.b3, out.w3) = g(3);
        out
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stroke {
    pub id: Id,
    pub color: u32,
    pub width: f32,
    pub brush: Brush,
    pub opacity: f32,
    pub points: Vec<Pt>,
    /// تعبئة الشكل المغلق (لون ARGB) — للأشكال وتعبئة اللاسو.
    #[serde(default)]
    pub fill: Option<u32>,
    #[serde(default)]
    pub closed: bool,
    /// أوزان الربط لكل نقطة (Linear Blend Skinning بعظمتين). الإحداثيات مخزّنة بوضع الراحة.
    #[serde(default)]
    pub skin: Option<Vec<SkinW>>,
    /// تصحيح مقابض المنحنيات عند المفاصل (موهو يعيد حساب المقبض من الجارتين بعد حركة العظام).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joints: Option<Box<Joints>>,
    /// نهايات الخط المفتوح مقطوعة (مو دائرية).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flat_caps: bool,
    /// تدرّج للتعبئة: من لون fill للون color2، على حدود الشكل (يمشي ويا الحركة).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient: Option<Gradient>,
    /// تظليل داخلي وحافة ناعمة للتعبئة (مثل موهو).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shade: Option<Shade>,
    /// ميزات إضافية (نمط موحد، كشف، سُمك متحرك، نقاط لون، تنقيط).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plus: Option<Box<crate::plus::StrokePlus>>,
}

impl Stroke {
    /// كل ألوان الخط بترتيب ثابت (للعظام الذكية الي تغيّر الألوان).
    pub fn paint(&self) -> Vec<u32> {
        let mut v = vec![self.color, self.fill.unwrap_or(0)];
        if let Some(g) = &self.gradient { v.push(g.color2); v.extend(g.mid.iter().take(g.mid_n as usize).map(|m| m.1)); }
        v
    }
    pub fn set_paint(&mut self, v: &[u32]) {
        let g = |i: usize, d: u32| v.get(i).copied().unwrap_or(d);
        self.color = g(0, self.color);
        if let Some(f) = self.fill { self.fill = Some(g(1, f)); }
        if let Some(gr) = &mut self.gradient {
            gr.color2 = g(2, gr.color2);
            for i in 0..gr.mid_n as usize { gr.mid[i].1 = g(3 + i, gr.mid[i].1); }
        }
    }
}

/// مفاصل خط منحني: يشتغل بس إذا عدد نقاط الخط بعده `n` (إذا تعدّل الخط ينطفي لوحده).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Joints {
    pub n: u32, pub list: Vec<Joint>,
    /// النقاط الي على عظمتين تلف حول المفصل بدل المزج العادي: الكوع والركبة ما ينعصرون.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub round: bool,
}

/// نقطة منحني وحدة جيرانها على عظام ثانية. كلشي بوضع الراحة: موقع النقطة وجارتيها وعظامهم،
/// والمقبضين (متجهات من النقطة)، وتأثير كل مقبض على نقاط الخط المرسومة.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Joint {
    pub p: [f32; 2], pub b: Id,
    pub prev: [f32; 2], pub pb: Id,
    pub next: [f32; 2], pub nb: Id,
    pub hin: [f32; 2], pub hout: [f32; 2],
    /// (رقم النقطة، وزن المقبض الداخل، وزن المقبض الخارج)
    pub at: Vec<(u32, f32, f32)>,
}

impl Joints {
    /// نفس تحويل نقاط الخط (تحريك/تكبير/تدوير بوضع الراحة).
    pub fn map(&mut self, f: impl Fn(f32, f32) -> (f32, f32)) {
        let o = f(0.0, 0.0);
        for j in self.list.iter_mut() {
            for q in [&mut j.p, &mut j.prev, &mut j.next] { let r = f(q[0], q[1]); *q = [r.0, r.1]; }
            for q in [&mut j.hin, &mut j.hout] { let r = f(q[0], q[1]); *q = [r.0 - o.0, r.1 - o.1]; }
        }
    }
}

/// تأثير التعبئة: `soft` ضبابية الحافة، والباقي ظل داخلي: لون يغطي الجزء الي ما تغطيه نسخة الشكل المزاحة.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Shade {
    #[serde(default)]
    pub soft: f32,
    #[serde(default)]
    pub dx: f32,
    #[serde(default)]
    pub dy: f32,
    #[serde(default)]
    pub blur: f32,
    /// 0 = بدون ظل داخلي.
    #[serde(default)]
    pub color: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Gradient {
    /// دائري من النص للأطراف، وإلا خطي.
    #[serde(default)]
    pub radial: bool,
    pub color2: u32,
    /// اتجاه الخطي بالدرجات (0 = من اليسار لليمين، 90 = من فوق لجوه).
    #[serde(default)]
    pub angle: f32,
    /// نقش بدل التدرج: 0 تدرج، 1 خطوط، 2 نقاط، 3 شطرنج، 4 تشبيك. اللون الثاني لون النقش.
    #[serde(default)]
    pub pattern: u8,
    /// حجم خلية النقش (بكسل المشهد).
    #[serde(default = "pat_size")]
    pub size: f32,
    /// ألوان وسطية للتدرج (بين لون التعبئة وcolor2): لكل واحد موضعه 0..1 ولونه. أول mid_n بس مستعملة.
    #[serde(default, skip_serializing_if = "zero_u8")]
    pub mid_n: u8,
    #[serde(default, skip_serializing_if = "no_mid")]
    pub mid: [(f32, u32); 6],
    /// بداية ونهاية التدرج بإحداثيات الشكل الأصلية (تتبع الشكل لما يتحرك)؛ بدونها ينحسب من حدود الشكل.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<[f32; 4]>,
}

fn is_zero_f32(v: &f32) -> bool { *v == 0.0 }
fn pat_size() -> f32 { 16.0 }
fn zero_u8(v: &u8) -> bool { *v == 0 }
fn no_mid(v: &[(f32, u32); 6]) -> bool { v.iter().all(|m| m.1 == 0 && m.0 == 0.0) }

impl Gradient {
    /// تدرج من لونين.
    pub fn two(radial: bool, color2: u32, angle: f32) -> Self { Gradient { radial, color2, angle, pattern: 0, size: 16.0, mid_n: 0, mid: [(0.0, 0); 6], line: None } }
    /// تدرج بأي عدد ألوان: stops = [(موضع، لون)…] مرتبة؛ يرجع (لون البداية، التدرج).
    pub fn from_stops(radial: bool, angle: f32, stops: &[(f32, u32)]) -> (u32, Self) {
        let mut st: Vec<(f32, u32)> = stops.to_vec();
        st.sort_by(|a, b| a.0.fcmp(&b.0));
        let first = st.first().map(|s| s.1).unwrap_or(0xFF000000);
        let last = st.last().map(|s| s.1).unwrap_or(first);
        let mut g = Gradient::two(radial, last, angle);
        if st.len() > 2 {
            let inner = &st[1..st.len() - 1];
            // أكثر من 6 بالنص: ناخذ عينات متساوية منها
            let pick: Vec<(f32, u32)> = if inner.len() <= 6 { inner.to_vec() } else { (0..6).map(|k| inner[k * (inner.len() - 1) / 5]).collect() };
            g.mid_n = pick.len() as u8;
            for (k, m) in pick.into_iter().enumerate() { g.mid[k] = (m.0.clamp(0.0, 1.0), m.1); }
        }
        (first, g)
    }
    /// اللون بموضع t (0..1) بين البداية c0 والنهاية color2 مروراً بالوسطية.
    pub fn sample(&self, c0: u32, t: f32) -> u32 {
        let mut pts: Vec<(f32, u32)> = vec![(0.0, c0)];
        pts.extend(self.mid.iter().take(self.mid_n as usize).copied());
        pts.push((1.0, self.color2));
        let t = t.clamp(0.0, 1.0);
        for w in pts.windows(2) {
            if t <= w[1].0 || w[1].0 >= 1.0 {
                let span = (w[1].0 - w[0].0).max(1e-6);
                let k = ((t - w[0].0) / span).clamp(0.0, 1.0);
                let ch = |c: u32, s: u32| ((c >> s) & 0xFF) as f32;
                let mut out = 0u32;
                for s in [24, 16, 8, 0] { out |= ((ch(w[0].1, s) + (ch(w[1].1, s) - ch(w[0].1, s)) * k).round() as u32) << s; }
                return out;
            }
        }
        self.color2
    }
}

/// لون النقش بنقطة (u, v) بوحدات الخلية: true = لون النقش.
pub fn pattern_hit(kind: u8, u: f32, v: f32) -> bool {
    let (fu, fv) = (u - u.floor(), v - v.floor());
    match kind {
        1 => fu < 0.5,
        2 => (fu - 0.5).powi(2) + (fv - 0.5).powi(2) < 0.09,
        3 => ((u.floor() + v.floor()) as i64).rem_euclid(2) == 1,
        _ => (fu - 0.5).abs() < 0.12 || (fv - 0.5).abs() < 0.12,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Bone {
    pub id: Id,
    pub name: String,
    pub parent: Option<Id>,
    /// التحويل المحلي في وضع الراحة (نسبة للأب).
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub sx: f32,
    pub sy: f32,
    pub length: f32,
    #[serde(default)]
    pub color: u32,
    /// حدود دوران المفصل (راديان، محلياً) — اختيارية.
    #[serde(default)]
    pub limit: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// زاوية مستقلة: العظمة تلحق مكان أبوها بس ما تدور وياه (القدم تبقى عدلة على الأرض والساق تدور).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fixed_angle: bool,
    /// مط وكبس: كل ما طالت العظمة نحفت (والعكس) حتى يبقى حجمها. 0 = بدون، 1 = حجم ثابت، أكثر = مبالغة كرتونية.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub squash: f32,
    /// تكبير العظمة ما ينتقل لأبنائها (يتحركون ويا طرفها بس حجمهم يبقى)، مثل موهو.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub solo_scale: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// جزء الجسم الذي تمثله العظمة (لنفس مفردات الطبقات).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// الشخصية/الهيكل الي تنتمي إله العظمة (مثلاً اسم طبقة العظام بموهو). لأدراج العظام.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct IkChain {
    pub id: Id,
    pub name: String,
    /// العظام من الجذر إلى الطرف (عظمتان للحل التحليلي، أكثر لـ CCD).
    pub bones: Vec<Id>,
    /// اتجاه ثني المفصل: +1 أو -1، أو 0 = تلقائي (نفس جهة الثني بالمفاتيح، مثل موهو).
    pub bend: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    X,
    Y,
    Rot,
    Sx,
    Sy,
    /// رقم المنطقة المعروضة لطبقة صورة (تبديل).
    Frame,
    /// شفافية طبقة.
    Opacity,
    /// إزاحة ترتيب رسم الطبقة (ترتيب طبقات متحرك).
    Z,
    /// استدارة الشخصية: 1 مثل الرسم، -1 معكوسة (شوف facing.rs).
    Turn,
    /// لفة الراس يمين/يسار وفوگ/جوه (-1..1).
    LookX,
    LookY,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Interp {
    Linear,
    Step,
    /// Smoothstep ثلاثي.
    Ease,
    EaseIn,
    EaseOut,
    /// منحنى الأس (متوافق مع easing Godot): c>1 تسارع، 0<c<1 تباطؤ، c<0 داخل-خارج.
    Pow { c: f32 },
    /// يتجاوز الهدف شوية ويرجع (Back): s=1.70158 قياسي.
    Back { #[serde(default = "back_s")] s: f32 },
    /// ارتداد مثل كرة تنط عند الوصول.
    Bounce,
    /// مطاط: يهتز حول الهدف ويستقر.
    Elastic,
    /// بطيء بالبداية ويتجاوز بالنهاية (Anticipation + Overshoot).
    BackInOut { #[serde(default = "back_s")] s: f32 },
    /// منحنى بمقبضين (مثل cubic-bezier): (x1,y1) و(x2,y2) بين 0 و1 للزمن، والقيمة ممكن تطلع برّه.
    Bezier { x1: f32, y1: f32, x2: f32, y2: f32 },
}

fn back_s() -> f32 { 1.70158 }

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Key {
    pub frame: f32,
    pub value: f32,
    pub interp: Interp,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
pub enum Target {
    Bone(Id),
    Layer(Id),
    /// قيمة عصا تحكم (Channel::X / Channel::Y في المدى -1..1).
    Controller(Id),
    /// كاميرا المشهد: X/Y إزاحة، Rot دوران، Sx تقريب.
    Camera,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Track {
    pub target: Target,
    pub channel: Channel,
    pub keys: Vec<Key>,
}

impl Document {
    pub fn new(name: &str, width: u32, height: u32, fps: u32, frames: u32) -> Document {
        let mut d = Document {
            schema: SCHEMA_VERSION,
            name: name.to_string(),
            width: width.clamp(16, 8192),
            height: height.clamp(16, 8192),
            fps: fps.clamp(1, 120),
            frames: frames.clamp(1, 100_000),
            background: 0xFFFF_FFFF,
            next_id: 1,
            layers: vec![],
            bones: vec![],
            tracks: vec![],
            assets: vec![],
            ik_chains: vec![],
            meta: BTreeMap::new(),
            character: None,
            controllers: vec![],
            view_sets: vec![],
            smart_bones: vec![],
            switches: vec![],
            fx: vec![],
            camera: None,
            audio: vec![],
            missing_audio: vec![],
            cycles: vec![], live: None,
            strips: vec![],
            drawers: vec![],
            backs: vec![],
            plus: None,
        };
        let id = d.alloc();
        d.layers.push(Layer::new_draw(id, "طبقة 1"));
        d
    }

    pub fn alloc(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn layer(&self, id: Id) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }
    pub fn layer_mut(&mut self, id: Id) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|l| l.id == id)
    }
    pub fn layer_index(&self, id: Id) -> Option<usize> {
        hinted(&LAYER_AT, &self.layers, id, |l| l.id)
    }
    pub fn bone(&self, id: Id) -> Option<&Bone> {
        self.bone_index(id).map(|i| &self.bones[i])
    }
    pub fn bone_mut(&mut self, id: Id) -> Option<&mut Bone> {
        self.bones.iter_mut().find(|b| b.id == id)
    }
    pub fn bone_index(&self, id: Id) -> Option<usize> {
        hinted(&BONE_AT, &self.bones, id, |b| b.id)
    }

    /// يتحقق من سلامة المشروع بعد الفتح أو الاستيراد.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema > SCHEMA_VERSION {
            return Err(format!("المشروع من نسخة أحدث ({}).", self.schema));
        }
        let mut seen = std::collections::HashSet::new();
        for l in &self.layers {
            if !seen.insert(l.id) {
                return Err(format!("معرّف طبقة مكرر {}", l.id));
            }
            if l.id >= self.next_id {
                return Err("next_id أصغر من معرّف موجود".into());
            }
            if let Some(b) = l.bone {
                if self.bone(b).is_none() {
                    return Err(format!("الطبقة {} مربوطة بعظمة غير موجودة", l.name));
                }
            }
            if let Some(c) = l.clip {
                if c == l.id || !self.layers.iter().any(|x| x.id == c) {
                    return Err(format!("الطبقة {} قناعها طبقة غير موجودة", l.name));
                }
            }
            if let Some(img) = &l.image {
                if !self.assets.iter().any(|a| a.id == img.asset) {
                    return Err(format!("الطبقة {} تشير لصورة مفقودة", l.name));
                }
            }
        }
        for b in &self.bones {
            if !seen.insert(b.id) || b.id >= self.next_id {
                return Err(format!("معرّف عظمة غير صالح {}", b.id));
            }
            if let Some(p) = b.parent {
                if self.bone(p).is_none() {
                    return Err(format!("العظمة {} أبوها مفقود", b.name));
                }
            }
        }
        if crate::rig::has_cycle(self) {
            return Err("تسلسل العظام فيه حلقة".into());
        }
        for t in &self.tracks {
            for w in t.keys.windows(2) {
                if w[0].frame > w[1].frame {
                    return Err("مفاتيح غير مرتبة".into());
                }
            }
        }
        Ok(())
    }

    /// الخلية المعروضة لطبقة عند إطار (آخر خلية تبدأ قبل الإطار أو عنده).
    pub fn cell_index_at(layer: &Layer, frame: u32) -> Option<usize> {
        let mut best: Option<usize> = None;
        for (i, c) in layer.cells.iter().enumerate() {
            if c.frame <= frame && best.map_or(true, |b| layer.cells[b].frame <= c.frame) {
                best = Some(i);
            }
        }
        best
    }
}

impl Bone {
    pub fn new(id: Id, name: &str, parent: Option<Id>, x: f32, y: f32, rot: f32, length: f32) -> Bone {
        Bone { id, name: name.into(), parent, x, y, rot, sx: 1.0, sy: 1.0, length, color: 0, limit: None,
            locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None, owner: None }
    }
}

impl Layer {
    pub fn new_draw(id: Id, name: &str) -> Layer {
        Layer {
            id,
            name: name.to_string(),
            kind: LayerKind::Draw,
            visible: true,
            locked: false,
            opacity: 1.0,
            blend: Blend::Normal,
            bone: None,
            cells: vec![Cell { frame: 0, strokes: vec![] }],
            image: None,
            part: None,
            view: None,
            pivot: None,
            group: None,
            clip: None,
            clip_invert: false,
            clip_add: vec![],
            clip_sub: vec![],
            mask_no_lines: false,
            mask_grow: 0.0,
            ground: false,
            symbol_of: None,
            parents: vec![],
            z3d: 0.0,
            effects: vec![],
            line_mods: vec![],
            lattice: None,
            effects_off: vec![],
            hooks: vec![],
            hook_to: None,
            plus: None,
        }
    }
}
fn soft() -> f32 { 0.1 }

fn is_zero(v: &f32) -> bool { *v == 0.0 }
