// Loader only: BepInEx needs a .NET plugin, the mod itself is native/tormods.dll, together with our other mods. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using BepInEx;

[BepInPlugin("com.trackerteam.hostfix", "TOR - Host Tools", "1.3.0")]
[BepInDependency("me.eisbison.theotherroles")]
[BepInDependency("com.tormod.usefultorstuff", BepInDependency.DependencyFlags.SoftDependency)]
[BepInProcess("Among Us.exe")]
public class Plugin : TorRust.RustPlugin { protected override string Native => "tormods"; }
