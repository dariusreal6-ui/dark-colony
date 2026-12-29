using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;

namespace DarkColony.Bridge
{
    /// <summary>Builds the JSON shape accepted by dc_enqueue_command_json.</summary>
    public static class CommandJson
    {
        public static string Create(string type, uint player = 1, IEnumerable<uint> units = null, int? cellX = null, int? cellY = null, uint targetId = 0, string paramsJson = null)
        {
            var sb = new StringBuilder(160);
            sb.Append("{\"type\":\"").Append(Escape(type)).Append("\",\"player\":").Append(player.ToString(CultureInfo.InvariantCulture));
            if (units != null)
            {
                sb.Append(",\"unit_ids\":[");
                bool first = true; foreach (uint id in units) { if (!first) sb.Append(','); first = false; sb.Append(id.ToString(CultureInfo.InvariantCulture)); }
                sb.Append(']');
            }
            if (cellX.HasValue && cellY.HasValue) sb.Append(",\"target_cell\":[").Append(cellX.Value.ToString(CultureInfo.InvariantCulture)).Append(',').Append(cellY.Value.ToString(CultureInfo.InvariantCulture)).Append(']');
            if (targetId != 0) sb.Append(",\"target_id\":").Append(targetId.ToString(CultureInfo.InvariantCulture));
            if (!string.IsNullOrEmpty(paramsJson)) sb.Append(",\"params\":").Append(paramsJson);
            sb.Append('}');
            return sb.ToString();
        }
        public static string Escape(string s) { return string.IsNullOrEmpty(s) ? "" : s.Replace("\\", "\\\\").Replace("\"", "\\\"").Replace("\n", "\\n").Replace("\r", "\\r"); }
        public static string BuildParams(uint colonyId, string typeId, int rotation) { return "{\"colony_id\":" + colonyId.ToString(CultureInfo.InvariantCulture) + ",\"type_id\":\"" + Escape(typeId) + "\",\"rotation_step\":" + rotation.ToString(CultureInfo.InvariantCulture) + "}"; }
        public static string TravelParams(int sectorId) { return "{\"sector_id\":" + sectorId.ToString(CultureInfo.InvariantCulture) + "}"; }
        public static string ExploreParams(int sectorId) { return "{\"sector_id\":" + sectorId.ToString(CultureInfo.InvariantCulture) + "}"; }
    }
}
