//! أدراج العظام (فكرة إضافة Smart Bone Drawers بموهو): الشخصية ← أدراج بأسماء ← عظام، لكل عظمة رقم زاويتها.
//! الترتيب ينحفظ ويا المشروع (Document::drawers). الترتيب التلقائي يجمع العظام حسب أسمائها.

use crate::model::*;

/// الأدراج المعروفة بالترتيب، وكلمات أسماء العظام الي تنتمي إلها (إنكليزي وعربي).
const CATEGORIES: &[(&str, &[&str])] = &[
    ("الوجه والعيون", &["eye", "iz", "brow", "lid", "pupil", "blink", "face", "cheek", "عين", "حاجب", "جفن", "وجه", "خد"]),
    ("الفم", &["mouth", "lip", "jaw", "teeth", "tongue", "smile", "فم", "شفة", "شفاه", "فك", "لسان"]),
    ("الراس والرقبة", &["head", "neck", "skull", "nose", "noz", "ear", "راس", "رأس", "رقبة", "انف", "أنف", "اذن", "أذن"]),
    ("الإيدين", &["arm", "hand", "finger", "thumb", "elbow", "shoulder", "wrist", "palm", "clav", "ايد", "يد", "إيد", "اصبع", "إصبع", "كتف", "كوع", "ذراع"]),
    ("الرجلين", &["leg", "foot", "feet", "knee", "thigh", "shin", "toe", "ankle", "heel", "رجل", "قدم", "ركبة", "فخذ", "ساق"]),
    ("الشعر والذيل والملابس", &["hair", "tail", "cloth", "cape", "skirt", "scarf", "mane", "شعر", "ذيل", "ملابس", "عباية", "تنورة"]),
    ("الجسم", &["spine", "chest", "torso", "body", "hip", "pelvis", "root", "waist", "belly", "back", "جسم", "صدر", "ظهر", "ورك", "بطن"]),
];
const OTHER: &str = "ثانية";

fn has_word(name: &str, w: &str) -> bool {
    let n = name.to_lowercase();
    if w.is_ascii() {
        // كلمة إنكليزية: تطابق بداية مقطع (حتى "eye" ما تمسك "key" و"leg" تمسك "leg_l")
        n.split(|c: char| !c.is_ascii_alphabetic()).any(|t| t.starts_with(w)) || (w.len() >= 4 && n.contains(w))
    } else {
        n.contains(w)
    }
}

/// الدرج المناسب لعظمة حسب اسمها وجزئها.
pub fn category(b: &Bone) -> &'static str {
    let key = format!("{} {}", b.name, b.part.clone().unwrap_or_default());
    for (cat, words) in CATEGORIES {
        if words.iter().any(|w| has_word(&key, w)) { return cat; }
    }
    OTHER
}

/// اسم الشخصية الي تنتمي إلها العظمة: صاحبها (owner)، وإلا اسم أعلى عظمة بسلسلتها
/// (وإذا المشروع بي سلسلة وحدة بس: «الشخصية»).
fn character_of(doc: &Document, b: &Bone) -> String {
    if let Some(g) = b.owner.as_deref().map(str::trim).filter(|g| !g.is_empty()) {
        return g.split('/').next().unwrap_or(g).to_string();
    }
    if doc.bones.iter().filter(|x| x.parent.is_none() && x.owner.is_none()).count() <= 1 {
        return "الشخصية".into();
    }
    let mut cur = b;
    let mut guard = 0;
    while let Some(p) = cur.parent.and_then(|p| doc.bone(p)) {
        cur = p;
        guard += 1;
        if guard > 500 { break; }
    }
    cur.name.clone()
}

