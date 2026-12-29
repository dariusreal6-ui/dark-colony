using System;
using System.Collections.Generic;
using System.IO;
using System.Text;

namespace DarkColony.Bridge
{
    public struct LocalCellData
    {
        public byte TerrainCode, Height;
        public bool Passable;
        public byte Flags, DepositSize, FogMask;
        public bool SurfaceStone;
        public ushort ResourceCode, UnitCount;
        public float Amount, MaxAmount, Weight;
        public uint DepositId, BuildingId;
        public byte ProvinceId;
        public bool HasResource => (Flags & 1) != 0;
        public bool IsVisible => (Flags & 4) != 0;
        public bool IsExplored => (Flags & 8) != 0;
        public bool HasBuilding => (Flags & 16) != 0;
        public bool EntryBlocked => (Flags & 32) != 0;
    }

    public struct UnitData
    {
        public uint Id, Owner, SectorId, SquadId, CarryType;
        public int CellX, CellY, NextX, NextY;
        public ushort OrderCode, HeadingDeg, CarryAmount;
        public byte AnimState, Flags;
        public float MoveProgress, Hp, MaxHp, Satiety, SleepDebt, Joy, RenderX, RenderY;
        public bool InCombat => (Flags & 1) != 0;
        public bool AutoOrder => (Flags & 2) != 0;
        public bool ForcedSleep => (Flags & 4) != 0;
        public bool IsMoving => (Flags & 8) != 0;
        public bool HasOrder => (Flags & 16) != 0;
    }

    public struct BuildingData
    {
        public uint Id, ColonyId, Owner, CellX, CellY;
        public ushort Code, RecipeCode;
        public byte Footprint, RotationStep, IdleCode;
        public bool Complete, Exhausted;
        public float RecipeProgress, WorkDone, WorkRequired;
        public float WorkPercent => WorkRequired > 0f ? Math.Min(1f, WorkDone / WorkRequired) : (Complete ? 1f : 0f);
    }

    public struct DepositData
    {
        public uint Id, FirstCellX, FirstCellY;
        public ushort ResourceCode, CellCount;
        public byte DepositSize;
        public bool SurfaceStone;
        public float AmountPerHex;
    }
    public struct ProvinceData
    {
        public uint Id, Owner, ContestingFactionId;
        public float ControlProgress, OwnerPresence, ChallengerPresence;
    }

    public sealed class LocalSnapshot
    {
        public ulong Tick;
        public int SectorId, Width, Height, CellCount;
        public uint ProvinceOwner, ContestingFactionId; public float ControlProgress, OwnerPresence;
        public uint Flags;
        public string[] ResourceTable = Array.Empty<string>();
        public LocalCellData[] Cells = Array.Empty<LocalCellData>();
        public readonly List<UnitData> Units = new List<UnitData>(32);
        public readonly List<BuildingData> Buildings = new List<BuildingData>(32);
        public readonly List<DepositData> Deposits = new List<DepositData>(24);
        public readonly List<ProvinceData> Provinces = new List<ProvinceData>(16);
        public LocalCellData CellAt(int x, int y) { return x >= 0 && y >= 0 && x < Width && y < Height && Cells.Length == Width * Height ? Cells[y * Width + x] : default; }
        public string ResourceName(ushort code) { return code > 0 && code <= ResourceTable.Length ? ResourceTable[code - 1] : ""; }
    }

    public struct GlobalCellData
    {
        public byte TerrainCode, Height, Elevation8, Explored, Visible, Reserved;
    }

    public sealed class GlobalSectorData
    {
        public uint Id, Owner, ColonyId, ContestingFactionId;
        public short HexQ, HexR, ColonyCellX, ColonyCellY;
        public byte BiomeCode, NeighborCount;
        public float Threat, ControlProgress, OwnerPresence, ChallengerPresence;
        public bool IsCapital, Explored;
        public byte ColonyStage;
        public ushort ColonyPopulation;
        public readonly List<uint> Neighbors = new List<uint>(6);
        public GlobalCellData[] Cells = Array.Empty<GlobalCellData>();
        public int CellCount;
        public GlobalCellData CellAt(int x, int y)
        {
            int w = _width, h = _height;
            return w > 0 && h > 0 && x >= 0 && y >= 0 && x < w && y < h && Cells.Length == w * h ? Cells[y * w + x] : default;
        }
        internal int _width, _height;
    }

