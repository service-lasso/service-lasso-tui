"""PE header and canonical ZIP negative controls, never execution evidence."""
import unittest
from native_archive import digest, verify_windows, windows_archive


def candidate(machine, flags=2):
    header = bytearray(200)
    header[:2] = b"MZ"
    header[60:64] = (128).to_bytes(4, "little")
    header[128:132] = b"PE\0\0"
    header[132:134] = machine.to_bytes(2, "little")
    header[150:152] = flags.to_bytes(2, "little")
    header[152:154] = b"\x0b\x02"
    return bytes(header)


class Windows(unittest.TestCase):
    def test_distinct_targets(self):
        for arch, machine in (("amd64", 0x8664), ("arm64", 0xAA64)):
            data = candidate(machine)
            blob = windows_archive(data)
            target = "win32-" + arch
            self.assertEqual(verify_windows(blob, digest(blob), digest(data), target), data)
            for other in {"win32-arm64", "win32-amd64", "linux-arm64"} - {target}:
                with self.assertRaises(ValueError):
                    verify_windows(blob, digest(blob), digest(data), other)
            for broken in (candidate(machine, 0x2002), candidate(0), data[:153]):
                bad = windows_archive(broken)
                with self.assertRaises(ValueError):
                    verify_windows(bad, digest(bad), digest(broken), target)
            with self.assertRaises(ValueError):
                verify_windows(blob+b"x", digest(blob+b"x"), digest(data), target)


if __name__ == "__main__":
    unittest.main()
