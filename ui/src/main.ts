import { emitTo, listen } from "@tauri-apps/api/event";
import { currentMonitor, getCurrentWindow, PhysicalPosition, PhysicalSize } from "@tauri-apps/api/window";
import * as api from "./api";
import type { ConflictFile, DiffView, Outcome, Preview, PreviewFile, ProjectNode, PullSource, ShareRow, Snapshot, WorkFile } from "./api";
import { clearCode, codeLines, flushCode, mountCode } from "./codeview";
import appIcon from "../../GitOnLAN.png";
import { fileMark } from "./fileicon";
import { captionIcon, flagCn, flagGb, flagVi, glyph, type Glyph } from "./icons";

type Tab = "changes" | "history" | "shares";
type Tone = "ok" | "info" | "warn" | "bad";
type NoticeAction = "" | "conflicts" | "rename" | "pull" | "shares";
type Msg = { key: string; args: string[] };
type Pin = { id: string; text: string; action: NoticeAction; tone: Tone; icon: Glyph };
type ToastItem = { id: number; parts: Msg[]; action: NoticeAction; tone: Tone; icon: Glyph; timer: number };

function storedTree() {
  try {
    return localStorage.getItem("gitonlan.fileTree") !== "flat";
  } catch {
    return true;
  }
}

const ui = {
  tab: "changes" as Tab,
  form: { kind: "feature", summary: "", part: "", changed: "", reason: "" },
  file: "",
  commit: "",
  commitFile: "",
  share: "",
  picked: new Set<string>(),
  pushing: new Set<string>(),
  filter: "",
  split: 0.33,
  fileTree: storedTree(),
  shut: new Set<string>(),
  busy: false,
  filesLoading: false,
  historyLoading: false,
  histFilesLoading: false,
  diffLoading: false,
  historyFor: "",
  histFilesFor: "",
  cancellable: false,
  foot: "",
  toasts: [] as ToastItem[],
  dismissed: new Set<string>(),
  renameAsked: new Set<string>(),
  snap: null as Snapshot | null,
  history: [] as api.HistoryRow[],
  histFiles: [] as WorkFile[],
  diff: null as DiffView | null,
  diffKey: "",
  conflicts: [] as ConflictFile[],
  conflictKind: "merge",
  conflictChoices: new Map<string, string>(),
  conflictGate: null as number | null,
  editing: false,
  editText: "",
  editBase: "",
  editPath: "",
  layers: 0,
  maximized: false,
  update: false,
};

let dirty = false;
let snapSerial = 0;
let historySerial = 0;
let detailSerial = 0;
let workDiffKey = "";
let workDiffGen = 0;
let commitRefresh = false;

const appNode = () => document.getElementById("app")!;
const popNode = () => document.getElementById("pop")!;

function el<K extends keyof HTMLElementTagNameMap>(tag: K, className = "", text?: string) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text != null) node.textContent = text;
  return node;
}

function bone(kind = "") {
  return el("span", kind ? `bone ${kind}` : "bone");
}

function skeletonFileRows(count: number) {
  const frag = document.createDocumentFragment();
  for (let i = 0; i < count; i += 1) {
    const row = el("div", "row sk");
    row.setAttribute("aria-hidden", "true");
    const pill = bone("pill");
    const path = bone("path");
    row.append(bone("ico"), path, pill);
    frag.append(row);
  }
  return frag;
}

function skeletonCommits(count: number) {
  const frag = document.createDocumentFragment();
  for (let i = 0; i < count; i += 1) {
    const row = el("div", "commit sk");
    row.setAttribute("aria-hidden", "true");
    row.append(bone("title"), bone("meta"));
    frag.append(row);
  }
  return frag;
}

function skeletonMessage() {
  const box = el("div", "message sk");
  box.setAttribute("aria-hidden", "true");
  box.append(bone("title"), bone("bar"), bone("short"), bone("meta"));
  return box;
}

function skeletonCodeHead() {
  const head = el("div", "code-head sk");
  head.setAttribute("aria-hidden", "true");
  head.append(bone("pill"), bone("path"));
  return head;
}

function skeletonDiff() {
  const box = el("div", "diff-sk");
  box.setAttribute("aria-hidden", "true");
  for (let i = 0; i < 8; i += 1) box.append(bone("bar"));
  return box;
}

function diffWaiting() {
  return !ui.diff && (ui.diffLoading || ui.filesLoading);
}

function fmt(text: string, args: string[] = []) {
  let out = text ?? "";
  for (let i = args.length - 1; i >= 0; i -= 1) out = out.replaceAll(`{${i}}`, args[i]);
  return out;
}

function s(): Record<string, string> {
  return ui.snap?.strings ?? {};
}

function current(): Snapshot {
  if (!ui.snap) throw new Error("snapshot");
  return ui.snap;
}

function mid(text: string, max = 48) {
  if (text.length <= max) return text;
  const keep = Math.floor((max - 1) / 2);
  return `${text.slice(0, keep)}…${text.slice(text.length - keep)}`;
}

let titleWatch: ResizeObserver | null = null;

function fitTitlePath(node: HTMLElement) {
  const full = node.dataset.full || "";
  const copy = node.parentElement;
  if (!full || !copy) return;
  node.style.width = "";
  node.textContent = full;
  const limit = copy.clientWidth;
  if (limit < 8 || node.scrollWidth <= limit + 1) return;
  let lo = 1;
  let hi = full.length - 1;
  let best = 1;
  while (lo <= hi) {
    const count = (lo + hi) >> 1;
    node.style.width = `${limit}px`;
    node.textContent = mid(full, count);
    if (node.scrollWidth <= limit + 1) {
      best = count;
      lo = count + 1;
    } else hi = count - 1;
  }
  node.style.width = "";
  node.textContent = mid(full, best);
}

function watchTitlePath() {
  titleWatch?.disconnect();
  titleWatch = null;
  const path = document.querySelector<HTMLElement>(".project-path[data-full]");
  const bar = document.querySelector(".top");
  if (!path || !bar) return;
  const fit = () => fitTitlePath(path);
  fit();
  titleWatch = new ResizeObserver(fit);
  titleWatch.observe(bar);
  void document.fonts.ready.then(() => {
    if (path.isConnected) fitTitlePath(path);
  });
}

function hostOf(share: string) {
  const text = share.replaceAll("\\", "/").replace(/^\/\/\?\/UNC\//i, "//");
  const unc = text.match(/^\/\/([^/]+)/);
  if (unc) return unc[1];
  return text.split("/").filter(Boolean)[0] || share;
}

function langMark(code: string) {
  if (code === "zh-CN") return "中";
  if (code === "en") return "EN";
  return "VI";
}

function statusText(status: string) {
  if (status === "added") return s()["changes.added"];
  if (status === "deleted") return s()["changes.deleted"];
  if (status === "conflict") return s()["changes.conflict"];
  return s()["changes.modified"];
}

function explain(err: unknown) {
  let body: api.CmdError = {};
  if (typeof err === "string") {
    try { body = JSON.parse(err) as api.CmdError; } catch { body = { detail: err }; }
  } else if (err instanceof Error) {
    body = { detail: err.message };
  } else if (err && typeof err === "object") {
    const raw = err as api.CmdError & { message?: string };
    body = { key: raw.key, args: raw.args, detail: raw.detail || raw.message || "" };
  }
  const text = body.key ? fmt(s()[body.key] || body.key, body.args || []) : s()["err.unknown"] || "Error";
  return { text, detail: body.detail || "", key: body.key || "" };
}

function compose() {
  const summary = ui.form.summary.trim();
  if (!summary) return "";
  const labels: Record<string, string> = {
    feature: "form.type.feature",
    fix: "form.type.fix",
    ui: "form.type.ui",
    other: "form.type.other",
  };
  const lines = [`[${s()[labels[ui.form.kind]]}] ${summary}`];
  const extra: string[] = [];
  const add = (key: string, value: string) => {
    const trimmed = value.trim();
    if (trimmed) extra.push(`${s()[key]}: ${trimmed}`);
  };
  add("msg.part", ui.form.part);
  add("msg.changed", ui.form.changed);
  add("msg.reason", ui.form.reason);
  if (extra.length) lines.push("", ...extra);
  return lines.join("\n");
}

function onMain(snap: Snapshot) {
  return snap.repo.hasCommit && snap.repo.branch === "main" && !snap.repo.foreign && !snap.repo.detached && !snap.repo.missingMain;
}

function canSend(snap: Snapshot) {
  if (ui.busy || ui.filesLoading || snap.repo.foreign || snap.repo.detached || snap.repo.conflict || !snap.repo.hasCommit) return false;
  if (!snap.author.trim() || !ui.form.summary.trim()) return false;
  return snap.files.length > 0;
}

function sendLabel(snap: Snapshot) {
  if (snap.repo.branch && snap.repo.branch !== "main") return fmt(s()["form.save_branch"], [snap.repo.branch]);
  return fmt(s()["form.send"], [snap.author || "…"]);
}

function outcomeText(item: Outcome | undefined) {
  if (!item) return s()["shares.dash"];
  const keys: Record<string, string> = {
    pushed: "shares.push.ok",
    unreachable: "shares.push.unreachable",
    newer: "shares.push.newer",
    empty: "shares.push.empty",
    missing: "shares.push.missing",
    occupied: "shares.push.occupied",
    unrelated: "shares.push.unrelated",
    locked: "shares.push.locked",
    cancelled: "shares.push.cancelled",
    failed: "shares.push.failed",
  };
  return s()[keys[item.kind]] || s()["err.unknown"];
}

function relationText(row: ShareRow) {
  if (!row.relation) return s()["shares.dash"];
  const keys: Record<string, string> = {
    match: "shares.rel.match",
    newer: "shares.rel.newer",
    local: "shares.rel.local",
    diverged: "shares.rel.diverged",
    empty: "shares.rel.empty",
    unrelated: "shares.rel.unrelated",
    occupied: "shares.rel.occupied",
  };
  return s()[keys[row.relation]] || row.relation;
}

type ListedShare = ShareRow & { pending: boolean };

function blankShare(url: string): ListedShare {
  return {
    url,
    host: hostOf(url),
    reachable: false,
    presence: "",
    relation: "",
    olderThan: "",
    lockMachine: "",
    lockUser: "",
    lockStarted: "",
    summary: "",
    author: "",
    when: "",
    oid: "",
    pending: true,
  };
}

function shareRows(snap: Snapshot): ListedShare[] {
  const known = new Map(snap.rows.map((row) => [row.url, row]));
  return snap.shares.map((url) => {
    const row = known.get(url);
    if (!snap.probed || !row) return blankShare(url);
    return { ...row, host: row.host || hostOf(url), pending: false };
  });
}

function pins(snap: Snapshot): Pin[] {
  const all = collectPins(snap);
  const live = new Set(all.map((pin) => pin.id));
  for (const id of ui.dismissed) if (!live.has(id)) ui.dismissed.delete(id);
  return all.filter((pin) => !ui.dismissed.has(pin.id));
}

function collectPins(snap: Snapshot): Pin[] {
  const out: Pin[] = [];
  if (!snap.gitPresent) out.push({ id: "no-git", text: s()["err.no_git"], action: "", tone: "bad", icon: "alert" });
  if (snap.repo.conflict) {
    out.push({
      id: `conflict:${snap.repo.conflict}:${snap.repo.conflictCount}`,
      text: fmt(s()["status.merge_incomplete"], [String(snap.repo.conflictCount)]),
      action: "conflicts",
      tone: "bad",
      icon: "merge",
    });
  }
  if (snap.repo.foreign) out.push({ id: "foreign", text: s()["status.foreign"], action: "", tone: "bad", icon: "alert" });
  if (snap.repo.missingMain) {
    out.push({
      id: `no-main:${snap.repo.branch}`,
      text: fmt(s()["status.no_main"], [snap.repo.branch]),
      action: "rename",
      tone: "warn",
      icon: "branch",
    });
  }
  if (snap.repo.detached) out.push({ id: "detached", text: s()["status.detached"], action: "", tone: "warn", icon: "branch" });
  if (snap.repo.hasCommit && !snap.author.trim()) out.push({ id: "author", text: s()["status.need_author"], action: "", tone: "warn", icon: "user" });
  if (snap.repo.hasCommit && !snap.repo.detached && !snap.repo.missingMain && snap.repo.branch && snap.repo.branch !== "main") {
    out.push({
      id: `branch:${snap.repo.branch}`,
      text: fmt(s()["status.on_branch"], [snap.repo.branch]),
      action: "",
      tone: "info",
      icon: "branch",
    });
  }
  if (snap.repo.hasCommit && snap.shares.length === 0) out.push({ id: "no-share", text: s()["status.no_share"], action: "shares", tone: "info", icon: "drive" });
  if (snap.incoming && snap.incoming > 0) {
    out.push({
      id: `incoming:${snap.incoming}:${snap.incomingAuthor}`,
      text: snap.incomingAuthor
        ? fmt(s()["status.incoming_of"], [String(snap.incoming), snap.incomingAuthor])
        : fmt(s()["status.incoming"], [String(snap.incoming)]),
      action: "pull",
      tone: "info",
      icon: "down",
    });
  }
  for (const row of snap.rows) {
    if (row.presence === "missing") {
      out.push({
        id: `missing:${row.url}`,
        text: s()["status.missing_share"],
        action: "shares",
        tone: "bad",
        icon: "drive",
      });
      continue;
    }
    if (row.presence === "denied") {
      out.push({
        id: `denied:${row.url}`,
        text: s()["status.denied_share"],
        action: "shares",
        tone: "bad",
        icon: "alert",
      });
      continue;
    }
    if (row.relation === "occupied") {
      out.push({
        id: `occupied:${row.url}`,
        text: s()["status.occupied_share"],
        action: "shares",
        tone: "warn",
        icon: "drive",
      });
      continue;
    }
    if (row.relation !== "empty") continue;
    out.push({
      id: `empty:${row.url}`,
      text: row.host.trim() ? fmt(s()["status.empty_share"], [row.host.trim()]) : s()["attach.empty"],
      action: "shares",
      tone: "warn",
      icon: "drive",
    });
  }
  if (snap.probed && !snap.reachedAny && snap.shares.length > 0) out.push({ id: "no-probe", text: s()["status.no_probe"], action: "shares", tone: "warn", icon: "alert" });
  return out;
}

function footLine(snap: Snapshot) {
  if (ui.busy && ui.foot) return ui.foot;
  if (snap.watchWhen) return fmt(s()["shares.last_read"], [snap.watchWhen]);
  return s()["foot.never"];
}

function footBar(snap: Snapshot) {
  const node = el("footer", "foot");
  node.append(el("span", "foot-text", footLine(snap)));
  if (ui.busy && ui.cancellable) {
    node.append(button("btn foot-cancel", s()["common.cancel"], () => { void api.cancelWork(); }, false, "x"));
  }
  return node;
}

function render() {
  if (ui.layers > 0) {
    dirty = true;
    return;
  }
  dirty = false;
  paint();
}

function paint() {
  const focus = (document.activeElement as HTMLElement | null)?.dataset.focus || "";
  const active = document.activeElement;
  const caret = active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement ? active.selectionStart : null;
  const scrolls = new Map<string, number>();
  document.querySelectorAll<HTMLElement>("[data-scroll]").forEach((node) => {
    if (node.dataset.scroll) scrolls.set(node.dataset.scroll, node.scrollTop);
  });
  closePop();
  appNode().replaceChildren(build());
  flushCode();
  if (focus) {
    const next = document.querySelector<HTMLInputElement | HTMLTextAreaElement>(`[data-focus="${CSS.escape(focus)}"]`);
    next?.focus();
    if (next && caret != null) next.setSelectionRange(caret, caret);
  }
  scrolls.forEach((top, key) => {
    const node = document.querySelector<HTMLElement>(`[data-scroll="${CSS.escape(key)}"]`);
    if (node) node.scrollTop = top;
  });
  watchTitlePath();
  syncToasts();
}

function build() {
  const snap = ui.snap;
  const root = el("div", "app");
  if (!snap) return root;
  root.append(rail(snap), workspace(snap));
  return root;
}

function rail(snap: Snapshot) {
  const node = el("aside", "rail");
  const mark = el("div", "mark");
  const logo = document.createElement("img");
  logo.src = appIcon;
  logo.alt = "";
  logo.draggable = false;
  mark.append(logo);
  node.append(mark);
  if (snap.repo.hasCommit) {
    node.append(nav("changes", glyph("file"), s()["tab.changes"]), nav("history", glyph("history"), s()["tab.history"]), nav("shares", glyph("drive"), s()["tab.shares"]));
  }
  node.append(el("div", "grow"));
  if (snap.version) node.append(el("div", "rail-version", snap.version));
  if (ui.update) {
    const update = el("button", "rail-update", s()["app.update"]);
    update.type = "button";
    update.addEventListener("click", () => {
      void api.openAppRelease().catch(() => undefined);
    });
    node.append(update);
  }
  const lang = el("button", "langbtn", langMark(snap.language));
  lang.type = "button";
  lang.addEventListener("click", () => languagePop(lang));
  node.append(lang);
  return node;
}

function nav(tab: Tab, icon: string, label: string) {
  const button = el("button", ui.tab === tab ? "navbtn on" : "navbtn");
  button.type = "button";
  button.title = label;
  button.innerHTML = icon;
  button.addEventListener("click", () => { void showTab(tab); });
  return button;
}

function workspace(snap: Snapshot) {
  const node = el("div", "workspace");
  node.append(header(snap));
  const notes = pins(snap);
  if (notes.length) node.append(bannerStack(notes));
  const stage = el("div", "stage");
  stage.append(snap.repo.hasCommit ? mainView(snap) : welcome(snap));
  node.append(stage, footBar(snap));
  return node;
}

function header(snap: Snapshot) {
  const node = el("header", "top");
  node.dataset.tauriDragRegion = "deep";
  const titles = el("div", "titles");
  titles.dataset.tauriDragRegion = "false";
  titles.tabIndex = 0;
  titles.setAttribute("role", "button");
  const copy = el("div", "title-copy");
  const path = el("div", "project-path", snap.projectPath || s()["welcome.need_folder"]);
  if (snap.projectPath) path.dataset.full = snap.projectPath;
  copy.append(el("div", "project-name", snap.projectName || s()["app.title"]), path);
  const caret = el("span", "caret");
  caret.setAttribute("aria-hidden", "true");
  titles.append(copy, caret);
  if (snap.projectPath) titles.title = snap.projectPath;
  bindTitle(titles, () => { if (!ui.busy) folderPop(titles); });
  const tools = el("div", "tools");
  const row = el("div", "tool-row");
  row.append(branchChip(snap), windowButtons());
  tools.append(row);
  node.append(titles, el("div", "title-gap"), tools);
  return node;
}

function branchChip(snap: Snapshot) {
  const button = el("button", "chip mono");
  button.type = "button";
  button.append(chipIcon("branch"), el("span", "label", snap.repo.branch || s()["toolbar.branch"]));
  button.disabled = ui.busy || !snap.repo.hasCommit || snap.repo.foreign;
  button.addEventListener("click", () => { void branchDialog(); });
  return button;
}

function bindTitle(node: HTMLElement, open: () => void) {
  node.addEventListener("mousedown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    const x = event.clientX;
    const y = event.clientY;
    let dragged = false;
    const end = () => {
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
    };
    const move = (ev: MouseEvent) => {
      if (dragged || Math.hypot(ev.clientX - x, ev.clientY - y) < 4) return;
      dragged = true;
      end();
      void getCurrentWindow().startDragging();
    };
    const up = () => {
      const wasDrag = dragged;
      end();
      if (!wasDrag) open();
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  });
  node.addEventListener("keydown", (event) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      open();
    }
  });
}

