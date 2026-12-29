import { describe, expect, it } from "vitest";

import { Coalescer } from "../src/rec-drag";
import {
  FPS_CHOICES,
  SHAPES,
  type RecView,
  allowed,
  barOf,
  clock,
  fileSizeText,
  fpsChoices,
  headerOf,
  isRed,
  shapeIcon,
  sizeText,
  sizeTip,
  startingNote,
  isControl,
  longestMs,
  offersFull,
  offersSound,
  screenChoice,
} from "../src/rec-bar";

const view = (over: Partial<RecView> = {}): RecView => ({
  phase: "ready",
  fps: 8,
  quality: "medium",
  format: "gif",
  shape: "free",
  screens: [[1920, 1080]],
  screen: 0,
  mp4: false,
  sound: false,
  canSound: false,
  width: 640,
  height: 360,
  fileWidth: 640,
  fileHeight: 360,
  ms: 0,
  bytes: 0,
  notice: null,
  progress: 0,
  error: null,
  ...over,
});

describe("the clock", () => {
  it("counts whole seconds and never passes the longest recording", () => {
    expect(clock(0, 60_000)).toBe("00:00");
    expect(clock(7999, 60_000)).toBe("00:07");
    expect(clock(60_000, 60_000)).toBe("01:00");
    expect(clock(75_000, 60_000)).toBe("01:00");
    expect(clock(75_000, 120_000)).toBe("01:15");
    expect(clock(-5, 60_000)).toBe("00:00");
  });

  it("gives a GIF a minute and an MP4 two", () => {
    expect([longestMs("gif"), longestMs("mp4")]).toEqual([60_000, 120_000]);
    const bar = barOf(view({ phase: "recording", format: "mp4", ms: 90_000 }));
    expect(bar.readout).toMatchObject({ time: "01:30", of: "/ 02:00", fraction: 0.75 });
    expect(barOf(view({ phase: "recording", ms: 30_000 })).readout).toMatchObject({ of: "/ 01:00", fraction: 0.5 });
  });
});

describe("a whole screen", () => {
  const full = (over: Partial<RecView> = {}) => view({ shape: "full", format: "mp4", mp4: true, ...over });
  const two = { screens: [[2560, 1600], [1920, 1080]] as [number, number][] };

  it("is offered for an MP4 only", () => {
    expect(offersFull(view({ format: "mp4", mp4: true }))).toBe(true);
    expect(offersFull(view({ format: "gif", mp4: true }))).toBe(false);
    expect(offersFull(view({ format: "mp4", mp4: false }))).toBe(false);
    expect(SHAPES.map((shape) => shape.name)).toContain("full");
  });

  it("offers a choice of screen, with its size, when there are two or more", () => {
    expect(screenChoice(full())).toBeNull();
    expect(screenChoice(full(two))).toEqual({ count: 2, chosen: 0, size: "2560 × 1600" });
    expect(screenChoice(full({ ...two, screen: 1 }))?.size).toBe("1920 × 1080");
    expect(screenChoice(full({ ...two, phase: "recording" }))).toBeNull();
    expect(screenChoice(view(two))).toBeNull();
  });

  it("has a small control from Record on, which can be moved and is never resized", () => {
    expect(isControl(full())).toBe(false);
    expect(isControl(view({ phase: "recording" }))).toBe(false);
    for (const phase of ["starting", "recording", "paused", "saving"] as const) {
      expect(isControl(full({ phase })), phase).toBe(true);
      expect(allowed(full({ phase })).move, phase).toBe(true);
    }
    expect([allowed(full()).move, allowed(full()).resize, allowed(full()).close]).toEqual([true, false, true]);
  });

  it("calls the area the screen when the file is smaller", () => {
    const smaller = full({ width: 2560, height: 1600, fileWidth: 1280, fileHeight: 800 });
    expect(sizeTip(smaller)).toContain("The screen is 2560 × 1600.");
  });
});

describe("what each state allows", () => {
  it("lets the frame move, resize, close, choose and record only when it is ready", () => {
    expect(allowed(view())).toEqual({
      move: true,
      resize: true,
      close: true,
      record: true,
      pause: false,
      resume: false,
      stop: false,
      choose: true,
    });
    for (const phase of ["starting", "recording", "saving"] as const) {
      const a = allowed(view({ phase }));
      expect([a.move, a.resize, a.close, a.record, a.choose], phase).toEqual([false, false, false, false, false]);
    }
  });

  it("lets the frame be moved while paused, but not resized, closed or changed", () => {
    const a = allowed(view({ phase: "paused" }));
    expect([a.move, a.resize, a.close, a.record, a.choose]).toEqual([true, false, false, false, false]);
  });

  it("offers Pause while recording, Resume while paused, and Stop in both", () => {
    const recording = allowed(view({ phase: "recording" }));
    expect([recording.pause, recording.resume, recording.stop]).toEqual([true, false, true]);
    const paused = allowed(view({ phase: "paused" }));
    expect([paused.pause, paused.resume, paused.stop]).toEqual([false, true, true]);
    for (const phase of ["ready", "starting", "saving"] as const) {
      const a = allowed(view({ phase }));
      expect([a.pause, a.resume, a.stop], phase).toEqual([false, false, false]);
    }
  });

  it("turns the frame red from Record until the recording ends", () => {
    expect(isRed(view())).toBe(false);
    expect(isRed(view({ phase: "starting" }))).toBe(true);
    expect(isRed(view({ phase: "recording" }))).toBe(true);
    expect(isRed(view({ phase: "saving" }))).toBe(false);
  });

  it("is not red while paused: nothing is being filmed", () => {
    expect(isRed(view({ phase: "paused" }))).toBe(false);
  });
});

