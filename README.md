# Kopfkino

**Film what's in your head.**

**▶ [Try it in your browser](https://toollyst.github.io/video-studio/)**: the newest version, nothing to install. It draws with the graphics card, so use a recent Chrome or Edge.

[한국어](README.ko.md)

*Kopfkino* is German for the movie that plays in your mind (*Kopf*, head + *Kino*, cinema).
This project is an open-source tool for getting that movie out, from the first idea to the finished video, in one place.

> **Status: just started.** Whoever opens the page for the first time sees a short film play that was made with it, and can change it right there; a button opens it again as new. The skeleton stands: boxes, balls and planes are drawn in the light of one sun through one camera, the same picture in the browser and on the desktop. A new project has a camera and a shot from the start, with a floor, a sun and a sky or with one plain color, a set of things can be put into a scene, and the size and frame rate of the film can be changed. A project folder can be opened: its film plays from shot to shot, without sound, or can be gone through frame by frame, and its scenes are drawn at any moment you pick, with things and cameras moving along their paths, and its entities and scenes are listed. Its shots stand in a strip, each with a small picture, where they can be added, moved, copied, switched off and taken out while every other shot keeps its number. While the film plays, the keys 1 to 9 cut to another camera of the scene, and a shot can be cut in two and joined again. Every step of the work has its own room on the page, with the picture always in view; the room for sound is still empty. Light is calculated as light and becomes the colors of the screen at the very end, in one of three ways picked for the film, and its brightness, contrast and warmth can be changed. A small picture shows the same moment from above or one thing alone, and a second window can show only the picture, the timeline or the library. Boxes, balls, planes, suns and cameras can be made there, named, put into a scene, moved, turned, scaled and colored, one can look around freely and place a camera right there, and the whole project can be downloaded as a zip. Things can be pressed and dragged right in the picture, and told to be somewhere at a moment of the film, which makes them move there. Sizes, colors, brightness, lenses and whether something is seen can change with time in the same way: each moment gets its own value, and the way between them is smooth, even, a jump or shaped by hand. The path of a move can be bent, given corners or shaped by its handles there too, while its points keep their times. When it gets to each point, how long it stays there, and how long it takes or how fast it goes in between can be typed as numbers, and the path stays as it is. While it moves it looks where it goes, stays turned as you placed it, or keeps looking at something else in the scene, and it can be turned with its path or alone, and leaned without lifting its path off the ground. Each of its three angles stays as you typed it, also past a full turn, and can change with time by itself. Each thing has a time of its own: it can come later, go faster, slower or back, hold still for some frames or move only every other frame, while the camera and all else go on. One thing can go along with another when it is dragged onto that in the list, without a jump at that moment, and still move by itself in there. Layers can lie on a motion: they add to what is below, turns too, or cover it without changing it, and each can be switched off, weighed and locked. A camera can ride a dolly, stand on an arm and a head that looks at things, be held in a shaking hand and be put right at the end, and each of these five can be switched off alone. A camera, or anything else, can follow something: from behind, from beside or as it stands, a little late, exactly or ahead, and from any moment on something else. All that moves something can be given to others at once, from where each of them stands or in the same place, and turned around in time, mirrored, made longer, moved later or taken away. The whole film can be downloaded in its own size, as a video without sound or as pictures, and it says which picture files could not be used. Everything that takes long waits in one list, one after the other, where it can be paused, moved and canceled while the work goes on. For the thing that is chosen, the library says how many points, faces and parts its shape has. So far only plain shapes are shown, but each can be as rough or shiny, metallic, coated and glowing as you say, and each of these can come from a picture instead (PNG, JPEG or WebP), such as bricks or wood, where a photo from a phone stands upright by itself, with what its numbers mean as colors shown and open to change. All of that can be undone: step by step, by going through a list of what was done, or one thing alone, and the list says how much is kept for that. Everything done is saved right away inside the browser and is still there after a crash, or in a folder of yours in a browser that can write to one. A project that is open in two tabs is edited in one of them, while the other shows what is done there and has a button to go on in it instead. A file of a project that was left empty is named, and made again where the history still has it. The browser may throw it away when it runs out of room. A list shows the projects that are kept there and opens any of them again as it was left, with its history. A project can hold several films, such as the film and its trailer, each with its own shots, size and frame rate. Every single value of a scene or a film can be seen as it stands in the files and changed there, what does nothing yet says so, and a value that nothing can have, such as a light below zero, is refused with the reason. So can the parts of a thing, what was done to it and its materials, and who made it and under which license can be written down; a kind of thing that is not known yet stands there as a grey box with its name. A damaged project still opens: a list says what is wrong in it and what to do about it, nothing that cannot be read is thrown away, and `cargo run -p kino_cli -- check <folder>` says the same with file and line. A project from an older version opens as it was, and one from a newer version can be looked at but not changed. Everything that can be done has a name: Ctrl+K (⌘K on a Mac) finds and does any of it, also by the words of other tools or by the first consonants of its Korean name, and tells why something cannot be done now, and `cargo run -p kino_cli -- help` says what each one needs. On the desktop a text file of commands can make a whole project (`cargo run -p kino_cli -- run <folder> <file>`), and the frames of its film can be written as PNG pictures (`cargo run -p kino_cli -- pictures <folder> -o <folder>`). The film also comes as one MP4 without sound (`cargo run --release -p kino_cli -- video <folder> -o <file.mp4>`).

## How it will work

1. Make something: a character, a robot, a title, a drawing, a glass of water.
2. Give it a name and drop it into a scene.
3. Pin down everything that should stay put.
4. Move it, and the camera, over time.
5. Shoot.

Dialogue, sound effects, music, subtitles, colour and editing happen in the same place.

## What we are building

- **Anything can go in.** 3D, 2D, text, photos, charts, hand drawings. A video does not need a 3D world.
- **Three ways to bring material in.** Use an asset you have, adjust one that comes with the tool, or write it from scratch in code. After that, everything is handled the same way.
- **Any length.** A few seconds or a whole film. It ends where you stop.
- **Made for people who make videos**, not for people who make games, even though there is an engine underneath.
- **Our own engine**, written from scratch for video. The same core runs in the browser on the GPU and as a native desktop app.

## What it is not

- Not an AI video generator. You place, move and shoot everything yourself.
- Not an editor for footage you have already filmed, although footage can be used as material inside a scene.

## Taking part

Ideas, questions and "could it make this?" examples are welcome as [issues](https://github.com/toollyst/video-studio/issues). See [CONTRIBUTING.md](CONTRIBUTING.md) for how to build it, and [ARCHITECTURE.md](ARCHITECTURE.md) for how it is put together.

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.
