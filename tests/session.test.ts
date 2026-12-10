import { afterEach, describe, expect, it, vi } from "vitest";

import type { Files, Note } from "../src/buffer";
import { type ApiResult, problem, type Server, serverNote, Session } from "../src/session";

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
function setup(options: { disk?: Note; url?: string | null } = {}) {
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
  let url = options.url ?? null;
  const server = {
    connection: vi.fn<Server["connection"]>(async () => url),
    connect: vi.fn<Server["connect"]>(async (address) => {
      url = address;
      return noteReply("from the server");
    }),
    disconnect: vi.fn<Server["disconnect"]>(async () => {
      url = null;
    }),
    get: vi.fn<Server["get"]>(async () => noteReply("from the server")),
  };
  const screen = { value: "", editable: false, message: "" };
  const session = new Session(files, server, {
    text: () => screen.value,
    show: (text) => {
      screen.value = text;
    },
    setEditable: (editable) => {
      screen.editable = editable;
    },
    status: (message) => {
      screen.message = message;
    },
  });
  const type = (text: string) => {
    screen.value = text;
    session.edit();
  };
  const onDisk = async () => {
    await session.flush();
    const json = disk.get("buffer.json");
    return json === undefined ? null : (JSON.parse(json) as Note);
  };
  return { session, server, screen, aside, type, onDisk };
}

afterEach(() => {
  vi.useRealTimers();
});

describe("before a connection", () => {
  it("is a first run, read only, and typing changes nothing", async () => {
    const t = setup();
    await expect(t.session.start()).resolves.toBe(true);
    expect(t.screen.editable).toBe(false);
    expect(t.screen.message).toBe("Not connected");
    t.type("typed anyway");
    await expect(t.onDisk()).resolves.toBeNull();
    expect(t.server.get).not.toHaveBeenCalled();
  });

  it("shows text typed in an earlier version, read only", async () => {
    const t = setup({ disk: saved({ server_url: null, text: "step two", dirty: true }) });
    // Still never connected, so the Settings page opens.
    await expect(t.session.start()).resolves.toBe(true);
    expect(t.screen.value).toBe("step two");
    expect(t.screen.editable).toBe(false);
  });
});

describe("connecting", () => {
  it("shows the server's note and makes it editable", async () => {
    const t = setup();
    await t.session.start();
    await expect(t.session.connect(URL_A, "token")).resolves.toBeNull();
    expect(t.screen).toEqual({ value: "from the server", editable: true, message: "" });
    await expect(t.onDisk()).resolves.toMatchObject({
      server_url: URL_A,
      text: "from the server",
      synced_text: "from the server",
      base_version: 5,
      dirty: false,
    });
  });

  it("sets aside text that has no server, and warns about it first", async () => {
    const t = setup({ disk: saved({ server_url: null, text: "step two", dirty: true }) });
    await t.session.start();
    expect(t.session.wouldSetAside(URL_A)).toBe(true);
    await t.session.connect(URL_A, "token");
    expect(t.aside.map((note) => note.text)).toEqual(["step two"]);
    expect(t.screen.value).toBe("from the server");
  });

  it("changes nothing when the token is rejected", async () => {
    const t = setup({ disk: saved({ server_url: null, text: "mine", dirty: true }) });
    t.server.connect.mockResolvedValueOnce(reply(401));
    await t.session.start();
    await expect(t.session.connect(URL_A, "wrong")).resolves.toBe("Token rejected");
    expect(t.screen).toMatchObject({ value: "mine", editable: false });
    expect(t.aside).toEqual([]);
    await expect(t.onDisk()).resolves.toMatchObject({ text: "mine", server_url: null });
  });

  it("passes on why the address or the keychain was refused", async () => {
    const t = setup();
    t.server.connect.mockRejectedValueOnce("Enter an https:// address");
    await t.session.start();
    await expect(t.session.connect("x", "token")).resolves.toBe("Enter an https:// address");
    expect(t.screen.editable).toBe(false);
  });

  it("keeps unsent text when connecting to the same server again", async () => {
    const t = setup({ disk: saved({ text: "not sent", dirty: true }) });
    await t.session.start();
    expect(t.session.wouldSetAside(`${URL_A}/`)).toBe(false);
    await t.session.connect(URL_A, "token");
    expect(t.screen).toMatchObject({ value: "not sent", editable: true });
    expect(t.screen.message).toBe("Changes are not sent yet");
    expect(t.aside).toEqual([]);
  });

  it("keeps another server's copy under another name", async () => {
    const t = setup({ disk: saved({ text: "note of A", synced_text: "note of A" }), url: URL_A });
    t.server.get.mockResolvedValue(noteReply("note of A"));
    await t.session.start();
    expect(t.session.wouldSetAside(URL_B)).toBe(false);
    await t.session.connect(URL_B, "token");
    expect(t.aside.map((note) => note.text)).toEqual(["note of A"]);
    await expect(t.onDisk()).resolves.toMatchObject({ server_url: URL_B });
  });
});

