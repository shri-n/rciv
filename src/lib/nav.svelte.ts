type Origin = { path: string; label: string };

function labelFor(path: string): string {
  const p = path.split("?")[0];
  if (p === "/") return "Home";
  if (p === "/library") return "Library";
  if (p === "/diary") return "Diary";
  if (p === "/stats") return "Stats";
  if (p === "/lists") return "Lists";
  if (p.startsWith("/lists/")) return "List";
  if (p === "/search") return "Search";
  if (p === "/settings") return "Import / Export";
  if (p.startsWith("/media/")) return "Back";
  return "Back";
}

export const navOrigin = $state<{ from: Origin | null; current: string }>({
  from: null,
  current: "",
});

let lastPath = "";

/** Record a navigation so detail views can return to the route the user came from. */
export function trackRoute(fullPath: string) {
  if (fullPath === lastPath) return;
  if (lastPath) {
    navOrigin.from = { path: lastPath, label: labelFor(lastPath) };
  }
  lastPath = fullPath;
  navOrigin.current = fullPath;
}

export function detailOrigin(): Origin {
  return navOrigin.from ?? { path: "/library", label: "Library" };
}
