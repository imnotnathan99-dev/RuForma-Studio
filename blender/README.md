# Blender mesh and animation bridge

Turn a self-contained GLB into an editable Blender scene or a GLB with motion sampled at a fixed frame rate. This independent script runs inside [Blender](https://www.blender.org/download/) using bpy and BMesh. [Official Blender source mirror](https://github.com/blender/blender).

## Quick start

1. Export your model as GLB, including the rig and any motion. On a phone, transfer that file to your computer.
2. Download [blender_bridge.py](blender_bridge.py) and put it beside the GLB. Open a terminal in that folder. Use Blender 4.3.2 or a compatible newer build with glTF support. Replace `blender` with its full executable path if needed.
3. Pick **one** command. The destination must be a new file.

**Keep editable actions and packed images**

```sh
blender -b --factory-startup --disable-autoexec --python-exit-code 1 -P blender_bridge.py -- model.glb shot.blend 30
```

Open the result in Blender. Choose the armature and inspect the Action Editor or NLA tracks. Scrub the timeline and check the first, middle and last poses.

**Sample animation for playback**

```sh
blender -b --factory-startup --disable-autoexec --python-exit-code 1 -P blender_bridge.py -- model.glb playback.glb 60
```

Use 24, 30 (default), or 60 fps. Sampling can increase file size. It cannot reconstruct motion missing from the input. Check short actions, clip names, interpolation and custom materials before replacing any production asset.

## Mesh handling

The script removes zero-area faces while keeping vertices separate. Meshes with custom normals or shape keys bypass cleanup. Mesh, skin and animation counts are checked on GLB output. These checks cannot guarantee lossless conversion. Keep the original. Use only trusted, uncompressed GLB files with embedded resources.

Tested with Blender 4.3.2 on a skinned one-second rotation. The 30 fps GLB contained 31 samples including both endpoints.

## Build portable models and motion

This folder includes the official Blender 4.3.2 mesh and animation utilities. The generator runs in Blender, builds four original shapes using bevel and subdivision modifiers, checks edge connectivity with mesh_utils, then uses anim_utils.bake_action to sample four original motions. It writes plain data for editors that cannot run Blender. No network connection or cloud processing is needed.

Use a checkout of this folder with its upstream directory intact. Run from this directory with a fresh output filename.

```sh
blender -b --factory-startup --disable-autoexec --python-exit-code 1 -P generate.py -- assets.json
```

* **meshes** contains visor, pauldron, horn and crystal. Each entry has Z-up vertices and zero-based polygon indices in faces.
* **clips** contains hover, leap, recoil and pulse. Each key holds time in seconds, move, turn in degrees, scale and linear interpolation. The sampling interval is 1/30 second.

The generator targets Blender 4.3.x and was tested on 4.3.2. Later versions have different action APIs. For desktop integration set RUFORMA_BLENDER to the executable and RUFORMA_BLENDER_BRIDGE to the absolute path to your trusted copy of blender_bridge.py. The converter and generator run separately.

## Source and licenses

Unmodified Blender Authors files from the [official v4.3.2 mirror](https://github.com/blender/blender/tree/v4.3.2/scripts/modules/bpy_extras) are provided under [GPL-2.0-or-later](upstream/COPYING).

* [mesh_utils.py](upstream/mesh_utils.py) — [original](https://github.com/blender/blender/blob/v4.3.2/scripts/modules/bpy_extras/mesh_utils.py)
* [anim_utils.py](upstream/anim_utils.py) — [original](https://github.com/blender/blender/blob/v4.3.2/scripts/modules/bpy_extras/anim_utils.py)

The generator and bridge scripts are [GPL-3.0-or-later](LICENSE). This is an independent project. Install Blender separately.
