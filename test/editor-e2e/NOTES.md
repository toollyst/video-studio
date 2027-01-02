# Notes for whoever goes on testing

State of 2 January 2027. The newest version tried is `526e74a3` (demo page of 2 January, 00:16 GMT). `README.md` says how the tests are run. These notes say what is known beside them.

"By hand" here means: with a real browser and mouse and keys, on the demo page, on Linux without a graphics card. Nothing here says anything about speed.

## 1. Open issues

Nobody has answered these yet, unless it says so. The last word is then the issue itself, and we wait for an answer: repaired, meant that way, or not now.

| Issue | What it is | Waiting for | Test |
|---|---|---|---|
| #316 | Two new boxes at the same place: the second is chosen, but pulling it in the picture does not move it | answer | `a-16-found` |
| #317 | "It looks where its path goes" stays after "As placed", and "Turn it by hand from now on" then does nothing | answer | `a-16-found` |
| #320 | "Clear: stay here" with a locked layer: the message has an id and not the name | answer | `a-16-found` |
| #321 | "x only here", "y only here", "z only here" do nothing: "seed" is missing | answer | `a-18-groups` |
| #322 | "Make one of these" cuts what goes along with a marker, and nothing says so | answer | `a-18-groups` |
| #323 | "Take apart" of a tilted or unevenly sized group turns what looks along its path or at something. The page says it only for the thing with the path | answer | `a-18-groups` |
| #324 | "Drop before" pressed twice at once drops twice | answer | `slip` |
| #325 | Pulling a shot that runs backwards: the page says "earlier" and shows what is later | answer | `slip` |
| #326 | "Take the part out": what looks where it goes stays turned after the last point too (left of #305) | answer | `time` |
| #327 | "Add time here" with 0.7 seconds and the same taken out again: another shot is one frame shorter (left of #308) | answer | `time` |
| #328 | A copy made by "Duplicate an entity" of a group shares what is in it | answer | `a-18-groups` |
| #329 | Deleting the entity of a group leaves its scene in the project | answer | `a-18-groups` |
| #330 | Our mistake. Two presses in the list begin to name the thing, as for everything. We asked to close it | being closed | none needed |
| #331 | Keys of a line: Ctrl or Shift and a press chooses only the last one. The developer said in #314 that it is known and the repair comes with the next update | that update. Then try Ctrl and Shift by hand, answer there, and take `known(331)` away | `bc-lines`, `held` |
| #332 | A press right after a typed value is lost: boxes to tick, rows of the list, and buttons when the mouse moves by 6 points (left of #314) | answer | `held` |
| #333 | A project made with a way of calculating whose name is not known here opens without a word. Asked whether it is meant | answer | none |
| #334 | With 865 projects in the browser a new one is called "Untitled 1" again after each visit. Good with 40, 80 and 150. Asked whether it is meant | answer | none, it needs hundreds of projects |
| #335 | Buttons that delete a sound, track, marker or shot, pressed twice at once: the page shows an error with an id. Asked whether it is meant | answer | none. It would prove that no message with an id comes |
| #336 | Trim with the keys: "Cut before" at the first cut and "Cut after" at the last one are on and do nothing | answer | `quiet.json` holds it as an entry with the number. Take the entry away when it is repaired |
| #337 | Color: the message about a refused value is gone as soon as another field takes a value. Asked whether it is meant | answer | none |

Closed, but still to be seen: #318, dark corners in an 8K photo are much weaker than in 4K. It is decided and not made yet (`photo`, `known(318)`).

## 2. Meant that way, or not now

Please do not file these again. "Later" means that it is on the developer's list and the issue is closed until then. Where a test has `known()` for it, the test says when it is made.

Looking and choosing:
- #296 The wheel away in the example ends ten times as far as the scene is large, and the way back leads somewhere else. "See all" brings one back.
- #233 "Aim" may take the camera of the shot under the ground. Looking around may not.
- #247 The picture in the second window is only there to look at. Later.
- #230 Ctrl and a press on a bar adds its row, not the bar.
- #274 Two markers at one moment lie over each other in the timeline. Later.
- #285, #286 Escape does not give up pulling an edge between panels, or the ruler. Later.
- #198 After a reload room, film, moment, guides and small picture are as at the start. Later, kept by the browser and not in the project.
- Pulling with the left button where nothing is chosen draws a box. Looking around is the right button.
- A name in the plan is only shown once for each small area, the most important one first.

