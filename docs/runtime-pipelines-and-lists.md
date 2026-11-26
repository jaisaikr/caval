# Pipelines, dropped draws and list state in the runtime

How three parts of `victory-gpu` work, as read on 2026-11-26 while adding the native-code
pipeline experiment (`docs/native-pipelines.md`). Line numbers drift; the names are what
to search for.

## 1. Pipeline objects: creation and hand-out

All in `crates/victory-gpu/src/pipeline.rs` unless noted.

**The object.** `struct Pipeline` (`#[repr(C)]`) is what the title holds:

| Field | Holds |
|---|---|
| `object` | the common header: function table, bits, reference count (`object.rs`, `Object`) |
| `packet` | 32 bytes at offset `0x10` (asserted), left zero; titles copy it inline |
| `shaders` | each used stage's container (`Arc<Shader>`, shared by content hash) |
| `bound` | whether a list has bound it yet (its shaders are logged then) |
| `host` | `Arc<make::Pending>`: what its host pipeline is made from, and the host pipeline once made |
| `builder` | one of the ray-tracing structure builder's stages |
| `native` | method and call number for pipelines from native code; 0 otherwise |

**Creation paths** (device methods; slots in `device.rs`, `FUNCTIONS`):

| Device slot | Function | Description it takes |
|---|---|---|
| `0x50` | `create_graphics` | root signature, then vertex, pixel, domain, hull, geometry bytecode (`GraphicsHead`) |
| `0x58` | `create_compute` | root signature, compute bytecode (`ComputeHead`) |
| `0x1f0` | `create_compute_x` | compute plus console extensions, which are ignored |
| stream | `create_stream` | a stream of subobjects; the console numbers amplification and mesh 23 and 24 (PC: 24, 25); unknown subobject types stop the walk with a warning |
| `0x1c8`, `0x218` | `device.rs`, `unknown_pipeline` | native GFX10 code; fail with `E_NOTIMPL`, or with `VICTORY_PIPELINE_DUMP` (diagnostics) succeed through `hand_out_native` |

Each path collects the stages' containers (`copy`) and ends in **`hand_out`**, which:

1. makes `make::Pending::new(shaders, graphics)`: a key from the stages, their hashes and
   the graphics state (`describe()`), whether it is a pass over the screen or an
   opening-scene input, and `left_out` (a reason to never make it, e.g. ray-tracing
   resolve shaders without the BVH builder);
2. notes it in the pipeline book (`pipeline/known.rs`, `known::note`);
3. may start it at once (`make::early`): if an earlier run drew with it, or it is a
   confirmed opening-scene producer;
4. registers ray-tracing builder stages with `BUILDER`;
5. boxes the `Pipeline` and hands it out with `object::hand_out`.

**Host pipelines are made at first use, not at creation** (decision 0007). The title
creates some 60,000 pipelines in its first 20 seconds and draws with a few dozen.
Translation and the driver's compile take from milliseconds to seconds each.

`hand_out_native` builds a `Pipeline` with no shaders and a `Pending` made by
`Pending::never(reason, key)`, which sets `left_out`, so nothing ever tries to make it.

## 2. Draws and dispatches without a host pipeline

**Asking for the host pipeline** (`pipeline/make.rs`, `ready`), at a draw or dispatch:

1. `left_out` set: none, at once.
2. Not made yet: queue it (`start(p, REQUESTED)`) for the worker threads, and wait for it
   within the frame's budget (`wait`).
3. Return what was made: `Some` host pipeline, or `None` if making it failed (a stage did
   not translate, or the driver refused it).

Budgets, per title frame over all threads:

