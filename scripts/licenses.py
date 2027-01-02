#!/usr/bin/env python3
"""Collect and verify third-party license texts bundled in Embargo.app."""

from __future__ import annotations

import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass

ROOT_PACKAGES = ("embargo-app", "embargo-cli", "embargo-watcher")
TARGET_TRIPLE = "aarch64-apple-darwin"
OBJC2_REPO = "https://github.com/madsmtm/objc2"
OBJC2_NOTICE_REL = pathlib.Path("scripts/licenses/objc2-MIT.txt")
FONT_LICENSE_REL = pathlib.Path("docs/prototype/wix-madefor-OFL.txt")

APPROVED_LICENSES = frozenset({
    "MIT",
    "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception",
    "Zlib",
    "Unlicense",
    "BSD-3-Clause",
    "Unicode-3.0",
    "OFL-1.1",
})

LICENSE_PREFIXES = (
    "LICENSE",
    "LICENCE",
    "COPYING",
    "NOTICE",
    "UNLICENSE",
    "THIRD_PARTY_NOTICES",
)

TOKEN_RE = re.compile(r"\s*(\(|\)|/|[A-Za-z0-9.\-+]+)")


class LicenseError(Exception):
    """Raised when a bundled component lacks an approved license or text."""


@dataclass(frozen=True)
class LicenseText:
    label: str
    content: str


@dataclass(frozen=True)
class PackageNotice:
    name: str
    version: str
    license_expr: str
    repository: str | None
    source: str | None
    texts: tuple[LicenseText, ...]
    git_root: pathlib.Path | None = None
    git_root_texts: tuple[LicenseText, ...] = ()


def _tokenize_spdx(expr: str) -> list[str]:
    tokens: list[str] = []
    pos = 0
    while pos < len(expr):
        match = TOKEN_RE.match(expr, pos)
        if not match:
            if expr[pos:].strip() == "":
                break
            raise ValueError(f"unexpected character at {pos}")
        tokens.append(match.group(1))
        pos = match.end()
    return tokens


def is_approved_spdx(expr: str | None) -> bool:
    """Return True iff the SPDX expression is satisfied by APPROVED_LICENSES."""
    if not expr or not expr.strip():
        return False
    try:
        tokens = _tokenize_spdx(expr)
    except ValueError:
        return False
    if not tokens:
        return False

    index = 0

    def peek() -> str | None:
        return tokens[index] if index < len(tokens) else None

    def consume() -> str:
        nonlocal index
        tok = tokens[index]
        index += 1
        return tok

    def parse_or() -> bool:
        val = parse_and()
        while peek() in ("OR", "/"):
            consume()
            right = parse_and()
            val = val or right
        return val

    def parse_and() -> bool:
        val = parse_atom()
        while peek() == "AND":
            consume()
            right = parse_atom()
            val = val and right
        return val

    def parse_atom() -> bool:
        tok = peek()
        if tok is None or tok in (")", "AND", "OR", "/", "WITH"):
            raise ValueError("expected license or '('")
        if tok == "(":
            consume()
            val = parse_or()
            if peek() != ")":
                raise ValueError("missing ')'")
            consume()
            return val
        lic = consume()
        if peek() == "WITH":
            consume()
            exc = peek()
            if exc is None or exc in ("(", ")", "AND", "OR", "/", "WITH"):
                raise ValueError("expected exception after WITH")
            consume()
            lic = f"{lic} WITH {exc}"
        return lic in APPROVED_LICENSES

    try:
        result = parse_or()
    except ValueError:
        return False
    return result and index == len(tokens)


def _read_text(path: pathlib.Path, part_name: str) -> str:
    if not path.is_file():
        raise LicenseError(f"{part_name}: no license text found at {path}")
    try:
        text = path.read_text(encoding="utf-8")
    except UnicodeDecodeError as err:
        raise LicenseError(f"{part_name}: license text isn't UTF-8 at {path}") from err
    text = text.replace("\r\n", "\n").strip()
    if not text:
        raise LicenseError(f"{part_name}: empty license text at {path}")
    return text


def _find_dir_license_files(directory: pathlib.Path) -> list[pathlib.Path]:
    if not directory.is_dir():
        return []
    found: list[pathlib.Path] = []
    for entry in sorted(directory.iterdir(), key=lambda p: p.name):
        if not entry.is_file():
            continue
        upper = entry.name.upper()
        if any(upper.startswith(prefix) for prefix in LICENSE_PREFIXES):
            found.append(entry)
    return found


def _find_asset_license_files(directory: pathlib.Path) -> list[pathlib.Path]:
    assets = directory / "assets"
    if not assets.is_dir():
        return []
    found: list[pathlib.Path] = []
    for entry in sorted(assets.iterdir(), key=lambda p: p.name):
        if not entry.is_file():
            continue
        upper = entry.name.upper()
        if "LICENSE" in upper or "LICENCE" in upper or upper.startswith("OFL"):
            found.append(entry)
    return found


