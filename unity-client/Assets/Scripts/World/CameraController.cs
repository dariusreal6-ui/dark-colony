#pragma warning disable UAL0010, UAL0013
using System;
using System.Collections.Generic;
using DarkColony.Bridge;
using DarkColony.GlobalMap;
using UnityEngine;
using UnityEngine.EventSystems;

namespace DarkColony.World
{
    /// <summary>Isometric RTS camera + mouse selection, box selection, smart right-click orders and map picking.</summary>
    [RequireComponent(typeof(Camera))]
    public sealed class CameraController : MonoBehaviour
    {
        private GameBootstrap _ctx;
        private Camera _cam;
        private Vector3 _pivot, _targetPivot; private float _yaw = -45f, _pitch = 52f, _distance = 24f, _targetDistance = 24f; private bool _mapMode;
        private Vector3 _lastMouse;
        private bool _lmbDown, _lmbDragging; private Vector3 _lmbStart;
        private float _lastSectorClickTime = -10f; private int _lastSectorClickId = -1;
        private static Texture2D _white;

        public void Bind(GameBootstrap context) { _ctx = context; _cam = GetComponent<Camera>(); if (_cam == null) _cam = Camera.main; ResetForView(context.MapView); }

        public void ResetForView(bool mapView)
        {
            _mapMode = mapView; _lmbDown = false; _lmbDragging = false;
            if (_ctx == null) return;
            bool big = _ctx.Local.Width >= 100;
            if (mapView && !big) { _targetPivot = _ctx.globalMap != null ? _ctx.globalMap.MapCenter : Vector3.zero; _targetDistance = 145f; _yaw = -36f; _pitch = 56f; }
            else { _targetPivot = HexMetrics.MapCenter(_ctx.Local.Width, _ctx.Local.Height) * HexMetrics.OuterRadius; _targetPivot.y = big ? 2.2f : 0.8f; _targetDistance = big ? 420f : 190f; _yaw = -42f; _pitch = 56f; }
            _pivot = _targetPivot; _distance = _targetDistance; ApplyCamera(1f);
            Debug.Log($"[DarkColony] Camera reset map={mapView} pivot={_pivot} position={transform.position} euler={transform.eulerAngles} fieldOfView={(_cam != null ? _cam.fieldOfView : 0f)} localGrid={_ctx.Local.Width}x{_ctx.Local.Height}");
        }

        private Vector3 ColonyFocus()
        {
            if (_ctx != null && _ctx.UiState != null && _ctx.Local != null)
            {
                var colonies = JsonValues.ChildArr(_ctx.UiState, "colonies");
                if (colonies != null) foreach (object o in colonies)
                {
                    var c = o as Dictionary<string, object>; if (c == null || JsonValues.Int(c, "owner") != _ctx.playerId || JsonValues.Int(c, "sector_id") != _ctx.CurrentSector) continue;
                    var cell = JsonValues.ChildArr(c, "cell"); if (cell != null && cell.Count >= 2)
                    {
                        int x = Convert.ToInt32(cell[0]), y = Convert.ToInt32(cell[1]); LocalCellData cd = _ctx.Local.CellAt(x, y);
                        Vector3 p = HexMetrics.CellCenter(x, y, HexMetrics.IsLand(cd.TerrainCode) ? cd.Height : 0f); p.y += 0.45f; return p * HexMetrics.OuterRadius;
                    }
                }
            }
            Vector3 fallback = HexMetrics.MapCenter(_ctx.Local.Width, _ctx.Local.Height); fallback.y += 0.45f; return fallback * HexMetrics.OuterRadius;
        }

