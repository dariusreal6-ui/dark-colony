#pragma warning disable UAL0010, UAL0013
using System;
using System.Collections.Generic;
using System.IO;
using DarkColony.Bridge;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;

namespace DarkColony.EditorTools
{
    /// <summary>Batch play-mode smoke: enters Play, renders local view, toggles the global map, captures a screenshot and exits.</summary>
    [InitializeOnLoad]
    public static class SmokePlay
    {
        private static readonly List<string> Errors = new List<string>();
        private static readonly List<string> Warnings = new List<string>();
        private static double _lastTime; private static double _elapsed; private static int _phase; private static bool _mapOn, _mapOff;
        private static bool _ordered, _moveChecked, _moved; private static string _beforeSig = ""; private static string _moveInfo = "";
        private static bool _diagReady; private static double _diagLast; private static byte[] _diagResultBuffer; private static ulong _orderTick;
        private const string Flag = "DarkColony.SmokePlay.Active";
        private static readonly string RepoRoot = Path.GetFullPath(Path.Combine(Application.dataPath, "../.."));
        private static string ReportPath => Path.Combine(RepoRoot, "unity-smoke-report.txt");

        static SmokePlay()
        {
            if (!SessionState.GetBool(Flag, false)) return;
            Errors.Clear(); Warnings.Clear(); _lastTime = EditorApplication.timeSinceStartup; _elapsed = 0; _phase = 0; _mapOn = false; _mapOff = false; _ordered = false; _moveChecked = false; _moved = false; _beforeSig = ""; _moveInfo = ""; _diagReady = false; _diagLast = 0;
            Application.logMessageReceived += OnLog; EditorApplication.update += OnUpdate;
        }
        public static void Run()
        {
            SessionState.SetBool(Flag, true); Errors.Clear(); Warnings.Clear(); _lastTime = EditorApplication.timeSinceStartup; _elapsed = 0; _phase = 0; _mapOn = false; _mapOff = false; _ordered = false; _moveChecked = false; _moved = false; _beforeSig = ""; _moveInfo = ""; _diagReady = false; _diagLast = 0;
            // Domain reload may be disabled in Enter Play Mode Options, so subscribe explicitly before entering.
            Application.logMessageReceived -= OnLog; Application.logMessageReceived += OnLog; EditorApplication.update -= OnUpdate; EditorApplication.update += OnUpdate;
            EditorSceneManager.OpenScene("Assets/Scenes/MainScene.unity", OpenSceneMode.Single); EditorApplication.EnterPlaymode();
        }
        private static void OnLog(string condition, string stackTrace, LogType type)
        {
            // Unity 6 batchmode sometimes logs an internal SearchDatabase index error on startup; it is not project code.
            if (stackTrace != null && (stackTrace.Contains("UnityEditor.Search.") || stackTrace.Contains("UnityEditor.Searcher."))) return;
            if (type == LogType.Error || type == LogType.Exception || type == LogType.Assert) Errors.Add(type + ": " + condition + "\n" + stackTrace);
            else if (type == LogType.Warning) Warnings.Add(condition);
        }
        private static void OnUpdate()
        {
            if (!EditorApplication.isPlaying) return; double now = EditorApplication.timeSinceStartup; _elapsed += now - _lastTime; _lastTime = now;
            GameBootstrap boot = UnityEngine.Object.FindAnyObjectByType<GameBootstrap>();
            if (_phase == 0)
            {
                if (!_diagReady && boot != null && boot.Ready)
                {
                    _diagReady = true;
                    _elapsed = 0;
                    Debug.Log($"[DarkColony][SmokeDiag] ready elapsed={_elapsed:0.000} frame={Time.frameCount} tick={boot.Global?.Tick} localTick={boot.Local?.Tick} time={Time.time:0.000} dt={Time.deltaTime:0.0000} fixed={boot.FixedDelta:0.000} maxTicks={boot.maxTicksPerFrame}");
                }
                if (!_ordered && _elapsed > 0.5 && boot != null && boot.Ready && boot.Local != null && boot.worldRenderer != null)
                {
                    var ids = new List<uint>(); UnitData first = default; bool have = false;
                    foreach (UnitData u in boot.Local.Units) if (u.Owner == boot.playerId) { ids.Add(u.Id); if (!have) { first = u; have = true; } }
                    if (ids.Count > 0)
                    {
                        boot.worldRenderer.SetSelectedUnits(ids, false);
                        Vector2Int target = new Vector2Int(first.CellX + 2, first.CellY); LocalCellData tc = boot.Local.CellAt(target.x, target.y);
                        if (!tc.Passable || tc.HasBuilding || tc.EntryBlocked || tc.HasResource) { target = new Vector2Int(first.CellX, first.CellY + 2); }
                        _beforeSig = boot.Local.Units.Count + ":"; foreach (UnitData u in boot.Local.Units) _beforeSig += u.Id + "@" + u.CellX + "," + u.CellY + ">" + u.NextX + "," + u.NextY + ":" + u.MoveProgress.ToString("0.00") + ";";
                        ulong tickBeforeOrder = boot.Global?.Tick ?? 0;
                        Debug.Log($"[DarkColony][SmokeDiag] orderSend elapsed={_elapsed:0.000} frame={Time.frameCount} tick={tickBeforeOrder} localTick={boot.Local.Tick} selected={ids.Count} target={target.x},{target.y} targetPassable={tc.Passable} targetBuilding={tc.HasBuilding} targetEntryBlocked={tc.EntryBlocked} targetResource={tc.HasResource} before={_beforeSig}");
                        bool ok = boot.OrderSelectedAtCell(target); _moveInfo = "order=" + ok + " target=" + target.x + "," + target.y;
                        _orderTick = boot.Local.Tick;
                        Debug.Log($"[DarkColony][SmokeDiag] orderSent accepted={ok} tick={boot.Global?.Tick} localTick={_orderTick} commandError={boot.LastCommandError}");
                        _ordered = true;
                    }
                }
                if (_ordered && !_moveChecked && _elapsed - _diagLast >= 0.4)
                {
                    _diagLast = _elapsed;
                    Debug.Log($"[DarkColony][SmokeDiag] progress elapsed={_elapsed:0.000} frame={Time.frameCount} tick={boot?.Global?.Tick} localTick={boot?.Local?.Tick} alpha={boot?.Alpha:0.000} units={UnitStates(boot)} lastResult={LastResult(boot)}");
                }
                if (_ordered && !_moveChecked && _elapsed > 3.2 && boot != null && boot.Local != null && (boot.Local.Tick >= _orderTick + 6 || _elapsed > 8.0))
                {
                    _moveChecked = true;
                    string sig = boot.Local.Units.Count + ":"; foreach (UnitData u in boot.Local.Units) sig += u.Id + "@" + u.CellX + "," + u.CellY + ">" + u.NextX + "," + u.NextY + ":" + u.MoveProgress.ToString("0.00") + ";";
                    _moved = sig != _beforeSig; _moveInfo += " moved=" + _moved + " before=" + _beforeSig + " after=" + sig + " err=" + boot.LastCommandError;
                    Debug.Log($"[DarkColony][SmokeDiag] check elapsed={_elapsed:0.000} frame={Time.frameCount} tick={boot.Global?.Tick} localTick={boot.Local.Tick} moved={_moved} units={UnitStates(boot)} lastResult={LastResult(boot)}");
                    if (!_moved) Errors.Add("MOVE_ORDER_DID_NOT_MOVE " + _moveInfo);
                }
                if (!_mapOn && _elapsed > 3.5 && boot != null && boot.Ready) { boot.ToggleMapView(); _mapOn = true; }
                if (_mapOn && !_mapOff && _elapsed > 4.7) { if (boot != null) boot.ToggleMapView(); _mapOff = true; }
                if (_elapsed > 5.6 && _moveChecked)
                {
                    string state = boot == null ? "boot=null" : $"ready={boot.Ready} mapView={boot.MapView} sector={boot.CurrentSector} tick={boot.Global?.Tick} units={boot.Local?.Units.Count} buildings={boot.Local?.Buildings.Count} moved={_moved} {_moveInfo} error={boot.LastError}";
                    ScreenCapture.CaptureScreenshot(Path.Combine(RepoRoot, "unity-smoke.png")); Debug.Log("DARKCOLONY_SMOKE_STATE " + state); _phase = 1; _elapsed = 0;
                }
            }
            else if (_phase == 1 && _elapsed > 1.2)
            {
                var report = new System.Text.StringBuilder(); report.AppendLine("DARKCOLONY_SMOKE_REPORT"); report.AppendLine("errors=" + Errors.Count + " warnings=" + Warnings.Count); foreach (string e in Errors) report.AppendLine("---\n" + e); foreach (string w in Warnings) report.AppendLine("WARN " + w);
                try { File.WriteAllText(ReportPath, report.ToString()); } catch { }
                Debug.Log("DARKCOLONY_SMOKE_DONE errors=" + Errors.Count + " warnings=" + Warnings.Count);
                SessionState.SetBool(Flag, false); EditorApplication.Exit(Errors.Count == 0 ? 0 : 1);
            }
        }

        private static string UnitStates(GameBootstrap boot)
        {
            if (boot == null || boot.Local == null) return "none";
            var sb = new System.Text.StringBuilder();
            foreach (UnitData u in boot.Local.Units) sb.Append(u.Id).Append(":cell=").Append(u.CellX).Append(',').Append(u.CellY).Append(":next=").Append(u.NextX).Append(',').Append(u.NextY).Append(":prog=").Append(u.MoveProgress.ToString("0.000")).Append(":order=").Append(u.OrderCode).Append(":hasOrder=").Append(u.HasOrder).Append(":moving=").Append(u.IsMoving).Append(":render=").Append(u.RenderX.ToString("0.000")).Append(',').Append(u.RenderY.ToString("0.000")).Append("; ");
            return sb.ToString();
        }

        private static string LastResult(GameBootstrap boot)
        {
            if (boot == null || boot.World == null) return "";
            try { return NativeCore.ReadLastResultJson(boot.World, ref _diagResultBuffer, out int n) ? NativeCore.Decode(ref _diagResultBuffer, n) : ""; }
            catch (Exception e) { return "lastResultError=" + e.Message; }
        }
    }
}
