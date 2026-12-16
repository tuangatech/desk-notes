import { describe, expect, it } from "vitest";
import { CHIME, chimeSamples, reminderSamples } from "../src/chime";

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

describe("the ring of a reminder", () => {
  const rate = 8000;
  const samples = reminderSamples(rate);
  const loudest = samples.reduce((most, sample) => Math.max(most, Math.abs(sample)), 0);

  it("is as soft as the chime and never clips", () => {
    expect(loudest).toBeGreaterThan(0.4);
    expect(loudest).toBeLessThan(0.5);
  });

  it("starts and ends in silence, so that it does not click", () => {
    expect(samples[0]).toBe(0);
    expect(Math.abs(samples[samples.length - 1])).toBe(0);
  });

  it("is a few seconds long and says its phrase twice, the second time softer", () => {
    const seconds = samples.length / rate;
    expect(seconds).toBeGreaterThan(3);
    expect(seconds).toBeLessThan(5);
    const peak = (from: number, to: number) =>
      samples
        .slice(Math.round(from * rate), Math.round(to * rate))
        .reduce((most, sample) => Math.max(most, Math.abs(sample)), 0);
    expect(peak(1.7, 3)).toBeLessThan(peak(0, 1.2) * 0.8);
  });

  it("is told apart from the chime", () => {
    expect(samples.length).toBeGreaterThan(chimeSamples(rate).length * 2);
  });
});
