"""PE admission controls; these do not constitute native host evidence."""
import struct
import tempfile
import unittest
from pathlib import Path
from windows_native_arch import image


class Image(unittest.TestCase):
    def test_exact_machine_and_bounds(self):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / 'fixture'
            raw = bytearray(128)
            raw[:2] = b'MZ'
            struct.pack_into('<I', raw, 0x3c, 64)
            raw[64:68] = b'PE\0\0'
            struct.pack_into('<H', raw, 68, 0xaa64)
            path.write_bytes(raw)
            image(path, 'arm64')
            with self.assertRaises(ValueError):
                image(path, 'x64')
            struct.pack_into('<I', raw, 0x3c, 0xffffffff)
            path.write_bytes(raw)
            with self.assertRaises(ValueError):
                image(path, 'arm64')


if __name__ == '__main__':
    unittest.main()
