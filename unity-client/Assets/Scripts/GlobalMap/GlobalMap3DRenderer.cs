using System.Collections.Generic;
using DarkColony.Bridge;
using DarkColony.World;
using UnityEngine;
using UnityEngine.Rendering;

namespace DarkColony.GlobalMap
{
    /// <summary>Frostpunk-2-inspired tactical diorama: extruded hex islands, engraved region seams, beacons and glowing expedition lines.</summary>
    public sealed class GlobalMap3DRenderer : MonoBehaviour
    {
        public float sectorMacroRadius = 5.8f;
        public float routeHeight = 2.9f;
        private const int Span = 17;
        private GameBootstrap _ctx;
        private Transform _globalRoot, _sectorRoot, _fogRoot, _markerRoot, _routeRoot;
        private Material _landMat, _seaMat, _buildingMat, _beaconBaseMat, _beaconLightMat, _unitMat, _routeMat, _fogLowMat, _fogHighMat;
        private LineRenderer _selectionLine;
        private int _selectedSectorId = -1, _builtSectorCount = -1, _builtW = -1, _builtH = -1;
        private Vector3 _mapCenter;
        private float _sectorRadius = 5.8f;
        private readonly Dictionary<uint, GlobalSectorRefs> _sectorRefs = new Dictionary<uint, GlobalSectorRefs>();
        private readonly List<FogRefs> _fogRefs = new List<FogRefs>();
        private readonly List<LineRenderer> _routeLines = new List<LineRenderer>();
        private readonly List<LineRenderer> _provinceLines = new List<LineRenderer>(), _roadLines = new List<LineRenderer>();
        private readonly List<TextMesh> _captureLabels = new List<TextMesh>();
        private readonly List<Matrix4x4> _buildingMats = new List<Matrix4x4>(128), _beaconBaseMats = new List<Matrix4x4>(32), _beaconLightMats = new List<Matrix4x4>(32), _unitMats = new List<Matrix4x4>(64);
        private readonly List<uint> _routeLineOwners = new List<uint>();
        private Matrix4x4[] _instanceBuffer = new Matrix4x4[2048];
        private sealed class GlobalSectorRefs { public GameObject go; public MeshFilter filter; public MeshRenderer renderer; public MeshCollider collider; public Mesh mesh; }
        private sealed class FogRefs { public GameObject low, high; public MeshRenderer lowRenderer, highRenderer; }

        public static readonly string[] BiomeKeys = { "cliffs", "copper_badlands", "dunes", "highlands", "plains", "sandy_coast", "temperate_forest", "volcanic_peaks", "wetlands" };
        private static readonly Color[] BiomeColors =
        {
            new Color(0.40f, 0.40f, 0.45f), new Color(0.60f, 0.37f, 0.25f), new Color(0.75f, 0.64f, 0.41f), new Color(0.49f, 0.45f, 0.37f), new Color(0.49f, 0.56f, 0.30f),
            new Color(0.73f, 0.61f, 0.38f), new Color(0.25f, 0.42f, 0.21f), new Color(0.35f, 0.23f, 0.21f), new Color(0.31f, 0.42f, 0.34f)
        };
        public Vector3 MapCenter => (_mapCenter + Vector3.up * 0.9f) * HexMetrics.OuterRadius;
        public int SelectedSectorId { get => _selectedSectorId; set { _selectedSectorId = value; } }

        public static string BiomeName(int code) { return code >= 0 && code < BiomeKeys.Length ? BiomeKeys[code] : "unknown"; }
        public static Color BiomeColor(int code) { return code >= 0 && code < BiomeColors.Length ? BiomeColors[code] : Color.gray; }