| Switch | Default | For |
|---|---|---|
| `VICTORY_PIPELINE_WAIT_MS` | 500 ms | all pipelines |
| `VICTORY_SCREEN_WAIT_MS` | 10 s (below the title's 30 s watchdog) | passes over the screen, which fill one-off tables such as lighting |

Past the budget, the draw goes ahead without it, and is dropped. A pass the title runs only
once whose pipeline was not ready is lost for the whole run (`make.rs` header). This is
why a cold-cache run can miss lighting.

**Where they are dropped** (`draw.rs`, e.g. `State::dispatch`; draws likewise):

- `pipeline::is_skipped` (diagnostics: shaders skipped on purpose with a switch);
- a ray-tracing builder stage while the builder is off: its stages run all or none;
- `pipeline::host_pipeline` returns `None`: logged once
  (`a dispatch without a host pipeline dropped`), counted in `DROPPED`, and with
  diagnostics noted by reason (`pipeline::note_drop`, reason from `make::missing`: the
  untranslated stages, "refused" or "being made").

The counts reach the periodic frame line in `host.rs`:
`dropped N without a host pipeline (M being made)`.

## 3. Root signatures and list state

### Root signatures (`root.rs`)

`struct RootSignature { object, blob }`: the title's serialized root signature, kept
unchanged. `create` (device slot `0x80`) copies the bytes and hands out the object.
`serialize`, `serialize_versioned` and `create_deserializer` pass through to the host.

**The host never uses the title's root signatures.** Each host pipeline carries its own
root signature from translation (`HostPipeline::root`); a draw sets it on the host list
when it changes (`draw.rs`, `host_roots`). What crosses from the title is the root
parameter *values*: tables, constants and root views, kept per list in `draw::State`
(`graphics` and `compute`, `Vec<Root>`) and laid out for the host pipeline at the draw.

Diagnostics helpers: `root::blob_of(this)` returns the blob if `this` is one of our root
signatures (its first word is this kind's function table); `root::dump(blob)` saves it
under `VICTORY_PIPELINE_DUMP` as `root-<hash>.rts`.

### The title's list calls

Command list methods are tables of function pointers (`list.rs`): `METHODS` and
`MORE_METHODS` list `(slot, function)`; `list_table(newer)` fills a 160-slot table;
`newer_slot` moves every slot from 59 (`0x1d8`) on by two for newer titles, whose lists
have two more console methods before `ExecuteIndirect`.

Relevant slots:

| Slot | Method | Function |
|---|---|---|
| `0xc8` | SetPipelineState | `title_set_pipeline`, then `set_pipeline` |
| `0x100` | SetDescriptorHeaps | `state::heaps` |
| `0x108`, `0x110` | Set{Compute,Graphics}RootSignature | `compute_root_signature`, `graphics_root_signature`: nothing on the host; noted with diagnostics |
| `0x118`-`0x170` | root tables, constants, CBV/SRV/UAV views | `state::*` |
| `0x3f8` | DispatchMesh | `state::dispatch_mesh` |

`set_pipeline` logs the pipeline's shaders the first time a list binds it
(`pipeline::bound`) and stores it in the list's `draw::State` (`with_state`, under the
list's lock).

### Two kinds of list

**Run at once** (default): each call runs on the title's thread, through `with_state`,
into the list's `draw::State` and the host list.

**Written down** (`VICTORY_THIN=1`, on in the launcher; `list/thin.rs`): a call appends
its arguments, and copies of what they point at, to a stream of words on the title's
thread. Threads of ours later run the stream in order through the same functions, on a
list of ours the title never sees (`Recording::back`). The title made 45,000 to 60,000
list calls a frame; translating them inside the calls took most of its frame.

- The thin table is the other one with the recording methods replaced (`thin::table`:
  `list_table` then `MINE`). Slots that `MINE` does not replace, such as the root
  signature setters, come from the base table and run at once on the title's thread.
- Simple calls are declared once in `plain!`: the recording function, its run-time
  counterpart and their arguments.
- **For anything that must see the title's own order and list:** hook the title-facing
  entry in both tables (as `title_set_pipeline` does in `list.rs` and `thin.rs`), not
  the run-time function. In thin mode, `list::set_pipeline` runs later, on another
  thread, with our list's pointer, not the title's.

## Where this was used

`crate::pipeline::native` (diagnostics) records, per title list, the root signatures and
pipeline set last, from the title-facing entries above, and writes each pairing of a
native-code pipeline with a root signature to `bound.txt`. Findings: `docs/native-pipelines.md`.
