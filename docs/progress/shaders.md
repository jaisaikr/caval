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
| Geometry (and their export stages) | 195 + 195 | 195 + 195 | 195 + 195 | 195 + 195 |

Not emitted: 231. Emitted but refused by the validator: 119. The driver built a pipeline
for every emitted program, validated or not.

## Open items

| Id | What | Count | Effect | State |
|---|---|---|---|---|
| S1 | Compute programs that need 64-lane waves; the card has 32 (`no wave32 lowering for this wave64 program`) | 26 offline; 6 met in live runs so far | Their dispatches are dropped: underwater light, GPU particles, decal trails, hair shadows, clipped effects | open; 20 translate with `VICTORY_WAVE_WIDE=1` (below) |
| S2 | `GS_VoxelizeGeneric`: `an address in an SGPR that is no root parameter`. Really: no geometry-stage translation at all (below) | 195 | None today: the title never creates these pipelines (2026-11-27, Series S and Series X runs), so the earlier guess that this darkens interiors is wrong | parked; all four steps done, the runtime path not exercised in game (below) |
| S3 | `shadowmask:CS_TraceShadowRays_*`: `a descriptor read only as data` | 5 | Ray-traced shadow mask missing | open |
| S4 | Mesh programs whose outputs pass D3D12's 32 KiB limit; emitted anyway (`lower.rs:4626`) | 71 | Undefined on the host. Faces were missing on driver 617.14 and are drawn on 621.40 | works by luck |
| S5 | Outputs packed into one row with different interpolation modes | 45 | Validator refuses; driver takes them. Fire and foliage programs. Effect unknown | open |
| S6 | `out of bound coord must be undef` | 3 | Validator refuses; mirror-reflection pixel programs. Effect unknown | open |

### S2: the geometry programs (2026-11-26)

All 195 geometry programs in the archive are `GS_VoxelizeGeneric`, and none translate: the
translator has no geometry stage. The refusal at 0x44 (`s_load_dword s0, s[8:9], 0xb8`,
user-data 0-1, a driver pointer, not a root parameter) is only the first thing met; the
dword it loads is the program's base in the on-chip rings and only feeds LDS addresses.

They are GFX10 legacy on-chip GS pipelines of three programs:

- **Es**, in the `VS_VoxelizeGeneric` container next to its plain `Vs` (only the `Vs`
  is translated today): fetches the vertex and writes its outputs to the ES-to-GS ring in
  LDS (`ds_write`), not exports.
- **Gs**: reads the triangle's three vertices from that ring (`ds_read` at offsets from
  v0/v1), computes the face normal, projects onto the dominant axis (voxelization), writes
  three vertices to the GS-to-VS ring with `s_sendmsg GS_OP_EMIT` after each, then `CUT`
  and `GS_DONE`.
- **Copy shader**, stored inside the Gs stage data: reads the GS-to-VS ring back and
  exports `pos0` and `param0-3`.

Stage data (decoded in `victory-shader/src/native.rs`, `StageIo::Es` and `StageIo::Gs`):
the Es has the vertex layout. The Gs holds the copy shader's whole vertex record at +0x34
and its vertex stage data at +0x88 (its outputs are the GS outputs), then ring dwords per
primitive, most vertices (3 in all 195), dwords per vertex (20, or 16 in the 5 with three
rows). In both rings, output row `r` channel `c` is dword `r * 4 + c` of the vertex's item;
the copy shader reads them back exactly so. All 390 programs decode with that layout.

Plan:

1. [x] Decode the Es and Gs stage data and the copy shader (no translation changes: the
   archive translates byte for byte as before).
