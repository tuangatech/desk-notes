import { describe, expect, it } from "vitest";

import {
  type Arrow,
  type Box,
  type Metrics,
  type Text,
  Marks,
  arrowOf,
  badgeOf,
  boxOf,
  inside,
  numberOf,
  PLAIN_LINE,
  distanceToSegment,
  grabAt,
  handleAt,
  handlesOf,
  hits,
  markAt,
  moved,
  onEdge,
  resized,
  ringOf,
  textBounds,
  textOf,
} from "../src/marks";

// Ten pixels of width for each ten pixels of height, so a 24 point line of 5 letters is 60 wide
// at unit 1 (24 high): width = letters * height / 2.
const at1: Metrics = { unit: 1, measure: (line, height) => (line.length * height) / 2 };
const at2: Metrics = { ...at1, unit: 2 };

const arrow = (id = 1): Arrow => ({ id, kind: "arrow", color: "red", width: "medium", dash: "solid", from: { x: 10, y: 10 }, to: { x: 110, y: 10 } });
const box = (id = 2): Box => ({ id, kind: "rect", color: "blue", width: "medium", dash: "solid", x: 50, y: 50, w: 100, h: 60 });
const text = (id = 3): Text => ({ id, kind: "text", color: "black", x: 20, y: 200, text: "Hello", size: "medium" });

describe("making marks", () => {
  it("makes no arrow from a drag under 8 points, and counts a point as the unit's pixels", () => {
    expect(arrowOf(1, "red", { x: 0, y: 0 }, { x: 5, y: 5 }, 1)).toBeNull();
    expect(arrowOf(1, "red", { x: 0, y: 0 }, { x: 8, y: 0 }, 1)).not.toBeNull();
    // On a Retina screen 8 points are 16 pixels.
    expect(arrowOf(1, "red", { x: 0, y: 0 }, { x: 12, y: 0 }, 2)).toBeNull();
    expect(arrowOf(1, "red", { x: 0, y: 0 }, { x: 16, y: 0 }, 2)).not.toBeNull();
  });

  it("makes a rectangle in any drag direction, with sides that are never negative", () => {
    const made = boxOf(1, "green", { x: 100, y: 80 }, { x: 40, y: 20 }, 1);
    expect(made).toMatchObject({ x: 40, y: 20, w: 60, h: 60 });
  });

  it("keeps a long thin rectangle (an underline) and drops a speck", () => {
    expect(boxOf(1, "red", { x: 0, y: 0 }, { x: 200, y: 2 }, 1)).not.toBeNull();
    expect(boxOf(1, "red", { x: 0, y: 0 }, { x: 5, y: 5 }, 1)).toBeNull();
  });

  it("makes no text from nothing or white space", () => {
    expect(textOf(1, "red", { x: 0, y: 0 }, "", "small")).toBeNull();
    expect(textOf(1, "red", { x: 0, y: 0 }, " \n  ", "small")).toBeNull();
    expect(textOf(1, "red", { x: 0, y: 0 }, "a", "small")).not.toBeNull();
  });
});

