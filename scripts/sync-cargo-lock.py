#!/usr/bin/env python3
"""Set the version of workspace packages in Cargo.lock to Cargo.toml's.

tagpr bumps `[workspace.package] version` in Cargo.toml in its release pull
request and runs this (tagpr.postVersionCommand) so that `cargo --locked`
still accepts Cargo.lock. It needs no network, unlike `cargo update -w`.
Safe to run repeatedly.
"""

import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# Workspace members that inherit version.workspace.
PACKAGES = ("carina-provider-sakura",)


def main():
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    version = manifest["workspace"]["package"]["version"]
    lock_path = ROOT / "Cargo.lock"
    lock = lock_path.read_text(encoding="utf-8")
    for name in PACKAGES:
        pattern = re.compile(
            r'(\[\[package\]\]\nname = "' + re.escape(name) + r'"\nversion = ")[^"]*(")'
        )
        lock, count = pattern.subn(lambda m: m.group(1) + version + m.group(2), lock)
        if count != 1:
            print(f"error: expected one {name} entry in Cargo.lock, found {count}", file=sys.stderr)
            return 1
    lock_path.write_text(lock, encoding="utf-8")
    print(f"Cargo.lock: {', '.join(PACKAGES)} = {version}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