describe("starting with a connection", () => {
  it("reads the newer note", async () => {
    const t = setup({ disk: saved({}), url: URL_A });
    await expect(t.session.start()).resolves.toBe(false);
    expect(t.screen).toEqual({ value: "from the server", editable: true, message: "" });
  });

  it("keeps unsent text and asks for nothing", async () => {
    const t = setup({ disk: saved({ text: "not sent", dirty: true }), url: URL_A });
    await t.session.start();
    expect(t.screen).toMatchObject({ value: "not sent", editable: true });
    expect(t.server.get).not.toHaveBeenCalled();
  });

  it("stays editable when the server cannot be reached", async () => {
    const t = setup({ disk: saved({}), url: URL_A });
    t.server.get.mockResolvedValue(reply(0));
    await t.session.start();
    expect(t.screen).toEqual({
      value: "local copy",
      editable: true,
      message: "Can't reach the server",
    });
  });

  it("is read only until a new server's note has arrived", async () => {
    // The app stopped after saving the connection and before writing the copy.
    const t = setup({ disk: saved({ server_url: URL_B }), url: URL_A });
    t.server.get.mockResolvedValueOnce(reply(0));
    await t.session.start();
    expect(t.screen.editable).toBe(false);
    await t.session.refresh();
    expect(t.screen).toMatchObject({ value: "from the server", editable: true });
    expect(t.aside).toHaveLength(1);
  });

  it("is read only when the keychain cannot be read", async () => {
    const t = setup({ disk: saved({}) });
    t.server.connection.mockRejectedValueOnce("keychain: locked");
    await t.session.start();
    expect(t.screen).toEqual({ value: "local copy", editable: false, message: "Not connected" });
  });

  it("is read only, and writes nothing, when the local copy cannot be read", async () => {
    const t = setup({ url: URL_A });
    const files = { read: () => Promise.reject(new Error("locked")) };
    const write = vi.fn();
    const session = new Session({ ...files, write, setAside: write }, t.server, {
      text: () => "",
      show: () => {},
      setEditable: () => {},
      status: () => {},
    });
    await session.start();
    await expect(session.connect(URL_A, "token")).resolves.toBe("Can't read the local copy");
    expect(write).not.toHaveBeenCalled();
    expect(t.server.connect).not.toHaveBeenCalled();
  });

  it("does not replace text typed while the reply was on its way", async () => {
    const t = setup({ disk: saved({}), url: URL_A });
    let arrive: (result: ApiResult) => void = () => {};
    t.server.get.mockImplementationOnce(() => new Promise((resolve) => (arrive = resolve)));
    const started = t.session.start();
    await vi.waitFor(() => expect(t.server.get).toHaveBeenCalled());
    t.type("typed meanwhile");
    arrive(noteReply("from the server"));
    await started;
    expect(t.screen.value).toBe("typed meanwhile");
    await expect(t.onDisk()).resolves.toMatchObject({ text: "typed meanwhile", base_version: 3 });
  });
});

describe("a refused token or a lockout", () => {
  it("is not tried again after a rejection, until a new connection", async () => {
    const t = setup({ disk: saved({}), url: URL_A });
    t.server.get.mockResolvedValue(reply(401));
    await t.session.start();
    await t.session.refresh();
    expect(t.server.get).toHaveBeenCalledTimes(1);
    expect(t.screen).toMatchObject({ editable: true, message: "Signed out, check token" });
    await t.session.connect(URL_A, "token");
    await t.session.refresh();
    expect(t.server.get).toHaveBeenCalledTimes(2);
  });

  it("waits as long as the server says", async () => {
    vi.useFakeTimers();
    const t = setup({ disk: saved({}), url: URL_A });
    t.server.get.mockResolvedValueOnce({ status: 429, retryAfter: 900, body: null });
    await t.session.start();
    expect(t.screen.message).toBe("Locked, trying again later");
    vi.advanceTimersByTime(899_000);
    await t.session.refresh();
    expect(t.server.get).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(1000);
    await t.session.refresh();
    expect(t.server.get).toHaveBeenCalledTimes(2);
  });
});

describe("disconnecting", () => {
  it("keeps the copy and makes it read only", async () => {
    const t = setup({ disk: saved({}), url: URL_A });
    await t.session.start();
    await t.session.disconnect();
    expect(t.screen).toEqual({
      value: "from the server",
      editable: false,
      message: "Not connected",
    });
    expect(t.session.address).toBe(URL_A);
    await expect(t.onDisk()).resolves.toMatchObject({ text: "from the server" });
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
    [reply(401), "Token rejected"],
    [{ status: 429, retryAfter: 61, body: null }, "Locked after wrong tries. Try again in 2 min"],
    [reply(502), "The server is not available, try again"],
    [reply(404), "No note at that address"],
    [reply(200), "No note at that address"],
  ])("explains %o", (result, message) => {
    expect(problem(result)).toBe(message);
  });
});
