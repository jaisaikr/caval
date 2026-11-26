# North star

Everything that has to work for this project to succeed, in one place. The other files
in this directory track the current milestone; this one is the whole map. Come back to
it when choosing what to do next or when a new problem needs a home.

## What we are building

The title's executable is built for the Xbox Series consoles: x86-64 code, like a PC,
but written against the console's system libraries, its Direct3D 12 variant (D3D12.X),
its unified memory and its AMD GPU. We do not emulate a CPU. The code runs natively in
our process, and a compatibility layer written in Rust answers everything it asks of the
console with what a Windows PC has: Windows itself, Direct3D 12, and here an NVIDIA
RTX 3090.

**Success:** the game looks as its makers intended, at the highest fidelity it offers,
from the first screen to the last mission, and holds a stable 30 fps.

**Order:** correct first, fast later ([README.md](README.md)). Workstreams 1 to 12 are
about correctness; 13 is performance and waits.

## How to read the states

| State | Means |
|---|---|
| done | Works in the game on this machine, or upstream reports it working and nothing here contradicts it |
| partial | Works for what the game has reached so far; known gaps listed |
| open | Known not to work |
| unknown | Not checked on this machine yet |

States are as of 2026-11-26. "Reached so far" is the first missions and the start of
free roam.

---

## 1. Running the executable

The title's code must load, find every function it imports, and run on our threads.

| Task | State |
|---|---|
| Read and map the executable and the DLLs shipped beside it; apply relocations and static TLS | done |
| Resolve every import: 587 in the executable, of which 94 are ours, 421 go to Windows, 72 to the title's own DLLs, 0 missing (`victory census`) | done |
| Imports resolved late by name (`LoadLibrary`, `GetProcAddress`, `QueryApiImpl`) | partial: only as far as the game was played |
| Console memory layout: the title's allocator (`xmem`), large pages, address ranges the title assumes | done |
| Threads, core affinity and priorities as on the console's eight equal cores; console timer resolution | partial: the process priority we set is reset to Normal by something during a run |
| Crash reports that name the faulting code (`crashes.log`) | done |
| The title's own watchdog: must not fire when we are slow (long frames, captures) | partial: it ended runs upstream; not seen here yet |
| Know which build of the title is running (`victory-game::KNOWN_BUILDS` is empty, every build shows as "unknown") | open |
| Title-specific patches and hooks, kept apart in `victory-game`, each one documented with why it is needed | unknown: needs an inventory |

## 2. Console system services

What the title asks of the console outside graphics (`victory-hle/src/modules`).

| Task | State |
|---|---|
| A signed-in offline user, licences, installed packages | done |
| Game saves: atomic, survive a kill at any step | done; verified here (two slots written and loaded) |
| Settings and profile storage | done |
| Lifecycle: suspend, resume, relaunch, quit | partial: relaunch untested live |
| System dialogs (text entry, messages) | partial: untested live |
| Network: the title sees an offline console | done by design |
| Online features (store, cloud saves, multiplayer) | out of scope |
| Speech synthesis | open: silent |
| Every runtime interface the title queries is answered or knowingly refused: a list of the calls that return "not supported" and what the title does then | unknown: needs an inventory |

## 3. Files and streaming

| Task | State |
|---|---|
| The console's drives mapped to folders; every path-taking call rewritten | done |
| The title's archives read as the title reads them | done |
| DirectStorage requests, including GPU-side decompression done on the CPU for us | done |
| Decompression: zlib, BCPack | done |
| Streaming keeps up with travel: nothing appears late because loading fell behind | partial: textures arrive late in free roam |
| A run never reads a game file from inside the repository or writes game data into it (asset policy) | done |

## 4. Direct3D 12.X to Direct3D 12: objects and calls

The largest surface. The console's D3D12 has methods and shortcuts PC D3D12 lacks; each
needs an answer (`victory-gpu`). Tracked item by item in
[api-coverage.md](api-coverage.md).

