#pragma warning disable UAL0010, UAL0013
using System.Collections.Generic;
using UnityEngine;

namespace DarkColony.World
{
    /// <summary>Small procedural meshes so the project needs no imported art or third-party packages.</summary>
    public static class MeshFactory
    {
        private static Mesh _cube, _cylinder, _cone, _sphere, _ring, _ringThin, _tile, _disc, _quad, _treePine, _treeRound, _mountainSpire, _oreVein, _hat, _hatBand, _cloak;
        private static Mesh _roofPitched, _roofPyramid, _roofArched, _tower, _chimney, _tent, _kiln, _mineEntrance, _anvil, _gear;
        public static Mesh Cube { get { if (_cube == null) _cube = CreateCube(); return _cube; } }
        public static Mesh Cylinder { get { if (_cylinder == null) _cylinder = CreateCylinder(14, 0.5f, 0.5f, 1f); return _cylinder; } }
        public static Mesh Cone { get { if (_cone == null) _cone = CreateCylinder(10, 0.03f, 0.62f, 1f); return _cone; } }
        public static Mesh Sphere { get { if (_sphere == null) _sphere = CreateSphere(12, 8); return _sphere; } }
        public static Mesh HexRing { get { if (_ring == null) _ring = CreateHexRing(0.84f, 1.045f); return _ring; } }
        public static Mesh HexRingThin { get { if (_ringThin == null) _ringThin = CreateHexRing(0.935f, 1.045f); return _ringThin; } }
        public static Mesh HexTile { get { if (_tile == null) _tile = CreateHexTile(); return _tile; } }
        public static Mesh Disc { get { if (_disc == null) _disc = CreateDisc(24, 0.5f); return _disc; } }
        public static Mesh Quad { get { if (_quad == null) _quad = CreateQuad(); return _quad; } }
        public static Mesh TreePine { get { if (_treePine == null) _treePine = CreateTreePine(); return _treePine; } }
        public static Mesh TreeRound { get { if (_treeRound == null) _treeRound = CreateTreeRound(); return _treeRound; } }
        public static Mesh MountainSpire { get { if (_mountainSpire == null) _mountainSpire = CreateMountainSpire(); return _mountainSpire; } }
        public static Mesh OreVein { get { if (_oreVein == null) _oreVein = CreateOreVein(); return _oreVein; } }
        public static Mesh Hat { get { if (_hat == null) _hat = CreateHat(); return _hat; } }
        public static Mesh HatBand { get { if (_hatBand == null) _hatBand = CreateHatBand(); return _hatBand; } }
        public static Mesh Cloak { get { if (_cloak == null) _cloak = CreateCloak(); return _cloak; } }
        public static Mesh RoofPitched { get { if (_roofPitched == null) _roofPitched = CreateRoofPitched(); return _roofPitched; } }
        public static Mesh RoofPyramid { get { if (_roofPyramid == null) _roofPyramid = CreateRoofPyramid(); return _roofPyramid; } }
        public static Mesh RoofArched { get { if (_roofArched == null) _roofArched = CreateRoofArched(); return _roofArched; } }
        public static Mesh Tower { get { if (_tower == null) _tower = CreateTower(); return _tower; } }
        public static Mesh Chimney { get { if (_chimney == null) _chimney = CreateChimney(); return _chimney; } }
        public static Mesh Tent { get { if (_tent == null) _tent = CreateTent(); return _tent; } }
        public static Mesh Kiln { get { if (_kiln == null) _kiln = CreateKiln(); return _kiln; } }
        public static Mesh MineEntrance { get { if (_mineEntrance == null) _mineEntrance = CreateMineEntrance(); return _mineEntrance; } }
        public static Mesh Anvil { get { if (_anvil == null) _anvil = CreateAnvil(); return _anvil; } }
        public static Mesh Gear { get { if (_gear == null) _gear = CreateGear(); return _gear; } }

