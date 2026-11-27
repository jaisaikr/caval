# Next goal: milestone 1, "every shader runs, every call is answered"

## Where we are (2026-11-26)

- The game starts, plays missions and free roam, saves, and does not crash.
- Cutscenes and interiors: about 20 fps. Open-world driving: 8-10 fps.
- Faces render since driver 621.40. Lighting, water and some effects are visibly wrong
  in places ([visual-bugs.md](visual-bugs.md)).
- 231 of 26,177 shader programs do not translate for this GPU, and 119 more translate
  but fail Microsoft's validator ([shaders.md](shaders.md)).
- 5 graphics methods the title calls are not implemented, and three host limits cut
  what the title asks for ([api-coverage.md](api-coverage.md)).

## The milestone

A run from the first mission into free roam whose log has:

1. no `shader does not translate` line,
2. no `not implemented` line for a graphics object or pipeline creation method,
3. no `dropped` draw or dispatch,
4. no `capped` or `read a null slot` line,

and `victory translate --validate --pipelines` over the title's shaders, set as the run
is (`VICTORY_HOST_WAVE=32`, `VICTORY_VIEW_LIMIT=999999`), reports every program emitted,
validated and with a pipeline.

Frame rate is not part of this milestone.

## Work, in order

Each item is tracked in the file named. Order follows the manifesto: shaders, then API,
then what still looks wrong.

### A. Know exactly what is missing (no code changes)

- [x] A1. Name the 6 compute shaders the live runs dropped and the 26 the offline pass
      refuses under 32-lane waves; note what each one draws. *(shaders.md, S1)*
      Done: five families; all keep 64 lanes for shared memory in diverging branches.
      20 translate and validate with `VICTORY_WAVE_WIDE=1`, untried in the game.
- [x] A2. Find out which D3D12 methods the 5 unimplemented slots are (two pipeline
      creation slots, one each on pipeline state, command list, command queue), and what
      the title uses them for. *(api-coverage.md, A1-A5)*
      Done for the two pipeline slots: graphics and compute pipelines from native GFX10
      code plus a metadata format of their own, mapped in `docs/native-pipelines.md`.
      Bindings are positional (a table at the offsets the metadata gives), so the root
      signatures do not matter. Open there for graphics: output-to-input links, input
      layout fields, depth, rasterizer and render target state.
      The other three: command list `0x1a8` is ClearUnorderedAccessViewUint, called by
      the FSR upscaler (to implement, C2); pipeline state `0x58`, a console-only method
      also called by FSR; command queue `0xb8`, Suspend, at shutdown.
- [x] A3. Count how many of the title's 1,245,184 view slots past 1,000,000 are really
      used in a frame (the captures hold the heaps). *(api-coverage.md, L1)*
      Done: the host's share ends at 737,855, not 1,000,000. Past it, ~306,000 slots hold
      real views, ~50,000 distinct ones found nowhere within the share. The whole heap
      holds 150,000-212,000 distinct real views: a remapping would fit. The 466,000
      slots of "other" bytes are free slots of the title's allocator (free-list links).
- [ ] A4. Take reference pictures: a capture per known visual bug, so a fix can be
      checked against the same frame with `victory replay`. *(visual-bugs.md)*

### B. Shaders

- [x] B1. 32-lane translation for the 26 compute programs that need 64-lane waves
      (water transmission, GPU particles, decal trails, hair shadows, effect clipping).
      `VICTORY_WAVE_WIDE` is on by default since 2026-11-26, with the two particle
      light-atlas programs kept on their old forms (`DEFAULT_WIDE_EXCEPT`): stable in B1
      trials 6 and 7, water right. Left over: the two `vfx_triangleClip` programs still
      refused; watch normal runs for device loss (the upstream journal names a TDR risk of
      this form; `VICTORY_WAVE_WIDE=0` turns it off). *(S1)*
- [ ] B2. The 195 `GS_VoxelizeGeneric` geometry programs (lighting voxelization). *(S2)*
      Parked 2026-11-27: they translate and the runtime builds their pipelines, but the
      title never creates those pipelines (Series S and Series X runs). Why the title
      leaves the pass out is open; not needed unless it turns out to matter.
- [ ] B3. The 5 `CS_TraceShadowRays` programs. *(S3)*
- [ ] B4. The 71 character mesh programs over D3D12's 32 KiB output limit: make them
      fit, so they do not depend on what a driver tolerates. *(S4)*
- [ ] B5. The 45 programs with mixed interpolation modes in one output row, and the 3
      with an out-of-bound coordinate. *(S5, S6)*

### C. Graphics API

- [ ] C1. Implement the two pipeline creation methods (116 calls a run go unanswered).
- [ ] C2. Implement the three object methods: ClearUnorderedAccessViewUint first (FSR's
      resources are never cleared without it), then queue Suspend (`S_OK`), then
      pipeline state `0x58`: returns a blob whose first dword is a size in KiB that FSR
      keeps the largest of; trace what FSR sizes with it, then answer it.
- [ ] C3. View heap past the host's share (slot 737,855): remap instead of cutting. The
      distinct real views (~212,000 at most) fit; the shaders' slot indices need a
      translation table. *(L1)*
- [ ] C4. Dynamic descriptor slots running out, which drops draws. *(L2)*
- [ ] C5. Texture copy-back that cannot be tiled; buffer views off element boundaries;
      constant buffers not 256-byte aligned. *(L3-L5)*

### D. What still looks wrong

- [ ] D1. Go through [visual-bugs.md](visual-bugs.md) again once B and C are done: many
      entries should close by themselves. Fix the rest one by one, each against its
      reference capture.

## After this milestone

Milestone 2 is fidelity (the title's ray-traced lighting on, textures at full detail,
no flicker). Milestone 3 is the stable 30 fps ([performance.md](performance.md)).
