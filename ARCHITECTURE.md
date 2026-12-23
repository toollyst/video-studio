# How Kopfkino is put together

One idea carries everything: **a project and a time go in, a picture comes out.** The same project and the same time always give the same picture, on every computer, in whatever order the pictures are asked for.

```text
apps/web            the page in the browser
packages/editor     the editor's screens: a folder for each panel, and `rooms.ts` says where it is seen
  src/bridge        the only place that knows how to reach the engine
crates/kino_wasm    the engine as the browser sees it
apps/cli            the program `kino`: the engine without a window
crates/kino_media   finished pictures and films as files; only `kino` uses it, not the browser
crates/kino_engine  the engine: where the two halves meet
  ├─ knows projects                 ├─ draws
  │  crates/kino_document           │  crates/kino_render
  │  crates/kino_commands           │  crates/kino_gpu
  │  crates/kino_evaluate           │
  │  crates/kino_session            │
  │  crates/kino_store              │
  ├── crates/kino_frame ────────────┤  what is where at one moment, the light, the camera
  ├── crates/kino_mesh ─────────────┤  shapes
  └── crates/kino_math ─────────────┘  time, space, arithmetic
tests/              projects, pictures, films and numbers that everything is checked against
xtask/              every development command
```

## The rules

`cargo xtask layers` checks these, and so does CI.

1. **Two halves.** One half knows what a project is and never touches the graphics card. The other draws and never sees a project file. They meet in `kino_engine` and nowhere else, in the words of `kino_frame`: a `Moment` says what is where, how it is lit and where it is seen from. This is why the file format can change without touching the drawing, and why most tests need no graphics card.
2. **Who may use whom** is written in [`crates/layers.txt`](crates/layers.txt). A new line there is a decision, so it gets looked at.
3. **One door to the graphics card.** Only `kino_gpu` names `wgpu`.
4. **One door to the engine.** Only `packages/editor/src/bridge` knows that the engine runs in a worker and how to talk to it. The screens can be replaced as a whole without the engine noticing. They show what the engine answers and keep no copy: whoever watches a question hears when its answer is another one.
5. **One way to change a project.** Every change is a command with a name in `kino_commands`, whoever asks for it: the page, a text file run by `kino`, a program. It is done as a whole or not at all, and it can always be taken back. What is being dragged only looks changed (`kino_session`) and becomes one command when it is let go. Playing a film changes nothing, so it is no command: `kino_session` says which frame it is at a time, and whoever asks brings the clock.
6. **The journal comes before the files.** `kino_store` writes every command into `.history/journal` before it is called saved. The files of the project follow later, and the journal says which commands each of them already holds. So a program that ends in the middle loses nothing.
7. **One core.** The browser and the desktop use the same Rust code. Nothing is written twice.

## Same everywhere

Sine and cosine from the standard library differ in the last bits between systems. After a minute of film that can be a visible difference. Calculations therefore go through `kino_math`, the linter refuses the others, and `tests/same-everywhere.txt` holds a number that Linux, macOS, Windows and the browser all have to arrive at.

Time is counted in flicks, whole numbers of 1/705,600,000 of a second. Every common frame rate and sound rate divides it, so nothing drifts.

## Tests

| What | Where |
|---|---|
| One function, or thousands of random inputs | next to the code, in `mod tests` |
| The engine as a whole, with pictures | `crates/kino_engine/tests/it` |
| The program `kino` | `apps/cli/tests/it` |
| Films, and whether `ffmpeg` agrees (skipped without it) | `crates/kino_media/tests/it` |
| The bridge, and the browser build of the engine | `packages/editor/tests` |
| The page in a real browser | `apps/web/tests` |

The desktop engine and the browser are checked against the **same** picture in `tests/images`.

All tests of a crate that live outside its code are one program (`tests/it/main.rs`). Each further program would be linked separately, which takes time and fills the disk.

## Keeping it small

- **On your disk:** debug information is cut to what a readable backtrace needs. `cargo xtask` clears `target` when Rust gets a new version, and when it grows too big.
- **In CI:** only main writes to the cache, and only what others made, not our own results. A change to texts alone skips everything but the check for private files and typos.
- **For visitors:** the engine and the page have a budget in `xtask/src/sizes.rs`. CI shows every file's size and stops when it is over.
