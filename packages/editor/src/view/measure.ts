/** The window a canvas is in. Each has its own screen. */
const windowOf = (canvas: HTMLCanvasElement) => canvas.ownerDocument.defaultView ?? window;

/** How many real points a canvas covers now, as good as every browser can tell. */
export function points(canvas: HTMLCanvasElement): [width: number, height: number] {
  const { width, height } = canvas.getBoundingClientRect();
  const { devicePixelRatio } = windowOf(canvas);
  return [Math.round(width * devicePixelRatio), Math.round(height * devicePixelRatio)];
}

/**
 * Tells how many real points a canvas covers on this screen, now and whenever that changes.
 * Gives back how to stop that.
 */
export function measure(
  canvas: HTMLCanvasElement,
  tell: (width: number, height: number) => void,
): () => void {
  const there = windowOf(canvas);
  const guess = () => tell(...points(canvas));
  const observer = new there.ResizeObserver(([entry]) => {
    const box = entry?.devicePixelContentBoxSize?.[0];
    if (box) tell(box.inlineSize, box.blockSize);
    else guess();
  });
  try {
    observer.observe(canvas, { box: "device-pixel-content-box" });
    return () => observer.disconnect();
  } catch {
    // Safari does not know its points. It does not say either when only their size changes.
    observer.observe(canvas);
  }
  let scale: MediaQueryList;
  const listen = () => {
    scale = there.matchMedia(`(resolution: ${there.devicePixelRatio}dppx)`);
    scale.addEventListener("change", again, { once: true });
  };
  const again = () => {
    guess();
    listen();
  };
  listen();
  return () => {
    observer.disconnect();
    scale.removeEventListener("change", again);
  };
}
