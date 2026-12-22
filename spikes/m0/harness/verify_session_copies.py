"""End-to-end proof of the session-copy model.

Launches the app on a copy of the fixture in a temp folder (never the
fixtures themselves), runs a compute transform, and asserts:

1. the ORIGINAL file on disk is byte-identical to before the transform
   (transforms mutate the session copy, not the user's file);
2. after Ctrl+S, the original contains the computed column.
"""
import ctypes
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import time
from ctypes import wintypes

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
u32 = ctypes.windll.user32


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


def set_focus_cross_thread(target_hwnd):
    tid_target = u32.GetWindowThreadProcessId(target_hwnd, None)
    tid_ours = u32.GetWindowThreadProcessId(u32.GetForegroundWindow(), None)
    if tid_ours != tid_target:
        u32.AttachThreadInput(tid_ours, tid_target, True)
    u32.SetFocus(target_hwnd)
    if tid_ours != tid_target:
        u32.AttachThreadInput(tid_ours, tid_target, False)


def key(vk, down):
    u32.keybd_event(vk, 0, 0 if down else 2, 0)


def press_enter():
    key(0x0D, True); time.sleep(0.05); key(0x0D, False)


def press_ctrl_s():
    key(0x11, True); time.sleep(0.05)
    key(0x53, True); time.sleep(0.05)
    key(0x53, False); time.sleep(0.05)
    key(0x11, False)


def sha(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


workdir = tempfile.mkdtemp(prefix="rticulate-save-test-")
original = os.path.join(workdir, "sleep.csv")
shutil.copyfile(
    os.path.join(ROOT, "tests", "engine", "golden", "fixtures", "sleep.csv"),
    original)

env = dict(os.environ, STA_OPEN=original)
proc = subprocess.Popen(
    [os.path.join(ROOT, "target", "debug", "rticulate.exe")], env=env)
pid = proc.pid
ok_all = True
try:
    assert wait_window(pid, "RTiculate", 30), "main window never appeared"
    time.sleep(3)
    before = sha(original)

    # Run compute: delta = abs(extra)
    main_h = find_window(pid, "RTiculate")
    u32.PostMessageW(main_h, 0x111, 3008, 0)  # ID_COMPUTE
    assert wait_window(pid, "Compute Variable", 5), "compute dialog did not open"
    d = find_window(pid, "Compute Variable")
    time.sleep(0.4)
    edits = child_by_class(d, "Edit")
    u32.SendMessageW(edits[0], 0x000C, 0, "delta")   # name
    set_focus_cross_thread(edits[1])                 # expression
    time.sleep(0.2)
    u32.SendMessageW(edits[1], 0x000C, 0, "abs(extra)")
    time.sleep(0.2)
    press_enter()
    time.sleep(2.0)
    after_transform = sha(original)
    print("original untouched after transform:", after_transform == before)
    ok_all &= after_transform == before

    # Ctrl+S: the session copy goes back into the original file.
    u32.SetForegroundWindow(main_h)
    time.sleep(0.3)
    press_ctrl_s()
    time.sleep(2.5)
    after_save = sha(original)
    print("original updated after Ctrl+S:", after_save != before)
    ok_all &= after_save != before
    with open(original, "rb") as f:
        content = f.read().decode(errors="replace")
    print("original contains delta column:", "delta" in content)
    ok_all &= "delta" in content
    print("ALL PASS:", ok_all)
finally:
    proc.kill()
    time.sleep(0.3)
    shutil.rmtree(workdir, ignore_errors=True)
    sys.stdout.flush()
