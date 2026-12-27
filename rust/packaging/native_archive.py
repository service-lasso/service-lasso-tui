"""Build an isolated native development candidate. No publishing authority."""
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tarfile
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[2]
NAME = "service-lasso-tui"
LIMIT = 64 * 1024 * 1024


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def identity(revision):
    require(re.fullmatch("[0-9a-f]{40}", revision), "invalid revision")
    return "0.1.0-dev." + revision[:12]


HOSTS = {"linux-amd64", "linux-arm64", "darwin-amd64", "darwin-arm64", "win32-amd64", "win32-arm64"}


def host():
    system = {"Linux": "linux", "Darwin": "darwin", "Windows": "win32"}.get(platform.system())
    arch = {"amd64": "amd64", "x86_64": "amd64", "aarch64": "arm64",
            "arm64": "arm64"}.get(platform.machine().lower())
    result = f"{system}-{arch}"
    require(result in HOSTS, "unsupported host")
    return result


def image(data, expected):
    require(expected in HOSTS and len(data) >= 64, "unsupported target")
    if expected.startswith("linux"):
        machine = 62 if expected == "linux-amd64" else 183
        require(data[:6] == b"\x7fELF\x02\x01"
                and int.from_bytes(data[18:20], "little") == machine
                and int.from_bytes(data[16:18], "little") in (2, 3), "ELF image")
    elif expected.startswith("darwin"):
        cpu = 0x1000007 if expected == "darwin-amd64" else 0x100000C
        require(data[:4] == b"\xcf\xfa\xed\xfe" and int.from_bytes(data[4:8], "little") == cpu
                and int.from_bytes(data[12:16], "little") == 2, "Mach-O image")
    else:
        machine = 0xAA64 if expected == "win32-arm64" else 0x8664
        at = int.from_bytes(data[60:64], "little")
        require(data[:2] == b"MZ" and 64 <= at <= len(data) - 26
                and data[at:at + 4] == b"PE\0\0"
                and int.from_bytes(data[at + 4:at + 6], "little") == machine
                and data[at + 24:at + 26] == b"\x0b\x02"
                and int.from_bytes(data[at + 22:at + 24], "little") & 0x2002 == 2,
                "PE image")


def windows_archive(binary):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as archive:
        entry = zipfile.ZipInfo(NAME + ".exe")
        entry.compress_type = zipfile.ZIP_DEFLATED
        entry.create_system = 3
        entry.external_attr = 0o100755 << 16
        archive.writestr(entry, binary)
    return out.getvalue()


def verify_windows(blob, archive_sha, binary_sha, expected="win32-amd64"):
    require(expected in {"win32-amd64", "win32-arm64"}, "Windows target")
    require(0 < len(blob) <= LIMIT and digest(blob) == archive_sha, "archive mismatch")
    with zipfile.ZipFile(io.BytesIO(blob)) as archive:
        require(archive.namelist() == [NAME + ".exe"], "zip inventory")
        entry = archive.infolist()[0]
        require(64 <= entry.file_size <= LIMIT and entry.compress_type == zipfile.ZIP_DEFLATED,
                "zip bounds")
        with archive.open(entry) as handle:
            binary = handle.read(LIMIT + 1)
    require(digest(binary) == binary_sha and windows_archive(binary) == blob, "zip mismatch")
    image(binary, expected)
    return binary


def archive(binary):
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.USTAR_FORMAT) as tar:
        item = tarfile.TarInfo(NAME)
        item.size = len(binary)
        item.mode = 0o755
        tar.addfile(item, io.BytesIO(binary))
    return gzip.compress(raw.getvalue(), mtime=0)


def verify(blob, archive_sha, binary_sha, expected="linux-amd64"):
    require(0 < len(blob) <= LIMIT and digest(blob) == archive_sha, "archive mismatch")
    with gzip.GzipFile(fileobj=io.BytesIO(blob)) as gz:
        payload = gz.read(LIMIT + 1)
    require(1024 < len(payload) <= LIMIT, "archive size")
    header = tarfile.TarInfo.frombuf(payload[:512], "utf-8", "strict")
    require(header.name == NAME and header.type == tarfile.REGTYPE
            and header.mode == 0o755 and 64 <= header.size <= len(payload) - 1536,
            "unexpected inventory")
    binary = payload[512:512 + header.size]
    require(digest(binary) == binary_sha, "binary mismatch")
    image(binary, expected)
    require(archive(binary) == blob, "noncanonical archive")
    return binary