function windowButtons() {
  const node = el("div", "winbtns");
  node.dataset.tauriDragRegion = "false";
  node.append(winButton("min", s()["window.min"], "min", () => { void getCurrentWindow().minimize(); }));
  node.append(winButton("max", ui.maximized ? s()["window.restore"] : s()["window.max"], ui.maximized ? "restore" : "max", () => { void getCurrentWindow().toggleMaximize(); }));
  const close = winButton("close", s()["common.close"], "close", () => { void getCurrentWindow().close(); });
  close.classList.add("close");
  node.append(close);
  return node;
}

function winButton(id: string, label: string, icon: "min" | "max" | "restore" | "close", on: () => void) {
  const button = el("button", "winbtn");
  button.type = "button";
  button.dataset.win = id;
  button.dataset.tauriDragRegion = "false";
  button.title = label;
  button.setAttribute("aria-label", label);
  button.innerHTML = captionIcon(icon);
  button.addEventListener("click", on);
  return button;
}

function bannerStack(notes: Pin[]) {
  const stack = el("div", "banners");
  for (const note of notes) {
    stack.append(noteBar("banner", note.text, note.tone, note.icon, note.action, () => { void bannerAct(note.action); }, () => {
      ui.dismissed.add(note.id);
      render();
    }));
  }
  return stack;
}

function actionLabel(action: NoticeAction) {
  if (action === "conflicts") return s()["status.handle_conflicts"];
  if (action === "rename") return s()["status.rename_main"];
  if (action === "pull") return s()["status.view_new"];
  if (action === "shares") return s()["status.view_shares"];
  return "";
}

function actionIcon(action: NoticeAction): Glyph {
  if (action === "conflicts") return "merge";
  if (action === "rename") return "pencil";
  if (action === "pull") return "down";
  return "drive";
}

function noteBar(className: string, text: string, tone: Tone, icon: Glyph, action: NoticeAction, onAction: () => void, onClose: () => void) {
  const node = el("div", `${className} tone-${tone}`);
  const mark = el("span", "ico");
  mark.innerHTML = glyph(icon);
  node.append(mark, el("span", "msg", text));
  const label = actionLabel(action);
  if (label) {
    const act = button("btn", label, onAction, false, actionIcon(action));
    act.dataset.act = action;
    node.append(act);
  }
  node.append(dismissBtn(s()["common.close"], onClose));
  return node;
}

function dismissBtn(label: string, on: () => void) {
  const node = el("button", "note-x");
  node.type = "button";
  node.title = label;
  node.setAttribute("aria-label", label);
  node.innerHTML = glyph("x");
  node.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    on();
  });
  return node;
}

let toastSeq = 0;

function toast(parts: Msg[], tone: Tone, icon: Glyph, action: NoticeAction = "") {
  while (ui.toasts.length >= 4) {
    const old = ui.toasts.shift();
    if (old) window.clearTimeout(old.timer);
  }
  const item: ToastItem = { id: ++toastSeq, parts, tone, icon, action, timer: 0 };
  ui.toasts.push(item);
  armToast(item, action ? 9000 : 6000);
  syncToasts();
}

function armToast(item: ToastItem, ms: number) {
  window.clearTimeout(item.timer);
  item.timer = window.setTimeout(() => dismissToast(item.id), ms);
}

function dismissToast(id: number) {
  const index = ui.toasts.findIndex((item) => item.id === id);
  if (index < 0) return;
  window.clearTimeout(ui.toasts[index].timer);
  ui.toasts.splice(index, 1);
  syncToasts();
}

function clearNotices() {
  for (const item of ui.toasts) window.clearTimeout(item.timer);
  ui.toasts = [];
  ui.dismissed.clear();
  syncToasts();
}

function msgText(parts: Msg[]) {
  return parts.map((part) => fmt(s()[part.key] || part.key, part.args)).join(" ");
}

function syncToasts() {
  const host = document.getElementById("toasts");
  if (!host) return;
  const wanted = new Set(ui.toasts.map((item) => String(item.id)));
  host.querySelectorAll<HTMLElement>("[data-toast]").forEach((node) => {
    if (!node.dataset.toast || !wanted.has(node.dataset.toast)) node.remove();
  });
  for (const item of ui.toasts) {
    const node = host.querySelector<HTMLElement>(`[data-toast="${item.id}"]`);
    if (node) fillToast(node, item);
    else host.append(toastNode(item));
  }
}

function fillToast(node: HTMLElement, item: ToastItem) {
  const text = msgText(item.parts);
  const msg = node.querySelector(".msg");
  if (msg && msg.textContent !== text) msg.textContent = text;
  const action = node.querySelector<HTMLButtonElement>("[data-act]");
  const label = actionLabel(item.action);
  const lbl = action?.querySelector(".lbl");
  if (lbl && label && lbl.textContent !== label) lbl.textContent = label;
}

function toastNode(item: ToastItem) {
  const node = noteBar("toast", msgText(item.parts), item.tone, item.icon, item.action, () => {
    dismissToast(item.id);
    void bannerAct(item.action);
  }, () => dismissToast(item.id));
  node.dataset.toast = String(item.id);
  node.addEventListener("mouseenter", () => window.clearTimeout(item.timer));
  node.addEventListener("mouseleave", () => { if (ui.toasts.includes(item)) armToast(item, 4000); });
  return node;
}

async function bannerAct(action: string) {
  if (action === "shares") await showTab("shares");
  else if (action === "pull") await guard(choosePull);
  else if (action === "rename") await renameNow();
  else if (action === "conflicts") await openConflicts();
}

function mainView(snap: Snapshot) {
  if (ui.tab === "history") return historyView();
  if (ui.tab === "shares") return sharesView(snap);
  return changesView(snap);
}

function changesView(snap: Snapshot) {
  const wrap = el("div", "stage");
  const listed = changeFiles(snap);
  const current = listed.find((file) => file.path === ui.file);
  const split = splitPanes(fileList(snap, listed), diffPane(ui.file, current?.status || "", snap));
  const attach = attachBanner(snap);
  const conflict = conflictBanner(snap);
  if (conflict) wrap.append(conflict);
  if (attach) wrap.append(attach);
  wrap.append(split, composer(snap));
  return wrap;
}

function changeFiles(snap: Snapshot): WorkFile[] {
  const files = snap.files.map((file) => ui.conflicts.some((item) => item.path === file.path) ? { ...file, status: "conflict" } : file);
  for (const item of ui.conflicts) {
    if (!files.some((file) => file.path === item.path)) files.push({ path: item.path, status: "conflict" });
  }
  files.sort(byPath);
  return files;
}

function attachBanner(snap: Snapshot) {
  if (!snap.pendingAttach) return null;
  const bar = el("div", "attach-banner");
  const copy = el("div", "attach-copy");
  copy.append(el("p", "", snap.attachShare ? fmt(s()["changes.attach"], [snap.attachShare]) : s()["attach.resume"]));
  if (snap.attachBackup) copy.append(el("p", "note", fmt(s()["attach.backup"], [snap.attachBackup])));
  bar.append(copy);
  if (!snap.files.length && !snap.repo.conflict) {
    bar.append(button("btn", s()["changes.attach.done"], () => { void guard(finishAttachNow); }, ui.busy, "check"));
  }
  bar.append(button("btn", s()["changes.attach.cancel"], () => { void guard(cancelAttachNow); }, ui.busy || Boolean(snap.repo.conflict), "x"));
  return bar;
}

function conflictBanner(snap: Snapshot) {
  if (!snap.repo.conflict && ui.conflictGate == null) return null;
  const bar = el("div", "attach-banner");
  const count = String(snap.repo.conflictCount || ui.conflicts.length);
  bar.append(el("p", "", fmt(s()["conflict.title"], [count])));
  if (ui.conflictGate != null) {
    const ready = ui.conflicts.length > 0 && ui.conflicts.every((file) => ui.conflictChoices.has(file.path));
    bar.append(
      button(ready ? "primary" : "btn", s()["conflict.continue"], () => { void guard(continueGate); }, !ready, "merge"),
      button("btn", s()["pull.later"], () => { void guard(deferGate); }, false, "clock"),
    );
  }
  return bar;
}

function fileList(snap: Snapshot, listed = changeFiles(snap)) {
  const pane = el("div", "pane");
  const list = el("div", "scroll");
  list.dataset.scroll = "files";
  if (ui.filesLoading) {
    list.setAttribute("aria-busy", "true");
    list.append(skeletonFileRows(6));
  } else if (!listed.length) {
    list.append(el("div", "empty", s()["changes.empty"]));
  } else {
    pane.append(fileHead(fmt(s()["changes.will_send"], [String(listed.length)]), () => render()));
    appendFiles(list, {
      files: listed,
      selected: ui.file,
      scope: "changes",
      onPick: (file) => {
        if (ui.file !== file.path) clearEdit();
        ui.file = file.path;
        ui.diff = null;
        ui.diffKey = "";
        ui.diffLoading = true;
        render();
        void guard(loadWorkDiff);
      },
      repaint: () => render(),
      onMenu: (event, file) => {
        ui.file = file.path;
        void fileMenu(event.clientX, event.clientY, file);
      },
    });
  }
  pane.append(list, changesTools(snap, listed));
  return pane;
}

function changesTools(snap: Snapshot, listed: WorkFile[]) {
  const bar = el("div", "exclude-bar tools-bar");
  const held = ui.busy || ui.filesLoading || snap.repo.foreign;
  const discardOff = held || Boolean(snap.repo.conflict) || listed.length === 0;
  const stopOff = held || !snap.repo.hasCommit;
  bar.append(
    iconBtn(s()["changes.discard.all"], "undo", () => { void guard(discardAllNow); }, discardOff),
    iconBtn(s()["changes.stop"], "minus", () => { void guard(stopDialog); }, stopOff),
  );
  return bar;
}

type FileBranch = { name: string; path: string; children: FileBranch[]; file?: WorkFile };
type FilePick = {
  files: WorkFile[];
  selected: string;
  scope: string;
  onPick: (file: WorkFile) => void;
  repaint: () => void;
  onMenu?: (event: MouseEvent, file: WorkFile) => void;
};

function fileHead(label: string, repaint: () => void) {
  const head = el("div", label ? "file-head" : "file-head slim");
  if (label) head.append(el("span", "group", label));
  head.append(layoutSwitch(repaint));
  return head;
}

function layoutSwitch(repaint: () => void) {
  const group = el("div", "view-switch");
  group.setAttribute("role", "group");
  group.setAttribute("aria-label", s()["files.layout"]);
  group.append(layoutButton("files.tree", true, repaint), layoutButton("files.flat", false, repaint));
  return group;
}

function layoutButton(key: "files.tree" | "files.flat", tree: boolean, repaint: () => void) {
  const on = ui.fileTree === tree;
  const button = el("button", on ? "on" : "", s()[key]);
  button.type = "button";
  button.setAttribute("aria-pressed", on ? "true" : "false");
  button.addEventListener("click", () => {
    if (ui.fileTree === tree) return;
    ui.fileTree = tree;
    try {
      localStorage.setItem("gitonlan.fileTree", tree ? "tree" : "flat");
    } catch {
      /* webview profile */
    }
    repaint();
  });
  return button;
}

function appendFiles(host: HTMLElement, pick: FilePick) {
  const nest = ui.fileTree && pick.files.some((file) => /[/\\]/.test(file.path));
  if (!nest) {
    for (const file of [...pick.files].sort(byPath)) host.append(fileButton(file, file.path, 0, false, pick));
    return;
  }
  appendTree(host, buildFileTree(pick.files), 0, pick);
}

function byPath(a: WorkFile, b: WorkFile) {
  return a.path.localeCompare(b.path, undefined, { numeric: true, sensitivity: "base" });
}

function buildFileTree(files: WorkFile[]) {
  const root: FileBranch[] = [];
  const dirs = new Map<string, FileBranch>();
  for (const file of [...files].sort(byPath)) {
    const parts = file.path.split(/[/\\]/).filter(Boolean);
    let list = root;
    let acc = "";
    for (let i = 0; i < parts.length; i += 1) {
      const name = parts[i];
      const last = i === parts.length - 1;
      acc = acc ? `${acc}/${name}` : name;
      if (last) {
        list.push({ name, path: file.path, children: [], file });
        continue;
      }
      let dir = dirs.get(acc);
      if (!dir) {
        dir = { name, path: acc, children: [] };
        dirs.set(acc, dir);
        list.push(dir);
      }
      list = dir.children;
    }
  }
  sortBranches(root);
  return root;
}

function sortBranches(nodes: FileBranch[]) {
  nodes.sort((a, b) => {
    const rank = Number(Boolean(a.file)) - Number(Boolean(b.file));
    if (rank) return rank;
    return a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" });
  });
  for (const node of nodes) if (!node.file) sortBranches(node.children);
}

function appendTree(host: HTMLElement, nodes: FileBranch[], depth: number, pick: FilePick) {
  for (const node of nodes) {
    if (node.file) {
      host.append(fileButton(node.file, node.name, depth, true, pick));
      continue;
    }
    const key = `${pick.scope}:${node.path}`;
    const open = !ui.shut.has(key);
    host.append(folderButton(node, depth, open, key, pick));
    if (open) appendTree(host, node.children, depth + 1, pick);
  }
}

function folderButton(node: FileBranch, depth: number, open: boolean, key: string, pick: FilePick) {
  const button = el("button", "row dir");
  button.type = "button";
  button.title = node.path;
  button.style.paddingLeft = `${8 + depth * 16}px`;
  button.setAttribute("aria-expanded", open ? "true" : "false");
  const twist = el("span", open ? "twist open" : "twist");
  twist.innerHTML = glyph("chevron");
  const mark = el("span", "fico");
  mark.innerHTML = fileMark(node.path, open ? "dir-open" : "dir");
  button.append(twist, mark, el("span", "path", node.name));
  button.addEventListener("click", () => {
    if (ui.shut.has(key)) ui.shut.delete(key);
    else ui.shut.add(key);
    pick.repaint();
  });
  button.addEventListener("contextmenu", (event) => event.preventDefault());
  return button;
}

function fileButton(file: WorkFile, label: string, depth: number, tree: boolean, pick: FilePick) {
  const button = el("button", file.path === pick.selected ? "row file on" : "row file");
  button.type = "button";
  button.title = file.path;
  if (tree) button.style.paddingLeft = `${28 + depth * 16}px`;
  const mark = el("span", "fico");
  mark.innerHTML = fileMark(file.path, "file");
  button.append(mark, el("span", "path", label), tag(file.status));
  const choice = ui.conflictChoices.get(file.path);
  if (choice) button.append(el("span", "meta", choiceText(choice)));
  button.addEventListener("click", () => pick.onPick(file));
  button.addEventListener("contextmenu", (event) => {
    if (!pick.onMenu) return;
    event.preventDefault();
    pick.onMenu(event, file);
  });
  return button;
}

function tag(status: string) {
  const kind = status === "added" ? "add" : status === "deleted" ? "del" : status === "conflict" ? "bad" : "mod";
  return el("span", `tag ${kind}`, statusText(status));
}

function choiceText(side: string) {
  const kind = ui.conflictKind || current().repo.conflict || "merge";
  if (side === "mine") return kind === "revert" ? s()["conflict.mine_revert"] : s()["conflict.mine"];
  if (side === "theirs") return kind === "revert" ? s()["conflict.theirs_revert"] : s()["conflict.theirs"];
  if (side === "manual") return s()["conflict.choice.manual"];
  return s()["conflict.choice.none"];
}

function diffPane(title: string, status: string, snap: Snapshot) {
  const pane = el("div", "pane stage-bg");
  const conflict = ui.conflicts.find((item) => item.path === title);
  if (title) pane.append(codeHead(title, status, snap, Boolean(conflict)));
  else if (diffWaiting()) pane.append(skeletonCodeHead());
  if (conflict && title) pane.append(resolveBar(conflict));
  else if (snap.pendingAttach && title && status === "modified") pane.append(attachResolveBar(title));
  if (ui.editing && title) {
    const field = document.createElement("textarea");
    field.className = "file-edit";
    field.value = ui.editText;
    field.spellcheck = false;
    field.dataset.focus = "edit";
    field.dataset.scroll = "edit";
    field.addEventListener("input", () => { ui.editText = field.value; });
    pane.append(field);
    return pane;
  }
  const scroll = el("div", "scroll code-scroll");
  scroll.dataset.scroll = "diff";
  const labels = conflict ? conflictLabels() : snap.pendingAttach ? attachLabels() : undefined;
  const canHunk = Boolean(title) && !conflict && !snap.repo.foreign && (!ui.busy || ui.conflictGate != null);
  const inline = canInlineEdit(title, status, snap, Boolean(conflict));
  fillDiff(
    scroll,
    title,
    ui.diff,
    labels,
    conflict && ui.diff?.missing ? "one" : "",
    canHunk ? (index) => { void guard(() => dropHunk(title, index)); } : undefined,
    inline && ui.editPath === title
      ? {
          text: ui.editText,
          onInput: (text) => {
            const was = ui.editText !== ui.editBase;
            ui.editText = text;
            if (was !== (ui.editText !== ui.editBase)) paintEditActions();
          },
        }
      : null,
  );
  if (inline && title && ui.editPath !== title) void guard(() => loadEditText(title));
  pane.append(scroll);
  return pane;
}

function canInlineEdit(path: string, status: string, snap: Snapshot, conflict: boolean) {
  if (!path || conflict || snap.repo.foreign || ui.filesLoading) return false;
  if (ui.busy && ui.conflictGate == null) return false;
  if (status === "deleted") return false;
  if (ui.diff?.binary) return false;
  return true;
}

function editDirty() {
  return Boolean(ui.editPath) && ui.editPath === ui.file && ui.editText !== ui.editBase;
}

