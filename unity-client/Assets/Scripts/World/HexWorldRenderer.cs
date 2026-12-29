using System.Collections.Generic;
using DarkColony.Bridge;
using UnityEngine;
using UnityEngine.Rendering;

namespace DarkColony.World
{
    /// <summary>Local 3D colony: smooth land, URP water, two fog layers, GPU-instanced props/units/buildings.</summary>
    public sealed class HexWorldRenderer : MonoBehaviour
    {
        private GameBootstrap _ctx;
        private Transform _worldRoot;
        private GameObject _fogLowGo, _fogHighGo;
        private Transform _landRoot, _waterRoot, _tacticalRoot;
        private readonly List<GameObject> _landChunks = new List<GameObject>(), _waterChunks = new List<GameObject>();
        private MeshRenderer _fogLowRenderer, _fogHighRenderer;
        private Texture2D _fogMask, _terrainDetail;
        private float[] _heightCenter, _heightCorner; private int _heightW, _heightH;
        private Color32[] _fogPixels;

        private Material _landMat, _waterMat, _fogLowMat, _fogHighMat, _unitMat, _enemyMat, _unitHeadMat, _unitCloakMat, _unitHatMat, _unitBandMat, _unitLimbMat, _treeMat, _rockMat, _cliffMat, _oreMat;
        private Material _roofMat, _roofWarmMat, _woodMat, _stoneMat, _brickMat, _glassMat, _clothMat, _metalMat, _cropMat, _cavityMat, _windowMat, _clayMat;
        private Material _unitRingMat, _unitBaseRingMat, _hoverRingMat, _selectionRingMat, _depositRingMat, _ghostOkMat, _ghostBadMat, _ghostBodyOkMat, _ghostBodyBadMat, _ghostTileOkMat, _ghostTileBadMat, _hexGridMat, _devUnitGridMat, _devLargeGridMat, _planBodyMat, _planRoofMat, _planRingMat, _accentMat, _worldBarMat, _groupSelectionMat;
        private readonly WorldBarBatch _barBatch = new WorldBarBatch();
        private readonly GroupSelectionOutline _groupOutline = new GroupSelectionOutline();
        private readonly Dictionary<int, Material> _buildingMaterials = new Dictionary<int, Material>();
        private readonly Dictionary<uint, UnitRuntime> _unitRuntime = new Dictionary<uint, UnitRuntime>();
        private readonly HashSet<uint> _selectedUnits = new HashSet<uint>();
        private int _builtSector = -999, _builtCellCount = -1;
        private int _selectedBuildingId, _selectedDepositId;
        private Vector2Int _hoverCell = new Vector2Int(-999, -999);
        private string _ghostType = "";
        private int _ghostRotation, _ghostFootprint;
        private Vector3 _mapCenter;
        private int _mapW, _mapH;
        private bool _alt;
        private readonly List<Matrix4x4> _treeMatrices = new List<Matrix4x4>(512), _treeRoundMatrices = new List<Matrix4x4>(512), _rockMatrices = new List<Matrix4x4>(64), _cliffMatrices = new List<Matrix4x4>(128), _oreMatrices = new List<Matrix4x4>(128), _oreRingMatrices = new List<Matrix4x4>(128);
        private readonly List<Matrix4x4> _unitPlayerMatrices = new List<Matrix4x4>(32), _unitEnemyMatrices = new List<Matrix4x4>(32), _unitHeadMatrices = new List<Matrix4x4>(32), _unitCloakMatrices = new List<Matrix4x4>(32), _unitHatMatrices = new List<Matrix4x4>(32), _unitBandMatrices = new List<Matrix4x4>(32), _unitLimbMatrices = new List<Matrix4x4>(128), _unitBaseRings = new List<Matrix4x4>(32), _selectedUnitRings = new List<Matrix4x4>(16);
        private readonly List<Matrix4x4>[] _buildingBodies = new List<Matrix4x4>[17];
        private readonly List<Matrix4x4> _accentBoxes = new List<Matrix4x4>(32), _accentCylinders = new List<Matrix4x4>(32), _accentCones = new List<Matrix4x4>(32);
        private struct PartBucket { public Mesh mesh; public Material material; public bool castShadows; public List<Matrix4x4> matrices; }
        private readonly List<PartBucket> _partBuckets = new List<PartBucket>(48);
        private readonly List<Matrix4x4> _hoverMats = new List<Matrix4x4>(1), _selectionMats = new List<Matrix4x4>(32), _depositMats = new List<Matrix4x4>(32), _ghostOkMats = new List<Matrix4x4>(8), _ghostBadMats = new List<Matrix4x4>(8), _ghostBodyOkMats = new List<Matrix4x4>(2), _ghostBodyBadMats = new List<Matrix4x4>(2), _ghostRoofOkMats = new List<Matrix4x4>(2), _ghostRoofBadMats = new List<Matrix4x4>(2), _ghostTileOkMats = new List<Matrix4x4>(8), _ghostTileBadMats = new List<Matrix4x4>(8), _ghostPinOkMats = new List<Matrix4x4>(8), _ghostPinBadMats = new List<Matrix4x4>(8), _hexGridMats = new List<Matrix4x4>(320);
        private readonly List<Matrix4x4> _planBodies = new List<Matrix4x4>(16), _planRoofs = new List<Matrix4x4>(16), _planRings = new List<Matrix4x4>(64);
        private readonly List<Matrix4x4> _devLargeGridMats = new List<Matrix4x4>(24000);
        private readonly HashSet<long> _devGridSeen = new HashSet<long>();
        private int _devLargeGridSector = -999, _devLargeGridCells = -1;
        private Mesh _devPathMesh;
        private readonly List<Matrix4x4> _devUnitGridMats = new List<Matrix4x4>(4096);
        private readonly List<Vector3> _devPathVerts = new List<Vector3>(2048);
        private readonly List<Color> _devPathCols = new List<Color>(2048);
        private readonly List<int> _devPathTris = new List<int>(4096);
        private Material _devPathMat; private Transform _devLabelRoot; private Font _devLabelFont;
        private readonly List<TextMesh> _devActionLabels = new List<TextMesh>();
        private readonly Dictionary<uint, string> _devActivities = new Dictionary<uint, string>();
        private readonly Dictionary<uint, List<Vector2Int>> _devPathsByUnit = new Dictionary<uint, List<Vector2Int>>();
        // Cached ghost footprint: axial shape for (type, rotation), translated to the hovered cell every frame without allocations.
        private readonly List<Vector2Int> _ghostShapeCells = new List<Vector2Int>(6), _ghostCells = new List<Vector2Int>(6);
        private int _ghostShapeRotation = -1, _ghostShapeFootprint = -1;
        private Matrix4x4[] _instanceBuffer = new Matrix4x4[2048];
        private bool _tactical; private Transform _tacticalChunks; private Material _tacticalMat, _tacticalBorderMat;
        private bool _groundAuditLogged, _buildingAuditLogged, _ringBaseAuditLogged, _ringSelectedAuditLogged;
        private readonly List<Matrix4x4> _tacticalBorderMats = new List<Matrix4x4>(1024), _tacticalBuildingMats = new List<Matrix4x4>(128), _tacticalOreMats = new List<Matrix4x4>(128);
        private readonly List<TextMesh> _provinceLabels = new List<TextMesh>();
        private struct UnitRuntime { public Vector3 position; public float yaw; }

        public int SelectedBuildingId => _selectedBuildingId;
        public int SelectedDepositId => _selectedDepositId;
        public string GhostType => _ghostType;
        public int GhostRotation => _ghostRotation;
        public bool HasGhost => !string.IsNullOrEmpty(_ghostType);
        public bool ShowUnitHealthBars { get; set; } = true;
        public bool DevUnitGrid { get; set; }
        public bool DevLargeGrid { get; set; }
        public Vector2Int HoverCell => _hoverCell;
        public IReadOnlyCollection<uint> SelectedUnits => _selectedUnits;
        public List<uint> GetSelectedUnits() { return new List<uint>(_selectedUnits); }

        public void Bind(GameBootstrap context)
        {
            _ctx = context; for (int i = 0; i < 17; i++) _buildingBodies[i] = new List<Matrix4x4>(24);
            EnsureRoot(); CreateMaterials(); CreateAmbientObjects();
        }

        private void EnsureRoot()
        {
            if (_worldRoot != null) return;
            var root = new GameObject("LocalWorldVisuals"); root.transform.SetParent(transform, false); _worldRoot = root.transform; _worldRoot.localScale = Vector3.one * HexMetrics.OuterRadius;
            _landRoot = new GameObject("SmoothLandChunks").transform; _landRoot.SetParent(_worldRoot, false); _waterRoot = new GameObject("WaterChunks").transform; _waterRoot.SetParent(_worldRoot, false);
            _tacticalRoot = new GameObject("TacticalOverlay").transform; _tacticalRoot.SetParent(_worldRoot, false); _tacticalRoot.gameObject.SetActive(false);
            _fogLowGo = MakeFogObject("FogLayerLow"); _fogLowRenderer = _fogLowGo.GetComponent<MeshRenderer>();
            _fogHighGo = MakeFogObject("FogLayerHigh"); _fogHighRenderer = _fogHighGo.GetComponent<MeshRenderer>();
        }
        private GameObject MakeFogObject(string name)
        {
            var go = new GameObject(name); go.transform.SetParent(_worldRoot, false); MeshFilter mf = go.AddComponent<MeshFilter>(); mf.sharedMesh = MeshFactory.Quad; MeshRenderer mr = go.AddComponent<MeshRenderer>(); mr.shadowCastingMode = ShadowCastingMode.Off; mr.receiveShadows = false; return go;
        }
        private static Material MakeLit(string name, Color color, float smoothness = 0.2f, float metallic = 0f, float emission = 0f, Color? emissionColor = null, float vertexColor = 0f)
        {
            Shader sh = Shader.Find("DarkColony/ColonyLit"); if (sh == null) { Debug.LogError("DarkColony/ColonyLit shader missing"); sh = Shader.Find("Universal Render Pipeline/Lit"); }
            var m = new Material(sh) { name = name, enableInstancing = true }; if (m.HasProperty("_BaseColor")) m.SetColor("_BaseColor", color); else m.color = color;
            if (m.HasProperty("_Smoothness")) m.SetFloat("_Smoothness", smoothness); if (m.HasProperty("_Metallic")) m.SetFloat("_Metallic", metallic);
            if (m.HasProperty("_EmissionStrength")) m.SetFloat("_EmissionStrength", emission); if (m.HasProperty("_EmissionColor")) m.SetColor("_EmissionColor", emissionColor ?? color); if (m.HasProperty("_UseVertexColor")) m.SetFloat("_UseVertexColor", vertexColor); return m;
        }
        private Material MakeOverlay(string name, string shader, Color color, float emission = 0f)
        {
            Shader sh = Shader.Find(shader); if (sh == null) { Debug.LogError(shader + " shader missing"); sh = Shader.Find("Sprites/Default"); }
            var m = new Material(sh) { name = name, enableInstancing = true }; if (m.HasProperty("_Color")) m.SetColor("_Color", color); if (m.HasProperty("_BaseColor")) m.SetColor("_BaseColor", color); if (m.HasProperty("_EmissionColor")) m.SetColor("_EmissionColor", color * 2f); // AdditiveLine multiplies by _EmissionStrength; only override the shader default when a caller asks for a specific strength.
            if (m.HasProperty("_EmissionStrength") && emission > 0f) m.SetFloat("_EmissionStrength", emission); if (m.HasProperty("_UseVertexColor")) m.SetFloat("_UseVertexColor", 0f); return m;
        }
        // Dark bronze / graphite / soot palette for the 17 building bodies, in HexMetrics.BuildingTypes order.
        private static readonly Color[] BuildingBodyColors =
        {
            new Color(0.38f, 0.26f, 0.17f), new Color(0.15f, 0.29f, 0.27f), new Color(0.28f, 0.28f, 0.16f), new Color(0.14f, 0.28f, 0.24f),
            new Color(0.40f, 0.31f, 0.21f), new Color(0.31f, 0.23f, 0.15f), new Color(0.39f, 0.22f, 0.15f), new Color(0.22f, 0.24f, 0.28f),
            new Color(0.41f, 0.27f, 0.20f), new Color(0.17f, 0.24f, 0.36f), new Color(0.34f, 0.26f, 0.16f), new Color(0.33f, 0.19f, 0.14f),
            new Color(0.33f, 0.22f, 0.32f), new Color(0.43f, 0.28f, 0.14f), new Color(0.23f, 0.25f, 0.31f), new Color(0.29f, 0.28f, 0.24f),
            new Color(0.36f, 0.27f, 0.17f)
        };
        private static Color BuildingBodyColor(int index) { return index >= 0 && index < BuildingBodyColors.Length ? BuildingBodyColors[index] : new Color(0.30f, 0.28f, 0.25f); }
        private string BuildingTypeFor(GameBootstrap ctx, ushort code)
        {
            string[] table = ctx != null && ctx.Global != null ? ctx.Global.BuildingTypes : null;
            if (table != null && code >= 1 && code <= table.Length && !string.IsNullOrEmpty(table[code - 1])) return table[code - 1];
            return HexMetrics.BuildingType(code);
        }
        private static Texture2D BuildTerrainDetail()
        {
            // Tiling procedural grass/sand/rock detail: mottles + short blade strokes. Multiply with
            // vertex colours (terrain palette) in ColonyLit so continents never read as flat paint.
            const int N = 256; var tex = new Texture2D(N, N, TextureFormat.RGB24, true) { name = "DarkColony_TerrainDetail", wrapMode = TextureWrapMode.Repeat, filterMode = FilterMode.Bilinear, anisoLevel = 4 };
            var px = new Color32[N * N];
            for (int y = 0; y < N; y++) for (int x = 0; x < N; x++)
            {
                float u = x / (float)N, v = y / (float)N;
                float patch = Mathf.PerlinNoise(u * 2.4f + 5.1f, v * 2.4f + 2.3f);
                float n1 = Mathf.PerlinNoise(u * 9.0f + 3.1f, v * 9.0f + 1.7f);
                float n2 = Mathf.PerlinNoise(u * 27.0f + 11.0f, v * 27.0f + 5.0f);
                float blades = Mathf.Sin((u * 42.0f + n1 * 3.5f) * 6.2831853f) * Mathf.Sin((v * 17.0f + n2 * 2.0f) * 6.2831853f);
                Color grass = new Color(0.30f, 0.60f, 0.22f), forest = new Color(0.16f, 0.42f, 0.17f), sand = new Color(0.78f, 0.67f, 0.40f), rock = new Color(0.53f, 0.54f, 0.50f);
                Color c = patch < 0.32f ? forest : patch > 0.66f ? sand : grass; if (patch > 0.74f && n1 > 0.55f) c = Color.Lerp(sand, rock, 0.7f);
                float val = Mathf.Clamp(0.70f + 0.30f * n1 + 0.18f * n2 + 0.12f * blades, 0.48f, 1.28f);
                px[y * N + x] = new Color32((byte)(Mathf.Clamp01(c.r * val) * 255f), (byte)(Mathf.Clamp01(c.g * val) * 255f), (byte)(Mathf.Clamp01(c.b * val) * 255f), 255);
            }
            tex.SetPixels32(px); tex.Apply(true, false); return tex;
        }

