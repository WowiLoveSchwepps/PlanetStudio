# Your first scene

*[Version française](first-scene.fr.md)* · [Detailed guide](guide.md)

A soldier crosses the Indar desert while the camera circles around. It is short, and you see the whole
path: a place, a character, a move, a camera, a video.

Before you begin, start PlanetStudio and show it the game's folder (see
[Game files](../README.md#game-files)).

## 1. Pick a place

1. Open the **Scenery** menu, then **🗺 Choose a map and a place…**
2. Choose the **Indar** map and click the spot you want. Bases are marked in orange.
3. Click **Load scenery**. The smaller the radius, the faster it loads.

To move around the view, hold the right mouse button and fly with `W`, `A`, `S` and `D`.

![Picking a place on Indar](img/en/map.webp)

## 2. Create a soldier

1. On the left, under **Create a soldier**, choose the faction, class and face, then click
   **➕ Create soldier**.
2. Right-click the soldier, then **🔫 Weapon or tool…**, and pick a rifle: it goes into their hands.

![The list of armors for a TR soldier](img/en/create-soldier.webp)

## 3. Make them walk

1. On frame 0 of the timeline, hold the left mouse button on their body and drag them to their starting
   point.
2. Go to frame 120, 4 seconds later.
3. Drag them about 8 meters away. The label at the end of the path shows the distance, time and speed.
4. Press `Space`: they walk to the end, feet on the ground. Farther away, they would start running.

![The path of a walking soldier](img/en/walk.webp)

## 4. Film them

1. Go back to frame 0, select the soldier, then click **🎞 Preset camera** at the top of the view.
2. Choose **Orbit 360°** and a duration of 4 seconds. Leave **Follow the character if it moves** checked.
3. The preview shows the shot live. Click **OK** to keep it, then press `Space` to watch it again.

The `C` key switches between the camera that films and the work camera.

![The Preset camera window](img/en/preset-camera.webp)

## 5. Choose the hour

In the **Scenery** menu, drag **Map sky**: around 20:00, the sun sets on Indar. The shadows, the clouds and
the color of the light follow.

![A sunset on Indar and the Scenery menu](img/en/sky.webp)

## 6. Export the video

1. Click **🎬 Export** at the top of the view.
2. Choose the folder and the file name. The rest is already right for a 1080p MP4 video.
3. Click **▶ Export**. You can keep working in the meantime.

`Ctrl+S` saves your project, so you can come back to the scene later.

![The Export window](img/en/export.webp)

## What next

- [Make your soldier shoot](guide.md#shots), or [throw a grenade](guide.md#grenades).
- [Pose them by hand](guide.md#posing), joint by joint.
- [Make a whole troupe dance](guide.md#group-dances).
- [Give the image a style](guide.md#post-processing): colors, grain, background blur.