| Task | State |
|---|---|
| A table of every method of every D3D12.X object: implemented, passed through, or missing. Today we only learn of a gap when the game calls it | open |
| Device: resource, heap and descriptor heap creation | done for what was reached |
| Device: pipeline creation, all variants. Two variants (slots `0x1c8`, `0x218`) are not implemented and are called thousands of times a run | open |
| Pipeline state object methods (slot `0x58` missing) | open |
| Command lists: draws, mesh draws, dispatches, copies, clears, resolves, barriers, queries. Slot `0x1a8` missing | partial |
| Indirect execution: the console's argument formats and counts, clamped where the host needs it | done |
| Command queues, fences, waits, timestamps (slot `0xb8` missing, called at shutdown) | partial |
| Root signatures and the console's ways of binding (root descriptors, tables, constants, shaders picking views from the heap by index) | done |
| Descriptor heaps the size the title asks for. The title wants 1,245,184 view slots; this GPU takes 1,000,000, the title's share ends at 737,855, and the title fills ~94% of the slots past it | open |
| Enough dynamic descriptor slots that no draw is dropped | open: 3 drops seen in free roam |
| Samplers, including the console's limits and static samplers | unknown |
| Queries: occlusion, timestamps, pipeline statistics, with real results | open (upstream: "real queries missing") |
| Depth bounds test | open (upstream) |
| Render passes, variable rate shading, sampler feedback, if the title uses them | unknown |
| No silent fallbacks: every "shortcut" comment in the code that changes what is drawn is listed and judged | open |

## 5. Memory the CPU and GPU share

On the console, the title's memory is the GPU's memory: the CPU writes a buffer and the
GPU sees it, and the reverse. On a PC these are two places, so the layer must notice
writes and carry them across in both directions. Mistakes here show as stale or missing
geometry, flicker and wrong textures.

| Task | State |
|---|---|
| Catch every CPU write to memory the GPU reads, and upload it before the draw that needs it | done; cost is a performance item |
| Carry what shaders write back to title memory where the CPU reads it | partial: one texture kind cannot be copied back ("could not be tiled") |
| Textures changed by the title after upload without notice are found and sent again | done (logged often; correctness of timing unknown) |
| Buffer views at offsets or alignments the host does not allow (off-element views, constant buffers not 256-byte aligned) | open |
| Placed resources that overlap in one heap (aliasing) behave as on the console | partial: an experiment here caused a regression upstream and was reverted |
| Resource states and barriers the console does not require but the host does | done |
| Fit in the card's memory at full texture detail. Today 23.3 of 24 GB is in use and textures wait | open |

## 6. Shader translation

The title's shaders are machine code for the console's GPU. Each is decoded, translated
to DXIL, and compiled by the PC's driver (`victory-shader`). Tracked item by item in
[shaders.md](shaders.md).

| Task | State |
|---|---|
| Decode every program in the title's shader containers (26,177 programs) | done |
| Vertex and pixel programs: 14,259 of 14,259 emitted; 27 fail the validator | partial |
| Mesh programs: 8,765 of 8,765 emitted; 92 fail the validator, 71 of them over D3D12's 32 KiB output limit (character meshes; work only because driver 621.40 tolerates it) | partial |
| Compute programs: 2,732 of 2,763 emitted. 26 need 64-lane waves and this GPU has 32; 5 shadow-ray programs read a descriptor as data | open |
| Geometry programs: 0 of 195 (`GS_VoxelizeGeneric`, lighting voxelization) | open |
| Every emitted program passes Microsoft's DXIL validator | open: 119 fail |
| Same numbers as the console: fused multiply-add, float rounding, 16-bit float conversion, NaN and denormal behaviour, integer division by zero | partial: upstream notes fused multiply-adds follow the host GPU |
| Same sampling as the console: derivatives, LOD selection, texel offsets, gather, comparison samplers | unknown |
| Wave operations (the console runs 64 lanes at once, NVIDIA 32): exact results where the title depends on wave size | partial |
| Checked against a reference: a translated program gives the same output as the original for the same input. Today "translates and the driver accepts it" is all we know | open |
| Translations cached and keyed by everything that changes them; warm-up ahead of a run (`victory shaders`, `victory warm`) | done |
| No pass is lost because its pipeline was not ready in time (cold-cache runs skip draws, some of them one-off lighting passes) | open: needs a correctness mode that waits |

## 7. Textures and formats