        private void Update()
        {
            if (_ctx == null || !_ctx.Ready) return; if (_cam == null) _cam = GetComponent<Camera>();
            float dt = Time.unscaledDeltaTime; Quaternion yawRot = Quaternion.Euler(0f, _yaw, 0f); Vector3 right = yawRot * Vector3.right, fwd = yawRot * Vector3.forward;
            float horizontal = (Input.GetKey(KeyCode.D) || Input.GetKey(KeyCode.RightArrow) ? 1f : 0f) - (Input.GetKey(KeyCode.A) || Input.GetKey(KeyCode.LeftArrow) ? 1f : 0f);
            float vertical = (Input.GetKey(KeyCode.W) || Input.GetKey(KeyCode.UpArrow) ? 1f : 0f) - (Input.GetKey(KeyCode.S) || Input.GetKey(KeyCode.DownArrow) ? 1f : 0f);
            _targetPivot += (right * horizontal + fwd * vertical) * (_targetDistance * 0.55f * dt);
            if (Input.GetKey(KeyCode.Q)) _yaw -= 85f * dt; if (Input.GetKey(KeyCode.E)) _yaw += 85f * dt;
            if (Input.GetMouseButtonDown(2)) _lastMouse = Input.mousePosition;
            if (Input.GetMouseButton(2)) { Vector3 delta = Input.mousePosition - _lastMouse; _lastMouse = Input.mousePosition; float k = _targetDistance * 0.0009f; _targetPivot += (-right * delta.x - fwd * delta.y) * k; }
            float scroll = Input.mouseScrollDelta.y; if (Mathf.Abs(scroll) < 0.001f) scroll = Input.GetAxis("Mouse ScrollWheel");
            float maxZoom = _ctx.Local.Width >= 100 ? 1300f : 360f;
            if (Mathf.Abs(scroll) > 0.0001f) _targetDistance = Mathf.Clamp(_targetDistance * Mathf.Exp(-scroll * 1.5f), 20f, maxZoom);
            ApplyCamera(1f - Mathf.Exp(-12f * dt));
            if (!_mapMode && _ctx.Global != null && _ctx.Global.SectorCount > 1 && _targetDistance >= maxZoom * 0.95f && _ctx.MapView == false) { _ctx.SetMapView(true); return; }

            bool overUi = PointerOverInteractiveUi();
            if (_mapMode) { UpdateMapMouse(); return; }
            if (overUi) { _lmbDown = false; _lmbDragging = false; return; }
            UpdateLocalHover(); UpdateLocalMouse();
            if ((Input.GetKeyDown(KeyCode.R) || Input.GetKeyDown(KeyCode.F)) && _ctx.worldRenderer != null && _ctx.worldRenderer.HasGhost) _ctx.worldRenderer.RotateGhost();
            if (Input.GetKeyDown(KeyCode.Escape)) { if (_ctx.worldRenderer != null) { if (_ctx.worldRenderer.HasGhost) _ctx.worldRenderer.CancelGhost(); else _ctx.worldRenderer.ClearSelection(); } }
        }

        private void ApplyCamera(float t)
        {
            _pivot = Vector3.Lerp(_pivot, _targetPivot, t); _distance = Mathf.Lerp(_distance, _targetDistance, t);
            Quaternion rot = Quaternion.Euler(_pitch, _yaw, 0f); transform.rotation = rot; transform.position = _pivot - rot * Vector3.forward * _distance;
        }

        private bool RaycastCell(out Vector2Int cell)
        {
            cell = new Vector2Int(-999, -999); if (_cam == null) return false; Ray ray = _cam.ScreenPointToRay(Input.mousePosition);
            if (!Physics.Raycast(ray, out RaycastHit hit, 3000f, ~0, QueryTriggerInteraction.Ignore)) return false;
            if (!hit.collider.gameObject.name.StartsWith("SmoothLand")) return false;
            cell = HexMetrics.WorldToOffset(hit.point, HexMetrics.OuterRadius); return _ctx.Local != null && cell.x >= 0 && cell.y >= 0 && cell.x < _ctx.Local.Width && cell.y < _ctx.Local.Height;
        }
        private void UpdateLocalHover()
        {
            if (_ctx.worldRenderer == null) return;
            if (RaycastCell(out Vector2Int cell)) _ctx.worldRenderer.SetHover(cell); else _ctx.worldRenderer.SetHover(new Vector2Int(-999, -999));
        }

