# Pipelines from native code (device methods 0x1c8 and 0x218)

The title creates most of its pipelines from shader containers (`pipeline.rs`), but two
device methods take the console's GPU code directly, with metadata in a format of their
own. This file is what is known of that format. Confidence is marked on each part:
**checked** (tested against every dumped program), **seen** (holds in the examples read
by hand), **guess**.

Source: `VICTORY_PIPELINE_DUMP` (diagnostics build), first 64 calls of each method in one
run of 2026-11-26. 68 distinct compute programs, 92 distinct graphics stage programs. None
of them is among the native programs of the containers in `shaders.rpf`, the executable or
`data\ttdb` (25,580 compared, by bytes and by instruction sequence).

## Code (both methods)

**checked**: every code block is a complete GFX10 program that our decoder reads, every
opcode known, ending in `s_endpgm`. It opens with three `v_nop`s, each followed by a
32-bit literal (container programs open with two `v_nop`s and no literals).

Wave size: 64 lanes, as far as the code shows; see the graphics section. From the code's exec-mask instructions, compute
programs are 64 lanes wide where it shows (19 programs, none 32; 42 do not show).
Graphics: see below.

## Names

The FSR upscaler logs, through the title, `FFX FSR4 ACO: DeserializeComputePipelineStateX
FAILED hr=0x80004001 for 'FFX_FSR4_PASS_21' -- falling back to NewBE` for each of its
passes. `0x80004001` is the `E_NOTIMPL` the two methods return, so the console names one
of them **`DeserializeComputePipelineStateX`**: `0x218`, which takes compute pipelines
(**guess**: which slot was failing is not in the line). `0x1c8` is then presumably its
graphics counterpart.

## 0x218: compute

Description, 12 words of 8 bytes (**seen**):

| Word | Holds |
|---|---|
| 0 | root signature (one of ours) |
| 1, 2 | pointer, size 0x1c: register block |
| 3, 4 | pointer, size 0x14: `u32` hash, then `3, 0, 0, 0` (**seen**, meaning unknown) |
| 5, 6 | pointer, size: code |
| 7, 8 | pointer, size: metadata |
| 9, 10 | two pointers into a title structure that links pipelines (hash table nodes, **guess**) |
| 11 | 64-bit hash |

The title keeps these 12-word records in arrays; one call reads one record.

### Register block (0x1c bytes)

| Offset | Holds | Confidence |
|---|---|---|
| 0x00 | `0x4005cf00` in every program | seen |
| 0x04 | `0x6c090102` in every program | seen |
| 0x08 | 0 | seen |
| 0x0c | thread group X (low 16 bits), Y (high 16 bits) | checked: matches the code's group-id arithmetic; all values plausible (8x8 in 45 of 68) |
| 0x10 | thread group Z | seen (1 everywhere) |
| 0x14 | `COMPUTE_PGM_RSRC1` | seen: VGPR and SGPR granules, float mode `0xc0`, bit 30 |
| 0x18 | `COMPUTE_PGM_RSRC2` | seen: user SGPR count, group-id X/Y/Z enables and thread-id components match the code |

### Metadata

A 24-byte header, then 32-byte entries, then a closing entry.

Header:

| Offset | Holds |
|---|---|
| 0x00 | `0x403` (kind, **guess**) |
| 0x04 | block size - 0x14 |
| 0x08 | varies (0x60, 0x80, 0x90, 0xb0): not known |
| 0x0c, 0x10 | 0 |
| 0x14 | `0x0440` in the low 16 bits; high 16 bits: number of tag-0x41 entries (**checked** on four sizes) |

Entries, 8 words each: `tag, subtype, offset, id, size, flags, 0xffffffff, 0`. Tag 0x41
entries describe the user data; tag 0x42 entries the resources; one tag 0x43 entry ends
the block and carries a 128-bit hash.

Tag 0x41, one per descriptor in the table the shader reads (**checked**: in all 68
programs the code's table loads are the ranges these entries give, or a subset of them;
none outside):

| Subtype | Is | `offset` | `id` | `flags` low byte |
|---|---|---|---|---|
| `0x401` | the user data itself: one entry first | 0 | 3 | `0x000b0004` whole |
| `0x300` | a texture (SRV) | dwords into the table | binding | 8: descriptor dwords |
| `0x303` | a writable resource (UAV) | dwords into the table | binding | 8 |
| `0x302` | a constant buffer (CBV) | dwords into the table | binding | 4 |

The table's address is in the first user SGPR after the system ones (`s4` in the
programs read; `RSRC2` gives 5 user SGPRs).

`id` is the shader register number (`t`, `u` or `b` by kind), with no space: **checked**
against the root signatures (see below). `0x10a` is register 266, not register 10 of
space 1 as first read; root signature `a24df02949e643dc` holds an SRV at 266, a UAV at 23
and a CBV at 27, the three ids of the first compute program read.

Tag 0x42, one per resource, same `id` as its 0x41 entry: first word bytes
`01, class, dimension(?), 00`, where class is 0 SRV, 1 UAV, 2 CBV (the D3D12 range type
numbers; **seen**), third word 1 (count, **guess**).

