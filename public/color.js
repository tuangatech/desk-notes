// Applies the note's color before the page is first drawn. Rust sets it in the window, so each
// window has its own; main.ts keeps it up to date.
const given = window.__DESKNOTES__;
if (given && given.color) document.documentElement.dataset.color = given.color;
