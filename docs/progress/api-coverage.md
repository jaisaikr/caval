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
| A1 | device, pipeline creation | `0x1c8` | up to 16,384 a run | Graphics pipeline from native GFX10 code (see below) | "the title goes without this pipeline" | identified; format partly decoded |
| A2 | device, pipeline creation | `0x218` | up to 2,048 a run | Compute pipeline from native GFX10 code (see below) | same | identified; format partly decoded |
| A3 | pipeline state | `0x58` | logged once | A console-only "pipeline info" method: `(this, 0, 0, ID3DBlob** out) -> HRESULT`, called by the FSR upscaler DLL (below) | FSR keeps no size for the pipeline: a memory requirement it later uses stays at its old value (probably 0) | identified; what the size is for: not traced |
| A4 | command list | `0x1a8` | logged once | **`ClearUnorderedAccessViewUint`**, called by the FSR upscaler DLL | FSR's writable resources are never cleared: it may work from old data (ghosting, shimmer) | identified; to implement (C2) |
| A5 | command queue | `0xb8` | once, at shutdown | Suspend (newer queue layout, `queue.rs`) | none | identified; answering `S_OK` would do |

A1 and A2 are the first to look at: they are pipeline creations, called thousands of
times, and each one is a pipeline the title then draws nothing with.

A missing method is logged once (`object.rs`, `missing`), so "logged once" says nothing of
how often it is called. Its `caller` is an offset into the calling module: for A3 and A4
the call instructions `call [rax+0x58]` and `call [rax+0x1a8]` end at `+0x5870` and
`+0x72f4` of `amd_fidelityfx_upscaler_xbox.dll` and of no other DLL the title ships.
Slot `0x1a8`: the console's list layout matches PC D3D12 from SetDescriptorHeaps on,
four slots later (ClearDepthStencilView `0x198`, ClearRenderTargetView `0x1a0`), so it
is ClearUnorderedAccessViewUint.

**A3, read from the FSR DLL** (`dumpbin /disasm`, image base `0x180000000`):

```text
180005825  call [rax+1F0h]      ; device: create_compute_x, the pipeline into [rbx+10h]
18000583C  call [rax+30h]       ; pipeline: SetName
18000586D  call [rax+58h]       ; pipeline->0x58(0, 0, &blob); fails: skip to 1800058AF
180005881  call [rax+18h]       ; blob->GetBufferPointer
180005884  mov  ecx,[rax]       ; its first dword
180005886  shl  ecx,0Ah         ; x 1024: a size in KiB
180005889  mov  [rbx+44h],ecx   ; kept per pipeline
180005894  call [rax+10h]       ; blob->Release
18000589E  ...  cmovb           ; and the largest of them at [context+10F8h]
```

So `0x58` returns an `ID3DBlob` (slot `0x18` GetBufferPointer, `0x10` Release) whose
first dword is a size in KiB, and FSR keeps the largest over its pipelines: a memory
requirement, scratch most likely (**guess**: where `+0x10F8` is read is not traced).
Answering it needs that size for a pipeline, or a blob with 0 if FSR's use of it turns
out not to matter on the host.

### A1 and A2: what the descriptions hold (2026-11-26)

Dumped with `VICTORY_PIPELINE_DUMP=<dir>` (diagnostics build, `device.rs`): the first 64
calls of each, 568 code blocks. Neither method takes a shader container. Both take the
console's GPU code directly:

| Method | Description, in 64-bit words |
|---|---|
| `0x1c8` graphics | 0 root signature; 1-2 a 0x184-0x200-byte block (pipeline state, guess); 3-4 a 0x50-0xbc-byte block starting with a 32-bit hash; then per stage, up to three: code (pointer, size), metadata (pointer, size). An empty stage is (0, 0) twice |
| `0x218` compute | 0 root signature; 1-2 a 0x1c-byte block; 3-4 a 0x14-byte block starting with a 32-bit hash; 5-6 code; 7-8 metadata; 9-10 two pointers into what looks like a hash table; 11 a 64-bit hash. 12 words, and the title keeps them in arrays |

- Every code block decodes with our GFX10 decoder as a complete program ending in
  `s_endpgm`, every opcode known. Each opens with three `v_nop`s carrying 32-bit literals
  (container programs open with two).
- None of the 568 matches any of the 25,580 native programs in the containers we can
  read, by bytes or by instruction sequence. They probably come from the compressed
  archives. So the existing container translation cannot be reused by lookup.
