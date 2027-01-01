import { tick } from "svelte";

export type ListRoute = "library" | "diary";

export type ListPosition = {
  route: ListRoute;
  filterSig: string;
  itemId: string;
  scrollTop: number;
  count: number;
};

let pending: ListPosition | null = null;

/** Remember where the user was in a paginated list before opening a detail view. */
export function rememberListPosition(position: ListPosition) {
  pending = position;
}

/** Consume the saved position only when the list returns with the same filters. */
export function takeListPosition(route: ListRoute, filterSig: string): ListPosition | null {
  if (!pending || pending.route !== route || pending.filterSig !== filterSig) return null;
  const position = pending;
  pending = null;
  return position;
}

export function clearListPosition() {
  pending = null;
}

export function currentListScrollTop(): number {
  return document.querySelector<HTMLElement>(".main-scroll")?.scrollTop ?? 0;
}

/** Wait for the restored items to render, then scroll the previously opened row back into view. */
export async function restoreListScroll(
  root: HTMLElement | null,
  attr: string,
  position: ListPosition,
) {
  await tick();
  if (!root) return;
  const scroller = root.closest<HTMLElement>(".main-scroll");
  if (!scroller) return;
  const target = [...root.querySelectorAll<HTMLElement>(`[${attr}]`)].find(
    (el) => el.getAttribute(attr) === position.itemId,
  );
  if (!target) return;
  scroller.scrollTop = position.scrollTop;
  const rect = target.getBoundingClientRect();
  const view = scroller.getBoundingClientRect();
  if (rect.bottom < view.top || rect.top > view.bottom) {
    target.scrollIntoView({ block: "center" });
  }
}
