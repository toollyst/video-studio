import { useSteady } from "@kopfkino/ui";
import {
  createContext,
  type ReactNode,
  type UIEvent,
  use,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { Args } from "../bridge/messages.ts";
import type { Rate } from "../bridge/time.ts";
import { leastOf, moved, type Sight, stretched, wheeled } from "./stretch.ts";

/** What somebody wants to see of it who does not take the wheel for it. */
export type Shown = Args["view.setTimeline"];

type Stretch = {
  /** How many times as wide as its place all of it is. */
  times: number;
  /** What is seen and as much on both sides, in flicks. Nothing when that is all of it. */
  near: [from: number, to: number] | undefined;
  /** How wide its place is, in CSS pixels. */
  width: number;
  /** A place that shows it. All of them go along with each other. */
  add: (box: HTMLElement) => () => void;
};
const StretchContext = createContext<Stretch | undefined>(undefined);
/** Nothing when it is always seen as a whole. */
export const useStretch = () => use(StretchContext);

/** So long after a hand let go the next picture can still be because of it, in milliseconds. */
const RESTS = 200;
/** What some browsers call a line of a wheel, in points. */
const LINE = 16;
/** Safari alone has these, and no wheel for two fingers. */
type Pinch = Event & { scale: number; clientX: number };

type Props = {
  /** What it is about. Something else is seen as a whole again. */
  of: string | undefined;
  /** How long all of it is, in flicks. Without that it is not stretched. */
  whole: number;
  rate: Rate;
  /** The moment on screen. */
  at: number;
  shown: Shown | undefined;
  children: ReactNode;
};

/** Lets everything in it that shows the same time be made wider, all together. */
export function Stretching({ of, whole, rate, at, shown, children }: Props) {
  const boxes = useRef(new Set<HTMLElement>());
  /** How much is seen at once. Without that it is always all, however long it gets. */
  const [part, setPart] = useState<number>();
  const [width, setWidth] = useState(0);
  /** By halves of what is seen, so that hardly anything is asked for again. */
  const [half, setHalf] = useState(0);
  const is = useRef<Sight>({ left: 0, part: whole, whole });
  const [was, setWas] = useState(of);
  if (was !== of) {
    setWas(of);
    setPart(undefined);
  }
  const seen = Math.min(part ?? whole, whole);
  const times = whole > 0 ? whole / seen : 1;

  const put = useSteady((to: Sight, except?: HTMLElement) => {
    is.current = to;
    setPart(to.part < to.whole ? to.part : undefined);
    setHalf(Math.floor(to.left / (to.part / 2)));
    // As long as what is inside is not as wide yet, a box cannot go there.
    if (to.part === seen) for (const box of boxes.current) if (box !== except) scroll(box);
  });
  const scroll = (box: HTMLElement) => {
    const { left, part } = is.current;
    const to = part > 0 ? (left / part) * box.clientWidth : 0;
    if (Math.abs(box.scrollLeft - to) >= 0.5) box.scrollLeft = to;
  };
  // What is inside is as wide as it says by now.
  // biome-ignore lint/correctness/useExhaustiveDependencies: this is when it is
  useLayoutEffect(() => {
    put(moved({ ...is.current, part: seen, whole }, is.current.left));
  }, [seen, whole, width, put]);

  const wide = useSteady((by: number, x: number) => {
    if (whole > 0) put(stretched(is.current, by, x, leastOf(whole, width, rate)));
  });
  const last = useRef(shown);
  useEffect(() => {
    if (!shown || shown === last.current) return;
    last.current = shown;
    const { from, to, times } = shown;
    const now = is.current;
    if (times) {
      const x = (at - now.left) / now.part;
      return wide(times, x >= 0 && x <= 1 ? x : 0.5);
    }
    const [begin, end] = [Math.max(from ?? 0, 0), Math.min(to ?? whole, whole)];
    const part = Math.max(end - begin, leastOf(whole, width, rate));
    put(moved({ whole, part }, begin));
  });

  /** When a hand let go, or that it did not yet. */
  const held = useRef(Number.NEGATIVE_INFINITY);
  // A film that plays goes on where it is seen, and so does whoever goes through it.
  const before = useRef(at);
  useEffect(() => {
    const { left, part } = is.current;
    const isIn = (t: number) => t >= left && t <= left + part;
    const went = before.current !== at;
    before.current = at;
    if (!went) return;
    const isByHand = performance.now() < held.current + RESTS;
    // One that let go is done with what comes because of it.
    if (Number.isFinite(held.current)) held.current = Number.NEGATIVE_INFINITY;
    if (isIn(at) || isByHand) return;
    put(moved(is.current, at - part / 10));
  }, [at, put]);

  const xOf = (box: HTMLElement, clientX: number) => {
    const { left, width } = box.getBoundingClientRect();
    return width > 0 ? Math.min(Math.max((clientX - left) / width, 0), 1) : 0.5;
  };
  const wheel = useSteady((event: WheelEvent) => {
    const box = event.currentTarget as HTMLElement;
    const by = event.deltaY * (event.deltaMode === 1 ? LINE : 1);
    if (event.ctrlKey || event.metaKey) {
      // The browser would make the whole page larger.
      event.preventDefault();
      return wide(wheeled(by), xOf(box, event.clientX));
    }
    const isAside = event.shiftKey || Math.abs(event.deltaX) > Math.abs(event.deltaY);
    if (isAside || times === 1 || box.scrollHeight > box.clientHeight + 1) return;
    event.preventDefault();
    put(moved(is.current, is.current.left + (by / box.clientWidth) * is.current.part));
  });
  const pinched = useRef(1);
  const pinch = useSteady((event: Event) => {
    event.preventDefault();
    const { scale, clientX } = event as Pinch;
    if (event.type === "gesturechange") {
      wide(scale / pinched.current, xOf(event.currentTarget as HTMLElement, clientX));
    }
    pinched.current = event.type === "gesturechange" ? scale : 1;
  });
  const scrolled = useSteady((event: Event) => {
    const box = event.currentTarget as HTMLElement;
    const { left, part } = is.current;
    // It is where this put it, up to what a browser rounds.
    if (part !== seen || Math.abs(box.scrollLeft - (left / part) * box.clientWidth) < 1) return;
    put(moved(is.current, (box.scrollLeft / box.clientWidth) * part), box);
  });
  const hold = useSteady((event: Event) => {
    held.current = event.type === "pointerdown" ? Number.POSITIVE_INFINITY : performance.now();
  });
  const add = useSteady((box: HTMLElement) => {
    boxes.current.add(box);
    const seen = new ResizeObserver(() => setWidth(box.clientWidth));
    seen.observe(box);
    const ends = new AbortController();
    const how = { signal: ends.signal, passive: false };
    box.addEventListener("wheel", wheel, how);
    box.addEventListener("scroll", scrolled, how);
    for (const type of ["gesturestart", "gesturechange"]) box.addEventListener(type, pinch, how);
    for (const type of ["pointerdown", "pointerup", "pointercancel"])
      box.addEventListener(type, hold, how);
    scroll(box);
    return () => {
      ends.abort();
      seen.disconnect();
      boxes.current.delete(box);
    };
  });

  const stretch = useMemo((): Stretch => {
    const near = (n: number) => Math.round((n * seen) / 2);
    return {
      times,
      near: times > 1 ? [Math.max(near(half - 2), 0), near(half + 5)] : undefined,
      width,
      add,
    };
  }, [times, seen, half, width, add]);
  return <StretchContext value={whole > 0 ? stretch : undefined}>{children}</StretchContext>;
}

type WideProps = {
  className?: string;
  onScroll?: (event: UIEvent<HTMLElement>) => void;
  children: ReactNode;
};

/** Shows a part of what is as wide as all of the time. */
export function Wide({ className = "", onScroll, children }: WideProps) {
  const stretch = useStretch();
  const box = useRef<HTMLDivElement>(null);
  const add = stretch?.add;
  useLayoutEffect(() => (box.current ? add?.(box.current) : undefined), [add]);
  const times = stretch?.times ?? 1;
  return (
    <div
      ref={box}
      className={`wide ${className}`}
      data-times={times > 1 ? times : undefined}
      onScroll={onScroll}
    >
      <div style={{ width: `${times * 100}%` }}>{children}</div>
    </div>
  );
}
