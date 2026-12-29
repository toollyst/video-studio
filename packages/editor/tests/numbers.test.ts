import { expect, test } from "vitest";
import { fraction } from "../src/values/Numbers.tsx";

test("a speed is written as the simplest fraction that it is", () => {
  const all: [number, [number, number]][] = [
    [0, [0, 1]],
    [0.5, [1, 2]],
    [-0.5, [-1, 2]],
    [1 / 3, [1, 3]],
    [0.35, [7, 20]],
    [24, [24, 1]],
    [24000 / 1001, [24000, 1001]],
    [0.00001, [1, 100_000]],
    [1e12, [1e12, 1]],
  ];
  for (const [speed, is] of all) expect(fraction(speed), `${speed}`).toEqual(is);
  for (let n = 0; n < 1000; n++) {
    const speed = Math.exp(n / 40 - 12);
    const [above, below] = fraction(speed);
    expect(Math.abs(above / below / speed - 1)).toBeLessThan(1e-9);
    expect(below).toBeLessThan(2 ** 32);
  }
});
