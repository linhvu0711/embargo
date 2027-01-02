#!/usr/bin/env python3
"""Tests for scripts/licenses.py."""

from __future__ import annotations

import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import licenses


def _make_metadata(
    crate_dir: pathlib.Path,
    crate_name: str,
    version: str,
    license_expr: str | None,
    repository: str | None = "https://example.com/crate",
) -> dict:
    app_id = "embargo-app 0.1.0 (path+file:///repo/crates/app)"
    dep_id = f"{crate_name} {version} (registry+https://github.com/rust-lang/crates.io-index)"
    return {
        "packages": [
            {
                "id": app_id,
                "name": "embargo-app",
                "version": "0.1.0",
                "license": "MIT",
                "manifest_path": "/repo/crates/app/Cargo.toml",
                "source": None,
                "repository": None,
            },
            {
                "id": dep_id,
                "name": crate_name,
                "version": version,
                "license": license_expr,
                "manifest_path": str(crate_dir / "Cargo.toml"),
                "source": "registry+https://github.com/rust-lang/crates.io-index",
                "repository": repository,
            },
        ],
        "workspace_members": [app_id],
        "resolve": {
            "nodes": [
                {
                    "id": app_id,
                    "deps": [
                        {
                            "pkg": dep_id,
                            "dep_kinds": [{"kind": None}],
                        }
                    ],
                },
                {"id": dep_id, "deps": []},
            ]
        },
    }


class LicensesTest(unittest.TestCase):
    def test_rejects_unapproved_license(self) -> None:
        # Given a crate fixture with a LICENSE file and an unapproved license expression.
        for bad_expr in ("GPL-3.0-only", "MIT AND GPL-3.0-only"):
            with self.subTest(license=bad_expr), tempfile.TemporaryDirectory() as tmp:
                crate_dir = pathlib.Path(tmp)
                (crate_dir / "LICENSE").write_text(
                    "Copyright 2026 Example Author\n",
                    encoding="utf-8",
                )
                metadata = _make_metadata(
                    crate_dir,
                    "bad-crate",
                    "0.1.0",
                    bad_expr,
                )

                # When collecting cargo package licenses.
                # Then it stops with an error naming the crate and unapproved license.
                with self.assertRaises(licenses.LicenseError) as ctx:
                    licenses.collect_cargo_packages(metadata)

                message = str(ctx.exception)
                self.assertIn("bad-crate 0.1.0", message)
                self.assertIn("GPL-3.0-only", message)

    def test_rejects_missing_license_text(self) -> None:
        # Given a crate fixture with an approved MIT license but no LICENSE file on disk.
        with tempfile.TemporaryDirectory() as tmp:
            crate_dir = pathlib.Path(tmp)
            metadata = _make_metadata(
                crate_dir,
                "no-text-crate",
                "0.2.0",
                "MIT",
            )

            # When collecting cargo package licenses.
            # Then it stops with an error naming the crate and missing text.
            with self.assertRaises(licenses.LicenseError) as ctx:
                licenses.collect_cargo_packages(metadata)

            message = str(ctx.exception)
            self.assertIn("no-text-crate 0.2.0", message)
            self.assertIn("no license text", message)

    def test_stops_on_a_broken_or_missing_text(self) -> None:
        # Given a crate with a good LICENSE file, and one thing wrong with it.
        def not_utf8(crate_dir: pathlib.Path, metadata: dict) -> None:
            (crate_dir / "LICENSE").write_bytes(b"Copyright \xa9 2026\n")

        def named_but_not_there(crate_dir: pathlib.Path, metadata: dict) -> None:
            metadata["packages"][1]["license_file"] = "LICENSE-GONE"

        def not_in_the_graph(crate_dir: pathlib.Path, metadata: dict) -> None:
            metadata["resolve"]["nodes"].pop()

        for spoil, words in (
            (not_utf8, ("/LICENSE", "UTF-8")),
            (named_but_not_there, ("/LICENSE-GONE",)),
            (not_in_the_graph, ("broken-crate 0.3.0", "graph")),
        ):
            with self.subTest(spoil.__name__), tempfile.TemporaryDirectory() as tmp:
                crate_dir = pathlib.Path(tmp)
                (crate_dir / "LICENSE").write_text(
                    "Copyright 2026 Example Author\n",
                    encoding="utf-8",
                )
                metadata = _make_metadata(crate_dir, "broken-crate", "0.3.0", "MIT")
                spoil(crate_dir, metadata)

                # When collecting cargo package licenses.
                # Then it stops with an error naming the file, or else the crate.
                with self.assertRaises(licenses.LicenseError) as ctx:
                    licenses.collect_cargo_packages(metadata)

                for word in words:
                    self.assertIn(word, str(ctx.exception))


if __name__ == "__main__":
    unittest.main()
