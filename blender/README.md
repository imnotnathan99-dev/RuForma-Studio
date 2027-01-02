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

## License

The bridge script is licensed under [GPL-3.0-or-later](LICENSE). Blender is installed separately. This folder contains no Blender distribution or editor source.
