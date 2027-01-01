# PlanetStudio: detailed guide

*[Version française](guide.fr.md)* · [Back to the README](../README.md) · [Technical documentation](technical.md)

Every feature and its settings. To get started, follow [Your first scene](first-scene.md); for a quick tour in
pictures, read the [README](../README.md). File names, methods and differences from the game are in the
[technical documentation](technical.md#feature-details).

## Contents

- Assets and characters: [Asset browser](#asset-browser) · [Base objects](#base-objects) · [Create a soldier](#creating-a-soldier) · [Weapons and tools in hand](#weapons-in-hand) · [Links between actors](#links-between-actors) · [Camos](#camos) · [Decals](#decals)
- Posing and animation: [Posing](#posing) · [Moving a character with the mouse](#moving-a-character) · [Pose copy-paste](#pose-copy-paste) · [Rotatable ground grid](#ground-grid) · [Ground and automatic walk](#ground-and-walk) · [Keyframe timeline](#timeline) · [Game animations](#game-animations) · [Animation blending](#animation-blending) · [FBX animations (Mixamo)](#fbx-animations) · [Group dances](#group-dances)
- Combat and sound: [Shots](#shots) · [Grenades](#grenades) · [Impacts](#impacts) · [Footsteps](#footsteps)
- Cameras and image: [Two cameras](#two-cameras) · [Preset camera](#preset-camera) · [Photo](#photo) · [Post-processing](#post-processing) · [Export window](#export-window)
- Rendering and light: [Game materials](#game-materials) · [Graphics quality](#graphics-quality) · [Sun](#sun) · [Shadows](#shadows) · [Ambiances](#ambiances)
- Maps and projects: [Map scenery](#map-scenery) · [Undo / redo](#undo-redo)
- Settings: [First launch and updates](#first-launch) · [Shortcuts and flight camera](#shortcuts)
- [Current limitations and next steps](#limitations)

<a id="asset-browser"></a>

## Asset browser

The left panel lists about 7,600 of the game's actors, ready to use, sorted into characters, weapons,
vehicles, base objects and scenery. Search by name, hover to see a preview, double-click to add.

A checkbox shows the 12,700 raw models instead, without their game settings.

<a id="base-objects"></a>

## Base objects

About 570 terminals, shields, doors, spawn tubes, generators, capture points and gravity lifts, with a
TR / NC / VS / neutral filter. The game's servers place them, so they are missing from the maps: you add
them by hand, like a character.

- Terminals and shields take their faction's colors. Shields are translucent and glowing, with no shadow.
- **Ground fog**: search "vol fog" and add this 112 m wide sheet of mist. Move it, scale it, sink it into the
  terrain to fill a hollow or a valley.
- Teleporters are not available: in the game, they are only an effect, with no model.

![TR, NC and VS shields](boucliers_factions.png)

<a id="creating-a-soldier"></a>

## Create a soldier

Pick the faction (TR, NC, VS or NSO), sex, class and face: PlanetStudio assembles the body, armor, head and
helmet. A full-face helmet hides the head, as in the game; the head comes back if you hide or remove the
helmet.

- **Armor and helmets**: about 1,960 pieces, under their official names ("Heavy Assault Drakon Armor",
  "Commissar Cap"). The filter accepts several words, like "drakon lit". **🎲** picks a random outfit, **↺**
  goes back to the default one. The "Base" class offers the armors of every class.
- **MAX**: male only, no face, with an anti-infantry weapon on each arm. The NSO Defector keeps its hands
  free. The lists offer their upgrades, skins and helmets.
- **NSO robots**: type "nso", "robot" or "defector" in the search to find their pieces.
- **Changing the skins of an existing soldier**: select it and open the **Skins** section of the inspector.
  The new piece keeps its camo and decal, and `Ctrl+Z` undoes.

<a id="weapons-in-hand"></a>

## Weapons and tools in hand

Right-click a character in the view or in the Scene list, then **🔫 Weapon or tool…**, and pick what it
holds. Its arms take the game's own hold for that object.

- **The list** sorts weapons and tools by kind: rifles, pistols, launchers, knives, grenades, mines, medic,
  engineer and infiltrator tools… It keeps to the character's faction and the common weapons, unless you tick
  **All factions**. Hover over a name to see the object.
- **Aiming / Weapon lowered** changes the hold of a firearm. Knives, grenades and most tools have only one.
- **Changing weapons** keeps the camo and decal. Shots already on the timeline move to the new weapon, or
  disappear if it cannot fire (flamethrowers, toy guns). **✖** empties the hand. `Ctrl+Z` undoes each of these
  changes.
- **A MAX** has one list per arm.
- The hold stays during the automatic walk. A bone you have posed or animated keeps its own keys.

<a id="links-between-actors"></a>

## Links between actors

Two ways to make an object follow a character:

- **Merge** a head, a helmet or an armor piece: it follows every pose of the body.
- **Attach to a bone** any object, for example to the right hand (`R_WEAPON`). To have a weapon held
  properly, use [Weapons and tools in hand](#weapons-in-hand) instead.

<a id="camos"></a>

## Camos

In the inspector's **Camo** section, pick the original colors, the armor's default camo or one of the game's
160 or so patterns. Set its scale, rotation, intensity and opacity.

- The helmet and merged pieces take it too, and a button applies it to all characters.
- Boots, gloves, belt, knee pads and emblems keep their colors, as in the game.
- TR, VS and NSO infiltrator suits take no camo.

<a id="decals"></a>

## Decals

In the inspector's **Decal** section, pick the armor's own or one of the game's 200 or so, and its opacity. It
goes on the shoulder pads, on top of the camo.

<a id="posing"></a>

## Posing

Click a joint in the view, or a bone in the bone tree. Then turn it with the gizmo's rings, move it with the
arrows, or type its angles in the inspector. The white ring turns freely.

<a id="moving-a-character"></a>

## Moving a character with the mouse

Hold the left button on its body, then drag: it follows the ground under the cursor. With `Ctrl`, it snaps to
the grid cells. A right click on the ground offers **➕ Add a soldier here**.

<a id="pose-copy-paste"></a>

## Pose copy-paste

`Ctrl+C` copies the pose of the selected character, `Ctrl+V` pastes it on another one, at the current frame.
`Ctrl+Shift+V` pastes it mirrored, left and right swapped. The same commands are in the Edit menu, in the
inspector and in the right-click menu of the Scene list.

- **Paste animation** copies every key, not just the current frame.
- **Paste position** puts the character in the same place, facing the same way, without changing its pose.
- Man, woman or robot: each keeps the length of its limbs.

<a id="ground-grid"></a>

## Rotatable ground grid

In **View > Grid**:

- **Rotation**: drag, type an angle or go by 15° steps. **Align with the selected character** does it in one
  click.
- **Put under the selected character** (`G`) puts the grid at its feet, even on a roof. Conversely, **Put the
  character at the center of the grid** brings it to the grid.
- **Height** adjusts it, **Origin** brings it back to the starting point.

The project keeps its angle and position.

<a id="ground-and-walk"></a>

## Ground and automatic walk

These settings are in the **🗺 Choose a map and a place…** window.

- **Characters stand on the ground**: a character you drag stands on the terrain, stairs, roofs, walkways and
  rocks. It refuses a slope that is too steep: 35° by default, adjustable from 5° to 80°. On a slope, each
  foot finds the ground and the higher leg bends.
- **Automatic walk**: give a character two positions at least 30 cm apart, and it walks from one to the other,
  or runs above 3 m/s, without sliding. It looks where it goes, climbs steps, and stops at a wall or a
  railing. Move the destination and the walk adapts: no key is written. Choose its stance from what it
  carries: rifle, pistol, rocket launcher, grenade launcher, medical kit or construction tool.
- An animation you have set between the two positions takes precedence over the automatic walk.
- **Movement paths** (View menu): a line on the ground shows each character's path, from the small starting
  circle to the double circle at the destination. It never appears in photos or videos.
- **Travel time**: the label at the destination gives the distance, the time and the average speed. Above the
  game's sprint (6.5 m/s), it turns red and offers to arrive at a walk (2 m/s), a run (4 m/s) or a sprint: the
  following keys shift by the same amount.
- **Limit the characters' speed** makes this correction by itself (off by default).

<a id="timeline"></a>

## Keyframe timeline

Every change sets a key at the current frame. Actors, the shot camera, the sun and the ambiance each have
their own track.

- Click a diamond to go to its key, drag it to move it, right-click to delete it. `Ctrl+Z` undoes.
- **Between two keys**: smooth, linear or step motion, your choice for new keys. **Speed**, in the 🎥 Shot
  tools, switches all the camera keys to eased or linear.
- You can also key the whole pose, or loop playback. With in and out points, playback loops between them.
- **Frames per second**: changing it alters neither the length nor the speed. A lower value may merge keys that
  are very close. The video has its own rate: 30 fps here still gives a smooth 60 fps video.

<a id="game-animations"></a>

## Game animations

The **🏃 Game animations** tab gathers about 1,300 clips: running, shooting, reloads, deaths, vehicles, emotes…
Search by name or filter by category.

- A click shows the animation in a loop on the selected character.
- **⬇ Write to …'s timeline** turns it into keys, with the speed and number of repeats you want. You can then edit
  each key.
- **📌 Keep only the displayed pose** takes a single frame of it.
- With **Root motion**, the character really moves forward: a run covers about 4 m/s, and repeats follow each
  other end to end.

<a id="animation-blending"></a>

## Animation blending

The **Blending** section of the Animations tab combines an animation with the one already there:

- **Replace**: it takes its place, with a weight from 0 to 1 and fade-in and fade-out.
- **Add on top**: it is added over it. This is made for the game's "Additive" clips, like recoil or aiming.
- **Body part**: the whole body, the upper body or the lower body. Keep the legs of a run with a rifle stance
  on top, for example.

PlanetStudio picks the mode and body part from the clip's name; you can change them.

<a id="fbx-animations"></a>

## FBX animations (Mixamo)

Import an animation from [Mixamo](https://www.mixamo.com): it is transferred onto the soldier's skeleton, then
set up like one of the game's clips.

1. On Mixamo, export as *FBX Binary*, *Without Skin*. For a walk or a run in place, check *In Place*.
2. Drag the `.fbx` onto the window. You can also click one of the suggested files (those in Downloads and
   `Documents/PlanetStudio`), or paste its path then **Import**.
3. Watch the preview, set the speed and blending, then **⬇ Write to …'s timeline**.

- Unreal skeletons, common on Sketchfab, work too. Text (ASCII) FBX files are not read.
- For [Motifect](https://motifect.io) packs, take the files from the `Animations` folder, not those from the
  `BVH` folder. Their walks and runs always really move forward.

![Mixamo dance transferred onto a TR soldier](anim_fbx_mixamo.png)

<a id="group-dances"></a>

## Group dances

At the top of the Animations tab, pick a dance: the horse dance, or an imported FBX animation.

- **Horse dance**: set its tempo and length. It works with every character, NSO robots included.
- **Make dance** animates the selected character, **Make all characters dance** the whole scene at once.
- **Create a troupe** adds 2 to 24 soldiers of every faction, in a V formation, dancing as soon as they arrive.

<a id="shots"></a>

## Shots

An armed soldier fires straight ahead with **🔫 Shoot**, in the inspector. To aim at a point, right-click it in
the view, then **🔫 Shoot here**, or **🔫 Turn and shoot here** to have the soldier face it first.

A single key on the **🔫 Gunfire** track gives everything else: muzzle flash, smoke, casings, tracers, recoil
and the impact on what is hit.

- **Settings**: click the key to change the frame, number of shots, rate, spread, speed, recoil, material hit
  and tracers.
- The fire rate, effects and recoil are the game's. Recoil is added to any pose, and the left hand stays on the
  gun. If several bursts overlap, only the last one moves the body.
- **Material hit**: it is read from the scenery, as for the [impacts](#impacts). Bullet holes follow the
  timeline.
- **Sound**: shots and impacts are heard during playback and in videos, from the displayed camera, according to
  distance and direction. The **🔊** button, next to Loop, sets the playback volume without changing exports.

<a id="grenades"></a>

## Grenades

Select a soldier, right-click where the grenade should land, then **💣 Throw a grenade here**, or **💣 Turn and
throw here**. In the inspector, **💣 Throw** throws it straight ahead.

A single key, on the same track as the shots, gives the gesture, the flight, the bounces, the explosion, the
scorch mark and the sounds.

- **The gesture** plays over any pose, even while walking: the grenade leaves half a second after the key.
  Uncheck **Throwing gesture** to animate the arm yourself: it then leaves on the key's frame.
- **The grenade**: a frag by default. Pick another one in the list: smoke, healing, repair, revive, EMP, flash,
  concussion, anti-vehicle, incendiary, sticky, throwing knives… If the soldier already has one
  [in hand](#weapons-in-hand), that is the one thrown, and it comes back for the next throw.
- **The flight** goes through the point you clicked, then bounces off the ground, walls, crates, vehicles and
  characters. A moving vehicle carries away the grenade that stopped on it. The work view shows the path as a
  dashed line. **Loft** sets how high it is lobbed, **Bounce** the momentum kept at each hit.
- **Goes off** chooses what triggers it: the end of the fuse, the first contact or coming to rest. A cloud or a
  healing field also has its duration. The timeline grows when needed.
- A MAX has no free hand: it throws nothing.

<a id="impacts"></a>

## Impacts

A right click on the ground, a wall, a roof or a rock adds one of the game's impacts: bullet holes, explosion
scorches, knife cuts, tread marks, blown snow.

- The menu says what the surface is made of ("Surface: Metal") and first offers the impacts the game leaves
  there, by size. Many walls that look like concrete are metal for the game.
- Below, all 70 impacts remain available everywhere, grouped by family. Tread marks follow the direction of the
  click.
- **Again** adds the last one again, adapted to the surface: a hole in metal becomes a hole in rock.
- **✖ Remove this impact** removes the one under the cursor. The Scenery menu counts them and removes them all at
  once. `Ctrl+Z` undoes.

<a id="footsteps"></a>

## Footsteps

Whenever a foot touches the ground, the game's footstep is heard, in the view and in videos. It works with every
animation: the game's, the automatic walk, Mixamo, dances and your own poses.

- The sound depends on the pace (walk, run, landing) and on what is under the foot: metal, grate, rock, wood,
  dirt, grass, snow, shallow water… Without scenery, it is metal. MAX units have their own footsteps.
- The **🔊** menu forces one ground everywhere, sets the footstep volume or turns footsteps off. That volume also
  applies to exports. It is 200% by default: at 100%, the game's own, a walk can barely be heard.

<a id="two-cameras"></a>

## Two cameras

As in Source Filmmaker:

- the **work camera** 🛠 is free, for setting up the scene. It is never exported;
- the **shot camera** 🎥 takes the photo and the video. It is still, and becomes animated as soon as it has a
  key.

`C` or the buttons at the top of the view switch between them. In Shot view, your moves drive the shot camera,
and set a key at the current frame if it is animated. The displayed frame is exactly that of the exported image.

In the work view, a monitor at the top right shows what it films: click it to switch. **📷 Put the shot here**
moves it to where your view is.

<a id="preset-camera"></a>

## Preset camera

The **🎞 Preset camera** button, at the top of the view, creates a camera move around a character.

1. **Filmed character**: the selected one, or the only one in the scene.
2. **Camera move**: 360° orbit, half orbit, 90° arc, rising spiral, push in or pull out, crane, still shot, or
   onboard camera (POV).
3. **Settings**:
   - **framing** (from close-up to wide shot), **field of view**, **distance**, and **height**, from low angle to
     top view;
   - **start side** or **side**, from the list or in degrees: 0° in front, 90° on the character's left, 180°
     behind, -90° on its right;
   - **direction**, **duration** and **speed**: eased, constant, in bursts or drawn with the mouse;
   - **follow the character** if it moves;
   - **erase the old camera keys**. Otherwise, the move is inserted at the start frame, with a cut before and
     after.

While the window is open, the shot camera shows the result live, and **▶ Play preview** plays it. Nothing is
written before **OK**: closing the window restores the previous camera. After OK, the keys stay editable and
`Ctrl+Z` undoes. **🗑 Erase all camera keys** makes it still.

### Onboard camera (POV)

The camera is fixed to the character and follows its every movement, even if you change its animation later.

- **Spot**: eyes, helmet, right shoulder, left shoulder or chest. **Orientation** and **Offset** adjust the
  picture; in Shot view, holding the right button aims the camera and the fly keys shift it.
- **Stabilization** softens the shaking of the head. **Tilt** says how much the picture leans with it: at 0%, the
  horizon stays level.
- Untick **For the whole video** to use it for a moment only: the camera cuts to the character, then goes back to
  the previous shot.
- On the timeline, a green bar shows where it is onboard. In Shot view, `K` sets a new key there: the camera
  moves smoothly from one setting to the other. Reopen the window to change the spot.
- In Shot view, a click goes through the character carrying the camera and picks the one behind.

### Speed curve

The graph under **Speed** shows the camera's speed over time. Drag a point to move it, click elsewhere to add
one, right-click to remove it. The duration and the path do not change: the camera goes faster where the curve is
high, and stops where it touches the bottom.

- For a 360° orbit that loops without a jolt, keep a constant speed, or a curve that starts and ends at the same
  height, above zero.
- **💾 My curves** saves yours under a name. **📤 Share** shows its `.pscurve` file, ready to send. To open one,
  click **📥 Import…** or drop it on the window.

<a id="photo"></a>

## Photo

`P`, or **File > Take a photo**, saves the current frame seen by the shot camera, up to 15360×8640. Format, name
and size are set in the Image tab of the [Export window](#export-window).

<a id="post-processing"></a>

## Post-processing

**View > 🎨 Post-processing…** sets the final image. The view, photos and videos use it, and the project keeps it.

- **Three ready-made looks**: **Neutral**, **Cinema** and **Game (live)**. The last one reproduces the game's
  colors and vignette; it goes with a map's sky, fog and light.
- **Color grading**: exposure, contrast, saturation, temperature, tint, and tone mapping (none, soft filmic,
  contrasty ACES or AgX).
- **Game color grading by hour**: with a map's sky, the game's colors change between day, sunset and night. It
  replaces the tone mapping.
- **Lens**: vignette, film grain, dirt, sun flare and sharpness.
- **Depth of field**: focus on the camera's target or at a given distance, and blur strength. The result is the
  same at every export size.
- **Motion blur**: at 1, the game's at 60 frames per second. A subject the camera follows stays sharp. In the work
  view, only animated actors are blurred.

![Indar: studio before, studio "Game (live)" (version 0.4, with the old Reinhard), game](comparaison_indar_live.jpg)

<a id="export-window"></a>

## Export window

Open it with **🎬 Export**, at the top of the view, or from the File menu. Settings are on the left, the shot
camera's preview on the right. It remembers your settings from one time to the next.

### Shot format

Set it here or with the `▭ 1920×1080` button of the 🎥 Shot bar. It sets the frame of the Shot view and the
proportions of all your images: 720p, 1080p, 1440p, 4K, ultrawide
21:9, cinema 2.39:1, vertical 9:16, square, portrait 4:5, photo 3:2, A4 or custom. Videos and photos are a
multiple of it, from ×0.5 to ×4, or a free width. In 1080p, a ×1 video and a ×2 photo in 4K therefore have the
same framing.

### Video

| Format | Largest size | Good to know |
|---|---|---|
| H.264 (MP4) | 4K | Plays everywhere |
| HEVC / H.265 (MP4) | 8K | Lighter, needs ffmpeg |
| AV1 (MP4) | 8K | Lighter, nothing to install |
| Animated GIF | | No sound |
| Image sequence | | PNG, JPEG, TIFF, WebP, BMP or TGA, with the sound in a `.wav` |

- **Frames per second**: the project's, or from 10 to 120. The length does not change.
- **Bitrate** (H.264 and HEVC): CBR, 1-pass or 2-pass VBR, or CRF, with a target and a maximum bitrate.
- **Range**: the whole timeline, between the in and out points, or custom.
- **Sound** of gunfire and footsteps: included by default, can be unchecked in the options.
- If the file already exists, a window offers to add a number, change the name or overwrite it.

### Image

The current frame, as PNG, JPEG, TIFF, WebP, BMP or TGA, twice the size of the shot format by default. Files are
numbered automatically.

### Working during an export

The video exports in the background, as your scene was when you clicked Export. Go on editing, or open another
project: it does not change. The view is a little less smooth, and the graphics card needs memory for a second
copy of the scene.

- Progress is shown in the status bar and on the taskbar icon. The icon turns red if an export failed while you
  were away.
- Click the status bar to stop an export: the video keeps the frames already rendered. In 2-pass VBR, **Abandon**
  stops it at once, with no video.
- **Queue** sets a video aside, **Export next** starts it as soon as the current one is done. The queue can mix
  projects and maps, but it is lost if you close PlanetStudio.

<a id="game-materials"></a>

## Game materials

Relief, gloss and glowing areas come from the game's textures.

- **Lights**: LEDs, emblems and weapon indicator lights glow with a halo. Those of the bases fade in full day and
  stand out at dawn and at night.
- **Auraxium**: liquid metal, with flames in the faction's colors on the edges, rippling with the timeline.
  Auraxium weapons and vehicle trims have it too.
- **Tank treads**: they roll when the vehicle moves forward or backward between two keys, without slipping.
- **Snowy Biolab**: Biolabs are shown without their end-of-year decoration. To bring it back, right-click the
  Biolab itself, then **❄ Snowy Biolab (Auraximas)**.

Relief and lights can be turned off in the [Graphics quality](#graphics-quality) window.

<a id="graphics-quality"></a>

## Graphics quality

**View > ⚙ Graphics quality…** offers three presets: **Preview**, the fastest, **Balanced**, the default, and
**Final render**. Photos and videos always use Final render, unless you uncheck the box. They are also rendered 2,
3 or 4 times larger, then scaled down, for cleaner edges.

What each setting changes:

- **Anti-aliasing**: MSAA and FXAA smooth the edges, **Smoothed highlights** keeps the sun from shimmering on
  small relief and water.
- **Viewport resolution**: from 50 to 200%. It is the first setting to lower if the view is slow.
- **Shadows**: from off to ultra, more and more precise.
- **Textures**: full size, 1/2, 1/4 or 1/8. Bicubic filtering and sharpness improve close-ups.
- **Bloom**: a halo around very bright areas. Set 0 if you play without it.
- **Ambient occlusion**: darkens hollows, like folds or the foot of the grass.
- **Screen reflections**: smooth floors and metals reflect what is visible in the image.
- **Particles**, **terrain**, **flora** and **water**: their amount, distance and detail. On low quality, water has
  still ripples.

These settings belong to your PC: they are not saved in the project.

<a id="sun"></a>

## Sun

In the **View** menu, set the sun's direction, height, color and strength, or pick Studio, Noon, Morning, Sunset or
Night. A disc shows its direction in the work view, never in exports.

**🔑 Sun key** animates it. Once it has a key, every setting adds one at the current frame, on the **☀ Sun** track of
the timeline.

<a id="shadows"></a>

## Shadows

The sun casts the characters' shadows on themselves, on each other and on the ground. In the **View** menu:

- **Ground shadow** sets its strength, on a scenery's ground too.
- **Scenery shades the characters**: under trees or behind a building, they go into the shade. Uncheck it to keep
  them in the sun, as in a movie: the ground and scenery stay shaded.

<a id="ambiances"></a>

## Ambiances

**View > Ambiance** chooses where the ambient light and reflections come from: the gray studio, Indar (canyons or
savanna), Amerish, Esamir, Nexus, a blue sky or the game's default outdoors. Set its orientation and intensity:
lower it for a night scene.

The background color is set in the same place; **↺** goes back to the original gray. **🔑 Ambiance key** animates the
orientation, intensity and background, but not the choice of ambiance.

<a id="map-scenery"></a>

## Map scenery

**Scenery > 🗺 Choose a map and a place…** loads a piece of a map around your characters: terrain, buildings, rocks,
vegetation, lamps and effects.

### Choosing a place

- Choose Indar, Amerish, Esamir, Hossin, VR or the tutorial. With the **current game**'s folder, the maps are
  today's, with Oshur, Nexus, Sanctuary and Outfit Wars added; **2019 map** goes back to the old one.
- Click on the map: bases are in orange, and the wheel zooms. The place becomes the center of your scene.
- **Radius**: from 30 m to 6 km. Beyond 1 km, loading takes longer and uses more memory. The terrain goes on to the
  horizon anyway.
- **Vegetation** and **Terrain** can be unchecked.
- **Automatic ground height** puts your characters on the ground. Uncheck it to put them on a roof or a platform: the
  scenery moves up and down live.

The scenery can be hidden or removed from the Scenery menu, and the project keeps it.

### Sky and hour

- **Map sky** shows the continent's sky, and its slider goes from dawn to night: sun or moon, planets, stars, clouds,
  and Esamir's aurora with the current game. Clouds drift with the timeline and cast shadows on the ground.
- **The sun follows the hour** (checked by default): the sun's direction, color and strength go with the sky. Uncheck
  it to set the [sun](#sun) by hand.
- The sun's Morning, Noon, Sunset and Night buttons then put the sky at 7:00, 13:00, 20:00 and 0:00.
- **Ambient light from the sky** lights the scene with that sky, instead of the chosen [ambiance](#ambiances).

![Esamir sky at 7:00, 13:00 and 23:00](ciel_esamir.png) ![Indar sky at 7:00, 13:00 and 23:00](ciel_indar.png)

### Fog and sun rays

- **Fog**: the map's own, denser near the ground and tinted by the sky. The slider makes it thicker or lighter.
- **Sun rays**: trees, buildings and characters cut through the sunlit haze. At 1×, it is the game's rendering.
- **Clouds, haze and ground**: amount and brightness of the clouds, terrain colors. At 1×, it is the game.
- On Indar, **Personal Indar look** gives a warmer image, a denser haze and big clouds. **As in the game** removes it.

### Water

Water is transparent, reflects the sky, and its waves follow the timeline. Hossin's and Amerish's swamps have their
algae, foam and rings in the water.

![Hossin swamp](eau_hossin.png)

A character walking in water, up to 1.6 m deep, leaves foam, rings and a wake when it runs. It parts the algae, which
close again in about ten seconds, and its outfit is wet below the waterline.

![Soldier running in the Hossin swamp](sillage_hossin.png)

### Lamps, effects and wind

- **Scenery lamps**: lamps, neons and spotlights light the ground, walls and characters, mostly at night. Set their
  strength with the slider.
- **Scenery effects**: gravity lifts, holograms, geysers, waterfalls, smoke, sparks, insects… The scenery's shields and
  screens are animated too.
- **Plants in the wind**: trees, bushes and grass sway. **Wind** and **Wind direction**, in the Particles menu, set them
  even without particles; at 0, everything is still.
- **Scenery shadows over** sets the area where the scenery's shadows are precise. Farther away, they are softer.

Everything follows the timeline: playback, photos and videos show the same thing.

### Ambient particles

**Scenery > Particles** adds leaves on Hossin, a sandstorm on Indar, snow on Esamir or glowing butterflies on Amerish.
**Auto** follows the map; you can also pick an effect, even without scenery. Set their density, size and wind.

It also snows under roofs: choose **None** for an indoor scene.

![Leaves on Hossin](particules_hossin.png) ![Sandstorm on Indar](particules_indar.png)
![Snow on Esamir](particules_esamir.png)

![The Crown, Indar](decor_crown.png) ![Inside an Indar base](decor_base.png)
![Hossin to the horizon](decor_hossin.png) ![Indar overview](carte_indar.png)

<a id="undo-redo"></a>

## Undo / redo

`Ctrl+Z` undoes, `Ctrl+Y` redoes, `Ctrl+S` saves. Projects are `.psproj` files, in `Documents/PlanetStudio`. They are
also saved on their own, every 2 minutes and on closing: this is set in the File menu.

<a id="first-launch"></a>

## First launch and updates

On first launch, point to the PlanetSide 2 folder with **Browse…** PlanetStudio never searches for it on its own, and
writes nothing to it. To change it: **File > Change game folder…**

- **With the current game alone**: pick its folder, and that is all.
- **With the 2019 version as well**: add it under **2019 version (optional)**, then click **Open**. You then get today's
  maps, with the characters and animations of 2019.

Everything is explained in [Game files](../README.md#game-files), including for version 0.13.0 and older, whose window
was different. The first opening takes a little longer, while the
files are indexed.

**Language**: English or French, in the **🌐 Langue / Language** menu. It starts with that of Windows.

**Updates**: on startup, PlanetStudio checks GitHub for a
[newer version](https://github.com/WowiLoveSchwepps/PlanetStudio/releases). Nothing is installed without your consent: a
window shows what is new, with **Update** or **Stay**. Tick **Don't offer this version again** to stop seeing it. **Help >
Check for updates** reopens it, and **Help > Check on startup** turns the check off.

<a id="shortcuts"></a>

## Shortcuts and flight camera

The **Help** menu opens a window with three tabs: *Getting started*, *Mouse and cameras* and *Shortcuts*. In the last one,
click a key then press the new one. `Esc` cancels, a right click clears. Each action accepts two keys.

The camera flies like a spectator's: hold the right button to look around, and fly with `W`, `A`, `S` and `D` in the
direction you look. The 🚁 menu, at the top of the view, sets the speed, mouse sensitivity, inertia and vertical
inversion.

<a id="limitations"></a>

## Current limitations and next steps

**Characters**

- One NC helmet in the list (`Helmet_NC_Male_All_Look013`) shows an error: its model is missing from the game's files. The
  Auraxium rocket launcher looks like an ordinary weapon.
- Camos do not apply to vehicles. A camo or decal change is not undone by `Ctrl+Z`, and a decal cannot be moved.
- Some vehicles come in several pieces (chassis, turret…) to add and attach separately.

**Shots, grenades and sounds**

- **Turn and shoot here** only turns the soldier on the spot: for a target high up or at their feet, adjust the pose.
- Water does not stop a grenade, and the explosion pushes no one.
- Only shots, impacts, grenades and footsteps are heard: no vehicles, ambience or MAX motors. No obstacle muffles the
  sound.
- A weapon's sound is deduced from its family and fire rate: it may be that of a similar weapon.
- A character floating above the ground, or sinking into it, makes no footsteps.

**Image and scenery**

- There is only one sun. Without scenery, the background is a flat color and the shadow assumes flat ground.
- Water only reflects the sky, not objects or terrain.
- Scenery effects only play on the map's objects, not on those you add.

The technical detail of these limitations is in the [technical documentation](technical.md#feature-details).