        private static void AppendMesh(List<Vector3> v, List<Vector3> n, List<int> t, List<Color> c, Mesh src, Matrix4x4 m, Color color)
        {
            int start = v.Count; Vector3[] sv = src.vertices; Vector3[] sn = src.normals; int[] st = src.triangles;
            for (int i = 0; i < sv.Length; i++) { v.Add(m.MultiplyPoint3x4(sv[i])); n.Add(m.MultiplyVector(sn[i]).normalized); c.Add(color); }
            for (int i = 0; i < st.Length; i++) t.Add(start + st[i]);
        }
        private static void AddFlatTri(List<Vector3> v, List<Vector3> n, List<int> t, List<Color> c, Vector3 a, Vector3 b, Vector3 d, Color color)
        {
            Vector3 normal = Vector3.Cross(b - a, d - a).normalized; int s = v.Count;
            v.Add(a); v.Add(b); v.Add(d); n.Add(normal); n.Add(normal); n.Add(normal); c.Add(color); c.Add(color); c.Add(color);
            t.Add(s); t.Add(s + 1); t.Add(s + 2);
        }
        private static void AddFlatQuad(List<Vector3> v, List<Vector3> n, List<int> t, List<Color> c, Vector3 a, Vector3 b, Vector3 d, Vector3 e, Color color)
        {
            Vector3 normal = Vector3.Cross(b - a, d - a).normalized; int s = v.Count;
            v.Add(a); v.Add(b); v.Add(d); v.Add(e); for (int i = 0; i < 4; i++) { n.Add(normal); c.Add(color); }
            t.Add(s); t.Add(s + 1); t.Add(s + 2); t.Add(s); t.Add(s + 2); t.Add(s + 3);
        }
        /// <summary>Gable roof prism: unit footprint (1 x 1), ridge along X, height 1; origin at the eaves plane.</summary>
        private static Mesh CreateRoofPitched()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>(); Color w = Color.white;
            AddFlatQuad(v, n, t, c, new Vector3(-0.5f, 0f, 0.5f), new Vector3(0.5f, 0f, 0.5f), new Vector3(0.5f, 1f, 0f), new Vector3(-0.5f, 1f, 0f), w);
            AddFlatQuad(v, n, t, c, new Vector3(0.5f, 0f, -0.5f), new Vector3(-0.5f, 0f, -0.5f), new Vector3(-0.5f, 1f, 0f), new Vector3(0.5f, 1f, 0f), w);
            AddFlatTri(v, n, t, c, new Vector3(0.5f, 0f, 0.5f), new Vector3(0.5f, 0f, -0.5f), new Vector3(0.5f, 1f, 0f), w);
            AddFlatTri(v, n, t, c, new Vector3(-0.5f, 0f, -0.5f), new Vector3(-0.5f, 0f, 0.5f), new Vector3(-0.5f, 1f, 0f), w);
            AddFlatQuad(v, n, t, c, new Vector3(-0.5f, 0f, -0.5f), new Vector3(0.5f, 0f, -0.5f), new Vector3(0.5f, 0f, 0.5f), new Vector3(-0.5f, 0f, 0.5f), w);
            return Finish(new Mesh { name = "DC_RoofPitched" }, v, n, t, c);
        }
        /// <summary>Four-sided hip/pyramid roof: unit footprint, apex at height 1; origin at the eaves plane.</summary>
        private static Mesh CreateRoofPyramid()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>(); Color w = Color.white;
            AddFlatTri(v, n, t, c, new Vector3(-0.5f, 0f, 0.5f), new Vector3(0.5f, 0f, 0.5f), new Vector3(0f, 1f, 0f), w);
            AddFlatTri(v, n, t, c, new Vector3(0.5f, 0f, 0.5f), new Vector3(0.5f, 0f, -0.5f), new Vector3(0f, 1f, 0f), w);
            AddFlatTri(v, n, t, c, new Vector3(0.5f, 0f, -0.5f), new Vector3(-0.5f, 0f, -0.5f), new Vector3(0f, 1f, 0f), w);
            AddFlatTri(v, n, t, c, new Vector3(-0.5f, 0f, -0.5f), new Vector3(-0.5f, 0f, 0.5f), new Vector3(0f, 1f, 0f), w);
            AddFlatQuad(v, n, t, c, new Vector3(-0.5f, 0f, -0.5f), new Vector3(0.5f, 0f, -0.5f), new Vector3(0.5f, 0f, 0.5f), new Vector3(-0.5f, 0f, 0.5f), w);
            return Finish(new Mesh { name = "DC_RoofPyramid" }, v, n, t, c);
        }
        /// <summary>Low-poly barrel vault for glasshouses: spans X (ridge) and Z (width), arch rises to height 1.</summary>
        private static Mesh CreateRoofArched()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>(); Color w = Color.white; const int seg = 6;
            for (int i = 0; i < seg; i++)
            {
                float t0 = Mathf.PI * i / seg, t1 = Mathf.PI * (i + 1) / seg;
                Vector3 a = new Vector3(-0.5f, Mathf.Sin(t0), Mathf.Cos(t0) * 0.5f), b = new Vector3(0.5f, Mathf.Sin(t0), Mathf.Cos(t0) * 0.5f);
                Vector3 d = new Vector3(0.5f, Mathf.Sin(t1), Mathf.Cos(t1) * 0.5f), e = new Vector3(-0.5f, Mathf.Sin(t1), Mathf.Cos(t1) * 0.5f);
                AddFlatQuad(v, n, t, c, a, b, d, e, w);
            }
            for (int side = 0; side < 2; side++)
            {
                float x = side == 0 ? 0.5f : -0.5f; Vector3 center = new Vector3(x, 0f, 0f);
                for (int i = 0; i < seg; i++)
                {
                    float t0 = Mathf.PI * i / seg, t1 = Mathf.PI * (i + 1) / seg;
                    Vector3 p0 = new Vector3(x, Mathf.Sin(t0), Mathf.Cos(t0) * 0.5f), p1 = new Vector3(x, Mathf.Sin(t1), Mathf.Cos(t1) * 0.5f);
                    if (side == 0) AddFlatTri(v, n, t, c, center, p1, p0, w); else AddFlatTri(v, n, t, c, center, p0, p1, w);
                }
            }
            AddFlatQuad(v, n, t, c, new Vector3(-0.5f, 0f, -0.5f), new Vector3(0.5f, 0f, -0.5f), new Vector3(0.5f, 0f, 0.5f), new Vector3(-0.5f, 0f, 0.5f), w);
            return Finish(new Mesh { name = "DC_RoofArched" }, v, n, t, c);
        }
        /// <summary>Square keep shaft with corbelled parapet and merlons; flat top at 2.32, origin on the ground.</summary>
        private static Mesh CreateTower()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>(); Color w = Color.white;
            AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(0f, 0.95f, 0f), Quaternion.Euler(0f, 45f, 0f), new Vector3(0.66f, 1.90f, 0.66f)), w);
            AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(0f, 1.95f, 0f), Quaternion.Euler(0f, 45f, 0f), new Vector3(0.90f, 0.14f, 0.90f)), w);
            float[] mx = { -0.48f, 0.48f, -0.48f, 0.48f, 0.52f, -0.52f, 0f, 0f };
            float[] mz = { -0.48f, -0.48f, 0.48f, 0.48f, 0f, 0f, 0.52f, -0.52f };
            for (int i = 0; i < 8; i++) AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(mx[i], 2.16f, mz[i]), Quaternion.identity, new Vector3(0.28f, 0.32f, 0.28f)), w);
            return Finish(new Mesh { name = "DC_Tower" }, v, n, t, c);
        }
        /// <summary>Banded smoke stack with a flared cap; origin on the ground, top at 2.39.</summary>
        private static Mesh CreateChimney()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>(); Color w = Color.white;
            AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(0f, 0.15f, 0f), Quaternion.identity, new Vector3(1.70f, 0.30f, 1.50f)), w);
            AppendMesh(v, n, t, c, CreateCylinder(8, 0.58f, 0.72f, 1.80f), Matrix4x4.TRS(new Vector3(0f, 0.25f, 0f), Quaternion.identity, Vector3.one), w);
            AppendMesh(v, n, t, c, CreateCylinder(8, 0.68f, 0.74f, 0.14f), Matrix4x4.TRS(new Vector3(0f, 0.58f, 0f), Quaternion.identity, Vector3.one), w);
            AppendMesh(v, n, t, c, CreateCylinder(8, 0.61f, 0.68f, 0.12f), Matrix4x4.TRS(new Vector3(0f, 1.40f, 0f), Quaternion.identity, Vector3.one), w);
            AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(0f, 2.10f, 0f), Quaternion.identity, new Vector3(1.46f, 0.20f, 1.28f)), w);
            AppendMesh(v, n, t, c, CreateCylinder(8, 0.42f, 0.54f, 0.22f), Matrix4x4.TRS(new Vector3(0f, 2.17f, 0f), Quaternion.identity, Vector3.one), w);
            return Finish(new Mesh { name = "DC_Chimney" }, v, n, t, c);
        }
        /// <summary>Low-poly teepee with a flared skirt and three crossed poles; origin on the ground, top ~1.97.</summary>
        private static Mesh CreateTent()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>(); Color w = Color.white;
            AppendMesh(v, n, t, c, CreateCylinder(8, 0.92f, 1.0f, 0.14f), Matrix4x4.TRS(Vector3.zero, Quaternion.identity, Vector3.one), w);
            AppendMesh(v, n, t, c, CreateCylinder(8, 0.07f, 0.92f, 1.48f), Matrix4x4.TRS(new Vector3(0f, 0.10f, 0f), Quaternion.identity, Vector3.one), w);
            AppendMesh(v, n, t, c, CreateCylinder(6, 0.032f, 0.05f, 1.95f), Matrix4x4.TRS(new Vector3(0.16f, 0.02f, 0.04f), Quaternion.Euler(0f, 15f, 9f), Vector3.one), w);
            AppendMesh(v, n, t, c, CreateCylinder(6, 0.032f, 0.05f, 1.95f), Matrix4x4.TRS(new Vector3(-0.16f, 0.02f, -0.04f), Quaternion.Euler(0f, 15f, -9f), Vector3.one), w);
            AppendMesh(v, n, t, c, CreateCylinder(6, 0.032f, 0.05f, 1.95f), Matrix4x4.TRS(new Vector3(0.02f, 0.02f, 0.14f), Quaternion.Euler(-9f, 0f, 0f), Vector3.one), w);
            return Finish(new Mesh { name = "DC_Tent" }, v, n, t, c);
        }
        /// <summary>Beehive kiln/oven with a stepped shoulder and short flue; origin on the ground, top at 2.02.</summary>
        private static Mesh CreateKiln()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>(); Color w = Color.white;
            AppendMesh(v, n, t, c, CreateCylinder(10, 0.82f, 1.0f, 0.62f), Matrix4x4.TRS(Vector3.zero, Quaternion.identity, Vector3.one), w);
            AppendMesh(v, n, t, c, CreateCylinder(10, 0.58f, 0.82f, 0.46f), Matrix4x4.TRS(new Vector3(0f, 0.60f, 0f), Quaternion.identity, Vector3.one), w);
            AppendMesh(v, n, t, c, CreateCylinder(8, 0.36f, 0.58f, 0.34f), Matrix4x4.TRS(new Vector3(0f, 1.04f, 0f), Quaternion.identity, Vector3.one), w);
            AppendMesh(v, n, t, c, CreateCylinder(8, 0.25f, 0.36f, 0.56f), Matrix4x4.TRS(new Vector3(0f, 1.36f, 0f), Quaternion.identity, Vector3.one), w);
            AppendMesh(v, n, t, c, CreateCylinder(8, 0.32f, 0.28f, 0.12f), Matrix4x4.TRS(new Vector3(0f, 1.90f, 0f), Quaternion.identity, Vector3.one), w);
            return Finish(new Mesh { name = "DC_Kiln" }, v, n, t, c);
        }
        /// <summary>Timber mine portal: two posts, lintel, braces and a little pitched cap. Front faces +Z; top at 1.38.</summary>
        private static Mesh CreateMineEntrance()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>(); Color w = Color.white;
            AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(-0.40f, 0.45f, 0f), Quaternion.identity, new Vector3(0.16f, 0.90f, 0.16f)), w);
            AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(0.40f, 0.45f, 0f), Quaternion.identity, new Vector3(0.16f, 0.90f, 0.16f)), w);
            AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(0f, 0.94f, 0f), Quaternion.identity, new Vector3(1.14f, 0.18f, 0.22f)), w);
            AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(0.31f, 0.84f, 0f), Quaternion.Euler(0f, 0f, -42f), new Vector3(0.10f, 0.48f, 0.10f)), w);
            AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(-0.31f, 0.84f, 0f), Quaternion.Euler(0f, 0f, 42f), new Vector3(0.10f, 0.48f, 0.10f)), w);
            AppendMesh(v, n, t, c, CreateRoofPitched(), Matrix4x4.TRS(new Vector3(0f, 1.02f, 0f), Quaternion.identity, new Vector3(1.30f, 0.36f, 0.50f)), w);
            return Finish(new Mesh { name = "DC_MineEntrance" }, v, n, t, c);
        }
        /// <summary>Blacksmith anvil with a tapered horn; origin on the ground, top at 0.65.</summary>
        private static Mesh CreateAnvil()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>(); Color w = Color.white;
            AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(0f, 0.09f, 0f), Quaternion.identity, new Vector3(0.82f, 0.18f, 0.52f)), w);
            AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(0f, 0.30f, 0f), Quaternion.identity, new Vector3(0.38f, 0.26f, 0.32f)), w);
            AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(0f, 0.55f, 0f), Quaternion.identity, new Vector3(1.00f, 0.20f, 0.46f)), w);
            AppendMesh(v, n, t, c, CreateCylinder(6, 0.04f, 0.16f, 0.48f), Matrix4x4.TRS(new Vector3(0.48f, 0.55f, 0f), Quaternion.Euler(0f, 0f, -90f), Vector3.one), w);
            AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(-0.42f, 0.58f, 0f), Quaternion.identity, new Vector3(0.20f, 0.20f, 0.36f)), w);
            return Finish(new Mesh { name = "DC_Anvil" }, v, n, t, c);
        }
        /// <summary>Toothed cog lying flat in XZ (disc axis Y); diameter ~1.42, thickness 0.26. Rotate X 90 to face the camera.</summary>
        private static Mesh CreateGear()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>(); Color w = Color.white;
            AppendMesh(v, n, t, c, CreateCylinder(12, 0.58f, 0.58f, 0.20f), Matrix4x4.TRS(Vector3.zero, Quaternion.identity, Vector3.one), w);
            AppendMesh(v, n, t, c, CreateCylinder(8, 0.20f, 0.24f, 0.06f), Matrix4x4.TRS(new Vector3(0f, 0.20f, 0f), Quaternion.identity, Vector3.one), w);
            for (int k = 0; k < 8; k++)
            {
                float a = k * 45f; float rad = a * Mathf.Deg2Rad;
                AppendMesh(v, n, t, c, Cube, Matrix4x4.TRS(new Vector3(Mathf.Cos(rad) * 0.63f, 0.10f, Mathf.Sin(rad) * 0.63f), Quaternion.Euler(0f, -a, 0f), new Vector3(0.17f, 0.20f, 0.21f)), w);
            }
            return Finish(new Mesh { name = "DC_Gear" }, v, n, t, c);
        }
        private static Mesh CreateTreePine()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>();
            AppendMesh(v, n, t, c, Cylinder, Matrix4x4.TRS(new Vector3(0f, 0.38f, 0f), Quaternion.identity, new Vector3(0.16f, 0.42f, 0.16f)), new Color(0.38f, 0.24f, 0.12f));
            AppendMesh(v, n, t, c, Cone, Matrix4x4.TRS(new Vector3(0f, 0.30f, 0f), Quaternion.identity, new Vector3(0.78f, 0.82f, 0.78f)), new Color(0.12f, 0.40f, 0.19f));
            AppendMesh(v, n, t, c, Cone, Matrix4x4.TRS(new Vector3(0f, 0.82f, 0f), Quaternion.identity, new Vector3(0.60f, 0.76f, 0.60f)), new Color(0.16f, 0.50f, 0.23f));
            AppendMesh(v, n, t, c, Cone, Matrix4x4.TRS(new Vector3(0f, 1.30f, 0f), Quaternion.identity, new Vector3(0.42f, 0.66f, 0.42f)), new Color(0.25f, 0.62f, 0.30f));
            return Finish(new Mesh { name = "DC_TreePine" }, v, n, t, c);
        }
        private static Mesh CreateTreeRound()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>();
            AppendMesh(v, n, t, c, Cylinder, Matrix4x4.TRS(new Vector3(0f, 0.44f, 0f), Quaternion.identity, new Vector3(0.17f, 0.48f, 0.17f)), new Color(0.40f, 0.26f, 0.13f));
            AppendMesh(v, n, t, c, Sphere, Matrix4x4.TRS(new Vector3(0f, 1.10f, 0f), Quaternion.identity, new Vector3(1.18f, 0.95f, 1.18f)), new Color(0.20f, 0.53f, 0.22f));
            AppendMesh(v, n, t, c, Sphere, Matrix4x4.TRS(new Vector3(0.36f, 1.42f, 0.10f), Quaternion.identity, new Vector3(0.78f, 0.72f, 0.78f)), new Color(0.27f, 0.64f, 0.27f));
            AppendMesh(v, n, t, c, Sphere, Matrix4x4.TRS(new Vector3(-0.34f, 1.38f, -0.12f), Quaternion.identity, new Vector3(0.72f, 0.68f, 0.72f)), new Color(0.15f, 0.44f, 0.20f));
            return Finish(new Mesh { name = "DC_TreeRound" }, v, n, t, c);
        }
        private static Mesh CreateMountainSpire()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>();
            AppendMesh(v, n, t, c, Cone, Matrix4x4.TRS(new Vector3(0f, 0.05f, 0f), Quaternion.Euler(4f, 18f, 0f), new Vector3(1.15f, 2.25f, 1.05f)), new Color(0.43f, 0.44f, 0.49f));
            AppendMesh(v, n, t, c, Cone, Matrix4x4.TRS(new Vector3(0.42f, 0f, 0.18f), Quaternion.Euler(0f, 72f, -8f), new Vector3(0.76f, 1.48f, 0.72f)), new Color(0.34f, 0.36f, 0.43f));
            AppendMesh(v, n, t, c, Cone, Matrix4x4.TRS(new Vector3(-0.38f, 0f, -0.16f), Quaternion.Euler(5f, 141f, 9f), new Vector3(0.68f, 1.24f, 0.64f)), new Color(0.38f, 0.39f, 0.46f));
            AppendMesh(v, n, t, c, Cone, Matrix4x4.TRS(new Vector3(0.05f, 1.55f, 0f), Quaternion.identity, new Vector3(0.32f, 0.58f, 0.32f)), new Color(0.86f, 0.89f, 0.93f));
            return Finish(new Mesh { name = "DC_MountainSpire" }, v, n, t, c);
        }
        private static Mesh CreateOreVein()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>();
            for (int i = 0; i < 6; i++) { float a = i * 2.399f, r = i == 0 ? 0f : 0.25f + 0.09f * (i % 2); float h = 0.46f + 0.22f * (i % 3); AppendMesh(v, n, t, c, Cone, Matrix4x4.TRS(new Vector3(Mathf.Cos(a) * r, 0f, Mathf.Sin(a) * r), Quaternion.Euler(Mathf.Sin(a) * 16f, i * 43f, Mathf.Cos(a) * 16f), new Vector3(0.23f, h, 0.23f)), Color.white); }
            return Finish(new Mesh { name = "DC_OreVein" }, v, n, t, c);
        }
        private static Mesh CreateHat()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>();
            // Wide-brimmed colonist hat: upturned brim, tapered crown, soft top and a small side feather.
            AppendMesh(v, n, t, c, CreateCylinder(12, 0.90f, 1.0f, 0.09f), Matrix4x4.TRS(Vector3.zero, Quaternion.identity, Vector3.one), Color.white);
            AppendMesh(v, n, t, c, CreateCylinder(10, 0.52f, 0.62f, 0.56f), Matrix4x4.TRS(new Vector3(0f, 0.06f, 0f), Quaternion.identity, Vector3.one), Color.white);
            AppendMesh(v, n, t, c, CreateCylinder(10, 0.34f, 0.52f, 0.10f), Matrix4x4.TRS(new Vector3(0f, 0.60f, 0f), Quaternion.identity, Vector3.one), Color.white);
            AppendMesh(v, n, t, c, Cone, Matrix4x4.TRS(new Vector3(0.48f, 0.26f, -0.05f), Quaternion.Euler(0f, 0f, -32f), new Vector3(0.22f, 0.66f, 0.07f)), Color.white);
            return Finish(new Mesh { name = "DC_Hat" }, v, n, t, c);
        }
        private static Mesh CreateHatBand()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>();
            AppendMesh(v, n, t, c, CreateCylinder(10, 0.64f, 0.645f, 0.10f), Matrix4x4.TRS(new Vector3(0f, 0.11f, 0f), Quaternion.identity, Vector3.one), Color.white);
            return Finish(new Mesh { name = "DC_HatBand" }, v, n, t, c);
        }
        private static Mesh CreateCloak()
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>();
            // Flared long coat, short shoulder mantle and a standing collar (merged into one cloak mesh).
            AppendMesh(v, n, t, c, CreateCylinder(10, 0.74f, 1.0f, 0.82f), Matrix4x4.TRS(Vector3.zero, Quaternion.identity, Vector3.one), Color.white);
            AppendMesh(v, n, t, c, CreateCylinder(10, 0.52f, 1.06f, 0.20f), Matrix4x4.TRS(new Vector3(0f, 0.66f, 0f), Quaternion.identity, Vector3.one), Color.white);
            AppendMesh(v, n, t, c, CreateCylinder(8, 0.42f, 0.52f, 0.12f), Matrix4x4.TRS(new Vector3(0f, 0.84f, 0f), Quaternion.identity, Vector3.one), Color.white);
            return Finish(new Mesh { name = "DC_Cloak" }, v, n, t, c);
        }

        private static Mesh Finish(Mesh m, List<Vector3> v, List<Vector3> n, List<int> t, List<Color> c)
        {
            m.SetVertices(v); m.SetNormals(n); m.SetTriangles(t, 0); if (c != null && c.Count == v.Count) m.SetColors(c); m.RecalculateBounds(); return m;
        }

        private static Mesh CreateCube()
        {
            var v = new List<Vector3>(24); var n = new List<Vector3>(24); var t = new List<int>(36); var c = new List<Color>(24);
            Vector3[] dirs = { Vector3.right, Vector3.left, Vector3.up, Vector3.down, Vector3.forward, Vector3.back };
            foreach (Vector3 d in dirs)
            {
                Vector3 a = Mathf.Abs(d.x) > 0.5f ? Vector3.forward : Vector3.right; Vector3 b = Mathf.Abs(d.y) > 0.5f ? Vector3.forward : Vector3.up; if (Mathf.Abs(d.y) > 0.5f) a = Vector3.right;
                Vector3 center = d * 0.5f; int start = v.Count;
                v.Add(center - a * 0.5f - b * 0.5f); v.Add(center - a * 0.5f + b * 0.5f); v.Add(center + a * 0.5f + b * 0.5f); v.Add(center + a * 0.5f - b * 0.5f);
                for (int i = 0; i < 4; i++) { n.Add(d); c.Add(Color.white); }
                t.Add(start); t.Add(start + 2); t.Add(start + 1); t.Add(start); t.Add(start + 3); t.Add(start + 2);
            }
            return Finish(new Mesh { name = "DC_Cube" }, v, n, t, c);
        }

        private static Mesh CreateCylinder(int segments, float topRadius, float bottomRadius, float height)
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>();
            for (int i = 0; i <= segments; i++)
            {
                float a = Mathf.PI * 2f * i / segments; float cs = Mathf.Cos(a), sn = Mathf.Sin(a);
                v.Add(new Vector3(cs * bottomRadius, 0f, sn * bottomRadius)); v.Add(new Vector3(cs * topRadius, height, sn * topRadius));
                Vector3 nrm = new Vector3(cs, (bottomRadius - topRadius) / Mathf.Max(height, 0.001f), sn).normalized; n.Add(nrm); n.Add(nrm); c.Add(Color.white); c.Add(Color.white);
            }
            for (int i = 0; i < segments; i++) { int a = i * 2, b = a + 1, d = a + 2, e = a + 3; t.Add(a); t.Add(d); t.Add(b); t.Add(b); t.Add(d); t.Add(e); }
            for (int cap = 0; cap < 2; cap++)
            {
                float radius = cap == 0 ? topRadius : bottomRadius; float y = cap == 0 ? height : 0f; Vector3 nrm = cap == 0 ? Vector3.up : Vector3.down; int center = v.Count;
                v.Add(new Vector3(0f, y, 0f)); n.Add(nrm); c.Add(Color.white);
                for (int i = 0; i <= segments; i++) { float a = Mathf.PI * 2f * i / segments; v.Add(new Vector3(Mathf.Cos(a) * radius, y, Mathf.Sin(a) * radius)); n.Add(nrm); c.Add(Color.white); }
                for (int i = 0; i < segments; i++) { if (cap == 0) { t.Add(center); t.Add(center + 1 + i); t.Add(center + 2 + i); } else { t.Add(center); t.Add(center + 2 + i); t.Add(center + 1 + i); } }
            }
            return Finish(new Mesh { name = "DC_Cylinder" }, v, n, t, c);
        }

        private static Mesh CreateSphere(int segments, int rings)
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>();
            for (int y = 0; y <= rings; y++)
            {
                float phi = Mathf.PI * y / rings; for (int x = 0; x <= segments; x++)
                {
                    float theta = Mathf.PI * 2f * x / segments; Vector3 p = new Vector3(Mathf.Sin(phi) * Mathf.Cos(theta) * 0.5f, Mathf.Cos(phi) * 0.5f, Mathf.Sin(phi) * Mathf.Sin(theta) * 0.5f);
                    v.Add(p); n.Add(p.normalized); c.Add(Color.white);
                }
            }
            int stride = segments + 1;
            for (int y = 0; y < rings; y++) for (int x = 0; x < segments; x++) { int a = y * stride + x, b = a + stride; t.Add(a); t.Add(a + 1); t.Add(b); t.Add(a + 1); t.Add(b + 1); t.Add(b); }
            return Finish(new Mesh { name = "DC_Sphere" }, v, n, t, c);
        }

        private static Mesh CreateDisc(int segments, float radius)
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>();
            v.Add(Vector3.zero); n.Add(Vector3.up); c.Add(Color.white);
            for (int i = 0; i < segments; i++) { float a = Mathf.PI * 2f * i / segments; v.Add(new Vector3(Mathf.Cos(a) * radius, 0f, Mathf.Sin(a) * radius)); n.Add(Vector3.up); c.Add(Color.white); t.Add(0); t.Add(i + 1); t.Add((i + 1) % segments + 1); }
            return Finish(new Mesh { name = "DC_Disc" }, v, n, t, c);
        }

        private static Mesh CreateQuad()
        {
            var v = new List<Vector3> { new Vector3(-0.5f, 0f, -0.5f), new Vector3(0.5f, 0f, -0.5f), new Vector3(0.5f, 0f, 0.5f), new Vector3(-0.5f, 0f, 0.5f) };
            var n = new List<Vector3> { Vector3.up, Vector3.up, Vector3.up, Vector3.up }; var t = new List<int> { 0, 2, 1, 0, 3, 2 }; var c = new List<Color> { Color.white, Color.white, Color.white, Color.white };
            return Finish(new Mesh { name = "DC_Quad" }, v, n, t, c);
        }

        private static Mesh CreateHexRing(float inner, float outer)
        {
            var v = new List<Vector3>(); var n = new List<Vector3>(); var t = new List<int>(); var c = new List<Color>();
            for (int i = 0; i < 6; i++) { float a = HexMetrics.CornerAngles[i] * Mathf.Deg2Rad, b = HexMetrics.CornerAngles[(i + 1) % 6] * Mathf.Deg2Rad; Vector3 i0 = new Vector3(Mathf.Cos(a), 0, Mathf.Sin(a)) * inner, i1 = new Vector3(Mathf.Cos(b), 0, Mathf.Sin(b)) * inner; Vector3 o0 = new Vector3(Mathf.Cos(a), 0, Mathf.Sin(a)) * outer, o1 = new Vector3(Mathf.Cos(b), 0, Mathf.Sin(b)) * outer; int s = v.Count; v.Add(i0); v.Add(o0); v.Add(o1); v.Add(i1); for (int k = 0; k < 4; k++) { n.Add(Vector3.up); c.Add(Color.white); } t.Add(s); t.Add(s + 1); t.Add(s + 2); t.Add(s); t.Add(s + 2); t.Add(s + 3); }
            return Finish(new Mesh { name = "DC_HexRing" }, v, n, t, c);
        }
        private static Mesh CreateHexTile()
        {
            var v = new List<Vector3>(7); var n = new List<Vector3>(7); var t = new List<int>(18); var c = new List<Color>(7);
            v.Add(Vector3.zero); n.Add(Vector3.up); c.Add(Color.white);
            for (int i = 0; i < 6; i++) { float a = HexMetrics.CornerAngles[i] * Mathf.Deg2Rad; v.Add(new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a)) * 1.0f); n.Add(Vector3.up); c.Add(Color.white); }
            for (int i = 0; i < 6; i++) { t.Add(0); t.Add(1 + i); t.Add(1 + (i + 1) % 6); }
            return Finish(new Mesh { name = "DC_HexTile" }, v, n, t, c);
        }

        /// <summary>Appends one flat/raised hex tile to a combined mesh (used by the Frostpunk-style diorama sectors).</summary>
        public static void AppendHexPrism(List<Vector3> vertices, List<Vector3> normals, List<Color> colors, List<int> triangles, Vector3 center, float baseY, float topY, float radius, Color topColor, Color sideColor)
        {
            int start = vertices.Count; Vector3 top = new Vector3(center.x, topY, center.z); vertices.Add(top); normals.Add(Vector3.up); colors.Add(topColor);
            for (int i = 0; i < 6; i++) { Vector3 p = HexMetrics.Corner(0, 0, i, radius); vertices.Add(new Vector3(center.x + p.x, topY, center.z + p.z)); normals.Add(Vector3.up); colors.Add(topColor); }
            for (int i = 0; i < 6; i++) { triangles.Add(start); triangles.Add(start + 1 + ((i + 1) % 6)); triangles.Add(start + 1 + i); }
            for (int i = 0; i < 6; i++)
            {
                Vector3 a = HexMetrics.Corner(0, 0, i, radius), b = HexMetrics.Corner(0, 0, (i + 1) % 6, radius); Vector3 na = new Vector3(a.x, 0f, a.z).normalized; int s = vertices.Count;
                vertices.Add(new Vector3(center.x + a.x, baseY, center.z + a.z)); vertices.Add(new Vector3(center.x + a.x, topY, center.z + a.z)); vertices.Add(new Vector3(center.x + b.x, topY, center.z + b.z)); vertices.Add(new Vector3(center.x + b.x, baseY, center.z + b.z));
                for (int k = 0; k < 4; k++) { normals.Add(na); colors.Add(sideColor); }
                triangles.Add(s); triangles.Add(s + 1); triangles.Add(s + 2); triangles.Add(s); triangles.Add(s + 2); triangles.Add(s + 3);
            }
        }
    }
}