    public struct GlobalBuildingData
    {
        public uint Id, ColonyId, Owner, SectorId;
        public short CellX, CellY;
        public ushort Code, WorkerSlots, StorageSlots;
        public bool Complete;
        public float WorkProgress, RecipeProgress;
    }

    public struct RoutePoint
    {
        public uint SectorId;
        public short GlobalQ, GlobalR, LocalX, LocalY;
    }

    public sealed class RouteData
    {
        public uint UnitId, Owner;
        public int TargetSector;
        public readonly List<RoutePoint> Points = new List<RoutePoint>(24);
    }

    public sealed class GlobalSnapshot
    {
        public ulong Tick;
        public uint SectorCount, ColonyCount, BuildingCount, UnitCount, RouteCount;
        public int Width, Height, CapitalSectorId;
        public string[] ResourceTable = Array.Empty<string>();
        public string[] BuildingTypes = Array.Empty<string>();
        public readonly List<GlobalSectorData> Sectors = new List<GlobalSectorData>(16);
        public readonly List<GlobalBuildingData> Buildings = new List<GlobalBuildingData>(64);
        public readonly List<UnitData> Units = new List<UnitData>(64);
        public readonly List<RouteData> Routes = new List<RouteData>(64);
        public readonly List<ProvinceData> Provinces = new List<ProvinceData>(32);
        public string ResourceName(ushort code) { return code > 0 && code <= ResourceTable.Length ? ResourceTable[code - 1] : ""; }
        public string BuildingType(ushort code) { return code > 0 && code <= BuildingTypes.Length ? BuildingTypes[code - 1] : "unknown"; }
        public GlobalSectorData Sector(uint sectorId) { for (int i = 0; i < Sectors.Count; i++) if (Sectors[i].Id == sectorId) return Sectors[i]; return null; }
    }

    /// <summary>Offset-based parser for DCRS/DCGM v1. Reuses snapshot arrays and tables between frames.</summary>
    public sealed class SnapshotReader
    {
        public LocalSnapshot Local { get; } = new LocalSnapshot();
        public GlobalSnapshot Global { get; } = new GlobalSnapshot();
        private int _localResourceCount = -1;
        private int _globalResourceCount = -1, _globalBuildingCount = -1;

        private static ushort U16(byte[] b, int o) { return (ushort)(b[o] | (b[o + 1] << 8)); }
        private static short I16(byte[] b, int o) { return unchecked((short)U16(b, o)); }
        private static uint U32(byte[] b, int o) { return (uint)(b[o] | (b[o + 1] << 8) | (b[o + 2] << 16) | (b[o + 3] << 24)); }
        private static int I32(byte[] b, int o) { return unchecked((int)U32(b, o)); }
        private static ulong U64(byte[] b, int o) { return U32(b, o) | ((ulong)U32(b, o + 4) << 32); }
        private static float F32(byte[] b, int o) { return BitConverter.Int32BitsToSingle(I32(b, o)); }
        private static void Need(byte[] b, int pos, int count, string what) { if (pos < 0 || count < 0 || pos > b.Length - count) throw new InvalidDataException("DarkColony snapshot truncated at " + what); }
        private static void Magic(byte[] b, string magic, string label)
        {
            if (b == null || b.Length < 48) throw new InvalidDataException(label + " too short");
            if (b[0] != (byte)magic[0] || b[1] != (byte)magic[1] || b[2] != (byte)magic[2] || b[3] != (byte)magic[3]) throw new InvalidDataException(label + " bad magic");
            if (U16(b, 4) != 1 || U16(b, 6) != 48) throw new InvalidDataException(label + " unsupported version/header");
        }
        private static void SkipOrDecodeTable(byte[] b, int length, ref int pos, int count, ref int cachedCount, ref string[] table)
        {
            if (count < 0 || count > 4096) throw new InvalidDataException("bad string table count");
            bool rebuild = cachedCount != count || table == null || table.Length != count;
            if (rebuild) { table = new string[count]; cachedCount = count; }
            for (int i = 0; i < count; i++)
            {
                Need(b, pos, 2, "string length"); int n = U16(b, pos); pos += 2; Need(b, pos, n, "string data");
                if (rebuild) table[i] = Encoding.UTF8.GetString(b, pos, n);
                pos += n;
            }
        }