function paintEditActions() {
  const actions = document.querySelector<HTMLElement>(".code-head .head-actions");
  if (!actions || ui.editing) return;
  const snap = ui.snap;
  if (!snap) return;
  const path = ui.file;
  const status = changeFiles(snap).find((item) => item.path === path)?.status || "";
  const conflict = ui.conflicts.some((item) => item.path === path);
  const next = codeHeadActions(path, status, snap, conflict);
  actions.replaceWith(next);
}

function codeHead(path: string, status: string, snap?: Snapshot, conflict = false) {
  const head = el("div", "code-head");
  if (status) head.append(tag(status));
  const name = el("span", "path", path);
  name.title = path;
  head.append(name);
  if (!snap) return head;
  head.append(codeHeadActions(path, status, snap, conflict));
  return head;
}

function codeHeadActions(path: string, status: string, snap: Snapshot, conflict: boolean) {
  const actions = el("div", "head-actions");
  const held = ui.busy && ui.conflictGate == null;
  const binary = Boolean(ui.diff?.binary);
  const deleted = status === "deleted" && !conflict;
  const canEdit = !snap.repo.foreign && !binary && !deleted && !held && !ui.filesLoading;
  const canDiscard = !snap.repo.foreign && !conflict && !held && !ui.filesLoading && Boolean(path);
  const inline = canInlineEdit(path, status, snap, conflict);
  const dirtyEdit = inline && editDirty();
  if (ui.editing) {
    actions.append(
      iconBtn(s()["changes.edit.save"], "check", () => { void guard(saveEdit); }, !canEdit),
      iconBtn(s()["common.cancel"], "x", () => { clearEdit(); render(); }, false),
    );
  } else if (dirtyEdit) {
    if (!conflict) {
      actions.append(iconBtn(s()["changes.menu.discard"], "undo", () => { void guard(() => discardOne(path)); }, !canDiscard));
    }
    actions.append(
      iconBtn(s()["changes.edit.save"], "check", () => { void guard(saveEdit); }, !canEdit),
      iconBtn(s()["common.cancel"], "x", () => { ui.editText = ui.editBase; render(); }, false),
    );
  } else {
    if (!conflict) {
      actions.append(iconBtn(s()["changes.menu.discard"], "undo", () => { void guard(() => discardOne(path)); }, !canDiscard));
    }
    if (conflict) {
      actions.append(iconBtn(s()["changes.edit"], "pencil", () => { void guard(beginEdit); }, !canEdit));
    }
  }
  return actions;
}

function conflictLabels() {
  const kind = ui.conflictKind || current().repo.conflict || "merge";
  return {
    before: kind === "revert" ? s()["conflict.mine_revert"] : s()["conflict.mine"],
    after: kind === "revert" ? s()["conflict.theirs_revert"] : s()["conflict.theirs"],
  };
}

function attachLabels() {
  // HEAD đang theo ổ: cột Trước = ổ, cột Sau = máy.
  return { before: s()["attach.diff.share"], after: s()["attach.diff.mine"] };
}

function attachResolveBar(path: string) {
  const bar = el("div", "resolve-bar");
  const held = ui.busy;
  // Mặc định giữ bản máy; chỉ cần nút lấy bản ổ hoặc sửa tay.
  bar.append(
    iconBtn(s()["attach.take"], "down", () => { void guard(() => takeShareVersion(path)); }, held),
    iconBtn(s()["conflict.manual"], "pencil", () => { void guard(beginEdit); }, held || Boolean(ui.diff?.binary)),
  );
  const wrap = el("div", "resolve");
  wrap.append(bar, el("p", "note", s()["attach.edit_note"]));
  return wrap;
}

function resolveBar(file: ConflictFile) {
  const bar = el("div", "resolve-bar");
  const labels = conflictLabels();
  const lack = conflictMissing(file, ui.conflictKind || current().repo.conflict || "merge");
  const binary = Boolean(file.binary || ui.diff?.binary);
  const held = ui.busy && ui.conflictGate == null;
  const mineTip = lack === "left" ? fmt(s()["compare.absent"], [labels.before]) : labels.before;
  const theirsTip = lack === "right" ? fmt(s()["compare.absent"], [labels.after]) : labels.after;
  bar.append(
    iconBtn(mineTip, "monitor", () => { void guard(() => pickSide("mine")); }, held || lack === "left"),
    iconBtn(theirsTip, "down", () => { void guard(() => pickSide("theirs")); }, held || lack === "right"),
    iconBtn(s()["conflict.manual"], "pencil", () => { void guard(() => pickSide("manual")); }, held || binary),
  );
  const note = el("p", "note", s()["conflict.form_note"]);
  const wrap = el("div", "resolve");
  wrap.append(bar, note);
  return wrap;
}

function fillDiff(host: HTMLElement, path: string, view: DiffView | null = ui.diff, labels?: { before: string; after: string }, lock: "" | "one" = "", onHunk?: (index: number) => void, edit: { text: string; onInput: (text: string) => void } | null = null) {
  const diff = view;
  const names = labels ?? { before: s()["changes.diff.before"], after: s()["changes.diff.after"] };
  if (!diff) {
    clearCode(host);
    if (diffWaiting()) {
      host.setAttribute("aria-busy", "true");
      host.replaceChildren(skeletonDiff());
    } else {
      host.removeAttribute("aria-busy");
      host.replaceChildren(el("div", "empty", ""));
    }
    return;
  }
  host.removeAttribute("aria-busy");
  if (diff.binary) {
    clearCode(host);
    host.replaceChildren(el("div", "empty", s()["changes.binary"]));
    return;
  }
  const lines = codeLines(diff);
  if (!lines.some((line) => line.kind !== "gap")) {
    clearCode(host);
    host.replaceChildren(el("div", "empty", s()["history.diff.empty"]));
    return;
  }
  const more = diff.hidden > 0 ? fmt(s()["changes.diff.more"], [String(diff.hidden)]) : "";
  mountCode(host, lines, path, more, names, lock, onHunk ? s()["changes.discard.hunk"] : "", onHunk, edit);
}

function conflictMissing(file: ConflictFile | undefined, kind: string): "" | "left" | "right" {
  if (!file) return "";
  const left = kind === "stash" ? file.stage3 : file.stage2;
  const right = kind === "stash" ? file.stage2 : file.stage3;
  if (left && !right) return "right";
  if (!left && right) return "left";
  return "";
}

function splitPanes(left: HTMLElement, right: HTMLElement) {
  const node = el("div", "split");
  left.style.width = `${Math.round(ui.split * 100)}%`;
  left.style.flex = "none";
  right.style.flex = "1";
  const grip = el("div", "grip");
  grip.addEventListener("mousedown", (event) => startSplit(event, node, left));
  grip.addEventListener("dblclick", () => { ui.split = 0.33; render(); });
  node.append(left, grip, right);
  return node;
}

function startSplit(event: MouseEvent, parent: HTMLElement, left: HTMLElement) {
  event.preventDefault();
  const move = (ev: MouseEvent) => {
    const rect = parent.getBoundingClientRect();
    const width = Math.min(rect.width - 180, Math.max(180, ev.clientX - rect.left));
    ui.split = width / rect.width;
    left.style.width = `${width}px`;
  };
  const up = () => {
    document.removeEventListener("mousemove", move);
    document.removeEventListener("mouseup", up);
  };
  document.addEventListener("mousemove", move);
  document.addEventListener("mouseup", up);
}

function composer(snap: Snapshot) {
  const node = el("form", "composer");
  const locked = Boolean(snap.repo.conflict) || snap.repo.foreign;
  const fields = el("div", "fields");
  fields.append(selectField(), textField("summary", s()["form.summary"], ui.form.summary, "grow", (value) => { ui.form.summary = value; }, true), authorField(snap), textField("part", s()["form.part"], ui.form.part, "", (value) => { ui.form.part = value; }), textField("changed", s()["form.changed"], ui.form.changed, "", (value) => { ui.form.changed = value; }), textField("reason", s()["form.reason"], ui.form.reason, "", (value) => { ui.form.reason = value; }));
  const will = el("div", "will");
  const pre = el("pre", "", compose());
  const send = button("primary", sendLabel(snap), () => { void guard(() => doSend()); }, !canSend(snap), sendIcon(snap));
  send.dataset.send = "1";
  will.append(pre, send);
  node.append(el("div", "hint", s()["form.preview"]), fields, will);
  if (locked) {
    for (const child of Array.from(node.children)) {
      if (child.classList.contains("fields")) {
        for (const field of Array.from(child.children)) {
          if (!field.classList.contains("author")) (field as HTMLElement).style.opacity = "0.55";
        }
      } else (child as HTMLElement).style.opacity = "0.55";
    }
    node.querySelectorAll<HTMLInputElement>("input, select, button").forEach((input) => {
      if (input.closest(".author")) return;
      input.disabled = true;
    });
  }
  node.addEventListener("submit", (event) => event.preventDefault());
  node.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      if (canSend(current())) void guard(() => doSend());
    }
    if (event.key === "Enter" && (event.target as HTMLElement).dataset.focus === "summary") {
      event.preventDefault();
      document.querySelector<HTMLInputElement>("[data-focus='part']")?.focus();
    }
  });
  node.addEventListener("input", () => {
    pre.textContent = compose();
    const next = current();
    send.disabled = !canSend(next);
    setBtnText(send, sendLabel(next), sendIcon(next));
  });
  return node;
}

function selectField() {
  const wrap = el("label", "field");
  wrap.append(caption(s()["form.type"], true));
  const select = document.createElement("select");
  select.dataset.focus = "kind";
  select.setAttribute("aria-required", "true");
  for (const [value, key] of [["feature", "form.type.feature"], ["fix", "form.type.fix"], ["ui", "form.type.ui"], ["other", "form.type.other"]] as const) {
    const option = el("option", "", s()[key]);
    option.value = value;
    if (ui.form.kind === value) option.selected = true;
    select.append(option);
  }
  select.addEventListener("change", () => { ui.form.kind = select.value; });
  wrap.append(select);
  return wrap;
}

function authorField(snap: Snapshot) {
  const wrap = el("div", "field author");
  wrap.append(caption(s()["form.author"], true));
  const open = el("button", snap.author ? "author-btn" : "author-btn empty");
  open.type = "button";
  open.setAttribute("aria-required", "true");
  const mark = el("span", "ico");
  mark.innerHTML = glyph("user");
  open.append(mark, el("span", "lbl", snap.author || s()["author.placeholder"]));
  open.disabled = ui.busy;
  open.addEventListener("click", () => authorPop(open));
  wrap.append(open);
  return wrap;
}

function textField(id: string, label: string, value: string, className: string, set: (value: string) => void, required = false) {
  const wrap = el("label", `field ${className}`.trim());
  wrap.append(caption(label, required));
  const input = document.createElement("input");
  input.dataset.focus = id;
  input.value = value;
  if (required) input.setAttribute("aria-required", "true");
  input.addEventListener("input", () => set(input.value));
  wrap.append(input);
  return wrap;
}

function historyView() {
  const rows = ui.history.filter((row) => matchHistory(row, ui.filter));
  const listPane = el("div", "pane");
  const search = el("label", "search");
  const mark = el("span", "ico");
  mark.innerHTML = glyph("search");
  const filter = document.createElement("input");
  filter.className = "line";
  filter.placeholder = s()["history.filter"];
  filter.setAttribute("aria-label", s()["history.filter"]);
  filter.dataset.focus = "filter";
  filter.value = ui.filter;
  filter.addEventListener("input", () => { ui.filter = filter.value; render(); });
  search.append(mark, filter);
  const list = el("div", "scroll");
  list.dataset.scroll = "history";
  const listWaiting = ui.historyLoading && ui.history.length === 0;
  if (listWaiting) {
    list.setAttribute("aria-busy", "true");
    list.append(skeletonCommits(7));
  } else if (!rows.length) list.append(el("div", "empty", ui.filter ? s()["history.filter.empty"] : s()["history.empty"]));
  else {
    for (const row of rows) {
      const button = el("button", row.oid === ui.commit ? "commit on" : "commit");
      button.type = "button";
      button.append(el("div", "", row.title), el("div", "meta", row.meta));
      button.addEventListener("click", () => { void selectCommit(row.oid); });
      button.addEventListener("contextmenu", (event) => { event.preventDefault(); void commitMenu(event.clientX, event.clientY, row); });
      list.append(button);
    }
  }
  listPane.append(search, list);
  const right = el("div", "pane hist");
  const chosen = ui.history.find((row) => row.oid === ui.commit);
  if (chosen) {
    const message = el("div", "message scroll", chosen.detail);
    message.dataset.scroll = "message";
    right.append(message);
  } else if (listWaiting) right.append(skeletonMessage());
  if (chosen || listWaiting) right.append(historyFilesPane());
  const file = ui.histFiles.find((item) => item.path === ui.commitFile);
  const frame = el("div", "code-frame");
  if (file) frame.append(codeHead(file.path, file.status));
  else if ((chosen || listWaiting) && diffWaiting()) frame.append(skeletonCodeHead());
  const scroll = el("div", "scroll code-scroll");
  scroll.dataset.scroll = "diff";
  fillDiff(scroll, file?.path || "");
  frame.append(scroll);
  right.append(frame);
  return splitPanes(listPane, right);
}

function historyFilesPane() {
  const files = el("div", "scroll hist-files");
  files.dataset.scroll = "hfiles";
  if (ui.histFilesLoading && ui.histFiles.length === 0) {
    files.setAttribute("aria-busy", "true");
    files.append(skeletonFileRows(4));
    return files;
  }
  if (!ui.histFiles.length) {
    files.append(el("div", "empty", s()["history.no_files"]));
    return files;
  }
  files.append(fileHead("", () => render()));
  appendFiles(files, {
    files: ui.histFiles,
    selected: ui.commitFile,
    scope: "history",
    repaint: () => render(),
    onPick: (file) => { void guard(() => selectHistFile(file)); },
  });
  return files;
}

function matchHistory(row: api.HistoryRow, filter: string) {
  if (!filter) return true;
  const q = filter.toLowerCase();
  return row.message.toLowerCase().includes(q) || row.author.toLowerCase().includes(q) || row.shares.toLowerCase().includes(q) || row.branches.some((name) => name.toLowerCase().includes(q)) || row.oid.toLowerCase().startsWith(q);
}

function sharesView(snap: Snapshot) {
  const node = el("div", "shares");
  const line = el("div", "share-line");
  const input = document.createElement("input");
  input.className = "line";
  input.placeholder = "\\\\MAY\\share\\thu-muc";
  input.dataset.focus = "share-input";
  line.append(
    input,
    iconBtn(s()["shares.pick"], "folder", () => { void guard(pickShare); }, ui.busy || !snap.bound),
    iconBtn(s()["common.add"], "plus", () => { void guard(() => addShare(input.value)); }, ui.busy || !snap.bound),
  );
  const rows = shareRows(snap);
  node.append(line);
  const grid = el("div", "share-cards scroll");
  grid.dataset.scroll = "shares";
  if (!rows.length) grid.append(el("div", "empty", s()["status.no_share"]));
  for (const row of rows) grid.append(shareCard(snap, row));
  node.append(grid, el("div", "meta", footLine(snap)), shareToolbar(snap));
  return node;
}

function shareCard(snap: Snapshot, row: ListedShare) {
  const forked = row.relation === "diverged";
  const classes = ["share-card"];
  if (row.url === ui.share) classes.push("on");
  if (ui.picked.has(row.url)) classes.push("picked");
  if (forked) classes.push("forked");
  if (!row.pending && row.presence !== "reachable") classes.push("off");
  const card = el("article", classes.join(" "));
  card.tabIndex = 0;
  card.addEventListener("click", () => {
    if (ui.share === row.url) return;
    ui.share = row.url;
    render();
  });
  card.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    ui.share = row.url;
    const box = card.getBoundingClientRect();
    const x = event.clientX || box.left;
    const y = event.clientY || box.bottom;
    render();
    void shareMenu(x, y);
  });
  const id = el("div", "share-id");
  const names = el("div", "share-names");
  names.append(el("div", "host", row.host || hostOf(row.url)));
  const path = el("div", "path", row.url);
  path.title = row.url;
  names.append(path);
  id.append(shareCheck(row), names);
  const tags = el("div", "share-tags");
  tags.append(connTag(row));
  const relation = relationTag(row);
  if (relation) tags.append(relation);
  const mid = el("div", "share-mid");
  mid.append(tags, commitBlock(row));
  const state = pushState(snap, row);
  card.append(id, mid, cardActions(snap, row));
  if (state) {
    if (state.dataset.inline === "1") tags.append(state);
    else card.append(state);
  }
  return card;
}

function connTag(row: ListedShare) {
  if (row.pending) return el("span", "tag wait", s()["shares.checking"]);
  const on = row.presence === "reachable" || (!row.presence && row.reachable);
  return el("span", on ? "tag ok" : "tag bad", s()[on ? "shares.reachable" : "shares.missing"]);
}

function relationTag(row: ListedShare) {
  if (row.pending || !row.reachable) return null;
  const shown: Record<string, string> = {
    newer: "warn",
    local: "info",
    diverged: "bad",
  };
  const tone = shown[row.relation];
  if (!tone) return null;
  return el("span", `tag ${tone}`, relationText(row));
}

function commitBlock(row: ListedShare) {
  if (!row.oid) {
    const box = el("div", "drive-commit");
    box.append(el("div", "note", row.pending ? s()["shares.checking"] : s()["shares.dash"]));
    return box;
  }
  const box = el("button", "drive-commit");
  box.type = "button";
  box.title = s()["shares.history"];
  const subject = el("div", "subject");
  const mark = el("span", "ico");
  mark.innerHTML = glyph("history");
  subject.append(mark, el("span", "txt", row.summary || s()["shares.dash"]));
  box.append(subject, el("div", "meta", [row.oid.slice(0, 7), row.author, row.when].filter(Boolean).join(" · ")));
  box.addEventListener("click", (event) => {
    event.stopPropagation();
    void guard(() => openShareHistory(row));
  });
  return box;
}

function shareCheck(row: ListedShare) {
  const box = document.createElement("input");
  box.type = "checkbox";
  box.className = "share-check";
  box.checked = ui.picked.has(row.url);
  box.disabled = ui.busy;
  box.title = s()["shares.pick_push"];
  box.dataset.focus = `pick:${row.url}`;
  box.addEventListener("pointerdown", (event) => event.stopPropagation());
  box.addEventListener("click", (event) => event.stopPropagation());
  box.addEventListener("change", () => {
    if (box.checked) ui.picked.add(row.url);
    else ui.picked.delete(row.url);
    ui.share = row.url;
    render();
  });
  return box;
}

