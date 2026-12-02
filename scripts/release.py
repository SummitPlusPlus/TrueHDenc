#!/usr/bin/env python3
"""Release versions: what .github/workflows/release.yml publishes (docs/CI.md, Releases).

Each product has one version, written in its Cargo.toml files, and a CHANGELOG
with a "## <version>" section for it. Its release tag is "<prefix><version>".

  release.py check            every product: the Cargo.toml versions agree and the
                              CHANGELOG has a section for that version (CI, every PR)
  release.py info PRODUCT     prints version= and tag= (for $GITHUB_OUTPUT) and
                              writes the CHANGELOG section to --notes FILE

To release: bump the version in every Cargo.toml the product lists (and
Cargo.lock, with "cargo update -w"), add the "## <version>" section to the
CHANGELOG and merge the pull request. release.yml does the rest.
"""

import argparse
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

PRODUCTS = {
    "app": {
        # The app's own crate; app-core has no version of its own (workspace 0.0.0).
        "cargo": ["app/Cargo.toml"],
        "changelog": "app/CHANGELOG.md",
        "tag": "app-v",
    },
    "thdenc": {
        # The first file is the program people download; the library must match.
        "cargo": ["encoder/thdenc-cli/Cargo.toml", "encoder/thdenc/Cargo.toml"],
        "changelog": "encoder/CHANGELOG.md",
        "tag": "thdenc-v",
    },
}

VERSION = re.compile(r'^version\s*=\s*"([^"]+)"', re.M)
SEMVER = re.compile(r"^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$")


def cargo_version(path):
    text = (ROOT / path).read_text(encoding="utf-8")
    m = VERSION.search(text.split("\n[", 1)[0])  # [package] only
    if not m:
        raise SystemExit(f"{path}: no version of its own (version.workspace doesn't count)")
    return m.group(1)


def changelog_section(path, version):
    """The text under "## <version>" (up to the next "## "), or None."""
    lines = (ROOT / path).read_text(encoding="utf-8").splitlines()
    head = re.compile(r"^##\s+v?" + re.escape(version) + r"(\s|$)")
    for i, line in enumerate(lines):
        if head.match(line):
            body = []
            for line2 in lines[i + 1 :]:
                if line2.startswith("## "):
                    break
                body.append(line2)
            return "\n".join(body).strip()
    return None


def product_version(name):
    p = PRODUCTS[name]
    versions = {path: cargo_version(path) for path in p["cargo"]}
    version = versions[p["cargo"][0]]
    errors = [f"{path} says {v}, {p['cargo'][0]} says {version}" for path, v in versions.items() if v != version]
    if not SEMVER.match(version):
        errors.append(f"{version!r} is not a version like 1.2.3")
    notes = changelog_section(p["changelog"], version)
    if not notes:
        errors.append(f"{p['changelog']} has no \"## {version}\" section (or it is empty)")
    return version, notes, errors


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("check")
    info = sub.add_parser("info")
    info.add_argument("product", choices=sorted(PRODUCTS))
    info.add_argument("--notes", type=pathlib.Path)
    a = ap.parse_args()

    if a.cmd == "check":
        failed = False
        for name in PRODUCTS:
            version, _, errors = product_version(name)
            for e in errors:
                print(f"{name}: {e}", file=sys.stderr)
            failed |= bool(errors)
            if not errors:
                print(f"{name} {version}: tag {PRODUCTS[name]['tag']}{version}")
        return 1 if failed else 0

    version, notes, errors = product_version(a.product)
    if errors:
        for e in errors:
            print(f"{a.product}: {e}", file=sys.stderr)
        return 1
    if a.notes:
        a.notes.write_text(notes + "\n", encoding="utf-8")
    print(f"version={version}")
    print(f"tag={PRODUCTS[a.product]['tag']}{version}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
