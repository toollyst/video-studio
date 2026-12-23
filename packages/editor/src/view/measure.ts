/** How many real points a canvas covers now, as good as every browser can tell. */
export function points(canvas: HTMLCanvasElement): [width: number, height: number] {
  const { width, height } = canvas.getBoundingClientRect();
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
  const guess = () => tell(...points(canvas));
  const observer = new ResizeObserver(([entry]) => {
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
    scale = matchMedia(`(resolution: ${devicePixelRatio}dppx)`);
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