        public void Bind(GameBootstrap context)
        {
            _ctx = context;
            if (_globalRoot != null) return;
            var root = new GameObject("GlobalMapVisuals"); root.transform.SetParent(transform, false); _globalRoot = root.transform; _globalRoot.localScale = Vector3.one * HexMetrics.OuterRadius;
            _sectorRoot = new GameObject("Sectors").transform; _sectorRoot.SetParent(_globalRoot, false);
            _fogRoot = new GameObject("UnexploredFog").transform; _fogRoot.SetParent(_globalRoot, false);
            _markerRoot = new GameObject("BeaconsAndMarkers").transform; _markerRoot.SetParent(_globalRoot, false);
            _routeRoot = new GameObject("ExpeditionRoutes").transform; _routeRoot.SetParent(_globalRoot, false);
            CreateMaterials(); CreateSea(); CreateSelectionLine();
            if (_ctx.Global != null) { UpdateSectorSpacing(_ctx.Global); ComputeMapCenter(_ctx.Global); }
        }
        private Material MakeLit(string name, Color color, float smoothness = 0.25f, float metallic = 0f, float emission = 0f, Color? emissionColor = null, float vertexColor = 0f)
        {
            Shader sh = Shader.Find("DarkColony/ColonyLit"); if (sh == null) sh = Shader.Find("Universal Render Pipeline/Lit"); var m = new Material(sh) { name = name, enableInstancing = true };
            if (m.HasProperty("_BaseColor")) m.SetColor("_BaseColor", color); else m.color = color; if (m.HasProperty("_Smoothness")) m.SetFloat("_Smoothness", smoothness); if (m.HasProperty("_Metallic")) m.SetFloat("_Metallic", metallic); if (m.HasProperty("_EmissionColor")) m.SetColor("_EmissionColor", emissionColor ?? color); if (m.HasProperty("_EmissionStrength")) m.SetFloat("_EmissionStrength", emission); if (m.HasProperty("_UseVertexColor")) m.SetFloat("_UseVertexColor", vertexColor); return m;
        }
        private void CreateMaterials()
        {
            _landMat = MakeLit("GlobalTerrain", Color.white, 0.18f, 0.05f, 0f, null, 1f); _seaMat = MakeLit("GlobalOcean", new Color(0.07f, 0.36f, 0.58f), 0.65f, 0.15f, 0.35f, new Color(0.05f, 0.32f, 0.52f));
            _buildingMat = MakeLit("GlobalBuildingMarker", new Color(0.90f, 0.64f, 0.29f), 0.4f, 0.15f, 0.75f, new Color(1.0f, 0.58f, 0.22f)); _beaconBaseMat = MakeLit("ColonyBeaconBase", new Color(0.1f, 0.6f, 0.8f), 0.5f, 0.15f, 1.2f, new Color(0.2f, 0.8f, 1.0f)); _beaconLightMat = MakeLit("ColonyBeaconLight", new Color(1.0f, 0.82f, 0.38f), 0.6f, 0f, 2.2f, new Color(1.0f, 0.75f, 0.26f)); _unitMat = MakeLit("ExpeditionMarker", new Color(0.4f, 0.86f, 0.98f), 0.4f, 0f, 1.3f, new Color(0.25f, 0.8f, 1.0f));
            Shader add = Shader.Find("DarkColony/AdditiveLine"); _routeMat = add != null ? new Material(add) { name = "ExpeditionGlow" } : MakeLit("ExpeditionFallback", new Color(0.95f, 0.7f, 0.25f), 0.3f, 0f, 1.5f, new Color(1.0f, 0.65f, 0.2f)); if (_routeMat.HasProperty("_Color")) _routeMat.SetColor("_Color", new Color(0.38f, 0.9f, 1.0f, 1f)); if (_routeMat.HasProperty("_EmissionStrength")) _routeMat.SetFloat("_EmissionStrength", 1.8f);
            Shader fog = Shader.Find("DarkColony/CloudFog"); if (fog != null) { _fogLowMat = new Material(fog) { name = "GlobalFogLow" }; _fogHighMat = new Material(fog) { name = "GlobalFogHigh" }; ConfigureFog(_fogLowMat, 0.82f, 0.78f, 0f); ConfigureFog(_fogHighMat, 0.56f, 0.58f, 0.61f); }
        }
        private static void ConfigureFog(Material m, float opacity, float density, float offset)
        {
            m.SetColor("_Color", new Color(0.06f, 0.095f, 0.16f)); m.SetColor("_ScatterColor", new Color(0.34f, 0.43f, 0.60f)); m.SetFloat("_Opacity", opacity); m.SetFloat("_NoiseScale", 0.34f); m.SetFloat("_NoiseSpeed", 0.045f); m.SetFloat("_LayerOffset", offset); m.SetFloat("_UseMask", 0f);
        }
        private void CreateSea()
        {
            var sea = new GameObject("DioramaSea"); sea.transform.SetParent(_globalRoot, false); MeshFilter mf = sea.AddComponent<MeshFilter>(); mf.sharedMesh = MeshFactory.Disc; MeshRenderer mr = sea.AddComponent<MeshRenderer>(); mr.sharedMaterial = _seaMat; mr.shadowCastingMode = ShadowCastingMode.Off; mr.receiveShadows = true;
        }
        private void CreateSelectionLine()
        {
            var go = new GameObject("SelectedSectorRing"); go.transform.SetParent(_globalRoot, false); _selectionLine = go.AddComponent<LineRenderer>(); _selectionLine.useWorldSpace = false; _selectionLine.loop = true; _selectionLine.positionCount = 6; _selectionLine.widthMultiplier = 0.18f; _selectionLine.sharedMaterial = _routeMat; _selectionLine.shadowCastingMode = ShadowCastingMode.Off; _selectionLine.receiveShadows = false; _selectionLine.numCornerVertices = 2; _selectionLine.enabled = false;
        }
        public void SetVisible(bool visible) { if (_globalRoot != null) _globalRoot.gameObject.SetActive(visible); }
        private void ComputeMapCenter(GlobalSnapshot g)
        {
            if (g.Sectors.Count == 0) { _mapCenter = Vector3.zero; return; }
            Bounds b = new Bounds(SectorCenter(g.Sectors[0]), Vector3.zero); foreach (GlobalSectorData s in g.Sectors) b.Encapsulate(SectorCenter(s)); _mapCenter = new Vector3(b.center.x, 0f, b.center.z);
        }
        private void UpdateSectorSpacing(GlobalSnapshot g) { _sectorRadius = MicroRadius(g) * Span; }
        private Vector3 SectorCenter(GlobalSectorData s) { return HexMetrics.AxialToWorld(s.HexQ, s.HexR, _sectorRadius); }
        // AxialToWorld uses the hex circumradius; a 9-ring island then spans ~macro radius, so neighbouring diorama islands meet at their bridges without swallowing each other.
        private float MicroRadius(GlobalSnapshot g) { return sectorMacroRadius / (9f * HexMetrics.Sqrt3) * (19f / Mathf.Max(1, g.Width)); }
        public Vector3 CellWorld(GlobalSnapshot g, GlobalSectorData s, int x, int y)
        {
            Vector2Int centerAx = HexMetrics.OffsetToAxial((g.Width - 1) / 2, (g.Height - 1) / 2); Vector2Int cellAx = HexMetrics.OffsetToAxial(x, y); return SectorCenter(s) + HexMetrics.AxialToWorld(cellAx.x - centerAx.x, cellAx.y - centerAx.y, MicroRadius(g));
        }
        public Vector3 RoutePointWorld(GlobalSnapshot g, RoutePoint p)
        {
            GlobalSectorData s = g.Sector(p.SectorId); if (s == null) return Vector3.zero; Vector2Int rel = new Vector2Int(p.GlobalQ - s.HexQ * Span, p.GlobalR - s.HexR * Span); return SectorCenter(s) + HexMetrics.AxialToWorld(rel.x, rel.y, MicroRadius(g));
        }
        private static int HexDistance(int q, int r) { int s = -q - r; return (Mathf.Abs(q) + Mathf.Abs(r) + Mathf.Abs(s)) / 2; }
        // The 19x19 local grids overlap at sector borders; assign every global cell to the nearest sector centre.
        // This yields one watertight global world with no duplicated/z-fighting seam cells.
        private bool OwnsCell(GlobalSnapshot g, GlobalSectorData s, int gq, int gr)
        {
            int own = HexDistance(gq - s.HexQ * Span, gr - s.HexR * Span);
            foreach (GlobalSectorData o in g.Sectors) { if (o.Id == s.Id) continue; int d = HexDistance(gq - o.HexQ * Span, gr - o.HexR * Span); if (d < own || (d == own && o.Id < s.Id)) return false; }
            return true;
        }

