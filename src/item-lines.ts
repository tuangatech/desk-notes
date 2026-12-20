// The editing view of a Reminders: a thin line under each item (functional spec 18.9). A textarea
// cannot say where a line ends once it has wrapped, so the text is laid out again in a hidden
// copy, and the lines are drawn as the textarea's own background, which scrolls with its text.

/** How far the lines stand in from the textarea's sides, in pixels. */
const INSET = 16;

export function itemLines(
  editor: HTMLTextAreaElement,
  /** Whether the window is a Reminders now; otherwise nothing is drawn. */
  active: () => boolean,
): { update(): void } {
  const copy = document.createElement("div");
  // The same layout as the copy that finds the boxes (checkbox.ts); one block for each line.
  copy.className = "note-copy";
  copy.setAttribute("aria-hidden", "true");
  editor.after(copy);
  /** What the lines were last drawn for. */
  let drawnFor = "";
  let queued = false;

  function draw(): void {
    queued = false;
    if (!active() || editor.hidden) {
      if (drawnFor !== "") editor.style.background = "";
      drawnFor = "";
      return;
    }
    const key = `${editor.clientWidth} ${getComputedStyle(editor).fontSize} ${editor.value}`;
    if (key === drawnFor) return;
    drawnFor = key;
    const lines = editor.value.split("\n");
    copy.style.width = `${editor.clientWidth}px`;
    copy.replaceChildren(
      ...lines.map((line) => {
        const block = document.createElement("div");
        // A blank line still has its height.
        block.textContent = line === "" ? "\u200b" : line;
        return block;
      }),
    );
    let last = -1;
    lines.forEach((line, at) => {
      if (line.trim() !== "") last = at;
    });
    const rules: string[] = [];
    for (const [at, block] of [...copy.children].entries()) {
      if (at >= last || lines[at].trim() === "") continue;
      const end = (block as HTMLElement).offsetTop + (block as HTMLElement).offsetHeight - 1;
      rules.push(
        `linear-gradient(var(--rule), var(--rule)) ${INSET}px ${end}px / calc(100% - ${2 * INSET}px) 1px no-repeat local`,
      );
    }
    editor.style.background = rules.join(",");
  }

  /** Draws the lines soon, once for however many changes come together. */
  function update(): void {
    if (queued) return;
    queued = true;
    requestAnimationFrame(draw);
  }

  editor.addEventListener("input", update);
  new ResizeObserver(update).observe(editor);
  // A change of the text size is a change of a property of the page.
  new MutationObserver(update).observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["style"],
  });
  return { update };
}
