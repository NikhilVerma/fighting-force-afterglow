"""Check the preview's source snapshot or run its Windows build. Requires Python 3.11+."""

import argparse
import hashlib
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys


def verify(root: Path) -> None:
    """Check every input recorded for the distributed executable, including embedded art."""
    expected = set()
    for line in (root / "SOURCE.sha256").read_text(encoding="ascii").splitlines():
        digest, separator, name = line.partition("  ")
        if not separator or not re.fullmatch(r"[0-9a-f]{64}", digest):
            raise ValueError("Malformed source checksum entry")
        relative = PurePosixPath(name)
        if (not name.startswith("native/") or ".." in relative.parts
                or "\\" in name or ":" in name or str(relative) != name or name in expected):
            raise ValueError(f"Unexpected source path {name!r}")
        path = root / relative
        if path.resolve() != path or not path.is_file():
            raise ValueError(f"Missing or linked input {name}")
        with path.open("rb") as stream:
            actual = hashlib.file_digest(stream, "sha256").hexdigest()
        if actual != digest:
            raise ValueError(f"Changed input {name}")
        expected.add(name)
    if not expected:
        raise ValueError("Empty source manifest")
    print(f"Matched {len(expected)} recorded files", flush=True)


def remap_flags(root: Path, target: Path) -> str:
    """Keep machine-specific directories out of Rust's embedded diagnostics."""
    home = Path.home()
    roots = [
        (home, "home"),
        (Path(os.environ.get("RUSTUP_HOME") or home / ".rustup"), "toolchain"),
        (Path(os.environ.get("CARGO_HOME") or home / ".cargo"), "cargo"),
        (root, "afterglow"),
        (target, "build"),
    ]
    # rustc uses the last matching prefix. List nested folders last.
    resolved = [(path.resolve(), alias) for path, alias in roots]
    flags = []
    for path, alias in sorted(resolved, key=lambda pair: len(pair[0].parts)):
        if not path.name or "=" in str(path) or "\x1f" in str(path):
            raise ValueError(f"Choose a directory without '=' for {alias}")
        for prefix in dict.fromkeys((str(path), path.as_posix())):
            flags.append(f"--remap-path-prefix={prefix}={alias}")
    flags.append("--remap-path-scope=macro,debuginfo,coverage,object")
    return "\x1f".join(flags)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify the snapshot without building")
    args = parser.parse_args()
    root = Path(__file__).resolve().parent
    verify(root)
    if args.check:
        return 0
    if sys.platform != "win32":
        parser.error("Use an x64 Windows MSVC shell to build, or --check to verify only")
    if os.environ.get("RUSTFLAGS") or os.environ.get("CARGO_ENCODED_RUSTFLAGS"):
        parser.error("Use a clean shell without custom Rust flags")
    crate = root / "native" / "bevy_mvp"
    target = Path(os.environ.get("CARGO_TARGET_DIR") or crate / "target").resolve()
    env = dict(os.environ, CARGO_INCREMENTAL="0",
               CARGO_ENCODED_RUSTFLAGS=remap_flags(root, target))
    result = subprocess.run([
        "cargo", "build", "--locked", "--manifest-path", str(crate / "Cargo.toml"),
        "--target-dir", str(target), "--bin", "remaster", "--no-default-features",
        "--features", "distribution", "--config",
        "profile.dev.package.fighting-force-native.opt-level=3",
    ], env=env, cwd=root)
    if result.returncode:
        return result.returncode
    print(target / "debug" / "remaster.exe")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError) as error:
        sys.exit(str(error))