describe("hitting a mark", () => {
  it("finds a thin arrow near its line, not far from it, and past its ends only by the reach", () => {
    expect(hits(arrow(), { x: 60, y: 10 }, at1)).toBe(true);
    expect(hits(arrow(), { x: 60, y: 16 }, at1)).toBe(true);
    expect(hits(arrow(), { x: 60, y: 30 }, at1)).toBe(false);
    expect(hits(arrow(), { x: 200, y: 10 }, at1)).toBe(false);
    // The reach counts in points: twice as far in pixels at unit 2.
    expect(hits(arrow(), { x: 60, y: 28 }, at2)).toBe(false);
    expect(hits(arrow(), { x: 60, y: 20 }, at2)).toBe(true);
  });

  it("finds a rectangle by its fill as well as its edge, and not outside it", () => {
    expect(hits(box(), { x: 100, y: 80 }, at1)).toBe(true);
    expect(hits(box(), { x: 50, y: 50 }, at1)).toBe(true);
    expect(hits(box(), { x: 151, y: 80 }, at1)).toBe(true);
    expect(hits(box(), { x: 160, y: 80 }, at1)).toBe(false);
  });

  it("finds a text in its box, which grows with lines and letters", () => {
    // "Hello": 5 letters of a 24 pixel line is 60 wide, 30 high (line spacing 1.25).
    expect(textBounds(text(), at1)).toEqual({ x: 20, y: 200, w: 60, h: 30 });
    expect(hits(text(), { x: 50, y: 215 }, at1)).toBe(true);
    expect(hits(text(), { x: 90, y: 215 }, at1)).toBe(false);
    const two: Text = { ...text(), text: "Hi\nHello world" };
    const box2 = textBounds(two, at1);
    expect(box2.w).toBe(11 * 12);
    expect(box2.h).toBe(60);
  });

  it("gives an empty text a box a click can find", () => {
    const empty: Text = { ...text(), text: "" };
    expect(textBounds(empty, at1).w).toBeGreaterThan(0);
  });

  it("picks the mark drawn last where marks overlap", () => {
    const under = box(2);
    const over: Box = { ...box(5), x: 60, y: 60, w: 20, h: 20 };
    expect(markAt([under, over], { x: 70, y: 70 }, at1)?.id).toBe(5);
    expect(markAt([over, under], { x: 70, y: 70 }, at1)?.id).toBe(2);
    expect(markAt([under, over], { x: 500, y: 500 }, at1)).toBeNull();
  });

  it("measures the distance to a segment, including a segment that is a point", () => {
    expect(distanceToSegment({ x: 5, y: 5 }, { x: 0, y: 0 }, { x: 10, y: 0 })).toBe(5);
    expect(distanceToSegment({ x: 13, y: 4 }, { x: 0, y: 0 }, { x: 10, y: 0 })).toBe(5);
    expect(distanceToSegment({ x: 3, y: 4 }, { x: 0, y: 0 }, { x: 0, y: 0 })).toBe(5);
  });
});

describe("handles", () => {
  it("has two for an arrow, four for a rectangle and none for a text", () => {
    expect(handlesOf(arrow()).map((h) => h.handle)).toEqual(["from", "to"]);
    expect(handlesOf(box()).map((h) => h.handle)).toEqual(["nw", "ne", "sw", "se"]);
    expect(handlesOf(text())).toEqual([]);
  });

  it("finds the grip near a corner, and none away from the corners", () => {
    expect(handleAt(box(), { x: 152, y: 111 }, 1)).toBe("se");
    expect(handleAt(box(), { x: 48, y: 52 }, 1)).toBe("nw");
    expect(handleAt(box(), { x: 100, y: 80 }, 1)).toBeNull();
    expect(handleAt(arrow(), { x: 112, y: 8 }, 1)).toBe("to");
  });
});

describe("moving and resizing", () => {
  it("moves each kind of mark by the same amount, and leaves the original alone", () => {
    const original = arrow();
    const away = moved(original, 5, -3);
    expect(away).toMatchObject({ from: { x: 15, y: 7 }, to: { x: 115, y: 7 } });
    expect(original.from).toEqual({ x: 10, y: 10 });
    expect(moved(box(), 1, 2)).toMatchObject({ x: 51, y: 52, w: 100, h: 60 });
    expect(moved(text(), 1, 2)).toMatchObject({ x: 21, y: 202 });
  });

  it("drags one end of an arrow and leaves the other", () => {
    expect(resized(arrow(), "to", { x: 50, y: 80 })).toMatchObject({ from: { x: 10, y: 10 }, to: { x: 50, y: 80 } });
    expect(resized(arrow(), "from", { x: 0, y: 0 })).toMatchObject({ from: { x: 0, y: 0 }, to: { x: 110, y: 10 } });
  });

  it("drags a corner of a rectangle with the opposite corner fixed", () => {
    expect(resized(box(), "se", { x: 200, y: 150 })).toMatchObject({ x: 50, y: 50, w: 150, h: 100 });
    expect(resized(box(), "nw", { x: 20, y: 30 })).toMatchObject({ x: 20, y: 30, w: 130, h: 80 });
    expect(resized(box(), "ne", { x: 170, y: 40 })).toMatchObject({ x: 50, y: 40, w: 120, h: 70 });
    expect(resized(box(), "sw", { x: 30, y: 130 })).toMatchObject({ x: 30, y: 50, w: 120, h: 80 });
  });

  it("flips a rectangle dragged past its opposite corner, never making a negative side", () => {
    const flipped = resized(box(), "se", { x: 10, y: 20 });
    expect(flipped).toMatchObject({ x: 10, y: 20, w: 40, h: 30 });
  });

  it("does nothing to a text when a grip is dragged", () => {
    expect(resized(text(), "se", { x: 0, y: 0 })).toEqual(text());
  });
});

