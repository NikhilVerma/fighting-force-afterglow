# About the rebuild

The Windows version of Fighting Force is the reference. We studied how the PC program reads its data, how fighters and stage objects interact, and how the camera, HUD and encounters respond to input. The new engine expresses these behaviours in Rust and uses Bevy for the application, rendering and input.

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

This repository is for player documentation and release information. The research history, extracted materials and original game files are excluded. There is no open-source code release or license grant here.
