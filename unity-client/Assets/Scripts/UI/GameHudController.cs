using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;
using DarkColony.Bridge;
using DarkColony.GlobalMap;
using DarkColony.World;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.Events;
using UnityEngine.UI;

namespace DarkColony.UI
{
    /// <summary>uGUI HUD: resource strip, time controls, command bar, inspector, build/tech/schedule/squad windows and strategic map tabs.</summary>
    public sealed class GameHudController : MonoBehaviour
    {
        private static Color Rgb(int hex, float alpha = 1f) { return new Color(((hex >> 16) & 0xFF) / 255f, ((hex >> 8) & 0xFF) / 255f, (hex & 0xFF) / 255f, alpha); }
        private static readonly Color ActiveInk = Rgb(0x1a130c), SpeedActive = Rgb(0xc8a35a), SpeedIdle = Rgb(0x1b1510, 0.97f), WarmActive = Rgb(0xb04a2b, 1f);
        private readonly Color _ink = Rgb(0xe8dcc4), _inkHot = Rgb(0xf6ecd6), _gold = Rgb(0xe3c37a), _goldSoft = Rgb(0xc8a35a), _goldDim = Rgb(0x9a7a3f), _bronze = Rgb(0x8a6a3a), _muted = Rgb(0xb6a98d), _faint = Rgb(0x7d735f), _bloodHot = Rgb(0xb8432f), _amber = Rgb(0xd99a4e);
        private readonly Color _panelColor = Rgb(0x100d0a, 0.97f), _windowColor = Rgb(0x14110d, 0.985f), _cardColor = Rgb(0x1a1510, 0.98f), _fieldColor = Rgb(0x0b0907, 1f), _buttonColor = Rgb(0x1b1510, 0.97f), _headerColor = Rgb(0x0c0a08, 0.92f), _borderSoft = Rgb(0xc8a35a, 0.22f), _border = Rgb(0xc8a35a, 0.42f);
        private readonly Color _frameGold = Rgb(0xe3c37a, 0.62f), _frameDim = Rgb(0xc8a35a, 0.20f), _frameDark = Rgb(0x2a1d12, 1f);
        private static readonly string[] ResourceStripKeys = { "food", "wood", "stone", "iron", "planks", "coal", "iron_ingot", "research" };
        private static readonly string[] ResourceShort = { "Еда", "Дерево", "Камень", "Железо", "Доски", "Уголь", "Слитки", "Наука" };
        private static readonly Color[] ResourceAccents = { Rgb(0x8a9a5c), Rgb(0xa87542), Rgb(0x9e9b91), Rgb(0x99a3a8), Rgb(0xd99a4e), Rgb(0x6b6359), Rgb(0xc8a35a), Rgb(0xb49bc9) };
        private enum HudIcon { Colony, Squad, Move, Stop, Hold, Patrol, Attack, Build, Tech, Schedule, Map, Calendar, Sound, Food, Wood, Stone, Iron, Planks, Coal, Ingot, Research }
        private static readonly HudIcon[] ResourceIcons = { HudIcon.Food, HudIcon.Wood, HudIcon.Stone, HudIcon.Iron, HudIcon.Planks, HudIcon.Coal, HudIcon.Ingot, HudIcon.Research };
        private static readonly Dictionary<HudIcon, Sprite> _iconCache = new Dictionary<HudIcon, Sprite>();
        private static readonly string[] WorkOrder = { "mining", "construction", "cooking", "plants", "animals", "crafting", "research", "medicine", "haul", "clean", "foraging", "hunting" };
        private static readonly string[] WorkShort = { "Добыча", "Стройка", "Готовка", "Растения", "Животные", "Ремесло", "Наука", "Медицина", "Перенос", "Уборка", "Ягоды", "Охота" };
        private static readonly string[] BlockKeys = { "work", "sleep", "rest", "free" };
        private static readonly string[] BlockLetters = { "Р", "С", "О", "Св" };
        private static readonly string[] StrategyNames = { "Колонии", "Логистика", "Дипломатия" };
        private static string GenderRu(string g) { switch ((g ?? "").ToLowerInvariant()) { case "female": return "женщина"; case "male": return "мужчина"; default: return string.IsNullOrEmpty(g) ? "—" : g; } }
        private static string WorkName(string id) { int i = Array.IndexOf(WorkOrder, id); if (i >= 0) return WorkShort[i]; switch (id) { case "melee": return "Ближний бой"; case "ranged": return "Стрельба"; case "intellect": case "intellectual": return "Интеллект"; case "building": return "Строительство"; case "survival": return "Выживание"; default: return string.IsNullOrEmpty(id) ? "—" : id; } }
        private static string EquipmentRu(string key) { switch (key) { case "weapon": return "Оружие"; case "armour": case "armor": return "Броня"; case "footwear": return "Обувь"; case "headgear": case "headwear": return "Головной убор"; case "tool": return "Инструмент"; case "clothes": return "Одежда"; case "gloves": return "Перчатки"; default: return key; } }
        private static string ItemRu(string id) { switch (id) { case "iron_sword": return "Железный меч"; case "iron_armor": return "Железная броня"; case "pickaxe": return "Кирка"; case "mining_helmet": return "Шахтёрская каска"; case "leather_clothes": return "Кожаная одежда"; case "leather_gloves": return "Кожаные перчатки"; case "wood_axe": return "Топор"; case "work_boots": return "Рабочие сапоги"; case "iron_helmet": return "Железный шлем"; case "steel_sword": return "Стальной меч"; case "steel_armor": return "Стальная броня"; case "": case "none": case "—": return "—"; default: return id; } }
        private static string OrderRu(string kind) { switch (kind) { case "idle": return "свободен"; case "gather": return "сбор"; case "build": return "стройка"; case "move": return "движение"; case "attack_move": return "атака-марш"; case "hold": return "удержание"; case "eat": return "еда"; case "teach": return "обучение"; case "produce": return "производство"; case "attack": return "атака"; case "sleep": return "сон"; case "rest": return "отдых"; case "travel": return "путешествие"; case "mine": return "в руднике"; case "haul": return "переноска"; case "deliver": return "доставка"; case "hunt": return "охота"; default: int code; return int.TryParse(kind, out code) ? OrderTitle(code) : (string.IsNullOrEmpty(kind) ? "—" : kind); } }
        private static string CategoryRu(string id) { switch (id) { case "cookhouse": case "farm": case "greenhouse": case "hunter_hut": return "Еда"; case "house": return "Жильё"; case "exchange": case "tavern": return "Общество"; case "town_hall": return "Управление"; case "warehouse": return "Логистика"; case "research_center": return "Наука"; case "mine": case "sawmill": return "Добыча"; default: return "Ремесло"; } }
        private static string BiomeRu(string en) { switch (en) { case "cliffs": return "Утёсы"; case "copper_badlands": return "Медные пустоши"; case "dunes": return "Дюны"; case "highlands": return "Нагорья"; case "plains": return "Равнины"; case "sandy_coast": return "Песчаное побережье"; case "temperate_forest": return "Умеренные леса"; case "volcanic_peaks": return "Вулканические пики"; case "wetlands": return "Заболоченные низины"; default: return en; } }
        private static string AgeWord(int age) { int n = age % 100; if (n >= 11 && n <= 14) return "лет"; switch (age % 10) { case 1: return "год"; case 2: case 3: case 4: return "года"; default: return "лет"; } }

        private GameBootstrap _ctx; private Canvas _canvas; private RectTransform _uiRoot; private Font _font; private bool _uiBuilt;
        private GameObject _topBar, _bottomBar, _mapTabsBar, _inspectorPanel, _strategyPanel, _buildWindow, _techWindow, _scheduleWindow, _squadWindow, _audioWindow, _fatalOverlay;
        private Text _inspectorText, _strategyText, _strategySectorText, _toastText, _fatalText, _dateText, _hintText, _scheduleHint, _squadInfo, _researchText, _journalText;
        private GameObject _colonistCard, _colonistScheduleGrid; private Text _colonistName, _colonistAction, _colonistBody; private Image[] _needBars; private Text[] _needValueTexts; private readonly Button[] _colonistTabs = new Button[4], _colonistHourButtons = new Button[24]; private int _colonistTab = -1; private string _lastNotice = "Колония основана. Добро пожаловать в Dark Colony.";
        private RectTransform _colonistCardRt; private Vector2 _colonistCardHome, _cardDragStartPos, _cardDragStartPointer; private bool _draggingCard;
        private RawImage _colonistPortrait; private RenderTexture _colonistPortraitRT; private Camera _colonistPortraitCamera; private Transform _portraitBustRoot; private GameObject _portraitStageRoot, _portraitHair, _portraitHatGroup; private Material _portraitCloakMat, _portraitTorsoMat, _portraitSkinMat, _portraitHairMat, _portraitHatMat, _portraitBandMat, _portraitEyeMat; private uint _portraitUnitId; private Texture2D _portraitFrameTexture; private Sprite _portraitFrameSprite;
        private ScrollRect _colonistScrollRect; private RectTransform _colonistScrollContent; private Toggle _healthBarToggle; private float _colonistViewportHeight = 296f; private GameObject _colonistDetails;
        private Button _btnColony, _btnSquad, _btnMove, _btnStop, _btnHold, _btnPatrol, _btnAttack, _btnBuild, _btnTech, _btnSchedule, _btnAudio; private Button[] _journalTabButtons; private int _journalTab;
        private struct JournalEntry { public int Seq; public string Tag, Text; public Color Color; }
        private readonly List<JournalEntry> _journalEvents = new List<JournalEntry>(); private int _journalSeq;
        private readonly Button[] _squadSlotButtons = new Button[3];
        private readonly Text[] _topCounterTexts = new Text[3]; private Image _researchFill, _actionProgressFill; private Text _selectionText, _genderBadge;
        private static readonly Dictionary<uint, Sprite> _squadPortraitCache = new Dictionary<uint, Sprite>();
        private GameObject _squadPanel; private RectTransform _squadHudContent; private Button _squadCreateButton, _squadCreateSmallButton, _squadPrevButton, _squadNextButton; private int _squadHudOffset; private string _squadHudSignature = "";
        private readonly Dictionary<string, List<Dictionary<string, object>>> _recipesByBuilding = new Dictionary<string, List<Dictionary<string, object>>>();
        private Text _inspectorTitle, _buildingTitle, _buildingSub, _buildingProgressLabel, _buildingProgressText, _buildingHint; private GameObject _buildingPanel; private Image _buildingProgressFill; private Transform _buildingWorkerContent; private RectTransform _buildingRecipeContent; private Button _buildingStopButton, _buildingMoveButton, _buildingDismantleButton, _buildingStaffButton; private ScrollRect _buildingRecipeScroll; private string _buildingWorkerSig = "", _buildingRecipeSig = ""; private int _pendingMoveBuildingId;
        private readonly Dictionary<string, Text> _resourceTexts = new Dictionary<string, Text>();
        private readonly Dictionary<string, Text> _resourceTitles = new Dictionary<string, Text>();
        private Button[] _speedButtons; private Button _mapButton, _btnExplore, _btnTravel, _btnEnter; private Button[] _mapTabButtons;
        private readonly List<Button> _buildButtons = new List<Button>(); private readonly List<Text> _buildLabels = new List<Text>(); private readonly List<string> _buildIds = new List<string>(); private ScrollRect _buildScrollRect; private RectTransform _buildContent;
        private readonly List<Button> _techButtons = new List<Button>(); private readonly List<Text> _techLabels = new List<Text>(); private readonly List<string> _techIds = new List<string>();
        private readonly Button[] _hourButtons = new Button[24]; private readonly Text[] _hourLabels = new Text[24]; private readonly Text[] _priorityTexts = new Text[WorkOrder.Length]; private readonly Button[] _priorityMinus = new Button[WorkOrder.Length]; private readonly Button[] _priorityPlus = new Button[WorkOrder.Length];
        private readonly Slider[] _volumeSliders = new Slider[3]; private readonly Text[] _volumeLabels = new Text[3];
        private RectTransform _squadContent, _rosterContent; private string _squadSignature = "", _rosterSignature = ""; private int _strategyTab; private float _refreshTimer, _toastUntil; private string _pendingToast = "";

