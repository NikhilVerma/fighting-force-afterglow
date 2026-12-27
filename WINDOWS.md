# Windows setup

These instructions describe the preview. Check [Releases](https://github.com/NikhilVerma/fighting-force-afterglow/releases) for availability.

## Check your edition

Use 64-bit Windows. Open the folder containing the original `FFORCE.EXE`. It needs the complete `WADS` folder from the same installation. Keep a backup of your installation.

The rebuild checks the original executable before reading its data. To compare your copy locally, open PowerShell in the game folder and run

```powershell
Get-FileHash -LiteralPath .\FFORCE.EXE -Algorithm SHA256
```

The tested file is **468,992 bytes** and has SHA-256

```text
bf1bd02dc9b6508edd76efa36e39a6cc1b82055f7d31ccda329c1ae55796fda3
```

If the checksum differs, leave the original alone. Please report the edition, size and checksum. Keep the game files on your PC.

## Install the preview

1. When available, download the **Windows x64 ZIP** attached to the release. GitHub also offers automatic source archives of this project page. Those archives cannot launch the game.
2. Check the ZIP's SHA-256 against the value on the release page. Extract it into a temporary folder and read the included notes.
3. Copy `Fighting Force - Afterglow.exe` and the accompanying notices into the folder with `FFORCE.EXE`. Keep the original files intact. If Windows asks to overwrite an original game file, stop and check the selected folder and archive.
4. Launch `Fighting Force - Afterglow.exe`. No Rust, Python or mod manager installation is required.

## Choose the look

**Classic** is the first-launch choice. It uses the original game textures and lighting in the new renderer. There can be differences in projection, filtering and animation.

**Afterglow** adds new lighting, surface materials and atmospheric effects. Select either look on the title or pause menu. A direct choice saves immediately. Existing player profiles retain their saved preferences.

For the relight with the original artwork, choose Afterglow, open **Settings → Graphics**, switch off **High-resolution textures** and choose **Apply**. For more detail on selected roads and paving, use the high-resolution textures and turn on **Ground relief**. Try disabling motion blur if you prefer a sharper view during fast turns.

## Remove the preview

Close the game. Delete only the executable and accompanying files you added. Keep `FFORCE.EXE` and `WADS`. Your preferences and saves are separate, under `%LOCALAPPDATA%\Fighting Force Remaster`. Back up that folder before changing releases.
