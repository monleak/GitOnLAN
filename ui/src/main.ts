import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import * as api from "./api";
import type { AttachSession, Choice, ConflictFile, DiffView, Outcome, Preview, PreviewFile, ShareRow, Snapshot, WorkFile } from "./api";

type Tab = "changes" | "history" | "shares";
type Notice = { text: string; action: string } | null;

const ui = {
  tab: "changes" as Tab,
  form: { kind: "feature", summary: "", part: "", changed: "", reason: "" },
  file: "",
  commit: "",
  commitFile: "",
  share: "",
  filter: "",
  split: 0.33,
  busy: false,
  foot: "",
  notice: null as Notice,
  promptHandled: false,
  renameAsked: new Set<string>(),
  snap: null as Snapshot | null,
  history: [] as api.HistoryRow[],
  histFiles: [] as WorkFile[],
  diff: null as DiffView | null,
  diffKey: "",
  layers: 0,
  maximized: false,
};

let dirty = false;
let saveTimer = 0;

const appNode = () => document.getElementById("app")!;
const popNode = () => document.getElementById("pop")!;

function el<K extends keyof HTMLElementTagNameMap>(tag: K, className = "", text?: string) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text != null) node.textContent = text;
  return node;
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

function hostOf(share: string) {
  const text = share.replaceAll("\\", "/").replace(/^\/\/\?\/UNC\//i, "//");
  const unc = text.match(/^\/\/([^/]+)/);
  if (unc) return unc[1];
  return text.split("/").filter(Boolean)[0] || share;
}

function initials(name: string) {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (!parts.length) return "";
  const raw = parts.length === 1 ? parts[0].slice(0, 2) : `${parts[0][0]}${parts[parts.length - 1][0]}`;
  return raw.toLocaleUpperCase();
}

function langMark(code: string) {
  if (code === "zh-CN") return "中";
  if (code === "en") return "EN";
  return "VI";
}

function statusText(status: string) {
  if (status === "added") return s()["changes.added"];
  if (status === "deleted") return s()["changes.deleted"];
  return s()["changes.modified"];
}

function explain(err: unknown) {
  let body: api.CmdError = {};
  if (typeof err === "string") {
    try { body = JSON.parse(err) as api.CmdError; } catch { body = { detail: err }; }
  } else if (err && typeof err === "object") body = err as api.CmdError;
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
  if (ui.busy || snap.repo.foreign || snap.repo.detached || snap.repo.conflict || !snap.repo.hasCommit) return false;
  if (!snap.author.trim() || !ui.form.summary.trim()) return false;
  return snap.files.some((file) => !file.localOnly);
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
    unrelated: "shares.push.unrelated",
    locked: "shares.push.locked",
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
  };
  const base = s()[keys[row.relation]] || row.relation;
  return row.olderThan ? `${base}, ${fmt(s()["shares.rel.older"], [row.olderThan])}` : base;
}

function shareRows(snap: Snapshot): ShareRow[] {
  if (snap.probed) return snap.rows;
  return snap.shares.map((url) => ({
    url,
    host: url,
    reachable: false,
    relation: "",
    olderThan: "",
    lockMachine: "",
    lockUser: "",
    lockStarted: "",
    summary: "",
    author: "",
    when: "",
    oid: "",
  }));
}

function banner(snap: Snapshot): Notice {
  if (!snap.gitPresent) return { text: s()["err.no_git"], action: "" };
  if (snap.repo.conflict) return { text: fmt(s()["status.merge_incomplete"], [String(snap.repo.conflictCount)]), action: "conflicts" };
  if (snap.repo.foreign) return { text: s()["status.foreign"], action: "" };
  if (snap.repo.missingMain) return { text: fmt(s()["status.no_main"], [snap.repo.branch]), action: "rename" };
  if (ui.notice) return ui.notice;
  if (snap.repo.hasCommit && !snap.author.trim()) return { text: s()["status.need_author"], action: "" };
  if (snap.repo.detached) return { text: s()["status.detached"], action: "" };
  if (snap.repo.hasCommit && snap.repo.branch && snap.repo.branch !== "main") return { text: fmt(s()["status.on_branch"], [snap.repo.branch]), action: "" };
  if (snap.repo.hasCommit && snap.shares.length === 0) return { text: s()["status.no_share"], action: "shares" };
  if (snap.incoming && snap.incoming > 0) {
    const text = snap.incomingAuthor
      ? fmt(s()["status.incoming_of"], [String(snap.incoming), snap.incomingAuthor])
      : fmt(s()["status.incoming"], [String(snap.incoming)]);
    return { text, action: "pull" };
  }
  const empty = snap.rows.find((row) => row.relation === "empty");
  if (empty) return { text: fmt(s()["status.empty_share"], [empty.host]), action: "shares" };
  if (snap.probed && !snap.reachedAny && snap.shares.length > 0) return { text: s()["status.no_probe"], action: "shares" };
  return null;
}

function footLine(snap: Snapshot) {
  if (ui.busy && ui.foot) return ui.foot;
  if (snap.watchWhen) return fmt(s()["shares.last_read"], [snap.watchWhen]);
  return s()["foot.never"];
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
  const caret = document.activeElement instanceof HTMLInputElement ? document.activeElement.selectionStart : null;
  const scrolls = new Map<string, number>();
  document.querySelectorAll<HTMLElement>("[data-scroll]").forEach((node) => {
    if (node.dataset.scroll) scrolls.set(node.dataset.scroll, node.scrollTop);
  });
  closePop();
  appNode().replaceChildren(build());
  if (focus) {
    const next = document.querySelector<HTMLInputElement>(`[data-focus="${CSS.escape(focus)}"]`);
    next?.focus();
    if (next && caret != null) next.setSelectionRange(caret, caret);
  }
  scrolls.forEach((top, key) => {
    const node = document.querySelector<HTMLElement>(`[data-scroll="${CSS.escape(key)}"]`);
    if (node) node.scrollTop = top;
  });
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
  mark.innerHTML = `<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path fill="white" d="M5 19c7.2.4 13.2-6.2 14.2-14.2C12.2 5.2 6 10.6 5 19z"/><path d="M8.2 15.2c2-1 4.4-3.4 5.8-6" fill="none" stroke="white" stroke-width="1.4" stroke-linecap="round"/></svg>`;
  node.append(mark);
  if (snap.repo.hasCommit) {
    node.append(nav("changes", iconFile(), s()["tab.changes"]), nav("history", iconClock(), s()["tab.history"]), nav("shares", iconDrive(), s()["tab.shares"]));
  }
  node.append(el("div", "grow"));
  const lang = el("button", "langbtn", langMark(snap.language));
  lang.type = "button";
  lang.addEventListener("click", () => languagePop(lang));
  const avatar = el("button", snap.author.trim() ? "avatar" : "avatar empty", initials(snap.author) || "?");
  avatar.type = "button";
  avatar.title = snap.author;
  avatar.addEventListener("click", () => authorPop(avatar));
  node.append(lang, avatar);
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
  const note = banner(snap);
  if (note?.text) node.append(bannerBar(note));
  const stage = el("div", "stage");
  stage.append(snap.repo.hasCommit ? mainView(snap) : welcome(snap));
  node.append(stage, el("footer", "foot", footLine(snap)));
  return node;
}

