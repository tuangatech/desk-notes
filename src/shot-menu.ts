// A drop-down list whose choices are pictures of lines, which a `<select>` cannot show. The page
// gives the button, the empty list and the choices; the choices are drawn here.

const SVG = "http://www.w3.org/2000/svg";

/** One choice: how thick the sample line is, in points, and its dashes in line widths. */
export type Choice = { value: string; label: string; points: number; pattern: readonly number[] };

/** The room left at each end of a sample for the round ends of a thick line. */
const LEAD = 5;
/** How long the samples in an open list are. The button's are shorter, to keep the strip narrow;
 * a list is wide enough for a dash dot to show a dot and a dash again. */
const LIST_LENGTH = 64;

/** A picture of a line, `length` wide. */
export function sample(choice: Pick<Choice, "points" | "pattern">, length = 44): SVGSVGElement {
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", `0 0 ${length} 12`);
  svg.setAttribute("aria-hidden", "true");
  svg.classList.add("sample");
  const line = document.createElementNS(SVG, "line");
  line.setAttribute("x1", String(LEAD));
  line.setAttribute("x2", String(length - LEAD));
  line.setAttribute("y1", "6");
  line.setAttribute("y2", "6");
  line.setAttribute("stroke-width", String(choice.points));
  line.setAttribute("stroke-linecap", choice.pattern.length === 0 ? "round" : "butt");
  if (choice.pattern.length > 0) {
    line.setAttribute("stroke-dasharray", choice.pattern.map((part) => part * choice.points).join(" "));
  }
  svg.append(line);
  return svg;
}

function caret(): SVGSVGElement {
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", "0 0 8 8");
  svg.setAttribute("aria-hidden", "true");
  svg.classList.add("caret");
  const path = document.createElementNS(SVG, "path");
  path.setAttribute("d", "M1.5 3l2.5 2.5L6.5 3");
  svg.append(path);
  return svg;
}

export type Dropdown = {
  /** Shows which choice is in use: on the button, and in the list. */
  show: (value: string) => void;
  close: () => void;
  readonly isOpen: boolean;
  /** Whether a node is the dropdown's own, for a click that is outside it. */
  has: (node: Node | null) => boolean;
};

export function dropdown(parts: {
  button: HTMLButtonElement;
  list: HTMLElement;
  choices: readonly Choice[];
  /** Called when a choice is clicked. */
  onPick: (value: string) => void;
  /** Called when the list opens, so that the page can close the others. */
  onOpen: () => void;
}): Dropdown {
  const { button, list, choices } = parts;
  const items = new Map<string, HTMLElement>();
  list.replaceChildren();
  for (const choice of choices) {
    const item = document.createElement("li");
    item.setAttribute("role", "option");
    item.setAttribute("aria-label", choice.label);
    item.setAttribute("aria-selected", "false");
    item.append(sample(choice, LIST_LENGTH));
    item.addEventListener("click", () => {
      close();
      parts.onPick(choice.value);
    });
    list.append(item);
    items.set(choice.value, item);
  }

  function close(): void {
    list.hidden = true;
    button.setAttribute("aria-expanded", "false");
  }

  function open(): void {
    parts.onOpen();
    list.hidden = false;
    button.setAttribute("aria-expanded", "true");
  }

  button.addEventListener("click", () => (list.hidden ? open() : close()));

  return {
    show(value) {
      for (const [key, item] of items) item.setAttribute("aria-selected", String(key === value));
      const choice = choices.find((one) => one.value === value);
      if (choice) button.replaceChildren(sample(choice), caret());
    },
    close,
    get isOpen() {
      return !list.hidden;
    },
    has: (node) => node !== null && (button.contains(node) || list.contains(node)),
  };
}
