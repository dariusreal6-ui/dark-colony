using System.Collections.Generic;
using UnityEngine;

namespace DarkColony.World
{
    /// <summary>
    /// Unified world-space progress/health bars. Every bar is described by a normalized 1%..100%
    /// fraction, so different numeric ranges (HP, construction work, recipe progress) share the same
    /// geometry and colour language. All bars are rebuilt into one dynamic mesh and submitted with a
    /// single DrawMesh call per frame; no per-unit materials, GameObjects or instancing batches.
    /// </summary>
    internal sealed class WorldBarBatch
    {
        private struct Bar
        {
            public Vector3 center;
            public float width;
            public float height;
            public float percent;
            public Color fill;
        }

        private readonly List<Bar> _bars = new List<Bar>(128);
        private readonly List<Vector3> _verts = new List<Vector3>(1024);
        private readonly List<Color> _cols = new List<Color>(1024);
        private readonly List<int> _tris = new List<int>(1536);
        private Mesh _mesh;
        private Material _material;
        private Transform _root;

        public void Init(Transform root, Material material)
        {
            _root = root; _material = material;
            if (root == null || material == null) return;
            _mesh = new Mesh { name = "DC_WorldBars", hideFlags = HideFlags.HideAndDontSave };
            _mesh.MarkDynamic();
        }

        public void Clear() { _bars.Clear(); }
        public int Count => _bars.Count;

        /// <summary>Normalized display fraction: any positive value lives in 1%..100%; 100% fills the bar exactly.</summary>
        public static float Percent(float value, float max)
        {
            if (float.IsNaN(value) || float.IsNaN(max) || max <= 0f) return 0.01f;
            return Mathf.Clamp(value / max, 0.01f, 1f);
        }

        public void Add(Vector3 center, float width, float height, float percent, Color fill)
        {
            if (float.IsNaN(center.x) || float.IsNaN(center.y) || float.IsNaN(center.z)) return;
            _bars.Add(new Bar { center = center, width = Mathf.Max(0.05f, width), height = Mathf.Max(0.02f, height), percent = Mathf.Clamp(percent, 0.01f, 1f), fill = fill });
        }

        private void Quad(Vector3 center, Vector3 right, Vector3 up, float width, float height, Color color)
        {
            int s = _verts.Count;
            Vector3 rx = right * (width * 0.5f), uy = up * (height * 0.5f);
            _verts.Add(center - rx - uy); _verts.Add(center - rx + uy); _verts.Add(center + rx + uy); _verts.Add(center + rx - uy);
            _cols.Add(color); _cols.Add(color); _cols.Add(color); _cols.Add(color);
            _tris.Add(s); _tris.Add(s + 1); _tris.Add(s + 2); _tris.Add(s); _tris.Add(s + 2); _tris.Add(s + 3);
        }

        public void Render(Camera camera)
        {
            if (_mesh == null || _material == null || _root == null || camera == null || _bars.Count == 0) return;
            Vector3 camLocal = _root.InverseTransformPoint(camera.transform.position);
            _verts.Clear(); _cols.Clear(); _tris.Clear();
            Color back = new Color(0.025f, 0.030f, 0.040f, 0.92f);
            for (int i = 0; i < _bars.Count; i++)
            {
                Bar b = _bars[i];
                Vector3 toCam = camLocal - b.center; if (toCam.sqrMagnitude < 1e-8f) toCam = Vector3.back; toCam.Normalize();
                Vector3 right = Vector3.Cross(toCam, Vector3.up); if (right.sqrMagnitude < 1e-6f) right = Vector3.right; right.Normalize();
                Vector3 up = Vector3.Cross(right, toCam).normalized;
                Quad(b.center, right, up, b.width, b.height, back);
                float innerW = Mathf.Max(0.04f, b.width - 0.10f), fillW = Mathf.Max(innerW * 0.01f, innerW * b.percent);
                Vector3 fillCenter = b.center + right * (-innerW * 0.5f + fillW * 0.5f);
                Quad(fillCenter, right, up, fillW, b.height * 0.58f, b.fill);
            }
            _mesh.Clear();
            _mesh.SetVertices(_verts); _mesh.SetColors(_cols); _mesh.SetTriangles(_tris, 0, false);
            _mesh.RecalculateBounds();
            // No camera argument: the bar mesh is submitted to every active scene camera; the portrait camera
            // uses a separate culling mask (layer 31), and map-view skips bar collection entirely.
            Graphics.DrawMesh(_mesh, _root.localToWorldMatrix, _material, _root.gameObject.layer);
        }
    }
}
