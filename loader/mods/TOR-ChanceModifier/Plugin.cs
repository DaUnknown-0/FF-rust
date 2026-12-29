// Loader only: BepInEx needs a .NET plugin, the mod itself is native/tormods.dll, together with our other mods. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using BepInEx;

namespace TOR_ChanceModifier
{
    [BepInPlugin("com.tormod.chancemodifier", "TOR - Unknown Chaos", "1.5.0")]
    [BepInProcess("Among Us.exe")]
    [BepInDependency("me.eisbison.theotherroles")]
    public class ChancePlugin : TorRust.RustPlugin
    {
        protected override string Native => "tormods";
    }

    // Forgotten Fixes reads and writes this field by reflection (Sabotage Tuning); the native part uses it too.
    public static class Chance
    {
        public static bool sabotageEnabled;
    }
}
