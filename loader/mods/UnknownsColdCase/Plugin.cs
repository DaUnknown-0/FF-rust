// Loader only: BepInEx needs a .NET plugin, the mod itself is native/tormods.dll, together with our other mods. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using BepInEx;

namespace UnknownsColdCase;

[BepInPlugin("com.daunknown.unknownscoldcase", "Unknown's Cold Case", "1.1.0")]
[BepInProcess("Among Us.exe")]
[BepInDependency("me.eisbison.theotherroles")]
[BepInDependency("com.tormod.unknownscollection")]
[BepInDependency("com.daunknown0.atlas", BepInDependency.DependencyFlags.SoftDependency)]
public class ColdCasePlugin : TorRust.RustPlugin
{
    protected override string Native => "tormods";
}