        public void ReadLocal(byte[] b, int length)
        {
            if (b == null || length < 48 || length > b.Length) throw new InvalidDataException("DCRS length invalid");
            Magic(b, "DCRS", "DCRS");
            var s = Local; s.Tick = U64(b, 8); s.SectorId = I32(b, 16); s.Width = U16(b, 20); s.Height = U16(b, 22); s.CellCount = I32(b, 24);
            uint unitCount = U32(b, 28), buildingCount = U32(b, 32), depositCount = U32(b, 36); int resourceCount = U16(b, 40); uint flags = U32(b, 44);
            if (s.Width <= 0 || s.Height <= 0 || s.CellCount != s.Width * s.Height || s.CellCount > 1000000) throw new InvalidDataException("DCRS grid invalid");
            int pos = 48;
            SkipOrDecodeTable(b, length, ref pos, resourceCount, ref _localResourceCount, ref s.ResourceTable);
            if (s.Cells.Length != s.CellCount) s.Cells = new LocalCellData[s.CellCount];
            for (int i = 0; i < s.CellCount; i++)
            {
                Need(b, pos, 32, "cell");
                LocalCellData c;
                c.TerrainCode = b[pos]; c.Height = b[pos + 1]; c.Passable = b[pos + 2] != 0; c.Flags = b[pos + 3];
                c.ResourceCode = U16(b, pos + 4); c.DepositSize = b[pos + 6]; c.SurfaceStone = b[pos + 7] != 0;
                c.Amount = F32(b, pos + 8); c.MaxAmount = F32(b, pos + 12); c.Weight = F32(b, pos + 16);
                c.DepositId = U32(b, pos + 20); c.BuildingId = U32(b, pos + 24); c.UnitCount = U16(b, pos + 28); c.FogMask = b[pos + 30]; c.ProvinceId = b[pos + 31];
                s.Cells[i] = c; pos += 32;
            }
            s.Units.Clear(); for (uint i = 0; i < unitCount; i++) { s.Units.Add(ReadUnit(b, ref pos)); }
            s.Buildings.Clear();
            for (uint i = 0; i < buildingCount; i++)
            {
                Need(b, pos, 44, "building");
                BuildingData d;
                d.Id = U32(b, pos); d.ColonyId = U32(b, pos + 4); d.Owner = U32(b, pos + 8); d.Code = U16(b, pos + 12); d.RecipeCode = U16(b, pos + 14);
                d.CellX = U32(b, pos + 16); d.CellY = U32(b, pos + 20); d.Footprint = b[pos + 24]; d.RotationStep = b[pos + 25]; d.Complete = b[pos + 26] != 0;
                d.IdleCode = b[pos + 27]; d.Exhausted = b[pos + 28] != 0; d.RecipeProgress = F32(b, pos + 32); d.WorkDone = F32(b, pos + 36); d.WorkRequired = F32(b, pos + 40);
                pos += 44; s.Buildings.Add(d);
            }
            s.Deposits.Clear();
            for (uint i = 0; i < depositCount; i++)
            {
                Need(b, pos, 24, "deposit");
                DepositData d;
                d.Id = U32(b, pos); d.ResourceCode = U16(b, pos + 4); d.DepositSize = b[pos + 6]; d.SurfaceStone = b[pos + 7] != 0;
                d.FirstCellX = U32(b, pos + 8); d.FirstCellY = U32(b, pos + 12); d.AmountPerHex = F32(b, pos + 16); d.CellCount = U16(b, pos + 20);
                pos += 24; Need(b, pos, d.CellCount * 4, "deposit cells"); pos += d.CellCount * 4; s.Deposits.Add(d);
            }
            s.Flags = flags; s.Provinces.Clear();
            if ((flags & 1u) != 0) { Need(b, pos, 4, "province count"); uint pc = U32(b, pos); pos += 4; for (uint i = 0; i < pc; i++) { Need(b, pos, 24, "province"); ProvinceData p; p.Id = U32(b, pos); p.Owner = U32(b, pos + 4); p.ContestingFactionId = U32(b, pos + 8); p.ControlProgress = F32(b, pos + 12); p.OwnerPresence = F32(b, pos + 16); p.ChallengerPresence = F32(b, pos + 20); s.Provinces.Add(p); pos += 24; } if (s.Provinces.Count > 0) { s.ProvinceOwner = s.Provinces[0].Owner; } }
            if (pos != length) throw new InvalidDataException("DCRS trailing bytes: " + (length - pos));
        }

