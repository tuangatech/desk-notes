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
  const disconnect = element<HTMLButtonElement>("#disconnect");
  /** The address the owner was warned about; a second Connect goes ahead. */
  let warned: string | null = null;

  const render = () => {
    disconnect.hidden = !session.connected;
    token.placeholder = session.connected ? "Saved in the system keychain" : "";
  };

  const open = () => {
    if (page.hidden) {
      address.value = session.address ?? DEFAULT_ADDRESS;
      message.textContent = "";
    }
    note.hidden = true;
    page.hidden = false;
    render();
    token.focus();
  };

  const close = () => {
    token.value = "";
    warned = null;
    page.hidden = true;
    note.hidden = false;
    onClose();
  };

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (connect.disabled) return;
    if (session.wouldSetAside(address.value) && warned !== address.value) {
      warned = address.value;
      message.textContent =
        "The unsent text on this computer will be set aside in a file. Press Connect again to go on.";
      return;
    }
    connect.disabled = true;
    message.textContent = "Connecting…";
    void session.connect(address.value, token.value).then((problem) => {
      connect.disabled = false;
      message.textContent = problem ?? "";
      if (problem === null) close();
    });
  });

  disconnect.addEventListener("click", () => {
    void session.disconnect().then(
      () => {
        message.textContent = "Disconnected. The token was removed from the keychain.";
        render();
      },
      (error: unknown) => {
        message.textContent = String(error);
      },
    );
  });

  page.addEventListener("keydown", (event) => {
    if (event.key === "Escape") close();
  });

  return { open, toggle: () => (page.hidden ? open() : close()) };
}