function header(snap: Snapshot) {
  const node = el("header", "top");
  node.dataset.tauriDragRegion = "deep";
  const titles = el("div", "titles");
  titles.dataset.tauriDragRegion = "false";
  titles.tabIndex = 0;
  titles.setAttribute("role", "button");
  titles.append(el("div", "project-name", snap.projectName || s()["app.title"]), el("div", "project-path", snap.projectPath ? mid(snap.projectPath, 64) : s()["welcome.need_folder"]));
  if (snap.projectPath) titles.title = snap.projectPath;
  bindTitle(titles, () => { if (!ui.busy) folderPop(titles); });
  const tools = el("div", "tools");
  const row = el("div", "tool-row");
  row.append(branchChip(snap), countChip("pull", snap), countChip("push", snap), windowButtons());
  const author = el("button", "chip", snap.author || s()["author.placeholder"]);
  author.type = "button";
  author.addEventListener("click", () => authorPop(author));
  tools.append(row, author);
  node.append(titles, tools);
  return node;
}

function branchChip(snap: Snapshot) {
  const button = el("button", "chip mono");
  button.type = "button";
  button.append(el("span", "label", snap.repo.branch || s()["toolbar.branch"]));
  button.disabled = ui.busy || !snap.repo.hasCommit || snap.repo.foreign;
  button.addEventListener("click", () => { void branchDialog(); });
  return button;
}

function countChip(kind: "pull" | "push", snap: Snapshot) {
  const count = kind === "pull" ? snap.incoming : snap.outgoing;
  const text = count && count > 0
    ? fmt(s()[kind === "pull" ? "toolbar.pull_n" : "toolbar.push_n"], [String(count)])
    : s()[kind === "pull" ? "toolbar.pull" : "toolbar.push"];
  const button = el("button", "chip mono");
  button.type = "button";
  if (count && count > 0) button.append(el("span", "dot"));
  button.append(el("span", "label", text));
  const enabled = onMain(snap) && snap.shares.length > 0 && !ui.busy;
  button.disabled = !enabled;
  if (snap.watchWhen) button.title = fmt(s()["shares.last_read"], [snap.watchWhen]);
  button.addEventListener("click", () => { if (kind === "pull") void doPull(""); else void doPush(); });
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

function captionIcon(icon: "min" | "max" | "restore" | "close") {
  const svg = `<svg viewBox="0 0 12 12" width="14" height="14" aria-hidden="true">`;
  if (icon === "min") return `${svg}<path d="M1.2 10.2h9.6" fill="none" stroke="currentColor" stroke-width="1.15"/></svg>`;
  if (icon === "max") return `${svg}<rect x="1.2" y="1.2" width="9.6" height="9.6" fill="none" stroke="currentColor" stroke-width="1.15"/></svg>`;
  if (icon === "restore") return `${svg}<rect x="4.15" y="1.1" width="6.75" height="6.75" fill="none" stroke="currentColor" stroke-width="1.15"/><rect class="front" x="1.1" y="4.15" width="6.75" height="6.75" stroke="currentColor" stroke-width="1.15"/></svg>`;
  return `${svg}<path d="M2.2 2.2l7.6 7.6M9.8 2.2 2.2 9.8" fill="none" stroke="currentColor" stroke-width="1.15"/></svg>`;
}

function bannerBar(note: { text: string; action: string }) {
  const node = el("div", "banner");
  node.append(el("span", "", note.text));
  const label = note.action === "conflicts" ? s()["status.handle_conflicts"]
    : note.action === "rename" ? s()["status.rename_main"]
    : note.action === "pull" ? s()["status.view_new"]
    : note.action === "shares" ? s()["status.view_shares"] : "";
  if (label) node.append(button("btn", label, () => { void bannerAct(note.action); }));
  return node;
}

async function bannerAct(action: string) {
  if (action === "shares") await showTab("shares");
  else if (action === "pull") await doPull("");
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
  const split = splitPanes(fileList(snap), diffPane(ui.file, snap.files.find((file) => file.path === ui.file)?.status || ""));
  wrap.append(split, composer(snap));
  return wrap;
}

function fileList(snap: Snapshot) {
  const pane = el("div", "pane");
  const list = el("div", "scroll");
  list.dataset.scroll = "files";
  const send = snap.files.filter((file) => !file.localOnly);
  const keep = snap.files.filter((file) => file.localOnly);
  if (!snap.files.length) list.append(el("div", "empty", s()["changes.empty"]));
  if (send.length) list.append(el("div", "group", fmt(s()["changes.will_send"], [String(send.length)])), ...send.map((file) => fileRow(file)));
  if (keep.length) list.append(el("div", "group", fmt(s()["changes.local_only"], [String(keep.length)])), ...keep.map((file) => fileRow(file)));
  pane.append(list);
  return pane;
}

function fileRow(file: WorkFile) {
  const button = el("button", file.path === ui.file ? "row on" : "row");
  button.type = "button";
  button.append(tag(file.status), el("span", "path", file.path));
  button.title = file.path;
  button.addEventListener("click", () => {
    ui.file = file.path;
    ui.diff = null;
    ui.diffKey = "";
    render();
    void loadWorkDiff();
  });
  button.addEventListener("contextmenu", (event) => { event.preventDefault(); ui.file = file.path; void fileMenu(event.clientX, event.clientY, file); });
  return button;
}

function tag(status: string) {
  const kind = status === "added" ? "add" : status === "deleted" ? "del" : "mod";
  return el("span", `tag ${kind}`, statusText(status));
}

function diffPane(title: string, status: string) {
  const pane = el("div", "pane stage-bg");
  if (title) pane.append(el("div", "file-line", `${status ? statusText(status) : ""}  ${title}`.trim()));
  const scroll = el("div", "scroll");
  scroll.dataset.scroll = "diff";
  scroll.append(diffBlock());
  pane.append(scroll);
  return pane;
}

function diffBlock() {
  const diff = ui.diff;
  if (!diff) return el("div", "empty", "");
  if (diff.binary) return el("div", "empty", s()["changes.binary"]);
  if (!diff.text.trim()) return el("div", "empty", s()["history.diff.empty"]);
  const node = el("div", "diff");
  for (const line of diff.text.split("\n")) {
    const row = el("div", line.startsWith("+") ? "add" : line.startsWith("-") ? "del" : line.startsWith("…") ? "hunk" : "ctx", line);
    node.append(row);
  }
  if (diff.hidden > 0) node.append(el("div", "hunk", fmt(s()["changes.diff.more"], [String(diff.hidden)])));
  return node;
}

function splitPanes(left: HTMLElement, right: HTMLElement) {
  const node = el("div", "split");
  left.style.width = `${Math.round(ui.split * 100)}%`;
  left.style.flex = "none";
  right.style.flex = "1";
  const grip = el("div", "grip");
  grip.addEventListener("mousedown", (event) => startSplit(event, node, left));
  grip.addEventListener("dblclick", () => { ui.split = 0.33; void saveWindow(); render(); });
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
    void saveWindow();
  };
  document.addEventListener("mousemove", move);
  document.addEventListener("mouseup", up);
}

