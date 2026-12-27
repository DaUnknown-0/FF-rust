#!/bin/bash
# build.sh: everything of this repository, result in out/ (loose files) and out/tor-mods-rust.zip (what a release carries).
# Needed: Rust with the target i686-pc-windows-msvc, the MSVC build tools, the .NET SDK 8, Python 3. The Other Roles is fetched from its release page.
set -e
cd "$(dirname "$0")"
mkdir -p out/native lib
[ -f lib/TheOtherRoles.dll ] || curl -fL --retry 3 -o lib/TheOtherRoles.dll https://github.com/TheOtherRolesAU/TheOtherRoles/releases/download/v4.8.0/TheOtherRoles.dll
for p in loader/switch loader/host loader/mods/*/; do dotnet build "$p" -c Release -p:AmongUsLatest=C:/nonexistent -v q; done
bash tools/cargo.sh build --release -p forgotten
cp loader/host/bin/Release/net6.0/TorRustHost.dll loader/mods/*/bin/Release/net6.0/*.dll out/
for c in forgotten; do cp "target/i686-pc-windows-msvc/release/$c.dll" out/native/; done
echo release > out/native/profile.txt
python tools/package.py --public --zip
