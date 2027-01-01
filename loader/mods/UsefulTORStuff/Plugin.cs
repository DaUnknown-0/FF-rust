// Loader only: BepInEx needs a .NET plugin, the mod itself is native/ff.dll. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using System.IO;
using System.Linq;
using BepInEx;
using BepInEx.Unity.IL2CPP;

namespace UsefulTORStuff;

[BepInPlugin("com.tormod.usefultorstuff", "TOR - Forgotten Fixes", "2.0.0")]
[BepInProcess("Among Us.exe")]
[BepInDependency("me.eisbison.theotherroles")]
public class UsefulTORStuffPlugin : TorRust.RustPlugin
{
    protected override string Native => "ff";
}

/// <summary>No dependency and a GUID that sorts first: loads before The Other Roles, so its patches are built once as well.</summary>
[BepInPlugin("a.tormods.faststart", "TOR Mods Fast Start", "1.0.0")]
public class FastStartPlugin : BasePlugin
{
    public override void Load()
    {
        // "Enable Vanilla" (loader/switch/Swap.cs): The Other Roles starts the way it does without us
        string state = Path.Combine(Paths.BepInExRootPath, "rust", "state.txt");
        if (File.Exists(state) && File.ReadLines(state).Contains("mode=vanilla")) return;
        HarmonyBatch.Install(Config.Bind("Performance", "Batch Harmony Patches At Start", true,
            "Build every patched method once per Harmony.PatchAll, and the patches on in-game classes after the login (faster start).").Value,
            s => Log.LogInfo("[HarmonyBatch] " + s));
    }
}