describe("the list, undo and redo", () => {
  it("adds, updates and removes, each as one step that undo and redo walk back and forth", () => {
    const marks = new Marks();
    marks.add(arrow(marks.newId()));
    marks.add(box(marks.newId()));
    marks.update({ ...box(2), color: "green" });
    marks.remove(1);
    expect(marks.all.map((m) => m.id)).toEqual([2]);
    expect(marks.find(2)).toMatchObject({ color: "green" });

    expect(marks.undo()).toBe(true); // the remove
    expect(marks.all.map((m) => m.id)).toEqual([1, 2]);
    expect(marks.undo()).toBe(true); // the colour
    expect(marks.find(2)).toMatchObject({ color: "blue" });
    expect(marks.undo()).toBe(true);
    expect(marks.undo()).toBe(true);
    expect(marks.all).toEqual([]);
    expect(marks.undo()).toBe(false);

    expect(marks.redo()).toBe(true);
    expect(marks.redo()).toBe(true);
    expect(marks.redo()).toBe(true);
    expect(marks.redo()).toBe(true);
    expect(marks.find(1)).toBeNull();
    expect(marks.redo()).toBe(false);
  });

  it("takes many undo and redo steps through a long list of changes", () => {
    const marks = new Marks();
    for (let i = 0; i < 50; i++) marks.add(boxOf(marks.newId(), "red", { x: i, y: 0 }, { x: i + 20, y: 20 }, 1)!);
    expect(marks.all).toHaveLength(50);
    for (let i = 0; i < 50; i++) expect(marks.undo()).toBe(true);
    expect(marks.all).toHaveLength(0);
    for (let i = 0; i < 50; i++) expect(marks.redo()).toBe(true);
    expect(marks.all).toHaveLength(50);
  });

  it("forgets what could be redone once something new is done", () => {
    const marks = new Marks();
    marks.add(arrow(marks.newId()));
    marks.undo();
    expect(marks.canRedo).toBe(true);
    marks.add(box(marks.newId()));
    expect(marks.canRedo).toBe(false);
    expect(marks.redo()).toBe(false);
  });

  it("never gives the same number twice, even after undo", () => {
    const marks = new Marks();
    const first = marks.newId();
    marks.add(arrow(first));
    marks.undo();
    expect(marks.newId()).not.toBe(first);
  });

  it("counts a whole drag as one step", () => {
    const marks = new Marks();
    marks.add(box(marks.newId()));
    marks.begin();
    for (let dx = 1; dx <= 30; dx++) marks.live(moved(box(1), dx, 0));
    expect(marks.find(1)).toMatchObject({ x: 80 });
    marks.end();
    expect(marks.find(1)).toMatchObject({ x: 80 });
    expect(marks.undo()).toBe(true);
    expect(marks.find(1)).toMatchObject({ x: 50 });
    expect(marks.undo()).toBe(true);
    expect(marks.all).toEqual([]);
  });

  it("makes no step of a drag that moved nothing, and none of one that is given up", () => {
    const marks = new Marks();
    marks.add(box(marks.newId()));
    marks.begin();
    marks.end();
    expect(marks.undo()).toBe(true);
    expect(marks.undo()).toBe(false);

    marks.add(box(marks.newId()));
    marks.begin();
    marks.live(moved(box(2), 40, 0));
    marks.cancel();
    expect(marks.find(2)).toMatchObject({ x: 50 });
    expect(marks.undo()).toBe(true);
    expect(marks.all).toEqual([]);
  });

  it("changes its version with every change, undo and redo, and not with a look", () => {
    const marks = new Marks();
    const start = marks.version;
    marks.add(arrow(marks.newId()));
    expect(marks.version).toBeGreaterThan(start);
    const added = marks.version;
    marks.find(1);
    marks.all;
    expect(marks.version).toBe(added);
    marks.undo();
    expect(marks.version).toBeGreaterThan(added);
  });

  it("ignores an update or a remove of a mark that is not there", () => {
    const marks = new Marks();
    marks.remove(9);
    marks.update(box(9));
    expect(marks.canUndo).toBe(false);
  });
});

