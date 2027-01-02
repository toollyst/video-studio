# What the editor has to do

These tests use the page as a person does and look at what comes out: the picture, the film, the file. They say what somebody wants and not where its button is, so they also fit an editor that is made anew.

| Files | What they hold |
|---|---|
| `*.spec.ts` | What has to be true. No selectors here |
| `editor.ts`, `a-editor.ts`, `bc-editor.ts` | What a person can want from an editor |
| `today.ts`, `a-today.ts`, `bc-today.ts` | How the page of today does it. **A new editor needs only new ones of these** |
| `app.ts`, `a-app.ts`, `bc-app.ts` | The editor for each test, and how a picture is judged |
| `actions.ts`, `a-actions.ts`, `bc-actions.ts` | All actions that change a project, for the chains and pairs |
| `HANDOFF.md`, `NOTES.md` | How the testing is done and how it goes on; what is open, what is meant that way, what was never tried |
| `tools/` | Helpers to run a few tests on GitHub, to repeat them, and to read what came out |
| `not-tested.json` | Functions that no test uses, each with the reason. The list of all functions is `packages/api/src/table.ts` |

## Running them

```bash
pnpm run build
```

```bash
pnpm run editor
```

- `KINO_PAGE=https://toollyst.github.io/video-studio/` tests the page that is online.
- `KINO_CARD=1` uses the real graphics card.
- `KINO_PAIRS=1` does every action after every other one. That takes hours.
- `KINO_EVERY=1` lets `every.spec.ts` also use what appears because of a control. That takes hours too.

On GitHub the workflow "Editor" shares them among ten machines and writes one summary. `seconds.json` says how long the tests take, so that every machine gets as much to do. After many new tests, take `report.json` of a run and bring it up to date:

```bash
node test/editor-e2e/took.ts report.json
```

## When one fails

- **An error that is known** has `known(number of its issue)` right before the claim that is wrong. It counts as expected. When the issue is repaired, the run says so and `known()` goes.
- **An error that is new** gets an issue first, and then `known()`.
- **A picture** is judged after 1, 10 and 40 steps, not only after the first: a view can be good at first and useless later.
