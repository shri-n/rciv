export function kindLabel(kind: string): string {
  switch (kind) {
    case "movie":
      return "Movie";
    case "tv":
      return "TV";
    case "anime":
      return "Anime";
    case "manga":
      return "Manga";
    case "book":
      return "Book";
    case "game":
      return "Game";
    case "comic":
      return "Comic";
    case "season":
      return "Season";
    case "collection":
      return "Collection";
    default:
      return kind ? kind[0].toUpperCase() + kind.slice(1) : "Item";
  }
}

export function kindPlural(kind: string): string {
  switch (kind) {
    case "movie":
      return "Movies";
    case "tv":
      return "TV";
    case "anime":
      return "Anime";
    case "manga":
      return "Manga";
    case "book":
      return "Books";
    case "game":
      return "Games";
    case "comic":
      return "Comics";
    default:
      return kindLabel(kind);
  }
}

export function statusLabel(status: string | null | undefined): string {
  switch (status) {
    case "planned":
      return "Planned";
    case "active":
      return "Active";
    case "paused":
      return "Paused";
    case "dropped":
      return "Dropped";
    case "completed":
      return "Finished";
    default:
      return status ?? "";
  }
}

export function statusColor(status: string | null | undefined): string {
  switch (status) {
    case "active":
      return "var(--accent)";
    case "completed":
      return "var(--teal)";
    case "paused":
      return "#93c5fd";
    case "dropped":
      return "#f87171";
    default:
      return "#9ca3af";
  }
}

const GRADIENTS: [string, string][] = [
  ["#b7433a", "#5b1f1b"],
  ["#3f9b8b", "#16443f"],
  ["#d39134", "#6a4319"],
  ["#4f7fd0", "#1d3565"],
  ["#6f5cc9", "#2a2260"],
  ["#b94d78", "#5a213c"],
  ["#2f7a4a", "#123a22"],
  ["#8a6a5a", "#43312a"],
  ["#c27a3a", "#5b3616"],
  ["#3f8f9e", "#173f47"],
  ["#a44a4a", "#47201f"],
  ["#5c8a3a", "#2a431a"],
];

function hashString(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

export function gradientFor(title: string): string {
  const [a, b] = GRADIENTS[hashString(title) % GRADIENTS.length];
  return `radial-gradient(120% 90% at 25% 15%, ${a} 0%, transparent 60%), linear-gradient(160deg, ${a} 0%, ${b} 100%)`;
}

export function fmtDate(ms: number | null | undefined, opts?: Intl.DateTimeFormatOptions): string {
  if (ms == null) return "";
  const d = new Date(ms);
  return new Intl.DateTimeFormat(
    "en-US",
    opts ?? { month: "short", day: "numeric", year: "numeric" },
  ).format(d);
}

export function fmtDay(ms: number | null | undefined): string {
  if (ms == null) return "";
  return new Intl.DateTimeFormat("en-US", { day: "numeric" }).format(new Date(ms));
}

export function fmtMonth(ms: number | null | undefined): string {
  if (ms == null) return "";
  return new Intl.DateTimeFormat("en-US", { month: "short" }).format(new Date(ms));
}

export function fmtWeekday(ms: number | null | undefined): string {
  if (ms == null) return "";
  return new Intl.DateTimeFormat("en-US", { weekday: "short" }).format(new Date(ms));
}

export function monthKey(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

export function monthLabel(ms: number): string {
  return new Intl.DateTimeFormat("en-US", { month: "long", year: "numeric" }).format(new Date(ms));
}

export function fmtNumber(n: number | null | undefined, digits = 1): string {
  if (n == null) return "—";
  if (Number.isInteger(n)) return String(n);
  return n.toFixed(digits).replace(/\.0$/, "");
}

export function fmtHours(h: number | null | undefined): string {
  if (h == null) return "0h";
  if (h >= 100) return `${Math.round(h)}h`;
  return `${Math.round(h * 10) / 10}h`;
}

export interface EventLike {
  type: string;
  value?: number | null;
  season?: number | null;
  unit?: string | null;
  note?: string | null;
}

function unitTarget(value: number | null | undefined, season: number | null | undefined, unit: string | null | undefined): string {
  if (value == null) return "";
  if (season != null) return `S${season} E${value}`;
  switch (unit) {
    case "ep":
      return `E${value}`;
    case "pg":
      return `p ${value}`;
    case "ch":
      return `Ch ${value}`;
    case "h":
      return `${value}h`;
    case "min":
      return `${value} min`;
    default:
      return String(value);
  }
}

export function eventTitle(ev: EventLike): string {
  switch (ev.type) {
    case "started":
      return "Started";
    case "progress":
      return "Progress";
    case "note":
      return "Note";
    case "paused":
      return "Paused";
    case "resumed":
      return "Resumed";
    case "dropped":
      return "Dropped";
    case "finished":
      return "Finished";
    default:
      return ev.type;
  }
}

export function eventDetail(ev: EventLike): string {
  switch (ev.type) {
    case "started":
      return ev.season != null ? `S${ev.season} E1` : "";
    case "progress":
    case "finished": {
      const t = unitTarget(ev.value, ev.season, ev.unit);
      return t ? `Reached ${t}` : "";
    }
    case "paused":
    case "resumed":
    case "dropped": {
      if (ev.type === "paused" || ev.type === "resumed") {
        return ev.value != null && !ev.season ? unitTarget(ev.value, null, ev.unit) : "";
      }
      return "";
    }
    default:
      return "";
  }
}

export function trimmed(s: string | null | undefined, max = 160): string {
  if (!s) return "";
  const t = s.replace(/\s+/g, " ").trim();
  return t.length > max ? t.slice(0, max - 1).trimEnd() + "…" : t;
}
