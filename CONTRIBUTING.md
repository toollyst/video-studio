# Contributing

Thank you for your interest. Kopfkino has just started: the skeleton is there, and the parts that make videos come next.
English and Korean are both welcome. 한국어로 쓰셔도 됩니다.

## What helps now

- **Ideas**: something you need when you make videos and cannot do well today.
- **"Could it make this?"**: describe a video, in a sentence or two, that a tool like this should be able to make.
- **Questions** about anything that is unclear.

Please open an [issue](https://github.com/toollyst/video-studio/issues).

## Building it

You need [Rust](https://rustup.rs), [Node](https://nodejs.org) 26 or newer and `pnpm` (`npm install --global pnpm`). Then:

```bash
cargo xtask setup
```

It says what is still missing and how to get it. After that:

```bash
cargo xtask dev
```

opens the page. `cargo xtask` alone lists every command. Before you send a change, run:

```bash
cargo xtask check
```

```bash
cargo xtask test
```

- **A picture changed?** The test says where the old and the new one are. If the new one is right, run `cargo xtask test --accept` and commit it.
- **The `target` folder** is kept in check for you. It is cleared when Rust gets a new version, because nothing old can be used then, and when it grows over 6 GB.
- **A new command, or another argument?** Say it once with `define!` in `crates/kino_commands`, then run `cargo xtask api`. The types of the web side, `kino help` and the random tests follow from there.
- **How long did the tests take?** Every run on GitHub says so in its summary, and warns about a test that newly needs more than ten seconds. After `cargo xtask test` it is `cargo xtask times target/nextest/default/junit.xml`. Tests that may be slow stand in `tests/slow.txt`.
- **What visitors download** has two budgets in `xtask/src/sizes.rs`. What comes before the first picture never gets more: move something into a later part, or make it smaller. For everything together, raise the number if your change needs it and say why.

## When you send a change

- Open an issue first for anything larger than a small fix, so nobody does work that cannot be merged.
- Send only what you wrote yourself or have the right to share. Do not copy code from projects with a different license (GPL code, for example), and do not include models, sounds, fonts or footage without a license that allows it.
- Sign off your commits with `git commit -s`. This states that you agree to the [Developer Certificate of Origin](https://developercertificate.org/).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as in the [README](README.md#license), without any additional terms or conditions.
