"""entry.py <out zip> [<assembly>-rust.zip ...]: tor-mods-rust.zip, one package with every mod, out of the packages of the single ones.

The button "Rust Test Version" of the C# Forgotten Fixes knows one package from one repository. After that the Mod Manager looks for every mod
in the releases of its own repository. So this package only has to be good enough to begin with; whenever a mod has a new release it may be
made again. Packages that are not given are fetched: the newest release of their repository (needs `gh`). Exit code 3: one of them has none yet."""
import hashlib, json, subprocess, sys, tempfile, zipfile
from pathlib import Path

REPOS = {"UsefulTORStuff": "FF-rust", "UnknownsCollection": "UC-rust", "UnknownsSmokescreen": "Smokescreen-rust", "HostFixPlugin": "HostTools-rust", "UnknownsAtlas": "Atlas-rust", "TOR-ChanceModifier": "Chance-rust",
         "UnknownsHalloween": "Halloween-rust", "UnknownsColdCase": "ColdCase-rust", "Nightfall": "Nightfall-rust", "TheOtherRoles": "TOR-rust"}
OWNER, FIRST = "DaUnknown-0", "UsefulTORStuff"


def gh(*a): return subprocess.run(["gh", *a], stdout=subprocess.PIPE, encoding="utf-8").stdout
def number(tag): p = tag.lstrip("v").split("."); return tuple(int(x) for x in p) if all(x.isdigit() for x in p) else ()
def fetch(name, to):
    """The newest release of a mod, checked against its checksum."""
    tags = [r["tagName"] for r in json.loads(gh("release", "list", "-R", f"{OWNER}/{REPOS[name]}", "--limit", "50", "--json", "tagName,isDraft") or "[]") if not r["isDraft"]]
    if not tags: print(f"{name}: no release yet"); sys.exit(3)
    gh("release", "download", max(tags, key=number), "-R", f"{OWNER}/{REPOS[name]}", "-p", f"{name}-rust.zip*", "-D", str(to))
    z = to / f"{name}-rust.zip"
    if hashlib.sha256(z.read_bytes()).hexdigest() != (to / f"{z.name}.sha256").read_text().split()[0]: sys.exit(f"{name}: wrong checksum")
    return z
def read(z):
    """Of a package with one mod: its files, its lines, the number of its host and the lines of the files that belong to no mod."""
    with zipfile.ZipFile(z) as f: files = {n: f.read(n) for n in f.namelist()}
    lines = files.pop("manifest.txt").decode("utf-8").splitlines()
    mod = [l for l in lines if l.startswith("mod|")]
    items = {l.split("|")[3]: l for l in lines if l.startswith(("file|", "patcher|"))}
    assert len(mod) == 1 and set(items) == set(files) and all(hashlib.sha256(files[n]).hexdigest().upper() == l.split("|")[1] for n, l in items.items()), z
    own = mod[0].split("|")[6].split(",")
    return files, mod[0], items, int(next(l for l in lines if l.startswith("host|"))[5:]), own


def main(out, *given):
    here = {Path(g).name.removesuffix("-rust.zip"): Path(g) for g in given}
    with tempfile.TemporaryDirectory() as t: return write(Path(out), [read(here.get(n) or fetch(n, Path(t))) for n in REPOS])
def write(out, all_):
    host = max(all_, key=lambda m: m[3])
    first = next(m for m in all_ if m[1].split("|")[5] == FIRST)
    files = {n: d for n, d in host[0].items() if n not in host[4]}
    lines = [host[2][n] for n in files]
    for m in all_:
        for n in m[4]: assert n not in files, n; files[n] = m[0][n]; lines.append(m[2][n])
    text = "\n".join([f"version|{first[1].split('|')[3]}", "bits|32", f"host|{host[3]}", *(m[1] for m in all_), *lines]) + "\n"
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for n, d in sorted({**files, "manifest.txt": text.encode()}.items()): z.writestr(zipfile.ZipInfo(n, (2026, 1, 1, 0, 0, 0)), d, zipfile.ZIP_DEFLATED, 9)
    out.with_name(out.name + ".sha256").write_text(hashlib.sha256(out.read_bytes()).hexdigest() + f"  {out.name}\n", newline="\n")
    setup(out, {**files, "manifest.txt": text.encode()}, all_)
    print("\n".join(l[:120] for l in text.splitlines() if l.startswith(("version", "host", "mod"))), f"\n{out.name} {out.stat().st_size}")
    return 0
def setup(out, files, all_):
    """Beside it the archive for a new installation: unpacked into the folder of the game, over BepInEx and The Other Roles in C# (its DLL holds the pictures).
    The switch reads setup.txt at the next start and puts every mod of that list into the plugins. Nightfall is a test version: whoever wants it gets it in the Mod Manager."""
    list_ = [m[1].split("|")[1] for m in all_ if m[1].split("|")[5] not in ("Nightfall", "TheOtherRoles")]
    out = out.with_name(out.stem + "-setup.zip")
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        def put(n, d): z.writestr(zipfile.ZipInfo(n, (2026, 1, 1, 0, 0, 0)), d, zipfile.ZIP_DEFLATED, 9)
        put("BepInEx/patchers/TorRustSwitch.dll", files["TorRustSwitch.dll"])
        put("BepInEx/rust/setup.txt", "\n".join(list_).encode() + b"\n")
        for n, d in sorted(files.items()): put("BepInEx/rust/package/" + n, d)
    out.with_name(out.name + ".sha256").write_text(hashlib.sha256(out.read_bytes()).hexdigest() + f"  {out.name}\n", newline="\n")
    print(out.name, out.stat().st_size)
if __name__ == "__main__": sys.exit(main(*sys.argv[1:]))