function pushState(snap: Snapshot, row: ListedShare) {
  if (ui.pushing.has(row.url)) return pushBox("wait", s()["shares.pushing"], "");
  const outcome = snap.outcomes.find((item) => item.url === row.url);
  if (!outcome) return null;
  const bad = outcome.kind === "failed" || outcome.kind === "unreachable" || outcome.kind === "unrelated" || outcome.kind === "missing";
  const tone = outcome.kind === "pushed" ? "ok" : bad ? "bad" : "warn";
  return pushBox(tone, outcomeText(outcome), outcomeDetail(outcome));
}

function pushBox(tone: string, label: string, detail: string) {
  const box = el("div", `push-state ${tone}`);
  box.append(el("div", "label", label));
  if (detail) box.append(el("div", "detail", detail));
  else box.dataset.inline = "1";
  return box;
}

function outcomeDetail(item: Outcome) {
  if (item.kind === "locked" && item.machine) return `${s()["lock.machine"]}: ${item.machine}`;
  if (item.kind !== "failed") return "";
  const detail = item.detail.trim();
  if (!detail) return "";
  const git = /^git \d+:\s*([\s\S]*)$/.exec(detail);
  if (git) return git[1].trim() || s()["err.unknown"];
  if (detail.startsWith("permission ")) return fmt(s()["err.permission"], [detail.slice("permission ".length).trim()]);
  const known: Record<string, string> = {
    "git-busy": "err.git_busy",
    "not-main": "err.not_main",
    author: "err.no_author",
    data: "err.data",
  };
  if (known[detail]) return s()[known[detail]];
  return detail || s()["err.unknown"];
}

function sharePushable(row: ListedShare | undefined) {
  if (!row || row.pending || !row.reachable || row.relation === "match") return false;
  return row.relation !== "empty" && row.relation !== "unrelated" && row.relation !== "occupied";
}

function pushTargets(snap: Snapshot, picked: string[]) {
  const rows = shareRows(snap);
  const chosen = picked.length ? picked : snap.shares;
  return chosen.filter((url) => rows.find((row) => row.url === url)?.relation !== "match");
}

function pickedUrls(snap: Snapshot) {
  return [...ui.picked].filter((url) => snap.shares.includes(url));
}

function pickShareRow(url: string) {
  ui.share = url;
  render();
}

function cardActions(snap: Snapshot, row: ListedShare) {
  const slot = slotAction(snap, row);
  const node = el("div", "card-actions");
  if (row.oid) node.append(button("btn", s()["shares.history"], () => { void guard(() => openShareHistory(row)); }, ui.busy, "history"));
  if (sharePushable(row)) {
    node.append(button("btn", s()["shares.push_one"], () => { pickShareRow(row.url); void guard(() => doPush([row.url])); }, !onMain(snap) || ui.busy, "up"));
  }
  if (slot.enabled) node.append(button("btn", slot.label, () => { pickShareRow(row.url); void guard(() => runSlot(slot.run, row)); }, false, slot.icon));
  if (row.relation === "diverged") {
    node.append(button("btn danger", s()["shares.overwrite"], () => { pickShareRow(row.url); void guard(() => overwrite(row)); }, ui.busy || !onMain(snap), "alert"));
  }
  if (row.lockMachine) node.append(iconBtn(s()["shares.view_lock"], "lock", () => { pickShareRow(row.url); void viewLock(row); }, false));
  node.append(iconBtn(s()["shares.remove"], "minus", () => { pickShareRow(row.url); void guard(() => removeShare(row)); }, ui.busy));
  node.append(menuButton(row));
  return node;
}

function menuButton(row: ListedShare) {
  const wrap = iconBtn(s()["shares.menu"], "more", () => {
    ui.share = row.url;
    const btn = wrap.querySelector("button");
    const box = btn?.getBoundingClientRect();
    const x = box?.left ?? 0;
    const y = box?.bottom ?? 0;
    render();
    void shareMenu(x, y);
  });
  return wrap;
}

function shareToolbar(snap: Snapshot) {
  const older = snap.rows.some((item) => item.olderThan);
  const picked = pickedUrls(snap);
  const targets = pushTargets(snap, picked);
  const chosen = picked.length ? picked : snap.shares;
  const matchedOnly = chosen.length > 0 && targets.length === 0;
  const outgoing = snap.outgoing && snap.outgoing > 0 ? snap.outgoing : 0;
  const pushLabel = picked.length
    ? fmt(s()["shares.push_selected_n"], [String(targets.length)])
    : outgoing ? fmt(s()["toolbar.push_n"], [String(outgoing)]) : s()["toolbar.push"];
  const node = el("div", "actions");
  node.append(iconBtn(s()["shares.refresh"], "refresh", () => { void guard(refreshProbe); }, ui.busy));
  if (!matchedOnly) {
    const narrowed = picked.length > 0 || targets.length !== snap.shares.length;
    const pushBtn = button("btn", pushLabel, () => { void guard(() => doPush(narrowed ? targets : [])); }, ui.busy || !onMain(snap) || snap.shares.length === 0, "up");
    pushBtn.title = picked.length ? s()["shares.push_selected_hint"] : s()["shares.push_all_hint"];
    node.append(pushBtn);
  }
  node.append(button("btn", s()["shares.update_old"], () => { void guard(updateOlder); }, ui.busy || !older || !onMain(snap), "up"));
  return node;
}

function slotAction(snap: Snapshot, row: ShareRow | undefined): { label: string; enabled: boolean; run: string; icon: Glyph } {
  if (!row) return { label: s()["shares.pull_this"], enabled: false, run: "", icon: "down" };
  if (row.relation === "empty") return { label: s()["shares.create_here"], enabled: onMain(snap) && !ui.busy, run: "seed", icon: "plus" };
  if (row.relation === "unrelated") return { label: s()["shares.attach_here"], enabled: onMain(snap) && !ui.busy, run: "attach", icon: "link" };
  if (row.relation === "newer" || row.relation === "diverged") return { label: s()["shares.pull_this"], enabled: onMain(snap) && !ui.busy, run: "pull", icon: "down" };
  return { label: s()["shares.pull_this"], enabled: false, run: "", icon: "down" };
}

function welcome(snap: Snapshot) {
  const node = el("div", "welcome");
  node.append(el("h1", "", s()["app.title"]));
  if (snap.missing) node.append(el("p", "note", s()["welcome.missing"]));
  const line = el("div", "share-line");
  line.append(el("code", "", snap.projectPath || s()["welcome.need_folder"]), button("btn", s()["welcome.pick"], () => { void pickAndOpen(); }, ui.busy, "folder"));
  node.append(line);
  const shares = el("div", "share-line");
  const input = document.createElement("input");
  input.className = "line";
  input.placeholder = "\\\\MAY\\share\\thu-muc";
  input.disabled = !snap.bound;
  shares.append(
    input,
    iconBtn(s()["shares.pick"], "folder", () => { void guard(pickShare); }, !snap.bound || ui.busy),
    iconBtn(s()["common.add"], "plus", () => { void guard(() => addShare(input.value)); }, !snap.bound || ui.busy),
    iconBtn(s()["common.remove"], "minus", () => { void guard(() => removeShare(shareRows(snap).find((row) => row.url === ui.share) || plainRow(ui.share))); }, !snap.bound || ui.busy || !ui.share),
  );
  node.append(shares);
  const list = el("div", "welcome-shares scroll");
  list.dataset.scroll = "welcome-shares";
  for (const url of snap.shares) {
    const item = el("button", url === ui.share ? "row on" : "row");
    item.type = "button";
    item.append(el("span", "path", url));
    item.addEventListener("click", () => { ui.share = url; render(); });
    list.append(item);
  }
  node.append(list, authorField(snap));
  const pair = el("div", "pair");
  pair.append(actionCard(s()["welcome.create"], s()["welcome.create.help"], "plus", () => { void guard(createFirst); }), actionCard(s()["welcome.attach"], s()["welcome.attach.help"], "link", () => { void guard(() => startAttach("")); }));
  node.append(pair);
  return node;
}

function plainRow(url: string): ShareRow | undefined {
  if (!url) return undefined;
  return { url, host: url, reachable: false, presence: "", relation: "", olderThan: "", lockMachine: "", lockUser: "", lockStarted: "", summary: "", author: "", when: "", oid: "" };
}

function actionCard(title: string, help: string, icon: Glyph, on: () => void) {
  const node = el("article");
  node.append(button("primary", title, on, ui.busy || !ui.snap?.bound, icon), el("p", "note", help));
  return node;
}

function caption(text: string, required = false) {
  const node = el("span", "cap", text);
  if (!required) return node;
  const mark = el("span", "req", "*");
  mark.setAttribute("aria-hidden", "true");
  node.append(mark);
  return node;
}

function chipIcon(name: Glyph) {
  const mark = el("span", "ico");
  mark.innerHTML = glyph(name);
  return mark;
}

function sendIcon(snap: Snapshot): Glyph {
  return snap.repo.branch && snap.repo.branch !== "main" ? "save" : "up";
}

function button(className: string, text: string, on: () => void, disabled = false, icon?: Glyph) {
  const node = el("button", className);
  node.type = "button";
  node.disabled = disabled;
  const only = className.split(/\s+/).includes("icon-only");
  if (icon) {
    node.classList.add("has-ico");
    const mark = el("span", "ico");
    mark.innerHTML = glyph(icon);
    node.append(mark);
  }
  node.append(el("span", "lbl", text));
  if (only) {
    node.title = text;
    node.setAttribute("aria-label", text);
  }
  node.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    on();
  });
  return node;
}

function iconBtn(text: string, icon: Glyph, on: () => void, disabled = false) {
  const wrap = el("span", "tip");
  wrap.title = text;
  wrap.append(button("btn icon-only", text, on, disabled, icon));
  return wrap;
}

function setBtnText(node: HTMLButtonElement, text: string, icon?: Glyph) {
  const label = node.querySelector(".lbl");
  if (label) label.textContent = text;
  if (node.classList.contains("icon-only")) {
    node.title = text;
    node.setAttribute("aria-label", text);
  }
  if (!icon) return;
  const holder = node.querySelector(".ico");
  if (holder) holder.innerHTML = glyph(icon);
}

function historyCold() {
  return ui.historyFor !== (ui.snap?.projectPath ?? "");
}

function primeHistory() {
  if (!historyCold()) return;
  ui.history = [];
  ui.commit = "";
  ui.histFiles = [];
  ui.histFilesFor = "";
  ui.commitFile = "";
  ui.diff = null;
  ui.diffKey = "";
  ui.historyLoading = true;
  ui.histFilesLoading = true;
  ui.diffLoading = true;
}

async function showTab(tab: Tab) {
  ui.tab = tab;
  if (tab === "changes") {
    if (!ui.diffKey.startsWith("work:")) {
      ui.diff = null;
      ui.diffKey = "";
    }
    ui.diffLoading = Boolean(ui.file && !ui.diff);
  } else if (tab === "history") {
    if (!ui.diffKey.startsWith("hist:")) {
      ui.diff = null;
      ui.diffKey = "";
    }
    primeHistory();
    if (!ui.diff) ui.diffLoading = true;
  } else {
    ui.diff = null;
    ui.diffKey = "";
    ui.diffLoading = false;
  }
  render();
  if (tab === "history") await guard(reloadHistory);
  else if (tab === "changes") await guard(async () => { await loadSnap(); });
}

async function loadSnap(load: () => Promise<Snapshot> = () => api.snapshot()) {
  const serial = ++snapSerial;
  try {
    const next = await load();
    await take(next, serial);
    return next;
  } catch (err) {
    if (serial === snapSerial && ui.filesLoading) {
      ui.filesLoading = false;
      render();
    }
    throw err;
  }
}

async function take(next: Snapshot, serial?: number) {
  if (serial != null && serial !== snapSerial) return;
  const switched = Boolean(ui.snap && ui.snap.projectPath !== next.projectPath);
  if (ui.snap?.projectPath !== next.projectPath) {
    ui.picked.clear();
    clearNotices();
  } else {
    for (const url of [...ui.picked]) {
      if (!next.shares.includes(url)) ui.picked.delete(url);
    }
  }
  if (switched) {
    ui.history = [];
    ui.historyFor = "";
    ui.histFiles = [];
    ui.histFilesFor = "";
    ui.commit = "";
    ui.commitFile = "";
    ui.filter = "";
    clearEdit();
    ui.conflictGate = null;
    ui.conflictChoices.clear();
    ui.conflicts = [];
    historySerial += 1;
    detailSerial += 1;
    workDiffKey = "";
    workDiffGen += 1;
  }
  ui.filesLoading = false;
  ui.snap = next;
  if (next.repo.conflict) {
    try {
      const files = await api.conflictFiles();
      if (serial != null && serial !== snapSerial) return;
      ui.conflicts = files;
      if (ui.conflictGate == null) ui.conflictKind = next.repo.conflict || ui.conflictKind;
    } catch {
      if (ui.conflictGate == null) ui.conflicts = [];
    }
  } else if (ui.conflictGate == null) {
    ui.conflicts = [];
    ui.conflictChoices.clear();
  }
  document.documentElement.lang = next.language === "zh-CN" ? "zh-CN" : next.language;
  const previous = ui.file;
  const known = changeFiles(next);
  if (ui.file && !known.some((file) => file.path === ui.file)) {
    ui.file = "";
    clearEdit();
  }
  if (!ui.file) ui.file = known[0]?.path || "";
  if (ui.file !== previous) clearEdit();
  if (!ui.file) {
    ui.diff = null;
    ui.diffKey = "";
    ui.diffLoading = false;
  } else if (ui.tab === "changes" && (ui.file !== previous || !ui.diff)) {
    if (ui.file !== previous) {
      ui.diff = null;
      ui.diffKey = "";
    }
    if (!ui.diff) ui.diffLoading = true;
  }
  render();
  await getCurrentWindow().setTitle(next.projectName ? `GitOnLAN — ${next.projectName}` : "GitOnLAN");
  if (ui.tab === "changes" && ui.file) void loadWorkDiff();
}

async function loadWorkDiff() {
  const file = changeFiles(current()).find((item) => item.path === ui.file);
  if (!file) {
    ui.diff = null;
    ui.diffKey = "";
    ui.diffLoading = false;
    return;
  }
  if (ui.editing && ui.file === file.path) return;
  const conflicted = file.status === "conflict";
  const kind = ui.conflictKind || ui.snap?.repo.conflict || "merge";
  const key = conflicted ? `conflict:${kind}:${file.path}` : `work:${file.path}:${file.status}`;
  const gen = workDiffGen;
  if (ui.diffKey === key && ui.diff) {
    ui.diffLoading = false;
    return;
  }
  if (workDiffKey === key && gen === workDiffGen) return;
  const painted = ui.diffLoading && !ui.diff;
  const samePath = (ui.diffKey.startsWith(`work:${file.path}:`) || ui.diffKey === `conflict:${kind}:${file.path}`) && Boolean(ui.diff);
  workDiffKey = key;
  ui.diffKey = key;
  if (!samePath) {
    ui.diff = null;
    ui.diffLoading = true;
    if (!painted && ui.tab === "changes") render();
  }
  try {
    const diff = conflicted ? await api.conflictDiff(file.path, kind) : await api.workDiff(file.path, file.status);
    if (gen !== workDiffGen || ui.tab !== "changes" || ui.file !== file.path) return;
    ui.diff = diff;
    ui.diffKey = key;
  } finally {
    if (gen === workDiffGen && workDiffKey === key) workDiffKey = "";
    if (gen === workDiffGen && ui.tab === "changes" && ui.file === file.path) {
      ui.diffLoading = false;
      render();
    }
  }
}

async function reloadHistory() {
  const serial = ++historySerial;
  detailSerial += 1;
  const path = ui.snap?.projectPath ?? "";
  primeHistory();
  if (ui.historyLoading && ui.tab === "history") render();
  try {
    const rows = await api.loadHistory();
    if (serial !== historySerial) return;
    ui.history = rows;
    ui.historyFor = path;
    ui.historyLoading = false;
    if (!rows.some((row) => row.oid === ui.commit)) {
      ui.commit = rows[0]?.oid ?? "";
      ui.histFiles = [];
      ui.histFilesFor = "";
      ui.commitFile = "";
      ui.diff = null;
      ui.diffKey = "";
    }
    if (ui.tab !== "history") return;
    if (!ui.commit) {
      ui.histFiles = [];
      ui.histFilesFor = "";
      ui.commitFile = "";
      ui.histFilesLoading = false;
      ui.diffLoading = false;
      render();
      return;
    }
    ui.histFilesLoading = ui.histFilesFor !== ui.commit;
    ui.diffLoading = ui.histFilesLoading || !ui.diff;
    render();
    await loadCommitDetail(ui.commit, serial);
  } catch (err) {
    if (serial === historySerial) {
      ui.historyLoading = false;
      ui.histFilesLoading = false;
      if (ui.tab === "history") {
        ui.diffLoading = false;
        render();
      }
    }
    throw err;
  }
}

function detailCurrent(serial: number, historyGen: number, oid: string) {
  return ui.tab === "history" && serial === detailSerial && historyGen === historySerial && ui.commit === oid;
}

async function loadCommitDetail(oid: string, historyGen = historySerial) {
  const serial = ++detailSerial;
  const cold = ui.histFilesFor !== oid;
  if (cold) {
    ui.histFiles = [];
    ui.commitFile = "";
    ui.diff = null;
    ui.diffKey = "";
    ui.histFilesLoading = true;
    ui.diffLoading = true;
    if (ui.tab === "history") render();
  }
  try {
    const files = await api.historyFiles(oid);
    if (!detailCurrent(serial, historyGen, oid)) return;
    ui.histFiles = files;
    ui.histFilesFor = oid;
    ui.histFilesLoading = false;
    if (!files.some((file) => file.path === ui.commitFile)) {
      ui.commitFile = files[0]?.path ?? "";
      ui.diff = null;
      ui.diffKey = "";
    }
    const file = files.find((item) => item.path === ui.commitFile);
    if (!file) {
      ui.diff = null;
      ui.diffKey = "";
      ui.diffLoading = false;
      render();
      return;
    }
    const key = `hist:${oid}:${file.path}`;
    if (ui.diffKey === key && ui.diff) {
      ui.diffLoading = false;
      render();
      return;
    }
    ui.diff = null;
    ui.diffLoading = true;
    render();
    const diff = await api.historyDiff(oid, file.path, file.status);
    if (!detailCurrent(serial, historyGen, oid) || ui.commitFile !== file.path) return;
    ui.diff = diff;
    ui.diffKey = key;
    ui.diffLoading = false;
    render();
  } catch (err) {
    if (serial === detailSerial && ui.tab === "history") {
      ui.histFilesLoading = false;
      ui.diffLoading = false;
      render();
    }
    throw err;
  }
}

