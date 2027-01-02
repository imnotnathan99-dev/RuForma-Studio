# SPDX-License-Identifier: GPL-3.0-or-later
"""Build portable geometry and editable object motions using Blender 4.3.2."""
import json
import math
import sys
from pathlib import Path
import bpy

root = Path(__file__).resolve().parent
sys.path.insert(0, str(root))
from upstream import anim_utils, mesh_utils


def shape(name, sides, rings, bevel, subdivision):
    points, faces = [], []
    for row, (z, x, y, offset) in enumerate(rings):
        for i in range(sides):
            t = math.tau * (i + .5) / sides
            points.append((x * math.cos(t), offset + y * math.sin(t), z))
            if row:
                a = (row - 1) * sides + i
                b = (row - 1) * sides + (i + 1) % sides
                faces.append((a, b, b + sides, a + sides))
    faces.extend([tuple(reversed(range(sides))), tuple(range(len(points)-sides, len(points)))])
    m = bpy.data.meshes.new(name)
    m.from_pydata(points, [], faces)
    obj = bpy.data.objects.new(name, m)
    bpy.context.scene.collection.objects.link(obj)
    if bevel:
        mod = obj.modifiers.new('Edge highlights', 'BEVEL')
        mod.width, mod.segments = bevel, 2
    if subdivision:
        mod = obj.modifiers.new('Surface', 'SUBSURF')
        mod.levels = subdivision
    evaluated = obj.evaluated_get(bpy.context.evaluated_depsgraph_get())
    mesh = evaluated.to_mesh()
    try:
        counts = mesh_utils.edge_face_count(mesh)
        if not counts or set(counts) != {2} or any(p.area <= 0 for p in mesh.polygons):
            raise ValueError(name + ' failed topology checks')
        return dict(vertices=[[round(v, 6) for v in vertex.co] for vertex in mesh.vertices],
                    faces=[list(p.vertices) for p in mesh.polygons])
    finally:
        evaluated.to_mesh_clear()


def motion(name, poses):
    obj = bpy.data.objects.new(name, None)
    scene = bpy.context.scene
    scene.collection.objects.link(obj)
    for frame, z, tilt, size in poses:
        obj.location.z = z
        obj.rotation_euler.y = math.radians(tilt)
        obj.scale = (1 / math.sqrt(size), 1 / math.sqrt(size), size)
        for channel in ('location', 'rotation_euler', 'scale'):
            obj.keyframe_insert(channel, frame=frame)
    options = anim_utils.BakeOptions(only_selected=False, do_pose=False, do_object=True,
        do_visual_keying=True, do_constraint_clear=False, do_parents_clear=False,
        do_clean=False, do_location=True, do_rotation=True, do_scale=True,
        do_bbone=False, do_custom_props=False)
    frames = range(0, poses[-1][0]+1, 2)
    baked = anim_utils.bake_action(obj, action=None, frames=frames, bake_options=options)
    if not baked or len(baked.fcurves) != 9:
        raise ValueError(name + ' failed animation bake')
    obj.animation_data.action = baked
    keys = []
    for f in frames:
        scene.frame_set(f)
        keys.append({'time': round(f/60, 6), 'move': [0, 0, round(obj.location.z, 6)],
                     'turn': [0, round(math.degrees(obj.rotation_euler.y), 5), 0],
                     'scale': [round(x, 6) for x in obj.scale], 'ease': 'Linear'})
    return keys


def main():
    if not bpy.app.background or bpy.app.version[:2] != (4, 3):
        raise RuntimeError('Run in background with Blender 4.3.x')
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.render.fps = 60
    meshes = {
        'visor': shape('Visor', 8, [(-.25,.8,.25,0),(-.17,1,.4,0),(.18,1,.4,0),(.26,.8,.25,0)], .035, 1),
        'pauldron': shape('Pauldron', 8, [(-.35,.8,.56,0),(-.25,.85,.6,0),(.12,.68,.56,0),(.37,.35,.32,0)], .04, 1),
        'horn': shape('Horn', 10, [(0,.3,.3,0),(.2,.28,.28,0),(.6,.21,.21,.1),(1,.1,.1,.3),(1.35,.012,.012,.65)], 0, 2),
        'crystal': shape('Crystal', 6, [(-1,.035,.035,0),(-.44,.45,.45,0),(.52,.45,.45,0),(1,.025,.025,0)], .012, 0),
    }
    rest = (0,0,0,1)
    clips = {
        'hover': motion('Hover', [rest,(30,.16,4,1),(60,.32,0,1),(90,.16,-4,1),(120,0,0,1)]),
        'leap': motion('Leap', [rest,(8,-.1,-6,.8),(14,.26,4,1.12),(28,1.5,10,1),(42,.25,0,1.08),(46,-.1,-4,.82),(56,0,0,1)]),
        'recoil': motion('Recoil', [rest,(4,.08,-18,.95),(12,0,5,1.04),(20,0,-2,1),(30,0,0,1)]),
        'pulse': motion('Pulse', [rest,(10,.12,0,1.22),(20,0,0,.92),(32,0,0,1)]),
    }
    output = Path(sys.argv[sys.argv.index('--')+1])
    with output.open('x') as f:
        json.dump(dict(meshes=meshes, clips=clips), f, separators=(',', ':'), allow_nan=False)


if __name__ == '__main__':
    main()
