import { describe, expect, it } from "vitest";

import { deleteProblem } from "../src/reply";

describe("deleteProblem", () => {
  it("is silent when the note is gone or its own window deletes it", () => {
    expect(deleteProblem(200)).toBeNull();
    expect(deleteProblem(202)).toBeNull();
  });

  it("says so when the server did not answer", () => {
    expect(deleteProblem(0)).toBe("Can't delete while offline");
    expect(deleteProblem(502)).toBe("Can't delete while offline");
  });

  it("names a rejected token, and any other refusal", () => {
    expect(deleteProblem(401)).toBe("Signed out, check token");
    expect(deleteProblem(403)).toBe("Can't delete this note");
  });
});
