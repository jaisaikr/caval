# Shaders

## What "making a shader work" means here

The title ships shaders compiled for the console's GPU (AMD machine code, inside
`shaders.rpf`). A PC GPU cannot run that code. For each shader the runtime:

1. **decodes** the console program,
2. **translates** it to DXIL, the form Direct3D 12 takes (our translator,
   `crates/victory-shader`),
3. hands the DXIL to the **GPU driver**, which compiles it for the card and builds a
   pipeline.

Steps 1 and 2 are cached in `%LOCALAPPDATA%\VIctory\cache-pareto\shaders`; step 3 in the
driver's own cache, which a driver update empties. So "recompiling for the current GPU"
happens by itself. What needs work is step 2 where the console does something a PC GPU
or DXIL cannot express the same way.

## Totals (2026-11-26, RTX 3090, driver 621.40)

Measured with `victory translate --validate --pipelines --list` over the four files
that hold shaders, 26,599 containers, 26,177 programs after duplicates.

| | Programs | Emitted | Validated | Pipeline made |
|---|---|---|---|---|
| Vertex and pixel | 14,259 | 14,259 | 14,232 | 14,259 |
| Mesh | 8,765 | 8,765 | 8,673 | 8,765 |
| Compute | 2,763 | 2,732 | 2,732 | 2,732 |
| Geometry (and their vertex stages) | 195 + 195 | 0 | - | - |

Not emitted: 231. Emitted but refused by the validator: 119. The driver built a pipeline
for every emitted program, validated or not.

## Open items

| Id | What | Count | Effect | State |
|---|---|---|---|---|
| S1 | Compute programs that need 64-lane waves; the card has 32 (`no wave32 lowering for this wave64 program`) | 26 offline; 6 met in live runs so far | Their dispatches are dropped: underwater light, some particles and effects | open |
| S2 | `GS_VoxelizeGeneric`: `an address in an SGPR that is no root parameter` | 195 | Lighting voxelization is not drawn (guess: part of why interiors are dark) | open |
| S3 | `shadowmask:CS_TraceShadowRays_*`: `a descriptor read only as data` | 5 | Ray-traced shadow mask missing | open |
| S4 | Mesh programs whose outputs pass D3D12's 32 KiB limit; emitted anyway (`lower.rs:4626`) | 71 | Undefined on the host. Faces were missing on driver 617.14 and are drawn on 621.40 | works by luck |
| S5 | Outputs packed into one row with different interpolation modes | 45 | Validator refuses; driver takes them. Fire and foliage programs. Effect unknown | open |
| S6 | `out of bound coord must be undef` | 3 | Validator refuses; mirror-reflection pixel programs. Effect unknown | open |

### S1: the six met in live runs

| Hash | Name | Run |
|---|---|---|
| `02384a60fda6f2d0` | `vfx_triangleClip:CS_DefragHeap_ComputeRelocations` | every run |
| `6b82bc7d22016cb5` | `vfx_triangleClip:CS_CollectTriangles_Meshlets` | every run |
| `5dc3b25986622949` | `water_shading:CS_TransmissionVolumetrics_Tiled` | every run |
| `6f225b641c5b0708` | `water_shading:CS_TransmissionVolumetrics_Tiled_LocalLights` | every run |
| `926c46bab3b86bd6` | `water_shading:CS_TransmissionVolumetricsSubmerged` | every run |
| `a10179ab7eda0dc3` | not named yet | after the boat capture |

`VICTORY_WAVE_WIDE=1` is an existing, off-by-default form for such programs; the code
notes it lost the device on two particle programs. Not tried on this machine.

## Closed

| What | How |
|---|---|
| Faces drawn without skin (eyes and teeth in the air) | NVIDIA driver 617.14 to 621.40. Root cause is S4, still open |
| First scenes without detail on a first run | Not a defect: pipelines not ready within the frame's budget are skipped (`pipeline/make.rs`). Gone once caches are warm; `victory warm --used` makes them ahead |

## How to check

```powershell
$env:VICTORY_HOST_WAVE = '32'; $env:VICTORY_VIEW_LIMIT = '999999'
target\release\victory.exe translate --validate --pipelines --list <shader files> > out.txt
```

The summary is at the end of the output. Shader files: the `.rpf` files in the dump's
root other than levels, audio, movies, anim, navmeshes and packs, plus
`data\ttdb\graphics` and `data\ttdb\vfx`. About 10 minutes.
