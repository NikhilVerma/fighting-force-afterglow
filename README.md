# Fighting Force · PC Rebuild

**[Download for Windows x64][windows]** · [Check your edition](WINDOWS.md#check-your-edition) · [Watch the comparison][film] · [Watch two players][coop] · [Get the Rust source][source]

Fighting Force runs in a new Windows engine built with Rust and Bevy. Bring your copy of the **1997 PC game**. The rebuild reads its fighters, moves, levels and sound effects from your files. You can play solo or share the screen with a friend.

![Hawk faces the police car and the gates of Zeng’s headquarters at sunset, with the skyline reflected in the wet road](docs/images/car-park-afterglow.webp)

*Car Park in Afterglow. A new profile starts in Classic. You can change the lighting in the middle of a fight, keep the original artwork and choose how the controls feel separately.*

[See the original PC frame](#back-at-the-gate) · [Explore Afterglow](#afterglow) · [Set up your controls](#how-the-fighters-handle) · [Play together](#two-players-on-one-pc) · [Choose a level](#pick-up-where-you-left-off) · [Build it](#build-and-inspect-the-game)

## Start playing

1. Find your original `FFORCE.EXE` and its complete `WADS` folder. [Check the file hash](WINDOWS.md#check-your-edition) first. The preview supports one known PC revision. Compatibility with **Fighting Force Collection** is unverified.
2. Extract the [Windows preview ZIP][windows] to a temporary folder. Keep the notices and copy **Fighting Force - Afterglow.exe** beside `FFORCE.EXE`. Leave the original files in place.
3. Run the new executable. Pick **Hawk**, **Mace**, **Smasher** or **Alana**. **New game** includes the opening sequence. **F2** takes you straight to level select.

The [0.1.0 preview][release] is unsigned. The download includes the new program, setup notes and third-party notices. You supply the game data. No emulator, mod manager or Rust installation is required to play.

[Code signing policy](SIGNING.md) · [Privacy](PRIVACY.md) · [MIT licence and scope](PROJECT.md#licence)

| Classic · first launch | Afterglow · optional |
| --- | --- |
| ![The new title screen with Classic selected and all four fighters available](docs/images/menu-home.webp) | ![The same title screen with Afterglow selected, a purple skyline and wet pavement](docs/images/menu-afterglow.webp) |

## Back at the gate

The picture on the left below is from the actual 1997 Windows game. The picture on the right is the **Classic** setting in the rebuild. Compare the police car, the guards at the gate and the shape of the road. The camera position and direction match at frame 13. The lenses differ slightly.

| Original PC · 1997 | Classic · native rebuild |
| --- | --- |
| ![Original PC capture of Hawk facing the police car at the entrance](docs/images/car-park-original.webp) | ![Hawk and the same car from the corresponding camera in the new engine](docs/images/car-park-classic.webp) |

The large picture at the top is **Afterglow** at that same moment. All the pairs below compare settings in the rebuild. Open a picture to inspect it or [download all nine comparison pages][gallery].

## Afterglow

Pause by the police car, select **Afterglow** and resume. The light changes around the car while your position, health and opponents stay put. The choice saves immediately. Switch back to **Classic** at any time.

| Classic | Afterglow |
| --- | --- |
| ![The metal doors, checked floor and vending machine in Reception](docs/images/reception-classic.webp) | ![Cool reflections in the lift doors and glancing light across the marble floor](docs/images/reception-afterglow.webp) |
| ![Hawk steps past the tables and parasols in the mall café](docs/images/cafe-classic.webp) | ![The same café with long chair shadows and warm pools of light across the floor](docs/images/cafe-afterglow.webp) |
| ![Original green lighting around the ticket barriers in the subway](docs/images/subway-classic.webp) | ![The lit ceiling panels, blue depth haze and grounded ticket barriers in Afterglow](docs/images/subway-afterglow.webp) |

**Light and materials.** Daylight, sunset and indoor environments light the scene. Per-pixel shading distinguishes wet asphalt, painted metal, stone, fabric and skin. Sun shadows reach across the floor. Contact shadows and ambient occlusion darken the small gaps under feet, chairs and turnstiles. Outdoor light shafts depend on dynamic shadows.

**Reflections and motion.** Wet surfaces pick up moving fighters from the current view and use environment reflections where the camera has no information. AgX tone mapping, bloom and adjustable exposure control bright lights. Temporal anti-aliasing stabilises edges in motion. Turn it off to use SMAA. Motion blur has its own switch and leaves the HUD sharp.

**Small details.** Look for door handles, wipers and trim on the cars. Boots disturb wet ground. Paper lifts as a fighter passes, leaves move in the wind and steam rises from drains. **Scenery detail** and **Living city** control separate layers. **Fade obstructions** makes foreground scenery fade when it hides either player.

### Choose the surfaces and the light separately

| Afterglow · original textures | Afterglow · high-resolution pack |
| --- | --- |
| ![Hawk running on the original road texture under the new lighting](docs/images/road-original.webp) | ![The same step with new plaid, road markings and rough asphalt under the same lighting](docs/images/road-hd.webp) |

Look at the weave across Hawk’s back and the worn paint under his right boot. Both images use the same lighting and the same controls.

Open **F10 → Graphics**. For the new lighting with the original art, turn off **High-resolution textures** and choose **Apply**. The optional material pack covers selected surfaces, including asphalt, paving, marble, glass, brass, denim, plaid and leather. The **8× anisotropic filter** helps distant floors and roads stay sharp.

![Graphics preferences for lighting, material detail, ground relief, shadows, ambient occlusion, exposure, motion and scenery](docs/images/menu-graphics.webp)

**Ground relief** adds shallow depth to selected roads and paving. It starts off and needs both higher-resolution textures and per-pixel lighting. The walking surface stays flat. Exposure starts at **−0.25 EV**. You can tune it from −1 to +1 EV without dimming the HUD.

<details>
<summary>Look closely at the same step with Ground relief enabled</summary>

![Low relief across the worn lane marking and shallow pools beside Hawk’s feet](docs/images/road-relief.webp)

The effect is subtle at this distance. The game recorded the same player, camera and enemy state on all 30 ticks of the three road comparisons.

</details>

## How the fighters handle

The enhanced fighter meshes follow the original poses. Curved surfaces soften angular limbs while retaining hard clothing edges. The renderer closes visible gaps around moving joints and gives skin, gloves and cloth different responses to light. Adjust **Animation blend time** to smooth transitions between locomotion poses. The hit checks still use the simulation pose.

| Classic · spinning strike | Afterglow · same strike |
| --- | --- |
| ![Hawk partway through his spinning special in Classic](docs/images/special-classic.webp) | ![Hawk at the same point in the spin, with a bright trail following the strike](docs/images/special-afterglow.webp) |

**Modern controls** start on, even in Classic. Choose **F10 → Gameplay** to change these settings or turn the profile off for older movement and attack timing.

- **Move and turn.** Walking and running each start at 1.25×. Adjust them independently from 0.5× to 2×. Choose hold or tap to sprint, let the latest direction win, or walk slowly by tilting the left stick.
- **Queue a move.** Tap a little early and the input waits up to 100 ms for the move to become available. Change the window from 0 to 300 ms. Hold punch to chain strikes, or turn out of eligible light attacks once they land.
- **Pick up deliberately.** Face an object or a rail and press **E** or **RB**. You can keep punch as a second pickup button or reserve pickups for Interact. Hints help with missed grabs and interactions.
- **Recover after a hit.** Adjust the protection window from 0 to 500 ms. The blue line below the health bar shows when it is active. Choose **Easy**, **Normal** or **Hard** separately.

![Gameplay settings showing movement speeds, input queue, early cancellation, hints, pose blending and protection time](docs/images/menu-settings.webp)

### Find a move after changing the buttons

**Controls** keeps independent layouts for the keyboard and both controllers. Select an action and press a new button. If it is taken, the bindings swap. **Moves** updates the combinations as you edit. The left stick always moves the fighter.

| Remap each device | Check the resulting moves |
| --- | --- |
| ![Separate keyboard and two controller layouts with left stick dead zone](docs/images/menu-controls.webp) | ![Move list showing button combinations for all three layouts and when to use them](docs/images/menu-moves.webp) |

| Action | Keyboard | Xbox-style controller |
| --- | --- | --- |
| Move / run | WASD / Shift | Left stick or D-pad / RT |
| Punch / kick | J / K | X / Y |
| Grab | Walk towards an enemy and tap L | Walk towards an enemy and tap B |
| Rear attack | I, or L standing unarmed | LB, or B standing unarmed |
| Jump / throw a bulky object | Space | A |
| Pick up or pull a rail with Modern controls | E | RB |
| Jump kick | K at takeoff | Y at takeoff |
| Flying kick / slide kick | Run, then K / J | Run, then Y / X |
| Low kick | J + K | X + Y |
| Special · costs 32 HP | Space + J | A + X |
| Hold a wider view | C | Right stick click |
| Pause | Esc | Start |

## Take the street apart

The police car is a good place to try the rebuilt object interactions. Break the car, look behind the wreck for the launcher and try a loose tyre. Face a nearby item and press **E**. For something heavier, lift a crate or drum and press **Space** to throw it.

| Classic · the wreck | Afterglow · the same moment |
| --- | --- |
| ![The damaged police car with loose wheels and the green launcher behind it](docs/images/wreck-classic.webp) | ![The same wreck with loose wheels, wet ground and smoke around the guards](docs/images/wreck-afterglow.webp) |

| Carrying a crate | Carrying a fuel drum |
| --- | --- |
| ![Hawk holds a wooden crate overhead with both hands](docs/images/crate.webp) | ![Hawk carrying a red fuel drum above his shoulders](docs/images/drum.webp) |

Look for a rail you can wrench loose, a vending machine to hit or a gold bar to run over. Firearms, melee weapons and bulky objects use different actions. In Afterglow, **Impact effects** adds directional trails and flying fragments. Optional **Finisher slow motion** briefly slows the final knockout in a fight.

## Two players on one PC

Plug in **a keyboard and one controller** or **two controllers**. Open **Local co-op**, choose a different fighter and device for each player, pick the area and select **Start together**. Press a button to identify a controller. Selecting a device or fighter already in use swaps the seats.

![Local co-op setup with Hawk on keyboard and Mace on a controller, ready to start together](docs/images/menu-local-coop.webp)

| Classic · Hawk and Mace | Afterglow · Hawk and Mace |
| --- | --- |
| ![Both players fighting guards by the police car with two separate health displays in Classic](docs/images/team-classic.webp) | ![Mace and Hawk on opposite sides of the same scene in Afterglow](docs/images/team-afterglow.webp) |

You share one camera. Each fighter has their own health, lives, score and equipment. The camera follows both living fighters and stays with the survivor if one drops out. A disconnected controller pauses play so you can reconnect it or assign a replacement. Co-op uses a separate save slot.

## Pick up where you left off

| Start an area | Resume a fight |
| --- | --- |
| ![Level selector with the route through Car Park, Reception, Lift, Corridor and Zeng’s Office](docs/images/menu-levels.webp) | ![Pause menu showing Quick save, Quick load, Report issue and graphics selection](docs/images/pause.webp) |

- **F2 · Select level.** The selector lists 25 areas across seven chapters, including branches and bosses. Start fresh with any fighter. If you reached that area during a campaign, choose **Recorded campaign entry** to recover your fighter, health, lives, score and route at the start of the area.
- **F5 / F9 · Quick save and quick load.** Keep your place during a fight, even after quitting. The pause menu offers both actions by controller. To load a co-op save after restarting, assign both devices, start together and use **Quick load**.
- **High scores.** Enter initials with your assigned controls. Open **Settings → High scores** to see the local table.

<details>
<summary>All 25 entries in the level selector</summary>

| Chapter | Entries in menu order |
| --- | --- |
| 1 | Car Park · Reception · Lift · Corridor · Zeng’s Office |
| 2 | High Street · High Street Boss |
| 3 | Mall · Park 1 · Park 2 · Bridge · Bronx |
| 4 | Subway · Subway Boss |
| 5 | Train |
| 6 | Air Base · Naval Base 2 · Flying Wing · Hovercraft · Naval Base 1 · Air Base Boss · Naval Base Boss |
| 7 | Island Lab · Island Lift · Final |

The story branches after High Street Boss and Train. The menu lists the possible destinations. A single campaign takes one route through them.

</details>

## Comfort, sound and playtesting

Use the mouse, keyboard or a controller to navigate the menus. On a controller, use the D-pad or left stick to move, **A** to select, **B** to return and **LB/RB** to switch settings tabs.

| Interface | Audio |
| --- | --- |
| ![Interface tab with menu scale, frame rate, camera shake and hit flash controls](docs/images/menu-interface.webp) | ![Audio tab with mute and master volume](docs/images/menu-audio.webp) |

Scale the menu from **75% to 175%**. Reduce **Camera shake** and **Hit flashes** independently, all the way to zero. Explosions and stage lighting can still flash. Borderless fullscreen and vertical sync are under **Graphics**. The game plays sampled effects from your installation. The preview has no CD soundtrack playback.

Under **Developer**, enable **God mode** for practice or show the wave and enemy counts. Both start off. Press **F8** or choose **Report issue** to write a local report and request a screenshot. The game sends nothing automatically.

<details>
<summary>Developer tools and where to find your files</summary>

![Developer settings showing the optional playtest overlay, God mode and issue reporting in a recorded session](docs/images/menu-developer.webp)

We captured the Audio, Interface and Developer tabs on Windows by extending our controller test to visit every tab. The Developer picture shows a session with tracing enabled. Normal downloads start with detailed input recording off.

Open `%LOCALAPPDATA%\Fighting Force Remaster` in File Explorer. Preferences are in `settings.json`, quick saves in `checkpoints`, campaign entries in `level-entries` and issue reports under `Logs`. Back up this folder before switching versions.

</details>

## See it in motion

| [Classic to Afterglow · 37 seconds][film] | [Hawk and Mace · 36 seconds][coop] |
| --- | --- |
| [![Watch the matched graphics comparison on YouTube](https://i.ytimg.com/vi/E2xRQQBn47g/hqdefault.jpg)][film] | [![Watch local co-op with the two input tracks on YouTube](https://i.ytimg.com/vi/H3lc37HT8OQ/hqdefault.jpg)][coop] |

Both videos are silent Windows captures at 1920 × 1200 with scripted inputs. The comparison replays the same actions in both graphics modes. The co-op film shows a keyboard and a virtual controller. The wipe, titles and button strip were added for the videos.

## What still needs testing

This is a **preview**. Enemy attack pacing, combat timing, collision, camera movement, some scrolling surfaces and scripted scenes can differ from the PC game. Later levels and campaign transitions still need testing. Level select shows which areas you can enter. We have yet to verify every route from beginning to end.

[Report a Windows issue][issue] with the area, fighter, graphics mode, input device, solo or co-op and the last thing you did. Review your screenshot and report before sharing. Keep private logs, saves and game files off the issue tracker.

## Build and inspect the game

[Download the Rust source][source] · [Build on Windows](BUILDING.md) · [Game rules](native/pc_first_level_core.rs) · [Bevy systems](native/bevy_mvp/src/remaster) · [How we check the rebuild](PROJECT.md#how-we-check-it)

Afterglow's own contributions are available under the [MIT licence](LICENSE). Check the [licence scope and third-party credits](PROJECT.md#licence) before reusing material. The original game and its artwork remain with their owners.

The game runs as its own process. It reads the installed PC executable as data and gets models, sounds, textures and stage records from your archives. The simulation advances at 30 ticks per second. Rendering runs separately. The [asset loader](native/pc_asset_repository.rs) also supports ordered `--mod` folders for individual records or entire WAD overrides.

Use [`source-v0.1.0`][tree] to build this preview. GitHub's automatic archives for the older `v0.1.0` tag contain the early guides. The build helper verifies 899 recorded inputs before compiling. You can build without the original game files and add them when you play.

[Setup and removal](WINDOWS.md) · [Controls and saves](PLAYING.md) · [Credits and AI disclosure](PROJECT.md#credits-and-ai-use) · [Source scope and licences](PROJECT.md#source-and-credits)

This is an unofficial fan project. Core Design developed the original game and Eidos Interactive published it. Fighting Force © Square Enix. Original assets remain with their owners. The optional texture pack includes AI-generated surface art. There is no affiliation with or endorsement by the original developers or publishers.

[windows]: https://github.com/NikhilVerma/fighting-force-afterglow/releases/download/v0.1.0/Fighting-Force-PC-Rebuild-v0.1.0-windows-x64.zip
[release]: https://github.com/NikhilVerma/fighting-force-afterglow/releases/tag/v0.1.0
[gallery]: https://github.com/NikhilVerma/fighting-force-afterglow/releases/download/v0.1.0/Fighting-Force-Classic-vs-Afterglow-v0.1.0.pdf
[film]: https://youtu.be/E2xRQQBn47g
[coop]: https://youtu.be/H3lc37HT8OQ
[source]: https://github.com/NikhilVerma/fighting-force-afterglow/releases/download/v0.1.0/Fighting-Force-PC-Rebuild-v0.1.0-source.zip
[tree]: https://github.com/NikhilVerma/fighting-force-afterglow/tree/source-v0.1.0
[issue]: https://github.com/NikhilVerma/fighting-force-afterglow/issues/new?template=windows.yml
