"""Build and exercise one release-native @tui archive, with no cross-target guessing."""
import hashlib
import os
from pathlib import Path
import platform
import subprocess
import sys
import tarfile
import tempfile
import zipfile


def run(*args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def build(output, expected):
    host = {"Linux": "linux", "Darwin": "darwin", "Windows": "win32"}[platform.system()]
    arch = {"x86_64": "amd64", "amd64": "amd64", "aarch64": "arm64", "arm64": "arm64"}[platform.machine().lower()]
    target = f"{host}-{arch}"
    if target != expected:
        raise RuntimeError(f"Expected {expected}, runner is {target}")
    version, sha = os.environ["RELEASE_VERSION"], os.environ["RELEASE_SHA"]
    if subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() != sha:
        raise RuntimeError("Release commit differs from checkout")
    ext = ".exe" if host == "win32" else ""
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        stage = root / "target" / "release"
        rust = stage / ("service-lasso-tui-rs" + ext)
        launcher = stage / ("service-lasso-tui" + ext)
        run("cargo", "build", "--locked", "--release", "--manifest-path", "rust/Cargo.toml",
            "--target-dir", root / "target", "--bin", "service-lasso-tui-rs")
        digest = hashlib.sha256(rust.read_bytes()).hexdigest()
        flags = f"-s -w -X main.releaseVersion={version} -X main.releaseCommit={sha} -X main.rustDigest={digest}"
        run("go", "build", "-mod=readonly", "-buildvcs=true", "-trimpath", "-ldflags", flags,
            "-o", launcher, "./cmd/service-lasso-tui", env=dict(os.environ, CGO_ENABLED="0", GOFLAGS="", GOWORK="off"))
        base = f"service-lasso-tui-{version}-{target}"
        extracted = root / "extracted"
        extracted.mkdir()
        if host == "win32":
            archive = output / (base + ".zip")
            with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as bundle:
                for member in launcher, rust:
                    bundle.write(member, member.name)
            with zipfile.ZipFile(archive) as bundle:
                bundle.extractall(extracted)
        else:
            archive = output / (base + ".tar.gz")
            with tarfile.open(archive, "w:gz", format=tarfile.USTAR_FORMAT) as bundle:
                for member in launcher, rust:
                    bundle.add(member, member.name)
            with tarfile.open(archive) as bundle:
                bundle.extractall(extracted, filter="data")
        binary = extracted / launcher.name
        if subprocess.check_output([binary, "--version"], text=True).strip() != f"{version} {sha}":
            raise RuntimeError("Incorrect release identity")
        if b"service-lasso-tui-rs" not in subprocess.check_output([binary, "--rust", "--help"]):
            raise RuntimeError("Rust help unavailable")
        if host == "linux":
            run(sys.executable, "rust/tests/terminal.py", binary, "--rust")
        (extracted / rust.name).write_bytes(b"invalid")
        rejected = subprocess.run([binary, "--rust", "--help"], capture_output=True)
        if rejected.returncode != 1 or b"unavailable or invalid" not in rejected.stderr:
            raise RuntimeError("Changed Rust executable was not rejected")


if __name__ == "__main__":
    build(Path(sys.argv[1]), sys.argv[2])
