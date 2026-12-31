# How Kopfkino is put together

One idea carries everything: **a project and a time go in, a picture comes out.** The same project and the same time always give the same picture, on every computer, in whatever order the pictures are asked for.

```text
apps/web            the page in the browser
packages/editor     the editor's screens: a folder for each panel, and `rooms.ts` says where it is seen
  src/bridge        the only place that knows how to reach the engine
packages/ui         fields, lists and marks that know nothing of the engine or the project
defaults/           what we put on top of the engine: names people choose from, and the numbers behind them
packages/api        what can be done, as types and a table; made by `cargo xtask api`
crates/kino_wasm    the engine as the browser sees it
crates/kino_wasm_media  what a page only fetches when it reads a picture or a sound, or writes a video
apps/cli            the program `kino`: the engine without a window
crates/kino_media   pictures and films as files. `kino` also encodes with it, a browser does that itself
crates/kino_assets  files that somebody brought along, made ready for the graphics card
crates/kino_audio   sounds as files (WAV, FLAC, MP3, M4A, OGG, OPUS), all that is heard at a moment added together, and AAC for films
crates/kino_engine  the engine: where the two halves meet
  ├─ knows projects                 ├─ draws
  │  crates/kino_document           │  crates/kino_render
  │  crates/kino_commands           │  crates/kino_finish   from light to the colors of a screen
  │  crates/kino_evaluate           │  crates/kino_shade    what surfaces do with light, as shaders
  │  crates/kino_session            │  crates/kino_gpu
  │  crates/kino_store              │
  ├── crates/kino_frame ────────────┤  what is where at one moment, the light, the camera, what is heard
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
5. **One way to change a project.** Every change is a command with a name in `kino_commands`, whoever asks for it: the page, a text file run by `kino`, a program. It is done as a whole or not at all, and it can always be taken back. What is being dragged only looks changed (`kino_session`) and becomes one command when it is let go. Playing a film changes nothing, so it is no command: `kino_session` says which frame it is at a time, and whoever asks brings the clock. Everything else that can be done has such a name too, also what only the page does, and every button carries its own as `data-do`. Every button of the page is a `<Do>`, which takes its text, its key and the reason why it is off from that name. What has to be so before it can be done is `when` in the same place. What a name needs, answers and is for is said once, beside the function (`define!`), and `packages/api`, `kino help` and the random tests come from that. A name keeps its meaning for good, and so does leaving out an argument: whoever wants another one takes a new name.
6. **The journal comes before the files.** `kino_store` writes every command into `.history/journal` before it is called saved. The files of the project follow later, and the journal says which commands each of them already holds. So a program that ends in the middle loses nothing. A file that something else left empty is made again from the journal. Where that cannot be done, it is named and never written over.
7. **Who saves is not who calculates.** In the browser the engine runs in one worker and saving in another, which the page starts and which outlives every engine. The engine says what to write in which order; the other one does just that and then says it is saved. When the engine stops, the next one gets from there what the last one did.
8. **One core.** The browser and the desktop use the same Rust code. Nothing is written twice.
9. **One engine, any number of pictures.** Every picture on screen is a view of the one moment the engine works out: as it is filmed, from above, or one thing alone (`crates/kino_engine/src/engine/views.rs`). They share what is on the graphics card. A second window has no engine and no project of its own: the page draws its panels there and hands its canvas to the engine it has.
10. **What takes long stands in a row.** In the browser every such thing is a job in `packages/editor/src/bridge/jobs.ts` and works in pieces of a few milliseconds, so what somebody does goes first. Whoever waits for the graphics card or an encoder never keeps the engine from others.
11. **The engine takes numbers, and does not know our names for them.** How many samples a point has is a number it is told, and it refuses only what no graphics card can do. That "Best" means four of them is our idea, so it is written in `defaults/`, a file that the page and `kino` read. Whoever makes a film can change every one of these numbers, on the page under "Defaults" and with `kino --defaults <folder>`. A number that stays in the code needs a reason why nobody can want another one: [`tests/numbers.txt`](tests/numbers.txt) has all of them, also those that should be open and are not yet.

## Surfaces and light

A paint says what a surface is like. It never sees a light. It is one text in WGSL whose function `surface` gets what the material says and gives back what it is like at one point, in the words of OpenPBR Surface 1.1. `kino_shade` first puts it into a small program of its own in which nothing about lights, cameras and pictures has a name, and only then into the one that draws. So a new light needs no change in any paint. Numbers never make a shader: a thousand materials of one paint share a single pipeline, and those with pictures on them a second one, so that surfaces without any do not pay for them. While the card still reads a paint, what has it is drawn in a simple way, and whatever is kept as a file waits for it.

## Files that somebody brought along

A picture stays exactly as it came. Its name is the SHA-256 of what is in it, `assets/9f/9f86….png`, so it is there only once and never changes, and the project says nothing but that hash. It is saved before anything points at it. What is made of it, each size half as large as the one before, lies in `.cache/` and can be thrown away at any time. When the browser has no room to save a project, these copies are removed and it is saved again.

A value of a surface that comes from a picture takes its place before the paint gets it. The same Rust code reads the files everywhere, so all computers get the same bytes: in the browser a worker for each picture does it, outside the engine itself. It is turned as the file says before its sizes are made, and each picture in a project says whether it is read that way: those from before stay as they lie. What a picture says about its colors is believed, `space` says otherwise, and where nothing is said it is a guess that is shown as one. Numbers and directions are never taken for colors.

What is made here and too big for a text, such as the points of a model, is in pieces of about 256 KB: `data/<id>.json` says which ones in which order, and each piece is a file in `assets/` too, `9f86….part`. A change writes only the pieces that are different. First they are on the disk (`Store::put_parts`), and only then a command swaps their hashes (`data.swap`). So a step in the history is a few hashes, however much it changed, and taking it back writes no piece. What is in a file is compared with its name whenever it is read. How a piece is written is said by its first byte, and where the data was cut by the lengths in the record: both can change without a new format.

## Shapes

A shape is kept as it was made (`kino_mesh::Model`): faces with any number of corners, edges about which something is said, and any number of ways to lay it flat, colors, groups, parts, bones and expressions. The number of a point, a face or a corner is its place in its list. Everything else points at these numbers, so reading, writing and drawing never change the order. What a graphics card draws is made from it (`Model::draw`) and can be thrown away. It comes with lists that lead from every point and triangle back to the numbers of the shape, and whoever puts it into another order changes these lists too.

As a file (`crates/kino_mesh/src/file.rs`) it is a list of lists, each with a name, what its rows are of and what sort of numbers they are. For something new about a shape, add a field to `Model`, a line to `known`, and write it after all others. That needs no new version: an older program keeps a list that it does not know, and writes it again. `pieces` says where to cut the file, so that a point that moves changes one piece.

## From light to colors

Everything is calculated with how much light there is, in the primaries of ACEScg, and a scene is drawn into a picture of its own that can hold any brightness. `kino_finish` makes the colors of a screen of it: first what the film says about brightness, white, strong colors and contrast, then its color transform. A film says which version of a transform it uses, and a formula that changes gets a new version, so a film looks the same forever.

What has to keep its colors, such as the one color behind everything, does not go through this. So the order is: light, finish, and then whatever keeps its colors, drawn onto the finished picture.

A film can change its colors in more steps than these. Whoever makes one of them work keeps to this order: `gradeBefore` of the section, `grades` of the shot, `gradeAfter` of the section, `grade` of the film, `grades` of the film, `output` of the film.

## Several films in one project

What belongs to a film lies in its folder: `films/<id>/` has the film, its shots, transitions, layers, markers and sounds. So nothing that is done in one film writes a file of another. Scenes, what is said in them, scores, editions, approvals, notes and tasks belong to the project, and any film can point at them.

What goes along with something has an anchor. To hold on to a moment of what a shot shows, `to` is `map`, `of` is the shot, and the offset counts from where the shot began before anything was cut off, so it stays with the picture when the shot is trimmed.

## Fields that come later

What an older version wrote opens as it was, and what a newer one wrote is never lost. For that, whoever adds a field to a record in `kino_document` keeps to this:

1. It has a usual value and is not written while it has that. The format still gets a new number, because an older version would show the project without it.
2. What sort of thing something is (`kind`, `verb`, `to`, `how`) is a text. One that nobody knows here is kept, not refused.
3. What can be one of several things is one group with a field for each.
4. Neither the type nor the usual value ever changes, and the name of a field that is gone is not used again.
5. `id` is only what a record calls itself. To point at another one, say `of`, `placement` or `entity`.

There are more than a hundred records, and there will be many more, so whatever is there again for each of them makes the engine larger. `record!` gives a record a list with the names of its fields and a way to each value; reading, writing and changing one alone are functions that are there once, for a `dyn Record` or a `dyn Field`. A table of records is a `Kept`, which only knows where they are, and not a `BTreeMap`, which has them in it and is there again for every type. Only the parts and materials of an entity are in one, because all of them are looked at after every change.

`=> asleep` in `record!` marks a field that is kept and does nothing yet. Whoever makes it work takes the mark away. `project.sleeping` lists all of them in a project.

An entity is one file, `entities/<id>.json`, however many parts it has. What would be too long in it, or is easier to edit alone, is beside it:

```text
entities/<id>/<code>.wgsl          the text of a program, exactly as it was written
entities/<id>/placements.jsonl     what stands inside a group
entities/<id>/motion/<id>.json     how one of those moves
```

Each of these files is a record of its own (`Place`), so a change and the journal never deal with half a file. An entity of a kind that nobody here knows is kept as it is and shown as a grey box.

## When a format or a formula changes

Every sort of file has a number of its own, `scene/1`. `crates/kino_document/src/shapes` has what each looked like under each number, and a test fails when one looks different and has no new number. Then, in this order:

1. Raise it in `version_of` (`files.rs`).
2. Write the step from the old number in `old/<kind>_<old number>.rs`. It works on JSON and calls nothing that can change later: no records, no constants. After a new field, it does nothing.
3. Put a project of the old number into `tests/projects/format-<n>`, unless one is there.
4. `cargo xtask test --accept` writes the new shape and where everything is in the new project.

An old file is only read. The first change writes all of them in the new format and keeps the old ones in `.history/old`. What a newer version wrote can be looked at and not changed.

A formula that says where something is never changes, not even to correct it: old films would look different. A better one gets the next number in `calc.rs` and stands beside the old one. New projects begin with it, and all others stay with theirs until somebody runs `project.setCalc`.

Steps, shapes, the `format-` projects and their lines in `moments.txt` stay as they are for good. `cargo xtask formats` looks after that.

## Kept inside the browser

A project that nobody gave a folder is kept in the private files of the browser, below `kino/`:

```text
last.a, last.b                    which project opens by itself
projects/<id>/table.a, table.b    which part is which file of the project
projects/<id>/parts/<number>      the contents; a number is never used twice
```

Nothing there is renamed. A change writes new parts and then the table, into the one of its two files that is older. Each begins with the SHA-256 of the rest, so one that was cut off is seen, and the other one still counts. Parts are only removed when neither table names them. One page at a time has a project, by a Web Lock. With several pages open, the one in which something was done last says which project opens by itself the next time. The others hear that and tell that theirs does not.

The list of projects only reads, so that another page can go on writing. Opening a project makes its journal shorter, and that is only written together with the next change: whoever just looks at an old project does not make it a new one. The table of a copy of the example that nobody changed says which example it is, so that it is opened again instead of making one more.

"Saved" means that `flush()` came back. That is enough when the page or the browser is killed. When the power goes, it is as good as the browser's `flush()`.

| | Chromium | Firefox | Safari |
|---|---|---|---|
| Tried here | yes: killed pages, no room, stopped engines | not run here, from its source and documents | not run here, from its source and documents |
| `createSyncAccessHandle` | since 102, only in workers, one per file | since 111, the same. Not in private windows | since 15.2, the same. Private windows: it was so in 2022 that it does not work |
| What `flush()` does | `fdatasync`; on a Mac `F_BARRIERFSYNC`. The name of a new file can still be lost with the power, so the older table is kept with its parts | `fsync`, on Windows `FlushFileBuffers` | `fsync`, which on a Mac may come back before the disk has it |
| `persist()` | decides by itself | asks the visitor | decides by itself |
| Writing to a folder of the visitor | yes | no | no |
| When it throws things away | when the disk is short of room, the site not used for longest first | the same | the same, and after 7 days of use without a visit to the site |

Chromium always says that 10 GB more are free. Whether there is room is only known when a write fails.

## Same everywhere

Sine and cosine from the standard library differ in the last bits between systems. After a minute of film that can be a visible difference. Calculations therefore go through `kino_math`, the linter refuses the others, and `tests/same-everywhere.txt` holds a number that Linux, macOS, Windows and the browser all have to arrive at.

Time is counted in flicks, whole numbers of 1/705,600,000 of a second. Every common frame rate and sound rate divides it, so nothing drifts.

## Tests

| What | Where |
|---|---|
| One function, or thousands of random inputs | next to the code, in `mod tests` |
| Whole projects, shaken with random commands, undo, reopening and kills. What fails prints its seed and the few commands that still do it; the top of the file says how to do a seed again | `crates/kino_engine/src/tests/shake.rs` |
| The engine as a whole, with pictures | `crates/kino_engine/tests/it` |
| The program `kino` | `apps/cli/tests/it` |
| Films, and whether `ffmpeg` agrees (skipped without it) | `crates/kino_media/tests/it`, `apps/web/tests/export.spec.ts` |
| Sounds, and whether `ffmpeg` agrees | `crates/kino_audio/src/tests.rs`, `apps/cli/tests/it/sound.rs`, and what is written as AAC in `crates/kino_audio/src/aac_write_tests.rs` |
| The bridge, and the browser build of the engine | `packages/editor/tests` |
| The page in a real browser | `apps/web/tests` |

The desktop engine and the browser are checked against the **same** picture in `tests/images`.

All tests of a crate that live outside its code are one program (`tests/it/main.rs`). Each further program would be linked separately, which takes time and fills the disk.

## Keeping it small

- **On your disk:** debug information is cut to what a readable backtrace needs. `cargo xtask` clears `target` when Rust gets a new version, and when it grows too big.
- **In CI:** only main writes to the cache, and only what others made, not our own results. A change to texts alone skips everything but the check for private files and typos.
- **For visitors:** what comes before the first picture and everything together each have a budget in `xtask/src/sizes.rs`, which is only raised by the change that needs it, with the reason beside it. Whatever is large and not needed at once goes into a later part, like `kino_wasm_media`, which the page fetches by itself. The panels that the first picture does without are all in `packages/editor/src/later.ts`, which the page gets right after that picture, and after a film that begins by itself has begun. Whatever is pressed before that and needs one of them is done as soon as they are there. CI shows every file's size, how much of the engine each crate is and how much a record costs, and stops when it is over.
