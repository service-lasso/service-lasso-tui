"""Reject changed or extra archive members before any execution."""
import gzip
import sys
import unittest
from pathlib import Path

from native_archive import archive, digest, identity, verify


class Inventory(unittest.TestCase):
    def test_closed_inventory(self):
        binary = Path(sys.executable).read_bytes()
        blob = archive(binary)
        pin = digest(binary)
        self.assertEqual(verify(blob, digest(blob), pin), binary)
        for a, b in [(digest(blob), "0" * 64), ("0" * 64, pin)]:
            with self.assertRaises(ValueError):
                verify(blob, a, b)
        raw = gzip.decompress(blob)
        marker = 512 + ((len(binary) + 511) // 512) * 512
        for altered in [blob + bytes(10), gzip.compress(raw[:marker] + raw, mtime=0),
                        gzip.compress(raw[:marker], mtime=0), archive(b"x" * 128)]:
            with self.assertRaises(ValueError):
                verify(altered, digest(altered), pin)
        with self.assertRaises(ValueError):
            identity("not-a-commit")


if __name__ == "__main__":
    unittest.main()
