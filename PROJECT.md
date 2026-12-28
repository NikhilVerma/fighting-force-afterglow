# About the rebuild

The Windows version of Fighting Force is the reference. We used disassembly, decompilation and comparisons with the running PC game to study how it reads its data, how fighters and stage objects interact, and how the camera, HUD and encounters respond to input. The new engine expresses these behaviours in Rust and uses Bevy for the application, rendering and input.

A player still needs the original PC installation. The rebuild reads data from the installed executable and archives. It runs as its own process alongside the original files.

## How we check it

We compare individual rules with the PC implementation, examine state changes in controlled situations and compare the resulting pictures. For a lighting comparison, we repeat the same inputs in Classic and Afterglow and check the camera, event sequence and gameplay state. This isolates changes to the picture.

The label **Original PC** is reserved for an actual capture of the old program. **Classic** identifies the new engine rendering the player's artwork. **Afterglow** identifies the optional relight. An input replay is identified separately from a human playtest.

## What's unfinished

There are differences in combat timing, collision, animation, camera and scripted scenes. Some scrolling texture effects are incomplete. Later levels and campaign transitions still need broader testing. A comparison between two graphics settings cannot prove the new game reproduces all original behaviour.

## Credits and AI use

- The original Fighting Force was developed by Core Design and published by Eidos Interactive. Fighting Force © Square Enix. The game, name and assets belong to their respective rights holders.
- The rebuild uses Rust, Bevy, egui and bevy_egui. The menu uses Barlow and Barlow Condensed by the Barlow Project Authors.
- The optional lighting uses environments from Poly Haven, including Venice Sunset, Empty Warehouse 01 and Kloofendal 48d Partly Cloudy.
- OpenAI Codex and Claude generated a substantial share of the implementation, testing tools and documentation under human direction. OpenAI image generation produced optional high-resolution surface artwork. The Classic artwork comes from the player's game.
- Development uses scripted input and a separate screen-reading agent to check play. Recorded comparisons and gameplay videos should be read with their individual captions.

## Source and credits

The [Rust build instructions](BUILDING.md) cover the Windows preview. The [recorded inputs](SOURCE.sha256) include Rust, shaders, build metadata, fonts, the program icon and the optional graphics resources. The compatibility code uses numeric offsets, IDs, sizes, starting parameters and timing values from the PC version. The [material index](native/bevy_mvp/art/afterglow/textures.index) matches texture digests to remaster materials. The player supplies the original textures.

The original executable, game archives, disassembly, decompiler output, memory snapshots, test recordings and development history are outside this source tree. The PC program is read as a data file.

- The [third-party notices](THIRD-PARTY-NOTICES.txt) accompany the Windows app. The [Bevy shader credits](native/bevy_mvp/art/licenses/Bevy-Credits.txt) and [Barlow font license](native/bevy_mvp/art/type/OFL.txt) are included with the source.
- The noise functions in the optional city and sky shaders use a variation of [Hash without Sine](https://www.shadertoy.com/view/4djSRW) by David Hoskins. See the [MIT notice](SHADER-NOTICE.txt).
- The lighting maps use [Venice Sunset](https://polyhaven.com/a/venice_sunset), [Empty Warehouse 01](https://polyhaven.com/a/empty_warehouse_01) and [Kloofendal 48d Partly Cloudy](https://polyhaven.com/a/kloofendal_48d_partly_cloudy) from Poly Haven under [CC0](https://polyhaven.com/license).
- The city, fixtures, wardrobe, paving and paving-height PNGs under [Afterglow art](native/bevy_mvp/art/afterglow) are generated surface resources. They are separate from the original game artwork.

## Licence

The [MIT licence](LICENSE) covers the Afterglow contributions in this repository, including the Rust implementation, build scripts, original shader work and documentation. It also applies to the extent the contributors hold rights in the new icon, generated surface resources and material mappings. Keep the licence and copyright notice with copies or substantial portions of this work.

This grant covers only rights held by the Afterglow contributors. The original game, its characters, music, artwork and other game content belong to their respective owners. The gallery screenshots and videos illustrate the project and are outside this grant. No rights to names, logos or trade marks are granted. You still need your own compatible installation.

Other contributors' and suppliers' materials retain their own terms. Keep the [third-party notices](THIRD-PARTY-NOTICES.txt) and [shader notice](SHADER-NOTICE.txt) with redistributed binaries. The two cinematic shaders and the actor motion and prepass shaders draw on Bevy 0.20.1 under MIT or Apache-2.0. The Barlow fonts use the SIL Open Font License 1.1. The lighting sources listed above are CC0.