        private void UpdateLocalMouse()
        {
            if (Input.GetMouseButtonDown(0)) { _lmbDown = true; _lmbDragging = false; _lmbStart = Input.mousePosition; }
            if (_lmbDown && Input.GetMouseButton(0) && (Input.mousePosition - _lmbStart).sqrMagnitude > 100f) _lmbDragging = true;
            if (_lmbDown && Input.GetMouseButtonUp(0))
            {
                _lmbDown = false;
                if (_lmbDragging) SelectBox(); else ClickLocal();
                _lmbDragging = false;
            }
            if (Input.GetMouseButtonDown(1)) SmartOrderLocal();
        }
        private void ClickLocal()
        {
            if (_ctx.worldRenderer == null || _ctx.Local == null) return;
            if (_ctx.DevSpawnOnClick && !_ctx.worldRenderer.HasGhost && RaycastCell(out Vector2Int devCell))
            {
                Vector2Int dl = _ctx.WorldToProvinceLocal(_ctx.CurrentSector, devCell);
                bool spawned = _ctx.SendCommand(CommandJson.Create("dev_spawn_unit", _ctx.playerId, null, dl.x, dl.y, 0, "{\"sector\":" + _ctx.CurrentSector + "}"));
                _ctx.Notify(spawned ? "Колонист заспавнен по клику (" + dl.x + ";" + dl.y + ")" : "Не удалось заспавнить колониста");
                return;
            }
            bool shiftClick = Input.GetKey(KeyCode.LeftShift) || Input.GetKey(KeyCode.RightShift);
            // Units are picked first in screen space: a click on the figure must not depend on the
            // terrain raycast succeeding (zoom-out/far chunks used to exceed the old 600-unit ray).
            if (!_ctx.worldRenderer.HasGhost && TryPickUnit(Input.mousePosition, _ctx.Local, out uint pickedByScreen)) { _ctx.worldRenderer.SetSelectedUnits(new List<uint> { pickedByScreen }, shiftClick); return; }
            if (!RaycastCell(out Vector2Int cell)) { _ctx.worldRenderer.ClearSelection(); return; }
            if (_ctx.worldRenderer.HasGhost) { _ctx.TryBuildAt(cell, _ctx.worldRenderer.GhostType, _ctx.worldRenderer.GhostRotation); return; }
            if (_ctx.hud != null && _ctx.hud.TryMoveBuildingClick(cell)) return;
            if (TryAssignSelectedBuilders(cell)) return;
            bool shift = Input.GetKey(KeyCode.LeftShift) || Input.GetKey(KeyCode.RightShift); LocalSnapshot s = _ctx.Local; LocalCellData cd = s.CellAt(cell.x, cell.y);
            // Screen-space picking: units walk on 3x3 micro cells, so the old macro-cell-only test missed
            // colonists standing at a micro offset or between cells. Pick the nearest figure under the cursor.
            if (TryPickUnit(Input.mousePosition, s, out uint picked)) { _ctx.worldRenderer.SetSelectedUnits(new List<uint> { picked }, shift); return; }
            uint ownUnit = 0; for (int i = 0; i < s.Units.Count; i++) { UnitData u = s.Units[i]; if (u.Owner == _ctx.playerId && u.CellX == cell.x && u.CellY == cell.y) { ownUnit = u.Id; break; } }
            if (ownUnit != 0) { _ctx.worldRenderer.SetSelectedUnits(new List<uint> { ownUnit }, shift); return; }
            if (cd.BuildingId != 0) { _ctx.worldRenderer.SetSelectedBuilding((int)cd.BuildingId); return; }
            if (cd.DepositId != 0) { _ctx.worldRenderer.SetSelectedDeposit((int)cd.DepositId); return; }
            if (!shift) _ctx.worldRenderer.ClearSelection();
        }
        private void SelectBox()
        {
            if (_ctx.worldRenderer == null || _cam == null) return; Vector3 p0 = _lmbStart, p1 = Input.mousePosition; float xMin = Mathf.Min(p0.x, p1.x), xMax = Mathf.Max(p0.x, p1.x), yMin = Mathf.Min(p0.y, p1.y), yMax = Mathf.Max(p0.y, p1.y);
            var ids = new List<uint>(); LocalSnapshot s = _ctx.Local;
            for (int i = 0; i < s.Units.Count; i++) { UnitData u = s.Units[i]; if (u.Owner != _ctx.playerId) continue; Vector3 sp = _cam.WorldToScreenPoint(UnitWorld(u, s)); if (sp.z > 0f && sp.x >= xMin && sp.x <= xMax && sp.y >= yMin && sp.y <= yMax) ids.Add(u.Id); }
            _ctx.worldRenderer.SetSelectedUnits(ids, Input.GetKey(KeyCode.LeftShift) || Input.GetKey(KeyCode.RightShift));
        }
        private Vector3 UnitWorld(UnitData u, LocalSnapshot s)
        {
            Vector3 p; if (s.Width >= 100) { Vector3 bw = HexMetrics.OffsetToWorld(u.CellX, u.CellY); float wx = bw.x + (u.RenderX - u.CellX) * HexMetrics.Sqrt3, wz = bw.z + (u.RenderY - u.CellY) * 1.5f; float h = _ctx != null && _ctx.worldRenderer != null ? _ctx.worldRenderer.GetTerrainHeight(wx, wz) : HexMetrics.BaseHeight; p = new Vector3(wx, h + 0.55f, wz); }
            else p = HexMetrics.CellCenter(u.CellX, u.CellY, s.CellAt(u.CellX, u.CellY).Height) + Vector3.up * 0.55f;
            return p * HexMetrics.OuterRadius;
        }
        private bool TryPickUnit(Vector2 screen, LocalSnapshot s, out uint pickedId)
        {
            pickedId = 0; if (_cam == null) return false; float best = 46f * Mathf.Max(1f, Screen.height / 1080f);
            for (int i = 0; i < s.Units.Count; i++) { UnitData u = s.Units[i]; if (u.Owner != _ctx.playerId) continue; Vector3 sp = _cam.WorldToScreenPoint(UnitWorld(u, s)); if (sp.z <= 0f) continue; float d = Vector2.Distance(screen, new Vector2(sp.x, sp.y)); if (d <= best) { best = d; pickedId = u.Id; } }
            return pickedId != 0;
        }
        private bool PointerOverInteractiveUi()
        {
            // A transparent panel or decorative Image must never swallow world clicks. Only real
            // controls (Button/Slider/InputField/Toggle/ScrollRect) count as UI blockers.
            if (EventSystem.current == null) return false;
            var ped = new PointerEventData(EventSystem.current) { position = Input.mousePosition };
            var results = new List<RaycastResult>(); EventSystem.current.RaycastAll(ped, results);
            for (int i = 0; i < results.Count; i++) { GameObject g = results[i].gameObject; if (g == null) continue; if (g.GetComponentInParent<UnityEngine.UI.Selectable>() != null) return true; if (g.GetComponentInParent<UnityEngine.UI.ScrollRect>() != null) return true; }
            return false;
        }
        private void SmartOrderLocal()
        {
            if (_ctx.worldRenderer != null && _ctx.worldRenderer.HasGhost) { _ctx.worldRenderer.CancelGhost(); return; }
            if (RaycastCell(out Vector2Int cell) && !TryAssignSelectedBuilders(cell)) _ctx.OrderSelectedAtCell(cell);
        }
        private bool TryAssignSelectedBuilders(Vector2Int cell)
        {
            if (_ctx == null || _ctx.Local == null || _ctx.worldRenderer == null) return false; List<uint> units = _ctx.SelectedUnits(); if (units.Count == 0) return false;
            LocalCellData cd = _ctx.Local.CellAt(cell.x, cell.y); if (cd.BuildingId == 0) return false;
            foreach (BuildingData b in _ctx.Local.Buildings)
            {
                if (b.Id != cd.BuildingId || b.Owner != _ctx.playerId || b.Complete) continue;
                Vector2Int local = _ctx.WorldToProvinceLocal(_ctx.CurrentSector, cell);
                bool ok = _ctx.SendCommand(CommandJson.Create("assign_build", _ctx.playerId, units, local.x, local.y, b.Id, "{\"building_id\":" + b.Id + "}"));
                _ctx.Notify(ok ? "Колонисты назначены на строительство" : "Не удалось назначить строителей"); return true;
            }
            return false;
        }