describe("grabbing with a drawing tool", () => {
  it("takes a rectangle by its edge and corners, not by its middle", () => {
    const r = box();
    expect(onEdge(r, { x: 100, y: 50 }, 1)).toBe(true); // top edge
    expect(onEdge(r, { x: 100, y: 53 }, 1)).toBe(true); // just inside the edge
    expect(onEdge(r, { x: 100, y: 46 }, 1)).toBe(true); // just outside the edge
    expect(onEdge(r, { x: 100, y: 80 }, 1)).toBe(false); // the middle
    expect(onEdge(r, { x: 100, y: 20 }, 1)).toBe(false); // far outside
  });

  it("counts the reach in points, so a Retina screen has twice the pixels", () => {
    const r = box();
    expect(onEdge(r, { x: 100, y: 50 + 10 }, 1)).toBe(false);
    expect(onEdge(r, { x: 100, y: 50 + 10 }, 2)).toBe(true);
  });

  it("treats a rectangle too small for a middle as all edge", () => {
    const small: Box = { id: 9, kind: "rect", color: "red", width: "medium", dash: "solid", x: 0, y: 0, w: 10, h: 10 };
    expect(onEdge(small, { x: 5, y: 5 }, 1)).toBe(true);
  });

  it("finds an arrow by its line and its ends", () => {
    const grab = grabAt([arrow()], { x: 60, y: 14 }, at1);
    expect(grab).toEqual({ mark: arrow(), handle: null });
    expect(grabAt([arrow()], { x: 112, y: 12 }, at1)).toEqual({ mark: arrow(), handle: "to" });
    expect(grabAt([arrow()], { x: 60, y: 40 }, at1)).toBeNull();
  });

  it("finds a rectangle's corner as a grip and its edge as the rectangle", () => {
    expect(grabAt([box()], { x: 51, y: 49 }, at1)).toEqual({ mark: box(), handle: "nw" });
    expect(grabAt([box()], { x: 100, y: 51 }, at1)).toEqual({ mark: box(), handle: null });
    expect(grabAt([box()], { x: 100, y: 80 }, at1)).toBeNull();
  });

  it("finds a text by its whole box", () => {
    expect(grabAt([text()], { x: 40, y: 215 }, at1)).toEqual({ mark: text(), handle: null });
    expect(grabAt([text()], { x: 400, y: 215 }, at1)).toBeNull();
  });

  it("takes the mark drawn last when two are under the pointer", () => {
    const low = box(2);
    const high: Box = { ...box(5), x: 52, y: 52 };
    expect(grabAt([low, high], { x: 100, y: 52 }, at1)?.mark.id).toBe(5);
    expect(grabAt([high, low], { x: 100, y: 52 }, at1)?.mark.id).toBe(2);
  });

  it("finds nothing in an empty list", () => {
    expect(grabAt([], { x: 1, y: 1 }, at1)).toBeNull();
  });
});

