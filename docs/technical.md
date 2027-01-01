# PlanetStudio: technical documentation

*[Version française](technical.fr.md)* · [Back to the README](../README.md) · [Detailed guide](guide.md)

- [Command-line tools](#command-line-tools)
- [Architecture](#architecture)
- [Decoded formats](#decoded-formats)
- [Feature details](#feature-details)
- [Publishing a version](#publishing-a-version)
- [Website](#website)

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
- `--pov casque` films from the first model (`yeux`, `casque`, `epaule-d`, `epaule-g` or `torse`:
  eyes, helmet, right or left shoulder, chest); `--pov casque,0.5` adds stabilization, from 0 to 1.
- `--no-shadows` turns shadows off and `--ground-shadow 0.4` sets the ground shadow's opacity.
  `--actors-lit` stops the scenery from shading the characters (they keep the sun under the
  trees).
- Quality: `--quality apercu|equilibre|final`, `--msaa 1|2|4|8`, `--fxaa`, `--no-specular-aa`,
  `--flora-quality basse|haute`, `--water-quality basse|haute`,
  `--terrain-quality basse|moyenne|haute|ultra`, `--shadow-quality off|low|medium|high|ultra`,
  `--brightness 1.2`, `--supersample 2`, `--bloom 1.5`, `--ao 0.8`, `--ao-size 0.1`,
  `--no-bloom`, `--no-ao` and `--no-ssr` (capture: "Balanced" without supersampling by default),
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
  `--decor-ground 218.9` forces the ground height and `--decor-shadow 300` the area with precise
  shadows (`--decor-shadow-far 0` removes the distant ones). `--recent FOLDER` takes the maps of
  the current game, `--old-map` keeps the 2019 one.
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
  direction (dx, dy, dz) hits a surface (repeatable option). With `auto` as the name, it adds the
  bullet hole the game leaves on the material hit; the object and its material are printed.
- Shots: `--fire 0,1.4,30,5` makes the first weapon of the scene fire 5 shots at the studio point
  (x, y, z) from frame 0; a fifth value replaces the material found there (`METAL`…). The instant shown is that
  of `--bake-frame` or `--time`, and `--video` renders the whole burst.
- Grenades: `--throw 0,0,14` makes the first soldier throw a grenade at frame 0, toward the surface
  straight below the point; `--throw 0,0,14,Weapon_NC_HandGrenade001.adr,45` chooses the
  grenade and the loft angle.
- Footsteps: `--steps auto` adds them to `--video` (or `--steps SNOW` to force a ground).
- Without an asset, only the scenery is rendered. `--eye x,y,z`, `--target x,y,z`, `--fov 40` and
  `--size 1280x720` set the camera and the image size.

```bash
planet-studio --capture <game_folder> crown.png --decor Indar:1098,64,300 --eye 150,90,150 --target 0,0,0
flcli carte <game_folder> Indar indar.png     # overview, objects as dots
flcli zone <game_folder> Indar Biolab         # placed actors and instance counts
flcli terrain <game_folder> Indar 0 0         # .cnk1 chunks around (0, 0), coordinate frame check
flcli trous <game_folder> Amerish            # holes in the terrain (base entrances and shafts), by place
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
  namelist.rs       file name reconstruction (cited, stored inside sounds and effects, built, guessed)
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
  grenade.rs        grenade throws: kinds, gesture, flight and bounces computed in one go
  hits.rs           first triangle of an actor in the way of a bullet or a grenade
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
  app/throw_ui.rs   grenades: menu, inspector, flight path in the work view
  app/export_ui.rs  Export window: Video / Image tabs, preview, transport, in and out markers
  app/export_job.rs video export in a second windowless process (`--export-job`): the app sends the
                    project, scenery and settings as one JSON line on stdin, then `stop` if needed;
                    progress comes back on stdout as `@export {json}` lines. A second `stop`, or a closed
                    stdin, also abandons a 2-pass encode
  taskbar.rs        export progress on the app's icon in the Windows taskbar (`ITaskbarList3`)
  quality.rs        graphics quality: settings, presets, applying them to rendering
  post.rs           post-processing: ambient occlusion, bloom, final composite
  app.rs            interface, gizmos, timeline
```

## Decoded formats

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
- **Surface materials**: the game knows what a bullet hits from two places. Objects have one material
  each, `<MaterialType type="ROCKGREY"/>` in their `.adr` (`DEFAULT` or empty on many walls: same
  impacts as `METAL`); their `.cdt` collision files hold none. The terrain has one per square meter:
  the PhysX height grid of the `.cnk0` gives a number per cell, the last block of the tile turns it
  into an ecosystem, and the `.zone` gives the ecosystem's material (`dirtlightbrown`, `snow`…).
  Checked against the blend maps on five continents: where one ecosystem clearly dominates, at least
  98.9% of cells agree. The impact table (`7DC723168BB962CE`) then gives, for each projectile and
  material, the decal, particles and sound.
- **Footsteps**: the impact table also has `SFX_Footsteps` (run), `_Walk` and `_Land` rows, with one
  event per material, the same in both versions of the game. `DEFAULT` gives the dirt step there,
  while for bullets it gives the metal hole. The footstep marks in the animations (`Footsteps`, `LeftFoot`) are not used: the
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
  the hips and neck. Bone lengths stay the soldier's. Hips drives the COG; PELVIS and the twist bones
  (`SHOULDERROLL`, `FOREARM`) are written at rest, because the calculation assumes it and a weapon
  hold turns them (PELVIS by 12 to 27°). Weapons and fingers the FBX does not have are left alone.
- **Weapon holds**: the arms come from the game's third-person idle clips
  (`Male_Rifle_IdleActive_PartialUpper`, `Male_Pistol_…`, `Male_Shoulder_…`, `Male_MedPack_…`,
  `Male_RepairTool_…`, `Male_AceTool_…`; `IdlePassive` for a lowered weapon) over
  `Male_Base_IdleActive_PartialLower`, except the launcher's, which covers the whole body. They are saved as the pose of the bones that have no key.
  Melee models have their blade below the grip: they are turned 180° in the hand.
- **Motifect skeleton**: it is recognized by `LeftShin`, because its `LeftLeg` is the thigh (the
  shin at Mixamo). Its fingers have a metacarpal: the first phalanx is `Index2`, not `Index1`. Its
  rest pose has the hips at the origin and the feet below the ground: it is raised so that the
  lowest bone touches the ground, otherwise the soldier would float one meter up.
- **Material textures**: the role of the channels was deduced from the images (the game's shader,
  `Character.efb`, is not in the archives that are read):
  - `_N` is in DXT5nm format: X in A, Y in G (R copies G, B is a mask). The convention is
    OpenGL's (Y toward the top of the image), checked with the map's curl. Character vertices have
    no normal but a tangent (+u) and a binormal (−v); the normal is their product, in the direction
    given by the tangent's W (mirrored textures). `flcli info` shows this orientation.
  - `_S`: R metal, G gloss (roughness = 1 − G), B emissive, A reflection occlusion. B is certain
    (it lights exactly the LEDs and emblems). G is a gloss and not a roughness: it is higher on
    the eye (231) than on the skin (189), low on TR fabrics (75), and very high on the VS suit,
    satin in the game (240). R and A remain a PBR interpretation that looks consistent (reading R
    as a mere reflection intensity washes out painted helmets).
  - The detail relief (`_DS` + pattern cubemap) repeats over UV1 as many times as the material's
    float parameter `-560293637` says (`forgelight::slot::DETAIL_REPEAT`): 40 on outfits and
    vehicles, 6 on a small scenery object. Without it, a single pattern covers the whole body and
    draws large patches.
  - Rooms and furniture (`BumpRigid`, the game's `bump` shader, disassembled): same principle over
    UV0, but the cubemap is in slot `-1856785929` and the dose in parameter `0x5bd277a0` (0.6 in
    rooms; `Mesh::bump_detail`). The relief is added to the normal (× dose / 2) and roughness becomes
    √(A² + (R² × dose / 4)²). This is the grain of the floor slabs.
  - A relief map or `_S` is data, not a color, whatever its name: in nearly 480 cases a mesh puts a
    texture with an ordinary name there (`norm.dds`, `glass.dds`, `grey.dds`…), which the studio loads as sRGB.
    The shader then brings them back to their raw values (`raw_value`, flags y and z of `motion`);
    otherwise the 126 of a flat relief tilted the normal by 35°. The `_S` is only corrected on the
    scenery. The `Lava` shader (veins of Esamir's corrupted rocks) is left out: it stores something
    else in these slots, and the studio does not reproduce it.
  - `TwoSided` materials (gratings, landing pad markings: 58 models): cut out where the color's alpha
    is below 0.5, no detail relief by default, with an `Overlay` texture applied everywhere over UV1
    (`Mesh::two_sided_overlay`). Without the cutout, 43 of them showed solid plates instead of
    gratings.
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
    a single gold color with alpha 1: its ribs are shiny gold metal, with no emissive (Auraximas decoration).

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
  its alpha. All the surface without a decal has its UV2 collapsed onto an exact corner of the
  square. The game (`Character` shader) reads the texture with a transparent border; the studio
  brings the opacity to zero on the edge of the square, because several textures
  (`decal_ACME_256.dds`) have a rim that is not transparent and used to tint the whole outfit.
  `white.dds`, which fills the slot on VS armors and helmets, is an opaque white square:
  it is treated as "no decal". The catalog keeps the `Decal_*.dds`, without the 32 and 64 pixel
  icon variants.
- **Shadows**: a 4096×4096 depth map rendered from the sun with an orthographic projection,
  recomputed every frame. It is framed on the characters' bones (current position = skinning
  matrix × rest position), with a 40 cm margin for body thickness. The far plane goes 200 m
  beyond, so the ground receives the shadow. 3×3 filtering for soft edges. Against shadow acne:
  depth bias in the shadow pass, and a 1.5 texel offset along the geometric normal turned toward
  the sun. The ground is a 200 m square at grid height (y = 0), drawn in black with the received
  shadow as alpha. With scenery, a second layer of the map (an array of 3) receives the scenery
  alone, framed on its wide area; the characters keep their tightly framed layer (sharp shadow).
  A third one covers the scenery up to 1,500 m (texels of about a meter) and fades in at the edge of
  the second: mountains and bridges cast their shadow far away, and cut the haze there. As the
  scenery is static, it is redrawn only when the sun, the scenery or its area (snapped to a 64 m
  grid) changes. Distant terrain (`.cnk3`) casts shadows into it too.
  The scenery multiplies its color by
  `1 − opacity × (1 − character shadow) × sun not blocked by the scenery`.
- **Maps (`.zone`, versions 1 and 2)**: `ZONE`, version, six absolute offsets (ecosystems, flora,
  invisible walls, objects, lights, unknown), then the terrain grid (64 m tiles; Indar, Amerish,
  Esamir and Hossin are 128 × 128 tiles, i.e. 8,192 m across). The objects section gives, per actor
  (`.adr`), its draw distance and then its 57-byte instances: position, rotation and scale (4 × f32
  each), identifier (u32), "no shadow" (u8) and LOD multiplier (f32). Version 2 (nearly every 2026
  map) only adds one byte before that multiplier: 58 bytes per instance. It is 1 on a few pools and
  on rocks in Oshur; its role is unknown and it is ignored. Rotation is in radians,
  x = yaw (around Y), y = pitch, z = roll, composed like `D3DXMatrixRotationYawPitchRoll`
  (Ry · Rx · Rz); buildings made of several pieces fit together correctly this way. Reading lands
  exactly on the lights offset for every map. Map names are in no other file: they are tried
  directly (Indar, Amerish, Esamir, Hossin, VR, Tutorial, quickload; and in the 2026 game Oshur,
  Nexus, Sanctuary, OutfitWars).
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
- **Biolab scenery** (`forgelight/src/auraximas.rs`): the 2019 build dates from January 13, 2020 and
  still has the Auraximas decoration, on every map (there is even a
  `MutatedTrees_01_AURAXIMAS_Lod0.dma`): Esamir snow and gold ribs on the dome, snow on the ground,
  trees, rocks and planters. `data/biolab.txt` holds the materials of the 14 models in the current
  game, whose vertices are the same; they replace the decorated ones at load time. Only the vines of
  `MutatedTrees_02` stay hidden: the 2019 mesh has no texture coordinates for them. A decorated
  Biolab (`DecorSettings::auraximas`, `--auraximas`) loads its models under a `#auraximas` name.
  `Invisible` or `OcclusionModel` meshes (collision volumes, which made grey
  slabs under the mutant trees) and `Designer` meshes with no texture or painted with the
  `medium_slate_blue.dds` filler color (occluders of the courtyard buildings
  `Common_Structures_CourtyardBuilding_A_Occluder*`, which blocked the windows with a lavender
  panel) are not drawn.
- **Sky (`sky_<map>.xml`)**: missing from the namelist, found by its name. The `<Dome>` section
  lists the dome texture by hour (`sky_Indar_Dome_1200.tga`…, 128 × 256, equirectangular: zenith at
  the top, horizon in the middle). VR reuses Indar's domes; Esamir and Hossin have their own. Without
  a file (quickload), Indar's sky is the fallback.
  **Hossin**: `sky_hossin.xml` is only a draft in 2019, but the real sky of the 2026 game. When the
  current game is open, the studio reads it from there (`RECENT_SKIES`), with its own fog: it puts the
  sun within 1° of its place in five captures, from 17.8 h to 20.1 h. Without it, Hossin keeps the
  unnamed sky used before (hash `0x846A5E589613E65F`), greener and foggier.
  **Amerish**: likewise, the 2026 game shows its `sky_amerish.xml`, redone since 2019. The studio takes
  it when the current game is open, with no hour shift. What follows only applies without it: in 2019
  the same name is an old sky (Indar's domes, dense grey-white fog, neutral color grading) that washed
  out the whole scenery. The game actually showed a sky from `data_x64_0.pack2` with an unknown name (hash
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
  scattered sun. A second probe lights the scene (diffuse and reflections): the same haze, but with only
  25% of the scattered sun (`HAZE_LIGHT_SUN`), otherwise dawn shadows and rooms come out too bright and
  too pink compared with the captures; maps that do not follow the game exposure (below) leave the haze
  out of it. Both are layers of a single texture. That shader reads neither `Range` nor the `<Haze>` veil of `<Post>`: the studio no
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
    image. This is the rule for maps that were not compared with the current game; for Indar, Esamir
    and Hossin, see "Game exposure" below.
  - `<ColorGrading>`: `colorkey` tables by hour (RGB, 256 × 16: x = blue slice × 16 + red,
    y = green), blended between two keys. On Indar, `colorkey_mildcontrast.tga` from 8:00 to 19:30
    (a light S-curve: −0.04 in the shadows, +0.02 in the highlights) and `colorkey_identity.tga` at
    night; Amerish, Esamir, Hossin and Nexus have their dawn, noon, sunset and night tables. Read
    trilinearly on the sRGB-encoded image.
    One measured exception: on Esamir, the 2026 file sets the night table at 22:00, but eight game
    captures between 20:28 and 21:42 show it rising more slowly: about a third per hour from 20:00
    instead of a half, in shadows and highlights alike. Their hour is set on the sun and the planet
    in two of them, and follows the upload time for the others. The studio therefore applies it in
    full at 23:00 (`ESAMIR_NIGHT`); following the file made evenings too blue. The cause is unknown,
    and no capture shows what comes next: 23:00 simply extends the measured rise.

  The bloom strength (`<Bloom Strength>`) of this section is read: 0.05 to 0.15 on Indar depending on
  the time. With the game's color grading and a map sky, the bloom then follows the game (2026
  `tonemap`): the whole image blurred, with no threshold, mixed into the sharp one at that strength,
  the sharp one being reduced accordingly where it is bright. The `bloom` shader also shifts the
  halo's red toward the center and its blue toward the edges. The reach of the halo and this shift
  were set on Esamir captures. The "Bloom" setting multiplies the strength (1 = as in the game);
  players can turn this effect off in the game.
  The scenery's painted lamps (B channel of `_S`) follow `globalLight`: color × 2^(8 B − 4), a gain,
  then, since 2019, a cap on the strongest channel (`g_emissiveCorrectionScale` and `Limit`). The
  color is that of the finished surface, overlaid patterns and grime included: dirty metal painted
  with a medium dose barely glows. With the color of `_C` alone, as for characters' LEDs, the metal
  of the landing pads came out almost twice too bright. The game's program sets the gain and the
  cap: 26 at dawn (`SCENERY_EMISSIVE`, which varies with the hour, see "Two factors" below) and 24,
  set on captures.
  The lens flares (`<Lens>`) of this section are not read. The lens dirt of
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
  and the sky's ambient light, relative to an unchanged Indar noon (×1.62: 0.5 EV under the
  `EvComp`, matched to game captures). The game cross-fades the domes, alpha included; so does
  the studio.
  **Indar**: the studio assembles two of the game's skies. `Sky.xml` (`data_x64_0.pack2`, hash
  `0x2DC4719947363E85`) provides the nebula, the probe and the absence of `<Lens>`;
  `sky_indar_oceans.xml` provides the sun, exposure, dome, fog and clouds (`LIVE_DAY`), with the
  canyons color grading, as in the 2026 client's file. Compared with live game captures between 4.9
  and 9 h, then with a single one around 19.75 h; midday, sunset and night have not been.
  The direction of the sun and other bodies goes from one key to the next along the shortest arc,
  at constant speed: interpolating heading and height separately put the sun 5° too low at 9:00.
  The sun's disc is white, and clouds hide it, wholly or in part, as in a video of the game.
  **Game exposure** (`follows_exposure`: Indar, plus Amerish, Esamir and Hossin when their sky comes
  from the current game). `WhitePoint`, `EvComp` and the sun's `Brightness` are read as exposure values (in
  stops), not as factors: a white point higher by 1 halves the image's brightness. Three numbers are
  enough, the same for every map and hour:
  - a light of brightness L reaches the screen at 2^(L + 7.1 − `WhitePoint`) (`SCREEN_EV`): the dome,
    with L = 16 a − 8 + `EvComp`, the ambient light, the high cloud layer (stratus);
  - the sun at 0.55 × 2^(`Brightness` − `WhitePoint`) (`SUN_LIGHT`), on surfaces and in the air;
  - the sky's light counts for 0.3 in the haze (`FOG_SKY`), otherwise the haze stays bright in the
    shade and drowns the sun shafts.

  That 0.3 share also applies when the haze is lit by its own probe (`fog_in_probe`): at 1, Hossin's
  white, nearly opaque night haze lit itself and came out twice too bright. The haze also veils the sky
  that lights the shade: without it, shadows at Esamir's sunset came out three times too bright and too
  blue.

  All three were set on 41 captures of Indar and Esamir, not read from the game. They replace about ten
  corrections found by eye, per map and per hour, with nearly the same error on those captures:
  simplicity is the gain. The proof comes from Hossin, where these three numbers were not tuned: over 16
  captures, from 17.8 h to night, the average difference from the game (out of 255) goes from 25 to 7 in
  the lower half of the image and from 37 to 13 in the upper half, new sky included. A late-afternoon view
  of Indar (19.75 h), also left out of the tuning of these three numbers, goes from 18 to 11 and from 44 to
  13; Esamir's sunset (13 captures), from 15 to 13 and from 23 to 12. Still wrong: Esamir's ground by day,
  slightly too dark (difference of 9 before, 10 now).
  Amerish came next, without touching these three numbers: over 20 captures, from dawn to midday, the
  sky's average difference from the game goes from 45 to 10, new sky included.
  Midday is only checked on Esamir and Amerish. The other maps keep the previous rule until a recent
  capture shows them.
  **Clouds at this exposure**: the `Cloud` shader divides the cloud's share of haze by
  W = 2^(`WhitePoint` − 7.1) once more than the rest (`cloud_haze_gain`). At night, when W drops to
  0.12–0.16, that share makes the bright veil around the moon. The cloud's own light follows the sun's
  law, and terrain shadows take nothing from it. Its tint (`Color`) is softened (power 1/2.2,
  `cloud_tint`). Clouds cover the sky behind them, except on Indar, where they are added to it
  (`cloud_cover`). Where they cover it, the division does not darken their haze by day and the sun does
  not light them beyond 1: otherwise they came out with twice too much contrast at midday on Esamir.
  Both differences were measured on the captures, not read in the shaders.
  **The probe** has its own exposure: at night, the 2026 skies of Amerish and Indar give the dome a
  `ProbeEvComp`, which `SkyDome` uses instead of `EvComp` for the sky that lights the scene, the haze and
  the clouds (`probe_exposure`). The studio keeps Indar's in the `LIVE_PROBE_EV` table, because it reads
  that sky from the 2019 game. Two captures of Indar at night, not used for any tuning, confirm the
  whole: the moon is white, the sky and its veil 5 to 30% too bright.
  The hour of a capture is read from the sun's height or from the shadows: at dawn, an error of eight
  minutes changes the light by 20%.
  Scenery shadows only remove part of the sunlight: 2 × `Opacity` (the sky's `<Shadows>`, the game's
  `ShadowProjector` shader), that is 60% at 4:00 and 95% during the day on Indar. These values only
  exist in the 2026 game: the `LIVE_SHADOWS` table holds them for Indar, Esamir and Hossin (Amerish reads
  them from its 2026 sky); the other maps keep full shadows. As in the game, a low sun or the moon therefore slightly lights the inside
  of buildings. Character shadows are not affected.
  With a map sky, the light does not go below 5° (`MIN_LIGHT_ELEVATION`), while the disc goes on down
  to the horizon: measured on the length of one shadow, in a single capture.
  `<Includes>` cites two files shared between maps (Hossin, Oshur, the tutorial and VR reuse
  Indar's stars; Esamir, Koltyr and Nexus have their own, and so does Amerish, in 2019 only):
  - `<map>_starfield.xml`, `<Satellites>`: each celestial body is a textured square (a `UVs` cell
    of an atlas such as `esamir_planets.dds`) in the `Orientation` direction (`Yaw` = heading,
    `Pitch` = height, same frame as the sun), `Size` wide as the tangent of the angle (0.075 for
    the sun, 0.65 to 0.85 for the big planet), tinted by `Color`. `<Sun/>` marks the sun; `Depth` gives the draw order. Star fields
    (`indar_starfield01.dds`, `Size` 3) repeat their texture 8 times. Like the game's `Satellite`
    shader, the studio gives stars, planets and nebulae the texture's raw color × `Color` ×
    2^(m × `Brightness` − 8), where m is the average of the three channels. Brightness is therefore
    an exponent: a planet's lit edge shines dozens of times more than its dark side, so that at dawn
    and in daytime only a thin crescent remains, and the stars (12 at night, 2 at 6:00) go out.
    These bodies are added to the sky, dimmed by the fog and the clouds; a planet hides the bodies
    farther away, never the sky. The sun and moon follow the same law on maps at the game's exposure:
    the moon is a hundred times white there at midnight, hence its sharp disc in the haze. Air and
    clouds dim every body twice there, except air in front of the sun, once (`star_or_planet`): measured
    on the dawn sun, the moon and the planet's arc, not explained. Elsewhere, their disc keeps its own setting (`Brightness` brought back so that 12 = color as is);
  - `<map>_Clouds.xml`, `<Clouds>`: `DensityTexture` (`sky_<map>_clouds.dds`) holds three cumulus
    shapes (R, G, B) and a stratus veil (A), blended by `TextureDensityWeights`, with
    `CumulusContrast` (exponent), `CumulusTiling` and `StratusTiling` (repeats), `CumulusScroll`
    (scrolling) and `Color`. The studio projects the texture onto a flat ceiling, reads it
    bicubically (otherwise the contrast brings out the grid of its very enlarged pixels), and lights
    the clouds with the current sun. Their thresholds follow the curve of the `Cloud` shader
    (6x⁵ − 15x⁴ + 10x³). As in the 2026 game, they are laid after the fog, which therefore does not
    erase them, and take its color in the proportion 1,000 × min(`Density`, 0.0008): 80% on Indar.
    `SilverLining` and the internal animation settings
    (`CumulusAnimation*`) are not used.
    `ShadowAlpha` sets the opacity of their shadow on the ground (`g_cloudShadowAlphaPower` in the
    `globalLight` shader, in its `HighQualityLighting` variant): 0.6 to 0.7 on Indar, 0.4 on
    Amerish, none at night on Esamir. The game goes from the lit point toward the sun up to the
    cumulus ceiling (1,000 m), reads the already weighted density there (`CloudBlend` shader),
    multiplies it by 4 and then by `ShadowAlpha`, and removes only the direct sunlight.
    `CloudBlend` changed between the two versions of the game: in 2019 it adds R, G and B; in 2026,
    G covers B by its weight, then R covers the result (`layer_weights`, as soon as the folder of
    the current game is given). At 13:00 on Esamir (R 0.9, G 0.5), adding them made the clouds and
    their shadow too thick: the terrain, almost without sun, looked hazy.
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
  - indices (u16), 12-byte vertices (x, y from 0 to 64 in the quarter, near and far height in
    1/32 m, normal) and one draw batch per quarter.

  A level n chunk covers 4 · 2^(n-1) tiles of 64 m, with one vertex every 2^n m. The frame was
  found by trying every combination (axes, quarter order, direction) and keeping the one where
  shrubs and rocks land on the ground (`flcli terrain`: median gap of 0.9 m on Indar, 1.25 m on
  Hossin, against 2.7 m and more for the other combinations).
  - In the name, `a` follows world z and `b` world x.
  - Quarter 0 is at the minimum corner, 1 toward +z, 2 toward +x, 3 toward +x +z.
  - Within a quarter, the vertices' x and y follow world x and z.

  The studio cuts the terrain into 512 m cells. Each cell comes entirely from the `.cnk1` (within
  the radius) or from the `.cnk3` (beyond), without overlap. The `.cnk0` is used for the ground
  flora (see below), and as the terrain where a base goes underground.

  **Base entrances and shafts.** Only the `.cnk0` mesh has holes. Its height grid is PhysX's (`i16`
  height, then the material of the cell's two triangles): material 127 marks the cells without
  ground, the ones whose triangles are missing (`flcli trous`: about 30 places or more
  on Indar, Amerish, Esamir and Hossin, and 90% of Sanctuary). The game only shows the `.cnk1`, closed everywhere, from afar: drawn up close,
  it blocked doors and shafts. Quarters with holes and their neighbors therefore come from the
  `.cnk0` (one vertex per meter); the others keep the `.cnk1`, six times lighter.
  - Each vertex has two heights. The first is the near one, equal to the grid; the second is the
    next level's, toward which the game blends the vertex with distance (no gap at all between the
    `.cnk0`'s and the near height of the `.cnk1`). The studio blends from one to the other over the
    32 m next to a `.cnk1` quarter, so the two meshes meet without a step.
  - The skirt described below does not hang around a hole: it would close it again.
  - Ground flora follows the terrain as drawn: the near one in these quarters, the `.cnk1`'s elsewhere.

  So that the 128 m quarters do not show:
  - each quarter has its own texture, read without wrapping (`ClampToEdge`): when repeating,
    filtering mixed in the opposite edge of the texture and drew a thin dark line on each edge;
  - a vertical skirt (12 m under near quarters, 40 m under far ones) hangs under the edge seams:
    the near terrain (one vertex every 2 m) and the far one (8 m) do not line up, and the sky showed
    through the cracks;
  - normals of vertices shared by two quarters are averaged;
  - ecosystem detail fades near edges whose neighbor has a different detail;
  - it stays whole until 36 m before its limit (240 m at high quality), then gives way to the baked
    color. The game's `Terrain5LayerLod` shader does not fade it with distance, and captures show it
    whole up to about 220 m, then gone. Fading it from 36 m on, as before, left only 65% of the
    game's fine contrast between 110 and 200 m (93% now);
  - far away, the ground's reflection and smoothness come from `SpecNY` (red and green), as in the
    game's `TerrainLodTile` shader, instead of a constant.
- **Ground flora (`<map>_<a>_<b>.cnk0`)**: same wrapper as the other chunks (`CNK0`, LZHAM alpha),
  4 × 4 tiles of 64 m. Plants are already placed there by the game (34.6 million on Hossin, 55
  million on Amerish). Decompressed contents:
  - 16 tiles: x, y rank (absolute, in tiles: x follows world z, y world x), two u32, then their
    ecosystems (number, then a list of plants per flora layer of the ecosystem), an index, a DDS
    image (ecosystem blend, see below) and a last block, the palette: one byte per PhysX material of
    the tile, the number of its ecosystem (see "Surface materials");
  - a fine terrain mesh: vertices per side, height grid (4 bytes per point), indices (u16), 16-byte
    vertices (x, z from 0 to 64 in the tile, near and far height in 1/32 m, normal on 4 bytes,
    ground tint as B, G, R, A bytes) and one draw batch per tile (up to 5,120 triangles).
  - A plant = packed position (u32) + tint (B, G, R, A bytes, like a Direct3D color). Bits 0 to 13:
    the tile's triangle; bits 14 to 22 and 23 to 31: barycentric coordinates over 512 (their
    histograms decrease linearly and are correlated at −0.5: u + v ≤ 1). `flcli flore` checks the
    frame, with the far heights, against the `.cnk1`: median gap of 0.00 m on Hossin (3.3 m at the 90th percentile with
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
    texture arrays (color as is and blend height; relief).
    These details are read at the position on the map, as in the game, not in the scenery, whose
    origin is the chosen point: otherwise the patterns (bare rock blocks, snowy cracks) slide when
    that point moves.
  - **Ground tint**: color = overlay(vertex tint, blended detail). The tint is drawn as 128 × 128
    points below the blend map (`quad_tint`), the first and last on the quarter's edges. The studio
    used to deduce it from the baked color texture: where two neighboring tiles do not have the same
    ecosystems, the deduction turned olive on one side, with a sharp edge.
  - `FloraModel` material: color (atlas) multiplied by the plant's tint where the `_TM` mask is
    white. The tint goes to the GPU in the (unused) w row of the instance matrix. Rules of the
    `FloraModelInstanced` shader: d = distance / 60 m (height counts half as much); the plant loses
    up to half its height with d, the cutout threshold rises from 0.5 to 1 between d = 0.75 and 1,
    and its normal, normal map included and the same on both sides, is pulled toward the plant's
    vertical by b + t (1 − b), with b = `BiasNormals` and t = `Transmittance`. These settings are in
    each plant's material, under the hash of their name (`flora_params`): t is 0.71 for Indar grass,
    0.85 for Esamir grass, 0.31 for an Esamir pebble. t also drives the lighting, like the leaves' s
    below (against the light, only if `DoubleSided`). `SpecMin`/`Max` and `SpecSmoothnessMin`/`Max`
    bound reflection and smoothness; `EnableSway` at 0 (pebbles, snow chunks) turns the wind off.
    Tangent and binormal are already signed `Float3` values, not bytes: remapped to −1..1 like the
    others, they gave normals about 130° off. Plants follow the slope of the ground (deduced from the
    two rotations each instance receives). They cast no shadow: their material has no `CastShadow` pass.
  - `Foliage` material (trees, bushes): it has a `CastShadow` pass, cut out at 0.5 by the color's
    alpha (`vs_shadow_leaf`, `fs_shadow_leaf`). Where one shadow map texel covers several leaves, it
    is kept at random according to alpha, otherwise a distant tree would lose its shadow. The blue s
    of `_S` is the leaf's translucency (the game's `globalLight`): in the sun, lighting wraps
    around, sat(N·L + s²) / (1 + s²)²; against the light,
    sat(−N·L) · N·V · s · min(1 / max(R, G, B) − 1, 2) is added. At 254 / 255 and above, s falls back
    to 0: the game only keeps its fractional part.
    - Tint (`foliage_params`): the material's own, `OverlayB`, blended with the color as an "overlay"
      on sRGB values, where the red of the relief says so (0.5 = neutral). Hossin's ferns (0.14, 0.17,
      0.13) thus reflect nine times less light than their texture. The `Foliage` shader mixes
      `OverlayB` with `OverlayA` through a noise, but a map's objects go through `FoliageInstanced`,
      which only has `OverlayB`; captures confirm it on four plants.
    - Surface: `_S` gives metal (R²), gloss (G²) and roughness (A), as for the rest of the scenery. A
      leaf whose normal points away from the eye is lit as if seen from the other side. On the back of
      its triangles, it goes toward white (`BacksideDesat`), reflects less (`BacksideSpec`) and its
      texture is blurrier (`BacksideBlur`), each time in proportion to s.
    - Received shadow (`shadow_deep`, `ShadowProjector` shader): each read of the shadow map steps a
      little further toward the sun, up to `LEAF_DEPTH` × s meters. Neighboring leaves therefore do not
      cast a full shadow, and the sun gets inside the crowns. In the game this distance depends on the
      size of its shadow maps, which is unknown: the studio's 100 m are measured on six captures.
    - A plant added by the user gets the tint but keeps a matte surface.
  - `Trunk` material (bark of Indar's trees, Biolab plants): almost the buildings' `Structure` shader
    (`structure_params`, kind 5). An overlaid color (`Overlay`, a `_TC` texture, on the 2nd UV set),
    dosed by the red of the relief, warms the wood; the detail relief (`DetailMask`, `DetailBump`,
    `DetailFrequency`) goes with it. Without this rule, Indar's trunks came out purplish grey instead
    of reddish brown.
- **Anti-aliasing**:
  - MSAA: samples are resolved by the post-processing, as an average weighted by
    1 / (1 + luminance). A plain HDR average, clipped to 1 afterwards, kept a jagged edge wherever
    one side goes above 1 (bright sky, emissives, sun highlight). Each sample is first clamped to 0:
    the shields' distortion can make one negative, and a luminance of −1 divided by zero, which the
    bloom spread into a black square. 2× and 8× are only offered if the
    card supports them for `Rgba16Float` and `Depth32Float` (the
    `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` feature requested when creating the device);
  - foliage: `shade` reads the alpha at the place of each MSAA sample (`sample_pos`), at a mip level
    that much sharper, and keeps only those where it reaches 0.5 (`sample_mask`). The cutout is that
    of an image rendered larger, then reduced. Before, "alpha to coverage" gave the same samples to
    two overlapping leaves: the sky showed through between them, and the crowns got thinner. As in
    the game, alpha is not boosted in the distance;
  - edge of the leaf cards: the center of a pixel straddling that edge is outside the card, where the
    texture, which repeats, returns the leaf of the opposite edge (dotted lines in the sky around the
    trees). The color, the relief and `_S` are therefore read at the "centroid" (`VOut::uvc`);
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
  they are read as linear. The studio follows the principles of the disassembled `SubsurfaceSwamp`
  and `Swamp` passes (`swamp_water` in `render.rs`), with nothing tuned by eye:
  - the algae do not come from `Overlay` but from a mask: the engine's noise texture (`noise.dds`),
    contrasted by 6x⁵ − 15x⁴ + 10x³, read at the position on the map, at two different scales for the
    color (patches of a few tens of meters) and for the surface (speckles);
  - the color is `Tint`, lit by the sun along the bottom's normal and fading with depth, then
    `Overlay` where there are algae: its colors are as dark as the water;
  - open water is smooth and half metallic (metal 0.5, that is 0.25 after the game's square); algae
    have a roughness of 0.55 and `OverlayNM`'s relief. The difference in reflection, more than the
    color, is what draws the patches;
  - the write masks of these passes (`ColorWrite`: 7) leave the G-buffer's alpha untouched. The
    amount of non-metallic reflection is therefore the **bottom**'s: low on mud, higher on a concrete
    slab, which then shows under the water. The studio stores this amount in the alpha of the normals
    image (`shade_gloss`, hence its `Rgba16Float` format), copies that image before the water and
    reads it back (`fs_swamp`);
  - the game blends the water's color with the bottom's in its G-buffer, hence in sRGB values, then
    lights the result once: the bottom shows far less than when blending light. The studio no longer
    has the bottom's color at that point; it recovers it by dividing the light it returns (copy of
    the scene, haze removed) by the light received at the surface;
  - the sky's reflection follows the game's table (`g_brdfLookupTexture`), approximated by
    (1 − cos)⁵ / (1 + 6 roughness²) (`game_dose`, 0.025 off on average) and without the roughness
    floor, which the game keeps for the sun and the lamps;
  - the water replaces the pixel's ambient light, roughness and normal, then writes its depth
    (`fs_swamp_depth`): occlusion and screen reflections see it. The reflections of the bulbs and of
    the sun on the ripples come from there.

  Compared with seven 2026 Hossin captures, from evening to night (none at noon). Rings are
  procedural: one 4 m cell out of two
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
  without writing depth (except swamps), and blends it over the scenery with this alpha, d taken from the image's
  depth (like force fields). The water's color follows the `Subsurface` pass (sea and rivers;
  swamps have their own, see above): in sRGB, 0.65 × `Tint` (grey 0.15 for rivers) plus 3.5 × c² (c⁴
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
- **Water of the recent maps** (`recent_water` in `water.wgsl`, settings in
  `recent_water_params`): the 2026 maps' `Water2019` and `Water2022` materials no longer follow
  `Water2013`. The bottom shows through × tint^(density · depth / 4), the tint being `TintSemantic`
  (sRGB) scaled by the hour (`MinDayColor`, `MaxDayColor`, `MinNightColor`, `MaxNightColor`). The
  water's own color covers it by 1 − 2^(−density · distance) − `DepthOpacityBias`. The reflection
  takes half the sky (Schlick 0.02 × `Reflection`), read with the X axis flipped: it is mirrored
  east to west, as in the game. The sun's glint (power 1536) and its halo (16) are added. Three
  reliefs (`BumpMap1` to `3`) each scroll at their own speed. Compared with Esamir captures (a pool, and
  the lake with the sun behind); the sun's glint could not be. Not reproduced: the scenery reflected from the screen (`g_WaterReflectionTexture`), which left
  patches on pools when tried. `StreamWater2019` rivers use another shader and keep the 2019 rules.
  Esamir's lake is a single sheet (`Esamir_Props_Water_Massive`) at the middle of the map: a water
  sheet is therefore kept as soon as its footprint touches the scenery, no longer only its center
  (`reaches`).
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
- **The game's vignette** (`g_enableVignette`, `tonemap` and `ToneMapLowEnd` shaders, on by
  default): with the game's color grading, the light is multiplied before the curve by
  1 − 0.75 × min(r², 1), where r² = ((W v)² + (H u)²) / (W² + H²), u and v going from −1 to 1 and
  W × H being the image size. The axes are crossed: on a wide image, the top and bottom darken much
  more than the sides. The "Vignette" setting scales its strength (1 = same as the game). The
  exposure of the "Game" look (+0.8 EV) is matched with it.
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
  map, is not reproduced: the studio's sun shafts are computed per pixel, with no map to blur.
  Instead, `fog_sunlit` takes 48 steps (24 in the game; 36 when the image is supersampled), offset
  by a quarter step between the four pixels of a 2 × 2 block, which then take their average.
- **Post-processing**: the scene is drawn in HDR (`Rgba16Float`), then:
  - half-resolution ambient occlusion, the game's (`ambientOcclusion` and
    `ambientOcclusionUpsample` shaders, decompiled), from depth (read back from the
    multisampled target) and from the normal the scene stores, texture relief included (rebuilt from
    the neighbors where there is none): 24 screen points on the game's spiral (a disc 1/8 of the
    image height, capped at the equivalent of 20 m), mirrored by a 2 × 2 pixel pattern. This gives a
    hidden direction and its share; `fs_ao_full` reads them back at full resolution with each
    pixel's normal, over four neighbors that weigh less when their normal differs from the pixel's.
    Grass depends on it: its normal is pulled toward the vertical, so only the foot of the tufts,
    covered by the other blades, gets dark. With a normal taken from depth, whole tufts went dark.
    It fully dims the ambient light (sky, reflections), and partly the direct light (sun, lamps) of
    the scenery: the game keeps √occlusion of it, which the studio approximates with a share of 0.6
    (`OPAQUE_AO`); a plant loses a share (1 − color) of it on its translucent part, and the light
    passing through it stays whole. So every scene pass also writes, into a second target, the light
    that occlusion can remove, after fog, which translucent surfaces fade with their alpha; the
    composite subtracts that light × (1 − occlusion). Characters and added objects only lose ambient
    light;
  - bloom (other than the game's halo, see color grading): extraction above a threshold of 1 (with a progressive knee), 6 downsamples ("dual
    Kawase" filter), upsampling by adding the levels;
  - depth of field (optional);
  - motion blur (optional);
  - composite: color − hidden light + bloom, color grading, into the final sRGB image (occlusion fades
    out on what goes above 1 to 2.5: neons, LEDs, bright highlights);
  - FXAA then sharpening (optional).

  Without effects, the image is the same as before, apart from anti-aliasing on a few edges, now
  averaged in linear light. The grid and gizmos are drawn before occlusion.
- **Scenery materials** (`scenery_lit`, the game's `globalLight`, `pointLight` and `spotLight`
  shaders, disassembled): the metal share (R² of `_S`) replaces the diffuse with a tinted
  reflection, the glaze (G²) lays a white Beckmann reflection on top; both are divided by |L + V|². The map's lamps and those of the scenery's effects follow the current game's law: (1 − d/R)² (R: range), color taken
  without sRGB decoding × intensity. The 2019 shaders had another law, range × (1/d² − 1/R²), which
  gunfire flashes keep. A lamp wraps around the edges of a leaf and goes through it when behind it, by the
  same rule as the sun. Both kinds of lamps use the same strength: checked at night on Hossin's light
  sticks (six captures), not on the other objects with an effect lamp (ammo depots, spawn tubes, Biolab
  domes). The sun and these lamps follow the game's high-quality variant
  (`LightingQuality` at its highest): a GGX lobe widened by the glaze for metal, Smith masking for the
  glaze, and a glaze Fresnel that takes its share from the diffuse, even on a material without glaze.
  With the simple law (the other `globalLight` variant), the ground under a low sun facing the camera
  shone like a mirror: 241 out of 255 against 138 in the game, and 138 with this one. Ambient occlusion
  dims them at composite time (see above). Glowing
  areas: color × 2^(8 B − 4), where B is the blue channel of `_S`, except on foliage (`Foliage`
  material), which keeps this dose in the blue of its relief `_N` (the blue of its `_S` says how much
  light the leaf lets through). Five reliefs out of 26 have one: Hossin's bulbs and yellow flowers,
  and a few spots on Amerish and Biolab trees. Read this way, with no other setting, it gives the bulbs
  the brightness of five Hossin captures, from 21:00 to 1:20; nothing checks it by day. In the game they
  do not light what surrounds them (`EFX_PlantBulbs` only plays particles): the light sticks placed near
  them do, unseen (`Hossin_Props_Lightstick_*`, 2,495 on the map), with a lamp that reaches 20 or 25 m.
  Two factors are calibrated on captures: 30 for lamps (`PLACED_LIGHT`;
  20 with the 2019 textures, whose floors are matte) and 26 for glowing areas (`SCENERY_EMISSIVE`), at
  dawn on Indar (white point 4.65). At other hours, `sky::lamp_gains` makes them follow the white
  point, which behaves as an exposure value (in stops), not as a divisor: when it rises by 1, a placed
  lamp loses half its on-screen brightness, a glowing area 40% (measured at seven hours of Indar and
  Esamir, within 0.33 stop). The sky and the sun follow the same law ("Game exposure",
  above); `Glow` panels, particles
  and gunfire flashes do not follow it yet. Outside the measured white points (4.25 to 8.75), the
  brightness no longer changes: midday on Indar is unverified. Grass reads `_S` differently (`floraModel`: R reflection, G smoothness). Characters
  and added objects keep the previous rule, except for this foliage glow.
- **Ambient occlusion per map**: sharpness, size and exponent come from the map's sky
  (`<Post><AmbientOcclusion>`: 2.667, 0.05 and 3.321 on Indar); the quality settings multiply them.
- **Maps of the current game** (`GameData::set_recent`, `--recent FOLDER` in captures): if the user
  sets the installed game's folder, the whole scenery comes from it: `.zone`, terrain, models,
  textures, effects, beacons (`read_zone` in `decor.rs`). A missing or unreadable map falls back to
  the 2019 one; `--old-map` ("2019 map" checkbox) picks it on purpose, and the project remembers it.
  Characters, weapons and animations stay those of 2019. A file missing from 2019 is looked up in
  the current game. Opened alone, the current game is its own recent game (`GameData::recent`): it is
  recognized by its Oshur archives (`is_current_game`). Faction shields and holograms are not in the `.zone` files.
- **Recent textures**, on a 2019 map and outside the scenery:
  about thirty building and furniture textures (`Common_Structures_*`, `Common_Props_*`) are read, if
  the user sets it, from the installed game, where they were redone since 2019 on the same unwrap.
  The others stay those of 2019, like their models. Nothing is written to that folder.
  Esamir's sky (`takes_recent_sky`) comes from there too: settings, domes, clouds, celestial bodies,
  aurora, and the blowing snow, without its 2019 fog layer. It follows the game's exposure, like
  Indar, Hossin and Amerish. The aurora is at 0.3 of its strength. As in the game, the aurora also shows by day, behind the clouds and the haze.
  The skies of Hossin and Amerish come from there as well (`RECENT_SKIES`).
- **Randomly launched effects** (`RandomEffect` in `<Map>Areas.xml`, `fx/gpu.rs`): around the camera,
  or near the center of the area with `AreaRelative` (snow gusts on Esamir's ridges).
  `MinFrequency` and `MaxFrequency` are read as seconds between two launches: per second, these gusts
  would make a fog that captures of the game do not show.
- **Screen reflections** (`fs_ssr`, after the principle of the game's `SslrCast` and `SslrCompose`):
  at half resolution, the ray reflected by the surface is followed through the image (48 equal
  screen steps, then bisection) until it passes behind something. Strength: 0.19 × (1 − (roughness /
  0.6)^0.55), that is 3 to 4% on a room's floor; fade over the last fifth of the image. As in the
  game's high-quality version, the ray follows the scenery's normal, texture relief included (third
  scene target, `NORMAL_FORMAT`), and the blur grows with roughness and with the gap between
  neighboring normals: the reflection of a neon tube scatters on the floor's grain. Roughness travels in the ambient target's alpha (1: no reflection, the value any
  translucent surface brings it back to). Only the scenery receives them. A tiled photo looks for its
  reflections in the reduced whole image, like the occlusion.
- **Force fields** (`forcefield.wgsl`): the game's `ForceFieldColor`, `ForceFieldColor_planar` and
  `AdditiveGlow` shaders, from their disassembly, with the settings of the material and of the
  actor's palette (`Mesh::params`). The lightning's light is a radiance, divided by the white point,
  while `ForceFieldOpacity` × `ShieldColor` is in image units. PlanetSideLocal does not do this
  division: its lightning is about ten times brighter. Flat fields (`_planar`: spawn tubes, doors)
  are full when seen head-on, and tripled (`PLANAR_FIELD`) to match a capture. Shields read the depth, in a separate pass.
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


## Feature details

What the [guide](guide.md) leaves out: file names, methods, values and differences from the game. What concerns
rendering and formats is above, in [Decoded formats](#decoded-formats).

### Assets and characters

- **Base objects**: nearly 3,400 of these actors are not referenced by any client file, so their name is unknown. It
  is guessed from the files they reference (model, palette, textures), then checked against the index hash. The names
  found are kept in `%APPDATA%/PlanetStudio/namelist_acteurs.txt`.
- **Palette**: the actor's `.dma` palette gives the faction variants of a single model (red `TREquipmentTerminal.dds`
  screen on a `_TR` terminal, color of a shield). Its material too, when it keeps the same vertex layout: the VS female
  Heavy's mesh is shared, `Character` in the `.dme`, and the `…_Auraxium_Lod0.dma` palette is what makes it an Auraxium
  armor (`AuraxiumCharacter`).
- **Shields added by hand** (`ForceField*` materials: shields, IFF doors, warpgate dome): a hexagon grid that fades with
  distance, no cast shadow.
- **Fog sheet**: `Common_Props_Vol_Fog`, which no map places. It thickens where the ground lies more than a meter below
  it, and fades where it touches the scenery.
- **Teleporters**: the game only has particle effects (`TeleportTube_*.xml`), with no model.
- **Full-face helmet**: `<CoveredSlots name="CustomizationHead"/>` in its `.adr` hides the head of the same character
  (the TR infiltrator's hood, for example).
- **NSO robots**: they are called "Common" in the files. Three merged pieces: the body `Armor_Common_Male_Skins_Base`,
  the class armor `Armor_Common_Male_Skins_<class>_001` and the head `Helmet_Common_Male_All_Look001`.
- **MAX**: the exosuit has its own skeleton. The body is `Armor_<faction>_Male_Max_Look001` (NSO:
  `Armor_Common_Male_MAX_Base`, the Defector, with the armor `Armor_Common_Male_Skins_MAX_001`), topped with
  `Helmet_<faction>_Male_Max_Look001` (NSO: `Helmet_Common_Male_All_MAX_001`). A
  `Weapon_<faction>_MaxAntiInfantryLeft001` or `Right001` weapon is linked to the `L_WEAPON` and `R_WEAPON` bones.
  Another MAX weapon (`Weapon_*_Max*`) can be linked to the Defector.
- **Armor and Helmet lists**: `Look00x` armors, `Look001UpgradeNN` upgrades (Auraxium, Holographic, Gold, biome
  variants), `Armor_<faction>_Skins_*` skins (PS_AVA, Arbiter, Havoc, Operative…), class helmets and `All` helmets, and
  for the robots SecurityForce and Aurax armors and Bot, Operative… heads. `*_UI` interface models and female NSO
  helmets (the robot only has a male body) are not offered, and MAX pieces only for the MAX class. The armor goes on top
  of the class's base suit, which keeps its boots and gloves. The dance troupe keeps the default equipment.
- **Game names**: they come from `ClientItemDefinitions.txt` and `Locale/en_us_data.dat`. A variant without its own name
  takes the base armor's ("… (Lit)"); a model the game does not name keeps a name made from the file. The file name stays
  in the tooltip, and the filters accept both.
- **Skins section of the inspector**: it appears when the body is a base outfit (`Armor_<faction>_<sex>_<class>_Base`,
  `…_StealthBase`, `Armor_Common_Male_Skins_Base`) or a MAX body. Only the first armor and the first helmet merged are
  replaced: a soldier assembled by hand with two armors keeps the second one.
- **Merging** (like Source's bonemerge): each bone with the same name takes the parent bone's deformation (world matrix ×
  inverse bind), not its world matrix. About 290 pieces (`CommissarHat` caps, `Look005Upgrade*`…) come from a skeleton
  with different bind orientations: they came out rotated by 90° in front of the face.
- **Default camos**: Digital (TR), African Forest (NC), Forest Greyscale (VS). It takes a character material with a camo
  slot and a relief map. The slot of the TR, VS and NSO infiltrators only contains `norm.dds` (a filler), and the mask of
  their `_N` does not follow the outfit's pieces: the pattern fell there in randomly cut patches. The NC infiltrator has
  its own (AfricanForest).
- **Default decals**: PowerHouse (TR and NC), NS logo (NSO).

### Pose and animation

- **Standing on relief**: if the cursor aims at the bevelled edge or a rib of a prop, the character goes to the nearest
  flat spot, up to 60 cm away. Vegetation does not carry anyone.
- **Between two keys on the ground**, the root follows the relief step by step instead of the straight line, otherwise it
  would go under a staircase. A wall, a railing, furniture or a slope that is too steep stops it.
- **Feet on a slope**: leg IK, for display only. The pelvis lowers and the leg of the higher foot bends.
- **Automatic walk**: cycles from `ThirdPerson.mrn`, at the pace of the distance covered, computed for display. The game's
  saw-toothed cycles are left out. The character turns toward the destination just before leaving, or on the spot if it
  came from somewhere else.
- **Delayed arrival**: all the character's later keys shift by the same amount, those of bones, attached parts and shots
  included.
- **Frames per second**: keys, shots, range and marks move with the rate. With looping off, playback stops on the out
  point; camera recording keeps the full range.
- **Blending**: the mode and body part come from the clip's name (`_Additive`, `_PartialUpper`). The upper body starts at
  SPINELOWER.
- **FBX**: a *With Skin* export works too, the mesh is ignored. Of the file's two takes ("Take 001", empty, and
  "mixamo.com"), the animated one is kept. The hips' motion is scaled to the soldier's legs. Recognized bones: Mixamo's
  (`mixamorig:Hips`, `LeftArm`…) and Unreal's (`pelvis`, `spine_01`, `thigh_l`, `upperarm_r`, `index_01_l`…). If the
  forearm or shin has another name (`upperarm_twist_01_r`, `RightUpLegTwist`), the parent of the hand or foot is used.
- **Horse dance**: computed with inverse kinematics, feet and hands placed first. A bounce on every beat, alternating
  steps, fists crossed as if on reins, the lasso above the head every 8 beats.

### Shots, grenades and sounds

- **A weapon's effects**: the client does not say which ones it uses, they are deduced from its name. Bullet speed and
  spread are studio values; the muzzle light is stronger than the game's, which would not be visible.
- **A weapon's sound**: no game table gives it. It is deduced from its family, empire and fire rate. An automatic weapon
  plays the sound the game made for its fire rate, then its end of burst. Far away, the sound's distant version replaces
  it. The echo is part of the game's sounds, not of the place, and a distant sound does not arrive late: it stays in step
  with the image.
- **Impact sounds**: the one the game gives to the material hit (metal, dirt, rock, snow, ice, wood, glass, flesh); VS
  weapons have their own. Rockets and grenades explode with debris and echo, and switch to their distant version between
  175 and 250 m. For a shotgun, one pellet in three is heard.
- **Material beyond the loaded radius**: unknown, it is then the map's most common one. A shot keeps the material saved
  with it.
- **Grenades**: the gesture, effects, sounds, fuse and highest throwing speed are the game's, the bounces are studio values
  (snow, sand and grass give back less momentum). The effect is deduced from the model's name. The work view shows a circle
  per bounce and a sphere where it goes off.
- **Impacts**: the game gives one material per object, and one per square meter of terrain. Rendering follows its
  `ProjDecal` shader: projection in a box, color and relief from the `DecalSheet` atlas, fading at the box edges, with
  distance and at grazing angles. Frame and rotation are random, as in the game. No map contains any: the game only adds
  them in combat.
- **Footsteps**: read from the motion of the feet. Running from 2.5 m/s, landing when both feet come down together; on the
  spot, a run may therefore sound like a walk. MAX units have footsteps per empire.
- **Objects with no material**: the game gives none to some of them (cargo containers, catwalks of modular walls).
  Following its table, a bullet leaves a metal hole there, but a footstep sounds like dirt.

### Cameras and export

- **Preset camera**: the keys are close enough for the spline to stay on the circle and follow the speed curve. The preview
  writes nothing: exports always use the real camera, and driving it by hand pauses the preview until the next setting
  (except an onboard camera, which is set in the preview).
- **Speed curves**: one `.pscurve` file each, in `Documents/PlanetStudio/curves`. An imported curve with the same name as
  another one gets a number and does not replace it.
- **Photos in tiles**: the whole image is first rendered small. Ambient occlusion reads there what lies outside the tile,
  otherwise a tile's edge would get brighter near a character.
- **"Game (live)" look**: the game's tone mapping and vignette, its color grading table by hour (the sky's `<Post>`), and
  +0.8 EV, matched on captures of Indar from the live server (desert, canyons, savanna at sunset). Contrast, saturation and
  tint stay neutral. The desert sand is not clipped there, whereas the neutral studio burns it.
- **Lens**: one grain per pixel of the exported image, new on every frame. The background blur is a % of the image height.
- **Encoders**: in Rust, without ffmpeg, H.264 with OpenH264 (built from its sources, High profile), AV1 with rav1e, and MP4
  muxing written by hand. ffmpeg can be used instead, with the graphics card's encoders, if the user chooses to download it;
  it is never installed silently. HEVC always goes through it (NVENC, AMF, Quick Sync or x265).
- **2-pass VBR**: the frames wait in a temporary file next to the video, deleted at the end. The first pass measures the
  complexity of each second, the second one distributes the bitrate. A stopped export still goes through both, unless you
  click "Abandon". Closing PlanetStudio abandons it too.
- **Frame rates**: 10, 12, 15, 23.976, 24, 25, 29.97, 30, 50, 59.94, 60, 119.88 and 120 frames per second. The animation is
  resampled.
- **Sound**: a 192 kbit/s stereo AAC track, encoded by Windows, or by ffmpeg when it encodes the video. Without Windows'
  encoder ("N" editions), the sound goes to a `.wav` alongside. If nothing is heard in the range, the video has no audio
  track.

### Rendering and light

- **Texture maps**: color `_C`, relief `_N` (seams, plates, rivets) and `_S` (metal, gloss, reflection occlusion). The B
  channel of `_S` gives the glowing areas, with the color of `_C` alone, no camo and no repeated detail. An LED painted dark
  and saturated (VS turquoise, TR red, NC yellow) is brought back toward full intensity, then pushed beyond the bloom
  threshold (×4). Occlusion does not darken these lights. On the scenery, the glow follows the game's rule and keeps the
  painted color.
- **In capture mode**: `--no-relief` and `--no-emissive` turn relief and lights off, `--emissive 1.5` sets their intensity.
- **Auraxium**: `Look001Upgrade02_Auraxium` armors, `Weapon_*_Auraxium` weapons and `*_Attachment_LitTrim*_Auraxium` vehicle
  trims (Prowler, Sunderer, Galaxy, quad…).
- **Graphics quality**: shadows at 1024 (sharp edges), 2048 or 4096, and 4096 with softer edges on ultra; ground detail
  visible from 60 to 350 m; particles from ×0.5 to ×1.5. Where one texel covers several pixels, bicubic filtering is a
  Catmull-Rom. In a supersampled image, finer textures are read, up to one mip level. On low flora, foliage has its original
  sharp cutout.
- **Presets**: "Preview" has the view at 75%, medium shadows, 1/2 textures, medium terrain and particles, with no occlusion or
  screen reflections (the game's "SSLR"). "Final render" has ultra shadows and terrain.
- **Animated sun**: the azimuth turns the shortest way. After the last key is deleted, the sun stays where that key put it.
- **Indar's panoramas**: there is no `indar_ambient_c.dds`. They are named `indar_canyons_c.dds` (the one cited by the
  `<Probe>` of `sky_Indar.xml`) and `indar_highlands_c.dds` (highlands, savanna trees). Intensity also works in Studio mode, on
  the dome and the fill light.

### Scenery

- **Radius and horizon**: from 30 m to 6 km. The terrain has one point every 2 m and 25 cm per texture pixel within the radius,
  one point every 8 m beyond, up to 2.5 km or the radius + 1 km. Without terrain, the ground height is estimated from the
  objects placed near the place.
- **Ground detail**: up to about 240 m (adjustable), the blend of the `Terrain5LayerLod` shader: color, relief and specular of
  each ecosystem, bounded by the settings of the `.zone`. It is projected onto the plane the slope faces most (top or side),
  with a fade only near edges. Between two ecosystems, the blend height makes pebbles and tufts break through before the
  hollows. The game's tint (a color per vertex) is recovered to within 2 m; beyond the detail, the specular is an average.
  Without `.cnk0`, there is only one ground detail and one rock detail per 128 m quarter, faded over 16 m with its neighbors.
- **Ground flora**: placed up to 60 m around the work view and the shot camera, and placed again when one of them moves 20 m
  away.
- **Drawing**: with instancing, one matrix per object and one draw call per model. Soft shadows go on up to 1.5 km beyond the
  precise area. The objects' levels of detail are not read: always the base model.
- **Water** (`Water2013`): opaque at 25 m deep, it fades out over the last centimeters at the shore. Swamps (`SwampWater`):
  algae from `Hossin_Props_Water_Algae_OC.dds`, foam from `water_foam_algae_C.dds`. The rivers of the recent maps keep the old
  rendering.
- **Sky**: the sun's disc stays where the shadows are, even with a sun set by hand or animated. If the sun is animated, changing
  the hour sets a key. The halo of the low sun comes from `<Lens><Haze SunStr>` (Amerish, Esamir, Nexus). Ambient light from the
  sky counts the dome, the continent's distant relief and the haze; projects saved before this setting keep their ambiance.
- **Haze**: denser near the ground, it takes the sky's color in the viewing direction and the sunlight it scatters. In the
  distance, the scenery fades into it before the edge of the loaded terrain. Sun rays are the game's "Fog Shadows" setting;
  without fog, the air alone makes the beams.
- **Personal Indar look**: the settings made in PlanetSideLocal. It and "As in the game" also set the exposure and temperature of
  the post-processing.
- **Lamps**: the 128 closest among those lighting the view, without shadows (10 m median range). Those at the limit fade in and
  out. With the map's sky, their strength follows the hour.
- **Wind**: each vertex's weight comes from its color (zero at the base, up to 0.4 in the crowns), or from its height for grass.
  The rhythm comes from `<Wind><Sway>`, in the map's sky: gusts every 90 m at 14 m/s on Indar, Amerish and Hossin, wider and
  faster on Esamir. The motion is a drifting 3D noise, as in the game's shaders. Shadows follow.
- **Red beacons** of antennas and towers (`Lights_CommunicationEquip_*_red.xml`, `Lights_OutpostTower_red.xml`): lit for half a
  second every second and a half, they grow with distance to stay visible up to 800 m. When the scenery effects are shown, the
  original lights replace them.
- **Scenery effects**: read from the game's `.fxd` and `.xml`. At most 256 copies of each effect, the closest to the camera.
  Those the game spawns at random around the player (sand, snow, leaves) have the same density, but their positions only depend
  on time and the camera, so that two exports are identical. Their spotlights have no shadows, and the Auraxmas effect is not
  played. Checked for a new scenery, they stay unchecked in older projects.
- **Glowing materials**: holographic screens (`BumpRigidHologram*`), bulbs (`SimpleEmissive`) and the grid of the Biolab tanks
  (`GlowBlend*`) add their light, and black is transparent there. The `Glow` panels of warpgates and Esamir's corrupted trees are
  opaque and dark. All of them follow the intensity of the emissive areas.
- **Scenery shields**: `ForceField` domes, `ForceField_planar` doors tinted in the faction's color, and `AdditiveGlow` for the VR
  shooting range and Esamir's antennas.
- **Ambient particles**: the game's textures (`leaves_strip_02.dds`, `Sand.dds`, `leaves_desert.dds`, `snow_strip.dds`,
  `smoke_mist.dds`, `Bugs_Butterflies_strip.dds`). Their layers are described in `particles.rs`, with the orders of magnitude of
  the game's `.xml` (`Leaves_green_HossinTreeBig_30m_loop`, `Sand_GroundCover`, `Leaves_Desert_Blowing`, `Snow_Blowing_01`,
  `Nexus_Snow_Standard_01`, `Bugs_Butterflies_01`), without reading them. They receive the scenery's shadows and the haze.
- `flcli audit` lists, map by map, the scenery's effects and materials, and what cannot be displayed.

### Files and settings

- **Project**: a `.psproj` (JSON) in `Documents/PlanetStudio`. Without a name, autosave writes `sans_titre_N.psproj`.
- **Configuration**: the game folder, language, keys, flight camera and graphics quality are in
  `%APPDATA%/PlanetStudio/config.json`.
- **Name index**: about 158,000 names for 170,000 files, built once and kept in the `namelist*.txt` files of
  `%APPDATA%/PlanetStudio`.
- **Movement keys**: read by their position on the keyboard (`W` `A` `S` `D` on QWERTY are `Z` `Q` `S` `D` on AZERTY). A key already
  used is removed from the other action.
- **Update**: the archive is downloaded, its SHA-256 checksum verified, and the executable replaced on restart. A version built from
  source never updates itself.

### What is still missing

- `Helmet_NC_Male_All_Look013` is listed, but its mesh (`_LOD0.dme`) is not in the archives. The Auraxium rocket launcher
  (`Weapon_Common_RocketLauncher001_Auraxium`, `Model_RigidSkinned_2Overlay` material with an `Auraxium_4.dds` table) keeps the look
  of an ordinary model.
- The characters' repeated detail relief (`Shared_Characters_*`, chosen by `_DS`).
- The ambiance panorama as a background: it is only 256×128 pixels, too blurry for a backdrop. The grid keeps its color at night, and
  the ground shadow assumes flat ground at y = 0.
- The scale, position and rotation of a decal.
- The sounds of vehicles, ambience, rockets in flight and MAX servos.
- Vehicles made of several `.adr` (chassis, turret…) do not assemble themselves.

## Publishing a version

Publishing a version: bump the version in `Cargo.toml`, rename the "Unreleased" heading of
`CHANGELOG.md` and "Non publié" of `CHANGELOG.fr.md` to that version (`## 0.2.0`), then push a tag
(`git tag v0.2.0`, `git push origin v0.2.0`). The `.github/workflows/release.yml` workflow builds the
program and publishes the archive and its checksum. The version's section of `CHANGELOG.md`, with its
`### Features` and `### Bug fixes`, becomes the text of the Release, followed by the French section in
a folded block. The app's update window shows the one in its own language, or English when there is no
translation. Without a section in `CHANGELOG.md`, the workflow lists the commit subjects.

## Website

The [website](https://wowiloveschwepps.github.io/PlanetStudio/) is in `site/`: a home page per language
(`index.html` and `fr/index.html`, same sections in both), with a shared `site.css` and `site.js`. The rest
comes from `docs/`, and `site/build.py` puts it together:

- the screenshots are those of the README, in `docs/img`;
- the guide is made from `docs/first-scene.md`, then from `docs/guide.md`, one page per line of its table of
  contents (and their `.fr.md` versions);
- the help is made from `docs/help.md` (and `docs/help.fr.md`), on a single page. Each question has its anchor, to give a
  direct link to an answer, for example `/help/#warning`;
- the news are made from `CHANGELOG.md` (and `CHANGELOG.fr.md`): one part per version (`/whats-new/#0.13.0`), its lines
  grouped by their topic, the word before the first colon. "Unreleased" stays hidden, since the site is online before
  the app. The date of a version is that of the commit that wrote its heading;
- the menu and the footer of these pages are those of the home page.

The `.github/workflows/pages.yml` workflow publishes the site when `site/`, `docs/` or a changelog changes on `main`,
with the whole history of the repository for the dates.
It fails if a link is broken, if a part of the guide is missing from its table of contents, or if the two
languages do not have the same parts. The download button always gives the latest Release: it relies on the
name `PlanetStudio-windows-x64.zip`.

To see it on your PC, run these commands, then open <http://localhost:8000>:

```bash
pip install markdown-it-py==4.2.0 pillow==12.3.0
python site/build.py
python -m http.server 8000 -d target/site
```
