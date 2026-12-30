// Stay within the requested Markdown section even if its first example moves.
export function sectionElement<T extends Element>(id: string, selector: string) {
  let node = document.getElementById(id)?.nextElementSibling;
  while (node && !node.matches("h1, h2")) {
    if (node.matches(selector)) return node as T;
    node = node.nextElementSibling;
  }
  return null;
}
