import { afterEach, describe, expect, it, vi } from "vitest";

import type { Files, Note } from "../src/buffer";
import { type ApiResult, type ListRound, noteGone, problem, serverNote } from "../src/reply";
import { type Server, Session } from "../src/session";

const URL_A = "https://a.example";
const URL_B = "https://b.example";

const reply = (status: number, body: ApiResult["body"] = null): ApiResult => ({
  status,
  retryAfter: null,
  body,
});
const noteReply = (content: string, version = 5) => reply(200, { content, version });

const saved = (over: Partial<Note>): Note => ({
  schema: 1,
  server_url: URL_A,
  text: "local copy",
  base_version: 3,
  synced_text: "local copy",
  dirty: false,
  ...over,
});

/** A session with its disk, server and screen in memory. */
function setup(
  options: { disk?: Note; url?: string | null; uid?: string; isNew?: boolean } = {},
) {
  const disk = new Map<string, string>();
  if (options.disk) disk.set("buffer.json", JSON.stringify(options.disk));
  const aside: Note[] = [];
  const files: Files = {
    read: async (name) => disk.get(name) ?? null,
    write: async (name, text) => {
      disk.set(name, text);
    },
    setAside: async (name) => {
      const text = disk.get(name);
      if (text !== undefined) aside.push(JSON.parse(text) as Note);
      disk.delete(name);
    },
  };
  let url: string | null = options.url ?? null;
  const server = {
    connection: vi.fn<Server["connection"]>(async () => url),
    delete: vi.fn<Server["delete"]>(async () => reply(200, { deleted: true })),
    get: vi.fn<Server["get"]>(async () => noteReply("from the server")),
    put: vi.fn<Server["put"]>(async (_content, base) =>
      reply(200, { version: base + 1, conflict: false, backup_id: null }),
    ),
  };
  const screen = { value: "", editable: false, message: "", gone: 0 };
  const session = new Session(
    files,
    server,
    {
      text: () => screen.value,
      show: (text) => {
        screen.value = text;
      },
      composing: () => false,
      setEditable: (editable) => {
        screen.editable = editable;
      },
      status: (message) => {
        screen.message = message;
      },
      gone: () => {
        screen.gone += 1;
      },
    },
    { uid: options.uid ?? "main", isNew: options.isNew ?? false },
  );
  const type = (text: string) => {
    screen.value = text;
    session.edit();
  };
  /** Starts and lets the first request finish. */
  const start = async () => {
    await session.start();
    await settle();
  };
  /** The connection was saved again, maybe with another token. */
  const reconnect = async (address: string | null = url) => {
    url = address;
    await session.reconnected();
    await settle();
  };
  const onDisk = async () => {
    await settle();
    const json = disk.get("buffer.json");
    return json === undefined ? null : (JSON.parse(json) as Note);
  };
  return { session, server, screen, aside, type, start, reconnect, onDisk };
}

/** Lets replies that are already there arrive, without moving the clock to the next poll. */
const settle = async () => {
  for (let i = 0; i < 20; i += 1) await Promise.resolve();
};

afterEach(() => {
  vi.useRealTimers();
});

const round = (status: number, notes: ListRound["notes"] = []): ListRound => ({ status, notes });
const listed = (uid: string, version: number) => ({ uid, title: "", version });

describe("before a connection", () => {
  it("is read only, and typing changes nothing", async () => {
    const t = setup();
    await t.start();
    expect(t.screen.editable).toBe(false);
    expect(t.screen.message).toBe("Not connected");
    t.type("typed anyway");
    await expect(t.onDisk()).resolves.toBeNull();
    expect(t.server.get).not.toHaveBeenCalled();
  });

  it("shows text typed in an earlier version, read only", async () => {
    const t = setup({ disk: saved({ server_url: null, text: "step two", dirty: true }) });
    await t.start();
    expect(t.screen.value).toBe("step two");
    expect(t.screen.editable).toBe(false);
  });
});

