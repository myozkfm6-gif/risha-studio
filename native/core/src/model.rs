//! نموذج مشروع ريشة. كل عنصر له معرّف رقمي ثابت داخل المشروع (لا نعتمد على الأسماء كمفاتيح).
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
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Brush {
    Pen,
    Pencil,
    Marker,
    Ink,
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
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct IkChain {
    pub id: Id,
    pub name: String,
    /// العظام من الجذر إلى الطرف (عظمتان للحل التحليلي، أكثر لـ CCD).
    pub bones: Vec<Id>,
    /// اتجاه ثني المفصل: +1 أو -1.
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
}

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
        self.layers.iter().position(|l| l.id == id)
    }
    pub fn bone(&self, id: Id) -> Option<&Bone> {
        self.bones.iter().find(|b| b.id == id)
    }
    pub fn bone_mut(&mut self, id: Id) -> Option<&mut Bone> {
        self.bones.iter_mut().find(|b| b.id == id)
    }
    pub fn bone_index(&self, id: Id) -> Option<usize> {
        self.bones.iter().position(|b| b.id == id)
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
        }
    }
}