def _find_git_checkout_root(manifest_dir: pathlib.Path) -> pathlib.Path | None:
    cur = manifest_dir
    for _ in range(10):
        if (cur / ".cargo-ok").exists() or (cur / ".git").exists():
            return cur
        if cur.parent == cur:
            break
        cur = cur.parent
    return None


def collect_cargo_packages(
    metadata: dict,
    repo_root: pathlib.Path | None = None,
) -> list[PackageNotice]:
    """Validate and collect license texts for all shipped external crates."""
    root = repo_root or pathlib.Path(__file__).resolve().parent.parent
    objc2_notice_path = root / OBJC2_NOTICE_REL

    packages_by_id = {pkg["id"]: pkg for pkg in metadata["packages"]}
    nodes_by_id = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    workspace_members = set(metadata["workspace_members"])

    roots = [
        pkg["id"]
        for pkg in metadata["packages"]
        if pkg["name"] in ROOT_PACKAGES
    ]
    if not roots:
        raise LicenseError(
            f"none of {ROOT_PACKAGES} found in cargo metadata"
        )

    visited: set[str] = set()
    stack = list(roots)
    while stack:
        pkg_id = stack.pop()
        if pkg_id in visited:
            continue
        visited.add(pkg_id)
        node = nodes_by_id.get(pkg_id)
        if node is None:
            pkg = packages_by_id[pkg_id]
            raise LicenseError(f"{pkg['name']} {pkg['version']}: not in cargo's graph")
        for dep in node.get("deps", []):
            if any(dk.get("kind") is None for dk in dep.get("dep_kinds", [])):
                stack.append(dep["pkg"])

    external = sorted(
        (packages_by_id[pid] for pid in visited if pid not in workspace_members),
        key=lambda p: (p["name"], p["version"]),
    )

    notices: list[PackageNotice] = []
    for pkg in external:
        name = pkg["name"]
        version = pkg["version"]
        part = f"{name} {version}"
        license_expr = pkg.get("license")

        if not is_approved_spdx(license_expr):
            raise LicenseError(
                f"unapproved license for {part}: {license_expr or '<missing>'}"
            )

        manifest_dir = pathlib.Path(pkg["manifest_path"]).parent
        local_files: list[pathlib.Path] = []
        seen_paths: set[pathlib.Path] = set()

        license_file = pkg.get("license_file")
        if license_file:
            candidate = (manifest_dir / license_file).resolve()
            local_files.append(candidate)
            seen_paths.add(candidate)

        for path in _find_dir_license_files(manifest_dir):
            resolved = path.resolve()
            if resolved not in seen_paths:
                local_files.append(path)
                seen_paths.add(resolved)

        for path in _find_asset_license_files(manifest_dir):
            resolved = path.resolve()
            if resolved not in seen_paths:
                local_files.append(path)
                seen_paths.add(resolved)

        local_texts = [
            LicenseText(
                label=str(path.relative_to(manifest_dir))
                if path.is_relative_to(manifest_dir)
                else path.name,
                content=_read_text(path, part),
            )
            for path in local_files
        ]

        git_root: pathlib.Path | None = None
        git_root_texts: list[LicenseText] = []
        source = pkg.get("source") or ""
        if source.startswith("git+"):
            git_root = _find_git_checkout_root(manifest_dir)
            if git_root is not None:
                for path in _find_dir_license_files(git_root):
                    resolved = path.resolve()
                    if resolved not in seen_paths:
                        git_root_texts.append(
                            LicenseText(
                                label=path.name,
                                content=_read_text(path, part),
                            )
                        )
                        seen_paths.add(resolved)

        if not local_texts and not git_root_texts:
            # The published objc2 crates hold no license file, so the repo keeps its
            # text.
            if pkg.get("repository") == OBJC2_REPO:
                local_texts.append(
                    LicenseText(
                        label="LICENSE-MIT.txt",
                        content=_read_text(objc2_notice_path, part),
                    )
                )
            else:
                raise LicenseError(f"{part}: no license text found")

        notices.append(
            PackageNotice(
                name=name,
                version=version,
                license_expr=license_expr,
                repository=pkg.get("repository"),
                source=source or None,
                texts=tuple(local_texts),
                git_root=git_root,
                git_root_texts=tuple(git_root_texts),
            )
        )

    return notices


def _format_git_repo_name(source: str) -> str:
    url = source.removeprefix("git+").split("?", 1)[0].split("#", 1)[0]
    return url.rstrip("/")