describe("a connection saved after the window started", () => {
  it("fetches the note, and becomes editable", async () => {
    const t = setup();
    await t.start();
    expect(t.screen).toMatchObject({ editable: false, message: "Not connected" });
    await t.reconnect(URL_A);
    expect(t.server.get).toHaveBeenCalledTimes(1);
    expect(t.screen).toMatchObject({ value: "from the server", editable: true, message: "" });
    await expect(t.onDisk()).resolves.toMatchObject({ server_url: URL_A, base_version: 5 });
  });

  it("stays read only while there is still no connection", async () => {
    const t = setup();
    await t.start();
    await t.reconnect(null);
    expect(t.screen).toMatchObject({ editable: false, message: "Not connected" });
    expect(t.server.get).not.toHaveBeenCalled();
  });
});

describe("starting with a connection", () => {
  it("reads the newer note", async () => {
    const t = setup({ disk: saved({}), url: URL_A });
    await t.start();
    expect(t.screen).toEqual({
      value: "from the server",
      editable: true,
      message: "Updated",
      gone: 0,
    });
  });

  it("sends unsent text", async () => {
    const t = setup({ disk: saved({ text: "not sent", dirty: true }), url: URL_A });
    await t.start();
    expect(t.server.put).toHaveBeenCalledWith("not sent", 3);
    expect(t.screen).toMatchObject({ value: "not sent", editable: true });
    await expect(t.onDisk()).resolves.toMatchObject({ dirty: false, base_version: 4 });
  });

  it("stays editable when the server cannot be reached", async () => {
    const t = setup({ disk: saved({}), url: URL_A });
    t.server.get.mockResolvedValue(reply(0));
    await t.start();
    expect(t.screen).toMatchObject({
      value: "local copy",
      editable: true,
      message: "Can't reach the server",
    });
  });

  it("is read only until a new server's note has arrived", async () => {
    // The app stopped after saving the connection and before writing the copy.
    const t = setup({ disk: saved({ server_url: URL_B }), url: URL_A });
    t.server.get.mockResolvedValueOnce(reply(0));
    await t.start();
    expect(t.screen).toMatchObject({ value: "", editable: false });
    t.type("typed too early");
    t.session.wake();
    await settle();
    expect(t.screen).toMatchObject({ value: "from the server", editable: true });
    expect(t.aside.map((note) => note.server_url)).toEqual([URL_B]);
    expect(t.server.put).not.toHaveBeenCalled();
  });

  it("says so when the local copy was damaged, until something is typed", async () => {
    const broken = { ...saved({}), schema: 9 } as unknown as Note;
    const damaged = setup({ disk: broken, url: URL_A });
    await damaged.start();
    expect(damaged.screen).toMatchObject({
      value: "from the server",
      message: "Local copy was damaged and set aside",
    });
    damaged.type("from the server!");
    expect(damaged.screen.message).toBe("Unsaved changes");
  });

  it("is read only when the keychain cannot be read", async () => {
    const t = setup({ disk: saved({}) });
    t.server.connection.mockRejectedValueOnce("keychain: locked");
    await t.start();
    expect(t.screen).toMatchObject({ value: "local copy", editable: false, message: "Not connected" });
  });

  it("is read only, and writes nothing, when the local copy cannot be read", async () => {
    const t = setup({ url: URL_A });
    const write = vi.fn();
    const session = new Session(
      { read: () => Promise.reject(new Error("locked")), write, setAside: write },
      t.server,
      {
        text: () => "",
        show: () => {},
        composing: () => false,
        setEditable: () => {},
        status: () => {},
        gone: () => {},
      },
    );
    await session.start();
    t.type("typed");
    expect(write).not.toHaveBeenCalled();
    expect(t.server.get).not.toHaveBeenCalled();
  });

  it("does not replace text typed while the reply was on its way", async () => {
    const t = setup({ disk: saved({}), url: URL_A });
    let arrive: (result: ApiResult) => void = () => {};
    t.server.get.mockImplementationOnce(() => new Promise((resolve) => (arrive = resolve)));
    await t.start();
    t.type("typed meanwhile");
    arrive(noteReply("from the server"));
    await settle();
    expect(t.screen.value).toBe("typed meanwhile");
    await expect(t.onDisk()).resolves.toMatchObject({ text: "typed meanwhile", base_version: 3 });
  });
});