async function selectCommit(oid: string) {
  if (ui.commit === oid) return;
  ui.commit = oid;
  await guard(() => loadCommitDetail(oid));
}

async function selectHistFile(file: WorkFile) {
  const key = `hist:${ui.commit}:${file.path}`;
  if (ui.commitFile === file.path && ui.diffKey === key && ui.diff) return;
  ui.commitFile = file.path;
  ui.diff = null;
  ui.diffKey = "";
  ui.diffLoading = true;
  render();
  const serial = ++detailSerial;
  const oid = ui.commit;
  try {
    const diff = await api.historyDiff(oid, file.path, file.status);
    if (serial !== detailSerial || ui.tab !== "history" || ui.commit !== oid || ui.commitFile !== file.path) return;
    ui.diff = diff;
    ui.diffKey = key;
  } finally {
    if (serial === detailSerial && ui.tab === "history") {
      ui.diffLoading = false;
      render();
    }
  }
}

async function guard(job: () => Promise<void>) {
  try {
    await job();
  } catch (err) {
    const info = explain(err);
    if (info.key === "err.conflict" || ui.snap?.repo.conflict) {
      if (ui.snap) await loadSnap();
      return;
    }
    await showError(err);
  }
}

async function runBusy<T>(foot: string, job: () => Promise<T>, cancellable = false) {
  ui.busy = true;
  ui.cancellable = cancellable;
  ui.foot = foot;
  render();
  try {
    return await job();
  } finally {
    ui.busy = false;
    ui.cancellable = false;
    ui.foot = "";
    render();
  }
}

async function doSend() {
  const snap = current();
  if (snap.author.trim()) await api.setAuthor(snap.author.trim());
  const form = { ...ui.form };
  commitRefresh = true;
  let result;
  try {
    result = await runBusy(s()["foot.committing"], () => api.sendCommit(form.kind, form.summary, form.part, form.changed, form.reason), true);
    if (result.committed) showCommitted();
    else commitRefresh = false;
    await loadSnap();
  } finally {
    commitRefresh = false;
  }
  if (!result.committed) {
    toast([{ key: "status.hold_for_pull", args: [] }], "warn", "down", result.needPull ? "pull" : "");
    if (result.needPull) await choosePull();
    return;
  }
  if (result.branch === "main") {
    toast([{ key: "status.saved_local", args: [] }], "ok", "check", "shares");
    void refreshProbe().catch(() => undefined);
    return;
  }
  toast([{ key: "form.save_branch", args: [result.branch] }], "ok", "save");
}

function showCommitted() {
  const snap = ui.snap;
  if (snap) {
    snap.files = [];
    ui.file = "";
    ui.diff = null;
    ui.diffKey = "";
  }
  ui.form.summary = "";
  ui.form.part = "";
  ui.form.changed = "";
  ui.form.reason = "";
  render();
}

async function doPush(urls: string[]) {
  const dirty = (ui.snap?.files.length ?? 0) > 0;
  const targets = urls.length ? urls : [...(ui.snap?.shares ?? [])];
  for (const url of targets) ui.pushing.add(url);
  const names = targets.map((url) => hostOf(url)).join(", ");
  try {
    const result = await runBusy(fmt(s()["foot.pushing"], [names || "…"]), () => api.pushShares(urls), true);
    await loadSnap();
    ui.pushing.clear();
    showPush(result, dirty);
    render();
    if (result.needPull) await choosePull();
  } finally {
    if (ui.pushing.size) {
      ui.pushing.clear();
      render();
    }
  }
}

async function choosePull() {
  const sources = await runBusy(s()["shares.checking"], () => api.pullSources());
  if (!sources.length) {
    toast([{ key: "status.up_to_date", args: [] }], "ok", "check");
    return;
  }
  let url = sources.find((item) => item.suggested)?.url || sources[0].url;
  if (sources.length > 1) {
    const picked = await pickPullSource(sources);
    if (!picked) return;
    url = picked;
  }
  await doPull(url);
}

function pickPullSource(sources: PullSource[]) {
  let chosen = sources.find((item) => item.suggested)?.url || sources[0].url;
  return modal(false, (dialog, close) => {
    const paintDialog = () => {
      dialog.replaceChildren();
      dialog.append(title(s()["pull.pick.title"]));
      const body = el("div", "body");
      body.append(el("p", "", s()["pull.pick.help"]));
      if (sources.some((item) => item.suggested)) body.append(el("p", "note", s()["pull.pick.suggest"]));
      for (const source of sources) {
        const row = el("button", source.url === chosen ? "row pick-row on" : "row pick-row");
        row.type = "button";
        row.title = source.url;
        const top = el("span", "top");
        top.append(el("span", "path", source.host || hostOf(source.url)));
        if (source.suggested) top.append(el("span", "tag add", s()["shares.suggest"]));
        row.append(top);
        const meta = [source.summary, source.author, source.when].filter(Boolean).join(" · ");
        if (meta) row.append(el("span", "meta", meta));
        row.addEventListener("click", () => {
          chosen = source.url;
          paintDialog();
        });
        row.addEventListener("dblclick", () => close(source.url));
        body.append(row);
      }
      dialog.append(body, dialogFooter([
        button("btn", s()["pull.later"], () => close(""), false, "clock"),
        button("primary", s()["toolbar.pull"], () => close(chosen), false, "down"),
      ]));
      focusLater(dialog.querySelector<HTMLButtonElement>("footer .primary"));
    };
    paintDialog();
  });
}

async function doPull(share: string) {
  const foot = share ? fmt(s()["foot.pulling"], [hostOf(share)]) : s()["shares.checking"];
  const preview = await runBusy(foot, () => api.previewPull(share), true);
  await pullDialog(preview);
}

function showPush(result: { needPull: boolean; outcomes: Outcome[] }, dirty: boolean) {
  const ok = result.outcomes.filter((item) => item.kind === "pushed").length;
  const total = result.outcomes.length;
  const locked = result.outcomes.find((item) => item.kind === "locked");
  const parts: Msg[] = [];
  let action: NoticeAction = "";
  let tone: Tone = "ok";
  let icon: Glyph = "up";
  if (result.needPull) {
    parts.push({ key: "status.saved_need_pull", args: [] });
    action = "pull";
    tone = "warn";
    icon = "down";
  } else if (locked) {
    parts.push({ key: "status.pushed_locked", args: [String(ok), String(total), locked.host, locked.machine] });
    tone = "warn";
    icon = "lock";
  } else if (dirty) {
    parts.push({ key: "status.push_skips_dirty", args: [] });
    tone = "info";
    icon = "info";
  } else if (!total) {
    parts.push({ key: "welcome.none_received", args: [] });
    tone = "warn";
    icon = "alert";
  } else {
    parts.push({ key: "status.pushed", args: [String(ok), String(total)] });
    icon = ok < total ? "alert" : "up";
    tone = ok < total ? "warn" : "ok";
  }
  const skipped = result.outcomes.filter((item) => item.kind === "unreachable");
  const skippedNames = skipped.map((item) => item.host.trim()).filter(Boolean);
  const missing = result.outcomes.some((item) => item.kind === "missing");
  if (skippedNames.length) parts.push({ key: "welcome.skipped", args: [skippedNames.join(", ")] });
  if (missing || (skipped.length > 0 && !skippedNames.length)) parts.push({ key: "status.missing_share", args: [] });
  if (skipped.length || missing) {
    if (tone === "ok") {
      tone = "warn";
      icon = "alert";
    }
  }
  toast(parts, tone, icon, action);
}

async function refreshProbe() {
  if (ui.busy || !ui.snap?.repo.hasCommit) return;
  await runBusy(s()["shares.checking"], async () => {
    const serial = ++snapSerial;
    const next = await api.probe();
    await take(next, serial);
  }, true);
}

async function pickShare() {
  const path = await api.pickShare(s()["shares.pick.title"]);
  if (path) await addShare(path);
}

async function addShare(raw: string) {
  const url = raw.trim();
  if (!url) return;
  const before = new Set(ui.snap?.shares ?? []);
  await api.addShare(url);
  const serial = ++snapSerial;
  const next = await api.snapshot();
  const added = next.shares.find((item) => !before.has(item));
  if (added) ui.share = added;
  await take(next, serial);
  if (next.repo.hasCommit) void refreshProbe();
}

async function removeShare(row: ShareRow | undefined) {
  if (!row) return;
  const yes = await ask(fmt(s()["shares.remove.ask"], [row.url]), s()["shares.remove"], s()["common.cancel"], false, false, "minus");
  if (!yes) return;
  await api.removeShare(row.url);
  ui.picked.delete(row.url);
  if (ui.share === row.url) ui.share = "";
  await loadSnap();
}

async function runSlot(run: string, row: ShareRow | undefined) {
  if (!row) return;
  if (run === "pull") await doPull(row.url);
  else if (run === "seed") await seed(row);
  else if (run === "attach") await startAttach(row.url);
}

async function seed(row: ShareRow) {
  const yes = await ask(fmt(s()["shares.create.ask"], [row.url]), s()["shares.create_here"], s()["common.cancel"], false, false, "plus");
  if (!yes) return;
  const outcomes = await runBusy(fmt(s()["foot.pushing"], [row.host]), () => api.seedShare(row.url), true);
  await loadSnap();
  showPush({ needPull: false, outcomes }, false);
  render();
  void refreshProbe();
}

async function updateOlder() {
  const names = current().rows.filter((row) => row.olderThan).map((row) => row.host);
  const yes = await ask(fmt(s()["shares.update.ask"], [names.join("\n")]), s()["shares.update_old"], s()["common.cancel"], false, false, "up");
  if (!yes) return;
  const result = await runBusy(s()["foot.updating"], () => api.updateOlder(), true);
  await loadSnap();
  showPush(result, false);
  render();
}

async function overwrite(row: ShareRow | undefined) {
  if (!row) return;
  let plan = await runBusy(s()["shares.overwrite"], () => api.planOverwrite(row.url), true);
  for (;;) {
    const choice = await modal(true, (dialog, close) => {
      dialog.append(title(fmt(s()["overwrite.title"], [plan.host])));
      const body = el("div", "body");
      body.append(el("p", "", s()["overwrite.explain"]));
      for (const commit of plan.commits) body.append(el("div", "commit", `${commit.subject}\n${commit.author} · ${commit.when}`));
      dialog.append(body, dialogFooter([
        button("btn", s()["common.cancel"], () => close("cancel"), false, "x"),
        button("btn danger", s()["overwrite.do"], () => close("ok"), false, "alert"),
      ]));
      focusLater(dialog.querySelectorAll("button")[0] as HTMLButtonElement);
    });
    if (choice !== "ok") return;
    const again = await confirmTyped(fmt(s()["overwrite.confirm"], [plan.host]), s()["overwrite.do"], "alert");
    if (!again) return;
    try {
      await runBusy(s()["shares.overwrite"], () => api.runOverwrite(), true);
      await refreshProbe();
      return;
    } catch (err) {
      if (explain(err).key !== "pull.stale") throw err;
      await alert(s()["overwrite.stale"]);
      plan = await api.planOverwrite(row.url);
    }
  }
}

async function viewLock(row: ShareRow) {
  await lockDialog({ share: row.url, machine: row.lockMachine, user: row.lockUser, started: row.lockStarted }, null);
  void refreshProbe();
}

async function startAttach(share: string) {
  await runBusy(s()["foot.attaching"], () => api.prepareAttach(share), true);
  try {
    await runBusy(s()["foot.attaching"], () => api.adoptAttach());
  } catch (err) {
    ui.tab = "changes";
    clearSendForm();
    await loadSnap();
    throw err;
  }
  ui.tab = "changes";
  clearSendForm();
  clearEdit();
  await loadSnap();
}

function clearSendForm() {
  ui.form.summary = "";
  ui.form.part = "";
  ui.form.changed = "";
  ui.form.reason = "";
}

async function cancelAttachNow() {
  const yes = await ask(s()["changes.attach.cancel.ask"], s()["changes.attach.cancel"], s()["common.cancel"], false, false, "undo");
  if (!yes) return;
  await api.cancelAttach();
  clearEdit();
  await loadSnap();
}

async function finishAttachNow() {
  await api.finishAttach();
  await loadSnap();
}

function clearEdit() {
  ui.editing = false;
  ui.editText = "";
  ui.editBase = "";
  ui.editPath = "";
}

async function loadEditText(path: string) {
  if (!path || ui.editPath === path) return;
  const text = await api.readWorkFile(path);
  if (ui.file !== path) return;
  if (text.binary) {
    clearEdit();
    return;
  }
  ui.editPath = path;
  ui.editText = text.text;
  ui.editBase = text.text;
  ui.editing = false;
  render();
}

async function beginEdit() {
  const text = await api.readWorkFile(ui.file);
  if (text.binary) return;
  ui.editing = true;
  ui.editPath = ui.file;
  ui.editText = text.text;
  ui.editBase = text.text;
  render();
  document.querySelector<HTMLTextAreaElement>("[data-focus='edit']")?.focus();
}

async function saveEdit() {
  await api.writeWorkFile(ui.file, ui.editText);
  ui.editing = false;
  ui.editBase = ui.editText;
  ui.editPath = ui.file;
  ui.diff = null;
  ui.diffKey = "";
  workDiffGen += 1;
  await loadSnap();
}

async function dropHunk(path: string, index: number) {
  const yes = await ask(s()["changes.discard.hunk.ask"], s()["changes.discard.hunk"], s()["common.cancel"], false, false, "undo");
  if (!yes) return;
  await api.discardHunk(path, index);
  clearEdit();
  ui.diff = null;
  ui.diffKey = "";
  workDiffGen += 1;
  await loadSnap();
}

async function takeShareVersion(path: string) {
  clearEdit();
  await api.discardFile(path);
  ui.diff = null;
  ui.diffKey = "";
  workDiffGen += 1;
  await loadSnap();
  if (ui.file) void guard(loadWorkDiff);
}

async function discardOne(path: string) {
  const yes = await ask(s()["changes.discard.ask"], s()["changes.menu.discard"], s()["common.cancel"], false, false, "undo");
  if (!yes) return;
  await api.discardFile(path);
  clearEdit();
  ui.diff = null;
  ui.diffKey = "";
  workDiffGen += 1;
  await loadSnap();
}

async function discardAllNow() {
  const yes = await ask(s()["changes.discard.all.ask"], s()["changes.discard.all"], s()["common.cancel"], false, false, "undo");
  if (!yes) return;
  await runBusy(s()["changes.discard.all"], () => api.discardAll());
  clearEdit();
  ui.file = "";
  ui.diff = null;
  ui.diffKey = "";
  workDiffGen += 1;
  await loadSnap();
}

async function pickSide(side: string) {
  const file = ui.conflicts.find((item) => item.path === ui.file);
  if (!file) return;
  if (side === "manual" && ui.editing) await saveEdit();
  const paths = file.group
    ? ui.conflicts.filter((item) => item.group === file.group).map((item) => item.path)
    : [file.path];
  if (!paths.includes(file.path)) paths.push(file.path);
  if (ui.conflictGate != null) {
    for (const path of paths) ui.conflictChoices.set(path, side);
    render();
    return;
  }
  const kind = ui.conflictKind || current().repo.conflict || "merge";
  await api.resolveConflict(kind, paths.map((path) => ({ path, side })));
  clearEdit();
  ui.diff = null;
  ui.diffKey = "";
  workDiffGen += 1;
  await loadSnap();
}

async function continueGate() {
  const id = ui.conflictGate;
  if (id == null) return;
  const choices = ui.conflicts.map((file) => ({ path: file.path, side: ui.conflictChoices.get(file.path) || "" }));
  if (choices.some((item) => !item.side)) return;
  ui.conflictGate = null;
  ui.conflictChoices.clear();
  await api.gateReply({ id, choices });
}

async function deferGate() {
  const id = ui.conflictGate;
  if (id == null) return;
  ui.conflictGate = null;
  ui.conflictChoices.clear();
  await api.gateReply({ id, cancel: true });
  render();
}

async function createFirst() {
  const snap = current();
  if (!snap.author.trim()) {
    await alert(s()["err.no_author"]);
    return;
  }
  const patterns = await ignoreDialog();
  if (!patterns) return;
  const outcomes = await runBusy(s()["foot.creating"], () => api.createFirst(patterns), true);
  ui.tab = "shares";
  await loadSnap();
  showPush({ needPull: outcomes.some((item) => item.kind === "newer"), outcomes }, false);
  render();
  void refreshProbe();
}