| Task | State |
|---|---|
| The console's tiled texture layouts decoded for every mode the title uses | done |
| Every console format mapped to a host format with the same results | unknown: needs an inventory |
| Render-target metadata planes (compressed depth and colour, as the console's GPU keeps them) | open (upstream) |
| Compressed texture formats at full quality, no silent downgrade | unknown |
| Mip levels: all levels present; streaming never leaves a low level in place | partial |

## 8. Lighting and ray tracing

Where most of today's visible errors are.

| Task | State |
|---|---|
| The title's ray-traced indirect light (`VICTORY_BVH_BUILDER=1`); off in the launcher, and without it rooms with little direct light are too dark | open: turn on, verify |
| Ray-tracing structures built from title memory and matching the console's | partial (upstream) |
| Shadow-ray compute programs (5 not translated) | open |
| Lighting voxelization (195 geometry programs not translated) | open |
| Light tables filled once at world start are never skipped | open (see 6, last row) |
| `VICTORY_AMBIENT` and `VICTORY_AMBIENT_AIR` are stand-ins for missing light; the goal is to need neither | open |

## 9. The final picture

| Task | State |
|---|---|
| Console profile: we run as Series S (`--console series-s`). Highest fidelity means the Series X profile: higher resolution and detail, more memory | open: try, measure memory |
| Presentation: the console's two display planes composed (game and interface) | done |
| The title's upscaler (FidelityFX, answered partly by us): same result as the console | unknown |
| HDR output and tone mapping | open (upstream) |
| Output scaling to the monitor's resolution; aspect ratio; fullscreen | partial |
| Frame pacing: frames shown at even intervals | partial |
| Video playback (Bink) with picture and sound in step | done |

## 10. Audio

| Task | State |
|---|---|
| XMA voices decoded | done |
| Opus streams | partial: results unverified upstream |
| The console's audio processor (SHAPE): rate conversion, EQ, filters, mixing. Voices that need them are silent | open |
| Reverb | open: silent |
| No crackle or stutter under load | open: crackles in heavy scenes |
| Sound in step with the picture | unknown |

## 11. Input

| Task | State |
|---|---|
| Gamepads through the console's input API | done |
| Keyboard, and keyboard standing in for a pad | done |
| Rumble, including trigger rumble | partial: trigger rumble missing |
| Mouse | unknown |

## 12. Knowing that it is right

Without this we cannot say "looks as intended", only "looks plausible".

| Task | State |
|---|---|
| Reference pictures of how the game should look, scene by scene, to compare against | open: none collected |
| Frame capture and replay on this GPU | done today (one local fix to replay) |
| More than one capture per game start, so reporting a bug does not cost a restart | open |
| "What drew this pixel" (`replay --pixel`) used to trace each visual bug to a draw and a shader | unknown: not tried here |
| The D3D12 debug layer and GPU-based validation run clean over a captured frame | unknown: layer installed today |
| A run's log has no warning that means "something was not drawn" (milestone 1) | open |
| Automated checks: shader census, unit and GPU test suites, run before each change is kept | partial: suites exist upstream; not run here yet |
| A coverage map of the game: which missions and areas were played, what was seen wrong in each | open |
| A correctness mode: waits for every pipeline, never drops a draw, slow but exact, as the yardstick for everything else | open |

## 13. Performance (after the picture is right)

Measurements and ideas are kept in [performance.md](performance.md).

| Task | State |
|---|---|
| GPU time of a frame: 46-47 ms measured, target 33 ms | parked |
| CPU-side cost in the open world: about 84 ms a frame outside GPU work | parked |
| Video memory within the card's budget at full detail | parked (also 5, last row) |
| No stutter from pipeline compilation: everything warm before play | parked |
| Process memory (42-46 GB today) | parked |

## 14. Other machines (later)

| Task | State |
|---|---|
| NVIDIA and AMD differences handled by rule, not by luck: wave size, heap limits, mesh output limits, driver tolerance | partial |
| A stated minimum: GPU features, video memory, RAM, driver version | open |
| A launcher that needs no manual environment variables; settings in `victory.toml` | partial |

---

## Milestones

| | Name | Reached when | Workstreams |
|---|---|---|---|
| 1 | Every shader runs, every call is answered | [next-goal.md](next-goal.md) | 4, 5, 6 |
| 2 | Looks as intended | Ray-traced light on, Series X profile, no entry left in [visual-bugs.md](visual-bugs.md), checked against reference pictures | 7, 8, 9, 12 |
| 3 | Sounds and plays as intended | Audio complete and clean; the story playable start to end without a defect that blocks it | 1, 2, 3, 10, 11 |
| 4 | Stable 30 fps | 33 ms or less in the heaviest scenes, at milestone 2's picture | 13 |
| 5 | For others | Runs on other GPUs with a simple launcher | 14 |

Milestone 3's items do not wait for milestone 2 where they block testing (a crash, a
save that fails, sound so broken that play is unpleasant).

## Inventories still to make

Several rows above say "needs an inventory". Until these lists exist, the map has blank
areas:

1. Every D3D12.X method, with its state (4).
2. Every "shortcut" in the code that changes what is drawn (4).
3. Every runtime call answered with "not supported" (2).
4. Every texture format the title uses and its host mapping (7).
5. Every title-specific patch in `victory-game` (1).
6. The parts of the game played so far (12).
