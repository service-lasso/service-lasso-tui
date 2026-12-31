"""Exclusive native private creation for marked, newly generated test roots."""
import ctypes
from ctypes import wintypes
import msvcrt
import os
from pathlib import Path


def create(root, path, contents=None):
    root, path = Path(root).resolve(strict=True), Path(path)
    if root != path.parent or (root / '.owned-private-root').read_bytes() != b'generated-private-root-v1':
        raise ValueError('generated root required')
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    sec = ctypes.WinDLL('advapi32', use_last_error=True)
    H = wintypes.HANDLE
    kernel.GetCurrentProcess.restype = H
    kernel.CloseHandle.argtypes = [H]
    kernel.LocalFree.argtypes = [ctypes.c_void_p]
    kernel.LocalFree.restype = ctypes.c_void_p
    sec.OpenProcessToken.argtypes = [H, wintypes.DWORD, ctypes.POINTER(H)]
    sec.GetTokenInformation.argtypes = [H, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD)]
    sec.ConvertSidToStringSidW.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_void_p)]
    sec.ConvertStringSecurityDescriptorToSecurityDescriptorW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, ctypes.POINTER(ctypes.c_void_p), ctypes.c_void_p]
    class Attributes(ctypes.Structure):
        _fields_ = [('size', wintypes.DWORD), ('descriptor', ctypes.c_void_p), ('inherit', wintypes.BOOL)]
    kernel.CreateDirectoryW.argtypes = [wintypes.LPCWSTR, ctypes.POINTER(Attributes)]
    kernel.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.POINTER(Attributes), wintypes.DWORD, wintypes.DWORD, H]
    kernel.CreateFileW.restype = H
    token, sid_text, descriptor = H(), ctypes.c_void_p(), ctypes.c_void_p()
    if not sec.OpenProcessToken(kernel.GetCurrentProcess(), 8, ctypes.byref(token)):
        raise ValueError('private token')
    try:
        size = wintypes.DWORD()
        sec.GetTokenInformation(token, 1, None, 0, ctypes.byref(size))
        if not 0 < size.value <= 65536:
            raise ValueError('private token')
        data = ctypes.create_string_buffer(size.value)
        if not sec.GetTokenInformation(token, 1, data, size, ctypes.byref(size)):
            raise ValueError('private token')
        sid = ctypes.cast(data, ctypes.POINTER(ctypes.c_void_p))[0]
        if not sid or not sec.ConvertSidToStringSidW(sid, ctypes.byref(sid_text)):
            raise ValueError('private token')
        sddl = f'O:{ctypes.wstring_at(sid_text)}D:P(A;;FA;;;SY)(A;;FA;;;OW)'
        if not sec.ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl, 1, ctypes.byref(descriptor), None):
            raise ValueError('private descriptor')
        attr = Attributes(ctypes.sizeof(Attributes), descriptor, False)
        if contents is None:
            if not kernel.CreateDirectoryW(str(path), ctypes.byref(attr)):
                raise ValueError('private directory create')
        else:
            handle = kernel.CreateFileW(str(path), 0x40000000, 0, ctypes.byref(attr), 1, 0x80, None)
            if not handle or handle == ctypes.c_void_p(-1).value:
                raise ValueError('private file create')
            fd = msvcrt.open_osfhandle(handle, os.O_WRONLY | os.O_BINARY)
            with os.fdopen(fd, 'wb') as f:
                f.write(contents)
    finally:
        if descriptor.value:
            kernel.LocalFree(descriptor)
        if sid_text.value:
            kernel.LocalFree(sid_text)
        kernel.CloseHandle(token)
