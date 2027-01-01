import { entered } from "@kopfkino/ui";
import { type KeyboardEvent, useId, useLayoutEffect, useRef, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Outline, Refused } from "../bridge/messages.ts";
import { Do, type Doing } from "../Do.tsx";
import { useDefaults, useLastly } from "../use.ts";
import { sceneText } from "./useSeeking.ts";

type Said = Exclude<Answers["project.find"], Refused>;
export type Thing = Said["found"][number];

/** What is looked for, and whether only in the scene on screen. */
export type Seeking = {
  text: string;
  all: boolean;
  /** Another number each time somebody wants to type there. */
  turn: number;
};

type Props = Pick<Doing, "act"> & {
  engine: Engine | undefined;
  outline: Outline;
  seeking: Seeking;
  type: (text: string) => void;
  /** The scene that is on screen. */
  scene: string | undefined;
};

const KINDS: Record<Thing["kind"], string> = {
  film: "Films",
  scene: "Scenes",
  location: "Places",
  entity: "Entities",
  marker: "Markers",
  track: "Tracks",
  sound: "Sounds",
  shot: "Shots",
  camera: "Cameras",
  placement: "In the scenes",
  line: "What is said",
};

/** Finds what is in the project by a few letters, and goes there. */
export function Things({ engine, outline, seeking, type, scene, act }: Props) {
  const { text, turn } = seeking;
  const all = seeking.all || !scene;
  const { most } = useDefaults().editor.find;
  const args = { text, most, ...(!all && { scene }) };
  const said = useLastly(engine, "project.find", args);
  const { count, found } = said && !("refused" in said) ? said : { count: 0, found: [] };
  // Those of a kind are together, and the kind of the best one comes first.
  const groups = [...Map.groupBy(found, ({ kind }) => kind)];
  const lines = groups.flatMap(([, its]) => its);
  const [at, setAt] = useState(0);
  /** The one for which somebody has to go to another scene, and what is to be said of it. */
  const [far, setFar] = useState("");
  const field = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const name = useId();
  // biome-ignore lint/correctness/useExhaustiveDependencies: another turn is when
  useLayoutEffect(() => {
    field.current?.focus();
    field.current?.select();
  }, [turn]);

  const afresh = () => {
    setAt(0);
    setFar("");
  };
  const pick = (one: Thing | undefined) => {
    if (!one) return;
    const isFar = one.scene !== scene && (one.kind === "placement" || one.kind === "camera");
    if (isFar && far !== one.id) return setFar(one.id);
    setFar("");
    act("find.show", { id: one.id, ...(isFar && { leave: true }) });
  };
  const to = (next: number) => {
    if (next < 0 || next >= lines.length) return;
    setAt(next);
    setFar("");
    list.current?.querySelectorAll("[role=option]")[next]?.scrollIntoView({ block: "nearest" });
  };
  const press = (event: KeyboardEvent) => {
    const { key } = event;
    if (entered(event.nativeEvent)) pick(lines[at]);
    else if (event.nativeEvent.isComposing || event.keyCode === 229) return;
    else if (key === "ArrowDown" || key === "ArrowUp") to(at + (key === "ArrowDown" ? 1 : -1));
    else if (key === "Escape") {
      if (far) setFar("");
      else act("find.things", { on: false });
    } else return;
    event.preventDefault();
    event.stopPropagation();
  };
  const where = ({ kind, scene: its, film }: Thing) => {
    const isIn = its && its !== scene && !["scene", "shot"].includes(kind);
    const of = film && kind !== "film" && outline.films.length > 1;
    return [isIn && sceneText(outline, its), of && outline.films.find((is) => is.id === film)?.name]
      .filter(Boolean)
      .join(", ");
  };
  const one = lines[at];
  return (
    <section className="things" aria-label="Find a thing">
      <input
        ref={field}
        role="combobox"
        aria-label={all ? "Find in the whole project" : "Find in this scene"}
        placeholder={all ? "Find in the whole project" : "Find in this scene"}
        aria-expanded
        aria-controls={name}
        aria-activedescendant={one && `${name} ${at}`}
        data-do="find.things"
        value={text}
        onChange={({ target }) => {
          afresh();
          type(target.value);
        }}
        onKeyDown={press}
      />{" "}
      <Do
        name="find.things"
        given={{ all: !seeking.all }}
        aria-pressed={all}
        off={scene ? undefined : "There is no scene on screen"}
      >
        In all scenes
      </Do>{" "}
      <Do name="find.things" given={{ on: false }}>
        Close
      </Do>
      <div ref={list} id={name} role="listbox" aria-label="What was found">
        {groups.map(([kind, its]) => (
          // biome-ignore lint/a11y/useSemanticElements: nobody fills in anything here
          <div key={kind} role="group" aria-label={KINDS[kind]}>
            <small>{KINDS[kind]}</small>
            {its.map((is) => {
              const n = lines.indexOf(is);
              return (
                // biome-ignore lint/a11y/useKeyWithClickEvents: the field above has the keys
                <div
                  key={is.id}
                  id={`${name} ${n}`}
                  role="option"
                  tabIndex={-1}
                  data-do="find.show"
                  data-found={is.id}
                  aria-selected={n === at}
                  onClick={() => {
                    setAt(n);
                    pick(is);
                  }}
                >
                  {is.field === "name" ? <Marked {...is} /> : is.name || "(no name)"}{" "}
                  <small>
                    {is.field !== "name" && (
                      <>
                        {is.field}: <Marked {...is} />{" "}
                      </>
                    )}
                    {where(is)}
                  </small>
                </div>
              );
            })}
          </div>
        ))}
      </div>
      {far && one && (
        <p>
          It is {sceneText(outline, one.scene ?? "")}. What is on screen changes when you go there.{" "}
          <Do name="find.show" given={{ id: far, leave: true }} onClick={() => pick(one)}>
            Go there
          </Do>
        </p>
      )}
      <output>{saysHow(text, found.length, count)}</output>
    </section>
  );
}

function saysHow(text: string, shown: number, count: number): string {
  if (text.trim() === "") return "";
  if (count === 0) return "Nothing is called that";
  return shown < count ? `The best ${shown} of ${count}` : `${count} found`;
}

/** A text in which the letters are marked that were typed. */
function Marked({ text, at }: Pick<Thing, "text" | "at">) {
  const letters = [...text];
  let before = 0;
  const parts = at.flatMap(([from = 0, to = 0]) => {
    const plain = letters.slice(before, from).join("");
    before = to;
    return [plain, <mark key={from}>{letters.slice(from, to).join("")}</mark>];
  });
  return (
    <>
      {parts}
      {letters.slice(before).join("")}
    </>
  );
}
