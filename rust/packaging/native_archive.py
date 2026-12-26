"""Build an isolated Linux x64 development candidate. No publishing authority."""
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


def archive(binary):
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.USTAR_FORMAT) as tar:
        item = tarfile.TarInfo(NAME)
        item.size = len(binary)
        item.mode = 0o755
        tar.addfile(item, io.BytesIO(binary))
    return gzip.compress(raw.getvalue(), mtime=0)


def verify(blob, archive_sha, binary_sha):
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
    require(binary[:6] == b"\x7fELF\x02\x01" and binary[18:20] == b"\x3e\0"
            and int.from_bytes(binary[16:18], "little") in (2, 3), "native image")
    require(archive(binary) == blob, "noncanonical archive")
    return binary


def exercise(binary, version, revision):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / NAME
        path.write_bytes(binary)
        path.chmod(0o700)
        env = dict(PATH="", HOME=tmp, TERM="xterm-256color", LANG="C.UTF-8")
        for args in [[], ["--rust"]]:
            output = subprocess.check_output([path, *args, "--version"], env=env, timeout=10)
            require(output == f"{version} {revision}\n".encode(), "identity mismatch")
        for test in ["launch.py", "terminal.py"]:
            subprocess.run([sys.executable, "-B", ROOT / "rust/tests" / test, path],
                           env=env, check=True, timeout=180, stdout=sys.stderr)


def clean_revision():
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()
    require(not git("status", "--porcelain", "--untracked-files=all"), "dirty source")
    return git("rev-parse", "HEAD")


def build(out, target):
    require(platform.system() == "Linux" and platform.machine() == "x86_64", "host")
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
    binary = (target / "release" / (NAME + "-rs")).read_bytes()
    blob = archive(binary)
    out.mkdir(mode=0o700)
    path = out / f"{NAME}-{version}-linux-amd64.tar.gz"
    with path.open("xb") as handle:
        handle.write(blob)
    checked = verify(path.read_bytes(), digest(blob), digest(binary))
    exercise(checked, version, revision)
    require(clean_revision() == revision, "changed source")
    receipt = dict(classification="development-only", target="linux-amd64",
                   revision=revision, version=version, sha256=digest(blob),
                   binarySha256=digest(checked), path=str(path), members=[NAME])
    (out / "receipt.json").write_text(json.dumps(receipt) + "\n")
    print(json.dumps(receipt))


if __name__ == "__main__":
    build(Path(sys.argv[1]).absolute(), Path(sys.argv[2]).absolute())
