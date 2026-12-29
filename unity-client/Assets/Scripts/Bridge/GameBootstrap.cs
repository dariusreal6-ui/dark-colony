using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using DarkColony.GlobalMap;
using DarkColony.UI;
using DarkColony.World;
using UnityEngine;

namespace DarkColony.Bridge
{
    /// <summary>Composition root: native world, 10 Hz fixed accumulator, snapshots and input hotkeys.</summary>
    [DefaultExecutionOrder(-1000)]
    public sealed class GameBootstrap : MonoBehaviour
    {
        [Header("World")]
        public ulong seed = 20261225;
        [Tooltip("Absolute path or path relative to the Unity project root (unity-client/). Repo default: ../data")]
        public string dataDirectory = "../data";
        public uint playerId = 1;
        [Min(20f)] public float fixedTickRate = 10f;
        [Range(1, 8)] public int maxTicksPerFrame = 5;

        [Header("Scene references (wired by BuildMainScene)")]
        public HexWorldRenderer worldRenderer;
        public GlobalMap3DRenderer globalMap;
        public CameraController cameraController;
        public GameHudController hud;
        public AudioManager audioManager;

        public WorldHandle World { get; private set; }
        public SnapshotReader Snapshots { get; private set; }
        public LocalSnapshot Local => Snapshots?.Local;
        public GlobalSnapshot Global => Snapshots?.Global;
        public bool Ready { get; private set; }
        public bool MapView { get; private set; }
        public bool Paused { get; private set; }
        // Developer cheat toggles (driven by DevDebugPanel in editor/dev builds).
        public bool DevSpawnOnClick { get; set; }
        public bool DevInstantBuild { get; set; }
        public int SpeedIndex { get; private set; } = 1; // 1x / 2x / 3x
        public float Speed => SpeedIndex;
        public float FixedDelta => 1f / Mathf.Max(20f, fixedTickRate);
        public float Alpha { get; private set; }
        public int CurrentSector { get; private set; } = -1;
        public int SelectedMapSector { get; private set; } = -1;
        public int CurrentColonyId { get; private set; }
        public Dictionary<string, object> UiState { get; private set; }
        public List<object> QueryActions { get; private set; } = new List<object>();
        public string LastError { get; private set; } = "";
        public string LastCommandError { get; private set; } = "";

        private float _accumulator;
        private float _uiTimer;
        private bool _uiDirty = true;
        private byte[] _localBuffer, _globalBuffer, _uiBuffer, _actionsBuffer;
        private int _worldOriginX, _worldOriginY; private bool _worldOriginReady;
        private bool _fatal;

        private void Awake()
        {
            ResolveReferences();
            Application.targetFrameRate = 120;
        }
        private void ResolveReferences()
        {
            if (worldRenderer == null) worldRenderer = FindAnyObjectByType<HexWorldRenderer>();
            if (globalMap == null) globalMap = FindAnyObjectByType<GlobalMap3DRenderer>();
            if (cameraController == null) cameraController = FindAnyObjectByType<CameraController>();
            if (hud == null) hud = FindAnyObjectByType<GameHudController>();
            if (audioManager == null) audioManager = FindAnyObjectByType<AudioManager>();
        }

        private void Start()
        {
            try
            {
                dataDirectory = ResolveDataDirectory(dataDirectory);
                NativeCore.EnsureApi();
                World = NativeCore.CreateWorld(seed, dataDirectory);
                Snapshots = new SnapshotReader();
                if (!NativeCore.ReadGlobalMapSnapshot(World, ref _globalBuffer, out int firstGlobalLength)) throw new InvalidOperationException("DCGM snapshot failed: " + NativeCore.LastError());
                Snapshots.ReadGlobal(_globalBuffer, firstGlobalLength);
                if (Global.Sectors.Count == 0) throw new InvalidOperationException("Native global snapshot has no sectors");
                CurrentSector = Mathf.Clamp(Global.CapitalSectorId, 0, Global.Sectors.Count - 1);
                SelectedMapSector = CurrentSector;
                ReadSnapshots();
                if (Local.CellCount == 0) throw new InvalidOperationException("Native local snapshot is empty");
                if (worldRenderer != null) worldRenderer.Bind(this);
                if (globalMap != null) globalMap.Bind(this);
                if (cameraController != null) cameraController.Bind(this);
                if (hud != null) hud.Bind(this);
                if (audioManager != null) audioManager.Bind(this);
                RefreshUiState();
                Ready = true;
                SetMapView(false, true);
                _uiDirty = true;
            }
            catch (Exception e)
            {
                _fatal = true; LastError = e.Message; Debug.LogException(e);
                if (hud != null) hud.ShowFatal("Ошибка ядра DarkColony:\n" + e.Message);
                else Debug.LogError("DarkColony initialization failed: " + e.Message);
            }
        }

