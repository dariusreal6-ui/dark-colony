using System;
using System.Collections.Generic;
using UnityEngine;

namespace DarkColony.World
{
    /// <summary>
    /// One common outline around a multi-unit selection: a soft circular marker is placed around every
    /// selected unit, the convex hull of those markers is outlined with a thin terrain-following band.
    /// Replaces the per-unit rings when more than one unit is selected, so the group reads as one object.
    /// </summary>
    internal sealed class GroupSelectionOutline
    {
        private readonly List<Vector3> _centers = new List<Vector3>(32);
        private readonly List<Vector2> _pts = new List<Vector2>(512);
        private readonly List<Vector2> _hull = new List<Vector2>(128);
        private readonly List<Vector3> _verts = new List<Vector3>(512);
        private readonly List<Color> _cols = new List<Color>(512);
        private readonly List<int> _tris = new List<int>(768);
        private Mesh _mesh; private Material _material; private Transform _root;

        public void Init(Transform root, Material material)
        {
            _root = root; _material = material; if (root == null || material == null) return;
            _mesh = new Mesh { name = "DC_GroupSelectionOutline", hideFlags = HideFlags.HideAndDontSave }; _mesh.MarkDynamic();
        }
        public void Clear() { _centers.Clear(); }
        public void Add(Vector3 center) { _centers.Add(center); }

        private static float Cross(Vector2 o, Vector2 a, Vector2 b) { return (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x); }

        private void BuildHull()
        {
            _hull.Clear(); if (_pts.Count < 3) return;
            _pts.Sort((a, b) => a.x != b.x ? a.x.CompareTo(b.x) : a.y.CompareTo(b.y));
            // Monotone chain; points on the boundary of the expanded unit markers define the group outline.
            for (int i = 0; i < _pts.Count; i++) { Vector2 p = _pts[i]; while (_hull.Count >= 2 && Cross(_hull[_hull.Count - 2], _hull[_hull.Count - 1], p) <= 0f) _hull.RemoveAt(_hull.Count - 1); _hull.Add(p); }
            int lower = _hull.Count + 1;
            for (int i = _pts.Count - 2; i >= 0; i--) { Vector2 p = _pts[i]; while (_hull.Count >= lower && Cross(_hull[_hull.Count - 2], _hull[_hull.Count - 1], p) <= 0f) _hull.RemoveAt(_hull.Count - 1); _hull.Add(p); }
            if (_hull.Count > 1) _hull.RemoveAt(_hull.Count - 1);
        }

        public void Render(Func<float, float, float> groundHeight)
        {
            if (_mesh == null || _material == null || _root == null || groundHeight == null) return;
            if (_centers.Count < 2) { _mesh.Clear(); return; }
            const float markerRadius = 0.62f, halfWidth = 0.038f, lift = 0.105f;
            _pts.Clear();
            for (int i = 0; i < _centers.Count; i++)
            {
                Vector3 c = _centers[i];
                for (int k = 0; k < 10; k++) { float a = k * 36f * Mathf.Deg2Rad; _pts.Add(new Vector2(c.x + Mathf.Cos(a) * markerRadius, c.z + Mathf.Sin(a) * markerRadius)); }
            }
            BuildHull(); int n = _hull.Count; if (n < 3) { _mesh.Clear(); return; }
            _verts.Clear(); _cols.Clear(); _tris.Clear();
            Color white = new Color(1f, 1f, 1f, 1f);
            for (int i = 0; i < n; i++)
            {
                Vector2 a = _hull[i], b = _hull[(i + 1) % n]; float dx = b.x - a.x, dz = b.y - a.y, len = Mathf.Sqrt(dx * dx + dz * dz); if (len < 1e-5f) continue;
                float nx = dz / len, nz = -dx / len; int segs = Mathf.Clamp(Mathf.CeilToInt(len / 0.55f), 1, 32);
                for (int s = 0; s < segs; s++)
                {
                    float t0 = s / (float)segs, t1 = (s + 1) / (float)segs;
                    float ax = a.x + dx * t0, az = a.y + dz * t0, bx = a.x + dx * t1, bz = a.y + dz * t1;
                    float ay = groundHeight(ax, az) + lift, by = groundHeight(bx, bz) + lift;
                    int vi = _verts.Count;
                    _verts.Add(new Vector3(ax + nx * halfWidth, ay, az + nz * halfWidth));
                    _verts.Add(new Vector3(bx + nx * halfWidth, by, bz + nz * halfWidth));
                    _verts.Add(new Vector3(bx - nx * halfWidth, by, bz - nz * halfWidth));
                    _verts.Add(new Vector3(ax - nx * halfWidth, ay, az - nz * halfWidth));
                    _cols.Add(white); _cols.Add(white); _cols.Add(white); _cols.Add(white);
                    _tris.Add(vi); _tris.Add(vi + 1); _tris.Add(vi + 2); _tris.Add(vi); _tris.Add(vi + 2); _tris.Add(vi + 3);
                }
            }
            _mesh.Clear(); _mesh.SetVertices(_verts); _mesh.SetColors(_cols); _mesh.SetTriangles(_tris, 0, false); _mesh.RecalculateBounds();
            Graphics.DrawMesh(_mesh, _root.localToWorldMatrix, _material, _root.gameObject.layer);
        }
    }
}
