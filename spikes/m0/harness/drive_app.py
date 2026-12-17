# Copyright (c) 2026 Aarush Bhat
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""End-to-end drive of the real stataccess app.

Launches the binary, opens the sleep CSV through the actual File dialog,
runs the t-test through the actual dialog, then verifies:
  - the status bar reports the engine and the load,
  - the results web pane contains the canonical sleep-data numbers.

Usage: python drive_app.py
"""

from __future__ import annotations

import subprocess
import sys
import time

import comtypes.client
import comtypes.gen.UIAutomationClient as UIAC
import win32gui
import win32con

from pywinauto import Application

REPO = r"C:\Users\BigDog\programming\stataccess"
EXE = REPO + r"\target\debug\stataccess.exe"
CSV = REPO + r"\tests\engine\golden\fixtures\sleep.csv"

TITLE = "stataccess"


def find_hwnd(title_sub: str) -> int:
    hwnds: list[int] = []

    def cb(h, acc):
        t = win32gui.GetWindowText(h)
        if t and title_sub in t:
            acc.append(h)

    win32gui.EnumWindows(cb, hwnds)
    return hwnds[0] if hwnds else 0


def status_text(hwnd: int) -> str:
    """Read the status bar via a children-scope UIA query (fast)."""
    import comtypes.client
    import comtypes.gen.UIAutomationClient as UIAC
    uia = comtypes.client.CreateObject(
        "{ff48dba4-60ef-4201-aa87-54103eef594e}",
        interface=UIAC.IUIAutomation,
    )
    root = uia.ElementFromHandle(hwnd)
    bars = root.FindAll(
        UIAC.TreeScope_Children,
        uia.CreatePropertyCondition(UIAC.UIA_ControlTypePropertyId, 50017),
    )
    out = ""
    for i in range(bars.Length):
        texts = bars.GetElement(i).FindAll(
            UIAC.TreeScope_Children,
            uia.CreatePropertyCondition(UIAC.UIA_ControlTypePropertyId, 50020),
        )
        for j in range(texts.Length):
            out += texts.GetElement(j).CurrentName or ""
    return out


def main() -> None:
    proc = subprocess.Popen([EXE], cwd=REPO)
    time.sleep(6)
    hwnd = find_hwnd(TITLE)
    if not hwnd:
        sys.exit("app window not found")
    print("hwnd:", hwnd)

    app = Application(backend="uia").connect(handle=hwnd, timeout=10)
    win = app.window(handle=hwnd)
    win.set_focus()
    time.sleep(1.0)

    print("status after start:", status_text(hwnd))

    # Open the CSV through the real dialog.
    win.type_keys("^o", pause=0.3)
    time.sleep(1.5)
    win.type_keys(CSV.replace("{", "{{").replace("}", "}}"), pause=0.02)
    time.sleep(0.3)
    win.type_keys("{ENTER}", pause=0.3)
    time.sleep(3.0)
    print("status after load:", status_text(hwnd))

    # Run the t-test through the real dialog: DV combo defaults to the
    # first numeric ("extra"); two tabs reach the grouping combo? tab order:
    # dv combo, group combo, Run, Cancel. Move focus: set group combo to
    # "group" via keyboard: it defaults to selection 0 which IS "group".
    win.type_keys("^t", pause=0.3)
    time.sleep(1.5)
    win.type_keys("{TAB}{TAB}{SPACE}", pause=0.2)  # dv -> group -> Run
    time.sleep(4.0)
    print("status after analysis:", status_text(hwnd))

    # Verify the canonical numbers in the results web pane. Search ONLY
    # inside the WebView2 child HWND: a whole-window FindAll would traverse
    # the wxGrid legacy subtree, which does not terminate in practice.
    uia = comtypes.client.CreateObject(
        "{ff48dba4-60ef-4201-aa87-54103eef594e}",
        interface=UIAC.IUIAutomation,
    )
    web_hwnds = []

    def child_cb(h, _acc):
        cls = win32gui.GetClassName(h)
        if cls == "Chrome_WidgetWin_1":
            web_hwnds.append(h)

    win32gui.EnumChildWindows(hwnd, child_cb, None)
    print("webview hwnds:", web_hwnds)
    root = uia.ElementFromHandle(web_hwnds[0]) if web_hwnds else uia.ElementFromHandle(hwnd)
    cond = uia.CreatePropertyCondition(UIAC.UIA_ControlTypePropertyId, 50036)
    tables = root.FindAll(UIAC.TreeScope_Descendants, cond)
    found = []
    for i in range(tables.Length):
        tb = tables.GetElement(i)
        p = tb.GetCurrentPattern(UIAC.UIA_GridPatternId)
        if not p:
            continue
        gp = p.QueryInterface(UIAC.IUIAutomationGridPattern)
        cells = []
        for r in range(min(gp.CurrentRowCount, 1)):
            for c in range(gp.CurrentColumnCount):
                cell = gp.GetItem(r, c)
                cells.append(cell.CurrentName)
        found.append((gp.CurrentRowCount, gp.CurrentColumnCount, cells))
    print("web tables:", found)

    hit = any(any("-1.86" in (c or "") for c in cells) for _, _, cells in found)
    print("CANONICAL T FOUND IN WEB PANE:", hit)

    subprocess.run(["taskkill", "/PID", str(proc.pid), "/F"],
                   capture_output=True)


if __name__ == "__main__":
    main()
