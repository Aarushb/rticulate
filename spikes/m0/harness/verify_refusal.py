# Copyright (c) 2026 Aarush Bhat
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Full verification matrix for dialog refusal/success/escape behavior.

A: plain Enter with empty mappings -> refusal hint set, dialog STAYS open
B: Ctrl+Enter with empty mappings  -> dialog STAYS open
C: valid mappings + Ctrl+Enter     -> dialog CLOSES (success)
D: Escape                          -> dialog CLOSES
Focus is set with AttachThreadInput so SetFocus works across threads.
"""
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

def child_by_class(hwnd, cls):
    kids = []
    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def cb(h, _l):
        b = ctypes.create_unicode_buffer(64)
        u32.GetClassNameW(h, b, 64)
        if b.value == cls:
            kids.append(h)
        return True
    u32.EnumChildWindows(hwnd, cb, 0)
    return kids

def wait(pid, title, timeout):
    end = time.time() + timeout
    while time.time() < end:
        if find_window(pid, title):
            return True
        time.sleep(0.2)
    return False

def key(vk, down):
    u32.keybd_event(vk, 0, 0 if down else 2, 0)

def press(ctrl=False, esc=False, enter=False):
    mods = ([0x11] if ctrl else []) + ([0x1B] if esc else [])
    for m in mods:
        key(m, True)
    time.sleep(0.05)
    if enter:
        key(0x0D, True); time.sleep(0.05); key(0x0D, False)
    if esc:
        pass  # esc released below via mods
    for m in mods:
        key(m, False)
    time.sleep(0.05)

def set_focus_cross_thread(target_hwnd):
    tid_target = u32.GetWindowThreadProcessId(target_hwnd, None)
    tid_ours = u32.GetWindowThreadProcessId(u32.GetForegroundWindow(), None)
    if tid_ours != tid_target:
        u32.AttachThreadInput(tid_ours, tid_target, True)
    u32.SetFocus(target_hwnd)
    if tid_ours != tid_target:
        u32.AttachThreadInput(tid_ours, tid_target, False)

def hint_text(rec_h):
    out = []
    for s in child_by_class(rec_h, "Static"):
        b = ctypes.create_unicode_buffer(256)
        u32.SendMessageW(s, 0x000D, 256, b)
        out.append(b.value)
    return out

def open_dialog(pid):
    u32.PostMessageW(find_window(pid, "stataccess"), 0x111, 3020, 0)
    assert wait(pid, "Recode into Values", 5), "dialog did not open"
    rec_h = find_window(pid, "Recode into Values")
    time.sleep(0.4)
    return rec_h

env = dict(os.environ, STA_OPEN=FIXTURE)
proc = subprocess.Popen([os.path.join(ROOT, "target", "debug", "rticulate.exe")],
                        env=env, stderr=subprocess.PIPE)
pid = proc.pid
ok_all = True
try:
    assert wait(pid, "stataccess", 30), "main window never appeared"
    time.sleep(3)
    rec_h = open_dialog(pid)
    edits = child_by_class(rec_h, "Edit")
    map_edit = edits[1]
    u32.SendMessageW(map_edit, 0x000C, 0, 0)  # clear

    set_focus_cross_thread(map_edit)
    time.sleep(0.3)
    press(enter=True)
    time.sleep(0.8)
    still = find_window(pid, "Recode into Values") is not None
    hint = any("No value mappings found" in t for t in hint_text(rec_h))
    print("A plain Enter refusal: dialog open =", still, "| hint set =", hint)
    ok_all &= still and hint

    press(ctrl=True, enter=True)
    time.sleep(0.8)
    still = find_window(pid, "Recode into Values") is not None
    print("B ctrl+enter refusal: dialog open =", still)
    ok_all &= still

    # C: valid mappings, Ctrl+Enter -> success closes
    u32.SendMessageW(map_edit, 0x000C, 0, '1 = "a"\r\n2 = "b"')
    time.sleep(0.2)
    press(ctrl=True, enter=True)
    time.sleep(1.2)
    gone = find_window(pid, "Recode into Values") is None
    print("C ctrl+enter success: dialog closed =", gone)
    ok_all &= gone

    # D: escape closes
    rec_h = open_dialog(pid)
    u32.SetForegroundWindow(rec_h)
    time.sleep(0.3)
    press(esc=True)
    time.sleep(0.8)
    gone = find_window(pid, "Recode into Values") is None
    print("D escape closes:", gone)
    ok_all &= gone
    print("ALL PASS:", ok_all)
finally:
    proc.kill()
    err = proc.stderr.read().decode(errors="replace")
    for line in err.splitlines():
        if "DIAG" in line:
            print("stderr:", line)
    sys.stdout.flush()
