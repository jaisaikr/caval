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

Wave size: not stored where found so far. From the code's exec-mask instructions, compute
programs are 64 lanes wide where it shows (19 programs, none 32; 42 do not show).
Graphics: 37 show 64 lanes, 1 shows 32.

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

`id` reads as an HLSL binding, `(space << 8) | register`: `0x10a` is register 10 in
space 1, `0x1b` register 27 in space 0 (**guess**, consistent across all programs). A
resource is then found in the root signature by its range, as D3D12 does.

Tag 0x42, one per resource, same `id` as its 0x41 entry: first word bytes
`01, class, dimension(?), 00`, where class is 0 SRV, 1 UAV, 2 CBV (the D3D12 range type
numbers; **seen**), third word 1 (count, **guess**).

Static samplers are built in the code (literal sampler words), not listed.

## 0x1c8: graphics

Description (**seen**): word 0 root signature; 1-2 a 0x184-0x200-byte block (pipeline
state, **guess**); 3-4 a 0x50-0xbc-byte block starting with a 32-bit hash; then up to
three stages, each code (pointer, size) then metadata (pointer, size); an empty stage is
two (0, 0) pairs. Not mapped further yet.

## What a translation needs that is still unknown

- Wave size, for graphics (one 32-lane program seen) and to confirm compute is 64.
- Graphics: which stage each slot is, the stage inputs and outputs, and the pipeline
  state block.
- Header word 0x08 and the 0x42 entries' third byte.
- Whether the `id` reading holds against the root signatures the title passes.

## How to look again

```powershell
$env:VICTORY_PIPELINE_DUMP = "$env:LOCALAPPDATA\VIctory\pipeline-dump"   # diagnostics build
```

The files are `<slot>-<n>.desc`, `<slot>-<n>-w<k>.bin` (the block whose pointer is word
`k` of the description) and `-p<k>.bin` (256 bytes at a pointer without a size).
