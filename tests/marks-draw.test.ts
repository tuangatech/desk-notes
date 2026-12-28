import { describe, expect, it } from "vitest";

import type { Mark } from "../src/marks";
import { drawMarks } from "../src/marks-draw";

/** A stand-in for a canvas context that writes down each drawing call with the shadow it had. */
type Call = { name: string; blur: number; args: unknown[]; cap: unknown; width: unknown; stroke: unknown };

function recorder(): { ctx: CanvasRenderingContext2D; calls: Call[] } {
  const calls: Call[] = [];
  const state: Record<string, unknown> = { shadowBlur: 0 };
  const ctx = new Proxy(state, {
    get: (target, name: string) => {
      if (name in target) return target[name];
      return (...args: unknown[]) => {
        calls.push({ name, blur: Number(target.shadowBlur), args, cap: target.lineCap, width: target.lineWidth, stroke: target.strokeStyle });
      };
    },
    set: (target, name: string, value: unknown) => {
      target[name] = value;
      return true;
    },
  }) as unknown as CanvasRenderingContext2D;
  return { ctx, calls };
}

const arrow: Mark = { id: 1, kind: "arrow", color: "red", width: "medium", dash: "solid", from: { x: 0, y: 0 }, to: { x: 100, y: 0 } };
const box: Mark = { id: 2, kind: "rect", color: "blue", width: "medium", dash: "solid", x: 10, y: 10, w: 50, h: 40 };
const text: Mark = { id: 3, kind: "text", color: "white", x: 5, y: 5, text: "Hi", size: "medium" };

describe("the shadow of marks", () => {
  it("falls under an arrow's line and head", () => {
    const { ctx, calls } = recorder();
    drawMarks(ctx, [arrow], 2);
    const drawn = calls.filter((call) => call.name === "stroke" || call.name === "fill");
    expect(drawn).toHaveLength(2);
    // 4 points of blur, on a Retina screen 8 pixels.
    for (const call of drawn) expect(call.blur).toBe(8);
  });

  it("falls under a rectangle's outline but not under its fill", () => {
    const { ctx, calls } = recorder();
    drawMarks(ctx, [box], 1);
    expect(calls.find((call) => call.name === "fillRect")?.blur).toBe(0);
    expect(calls.find((call) => call.name === "strokeRect")?.blur).toBe(4);
  });

  it("does not fall under text, nor carry on from a mark before it to one after it", () => {
    const { ctx, calls } = recorder();
    drawMarks(ctx, [arrow, text, box], 1);
    expect(calls.find((call) => call.name === "fillText")?.blur).toBe(0);
    expect(calls.find((call) => call.name === "strokeText")?.blur).toBe(0);
    expect(calls.find((call) => call.name === "fillRect")?.blur).toBe(0);
  });
});

describe("the outline of text", () => {
  const outline = (mark: Mark) => {
    const { ctx, calls } = recorder();
    drawMarks(ctx, [mark], 2);
    return calls.filter((call) => call.name === "strokeText" || call.name === "fillText");
  };

  it("is drawn before the letters, reaching 1 point beyond them, on any screen", () => {
    const [outer, inner] = outline(text);
    expect(outer?.name).toBe("strokeText");
    expect(inner?.name).toBe("fillText");
    // Half of the line width is hidden under the letters: 1 point beyond, 2 across, 4 pixels at unit 2.
    expect(outer?.width).toBe(4);
  });

  it("is white around dark colours and dark around pale ones", () => {
    expect(outline({ ...text, color: "red" })[0]?.stroke).toBe("#ffffff");
    expect(outline({ ...text, color: "black" })[0]?.stroke).toBe("#ffffff");
    expect(outline({ ...text, color: "white" })[0]?.stroke).toBe("#1b1b1b");
    expect(outline({ ...text, color: "yellow" })[0]?.stroke).toBe("#1b1b1b");
  });

  it("is drawn for each line", () => {
    expect(outline({ ...text, text: "a\nb" })).toHaveLength(4);
  });
});

describe("the line of marks", () => {
  const dashes = (calls: Call[]) => calls.filter((call) => call.name === "setLineDash").map((call) => call.args[0]);

  it("is solid with round ends for a solid line", () => {
    const { ctx, calls } = recorder();
    drawMarks(ctx, [arrow], 1);
    expect(dashes(calls)[0]).toEqual([]);
    expect(calls.find((call) => call.name === "stroke")?.cap).toBe("round");
  });

  it("is dashed in line widths, with square ends, and a rectangle's edge too", () => {
    const { ctx, calls } = recorder();
    drawMarks(ctx, [{ ...arrow, dash: "dash", width: "thick" }, { ...box, dash: "dashdot" }], 2);
    // thick is 5 points: 10 pixels at unit 2; dashes are 4 and 3 of those. Medium is 6 pixels.
    expect(dashes(calls)).toContainEqual([40, 30]);
    expect(dashes(calls)).toContainEqual([24, 15, 6, 15]);
    expect(calls.find((call) => call.name === "stroke")?.cap).toBe("butt");
  });

  it("draws the head of a dashed arrow solid", () => {
    const { ctx, calls } = recorder();
    drawMarks(ctx, [{ ...arrow, dash: "dash" }], 1);
    const order = calls.filter((call) => call.name === "setLineDash" || call.name === "fill").map((call) => call.name);
    expect(order).toEqual(["setLineDash", "setLineDash", "fill"]);
    expect(dashes(calls)[1]).toEqual([]);
  });

  it("makes a thicker line", () => {
    const thin = recorder();
    const thick = recorder();
    drawMarks(thin.ctx, [{ ...arrow, width: "thin" }], 1);
    drawMarks(thick.ctx, [{ ...arrow, width: "thick" }], 1);
    expect(thin.calls.find((call) => call.name === "stroke")?.width).toBe(2);
    expect(thick.calls.find((call) => call.name === "stroke")?.width).toBe(5);
  });
});

describe("numbered circles", () => {
  const badge = (id: number, color: "red" | "yellow" = "red"): Mark => ({ id, kind: "number", color, x: 40 * id, y: 40, size: "medium" });

  it("writes 1, 2, 3 in the order of the list", () => {
    const { ctx, calls } = recorder();
    drawMarks(ctx, [badge(1), arrow, badge(5), badge(3)], 1);
    expect(calls.filter((call) => call.name === "fillText").map((call) => call.args[0])).toEqual(["1", "2", "3"]);
  });

  it("has a shadow under its ring only", () => {
    const { ctx, calls } = recorder();
    drawMarks(ctx, [badge(1)], 2);
    const painted = calls.filter((call) => call.name === "fill" || call.name === "fillText");
    expect(painted.map((call) => call.blur)).toEqual([8, 0, 0]);
  });
});
