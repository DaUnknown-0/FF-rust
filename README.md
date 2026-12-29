# FF-rust

Our mods for The Other Roles in Rust, and The Other Roles itself, a **test version**. The main versions are still the C# mods:

| Mod | C# version |
|---|---|
| TOR - Forgotten Fixes | [Useful-TOR-stuff](https://github.com/DaUnknown-0/Useful-TOR-stuff) |
| Unknown's Collection | [UnknownsCollection](https://github.com/DaUnknown-0/UnknownsCollection) |
| Unknown's Smokescreen | [UnknownsSmokescreen](https://github.com/DaUnknown-0/UnknownsSmokescreen) |
| TOR - Host Tools | [TOR-Host-Fix](https://github.com/DaUnknown-0/TOR-Host-Fix) |
| Unknown's Atlas | [UnknownsAtlas](https://github.com/DaUnknown-0/UnknownsAtlas) |
| Unknown's Halloween | [UnknownsHalloween](https://github.com/DaUnknown-0/UnknownsHalloween) |
| Unknown's Cold Case | [UnknownsColdCase](https://github.com/DaUnknown-0/UnknownsColdCase) |
| TOR - Unknown Chaos | [TOR-Chance](https://github.com/DaUnknown-0/TOR-Chance) |
| Nightfall | [Nightfall](https://github.com/DaUnknown-0/Nightfall) |
| The Other Roles 4.8.0 | [TheOtherRoles](https://github.com/TheOtherRolesAU/TheOtherRoles), by its own team |

## Playing it

Install Forgotten Fixes 1.10.0 or newer from [Useful-TOR-stuff](https://github.com/DaUnknown-0/Useful-TOR-stuff/releases/latest). In the Mod Manager turn on
"Test Versions", then "Rust Test Version", and restart. The button fetches the newest release from here, checks it and switches with the next start; the same
button leads back to the original mods. Only mods that are installed are switched, all others stay as they are. The Other Roles is switched when every mod that
builds on it is in Rust, its pictures and sounds come from the copy of the player. Updates appear in the Mod Manager. Please do not unpack the files by hand.

Every mod has its own version: the C# version it is based on, and a fourth number for the test version. Players need the same version of each mod they both have,
all four numbers, and a mod in Rust only fits the same mod in Rust. Different mods may have different numbers. The Rust version exists for the 32-bit game (Steam, itch.io).

A release `v1.10.0.X` is one package, `tor-mods-rust.zip` with its checksum, and carries all mods above. Its notes say which version of each mod is in it.

## Building it

```
git clone https://github.com/DaUnknown-0/FF-rust
bash build.sh
```

Needed are Rust (1.99.0) with the target `i686-pc-windows-msvc`, the MSVC build tools, the .NET SDK 8, Python 3 and Git Bash. `The Other Roles` 4.8.0, which the
loaders are built against, is downloaded from its release page. The result is `out/tor-mods-rust.zip`. The files of a release are built by GitHub Actions from this
source (`.github/workflows/release.yml`).

* `mods/ff`, `uc`, `atlas`, `halloween`, `coldcase`, `chance`, `nightfall`, `smokescreen`, `hosttools`: the mods, the large ones as one crate per area.
  `mods/*_res`: their texts, sounds and pictures. `mods/tor`: The Other Roles. `mods/all`: the DLL they all share.
* `crates`: what all of them use (Il2Cpp runtime and hooks, bindings for the game and for The Other Roles, windows, messages, zip, HTTP, JSON).
* `loader`: the small .NET part that BepInEx needs, and the switch between C# and Rust.

## License and origin

GPL-3.0-or-later, see `LICENSE`. Copyright (C) 2026 DaUnknown-0. Ports of the mods named above, which are add-ons for
[The Other Roles](https://github.com/TheOtherRolesAU/TheOtherRoles) (GPL-3.0) and built after its code. `mods/tor` is a port of The Other Roles 4.8.0 itself: its
design and rules are the work of the TheOtherRolesAU team and its contributors, only the translation to Rust is from here. Not affiliated with that team, with
Among Us or with Innersloth LLC.
