"""gen.py: the winter maps of Cold Case as Rust builds them in (the C# sources are only read).
Run from anywhere: python -I mods/coldcase/maps/gen.py

res/<glacier|krampusmarket|polarwinter>.json.gz   map.json of the C# DLL, packed
res/button_*.png, icon_*.png                        buttons and icons the C# DLL carries inside
data/wintermanor.json.gz                            Hollowmere Manor: Winter from WinterManorData/Xmas/Hats/Deco.g.cs and WinterManor.cs
src/tables.rs                                       what the map file has no place for: the upper parts of the props of the manor

The reader of C# literals is the one of Hollowmere (mods/halloween/hollowmere/gen.py)."""
import gzip, importlib.util, json, re, shutil
from pathlib import Path

HERE = Path(__file__).resolve().parent
RUST = HERE.parents[2]
CS = RUST / "cs/UnknownsColdCase"
MANOR = CS / "WinterManor"

spec = importlib.util.spec_from_file_location("hollowmere_gen", RUST / "mods/halloween/hollowmere/gen.py")
hm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hm)

def res_folder(sub):
    """The resources of the C# mod: in cs/ or, when that copy has none, in the original folder next to it."""
    for base in (CS, RUST.parent / "UnknownsColdCase"):
        d = base / "Resources" / sub
        if d.is_dir():
            return d
    raise FileNotFoundError(sub)

def packed(path, text):
    path.write_bytes(gzip.compress(text.encode(), 9, mtime=0))

def files():
    res = HERE / "res"
    res.mkdir(exist_ok=True)
    for key in ("glacier", "krampusmarket", "polarwinter"):
        d = res_folder(f"maps/{key}")
        data = json.loads((d / "map.json").read_text(encoding="utf-8-sig"))
        packed(res / f"{key}.json.gz", json.dumps(data, ensure_ascii=False, separators=(",", ":")))
        for name in (f"button_{key}.png", f"icon_{key}.png"):
            shutil.copyfile(d / name, res / name)
        print(f"{key:13} {(res / f'{key}.json.gz').stat().st_size // 1024:4} KB packed")
    for name in ("button_wmanor.png", "icon_wmanor.png"):
        shutil.copyfile(res_folder("wmanor") / name, res / name)

# ---------------------------------------------------------------- Hollowmere Manor: Winter

D = hm.members(MANOR / "WinterManorData.g.cs")
X = hm.members(MANOR / "WinterManorXmas.g.cs")
H = hm.members(MANOR / "WinterManorHats.g.cs")
E = hm.members(MANOR / "WinterManorDeco.g.cs")
def crows_console():
    """CrowsConsole and CrowsConsoleAt; the rest of that file is code the reader of literals cannot take."""
    text = (MANOR / "WinterManorTasksD.cs").read_text(encoding="utf-8-sig")
    a = re.search(r'CrowsConsole =\s*\("([^"]+)", (\d+), (\d+), (\d+), (\d+), (\d+), ([\d.]+)f, ([\d.]+)f\);', text)
    at = re.search(r'CrowsConsoleAt = new\((-?[\d.]+)f, (-?[\d.]+)f\);', text)
    return ([a[1]] + [int(a[i]) for i in range(2, 7)] + [float(a[7]), float(a[8])]), [float(at[1]), float(at[2])]

MAP = (MANOR / "WinterManor.cs").read_text(encoding="utf-8-sig")

def footprints():
    """`ConsoleFootprints`: `["key"] = new[] { a, b, c, d }` or `new float[0]`."""
    body = MAP[MAP.index('GetField("ConsoleFootprints")'):MAP.index('UnknownsAtlas.BakeMechanic')]
    out = {}
    for key, values in re.findall(r'\["([^"]+)"\] = new(?:\[\] \{([^}]*)\}| float\[0\])', body):
        out[key] = [float(v.strip().rstrip("f")) for v in values.split(",") if v.strip()]
    assert len(out) == 5, out
    return out

