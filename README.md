# Fighting Force · PC Rebuild

**A new Windows engine for the 1997 PC game.** You bring your copy of Fighting Force. The rebuild reads its fighters, moves, stages and sound effects and runs them in a native Rust and Bevy application.

**Afterglow is an optional graphics mode.** A new player starts in Classic. Switch from the title screen or pause beside the police car in Car Park, select Afterglow and resume. The game remembers your choice.

| | Classic | Afterglow |
| --- | --- | --- |
| Look | Original PC artwork and lighting | Relit scenes with shadows, reflections and atmospheric effects |
| Textures | From your game installation | Choose original textures or the optional higher-resolution materials |
| Controls | Modern or classic timing | Modern or classic timing |
| Play | Solo or two players on the same PC | Solo or two players on the same PC |

[Get the Rust source](https://github.com/NikhilVerma/fighting-force-afterglow/archive/refs/tags/source-v0.1.0.zip) · [Build on Windows](BUILDING.md) · [Credits and source scope](PROJECT.md#source-and-credits)

## Try the Windows preview

**[Download the Windows x64 ZIP](https://github.com/NikhilVerma/fighting-force-afterglow/releases/download/v0.1.0/Fighting-Force-PC-Rebuild-v0.1.0-windows-x64.zip)** · [Release notes and checksum](https://github.com/NikhilVerma/fighting-force-afterglow/releases/tag/v0.1.0) · [Before and after in nine views (PDF)](https://github.com/NikhilVerma/fighting-force-afterglow/releases/download/v0.1.0/Fighting-Force-Classic-vs-Afterglow-v0.1.0.pdf)

Check [which PC edition you have](WINDOWS.md#check-your-edition). Extract the ZIP and copy `Fighting Force - Afterglow.exe` beside the original `FFORCE.EXE`. Launch the new program. The ZIP contains the program, setup notes and credits. Your own installation supplies the game.

For a quick comparison, start in Car Park. Walk up to the police car, pause, choose **Afterglow** and resume. Watch the light on the wet road and the shadows under the wheels. Change back to **Classic** in the same menu without losing your place.

| [Watch Classic and Afterglow](https://youtu.be/E2xRQQBn47g) | [Watch local co-op](https://youtu.be/H3lc37HT8OQ) |
| --- | --- |
| [![Hawk beside the police car in Classic](https://i.ytimg.com/vi/E2xRQQBn47g/hqdefault.jpg)](https://youtu.be/E2xRQQBn47g) | [![Hawk and Mace fighting together in Afterglow](https://i.ytimg.com/vi/H3lc37HT8OQ/hqdefault.jpg)](https://youtu.be/H3lc37HT8OQ) |

Both clips were recorded on Windows with scripted inputs. The first page of the gallery shows an actual capture of the 1997 PC release alongside the rebuild. The other pairs compare graphics choices in the new engine.

## Build it yourself

[Download the Windows preview's Rust source](https://github.com/NikhilVerma/fighting-force-afterglow/archive/refs/tags/source-v0.1.0.zip) or [browse the Bevy host](native/bevy_mvp/src/bin/remaster.rs) and [game core](native/pc_first_level_core.rs). Follow the [Windows build guide](BUILDING.md) to check the source files and build the executable. You need the original game to **play**. You can **compile** without it.

You need a compatible original **Windows PC** installation to play. Only one executable revision has been tested. Compatibility with **Fighting Force Collection** is unverified.

- [Check your installation, switch graphics or remove the app](WINDOWS.md)
- [Find your moves, set up two controllers and report a problem](PLAYING.md)
- [How the rebuild works, its limits and AI disclosure](PROJECT.md)

The reconstruction is in progress. Movement, combat, camera behaviour, scripted scenes and later levels can differ from the original. A working opening scene does not establish complete campaign coverage.

This is an unofficial fan project. The game and its assets belong to their respective owners. No affiliation with or endorsement by the original developers or publishers is implied.