/// ترتيب تلقائي: شخصية لكل مجموعة/سلسلة عظام، وداخلها أدراج حسب الأسماء.
/// smart_only: إذا المشروع بي عظام ذكية، ناخذ بس العظام الذكية (مثل الإضافة الأصلية).
pub fn auto(doc: &Document, smart_only: bool) -> Vec<DrawerSet> {
    let smart: Vec<Id> = doc.smart_bones.iter().map(|s| s.bone).collect();
    let use_smart = smart_only && !smart.is_empty();
    let mut sets: Vec<DrawerSet> = vec![];
    for b in &doc.bones {
        if use_smart && !smart.contains(&b.id) { continue; }
        let ch = character_of(doc, b);
        let si = match sets.iter().position(|s| s.name == ch) {
            Some(i) => i,
            None => { sets.push(DrawerSet { name: ch, open: true, drawers: vec![] }); sets.len() - 1 }
        };
        // اسم العظمة الذكية (مثل eyes close) أوضح من اسم العظمة
        let probe = match doc.smart_bones.iter().find(|s| s.bone == b.id) {
            Some(s) => Bone { name: format!("{} {}", s.name, b.name), ..b.clone() },
            None => b.clone(),
        };
        let cat = category(&probe);
        let set = &mut sets[si];
        let di = match set.drawers.iter().position(|d| d.name == cat) {
            Some(i) => i,
            None => { set.drawers.push(Drawer { name: cat.into(), open: false, bones: vec![] }); set.drawers.len() - 1 }
        };
        set.drawers[di].bones.push(b.id);
    }
    // ترتيب الأدراج مثل قائمة التصنيفات، و«ثانية» بالأخير
    let rank = |n: &str| CATEGORIES.iter().position(|(c, _)| *c == n).unwrap_or(CATEGORIES.len());
    for s in &mut sets {
        s.drawers.sort_by_key(|d| rank(&d.name));
        if let Some(d) = s.drawers.first_mut() { d.open = true; }
    }
    sets
}

/// يشيل العظام الي انحذفت والأدراج الفاضية بأسماء مكررة ما يمسها (المستخدم يقرر يحذفها).
pub fn clean(doc: &Document, sets: &mut [DrawerSet]) {
    for s in sets.iter_mut() {
        for d in s.drawers.iter_mut() {
            d.bones.retain(|id| doc.bone(*id).is_some());
            let mut seen = std::collections::HashSet::new();
            d.bones.retain(|id| seen.insert(*id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rig() -> Document {
        let mut d = Document::new("t", 100, 100, 12, 10);
        let mk = |id: Id, name: &str, parent: Option<Id>, group: &str| { let mut b = Bone::new(id, name, parent, 0.0, 0.0, 0.0, 10.0); b.owner = Some(group.into()); b };
        d.bones = vec![
            mk(1, "root", None, "man"), mk(2, "head", Some(1), "man"), mk(3, "eye_L", Some(2), "man/head"),
            mk(4, "arm_R", Some(1), "man"), mk(5, "leg L", Some(1), "man"), mk(6, "jaw", Some(2), "man"),
            mk(7, "tail", None, "donkey"), mk(8, "keyring", None, "donkey"),
        ];
        d.next_id = 100;
        d
    }

    #[test]
    fn auto_groups_by_character_and_name() {
        let d = rig();
        let sets = auto(&d, true);
        assert_eq!(sets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), vec!["man", "donkey"]);
        let man = &sets[0];
        let find = |id: Id| man.drawers.iter().find(|x| x.bones.contains(&id)).map(|x| x.name.as_str());
        assert_eq!(find(3), Some("الوجه والعيون"));
        assert_eq!(find(6), Some("الفم"));
        assert_eq!(find(2), Some("الراس والرقبة"));
        assert_eq!(find(4), Some("الإيدين"));
        assert_eq!(find(5), Some("الرجلين"));
        assert_eq!(find(1), Some("الجسم"));
        // "keyring" ما ينحسب عين
        let donkey = &sets[1];
        assert!(donkey.drawers.iter().any(|x| x.name == OTHER && x.bones.contains(&8)));
        assert!(donkey.drawers.iter().any(|x| x.name == "الشعر والذيل والملابس" && x.bones.contains(&7)));
        // ترتيب ثابت: الوجه قبل الجسم
        let names: Vec<&str> = man.drawers.iter().map(|x| x.name.as_str()).collect();
        assert!(names.iter().position(|n| *n == "الوجه والعيون") < names.iter().position(|n| *n == "الجسم"));
    }

    #[test]
    fn smart_only_takes_smart_bones() {
        let mut d = rig();
        d.smart_bones.push(SmartBone { bone: 3, name: "blink".into(), curve: vec![], samples: vec![], paint: vec![], alpha: vec![], grad: vec![] });
        let sets = auto(&d, true);
        let all: Vec<Id> = sets.iter().flat_map(|s| s.drawers.iter().flat_map(|x| x.bones.clone())).collect();
        assert_eq!(all, vec![3]);
        let sets = auto(&d, false);
        assert_eq!(sets.iter().flat_map(|s| s.drawers.iter().map(|x| x.bones.len())).sum::<usize>(), 8);
    }

    #[test]
    fn clean_drops_missing_and_duplicate_bones() {
        let d = rig();
        let mut sets = vec![DrawerSet { name: "x".into(), open: true, drawers: vec![Drawer { name: "y".into(), open: true, bones: vec![3, 999, 3, 4] }] }];
        clean(&d, &mut sets);
        assert_eq!(sets[0].drawers[0].bones, vec![3, 4]);
    }
}
