import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Note } from "../src/buffer";
import { type ApiResult, movedCursor } from "../src/reply";
import { isRoutine, Sync, type SyncServer } from "../src/sync";

const reply = (status: number, body: ApiResult["body"] = null, retryAfter: number | null = null) => ({
  status,
  retryAfter,
  body,
});
const noteReply = (content: string, version: number) => reply(200, { content, version });
const saved = (version: number, conflict = false, backup: number | null = null) =>
  reply(200, { version, conflict, backup_id: backup });

/** A reply that arrives when the test says so. */
function later() {
  let arrive: (result: ApiResult) => void = () => {};
  const promise = new Promise<ApiResult>((resolve) => {
    arrive = resolve;
  });
  return { promise, arrive };
}

/** Lets everything that is already due happen. */
const settle = () => vi.advanceTimersByTimeAsync(0);
const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);

function setup(over: Partial<Note> = {}) {
  const note: Note = {
    schema: 1,
    server_url: "https://a.example",
    text: "start",
    base_version: 5,
    synced_text: "start",
    dirty: false,
    ...over,
  };
  const server = {
    get: vi.fn<SyncServer["get"]>(async () => reply(304)),
    put: vi.fn<SyncServer["put"]>(async (_content, base) => saved(base + 1)),
  };
  const editor = { shown: [] as string[], busy: false };
  const disk: Note[] = [];
  const sync = new Sync(note, {
    server,
    editor: {
      show: (text) => {
        editor.shown.push(text);
      },
      composing: () => editor.busy,
    },
    save: (current) => disk.push({ ...current }),
    changed: () => {},
  });
  const type = (text: string) => {
    note.text = text;
    sync.edit();
  };
  return { note, server, editor, disk, sync, type };
}

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe("what a Focus leaves out of its window", () => {
  it("is the status line while nothing is wrong", () => {
    for (const status of ["", "Saved", "Saved · just now", "Unsaved changes", "Updated"]) {
      expect(isRoutine(status), status).toBe(true);
    }
    for (const status of ["Not saved, retrying…", "Can't reach the server", "Signed out, check token"]) {
      expect(isRoutine(status), status).toBe(false);
    }
  });
});

describe("when to send", () => {
  it("sends one second after the typing stops", async () => {
    const t = setup();
    await t.sync.start();
    t.type("a");
    await pass(900);
    t.type("ab");
    await pass(999);
    expect(t.server.put).not.toHaveBeenCalled();
    await pass(1);
    expect(t.server.put).toHaveBeenCalledExactlyOnceWith("ab", 5);
    expect(t.note).toMatchObject({ base_version: 6, synced_text: "ab", dirty: false });
    expect(t.sync.status()).toBe("Saved · just now");
  });

  it("sends at least every ten seconds while the typing goes on", async () => {
    const t = setup();
    await t.sync.start();
    for (let i = 1; i <= 21; i += 1) {
      t.type("x".repeat(i));
      await pass(500);
    }
    expect(t.server.put).toHaveBeenCalledTimes(1);
    expect(t.server.put.mock.calls[0]?.[0]).toBe("x".repeat(20));
  });

  it("sends unsent text at start, and reads when there is none", async () => {
    const unsent = setup({ text: "offline edit", dirty: true });
    await unsent.sync.start();
    expect(unsent.server.put).toHaveBeenCalledWith("offline edit", 5);
    expect(unsent.server.get).not.toHaveBeenCalled();

    const clean = setup();
    await clean.sync.start();
    expect(clean.server.get).toHaveBeenCalledWith(5);
    expect(clean.server.put).not.toHaveBeenCalled();
  });

  it("has one save in flight, then sends what was typed meanwhile", async () => {
    const t = setup();
    await t.sync.start();
    const first = later();
    t.server.put.mockReturnValueOnce(first.promise);
    t.type("one");
    void t.sync.push();
    t.type("one two");
    void t.sync.push();
    expect(t.server.put).toHaveBeenCalledTimes(1);

    first.arrive(saved(6));
    await settle();
    expect(t.server.put.mock.calls[1]).toEqual(["one two", 6]);
    expect(t.note).toMatchObject({ base_version: 7, synced_text: "one two", dirty: false });
  });

  it("sends nothing when the typing was undone", async () => {
    const t = setup();
    await t.sync.start();
    t.type("startx");
    t.type("start");
    await pass(1000);
    expect(t.server.put).not.toHaveBeenCalled();
    expect(t.note.dirty).toBe(false);
    expect(t.sync.status()).toBe("");
  });
});

