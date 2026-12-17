# Copyright (c) 2026 Aarush Bhat
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Drive descriptives + t-test: refusal keeps the dialog open, success closes."""
import ctypes, os, subprocess, sys, time
from ctypes import wintypes

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
FIXTURE = os.path.join(ROOT, "tests", "engine", "golden", "fixtures", "sleep.csv")
u32 = ctypes.windll.user32

def tops_for(pid):
    out = []
    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def cb(hwnd, _l):
        p = wintypes.DWORD()
        u32.GetWindowThreadProcessId(hwnd, ctypes.byref(p))
        if p.value == pid and u32.IsWindowVisible(hwnd):
            b = ctypes.create_unicode_buffer(256)
            u32.GetWindowTextW(hwnd, b, 256)
            out.append(b.value)
        return True
    u32.EnumWindows(cb, 0)
    return out

def find_window(pid, title):
    hit = []
    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def cb(hwnd, _l):
        p = wintypes.DWORD()
        u32.GetWindowThreadProcessId(hwnd, ctypes.byref(p))
        if p.value == pid and u32.IsWindowVisible(hwnd):
            b = ctypes.create_unicode_buffer(256)
            u32.GetWindowTextW(hwnd, b, 256)
            if b.value == title:
                hit.append(hwnd)
                return False
        return True
    u32.EnumWindows(cb, 0)
    return hit[0] if hit else None

def wait(pid, title, timeout):
    end = time.time() + timeout
    while time.time() < end:
        if find_window(pid, title):
            return True
        time.sleep(0.2)
    return False

def key(vk, down):
    u32.keybd_event(vk, 0, 0 if down else 2, 0)

def press_enter():
    key(0x0D, True); time.sleep(0.05); key(0x0D, False)

def statics(dialog_hwnd):
    out = []
    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def cb(h, _l):
        b = ctypes.create_unicode_buffer(64)
        u32.GetClassNameW(h, b, 64)
        if b.value in ("Static", "wxWindowClassNR"):
            buf = ctypes.create_unicode_buffer(256)
            u32.SendMessageW(h, 0x000D, 256, buf)
            if buf.value:
                out.append(buf.value)
        return True
    u32.EnumChildWindows(dialog_hwnd, cb, 0)
    return out

def open_menu_dialog(pid, menu_id, title):
    u32.PostMessageW(find_window(pid, "stataccess"), 0x111, menu_id, 0)
    ok = wait(pid, title, 5)
    time.sleep(0.4)
    return ok, find_window(pid, title)

env = dict(os.environ, STA_OPEN=FIXTURE)
proc = subprocess.Popen([os.path.join(ROOT, "target", "debug", "stataccess.exe")],
                        env=env, stderr=subprocess.PIPE)
pid = proc.pid
ok_all = True
try:
    assert wait(pid, "stataccess", 30)
    time.sleep(3)

    # Descriptives opens with nothing checked -> Enter must refuse and stay.
    opened, d = open_menu_dialog(pid, 3018, "Descriptives")
    assert opened, "descriptives did not open"
    press_enter()
    time.sleep(0.8)
    still = find_window(pid, "Descriptives") is not None
    texts = statics(d)
    hint = any("Check at least one variable" in t for t in texts)
    print("desc refusal: dialog open =", still, "| hint set =", hint)
    ok_all &= still and hint

    # Check the first checkbox (space) and run again -> closes.
    checks = []
    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def cb(h, _l):
        b = ctypes.create_unicode_buffer(64)
        u32.GetClassNameW(h, b, 64)
        if "CheckList" in b.value or b.value == "ListBox":
            checks.append(h)
        return True
    u32.EnumChildWindows(d, cb, 0)
    if checks:
        tid_target = u32.GetWindowThreadProcessId(checks[0], None)
        tid_ours = u32.GetWindowThreadProcessId(u32.GetForegroundWindow(), None)
        u32.AttachThreadInput(tid_ours, tid_target, True)
        u32.SetFocus(checks[0])
        u32.AttachThreadInput(tid_ours, tid_target, False)
        time.sleep(0.3)
        key(0x20, True); time.sleep(0.05); key(0x20, False)  # space on checklist
        time.sleep(0.3)
    press_enter()
    time.sleep(1.2)
    gone = find_window(pid, "Descriptives") is None
    texts2 = statics(find_window(pid, "Descriptives") or d)
    print("desc success after check: dialog closed =", gone,
          "| hint still:", any("Check at least" in t for t in texts2),
          "| checklist found:", len(checks))
    ok_all &= gone

    # t-test with preselected combos -> Enter runs and closes (regression).
    opened, d = open_menu_dialog(pid, 3003, "Independent Samples T-Test")
    assert opened, "t-test did not open"
    press_enter()
    time.sleep(1.2)
    gone = find_window(pid, "Independent Samples T-Test") is None
    print("ttest normal run: dialog closed =", gone)
    ok_all &= gone

    print("ALL PASS:", ok_all)
finally:
    proc.kill()
    sys.stdout.flush()