describe("quitting", () => {
  it("sends what was just typed and writes that it was sent", async () => {
    vi.useFakeTimers();
    const t = setup({ disk: saved({}), url: URL_A });
    await t.start();
    t.type("last words");
    await t.session.quit();
    expect(t.server.put).toHaveBeenCalledWith("last words", 5);
    await expect(t.onDisk()).resolves.toMatchObject({ text: "last words", dirty: false });
  });

  it("gives up on a slow server after two seconds, with the text on disk", async () => {
    vi.useFakeTimers();
    const t = setup({ disk: saved({}), url: URL_A });
    await t.start();
    t.server.put.mockImplementation(() => new Promise(() => {}));
    t.type("last words");
    let quit = false;
    void t.session.quit().then(() => {
      quit = true;
    });
    await vi.advanceTimersByTimeAsync(1999);
    expect(quit).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(quit).toBe(true);
    await expect(t.onDisk()).resolves.toMatchObject({ text: "last words", dirty: true });
  });
});

describe("a new token for the same server", () => {
  it("starts the engine over, and a refused token is tried again", async () => {
    const t = setup({ disk: saved({}), url: URL_A });
    t.server.get.mockResolvedValue(reply(401));
    await t.start();
    t.session.wake();
    await settle();
    expect(t.server.get).toHaveBeenCalledTimes(1);
    expect(t.screen).toMatchObject({ editable: true, message: "Signed out, check token" });
    t.type("typed while signed out");
    t.server.get.mockResolvedValue(noteReply("typed while signed out", 3));
    await t.reconnect();
    expect(t.server.put).toHaveBeenCalledWith("typed while signed out", 3);
  });

  it("keeps unsent text, and sends it", async () => {
    const t = setup({ disk: saved({ text: "mine", dirty: true }), url: URL_A });
    t.server.put.mockResolvedValueOnce(reply(0));
    await t.start();
    t.server.get.mockClear();
    await t.reconnect();
    expect(t.screen.value).toBe("mine");
    expect(t.server.put).toHaveBeenCalledTimes(2);
    expect(t.aside).toEqual([]);
  });
});

describe("a note made here", () => {
  it("can be typed in at once, and is not asked for", async () => {
    const t = setup({ url: URL_A, uid: "abc", isNew: true });
    await t.start();
    expect(t.screen.editable).toBe(true);
    expect(t.server.get).not.toHaveBeenCalled();
    await expect(t.onDisk()).resolves.toMatchObject({ base_version: 0, created_here: true });
  });

  it("is made by its first save, which ends 'made here'", async () => {
    vi.useFakeTimers();
    const t = setup({ url: URL_A, uid: "abc", isNew: true });
    await t.start();
    t.type("first words");
    await t.session.quit();
    expect(t.server.put).toHaveBeenCalledWith("first words", 0);
    const note = await t.onDisk();
    expect(note).toMatchObject({ base_version: 1, dirty: false });
    expect(note).not.toHaveProperty("created_here");
  });

  it("stays one when a blank save is answered with version 0", async () => {
    vi.useFakeTimers();
    const t = setup({ url: URL_A, uid: "abc", isNew: true });
    t.server.put.mockResolvedValue(reply(200, { version: 0, updated_at: null, conflict: false }));
    await t.start();
    t.type("  \n ");
    await t.session.quit();
    expect(t.server.put).toHaveBeenCalledWith("  \n ", 0);
    expect(t.screen.editable).toBe(true);
    await expect(t.onDisk()).resolves.toMatchObject({ base_version: 0, created_here: true });
    expect(t.session.isBlankNew).toBe(true);
  });

  it("says why it was not saved when Andy has 20 notes", async () => {
    vi.useFakeTimers();
    const t = setup({ url: URL_A, uid: "abc", isNew: true });
    t.server.put.mockResolvedValue(reply(409, { error: "20 notes already" }));
    await t.start();
    t.type("one too many");
    await t.session.quit();
    expect(t.screen.message).toBe("Not saved: 20 notes already");
    // Sent again once the list has room.
    t.server.put.mockResolvedValue(reply(200, { version: 1, conflict: false, backup_id: null }));
    t.session.listed(round(200, Array.from({ length: 19 }, (_, i) => listed(`n${i}`, 1))));
    await settle();
    expect(t.server.put).toHaveBeenCalledTimes(2);
    await expect(t.onDisk()).resolves.toMatchObject({ base_version: 1, dirty: false });
  });
});