describe("the header", () => {
  it("names the frame and shows the size of the clear area while it can be changed", () => {
    expect(sizeText(view())).toBe("640 × 360");
    expect(headerOf(view())).toEqual({ title: "Screen recorder", size: "640 × 360", live: false, paused: false });
  });
  it("says about how big the file will be", () => {
    expect(fileSizeText(0)).toBe("< 1 KB");
    expect(fileSizeText(999)).toBe("< 1 KB");
    expect(fileSizeText(240_400)).toBe("≈ 240 KB");
    expect(fileSizeText(1_460_000)).toBe("≈ 1.5 MB");
  });

  it("says Recording, live and with no size, from Record on", () => {
    expect(headerOf(view({ phase: "starting" }))).toEqual({ title: "Recording", size: null, live: true, paused: false });
    expect(headerOf(view({ phase: "recording" })).live).toBe(true);
    expect(headerOf(view({ phase: "saving" }))).toEqual({ title: "Saving", size: null, live: false, paused: false });
    expect(headerOf(view({ phase: "paused" }))).toEqual({ title: "Paused", size: null, live: false, paused: true });
  });
});

describe("the bar", () => {
  it("offers the choices and Record when ready", () => {
    expect(barOf(view())).toMatchObject({ choices: true, note: null, readout: null, buttons: ["record"] });
  });

  it("says Starting... with no button", () => {
    expect(barOf(view({ phase: "starting" }))).toMatchObject({ choices: false, note: "Starting...", buttons: [] });
  });

  it("shows the time of the longest and the file size, with Stop, while recording", () => {
    const bar = barOf(view({ phase: "recording", ms: 7200, bytes: 240_400 }));
    expect(bar.readout).toEqual({ time: "00:07", of: "/ 01:00", size: "≈ 240 KB", fraction: 0.12 });
    expect(bar).toMatchObject({ choices: false, buttons: ["pause", "stop"] });
    expect(barOf(view({ phase: "recording", ms: 0, bytes: 500 })).readout?.size).toBe("< 1 KB");
    expect(barOf(view({ phase: "recording", ms: 99_000 })).readout?.fraction).toBe(1);
  });

  it("shows the same time and size while paused, with Resume and Stop", () => {
    const bar = barOf(view({ phase: "paused", ms: 7200, bytes: 240_400 }));
    expect(bar.readout).toEqual({ time: "00:07", of: "/ 01:00", size: "≈ 240 KB", fraction: 0.12 });
    expect(bar).toMatchObject({ choices: false, buttons: ["resume", "stop"] });
  });

  it("says it is making the GIF with how far it is, kept between 0 and 1", () => {
    expect(barOf(view({ phase: "saving", progress: 0.4 }))).toMatchObject({ progress: 0.4, buttons: [], choices: false });
    expect(barOf(view({ phase: "saving", progress: 7 })).progress).toBe(1);
    expect(barOf(view({ phase: "saving", progress: -1 })).progress).toBe(0);
    expect(barOf(view({ phase: "saving" })).note).toBe("Making the GIF…");
    expect(barOf(view({ phase: "saving", format: "mp4" })).note).toBe("Making the MP4…");
    expect(barOf(view({ phase: "saving", notice: "Disk nearly full: stopped at 00:41." })).note).toBe(
      "Disk nearly full: stopped at 00:41. Making the GIF…",
    );
  });

  it("puts an error in place of the choices, with OK to go back and Record to try again", () => {
    expect(barOf(view({ error: "No picture" }))).toMatchObject({
      note: "No picture",
      isError: true,
      choices: false,
      buttons: ["ok", "record"],
    });
  });
});