2. [x] Translate the Es as the host vertex shader: ring writes become outputs by row.
   Its LDS writes go to an array of the invocation's own (`ring`, dword `(address / 4)
   mod item`: items follow each other, whatever the lane), stored as outputs where it
   hands over to the GS half (`s_setpc_b64`); the `s_barrier` before it is dropped. The
   merged-wave EXEC prologue (EXEC from the half's thread count in s3) is patched out in
   both halves (`native::merged_exec_writes`): on the host every lane runs. System VGPRs
   are the vertex program's moved by the GS's five (vertex id v5, instance id v8). All 195
   emit, validate and get a pipeline; the rest of the archive is unchanged.
3. [x] Translate the Gs as a `gs_6_6` geometry shader (2026-11-27). The rings are traced
   in `victory-shader/src/gs.rs` before resources and lowering, and any ring address
   that does not trace is a refusal with its reason:
   - **Reads.** Each `ds_read` address must be, bit for bit, a 16-bit half of an input
     VGPR times 4: v0 bits 0-15 is vertex 0, v0 bits 16-31 vertex 1, v1 bits 0-15 vertex
     2 (the code: `v_lshlrev_b32` by 2, `v_and_b32 0x3fffc`, the SDWA `WORD_1` select).
     The immediate offset gives the dword d: row `d / 4`, channel `d % 4` of the input
     signature (the `GS_` container's `ISG1`, which matches the Es's `OSG1` in all 13
     groups). It becomes `loadInput(element, 0, column, vertex)`.
   - **Writes.** Each `ds_write` address must be `v_mad_u32_u24(factor, lane, base)`:
     lane from `v_mbcnt` of all ones, base in an SGPR, and the factor must be the stage
     data's `4 * max_vertices * vertex_dwords` (240). The offset is the dword in the
     invocation's item; writes go to an array of its own (`Shader::ring`). A write to a
     vertex already emitted is refused.
   - **Messages.** `GS_OP_EMIT` k stores vertex k (dwords `k * vertex_dwords + row * 4 +
     channel`) as the outputs, then `emitStream`; `GS_OP_CUT` is `cutStream`; `GS_DONE`
     is nothing. The vertex number must be the same on every path (no emit in a loop),
     emits only where every lane runs, stream 0 only.
   - **Outputs.** The position from row 0, the other `OSG1` rows exactly the rows the
     copy shader exports (`GeometryIo::outputs`), all inside the vertex's dwords.
   - **The ring base load** (`s_load_dword` at 0x44, user data 0-1): proven to feed only
     the write addresses (every value it and the scalar code after it make is read only
     by that code and the `v_mad`, whose result is read only as a `ds_write` address).
     `resource::track` then skips it, and lowering never needs it.
   - The host shader declares triangles in, a triangle strip out, `max_vertices` 3; v2 is
     the primitive id (`primitiveID`), v0, v1 and v3 only feed ring reads.
   - shortcut: the output topology (triangle strip) is not read from the stage data; the
     195 emit three vertices and cut, so a triangle each.
   All 195 emit, validate and get a pipeline (`translate --validate --pipelines`, a stub
   VS in front of the GS: `Host::geometry_pipeline`); the rest of the archive translates
   identically (a baseline built from `main`). Read in the DXIL of `0d98ad0e9193ac3d`:
   the three vertices' positions and texture coordinates loaded by vertex as the code
   reads them, the face normal and dominant axis computed, three emits each storing that
   vertex's 20 dwords as the five output rows, one cut.
4. [x] Pipelines (2026-11-27, not exercised in game). A title pipeline with a geometry
   stage got no host pipeline (`only vertex, mesh, pixel and compute stages are
   translated`). Now `HostPipeline::new` builds it: the vertex stage from the `VS_`
   container's Es (`emit::translate_stage(.., HwStage::Es)`, cached under its own key,
   `Shader::translated_export`), the geometry stage from the Gs (`emit::translate` picks
   Gs programs too), the title's pixel shader; a geometry-visible user-data parameter;
   a library name of its own. Rectangle lists with a geometry stage, and geometry with
   mesh shaders, are refused with a reason. The pixel shaders link exactly: the 289
   `PS_VoxelizeVisiblity` with `TEXCOORD2` match the 190 five-row Gs register for
   register, the 5 without it the 5 four-row Gs.

   **The title never uses them.** Three runs on 2026-11-27 (an interior, capture 9;
   pipeline creation traced under `--console series-s`; the same under `series-x`):
   84,000+ pipelines created in each, none with a geometry stage, and none uses any of
   the 195 `VS_VoxelizeGeneric`, 195 `GS_VoxelizeGeneric` or 294 `PS_VoxelizeVisiblity`
   containers (matched by container hash). Every container-based creation path is
   traced (`pipeline::hand_out`); the native methods' programs are none of these
   containers (`docs/native-pipelines.md`). So the pass is off before any pipeline is
   made, in both profiles: by a title setting, or by something the runtime reports that
   steers the title to another lighting path (not known). Captures cannot show it
   either way: the recorder sees host work only.

### S1: the 26 compute shaders (A1, 2026-11-26)

All 26 are refused for the same reason: they keep 64-lane waves because they read and
write group-shared memory (LDS) inside a branch where lanes diverge, in groups over 32
lanes. Most also use whole-wave values as data (`v_mbcnt` lane counts, `v_readlane`,
wave masks), which rules out treating each 32-lane half as its own wave ("a count or sum
over the wave used as data"). Found with `VICTORY_WAVE_WHY=1` and
`VICTORY_TRANSLATE_ONLY=<hashes>` on `translate`, offline.

| Family | Shaders | Draws | With `VICTORY_WAVE_WIDE=1` |
|---|---|---|---|
| `water_shading:CS_TransmissionVolumetrics*` | 5 | light inside and under water volumes | all 5 translate and validate |
| `GpuParticleEmit:CS_Emit*` | 7 | GPU particles emitted from meshes and their edges | all 7 |
| `shadowmask:CS_GenerateShadowMasks*_SampleHairScreenSpace` | 2 | screen-space shadows for hair | both |
| `vfx_proj_decal_trail:*` | 9 | projected decal trails (tyre tracks, liquid trails) | 6; not `BuildProjDecalTrailProjectionBoxInstances`, `BuildProjDecalTrailVertexBufferFromNodes`, `DefragHeap_ComputeRelocations` |
| `vfx_triangleClip:*` | 3 | effects clipped to geometry | none |

The six seen dropped in live runs are among them: the four `water_shading` ones named
before plus `CS_TransmissionVolumetrics_VolumePortalsOnly` (`a10179ab7eda0dc3`), and the
two `vfx_triangleClip` ones.

**`VICTORY_WAVE_WIDE=1`** (off by default) runs a console wave's diverging branches across
both host waves, with two group barriers per branch. 20 of the 26 translate and pass the
validator with it; the 6 others fail with "wave-wide branches in a thread group of several
console waves is not supported". Not tried in the game on this machine: the code notes it
lost the device upstream on two particle programs (`emit/mod.rs`, runs 121-124).

**B1 trial 1 (2026-11-26): device lost.** Over all 2,682 compute programs in
`shaders.rpf` (offline, `translate --list` with and without the switch), the switch
**adds 22** (the families above, plus `GpuParticleUpdate` and one `sr_tracing` pass) and
**re-translates 35** that today get an approximate 32-lane form (each half-wave giving its
own results) into the exact wave-wide one: shadow masks 6, indirect diffuse lighting 4,
lens flares 4, scattering 4, denoising 4, light probes 3, tiled lighting 2, and
`ptx_prerender:ptfx_CS_lightAtlas_Sprite` (`2561af9577c47289`) and `_Trail`
(`c06aa62112ffba4c`), **the two programs `emit/mod.rs` names as losing the device
upstream**. In the game (diagnostics build, `VICTORY_D3D12_DRED=light`) the device was
lost ~80 s in: one list stopped at command 13 of 26 with all before it done, and the
submission waited 10.4 s. A program that never finishes, as group barriers inside
branches can when lanes disagree. Which program is not known: light breadcrumbs name list
positions, not pipelines.

**B1 trial 2 (2026-11-26): held.** The same run with the two light-atlas programs left
out (`VICTORY_SKIP_PIPELINES=2561af9577c47289,c06aa62112ffba4c`, diagnostics): 4 min 22 s
from start to free roam, closed by hand, no device loss and no error. Only 2 compute
shaders were dropped (the two `vfx_triangleClip` ones the wave-wide form cannot take),
against 6 in runs without the switch: the water light shaders ran. So the two light-atlas
programs are the cause, as upstream found; one run, so not certain.

**But the picture got worse** (seen in trial 2): water showed **black patches** and was
not smooth. (Rough edges were reported at first, then withdrawn: there were none.)
Particles and tyre tracks were not looked at. So the
switch is not taken as it stands (correct before fast), even without the device loss.
Suspects: the five `water_shading:CS_TransmissionVolumetrics*` programs, dropped before
and running now, either translated wrong or reading views the host cannot see (L1); the
the four `sr_denoising:CS_TemporalResolve*` programs the switch re-translates showed no
problem in trial 2.

**B1 trial 3 (2026-11-26): held; the patches went, the colour too.** Excepted (keep
their forms without the switch, `VICTORY_WAVE_WIDE_EXCEPT`): the two light-atlas
programs and the four `sr_denoising:CS_TemporalResolve*` (needlessly, it turned out); left out
(`VICTORY_SKIP_PIPELINES`): the five water transmission programs, which is how they are
without the switch. 2.5 min, no device loss, the same 2 dropped. Seen: **no black patches**
on the water (so the water transmission programs' wave-wide forms caused them), but **the
water had no colour at all and underwater was fully black**. Without the switch the water
has colour (captures 1 and 2), and the water transmission programs are dropped there too,
and a program the switch still changes was thought to take the colour (the scattering and
foam programs). **Wrong**: see trial 5 and V8 in `visual-bugs.md`: the colour follows the
water volumetrics pass itself.

**B1 trial 5 (2026-11-26): held; no black tiles, no colour.** Excepted: light atlas,
scattering, foam and the five water transmission programs (dropped, as without the
switch); temporal resolve on the wave-wide form. 2 min, no device loss. No black tiles,
but the water black and underwater pitch black, as in trial 3. Replaying capture-4
without the volumetrics pass reproduces it (V8): the water colour needs that pass, so the
water cannot be had by leaving it out, only by fixing its wave-wide form (V7).

Then: narrow the switch so the two light-atlas programs keep their current form
(approximate local waves) and everything else the switch helps takes the wave-wide one;
then a longer run, the boat mission among it, and a look at whether water, particles,
hair shadows and decal trails show.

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
