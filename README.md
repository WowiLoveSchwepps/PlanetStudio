# PlanetStudio

*[Version française](README.fr.md)*

An animation studio for **PlanetSide 2**, in the spirit of Source Filmmaker. Place soldiers on the
game's maps, pose and animate them, film the scene, export a photo or a video. PlanetStudio reads the
game's archives directly: there is nothing to extract by hand.

![PlanetStudio: a squad on Indar, with the shot camera monitor and the timeline](docs/img/en/overview.webp)

**[Download for Windows](https://github.com/WowiLoveSchwepps/PlanetStudio/releases)** ·
[Website](https://wowiloveschwepps.github.io/PlanetStudio/) ·
[Choose the game files](#game-files) ·
[Detailed guide](docs/guide.md) · [Discord](https://discord.gg/PmNbcgfnD)

## Table of contents

**Getting started**

- [Download and run](#download-build-and-run)
- [Game files: current game or 2019 version](#game-files)
- [Updates](#updates)

**What you can do**

- [Build your scene](#build-your-scene)
  - [Browse the game's assets](#asset-browser)
  - [Add base objects](#base-objects)
  - [Create a soldier and change its skins](#creating-a-soldier)
  - [Attach a weapon or a piece of armor](#links-between-actors)
  - [Apply a camo](#camos)
  - [Apply a decal](#decals)
- [Pose and animate](#pose-and-animate)
  - [Pose a character](#posing)
  - [Copy a pose, mirror it](#pose-copy-paste)
  - [Turn and move the ground grid](#ground-grid)
  - [Move a character and make it walk](#moving-a-character)
  - [Animate on the timeline](#timeline)
  - [Use the game's animations](#game-animations)
  - [Blend animations](#animation-blending)
  - [Import Mixamo animations (FBX)](#fbx-animations)
  - [Make a whole group dance](#group-dances)
- [Combat and sound](#combat-and-sound)
  - [Fire weapons](#shots)
  - [Add impacts](#impacts)
  - [Hear footsteps and gunfire](#footsteps)
- [Maps, sky and light](#maps-sky-and-light)
  - [Load a place from a map](#map-scenery)
  - [Choose the hour, the sky and the fog](#sky)
  - [Walk through water](#water)
  - [Add snow, sand or leaves](#particles)
  - [Set the sun](#sun), [the shadows](#shadows) and [the ambiance](#ambiances)
- [Film and export](#film-and-export)
  - [Work with two cameras](#two-cameras)
  - [Create a camera move in three steps](#preset-camera)
  - [Take a photo](#photo)
  - [Export a video](#export-window)
  - [Adjust colors and lens effects](#post-processing)
  - [Get the game's materials](#game-materials)
  - [Set the graphics quality](#graphics-quality)
- [Save, undo, customize](#save-undo-customize)
  - [Save and undo](#undo-redo)
  - [Change the shortcuts](#shortcuts)

**Reference**

- [Controls](#controls)
- [Going further](#going-further): detailed guide, command-line tools, architecture, decoded formats,
  limitations
- [License](#license)

## Download, build and run

1. Download `PlanetStudio-windows-x64.zip` from the
   [Releases](https://github.com/WowiLoveSchwepps/PlanetStudio/releases).
2. Unzip it anywhere and start `planet-studio.exe`.
3. Pick your PlanetSide 2 folder with **Browse…**: the game you already have is enough (see
   [below](#game-files)).

The interface is in English or French (**🌐 Langue / Language** menu).

To build from source, install a stable Rust toolchain, then:

```bash
cargo run --release -p planet-studio
```

<a id="game-files"></a><a id="installing-planetside-2-2019-version"></a>

## Game files

PlanetStudio does not ship any game files: it reads those of a PlanetSide 2 folder on your PC, and never
changes them. The game is free to play.

### With the current game (nothing more to download)

Start PlanetStudio, click **Browse…** and pick the folder where PlanetSide 2 is installed: it opens right
away. With Steam, it is usually `Steam\steamapps\common\PlanetSide 2`.

**With PlanetStudio 0.13.0 or older**, the window mentions the 2019 version, but the current game works there
too. Pick its folder under **Current game**, then the same one under **Game folder**: without the first one,
some maps get the wrong sky and lighting.

<a id="2019-version"></a>

### With the 2019 version (optional)

Download it if you want its characters, weapons and maps. It adds to the current game, or works on its own.
This copy never connects to the servers, and your usual install is not touched.

1. Add PlanetSide 2 to your Steam library, without necessarily installing it.
2. Open the Steam console: type `steam://open/console` in your browser's address bar, or in
   **Run** (Win + R).
3. In the console, type:
   ```
   download_depot 218230 218231 1787788619403479665
   ```
4. When it finishes, Steam shows the folder where it saved the files (in
   `Steam\steamapps\content\app_218230\depot_218231`). Move that folder wherever you like, for example
   `D:\Games\PlanetSide 2 (2019)`.
5. In PlanetStudio, open **File > Change game folder…**, pick that folder under **2019 version**, then click
   **Open**. (With PlanetStudio 0.13.0 or older: put it under **Game folder**, and the current game under
   **Current game**.)

## Updates

On startup, PlanetStudio checks whether a newer version exists. Nothing is installed without your
consent: a window lists the new features and bug fixes, then lets you **Update** or **Stay** on your
version. The check can be turned off in **Help > Check on startup**.

[More details](docs/guide.md#first-launch)

---

## Build your scene

<a id="asset-browser"></a>

### Browse the game's assets

About 7,600 actors and 12,700 models, sorted into characters, weapons, vehicles, base objects and
scenery. Search by name, hover to preview, double-click to add.

![Asset browser with a terminal preview](docs/img/en/asset-browser.webp)

[More details](docs/guide.md#asset-browser)

<a id="base-objects"></a>

### Add base objects

Terminals, shields, spawn tubes, generators, capture points… The game's servers place them, so they are
missing from the maps: add the ones you need, in the colors of any faction.

![TR, NC and VS shields](docs/img/shields.webp)

[More details](docs/guide.md#base-objects)

<a id="creating-a-soldier"></a>

### Create a soldier and change its skins

Pick a faction (TR, NC, VS or NSO), a sex, a class (MAX included) and a face. Then choose among the
game's 1,960 or so armors and helmets, listed under their in-game names, or roll the 🎲. The skins of a
soldier already in the scene can be changed at any time.

![Armor list of a TR Heavy Assault](docs/img/en/create-soldier.webp)

[More details](docs/guide.md#creating-a-soldier)

<a id="links-between-actors"></a>

### Attach a weapon or a piece of armor

Right-click a soldier and pick a weapon or a tool from the game: it takes it in hand, aiming or lowered. You
can also link any object to a bone, or merge a helmet or an armor piece with the body so that it follows
every pose.

![A weapon attached to the right hand](docs/img/en/links.webp)

[Weapons and tools](docs/guide.md#weapons-in-hand) · [Links](docs/guide.md#links-between-actors)

<a id="camos"></a>

### Apply a camo

One of the game's 160 or so patterns, with its scale, rotation, intensity and opacity. One click applies
it to every character.

![Desert camo on two soldiers](docs/img/en/camos.webp)

[More details](docs/guide.md#camos)

<a id="decals"></a>

### Apply a decal

More than 200 of the game's decals for the shoulder pads, on top of the camo.

![Decal on the shoulder pad](docs/img/en/decals.webp)

[More details](docs/guide.md#decals)

## Pose and animate

<a id="posing"></a>

### Pose a character

Click a joint, then turn or move it with the gizmo, or type the angles.

![Elbow rotation with the gizmo](docs/img/en/posing.webp)

[More details](docs/guide.md#posing)

<a id="pose-copy-paste"></a>

### Copy a pose, mirror it

`Ctrl+C` and `Ctrl+V` carry a pose from one character to another, `Ctrl+Shift+V` mirrors it. You can also
paste a whole animation or a position.

![Edit menu and mirrored pose](docs/img/en/copy-pose.webp)

[More details](docs/guide.md#pose-copy-paste)

<a id="ground-grid"></a>

### Turn and move the ground grid

Rotate the grid, align it with a character, or put it under its feet with `G`, even on a roof.

![Rotated grid and View menu](docs/img/en/grid.webp)

[More details](docs/guide.md#ground-grid)

<a id="moving-a-character"></a><a id="ground-and-walk"></a>

### Move a character and make it walk

Drag a character with the mouse: it stays on the ground, stairs and roofs included. Give it two
positions on the timeline and it walks or runs from one to the other, feet on the ground. The path shows
the distance, the time and the speed.

![Path of a walking soldier](docs/img/en/walk.webp)

[Moving](docs/guide.md#moving-a-character) · [Ground and automatic walk](docs/guide.md#ground-and-walk)

<a id="timeline"></a>

### Animate on the timeline

Every change sets a key at the current frame. Characters, camera, sun, ambiance and gunfire each have
their track; keys are dragged with the mouse and deleted with a right click.

![Timeline with its tracks](docs/img/en/timeline.webp)

[More details](docs/guide.md#timeline)

<a id="game-animations"></a>

### Use the game's animations

Running, shooting, reloads, deaths, vehicles, emotes: about 1,300 clips to preview on your character,
then write to the timeline as editable keys.

![Sprint previewed on a soldier](docs/img/en/animations.webp)

[More details](docs/guide.md#game-animations)

<a id="animation-blending"></a>

### Blend animations

Replace an animation or add one on top, with a weight and fades, on the whole body or half of it: the
legs of a run with a rifle stance above, for example.

![Blending settings](docs/img/en/blending.webp)

[More details](docs/guide.md#animation-blending)

<a id="fbx-animations"></a>

### Import Mixamo animations (FBX)

Drop an `.fbx` from [Mixamo](https://www.mixamo.com) onto the window: the animation is transferred to the
soldier's skeleton and behaves like a clip of the game.

![Mixamo dance on two soldiers](docs/img/en/fbx.webp)

[More details](docs/guide.md#fbx-animations)

<a id="group-dances"></a>

### Make a whole group dance

Create a troupe of 2 to 24 soldiers already dancing, or make every character in the scene dance: the
horse dance, or any FBX you imported.

![Troupe of seven dancers](docs/img/en/dances.webp)

[More details](docs/guide.md#group-dances)

## Combat and sound

<a id="shots"></a>

### Fire weapons

One click on **🔫 Shoot**, or a right click where you want to aim. Muzzle flash, smoke, casings, tracers,
recoil and impacts all follow, with the fire rate and effects of the game.

The same right click throws a **💣 grenade**: the gesture, the bounces and the explosion all follow.

![Gunfire and its settings](docs/img/en/gunfire.webp)

[More details](docs/guide.md#shots) · [Grenades](docs/guide.md#grenades)

<a id="impacts"></a>

### Add impacts

Right click on the ground, a wall or a rock: bullet holes, explosion scorches, knife cuts, tread
marks… 70 impacts from the game. The menu names the surface (metal, rock, dirt…) and first offers the
marks the game leaves on it.

![Impact menu and marks on a metal wall](docs/img/en/impacts.webp)

[More details](docs/guide.md#impacts)

<a id="footsteps"></a>

### Hear footsteps and gunfire

Gunfire, impacts and footsteps play the game's sounds, according to the distance, the direction and the
ground, in the view and in exported videos. The 🔊 button sets the volumes.

![Sound settings](docs/img/en/sound.webp)

[Footsteps](docs/guide.md#footsteps) · [Gunfire sound](docs/guide.md#shots)

## Maps, sky and light

<a id="map-scenery"></a>

### Load a place from a map

Indar, Amerish, Esamir, Hossin, VR… Click a place on the map, choose a radius: terrain, buildings, rocks
and vegetation load around your characters, with the lamps and animated effects of the game.

![Choosing a place on Indar](docs/img/en/map.webp)

![The Crown, on Indar](docs/img/crown.webp)

[More details](docs/guide.md#map-scenery)

<a id="sky"></a>

### Choose the hour, the sky and the fog

One slider goes from dawn to night: the sun or moon, the clouds, the planets and the light follow. Fog,
sun rays and lamps have their own settings.

![Sunset on Indar and Scenery menu](docs/img/en/sky.webp)

![Esamir sky at 7:00, 13:00 and 23:00](docs/img/sky-esamir.webp)

[More details](docs/guide.md#map-scenery)

<a id="water"></a>

### Walk through water

Seas, rivers and swamps are rendered as in the game. A character walking in the water leaves foam and
ripples, parts the algae and gets its outfit wet.

![Hossin swamp](docs/img/water.webp)

![Wake of a soldier running in the swamp](docs/img/wake.webp)

[More details](docs/guide.md#map-scenery)

<a id="particles"></a>

### Add snow, sand or leaves

Leaves on Hossin, sandstorm on Indar, snow on Esamir, butterflies on Amerish: the effect follows the map,
or you pick it. Density, size and wind are adjustable.

![Hossin, Indar and Esamir](docs/img/particles.webp)

[More details](docs/guide.md#map-scenery)

<a id="sun"></a><a id="ambiances"></a>

### Set the sun and the ambiance

Direction, height, color and strength of the sun, with ready-made presets (Studio, Noon, Morning, Sunset,
Night (moon)). The ambiance lights the scene with one of the game's panoramas. Both can be animated on the
timeline.

![View menu: ambiance, sun and shadows](docs/img/en/light.webp)

[Sun](docs/guide.md#sun) · [Ambiances](docs/guide.md#ambiances)

<a id="shadows"></a>

### Set the shadows

Characters cast shadows on themselves, on each other and on the ground, with an adjustable strength. In a
scenery, buildings and trees shade them too.

![No shadow, high sun, low sun](docs/img/shadows.webp)

[More details](docs/guide.md#shadows)

## Film and export

<a id="two-cameras"></a>

### Work with two cameras

A free camera to set up the scene, and the shot camera that films it. In the work view, a monitor always
shows what the shot camera sees; `C` switches between the two.

![Work view, shot camera and its monitor](docs/img/en/cameras.webp)

[More details](docs/guide.md#two-cameras)

<a id="preset-camera"></a>

### Create a camera move in three steps

Orbit, arc, spiral, push in, crane, still shot, or a camera on the character's helmet or shoulder (POV):
choose the character, the move and the framing, watch the live preview, press OK. The keys stay editable.

![Preset camera window](docs/img/en/preset-camera.webp)

[More details](docs/guide.md#preset-camera)

<a id="photo"></a>

### Take a photo

`P` saves the current frame as seen by the shot camera. The Image tab of the Export window sets the format
(PNG, JPEG, TIFF, WebP, BMP or TGA) and the size, up to 15360×8640.

![Export window, Image tab](docs/img/en/photo.webp)

[More details](docs/guide.md#photo)

<a id="export-window"></a>

### Export a video

MP4 (H.264 up to 4K, HEVC and AV1 up to 8K), GIF or image sequence, with sound. Resolution, frame rate,
bitrate and range are all adjustable. Nothing else needs to be installed, except ffmpeg for HEVC, which the
Export window can download.

![Export window, Video tab](docs/img/en/export.webp)

[More details](docs/guide.md#export-window)

<a id="post-processing"></a>

### Adjust colors and lens effects

Exposure, contrast, temperature, vignette, grain, sun flare, depth of field, motion blur… or a ready-made
look: Neutral, Cinema, Game (live).

![Post-processing window](docs/img/en/post-processing.webp)

[More details](docs/guide.md#post-processing)

<a id="game-materials"></a>

### Get the game's materials

Relief, gloss and glowing areas come from the game's own textures, down to the liquid metal of Auraxium
armors and tank treads that really roll.

![Helmet without and with its glowing areas](docs/img/materials.webp)

[More details](docs/guide.md#game-materials)

<a id="graphics-quality"></a>

### Set the graphics quality

Anti-aliasing, textures, shadows, bloom, occlusion, terrain, flora, water, with three presets. Photos and
videos use the best quality even if your view is set low.

![Graphics quality window](docs/img/en/quality.webp)

[More details](docs/guide.md#graphics-quality)

## Save, undo, customize

<a id="undo-redo"></a>

### Save and undo

`Ctrl+Z` and `Ctrl+Y` undo and redo, `Ctrl+S` saves the project in `Documents/PlanetStudio`.

[More details](docs/guide.md#undo-redo)

<a id="shortcuts"></a>

### Change the shortcuts

The **Help** menu gathers a getting started guide, the mouse controls, and every shortcut: click a key,
press the new one.

![Shortcuts tab of the Help window](docs/img/en/shortcuts.webp)

[More details](docs/guide.md#shortcuts)

---

## Controls

The camera flies like a spectator camera: hold the right mouse button to look around, and fly with
W/A/S/D. The 🚁 menu of the view sets the speed, sensitivity, inertia and vertical inversion.

Default keys (QWERTY positions):

| Action | Control |
|---|---|
| Look around (free flight) | right mouse button held (cursor hidden) |
| Fly | W/A/S/D, Q/E while holding the right button or PgDn/PgUp to go down/up, Shift = faster |
| Flight speed | right click + wheel, or the view's 🚁 menu |
| Step forward / back | wheel |
| Orbit around the target point | Alt + left click |
| Pan the view | middle click, or Alt + Shift + click |
| Play / pause | Space |
| Previous / next frame | Left / Right arrow |
| Set a key | K |
| Mark in / out | I / O |
| Add a marker | M |
| Rotation / translation gizmo | E / W |
| Frame the selection | F |
| Put the grid under the character | G |
| Work / shot camera | C |
| Photo from the shot camera | P |
| Copy / paste pose (mirrored) | Ctrl+C / Ctrl+V (Ctrl+Shift+V) |
| Undo / redo | Ctrl+Z / Ctrl+Y (or Ctrl+Shift+Z) |
| Delete the selected actor | Del |
| Save | Ctrl+S |

## Going further

- [Your first scene](docs/first-scene.md): from an empty scene to a video, step by step
- [Detailed guide](docs/guide.md): every feature in depth, with all its settings
- [Help](docs/help.md): what to do when something gets in the way, and questions before downloading
- [Current limitations and next steps](docs/guide.md#limitations)
- [Technical documentation](docs/technical.md): [command-line tools](docs/technical.md#command-line-tools),
  [architecture](docs/technical.md#architecture), [decoded formats](docs/technical.md#decoded-formats),
  [publishing a version](docs/technical.md#publishing-a-version)

## License

PlanetStudio is free software, distributed under the
[GNU GPL version 3 or later](LICENSE): you may use, study, modify and redistribute it, provided that
any redistributed version (modified or not) stays under the same license, with its source code. It
comes with no warranty.

The libraries it uses keep their own licenses (MIT, Apache-2.0, BSD, Zlib…). Their texts are included
with each Release in `THIRD_PARTY_LICENSES.txt`. PlanetSide 2 files are not part of the project and
belong to Daybreak Game Company.

PlanetStudio is not affiliated with Daybreak Game Company.
