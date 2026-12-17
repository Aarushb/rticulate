# Copyright (c) 2026 Aarush Bhat
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Package a portable Windows zip: the release exe and a first-run note.

The zip is the distribution: no installer UI, no admin rights, updates
by replacing the files.

Usage: python scripts/package.py (after `cargo build --release`); the
zip lands in target/dist/.
"""

import re
import sys
import zipfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
VERSION = re.search(
    r'^version = "(.*)"', (REPO / "Cargo.toml").read_text(), re.M
).group(1)
NAME = f"rticulate-{VERSION}-windows-x64"

FIRST_RUN = """\
RTiculate: accessible statistical analysis for blind and sighted
students.

You need R (4.6 or newer) with the jsonlite package installed; the
app finds R through the STA_RSCRIPT environment variable, the
registry, or your PATH. Keep your screen reader running before you
start.

Open data with Ctrl+O (CSV, TSV, Excel, or SPSS). Every analysis
lives in the Statistics menu. Enter runs and Escape closes, in every
dialog. F1 lists every keyboard shortcut, and Shift+F1 speaks a tip
for the pane you are in. Ctrl+1 through Ctrl+5 jump between the data
grid, variables, console, results, and syntax panes. Results are real
tables your screen reader navigates cell by cell, and the console
speaks each answer the moment it lands.
"""


def main() -> int:
    release = REPO / "target" / "release"
    exe = release / "rticulate.exe"
    if not exe.exists():
        print(
            "missing rticulate.exe; build release first:\n"
            "  cargo build --release"
        )
        return 2
    dist = REPO / "target" / "dist"
    dist.mkdir(parents=True, exist_ok=True)
    out = dist / f"{NAME}.zip"
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        z.write(exe, "rticulate.exe")
        z.writestr("FIRST-RUN.txt", FIRST_RUN)
    size = out.stat().st_size / (1024 * 1024)
    print(f"wrote {out} ({size:.1f} MB)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
