---
name: vehicle-realism
description: Build RuForma vehicles with curved panels, flush details, usable interiors and riggable parts.
---

# Vehicle realism

Read get_scene, how_to(vehicle), and proportions. Inspect pinned references. Work in meters with Z up and the nose toward -Y.

1. Establish blueprint dimensions, wheelbase, track, tire diameter, overhangs and cabin position. Place wheels and compare blueprint views before detailing.
2. Make a continuous curved body using real.body or loft. Cut wheel arches with steering and suspension clearance. Inspect boolean results before adding trim.
3. Save s = real.on(body) before splitting doors, hood and tailgate. Split from that surface with real gaps; set hinge joints explicitly. Create a fresh surface after later geometry edits.
4. Recess glazing and seat seals against the host. Helpers reject missed rays: move the outline inward or reduce strip width instead of bridging across the miss. Trim lift must remain within its flattened radius. Keep panel back layers inside the host. Use real.snap_to_surface(part, host, [u,v], side) for badges, mirror bases and plates: the local -Z support plane contacts the host tangent plane. Inspect wide rigid parts on curved hosts.
5. Build lamps as separate pockets, reflectors, lenses and covers with visible depth. Attach housings to real supports.
6. Seat mirror bases on doors and support shells with stalks. Attach mirrors, lamps and seals to their moving parent.
7. Inspect the interior from driver eye height. Model floor, seats, dashboard curvature, instrument binnacle, vents, console, pedals and steering wheel with usable clearance.
8. Add a plate sized for the bumper recess. For Egyptian or custom plates use supplied text and layout, seat the backing against its host and check legibility.
9. Run check_model, blueprint and look_around after major stages. Review budgets, winding, non-manifold reports and surface warnings. Protrusion checks need an attached host and are sampled. Correct visible defects before driving and export.
