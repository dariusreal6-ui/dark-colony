#if UNITY_EDITOR || DARK_COLONY_DEV
using System.Collections.Generic;
using DarkColony.Bridge;
using DarkColony.UI;
using UnityEngine;
using UnityEngine.UI;

namespace DarkColony.Debugging
{
    /// <summary>Isolated developer cheat panel (F1). Not shipped when compiled without UNITY_EDITOR/DARK_COLONY_DEV.</summary>
    public sealed class DevDebugPanel : MonoBehaviour
    {
        private GameBootstrap _ctx; private Canvas _canvas, _hudCanvas; private GameObject _panel; private Text _status; private bool _hudHidden;
        private bool _spawnOnClick, _instantBuild, _unitGrid, _largeGrid;

        // Bronze/graphite palette shared with GameHudController (reference UiTheme: #14110d/#100d0a, #c8a35a/#e3c37a, #e8dcc4).
        private static Color Rgb(int hex, float a = 1f) { return new Color(((hex >> 16) & 0xFF) / 255f, ((hex >> 8) & 0xFF) / 255f, (hex & 0xFF) / 255f, a); }
        private static readonly Color PanelBg = Rgb(0x14110d, 0.985f), ButtonBg = Rgb(0x1b1510, 0.97f), HeaderBg = Rgb(0x0c0a08, 0.92f);
        private static readonly Color Ink = Rgb(0xe8dcc4), Muted = Rgb(0xb6a98d), Gold = Rgb(0xe3c37a), GoldSoft = Rgb(0xc8a35a), Border = Rgb(0xc8a35a, 0.42f), BorderSoft = Rgb(0xc8a35a, 0.22f), Bronze = Rgb(0x8a6a3a);