        private void CreateMaterials()
        {
            _landMat = MakeLit("LandSmooth", Color.white, 0.12f, 0f, 0f, null, 0f);
            _terrainDetail = BuildTerrainDetail();
            _landMat.SetTexture("_MainTex", _terrainDetail); _landMat.SetFloat("_UseTexture", 1f); _landMat.SetFloat("_TextureStrength", 1.0f);
            _unitMat = MakeLit("Colonist", new Color(0.24f, 0.55f, 0.88f), 0.3f, 0f, 0.12f, new Color(0.10f, 0.28f, 0.5f));
            _enemyMat = MakeLit("Enemy", new Color(0.84f, 0.29f, 0.24f), 0.3f, 0f, 0.15f, new Color(0.5f, 0.1f, 0.08f));
            _unitHeadMat = MakeLit("ColonistHead", new Color(0.93f, 0.77f, 0.59f), 0.25f, 0f);
            _treeMat = MakeLit("Pine", Color.white, 0.18f, 0f, 0f, null, 1f); _rockMat = MakeLit("Boulder", new Color(0.52f, 0.54f, 0.58f), 0.1f); _cliffMat = MakeLit("CliffRock", Color.white, 0.08f, 0f, 0f, null, 1f);
            _oreMat = MakeLit("OreGlow", new Color(0.78f, 0.62f, 0.32f), 0.45f, 0.3f, 1.1f, new Color(1.0f, 0.72f, 0.26f));
            _unitCloakMat = MakeLit("ColonistCloak", new Color(0.08f, 0.20f, 0.39f), 0.24f, 0.05f, 0.04f, new Color(0.05f, 0.14f, 0.30f));
            _unitHatMat = MakeLit("ColonistHat", new Color(0.36f, 0.24f, 0.13f), 0.28f, 0.06f, 0.04f, new Color(0.22f, 0.14f, 0.07f));
            _unitBandMat = MakeLit("ColonistHatBand", new Color(0.86f, 0.64f, 0.26f), 0.45f, 0.35f, 0.10f, new Color(0.85f, 0.55f, 0.20f));
            _unitLimbMat = MakeLit("ColonistLimbs", new Color(0.13f, 0.12f, 0.14f), 0.26f, 0.05f);
            // AdditiveLine squares _Color (vertex colour multiplies it, then the fragment multiplies _Color again); the strength values
            // below keep the rings bright without clipping every channel to white. Note MakeOverlay now leaves the shader default 1.7
            // intact when emission <= 0, so every ring material is visible instead of being multiplied by zero.
            _unitRingMat = MakeOverlay("SelectedUnitRing", "DarkColony/AdditiveLine", new Color(1.0f, 0.80f, 0.24f, 1f), 2.0f);
            _groupSelectionMat = MakeOverlay("GroupSelectionOutline", "DarkColony/AdditiveLine", new Color(1.0f, 0.78f, 0.22f, 1f), 1.45f);
            _groupOutline.Init(_worldRoot, _groupSelectionMat);
            _unitBaseRingMat = MakeOverlay("ColonistFootRing", "DarkColony/AdditiveLine", new Color(0.33f, 0.82f, 0.95f, 0.55f), 1.1f);
            _hoverRingMat = MakeOverlay("HoverRing", "DarkColony/AdditiveLine", new Color(0.38f, 0.94f, 0.90f, 0.6f), 1.3f);
            _selectionRingMat = MakeOverlay("SelectionRing", "DarkColony/AdditiveLine", new Color(1.0f, 0.68f, 0.18f, 1f), 1.9f);
            _depositRingMat = MakeOverlay("DepositRing", "DarkColony/AdditiveLine", new Color(1.0f, 0.82f, 0.32f, 0.85f), 1.4f);
            // Ghost footprint / roof: alpha-blended saturated green or red reads correctly on grass, sand and rock alike (additive red
            // washes out to pale yellow on bright ground). The build grid stays additive and dim so it never competes with the ghost.
            _ghostOkMat = MakeOverlay("GhostOk", "DarkColony/OverlayAlways", new Color(0.94f, 1.0f, 0.56f, 0.98f));
            _ghostBadMat = MakeOverlay("GhostBad", "DarkColony/OverlayAlways", new Color(1.0f, 0.16f, 0.10f, 0.98f));
            _ghostBodyOkMat = MakeOverlay("GhostBodyOk", "DarkColony/TacticalOverlay", new Color(0.20f, 0.95f, 0.42f, 0.20f));
            _ghostBodyBadMat = MakeOverlay("GhostBodyBad", "DarkColony/TacticalOverlay", new Color(1.0f, 0.24f, 0.18f, 0.24f));
            _ghostTileOkMat = MakeOverlay("GhostTileOk", "DarkColony/OverlayAlways", new Color(0.10f, 0.86f, 0.32f, 0.50f));
            _ghostTileBadMat = MakeOverlay("GhostTileBad", "DarkColony/OverlayAlways", new Color(1.0f, 0.12f, 0.08f, 0.56f));
            // Explicit transparent queue order: body/roof under per-cell tiles, tiles under bright rings/markers.
            // Without this, Unity sorts same-queue transparent instanced draws by distance and can paint a tile or body over a footprint ring.
            _ghostBodyOkMat.renderQueue = 3005; _ghostBodyBadMat.renderQueue = 3005;
            _ghostTileOkMat.renderQueue = 3010; _ghostTileBadMat.renderQueue = 3010;
            _ghostOkMat.renderQueue = 3020; _ghostBadMat.renderQueue = 3020;
            _hexGridMat = MakeOverlay("BuildHexGrid", "DarkColony/AdditiveLine", new Color(0.72f, 0.54f, 0.20f, 0.6f), 0.6f);
            _devUnitGridMat = MakeOverlay("DevUnitGrid", "DarkColony/AdditiveLine", new Color(0.34f, 0.86f, 1.0f, 0.62f), 0.85f);
            _devLargeGridMat = MakeOverlay("DevLargeGrid", "DarkColony/AdditiveLine", new Color(0.78f, 0.68f, 0.40f, 0.48f), 0.5f);
            _devPathMat = MakeOverlay("DevUnitPath", "DarkColony/AdditiveLine", new Color(1.0f, 0.68f, 0.16f, 0.95f), 1.55f);
            _planBodyMat = MakeOverlay("BuildPlanBody", "DarkColony/TacticalOverlay", new Color(0.28f, 0.58f, 0.98f, 0.30f));
            _planRoofMat = MakeOverlay("BuildPlanRoof", "DarkColony/TacticalOverlay", new Color(0.36f, 0.70f, 1.0f, 0.46f));
            _planRingMat = MakeOverlay("BuildPlanRing", "DarkColony/OverlayAlways", new Color(0.42f, 0.72f, 1.0f, 0.82f));
            _worldBarMat = MakeOverlay("WorldBars", "DarkColony/WorldBar", Color.white);
            _barBatch.Init(_worldRoot, _worldBarMat);
            _accentMat = MakeLit("BuildingAccent", new Color(0.95f, 0.78f, 0.42f), 0.45f, 0.2f, 0.45f, new Color(1.0f, 0.65f, 0.24f));
            _roofMat = MakeLit("BuildingRoofSlate", new Color(0.095f, 0.115f, 0.155f), 0.36f, 0.30f, 0.02f);
            _roofWarmMat = MakeLit("BuildingRoofBronze", new Color(0.30f, 0.20f, 0.10f), 0.40f, 0.45f, 0.03f);
            _woodMat = MakeLit("BuildingTimber", new Color(0.26f, 0.16f, 0.085f), 0.24f, 0.08f);
            _stoneMat = MakeLit("BuildingStone", new Color(0.31f, 0.30f, 0.28f), 0.16f, 0.05f);
            _brickMat = MakeLit("BuildingBrick", new Color(0.36f, 0.20f, 0.145f), 0.20f, 0.05f);
            _glassMat = MakeLit("BuildingGlass", new Color(0.16f, 0.40f, 0.36f), 0.82f, 0.22f, 0.24f, new Color(0.10f, 0.38f, 0.30f));
            _clothMat = MakeLit("BuildingCloth", new Color(0.36f, 0.13f, 0.11f), 0.22f, 0.02f);
            _metalMat = MakeLit("BuildingMetal", new Color(0.38f, 0.40f, 0.46f), 0.55f, 0.62f, 0.02f);
            _cropMat = MakeLit("BuildingCrops", new Color(0.43f, 0.37f, 0.15f), 0.18f, 0.02f);
            _cavityMat = MakeLit("BuildingCavity", new Color(0.025f, 0.028f, 0.038f), 0.05f, 0f);
            _windowMat = MakeLit("BuildingWindowGlow", new Color(1.0f, 0.72f, 0.34f), 0.30f, 0.10f, 1.15f, new Color(1.0f, 0.62f, 0.22f));
            _clayMat = MakeLit("BuildingClay", new Color(0.46f, 0.27f, 0.17f), 0.22f, 0.03f);
            Shader ts = Shader.Find("DarkColony/TacticalOverlay"); if (ts != null) _tacticalMat = new Material(ts) { name = "TacticalProvinceTint" }; else _tacticalMat = MakeOverlay("TacticalTintFallback", "Sprites/Default", new Color(1f, 0.75f, 0.25f, 0.5f));
            _tacticalBorderMat = MakeOverlay("TacticalBorder", "DarkColony/AdditiveLine", new Color(1f, 0.86f, 0.38f, 1f), 1.4f);
            for (int i = 0; i < 17; i++) _buildingMaterials[i] = MakeLit("Building_" + HexMetrics.BuildingTypes[i], BuildingBodyColor(i), 0.28f, 0.16f, 0.03f);
            Shader water = Shader.Find("DarkColony/WaterURP"); _waterMat = water != null ? new Material(water) { name = "ColonyWater" } : MakeLit("FallbackWater", new Color(0.05f, 0.3f, 0.45f), 0.8f, 0.2f);
            // Draw the sea before opaque terrain so it can never tint the land dark through alpha blending.
            _waterMat.renderQueue = 1980;
            if (water != null) { _waterMat.SetColor("_ShallowColor", new Color(0.16f, 0.78f, 0.74f, 1f)); _waterMat.SetColor("_DeepColor", new Color(0.025f, 0.20f, 0.38f, 1f)); _waterMat.SetColor("_FoamColor", new Color(0.91f, 0.98f, 1f, 1f)); _waterMat.SetColor("_SunColor", new Color(1f, 0.94f, 0.78f, 1f)); _waterMat.SetFloat("_DepthRange", 7.0f); _waterMat.SetFloat("_WaveHeight", 0.28f); _waterMat.SetFloat("_WaveScale", 0.30f); _waterMat.SetFloat("_FoamWidth", 0.34f); }
            Shader fog = Shader.Find("DarkColony/CloudFog"); if (fog != null) { _fogLowMat = new Material(fog) { name = "FogLow" }; _fogHighMat = new Material(fog) { name = "FogHigh" }; } else { Debug.LogError("DarkColony/CloudFog shader missing"); _fogLowMat = MakeLit("FogFallbackLow", new Color(0.18f, 0.23f, 0.33f), 0.0f); _fogHighMat = MakeLit("FogFallbackHigh", new Color(0.23f, 0.28f, 0.39f), 0.0f); }
            if (_waterMat != null && _waterMat.HasProperty("_EdgeFade")) _waterMat.SetFloat("_EdgeFade", 0.09f);
            if (_fogLowRenderer != null) _fogLowRenderer.sharedMaterial = _fogLowMat; if (_fogHighRenderer != null) _fogHighRenderer.sharedMaterial = _fogHighMat;
        }
        private void CreateAmbientObjects()
        {
            if (_ctx != null && _ctx.Local != null) { _mapCenter = HexMetrics.MapCenter(_ctx.Local.Width, _ctx.Local.Height); }
        }
        public void SetWorldVisible(bool visible) { if (_worldRoot != null) _worldRoot.gameObject.SetActive(visible); }
        public void SetTactical(bool on) { _tactical = on; if (_tacticalRoot != null) _tacticalRoot.gameObject.SetActive(on); if (on && _ctx != null && _ctx.Local != null) BuildTactical(_ctx.Local); }
        public void ClearSelection() { _selectedUnits.Clear(); _selectedBuildingId = 0; _selectedDepositId = 0; _ghostType = ""; }
        public void SetSelectedUnits(IEnumerable<uint> ids, bool additive)
        {
            if (!additive) _selectedUnits.Clear(); _selectedBuildingId = 0; _selectedDepositId = 0;
            if (ids != null) foreach (uint id in ids) { if (additive && _selectedUnits.Contains(id)) _selectedUnits.Remove(id); else _selectedUnits.Add(id); }
        }
        public void SetSelectedBuilding(int id) { _selectedUnits.Clear(); _selectedDepositId = 0; _selectedBuildingId = id; }
        public void SetSelectedDeposit(int id) { _selectedUnits.Clear(); _selectedBuildingId = 0; _selectedDepositId = id; }
        public void SetHover(Vector2Int cell) { _hoverCell = cell; }
        public void SetGhost(string typeId, int footprint = 0) { _ghostType = typeId ?? ""; _ghostRotation = 0; _ghostFootprint = Mathf.Clamp(footprint, 0, 6); }
        public void RotateGhost() { _ghostRotation = (_ghostRotation + 1) % 6; }
        public void CancelGhost() { _ghostType = ""; _ghostFootprint = 0; }

        public void Render(GameBootstrap ctx)
        {
            if (_ctx == null || ctx == null || ctx.Local == null || _worldRoot == null || ctx.Local.CellCount == 0) return;
            if (_tactical != ctx.MapView) SetTactical(ctx.MapView);
            if (_builtSector != ctx.CurrentSector || _builtCellCount != ctx.Local.CellCount)
            {
                _mapCenter = HexMetrics.MapCenter(ctx.Local.Width, ctx.Local.Height); _mapW = ctx.Local.Width; _mapH = ctx.Local.Height;
                RebuildLand(ctx.Local); BuildWaterChunks(ctx.Local);
                BuildStaticPropMatrices(ctx.Local); _unitRuntime.Clear(); _builtSector = ctx.CurrentSector; _builtCellCount = ctx.Local.CellCount;
                if (_tactical) BuildTactical(ctx.Local);
            }
            if (_tactical) { UpdateTactical(ctx); return; }
            _alt = Input.GetKey(KeyCode.LeftAlt) || Input.GetKey(KeyCode.RightAlt);
            UpdateFog(ctx.Local, ctx.Alpha);
            _barBatch.Clear();
            UpdateUnits(ctx); UpdateBuildings(ctx); UpdateHighlights(ctx);
            Camera mainCam = Camera.main; if (mainCam != null) _barBatch.Render(mainCam);
            if (!_ringBaseAuditLogged && _unitBaseRings.Count > 0) { _ringBaseAuditLogged = true; LogRingAudit("base", _unitBaseRings[0]); }
            if (!_ringSelectedAuditLogged && _selectedUnitRings.Count > 0) { _ringSelectedAuditLogged = true; LogRingAudit("selected", _selectedUnitRings[0]); }
            DrawStaticProps(ctx.Local);
            if (!_groundAuditLogged) { _groundAuditLogged = true; LogGroundAudit(ctx.Local); }
        }

        private void LogGroundAudit(LocalSnapshot s)
        {
            // Verification: terrainY at the object's (X,Z) vs. the mesh-bounds bottom (instances have no Renderer.bounds).
            if (_unitPlayerMatrices.Count > 0 && MeshFactory.Cylinder != null) { Matrix4x4 m = _unitPlayerMatrices[0]; float bx = m.m03, bz = m.m23; float tY = GetTerrainHeight(bx, bz); float minY = m.MultiplyPoint3x4(new Vector3(0f, MeshFactory.Cylinder.bounds.min.y, 0f)).y; Debug.Log($"[DarkColony][GroundAudit] colonist at ({bx:0.00},{bz:0.00}) terrainY={tY:0.000} bodyBottomY={minY:0.000} gap={minY - tY:0.000}"); LogTerrainHeightProbe("colonist", s, bx, bz); }
            if (MeshFactory.TreePine != null && (_treeMatrices.Count > 0 || _treeRoundMatrices.Count > 0)) { Matrix4x4 m = _treeMatrices.Count > 0 ? _treeMatrices[0] : _treeRoundMatrices[0]; Mesh tm = _treeMatrices.Count > 0 ? MeshFactory.TreePine : MeshFactory.TreeRound; float bx = m.m03, bz = m.m23; float tY = GetTerrainHeight(bx, bz); float minY = m.MultiplyPoint3x4(new Vector3(0f, tm.bounds.min.y, 0f)).y; Debug.Log($"[DarkColony][GroundAudit] tree at ({bx:0.00},{bz:0.00}) terrainY={tY:0.000} meshBottomY={minY:0.000} gap={minY - tY:0.000}"); LogTerrainHeightProbe("tree", s, bx, bz); }
        }

        private void LogRingAudit(string label, Matrix4x4 m)
        {
            Mesh ring = MeshFactory.HexRing; float minGap = float.MaxValue, maxGap = float.MinValue;
            foreach (Vector3 v in ring.vertices) { Vector3 w = m.MultiplyPoint3x4(v); float gap = w.y - GetTerrainHeight(w.x, w.z); minGap = Mathf.Min(minGap, gap); maxGap = Mathf.Max(maxGap, gap); }
            float tY = GetTerrainHeight(m.m03, m.m23);
            Debug.Log($"[DarkColony][GroundAudit] {label} ring at ({m.m03:0.00},{m.m23:0.00}) y={m.m13:0.000} terrainY={tY:0.000} centerOffset={m.m13 - tY:0.000} vertexOffset=[{minGap:0.000},{maxGap:0.000}]");
        }

