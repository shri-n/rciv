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

const TAG_KIND_ORDER = [
  "genre",
  "director",
  "writer",
  "creator",
  "cast",
  "character",
  "voice_actor",
  "studio",
  "network",
  "company",
  "country",
  "language",
  "keyword",
  "franchise",
  "developer",
  "publisher",
  "platform",
  "store",
  "series",
  "author",
  "artist",
  "staff",
  "tag",
];

const TAG_KIND_LABELS: Record<string, string> = {
  genre: "Genres",
  director: "Directors",
  writer: "Writers",
  creator: "Creators",
  cast: "Cast",
  character: "Characters",
  voice_actor: "Voice actors",
  studio: "Studios",
  network: "Networks",
  company: "Production companies",
  country: "Countries",
  language: "Languages",
  keyword: "Keywords",
  franchise: "Franchise",
  developer: "Developers",
  publisher: "Publishers",
  platform: "Platforms",
  store: "Stores",
  series: "Series",
  author: "Authors",
  artist: "Artists",
  staff: "Staff",
  tag: "Tags",
};

export function tagKindLabel(kind: string): string {
  return (
    TAG_KIND_LABELS[kind] ??
    (kind ? kind.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase()) : "Tags")
  );
}

export function tagKindOrder(kind: string): number {
  const i = TAG_KIND_ORDER.indexOf(kind);
  return i === -1 ? TAG_KIND_ORDER.length : i;
}

/** Repeat a finished title, worded for the kind of media. */
export function rewatchLabel(kind: string | null | undefined): string {
  switch (kind) {
    case "game":
      return "Replay";
    case "book":
    case "manga":
    case "comic":
      return "Reread";
    default:
      return "Rewatch";
  }
}

/** Wording for the "log progress through…" action, keyed to what you do with it. */
export function throughActionLabel(kind: string | null | undefined): string {
  switch (kind) {
    case "book":
    case "manga":
      return "Read to…";
    case "game":
      return "Played to…";
    default:
      return "Watched through…";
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
      return "#fb7a4a";
    case "paused":
      return "#fbbf24";
    case "completed":
      return "#34d399";
    case "dropped":
      return "#f87171";
    default:
      return "#9ca3af";
  }
}

// Subtle, desaturated placeholder tints keyed to media type and title hash so
// missing art looks intentional without competing with real covers or the UI accent.
const TYPE_GRADIENTS: Record<string, [string, string][]> = {
  movie: [
    ["#33415c", "#1a2130"],
    ["#2f3b4d", "#181e29"],
    ["#3a4558", "#1c222d"],
  ],
  tv: [
    ["#2f4a48", "#182625"],
    ["#35524d", "#1a2926"],
    ["#2c4341", "#162322"],
  ],
  anime: [
    ["#40385c", "#201c2f"],
    ["#453a63", "#221e33"],
    ["#383252", "#1c1930"],
  ],
  manga: [
    ["#4a3445", "#251a23"],
    ["#52374a", "#291b25"],
    ["#44303f", "#231922"],
  ],
  book: [
    ["#473c2f", "#241e18"],
    ["#4d4032", "#271f19"],
    ["#41372c", "#211b16"],
  ],
  game: [
    ["#2f473b", "#18241e"],
    ["#355044", "#1b2821"],
    ["#2b4237", "#16201b"],
  ],
  comic: [
    ["#4a3a30", "#251d18"],
    ["#503e33", "#281f1a"],
    ["#44352c", "#221a16"],
  ],
  collection: [
    ["#3a3f4a", "#1c2028"],
    ["#3f4552", "#20242c"],
    ["#353a45", "#1a1e25"],
  ],
  default: [
    ["#3a4150", "#1b1f27"],
    ["#343b48", "#181b22"],
    ["#404756", "#1f232c"],
  ],
};

function hashString(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

export function gradientFor(title: string, type?: string | null): string {
  const palette = (type && TYPE_GRADIENTS[type]) || TYPE_GRADIENTS.default;
  const [a, b] = palette[hashString(title) % palette.length];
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

/** Local-time YYYY/MM/DD for the date fields in dialogs. */
export function toDateInput(ms: number | null | undefined): string {
  if (ms == null) return "";
  const d = new Date(ms);
  return `${d.getFullYear()}/${String(d.getMonth() + 1).padStart(2, "0")}/${String(d.getDate()).padStart(2, "0")}`;
}

export function todayInput(): string {
  return toDateInput(Date.now());
}

/** Parse YYYY/MM/DD (or YYYY-MM-DD) as local noon so day/month buckets never shift. */
export function fromDateInput(value: string): number | null {
  const m = /^(\d{4})[/-](\d{1,2})[/-](\d{1,2})$/.exec(value.trim());
  if (!m) return null;
  const y = Number(m[1]);
  const mo = Number(m[2]);
  const day = Number(m[3]);
  if (mo < 1 || mo > 12 || day < 1 || day > 31) return null;
  const d = new Date(y, mo - 1, day, 12, 0, 0, 0);
  if (d.getFullYear() !== y || d.getMonth() !== mo - 1 || d.getDate() !== day) return null;
  return d.getTime();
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
