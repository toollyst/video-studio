// Made by cargo xtask api from what kino_commands says. Do not change it here.

import type { Name } from "./types.ts";

/** All there is to know about one name. `title` is what a button would say. */
export type About = {
  name: Name;
  kind: "command" | "history" | "drag" | "question" | "app";
  permission: "see" | "edit" | "delete" | "calculate" | "export" | "person";
  cost: "quick" | "long";
  /** Whether it can be stopped on its way. */
  cancel: boolean;
  title: { ko: string; en: string };
  help: string;
  args: readonly { name: string; is: string; needed: boolean; help: string }[];
  /** Arguments to begin with, as JSON. An id in it is only its first letters, like `sh_…`. */
  example: string;
};

export const TABLE = [
  {
    name: "all.choose", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "모든 일에서 고르기", en: "Choose from all commands" },
    help: "Chooses something from the list of everything that can be done.",
    args: [
      { name: "name", is: "a text", needed: true, help: "Its name." },
    ],
    example: "{\"name\":\"shot.add\"}",
  },
  {
    name: "all.do", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "고른 일 하기", en: "Do what is chosen" },
    help: "Does what is chosen in that list.",
    args: [],
    example: "{}",
  },
  {
    name: "all.show", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "모든 일 보기", en: "Show or hide all commands" },
    help: "Shows this list of everything that can be done, or hides it.",
    args: [],
    example: "{}",
  },
  {
    name: "all.type", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "인자 적기", en: "Write the arguments" },
    help: "Writes the arguments for what is chosen in that list.",
    args: [
      { name: "text", is: "a text", needed: true, help: "As JSON." },
    ],
    example: "{\"text\":\"{}\"}",
  },
  {
    name: "batch", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "여러 일을 한 번에", en: "Several commands as one step" },
    help: "Does several commands as one step. Each sees what those before it did, and when one of them cannot be done, none is.",
    args: [
      { name: "name", is: "a text", needed: true, help: "What the step is called." },
      { name: "commands", is: "a list, each { name, args }", needed: true, help: "The commands." },
    ],
    example: "{\"name\":\"A\",\"commands\":[{\"name\":\"project.rename\",\"args\":{\"name\":\"A\"}}]}",
  },
  {
    name: "calc.run", kind: "app", permission: "calculate", cost: "long", cancel: true,
    title: { ko: "계산하기", en: "Calculate" },
    help: "Calculates what takes long, like water or cloth.",
    args: [],
    example: "{}",
  },
  {
    name: "camera.createFromView", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "보는 곳에 카메라 놓기", en: "Place a camera where you look from" },
    help: "Makes a camera that sees what is seen now, and puts it there.",
    args: [
      { name: "id", is: "a new pl_…", needed: true, help: "The camera in the scene." },
      { name: "newEntity", is: "a new en_…", needed: true, help: "The camera itself." },
      { name: "scene", is: "sc_…", needed: true, help: "The scene it is put into." },
      { name: "name", is: "a text", needed: true, help: "What it is called." },
      { name: "view", is: "{ p, q, lens, sensor }", needed: true, help: "From where one looks." },
    ],
    example: "{\"id\":\"pl_…\",\"newEntity\":\"en_…\",\"scene\":\"sc_…\",\"name\":\"A\",\"view\":{\"p\":[1,1,1]}}",
  },
  {
    name: "color.convert", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "색 공간 바꾸기", en: "A color in another space" },
    help: "The same color in another space, and what it looks like on a page.",
    args: [
      { name: "color", is: "as in the example", needed: true, help: "The color as it is written." },
      { name: "to", is: "\"srgb\" or \"p3\" or \"acescg\" or \"linear\"", needed: true, help: "The other space." },
      { name: "surface", is: "true or false", needed: false, help: "Whether something is made of it. Then it is never brighter than white." },
    ],
    example: "{\"color\":{\"space\":\"srgb\",\"v\":[1,0,0]},\"to\":\"srgb\"}",
  },
  {
    name: "drag.begin", kind: "drag", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "끌기 시작", en: "Begin to drag" },
    help: "Begins to drag. Until it ends, the project only looks changed.",
    args: [
      { name: "name", is: "a text", needed: true, help: "The command it will be in the end." },
    ],
    example: "{\"name\":\"placement.move\"}",
  },
  {
    name: "drag.cancel", kind: "drag", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "끌기 그만두기", en: "Give up dragging" },
    help: "Ends it as if nothing had been.",
    args: [],
    example: "{}",
  },
  {
    name: "drag.commit", kind: "drag", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "놓기", en: "Let go" },
    help: "Runs the command as it was last, as one step.",
    args: [],
    example: "{}",
  },
  {
    name: "drag.update", kind: "drag", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "끄는 중", en: "Go on dragging" },
    help: "Says how it is now. Only the last time counts.",
    args: [
      { name: "args", is: "as in the example", needed: true, help: "All arguments of the command." },
    ],
    example: "{\"args\":{\"placement\":\"pl_…\",\"p\":[1,0,2]}}",
  },
  {
    name: "engine.card", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "그래픽카드", en: "The graphics card" },
    help: "The graphics card, and how big a picture it can make.",
    args: [],
    example: "{}",
  },
  {
    name: "engine.restart", kind: "app", permission: "see", cost: "long", cancel: false,
    title: { ko: "엔진 다시 켜기", en: "Restart the engine" },
    help: "Starts the engine again after it stopped, with everything that was done.",
    args: [],
    example: "{}",
  },
  {
    name: "engine.views", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "화면의 그림들", en: "The pictures on screen" },
    help: "The pictures that are on screen now, and which moment each of them shows.",
    args: [],
    example: "{}",
  },
  {
    name: "entity.create", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "엔티티 만들기", en: "Make an entity" },
    help: "Makes something that can be put into scenes.",
    args: [
      { name: "id", is: "a new en_…", needed: true, help: "The new entity." },
      { name: "name", is: "a text", needed: true, help: "What it is called." },
      { name: "kind", is: "\"shape\" or \"camera\" or \"light\"", needed: true, help: "What sort of thing it is." },
      { name: "body", is: "as in the example", needed: false, help: "What it is made of, with its measures in meters. A shape needs one." },
      { name: "category", is: "a text", needed: false, help: "Where it is found in the library. Without one, what its kind says." },
    ],
    example: "{\"id\":\"en_…\",\"name\":\"A\",\"kind\":\"shape\",\"body\":{\"shape\":\"box\",\"params\":{\"size\":[1,2,3]}}}",
  },
  {
    name: "entity.rename", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "엔티티 이름 바꾸기", en: "Rename an entity" },
    help: "Gives an entity another name.",
    args: [
      { name: "entity", is: "en_…", needed: true, help: "The entity." },
      { name: "name", is: "a text", needed: true, help: "What it is called from now on." },
    ],
    example: "{\"entity\":\"en_…\",\"name\":\"A\"}",
  },
  {
    name: "entity.setBody", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "모양과 크기 바꾸기", en: "Change the shape of an entity" },
    help: "Changes what an entity is made of. Only what is given changes. A new shape starts with its usual size.",
    args: [
      { name: "entity", is: "en_…", needed: true, help: "The entity." },
      { name: "body", is: "as in the example", needed: true, help: "The part of its body that changes." },
    ],
    example: "{\"entity\":\"en_…\",\"body\":{\"shape\":\"box\",\"params\":{\"size\":[1,2,3]}}}",
  },
  {
    name: "entity.setMaterial", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "색 바꾸기", en: "Change the color of an entity" },
    help: "Changes how the surface of an entity looks. Only what is given changes.",
    args: [
      { name: "entity", is: "en_…", needed: true, help: "The entity." },
      { name: "slot", is: "a text", needed: false, help: "Which part of it. A basic shape has only `main`." },
      { name: "values", is: "as in the example", needed: true, help: "What changes." },
    ],
    example: "{\"entity\":\"en_…\",\"values\":{\"base_color\":{\"space\":\"srgb\",\"v\":[0.8,0.2,0.1]}}}",
  },
  {
    name: "export.open", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "내보내기 열기", en: "Show or hide the export" },
    help: "Shows how a film becomes a file, or hides it.",
    args: [],
    example: "{}",
  },
  {
    name: "export.pictures", kind: "app", permission: "export", cost: "long", cancel: true,
    title: { ko: "그림으로 내보내기", en: "Export the pictures" },
    help: "Begins to make the film into a zip with a PNG for every frame.",
    args: [],
    example: "{}",
  },
  {
    name: "export.size", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "내보낼 크기", en: "Choose the size to export" },
    help: "Chooses how big the pictures of the file are.",
    args: [
      { name: "short", is: "\"720\" or \"1080\"", needed: true, help: "How many points the shorter side has." },
    ],
    example: "{\"short\":\"720\"}",
  },
  {
    name: "export.stop", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "내보내기 멈추기", en: "Stop the export" },
    help: "Ends the first export in the row of jobs. Nothing is left of it.",
    args: [],
    example: "{}",
  },
  {
    name: "export.video", kind: "app", permission: "export", cost: "long", cancel: true,
    title: { ko: "비디오로 내보내기", en: "Export a video" },
    help: "Begins to make the film into a video.",
    args: [],
    example: "{}",
  },
  {
    name: "film.create", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "영화 만들기", en: "Make a film" },
    help: "Makes a film without any shot.",
    args: [
      { name: "id", is: "a new fi_…", needed: true, help: "The new film." },
      { name: "name", is: "a text", needed: true, help: "What it is called." },
    ],
    example: "{\"id\":\"fi_…\",\"name\":\"A\"}",
  },
  {
    name: "film.frames", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "영화의 프레임", en: "The frames of a film" },
    help: "How the frames of a film are spread over its shots.",
    args: [
      { name: "film", is: "fi_…", needed: true, help: "The film." },
    ],
    example: "{\"film\":\"fi_…\"}",
  },
  {
    name: "film.setFormat", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "영화 규격 바꾸기", en: "Change the format of a film" },
    help: "Changes the size, the frame rate or the first timecode of a film. Only what is given changes.",
    args: [
      { name: "film", is: "fi_…", needed: true, help: "The film." },
      { name: "size", is: "a list of 2, each a whole number from 1", needed: false, help: "How many points a picture has, across and down." },
      { name: "aspect", is: "a list of 2, each a whole number from 1", needed: false, help: "The ratio of the sides. The size becomes the one with this ratio." },
      { name: "fps", is: "a list of 2, each a whole number from 1", needed: false, help: "So many frames in so many seconds." },
      { name: "startTimecode", is: "a text", needed: false, help: "What the first frame is called: hours, minutes, seconds, frames." },
    ],
    example: "{\"film\":\"fi_…\",\"size\":[1920,1080],\"fps\":[24,1],\"startTimecode\":\"01:00:00:00\"}",
  },
  {
    name: "film.setGrade", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "영화의 색 바꾸기", en: "Change the colors of a film" },
    help: "Changes how the light of a film becomes colors, and what is done to it before that. Only what is given changes.",
    args: [
      { name: "film", is: "fi_…", needed: true, help: "The film." },
      { name: "transform", is: "\"aces2\" or \"agx\" or \"plain\"", needed: false, help: "The way from light to the colors of a screen." },
      { name: "bright", is: "a number", needed: false, help: "In stops: 1 is twice the light. From -20 to 20." },
      { name: "contrast", is: "a number", needed: false, help: "How far bright and dark are from each other, from 0 to 10. 1 is as it is." },
      { name: "temperature", is: "a number", needed: false, help: "In kelvin, from 1000 to 15000. More is warmer, and 6500 is as it is." },
      { name: "tint", is: "a number", needed: false, help: "Above 0 more magenta, below 0 more green, from -150 to 150." },
      { name: "compress", is: "true or false", needed: false, help: "Whether colors that are too strong for the screen are pulled in." },
    ],
    example: "{\"film\":\"fi_…\",\"bright\":1,\"contrast\":1.2,\"temperature\":5000,\"tint\":10}",
  },
  {
    name: "history.goTo", kind: "history", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "이 단계로 가기", en: "Go to a step" },
    help: "Takes back or does again until this step is the last one that is done.",
    args: [
      { name: "step", is: "a whole number", needed: true, help: "The number of the step, or 0 for the beginning." },
    ],
    example: "{\"step\":1}",
  },
  {
    name: "history.list", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "한 일의 목록", en: "What was done" },
    help: "What was done, the oldest step first.",
    args: [
      { name: "last", is: "a whole number from 1", needed: false, help: "So many of the newest steps. Without it 200." },
    ],
    example: "{\"last\":20}",
  },
  {
    name: "history.more", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "기록 더 보기", en: "Show older steps" },
    help: "Shows older steps.",
    args: [],
    example: "{}",
  },
  {
    name: "history.redo", kind: "history", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "다시 하기", en: "Redo" },
    help: "Does the step again that was taken back last.",
    args: [],
    example: "{}",
  },
  {
    name: "history.size", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "한 일의 크기", en: "How big the history is" },
    help: "How much memory the steps need.",
    args: [],
    example: "{}",
  },
  {
    name: "history.undo", kind: "history", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "되돌리기", en: "Undo" },
    help: "Takes back the last step.",
    args: [],
    example: "{}",
  },
  {
    name: "history.undoThis", kind: "history", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "이것만 되돌리기", en: "Undo only this" },
    help: "Takes back the last thing that was done to these records, and nothing that was done to others since. It becomes a new step.",
    args: [
      { name: "records", is: "a list, each a text", needed: true, help: "The ids of the records." },
    ],
    example: "{\"records\":[\"en_…\"]}",
  },
  {
    name: "job.cancel", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "하는 일 취소", en: "Cancel a job" },
    help: "Ends a job. Nothing is left of it.",
    args: [
      { name: "job", is: "a text", needed: true, help: "The id of the job." },
    ],
    example: "{\"job\":\"jb_…\"}",
  },
  {
    name: "job.pause", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "하는 일 멈춰 두기", en: "Pause a job" },
    help: "Lets a job rest. What it has done so far stays, and the next one goes on.",
    args: [
      { name: "job", is: "a text", needed: true, help: "The id of the job." },
    ],
    example: "{\"job\":\"jb_…\"}",
  },
  {
    name: "job.reorder", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "하는 일 차례 바꾸기", en: "Move a job" },
    help: "Puts a job somewhere else in the row. The first one is done first.",
    args: [
      { name: "job", is: "a text", needed: true, help: "The id of the job." },
      { name: "before", is: "a text", needed: false, help: "The job that comes right after it. Without one it goes to the end." },
    ],
    example: "{\"job\":\"jb_…\",\"before\":\"jb_…\"}",
  },
  {
    name: "job.resume", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "하는 일 이어 하기", en: "Resume a job" },
    help: "Lets a job go on that rests.",
    args: [
      { name: "job", is: "a text", needed: true, help: "The id of the job." },
    ],
    example: "{\"job\":\"jb_…\"}",
  },
  {
    name: "job.retry", kind: "app", permission: "export", cost: "long", cancel: true,
    title: { ko: "하는 일 다시 하기", en: "Do a job again" },
    help: "Does a job again that failed, with the film as it is now.",
    args: [
      { name: "job", is: "a text", needed: true, help: "The id of the job." },
      { name: "as", is: "\"video\" or \"pictures\"", needed: false, help: "What to make now. Without it, the same as before." },
    ],
    example: "{\"job\":\"jb_…\"}",
  },
  {
    name: "jobs.show", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "하는 일 보기", en: "Show or hide the jobs" },
    help: "Shows what the program is busy with, or hides it.",
    args: [],
    example: "{}",
  },
  {
    name: "layout.resize", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "칸 크기 바꾸기", en: "Resize a panel" },
    help: "Makes a panel bigger or smaller.",
    args: [
      { name: "edge", is: "\"left\" or \"right\" or \"bottom\"", needed: true, help: "Which one." },
      { name: "size", is: "a number", needed: true, help: "In points of the screen." },
    ],
    example: "{\"edge\":\"left\",\"size\":300}",
  },
  {
    name: "motion.clear", kind: "command", permission: "delete", cost: "quick", cancel: false,
    title: { ko: "움직임 지우기", en: "Make it stand still" },
    help: "Takes away everything that moves something. It stands still from now on.",
    args: [
      { name: "placement", is: "pl_…", needed: true, help: "What stands still." },
      { name: "p", is: "a list of 3, each a number", needed: false, help: "Where it stands, in meters. Without it where it stood before." },
    ],
    example: "{\"placement\":\"pl_…\"}",
  },
  {
    name: "motion.path", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "움직이는 길", en: "The path of something" },
    help: "The points where things have to be and when, and the way through them.",
    args: [
      { name: "placements", is: "a list, each pl_…", needed: true, help: "What moves." },
    ],
    example: "{\"placements\":[\"pl_…\"]}",
  },
  {
    name: "motion.setPointAt", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "이 순간에 여기", en: "At this moment it is here" },
    help: "Says where something is at a moment. The first time this makes a path from where it stood when the shot on screen began.",
    args: [
      { name: "placement", is: "pl_…", needed: true, help: "What moves." },
      { name: "t", is: "a time in flicks", needed: false, help: "The moment of the scene." },
      { name: "T", is: "a time in flicks", needed: false, help: "Instead of `t` the moment of the film, as the shot on screen shows it." },
      { name: "p", is: "a list of 3, each a number", needed: true, help: "Where it is then, in meters." },
      { name: "take", is: "a new tk_…", needed: false, help: "Needed when nothing moves it yet." },
      { name: "layer", is: "a new ly_…", needed: false, help: "Needed when nobody moved it by hand yet." },
      { name: "point", is: "a new pt_…", needed: false, help: "Needed when there is no point at this moment yet." },
      { name: "start", is: "a new pt_…", needed: false, help: "Needed when the path begins earlier with this." },
    ],
    example: "{\"placement\":\"pl_…\",\"t\":705600000,\"p\":[1,1,1],\"take\":\"tk_…\",\"layer\":\"ly_…\",\"point\":\"pt_…\",\"start\":\"pt_…\"}",
  },
  {
    name: "motion.setPointName", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "지점 이름", en: "Name a point of a path" },
    help: "Gives a point of a path a name.",
    args: [
      { name: "placement", is: "pl_…", needed: true, help: "What moves." },
      { name: "point", is: "pt_…", needed: true, help: "The point." },
      { name: "name", is: "a text", needed: true, help: "What it is called from now on. An empty text takes the name away." },
    ],
    example: "{\"placement\":\"pl_…\",\"point\":\"pt_…\",\"name\":\"A\"}",
  },
  {
    name: "picture.save", kind: "app", permission: "export", cost: "long", cancel: false,
    title: { ko: "사진 저장", en: "Save the picture" },
    help: "Makes the picture on screen into a file.",
    args: [],
    example: "{}",
  },
  {
    name: "placement.delete", kind: "command", permission: "delete", cost: "quick", cancel: false,
    title: { ko: "씬에서 빼기", en: "Take out of the scene" },
    help: "Takes something out of its scene, with its motion. The entity stays.",
    args: [
      { name: "placement", is: "pl_…", needed: true, help: "What goes away." },
    ],
    example: "{\"placement\":\"pl_…\"}",
  },
  {
    name: "placement.drop", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "씬에 떨구기", en: "Put into a scene" },
    help: "Puts an entity into a scene. The same one can stand in it many times.",
    args: [
      { name: "id", is: "a new pl_…", needed: true, help: "What stands there from now on." },
      { name: "scene", is: "sc_…", needed: true, help: "The scene." },
      { name: "entity", is: "en_…", needed: true, help: "What is put there." },
      { name: "p", is: "a list of 3, each a number", needed: false, help: "Where, in meters. Without it in the middle." },
      { name: "q", is: "a list of 4, each a number", needed: false, help: "Its direction, as a quaternion." },
      { name: "s", is: "a list of 3, each a number", needed: false, help: "How many times bigger it is. Below 0 is mirrored." },
    ],
    example: "{\"id\":\"pl_…\",\"scene\":\"sc_…\",\"entity\":\"en_…\"}",
  },
  {
    name: "placement.move", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "옮기기", en: "Move" },
    help: "Moves something that stands in a scene. Its path comes along as a whole.",
    args: [
      { name: "placement", is: "pl_…", needed: true, help: "What is moved." },
      { name: "p", is: "a list of 3, each a number", needed: true, help: "Where it goes, in meters." },
    ],
    example: "{\"placement\":\"pl_…\",\"p\":[1,1,1]}",
  },
  {
    name: "placement.rotate", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "돌리기", en: "Turn" },
    help: "Turns something that stands in a scene, and its path around it.",
    args: [
      { name: "placement", is: "pl_…", needed: true, help: "What is turned." },
      { name: "q", is: "a list of 4, each a number", needed: true, help: "Its new direction, as a quaternion." },
    ],
    example: "{\"placement\":\"pl_…\",\"q\":[1,1,1,1]}",
  },
  {
    name: "placement.scale", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "크기 바꾸기", en: "Resize" },
    help: "Makes something in a scene bigger or smaller. Its path stays as it is.",
    args: [
      { name: "placement", is: "pl_…", needed: true, help: "What gets another size." },
      { name: "s", is: "a list of 3, each a number", needed: true, help: "How many times bigger it is than the entity. Below 0 is mirrored." },
    ],
    example: "{\"placement\":\"pl_…\",\"s\":[1,1,1]}",
  },
  {
    name: "play.seek", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "재생 머리 옮기기", en: "Go to a moment of a film" },
    help: "Goes to a moment of a film, also while it plays.",
    args: [
      { name: "film", is: "fi_…", needed: true, help: "The film." },
      { name: "t", is: "a time in flicks", needed: true, help: "The moment of the film." },
    ],
    example: "{\"film\":\"fi_…\",\"t\":705600000}",
  },
  {
    name: "play.state", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "재생 상태", en: "What plays" },
    help: "Which film plays, and the frame it is at.",
    args: [],
    example: "{}",
  },
  {
    name: "play.stop", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "멈추기", en: "Stop" },
    help: "Stops what plays.",
    args: [],
    example: "{}",
  },
  {
    name: "play.toggle", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "재생하고 멈추기", en: "Play or stop" },
    help: "Plays a film from where it is, or stops it.",
    args: [
      { name: "film", is: "fi_…", needed: true, help: "The film." },
    ],
    example: "{\"film\":\"fi_…\"}",
  },
  {
    name: "project.download", kind: "app", permission: "export", cost: "quick", cancel: false,
    title: { ko: "프로젝트 내려받기", en: "Download the project" },
    help: "Gives the project away as one file.",
    args: [],
    example: "{}",
  },
  {
    name: "project.new", kind: "app", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "새 프로젝트", en: "New project" },
    help: "Begins a new project with a camera and a shot, or one that is a single color.",
    args: [
      { name: "kind", is: "\"3d\" or \"flat\"", needed: true, help: "With a scene in three dimensions, or flat." },
      { name: "color", is: "a list of 3, each a number", needed: false, help: "The color of a flat one: red, green and blue from 0 to 1." },
    ],
    example: "{\"kind\":\"3d\"}",
  },
  {
    name: "project.open", kind: "app", permission: "person", cost: "long", cancel: false,
    title: { ko: "프로젝트 열기", en: "Open a project" },
    help: "Lets somebody choose a project, and opens it. Nothing is saved in it.",
    args: [],
    example: "{}",
  },
  {
    name: "project.openFolder", kind: "app", permission: "person", cost: "long", cancel: false,
    title: { ko: "폴더 열고 저장", en: "Open a folder to save in" },
    help: "Lets somebody choose a folder. From then on everything is saved there.",
    args: [],
    example: "{}",
  },
  {
    name: "project.outline", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "프로젝트에 있는 것", en: "What is in the project" },
    help: "Everything that is in the project, one list for every kind of record.",
    args: [],
    example: "{}",
  },
  {
    name: "project.rename", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "프로젝트 이름 바꾸기", en: "Rename the project" },
    help: "Gives the project another name.",
    args: [
      { name: "name", is: "a text", needed: true, help: "What it is called from now on." },
    ],
    example: "{\"name\":\"A\"}",
  },
  {
    name: "project.saved", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "저장 상태 보기", en: "Show how it is saved" },
    help: "Shows where and when the project was saved and how big it is, or hides it.",
    args: [],
    example: "{}",
  },
  {
    name: "project.setShotNumbers", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "샷 번호 매기는 법", en: "Choose how shots are numbered" },
    help: "Says how shots are numbered from now on. Those that are there keep their numbers.",
    args: [
      { name: "style", is: "\"tens\" or \"letters\"", needed: true, help: "`tens` is 012-0030, `letters` is 12A." },
    ],
    example: "{\"style\":\"tens\"}",
  },
  {
    name: "project.sleeping", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "적혀 있지만 아직 안 하는 것", en: "What does nothing yet" },
    help: "What is written in the project and does nothing yet.",
    args: [],
    example: "{}",
  },
  {
    name: "room.enter", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "방 바꾸기", en: "Enter a room" },
    help: "Shows the panels for one sort of work.",
    args: [
      { name: "room", is: "\"make\" or \"place\" or \"move\" or \"shoot\" or \"join\" or \"sound\" or \"color\"", needed: true, help: "The room." },
    ],
    example: "{\"room\":\"make\"}",
  },
  {
    name: "scene.applySet", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "세트 놓기", en: "Put a set into a scene" },
    help: "Puts everything in a set into a scene, as something new.",
    args: [
      { name: "scene", is: "sc_…", needed: true, help: "The scene." },
      { name: "set", is: "as in the example", needed: true, help: "The set, as `kino set` makes it." },
      { name: "seed", is: "a new sd_…", needed: true, help: "All ids of what is new are made from this one." },
      { name: "camera", is: "pl_…", needed: false, help: "A camera of the scene. It goes to where the first one of the set stands, and that one does not come as one more." },
    ],
    example: "{\"scene\":\"sc_…\",\"set\":{\"format\":\"set/1\",\"sky\":{\"kind\":\"day\"},\"entities\":[],\"placements\":[]},\"seed\":\"sd_…\"}",
  },
  {
    name: "scene.create", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "씬 만들기", en: "Make a scene" },
    help: "Makes a scene. It is somewhere, so it also needs a location: one that is there, or a new one.",
    args: [
      { name: "id", is: "a new sc_…", needed: true, help: "The new scene." },
      { name: "name", is: "a text", needed: true, help: "What it is called." },
      { name: "location", is: "lo_…", needed: false, help: "Where it is. Not together with `newLocation`." },
      { name: "newLocation", is: "a new lo_…", needed: false, help: "A location that is made with it." },
      { name: "locationName", is: "a text", needed: false, help: "What the new location is called. Without it like the scene." },
      { name: "sky", is: "as in the example", needed: false, help: "What is behind everything." },
    ],
    example: "{\"id\":\"sc_…\",\"name\":\"A\",\"newLocation\":\"lo_…\",\"sky\":{\"kind\":\"day\"}}",
  },
  {
    name: "scene.setNumber", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "씬 번호 바꾸기", en: "Change the number of a scene" },
    help: "Gives a scene another number. Its shots keep theirs.",
    args: [
      { name: "scene", is: "sc_…", needed: true, help: "The scene." },
      { name: "number", is: "a text", needed: true, help: "One line. Digits alone get zeros in front: 12 is 012." },
    ],
    example: "{\"scene\":\"sc_…\",\"number\":\"A\"}",
  },
  {
    name: "scene.setSky", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "하늘 바꾸기", en: "Change the sky" },
    help: "Changes what is behind everything in a scene. What shines there stays.",
    args: [
      { name: "scene", is: "sc_…", needed: true, help: "The scene." },
      { name: "sky", is: "as in the example", needed: true, help: "A day, or one color." },
    ],
    example: "{\"scene\":\"sc_…\",\"sky\":{\"kind\":\"color\",\"color\":{\"space\":\"srgb\",\"v\":[0,0,0.2]}}}",
  },
  {
    name: "shot.add", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "샷 더하기", en: "Add a shot" },
    help: "Puts a shot into a film: at its end, or right after another one.",
    args: [
      { name: "id", is: "a new sh_…", needed: true, help: "The new shot." },
      { name: "film", is: "fi_…", needed: true, help: "The film it belongs to." },
      { name: "scene", is: "sc_…", needed: true, help: "The scene it shows." },
      { name: "camera", is: "pl_…", needed: false, help: "The camera of that scene it is taken with." },
      { name: "length", is: "a time in flicks", needed: true, help: "How long it is. It becomes whole frames." },
      { name: "t", is: "a time in flicks", needed: false, help: "The moment of the scene at which it begins. Without it at 0." },
      { name: "after", is: "sh_… or null", needed: false, help: "The shot before it. `null` is the beginning of the film." },
    ],
    example: "{\"id\":\"sh_…\",\"film\":\"fi_…\",\"scene\":\"sc_…\",\"length\":705600000}",
  },
  {
    name: "shot.cutTo", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "다른 카메라로 자르기", en: "Cut to another camera" },
    help: "Goes on with another camera of the scene, from the frame that is on screen at this moment to the end of the shot.",
    args: [
      { name: "id", is: "a new sh_…", needed: true, help: "The new shot, which has the rest." },
      { name: "film", is: "fi_…", needed: true, help: "The film." },
      { name: "t", is: "a time in flicks", needed: true, help: "The moment of the film." },
      { name: "camera", is: "pl_…", needed: true, help: "The camera from there on." },
    ],
    example: "{\"id\":\"sh_…\",\"film\":\"fi_…\",\"t\":705600000,\"camera\":\"pl_…\"}",
  },
  {
    name: "shot.delete", kind: "command", permission: "delete", cost: "quick", cancel: false,
    title: { ko: "샷 지우기", en: "Delete a shot" },
    help: "Takes a shot out of its film. Nobody gets its number again.",
    args: [
      { name: "shot", is: "sh_…", needed: true, help: "The shot." },
    ],
    example: "{\"shot\":\"sh_…\"}",
  },
  {
    name: "shot.duplicate", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "샷 복제", en: "Duplicate a shot" },
    help: "Makes a second shot like this one, with a number of its own.",
    args: [
      { name: "id", is: "a new sh_…", needed: true, help: "The new shot." },
      { name: "shot", is: "sh_…", needed: true, help: "The one it is like." },
      { name: "after", is: "sh_… or null", needed: false, help: "The shot before it, without this the one it is like. `null` is the beginning." },
    ],
    example: "{\"id\":\"sh_…\",\"shot\":\"sh_…\"}",
  },
  {
    name: "shot.join", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "샷 붙이기", en: "Join two shots" },
    help: "Makes one shot of two that show the scene without a gap.",
    args: [
      { name: "front", is: "sh_…", needed: true, help: "The one that stays." },
      { name: "back", is: "sh_…", needed: true, help: "The one right after it." },
    ],
    example: "{\"front\":\"sh_…\",\"back\":\"sh_…\"}",
  },
  {
    name: "shot.rename", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "샷 이름 바꾸기", en: "Rename a shot" },
    help: "Gives a shot a name besides its number.",
    args: [
      { name: "shot", is: "sh_…", needed: true, help: "The shot." },
      { name: "name", is: "a text", needed: true, help: "What it is called from now on." },
    ],
    example: "{\"shot\":\"sh_…\",\"name\":\"A\"}",
  },
  {
    name: "shot.reorder", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "샷 순서 바꾸기", en: "Move a shot in the film" },
    help: "Puts a shot at another place of its film.",
    args: [
      { name: "shot", is: "sh_…", needed: true, help: "The shot." },
      { name: "after", is: "sh_… or null", needed: true, help: "The shot before it. `null` is the beginning of the film." },
    ],
    example: "{\"shot\":\"sh_…\",\"after\":\"sh_…\"}",
  },
  {
    name: "shot.setCamera", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "샷의 카메라 바꾸기", en: "Choose the camera of a shot" },
    help: "Takes a shot with another camera of its scene, or with none.",
    args: [
      { name: "shot", is: "sh_…", needed: true, help: "The shot." },
      { name: "camera", is: "pl_… or null", needed: true, help: "The camera. `null` takes it away." },
    ],
    example: "{\"shot\":\"sh_…\",\"camera\":\"pl_…\"}",
  },
  {
    name: "shot.setEnabled", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "샷 켜고 끄기", en: "Turn a shot on or off" },
    help: "Leaves a shot out of the film, or lets it in again. It keeps its place.",
    args: [
      { name: "shot", is: "sh_…", needed: true, help: "The shot." },
      { name: "enabled", is: "true or false", needed: true, help: "Whether it is in the film." },
    ],
    example: "{\"shot\":\"sh_…\",\"enabled\":true}",
  },
  {
    name: "shot.setNote", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "샷에 메모", en: "Write a note on a shot" },
    help: "Writes down something about a shot.",
    args: [
      { name: "shot", is: "sh_…", needed: true, help: "The shot." },
      { name: "note", is: "a text", needed: true, help: "The whole note." },
    ],
    example: "{\"shot\":\"sh_…\",\"note\":\"A\"}",
  },
  {
    name: "shot.setNumber", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "샷 번호 바꾸기", en: "Change the number of a shot" },
    help: "Gives a shot a number somebody chose. The one it had is not used again.",
    args: [
      { name: "shot", is: "sh_…", needed: true, help: "The shot." },
      { name: "number", is: "a text", needed: true, help: "One line, which no other shot of the film has or had." },
    ],
    example: "{\"shot\":\"sh_…\",\"number\":\"A\"}",
  },
  {
    name: "shot.split", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "샷 자르기", en: "Cut a shot in two" },
    help: "Cuts a shot in two, right before the frame that is on screen at this moment.",
    args: [
      { name: "id", is: "a new sh_…", needed: true, help: "The new shot, which has the rest." },
      { name: "film", is: "fi_…", needed: true, help: "The film." },
      { name: "t", is: "a time in flicks", needed: true, help: "The moment of the film." },
    ],
    example: "{\"id\":\"sh_…\",\"film\":\"fi_…\",\"t\":705600000}",
  },
  {
    name: "under", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "무엇 위에 있나", en: "What something stands on" },
    help: "The place on which something stands. `null` when it hangs in the air.",
    args: [
      { name: "placement", is: "pl_…", needed: true, help: "What stands there." },
      { name: "t", is: "a time in flicks", needed: true, help: "The moment of the scene." },
    ],
    example: "{\"placement\":\"pl_…\",\"t\":705600000}",
  },
  {
    name: "value.fields", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "칸 모두", en: "All fields of something" },
    help: "Every field of a record, or of a group or list in it, also those that are not written.",
    args: [
      { name: "of", is: "a text", needed: true, help: "The id of the record, `pl_…/motion` for how something moves, or `project`." },
      { name: "path", is: "a list, each as in the example", needed: false, help: "Names and numbers that lead to the group. The first entry of a list is 0. Without it the whole record." },
    ],
    example: "{\"of\":\"project\",\"path\":[]}",
  },
  {
    name: "value.set", kind: "command", permission: "edit", cost: "quick", cancel: false,
    title: { ko: "칸 하나 바꾸기", en: "Change any field" },
    help: "Puts a value into any field of any record.",
    args: [
      { name: "of", is: "a text", needed: true, help: "The id of the record, `pl_…/motion` for how something moves, or `project`." },
      { name: "path", is: "a list, each as in the example", needed: true, help: "Names and numbers that lead to the field. The first entry of a list is 0." },
      { name: "to", is: "as in the example", needed: false, help: "As it stands in the file. Without it the field has its usual value again. A list gets longer or shorter only as a whole." },
    ],
    example: "{\"of\":\"project\",\"path\":[\"name\"],\"to\":\"A\"}",
  },
  {
    name: "view.back", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "보던 곳으로", en: "Back to where you were" },
    help: "Goes back to what was seen before somebody looked around.",
    args: [],
    example: "{}",
  },
  {
    name: "view.camera", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "카메라로 보기", en: "Look through a camera" },
    help: "Looks through a camera of the scene.",
    args: [
      { name: "id", is: "a text", needed: true, help: "The camera in the scene. An empty text is the one of the shot." },
    ],
    example: "{\"id\":\"A\"}",
  },
  {
    name: "view.choose", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "고르기", en: "Choose" },
    help: "Chooses what the panels are about.",
    args: [
      { name: "id", is: "a text", needed: true, help: "An entity, something in a scene or a shot. An empty text is nothing." },
    ],
    example: "{\"id\":\"A\"}",
  },
  {
    name: "view.frame", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "프레임으로 가기", en: "Go to a frame" },
    help: "Goes to a frame of the film.",
    args: [
      { name: "n", is: "a whole number", needed: true, help: "Its number. The first one is 0." },
    ],
    example: "{\"n\":1}",
  },
  {
    name: "view.hide", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "작은 그림 접기", en: "Show or hide the small picture" },
    help: "Folds the small picture away, or shows it again.",
    args: [],
    example: "{}",
  },
  {
    name: "view.look", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "둘러보기", en: "Look around" },
    help: "Looks from somewhere else, around what is in the middle now. The project stays as it is.",
    args: [
      { name: "x", is: "a number", needed: false, help: "So many points of the screen to the right." },
      { name: "y", is: "a number", needed: false, help: "So many points of the screen down." },
      { name: "nearer", is: "a number", needed: false, help: "How far the wheel goes. Less than 0 is nearer." },
    ],
    example: "{\"x\":40}",
  },
  {
    name: "view.pick", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "그림에서 짚기", en: "What is at a point of the picture" },
    help: "What is seen at a point of the picture: of frame `n` of a film, or of a scene at `t`.",
    args: [
      { name: "film", is: "fi_…", needed: false, help: "The film." },
      { name: "n", is: "a whole number", needed: false, help: "The number of its frame. The first one is 0." },
      { name: "scene", is: "sc_…", needed: false, help: "Or the scene." },
      { name: "t", is: "a time in flicks", needed: false, help: "The moment of the scene." },
      { name: "camera", is: "pl_…", needed: false, help: "The camera in the scene that it is seen through." },
      { name: "view", is: "{ p, q, lens, sensor }", needed: false, help: "Or from where it is seen." },
      { name: "point", is: "a list of 2, each a number", needed: true, help: "From (0, 0) at the top left to (1, 1)." },
      { name: "aspect", is: "a number", needed: true, help: "The width of the picture divided by its height." },
    ],
    example: "{\"film\":\"fi_…\",\"n\":0,\"point\":[0.5,0.5],\"aspect\":1.7778}",
  },
  {
    name: "view.quality", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "그림의 화질", en: "Choose the quality on screen" },
    help: "Chooses how many points the big picture is made of on this screen. Files stay as they are.",
    args: [
      { name: "quality", is: "\"full\" or \"half\" or \"quarter\"", needed: true, help: "All points of the screen, or so much of them on every side." },
    ],
    example: "{\"quality\":\"full\"}",
  },
  {
    name: "view.scene", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "씬이나 영화 보기", en: "Look at a scene" },
    help: "Looks at a scene, or at a film.",
    args: [
      { name: "id", is: "a text", needed: true, help: "The scene or the film. An empty text is the first film." },
    ],
    example: "{\"id\":\"A\"}",
  },
  {
    name: "view.small", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "작은 그림 고르기", en: "Choose the small picture" },
    help: "Chooses what the small picture beside the big one shows.",
    args: [
      { name: "what", is: "\"above\" or \"chosen\"", needed: true, help: "The scene from above, or what is chosen, alone." },
    ],
    example: "{\"what\":\"above\"}",
  },
  {
    name: "view.swap", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "바꿔 크게", en: "Swap the pictures" },
    help: "Shows in the big picture what the small one shows, and the other way round.",
    args: [],
    example: "{}",
  },
  {
    name: "view.time", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "순간으로 가기", en: "Go to a moment" },
    help: "Goes to a moment of the scene.",
    args: [
      { name: "seconds", is: "a number", needed: true, help: "In seconds." },
    ],
    example: "{\"seconds\":1}",
  },
  {
    name: "view.tool", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "자르기 도구", en: "Take the cut tool" },
    help: "Takes the tool that cuts a shot where it is pressed, or puts it away.",
    args: [],
    example: "{}",
  },
  {
    name: "where", kind: "question", permission: "see", cost: "quick", cancel: false,
    title: { ko: "어디에 있나", en: "Where something is" },
    help: "Where something in a scene is at a moment, which way it faces and how fast it is.",
    args: [
      { name: "placement", is: "pl_…", needed: false, help: "What stands in the scene." },
      { name: "placements", is: "a list, each pl_…", needed: false, help: "Instead of `placement` several at once." },
      { name: "t", is: "a time in flicks", needed: true, help: "The moment of the scene." },
    ],
    example: "{\"placement\":\"pl_…\",\"t\":705600000}",
  },
  {
    name: "window.second", kind: "app", permission: "see", cost: "quick", cancel: false,
    title: { ko: "두 번째 창", en: "Open a second window" },
    help: "Opens a second window that shows one of these, or closes it.",
    args: [
      { name: "shows", is: "\"picture\" or \"timeline\" or \"library\" or \"none\"", needed: true, help: "What it shows. The panels go there and come back when it is closed." },
    ],
    example: "{\"shows\":\"picture\"}",
  },
] as const satisfies readonly About[];