        public void Bind(GameBootstrap context)
        {
            _ctx = context; if (_ctx.UiState == null) _ctx.RefreshUiState(); EnsureUi(); if (_uiBuilt) { _uiDirty(); OnViewChanged(); return; }
            _font = Resources.GetBuiltinResource<Font>("LegacyRuntime.ttf"); if (_font == null) _font = Resources.GetBuiltinResource<Font>("Arial.ttf"); LoadRecipeCatalog();
            BuildTopBar(); BuildBottomBar(); BuildMapBar(); BuildInspector(); BuildStrategyPanel(); BuildWindows(); _uiBuilt = true; OnViewChanged(); RefreshAll();
        }
        private void _uiDirty() { _refreshTimer = 0f; }
        private void LoadRecipeCatalog()
        {
            _recipesByBuilding.Clear();
            try
            {
                string path = Path.Combine(_ctx != null && !string.IsNullOrEmpty(_ctx.dataDirectory) ? _ctx.dataDirectory : "data", "recipes.json");
                if (!File.Exists(path)) return; var root = MiniJson.Deserialize(File.ReadAllText(path)) as Dictionary<string, object>; if (root == null) return;
                foreach (var kv in root) { var r = kv.Value as Dictionary<string, object>; if (r == null) continue; string building = Convert.ToString(r.ContainsKey("building") ? r["building"] : "") ?? ""; if (building.Length == 0) continue; r["_id"] = kv.Key; if (!_recipesByBuilding.TryGetValue(building, out var list)) { list = new List<Dictionary<string, object>>(); _recipesByBuilding[building] = list; } list.Add(r); }
            }
            catch (Exception e) { Debug.LogWarning("[DarkColony] recipe catalog was not loaded: " + e.Message); }
        }
        private void EnsureUi()
        {
            if (_canvas != null) return; _canvas = GetComponent<Canvas>(); if (_canvas == null) { var go = new GameObject("DarkColonyCanvas", typeof(Canvas), typeof(CanvasScaler), typeof(GraphicRaycaster)); _canvas = go.GetComponent<Canvas>(); }
            _font = Resources.GetBuiltinResource<Font>("LegacyRuntime.ttf"); if (_font == null) _font = Resources.GetBuiltinResource<Font>("Arial.ttf");
            _canvas.renderMode = RenderMode.ScreenSpaceOverlay; _canvas.sortingOrder = 50; CanvasScaler scaler = _canvas.GetComponent<CanvasScaler>(); if (scaler == null) scaler = _canvas.gameObject.AddComponent<CanvasScaler>(); scaler.uiScaleMode = CanvasScaler.ScaleMode.ScaleWithScreenSize; scaler.referenceResolution = new Vector2(1920f, 1080f); scaler.matchWidthOrHeight = 0.5f;
            _uiRoot = _canvas.GetComponent<RectTransform>(); if (FindAnyObjectByType<EventSystem>() == null) new GameObject("EventSystem", typeof(EventSystem), typeof(StandaloneInputModule));
        }
        private RectTransform Rect(GameObject go)
        {
            RectTransform rt = go.GetComponent<RectTransform>(); if (rt == null) rt = go.AddComponent<RectTransform>(); rt.anchorMin = rt.anchorMax = new Vector2(0f, 1f); rt.pivot = new Vector2(0f, 1f); return rt;
        }
        private GameObject Panel(string name, Transform parent, float x, float y, float w, float h, Color color)
        {
            var go = new GameObject(name, typeof(RectTransform), typeof(Image)); go.transform.SetParent(parent, false); RectTransform rt = Rect(go); rt.anchoredPosition = new Vector2(x, -y); rt.sizeDelta = new Vector2(w, h); Image img = go.GetComponent<Image>(); img.color = color; img.raycastTarget = color.a > 0.15f; return go;
        }
        private Text Label(Transform parent, string name, string text, float x, float y, float w, float h, int size = 18, TextAnchor align = TextAnchor.MiddleLeft, Color? color = null)
        {
            var go = new GameObject(name, typeof(RectTransform), typeof(Text)); go.transform.SetParent(parent, false); RectTransform rt = Rect(go); rt.anchoredPosition = new Vector2(x, -y); rt.sizeDelta = new Vector2(w, h);
            Text t = go.GetComponent<Text>(); t.font = _font; t.fontSize = size; t.alignment = align; t.color = color ?? _ink; t.text = text; t.raycastTarget = false; t.horizontalOverflow = HorizontalWrapMode.Wrap; t.verticalOverflow = VerticalWrapMode.Overflow; t.supportRichText = true; return t;
        }
        private static void Shadowed(Text t)
        {
            if (t == null) return; Shadow sh = t.gameObject.AddComponent<Shadow>(); sh.effectColor = new Color(0f, 0f, 0f, 0.55f); sh.effectDistance = new Vector2(1f, -1f); sh.useGraphicAlpha = true;
        }
        private Image Accent(Transform parent, string name, float x, float y, float w, float h, Color color)
        {
            GameObject go = Panel(name, parent, x, y, w, h, color); Image img = go.GetComponent<Image>(); img.raycastTarget = false; return img;
        }
        private Image Diamond(Transform parent, string name, float cx, float cy, float size, Color color)
        {
            var go = new GameObject(name, typeof(RectTransform), typeof(Image)); go.transform.SetParent(parent, false); RectTransform rt = go.GetComponent<RectTransform>(); rt.anchorMin = rt.anchorMax = new Vector2(0f, 1f); rt.pivot = new Vector2(0.5f, 0.5f); rt.anchoredPosition = new Vector2(cx, -cy); rt.sizeDelta = new Vector2(size, size); rt.localRotation = Quaternion.Euler(0f, 0f, 45f); Image img = go.GetComponent<Image>(); img.color = color; img.raycastTarget = false; return img;
        }
        private void Border(GameObject host, float w, float h, Color color, float thickness = 1f, float inset = 0f)
        {
            Accent(host.transform, "EdgeTop", inset, inset, w - inset * 2f, thickness, color); Accent(host.transform, "EdgeBottom", inset, h - inset - thickness, w - inset * 2f, thickness, color); Accent(host.transform, "EdgeLeft", inset, inset, thickness, h - inset * 2f, color); Accent(host.transform, "EdgeRight", w - inset - thickness, inset, thickness, h - inset * 2f, color);
        }
        private void PanelChrome(GameObject host, float w, float h)
        {
            float min = Mathf.Min(w, h), arm = Mathf.Clamp(min * 0.16f, 7f, 28f), thick = min < 70f ? 1f : 1.5f, inset = 2f;
            Border(host, w, h, _frameGold, 1f, 0f); Border(host, w, h, _frameDim, 1f, 4f);
            Accent(host.transform, "FrameTL_H", inset, inset, arm, thick, _goldSoft); Accent(host.transform, "FrameTL_V", inset, inset, thick, arm, _goldSoft);
            Accent(host.transform, "FrameTR_H", w - inset - arm, inset, arm, thick, _goldSoft); Accent(host.transform, "FrameTR_V", w - inset - thick, inset, thick, arm, _goldSoft);
            Accent(host.transform, "FrameBL_H", inset, h - inset - thick, arm, thick, _goldSoft); Accent(host.transform, "FrameBL_V", inset, h - inset - arm, thick, arm, _goldSoft);
            Accent(host.transform, "FrameBR_H", w - inset - arm, h - inset - thick, arm, thick, _goldSoft); Accent(host.transform, "FrameBR_V", w - inset - thick, h - inset - arm, thick, arm, _goldSoft);
            float gem = Mathf.Clamp(arm * 0.26f, 3f, 6f), gx = inset + 2f, gy = inset + 2f;
            Diamond(host.transform, "FrameGemTL", gx + gem * 0.5f, gy + gem * 0.5f, gem, _goldSoft); Diamond(host.transform, "FrameGemTR", w - gx - gem * 0.5f, gy + gem * 0.5f, gem, _goldSoft);
            Diamond(host.transform, "FrameGemBL", gx + gem * 0.5f, h - gy - gem * 0.5f, gem, _goldSoft); Diamond(host.transform, "FrameGemBR", w - gx - gem * 0.5f, h - gy - gem * 0.5f, gem, _goldSoft);
        }
        private static Sprite IconSprite(HudIcon icon)
        {
            if (_iconCache.TryGetValue(icon, out Sprite cached) && cached != null) return cached;
            const int N = 14; string[] rows = IconPattern(icon);
            var tex = new Texture2D(N, N, TextureFormat.RGBA32, false) { name = "dc_icon_" + icon, filterMode = FilterMode.Point, wrapMode = TextureWrapMode.Clamp };
            var px = new Color32[N * N]; Color32 clear = new Color32(255, 255, 255, 0), solid = new Color32(255, 255, 255, 255);
            for (int yy = 0; yy < N; yy++)
            {
                string row = yy < rows.Length ? rows[yy] : ""; int ox = (N - row.Length) / 2;
                for (int xx = 0; xx < N; xx++) { int sx = xx - ox; px[(N - 1 - yy) * N + xx] = sx >= 0 && sx < row.Length && row[sx] == '#' ? solid : clear; }
            }
            tex.SetPixels32(px); tex.Apply(false, false);
            Sprite sp = Sprite.Create(tex, new Rect(0, 0, N, N), new Vector2(0.5f, 0.5f), N, 0, SpriteMeshType.FullRect); sp.name = "dc_icon_" + icon; _iconCache[icon] = sp; return sp;
        }
        private static string[] IconPattern(HudIcon icon)
        {
            switch (icon)
            {
                case HudIcon.Colony: return new[] { "....##....", "...####...", "..######..", ".########.", "##########", "...####...", "..######..", "..#.##.#..", "..#.##.#..", "..#....#..", "..######..", ".........." };
                case HudIcon.Squad: return new[] { "..#....#..", ".###..###.", ".###..###.", "..#....#..", ".###..###.", "##########", "##########", "..........", "..#....#..", ".###..###.", ".###..###.", ".........." };
                case HudIcon.Move: return new[] { ".....#....", ".....##...", ".....###..", "##########", "##########", "##########", ".....###..", ".....##...", ".....#....", "..........", "..........", ".........." };
                case HudIcon.Stop: return new[] { "..........", ".########.", ".########.", ".##....##.", ".##....##.", ".##....##.", ".##....##.", ".##....##.", ".########.", ".########.", "..........", ".........." };
                case HudIcon.Hold: return new[] { "##########", "##########", "###....###", "###....###", "###....###", ".###..###.", ".###..###.", "..######..", "...####...", "....##....", "..........", ".........." };
                case HudIcon.Patrol: return new[] { "....####..", "..##....#.", ".#.......#", ".#........", "#.........", "#.........", "#.........", "#.........", ".#.......#", ".#.......#", "..##....##", "....####.#" };
                case HudIcon.Attack: return new[] { "#........#", "##......##", ".##....##.", "..##..##..", "...####...", "....##....", "....##....", "...####...", "..##..##..", ".##....##.", "##......##", "#........#" };
                case HudIcon.Build: return new[] { "..######..", ".########.", ".########.", "..######..", "....##....", "....##....", "....##....", "....##....", "....##....", "....##....", "...####...", ".........." };
                case HudIcon.Tech: return new[] { "....##....", "#..####..#", "##.####.##", ".########.", "..######..", "##########", "##########", "..######..", ".########.", "##.####.##", "#..####..#", "....##...." };
                case HudIcon.Schedule: return new[] { "...####...", "..#....#..", ".#..##..#.", "#...##...#", "#...##...#", "#...###..#", "#.....#..#", ".#.......#", "..#.....#.", "...####...", "..........", ".........." };
                case HudIcon.Map: return new[] { "..........", ".########.", "#..#...#.#", "#..#...#.#", "#..#...#.#", "#..#...#.#", "#..#...#.#", "#..#...#.#", "#..#...#.#", "#........#", ".########.", ".........." };
                case HudIcon.Calendar: return new[] { "..#....#..", "..#....#..", ".########.", "#........#", "##########", "#........#", "#.##.##..#", "#........#", "#.##.##..#", "#........#", "#.##.##..#", "##########" };
                case HudIcon.Sound: return new[] { "....#.....", "...##.....", "..###.....", "#####..#..", "#####...#.", "#####.....", "..###...#.", "...##...#.", "....#.....", "..........", "..........", ".........." };
                case HudIcon.Food: return new[] { ".......##.", "......###.", ".....##.##", "....##..##", "...##..##.", "...##.##..", "..###.#...", "..###.....", ".###......", ".##.......", "#.........", ".........." };
                case HudIcon.Wood: return new[] { "..........", ".########.", ".#..##..#.", ".#..##..#.", ".########.", "..........", ".########.", "#...##...#", "#...##...#", "##########", "..........", ".........." };
                case HudIcon.Stone: return new[] { "..........", "...####...", "..######..", ".########.", ".###..###.", "##########", "#####.###.", ".########.", "..######..", "...####...", "..........", ".........." };
                case HudIcon.Iron: return new[] { ".....#....", "....###...", "..#####...", ".#######..", ".###..##..", "########..", "########..", ".######...", "..####....", "..........", "..........", ".........." };
                case HudIcon.Planks: return new[] { "..........", "#..#..#...", "#..#..#..#", "#..#..#..#", "#..#..#..#", "#..#..#..#", "#..#..#..#", "#..#..#..#", "#..#..#..#", "#..#..#..#", "..........", ".........." };
                case HudIcon.Coal: return new[] { "..........", "....###...", "...#####..", "..######..", "..######..", "...####...", "......###.", ".....#####", "......###.", "..........", "..........", ".........." };
                case HudIcon.Ingot: return new[] { "..........", "..........", "...#####..", "..#######.", ".#########", ".#########", "..........", "...#####..", "..#######.", ".#########", "..........", ".........." };
                default: return new[] { "....##....", "....##....", "...####...", "....##....", "....##....", "...####...", "..######..", ".########.", "##########", "##########", ".########.", "..######.." };
            }
        }
        private static Image AddIcon(Transform parent, HudIcon icon, float cx, float cy, float size, Color color)
        {
            var go = new GameObject("Icon_" + icon, typeof(RectTransform), typeof(Image)); go.transform.SetParent(parent, false); RectTransform rt = go.GetComponent<RectTransform>(); rt.anchorMin = rt.anchorMax = new Vector2(0f, 1f); rt.pivot = new Vector2(0.5f, 0.5f); rt.anchoredPosition = new Vector2(cx, -cy); rt.sizeDelta = new Vector2(size, size);
            Image img = go.GetComponent<Image>(); img.sprite = IconSprite(icon); img.color = color; img.raycastTarget = false; img.preserveAspect = true; return img;
        }
        private Button CommandButton(Transform parent, string name, string label, float x, float y, float w, float h, UnityAction onClick, HudIcon icon, Color? bg = null)
        {
            Button b = Button(parent, name, label, x, y, w, h, onClick, 12, bg, _ink); Text t = b.GetComponentInChildren<Text>();
            if (t != null) { t.rectTransform.anchoredPosition = new Vector2(4f, -(h - 22f)); t.rectTransform.sizeDelta = new Vector2(w - 8f, 21f); t.alignment = TextAnchor.MiddleCenter; t.fontSize = 12; }
            AddIcon(b.transform, icon, w * 0.5f, 10f, 16f, _gold); return b;
        }
        private Button IconButton(Transform parent, string name, HudIcon icon, float x, float y, float w, float h, UnityAction onClick, float iconSize, Color? bg = null)
        {
            Button b = Button(parent, name, "", x, y, w, h, onClick, 12, bg, _ink); Text t = b.GetComponentInChildren<Text>(); if (t != null) t.gameObject.SetActive(false);
            AddIcon(b.transform, icon, w * 0.5f, h * 0.5f, iconSize, _gold); return b;
        }
        private Text Header(GameObject host, float w, string title, int titleSize = 23, float rightPadding = 24f, float headerHeight = 47f)
        {
            const float hy = 5f; float hx = 6f, hw = w - 12f;
            Accent(host.transform, "HeaderBg", hx, hy, hw, headerHeight, _headerColor); Accent(host.transform, "HeaderSeam", hx, hy + headerHeight, hw, 1f, _border); float accentH = Mathf.Min(24f, headerHeight - 20f); Accent(host.transform, "HeaderAccent", 12f, hy + (headerHeight - accentH) * 0.5f, 3f, accentH, _gold);
            Text t = Label(host.transform, "Title", title, 24f, hy + (headerHeight - 32f) * 0.5f, w - 24f - rightPadding, 32f, titleSize, TextAnchor.MiddleLeft, _gold); t.fontStyle = FontStyle.Bold; Shadowed(t); return t;
        }
        private static Color BlockColor(string block) { switch (block) { case "work": return Rgb(0x7a5622); case "sleep": return Rgb(0x33415a); case "rest": return Rgb(0x4b5a33); default: return Rgb(0x2a2520); } }
        private void LegendChip(Transform parent, float x, string label, Color color)
        {
            GameObject sw = Panel("LegendSwatch_" + label, parent, x, 116f, 10f, 12f, color); sw.GetComponent<Image>().raycastTarget = false; Border(sw, 10f, 12f, _border, 1f, 0f); Label(parent, "LegendLabel_" + label, label, x + 15f, 109f, 70f, 24f, 11, TextAnchor.MiddleLeft, _muted);
        }
        private Button Button(Transform parent, string name, string label, float x, float y, float w, float h, UnityAction onClick, int fontSize = 18, Color? bg = null, Color? fg = null, TextAnchor align = TextAnchor.MiddleCenter)
        {
            GameObject go = Panel(name, parent, x, y, w, h, bg ?? _buttonColor); Image img = go.GetComponent<Image>(); img.raycastTarget = true; Border(go, w, h, _border, 1f, 0f); Accent(go.transform, "BtnGloss", 2f, 1f, w - 4f, 1f, Rgb(0xf6ecd6, 0.10f)); Accent(go.transform, "BtnShade", 2f, h - 3f, w - 4f, 2f, Rgb(0x000000, 0.26f));
            Button b = go.AddComponent<Button>(); b.targetGraphic = img; ColorBlock cb = b.colors; cb.normalColor = Color.white; cb.highlightedColor = new Color(1.16f, 1.08f, 0.94f, 1f); cb.pressedColor = new Color(0.78f, 0.68f, 0.56f, 1f); cb.selectedColor = new Color(1.10f, 1.05f, 0.94f, 1f); cb.disabledColor = new Color(0.48f, 0.46f, 0.42f, 0.6f); cb.colorMultiplier = 1f; cb.fadeDuration = 0.08f; b.colors = cb; b.navigation = new Navigation { mode = Navigation.Mode.None };
            if (onClick != null) b.onClick.AddListener(onClick); b.onClick.AddListener(() => { if (_ctx != null && _ctx.audioManager != null) _ctx.audioManager.PlaySfx(); });
            bool left = align == TextAnchor.MiddleLeft; Label(go.transform, "Label", label, left ? 12f : 4f, 0f, left ? w - 24f : w - 8f, h, fontSize, align, fg ?? _ink); return b;
        }
        private void SetButtonState(Button b, bool active)
        {
            if (b == null) return; b.GetComponent<Image>().color = active ? WarmActive : SpeedIdle; Text t = b.GetComponentInChildren<Text>(); if (t != null) { t.color = active ? _inkHot : _ink; t.fontStyle = active ? FontStyle.Bold : FontStyle.Normal; }
            Image gloss = b.transform.Find("BtnGloss")?.GetComponent<Image>(); if (gloss != null) gloss.color = active ? Rgb(0xffc47a, 0.28f) : Rgb(0xf6ecd6, 0.10f);
        }
        private void SetButtonLabel(Button b, string label) { Text t = b.GetComponentInChildren<Text>(); if (t != null) t.text = label; }
        private GameObject Window(string name, float x, float y, float w, float h, string title)
        {
            GameObject go = Panel(name, _uiRoot, x, y, w, h, _windowColor); PanelChrome(go, w, h); Accent(go.transform, "TopGold", 0f, 0f, w, 3f, _goldSoft); Accent(go.transform, "TopGoldHot", 0f, 0f, w, 1f, _gold); Header(go, w, title, 23, 76f, 47f);
            Button(go.transform, "Close", "×", w - 46f, 11f, 32f, 30f, () => go.SetActive(false), 20, null, _gold); go.SetActive(false); return go;
        }
        private void BuildTopBar()
        {
            _topBar = Panel("TopBar", _uiRoot, 0f, 0f, 1920f, 110f, new Color(0f, 0f, 0f, 0f)); _topBar.GetComponent<Image>().raycastTarget = false;
            _mapButton = IconButton(_topBar.transform, "MapButton", HudIcon.Map, 16f, 17f, 66f, 61f, () => _ctx.ToggleMapView(), 31f, _cardColor); Label(_mapButton.transform, "MapHotkey", "Tab", 0f, 43f, 66f, 16f, 9, TextAnchor.MiddleCenter, _goldDim);
            IconButton(_topBar.transform, "CalendarButton", HudIcon.Calendar, 98f, 19f, 75f, 57f, ToggleScheduleWindow, 31f, _cardColor);

            GameObject counters = Panel("SectorCounters", _topBar.transform, 190f, 20f, 180f, 55f, _cardColor); counters.GetComponent<Image>().raycastTarget = false; PanelChrome(counters, 180f, 55f);
            AddIcon(counters.transform, HudIcon.Ingot, 30f, 16f, 20f, _gold); AddIcon(counters.transform, HudIcon.Food, 90f, 16f, 20f, Rgb(0x9fbd6a)); AddIcon(counters.transform, HudIcon.Squad, 150f, 16f, 20f, Rgb(0x7fb0d8));
            _topCounterTexts[0] = Label(counters.transform, "GoldCount", "0", 2f, 25f, 56f, 24f, 16, TextAnchor.MiddleCenter, _inkHot); _topCounterTexts[1] = Label(counters.transform, "FoodCount", "0", 62f, 25f, 56f, 24f, 16, TextAnchor.MiddleCenter, _inkHot); _topCounterTexts[2] = Label(counters.transform, "ColonistCount", "0", 122f, 25f, 56f, 24f, 16, TextAnchor.MiddleCenter, _inkHot);
            Accent(counters.transform, "CounterSep1", 60f, 10f, 1f, 35f, _borderSoft); Accent(counters.transform, "CounterSep2", 120f, 10f, 1f, 35f, _borderSoft);

            GameObject research = Panel("ResearchPanel", _topBar.transform, 734f, 19f, 482f, 75f, _windowColor); research.GetComponent<Image>().raycastTarget = false; PanelChrome(research, 482f, 75f); Accent(research.transform, "TopGold", 0f, 0f, 482f, 2f, _goldSoft);
            Label(research.transform, "ResearchHeader", "ИССЛЕДОВАНИЕ", 16f, 7f, 300f, 18f, 11, TextAnchor.MiddleLeft, _gold).fontStyle = FontStyle.Bold;
            _researchText = Label(research.transform, "ResearchProgress", "—", 16f, 26f, 450f, 23f, 15, TextAnchor.MiddleLeft, _inkHot);
            GameObject researchTrack = Panel("ResearchTrack", research.transform, 16f, 55f, 450f, 10f, _fieldColor); researchTrack.GetComponent<Image>().raycastTarget = false; Border(researchTrack, 450f, 10f, _border, 1f, 0f);
            GameObject researchFillGo = Panel("ResearchFill", research.transform, 18f, 57f, 446f, 6f, _goldSoft); _researchFill = researchFillGo.GetComponent<Image>(); _researchFill.type = Image.Type.Filled; _researchFill.fillMethod = Image.FillMethod.Horizontal; _researchFill.fillAmount = 0f; _researchFill.raycastTarget = false;
            Image researchBg = research.GetComponent<Image>(); researchBg.raycastTarget = true; Button researchButton = research.AddComponent<Button>(); researchButton.targetGraphic = researchBg; researchButton.transition = Selectable.Transition.None; researchButton.navigation = new Navigation { mode = Navigation.Mode.None }; researchButton.onClick.AddListener(ToggleTechWindow);

            GameObject timePanel = Panel("TimePausePanel", _topBar.transform, 1650f, 16f, 233f, 64f, _windowColor); PanelChrome(timePanel, 233f, 64f); Accent(timePanel.transform, "TopGold", 0f, 0f, 233f, 2f, _goldSoft);
            _dateText = Label(timePanel.transform, "DateText", "", 6f, 4f, 82f, 56f, 11, TextAnchor.MiddleLeft, _ink); _dateText.lineSpacing = 0.92f;
            _speedButtons = new Button[4];
            _speedButtons[0] = Button(timePanel.transform, "Pause", "Пауза", 90f, 10f, 50f, 44f, () => _ctx.TogglePause(), 10);
            _speedButtons[1] = Button(timePanel.transform, "Speed1", "1x", 143f, 10f, 26f, 44f, () => _ctx.SetSpeed(1), 10);
            _speedButtons[2] = Button(timePanel.transform, "Speed2", "2x", 171f, 10f, 26f, 44f, () => _ctx.SetSpeed(2), 10);
            _speedButtons[3] = Button(timePanel.transform, "Speed3", "3x", 199f, 10f, 26f, 44f, () => _ctx.SetSpeed(3), 10);
            _btnAudio = IconButton(_topBar.transform, "AudioButton", HudIcon.Sound, 382f, 31f, 40f, 40f, ToggleAudioWindow, 24f, _cardColor);
        }
        private void BuildBottomBar()
        {
            _bottomBar = Panel("BottomBar", _uiRoot, 0f, 920f, 1920f, 160f, new Color(0f, 0f, 0f, 0f)); RectTransform brt = _bottomBar.GetComponent<RectTransform>(); brt.anchorMin = brt.anchorMax = new Vector2(0.5f, 0f); brt.pivot = new Vector2(0.5f, 0f); brt.anchoredPosition = new Vector2(0f, 12f); brt.sizeDelta = new Vector2(1920f, 160f); _bottomBar.GetComponent<Image>().raycastTarget = false;

            _squadPanel = Panel("SquadPanel", _bottomBar.transform, 27f, 77f, 427f, 69f, _windowColor); PanelChrome(_squadPanel, 427f, 69f); Accent(_squadPanel.transform, "TopGold", 0f, 0f, 427f, 2f, _goldSoft);
            Label(_squadPanel.transform, "SquadTitle", "ОТРЯДЫ", 14f, 3f, 120f, 17f, 10, TextAnchor.MiddleLeft, _gold).fontStyle = FontStyle.Bold;
            _btnSquad = Button(_squadPanel.transform, "SquadWindowButton", "Все", 363f, 2f, 54f, 17f, ToggleSquadWindow, 9);
            _squadCreateSmallButton = Button(_squadPanel.transform, "SquadCreateSmall", "+ Отряд", 268f, 2f, 90f, 17f, OnFormSquad, 9);
            _squadPrevButton = Button(_squadPanel.transform, "SquadPrev", "‹", 4f, 24f, 24f, 40f, () => ShiftSquadHud(-1), 16);
            _squadNextButton = Button(_squadPanel.transform, "SquadNext", "›", 399f, 24f, 24f, 40f, () => ShiftSquadHud(1), 16);
            GameObject squadContentGo = Panel("SquadHudContent", _squadPanel.transform, 30f, 20f, 365f, 46f, new Color(0f, 0f, 0f, 0f)); _squadHudContent = Rect(squadContentGo); _squadHudContent.sizeDelta = new Vector2(365f, 46f);
            _squadCreateButton = Button(_bottomBar.transform, "SquadCreateHud", "", 27f, 96f, 300f, 40f, OnFormSquad, 13, Rgb(0x3a1b17, 0.98f), _inkHot, TextAnchor.MiddleCenter);
            _squadCreateButton.gameObject.SetActive(false); _squadCreateSmallButton.gameObject.SetActive(false);

            GameObject ordersPanel = Panel("OrdersPanel", _bottomBar.transform, 485f, 78f, 355f, 66f, _windowColor); PanelChrome(ordersPanel, 355f, 66f); Accent(ordersPanel.transform, "TopGold", 0f, 0f, 355f, 2f, _goldSoft);
            _btnMove = CommandButton(ordersPanel.transform, "MoveButton", "Идти", 9f, 8f, 65f, 50f, CommandMove, HudIcon.Move);
            _btnStop = CommandButton(ordersPanel.transform, "StopButton", "Стоп", 77f, 8f, 65f, 50f, () => SendUnitOrder("stop"), HudIcon.Stop);
            _btnHold = CommandButton(ordersPanel.transform, "HoldButton", "Держать", 145f, 8f, 65f, 50f, () => SendUnitOrder("hold_position"), HudIcon.Hold);
            _btnPatrol = CommandButton(ordersPanel.transform, "PatrolButton", "Патруль", 213f, 8f, 65f, 50f, CommandPatrol, HudIcon.Patrol);
            _btnAttack = CommandButton(ordersPanel.transform, "AttackButton", "Атака", 281f, 8f, 65f, 50f, CommandAttack, HudIcon.Attack, Rgb(0x3a1b17, 0.98f));

            GameObject actionPanel = Panel("ActionPanel", _bottomBar.transform, 1156f, 83f, 354f, 69f, _windowColor); PanelChrome(actionPanel, 354f, 69f); Accent(actionPanel.transform, "TopGold", 0f, 0f, 354f, 2f, _goldSoft);
            _btnBuild = CommandButton(actionPanel.transform, "BuildButton", "Строительство", 10f, 8f, 108f, 52f, ToggleBuildWindow, HudIcon.Build);
            _btnTech = CommandButton(actionPanel.transform, "TechButton", "Технологии", 122f, 8f, 108f, 52f, ToggleTechWindow, HudIcon.Tech);
            _btnSchedule = CommandButton(actionPanel.transform, "ManageButton", "Управление", 234f, 8f, 108f, 52f, ToggleScheduleWindow, HudIcon.Schedule);

            BuildJournal(_bottomBar.transform);

            GameObject selectionStrip = Panel("SelectionStrip", _bottomBar.transform, 1554f, 112f, 357f, 45f, _windowColor); PanelChrome(selectionStrip, 357f, 45f); Accent(selectionStrip.transform, "TopGold", 0f, 0f, 357f, 2f, _goldSoft);
            _selectionText = Label(selectionStrip.transform, "SelectionText", "", 12f, 0f, 333f, 45f, 11, TextAnchor.MiddleLeft, _muted); _selectionText.verticalOverflow = VerticalWrapMode.Truncate;
        }
        private void BuildJournal(Transform parent)
        {
            GameObject journal = Panel("JournalPanel", parent, 1529f, -110f, 383f, 183f, _windowColor); PanelChrome(journal, 383f, 183f);
            Accent(journal.transform, "TopGold", 0f, 0f, 383f, 2f, _goldSoft); Accent(journal.transform, "LeftAccent", 0f, 0f, 3f, 183f, _gold);
            Diamond(journal.transform, "JournalMark", 15f, 16f, 5.5f, _goldSoft);
            Text jt = Label(journal.transform, "JournalTitle", "ЖУРНАЛ", 25f, 7f, 170f, 20f, 12, TextAnchor.MiddleLeft, _gold); jt.fontStyle = FontStyle.Bold; Shadowed(jt);
            _journalTabButtons = new Button[2];
            _journalTabButtons[0] = Button(journal.transform, "JournalTabColony", "Колония", 10f, 29f, 112f, 24f, () => { _journalTab = 0; _uiDirty(); }, 11);
            _journalTabButtons[1] = Button(journal.transform, "JournalTabNews", "Новости", 126f, 29f, 112f, 24f, () => { _journalTab = 1; _uiDirty(); }, 11);
            Accent(journal.transform, "JournalRule", 12f, 57f, 358f, 1f, _border);
            _journalText = Label(journal.transform, "JournalText", "", 12f, 61f, 357f, 112f, 12, TextAnchor.UpperLeft, _ink); _journalText.verticalOverflow = VerticalWrapMode.Truncate; _journalText.lineSpacing = 1.04f;
            if (_journalEvents.Count == 0) { _journalEvents.Add(new JournalEntry { Seq = ++_journalSeq, Tag = "КОЛОНИЯ", Text = _lastNotice, Color = Rgb(0x8a9a5c) }); }
        }
        private void BuildMapBar()
        {
            _mapTabsBar = Panel("MapTabsBar", _uiRoot, 18f, 1006f, 520f, 66f, _windowColor); PanelChrome(_mapTabsBar, 520f, 66f); Accent(_mapTabsBar.transform, "TopGold", 0f, 0f, 520f, 3f, _goldSoft); Accent(_mapTabsBar.transform, "TopGoldHot", 0f, 0f, 520f, 1f, _gold);
            _mapTabButtons = new Button[3]; for (int i = 0; i < 3; i++) { int idx = i; _mapTabButtons[i] = Button(_mapTabsBar.transform, "Tab_" + StrategyNames[i], StrategyNames[i], 8f + i * 166f, 11f, 158f, 44f, () => { _strategyTab = idx; RefreshStrategy(); }, 15); } _mapTabsBar.SetActive(false);
        }
        private void BuildInspector()
        {
            _inspectorPanel = Panel("Inspector", _uiRoot, 1500f, 96f, 402f, 680f, _windowColor); PanelChrome(_inspectorPanel, 402f, 680f); Accent(_inspectorPanel.transform, "TopGold", 0f, 0f, 402f, 3f, _goldSoft); Accent(_inspectorPanel.transform, "TopGoldHot", 0f, 0f, 402f, 1f, _gold); _inspectorTitle = Header(_inspectorPanel, 402f, "Инспектор", 22, 16f, 47f);
            _inspectorText = Label(_inspectorPanel.transform, "Body", "", 16f, 57f, 370f, 610f, 17, TextAnchor.UpperLeft, _ink); _inspectorText.lineSpacing = 1.02f;
            BuildBuildingPanel();
            BuildColonistCard();
        }
        private void BuildBuildingPanel()
        {
            _buildingPanel = Panel("BuildingPanel", _inspectorPanel.transform, 10f, 54f, 382f, 616f, new Color(0f, 0f, 0f, 0f));
            _buildingTitle = Label(_buildingPanel.transform, "BuildingTitle", "", 6f, 2f, 370f, 28f, 20, TextAnchor.MiddleLeft, _gold); _buildingTitle.fontStyle = FontStyle.Bold;
            _buildingSub = Label(_buildingPanel.transform, "BuildingSub", "", 6f, 31f, 370f, 22f, 12, TextAnchor.MiddleLeft, _muted);
            _buildingProgressLabel = Label(_buildingPanel.transform, "BuildingProgressLabel", "", 6f, 58f, 270f, 22f, 12, TextAnchor.MiddleLeft, _ink); _buildingProgressText = Label(_buildingPanel.transform, "BuildingProgressText", "", 278f, 58f, 98f, 22f, 12, TextAnchor.MiddleRight, _gold);
            GameObject pb = Panel("BuildingProgressTrack", _buildingPanel.transform, 6f, 82f, 370f, 16f, _fieldColor); pb.GetComponent<Image>().raycastTarget = false; Border(pb, 370f, 16f, _border, 1f, 0f);
            GameObject pf = Panel("BuildingProgressFill", _buildingPanel.transform, 8f, 84f, 366f, 12f, _goldSoft); _buildingProgressFill = pf.GetComponent<Image>(); _buildingProgressFill.type = Image.Type.Filled; _buildingProgressFill.fillMethod = Image.FillMethod.Horizontal; _buildingProgressFill.fillAmount = 0f; _buildingProgressFill.raycastTarget = false;
            Label(_buildingPanel.transform, "BuildingWorkersLabel", "РАБОЧИЕ", 6f, 106f, 180f, 22f, 11, TextAnchor.MiddleLeft, _gold).fontStyle = FontStyle.Bold;
            _buildingStaffButton = Button(_buildingPanel.transform, "BuildingStaff", "Нанять / заменить", 244f, 105f, 132f, 24f, OnStaffBuildingClick, 10);
            _buildingWorkerContent = Rect(Panel("BuildingWorkers", _buildingPanel.transform, 6f, 132f, 370f, 76f, new Color(0f, 0f, 0f, 0f)));
            Label(_buildingPanel.transform, "BuildingRecipesLabel", "РЕЦЕПТЫ", 6f, 214f, 180f, 22f, 11, TextAnchor.MiddleLeft, _gold).fontStyle = FontStyle.Bold;
            GameObject scrollGo = Panel("BuildingRecipeScroll", _buildingPanel.transform, 6f, 238f, 370f, 246f, new Color(0f, 0f, 0f, 0f)); _buildingRecipeScroll = scrollGo.AddComponent<ScrollRect>(); _buildingRecipeScroll.horizontal = false; _buildingRecipeScroll.vertical = true; _buildingRecipeScroll.movementType = ScrollRect.MovementType.Clamped; _buildingRecipeScroll.inertia = true; _buildingRecipeScroll.decelerationRate = 0.12f; _buildingRecipeScroll.scrollSensitivity = 24f;
            GameObject vGo = Panel("Viewport", scrollGo.transform, 0f, 0f, 356f, 246f, new Color(0f, 0f, 0f, 0f)); vGo.AddComponent<RectMask2D>(); RectTransform vrt = vGo.GetComponent<RectTransform>(); vrt.anchoredPosition = Vector2.zero; vrt.sizeDelta = new Vector2(356f, 246f);
            GameObject cGo = new GameObject("Content", typeof(RectTransform)); cGo.transform.SetParent(vGo.transform, false); RectTransform crt = cGo.GetComponent<RectTransform>(); crt.anchorMin = new Vector2(0f, 1f); crt.anchorMax = new Vector2(1f, 1f); crt.pivot = new Vector2(0.5f, 1f); crt.anchoredPosition = Vector2.zero; crt.sizeDelta = new Vector2(0f, 246f); _buildingRecipeContent = crt;
            _buildingRecipeScroll.viewport = vrt; _buildingRecipeScroll.content = crt;
            GameObject sbGo = Panel("VerticalScrollbar", scrollGo.transform, 360f, 0f, 8f, 246f, _fieldColor); Scrollbar sb = sbGo.AddComponent<Scrollbar>(); sb.direction = Scrollbar.Direction.BottomToTop; sb.navigation = new Navigation { mode = Navigation.Mode.None };
            GameObject slide = Panel("SlidingArea", sbGo.transform, 0f, 0f, 8f, 246f, new Color(0f, 0f, 0f, 0f)); RectTransform srt = slide.GetComponent<RectTransform>(); srt.anchorMin = Vector2.zero; srt.anchorMax = Vector2.one; srt.offsetMin = new Vector2(1f, 1f); srt.offsetMax = new Vector2(-1f, -1f);
            GameObject handle = Panel("Handle", slide.transform, 0f, 0f, 6f, 60f, _goldSoft); RectTransform hrt = handle.GetComponent<RectTransform>(); hrt.anchorMin = Vector2.zero; hrt.anchorMax = Vector2.one; hrt.offsetMin = Vector2.zero; hrt.offsetMax = Vector2.zero; sb.handleRect = hrt; sb.targetGraphic = handle.GetComponent<Image>(); _buildingRecipeScroll.verticalScrollbar = sb; _buildingRecipeScroll.verticalScrollbarVisibility = ScrollRect.ScrollbarVisibility.AutoHide; _buildingRecipeScroll.verticalScrollbarSpacing = 4f;
            _buildingStopButton = Button(_buildingPanel.transform, "BuildingStop", "Стоп", 6f, 500f, 120f, 38f, OnStopBuildingClick, 13);
            _buildingMoveButton = Button(_buildingPanel.transform, "BuildingMove", "Перенести", 132f, 500f, 120f, 38f, OnStartMoveBuildingClick, 13);
            _buildingDismantleButton = Button(_buildingPanel.transform, "BuildingDismantle", "Разрушить", 258f, 500f, 114f, 38f, OnDismantleBuildingClick, 13, Rgb(0x3a1b17, 0.98f));
            _buildingHint = Label(_buildingPanel.transform, "BuildingHint", "", 6f, 544f, 370f, 62f, 11, TextAnchor.UpperLeft, _muted); _buildingHint.lineSpacing = 1.02f;
            _buildingPanel.SetActive(false);
        }
        private void BuildColonistCard()
        {
            const float W = 282f, H = 386f;
            _colonistCard = Panel("ColonistCard", _uiRoot, 27f, 552f, W, H, _windowColor); _colonistCardRt = _colonistCard.GetComponent<RectTransform>(); _colonistCardHome = new Vector2(27f, -552f);
            PanelChrome(_colonistCard, W, H); Accent(_colonistCard.transform, "TopGold", 0f, 0f, W, 3f, _goldSoft); Accent(_colonistCard.transform, "TopGoldHot", 0f, 0f, W, 1f, _gold);

            GameObject titleBar = Panel("ColonistTitleBar", _colonistCard.transform, 0f, -30f, W, 28f, _headerColor); PanelChrome(titleBar, W, 28f);
            Text ct = Label(titleBar.transform, "CardTitle", "Колонист", 10f, 4f, 94f, 20f, 16, TextAnchor.MiddleLeft, _gold); ct.fontStyle = FontStyle.Bold; Shadowed(ct);
            Button drag = Button(titleBar.transform, "CardDragHandle", "перетащить", 106f, 3f, 96f, 22f, null, 10, null, _goldSoft);
            Button reset = Button(titleBar.transform, "CardReset", "сброс", 204f, 3f, 68f, 22f, ResetColonistCardPosition, 10, null, _goldSoft);
            AttachCardDrag(drag, _colonistCardRt, W, H + 30f);

            Panel("PortraitWell", _colonistCard.transform, 18f, 69f, 103f, 122f, _fieldColor).GetComponent<Image>().raycastTarget = false;
            _colonistPortraitRT = new RenderTexture(206, 244, 16, RenderTextureFormat.ARGB32) { name = "ColonistPortraitRT", antiAliasing = 2, filterMode = FilterMode.Bilinear, wrapMode = TextureWrapMode.Clamp }; _colonistPortraitRT.Create();
            GameObject portraitGo = new GameObject("PortraitImage", typeof(RectTransform), typeof(RawImage)); portraitGo.transform.SetParent(_colonistCard.transform, false); RectTransform prt = Rect(portraitGo); prt.anchoredPosition = new Vector2(24f, -74f); prt.sizeDelta = new Vector2(91f, 112f);
            _colonistPortrait = portraitGo.GetComponent<RawImage>(); _colonistPortrait.texture = _colonistPortraitRT; _colonistPortrait.color = Color.white; _colonistPortrait.raycastTarget = false;
            _portraitFrameTexture = BuildPortraitArchTexture(206, 244); _portraitFrameSprite = Sprite.Create(_portraitFrameTexture, new Rect(0f, 0f, 206f, 244f), new Vector2(0.5f, 0.5f), 100f);
            GameObject archGo = new GameObject("PortraitArchFrame", typeof(RectTransform), typeof(Image)); archGo.transform.SetParent(_colonistCard.transform, false); RectTransform art = Rect(archGo); art.anchoredPosition = new Vector2(18f, -69f); art.sizeDelta = new Vector2(103f, 122f);
            Image arch = archGo.GetComponent<Image>(); arch.sprite = _portraitFrameSprite; arch.color = Color.white; arch.raycastTarget = false; arch.preserveAspect = false;
            GameObject genderGo = Panel("GenderBadge", _colonistCard.transform, 96f, 162f, 26f, 24f, _fieldColor); genderGo.GetComponent<Image>().raycastTarget = false; Border(genderGo, 26f, 24f, _border, 1f, 0f); _genderBadge = Label(genderGo.transform, "GenderGlyph", "—", 0f, 0f, 26f, 24f, 13, TextAnchor.MiddleCenter, _gold).GetComponent<Text>();

            _colonistName = Label(_colonistCard.transform, "Name", "", 41f, 10f, 197f, 30f, 18, TextAnchor.MiddleLeft, _inkHot); _colonistName.fontStyle = FontStyle.Bold; _colonistName.lineSpacing = 1.0f;
            _colonistAction = Label(_colonistCard.transform, "Action", "", 146f, 70f, 108f, 25f, 11, TextAnchor.MiddleLeft, _muted); _colonistAction.verticalOverflow = VerticalWrapMode.Truncate;
            Label(_colonistCard.transform, "ActionProgressCaption", "ПРОГРЕСС", 140f, 111f, 127f, 10f, 8, TextAnchor.UpperLeft, _faint);
            GameObject progressTrack = Panel("ActionProgressTrack", _colonistCard.transform, 140f, 122f, 127f, 11f, _fieldColor); progressTrack.GetComponent<Image>().raycastTarget = false; Border(progressTrack, 127f, 11f, _border, 1f, 0f);
            GameObject progressFillGo = Panel("ActionProgressFill", _colonistCard.transform, 142f, 124f, 123f, 7f, _goldSoft); _actionProgressFill = progressFillGo.GetComponent<Image>(); _actionProgressFill.type = Image.Type.Filled; _actionProgressFill.fillMethod = Image.FillMethod.Horizontal; _actionProgressFill.fillAmount = 0f; _actionProgressFill.raycastTarget = false;

            string[] needNames = { "Здоровье", "Голод", "Радость", "Усталость" }; Color[] needCols = { Rgb(0xb8432f), Rgb(0xd99a4e), Rgb(0x8a9a5c), Rgb(0x8c86a8) }; float[] needY = { 234f, 276f, 316f, 353f }; float[] needH = { 14f, 14f, 14f, 10f }; _needBars = new Image[4]; _needValueTexts = new Text[4];
            for (int i = 0; i < 4; i++)
            {
                float ry = needY[i], th = needH[i]; Label(_colonistCard.transform, "NeedName_" + i, needNames[i], 18f, ry, 76f, 24f, 12, TextAnchor.MiddleLeft, _ink);
                GameObject track = Panel("NeedBg_" + i, _colonistCard.transform, 98f, ry + 5f, 108f, th, _fieldColor); track.GetComponent<Image>().raycastTarget = false; Border(track, 108f, th, _border, 1f, 0f); Accent(track.transform, "TrackShade", 1f, 1f, 106f, 1f, Rgb(0x000000, 0.55f));
                GameObject fillGo = Panel("NeedFill_" + i, _colonistCard.transform, 100f, ry + 7f, 104f, Mathf.Max(4f, th - 4f), needCols[i]); Image fi = fillGo.GetComponent<Image>(); fi.type = Image.Type.Filled; fi.fillMethod = Image.FillMethod.Horizontal; fi.fillAmount = 0f; fi.raycastTarget = false; _needBars[i] = fi;
                _needValueTexts[i] = Label(_colonistCard.transform, "NeedValue_" + i, "0%", 208f, ry, 40f, 24f, 11, TextAnchor.MiddleRight, _muted);
            }

            string[] tabNames = { "Обзор", "Навыки", "Работы", "График" };
            for (int i = 0; i < 4; i++) { int ti = i; _colonistTabs[i] = Button(_colonistCard.transform, "ColonistTab_" + i, tabNames[i], 140f + (i % 2) * 66f, 143f + (i / 2) * 27f, 62f, 24f, () => { _colonistTab = _colonistTab == ti ? -1 : ti; if (_colonistScrollRect != null) _colonistScrollRect.verticalNormalizedPosition = 1f; RefreshInspector(); }, 10); }

            GameObject toggleGo = Panel("HealthBarToggle", _colonistCard.transform, 140f, 198f, 128f, 28f, new Color(0f, 0f, 0f, 0f)); toggleGo.GetComponent<Image>().raycastTarget = true;
            GameObject boxGo = Panel("HealthCheckBox", toggleGo.transform, 0f, 4f, 16f, 16f, _fieldColor); Border(boxGo, 16f, 16f, _border, 1f, 0f); GameObject checkGo = Panel("Check", boxGo.transform, 3f, 3f, 10f, 10f, _goldSoft); Image ci = checkGo.GetComponent<Image>(); ci.raycastTarget = false;
            _healthBarToggle = toggleGo.AddComponent<Toggle>(); _healthBarToggle.targetGraphic = boxGo.GetComponent<Image>(); _healthBarToggle.graphic = ci; _healthBarToggle.toggleTransition = Toggle.ToggleTransition.None; _healthBarToggle.isOn = _ctx.worldRenderer == null || _ctx.worldRenderer.ShowUnitHealthBars; _healthBarToggle.onValueChanged.AddListener(OnHealthBarToggle);
            Text ht = Label(toggleGo.transform, "HealthBarToggleLabel", "Полоска здоровья\nнад колонистом", 20f, 0f, 108f, 28f, 9, TextAnchor.MiddleLeft, _ink); ht.lineSpacing = 0.92f; ht.raycastTarget = false;

            BuildColonistDetails(); EnsurePortraitRig(); _colonistCard.SetActive(false);
        }
        private void BuildColonistDetails()
        {
            const float W = 282f, H = 360f;
            _colonistDetails = Panel("ColonistDetails", _colonistCard.transform, 0f, -394f, W, H, _windowColor); PanelChrome(_colonistDetails, W, H); Accent(_colonistDetails.transform, "TopGold", 0f, 0f, W, 2f, _goldSoft);
            Header(_colonistDetails, W, "Подробности", 18, 44f, 36f);
            Button(_colonistDetails.transform, "DetailsClose", "×", W - 44f, 4f, 32f, 28f, () => { _colonistTab = -1; _colonistDetails.SetActive(false); RefreshInspector(); }, 18, null, _gold);
            GameObject scrollGo = Panel("ColonistScroll", _colonistDetails.transform, 10f, 44f, 254f, _colonistViewportHeight, new Color(0f, 0f, 0f, 0f)); _colonistScrollRect = scrollGo.AddComponent<ScrollRect>(); _colonistScrollRect.horizontal = false; _colonistScrollRect.vertical = true; _colonistScrollRect.movementType = ScrollRect.MovementType.Clamped; _colonistScrollRect.inertia = true; _colonistScrollRect.decelerationRate = 0.12f; _colonistScrollRect.scrollSensitivity = 22f;
            GameObject viewportGo = Panel("Viewport", scrollGo.transform, 0f, 0f, 240f, _colonistViewportHeight, new Color(0f, 0f, 0f, 0f)); viewportGo.AddComponent<RectMask2D>(); RectTransform vrt = viewportGo.GetComponent<RectTransform>(); vrt.anchoredPosition = Vector2.zero; vrt.sizeDelta = new Vector2(240f, _colonistViewportHeight);
            GameObject contentGo = new GameObject("Content", typeof(RectTransform)); contentGo.transform.SetParent(viewportGo.transform, false); RectTransform crt = contentGo.GetComponent<RectTransform>(); crt.anchorMin = new Vector2(0f, 1f); crt.anchorMax = new Vector2(1f, 1f); crt.pivot = new Vector2(0.5f, 1f); crt.anchoredPosition = Vector2.zero; crt.sizeDelta = new Vector2(0f, _colonistViewportHeight); _colonistScrollContent = crt;
            _colonistScrollRect.viewport = vrt; _colonistScrollRect.content = crt;
            GameObject sbGo = Panel("VerticalScrollbar", scrollGo.transform, 246f, 0f, 8f, _colonistViewportHeight, _fieldColor); Scrollbar sb = sbGo.AddComponent<Scrollbar>(); sb.direction = Scrollbar.Direction.BottomToTop; sb.navigation = new Navigation { mode = Navigation.Mode.None };
            GameObject slideGo = Panel("SlidingArea", sbGo.transform, 0f, 0f, 8f, _colonistViewportHeight, new Color(0f, 0f, 0f, 0f)); RectTransform srt = slideGo.GetComponent<RectTransform>(); srt.anchorMin = Vector2.zero; srt.anchorMax = Vector2.one; srt.offsetMin = new Vector2(1f, 1f); srt.offsetMax = new Vector2(-1f, -1f);
            GameObject handleGo = Panel("Handle", slideGo.transform, 0f, 0f, 6f, 60f, _goldSoft); RectTransform hrt = handleGo.GetComponent<RectTransform>(); hrt.anchorMin = new Vector2(0f, 0f); hrt.anchorMax = new Vector2(1f, 1f); hrt.offsetMin = Vector2.zero; hrt.offsetMax = Vector2.zero; sb.handleRect = hrt; sb.targetGraphic = handleGo.GetComponent<Image>();
            _colonistScrollRect.verticalScrollbar = sb; _colonistScrollRect.verticalScrollbarVisibility = ScrollRect.ScrollbarVisibility.AutoHide; _colonistScrollRect.verticalScrollbarSpacing = 4f;
            _colonistBody = Label(_colonistScrollContent, "ColonistBody", "", 6f, 2f, 228f, _colonistViewportHeight, 12, TextAnchor.UpperLeft, _ink); _colonistBody.lineSpacing = 1.04f;
            _colonistScheduleGrid = Panel("ScheduleGrid", _colonistScrollContent, 2f, 0f, 232f, 132f, new Color(0f, 0f, 0f, 0f)); for (int h = 0; h < 24; h++) { int hour = h; _colonistHourButtons[h] = Button(_colonistScheduleGrid.transform, "ColonistHour_" + h, h.ToString("00"), 2f + (h % 8) * 29f, 2f + (h / 8) * 42f, 26f, 38f, () => OnHourClicked(hour), 10); } _colonistScheduleGrid.SetActive(false);
            _colonistDetails.SetActive(false);
        }
        private void ResetColonistCardPosition()
        {
            if (_colonistCardRt != null) _colonistCardRt.anchoredPosition = _colonistCardHome;
        }
        private void AttachCardDrag(Button handle, RectTransform target, float w, float h)
        {
            if (handle == null || target == null) return; EventTrigger trigger = handle.gameObject.AddComponent<EventTrigger>(); trigger.triggers.Clear();
            EventTrigger.Entry down = new EventTrigger.Entry { eventID = EventTriggerType.PointerDown };
            down.callback.AddListener(data => { if (data is PointerEventData ped) { _cardDragStartPointer = ped.position; _cardDragStartPos = target.anchoredPosition; _draggingCard = true; } }); trigger.triggers.Add(down);
            EventTrigger.Entry drag = new EventTrigger.Entry { eventID = EventTriggerType.Drag };
            drag.callback.AddListener(data => { if (!_draggingCard || !(data is PointerEventData ped) || _canvas == null) return; float sf = Mathf.Max(0.0001f, _canvas.scaleFactor); Vector2 pos = _cardDragStartPos + (ped.position - _cardDragStartPointer) / sf; pos.x = Mathf.Clamp(pos.x, 0f, 1920f - w); pos.y = Mathf.Clamp(pos.y, -(1080f - h), 0f); target.anchoredPosition = pos; }); trigger.triggers.Add(drag);
            EventTrigger.Entry up = new EventTrigger.Entry { eventID = EventTriggerType.PointerUp }; up.callback.AddListener(data => { _draggingCard = false; }); trigger.triggers.Add(up);
            EventTrigger.Entry end = new EventTrigger.Entry { eventID = EventTriggerType.EndDrag }; end.callback.AddListener(data => { _draggingCard = false; }); trigger.triggers.Add(end);
        }
        private static bool InsideArch(float x, float y, float w, float h, float inset)
        {
            float x0 = inset, x1 = w - inset, y0 = inset, y1 = h - inset; if (x < x0 || x > x1 || y < y0 || y > y1) return false;
            float r = (x1 - x0) * 0.5f, cy = y1 - r; if (y < cy) return true; float dx = x - w * 0.5f, dy = y - cy; return dx * dx + dy * dy <= r * r;
        }
        private Texture2D BuildPortraitArchTexture(int w, int h)
        {
            var tex = new Texture2D(w, h, TextureFormat.RGBA32, false) { name = "ColonistArchFrame", filterMode = FilterMode.Bilinear, wrapMode = TextureWrapMode.Clamp };
            var px = new Color32[w * h]; Color32 card = Rgb(0x14110d, 1f), goldHot = _gold, goldSoft = _goldSoft, dark = _frameDark, clear = new Color32(0, 0, 0, 0);
            for (int y = 0; y < h; y++) for (int x = 0; x < w; x++)
            {
                Color32 c; if (!InsideArch(x + 0.5f, y + 0.5f, w, h, 1.5f)) c = card; else if (InsideArch(x + 0.5f, y + 0.5f, w, h, 6f)) c = clear; else if (!InsideArch(x + 0.5f, y + 0.5f, w, h, 3f)) c = goldHot; else if (!InsideArch(x + 0.5f, y + 0.5f, w, h, 4.6f)) c = dark; else c = goldSoft; px[y * w + x] = c;
            }
            tex.SetPixels32(px); tex.Apply(false, false); return tex;
        }
        private Material PortraitMat(string name, Color color, float smoothness = 0.25f, float metallic = 0f, float emission = 0f)
        {
            Shader sh = Shader.Find("DarkColony/ColonyLit"); if (sh == null) sh = Shader.Find("Universal Render Pipeline/Lit"); if (sh == null) sh = Shader.Find("Sprites/Default");
            Material m = new Material(sh) { name = name }; if (m.HasProperty("_BaseColor")) m.SetColor("_BaseColor", color); else m.color = color;
            if (m.HasProperty("_UseVertexColor")) m.SetFloat("_UseVertexColor", 0f); if (m.HasProperty("_Smoothness")) m.SetFloat("_Smoothness", smoothness); if (m.HasProperty("_Metallic")) m.SetFloat("_Metallic", metallic); if (m.HasProperty("_EmissionStrength")) m.SetFloat("_EmissionStrength", emission); if (m.HasProperty("_EmissionColor")) m.SetColor("_EmissionColor", color); return m;
        }
        private GameObject PortraitPart(Transform parent, string name, Mesh mesh, Material material, Vector3 pos, Vector3 scale)
        {
            var go = new GameObject(name, typeof(MeshFilter), typeof(MeshRenderer)); go.transform.SetParent(parent, false); go.layer = 31; go.transform.localPosition = pos; go.transform.localRotation = Quaternion.identity; go.transform.localScale = scale;
            go.GetComponent<MeshFilter>().sharedMesh = mesh; MeshRenderer mr = go.GetComponent<MeshRenderer>(); mr.sharedMaterial = material; mr.shadowCastingMode = UnityEngine.Rendering.ShadowCastingMode.Off; mr.receiveShadows = false; return go;
        }
        private void EnsurePortraitRig()
        {
            if (_colonistPortraitCamera != null) return;
            _portraitStageRoot = new GameObject("ColonistPortraitStage"); _portraitStageRoot.transform.position = new Vector3(0f, -5000f, 0f);
            Transform root = _portraitStageRoot.transform; _portraitBustRoot = new GameObject("Bust").transform; _portraitBustRoot.SetParent(root, false);
            _portraitSkinMat = PortraitMat("PortraitSkin", new Color(0.82f, 0.62f, 0.46f), 0.22f, 0f, 0.02f);
            _portraitTorsoMat = PortraitMat("PortraitTorso", new Color(0.22f, 0.52f, 0.82f), 0.30f, 0.05f);
            _portraitCloakMat = PortraitMat("PortraitCloak", new Color(0.07f, 0.19f, 0.36f), 0.24f, 0.04f, 0.03f);
            _portraitHairMat = PortraitMat("PortraitHair", new Color(0.23f, 0.14f, 0.08f), 0.20f);
            _portraitHatMat = PortraitMat("PortraitHat", new Color(0.36f, 0.24f, 0.13f), 0.30f, 0.06f);
            _portraitBandMat = PortraitMat("PortraitBand", new Color(0.86f, 0.64f, 0.26f), 0.48f, 0.32f, 0.10f);
            _portraitEyeMat = PortraitMat("PortraitEye", new Color(0.04f, 0.035f, 0.03f), 0.20f);
            PortraitPart(_portraitBustRoot, "Torso", MeshFactory.Cylinder, _portraitTorsoMat, new Vector3(0f, 0.58f, 0f), new Vector3(0.55f, 0.92f, 0.55f));
            PortraitPart(_portraitBustRoot, "Cloak", MeshFactory.Cloak, _portraitCloakMat, new Vector3(0f, 0.43f, 0f), new Vector3(0.92f, 0.95f, 0.92f));
            PortraitPart(_portraitBustRoot, "Neck", MeshFactory.Cylinder, _portraitSkinMat, new Vector3(0f, 1.39f, 0f), new Vector3(0.22f, 0.24f, 0.22f));
            PortraitPart(_portraitBustRoot, "Head", MeshFactory.Sphere, _portraitSkinMat, new Vector3(0f, 1.66f, 0f), new Vector3(0.62f, 0.68f, 0.60f));
            PortraitPart(_portraitBustRoot, "Nose", MeshFactory.Sphere, _portraitSkinMat, new Vector3(0f, 1.62f, -0.305f), new Vector3(0.09f, 0.14f, 0.10f));
            PortraitPart(_portraitBustRoot, "EyeL", MeshFactory.Sphere, _portraitEyeMat, new Vector3(-0.115f, 1.72f, -0.278f), new Vector3(0.065f, 0.075f, 0.045f));
            PortraitPart(_portraitBustRoot, "EyeR", MeshFactory.Sphere, _portraitEyeMat, new Vector3(0.115f, 1.72f, -0.278f), new Vector3(0.065f, 0.075f, 0.045f));
            _portraitHair = PortraitPart(_portraitBustRoot, "Hair", MeshFactory.Sphere, _portraitHairMat, new Vector3(0f, 1.82f, 0.02f), new Vector3(0.65f, 0.46f, 0.64f));
            _portraitHatGroup = new GameObject("HatGroup"); _portraitHatGroup.layer = 31; _portraitHatGroup.transform.SetParent(_portraitBustRoot, false);
            PortraitPart(_portraitHatGroup.transform, "Hat", MeshFactory.Hat, _portraitHatMat, new Vector3(0f, 1.94f, 0f), new Vector3(0.72f, 0.70f, 0.72f));
            PortraitPart(_portraitHatGroup.transform, "HatBand", MeshFactory.HatBand, _portraitBandMat, new Vector3(0f, 1.94f, 0f), new Vector3(0.72f, 0.70f, 0.72f));

            var camGo = new GameObject("PortraitCamera"); camGo.transform.SetParent(root, false); camGo.transform.localPosition = new Vector3(0f, 1.52f, -4.2f); camGo.transform.localRotation = Quaternion.identity;
            _colonistPortraitCamera = camGo.AddComponent<Camera>(); _colonistPortraitCamera.clearFlags = CameraClearFlags.SolidColor; _colonistPortraitCamera.backgroundColor = Rgb(0x17120d, 1f); _colonistPortraitCamera.orthographic = true; _colonistPortraitCamera.orthographicSize = 1.24f; _colonistPortraitCamera.nearClipPlane = 0.1f; _colonistPortraitCamera.farClipPlane = 20f; _colonistPortraitCamera.depth = -10; _colonistPortraitCamera.cullingMask = 1 << 31; _colonistPortraitCamera.allowHDR = false; _colonistPortraitCamera.allowMSAA = false; _colonistPortraitCamera.targetTexture = _colonistPortraitRT;
            var keyGo = new GameObject("PortraitKeyLight"); keyGo.transform.SetParent(root, false); keyGo.transform.localRotation = Quaternion.Euler(28f, 150f, 0f); Light key = keyGo.AddComponent<Light>(); key.type = LightType.Directional; key.color = new Color(1f, 0.89f, 0.73f); key.intensity = 1.6f; key.cullingMask = 1 << 31; key.shadows = LightShadows.None;
            var fillGo = new GameObject("PortraitFillLight"); fillGo.transform.SetParent(root, false); fillGo.transform.localRotation = Quaternion.Euler(12f, -35f, 0f); Light fill = fillGo.AddComponent<Light>(); fill.type = LightType.Directional; fill.color = new Color(0.55f, 0.68f, 0.95f); fill.intensity = 0.42f; fill.cullingMask = 1 << 31; fill.shadows = LightShadows.None;
        }
        private static bool PortraitHasHeadgear(Dictionary<string, object> u)
        {
            Dictionary<string, object> eq = JsonValues.Child(u, "equipment"); if (eq == null) return false;
            foreach (string key in new[] { "headwear", "headgear", "head_gear", "helmet" }) if (eq.TryGetValue(key, out object v)) { string s = Convert.ToString(v, CultureInfo.InvariantCulture) ?? ""; if (!string.IsNullOrEmpty(s) && s != "none" && s != "—") return true; } return false;
        }
        private void UpdateColonistPortrait(Dictionary<string, object> u, uint id)
        {
            if (_colonistPortraitCamera == null || u == null || _portraitUnitId == id) return; _portraitUnitId = id;
            bool hasHeadgear = PortraitHasHeadgear(u); if (_portraitHair != null) _portraitHair.SetActive(!hasHeadgear); if (_portraitHatGroup != null) _portraitHatGroup.SetActive(hasHeadgear);
            if (_portraitBustRoot != null) _portraitBustRoot.localRotation = Quaternion.Euler(0f, -16f + (id % 3) * 6f, 0f);
            if (_portraitCloakMat != null) { Color c = id % 3 == 0 ? new Color(0.07f, 0.19f, 0.36f) : id % 3 == 1 ? new Color(0.08f, 0.25f, 0.31f) : new Color(0.25f, 0.15f, 0.19f); if (_portraitCloakMat.HasProperty("_BaseColor")) _portraitCloakMat.SetColor("_BaseColor", c); else _portraitCloakMat.color = c; }
        }
        private void OnHealthBarToggle(bool value)
        {
            if (_ctx != null && _ctx.worldRenderer != null) _ctx.worldRenderer.ShowUnitHealthBars = value;
        }
        private void BuildStrategyPanel()
        {
            _strategyPanel = Panel("StrategyPanel", _uiRoot, 1460f, 96f, 444f, 640f, _windowColor); PanelChrome(_strategyPanel, 444f, 640f); Accent(_strategyPanel.transform, "TopGold", 0f, 0f, 444f, 3f, _goldSoft); Accent(_strategyPanel.transform, "TopGoldHot", 0f, 0f, 444f, 1f, _gold); Header(_strategyPanel, 444f, "Стратегическая карта", 22, 16f, 47f);
            _strategySectorText = Label(_strategyPanel.transform, "SectorInfo", "", 16f, 58f, 412f, 94f, 16, TextAnchor.UpperLeft, _ink); _strategySectorText.lineSpacing = 1.03f; _btnExplore = Button(_strategyPanel.transform, "Explore", "Разведать", 16f, 160f, 130f, 38f, () => _ctx.ExploreSector(_ctx.SelectedMapSector), 16); _btnTravel = Button(_strategyPanel.transform, "Travel", "Отправить отряд", 154f, 160f, 162f, 38f, () => _ctx.TravelSelectedToSector(_ctx.SelectedMapSector), 16); _btnEnter = Button(_strategyPanel.transform, "Enter", "Войти", 324f, 160f, 104f, 38f, () => _ctx.EnterSector(_ctx.SelectedMapSector), 16);
            Accent(_strategyPanel.transform, "Rule", 16f, 206f, 412f, 1f, _borderSoft); _strategyText = Label(_strategyPanel.transform, "Body", "", 16f, 214f, 412f, 410f, 16, TextAnchor.UpperLeft, _ink); _strategyText.lineSpacing = 1.04f; _strategyPanel.SetActive(false);
        }
        private void BuildWindows()
        {
            _buildWindow = Window("BuildWindow", 1024f, 66f, 880f, 840f, "Строительство"); float y = 54f;
            // The build list is generated from buildings_meta (the same data the Rust rules use), not a hardcoded type list.
            // Any building added to data appears here automatically; the list scrolls when it outgrows the window.
            GameObject bScrollGo = Panel("BuildScroll", _buildWindow.transform, 14f, 54f, 852f, 774f, new Color(0f, 0f, 0f, 0f)); _buildScrollRect = bScrollGo.AddComponent<ScrollRect>(); _buildScrollRect.horizontal = false; _buildScrollRect.vertical = true; _buildScrollRect.movementType = ScrollRect.MovementType.Clamped; _buildScrollRect.inertia = true; _buildScrollRect.decelerationRate = 0.12f; _buildScrollRect.scrollSensitivity = 28f;
            GameObject bViewGo = Panel("Viewport", bScrollGo.transform, 0f, 0f, 832f, 774f, new Color(0f, 0f, 0f, 0f)); bViewGo.AddComponent<RectMask2D>(); RectTransform bvrt = bViewGo.GetComponent<RectTransform>(); bvrt.anchoredPosition = Vector2.zero; bvrt.sizeDelta = new Vector2(832f, 774f);
            GameObject bContentGo = new GameObject("Content", typeof(RectTransform)); bContentGo.transform.SetParent(bViewGo.transform, false); _buildContent = bContentGo.GetComponent<RectTransform>(); _buildContent.anchorMin = new Vector2(0f, 1f); _buildContent.anchorMax = new Vector2(1f, 1f); _buildContent.pivot = new Vector2(0.5f, 1f); _buildContent.anchoredPosition = Vector2.zero; _buildContent.sizeDelta = new Vector2(0f, 774f);
            _buildScrollRect.viewport = bvrt; _buildScrollRect.content = _buildContent;
            GameObject bSbGo = Panel("Scrollbar", bScrollGo.transform, 836f, 0f, 10f, 774f, _fieldColor); Scrollbar bsb = bSbGo.AddComponent<Scrollbar>(); bsb.direction = Scrollbar.Direction.BottomToTop; bsb.navigation = new Navigation { mode = Navigation.Mode.None };
            GameObject bSlide = Panel("SlidingArea", bSbGo.transform, 0f, 0f, 10f, 774f, new Color(0f, 0f, 0f, 0f)); RectTransform bsrt = bSlide.GetComponent<RectTransform>(); bsrt.anchorMin = Vector2.zero; bsrt.anchorMax = Vector2.one; bsrt.offsetMin = new Vector2(1f, 1f); bsrt.offsetMax = new Vector2(-1f, -1f);
            GameObject bHandle = Panel("Handle", bSlide.transform, 0f, 0f, 8f, 80f, _goldSoft); RectTransform bhrt = bHandle.GetComponent<RectTransform>(); bhrt.anchorMin = Vector2.zero; bhrt.anchorMax = Vector2.one; bhrt.offsetMin = Vector2.zero; bhrt.offsetMax = Vector2.zero; bsb.handleRect = bhrt; bsb.targetGraphic = bHandle.GetComponent<Image>(); _buildScrollRect.verticalScrollbar = bsb; _buildScrollRect.verticalScrollbarVisibility = ScrollRect.ScrollbarVisibility.AutoHide; _buildScrollRect.verticalScrollbarSpacing = 4f;
            var buildMeta = _ctx.UiState != null ? JsonValues.Child(_ctx.UiState, "buildings_meta") : null; var buildIds = new List<string>(); if (buildMeta != null) foreach (var kv in buildMeta) buildIds.Add(kv.Key); if (buildIds.Count == 0) buildIds.AddRange(HexMetrics.BuildingTypes); buildIds.Sort(StringComparer.Ordinal);
            for (int i = 0; i < buildIds.Count; i++) { string id = buildIds[i]; Button b = Button(_buildContent, "Build_" + id, "", 2f, i * 45f, 822f, 43f, () => OnBuildClicked(id), 14, null, null, TextAnchor.MiddleLeft); _buildButtons.Add(b); _buildLabels.Add(b.GetComponentInChildren<Text>()); _buildIds.Add(id); }
            _buildContent.sizeDelta = new Vector2(0f, Mathf.Max(774f, buildIds.Count * 45f + 4f)); _buildScrollRect.verticalNormalizedPosition = 1f;
            y = 54f;
            _techWindow = Window("TechWindow", 490f, 52f, 940f, 858f, "Древо технологий — ветки исследований"); y = 54f;
            var techMeta = _ctx.UiState != null ? JsonValues.Child(_ctx.UiState, "techs_meta") : null;
            if (techMeta != null)
            {
                var roots = new List<string>(); foreach (var kv in techMeta) { string root = TechRoot(kv.Key, techMeta); if (!roots.Contains(root)) roots.Add(root); }
                roots.Sort((a, b) => string.Compare(TechTitle(techMeta, a), TechTitle(techMeta, b), StringComparison.Ordinal));
                foreach (string root in roots)
                {
                    Label(_techWindow.transform, "TechBranch_" + root, "ВЕТКА · " + TechTitle(techMeta, root).ToUpperInvariant(), 18f, y, 900f, 22f, 12, TextAnchor.MiddleLeft, _gold).fontStyle = FontStyle.Bold; y += 24f;
                    var branch = new List<string>(); foreach (var kv in techMeta) if (TechRoot(kv.Key, techMeta) == root) branch.Add(kv.Key);
                    branch.Sort((a, b) => { int da = TechDepth(a, techMeta), db = TechDepth(b, techMeta); return da != db ? da.CompareTo(db) : string.Compare(TechTitle(techMeta, a), TechTitle(techMeta, b), StringComparison.Ordinal); });
                    foreach (string id in branch) { string tid = id; Button b = Button(_techWindow.transform, "Tech_" + tid, "", 16f, y, 904f, 38f, () => OnTechClicked(tid), 14, null, null, TextAnchor.MiddleLeft); _techButtons.Add(b); _techLabels.Add(b.GetComponentInChildren<Text>()); _techIds.Add(tid); y += 40f; }
                    y += 6f;
                }
            }
            _scheduleWindow = Window("ScheduleWindow", 1418f, 68f, 486f, 724f, "Расписание и приоритеты"); _scheduleHint = Label(_scheduleWindow.transform, "ScheduleHint", "", 16f, 58f, 450f, 36f, 15, TextAnchor.UpperLeft, _muted);
            for (int h = 0; h < 24; h++) { int hour = h; _hourButtons[h] = Button(_scheduleWindow.transform, "Hour_" + h, "00", 16f + (h % 12) * 37.5f, 98f + (h / 12) * 34f, 35f, 30f, () => OnHourClicked(hour), 12); _hourLabels[h] = _hourButtons[h].GetComponentInChildren<Text>(); }
            float py = 180f;
            for (int i = 0; i < WorkOrder.Length; i++) { int index = i; Label(_scheduleWindow.transform, "WorkLabel_" + i, WorkShort[i], 16f, py, 132f, 29f, 15); _priorityMinus[i] = Button(_scheduleWindow.transform, "PriMinus_" + i, "−", 146f, py, 30f, 28f, () => OnPriorityClicked(index, -1), 18); _priorityTexts[i] = Label(_scheduleWindow.transform, "PriValue_" + i, "0", 178f, py, 34f, 29f, 17, TextAnchor.MiddleCenter, _gold); _priorityPlus[i] = Button(_scheduleWindow.transform, "PriPlus_" + i, "+", 214f, py, 30f, 28f, () => OnPriorityClicked(index, 1), 18); py += 35f; }
            Accent(_scheduleWindow.transform, "FooterRule", 16f, 606f, 454f, 1f, _borderSoft); Label(_scheduleWindow.transform, "ScheduleFooter", "Часы: Р работа · С сон · О отдых · Св свободное\nКлик по часу меняет блок для выбранного колониста.", 16f, 616f, 450f, 60f, 14, TextAnchor.UpperLeft, _muted);
            _squadWindow = Window("SquadWindow", 1430f, 68f, 474f, 520f, "Отряды"); Button(_squadWindow.transform, "FormSquad", "Сформировать отряд из выделенных", 16f, 58f, 440f, 38f, OnFormSquad, 16); _squadInfo = Label(_squadWindow.transform, "SquadInfo", "", 16f, 102f, 440f, 38f, 15, TextAnchor.UpperLeft, _muted); _squadContent = Rect(Panel("SquadRows", _squadWindow.transform, 12f, 144f, 450f, 350f, new Color(0, 0, 0, 0f))); _squadContent.sizeDelta = new Vector2(450f, 350f);
            _audioWindow = Window("AudioWindow", 1390f, 220f, 386f, 266f, "Звук"); for (int i = 0; i < 3; i++) { int ch = i; string title = i == 0 ? "Музыка" : i == 1 ? "Эмбиент" : "SFX"; Label(_audioWindow.transform, "AudioTitle_" + i, title, 16f, 56f + i * 56f, 90f, 32f, 17); _volumeSliders[i] = MakeSlider(_audioWindow.transform, "Volume_" + i, 112f, 58f + i * 56f, 184f, ch); _volumeLabels[i] = Label(_audioWindow.transform, "VolumeValue_" + i, "", 306f, 56f + i * 56f, 56f, 32f, 16, TextAnchor.MiddleRight, _gold); }
        }
        private static string TechTitle(Dictionary<string, object> techMeta, string id) { if (techMeta != null && techMeta.TryGetValue(id, out object v)) { var m = v as Dictionary<string, object>; if (m != null) return JsonValues.Str(m, "title", id); } return id; }
        private static List<string> TechRequires(Dictionary<string, object> meta)
        {
            var res = new List<string>(); if (meta == null) return res;
            if (meta.TryGetValue("requires", out object v))
            {
                if (v is List<object> arr) foreach (object o in arr) { string s = Convert.ToString(o) ?? ""; if (!string.IsNullOrEmpty(s)) res.Add(s); }
                else if (v is string s && !string.IsNullOrEmpty(s)) res.Add(s);
            }
            if (res.Count == 0 && meta.TryGetValue("requires_tech", out object rt)) { string s = Convert.ToString(rt) ?? ""; if (!string.IsNullOrEmpty(s)) res.Add(s); }
            return res;
        }
        private static string TechRoot(string id, Dictionary<string, object> techMeta)
        {
            string cur = id; var seen = new HashSet<string>();
            while (!string.IsNullOrEmpty(cur) && seen.Add(cur) && techMeta != null && techMeta.TryGetValue(cur, out object v))
            {
                var meta = v as Dictionary<string, object>; List<string> req = TechRequires(meta); if (req.Count == 0) return cur;
                string next = ""; foreach (string r in req) if (techMeta.ContainsKey(r)) { next = r; break; }
                if (string.IsNullOrEmpty(next)) return cur; cur = next;
            }
            return cur;
        }
        private static int TechDepth(string id, Dictionary<string, object> techMeta)
        {
            string cur = id; var seen = new HashSet<string>(); int depth = 0;
            while (!string.IsNullOrEmpty(cur) && seen.Add(cur) && techMeta != null && techMeta.TryGetValue(cur, out object v))
            {
                var meta = v as Dictionary<string, object>; List<string> req = TechRequires(meta); string next = ""; foreach (string r in req) if (techMeta.ContainsKey(r)) { next = r; break; }
                if (string.IsNullOrEmpty(next)) break; depth++; cur = next;
            }
            return depth;
        }
        private Slider MakeSlider(Transform parent, string name, float x, float y, float width, int channel)
        {
            GameObject root = Panel(name, parent, x, y, width, 26f, new Color(0, 0, 0, 0f)); Slider slider = root.AddComponent<Slider>(); slider.direction = Slider.Direction.LeftToRight; slider.minValue = 0f; slider.maxValue = 1f;
            GameObject bg = Panel("Background", root.transform, 0f, 8f, width, 8f, _fieldColor); bg.GetComponent<Image>().raycastTarget = false; Border(bg, width, 8f, _border, 1f, 0f);
            var fillArea = new GameObject("Fill Area", typeof(RectTransform)); fillArea.transform.SetParent(root.transform, false); RectTransform far = Rect(fillArea); far.anchoredPosition = new Vector2(4f, -8f); far.sizeDelta = new Vector2(width - 8f, 8f);
            GameObject fill = Panel("Fill", fillArea.transform, 0f, 0f, width - 8f, 8f, _gold); fill.GetComponent<Image>().raycastTarget = false; fill.GetComponent<RectTransform>().anchorMin = Vector2.zero; fill.GetComponent<RectTransform>().anchorMax = Vector2.one; fill.GetComponent<RectTransform>().offsetMin = Vector2.zero; fill.GetComponent<RectTransform>().offsetMax = Vector2.zero;
            var handleArea = new GameObject("Handle Slide Area", typeof(RectTransform)); handleArea.transform.SetParent(root.transform, false); RectTransform har = Rect(handleArea); har.anchoredPosition = new Vector2(4f, 0f); har.sizeDelta = new Vector2(width - 8f, 26f);
            GameObject handle = Panel("Handle", handleArea.transform, 0f, 2f, 14f, 22f, _gold); Border(handle, 14f, 22f, Rgb(0x1a130c, 0.8f), 1f, 0f); Image hi = handle.GetComponent<Image>(); RectTransform hrt = handle.GetComponent<RectTransform>(); hrt.anchorMin = new Vector2(0f, 0f); hrt.anchorMax = new Vector2(0f, 1f); hrt.sizeDelta = new Vector2(14f, 0f); hrt.anchoredPosition = Vector2.zero;
            slider.fillRect = fill.GetComponent<RectTransform>(); slider.handleRect = hrt; slider.targetGraphic = hi; float initial = _ctx != null && _ctx.audioManager != null ? _ctx.audioManager.GetVolume((AudioChannel)channel) : 0.5f; slider.value = initial; slider.onValueChanged.AddListener(v => OnVolumeChanged(channel, v)); return slider;
        }

