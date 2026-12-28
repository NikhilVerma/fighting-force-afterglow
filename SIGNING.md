# Code signing policy

**Windows preview v0.1.0 is unsigned.** Its [release page](https://github.com/NikhilVerma/fighting-force-afterglow/releases/tag/v0.1.0) lists the SHA-256 of the ZIP. A matching checksum shows you have the published bytes. Windows can verify a publisher only on a signed file.

## Who can approve a release

[NikhilVerma](https://github.com/NikhilVerma) maintains the repository, reviews outside changes and is the sole release approver. External contributors cannot approve a signing request. Everyone with source or signing access must use multi-factor authentication on GitHub and on the signing service. New maintainers must be listed here before they receive signing access.

## What can be signed

1. The maintainer reviews the exact revision of `main`, including the build scripts, dependencies, notices and [Windows workflow](.github/workflows/windows.yml).
2. The maintainer starts a [GitHub-hosted Windows build](https://github.com/NikhilVerma/fighting-force-afterglow/actions/workflows/windows.yml). It verifies the public inputs and builds the program from source. The build uses no signing key or game installation.
3. Only the resulting `Fighting Force - Afterglow.exe` is eligible. The release approver must match the run, commit, immutable artifact ID, product name, version and unsigned SHA-256. The original game, third-party applications and files supplied by users are excluded.
4. Every signature requires a separate manual approval. Before publication the maintainer must check the signed file against the unsigned build, verify its Authenticode trust chain, publisher and timestamp, and publish checksums for the signed executable and final ZIP. A signing failure keeps the release unsigned and must be disclosed.

## Provider status

We intend to use [SignPath Foundation](https://signpath.org/terms). We have no signing certificate yet. The following credit applies only to future releases explicitly identified as signed through this programme.

> Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

For a release bearing that credit, expect **SignPath Foundation** as the Windows publisher. To inspect a download, right-click the extracted executable, open **Properties → Digital Signatures** and inspect the signature details. A missing signature on a release advertised as signed, a different publisher or a failed check is a reason to stop. Report the release link and checksum in [Issues](https://github.com/NikhilVerma/fighting-force-afterglow/issues) without attaching the game.

Read the [privacy policy](PRIVACY.md) for local data, diagnostic reports and optional development tools.
