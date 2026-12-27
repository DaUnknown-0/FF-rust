// What other mods look up in this assembly by reflection (names and signatures are fixed). Every call goes to the native part,
// which puts its functions into the fields of Native. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using System;
using System.Collections.Generic;
using System.Linq;
using TheOtherRoles;

namespace UsefulTORStuff;

internal static class Native
{
    public static Func<PlayerControl, string> KeyOf;
    public static Func<string> Mismatch;
    public static Action<CustomOption, string> BindTitle;
    /// <summary>Ids with a comma between them</summary>
    public static Func<string, int> SendPaced;
    public static Func<bool> Sending;
    /// <summary>0 newcomer shield, 1 anti start kill, 2 early death shield; then the player</summary>
    public static Func<int, int, bool> Protects;
    public static Action QueueFullSync, CloseNewcomer, CloseEarlyDeath;
    public static Func<string> Connections;
    public static Action<string, string, string> SetGroup;
    /// <summary>Client ids with a comma between them</summary>
    public static void Clients(string ids)
    {
        UsefulVersionHandshake.playerVersions.Clear();
        foreach (var id in ids.Split(',', StringSplitOptions.RemoveEmptyEntries)) UsefulVersionHandshake.playerVersions[int.Parse(id)] = true;
    }
}

public static class PlayerIdentity { public static string KeyOf(PlayerControl p) => Native.KeyOf?.Invoke(p); }
public static class HatVariants { public static void SetGroup(string hatId, string group, string label) => Native.SetGroup?.Invoke(hatId, group, label); }
public static class UTSLocalization { public static void BindOptionTitle(CustomOption option, string key) => Native.BindTitle?.Invoke(option, key); }
public static class UsefulVersionHandshake
{
    /// <summary>client id -> anything: only the keys are looked at from outside</summary>
    public static readonly Dictionary<int, bool> playerVersions = new();
    public static string BuildMismatchMessage() => Native.Mismatch?.Invoke() ?? "";
}
public static class PacedOptionSync
{
    public static bool Sending => Native.Sending?.Invoke() ?? false;
    public static void QueueFullSync() => Native.QueueFullSync?.Invoke();
    public static int SendPaced(IEnumerable<CustomOption> options) => Native.SendPaced?.Invoke(string.Join(',', options.Select(o => o.id))) ?? 0;
}
public static class ConnectionLight
{
    public sealed class Row { public string Name, Level; public int Median, Worst, Lost, Asked, Drops; }
    /// <summary>The native part hands over one line per player: name, level, five numbers, tabs between them</summary>
    public static List<Row> Rows() => (Native.Connections?.Invoke() ?? "").Split('\n', StringSplitOptions.RemoveEmptyEntries).Select(l => l.Split('\t')).Select(c => new Row
        { Name = c[0], Level = c[1], Median = int.Parse(c[2]), Worst = int.Parse(c[3]), Lost = int.Parse(c[4]), Asked = int.Parse(c[5]), Drops = int.Parse(c[6]) }).ToList();
}
public static class NewcomerShield { public static bool IsShielded(byte playerId) => Native.Protects?.Invoke(0, playerId) ?? false; }
public static class AntiStartKill { public static bool IsProtected(byte playerId) => Native.Protects?.Invoke(1, playerId) ?? false; }
public static class EarlyDeathShield { public static bool IsShielded(byte playerId) => Native.Protects?.Invoke(2, playerId) ?? false; }
public sealed class NewcomerShieldUI { public static NewcomerShieldUI Instance { get; } = new(); public void Close() => Native.CloseNewcomer?.Invoke(); }
public sealed class EarlyDeathShieldUI { public static EarlyDeathShieldUI Instance { get; } = new(); public void Close() => Native.CloseEarlyDeath?.Invoke(); }