describe("the line of a mark", () => {
  it("is plain unless another is given", () => {
    expect(arrowOf(1, "red", { x: 0, y: 0 }, { x: 50, y: 0 }, 1)).toMatchObject(PLAIN_LINE);
    expect(boxOf(1, "red", { x: 0, y: 0 }, { x: 50, y: 50 }, 1)).toMatchObject(PLAIN_LINE);
  });

  it("is the one given, for an arrow and a rectangle", () => {
    const line = { width: "thick", dash: "dashdot" } as const;
    expect(arrowOf(1, "red", { x: 0, y: 0 }, { x: 50, y: 0 }, 1, line)).toMatchObject(line);
    expect(boxOf(1, "red", { x: 0, y: 0 }, { x: 50, y: 50 }, 1, line)).toMatchObject(line);
  });

  it("keeps the line when a mark is moved or resized", () => {
    const thick: Arrow = { ...arrow(), width: "thick", dash: "dash" };
    expect(moved(thick, 5, 5)).toMatchObject({ width: "thick", dash: "dash" });
    expect(resized(thick, "to", { x: 200, y: 50 })).toMatchObject({ width: "thick", dash: "dash" });
  });

  it("makes a thicker line easier to point at", () => {
    const thin: Arrow = { ...arrow(), width: "thin" };
    const thick: Arrow = { ...arrow(), width: "thick" };
    // 6 points of reach, plus half the line.
    expect(hits(thin, { x: 60, y: 10 + 7.5 }, at1)).toBe(false);
    expect(hits(thick, { x: 60, y: 10 + 8.2 }, at1)).toBe(true);
    expect(hits(thin, { x: 60, y: 10 + 6.9 }, at1)).toBe(true);
  });
});

describe("numbered circles", () => {
  it("has a white ring, and a light gray one around a white circle", () => {
    expect(ringOf("red")).toBe("#ffffff");
    expect(ringOf("black")).toBe("#ffffff");
    expect(ringOf("yellow")).toBe("#ffffff");
    expect(ringOf("white")).toBe("#e2e2e2");
  });

  const drop = (marks: Marks, x: number) => {
    const made = badgeOf(marks.newId(), "red", { x, y: 50 }, "medium");
    marks.add(made);
    return made;
  };
  const shown = (marks: Marks) => marks.all.filter((mark) => mark.kind === "number").map((mark) => numberOf(marks.all, mark.id));

  it("counts from 1 in the order dropped, past other marks", () => {
    const marks = new Marks();
    const first = drop(marks, 10);
    marks.add(arrow(marks.newId()));
    const second = drop(marks, 60);
    expect([numberOf(marks.all, first.id), numberOf(marks.all, second.id)]).toEqual([1, 2]);
  });

  it("renumbers after a delete, and undo gives the old numbers back", () => {
    const marks = new Marks();
    drop(marks, 10);
    const second = drop(marks, 60);
    const third = drop(marks, 110);
    marks.remove(second.id);
    expect(shown(marks)).toEqual([1, 2]);
    expect(numberOf(marks.all, third.id)).toBe(2);
    marks.undo();
    expect(numberOf(marks.all, third.id)).toBe(3);
  });

  it("keeps its number when moved", () => {
    const marks = new Marks();
    const first = drop(marks, 10);
    drop(marks, 60);
    marks.update(moved(first, 500, 0));
    expect(numberOf(marks.all, first.id)).toBe(1);
  });

  it("is grabbed anywhere on its circle, has no grips and does not resize by a drag", () => {
    // 28 points across: 14 from the middle, 28 pixels on a Retina screen.
    const badge = badgeOf(1, "blue", { x: 100, y: 100 }, "medium");
    expect(hits(badge, { x: 114, y: 100 }, at1)).toBe(true);
    expect(hits(badge, { x: 115, y: 100 }, at1)).toBe(false);
    expect(hits(badge, { x: 128, y: 100 }, at2)).toBe(true);
    expect(handlesOf(badge)).toEqual([]);
    expect(grabAt([badge], { x: 100, y: 100 }, at1)).toEqual({ mark: badge, handle: null });
    expect(resized(badge, "se", { x: 0, y: 0 })).toBe(badge);
  });

  it("stays on the picture", () => {
    expect(inside({ x: -5, y: 700 }, 400, 300, 14)).toEqual({ x: 14, y: 286 });
    expect(inside({ x: 20, y: 30 }, 400, 300, 14)).toEqual({ x: 20, y: 30 });
    // A picture too small for the whole circle has it in the middle.
    expect(inside({ x: 2, y: 100 }, 20, 300, 14)).toEqual({ x: 10, y: 100 });
  });
});
