# PlanetStudio

*[Version française](README.fr.md)*

An animation studio written in pure Rust, in the spirit of Source Filmmaker, that works directly with
PlanetSide 2 models (Forgelight engine). There is nothing to extract by hand: the software reads the
game's `.pack2` archives.

![TR soldier at rest](docs/soldat_repos.png) ![Posed TR soldier](docs/soldat_pose.png)

## Table of contents

- [Download, build and run](#download-build-and-run)
- [Installing PlanetSide 2 (2019 version)](#installing-planetside-2-2019-version)
- [Updates](#updates)
- [Features](#features)
  - Assets and characters: [asset browser](#asset-browser), [base objects](#base-objects),
    [creating a soldier](#creating-a-soldier), [links between actors](#links-between-actors),
    [camos](#camos), [decals](#decals)
  - Posing and animation: [posing](#posing), [moving a character](#moving-a-character),
    [impacts](#impacts), [shots](#shots), [footsteps](#footsteps), [ground and automatic walk](#ground-and-walk), [pose copy-paste](#pose-copy-paste),
    [ground grid](#ground-grid), [timeline](#timeline), [game animations](#game-animations),
    [animation blending](#animation-blending), [FBX animations (Mixamo)](#fbx-animations),
    [group dances](#group-dances)
  - Cameras and image: [two cameras](#two-cameras), [preset camera](#preset-camera),
    [photo](#photo), [post-processing](#post-processing), [Export window](#export-window)
  - Rendering and light: [game materials](#game-materials),
    [graphics quality](#graphics-quality), [sun](#sun), [shadows](#shadows),
    [ambiances](#ambiances)
  - Maps: [map scenery](#map-scenery) (terrain, flora, water, sky, fog, lamps, animated effects,
    particles)
  - Projects: [undo / redo, saving](#undo-redo)
  - [Controls](#controls)
- [Command-line tools](#command-line-tools)
- [Architecture](#architecture)
  - [Decoded formats](#decoded-formats)
- [Current limitations and next steps](#current-limitations-and-next-steps)
- [License](#license)

## Download, build and run

Windows builds are published in the
[Releases](https://github.com/WowiLoveSchwepps/PlanetStudio/releases): download
`PlanetStudio-windows-x64.zip` (its SHA-256 checksum is next to it in a `.sha256` file), unzip it
anywhere and start `planet-studio.exe`.

To build from source, install a stable Rust toolchain (edition 2021), then:

```bash
cargo run --release -p planet-studio
```

On first launch, PlanetStudio asks for the folder of the 2019 version of PlanetSide 2 (**Browse…**
button). It never searches your disk for the game on its own. The path is saved in
`%APPDATA%/PlanetStudio/config.json` and can be changed from **File > Change game folder…**.
PlanetStudio then indexes the file names once (about 77,000 names) and caches them in
`%APPDATA%/PlanetStudio/namelist.txt`.

The interface is available in English and French. On first launch, it follows the language of
Windows (French for a French Windows, English otherwise); change it any time from the
**🌐 Langue / Language** menu (the choice is saved in `config.json`).

## Installing PlanetSide 2 (2019 version)

PlanetStudio reads the files of the 2019 version of the game. It does not ship any game files:
everyone downloads that version from their own Steam account (PlanetSide 2 is free to play). This copy
is only used as a source of models; it does not connect to the servers, and your usual install of the
game is not touched.

1. Add PlanetSide 2 to your Steam library (free), without necessarily installing it.
2. Open the Steam console: type `steam://open/console` in your browser's address bar, or in
   **Run** (Win + R).
3. In the console, type:
   ```
   download_depot 218230 218231 1787788619403479665
   ```
4. When it finishes, Steam shows the folder where it saved the files (in
   `Steam\steamapps\content\app_218230\depot_218231`). Move that folder wherever you like, for example
   `D:\Games\PlanetSide 2 (2019)`.
5. Start PlanetStudio, click **Browse…** and pick that folder.

PlanetStudio is not affiliated with Daybreak Game Company. PlanetSide 2 and its content belong to
their respective owners.

## Updates

On startup, PlanetStudio asks GitHub whether a newer version exists in the
[Releases](https://github.com/WowiLoveSchwepps/PlanetStudio/releases). Nothing is installed without
your consent: a banner offers **Update**, **Later** or **Skip this version**. The update downloads the
archive, checks its SHA-256 checksum, replaces the executable, and takes effect on restart. The check
can be turned off in **Help > Check on startup**. A version built from source never updates itself.

Publishing a version: bump the version in `Cargo.toml`, then push a tag (`git tag v0.2.0`,
`git push origin v0.2.0`). The `.github/workflows/release.yml` workflow builds the program and
publishes the archive and its checksum.

## Features

- <a id="asset-browser"></a>**Asset browser**: about 7,600 actors (`.adr`) and 12,700 models
  (`.dme`), with search and categories (characters, weapons, vehicles, base objects, scenery).
- <a id="base-objects"></a>**Base objects** (a browser category, with a TR / NC / VS / neutral
  filter): about 570 terminals (equipment, vehicles, aircraft, warpgate), shields and IFF doors,
  spawn tubes, generators, capture points, gravity lifts… The game does not place them in the maps:
  the server spawns them, so the scenery loaded from a map does not contain them. You add them by
  hand, like a character.
  - Nearly 3,400 of these actors are not referenced by any client file, so their name is unknown.
    It is guessed from the files they reference (model, palette, textures), then checked against
    the index hash. The names found are kept in `%APPDATA%/PlanetStudio/namelist_acteurs.txt`.
  - The actor's `.dma` **palette** is applied: it gives the faction variants of a single model
    (red `TREquipmentTerminal.dds` screen on a `_TR` terminal, color of a shield). Its material
    too, when it keeps the same vertex layout: the VS female Heavy's mesh is shared, `Character` in
    the `.dme`, and the `…_Auraxium_Lod0.dma` palette is what makes it an Auraxium armor
    (`AuraxiumCharacter`).
  - **Force fields** (`ForceField*` materials: shields, IFF doors, warpgate dome) are translucent
    and glowing, in the faction color of their palette (TR red, NC blue, VS purple), with a
    hexagon grid that fades with distance. They cast no shadow.
  - **Ground fog**: the game has a fog sheet, `Common_Props_Vol_Fog` (search "vol fog"), that no
    map places. Add it like any actor, then move and scale it: a 112 m disk whose drifting fog
    thickens where the ground lies more than a meter below it and fades where it touches the
    scenery. Sink it into the terrain so that it fills a hollow or a valley.
  - The game's teleporters are only a particle effect (`TeleportTube_*.xml`), with no model:
    they are not available.

  ![TR, NC and VS shields](docs/boucliers_factions.png)
- <a id="creating-a-soldier"></a>**Create a soldier**: pick the faction (TR, NC, VS or NSO), sex,
  class and face. The software assembles armor, head and helmet, and merges their skeletons.
  As in the game, a full-face helmet (`<CoveredSlots name="CustomizationHead"/>` in its `.adr`,
  e.g. the TR infiltrator's hood) hides the head of the same character; the head comes back if
  the helmet is hidden or removed.
  NSO robots are called "Common" in the game files. A robot is made of three merged pieces: the
  body `Armor_Common_Male_Skins_Base`, the class armor `Armor_Common_Male_Skins_<class>_001` and
  the camera head `Helmet_Common_Male_All_Look001`. Searching for "nso" or "robot" finds them.
  - **MAX** ("MAX" class, male only, no face): the exosuit has its own skeleton. The body is
    `Armor_<faction>_Male_Max_Look001` (NSO robot: `Armor_Common_Male_MAX_Base`, the Defector,
    with the armor `Armor_Common_Male_Skins_MAX_001`; searching for "defector" finds it), topped
    with `Helmet_<faction>_Male_Max_Look001` (NSO: `Helmet_Common_Male_All_MAX_001`). An
    anti-infantry weapon is linked to each arm, on the `L_WEAPON` and `R_WEAPON` bones
    (`Weapon_<faction>_MaxAntiInfantryLeft001` / `Right001`); the NSO Defector keeps its hands,
    with no weapon. You can change a weapon, or link one to the Defector (another MAX weapon,
    `Weapon_*_Max*`) with a "bone" link. The Armor and Helmet lists offer the `Look001UpgradeNN`
    upgrades (Auraxium, Holographic…), the Havoc, Sigma, Darkstar… skins and the MAX helmets.
  - **Skins** (the panel's Armor and Helmet lists): every armor piece and every helmet in the game
    for the chosen faction, sex and class, about 1,960 models in all (`Look00x` armors,
    `Upgrade`, Auraxium, Holographic, Gold, biome variants, `Armor_<faction>_Skins_*` skins such
    as PS_AVA, Arbiter, Havoc or Operative; class helmets and `All` helmets, caps, special
    editions; for NSO robots, SecurityForce and Aurax armors and Bot, Operative… heads). Each list
    has a filter (several words allowed: "drakon lit") and the 🎲 button picks an armor and a
    helmet at random; ↺ goes back to the default soldier. An armor piece goes on top of the class's
    base suit, which keeps its boots and gloves. The "Base" class offers the armors of every class.
    MAX pieces only show up for the MAX class; `*_UI` interface models and female NSO helmets (the
    robot only has a male body) are not offered. The dance troupe keeps the default equipment.
  - **Game names**: armors and helmets show their official English name ("Heavy Assault Drakon
    Armor", "Commissar Cap"), read from your installation (`ClientItemDefinitions.txt` and
    `Locale/en_us_data.dat`). A variant without its own name takes the base armor's ("… (Lit)");
    models the game does not name keep a name made from the file. The file name stays visible in
    the tooltip and in the asset list, and the filters accept both.
  - **Changing the skins of an existing soldier** (inspector, Skins section): select the body or
    one of its pieces. The same Armor and Helmet lists, plus "None" / "No helmet" and 🎲, replace
    the piece merged onto the body. The new piece takes the body's camo and decal, and the
    replacement is undone with a single Ctrl+Z. The section appears for any actor whose body is a
    soldier's base outfit (`Armor_<faction>_<sex>_<class>_Base`, `…_StealthBase`, robot
    `Armor_Common_Male_Skins_Base`) or a MAX body (`Armor_<faction>_Male_Max_Look001`,
    `Armor_Common_Male_MAX_Base`).
- <a id="links-between-actors"></a>**Links between actors**:
  - *Bone merge* (like Source's bonemerge): head, helmet or armor pieces follow the parent
    actor's skeleton. Each bone with the same name takes the parent bone's deformation (world
    matrix × inverse bind), not its world matrix: about 290 pieces (`CommissarHat` caps,
    `Look005Upgrade*`…) come from a skeleton with different bind orientations, and used to come
    out rotated by 90° in front of the face.
  - *Attach to a bone*: for example a weapon on `R_WEAPON`.
- <a id="posing"></a>**Posing**: a rotation gizmo (one ring per local axis, plus a free rotation
  ring) and a translation gizmo. Angles can also be typed in the inspector. A bone is selected by
  clicking a joint or in the bone tree.
- <a id="moving-a-character"></a>**Moving a character with the mouse**: hold the left button on its
  body, then drag. It slides along the ground and stays under the cursor, even if a bone was
  selected (`Ctrl`: snapped to the grid cells, in the grid's orientation). A simple click always
  selects a joint. A right click on the ground in the view offers **➕ Add a soldier here**.
- <a id="impacts"></a>**Impacts**: the same right click, on any scenery surface (ground, wall,
  roof, rock), adds one of the game's impacts: bullet holes by material (concrete, metal, wood,
  glass, dirt…), explosion and grenade scorches, knife cuts, vehicle tread marks (aligned with the
  click direction), blown snow. The 70 impacts are grouped by family with their size; "Again"
  adds the last one again, "✖ Remove this impact" removes the one under the cursor, and the
  Scenery menu counts them and removes them all at once. Each impact gets a random frame and
  rotation, as in the game, stays stuck to the scenery, can be undone (Ctrl+Z) and is saved with
  the project. Rendering follows the game's `ProjDecal` shader: projection in a box, color and
  relief from the `DecalSheet` atlas, fading at the box edges, with distance and at grazing
  angles (the game only adds them in combat: no map contains any).
- <a id="shots"></a>**Shots**: an armed soldier fires with "🔫 Shoot" in the inspector (straight ahead of
  the barrel), or towards a point with a right click in the view: "🔫 Shoot here", or "🔫 Turn and
  shoot here" to face it first. One key on the timeline's "🔫 Gunfire" track gives everything else,
  always the same at a given frame: muzzle flash and its light, smoke, ejected casings, tracers,
  recoil and the impact on what is hit (scenery, ground or another character).
  - The key can be dragged, clicked to find its settings, or deleted with a right click. Settings:
    frame, number of shots, rate, spread, speed, recoil, material hit, tracer. All of it can be
    undone, is saved with the project and appears in photos and videos.
  - The effects, the fire rate and the recoil animation are the game's. The recoil is added to any
    pose, and the left hand stays on the gun. When several bursts of one soldier overlap, only the
    last one started moves the body.
  - The bullet holes on the scenery last as long as the timeline says: they are not added to the
    hand-placed impacts.
  - **Sound**: shots are heard during playback and in videos, with the game's sounds, from the
    displayed camera (the shot camera in an export): quieter with distance, replaced far away by
    their distant version, on the left or right according to their direction. An automatic weapon
    plays the sound the game made for its fire rate, then its end of burst. The "🔊" button next to
    "Loop" sets the playback volume or mutes it, with no effect on exports.
  - **Impact sound**: each bullet is heard when it lands, at the point it hits, with the sound the
    game gives to that material (metal, dirt, rock, snow, ice, wood, glass, flesh); VS weapons have
    their own. Rockets and grenades explode, with debris and echo, and switch to their distant
    version between 175 and 250 m. For a shotgun, one pellet in three is heard.
- <a id="footsteps"></a>**Footsteps**: whenever a soldier puts a foot down, the game's footstep is
  heard, in the view and in videos. Steps are read from the motion of the feet, so they work with the
  game's animations, the automatic walk, Mixamo imports, dances and hand-made poses.
  - The pace picks the sound: walk, run (from 2.5 m/s) or landing when both feet come down together. A
    MAX has its own footsteps, depending on its empire.
  - So does the ground: the map's soil on the terrain (dirt, grass or snow), shallow water, metal in
    buildings and without scenery. The "🔊" menu can force another ground (metal grate, rock, ice,
    wood…), set the footstep volume and turn footsteps off.
  - The footstep volume (200% by default) also applies to exports: at 100%, the game's own, a walk can
    barely be heard.
- <a id="ground-and-walk"></a>**Ground and automatic walk** (in the 🗺 Choose a map and a place…
  window):
  - **Characters stand on the ground**: a character dragged with the mouse stands on the scenery's
    relief: the terrain, and also building floors, stairs and roofs, walkways and rocks (not
    vegetation). It stays where it is on a slope steeper than the maximum (35° by default,
    adjustable from 5° to 80°).
  - A walk with root motion follows the ground and climbs steps one by one; a wall, a railing or
    furniture stops it, as does a slope that is too steep. Between two position keys set on the
    ground, the root follows the ground step by step instead of the straight line (it no longer
    goes under a staircase).
  - **Feet on slopes** (leg IK, applied for display): each foot rests on the ground under it, the
    pelvis lowers and the leg of the higher foot bends.
  - When going from A to B, the character turns toward B (just before leaving, or on the spot at
    A if it came from somewhere else).
  - **Automatic walk**: when a character goes from one position (key) to another at least 30 cm
    away, it faces where it goes and walks, or runs when fast (over 3 m/s), with the game's cycles
    (`ThirdPerson.mrn`), at the pace of the distance covered: its feet do not slide. It is
    computed for display, without writing keys: moving the destination changes the walk. An
    animation already set on its bones between the two positions takes precedence. The stance
    (the weapon or tool held while walking) can be chosen: rifle, pistol, rocket launcher,
    grenade launcher, medical kit or construction tool. The game's saw-toothed cycles are left
    out.
  - **Movement paths** (View menu): the work view shows the line each character follows on the
    ground from A to B, with chevrons in the direction of travel, a small circle at the start and
    a double circle at the destination. It climbs steps as the character does, fades where it has
    already been and follows B while it is dragged. It never appears in the shot, photos or videos.
  - **Travel time**: a label at B gives the distance, the time and the average speed. Above the
    game's sprint (6.5 m/s), the path turns red and the label suggests how long it would take, with
    buttons to arrive at a walk (2 m/s), a run (4 m/s) or a sprint: the arrival key is delayed, and
    the character's later keys (bones, attached parts and shots included) shift by the same amount. "Limit
    the characters' speed" (off by default) does it by itself when a character is dropped too far.
- <a id="pose-copy-paste"></a>**Pose copy-paste**: `Ctrl+C` copies the pose of the selected
  character, `Ctrl+V` pastes it on another character at the current frame (`Ctrl+Shift+V`:
  mirrored left / right). The same commands are in the Edit menu, in the inspector and in the
  right-click menu of a character in the Scene list. "Paste animation" copies every bone key, not
  just the current frame. "Paste position" puts the character at the place and in the orientation
  of the copied one (without touching its pose or scale). Between a man, a woman or a robot, the
  pose keeps the bone lengths of the character that receives it.
- <a id="ground-grid"></a>**Rotatable ground grid**: View > Grid > Rotation (drag, type an angle,
  15° steps), or "Align with the selected character". "Put under the selected character" (G key)
  puts the grid at its feet, on a roof or an upper floor; conversely, "Put the character at the
  center of the grid" brings its feet to the center of the grid (key at the current frame, without
  changing its orientation); "Height" adjusts it and "Origin" brings it back to (0, 0, 0). Angle
  and position are saved with the project.
- <a id="timeline"></a>**Keyframe timeline**: every change sets a key at the current frame. Three
  interpolations are available (smooth, linear, step). A click on a diamond puts the playhead
  exactly on its key (the nearest key to the mouse is taken, and the cursor changes on hover);
  keys move by dragging and are deleted with a right click, on all four tracks (actors, shot
  camera, sun, ambiance), with Ctrl+Z to undo. You can also key the whole pose, loop playback and
  change the frame rate. With in and out points set, playback loops between them (or stops on the
  out point when looping is off); camera recording keeps the full range.
- <a id="game-animations"></a>**Game animations** ("🏃 Game animations" tab): about 1,300 clips
  from `ThirdPerson.mrn` (running, shooting, reloads, deaths, vehicles, emotes…), with search and a
  category filter. A click previews the clip in a loop on the selected character. The "Write to
  timeline" button turns it into keys, with speed and repeat settings. You can also keep only a
  single pose. The resulting keys can then be edited by hand. With "Root motion", the clip's path
  is applied to the actor's position: a run really moves forward (about 4 m/s), a turn turns, and
  repeats follow each other end to end.
- <a id="animation-blending"></a>**Animation blending** ("Blending" section of the Animations tab):
  - *Replace*: the clip replaces the existing animation, with a weight from 0 to 1 and fade-in and
    fade-out lengths in frames;
  - *Add on top*: the clip is added on top of the animation already there. This is the mode of
    the game's "Additive" clips (recoil, aiming);
  - *Body part*: the whole body, the upper body (from SPINELOWER up) or the lower body. You can
    for example keep the legs of a run and put a rifle stance on the upper body.

  The mode and body part are chosen automatically from the clip's name (`_Additive`,
  `_PartialUpper`).
- <a id="fbx-animations"></a>**FBX animations (Mixamo)** (Animations tab, "🎞 FBX animations
  (Mixamo)" section): import an animation from [Mixamo](https://www.mixamo.com) and it is
  transferred onto the soldier's skeleton. When exporting from Mixamo, choose the *FBX Binary*
  format and *Without Skin* (30 or 60 fps does not matter). A *With Skin* export works too: the
  mesh is ignored, and of the file's two takes ("Take 001", empty, and "mixamo.com") the animated
  one is kept.
  - To import: drag the `.fbx` onto the window, click one of the suggested files (those in
    Downloads and in `Documents/PlanetStudio`), or paste its path, then "Import".
  - The imported clip behaves like the game's clips: looping preview, speed, repeats, weight,
    fades, body part, then "Write to timeline".
  - The hips (Hips) motion is kept, scaled to the soldier's leg length. For a walk or run in
    place, check *In Place* on Mixamo.
  - Mixamo bone names (`mixamorig:Hips`, `LeftArm`…) and Unreal ones (`pelvis`, `spine_01`,
    `thigh_l`, `upperarm_r`, `index_01_l`…, common on Sketchfab) are recognized. If the forearm or
    shin has another name (`upperarm_twist_01_r`, `RightUpLegTwist`), the parent of the hand or
    foot is used. Text (ASCII) FBX files are not read.
  - [Motifect](https://motifect.io) packs are recognized too: import the files from the
    `Animations` folder (FBX), not those from the `BVH` folder. Their walks and runs really move
    forward, there is no in-place version.

  ![Mixamo dance transferred onto a TR soldier](docs/anim_fbx_mixamo.png)
- <a id="group-dances"></a>**Group dances** (at the top of the Animations tab): pick the dance in
  the "Dance" list, either the horse dance or one of the imported FBX animations.
  - The "horse dance" is computed with inverse kinematics. The feet and hands are placed, and the
    skeleton follows. It has the bounce on every beat, alternating steps, fists crossed as if on
    reins, and the lasso above the head every 8 beats. Tempo and length are adjustable. It works on
    every character, NSO robots included.
  - An FBX dance is transferred onto each character's skeleton (male or female), and can be
    repeated several times in a row.
  - "Make dance": the selected character. "Make all characters dance": the whole scene dances at
    once.
  - "Create a troupe": 2 to 24 soldiers of mixed factions (TR, NC, VS, NSO), with varied classes,
    sexes and faces, placed in a V formation and dancing as soon as they load.
- <a id="two-cameras"></a>**Two cameras**, as in Source Filmmaker:
  - the *work camera* 🛠: free, for posing and setting up the scene, never rendered;
  - the *shot camera* 🎥: the one that takes the photo and the video. It always exists (still) and
    becomes animated as soon as it gets a key.

  Switch between them with C or the buttons at the top of the view. In "Shot" view, orbit, wheel,
  pan and F drive the shot camera; if it is animated, every move sets a key at the current frame.
  The displayed frame matches the exported image exactly (what is outside is darkened). In the
  work view, the shot camera is drawn (cyan pyramid) and a monitor at the top right shows what it
  films; a click on it switches to it. "📷 Put the shot here" moves the shot camera to the work
  view.
- <a id="preset-camera"></a>**Preset camera** ("🎞 Preset camera" button at the top of the view): a
  three-step window to create a ready-made camera move around a character.
  1. *Filmed character*: the selected character (or the only one in the scene; a head, a helmet or
     a weapon points to the body wearing it).
  2. *Move*: 360° orbit, 180° half orbit, 90° arc, rising spiral, push in / pull out, crane, or
     still shot (the camera is placed without moving).
  3. *Settings* (saved): framing (close-up on the face, close-up on the feet, medium shot, full
     shot, wide shot), field of view (the shot camera's, or set for the shot), distance (automatic:
     the one that gives the framing with that field of view; or set in meters), height (low angle,
     eye level, high angle, top view), starting side, direction, duration, smooth or constant speed
     (a 360° orbit at constant speed loops without a jolt), following the character if it moves,
     erasing the old camera keys (otherwise the move is inserted at the start frame, with a hard
     cut before and after), start frame (the playhead's frame when the window opens, editable).

  **Live preview**: while the window is open, the shot camera (Shot view, monitor and aiming
  pyramid in the work view) shows the shot computed with the current settings; changing a setting
  switches to Shot view. "▶ Play preview" plays it from its start. Nothing is written before OK:
  Cancel or closing the window restores the previous camera, and exports always use the real
  camera. Driving or editing the shot camera by hand pauses the preview until the next settings
  change.

  A summary says what will happen; **OK** writes exactly the preview's path onto the shot camera
  (one key every 10° at most, so the spline stays on the circle) and switches to Shot view: press
  Space to watch the move. The keys stay editable; Ctrl+Z undoes. "🗑 Erase all camera keys", at
  the bottom of the window, makes the shot camera still.
- <a id="photo"></a>**Photo** (P, or File > Take a photo): the current frame seen by the shot
  camera, with the settings of the Image tab of the Export window (format, name, size), up to
  15360×8640. Large images are rendered in tiles: a 4K image supersampled 3× or 4×, or an 8K one,
  no longer runs out of graphics card memory. The whole image is first rendered small: ambient
  occlusion finds what lies outside the tile there, otherwise each tile edge would suddenly get
  brighter near a character.
- <a id="post-processing"></a>**Post-processing** (View > 🎨 Post-processing…, saved in the project;
  the view, photos and videos use it):
  - color grading: exposure, tone mapping (original clipping, soft filmic that only softens the
    highlights, contrasty ACES, AgX), contrast, saturation, temperature and tint;
  - **game color grading by hour**: with a map's sky, the game's tone mapping and color grading
    table at the sky's hour (full day, sunset, night) replace the chosen tone mapping (see
    `<Post>` under "Sky" below);
  - lens: vignette, film grain (one grain per pixel of the exported image, changing on every frame
    of a video), lens dirt, sun flare and sharpness;
  - depth of field: focus on the camera's target (it follows the animated camera) or at a given
    distance, and background blur as a % of the image height (same result at any export size);
  - motion blur, from the game's shader: the scenery blurs with the camera's motion, characters
    and vehicles with their own (a subject the camera follows stays sharp). At 1, the length of
    one game frame at 60 fps. Shot view, photos and videos; in the work view, only animated
    actors;
  - three ready-made looks: **Neutral** (the image as rendered), **Cinema** and **Game (live)**.
    The last one uses the game's tone mapping and color grading by hour, plus +0.5 EV, matched on
    captures of Indar from the live server (desert, canyons, savanna at sunset). Contrast,
    saturation and tint stay neutral. The game does not clip the desert sand (the neutral studio
    burns it). It goes with the map's sky, fog and ambient light.

    ![Indar: studio before, studio "Game (live)" (version 0.4, with the old Reinhard), game](docs/comparaison_indar_live.jpg)
- <a id="game-materials"></a>**Game materials**: on top of the color (`_C`), rendering uses the
  game's maps:
  - `_N`, the relief (normal map): seams, plates, rivets;
  - `_S`, the gloss: metal, gloss and reflection occlusion;
  - the B channel of `_S`, the glowing areas: LEDs, emblems and weapon indicator lights.
    Their color is that of `_C` alone (no camo, no repeated detail); an LED painted dark and
    saturated (VS turquoise, TR red, NC yellow) is brought back toward full intensity, then pushed
    beyond the bloom threshold (×4): it glows like a neon, with a halo. Ambient occlusion does not
    darken these lights.
  - **Auraxium armors** (`Look001Upgrade02_Auraxium`): liquid metal as in the game, black chrome
    facing the camera, flames in the faction's colors on the edges (TR red, NC blue and gold, VS
    purple and turquoise), marbled and embossed, rippling with the timeline (the game shader's
    high-quality version). Auraxium weapons (`Weapon_*_Auraxium`), with their own settings, and
    the vehicles' Auraxium trims (`*_Attachment_LitTrim*_Auraxium`: Prowler, Sunderer, Galaxy,
    quad…) get the same metal. The ribs of the Biolab domes are gold.
  - **Tank treads** (`TankTread` material: Prowler, Vanguard, Lightning, Colossus): they roll as
    the vehicle moves along its position keys, forward or backward, without slipping on the
    ground; sliding sideways does not turn them.

  Relief and lights can be turned off in the Graphics quality window (and in capture mode with
  `--no-relief` and `--no-emissive`; `--emissive 1.5` sets their intensity).
- <a id="graphics-quality"></a>**Graphics quality** (View > ⚙ Graphics quality…), in the spirit of
  the game's options:
  - **anti-aliasing**: MSAA (off, 2×, 4× or 8× depending on the graphics card), **FXAA** on the
    final image (on top of MSAA, or instead of it) and **smoothed highlights** (sun highlights no
    longer shimmer on fine relief, curves and distant water);
  - viewport resolution (50 to 200%), shadows (off, low 1024 with sharp edges, medium 2048, high
    4096, ultra 4096 with softer edges);
  - textures (full resolution, or 1/2, 1/4, 1/8), texture relief and lights (with their intensity,
    0 to 3), brightness;
  - **bicubic filtering for close-ups**: where one texel covers several pixels, color, relief and
    gloss are filtered with Catmull-Rom instead of bilinear (no more diamonds or stair-step blur);
  - **texture sharpness**: in a supersampled image (export, view above 100%), finer texture levels
    are read (up to one mip level);
  - **bloom**: a halo around very bright areas (LEDs, emblems, weapon indicator lights);
  - **ambient occlusion**: darkening of hollows (armpits, folds, under plates), with its size;
  - **particles**: number of ambient particles (×0.5 to ×1.5, on top of the scenery's density);
  - **terrain**: distance up to which ground and rock detail is visible (60 to 350 m);
  - **flora**: on high quality, foliage edges are smoothed by MSAA ("alpha to coverage") and
    foliage stays full from afar; on low, the original sharp cutout;
  - **water**: on high quality, animated swell (following the timeline) reflecting the map's sky;
    on low, still ripples and the ambiance's reflection;
  - three presets: **Preview** (view at 75%, medium shadows, 1/2 textures, no occlusion, medium
    terrain and particles), **Balanced** (default) and **Final render** (ultra shadows and
    terrain).

  Photos and videos use "Final render" whatever the view quality (a box to uncheck to keep the
  view's quality), with adjustable supersampling: the image is rendered 2× (default), 3× or 4×
  larger, then scaled down. These settings are machine preferences, saved with the studio's
  configuration, not in the project.
- <a id="camos"></a>**Camos** (actor inspector, Camo section): none (original colors), the armor's
  default camo (TR: Digital, NC: African Forest, VS: Forest Greyscale) or one of the game's 160 or
  so patterns, with a search filter. Pattern scale and intensity are adjustable. The choice also
  applies to merged actors (head, helmet) and can be extended to all characters; it is saved in
  the project. Boots, gloves, belt, knee pads and emblems keep their colors, as in the game. The
  TR, VS and NSO infiltrator suits take no camo: their slot only contains `norm.dds` (a filler
  texture), and the mask of their `_N` does not follow the outfit's pieces (the pattern fell there
  in randomly cut patches). The NC one has its own (AfricanForest).
- <a id="decals"></a>**Decals** (actor inspector, Decal section): none, the armor's own (TR and
  NC: PowerHouse, NSO: NS logo) or one of the game's 200 or so decals (`Decal_*`), with a filter
  and opacity. It goes on the shoulder pads, as in the game, on top of the camo. Same propagation
  and saving as the camo.
- <a id="sun"></a>**Sun** (View menu): azimuth, height above the horizon, color and intensity,
  with five presets (Studio, Noon, Morning, Sunset, Night). A rayed disc shows its direction in
  the work view (can be turned off); it appears neither in the shot view nor in exports. The
  settings are saved in the project; "Studio" is the original lighting.
  The sun can be animated like the shot camera: "🔑 Sun key" (View menu, or "☀ Sun" in the
  timeline) sets a key at the current frame. Once it has keys, every sun setting (preset
  included) sets a key at the current frame. Keys appear on the "☀ Sun" track of the timeline:
  drag to move, right click to delete. After the last key is deleted, the sun stays where that
  key put it. Between two keys, the azimuth turns the shortest way; interpolation follows the
  timeline's choice (smooth, linear, step). Undo / redo covers sun keys.
- <a id="shadows"></a>**Shadows** (View menu): the sun casts the characters' shadows on
  themselves, on each other and on the ground. The ground is invisible and only shows the shadow,
  whose opacity is adjustable ("Ground shadow"). In a scenery, this opacity also darkens the
  scenery's ground under the characters' shadows (and not just the direct sunlight), where the
  sun reaches. Under a dense canopy (Hossin) or behind a building, a low sun (Morning, Sunset,
  Night) leaves the characters in the scenery's shadow: only the ambiance lights them, with no
  sun highlight. Unchecking "Scenery shades the characters" keeps them lit by the sun (movie
  lighting); the ground and scenery stay shaded. These settings are saved in the project; photos
  and videos use them.
- <a id="ambiances"></a>**Ambiances** (View menu > Ambiance): ambient lighting and reflections come
  from one of the game's panoramas instead of the studio's grey dome. To choose from: Indar
  (canyons), Indar (savanna), Amerish, Esamir, Nexus, the blue sky dome or the default outdoor
  ambiance. Indar has no `indar_ambient_c.dds`: its panoramas are named `indar_canyons_c.dds` (the
  one cited by the `<Probe>` of `sky_Indar.xml`) and `indar_highlands_c.dds` (highlands, savanna
  trees). Orientation (panorama rotation) and intensity are adjustable, and the ambiance is saved
  in the project. Intensity also works in Studio mode (dome and fill light), which lets you darken
  a night scene. The background color (view, photos, videos) is set in the same section; it is
  saved in the project ("↺" goes back to the original grey).
  Orientation, intensity and background can be animated like the sun: "🔑 Ambiance key" in the
  menu, then every setting sets a key at the current frame. Keys appear on the "🌄 Ambiance" track
  of the timeline (drag, right click). The choice of panorama itself is not animated.
- <a id="map-scenery"></a>**Map scenery** (Scenery menu > "🗺 Choose a map and a place…"): the
  buildings, props, rocks and vegetation that the game places on Indar, Amerish, Esamir, Hossin,
  VR, the tutorial and `quickload`.
  - The map overview is assembled from the terrain tiles; objects are marked in orange to spot
    the bases. A click picks the place, the wheel zooms.
  - Everything within the chosen radius (30 to 1,000 m) is loaded in the background, with or
    without vegetation. The place becomes the scene's origin, where the characters are.
  - Vegetation includes the ground flora, placed by the game plant by plant (grass, ferns,
    bromeliads, cattails, water lilies on Hossin's water, Amerish pebbles…) with each plant's own
    tint. As in the game, it follows the camera: it is placed up to 150 m around the work view and
    the shot camera (and the export's camera), wherever they go, and placed again when one moves
    20 m away.
  - The game's terrain is loaded with the scenery ("Terrain" box): detailed relief (one point every
    2 m, textures at 25 cm per pixel) within the radius, coarser (8 m) up to the horizon, at
    2.5 km. The terrain height at the chosen place is brought to the grid: the characters have
    their feet on the ground. Uncheck "Automatic ground height" to set it by hand (on a roof or a
    Biolab pad, for example): on scenery already loaded at that place, scenery, terrain and fog
    shift live while you drag the value, without reloading. Without terrain, it is estimated from
    the objects placed near the place.
  - The ground gets the fine relief stored in the terrain textures (one normal every 25 cm, more
    precise than the mesh) and, up close (up to about 110 m, adjustable with the terrain quality),
    the detail texture of its ecosystems, blended to the meter as in the game: dry or green grass,
    packed dirt, track, pebbles, rock… The blend follows the game's shader (`Terrain5LayerLod`,
    read from its DX11 shaders): each detail keeps its color (grass blades, gravel), its relief
    and its specular (shiny ice and mud, matte dirt), bounded by the ecosystem's settings in the
    `.zone`. It is projected onto the plane the slope faces most (top or side), fading to a
    second plane only near edges: Esamir's ice cliffs keep their spikes, without streaks. Between
    two ecosystems, the blend height makes pebbles and tufts break through before the hollows,
    with each ecosystem's own contrast: the boundary is cut out, not faded. The tint the game
    puts on the detail (a color per vertex, missing from the chunks) is recovered from the
    terrain's baked color: near or far, the ground keeps the same average color.
  - Scenery water (Biolab streams, Amerish pools, Hossin swamps, Indar's sea…) is rendered as a
    dark surface reflecting the map's sky, with an animated swell ("Water" quality high), or the
    ambiance with still ripples (low quality). It is **transparent** as in the game
    (`Water2013` shader, read from its DX11 shaders): the bottom, pebbles and submerged grass show
    through, the water darkens with depth (opaque at 25 m deep) and fades out over the last
    centimeters at the shore. The swamps' algae stay opaque. Under the surface, the sea and the
    rivers take the color the game gives them, with the bottom's **caustics** (and their glints
    at sea), and the sea has its **foam** along the banks. The bottom seen through ripples
    slightly (**refraction**), mostly near the camera.
  - **Hossin and Amerish swamps** (`SwampWater` material) use the game's textures: the marbled
    yellow-green algae mat (`Hossin_Props_Water_Algae_OC.dds`) with its bubble grain
    (`water_foam_algae_C.dds`), the dark, murky water between the algae, the game's ripples and
    swirls (`water_ripple.dds`, `water_twirl90.dds`) gliding with the timeline, and rings in the
    water (drops, fish) that appear and spread here and there on open water ("Water" quality
    high).

    ![Hossin swamp](docs/eau_hossin.png)
  - **Walking in water**: a character moving through the scenery's water (up to 1.6 m deep)
    stirs it as in the game. Behind its legs, the water is churned: milky, covered with foam
    patches that thin out and settle in two or three seconds, with eddies. Rings leave its legs in
    step with its footsteps and spread (a V-shaped wake when it runs). In swamps, it parts the
    algae: the open channel, edged with a ridge of pushed-back algae, slowly closes again (about
    ten seconds). Standing still, it only leaves a small clearing in the algae and faint rings.
    Its outfit is wet below the waterline, darker and glossier, and higher up when it runs
    (splashes). The wake is replayed from the timeline: playback, photos and videos give the same
    one, at any frame.

    ![Soldier running in the Hossin swamp](docs/sillage_hossin.png)
  - Scenery is drawn with instancing (one matrix per object, one draw call per model) and casts
    its shadows on the characters. "Scenery shadows over" sets the area covered by the shadow map.
    Foliage is cut out by its texture's alpha.
  - The map's sky (the dome painted by the game for each continent) is drawn behind the scenery.
    In the Scenery menu, "Map sky" shows or hides it, and the "hour" slider picks the time of day:
    night, dawn, full day or sunset.
  - The sky also has its **celestial bodies** and **clouds**, read from the game files for each
    map: the sun's disc (the moon at night), the planets (Esamir's big blue planet and green one,
    Indar's…), star fields that light up at night, and the game's cloud layer (animated cumulus and
    stratus, lit by the sun, with a bright rim against the light). Esamir has its **aurora** at
    night, with the game's meshes and shader. The sun's disc follows the studio's light: it stays
    where the shadows are, even with a sun set by hand or animated. Clouds drift with the
    timeline. As in the game, the cumulus clouds **cast shadows on the ground**: their patches
    move over the scenery and the characters, darker or lighter depending on the map and the hour.

  ![Esamir sky at 7:00, 13:00 and 23:00](docs/ciel_esamir.png) ![Indar sky at 7:00, 13:00 and 23:00](docs/ciel_indar.png)
  - With "The sun follows the hour" (checked by default), the hour also sets the sun as in the
    game: direction, color and strength (the moon, bluish and faint, at night), as well as the
    ambient light. The terrain therefore gets darker at night. If the sun is animated, a key is
    set at the current frame. Uncheck to set the sun by hand.
  - With the map's sky shown, the Noon, Morning, Sunset and Night (moon) sun buttons put the sky
    at 13:00, 7:00, 20:00 and 0:00 (sun following the hour): dome, moon, fog and color grading go
    with the light. "Studio" stays a manual setting.
  - **Ambient light from the sky** (Scenery menu, checked for a new scenery): ambient light and
    reflections come from the map's sky at the chosen hour (dome, the continent's distant relief,
    haze), instead of the ambiance from the Lighting menu, whose intensity is the only thing that
    still counts. Projects saved before this setting keep their ambiance.
  - "Fog" uses the map's fog with the game's formula: denser near the ground, it takes the sky's
    color in the viewing direction and the sunlight it scatters (orange dust on Indar, pink haze at
    sunset on Esamir). In the distance, the scenery fades into the sky before the edge of the
    loaded terrain. The "density" slider makes it thicker or lighter.
  - "Sun rays" (the game's "Fog Shadows"): the sunlit haze is cut by the shadows of trees,
    buildings and characters, within the scenery shadows area ("Scenery shadows over" setting).
    At 1×, it is the game's rendering; above that, the air lights up more. Without fog, the air
    alone makes the beams.
  - **Sun halo** when low: the sky brightens around the sun at sunrise and sunset, on maps whose
    sky provides it (`<Lens><Haze SunStr>`: Amerish, Esamir, Nexus).
  - "Clouds, haze and ground": amount of cumulus and stratus, cloud brightness, terrain colors,
    the haze's share of the sky light (1× everywhere: the game).
  - On Indar, the **Personal Indar look** button applies the settings made in PlanetSideLocal
    (brighter, warmer image, denser haze, big cumulus, more colorful ground); **As in the game**
    removes them. Both also set the exposure and temperature of the post-processing.
  - **Scenery lamps** (Scenery menu): the lamps, neons and spotlights that the game places on the
    map light the ground, buildings and characters around them, mostly visible at night (the Tech
    Plants' track under its arches, for example). The 128 closest to the camera among those
    lighting the view count (those at the limit fade in and out), without shadows (their ranges are
    short: 10 m median). The "strength" slider boosts or dims them; the setting is saved in the
    project.
  - **Plants in the wind**: trees, bushes, ferns and grass sway. Each vertex's weight comes from
    the game (vertex color of foliage and trunks: zero at the base, up to 0.4 in the crowns; by
    height for the ground flora's grass), the rhythm from the map's wind (`<Wind><Sway>` of its sky:
    gusts every 90 m moving at 14 m/s on Indar, Amerish and Hossin, wider and faster on Esamir).
    The motion is the game shaders': a 3D noise drifting in the wind. Shadows follow. The motion
    follows the timeline (playback, photos and videos are identical). The "wind" and "wind
    direction" sliders of the Particles menu set its strength (0: still plants) and direction,
    even without particles.
  - **Red beacons**: communication antennas and outpost towers have their obstruction lights,
    read from the game's effects (`Lights_CommunicationEquip_*_red.xml`,
    `Lights_OutpostTower_red.xml`): a red dot at the top of the mast and at the end of the arms,
    which lights up for half a second every second and a half and grows with distance to stay
    visible from afar (up to 800 m). When the scenery effects are shown, the game's original lights
    play instead.
  - **Scenery effects** (Scenery menu, checkbox): the animated effects the game plays on the map,
    read from its files (`.fxd` and `.xml`): gravity lifts, jump pads, ammo depots, holograms,
    Esamir's geysers and spores, the Hardline plume, Hossin's bulbs and leaves, Amerish
    waterfalls, smoke, sparks, insects, sand and snow blown along the ground… Their lights light the
    scene. They follow the timeline: the view, photos and videos show the same thing. The box is
    checked for a new scenery, and unchecked in projects saved before this option, which keep
    their look.
  - **Glowing materials**: the holographic screens of consoles and monitor walls
    (`BumpRigidHologram*`), plain bulbs (`SimpleEmissive`) and the grid of the Biolab tanks
    (`GlowBlend*`) add their light instead of being lit like a matte surface; black is transparent
    there. The panels of warpgates and of Esamir's corrupted trees (`Glow`) are opaque and dark,
    crossed by pulses that follow the timeline, as in the game. All of them follow the intensity of
    the emissive areas (graphics quality).
  - **Shields**: the domes of warpgates and bases (`ForceField`) have their animated lightning and
    their glow where they touch the scenery, and IFF doors their glass tinted in the faction's
    color (`ForceField_planar`), as in the game's shaders. So do the VR shooting range's shield and
    the beam of Esamir's antennas (`AdditiveGlow`). The scenery seen through shields ripples
    (**distortion**), mostly on their grazing edges. They move with the timeline, and actors added
    to the scene get the same rendering.
  - The scenery can be hidden or removed from the menu, and it is saved in the project.
  - **Ambient particles** (Scenery menu > Particles): green leaves falling and twirling on Hossin,
    sandstorm on Indar (dust clouds along the ground, grains flying in streaks, dry twigs), snow
    on Esamir (near and far flakes, snow blown along the ground), glowing green butterflies on
    Amerish (they flap their wings, circling a few meters above the ground, and glow at night).
    "Auto" uses the effect of the displayed scenery's continent; an effect can also be forced,
    even without scenery. Density, wind strength and direction, and size are adjustable; everything
    is saved in the project.
    - The textures are those of the game's effects (`leaves_strip_02.dds`, `Sand.dds`,
      `leaves_desert.dds`, `snow_strip.dds`, `smoke_mist.dds`, `Bugs_Butterflies_strip.dds`), and
      sizes and speeds follow the orders of magnitude of their `.xml`
      (`Leaves_green_HossinTreeBig_30m_loop`, `Sand_GroundCover`, `Leaves_Desert_Blowing`,
      `Snow_Blowing_01`, `Nexus_Snow_Standard_01`, `Bugs_Butterflies_01`).
    - Particles follow the timeline's time: they move during playback, are frozen on a still
      frame, and the video export shows exactly the same ones.
    - They are lit by the sun and the ambiance, receive the scenery's shadows and take the map's
      fog. They do not know what is inside or outside: it also snows under a roof (choose "None"
      for an indoor scene).

  ![Leaves on Hossin](docs/particules_hossin.png) ![Sandstorm on Indar](docs/particules_indar.png)
  ![Snow on Esamir](docs/particules_esamir.png)

  ![The Crown, Indar](docs/decor_crown.png) ![Inside an Indar base](docs/decor_base.png)
  ![Hossin to the horizon](docs/decor_hossin.png) ![Indar overview](docs/carte_indar.png)
- **Poses**: copy, paste and paste mirrored (left ↔ right).
- <a id="undo-redo"></a>**Undo / redo**, and projects saved as `.psproj` (JSON) in
  `Documents/PlanetStudio`.
- <a id="export-window"></a>**Export window** (🎬 Export button of the view, or File > Export), in
  the spirit of Adobe Media Encoder: settings on the left, shot camera preview on the right
  (post-processing included), time bar and transport (start, previous frame, play / pause, next
  frame, end), file summary and export button at the bottom. Settings are kept from one session
  to the next.
  - **Shot format**: the shot camera has its own format (width × height, saved in the project,
    1920 × 1080 by default), set with the `▭ 1920×1080` button of the 🎥 Shot bar or in the "Shot
    camera" section of the Export window: 720p, 1080p, 1440p, 4K, ultrawide 21:9, cinema 2.39:1,
    vertical 9:16, square, portrait 4:5, photo 3:2, A4, or custom (aspect ratio can be locked). It
    sets the frame of the "Shot" view and the aspect ratio of every image; videos and photos are a
    multiple of it (×0.5 to ×4, or a free width): for example a ×1 video in 1080p and a ×2 photo in
    4K, with the same framing.
  - **Video tab** — formats: H.264 (MP4, up to 4K), AV1 (MP4, up to 8K), animated GIF, image
    sequence (PNG, JPEG, TIFF, WebP, BMP, TGA); size: a multiple of the shot format (×0.5, ×1,
    ×1.5, ×2, ×3, ×4) or a free width; frames per second: the project's, or 10, 12, 15, 23.976, 24,
    25, 29.97, 30, 50, 59.94, 60, 119.88, 120 (the animation is resampled, its length does not
    change); bitrate: CBR, 1-pass VBR, 2-pass VBR, CRF, with target and maximum bitrate (H.264);
    range: whole timeline, in / out (markers set under the preview, draggable, saved in the
    project and visible on the timeline) or custom.
  - **Image tab**: the current frame, as PNG, JPEG (adjustable quality), TIFF, WebP, BMP or TGA;
    file name, automatic numbering so nothing is overwritten, size as a multiple of the shot
    format (×2 by default), post-processing and render quality in the window.
  - **Sound** of gunfire and footsteps (Options section, on by default): a 192 kbit/s stereo AAC track in MP4 files,
    encoded by Windows (or by ffmpeg when it encodes the video); a `.wav` file next to an image
    sequence. A GIF has no sound, and a range with nothing to hear gives a video with no audio track. If
    Windows' AAC encoder is missing ("N" editions), the sound is written to a `.wav` file alongside.
  - In Rust, without ffmpeg: H.264 with OpenH264 (built from its sources, High profile), AV1 with
    rav1e, MP4 muxing written by hand. 2-pass VBR sets the frames aside in a temporary file next
    to the video (deleted at the end): an analysis pass measures the complexity of each second,
    and the second pass distributes the bitrate accordingly. ffmpeg (with GPU encoders) can be
    used instead if you choose to download it; it is never installed silently.

### Controls

The **Help** menu opens a window with three tabs: *Getting started* (six steps, with the keys
currently set), *Mouse and cameras*, and *Shortcuts*, where every key can be changed: click the key,
then press the new one (Esc cancels, right click clears). Each action accepts two keys; a key already
used is removed from the other action. The settings are saved in
`%APPDATA%/PlanetStudio/config.json`. Movement keys are read by their position on the keyboard
(W/A/S/D on QWERTY = Z/Q/S/D on AZERTY).

The camera flies like a drone or a game's spectator camera: hold the right mouse button to look
around, and use W/A/S/D to fly in the direction you look. Flight speeds up and slows down smoothly.
The 🚁 menu at the top of the view sets speed, mouse sensitivity, inertia and vertical inversion
(saved in the configuration).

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
| Rotation / translation gizmo | E / W |
| Frame the selection | F |
| Put the grid under the character | G |
| Work / shot camera | C |
| Photo from the shot camera | P |
| Copy / paste pose (mirrored) | Ctrl+C / Ctrl+V (Ctrl+Shift+V) |
| Undo / redo | Ctrl+Z / Ctrl+Y (or Ctrl+Shift+Z) |
| Delete the selected actor | Del |
| Save | Ctrl+S |

## Command-line tools

`flcli` is used to explore and extract assets:

```bash
cargo run --release -p flcli -- list .. prowler
cargo run --release -p flcli -- extract .. Armor_TR_Male ./extracted
cargo run --release -p flcli -- info .. Armor_TR_Male_HeavyAssault_Base.adr
cargo run --release -p flcli -- obj .. Armor_TR_Male_HeavyAssault_Base.adr soldier.obj
```

The studio also has a windowless render mode, useful for tests and thumbnails:

```bash
planet-studio --capture <game_folder> output.png Armor_TR_Male_HeavyAssault_Base.adr Head_Male_Caucasian.adr --pose R_ELBOW=0,0,70 --yaw 30
```

Some option values are French words, as written below (`apercu`, `equilibre`, `coucher`…).

- A model followed by `@BONE` is linked to that bone of the first model instead of being merged
  (MAX weapons: `Armor_TR_Male_Max_Look001.adr Weapon_TR_MaxAntiInfantryLeft001.adr@L_WEAPON`).
- For a close-up, `--zoom 4 --aim 0.35` brings the camera closer and raises the aim by 35 cm.
  `--light 1,-0.3,-0.35` changes the light direction (useful to judge relief under grazing
  light).
- `--no-shadows` turns shadows off and `--ground-shadow 0.4` sets the ground shadow's opacity.
  `--actors-lit` stops the scenery from shading the characters (they keep the sun under the
  trees).
- Quality: `--quality apercu|equilibre|final`, `--msaa 1|2|4|8`, `--fxaa`, `--no-specular-aa`,
  `--flora-quality basse|haute`, `--water-quality basse|haute`,
  `--terrain-quality basse|moyenne|haute|ultra`, `--shadow-quality off|low|medium|high|ultra`,
  `--brightness 1.2`, `--supersample 2`, `--bloom 1.5`, `--ao 0.8`, `--ao-size 0.1`,
  `--no-bloom` and `--no-ao` (capture: "Balanced" without supersampling by default),
  `--texture-sharpness 0.5` and `--no-bicubic`.
- Post-processing: `--look neutre|cinema|jeu`, `--exposure 0.5`, `--tonemap aucun|doux|aces|agx`,
  `--contrast 1.1`, `--saturation 1.2`, `--temperature 0.3`, `--tint 0.5`, `--game-grading` (or
  `--no-game-grading`, the game's color grading by hour), `--vignette 0.3`, `--grain 0.2`,
  `--lens-dirt 0.5`, `--sun-flare 0.6` (and `--flare-zoom 1.5`), `--sharpen 0.5`, `--dof auto` (or a distance in meters) and `--dof-blur 1.5`.
- Sun: `--sun-preset coucher` (or `studio`, `midi`, `matin`, `nuit`) picks a preset sun;
  `--sun 70,20` (azimuth, height), `--sun-color 1,0.8,0.6` and `--sun-int 1.2` fine-tune it.
  `--light` still wins to give a raw direction. `--sun-key 0:midi --sun-key 90:coucher` animates
  the sun (a preset, or `FRAME:azimuth,height[,r,g,b[,intensity]]`); with `--video`, every frame
  has its own sun, and a still image takes the one at `--time` or `--bake-frame`.
- Ambiance: `--amb-key 0:1 --amb-key 150:0.25` animates the ambiance intensity
  (`FRAME:intensity[,rotation[,r,g,b]]`, the last three numbers giving the background);
  `--background 0.02,0.02,0.05` sets the background. `--ambiance esamir` (or `studio`, `indar`,
  `indar-savane`, `amerish`, `nexus`, `dome`, `exterieur`) picks the ambiance, with
  `--ambiance-rot 90` and `--ambiance-int 1.5`. The `AMBIANCE_PNG=pano.png` variable saves the
  built panorama.
- Camo and decal: `--camo defaut` (or `aucun`, or a texture name such as `Woodland_TC`) dresses
  every character, with `--camo-scale 6` and `--camo-int 0.8`. `--decal defaut` (or `aucune`, or a
  name such as `Decal_AGONcyan_128`) applies a decal, with `--decal-opacity 0.8`. `--tread 0.5`
  rolls the vehicles' treads as if they had moved 0.5 m forward.
- Scenery: `--decor Indar:139,-2376,250` loads a map's scenery around the game point (x, z),
  within a 250 m radius. `--no-flora` removes vegetation, `--no-terrain` the terrain,
  `--decor-ground 218.9` forces the ground height and `--decor-shadow 300` the shaded area.
- Sky: `--sky-hour 21` picks the map's sky (hour from 0 to 24) and `--no-sky` removes it. Without a
  `--sun*` option, the sun and the ambiance also follow that hour. `--no-fog` removes the fog and
  `--fog-density 2` doubles it; `--no-sky-light` keeps the `--ambiance` ambiance instead of the
  sky's; `--indar-perso` (after `--look`) applies PlanetSideLocal's Indar look. The
  `CIEL_PNG=pano.png` variable saves the ambiance taken from the sky. `--sky-file sky_Indar.xml`
  imposes a sky file on the map, for instance one extracted from another version of the game: the
  files it includes are read next to it when present, its textures always come from the game.
- `--decor-lights 0` turns off the scenery lamps (`--decor-lights 2` doubles them).
  `--no-effects` removes the scenery's animated effects (`EFFETS=1` lists them). `--no-sun-rays`
  removes the sun rays and `--sun-rays 2` strengthens them.
- Particles: `--particles neige` (or `auto`, `aucune`, `feuilles`, `sable`, `papillons`) picks the
  ambient particles ("auto" by default, from the scenery's continent), with
  `--particles-density 2`, `--particles-size 1.5`, `--wind 2` (wind strength) and `--wind-dir 90`
  (direction, in degrees; 0 = +X). They are taken at the instant of `--bake-frame` (or `--time`),
  at 30 frames/s.
- Impacts: `--impact Scorch_Explosion_lg:12,-30` adds an impact on the scenery, straight below the
  studio point (x, z); `--impact NAME:x,y,z,dx,dy,dz` adds it where the ray from (x, y, z) in
  direction (dx, dy, dz) hits a surface (repeatable option).
- Shots: `--fire 0,1.4,30,5` makes the first weapon of the scene fire 5 shots at the studio point
  (x, y, z) from frame 0; a fifth value sets the material hit (`METAL`…). The instant shown is that
  of `--bake-frame` or `--time`, and `--video` renders the whole burst.
- Footsteps: `--steps auto` adds them to `--video` (or `--steps SNOW` to force a ground).
- Without an asset, only the scenery is rendered. `--eye x,y,z`, `--target x,y,z`, `--fov 40` and
  `--size 1280x720` set the camera and the image size.

```bash
planet-studio --capture <game_folder> crown.png --decor Indar:1098,64,300 --eye 150,90,150 --target 0,0,0
flcli carte <game_folder> Indar indar.png     # overview, objects as dots
flcli zone <game_folder> Indar Biolab         # placed actors and instance counts
flcli terrain <game_folder> Indar 0 0         # .cnk1 chunks around (0, 0), coordinate frame check
flcli normales <game_folder> Amerish 0 0      # convention of the normals stored in the textures
flcli melange <game_folder> Indar 0 0         # ecosystem blend maps (PNG), checked against the flora
flcli eco <game_folder> Indar 15              # where green grass grows (ecosystem 15)
flcli teinte <game_folder> Amerish -16 12     # a chunk's vertex normals, average color of its quarters
flcli zone <game_folder> Indar @2342,-2079,8  # actors with an instance less than 8 m from the point
flcli png <game_folder> snow_strip.dds snow.png   # decodes a texture to PNG
flcli sons <game_folder> WPN_Carbine_TR sounds\  # decodes game sounds (.fsb) to WAV
flcli versions <game_folder> sky_amerish.xml copies   # every copy of an asset in the archives
flcli audit <game_folder> Hossin              # the scenery's actors, textures, effects and materials
flcli materiau <game_folder> GroundFog        # models with a material of this definition
flcli cherche <game_folder> vol_fog adr xml   # assets whose content contains the text
```

A Mixamo FBX animation transferred onto a soldier (here frame 110, at 30 fps):

```bash
planet-studio --capture <game_folder> output.png Armor_TR_Male_HeavyAssault_Base.adr Head_Male_Caucasian.adr --anim Dancing.fbx --bake-frame 110
```

Contents of an FBX (hierarchy, rest positions and mid-animation positions):

```bash
cargo run --release -p flcli -- fbx Dancing.fbx
```

## Architecture

```
crates/forgelight   library that reads the game's formats
  pack.rs           .pack2 archives (CRC64 index, zlib)
  namelist.rs       file name reconstruction (and guessed names of unreferenced actors)
  dme.rs            DMOD v4 models and DMAT materials (index size: the high bit is a flag)
  materials.rs      materials_3.xml (vertex layouts)
  model.rs          vertex, weight and bone decoding
  fsb.rs            game sounds (.fsb): FMOD FSB5, IMA ADPCM
  skeleton.rs       bone names, hierarchy, poses
  adr.rs            actors (.adr)
  morpheme.rs       Morpheme networks (.mrn): skeleton, tables, NSA clips
  fbx.rs            binary FBX skeleton animations (Mixamo exports)
  dds.rs            BC1 to BC7 textures (color in sRGB, _N and _S maps in linear)
  tga.rs            TGA images (ambiance domes)
  zone.rs           maps (.zone): ecosystems, placed objects and lights, tiled overview
  terrain.rs        terrain (.cnk1 to .cnk5): quarters, world mesh, height at a point
  lzham.rs          LZHAM alpha decompression (zlib wrapper), in pure Rust
  decals.rs         the game's impact table (EffectDefinition, unnamed asset read by its hash)
crates/flcli        command-line tool
crates/studio       the editor (eframe/egui + wgpu)
  render.rs         off-screen skinned rendering, MSAA 1 to 8×
  environment.rs    ambiances: game panoramas, spherical harmonics, reflections
  camo.rs           camos: pattern catalog, per-actor settings
  decal.rs          decals: catalog, per-actor settings
  impacts.rs        impacts on the scenery (ProjDecal): catalog, random draw, shader data
  gunfire.rs        shots: weapons, the game's effects and fire rates, trajectories, recoil
  sound.rs          sounds: the game's events, distance and direction, mixing
  footsteps.rs      footsteps: foot contacts, pace, ground material
  player.rs         sound playback in the view, in step with the timeline
  aac.rs            MP4 audio track: Windows' AAC encoder (Media Foundation)
  skins.rs          soldier skins: the game's armors and helmets by faction, sex and class
  decor.rs          map scenery: selection within a radius, parallel loading
  relief.rs         scenery relief: ground under a point, steps, walls and slopes
  walk.rs           automatic walk between two positions, with the game's cycles
  travel.rs         movement paths shown on the ground in the work view
  foot_ik.rs        feet resting on the ground (two-bone leg IK, for display)
  sky.rs            map skies: the game's dome, celestial bodies and clouds by hour (sky_<map>.xml)
  particles.rs      ambient particles: effects by continent, settings, textures
  forcefield.wgsl   shields and IFF doors: the game's shaders
  fx/               the scenery's animated effects: `.fxd` and `.xml` decoders, game tables, rendering, lights
  wake.rs           characters' wake in the scenery's water (replayed from the timeline)
  app/decor_ui.rs   map and place selection window
  scene.rs          actors, links, history, project format
  anim.rs           tracks and interpolation
  clips.rs          applying and blending the game's clips
  retarget.rs       transferring a Mixamo animation onto the soldiers' skeleton
  dance.rs          dances generated with inverse kinematics (two-bone IK)
  video.rs          MP4 export: H.264 (OpenH264) and AV1 (rav1e) encoding, bitrate, ISO BMFF muxing
  export.rs         export writing thread: 1- or 2-pass MP4, animated GIF, images and sequences
  app/gunfire_ui.rs shots: aiming, menu, inspector, timeline keys
  app/export_ui.rs  Export window: Video / Image tabs, preview, transport, in and out markers
  quality.rs        graphics quality: settings, presets, applying them to rendering
  post.rs           post-processing: ambient occlusion, bloom, final composite
  app.rs            interface, gizmos, timeline
```

### Decoded formats

- **pack2**: a `PAK\x01` header, then a 32-byte table entry per asset. Names are identified by a
  Jones CRC-64 (reflected, init and xorout at `!0`) applied to the UPPERCASE name. Compressed data
  starts with `A1B2C3D4`, followed by the size (big-endian) and a zlib stream.
- **Jenkins one-at-a-time hash in signed arithmetic**: it identifies material definitions (name
  as is), as well as textures and bones (UPPERCASE name).
- **DME**: the vertex layout comes from `materials_3.xml`. Bone indices are local to each draw call
  and are translated through the bone map. Inverse bind matrices are in D3D's 4x3 format.
- **Skeleton**: `.dme` files contain neither names nor parents. Names are recovered from a
  dictionary of hashed names, and the hierarchy from rules on the PS2 human rig, with a spatial
  fallback for unknown bones.

- **Morpheme (.mrn)**: the file is a bundle of typed entries (1 = skeleton with names, parents and
  bind pose; 2 = skeleton → channels table as a bitset; 13 = clip names; 15 = clips). NSA clips
  hold two kinds of channels:
  - constant channels, quantized on 3×16 bits;
  - sampled channels, stored frame by frame: positions on 11:11:10 bits, rotations on 3×16 bits
    as "tangent of the quarter angle" vectors.

  "Additive" clips hold pure deltas. They compose as base × delta in each bone's local frame, an
  order checked visually. Each channel has a mean (u8) and shared quantization sets. A separate
  "trajectory" block gives the root's motion since the start of the clip (positions on 11:11:10
  bits, rotations on 3×16 bits). The Morpheme skeleton's bind pose matches the `.dme` one within
  0.06°.

- **FSB5 (sounds)**: one sound per file. Infantry weapons, footsteps and explosions use IMA ADPCM
  (36-byte blocks per channel for 64 samples), checked against ffmpeg on 150 files; Vorbis sounds
  (engines) are not read. What a shot plays comes from an unnamed table (`0018C90AB0F51B6B`,
  `<Definitions>` with `SubDef_Default`): 3,446 events with their files, volume, pitch, delay,
  distance crossfade and fire rate. `rolloffScale` is taken as the distance within which the sound
  keeps its full volume: an interpretation.
- **Footsteps**: the impact table also has `SFX_Footsteps` (run), `_Walk` and `_Land` rows, with one
  event per material. The footstep marks in the animations (`Footsteps`, `LeftFoot`) are not used: the
  same motion is marked at different times depending on the weapon. A step is counted when the ankle,
  after rising more than 6 cm, comes back to its rest height: over 133 of the game's walk and run
  cycles, left and right always alternate.
- **FBX (Mixamo)**: binary FBX 7.x (64-bit header fields from 7500 on, zlib arrays). Each `Model`
  node is evaluated like the FBX SDK does: T · Roff · Rp · Rpre · R · Rpost⁻¹ · Rp⁻¹ · Soff · Sp · S
  · Sp⁻¹, with Euler angles in `RotationOrder` order. Pre-rotations only count if
  `RotationActive` is 1. Curves are interpolated linearly and resampled at their rate, deduced from
  the keys (usually 30 or 60 fps). The rest pose comes from the node properties (the T-pose at
  Mixamo), or from the `BindPose` if the file has one.
- **Mixamo → soldier transfer**: Mixamo is in T-pose and the soldier in A-pose, with different
  local axes. Each soldier bone is first rotated to point like its Mixamo counterpart at rest. For
  the hands and fingers, the hand's width (index → little finger) also sets the rotation around
  the bone's axis. Then, frame by frame, the Mixamo bone's world rotation relative to its rest is
  applied, and converted back to local rotations. The FBX frame is aligned with the soldier's from
  the hips and neck. Bone lengths stay the soldier's. Hips drives the COG; PELVIS, the twist bones
  (`SHOULDERROLL`, `FOREARM`) and weapons follow their parent.
- **Motifect skeleton**: it is recognized by `LeftShin`, because its `LeftLeg` is the thigh (the
  shin at Mixamo). Its fingers have a metacarpal: the first phalanx is `Index2`, not `Index1`. Its
  rest pose has the hips at the origin and the feet below the ground: it is raised so that the
  lowest bone touches the ground, otherwise the soldier would float one meter up.
- **Material textures**: the role of the channels was deduced from the images (the game's shader,
  `Character.efb`, is not in the archives that are read):
  - `_N` is in DXT5nm format: X in A, Y in G (R copies G, B is a mask). The convention is
    OpenGL's (Y toward the top of the image), checked with the map's curl. Character vertices have
    no normal but a tangent (+u) and a binormal (−v); `flcli info` shows this orientation.
  - `_S`: R metal, G gloss (roughness = 1 − G), B emissive, A reflection occlusion. B is certain
    (it lights exactly the LEDs and emblems). G is a gloss and not a roughness: it is higher on
    the eye (231) than on the skin (189), low on TR fabrics (75), and very high on the VS suit,
    satin in the game (240). R and A remain a PBR interpretation that looks consistent (reading R
    as a mere reflection intensity washes out painted helmets).
  - The detail relief (`_DS` + pattern cubemap) repeats over UV1 as many times as the material's
    float parameter `-560293637` says (`forgelight::slot::DETAIL_REPEAT`): 40 on outfits and
    vehicles, 6 on a small scenery object. Without it, a single pattern covers the whole body and
    draws large patches.
  - **Auraxium armors** (`AuraxiumCharacter` and `AuraxiumCharacterRigid` materials, the
    `AuraxiumOpaque` technique of `Character.efb`, from its disassembly, in its high-quality
    version: the one for characters with detail relief, numbers 8 and 11 of the effect; the low
    version, numbers 7 and 10, reads the noise once for the whole model and has no relief): where
    the relief's B channel says so (the camo mask; these armors have `medium_slate_blue.dds` as
    relief, so everywhere), the color comes from the `AurLookup` table (`Auraxium_3.dds` TR,
    `Auraxium_2.dds` NC, `Auraxium_VS.dds`), read from the view's reflection on the geometric
    normal: in U its agreement with the model's forward direction (`Forward`), in V with the
    camera's direction. Facing the camera, it is the top of the table, black; towards the edges, its
    flames. A 3D noise (`perlinNoise3D_Equalized`), read at the point's position in the model at
    rest (/ `auNoiseScale`) and drifting along the forward direction, shifts the table point by
    point, rippling over time (`auNoiseDriftSpeed`, `auNoiseBoilSpeed`, `auColorShiftStrength`,
    `auBlackShiftStrength`): the marbling. The table read again 1/64 of noise further along the
    tangent and the binormal (seen from the camera) gives the wavy relief (`auBumpStrength`), which
    replaces the armor's own. The table's alpha sets the metal (`auMetallicMin`/`Max`), the gloss
    (`auSmoothnessMin`/`Max`), the reflections of non-metallic parts (`auDielectricMin`/`Max`,
    rendered here through the reflection occlusion) and the emissive (`auEmissiveScale`,
    `auEmissiveSlope`). That emissive keeps the table's color, nearly black where it lights up: the
    studio's hue boost for LEDs is not applied there (it turned the armor bright red, blue or
    purple, with the table's compression blocks showing as stair steps). The decal stays on top. No
    armor changes the effect's default values; Auraxium weapons (same `AuraxiumCharacter`
    material) each set some (`auEmissiveScale`, `auEmissiveSlope`, `auBumpClean`…), read by name.
  - **Vehicle Auraxium trims**: two other game effects do the same computation, with the same
    settings and defaults; only the share of the surface covered changes. `Auraxium.efb`
    (`AuraxiumRigid` and `AuraxiumSkinned` materials: Prowler, Sunderer, Liberator, Magrider…)
    covers the whole piece, with no base color. The `AuraxiumOpaque` technique of `Vehicle.efb`
    (`AuraxiumVehicle` and `AuraxiumVehicleRigid`: Galaxy, Lightning, quad…) takes the relief's B
    channel remapped from 0.5..1 to 0..1, without its lowest 10 %. The Biolab dome
    (`FacilityBioLab_Shield2_LOD0.dme`, material 0, `AuraxiumRigid`) has `gold.dds` as its table,
    a single gold color with alpha 1: its ribs are shiny gold metal, with no emissive.

- **Tank treads** (`TankTread.efb`, decompiled): an ordinary material (color, relief, `_S`) whose
  u coordinate (UV0) shifts by `dot(UVsPerMeter0..3 × g_MetersPerSecond, vertex color)`. The
  vertex color, the same over the whole tread, picks the channels: (1, 1, 1, 1) on the Prowler,
  (0, 0, 0, 1) on the Lightning and the Vanguard, (0.71, 0.71, 0.71, 1) on the Colossus. The
  material only gives `g_MetersPerSecond` = (1, 1, 1, 1): the engine fills it in game with a
  distance (the shader does not read the time), in a unit that is not known. `UVsPerMeter` is 0.2
  (0.75 on the Vanguard) while the treads unroll 0.29 (Prowler), 0.76 (Lightning), 0.35
  (Vanguard) and 0.44 (Colossus) UV per meter: the studio measures that rate on the bottom run
  (`forgelight::model::tread_rate`, median du/dz of its edges, u grows toward +z on all four)
  and multiplies it by the distance covered along the actor's +z axis (`scene::track_distance`).
  The `DeRes` (respawn) and `Stealth` (cloak) variants of the effect are not ported.
- **Effect ribbons** (`TrailParticleEmitter`, decompiled: one vertex shader, 32 pixel shader
  variants): the ribbons of `.fxd` files (module 101). The module holds the variant (u32 +0xa4:
  bit 0 fade against the scenery, 1 fade near the camera, 2 blend between two frames, 3 lit) and,
  right after, the four floats of `g_options`: +0xa8 fade when seen end-on (1 or 0), +0xac fade
  against the scenery in ribbon half-widths, +0xb0 and +0xb4 distances (m) where the ribbon is
  opaque and transparent near the camera; +0xa0 `g_scattering` (0.8 to 1). Color and mask are
  read as sRGB and premultiplied by their alpha; unlit, the ribbon is divided by
  mix(white point, 1, `Scattering`). Lit, its normal comes from the +0x80 map (unpacked twice,
  ×2 − 1, as in the shader) in the ribbon's frame, and the sun is wrapped:
  ((n·l + s) / (1 + s))^(1 + 3s), plus the sky. The gain (`Brightness`) also scales the light
  received. Only carried effects (vehicles, weapons, jetpacks, projectiles) use these ribbons:
  the map scenery plays none.
- **Texture slots**: each DMAT texture parameter has a hash, identical to the `semanticHash` of the
  `.adr` texture aliases. On character materials: color `-1295769314`, relief `789998085`, gloss
  `67211600`, detail relief choice (`_DS`) `1716414136`, detail patterns `-125639093`, decal
  `-305773271`, camo `-1880953979` (`forgelight::slot` constants). `flcli info` shows them.
- **Character UV sets**: UV0 for the atlas shared between classes (`_C`, `_N`, `_S`, `_DS`), UV1
  for a full unwrap of the body (the camo), UV2 for the decal projection (goes beyond 0..1, centered
  according to the `.adr`'s `DecalTintTranslations`).
- **Camo**: the mask is the B channel of `_N` (white on the outfit, black on boots, gloves, belt,
  knee pads, emblems, and zero on the face). `_DS` is not a camo mask: its encoding changes from
  one faction to another; it probably picks the detail relief pattern. The game has no camo list
  (objects defined server-side): the catalog keeps the textures named `*camo*` or `*_TC`, excluding
  scenery and icons. The game's exact blend is unknown: PlanetStudio multiplies the pattern by the
  luminance of `_C` (relative to 0.2 in linear), which keeps the painted folds and shading and
  darkens the pattern on a dark outfit. The patterns' alpha (constant at 0.41 on default camos) is
  not used.
- **Decal**: the 0..1 square of UV2 falls on the outer face of the shoulder pads (both sides), and
  nowhere on helmets. Every `.adr` read places it at the center (`xUvLocation` = `yUvLocation` =
  0.5, scale 1, rotation 0): this placement is therefore not read. The texture is applied through
  its alpha. `white.dds`, which fills the slot on VS armors and helmets, is an opaque white square:
  it is treated as "no decal". The catalog keeps the `Decal_*.dds`, without the 32 and 64 pixel
  icon variants.
- **Shadows**: a 4096×4096 depth map rendered from the sun with an orthographic projection,
  recomputed every frame. It is framed on the characters' bones (current position = skinning
  matrix × rest position), with a 40 cm margin for body thickness. The far plane goes 200 m
  beyond, so the ground receives the shadow. 3×3 filtering for soft edges. Against shadow acne:
  depth bias in the shadow pass, and a 1.5 texel offset along the geometric normal turned toward
  the sun. The ground is a 200 m square at grid height (y = 0), drawn in black with the received
  shadow as alpha. With scenery, a second layer of the map (an array of 2) receives the scenery
  alone, framed on its wide area; the characters keep their tightly framed layer (sharp shadow).
  The scenery multiplies its color by
  `1 − opacity × (1 − character shadow) × sun not blocked by the scenery`.
- **Maps (`.zone`, version 1)**: `ZONE`, version, six absolute offsets (ecosystems, flora,
  invisible walls, objects, lights, unknown), then the terrain grid (64 m tiles; Indar, Amerish,
  Esamir and Hossin are 128 × 128 tiles, i.e. 8,192 m across). The objects section gives, per actor
  (`.adr`), its draw distance and then its 57-byte instances: position, rotation and scale (4 × f32
  each), identifier (u32), "no shadow" (u8) and LOD multiplier (f32). Rotation is in radians,
  x = yaw (around Y), y = pitch, z = roll, composed like `D3DXMatrixRotationYawPitchRoll`
  (Ry · Rx · Rz); buildings made of several pieces fit together correctly this way. Reading lands
  exactly on the lights offset for every map. Map names are in no other file: they are tried
  directly (Indar, Amerish, Esamir, Hossin, VR, Tutorial, quickload).
  The lights section gives a count (u32), then for each light: name and tint name (strings:
  `PointLight_…`, `White`, `WarmLight`, `Orange`, `blue_ampstationlegs`, `WarpGateBlue`…), type
  (u16: 1 point, 2 spot), 3 zero bytes, position and rotation (4 f32 each, rotation like the
  objects; a positive pitch points the spotlight down), range (m) and a second number read as the
  intensity (0.12 for an indicator light, 1 for an arch lamp, 2.8 to 4 for a big spotlight), color
  (A, R, G, B), 5 bytes, cone (4 f32: full inner and outer angles in radians, exponent; π/4, π/3, 1
  by default on point lights), an empty string and an identifier (u32). Reading ends exactly on
  the next offset (7,166 lights on Amerish, 4,712 point lights and 2,454 spotlights).
  The ecosystems section gives, for each one: number, name, `_cnx` detail textures (color, normal X
  in alpha) and `_sbny` (normal Y in alpha), repeats per 64 m tile, blend strength, specular and
  min/max smoothness, physical material (`grass`, `rockgrey`…), then its flora layers (density,
  scales, slope, altitudes, name, tints). Reading lands exactly on the flora offset for the four
  continents.
- **Overview**: `<map>_Tile_<a>_<b>_LOD<n>.dds`, the terrain's color tiles (256 px), LOD 0 = 256 m
  … LOD 3 = 2,048 m. `a` follows world z and `b` world x; within a tile, columns follow z and rows
  increasing x (row 0 at minimum x). This frame was checked by overlaying the map's objects on the
  buildings painted on the tiles.
- **Scenery textures**: on `Structure` materials, the texture list also contains detail textures
  (`Shared_MetalSurface_*_C.dds`); color, relief and gloss are therefore taken from their slot
  (same hashes as the characters) before guessing from the name. Scenery textures are capped at
  1,024 px (higher mips ignored).
- **Biolab scenery** (`forgelight/src/lib.rs`, `load_dme`): several models kept Esamir's snowy
  textures (alias variant "Default1", probably a leftover from Auraxmas: there is a
  `MutatedTrees_01_AURAXIMAS_Lod0.dma`). Outside Esamir, an `Esamir_*` color whose relief belongs to
  another family is replaced by the color matching the relief (`FacilityBioLab_Dirt_C`,
  `MutatedTrees_Bark_C`), and an `Esamir_*` texture that has a `_NoSnow` variant takes that one
  (ivy). The leaves of the big trees (`Flora_TallTree_01`) have no color of their own: the shape is
  the B channel of `TallTree_Leaves_S` and the color comes from the `.adr`'s tints (purple,
  yellow). The studio therefore composes `TallTree_Leaves_C.dds` (`MASKED_FOLIAGE`); the shades are
  an approximation. `Invisible` or `OcclusionModel` meshes (collision volumes, which made grey
  slabs under the mutant trees) and `Designer` meshes with no texture or painted with the
  `medium_slate_blue.dds` filler color (occluders of the courtyard buildings
  `Common_Structures_CourtyardBuilding_A_Occluder*`, which blocked the windows with a lavender
  panel) are not drawn.
- **Sky (`sky_<map>.xml`)**: missing from the namelist, found by its name. The `<Dome>` section
  lists the dome texture by hour (`sky_Indar_Dome_1200.tga`…, 128 × 256, equirectangular: zenith at
  the top, horizon in the middle). Hossin and VR reuse Indar's domes; Esamir has its own. Without a
  file (quickload), Indar's sky is the fallback.
  **Amerish**: the terrain table (`ObjectTerrainData`) cites `sky_amerish.xml`, an old sky (Indar's
  domes, dense grey-white fog, neutral color grading) that washed out the whole scenery. The live
  game actually shows a sky from `data_x64_0.pack2` with an unknown name (hash
  `0x3490E7B6CF249CF5`, identical to `sky_searhus.xml`): `sky_amerish_dome_*` domes, moon and stars
  from `amerish_starfield.xml`, `amerish_colorkey_*` tables (teal at night, crushed red), no fog in
  daytime and a light veil (1,575 m, 0.25). The game's night captures (big bluish cratered moon,
  teal shadows) only exist with it; the studio loads it for Amerish. Its cycle is shifted by 12 h
  (moon high at the file's 12:00, sun at 0:00): the studio's hour is moved forward by 12 h there,
  so 13:00 stays full day.
  Its night is matched on captures from the live game: the moonlit ground matched, but the sky came
  out much brighter. In the game, the top of the sky is only black raised to teal by
  `amerish_colorkey_night`: the dome, its horizon (fog, veil), the clouds and the lit air (rays) are
  therefore brought down to ×0.1 at full night, the celestial bodies (moon, stars) to ×0.4, in
  proportion to the moon's strength (×1 with the noon sun). The bottom of the dome is only brought
  down to ×0.5 (gradient up to 37° of height, distant fog included): the teal glow above the
  ridges, brighter than the zenith, as in the game. Before/after, sky (20, 84, 130) → (3, 42, 76)
  for (0, 35, 67) in the game, moon (73, 188, 221) → (55, 170, 206) for (70, 161, 194). The disc
  texture (`esamir_planets.dds`) is almost flat (211 to 222 in sRGB) while the game's moon shows
  well-marked craters: its contrast is boosted (exponent 6 around the median value), which gives
  the captures' gap between spots and background (green from 149 to 190, 136 to 185 in the game).
  Star fields are always drawn behind the other celestial bodies (Amerish and Nexus give them
  `Depth` −2, which would have put them in front of the moon), and at night the moon's disc hides
  the sky behind it like the planets do.
  `<SunLight>` gives the light by hour (`Direction`: `Heading`, `Pitch`; `Color`: RGB and
  `Brightness`, about 12 to 14 in full day, 2 to 5 at night). `<Fog>` gives the color, the density
  per meter decreasing above a floor (`Distribution`: `Density`, `Gradient`, `Floor`) and the
  distance at which everything fades into the sky (`FadeRange`). Values are interpolated between
  hours (the heading the shortest way).
  The fog follows the game's `fog` shader, disassembled for PlanetSideLocal: its color comes from a
  sky probe (dome, `<Probe>` relief, the haze itself, see `environment::from_sky`) and from the
  scattered sun. That shader reads neither `Range` nor the `<Haze>` veil of `<Post>`: the studio no
  longer uses them.
  The `<Post>` section gives the exposure and color grading, which the studio applies with "Game
  color grading" (post-processing):
  - `<Exposure WhitePoint>`: 11.3 in full day on Indar, 4.8 at dawn and sunset, 4.5 at night. As in
    the game (its lighting shaders divide the light by `g_whitePoint`), the studio divides the
    light by this white point, once brought back to game units (a studio intensity of 1 is 12).
    It then applies the curve of the game's `tonemap.fx`. It works on the logarithm of the
    luminance, `x = 0.4 log2 L`, and is `0.5 + 0.5 x / (1 + |x|^p)^(1/p)`, with p = 3 in the shadows
    and 4.5 in the highlights. Hue is kept; above grey, warm colors slide toward yellow, then toward
    white with x². The white point therefore acts as the exposure: low at night, it brightens the
    image.
  - `<ColorGrading>`: `colorkey` tables by hour (RGB, 256 × 16: x = blue slice × 16 + red,
    y = green), blended between two keys. On Indar, `colorkey_mildcontrast.tga` from 8:00 to 19:30
    (a light S-curve: −0.04 in the shadows, +0.02 in the highlights) and `colorkey_identity.tga` at
    night; Amerish, Esamir, Hossin and Nexus have their dawn, noon, sunset and night tables. Read
    trilinearly on the sRGB-encoded image.

  The bloom, occlusion and lens flares (`<Lens>`) of this section are not read. The lens dirt of
  `<Lens>` (`DirtLayer1`, `DirtLayer2`, `DirtNoise`: blurry, grainy discs lit by the bloom) is
  reproduced by the "Lens dirt" post-processing setting, with Indar's values (the same on every
  continent, apart from the intensity), without reading the file. As in the game's `LensEffects`
  shader, the dirt also takes the sky light in the view direction (`SkyStr` 0.4) and is blended
  over the image with the opacity dirt × `Alpha` (0.2): the discs stay visible in dark scenes,
  at night, far from any light. The studio reads its sky light (spherical harmonics) at the four
  corners of the image and interpolates between them, as the game does with its sky probe.
  `<Dome>` also gives, per key, a dome exposure correction (`EvComp`): −2 EV at 7:00, +1.2 EV at
  13:00, +2 EV at 21:00 on Indar. Like the game's `SkyDome` shader, the studio scales each dome
  texel by 2^(16 a − 8 + `EvComp`), where `a` is the texture's alpha, an HDR exponent specific to
  each dome: +3.7 EV for Indar's noon, +4.2 EV for Amerish's day, +2.8 EV for Hossin's, −2.3 EV for
  Indar's night, down to −5 EV for the Amerish and Esamir nights. This alpha is what darkens the
  night and puts Esamir and Nexus (`EvComp` of 5.5 and 4.3 EV at 13:00, for a low alpha) on the
  same scale as the other maps. It applies to the dome, its horizon (fog, veil), its reflections
  and the sky's ambient light, relative to an unchanged Indar noon (×1.23: 0.9 EV under the
  `EvComp`, matched to game captures). The game cross-fades the domes, alpha included; so does
  the studio.
  `<Includes>` cites two files shared between maps (Hossin, Oshur, the tutorial and VR reuse
  Indar's stars; Amerish, Esamir, Koltyr and Nexus have their own):
  - `<map>_starfield.xml`, `<Satellites>`: each celestial body is a textured square (a `UVs` cell
    of an atlas such as `esamir_planets.dds`) in the `Orientation` direction (`Yaw` = heading,
    `Pitch` = height, same frame as the sun), `Size` wide as the tangent of the angle (0.075 for
    the sun, 0.65 to 0.85 for the big planet), tinted by `Color` × `Brightness` (brought back so
    that 12 = color as is). `<Sun/>` marks the sun; `Depth` gives the draw order. Star fields
    (`indar_starfield01.dds`, `Size` 3, texture repeated 8 times) are added to the sky, with a
    squared brightness so they fade out in daytime (the game drowns them in the bright sky's
    exposure, which the studio does not reproduce). Planets are also added to the sky: the
    atmosphere's light is in front of them, so in full day they are pale and never darker than the
    sky (Indar's big planet, low on the horizon all day long, otherwise made a black dome). They
    only hide the background at nightfall, more so as the sun gets weaker;
  - `<map>_Clouds.xml`, `<Clouds>`: `DensityTexture` (`sky_<map>_clouds.dds`) holds three cumulus
    shapes (R, G, B) and a stratus veil (A), blended by `TextureDensityWeights`, with
    `CumulusContrast` (exponent), `CumulusTiling` and `StratusTiling` (repeats), `CumulusScroll`
    (scrolling) and `Color`. The studio projects the texture onto a flat ceiling, reads it
    bicubically (otherwise the contrast brings out the grid of its very enlarged pixels), and lights
    the clouds with the current sun. `SilverLining` and the internal animation settings
    (`CumulusAnimation*`) are not used.
    `ShadowAlpha` sets the opacity of their shadow on the ground (`g_cloudShadowAlphaPower` in the
    `globalLight` shader, in its `HighQualityLighting` variant): 0.6 to 0.7 on Indar, 0.4 on
    Amerish, none at night on Esamir. The game goes from the lit point toward the sun up to the
    cumulus ceiling (1,000 m), reads the already weighted density there (`CloudBlend` shader),
    multiplies it by 4 and then by `ShadowAlpha`, and removes only the direct sunlight.
- **Terrain (`<map>_<a>_<b>.cnk<n>`)**: a `CNK<n>` header, version, decompressed size, compressed
  size, then a compressed stream. That stream is **LZHAM alpha 8** (2012) inside a zlib wrapper:
  `5E D1` = method 14 (LZHAM), a 2^20-byte window, correct %31 checksum. LZHAM version 1.0 (2015)
  is not compatible. Then come 2 configuration bits (`00`: Huffman codes, normal table updates),
  then the blocks. `lzham.rs` translates the reference decoder (11-bit binary arithmetic coder,
  quasi-adaptive prefix codes, 64 literal tables based on the two previous bytes); the final
  Adler-32 checksum is verified. A 3 MB chunk decompresses in about 20 ms.

  Once decompressed (levels 1 to 5), the chunk contains:
  - 4 textures, one per quarter: color (`ColorNX`, 512 px DDS, world normal X in alpha), specular
    (`SpecNY`, world normal Z in alpha; `flcli normales`: mean cos 0.96 to 0.99 with the mesh
    normals) and 4 small blocks: the numbers of the ecosystems present on each 64 m tile of the
    quarter. Without a blend map (see `.cnk0`), the studio takes from them, per quarter, the most
    common ground and rock ecosystems (the first ones of each list count more);
  - a height grid (4 × 65 × 65);
  - indices (u16), 12-byte vertices (x, y from 0 to 64 in the quarter, far and near height in
    1/32 m, color) and one draw batch per quarter.

  A level n chunk covers 4 · 2^(n-1) tiles of 64 m, with one vertex every 2^n m. The frame was
  found by trying every combination (axes, quarter order, direction) and keeping the one where
  shrubs and rocks land on the ground (`flcli terrain`: median gap of 0.9 m on Indar, 1.25 m on
  Hossin, against 2.7 m and more for the other combinations).
  - In the name, `a` follows world z and `b` world x.
  - Quarter 0 is at the minimum corner, 1 toward +z, 2 toward +x, 3 toward +x +z.
  - Within a quarter, the vertices' x and y follow world x and z.

  The studio cuts the terrain into 512 m cells. Each cell comes entirely from the `.cnk1` (within
  the radius) or from the `.cnk3` (beyond), without overlap. The `.cnk0` is used for the ground
  flora (see below).
  So that the 128 m quarters do not show:
  - each quarter has its own texture, read without wrapping (`ClampToEdge`): when repeating,
    filtering mixed in the opposite edge of the texture and drew a thin dark line on each edge;
  - a vertical skirt (12 m under near quarters, 40 m under far ones) hangs under the edge seams:
    the near terrain (one vertex every 2 m) and the far one (8 m) do not line up, and the sky showed
    through the cracks;
  - normals of vertices shared by two quarters are averaged;
  - ecosystem detail fades near edges whose neighbor has a different detail.
- **Ground flora (`<map>_<a>_<b>.cnk0`)**: same wrapper as the other chunks (`CNK0`, LZHAM alpha),
  4 × 4 tiles of 64 m. Plants are already placed there by the game (34.6 million on Hossin, 55
  million on Amerish). Decompressed contents:
  - 16 tiles: x, y rank (absolute, in tiles: x follows world z, y world x), two u32, then their
    ecosystems (number, then a list of plants per flora layer of the ecosystem), an index, a DDS
    image (ecosystem blend, see below) and a last block (the list of ecosystems, in another order,
    not used);
  - a fine terrain mesh: vertices per side, height grid (4 bytes per point), indices (u16), 16-byte
    vertices (x, z from 0 to 64 in the tile, far and near height in 1/32 m, 8 bytes) and one draw
    batch per tile (up to 5,120 triangles).
  - A plant = packed position (u32) + tint (B, G, R, A bytes, like a Direct3D color). Bits 0 to 13:
    the tile's triangle; bits 14 to 22 and 23 to 31: barycentric coordinates over 512 (their
    histograms decrease linearly and are correlated at −0.5: u + v ≤ 1). `flcli flore` checks the
    frame against the `.cnk1`: median gap of 0.00 m on Hossin (3.3 m at the 90th percentile with
    swapped axes); water lilies, limited to 0 to 4 m of altitude, all land there except 14 out of
    1.76 million.
  - The `.zone` gives, per ecosystem, its layers (density, min/max scale, slope, altitude, min
    alpha, plant name, tints) and, in its flora section, each plant's model (`.dme`) and texture.
    The game draws each plant's heading and scale at random; the studio derives them from its
    packed value (stable from one load to the next), within the layer's bounds.
  - **Blend map** of a tile: DXT5 (DXT1 when the tile has four ecosystems or fewer), 64 px for
    64 m. Ecosystem 0 of the tile's list is the background; R, G, B, A are the presence of
    ecosystems 1 to 4, painted one over the other in that order (channels with no ecosystem at 0;
    a DXT1's alpha is 255). Rows follow world x, columns z. Checked with the flora
    (`flcli melange`): under an ecosystem's plants, its channel is about 230 out of 255 and the
    others stay low (green grass: A ≈ 150; rock: B ≈ 200). The studio assembles the four tiles of a
    128 m quarter into a 128 px map, read without spilling from one tile into another (the channels
    do not mean the same ecosystems there), and stores the details of every ecosystem used in two
    texture arrays (color relative to its mean and blend height; relief).
  - `FloraModel` material: color (atlas) multiplied by the plant's tint where the `_TM` mask is
    white. The tint goes to the GPU in the (unused) w row of the instance matrix.
- **Anti-aliasing**:
  - MSAA: samples are resolved by the post-processing, as an average weighted by
    1 / (1 + luminance). A plain HDR average, clipped to 1 afterwards, kept a jagged edge wherever
    one side goes above 1 (bright sky, emissives, sun highlight). 2× and 8× are only offered if the
    card supports them for `Rgba16Float` and `Depth32Float` (the
    `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` feature requested when creating the device);
  - foliage: "alpha to coverage" on the opaque pipelines. Alpha is sharpened over one pixel
    (`(a − 0.5) / fwidth(a) + 0.5`), so the cutout stays sharp up close but its edges are spread
    over the MSAA samples. Alpha is also boosted by 10% per mip level (4 at most): mips average the
    alpha, and a distant tree got thinner. Any stronger, the boost brings out the colored (often
    cyan) edges of foliage textures;
  - highlights: the variance of the normal between neighboring pixels (`dpdx`, `dpdy`) widens the
    roughness (Kaplanyan and Tokuyoshi, kernel capped at 0.18);
  - FXAA: a compact version of Timothy Lottes's, on the final image (an intermediate sRGB copy), in
    perceptual luminance; low-contrast areas are left untouched.
- **Water (high quality)**: six directional waves from 0.9 to 9 m in wavelength, animated by the
  timeline's time. Each one fades out when its wavelength is down to a few pixels on the ground
  (otherwise, moiré in the distance). The reflection comes from the map's sky dome (the 256×128
  ambiance panorama is too blurry), with the ambiance's Fresnel share; a ray sent downward by a wave
  is brought back just above the horizon.
- **Swamp water (`SwampWater`, `Water2013.efb` effect, `Swamp` technique)**: the names of
  the material's parameters were recovered from their Jenkins hash (`forgelight::slot::WATER_*` constants): `BumpMap1` (ripples), `BumpMap2` (swirls), `Foam`
  and `FoamNormal` (bubbles), `Overlay` (algae), `Tint` (0.18 / 0.18 / 0: olive with no blue),
  `WaterTiling` (0.8), `FoamDepthBias` (0.14). Others (90, 14.185, 0.008…) remain anonymous. The
  `Hossin_Props_Water_LOD0.dme` mesh is a 1,024 m plane placed 122 times on the map, at different
  heights. In `Algae_OC`, RGB is the algae color and A open water (white) or covered (grey, 73); the
  two are correlated at −0.92. The reliefs are in DXT5nm (X in A, Y in G) without the `_N` suffix:
  they are read as linear. The studio repeats the textures in meters (algae 9 m, bubbles 2.5 m,
  ripples 3.1 and 4.7 m, swirls 7.3 m, matched by eye on game captures), tints the algae by `Tint`
  at half strength (×2.2 in linear: toward sRGB 112 / 119 / 60 under the noon sun, as in the game),
  gives them a roughness of 0.6 and the bubbles' relief, and leaves open water the ripples, the
  swirls and 60% of the reflection (murky water). Rings are procedural: one 4 m cell out of two
  spawns a ring every 3.5 to 8.5 s at a random point; it spreads at 0.7 m/s (0.2 m crests) and dies
  out in 3 s. The effects placed by the game (`Hossion_Water_Ripple`, `_Bubbles`, `_Flies`,
  `_Fishswarm`, 15 in all) are not read.
- **Water transparency** (`water.wgsl`): the maps' three water materials (`Water`, `Ocean`
  technique; `StreamWater`, `Stream`; `SwampWater`, `Swamp`) are techniques of the
  `Water2013.efb` effect, whose DX11 shaders are in the archives (unnamed, see `flcli magic`). The
  game draws water deferred, in several passes: `WaterDepth` (water height d above the bottom seen
  through: the gap between both points projected on the vertical), `Subsurface` (color under the
  water: `Tint`, caustics, bottom lighting), `Normal` (the surface, written to the G-buffer with an
  alpha) and `Distortion` (refraction). The surface's alpha is
  sat(8 d) · min(0.75 + 0.01 d + coverage, 1): the same formula for all three, the coverage being
  the algae (swamp) or the shore foam (ocean). The studio draws water after the opaque pass,
  without writing depth, and blends it over the scenery with this alpha, d taken from the image's
  depth (like force fields). The water's color follows the `Subsurface` pass (sea and rivers;
  swamps keep their rendering): in sRGB, 0.65 × `Tint` (grey 0.15 for rivers) plus 3.5 × c² (c⁴
  for rivers), c being the product of two `Caustics` layers laid on the bottom (× 0.05 / depth ×
  `WaterTiling`, scrolling by `TexScrollU1`/`V1`), lit by the sun plus `Ambience` and fading out
  beyond `LightScattering` m of bottom. At sea come the glints (two `Caustics` layers on the UVs,
  power 4.5 × 10,000) and the foam: `Foam` on the UVs (× `WaterTiling` × 0.01 × `FoamUVScale`),
  in part min(1.5 (1 − sat(d − `FoamDepthBias`))^`FoamFallOff`, 1), reduced beyond 15 m from the
  camera, and counted in the alpha. The names of these material settings were recovered from
  their Jenkins hash (`flcli info` prints them). Differences: the bottom is assumed flat for
  lighting (the game reads its normal), a computed noise replaces the engine's noise texture, the
  rivers' glints and foam (on `water_caustic`, an almost flat grey, and a bark texture) are not
  reproduced. With the maps' settings, foam only covers the first 8 centimeters of bottom: a thin
  line on steep banks.
- **Water refraction** (`water_refraction`, `Water2013`'s `Distortion` passes and the `distortion`
  pass that applies them): the game takes an image offset from two reads of the `CausticsNM`
  relief (× 5 and × 40 over `WaterTiling`² × 0.0035 × the UVs, or the position in swamps,
  scrolling by `TexScrollU1`/`V1` × 0.001 per second), mixed at 9.99, brought to
  ((x · 2 − 1) · 3 − 0.5) · 0.0002, reduced under foam and algae, faded out beyond 30 m from the
  camera and multiplied up to 10 within 5 m. It adds direction × sin(length · π / 2) to a buffer
  cleared to 0.5, which the final pass reads back × 2 − 1, then reads the image shifted by that ×
  diagonal / 16 pixels, where the shifted point is also water. The studio copies the scene before
  drawing water, reads this copy at the shifted point if it lies behind the surface, and adds the
  difference to the blend. A few pixels at most, near the camera: the effect mostly shows when
  the water moves (timeline playing, "Water" quality high).
- **Wake in water** (`wake.rs`): for each character (a root actor with `L_ANKLE` and `R_ANKLE`
  bones, 6 at most), the ankle positions are replayed from its tracks at past instants, without
  touching the current pose (only the bone chains down to the ankles are evaluated). The water
  height comes from the instances of the scenery's water meshes (point brought into the instance's
  frame, tested against the model's box). The shader receives, in the globals, the trail (30
  points: every 0.125 s over 2 s, then every 0.75 s up to 12 s) and 8 rings emitted every 0.35 s at
  fixed timeline instants (otherwise a ring would keep the same size from one frame to the next),
  with their strength depending on the character's speed at that instant. Each piece of trail gives
  the churned water (width 0.45 + 0.35 × age m, decay exp(−age / 1.6), reduced to 20% when
  standing still) and the channel in the algae (exp(−age / 9)); an animated value noise makes the
  foam patches, their grain and the eddies. Rings spread at 1 m/s (0.25 m crests). A character is
  wet within 1 m of the middle of its ankles, up to 8 cm above the water, and up to 40 cm when
  running.
- **Tiled photos**: beyond 4096 pixels on a side (supersampled image), the image is split into
  tiles of at most 4096 pixels, margins included. Each tile is rendered with an off-center
  projection (a scale and translation matrix in normalized coordinates, composed before the
  camera's projection) and a 256-pixel margin all around, so that occlusion, bloom and depth of
  field see their neighbors. Only the core is kept, scaled down and copied into place. The core is
  a multiple of the supersampling; vignette and grain are computed in the whole image's frame.
  Shadows are framed on the characters, not the camera: they do not change from one tile to the
  next. The sharpening of a supersampled export is applied after scaling down, on the CPU (same
  computation as the shader).
- **Color grading** (at composite time): exposure and white balance in linear light (the balance
  keeps the luminance), tone mapping, contrast around middle grey (0.18) then saturation, vignette,
  grain. "Soft filmic" is the identity up to 0.6, then an exponential approach to white with a
  continuous derivative. ACES (Narkowicz's approximation) divides very dark tones by 4 to 5: a
  night scene then needs +0.5 to +1 EV. Sharpening: after AMD FidelityFX CAS, on the 4 neighbors,
  toned down where the contrast is already high.
- **Sun flare**: a port of the game's `SkyMask` and `flare` shaders, which the game leaves off
  (`FlareColor` is 0 in `materials_3.xml`, and no sky file sets it). A quarter-resolution mask
  keeps the sky (infinite depth) × cos⁴ of the angle to the sun × (1 − r²/2), r being the distance
  to the image center, × the three independent channels of the game's 64 × 64 `noise.dds`
  stretched over the screen (drawn here texel by texel with the same bilinear filter, not read
  from the file): this is where the colors come from. The composite then reads it along a line
  from the pixel mirrored through the center, with the game's step (P = sun − zoom × (pixel −
  sun), projected homogeneously, x and y swapped) and its triangle weights, × the sun's light ×
  the intensity, × 1 − cos⁴ of the angle to the image center (nothing in the middle). The game
  reads 12 points shifted ring by ring by its noise: 12 copies of the horizon, visible as sharp
  circles. The studio reads 32 points over the same range with the same triangle, at the noise's
  mean shift: the continuous limit of the same filter. The zoom (`g_flareZoom`) and the color
  are set by the game's engine, whose values are unknown: both are settings here. Off in photos
  of several tiles (the reads cross the whole image).
- **Depth of field**: circle of confusion radius = blur × |1 − focus distance / distance| (thin
  lens), capped at 1.5 times the blur at infinity. Each pixel averages 48 points of a randomly
  rotated spiral within its own circle; a point whose circle does not reach the pixel does not
  contribute (a sharp character does not bleed onto the background). A pixel's circle is the
  sharpest of its MSAA samples: the outline of a sharp character keeps its anti-aliasing. Points
  are read between pixels (bilinear), then each blurred pixel is averaged with its equally blurred
  neighbors, over half the gap between points (16 reads): no more checkerboard grain on small
  background lights, and a sharp neighbor does not get in. Limitation: a blurred foreground does
  not spill over a sharp subject behind it. Occlusion is applied before the blur.
- **Motion blur** (`motionBlur` and `motionFixup` shaders, decompiled): as in the game, the
  scenery gets its velocity from the camera (its depth reprojected by the camera at the start of
  the exposure; the sky, a point at infinity, only follows its rotation). Actors write their own
  in a separate pass: each vertex placed with the frame's bones and with those at the start of the
  exposure (the timeline evaluated earlier, without touching edits not yet keyed), under both
  cameras; tested against the scene's depth, multisampled then resolved. The blur follows the
  game's: reads from −¼ to ½ of the velocity (further ahead than behind), each weighted by its
  velocity in the same direction minus half the pixel's, in square roots like the game's 8-bit
  encoding, and only at the same depth (0.5 m); length capped at 24 pixels of a 1080-line image,
  mixed with the sharp image below 12 (saturate(length / 12)²). A fast object therefore does not
  smear over the still background. The game reads 4 points; here one read every 1.5 pixels (4 to
  64): 4 spaced points made a moiré on the fabric of outfits. The exposure lasts one game frame
  at 60 fps × the strength (0 to 2). The game's `fogblur`, a radial blur of its fog and sun-shaft
  map, has no equivalent: the studio's sun shafts are computed per pixel, with no map to blur.
- **Post-processing**: the scene is drawn in HDR (`Rgba16Float`), then:
  - half-resolution ambient occlusion, the game's (`ambientOcclusion` and
    `ambientOcclusionUpsample` shaders, decompiled), from depth alone (read back from the
    multisampled target): normal rebuilt from the neighbors, 24 screen points on the game's spiral
    (a disc 1/8 of the image height, capped at the equivalent of 20 m), mirrored by a 2 × 2 pixel
    pattern, then smoothing with 4 filtered reads at composite time. As in the game's lighting, it
    only dims the ambient light (sky, reflections): every scene pass also writes, into a second
    target, the ambient light it contains after fog, which translucent surfaces fade with their
    alpha; the composite subtracts ambient × (1 − occlusion);
  - bloom: extraction above a threshold of 1 (with a progressive knee), 6 downsamples ("dual
    Kawase" filter), upsampling by adding the levels;
  - depth of field (optional);
  - motion blur (optional);
  - composite: color × occlusion + bloom, color grading, into the final sRGB image (occlusion fades
    out on what goes above 1 to 2.5: neons, LEDs, bright highlights);
  - FXAA then sharpening (optional).

  Without effects, the image is the same as before, apart from anti-aliasing on a few edges, now
  averaged in linear light. Occlusion applies to all light, sun included (a common choice in real
  time, simpler than isolating it on the ambiance), and the grid and gizmos are drawn before it.
- **Force fields** (`forcefield.wgsl`): the game's `ForceFieldColor`, `ForceFieldColor_planar` and
  `AdditiveGlow` shaders, from their disassembly, with the settings of the material and of the
  actor's palette (`Mesh::params`). The lightning's light is a radiance, divided by the white point,
  while `ForceFieldOpacity` × `ShieldColor` is in image units. PlanetSideLocal does not do this
  division: its lightning is about ten times brighter. Shields read the depth, in a separate pass.
- **Ground fog** (`ground_fog`, the game's `GroundFog` shader, decompiled): two reads of the 3D
  noise on the UVs (× `Scale`, × `DetailScale`, scrolling by `ScrollU`, `ScrollV`), their product +
  `DepthImpact` × the vertical gap to the scenery behind (up to 1 m), × a fade against the scenery,
  then ÷ `PeakAlphaFromTexture`, smoothed and raised to `AlphaContrast`. Its color is the sky probe,
  very blurred, in the direction opposite to the point's normalized *game* position: the game's
  world positions are absolute, so this is the horizon sky on the side of the map center, almost
  uniform over the sheet. The vertex shader lifts the sheet by 1 m. The sheet's material has no
  `DepthImpact`, which keeps the shader's 0.2.
- **Shield distortion** (`ff_distortion`, the game's `ForceFieldDistortion` and `_planar` shaders):
  the `DistortionTexture` is not in the materials; the effect's header gives its default value,
  `noise` (`noise.dds`, a 64×64 noise). It is read twice on the UVs, scrolling by `NoiseSpeed` ×
  `DistortionSpeedV` and × `DistortionSpeedU` per second: (a − 0.5) · `DistortionScaleV` +
  (b − 0.5) · `DistortionScaleU`, faded out towards 100 m, × `FadeModelMaterial` × the grazing
  term (zero facing the camera, strong on the edges and the back face of domes). The offset goes
  through the same buffer as the water's refraction, and the studio handles it the same way: a
  copy of the scene (water included) before shields, read back shifted where the shifted point is
  behind the shield. Up to about fifteen pixels with the default settings (IFF doors); some
  shields have 0 (umbrella shield).
- **`Glow` panels** (`glow_bands` in `render.rs`): the game's `EmissiveWith3Textures` technique.
  Three textures (`Color1` to `Color3`), each on its own UV set, are weighted by their alpha, which
  scrolls separately (`AScroll`n): these are the pulses. The sum is done in sRGB values, then the
  lighting adds color × 2^(8 e − 4), where e is the sum of the alphas.
- **Ambient particles**: no state and no CPU computation. Each particle is an instanced square
  whose shader deduces everything from its number and the time: it is born at a random point,
  lives a few seconds (fade in and out), then is reborn elsewhere. It stays in a box that follows
  the camera (position wrapped modulo the box), resting on the ground for sand and blown snow. A
  particle smaller than 0.7 pixel is enlarged with its opacity reduced accordingly, so it does not
  flicker. Sand grains are stretched along the path covered in 1/30 s (motion blur). The
  transparent pixels of the game's textures (often black) take the shape's mean color before mips
  are computed, otherwise distant particles would have a dark rim.
- **Ambiance panoramas**: `<continent>_ambient_c.dds` (256×128, equirectangular) holds the distant
  terrain; its alpha masks the sky, left black. `<continent>_ambient_n.dds` gives the terrain's
  normals (RGB) and its distance (A); it is not used. The game provides no sky per continent:
  PlanetStudio uses the one from `ambient_blue_dome.tga`, tinted near the horizon by the color of
  the distant relief. The panorama is reduced to 9 spherical harmonics for the diffuse, and its
  mips are used for reflections according to roughness. All ambiances share the same exposure,
  matched on the dome: Esamir's snow gives more light than Amerish's forest. The
  `Sky_<continent>_colorkey_*.tga` files are color grading tables (16 slices of 16×16), not skies.

## Current limitations and next steps

- Skins: `Helmet_NC_Male_All_Look013` is in the list but its mesh (`_LOD0.dme`) does not exist in
  the archives; choosing it shows an error. The Auraxium rocket launcher
  (`Weapon_Common_RocketLauncher001_Auraxium`, `Model_RigidSkinned_2Overlay` material with an
  `Auraxium_4.dds` table) keeps the look of an ordinary model. In the inspector, only the first armor piece and
  the first helmet merged onto the body are replaced (a soldier assembled by hand with two armors
  keeps the second one).
- Rendering stays simplified: a single sun, plus the ambiance. The background is
  a flat color (no gradient sky) and the grid keeps its color at night. The ground shadow assumes
  a flat ground at y = 0. Still to do: the
  repeated detail relief (`Shared_Characters_*`, chosen by `_DS`) and showing the panorama as a
  background (it is only 256×128 pixels, too blurry for a backdrop).
- Sound: only gunfire, its impacts and footsteps are heard (no vehicles, ambience, rocket flight or MAX
  servos). A character floating above the ground or sinking into it makes no footsteps. On the spot, a
  run may sound like a walk. The ground is a guess: a road or a rock in the terrain sounds like the rest
  of the map, and any scenery object sounds like metal.
  No game table links a weapon to its sound: it is deduced from its family, empire and fire rate, so
  it may be that of a similar weapon. The echo is part of the game's sounds, not of the place, and no
  obstacle muffles the sound. A distant sound does not arrive late: it stays in step with the image.
- Shots: the client does not say which effects a weapon uses, so they are deduced from its name.
  Bullet speed and spread are studio values, and the muzzle light is stronger than the game's, which
  would not be visible. The ground material is guessed per map. "Turn and shoot here" only turns the
  body around the vertical: for a target high up or at the soldier's feet, adjust the pose.
- Camos only apply to character materials that have a camo slot and a relief map; vehicles are not
  covered. A camo or decal change does not go through Undo / redo. The decal cannot be moved (no
  position, scale or rotation setting).
- Terrain: the game's tint on the detail (a color per vertex, which the chunks do not contain) is
  deduced from the terrain's baked color, to within 2 m; beyond the detail distance, the specular
  is an average of the ecosystems. Without `.cnk0`, the studio falls back to one ground detail and
  one rock detail per 128 m quarter, faded over 16 m at the edge of neighboring quarters that have
  a different one.
- Not read yet: the objects' levels of detail (always the base model). `flcli audit` lists, map by
  map, the scenery's effects and materials, and what cannot be displayed.
- Scenery effects: they only play on the map's objects, not on actors added to the scene. At most
  256 copies of each effect are drawn, the closest to the camera. Those the game spawns at random
  around the player (sand, snow, leaves) are drawn differently: their density is the same, but
  their positions only depend on time and the camera, so that two exports are identical. Their
  spotlights have no shadows. The Auraxmas effect is not played.
- Ambient particles do not read the effect `.xml` files: their layers are described in
  `particles.rs`, based on them. Water only reflects the sky, not objects or terrain (no
  screen-space or planar reflections). The objects' own reflections only come from the ambiance.
- Some vehicles are made of several `.adr` (chassis, turret…) that must be added and attached
  separately.

## License

PlanetStudio is free software, distributed under the
[GNU GPL version 3 or later](LICENSE): you may use, study, modify and redistribute it, provided that
any redistributed version (modified or not) stays under the same license, with its source code. It
comes with no warranty.

The libraries it uses keep their own licenses (MIT, Apache-2.0, BSD, Zlib…). Their texts are included
with each Release in `THIRD_PARTY_LICENSES.txt`. PlanetSide 2 files are not part of the project and
belong to Daybreak Game Company.