        public void OnViewChanged()
        {
            if (!_uiBuilt || _ctx == null) return; CloseWindows(); bool map = _ctx.MapView; _bottomBar.SetActive(!map); _mapTabsBar.SetActive(map); _inspectorPanel.SetActive(!map); _strategyPanel.SetActive(map);
            if (_colonistCard != null) _colonistCard.SetActive(!map && _ctx.SelectedUnits().Count > 0); if (_colonistDetails != null) _colonistDetails.SetActive(!map && _ctx.SelectedUnits().Count > 0 && _colonistTab >= 0);
            _uiDirty(); RefreshCommandHighlights();
        }
        private void CloseWindows() { if (_buildWindow != null) _buildWindow.SetActive(false); if (_techWindow != null) _techWindow.SetActive(false); if (_scheduleWindow != null) _scheduleWindow.SetActive(false); if (_squadWindow != null) _squadWindow.SetActive(false); if (_audioWindow != null) _audioWindow.SetActive(false); RefreshCommandHighlights(); }
        private void ToggleWindow(GameObject window, string name)
        {
            bool open = window.activeSelf; CloseWindows(); if (open) return; window.SetActive(true); if (name == "build") RefreshBuildLabels(); else if (name == "tech") RefreshTechLabels(); else if (name == "schedule") RefreshSchedule(); else if (name == "squad") RefreshSquadWindow(); else if (name == "audio") RefreshAudio(); RefreshCommandHighlights();
        }
        private void ToggleBuildWindow() { ToggleWindow(_buildWindow, "build"); }
        private void ToggleTechWindow() { ToggleWindow(_techWindow, "tech"); }
        private void ToggleScheduleWindow() { ToggleWindow(_scheduleWindow, "schedule"); }
        private void ToggleSquadWindow() { ToggleWindow(_squadWindow, "squad"); }
        private void ToggleAudioWindow() { ToggleWindow(_audioWindow, "audio"); }
        private void RefreshCommandHighlights()
        {
            if (_ctx == null) return;
            SetButtonState(_btnSquad, _squadWindow != null && _squadWindow.activeSelf); SetButtonState(_btnBuild, _buildWindow != null && _buildWindow.activeSelf);
            SetButtonState(_btnTech, _techWindow != null && _techWindow.activeSelf); SetButtonState(_btnSchedule, _scheduleWindow != null && _scheduleWindow.activeSelf); SetButtonState(_btnAudio, _audioWindow != null && _audioWindow.activeSelf); SetButtonState(_mapButton, _ctx.MapView);
        }

