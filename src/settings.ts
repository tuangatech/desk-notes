// The Settings page: it takes the address and token, and holds the token no longer than that.

import { element } from "./dom";
import type { Session } from "./session";

const DEFAULT_ADDRESS = "https://andy-service-production.up.railway.app";

export function settingsPage(session: Session, onClose: () => void) {
  const page = element("#settings");
  const note = element("#note-page");
  const form = element<HTMLFormElement>("#connect-form");
  const address = element<HTMLInputElement>("#server-url");
  const token = element<HTMLInputElement>("#token");
  const message = element("#settings-message");
  const connect = element<HTMLButtonElement>("#connect");
  const cancel = element<HTMLButtonElement>("#cancel");
  /** The address the owner was warned about; a second Connect goes ahead. */
  let warned: string | null = null;
  let connecting = false;

  /** The saved token is never shown, so a typed one is what makes a change to connect. */
  const render = () => {
    connect.disabled = connecting || token.value.trim() === "";
    // A connection under way cannot be taken back.
    cancel.disabled = connecting;
  };

  const open = () => {
    if (page.hidden) {
      address.value = session.address ?? DEFAULT_ADDRESS;
      token.placeholder = session.connected ? "Saved in the system keychain" : "";
      message.textContent = "";
    }
    note.hidden = true;
    page.hidden = false;
    render();
    // Nothing is focused, so stray typing goes nowhere.
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  };

  const close = () => {
    if (connecting) return;
    token.value = "";
    warned = null;
    page.hidden = true;
    note.hidden = false;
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
      if (problem === null) close();
    });
  });

  cancel.addEventListener("click", close);

  // On the window, as nothing on the page has the focus when it opens.
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !event.isComposing && !page.hidden) close();
  });

  return { open, toggle: () => (page.hidden ? open() : close()) };
}
