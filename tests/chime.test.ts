import { describe, expect, it } from "vitest";
import { CHIME, chimeSamples } from "../src/chime";

describe("the chime", () => {
  const rate = 8000;
  const samples = chimeSamples(rate);
  const loudest = samples.reduce((most, sample) => Math.max(most, Math.abs(sample)), 0);

  it("is soft and never clips", () => {
    expect(loudest).toBeGreaterThan(0.4);
    expect(loudest).toBeLessThan(0.5);
  });

  it("starts and ends in silence, so that it does not click", () => {
    expect(samples[0]).toBe(0);
    expect(Math.abs(samples[samples.length - 1])).toBe(0);
  });

  it("is short and dry, and long enough for its last note to ring", () => {
    const seconds = samples.length / rate;
    expect(seconds).toBeGreaterThan(CHIME[CHIME.length - 1].at + 0.5);
    expect(seconds).toBeLessThan(1.5);
  });
});