        private void UpdateMapMouse()
        {
            bool overUi = EventSystem.current != null && EventSystem.current.IsPointerOverGameObject();
            if (overUi) { _lmbDown = false; _lmbDragging = false; return; }
            if (Input.GetMouseButtonDown(0)) { _lmbDown = true; _lmbDragging = false; _lmbStart = Input.mousePosition; }
            if (_lmbDown && Input.GetMouseButton(0) && (Input.mousePosition - _lmbStart).sqrMagnitude > 100f) _lmbDragging = true;
            if (_lmbDown && Input.GetMouseButtonUp(0))
            {
                _lmbDown = false; if (!_lmbDragging && TryPickSector(out int sid))
                {
                    bool doubleClick = sid == _lastSectorClickId && Time.unscaledTime - _lastSectorClickTime < 0.35f; _lastSectorClickTime = Time.unscaledTime; _lastSectorClickId = sid;
                    _ctx.SelectMapSector(sid);
                    if (doubleClick) { GlobalSectorData sec = _ctx.Global.Sector((uint)sid); if (sec != null && sec.ColonyId != 0) _ctx.EnterSector(sid); else _ctx.ExploreSector(sid); }
                }
                _lmbDragging = false;
            }
            if (Input.GetMouseButtonDown(1) && TryPickSector(out int target)) _ctx.TravelSelectedToSector(target);
        }
        private bool TryPickSector(out int sectorId)
        {
            sectorId = -1; if (_cam == null) return false; Ray ray = _cam.ScreenPointToRay(Input.mousePosition);
            if (!Physics.Raycast(ray, out RaycastHit hit, 800f, ~0, QueryTriggerInteraction.Ignore)) return false;
            const string prefix = "GlobalSector_"; if (!hit.collider.gameObject.name.StartsWith(prefix)) return false;
            return int.TryParse(hit.collider.gameObject.name.Substring(prefix.Length), out sectorId);
        }

        private void OnGUI()
        {
            if (!_lmbDown || !_lmbDragging || _mapMode) return;
            if (_white == null) { _white = new Texture2D(1, 1); _white.SetPixel(0, 0, Color.white); _white.Apply(); }
            Vector3 p0 = _lmbStart, p1 = Input.mousePosition; float x = Mathf.Min(p0.x, p1.x), y = Screen.height - Mathf.Max(p0.y, p1.y), w = Mathf.Abs(p1.x - p0.x), h = Mathf.Abs(p1.y - p0.y);
            GUI.color = new Color(1f, 0.78f, 0.25f, 0.95f); GUI.DrawTexture(new Rect(x, y, w, 2f), _white); GUI.DrawTexture(new Rect(x, y + h, w, 2f), _white); GUI.DrawTexture(new Rect(x, y, 2f, h), _white); GUI.DrawTexture(new Rect(x + w, y, 2f, h), _white);
            GUI.color = new Color(1f, 0.78f, 0.25f, 0.12f); GUI.DrawTexture(new Rect(x, y, w, h), _white); GUI.color = Color.white;
        }
    }
}