        private void LogTerrainHeightProbe(string label, LocalSnapshot s, float wx, float wz)
        {
            if (_heightCenter == null || _heightW <= 0 || _heightH <= 0) { Debug.Log($"[DarkColony][HeightProbe] {label} point=({wx:0.000},{wz:0.000}) arrays=null"); return; }
            Vector2Int o = HexMetrics.WorldToOffset(new Vector3(wx, 0f, wz)); int x = o.x, y = o.y;
            bool inBounds = x >= 0 && y >= 0 && x < _heightW && y < _heightH;
            if (!inBounds) { Debug.Log($"[DarkColony][HeightProbe] {label} point=({wx:0.000},{wz:0.000}) offset=({x},{y}) outOfBounds result={GetTerrainHeight(wx, wz):0.000}"); return; }
            int i = y * _heightW + x; Vector3 c = HexMetrics.OffsetToWorld(x, y); LocalCellData cell = s.CellAt(x, y);
            Vector2Int roundTrip = HexMetrics.WorldToOffset(c);
            float dx = wx - c.x, dz = wz - c.z; float ang = Mathf.Atan2(dz, dx) * Mathf.Rad2Deg; float rel = Mathf.Repeat(ang + 30f, 360f); int k = Mathf.Clamp(Mathf.FloorToInt(rel / 60f), 0, 5); int kn = (k + 1) % 6;
            Vector3 b = HexMetrics.Corner(x, y, kn) - c, d = HexMetrics.Corner(x, y, k) - c; float det = b.x * d.z - b.z * d.x;
            float u = Mathf.Abs(det) < 1e-6f ? 0f : (dx * d.z - dz * d.x) / det, v = Mathf.Abs(det) < 1e-6f ? 0f : (b.x * dz - b.z * dx) / det, w = 1f - u - v;
            Debug.Log($"[DarkColony][HeightProbe] {label} point=({wx:0.000},{wz:0.000}) offset=({x},{y}) roundTrip=({roundTrip.x},{roundTrip.y}) center=({c.x:0.000},{c.z:0.000}) terrain={cell.TerrainCode} heightByte={cell.Height} storedCenter={_heightCenter[i]:0.000} storedCorners=[{_heightCorner[i * 6 + 0]:0.000},{_heightCorner[i * 6 + 1]:0.000},{_heightCorner[i * 6 + 2]:0.000},{_heightCorner[i * 6 + 3]:0.000},{_heightCorner[i * 6 + 4]:0.000},{_heightCorner[i * 6 + 5]:0.000}] d=({dx:0.000},{dz:0.000}) ang={ang:0.0} k={k} kn={kn} weights=({w:0.000},{u:0.000},{v:0.000}) det={det:0.000} result={GetTerrainHeight(wx, wz):0.000} centerResult={GetTerrainHeight(c.x, c.z):0.000}");
        }

        private static Color OwnerColor(uint owner, float alpha) { switch (owner) { case 1: return new Color(1f, 0.76f, 0.22f, alpha); case 2: return new Color(0.32f, 0.66f, 1f, alpha); case 3: return new Color(0.95f, 0.32f, 0.26f, alpha); case 4: return new Color(0.38f, 0.82f, 0.42f, alpha); default: return new Color(0.82f, 0.78f, 0.64f, alpha); } }
        private static string FactionName(uint owner) { switch (owner) { case 1: return "Люди"; case 2: return "Дворфы"; case 3: return "Орки"; case 4: return "Фракция 4"; case 0: return "Нейтраль"; default: return "Фракция " + owner; } }

        private void BuildTactical(LocalSnapshot s)
        {
            if (_tacticalRoot == null) return;
            if (_tacticalChunks != null) Destroy(_tacticalChunks.gameObject); var old = _tacticalRoot.Find("TacticalChunks"); if (old != null) Destroy(old.gameObject); foreach (TextMesh t in _provinceLabels) if (t != null) Destroy(t.gameObject); _provinceLabels.Clear(); _tacticalBorderMats.Clear();
            var ownerByProvince = new Dictionary<int, uint>(); foreach (ProvinceData p in s.Provinces) ownerByProvince[(int)p.Id] = p.Owner;
            var chunkRoot = new GameObject("TacticalChunks").transform; chunkRoot.SetParent(_tacticalRoot, false); _tacticalChunks = chunkRoot;
            const int CS = 32;
            for (int cy = 0; cy < s.Height; cy += CS) for (int cx = 0; cx < s.Width; cx += CS)
            {
                var v = new List<Vector3>(); var c = new List<Color>(); var tr = new List<int>(); int x1 = Mathf.Min(s.Width, cx + CS), y1 = Mathf.Min(s.Height, cy + CS);
                for (int y = cy; y < y1; y++) for (int x = cx; x < x1; x++)
                {
                LocalCellData cell = s.Cells[y * s.Width + x]; if (!HexMetrics.IsLand(cell.TerrainCode)) continue; float top = CellTop(x, y) + 0.045f; uint owner = 0; ownerByProvince.TryGetValue(cell.ProvinceId, out owner); Color col = OwnerColor(owner, owner == 0 ? 0.28f : 0.52f);
                    Vector3 cw = HexMetrics.OffsetToWorld(x, y); int b = v.Count; v.Add(new Vector3(cw.x, top, cw.z)); c.Add(col);
                    for (int k = 0; k < 6; k++) { Vector3 p = HexMetrics.Corner(x, y, k); v.Add(new Vector3(p.x, top, p.z)); c.Add(col); }
                    for (int k = 0; k < 6; k++) { tr.Add(b); tr.Add(b + 1 + (k + 1) % 6); tr.Add(b + 1 + k); }
                    bool border = false; Vector2Int ax0 = HexMetrics.OffsetToAxial(x, y); int[] dqx = { 1, 1, 0, -1, -1, 0 }, dqy = { 0, -1, -1, 0, 1, 1 }; for (int k = 0; k < 6; k++) { Vector2Int n = HexMetrics.AxialToOffset(ax0.x + dqx[k], ax0.y + dqy[k]); LocalCellData nc = s.CellAt(n.x, n.y); if (!HexMetrics.IsLand(nc.TerrainCode) || nc.ProvinceId != cell.ProvinceId) { border = true; break; } }
                    if (border) _tacticalBorderMats.Add(Matrix4x4.TRS(new Vector3(cw.x, top + 0.035f, cw.z), Quaternion.identity, new Vector3(1.04f, 1f, 1.04f)));
                }
                if (v.Count == 0) continue; var mesh = new Mesh { name = "TacticalProvince_" + cx + "_" + cy }; mesh.SetVertices(v); mesh.SetColors(c); mesh.SetTriangles(tr, 0); mesh.RecalculateBounds(); var go = new GameObject("TacticalChunk_" + cx + "_" + cy); go.transform.SetParent(chunkRoot, false); go.AddComponent<MeshFilter>().sharedMesh = mesh; var mr = go.AddComponent<MeshRenderer>(); mr.sharedMaterial = _tacticalMat; mr.shadowCastingMode = ShadowCastingMode.Off; mr.receiveShadows = false;
            }
            var centroids = new Dictionary<int, Vector3>(); var counts = new Dictionary<int, int>();
            for (int i = 0; i < s.CellCount; i++) { LocalCellData cell = s.Cells[i]; if (!HexMetrics.IsLand(cell.TerrainCode) || cell.ProvinceId == 0) continue; Vector3 p = HexMetrics.OffsetToWorld(i % s.Width, i / s.Width); if (!centroids.ContainsKey(cell.ProvinceId)) { centroids[cell.ProvinceId] = Vector3.zero; counts[cell.ProvinceId] = 0; } centroids[cell.ProvinceId] += p; counts[cell.ProvinceId]++; }
            Font font = Resources.GetBuiltinResource<Font>("LegacyRuntime.ttf"); if (font == null) font = Resources.GetBuiltinResource<Font>("Arial.ttf");
            foreach (ProvinceData p in s.Provinces) { if (!centroids.ContainsKey((int)p.Id)) continue; Vector3 c = centroids[(int)p.Id] / Mathf.Max(1, counts[(int)p.Id]); var go = new GameObject("ProvinceLabel_" + p.Id); go.transform.SetParent(_tacticalRoot, false); go.transform.localPosition = new Vector3(c.x, 3.4f, c.z); go.transform.localRotation = Quaternion.Euler(56f, -42f, 0f); var tm = go.AddComponent<TextMesh>(); tm.font = font; tm.fontSize = 64; tm.characterSize = 0.092f; tm.anchor = TextAnchor.MiddleCenter; tm.alignment = TextAlignment.Center; tm.color = OwnerColor(p.Owner, 1f); var mr = go.GetComponent<MeshRenderer>(); if (mr != null && tm.font != null) mr.sharedMaterial = tm.font.material; _provinceLabels.Add(tm); }
        }

        private void UpdateTactical(GameBootstrap ctx)
        {
            LocalSnapshot s = ctx.Local; _tacticalBuildingMats.Clear(); _tacticalOreMats.Clear(); _unitPlayerMatrices.Clear(); _unitEnemyMatrices.Clear();
            for (int bi = 0; bi < s.Buildings.Count; bi++) { BuildingData b = s.Buildings[bi]; Vector3 w = HexMetrics.OffsetToWorld(b.CellX, b.CellY); float top = CellTop((int)b.CellX, (int)b.CellY); _tacticalBuildingMats.Add(Matrix4x4.TRS(new Vector3(w.x, top + 0.85f, w.z), Quaternion.Euler(0f, 45f, 0f), new Vector3(1.25f, 1.25f, 1.25f))); }
            for (int di = 0; di < s.Deposits.Count; di++) { DepositData d = s.Deposits[di]; Vector3 w = HexMetrics.OffsetToWorld(d.FirstCellX, d.FirstCellY); float top = CellTop((int)d.FirstCellX, (int)d.FirstCellY); _tacticalOreMats.Add(Matrix4x4.TRS(new Vector3(w.x, top + 0.2f, w.z), Quaternion.identity, new Vector3(1.35f, 1.15f, 1.35f))); }
            for (int i = 0; i < s.Units.Count; i++) { UnitData u = s.Units[i]; Vector3 w; if (s.Width >= 100) { Vector3 bw = HexMetrics.OffsetToWorld(u.CellX, u.CellY); w = new Vector3(bw.x + (u.RenderX - u.CellX) * HexMetrics.Sqrt3, 0f, bw.z + (u.RenderY - u.CellY) * 1.5f); } else { w = HexMetrics.OffsetToWorld(u.CellX, u.CellY); } Matrix4x4 m = Matrix4x4.TRS(new Vector3(w.x, GetTerrainHeight(w.x, w.z) + 0.9f, w.z), Quaternion.identity, new Vector3(1.15f, 1.55f, 1.15f)); if (u.Owner == ctx.playerId) _unitPlayerMatrices.Add(m); else _unitEnemyMatrices.Add(m); }
            DrawInstanced(MeshFactory.HexRing, _tacticalBorderMat, _tacticalBorderMats, false);
            DrawInstanced(MeshFactory.Cube, _accentMat, _tacticalBuildingMats, false);
            DrawInstanced(MeshFactory.Cylinder, _oreMat, _tacticalOreMats, false);
            DrawInstanced(MeshFactory.Cylinder, _unitMat, _unitPlayerMatrices, false); DrawInstanced(MeshFactory.Cylinder, _enemyMat, _unitEnemyMatrices, false);
            for (int i = 0; i < _provinceLabels.Count && i < s.Provinces.Count; i++) { ProvinceData p = s.Provinces[i]; TextMesh tm = _provinceLabels[i]; tm.color = OwnerColor(p.Owner, 1f); int pct = Mathf.RoundToInt(p.ControlProgress * 100f); tm.text = "Провинция " + p.Id + "\n" + FactionName(p.Owner) + "\n" + (p.ContestingFactionId != 0 && p.ControlProgress > 0.001f ? "Захват " : "Удержание ") + pct + "%"; }
        }

        private void BuildWaterChunks(LocalSnapshot s)
        {
            foreach (GameObject go in _waterChunks) if (go != null) Destroy(go); _waterChunks.Clear();
            float margin = 26f; float halfW = s.Width * HexMetrics.Sqrt3 * 0.5f + margin * HexMetrics.Sqrt3, halfD = s.Height * 1.5f * 0.5f + margin * 1.5f;
            float totalW = halfW * 2f, totalD = halfD * 2f; float x0all = _mapCenter.x - halfW, z0all = _mapCenter.z - halfD; float tileW = 32f * HexMetrics.Sqrt3, tileD = 32f * 1.5f; int nx = Mathf.CeilToInt(totalW / tileW), nz = Mathf.CeilToInt(totalD / tileD);
            for (int iz = 0; iz < nz; iz++) for (int ix = 0; ix < nx; ix++)
            {
                float xa = x0all + ix * tileW, xb = Mathf.Min(x0all + (ix + 1) * tileW, x0all + totalW); float za = z0all + iz * tileD, zb = Mathf.Min(z0all + (iz + 1) * tileD, z0all + totalD);
                float ua = (xa - x0all) / totalW, ub = (xb - x0all) / totalW, va = (za - z0all) / totalD, vb = (zb - z0all) / totalD;
                var mesh = new Mesh { name = "Water_" + ix + "_" + iz }; mesh.SetVertices(new List<Vector3> { new Vector3(xa, HexMetrics.WaterLevel, za), new Vector3(xa, HexMetrics.WaterLevel, zb), new Vector3(xb, HexMetrics.WaterLevel, zb), new Vector3(xb, HexMetrics.WaterLevel, za) }); mesh.SetUVs(0, new List<Vector2> { new Vector2(ua, va), new Vector2(ua, vb), new Vector2(ub, vb), new Vector2(ub, va) }); mesh.SetTriangles(new[] { 0, 2, 1, 0, 3, 2 }, 0); mesh.RecalculateBounds();
                var go = new GameObject("WaterChunk_" + ix + "_" + iz); go.transform.SetParent(_waterRoot, false); go.AddComponent<MeshFilter>().sharedMesh = mesh; var mr = go.AddComponent<MeshRenderer>(); mr.sharedMaterial = _waterMat; mr.shadowCastingMode = ShadowCastingMode.Off; mr.receiveShadows = false; _waterChunks.Add(go);
            }
        }

