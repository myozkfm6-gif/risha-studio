"""اختبار فريق الوكلاء بنموذج تجريبي مكتوب (بدون نت): يتأكد إن المحرك ينفذ الخطة فعلاً، والناقد يقيس حركة حقيقية،
والربط برمز لمرة وحدة يشتغل. النموذج الحقيقي ينفحص على السيرفر بأمر llm-check."""
import json, os, shutil, sys, tempfile, unittest
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
os.environ.setdefault("RISHA_ENGINE", os.path.join(HERE, "../../native/target/release/risha"))
import risha_agents as A

EX = os.path.join(HERE, "../../app/src/main/assets/examples")


def scripted(by_role):
    """نموذج تجريبي يرد حسب دور الوكيل (من رسالة النظام)، لأن العمّال يشتغلون بالتوازي."""
    its = {k: iter(v) for k, v in by_role.items()}
    tags = {"director": "«المخرج»", "coord": "«المنسّق»", "worker": "«عامل وضعيات»", "critic": "«الناقد»"}
    def chat(system, user, max_tokens=700):
        for k, t in tags.items():
            if t in system and k in its:
                return next(its[k])
        raise AssertionError("دور ما متوقع: " + system[:40])
    return chat


IMAGINE = {
    "director": ['{"say":"تمام","beats":["يمشي 3 ثواني","يهز راسه 2 ثانية","يرجع يمشي عكس الاتجاه 3 ثواني","ينام على الأرض ثانية","يبقى نايم ثانيتين"]}'],
    "coord": ['{"tasks":[{"do":"preset","preset":"walk","seconds":3},{"do":"preset","preset":"nod","seconds":2},'
              '{"do":"preset","preset":"walk","seconds":3,"turn":true},{"do":"preset","preset":"fly","seconds":1},'
              '{"do":"pose","seconds":1,"desc":"ينام على جنبه على الأرض"},{"do":"hold","seconds":2}]}'],
    "worker": ['{"bones":[{"bone":"root","rot":-85},{"bone":"head","rot":15},{"bone":"tail","rot":30},{"bone":"wing_x","rot":5}]}'],
    "critic": ['{"ok":true,"say":"زين"}'],
}


class TeamTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        A.DATA = self.tmp

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_who_reaches_engine_only_for_real_characters(self):
        chars = [{"index": 1, "name": "donkey"}, {"index": 2, "name": "ababa"}]
        raw = [{"do": "preset", "preset": "wave", "seconds": 2, "who": 2}, {"do": "preset", "preset": "walk", "seconds": 2, "who": 7},
               {"do": "pose", "desc": "ينحني", "seconds": 1, "who": "1"}, {"do": "hold", "seconds": 1, "who": 1}]
        tasks = A.plan_tasks(raw, {"wave", "walk"}, chars)
        self.assertEqual([t.get("who") for t in tasks], ["2", None, "1", None])
        steps, _ = A.build_task_steps(24, tasks, {"t3": [{"bone": "head", "rot": 10}]}, {})
        self.assertEqual([x["a"].get("who") for x in steps[2:]], ["2", None, "1"])
        self.assertTrue(all("who" not in t for t in A.plan_tasks(raw, {"wave", "walk"})), "مشهد بشخصية وحدة: بدون تغيير")

    def test_imagined_sequence_is_executed_by_engine(self):
        A.chat = scripted(IMAGINE)
        src = os.path.join(EX, "fox.risha")
        out = os.path.join(self.tmp, "o.risha"); lines = []
        s = A.run_team(src, "خليه يمشي 3 ثواني وبعده يهز راسه وبعده يرجع يمشي عكس الاتجاه وبعده ينام على الأرض", out,
                       lambda a, t: lines.append((a, t)))
        info = json.loads(A.engine("info", out))
        self.assertEqual(info["frames"], 11 * info["fps"], "3+2+3+1+2 ثانية")
        self.assertEqual([t["do"] for t in s["tasks"]], ["preset", "preset", "preset", "pose", "hold"], "fly تنرفض")
        rv = s["review"]
        t1, t3 = rv["t1"], rv["t3"]
        self.assertGreater(abs(t1["dx"]), 0.02, "المشي الأول ينقل الشخصية")
        self.assertLess(t1["dx"] * t3["dx"], 0, "الرجعة بعكس الاتجاه فعلاً")
        self.assertGreater(rv["t4"]["motion"], 0.002, "النوم وضعية حقيقية")
        self.assertTrue(s["approved"])
        self.assertLess(s["took"], 60)
        self.assertTrue({"director", "coordinator", "rigger", "workers", "animator", "reviewer", "critic"} <= {a for a, _ in lines})
        # الثعلب نايم بالنهاية: أعرض مما هو طويل، وعلى الأرض (نفس أوطى نقطة تقريباً)، وداخل اللوحة
        b0, b1 = A.query(out, "char_bounds", {"frames": [0, info["frames"] - 1]})
        self.assertGreater(b1[2] - b1[0], b1[3] - b1[1])
        self.assertLess(abs(b1[3] - b0[3]), 25)
        self.assertGreaterEqual(b1[0], 0); self.assertLessEqual(b1[2], info["width"])

    def test_critic_fix_round(self):
        A.chat = scripted({
            "director": ['{"say":"","beats":["يرفع إيده"]}'],
            "coord": ['{"tasks":[{"do":"pose","seconds":1,"desc":"يرفع إيده","back":true}]}'],
            "worker": ['{"bones":[{"bone":"arm_r","rot":0.1}]}', '{"bones":[{"bone":"arm_r","rot":-150}]}'],
            "critic": ['{"ok":false,"say":"ما بانت","fixes":[{"id":"t1","redo":"ارفع الإيد فوك الراس"}]}'],
        })
        out = os.path.join(self.tmp, "o.risha"); lines = []
        s = A.run_team(os.path.join(EX, "fox.risha"), "خليه يرفع إيده", out, lambda a, t: lines.append((a, t)))
        self.assertTrue(any("عدت الوضعيات" in t for a, t in lines))
        self.assertTrue(s["approved"], s["review"])

    def test_no_motion_request_keeps_project(self):
        A.chat = scripted({"director": ['{"say":"هذا رسم مو حركة","beats":[]}']})
        out = os.path.join(self.tmp, "o.risha")
        s = A.run_team(os.path.join(EX, "fox.risha"), "ارسم بيت", out, lambda a, t: None)
        self.assertFalse(s["changed"])
        with open(out, "rb") as a, open(os.path.join(EX, "fox.risha"), "rb") as b:
            self.assertEqual(a.read(), b.read())

    def test_pairing_is_one_time(self):
        c = A.new_pair_code()
        t = A.redeem(c)
        self.assertTrue(t and A.authorized(t))
        self.assertIsNone(A.redeem(c), "الرمز ينستخدم مرة وحدة")
        self.assertFalse(A.authorized("x"))

    def test_bad_model_output_is_an_honest_error(self):
        A.chat = scripted({"director": ["ما أعرف", "ولا هسه"]})
        with self.assertRaises(A.TeamError):
            A.run_team(os.path.join(EX, "fox.risha"), "حركه", os.path.join(self.tmp, "o.risha"), lambda a, t: None)


if __name__ == "__main__":
    unittest.main()
