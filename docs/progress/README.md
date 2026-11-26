# Progress tracking

Where this checkout stands on the way to a playable game, and what we work on next.
Test machine: Ryzen 9 7900, 64 GB RAM, RTX 3090 (24 GB), NVIDIA driver 621.40, Series S profile.

## End goal

The highest graphics fidelity the title can show, at a stable 30 fps.

## Priority order (the manifesto)

1. **Correct before fast.** The game must look as intended before any performance work.
   A change that makes a frame faster and a picture worse is not taken.
2. **Shaders first.** Every shader the title uses is translated for the PC's GPU and runs
   correctly. A shader that is dropped or wrong is a hole in the picture.
3. **Then the graphics API.** Every graphics call the title makes has a PC implementation.
   A call that is logged as "not implemented" is work to do.
4. **Then what the eye still sees wrong.** Visual bugs that remain once 2 and 3 are clean.
5. **Performance last.** Frame rate, memory and audio smoothness come after the picture is
   right. Findings are written down as we meet them and not acted on yet.

One exception to 5: a problem that stops us from testing (a crash, a device loss, a tool
that does not run on this GPU) is fixed when met, whatever its kind.

## Files

| File | Holds |
|---|---|
| [north-star.md](north-star.md) | The whole map: every workstream and task the project needs, with its state, and the milestones |
| [next-goal.md](next-goal.md) | The current milestone, how we know it is reached, the work in order |
| [shaders.md](shaders.md) | Every shader that is dropped, refused or suspect, and its state |
| [api-coverage.md](api-coverage.md) | Graphics calls and limits not yet carried to the PC |
| [visual-bugs.md](visual-bugs.md) | What looks wrong in the game, with the scene and the suspected cause |
| [performance.md](performance.md) | Measurements and ideas, parked until the picture is right |
| [log.md](log.md) | Dated entries: what was done, what was learned |

## Rules for these files

- A number is written with how it was measured (which run, which command). A guess is
  marked as a guess.
- An item is closed only when it was checked in the running game or by a named test.
- No game files, code or assets here (see [../asset-policy.md](../asset-policy.md)).
  Shader names and hashes, as the runtime's log prints them, are fine.
