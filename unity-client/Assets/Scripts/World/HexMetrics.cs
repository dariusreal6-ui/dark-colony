using System;
using System.Collections.Generic;
using UnityEngine;

namespace DarkColony.World
{
    /// <summary>Pointy-top odd-r hex geometry shared by local and global views.</summary>
    public static class HexMetrics
    {
        public const float Sqrt3 = 1.7320508075688772f;
        public const float CellRadius = 1f;
        /// <summary>Large readable hexes: every visual is authored at radius 1 and its root is scaled by this.</summary>
        public const float OuterRadius = 1.65f;
        public const float BaseHeight = 0.12f;
        public const float HeightScale = 0.32f;
        public const float WaterLevel = 0.025f;
        public static readonly float[] CornerAngles = { -30f, 30f, 90f, 150f, 210f, 270f };

        public static Vector3 OffsetToWorld(float col, float row, float radius = CellRadius)
        {
            float shift = (Mathf.FloorToInt(row) & 1) == 0 ? 0f : 0.5f;
            return new Vector3((col + shift) * Sqrt3 * radius, 0f, row * 1.5f * radius);
        }
        public static Vector3 CellCenter(float col, float row, float height = 0f, float radius = CellRadius)
        {
            Vector3 p = OffsetToWorld(col, row, radius); p.y = BaseHeight + height * HeightScale; return p;
        }
        public static Vector3 Corner(float col, float row, int corner, float radius = CellRadius)
        {
            Vector3 c = OffsetToWorld(col, row, radius); float a = CornerAngles[((corner % 6) + 6) % 6] * Mathf.Deg2Rad; c.x += Mathf.Cos(a) * radius; c.z += Mathf.Sin(a) * radius; return c;
        }
        public static Vector3 AxialToWorld(float q, float r, float radius)
        {
            return new Vector3(Sqrt3 * radius * (q + r * 0.5f), 0f, 1.5f * radius * r);
        }
        public static Vector2Int AxialToOffset(int q, int r) { return new Vector2Int(q + (r - (r & 1)) / 2, r); }
        public static Vector2Int OffsetToAxial(int col, int row) { return new Vector2Int(col - (row - (row & 1)) / 2, row); }
        public static Vector3 MapCenter(int width, int height) { return OffsetToWorld((width - 1) * 0.5f, (height - 1) * 0.5f); }

        public static Vector2Int WorldToOffset(Vector3 world, float radius = CellRadius)
        {
            float qf = (Sqrt3 / 3f * world.x - world.z / 3f) / radius; float rf = (2f / 3f * world.z) / radius;
            float xf = qf, zf = rf, yf = -xf - zf; int rx = Mathf.RoundToInt(xf), ry = Mathf.RoundToInt(yf), rz = Mathf.RoundToInt(zf);
            float dx = Mathf.Abs(rx - xf), dy = Mathf.Abs(ry - yf), dz = Mathf.Abs(rz - zf);
            if (dx > dy && dx > dz) rx = -ry - rz; else if (dy > dz) ry = -rx - rz; else rz = -rx - ry;
            int r = rz; int col = rx + (r - (r & 1)) / 2;
            return new Vector2Int(col, r);
        }

        public static Color TerrainColor(byte terrain, float height = 0f)
        {
            switch (terrain)
            {
                case 1: return new Color(0.45f, 0.70f, 0.32f);          // lowland
                case 2: return new Color(0.42f, 0.67f, 0.28f);          // land
                case 3: return new Color(0.17f, 0.44f, 0.19f);          // forest
                case 4: return new Color(0.64f, 0.57f, 0.36f);          // hills
                case 5: return new Color(0.66f, 0.67f, 0.72f);          // mountain
                case 6: return new Color(0.48f, 0.49f, 0.56f);          // cliffs
                case 7: return new Color(0.44f, 0.45f, 0.52f);          // peaks
                case 0: return new Color(0.10f, 0.29f, 0.42f);          // water
                default: return Color.gray;
            }
        }
        public static bool IsLand(byte terrain) { return terrain != 0 && terrain != 255; }
        public static bool IsOre(byte terrain) { return terrain == 5 || terrain == 6 || terrain == 4; }
        public static Color ResourceColor(string resource)
        {
            switch (resource)
            {
                case "iron": return new Color(0.68f, 0.68f, 0.76f);
                case "coal": return new Color(0.18f, 0.18f, 0.21f);
                case "metal": return new Color(0.48f, 0.65f, 0.80f);
                case "gold": return new Color(1.0f, 0.77f, 0.20f);
                case "copper_ore": return new Color(0.86f, 0.47f, 0.25f);
                case "tin_ore": return new Color(0.68f, 0.75f, 0.79f);
                case "stone": return new Color(0.58f, 0.59f, 0.62f);
                case "clay": return new Color(0.69f, 0.45f, 0.33f);
                case "quartz_sand": return new Color(0.90f, 0.78f, 0.55f);
                case "berrries": return new Color(0.80f, 0.25f, 0.42f);
                case "berries": return new Color(0.80f, 0.25f, 0.42f);
                case "wood": return new Color(0.40f, 0.29f, 0.17f);
                default: return new Color(0.78f, 0.68f, 0.45f);
            }
        }

