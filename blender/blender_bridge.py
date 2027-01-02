# SPDX-License-Identifier: GPL-3.0-or-later
"""Independent Blender mesh and animation tool. Tested with Blender 4.3.2.

Run from a terminal with a trusted, self-contained GLB exported from your editor:
blender -b --factory-startup --disable-autoexec --python-exit-code 1 -P blender_bridge.py -- model.glb shot.blend 30

Choose a new .blend for editable actions or .glb for sampled motion.
FPS is optional (24, 30 or 60). Never run in an open project. Background only.
No Blender binaries or upstream sources included. https://github.com/blender/blender
"""
import json
import struct
import sys
from pathlib import Path

import bmesh
import bpy


def manifest(path):
    with path.open('rb') as f:
        magic, version, size, length, kind = struct.unpack('<4sIII4s', f.read(20))
        if (magic, version, kind) != (b'glTF', 2, b'JSON') or size != path.stat().st_size or length > size - 20:
            raise ValueError('Invalid GLB 2.0 header')
        data = json.loads(f.read(length))
    for asset in data.get('buffers', []) + data.get('images', []):
        if 'uri' in asset:
            raise ValueError('Use a GLB with embedded buffers and images')
    return data


def check(result):
    if 'FINISHED' not in result:
        raise RuntimeError('Blender cancelled the operation')


def clean(mesh):
    # Keep vertex order, UV seams, split normals, weights and morph keys.
    if mesh.shape_keys or mesh.has_custom_normals:
        return 0
    bm = bmesh.new()
    try:
        bm.from_mesh(mesh)
        bad = [face for face in bm.faces if face.calc_area() == 0]
        if bad:
            if len(bad) == len(bm.faces):
                raise ValueError('All faces are degenerate in ' + mesh.name)
            bmesh.ops.delete(bm, geom=bad, context='FACES_ONLY')
            bm.to_mesh(mesh)
            mesh.update()
        return len(bad)
    finally:
        bm.free()


def run(src, dst, rate='30'):
    src, dst, fps = Path(src).resolve(), Path(dst).absolute(), int(rate)
    if not bpy.app.background or bpy.app.version < (4, 3, 0):
        raise RuntimeError('Use Blender 4.3 or newer in background mode')
    if fps not in (24, 30, 60) or dst.suffix not in ('.blend', '.glb') or dst.exists() or dst.is_symlink():
        raise ValueError('Choose a new .blend or .glb and 24, 30 or 60 fps')
    before = manifest(src)
    check(bpy.ops.wm.read_factory_settings(use_empty=True))
    scene = bpy.context.scene
    scene.render.fps, scene.render.fps_base = fps, 1.0
    check(bpy.ops.import_scene.gltf(filepath=str(src), merge_vertices=False,
                                   import_pack_images=True, disable_bone_shape=True))
    removed = sum(clean(m) for m in bpy.data.meshes)
    actions = list(bpy.data.actions)
    if before.get('animations') and not actions:
        raise ValueError('No actions imported')
    if before.get('skins') and not bpy.data.armatures:
        raise ValueError('No armature imported')
    import math
    scene.frame_start = 0
    scene.frame_end = max([1] + [math.ceil(a.frame_range[1]) for a in actions])
    for a in actions:
        a.use_fake_user = True
    scene.frame_set(0)
    if dst.suffix == '.blend':
        check(bpy.ops.wm.save_as_mainfile(filepath=str(dst), compress=True))
    else:
        check(bpy.ops.export_scene.gltf(filepath=str(dst), export_format='GLB',
              export_animations=True, export_animation_mode='ACTIONS',
              export_frame_range=False, export_force_sampling=True, export_frame_step=1,
              export_optimize_animation_size=False, export_skins=True,
              export_all_influences=True, export_morph=True, export_extras=True))
        after = manifest(dst)
        for key in ('animations', 'skins', 'meshes'):
            if len(after.get(key, [])) < len(before.get(key, [])):
                dst.unlink()
                raise ValueError('Fewer ' + key + ' after conversion. Use .blend instead.')
    print('Blender finished:', len(actions), 'actions,', removed, 'zero-area faces removed')


if __name__ == '__main__':
    run(*sys.argv[sys.argv.index('--') + 1:])
