#!/usr/bin/env bash
# Fetch the pinned Chinese Go docs snapshot into third_party/go-docs-zh.
# The upstream HTML is untrusted data: this script only downloads it; it never
# executes anything from the snapshot.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
COMMIT="87fa9df8e0e3712bcc33e7248d60792333b016f4"
DEST="$ROOT/third_party/go-docs-zh"

mkdir -p "$DEST"

python3 - "$COMMIT" "$DEST" <<'PY'
import concurrent.futures
import hashlib
import json
import os
import sys
import time
import urllib.error
import urllib.request
from datetime import date

commit, dest = sys.argv[1], sys.argv[2]
tree_url = (
    "https://api.github.com/repos/SMILEWYH/go-docs-zh/"
    f"git/trees/{commit}?recursive=1"
)
cached = os.environ.get("GO_DOCS_TREE_JSON", "")
if cached and os.path.exists(cached):
    with open(cached, encoding="utf-8") as f:
        tree = json.load(f)
else:
    req = urllib.request.Request(tree_url, headers={"User-Agent": "go-chinese-document-fetch"})
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            tree = json.load(r)
    except urllib.error.HTTPError as e:
        # The unauthenticated GitHub API is rate-limited; a tree saved for the
        # same pinned commit is equivalent data.
        fallback = "/tmp/tree.json"
        if e.code != 403 or not os.path.exists(fallback):
            raise
        with open(fallback, encoding="utf-8") as f:
            tree = json.load(f)

entries = [
    e for e in tree["tree"]
    if e["type"] == "blob"
    and e["path"].startswith("_content/pkg/")
    and e["path"].endswith("/index.html")
]
entries.sort(key=lambda e: e["path"])
if len(entries) != 181:
    raise SystemExit(f"tree lists {len(entries)} pages, want 181")

def fetch(url: str) -> bytes:
    last = None
    for attempt in range(4):
        req = urllib.request.Request(url, headers={"User-Agent": "go-chinese-document-fetch"})
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                return r.read()
        except urllib.error.HTTPError as e:
            last = e
            if e.code not in (403, 429, 500, 502, 503, 504):
                raise
            time.sleep(1 + attempt * 2)
    raise last

def download(e):
    path = e["path"]
    rel = path[len("_content/"):]
    out = os.path.join(dest, rel)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    if os.path.exists(out) and os.path.getsize(out) == e["size"]:
        return rel, e["size"]
    raw = f"https://raw.githubusercontent.com/SMILEWYH/go-docs-zh/{commit}/{path}"
    cdn = f"https://cdn.jsdelivr.net/gh/SMILEWYH/go-docs-zh@{commit}/{path}"
    try:
        data = fetch(raw)
    except Exception:
        data = fetch(cdn)
    if len(data) != e["size"]:
        raise SystemExit(f"size mismatch for {path}: {len(data)} != {e['size']}")
    with open(out, "wb") as f:
        f.write(data)
    return rel, len(data)

with concurrent.futures.ThreadPoolExecutor(max_workers=4) as ex:
    results = list(ex.map(download, entries))

license_text = fetch(
    f"https://cdn.jsdelivr.net/gh/SMILEWYH/go-docs-zh@{commit}/LICENSE"
)
with open(os.path.join(dest, "LICENSE"), "wb") as f:
    f.write(license_text)

manifest = []
for rel, _ in sorted(results):
    with open(os.path.join(dest, rel), "rb") as f:
        manifest.append(f"{hashlib.sha256(f.read()).hexdigest()}  {rel}")
aggregate = hashlib.sha256("\n".join(manifest).encode()).hexdigest()
total = sum(size for _, size in results)

source = {
    "repository": "https://github.com/SMILEWYH/go-docs-zh",
    "commit": commit,
    "go_version": "go1.27.1",
    "files": len(results),
    "bytes": total,
    "aggregate_sha256": aggregate,
    "license": "BSD-3-Clause (Copyright 2009 The Go Authors)",
    "fetched": date.today().isoformat(),
}
with open(os.path.join(dest, "SOURCE.json"), "w", encoding="utf-8") as f:
    json.dump(source, f, ensure_ascii=False, indent=2)
    f.write("\n")

print(f"files={len(results)} bytes={total}")
if len(results) != 181 or total != 6993819:
    raise SystemExit("snapshot does not match the pinned counts")
PY
