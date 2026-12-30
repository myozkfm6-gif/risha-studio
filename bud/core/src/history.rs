//! تراجع وإعادة: سحبة النحت تخزن الرؤوس الي تغيرت بس، وعمليات البنية تخزن الشبكة كاملة.
use crate::brush::Stroke;
use crate::math::V3;
use crate::mesh::Mesh;

enum Step {
    Verts(String, Vec<(u32, V3, f32)>),
    Whole(String, Box<Mesh>),
}

impl Step {
    fn name(&self) -> &str {
        match self {
            Step::Verts(n, _) | Step::Whole(n, _) => n,
        }
    }
    fn bytes(&self) -> usize {
        match self {
            Step::Verts(_, v) => v.len() * 20,
            Step::Whole(_, m) => m.pos.len() * 90 + m.paint.bytes(),
        }
    }
    /// يطبق الخطوة ويرجع عكسها
    fn swap(self, m: &mut Mesh) -> Step {
        match self {
            Step::Verts(n, mut list) => {
                let mut ids = Vec::with_capacity(list.len());
                for (v, p, k) in list.iter_mut() {
                    let i = *v as usize;
                    std::mem::swap(&mut m.pos[i], p);
                    std::mem::swap(&mut m.mask[i], k);
                    ids.push(*v);
                }
                m.moved(&ids);
                Step::Verts(n, list)
            }
            Step::Whole(n, mut other) => {
                std::mem::swap(m, &mut other);
                Step::Whole(n, other)
            }
        }
    }
}

#[derive(Default)]
pub struct History {
    done: Vec<Step>,
    undone: Vec<Step>,
}

/// حد الذاكرة للسجل (الرام 4 گيگا)
const LIMIT: usize = 160 * 1024 * 1024;

impl History {
    fn push(&mut self, s: Step) {
        self.undone.clear();
        self.done.push(s);
        while self.done.len() > 1 && self.done.iter().map(Step::bytes).sum::<usize>() > LIMIT {
            self.done.remove(0);
        }
    }
    pub fn stroke(&mut self, name: &str, s: &Stroke) {
        if !s.before.is_empty() {
            let list = s.before.iter().map(|(&v, &(p, k))| (v, p, k)).collect();
            self.push(Step::Verts(name.into(), list));
        }
    }
    /// تنحفظ قبل أي عملية تغير البنية
    pub fn whole(&mut self, name: &str, before: &Mesh) {
        self.push(Step::Whole(name.into(), Box::new(before.clone())));
    }
    pub fn undo(&mut self, m: &mut Mesh) -> bool {
        self.done.pop().map(|s| self.undone.push(s.swap(m))).is_some()
    }
    pub fn redo(&mut self, m: &mut Mesh) -> bool {
        self.undone.pop().map(|s| self.done.push(s.swap(m))).is_some()
    }
    pub fn names(&self) -> Vec<&str> {
        self.done.iter().map(Step::name).collect()
    }
    /// يرجع (أو يعيد) لحد ما يبقى count خطوة منفذة
    pub fn go_to(&mut self, m: &mut Mesh, count: usize) {
        while self.done.len() > count && self.undo(m) {}
        while self.done.len() < count && self.redo(m) {}
    }
}
