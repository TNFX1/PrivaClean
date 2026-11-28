"""Build crates/privaclean-core/data/places.tsv.gz from GeoNames cities15000 (CC BY 4.0).

Keeps name, country code, latitude, longitude (3 decimals) and population. Run: python3 tools/make_places.py
"""
import gzip
import io
import urllib.request
import zipfile
from pathlib import Path

URL = "https://download.geonames.org/export/dump/cities15000.zip"
OUT = Path(__file__).resolve().parent.parent / "crates/privaclean-core/data/places.tsv.gz"

raw = urllib.request.urlopen(URL, timeout=60).read()
rows = []
with zipfile.ZipFile(io.BytesIO(raw)) as z, z.open("cities15000.txt") as f:
    for line in io.TextIOWrapper(f, encoding="utf-8"):
        c = line.rstrip("\n").split("\t")
        # 1 name, 2 asciiname, 4 lat, 5 lon, 8 country code, 14 population
        name = c[2] or c[1]
        rows.append(f"{name}\t{c[8]}\t{float(c[4]):.3f}\t{float(c[5]):.3f}\t{c[14]}")
OUT.write_bytes(gzip.compress(("\n".join(rows) + "\n").encode(), 9, mtime=0))
print(f"{len(rows)} places -> {OUT} ({OUT.stat().st_size // 1024} KiB)")