Fields and words:
- #241 "Find" does not know the words of many buttons. Later, when all names are gone over.
- #249 "Saved" speaks of what was entered, not of what is being typed. Later, the words.
- #48 Width and Height take no sums. Later.
- #62 After attaching, a field shows 0.9999999999999999. Later.
- #5 Frame and the empty name: later. The size of a film has no limit of its own; the export says what cannot be made.
- #194 A refused name of more than 200 letters is lost with its field. Later.
- #236 From lumens to candela keeps the number and changes the light. Later.
- #57 Two wrong sizes in a damaged file cannot be put right one by one in the fields. A command with both can.
- #75 `shot.trim` takes half a frame as a whole one; its help says so.
- #140 A typed value stays up to one second, then the field shows what counts. Our mistake.
- In a time a whole number is frames ("12" is 12 frames, "705" is 7 seconds and 5 frames). With a point it is seconds ("1.5").
- #333, #334, #335 and #337 may be meant; see above.

Films, shots and time:
- #36 There is one history for the whole project, so Undo can change a film that is not on screen.
- #49 Two films of one project get the same file name. Later, with patterns for names.
- #50 Two scenes may have the same number, two shots may not.
- #71 The last shot grows with what happens in its scene, until somebody gives it a length.
- #136 A shot counts its pictures from its own beginning, so after another frame rate it can lie up to half a frame beside what it was cut from.
- A sound that goes along with a shot is heard at its picture, also outside of the shot. A locked track does not hold it.
- A marker of a shot that becomes too short is lost.
- #305 When a part is taken out, what looks where it goes can turn a little before that part begins, because it looks ahead on its path. The page says so now.
- #307 A marker or a sound that goes along with another marker keeps its distance from it when time is added or taken out. The help says so now.
- "L" in trimming ends after 10 seconds. What is on its way takes longer when time is added there.
- Exports wait while a film plays, and the list of jobs says so.
- Sounds: a file whose sound begins later than its picture loses that delay. A sound can be made longer than its file, with silence.
- #179 An MP3 without the note of its encoder is 13 ms late. Nobody can know by how much.
- #273 A hole of 3 ms in the sound right after loading, seen once: the computer had no time.

Things, layers and motion:
- #39 Something put on the lower half of a ball goes through the floor: it touches the pressed point from that side.
- #191 x, y, z, the turns and the size say where a thing stands, also when an upper layer is chosen.
- #76 An upper layer cannot say "As placed". A turn in a layer of its own does it.
- #106 Place, turn and size of a part cannot change over time. Later. An entity of its own, attached and turned, does it today.
- What looks along its path is turned otherwise when it is attached to something that leans.
- "From here on" never jumps, and a change with blend 0 can get half a second so that it does not jump.
- Points whose handles would change after a turn become "by hand".
- Deleting what something followed or looked at: it goes on from where the path of that thing ended.
- Something sunk into several things goes further each time it is put to the ground.
- "Same place" for something that goes along with a moving thing is right only at the beginning, and the page says so.

Light, sky and camera:
- #78 A camera 18 stops brighter with the film as much darker gives one flat gray: the picture ends at 16 stops above white.
- #61 The meter is wrong for very dark pictures: there is nothing left to read on the card.
- #85 "Light on the floor" of a photo is set, not measured.
- #86 A damaged photo takes the place of the good one; the page names the file.
- #112 The exposure looks at the whole sky, not at where the camera looks, so dusk can get brighter again in one direction.
- #113, #114, #115 Older films with a fog of their own color, with one color behind everything, or with a sky at an hour have slightly different edges or colors. The old pictures were wrong there.
- #122 A lamp in a fog has no glow and a spotlight no beam. Later.
- #128 The edge in front of "One color" is laid over like a layer, so it is darker than in front of a wall.
- #130 "Shadows" of a quality also changes lamps; the help says so now.
- #142 A camera that is sharp on something behind it: the foot of the picture says so.
- #227 With "Fast", what turns once around while the shutter is open is 11 percent too dark.
- #272 "Usual speed" showed an old number for a while after choosing the box again. Most likely only slow.
- #319 In a "Draft" photo drawn in parts the shadow of something fast stands there in steps.

