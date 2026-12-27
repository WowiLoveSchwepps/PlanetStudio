# PlanetStudio: technical documentation

*[Version française](technical.fr.md)* · [Back to the README](../README.md) · [Detailed guide](guide.md)

- [Command-line tools](#command-line-tools)
- [Architecture](#architecture)
- [Decoded formats](#decoded-formats)
- [Publishing a version](#publishing-a-version)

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


## Publishing a version

Publishing a version: bump the version in `Cargo.toml`, then push a tag (`git tag v0.2.0`,
`git push origin v0.2.0`). The `.github/workflows/release.yml` workflow builds the program and
publishes the archive and its checksum.
