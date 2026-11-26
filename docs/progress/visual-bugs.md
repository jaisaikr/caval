# Visual bugs

What looks wrong in the running game. One row per thing seen; the cause column is a
guess until an item in [shaders.md](shaders.md) or [api-coverage.md](api-coverage.md)
is shown to be it.

Captures are in `%LOCALAPPDATA%\VIctory\captures` (outside the repository, about 18 GB
each). A capture can be run again with `victory replay` to check a fix on the same frame.

| Id | Seen | Where | Capture | Suspected cause | State |
|---|---|---|---|---|---|
| V1 | Two sharp blue rectangles in the clouds | Boat mission, overcast sky | capture-1 | unknown; not in capture-2 (sunny) | open |
| V2 | Interiors far too dark, red-lit | First cutscene (first run) | none | Lighting passes skipped on a cold cache; S2 (voxelization); ray-traced light off (P2) | partly gone with warm caches; recheck |
| V3 | Textures blurry or late | Free roam, driving | capture-3 | L6 (video memory full); prefetch held back under memory pressure (pagefile since raised) | recheck after pagefile change |
| V4 | Objects missing for a frame | Free roam | none | L2 (descriptor slots run out) | open |
| V5 | Water and underwater light | Boat mission | capture-1, capture-2 | S1 (three water transmission programs dropped) | open; needs a look at what is missing |
| V7 | Water with black patches, not smooth, rough edges | Free roam, `VICTORY_WAVE_WIDE=1` (B1 trial 2) only | none | patches: the water transmission programs' wave-wide forms (trial 3: gone without them); edges: the temporal resolve programs (guess) | open; the switch stays off |
| V8 | Water without colour, underwater fully black (without the switch underwater has colour and visibility) | `VICTORY_WAVE_WIDE=1` with exceptions (B1 trial 3) | none | **the four `scattering_transmittance_system` programs and `water_interaction_foam:CS_DisturbersContribution` in their wave-wide forms**: with them on their old forms (B1 trial 4) the colour and underwater visibility came back | cause found; they stay on their old forms |
| V6 | Trees, plants and far buildings flicker | Outdoors (README, upstream machine) | none | unknown | not yet seen here; watch for it |

## Closed

| Seen | Fixed by |
|---|---|
| Faces without skin: eyes and teeth in the air | NVIDIA driver 621.40 (see S4) |
| Black screen at start | First run: shaders being translated. Not a defect |

## Reporting a new one

Note the scene, what is wrong, and say "now" for a capture while it is on screen.
A capture needs the diagnostics build and one game start per capture.
