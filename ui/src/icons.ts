import {
  ArrowDown,
  ArrowRight,
  ArrowUp,
  Check,
  ChevronRight,
  Clock,
  Copy,
  Ellipsis,
  FilePen,
  Folder,
  GitBranch,
  GitMerge,
  HardDrive,
  History,
  Info,
  Leaf,
  Link,
  Lock,
  LockOpen,
  Minus,
  Monitor,
  Pencil,
  Plus,
  RefreshCw,
  Save,
  Search,
  SkipForward,
  Square,
  TriangleAlert,
  Undo2,
  User,
  X,
  createElement,
  type IconNode,
} from "lucide";
import cnFlag from "./flags/cn.svg?raw";
import gbFlag from "./flags/gb.svg?raw";
import viFlag from "./flags/vn.svg?raw";

export type Glyph =
  | "folder"
  | "plus"
  | "minus"
  | "refresh"
  | "down"
  | "up"
  | "lock"
  | "unlock"
  | "alert"
  | "branch"
  | "check"
  | "chevron"
  | "x"
  | "user"
  | "link"
  | "search"
  | "info"
  | "clock"
  | "pencil"
  | "merge"
  | "switch"
  | "drive"
  | "save"
  | "skip"
  | "monitor"
  | "undo"
  | "more"
  | "file"
  | "history";

const glyphs: Record<Glyph, IconNode> = {
  folder: Folder,
  plus: Plus,
  minus: Minus,
  refresh: RefreshCw,
  down: ArrowDown,
  up: ArrowUp,
  lock: Lock,
  unlock: LockOpen,
  alert: TriangleAlert,
  branch: GitBranch,
  check: Check,
  chevron: ChevronRight,
  x: X,
  user: User,
  link: Link,
  search: Search,
  info: Info,
  clock: Clock,
  pencil: Pencil,
  merge: GitMerge,
  switch: ArrowRight,
  drive: HardDrive,
  save: Save,
  skip: SkipForward,
  monitor: Monitor,
  undo: Undo2,
  more: Ellipsis,
  file: FilePen,
  history: History,
};

function draw(node: IconNode) {
  const svg = createElement(node, { "aria-hidden": "true" });
  svg.removeAttribute("width");
  svg.removeAttribute("height");
  return svg;
}

export function glyph(name: Glyph) {
  return draw(glyphs[name]).outerHTML;
}

export function brandIcon() {
  return draw(Leaf).outerHTML;
}

export function captionIcon(icon: "min" | "max" | "restore" | "close") {
  const node = icon === "min" ? Minus : icon === "max" ? Square : icon === "restore" ? Copy : X;
  const svg = draw(node);
  if (icon === "restore") svg.querySelector("rect")?.classList.add("front");
  return svg.outerHTML;
}

function flag(raw: string) {
  return raw.replace("<svg ", '<svg aria-hidden="true" ');
}

export function flagVi() {
  return flag(viFlag);
}

export function flagCn() {
  return flag(cnFlag);
}

export function flagGb() {
  return flag(gbFlag);
}
