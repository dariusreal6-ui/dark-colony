#pragma warning disable UAL0010, UAL0013
using System;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace DarkColony.Bridge
{
    /// <summary>Owns the native WorldHandle*. ReleaseHandle always calls dc_world_destroy.</summary>
    public sealed class WorldHandle : SafeHandleZeroOrMinusOneIsInvalid
    {
        public WorldHandle(IntPtr pointer) : base(true) { SetHandle(pointer); }
        protected override bool ReleaseHandle()
        {
            NativeCore.DestroyWorldPointer(handle);
            return true;
        }
    }

    /// <summary>P/Invoke boundary for dark_colony_core.dll. No gameplay logic lives here.</summary>
    public static class NativeCore
    {
        public const string DllName = "dark_colony_core";
        public const uint ExpectedApiVersion = 0x00010001;

        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_api_version")]
        private static extern uint dc_api_version();
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_world_create")]
        private static extern IntPtr dc_world_create(ulong seed, [MarshalAs(UnmanagedType.LPUTF8Str)] string dataDir);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_world_destroy")]
        private static extern void dc_world_destroy(IntPtr world);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_enqueue_command_json")]
        [return: MarshalAs(UnmanagedType.I1)]
        private static extern bool dc_enqueue_command_json(WorldHandle world, [MarshalAs(UnmanagedType.LPUTF8Str)] string commandJson);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_tick")]
        private static extern ulong dc_tick(WorldHandle world, uint steps);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_get_render_snapshot")]
        private static extern UIntPtr dc_get_render_snapshot(WorldHandle world, int sectorId, IntPtr output, UIntPtr capacity);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_get_render_snapshot")]
        private static extern UIntPtr dc_get_render_snapshot(WorldHandle world, int sectorId, [Out] byte[] output, UIntPtr capacity);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_get_global_map_snapshot")]
        private static extern UIntPtr dc_get_global_map_snapshot(WorldHandle world, IntPtr output, UIntPtr capacity);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_get_global_map_snapshot")]
        private static extern UIntPtr dc_get_global_map_snapshot(WorldHandle world, [Out] byte[] output, UIntPtr capacity);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_get_ui_state_json")]
        private static extern UIntPtr dc_get_ui_state_json(WorldHandle world, uint player, uint sector, IntPtr output, UIntPtr capacity);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_get_ui_state_json")]
        private static extern UIntPtr dc_get_ui_state_json(WorldHandle world, uint player, uint sector, [Out] byte[] output, UIntPtr capacity);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_get_query_actions_json")]
        private static extern UIntPtr dc_get_query_actions_json(WorldHandle world, uint player, uint sector, IntPtr output, UIntPtr capacity);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_get_query_actions_json")]
        private static extern UIntPtr dc_get_query_actions_json(WorldHandle world, uint player, uint sector, [Out] byte[] output, UIntPtr capacity);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_get_last_result_json")]
        private static extern UIntPtr dc_get_last_result_json(WorldHandle world, IntPtr output, UIntPtr capacity);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_get_last_result_json")]
        private static extern UIntPtr dc_get_last_result_json(WorldHandle world, [Out] byte[] output, UIntPtr capacity);
        [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, EntryPoint = "dc_last_error")]
        private static extern IntPtr dc_last_error();

        internal static void DestroyWorldPointer(IntPtr pointer) { if (pointer != IntPtr.Zero) dc_world_destroy(pointer); }

        public static uint ApiVersion()
        {
            try { return dc_api_version(); }
            catch (DllNotFoundException e) { throw new InvalidOperationException("dark_colony_core.dll не найден рядом с исполняемым файлом или в Assets/Plugins/x86_64. Проверьте разрядность x86_64.", e); }
            catch (EntryPointNotFoundException e) { throw new InvalidOperationException("dark_colony_core.dll имеет несовместимый ABI (нет dc_api_version).", e); }
        }

        public static void EnsureApi()
        {
            uint version = ApiVersion();
            if (version != ExpectedApiVersion)
                throw new InvalidOperationException($"Несовместимая версия DarkColony core: 0x{version:X8}, ожидалась 0x{ExpectedApiVersion:X8}.");
        }

        public static string LastError()
        {
            IntPtr p = dc_last_error();
            return p == IntPtr.Zero ? "" : (Marshal.PtrToStringUTF8(p) ?? "");
        }

        public static WorldHandle CreateWorld(ulong seed, string dataDirectory)
        {
            EnsureApi();
            IntPtr p = dc_world_create(seed, dataDirectory);
            if (p == IntPtr.Zero) throw new InvalidOperationException("dc_world_create failed: " + LastError());
            return new WorldHandle(p);
        }

        public static bool EnqueueCommand(WorldHandle world, string json)
        {
            if (world == null || world.IsInvalid || world.IsClosed) return false;
            bool ok = dc_enqueue_command_json(world, json);
            if (!ok) LastCommandError = LastError();
            return ok;
        }
        public static string LastCommandError { get; private set; } = "";
        public static ulong Tick(WorldHandle world, uint steps) { return dc_tick(world, steps); }

        /// <summary>Reads DCRS into a reusable array; steady state allocates no managed memory.</summary>
        public static bool ReadRenderSnapshot(WorldHandle world, int sectorId, ref byte[] buffer, out int written)
        {
            UIntPtr required = dc_get_render_snapshot(world, sectorId, IntPtr.Zero, UIntPtr.Zero);
            if (required == UIntPtr.Zero) { written = 0; return false; }
            int need = checked((int)required.ToUInt64());
            if (buffer == null || buffer.Length < need) buffer = new byte[need];
            UIntPtr n = dc_get_render_snapshot(world, sectorId, buffer, (UIntPtr)buffer.Length);
            written = checked((int)n.ToUInt64());
            return written == need && need > 0;
        }

        /// <summary>Reads DCGM into a reusable array; steady state allocates no managed memory.</summary>
        public static bool ReadGlobalMapSnapshot(WorldHandle world, ref byte[] buffer, out int written)
        {
            UIntPtr required = dc_get_global_map_snapshot(world, IntPtr.Zero, UIntPtr.Zero);
            if (required == UIntPtr.Zero) { written = 0; return false; }
            int need = checked((int)required.ToUInt64());
            if (buffer == null || buffer.Length < need) buffer = new byte[need];
            UIntPtr n = dc_get_global_map_snapshot(world, buffer, (UIntPtr)buffer.Length);
            written = checked((int)n.ToUInt64());
            return written == need && need > 0;
        }

        public static bool ReadUiStateJson(WorldHandle world, uint player, uint sector, ref byte[] buffer, out int written)
        {
            UIntPtr required = dc_get_ui_state_json(world, player, sector, IntPtr.Zero, UIntPtr.Zero);
            if (required == UIntPtr.Zero) { written = 0; return false; }
            int need = checked((int)required.ToUInt64());
            if (buffer == null || buffer.Length < need) buffer = new byte[need];
            UIntPtr n = dc_get_ui_state_json(world, player, sector, buffer, (UIntPtr)buffer.Length);
            written = checked((int)n.ToUInt64());
            return written == need && need > 0;
        }

        public static bool ReadQueryActionsJson(WorldHandle world, uint player, uint sector, ref byte[] buffer, out int written)
        {
            UIntPtr required = dc_get_query_actions_json(world, player, sector, IntPtr.Zero, UIntPtr.Zero);
            if (required == UIntPtr.Zero) { written = 0; return false; }
            int need = checked((int)required.ToUInt64());
            if (buffer == null || buffer.Length < need) buffer = new byte[need];
            UIntPtr n = dc_get_query_actions_json(world, player, sector, buffer, (UIntPtr)buffer.Length);
            written = checked((int)n.ToUInt64());
            return written == need && need > 0;
        }

        public static bool ReadLastResultJson(WorldHandle world, ref byte[] buffer, out int written)
        {
            UIntPtr required = dc_get_last_result_json(world, IntPtr.Zero, UIntPtr.Zero);
            if (required == UIntPtr.Zero) { written = 0; return false; }
            int need = checked((int)required.ToUInt64());
            if (buffer == null || buffer.Length < need) buffer = new byte[need];
            UIntPtr n = dc_get_last_result_json(world, buffer, (UIntPtr)buffer.Length);
            written = checked((int)n.ToUInt64());
            return written == need;
        }

        public static string Decode(ref byte[] buffer, int length) { return length <= 0 ? "" : Encoding.UTF8.GetString(buffer, 0, length); }
    }
}
