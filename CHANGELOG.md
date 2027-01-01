# Changelog

What changes for the people who use PlanetStudio. The section of a version becomes the notes of its
GitHub Release, which the app shows in its update window and Discord announces.

Add a line under "Unreleased" with each change users can see, and its translation in
[CHANGELOG.fr.md](CHANGELOG.fr.md). When publishing, rename that heading to the version number
(`## 0.12.0`) in both files.

## Unreleased

### Features

- Game folder: the window is simpler: pick the folder of your PlanetSide 2 and you are ready, the 2019 version is now only an option

### Bug fixes

- Scenery: with the current game alone, some maps (Hossin, Amerish…) got the wrong sky and lighting unless its folder was set twice; once is now enough

## 0.13.0

### Features

- Export: videos now export in the background; keep editing or open another project meanwhile, the video keeps what you exported
- Export: the queue can mix projects and maps, and takes new videos while one is exporting
- Export: the progress also shows on the app's icon in the Windows taskbar, even with the window minimized; once the exports are over, it turns red if one failed while you were away
- Preset camera: new onboard camera (POV): film from a character's eyes, helmet, shoulder or chest; it follows every movement, even if you change the animation later
- Preset camera: the side can now be set in degrees, next to the list (front, back, profile…)
- Preset camera: draw the camera's speed over time on a graph, point by point, or pick the new "bursts" speed
- Preset camera: save your speed curves under a name and share them as files; open one you received with "Import" or by dropping it on the window
- Characters: right-click a character to put a weapon or tool from the game in its hands, aiming or lowered: rifles, launchers, knives, grenades, medic, engineer and recon tools, MAX arms…
- Grenades: right-click where a soldier should throw a grenade; the gesture, flight, bounces, explosion, scorch mark and sounds all follow from one key on the timeline (frag, smoke, healing, EMP, flash, sticky grenades, throwing knives…)
- Impacts: right-clicking a surface now shows its material (metal, rock, dirt, snow…) and offers the marks the game leaves on it, in every size
- Impacts: "Again" adapts to the surface: a bullet hole in metal becomes one in rock on a rock, at the closest size

### Bug fixes

- Playback: a character walking a long way across scenery no longer slows down the view and exports
- Export: tank treads now roll in exported videos
- Shots: a bullet that hits scenery leaves the mark, effect and sound of what it hits (rock, wood, glass, each kind of ground), no longer always those of metal or of the map's usual ground
- Shots: some weapon skins that could not fire now do ("Heatwave" NS-11A and Decimator, "Jackpot" Decimator, PS1-AV Suppressor…)
- Shots: a character that walks on its own now recoils when firing
- Shots: shortening the timeline no longer moves the selected shot
- Shots: the smoke streaks of explosions are lit by the sun like in the game, no longer glowing white
- Footsteps: each step sounds like what is under the foot (metal, grate, rock, wood, each kind of ground), no longer like metal on every object and the map's usual ground everywhere else
- Biolabs: the "Snowy Biolab" box only shows when you right-click the Biolab itself, no longer the ground around it
- Right-click menu: it no longer closes at once after a quick click in heavy scenery
- Impacts: undoing while the right-click menu of an impact is open no longer crashes the app

## 0.12.0

### Features

- Updates: a window shows the new features and bug fixes before you choose to update
- Camera: switch all the keys already set between eased and linear speed
- Export: HEVC (H.265) video, with NVIDIA, AMD, Intel or CPU encoding through ffmpeg: smaller files than H.264, up to 8K
- Export: videos and photos render much faster, often 2 to 6 times, with the same look
- Export: a window asks before replacing a video that already exists
- Export: the time left counts down during the export
- Biolabs: right-click one to bring back its Auraximas decoration

### Bug fixes

- Terrain: base entrances and shafts are open, as in the game
- Biolabs: no more holiday snow and gold by default, on any map: the dome is plain metal
- Timeline: changing the frame rate keeps the animation's speed
- Timeline: in/out marks, keys and zoom handles are easier to grab
- Characters: aiming at the bevelled edge of a prop now puts them on it