- The metadata blocks are a format of their own. Compute's is mapped and checked against
  all 68 programs; graphics is not yet. Everything known is in
  [../native-pipelines.md](../native-pipelines.md).

To implement them, the translator needs a `NativeProgram` built from code plus this
metadata instead of from a container's record: stage, wave size, register counts, user
data layout (root signature to SGPRs), used resources, and for graphics the stage I/O and
the pipeline state block.

## Host limits that cut what the title asks for

| Id | What | Log line | Effect | State |
|---|---|---|---|---|
| L1 | The title's view heap has 1,245,184 slots; NVIDIA takes 1,000,000, of which the runtime keeps 262,144 for per-draw tables, so title slots from **737,855** on have no host slot (507,329, 41%) | `host view heap capped at 1000000; views past it read a null slot` | **The title fills them** (A3, below): ~477,000 hold a record in free roam. Shaders that pick those by index read null | open: the biggest known gap on NVIDIA |
| L2 | Dynamic descriptor slots run out | `a draw whose descriptor table found no free slots is dropped` | A draw missing for a frame. 3 times in the runs, in free roam | open |
| L3 | A texture written by a shader cannot be copied back to title memory | `a texture copied back could not be tiled e=Unsupported` | The title's CPU reads stale data. Once a run | open |
| L4 | Buffer views that do not start on an element of their host copy | `buffer view not on an element of its host copy` | Unknown. 6 distinct offsets | open |
| L5 | Constant buffer address not 256-byte aligned | `constant buffer not 256-byte aligned on the host` | Unknown. Once a run | open |
| L6 | Video memory full (24 GB card, title built for a 10 GB console budget but our copies cost more) | `textures picked by index: the card has no room for more; they wait` | Textures stay at low detail | open, also a performance item |

### L1: what the title keeps past the host's share (A3, 2026-11-26)

Diagnostics scan (`descriptor.rs`, `past_host_heap`, every 10 s) of the title's heap
memory past slot 737,855, in a run from the start of free roam, driving:

| Title slots | Size | Holding a record, steady state |
|---|---|---|
| 737,855 to 999,999 | 262,145 | ~246,000 (94%) |
| 1,000,000 to 1,245,183 | 245,184 | ~231,000 (94%) |

- Highest slot used: 1,245,183, the last. The counts moved by thousands between scans:
  the title rewrites these slots as it streams.
- No draw's own table reached them (`title slot past the host heap` never logged in nine
  runs): they are used by shaders that pick views from the heap by index. On a 2,097,152
  slot AMD heap all of them reach the host.
- **By kind** (`descriptor.rs`, `census`, every 30 s; a sample from steady free roam;
  the other eight agree within ~20%):

  | | Within the share (737,855) | Past it (507,329) |
  |---|---|---|
  | empty | 42,765 | 28,652 |
  | real SRV | 37,964 | 31,442 |
  | real UAV | 10,168 | 8,597 |
  | real CBV | 58,871 | 66,264 |
  | memory views (no resource object) | 261,100 | 200,325 |
  | null SRV, UAV, CBV | 15,092 | 17,826 |
  | stale records | 15 | 14 |
  | **other**: not a record of ours | 311,880 | 154,209 |

- **Distinct real views in the whole heap: 150,000 to 212,000**, against ~674,000 slots
  holding one: the title keeps the same view in many slots. 57,000 to 69,000 distinct
  real views sit past the share, and only 7,000 to 15,000 of them are also within it. So
  **about 50,000 to 55,000 distinct views exist only where the host cannot see them**.
- **They would fit.** 212,000 distinct views is far below 1,000,000. The fix is a
  remapping: host slots given to distinct views, and the slot indices shaders pick
  translated through a table, not the title's slot numbers used as host slot numbers.
- **"Other" records** (466,000 slots) are **free slots of the title's own descriptor
  allocator**. `VICTORY_HEAP_SAMPLE=<dir>` (diagnostics, `descriptor.rs`, `sample_other`)
  saved 4,096 of them, evenly spaced over the heap, whole 32-byte slots: in every one the
  first dword is the next free slot, always the slot's own index plus one, and the other
  seven dwords are zero. None is a hardware descriptor. The host showing them as no view
  is right, and a remapping need not give them host slots.
- So the slots really in use: ~383,000 within the share and ~324,000 past it (records of
  ours, real or null), for 150,000 to 212,000 distinct real views.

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
