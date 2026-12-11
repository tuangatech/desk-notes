// The Settings page: it takes the address and token, and holds the token no longer than that.

import { element } from "./dom";
import type { Session } from "./session";

const DEFAULT_ADDRESS = "https://andy-service-production.up.railway.app";

const HEALTH: Record<Session["health"], string> = {
  none: "Not connected",
  ok: "Connected",
  offline: "Can't reach the server",
  "signed-out": "Signed out",
  locked: "Locked for now",
};

export function settingsPage(
  session: Session,
  onOpen: () => void,
  onClose: () => void,
  /** A connection was saved: its address or token may be new. */
  onConnected: () => void,
) {
  const page = element("#settings");
  const note = element("#note-page");
  const form = element<HTMLFormElement>("#connect-form");
  const address = element<HTMLInputElement>("#server-url");
  const token = element<HTMLInputElement>("#token");
  const message = element("#settings-message");
  const connect = element<HTMLButtonElement>("#connect");
  const back = element<HTMLButtonElement>("#back");
  const title = element("#title");
  const colors = element("#colors");
  const pin = element("#pin");
  const gear = element("#open-settings");
  const state = element("#connection-state");
  const saved = element("#token-saved");
  const noteTitle = title.textContent;
  /** The address the owner was warned about; a second Connect goes ahead. */
  let warned: string | null = null;
  let connecting = false;

  /** The saved token is never shown, so a typed one is what makes a change to connect. */
  const render = () => {
    connect.disabled = connecting || token.value.trim() === "";
    // A connection under way cannot be taken back.
    back.disabled = connecting;
  };

  /** What is known about the saved connection; it can change while the page is open. */
  const refresh = () => {
    const health = session.health;
    const text = HEALTH[health];
    // Set only on a change, so that a screen reader is not told again and again.
    if (state.textContent !== text) state.textContent = text;
    state.dataset.state = health;
    saved.hidden = !session.connected;
    token.placeholder = session.connected ? "Paste a new token to change it" : "Paste your token";
  };

  /** The header names the page that is shown and offers only what works there. */
  const showHeader = (settings: boolean) => {
    back.hidden = !settings;
    colors.hidden = settings;
    pin.hidden = settings;
    gear.hidden = settings;
    title.textContent = settings ? "Settings" : noteTitle;
  };

  const open = () => {
    if (page.hidden) {
      address.value = session.address ?? DEFAULT_ADDRESS;
      message.textContent = "";
    }
    note.hidden = true;
    page.hidden = false;
    showHeader(true);
    render();
    refresh();
    onOpen();
    // Nothing is focused, so stray typing goes nowhere.
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  };

  const close = () => {
    if (connecting) return;
    token.value = "";
    warned = null;
    page.hidden = true;
    note.hidden = false;
    showHeader(false);
    onClose();
  };

  token.addEventListener("input", render);

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (connect.disabled) return;
    if (session.wouldSetAside(address.value) && warned !== address.value) {
      warned = address.value;
      message.textContent =
        "The unsent text on this computer will be set aside in a file. Press Connect again to go on.";
      return;
    }
    connecting = true;
    render();
    message.textContent = "Connecting…";
    void session.connect(address.value, token.value).then((problem) => {
      connecting = false;
      render();
      message.textContent = problem ?? "";
      if (problem === null) {
        onConnected();
        close();
      }
    });
  });

  back.addEventListener("click", close);

  // On the window, as nothing on the page has the focus when it opens.
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !event.isComposing && !page.hidden) close();
  });

  return {
    open,
    /** The connection's state may have changed. */
    changed(): void {
      if (!page.hidden) refresh();
    },
  };
}
