import { describe, expect, it } from "vitest";

import { KEY, loadLine, saveLine } from "../src/shot-prefs";

const store = (initial?: string) => {
  const data = new Map<string, string>();
  if (initial !== undefined) data.set(KEY, initial);
  return {
    data,
    getItem: (key: string) => data.get(key) ?? null,
    setItem: (key: string, value: string) => void data.set(key, value),
  };
};

describe("the kept line", () => {
  it("is the plain line when nothing was kept", () => {
    expect(loadLine(store())).toEqual({ width: "medium", dash: "solid" });
  });

  it("comes back as it was saved", () => {
    const kept = store();
    saveLine(kept, { width: "thick", dash: "dashdot" });
    expect(loadLine(kept)).toEqual({ width: "thick", dash: "dashdot" });
  });

  it("keeps the good half of a half-good value, and ignores anything else", () => {
    expect(loadLine(store('{"width":"thin","dash":"wavy"}'))).toEqual({ width: "thin", dash: "solid" });
    expect(loadLine(store('{"width":9,"dash":"dash"}'))).toEqual({ width: "medium", dash: "dash" });
    for (const bad of ["", "nope", "[]", "5", "null", '"thin"']) {
      expect(loadLine(store(bad))).toEqual({ width: "medium", dash: "solid" });
    }
  });

  it("does not throw when the store refuses", () => {
    const broken = {
      getItem: () => {
        throw new Error("no");
      },
      setItem: () => {
        throw new Error("full");
      },
    };
    expect(loadLine(broken)).toEqual({ width: "medium", dash: "solid" });
    expect(() => saveLine(broken, { width: "thin", dash: "dash" })).not.toThrow();
  });
});