Static samplers are built in the code (literal sampler words), not listed.

## 0x1c8: graphics

64 distinct pipelines in the dump.

Description, 8-byte words (**checked** for slots 1 and 2):

| Words | Holds |
|---|---|
| 0 | root signature |
| 1, 2 | register block "A" (0x184-0x200 bytes) |
| 3, 4 | input layout "B" (0x50-0xbc bytes) |
| 5-8 | slot 1: **pixel shader** code, metadata. 60 of 64 (exports colour, interpolates) |
| 9-12 | slot 2: **vertex shader** code, metadata. 64 of 64 (exports position; 4 depth-only with no parameters and no pixel shader) |
| 13-16 | slot 3: **mesh shader**, **checked** in the second dump: in all 81 pipelines that fill it, the code exports positions and primitives, requests output space (`gs_alloc_req`) and uses LDS; slot 2 is then empty. 61 with a pixel shader, 20 without |

An empty slot is two (0, 0) pairs.

### Stage metadata

The compute format with a 16-byte header: `2`, block size - 0x0c, a varying word, then
`0x?440` in the low 16 bits and the tag-0x41 count in the high 16. Entries as for compute;
a constant buffer's `flags` is `0x804` in the vertex shader (compute: `0x404`).

The low 16 bits are `0x8440` or `0x0440`; what bit 15 means is not known (it does not
follow the wave size).

### Input layout "B"

**seen**: a 32-bit hash, then fields including the vertex stride (`0x1c` for a 28-byte
vertex), element entries, and the semantic names in plain text (`POSITION`, `COLOR`,
`TEXCOORD`). The vertex shader's buffer loads match: three floats at offset 0, four
8-bit channels (`8_8_8_8_UNORM`) at 24. Field layout not mapped yet.

The vertex shader reaches its vertex buffer through a descriptor pointer that is not in
its metadata: built by the runtime from the input layout and the bound vertex buffers
(**guess**).

### Register block "A"

Register values of the pipeline (GFX10 names). Found by comparing every word of the 64
blocks with what the code does:

| Offset | Register | Confidence |
|---|---|---|
| 0x38, 0x3c | `SPI_SHADER_PGM_RSRC1_PS`, `RSRC2_PS` | seen: same shape as compute's; user SGPR count fits the code (primitive mask in the next SGPR) |
| 0x4c, 0x50 | `SPI_SHADER_PGM_RSRC1` and `RSRC2` of the vertex stage | seen: zero when slot 2 is empty |
| 0x5c | number of pixel shader inputs (`SPI_PS_IN_CONTROL`, `NUM_INTERP`) | **checked**: equals the attributes the code interpolates, in all 64 |
| 0x84 | `SPI_VS_OUT_CONFIG` | **checked**: `(parameters - 1) << 1`; `0x80` (no parameter export) for the 4 depth-only pipelines |
| 0xa0 | `VGT_SHADER_STAGES_EN` | seen: the 32-lane bits are clear |
| 0xd0-0xec | `CB_BLEND0_CONTROL` to `CB_BLEND7_CONTROL` | seen: `0x80000000` blending off; `0xe5010504` reads as an ordinary alpha blend |
| 0x100-0x11c | eight words, one per render target (**guess**: formats or export state) | seen: `0x06000600` in all eight with no pixel shader |

Not found yet: the link from each vertex output to each pixel input
(`SPI_PS_INPUT_CNTL_n`), depth-stencil, rasterizer and render-target format state.

### Wave size

All these pipelines are 64 lanes wide: every program whose exec-mask instructions show a
width shows 64 (40 pixel shaders; vertex shaders show none), and the stage enables'
32-lane bits are clear. A 32-lane program counted earlier was a neighbouring record in
memory, not one of these. On a 32-lane GPU they need the translator's 64-lane forms
(see `docs/progress/shaders.md`, S1).

## Root signatures and bindings (second dump, 2026-11-26)

The second dump (`pipeline-dump-2`: 192 graphics and 74 compute calls, including 81
pipelines with a mesh shader) saved the root signature in description word 0 of each
call: 20 distinct, all version 1.1.

Matching every resource entry's `id` as a register number against a root signature's
ranges of the same kind (2,505 entries, 266 pipelines):

| Pipelines | Root signature in word 0 | Another of the 20 saved |
|---|---|---|
| 55 | fits every entry | |
| 52 | fits some or none | fits every entry |
| 157 | fits some or none | none fits every entry |

So the register reading holds (107 pipelines have a root signature that fits every
entry exactly), but **word 0 is not always the root signature the shaders were built
against**.

### Third dump: every root signature the title creates

`pipeline-dump-3` saved each root signature once at creation (`root.rs`), not only those
in word 0: 105 distinct, all version 1.1. The calls kept are the same as in the second
dump (192 graphics, 74 compute). Matching against all 105:

| Pipelines | Result |
|---|---|
| 55 | the root signature in word 0 fits every entry |
| 90 | another root signature fits every entry (52 with only 20 saved) |
| 119 | none of the 105 fits every entry |
| 2 | no resource entries |

