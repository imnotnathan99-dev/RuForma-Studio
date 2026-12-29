"""Exercise surface placement math under CPython with analytic ray hits.
The app integration tests in src/py.rs cover the native bridge.
"""
import importlib.util
import math
from pathlib import Path
import sys
import types
import unittest

ROOT = Path(__file__).resolve().parents[1]
native = types.ModuleType("_real")
for name in ("sin", "cos", "sqrt", "acos", "atan2", "asin"):
    setattr(native, name, getattr(math, name))
sys.modules["_real"] = native
sys.modules["bpy"] = types.ModuleType("bpy")
bm_module = types.ModuleType("bmesh")
sys.modules["bmesh"] = bm_module

def load(name, file):
    spec = importlib.util.spec_from_file_location(name, ROOT / "src" / "py" / file)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module

utils = load("mathutils", "mathutils.py")
bvh = types.ModuleType("mathutils.bvhtree")
bvh.BVHTree = object
sys.modules[bvh.__name__] = bvh
real = load("real", "real.py")
V = utils.Vector

class Elements(list):
    def __init__(self, kind):
        super().__init__()
        self.kind = kind
    def new(self, value):
        item = types.SimpleNamespace(co=V(value)) if self.kind == "vert" else Face(value)
        self.append(item)
        return item

class Face:
    def __init__(self, vertices):
        self.vertices = list(vertices)
    @property
    def normal(self):
        a, b, c = [v.co for v in self.vertices[:3]]
        return (b - a).cross(c - a).normalized()

class Mesh:
    def __init__(self):
        self.verts, self.faces = Elements("vert"), Elements("face")
    def free(self):
        pass
    def normal_update(self):
        pass
    def to_mesh(self, target):
        target.geometry = self

bm_module.new = Mesh
real._new = lambda name, bm, *args: bm
bm_module.ops = types.SimpleNamespace(reverse_faces=lambda bm, faces: [f.vertices.reverse() for f in faces])

def sphere():
    s = real.Surface.__new__(real.Surface)
    s.lo, s.hi = V((-1, -1, -1)), V((1, 1, 1))
    s.batches = []
    def shoot(rays):
        s.batches.append(len(rays))
        result = []
        for origin, direction in rays:
            o, d = V(origin), V(direction).normalized()
            b = o.dot(d)
            discriminant = b * b - o.dot(o) + 1
            times = [t for t in (-b - math.sqrt(max(0, discriminant)), -b + math.sqrt(max(0, discriminant))) if t >= 0]
            if discriminant < 0 or not times:
                result.append(None)
            else:
                p = o + d * min(times)
                result.append((p, p.normalized()))
        return result
    s.shoot = shoot
    return s

class SurfaceTests(unittest.TestCase):
    def test_partial_miss_raises_instead_of_extrapolating(self):
        with self.assertRaisesRegex(ValueError, "missed point 1"):
            sphere().hits([(0, 0), (2, 0)], "+Z")

    def test_normal_is_unit_and_faces_projection_origin(self):
        s = sphere()
        shoot = s.shoot
        s.shoot = lambda rays: [None if hit is None else (hit[0], hit[1] * -7) for hit in shoot(rays)]
        p, n = s.hits([(.3, .2)], "+Z")[0]
        self.assertAlmostEqual(n.length, 1)
        self.assertGreater(n.z, 0)
        self.assertAlmostEqual(p.length, 1)

    def test_reprojection_rejects_opposite_side_and_missing_edges(self):
        s = sphere()
        with self.assertRaisesRegex(ValueError, "missed strip edge"):
            s.project([V((2, 0, 1))], [V((0, 0, 1))])
        with self.assertRaises(ValueError):
            s.project([V((0, 0, 0))], [V((0, 0, 1))], .05)

    def test_trim_reprojects_every_cross_section_in_one_batch(self):
        s = sphere()
        radius, lift, flat = .03, .005, .5
        mesh = s.trim([(-.4, 0), (.4, 0)], "+Z", radius=radius, lift=lift, flat=flat)
        self.assertEqual(len(s.batches), 2)
        self.assertEqual(s.batches[1], len(mesh.verts))
        for i, vert in enumerate(mesh.verts):
            offset = lift + radius * flat * math.sin(math.pi / 4 * (i % 8))
            self.assertAlmostEqual(vert.co.length, 1 + offset, places=6)

    def test_seam_edges_follow_curvature_and_face_outward(self):
        bpy = sys.modules["bpy"]
        bpy.data = types.SimpleNamespace(
            meshes=types.SimpleNamespace(new=lambda name: types.SimpleNamespace(materials=[])),
            objects=types.SimpleNamespace(new=lambda name, mesh: types.SimpleNamespace(data=mesh)))
        bpy.context = types.SimpleNamespace(collection=types.SimpleNamespace(objects=types.SimpleNamespace(link=lambda obj: None)))
        real.mat = lambda material: None
        s = sphere()
        seam = s.seam([(-.4, 0), (.4, 0)], "+Z", width=.03, lift=.001)
        for v in seam.data.geometry.verts:
            self.assertAlmostEqual(v.co.length, 1.001, places=6)
        self.assertGreater(seam.data.geometry.faces[0].normal.z, 0)
        self.assertEqual(len(s.batches), 2)

    def test_invalid_offsets_and_density_are_rejected(self):
        s = sphere()
        for kwargs in ({"lift": .1}, {"radius": 0}, {"flat": float("nan")}, {"step": 0}):
            with self.assertRaises(ValueError):
                s.trim([(0, 0), (.4, 0)], "+Z", **kwargs)
        with self.assertRaisesRegex(ValueError, "too dense"):
            real._fine([(0, 0), (100, 0)], .00001, False)
        with self.assertRaises(ValueError):
            real._fine([(0, 0), (0, 0)], .01, False)

    def test_snap_places_support_plane_on_host(self):
        sys.modules["bpy"].context = types.SimpleNamespace(view_layer=types.SimpleNamespace(update=lambda: None))
        bm = Mesh()
        for x in (-.5, .5):
            for y in (-.5, .5):
                for z in (-.5, .5):
                    bm.verts.new((x, y, z))
        part = types.SimpleNamespace(matrix_world=utils.Matrix.Translation((4, 5, 9)), _evaluated_bm=lambda: bm)
        real.snap_to_surface(part, sphere(), (0, 0), "+Z", align=False)
        world = [part.matrix_world @ v.co for v in bm.verts]
        self.assertAlmostEqual(min(v.z for v in world), 1)
        self.assertAlmostEqual(sum(v.x for v in world), 0)
        self.assertAlmostEqual(sum(v.y for v in world), 0)

if __name__ == "__main__":
    unittest.main()
