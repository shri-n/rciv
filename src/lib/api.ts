import { commands, type CollectionLink, type CustomMediaDraft, type KeyStatus } from "./bindings";

export * from "./bindings";

type Res<T> = { status: "ok"; data: T } | { status: "error"; error: string };

async function unwrap<T>(p: Promise<Res<T>>): Promise<T> {
  const r = await p;
  if (r.status === "ok") return r.data;
  throw new Error(typeof r.error === "string" ? r.error : "Something went wrong.");
}

export const api = {
  home: () => unwrap(commands.home()),
  library: (f: Parameters<typeof commands.library>[0]) => unwrap(commands.library(f)),
  libraryPage: (f: Parameters<typeof commands.libraryPage>[0], limit: number, offset: number) =>
    unwrap(commands.libraryPage(f, limit, offset)),
  search: (q: string, kind: string) => unwrap(commands.search(q, kind)),
  addMedia: (mediaId: string) => unwrap(commands.addMedia(mediaId)),
  addCustom: (draft: Parameters<typeof commands.addCustom>[0]) => unwrap(commands.addCustom(draft)),
  editMedia: (mediaId: string, edit: Parameters<typeof commands.editMedia>[1]) =>
    unwrap(commands.editMedia(mediaId, edit)),
  resetMediaMetadata: (mediaId: string) => unwrap(commands.resetMediaMetadata(mediaId)),
  refreshMediaMetadata: (mediaId: string) => unwrap(commands.refreshMediaMetadata(mediaId)),
  detail: (mediaId: string) => unwrap(commands.detail(mediaId)),
  setEntryTags: (mediaId: string, tags: string[]) => unwrap(commands.setEntryTags(mediaId, tags)),
  linkChild: (parentId: string, childId: string, kind: string, position: number | null = null, chronoPosition: number | null = null) =>
    unwrap(commands.linkChild(parentId, childId, kind, position, chronoPosition)),
  unlinkChild: (parentId: string, childId: string, kind: string) => unwrap(commands.unlinkChild(parentId, childId, kind)),
  reorderCollection: (parentId: string, childIds: string[]) =>
    unwrap(commands.reorderCollection(parentId, childIds)),
  addSeason: (
    parentId: string,
    seasonNumber: number | null = null,
    title: string | null = null,
    episodes: number | null = null,
    year: number | null = null,
    cover: string | null = null,
  ) => unwrap(commands.addSeason(parentId, seasonNumber, title, episodes, year, cover)),
  createCollectionWithChild: (name: string, childId: string) => unwrap(commands.createCollectionWithChild(name, childId)),
  createCollectionChild: (parentId: string, draft: CustomMediaDraft) => unwrap(commands.createCollectionChild(parentId, draft)),
  listCollections: (mediaId: string | null = null): Promise<CollectionLink[]> => unwrap(commands.listCollections(mediaId)),
  listPersonalTags: () => unwrap(commands.listPersonalTags()),
  logProgress: (sessionId: string, value: number, season: number | null = null, note: string | null = null, at: number | null = null) =>
    unwrap(commands.logProgress(sessionId, value, season, note, at)),
  addNote: (sessionId: string, note: string, at: number | null = null) => unwrap(commands.addNote(sessionId, note, at)),
  setStatus: (mediaId: string, status: string, at: number | null = null) =>
    unwrap(commands.setStatus(mediaId, status, at)),
  startRewatch: (mediaId: string, at: number | null = null) => unwrap(commands.startRewatch(mediaId, at)),
  updateEventAt: (eventId: string, at: number) => unwrap(commands.updateEventAt(eventId, at)),
  updateProgressEvent: (eventId: string, value: number, at: number | null = null) =>
    unwrap(commands.updateProgressEvent(eventId, value, at)),
  updateNoteEvent: (eventId: string, note: string, at: number | null = null) =>
    unwrap(commands.updateNoteEvent(eventId, note, at)),
  deleteEvent: (eventId: string) => unwrap(commands.deleteEvent(eventId)),
  saveReview: (sessionId: string, rating: number | null, review: string | null, spoiler: boolean) =>
    unwrap(commands.saveReview(sessionId, rating, review, spoiler)),
  setFavorite: (mediaId: string, favorite: boolean) => unwrap(commands.setFavorite(mediaId, favorite)),
  deleteEntry: (mediaId: string) => unwrap(commands.deleteEntry(mediaId)),
  diary: (includeProgress: boolean) => unwrap(commands.diary(includeProgress)),
  diaryPage: (includeProgress: boolean, limit: number, offset: number) =>
    unwrap(commands.diaryPage(includeProgress, limit, offset)),
  stats: (period: string, from: number | null = null, to: number | null = null) => unwrap(commands.stats(period, from, to)),
  timeline: (period: string, from: number | null = null, to: number | null = null) =>
    unwrap(commands.timeline(period, from, to)),
  lists: () => unwrap(commands.lists()),
  createList: (name: string, description: string | null, ranked: boolean, pinned: boolean) =>
    unwrap(commands.createList(name, description, ranked, pinned)),
  setListPinned: (listId: string, pinned: boolean) => unwrap(commands.setListPinned(listId, pinned)),
  deleteList: (listId: string) => unwrap(commands.deleteList(listId)),
  listDetail: (listId: string) => unwrap(commands.listDetail(listId)),
  addToList: (listId: string, mediaId: string) => unwrap(commands.addToList(listId, mediaId)),
  reorderList: (listId: string, mediaIds: string[]) => unwrap(commands.reorderList(listId, mediaIds)),
  removeFromList: (listId: string, mediaId: string) => unwrap(commands.removeFromList(listId, mediaId)),
  listGoals: (year: number) => unwrap(commands.listGoals(year)),
  setGoal: (kind: string, year: number, target: number) => unwrap(commands.setGoal(kind, year, target)),
  deleteGoal: (goalId: string) => unwrap(commands.deleteGoal(goalId)),
  keyStatus: (): Promise<KeyStatus[]> => commands.keyStatus(),
  setApiKey: (provider: string, value: string) => unwrap(commands.setApiKey(provider, value)),
  clearApiKey: (provider: string) => unwrap(commands.clearApiKey(provider)),
  exportJson: () => unwrap(commands.exportJson()),
  exportJsonFile: () => unwrap(commands.exportJsonFile()),
  syncInfo: () => unwrap(commands.syncInfo()),
  syncRegenerateToken: () => unwrap(commands.syncRegenerateToken()),
  syncSetPeer: (host: string, port: number, token: string) =>
    unwrap(commands.syncSetPeer(host, port, token)),
  syncClearPeer: () => unwrap(commands.syncClearPeer()),
  syncNow: () => unwrap(commands.syncNow()),
};

export function errorMessage(e: unknown): string {
  if (e instanceof Error) return e.message;
  if (typeof e === "string") return e;
  try {
    return JSON.stringify(e);
  } catch {
    return "Something went wrong.";
  }
}
