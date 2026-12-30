# Changelog

What changes for the people who use PlanetStudio. The section of a version becomes the notes of its
GitHub Release, which the app shows in its update window and Discord announces.

Add a line under "Unreleased" with each change users can see, and its translation in
[CHANGELOG.fr.md](CHANGELOG.fr.md). When publishing, rename that heading to the version number
(`## 0.12.0`) in both files.

## Unreleased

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
