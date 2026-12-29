// Loader only: BepInEx needs a .NET plugin, the mod itself is native/tormods.dll, together with our other mods. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using BepInEx;

namespace UnknownsAtlas;

[BepInPlugin("com.daunknown0.atlas", "UNKNOWN'S ATLAS", "1.3.0")]
[BepInProcess("Among Us.exe")]
[BepInDependency("me.eisbison.theotherroles", BepInDependency.DependencyFlags.SoftDependency)]
public class AtlasPlugin : TorRust.RustPlugin
{
    protected override string Native => "tormods";
}
