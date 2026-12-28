// The tray menu on Windows (functional spec 21). Rust places and hides the window.

import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

import { trayMenuClose, trayMenuPick } from "./api";
import { element } from "./dom";
import { menuKey } from "./tray-menu-keys";

const menu = element("#menu");
const items = [...menu.querySelectorAll<HTMLButtonElement>("button")];

for (const item of items) {
  item.addEventListener("click", () => void trayMenuPick(item.dataset.item ?? ""));
  item.addEventListener("pointermove", () => item.focus());
  item.addEventListener("pointerleave", () => item.blur());
}

window.addEventListener("keydown", (event) => {
  const action = menuKey(
    event.key,
    items.findIndex((item) => item === document.activeElement),
    items.length,
  );
  if (action === null) return;
  event.preventDefault();
  if (action === "close") void trayMenuClose();
  else items[action.focus]?.focus();
});

window.addEventListener("contextmenu", (event) => event.preventDefault());

// Each time it opens: no item highlighted, and the keys go to the menu.
void getCurrentWebviewWindow().listen("tray-menu-opened", () => menu.focus());

void getVersion().then((version) => {
  element("#name").textContent = `Desktop Toolkit ${version}`;
});