describe("a note opened from the list", () => {
  it("is not taken for empty before its text has arrived", async () => {
    const t = setup({ url: URL_A, uid: "abc" });
    t.server.get.mockResolvedValueOnce(reply(0));
    await t.start();
    expect(t.session.isEmpty).toBe(false);
  });

  it("is empty when Andy's text is blank", async () => {
    const t = setup({ url: URL_A, uid: "abc" });
    t.server.get.mockResolvedValue(reply(200, { content: "\n ", version: 3 }));
    await t.start();
    await settle();
    expect(t.session.isEmpty).toBe(true);
  });

  it("is not empty once something is typed, and is again once it is cleared", async () => {
    const t = setup({ url: URL_A, uid: "abc", isNew: true });
    await t.start();
    expect(t.session.isEmpty).toBe(true);
    t.type("milk");
    expect(t.session.isEmpty).toBe(false);
    t.type("");
    expect(t.session.isEmpty).toBe(true);
  });

  it("is read only until its text has arrived", async () => {
    const t = setup({ url: URL_A, uid: "abc" });
    t.server.get.mockResolvedValueOnce(reply(0));
    await t.start();
    expect(t.screen.editable).toBe(false);
    t.session.wake();
    await settle();
    expect(t.screen).toMatchObject({ value: "from the server", editable: true });
  });
});

describe("the list", () => {
  it("reads the note when its listed version is not the one seen", async () => {
    const t = setup({ disk: saved({ base_version: 5 }), url: URL_A });
    t.server.get.mockResolvedValue(reply(304));
    await t.start();
    t.server.get.mockClear();
    t.session.listed(round(200, [listed("main", 5)]));
    await settle();
    expect(t.server.get).not.toHaveBeenCalled();
    t.session.listed(round(200, [listed("main", 6)]));
    await settle();
    expect(t.server.get).toHaveBeenCalledOnce();
  });

  it("asks for a note that is missing from the list, and closes nothing on that alone", async () => {
    const t = setup({ disk: saved({ base_version: 5 }), url: URL_A, uid: "abc" });
    t.server.get.mockResolvedValue(reply(304));
    await t.start();
    t.server.get.mockClear();
    t.session.listed(round(200, [listed("other", 1)]));
    await settle();
    expect(t.server.get).toHaveBeenCalledOnce();
    expect(t.screen.gone).toBe(0);
  });

  it.each([0, 401, 429, 502])("ignores a round that ended in %i", async (status) => {
    const t = setup({ disk: saved({ base_version: 5 }), url: URL_A });
    t.server.get.mockResolvedValue(reply(304));
    await t.start();
    t.server.get.mockClear();
    t.session.listed(round(status, []));
    await settle();
    expect(t.server.get).not.toHaveBeenCalled();
  });

  it("does not poll on its own", async () => {
    vi.useFakeTimers();
    const t = setup({ disk: saved({ base_version: 5 }), url: URL_A });
    t.server.get.mockResolvedValue(reply(304));
    await t.start();
    t.server.get.mockClear();
    await vi.advanceTimersByTimeAsync(120_000);
    expect(t.server.get).not.toHaveBeenCalled();
  });
});