        public void ShowToast(string message)
        {
            _pendingToast = message ?? ""; _lastNotice = _pendingToast; AddJournalEvent(_pendingToast); _toastUntil = Time.unscaledTime + 4.2f;
            if (!_uiBuilt || _toastText == null)
            {
                EnsureUi();
                if (_toastText == null)
                {
                    GameObject toast = Panel("Toast", _uiRoot, 440f, 116f, 1040f, 42f, Rgb(0x100d0a, 0.97f)); PanelChrome(toast, 1040f, 42f); Accent(toast.transform, "TopGold", 0f, 0f, 1040f, 2f, _goldSoft); Accent(toast.transform, "BottomGold", 0f, 40f, 1040f, 2f, _goldDim); Diamond(toast.transform, "ToastMarkL", 20f, 21f, 6f, _goldSoft); Diamond(toast.transform, "ToastMarkR", 1020f, 21f, 6f, _goldSoft);
                    _toastText = Label(toast.transform, "ToastText", "", 34f, 0f, 972f, 42f, 18, TextAnchor.MiddleCenter, _gold); Shadowed(_toastText);
                }
            }
            _toastText.text = _pendingToast; _toastText.gameObject.SetActive(true);
        }
        public void ShowFatal(string message)
        {
            EnsureUi();
            if (_fatalOverlay == null)
            {
                _fatalOverlay = Panel("FatalOverlay", _uiRoot, 330f, 280f, 1260f, 360f, Rgb(0x1a0e0b, 0.97f)); PanelChrome(_fatalOverlay, 1260f, 360f); Accent(_fatalOverlay.transform, "TopGold", 0f, 0f, 1260f, 3f, _bloodHot);
                Text ft = Label(_fatalOverlay.transform, "FatalTitle", "DarkColony — ошибка инициализации", 24f, 20f, 1200f, 44f, 28, TextAnchor.MiddleLeft, _gold); ft.fontStyle = FontStyle.Bold; Shadowed(ft);
                _fatalText = Label(_fatalOverlay.transform, "FatalBody", "", 24f, 80f, 1200f, 250f, 19, TextAnchor.UpperLeft, _ink);
            }
            _fatalText.text = message; _fatalOverlay.transform.SetAsLastSibling(); AddJournalEvent("Ошибка инициализации: " + message);
        }

