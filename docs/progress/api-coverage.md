# Graphics API coverage

The title calls the console's Direct3D 12 (D3D12.X), whose objects are tables of
methods. The runtime answers each method with PC Direct3D 12 calls
(`crates/victory-gpu`). A method with no answer is logged once and does nothing.

Counts are from the four runs of 2026-11-26 (release and diagnostics builds, first
mission to free roam). A method the title did not reach in those runs is not listed:
the list grows as more of the game is played.

## Methods not implemented

| Id | Object | Slot | Calls | What it is | Effect | State |
|---|---|---|---|---|---|---|
| A1 | device, pipeline creation | `0x1c8` | up to 16,384 a run | not identified yet | "the title goes without this pipeline" | open |
| A2 | device, pipeline creation | `0x218` | up to 2,048 a run | not identified yet | same | open |
| A3 | pipeline state | `0x58` | once a run | not identified yet | unknown | open |
| A4 | command list | `0x1a8` | once a run | not identified yet | unknown | open |
| A5 | command queue | `0xb8` | once, at shutdown | not identified yet | probably none | open |

A1 and A2 are the first to look at: they are pipeline creations, called thousands of
times, and each one is a pipeline the title then draws nothing with.

## Host limits that cut what the title asks for

| Id | What | Log line | Effect | State |
|---|---|---|---|---|
| L1 | The title's view heap has 1,245,184 slots; NVIDIA takes 1,000,000 | `host view heap capped at 1000000; views past it read a null slot` | Slots past the cap read as empty. Which resources live there is not known yet | open |
| L2 | Dynamic descriptor slots run out | `a draw whose descriptor table found no free slots is dropped` | A draw missing for a frame. 3 times in the runs, in free roam | open |
| L3 | A texture written by a shader cannot be copied back to title memory | `a texture copied back could not be tiled e=Unsupported` | The title's CPU reads stale data. Once a run | open |
| L4 | Buffer views that do not start on an element of their host copy | `buffer view not on an element of its host copy` | Unknown. 6 distinct offsets | open |
| L5 | Constant buffer address not 256-byte aligned | `constant buffer not 256-byte aligned on the host` | Unknown. Once a run | open |
| L6 | Video memory full (24 GB card, title built for a 10 GB console budget but our copies cost more) | `textures picked by index: the card has no room for more; they wait` | Textures stay at low detail | open, also a performance item |

## Other platform pieces that touch the picture

| Id | What | State |
|---|---|---|
| P1 | `amd_fidelityfx_upscaler_xbox.dll` is refused as a host DLL and answered by the runtime (7 functions ours, 79 host). Whether the upscale matches the console's is not checked | to verify |
| P2 | The title's ray-traced indirect light needs `VICTORY_BVH_BUILDER=1`, off in the launcher | milestone 2 |

## Not graphics, noted so it is not lost

- Audio: the console's SHAPE units other than XMA decode (rate conversion, EQ, filters,
  mixing) are not emulated; voices that need them are silent (`audio.rs:10`). Crackling
  in heavy scenes: see [performance.md](performance.md).

## How to check

A run's log, by kind:

```powershell
Get-Content run.log | Select-String 'not implemented|capped|dropped|could not|not on an element|not 256'
```
