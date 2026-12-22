import Home from "./Home.svelte";
import Library from "./Library.svelte";
import Search from "./Search.svelte";
import Detail from "./Detail.svelte";
import Diary from "./Diary.svelte";
import Stats from "./Stats.svelte";
import Lists from "./Lists.svelte";
import ListDetail from "./ListDetail.svelte";
import Settings from "./Settings.svelte";
import NotFound from "./NotFound.svelte";

export const routes = {
  "/": Home,
  "/library": Library,
  "/search": Search,
  "/media/:id": Detail,
  "/diary": Diary,
  "/stats": Stats,
  "/lists": Lists,
  "/lists/:id": ListDetail,
  "/settings": Settings,
  "*": NotFound,
};
