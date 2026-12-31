# PlanetStudio: detailed guide

*[Version française](guide.fr.md)* · [Back to the README](../README.md) · [Technical documentation](technical.md)

Every feature in depth: settings, behavior and how it follows the game. For a quick illustrated tour,
start with the [README](../README.md).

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

**Asset browser**: about 7,600 actors (`.adr`) and 12,700 models
(`.dme`), with search and categories (characters, weapons, vehicles, base objects, scenery).

<a id="base-objects"></a>

## Base objects

**Base objects** (a browser category, with a TR / NC / VS / neutral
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

![TR, NC and VS shields](boucliers_factions.png)

<a id="creating-a-soldier"></a>

## Create a soldier

**Create a soldier**: pick the faction (TR, NC, VS or NSO), sex,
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

<a id="weapons-in-hand"></a>

## Weapons and tools in hand

**Weapons and tools in hand**: right-click a character in the view (or in the Scene list, then
**🔫 Weapon or tool…**) and pick what it holds. The arms take the game's own hold for that object.
- **The list** gathers the game's weapons and tools by kind, under their official names: rifles,
  pistols, launchers, knives, grenades, mines, medic, engineer and infiltrator tools… It keeps to the
  character's faction and the common weapons, unless "All factions" is ticked. The search accepts
  several words, and hovering over a name shows the object.
- **Aiming / Weapon lowered** switches between the two holds of a firearm. Knives, grenades and most
  tools have a single one.
- **Replacing a weapon**: the new one takes the place of the old one, with its camo and decal. Shots
  already on the timeline move to it if the app can fire it (flamethrowers and toy guns cannot), and
  are removed otherwise. **✖** empties the hand. Each of these is undone with a single Ctrl+Z.
- **A MAX** gets one list per arm, left and right.
- The hold is the pose of the bones that have no key: it stays under the automatic walk, and a bone
  you have posed or animated keeps its own keys.

<a id="links-between-actors"></a>

## Links between actors

**Links between actors**:
- *Bone merge* (like Source's bonemerge): head, helmet or armor pieces follow the parent
  actor's skeleton. Each bone with the same name takes the parent bone's deformation (world
  matrix × inverse bind), not its world matrix: about 290 pieces (`CommissarHat` caps,
  `Look005Upgrade*`…) come from a skeleton with different bind orientations, and used to come
  out rotated by 90° in front of the face.
- *Attach to a bone*: for example a weapon on `R_WEAPON` (to have it held properly, see
  [Weapons and tools in hand](#weapons-in-hand)).

<a id="camos"></a>

## Camos

**Camos** (actor inspector, Camo section): none (original colors), the armor's
default camo (TR: Digital, NC: African Forest, VS: Forest Greyscale) or one of the game's 160 or
so patterns, with a search filter. Pattern scale and intensity are adjustable. The choice also
applies to merged actors (head, helmet) and can be extended to all characters; it is saved in
the project. Boots, gloves, belt, knee pads and emblems keep their colors, as in the game. The
TR, VS and NSO infiltrator suits take no camo: their slot only contains `norm.dds` (a filler
texture), and the mask of their `_N` does not follow the outfit's pieces (the pattern fell there
in randomly cut patches). The NC one has its own (AfricanForest).

<a id="decals"></a>

## Decals

**Decals** (actor inspector, Decal section): none, the armor's own (TR and
NC: PowerHouse, NSO: NS logo) or one of the game's 200 or so decals (`Decal_*`), with a filter
and opacity. It goes on the shoulder pads, as in the game, on top of the camo. Same propagation
and saving as the camo.

<a id="posing"></a>

## Posing

**Posing**: a rotation gizmo (one ring per local axis, plus a free rotation
ring) and a translation gizmo. Angles can also be typed in the inspector. A bone is selected by
clicking a joint or in the bone tree.

<a id="moving-a-character"></a>

## Moving a character with the mouse

**Moving a character with the mouse**: hold the left button on its
body, then drag. It slides along the ground and stays under the cursor, even if a bone was
selected (`Ctrl`: snapped to the grid cells, in the grid's orientation). A simple click always
selects a joint. A right click on the ground in the view offers **➕ Add a soldier here**.

<a id="pose-copy-paste"></a>

## Pose copy-paste

**Pose copy-paste**: `Ctrl+C` copies the pose of the selected
character, `Ctrl+V` pastes it on another character at the current frame (`Ctrl+Shift+V`:
mirrored left / right). The same commands are in the Edit menu, in the inspector and in the
right-click menu of a character in the Scene list. "Paste animation" copies every bone key, not
just the current frame. "Paste position" puts the character at the place and in the orientation
of the copied one (without touching its pose or scale). Between a man, a woman or a robot, the
pose keeps the bone lengths of the character that receives it.

<a id="ground-grid"></a>

## Rotatable ground grid

**Rotatable ground grid**: View > Grid > Rotation (drag, type an angle,
15° steps), or "Align with the selected character". "Put under the selected character" (G key)
puts the grid at its feet, on a roof or an upper floor; conversely, "Put the character at the
center of the grid" brings its feet to the center of the grid (key at the current frame, without
changing its orientation); "Height" adjusts it and "Origin" brings it back to (0, 0, 0). Angle
and position are saved with the project.

<a id="ground-and-walk"></a>

## Ground and automatic walk

**Ground and automatic walk** (in the 🗺 Choose a map and a place…
window):
- **Characters stand on the ground**: a character dragged with the mouse stands on the scenery's
  relief: the terrain, and also building floors, stairs and roofs, walkways and rocks (not
  vegetation). It stays where it is on a slope steeper than the maximum (35° by default,
  adjustable from 5° to 80°). Aiming at the bevelled edge or a rib of a prop puts it on the nearest flat spot, up to 60 cm away.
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

<a id="timeline"></a>

## Keyframe timeline

**Keyframe timeline**: every change sets a key at the current frame. Three
interpolations are available (smooth, linear, step) for new keys; "Speed" in the 🎥 Shot tools
switches all the camera keys already set between eased and linear. A click on a diamond puts the playhead
exactly on its key (the nearest key to the mouse is taken, and the cursor changes on hover);
keys move by dragging and are deleted with a right click, on all four tracks (actors, shot
camera, sun, ambiance), with Ctrl+Z to undo. You can also key the whole pose, loop playback and
change the frame rate: the keys, shots, range and marks move with it, so duration and speed stay
the same (a lower rate may merge keys that are very close, Ctrl+Z brings them back). The video has
its own rate in the export window: 30 fps here still exports a smooth 60 fps video. With in and out points set, playback loops between them (or stops on the
out point when looping is off); camera recording keeps the full range.

<a id="game-animations"></a>

## Game animations

**Game animations** ("🏃 Game animations" tab): about 1,300 clips
from `ThirdPerson.mrn` (running, shooting, reloads, deaths, vehicles, emotes…), with search and a
category filter. A click previews the clip in a loop on the selected character. The "Write to
timeline" button turns it into keys, with speed and repeat settings. You can also keep only a
single pose. The resulting keys can then be edited by hand. With "Root motion", the clip's path
is applied to the actor's position: a run really moves forward (about 4 m/s), a turn turns, and
repeats follow each other end to end.

<a id="animation-blending"></a>

## Animation blending

**Animation blending** ("Blending" section of the Animations tab):
- *Replace*: the clip replaces the existing animation, with a weight from 0 to 1 and fade-in and
  fade-out lengths in frames;
- *Add on top*: the clip is added on top of the animation already there. This is the mode of
  the game's "Additive" clips (recoil, aiming);
- *Body part*: the whole body, the upper body (from SPINELOWER up) or the lower body. You can
  for example keep the legs of a run and put a rifle stance on the upper body.

The mode and body part are chosen automatically from the clip's name (`_Additive`,
`_PartialUpper`).

<a id="fbx-animations"></a>

## FBX animations (Mixamo)

**FBX animations (Mixamo)** (Animations tab, "🎞 FBX animations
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

![Mixamo dance transferred onto a TR soldier](anim_fbx_mixamo.png)

<a id="group-dances"></a>

## Group dances

**Group dances** (at the top of the Animations tab): pick the dance in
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

<a id="shots"></a>

## Shots

**Shots**: an armed soldier fires with "🔫 Shoot" in the inspector (straight ahead of
the barrel), or towards a point with a right click in the view: "🔫 Shoot here", or "🔫 Turn and
shoot here" to face it first. One key on the timeline's "🔫 Gunfire" track gives everything else,
always the same at a given frame: muzzle flash and its light, smoke, ejected casings, tracers,
recoil and the impact on what is hit (scenery, ground or another character).
- The key can be dragged, clicked to find its settings, or deleted with a right click. Settings:
  frame, number of shots, rate, spread, speed, recoil, material hit, tracer. All of it can be
  undone, is saved with the project and appears in photos and videos.
- The material hit is found from the scenery, as for the [impacts](#impacts) (the change applies to
  new shots: older ones keep the material they were saved with).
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

<a id="grenades"></a>

## Grenades

**Grenades**: select a soldier, then right-click where the grenade should land: "💣 Throw a grenade
here", or "💣 Turn and throw here" to face it first. "💣 Throw", in the inspector, throws it straight
ahead. One key, on the same track as the shots, gives everything else, always the same at a given
frame: the gesture, the lobbed flight, the bounces, the explosion, the scorch mark and the sounds.
- **The gesture** is the game's. It plays over any pose, even while walking: the right hand takes the
  grenade from the belt and lets go half a second after the key, while the left one keeps the weapon.
  Uncheck "Throwing gesture" to animate the arm yourself: the grenade then leaves the hand on the
  key's frame.
- **The grenade**: the frag of the soldier's faction, unless you choose another one in the list (smoke,
  healing, repair, revive, EMP, flash, concussion, anti-vehicle, incendiary, sticky, throwing
  knives…). If the soldier already has one [in hand](#weapons-in-hand), that is the one thrown, and it
  comes back for the next throw.
- **The flight** lands on the point you clicked, then bounces off the ground, walls, crates, vehicles and
  other characters. A moving vehicle carries away the grenade that stopped on it. The working view shows it as a dashed line, with a circle per bounce and a sphere where
  the grenade goes off. "Loft" sets how high it is lobbed, "Bounce" the momentum given back by hard ground
  (snow, sand and grass give back less).
- **"Goes off"** chooses what triggers it: the end of the fuse, the first contact or coming to rest. Each
  grenade comes with the game's setting and fuse; a cloud or a healing field also has its duration.
  The timeline grows when needed, so that the whole effect is seen.
- All of it can be undone, is saved with the project and appears in photos and videos. A MAX has no
  free hand: it throws nothing.

<a id="impacts"></a>

## Impacts

**Impacts**: the same right click, on any scenery surface (ground, wall,
roof, rock), adds one of the game's impacts: bullet holes by material (concrete, metal, wood,
glass, dirt…), explosion and grenade scorches, knife cuts, vehicle tread marks (aligned with the
click direction), blown snow.

The menu first says what the surface is made of ("Surface: Metal"), then offers the bullet holes and
knife cuts the game leaves on that material, one button per size. The material is the one the game
itself uses: one per object, and one per square meter of ground. Most walls are metal for the game,
even when they look like concrete; hover the name to see the object and what the game says about it.
Below, all 70 impacts remain available whatever the surface, grouped by family with their size.
"Again" adds the last one again: if it was made for its surface, it adapts to the new one (a hole in
metal becomes a hole in rock). "✖ Remove this impact" removes the one under the cursor, and the
Scenery menu counts them and removes them all at once.

Each impact gets a random frame and
rotation, as in the game, stays stuck to the scenery, can be undone (Ctrl+Z) and is saved with
the project. Rendering follows the game's `ProjDecal` shader: projection in a box, color and
relief from the `DecalSheet` atlas, fading at the box edges, with distance and at grazing
angles (the game only adds them in combat: no map contains any).

<a id="footsteps"></a>

## Footsteps

**Footsteps**: whenever a soldier puts a foot down, the game's footstep is
heard, in the view and in videos. Steps are read from the motion of the feet, so they work with the
game's animations, the automatic walk, Mixamo imports, dances and hand-made poses.
- The pace picks the sound: walk, run (from 2.5 m/s) or landing when both feet come down together. A
  MAX has its own footsteps, depending on its empire.
- So does what is under the foot, as in the game: the object (metal, metal grate, rock, wood…), the
  square meter of terrain (dirt, grass, rock, snow…) or shallow water; metal without scenery. The
  "🔊" menu can force one ground everywhere, set the footstep volume and turn footsteps off.
- The footstep volume (200% by default) also applies to exports: at 100%, the game's own, a walk can
  barely be heard.

<a id="two-cameras"></a>

## Two cameras

**Two cameras**, as in Source Filmmaker:
- the *work camera* 🛠: free, for posing and setting up the scene, never rendered;
- the *shot camera* 🎥: the one that takes the photo and the video. It always exists (still) and
  becomes animated as soon as it gets a key.

Switch between them with C or the buttons at the top of the view. In "Shot" view, orbit, wheel,
pan and F drive the shot camera; if it is animated, every move sets a key at the current frame.
The displayed frame matches the exported image exactly (what is outside is darkened). In the
work view, the shot camera is drawn (cyan pyramid) and a monitor at the top right shows what it
films; a click on it switches to it. "📷 Put the shot here" moves the shot camera to the work
view.

<a id="preset-camera"></a>

## Preset camera

**Preset camera** ("🎞 Preset camera" button at the top of the view): a
three-step window to create a ready-made camera move around a character.
1. *Filmed character*: the selected character (or the only one in the scene; a head, a helmet or
   a weapon points to the body wearing it).
2. *Move*: 360° orbit, 180° half orbit, 90° arc, rising spiral, push in / pull out, crane,
   still shot (the camera is placed without moving), or onboard camera (POV): see below.
3. *Settings* (saved): framing (close-up on the face, close-up on the feet, medium shot, full
   shot, wide shot), field of view (the shot camera's, or set for the shot), distance (automatic:
   the one that gives the framing with that field of view; or set in meters), height (low angle,
   eye level, high angle, top view), side or starting side (from the list, or in degrees next to
   it: 0° in front, 90° on the character's left, 180° behind, -90° on its right; beyond 180° the
   angle carries on from the other side), direction, duration, speed (eased,
   constant, in bursts, or drawn with the mouse: see below), following the character if it moves,
   erasing the old camera keys (otherwise the move is inserted at the start frame, with a hard
   cut before and after), start frame (the playhead's frame when the window opens, editable).

**Onboard camera (POV)**: the camera is fixed to the character and follows every movement.
*Spot*: eyes, helmet, right shoulder, left shoulder or chest. *Field of view*, *Orientation* and *Offset* (in
centimeters, from the spot) set the picture; in Shot view, holding the right button aims the camera and
the fly keys shift it. *Stabilization* softens the shaking of the head, without ever detaching the
camera from the character. *Tilt* says how much the picture leans with the head: at 0% the horizon
stays level. Untick "For the whole video" to use it for a moment only: the camera cuts to the
character at the start frame, then goes back to the previous shot. Nothing is frozen: if you change
the character's animation or path later, the camera follows. On the timeline, a green bar shows where
the camera is onboard. In Shot view, K sets a new key there, even with the character carrying the
camera selected: the camera moves smoothly from one setting to the other. Reopening the window on an
onboard camera brings back its settings, to change its spot or its stabilization. In Shot view, a click goes through the character carrying the camera and picks the one behind.

**Speed curve**: the graph under "Speed" shows the camera's speed (height) over time (left to right),
with the playhead in red. Drag a point to move it, click elsewhere to add one, right-click to remove
it; the speed then becomes "custom". Only the shape matters: the duration and the path stay the same,
the camera goes faster where the curve is high, slower where it is low, and stops where it touches
the bottom. At constant speed a 360° orbit loops without a jolt; so does a curve that starts and ends
at the same height, above zero.

**Keeping and sharing a curve**: "💾 My curves" saves the one in the graph under a name and lists the
ones already saved. "📤 Share" shows its `.pscurve` file in Explorer, ready to send; the other person
opens it with "📥 Import…", or by dropping it on the PlanetStudio window. Curves are kept in
`Documents/PlanetStudio/curves`, one file each; an imported curve with the same name as another one
gets a number and does not replace it.

**Live preview**: while the window is open, the shot camera (Shot view, monitor and aiming
pyramid in the work view) shows the shot computed with the current settings; changing a setting
switches to Shot view. "▶ Play preview" plays it from its start. Nothing is written before OK:
Cancel or closing the window restores the previous camera, and exports always use the real
camera (a message says so when you save, export or take a photo during a preview). Driving or
editing the shot camera by hand pauses the preview until the next settings change; an onboard
camera, though, is aimed right in the preview, and Ctrl+Z undoes the gesture.

A summary says what will happen; **OK** writes exactly the preview's path onto the shot camera
(keys close enough for the spline to stay on the circle and follow the speed curve) and switches to
Shot view: press Space to watch the move. The keys stay editable; Ctrl+Z undoes. "🗑 Erase all camera keys", at
the bottom of the window, makes the shot camera still.

<a id="photo"></a>

## Photo

**Photo** (P, or File > Take a photo): the current frame seen by the shot
camera, with the settings of the Image tab of the Export window (format, name, size), up to
15360×8640. Large images are rendered in tiles: a 4K image supersampled 3× or 4×, or an 8K one,
no longer runs out of graphics card memory. The whole image is first rendered small: ambient
occlusion finds what lies outside the tile there, otherwise each tile edge would suddenly get
brighter near a character.

<a id="post-processing"></a>

## Post-processing

**Post-processing** (View > 🎨 Post-processing…, saved in the project;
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
  The last one uses the game's tone mapping, color grading by hour and vignette, plus +0.8 EV, matched on
  captures of Indar from the live server (desert, canyons, savanna at sunset). Contrast,
  saturation and tint stay neutral. The game does not clip the desert sand (the neutral studio
  burns it). It goes with the map's sky, fog and ambient light.

  ![Indar: studio before, studio "Game (live)" (version 0.4, with the old Reinhard), game](comparaison_indar_live.jpg)

<a id="export-window"></a>

## Export window

**Export window** (🎬 Export button of the view, or File > Export), in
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
- **Video tab** — formats: H.264 (MP4, up to 4K), HEVC / H.265 (MP4, up to 8K,
  needs ffmpeg), AV1 (MP4, up to 8K), animated GIF, image
  sequence (PNG, JPEG, TIFF, WebP, BMP, TGA); size: a multiple of the shot format (×0.5, ×1,
  ×1.5, ×2, ×3, ×4) or a free width; frames per second: the project's, or 10, 12, 15, 23.976, 24,
  25, 29.97, 30, 50, 59.94, 60, 119.88, 120 (the animation is resampled, its length does not
  change); bitrate: CBR, 1-pass VBR, 2-pass VBR, CRF, with target and maximum bitrate (H.264, HEVC);
  range: whole timeline, in / out (markers set under the preview, draggable, saved in the
  project and visible on the timeline) or custom. If a file with the same name exists, a window
  asks whether to add a number, choose another name or overwrite it.
- **Image tab**: the current frame, as PNG, JPEG (adjustable quality), TIFF, WebP, BMP or TGA;
  file name, automatic numbering so nothing is overwritten, size as a multiple of the shot
  format (×2 by default), post-processing and render quality in the window.
- **Working during an export**: a video export runs in the background, in a second windowless
  PlanetStudio. It keeps the project, the scenery and the settings as they were when you clicked
  Export: you can go on editing, or open another project, without changing the video. The status
  bar shows the progress; click it to open the window and stop the export. The app's icon in the
  Windows taskbar shows it too, even with the window minimized; once no export is left, it turns red if
  one failed, until you come back to PlanetStudio. The view is less smooth
  meanwhile, and the export needs graphics memory for a second copy of the scene. Closing
  PlanetStudio during an export asks first. A stopped export keeps the frames already rendered; in 2-pass
  VBR they still go through both passes, unless you click "Abandon" (no video is written then, nor when
  PlanetStudio is closed).
- **Queue**: the "Queue" button sets a video aside, "Export next" starts it as soon as the current one is
  done. The queue can mix projects and maps; exports run one at a time. It is not kept when
  PlanetStudio closes.
- **Sound** of gunfire and footsteps (Options section, on by default): a 192 kbit/s stereo AAC track in MP4 files,
  encoded by Windows (or by ffmpeg when it encodes the video); a `.wav` file next to an image
  sequence. A GIF has no sound, and a range with nothing to hear gives a video with no audio track. If
  Windows' AAC encoder is missing ("N" editions), the sound is written to a `.wav` file alongside.
- In Rust, without ffmpeg: H.264 with OpenH264 (built from its sources, High profile), AV1 with
  rav1e, MP4 muxing written by hand. 2-pass VBR sets the frames aside in a temporary file next
  to the video (deleted at the end): an analysis pass measures the complexity of each second,
  and the second pass distributes the bitrate accordingly. ffmpeg (with GPU encoders) can be
  used instead if you choose to download it; it is never installed silently. HEVC has no built-in
  encoder: it always goes through ffmpeg (NVENC, AMF, Quick Sync or x265).

<a id="game-materials"></a>

## Game materials

**Game materials**: on top of the color (`_C`), rendering uses the
game's maps:
- `_N`, the relief (normal map): seams, plates, rivets;
- `_S`, the gloss: metal, gloss and reflection occlusion;
- the B channel of `_S`, the glowing areas: LEDs, emblems and weapon indicator lights.
  Their color is that of `_C` alone (no camo, no repeated detail); an LED painted dark and
  saturated (VS turquoise, TR red, NC yellow) is brought back toward full intensity, then pushed
  beyond the bloom threshold (×4): it glows like a neon, with a halo. Ambient occlusion does not
  darken these lights. On the scenery (base neons and indicator lights), the glow follows the game's
  rule and keeps the painted color; with a map's sky, it fades in full day and stands out at dawn and
  at night.
- **Auraxium armors** (`Look001Upgrade02_Auraxium`): liquid metal as in the game, black chrome
  facing the camera, flames in the faction's colors on the edges (TR red, NC blue and gold, VS
  purple and turquoise), marbled and embossed, rippling with the timeline (the game shader's
  high-quality version). Auraxium weapons (`Weapon_*_Auraxium`), with their own settings, and
  the vehicles' Auraxium trims (`*_Attachment_LitTrim*_Auraxium`: Prowler, Sunderer, Galaxy,
  quad…) get the same metal. Biolabs are shown without the end-of-year
  (Auraximas) decoration that the 2019 files still have. To bring it back on one of them (gold ribs,
  snow inside), right-click the Biolab itself (dome, feet, floor…, not the ground around it) and tick
  "❄ Snowy Biolab (Auraximas)": it is saved with the project.
- **Tank treads** (`TankTread` material: Prowler, Vanguard, Lightning, Colossus): they roll as
  the vehicle moves along its position keys, forward or backward, without slipping on the
  ground; sliding sideways does not turn them.

Relief and lights can be turned off in the Graphics quality window (and in capture mode with
`--no-relief` and `--no-emissive`; `--emissive 1.5` sets their intensity).

<a id="graphics-quality"></a>

## Graphics quality

**Graphics quality** (View > ⚙ Graphics quality…), in the spirit of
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
- **bloom**: a halo around very bright areas (LEDs, emblems, weapon indicator lights). On a map
  with the "Game" look, it is as subtle as in the game; 0 if you play without bloom;
- **ambient occlusion**: darkening of hollows (armpits, folds, under plates, foot of grass tufts), with
  its size;
- **screen reflections**: smooth floors and metals of the scenery faintly reflect what is visible in
  the image, characters included (the game's "SSLR" setting); off in "Preview";
- **particles**: number of ambient particles (×0.5 to ×1.5, on top of the scenery's density);
- **terrain**: distance up to which ground and rock detail is visible (60 to 350 m);
- **flora**: on high quality, foliage edges are smoothed by MSAA; on low, the original
  sharp cutout;
- **water**: on high quality, animated swell (following the timeline) reflecting the map's sky;
  on low, still ripples and the ambiance's reflection;
- three presets: **Preview** (view at 75%, medium shadows, 1/2 textures, no occlusion, medium
  terrain and particles), **Balanced** (default) and **Final render** (ultra shadows and
  terrain).

Photos and videos use "Final render" whatever the view quality (a box to uncheck to keep the
view's quality), with adjustable supersampling: the image is rendered 2× (default), 3× or 4×
larger, then scaled down. These settings are machine preferences, saved with the studio's
configuration, not in the project.

<a id="sun"></a>

## Sun

**Sun** (View menu): azimuth, height above the horizon, color and intensity,
with five presets (Studio, Noon, Morning, Sunset, Night). A rayed disc shows its direction in
the work view (can be turned off); it appears neither in the shot view nor in exports. The
settings are saved in the project; "Studio" is the original lighting.
The sun can be animated like the shot camera: "🔑 Sun key" (View menu, or "☀ Sun" in the
timeline) sets a key at the current frame. Once it has keys, every sun setting (preset
included) sets a key at the current frame. Keys appear on the "☀ Sun" track of the timeline:
drag to move, right click to delete. After the last key is deleted, the sun stays where that
key put it. Between two keys, the azimuth turns the shortest way; interpolation follows the
timeline's choice (smooth, linear, step). Undo / redo covers sun keys.

<a id="shadows"></a>

## Shadows

**Shadows** (View menu): the sun casts the characters' shadows on
themselves, on each other and on the ground. The ground is invisible and only shows the shadow,
whose opacity is adjustable ("Ground shadow"). In a scenery, this opacity also darkens the
scenery's ground under the characters' shadows (and not just the direct sunlight), where the
sun reaches. Under a dense canopy (Hossin) or behind a building, a low sun (Morning, Sunset,
Night) leaves the characters in the scenery's shadow: only the ambiance lights them, with no
sun highlight. Unchecking "Scenery shades the characters" keeps them lit by the sun (movie
lighting); the ground and scenery stay shaded. These settings are saved in the project; photos
and videos use them.

<a id="ambiances"></a>

## Ambiances

**Ambiances** (View menu > Ambiance): ambient lighting and reflections come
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

<a id="map-scenery"></a>

## Map scenery

**Map scenery** (Scenery menu > "🗺 Choose a map and a place…"): the
buildings, props, rocks and vegetation that the game places on Indar, Amerish, Esamir, Hossin,
VR, the tutorial and `quickload`.
- If the **current game**'s folder is set (**File > Change game folder…**), the maps are today's,
  with Oshur, Nexus, Sanctuary and Outfit Wars added. The **2019 map** checkbox goes back to the old
  map.
- The map overview is assembled from the terrain tiles; objects are marked in orange to spot
  the bases. A click picks the place, the wheel zooms.
- Everything within the chosen radius (30 to 1,000 m) is loaded in the background, with or
  without vegetation. The place becomes the scene's origin, where the characters are.
- Vegetation includes the ground flora, placed by the game plant by plant (grass, ferns,
  bromeliads, cattails, water lilies on Hossin's water, Amerish pebbles…) with each plant's own
  tint. As in the game, it follows the camera: it is placed up to 60 m around the work view and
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
  precise than the mesh) and, up close (up to about 240 m, adjustable with the terrain quality),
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
- With the game's **recent maps** (2026), lakes and pools follow the game's new water: visible
  bottom, scrolling ripples, a subtler sky reflection. Esamir's
  great lake shows up wherever the scenery is centered. Rivers keep the old rendering.
- **Hossin and Amerish swamps** (`SwampWater` material) use the game's textures: dark, murky water
  speckled with algae almost as dark (`Hossin_Props_Water_Algae_OC.dds`), which stand out mostly
  by their reflection: open water returns the sky, the low sun and the light of the bulbs, algae
  do not. Bubbly foam (`water_foam_algae_C.dds`) lines the banks, ripples glide with the timeline,
  and rings in the water (drops, fish) appear and spread here and there on open water ("Water"
  quality high). The bottom matters too, as in the game: a sunken concrete slab shines more than
  the mud.

  ![Hossin swamp](eau_hossin.png)
- **Walking in water**: a character moving through the scenery's water (up to 1.6 m deep)
  stirs it as in the game. Behind its legs, the water is churned: milky, covered with foam
  patches that thin out and settle in two or three seconds, with eddies. Rings leave its legs in
  step with its footsteps and spread (a V-shaped wake when it runs). In swamps, it parts the
  algae: the open channel, edged with a ridge of pushed-back algae, slowly closes again (about
  ten seconds). Standing still, it only leaves a small clearing in the algae and faint rings.
  Its outfit is wet below the waterline, darker and glossier, and higher up when it runs
  (splashes). The wake is replayed from the timeline: playback, photos and videos give the same
  one, at any frame.

  ![Soldier running in the Hossin swamp](sillage_hossin.png)
- Scenery is drawn with instancing (one matrix per object, one draw call per model) and casts
  its shadows on the characters. "Scenery shadows over" sets the area where they are
  precise; beyond it, softer shadows go on up to 1.5 km.
  Trees and bushes cast a shadow cut out leaf by leaf; grass casts none, as in the game.
- The map's sky (the dome painted by the game for each continent) is drawn behind the scenery.
  In the Scenery menu, "Map sky" shows or hides it, and the "hour" slider picks the time of day:
  night, dawn, full day or sunset.
- The sky also has its **celestial bodies** and **clouds**, read from the game files for each
  map: the sun's disc (the moon at night), the planets (Esamir's big pale planet and small one,
  Indar's, reduced to a crescent by day…), star fields that light up at night, and the game's cloud layer (animated cumulus and
  stratus, lit by the sun, with a bright rim against the light). If the current game's
  folder is set, Amerish, Esamir and Hossin get their present-day skies, with Esamir's **aurora**, bright at
  night and pale by day. The sun's disc follows the studio's light: it stays
  where the shadows are, even with a sun set by hand or animated. Clouds drift with the
  timeline, and hide the sun when they pass in front of it. As in the game, the cumulus clouds **cast shadows on the ground**: their patches
  move over the scenery and the characters, darker or lighter depending on the map and the hour.

![Esamir sky at 7:00, 13:00 and 23:00](ciel_esamir.png) ![Indar sky at 7:00, 13:00 and 23:00](ciel_indar.png)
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
  buildings, terrain and characters, as far as the distant shadows reach.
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
  project. With the map's sky, they follow the hour as in the game: faint by day, strong at dawn and at
  night.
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

![Leaves on Hossin](particules_hossin.png) ![Sandstorm on Indar](particules_indar.png)
![Snow on Esamir](particules_esamir.png)

![The Crown, Indar](decor_crown.png) ![Inside an Indar base](decor_base.png)
![Hossin to the horizon](decor_hossin.png) ![Indar overview](carte_indar.png)

<a id="undo-redo"></a>

## Undo / redo

**Undo / redo**, and projects saved as `.psproj` (JSON) in
`Documents/PlanetStudio`.

<a id="first-launch"></a>

## First launch and updates

On first launch, PlanetStudio asks for a PlanetSide 2 folder (**Browse…** button): the current
game or the 2019 version (see [Game files](../README.md#game-files)). It never searches your disk for the game on its own. The path is saved in
`%APPDATA%/PlanetStudio/config.json` and can be changed from **File > Change game folder…**.
To use the current game alone, set its folder in both fields of the window. To combine it with the 2019
version, set it under **Current game** only: the maps are then today's, with their buildings, terrain and textures. Characters
and animations stay those of 2019. The
studio reads that folder and never writes to it.
PlanetStudio then indexes the file names once (about 158,000 names for 170,000 files) and caches them
in `%APPDATA%/PlanetStudio`, in the `namelist*.txt` files.

The interface is available in English and French. On first launch, it follows the language of
Windows (French for a French Windows, English otherwise); change it any time from the
**🌐 Langue / Language** menu (the choice is saved in `config.json`).

On startup, PlanetStudio asks GitHub whether a newer version exists in the
[Releases](https://github.com/WowiLoveSchwepps/PlanetStudio/releases). Nothing is installed without
your consent: a window lists the new features and bug fixes, with two choices, **Update** or **Stay**
on your version. The window comes back on next startup, unless you tick **Don't offer this version
again**; **Help > Check for updates** reopens it any time. The update downloads the archive, checks its
SHA-256 checksum, replaces the executable, and takes effect on restart. The check can be turned off in
**Help > Check on startup**. A version built from source never updates itself.

<a id="shortcuts"></a>

## Shortcuts and flight camera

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

<a id="limitations"></a>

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
  run may sound like a walk. The game does not state the material of some objects (cargo containers,
  catwalks of modular walls): following its table, bullets leave metal holes there but footsteps sound
  like dirt.
  No game table links a weapon to its sound: it is deduced from its family, empire and fire rate, so
  it may be that of a similar weapon. The echo is part of the game's sounds, not of the place, and no
  obstacle muffles the sound. A distant sound does not arrive late: it stays in step with the image.
- Shots: the client does not say which effects a weapon uses, so they are deduced from its name.
  Bullet speed and spread are studio values, and the muzzle light is stronger than the game's, which
  would not be visible. Beyond the loading radius (1 km at most), the ground material is unknown: it is
  the map's usual one. "Turn and shoot here" only turns the
  body around the vertical: for a target high up or at the soldier's feet, adjust the pose.
- Grenades: the gesture, effects, sounds, fuse and highest throwing speed are the game's; the bounces are
  studio values. The effect is deduced from the model's name. Water does not stop a grenade, and the
  explosion neither pushes nor hurts anyone.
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
