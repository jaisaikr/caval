# Log

Newest first. One entry per working session: what was done, what was learned, what
changed in the tracking files.

## 2026-11-27 (V9, V10: indoor colours)

**V10 fixed: reflections of the sky indoors.** With ray tracing off every reflection ray
misses and the denoiser (`sr_denoising`) carries the sky probe's light onto floors,
counters, tables and glass. Traced in capture-9 with `replay --pixel`. The stand-in for
the indirect light (`ambient.rs`) now also bounds reflected light by 1.5x the light
around (its gathered points), after the opaque and glass denoiser programs, which run
indirect (the hook was added to `execute_indirect`). Floors are right in game.

**V9 narrowed: textures, not the stand-in or the translation.** Still pink with
`VICTORY_AMBIENT=0`. The pink is in the translucent materials' gather
(`CS_FinalGather_1_1_1_0`); its translation was checked piece by piece with a new switch,
`VICTORY_CODE_PATCH=<offset>=<dword>,...` (diagnostics: overwrites code dwords, so a
replay with `--shaders` stores any register as the output; part of the shader cache key).
**Corrected the same day**: an earlier version of this entry said the textures picked
by index stop loading at ~180 MB. That was the menu's count. In the world the queue
uploads 14 GB and more and then churns at the card's line (18.9 of 23 GB; 8,000 to 12,000
slots waiting, 93 GB uploaded in 13 minutes); `VICTORY_TEXTURE_BUDGET_MB=1024` cut the
textures to 1.3 GB, which made that run dark. The first suspect is now L1, the view
heap's host share (views past slot 737,855 read null), then the churn (L6) and the
dropped draws. Details in [visual-bugs.md](visual-bugs.md).

**B2 step 4 parked**: the title creates no geometry-stage pipeline (see the handoff).

## 2026-11-27 (B2 step 3)

**B2 step 3: the geometry programs translate.** All 195 `GS_VoxelizeGeneric` Gs emit as
`gs_6_6` geometry shaders, validate and get a pipeline (behind a stub vertex shader);
the rest of the archive translates identically to a baseline built from `main` (195
refusals became 195 emits, nothing else moved). The rings are traced first
(`victory-shader/src/gs.rs`): ring reads must be a half of v0 or v1 times 4 bit for bit
(vertex 0, 1, 2), ring writes `factor * lane + base` with the stage data's factor;
anything else is refused with a reason. Reads become `loadInput` by vertex, row and
channel; writes go to an item of the invocation's own; each emit stores its vertex as the
outputs and `emitStream`s, the cut `cutStream`s. The driver dword at 0x44 (the old
refusal) is proven to feed only ring addresses and left out. Checked by hand in one
program's DXIL. The runtime does not build GS pipelines yet: step 4. Details in
[shaders.md](shaders.md), S2.

## 2026-11-27 (B2 step 2)

**CI fully green** with PR #10: the depth-bounds test now keeps the depth test on (always
passing), as WARP, CI's renderer, skips depth bounds with it off.

