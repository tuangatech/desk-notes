import { describe, expect, it } from "vitest";

const pages = import.meta.glob<string>(["../index.html", "../notes.html"], {
  query: "?raw",
  import: "default",
  eager: true,
});

const idsOf = (page: string): string[] =>
  [...pages[`../${page}`].matchAll(/\sid="([^"]+)"/g)].map((found) => found[1]);

describe("the two pages that share styles.css", () => {
  it("share only the ids meant to look alike", () => {
    const note = new Set(idsOf("index.html"));
    const shared = idsOf("notes.html").filter((id) => note.has(id));
    // A rule written for one page's element also moves the other's.
    expect(shared.sort()).toEqual(["hide", "status"]);
  });
});
