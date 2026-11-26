# Performance (parked)

By the manifesto this is worked on after the picture is right. Until then this file
only collects measurements and ideas, so they are not lost.

Target: a stable 30 fps (33.3 ms a frame).

## Measurements (2026-11-26, RTX 3090, Series S profile, diagnostics build)

| Scene | Capture | In game | GPU work alone (replay) | Draws |
|---|---|---|---|---|
| Boat, sunny | capture-2 | 51 ms (20 fps) | 46 ms | 3,813 |
| Highway driving | capture-3 | 131 ms (8 fps) | 47 ms | 8,059 |

Replay: `victory replay <capture> --loops 3 --no-restore --timing detailed`, median.
The replayed pictures differ from the recorded ones (29 dB highway, 14 dB boat), so the
GPU times are approximate.

What they say:

- The GPU's own work is about the same in both scenes, and already over the 33 ms target.
- The open world loses about 84 ms a frame outside that work: CPU-side tracking of what
  the title writes, sending it to the card (1.4 GB a frame against 0.8 GB), lists on
  other queues (4,200 a frame, not in the replay), and a card over its memory budget.

Where the 47 ms of GPU work goes (highway): mesh draws 12.5 ms, compute 18.3 ms,
ordinary draws 4.8 ms, uploads 3.0 ms, the runtime's own compare and clamp passes 2.5 ms.

Memory: the process holds 42-46 GB; the card 23.3 of 24 GB.

## Ideas, not started

- Break down the 84 ms in the live game (the replay cannot see it).
- Video memory: why 24 GB is full for a console title, and what holds it.
- Play with the release build and without the recorder (3-10 ms a frame).
- `VICTORY_PIPELINE_BOOK=1` then `victory warm --used` after each driver or build change.

## Audio (also parked)

Crackling and stutter in heavy scenes. No audio warnings in the log. The XMA decoder
thread wakes every 2 ms to fill 2.7 ms blocks (`audio.rs:696`) at normal thread
priority, and the process was seen at Normal priority although the runtime sets Above
Normal at start: something resets it. Ideas: a higher-priority decoder thread, more
buffer, find what resets the priority.

## Done

| What | Result |
|---|---|
| Pagefile 4 GB to 32-64 GB | Commit limit 66.9 to 94.9 GB. The runtime no longer has to hold back texture prefetch at 4 GB of headroom. Effect on frame time not measured yet |
