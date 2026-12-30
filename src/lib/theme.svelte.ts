export interface ThemeDef {
  id: string;
  name: string;
  description: string;
  bg: string;
  panel: string;
  accent: string;
}

export const THEMES: ThemeDef[] = [
  {
    id: "amber",
    name: "Classic Amber",
    description: "The original warm amber on deep charcoal.",
    bg: "#0f1115",
    panel: "#191c22",
    accent: "#f5a524",
  },
  {
    id: "cyan",
    name: "Slate & Ice Cyan",
    description: "Crisp, developer/letterboxd-adjacent — great for mixed media.",
    bg: "#0d1117",
    panel: "#161b22",
    accent: "#38bdf8",
  },
  {
    id: "terracotta",
    name: "Obsidian & Terracotta",
    description: "Editorial, print/book-friendly — softer than raw yellow.",
    bg: "#111010",
    panel: "#1b1918",
    accent: "#e07a5f",
  },
  {
    id: "forest",
    name: "Deep Forest & Sage",
    description: "Calm, low-glare late-night reading and tracking.",
    bg: "#0c1210",
    panel: "#141e1b",
    accent: "#34d399",
  },
  {
    id: "violet",
    name: "Graphite & Violet",
    description: "Cozy anime/game tracker feel with high contrast on dark.",
    bg: "#101014",
    panel: "#191922",
    accent: "#a78bfa",
  },
];

const STORAGE_KEY = "rciv-theme";
const THEME_IDS = new Set(THEMES.map((t) => t.id));

function storedTheme(): string {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    return saved && THEME_IDS.has(saved) ? saved : "amber";
  } catch {
    return "amber";
  }
}

export const themeState = $state({ id: storedTheme() });

export function initTheme() {
  document.documentElement.dataset.theme = themeState.id;
}

export function setTheme(id: string) {
  if (!THEME_IDS.has(id)) return;
  themeState.id = id;
  document.documentElement.dataset.theme = id;
  try {
    localStorage.setItem(STORAGE_KEY, id);
  } catch {
    // storage may be unavailable; the theme still applies for this session
  }
}
