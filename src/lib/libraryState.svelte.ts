/** Session-level Library view state so navigating into a detail view and back
 *  restores the active search, filters, sort and layout. */
export const libraryState = $state({
  kind: "all",
  status: "any",
  sort: "recent",
  view: "grid" as "grid" | "list",
  favOnly: false,
  q: "",
  collectionId: null as string | null,
  metaTag: null as string | null,
  metaTagKind: null as string | null,
  personalTag: null as string | null,
});
