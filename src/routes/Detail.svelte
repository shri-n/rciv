<script lang="ts">
  import { push } from "svelte-spa-router";
  import {
    api,
    errorMessage,
    type Card,
    type ChildItem,
    type CollectionLink,
    type Detail,
    type EventInfo,
    type ListSummary,
    type MediaEdit,
    type MediaTag,
    type SeasonProgress,
  } from "$lib/api";
  import {
    eventDetail,
    eventTitle,
    fmtDate,
    fmtNumber,
    fromDateInput,
    kindLabel,
    rewatchLabel,
    statusColor,
    statusLabel,
    tagKindLabel,
    tagKindOrder,
    throughActionLabel,
    toDateInput,
    todayInput,
    trimmed,
  } from "$lib/format";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "$components/Icon.svelte";
  import Poster from "$components/Poster.svelte";
  import ProgressBar from "$components/ProgressBar.svelte";
  import Stars from "$components/Stars.svelte";
  import NoteDialog from "$components/NoteDialog.svelte";
  import OutlineButton from "$components/OutlineButton.svelte";
  import DateField from "$components/DateField.svelte";
  import SearchableSelect from "$components/SearchableSelect.svelte";
  import { detailOrigin } from "$lib/nav.svelte";

  let { params = {} as Record<string, string> } = $props();
  const mediaId = $derived(decodeURIComponent(params.id ?? ""));

  let d = $state<Detail | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let tab = $state<"about" | "journey" | "review" | "children">("about");
  let busy = $state(false);
  let confirmRemove = $state(false);
  let progressBarWidth = $state(0);
  const isAndroid = typeof navigator !== "undefined" && /Android/i.test(navigator.userAgent);
  let actionMenuOpen = $state(false);
  let statusValue = $state("planned");
  let overviewExpanded = $state(false);
  let expandedTagGroups = $state<Record<string, boolean>>({});

  const statusOptions = [
    { value: "planned", label: "Planned" },
    { value: "active", label: "Active" },
    { value: "paused", label: "Paused" },
    { value: "dropped", label: "Dropped" },
    { value: "completed", label: "Finished" },
  ];
  const childKindOptions = ["movie", "tv", "anime", "manga", "book", "game", "comic"].map(
    (k) => ({ value: k, label: kindLabel(k) }),
  );
  let memberOf = $state<CollectionLink[]>([]);
  let memberLoading = $state(false);
  let revealed = $state<Record<string, boolean>>({});
  let initializedFor = "";

  const origin = $derived(detailOrigin());
  const media = $derived(d?.media ?? null);
  const entry = $derived(d?.entry ?? null);
  const progress = $derived(d?.progress ?? null);
  const session = $derived(d?.session ?? null);
  const seasons = $derived(progress?.seasons ?? []);
  const tagGroups = $derived.by(() => {
    if (!media) return [] as { kind: string; label: string; tags: MediaTag[] }[];
    const groups = new Map<string, MediaTag[]>();
    for (const tag of media.tags) {
      if (!tag.name.trim()) continue;
      const list = groups.get(tag.kind) ?? [];
      list.push(tag);
      groups.set(tag.kind, list);
    }
    return [...groups.entries()]
      .map(([kind, tags]) => ({
        kind,
        label: tagKindLabel(kind),
        tags: [...tags].sort((a, b) => a.name.localeCompare(b.name)),
      }))
      .sort((a, b) => tagKindOrder(a.kind) - tagKindOrder(b.kind) || a.label.localeCompare(b.label));
  });
  function openTag(tag: MediaTag) {
    const p = new URLSearchParams();
    p.set("tag", tag.name);
    p.set("tagKind", tag.kind);
    push(`/library?${p.toString()}`);
  }
  const currentSeason = $derived(seasons.find((s) => s.season === progress?.currentSeason) ?? null);
  const quickStep = $derived.by(() => {
    switch (media?.unit) {
      case "pg":
        return 10;
      case "ep":
      case "ch":
      case "h":
        return 1;
      default:
        return 1;
    }
  });
  const quickLabel = $derived.by(() => {
    if (!entry) return "";
    if (!session) return "Start";
    if (session.status === "completed") return `${rewatchLabel(media?.type)} ↻`;
    switch (media?.unit) {
      case "ep":
        return "+1 ep";
      case "pg":
        return "+10 pg";
      case "ch":
        return "+1 ch";
      case "h":
        return "+1 h";
      case "min":
        return "Mark watched";
      default:
        return "+1";
    }
  });
  const heroMeta = $derived.by(() => {
    if (!media) return "";
    const parts: string[] = [kindLabel(media.type)];
    if (media.year) parts.push(String(media.year));
    if (media.type === "collection" && progress?.total != null) {
      parts.push(`${progress.total} item${progress.total === 1 ? "" : "s"}`);
    }
    if (seasons.length > 0) parts.push(`${seasons.length} season${seasons.length === 1 ? "" : "s"}`);
    else if (media.total != null && media.unit && media.unit !== "min") parts.push(`${media.total} ${media.unit}`);
    else if (media.total != null && media.unit === "min") {
      const h = Math.floor(media.total / 60);
      const m = media.total % 60;
      parts.push(h > 0 ? `${h}h ${m}m` : `${m}m`);
    }
    if (media.genres.length > 0) parts.push(media.genres.slice(0, 3).join(", "));
    return parts.join(" · ");
  });
  const progressSummary = $derived.by(() => {
    if (!progress) return "";
    if (seasons.length > 0) {
      const cur = currentSeason;
      const epText = cur
        ? `S${cur.season} · E${Math.min(cur.position + (cur.done ? 0 : 1), cur.total ?? cur.position)} / ${cur.total ?? "?"}`
        : `S${progress.currentSeason ?? 1}`;
      return `${epText} — overall ${progress.watched}/${progress.total ?? "?"}`;
    }
    switch (media?.unit) {
      case "ep":
        return `E ${progress.watched} of ${progress.total ?? "?"}`;
      case "pg":
        return `p ${progress.watched} of ${progress.total ?? "?"}`;
      case "ch":
        return `ch ${progress.watched} of ${progress.total ?? "?"}`;
      case "h":
        return `${progress.watched} of ${progress.total ?? "?"} h`;
      case "min":
        return progress.watched > 0 ? "Watched" : `Not started · ${media?.total ?? "?"} min`;
      default:
        return `${progress.watched} of ${progress.total ?? "?"}`;
    }
  });

  const segmentedSeasons = $derived.by(() => {
    if (seasons.length <= 1 || seasons.length > 12) return false;
    if (progressBarWidth <= 0) return true;
    const segmentWidth = (progressBarWidth - (seasons.length - 1) * 4) / seasons.length;
    return segmentWidth >= 16;
  });

  const progressPrimary = $derived.by(() => {
    if (!progress) return "";
    if (seasons.length > 0) {
      const cur = currentSeason;
      const seasonNum = cur?.season ?? progress.currentSeason ?? 1;
      if (!segmentedSeasons && seasons.length > 1) return `Season ${seasonNum} of ${seasons.length}`;
      if (cur) {
        const ep = Math.min(cur.position + (cur.done ? 0 : 1), cur.total ?? cur.position);
        return cur.total != null
          ? `Season ${cur.season} · ${ep} of ${cur.total}`
          : `Season ${cur.season}`;
      }
      return `Season ${seasonNum}`;
    }
    return progressSummary;
  });

  const progressSecondary = $derived.by(() => {
    if (!progress) return "";
    if (seasons.length > 0) return `${progress.watched} of ${progress.total ?? "?"} overall`;
    return progress.nextLabel ? `Next up: ${progress.nextLabel}` : "";
  });

  const overviewLong = $derived((media?.overview?.length ?? 0) > 280);

  function sourceBadge(source: string): string {
    switch (source) {
      case "tmdb":
        return "TMDB";
      case "anilist":
        return "AniList";
      case "googlebooks":
        return "Google Books";
      case "openlibrary":
        return "Open Library";
      case "rawg":
        return "RAWG";
      case "custom":
        return "Local";
      default:
        return source;
    }
  }

  function toggleTagGroup(kind: string) {
    expandedTagGroups = { ...expandedTagGroups, [kind]: !expandedTagGroups[kind] };
  }

  function sourceNote(source: string): string {
    switch (source) {
      case "tmdb":
        return "Metadata from TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB.";
      case "anilist":
        return "Metadata from AniList.";
      case "googlebooks":
        return "Metadata from Google Books.";
      case "openlibrary":
        return "Metadata from Open Library.";
      case "rawg":
        return "Game data from RAWG.";
      case "custom":
        return "Manually added — stored locally.";
      default:
        return `Source: ${source}`;
    }
  }

  async function reload() {
    try {
      d = await api.detail(mediaId);
      error = null;
    } catch (e) {
      error = errorMessage(e);
    }
  }

  $effect(() => {
    const id = mediaId;
    let cancelled = false;
    loading = true;
    error = null;
    api
      .detail(id)
      .then((res) => {
        if (cancelled) return;
        d = res;
        if (initializedFor !== id) {
          initializedFor = id;
          tab = "about";
          overviewExpanded = false;
          expandedTagGroups = {};
        }
      })
      .catch((e) => {
        if (cancelled) return;
        error = errorMessage(e);
      })
      .finally(() => {
        if (!cancelled) loading = false;
      });
    return () => {
      cancelled = true;
    };
  });

  // --- review editor state --------------------------------------------------
  let rating = $state<number | null>(null);
  let reviewText = $state("");
  let spoiler = $state(false);
  let reviewSyncedFor = "";

  $effect(() => {
    const sid = session?.id ?? "";
    if (sid !== reviewSyncedFor) {
      reviewSyncedFor = sid;
      rating = session?.rating ?? null;
      reviewText = session?.review ?? "";
      spoiler = session?.spoiler ?? false;
    }
  });

  async function saveReview() {
    if (!session || busy) return;
    busy = true;
    try {
      await api.saveReview(session.id, rating, reviewText.trim() || null, spoiler);
      toast("Review saved", "success");
      await reload();
    } catch (e) {
      toastError(e);
    } finally {
      busy = false;
    }
  }

  // --- status / library actions --------------------------------------------
  $effect(() => {
    statusValue = entry?.status ?? "planned";
  });

  function chooseStatus(choice: { value: string }) {
    const next = choice.value;
    if (!entry || next === entry.status) return;
    if (next === "active" && (!session || session.status === "completed")) {
      statusValue = entry.status;
      openStart(session?.status === "completed");
    } else if (next === "completed") {
      statusValue = entry.status;
      openComplete();
    } else {
      void setStatus(next);
    }
  }

  function toggleActionMenu(e: MouseEvent) {
    e.stopPropagation();
    actionMenuOpen = !actionMenuOpen;
  }

  function pickAction(action: () => void) {
    actionMenuOpen = false;
    action();
  }

  async function setStatus(status: string, at: number | null = null) {
    if (busy) return;
    busy = true;
    try {
      await api.setStatus(mediaId, status, at);
      await reload();
    } catch (e) {
      toastError(e);
    } finally {
      busy = false;
    }
  }

  // Start dialog: pick the day a run (or rewatch) actually began.
  let startOpen = $state(false);
  let startDate = $state(todayInput());
  let startBusy = $state(false);
  let startRewatch = $state(false);

  function openStart(rewatch = false) {
    if (busy) return;
    startRewatch = rewatch;
    startDate = todayInput();
    startOpen = true;
  }

  async function saveStart() {
    if (startBusy) return;
    const at = fromDateInput(startDate);
    if (at == null) {
      toast("Choose a valid date.", "error");
      return;
    }
    startBusy = true;
    try {
      if (startRewatch) {
        await api.startRewatch(mediaId, at);
        toast("New run started", "success");
      } else {
        await api.setStatus(mediaId, "active", at);
      }
      startOpen = false;
      await reload();
      if (startRewatch) tab = "journey";
    } catch (e) {
      toastError(e);
      await reload();
    } finally {
      startBusy = false;
    }
  }

  // Completion dialog: lets you pick the day you actually watched/read it.
  let completeOpen = $state(false);
  let completeDate = $state(todayInput());
  let completeBusy = $state(false);

  function openComplete() {
    if (!entry || busy) return;
    completeDate = todayInput();
    completeOpen = true;
  }

  async function saveComplete() {
    if (!entry || completeBusy) return;
    const at = fromDateInput(completeDate);
    if (at == null) {
      toast("Choose a valid date.", "error");
      return;
    }
    completeBusy = true;
    try {
      await api.setStatus(mediaId, "completed", at);
      completeOpen = false;
      await reload();
    } catch (e) {
      toastError(e);
      await reload();
    } finally {
      completeBusy = false;
    }
  }

  async function addToLibrary() {
    if (busy) return;
    busy = true;
    try {
      await api.addMedia(mediaId);
      toast("Added to your library", "success");
      await reload();
      tab = "journey";
    } catch (e) {
      toastError(e);
    } finally {
      busy = false;
    }
  }

  async function toggleFavorite() {
    if (!entry || busy) return;
    busy = true;
    try {
      await api.setFavorite(mediaId, !entry.favorite);
      await reload();
    } catch (e) {
      toastError(e);
    } finally {
      busy = false;
    }
  }

  async function askRemove() {
    confirmRemove = true;
    memberLoading = true;
    memberOf = [];
    try {
      const all = await api.listCollections(mediaId);
      memberOf = all.filter((l) => l.contains);
    } catch {
      memberOf = [];
    } finally {
      memberLoading = false;
    }
  }

  async function removeFromLibrary() {
    if (busy) return;
    busy = true;
    try {
      await api.deleteEntry(mediaId);
      toast("Removed from library", "success");
      push(origin.path);
    } catch (e) {
      toastError(e);
    } finally {
      busy = false;
    }
  }

  function rewatch() {
    openStart(true);
  }

  // --- progress actions -----------------------------------------------------
  async function doQuickLog() {
    if (!entry || busy) return;
    if (!session) {
      openStart();
      return;
    }
    if (session.status === "completed") {
      await rewatch();
      return;
    }
    if (media?.unit === "min") {
      openComplete();
      return;
    }
    busy = true;
    try {
      await api.logProgress(session.id, session.position + quickStep, session.positionSeason, null, null);
      await reload();
    } catch (e) {
      toastError(e);
      await reload();
    } finally {
      busy = false;
    }
  }

  async function finishSeason(s: SeasonProgress) {
    if (!session || busy) return;
    busy = true;
    try {
      const total = s.total && s.total > 0 ? s.total : s.position + 1;
      await api.logProgress(session.id, total, s.season, null, null);
      await reload();
    } catch (e) {
      toastError(e);
      await reload();
    } finally {
      busy = false;
    }
  }

  // "Watched through..." dialog
  let throughOpen = $state(false);
  let tSeason = $state(1);
  let tValue = $state(1);
  let tDate = $state(todayInput());
  let tBusy = $state(false);

  function openThrough(season?: number, value?: number) {
    if (!session) return;
    tDate = todayInput();
    if (seasons.length > 0) {
      tSeason = season ?? currentSeason?.season ?? seasons[0].season;
      const target = seasons.find((s) => s.season === tSeason);
      tValue = value ?? (target ? Math.min(target.position + 1, target.total ?? target.position + 1) : 1);
      if (tValue < 1) tValue = 1;
    } else {
      tValue = value ?? session.position + 1;
    }
    throughOpen = true;
  }

  const throughSeasonInfo = $derived(seasons.find((s) => s.season === tSeason) ?? null);

  async function saveThrough() {
    if (!session || tBusy) return;
    if (!Number.isFinite(tValue) || tValue < 0) {
      toast("Enter a valid number.", "error");
      return;
    }
    const at = fromDateInput(tDate);
    if (at == null) {
      toast("Choose a valid date.", "error");
      return;
    }
    tBusy = true;
    try {
      await api.logProgress(session.id, Math.floor(tValue), seasons.length > 0 ? tSeason : null, null, at);
      throughOpen = false;
      await reload();
    } catch (e) {
      toastError(e);
      await reload();
    } finally {
      tBusy = false;
    }
  }

  // Edit a single timeline event's date.
  let eventDateOpen = $state(false);
  let eventDateId = $state("");
  let eventDateValue = $state(todayInput());
  let eventDateTitle = $state("");
  let eventDateBusy = $state(false);

  function openEventDate(ev: EventInfo) {
    eventDateId = ev.id;
    eventDateValue = toDateInput(ev.at);
    eventDateTitle = `${eventTitle({ type: ev.type })}${ev.mediaTitle ? ` · ${ev.mediaTitle}` : ""}`;
    eventDateOpen = true;
  }

  async function saveEventDate() {
    if (!eventDateId || eventDateBusy) return;
    const at = fromDateInput(eventDateValue);
    if (at == null) {
      toast("Choose a valid date.", "error");
      return;
    }
    eventDateBusy = true;
    try {
      await api.updateEventAt(eventDateId, at);
      eventDateOpen = false;
      toast("Date updated", "success");
      await reload();
    } catch (e) {
      toastError(e);
      await reload();
    } finally {
      eventDateBusy = false;
    }
  }

  // Edit/delete progress events from the timeline.
  let progressEditOpen = $state(false);
  let progressEditId = $state("");
  let progressEditValue = $state(0);
  let progressEditDate = $state(todayInput());
  let progressEditTitle = $state("");
  let progressEditLabel = $state("Progress");
  let progressEditBusy = $state(false);
  let eventDeleteBusy = $state<string | null>(null);
  let eventConfirmId = $state<string | null>(null);

  let noteEditOpen = $state(false);
  let noteEditId = $state("");
  let noteEditText = $state("");
  let noteEditDate = $state(todayInput());
  let noteEditBusy = $state(false);

  function openNoteEdit(ev: EventInfo) {
    noteEditId = ev.id;
    noteEditText = ev.note ?? "";
    noteEditDate = toDateInput(ev.at);
    noteEditOpen = true;
  }

  async function saveNoteEdit() {
    if (!noteEditId || noteEditBusy) return;
    const text = noteEditText.trim();
    if (!text) {
      toast("The note is empty.", "error");
      return;
    }
    const at = fromDateInput(noteEditDate);
    if (at == null) {
      toast("Choose a valid date.", "error");
      return;
    }
    noteEditBusy = true;
    try {
      await api.updateNoteEvent(noteEditId, text, at);
      noteEditOpen = false;
      toast("Note updated", "success");
      await reload();
    } catch (e) {
      toastError(e);
      await reload();
    } finally {
      noteEditBusy = false;
    }
  }

  function openProgressEdit(ev: EventInfo) {
    progressEditId = ev.id;
    progressEditValue = ev.value ?? 0;
    progressEditDate = toDateInput(ev.at);
    progressEditTitle = eventTitle({ type: ev.type });
    progressEditLabel = ev.season != null
      ? `Season ${ev.season} progress${ev.unit ? ` (${ev.unit})` : ""}`
      : `Progress${ev.unit ? ` (${ev.unit})` : ""}`;
    progressEditOpen = true;
  }

  async function saveProgressEdit() {
    if (!progressEditId || progressEditBusy) return;
    if (!Number.isFinite(progressEditValue) || progressEditValue < 0) {
      toast("Enter a valid progress value.", "error");
      return;
    }
    const at = fromDateInput(progressEditDate);
    if (at == null) {
      toast("Choose a valid date.", "error");
      return;
    }
    progressEditBusy = true;
    try {
      await api.updateProgressEvent(progressEditId, Math.floor(progressEditValue), at);
      progressEditOpen = false;
      toast("Progress updated", "success");
      await reload();
    } catch (e) {
      toastError(e);
      await reload();
    } finally {
      progressEditBusy = false;
    }
  }

  async function removeEvent(ev: EventInfo) {
    if (eventDeleteBusy) return;
    eventDeleteBusy = ev.id;
    try {
      await api.deleteEvent(ev.id);
      eventConfirmId = null;
      toast("Event deleted", "success");
      await reload();
    } catch (e) {
      toastError(e);
      await reload();
    } finally {
      eventDeleteBusy = null;
    }
  }

  // --- edit metadata ---------------------------------------------------------
  let editOpen = $state(false);
  let editBusy = $state(false);
  let resetBusy = $state(false);
  let refreshBusy = $state(false);
  let eTitle = $state("");
  let eYear = $state("");
  let eTotal = $state("");
  let eUnit = $state("");
  let eCover = $state("");
  let eGenres = $state("");
  let eOverview = $state("");

  function openEdit() {
    if (!media) return;
    eTitle = media.title;
    eYear = media.year != null ? String(media.year) : "";
    eTotal = media.total != null ? String(media.total) : "";
    eUnit = media.unit ?? "";
    eCover = media.cover ?? "";
    eGenres = media.genres.join(", ");
    eOverview = media.overview ?? "";
    editOpen = true;
  }

  async function saveEdit() {
    if (!media || editBusy) return;
    const title = eTitle.trim();
    if (!title) {
      toast("Title cannot be empty.", "error");
      return;
    }
    let year: number | null = null;
    if (eYear.trim() !== "") {
      year = Number(eYear);
      if (!Number.isInteger(year) || year < 0 || year > 9999) {
        toast("Year must be a whole number between 0 and 9999.", "error");
        return;
      }
    }
    let total: number | null = null;
    if (eTotal.trim() !== "") {
      total = Number(eTotal);
      if (!Number.isInteger(total) || total <= 0) {
        toast("Total must be a positive whole number.", "error");
        return;
      }
    }
    const cover = eCover.trim() || null;
    if (cover && !/^https?:\/\//i.test(cover)) {
      toast("Cover URL must start with http:// or https://.", "error");
      return;
    }
    const edit: MediaEdit = {
      title,
      year,
      cover,
      total,
      unit: eUnit.trim() || null,
      overview: eOverview.trim() || null,
      genres: eGenres
        .split(",")
        .map((g) => g.trim())
        .filter(Boolean),
    };
    editBusy = true;
    try {
      await api.editMedia(mediaId, edit);
      editOpen = false;
      toast("Details updated", "success");
      await reload();
    } catch (e) {
      toastError(e);
    } finally {
      editBusy = false;
    }
  }

  async function refreshMetadata() {
    if (!media || refreshBusy) return;
    refreshBusy = true;
    try {
      await api.refreshMediaMetadata(mediaId);
      editOpen = false;
      toast("Metadata refreshed", "success");
      await reload();
    } catch (e) {
      toastError(e);
    } finally {
      refreshBusy = false;
    }
  }

  async function resetMetadata() {
    if (!media || resetBusy) return;
    resetBusy = true;
    try {
      await api.resetMediaMetadata(mediaId);
      editOpen = false;
      toast("Imported data restored", "success");
      await reload();
    } catch (e) {
      toastError(e);
    } finally {
      resetBusy = false;
    }
  }

  type PickerChoice = { value: string; label: string; created?: boolean; text?: string };

  // --- collections & children ------------------------------------------------
  let collectionsOpen = $state(false);
  let collectionLinks = $state<CollectionLink[]>([]);
  let collectionSelect = $state("");
  let collectionBusy = $state<string | null>(null);
  let newCollectionBusy = $state(false);

  const collectionOptions = $derived(
    collectionLinks.map((link) => ({
      value: link.id,
      label: link.name,
      hint: link.contains ? "Added" : `${link.done}/${link.total}`,
    })),
  );
  const attachedCollections = $derived(collectionLinks.filter((link) => link.contains));

  let libraryCards = $state<Card[]>([]);
  let cardsLoadedFor = "";

  let addChildId = $state("");
  let newChildTitle = $state("");
  let newChildKind = $state("movie");
  let childBusy = $state(false);
  let addCollectionItemOpen = $state(false);
  let newSeasonNumber = $state("");
  let newSeasonTitle = $state("");
  let newSeasonEpisodes = $state("");
  let seasonBusy = $state(false);
  let addSeasonOpen = $state(false);
  let removingChildId = $state<string | null>(null);
  let dragChildId = $state<string | null>(null);
  let dragOverChildId = $state<string | null>(null);
  let reorderBusy = $state(false);

  const isCollection = $derived(media?.type === "collection");
  const canAddSeasons = $derived(
    !!entry && !!media && (media.type === "tv" || media.type === "anime" || seasons.length > 0),
  );
  const showChildrenTab = $derived(
    !!entry &&
      !!d &&
      (d.children.length > 0 ||
        isCollection ||
        media?.type === "tv" ||
        media?.type === "anime" ||
        seasons.length > 0),
  );
  const availableChildren = $derived(
    libraryCards
      .filter(
        (c) => c.id !== mediaId && c.type !== "season" && !(d?.children ?? []).some((ch) => ch.id === c.id),
      )
      .map((c) => ({
        value: c.id,
        label: c.title,
        hint: kindLabel(c.type),
      })),
  );

  async function loadLibraryCards() {
    try {
      libraryCards = await api.library({
        kind: null,
        status: null,
        favorite: null,
        q: null,
        sort: "title",
        list: null,
        collectionId: null,
        tag: null,
        metaTag: null,
        metaTagKind: null,
      });
    } catch {
      // the picker simply stays empty; the detail view still works
    }
  }

  $effect(() => {
    // fetch the library choices once per media when a manager that needs them is visible
    const id = mediaId;
    if (!d || !entry) return;
    if (cardsLoadedFor === id) return;
    if (isCollection || tab === "children") {
      cardsLoadedFor = id;
      void loadLibraryCards();
    }
  });

  async function loadCollectionLinks() {
    try {
      collectionLinks = await api.listCollections(mediaId);
    } catch (e) {
      toastError(e);
    }
  }

  async function toggleCollections() {
    collectionsOpen = !collectionsOpen;
    listsOpen = false;
    tagsOpen = false;
    collectionSelect = "";
    if (collectionsOpen) await loadCollectionLinks();
  }

  async function toggleCollection(link: CollectionLink) {
    if (collectionBusy) return;
    collectionBusy = link.id;
    try {
      if (link.contains) {
        await api.unlinkChild(link.id, mediaId, "collection");
        toast(`Removed from “${link.name}”`, "success");
      } else {
        await api.linkChild(link.id, mediaId, "collection", null, null);
        toast(`Added to “${link.name}”`, "success");
      }
      await loadCollectionLinks();
      await reload();
    } catch (e) {
      toastError(e);
    } finally {
      collectionBusy = null;
    }
  }

  async function handleCollectionChoice(choice: PickerChoice) {
    collectionSelect = "";
    if (choice.created) {
      const name = (choice.text ?? "").split(/\s+/).filter(Boolean).join(" ");
      if (name) await createCollection(name);
      return;
    }
    const link = collectionLinks.find((l) => l.id === choice.value);
    if (!link || link.contains) return;
    await toggleCollection(link);
  }

  async function createCollection(name: string) {
    const trimmedName = name.trim();
    if (!trimmedName || newCollectionBusy) return;
    newCollectionBusy = true;
    try {
      const cid = await api.createCollectionWithChild(trimmedName, mediaId);
      collectionSelect = "";
      collectionsOpen = false;
      toast(`Added to new collection “${trimmedName}”`, "success");
      push(`/media/${encodeURIComponent(cid)}`);
    } catch (e) {
      toastError(e);
    } finally {
      newCollectionBusy = false;
    }
  }

  function openAddCollectionItem() {
    addChildId = "";
    newChildTitle = "";
    newChildKind = "movie";
    addCollectionItemOpen = true;
    if (cardsLoadedFor !== mediaId) {
      cardsLoadedFor = mediaId;
      void loadLibraryCards();
    }
  }

  async function addExistingChild() {
    if (!addChildId || childBusy || !media) return;
    childBusy = true;
    try {
      await api.linkChild(mediaId, addChildId, "collection", null, null);
      addChildId = "";
      addCollectionItemOpen = false;
      await reload();
      toast("Added to collection", "success");
    } catch (e) {
      toastError(e);
    } finally {
      childBusy = false;
    }
  }

  async function createNewChild() {
    const title = newChildTitle.trim();
    if (!title || childBusy || !media) return;
    childBusy = true;
    try {
      await api.createCollectionChild(mediaId, {
        title,
        type: newChildKind,
        year: null,
        total: null,
        unit: null,
        cover: null,
        overview: null,
        genres: [],
      });
      newChildTitle = "";
      addCollectionItemOpen = false;
      await reload();
      cardsLoadedFor = "";
      toast("Created and added to collection", "success");
    } catch (e) {
      toastError(e);
    } finally {
      childBusy = false;
    }
  }

  function openAddSeason() {
    newSeasonNumber = "";
    newSeasonTitle = "";
    newSeasonEpisodes = "";
    addSeasonOpen = true;
  }

  async function addCustomSeason() {
    if (seasonBusy || !media) return;
    let seasonNumber: number | null = null;
    if (newSeasonNumber.trim() !== "") {
      seasonNumber = Number(newSeasonNumber);
      if (!Number.isInteger(seasonNumber) || seasonNumber < 1 || seasonNumber > 1000) {
        toast("Season number must be a whole number between 1 and 1000.", "error");
        return;
      }
    }
    let episodes: number | null = null;
    if (newSeasonEpisodes.trim() !== "") {
      episodes = Number(newSeasonEpisodes);
      if (!Number.isInteger(episodes) || episodes <= 0) {
        toast("Episodes must be a positive whole number.", "error");
        return;
      }
    }
    seasonBusy = true;
    try {
      await api.addSeason(
        mediaId,
        seasonNumber,
        newSeasonTitle.trim() || null,
        episodes,
        null,
        null,
      );
      newSeasonNumber = "";
      newSeasonTitle = "";
      newSeasonEpisodes = "";
      addSeasonOpen = false;
      await reload();
      toast("Season added", "success");
    } catch (e) {
      toastError(e);
    } finally {
      seasonBusy = false;
    }
  }

  async function removeChild(c: ChildItem) {
    if (removingChildId || !media) return;
    removingChildId = c.id;
    try {
      await api.unlinkChild(mediaId, c.id, c.type === "season" ? "structure" : "collection");
      await reload();
      if (c.type !== "season") void loadLibraryCards();
      toast(c.type === "season" ? "Season removed" : "Removed from collection", "success");
    } catch (e) {
      toastError(e);
    } finally {
      removingChildId = null;
    }
  }

  function childCardClass(c: ChildItem): string {
    let cls = "child-card";
    if (c.done) cls += " dimmed";
    if (isCollection && entry) cls += " reorderable";
    if (dragChildId === c.id) cls += " dragging";
    if (dragOverChildId === c.id) cls += " drag-over";
    return cls;
  }

  function startChildDrag(e: DragEvent, id: string) {
    if (!isCollection || !entry || reorderBusy) {
      e.preventDefault();
      return;
    }
    dragChildId = id;
    dragOverChildId = null;
    if (e.dataTransfer) {
      e.dataTransfer.effectAllowed = "move";
      e.dataTransfer.setData("text/plain", id);
    }
  }

  function overChild(e: DragEvent, id: string) {
    if (!dragChildId || dragChildId === id || reorderBusy) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
    dragOverChildId = id;
  }

  function leaveChild(id: string) {
    if (dragOverChildId === id) dragOverChildId = null;
  }

  async function dropChild(e: DragEvent, targetId: string) {
    e.preventDefault();
    const sourceId = dragChildId;
    dragChildId = null;
    dragOverChildId = null;
    if (!sourceId || sourceId === targetId || reorderBusy) return;
    await moveChild(sourceId, targetId);
  }

  function endChildDrag() {
    dragChildId = null;
    dragOverChildId = null;
  }

  async function moveChild(sourceId: string, targetId: string) {
    if (!d || reorderBusy) return;
    const current = d.children;
    const ids = current.map((c) => c.id);
    const from = ids.indexOf(sourceId);
    const to = ids.indexOf(targetId);
    if (from < 0 || to < 0 || from === to) return;
    const nextIds = [...ids];
    const [moved] = nextIds.splice(from, 1);
    nextIds.splice(to, 0, moved);
    const byId = new Map(current.map((c) => [c.id, c]));
    d = { ...d, children: nextIds.map((id) => byId.get(id)!).filter(Boolean) };
    reorderBusy = true;
    try {
      await api.reorderCollection(mediaId, nextIds);
      await reload();
    } catch (e) {
      toastError(e);
      await reload();
    } finally {
      reorderBusy = false;
    }
  }

  // --- notes ----------------------------------------------------------------
  let noteOpen = $state(false);
  let noteBusy = $state(false);

  function openNote() {
    if (!session) {
      toast("Start this title before adding notes.", "info");
      return;
    }
    noteOpen = true;
  }

  async function saveNote(text: string) {
    if (!session) return;
    noteBusy = true;
    try {
      await api.addNote(session.id, text, null);
      noteOpen = false;
      toast("Note saved", "success");
      await reload();
    } catch (e) {
      toastError(e);
    } finally {
      noteBusy = false;
    }
  }

  // --- personal tags --------------------------------------------------------
  let tagsOpen = $state(false);
  let tagSelect = $state("");
  let tagBusy = $state(false);
  let allPersonalTags = $state<string[]>([]);

  const personalTagOptions = $derived.by(() => {
    const current = new Set((d?.personalTags ?? []).map((t) => t.toLowerCase()));
    const byKey = new Map<string, string>();
    for (const t of allPersonalTags) byKey.set(t.toLowerCase(), t);
    for (const t of d?.personalTags ?? []) {
      if (!byKey.has(t.toLowerCase())) byKey.set(t.toLowerCase(), t);
    }
    return [...byKey.values()]
      .sort((a, b) => a.localeCompare(b))
      .map((t) => ({
        value: t,
        label: t,
        hint: current.has(t.toLowerCase()) ? "Added" : undefined,
      }));
  });

  async function loadPersonalTags() {
    try {
      allPersonalTags = await api.listPersonalTags();
    } catch {
      // the picker still works with tags already on this media
    }
  }

  function toggleTags() {
    tagsOpen = !tagsOpen;
    listsOpen = false;
    collectionsOpen = false;
    tagSelect = "";
    if (tagsOpen) void loadPersonalTags();
  }

  function openPersonalTag(name: string) {
    const p = new URLSearchParams();
    p.set("personalTag", name);
    push(`/library?${p.toString()}`);
  }

  async function savePersonalTags(next: string[]) {
    if (!entry || tagBusy) return;
    tagBusy = true;
    try {
      const saved = await api.setEntryTags(mediaId, next);
      if (d) d = { ...d, personalTags: saved };
      await loadPersonalTags();
    } catch (e) {
      toastError(e);
    } finally {
      tagBusy = false;
    }
  }

  async function handleTagChoice(choice: PickerChoice) {
    tagSelect = "";
    if (!d) return;
    const name = (choice.created ? (choice.text ?? "") : choice.value)
      .split(/\s+/)
      .filter(Boolean)
      .join(" ");
    if (!name) return;
    if (d.personalTags.some((t) => t.toLowerCase() === name.toLowerCase())) return;
    await savePersonalTags([...d.personalTags, name]);
  }

  async function removePersonalTag(name: string) {
    if (!d) return;
    await savePersonalTags(d.personalTags.filter((t) => t !== name));
  }

  // --- lists ----------------------------------------------------------------
  let listsOpen = $state(false);
  let allLists = $state<ListSummary[]>([]);
  let addingList = $state<string | null>(null);

  async function toggleLists() {
    listsOpen = !listsOpen;
    collectionsOpen = false;
    tagsOpen = false;
    if (listsOpen) {
      try {
        allLists = await api.lists();
      } catch (e) {
        toastError(e);
      }
    }
  }

  async function addToList(listId: string) {
    if (addingList) return;
    addingList = listId;
    try {
      await api.addToList(listId, mediaId);
      toast("Added to list", "success");
      listsOpen = false;
    } catch (e) {
      toastError(e);
    } finally {
      addingList = null;
    }
  }

  function eventLabel(ev: EventInfo): string {
    return eventTitle({ type: ev.type });
  }
  function eventTarget(ev: EventInfo): string {
    return eventDetail({ type: ev.type, value: ev.value, season: ev.season, unit: ev.unit });
  }

  function openChild(c: ChildItem) {
    if (c.inLibrary) {
      push(`/media/${encodeURIComponent(c.id)}`);
    } else if (session && c.type === "season" && c.season != null) {
      openThrough(c.season, Math.min(c.position + 1, c.total ?? c.position + 1));
    }
  }

  const lastActivity = $derived(
    d && d.events.length > 0 ? d.events[d.events.length - 1].at : null,
  );
  const canRewatch = $derived(
    !!entry && !!session && (session.status === "completed" || session.status === "dropped"),
  );
  const throughLabel = $derived(throughActionLabel(media?.type));
