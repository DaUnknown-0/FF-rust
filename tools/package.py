"""package.py [--zip] [--public] [--with atlas,tor] [--into <BepInEx folder>]: packs out/ as the Rust test version for the switch in the Mod Manager (loader/switch).
Result: out/package with manifest.txt, on request out/tor-mods-rust.zip with its checksum. --public leaves the private mods out. --into puts it where the button looks for it.
Take the native DLLs from a normal build, never from FAST=1."""
import hashlib, os, re, shutil, subprocess, sys, zipfile
from pathlib import Path
R = Path(__file__).resolve().parents[1]
OUT = R / os.environ.get("RUST_OUT", "out")
# Name, assembly of the loader, native DLL, folder of the C# mod it replaces, folder in mods/ (its version.txt), public.
MODS = [
    ("TOR - Forgotten Fixes", "UsefulTORStuff", "tormods", "UsefulTORStuff", "ff", True),
    ("Unknown's Collection", "UnknownsCollection", "tormods", "UnknownsCollection", "uc", True),
    ("Unknown's Smokescreen", "UnknownsSmokescreen", "tormods", "UnknownsSmokescreen", "smokescreen", True),
    ("TOR - Host Tools", "HostFixPlugin", "tormods", "HostFixPlugin", "hosttools", True),
    ("Unknown's Atlas", "UnknownsAtlas", "tormods", "UnknownsAtlas", "atlas", True),
    ("TOR - Unknown Chaos", "TOR-ChanceModifier", "tormods", "TOR-ChanceModifier", "chance", True),
    ("Unknown's Halloween", "UnknownsHalloween", "tormods", "UnknownsHalloween", "halloween", True),
    ("Unknown's Cold Case", "UnknownsColdCase", "tormods", "UnknownsColdCase", "coldcase", True),
    ("Nightfall", "Nightfall", "tormods", "Nightfall", "nightfall", True),
    ("The Other Roles", "TheOtherRoles", "tormods", "TheOtherRoles", "tor", True),
]
SHARED = ["TorRustHost.dll"]
# Mods that are not to go out yet: only with --with <folder in mods/>,... (all: every one of them), and the DLL has to be built with them.
LATER = ()
def entry(kind, f, name): return f"{kind}|{hashlib.sha256(f.read_bytes()).hexdigest().upper()}|{f.stat().st_size}|{name}"
def basis(folder):
    """Version and commit of the C# mod this one was ported from."""
    return (R / f"loader/mods/{folder}/basis.txt").read_text().split()
def guid(assembly):
    text = (R / f"loader/mods/{assembly}/Plugin.cs").read_text(encoding="utf-8")
    return re.search(r'BepInPlugin\((?:"([^"]+)"|Guid)', text)[1] or re.search(r'Guid = "([^"]+)"', text)[1]
def main(a):
    if "--fast" not in a and (OUT / "native/profile.txt").read_text().strip() != "release": sys.exit("out/native comes from a FAST build")
    p = OUT / "package"
    shutil.rmtree(p, ignore_errors=True)
    (p / "native").mkdir(parents=True)
    # the number of the package; every mod in it has its own
    lines, files = ["version|" + (R / "package.txt").read_text().strip(), "bits|32"], list(SHARED)
    if (R / "tools/versions.py").exists() and "--fast" not in a and subprocess.run([sys.executable, str(R / "tools/versions.py")]).returncode: return 1
    wanted = a[a.index("--with") + 1].split(",") if "--with" in a else []
    if wanted == ["all"]: wanted = LATER
    for name, assembly, native, folder, home, public in MODS:
        if "--public" in a and not public or home in LATER and home not in wanted: continue
        version = (R / f"mods/{home}/version.txt").read_text().strip()
        own = [f"{assembly}.dll", f"native/{native}.dll"]
        lines.append(f"mod|{guid(assembly)}|{name}|{version}|{' '.join(basis(folder))}|{assembly}|{','.join(own)}")
        files += [f for f in own if f not in files]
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
