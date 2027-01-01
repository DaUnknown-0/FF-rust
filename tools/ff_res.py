"""Copies the files Forgotten Fixes carries inside its DLL to mods/ff_res. The language tables are packed with gzip."""
import gzip, json, shutil
from pathlib import Path
import ff_texts
RUST = Path(__file__).resolve().parents[1]
SRC, TO = RUST.parent / "UsefulTORStuff/Resources", RUST / "mods/ff_res"
for f in [*SRC.glob("uts_*.png"), *SRC.glob("uts_*.ogg"), *(SRC / "egg").glob("*.png")]:
    to = TO / f.relative_to(SRC)
    to.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(f, to)
for f in (SRC / "Localization").glob("*.json"):
    (TO / "loc").mkdir(parents=True, exist_ok=True)
    to = TO / "loc" / (f.stem + ".gz")
    # texts that came in Rust only are in the packed tables and nowhere else: they stay
    table = {**(json.loads(gzip.decompress(to.read_bytes())) if to.exists() else {}), **json.loads(f.read_text(encoding="utf-8-sig"))}
    ff_texts.add(f.stem, table)
    to.write_bytes(gzip.compress(json.dumps(table, ensure_ascii=False, indent=0).encode(), 9, mtime=0))
print(sum(p.stat().st_size for p in TO.rglob("*") if p.is_file()) // 1024, "KB in", sum(1 for p in TO.rglob("*") if p.is_file()), "files")