describe("a note Andy no longer has", () => {
  it.each([
    ["deleted", reply(410, { error: "note deleted" })],
    ["gone for good", reply(404, { error: "no such note" })],
  ])("closes when it is %s and nothing is unsent", async (_name, answer) => {
    const t = setup({ disk: saved({ base_version: 5 }), url: URL_A, uid: "abc" });
    t.server.get.mockResolvedValue(reply(304));
    await t.start();
    t.server.get.mockResolvedValue(answer);
    t.session.listed(round(200, []));
    await settle();
    expect(t.screen.gone).toBe(1);
  });

  it("is not taken for gone on a bare 404 from a host with nothing deployed", async () => {
    const t = setup({ disk: saved({ base_version: 5 }), url: URL_A, uid: "abc" });
    t.server.get.mockResolvedValue(reply(404));
    await t.start();
    expect(t.screen.gone).toBe(0);
  });

  it("is never closed for the main note", async () => {
    const t = setup({ disk: saved({ base_version: 5 }), url: URL_A });
    t.server.get.mockResolvedValue(reply(404, { error: "no such note" }));
    await t.start();
    expect(t.screen.gone).toBe(0);
  });

  it("is sent again when there is unsent text, and it stays open", async () => {
    const t = setup({ disk: saved({ base_version: 5, text: "mine", dirty: true }), url: URL_A, uid: "abc" });
    t.server.get.mockResolvedValue(reply(410, { error: "note deleted" }));
    await t.start();
    expect(t.server.put).toHaveBeenCalledWith("mine", 5);
    expect(t.screen.gone).toBe(0);
  });

  it("knows what the replies mean", () => {
    expect(noteGone(reply(410))).toBe(true);
    expect(noteGone(reply(404, { error: "no such note" }))).toBe(true);
    expect(noteGone(reply(404, { error: "other" }))).toBe(false);
    expect(noteGone(reply(404))).toBe(false);
    expect(noteGone(reply(200))).toBe(false);
  });
});

describe("deleting", () => {
  it("needs no server for a note that was never sent", async () => {
    const t = setup({ url: URL_A, uid: "abc", isNew: true });
    await t.start();
    await expect(t.session.remove()).resolves.toBeNull();
    expect(t.server.delete).not.toHaveBeenCalled();
  });

  it("sends the unsent text first, then deletes", async () => {
    vi.useFakeTimers();
    const t = setup({ disk: saved({}), url: URL_A, uid: "abc" });
    await t.start();
    t.type("last words");
    await expect(t.session.remove()).resolves.toBeNull();
    expect(t.server.put).toHaveBeenCalledWith("last words", 5);
    expect(t.server.delete).toHaveBeenCalledOnce();
  });

  it("does not delete when the text could not be sent", async () => {
    vi.useFakeTimers();
    const t = setup({ disk: saved({}), url: URL_A, uid: "abc" });
    await t.start();
    t.server.put.mockResolvedValue(reply(0));
    t.type("not sent");
    await expect(t.session.remove()).resolves.toBe("Can't delete: the text is not saved yet");
    expect(t.server.delete).not.toHaveBeenCalled();
  });

  it.each([
    [reply(0), "Can't delete while offline"],
    [reply(503), "Can't delete while offline"],
    [reply(401), "Signed out, check token"],
    [reply(403), "Can't delete this note"],
  ])("says what went wrong: %o", async (answer, message) => {
    const t = setup({ disk: saved({}), url: URL_A, uid: "abc" });
    await t.start();
    t.server.delete.mockResolvedValue(answer);
    await expect(t.session.remove()).resolves.toBe(message);
  });
});