describe("reading", () => {
  it("shows a newer text every thirty seconds", async () => {
    const t = setup();
    await t.sync.start();
    t.server.get.mockResolvedValueOnce(noteReply("from the phone", 9));
    await pass(30_000);
    expect(t.editor.shown).toEqual(["from the phone"]);
    expect(t.note).toMatchObject({
      text: "from the phone",
      synced_text: "from the phone",
      base_version: 9,
    });
    expect(t.sync.status()).toBe("Updated");
  });

  it("brings the note to a copy that is still waiting for it", async () => {
    const t = setup({ text: "", synced_text: "", base_version: 0 });
    t.server.get.mockResolvedValueOnce(noteReply("the note", 3));
    await t.sync.start();
    expect(t.server.get).toHaveBeenCalledWith(0);
    expect(t.note).toMatchObject({ text: "the note", base_version: 3 });
    expect(t.sync.status()).toBe("");
  });

  it("never replaces unsent typing", async () => {
    const t = setup();
    await t.sync.start();
    t.server.put.mockResolvedValue(reply(0));
    t.type("mine");
    // Fails at 1 s, 6 s and 16 s; the next retry would be at 46 s.
    await pass(20_000);
    t.server.get.mockResolvedValue(noteReply("theirs", 8));
    t.server.put.mockResolvedValue(saved(9, true, 2));
    await pass(10_000);
    // The read found the server again: the text goes out on its old base, so theirs is kept.
    expect(t.editor.shown).toEqual([]);
    expect(t.note.text).toBe("mine");
    expect(t.server.put).toHaveBeenLastCalledWith("mine", 5);
    expect(t.note).toMatchObject({ dirty: false, base_version: 9 });
  });

  it("drops a reply that a save has overtaken", async () => {
    const t = setup();
    await t.sync.start();
    const slow = later();
    t.server.get.mockReturnValueOnce(slow.promise);
    t.sync.wake();
    t.type("newer");
    await t.sync.push();
    slow.arrive(noteReply("start", 5));
    await settle();
    expect(t.editor.shown).toEqual([]);
    expect(t.note).toMatchObject({ text: "newer", base_version: 6 });
  });

  it("fetches a text it passed over, once the typing is undone", async () => {
    const t = setup();
    await t.sync.start();
    const read = later();
    t.server.get.mockReturnValueOnce(read.promise);
    t.sync.wake();
    t.type("startx");
    read.arrive(noteReply("theirs", 8));
    await settle();
    expect(t.editor.shown).toEqual([]);

    t.server.get.mockResolvedValueOnce(noteReply("theirs", 8));
    t.type("start");
    await pass(1000);
    expect(t.server.get).toHaveBeenLastCalledWith(5);
    expect(t.editor.shown).toEqual(["theirs"]);
    expect(t.server.put).not.toHaveBeenCalled();
  });

  it.each([404, 408, 502])("says the server cannot be reached when a read gets %i", async (status) => {
    const t = setup();
    t.server.get.mockResolvedValue(reply(status));
    await t.sync.start();
    expect(t.sync.status()).toBe("Can't reach the server");
  });

  it("waits while a character is being composed", async () => {
    const t = setup();
    await t.sync.start();
    t.editor.busy = true;
    t.server.get.mockResolvedValue(noteReply("theirs", 8));
    await pass(30_000);
    expect(t.editor.shown).toEqual([]);
    t.editor.busy = false;
    await pass(30_000);
    expect(t.editor.shown).toEqual(["theirs"]);
  });
});

