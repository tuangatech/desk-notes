import { describe, expect, it } from "vitest";

import { Coalescer } from "../src/rec-drag";
import { type RecView, allowed, barOf, clock, headerOf, isRed, sizeText } from "../src/rec-bar";

const view = (over: Partial<RecView> = {}): RecView => ({
  phase: "ready",
  fps: 8,
  quality: "medium",
  format: "gif",
  width: 640,
  height: 360,
  ms: 0,
  frames: 0,
  progress: 0,
  error: null,
  ...over,
});

describe("the clock", () => {
  it("counts whole seconds and never passes the longest recording", () => {
    expect(clock(0)).toBe("00:00");
    expect(clock(7999)).toBe("00:07");
    expect(clock(60_000)).toBe("01:00");
    expect(clock(75_000)).toBe("01:00");
    expect(clock(-5)).toBe("00:00");
  });
});

describe("what each state allows", () => {
  it("lets the frame move, resize, close, choose and record only when it is ready", () => {
    expect(allowed(view())).toEqual({ move: true, close: true, record: true, stop: false, choose: true });
    for (const phase of ["starting", "recording", "saving"] as const) {
      const a = allowed(view({ phase }));
      expect([a.move, a.close, a.record, a.choose], phase).toEqual([false, false, false, false]);
    }
  });

  it("offers Stop only while recording", () => {
    expect(allowed(view({ phase: "recording" })).stop).toBe(true);
    expect(allowed(view({ phase: "starting" })).stop).toBe(false);
    expect(allowed(view({ phase: "saving" })).stop).toBe(false);
  });

  it("turns the frame red from Record until the recording ends", () => {
    expect(isRed(view())).toBe(false);
    expect(isRed(view({ phase: "starting" }))).toBe(true);
    expect(isRed(view({ phase: "recording" }))).toBe(true);
    expect(isRed(view({ phase: "saving" }))).toBe(false);
  });
});

describe("the header", () => {
  it("names the frame and shows the size of the clear area while it can be changed", () => {
    expect(sizeText(view())).toBe("640 × 360");
    expect(headerOf(view())).toEqual({ title: "Screen recorder", size: "640 × 360", live: false });
  });

  it("says Recording, live and with no size, from Record on", () => {
    expect(headerOf(view({ phase: "starting" }))).toEqual({ title: "Recording", size: null, live: true });
    expect(headerOf(view({ phase: "recording" })).live).toBe(true);
    expect(headerOf(view({ phase: "saving" }))).toEqual({ title: "Saving", size: null, live: false });
  });
});

describe("the bar", () => {
  it("offers the choices and Record when ready", () => {
    expect(barOf(view())).toMatchObject({ choices: true, note: null, readout: null, button: "record" });
  });

  it("says Starting… with no button", () => {
    expect(barOf(view({ phase: "starting" }))).toMatchObject({ choices: false, note: "Starting…", button: null });
  });

  it("shows the time of the longest and the frames, with Stop, while recording", () => {
    const bar = barOf(view({ phase: "recording", ms: 7200, frames: 41 }));
    expect(bar.readout).toEqual({ time: "00:07", of: "/ 01:00", frames: "41 frames", fraction: 0.12 });
    expect(bar).toMatchObject({ choices: false, button: "stop" });
    expect(barOf(view({ phase: "recording", ms: 0, frames: 1 })).readout?.frames).toBe("1 frame");
    expect(barOf(view({ phase: "recording", ms: 99_000 })).readout?.fraction).toBe(1);
  });

  it("says it is making the GIF with how far it is, kept between 0 and 1", () => {
    expect(barOf(view({ phase: "saving", progress: 0.4 }))).toMatchObject({ progress: 0.4, button: null, choices: false });
    expect(barOf(view({ phase: "saving", progress: 7 })).progress).toBe(1);
    expect(barOf(view({ phase: "saving", progress: -1 })).progress).toBe(0);
  });

  it("puts an error in place of the choices, and still offers Record", () => {
    expect(barOf(view({ error: "No picture" }))).toMatchObject({
      note: "No picture",
      isError: true,
      choices: false,
      button: "record",
    });
  });
});

describe("the drag", () => {
  it("sends one call at a time and adds up what came meanwhile", async () => {
    const sent: [number, number][] = [];
    let release: () => void = () => {};
    const coalescer = new Coalescer((dx, dy) => {
      sent.push([dx, dy]);
      return new Promise<void>((resolve) => {
        release = resolve;
      });
    });
    coalescer.add(1, 2);
    coalescer.add(3, 4);
    coalescer.add(5, 6);
    expect(sent).toEqual([[1, 2]]);
    release();
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
    expect(sent).toEqual([[1, 2], [8, 10]]);
  });

  it("sends nothing for no movement, and goes on after a failed call", async () => {
    const sent: number[] = [];
    const coalescer = new Coalescer((dx) => {
      sent.push(dx);
      return Promise.reject(new Error("no"));
    });
    coalescer.add(0, 0);
    expect(sent).toEqual([]);
    coalescer.add(2, 0);
    await new Promise((r) => setTimeout(r, 0));
    coalescer.add(3, 0);
    expect(sent).toEqual([2, 3]);
  });
});