describe("the drag", () => {
  it("sends one call at a time and adds up what came meanwhile", async () => {
    const sent: [number, number, boolean][] = [];
    let release: () => void = () => {};
    const coalescer = new Coalescer((dx, dy, last) => {
      sent.push([dx, dy, last]);
      return new Promise<void>((resolve) => {
        release = resolve;
      });
    });
    coalescer.add(1, 2);
    coalescer.add(3, 4);
    coalescer.add(5, 6);
    expect(sent).toEqual([[1, 2, false]]);
    release();
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
    expect(sent).toEqual([[1, 2, false], [8, 10, false]]);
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

  it("sends that the drag is over after the calls before it, even with no movement", async () => {
    const sent: [number, number, boolean][] = [];
    let release: () => void = () => {};
    const coalescer = new Coalescer((dx, dy, last) => {
      sent.push([dx, dy, last]);
      return new Promise<void>((resolve) => {
        release = resolve;
      });
    });
    coalescer.add(4, 0);
    coalescer.finish();
    expect(sent).toEqual([[4, 0, false]]);
    release();
    await new Promise((r) => setTimeout(r, 0));
    expect(sent).toEqual([[4, 0, false], [0, 0, true]]);
    release();
    await new Promise((r) => setTimeout(r, 0));
    // It is sent once.
    expect(sent.length).toBe(2);
  });

  it("sends a first movement at once, before the end of the drag is known", () => {
    const sent: [number, number, boolean][] = [];
    const coalescer = new Coalescer((dx, dy, last) => {
      sent.push([dx, dy, last]);
      return Promise.resolve();
    });
    coalescer.add(1, 1);
    coalescer.finish();
    expect(sent[0]).toEqual([1, 1, false]);
  });
});

describe("the second before recording", () => {
  it("loses a dot every quarter of a second, to none", () => {
    expect([0, 100, 249, 250, 499, 500, 749, 750, 999, 1000, 5000].map(startingNote)).toEqual([
      "Starting...",
      "Starting...",
      "Starting...",
      "Starting..",
      "Starting..",
      "Starting.",
      "Starting.",
      "Starting",
      "Starting",
      "Starting",
      "Starting",
    ]);
  });
});

describe("the frame rates", () => {
  it("are four for each format, five together, as the recorder has them", () => {
    expect(fpsChoices("gif")).toEqual([5, 8, 10, 15]);
    expect(fpsChoices("mp4")).toEqual([8, 10, 15, 30]);
    expect([...FPS_CHOICES]).toEqual([5, 8, 10, 15, 30]);
    for (const format of ["gif", "mp4"] as const) for (const fps of fpsChoices(format)) expect(FPS_CHOICES).toContain(fps);
  });
});

describe("the shapes of the frame", () => {
  it("offers free, three ratios that are not portrait, and a whole screen, free first", () => {
    expect(SHAPES.map((shape) => shape.name)).toEqual(["free", "1:1", "4:3", "3:2", "full"]);
    expect(SHAPES[0].ratio).toBeNull();
    for (const { name, ratio } of SHAPES.filter((shape) => shape.ratio !== null)) {
      const [a, b] = ratio!;
      expect(name).toBe(`${a}:${b}`);
      expect(a).toBeGreaterThanOrEqual(b);
    }
  });

  it("draws each ratio as a rectangle of that shape and about the same area", () => {
    for (const { ratio } of SHAPES.filter((shape) => shape.ratio !== null)) {
      const { width, height } = shapeIcon(ratio!);
      expect(width / height).toBeCloseTo(ratio![0] / ratio![1], 1);
      expect(width * height).toBeGreaterThan(140);
      expect(width * height).toBeLessThan(160);
    }
    expect(shapeIcon([1, 1])).toEqual({ width: 12.2, height: 12.2 });
  });
});

describe("the size in the header", () => {
  it("says the file's size when it is another", () => {
    expect(sizeText(view({ width: 2400, height: 1350, fileWidth: 1280, fileHeight: 720 }))).toBe("1280 × 720");
    // A Retina Mac: the file has more pixels than the area has points.
    expect(sizeText(view({ fileWidth: 1280, fileHeight: 720 }))).toBe("1280 × 720");
  });

  it("tells the clear area in the tip when the file is another size", () => {
    expect(sizeTip(view({ width: 554, height: 246, fileWidth: 1000, fileHeight: 444 }))).toBe(
      "The size of the pictures in the file. The clear area is 554 × 246.",
    );
    expect(sizeTip(view())).toBe("The size of the pictures in the file.");
  });

  it("says one size when only the edge differs: a pixel a side on Windows, and one to make it even", () => {
    expect(sizeText(view({ fileWidth: 638, fileHeight: 358 }))).toBe("640 × 360");
    expect(sizeText(view({ width: 711, height: 383, fileWidth: 708, fileHeight: 380 }))).toBe("711 × 383");
  });
});

describe("sound", () => {
  it("is offered for an MP4 where it can be had, on or off, and never for a GIF", () => {
    expect(offersSound(view({ mp4: true, canSound: true, format: "mp4" }))).toBe(true);
    expect(offersSound(view({ mp4: true, canSound: true, format: "mp4", shape: "full" }))).toBe(true);
    expect(offersSound(view({ mp4: true, canSound: true, format: "gif", sound: true }))).toBe(false);
    expect(offersSound(view({ mp4: true, canSound: false, format: "mp4", sound: true }))).toBe(false);
  });
});
