---
name: roblox-export-standards
description: Prepare RuForma meshes for Roblox with topology checks, budgets, stable pivots and separately named moving parts.
---

# Roblox export standards

Use check_model and inspect front, side, underside and interior views before export.

- Close unintended boundaries. Intentional cloth or leaves may remain open; give panels real thickness when their backs are visible. Repair edges shared by more than two faces and inconsistent winding. Normal recalculation does not repair arbitrary non-manifold topology.
- Review object_reports triangle totals. Use 10,000 triangles per object as a conservative project target and 990 as an optional voxel target, not universal importer limits. Split by real part or simplify without losing silhouette.
- Eliminate detached details and inspect attached trim for excessive offsets. Gap results state whether computation was estimated; sampled surface checks do not certify every vertex. Keep intentional flying objects and articulated gaps when required.
- Name wheels, doors, hood, glass and chassis by role and side. Attach details to the carrying part. Set hinge joints and wheel origins before export.
- GLB export bakes rest scale into vertices, recalculates winding and preserves world placement. Moving/car parts preserve joint pivots; static props use a bottom-center pivot. Animation is sampled; attachment IDs are extras rather than a Roblox rig.
- Import GLB through Roblox Studio Import 3D. Inspect dimensions, normals, material slots, pivots and moving parts before adding constraints. Test suspension and steering clearance. For a configured car obtain roblox_car and follow its integration instructions.
- Keep editable sources. Repeat QA after topology edits. Report remaining warnings and whether actual Roblox import was tested.
