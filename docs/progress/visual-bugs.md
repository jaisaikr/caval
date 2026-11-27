# Visual bugs

What looks wrong in the running game. One row per thing seen; the cause column is a
guess until an item in [shaders.md](shaders.md) or [api-coverage.md](api-coverage.md)
is shown to be it.

Captures are in `%LOCALAPPDATA%\VIctory\captures` (outside the repository, about 18 GB
each). A capture can be run again with `victory replay` to check a fix on the same frame.

| Id | Seen | Where | Capture | Suspected cause | State |
|---|---|---|---|---|---|
| V1 | Two sharp blue rectangles in the clouds | Boat mission, overcast sky | capture-1 | unknown; not in capture-2 (sunny) | open |
| V2 | Interiors far too dark, red-lit | First cutscene (first run) | none | Lighting passes skipped on a cold cache; ray-traced light off (P2). Not S2: the title never creates the voxelization pipelines. Much of the "wrong colour" indoors was V10 (sky reflections) and V9 (textures) | partly gone with warm caches; see V9, V10 |
| V3 | Textures blurry or late | Free roam, driving | capture-3 | L6 (video memory full); prefetch held back under memory pressure (pagefile since raised) | recheck after pagefile change |
| V4 | Objects missing for a frame | Free roam | none | L2 (descriptor slots run out) | open |
| V5 | Water and underwater light | Boat mission | capture-1, capture-2 | S1 (three water transmission programs dropped) | open; needs a look at what is missing |
| V7 | Water with black patches in screen tiles | Free roam, `VICTORY_WAVE_WIDE=1` (B1 trials 2 and 4) only | capture-4 | **Two translator bugs, both fixed (offline, capture replays).** (1) The tile list of `CS_TransmissionVolumetrics_GenerateTiles` was corrupt in its "without skips" form (49 tiles twice, 71 past the count): the allocation idiom is now translated first (`dd953a8`). (2) At distance (trial 6, capture-7: dark blocks at the far waterline and near the character), `CS_TransmissionVolumetrics_Tiled` left 40 listed tiles unwritten: a skip left out by `ir::without_skips` held a loop over depth slices counted from `v_readfirstlane_b32` bounds; a host wave of no lane walked it with undefined bounds into the loop limit. Such skips are now kept (a program that then translates no way falls back, `VICTORY_SKIPS_LOOSE`) | **fixed**: right in game, trial 7 (2026-11-26) |
| V8 | Water without colour, underwater pitch black | `VICTORY_WAVE_WIDE=1` with the water transmission programs dropped (B1 trials 3 and 5) | capture-4, replayed | **`water_shading:CS_Transmission` builds the water colour from the volumetrics pass's output**: replaying capture-4 with `CS_TransmissionVolumetrics_Tiled` and `_Tiled_LocalLights` left out, it writes 0 and the water pixel goes from 0.48 0.52 0.43 to 0.31 0.24 0.17. Not the scattering and foam programs, as first thought: trial 4 changed two things at once, trial 5 has them on their old forms and still lost the colour | with the switch: fixed with V7 (trial 6 had colour). Without it the four volumetrics programs are refused on 32-lane GPUs and the water has no light: the original code (`f4b48ad`, run 2026-11-26) shows underwater black too |
| V9 | Pink tint: lamp-lit rooms (bedroom, bathroom), lamp shades, blinds; foliage magenta at sunset; colours washed out | Indoors and the islands at sunset | capture-9 | **Suspects, none proven.** (1) **L1** ([api-coverage.md](api-coverage.md)): shaders that pick a view by an index past the host's share of the heap (737,855 of 1,245,184 title slots) read the null slot; ~47,000 distinct real views exist only there (census, run of 2026-11-27: 59,820 distinct past the share, 12,344 of them also within). (2) **L6**: the card is at its line all run (18.9 of 23 GB), so the texture queue churns: 8,000 to 12,000 slots always waiting, 4,700 uploaded in part, 93 GB uploaded in 13 minutes. (3) ~300 draws and ~900 indirect draws a frame dropped without a host pipeline. Seen: a plant in capture-9 has a near-white albedo (0.84 0.83 0.82). Ruled out: the stand-in light (still pink with `VICTORY_AMBIENT=0`); the translation of `CS_FinalGather_1_1_1_0` (unaligned constant loads, `v_mul_legacy`, `v_med3`, `v_fma_mix`, the R9G9B9E5 pack checked by patching the code in replays: `VICTORY_CODE_PATCH`). **Corrected**: an earlier note here said the queue stops at ~180 MB; that was the menu's count. In the world 14 GB and more are uploaded, and `VICTORY_TEXTURE_BUDGET_MB=1024` cut that to 1.3 GB, which is why that run was dark | open: prove or rule out L1 first |
| V10 | Bluish-white frost on wooden floors, counters, tables; glass glowing | Indoors, ray tracing off | capture-9 | Every reflection ray misses and takes the sky probe: a floor pixel reflects (1.9 5.2 13.2) under a diffuse light of (0.12 0.16 0.25); glass (1.4 3.3 6.7) over its own 0.008 | **fixed** with a stand-in: reflected light bounded by 1.5x the light around (`ambient::Role::Reflection`, `VICTORY_AMBIENT_GLINT`); floors right in game (2026-11-27) |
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

**Offline loop** (2026-11-26): emit the program with `translate` (`VICTORY_EMIT_DUMP`,
`VICTORY_TRANSLATE_ONLY=5dc3b25986622949`), name it `5dc3b25986622949.dxil`, replay
capture-4 with `--shaders <folder> --pixel 1200,440 --pixel 300,700`. The emitted base form
reproduces the black tile exactly.

**Ruled out by it:** seven translations of the program, all swapped in and accepted, all
leave the black pixel's tile unwritten: the base form; `VICTORY_WAVE_DEEP_SKIPS=0`;
`VICTORY_FIRSTLANE_OWN=1`; and the wave-wide form started from each simplification of the
program (`VICTORY_WAVE_WIDE_BASE=deep|skips|early|plain`, a diagnostics switch added for
this), up to `plain`, where all ten per-lane branches, the early exits among them, are taken
wave-wide. (`VICTORY_WAVE_OWN_BITS=0` and `VICTORY_STRICT_JOINS=1` give the base form's
bytes.)

**Reading now:** the group for that tile does not run at all, or reads another tile: the
tile list it indexes by group (a buffer at table offset 0x40) or the dispatch's group
count (clamped from the title's arguments into buffer 51126) leaves it out. That would also
be why `CS_Transmission`, unchanged by the switch, skips it. Next: read back, in the
replay, the arguments and the tile list `218:44` uses (needs a replay option to read a
buffer back), and find what writes them.

## Closed

| Seen | Fixed by |
|---|---|
| Faces without skin: eyes and teeth in the air | NVIDIA driver 621.40 (see S4) |
| Black screen at start | First run: shaders being translated. Not a defect |

## Reporting a new one

Note the scene, what is wrong, and say "now" for a capture while it is on screen.
A capture needs the diagnostics build and one game start per capture.