describe("replies", () => {
  it("takes a note only from a complete 200, with LF line endings", () => {
    expect(serverNote(noteReply("a\r\nb\rc"))).toEqual({ content: "a\nb\nc", version: 5 });
    expect(serverNote(reply(200))).toBeNull();
    expect(serverNote(reply(200, { content: "a" }))).toBeNull();
    expect(serverNote(reply(500, { content: "a", version: 1 }))).toBeNull();
  });

  it.each([
    [reply(0), "Can't reach the server"],
    [reply(408), "Can't reach the server"],
    [reply(401), "Token rejected"],
    [{ status: 429, retryAfter: 61, body: null }, "Locked after wrong tries. Try again in 2 min"],
    [reply(502), "The server is not available, try again"],
    [reply(404), "No note at that address"],
    [reply(200), "No note at that address"],
  ])("explains %o", (result, message) => {
    expect(problem(result)).toBe(message);
  });
});

describe("the Focus and the Reminders of the app", () => {
  const deleted = reply(410, { error: "note deleted" });
  const unknown = reply(404, { error: "no such note" });

  it.each([
    ["deleted", deleted],
    ["gone for good", unknown],
  ])("stays, empty, when it is %s elsewhere, and keeps the old text aside", async (_name, answer) => {
    const t = setup({ disk: saved({ base_version: 5 }), url: URL_A, uid: "focus" });
    t.server.get.mockResolvedValue(reply(304));
    await t.start();
    t.server.get.mockResolvedValue(answer);
    t.session.listed(round(200, []));
    await settle();
    expect(t.screen).toMatchObject({ gone: 0, value: "", editable: true });
    expect(t.aside.map((note) => note.text)).toEqual(["local copy"]);
    await expect(t.onDisk()).resolves.toMatchObject({ text: "", base_version: 0, created_here: true });
    // The list not having it says nothing more.
    t.server.get.mockClear();
    t.session.listed(round(200, []));
    await settle();
    expect(t.server.get).not.toHaveBeenCalled();
  });

  it("is brought back by the next text typed", async () => {
    vi.useFakeTimers();
    const t = setup({ disk: saved({ base_version: 5 }), url: URL_A, uid: "reminders" });
    t.server.get.mockResolvedValue(deleted);
    await t.start();
    t.type("call home");
    await t.session.quit();
    expect(t.server.put).toHaveBeenCalledWith("call home", 0);
    await expect(t.onDisk()).resolves.toMatchObject({ text: "call home", base_version: 1 });
  });

  it("sends unsent text rather than being emptied", async () => {
    const disk = saved({ base_version: 5, text: "mine", dirty: true });
    const t = setup({ disk, url: URL_A, uid: "focus" });
    t.server.get.mockResolvedValue(deleted);
    await t.start();
    expect(t.server.put).toHaveBeenCalledWith("mine", 5);
    expect(t.aside).toEqual([]);
  });

  it("is asked for when made here, as another computer may have made it", async () => {
    const t = setup({ url: URL_A, uid: "focus", isNew: true });
    t.server.get.mockResolvedValue(unknown);
    await t.start();
    expect(t.server.get).toHaveBeenCalledOnce();
    expect(t.screen).toMatchObject({ gone: 0, editable: true });
    await expect(t.onDisk()).resolves.toMatchObject({ base_version: 0, created_here: true });
  });

  it("takes the text another computer gave it, once it is listed", async () => {
    const t = setup({ url: URL_A, uid: "focus", isNew: true });
    t.server.get.mockResolvedValue(unknown);
    await t.start();
    t.server.get.mockResolvedValue(noteReply("made over there", 4));
    t.session.listed(round(200, [listed("focus", 4)]));
    await settle();
    expect(t.screen).toMatchObject({ value: "made over there", editable: true });
    const note = await t.onDisk();
    expect(note).toMatchObject({ base_version: 4, dirty: false });
    expect(note).not.toHaveProperty("created_here");
  });

  it("is left as it is by another note made here", async () => {
    const t = setup({ url: URL_A, uid: "abc", isNew: true });
    await t.start();
    t.session.listed(round(200, [listed("abc", 4)]));
    await settle();
    expect(t.server.get).not.toHaveBeenCalled();
  });
});