async function stopDialog() {
  await modal(false, (dialog, close) => {
    dialog.classList.add("picker");
    let mode: "stop" | "again" = "stop";
    let applying = false;
    let focusPath = "";
    let searchSerial = 0;
    let searchTimer = 0;
    let search: api.ProjectLookup | null = null;
    let searchFailed = "";
    const selected = new Set<string>();
    const open = new Set<string>();
    const cache = new Map<string, ProjectNode[]>();
    const loading = new Set<string>();
    const failed = new Map<string, string>();
    let rules: ProjectNode[] | null = null;
    let rulesLoading = false;
    let rulesFailed = "";

    dialog.append(title(s()["changes.stop.title"]));
    const body = el("div", "body");
    const explainText = el("p", "", s()["changes.stop.explain"]);
    const modes = el("div", "seg");
    const stopMode = button("seg-btn on", s()["changes.stop.do"], () => setMode("stop"));
    const againMode = button("seg-btn", s()["changes.stop.again"], () => setMode("again"));
    modes.append(stopMode, againMode);
    const searchField = el("label", "field stop-search");
    const input = document.createElement("input");
    input.type = "search";
    input.placeholder = s()["changes.stop.search"];
    input.spellcheck = false;
    input.addEventListener("input", () => {
      window.clearTimeout(searchTimer);
      const text = input.value.trim();
      searchTimer = window.setTimeout(() => { void runSearch(text); }, 180);
    });
    searchField.append(input);
    const tree = el("div", "tree");
    const count = el("p", "note", "");
    count.hidden = true;
    body.append(explainText, modes, searchField, tree, count);

    const removeBtn = button("btn", s()["changes.stop.do"], () => { void apply(); }, true, "minus");
    const againBtn = button("btn", s()["changes.stop.again"], () => { void apply(); }, true, "undo");
    againBtn.hidden = true;
    const cancelBtn = button("btn", s()["common.cancel"], () => close("cancel"), false, "x");
    dialog.append(body, dialogFooter([removeBtn, againBtn, cancelBtn]));
    focusLater(cancelBtn);
    paintTree();

    function setMode(next: "stop" | "again") {
      if (mode === next || applying) return;
      mode = next;
      selected.clear();
      stopMode.classList.toggle("on", mode === "stop");
      againMode.classList.toggle("on", mode === "again");
      explainText.textContent = s()[mode === "stop" ? "changes.stop.explain" : "changes.stop.explain_again"];
      searchField.hidden = mode !== "stop";
      paintTree();
      paintFoot();
    }

    function covered(path: string) {
      for (const item of selected) if (underPath(item, path)) return true;
      return false;
    }

    function toggle(node: ProjectNode, on: boolean) {
      focusPath = node.path;
      if (on) {
        if (mode === "stop") {
          for (const item of [...selected]) if (underPath(node.path, item)) selected.delete(item);
        }
        selected.add(node.path);
      } else selected.delete(node.path);
      paintTree();
      paintFoot();
    }

    function paintFoot() {
      removeBtn.hidden = mode !== "stop";
      againBtn.hidden = mode !== "again";
      const action = mode === "stop" ? removeBtn : againBtn;
      action.disabled = selected.size === 0 || applying;
      cancelBtn.disabled = applying;
      count.hidden = selected.size === 0;
      count.textContent = fmt(s()["changes.stop.count"], [String(selected.size)]);
    }

    function paintTree() {
      const top = tree.scrollTop;
      tree.replaceChildren();
      tree.removeAttribute("aria-busy");
      const query = input.value.trim();
      if (mode === "again") paintAgain();
      else if (query) paintSearch();
      else paintBranch("", 0);
      tree.scrollTop = top;
      if (focusPath) {
        const row = Array.from(tree.querySelectorAll<HTMLElement>(".tree-row")).find((item) => item.dataset.path === focusPath);
        row?.querySelector("input")?.focus();
        focusPath = "";
      }
      paintFoot();
    }

    function showWaiting(depth: number) {
      tree.setAttribute("aria-busy", "true");
      if (!tree.querySelector(".sr")) tree.prepend(el("div", "sr", s()["changes.stop.loading"]));
      const count = depth === 0 ? 6 : 3;
      for (let i = 0; i < count; i += 1) {
        const row = el("div", "tree-row sk");
        row.setAttribute("aria-hidden", "true");
        row.style.paddingLeft = `${8 + depth * 16}px`;
        row.append(el("span", "tree-gap"), bone("path"));
        tree.append(row);
      }
    }

    function paintBranch(parent: string, depth: number) {
      if (failed.has(parent) && !cache.has(parent)) {
        tree.append(treeNote(failed.get(parent) || "", depth));
        return;
      }
      const nodes = cache.get(parent);
      if (!nodes) {
        showWaiting(depth);
        void ensure(parent);
        return;
      }
      if (!nodes.length && depth === 0) {
        tree.append(el("div", "empty", s()["changes.stop.empty"]));
        return;
      }
      for (const node of nodes) {
        tree.append(treeRow(node, depth, node.name, true));
        if (node.directory && open.has(node.path)) paintBranch(node.path, depth + 1);
      }
    }

    function paintSearch() {
      if (!search && !searchFailed) {
        showWaiting(0);
        return;
      }
      if (searchFailed) {
        tree.append(el("div", "empty", searchFailed));
        return;
      }
      const nodes = search?.nodes ?? [];
      if (!nodes.length) {
        tree.append(el("div", "empty", s()["changes.stop.none"]));
        return;
      }
      for (const node of nodes) tree.append(treeRow(node, 0, node.directory ? `${node.path}/` : node.path, false));
      if (search?.truncated) tree.append(el("div", "tree-note", s()["changes.stop.more"]));
    }

    function paintAgain() {
      if (rulesFailed && !rules) {
        tree.append(el("div", "empty", rulesFailed));
        return;
      }
      if (!rules) {
        showWaiting(0);
        void ensureRules();
        return;
      }
      if (!rules.length) {
        tree.append(el("div", "empty", s()["changes.stop.again_empty"]));
        return;
      }
      for (const node of rules) tree.append(treeRow(node, 0, node.directory ? `${node.path}/` : node.path, false));
    }

    function treeNote(text: string, depth: number) {
      const note = el("div", "tree-note", text);
      note.style.paddingLeft = `${28 + depth * 16}px`;
      return note;
    }

    function treeRow(node: ProjectNode, depth: number, label: string, branch: boolean) {
      const row = el("div", "tree-row");
      row.dataset.path = node.path;
      row.style.paddingLeft = `${8 + depth * 16}px`;
      row.title = node.path;
      if (branch && node.directory) {
        const opened = open.has(node.path);
        const twist = el("button", opened ? "tree-twist open" : "tree-twist");
        twist.type = "button";
        twist.tabIndex = -1;
        twist.setAttribute("aria-label", node.path);
        twist.innerHTML = glyph("chevron");
        twist.addEventListener("click", (event) => {
          event.preventDefault();
          event.stopPropagation();
          if (opened) open.delete(node.path);
          else open.add(node.path);
          paintTree();
        });
        row.append(twist);
      } else row.append(el("span", "tree-gap"));
      const check = el("label", "check");
      const box = document.createElement("input");
      box.type = "checkbox";
      const locked = applying || (mode === "stop" && (node.ignored || node.protected || covered(node.path)));
      box.disabled = locked;
      box.checked = mode === "stop" && (node.ignored || node.protected) ? false : selected.has(node.path) || (mode === "stop" && covered(node.path));
      box.addEventListener("change", () => toggle(node, box.checked));
      const name = el("span", "path", label);
      name.title = node.path;
      check.append(box, name);
      row.append(check);
      if (mode === "stop" && node.ignored) row.append(el("span", "tag wait", s()["changes.stop.skipped"]));
      return row;
    }

    async function ensure(path: string) {
      if (cache.has(path) || loading.has(path)) return;
      loading.add(path);
      try {
        cache.set(path, await api.projectChildren(path));
        failed.delete(path);
      } catch (err) {
        failed.set(path, explain(err).text);
      } finally {
        loading.delete(path);
        if (mode === "stop" && !input.value.trim()) paintTree();
      }
    }

    async function ensureRules() {
      if (rules || rulesLoading) return;
      rulesLoading = true;
      try {
        rules = await api.ignoredRules();
        rulesFailed = "";
      } catch (err) {
        rulesFailed = explain(err).text;
      } finally {
        rulesLoading = false;
      }
      if (mode === "again") paintTree();
    }

    async function runSearch(text: string) {
      const serial = ++searchSerial;
      if (!text) {
        search = null;
        searchFailed = "";
        if (mode === "stop") paintTree();
        return;
      }
      search = null;
      searchFailed = "";
      if (mode === "stop") paintTree();
      try {
        const found = await api.projectSearch(text);
        if (serial !== searchSerial) return;
        search = found;
      } catch (err) {
        if (serial !== searchSerial) return;
        searchFailed = explain(err).text;
      }
      if (serial === searchSerial && mode === "stop") paintTree();
    }

    async function apply() {
      const paths = [...selected];
      if (!paths.length || applying) return;
      applying = true;
      paintTree();
      try {
        if (mode === "stop") await runBusy(s()["changes.stop.do"], () => api.stopPaths(paths));
        else await runBusy(s()["changes.stop.again"], () => api.restorePaths(paths));
        await loadSnap();
        close("done");
      } catch (err) {
        applying = false;
        paintTree();
        await showError(err);
      }
    }
  });
}

function underPath(parent: string, child: string) {
  return child.toLowerCase().startsWith(`${parent.toLowerCase()}/`);
}

async function fileMenu(x: number, y: number, file: WorkFile) {
  const id = await menuAt(x, y, [
    { id: "stop", label: s()["changes.menu.stop"], disabled: ui.busy || current().repo.foreign },
    { id: "discard", label: s()["changes.menu.discard"], disabled: ui.busy || current().repo.foreign },
  ]);
  if (id === "stop") {
    const yes = await ask(fmt(s()["changes.stop.ask"], [file.path]), s()["changes.stop.do"], s()["common.cancel"], false, false, "minus");
    if (!yes) return;
    await guard(async () => {
      await api.stopSending(file.path);
      await loadSnap();
    });
  } else if (id === "discard") {
    await guard(() => discardOne(file.path));
  }
}

async function commitMenu(x: number, y: number, row: api.HistoryRow) {
  const id = await menuAt(x, y, [{
    id: "revert",
    label: s()["history.menu.revert"],
    disabled: row.merge || ui.busy || current().repo.foreign,
    title: row.merge ? s()["history.revert.no"] : "",
  }]);
  if (id !== "revert") return;
  const yes = await ask(s()["history.revert.ask"], s()["history.menu.revert"], s()["common.cancel"], false, false, "undo");
  if (!yes) return;
  await guard(async () => {
    const subject = await runBusy(s()["history.menu.revert"], () => api.revertCommit(row.oid));
    ui.form.summary = fmt(s()["msg.revert"], [subject]);
    ui.tab = "changes";
    await loadSnap();
  });
}

async function openShareHistory(row: ListedShare) {
  if (!row.oid || ui.busy) return;
  ui.share = row.url;
  const host = row.host || hostOf(row.url);
  const listed = await runBusy(fmt(s()["foot.checking"], [host]), () => api.shareHistory(row.url), true);
  await shareHistoryDialog(row.url, listed);
}

async function shareHistoryDialog(url: string, listed: api.HistoryRow[]) {
  const rows = listed;
  let filter = "";
  let oid = rows[0]?.oid ?? "";
  let files: WorkFile[] = [];
  let filePath = "";
  let diff: DiffView | null = null;
  let filesLoading = false;
  let diffLoading = false;
  let serial = 0;
  let split = ui.split;
  let body: HTMLElement | null = null;

  function paintBox() {
    if (!body?.isConnected) return;
    const focus = (document.activeElement as HTMLElement | null)?.dataset.focus || "";
    const caret = document.activeElement instanceof HTMLInputElement ? document.activeElement.selectionStart : null;
    const scrolls = new Map<string, number>();
    body.querySelectorAll<HTMLElement>("[data-scroll]").forEach((node) => {
      if (node.dataset.scroll) scrolls.set(node.dataset.scroll, node.scrollTop);
    });
    body.replaceChildren(layout());
    flushCode();
    if (focus) {
      const next = body.querySelector<HTMLInputElement>(`[data-focus="${CSS.escape(focus)}"]`);
      next?.focus();
      if (next && caret != null) next.setSelectionRange(caret, caret);
    }
    scrolls.forEach((top, key) => {
      const node = body?.querySelector<HTMLElement>(`[data-scroll="${CSS.escape(key)}"]`);
      if (node) node.scrollTop = top;
    });
  }

  function layout() {
    const visible = rows.filter((item) => matchHistory(item, filter));
    const listPane = el("div", "pane");
    const search = el("label", "search");
    const mark = el("span", "ico");
    mark.innerHTML = glyph("search");
    const filterInput = document.createElement("input");
    filterInput.className = "line";
    filterInput.placeholder = s()["history.filter"];
    filterInput.setAttribute("aria-label", s()["history.filter"]);
    filterInput.dataset.focus = "share-filter";
    filterInput.value = filter;
    filterInput.addEventListener("input", () => { filter = filterInput.value; paintBox(); });
    search.append(mark, filterInput);
    const list = el("div", "scroll");
    list.dataset.scroll = "share-history";
    if (!visible.length) list.append(el("div", "empty", filter ? s()["history.filter.empty"] : s()["history.empty"]));
    else {
      for (const item of visible) {
        const choice = el("button", item.oid === oid ? "commit on" : "commit");
        choice.type = "button";
        choice.append(el("div", "", item.title), el("div", "meta", item.meta));
        choice.addEventListener("click", () => { void guard(() => load(item.oid)); });
        list.append(choice);
      }
    }
    listPane.append(search, list);
    const right = el("div", "pane hist");
    const chosen = rows.find((item) => item.oid === oid);
    if (chosen) {
      const message = el("div", "message scroll", chosen.detail);
      message.dataset.scroll = "share-message";
      right.append(message);
    }
    right.append(filePane());
    const file = files.find((item) => item.path === filePath);
    const frame = el("div", "code-frame");
    if (file) frame.append(codeHead(file.path, file.status));
    else if (filesLoading || diffLoading) frame.append(skeletonCodeHead());
    const scroll = el("div", "scroll code-scroll");
    scroll.dataset.scroll = "share-diff";
    paintDiff(scroll, file?.path || "");
    frame.append(scroll);
    right.append(frame);
    const path = el("div", "share-hist-path", url);
    path.title = url;
    const wrap = el("div", "share-hist");
    wrap.append(path, histSplit(listPane, right));
    return wrap;
  }

  function filePane() {
    const node = el("div", "scroll hist-files");
    node.dataset.scroll = "share-hfiles";
    if (filesLoading && files.length === 0) {
      node.setAttribute("aria-busy", "true");
      node.append(skeletonFileRows(4));
      return node;
    }
    if (!files.length) {
      node.append(el("div", "empty", oid ? s()["history.no_files"] : ""));
      return node;
    }
    node.append(fileHead("", () => paintBox()));
    appendFiles(node, {
      files,
      selected: filePath,
      scope: "share",
      repaint: () => paintBox(),
      onPick: (item) => { void guard(() => loadFile(item)); },
    });
    return node;
  }

  function paintDiff(host: HTMLElement, path: string) {
    if (!diff) {
      clearCode(host);
      if (diffLoading) {
        host.setAttribute("aria-busy", "true");
        host.replaceChildren(skeletonDiff());
      } else {
        host.removeAttribute("aria-busy");
        host.replaceChildren(el("div", "empty", ""));
      }
      return;
    }
    host.removeAttribute("aria-busy");
    if (diff.binary) {
      clearCode(host);
      host.replaceChildren(el("div", "empty", s()["changes.binary"]));
      return;
    }
    const lines = codeLines(diff);
    if (!lines.some((line) => line.kind !== "gap")) {
      clearCode(host);
      host.replaceChildren(el("div", "empty", s()["history.diff.empty"]));
      return;
    }
    const more = diff.hidden > 0 ? fmt(s()["changes.diff.more"], [String(diff.hidden)]) : "";
    mountCode(host, lines, path, more, { before: s()["changes.diff.before"], after: s()["changes.diff.after"] });
  }

  function histSplit(left: HTMLElement, right: HTMLElement) {
    const node = el("div", "split");
    left.style.width = `${Math.round(split * 100)}%`;
    left.style.flex = "none";
    right.style.flex = "1";
    const grip = el("div", "grip");
    grip.addEventListener("mousedown", (event) => {
      event.preventDefault();
      const move = (ev: MouseEvent) => {
        const rect = node.getBoundingClientRect();
        const width = Math.min(rect.width - 180, Math.max(180, ev.clientX - rect.left));
        split = rect.width ? width / rect.width : split;
        left.style.width = `${width}px`;
      };
      const up = () => {
        document.removeEventListener("mousemove", move);
        document.removeEventListener("mouseup", up);
      };
      document.addEventListener("mousemove", move);
      document.addEventListener("mouseup", up);
    });
    node.append(left, grip, right);
    return node;
  }

  async function load(next: string) {
    if (next === oid && (filesLoading || files.length > 0 || diff)) return;
    const ticket = ++serial;
    oid = next;
    files = [];
    filePath = "";
    diff = null;
    filesLoading = true;
    diffLoading = true;
    paintBox();
    try {
      const found = await api.historyFiles(next);
      if (!body?.isConnected || ticket !== serial) return;
      files = found;
      filesLoading = false;
      filePath = found[0]?.path ?? "";
      const file = found.find((item) => item.path === filePath);
      if (!file) {
        diffLoading = false;
        paintBox();
        return;
      }
      paintBox();
      const text = await api.historyDiff(next, file.path, file.status);
      if (!body?.isConnected || ticket !== serial || filePath !== file.path) return;
      diff = text;
      diffLoading = false;
      paintBox();
    } catch (err) {
      if (!body?.isConnected || ticket !== serial) return;
      filesLoading = false;
      diffLoading = false;
      paintBox();
      throw err;
    }
  }

  async function loadFile(item: WorkFile) {
    if (filePath === item.path && diff) return;
    const ticket = ++serial;
    const currentOid = oid;
    filePath = item.path;
    diff = null;
    diffLoading = true;
    paintBox();
    try {
      const text = await api.historyDiff(currentOid, item.path, item.status);
      if (!body?.isConnected || ticket !== serial || oid !== currentOid || filePath !== item.path) return;
      diff = text;
    } catch (err) {
      if (!body?.isConnected || ticket !== serial) return;
      throw err;
    } finally {
      if (body?.isConnected && ticket === serial) {
        diffLoading = false;
        paintBox();
      }
    }
  }

  await modal(true, (dialog, close) => {
    dialog.classList.add("share-hist");
    body = el("div", "body");
    dialog.append(
      title(s()["shares.history.title"]),
      body,
      dialogFooter([button("btn", s()["common.close"], () => close("ok"), false, "x")]),
    );
    paintBox();
    if (oid) void guard(() => load(oid));
    focusLater(body.querySelector<HTMLElement>("[data-focus='share-filter']"));
  });
}

async function shareMenu(x: number, y: number) {
  const snap = current();
  const row = shareRows(snap).find((item) => item.url === ui.share);
  const slot = slotAction(snap, row);
  const items: MenuItem[] = [];
  if (row?.oid) items.push({ id: "history", label: s()["shares.history"], icon: "history", disabled: ui.busy });
  if (row?.relation !== "match") {
    items.push({ id: "push", label: s()["shares.push_one"], icon: "up", disabled: !sharePushable(row) || !onMain(snap) || ui.busy });
  }
  items.push(
    { id: "slot", label: slot.label, icon: slot.icon, disabled: !slot.enabled },
    { id: "lock", label: s()["shares.view_lock"], icon: "lock", disabled: !row?.lockMachine },
    { id: "remove", label: s()["shares.remove"], icon: "minus", disabled: !row || ui.busy },
    { id: "overwrite", label: s()["shares.overwrite"], icon: "alert", danger: true, disabled: row?.relation !== "diverged" || !onMain(snap) },
  );
  const id = await menuAt(x, y, items);
  if (id === "history" && row) await guard(() => openShareHistory(row));
  else if (id === "push" && row) await guard(() => doPush([row.url]));
  else if (id === "slot") await guard(() => runSlot(slot.run, row));
  else if (id === "lock" && row) await viewLock(row);
  else if (id === "remove") await guard(() => removeShare(row));
  else if (id === "overwrite") await guard(() => overwrite(row));
}

async function openConflicts() {
  ui.tab = "changes";
  ui.conflictKind = current().repo.conflict || ui.conflictKind || "merge";
  ui.conflicts = await api.conflictFiles();
  clearEdit();
  if (!ui.conflicts.some((file) => file.path === ui.file)) {
    ui.file = ui.conflicts[0]?.path || ui.file;
    ui.diff = null;
    ui.diffKey = "";
    ui.diffLoading = Boolean(ui.file);
  }
  render();
  if (ui.file) void guard(loadWorkDiff);
}

