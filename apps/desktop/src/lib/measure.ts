/** Finds what a person would call a broken layout. It runs in the tests and inside the real webview of each system. */
export interface Fault {
  kind: "outside" | "cut" | "overflow" | "small" | "image" | "font";
  where: string;
  detail: string;
}

const name = (element: Element) => {
  const text = (element.getAttribute("aria-label") ?? element.textContent ?? "")
    .trim()
    .replace(/\s+/g, " ")
    .slice(0, 40);
  return `${element.tagName.toLowerCase()}${element.classList[0] ? `.${element.classList[0]}` : ""} "${text}"`;
};

/** An ancestor that scrolls on purpose makes it fine for its content to be out of sight. */
function scrolls(element: Element, view: Window): boolean {
  for (let parent = element.parentElement; parent; parent = parent.parentElement) {
    if (parent === parent.ownerDocument.body) return false;
    const style = view.getComputedStyle(parent);
    if (/auto|scroll/.test(style.overflowX + style.overflowY)) return true;
  }
  return false;
}

export function measure(doc: Document): Fault[] {
  const view = doc.defaultView!;
  const [width, height] = [view.innerWidth, view.innerHeight];
  const faults: Fault[] = [];
  const add = (kind: Fault["kind"], element: Element, detail: string) =>
    faults.push({ kind, where: name(element), detail });

  if (doc.documentElement.scrollWidth > width + 1 || doc.documentElement.scrollHeight > height + 1) {
    add(
      "overflow",
      doc.documentElement,
      `the page is ${doc.documentElement.scrollWidth} × ${doc.documentElement.scrollHeight} in a window of ${width} × ${height}`,
    );
  }
  for (const image of doc.images) if (image.complete && image.naturalWidth === 0) add("image", image, image.src);

  for (const element of doc.body.querySelectorAll("*")) {
    if (element.closest("svg, .cb-hidden, [data-measure='skip']")) continue;
    const box = element.getBoundingClientRect();
    if (!box.width || !box.height) continue;
    const style = view.getComputedStyle(element);
    if (style.visibility === "hidden") continue;
    // Text kept only for screen readers is one pixel wide on purpose, and has to be clipped to count as that.
    if (box.width <= 2 && box.height <= 2 && style.clipPath !== "none") continue;
    const text = [...element.childNodes].some((node) => node.nodeType === 3 && node.textContent!.trim());
    const control = element.matches("button, input, select, textarea, a[href]");
    if (!text && !control) continue;
    if (
      (box.right > width + 1 || box.bottom > height + 1 || box.left < -1 || box.top < -1) &&
      !scrolls(element, view)
    ) {
      add("outside", element, `ends at ${Math.round(box.right)} × ${Math.round(box.bottom)} of ${width} × ${height}`);
    }
    const ends = style.textOverflow === "ellipsis" && element.hasAttribute("title");
    if (text && !ends && style.display !== "inline" && !/auto|scroll/.test(style.overflowX)) {
      if (element.scrollWidth > element.clientWidth + 2 && element.clientWidth > 0)
        add("cut", element, `text needs ${element.scrollWidth} and has ${element.clientWidth}`);
    }
    // Text can also be hidden by a parent that cuts it without scrolling.
    if (text && !ends) {
      for (let parent = element.parentElement; parent && parent !== doc.body; parent = parent.parentElement) {
        const outer = view.getComputedStyle(parent);
        if (/auto|scroll/.test(outer.overflowX + outer.overflowY)) break;
        if (outer.overflowX === "hidden" || outer.overflowY === "hidden") {
          const edge = parent.getBoundingClientRect();
          if (box.right > edge.right + 2 || box.bottom > edge.bottom + 2) {
            add(
              "cut",
              element,
              `passes the edge of ${name(parent).split(" ")[0]} by ${Math.round(Math.max(box.right - edge.right, box.bottom - edge.bottom))}`,
            );
          }
          break;
        }
      }
    }
    if (text && parseFloat(style.fontSize) < 11) add("small", element, `text of ${style.fontSize}`);
  }
  return faults;
}

/** The bundled font must be in use: with another one, every width in the design is wrong. */
export function measureFont(doc: Document): Fault[] {
  const loaded = [...doc.fonts].some((font) => font.family.includes("Archivo") && font.status === "loaded");
  return loaded ? [] : [{ kind: "font", where: "document", detail: "Archivo did not load" }];
}
