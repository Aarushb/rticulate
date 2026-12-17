# Copyright (c) 2026 Aarush Bhat
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""M0 UIA probe harness.

Connects to a running prototype window over UI Automation (what NVDA and
Narrator consume) and records, as JSON:

- the control tree (type, name, automation id, class, framework,
  keyboard-focusable, key patterns),
- for the main data grid: Grid pattern row/column counts, whether
  GetItem works, what the item announces, and whether Table pattern
  headers (GetColumnHeaders/GetRowHeaders) are exposed,
- for the embedded web results pane: whether the HTML tables surface as
  UIA Table/Grid elements with header relationships and what a cell
  announces,
- process memory.

Usage:
  python uia_probe.py --title "stataccess M0 prototype (PySide6)" --out findings-pyside6.json

This is the automated half of the bake-off. What it cannot check, the
manual NVDA/Narrator walk does (browse-mode announcements and their
wording are reader-side behavior).
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import time

import psutil
from pywinauto import Application, Desktop

# UIA control type ids (stable, documented).
CONTROL_TYPES = {
    50000: "Button", 50001: "Calendar", 50002: "CheckBox", 50003: "ComboBox",
    50004: "Edit", 50005: "Hyperlink", 50006: "Image", 50007: "ListItem",
    50008: "List", 50009: "Menu", 50010: "MenuBar", 50011: "MenuItem",
    50012: "ProgressBar", 50013: "RadioButton", 50014: "ScrollBar",
    50015: "Slider", 50016: "Spinner", 50017: "StatusBar", 50018: "Tab",
    50019: "TabItem", 50020: "Text", 50022: "ToolBar", 50025: "Custom",
    50026: "Group", 50028: "DataItem", 50029: "Document", 50032: "Window",
    50033: "Pane", 50034: "Header", 50035: "HeaderItem", 50036: "Table",
    50037: "DataGrid",
}

PATTERNS_OF_INTEREST = ["Invoke", "Value", "Selection", "SelectionItem",
                        "Grid", "GridItem", "Table", "TableItem", "Toggle",
                        "Text", "RangeValue", "ExpandCollapse"]


def fmt_elem(info) -> dict:
    out: dict = {"type": "?", "name": "", "auto_id": "", "class": "",
                 "framework": "", "focusable": None, "patterns": []}
    for attr, key in [("control_type", "type"), ("name", "name"),
                      ("automation_id", "auto_id"), ("class_name", "class"),
                      ("framework_id", "framework")]:
        try:
            val = getattr(info, attr)
            out[key] = (CONTROL_TYPES.get(val, str(val)) if attr == "control_type"
                        else (val or ""))[:80]
        except Exception:
            pass
    try:
        out["focusable"] = bool(info.keyboard_focusable)
    except Exception:
        pass
    for p in PATTERNS_OF_INTEREST:
        if has_pattern(info, p):
            out["patterns"].append(p)
    return out


def has_pattern(info, pattern_name: str) -> bool:
    try:
        from pywinauto.uia_defines import pattern_ids
        pid = pattern_ids[pattern_name.lower()]
        return info._element.GetCurrentPattern(pid) is not None
    except Exception:
        try:
            pid = pattern_ids[pattern_name]
            return info._element.GetCurrentPattern(pid) is not None
        except Exception:
            return False


def walk(elem_info, depth=0, max_depth=8, out=None, budget=None):
    if out is None:
        out = []
    if budget is None:
        budget = {"n": 0}
    if depth > max_depth or budget["n"] > 4000:
        return out
    budget["n"] += 1
    try:
        out.append({"depth": depth, **fmt_elem(elem_info)})
    except Exception:
        out.append({"depth": depth, "type": "unreadable"})
    try:
        for child in elem_info.iter_children():
            walk(child, depth + 1, max_depth, out, budget)
    except Exception:
        pass
    return out


def get_pattern(grid, name):
    from pywinauto.uia_defines import get_elem_interface
    return get_elem_interface(grid.element, name[0].upper() + name[1:])


def find_grid_pattern(window):
    """Find the main data grid element and interrogate Grid/Table patterns."""
    findings = {"found": False}
    candidates = []

    scan_budget = {"n": 0}

    def scan(info, depth=0):
        if depth > 10 or scan_budget["n"] > 1500:
            return
        scan_budget["n"] += 1
        try:
            if info.control_type in ("DataGrid", "Table"):
                candidates.append(info)
        except Exception:
            pass
        for c in info.iter_children():
            scan(c, depth + 1)
    findings["grid_scan_nodes"] = 1500

    scan(window.element_info)
    if not candidates:
        return findings

    named = [c for c in candidates if "datagrid" in (c.automation_id or "").lower()]
    grid = named[0] if named else max(candidates, key=lambda i: area(i))
    findings["found"] = True
    findings["control_type"] = CONTROL_TYPES.get(
        grid.control_type, str(grid.control_type))
    findings["class"] = grid.class_name

    try:
        gp = get_pattern(grid, "grid")
        findings["grid_pattern"] = {
            "row_count": gp.CurrentRowCount,
            "column_count": gp.CurrentColumnCount,
            "item_1_1_name": gp.GetItem(1, 1).CurrentName,
            "item_50000_2_name": gp.GetItem(50000, 2).CurrentName
            if gp.CurrentRowCount > 50000 else None,
        }
    except Exception as exc:
        findings["grid_pattern"] = {"error": str(exc)}

    try:
        tp = get_pattern(grid, "table")
        cols = tp.GetCurrentColumnHeaders()
        rows = tp.GetCurrentRowHeaders()
        findings["table_pattern"] = {
            "column_header_count": cols.Length if cols else 0,
            "column_headers": [cols.GetElement(i).CurrentName for i in range(min(cols.Length if cols else 0, 10))],
            "row_header_count": rows.Length if rows else 0,
        }
    except Exception as exc:
        findings["table_pattern"] = {"error": str(exc)}

    try:
        vp = get_pattern(grid, "value")
        findings["value_pattern"] = {"value": (vp.CurrentValue or "")[:80]}
    except Exception as exc:
        findings["value_pattern"] = {"error": str(exc)}

    try:
        child_types = {}
        for k in grid.iter_children():
            child_types[k.control_type] = child_types.get(k.control_type, 0) + 1
        findings["child_element_summary"] = dict(sorted(
            child_types.items(), key=lambda kv: -kv[1])[:6])
    except Exception as exc:
        findings["child_element_summary"] = {"error": str(exc)}
    return findings


