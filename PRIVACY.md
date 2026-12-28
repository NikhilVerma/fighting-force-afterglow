# Privacy policy

The Windows build of Fighting Force – Afterglow runs locally. During ordinary play the app does not upload gameplay, send analytics, submit crash reports or check for updates. You can play without an Afterglow account. The app reads the original executable and game archives from the installation you choose.

## What stays on your PC

- **Settings and progress.** Preferences, control bindings, checkpoints and level entries live under `%LOCALAPPDATA%\Fighting Force Remaster` by default. A custom data directory can change that location.
- **Issue reports.** F8, Ctrl+B or **Report issue** requests a screenshot and writes a report under the local `Logs` folder. A normal report includes the build, level, game state, player count, graphics settings and frame timings. A screenshot can show anything visible in the game. Review it before sharing. The game does not submit the report.
- **Development tools.** Ordinary play does not keep a continuous input trace. Recording options such as `--trace` and the optional screen player can save detailed controls, game state, file paths and launch arguments. On Windows the screen player exchanges game frames and controls with a separate local process via the loopback interface. Only use a companion program you trust.

Close the game before removing local files. You can delete individual reports. Back up your saves before deleting the whole data folder. [Removing the preview](WINDOWS.md#remove-the-preview) leaves the original game and your saved data in place.

## What you choose to share

A [GitHub issue](https://github.com/NikhilVerma/fighting-force-afterglow/issues) is public. Share a short description and the steps to reproduce the problem. Leave out personal paths, raw logs, saves, game files and full report folders. GitHub handles visits, downloads and posts under its [privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

Release signing concerns software built from the public repository. No player installation, saves or reports are sent to a signing provider. See the [code signing policy](SIGNING.md).