        private void Update()
        {
            if (!_uiBuilt || _ctx == null) return; if (_toastText != null && _toastText.gameObject.activeSelf && Time.unscaledTime > _toastUntil && Time.unscaledTime < _toastUntil + 0.4f) _toastText.gameObject.SetActive(false);
            _refreshTimer -= Time.unscaledDeltaTime; if (_refreshTimer > 0f) return; _refreshTimer = 0.12f; if (!_ctx.Ready || _ctx.UiState == null) return; RefreshAll();
        }
        private void RefreshAll()
        {
            if (!_uiBuilt || _ctx == null || _ctx.UiState == null) return; RefreshTopBar(); RefreshSelectionStrip(); RefreshSquadHud(); RefreshRoster(); if (_ctx.MapView) RefreshStrategy(); else RefreshInspector();
            RefreshJournal(); RefreshCommandHighlights();
            if (_techWindow.activeSelf) RefreshTechLabels(); if (_buildWindow.activeSelf) RefreshBuildLabels(); if (_scheduleWindow.activeSelf) RefreshSchedule(); if (_squadWindow.activeSelf) RefreshSquadWindow(); if (_audioWindow.activeSelf) RefreshAudio();
        }
        private void RefreshJournal()
        {
            if (_journalText == null || _ctx == null) return;
            if (_journalTabButtons != null) for (int i = 0; i < _journalTabButtons.Length; i++) SetButtonState(_journalTabButtons[i], i == _journalTab);
            var sb = new StringBuilder();
            if (_journalTab == 0)
            {
                double day = JsonValues.Num(_ctx.UiState, "day", 1), hour = JsonValues.Num(_ctx.UiState, "hour", 0);
                sb.Append("<color=#c8a35a>СЕКТОР ").Append(_ctx.CurrentSector + 1).Append("</color>  <color=#7d735f>·</color> День ").Append(day.ToString("0", CultureInfo.InvariantCulture)).Append(" · ").Append(hour.ToString("00", CultureInfo.InvariantCulture)).Append(":00\n");
                sb.Append("Выделено: <color=#e3c37a>").Append(_ctx.SelectedUnits().Count).Append("</color> чел.\n");
                int shown = 0; for (int i = _journalEvents.Count - 1; i >= 0 && shown < 2; i--) { string tag = _journalEvents[i].Tag; if (tag == "КОЛОНИЯ" || tag == "СТРОЙКА" || tag == "НАУКА" || tag == "ОТРЯД") { sb.Append(JournalLine(_journalEvents[i])); shown++; } }
                if (shown == 0) for (int i = _journalEvents.Count - 1; i >= 0 && shown < 2; i--) { sb.Append(JournalLine(_journalEvents[i])); shown++; }
            }
            else
            {
                int start = Mathf.Max(0, _journalEvents.Count - 4); for (int i = start; i < _journalEvents.Count; i++) sb.Append(JournalLine(_journalEvents[i]));
                if (_journalEvents.Count == 0) sb.Append("<color=#7d735f>Новостей пока нет.</color>");
            }
            _journalText.text = sb.ToString();
        }
        private string JournalLine(JournalEntry e) { return "<color=#" + ColorUtility.ToHtmlStringRGB(e.Color) + ">● " + e.Tag + "</color>  " + Shorten(e.Text, 58) + "\n"; }
        private static string Shorten(string s, int max) { if (string.IsNullOrEmpty(s)) return ""; s = s.Replace('\n', ' ').Replace('\r', ' '); return s.Length <= max ? s : s.Substring(0, max - 1) + "…"; }
        private void AddJournalEvent(string message)
        {
            if (string.IsNullOrWhiteSpace(message)) return; ClassifyJournal(message, out string tag, out Color color);
            _journalEvents.Add(new JournalEntry { Seq = ++_journalSeq, Tag = tag, Text = message, Color = color }); while (_journalEvents.Count > 24) _journalEvents.RemoveAt(0);
        }
        private static void ClassifyJournal(string message, out string tag, out Color color)
        {
            string low = (message ?? "").ToLowerInvariant();
            if (low.Contains("не принят") || low.Contains("не отправлена") || low.Contains("не удалось") || low.Contains("ошибка") || low.Contains("сначала") || low.Contains("недоступ")) { tag = "ТРЕВОГА"; color = Rgb(0xb8432f); }
            else if (low.Contains("постройка") || low.Contains("стройк") || low.Contains("построен")) { tag = "СТРОЙКА"; color = Rgb(0xd99a4e); }
            else if (low.Contains("исследован") || low.Contains("наука") || low.Contains("технолог")) { tag = "НАУКА"; color = Rgb(0xb49bc9); }
            else if (low.Contains("отряд") || low.Contains("выделен")) { tag = "ОТРЯД"; color = Rgb(0x7fa6c9); }
            else if (low.Contains("приказ") || low.Contains("команда")) { tag = "ПРИКАЗ"; color = Rgb(0xc8a35a); }
            else if (low.Contains("колон") || low.Contains("сектор")) { tag = "КОЛОНИЯ"; color = Rgb(0x8a9a5c); }
            else { tag = "СОБЫТИЕ"; color = Rgb(0x9e9b91); }
        }
        private void RefreshTopBar()
        {
            Dictionary<string, object> ui = _ctx.UiState; Dictionary<string, object> stock = JsonValues.Child(ui, "stock");
            if (_topCounterTexts[0] != null) _topCounterTexts[0].text = FormatAmount(stock != null ? JsonValues.Num(stock, "gold", 0.0) : 0.0);
            if (_topCounterTexts[1] != null) _topCounterTexts[1].text = FormatAmount(stock != null ? JsonValues.Num(stock, "food", 0.0) : 0.0);
            int colonists = 0; if (_ctx.Local != null) foreach (UnitData ud in _ctx.Local.Units) if (ud.Owner == _ctx.playerId) colonists++;
            if (_topCounterTexts[2] != null) _topCounterTexts[2].text = colonists.ToString(CultureInfo.InvariantCulture);
            if (_speedButtons != null)
            {
                for (int i = 0; i < _speedButtons.Length; i++) SetButtonState(_speedButtons[i], i == 0 ? _ctx.Paused : (!_ctx.Paused && _ctx.SpeedIndex == i));
            }
            double day = JsonValues.Num(ui, "day", 1), hour = JsonValues.Num(ui, "hour", 0); bool paused = JsonValues.Bool(JsonValues.Child(ui, "clock"), "paused"); _dateText.text = "День " + day.ToString("0", CultureInfo.InvariantCulture) + "\n" + hour.ToString("00", CultureInfo.InvariantCulture) + ":00" + (paused ? "\n<color=#e3c37a>пауза</color>" : "");
            if (_researchText != null) {
                Dictionary<string, object> rs = JsonValues.Child(ui, "research"); string active = rs != null ? JsonValues.Str(rs, "active", "") : ""; List<object> queue = rs != null ? JsonValues.ChildArr(rs, "queue") : null;
                if (string.IsNullOrEmpty(active) && queue != null && queue.Count > 0) active = Convert.ToString(queue[0]);
                if (!string.IsNullOrEmpty(active)) { Dictionary<string, object> tm = FindMeta("techs_meta", active); string title = tm != null ? JsonValues.Str(tm, "title", active) : active; double prog = rs != null ? JsonValues.Num(rs, "progress", 0.0) : 0.0; _researchText.text = title + "  <color=#e3c37a>" + (prog * 100.0).ToString("0", CultureInfo.InvariantCulture) + "%</color>"; if (_researchFill != null) _researchFill.fillAmount = Mathf.Clamp01((float)prog); }
                else { _researchText.text = "<color=#7d735f>очередь исследований пуста</color>"; if (_researchFill != null) _researchFill.fillAmount = 0f; }
            }
        }
        private void RefreshSelectionStrip()
        {
            if (_selectionText == null || _ctx == null) return; string selected = "—"; List<uint> sel = _ctx.SelectedUnits();
            if (sel.Count > 0)
            {
                Dictionary<string, object> u = FindUiUnit(sel[0]); selected = (u != null ? JsonValues.Str(u, "name", "Колонист") : "Колонист") + (sel.Count > 1 ? " +" + (sel.Count - 1) : "");
            }
            else if (_ctx.worldRenderer != null && _ctx.worldRenderer.SelectedBuildingId > 0 && _ctx.Local != null)
            {
                foreach (BuildingData b in _ctx.Local.Buildings) if (b.Id == _ctx.worldRenderer.SelectedBuildingId) { string tid = BuildingTypeName(b.Code); Dictionary<string, object> meta = FindMeta("buildings_meta", tid); selected = meta != null ? JsonValues.Str(meta, "title", tid) : tid; break; }
            }
            else if (_ctx.worldRenderer != null && _ctx.worldRenderer.SelectedDepositId > 0) selected = "Залежь";
            _selectionText.text = "<color=#7d735f>ПИНГ:</color> —   <color=#7d735f>ВЫБРАНО:</color> <color=#e8dcc4>" + selected + "</color>";
        }
        private List<uint> OwnedSquadIds()
        {
            var ids = new List<uint>(); List<object> sqs = _ctx != null && _ctx.UiState != null ? JsonValues.ChildArr(_ctx.UiState, "squads") : null;
            if (sqs != null) foreach (object o in sqs) { var d = o as Dictionary<string, object>; if (d != null && JsonValues.Int(d, "owner") == _ctx.playerId) ids.Add((uint)JsonValues.Int(d, "id")); }
            ids.Sort(); return ids;
        }
        private uint SquadStrongestUnit(Dictionary<string, object> squad)
        {
            List<object> members = squad != null ? JsonValues.ChildArr(squad, "member_ids") : null; uint best = 0; double bestScore = -1.0;
            if (members != null) foreach (object o in members)
            {
                uint uid = (uint)Convert.ToInt32(o, CultureInfo.InvariantCulture); Dictionary<string, object> u = FindUiUnit(uid); if (u == null) continue; double score = JsonValues.Num(u, "hp", 0.0) * 0.05; var skills = JsonValues.Child(u, "skills"); if (skills != null) foreach (var kv in skills) score += Convert.ToDouble(kv.Value, CultureInfo.InvariantCulture); if (score > bestScore) { bestScore = score; best = uid; }
            }
            return best;
        }
        private static Sprite SquadPortraitSprite(uint unitId)
        {
            if (_squadPortraitCache.TryGetValue(unitId, out Sprite cached) && cached != null) return cached;
            const int N = 32; var tex = new Texture2D(N, N, TextureFormat.RGBA32, false) { name = "dc_squad_portrait_" + unitId, filterMode = FilterMode.Bilinear, wrapMode = TextureWrapMode.Clamp };
            var px = new Color32[N * N]; Color32 clear = Rgb(0x0b0907, 1f); for (int i = 0; i < px.Length; i++) px[i] = clear;
            Color32 skin = Color.Lerp(new Color(0.92f, 0.74f, 0.57f), new Color(0.63f, 0.43f, 0.29f), (unitId * 37 % 100) / 100f);
            Color hair = (unitId % 4) == 0 ? new Color(0.14f, 0.09f, 0.06f) : (unitId % 4) == 1 ? new Color(0.38f, 0.25f, 0.12f) : (unitId % 4) == 2 ? new Color(0.45f, 0.38f, 0.25f) : new Color(0.17f, 0.13f, 0.11f);
            Color32 tunic = unitId % 2 == 0 ? Rgb(0x1f4f87, 1f) : Rgb(0x2c6a70, 1f); Color32 collar = Rgb(0xb99a5b, 1f); Color32 eye = Rgb(0x100c09, 1f);
            void Put(int x, int y, Color c) { if (x < 0 || y < 0 || x >= N || y >= N) return; px[(N - 1 - y) * N + x] = c; }
            for (int y = 25; y < N; y++) for (int x = 3; x < 29; x++) Put(x, y, tunic); for (int x = 12; x < 20; x++) Put(x, 25, collar); for (int y = 21; y < 26; y++) for (int x = 13 + (y == 21 ? 1 : 0); x < 19 - (y == 21 ? 1 : 0); x++) Put(x, y, skin);
            for (int y = 5; y < 25; y++) for (int x = 6; x < 26; x++) { float dx = (x - 15.5f) / 9.0f, dy = (y - 14.5f) / 10.5f; if (dx * dx + dy * dy <= 1f) Put(x, y, skin); }
            for (int y = 3; y < 13; y++) for (int x = 5; x < 27; x++) { float dx = (x - 15.5f) / 10.0f, dy = (y - 8.0f) / 6.5f; if (dx * dx + dy * dy <= 1f) Put(x, y, hair); }
            for (int y = 5; y < 18; y++) { if ((unitId % 3) != 1) Put(6, y, hair); if ((unitId % 3) != 0) Put(25, y, hair); }
            Put(11, 15, eye); Put(20, 15, eye); Put(12, 16, eye); Put(19, 16, eye);
            tex.SetPixels32(px); tex.Apply(false, false); Sprite sp = Sprite.Create(tex, new Rect(0, 0, N, N), new Vector2(0.5f, 0.5f), N, 0, SpriteMeshType.FullRect); sp.name = "dc_squad_portrait_" + unitId; _squadPortraitCache[unitId] = sp; return sp;
        }
        private void ShiftSquadHud(int delta)
        {
            int total = OwnedSquadIds().Count; _squadHudOffset = Mathf.Clamp(_squadHudOffset + delta, 0, Mathf.Max(0, total - 3)); _squadHudSignature = ""; RefreshSquadHud();
        }
        private void RefreshSquadHud()
        {
            if (_squadPanel == null || _ctx == null) return; List<uint> ids = OwnedSquadIds(); List<uint> sel = _ctx.SelectedUnits(); bool canCreate = sel.Count >= 2 && sel.Count <= 20; int total = ids.Count;
            if (total == 0) { _squadHudOffset = 0; _squadHudSignature = ""; _squadPanel.SetActive(false); _squadCreateButton.gameObject.SetActive(canCreate); if (canCreate) { Text ct = _squadCreateButton.GetComponentInChildren<Text>(); if (ct != null) ct.text = "＋ Создать отряд (" + sel.Count + " чел.)"; } return; }
            _squadPanel.SetActive(true); _squadCreateButton.gameObject.SetActive(false); _squadCreateSmallButton.gameObject.SetActive(canCreate);
            _squadHudOffset = Mathf.Clamp(_squadHudOffset, 0, Mathf.Max(0, total - 3)); _squadPrevButton.interactable = _squadHudOffset > 0; _squadNextButton.interactable = _squadHudOffset + 3 < total;
            var sig = new StringBuilder(); sig.Append(_squadHudOffset).Append('|');
            for (int i = _squadHudOffset; i < Mathf.Min(total, _squadHudOffset + 3); i++) { uint sid = ids[i]; var sq = _ctx.FindUiSquad(sid); if (sq == null) continue; sig.Append(sid).Append(':').Append(JsonValues.Str(sq, "order_kind", "")).Append(':'); uint strongest = SquadStrongestUnit(sq); sig.Append(strongest).Append(';'); }
            string next = sig.ToString(); if (next == _squadHudSignature) return; _squadHudSignature = next;
            for (int i = _squadHudContent.childCount - 1; i >= 0; i--) Destroy(_squadHudContent.GetChild(i).gameObject);
            for (int slot = 0; slot < 3 && _squadHudOffset + slot < total; slot++)
            {
                uint sid = ids[_squadHudOffset + slot]; var sq = _ctx.FindUiSquad(sid); if (sq == null) continue; uint strongest = SquadStrongestUnit(sq);
                float x = slot * 123f; Button cell = Button(_squadHudContent, "SquadCell_" + sid, "", x, 0f, 117f, 46f, () => SelectSquad(sid), 10, _buttonColor, null, TextAnchor.MiddleLeft);
                Text hidden = cell.GetComponentInChildren<Text>(); if (hidden != null) hidden.gameObject.SetActive(false);
                GameObject pgo = new GameObject("SquadPortrait", typeof(RectTransform), typeof(Image)); pgo.transform.SetParent(cell.transform, false); RectTransform prt = Rect(pgo); prt.anchoredPosition = new Vector2(5f, -6f); prt.sizeDelta = new Vector2(34f, 34f); Image pi = pgo.GetComponent<Image>(); pi.sprite = SquadPortraitSprite(strongest); pi.raycastTarget = false;
                string sname = JsonValues.Str(sq, "name", ""); if (string.IsNullOrEmpty(sname)) sname = "Отряд #" + sid; Dictionary<string, object> strongUnit = strongest != 0 ? FindUiUnit(strongest) : null; string hero = strongUnit != null ? JsonValues.Str(strongUnit, "name", "боец") : "—";
                Text nm = Label(cell.transform, "SquadCellName", sname, 42f, 3f, 72f, 23f, 10, TextAnchor.MiddleLeft, _inkHot); nm.fontStyle = FontStyle.Bold; nm.horizontalOverflow = HorizontalWrapMode.Wrap; nm.verticalOverflow = VerticalWrapMode.Truncate; Text sub = Label(cell.transform, "SquadCellHero", hero, 42f, 23f, 72f, 19f, 9, TextAnchor.MiddleLeft, _muted); sub.horizontalOverflow = HorizontalWrapMode.Wrap; sub.verticalOverflow = VerticalWrapMode.Truncate;
            }
        }
        private static string FormatAmount(double v) { return Math.Abs(v - Math.Round(v)) < 0.05 ? Math.Round(v).ToString("0", CultureInfo.InvariantCulture) : v.ToString("0.0", CultureInfo.InvariantCulture); }
        private static string FormatCell(Vector2Int p) { return "(" + p.x + ";" + p.y + ")"; }
        private void RefreshRoster()
        {
            if (_rosterContent == null || _ctx.UiState == null) return;
            List<object> units = JsonValues.ChildArr(_ctx.UiState, "units"); var selected = new HashSet<uint>(_ctx.SelectedUnits());
            var sig = new StringBuilder(); if (units != null) foreach (object o in units) { var d = o as Dictionary<string, object>; if (d == null) continue; uint id = (uint)JsonValues.Int(d, "id"); sig.Append(id).Append(':').Append(JsonValues.Str(d, "name", "")).Append(selected.Contains(id) ? '*' : ','); }
            string next = sig.ToString(); if (next == _rosterSignature) return; _rosterSignature = next;
            for (int i = _rosterContent.childCount - 1; i >= 0; i--) Destroy(_rosterContent.GetChild(i).gameObject);
            float x = 0f; int shown = 0;
            if (units != null) foreach (object o in units)
            {
                var d = o as Dictionary<string, object>; if (d == null) continue; uint id = (uint)JsonValues.Int(d, "id"); bool sel = selected.Contains(id); string name = JsonValues.Str(d, "name", "Колонист");
                Button rb = Button(_rosterContent, "Roster_" + id, "● " + name, x, 0f, 154f, 38f, () => { _ctx.worldRenderer.SetSelectedUnits(new List<uint> { id }, false); _rosterSignature = ""; _uiDirty(); }, 14, sel ? SpeedActive : _buttonColor); SetButtonState(rb, sel);
                x += 162f; shown++; if (shown >= 9 || x > 1450f) break;
            }
            if (shown == 0) Label(_rosterContent, "RosterEmpty", "Колонистов пока нет", 4f, 2f, 420f, 32f, 15, TextAnchor.MiddleLeft, _muted);
        }
        private static string OrderTitle(int code) { switch (code) { case 0: return "свободен"; case 1: return "сбор"; case 2: return "стройка"; case 3: return "движение"; case 4: return "атака-марш"; case 5: return "удержание"; case 6: return "еда"; case 7: return "обучение"; case 8: return "производство"; case 9: return "разовое задание"; case 10: return "атака"; case 11: return "сон"; case 12: return "отдых"; case 13: return "путешествие"; case 14: return "в руднике"; case 15: return "переноска"; case 16: return "доставка"; case 17: return "доставка ягод"; case 18: return "охота"; case 19: return "доставка добычи"; default: return "—"; } }
        private Dictionary<string, object> FindUiUnit(uint id) { List<object> us = JsonValues.ChildArr(_ctx.UiState, "units"); if (us != null) foreach (object o in us) { var d = o as Dictionary<string, object>; if (d != null && JsonValues.Int(d, "id") == (int)id) return d; } return null; }
        private string BuildingTypeName(ushort code) { string[] table = _ctx != null && _ctx.Global != null ? _ctx.Global.BuildingTypes : null; if (table != null && code >= 1 && code <= table.Length && !string.IsNullOrEmpty(table[code - 1])) return table[code - 1]; return HexMetrics.BuildingType(code); }
        private Dictionary<string, object> FindMeta(string section, string id) { Dictionary<string, object> all = JsonValues.Child(_ctx.UiState, section); if (all == null || !all.TryGetValue(id, out object v)) return null; return v as Dictionary<string, object>; }
        private string ResourceTitle(string id) { Dictionary<string, object> meta = FindMeta("resources_meta", id); if (meta != null) { string title = JsonValues.Str(meta, "title", ""); if (!string.IsNullOrEmpty(title)) return title; } int i = Array.IndexOf(ResourceStripKeys, id); return i >= 0 ? ResourceShort[i] : id; }
        private string CostLine(Dictionary<string, object> meta) { var cost = JsonValues.Child(meta, "cost"); if (cost == null || cost.Count == 0) return "бесплатно"; var sb = new StringBuilder(); bool first = true; foreach (var kv in cost) { if (!first) sb.Append(", "); first = false; sb.Append(ResourceTitle(kv.Key)).Append(' ').Append(FormatAmount(Convert.ToDouble(kv.Value, CultureInfo.InvariantCulture))); } return sb.ToString(); }
        private void RefreshColonistCard(Dictionary<string, object> u, uint id)
        {
            string name = JsonValues.Str(u, "name", "Безымянный"); int age = JsonValues.Int(u, "age"); _colonistName.text = name + ", " + age + " " + AgeWord(age);
            _colonistAction.text = OrderRu(JsonValues.Str(u, "order_kind", "")) + (JsonValues.Bool(u, "auto_order") ? " · авто" : "");
            string genderKey = JsonValues.Str(u, "gender", "").ToLowerInvariant(); if (_genderBadge != null) _genderBadge.text = genderKey == "female" ? "♀" : genderKey == "male" ? "♂" : "•";
            float carryCapacity = (float)JsonValues.Num(u, "carry_capacity", 0.0); if (_actionProgressFill != null) _actionProgressFill.fillAmount = carryCapacity > 0f ? Mathf.Clamp01((float)JsonValues.Num(u, "carry_amount", 0.0) / carryCapacity) : 0f;
            UpdateColonistPortrait(u, id); if (_healthBarToggle != null) _healthBarToggle.SetIsOnWithoutNotify(_ctx.worldRenderer != null && _ctx.worldRenderer.ShowUnitHealthBars);
            float hp = JsonValues.Num(u, "max_hp") > 0 ? (float)(JsonValues.Num(u, "hp") / JsonValues.Num(u, "max_hp")) : 0f;
            // Unified bar range: any positive fraction is shown from 1% to 100%; the text always displays percent,
            // regardless of the raw numeric range (HP, satiety, joy, sleep debt).
            float health = Mathf.Clamp(hp, 0.01f, 1f), hunger = Mathf.Clamp(1f - (float)JsonValues.Num(u, "satiety", 1.0), 0.01f, 1f), joy = Mathf.Clamp((float)JsonValues.Num(u, "joy", 0.0) / 100f, 0.01f, 1f), fatigue = Mathf.Clamp((float)JsonValues.Num(u, "sleep_debt", 0.0), 0.01f, 1f);
            _needBars[0].fillAmount = health; _needBars[1].fillAmount = hunger; _needBars[2].fillAmount = joy; _needBars[3].fillAmount = fatigue;
            if (_needValueTexts != null)
            {
                _needValueTexts[0].text = Mathf.RoundToInt(health * 100f) + "%"; _needValueTexts[1].text = Mathf.RoundToInt(hunger * 100f) + "%"; _needValueTexts[2].text = Mathf.RoundToInt(joy * 100f) + "%"; _needValueTexts[3].text = Mathf.RoundToInt(fatigue * 100f) + "%";
                _needValueTexts[0].color = health < 0.3f ? _bloodHot : _ink; _needValueTexts[1].color = hunger > 0.7f ? _amber : _ink; _needValueTexts[2].color = joy < 0.3f ? _amber : _ink; _needValueTexts[3].color = fatigue > 0.7f ? _amber : _ink;
            }
            for (int i = 0; i < 4; i++) SetButtonState(_colonistTabs[i], i == _colonistTab);
            if (_colonistDetails != null) _colonistDetails.SetActive(_colonistTab >= 0);
            if (_colonistTab < 0) return;
            if (_colonistTab == 3) { _colonistBody.gameObject.SetActive(false); _colonistScheduleGrid.SetActive(true); if (_colonistScrollContent != null) _colonistScrollContent.sizeDelta = new Vector2(0f, Mathf.Max(_colonistViewportHeight, 120f)); var sched = JsonValues.Child(u, "schedule"); List<object> sday = sched != null ? JsonValues.ChildArr(sched, "weekday") : null; for (int h = 0; h < 24; h++) { string bl = sday != null && h < sday.Count ? Convert.ToString(sday[h]) : "free"; _colonistHourButtons[h].GetComponent<Image>().color = BlockColor(bl); _colonistHourButtons[h].interactable = true; } return; }
            _colonistBody.gameObject.SetActive(true); _colonistScheduleGrid.SetActive(false);
            var sb = new StringBuilder();
            if (_colonistTab == 0) { sb.Append("Здоровье ").Append(Mathf.RoundToInt(health * 100f)).Append("% · сытость ").Append(Mathf.RoundToInt((float)JsonValues.Num(u, "satiety", 1.0) * 100f)).Append("%\nРадость ").Append(Mathf.RoundToInt(joy * 100f)).Append("% · усталость ").Append(Mathf.RoundToInt(fatigue * 100f)).Append("%\n"); if (JsonValues.Bool(u, "forced_sleep")) sb.Append("Принудительный сон\n"); sb.Append("Статус: ").Append(OrderRu(JsonValues.Str(u, "order_kind", ""))); }
            else if (_colonistTab == 1) { var skills = JsonValues.Child(u, "skills"); if (skills != null) foreach (var kv in skills) if (Convert.ToInt32(kv.Value) > 0) sb.Append(WorkName(kv.Key)).Append(": ").Append(kv.Value).Append("   "); if (sb.Length == 0) sb.Append("Навыки ещё не развиты."); }
            else if (_colonistTab == 2) { var prio = JsonValues.Child(u, "priorities"); if (prio != null) { int n = 0; foreach (var kv in prio) { sb.Append(WorkName(kv.Key)).Append(": ").Append(kv.Value); if (++n % 2 == 0) sb.Append('\n'); else sb.Append("   "); } } }
            _colonistBody.text = sb.ToString(); if (_colonistBody != null && _colonistScrollContent != null) { float bh = Mathf.Max(120f, _colonistBody.preferredHeight + 12f); _colonistBody.rectTransform.sizeDelta = new Vector2(228f, bh); _colonistScrollContent.sizeDelta = new Vector2(0f, Mathf.Max(_colonistViewportHeight, bh)); }
        }

