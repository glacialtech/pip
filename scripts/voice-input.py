import argparse
import ctypes
import json
import os
import sys
import time
from ctypes import wintypes

ALIASES = {"ctrl": 17, "control": 17, "commandorcontrol": 17, "cmdorctrl": 17,
           "shift": 16, "alt": 18, "option": 18, "space": 32, "enter": 13,
           "tab": 9, "escape": 27, "esc": 27}


def chord(value):
    keys = []
    for part in str(value).lower().split("+"):
        part = part.strip()
        if part in ALIASES:
            keys.append(ALIASES[part])
        elif len(part) == 1 and part.isalnum():
            keys.append(ord(part.upper()))
        elif part.startswith("f") and part[1:].isdigit() and 1 <= int(part[1:]) <= 24:
            keys.append(111 + int(part[1:]))
        else:
            raise ValueError("Unsupported voice shortcut: " + value)
    if not keys or all(key in (16, 17, 18) for key in keys):
        raise ValueError("A shortcut needs a letter, number, function key or Space")
    return keys


def emit(**event):
    print(json.dumps(event, ensure_ascii=True), flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bindings")
    parser.add_argument("--dictate", action="store_true")
    parser.add_argument("--foreground", action="store_true")
    args = parser.parse_args()
    if os.name != "nt":
        raise RuntimeError("Global voice shortcuts require Windows")
    user = ctypes.WinDLL("user32", use_last_error=True)
    user.GetForegroundWindow.restype = wintypes.HWND
    user.GetAsyncKeyState.argtypes = [ctypes.c_int]
    user.GetAsyncKeyState.restype = ctypes.c_short

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)

    def process_name(hwnd):
        pid = wintypes.DWORD()
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        handle = kernel.OpenProcess(0x1000, False, pid.value)
        if not handle:
            return ""
        try:
            size = wintypes.DWORD(1024)
            buf = ctypes.create_unicode_buffer(1024)
            if kernel.QueryFullProcessImageNameW(handle, 0, buf, ctypes.byref(size)):
                return os.path.basename(buf.value)
            return ""
        finally:
            kernel.CloseHandle(handle)

    def foreground():
        hwnd = user.GetForegroundWindow()
        title = ctypes.create_unicode_buffer(1024)
        user.GetWindowTextW(hwnd, title, 1024)
        return {"hwnd": int(hwnd or 0), "title": title.value, "process": process_name(hwnd)}

    if args.foreground:
        emit(**foreground())
        return
    if args.dictate:
        request = json.load(sys.stdin)
        expected = int(request.get("hwnd", 0))
        text = str(request.get("text", ""))[:12000]
        if not expected or int(user.GetForegroundWindow() or 0) != expected:
            raise RuntimeError("Focus changed. Your transcript was kept in Pip; select the original field and try again.")

        def is_secure(h):
            if not h: return False
            try:
                if user.SendMessageW(h, 0x00D2, 0, 0) != 0: return True
                if (user.GetWindowLongW(h, -16) & 0x0020) != 0: return True
            except Exception: pass
            return False

        class GUITHREADINFO(ctypes.Structure):
            _fields_ = [("cbSize", wintypes.DWORD), ("flags", wintypes.DWORD),
                        ("hwndActive", wintypes.HWND), ("hwndFocus", wintypes.HWND),
                        ("hwndCapture", wintypes.HWND), ("hwndMenuOwner", wintypes.HWND),
                        ("hwndMoveSize", wintypes.HWND), ("hwndCaret", wintypes.HWND),
                        ("rcCaret", wintypes.RECT)]
        gui = GUITHREADINFO()
        gui.cbSize = ctypes.sizeof(GUITHREADINFO)
        user.GetGUIThreadInfo.argtypes = [wintypes.DWORD, ctypes.POINTER(GUITHREADINFO)]
        user.GetGUIThreadInfo.restype = wintypes.BOOL
        if user.GetGUIThreadInfo(0, ctypes.byref(gui)):
            if is_secure(gui.hwndFocus):
                raise RuntimeError("Enter passwords, verification codes and payment details yourself.")
        if is_secure(expected):
            raise RuntimeError("Enter passwords, verification codes and payment details yourself.")

        class KEYBDINPUT(ctypes.Structure):
            _fields_ = [("wVk", wintypes.WORD), ("wScan", wintypes.WORD), ("dwFlags", wintypes.DWORD),
                        ("time", wintypes.DWORD), ("dwExtraInfo", ctypes.c_size_t)]
        class MOUSEINPUT(ctypes.Structure):
            _fields_ = [("dx", wintypes.LONG), ("dy", wintypes.LONG), ("mouseData", wintypes.DWORD),
                        ("dwFlags", wintypes.DWORD), ("time", wintypes.DWORD), ("dwExtraInfo", ctypes.c_size_t)]
        class HARDWAREINPUT(ctypes.Structure):
            _fields_ = [("uMsg", wintypes.DWORD), ("wParamL", wintypes.WORD), ("wParamH", wintypes.WORD)]
        class INPUTUNION(ctypes.Union):
            _fields_ = [("ki", KEYBDINPUT), ("mi", MOUSEINPUT), ("hi", HARDWAREINPUT)]
        class INPUT(ctypes.Structure):
            _anonymous_ = ("data",)
            _fields_ = [("type", wintypes.DWORD), ("data", INPUTUNION)]
        user.SendInput.argtypes = [wintypes.UINT, ctypes.POINTER(INPUT), ctypes.c_int]
        user.SendInput.restype = wintypes.UINT
        raw = text.encode("utf-16-le")
        for offset in range(0, len(raw), 2):
            unit = int.from_bytes(raw[offset:offset + 2], "little")
            pair = (INPUT * 2)()
            for index, flags in enumerate((0x0004, 0x0006)):
                pair[index].type = 1
                pair[index].ki = KEYBDINPUT(0, unit, flags, 0, 0)
            if user.SendInput(2, pair, ctypes.sizeof(INPUT)) != 2:
                raise RuntimeError("This application did not accept dictation. Elevated apps may require matching privileges.")
        emit(ok=True, characters=len(text))
        return

    bindings = {name: chord(value) for name, value in json.loads(args.bindings or "{}").items() if value}
    held = {name: False for name in bindings}
    escaped, clicked = False, False
    user.GetDesktopWindow.restype = wintypes.HWND
    user.GetShellWindow.restype = wintypes.HWND
    desktop_hwnd = user.GetDesktopWindow()
    shell_hwnd = user.GetShellWindow()
    user.GetWindowLongW.argtypes = [wintypes.HWND, ctypes.c_int]
    user.GetWindowLongW.restype = ctypes.c_long
    user.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
    user.GetWindowRect.restype = wintypes.BOOL
    user.MonitorFromWindow.argtypes = [wintypes.HWND, wintypes.DWORD]
    user.MonitorFromWindow.restype = wintypes.HMONITOR
    user.IsWindowVisible.argtypes = [wintypes.HWND]
    user.IsWindowVisible.restype = wintypes.BOOL

    class MONITORINFO(ctypes.Structure):
        _fields_ = [("cbSize", wintypes.DWORD), ("rcMonitor", wintypes.RECT),
                    ("rcWork", wintypes.RECT), ("dwFlags", wintypes.DWORD)]

    user.GetMonitorInfoW.argtypes = [wintypes.HMONITOR, ctypes.POINTER(MONITORINFO)]
    user.GetMonitorInfoW.restype = wintypes.BOOL
    ignore_procs = {"explorer.exe", "pip.exe", "electron.exe", "searchhost.exe",
                    "startmenuexperiencehost.exe", "shellexperiencehost.exe", "lockapp.exe", "textinputhost.exe"}

    def is_fullscreen():
        hwnd = user.GetForegroundWindow()
        if not hwnd or hwnd == desktop_hwnd or hwnd == shell_hwnd or not user.IsWindowVisible(hwnd):
            return False, ""
        style = user.GetWindowLongW(hwnd, -16)
        if (style & 0x00C00000) != 0:
            return False, ""
        rect = wintypes.RECT()
        if not user.GetWindowRect(hwnd, ctypes.byref(rect)):
            return False, ""
        mon = user.MonitorFromWindow(hwnd, 2)
        if not mon:
            return False, ""
        info = MONITORINFO()
        info.cbSize = ctypes.sizeof(MONITORINFO)
        if not user.GetMonitorInfoW(mon, ctypes.byref(info)):
            return False, ""
        m, w = info.rcMonitor, info.rcWork
        if not (rect.left <= m.left and rect.top <= m.top and rect.right >= m.right and rect.bottom >= m.bottom):
            return False, ""
        if (style & 0x00040000) != 0 and m.bottom <= w.bottom:
            return False, ""
        proc = process_name(hwnd).lower()
        if proc in ignore_procs:
            return False, ""
        return True, proc

    last_fs, fs_tick = False, 0
    emit(phase="ready")
    while True:
        escape = user.GetAsyncKeyState(27) < 0
        if escape and not escaped:
            emit(phase="cancel", mode="all")
        escaped = escape
        for mode, keys in bindings.items():
            down = all(user.GetAsyncKeyState(key) < 0 for key in keys)
            if down and not held[mode]:
                emit(phase="start", mode=mode, **foreground())
            elif not down and held[mode]:
                emit(phase="end", mode=mode)
            held[mode] = down
        click = user.GetAsyncKeyState(1) < 0
        if click and not clicked:
            emit(phase="interaction")
        clicked = click
        fs_tick = (fs_tick + 1) % 30
        if fs_tick == 0:
            try:
                active_fs, proc = is_fullscreen()
                if active_fs != last_fs:
                    last_fs = active_fs
                    emit(phase="fullscreen", active=active_fs, process=proc)
            except Exception:
                pass
        time.sleep(0.035)


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        emit(phase="error", message=str(error))
        sys.exit(1)