**B2 step 2: the export stages translate.** All 195 `VS_VoxelizeGeneric` Es programs emit as
host vertex shaders, validate and get a pipeline; nothing else in the archive changes. Ring
writes become outputs (through an array of the invocation's own), the merged-wave EXEC
prologue is patched out. Checked in the DXIL of one: the position through the matrix with
w 1 into dwords 0-3, the coordinate into 4-5, both stored as the container's outputs.
Details in [shaders.md](shaders.md), S2.

## 2026-11-26 (night, CI and B2 step 1)

**CI green (PR #8).** Clippy clean in both builds (the `check` job had ~40 errors over
four crates, not the 5 named, as it stopped at the first crate); diagnostics-only code
gated on the feature; the two `indirect.rs` tests written for `VICTORY_INDIRECT_REST=1`
made independent of it.

**B2 is a missing stage, not one refusal.** No geometry program translates. They are
legacy on-chip GS pipelines: an Es (in the `VS_` container) writing an LDS ring, the Gs
reading it and emitting three vertices to a second ring, and a copy shader exporting them.
Their stage data is now decoded (`StageIo::Es`, `StageIo::Gs`), with the ring layout
(row * 4 + channel dwords). Whole archive unchanged. Plan and layout in
[shaders.md](shaders.md), S2.

## 2026-11-26 (night, water)

**B1 water fixed, in game (trial 7).** Two translator bugs behind the water's black and dark
tiles with `VICTORY_WAVE_WIDE=1`, both found by reading buffers back from captures
(`victory replay --read`, new):

- `CS_TransmissionVolumetrics_GenerateTiles`' tile list was corrupt in its "without skips"
  form (49 tiles twice, 71 past its count). The exact allocation-idiom form is now tried
  first (`dd953a8`).
- At distance, `CS_TransmissionVolumetrics_Tiled` left 40 tiles unwritten: a skip left out
  held a loop counted from first-lane reads, which a host wave of no lane walked with
  undefined bounds into the loop limit. Such skips are kept now (`35790c6`); 17 programs
  change by default, 48 with the switch, none lost.

Trials 6 and 7: no device loss, only the two `vfx_triangleClip` programs refused. The user:
"the water looks perfect". The original code (`f4b48ad`) was run for comparison: it refuses
all four volumetrics programs on a 32-lane GPU, and its water has no light.

**Switch on by default.** PR #6 merged; `VICTORY_WAVE_WIDE` now defaults to on, with the
two light-atlas programs excepted in the translator (`DEFAULT_WIDE_EXCEPT`;
`VICTORY_WAVE_WIDE_EXCEPT=none` clears it, `VICTORY_WAVE_WIDE=0` turns the form off). The
default translates the same 25,683 programs as the trial settings, identically.

## 2026-11-26 (late night)

**B1, `VICTORY_WAVE_WIDE=1`.** Adds 22 compute programs and re-translates 35. Trial 1
lost the device (the two particle light-atlas programs, as upstream). Added
`VICTORY_WAVE_WIDE_EXCEPT` to keep chosen programs on their old forms. Excepting the light
atlas, scattering transmittance and water foam (water colour, underwater black) gives a stable run with colour, but black tiles on the water:
traced in a capture to `CS_TransmissionVolumetrics_Tiled`'s wave-wide form skipping tiles.
The switch stays off. FSR names one of the native-code methods
`DeserializeComputePipelineStateX`. The free-list finding closed A3's last question.

## 2026-11-26 (night)

**A1.** The 26 compute shaders refused on 32 lanes are five families (water volume light,
GPU particles, decal trails, hair shadows, clipped effects), all held at 64 lanes by
group-shared memory in diverging branches. 20 translate with `VICTORY_WAVE_WIDE=1`,
offline. **A3.** The host's share of the view heap ends at slot 737,855, and the title
fills ~94% of the 507,329 slots past it (~477,000) in free roam: views read as null by
shaders that pick them by index. Probably the largest correctness gap on NVIDIA.
**Runtime notes** in `docs/runtime-pipelines-and-lists.md`. **A3 census:** the whole
heap holds only 150,000-212,000 distinct real views (the title repeats them across
~674,000 slots); ~50,000 exist only past the host's share. A remapping would fit them.
466,000 slots hold bytes the runtime did not write: sampled, they are the free list of
the title's descriptor allocator (each holds "next free slot = this + 1"), not views.

## 2026-11-26 (evening)

**A2, metadata format.** Mapped the native-code pipelines' metadata
(`docs/native-pipelines.md`): compute register block and resource table (checked against
all 68 compute programs), graphics slots (pixel, vertex, mesh: checked), input layout,
and part of the register block. All 64 lanes wide. Resource ids are register numbers:
with all 105 root signatures the title creates, 145 of 264 pipelines have one that fits
every entry, but the one in the description's word 0 fits only 55. 119 miss a few low
registers that no root signature has.

**Power cut** after the third dump finished: dump, repository and analysis intact.

## 2026-11-26 (later)

**Repository.** Pushed to a private `github.com/jaisaikr/caval` (`origin`); the
original remote kept as `upstream`. Folder renamed to `caval`. Work branches:
`progress-tracking`, `a2-pipeline-dump`.

**Baseline tests.** All suites pass except two in `victory-gpu/src/indirect.rs`
(`host_list_budget_starts_empty_at_each_submission`,
`warp_batch_charges_every_execution`). They fail on `main` too, before any change here.

**A2, the two pipeline creation methods.** Added `VICTORY_PIPELINE_DUMP` (diagnostics)
and dumped 64 calls of each. Both take native GFX10 code plus a metadata format of
their own, not shader containers; none of the 568 programs is in the containers we can
read. Details in api-coverage.md, A1 and A2.

## 2026-11-26

**Setup.** Built release and diagnostics builds (Rust 1.98.1, MSVC 2022). The game runs
from the dump with `Play-VIctory.cmd pareto-residency` on an RTX 3090.

**Faces.** Characters were drawn without skin on driver 617.14. All character shaders
translate; 71 character mesh programs pass D3D12's 32 KiB output limit and are emitted
anyway. After the update to 621.40 faces are drawn. Tracked as S4.

**Shader census.** `translate --validate --pipelines` over all 26,177 programs: 231 not
emitted, 119 refused by the validator, every emitted one given a pipeline by the driver.

**Captures.** Three frames recorded: two of the boat mission, one of highway driving.
The recorder takes one capture per game start.

**Replay fixed for NVIDIA.** `victory replay` lost the device on its first copy: it kept
the heaps' "not resident" flag (`0x800`) and never made them resident. The flag is now
dropped (`replay/play.rs`, `DROP`). Local change, not committed.

**Measurements.** GPU work alone is 46-47 ms in both the boat and highway frames; the
highway frame takes 131 ms in the game. See performance.md.

**Machine.** Pagefile raised to 32-64 GB (commit limit 94.9 GB). Windows Graphics Tools
installed (D3D12 debug layer).

**Saves.** The title saves at checkpoints and between missions only. Slots:
`SARC0015` automatic, `SARC0000` manual. Backups in `%LOCALAPPDATA%\VIctory\save-backups`.

**Tracking.** This directory created, with the whole map in north-star.md (14 workstreams,
5 milestones, 6 inventories still to make); priority order set: shaders, API, visual bugs,
then performance.