        private void RebuildLand(LocalSnapshot s)
        {
            foreach (GameObject go in _landChunks) if (go != null) Destroy(go); _landChunks.Clear();
            var corners = new Dictionary<long, CornerAccum>();
            int count = s.CellCount;
            for (int i = 0; i < count; i++)
            {
                LocalCellData c = s.Cells[i]; if (!HexMetrics.IsLand(c.TerrainCode)) continue; int x = i % s.Width, y = i / s.Width; float top = HexMetrics.BaseHeight + c.Height * HexMetrics.HeightScale;
                Color col = HexMetrics.TerrainColor(c.TerrainCode, c.Height); float shade = 0.93f + 0.07f * Mathf.Clamp01(c.Height / 5f); Color cc = new Color(col.r * shade, col.g * shade, col.b * shade, 1f);
                for (int k = 0; k < 6; k++)
                {
                    Vector3 p = HexMetrics.Corner(x, y, k); long key = ((long)Mathf.RoundToInt(p.x * 1000f) << 32) ^ (uint)Mathf.RoundToInt(p.z * 1000f);
                    if (!corners.TryGetValue(key, out CornerAccum ca)) { ca = new CornerAccum { x = p.x, z = p.z }; }
                    ca.height += top; ca.r += cc.r; ca.g += cc.g; ca.b += cc.b; ca.count++;
                    corners[key] = ca;
                }
            }
            var cornerPos = new Dictionary<long, Vector3>(); var cornerCol = new Dictionary<long, Color>(); var cornerY = new Dictionary<long, float>();
            foreach (var kv in corners) { CornerAccum ca = kv.Value; float inv = 1f / Mathf.Max(1, ca.count); cornerY[kv.Key] = ca.height * inv + 0.012f; cornerPos[kv.Key] = new Vector3(ca.x, cornerY[kv.Key], ca.z); cornerCol[kv.Key] = new Color(ca.r * inv, ca.g * inv, ca.b * inv, 1f); }
            const int CS = 32; int chunks = 0, vertsTotal = 0;
            _heightW = s.Width; _heightH = s.Height; _heightCenter = new float[s.CellCount]; _heightCorner = new float[s.CellCount * 6];
            for (int hi = 0; hi < _heightCenter.Length; hi++) { _heightCenter[hi] = float.NaN; } for (int hi = 0; hi < _heightCorner.Length; hi++) { _heightCorner[hi] = float.NaN; }
            for (int cy = 0; cy < s.Height; cy += CS) for (int cx = 0; cx < s.Width; cx += CS)
            {
                var vertices = new List<Vector3>(); var colors = new List<Color>(); var uvs = new List<Vector2>(); var triangles = new List<int>();
                int x1 = Mathf.Min(s.Width, cx + CS), y1 = Mathf.Min(s.Height, cy + CS);
                for (int y = cy; y < y1; y++) for (int x = cx; x < x1; x++)
                {
                    int i = y * s.Width + x; LocalCellData c = s.Cells[i]; if (!HexMetrics.IsLand(c.TerrainCode)) continue;
                    Vector3 cw = HexMetrics.OffsetToWorld(x, y); float cySum = 0f; Color acc = new Color(0f, 0f, 0f, 1f);
                    int center = vertices.Count; vertices.Add(cw); colors.Add(Color.white); uvs.Add(new Vector2(cw.x * 0.24f, cw.z * 0.24f));
                    float[] cys = new float[6];
                    for (int k = 0; k < 6; k++) { Vector3 p = HexMetrics.Corner(x, y, k); long key = ((long)Mathf.RoundToInt(p.x * 1000f) << 32) ^ (uint)Mathf.RoundToInt(p.z * 1000f); cys[k] = cornerY[key]; cySum += cornerY[key]; acc += cornerCol[key]; Vector3 cp = cornerPos[key]; vertices.Add(cp); colors.Add(cornerCol[key]); uvs.Add(new Vector2(cp.x * 0.24f, cp.z * 0.24f)); }
                    // Blend the cell centre into its corner vertices; chunks share identical corner averages so edges stay tight.
                    float centerY = cySum / 6f + 0.012f; Color smooth = acc * (1f / 6f); vertices[center] = new Vector3(cw.x, centerY, cw.z); colors[center] = smooth;
                    _heightCenter[i] = centerY; for (int k = 0; k < 6; k++) _heightCorner[i * 6 + k] = cys[k];
                    int b = center + 1; for (int k = 0; k < 6; k++) { triangles.Add(center); triangles.Add(b + (k + 1) % 6); triangles.Add(b + k); }
                }
                if (vertices.Count == 0) continue;
                var mesh = new Mesh { name = "SmoothLand_" + cx + "_" + cy, indexFormat = vertices.Count > 65000 ? IndexFormat.UInt32 : IndexFormat.UInt16 };
                var upNormals = new List<Vector3>(vertices.Count); for (int ni = 0; ni < vertices.Count; ni++) upNormals.Add(Vector3.up);
                mesh.SetVertices(vertices); mesh.SetColors(colors); mesh.SetUVs(0, uvs); mesh.SetNormals(upNormals); mesh.SetTriangles(triangles, 0); mesh.RecalculateBounds();
                var go = new GameObject("SmoothLand_" + cx + "_" + cy); go.transform.SetParent(_landRoot, false); go.AddComponent<MeshFilter>().sharedMesh = mesh; var mr = go.AddComponent<MeshRenderer>(); mr.sharedMaterial = _landMat; mr.shadowCastingMode = ShadowCastingMode.Off; mr.receiveShadows = true; go.AddComponent<MeshCollider>().sharedMesh = mesh; _landChunks.Add(go); chunks++; vertsTotal += vertices.Count;
            }
            if (_ctx != null && _builtSector == -999) Debug.Log($"[DarkColony] Chunked land rebuilt: chunks={chunks} vertices={vertsTotal}");
        }
        private struct CornerAccum { public float x, z, height, r, g, b; public int count; }

        private float CellTop(int x, int y)
        {
            Vector3 cw = HexMetrics.OffsetToWorld(x, y); return GetTerrainHeight(cw.x, cw.z);
        }

        /// <summary>Exact height of the rendered terrain sheet at local-world (x,z): barycentric interpolation
        /// inside the same center+corner triangle that RebuildLand generated. Used by every object and by picking.</summary>
        public float GetTerrainHeight(float wx, float wz)
        {
            if (_heightCenter == null || _heightW <= 0 || _heightH <= 0) return HexMetrics.BaseHeight;
            Vector2Int o = HexMetrics.WorldToOffset(new Vector3(wx, 0f, wz)); int x = o.x, y = o.y;
            if (x < 0 || y < 0 || x >= _heightW || y >= _heightH) return HexMetrics.WaterLevel;
            int i = y * _heightW + x; float cy = _heightCenter[i]; if (float.IsNaN(cy)) return HexMetrics.WaterLevel;
            Vector3 c = HexMetrics.OffsetToWorld(x, y); float dx = wx - c.x, dz = wz - c.z;
            float ang = Mathf.Atan2(dz, dx) * Mathf.Rad2Deg; float rel = Mathf.Repeat(ang + 30f, 360f); int k = Mathf.Clamp(Mathf.FloorToInt(rel / 60f), 0, 5); int kn = (k + 1) % 6;
            Vector3 b = HexMetrics.Corner(x, y, kn) - c, d = HexMetrics.Corner(x, y, k) - c; float det = b.x * d.z - b.z * d.x; if (Mathf.Abs(det) < 1e-6f) return cy;
            float u = (dx * d.z - dz * d.x) / det, v = (b.x * dz - b.z * dx) / det; float w = 1f - u - v;
            return w * cy + u * _heightCorner[i * 6 + kn] + v * _heightCorner[i * 6 + k];
        }
        private Vector3 CellWorld(Vector3 worldXZ, int x, int y) { worldXZ.y = CellTop(x, y) + 0.025f; return worldXZ; }

        private void UpdateFog(LocalSnapshot s, float alpha)
        {
            // Whole continent is visible from the start; no old dark cloud discs hiding provinces.
            if (_fogLowGo != null) _fogLowGo.SetActive(false); if (_fogHighGo != null) _fogHighGo.SetActive(false);
        }
        private void ApplyFogLayer(GameObject go, MeshRenderer mr, Material mat, Vector3 pos, Vector3 scale, Vector3 center, float width, float depth, float opacity, float layerOffset)
        {
            go.transform.position = pos; go.transform.localScale = scale;
            if (mat == null) return; mat.SetTexture("_FogMaskTex", _fogMask); mat.SetFloat("_UseMask", 1f); mat.SetFloat("_Opacity", opacity); mat.SetFloat("_LayerOffset", layerOffset);
            float ws = HexMetrics.OuterRadius; float ww = width * ws, dd = depth * ws; float cx = center.x * ws, cz = center.z * ws;
            mat.SetColor("_Color", new Color(0.07f, 0.10f, 0.17f)); mat.SetColor("_ScatterColor", new Color(0.29f, 0.37f, 0.53f)); mat.SetVector("_WorldMin", new Vector4(cx - ww * 0.5f, cz - dd * 0.5f, 0f, 0f)); mat.SetVector("_WorldSize", new Vector4(ww, dd, 1f / Mathf.Max(0.01f, ww), 1f / Mathf.Max(0.01f, dd)));
        }

        private void BuildStaticPropMatrices(LocalSnapshot s)
        {
            _treeMatrices.Clear(); _treeRoundMatrices.Clear(); _rockMatrices.Clear(); _cliffMatrices.Clear(); _oreMatrices.Clear(); _oreRingMatrices.Clear();
            for (int i = 0; i < s.CellCount; i++)
            {
                LocalCellData c = s.Cells[i]; int x = i % s.Width, y = i / s.Width; Vector3 cw = HexMetrics.OffsetToWorld(x, y); float top = CellTop(x, y); string res = s.ResourceName(c.ResourceCode);
                if (c.TerrainCode == 3 && c.Amount > 0f)
                {
                    int trees = 3 + Mathf.FloorToInt(Hash01(x, y, 3) * 3f);
                    for (int t = 0; t < trees; t++)
                    {
                        float a = Hash01(x, y, 10 + t) * Mathf.PI * 2f, r = 0.12f + Hash01(x, y, 20 + t) * 0.48f; float sx = 0.62f + Hash01(x, y, 30 + t) * 0.36f, sy = 0.78f + Hash01(x, y, 40 + t) * 0.55f;
                        float px = cw.x + Mathf.Cos(a) * r, pz = cw.z + Mathf.Sin(a) * r; bool pine = Hash01(x, y, 50 + t) > 0.48f; Mesh treeMesh = pine ? MeshFactory.TreePine : MeshFactory.TreeRound;
                        float py = GetTerrainHeight(px, pz) - treeMesh.bounds.min.y * sy;
                        var list = pine ? _treeMatrices : _treeRoundMatrices; list.Add(Matrix4x4.TRS(new Vector3(px, py, pz), Quaternion.Euler(0f, Hash01(x, y, 55 + t) * 360f, 0f), new Vector3(sx, sy, sx)));
                    }
                }
                if (c.TerrainCode == 6 || c.TerrainCode == 7)
                {
                    for (int k = 0; k < 2; k++) { float a = Hash01(x, y, 60 + k) * 6.283f, r = Hash01(x, y, 70 + k) * 0.30f; float sx = 0.62f + Hash01(x, y, 80 + k) * 0.42f, sy = 0.72f + Hash01(x, y, 90 + k) * 0.55f; float px = cw.x + Mathf.Cos(a) * r, pz = cw.z + Mathf.Sin(a) * r; float py = GetTerrainHeight(px, pz) - MeshFactory.MountainSpire.bounds.min.y * sy; _cliffMatrices.Add(Matrix4x4.TRS(new Vector3(px, py, pz), Quaternion.Euler(0f, Hash01(x, y, 101) * 360f, 0f), new Vector3(sx, sy, sx))); }
                }
                if (c.SurfaceStone)
                {
                    for (int k = 0; k < 2; k++) { float a = Hash01(x, y, 110 + k) * 6.283f, r = 0.16f + Hash01(x, y, 120 + k) * 0.36f; float sx = 0.22f + Hash01(x, y, 130 + k) * 0.26f, sy = sx * 0.8f; float px = cw.x + Mathf.Cos(a) * r, pz = cw.z + Mathf.Sin(a) * r; float py = GetTerrainHeight(px, pz) - MeshFactory.Sphere.bounds.min.y * sy; _rockMatrices.Add(Matrix4x4.TRS(new Vector3(px, py, pz), Quaternion.Euler(0f, a * 57.3f, 0f), new Vector3(sx * 1.2f, sy, sx))); }
                }
                if (c.DepositId > 0 && !c.SurfaceStone)
                {
                    float sy = 0.72f + Hash01(x, y, 181) * 0.35f; Vector3 p = new Vector3(cw.x, top - MeshFactory.OreVein.bounds.min.y * sy, cw.z); _oreMatrices.Add(Matrix4x4.TRS(p, Quaternion.Euler(0f, Hash01(x, y, 180) * 360f, 0f), new Vector3(0.78f, sy, 0.78f)));
                    _oreRingMatrices.Add(Matrix4x4.TRS(new Vector3(cw.x, top + 0.055f, cw.z), Quaternion.identity, Vector3.one * 0.73f));
                }
            }
        }
        private void DrawStaticProps(LocalSnapshot s)
        {
            DrawInstanced(MeshFactory.TreePine, _treeMat, _treeMatrices, true); DrawInstanced(MeshFactory.TreeRound, _treeMat, _treeRoundMatrices, true); DrawInstanced(MeshFactory.Sphere, _rockMat, _rockMatrices, true); DrawInstanced(MeshFactory.MountainSpire, _cliffMat, _cliffMatrices, true); DrawInstanced(MeshFactory.OreVein, _oreMat, _oreMatrices, false);
        }