        private static UnitData ReadUnit(byte[] b, ref int pos)
        {
            Need(b, pos, 76, "unit");
            UnitData u;
            u.Id = U32(b, pos); u.Owner = U32(b, pos + 4); u.SectorId = U32(b, pos + 8); u.CellX = I32(b, pos + 12); u.CellY = I32(b, pos + 16);
            u.NextX = I32(b, pos + 20); u.NextY = I32(b, pos + 24); u.OrderCode = U16(b, pos + 28); u.AnimState = b[pos + 30]; u.Flags = b[pos + 31];
            u.HeadingDeg = U16(b, pos + 32); u.CarryType = U16(b, pos + 34); u.MoveProgress = F32(b, pos + 36); u.Hp = F32(b, pos + 40); u.MaxHp = F32(b, pos + 44);
            u.Satiety = F32(b, pos + 48); u.SleepDebt = F32(b, pos + 52); u.Joy = F32(b, pos + 56); u.RenderX = F32(b, pos + 60); u.RenderY = F32(b, pos + 64);
            u.SquadId = U32(b, pos + 68); u.CarryAmount = U16(b, pos + 72); pos += 76; return u;
        }

        public void ReadGlobal(byte[] b, int length)
        {
            if (b == null || length < 48 || length > b.Length) throw new InvalidDataException("DCGM length invalid");
            Magic(b, "DCGM", "DCGM");
            var g = Global; g.Tick = U64(b, 8); g.SectorCount = U32(b, 16); g.Width = U16(b, 20); g.Height = U16(b, 22); g.CapitalSectorId = I32(b, 24);
            int resourceCount = U16(b, 28), buildingTypeCount = U16(b, 30); g.ColonyCount = U32(b, 32); g.BuildingCount = U32(b, 36); g.UnitCount = U32(b, 40); g.RouteCount = U32(b, 44);
            if (g.Width <= 0 || g.Height <= 0) throw new InvalidDataException("DCGM grid invalid");
            int pos = 48; SkipOrDecodeTable(b, length, ref pos, resourceCount, ref _globalResourceCount, ref g.ResourceTable); SkipOrDecodeTable(b, length, ref pos, buildingTypeCount, ref _globalBuildingCount, ref g.BuildingTypes);
            while (g.Sectors.Count < g.SectorCount) g.Sectors.Add(new GlobalSectorData());
            if (g.Sectors.Count > g.SectorCount) g.Sectors.RemoveRange((int)g.SectorCount, g.Sectors.Count - (int)g.SectorCount);
            for (int si = 0; si < g.SectorCount; si++)
            {
                Need(b, pos, 49, "sector"); var s = g.Sectors[si]; s._width = g.Width; s._height = g.Height;
                s.Id = U32(b, pos); s.HexQ = I16(b, pos + 4); s.HexR = I16(b, pos + 6); s.BiomeCode = b[pos + 8]; s.Owner = U32(b, pos + 9); s.Threat = F32(b, pos + 13);
                s.IsCapital = b[pos + 17] != 0; s.Explored = b[pos + 18] != 0; s.NeighborCount = b[pos + 19]; s.ColonyId = U32(b, pos + 21); s.ColonyCellX = I16(b, pos + 25); s.ColonyCellY = I16(b, pos + 27);
                s.ColonyStage = b[pos + 29]; s.ColonyPopulation = U16(b, pos + 31);
                s.ContestingFactionId = U32(b, pos + 33); s.OwnerPresence = F32(b, pos + 37); s.ChallengerPresence = F32(b, pos + 41); s.ControlProgress = F32(b, pos + 45); pos += 49;
                s.Neighbors.Clear(); for (int n = 0; n < s.NeighborCount; n++) { Need(b, pos, 4, "neighbor"); s.Neighbors.Add(U32(b, pos)); pos += 4; }
                s.CellCount = g.Width * g.Height; if (s.Cells.Length != s.CellCount) s.Cells = new GlobalCellData[s.CellCount];
                for (int ci = 0; ci < s.CellCount; ci++)
                {
                    Need(b, pos, 6, "global cell"); GlobalCellData c; c.TerrainCode = b[pos]; c.Height = b[pos + 1]; c.Elevation8 = b[pos + 2]; c.Explored = b[pos + 3]; c.Visible = b[pos + 4]; c.Reserved = b[pos + 5]; s.Cells[ci] = c; pos += 6;
                }
            }
            // New single-world DCGM: 1 world sector (160x120) followed by a province table.
            g.Provinces.Clear();
            if (g.SectorCount == 1 && g.Width >= 100 && g.Height >= 100)
            {
                Need(b, pos, 4, "province count"); uint pc = U32(b, pos); pos += 4;
                for (uint pi = 0; pi < pc; pi++) { Need(b, pos, 24, "province"); ProvinceData p; p.Id = U32(b, pos); p.Owner = U32(b, pos + 4); p.ContestingFactionId = U32(b, pos + 8); p.ControlProgress = F32(b, pos + 12); p.OwnerPresence = F32(b, pos + 16); p.ChallengerPresence = F32(b, pos + 20); g.Provinces.Add(p); pos += 24; }
            }
            g.Buildings.Clear();
            for (uint i = 0; i < g.BuildingCount; i++)
            {
                Need(b, pos, 36, "global building"); GlobalBuildingData d;
                d.Id = U32(b, pos); d.ColonyId = U32(b, pos + 4); d.Owner = U32(b, pos + 8); d.SectorId = U32(b, pos + 12); d.CellX = I16(b, pos + 16); d.CellY = I16(b, pos + 18); d.Code = U16(b, pos + 20);
                d.Complete = b[pos + 22] != 0; d.WorkProgress = F32(b, pos + 24); d.RecipeProgress = F32(b, pos + 28); d.WorkerSlots = U16(b, pos + 32); d.StorageSlots = U16(b, pos + 34); pos += 36; g.Buildings.Add(d);
            }
            g.Units.Clear(); for (uint i = 0; i < g.UnitCount; i++) g.Units.Add(ReadUnit(b, ref pos));
            while (g.Routes.Count < g.RouteCount) g.Routes.Add(new RouteData());
            if (g.Routes.Count > g.RouteCount) g.Routes.RemoveRange((int)g.RouteCount, g.Routes.Count - (int)g.RouteCount);
            for (int i = 0; i < g.RouteCount; i++)
            {
                Need(b, pos, 16, "route"); var r = g.Routes[i]; r.UnitId = U32(b, pos); r.Owner = U32(b, pos + 4); r.TargetSector = I32(b, pos + 8); int pts = U16(b, pos + 12); pos += 16; r.Points.Clear();
                for (int p = 0; p < pts; p++)
                {
                    Need(b, pos, 12, "route point"); RoutePoint rp; rp.SectorId = U32(b, pos); rp.GlobalQ = I16(b, pos + 4); rp.GlobalR = I16(b, pos + 6); rp.LocalX = I16(b, pos + 8); rp.LocalY = I16(b, pos + 10); pos += 12; r.Points.Add(rp);
                }
            }
            if (pos != length) throw new InvalidDataException("DCGM trailing bytes: " + (length - pos));
        }
    }
}