        private void Start()
        {
            _ctx = FindAnyObjectByType<GameBootstrap>(); var hud = FindAnyObjectByType<GameHudController>(); _hudCanvas = hud != null ? hud.GetComponent<Canvas>() : null;
            var go = new GameObject("DevDebugCanvas", typeof(Canvas), typeof(CanvasScaler), typeof(GraphicRaycaster)); go.transform.SetParent(transform, false); _canvas = go.GetComponent<Canvas>(); _canvas.renderMode = RenderMode.ScreenSpaceOverlay; _canvas.sortingOrder = 1000;
            var scaler = go.GetComponent<CanvasScaler>(); scaler.uiScaleMode = CanvasScaler.ScaleMode.ScaleWithScreenSize; scaler.referenceResolution = new Vector2(1920f, 1080f); scaler.matchWidthOrHeight = 0.5f;
            var font = Resources.GetBuiltinResource<Font>("LegacyRuntime.ttf"); if (font == null) font = Resources.GetBuiltinResource<Font>("Arial.ttf");
            _ctx = FindAnyObjectByType<GameBootstrap>(); if (_ctx != null) { _ctx.DevSpawnOnClick = false; _ctx.DevInstantBuild = false; if (_ctx.worldRenderer != null) { _ctx.worldRenderer.DevUnitGrid = false; _ctx.worldRenderer.DevLargeGrid = false; } }
            _panel = MakePanel("DevPanel", 20f, 80f, 370f, 620f, PanelBg); AddChrome(_panel, 370f, 620f);
            Accent(_panel.transform, "HeaderBg", 0f, 3f, 370f, 42f, HeaderBg); Accent(_panel.transform, "HeaderSeam", 0f, 45f, 370f, 1f, Border); Accent(_panel.transform, "HeaderAccent", 12f, 13f, 3f, 22f, Gold);
            Text title = MakeText(_panel.transform, "DEV TOOLS  [F1]", 24f, 8f, 326f, 30f, 19, Gold, font); title.alignment = TextAnchor.MiddleLeft; title.fontStyle = FontStyle.Bold; Shadowed(title);
            float y = 52f;
            MakeButton(_panel.transform, "Туман войны Вкл/Выкл", ref y, font, () => { Send("dev_reveal_all", null); Status("Туман войны переключён"); });
            MakeButton(_panel.transform, "Скрыть HUD (чистый экран)", ref y, font, () => { _hudHidden = !_hudHidden; if (_hudCanvas != null) _hudCanvas.enabled = !_hudHidden; Status(_hudHidden ? "HUD скрыт" : "HUD показан"); });
            MakeButton(_panel.transform, "Открыть всю карту", ref y, font, () => { Send("dev_reveal_all", null); if (_ctx != null) _ctx.ToggleMapView(); Status("Вся карта открыта"); });
            MakeButton(_panel.transform, "+500 ресурсов", ref y, font, () => { Send("dev_add_resources", null); Status("Добавлено +500 каждого ресурса"); });
            MakeButton(_panel.transform, "Спавн колониста под курсором", ref y, font, SpawnUnit);
            MakeButton(_panel.transform, "Мгновенная постройка под курсором", ref y, font, SpawnBuilding);
            Text spawnClickLabel = null; spawnClickLabel = MakeButton(_panel.transform, "Спавн колонистов по клику: ВЫКЛ", ref y, font, () => { _spawnOnClick = !_spawnOnClick; if (_ctx != null) _ctx.DevSpawnOnClick = _spawnOnClick; spawnClickLabel.text = "Спавн колонистов по клику: " + (_spawnOnClick ? "ВКЛ" : "ВЫКЛ"); Status(_spawnOnClick ? "ЛКМ по карте спавнит колониста" : "Спавн по клику выключен"); });
            Text instantLabel = null; instantLabel = MakeButton(_panel.transform, "Мгновенная стройка: ВЫКЛ", ref y, font, () => { _instantBuild = !_instantBuild; if (_ctx != null) _ctx.DevInstantBuild = _instantBuild; instantLabel.text = "Мгновенная стройка: " + (_instantBuild ? "ВКЛ" : "ВЫКЛ"); Status(_instantBuild ? "Постройка из окна строительства завершается сразу" : "Мгновенная стройка выключена"); });
            Text unitGridLabel = null; unitGridLabel = MakeButton(_panel.transform, "Сетка для юнитов: ВЫКЛ", ref y, font, () => { _unitGrid = !_unitGrid; if (_ctx != null && _ctx.worldRenderer != null) _ctx.worldRenderer.DevUnitGrid = _unitGrid; unitGridLabel.text = "Сетка для юнитов: " + (_unitGrid ? "ВКЛ" : "ВЫКЛ"); Status(_unitGrid ? "Малая сетка вокруг юнитов включена" : "Малая сетка выключена"); });
            Text largeGridLabel = null; largeGridLabel = MakeButton(_panel.transform, "Большая сетка: ВЫКЛ", ref y, font, () => { _largeGrid = !_largeGrid; if (_ctx != null && _ctx.worldRenderer != null) _ctx.worldRenderer.DevLargeGrid = _largeGrid; largeGridLabel.text = "Большая сетка: " + (_largeGrid ? "ВКЛ" : "ВЫКЛ"); Status(_largeGrid ? "Большая сетка по всей карте включена" : "Большая сетка выключена"); });
            Accent(_panel.transform, "StatusRule", 16f, y + 1f, 338f, 1f, BorderSoft);
            _status = MakeText(_panel.transform, "", 16f, y + 8f, 338f, 56f, 13, Muted, font);
            _panel.SetActive(false);
        }
        private void Update() { if (Input.GetKeyDown(KeyCode.F1)) _panel.SetActive(!_panel.activeSelf); }
        private void Status(string s) { if (_status != null) _status.text = s; }
        private void Send(string kind, string paramsJson) { if (_ctx == null) return; bool ok = _ctx.SendCommand(CommandJson.Create(kind, _ctx.playerId, null, null, null, 0, paramsJson)); if (!ok) Status("Команда не принята ядром"); }
        private void SpawnUnit()
        {
            if (_ctx == null || _ctx.worldRenderer == null) return; Vector2Int h = _ctx.worldRenderer.HoverCell; if (h.x < 0) { Status("Наведите курсор на клетку мира"); return; }
            Vector2Int l = _ctx.WorldToProvinceLocal(_ctx.CurrentSector, h);
            _ctx.SendCommand(CommandJson.Create("dev_spawn_unit", _ctx.playerId, null, l.x, l.y, 0, "{\"sector\":" + _ctx.CurrentSector + "}")); Status("Колонист заспавнен у " + l.x + ";" + l.y);
        }
        private void SpawnBuilding()
        {
            if (_ctx == null || _ctx.worldRenderer == null) return; Vector2Int h = _ctx.worldRenderer.HoverCell; if (h.x < 0) { Status("Наведите курсор на клетку мира"); return; }
            string type = _ctx.worldRenderer.HasGhost ? _ctx.worldRenderer.GhostType : "house"; Vector2Int l = _ctx.WorldToProvinceLocal(_ctx.CurrentSector, h);
            _ctx.SendCommand(CommandJson.Create("dev_spawn_building", _ctx.playerId, null, l.x, l.y, 0, "{\"sector\":" + _ctx.CurrentSector + ",\"building\":\"" + type + "\"}")); Status("Постройка " + type + " создана мгновенно");
        }
        private static void Shadowed(Text t)
        {
            if (t == null) return; Shadow sh = t.gameObject.AddComponent<Shadow>(); sh.effectColor = new Color(0f, 0f, 0f, 0.55f); sh.effectDistance = new Vector2(1f, -1f); sh.useGraphicAlpha = true;
        }
        private static Image Accent(Transform parent, string name, float x, float y, float w, float h, Color color)
        {
            var go = new GameObject(name, typeof(RectTransform), typeof(Image)); go.transform.SetParent(parent, false); var rt = go.GetComponent<RectTransform>(); rt.anchorMin = rt.anchorMax = new Vector2(0f, 1f); rt.pivot = new Vector2(0f, 1f); rt.anchoredPosition = new Vector2(x, -y); rt.sizeDelta = new Vector2(w, h); Image img = go.GetComponent<Image>(); img.color = color; img.raycastTarget = false; return img;
        }
        private static void Edges(GameObject host, float w, float h, Color color, float thickness = 1f, float inset = 0f)
        {
            Accent(host.transform, "EdgeTop", inset, inset, w - inset * 2f, thickness, color); Accent(host.transform, "EdgeBottom", inset, h - inset - thickness, w - inset * 2f, thickness, color); Accent(host.transform, "EdgeLeft", inset, inset, thickness, h - inset * 2f, color); Accent(host.transform, "EdgeRight", w - inset - thickness, inset, thickness, h - inset * 2f, color);
        }
        private static void AddChrome(GameObject host, float w, float h)
        {
            Edges(host, w, h, Border, 1f, 0f); Edges(host, w, h, BorderSoft, 1f, 4f); Accent(host.transform, "TopGold", 0f, 0f, w, 3f, GoldSoft); Accent(host.transform, "TopGoldHot", 0f, 0f, w, 1f, Gold); Accent(host.transform, "BottomSeam", 0f, h - 3f, w, 2f, Bronze);
        }
        private GameObject MakePanel(string name, float x, float y, float w, float h, Color color)
        {
            var go = new GameObject(name, typeof(RectTransform), typeof(Image)); go.transform.SetParent(_canvas.transform, false); var rt = go.GetComponent<RectTransform>(); rt.anchorMin = rt.anchorMax = new Vector2(0f, 1f); rt.pivot = new Vector2(0f, 1f); rt.anchoredPosition = new Vector2(x, -y); rt.sizeDelta = new Vector2(w, h); go.GetComponent<Image>().color = color; return go;
        }
        private Text MakeText(Transform p, string s, float x, float y, float w, float h, int size, Color c, Font font)
        {
            var go = new GameObject("Text", typeof(RectTransform), typeof(Text)); go.transform.SetParent(p, false); var rt = go.GetComponent<RectTransform>(); rt.anchorMin = rt.anchorMax = new Vector2(0f, 1f); rt.pivot = new Vector2(0f, 1f); rt.anchoredPosition = new Vector2(x, -y); rt.sizeDelta = new Vector2(w, h); var t = go.GetComponent<Text>(); t.font = font; t.fontSize = size; t.color = c; t.text = s; t.alignment = TextAnchor.UpperLeft; t.raycastTarget = false; t.supportRichText = true; return t;
        }
        private Text MakeButton(Transform p, string label, ref float y, Font font, UnityEngine.Events.UnityAction action)
        {
            const float bw = 338f, bh = 38f;
            // parent buttons to the panel so F1 hides/shows the whole dev overlay together
            var go = MakePanel("Button", 16f, y, bw, bh, ButtonBg); go.transform.SetParent(p, false);
            Edges(go, bw, bh, Border, 1f, 0f); Accent(go.transform, "BtnGloss", 2f, 1f, bw - 4f, 1f, Rgb(0xf6ecd6, 0.10f)); Accent(go.transform, "BtnShade", 2f, bh - 3f, bw - 4f, 2f, Rgb(0x000000, 0.26f));
            var b = go.AddComponent<Button>(); b.targetGraphic = go.GetComponent<Image>(); b.navigation = new Navigation { mode = Navigation.Mode.None };
            ColorBlock cb = b.colors; cb.normalColor = Color.white; cb.highlightedColor = new Color(1.16f, 1.08f, 0.94f, 1f); cb.pressedColor = new Color(0.78f, 0.68f, 0.56f, 1f); cb.selectedColor = new Color(1.10f, 1.05f, 0.94f, 1f); cb.disabledColor = new Color(0.48f, 0.46f, 0.42f, 0.6f); cb.colorMultiplier = 1f; cb.fadeDuration = 0.08f; b.colors = cb;
            b.onClick.AddListener(action);
            var t = MakeText(go.transform, label, 8f, 0f, 322f, bh, 14, Ink, font); t.alignment = TextAnchor.MiddleCenter;
            y += 44f;
            return t;
        }
    }
}
#endif
