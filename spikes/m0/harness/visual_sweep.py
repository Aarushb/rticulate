# Copyright (c) 2026 Aarush Bhat
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Visual sweep, message-driven: every dialog opens via WM_COMMAND with its
menu id, closes via its escape id. No keystroke automation anywhere."""

from __future__ import annotations

import os
import subprocess
import time

import win32con
import win32gui
import win32process
from PIL import ImageGrab

REPO = r"C:\Users\BigDog\programming\stataccess"
EXE = REPO + r"\target\debug\stataccess.exe"
CSV = REPO + r"\tests\engine\golden\fixtures\sleep.csv"
OUT = REPO + r"\spikes\m0\screens\sweep"

WM_COMMAND = 0x0111

# Menu ids (crates/app/src/main.rs).
ID_TTEST = 3003
ID_SHORTCUTS = 3004
ID_JUMP_RESULTS = 3005
ID_SORT = 3006
ID_FILTER = 3007
ID_COMPUTE = 3008
ID_CORRELATION = 3010
ID_CHISQ = 3011
ID_ANOVA = 3012
ID_REGRESSION = 3013
ID_VIEW_VARS = 3015
ID_VIEW_DATA = 3014
ID_DESCRIPTIVES = 3018
ID_FREQUENCIES = 3019
ID_RECODE = 3020

ID_OK = 5100
ID_CANCEL = 5101

DIALOGS = [
    ("05-dialog-descriptives", ID_DESCRIPTIVES, "Descriptives"),
    ("06-dialog-frequencies", ID_FREQUENCIES, "Frequencies"),
    ("07-dialog-ttest", ID_TTEST, "Independent Samples T-Test"),
    ("08-dialog-correlation", ID_CORRELATION, "Correlation"),
    ("09-dialog-chisq", ID_CHISQ, "Chi-square Test of Independence"),
    ("10-dialog-anova", ID_ANOVA, "One-Way ANOVA"),
    ("11-dialog-regression", ID_REGRESSION, "Linear Regression"),
    ("12-dialog-sort", ID_SORT, "Sort Cases"),
    ("13-dialog-filter", ID_FILTER, "Filter Cases"),
    ("14-dialog-compute", ID_COMPUTE, "Compute Variable"),
    ("15-dialog-recode", ID_RECODE, "Recode into Values"),
    ("16-shortcuts", ID_SHORTCUTS, "Keyboard shortcuts"),
]


def find_hwnd() -> int:
    hwnds: list[int] = []

    def cb(h, acc):
        if win32gui.GetWindowText(h) == "stataccess":
            acc.append(h)

    win32gui.EnumWindows(cb, hwnds)
    return hwnds[0] if hwnds else 0


def find_dialog(title: str) -> int:
    hwnds: list[int] = []

    def cb(h, acc):
        if win32gui.GetWindowText(h) == title:
            acc.append(h)

    win32gui.EnumWindows(cb, hwnds)
    return hwnds[0] if hwnds else 0


def shot(name: str, hwnd: int) -> None:
    os.makedirs(OUT, exist_ok=True)
    # Force the app above overlapping windows without permanently keeping
    # it topmost; the owner may have other windows open.
    import win32con
    win32gui.SetWindowPos(hwnd, win32con.HWND_TOPMOST, 0, 0, 0, 0,
                          win32con.SWP_NOMOVE | win32con.SWP_NOSIZE)
    win32gui.SetWindowPos(hwnd, win32con.HWND_NOTOPMOST, 0, 0, 0, 0,
                          win32con.SWP_NOMOVE | win32con.SWP_NOSIZE)
    try:
        win32gui.SetForegroundWindow(hwnd)
    except Exception:
        pass
    time.sleep(0.8)
    if win32gui.IsIconic(hwnd):
        print("MINIMIZED, skipped:", name, flush=True)
        return
    r = win32gui.GetWindowRect(hwnd)
    img = ImageGrab.grab(bbox=r)
    img.save(os.path.join(OUT, name + ".png"))
    print("shot:", name, flush=True)


def close_dialog(title: str) -> None:
    h = find_dialog(title)
    if h:
        win32gui.PostMessage(h, WM_COMMAND, ID_CANCEL, 0)
        time.sleep(0.6)


def main() -> None:
    import ctypes
    ctypes.windll.user32.SetProcessDPIAware()
    env = dict(os.environ, STA_OPEN=CSV)
    proc = subprocess.Popen([EXE], cwd=REPO, env=env)
    time.sleep(10)
    hwnd = find_hwnd()
    if not hwnd:
        print("app window not found", flush=True)
        raise SystemExit(1)
    _, proc_id = win32process.GetWindowThreadProcessId(hwnd)

    shot("01-start", hwnd)
    time.sleep(2.5)
    shot("02-data-loaded", hwnd)

    # Run the t-test for results content, then jump to results.
    win32gui.PostMessage(hwnd, WM_COMMAND, ID_TTEST, 0)
    time.sleep(1.2)
    dlg = find_dialog("Independent Samples T-Test")
    if dlg:
        win32gui.PostMessage(dlg, WM_COMMAND, ID_OK, 0)
    time.sleep(3.0)
    shot("03-ttest-results", hwnd)

    win32gui.PostMessage(hwnd, WM_COMMAND, ID_JUMP_RESULTS, 0)
    time.sleep(1.0)
    shot("04-results-focused", hwnd)

    for name, menu_id, title in DIALOGS:
        win32gui.PostMessage(hwnd, WM_COMMAND, menu_id, 0)
        time.sleep(1.0)
        dlg = find_dialog(title)
        if dlg:
            shot(name, dlg)
            close_dialog(title)
        else:
            print("MISSING dialog:", title, flush=True)
            close_dialog(title)

    # Variables view.
    win32gui.PostMessage(hwnd, WM_COMMAND, ID_VIEW_VARS, 0)
    time.sleep(1.0)
    shot("17-variables-view", hwnd)
    win32gui.PostMessage(hwnd, WM_COMMAND, ID_VIEW_DATA, 0)

    subprocess.run(["taskkill", "/PID", str(proc_id), "/F"], capture_output=True)
    print("sweep complete", flush=True)


if __name__ == "__main__":
    main()