Of those with a fit, 29 fit exactly one root signature, 26 two, 9 three, 6 four and 75
five or more: many root signatures share the same ranges.

The 119 fit most of their entries but miss a few, all **low register numbers**: SRVs 2,
5, 6 and 10, CBVs 1 to 3. For example, `1c8-00025` fits at best 5 of 9 (missing SRV 10,
SRV 2, and CBV 3 twice), `1c8-00036` 3 of 4 (missing CBV 1).

**Caution on the 90.** Many of the title's root signatures are bindless tables of 130 to
273 single-register ranges (registers 0 to about 400). A pipeline with a few low registers
fits several of them by chance, so "another root signature fits" does not show which one
the pipeline is used with.

**By the root signature in word 0:**

| Word-0 root signature | Ranges | Fits all | Fits some | Fits none |
|---|---|---|---|---|
| `3820771e5d3abcbb` | 1 (CBV 27, space 1) | 5 | 4 | 33 |
| `178be3dd624a4978` | 3 | 12 | 28 | 15 |
| `a24df02949e643dc` | 3 | 1 | 38 | 5 |
| 17 others | 2 to 273 | 37 | 83 | 1 |

Three tiny root signatures sit in word 0 of 141 of the 264 pipelines, and mostly do not
fit: placeholders, it seems. But large ones fail in part too (`b05e021e6c367421`, 205
ranges: all entries in 10 pipelines, some in 38).

**Conclusion so far:** the root signature in the description does not decide the
bindings. The console's driver fills each shader's table (the 0x41 entries' offsets) from
the root signature **bound when the pipeline is used**, it seems. This cannot be checked
from dumps: these pipelines fail to be created today, so the title never binds them.

**Checked, and wrong** (fourth dump, below).

### Fourth dump: the root signatures bound with each pipeline

`pipeline-dump-4`: the two methods succeed with a pipeline that draws nothing
(`pipeline::hand_out_native`), and each pairing of such a pipeline with the root
signature bound on its list is written to `bound.txt` (`pipeline::native`). In a few
minutes: 1,645 pipelines bound, 2,941 pairings, 134 root signatures; 1,181 pipelines
always with the same root signature, 104 with six or more.

Of the dumped pipelines that were bound in that run (28):

| Pipelines | Root signatures bound with them |
|---|---|
| 2 | every one fits every entry |
| 5 | some fit every entry |
| 21 | none fits every entry |

The title binds them with the same tiny root signatures that sit in their descriptions
(`3820771e5d3abcbb`, `178be3dd624a4978`, `a24df02949e643dc`). So no root signature holds
the registers.

**Reading now:** the bindings are positional. A shader reads one descriptor table, whose
address is in its first user SGPR, at the offsets its tag-0x41 entries give (dwords: 8 per
texture or UAV, 4 per buffer), which is what all 68 compute programs' code does
(**checked**, above). The title fills that table in that order and binds it as root
parameter 0; the root signature only has to declare a table. The `id`s are the shader's
source registers, labels only: they match a root signature only where both were made from
the same source (the 55 exact fits). A translation needs the offsets, sizes and kinds,
not the registers.

Side effect seen: with these pipelines accepted, the picture went black (the game kept
running, 4 fps): the title draws with them where it fell back to others when creation
failed. The switch is for diagnostics only.

The pixel stage of `1c8-00036` also shows two entry kinds not seen before: a tag-0x41
entry of subtype `0x0002` with id 500 (`0x1f4`) and flags `0x10904` (root constants?
root signature `08c452816c0c56a1` has constants at CBV 502), and a tag-0x42 entry with
class 3, the D3D12 number for samplers.

## What a translation needs that is still unknown

- Graphics: the vertex output to pixel input links, the input layout's fields, depth,
  rasterizer and render target state in block A, and the mesh shader's metadata.
- Header word 0x08 and the 0x42 entries' third byte.
- Whether root parameter 0 always holds the table, and what the `0x401` entry's words
  (`3`, `0x000b0004`) and the subtype `0x0002` entries (root constants?) say about the
  user data.

## How to look again

```powershell
$env:VICTORY_PIPELINE_DUMP = "$env:LOCALAPPDATA\VIctory\pipeline-dump"   # diagnostics build
```

The files are `<slot>-<n>.desc`, `<slot>-<n>-w<k>.bin` (the block whose pointer is word
`k` of the description) and `-p<k>.bin` (256 bytes at a pointer without a size).
`root-<hash>.rts` is a root signature as the title serialized it (every one created),
and `<slot>-<n>.root` names the one in that call's word 0.

Dumps taken so far (all of 2026-11-26, under `%LOCALAPPDATA%\VIctory`):

| Folder | Calls kept | Root signatures |
|---|---|---|
| `pipeline-dump` | first 64 of each method | none |
| `pipeline-dump-2` | first 64, every 256th, every graphics call with a mesh shader (64 each) | 20, those in word 0 |
| `pipeline-dump-3` | as `-2` | 105, every one created |
| `pipeline-dump-4` | as `-2`, with the pipelines accepted; `bound.txt` | 134 |
