using UnityEngine;

namespace DarkColony.World
{
    /// <summary>Procedural humanoid locomotion/action pose. No Animator asset is needed; limbs are driven per frame.</summary>
    public static class ColonistAnimator
    {
        public struct Pose { public float bob, legL, legR, armL, armR, lean, tool; }
        public static Pose Evaluate(int animState, float time, float id, float moveSpeed = 0f)
        {
            Pose p = default; float phase = time * 9.5f + id * 0.73f;
            if (animState == 6) { p.legL = 78f; p.legR = 70f; p.armL = 18f; p.armR = 22f; p.lean = 62f; p.bob = -0.12f; return p; }
            if (animState == 7 || animState == 8) { p.legL = 42f; p.legR = 42f; p.armL = -12f; p.armR = -12f; p.lean = 18f; p.bob = -0.08f; return p; }
            if (animState == 1)
            {
                float s = Mathf.Sin(phase); p.legL = s * 34f; p.legR = -s * 34f; p.armL = -s * 28f; p.armR = s * 28f; p.bob = Mathf.Abs(Mathf.Cos(phase)) * 0.045f; p.lean = 7f; return p;
            }
            if (animState == 2 || animState == 3 || animState == 4 || animState == 12)
            {
                float s = Mathf.Sin(phase * 1.25f); p.armL = -18f + s * 36f; p.armR = -12f - s * 36f; p.tool = s * 1f; p.legL = s * 7f; p.legR = -s * 7f; p.bob = Mathf.Abs(s) * 0.022f; p.lean = 9f; return p;
            }
            if (animState == 8 || animState == 11) { p.armL = -20f; p.armR = -20f; p.legL = Mathf.Sin(phase) * 24f; p.legR = -p.legL; p.bob = Mathf.Abs(Mathf.Sin(phase)) * 0.025f; return p; }
            p.bob = Mathf.Sin(time * 2.2f + id) * 0.018f; p.armL = 5f + Mathf.Sin(time * 1.7f + id) * 3f; p.armR = -5f - Mathf.Sin(time * 1.7f + id) * 3f; return p;
        }
    }
}
