# Log

Newest first. One entry per working session: what was done, what was learned, what
changed in the tracking files.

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