def area(info) -> int:
    try:
        r = info.rectangle
        return max(0, r.width()) * max(0, r.height())
    except Exception:
        return 0


def find_web_tables(window):
    """Enumerate tables inside the embedded web view, with header semantics."""
    findings = {"web_doc_found": False, "tables": []}

    def scan(info, depth=0):
        if depth > 18:
            return
        try:
            if info.control_type == "Document":
                findings["web_doc_found"] = True
                findings["doc_name"] = (info.name or "")[:80]
                collect_tables(info, depth)
        except Exception:
            pass
        try:
            for c in info.iter_children():
                scan(c, depth + 1)
        except Exception:
            pass

    def collect_tables(info, depth):
        try:
            for c in info.iter_children():
                if c.control_type == "Table":
                    entry: dict = {"found": True}
                    try:
                        tp = get_pattern(c, "table")
                        cols = tp.GetCurrentColumnHeaders()
                        entry["column_header_count"] = cols.Length if cols else 0
                        entry["column_headers"] = [cols.GetElement(i).CurrentName for i in range(min(cols.Length if cols else 0, 6))]
                    except Exception as exc:
                        entry["table_pattern_error"] = str(exc)
                    try:
                        gp = get_pattern(c, "grid")
                        entry["grid_rows"] = gp.CurrentRowCount
                        entry["grid_cols"] = gp.CurrentColumnCount
                        if gp.CurrentRowCount > 1 and gp.CurrentColumnCount > 1:
                            entry["cell_1_1_name"] = gp.GetItem(1, 1).CurrentName
                    except Exception as exc:
                        entry["grid_pattern_error"] = str(exc)
                    findings["tables"].append(entry)
                else:
                    collect_tables(c, depth + 1)
        except Exception:
            pass

    scan(window.element_info)
    return findings


def memory_of(pid: int) -> dict:
    p = psutil.Process(pid)
    m = p.memory_info()
    return {"rss_mb": round(m.rss / 1e6, 1), "vms_mb": round(m.vms / 1e6, 1)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--title", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--press", default=None,
                    help="optional keystrokes sent to the window before probing, e.g. ^+a")
    args = ap.parse_args()

    import win32gui
    import win32con

    hwnds: list[int] = []

    def _enum(hwnd, _acc):
        t = win32gui.GetWindowText(hwnd)
        if t and args.title in t:
            hwnds.append(hwnd)

    win32gui.EnumWindows(_enum, None)
    if not hwnds:
        sys.exit(f"no window found containing title {args.title!r}")
    hwnd = hwnds[0]
    if win32gui.IsIconic(hwnd):
        win32gui.ShowWindow(hwnd, win32con.SW_RESTORE)
        time.sleep(0.5)
    try:
        win32gui.SetForegroundWindow(hwnd)
    except Exception:
        pass

    app = Application(backend="uia").connect(handle=hwnd, timeout=15)
    win = app.window(handle=hwnd)
    win.wait("visible ready", timeout=30)
    win.set_focus()
    if args.press:
        win.type_keys(args.press, pause=0.05)
        time.sleep(1.5)

    findings: dict = {"title": args.title, "captured_at": time.strftime("%Y-%m-%d %H:%M:%S")}

    t0 = time.perf_counter()
    print(f"phase: tree walk (budget {4000})...", flush=True)
    findings["tree"] = walk(win.element_info)
    findings["tree_walk_s"] = round(time.perf_counter() - t0, 2)
    findings["tree_node_count"] = len(findings["tree"])
    print(f"phase: tree walk done in {findings['tree_walk_s']}s "
          f"({findings['tree_node_count']} nodes)", flush=True)

    t0 = time.perf_counter()
    print("phase: grid pattern probe...", flush=True)
    findings["grid"] = find_grid_pattern(win)
    findings["grid_probe_s"] = round(time.perf_counter() - t0, 2)
    print(f"phase: grid probe done in {findings['grid_probe_s']}s "
          f"(found={findings['grid'].get('found')})", flush=True)

    t0 = time.perf_counter()
    print("phase: web table probe...", flush=True)
    findings["web_tables"] = find_web_tables(win)
    findings["web_probe_s"] = round(time.perf_counter() - t0, 2)
    print(f"phase: web probe done in {findings['web_probe_s']}s "
          f"(tables={len(findings['web_tables'].get('tables', []))})", flush=True)

    try:
        findings["memory"] = memory_of(win.process_id())
    except Exception as exc:
        findings["memory"] = {"error": str(exc)}

    with open(args.out, "w", encoding="utf-8") as fh:
        json.dump(findings, fh, indent=1, ensure_ascii=False, default=str)
    print(f"wrote {args.out}: {findings['tree_node_count']} nodes, "
          f"grid_found={findings['grid'].get('found')}, "
          f"web_doc={findings['web_tables'].get('web_doc_found')}, "
          f"web_tables={len(findings['web_tables'].get('tables', []))}")


if __name__ == "__main__":
    main()