        private void RefreshInspector()
        {
            if (_ctx.worldRenderer == null || _ctx.Local == null) return; var sb = new StringBuilder(); List<uint> sel = _ctx.SelectedUnits();
            if (_inspectorPanel != null) _inspectorPanel.SetActive(sel.Count == 0);
            bool buildingSelected = sel.Count == 0 && _ctx.worldRenderer.SelectedBuildingId > 0;
            if (_pendingMoveBuildingId > 0 && (!buildingSelected || _ctx.worldRenderer.SelectedBuildingId != _pendingMoveBuildingId)) _pendingMoveBuildingId = 0;
            if (_inspectorTitle != null) _inspectorTitle.text = buildingSelected ? "Здание" : "Инспектор";
            if (_buildingPanel != null) _buildingPanel.SetActive(buildingSelected);
            if (_inspectorText != null) _inspectorText.gameObject.SetActive(!buildingSelected);
            if (_colonistCard != null) { _colonistCard.SetActive(sel.Count > 0); if (_colonistDetails != null) _colonistDetails.SetActive(sel.Count > 0 && _colonistTab >= 0 && !_ctx.MapView); if (_colonistPortraitCamera != null) _colonistPortraitCamera.enabled = sel.Count > 0; if (sel.Count > 0) { Dictionary<string, object> cu = FindUiUnit(sel[0]); if (cu != null) RefreshColonistCard(cu, sel[0]); } }
            if (sel.Count > 0) { Dictionary<string, object> u = FindUiUnit(sel[0]); sb.Append("<b>Колонист</b>\n"); if (u != null) { int age = JsonValues.Int(u, "age"); sb.Append(JsonValues.Str(u, "name", "Безымянный")).Append(" · ").Append(GenderRu(JsonValues.Str(u, "gender", ""))).Append(" · ").Append(age).Append(' ').Append(AgeWord(age)).Append('\n'); sb.Append("Здоровье ").Append(Mathf.Clamp(Mathf.RoundToInt((float)JsonValues.Num(u, "hp") / Mathf.Max(0.000001f, (float)JsonValues.Num(u, "max_hp")) * 100f), 1, 100)).Append("%\nСытость ").Append((JsonValues.Num(u, "satiety") * 100).ToString("0", CultureInfo.InvariantCulture)).Append("% · радость ").Append(JsonValues.Num(u, "joy").ToString("0", CultureInfo.InvariantCulture)).Append("\nУсталость ").Append((JsonValues.Num(u, "sleep_debt") * 100).ToString("0", CultureInfo.InvariantCulture)).Append("%\nПриказ: ").Append(OrderRu(JsonValues.Str(u, "order_kind", "—"))).Append(JsonValues.Bool(u, "auto_order") ? " (авто)" : " (вручную)").Append('\n'); if (JsonValues.Bool(u, "forced_sleep")) sb.Append("<color=#FFC45A>Принудительный сон</color>\n"); }
                foreach (object o in _ctx.Local.Units) { UnitData ud = (UnitData)o; if (ud.Id == sel[0]) { sb.Append("Клетка ").Append(FormatCell(new Vector2Int(ud.CellX, ud.CellY))).Append(" · действие ").Append(OrderTitle(ud.OrderCode)).Append("\n"); break; } }
                if (u != null) { var skills = JsonValues.Child(u, "skills"); if (skills != null) { sb.Append("\n<b>Навыки</b>\n"); foreach (var kv in skills) if (Convert.ToInt32(kv.Value) > 0) sb.Append(WorkName(kv.Key)).Append(": ").Append(kv.Value).Append("  "); sb.Append('\n'); } var eq = JsonValues.Child(u, "equipment"); if (eq != null) { sb.Append("\n<b>Экипировка</b>\n"); foreach (var kv in eq) sb.Append(EquipmentRu(kv.Key)).Append(": ").Append(ItemRu(Convert.ToString(kv.Value) ?? "")).Append('\n'); } }
            }
            else if (_ctx.worldRenderer.SelectedBuildingId > 0) { int bid = _ctx.worldRenderer.SelectedBuildingId; foreach (BuildingData b in _ctx.Local.Buildings) { if (b.Id != bid) continue; string type = BuildingTypeName(b.Code); var meta = FindMeta("buildings_meta", type); RefreshBuildingPanel(b, type, meta); sb.Append("<b>").Append(meta != null ? JsonValues.Str(meta, "title", type) : type).Append("</b>\nКатегория: ").Append(CategoryRu(type)).Append("\nID ").Append(b.Id).Append(" · клетка ").Append(FormatCell(new Vector2Int((int)b.CellX, (int)b.CellY))).Append("\nСостояние: ").Append(b.Complete ? "готово" : "стройка " + (b.WorkPercent * 100f).ToString("0", CultureInfo.InvariantCulture) + "%").Append('\n'); if (!b.Complete) sb.Append("Работа: ").Append(b.WorkDone.ToString("0.0", CultureInfo.InvariantCulture)).Append(" / ").Append(b.WorkRequired.ToString("0.0", CultureInfo.InvariantCulture)).Append('\n'); else sb.Append("Готово к производству.\n"); if (meta != null) sb.Append("Стоимость: ").Append(CostLine(meta)).Append("\nРабочих мест: ").Append(JsonValues.Int(meta, "worker_slots", 0)).Append("\nМакс. склад: ").Append(JsonValues.Int(meta, "storage_slots", 0)).Append('\n'); break; } }
            else if (_ctx.worldRenderer.SelectedDepositId > 0) { int did = _ctx.worldRenderer.SelectedDepositId; foreach (object o in _ctx.Local.Deposits) { DepositData d = (DepositData)o; if ((int)d.Id != did) continue; string rn = _ctx.Local.ResourceName(d.ResourceCode); sb.Append("<b>Залежь: ").Append(ResourceTitle(rn)).Append("</b>\nID ").Append(d.Id).Append(" · гексов: ").Append(d.CellCount).Append("\nЗапас на гекс: ").Append(d.AmountPerHex.ToString("0.0", CultureInfo.InvariantCulture)).Append("\nВсего: ").Append((d.AmountPerHex * d.CellCount).ToString("0", CultureInfo.InvariantCulture)).Append(d.SurfaceStone ? "\nПоверхностный камень" : "\nРудная залежь"); break; } }
            else { GlobalSectorData sec = _ctx.Global.Sector((uint)_ctx.CurrentSector); if (sec != null) { sb.Append("<b>Провинция ").Append(_ctx.CurrentSector + 1).Append(" · ").Append(BiomeRu(GlobalMap3DRenderer.BiomeName(sec.BiomeCode))).Append("</b>\nВладелец: ").Append(sec.Owner == 0 ? "нейтральная" : "фракция " + sec.Owner).Append("\nПрисутствие: ").Append(sec.OwnerPresence.ToString("0.0", CultureInfo.InvariantCulture)).Append(" против ").Append(sec.ChallengerPresence.ToString("0.0", CultureInfo.InvariantCulture)).Append(" (претендент: ").Append(sec.ContestingFactionId == 0 ? "—" : "#" + sec.ContestingFactionId).Append(")\n"); if (sec.ControlProgress > 0.001f) sb.Append("Захват: ").Append((sec.ControlProgress * 100f).ToString("0", CultureInfo.InvariantCulture)).Append("% · осталось ~").Append(Mathf.CeilToInt((1f - sec.ControlProgress) * 24f)).Append(" ч\n"); else sb.Append("Контроль стабилен\n"); sb.Append("Ваша колония: ").Append(_ctx.CurrentColonyId != 0 ? "#" + _ctx.CurrentColonyId : "нет").Append("\n\nВыберите колониста, здание или залежь кликом по миру.\n"); } }
            if (sel.Count > 1) sb.Append("\nВыделено колонистов: ").Append(sel.Count).Append('\n'); if (!buildingSelected) _inspectorText.text = sb.ToString();
        }
        private bool GetSelectedBuildingData(out BuildingData found)
        {
            found = default; if (_ctx == null || _ctx.Local == null || _ctx.worldRenderer == null) return false; int bid = _ctx.worldRenderer.SelectedBuildingId; if (bid <= 0) return false;
            foreach (BuildingData b in _ctx.Local.Buildings) if (b.Id == bid) { found = b; return true; } return false;
        }
        private Dictionary<string, object> FindUiBuilding(uint buildingId)
        {
            List<object> bs = _ctx != null && _ctx.UiState != null ? JsonValues.ChildArr(_ctx.UiState, "buildings") : null; if (bs == null) return null;
            foreach (object o in bs) { var d = o as Dictionary<string, object>; if (d != null && JsonValues.Int(d, "id") == (int)buildingId) return d; } return null;
        }
        private string BuildingRecipeId(uint bid, BuildingData b)
        {
            Dictionary<string, object> ui = FindUiBuilding(bid); return ui != null ? JsonValues.Str(ui, "recipe_id", "") : "";
        }
        private List<uint> BuildingWorkerIds(uint bid)
        {
            var ids = new List<uint>(); List<object> us = _ctx != null && _ctx.UiState != null ? JsonValues.ChildArr(_ctx.UiState, "units") : null; if (us == null) return ids;
            foreach (object o in us) { var d = o as Dictionary<string, object>; if (d == null || JsonValues.Int(d, "owner") != _ctx.playerId) continue; if (JsonValues.Int(d, "order_task_id") != (int)bid) continue; string ok = JsonValues.Str(d, "order_kind", ""); if (string.IsNullOrEmpty(ok) || ok == "build") continue; ids.Add((uint)JsonValues.Int(d, "id")); }
            return ids;
        }
        private Dictionary<string, object> FindRecipe(string type, string recipeId)
        {
            if (string.IsNullOrEmpty(recipeId) || !_recipesByBuilding.TryGetValue(type, out var list)) return null;
            foreach (var r in list) if (Convert.ToString(r["_id"]) == recipeId) return r; return null;
        }
        private static string RecipeTitle(Dictionary<string, object> recipe, string fallback) { if (recipe == null) return string.IsNullOrEmpty(fallback) ? "—" : fallback; string title = Convert.ToString(recipe.ContainsKey("title") ? recipe["title"] : "") ?? ""; return string.IsNullOrEmpty(title) ? fallback : title; }
        private void RefreshBuildingPanel(BuildingData b, string type, Dictionary<string, object> meta)
        {
            int bid = (int)b.Id; string recipeKey = BuildingRecipeId((uint)bid, b); bool complete = b.Complete; string title = meta != null ? JsonValues.Str(meta, "title", type) : type;
            Dictionary<string, object> uiBuilding = FindUiBuilding((uint)bid); bool stopped = complete && uiBuilding != null && JsonValues.Str(uiBuilding, "idle_reason", "") == "stopped";
            _buildingTitle.text = title; _buildingSub.text = CategoryRu(type) + " · клетка " + FormatCell(new Vector2Int((int)b.CellX, (int)b.CellY)) + " · " + (complete ? "готово" : "строится");
            float progress = complete ? Mathf.Clamp01(b.RecipeProgress) : Mathf.Clamp01(b.WorkPercent); _buildingProgressFill.fillAmount = Mathf.Clamp(progress, 0.01f, 1f); _buildingProgressText.text = Mathf.Clamp(Mathf.RoundToInt(progress * 100f), 1, 100) + "%";
            if (!complete) _buildingProgressLabel.text = "СТРОИТЕЛЬСТВО"; else if (stopped) _buildingProgressLabel.text = "РАБОТА ОСТАНОВЛЕНА · " + RecipeTitle(FindRecipe(type, recipeKey), recipeKey); else if (string.IsNullOrEmpty(recipeKey)) _buildingProgressLabel.text = "ПРОИЗВОДСТВО НЕ НАЗНАЧЕНО"; else _buildingProgressLabel.text = "ПРОИЗВОДСТВО · " + RecipeTitle(FindRecipe(type, recipeKey), recipeKey);
            var workers = BuildingWorkerIds((uint)bid); int slots = meta != null ? JsonValues.Int(meta, "worker_slots", 0) : 0;
            var sig = new StringBuilder(); sig.Append(bid).Append('|').Append(complete).Append('|').Append(slots); foreach (uint uid in workers) { sig.Append('|').Append(uid); var u = FindUiUnit(uid); if (u != null) sig.Append(JsonValues.Str(u, "name", "")); }
            if (sig.ToString() != _buildingWorkerSig)
            {
                _buildingWorkerSig = sig.ToString(); for (int i = _buildingWorkerContent.childCount - 1; i >= 0; i--) Destroy(_buildingWorkerContent.GetChild(i).gameObject);
                for (int i = 0; i < Mathf.Min(slots, 3); i++)
                {
                    float x = i * 124f;
                    if (i < workers.Count) { uint uid = workers[i]; Dictionary<string, object> u = FindUiUnit(uid); Button cell = Button(_buildingWorkerContent, "WorkerCell_" + uid, "", x, 0f, 116f, 70f, () => FireBuildingWorker(uid), 10, _buttonColor, null, TextAnchor.MiddleLeft); Text ht = cell.GetComponentInChildren<Text>(); if (ht != null) ht.gameObject.SetActive(false);
                        GameObject pgo = new GameObject("WorkerPortrait", typeof(RectTransform), typeof(Image)); pgo.transform.SetParent(cell.transform, false); RectTransform prt = Rect(pgo); prt.anchoredPosition = new Vector2(5f, -7f); prt.sizeDelta = new Vector2(34f, 34f); Image pi = pgo.GetComponent<Image>(); pi.sprite = SquadPortraitSprite(uid); pi.raycastTarget = false;
                        Text nm = Label(cell.transform, "WorkerName", u != null ? JsonValues.Str(u, "name", "Колонист") : "Колонист", 43f, 5f, 68f, 26f, 10, TextAnchor.MiddleLeft, _inkHot); nm.horizontalOverflow = HorizontalWrapMode.Wrap; nm.verticalOverflow = VerticalWrapMode.Truncate; Label(cell.transform, "WorkerHint", "клик — освободить", 43f, 34f, 68f, 24f, 8, TextAnchor.MiddleLeft, _faint).horizontalOverflow = HorizontalWrapMode.Wrap;
                    }
                    else Button(_buildingWorkerContent, "WorkerEmpty_" + i, "＋\nсвободно", x, 0f, 116f, 70f, OnStaffBuildingClick, 10, Rgb(0x15110d, 0f), _faint);
                }
            }
            _buildingStaffButton.interactable = complete && _recipesByBuilding.ContainsKey(type);
            _buildingStopButton.interactable = complete && (stopped || !string.IsNullOrEmpty(recipeKey)); Text stopText = _buildingStopButton.GetComponentInChildren<Text>(); if (stopText != null) stopText.text = stopped ? "Возобновить" : "Стоп";
            _buildingMoveButton.interactable = complete; _buildingDismantleButton.interactable = true;
            Text dismantleText = _buildingDismantleButton.GetComponentInChildren<Text>(); if (dismantleText != null) dismantleText.text = complete ? "Разрушить" : "Отменить заказ";
            bool moving = _pendingMoveBuildingId == bid; Text mt = _buildingMoveButton.GetComponentInChildren<Text>(); if (mt != null) mt.text = moving ? "Отменить" : "Перенести"; SetButtonState(_buildingMoveButton, moving);
            _buildingHint.text = !complete ? "Здание в очереди и ещё не построено. Выберите колонистов и кликните по площадке, чтобы назначить строителей; «Отменить заказ» снимет проект и вернёт полную стоимость." : stopped ? "Работа остановлена, полоска прогресса над зданием скрыта. «Возобновить» продолжит рецепт с сохранённого прогресса." : moving ? "Перенос: ЛКМ по свободной клетке мира. Повторное нажатие «Отменить» — отмена." : "Клик по портрету рабочего освобождает его. «Стоп» скрывает полоску и останавливает работу; «Возобновить» продолжает её. «Разрушить» возвращает половину стоимости здания.";
            RefreshBuildingRecipes(type, recipeKey, complete);
        }
        private void RefreshBuildingRecipes(string type, string recipeKey, bool complete)
        {
            _recipesByBuilding.TryGetValue(type, out var list); var research = JsonValues.Child(_ctx.UiState, "research"); var known = new HashSet<string>(); List<object> ts = research != null ? JsonValues.ChildArr(research, "techs") : null; if (ts != null) foreach (object o in ts) known.Add(Convert.ToString(o));
            var sig = new StringBuilder(); sig.Append(type).Append('|').Append(recipeKey).Append('|').Append(complete); if (list != null) foreach (var r in list) { string rq = Convert.ToString(r.ContainsKey("requires_tech") ? r["requires_tech"] : "") ?? ""; sig.Append('|').Append(rq).Append(known.Contains(rq) ? '1' : '0'); }
            if (sig.ToString() == _buildingRecipeSig) return; _buildingRecipeSig = sig.ToString();
            for (int i = _buildingRecipeContent.childCount - 1; i >= 0; i--) Destroy(_buildingRecipeContent.GetChild(i).gameObject);
            if (list == null || list.Count == 0) { Label(_buildingRecipeContent, "NoRecipes", "У этого здания нет рецептов.", 4f, 4f, 340f, 26f, 12, TextAnchor.MiddleLeft, _faint); _buildingRecipeContent.sizeDelta = new Vector2(0f, 246f); _buildingRecipeScroll.verticalNormalizedPosition = 1f; return; }
            int index = 0;
            foreach (var r in list)
            {
                string rid = Convert.ToString(r.ContainsKey("_id") ? r["_id"] : "") ?? ""; string rq = Convert.ToString(r.ContainsKey("requires_tech") ? r["requires_tech"] : "") ?? ""; bool locked = !string.IsNullOrEmpty(rq) && !known.Contains(rq); bool selected = rid == recipeKey;
                string text = RecipeTitle(r, rid) + (locked ? "   [нужна технология]" : "") + (selected ? "   · выбран" : ""); string idCopy = rid;
                Button rb = Button(_buildingRecipeContent, "Recipe_" + rid, text, 0f, index * 36f, 346f, 34f, () => OnRecipeClick(idCopy), 12, selected ? Rgb(0x2a1d11, 0.98f) : null, locked ? _faint : _ink, TextAnchor.MiddleLeft); rb.interactable = !locked && complete;
                index++;
            }
            _buildingRecipeContent.sizeDelta = new Vector2(0f, Mathf.Max(246f, index * 36f + 4f)); _buildingRecipeScroll.verticalNormalizedPosition = 1f;
        }
        private void OnRecipeClick(string recipeId)
        {
            if (!GetSelectedBuildingData(out BuildingData b) || !b.Complete) return; string type = BuildingTypeName(b.Code);
            bool ok = _ctx.SendCommand(CommandJson.Create("set_recipe", _ctx.playerId, null, null, null, b.Id, "{\"building_id\":" + b.Id + ",\"recipe_id\":\"" + CommandJson.Escape(recipeId) + "\"}"));
            _buildingRecipeSig = ""; _uiDirty(); _ctx.Notify(ok ? "Рецепт выбран: " + RecipeTitle(FindRecipe(type, recipeId), recipeId) : "Рецепт не принят");
        }
        private void OnStopBuildingClick()
        {
            if (!GetSelectedBuildingData(out BuildingData b) || !b.Complete) return;
            Dictionary<string, object> uiBuilding = FindUiBuilding(b.Id); bool stopped = uiBuilding != null && JsonValues.Str(uiBuilding, "idle_reason", "") == "stopped";
            bool ok; string msg;
            if (stopped)
            {
                string recipeId = BuildingRecipeId(b.Id, b); if (string.IsNullOrEmpty(recipeId)) { string type = BuildingTypeName(b.Code); var meta = FindMeta("buildings_meta", type); if (meta != null) recipeId = JsonValues.Str(meta, "default_recipe", ""); }
                if (string.IsNullOrEmpty(recipeId)) { _ctx.Notify("У здания нет рецепта для возобновления"); return; }
                ok = _ctx.SendCommand(CommandJson.Create("set_recipe", _ctx.playerId, null, null, null, b.Id, "{\"building_id\":" + b.Id + ",\"recipe_id\":\"" + CommandJson.Escape(recipeId) + "\"}")); msg = ok ? "Работа здания возобновлена" : "Не удалось возобновить работу";
            }
            else
            {
                ok = _ctx.SendCommand(CommandJson.Create("set_recipe", _ctx.playerId, null, null, null, b.Id, "{\"building_id\":" + b.Id + ",\"recipe_id\":\"\"}")); msg = ok ? "Работа здания остановлена" : "Не удалось остановить работу";
            }
            _buildingRecipeSig = ""; _uiDirty(); _ctx.Notify(msg);
        }
        private void OnStartMoveBuildingClick()
        {
            if (!GetSelectedBuildingData(out BuildingData b) || !b.Complete) return; int bid = (int)b.Id; _pendingMoveBuildingId = _pendingMoveBuildingId == bid ? 0 : bid; _uiDirty();
            _ctx.Notify(_pendingMoveBuildingId == bid ? "Перенос: ЛКМ по свободной клетке мира" : "Перенос отменён");
        }
        private void OnDismantleBuildingClick()
        {
            if (!GetSelectedBuildingData(out BuildingData b)) return; bool cancelling = !b.Complete;
            bool ok = _ctx.SendCommand(CommandJson.Create("dismantle_building", _ctx.playerId, null, null, null, b.Id, "{\"building_id\":" + b.Id + "}")); if (ok && _ctx.worldRenderer != null) _ctx.worldRenderer.ClearSelection(); _uiDirty(); _ctx.Notify(ok ? (cancelling ? "Заказ на строительство отменён" : "Команда на разрушение отправлена") : (cancelling ? "Не удалось отменить заказ" : "Разрушение не принято"));
        }
        private void FireBuildingWorker(uint uid)
        {
            bool ok = _ctx.SendCommand(CommandJson.Create("stop", _ctx.playerId, new List<uint> { uid })); _uiDirty(); _ctx.Notify(ok ? "Колонист освобождён от работы в здании" : "Не удалось освободить колониста");
        }
        private void OnStaffBuildingClick()
        {
            if (!GetSelectedBuildingData(out BuildingData b) || !b.Complete) return; string type = BuildingTypeName(b.Code); string recipeId = BuildingRecipeId(b.Id, b);
            if (string.IsNullOrEmpty(recipeId)) { _ctx.Notify("Сначала выберите рецепт здания"); return; }
            var workers = BuildingWorkerIds(b.Id); uint newUid = 0; double best = -1.0; string needSkill = ""; int minLevel = 0; var rec = FindRecipe(type, recipeId); if (rec != null) { var req = JsonValues.Child(rec, "requires"); if (req != null) { needSkill = JsonValues.Str(req, "skill", ""); minLevel = JsonValues.Int(req, "min_level", 0); } }
            List<object> us = JsonValues.ChildArr(_ctx.UiState, "units"); if (us != null) foreach (object o in us) { var d = o as Dictionary<string, object>; if (d == null || JsonValues.Int(d, "owner") != _ctx.playerId) continue; uint uid = (uint)JsonValues.Int(d, "id"); if (workers.Contains(uid) || JsonValues.Num(d, "hp", 1.0) <= 0.0) continue; var sk = JsonValues.Child(d, "skills"); int level = sk != null ? JsonValues.Int(sk, needSkill, 0) : 0; if (level < minLevel) continue; double score = level * 100.0 + JsonValues.Num(d, "hp", 0.0); if (score > best) { best = score; newUid = uid; } }
            if (newUid == 0) { _ctx.Notify("Нет свободного подходящего колониста"); return; }
            if (workers.Count >= Mathf.Max(1, JsonValues.Int(FindMeta("buildings_meta", type), "worker_slots", 1))) _ctx.SendCommand(CommandJson.Create("stop", _ctx.playerId, new List<uint> { workers[workers.Count - 1] }));
            bool ok = _ctx.SendCommand(CommandJson.Create("set_recipe", _ctx.playerId, new List<uint> { newUid }, null, null, b.Id, "{\"building_id\":" + b.Id + ",\"recipe_id\":\"" + CommandJson.Escape(recipeId) + "\"}"));
            _buildingWorkerSig = ""; _buildingRecipeSig = ""; _uiDirty(); _ctx.Notify(ok ? "Колонист назначен в здание" : "Назначение не принято");
        }
        public bool TryMoveBuildingClick(Vector2Int worldCell)
        {
            if (_pendingMoveBuildingId <= 0 || _ctx == null) return false; int bid = _pendingMoveBuildingId; _pendingMoveBuildingId = 0; Vector2Int local = _ctx.WorldToProvinceLocal(_ctx.CurrentSector, worldCell);
            bool ok = _ctx.SendCommand(CommandJson.Create("move_building", _ctx.playerId, null, local.x, local.y, (uint)bid, "{\"building_id\":" + bid + "}")); _uiDirty(); _ctx.Notify(ok ? "Команда переноса здания отправлена" : "Перенос не принят"); return true;
        }
        private void RefreshStrategy()
        {
            if (!_uiBuilt || _ctx == null || _ctx.Global == null) return; if (_mapTabButtons != null) for (int i = 0; i < _mapTabButtons.Length; i++) SetButtonState(_mapTabButtons[i], i == _strategyTab); GlobalSectorData sec = _ctx.Global.Sector((uint)Mathf.Max(0, _ctx.SelectedMapSector)); var sb = new StringBuilder();
            if (sec != null) { sb.Append("<b>Провинция ").Append(_ctx.SelectedMapSector + 1).Append(" · ").Append(BiomeRu(GlobalMap3DRenderer.BiomeName(sec.BiomeCode))).Append("</b>\n"); sb.Append("Владелец: ").Append(sec.Owner == 0 ? "нейтральная" : "фракция " + sec.Owner).Append(" · угроза ").Append((sec.Threat * 100f).ToString("0", CultureInfo.InvariantCulture)).Append("%\n"); sb.Append("Присутствие: ").Append(sec.OwnerPresence.ToString("0.0", CultureInfo.InvariantCulture)).Append(" против ").Append(sec.ChallengerPresence.ToString("0.0", CultureInfo.InvariantCulture)).Append(" · претендент ").Append(sec.ContestingFactionId == 0 ? "—" : "#" + sec.ContestingFactionId).Append('\n'); sb.Append("Удержание: ").Append((sec.ControlProgress * 100f).ToString("0", CultureInfo.InvariantCulture)).Append("%"); if (sec.ControlProgress > 0.001f) sb.Append(" · до закрепления ~").Append(Mathf.CeilToInt((1f - sec.ControlProgress) * 24f)).Append(" ч"); sb.Append('\n'); sb.Append("Разведан: ").Append(sec.Explored ? "да" : "нет").Append(" · колония: ").Append(sec.ColonyId == 0 ? "нет" : "#" + sec.ColonyId + " (население " + sec.ColonyPopulation + ")").Append('\n'); }
            _strategySectorText.text = sb.ToString(); _btnEnter.interactable = sec != null && sec.ColonyId != 0; _btnExplore.interactable = sec != null; _btnTravel.interactable = sec != null;
            var body = new StringBuilder(); body.Append("<b>").Append(StrategyNames[_strategyTab]).Append("</b>\n\n");
            if (_strategyTab == 0) { List<object> cs = JsonValues.ChildArr(_ctx.UiState, "colonies"); if (cs != null) foreach (object o in cs) { var c = o as Dictionary<string, object>; if (c == null) continue; body.Append("#").Append(JsonValues.Int(c, "id")).Append(" ").Append(JsonValues.Str(c, "name", "Колония")).Append("\n  сектор ").Append(JsonValues.Int(c, "sector_id") + 1).Append(" · население ").Append(JsonValues.Int(c, "population")).Append(" · стадия ").Append(JsonValues.Int(c, "stage") + 1).Append(" · владелец ").Append(JsonValues.Int(c, "owner")).Append('\n'); } }
            else if (_strategyTab == 1) { int active = 0; foreach (RouteData r in _ctx.Global.Routes) if (r.Points.Count > 1) active++; body.Append("Активных маршрутов: ").Append(active).Append("\nВсего юнитов: ").Append(_ctx.Global.Units.Count).Append("\nПостроек: ").Append(_ctx.Global.Buildings.Count).Append("\n\nЛогистика отправки между секторами пока выполняется вручную: выделите отряд и нажмите ПКМ по сектору на карте.\n"); Dictionary<string, object> stock = JsonValues.Child(_ctx.UiState, "stock"); if (stock != null) { body.Append("\n<b>Склад игрока</b>\n"); foreach (var kv in stock) { double v = Convert.ToDouble(kv.Value, CultureInfo.InvariantCulture); if (v > 0.01) body.Append(ResourceTitle(kv.Key)).Append(": ").Append(FormatAmount(v)).Append("  "); } } }
            else { body.Append("<b>Фракции</b>\n"); body.Append("Люди (#1) — ваша фракция: универсальная экономика.\nДворфы (#2) — мастера недр и стройки.\nОрки (#3) — быстрый сбор и численность.\n\n"); int ownersGreater = 0; List<object> cs = JsonValues.ChildArr(_ctx.UiState, "colonies"); if (cs != null) foreach (object o in cs) { var c = o as Dictionary<string, object>; if (c != null && JsonValues.Int(c, "owner") > 1) ownersGreater++; } body.Append("Чужих поселений: ").Append(ownersGreater).Append("\nСоюзы и торговые соглашения в текущей версии ядра не реализованы (alliances_not_implemented).\n"); }
            _strategyText.text = body.ToString();
        }
        private void RefreshBuildLabels()
        {
            if (_buildLabels.Count == 0) return; var research = JsonValues.Child(_ctx.UiState, "research"); List<object> known = research != null ? JsonValues.ChildArr(research, "techs") : null; var knownSet = new HashSet<string>(); if (known != null) foreach (object o in known) knownSet.Add(Convert.ToString(o));
            for (int i = 0; i < _buildButtons.Count && i < _buildIds.Count; i++) { string id = _buildIds[i]; Dictionary<string, object> meta = FindMeta("buildings_meta", id); if (meta == null) continue; bool buildable = JsonValues.Bool(meta, "buildable", true); string tech = JsonValues.Str(meta, "requires_tech", ""); bool techOk = string.IsNullOrEmpty(tech) || knownSet.Contains(tech); _buildButtons[i].interactable = buildable && techOk; string desc = JsonValues.Str(meta, "description", ""); if (desc.Length > 86) desc = desc.Substring(0, 84) + "…"; _buildLabels[i].text = "<b>[" + CategoryRu(id) + "] " + JsonValues.Str(meta, "title", id) + "</b>  ·  " + CostLine(meta) + (!buildable ? "  (улучшение)" : !techOk ? "  [нужна технология]" : "") + (desc.Length > 0 ? "\n" + desc : ""); _buildLabels[i].color = _buildButtons[i].interactable ? _ink : _faint; }
        }
        private void RefreshTechLabels()
        {
            if (_techButtons.Count == 0) return; var research = JsonValues.Child(_ctx.UiState, "research"); var known = new HashSet<string>(); List<object> ts = research != null ? JsonValues.ChildArr(research, "techs") : null; if (ts != null) foreach (object o in ts) known.Add(Convert.ToString(o)); List<object> queue = research != null ? JsonValues.ChildArr(research, "queue") : null;
            for (int i = 0; i < _techButtons.Count; i++) { string id = _techIds[i]; Dictionary<string, object> meta = FindMeta("techs_meta", id); if (meta == null) continue; bool done = known.Contains(id); bool queued = queue != null && queue.Contains(id); List<string> reqs = TechRequires(meta); bool locked = !done && reqs.Count > 0 && reqs.Exists(r => !known.Contains(r)); _techButtons[i].interactable = !done && !queued && !locked; string status = done ? "Изучено" : queued ? "В очереди" : locked ? "Заблокировано" : "Доступно"; _techLabels[i].text = "<b>" + JsonValues.Str(meta, "title", id) + "</b>  ·  " + status + "  ·  " + CostLine(meta) + "  ·  " + JsonValues.Num(meta, "time").ToString("0", CultureInfo.InvariantCulture) + "с"; _techLabels[i].color = done ? _muted : queued ? _goldSoft : locked ? _faint : _ink; }
        }
        private void RefreshSchedule()
        {
            List<uint> selected = _ctx.SelectedUnits(); Dictionary<string, object> u = selected.Count == 1 ? FindUiUnit(selected[0]) : null; if (u == null) { _scheduleHint.text = "Выберите одного колониста в локальном виде."; for (int h = 0; h < 24; h++) { _hourButtons[h].interactable = false; _hourButtons[h].GetComponent<Image>().color = _buttonColor; _hourLabels[h].color = _muted; _hourLabels[h].text = "—"; } for (int i = 0; i < WorkOrder.Length; i++) { _priorityTexts[i].text = "—"; _priorityMinus[i].interactable = false; _priorityPlus[i].interactable = false; } return; }
            _scheduleHint.text = JsonValues.Str(u, "name", "Колонист") + " · будний день (недельный график — в ядре сохраняется отдельно)"; Dictionary<string, object> schedule = JsonValues.Child(u, "schedule"); List<object> day = schedule != null ? JsonValues.ChildArr(schedule, "weekday") : null; for (int h = 0; h < 24; h++) { string block = day != null && h < day.Count ? Convert.ToString(day[h]) : "free"; int bi = Mathf.Max(0, Array.IndexOf(BlockKeys, block)); _hourButtons[h].interactable = true; _hourButtons[h].GetComponent<Image>().color = BlockColor(block); _hourLabels[h].color = _inkHot; _hourLabels[h].text = h.ToString("00") + "\n" + BlockLetters[bi]; }
            Dictionary<string, object> prio = JsonValues.Child(u, "priorities"); for (int i = 0; i < WorkOrder.Length; i++) { _priorityTexts[i].text = prio != null ? JsonValues.Int(prio, WorkOrder[i], 0).ToString() : "0"; _priorityMinus[i].interactable = true; _priorityPlus[i].interactable = true; }
        }
        private void RefreshSquadWindow()
        {
            if (_squadContent == null || _ctx.UiState == null) return; List<object> sqs = JsonValues.ChildArr(_ctx.UiState, "squads"); var sig = new StringBuilder(); if (sqs != null) foreach (object o in sqs) { var d = o as Dictionary<string, object>; if (d == null) continue; if (JsonValues.Int(d, "owner") != _ctx.playerId) continue; sig.Append(JsonValues.Int(d, "id")).Append(':').Append(JsonValues.Str(d, "order_kind")).Append(',').Append(JsonValues.ChildArr(d, "member_ids")?.Count ?? 0).Append(';'); }
            int selectedN = _ctx.SelectedUnits().Count; _squadInfo.text = "Выделено колонистов: " + selectedN + " (для формирования нужно 2–20).";
            if (sig.ToString() == _squadSignature) return; _squadSignature = sig.ToString(); for (int i = _squadContent.childCount - 1; i >= 0; i--) Destroy(_squadContent.GetChild(i).gameObject);
            float y = 0f; if (sqs != null) foreach (object o in sqs)
            {
                var d = o as Dictionary<string, object>; if (d == null || JsonValues.Int(d, "owner") != _ctx.playerId) continue; uint sid = (uint)JsonValues.Int(d, "id"); var ids = JsonValues.ChildArr(d, "member_ids"); int n = ids != null ? ids.Count : 0; Label(_squadContent, "SquadLabel", "Отряд #" + sid + " · " + n + " чел. · " + JsonValues.Str(d, "order_kind", "ожидает"), 0f, y, 440f, 28f, 16, TextAnchor.MiddleLeft, _ink);
                Button(_squadContent, "SelectSquad_" + sid, "Выбрать", 0f, y + 29f, 82f, 30f, () => SelectSquad(sid), 14); Button(_squadContent, "StopSquad_" + sid, "Стоп", 86f, y + 29f, 62f, 30f, () => SimpleSquadCommand("squad_stop", sid), 14); Button(_squadContent, "HoldSquad_" + sid, "Держать", 152f, y + 29f, 82f, 30f, () => SimpleSquadCommand("squad_hold", sid), 14); Button(_squadContent, "MapSquad_" + sid, "На карту →", 238f, y + 29f, 96f, 30f, () => SelectSquadAndMap(sid), 14); Button(_squadContent, "DisbandSquad_" + sid, "Распустить", 338f, y + 29f, 104f, 30f, () => DisbandSquad(sid), 14, Rgb(0x3a1b17, 0.98f)); y += 68f;
            }
        }
        private void RefreshAudio() { if (_ctx.audioManager == null) return; for (int i = 0; i < 3; i++) { float v = _ctx.audioManager.GetVolume((AudioChannel)i); if (_volumeSliders[i] != null) _volumeSliders[i].SetValueWithoutNotify(v); if (_volumeLabels[i] != null) _volumeLabels[i].text = Mathf.RoundToInt(v * 100f) + "%"; } }