        // Codes 1..17 follow BTreeMap order of data/buildings.json, matching DCRS building.type_code.
        public static readonly string[] BuildingTypes =
        {
            "cookhouse", "exchange", "farm", "greenhouse", "house", "hunter_hut", "kiln", "mine", "pottery",
            "research_center", "sawmill", "smelter", "tailor", "tavern", "town_hall", "warehouse", "workshop"
        };
        public static readonly int[] BuildingFootprints = { 1, 1, 2, 3, 1, 1, 2, 1, 2, 3, 2, 2, 2, 3, 6, 2, 2 };
        private static readonly Color[] BuildingColors =
        {
            new Color(0.82f, 0.54f, 0.29f), new Color(0.43f, 0.72f, 0.67f), new Color(0.48f, 0.68f, 0.32f), new Color(0.36f, 0.67f, 0.55f),
            new Color(0.82f, 0.69f, 0.49f), new Color(0.69f, 0.49f, 0.30f), new Color(0.78f, 0.40f, 0.28f), new Color(0.42f, 0.46f, 0.53f),
            new Color(0.74f, 0.55f, 0.41f), new Color(0.37f, 0.62f, 0.83f), new Color(0.59f, 0.45f, 0.29f), new Color(0.77f, 0.34f, 0.24f),
            new Color(0.67f, 0.53f, 0.64f), new Color(0.89f, 0.64f, 0.28f), new Color(0.83f, 0.74f, 0.47f), new Color(0.62f, 0.58f, 0.48f),
            new Color(0.72f, 0.57f, 0.35f)
        };
        public static string BuildingType(ushort code) { return code >= 1 && code <= BuildingTypes.Length ? BuildingTypes[code - 1] : "unknown"; }
        public static Color BuildingColor(ushort code) { return code >= 1 && code <= BuildingColors.Length ? BuildingColors[code - 1] : Color.gray; }
        public static int BuildingFootprint(string typeId)
        {
            int idx = Array.IndexOf(BuildingTypes, typeId); return idx >= 0 ? BuildingFootprints[idx] : 1;
        }

        // Axial shapes copied from building_footprint.gd/Rust building footprint helper.
        private static readonly int[][] ShapeQ =
        {
            new[] { 0 }, new[] { 0, 1 }, new[] { 0, 1, 0 }, new[] { 0, 1, 0, -1 }, new[] { 0, 1, 1, 0, -1 }, new[] { 0, 1, 1, 0, -1, -1 }
        };
        private static readonly int[][] ShapeR =
        {
            new[] { 0 }, new[] { 0, 0 }, new[] { 0, 0, 1 }, new[] { 0, 0, 1, 1 }, new[] { 0, 0, -1, -1, 0 }, new[] { 0, 0, -1, -1, 0, 1 }
        };
        public static List<Vector2Int> FootprintCells(string typeId, int centerX, int centerY, int rotationStep)
        {
            return FootprintCellsBySize(BuildingFootprint(typeId), centerX, centerY, rotationStep);
        }
        /// <summary>Canonical footprint shape for any building size 1..6 (data footprint), independent of the type id.</summary>
        public static List<Vector2Int> FootprintCellsBySize(int footprint, int centerX, int centerY, int rotationStep)
        {
            int size = Mathf.Clamp(footprint, 1, 6); var result = new List<Vector2Int>(size);
            Vector2Int centerAx = OffsetToAxial(centerX, centerY); int rot = ((rotationStep % 6) + 6) % 6;
            for (int i = 0; i < size; i++)
            {
                int q = ShapeQ[size - 1][i], r = ShapeR[size - 1][i];
                for (int k = 0; k < rot; k++) { int nq = -r, nr = q + r; q = nq; r = nr; }
                result.Add(AxialToOffset(centerAx.x + q, centerAx.y + r));
            }
            return result;
        }
    }
}
