# Copyright (c) 2026 Aarush Bhat
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Step-by-step UIA descent into the wxDragon window, timing every hop.

The wholesale FindAll over wxGrid's MSAA proxy subtree did not return
within 300 s, which is itself a data point. This probe navigates the way a
screen reader actually does: root element, then TreeWalker hop by hop, with
each call timed and flushed, so the exact expensive step is identifiable.
"""

from __future__ import annotations

import sys
import time

import win32gui

import comtypes.client  # ensures comtypes initialisation
import comtypes.gen.UIAutomationClient as UIAC

uia = comtypes.client.CreateObject(
    "{ff48dba4-60ef-4201-aa87-54103eef594e}",
    interface=UIAC.IUIAutomation,
)
walker = uia.RawViewWalker


def step(label, fn, limit_s=30):
    t0 = time.perf_counter()
    try:
        value = fn()
    except Exception as exc:
        print(f"  {label}: ERROR after {time.perf_counter() - t0:.1f}s: {exc}", flush=True)
        return None
    dt = time.perf_counter() - t0
    print(f"  {label}: {dt*1000:.0f} ms"
          + (f"  LIMIT EXCEEDED" if dt > limit_s else ""), flush=True)
    return value


def info(el):
    try:
        ct = el.CurrentControlType
        name = (el.CurrentName or "")[:40]
        cls = (el.CurrentClassName or "")[:40]
        return f"[{ct}] {name!r} {cls!r}"
    except Exception as exc:
        return f"<err {exc}>"


def main() -> None:
    target = sys.argv[1]
    hwnds: list[int] = []

    def _enum(hwnd, _acc):
        t = win32gui.GetWindowText(hwnd)
        if t and target in t:
            hwnds.append(hwnd)

    win32gui.EnumWindows(_enum, None)
    hwnd = hwnds[0]
    print(f"hwnd={hwnd}", flush=True)

    root = step("ElementFromHandle", lambda: uia.ElementFromHandle(hwnd))
    if root is None:
        return
    print(f"  root: {info(root)}", flush=True)

    # Direct children (cheap scope).
    children = step("root children (FindAll Children scope)",
                    lambda: root.FindAll(UIAC.TreeScope_Children,
                                         uia.CreateTrueCondition()))
    if children is None:
        return
    print(f"  child count: {children.Length}", flush=True)
    for i in range(children.Length):
        print(f"    child[{i}]: {info(children.GetElement(i))}", flush=True)

    # Descent: walk pane by pane toward the grid, one RawView step at a time,
    # stopping when we hit anything Table-like or deeper than 6 levels.
    queue = [(children.GetElement(i), 1) for i in range(children.Length)]
    visited = 0
    while queue and visited < 60:
        el, depth = queue.pop(0)
        visited += 1
        desc = info(el)
        print(f"walk d{depth}: {desc}", flush=True)
        if el.CurrentControlType in (50036, 50037):
            print("  >>> reached a table element; probing its patterns", flush=True)
            probe_table(el)
            continue
        if depth >= 7:
            continue
        kids = step(f"  children of d{depth}",
                    lambda el=el: walk_children(el), limit_s=10)
        for k in (kids or []):
            queue.append((k, depth + 1))
        if visited > 60:
            break

    print("done", flush=True)


def walk_children(el):
    out = []
    kids = el.FindAll(2, uia.CreateTrueCondition())  # 2 = TreeScope_Child
    for i in range(kids.Length):
        out.append(kids.GetElement(i))
    return out


def probe_table(el):
    for pname, pid in [("Grid", UIAC.UIA_GridPatternId),
                       ("Table", UIAC.UIA_TablePatternId),
                       ("LegacyIAccessible", UIAC.UIA_LegacyIAccessiblePatternId)]:
        t0 = time.perf_counter()
        try:
            ptr = el.GetCurrentPattern(pid)
            dt = (time.perf_counter() - t0) * 1000
            print(f"    GetCurrentPattern({pname}): {'present' if ptr else 'absent'} ({dt:.0f} ms)",
                  flush=True)
            if ptr is None:
                continue
            iface = ptr.QueryInterface(getattr(UIAC, f"IUIAutomation{pname}Pattern"))
            if pname == "Grid":
                t0 = time.perf_counter()
                rows, cols = iface.CurrentRowCount, iface.CurrentColumnCount
                print(f"    Grid dims: {rows} x {cols} ({(time.perf_counter() - t0)*1000:.0f} ms)",
                      flush=True)
                t0 = time.perf_counter()
                cell = iface.GetItem(1, 1)
                print(f"    GetItem(1,1): {cell.CurrentName!r} ({(time.perf_counter() - t0)*1000:.0f} ms)",
                      flush=True)
        except Exception as exc:
            print(f"    {pname} error: {str(exc)[:120]}", flush=True)


if __name__ == "__main__":
    main()