describe("replies to a save", () => {
  it("says when another device's text was replaced, until clicked", async () => {
    const t = setup();
    await t.sync.start();
    t.server.put.mockResolvedValueOnce(saved(9, true, 12));
    t.type("mine");
    await t.sync.push();
    const notice = "Another device changed this note. Its text was kept as backup #12";
    expect(t.sync.status()).toBe(notice);
    t.type("mine, more");
    await t.sync.push();
    expect(t.sync.status()).toBe(notice);
    expect(t.sync.noticeShown).toBe(true);
    expect(t.sync.dismissNotice()).toBe(12);
    expect(t.sync.status()).toBe("Saved · just now");
    expect(t.sync.dismissNotice()).toBeNull();
  });

  it("keeps the notice while something more urgent hides it", async () => {
    const t = setup();
    await t.sync.start();
    t.server.put.mockResolvedValueOnce(saved(9, true, 12));
    t.type("mine");
    await t.sync.push();
    t.server.put.mockResolvedValueOnce(reply(502));
    t.type("mine, more");
    await t.sync.push();
    expect(t.sync.noticeShown).toBe(false);
    expect(t.sync.dismissNotice()).toBeNull();
    await pass(6_000);
    expect(t.sync.dismissNotice()).toBe(12);
  });

  it.each([
    [401, "signed-out"],
    [429, "locked"],
    [502, "offline"],
    [413, "ok"],
  ])("reports the connection after a %i as %s", async (status, health) => {
    const t = setup();
    await t.sync.start();
    expect(t.sync.health).toBe("ok");
    t.server.put.mockResolvedValueOnce(reply(status));
    t.type("mine");
    await t.sync.push();
    expect(t.sync.health).toBe(health);
  });

  it("stops after a rejected token", async () => {
    const t = setup();
    await t.sync.start();
    t.server.put.mockResolvedValue(reply(401));
    t.type("mine");
    await pass(1000);
    t.type("mine, more");
    await pass(60_000);
    t.sync.wake();
    await settle();
    expect(t.server.put).toHaveBeenCalledTimes(1);
    expect(t.server.get).toHaveBeenCalledTimes(1);
    expect(t.sync.status()).toBe("Signed out, check token");
    expect(t.note.dirty).toBe(true);
  });

  it("sends nothing during a lockout, even on focus, and then tries again", async () => {
    const t = setup();
    await t.sync.start();
    t.server.put.mockResolvedValueOnce(reply(429, null, 900));
    t.type("mine");
    await pass(1000);
    expect(t.sync.status()).toBe("Locked, trying again later");
    t.type("mine, more");
    await pass(60_000);
    t.sync.wake();
    await settle();
    expect(t.server.put).toHaveBeenCalledTimes(1);
    await pass(900_000);
    expect(t.server.put).toHaveBeenLastCalledWith("mine, more", 5);
    expect(t.note.dirty).toBe(false);
  });

  it.each([
    ["no answer", reply(0)],
    ["a server error", reply(502)],
    ["a sign-in page", reply(200, null)],
    ["a 404, as when nothing is deployed", reply(404)],
    ["a request timeout", reply(408)],
  ])("retries after %s, waiting longer each time", async (_case, failure) => {
    const t = setup();
    await t.sync.start();
    t.server.put.mockResolvedValue(failure);
    // Reads fail too, and must not disturb the retries.
    t.server.get.mockResolvedValue(failure);
    t.type("mine");
    await pass(1000);
    expect(t.sync.status()).toBe("Not saved, retrying…");
    const calls = () => t.server.put.mock.calls.length;
    for (const [wait, expected] of [
      [5_000, 2],
      [10_000, 3],
      [30_000, 4],
      [60_000, 5],
      [60_000, 6],
    ] as const) {
      await pass(wait - 1000);
      expect(calls()).toBe(expected - 1);
      await pass(1050);
      expect(calls()).toBe(expected);
    }
  });

  it("holds back typing during a wait, but not focus", async () => {
    const t = setup();
    await t.sync.start();
    t.server.put.mockResolvedValueOnce(reply(0));
    t.type("mine");
    await pass(1000);
    t.type("mine, more");
    await pass(2000);
    expect(t.server.put).toHaveBeenCalledTimes(1);
    t.sync.wake();
    await settle();
    expect(t.server.put).toHaveBeenCalledTimes(2);
    expect(t.sync.status()).toBe("Saved · just now");
  });

  it.each([403, 405, 413, 415, 422])("does not retry a %i until the text changes", async (status) => {
    const t = setup();
    await t.sync.start();
    t.server.put.mockResolvedValueOnce(reply(status));
    t.type("refused");
    await pass(1000);
    t.sync.wake();
    await pass(120_000);
    expect(t.server.put).toHaveBeenCalledTimes(1);
    expect(t.sync.status()).toBe("Can't save: app problem");
    t.type("changed");
    await pass(1000);
    expect(t.server.put).toHaveBeenCalledTimes(2);
  });

  it("keeps a text over the limit on this computer, counting characters like the server", async () => {
    const t = setup();
    await t.sync.start();
    // 100 000 characters outside the basic plane are 200 000 UTF-16 units, and still allowed.
    t.type("📝".repeat(100_000));
    await pass(1000);
    expect(t.server.put).toHaveBeenCalledTimes(1);
    t.type("a".repeat(100_001));
    await pass(1000);
    expect(t.server.put).toHaveBeenCalledTimes(1);
    expect(t.sync.status()).toBe("Too long to save (limit 100 000 characters)");
    expect(t.disk.at(-1)?.text).toHaveLength(100_001);
  });
});

