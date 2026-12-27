# FF-rust

**TOR - Forgotten Fixes in Rust**, a test version. The main version is still the C# mod: [Useful-TOR-stuff](https://github.com/DaUnknown-0/Useful-TOR-stuff).

## Playing it

Install Forgotten Fixes 1.10.0 or newer from [Useful-TOR-stuff](https://github.com/DaUnknown-0/Useful-TOR-stuff/releases/latest). In the Mod Manager turn on
"Test Versions", then "Rust Test Version", and restart. The button fetches the newest release from here, checks it and switches with the next start; the same
button leads back to the original mods. Updates appear in the Mod Manager. Please do not unpack the files by hand.

Only players with exactly the same Rust version can play together. The Rust version exists for the 32-bit game (Steam, itch.io).

A release `v1.10.0.X` is a test version based on Forgotten Fixes 1.10.0. It carries `tor-mods-rust.zip` with all mods that exist in Rust and its checksum.

## Building it

```
git clone https://github.com/DaUnknown-0/FF-rust
bash build.sh
```

Needed are Rust (1.99.0) with the target `i686-pc-windows-msvc`, the MSVC build tools, the .NET SDK 8, Python 3 and Git Bash. `The Other Roles` 4.8.0, which the
loader is built against, is downloaded from its release page. The result is `out/tor-mods-rust.zip`. The files of a release are built by GitHub Actions from this
source (`.github/workflows/release.yml`).

* `mods/ff`: the mod, one crate per area. `mods/ff_res`: its texts, sounds and pictures.
* `crates`: what all mods in Rust share (Il2Cpp runtime and hooks, bindings for the game and for The Other Roles, zip, HTTP, JSON).
* `loader`: the small .NET part that BepInEx needs, and the switch between C# and Rust.

## License and origin

GPL-3.0-or-later, see `LICENSE`. Copyright (C) 2026 DaUnknown-0. A port of TOR - Forgotten Fixes, which is an add-on for
[The Other Roles](https://github.com/TheOtherRolesAU/TheOtherRoles) (GPL-3.0) and built after its code. Not affiliated with Among Us or Innersloth LLC.
