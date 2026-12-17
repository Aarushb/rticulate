# Copyright (c) 2026 Aarush Bhat
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Drive a prototype's grid and results pane under the live NVDA and
capture what NVDA announces, from the NVDA log delta.

Usage: python drive_grid.py --app pyside6|wx
"""

from __future__ import annotations

import argparse
import time
import win32gui
import win32con

from pywinauto import Application

LOG = r"C:\Users\BigDog\AppData\Local\Temp\nvda.log"


def find_hwnd(title_sub: str) -> int:
    hwnds: list[int] = []

    def cb(h, acc):
        t = win32gui.GetWindowText(h)
        if t and title_sub in t:
            acc.append(h)

    win32gui.EnumWindows(cb, hwnds)
    return hwnds[0]


def log_size() -> int:
    import os
    return os.path.getsize(LOG)


def dump_delta(offset: int, out_path: str) -> None:
    with open(LOG, "r", encoding="utf-8", errors="replace") as fh:
        fh.seek(offset)
        delta = fh.read()
    with open(out_path, "w", encoding="utf-8") as fh:
        fh.write(delta)
    spoken = []
    for line in delta.splitlines():
        s = line.strip()
        if s.startswith("Speaking [") or s.startswith("Speak [" ):
            spoken.append(s[:300])
    print(f"delta written to {out_path}: {len(delta)} chars, {len(spoken)} utterances")
    for s in spoken[:60]:
        print("  ", s)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--app", choices=["pyside6", "wx"], required=True)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    title = ("stataccess M0 prototype (PySide6)" if args.app == "pyside6"
             else "stataccess M0 prototype (wxDragon)")
    hwnd = find_hwnd(title)
    if win32gui.IsIconic(hwnd):
        win32gui.ShowWindow(hwnd, win32con.SW_RESTORE)
        time.sleep(0.6)
    try:
        win32gui.SetForegroundWindow(hwnd)
    except Exception:
        pass
    time.sleep(1.0)

    offset = log_size()
    app = Application(backend="uia").connect(handle=hwnd, timeout=15)
    win = app.window(handle=hwnd)
    win.set_focus()
    time.sleep(0.8)

    # 1. Grid navigation.
    if args.app == "pyside6":
        grids = [w for w in win.descendants(control_type="Table")
                 if "datagrid" in (w.element_info.automation_id or "").lower()]
        grid = grids[0]
        grid.set_focus()
        time.sleep(0.8)
        win.type_keys("{DOWN}", pause=0.4)
        win.type_keys("{DOWN}", pause=0.4)
        win.type_keys("{DOWN}", pause=0.4)
        win.type_keys("{RIGHT}", pause=0.4)
        win.type_keys("{RIGHT}", pause=0.4)
    else:
        tables = [w for w in win.descendants(control_type="Table")
                  if (w.element_info.name or "") == "grid"]
        grid = tables[0] if tables else win
        try:
            grid.set_focus()
            time.sleep(0.8)
        except Exception:
            win.set_focus()
            win.type_keys("{TAB}", pause=0.5)
        win.type_keys("{DOWN}", pause=0.4)
        win.type_keys("{DOWN}", pause=0.4)
        win.type_keys("{DOWN}", pause=0.4)
        win.type_keys("{RIGHT}", pause=0.4)
        win.type_keys("{RIGHT}", pause=0.4)

    # 2. Edit attempt: F2, type a digit, Escape (cancel).
    win.type_keys("{F2}", pause=0.5)
    win.type_keys("5", pause=0.4)
    win.type_keys("{ESC}", pause=0.5)

    # 3. Results pane reading via browse mode.
    win.type_keys("^r", pause=0.6)
    win.type_keys("{DOWN}", pause=0.5)
    win.type_keys("{DOWN}", pause=0.5)
    win.type_keys("{DOWN}", pause=0.5)

    time.sleep(1.0)
    dump_delta(offset, args.out)


if __name__ == "__main__":
    main()
