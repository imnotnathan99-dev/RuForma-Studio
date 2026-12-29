---
name: roblox-vfx
description: Design RuForma effects and Roblox VFX with readable timing, color roles, depth and mobile particle budgets.
---

# Roblox VFX

Write a motion brief identifying focal point, travel direction, silhouette and release. Read get_scene and inspect references before editing.

- Block charge, anticipation, strike, impact and recovery in seconds. At 60 fps a one-to-three-frame flash lasts about 0.017 to 0.05 seconds. Offset secondary layers behind the main action.
- Start from an effect preset and edit named layers: bright small core, saturated body, fast stretched sparks and dimmer slow smoke. Give each a distinct job and fade opacity to zero at birth and death.
- Reserve the lightest value for impact/core. Use a restrained secondary hue and dark cooling smoke; verify silhouette against bright and dark backgrounds.
- Put the source at the emitter/contact point. Effects point up; rotate toward travel. Inspect gameplay camera height, side views and several times for clipping, depth and occlusion.
- Preserve gaps around the focal point and avoid transparent sheets filling the screen. On mobile reduce counts, lifetimes, transparent coverage and simultaneous lights before sacrificing timing. Measure on the target device.
- In Roblox separate configuration from the controller. Use ParticleEmitter bursts for impacts, Beam/Trail for travel and brief PointLight pulses. Clean up after lifetimes and make repeated triggers independent.
- Use find_sounds before layering recordings; sync plays to impacts. Record a preview and review timing and cooling tails. Report device tests and performance uncertainty.
