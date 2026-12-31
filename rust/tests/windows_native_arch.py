"""Strict native Windows host and image checks for generated test fixtures."""
import ctypes
from ctypes import wintypes
from pathlib import Path
import platform
import struct
import subprocess
import sys


def native(target):
    expected = {"x64": (0x8664, "amd64", "x86_64-pc-windows-msvc"),
                "arm64": (0xaa64, "arm64", "aarch64-pc-windows-msvc")}[target]
    if sys.platform != "win32" or struct.calcsize("P") != 8:
        raise ValueError("native Windows interpreter required")
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.GetCurrentProcess.restype = wintypes.HANDLE
    kernel.IsWow64Process2.argtypes = [wintypes.HANDLE, ctypes.POINTER(wintypes.USHORT), ctypes.POINTER(wintypes.USHORT)]
    kernel.IsWow64Process2.restype = wintypes.BOOL
    process, machine = wintypes.USHORT(), wintypes.USHORT()
    if not kernel.IsWow64Process2(kernel.GetCurrentProcess(), ctypes.byref(process), ctypes.byref(machine)):
        raise OSError("native machine unavailable")
    if process.value != 0 or machine.value != expected[0]:
        raise ValueError("emulated or wrong native host")
    host = subprocess.check_output(["rustc", "+stable", "-vV"], text=True, timeout=30)
    if f"host: {expected[2]}" not in host.splitlines():
        raise ValueError("native Rust host required")
    go_host = subprocess.check_output(["go", "env", "GOHOSTOS", "GOHOSTARCH"], text=True, timeout=30).splitlines()
    if go_host != ["windows", expected[1]]:
        raise ValueError("native Go host required")
    if platform.machine().lower() not in ({"amd64", "x86_64"} if target == "x64" else {"arm64", "aarch64"}):
        raise ValueError("native machine projection")
    return expected[1]


def image(path, target):
    raw = Path(path).read_bytes()
    if len(raw) < 64 or raw[:2] != b"MZ":
        raise ValueError("PE image required")
    offset = struct.unpack_from("<I", raw, 0x3c)[0]
    if offset > len(raw) - 6 or raw[offset:offset + 4] != b"PE\0\0":
        raise ValueError("PE header required")
    machine = struct.unpack_from("<H", raw, offset + 4)[0]
    if machine != {"x64": 0x8664, "arm64": 0xaa64}[target]:
        raise ValueError("native PE machine required")
