# FF-rust

TOR - Forgotten Fixes in Rust. It continues the C# mod [Useful-TOR-stuff](https://github.com/DaUnknown-0/Useful-TOR-stuff), which gets no new versions any more.

This is also where the Rust versions of all our mods begin: `tor-mods-rust.zip` in a release holds every one of them, for the change from C#, and `tor-mods-rust-setup.zip` is for a new installation.

| Mod | Rust | C# (the old versions) |
|---|---|---|
| TOR - Forgotten Fixes | [FF-rust](https://github.com/DaUnknown-0/FF-rust) | [Useful-TOR-stuff](https://github.com/DaUnknown-0/Useful-TOR-stuff) |
| Unknown's Collection | [UC-rust](https://github.com/DaUnknown-0/UC-rust) | [UnknownsCollection](https://github.com/DaUnknown-0/UnknownsCollection) |
| Unknown's Atlas | [Atlas-rust](https://github.com/DaUnknown-0/Atlas-rust) | [UnknownsAtlas](https://github.com/DaUnknown-0/UnknownsAtlas) |
| Unknown's Halloween | [Halloween-rust](https://github.com/DaUnknown-0/Halloween-rust) | [UnknownsHalloween](https://github.com/DaUnknown-0/UnknownsHalloween) |
| Unknown's Cold Case | [ColdCase-rust](https://github.com/DaUnknown-0/ColdCase-rust) | [UnknownsColdCase](https://github.com/DaUnknown-0/UnknownsColdCase) |
| TOR - Unknown Chaos | [Chance-rust](https://github.com/DaUnknown-0/Chance-rust) | [TOR-Chance](https://github.com/DaUnknown-0/TOR-Chance) |
| Nightfall | [Nightfall-rust](https://github.com/DaUnknown-0/Nightfall-rust) | [Nightfall](https://github.com/DaUnknown-0/Nightfall) |
| Unknown's Smokescreen | [Smokescreen-rust](https://github.com/DaUnknown-0/Smokescreen-rust) | [UnknownsSmokescreen](https://github.com/DaUnknown-0/UnknownsSmokescreen) |
| TOR - Host Tools | [HostTools-rust](https://github.com/DaUnknown-0/HostTools-rust) | [TOR-Host-Fix](https://github.com/DaUnknown-0/TOR-Host-Fix) |
| The Other Roles | [TOR-rust](https://github.com/DaUnknown-0/TOR-rust) | [TheOtherRoles](https://github.com/TheOtherRolesAU/TheOtherRoles), by its own team |

## Playing it

* **You have our C# mods:** update them in the Mod Manager of TOR - Forgotten Fixes. The last C# versions (Forgotten Fixes 1.10.1, [Useful-TOR-stuff](https://github.com/DaUnknown-0/Useful-TOR-stuff/releases/latest), and its siblings)
  fetch the Rust versions by themselves and ask for a restart. All our mods that are installed change over together, the settings stay. If a start does not reach the main menu, the C# mods come back by themselves.
* **New installation:** install The Other Roles 4.8.0 from [its release page](https://github.com/TheOtherRolesAU/TheOtherRoles/releases), then unpack `tor-mods-rust-setup.zip` from the newest release of
  [FF-rust](https://github.com/DaUnknown-0/FF-rust/releases/latest) into the folder of the game.

The Other Roles is switched when every mod that builds on it is in Rust, its pictures and sounds come from the copy of the player. Please do not unpack the other files by hand.

Every mod has its own releases and its own version: three numbers for a full version, a fourth for the test versions after it, which the Mod Manager only offers with "Test Versions" on. It shows and
installs the updates one by one. Players need the same version of each mod they both have, and a mod in Rust only fits the same mod in Rust; the Mod-Sync in the lobby fetches the version of the host.
The Rust versions exist for the 32-bit game (Steam, itch.io). In the 64-bit game (Epic Games, Microsoft Store) the last C# versions stay.

## Building it

```
git clone https://github.com/DaUnknown-0/FF-rust
cd FF-rust
bash build.sh
```

Needed are Rust (1.99.0) with the target `i686-pc-windows-msvc`, the MSVC build tools, the .NET SDK 8, Python 3 and Git Bash. The Other Roles 4.8.0, which the
loader is built against, is downloaded from its release page. The result is `out/mods/UsefulTORStuff-rust.zip`. The files of a release are built by GitHub Actions from this
source (`.github/workflows/release.yml`).

* `mods/ff`: the mod, one crate per area.
* `mods/ff_res`: its texts and small files.
* `crates`: what all our Rust mods use, a copy for this repository (Il2Cpp runtime and hooks, bindings for the game and for The Other Roles, windows, messages, zip, HTTP, JSON).
* `loader`: the small .NET part that BepInEx needs, and the switch between C# and Rust.

## License and origin

GPL-3.0-or-later, see `LICENSE`. Copyright (C) 2026 DaUnknown-0. A port of TOR - Forgotten Fixes, an add-on for [The Other Roles](https://github.com/TheOtherRolesAU/TheOtherRoles) (GPL-3.0) that is built after its code. Not affiliated with Among Us or Innersloth LLC.
