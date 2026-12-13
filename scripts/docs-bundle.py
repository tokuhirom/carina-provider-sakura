#!/usr/bin/env python3
"""Check and build the documentation bundle attached to a release.

    python3 scripts/docs-bundle.py check
    python3 scripts/docs-bundle.py build <archive.tar.gz>

The user docs under docs/registry/ are written by hand in the Carina docs
bundle layout (index.md, resources/<slug>.md, data-sources/<slug>.md), so
the bundle is those files as they are. carina-rs/provider-release calls
`build` and validates the archive with the registry's carina-docs-bundle
checker. The archive is reproducible: fixed order, mtimes and owners.

Modelled on carina-provider-aws's scripts/docs-bundle.py, which generates
its pages instead.
"""

import argparse
import gzip
import io
import os
import re
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs" / "registry"
SECTIONS = ("resources", "data-sources")
SLUG_RE = re.compile(r"[a-z0-9][a-z0-9_]*\Z")
TITLE_RE = re.compile(r"# sakura\.[a-z0-9_]+\.[A-Z][A-Za-z0-9]*\Z")


class BundleError(Exception):
    """A clear, user-facing error."""


def collect(docs=DOCS):
    """Return (archive path, bytes) for every bundle file, sorted."""
    index = docs / "index.md"
    if not index.is_file():
        raise BundleError(f"missing provider index page: {index}")
    index_text = _read(index)

    entries = [("index.md", index_text.encode("utf-8"))]
    errors = []
    for path in sorted(docs.rglob("*")):
        relative = path.relative_to(docs)
        if path.is_dir() or relative == Path("index.md"):
            continue
        if (
            len(relative.parts) != 2
            or relative.parts[0] not in SECTIONS
            or path.suffix != ".md"
        ):
            errors.append(f"{path}: unexpected file; expected index.md or <section>/<slug>.md")
            continue
        slug = path.stem
        if not SLUG_RE.fullmatch(slug):
            errors.append(f"{path}: slug {slug!r} must match [a-z0-9][a-z0-9_]*")
        text = _read(path)
        first = text.splitlines()[0] if text else ""
        if not TITLE_RE.fullmatch(first):
            errors.append(f"{path}: first line must be '# sakura.<api>.<Noun>', got {first!r}")
        link = relative.as_posix()
        if f"({link})" not in index_text:
            errors.append(f"{path}: not linked from index.md as ({link})")
        entries.append((link, text.encode("utf-8")))

    if errors:
        raise BundleError("\n".join(errors))
    if len(entries) == 1:
        raise BundleError(f"no resource or data source pages under {docs}")
    return entries


def build(output, docs=DOCS):
    entries = collect(docs)
    directories = sorted({name.split("/")[0] for name, _ in entries if "/" in name})
    members = [(name, True, b"") for name in directories] + [
        (name, False, content) for name, content in entries
    ]
    members.sort(key=lambda member: member[0])

    output = Path(output)
    output.parent.mkdir(parents=True, exist_ok=True)
    temporary = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="wb", dir=output.parent, prefix=f".{output.name}.", delete=False
        ) as raw:
            temporary = Path(raw.name)
            with gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0) as compressed:
                with tarfile.open(mode="w", fileobj=compressed, format=tarfile.PAX_FORMAT) as archive:
                    for name, directory, content in members:
                        archive.addfile(
                            _tar_info(name, len(content), directory),
                            None if directory else io.BytesIO(content),
                        )
        os.replace(temporary, output)
        temporary = None
    finally:
        if temporary is not None:
            temporary.unlink(missing_ok=True)
    print(f"built {output} ({len(entries)} pages)")


def _read(path):
    try:
        return path.read_text(encoding="utf-8")
    except UnicodeDecodeError as error:
        raise BundleError(f"{path}: not UTF-8: {error}") from error


def _tar_info(name, size, directory):
    info = tarfile.TarInfo(name)
    info.type = tarfile.DIRTYPE if directory else tarfile.REGTYPE
    info.size = 0 if directory else size
    info.mode = 0o755 if directory else 0o644
    info.mtime = 0
    info.uid = info.gid = 0
    info.uname = info.gname = ""
    return info


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check", help="validate docs/registry")
    build_parser = commands.add_parser("build", help="build the docs bundle")
    build_parser.add_argument("output", type=Path)
    args = parser.parse_args(argv)
    try:
        if args.command == "check":
            entries = collect()
            print(f"docs/registry: {len(entries)} pages OK")
        else:
            build(args.output)
        return 0
    except (BundleError, OSError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
