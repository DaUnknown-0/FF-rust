"""package.py [--zip] [--public] [--into <BepInEx folder>]: packs out/ as the Rust test version for the switch in the Mod Manager (loader/switch).
Result: out/package with manifest.txt, on request out/tor-mods-rust.zip with its checksum. --public leaves the private mods out. --into puts it where the button looks for it.
Take the native DLLs from a normal build, never from FAST=1."""
import hashlib, re, shutil, subprocess, sys, zipfile
from pathlib import Path
R = Path(__file__).resolve().parents[1]
OUT = R / "out"
# Name, assembly of the loader, native DLL, folder of the C# mod it replaces, public. All have the version in crates/il2/src/lib.rs.
MODS = [
    ("TOR - Forgotten Fixes", "UsefulTORStuff", "forgotten", "UsefulTORStuff", True),
]
SHARED = ["TorRustHost.dll"]
def entry(kind, f, name): return f"{kind}|{hashlib.sha256(f.read_bytes()).hexdigest().upper()}|{f.stat().st_size}|{name}"
def basis(folder):
    """Version and commit of the C# mod this one was ported from. Known where its sources lie, elsewhere from the file beside the loader."""
    note = R / f"loader/mods/{folder}/basis.txt"
    if not (R.parent / folder).exists(): return note.read_text().split()
    project = next((R.parent / folder).glob("*.csproj")).read_text(encoding="utf-8")
    commit = subprocess.run(["git", "log", "-1", "--format=%h"], cwd=R.parent / folder, capture_output=True, text=True).stdout.strip()
    version = re.search(r"<Version>([^<]+)</Version>", project)[1]
    if note.parent.exists(): note.write_text(f"{version} {commit}\n", newline="\n")
    return version, commit
def main(a):
    if (OUT / "native/profile.txt").read_text().strip() != "release" and "--fast" not in a: sys.exit("out/native comes from a FAST build")
    p = OUT / "package"
    shutil.rmtree(p, ignore_errors=True)
    (p / "native").mkdir(parents=True)
    version = ".".join(re.search(r"RUST_VERSION: \[i32; 4\] = \[(\d+), (\d+), (\d+), (\d+)\]", (R / "crates/il2/src/lib.rs").read_text(encoding="utf-8")).groups())
    lines, files = ["version|" + version, "bits|32"], list(SHARED)
    for name, assembly, native, folder, public in MODS:
        if "--public" in a and not public: continue
        guid = re.search(r'BepInPlugin\("([^"]+)"', (R / f"loader/mods/{assembly}/Plugin.cs").read_text(encoding="utf-8"))[1]
        own = [f"{assembly}.dll", f"native/{native}.dll"]
        lines.append(f"mod|{guid}|{name}|{version}|{' '.join(basis(folder))}|{assembly}|{','.join(own)}")
        files += own
    for f in files: shutil.copyfile(OUT / f, p / f)
    shutil.copyfile(R / "loader/switch/bin/Release/net6.0/TorRustSwitch.dll", p / "TorRustSwitch.dll")
    for f in p.rglob("*.dll"):  # no folder of this computer in what others get
        data = f.read_bytes().lower()
        for here in {str(Path.home()).lower(), Path.home().as_posix().lower(), str(R).lower(), R.as_posix().lower()}:
            if here.encode() in data or here.encode("utf-16-le") in data: sys.exit(f"{f.name} names a folder of this computer, build it with tools/cargo.sh")
    lines += [entry("patcher", p / "TorRustSwitch.dll", "TorRustSwitch.dll")] + [entry("file", p / f, f) for f in files]
    (p / "manifest.txt").write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    if "--zip" in a:
        with zipfile.ZipFile(OUT / "tor-mods-rust.zip", "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            for f in sorted(p.rglob("*")):
                if f.is_file(): z.write(f, f.relative_to(p).as_posix())
        (OUT / "tor-mods-rust.zip.sha256").write_text(hashlib.sha256((OUT / "tor-mods-rust.zip").read_bytes()).hexdigest() + "  tor-mods-rust.zip\n", newline="\n")
    if "--into" in a:
        to = Path(a[a.index("--into") + 1]) / "rust/package"
        shutil.rmtree(to, ignore_errors=True)
        shutil.copytree(p, to)
    print("\n".join(l[:150] for l in lines)); return 0
if __name__ == "__main__": sys.exit(main(sys.argv[1:]))