        private void UpdateBuildings(GameBootstrap ctx)
        {
            for (int i = 0; i < 17; i++) _buildingBodies[i].Clear(); _accentBoxes.Clear(); _accentCylinders.Clear(); _accentCones.Clear(); _planBodies.Clear(); _planRoofs.Clear(); _planRings.Clear();
            for (int i = 0; i < _partBuckets.Count; i++) _partBuckets[i].matrices.Clear();
            LocalSnapshot s = ctx.Local;
            void Part(Mesh mesh, Material material, Vector3 o, float x, float y, float z, float sx, float sy, float sz, float yaw = 0f, bool shadows = true) { AddPart(mesh, material, o + new Vector3(x, y, z), Quaternion.Euler(0f, yaw, 0f), new Vector3(sx, sy, sz), shadows); }
            void Glow(Vector3 o, float x, float y, float z, float sx, float sy, float sz, float yaw = 0f) { AddPart(MeshFactory.Cube, _windowMat, o + new Vector3(x, y, z), Quaternion.Euler(0f, yaw, 0f), new Vector3(sx, sy, sz), false); }
            void Roof(Vector3 o, float y, float sx, float sy, float sz, bool warm = false) { AddPart(MeshFactory.RoofPitched, warm ? _roofWarmMat : _roofMat, o + new Vector3(0f, y, 0f), Quaternion.identity, new Vector3(sx, sy, sz)); }
            for (int bi = 0; bi < s.Buildings.Count; bi++)
            {
                BuildingData b = s.Buildings[bi]; int codeIdx = Mathf.Clamp(b.Code - 1, 0, 16); string typeId = BuildingTypeFor(ctx, b.Code); int fp = Mathf.Max(1, (int)b.Footprint); List<Vector2Int> cells = HexMetrics.FootprintCellsBySize(fp, (int)b.CellX, (int)b.CellY, b.RotationStep);
                Vector3 centroid = Vector3.zero; float topSum = 0f, minTop = float.MaxValue; foreach (Vector2Int p in cells) { Vector3 ww = HexMetrics.OffsetToWorld(p.x, p.y); centroid += ww; float gy = CellTop(p.x, p.y); topSum += gy; minTop = Mathf.Min(minTop, gy); } centroid /= Mathf.Max(1, cells.Count); float top = minTop; float width = 0.88f + 0.2f * Mathf.Sqrt(fp); float height = BuildingHeight(b.Code, fp, typeId);
                float bodyH = BuildingBodyHeight(typeId, height);
                if (!b.Complete)
                {
                    // A queued construction site stays visible as a cool-blue translucent blueprint with per-cell footprint and progress bar.
                    float planH = Mathf.Max(0.44f, bodyH * 0.52f), planW = Mathf.Max(0.75f, width * (0.90f + 0.05f * fp));
                    _planBodies.Add(Matrix4x4.TRS(new Vector3(centroid.x, top + planH * 0.5f + 0.045f, centroid.z), Quaternion.identity, new Vector3(planW, planH, planW)));
                    _planRoofs.Add(Matrix4x4.TRS(new Vector3(centroid.x, top + planH + 0.06f, centroid.z), Quaternion.identity, new Vector3(planW * 1.13f, planH * 0.46f, planW * 1.13f)));
                    foreach (Vector2Int p in cells) { Vector3 ww = HexMetrics.OffsetToWorld(p.x, p.y); _planRings.Add(Matrix4x4.TRS(new Vector3(ww.x, CellTop(p.x, p.y) + 0.08f, ww.z), Quaternion.identity, Vector3.one)); }
                    _barBatch.Add(new Vector3(centroid.x, top + planH + 0.62f, centroid.z), Mathf.Clamp(1.10f + 0.16f * fp, 1.25f, 2.6f), 0.16f, WorldBarBatch.Percent(b.WorkPercent, 1f), new Color(0.95f, 0.78f, 0.42f, 1f));
                    continue;
                }
                if (!_buildingAuditLogged)
                {
                    _buildingAuditLogged = true; float minGround = float.MaxValue, maxGround = float.MinValue;
                    foreach (Vector2Int p in cells)
                    {
                        Vector3 cw = HexMetrics.OffsetToWorld(p.x, p.y); float g = GetTerrainHeight(cw.x, cw.z); minGround = Mathf.Min(minGround, g); maxGround = Mathf.Max(maxGround, g);
                        for (int k = 0; k < 6; k++) { Vector3 corner = HexMetrics.Corner(p.x, p.y, k); g = GetTerrainHeight(corner.x, corner.z); minGround = Mathf.Min(minGround, g); maxGround = Mathf.Max(maxGround, g); }
                    }
                    float terrainAtCentroid = GetTerrainHeight(centroid.x, centroid.z), wallBottom = top + 0.025f, foundationBottom = top - 0.59f;
                    Debug.Log($"[DarkColony][GroundAudit] building type={typeId} anchor={b.CellX},{b.CellY} cells={cells.Count} minCenterTop={top:0.000} centroidTerrainY={terrainAtCentroid:0.000} footprintGround=[{minGround:0.000},{maxGround:0.000}] wallBottomY={wallBottom:0.000} wallGapAtCentroid={wallBottom - terrainAtCentroid:0.000} foundationBottomY={foundationBottom:0.000} coversSlope={foundationBottom <= minGround + 0.0001f}");
                }
                Vector3 pos = new Vector3(centroid.x, top + bodyH * 0.5f + 0.025f, centroid.z); _buildingBodies[codeIdx].Add(Matrix4x4.TRS(pos, Quaternion.identity, new Vector3(width, bodyH, width)));
                Vector3 bc = new Vector3(centroid.x, top, centroid.z);
                float w = width, bh = bodyH, roofY = bh + 0.02f, frontZ = w * 0.5f;
                // Skirt/foundation extends downward below the lowest terrain corner so no wall hangs over a slope.
                AddPart(MeshFactory.Cube, _stoneMat, bc + new Vector3(0f, -0.28f, 0f), Quaternion.identity, new Vector3(w * 1.06f, 0.62f, w * 1.06f));
                switch (typeId)
                {
                    case "cookhouse":
                    {
                        // Low cookhouse: gable roof, stout stone chimney, cloth awning on timber posts and a hanging pot.
                        Roof(bc, roofY, w * 1.18f, 0.48f, w * 1.14f, true);
                        Part(MeshFactory.Chimney, _stoneMat, bc, -w * 0.30f, 0f, -w * 0.16f, 0.36f, 0.62f, 0.36f);
                        Part(MeshFactory.RoofPitched, _clothMat, bc, 0f, 0.58f, w * 0.60f, w * 0.74f, 0.16f, 0.40f);
                        Part(MeshFactory.Cube, _woodMat, bc, -w * 0.30f, 0.33f, w * 0.76f, 0.06f, 0.66f, 0.06f);
                        Part(MeshFactory.Cube, _woodMat, bc, w * 0.30f, 0.33f, w * 0.76f, 0.06f, 0.66f, 0.06f);
                        Part(MeshFactory.Cube, _cavityMat, bc, 0f, 0.24f, frontZ + 0.012f, 0.26f, 0.42f, 0.07f, 0f, false);
                        Glow(bc, -w * 0.33f, 0.38f, frontZ + 0.02f, 0.16f, 0.20f, 0.05f);
                        Glow(bc, w * 0.33f, 0.38f, frontZ + 0.02f, 0.16f, 0.20f, 0.05f);
                        _accentCylinders.Add(Matrix4x4.TRS(bc + new Vector3(w * 0.16f, 0.10f, w * 0.64f), Quaternion.identity, new Vector3(0.24f, 0.26f, 0.24f)));
                        break;
                    }
                    case "exchange":
                    {
                        // Open trading post: four posts, crimson pyramid canopy, gold counter goods and a hanging coin sign.
                        for (int sx = -1; sx <= 1; sx += 2) for (int sz = -1; sz <= 1; sz += 2) Part(MeshFactory.Cube, _woodMat, bc, sx * w * 0.56f, 0.64f, sz * w * 0.44f, 0.09f, 1.28f, 0.09f);
                        Part(MeshFactory.RoofPyramid, _clothMat, bc, 0f, 1.26f, 0f, w * 1.38f, 0.64f, w * 1.22f);
                        Part(MeshFactory.Cube, _woodMat, bc, 0f, 0.36f, w * 0.50f, w * 0.84f, 0.12f, 0.26f);
                        Part(MeshFactory.Cube, _accentMat, bc, 0f, 1.28f, w * 0.60f, w * 0.98f, 0.05f, 0.05f, 0f, false);
                        Part(MeshFactory.Cube, _woodMat, bc, 0f, 1.15f, w * 0.62f, 0.04f, 0.28f, 0.04f);
                        _accentCylinders.Add(Matrix4x4.TRS(bc + new Vector3(0f, 1.00f, w * 0.62f), Quaternion.Euler(90f, 0f, 0f), new Vector3(0.26f, 0.07f, 0.26f)));
                        Part(MeshFactory.Cube, _accentMat, bc, -w * 0.26f, 0.47f, w * 0.56f, 0.22f, 0.12f, 0.14f, 0f, false);
                        Part(MeshFactory.Cube, _accentMat, bc, w * 0.24f, 0.45f, w * 0.56f, 0.16f, 0.09f, 0.18f, 0f, false);
                        Glow(bc, -w * 0.30f, 1.08f, w * 0.44f, 0.10f, 0.14f, 0.06f);
                        Glow(bc, w * 0.30f, 1.08f, w * 0.44f, 0.10f, 0.14f, 0.06f);
                        break;
                    }
                    case "farm":
                    {
                        // Barn with a round silo, fenced furrowed field and crop rows in front.
                        Roof(bc, roofY, w * 1.06f, 0.40f, w * 0.95f, true);
                        Part(MeshFactory.Cylinder, _stoneMat, bc, w * 0.42f, 0f, -w * 0.30f, 0.38f, 0.96f, 0.38f);
                        Part(MeshFactory.RoofPyramid, _roofWarmMat, bc, w * 0.42f, 0.95f, -w * 0.30f, 0.50f, 0.34f, 0.50f);
                        for (int r = 0; r < 3; r++) Part(MeshFactory.Cube, _cropMat, bc, (-0.34f + r * 0.24f) * w, 0.075f, w * 0.78f, 0.12f, 0.13f, w * 0.62f);
                        for (int sx = -1; sx <= 1; sx += 2)
                        {
                            Part(MeshFactory.Cube, _woodMat, bc, sx * w * 0.56f, 0.18f, w * 0.66f, 0.05f, 0.36f, 0.05f);
                            Part(MeshFactory.Cube, _woodMat, bc, sx * w * 0.56f, 0.18f, w * 0.98f, 0.05f, 0.36f, 0.05f);
                            Part(MeshFactory.Cube, _woodMat, bc, sx * w * 0.56f, 0.25f, w * 0.82f, 0.045f, 0.055f, w * 0.36f);
                        }
                        Part(MeshFactory.Cube, _cavityMat, bc, 0f, 0.19f, frontZ + 0.012f, 0.30f, 0.28f, 0.07f, 0f, false);
                        Glow(bc, w * 0.33f, 0.24f, frontZ + 0.02f, 0.14f, 0.14f, 0.05f);
                        break;
                    }
                    case "greenhouse":
                    {
                        // Glasshouse: barrel-vaulted glass roof with brass ribs, ridge bar and finials on stone corner posts.
                        Part(MeshFactory.RoofArched, _glassMat, bc, 0f, roofY, 0f, w * 1.02f, 0.58f, w * 1.0f);
                        for (int r = -1; r <= 1; r++) Part(MeshFactory.RoofArched, _accentMat, bc, r * w * 0.36f, roofY, 0f, 0.055f, 0.60f, w * 1.035f, 0f, false);
                        Part(MeshFactory.Cube, _accentMat, bc, 0f, roofY + 0.585f, 0f, w * 1.04f, 0.05f, 0.06f, 0f, false);
                        for (int sx = -1; sx <= 1; sx += 2) Part(MeshFactory.Sphere, _accentMat, bc, sx * w * 0.48f, roofY + 0.60f, 0f, 0.16f, 0.16f, 0.16f, 0f, false);
                        for (int sx = -1; sx <= 1; sx += 2) Part(MeshFactory.Cube, _stoneMat, bc, sx * w * 0.48f, 0.29f, frontZ - 0.10f, 0.14f, 0.58f, 0.26f);
                        for (int sx = -1; sx <= 1; sx += 2) Part(MeshFactory.Cube, _cropMat, bc, sx * w * 0.26f, 0.10f, w * 0.60f, 0.34f, 0.18f, 0.18f);
                        for (int sx = -1; sx <= 1; sx += 2) Glow(bc, sx * (frontZ + 0.02f), 0.36f, 0f, 0.20f, 0.22f, 0.05f, 90f);
                        break;
                    }
                    case "house":
                    {
                        // Hip-roofed cottage with a slim chimney, warm windows, door and stone step.
                        Part(MeshFactory.RoofPyramid, _roofWarmMat, bc, 0f, roofY, 0f, w * 1.24f, 0.52f, w * 1.24f);
                        Part(MeshFactory.Chimney, _stoneMat, bc, w * 0.26f, 0f, -w * 0.18f, 0.30f, 0.54f, 0.30f);
                        Part(MeshFactory.Cube, _woodMat, bc, 0f, 0.46f, frontZ + 0.03f, 0.36f, 0.06f, 0.08f);
                        Part(MeshFactory.Cube, _cavityMat, bc, 0f, 0.24f, frontZ + 0.012f, 0.26f, 0.40f, 0.07f, 0f, false);
                        Part(MeshFactory.Cube, _stoneMat, bc, 0f, 0.04f, w * 0.58f, 0.42f, 0.08f, 0.18f);
                        Glow(bc, -w * 0.32f, 0.34f, frontZ + 0.02f, 0.15f, 0.18f, 0.05f);
                        Glow(bc, w * 0.32f, 0.34f, frontZ + 0.02f, 0.15f, 0.18f, 0.05f);
                        break;
                    }
                    case "hunter_hut":
                    {
                        // Hide teepee over a low log drum, bronze antlers and a small camp fire.
                        Part(MeshFactory.Tent, _clothMat, bc, 0f, bh - 0.02f, 0f, w * 0.84f, 0.74f, w * 0.84f);
                        Part(MeshFactory.Cube, _cavityMat, bc, 0f, 0.17f, frontZ + 0.012f, 0.25f, 0.28f, 0.07f, 0f, false);
                        for (int sgn = -1; sgn <= 1; sgn += 2)
                        {
                            AddPart(MeshFactory.Cone, _woodMat, bc + new Vector3(sgn * w * 0.28f, bh + 0.82f, 0f), Quaternion.Euler(0f, 0f, -sgn * 30f), new Vector3(0.11f, 0.56f, 0.11f));
                            AddPart(MeshFactory.Cone, _woodMat, bc + new Vector3(sgn * w * 0.44f, bh + 1.06f, 0f), Quaternion.Euler(0f, 0f, -sgn * 58f), new Vector3(0.085f, 0.34f, 0.085f));
                        }
                        Part(MeshFactory.Sphere, _stoneMat, bc, w * 0.56f, 0.05f, w * 0.58f, 0.16f, 0.14f, 0.16f);
                        Part(MeshFactory.Sphere, _stoneMat, bc, w * 0.74f, 0.05f, w * 0.50f, 0.14f, 0.12f, 0.14f);
                        _accentCones.Add(Matrix4x4.TRS(bc + new Vector3(w * 0.64f, 0.10f, w * 0.56f), Quaternion.identity, new Vector3(0.16f, 0.30f, 0.16f)));
                        break;
                    }
                    case "kiln":
                    {
                        // Stand-alone beehive kiln on a low plinth with a glowing mouth, brass collar and firewood.
                        Part(MeshFactory.Kiln, _brickMat, bc, 0f, 0.22f, 0f, w * 0.68f, 0.92f, w * 0.68f);
                        Part(MeshFactory.Cube, _cavityMat, bc, 0f, 0.40f, w * 0.69f, 0.40f, 0.40f, 0.10f, 0f, false);
                        Glow(bc, 0f, 0.38f, w * 0.73f, 0.28f, 0.28f, 0.06f);
                        Part(MeshFactory.Cube, _stoneMat, bc, 0f, 0.05f, w * 0.72f, 0.56f, 0.10f, 0.22f);
                        _accentCylinders.Add(Matrix4x4.TRS(bc + new Vector3(0f, 1.86f, 0f), Quaternion.identity, new Vector3(0.44f, 0.08f, 0.44f)));
                        AddPart(MeshFactory.Cylinder, _woodMat, bc + new Vector3(-w * 0.50f, 0.10f, w * 0.04f), Quaternion.Euler(0f, 0f, 90f), new Vector3(0.15f, 0.45f, 0.15f));
                        AddPart(MeshFactory.Cylinder, _woodMat, bc + new Vector3(-w * 0.50f, 0.10f, w * 0.28f), Quaternion.Euler(0f, 0f, 90f), new Vector3(0.15f, 0.45f, 0.15f));
                        AddPart(MeshFactory.Cylinder, _woodMat, bc + new Vector3(-w * 0.50f, 0.24f, w * 0.16f), Quaternion.Euler(0f, 0f, 90f), new Vector3(0.14f, 0.42f, 0.14f));
                        break;
                    }
                    case "mine":
                    {
                        // Graphite rock mound: timber portal, black adit, rail spurs, boulders and gold ore nuggets.
                        Part(MeshFactory.MineEntrance, _woodMat, bc, 0f, 0f, w * 0.40f, 0.86f, 0.74f, 0.86f);
                        Part(MeshFactory.Cube, _cavityMat, bc, 0f, 0.29f, frontZ + 0.016f, 0.52f, 0.56f, 0.08f, 0f, false);
                        Part(MeshFactory.Sphere, _stoneMat, bc, -w * 0.60f, 0.28f, -w * 0.08f, 0.56f, 0.52f, 0.56f);
                        Part(MeshFactory.Sphere, _stoneMat, bc, w * 0.58f, 0.22f, w * 0.10f, 0.46f, 0.42f, 0.46f);
                        Part(MeshFactory.Sphere, _stoneMat, bc, w * 0.42f, 0.21f, -w * 0.28f, 0.40f, 0.38f, 0.40f);
                        Part(MeshFactory.Cube, _woodMat, bc, -0.17f, 0.035f, w * 0.90f, 0.06f, 0.06f, w * 0.70f);
                        Part(MeshFactory.Cube, _woodMat, bc, 0.17f, 0.035f, w * 0.90f, 0.06f, 0.06f, w * 0.70f);
                        Part(MeshFactory.Cylinder, _metalMat, bc, 0f, 0.04f, w * 0.80f, 0.30f, 0.26f, 0.30f);
                        _accentCones.Add(Matrix4x4.TRS(bc + new Vector3(0f, 0.30f, w * 0.80f), Quaternion.identity, new Vector3(0.20f, 0.24f, 0.20f)));
                        _accentCones.Add(Matrix4x4.TRS(bc + new Vector3(w * 0.60f, 0.40f, w * 0.06f), Quaternion.identity, new Vector3(0.20f, 0.30f, 0.20f)));
                        _accentCones.Add(Matrix4x4.TRS(bc + new Vector3(-w * 0.58f, 0.48f, -w * 0.06f), Quaternion.identity, new Vector3(0.16f, 0.24f, 0.16f)));
                        _accentCones.Add(Matrix4x4.TRS(bc + new Vector3(w * 0.40f, 0.42f, -w * 0.24f), Quaternion.identity, new Vector3(0.13f, 0.20f, 0.13f)));
                        break;
                    }
                    case "pottery":
                    {
                        // Potter's workshop: gable roof, a side beehive kiln with glowing mouth, clay jars and a glaze pot.
                        Roof(bc, roofY, w * 1.14f, 0.44f, w * 1.02f, true);
                        Part(MeshFactory.Kiln, _brickMat, bc, w * 0.62f, 0f, w * 0.60f, w * 0.40f, 0.62f, w * 0.40f);
                        Part(MeshFactory.Cylinder, _clayMat, bc, -w * 0.38f, 0f, w * 0.66f, 0.28f, 0.36f, 0.28f);
                        Part(MeshFactory.Cylinder, _clayMat, bc, -w * 0.17f, 0f, w * 0.74f, 0.22f, 0.28f, 0.22f);
                        Part(MeshFactory.Cylinder, _clayMat, bc, -w * 0.54f, 0f, w * 0.56f, 0.20f, 0.24f, 0.20f);
                        Part(MeshFactory.Cone, _clayMat, bc, -w * 0.38f, 0.36f, w * 0.66f, 0.16f, 0.12f, 0.16f);
                        Part(MeshFactory.Cube, _cavityMat, bc, -w * 0.08f, 0.24f, frontZ + 0.012f, 0.26f, 0.40f, 0.07f, 0f, false);
                        Glow(bc, w * 0.62f, 0.22f, w * 0.96f, 0.20f, 0.22f, 0.05f);
                        Glow(bc, -w * 0.34f, 0.38f, frontZ + 0.02f, 0.15f, 0.17f, 0.05f);
                        break;
                    }
                    case "research_center":
                    {
                        // Observatory: buttressed slate-blue hall, gold cornice, keep tower, metal dome, spire and telescope.
                        for (int sx = -1; sx <= 1; sx += 2) for (int sz = -1; sz <= 1; sz += 2) Part(MeshFactory.Cube, _stoneMat, bc, sx * w * 0.47f, (bh + 0.06f) * 0.5f, sz * w * 0.47f, 0.15f, bh + 0.06f, 0.15f);
                        Part(MeshFactory.Cube, _stoneMat, bc, 0f, bh + 0.01f, 0f, w * 1.03f, 0.06f, w * 1.03f);
                        for (int sx = -1; sx <= 1; sx += 2)
                        {
                            Part(MeshFactory.Cube, _accentMat, bc, 0f, bh + 0.05f, sx * w * 0.50f, w * 1.07f, 0.04f, 0.06f, 0f, false);
                            Part(MeshFactory.Cube, _accentMat, bc, sx * w * 0.50f, bh + 0.05f, 0f, 0.06f, 0.04f, w * 1.07f, 0f, false);
                        }
                        Part(MeshFactory.Cube, _stoneMat, bc, 0f, 0.05f, w * 0.56f, w * 0.58f, 0.10f, 0.20f);
                        Part(MeshFactory.Tower, _stoneMat, bc, 0f, bh + 0.02f, 0f, 0.58f, 0.60f, 0.58f);
                        float observatoryTop = bh + 0.02f + 2.32f * 0.60f;
                        Part(MeshFactory.Sphere, _metalMat, bc, 0f, observatoryTop - 0.02f, 0f, 0.62f, 0.58f, 0.62f);
                        Part(MeshFactory.Cone, _accentMat, bc, 0f, observatoryTop + 0.22f, 0f, 0.10f, 0.30f, 0.10f, 0f, false);
                        AddPart(MeshFactory.Cylinder, _metalMat, bc + new Vector3(0.25f, bh + 1.32f, 0.20f), Quaternion.Euler(58f, 30f, 0f), new Vector3(0.13f, 0.62f, 0.13f));
                        _accentCylinders.Add(Matrix4x4.TRS(bc + new Vector3(0.24f, bh + 1.31f, 0.19f), Quaternion.Euler(58f, 30f, 0f), new Vector3(0.17f, 0.08f, 0.17f)));
                        Glow(bc, -w * 0.29f, 0.50f, frontZ + 0.02f, 0.16f, 0.26f, 0.05f);
                        Glow(bc, w * 0.29f, 0.50f, frontZ + 0.02f, 0.16f, 0.26f, 0.05f);
                        Glow(bc, frontZ + 0.02f, 0.50f, 0f, 0.16f, 0.26f, 0.05f, 90f);
                        Glow(bc, -frontZ - 0.02f, 0.50f, 0f, 0.16f, 0.26f, 0.05f, 90f);
                        Part(MeshFactory.Cube, _cavityMat, bc, 0f, 0.28f, frontZ + 0.014f, 0.32f, 0.50f, 0.08f, 0f, false);
                        Part(MeshFactory.Cube, _woodMat, bc, 0f, 0.55f, frontZ + 0.04f, 0.44f, 0.06f, 0.10f);
                        break;
                    }
                    case "sawmill":
                    {
                        // Sawmill: slate gable roof, chimney, a big steel saw disc on a timber stand and a stack of logs.
                        Roof(bc, roofY, w * 1.16f, 0.46f, w * 1.10f);
                        Part(MeshFactory.Chimney, _stoneMat, bc, -w * 0.34f, 0f, -w * 0.20f, 0.30f, 0.64f, 0.30f);
                        Part(MeshFactory.Cube, _woodMat, bc, w * 0.40f, 0.44f, w * 0.56f, 0.10f, 0.86f, 0.10f);
                        AddPart(MeshFactory.Cylinder, _metalMat, bc + new Vector3(w * 0.40f, 0.46f, w * 0.64f), Quaternion.Euler(90f, 0f, 0f), new Vector3(0.58f, 0.07f, 0.58f));
                        AddPart(MeshFactory.Cylinder, _accentMat, bc + new Vector3(w * 0.40f, 0.46f, w * 0.70f), Quaternion.Euler(90f, 0f, 0f), new Vector3(0.16f, 0.08f, 0.16f));
                        AddPart(MeshFactory.Cylinder, _woodMat, bc + new Vector3(-w * 0.52f, 0.12f, w * 0.08f), Quaternion.Euler(0f, 0f, 90f), new Vector3(0.20f, 0.46f, 0.20f));
                        AddPart(MeshFactory.Cylinder, _woodMat, bc + new Vector3(-w * 0.52f, 0.12f, w * 0.30f), Quaternion.Euler(0f, 0f, 90f), new Vector3(0.20f, 0.46f, 0.20f));
                        AddPart(MeshFactory.Cylinder, _woodMat, bc + new Vector3(-w * 0.52f, 0.31f, w * 0.19f), Quaternion.Euler(0f, 0f, 90f), new Vector3(0.19f, 0.44f, 0.19f));
                        Part(MeshFactory.Cube, _cavityMat, bc, -w * 0.18f, 0.25f, frontZ + 0.012f, 0.26f, 0.44f, 0.07f, 0f, false);
                        Glow(bc, w * 0.06f, 0.38f, frontZ + 0.02f, 0.17f, 0.18f, 0.05f);
                        break;
                    }
                    case "smelter":
                    {
                        // Smelter: twin smoke stacks, a glowing furnace mouth with iron hood and an anvil out front.
                        Roof(bc, roofY, w * 1.18f, 0.42f, w * 1.12f);
                        Part(MeshFactory.Chimney, _stoneMat, bc, w * 0.34f, 0f, -w * 0.14f, 0.42f, 0.80f, 0.42f);
                        Part(MeshFactory.Chimney, _stoneMat, bc, -w * 0.34f, 0f, -w * 0.26f, 0.29f, 0.58f, 0.29f);
                        Part(MeshFactory.Cube, _cavityMat, bc, 0f, 0.34f, frontZ + 0.014f, 0.42f, 0.36f, 0.08f, 0f, false);
                        Glow(bc, 0f, 0.32f, frontZ + 0.05f, 0.30f, 0.26f, 0.05f);
                        Part(MeshFactory.Cube, _metalMat, bc, 0f, 0.55f, frontZ + 0.05f, 0.50f, 0.07f, 0.14f);
                        Part(MeshFactory.Anvil, _metalMat, bc, w * 0.42f, 0f, w * 0.72f, 0.46f, 0.44f, 0.46f);
                        Part(MeshFactory.Cube, _cavityMat, bc, -w * 0.28f, 0.24f, frontZ + 0.012f, 0.26f, 0.40f, 0.07f, 0f, false);
                        break;
                    }
                    case "tailor":
                    {
                        // Tailor: steep warm roof, striped-look cloth awning, brass spool sign and fabric rolls.
                        Roof(bc, roofY, w * 1.12f, 0.62f, w * 1.08f, true);
                        Part(MeshFactory.RoofPitched, _clothMat, bc, 0f, 0.72f, w * 0.66f, w * 0.84f, 0.18f, 0.40f);
                        Part(MeshFactory.Cube, _woodMat, bc, -w * 0.36f, 0.41f, w * 0.82f, 0.06f, 0.82f, 0.06f);
                        Part(MeshFactory.Cube, _woodMat, bc, w * 0.36f, 0.41f, w * 0.82f, 0.06f, 0.82f, 0.06f);
                        Part(MeshFactory.Cube, _woodMat, bc, w * 0.50f, 1.10f, w * 0.60f, 0.05f, 0.05f, 0.34f);
                        AddPart(MeshFactory.Cylinder, _accentMat, bc + new Vector3(w * 0.50f, 1.00f, w * 0.70f), Quaternion.Euler(0f, 0f, 90f), new Vector3(0.16f, 0.32f, 0.16f));
                        AddPart(MeshFactory.Cylinder, _clothMat, bc + new Vector3(-w * 0.56f, 0.13f, w * 0.66f), Quaternion.Euler(0f, 0f, 90f), new Vector3(0.19f, 0.48f, 0.19f));
                        AddPart(MeshFactory.Cylinder, _clothMat, bc + new Vector3(-w * 0.56f, 0.31f, w * 0.66f), Quaternion.Euler(0f, 0f, 90f), new Vector3(0.17f, 0.42f, 0.17f));
                        Part(MeshFactory.Cube, _cavityMat, bc, w * 0.08f, 0.25f, frontZ + 0.012f, 0.24f, 0.42f, 0.07f, 0f, false);
                        Glow(bc, -w * 0.28f, 0.36f, frontZ + 0.02f, 0.18f, 0.20f, 0.05f);
                        break;
                    }
                    case "tavern":
                    {
                        // Tavern: tall warm roof, big stone chimney, swinging gold sign, barrels with brass hoops and lit windows.
                        Roof(bc, roofY, w * 1.16f, 0.60f, w * 1.10f, true);
                        Part(MeshFactory.Chimney, _stoneMat, bc, -w * 0.32f, 0f, -w * 0.16f, 0.36f, 0.66f, 0.36f);
                        Part(MeshFactory.Cube, _woodMat, bc, -w * 0.56f, 1.12f, w * 0.34f, 0.34f, 0.05f, 0.05f);
                        Part(MeshFactory.Cube, _woodMat, bc, -w * 0.68f, 1.13f, w * 0.36f, 0.03f, 0.16f, 0.03f);
                        Part(MeshFactory.Cube, _accentMat, bc, -w * 0.68f, 0.96f, w * 0.36f, 0.34f, 0.28f, 0.05f, 0f, false);
                        Part(MeshFactory.Cylinder, _woodMat, bc, w * 0.62f, 0f, w * 0.60f, 0.34f, 0.42f, 0.34f);
                        _accentCylinders.Add(Matrix4x4.TRS(bc + new Vector3(w * 0.62f, 0.29f, w * 0.60f), Quaternion.identity, new Vector3(0.37f, 0.05f, 0.37f)));
                        Part(MeshFactory.Cylinder, _woodMat, bc, w * 0.70f, 0f, w * 0.30f, 0.28f, 0.34f, 0.28f);
                        _accentCylinders.Add(Matrix4x4.TRS(bc + new Vector3(w * 0.70f, 0.23f, w * 0.30f), Quaternion.identity, new Vector3(0.31f, 0.05f, 0.31f)));
                        Part(MeshFactory.Cube, _cavityMat, bc, 0f, 0.28f, frontZ + 0.012f, 0.28f, 0.48f, 0.07f, 0f, false);
                        Glow(bc, -w * 0.30f, 0.46f, frontZ + 0.02f, 0.20f, 0.26f, 0.05f);
                        Glow(bc, w * 0.30f, 0.46f, frontZ + 0.02f, 0.20f, 0.26f, 0.05f);
                        Glow(bc, 0f, 0.72f, frontZ + 0.03f, 0.12f, 0.14f, 0.06f);
                        break;
                    }
                    case "town_hall":
                    {
                        // Capital: broad bronze roof, central keep with pyramid spire, clock face, flag and columned portico.
                        Roof(bc, roofY, w * 1.16f, 0.56f, w * 1.10f, true);
                        float towerBase = 1.34f, towerTop = towerBase + 2.32f * 0.58f;
                        Part(MeshFactory.Tower, _stoneMat, bc, 0f, towerBase, 0f, 0.72f, 0.58f, 0.72f);
                        Part(MeshFactory.RoofPyramid, _roofWarmMat, bc, 0f, towerTop - 0.04f, 0f, 0.80f, 0.52f, 0.80f);
                        float spireY = towerTop + 0.46f;
                        AddPart(MeshFactory.Cylinder, _accentMat, bc + new Vector3(0f, spireY - 0.06f, 0f), Quaternion.identity, new Vector3(0.05f, 0.36f, 0.05f), false);
                        Part(MeshFactory.Cube, _clothMat, bc, 0.17f, spireY + 0.19f, 0f, 0.30f, 0.18f, 0.04f);
                        _accentCones.Add(Matrix4x4.TRS(bc + new Vector3(0f, spireY + 0.28f, 0f), Quaternion.identity, new Vector3(0.10f, 0.16f, 0.10f)));
                        AddPart(MeshFactory.Cylinder, _accentMat, bc + new Vector3(0f, 1.98f, 0.32f), Quaternion.Euler(90f, 0f, 0f), new Vector3(0.36f, 0.06f, 0.36f), false);
                        AddPart(MeshFactory.Cylinder, _windowMat, bc + new Vector3(0f, 1.98f, 0.35f), Quaternion.Euler(90f, 0f, 0f), new Vector3(0.27f, 0.06f, 0.27f), false);
                        for (int c = -2; c <= 2; c += 2) Part(MeshFactory.Cylinder, _stoneMat, bc, c * w * 0.13f, 0.34f, w * 0.58f, 0.12f, 0.68f, 0.12f);
                        Part(MeshFactory.RoofPitched, _roofWarmMat, bc, 0f, 0.68f, w * 0.60f, w * 0.76f, 0.24f, w * 0.36f);
                        Part(MeshFactory.Cube, _stoneMat, bc, 0f, 0.05f, w * 0.64f, w * 0.62f, 0.10f, 0.22f);
                        Part(MeshFactory.Cube, _cavityMat, bc, 0f, 0.31f, frontZ + 0.012f, 0.38f, 0.52f, 0.07f, 0f, false);
                        Glow(bc, -w * 0.24f, 0.56f, frontZ + 0.02f, 0.16f, 0.28f, 0.05f);
                        Glow(bc, w * 0.24f, 0.56f, frontZ + 0.02f, 0.16f, 0.28f, 0.05f);
                        Glow(bc, frontZ + 0.02f, 0.56f, 0f, 0.16f, 0.28f, 0.05f, 90f);
                        Glow(bc, -frontZ - 0.02f, 0.56f, 0f, 0.16f, 0.28f, 0.05f, 90f);
                        break;
                    }
                    case "warehouse":
                    {
                        // Warehouse: wide low gable roof, timber freight door, stacked crates and a hoist with golden hook.
                        Roof(bc, roofY, w * 1.16f, 0.42f, w * 1.12f);
                        Part(MeshFactory.Cube, _woodMat, bc, 0f, 0.34f, frontZ + 0.03f, 0.52f, 0.56f, 0.06f);
                        Part(MeshFactory.Cube, _cavityMat, bc, 0f, 0.31f, frontZ + 0.07f, 0.40f, 0.48f, 0.05f, 0f, false);
                        Part(MeshFactory.Cube, _accentMat, bc, 0f, 0.62f, frontZ + 0.06f, 0.44f, 0.04f, 0.05f, 0f, false);
                        Part(MeshFactory.Cube, _woodMat, bc, w * 0.60f, 0.17f, w * 0.60f, 0.36f, 0.34f, 0.36f);
                        Part(MeshFactory.Cube, _woodMat, bc, w * 0.72f, 0.13f, w * 0.38f, 0.28f, 0.26f, 0.28f);
                        Part(MeshFactory.Cube, _woodMat, bc, w * 0.60f, 0.43f, w * 0.60f, 0.28f, 0.18f, 0.28f, 14f);
                        Part(MeshFactory.Cube, _woodMat, bc, -w * 0.58f, 0.15f, w * 0.58f, 0.32f, 0.30f, 0.32f);
                        Part(MeshFactory.Cube, _woodMat, bc, 0f, 0.70f, w * 0.58f, 0.07f, 0.07f, 0.38f);
                        Part(MeshFactory.Cube, _woodMat, bc, 0f, 0.56f, w * 0.74f, 0.035f, 0.26f, 0.035f);
                        Part(MeshFactory.Cube, _accentMat, bc, 0f, 0.42f, w * 0.74f, 0.10f, 0.09f, 0.07f, 0f, false);
                        break;
                    }
                    case "workshop":
                    {
                        // Workshop: gable roof with chimney, a brass cog on a timber stand and an anvil by the door.
                        Roof(bc, roofY, w * 1.15f, 0.44f, w * 1.10f);
                        Part(MeshFactory.Chimney, _stoneMat, bc, w * 0.32f, 0f, -w * 0.18f, 0.32f, 0.64f, 0.32f);
                        Part(MeshFactory.Cube, _woodMat, bc, -w * 0.42f, 0.40f, w * 0.56f, 0.10f, 0.80f, 0.10f);
                        AddPart(MeshFactory.Gear, _accentMat, bc + new Vector3(-w * 0.42f, 0.48f, w * 0.60f), Quaternion.Euler(90f, 0f, 0f), new Vector3(0.44f, 0.44f, 0.44f), false);
                        AddPart(MeshFactory.Anvil, _metalMat, bc + new Vector3(w * 0.44f, 0f, w * 0.68f), Quaternion.identity, new Vector3(0.48f, 0.46f, 0.48f));
                        Part(MeshFactory.Cube, _cavityMat, bc, 0f, 0.27f, frontZ + 0.012f, 0.28f, 0.44f, 0.07f, 0f, false);
                        Glow(bc, -w * 0.30f, 0.38f, frontZ + 0.02f, 0.16f, 0.18f, 0.05f);
                        Part(MeshFactory.Cube, _woodMat, bc, w * 0.44f, 0.20f, w * 0.56f, 0.34f, 0.30f, 0.22f);
                        break;
                    }
                }
                // IdleCode 6 = manually stopped: keep the production bar hidden until the recipe is resumed.
                if (b.IdleCode != 6 && (b.RecipeCode != 0 || b.RecipeProgress > 0f)) _barBatch.Add(new Vector3(centroid.x, top + height + 0.60f, centroid.z), Mathf.Clamp(1.00f + 0.18f * Mathf.Sqrt(fp), 1.20f, 2.6f), 0.16f, WorldBarBatch.Percent(b.RecipeProgress, 10f), new Color(0.28f, 0.72f, 0.95f, 1f));
            }
            for (int i = 0; i < 17; i++) DrawInstanced(MeshFactory.Cube, _buildingMaterials[i], _buildingBodies[i], true);
            for (int i = 0; i < _partBuckets.Count; i++) { PartBucket bucket = _partBuckets[i]; if (bucket.matrices.Count > 0) DrawInstanced(bucket.mesh, bucket.material, bucket.matrices, bucket.castShadows); }
            DrawInstanced(MeshFactory.Cube, _accentMat, _accentBoxes, false); DrawInstanced(MeshFactory.Cylinder, _accentMat, _accentCylinders, false); DrawInstanced(MeshFactory.Cone, _accentMat, _accentCones, false);
            DrawInstanced(MeshFactory.Cube, _planBodyMat, _planBodies, false); DrawInstanced(MeshFactory.RoofPyramid, _planRoofMat, _planRoofs, false); DrawInstanced(MeshFactory.HexRing, _planRingMat, _planRings, false);
        }
        private List<Matrix4x4> PartList(Mesh mesh, Material material, bool castShadows)
        {
            for (int i = 0; i < _partBuckets.Count; i++) { PartBucket bucket = _partBuckets[i]; if (bucket.mesh == mesh && bucket.material == material && bucket.castShadows == castShadows) return bucket.matrices; }
            var list = new List<Matrix4x4>(16); _partBuckets.Add(new PartBucket { mesh = mesh, material = material, castShadows = castShadows, matrices = list }); return list;
        }
        private void AddPart(Mesh mesh, Material material, Vector3 position, Quaternion rotation, Vector3 scale, bool castShadows = true)
        {
            if (mesh == null || material == null) return; PartList(mesh, material, castShadows).Add(Matrix4x4.TRS(position, rotation, scale));
        }
        /// <summary>Total silhouette height of a building type (used to place its floating progress bar above the new roofs/towers).</summary>
        private static float BuildingHeight(ushort code, int footprint, string typeId)
        {
            switch (typeId)
            {
                case "town_hall": return 3.58f; case "research_center": return 2.85f; case "kiln": return 2.22f; case "smelter": return 1.96f;
                case "hunter_hut": return 1.96f; case "exchange": return 1.90f; case "tavern": return 1.72f; case "sawmill": return 1.58f;
                case "workshop": return 1.56f; case "tailor": return 1.52f; case "cookhouse": return 1.50f; case "pottery": return 1.46f;
                case "warehouse": return 1.38f; case "farm": return 1.34f; case "house": return 1.32f; case "mine": return 1.32f;
                case "greenhouse": return 1.30f; default: return 0.8f + (code % 4) * 0.09f + footprint * 0.04f;
            }
        }
        /// <summary>Height of the instanced square body below the roof / landmark assembly.</summary>
        private static float BuildingBodyHeight(string typeId, float height)
        {
            switch (typeId)
            {
                case "town_hall": return 1.02f; case "research_center": return 0.86f; case "tavern": return 0.82f; case "smelter": return 0.72f;
                case "cookhouse": return 0.68f; case "warehouse": return 0.66f; case "house": return 0.60f; case "workshop": return 0.60f;
                case "mine": return 0.58f; case "sawmill": return 0.58f; case "tailor": return 0.58f; case "pottery": return 0.58f;
                case "greenhouse": return 0.55f; case "exchange": return 0.52f; case "hunter_hut": return 0.42f; case "farm": return 0.40f;
                case "kiln": return 0.36f; default: return height * 0.72f;
            }
        }

