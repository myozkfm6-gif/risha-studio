"""اختبار فريق الوكلاء بنموذج تجريبي مكتوب (بدون نت): يتأكد إن المحرك ينفذ الخطة فعلاً، والناقد يقيس حركة حقيقية،
والربط برمز لمرة وحدة يشتغل. النموذج الحقيقي ينفحص على السيرفر بأمر llm-check."""
import json, os, shutil, sys, tempfile, unittest
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
os.environ.setdefault("RISHA_ENGINE", os.path.join(HERE, "../../native/target/release/risha"))
import risha_agents as A

EX = os.path.join(HERE, "../../app/src/main/assets/examples")


def scripted(replies):
    it = iter(replies)
    def chat(system, user, max_tokens=700):
        return next(it)
    return chat


class TeamTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        A.DATA = self.tmp

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_walk_plan_is_executed_by_engine(self):
        A.chat = scripted([
            'خطة: {"say":"الثعلب يمشي","seconds":4,"moves":[{"preset":"walk","from_sec":0,"to_sec":4,"across":true,"direction":1,"strength":1},{"preset":"fly","from_sec":0,"to_sec":1}]}',
            '{"ok":true,"say":"الحركة واضحة","strength_factor":1}',
        ])
        out = os.path.join(self.tmp, "o.risha"); lines = []
        s = A.run_team(os.path.join(EX, "fox.risha"), "خلي الثعلب يمشي 4 ثواني من البداية للنهاية", out, lambda a, t: lines.append((a, t)))
        info = json.loads(A.engine("info", out))
        self.assertEqual(info["frames"], 4 * info["fps"])
        self.assertTrue(s["changed"] and s["approved"])
        self.assertEqual([m["preset"] for m in s["moves"]], ["walk"], "الحركة الغير موجودة (fly) تنرفض")
        self.assertGreater(s["score"]["moved"], 0.005, "الناقد لازم يقيس حركة حقيقية")
        self.assertGreater(s["score"]["travel"], 0.5, "المشي عبر اللوحة لازم ينقاس انتقال حقيقي")
        self.assertEqual({a for a, _ in lines}, {"director", "rigger", "animator", "critic"})

    def test_critic_retry_and_rig_from_scratch(self):
        src = os.path.join(EX, "fox.risha")
        info = json.loads(A.engine("info", src))
        A.chat = scripted([
            '{"say":"تلويح","seconds":2,"moves":[{"preset":"idle","from_sec":0,"to_sec":2,"strength":0.4}]}',
            '{"ok":false,"say":"ضعيفة","strength_factor":1.8}',
            '{"ok":true,"say":"هسه زينة"}',
        ])
        out = os.path.join(self.tmp, "o.risha"); lines = []
        s = A.run_team(src, "خليه يتنفس", out, lambda a, t: lines.append((a, t)))
        self.assertTrue(any("عدلت قوة الحركة" in t for a, t in lines))
        self.assertTrue(s["approved"])
        self.assertGreater(info["bones"], 0)

    def test_no_motion_request_keeps_project(self):
        A.chat = scripted(['{"say":"هذا رسم مو حركة","seconds":3,"moves":[]}'])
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
        A.chat = scripted(["ما أعرف", "ولا هسه"])
        with self.assertRaises(A.TeamError):
            A.run_team(os.path.join(EX, "fox.risha"), "حركه", os.path.join(self.tmp, "o.risha"), lambda a, t: None)


if __name__ == "__main__":
    unittest.main()
