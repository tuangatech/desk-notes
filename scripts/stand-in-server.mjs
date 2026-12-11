// A pretend Andy on this computer, to see by hand what the app does when saves fail.
// Run it with `node scripts/stand-in-server.mjs`, connect the app to the address it prints with
// any made-up token, then type 404, 408 or ok here and press Enter.
// The note is held in memory. Neither the token nor the text is printed or saved.
import { createServer } from "node:http";
import { createInterface } from "node:readline";

const port = 8098;
let failWith = null; // a status code, or null to answer as Andy does
let note = { content: "A note on the stand-in server", version: 1 };

const say = (line) => console.log(`${new Date().toLocaleTimeString()}  ${line}`);

const server = createServer((request, response) => {
  let received = "";
  request.setEncoding("utf8");
  request.on("data", (chunk) => (received += chunk));
  request.on("end", () => {
    const reply = (status, body, headers = {}) => {
      say(`${request.method} -> ${status}`);
      response.writeHead(status, { "Content-Type": "application/json", ...headers });
      response.end(body && JSON.stringify(body));
    };
    if (request.url !== "/api/sticky") return reply(404);
    if (failWith !== null) return reply(failWith, { detail: "made to fail" });
    if (request.method === "PUT") {
      try {
        const { content } = JSON.parse(received);
        if (typeof content !== "string") return reply(422);
        note = { content: content.replace(/\r\n?/g, "\n"), version: note.version + 1 };
      } catch {
        return reply(422);
      }
      return reply(200, { ...note, conflict: false });
    }
    const etag = `"${note.version}"`;
    if (request.headers["if-none-match"] === etag) return reply(304, undefined, { ETag: etag });
    return reply(200, note, { ETag: etag });
  });
});

server.listen(port, "127.0.0.1", () => {
  say(`Stand-in Andy at http://127.0.0.1:${port}`);
  say("Type 404, 408 or another error code to make requests fail, ok to stop. Ctrl+C quits.");
});

createInterface({ input: process.stdin }).on("line", (line) => {
  const word = line.trim();
  if (word === "ok") failWith = null;
  else if (/^[45]\d\d$/.test(word)) failWith = Number(word);
  else return say('Type an error code such as 404, or "ok"');
  say(failWith === null ? "Now answering normally" : `Now answering ${failWith}`);
});
