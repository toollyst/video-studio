import { type ReactNode, useEffect, useEffectEvent } from "react";
import { createPortal } from "react-dom";
import type { Args } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";

type Shows = Args["window.second"]["shows"];
export type Second = { window: Window; shows: Exclude<Shows, "none"> };

/** The buttons that open a second window and close it. */
export function SecondButtons({ open }: { open: boolean }) {
  if (open) {
    return (
      <Do name="window.second" given={{ shows: "none" }}>
        Close the second window
      </Do>
    );
  }
  return (
    <details className="second">
      <summary data-do="window.second">Second window</summary>
      {(["picture", "timeline", "library"] as const).map((shows) => (
        <Do key={shows} name="window.second" given={{ shows }}>
          {shows[0]?.toUpperCase() + shows.slice(1)}
        </Do>
      ))}
    </details>
  );
}

type Props = Second & {
  /** Hears that it is gone, whoever closed it. */
  closed: () => void;
  children: ReactNode;
};

/** A window that shows a part of this page. It has no engine and no project of its own. */
export function SecondWindow({ window: there, shows, closed, children }: Props) {
  const end = useEffectEvent(closed);
  useEffect(() => {
    const { document: page } = there;
    page.title = document.title;
    for (const style of document.querySelectorAll("style, link[rel=stylesheet]")) {
      const copy = page.importNode(style, true);
      // Its own address is an empty one.
      if ("href" in style) copy.setAttribute("href", `${style.href}`);
      page.head.append(copy);
    }
    // One that is loaded again is empty, and nobody could fill it.
    const gone = () => {
      there.close();
      end();
    };
    const look = setInterval(() => there.closed && end(), 500);
    const leave = () => there.close();
    there.addEventListener("pagehide", gone);
    window.addEventListener("pagehide", leave);
    return () => {
      clearInterval(look);
      there.removeEventListener("pagehide", gone);
      window.removeEventListener("pagehide", leave);
    };
  }, [there]);
  return createPortal(<main data-second={shows}>{children}</main>, there.document.body);
}