Files and the browser:
- #2 The page asks before it is left during an export. Going on with an export that was cut off: later.
- #63 The ZIP that the page makes cannot be opened by the page. Later. Unpack it and open the folder.
- #163 A tab behind another one cannot open a folder: the browser says "cancel".
- #164 Presses lost under load could not be found again. File one alone if it comes back.
- #240 `data.create` takes a piece whose file is not there. Later, with the first tool that makes data.
- A folder changed by another program within about two seconds after the last change here: the page keeps what is in the folder and says so.
- "Changes not exported yet" is only shown while the browser has not promised to keep the data.

## 3. Traps

What looked like an error and was none:
- **A press that does nothing** was more than once a press beside the thing. Ask the page what lies at that point, and scroll to it first. A row of the timeline can be scrolled out of its panel, and then the press lands on something else.
- **An old version**: for up to ten minutes after an update a browser can still have the page of before. Compare the name of the script with the one of the server.
- **Load**: with two or three browsers on one machine frames come late, keys are taken late, and the shown frame can stand still after a cut. Look at the load of the machine before measuring, and write it down with the number.
- **A browser used for weeks** has hundreds of projects. Then the list needs one or two seconds, and the name of a new project is wrong (#334). Four steps of the standard set failed only because of that. Begin with an empty browser.
- **A wide difference between two pictures** was often a panel: the list of projects, "All commands" or a message at the top of the picture change its size or cover it. Close them before looking.
- **The step counter**: the list of the history holds the last 200 steps. A command that changes nothing is no step, so one Undo too many takes back something else.
- **Dark points at the edge of a box** were the corner of the box. Enlarge the picture first.
- **"Cannot be read" or "not known here"** from a command mostly means that the name of an argument is wrong, not that the thing is missing.

What to wait for:
- After opening: `main` says it is ready. A press right after "New: 3D" is kept and done later. Without a graphics card that took 5 to 8 seconds.
- The example plays by itself. Stop it first. It has 60 frames a second and is slow without a graphics card.
- After a value: about one second before the field is read again.
- The first photo after a start can take more than two seconds.
- After a reload: the picture is there before some of the panels.
- At the quality "Best" an answer takes about 600 ms without a graphics card, at "Normal" about 30 ms. A press lost at one can be good at the other.

How things are reached:
- The list of a scene is a tree, its rows are tree items that say whether they are chosen. Pressing a chosen one may let it go.
- Many fields stand in parts that are folded. Open them before saying that something is missing.
- Each room shows other panels. "Cut to" is in "Shoot", sounds and tracks in "Sound", the color of the film in "Color", layers of a motion in "Place".
- "Be here" and "To the ground" need something chosen. A camera cannot be placed with "Be here" while one looks through it.
- The moment is changed in the field "Frame" or the timecode. A command that only asks does not move the page.
- The color field for the background is only there with "One color".
- "Go there" can put the plan into the large picture.
- A second tab shows a project of the first one and cannot change it, until "Edit here".
- A file chooser only works in the tab in front.

- Two presses on a row of the list of a scene begin to name it. In the picture they go into a group.
- Inside a group there is no field "Frame" and no "Play". Go to "Place" before looking for "What this is in".
- A key such as T goes into a field that still has the focus, for example after a frame was typed.

For those who write tests:
- `says()` only reads alerts. What stands below the buttons is read by `notes()`.
- `project()` presses the download button and takes the focus.
- `names()` also gives the headings of the list, such as "Background and props 2".
- Choose files with `tools/try.sh`, not with `-g`, which did not find tests by the name of their file.

How to judge:
- Prove the beginning first: the thing is there, the path has points, the value is what was set. More than once a test was good only because nothing had happened.
- Look at the picture, not only at numbers, after 1, 10 and 40 steps, in the example and in a new project.
- Pull everything at least three times. An error came only with the second pull once.
- "No movement" and "moved by some points while pressed" are two things. Try both (#332).
- Try what is pressed twice quickly. #301, #302, #309, #324 and #335 came so.

## 4. Never tried, or only once

Everywhere:
- Firefox and Safari, a phone or a tablet, touch, a pen, Windows and a Mac.
- A real graphics card, so also speed, smoothness and large films in real time.
- Screen readers, very small windows, other sizes of letters in the browser.
- Many people with one folder at the same time.
- How the editor looks and whether it is handy is not judged now, by agreement.

On `526e74a3`:
- Tried by hand: shots moved and what they show, more and less time (#305 to #313), making one of several things and taking it apart, the first visit, one press right after another, boxes, rows and buttons after a value, pressing twice, keys of a line, the standard set, chains in "Sound" and "Color".
- **Not** all of the rest was tried again by hand. The tests hold much of it. What this version did not change was last looked at by hand on an older one.

Area by area:
- **Sound**: double presses on the tracks, deleting, six values one after the other and the ways to type a time are good. Not in these chains: trims while the film plays, and markers that a sound goes along with.
- **Color**: the five values, the sliders with another room at once, undo and the three transforms are good. Not in these chains: the tick "Pull in colors that are too strong".
- **Join**: chains of two things right after another were not tried at all. That was next.
- **Groups** ("Make one of these"): not tried are download and open again, an exported video, copy and paste of motion, changes from two tabs, a second camera inside, sounds tied to something in a group, deleting the entity of one thing in it, "Four stones" in the example, sets, very many things, adding or taking out time in a scene with groups, and the plan and the handles inside a group. Pulling a thing inside a group worked once by hand and no test holds it. Look by hand whether one can get out of a group in every room.
- **Photo**: 8K only a few times by hand. Other large sizes were tried small, with the same proportions.
- **Folders**: the question of the browser whether the page may write again was never seen. A folder of the browser's own was used in its place.
- **Opening an empty folder** in a browser that keeps nothing: never.
- **Something different in one shot** (an exception for one shot): only by writing the file, never by the page.
- **A ring turned with Shift** on a path that goes along with something tilted: never.
- **Older projects kept in the browser itself**: some, never one with photos from before the photos were turned upright. Downloaded ones: many.
- **Very long films and scenes with thousands of things**: a few times, never with everything else at once.
- **A video as a picture in a scene**: not possible now, it is refused with the reason. Moving WebP and PNG show their first picture.

## 5. The standard set

Once a day on the newest version, in an empty browser, one step after another. Each line is done in a new project. Compare the result with that of the day before. "Held" says which tests have it already, judged by the names of the tests.

| What is tried | Held |
|---|---|
| A path with points at heights: the thing never goes below the points between which it is | `bc-motion`, in part |
| A second camera: made, put there, moved; cuts with its key at frame 48 and 96; seen live while playing; a key for a camera that is not there; another camera for a shot; looking around and back | `camera`, `look`, `bc-shots`, in part |
| Work, download, reload, undo after the reload, a new project, open the download as a folder, a second tab, a folder that is no project | `bc-project`, `bc-rare` |
| One color behind everything: choose the same color again, nothing changes | `a-7-sky`, in part |
| First timecode: a right one, an impossible one, one within the first second | `bc-timeline` |
| Frame 99999, -5 and 1.5; an empty name; a size that no film can have | `bc-play`, `a-6-numbers`, in part |
| Reload during an export: the page asks | `bc-export` |
| A thing with a path; film cut at 48 and the rest taken out; 640 x 360; a video of it with the right length and size | `bc-export`, `bc-shortfilm` |
| The example: open, download, cut and undo, download again: both the same; open the download; reload; jump around in time | `bc-project`, in part; the downloaded example itself not seen in the names |
| Delete on a chosen thing, "Find" for the same, turning by 30 degrees and then a first path point | `a-1-things`, `bc-keys`, in part |
| "+ Shot" and the fields of a shot; a new project and the way back to the old one | `bc-shots`, `bc-project` |
| A value typed and at once something else: another thing, Tab through x, y, z, Enter, Escape, Undo, the thing in the picture, another room, play, a new shot, download, reload. Then all undone and all redone | `at-once`, `chains`, `held` |
| Export: the size of the film is offered first; 720p chosen and then another size of the film; width typed and exported at once; 30 frames a second | `bc-export`, in part |
| Two films with other colors: each keeps its own, also in its scene, in the small picture, after a reload and in the exported pictures | `bc-color`, in part: two films not seen in the names |
| Three shots: the second from 2 to 4 seconds, undo, redo, the first from 10 to 3; what is shown at the cuts; play over a cut; reload; the video has the new length | `bc-timeline`, `bc-shots`, `bc-export` |
| The length of a shot with Enter and with Tab, too large, none; the number of another shot; Escape | `bc-timeline`, `bc-project` |
| Turning a thing around each axis with a path: the path stays level. The same with the turn first and the path afterwards | `bc-motion`, `a-2-place`, in part |
| Two tabs open the same project in the same moment; a project opened by its name; a change, "Open" and a reload at once; no room left, work and open another: the page asks; a project that misses a part: it says so and can be downloaded | `bc-rare`, in part; no room left: not seen in the names |

On 2 January all of it was good. Nothing in the list is out of date for `526e74a3`.