def task_fx():
    out = {}
    for task, kind, art, count, scale, time, spread, dy in re.findall(r'Add\(TaskTypes\.(\w+), "(\w+)", "([\w.]+)", (\d+), ([\d.]+)f, ([\d.]+)f, ([\d.]+)f, ([\d.]+)f\);', MAP):
        out[task] = {"kind": kind, "art": art, "count": int(count), "scale": float(scale), "time": float(time), "spread": float(spread), "dy": float(dy)}
    assert len(out) == 3, out
    return out

def manor():
    bake, (crows, crows_at) = X["BakeConsole"], crows_console()
    sprites = [bake if s[0] == bake[0] else s for s in D["ConsoleSprites"]] + [crows]
    consoles = hm.table(D["Consoles"])
    consoles[bake[0]] = X["BakeConsoleAt"]
    consoles[crows[0]] = crows_at
    games = hm.method_dictionary(MAP, "CustomTasks")
    games["MakeBurger"] = "bake"
    return {
        "format": 1, "key": "wintermanor", "displayName": "Hollowmere Manor: Winter", "resourcePrefix": "villa",
        "minimapFile": "villa_minimap_large.png",
        "minX": D["MinX"], "minY": D["MinY"], "maxX": D["MaxX"], "maxY": D["MaxY"],
        "walls": D["Walls"], "shadowWalls": D["ShadowWalls"], "opaque": D["Opaque"], "opaqueCastsShadow": D["OpaqueCastsShadow"],
        "glass": D["Glass"] + X["Glass"] + E["Glass"], "hallways": D["Hallways"],
        "rooms": [{"key": r[0], "name": r[1], "room": r[2], "area": r[3]} for r in D["Rooms"]],
        "floorPixelsPerMeter": D["FloorPixelsPerMeter"], "floorTiles": hm.rec(["index", "x", "y", "w", "h"], D["FloorTiles"]),
        "propPixelsPerMeter": D["PropPixelsPerMeter"], "props": hm.rec(hm.PROP, D["Props"] + X["Props"] + H["Props"] + E["Props"]),
        "consoleSprites": hm.rec(hm.BLOCK, sprites), "consoles": consoles, "consoleFootprints": footprints(),
        "foreignTasks": [{"type": t, "ship": s, "console": c, "room": r} for t, s, c, r in hm.field_array(MAP, "Borrowed")],
        "emergencyButton": D["EmergencyButton"], "surveillanceConsole": D["SurveillanceConsole"], "adminTable": D["AdminTable"],
        "freeplayLaptop": D["FreeplayLaptop"], "spawn": D["Spawn"], "spawnRadius": D["SpawnRadius"],
        "vents": {str(k): v for k, v in hm.table(D["Vents"]).items()}, "ventNetworks": D["VentNetworks"],
        "verticalDoors": [hm.door(x) for x in D["VerticalDoors"]], "horizontalDoors": [hm.door(x) for x in D["HorizontalDoors"]],
        "cameras": D["Cameras"], "mapButtons": {str(k): v for k, v in hm.table(D["MapButtons"]).items()}, "mapLabels": hm.labels(D["MapLabels"]),
        "cameraColor": [0.07, 0.09, 0.13],
        "taskNames": hm.method_dictionary(MAP, "TaskNames"), "customTasks": games,
        "taskArt": hm.method_dictionary(MAP, "TaskArt"), "taskText": hm.method_dictionary(MAP, "TaskText"), "taskFx": task_fx(),
    }

# ---------------------------------------------------------------- number by number against the C# text

NUM = re.compile(r"(?<![\w\[.])-?\d+(?:\.\d+)?(?=f\b)")

def block(path, name, after=None):
    """The initializer of `name` as C# wrote it."""
    text = path.read_text(encoding="utf-8-sig")
    head = re.search(r"\b" + name + r"\s*=\s*", text)
    return hm.statement(text, head.end())

def flat(v):
    if isinstance(v, bool):
        return []
    if isinstance(v, (int, float)):
        return [float(v)]
    if isinstance(v, dict):
        return [n for k in v for n in flat(v[k])]
    if isinstance(v, list):
        return [n for x in v for n in flat(x)]
    return []