        /// <summary>Resolve the data folder for both editor runs and clones checked out to any path.
        /// Absolute paths are honoured when valid; relative paths are resolved against the Unity project
        /// root (unity-client/), with a fallback to the repository's ../data next to the project.</summary>
        public static string ResolveDataDirectory(string configured)
        {
            var candidates = new List<string>();
            if (!string.IsNullOrWhiteSpace(configured))
            {
                if (Path.IsPathRooted(configured)) candidates.Add(configured);
                else
                {
                    string projectRoot = Path.GetFullPath(Path.Combine(Application.dataPath, ".."));
                    candidates.Add(Path.GetFullPath(Path.Combine(projectRoot, configured)));
                    candidates.Add(Path.GetFullPath(Path.Combine(Application.dataPath, configured)));
                }
            }
            string repoRoot = Path.GetFullPath(Path.Combine(Application.dataPath, "../.."));
            candidates.Add(Path.Combine(repoRoot, "data"));
            candidates.Add(Path.GetFullPath(Path.Combine(Application.dataPath, "../../data")));
            candidates.Add(Path.Combine(Directory.GetCurrentDirectory(), "data"));
            candidates.Add(Path.GetFullPath(Path.Combine(Directory.GetCurrentDirectory(), "../data")));
            foreach (string candidate in candidates)
            {
                try { if (File.Exists(Path.Combine(candidate, "config.json"))) return Path.GetFullPath(candidate); }
                catch { /* try the next candidate */ }
            }
            return configured;
        }

        private void ReadSnapshots()
        {
            if (World == null) return;
            try
            {
                if (!NativeCore.ReadGlobalMapSnapshot(World, ref _globalBuffer, out int glen)) throw new InvalidOperationException("DCGM snapshot failed: " + NativeCore.LastError());
                Snapshots.ReadGlobal(_globalBuffer, glen);
                if (!NativeCore.ReadRenderSnapshot(World, CurrentSector, ref _localBuffer, out int llen)) throw new InvalidOperationException($"DCRS sector {CurrentSector} failed: " + NativeCore.LastError());
                Snapshots.ReadLocal(_localBuffer, llen);
            }
            catch (Exception e)
            {
                _fatal = true; Ready = false; LastError = e.Message; Debug.LogException(e);
                if (hud != null) hud.ShowFatal("Ошибка чтения снапшота:\n" + e.Message);
            }
        }

        private void Update()
        {
            if (!Ready || _fatal) return;
            if (Input.GetKeyDown(KeyCode.Tab)) ToggleMapView();
            if (Input.GetKeyDown(KeyCode.Space)) TogglePause();
            if (Input.GetKeyDown(KeyCode.Alpha1)) SetSpeed(1);
            if (Input.GetKeyDown(KeyCode.Alpha2)) SetSpeed(2);
            if (Input.GetKeyDown(KeyCode.Alpha3)) SetSpeed(3);

            float dt = Time.deltaTime;
            if (!Paused)
            {
                _accumulator += dt * Speed;
                int ticks = 0; float fixedDelta = FixedDelta;
                while (_accumulator >= fixedDelta && ticks < maxTicksPerFrame)
                {
                    NativeCore.Tick(World, 1); _accumulator -= fixedDelta; ticks++;
                }
                if (ticks >= maxTicksPerFrame) _accumulator = 0f; // do not spiral after a long frame
                Alpha = Mathf.Clamp01(_accumulator / fixedDelta);
            }
            else Alpha = 0f;

            ReadSnapshots(); if (_fatal) return;
            if (worldRenderer != null) worldRenderer.Render(this);
            if (globalMap != null) globalMap.Render(this);

            _uiTimer -= Time.unscaledDeltaTime;
            if (_uiDirty || _uiTimer <= 0f) { RefreshUiState(); _uiDirty = false; _uiTimer = 0.15f; }
        }

        public void RefreshUiState()
        {
            if (World == null || Snapshots == null) return;
            try
            {
                if (NativeCore.ReadUiStateJson(World, playerId, (uint)Mathf.Max(0, CurrentSector), ref _uiBuffer, out int n))
                {
                    UiState = MiniJson.Deserialize(NativeCore.Decode(ref _uiBuffer, n)) as Dictionary<string, object>;
                    CurrentColonyId = 0;
                    List<object> colonies = JsonValues.ChildArr(UiState, "colonies");
                    if (colonies != null) foreach (object o in colonies)
                    {
                        var c = o as Dictionary<string, object>; if (c == null) continue;
                        if (JsonValues.Int(c, "owner") == playerId && JsonValues.Int(c, "sector_id") == CurrentSector) { CurrentColonyId = JsonValues.Int(c, "id"); break; }
                    }
                }
                if (NativeCore.ReadQueryActionsJson(World, playerId, (uint)Mathf.Max(0, CurrentSector), ref _actionsBuffer, out int an))
                    QueryActions = MiniJson.Deserialize(NativeCore.Decode(ref _actionsBuffer, an)) as List<object> ?? new List<object>();
            }
            catch (Exception e) { Debug.LogWarning("DarkColony UI state refresh failed: " + e.Message); }
        }

