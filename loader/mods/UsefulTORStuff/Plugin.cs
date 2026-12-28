// Loader only: BepInEx needs a .NET plugin, the mod itself is native/tormods.dll, together with our other mods. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using BepInEx;
using BepInEx.Unity.IL2CPP;

namespace UsefulTORStuff;

[BepInPlugin("com.tormod.usefultorstuff", "TOR - Forgotten Fixes", "1.10.0")]
[BepInProcess("Among Us.exe")]
[BepInDependency("me.eisbison.theotherroles")]
public class UsefulTORStuffPlugin : TorRust.RustPlugin
{
    protected override string Native => "tormods";
}

/// <summary>No dependency and a GUID that sorts first: loads before The Other Roles, so its patches are built once as well.</summary>
[BepInPlugin("a.tormods.faststart", "TOR Mods Fast Start", "1.0.0")]
public class FastStartPlugin : BasePlugin
{
    public override void Load() => HarmonyBatch.Install(Config.Bind("Performance", "Batch Harmony Patches At Start", true,
        "Build every patched method once per Harmony.PatchAll, and the patches on in-game classes after the login (faster start).").Value,
        s => Log.LogInfo("[HarmonyBatch] " + s));
}