def exercise(binary, version, revision):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / (NAME + (".exe" if os.name == "nt" else ""))
        path.write_bytes(binary)
        path.chmod(0o700)
        env = dict(PATH="", HOME=tmp, TERM="xterm-256color", LANG="C.UTF-8")
        if os.name == "nt":
            env["SystemRoot"] = os.environ["SystemRoot"]
        for args in [[], ["--rust"]]:
            output = subprocess.check_output([path, *args, "--version"], env=env, timeout=10)
            require(output == f"{version} {revision}\n".encode(), "identity mismatch")
            help_text = subprocess.check_output([path, *args, "--help"], env=env, timeout=10)
            require(b"service-lasso-tui" in help_text, "missing help")
        if platform.system() != "Linux":
            return
        for test in ["launch.py", "terminal.py"]:
            # Toolcache Python can need its shared library at interpreter
            # startup. Drop the loader path again before spawning the TUI.
            controller = env.copy()
            if "LD_LIBRARY_PATH" in os.environ:
                controller["LD_LIBRARY_PATH"] = os.environ["LD_LIBRARY_PATH"]
            entry = ("import os,runpy,sys; os.environ.pop('LD_LIBRARY_PATH',None); "
                     "sys.argv.pop(0); runpy.run_path(sys.argv[0],run_name='__main__')")
            subprocess.run([sys.executable, "-B", "-c", entry, ROOT / "rust/tests" / test, path],
                           env=controller, check=True, timeout=180, stdout=sys.stderr)


def clean_revision():
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()
    require(not git("status", "--porcelain", "--untracked-files=all"), "dirty source")
    return git("rev-parse", "HEAD")


def build(out, target, expected):
    require(host() == expected, "host mismatch")
    windows = expected.startswith("win32-")
    require(not out.exists() and not out.is_symlink() and not out.resolve().is_relative_to(ROOT) and not target.resolve().is_relative_to(ROOT),
            "fresh external output required")
    require(out.is_absolute() and target.is_absolute() and ".." not in out.parts
            and ".." not in target.parts, "external absolute paths required")
    revision = clean_revision()
    version = identity(revision)
    env = dict(os.environ, SERVICE_LASSO_TUI_BUILD_VERSION=version,
               SERVICE_LASSO_TUI_BUILD_REVISION=revision)
    subprocess.run(["cargo", "build", "--locked", "--release", "--manifest-path",
                    "rust/Cargo.toml", "--target-dir", target, "--bin", NAME + "-rs"],
                   check=True, cwd=ROOT, env=env, timeout=1200)
    binary = (target / "release" / (NAME + ("-rs.exe" if windows else "-rs"))).read_bytes()
    image(binary, expected)
    blob = windows_archive(binary) if windows else archive(binary)
    out.mkdir(mode=0o700)
    extension = "zip" if windows else "tar.gz"
    path = out / f"{NAME}-{version}-{expected}.{extension}"
    with path.open("xb") as handle:
        handle.write(blob)
    checks = (path.read_bytes(), digest(blob), digest(binary))
    checked = verify_windows(*checks, expected) if windows else verify(*checks, expected)
    for other in HOSTS - {expected}:
        try:
            image(checked, other)
        except ValueError:
            continue
        raise ValueError("wrong host accepted")
    exercise(checked, version, revision)
    require(clean_revision() == revision, "changed source")
    receipt = dict(classification="development-only", target=expected,
                   revision=revision, version=version, sha256=digest(blob),
                   binarySha256=digest(checked), path=str(path), members=[NAME + (".exe" if windows else "")])
    (out / "receipt.json").write_text(json.dumps(receipt) + "\n")
    print(json.dumps(receipt))


if __name__ == "__main__":
    build(Path(sys.argv[1]).absolute(), Path(sys.argv[2]).absolute(),
          sys.argv[3] if len(sys.argv) == 4 else "linux-amd64")