async function renameNow() {
  const snap = current();
  const yes = await ask(fmt(s()["branch.rename.ask"], [snap.repo.branch]), s()["branch.rename.do"], s()["branch.rename.later"], true, true, "pencil", "clock");
  if (!yes) return;
  await guard(async () => {
    await runBusy(s()["status.rename_main"], () => api.renameMain());
    await loadSnap();
    await refreshProbe();
  });
}

async function pickAndOpen() {
  const path = await api.pickFolder();
  if (path) await openPath(path);
}

function folderPop(anchor: HTMLElement) {
  const snap = current();
  const items: MenuItem[] = snap.recent.map((path) => ({
    id: path,
    label: path.split(/[\\/]/).filter(Boolean).pop() || path,
    detail: path,
    on: path === snap.projectPath,
  }));
  items.push({ id: "::other", label: s()["project.other"] });
  void askMenu(anchor, items, null, false).then((result) => {
    if (result.pick === "::other") void pickAndOpen();
    else if (result.pick) void openPath(result.pick);
  });
}

async function openPath(path: string) {
  const opened = await api.openProject(path);
  if (opened.kind === "git-file") {
    await alert(s()["err.git_file"]);
    return;
  }
  if (opened.kind === "nested") {
    const yes = await ask(fmt(s()["open.root.ask"], [opened.root]), s()["open.root.do"], s()["common.cancel"], true, true, "folder");
    if (yes) await openPath(opened.root);
    return;
  }
  if (opened.kind === "missing") {
    await alert(s()["welcome.missing"]);
    return;
  }
  clearNotices();
  ui.history = [];
  ui.historyFor = "";
  ui.histFiles = [];
  ui.histFilesFor = "";
  ui.commit = "";
  ui.commitFile = "";
  ui.file = "";
  ui.diff = null;
  ui.diffKey = "";
  ui.filter = "";
  ui.historyLoading = false;
  ui.histFilesLoading = false;
  ui.diffLoading = false;
  ui.filesLoading = true;
  ui.tab = "changes";
  historySerial += 1;
  detailSerial += 1;
  workDiffKey = "";
  workDiffGen += 1;
  render();
  await loadSnap();
  await maybeRename();
  await maybeResumeAttach();
  if (ui.snap?.repo.hasCommit) void refreshProbe();
}

async function maybeRename() {
  const snap = ui.snap;
  if (!snap?.repo.missingMain || ui.renameAsked.has(snap.projectPath)) return;
  ui.renameAsked.add(snap.projectPath);
  await renameNow();
}

function languagePop(anchor: HTMLElement) {
  const items: MenuItem[] = ([
    ["vi", "Tiếng Việt", flagVi()],
    ["zh-CN", "简体中文", flagCn()],
    ["en", "English", flagGb()],
  ] as const).map(([id, label, mark]) => ({
    id,
    label,
    mark,
    on: id === ui.snap?.language,
  }));
  void askMenu(anchor, items, null, false).then(async (result) => {
    if (!result.pick || !ui.snap) return;
    const strings = await api.setLanguage(result.pick);
    if (!ui.snap) return;
    ui.snap.strings = strings;
    ui.snap.language = result.pick;
    render();
  });
}

function authorPop(anchor: HTMLElement) {
  const snap = current();
  const names = snap.authors.slice();
  if (snap.author && !names.includes(snap.author)) names.unshift(snap.author);
  const items: MenuItem[] = names.map((name) => ({
    id: name,
    label: name,
    on: name === snap.author,
    drop: s()["common.remove"],
  }));
  void askMenu(anchor, items, { value: "", placeholder: s()["author.placeholder"] }, false).then((result) => {
    void guard(() => applyAuthorMenu(result));
  });
}

async function applyAuthorMenu(result: MenuOutcome) {
  if (!ui.snap || ui.busy) return;
  let changed = false;
  for (const name of result.dropped) {
    const trimmed = name.trim();
    if (!trimmed || !ui.snap.authors.includes(trimmed)) continue;
    await api.removeAuthor(trimmed);
    if (!ui.snap) return;
    ui.snap.authors = ui.snap.authors.filter((item) => item !== trimmed);
    if (ui.snap.author === trimmed) ui.snap.author = ui.snap.authors[0] || "";
    changed = true;
  }
  const next = (result.pick || result.text).trim();
  if (next && ui.snap && !(next === ui.snap.author && ui.snap.authors.includes(next))) {
    await api.setAuthor(next);
    if (!ui.snap) return;
    ui.snap.author = next;
    ui.snap.authors = [next, ...ui.snap.authors.filter((item) => item !== next)].slice(0, 10);
    changed = true;
  }
  if (changed) render();
}

type MenuItem = { id: string; label: string; detail?: string; mark?: string; icon?: Glyph; danger?: boolean; drop?: string; on?: boolean; disabled?: boolean; title?: string };
type MenuInput = { value: string; placeholder: string };
type MenuOutcome = { pick: string; text: string; dropped: string[] };
type MenuWork = { x: number; y: number; w: number; h: number };
type MenuSpec = {
  token: number;
  x: number;
  y: number;
  top: number;
  work: MenuWork | null;
  items: MenuItem[];
  input: MenuInput | null;
  narrow: boolean;
};

const menuNone: MenuOutcome = { pick: "", text: "", dropped: [] };
let menuReady = false;
let menuToken = 0;
let menuQuiet = 0;
let menuOpen = false;
let menuPending: { token: number; resolve: (value: MenuOutcome) => void } | null = null;

function menuAt(x: number, y: number, items: MenuItem[]) {
  return askMenu({ x, y }, items, null, true).then((result) => result.pick);
}

async function askMenu(at: HTMLElement | { x: number; y: number }, items: MenuItem[], input: MenuInput | null, narrow: boolean) {
  if (!menuReady) await waitMenu();
  const point = menuReady ? await screenPoint(at) : null;
  if (!point) return inlineMenu(at, items, input, narrow);
  const token = ++menuToken;
  const spec: MenuSpec = { token, ...point, items, input, narrow };
  menuOpen = true;
  menuQuiet = Number.POSITIVE_INFINITY;
  if (menuPending) menuPending.resolve(menuNone);
  return new Promise<MenuOutcome>((resolve) => {
    menuPending = { token, resolve };
    void emitTo("menu", "menu-show", spec);
  });
}

function waitMenu() {
  if (menuReady) return Promise.resolve();
  return new Promise<void>((resolve) => {
    const timer = window.setInterval(() => {
      if (!menuReady) return;
      window.clearInterval(timer);
      resolve();
    }, 40);
    window.setTimeout(() => {
      window.clearInterval(timer);
      resolve();
    }, 1200);
  });
}

async function screenPoint(at: HTMLElement | { x: number; y: number }) {
  try {
    const win = getCurrentWindow();
    const scale = await win.scaleFactor();
    const origin = await win.innerPosition();
    const monitor = await currentMonitor();
    const work = monitor
      ? { x: monitor.workArea.position.x, y: monitor.workArea.position.y, w: monitor.workArea.size.width, h: monitor.workArea.size.height }
      : null;
    if (at instanceof HTMLElement) {
      const rect = at.getBoundingClientRect();
      return { x: origin.x + rect.left * scale, y: origin.y + rect.bottom * scale, top: origin.y + rect.top * scale, work };
    }
    return { x: origin.x + at.x * scale, y: origin.y + at.y * scale, top: origin.y + at.y * scale, work };
  } catch {
    return null;
  }
}

function finishMenu(token: number, outcome: MenuOutcome) {
  if (!menuPending || menuPending.token !== token) return;
  const resolve = menuPending.resolve;
  menuPending = null;
  menuOpen = false;
  menuQuiet = Date.now() + 500;
  resolve(outcome);
}

function closePop() {
  clearPop(popNode());
  if (menuOpen) {
    menuOpen = false;
    menuQuiet = Date.now() + 500;
    void emitTo("menu", "menu-hide", {});
  }
  if (!menuPending) return;
  const pending = menuPending;
  menuPending = null;
  pending.resolve(menuNone);
}

function inlineMenu(at: HTMLElement | { x: number; y: number }, items: MenuItem[], input: MenuInput | null, narrow: boolean) {
  return new Promise<MenuOutcome>((resolve) => {
    const pop = popNode();
    clearPop(pop);
    let done = false;
    const dropped: string[] = [];
    const close = (pick: string, text: string) => {
      if (done) return;
      done = true;
      const gone = dropped.slice();
      clearPop(pop);
      resolve({ pick, text, dropped: gone });
    };
    const field = fillPop(pop, items, input, narrow, close, dropped);
    if (at instanceof HTMLElement) placePop(pop, at);
    else {
      const width = pop.offsetWidth;
      const height = pop.offsetHeight;
      let left = at.x;
      let top = at.y;
      if (left + width > window.innerWidth - 8) left = Math.max(8, window.innerWidth - width - 8);
      if (top + height > window.innerHeight - 8) top = Math.max(8, at.y - height);
      pop.style.left = `${left}px`;
      pop.style.top = `${top}px`;
    }
    field?.focus();
    setTimeout(() => {
      const away = (event: MouseEvent) => {
        if (pop.contains(event.target as Node)) return;
        document.removeEventListener("mousedown", away);
        const text = field && field.value.trim() && field.value.trim() !== (input?.value ?? "").trim() ? field.value : "";
        close("", text);
      };
      document.addEventListener("mousedown", away);
    }, 0);
  });
}

function placePop(pop: HTMLElement, anchor: HTMLElement) {
  const margin = 8;
  const gap = 6;
  const rect = anchor.getBoundingClientRect();
  pop.style.left = "0px";
  pop.style.top = "0px";
  const width = pop.offsetWidth;
  const height = Math.min(pop.offsetHeight, 320);
  let left = rect.left;
  if (left + width > window.innerWidth - margin) left = Math.max(margin, window.innerWidth - margin - width);
  const below = window.innerHeight - rect.bottom - gap - margin;
  const above = rect.top - gap - margin;
  const up = height > below && above > below;
  const top = up ? Math.max(margin, rect.top - gap - height) : rect.bottom + gap;
  pop.style.left = `${Math.max(margin, left)}px`;
  pop.style.top = `${top}px`;
}

let menuShrink: Promise<void> = Promise.resolve();

function shrinkMenu(delta: number) {
  if (delta <= 0 || !document.documentElement.classList.contains("menu-host")) return;
  menuShrink = menuShrink.then(async () => {
    const win = getCurrentWindow();
    const scale = await win.scaleFactor();
    const size = await win.innerSize();
    const next = size.height - Math.round(delta * scale);
    if (next < size.height) await win.setSize(new PhysicalSize(size.width, Math.max(1, next)));
  }).catch(() => undefined);
}

function fillPop(pop: HTMLElement, items: MenuItem[], input: MenuInput | null, narrow: boolean, act: (pick: string, text: string) => void, dropped: string[]) {
  pop.className = narrow ? "pop menu" : "pop";
  pop.replaceChildren();
  const list = el("div", "pop-list");
  for (const item of items) {
    if (item.drop) {
      const row = el("div", item.on ? "pop-row on" : "pop-row");
      const name = el("button", "name", item.label);
      name.type = "button";
      name.disabled = Boolean(item.disabled);
      if (item.title) name.title = item.title;
      name.addEventListener("click", () => { if (!item.disabled) act(item.id, ""); });
      const remove = el("button", "drop");
      remove.innerHTML = glyph("x");
      remove.type = "button";
      remove.title = item.drop;
      remove.setAttribute("aria-label", item.drop);
      remove.addEventListener("mousedown", (event) => event.preventDefault());
      remove.addEventListener("click", () => {
        const top = list.scrollTop;
        const height = row.offsetHeight;
        const above = row.getBoundingClientRect().top - list.getBoundingClientRect().top + top < top;
        const before = pop.offsetHeight;
        row.remove();
        dropped.push(item.id);
        list.scrollTop = above ? Math.max(0, top - height) : top;
        shrinkMenu(before - pop.offsetHeight);
      });
      row.append(name, remove);
      list.append(row);
      continue;
    }
    const node = el("button", item.on ? "on" : "");
    node.type = "button";
    node.disabled = Boolean(item.disabled);
    if (item.title) node.title = item.title;
    if (item.danger) node.classList.add("danger");
    if (item.icon || item.mark) node.classList.add("marked");
    if (item.icon) node.append(chipIcon(item.icon));
    if (item.mark) {
      const badge = el("span", "flag");
      badge.innerHTML = item.mark;
      node.append(badge);
    }
    if (item.detail) node.append(el("div", "", item.label), el("div", "path", item.detail));
    else if (item.icon || item.mark) node.append(el("span", "", item.label));
    else node.textContent = item.label;
    node.addEventListener("click", () => { if (!item.disabled) act(item.id, ""); });
    list.append(node);
  }
  pop.append(list);
  if (!input) return null;
  const field = document.createElement("input");
  field.className = "line";
  field.placeholder = input.placeholder;
  field.value = input.value;
  field.addEventListener("keydown", (event) => {
    if (event.key !== "Enter") return;
    event.preventDefault();
    act("", field.value);
  });
  pop.append(field);
  return field;
}

function clearPop(pop: HTMLElement) {
  pop.replaceChildren();
  pop.className = "";
  pop.style.left = "";
  pop.style.top = "";
  pop.style.maxHeight = "";
  pop.style.visibility = "";
}

async function menuHost() {
  document.documentElement.classList.add("menu-host");
  const win = getCurrentWindow();
  let generation = 0;
  let sent = false;
  let armed = false;
  let token = 0;
  let original = "";
  let dropped: string[] = [];
  const pop = popNode();
  const finish = async (gen: number, pick: string, text: string) => {
    if (gen !== generation || sent) return;
    const gone = dropped.slice();
    sent = true;
    armed = false;
    await emitTo("main", "menu-result", { token, pick, text, dropped: gone });
    if (gen !== generation) return;
    await win.hide();
  };
  await listen<MenuSpec>("menu-show", (event) => {
    const gen = ++generation;
    const spec = event.payload;
    sent = false;
    armed = false;
    token = spec.token;
    original = spec.input?.value ?? "";
    dropped = [];
    const field = fillPop(pop, spec.items, spec.input, spec.narrow, (pick, text) => { void finish(gen, pick, text); }, dropped);
    void (async () => {
      try {
        const shown = await placeMenu(win, spec, () => gen === generation);
        if (!shown || gen !== generation) return;
        await win.setFocus();
        field?.focus();
        if (gen === generation) armed = true;
      } catch {
        await finish(gen, "", "");
      }
    })();
  });
  await listen("menu-hide", () => {
    generation += 1;
    sent = true;
    armed = false;
    void win.hide();
  });
  await listen("menu-ping", () => { void emitTo("main", "menu-ready", {}); });
  await win.onFocusChanged(({ payload }) => {
    if (payload || !armed) return;
    const gen = generation;
    const field = pop.querySelector("input");
    const text = field && field.value.trim() && field.value.trim() !== original.trim() ? field.value : "";
    void finish(gen, "", text);
  });
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape") void finish(generation, "", "");
  });
  await emitTo("main", "menu-ready", {});
}

async function placeMenu(win: ReturnType<typeof getCurrentWindow>, spec: MenuSpec, current: () => boolean) {
  const pop = popNode();
  pop.style.visibility = "hidden";
  const scale = await win.scaleFactor();
  const guess = guessMenu(spec);
  await fitMenu(win, spec, guess.w, guess.h, scale);
  if (!current()) return false;
  await win.show();
  await new Promise((resolve) => requestAnimationFrame(() => resolve(undefined)));
  if (!current()) return false;
  const width = pop.offsetWidth || guess.w;
  const height = pop.offsetHeight || guess.h;
  await fitMenu(win, spec, width, height, scale);
  if (!current()) return false;
  pop.style.visibility = "";
  return true;
}

async function fitMenu(win: ReturnType<typeof getCurrentWindow>, spec: MenuSpec, cardW: number, cardH: number, scale: number) {
  const padX = 28 * scale;
  const padTop = 4 * scale;
  const padBottom = 36 * scale;
  const gap = 6 * scale;
  let left = spec.x;
  let top = spec.y + gap;
  const physW = cardW * scale;
  const physH = cardH * scale;
  const area = spec.work;
  if (area) {
    const maxX = area.x + area.w;
    const maxY = area.y + area.h;
    if (top + physH > maxY) {
      const above = spec.top - gap - physH;
      top = above >= area.y ? above : Math.max(area.y, maxY - physH);
    }
    if (left + physW > maxX) left = maxX - physW;
    if (left < area.x) left = area.x;
    if (top < area.y) top = area.y;
  }
  await win.setSize(new PhysicalSize(Math.ceil(physW + padX * 2), Math.ceil(physH + padTop + padBottom)));
  await win.setPosition(new PhysicalPosition(Math.round(left - padX), Math.round(top - padTop)));
}

function guessMenu(spec: MenuSpec) {
  let width = spec.narrow ? 180 : 220;
  let height = 12;
  for (const item of spec.items) {
    width = Math.max(width, Math.min(420, item.label.length * 8 + (item.detail ? 24 : 20) + (item.mark ? 30 : 0) + (item.icon ? 26 : 0) + (item.drop ? 28 : 0)));
    height += item.detail ? 52 : 36;
  }
  if (spec.input) height += 42;
  return { w: Math.min(420, width), h: Math.min(320, height) };
}

function modal(wide: boolean, build: (dialog: HTMLElement, close: (value: string) => void) => void) {
  ui.layers += 1;
  return new Promise<string>((resolve) => {
    const scrim = el("div", "scrim");
    scrim.style.zIndex = String(20 + ui.layers);
    scrim.tabIndex = -1;
    const dialog = el("div", wide ? "dialog wide" : "dialog");
    let done = false;
    const finish = (value: string) => {
      if (done) return;
      done = true;
      scrim.remove();
      ui.layers = Math.max(0, ui.layers - 1);
      if (ui.layers === 0 && dirty) render();
      resolve(value);
    };
    scrim.addEventListener("keydown", (event) => {
      if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); finish("cancel"); }
    });
    build(dialog, finish);
    scrim.append(dialog);
    document.getElementById("layers")!.append(scrim);
  });
}

function title(text: string) {
  return el("header", "", text);
}

function dialogFooter(buttons: HTMLButtonElement[]) {
  const node = document.createElement("footer");
  buttons.forEach((item) => node.append(item));
  return node;
}

function focusLater(node: HTMLElement | null) {
  setTimeout(() => node?.focus(), 0);
}