        public bool SendCommand(string json)
        {
            if (!Ready || World == null) return false;
            LastCommandError = "";
            bool ok = NativeCore.EnqueueCommand(World, json);
            if (!ok) { LastCommandError = NativeCore.LastCommandError; Notify("Команда не отправлена: " + LastCommandError); }
            _uiDirty = true; return ok;
        }

        public List<uint> SelectedUnits()
        {
            return worldRenderer != null ? worldRenderer.GetSelectedUnits() : new List<uint>();
        }

        /// <summary>Right-click smart order: gather on a resource cell, otherwise move.</summary>
        public Vector2Int WorldToProvinceLocal(int sectorId, Vector2Int world)
        {
            if (Global != null && Global.SectorCount == 1 && Global.Width >= 100) return world; // new flat 160x120 world: macro cells are world cells
            GlobalSectorData s = Global.Sector((uint)Mathf.Max(0, sectorId)); if (s == null) return world;
            if (!_worldOriginReady) {
                int minx = int.MaxValue, miny = int.MaxValue; int cw0 = Global.Width, ch0 = Global.Height;
                Vector2Int centerAx = HexMetrics.OffsetToAxial((cw0 - 1) / 2, (ch0 - 1) / 2);
                foreach (GlobalSectorData gs in Global.Sectors) {
                    for (int y = 0; y < ch0; y++) for (int x = 0; x < cw0; x++) {
                        Vector2Int ca = HexMetrics.OffsetToAxial(x, y); int aq = gs.HexQ * 17 + ca.x - centerAx.x, ar = gs.HexR * 17 + ca.y - centerAx.y;
                        Vector2Int o = HexMetrics.AxialToOffset(aq, ar); if (o.x < minx) minx = o.x; if (o.y < miny) miny = o.y;
                    }
                }
                _worldOriginX = minx == int.MaxValue ? 0 : minx; _worldOriginY = miny == int.MaxValue ? 0 : miny; _worldOriginReady = true;
            }
            int gx = world.x + _worldOriginX, gy = world.y + _worldOriginY;
            int axq = gx - (gy - (gy & 1)) / 2, axr = gy;
            int cw = Global.Width, ch = Global.Height; int cq = (cw - 1) / 2 - (((ch - 1) / 2 - (((ch - 1) / 2) & 1)) / 2), cr = (ch - 1) / 2;
            int lq = axq - s.HexQ * 17 + cq, lr = axr - s.HexR * 17 + cr; return new Vector2Int(lq + (lr - (lr & 1)) / 2, lr);
        }
        public bool OrderSelectedAtCell(Vector2Int cell)
        {
            List<uint> units = SelectedUnits(); if (units.Count == 0) { Notify("Сначала выделите колонистов"); return false; }
            LocalCellData cd = Local.CellAt(cell.x, cell.y);
            string type = cd.HasResource && !string.IsNullOrEmpty(Local.ResourceName(cd.ResourceCode)) ? "gather" : "move";
            int sector = CurrentSector; foreach (UnitData u in Local.Units) if (u.Id == units[0]) { sector = (int)u.SectorId; break; }
            Vector2Int local = WorldToProvinceLocal(sector, cell);
            bool ok = SendCommand(CommandJson.Create(type, playerId, units, local.x, local.y));
            if (ok) Notify(type == "gather" ? "Приказ: добыча " + Local.ResourceName(cd.ResourceCode) : "Приказ: движение");
            return ok;
        }

        public bool TryBuildAt(Vector2Int cell, string typeId, int rotationStep)
        {
            List<uint> units = SelectedUnits(); if (CurrentColonyId == 0) { Notify("В этом секторе нет вашей колонии"); return false; }
            Vector2Int local = WorldToProvinceLocal(CurrentSector, cell);
            if (DevInstantBuild)
            {
                bool instant = SendCommand(CommandJson.Create("dev_spawn_building", playerId, null, local.x, local.y, 0, "{\"sector\":" + CurrentSector + ",\"building\":\"" + CommandJson.Escape(typeId) + "\"}"));
                if (instant) Notify("Мгновенно построено: " + typeId);
                return instant;
            }
            bool ok = SendCommand(CommandJson.Create("build", playerId, units, local.x, local.y, 0, CommandJson.BuildParams((uint)CurrentColonyId, typeId, rotationStep)));
            if (ok) Notify("Стройка заказана: " + typeId);
            return ok;
        }