def render_licenses_text(
    sparkle_license: str,
    font_license: str,
    rust_mit: str,
    packages: list[PackageNotice],
) -> str:
    lines: list[str] = [
        "Embargo Third-Party Licenses",
        "============================",
        "",
        "Embargo includes the following open-source components.",
        "",
    ]

    def add_section(title: str, subtitle: str | None, body: str) -> None:
        lines.append("=" * 72)
        lines.append(title)
        if subtitle:
            lines.append(subtitle)
        lines.append("=" * 72)
        lines.append("")
        lines.append(body)
        lines.append("")

    add_section(
        "Sparkle",
        "https://sparkle-project.org/",
        sparkle_license,
    )

    add_section(
        "Wix Madefor Display",
        "License: OFL-1.1",
        font_license,
    )

    add_section(
        "Rust Standard Library (std, core, alloc)",
        "Copyright (c) The Rust Project Contributors\nLicense: MIT OR Apache-2.0",
        rust_mit,
    )

    git_groups: dict[pathlib.Path, list[PackageNotice]] = {}
    registry_pkgs: list[PackageNotice] = []
    for pkg in packages:
        if pkg.git_root is not None and pkg.git_root_texts:
            git_groups.setdefault(pkg.git_root, []).append(pkg)
        else:
            registry_pkgs.append(pkg)

    for git_root in sorted(git_groups, key=lambda p: _format_git_repo_name(git_groups[p][0].source or "")):
        group = git_groups[git_root]
        repo_url = _format_git_repo_name(group[0].source or str(git_root))
        repo_label = repo_url.rsplit("/", 1)[-1]
        if repo_label == "rune":
            repo_label = "Rune"
        pkg_list = "\n".join(
            f"  - {p.name} {p.version} ({p.license_expr})" for p in group
        )
        parts: list[str] = [f"Bundled crates:\n{pkg_list}"]
        for text in group[0].git_root_texts:
            parts.append(f"--- {text.label} ---\n\n{text.content}")
        for pkg in group:
            for text in pkg.texts:
                parts.append(
                    f"--- {pkg.name} {pkg.version} ({text.label}) ---\n\n{text.content}"
                )
        add_section(repo_label, repo_url, "\n\n".join(parts))

    for pkg in registry_pkgs:
        subtitle = f"License: {pkg.license_expr}"
        if pkg.repository:
            subtitle = f"{subtitle}\n{pkg.repository}"
        if len(pkg.texts) == 1:
            body = pkg.texts[0].content
        else:
            body = "\n\n".join(
                f"--- {text.label} ---\n\n{text.content}" for text in pkg.texts
            )
        add_section(f"{pkg.name} {pkg.version}", subtitle, body)

    return "\n".join(lines).rstrip() + "\n"


def write_licenses_file(
    output_path: pathlib.Path,
    sparkle_license_path: pathlib.Path,
    font_license_path: pathlib.Path,
    rust_mit_path: pathlib.Path,
    metadata: dict,
    repo_root: pathlib.Path | None = None,
) -> None:
    """Generate the combined third-party licenses file atomically."""
    sparkle_text = _read_text(sparkle_license_path, "Sparkle")
    font_text = _read_text(font_license_path, "Wix Madefor Display")
    rust_mit_text = _read_text(rust_mit_path, "Rust standard library")
    packages = collect_cargo_packages(metadata, repo_root=repo_root)
    content = render_licenses_text(sparkle_text, font_text, rust_mit_text, packages)

    output_path.parent.mkdir(parents=True, exist_ok=True)
    tmp_path: pathlib.Path | None = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w",
            encoding="utf-8",
            dir=output_path.parent,
            prefix=".licenses.",
            delete=False,
        ) as handle:
            tmp_path = pathlib.Path(handle.name)
            handle.write(content)
        os.replace(tmp_path, output_path)
    except Exception:
        if tmp_path is not None and tmp_path.exists():
            tmp_path.unlink()
        raise


def _load_cargo_metadata(repo_root: pathlib.Path) -> dict:
    output = subprocess.check_output(
        [
            "cargo",
            "metadata",
            "--format-version",
            "1",
            "--locked",
            "--filter-platform",
            TARGET_TRIPLE,
        ],
        cwd=repo_root,
        text=True,
    )
    return json.loads(output)


def _rust_mit_license_path() -> pathlib.Path:
    sysroot = subprocess.check_output(
        ["rustc", "--print", "sysroot"],
        text=True,
    ).strip()
    return pathlib.Path(sysroot) / "share" / "doc" / "rust" / "licenses" / "MIT.txt"


def main(argv: list[str]) -> int:
    paths = argv[1:]
    if len(paths) != 2 or any(not path or path.startswith("-") for path in paths):
        print(
            "usage: licenses.py <output file> <sparkle license>",
            file=sys.stderr,
        )
        return 64

    repo_root = pathlib.Path(__file__).resolve().parent.parent
    output_path, sparkle_license_path = map(pathlib.Path, paths)
    font_license_path = repo_root / FONT_LICENSE_REL
    rust_mit_path = _rust_mit_license_path()

    try:
        metadata = _load_cargo_metadata(repo_root)
        write_licenses_file(
            output_path=output_path,
            sparkle_license_path=sparkle_license_path,
            font_license_path=font_license_path,
            rust_mit_path=rust_mit_path,
            metadata=metadata,
            repo_root=repo_root,
        )
    except LicenseError as err:
        print(f"error: {err}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
