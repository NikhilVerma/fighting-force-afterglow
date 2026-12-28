# Build the Windows preview

The [source snapshot](https://github.com/NikhilVerma/fighting-force-afterglow/tree/source-v0.1.0) contains the inputs for [Windows preview v0.1.0](https://github.com/NikhilVerma/fighting-force-afterglow/releases/tag/v0.1.0). You can build it without any game files. To play, you need [a compatible PC installation](WINDOWS.md#check-your-edition).

## Set up

1. On 64-bit Windows, install the Visual Studio Build Tools with **Desktop development with C++**, the x64 MSVC tools and a Windows SDK. The resource compiler `rc.exe` builds the app icon.
2. Install [Rust with rustup](https://rustup.rs/) for `x86_64-pc-windows-msvc`. The preview used Rust and Cargo 1.98.1. The first run of Cargo downloads the dependencies pinned in [Cargo.lock](native/bevy_mvp/Cargo.lock).
3. [Download the source ZIP](https://github.com/NikhilVerma/fighting-force-afterglow/archive/refs/tags/source-v0.1.0.zip) and extract it to a short path, or clone the tagged tree. Open PowerShell in the directory containing `native` and `build_windows.py`.

```powershell
git clone --branch source-v0.1.0 --depth 1 https://github.com/NikhilVerma/fighting-force-afterglow.git
cd fighting-force-afterglow
rustup toolchain install 1.98.1-x86_64-pc-windows-msvc
rustup override set 1.98.1-x86_64-pc-windows-msvc
```

Skip the first two commands if you downloaded the ZIP.

## Check and build the published snapshot

With Python 3.11 or newer, run these commands from that directory in a shell without custom Rust flags.

```powershell
python build_windows.py --check
python build_windows.py
```

The first command checks the 899 recorded files without starting Cargo. The second repeats that check, disables incremental compilation, remaps machine-specific paths in compiler output and runs the Windows build. The script only builds the program. It leaves the game installation alone.

The [checksum list](SOURCE.sha256) covers 896 compiler inputs and three Bevy notice files. Its SHA-256 is `bfc2f48a05bd2a92386e2c700b73ed628c9c59e409f9ac0ad34435339f07d21d`. This check compares a checkout to the published inputs. It does not establish that independently linked binaries have the same bytes.

## Inspect a build from GitHub

The [Windows build](https://github.com/NikhilVerma/fighting-force-afterglow/actions/workflows/windows.yml) runs only when a maintainer selects **Run workflow** on `main`. It uses a fresh GitHub-hosted Windows runner, compares the full list of tracked files under `native` with the manifest, then builds without the original game. The run page identifies the exact commit. Its summary shows the candidate EXE hash.

The unsigned candidate is available to signed-in reviewers for seven days. In the extracted folder, compare `Get-FileHash -Algorithm SHA256 -LiteralPath '.\Fighting Force - Afterglow.exe'` with `sha256` in `BUILD.json` and the run summary. Compare the receipt's `commit` with the commit on that run. The artifact archive has its own separate hash.

These review builds do not publish or replace downloads. See the [code signing policy](SIGNING.md) for release checks. For v0.1.0 itself, use the tagged source above.

## Build with Cargo after making changes

Use this command directly if you edited the sources or prefer to build without Python. It uses the same package settings and skips the input check and path remapping.

```powershell
cargo build --locked --manifest-path native/bevy_mvp/Cargo.toml --bin remaster --no-default-features --features distribution --config profile.dev.package.fighting-force-native.opt-level=3
```

Use the host manifest above. The parent manifest builds only the game core. This preview uses Cargo's development profile with an optimized host, overflow checks and debug assertions. The `distribution` feature enables `owner-data` so the program reads its data from the installed game. It also limits diagnostic recording on an ordinary launch.

## Run

The output is `native\bevy_mvp\target\debug\remaster.exe`. If you set `CARGO_TARGET_DIR`, look under its `debug` folder instead. The download names this file `Fighting Force - Afterglow.exe`.

Copy the new executable beside your original `FFORCE.EXE` and complete `WADS` directory. Launch the new executable without arguments for the menu. Keep the originals intact. A game directory supplied as the only argument selects inspection mode. See [Windows setup](WINDOWS.md) for the supported revision and the location of settings and saves.

## Find your way around

| Start here | What it does |
| --- | --- |
| [Windows entry point](native/bevy_mvp/src/bin/remaster.rs) | Starts the app, selects the mode and loads the installed game |
| [Bevy host](native/bevy_mvp/src/remaster) | Connects play, controls, menus, rendering and audio |
| [Rust core](native/pc_first_level_core.rs) | Exposes the game rules, geometry and data readers |
| [Installation reader](native/pc_local_catalog.rs) | Checks the original executable as a data file and reads its catalogs |
| [Credits and source scope](PROJECT.md) | Identifies included artwork, library notices and excluded research material |

The source snapshot omits the development captures, extracted test fixtures and original game. Some comments refer to research notes that stay outside this repository. They are not build inputs.