        public void Render(GameBootstrap ctx)
        {
            if (_globalRoot == null || ctx == null || ctx.Global == null || ctx.Global.Sectors.Count == 0) return;
            GlobalSnapshot g = ctx.Global; if (!ctx.MapView) return; UpdateSectorSpacing(g);
            if (_builtSectorCount != g.Sectors.Count || _builtW != g.Width || _builtH != g.Height)
            {
                ComputeMapCenter(g); BuildSectorMeshes(g); BuildFogObjects(g); _routeLines.Clear(); _routeLineOwners.Clear(); while (_routeRoot.childCount > 0) DestroyImmediate(_routeRoot.GetChild(0).gameObject);
                var sea = _globalRoot.Find("DioramaSea"); if (sea != null) { sea.position = new Vector3(_mapCenter.x, -0.08f, _mapCenter.z); sea.localScale = new Vector3(170f, 1f, 170f); }
                _builtSectorCount = g.Sectors.Count; _builtW = g.Width; _builtH = g.Height;
            }
            UpdateFog(g); UpdateSelection(g); UpdateMarkersAndRoutes(g); UpdateProvinceOverlays(g);
        }

        private void BuildSectorMeshes(GlobalSnapshot g)
        {
            foreach (var kv in _sectorRefs) if (kv.Value.go != null) Destroy(kv.Value.go); _sectorRefs.Clear(); float micro = MicroRadius(g);
            foreach (GlobalSectorData s in g.Sectors)
            {
                var go = new GameObject("GlobalSector_" + s.Id); go.transform.SetParent(_sectorRoot, false); var refs = new GlobalSectorRefs { go = go, filter = go.AddComponent<MeshFilter>(), renderer = go.AddComponent<MeshRenderer>(), collider = go.AddComponent<MeshCollider>() };
                var vertices = new List<Vector3>(); var normals = new List<Vector3>(); var colors = new List<Color>(); var triangles = new List<int>(); Color biomeTint = BiomeColor(s.BiomeCode); Vector3 center = SectorCenter(s);
                Vector2Int centerAx = HexMetrics.OffsetToAxial((g.Width - 1) / 2, (g.Height - 1) / 2);
                for (int y = 0; y < g.Height; y++) for (int x = 0; x < g.Width; x++)
                {
                    GlobalCellData c = s.CellAt(x, y); if (!HexMetrics.IsLand(c.TerrainCode)) continue; Vector2Int cax = HexMetrics.OffsetToAxial(x, y); int gq = s.HexQ * Span + cax.x - centerAx.x, gr = s.HexR * Span + cax.y - centerAx.y; if (!OwnsCell(g, s, gq, gr)) continue; Vector3 p = CellWorld(g, s, x, y); float e = c.Elevation8 / 255f; float top = 0.20f + e * 2.05f + (c.TerrainCode == 6 ? 0.22f : c.TerrainCode == 5 ? 0.10f : 0f); Color baseCol = HexMetrics.TerrainColor(c.TerrainCode); Color topCol = Color.Lerp(baseCol, biomeTint, 0.30f) * (0.92f + 0.10f * e); Color sideCol = new Color(topCol.r * 0.42f, topCol.g * 0.43f, topCol.b * 0.50f, 1f);
                    MeshFactory.AppendHexPrism(vertices, normals, colors, triangles, p, 0.05f, top, micro * 0.90f, topCol, sideCol);
                }
                var mesh = new Mesh { name = "GlobalSector_" + s.Id, indexFormat = vertices.Count > 65000 ? IndexFormat.UInt32 : IndexFormat.UInt16 }; mesh.SetVertices(vertices); mesh.SetNormals(normals); mesh.SetColors(colors); mesh.SetTriangles(triangles, 0); mesh.RecalculateBounds(); refs.mesh = mesh; refs.filter.sharedMesh = mesh; refs.renderer.sharedMaterial = _landMat; refs.renderer.shadowCastingMode = ShadowCastingMode.On; refs.renderer.receiveShadows = true; if (vertices.Count > 0) { refs.collider.sharedMesh = mesh; } _sectorRefs[s.Id] = refs;
            }
        }
        private void BuildFogObjects(GlobalSnapshot g)
        {
            foreach (FogRefs f in _fogRefs) { if (f.low != null) Destroy(f.low); if (f.high != null) Destroy(f.high); } _fogRefs.Clear(); if (_fogLowMat == null || _fogHighMat == null) return; float micro = MicroRadius(g);
            foreach (GlobalSectorData s in g.Sectors)
            {
                Vector3 c = SectorCenter(s); var low = new GameObject("GlobalFogLow_" + s.Id); low.transform.SetParent(_fogRoot, false); MeshFilter ml = low.AddComponent<MeshFilter>(); ml.sharedMesh = MeshFactory.Disc; MeshRenderer rl = low.AddComponent<MeshRenderer>(); rl.sharedMaterial = _fogLowMat; rl.shadowCastingMode = ShadowCastingMode.Off; rl.receiveShadows = false; low.transform.position = new Vector3(c.x, 2.65f, c.z); low.transform.localScale = new Vector3(sectorMacroRadius * 2.0f, 1f, sectorMacroRadius * 2.0f);
                var high = new GameObject("GlobalFogHigh_" + s.Id); high.transform.SetParent(_fogRoot, false); MeshFilter mh = high.AddComponent<MeshFilter>(); mh.sharedMesh = MeshFactory.Disc; MeshRenderer rh = high.AddComponent<MeshRenderer>(); rh.sharedMaterial = _fogHighMat; rh.shadowCastingMode = ShadowCastingMode.Off; rh.receiveShadows = false; high.transform.position = new Vector3(c.x, 3.45f, c.z); high.transform.localScale = new Vector3(sectorMacroRadius * 1.92f, 1f, sectorMacroRadius * 1.92f);
                _fogRefs.Add(new FogRefs { low = low, high = high, lowRenderer = rl, highRenderer = rh });
            }
        }
        private void UpdateFog(GlobalSnapshot g)
        {
            int n = Mathf.Min(g.Sectors.Count, _fogRefs.Count); for (int i = 0; i < n; i++) { bool show = !g.Sectors[i].Explored; _fogRefs[i].low.SetActive(show); _fogRefs[i].high.SetActive(show); }
        }
        private void UpdateSelection(GlobalSnapshot g)
        {
            GlobalSectorData s = _selectedSectorId >= 0 ? g.Sector((uint)_selectedSectorId) : null; if (_selectionLine == null) return; if (s == null) { _selectionLine.enabled = false; return; }
            _selectionLine.enabled = true; Vector3 c = SectorCenter(s); for (int i = 0; i < 6; i++) { float a = HexMetrics.CornerAngles[i] * Mathf.Deg2Rad; _selectionLine.SetPosition(i, new Vector3(c.x + Mathf.Cos(a) * sectorMacroRadius * 1.06f, 3.95f, c.z + Mathf.Sin(a) * sectorMacroRadius * 1.06f)); }
        }
        private static bool HasLand(GlobalSectorData s) { for (int i = 0; i < s.Cells.Length; i++) { byte t = s.Cells[i].TerrainCode; if (t != 0 && t != 255) return true; } return false; }
        private void UpdateProvinceOverlays(GlobalSnapshot g)
        {
            int n = g.Sectors.Count;
            while (_provinceLines.Count < n) { var go = new GameObject("ProvinceOutline_" + _provinceLines.Count); go.transform.SetParent(_sectorRoot, false); var lr = go.AddComponent<LineRenderer>(); lr.useWorldSpace = false; lr.loop = true; lr.positionCount = 6; lr.widthMultiplier = 0.075f; lr.sharedMaterial = _routeMat; lr.numCornerVertices = 2; lr.shadowCastingMode = ShadowCastingMode.Off; lr.receiveShadows = false; _provinceLines.Add(lr); }
            while (_captureLabels.Count < n) { var go = new GameObject("CaptureLabel_" + _captureLabels.Count); go.transform.SetParent(_markerRoot, false); var tm = go.AddComponent<TextMesh>(); tm.font = Resources.GetBuiltinResource<Font>("LegacyRuntime.ttf"); tm.fontSize = 64; tm.characterSize = 0.085f; tm.anchor = TextAnchor.MiddleCenter; tm.alignment = TextAlignment.Center; tm.color = new Color(1f, 0.84f, 0.36f, 1f); var tr = go.GetComponent<MeshRenderer>(); if (tr != null && tm.font != null) tr.sharedMaterial = tm.font.material; _captureLabels.Add(tm); }
            if (_roadLines.Count == 0)
            {
                foreach (GlobalSectorData s in g.Sectors) { if (!HasLand(s)) continue; foreach (uint nb in s.Neighbors) { if (nb <= s.Id) continue; GlobalSectorData t = g.Sector(nb); if (t == null || !HasLand(t)) continue; var go = new GameObject("ProvinceRoad_" + s.Id + "_" + nb); go.transform.SetParent(_routeRoot, false); var lr = go.AddComponent<LineRenderer>(); lr.useWorldSpace = false; lr.positionCount = 2; lr.widthMultiplier = 0.045f; lr.sharedMaterial = _routeMat; lr.numCornerVertices = 2; lr.shadowCastingMode = ShadowCastingMode.Off; lr.receiveShadows = false; lr.startColor = lr.endColor = new Color(0.95f, 0.70f, 0.30f, 0.42f); Vector3 a = SectorCenter(s), b = SectorCenter(t); lr.SetPosition(0, new Vector3(a.x, 2.5f, a.z)); lr.SetPosition(1, new Vector3(b.x, 2.5f, b.z)); _roadLines.Add(lr); } }
            }
            for (int i = 0; i < n; i++)
            {
                GlobalSectorData s = g.Sectors[i]; Vector3 c = SectorCenter(s); float r = _sectorRadius * 0.93f; bool hasLand = HasLand(s); _provinceLines[i].enabled = hasLand;
                Color col = s.Owner == 1 ? new Color(1f, 0.80f, 0.32f, 0.85f) : s.Owner != 0 ? new Color(0.42f, 0.78f, 1f, 0.72f) : new Color(0.80f, 0.74f, 0.58f, 0.40f);
                if (s.ControlProgress > 0.001f) col = Color.Lerp(col, new Color(1f, 0.38f, 0.16f, 0.95f), 0.65f + 0.25f * Mathf.Sin(Time.time * 4f + i));
                LineRenderer lr = _provinceLines[i]; if (hasLand) { lr.startColor = lr.endColor = col; for (int k = 0; k < 6; k++) { float a = HexMetrics.CornerAngles[k] * Mathf.Deg2Rad; lr.SetPosition(k, new Vector3(c.x + Mathf.Cos(a) * r, 3.35f, c.z + Mathf.Sin(a) * r)); } }
                TextMesh tm = _captureLabels[i]; tm.gameObject.SetActive(hasLand); if (hasLand) { int pct = Mathf.RoundToInt(s.ControlProgress * 100f); tm.text = "Провинция " + (s.Id + 1) + "\n" + (s.ControlProgress > 0.001f ? "Захват " : "Удержание ") + pct + "%"; tm.transform.localPosition = new Vector3(c.x, 5.6f, c.z); tm.transform.localRotation = Quaternion.Euler(58f, -36f, 0f); }
            }
        }
        private void UpdateMarkersAndRoutes(GlobalSnapshot g)
        {
            _buildingMats.Clear(); _beaconBaseMats.Clear(); _beaconLightMats.Clear(); _unitMats.Clear(); float micro = MicroRadius(g);
            foreach (GlobalSectorData s in g.Sectors)
            {
                if (s.ColonyId != 0) { GlobalCellData cc = s.CellAt(s.ColonyCellX, s.ColonyCellY); Vector3 p = CellWorld(g, s, s.ColonyCellX, s.ColonyCellY); float top = TopAt(cc); _beaconBaseMats.Add(Matrix4x4.TRS(new Vector3(p.x, top + 0.52f, p.z), Quaternion.identity, new Vector3(0.34f, 1.05f, 0.34f))); _beaconLightMats.Add(Matrix4x4.TRS(new Vector3(p.x, top + 1.18f, p.z), Quaternion.identity, new Vector3(0.46f, 0.5f, 0.46f))); }
            }
            foreach (GlobalBuildingData b in g.Buildings)
            {
                GlobalSectorData s = g.Sector(b.SectorId); if (s == null) continue; GlobalCellData cc = s.CellAt(b.CellX, b.CellY); Vector3 p = CellWorld(g, s, b.CellX, b.CellY); float top = TopAt(cc); float sy = b.Complete ? 0.78f : 0.42f; _buildingMats.Add(Matrix4x4.TRS(new Vector3(p.x, top + sy * 0.5f + 0.06f, p.z), Quaternion.Euler(0f, 45f, 0f), new Vector3(0.48f, sy, 0.48f)));
            }
            foreach (UnitData u in g.Units)
            {
                GlobalSectorData s = g.Sector(u.SectorId); if (s == null) continue; Vector3 p = CellWorld(g, s, u.CellX, u.CellY); float top = TopAt(s.CellAt(u.CellX, u.CellY)); _unitMats.Add(Matrix4x4.TRS(new Vector3(p.x, top + 0.48f, p.z), Quaternion.identity, Vector3.one * 0.36f));
            }
            DrawInstanced(MeshFactory.Cube, _buildingMat, _buildingMats, new Vector3(_mapCenter.x, 0f, _mapCenter.z), 200f, true); DrawInstanced(MeshFactory.Cylinder, _beaconBaseMat, _beaconBaseMats, new Vector3(_mapCenter.x, 0f, _mapCenter.z), 200f, false); DrawInstanced(MeshFactory.Sphere, _beaconLightMat, _beaconLightMats, new Vector3(_mapCenter.x, 0f, _mapCenter.z), 200f, false); DrawInstanced(MeshFactory.Sphere, _unitMat, _unitMats, new Vector3(_mapCenter.x, 0f, _mapCenter.z), 200f, false);

            int routeIndex = 0;
            for (int i = 0; i < g.Routes.Count; i++)
            {
                RouteData r = g.Routes[i]; if (r.Points.Count <= 1) continue;
                while (_routeLines.Count <= routeIndex) { var go = new GameObject("RouteLine_" + _routeLines.Count); go.transform.SetParent(_routeRoot, false); LineRenderer lr = go.AddComponent<LineRenderer>(); lr.useWorldSpace = false; lr.sharedMaterial = _routeMat; lr.widthMultiplier = 0.13f; lr.numCornerVertices = 3; lr.shadowCastingMode = ShadowCastingMode.Off; lr.receiveShadows = false; lr.textureMode = LineTextureMode.Stretch; _routeLines.Add(lr); _routeLineOwners.Add(0); }
                LineRenderer line = _routeLines[routeIndex]; line.enabled = true; line.positionCount = r.Points.Count; float lift = routeHeight + 0.24f * (routeIndex % 4);
                for (int p = 0; p < r.Points.Count; p++) { Vector3 wp = RoutePointWorld(g, r.Points[p]); line.SetPosition(p, new Vector3(wp.x, lift, wp.z)); }
                Color routeColor = r.Owner == _ctx.playerId ? new Color(0.35f, 0.88f, 1.0f, 1f) : new Color(1.0f, 0.54f, 0.24f, 1f); line.startColor = routeColor; line.endColor = routeColor; _routeLineOwners[routeIndex] = r.UnitId; routeIndex++;
            }
            for (int i = routeIndex; i < _routeLines.Count; i++) { _routeLines[i].enabled = false; _routeLineOwners[i] = 0; }
        }
        private static float TopAt(GlobalCellData c) { if (!HexMetrics.IsLand(c.TerrainCode)) return 0.15f; float e = c.Elevation8 / 255f; return 0.20f + e * 2.05f + (c.TerrainCode == 6 ? 0.22f : c.TerrainCode == 5 ? 0.10f : 0f); }
        private void DrawInstanced(Mesh mesh, Material mat, List<Matrix4x4> matrices, Vector3 center, float size, bool shadows)
        {
            if (mat == null || matrices.Count == 0) return; int n = matrices.Count; if (_instanceBuffer.Length < n) _instanceBuffer = new Matrix4x4[Mathf.NextPowerOfTwo(n)]; Matrix4x4 root = _globalRoot.localToWorldMatrix; for (int i = 0; i < n; i++) _instanceBuffer[i] = root * matrices[i];
            Graphics.DrawMeshInstanced(mesh, 0, mat, _instanceBuffer, n, null, shadows ? ShadowCastingMode.On : ShadowCastingMode.Off, true, gameObject.layer);
        }
    }
}