describe("stopping", () => {
  it("ignores a reply that arrives afterwards and sends nothing more", async () => {
    const t = setup();
    await t.sync.start();
    const slow = later();
    t.server.put.mockReturnValueOnce(slow.promise);
    t.type("mine");
    void t.sync.push();
    t.sync.stop();
    slow.arrive(saved(6));
    await pass(120_000);
    expect(t.note).toMatchObject({ base_version: 5, dirty: true });
    expect(t.server.put).toHaveBeenCalledTimes(1);
    expect(t.server.get).toHaveBeenCalledTimes(1);
  });
});

describe("after a save", () => {
  it("says just now for a minute, then only that it is saved", async () => {
    const t = setup();
    await t.sync.start();
    t.type("mine");
    await pass(1000);
    await pass(59_999);
    expect(t.sync.status()).toBe("Saved · just now");
    await pass(1);
    expect(t.sync.status()).toBe("Saved");
  });
});

describe("asking for the latest before the app changes the text", () => {
  it("is true when Andy has nothing newer", async () => {
    const t = setup();
    await expect(t.sync.latest()).resolves.toBe(true);
    expect(t.server.get).toHaveBeenCalledOnce();
  });

  it("takes newer text first", async () => {
    const t = setup();
    t.server.get.mockResolvedValue(noteReply("from the phone", 6));
    await expect(t.sync.latest()).resolves.toBe(true);
    expect(t.editor.shown).toEqual(["from the phone"]);
    expect(t.note).toMatchObject({ text: "from the phone", base_version: 6 });
  });

  it("is false when Andy cannot be reached", async () => {
    const t = setup();
    t.server.get.mockResolvedValue(reply(0));
    await expect(t.sync.latest()).resolves.toBe(false);
  });

  it("waits for a check that is under way", async () => {
    const t = setup();
    const first = later();
    t.server.get.mockReturnValueOnce(first.promise);
    const one = t.sync.latest();
    const two = t.sync.latest();
    first.arrive(reply(304));
    await expect(Promise.all([one, two])).resolves.toEqual([true, true]);
    expect(t.server.get).toHaveBeenCalledOnce();
  });

  it("is true without asking while there is unsent text", async () => {
    const t = setup({ text: "typed", dirty: true });
    await expect(t.sync.latest()).resolves.toBe(true);
    expect(t.server.get).not.toHaveBeenCalled();
  });
});

describe("movedCursor", () => {
  it.each([
    ["added before the cursor", "abc", "xx abc", 2, 5],
    ["added after the cursor", "abc", "abc and more", 2, 2],
    ["removed before the cursor", "hello world", "world", 8, 2],
    ["cursor inside the changed part", "abXXXcd", "abYcd", 4, 3],
    ["at the very end", "one", "zero\none", 3, 8],
    ["the same text", "abc", "abc", 1, 1],
    ["emptied", "abc", "", 2, 0],
  ])("%s", (_case, before, after, from, to) => {
    expect(movedCursor(before, after, from)).toBe(to);
  });
});