function composer(snap: Snapshot) {
  const node = el("form", "composer");
  const locked = Boolean(snap.repo.conflict) || snap.repo.foreign;
  if (locked) node.style.opacity = "0.55";
  const fields = el("div", "fields");
  fields.append(selectField(), textField("summary", s()["form.summary"], ui.form.summary, "grow", (value) => { ui.form.summary = value; }), textField("part", s()["form.part"], ui.form.part, "", (value) => { ui.form.part = value; }), textField("changed", s()["form.changed"], ui.form.changed, "", (value) => { ui.form.changed = value; }), textField("reason", s()["form.reason"], ui.form.reason, "", (value) => { ui.form.reason = value; }));
  const will = el("div", "will");
  const pre = el("pre", "", compose());
  const send = button("primary", sendLabel(snap), () => { void guard(() => doSend()); }, !canSend(snap));
  send.dataset.send = "1";
  will.append(pre, send);
  node.append(el("div", "hint", s()["form.preview"]), fields, will);
  if (locked) {
    node.querySelectorAll<HTMLInputElement>("input, select, button").forEach((input) => { input.disabled = true; });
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
    send.disabled = !canSend(current());
    send.textContent = sendLabel(current());
  });
  return node;
}

function selectField() {
  const wrap = el("label", "field");
  wrap.append(el("span", "", s()["form.type"]));
  const select = document.createElement("select");
  select.dataset.focus = "kind";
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

function textField(id: string, label: string, value: string, className: string, set: (value: string) => void) {
  const wrap = el("label", `field ${className}`.trim());
  wrap.append(el("span", "", label));
  const input = document.createElement("input");
  input.dataset.focus = id;
  input.value = value;
  input.addEventListener("input", () => set(input.value));
  wrap.append(input);
  return wrap;
}

function historyView() {
  const rows = ui.history.filter((row) => matchHistory(row, ui.filter));
  const listPane = el("div", "pane");
  const filter = document.createElement("input");
  filter.className = "line filter";
  filter.placeholder = s()["history.filter"];
  filter.dataset.focus = "filter";
  filter.value = ui.filter;
  filter.addEventListener("input", () => { ui.filter = filter.value; render(); });
  const list = el("div", "scroll");
  list.dataset.scroll = "history";
  if (!rows.length) list.append(el("div", "empty", ui.filter ? s()["history.filter.empty"] : s()["history.empty"]));
  for (const row of rows) {
    const button = el("button", row.oid === ui.commit ? "commit on" : "commit");
    button.type = "button";
    button.append(el("div", "", row.title), el("div", "meta", row.meta));
    button.addEventListener("click", () => { void selectCommit(row.oid); });
    button.addEventListener("contextmenu", (event) => { event.preventDefault(); void commitMenu(event.clientX, event.clientY, row); });
    list.append(button);
  }
  listPane.append(filter, list);
  const right = el("div", "pane stage-bg");
  const chosen = ui.history.find((row) => row.oid === ui.commit);
  if (chosen) {
    const message = el("div", "message scroll", chosen.detail);
    message.dataset.scroll = "message";
    right.append(message);
    const files = el("div", "scroll");
    files.dataset.scroll = "hfiles";
    files.style.flex = "none";
    files.style.maxHeight = "180px";
    if (!ui.histFiles.length) files.append(el("div", "empty", s()["history.no_files"]));
    for (const file of ui.histFiles) {
      const button = el("button", file.path === ui.commitFile ? "row on" : "row");
      button.type = "button";
      button.append(el("span", "path", file.path), tag(file.status));
      button.addEventListener("click", () => { void selectHistFile(file); });
      files.append(button);
    }
    right.append(files);
  }
  const file = ui.histFiles.find((item) => item.path === ui.commitFile);
  const diff = diffPane(file?.path || "", file?.status || "");
  diff.style.flex = "1";
  right.append(diff);
  return splitPanes(listPane, right);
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
  input.placeholder = "\\\\MAY\\share\\ten.git";
  input.dataset.focus = "share-input";
  line.append(input, button("btn", s()["common.add"], () => { void guard(() => addShare(input.value)); }, ui.busy || !snap.bound));
  const tableWrap = el("div", "scroll");
  tableWrap.dataset.scroll = "shares";
  const table = document.createElement("table");
  const head = document.createElement("tr");
  for (const key of ["shares.col.path", "shares.col.conn", "shares.col.relation", "shares.col.push", "shares.col.lock", "shares.col.commit"]) {
    head.append(el("th", "", s()[key]));
  }
  const thead = document.createElement("thead");
  thead.append(head);
  const body = document.createElement("tbody");
  for (const row of shareRows(snap)) body.append(shareTr(snap, row));
  table.append(thead, body);
  tableWrap.append(table);
  node.append(line, tableWrap, el("div", "meta", footLine(snap)), shareActions(snap));
  return node;
}

function shareTr(snap: Snapshot, row: ShareRow) {
  const tr = document.createElement("tr");
  if (row.url === ui.share) tr.className = "on";
  const path = el("td", "path", mid(row.url, 36));
  path.title = row.url;
  const commit = row.oid ? `${row.oid.slice(0, 7)} ${row.summary}  ${row.author}  ${row.when}` : s()["shares.dash"];
  tr.append(path, el("td", "", row.reachable ? s()["shares.reachable"] : s()["shares.unreachable"]), el("td", "", relationText(row)), el("td", "", outcomeText(snap.outcomes.find((item) => item.url === row.url))), el("td", "", row.lockMachine || s()["shares.dash"]), el("td", "", commit));
  tr.addEventListener("click", () => { ui.share = row.url; render(); });
  tr.addEventListener("contextmenu", (event) => { event.preventDefault(); ui.share = row.url; void shareMenu(event.clientX, event.clientY); });
  return tr;
}

function shareActions(snap: Snapshot) {
  const row = shareRows(snap).find((item) => item.url === ui.share);
  const slot = slotAction(snap, row);
  const older = snap.rows.some((item) => item.olderThan);
  const node = el("div", "actions");
  node.append(
    button("btn", s()["shares.refresh"], () => { void guard(refreshProbe); }, ui.busy),
    button("btn", slot.label, () => { void guard(() => runSlot(slot.run, row)); }, !slot.enabled),
    button("btn", s()["shares.update_old"], () => { void guard(updateOlder); }, ui.busy || !older || !onMain(snap)),
    button("btn", s()["shares.view_lock"], () => { if (row) void viewLock(row); }, !row?.lockMachine),
    el("div", "spacer"),
    button("btn", s()["shares.remove"], () => { void guard(() => removeShare(row)); }, ui.busy || !row),
    button("btn", s()["shares.overwrite"], () => { void guard(() => overwrite(row)); }, ui.busy || row?.relation !== "diverged" || !onMain(snap)),
  );
  return node;
}

function slotAction(snap: Snapshot, row: ShareRow | undefined) {
  if (!row) return { label: s()["shares.pull_this"], enabled: false, run: "" };
  if (row.relation === "empty") return { label: s()["shares.create_here"], enabled: onMain(snap) && !ui.busy, run: "seed" };
  if (row.relation === "unrelated") return { label: s()["shares.attach_here"], enabled: onMain(snap) && !ui.busy, run: "attach" };
  if (row.relation === "newer" || row.relation === "diverged") return { label: s()["shares.pull_this"], enabled: onMain(snap) && !ui.busy, run: "pull" };
  return { label: s()["shares.pull_this"], enabled: false, run: "" };
}

function welcome(snap: Snapshot) {
  const node = el("div", "welcome");
  node.append(el("h1", "", s()["app.title"]));
  if (snap.missing) node.append(el("p", "note", s()["welcome.missing"]));
  const line = el("div", "share-line");
  line.append(el("code", "", snap.projectPath || s()["welcome.need_folder"]), button("btn", s()["welcome.pick"], () => { void pickAndOpen(); }, ui.busy));
  node.append(line);
  const shares = el("div", "share-line");
  const input = document.createElement("input");
  input.className = "line";
  input.placeholder = "\\\\MAY\\share\\ten.git";
  input.disabled = !snap.bound;
  shares.append(input, button("btn", s()["common.add"], () => { void guard(() => addShare(input.value)); }, !snap.bound || ui.busy), button("btn", s()["common.remove"], () => { void guard(() => removeShare(shareRows(snap).find((row) => row.url === ui.share) || plainRow(ui.share))); }, !snap.bound || ui.busy || !ui.share));
  node.append(shares);
  const list = el("div");
  for (const url of snap.shares) {
    const item = el("button", url === ui.share ? "row on" : "row");
    item.type = "button";
    item.append(el("span", "path", url));
    item.addEventListener("click", () => { ui.share = url; render(); });
    list.append(item);
  }
  node.append(list);
  const pair = el("div", "pair");
  pair.append(actionCard(s()["welcome.create"], s()["welcome.create.help"], () => { void guard(createFirst); }), actionCard(s()["welcome.attach"], s()["welcome.attach.help"], () => { void guard(() => startAttach("")); }));
  node.append(pair);
  return node;
}

function plainRow(url: string): ShareRow | undefined {
  if (!url) return undefined;
  return { url, host: url, reachable: false, relation: "", olderThan: "", lockMachine: "", lockUser: "", lockStarted: "", summary: "", author: "", when: "", oid: "" };
}

function actionCard(title: string, help: string, on: () => void) {
  const node = el("article");
  node.append(button("primary", title, on, ui.busy || !ui.snap?.bound), el("p", "note", help));
  return node;
}

function button(className: string, text: string, on: () => void, disabled = false) {
  const node = el("button", className, text);
  node.type = "button";
  node.disabled = disabled;
  node.addEventListener("click", (event) => { event.preventDefault(); on(); });
  return node;
}

function iconFile() {
  return `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5M8 13h8M8 17h5"/></svg>`;
}
function iconClock() {
  return `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8"><circle cx="12" cy="12" r="8"/><path d="M12 8v4l3 2"/></svg>`;
}
function iconDrive() {
  return `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M4 7h16v4H4zM4 13h16v4H4zM7 9h.01M7 15h.01"/></svg>`;
}

async function showTab(tab: Tab) {
  ui.tab = tab;
  ui.diff = null;
  ui.diffKey = "";
  render();
  if (tab === "history") await guard(reloadHistory);
  else if (tab === "changes" && ui.file) await loadWorkDiff();
}

async function take(next: Snapshot) {
  ui.snap = next;
  if (next.split > 0) ui.split = next.split;
  document.documentElement.lang = next.language === "zh-CN" ? "zh-CN" : next.language;
  if (ui.file && !next.files.some((file) => file.path === ui.file)) ui.file = "";
  if (!ui.file) ui.file = next.files.find((file) => !file.localOnly)?.path || next.files[0]?.path || "";
  render();
  await getCurrentWindow().setTitle(next.projectName ? `GitOnLAN — ${next.projectName}` : "GitOnLAN");
  if (ui.tab === "changes" && ui.file) void loadWorkDiff();
}

async function loadWorkDiff() {
  const file = ui.snap?.files.find((item) => item.path === ui.file);
  if (!file) {
    ui.diff = null;
    ui.diffKey = "";
    render();
    return;
  }
  const key = `work:${file.path}:${file.status}`;
  if (ui.diffKey === key && ui.diff) return;
  ui.diffKey = key;
  ui.diff = await api.workDiff(file.path, file.status);
  if (ui.diffKey === key) render();
}

async function reloadHistory() {
  ui.history = await api.loadHistory();
  if (!ui.history.some((row) => row.oid === ui.commit)) ui.commit = ui.history[0]?.oid ?? "";
  ui.histFiles = ui.commit ? await api.historyFiles(ui.commit) : [];
  if (!ui.histFiles.some((file) => file.path === ui.commitFile)) ui.commitFile = ui.histFiles[0]?.path ?? "";
  const file = ui.histFiles.find((item) => item.path === ui.commitFile);
  ui.diff = file && ui.commit ? await api.historyDiff(ui.commit, file.path, file.status) : null;
  ui.diffKey = `hist:${ui.commit}:${ui.commitFile}`;
  render();
}

async function selectCommit(oid: string) {
  ui.commit = oid;
  ui.diffKey = "";
  await guard(reloadHistory);
}

async function selectHistFile(file: WorkFile) {
  ui.commitFile = file.path;
  ui.diff = await api.historyDiff(ui.commit, file.path, file.status);
  ui.diffKey = `hist:${ui.commit}:${file.path}`;
  render();
}

async function guard(job: () => Promise<void>) {
  try {
    await job();
  } catch (err) {
    const info = explain(err);
    if (info.key === "err.conflict" || ui.snap?.repo.conflict) {
      if (ui.snap) await take(await api.snapshot());
      return;
    }
    await showError(err);
  }
}

async function runBusy<T>(foot: string, job: () => Promise<T>) {
  ui.busy = true;
  ui.foot = foot;
  render();
  try {
    return await job();
  } finally {
    ui.busy = false;
    ui.foot = "";
    render();
  }
}

async function doSend() {
  const snap = current();
  if (snap.author.trim()) await api.setAuthor(snap.author.trim());
  const form = { ...ui.form };
  const result = await runBusy(s()["foot.committing"], () => api.sendCommit(form.kind, form.summary, form.part, form.changed, form.reason));
  ui.form.summary = "";
  ui.form.part = "";
  ui.form.changed = "";
  ui.form.reason = "";
  await take(await api.snapshot());
  if (result.pushed) {
    showPush(result, false);
    render();
    if (result.needPull) await pullDialog(await api.previewPull(""));
  } else {
    ui.notice = { text: fmt(s()["form.save_branch"], [result.branch]), action: "" };
    render();
  }
}

async function doPush() {
  const dirty = (ui.snap?.files.length ?? 0) > 0;
  const result = await runBusy(s()["foot.pushing"], () => api.pushShares());
  await take(await api.snapshot());
  showPush(result, dirty);
  render();
  if (result.needPull) await pullDialog(await api.previewPull(""));
}

async function doPull(share: string) {
  const preview = await runBusy(s()["foot.pulling"], () => api.previewPull(share));
  await pullDialog(preview);
}

function showPush(result: { needPull: boolean; outcomes: Outcome[] }, dirty: boolean) {
  const ok = result.outcomes.filter((item) => item.kind === "pushed").length;
  const total = result.outcomes.length;
  const locked = result.outcomes.find((item) => item.kind === "locked");
  let text = fmt(s()["status.pushed"], [String(ok), String(total)]);
  let action = "";
  if (result.needPull) {
    text = s()["status.saved_need_pull"];
    action = "pull";
  } else if (locked) text = fmt(s()["status.pushed_locked"], [String(ok), String(total), locked.host, locked.machine]);
  else if (dirty) text = s()["status.push_skips_dirty"];
  else if (!total) text = s()["welcome.none_received"];
  const skipped = result.outcomes.filter((item) => item.kind === "unreachable").map((item) => item.host);
  if (skipped.length) text = `${text} ${fmt(s()["welcome.skipped"], [skipped.join(", ")])}`;
  ui.notice = { text, action };
}

async function refreshProbe() {
  if (ui.busy || !ui.snap?.repo.hasCommit) return;
  ui.foot = s()["shares.refresh"];
  const foot = document.querySelector(".foot");
  if (foot) foot.textContent = ui.foot;
  try {
    const next = await api.probe();
    ui.notice = ui.notice?.action === "shares" && ui.notice.text === s()["status.no_probe"] ? null : ui.notice;
    await take(next);
  } finally {
    if (!ui.busy) ui.foot = "";
  }
}

async function addShare(raw: string) {
  const url = raw.trim();
  if (!url) return;
  await api.addShare(url);
  await take(await api.snapshot());
}

async function removeShare(row: ShareRow | undefined) {
  if (!row) return;
  const yes = await ask(fmt(s()["shares.remove.ask"], [row.url]), s()["shares.remove"], s()["common.cancel"], false, false);
  if (!yes) return;
  await api.removeShare(row.url);
  if (ui.share === row.url) ui.share = "";
  await take(await api.snapshot());
}

async function runSlot(run: string, row: ShareRow | undefined) {
  if (!row) return;
  if (run === "pull") await doPull(row.url);
  else if (run === "seed") await seed(row);
  else if (run === "attach") await startAttach(row.url);
}

async function seed(row: ShareRow) {
  const yes = await ask(fmt(s()["shares.create.ask"], [row.url]), s()["shares.create_here"], s()["common.cancel"], false, false);
  if (!yes) return;
  const outcomes = await runBusy(fmt(s()["foot.pushing"], [row.host]), () => api.seedShare(row.url));
  await take(await api.snapshot());
  showPush({ needPull: false, outcomes }, false);
  render();
  void refreshProbe();
}

async function updateOlder() {
  const names = current().rows.filter((row) => row.olderThan).map((row) => row.host);
  const yes = await ask(fmt(s()["shares.update.ask"], [names.join("\n")]), s()["shares.update_old"], s()["common.cancel"], false, false);
  if (!yes) return;
  const result = await runBusy(s()["foot.updating"], () => api.updateOlder());
  await take(await api.snapshot());
  showPush(result, false);
  render();
}

async function overwrite(row: ShareRow | undefined) {
  if (!row) return;
  let plan = await runBusy(s()["shares.overwrite"], () => api.planOverwrite(row.url));
  for (;;) {
    const choice = await modal(true, (dialog, close) => {
      dialog.append(title(fmt(s()["overwrite.title"], [plan.host])));
      const body = el("div", "body");
      body.append(el("p", "", s()["overwrite.explain"]));
      for (const commit of plan.commits) body.append(el("div", "commit", `${commit.subject}\n${commit.author} · ${commit.when}`));
      dialog.append(body, dialogFooter([
        button("btn", s()["common.cancel"], () => close("cancel")),
        button("btn", s()["overwrite.do"], () => close("ok")),
      ]));
      focusLater(dialog.querySelectorAll("button")[0] as HTMLButtonElement);
    });
    if (choice !== "ok") return;
    const again = await ask(fmt(s()["overwrite.confirm"], [plan.host]), s()["overwrite.do"], s()["common.cancel"], false, false);
    if (!again) return;
    try {
      await runBusy(s()["shares.overwrite"], () => api.runOverwrite());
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
  const session = await runBusy(s()["foot.attaching"], () => api.prepareAttach(share));
  const applied = await attachDialog(session);
  if (!applied) {
    await api.cancelAttach();
    return;
  }
  try {
    await runBusy(s()["foot.attaching"], () => api.applyAttach());
  } catch (err) {
    await api.cancelAttach();
    throw err;
  }
  ui.tab = "changes";
  ui.form.summary = "";
  ui.form.part = "";
  ui.form.changed = "";
  ui.form.reason = "";
  await take(await api.snapshot());
}

async function createFirst() {
  const snap = current();
  if (!snap.author.trim()) {
    await alert(s()["err.no_author"]);
    return;
  }
  const patterns = await ignoreDialog();
  if (!patterns) return;
  const outcomes = await runBusy(s()["foot.creating"], () => api.createFirst(patterns));
  ui.tab = "shares";
  await take(await api.snapshot());
  showPush({ needPull: outcomes.some((item) => item.kind === "newer"), outcomes }, false);
  render();
  void refreshProbe();
}

async function fileMenu(x: number, y: number, file: WorkFile) {
  const id = await menuAt(x, y, [
    { id: "keep", label: file.localOnly ? s()["changes.menu.release"] : s()["changes.menu.keep"] },
    { id: "discard", label: s()["changes.menu.discard"], disabled: ui.busy || current().repo.foreign },
  ]);
  if (id === "keep") {
    await api.setLocalOnly(file.path, !file.localOnly);
    await take(await api.snapshot());
  } else if (id === "discard") {
    const yes = await ask(s()["changes.discard.ask"], s()["changes.menu.discard"], s()["common.cancel"], false, false);
    if (!yes) return;
    await guard(async () => {
      await api.discardFile(file.path);
      await take(await api.snapshot());
    });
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
  const yes = await ask(s()["history.revert.ask"], s()["history.menu.revert"], s()["common.cancel"], false, false);
  if (!yes) return;
  await guard(async () => {
    const subject = await runBusy(s()["history.menu.revert"], () => api.revertCommit(row.oid));
    ui.form.summary = fmt(s()["msg.revert"], [subject]);
    ui.tab = "changes";
    await take(await api.snapshot());
  });
}

async function shareMenu(x: number, y: number) {
  const snap = current();
  const row = shareRows(snap).find((item) => item.url === ui.share);
  const slot = slotAction(snap, row);
  const id = await menuAt(x, y, [
    { id: "slot", label: slot.label, disabled: !slot.enabled },
    { id: "lock", label: s()["shares.view_lock"], disabled: !row?.lockMachine },
    { id: "remove", label: s()["shares.remove"], disabled: !row || ui.busy },
    { id: "overwrite", label: s()["shares.overwrite"], disabled: row?.relation !== "diverged" || !onMain(snap) },
  ]);
  if (id === "slot") await guard(() => runSlot(slot.run, row));
  else if (id === "lock" && row) await viewLock(row);
  else if (id === "remove") await guard(() => removeShare(row));
  else if (id === "overwrite") await guard(() => overwrite(row));
}

async function openConflicts() {
  const kind = current().repo.conflict || "merge";
  const files = await api.conflictFiles();
  await conflictDialog(kind, files, null);
}

async function renameNow() {
  const snap = current();
  const yes = await ask(fmt(s()["branch.rename.ask"], [snap.repo.branch]), s()["branch.rename.do"], s()["branch.rename.later"], true, true);
  if (!yes) return;
  await guard(async () => {
    await runBusy(s()["status.rename_main"], () => api.renameMain());
    await take(await api.snapshot());
    await refreshProbe();
  });
}

async function pickAndOpen() {
  const path = await api.pickFolder();
  if (path) await openPath(path);
}

async function openPath(path: string) {
  const opened = await api.openProject(path);
  if (opened.kind === "git-file") {
    await alert(s()["err.git_file"]);
    return;
  }
  if (opened.kind === "nested") {
    const yes = await ask(fmt(s()["open.root.ask"], [opened.root]), s()["open.root.do"], s()["common.cancel"], true, true);
    if (yes) await openPath(opened.root);
    return;
  }
  if (opened.kind === "missing") {
    await alert(s()["welcome.missing"]);
    return;
  }
  ui.notice = null;
  ui.history = [];
  ui.commit = "";
  ui.file = "";
  ui.diff = null;
  ui.diffKey = "";
  ui.tab = "changes";
  await take(await api.snapshot());
  await maybeRename();
  if (ui.snap?.repo.hasCommit) void refreshProbe();
}

async function maybePrompt() {
  const snap = ui.snap;
  if (!snap) return;
  if (snap.prompt === "git-file") {
    ui.promptHandled = true;
    await alert(s()["err.git_file"]);
    await api.dismissPrompt();
    return;
  }
  if (snap.prompt === "nested") {
    ui.promptHandled = true;
    const yes = await ask(fmt(s()["open.root.ask"], [snap.promptRoot]), s()["open.root.do"], s()["common.cancel"], true, true);
    await api.dismissPrompt();
    if (yes) await openPath(snap.promptRoot);
    return;
  }
  await maybeRename();
}

async function maybeRename() {
  const snap = ui.snap;
  if (!snap?.repo.missingMain || ui.renameAsked.has(snap.projectPath)) return;
  ui.renameAsked.add(snap.projectPath);
  await renameNow();
}

function folderPop(anchor: HTMLElement) {
  const snap = current();
  popover(anchor, (close) => {
    const card = el("div");
    for (const path of snap.recent) {
      const item = el("button", path === snap.projectPath ? "on" : "");
      item.type = "button";
      item.append(el("div", "", path.split(/[\\/]/).filter(Boolean).pop() || path), el("div", "path", path));
      item.addEventListener("click", () => { close(); void openPath(path); });
      card.append(item);
    }
    const other = el("button", "", s()["project.other"]);
    other.type = "button";
    other.addEventListener("click", () => { close(); void pickAndOpen(); });
    card.append(other);
    return card;
  });
}

function languagePop(anchor: HTMLElement) {
  popover(anchor, (close) => {
    const card = el("div");
    for (const [code, label] of [["vi", "Tiếng Việt"], ["zh-CN", "简体中文"], ["en", "English"]] as const) {
      const item = el("button", code === ui.snap?.language ? "on" : "", label);
      item.type = "button";
      item.addEventListener("click", () => {
        close();
        void api.setLanguage(code).then(async (strings) => {
          if (!ui.snap) return;
          ui.snap.strings = strings;
          ui.snap.language = code;
          render();
        });
      });
      card.append(item);
    }
    return card;
  });
}

function authorPop(anchor: HTMLElement) {
  const snap = current();
  popover(anchor, (close) => {
    const card = el("div");
    for (const name of snap.authors) {
      const item = el("button", name === snap.author ? "on" : "", name);
      item.type = "button";
      item.addEventListener("click", () => { close(); void saveAuthor(name); });
      card.append(item);
    }
    const input = document.createElement("input");
    input.className = "line";
    input.placeholder = s()["author.placeholder"];
    input.value = snap.author;
    input.addEventListener("keydown", (event) => {
      if (event.key === "Enter") { event.preventDefault(); close(); void saveAuthor(input.value); }
    });
    input.addEventListener("blur", () => { void saveAuthor(input.value); });
    card.append(input);
    setTimeout(() => input.focus(), 0);
    return card;
  });
}

async function saveAuthor(name: string) {
  const trimmed = name.trim();
  if (!trimmed || !ui.snap || trimmed === ui.snap.author) return;
  await api.setAuthor(trimmed);
  ui.snap.author = trimmed;
  ui.snap.authors = [trimmed, ...ui.snap.authors.filter((item) => item !== trimmed)].slice(0, 10);
  render();
}

function popover(anchor: HTMLElement, build: (close: () => void) => HTMLElement) {
  const pop = popNode();
  pop.className = "pop";
  const close = () => { pop.replaceChildren(); pop.className = ""; };
  pop.replaceChildren(build(close));
  const rect = anchor.getBoundingClientRect();
  pop.style.left = `${Math.min(rect.left, window.innerWidth - 280)}px`;
  pop.style.top = `${Math.min(rect.bottom + 6, window.innerHeight - 40)}px`;
  setTimeout(() => {
    const away = (event: MouseEvent) => {
      if (!pop.contains(event.target as Node)) {
        close();
        document.removeEventListener("mousedown", away);
      }
    };
    document.addEventListener("mousedown", away);
  }, 0);
}

function closePop() {
  const pop = popNode();
  pop.replaceChildren();
  pop.className = "";
}

function menuAt(x: number, y: number, items: { id: string; label: string; disabled?: boolean; title?: string }[]) {
  return new Promise<string>((resolve) => {
    const pop = popNode();
    pop.className = "pop menu";
    pop.style.left = `${x}px`;
    pop.style.top = `${y}px`;
    let done = false;
    const close = (id: string) => {
      if (done) return;
      done = true;
      pop.replaceChildren();
      pop.className = "";
      resolve(id);
    };
    for (const item of items) {
      const node = el("button", "", item.label);
      node.type = "button";
      node.disabled = Boolean(item.disabled);
      if (item.title) node.title = item.title;
      node.addEventListener("click", () => { if (!item.disabled) close(item.id); });
      pop.append(node);
    }
    setTimeout(() => {
      const away = (event: MouseEvent) => {
        if (!pop.contains(event.target as Node)) {
          document.removeEventListener("mousedown", away);
          close("");
        }
      };
      document.addEventListener("mousedown", away);
    }, 0);
  });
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
      body.append(button("btn", s()["common.details"], () => { box.hidden = !box.hidden; }), box);
    }
    dialog.append(body, dialogFooter([button("primary", s()["common.close"], () => close("ok"))]));
    focusLater(dialog.querySelector("footer button"));
  }).then(() => undefined);
}

function showError(err: unknown) {
  const info = explain(err);
  const extra = !info.key || info.key === "err.unknown" ? info.detail : "";
  return alert(info.text, extra);
}

function ask(text: string, ok: string, cancel: string, defOk: boolean, primary: boolean) {
  return modal(false, (dialog, close) => {
    dialog.append(title(s()["app.title"] || "GitOnLAN"));
    const body = el("div", "body");
    body.append(el("p", "", text));
    const okBtn = button(primary && defOk ? "primary" : "btn", ok, () => close("ok"));
    const cancelBtn = button("btn", cancel, () => close("cancel"));
    dialog.append(body, dialogFooter(defOk ? [cancelBtn, okBtn] : [okBtn, cancelBtn]));
    focusLater(defOk ? okBtn : cancelBtn);
  }).then((value) => value === "ok");
}

function ignoreDialog() {
  const selected = new Set(current().ignore);
  return modal(false, (dialog, close) => {
    dialog.append(title(s()["ignore.title"]));
    const body = el("div", "body");
    body.append(el("p", "", s()["ignore.hint"]));
    for (const pattern of current().ignore) {
      const label = el("label", "check");
      const box = document.createElement("input");
      box.type = "checkbox";
      box.checked = true;
      box.addEventListener("change", () => { if (box.checked) selected.add(pattern); else selected.delete(pattern); });
      label.append(box, el("code", "", pattern));
      body.append(label);
      if (pattern === "packages/") body.append(el("p", "note", s()["ignore.packages"]));
    }
    const ok = button("primary", s()["common.continue"], () => close("ok"));
    dialog.append(body, dialogFooter([button("btn", s()["common.cancel"], () => close("cancel")), ok]));
    focusLater(ok);
  }).then((value) => value === "ok" ? [...selected] : null);
}

async function attachDialog(session: AttachSession) {
  let currentSession = session;
  const selected = new Set<string>();
  const choice = await modal(true, (dialog, close) => {
    const paintDialog = () => {
      dialog.replaceChildren();
      dialog.append(title(s()["attach.title"]));
      const body = el("div", "body");
      if (currentSession.backup) body.append(el("p", "", fmt(s()["attach.backup"], [currentSession.backup])));
      body.append(el("p", "note", `${s()["attach.which"]}: ${currentSession.share}`), el("p", "", s()["attach.note"]));
      for (const group of ["local", "share", "both"] as const) {
        const files = currentSession.files.filter((file) => file.group === group);
        if (!files.length) continue;
        const key = group === "local" ? "attach.group.local" : group === "share" ? "attach.group.share" : "attach.group.both";
        const head = el("button", "group", fmt(s()[key], [String(files.length)]));
        head.type = "button";
        head.addEventListener("click", () => { for (const file of files) selected.add(file.path); paintDialog(); });
        body.append(head);
        for (const file of files) {
          const row = el("button", selected.has(file.path) ? "row on" : "row");
          row.type = "button";
          row.append(el("span", "path", file.path), el("span", "meta", file.take ? s()["attach.take"] : s()["attach.keep"]));
          row.addEventListener("click", (event) => {
            if (event.ctrlKey || event.metaKey) {
              if (selected.has(file.path)) selected.delete(file.path); else selected.add(file.path);
            } else {
              selected.clear();
              selected.add(file.path);
            }
            paintDialog();
          });
          body.append(row);
        }
      }
      const counts = countAttach(currentSession);
      body.append(el("p", "", fmt(s()["attach.summary"], counts)));
      dialog.append(body, dialogFooter([
        button("btn", s()["attach.keep"], () => { void setTake(false); }, selected.size === 0),
        button("btn", s()["attach.take"], () => { void setTake(true); }, selected.size === 0),
        button("btn", s()["common.cancel"], () => close("cancel")),
        button("primary", s()["common.continue"], () => close("ok")),
      ]));
    };
    const setTake = async (take: boolean) => {
      currentSession = await api.setAttach([...selected], take);
      paintDialog();
    };
    paintDialog();
  });
  return choice === "ok";
}

function countAttach(session: AttachSession): string[] {
  let take = 0;
  let aside = 0;
  let keep = 0;
  for (const file of session.files) {
    if (file.group === "local" && file.take) aside += 1;
    else if ((file.group === "share" || file.group === "both") && file.take) take += 1;
    else keep += 1;
  }
  return [String(take), String(aside), String(keep)];
}

async function pullDialog(preview: Preview | null) {
  if (!preview) {
    ui.notice = { text: s()["status.up_to_date"], action: "" };
    render();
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
      const diff = el("div", "scroll stage-bg");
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
        diff.replaceChildren(diffFrom(view));
      };
      paintFiles();
      void show();
      split.append(list, diff);
      split.style.minHeight = "240px";
      body.append(split);
      if (currentPreview.unpushed > 0) body.append(el("p", "", fmt(s()["pull.merge"], [String(currentPreview.unpushed), s()["msg.merge_share"]])));
      else body.append(el("p", "", s()["pull.ff"]));
      if (currentPreview.dirty) body.append(el("p", "", s()["pull.dirty_note"]));
      const accept = button(care ? "btn" : "primary", s()["pull.accept"], () => close("ok"));
      const later = button("btn", s()["pull.later"], () => close("cancel"));
      dialog.append(body, dialogFooter([later, accept]));
      focusLater(care ? later : accept);
    });
    if (choice !== "ok") return;
    try {
      const result = await runBusy(fmt(s()["foot.pulling"], [currentPreview.host]), () => api.applyPull());
      await take(await api.snapshot());
      if (result.paused) ui.notice = { text: s()["status.handle_conflicts"], action: "conflicts" };
      else showPush(result, false);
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

function diffFrom(view: DiffView) {
  ui.diff = view;
  return diffBlock();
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
    const skip = button("btn", s()["lock.skip"], () => finish("skip"));
    const wait = button("btn", s()["lock.wait"], () => {
      waiting = true;
      signal.textContent = s()["lock.waiting"];
      skip.textContent = s()["common.cancel"];
    });
    const unlock = button("btn", s()["lock.break"], () => { void tryBreak(); }, true);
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
      const yes = await ask(fmt(s()["lock.break.ask"], [info.machine]), s()["lock.break.do"], s()["lock.break.dont"], false, false);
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

async function conflictDialog(kind: string, files: ConflictFile[], gateId: number | null) {
  const choices = new Map<string, string>();
  const selected = new Set<string>();
  const mine = kind === "revert" ? s()["conflict.mine_revert"] : s()["conflict.mine"];
  const theirs = kind === "revert" ? s()["conflict.theirs_revert"] : s()["conflict.theirs"];
  const choice = await modal(true, (dialog, close) => {
    const paintDialog = () => {
      dialog.replaceChildren();
      dialog.append(title(fmt(s()["conflict.title"], [String(files.length)])));
      const body = el("div", "body");
      for (const file of files) {
        const row = el("button", selected.has(file.path) ? "row on" : "row");
        row.type = "button";
        const side = choices.get(file.path);
        const label = side === "mine" ? mine : side === "theirs" ? theirs : side === "manual" ? s()["conflict.choice.manual"] : s()["conflict.choice.none"];
        row.append(el("span", "path", file.path), el("span", "meta", label));
        row.addEventListener("click", (event) => {
          if (!(event.ctrlKey || event.metaKey)) selected.clear();
          if (selected.has(file.path) && (event.ctrlKey || event.metaKey)) selected.delete(file.path);
          else selected.add(file.path);
          paintDialog();
        });
        body.append(row);
      }
      body.append(el("p", "note", s()["conflict.form_note"]));
      const ready = files.every((file) => choices.has(file.path));
      const apply = (side: string) => {
        for (const path of selected) {
          const group = files.find((file) => file.path === path)?.group;
          choices.set(path, side);
          if (group) for (const file of files) if (file.group === group) choices.set(file.path, side);
        }
        paintDialog();
      };
      const manualOn = [...selected].some((path) => files.find((file) => file.path === path)?.binary);
      dialog.append(body, dialogFooter([
        button("btn", mine, () => apply("mine"), selected.size === 0),
        button("btn", theirs, () => apply("theirs"), selected.size === 0),
        button("btn", s()["conflict.manual"], () => apply("manual"), selected.size === 0 || manualOn),
        button(ready ? "primary" : "btn", s()["conflict.continue"], () => { if (ready) close("ok"); }, !ready),
      ]));
    };
    paintDialog();
  });
  const payload: Choice[] = files.map((file) => ({ path: file.path, side: choices.get(file.path) || "mine" }));
  if (choice !== "ok") {
    if (gateId != null) await api.gateReply({ id: gateId, cancel: true });
    return;
  }
  if (gateId != null) await api.gateReply({ id: gateId, choices: payload });
  else {
    await guard(async () => {
      await api.resolveConflict(kind, payload);
      await take(await api.snapshot());
    });
  }
}

async function branchDialog() {
  let note = "";
  let draft = "";
  let branches = await api.loadBranches();
  await modal(false, (dialog, close) => {
    const paintDialog = () => {
      dialog.replaceChildren();
      dialog.append(title(s()["toolbar.branch"]));
      const body = el("div", "body");
      body.append(el("p", "", s()["branch.intro"]));
      const input = document.createElement("input");
      input.className = "line";
      input.placeholder = s()["branch.name"];
      input.value = draft;
      body.append(input);
      if (note) body.append(el("p", "note", note));
      for (const item of branches) {
        const marked = item.name === draft;
        const row = el("button", marked || (item.current && !draft) ? "row on" : "row");
        row.type = "button";
        row.append(el("span", "path", item.name));
        if (item.current) row.append(el("span", "meta", s()["branch.current"]));
        row.addEventListener("click", () => { draft = item.name; paintDialog(); });
        body.append(row);
      }
      const reload = async () => {
        branches = await api.loadBranches();
        note = "";
        await take(await api.snapshot());
        paintDialog();
      };
      const named = () => input.value.trim();
      const fail = (err: unknown) => { note = explain(err).text; draft = input.value; paintDialog(); };
      const off = !draft.trim() || ui.busy;
      const switchBtn = button("btn", s()["branch.switch"], () => { const name = named(); if (name) void api.switchBranch(name).then(reload).catch(fail); }, off);
      const mergeBtn = button("btn", s()["branch.merge"], () => { draft = input.value; void mergeNamed(named(), paintDialog, (text) => { note = text; paintDialog(); }); }, off);
      const createBtn = button("primary", s()["branch.create"], () => { const name = named(); if (name) void api.createBranch(name).then(reload).catch(fail); }, off);
      input.addEventListener("input", () => {
        draft = input.value;
        const blocked = !draft.trim() || ui.busy;
        switchBtn.disabled = blocked;
        mergeBtn.disabled = blocked;
        createBtn.disabled = blocked;
      });
      dialog.append(body, dialogFooter([
        button("btn", s()["common.close"], () => close("ok")),
        switchBtn,
        mergeBtn,
        createBtn,
      ]));
      focusLater(input);
    };
    paintDialog();
  });
}

async function mergeNamed(name: string, paint: () => void, fail: (text: string) => void) {
  if (!name) return;
  const yes = await ask(fmt(s()["branch.merge.ask"], [name, current().repo.branch || "main"]), s()["branch.merge"], s()["common.cancel"], false, false);
  if (!yes) return;
  try {
    await api.mergeBranch(name);
    await take(await api.snapshot());
    paint();
  } catch (err) {
    fail(explain(err).text);
    paint();
  }
}

async function onGate(payload: { kind: string; id: number; share?: string; machine?: string; user?: string; started?: string; conflict?: string; files?: ConflictFile[] }) {
  if (payload.kind === "lock" && payload.share) {
    await lockDialog({ share: payload.share, machine: payload.machine || "", user: payload.user || "", started: payload.started || "" }, payload.id);
    return;
  }
  if (payload.kind === "conflict" && payload.files) await conflictDialog(payload.conflict || "merge", payload.files, payload.id);
}

async function saveWindow() {
  const win = getCurrentWindow();
  const factor = await win.scaleFactor();
  const pos = await win.outerPosition();
  const size = await win.innerSize();
  ui.maximized = await win.isMaximized();
  await api.setWindow({
    x: Math.round(pos.x / factor),
    y: Math.round(pos.y / factor),
    width: Math.round(size.width / factor),
    height: Math.round(size.height / factor),
    maximized: ui.maximized,
    split: ui.split,
  });
}

function scheduleSave() {
  window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(() => { void saveWindow(); }, 400);
}

async function boot() {
  await listen("gate", (event) => { void onGate(event.payload as { kind: string; id: number; share?: string; machine?: string; user?: string; started?: string; conflict?: string; files?: ConflictFile[] }); });
  await listen<{ share: string }>("progress", (event) => {
    if (!ui.snap) return;
    ui.foot = fmt(s()["foot.pushing"], [hostOf(event.payload.share)]);
    const foot = document.querySelector(".foot");
    if (foot) foot.textContent = ui.foot;
  });
  const win = getCurrentWindow();
  await win.onMoved(() => scheduleSave());
  await win.onResized(() => {
    scheduleSave();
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
    if (!payload || ui.busy || ui.layers > 0) return;
    const active = document.activeElement;
    if (active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement) return;
    void api.snapshot().then((next) => take(next)).catch((err) => showError(err));
  });
  window.setInterval(() => { if (!ui.busy && ui.layers === 0 && ui.snap?.repo.hasCommit) void refreshProbe().catch(() => undefined); }, 300_000);
  window.addEventListener("contextmenu", (event) => event.preventDefault());
  window.addEventListener("keydown", (event) => {
    if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "r")) {
      event.preventDefault();
      void guard(async () => { await take(await api.snapshot()); await refreshProbe(); });
    }
  });
  try {
    await take(await api.snapshot());
    await maybePrompt();
    if (ui.snap?.repo.hasCommit) void refreshProbe().catch(() => undefined);
  } catch (err) {
    appNode().textContent = explain(err).text;
  }
}

void boot();
