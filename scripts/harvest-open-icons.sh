#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SOURCES_DIR="$REPO_ROOT/target/icon-sources"
mkdir -p "$SOURCES_DIR"

fetch_github_tarball() {
  local name="$1"
  local url="$2"
  local target="$SOURCES_DIR/$name"
  if [ -d "$target" ]; then
    echo "Using cached source: $target"
    return
  fi
  echo "Downloading $name from $url..."
  mkdir -p "$target"
  curl -fsSL "$url" | tar -xz --strip-components=1 -C "$target"
}

fetch_github_tarball "bioicons" "https://github.com/duerrsimon/bioicons/archive/refs/heads/main.tar.gz"
fetch_github_tarball "healthicons" "https://github.com/resolvetosavelives/healthicons/archive/refs/heads/main.tar.gz"

python3 - "$SOURCES_DIR" <<'PYEOF'
import json, os, re, sys, time, urllib.parse, urllib.request

sources_dir = sys.argv[1]
ua = "SciPlate-IconHarvester/2.0 (https://github.com/flexs2n/SciPlate)"

def fetch_json(url):
    req = urllib.request.Request(url, headers={"User-Agent": ua})
    with urllib.request.urlopen(req, timeout=20) as resp:
        return json.loads(resp.read().decode("utf-8"))

def download_file(url, dest):
    req = urllib.request.Request(url, headers={"User-Agent": ua})
    with urllib.request.urlopen(req, timeout=20) as resp:
        with open(dest, "wb") as f:
            f.write(resp.read())

nih_dir = os.path.join(sources_dir, "nih-bioart")
nih_meta = os.path.join(nih_dir, "metadata.json")
if not (os.path.exists(nih_meta) and len([f for f in os.listdir(nih_dir) if f.endswith(".svg")]) >= 20):
    os.makedirs(nih_dir, exist_ok=True)
    entries = []
    offset = 0
    while len(entries) < 120:
        try:
            search_url = f"https://commons.wikimedia.org/w/api.php?action=query&generator=search&gsrsearch=incategory:PD_US_NIH_NIAID+filetype:drawing&gsrnamespace=6&gsrlimit=25&gsroffset={offset}&prop=imageinfo&iiprop=url%7Csize&format=json"
            data = fetch_json(search_url)
            pages = (data.get("query", {}).get("pages") or {}).values()
            if not pages:
                break
            for p in pages:
                if len(entries) >= 120:
                    break
                ii = (p.get("imageinfo") or [{}])[0]
                img_url = ii.get("url", "")
                if not img_url or not p.get("title", "").lower().endswith(".svg") or ii.get("size", 999999) > 480000:
                    continue
                clean = re.sub(r"^File:", "", p["title"])
                clean = re.sub(r"\.svg$", "", clean, flags=re.I)
                m = re.search(r"NIH BioArt\s+(\d+)", clean)
                bioart_id = m.group(1) if m else None
                display = re.sub(r"\s*\(NIH BioArt[^)]*\)\s*", "", clean).strip() or clean
                safe = "nih_" + re.sub(r"[^a-zA-Z0-9]+", "_", clean).strip("_").lower() + ".svg"
                dest = os.path.join(nih_dir, safe)
                if not os.path.exists(dest):
                    try:
                        time.sleep(0.35)
                        download_file(img_url, dest)
                    except Exception:
                        continue
                entries.append({
                    "file": safe,
                    "name": display,
                    "category": "NIH BioArt",
                    "bioart_id": bioart_id,
                    "url": f"https://bioart.niaid.nih.gov/bioart/{bioart_id}" if bioart_id else "https://bioart.niaid.nih.gov",
                })
            if "continue" not in data:
                break
            offset += 25
        except Exception:
            break
    with open(nih_meta, "w", encoding="utf-8") as f:
        json.dump(entries, f, indent=2)

sd_dir = os.path.join(sources_dir, "scidraw")
sd_meta = os.path.join(sd_dir, "metadata.json")
if not (os.path.exists(sd_meta) and len([f for f in os.listdir(sd_dir) if f.endswith(".svg")]) >= 20):
    os.makedirs(sd_dir, exist_ok=True)
    entries = []
    for page in range(1, 11):
        if len(entries) >= 80:
            break
        try:
            url = f"https://zenodo.org/api/records?q=%22scidraw.io%22&size=25&page={page}"
            hits = fetch_json(url).get("hits", {}).get("hits", [])
            if not hits:
                break
            for rec in hits:
                if len(entries) >= 80:
                    break
                svg = next((f for f in rec.get("files", []) if f.get("key", "").lower().endswith(".svg") and f.get("size", 999999) <= 480000), None)
                if not svg:
                    continue
                safe = f"scidraw_{rec['id']}.svg"
                dest = os.path.join(sd_dir, safe)
                if not os.path.exists(dest):
                    try:
                        download_file(svg["links"]["self"], dest)
                    except Exception:
                        continue
                creators = rec.get("metadata", {}).get("creators") or []
                author = (creators[0].get("name", "") if creators else "").strip(", ") or "SciDraw Contributor"
                entries.append({
                    "file": safe,
                    "name": rec.get("metadata", {}).get("title", safe),
                    "category": "SciDraw Illustrations",
                    "author": author,
                    "doi": rec.get("doi"),
                    "spdx": (rec.get("metadata", {}).get("license") or {}).get("id", "CC-BY-4.0"),
                })
        except Exception:
            break
    with open(sd_meta, "w", encoding="utf-8") as f:
        json.dump(entries, f, indent=2)
PYEOF

cd "$REPO_ROOT"
cargo run --release -p sciplate-cli -- icons build-pack \
  --bioicons-dir "$SOURCES_DIR/bioicons" \
  --healthicons-dir "$SOURCES_DIR/healthicons" \
  --nih-bioart-dir "$SOURCES_DIR/nih-bioart" \
  --scidraw-dir "$SOURCES_DIR/scidraw" \
  --manifest-dir "$REPO_ROOT/fixtures/open-svgs" \
  --db "$REPO_ROOT/packs/sciplate-starter-pack.sqlite" \
  --web-index "$REPO_ROOT/apps/desktop/public/starter-icons.json" \
  --report "$REPO_ROOT/reports/icon-pack-report.json" \
  --web-limit 360
