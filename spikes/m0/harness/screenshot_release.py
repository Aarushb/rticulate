# Copyright (c) 2026 Aarush Bhat
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Fresh release screenshots: main window after a t-test, then the console.

Launches the real exe with sleep.csv preloaded, runs the t-test dialog
via WM_COMMAND + a real Enter, screenshots the window, then jumps to
the console (Ctrl+3), types mean(df$extra) via WM_SETTEXT + Enter, and
screenshots again. SetProcessDPIAware + the topmost dance per the
visual-sweep notes.
"""
import ctypes
import os
import subprocess
import sys
import time
from ctypes import wintypes
from PIL import Image

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
FIXTURE = os.path.join(ROOT, "tests", "engine", "golden", "fixtures", "sleep.csv")
OUT = os.path.join(ROOT, "docs", "images")
u32 = ctypes.windll.user32
u32.SetProcessDPIAware()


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


def wait_window(pid, title, timeout):
    end = time.time() + timeout
    while time.time() < end:
        if find_window(pid, title):
            return True
        time.sleep(0.2)
    return False


def grab(hwnd, path):
    u32.SetForegroundWindow(hwnd)
    time.sleep(0.9)
    r = wintypes.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(r))
    w, h = r.right - r.left, r.bottom - r.top
    # PrintWindow with PW_RENDERFULLCONTENT renders the window itself,
    # so no desktop background, clipping, or z-order quirks.
    PW_RENDERFULLCONTENT = 3
    dc_screen = u32.GetWindowDC(hwnd)
    dc_mem = ctypes.windll.gdi32.CreateCompatibleDC(dc_screen)
    bmp = ctypes.windll.gdi32.CreateCompatibleBitmap(dc_screen, w, h)
    ctypes.windll.gdi32.SelectObject(dc_mem, bmp)
    u32.PrintWindow(hwnd, dc_mem, PW_RENDERFULLCONTENT)
    buf = ctypes.create_string_buffer(w * h * 4)
    bmi = _BITMAPINFO()
    bmi.bmiHeader.biSize = ctypes.sizeof(_BMIHEADER)
    bmi.bmiHeader.biWidth = w
    bmi.bmiHeader.biHeight = -h  # negative = top-down rows
    bmi.bmiHeader.biPlanes = 1
    bmi.bmiHeader.biBitCount = 32
    bmi.bmiHeader.biCompression = 0
    ctypes.windll.gdi32.GetDIBits(dc_mem, bmp, 0, h, buf, ctypes.byref(bmi), 0)
    img = Image.frombuffer("RGB", (w, h), buf.raw, "raw", "BGRX", 0, 1)
    img.save(path)
    print("saved", path, img.size)
    ctypes.windll.gdi32.DeleteObject(bmp)
    ctypes.windll.gdi32.DeleteDC(dc_mem)
    u32.ReleaseDC(hwnd, dc_screen)


class _BMIHEADER(ctypes.Structure):
    _fields_ = [("biSize", wintypes.DWORD), ("biWidth", wintypes.LONG),
                ("biHeight", wintypes.LONG), ("biPlanes", wintypes.WORD),
                ("biBitCount", wintypes.WORD), ("biCompression", wintypes.DWORD),
                ("biSizeImage", wintypes.DWORD), ("biXPelsPerMeter", wintypes.LONG),
                ("biYPelsPerMeter", wintypes.LONG), ("biClrUsed", wintypes.DWORD),
                ("biClrImportant", wintypes.DWORD)]


class _BITMAPINFO(ctypes.Structure):
    _fields_ = [("bmiHeader", _BMIHEADER)]


def key(vk, down):
    u32.keybd_event(vk, 0, 0 if down else 2, 0)


def press_enter():
    key(0x0D, True); time.sleep(0.05); key(0x0D, False)


def ctrl_digit(d_vk):
    key(0x11, True); time.sleep(0.05)
    key(d_vk, True); time.sleep(0.05)
    key(d_vk, False); time.sleep(0.05)
    key(0x11, False)


def find_edit(dialog_hwnd):
    edits = []
    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def cb(h, _l):
        b = ctypes.create_unicode_buffer(64)
        u32.GetClassNameW(h, b, 64)
        if b.value == "Edit":
            edits.append(h)
        return True
    u32.EnumChildWindows(dialog_hwnd, cb, 0)
    return edits


def focus_cross_thread(target_hwnd):
    tid_target = u32.GetWindowThreadProcessId(target_hwnd, None)
    tid_ours = u32.GetWindowThreadProcessId(u32.GetForegroundWindow(), None)
    if tid_ours != tid_target:
        u32.AttachThreadInput(tid_ours, tid_target, True)
    u32.SetFocus(target_hwnd)
    if tid_ours != tid_target:
        u32.AttachThreadInput(tid_ours, tid_target, False)


env = dict(os.environ, STA_OPEN=FIXTURE)
proc = subprocess.Popen(
    [os.path.join(ROOT, "target", "debug", "rticulate.exe")], env=env)
pid = proc.pid
try:
    assert wait_window(pid, "stataccess", 30), "main window never appeared"
    time.sleep(3)

    # 1. Run the t-test so the results pane has a real table.
    main_h = find_window(pid, "stataccess")
    u32.PostMessageW(main_h, 0x111, 3003, 0)  # ID_TTEST
    assert wait_window(pid, "Independent Samples T-Test", 5)
    time.sleep(0.4)
    press_enter()  # preselected combos -> runs
    time.sleep(1.5)
    assert not wait_window(pid, "Independent Samples T-Test", 2), "dialog stayed open"
    time.sleep(0.5)
    grab(main_h, os.path.join(OUT, "screenshot_main.png"))

    # 2. Console: Ctrl+3, mean(df$extra) via WM_SETTEXT + real Enter.
    ctrl_digit(0x33)
    time.sleep(0.5)
    console_input = find_edit(main_h)
    # The console input is the main window's focused editable child.
    class GUIINFO(ctypes.Structure):
        _fields_ = [("cbSize", wintypes.UINT), ("flags", wintypes.UINT),
                    ("hwndActive", wintypes.HWND), ("hwndFocus", wintypes.HWND),
                    ("hwndCapture", wintypes.HWND), ("hwndMenuOwner", wintypes.HWND),
                    ("hwndMoveSize", wintypes.HWND), ("hwndCaret", wintypes.HWND),
                    ("rcCaret", wintypes.RECT)]
    gi = GUIINFO()
    gi.cbSize = ctypes.sizeof(GUIINFO)
    tid = u32.GetWindowThreadProcessId(main_h, None)
    u32.GetGUIThreadInfo(tid, ctypes.byref(gi))
    focus_h = gi.hwndFocus
    assert focus_h, "no focused control after Ctrl+3"
    u32.SendMessageW(focus_h, 0x000C, 0, "mean(df$extra)")  # WM_SETTEXT
    time.sleep(0.2)
    press_enter()
    time.sleep(1.5)
    grab(main_h, os.path.join(OUT, "screenshot_console.png"))
    print("done")
finally:
    proc.kill()
    sys.stdout.flush()