        private void SendUnitOrder(string kind) { List<uint> ids = _ctx.SelectedUnits(); if (ids.Count == 0) { _ctx.Notify("Сначала выделите колонистов."); return; } bool ok = _ctx.SendCommand(CommandJson.Create(kind, _ctx.playerId, ids)); _ctx.Notify(ok ? (kind == "stop" ? "Приказ: стоп" : "Приказ: держать позицию") : "Приказ не принят"); _uiDirty(); }
        private void CommandMove() { if (_ctx.worldRenderer == null) return; Vector2Int h = _ctx.worldRenderer.HoverCell; if (h.x < 0 || _ctx.Local == null || h.x >= _ctx.Local.Width || h.y >= _ctx.Local.Height) { _ctx.Notify("Идти: наведите курсор на клетку мира и нажмите «Идти»."); return; } bool ok = _ctx.OrderSelectedAtCell(h); _ctx.Notify(ok ? "Приказ: идти" : "Приказ не принят"); }
        private bool UnitCell(uint id, out int x, out int y) { x = 0; y = 0; Dictionary<string, object> u = FindUiUnit(id); var cell = u != null ? JsonValues.ChildArr(u, "cell") : null; if (cell == null || cell.Count < 2) return false; x = Convert.ToInt32(cell[0]); y = Convert.ToInt32(cell[1]); return true; }
        private void CommandPatrol() { List<uint> ids = _ctx.SelectedUnits(); if (ids.Count == 0) { _ctx.Notify("Сначала выделите отряд для патруля."); return; } if (!UnitCell(ids[0], out int x, out int y)) { _ctx.Notify("Не удалось определить клетку патруля."); return; } string ps = "{\"points\":[[" + x + "," + y + "],[" + (x + 2) + "," + y + "]]}"; bool ok = _ctx.SendCommand(CommandJson.Create("patrol", _ctx.playerId, ids, null, null, 0, ps)); _ctx.Notify(ok ? "Патруль назначен" : "Патруль недоступен"); _uiDirty(); }
        private void CommandAttack() { List<uint> ids = _ctx.SelectedUnits(); if (ids.Count == 0) { _ctx.Notify("Сначала выделите бойцов."); return; } UnitData? target = null; foreach (UnitData u in _ctx.Local.Units) if (u.Owner != _ctx.playerId) { target = u; break; } if (target == null) { _ctx.Notify("В этом секторе нет цели для атаки."); return; } bool ok = _ctx.SendCommand(CommandJson.Create("attack", _ctx.playerId, ids, null, null, target.Value.Id)); _ctx.Notify(ok ? "Приказ: атака" : "Цель недоступна"); _uiDirty(); }
        private Vector2Int FindBuildPreviewCell(int footprint)
        {
            if (_ctx.Local == null || _ctx.Local.Units.Count == 0) return new Vector2Int(-999, -999);
            UnitData anchor = default; bool have = false; foreach (UnitData u in _ctx.Local.Units) if (u.Owner == _ctx.playerId) { anchor = u; have = true; break; }
            if (!have) anchor = _ctx.Local.Units[0];
            for (int r = 1; r <= 5; r++) for (int dy = -r; dy <= r; dy++) for (int dx = -r; dx <= r; dx++)
            {
                if (Mathf.Abs(dx) > r || Mathf.Abs(dy) > r) continue; int cx = anchor.CellX + dx, cy = anchor.CellY + dy;
                if (cx < 0 || cy < 0 || cx >= _ctx.Local.Width || cy >= _ctx.Local.Height) continue;
                bool ok = true; foreach (Vector2Int p in HexMetrics.FootprintCellsBySize(footprint, cx, cy, 0)) { if (p.x < 0 || p.y < 0 || p.x >= _ctx.Local.Width || p.y >= _ctx.Local.Height) { ok = false; break; } LocalCellData c = _ctx.Local.CellAt(p.x, p.y); if (!c.Passable || c.EntryBlocked || c.HasBuilding || c.UnitCount != 0 || c.HasResource) { ok = false; break; } }
                if (ok) return new Vector2Int(cx, cy);
            }
            return new Vector2Int(anchor.CellX, anchor.CellY);
        }
        private void OnBuildClicked(string typeId) { if (_ctx.worldRenderer == null) return; Dictionary<string, object> meta = FindMeta("buildings_meta", typeId); int footprint = meta != null ? JsonValues.Int(meta, "footprint", 1) : 1; _ctx.worldRenderer.SetGhost(typeId, footprint); Vector2Int preview = FindBuildPreviewCell(footprint); if (preview.x >= 0) _ctx.worldRenderer.SetHover(preview); string title = meta != null ? JsonValues.Str(meta, "title", typeId) : typeId; _ctx.Notify("Постройка: " + title + ". ЛКМ — поставить, R (или F) — повернуть, ПКМ — отмена."); CloseWindows(); }
        private void OnTechClicked(string techId) { _ctx.SendCommand(CommandJson.Create("start_research", _ctx.playerId, null, null, null, 0, "{\"tech_id\":\"" + CommandJson.Escape(techId) + "\"}")); _uiDirty(); _ctx.Notify("Исследование добавлено в очередь: " + techId); }
        private void OnHourClicked(int hour) { List<uint> sel = _ctx.SelectedUnits(); if (sel.Count != 1) return; Dictionary<string, object> u = FindUiUnit(sel[0]); if (u == null) return; Dictionary<string, object> schedule = JsonValues.Child(u, "schedule"); List<object> day = schedule != null ? JsonValues.ChildArr(schedule, "weekday") : null; string current = day != null && hour < day.Count ? Convert.ToString(day[hour]) : "free"; int next = (Mathf.Max(0, Array.IndexOf(BlockKeys, current)) + 1) % BlockKeys.Length; string paramsJson = "{\"unit_id\":" + sel[0] + ",\"day_kind\":\"weekday\",\"hour\":" + hour + ",\"block\":\"" + BlockKeys[next] + "\"}"; _ctx.SendCommand(CommandJson.Create("set_schedule", _ctx.playerId, null, null, null, 0, paramsJson)); _uiDirty(); }
        private void OnPriorityClicked(int index, int delta) { List<uint> sel = _ctx.SelectedUnits(); if (sel.Count != 1) return; Dictionary<string, object> u = FindUiUnit(sel[0]); if (u == null) return; Dictionary<string, object> prio = JsonValues.Child(u, "priorities"); int current = prio != null ? JsonValues.Int(prio, WorkOrder[index], 0) : 0; int next = Mathf.Clamp(current + delta, 0, 4); _ctx.SendCommand(CommandJson.Create("set_priority", _ctx.playerId, null, null, null, 0, "{\"unit_id\":" + sel[0] + ",\"work_type\":\"" + WorkOrder[index] + "\",\"priority\":" + next + "}")); _uiDirty(); }
        private void OnFormSquad() { List<uint> units = _ctx.SelectedUnits(); if (units.Count < 2 || units.Count > 20) { _ctx.Notify("Для отряда выделите от 2 до 20 колонистов"); return; } bool ok = _ctx.SendCommand(CommandJson.Create("form_squad", _ctx.playerId, units)); if (ok) { _ctx.Notify("Отряд сформирован"); _squadSignature = ""; } }
        private void SelectSquad(uint id) { Dictionary<string, object> sq = _ctx.FindUiSquad(id); if (sq == null) return; var ids = new List<uint>(); var arr = JsonValues.ChildArr(sq, "member_ids"); if (arr != null) foreach (object o in arr) ids.Add((uint)Convert.ToInt32(o)); _ctx.worldRenderer.SetSelectedUnits(ids, false); _ctx.Notify("Выделен отряд #" + id); }
        private void SelectSquadAndMap(uint id) { SelectSquad(id); _ctx.SetMapView(true); }
        private void SimpleSquadCommand(string type, uint id) { _ctx.SendCommand(CommandJson.Create(type, _ctx.playerId, null, null, null, 0, "{\"squad_id\":" + id + "}")); _uiDirty(); _squadSignature = ""; }
        private void DisbandSquad(uint id) { bool ok = _ctx.SendCommand(CommandJson.Create("disband_squad", _ctx.playerId, null, null, null, id, "{\"squad_id\":" + id + "}")); _squadSignature = ""; _squadHudSignature = ""; _uiDirty(); _ctx.Notify(ok ? "Отряд распущен" : "Не удалось распустить отряд"); }
        private void OnVolumeChanged(int channel, float value) { if (_ctx != null && _ctx.audioManager != null) { _ctx.audioManager.SetVolume((AudioChannel)channel, value); if (_volumeLabels[channel] != null) _volumeLabels[channel].text = Mathf.RoundToInt(value * 100f) + "%"; } }
        private void OnDestroy()
        {
            if (_colonistPortraitCamera != null) _colonistPortraitCamera.targetTexture = null;
            if (_colonistPortraitRT != null) { _colonistPortraitRT.Release(); Destroy(_colonistPortraitRT); }
            if (_portraitStageRoot != null) Destroy(_portraitStageRoot);
            if (_portraitFrameSprite != null) Destroy(_portraitFrameSprite);
            if (_portraitFrameTexture != null) Destroy(_portraitFrameTexture);
        }
    }
}