        private Vector3 MicroLocalXZ(int mx, int my)
        {
            // Global fine axial -> macro offset cell + local axial offset (-1..1, -1..1).
            int q = Mathf.FloorToInt((mx + 1) / 3f), r = Mathf.FloorToInt((my + 1) / 3f); int dq = mx - q * 3, dr = my - r * 3;
            int offX = q + (r - (r & 1)) / 2, offY = r; Vector3 b = HexMetrics.OffsetToWorld(offX, offY);
            return new Vector3(b.x + (HexMetrics.Sqrt3 / 3f) * (dq + dr * 0.5f), 0f, b.z + 0.5f * dr);
        }
        private void AddDevPathSegment(Vector3 a, Vector3 b, float halfWidth)
        {
            float dx = b.x - a.x, dz = b.z - a.z, len = Mathf.Sqrt(dx * dx + dz * dz); if (len < 1e-5f) return;
            float nx = -dz / len * halfWidth, nz = dx / len * halfWidth; int s = _devPathVerts.Count; Color c = new Color(1f, 1f, 1f, 0.9f);
            _devPathVerts.Add(new Vector3(a.x - nx, a.y, a.z - nz)); _devPathVerts.Add(new Vector3(b.x - nx, b.y, b.z - nz)); _devPathVerts.Add(new Vector3(b.x + nx, b.y, b.z + nz)); _devPathVerts.Add(new Vector3(a.x + nx, a.y, a.z + nz));
            _devPathCols.Add(c); _devPathCols.Add(c); _devPathCols.Add(c); _devPathCols.Add(c);
            _devPathTris.Add(s); _devPathTris.Add(s + 1); _devPathTris.Add(s + 2); _devPathTris.Add(s); _devPathTris.Add(s + 2); _devPathTris.Add(s + 3);
        }
        private void ParseDevOverlay(GameBootstrap ctx)
        {
            _devActivities.Clear(); _devPathsByUnit.Clear();
            List<object> us = JsonValues.ChildArr(ctx.UiState, "units"); if (us == null) return;
            foreach (object o in us)
            {
                var d = o as Dictionary<string, object>; if (d == null) continue; uint id = (uint)JsonValues.Int(d, "id");
                string act = JsonValues.Str(d, "activity", ""); if (!string.IsNullOrEmpty(act)) _devActivities[id] = act;
                List<object> path = JsonValues.ChildArr(d, "path"); if (path == null || path.Count == 0) continue;
                var list = new List<Vector2Int>(path.Count);
                foreach (object po in path) { var arr = po as List<object>; if (arr != null && arr.Count >= 2) list.Add(new Vector2Int(System.Convert.ToInt32(arr[0]), System.Convert.ToInt32(arr[1]))); }
                if (list.Count > 0) _devPathsByUnit[id] = list;
            }
        }
        private TextMesh GetDevActionLabel(int index)
        {
            if (_devLabelRoot == null)
            {
                var root = new GameObject("DevActionLabels"); root.transform.SetParent(transform, false); _devLabelRoot = root.transform;
                _devLabelFont = Resources.GetBuiltinResource<Font>("LegacyRuntime.ttf"); if (_devLabelFont == null) _devLabelFont = Resources.GetBuiltinResource<Font>("Arial.ttf");
            }
            while (_devActionLabels.Count <= index)
            {
                var go = new GameObject("DevActionLabel_" + _devActionLabels.Count, typeof(TextMesh)); go.transform.SetParent(_devLabelRoot, false); TextMesh tm = go.GetComponent<TextMesh>();
                tm.font = _devLabelFont; tm.fontSize = 42; tm.characterSize = 0.075f; tm.anchor = TextAnchor.MiddleCenter; tm.alignment = TextAlignment.Center; tm.fontStyle = FontStyle.Bold; tm.color = new Color(1f, 0.94f, 0.72f, 1f); tm.richText = false; go.transform.localScale = Vector3.one * 0.68f;
                _devActionLabels.Add(tm);
            }
            return _devActionLabels[index];
        }
        private void SetDevActionLabel(int index, string text, Vector3 localPos, float height, Camera cam)
        {
            TextMesh tm = GetDevActionLabel(index); tm.gameObject.SetActive(true); tm.text = text;
            tm.transform.position = _worldRoot.TransformPoint(new Vector3(localPos.x, localPos.y + height, localPos.z));
            tm.transform.rotation = cam != null ? cam.transform.rotation : Quaternion.identity;
        }
        private void FinishDevOverlay(int shownLabels)
        {
            for (int i = shownLabels; i < _devActionLabels.Count; i++) if (_devActionLabels[i].gameObject.activeSelf) _devActionLabels[i].gameObject.SetActive(false);
            if (_devPathMesh == null) { _devPathMesh = new Mesh { name = "DC_DevUnitPath", hideFlags = HideFlags.HideAndDontSave }; _devPathMesh.MarkDynamic(); }
            _devPathMesh.Clear();
            if (_devPathVerts.Count > 0)
            {
                _devPathMesh.SetVertices(_devPathVerts); _devPathMesh.SetColors(_devPathCols); _devPathMesh.SetTriangles(_devPathTris, 0, false); _devPathMesh.RecalculateBounds();
                Graphics.DrawMesh(_devPathMesh, _worldRoot.localToWorldMatrix, _devPathMat, gameObject.layer);
            }
        }
        private void UpdateUnits(GameBootstrap ctx)
        {
            LocalSnapshot s = ctx.Local; _unitPlayerMatrices.Clear(); _unitEnemyMatrices.Clear(); _unitHeadMatrices.Clear(); _unitCloakMatrices.Clear(); _unitHatMatrices.Clear(); _unitBandMatrices.Clear(); _unitLimbMatrices.Clear(); _unitBaseRings.Clear(); _selectedUnitRings.Clear(); _groupOutline.Clear(); float alpha = ctx.Alpha, t = Time.time;
            // A single selected colonist gets one thin gold hex ring. Multi-selection instead gets one shared
            // group outline (convex hull of all selected units) and no individual selection rings/base hexes.
            float ringPulse = 0.5f + 0.5f * Mathf.Sin(t * 4.2f);
            if (_unitRingMat != null) _unitRingMat.SetColor("_Color", Color.Lerp(new Color(1f, 0.76f, 0.22f, 1f), new Color(1f, 0.94f, 0.56f, 1f), ringPulse));
            int devLabelCount = 0; bool devOverlay = DevUnitGrid; Camera devCam = devOverlay ? Camera.main : null;
            _devPathVerts.Clear(); _devPathCols.Clear(); _devPathTris.Clear(); if (devOverlay) ParseDevOverlay(ctx);
            for (int i = 0; i < s.Units.Count; i++)
            {
                UnitData u = s.Units[i]; Vector3 cur;
                if (s.Width >= 100) { Vector3 baseW = HexMetrics.OffsetToWorld(u.CellX, u.CellY); float wx = baseW.x + (u.RenderX - u.CellX) * HexMetrics.Sqrt3, wz = baseW.z + (u.RenderY - u.CellY) * 1.5f; cur = new Vector3(wx, GetTerrainHeight(wx, wz), wz); }
                else { Vector3 pa = HexMetrics.CellCenter(u.CellX, u.CellY, s.CellAt(u.CellX, u.CellY).Height), pb = HexMetrics.CellCenter(u.NextX, u.NextY, s.CellAt(u.NextX, u.NextY).Height); cur = Vector3.Lerp(pa, pb, Mathf.Clamp01(u.MoveProgress)); }
                float curYaw = 90f - u.HeadingDeg;
                Vector3 pos; float yaw; if (_unitRuntime.TryGetValue(u.Id, out UnitRuntime rt)) { pos = Vector3.Lerp(rt.position, cur, alpha); yaw = Mathf.LerpAngle(rt.yaw, curYaw, alpha); } else { pos = cur; yaw = curYaw; }
                _unitRuntime[u.Id] = new UnitRuntime { position = cur, yaw = curYaw };
                float bob = 0f, sy = 0.86f; if (u.AnimState == 1) bob = Mathf.Abs(Mathf.Sin(t * 10f + u.Id)) * 0.055f; else if (u.AnimState == 6) { sy = 0.55f; } else if (u.AnimState == 7) { sy = 0.68f; } else if (u.AnimState == 2 || u.AnimState == 3 || u.AnimState == 4 || u.AnimState == 12) bob = Mathf.Sin(t * 5.5f + u.Id) * 0.04f; else if (u.AnimState == 8) bob = Mathf.Sin(t * 7f + u.Id) * 0.03f;
                Quaternion yawRot = Quaternion.Euler(0f, yaw, 0f);
                Matrix4x4 body = Matrix4x4.TRS(pos + Vector3.up * bob, yawRot, new Vector3(0.40f, sy * 1.04f, 0.40f));
                if (u.Owner == ctx.playerId) _unitPlayerMatrices.Add(body); else _unitEnemyMatrices.Add(body);
                _unitCloakMatrices.Add(Matrix4x4.TRS(pos + Vector3.up * bob, yawRot, new Vector3(0.34f, sy * 0.96f, 0.34f)));
                _unitHeadMatrices.Add(Matrix4x4.TRS(pos + Vector3.up * (sy + 0.09f + bob), Quaternion.identity, Vector3.one * 0.38f));
                Matrix4x4 hat = Matrix4x4.TRS(pos + Vector3.up * (sy + 0.21f + bob), yawRot, Vector3.one * 0.34f);
                _unitHatMatrices.Add(hat); _unitBandMatrices.Add(hat);
                ColonistAnimator.Pose pose = ColonistAnimator.Evaluate(u.AnimState, t, u.Id, u.MoveProgress);
                Vector3 rgt = yawRot * Vector3.right; float limbY = Mathf.Min(0.34f, sy * 0.48f);
                _unitLimbMatrices.Add(Matrix4x4.TRS(pos + Vector3.up * (limbY * 0.5f + pose.bob) + rgt * 0.12f, yawRot * Quaternion.Euler(pose.legL, 0f, 0f), new Vector3(0.17f, limbY, 0.17f)));
                _unitLimbMatrices.Add(Matrix4x4.TRS(pos + Vector3.up * (limbY * 0.5f + pose.bob) - rgt * 0.12f, yawRot * Quaternion.Euler(pose.legR, 0f, 0f), new Vector3(0.17f, limbY, 0.17f)));
                float armY = sy * 0.66f + pose.bob;
                _unitLimbMatrices.Add(Matrix4x4.TRS(pos + Vector3.up * armY + rgt * 0.31f, yawRot * Quaternion.Euler(pose.armL, 0f, 0f), new Vector3(0.13f, 0.34f, 0.13f)));
                _unitLimbMatrices.Add(Matrix4x4.TRS(pos + Vector3.up * armY - rgt * 0.31f, yawRot * Quaternion.Euler(pose.armR, 0f, 0f), new Vector3(0.13f, 0.34f, 0.13f)));
                bool isSelected = _selectedUnits.Contains(u.Id);
                if (!isSelected) _unitBaseRings.Add(Matrix4x4.TRS(new Vector3(pos.x, pos.y + 0.038f, pos.z), Quaternion.identity, Vector3.one * 0.64f));
                if (isSelected)
                {
                    _groupOutline.Add(pos);
                    if (_selectedUnits.Count == 1)
                    {
                        float ringScale = 0.985f + 0.02f * ringPulse, lift = SelectedRingLift(pos, ringScale);
                        _selectedUnitRings.Add(Matrix4x4.TRS(new Vector3(pos.x, pos.y + lift, pos.z), Quaternion.identity, Vector3.one * ringScale));
                    }
                }
                if (ShowUnitHealthBars)
                {
                    float pct = WorldBarBatch.Percent(u.Hp, u.MaxHp);
                    Color fillColor = pct < 0.3f ? new Color(0.96f, 0.24f, 0.18f, 1f) : new Color(0.24f, 0.92f, 0.46f, 1f);
                    _barBatch.Add(pos + Vector3.up * (1.50f + bob), 1.14f, 0.16f, pct, fillColor);
                }
                if (devOverlay && u.Owner == ctx.playerId)
                {
                    if (_devActivities.TryGetValue(u.Id, out string act) && !string.IsNullOrEmpty(act)) SetDevActionLabel(devLabelCount++, act, pos, 1.92f + bob, devCam);
                    if ((isSelected || _selectedUnits.Count == 0) && _devPathsByUnit.TryGetValue(u.Id, out var path) && path.Count > 0)
                    {
                        Vector3 prev = new Vector3(pos.x, pos.y + 0.10f, pos.z);
                        for (int pi = 0; pi < path.Count; pi++) { Vector3 q = MicroLocalXZ(path[pi].x, path[pi].y); q.y = GetTerrainHeight(q.x, q.z) + 0.11f; AddDevPathSegment(prev, q, 0.036f); prev = q; }
                    }
                }
            }
            FinishDevOverlay(devLabelCount);
            _groupOutline.Render(GetTerrainHeight);
            DrawInstanced(MeshFactory.Cylinder, _unitMat, _unitPlayerMatrices, true); DrawInstanced(MeshFactory.Cylinder, _enemyMat, _unitEnemyMatrices, true);
            DrawInstanced(MeshFactory.Cloak, _unitCloakMat, _unitCloakMatrices, true); DrawInstanced(MeshFactory.Sphere, _unitHeadMat, _unitHeadMatrices, true); DrawInstanced(MeshFactory.Hat, _unitHatMat, _unitHatMatrices, true); DrawInstanced(MeshFactory.HatBand, _unitBandMat, _unitBandMatrices, true); DrawInstanced(MeshFactory.Cube, _unitLimbMat, _unitLimbMatrices, true);
            DrawInstanced(MeshFactory.HexRing, _unitBaseRingMat, _unitBaseRings, false);
        }

