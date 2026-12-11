// Applies the last color before the page is first drawn; color.ts keeps it up to date.
try {
  const color = localStorage.getItem("color");
  if (color) document.documentElement.dataset.color = color;
} catch {
  // Without it the page starts blue and takes its color a moment later.
}