def floats(path, name):
    return [float(a) for a in NUM.findall(re.sub(r"//[^\n]*", "", block(path, name)))]

def check(d):
    """Every list against the float literals of its C# initializer, in order, so a wrong reader shows."""
    data, xmas, hats, deco = (MANOR / f"WinterManor{n}.g.cs" for n in ("Data", "Xmas", "Hats", "Deco"))
    def same(what, want, got):
        assert len(want) == len(got), f"{what}: {len(got)} numbers, C# {len(want)}"
        bad = [i for i, (a, b) in enumerate(zip(want, got)) if abs(a - b) > 1e-6]
        assert not bad, f"{what}: differs at {bad[:5]}"
        return len(want)
    n = 0
    n += same("walls", floats(data, "Walls"), flat(d["walls"]))
    n += same("shadowWalls", floats(data, "ShadowWalls"), flat(d["shadowWalls"]))
    n += same("opaque", floats(data, "Opaque"), flat(d["opaque"]))
    n += same("glass", floats(data, "Glass") + floats(xmas, "Glass") + floats(deco, "Glass"), flat(d["glass"]))
    n += same("hallways", floats(data, "Hallways"), flat(d["hallways"]))
    n += same("rooms", floats(data, "Rooms"), flat([r["area"] for r in d["rooms"]]))
    props = d["props"]
    n += same("props", floats(data, "Props") + floats(xmas, "Props") + floats(hats, "Props") + floats(deco, "Props"),
              [float(p[k]) for p in props for k in ("worldX", "worldY", "baseY", "footX0", "footX1")])
    consoles = hm.table(D["Consoles"])
    n += same("consoles", floats(data, "Consoles"), [float(x) for k in consoles for x in consoles[k]])
    n += same("vents", floats(data, "Vents"), flat(list(d["vents"].values())))
    n += same("cameras", floats(data, "Cameras"), flat(d["cameras"]))
    n += same("mapButtons", floats(data, "MapButtons"), flat(list(d["mapButtons"].values())))
    n += same("floorTiles", floats(data, "FloorTiles"), [float(t[k]) for t in d["floorTiles"] for k in ("x", "y")])
    n += same("mapLabels", floats(data, "MapLabels"), flat([[l[k] for k in ("x", "y", "halfW", "halfH")] for l in d["mapLabels"]]))
    ints = [int(a) for r in re.findall(r'\("[\w]+", ([\d, ]+),', block(data, "Props")) for a in r.split(",")]
    assert ints == [p[k] for p in props[:len(D["Props"])] for k in ("atlas", "x", "y", "w", "h")], "atlas places of the props"
    return n + len(ints)

def tables(tops):
    rows = ", ".join(f"({k}, {repr(round(float(v), 4))})" for k, v in sorted(tops.items()))
    return ("//! Generated by gen.py from the C# tables: what the map files have no place for. Do not edit.\n"
            "#![cfg_attr(rustfmt, rustfmt_skip)]\n\n"
            "/// Hollowmere Manor: Winter, the number of a prop to the height at which its upper part lies in front of everybody.\n"
            f"pub const MANOR_TOPS: &[(usize, f32)] = &[{rows}];\n")

def main():
    files()
    (HERE / "data").mkdir(exist_ok=True)
    d = manor()
    checked = check(d)
    text = json.dumps(d, ensure_ascii=False, separators=(",", ":"))
    packed(HERE / "data/wintermanor.json.gz", text)
    tops = hm.table(D["PropTops"])
    (HERE / "src/tables.rs").write_text(tables(tops), encoding="utf-8", newline="\n")
    print(f"wintermanor   {len(text) // 1024:4} KB, {(HERE / 'data/wintermanor.json.gz').stat().st_size // 1024} KB packed, "
          f"{len(d['props'])} props, {len(d['consoles'])} consoles, {len(d['taskArt'])} art, {len(tops)} tops; checked {checked} numbers against the C# text")

if __name__ == "__main__":
    main()