        public bool ExploreSector(int sectorId)
        {
            bool ok = SendCommand(CommandJson.Create("explore", playerId, null, null, null, 0, CommandJson.ExploreParams(sectorId)));
            if (ok) Notify("Отправлена разведка сектора " + (sectorId + 1));
            return ok;
        }

        public bool TravelSelectedToSector(int sectorId)
        {
            List<uint> units = SelectedUnits(); if (units.Count == 0)
            {
                var sqs = JsonValues.ChildArr(UiState, "squads");
                if (sqs != null) foreach (object o in sqs) { var d = o as Dictionary<string, object>; if (d == null || JsonValues.Int(d, "owner") != playerId) continue; var ids = JsonValues.ChildArr(d, "member_ids"); if (ids != null) foreach (object id in ids) units.Add((uint)Convert.ToInt32(id)); if (units.Count > 0) break; }
            }
            if (units.Count == 0) { Notify("Для экспедиции выделите колонистов или сформируйте отряд"); return false; }
            bool ok = SendCommand(CommandJson.Create("travel", playerId, units, null, null, 0, CommandJson.TravelParams(sectorId)));
            if (ok) Notify("Отряд отправлен в сектор " + (sectorId + 1));
            return ok;
        }
        public bool TravelSquadToSector(uint squadId, int sectorId)
        {
            var sq = FindUiSquad(squadId); if (sq == null) { Notify("Отряд не найден"); return false; }
            var members = new List<uint>(); var ids = JsonValues.ChildArr(sq, "member_ids"); if (ids != null) foreach (object o in ids) members.Add((uint)Convert.ToInt32(o));
            bool ok = SendCommand(CommandJson.Create("travel", playerId, members, null, null, 0, CommandJson.TravelParams(sectorId)));
            if (ok) Notify("Отряд №" + squadId + " отправлен в сектор " + (sectorId + 1));
            return ok;
        }
        public Dictionary<string, object> FindUiSquad(uint squadId)
        {
            var arr = JsonValues.ChildArr(UiState, "squads"); if (arr != null) foreach (object o in arr) { var d = o as Dictionary<string, object>; if (d != null && JsonValues.Int(d, "id") == (int)squadId) return d; }
            return null;
        }

        public void SelectMapSector(int sectorId) { if (sectorId < 0 || sectorId >= Global.Sectors.Count) return; SelectedMapSector = sectorId; if (globalMap != null) globalMap.SelectedSectorId = sectorId; }
        public void EnterSector(int sectorId, bool localView = true)
        {
            if (sectorId < 0 || sectorId >= Global.Sectors.Count) return;
            CurrentSector = sectorId; SelectedMapSector = sectorId; _uiDirty = true;
            if (worldRenderer != null) worldRenderer.ClearSelection();
            ReadSnapshots(); RefreshUiState();
            if (cameraController != null) cameraController.ResetForView(false);
        }
        public void SetMapView(bool on, bool force = false)
        {
            // New flat 160x120 world: Tab toggles the tactical province overlay in the same 3D scene.
            if (Global != null && Global.SectorCount == 1 && Global.Width >= 100) { MapView = on; if (worldRenderer != null) { worldRenderer.SetWorldVisible(true); worldRenderer.SetTactical(on); } if (globalMap != null) globalMap.SetVisible(false); if (cameraController != null) cameraController.ResetForView(on); if (hud != null) hud.OnViewChanged(); Notify(on ? "Тактическая карта провинций: Tab — живой мир" : "Живой мир: колонисты, леса, стройки"); return; }
            if (!force && MapView == on) return;
            MapView = on;
            if (worldRenderer != null) worldRenderer.SetWorldVisible(!on);
            if (globalMap != null) { globalMap.SetVisible(on); globalMap.SelectedSectorId = SelectedMapSector; }
            if (cameraController != null) cameraController.ResetForView(on);
            if (hud != null) hud.OnViewChanged();
            Notify(on ? "Тактическая карта провинций: ЛКМ — провинция, ПКМ — поход, Tab — назад" : "Живой мир: ЛКМ — выбор, ПКМ — приказ");
        }
        public void ToggleMapView() { SetMapView(!MapView); }
        public void TogglePause() { Paused = !Paused; Notify(Paused ? "Симуляция на паузе" : "Симуляция продолжена"); }
        public void SetPaused(bool paused) { Paused = paused; }
        public void SetSpeed(int index) { SpeedIndex = Mathf.Clamp(index, 1, 3); Notify("Скорость ×" + SpeedIndex); }
        public void Notify(string message) { if (hud != null) hud.ShowToast(message); }
        private void OnDestroy() { if (World != null) { World.Dispose(); World = null; } }
    }
}
