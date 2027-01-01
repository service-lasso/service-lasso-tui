import os
from pathlib import Path
import unittest
from unittest.mock import patch
import build


class Host(unittest.TestCase):
    def test_real_host_when_builder_is_supplied(self):
        root=os.environ.get('RETENTION_BUILDER');target=os.environ.get('RETENTION_TARGET')
        if not root or not target:self.skipTest('pinned builder not supplied')
        module=build.builder_module(Path(root))
        build.native_host(module,target)
        wrong=next(item for item in build.TARGETS if item!=target)
        with self.assertRaises(ValueError):build.native_host(module,wrong)

    def test_exact_or_crlf_builder_materialization(self):
        import hashlib
        tracked=b'line one\nline two\n';pin=hashlib.sha256(tracked).hexdigest()
        with patch.object(build,'BUILDER_SCRIPT',pin):
            self.assertEqual(build.materialization(tracked,tracked),'exact')
            self.assertEqual(build.materialization(tracked,tracked.replace(b'\n',b'\r\n')),'crlf-only')
            with self.assertRaises(ValueError):build.materialization(tracked,b'changed')
            with self.assertRaises(ValueError):build.materialization(b'changed',b'changed')

    def test_macos_sysctl_result_and_errors(self):
        import ctypes
        import errno
        class Call:
            def __init__(self, result, value=0): self.result=result; self.value=value
            def __call__(self, name, value, size, new, new_size):
                ctypes.cast(value,ctypes.POINTER(ctypes.c_int)).contents.value=self.value
                return self.result
        class Library:
            def __init__(self, result, value=0): self.sysctlbyname=Call(result,value)
        with patch.object(ctypes,'CDLL',return_value=Library(0,0)):
            self.assertTrue(build.mac_native())
        with patch.object(ctypes,'CDLL',return_value=Library(0,1)):
            self.assertFalse(build.mac_native())
        with patch.object(ctypes,'CDLL',return_value=Library(-1)), patch.object(ctypes,'get_errno',return_value=errno.ENOENT):
            self.assertTrue(build.mac_native())
        with patch.object(ctypes,'CDLL',return_value=Library(-1)), patch.object(ctypes,'get_errno',return_value=errno.EPERM):
            self.assertFalse(build.mac_native())

    def test_macos_native_status_must_be_observed(self):
        class Module:
            def host(self):return 'darwin-arm64'
        with patch.object(build,'mac_native',return_value=True):build.native_host(Module(),'darwin-arm64')
        with patch.object(build,'mac_native',return_value=False):
            with self.assertRaises(ValueError):build.native_host(Module(),'darwin-arm64')


if __name__=='__main__':unittest.main()
