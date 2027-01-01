# Help

*[Version française](help.fr.md)* · [Back to the README](../README.md) · [Detailed guide](guide.md)

Answers to the questions you may have before downloading, and what to do when something gets in the way. To learn how
to use PlanetStudio, follow [Your first scene](first-scene.md) instead.

## Before you download

<a id="account"></a>

### Is my account at risk?

PlanetStudio reads the game's files on your disk, and that is all. It does not change them, does not touch the game while
it runs, does not connect to its servers and never asks for your account.

It is a player's project, not affiliated with Daybreak Game Company: it cannot promise anything on their behalf.

<a id="internet"></a>

### Does it send anything over the Internet?

No: your projects, photos and videos stay on your PC. PlanetStudio only contacts GitHub, to know whether a new version
exists, and to download an update or ffmpeg if you ask for it. To turn the check off, uncheck **Help > Check on startup**.

<a id="requirements"></a>

### What do I need?

- Windows 10 or 11, 64-bit. There is no Mac or Linux version.
- A graphics card that supports Vulkan, with an up-to-date driver.
- The files of PlanetSide 2, which is free.

The larger the scenery, the more memory it takes.

## First launch

<a id="warning"></a>

### Windows shows a warning

"Windows protected your PC" appears for programs that are little known and have no paid signature, like PlanetStudio. If
your zip does come from the [official page](https://github.com/WowiLoveSchwepps/PlanetStudio/releases), click **More info**, then **Run
anyway**.

To check the file, open PowerShell in the zip's folder and type:

```powershell
Get-FileHash PlanetStudio-windows-x64.zip
```

The result must be the same as in the `.sha256` file published next to the zip, apart from capital letters. If it is
different, do not run the program, and download it again.

<a id="folder"></a>

### Which folder should I choose?

The one where the game is installed. It contains a `Resources\Assets` folder.

- **With Steam**: in your library, right-click PlanetSide 2, then **Manage > Browse local files**. It is usually
  `Steam\steamapps\common\PlanetSide 2`.
- **Without Steam**: it is the folder you chose when you installed the game.

Click **Browse…** and pick it: it opens right away.

With PlanetStudio 0.13.0, the window has two fields to fill in: pick this folder under **Current game**, then the same one
under **Game folder**.

<a id="2019-version"></a>

### Do I have to download the 2019 version?

No, the current game is enough. The 2019 version is only there to bring back its characters, weapons and maps. If you
want it, follow [these steps](../README.md#2019-version).

<a id="not-found"></a>

### "Game files not found in this folder"

You probably chose a folder too high or too low. The right one contains `Resources\Assets\data_x64_0.pack2`. If that file
does not exist, the game is not fully installed: finish installing it, then try again.

<a id="first-opening"></a>

### The first opening takes a long time

This is normal: PlanetStudio lists the game's files. It then keeps the list, and the next openings are faster.

## In PlanetStudio

<a id="slow"></a>

### It is slow

Try this, in order:

1. **View > ⚙ Graphics quality…**, then the **Preview** preset.
2. Lower the **viewport resolution** in the same window.
3. Load the scenery again with a smaller **Radius**, or without **Vegetation**.

The first two settings only change the view: your photos and videos keep the best quality.

<a id="wrong-camera"></a>

### My video does not show what I see

The video comes from the shot camera 🎥, not from your work view 🛠. Press `C` to see what it films, or click **📷 Put the
shot here** to bring it where you are. Everything is explained in [Two cameras](guide.md#two-cameras).

<a id="too-dark"></a>

### My character is all dark

It is in the shade of a tree, a building or the terrain. Change the hour, move it, or uncheck **Scenery shades the
characters** in the **View** menu (see [Shadows](guide.md#shadows)).

<a id="no-sound"></a>

### I hear nothing

Only shots, impacts, grenades and footsteps make a sound: a scene with none of these is silent. Otherwise, check the volume
with the **🔊** button, next to Loop.

<a id="clicks"></a>

### My clicks do nothing in one corner of the window

Another program is probably showing an invisible window there. NVIDIA's overlay sometimes does, at the top right of the
screen. Turn it off in the NVIDIA app, or move what you want to click.

<a id="not-saved"></a>

### I closed without saving

Look in `Documents\PlanetStudio`. PlanetStudio saves on its own every 2 minutes and on closing. A project that has no name
yet is called `sans_titre_1.psproj`, `sans_titre_2.psproj`…

## Photos and videos

<a id="where-are-my-videos"></a>

### Where are my photos and videos?

In `Documents\PlanetStudio\rendu`, unless you changed **Folder** in the Export window. After an export, **📂 Open folder**
takes you there.

<a id="slow-export"></a>

### The export takes a long time

By default, each image is rendered twice as large, in **Final render** quality. For a simple test, lower **Supersampling** or
uncheck **Final render**, under **Render quality**. You can go on working meanwhile (see
[Export window](guide.md#export-window)).

<a id="ffmpeg"></a>

### What is ffmpeg, and do I need it?

It is a free program that encodes videos. You do not need it for H.264, AV1, GIFs and images. You need it for HEVC, and it
can encode with the graphics card, which is faster. The Export window offers to download it (about 120 MB), never without your
consent.

## Updates and contact

<a id="updating"></a>

### How do I update it?

When a new version exists, a window tells you on startup: click **Update**. To check yourself, go to **Help > Check for
updates**. Your projects and settings are kept.

<a id="uninstalling"></a>

### How do I uninstall it?

Delete the folder where you unzipped it. To erase everything, also delete `%APPDATA%\PlanetStudio` (your settings) and
`%LOCALAPPDATA%\PlanetStudio` (ffmpeg and updates). Your projects and videos are in `Documents\PlanetStudio`: keep that folder
if you care about them. The game itself has not changed.

<a id="contact"></a>

### My question is not here, or I found a bug

Ask on [Discord](https://discord.gg/PmNbcgfnD), or open an
[issue on GitHub](https://github.com/WowiLoveSchwepps/PlanetStudio/issues). Say what you were doing, your version of
PlanetStudio (it is in the Help menu) and your graphics card, and attach a screenshot: the answer will come faster.