function alert(text: string, detail = "") {
  return modal(false, (dialog, close) => {
    dialog.append(title(s()["app.title"] || "GitOnLAN"));
    const body = el("div", "body");
    body.append(el("p", "", text));
    if (detail) {
      const box = el("pre", "detail", detail);
      box.hidden = true;
      body.append(button("btn", s()["common.details"], () => { box.hidden = !box.hidden; }, false, "info"), box);
    }
    dialog.append(body, dialogFooter([button("primary", s()["common.close"], () => close("ok"), false, "check")]));
    focusLater(dialog.querySelector("footer button"));
  }).then(() => undefined);
}

function showError(err: unknown) {
  const info = explain(err);
  const extra = !info.key || info.key === "err.unknown" ? info.detail : "";
  return alert(info.text, extra);
}

const CONFIRM_WORD = "confirm";

function confirmHint() {
  const raw = s()["confirm.type"] || "Type {0} to confirm.";
  const parts = raw.split("{0}");
  const node = el("span", "cap");
  if (parts.length === 1) {
    node.append(document.createTextNode(raw), el("code", "", CONFIRM_WORD));
  } else {
    parts.forEach((part, index) => {
      if (part) node.append(document.createTextNode(part));
      if (index < parts.length - 1) node.append(el("code", "", CONFIRM_WORD));
    });
  }
  const mark = el("span", "req", "*");
  mark.setAttribute("aria-hidden", "true");
  node.append(mark);
  return node;
}

function confirmTyped(text: string, ok: string, okIcon: Glyph) {
  return modal(false, (dialog, close) => {
    dialog.append(title(s()["app.title"] || "GitOnLAN"));
    const body = el("div", "body");
    body.append(el("p", "", text));
    const field = el("label", "field");
    field.append(confirmHint());
    const input = document.createElement("input");
    input.className = "line";
    input.autocomplete = "off";
    input.spellcheck = false;
    input.autocapitalize = "off";
    input.placeholder = CONFIRM_WORD;
    input.setAttribute("aria-required", "true");
    field.append(input);
    body.append(field);
    const tone = okIcon === "alert" || okIcon === "unlock" ? "btn danger" : "btn";
    const okBtn = button(tone, ok, () => close("ok"), true, okIcon);
    const cancelBtn = button("btn", s()["common.cancel"], () => close("cancel"), false, "x");
    const matched = () => input.value.trim() === CONFIRM_WORD;
    input.addEventListener("input", () => { okBtn.disabled = !matched(); });
    input.addEventListener("keydown", (event) => {
      if (event.key !== "Enter") return;
      event.preventDefault();
      if (matched()) close("ok");
    });
    dialog.append(body, dialogFooter([okBtn, cancelBtn]));
    focusLater(input);
  }).then((value) => value === "ok");
}

function ask(text: string, ok: string, cancel: string, defOk: boolean, primary: boolean, okIcon: Glyph = "check", cancelIcon: Glyph = "x") {
  return modal(false, (dialog, close) => {
    dialog.append(title(s()["app.title"] || "GitOnLAN"));
    const body = el("div", "body");
    body.append(el("p", "", text));
    const tone = !primary && (okIcon === "alert" || okIcon === "unlock") ? "btn danger" : primary && defOk ? "primary" : "btn";
    const okBtn = button(tone, ok, () => close("ok"), false, okIcon);
    const cancelBtn = button("btn", cancel, () => close("cancel"), false, cancelIcon);
    dialog.append(body, dialogFooter(defOk ? [cancelBtn, okBtn] : [okBtn, cancelBtn]));
    focusLater(defOk ? okBtn : cancelBtn);
  }).then((value) => value === "ok");
}

function ignoreDialog() {
  const snap = current();
  const present = new Set(snap.ignorePresent || []);
  const selected = new Set(snap.ignore.filter((pattern) => !present.has(pattern)));
  return modal(false, (dialog, close) => {
    dialog.append(title(s()["ignore.title"]));
    const body = el("div", "body");
    if (present.size > 0) body.append(el("p", "", s()["ignore.kept"]));
    body.append(el("p", "", s()["ignore.hint"]));
    for (const pattern of snap.ignore) {
      const label = el("label", "check");
      const box = document.createElement("input");
      box.type = "checkbox";
      const already = present.has(pattern);
      box.checked = !already;
      box.disabled = already;
      if (!already) {
        box.addEventListener("change", () => { if (box.checked) selected.add(pattern); else selected.delete(pattern); });
      }
      label.append(box, el("code", "", pattern));
      if (already) label.append(el("span", "tag", s()["ignore.present"]));
      body.append(label);
      if (pattern === "packages/") body.append(el("p", "note", s()["ignore.packages"]));
    }
    const ok = button("primary", s()["common.continue"], () => close("ok"), false, "check");
    dialog.append(body, dialogFooter([button("btn", s()["common.cancel"], () => close("cancel"), false, "x"), ok]));
    focusLater(ok);
  }).then((value) => value === "ok" ? [...selected] : null);
}

async function pullDialog(preview: Preview | null) {
  if (!preview) {
    toast([{ key: "status.up_to_date", args: [] }], "ok", "check");
    return;
  }
  let currentPreview = preview;
  for (;;) {
    const care = currentPreview.files.some((file) => file.willConflict || file.dirty || file.moveAside);
    const choice = await modal(true, (dialog, close) => {
      dialog.append(title(fmt(s()["pull.title"], [currentPreview.share])));
      const body = el("div", "body");
      body.append(el("p", "", fmt(s()["pull.commits"], [String(currentPreview.commits.length)])));
      for (const commit of currentPreview.commits) body.append(el("div", "", `${commit.subject}   ${commit.author}   ${commit.when}`));
      const split = el("div", "split");
      const list = el("div", "scroll");
      let shown = currentPreview.files[0];
      const diff = el("div", "scroll stage-bg code-scroll");
      diff.dataset.scroll = "pull-diff";
      const paintFiles = () => {
        list.replaceChildren(el("div", "group", fmt(s()["pull.files"], [String(currentPreview.files.length)])));
        for (const file of currentPreview.files) {
          const row = el("button", file === shown ? "row on" : "row");
          row.type = "button";
          row.append(tag(file.status), el("span", "path", file.path), el("span", "meta", pullMark(file)));
          row.addEventListener("click", () => { shown = file; void show(); paintFiles(); });
          list.append(row);
        }
      };
      const show = async () => {
        if (!shown) return;
        const view = await api.pullDiff(shown.path);
        ui.diff = view;
        fillDiff(diff, shown.path);
      };
      paintFiles();
      void show();
      split.append(list, diff);
      split.style.minHeight = "240px";
      body.append(split);
      if (currentPreview.unpushed > 0) body.append(el("p", "", fmt(s()["pull.merge"], [String(currentPreview.unpushed), s()["msg.merge_share"]])));
      else body.append(el("p", "", s()["pull.ff"]));
      if (currentPreview.dirty) body.append(el("p", "", s()["pull.dirty_note"]));
      const accept = button(care ? "btn" : "primary", s()["pull.accept"], () => close("ok"), false, "check");
      const later = button("btn", s()["pull.later"], () => close("cancel"), false, "clock");
      dialog.append(body, dialogFooter([later, accept]));
      focusLater(care ? later : accept);
    });
    if (choice !== "ok") return;
    if (currentPreview.unpushed > 0) {
      const yes = await confirmTyped(fmt(s()["pull.merge"], [String(currentPreview.unpushed), s()["msg.merge_share"]]), s()["pull.accept"], "merge");
      if (!yes) continue;
    }
    try {
      const result = await runBusy(fmt(s()["foot.pulling"], [currentPreview.host]), () => api.applyPull());
      await loadSnap();
      if (!result.paused) showPush(result, false);
      render();
      return;
    } catch (err) {
      if (explain(err).key !== "pull.stale") throw err;
      await alert(s()["pull.stale"]);
      const next = await api.previewPull(currentPreview.share);
      if (!next) return;
      currentPreview = next;
    }
  }
}

function pullMark(file: PreviewFile) {
  const marks: string[] = [];
  if (file.willConflict) marks.push(s()["pull.mark.conflict"]);
  if (file.dirty) marks.push(s()["pull.mark.dirty"]);
  if (file.moveAside) marks.push(s()["pull.mark.aside"]);
  if (file.committed) marks.push(s()["pull.mark.committed"]);
  return marks.length ? marks.join(", ") : statusText(file.status);
}


async function lockDialog(info: { share: string; machine: string; user: string; started: string }, gateId: number | null) {
  let timer = 0;
  let waiting = false;
  let sent = false;
  let closed = false;
  const reply = (action: string) => {
    if (sent || gateId == null) return;
    sent = true;
    void api.gateReply({ id: gateId, lock: action });
  };
  await modal(false, (dialog, close) => {
    const name = hostOf(info.share) || info.share;
    dialog.append(title(fmt(s()["lock.title"], [name])));
    const body = el("div", "body");
    body.append(el("p", "", `${s()["lock.machine"]}: ${info.machine}`), el("p", "", `${s()["lock.user"]}: ${info.user}`), el("p", "", `${s()["lock.started"]}: ${info.started}`));
    const signal = el("p", "", `${s()["lock.signal"]}: ${s()["lock.signal.checking"]}`);
    body.append(signal);
    const finish = (action: string) => {
      if (closed) return;
      closed = true;
      window.clearInterval(timer);
      reply(action);
      close(action);
    };
    const skip = button("btn", s()["lock.skip"], () => finish("skip"), false, "skip");
    const wait = button("btn", s()["lock.wait"], () => {
      waiting = true;
      signal.textContent = s()["lock.waiting"];
      setBtnText(skip, s()["common.cancel"], "x");
    }, false, "clock");
    const unlock = button("btn danger", s()["lock.break"], () => { void tryBreak(); }, true, "unlock");
    unlock.style.marginLeft = "auto";
    dialog.append(body, dialogFooter([wait, skip, unlock]));
    focusLater(skip);
    const tick = async () => {
      if (closed) return;
      const status = await api.lockWatch(info.share);
      if (closed) return;
      if (!status.held) {
        finish(gateId == null ? "skip" : "wait");
        return;
      }
      if (!waiting) {
        const word = status.signal === "alive" ? s()["lock.signal.alive"] : status.signal === "stale" ? fmt(s()["lock.signal.stale"], [String(status.seconds)]) : s()["lock.signal.checking"];
        signal.textContent = `${s()["lock.signal"]}: ${word}`;
      }
      unlock.disabled = status.signal !== "stale";
    };
    void tick();
    timer = window.setInterval(() => { void tick(); }, 2000);
    const tryBreak = async () => {
      if (closed || unlock.disabled) return;
      const yes = await ask(fmt(s()["lock.break.ask"], [info.machine]), s()["lock.break.do"], s()["lock.break.dont"], false, false, "unlock");
      if (!yes || closed) return;
      try {
        await api.breakLock(info.share);
        finish("break");
      } catch (err) {
        await showError(err);
      }
    };
  });
  window.clearInterval(timer);
  if (!sent) reply("skip");
}

async function branchDialog() {
  let note = "";
  let draft = "";
  let working = false;
  let branches = await api.loadBranches();
  await modal(false, (dialog, close) => {
    dialog.classList.add("branch");
    const blocked = () => working || ui.busy;
    let drawn = false;

    function paintDialog() {
      if (drawn && !dialog.isConnected) return;
      drawn = true;
      dialog.replaceChildren();
      dialog.append(title(s()["toolbar.branch"]));
      const body = el("div", "body");
      body.append(el("p", "note", s()["branch.intro"]));
      const input = document.createElement("input");
      input.className = "line";
      input.value = draft;
      input.disabled = blocked();
      input.autocomplete = "off";
      input.spellcheck = false;
      input.autocapitalize = "off";
      input.setAttribute("aria-required", "true");
      const field = el("label", "field");
      field.append(caption(s()["branch.name"], true), input);
      const createBtn = button("primary", s()["branch.create"], () => { startCreate(); }, !draft.trim() || blocked(), "plus");
      input.addEventListener("input", () => {
        draft = input.value;
        createBtn.disabled = !input.value.trim() || blocked();
      });
      input.addEventListener("keydown", (event) => {
        if (event.key !== "Enter") return;
        event.preventDefault();
        startCreate();
      });
      const create = el("div", "branch-create");
      create.append(field, createBtn);
      body.append(create);
      if (note) body.append(el("p", "branch-error", note));
      body.append(el("div", "branch-head", s()["branch.list"]));
      const list = el("div", "branch-list");
      const ordered = [...branches].sort((a, b) => Number(b.current) - Number(a.current));
      if (!ordered.length) list.append(el("div", "empty", s()["branch.empty"]));
      for (const item of ordered) {
        const row = el("div", item.current ? "branch-row on" : "branch-row");
        const id = el("div", "branch-id");
        const mark = el("span", item.current ? "ico on" : "ico");
        mark.innerHTML = glyph("branch");
        const name = el("span", "path mono", item.name);
        name.title = item.name;
        id.append(mark, name);
        row.append(id);
        if (item.current) row.append(el("span", "tag ok", s()["branch.current"]));
        else {
          const actions = el("div", "branch-actions");
          actions.append(
            button("btn", s()["branch.switch"], () => { void run(() => api.switchBranch(item.name)); }, blocked(), "switch"),
            button("btn", s()["branch.merge"], () => { merge(item.name); }, blocked(), "merge"),
          );
          row.append(actions);
        }
        list.append(row);
      }
      body.append(list);
      dialog.append(body, dialogFooter([
        button("btn", s()["common.close"], () => close("ok"), false, "x"),
      ]));
      if (!blocked()) focusLater(input);

      function startCreate() {
        const name = input.value.trim();
        draft = input.value;
        if (!name || blocked()) return;
        void run(() => api.createBranch(name));
      }
    }

    async function after(ok: boolean, err?: unknown) {
      if (ok) {
        draft = "";
        note = "";
      } else if (err) note = explain(err).text;
      try {
        branches = await api.loadBranches();
        await loadSnap();
      } catch (loadErr) {
        if (!note) note = explain(loadErr).text;
      }
      working = false;
      paintDialog();
    }

    async function run(job: () => Promise<void>) {
      if (blocked()) return;
      working = true;
      note = "";
      paintDialog();
      try {
        await job();
        await after(true);
      } catch (err) {
        await after(false, err);
      }
    }

    function merge(name: string) {
      if (!name || blocked()) return;
      working = true;
      note = "";
      paintDialog();
      void confirmTyped(fmt(s()["branch.merge.ask"], [name, current().repo.branch || "main"]), s()["branch.merge"], "merge").then(async (yes) => {
        if (!yes) {
          working = false;
          paintDialog();
          return;
        }
        try {
          await api.mergeBranch(name);
          await after(true);
        } catch (err) {
          await after(false, err);
        }
      });
    }

    paintDialog();
  });
}

async function onGate(payload: { kind: string; id: number; share?: string; machine?: string; user?: string; started?: string; conflict?: string; files?: ConflictFile[] }) {
  if (payload.kind === "lock" && payload.share) {
    await lockDialog({ share: payload.share, machine: payload.machine || "", user: payload.user || "", started: payload.started || "" }, payload.id);
    return;
  }
  if (payload.kind === "conflict" && payload.files) {
    closeTopModal();
    ui.tab = "changes";
    ui.conflictGate = payload.id;
    ui.conflictKind = payload.conflict || "merge";
    ui.conflicts = payload.files;
    ui.conflictChoices.clear();
    clearEdit();
    ui.file = payload.files[0]?.path || ui.file;
    ui.diff = null;
    ui.diffKey = "";
    ui.diffLoading = Boolean(ui.file);
    render();
    if (ui.file) void guard(loadWorkDiff);
  }
}

function closeTopModal() {
  const scrim = document.querySelector<HTMLElement>("#layers .scrim");
  scrim?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
}

function checkAppUpdate() {
  void api.checkAppUpdate().then((update) => {
    if (!update) return;
    ui.update = true;
    render();
  }).catch(() => undefined);
}

async function boot() {
  checkAppUpdate();
  await listen("gate", (event) => { void onGate(event.payload as { kind: string; id: number; share?: string; machine?: string; user?: string; started?: string; conflict?: string; files?: ConflictFile[] }); });
  await listen("committed", () => { if (commitRefresh) showCommitted(); });
  await listen<{ share: string }>("progress", (event) => {
    if (!ui.snap) return;
    ui.foot = fmt(s()["foot.pushing"], [hostOf(event.payload.share)]);
    const text = document.querySelector(".foot-text");
    if (text) text.textContent = ui.foot;
  });
  const win = getCurrentWindow();
  await listen<{ token: number; pick: string; text: string; dropped?: string[] }>("menu-result", (event) => {
    finishMenu(event.payload.token, { pick: event.payload.pick, text: event.payload.text, dropped: event.payload.dropped ?? [] });
  });
  await listen("menu-ready", () => { menuReady = true; });
  const ping = window.setInterval(() => {
    if (menuReady) {
      window.clearInterval(ping);
      return;
    }
    void emitTo("menu", "menu-ping", {});
  }, 200);
  window.setTimeout(() => window.clearInterval(ping), 5000);
  await win.onResized(() => {
    void win.isMaximized().then((value) => {
      if (value === ui.maximized) return;
      ui.maximized = value;
      const btn = document.querySelector<HTMLButtonElement>("[data-win='max']");
      if (!btn) return;
      const label = value ? s()["window.restore"] : s()["window.max"];
      btn.title = label;
      btn.setAttribute("aria-label", label);
      btn.innerHTML = captionIcon(value ? "restore" : "max");
    });
  });
  await win.onFocusChanged(({ payload }) => {
    if (!payload || ui.busy || ui.layers > 0 || Date.now() < menuQuiet) return;
    const active = document.activeElement;
    if (active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement) return;
    void loadSnap().catch((err) => showError(err));
  });
  window.setInterval(() => { if (!ui.busy && ui.layers === 0 && ui.snap?.repo.hasCommit) void refreshProbe().catch(() => undefined); }, 300_000);
  window.addEventListener("contextmenu", (event) => event.preventDefault());
  window.addEventListener("keydown", (event) => {
    if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "r")) {
      event.preventDefault();
      void guard(async () => { await loadSnap(); await refreshProbe(); });
    }
  });
  try {
    await loadSnap();
    await maybeRename();
    await maybeResumeAttach();
  } catch (err) {
    if (ui.snap) void showError(err);
    else {
      const info = explain(err);
      appNode().textContent = info.detail || info.text;
    }
  }
  if (ui.snap?.repo.hasCommit) void refreshProbe().catch(() => undefined);
}

async function maybeResumeAttach() {
  const session = await api.resumeAttach();
  if (!session) return;
  ui.tab = "changes";
  try {
    await api.adoptAttach();
  } catch (err) {
    await loadSnap();
    throw err;
  }
  await loadSnap();
}

if (getCurrentWindow().label === "menu") void menuHost();
else void boot();
