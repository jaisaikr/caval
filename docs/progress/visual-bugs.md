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
| V7 | Water with black patches in screen tiles | Free roam, `VICTORY_WAVE_WIDE=1` (B1 trials 2 and 4) only | capture-4 | tiles `water_shading:CS_TransmissionVolumetrics_Tiled`'s wave-wide form does not write (traced, below) | open; the switch stays off for it |
| V8 | Water without colour, underwater pitch black | `VICTORY_WAVE_WIDE=1` with the water transmission programs dropped (B1 trials 3 and 5) | capture-4, replayed | **`water_shading:CS_Transmission` builds the water colour from the volumetrics pass's output**: replaying capture-4 with `CS_TransmissionVolumetrics_Tiled` and `_Tiled_LocalLights` left out, it writes 0 and the water pixel goes from 0.48 0.52 0.43 to 0.31 0.24 0.17. Not the scattering and foam programs, as first thought: trial 4 changed two things at once, trial 5 has them on their old forms and still lost the colour | open: needs the volumetrics pass to run right (V7). Why the water has colour without the switch, where that pass is dropped too, is not known |
| V6 | Trees, plants and far buildings flicker | Outdoors (README, upstream machine) | none | unknown | not yet seen here; watch for it |

### V7, traced (capture-4, `victory replay --pixel`)

Black pixel (1200, 440) against water pixel (300, 700) in the same frame:

- Before list 218 the two have like surfaces and light.
- `218:44` `water_shading:CS_TransmissionVolumetrics_Tiled` (`5dc3b25986622949`, indirect,
  translated only with the switch) writes the water pixel's tile (0.20 0.54 0.52) and
  **not the black one's**; `218:98` `water_shading:CS_Transmission` (indirect, translated
  the same with and without the switch) skips the same tile. The resolve then gives
  0.05 0.14 0.37 against 1.34 4.96 5.62, and the picture black.
- Ruled out: the binning offsets program (`shader_binning_utils:CS_GenerateShaderBinOffsets`,
  re-translated by the switch): replayed with its old form (`--shaders`), no change.
  The argument clamp: the list's budget is 2^27 threads, far above these dispatches; the
  two failing `indirect.rs` tests are stale (they expect `VICTORY_INDIRECT_REST=1`, off by
  default since the bug journal's 21:30 entry).
- Reading: the wave-wide form of `CS_TransmissionVolumetrics_Tiled` leaves out some of
  the tiles it is given, and the later water passes, whose tile lists it appears to
  build, inherit the gaps (**guess** for the second part: from the argument buffers in
  the listing). There is no other form of this program to compare with: it does not
  translate without the switch.

## Closed

| Seen | Fixed by |
|---|---|
| Faces without skin: eyes and teeth in the air | NVIDIA driver 621.40 (see S4) |
| Black screen at start | First run: shaders being translated. Not a defect |

## Reporting a new one

Note the scene, what is wrong, and say "now" for a capture while it is on screen.
A capture needs the diagnostics build and one game start per capture.