        /// <summary>Height offset (local units) that keeps both selection rings above the sloped terrain: samples three concentric
        /// circles under the wider ring (12 directions each) and lifts the flat rings to the highest ground they cover + clearance.</summary>
        private float SelectedRingLift(Vector3 pos, float outerScale)
        {
            float rMax = 1.045f * outerScale, maxRise = float.MinValue;
            for (int ring = 1; ring <= 3; ring++)
            {
                float r = rMax * (ring / 3f);
                for (int k = 0; k < 12; k++)
                {
                    float a = k * 30f * Mathf.Deg2Rad;
                    maxRise = Mathf.Max(maxRise, GetTerrainHeight(pos.x + Mathf.Cos(a) * r, pos.z + Mathf.Sin(a) * r) - pos.y);
                }
            }
            return Mathf.Max(0.085f, maxRise + 0.035f);
        }

        /// <summary>Actual movement lattice: the hexagonal 3x3 micro grid (used by A*) drawn as small hex rings around units.</summary>
        private void BuildDevMicroGrid(LocalSnapshot s)
        {
            _devUnitGridMats.Clear(); _devGridSeen.Clear(); const float microScale = 0.319f; // fine hex circumradius ~1/3 of a macro hex
            for (int ui = 0; ui < s.Units.Count; ui++)
            {
                UnitData u = s.Units[ui];
                for (int dy = -2; dy <= 2; dy++) for (int dx = -2; dx <= 2; dx++)
                {
                    int x = u.CellX + dx, y = u.CellY + dy; if (x < 0 || y < 0 || x >= s.Width || y >= s.Height) continue;
                    long key = ((long)x << 32) | (uint)y; if (!_devGridSeen.Add(key)) continue;
                    LocalCellData c = s.CellAt(x, y); if (!c.Passable) continue;
                    Vector3 w = HexMetrics.OffsetToWorld(x, y); float top = CellTop(x, y) + 0.055f;
                    for (int my = 0; my < 3; my++) for (int mx = 0; mx < 3; mx++)
                    {
                        float dq = mx - 1, dr = my - 1; float px = w.x + (HexMetrics.Sqrt3 / 3f) * (dq + dr * 0.5f), pz = w.z + 0.5f * dr;
                        _devUnitGridMats.Add(Matrix4x4.TRS(new Vector3(px, top, pz), Quaternion.identity, Vector3.one * microScale));
                    }
                }
            }
        }
        private void EnsureDevLargeGrid(LocalSnapshot s)
        {
            if (_devLargeGridSector == _builtSector && _devLargeGridCells == s.CellCount) return;
            _devLargeGridMats.Clear(); _devLargeGridSector = _builtSector; _devLargeGridCells = s.CellCount;
            for (int i = 0; i < s.CellCount; i++)
            {
                LocalCellData c = s.Cells[i]; if (!c.Passable) continue; int x = i % s.Width, y = i / s.Width;
                Vector3 w = HexMetrics.OffsetToWorld(x, y); _devLargeGridMats.Add(Matrix4x4.TRS(new Vector3(w.x, CellTop(x, y) + 0.045f, w.z), Quaternion.identity, Vector3.one * 0.985f));
            }
        }
        private void UpdateHighlights(GameBootstrap ctx)
        {
            _hoverMats.Clear(); _selectionMats.Clear(); _depositMats.Clear(); _ghostOkMats.Clear(); _ghostBadMats.Clear();
            _ghostBodyOkMats.Clear(); _ghostBodyBadMats.Clear(); _ghostRoofOkMats.Clear(); _ghostRoofBadMats.Clear(); _ghostTileOkMats.Clear(); _ghostTileBadMats.Clear(); _ghostPinOkMats.Clear(); _ghostPinBadMats.Clear(); _hexGridMats.Clear(); LocalSnapshot s = ctx.Local;
            // No generic blue cell-hover ring: simply moving the mouse must not paint hexes. _hoverCell still drives the build preview;
            // in build mode the only cell highlights are the green/red footprint rings and markers of the active ghost.
            if (_selectedBuildingId > 0) { for (int i = 0; i < s.Buildings.Count; i++) { BuildingData b = s.Buildings[i]; if (b.Id != _selectedBuildingId) continue; foreach (Vector2Int p in HexMetrics.FootprintCellsBySize(Mathf.Max(1, (int)b.Footprint), (int)b.CellX, (int)b.CellY, b.RotationStep)) { Vector3 w = HexMetrics.OffsetToWorld(p.x, p.y); _selectionMats.Add(Matrix4x4.TRS(new Vector3(w.x, CellTop(p.x, p.y) + 0.07f, w.z), Quaternion.identity, Vector3.one)); } break; } }
            if (_selectedDepositId > 0) { for (int i = 0; i < s.CellCount; i++) { LocalCellData c = s.Cells[i]; if ((int)c.DepositId != _selectedDepositId) continue; Vector3 w = HexMetrics.OffsetToWorld(i % s.Width, i / s.Width); _depositMats.Add(Matrix4x4.TRS(new Vector3(w.x, CellTop(i % s.Width, i / s.Width) + 0.075f, w.z), Quaternion.identity, Vector3.one)); } }
            if (!string.IsNullOrEmpty(_ghostType) && _hoverCell.x >= 0 && _hoverCell.x < s.Width && _hoverCell.y >= 0 && _hoverCell.y < s.Height) BuildGhostHighlights(s);
            // Translucent body/roof first, then footprint rings and the additive grid; all lists are cleared and refilled in place every frame.
            DrawInstanced(MeshFactory.Cube, _ghostBodyOkMat, _ghostBodyOkMats, false); DrawInstanced(MeshFactory.Cube, _ghostBodyBadMat, _ghostBodyBadMats, false);
            DrawInstanced(MeshFactory.RoofPyramid, _ghostBodyOkMat, _ghostRoofOkMats, false); DrawInstanced(MeshFactory.RoofPyramid, _ghostBodyBadMat, _ghostRoofBadMats, false);
            DrawInstanced(MeshFactory.HexTile, _ghostTileOkMat, _ghostTileOkMats, false); DrawInstanced(MeshFactory.HexTile, _ghostTileBadMat, _ghostTileBadMats, false);
            DrawInstanced(MeshFactory.HexRing, _ghostOkMat, _ghostOkMats, false); DrawInstanced(MeshFactory.HexRing, _ghostBadMat, _ghostBadMats, false);
            DrawInstanced(MeshFactory.Cube, _ghostOkMat, _ghostPinOkMats, false); DrawInstanced(MeshFactory.Cube, _ghostBadMat, _ghostPinBadMats, false);
            DrawInstanced(MeshFactory.HexRing, _hexGridMat, _hexGridMats, false);
            DrawInstanced(MeshFactory.HexRing, _hoverRingMat, _hoverMats, false); DrawInstanced(MeshFactory.HexRingThin, _unitRingMat, _selectedUnitRings, false); DrawInstanced(MeshFactory.HexRing, _selectionRingMat, _selectionMats, false); DrawInstanced(MeshFactory.HexRing, _depositRingMat, _depositMats, false);
            if (_alt) DrawInstanced(MeshFactory.HexRing, _depositRingMat, _oreRingMatrices, false);
            if (DevUnitGrid) { BuildDevMicroGrid(s); DrawInstanced(MeshFactory.HexRing, _devUnitGridMat, _devUnitGridMats, false); }
            if (DevLargeGrid) { EnsureDevLargeGrid(s); DrawInstanced(MeshFactory.HexRing, _devLargeGridMat, _devLargeGridMats, false); }
        }