</script>

<svelte:window
  onclick={() => (actionMenuOpen = false)}
  onkeydown={(e: KeyboardEvent) => {
    if (e.key === "Escape") actionMenuOpen = false;
  }}
/>

{#if loading && !d}
  <div class="muted text-center py-10">Loading…</div>
{:else if error && !d}
  <div class="panel p-6 text-center">
    <p class="text-[var(--danger)] mb-3">{error}</p>
    <button class="btn-amber" onclick={() => push(origin.path)}>Back to {origin.label.toLowerCase()}</button>
  </div>
{:else if d && media}
  <div class="fade-up">
    <button type="button" class="crumb" onclick={() => push(origin.path)}>
      <Icon name="arrow-left" size={15} /> {origin.label} <span class="crumb-sep">›</span> <span class="crumb-cur">{media.title}</span>
    </button>

    <div class="hero">
      <div class="hero-poster-wrap">
        <Poster cover={media.cover} title={media.title} type={media.type} class="w-full aspect-[2/3] rounded-2xl shadow-[0_18px_40px_rgba(0,0,0,0.35)]" />
      </div>
      <div class="hero-info">
        <div class="hero-title-row">
          <h1 class="hero-title">{media.title}</h1>
          {#if session?.rating != null}
            <div class="rating-pill" title={`${fmtNumber(session.rating)} / 5`}>
              <Stars value={session.rating} size="0.9rem" label={false} />
              <span>{fmtNumber(session.rating)}</span>
            </div>
          {/if}
        </div>
        <div class="hero-meta">{heroMeta}</div>

        <div class={isAndroid ? "hero-actions android" : "hero-actions"}>
          {#if entry}
            <div class="status-wrap">
              <SearchableSelect
                bind:value={statusValue}
                options={statusOptions}
                ariaLabel="Status"
                onchoose={chooseStatus}
              />
            </div>
            {#if isAndroid}
              <OutlineButton
                size="md"
                class="android-fav"
                variant={entry.favorite ? "accent" : "default"}
                onclick={toggleFavorite}
                disabled={busy}
              >
                <Icon name="heart" size={15} /> {entry.favorite ? "Favorited" : "Favorite"}
              </OutlineButton>
              <div class="hero-more-wrap">
                <button
                  type="button"
                  class="hero-more"
                  aria-label="More actions"
                  aria-haspopup="menu"
                  aria-expanded={actionMenuOpen}
                  onclick={toggleActionMenu}
                >
                  ⋯
                </button>
                {#if actionMenuOpen}
                  <div class="hero-menu" role="menu">
                    <button type="button" role="menuitem" class="hero-menu-item" onclick={() => pickAction(toggleLists)}>
                      <Icon name="plus" size={15} /> List
                    </button>
                    {#if media.type !== "collection"}
                      <button type="button" role="menuitem" class="hero-menu-item" onclick={() => pickAction(toggleCollections)}>
                        <Icon name="lists" size={15} /> Collection
                      </button>
                    {/if}
                    <button type="button" role="menuitem" class="hero-menu-item" onclick={() => pickAction(toggleTags)}>
                      <Icon name="bookmark" size={15} /> Tags
                    </button>
                    {#if canAddSeasons}
                      <button type="button" role="menuitem" class="hero-menu-item" onclick={() => pickAction(openAddSeason)}>
                        <Icon name="plus" size={15} /> Add season
                      </button>
                    {/if}
                    <button type="button" role="menuitem" class="hero-menu-item" onclick={() => pickAction(openEdit)}>
                      <Icon name="note" size={15} /> Edit
                    </button>
                  </div>
                {/if}
              </div>
            {:else}
              <OutlineButton size="md" onclick={toggleLists} title="Add to a list">
                <Icon name="plus" size={15} /> List
              </OutlineButton>
              {#if media.type !== "collection"}
                <OutlineButton size="md" onclick={toggleCollections} title="Add to a collection">
                  <Icon name="lists" size={15} /> Collection
                </OutlineButton>
              {/if}
              <OutlineButton size="md" onclick={toggleTags} title="Add or remove personal tags">
                <Icon name="bookmark" size={15} /> Tags
              </OutlineButton>
              {#if canAddSeasons}
                <OutlineButton size="md" onclick={openAddSeason} title="Add a local season">
                  <Icon name="plus" size={15} /> Add season
                </OutlineButton>
              {/if}
              <OutlineButton size="md" onclick={openEdit} title="Edit title, poster and other details">
                <Icon name="note" size={15} /> Edit
              </OutlineButton>
              <OutlineButton
                size="md"
                variant={entry.favorite ? "accent" : "default"}
                onclick={toggleFavorite}
                disabled={busy}
              >
                <Icon name="heart" size={15} /> {entry.favorite ? "Favorited" : "Favorite"}
              </OutlineButton>
            {/if}
          {:else}
            <button type="button" class="btn-amber" onclick={addToLibrary} disabled={busy}>
              <Icon name="plus" size={17} /> {busy ? "Adding…" : "Add to library"}
            </button>
            {#if isAndroid}
              <div class="hero-more-wrap">
                <button
                  type="button"
                  class="hero-more"
                  aria-label="More actions"
                  aria-haspopup="menu"
                  aria-expanded={actionMenuOpen}
                  onclick={toggleActionMenu}
                >
                  ⋯
                </button>
                {#if actionMenuOpen}
                  <div class="hero-menu" role="menu">
                    <button type="button" role="menuitem" class="hero-menu-item" onclick={() => pickAction(openEdit)}>
                      <Icon name="note" size={15} /> Edit
                    </button>
                  </div>
                {/if}
              </div>
            {:else}
              <OutlineButton size="md" onclick={openEdit} title="Edit title, poster and other details">
                <Icon name="note" size={15} /> Edit
              </OutlineButton>
            {/if}
          {/if}
        </div>

        {#if entry && progress && !(media.type === "collection" && (progress.total ?? 0) === 0)}
          <section class="progress-panel panel">
            <div class="progress-head">
              <span class="progress-current">{progressPrimary}</span>
              {#if progressSecondary}
                <span class="progress-overall">{progressSecondary}</span>
              {/if}
            </div>
            <div class="progress-bar-wrap" bind:clientWidth={progressBarWidth}>
              {#if segmentedSeasons}
                <div class="seg-bar" aria-hidden="true">
                  {#each seasons as s (s.season)}
                    <div class={s.current ? "seg current" : "seg"} style:flex-grow={s.total && s.total > 0 ? s.total : 1}>
                      <div
                        class={s.current ? "seg-fill current" : "seg-fill"}
                        style:width={`${s.total && s.total > 0 ? Math.min(100, (s.watched / s.total) * 100) : 0}%`}
                      ></div>
                    </div>
                  {/each}
                </div>
              {:else}
                <ProgressBar percent={progress.percent} height={7} />
              {/if}
            </div>

            {#if media.type !== "collection"}
              <div class="progress-actions">
                {#if !session}
                  <button type="button" class="btn-amber" onclick={doQuickLog} disabled={busy}>{quickLabel || "Start"}</button>
                  <button type="button" class="btn-ghost" onclick={openComplete} disabled={busy}>Mark finished</button>
                {:else if session.status === "completed"}
                  <button type="button" class="btn-ghost" onclick={openNote}><Icon name="note" size={14} /> Note</button>
                  {#if canRewatch}
                    <button type="button" class="btn-amber" onclick={rewatch} disabled={busy}>↻ {rewatchLabel(media.type)}</button>
                  {/if}
                {:else}
                  <button type="button" class="btn-amber" onclick={doQuickLog} disabled={busy}>{quickLabel}</button>
                  <button type="button" class="btn-ghost" onclick={() => openThrough()} disabled={busy}>{throughLabel}</button>
                  <button type="button" class="btn-ghost" onclick={openNote} disabled={busy}><Icon name="note" size={14} /> Note</button>
                  {#if seasons.length > 0 && currentSeason && currentSeason.total}
                    <button type="button" class="btn-ghost" onclick={() => finishSeason(currentSeason)} disabled={busy}>
                      Finish season {currentSeason.season}
                    </button>
                  {/if}
                {/if}
              </div>
            {/if}
          </section>
        {/if}
      </div>
    </div>

    {#if entry}
      <div class="tabs">
        <button type="button" class={tab === "about" ? "tab-pill active" : "tab-pill"} onclick={() => (tab = "about")}>About</button>
        <button type="button" class={tab === "journey" ? "tab-pill active" : "tab-pill"} onclick={() => (tab = "journey")}>My journey</button>
        <button type="button" class={tab === "review" ? "tab-pill active" : "tab-pill"} onclick={() => (tab = "review")}>
          Review{d.reviews.length > 0 ? ` (${d.reviews.length})` : ""}
        </button>
        {#if showChildrenTab}
          <button type="button" class={tab === "children" ? "tab-pill active" : "tab-pill"} onclick={() => (tab = "children")}>
            {media.type === "tv" ? "Seasons" : "Children"}
          </button>
        {/if}
      </div>
    {/if}

    {#if tab === "about" || !entry}
      <div class="about-grid fade-up">
        <div class="panel about-main">
          <h2 class="panel-title">About</h2>
          {#if entry}
            <div class="stat-tiles">
              <div class="stat-tile">
                <span class="stat-icon"><Icon name="calendar" size={15} /></span>
                <span class="stat-copy">
                  <span class="fact-label">Added</span>
                  <span class="fact-value">{fmtDate(entry.addedAt)}</span>
                </span>
              </div>
              <div class="stat-tile">
                <span class="stat-icon"><span class="status-dot" style:background={statusColor(entry.status)}></span></span>
                <span class="stat-copy">
                  <span class="fact-label">Status</span>
                  <span class="fact-value">{statusLabel(entry.status)}</span>
                </span>
              </div>
              {#if media.externalRating != null}
                <div class="stat-tile">
                  <span class="stat-icon stat-star">★</span>
                  <span class="stat-copy">
                    <span class="fact-label">Community score</span>
                    <span class="fact-value">{fmtNumber(media.externalRating)}</span>
                  </span>
                </div>
              {/if}
            </div>
          {/if}
          {#if media.overview}
            <div class={overviewLong && !overviewExpanded ? "overview-wrap clamped" : "overview-wrap"}>
              <p class="overview">{media.overview}</p>
            </div>
            {#if overviewLong}
              <div class="overview-toggle">
                <OutlineButton onclick={() => (overviewExpanded = !overviewExpanded)}>
                  {overviewExpanded ? "Show less" : "Read more"}
                </OutlineButton>
              </div>
            {/if}
          {:else}
            <p class="muted text-sm">No description available yet.</p>
          {/if}
          {#if entry || tagGroups.length > 0}
            <div class="tag-groups">
              {#if entry}
                <div class="tag-section personal-tag-group">
                  <div class="tag-heading">
                    <span class="tag-kind">Personal tags</span>
                    <span class="tag-count">{d.personalTags.length}</span>
                  </div>
                  <div class="tag-list expanded">
                    {#each d.personalTags as t (t)}
                      <button
                        type="button"
                        class="tag-chip personal-tag-chip"
                        onclick={() => openPersonalTag(t)}
                        title={`Show all library items with personal tag ${t}`}
                      >
                        {t}
                      </button>
                    {/each}
                    <button
                      type="button"
                      class="tag-chip add-tag-chip"
                      onclick={toggleTags}
                      title="Add or remove personal tags"
                    >
                      <Icon name="plus" size={11} /> {d.personalTags.length ? "Edit tags" : "Add tag"}
                    </button>
                  </div>
                  {#if d.personalTags.length === 0}
                    <p class="tag-empty muted text-sm">No personal tags yet — add one to organize your library.</p>
                  {/if}
                </div>
              {/if}
              {#each tagGroups as group (group.kind)}
                <div class="tag-section">
                  <div class="tag-heading">
                    <span class="tag-kind">{group.label}</span>
                    <span class="tag-count">{group.tags.length}</span>
                    {#if group.tags.length > 8}
                      <span class="tag-more">
                        <OutlineButton onclick={() => toggleTagGroup(group.kind)}>
                          {expandedTagGroups[group.kind] ? "Show less" : "Show all"}
                        </OutlineButton>
                      </span>
                    {/if}
                  </div>
                  <div class={expandedTagGroups[group.kind] ? "tag-list expanded" : "tag-list"}>
                    {#each expandedTagGroups[group.kind] ? group.tags : group.tags.slice(0, 8) as t (`${t.kind}:${t.name}`)}
                      <button
                        type="button"
                        class="tag-chip"
                        onclick={() => openTag(t)}
                        title={`Show all library items tagged ${t.name}`}
                      >
                        {t.name}
                      </button>
                    {/each}
                  </div>
                </div>
              {/each}
            </div>
          {:else if media.genres.length > 0}
            <div class="genre-row">
              {#each media.genres as g}
                <button type="button" class="genre-chip" onclick={() => openTag({ kind: "genre", name: g })}>
                  {g}
                </button>
              {/each}
            </div>
          {/if}
          {#if entry}
            <div class="remove-zone">
              {#if confirmRemove}
                <div class="remove-confirm-text">
                  <span class="muted text-sm">Remove “{media.title}” and its history from your library?</span>
                  {#if memberLoading}
                    <span class="remove-warning">Checking collections…</span>
                  {:else if memberOf.length > 0}
                    <span class="remove-warning">
                      This title is in {memberOf.length} collection{memberOf.length === 1 ? "" : "s"}: {memberOf.map((c) => c.name).join(", ")}. Removing it from your library will also remove it from {memberOf.length === 1 ? "that collection" : "those collections"}.
                    </span>
                  {/if}
                </div>
                <button type="button" class="btn-ghost danger" onclick={removeFromLibrary} disabled={busy}>Remove</button>
                <button type="button" class="btn-ghost" onclick={() => { confirmRemove = false; memberOf = []; }}>Cancel</button>
              {:else}
                <OutlineButton variant="danger" onclick={askRemove}>
                  <Icon name="trash" size={15} /> Remove from library
                </OutlineButton>
              {/if}
            </div>
          {/if}
        </div>

        <div class="about-side">
          {#if media.extra.length > 0}
            <div class="panel side-card">
              <h3 class="side-title">Details</h3>
              <div class="facts-list">
                {#each media.extra as f}
                  <div class="fact">
                    <span class="fact-label">{f.label}</span>
                    <span class="fact-value">{f.value}</span>
                  </div>
                {/each}
              </div>
            </div>
          {/if}
          <div class="panel side-card">
            <h3 class="side-title source-title">Source <span class="source-badge">{sourceBadge(media.source)}</span></h3>
            <p class="muted text-sm source-note">{sourceNote(media.source)}</p>
            {#if media.edited}
              <p class="edited-note">Locally edited — the original imported data can be restored from Edit.</p>
            {/if}
          </div>
        </div>
      </div>
    {:else if tab === "journey"}
      <div class="journey-grid fade-up">
        <div class="panel tl-panel">
          <div class="tl-head">
            <h2 class="panel-title" style="margin:0">Timeline</h2>
            {#if session}
              <span class="muted text-xs">Run {session.number} of {d.sessionsCount}</span>
            {/if}
          </div>

          {#if d.events.length > 0}
            <div class="timeline">
              {#each d.events as ev (ev.id)}
                <div class={ev.type === "finished" ? "tl-row highlight finished" : ev.type === "progress" ? "tl-row highlight" : "tl-row"}>
                  <div class="tl-date">{fmtDate(ev.at, { month: "short", day: "numeric", year: "numeric" })}</div>
                  <div class="tl-rail"><span class={ev.type === "finished" || ev.type === "progress" ? "tl-dot hl" : "tl-dot"}></span></div>
                  <div class="tl-body">
                    <div class="tl-line">
                      <span class="tl-event">{eventLabel(ev)}</span>
                      {#if ev.mediaTitle}
                        <span class="tl-subject">{ev.mediaTitle}</span>
                      {/if}
                      {#if eventTarget(ev)}
                        <span class="tl-target">{eventTarget(ev)}</span>
                      {/if}
                      {#if ev.type === "finished"}
                        <span class="tl-check">✓</span>
                      {/if}
                    </div>
                    {#if ev.note}
                      <p class="tl-note">{ev.note}</p>
                    {/if}
                    <div class="tl-time">
                      <OutlineButton
                        onclick={() => {
                          if (ev.type === "progress") openProgressEdit(ev);
                          else if (ev.type === "note") openNoteEdit(ev);
                          else openEventDate(ev);
                        }}
                        title="Edit this event"
                      >
                        Edit
                      </OutlineButton>
                      {#if eventConfirmId === ev.id}
                        <span class="tl-confirm">Delete this event?</span>
                        <OutlineButton
                          variant="danger"
                          onclick={() => removeEvent(ev)}
                          disabled={eventDeleteBusy === ev.id}
                        >
                          {eventDeleteBusy === ev.id ? "Deleting…" : "Yes"}
                        </OutlineButton>
                        <OutlineButton onclick={() => (eventConfirmId = null)}>No</OutlineButton>
                      {:else}
                        <OutlineButton
                          variant="danger"
                          onclick={() => (eventConfirmId = ev.id)}
                          title="Delete this event"
                        >
                          Delete
                        </OutlineButton>
                      {/if}
                    </div>
                  </div>
                </div>
              {/each}
            </div>
          {:else if !session && media.type === "collection"}
            <div class="no-session">
              <p class="muted text-sm">
                This is a collection. Its status and progress are rolled up from the items inside it — open the
                Children tab to add or remove items.
              </p>
              <div class="flex gap-2 flex-wrap mt-3">
                <button type="button" class="btn-amber" onclick={() => (tab = "children")}>Manage items</button>
              </div>
            </div>
          {:else if !session}
            <div class="no-session">
              <p class="muted text-sm">Nothing logged yet — start it from the progress panel above.</p>
            </div>
          {:else}
            <p class="muted text-sm py-3">No events logged for this run yet.</p>
          {/if}

        </div>

        <div class="journey-side">
          <div class="panel side-card">
            <h3 class="side-title">Dates</h3>
            <div class="kv"><span class="muted">Started</span><span>{session?.startedAt ? fmtDate(session.startedAt) : "—"}</span></div>
            <div class="kv"><span class="muted">Last activity</span><span>{lastActivity ? fmtDate(lastActivity) : "—"}</span></div>
            <div class="kv">
              <span class="muted">Sessions</span>
              <span>{d.sessionsCount}</span>
            </div>
          </div>

        </div>
      </div>
    {:else if tab === "review"}
      <div class="review-grid fade-up">
        <div class="panel review-editor">
          {#if session}
            <div class="flex items-center justify-between gap-3 flex-wrap">
              <h2 class="panel-title" style="margin:0">Your review</h2>
              <span class="muted text-sm">
                Run {session.number}{session.status === "completed" ? ` · finished ${session.endedAt ? fmtDate(session.endedAt) : ""}` : ""}
              </span>
            </div>
            <div class="rate-row">
              <span class="muted text-sm">Rating</span>
              <Stars value={rating} editable size="1.7rem" onchange={(v) => (rating = v)} />
              {#if rating == null}<span class="muted text-xs">tap a star (left half = half star)</span>{/if}
            </div>
            <textarea
              class="input-dark review-area"
              rows="7"
              bind:value={reviewText}
              placeholder="What did you think? Quotes, thoughts, where it landed…"
            ></textarea>
            <div class="review-foot-row">
              <label class="spoiler-check">
                <input type="checkbox" bind:checked={spoiler} />
                <span>Contains spoilers</span>
              </label>
              <button type="button" class="btn-amber" onclick={saveReview} disabled={busy}>
                {busy ? "Saving…" : "Save review"}
              </button>
            </div>
          {:else}
            <h2 class="panel-title">Your review</h2>
            {#if media.type === "collection"}
              <p class="muted text-sm">Reviews and ratings live on the individual items in this collection.</p>
            {:else}
              <p class="muted text-sm">Start this title from the progress panel above to rate it and write a review.</p>
            {/if}
          {/if}
        </div>

        <div class="history">
          {#if d.sessionsCount > 1 || d.reviews.length > 0}
            <div class="panel side-card">
              <h3 class="side-title">Review history</h3>
              {#if d.reviews.length === 0}
                <p class="muted text-sm">Past runs don’t have reviews yet.</p>
              {/if}
              {#each [...d.reviews].reverse() as r (r.sessionId)}
                <div class="history-item">
                  <div class="flex items-center justify-between gap-2">
                    <span class="font-semibold text-sm">Run {r.number}{r.number > 1 ? ` · ${rewatchLabel(media.type).toLowerCase()}` : ""}</span>
                    <Stars value={r.rating} size="0.85rem" label={false} />
                  </div>
                  {#if r.review}
                    <button
                      type="button"
                      class={r.spoiler && !revealed[r.sessionId] ? "history-text text-btn" : "history-text text-btn"}
                      onclick={() => r.spoiler && (revealed = { ...revealed, [r.sessionId]: !revealed[r.sessionId] })}
                    >
                      {r.review}
                    </button>
                    {#if r.spoiler && !revealed[r.sessionId]}
                      <OutlineButton onclick={() => (revealed = { ...revealed, [r.sessionId]: true })}>
                        Spoiler — reveal
                      </OutlineButton>
                    {/if}
                  {/if}
                  <div class="muted text-xs mt-1">
                    {r.finishedAt ? `Finished ${fmtDate(r.finishedAt)}` : r.reviewedAt ? fmtDate(r.reviewedAt) : ""}
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </div>
    {:else if tab === "children"}
      <div class="children-tab fade-up">
        {#if canAddSeasons && entry}
          <div class="panel manage-panel">
            <div class="manage-head">
              <div class="seasons-title">
                <h3 class="side-title" style="margin:0">Seasons</h3>
                <span class="muted text-xs">{seasons.length} season{seasons.length === 1 ? "" : "s"}</span>
              </div>
              <OutlineButton size="md" onclick={openAddSeason}>
                <Icon name="plus" size={15} /> Add season
              </OutlineButton>
            </div>
          </div>
        {/if}
        {#if isCollection && entry}
          <div class="panel manage-panel">
            <div class="manage-head">
              <div class="seasons-title">
                <h3 class="side-title" style="margin:0">Collection items</h3>
                <span class="muted text-xs">{d.children.length} item{d.children.length === 1 ? "" : "s"}</span>
              </div>
              <OutlineButton size="md" onclick={openAddCollectionItem}>
                <Icon name="plus" size={15} /> Add item
              </OutlineButton>
            </div>
          </div>
        {/if}

        {#if d.children.length === 0}
          <div class="panel empty-children">
            <p class="font-semibold">{isCollection ? "This collection is empty" : "No seasons yet"}</p>
            <p class="muted text-sm mt-1">
              {isCollection
                ? "Use Add item to add an existing title or create a new one."
                : "Use Add season to start building this show."}
            </p>
          </div>
        {:else}
          <div class="children-grid">
            {#each d.children as c (c.id)}
              <div
                role="listitem"
                class={childCardClass(c)}
                draggable={isCollection && !!entry}
                ondragstart={(e: DragEvent) => startChildDrag(e, c.id)}
                ondragover={(e: DragEvent) => overChild(e, c.id)}
                ondragleave={() => leaveChild(c.id)}
                ondrop={(e: DragEvent) => dropChild(e, c.id)}
                ondragend={endChildDrag}
              >
                <button type="button" class="child-poster-btn" onclick={() => openChild(c)} aria-label={c.title}>
                  <Poster cover={c.cover} title={c.title} type={c.type} class="rounded-2xl w-full aspect-[2/3]" />
                  {#if c.done}
                    <span class="done-badge"><Icon name="check" size={14} /> Watched</span>
                  {:else if c.current}
                    <span class="next-badge">Next up</span>
                  {/if}
                </button>
                <div class="child-title">{c.title}</div>
                <div class="child-meta">
                  {#if c.total != null && c.type !== "movie"}
                    {c.type === "season" ? `E ${c.position}/${c.total}` : `${c.watched}/${c.total}`}
                  {:else}
                    {kindLabel(c.type)}
                  {/if}
                  {#if c.inLibrary && c.done} · Finished{/if}
                  {#if c.type === "season" && c.source === "custom"} · Local{/if}
                </div>
                {#if c.total != null}
                  <ProgressBar percent={c.total > 0 ? (c.position / c.total) * 100 : 0} height={5} class="mt-1.5" />
                {/if}
                <div class="child-actions">
                  {#if entry && (c.type !== "season" || c.source === "custom")}
                    <button
                      type="button"
                      class="mini-btn danger"
                      disabled={removingChildId === c.id}
                      onclick={() => removeChild(c)}
                      title={c.type === "season" ? "Remove this local season" : "Remove from this collection"}
                    >
                      {removingChildId === c.id ? "Removing…" : c.type === "season" ? "Remove season" : "Remove"}
                    </button>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
  </div>
{/if}

{#if listsOpen && entry}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <div class="overlay" role="presentation" onclick={() => (listsOpen = false)} onkeydown={(e: KeyboardEvent) => { if (e.key === "Escape") listsOpen = false; }}>
    <div class="dialog picker-dialog panel fade-up" role="dialog" aria-modal="true" tabindex="-1" onclick={(e: MouseEvent) => e.stopPropagation()}>
      <div class="dialog-head">
        <h3>Lists</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={() => (listsOpen = false)}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <p class="muted text-sm dialog-desc">Add this title to one of your lists.</p>
      {#if allLists.length === 0}
        <p class="muted text-sm picker-empty">No lists yet.</p>
        <button type="button" class="chip" onclick={() => { listsOpen = false; push("/lists"); }}>Create a list</button>
      {:else}
        <div class="picker-chips">
          {#each allLists as l (l.id)}
            <button type="button" class="chip" disabled={addingList === l.id} onclick={() => addToList(l.id)}>
              {l.name}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  </div>
{/if}

{#if collectionsOpen && entry}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <div class="overlay" role="presentation" onclick={() => (collectionsOpen = false)} onkeydown={(e: KeyboardEvent) => { if (e.key === "Escape") collectionsOpen = false; }}>
    <div class="dialog picker-dialog panel fade-up" role="dialog" aria-modal="true" tabindex="-1" onclick={(e: MouseEvent) => e.stopPropagation()}>
      <div class="dialog-head">
        <h3>Collections</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={() => (collectionsOpen = false)}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <p class="muted text-sm dialog-desc">File this title into one of your collections, or create a new one.</p>
      {#if attachedCollections.length === 0}
        <p class="muted text-sm picker-empty">Not in any collection yet.</p>
      {:else}
        <div class="picker-chips">
          {#each attachedCollections as link (link.id)}
            <span class="chip personal-tag-edit">
              {link.name}
              <span class="cc-count">{link.done}/{link.total}</span>
              <button
                type="button"
                class="tag-remove-btn"
                onclick={() => toggleCollection(link)}
                disabled={collectionBusy === link.id}
                aria-label={`Remove from ${link.name}`}
                title="Remove from collection"
              >
                <Icon name="x" size={12} />
              </button>
            </span>
          {/each}
        </div>
      {/if}
      <div class="dialog-label">Add to collection</div>
      <SearchableSelect
        bind:value={collectionSelect}
        options={collectionOptions}
        placeholder="Search or create a collection…"
        ariaLabel="Search or create a collection"
        creatable
        createPrefix="Create collection"
        onchoose={handleCollectionChoice}
      />
    </div>
  </div>
{/if}

{#if tagsOpen && entry && d}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <div class="overlay" role="presentation" onclick={() => (tagsOpen = false)} onkeydown={(e: KeyboardEvent) => { if (e.key === "Escape") tagsOpen = false; }}>
    <div class="dialog picker-dialog panel fade-up" role="dialog" aria-modal="true" tabindex="-1" onclick={(e: MouseEvent) => e.stopPropagation()}>
      <div class="dialog-head">
        <h3>Personal tags</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={() => (tagsOpen = false)}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <p class="muted text-sm dialog-desc">Add personal tags to organize and filter your library.</p>
      {#if d.personalTags.length === 0}
        <p class="muted text-sm picker-empty">No personal tags yet.</p>
      {:else}
        <div class="picker-chips">
          {#each d.personalTags as t (t)}
            <span class="chip personal-tag-edit">
              {t}
              <button
                type="button"
                class="tag-remove-btn"
                onclick={() => removePersonalTag(t)}
                disabled={tagBusy}
                aria-label={`Remove tag ${t}`}
                title="Remove tag"
              >
                <Icon name="x" size={12} />
              </button>
            </span>
          {/each}
        </div>
      {/if}
      <div class="dialog-label">Add a tag</div>
      <SearchableSelect
        bind:value={tagSelect}
        options={personalTagOptions}
        placeholder="Search or create a tag…"
        ariaLabel="Search or create a personal tag"
        creatable
        createPrefix="Create tag"
        onchoose={handleTagChoice}
      />
    </div>
  </div>
{/if}

{#if addCollectionItemOpen && media}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <div class="overlay" role="presentation" onclick={() => (addCollectionItemOpen = false)} onkeydown={(e: KeyboardEvent) => { if (e.key === "Escape") addCollectionItemOpen = false; }}>
    <div class="dialog picker-dialog panel fade-up" role="dialog" aria-modal="true" tabindex="-1" onclick={(e: MouseEvent) => e.stopPropagation()}>
      <div class="dialog-head">
        <h3>Add collection item</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={() => (addCollectionItemOpen = false)}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <p class="muted text-sm dialog-desc">Add an existing title from your library or create a new child title.</p>
      <div class="dialog-label">Add existing title</div>
      <div class="manage-row">
        <SearchableSelect
          bind:value={addChildId}
          options={availableChildren}
          placeholder="Search your library…"
          ariaLabel="Add an existing title from your library"
        />
        <button type="button" class="btn-amber" disabled={!addChildId || childBusy} onclick={addExistingChild}>
          {childBusy ? "Adding…" : "Add"}
        </button>
      </div>
      <div class="picker-divider"><span>or create a new title</span></div>
      <form onsubmit={(e) => { e.preventDefault(); createNewChild(); }}>
        <div class="child-form">
          <label class="field">
            <span>Title</span>
            <input
              class="input-dark"
              type="text"
              bind:value={newChildTitle}
              placeholder="New child title"
              autocomplete="off"
            />
          </label>
          <label class="field">
            <span>Type</span>
            <SearchableSelect
              bind:value={newChildKind}
              options={childKindOptions}
              ariaLabel="New child type"
            />
          </label>
        </div>
        <div class="dialog-foot">
          <button type="button" class="btn-ghost" onclick={() => (addCollectionItemOpen = false)}>Cancel</button>
          <button type="submit" class="btn-amber" disabled={!newChildTitle.trim() || childBusy}>
            {childBusy ? "Adding…" : "Create & add"}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}

{#if addSeasonOpen && entry}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <div class="overlay" role="presentation" onclick={() => (addSeasonOpen = false)} onkeydown={(e: KeyboardEvent) => { if (e.key === "Escape") addSeasonOpen = false; }}>
    <div class="dialog picker-dialog panel fade-up" role="dialog" aria-modal="true" tabindex="-1" onclick={(e: MouseEvent) => e.stopPropagation()}>
      <div class="dialog-head">
        <h3>Add season</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={() => (addSeasonOpen = false)}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <p class="muted text-sm dialog-desc">Add a local season to keep tracking more episodes. Leave the number blank to append.</p>
      <form onsubmit={(e) => { e.preventDefault(); addCustomSeason(); }}>
        <div class="season-form">
          <label class="field">
            <span>Season number</span>
            <input class="input-dark" type="text" inputmode="numeric" bind:value={newSeasonNumber} placeholder="Auto" autocomplete="off" />
          </label>
          <label class="field">
            <span>Season title</span>
            <input class="input-dark" type="text" bind:value={newSeasonTitle} placeholder="Season N" autocomplete="off" />
          </label>
          <label class="field">
            <span>Episodes</span>
            <input class="input-dark" type="text" inputmode="numeric" bind:value={newSeasonEpisodes} placeholder="Optional" autocomplete="off" />
          </label>
        </div>
        <div class="dialog-foot">
          <button type="button" class="btn-ghost" onclick={() => (addSeasonOpen = false)}>Cancel</button>
          <button type="submit" class="btn-amber" disabled={seasonBusy}>
            {seasonBusy ? "Adding…" : "Add season"}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}

<NoteDialog
  open={noteOpen}
  title={media ? `Note on ${media.title}` : "Add note"}
  placeholder="A thought, a quote, where you left off…"
  busy={noteBusy}
  onsave={saveNote}
  onclose={() => (noteOpen = false)}
/>

{#if throughOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <div class="overlay" role="presentation" onclick={() => (throughOpen = false)} onkeydown={(e: KeyboardEvent) => { if (e.key === "Escape") throughOpen = false; }}>
    <div class="dialog panel fade-up" role="dialog" aria-modal="true" tabindex="-1" onclick={(e: MouseEvent) => e.stopPropagation()}>
      <div class="dialog-head">
        <h3>{throughLabel}</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={() => (throughOpen = false)}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <p class="muted text-sm dialog-desc">Sets your progress pointer to here. Everything before it counts as done.</p>

      {#if seasons.length > 0}
        <div class="dialog-label">Season</div>
        <div class="season-picker">
          {#each seasons as s (s.season)}
            <button type="button" class={tSeason === s.season ? "chip active" : "chip"} onclick={() => {
              tSeason = s.season;
              const target = seasons.find((x) => x.season === s.season);
              tValue = target ? Math.min(target.position + 1, target.total ?? 1) : 1;
            }}>
              S{s.season}
            </button>
          {/each}
        </div>
        <div class="dialog-label">
          Episode {throughSeasonInfo?.total ? `(of ${throughSeasonInfo.total})` : ""}
        </div>
        <input class="input-dark" type="number" min="0" max={throughSeasonInfo?.total ?? undefined} bind:value={tValue} />
        {#if throughSeasonInfo?.total}
          <button type="button" class="btn-ghost mt-2 full" onclick={() => (tValue = throughSeasonInfo!.total!)}>
            Finish season {tSeason} ({throughSeasonInfo.total} episodes)
          </button>
        {/if}
      {:else}
        <div class="dialog-label">Progress ({media?.unit ?? "units"}){media?.total ? ` of ${media.total}` : ""}</div>
        <input class="input-dark" type="number" min="0" max={media?.total ?? undefined} bind:value={tValue} />
      {/if}

      <div class="dialog-label">Date</div>
      <DateField bind:value={tDate} />

      <div class="dialog-foot">
        <button type="button" class="btn-ghost" onclick={() => (throughOpen = false)}>Cancel</button>
        <button type="button" class="btn-amber" onclick={saveThrough} disabled={tBusy}>
          {tBusy ? "Saving…" : "Save"}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if startOpen && entry}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <div class="overlay" role="presentation" onclick={() => (startOpen = false)} onkeydown={(e: KeyboardEvent) => { if (e.key === "Escape") startOpen = false; }}>
    <div class="dialog panel fade-up" role="dialog" aria-modal="true" tabindex="-1" onclick={(e: MouseEvent) => e.stopPropagation()}>
      <div class="dialog-head">
        <h3>{startRewatch ? `Start a ${rewatchLabel(media?.type).toLowerCase()}` : "Start"}</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={() => (startOpen = false)}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <p class="muted text-sm dialog-desc">The day you started. Defaults to today.</p>
      <div class="dialog-label">Started on</div>
      <DateField bind:value={startDate} />
      <div class="dialog-foot">
        <button type="button" class="btn-ghost" onclick={() => (startOpen = false)}>Cancel</button>
        <button type="button" class="btn-amber" onclick={saveStart} disabled={startBusy}>
          {startBusy ? "Saving…" : startRewatch ? `Start ${rewatchLabel(media?.type).toLowerCase()}` : "Start"}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if completeOpen && entry}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <div class="overlay" role="presentation" onclick={() => (completeOpen = false)} onkeydown={(e: KeyboardEvent) => { if (e.key === "Escape") completeOpen = false; }}>
    <div class="dialog panel fade-up" role="dialog" aria-modal="true" tabindex="-1" onclick={(e: MouseEvent) => e.stopPropagation()}>
      <div class="dialog-head">
        <h3>Mark finished</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={() => (completeOpen = false)}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <p class="muted text-sm dialog-desc">
        {media?.type === "movie" ? "The day you watched it." : "The day you finished it."} Defaults to today.
      </p>
      <div class="dialog-label">Watched on</div>
      <DateField bind:value={completeDate} />
      <div class="dialog-foot">
        <button type="button" class="btn-ghost" onclick={() => (completeOpen = false)}>Cancel</button>
        <button type="button" class="btn-amber" onclick={saveComplete} disabled={completeBusy}>
          {completeBusy ? "Saving…" : "Mark finished"}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if eventDateOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <div class="overlay" role="presentation" onclick={() => (eventDateOpen = false)} onkeydown={(e: KeyboardEvent) => { if (e.key === "Escape") eventDateOpen = false; }}>
    <div class="dialog panel fade-up" role="dialog" aria-modal="true" tabindex="-1" onclick={(e: MouseEvent) => e.stopPropagation()}>
      <div class="dialog-head">
        <h3>Edit date</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={() => (eventDateOpen = false)}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <p class="muted text-sm dialog-desc">{eventDateTitle}</p>
      <div class="dialog-label">Date</div>
      <DateField bind:value={eventDateValue} />
      <div class="dialog-foot">
        <button type="button" class="btn-ghost" onclick={() => (eventDateOpen = false)}>Cancel</button>
        <button type="button" class="btn-amber" onclick={saveEventDate} disabled={eventDateBusy}>
          {eventDateBusy ? "Saving…" : "Save"}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if progressEditOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <div class="overlay" role="presentation" onclick={() => (progressEditOpen = false)} onkeydown={(e: KeyboardEvent) => { if (e.key === "Escape") progressEditOpen = false; }}>
    <div class="dialog panel fade-up" role="dialog" aria-modal="true" tabindex="-1" onclick={(e: MouseEvent) => e.stopPropagation()}>
      <div class="dialog-head">
        <h3>Edit progress</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={() => (progressEditOpen = false)}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <p class="muted text-sm dialog-desc">Update the logged value or date for this event.</p>
      <div class="dialog-label">{progressEditTitle}</div>
      <div class="dialog-label">{progressEditLabel}</div>
      <input class="input-dark" type="number" min="0" bind:value={progressEditValue} />
      <div class="dialog-label">Date</div>
      <DateField bind:value={progressEditDate} />
      <div class="dialog-foot">
        <button type="button" class="btn-ghost" onclick={() => (progressEditOpen = false)}>Cancel</button>
        <button type="button" class="btn-amber" onclick={saveProgressEdit} disabled={progressEditBusy}>
          {progressEditBusy ? "Saving…" : "Save"}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if noteEditOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <div class="overlay" role="presentation" onclick={() => (noteEditOpen = false)} onkeydown={(e: KeyboardEvent) => { if (e.key === "Escape") noteEditOpen = false; }}>
    <div class="dialog panel fade-up" role="dialog" aria-modal="true" tabindex="-1" onclick={(e: MouseEvent) => e.stopPropagation()}>
      <div class="dialog-head">
        <h3>Edit note</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={() => (noteEditOpen = false)}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <p class="muted text-sm dialog-desc">Update the note text or the day it belongs to.</p>
      <div class="dialog-label">Note</div>
      <textarea class="input-dark review-area" rows="5" bind:value={noteEditText} placeholder="Your note…"></textarea>
      <div class="dialog-label">Date</div>
      <DateField bind:value={noteEditDate} />
      <div class="dialog-foot">
        <button type="button" class="btn-ghost" onclick={() => (noteEditOpen = false)}>Cancel</button>
        <button type="button" class="btn-amber" onclick={saveNoteEdit} disabled={noteEditBusy || !noteEditText.trim()}>
          {noteEditBusy ? "Saving…" : "Save"}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if editOpen && media}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <div class="overlay" role="presentation" onclick={() => (editOpen = false)} onkeydown={(e: KeyboardEvent) => { if (e.key === "Escape") editOpen = false; }}>
    <div class="dialog edit-dialog panel fade-up" role="dialog" aria-modal="true" tabindex="-1" onclick={(e: MouseEvent) => e.stopPropagation()}>
      <div class="dialog-head">
        <h3>Edit details</h3>
        <button type="button" class="icon-btn" aria-label="Close" onclick={() => (editOpen = false)}>
          <Icon name="x" size={18} />
        </button>
      </div>
      <p class="muted text-sm dialog-desc">
        Fix anything the imported metadata got wrong ({kindLabel(media.type)}). Changes stay local to this device.
      </p>

      <div class="edit-grid">
        <div class="edit-preview">
          <Poster cover={eCover.trim() || null} title={eTitle.trim() || media.title} type={media.type} class="w-full aspect-[2/3] rounded-2xl" />
          <span class="edit-preview-label">Poster preview</span>
        </div>
        <div class="edit-fields">
          <label class="field edit-span">
            <span>Title *</span>
            <input class="input-dark" type="text" bind:value={eTitle} autocomplete="off" placeholder="Title" />
          </label>
          <label class="field">
            <span>Year</span>
            <input class="input-dark" type="text" inputmode="numeric" bind:value={eYear} placeholder="e.g. 2024" />
          </label>
          <label class="field">
            <span>Total</span>
            <input class="input-dark" type="text" inputmode="numeric" bind:value={eTotal} placeholder="optional" />
          </label>
          <label class="field">
            <span>Unit</span>
            <input class="input-dark" type="text" bind:value={eUnit} placeholder="ep, pg, ch, h, min" />
          </label>
          <label class="field">
            <span>Cover URL</span>
            <input class="input-dark" type="text" bind:value={eCover} placeholder="https://…" autocomplete="off" spellcheck="false" />
          </label>
          <label class="field edit-span">
            <span>Genres <em>(comma separated)</em></span>
            <input class="input-dark" type="text" bind:value={eGenres} placeholder="Drama, Fantasy" autocomplete="off" />
          </label>
          <label class="field edit-span">
            <span>Overview</span>
            <textarea class="input-dark" rows="4" bind:value={eOverview} placeholder="Description shown on the About tab"></textarea>
          </label>
        </div>
      </div>

      <div class="dialog-foot edit-foot">
        {#if media.source !== "custom"}
          {#if media.edited}
            <button type="button" class="btn-ghost reset-btn" onclick={resetMetadata} disabled={resetBusy || editBusy}>
              {resetBusy ? "Restoring…" : "Reset to imported data"}
            </button>
          {:else}
            <button type="button" class="btn-ghost reset-btn" onclick={refreshMetadata} disabled={refreshBusy || editBusy}>
              {refreshBusy ? "Refreshing…" : "Refresh from source"}
            </button>
          {/if}
        {/if}
        <div class="edit-foot-actions">
          <button type="button" class="btn-ghost" onclick={() => (editOpen = false)}>Cancel</button>
          <button type="button" class="btn-amber" onclick={saveEdit} disabled={editBusy || !eTitle.trim()}>
            {editBusy ? "Saving…" : "Save changes"}
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .crumb {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    background: transparent;
    border: 0;
    color: var(--muted);
    font-size: 12px;
    font-weight: 500;
    padding: 0.2rem 0;
    max-width: 100%;
  }
  .crumb:hover {
    color: var(--text);
  }
  .crumb-sep {
    color: var(--dim);
  }
  .crumb-cur {
    color: var(--accent-soft);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hero {
    display: flex;
    flex-direction: column;
    gap: 1.1rem;
    margin-top: 0.9rem;
  }
  @media (min-width: 700px) {
    .hero {
      flex-direction: row;
      gap: 1.8rem;
      align-items: flex-start;
    }
  }
  .hero-poster-wrap {
    flex-shrink: 0;
    width: 132px;
  }
  @media (min-width: 700px) {
    .hero-poster-wrap {
      width: 220px;
    }
  }
  @media (min-width: 1100px) {
    .hero-poster-wrap {
      width: 250px;
    }
  }
  .hero-info {
    flex: 1;
    min-width: 0;
    padding-top: 0.15rem;
  }
  .hero-title-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.65rem;
    margin: 0 0 0.55rem;
  }
  .hero-title {
    flex: 1;
    min-width: 0;
    font-size: clamp(21px, 3.4vw, 33px);
    font-weight: 800;
    letter-spacing: -0.025em;
    line-height: 1.08;
    margin: 0;
  }
  .hero-meta {
    color: var(--muted);
    font-size: 13px;
    line-height: 1.45;
    min-width: 0;
  }
  .hero-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 1rem;
    scroll-margin-top: 0.75rem;
  }
  .status-wrap {
    flex: 0 0 138px;
    width: 138px;
    max-width: 100%;
  }
  .status-wrap :global(.searchable-select) {
    flex: none;
    width: 100%;
    min-width: 0;
  }
  .hero-more-wrap {
    position: relative;
    display: inline-flex;
  }
  .hero-more {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 34px;
    height: 34px;
    padding: 0;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: transparent;
    color: var(--text-soft);
    font-size: 19px;
    font-weight: 700;
    line-height: 1;
  }
  .hero-more:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.06);
    border-color: rgba(255, 255, 255, 0.26);
  }
  .hero-menu {
    position: absolute;
    top: calc(100% + 0.35rem);
    right: 0;
    z-index: 45;
    min-width: 170px;
    padding: 0.3rem;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: var(--panel-2);
    box-shadow: 0 16px 36px rgba(0, 0, 0, 0.45);
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }
  .hero-menu-item {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    width: 100%;
    padding: 0.48rem 0.55rem;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text-soft);
    font-size: 12px;
    font-weight: 600;
    text-align: left;
    white-space: nowrap;
  }
  .hero-menu-item:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.07);
  }
  .rating-pill {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    background: var(--chip);
    border-radius: 999px;
    padding: 0.28rem 0.6rem;
    font-size: 11px;
    font-weight: 650;
    color: var(--text-soft);
    flex-shrink: 0;
    margin-top: 0.2rem;
  }
  /* Soft action language shared with Continue cards: tinted accent primary,
     transparent ghost secondary. */
  .btn-amber {
    background: rgba(var(--accent-rgb), 0.15);
    color: var(--accent-soft);
    border: 1px solid rgba(var(--accent-rgb), 0.3);
    border-radius: 10px;
    padding: 0.5rem 0.8rem;
    font-size: 12px;
    font-weight: 650;
    transition:
      background 0.15s ease,
      transform 0.1s ease;
  }
  .btn-amber:hover {
    background: rgba(var(--accent-rgb), 0.25);
  }
  .btn-amber:disabled {
    opacity: 0.55;
  }
  .btn-ghost {
    background: transparent;
    color: var(--muted);
    border: 1px solid transparent;
    border-radius: 10px;
    padding: 0.5rem 0.7rem;
    font-size: 12px;
    font-weight: 550;
    transition:
      color 0.15s ease,
      background 0.15s ease;
  }
  .btn-ghost:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.05);
  }
  .btn-ghost:disabled {
    opacity: 0.5;
  }
  .hero-actions.android {
    gap: 0.4rem;
  }
  .hero-actions.android .status-wrap {
    order: 1;
    flex: 1 1 110px;
    width: auto;
    min-width: 0;
  }
  .hero-actions.android :global(.android-fav) {
    order: 2;
    flex-shrink: 0;
    padding: 0.4rem 0.6rem;
    font-size: 11px;
  }
  .hero-actions.android .hero-more-wrap {
    order: 3;
    flex-shrink: 0;
  }
  .progress-panel {
    margin-top: 1.15rem;
    padding: 1rem 1.1rem;
  }
  .progress-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin-bottom: 0.6rem;
  }
  .progress-current {
    color: var(--text);
    font-size: 13px;
    font-weight: 650;
  }
  .progress-overall {
    color: var(--muted);
    font-size: 12px;
    font-weight: 500;
  }
  .progress-bar-wrap {
    width: 100%;
  }
  .seg-bar {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .seg {
    height: 6px;
    background: #2a303a;
    border-radius: 3px;
    overflow: hidden;
    flex-basis: 0;
    min-width: 6px;
    transition: height 0.15s ease;
  }
  .seg.current {
    height: 8px;
    border-radius: 4px;
  }
  .seg-fill {
    height: 100%;
    background: var(--teal);
    border-radius: 3px;
  }
  .seg-fill.current {
    background: var(--accent);
  }
  .progress-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 0.9rem;
    padding-top: 0.85rem;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
  }
  @media (max-width: 699px) {
    .progress-actions {
      justify-content: flex-start;
    }
    .progress-actions > button {
      flex: 1 1 calc(50% - 0.25rem);
      min-width: 0;
    }
  }
  .progress-actions .btn-ghost {
    border: 1px solid rgba(255, 255, 255, 0.16);
    color: var(--text-soft);
  }
  .progress-actions .btn-ghost:hover {
    border-color: rgba(255, 255, 255, 0.26);
    background: rgba(255, 255, 255, 0.06);
  }
  .tabs {
    display: flex;
    gap: 0.35rem;
    flex-wrap: wrap;
    margin-top: 1.4rem;
  }
  .panel-title {
    font-size: 16px;
    font-weight: 750;
    letter-spacing: -0.01em;
    margin: 0 0 0.8rem;
  }
  .side-title {
    font-size: 14px;
    font-weight: 700;
    margin: 0 0 0.65rem;
  }
  .about-grid,
  .journey-grid,
  .review-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0.9rem;
    margin-top: 1.1rem;
    align-items: start;
  }
  .about-grid > *,
  .journey-grid > *,
  .review-grid > * {
    min-width: 0;
  }
  @media (min-width: 960px) {
    .about-grid {
      grid-template-columns: 1.6fr 1fr;
    }
    .journey-grid {
      grid-template-columns: 1.55fr 1fr;
    }
    .review-grid {
      grid-template-columns: 1.5fr 1fr;
    }
  }
  .about-main {
    min-width: 0;
    padding: 1.2rem 1.25rem;
    background:
      radial-gradient(120% 80% at 100% 0%, rgba(var(--accent-rgb), 0.07), transparent 55%),
      var(--panel);
  }
  .about-main .panel-title {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.09em;
    color: var(--muted);
    margin-bottom: 0.85rem;
  }
  .stat-tiles {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(135px, 1fr));
    gap: 0.55rem;
    margin-bottom: 1rem;
  }
  .stat-tile {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    min-width: 0;
    padding: 0.65rem 0.7rem;
    border-radius: 13px;
    border: 1px solid rgba(255, 255, 255, 0.06);
    background: rgba(255, 255, 255, 0.025);
    transition:
      border-color 0.15s ease,
      background 0.15s ease;
  }
  .stat-tile:hover {
    border-color: rgba(var(--accent-rgb), 0.22);
    background: rgba(var(--accent-rgb), 0.045);
  }
  .stat-icon {
    display: grid;
    place-items: center;
    flex-shrink: 0;
    width: 30px;
    height: 30px;
    border-radius: 10px;
    background: rgba(var(--accent-rgb), 0.12);
    color: var(--accent-soft);
    font-size: 15px;
    line-height: 1;
  }
  .stat-copy {
    display: flex;
    flex-direction: column;
    gap: 0.12rem;
    min-width: 0;
  }
  .stat-copy .fact-value {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .status-dot {
    width: 9px;
    height: 9px;
    border-radius: 999px;
    box-shadow: 0 0 0 3px rgba(255, 255, 255, 0.06);
  }
  .overview-wrap {
    position: relative;
  }
  .overview-wrap.clamped .overview {
    display: -webkit-box;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .overview-wrap.clamped::after {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0.75rem;
    height: 2.2rem;
    background: linear-gradient(to bottom, transparent, var(--panel));
    pointer-events: none;
  }
  .overview {
    color: var(--text-soft);
    font-size: 13px;
    line-height: 1.65;
    margin: 0 0 0.6rem;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    max-width: 72ch;
  }
  .overview-toggle {
    margin-bottom: 1rem;
  }
  .genre-row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.45rem;
    margin-bottom: 1rem;
  }
  .genre-chip {
    background: var(--chip);
    color: #d5dae2;
    font-size: 11px;
    border: 0;
    border-radius: 999px;
    padding: 0.25rem 0.7rem;
    cursor: pointer;
  }
  .genre-chip:hover {
    background: rgba(var(--accent-rgb), 0.22);
    color: var(--text);
  }
  .tag-groups {
    display: flex;
    flex-direction: column;
    gap: 0.85rem;
    margin-bottom: 1rem;
    min-width: 0;
  }
  .tag-section {
    min-width: 0;
  }
  .tag-heading {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.45rem;
    margin-bottom: 0.38rem;
  }
  .tag-kind {
    font-size: 10px;
    color: var(--dim);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    font-weight: 650;
  }
  .tag-count {
    font-size: 9.5px;
    color: var(--dim);
    font-variant-numeric: tabular-nums;
    padding: 0.05rem 0.35rem;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.05);
  }
  .tag-more {
    margin-left: auto;
    display: inline-flex;
  }
  .tag-list {
    display: flex;
    flex-wrap: nowrap;
    width: 100%;
    max-width: 100%;
    min-width: 0;
    gap: 0.4rem;
    overflow-x: auto;
    overscroll-behavior-x: contain;
    -webkit-overflow-scrolling: touch;
    padding-bottom: 0.2rem;
    scrollbar-width: thin;
  }
  .tag-list.expanded {
    flex-wrap: wrap;
    overflow-x: visible;
  }
  .tag-chip {
    flex-shrink: 0;
    background: var(--chip);
    color: #d5dae2;
    font-size: 11px;
    border: 0;
    border-radius: 999px;
    padding: 0.25rem 0.7rem;
    cursor: pointer;
    transition:
      background 0.15s ease,
      color 0.15s ease,
      transform 0.12s ease;
  }
  .tag-chip:hover {
    background: rgba(var(--accent-rgb), 0.22);
    color: var(--text);
    transform: translateY(-1px);
  }
  .personal-tag-group {
    padding-bottom: 0.75rem;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }
  .tag-empty {
    margin: 0.35rem 0 0;
  }
  .tag-chip.personal-tag-chip {
    background: rgba(var(--accent-rgb), 0.14);
    color: var(--accent-soft);
    border: 1px solid rgba(var(--accent-rgb), 0.26);
  }
  .tag-chip.personal-tag-chip:hover {
    background: rgba(var(--accent-rgb), 0.24);
  }
  .tag-chip.add-tag-chip {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    background: transparent;
    color: var(--muted);
    border: 1px dashed rgba(255, 255, 255, 0.16);
  }
  .tag-chip.add-tag-chip:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.05);
  }
  .personal-tag-edit {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    cursor: default;
  }
  .personal-tag-edit .cc-count {
    font-size: 10px;
    font-weight: 650;
    opacity: 0.72;
    font-variant-numeric: tabular-nums;
  }
  .tag-remove-btn {
    display: inline-flex;
    align-items: center;
    background: transparent;
    border: 0;
    padding: 0;
    color: var(--muted);
    cursor: pointer;
  }
  .tag-remove-btn:hover {
    color: var(--danger);
  }
  .picker-dialog {
    width: min(460px, 100%);
  }
  .picker-empty {
    margin: 0 0 0.4rem;
  }
  .picker-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin-bottom: 0.5rem;
  }
  .fact {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }
  .fact-label {
    font-size: 10px;
    color: var(--dim);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    font-weight: 650;
  }
  .fact-value {
    font-size: 12.5px;
    color: var(--text-soft);
  }
  .remove-zone {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    flex-wrap: wrap;
    margin-top: 1.2rem;
  }
  .remove-confirm-text {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    flex: 1 1 260px;
    min-width: 0;
  }
  .remove-warning {
    color: #e8bd85;
    font-size: 11.5px;
    line-height: 1.45;
  }
  .text-btn {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    background: transparent;
    border: 0;
    font-size: 11.5px;
    font-weight: 600;
    padding: 0.25rem 0;
  }
  .btn-ghost.danger {
    background: rgba(248, 113, 113, 0.14);
    border-color: rgba(248, 113, 113, 0.3);
    color: #fca5a5;
    font-weight: 650;
  }
  .btn-ghost.danger:hover {
    background: rgba(248, 113, 113, 0.24);
    color: #fecaca;
  }
  .about-side,
  .journey-side,
  .history {
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
  }
  .side-card {
    padding: 1.1rem 1.15rem;
  }
  .facts-list {
    display: flex;
    flex-direction: column;
  }
  .facts-list .fact {
    flex-direction: row;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.42rem 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.05);
  }
  .facts-list .fact:first-child {
    padding-top: 0;
  }
  .facts-list .fact:last-child {
    border-bottom: 0;
    padding-bottom: 0;
  }
  .facts-list .fact-value {
    text-align: right;
    overflow-wrap: anywhere;
  }
  .source-title {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }
  .source-badge {
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--accent-soft);
    background: rgba(var(--accent-rgb), 0.12);
    border: 1px solid rgba(var(--accent-rgb), 0.22);
    border-radius: 999px;
    padding: 0.1rem 0.42rem;
  }
  .source-note {
    margin: 0;
    line-height: 1.5;
  }
  .tl-panel {
    padding: 1.1rem 1.2rem 1.2rem;
  }
  .tl-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin-bottom: 0.9rem;
  }
  .timeline {
    display: flex;
    flex-direction: column;
  }
  .tl-row {
    display: grid;
    grid-template-columns: 78px 18px 1fr;
    gap: 0.45rem;
    padding-bottom: 1.05rem;
  }
  .tl-row:last-child {
    padding-bottom: 0.2rem;
  }
  .tl-date {
    font-size: 11.5px;
    font-weight: 650;
    color: var(--text-soft);
    padding-top: 0.05rem;
    white-space: nowrap;
  }
  .tl-rail {
    position: relative;
    display: flex;
    justify-content: center;
  }
  .tl-rail::before {
    content: "";
    position: absolute;
    top: 0.55rem;
    bottom: -1.1rem;
    width: 2px;
    background: var(--line);
  }
  .tl-row:last-child .tl-rail::before {
    display: none;
  }
  .tl-dot {
    position: relative;
    z-index: 1;
    width: 10px;
    height: 10px;
    border-radius: 999px;
    background: #59616f;
    margin-top: 0.3rem;
    box-shadow: 0 0 0 3px var(--panel);
  }
  .tl-dot.hl {
    background: var(--accent-soft);
    box-shadow:
      0 0 0 3px var(--panel),
      0 0 0 5px rgba(var(--accent-rgb), 0.14);
  }
  .tl-row.finished .tl-dot.hl {
    background: #34d399;
    box-shadow:
      0 0 0 3px var(--panel),
      0 0 0 5px rgba(52, 211, 153, 0.14);
  }
  .tl-body {
    min-width: 0;
    padding-bottom: 0.2rem;
  }
  .tl-line {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 0.45rem;
  }
  .tl-row.highlight .tl-event {
    color: var(--accent-soft);
  }
  .tl-row.finished .tl-event {
    color: #34d399;
  }
  .tl-event {
    font-size: 13px;
    font-weight: 700;
    color: var(--text);
  }
  .tl-subject {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-soft);
  }
  .tl-target {
    font-size: 11px;
    font-weight: 650;
    background: rgba(var(--accent-rgb), 0.15);
    border: 1px solid rgba(var(--accent-rgb), 0.3);
    color: var(--accent-soft);
    border-radius: 8px;
    padding: 0.12rem 0.5rem;
  }
  .tl-row.finished .tl-target {
    background: rgba(52, 211, 153, 0.15);
    border-color: rgba(52, 211, 153, 0.3);
    color: #6ee7b7;
  }
  .tl-check {
    color: #34d399;
    font-weight: 700;
  }
  .tl-note {
    color: var(--text-soft);
    font-size: 12px;
    line-height: 1.5;
    margin: 0.4rem 0 0;
    padding: 0.45rem 0.6rem;
    border-left: 2px solid rgba(var(--accent-rgb), 0.35);
    border-radius: 0 10px 10px 0;
    background: rgba(255, 255, 255, 0.035);
    white-space: pre-wrap;
  }
  .tl-time {
    color: var(--dim);
    font-size: 10px;
    margin-top: 0.25rem;
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }
  .tl-confirm {
    color: #f0b0b0;
  }
  .no-session {
    padding: 0.4rem 0 0.2rem;
  }
  .side-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin-bottom: 0.65rem;
  }
  .text-btn {
    cursor: default;
  }
  .kv {
    display: flex;
    justify-content: space-between;
    gap: 1rem;
    font-size: 12px;
    padding: 0.28rem 0;
  }
  .review-editor {
    padding: 1.2rem 1.25rem;
  }
  .rate-row {
    display: flex;
    align-items: center;
    gap: 0.85rem;
    flex-wrap: wrap;
    margin: 1rem 0 0.85rem;
  }
  .review-area {
    resize: vertical;
    line-height: 1.6;
    font-size: 13px;
    min-height: 150px;
  }
  .review-foot-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.9rem;
    flex-wrap: wrap;
    margin-top: 0.85rem;
  }
  .spoiler-check {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 12px;
    color: var(--text-soft);
    cursor: pointer;
  }
  .spoiler-check input {
    accent-color: var(--accent);
    width: 16px;
    height: 16px;
  }
  .history-item {
    padding: 0.8rem 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }
  .history-item:last-child {
    border-bottom: 0;
    padding-bottom: 0;
  }
  .history-text {
    display: block;
    width: 100%;
    text-align: left;
    background: transparent;
    border: 0;
    padding: 0;
    font-family: inherit;
    color: var(--text-soft);
    font-size: 12px;
    line-height: 1.55;
    margin: 0.45rem 0 0;
    white-space: pre-wrap;
  }
  .children-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(104px, 1fr));
    gap: 1.1rem 0.75rem;
    margin-top: 1.1rem;
  }
  .child-card {
    min-width: 0;
  }
  .child-card.reorderable {
    cursor: grab;
    border-radius: 14px;
  }
  .child-card.dragging {
    opacity: 0.45;
  }
  .child-card.drag-over {
    outline: 2px dashed rgba(var(--accent-rgb), 0.7);
    outline-offset: 4px;
  }
  .child-card.dimmed .child-poster-btn :global(.poster) {
    opacity: 0.45;
  }
  .child-poster-btn {
    position: relative;
    display: block;
    width: 100%;
    background: transparent;
    border: 0;
    padding: 0;
  }
  .done-badge,
  .next-badge {
    position: absolute;
    left: 8px;
    bottom: 8px;
    display: inline-flex;
    align-items: center;
    gap: 0.2rem;
    font-size: 10px;
    font-weight: 700;
    border-radius: 999px;
    padding: 0.18rem 0.5rem;
    backdrop-filter: blur(6px);
  }
  .done-badge {
    background: rgba(15, 17, 21, 0.78);
    color: #6fd3bf;
  }
  .next-badge {
    background: var(--accent);
    color: var(--on-accent);
  }
  .child-title {
    margin-top: 0.55rem;
    font-size: 12.5px;
    font-weight: 650;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .child-meta {
    font-size: 11px;
    color: var(--muted);
    margin-top: 0.15rem;
  }
  .child-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
    margin-top: 0.55rem;
  }
  .mini-btn {
    background: transparent;
    color: var(--muted);
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 10px;
    padding: 0.32rem 0.55rem;
    font-size: 10px;
    font-weight: 550;
  }
  .mini-btn:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.05);
  }
  /* dialogs */
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 80;
    background: rgba(6, 8, 11, 0.66);
    backdrop-filter: blur(3px);
    display: grid;
    place-items: center;
    padding: max(1rem, env(safe-area-inset-top, 0px)) max(1rem, env(safe-area-inset-right, 0px))
      max(1rem, env(safe-area-inset-bottom, 0px)) max(1rem, env(safe-area-inset-left, 0px));
  }
  .dialog {
    width: min(440px, 100%);
    background: var(--panel);
    padding: 1.1rem;
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.5);
  }
  .dialog-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 0.4rem;
  }
  .dialog h3 {
    font-size: 15px;
    font-weight: 700;
    margin: 0;
  }
  .icon-btn {
    background: transparent;
    border: 0;
    color: var(--muted);
    padding: 0.25rem;
    border-radius: 8px;
  }
  .icon-btn:hover {
    color: var(--text);
    background: var(--chip);
  }
  .dialog-desc {
    margin: 0 0 0.9rem;
    line-height: 1.45;
  }
  .dialog-label {
    font-size: 10.5px;
    font-weight: 650;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    margin: 0.8rem 0 0.4rem;
  }
  .season-picker {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }
  .dialog .input-dark {
    font-size: 13px;
  }

  .full {
    width: 100%;
  }
  .dialog-foot {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 1rem;
  }

  /* edit metadata dialog */
  .edit-dialog {
    width: min(680px, 100%);
    max-height: calc(100vh - 2rem);
    max-height: calc(100dvh - 2rem);
    overflow-y: auto;
  }
  .edit-grid {
    display: grid;
    grid-template-columns: 120px minmax(0, 1fr);
    gap: 1rem;
    align-items: start;
  }
  .edit-preview {
    min-width: 0;
  }
  .edit-preview-label {
    display: block;
    text-align: center;
    color: var(--dim);
    font-size: 10px;
    margin-top: 0.45rem;
  }
  .edit-fields {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.65rem 0.75rem;
    min-width: 0;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-size: 11px;
    color: var(--muted);
    font-weight: 600;
    min-width: 0;
  }
  .field em {
    font-style: normal;
    font-weight: 400;
    color: var(--dim);
  }
  .field .input-dark {
    font-size: 12.5px;
    padding: 0.55rem 0.7rem;
  }
  .field textarea.input-dark {
    resize: vertical;
    line-height: 1.5;
  }
  .edit-span {
    grid-column: 1 / -1;
  }
  .season-form {
    display: grid;
    grid-template-columns: 110px minmax(0, 1fr) 110px;
    gap: 0.65rem;
  }
  .child-form {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 140px;
    gap: 0.65rem;
    align-items: start;
  }
  .picker-divider {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    margin: 0.95rem 0 0.15rem;
    color: var(--dim);
    font-size: 10.5px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
  .picker-divider::before,
  .picker-divider::after {
    content: "";
    flex: 1;
    height: 1px;
    background: rgba(255, 255, 255, 0.08);
  }
  @media (max-width: 560px) {
    .season-form,
    .child-form {
      grid-template-columns: 1fr;
    }
  }
  .edit-foot {
    align-items: center;
    flex-wrap: wrap;
  }
  .edit-foot-actions {
    display: flex;
    gap: 0.5rem;
    margin-left: auto;
  }
  .reset-btn {
    color: #e8bd85;
  }
  .edited-note {
    color: #e8bd85;
    font-size: 11px;
    line-height: 1.45;
    margin: 0.65rem 0 0;
  }
  @media (max-width: 560px) {
    .edit-grid {
      grid-template-columns: 1fr;
    }
    .edit-preview {
      width: 104px;
      margin: 0 auto;
    }
    .edit-fields {
      grid-template-columns: 1fr;
    }
    .edit-foot-actions {
      width: 100%;
      justify-content: flex-end;
    }
  }

  /* collection/tag pickers & children management */
  .children-tab {
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
    margin-top: 1.1rem;
  }
  .children-tab .children-grid {
    margin-top: 0;
  }
  .manage-panel {
    padding: 0.95rem 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
  }
  .manage-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }
  .seasons-title {
    display: flex;
    align-items: baseline;
    gap: 0.45rem;
    flex-wrap: wrap;
  }
  .manage-row {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
    align-items: center;
  }
  .manage-row .btn-amber {
    padding: 0.55rem 0.9rem;
    font-size: 12px;
    white-space: nowrap;
  }
  .manage-hint {
    color: var(--dim);
    font-size: 10.5px;
    line-height: 1.45;
    margin: 0;
  }
  .empty-children {
    padding: 1.7rem 1.2rem;
    text-align: center;
  }
  .mini-btn.danger {
    color: #f0b0b0;
    background: rgba(248, 113, 113, 0.1);
    border-color: rgba(248, 113, 113, 0.22);
  }
  .mini-btn.danger:hover {
    color: #fecaca;
    background: rgba(248, 113, 113, 0.2);
  }
  .mini-btn:disabled {
    opacity: 0.55;
    cursor: default;
  }
</style>