        /// <summary>Builds the build-placement preview: local hex grid, per-cell footprint rings and a green/red building silhouette.</summary>
        private void BuildGhostHighlights(LocalSnapshot s)
        {
            // Plan grid: radius 9 hexes around the hovered cell, clipped to the map. 271 max entries, reused list, no per-frame allocations.
            const int gridRadius = 9; Vector2Int hoverAx = HexMetrics.OffsetToAxial(_hoverCell.x, _hoverCell.y);
            for (int dq = -gridRadius; dq <= gridRadius; dq++)
            {
                int r0 = Mathf.Max(-gridRadius, -dq - gridRadius), r1 = Mathf.Min(gridRadius, -dq + gridRadius);
                for (int dr = r0; dr <= r1; dr++)
                {
                    Vector2Int p = HexMetrics.AxialToOffset(hoverAx.x + dq, hoverAx.y + dr); if (p.x < 0 || p.y < 0 || p.x >= s.Width || p.y >= s.Height) continue;
                    Vector3 w = HexMetrics.OffsetToWorld(p.x, p.y); _hexGridMats.Add(Matrix4x4.TRS(new Vector3(w.x, CellTop(p.x, p.y) + 0.055f, w.z), Quaternion.identity, Vector3.one * 0.985f));
                }
            }
            // Reuse the canonical footprint shape (axial offsets for this type + rotation) and translate it to the hovered cell.
            int ghostFp = _ghostFootprint > 0 ? _ghostFootprint : HexMetrics.BuildingFootprint(_ghostType);
            if (_ghostShapeFootprint != ghostFp || _ghostShapeRotation != _ghostRotation)
            {
                _ghostShapeCells.Clear(); _ghostShapeCells.AddRange(HexMetrics.FootprintCellsBySize(ghostFp, 0, 0, _ghostRotation));
                _ghostShapeFootprint = ghostFp; _ghostShapeRotation = _ghostRotation;
            }
            _ghostCells.Clear();
            for (int i = 0; i < _ghostShapeCells.Count; i++) { Vector2Int shapeAx = HexMetrics.OffsetToAxial(_ghostShapeCells[i].x, _ghostShapeCells[i].y); _ghostCells.Add(HexMetrics.AxialToOffset(hoverAx.x + shapeAx.x, hoverAx.y + shapeAx.y)); }
            if (_ghostCells.Count == 0) return;

            // Per-cell validity (same rules as TryBuildAt): green ring for a buildable cell, red ring for a blocking one; out-of-bounds is invalid and gets no ring.
            bool allOk = true, mine = _ghostType == "mine"; float minTop = float.MaxValue, sumX = 0f, sumZ = 0f;
            for (int i = 0; i < _ghostCells.Count; i++)
            {
                Vector2Int p = _ghostCells[i]; Vector3 w = HexMetrics.OffsetToWorld(p.x, p.y); sumX += w.x; sumZ += w.z;
                bool inBounds = p.x >= 0 && p.y >= 0 && p.x < s.Width && p.y < s.Height, cellOk = false;
                if (inBounds)
                {
                    LocalCellData c = s.CellAt(p.x, p.y); cellOk = c.Passable && !c.EntryBlocked && !c.HasBuilding && c.UnitCount == 0;
                    if (mine && p == _hoverCell) cellOk = c.Passable && c.ResourceNameCheck(s) && c.Amount > 0f; else cellOk &= !c.HasResource;
                    float top = CellTop(p.x, p.y); minTop = Mathf.Min(minTop, top);
                    // Lift each footprint cell's tile/ring/marker above the highest terrain under its hex,
                    // otherwise a ring on a sloped neighboring cell can disappear into the ground.
                    float ground = GetTerrainHeight(w.x, w.z); for (int k = 0; k < 12; k++) { float a = k * 30f * Mathf.Deg2Rad; ground = Mathf.Max(ground, GetTerrainHeight(w.x + Mathf.Cos(a) * 1.02f, w.z + Mathf.Sin(a) * 1.02f)); }
                    float lift = ground + 0.085f;
                    (cellOk ? _ghostOkMats : _ghostBadMats).Add(Matrix4x4.TRS(new Vector3(w.x, lift, w.z), Quaternion.identity, Vector3.one));
                    (cellOk ? _ghostTileOkMats : _ghostTileBadMats).Add(Matrix4x4.TRS(new Vector3(w.x, lift - 0.012f, w.z), Quaternion.identity, Vector3.one));
                    (cellOk ? _ghostPinOkMats : _ghostPinBadMats).Add(Matrix4x4.TRS(new Vector3(w.x, lift + 0.34f, w.z), Quaternion.identity, new Vector3(0.12f, 0.68f, 0.12f)));
                }
                if (!cellOk) allOk = false;
            }
            if (minTop == float.MaxValue) return;

            // Oriented box + pyramid roof over the footprint centroid, aligned with the rotated cell layout (-60 deg per rotation step).
            float cx = sumX / _ghostCells.Count, cz = sumZ / _ghostCells.Count; Quaternion yawRot = Quaternion.Euler(0f, -60f * _ghostRotation, 0f), invRot = Quaternion.Inverse(yawRot);
            float maxAbsX = 0f, maxAbsZ = 0f;
            for (int i = 0; i < _ghostCells.Count; i++) { Vector2Int p = _ghostCells[i]; Vector3 w = HexMetrics.OffsetToWorld(p.x, p.y); Vector3 local = invRot * new Vector3(w.x - cx, 0f, w.z - cz); maxAbsX = Mathf.Max(maxAbsX, Mathf.Abs(local.x)); maxAbsZ = Mathf.Max(maxAbsZ, Mathf.Abs(local.z)); }
            float bodyW = (maxAbsX + 0.58f) * 2f, bodyD = (maxAbsZ + 0.58f) * 2f;
            float bodyH = Mathf.Max(0.50f, BuildingBodyHeight(_ghostType, BuildingHeight(0, _ghostCells.Count, _ghostType))) + 0.10f, roofH = Mathf.Max(0.32f, bodyH * 0.42f), baseY = minTop + 0.035f;
            Matrix4x4 body = Matrix4x4.TRS(new Vector3(cx, baseY + bodyH * 0.5f, cz), yawRot, new Vector3(bodyW, bodyH, bodyD));
            Matrix4x4 roof = Matrix4x4.TRS(new Vector3(cx, baseY + bodyH + 0.015f, cz), yawRot, new Vector3(bodyW * 1.08f, roofH, bodyD * 1.08f));
            if (allOk) { _ghostBodyOkMats.Add(body); _ghostRoofOkMats.Add(roof); } else { _ghostBodyBadMats.Add(body); _ghostRoofBadMats.Add(roof); }
        }

        private void DrawInstanced(Mesh mesh, Material material, List<Matrix4x4> matrices, bool castShadows)
        {
            if (matrices == null || matrices.Count == 0 || material == null || mesh == null) return;
            int n = matrices.Count; int chunk = Mathf.Min(n, 1023); if (_instanceBuffer.Length < chunk) _instanceBuffer = new Matrix4x4[Mathf.NextPowerOfTwo(chunk)];
            Matrix4x4 root = _worldRoot.localToWorldMatrix; ShadowCastingMode shadowMode = castShadows ? ShadowCastingMode.On : ShadowCastingMode.Off;
            // DrawMeshInstanced is the stable GPU-instancing path on this GPU/URP combination; RenderMeshInstanced was not visible in the DX11/DX12 Editor on this machine.
            // A single call accepts at most 1023 instances, so large batches (roofs/details/trees) are submitted in chunks.
            for (int offset = 0; offset < n; offset += 1023)
            {
                int count = Mathf.Min(1023, n - offset); for (int i = 0; i < count; i++) _instanceBuffer[i] = root * matrices[offset + i];
                Graphics.DrawMeshInstanced(mesh, 0, material, _instanceBuffer, count, null, shadowMode, true, gameObject.layer);
            }
        }

        private static float Hash01(int x, int y, int k)
        {
            uint h = (uint)(x * 374761393 + y * 668265263 + k * 2147483647); h = (h ^ (h >> 13)) * 1274126177u; h ^= h >> 16; return (h & 0xFFFFFF) / 16777215f;
        }
    }

    internal static class LocalCellExtensions
    {
        public static bool ResourceNameCheck(this LocalCellData c, LocalSnapshot s)
        {
            string n = s.ResourceName(c.ResourceCode); return n == "iron" || n == "coal" || n == "metal" || n == "gold" || n == "copper_ore" || n == "tin_ore" || n == "stone";
        }
    }
}
