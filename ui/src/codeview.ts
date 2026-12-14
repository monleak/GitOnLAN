import { glyph } from "./icons";

export interface CodeLine {
  kind: string;
  text: string;
  oldNo: number | null;
  newNo: number | null;
  hunk?: number | null;
}

interface Tok {
  i: number;
  j: number;
  cls: string;
}

type Carry = "none" | "block" | "verbatim" | "raw" | "xml-comment";
type Family = "c" | "xml" | "json" | "sql" | "vb" | "css" | "plain";

const CS = words(`abstract as base bool break byte case catch char checked class const continue decimal default delegate do double else enum event explicit extern false finally fixed float for foreach goto if implicit in int interface internal is lock long namespace new null object operator out override params private protected public readonly ref return sbyte sealed short sizeof stackalloc static string struct switch this throw true try typeof uint ulong unchecked unsafe ushort using virtual void volatile while async await var record nameof yield partial required file scoped nint nuint and or not`);
const JS = words(`async await break case catch class const continue debugger default delete do else export extends false finally for from function if import in instanceof let new null of return static super switch this throw true try typeof var void while with yield interface type enum implements package private protected public`);
const RUST = words(`as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while`);
const JAVA = words(`abstract assert boolean break byte case catch char class const continue default do double else enum extends final finally float for goto if implements import instanceof int interface long native new null package private protected public return short static strictfp super switch synchronized this throw throws transient true try void volatile while var record yield`);
const GO = words(`break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var true false nil`);
const CPP = words(`alignas alignof and and_eq asm auto bitand bitor bool break case catch char char8_t char16_t char32_t class compl concept const consteval constexpr constinit const_cast continue co_await co_return co_yield decltype default delete do double dynamic_cast else enum explicit export extern false float for friend goto if inline int long mutable namespace new noexcept not not_eq nullptr operator or or_eq private protected public register reinterpret_cast return short signed sizeof static static_assert static_cast struct switch template this thread_local throw true try typedef typeid typename union unsigned using virtual void volatile wchar_t while`);
const SQL = words(`select from where insert update delete join left right inner outer full on as and or not null is in like group order by having union create table view index into values set begin end if else case when then declare int varchar nvarchar datetime bit primary key constraint exists between distinct top limit offset`);
const VB = words(`addhandler addressof alias and andalso as boolean byref byval call case catch class const continue dim do each else elseif end endif enum erase error event exit false finally for friend function get global goto handles if implements imports in inherits interface is isnot let lib like loop me mod module mustinherit mustoverride mybase myclass namespace new next not nothing notinheritable notoverridable of on operator option optional or orelse overrides paramarray partial private property protected public raiseevent readonly redim rem removehandler resume return select set shadows shared static step stop structure sub synclock then throw to true try trycast typeof until using when while with withevents writeonly xor`);

function words(text: string) {
  return new Set(text.split(/\s+/).filter(Boolean));
}

export function codeLines(diff: { text: string; lines?: CodeLine[] }): CodeLine[] {
  if (diff.lines && diff.lines.length) return diff.lines;
  return linesFromText(diff.text);
}

const SPLIT_ENTER = 840;
const SPLIT_LEAVE = 780;

export interface DiffLabels {
  before: string;
  after: string;
}

export interface CodeEdit {
  text: string;
  onInput: (text: string) => void;
}

interface Slot {
  line: CodeLine;
  index: number;
}

type Band =
  | { t: "hunk"; text: string; hunk: number | null }
  | { t: "gap" }
  | { t: "more"; text: string }
  | { t: "pair"; left: Slot | null; right: Slot | null };

interface Spec {
  lines: CodeLine[];
  path: string;
  more: string;
  labels: DiffLabels;
  mode: "" | "one" | "split" | "inline";
  lock: "" | "one";
  hunkLabel: string;
  onHunk?: (index: number) => void;
  edit: CodeEdit | null;
}

interface FileBuf {
  lines: string[];
  ends: boolean;
}

const specs = new Map<HTMLElement, Spec>();
const watches = new Map<HTMLElement, ResizeObserver>();
const pending = new Set<HTMLElement>();

export function mountCode(host: HTMLElement, lines: CodeLine[], path: string, more: string, labels: DiffLabels, lock: "" | "one" = "", hunkLabel = "", onHunk?: (index: number) => void, edit: CodeEdit | null = null) {
  specs.set(host, { lines, path, more, labels, mode: "", lock, hunkLabel, onHunk, edit });
  pending.add(host);
  if (host.isConnected) flushCode();
  else requestAnimationFrame(() => flushCode());
}

export function clearCode(host: HTMLElement) {
  pending.delete(host);
  specs.delete(host);
  const watch = watches.get(host);
  if (watch) {
    watch.disconnect();
    watches.delete(host);
  }
  delete host.dataset.diffMode;
  host.classList.remove("is-split", "is-stack", "is-edit", "is-inline");
}

export function flushCode() {
  for (const [host, watch] of watches) {
    if (!host.isConnected) {
      watch.disconnect();
      watches.delete(host);
      specs.delete(host);
    }
  }
  for (const host of [...pending]) {
    if (!host.isConnected) continue;
    pending.delete(host);
    paintCode(host, true);
  }
}

function paintCode(host: HTMLElement, force: boolean) {
  const spec = specs.get(host);
  if (!spec || !host.isConnected) return;
  const pair = Boolean(spec.edit) || spec.lock !== "one";
  const wide = pair && (spec.mode === "split" || spec.mode === "inline"
    ? host.clientWidth >= SPLIT_LEAVE
    : host.clientWidth >= SPLIT_ENTER);
  const mode = !pair ? "one" : wide ? "split" : spec.edit ? "inline" : "one";
  if (!force && spec.mode === mode) {
    if (spec.edit) syncEdit(host, spec.edit);
    return;
  }
  const top = readTop(host);
  spec.mode = mode;
  host.dataset.diffMode = mode;
  host.classList.toggle("is-split", mode === "split");
  host.classList.toggle("is-stack", false);
  host.classList.toggle("is-inline", mode === "inline");
  host.classList.toggle("is-edit", Boolean(spec.edit));
  const key = host.dataset.scroll || host.dataset.scrollKey || "";
  if (key) host.dataset.scrollKey = key;
  host.replaceChildren(
    mode === "one" ? renderCode(spec)
      : mode === "inline" ? renderInlineEdit(spec)
        : renderSplit(spec),
  );
  if (mode === "split") {
    if (key) delete host.dataset.scroll;
    const before = host.querySelector<HTMLElement>(".code-side.before .side-body");
    const after = host.querySelector<HTMLElement>(".code-side.after .side-body, .code-side.after .side-edit");
    const gutter = host.querySelector<HTMLElement>(".code-gutter .gutter-body");
    if (before && after) {
      if (key) after.dataset.scroll = key;
      before.scrollTop = top;
      after.scrollTop = top;
      if (gutter) gutter.scrollTop = top;
      if (spec.edit && gutter) wireSyncMany([before, gutter, after]);
      else if (!spec.edit) wireSync(before, after);
    }
  } else if (mode === "inline") {
    if (key) delete host.dataset.scroll;
    const body = host.querySelector<HTMLElement>(".inline-edit");
    if (body) {
      if (key) body.dataset.scroll = key;
      body.scrollTop = top;
    }
  } else if (key) {
    host.dataset.scroll = key;
    host.scrollTop = top;
  }
  if (!watches.has(host)) {
    const watch = new ResizeObserver(() => paintCode(host, false));
    watches.set(host, watch);
    watch.observe(host);
  }
}

function syncEdit(host: HTMLElement, edit: CodeEdit) {
  const field = host.querySelector<HTMLTextAreaElement>(".side-edit");
  if (field) {
    if (field === document.activeElement) return;
    if (field.value !== edit.text) field.value = edit.text;
    return;
  }
  const root = host.querySelector<HTMLElement>(".inline-edit, .codeview.is-edit-split");
  if (!root || root.contains(document.activeElement)) return;
  const buf = splitFile(edit.text);
  const inputs = Array.from(root.querySelectorAll<HTMLInputElement>(".line-edit"));
  if (!inputs.length) return;
  let dirty = false;
  for (const input of inputs) {
    const line = Number(input.dataset.line);
    if (!Number.isFinite(line) || line < 0 || line >= buf.lines.length) continue;
    if (input.value !== buf.lines[line]) {
      input.value = buf.lines[line];
      dirty = true;
    }
  }
  void dirty;
}

function readTop(host: HTMLElement) {
  const key = host.dataset.scroll || host.dataset.scrollKey || "";
  if (key && host.dataset.scroll === key) return host.scrollTop;
  if (key) {
    const node = host.querySelector<HTMLElement>(`[data-scroll="${CSS.escape(key)}"]`);
    if (node) return node.scrollTop;
  }
  const inline = host.querySelector<HTMLElement>(".inline-edit");
  if (inline) return inline.scrollTop;
  const side = host.querySelector<HTMLElement>(".code-side.after .side-body, .code-side.after .side-edit");
  return side ? side.scrollTop : host.scrollTop;
}

function wireSync(before: HTMLElement, after: HTMLElement) {
  wireSyncMany([before, after]);
}

function wireSyncMany(panes: HTMLElement[]) {
  let lock = false;
  for (const from of panes) {
    from.addEventListener("scroll", () => {
      if (lock) return;
      lock = true;
      for (const to of panes) {
        if (to !== from && to.scrollTop !== from.scrollTop) to.scrollTop = from.scrollTop;
      }
      lock = false;
    });
  }
  const head = panes[0];
  const rest = panes.slice(1);
  if (!head || !rest.length) return;
  head.addEventListener("wheel", (event) => {
    if (event.shiftKey || Math.abs(event.deltaX) > Math.abs(event.deltaY)) return;
    for (const to of rest) to.scrollTop += event.deltaY;
    event.preventDefault();
  }, { passive: false });
}

function renderCode(spec: Spec) {
  const view = document.createElement("div");
  view.className = "codeview";
  const marks = wordMarks(spec.lines);
  const family = familyOf(spec.path);
  const ext = extension(spec.path);
  const carry = { v: "none" as Carry };
  for (let index = 0; index < spec.lines.length; index += 1) {
    const line = spec.lines[index];
    if (line.kind === "gap") {
      appendGap(view);
      carry.v = "none";
      continue;
    }
    if (line.kind === "hunk") {
      appendHunk(view, line.text, true, line.hunk ?? null, spec.hunkLabel, spec.onHunk);
      carry.v = "none";
      continue;
    }
    appendCodeRow(view, line, index, marks, family, ext, carry, "one");
  }
  if (spec.more) appendHunk(view, spec.more, false, null, "", undefined);
  return view;
}

function renderSplit(spec: Spec) {
  return renderPair(spec, "codeview split");
}

function renderInlineEdit(spec: Spec) {
  const edit = spec.edit;
  if (!edit) return renderCode(spec);
  const buf = splitFile(edit.text);
  if (buf.lines.length > 2000) {
    const wrap = document.createElement("div");
    wrap.className = "codeview inline-edit is-plain";
    wrap.append(sideEdit(spec.labels.after, edit));
    return wrap;
  }
  const view = document.createElement("div");
  view.className = "codeview inline-edit";
  view.dataset.scroll = "edit";
  view.dataset.focus = "edit";
  const marks = wordMarks(spec.lines);
  const family = familyOf(spec.path);
  const ext = extension(spec.path);
  const dels = delsBeforeNew(spec.lines);
  const kinds = afterKinds(spec.lines);
  const emit = () => {
    const text = joinFile(buf);
    edit.text = text;
    edit.onInput(text);
  };
  const rebuild = (focusLine: number, caret: number) => {
    emit();
    const top = view.scrollTop;
    const next = renderInlineEdit(spec);
    view.replaceWith(next);
    next.scrollTop = top;
    requestAnimationFrame(() => {
      const field = next.querySelector<HTMLInputElement>(`input[data-line="${focusLine}"]`);
      if (!field) return;
      field.focus();
      const at = Math.min(caret, field.value.length);
      field.setSelectionRange(at, at);
    });
  };

  for (let index = 0; index < buf.lines.length; index += 1) {
    const no = index + 1;
    for (const dead of dels.get(no) ?? []) {
      appendInlineDel(view, dead.text, dead.index, marks, family, ext);
    }
    appendInlineLine(view, buf, index, kinds.get(no) ?? "ctx", emit, rebuild);
  }
  for (const dead of dels.get(0) ?? []) {
    appendInlineDel(view, dead.text, dead.index, marks, family, ext);
  }
  if (spec.more) appendHunk(view, spec.more, false, null, "", undefined);
  return view;
}

function splitFile(text: string): FileBuf {
  if (!text) return { lines: [""], ends: false };
  const ends = text.endsWith("\n");
  const lines = text.split("\n");
  if (ends) lines.pop();
  if (!lines.length) lines.push("");
  return { lines, ends };
}

function joinFile(buf: FileBuf) {
  const body = buf.lines.join("\n");
  return buf.ends ? `${body}\n` : body;
}

function delsBeforeNew(lines: CodeLine[]) {
  const out = new Map<number, Array<{ text: string; index: number }>>();
  let pending: Array<{ text: string; index: number }> = [];
  const flush = (no: number) => {
    if (!pending.length) return;
    const list = out.get(no) ?? [];
    list.push(...pending);
    out.set(no, list);
    pending = [];
  };
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    if (line.kind === "del") {
      pending.push({ text: line.text, index });
      continue;
    }
    if (line.kind === "add" || line.kind === "ctx") {
      flush(line.newNo ?? 0);
      continue;
    }
    if (pending.length) flush(0);
  }
  if (pending.length) flush(0);
  return out;
}

function afterKinds(lines: CodeLine[]) {
  const out = new Map<number, string>();
  for (const line of lines) {
    if ((line.kind === "add" || line.kind === "ctx") && line.newNo) out.set(line.newNo, line.kind);
  }
  return out;
}

function appendInlineDel(parent: HTMLElement, text: string, index: number, marks: Map<number, Array<[number, number]>>, family: Family, ext: string) {
  const row = document.createElement("div");
  row.className = "code-row del inline-del";
  const ln = document.createElement("span");
  ln.className = "ln";
  const sig = document.createElement("span");
  sig.className = "sig del";
  sig.textContent = "-";
  const src = document.createElement("span");
  src.className = "src";
  const carry = { v: "none" as Carry };
  const lexed = lexLine(family, ext, text, carry.v);
  fillSource(src, text, lexed.toks, marks.get(index) ?? []);
  row.append(ln, sig, src);
  parent.append(row);
}

function appendInlineLine(parent: HTMLElement, buf: FileBuf, index: number, kind: string, emit: () => void, rebuild: (focusLine: number, caret: number) => void) {
  const row = document.createElement("div");
  row.className = `code-row ${kind === "add" ? "add" : "ctx"} inline-line`;
  const ln = document.createElement("span");
  ln.className = "ln";
  ln.textContent = String(index + 1);
  const sig = document.createElement("span");
  sig.className = `sig ${kind === "add" ? "add" : ""}`;
  sig.textContent = kind === "add" ? "+" : "";
  const field = document.createElement("input");
  field.type = "text";
  field.className = "src line-edit";
  field.value = buf.lines[index] ?? "";
  field.spellcheck = false;
  field.dataset.line = String(index);
  field.addEventListener("input", () => {
    buf.lines[index] = field.value;
    emit();
  });
  field.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      const at = field.selectionStart ?? field.value.length;
      buf.lines[index] = field.value.slice(0, at);
      buf.lines.splice(index + 1, 0, field.value.slice(at));
      rebuild(index + 1, 0);
      return;
    }
    if (event.key === "Backspace" && (field.selectionStart ?? 0) === 0 && (field.selectionEnd ?? 0) === 0 && index > 0) {
      event.preventDefault();
      const at = (buf.lines[index - 1] ?? "").length;
      buf.lines[index - 1] = `${buf.lines[index - 1] ?? ""}${buf.lines[index] ?? ""}`;
      buf.lines.splice(index, 1);
      rebuild(index - 1, at);
    }
  });
  row.append(ln, sig, field);
  parent.append(row);
}

function renderPair(spec: Spec, className: string) {
  const view = document.createElement("div");
  view.className = className;
  const marks = wordMarks(spec.lines);
  const family = familyOf(spec.path);
  const ext = extension(spec.path);
  const rows = bands(spec.lines, spec.more);
  if (spec.edit) {
    view.classList.add("is-edit-split");
    const jump = (lineNo: number) => jumpEditLine(view, lineNo);
    view.append(
      sideColumn("before", spec.labels.before, rows, marks, family, ext, "old", "", undefined, jump),
      sideGutter(rows, spec.hunkLabel, spec.onHunk),
      sideEditAfter(spec.labels.after, rows, marks, family, ext, spec.edit),
    );
    return view;
  }
  view.append(
    sideColumn("before", spec.labels.before, rows, marks, family, ext, "old", "", undefined),
    sideColumn("after", spec.labels.after, rows, marks, family, ext, "new", spec.hunkLabel, spec.onHunk),
  );
  return view;
}

function sideEdit(label: string, edit: CodeEdit) {
  const column = document.createElement("div");
  column.className = "code-side after";
  const cap = document.createElement("div");
  cap.className = "side-cap";
  cap.textContent = label;
  const field = document.createElement("textarea");
  field.className = "side-edit";
  field.value = edit.text;
  field.spellcheck = false;
  field.dataset.focus = "edit";
  field.dataset.scroll = "edit";
  field.addEventListener("input", () => edit.onInput(field.value));
  column.append(cap, field);
  return column;
}

function sideGutter(rows: Band[], hunkLabel: string, onHunk?: (index: number) => void) {
  const column = document.createElement("div");
  column.className = "code-gutter";
  const cap = document.createElement("div");
  cap.className = "side-cap gutter-cap";
  const body = document.createElement("div");
  body.className = "gutter-body";
  column.append(cap, body);
  for (let index = 0; index < rows.length; index += 1) {
    const row = rows[index];
    if (row.t === "hunk" || row.t === "more") {
      const cell = document.createElement("div");
      cell.className = "gutter-row hunk";
      body.append(cell);
      continue;
    }
    if (row.t === "gap") {
      const cell = document.createElement("div");
      cell.className = "gutter-row gap";
      body.append(cell);
      continue;
    }
    const cell = document.createElement("div");
    cell.className = "gutter-row pair";
    const hunk = changeHunk(rows, index);
    if (onHunk && hunk != null && hunkLabel && isChangeMid(rows, index)) {
      const btn = document.createElement("span");
      btn.className = "gutter-arrow";
      btn.tabIndex = 0;
      btn.setAttribute("role", "button");
      btn.title = hunkLabel;
      btn.setAttribute("aria-label", hunkLabel);
      btn.innerHTML = glyph("switch");
      const act = (event: Event) => {
        event.preventDefault();
        event.stopPropagation();
        onHunk(hunk);
      };
      btn.addEventListener("click", act);
      btn.addEventListener("keydown", (event) => {
        if (event.key !== "Enter" && event.key !== " ") return;
        act(event);
      });
      cell.append(btn);
    }
    body.append(cell);
  }
  return column;
}

function isChangePair(row: Band) {
  return row.t === "pair" && (row.left?.line.kind === "del" || row.right?.line.kind === "add");
}

function changeStart(rows: Band[], index: number) {
  let start = index;
  while (start > 0 && isChangePair(rows[start - 1])) start -= 1;
  return start;
}

function changeSpan(rows: Band[], start: number) {
  let count = 0;
  while (start + count < rows.length && isChangePair(rows[start + count])) count += 1;
  return count;
}

function isChangeMid(rows: Band[], index: number) {
  if (!isChangePair(rows[index])) return false;
  const start = changeStart(rows, index);
  const span = changeSpan(rows, start);
  if (!span) return false;
  return index === start + Math.floor((span - 1) / 2);
}

function changeHunk(rows: Band[], index: number) {
  for (let look = index; look >= 0; look -= 1) {
    const row = rows[look];
    if (row.t === "hunk" && row.hunk != null) return row.hunk;
  }
  return null;
}

function sideEditAfter(label: string, rows: Band[], marks: Map<number, Array<[number, number]>>, family: Family, ext: string, edit: CodeEdit) {
  const column = document.createElement("div");
  column.className = "code-side after";
  const cap = document.createElement("div");
  cap.className = "side-cap";
  cap.textContent = label;
  const body = document.createElement("div");
  body.className = "side-body";
  body.dataset.scroll = "edit";
  body.dataset.focus = "edit";
  column.append(cap, body);
  const buf = splitFile(edit.text);
  const emit = () => {
    const text = joinFile(buf);
    edit.text = text;
    edit.onInput(text);
  };
  const carry = { v: "none" as Carry };
  for (const row of rows) {
    if (row.t === "hunk") {
      appendHunk(body, row.text, true, null, "", undefined);
      carry.v = "none";
      continue;
    }
    if (row.t === "more") {
      appendHunk(body, row.text, false, null, "", undefined);
      carry.v = "none";
      continue;
    }
    if (row.t === "gap") {
      appendGap(body);
      carry.v = "none";
      continue;
    }
    const slot = row.right;
    if (!slot) {
      appendPad(body);
      continue;
    }
    const lineIndex = slot.line.newNo ? slot.line.newNo - 1 : -1;
    const text = lineIndex >= 0 && lineIndex < buf.lines.length ? buf.lines[lineIndex] : slot.line.text;
    appendEditAfterRow(body, slot.line, slot.index, text, lineIndex, marks, family, ext, carry, (value) => {
      if (lineIndex < 0) return;
      buf.lines[lineIndex] = value;
      emit();
    });
  }
  return column;
}

function appendEditAfterRow(parent: HTMLElement, line: CodeLine, _index: number, text: string, lineIndex: number, _marks: Map<number, Array<[number, number]>>, family: Family, ext: string, carry: { v: Carry }, onChange: (value: string) => void) {
  const row = document.createElement("div");
  row.className = `code-row ${line.kind}`;
  const ln = document.createElement("span");
  ln.className = "ln";
  ln.textContent = line.newNo ? String(line.newNo) : "";
  const sig = document.createElement("span");
  sig.className = `sig ${line.kind}`;
  sig.textContent = line.kind === "add" ? "+" : "";
  const field = document.createElement("input");
  field.type = "text";
  field.className = "src line-edit";
  field.value = text;
  field.spellcheck = false;
  if (line.newNo) field.dataset.newno = String(line.newNo);
  if (lineIndex >= 0) field.dataset.line = String(lineIndex);
  field.addEventListener("input", () => onChange(field.value));
  const lexed = lexLine(family, ext, text, carry.v);
  carry.v = lexed.carry;
  row.append(ln, sig, field);
  parent.append(row);
}

function sideColumn(name: string, label: string, rows: Band[], marks: Map<number, Array<[number, number]>>, family: Family, ext: string, side: "old" | "new", hunkLabel: string, onHunk?: (index: number) => void, onJump?: (lineNo: number) => void) {
  const column = document.createElement("div");
  column.className = `code-side ${name}`;
  const cap = document.createElement("div");
  cap.className = "side-cap";
  cap.textContent = label;
  const body = document.createElement("div");
  body.className = "side-body";
  column.append(cap, body);
  const carry = { v: "none" as Carry };
  const targets = onJump ? afterTargets(rows) : null;
  for (let index = 0; index < rows.length; index += 1) {
    const row = rows[index];
    if (row.t === "hunk") {
      appendHunk(body, row.text, true, row.hunk, hunkLabel, onHunk);
      carry.v = "none";
      continue;
    }
    if (row.t === "more") {
      appendHunk(body, row.text, false, null, "", undefined);
      carry.v = "none";
      continue;
    }
    if (row.t === "gap") {
      appendGap(body);
      carry.v = "none";
      continue;
    }
    const slot = side === "old" ? row.left : row.right;
    const jumpTo = targets ? targets[index] : null;
    const go = onJump && jumpTo ? () => onJump(jumpTo) : undefined;
    if (!slot) {
      appendPad(body, go);
      continue;
    }
    appendCodeRow(body, slot.line, slot.index, marks, family, ext, carry, side, go);
  }
  return column;
}

function afterTargets(rows: Band[]) {
  const out: Array<number | null> = rows.map(() => null);
  let last = 0;
  for (let index = 0; index < rows.length; index += 1) {
    const row = rows[index];
    if (row.t !== "pair") continue;
    const no = row.right?.line.newNo ?? (row.left?.line.kind !== "del" ? row.left?.line.newNo ?? null : null);
    if (no) {
      out[index] = no;
      last = no;
      continue;
    }
    let next: number | null = null;
    for (let look = index + 1; look < rows.length; look += 1) {
      const later = rows[look];
      if (later.t !== "pair") continue;
      next = later.right?.line.newNo ?? (later.left?.line.kind !== "del" ? later.left?.line.newNo ?? null : null);
      if (next) break;
    }
    out[index] = next ?? (last > 0 ? last : 1);
  }
  return out;
}

function jumpEditLine(host: HTMLElement, lineNo: number) {
  const input = host.querySelector<HTMLInputElement>(`.line-edit[data-newno="${lineNo}"]`);
  if (input) {
    input.focus();
    input.scrollIntoView({ block: "center", inline: "nearest" });
    const at = input.value.length;
    input.setSelectionRange(at, at);
    return;
  }
  const field = host.querySelector<HTMLTextAreaElement>(".side-edit");
  if (!field || lineNo < 1) return;
  const text = field.value;
  let pos = 0;
  let line = 1;
  while (line < lineNo && pos < text.length) {
    const at = text.indexOf("\n", pos);
    if (at < 0) {
      pos = text.length;
      break;
    }
    pos = at + 1;
    line += 1;
  }
  field.focus();
  field.setSelectionRange(pos, pos);
  const style = getComputedStyle(field);
  const lineHeight = Number.parseFloat(style.lineHeight) || 20;
  const pad = Number.parseFloat(style.paddingTop) || 0;
  field.scrollTop = Math.max(0, pad + (lineNo - 1) * lineHeight - field.clientHeight / 3);
}

function bands(lines: CodeLine[], more: string) {
  const out: Band[] = [];
  let index = 0;
  while (index < lines.length) {
    const line = lines[index];
    if (line.kind === "gap") {
      out.push({ t: "gap" });
      index += 1;
      continue;
    }
    if (line.kind === "hunk") {
      out.push({ t: "hunk", text: line.text, hunk: line.hunk ?? null });
      index += 1;
      continue;
    }
    if (line.kind === "del" || line.kind === "add") {
      const dels: Slot[] = [];
      const adds: Slot[] = [];
      if (line.kind === "del") {
        while (index < lines.length && lines[index].kind === "del") {
          dels.push({ line: lines[index], index });
          index += 1;
        }
      }
      while (index < lines.length && lines[index].kind === "add") {
        adds.push({ line: lines[index], index });
        index += 1;
      }
      const count = Math.max(dels.length, adds.length);
      for (let slot = 0; slot < count; slot += 1) out.push({ t: "pair", left: dels[slot] ?? null, right: adds[slot] ?? null });
      continue;
    }
    const slot = { line, index };
    out.push({ t: "pair", left: slot, right: slot });
    index += 1;
  }
  if (more) out.push({ t: "more", text: more });
  return out;
}

function appendCodeRow(parent: HTMLElement, line: CodeLine, index: number, marks: Map<number, Array<[number, number]>>, family: Family, ext: string, carry: { v: Carry }, side: "old" | "new" | "one", onJump?: () => void) {
  const row = document.createElement("div");
  row.className = `code-row ${line.kind}`;
  const ln = document.createElement("span");
  ln.className = "ln";
  ln.textContent = shownNo(line, side);
  const sig = document.createElement("span");
  sig.className = `sig ${line.kind}`;
  sig.textContent = line.kind === "add" ? "+" : line.kind === "del" ? "-" : "";
  const src = document.createElement("span");
  src.className = "src";
  const lexed = lexLine(family, ext, line.text, carry.v);
  carry.v = lexed.carry;
  fillSource(src, line.text, lexed.toks, marks.get(index) ?? []);
  row.append(ln, sig, src);
  if (onJump) wireJump(row, onJump);
  parent.append(row);
}

function appendPad(parent: HTMLElement, onJump?: () => void) {
  const row = document.createElement("div");
  row.className = "code-row pad";
  for (const name of ["ln", "sig", "src"]) {
    const span = document.createElement("span");
    span.className = name;
    row.append(span);
  }
  if (onJump) wireJump(row, onJump);
  parent.append(row);
}

function wireJump(row: HTMLElement, onJump: () => void) {
  row.classList.add("is-jump");
  row.addEventListener("click", (event) => {
    if ((event.target as HTMLElement | null)?.closest("button")) return;
    event.preventDefault();
    onJump();
  });
}

function appendHunk(parent: HTMLElement, text: string, mark: boolean, hunk: number | null, hunkLabel: string, onHunk?: (index: number) => void) {
  const row = document.createElement("div");
  row.className = "code-row hunk";
  const label = document.createElement("span");
  label.textContent = mark ? (text ? `… ${text}` : "…") : text;
  row.append(label);
  if (onHunk && hunk != null && hunkLabel) {
    const drop = document.createElement("button");
    drop.type = "button";
    drop.className = "hunk-btn icon-only has-ico";
    drop.title = hunkLabel;
    drop.setAttribute("aria-label", hunkLabel);
    const mark = document.createElement("span");
    mark.className = "ico";
    mark.innerHTML = glyph("undo");
    drop.append(mark);
    drop.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      onHunk(hunk);
    });
    row.append(drop);
  }
  parent.append(row);
}

function appendGap(parent: HTMLElement) {
  const gap = document.createElement("div");
  gap.className = "code-gap";
  parent.append(gap);
}

function shownNo(line: CodeLine, side: "old" | "new" | "one") {
  const no = side === "old" ? line.oldNo : side === "new" ? line.newNo : line.kind === "del" ? line.oldNo : line.newNo;
  return no ? String(no) : "";
}

function linesFromText(text: string): CodeLine[] {
  const out: CodeLine[] = [];
  let oldNo = 1;
  let newNo = 1;
  for (const raw of text.split("\n")) {
    if (!raw) {
      out.push({ kind: "gap", text: "", oldNo: null, newNo: null });
      continue;
    }
    if (raw.startsWith("…")) {
      out.push({ kind: "hunk", text: raw.replace(/^\…\s?/, ""), oldNo: null, newNo: null });
      continue;
    }
    if (raw.startsWith("+")) {
      out.push({ kind: "add", text: raw.slice(1), oldNo: null, newNo: newNo });
      newNo += 1;
      continue;
    }
    if (raw.startsWith("-")) {
      out.push({ kind: "del", text: raw.slice(1), oldNo, newNo: null });
      oldNo += 1;
      continue;
    }
    const body = raw.startsWith(" ") ? raw.slice(1) : raw;
    out.push({ kind: "ctx", text: body, oldNo, newNo });
    oldNo += 1;
    newNo += 1;
  }
  while (out.length && out[out.length - 1].kind === "gap") out.pop();
  return out;
}

function fillSource(parent: HTMLElement, text: string, toks: Tok[], marks: Array<[number, number]>) {
  if (!text) return;
  if (!toks.length && !marks.length) {
    parent.textContent = text;
    return;
  }
  const cuts = new Set<number>([0, text.length]);
  for (const tok of toks) {
    cuts.add(clamp(tok.i, text.length));
    cuts.add(clamp(tok.j, text.length));
  }
  for (const [start, end] of marks) {
    if (end <= start) continue;
    cuts.add(clamp(start, text.length));
    cuts.add(clamp(end, text.length));
  }
  const points = [...cuts].sort((a, b) => a - b);
  for (let k = 0; k < points.length - 1; k += 1) {
    const start = points[k];
    const end = points[k + 1];
    if (end <= start) continue;
    const span = document.createElement("span");
    const tok = toks.find((item) => item.cls && item.i <= start && item.j >= end);
    const marked = marks.some(([markStart, markEnd]) => markStart <= start && markEnd >= end);
    const cls = [tok?.cls ?? "", marked ? "chg" : ""].filter(Boolean).join(" ");
    if (cls) span.className = cls;
    span.textContent = text.slice(start, end);
    parent.append(span);
  }
}

function clamp(value: number, max: number) {
  if (value < 0) return 0;
  if (value > max) return max;
  return value;
}

function wordMarks(lines: CodeLine[]) {
  const marks = new Map<number, Array<[number, number]>>();
  let index = 0;
  while (index < lines.length) {
    if (lines[index].kind !== "del") {
      index += 1;
      continue;
    }
    const delAt = index;
    while (index < lines.length && lines[index].kind === "del") index += 1;
    const addAt = index;
    while (index < lines.length && lines[index].kind === "add") index += 1;
    const dels = lines.slice(delAt, addAt);
    const adds = lines.slice(addAt, index);
    if (!dels.length || !adds.length || dels.length > 40 || adds.length > 40) continue;
    const pairs: Array<{ d: number; a: number; score: number }> = [];
    for (let d = 0; d < dels.length; d += 1) {
      for (let a = 0; a < adds.length; a += 1) {
        const score = similarity(dels[d].text, adds[a].text);
        if (score >= 0.5) pairs.push({ d, a, score });
      }
    }
    pairs.sort((left, right) => right.score - left.score);
    const usedDel = new Set<number>();
    const usedAdd = new Set<number>();
    for (const pair of pairs) {
      if (usedDel.has(pair.d) || usedAdd.has(pair.a)) continue;
      usedDel.add(pair.d);
      usedAdd.add(pair.a);
      const changed = changedRanges(dels[pair.d].text, adds[pair.a].text);
      if (changed.old.length) marks.set(delAt + pair.d, changed.old);
      if (changed.neu.length) marks.set(addAt + pair.a, changed.neu);
    }
  }
  return marks;
}

function similarity(left: string, right: string) {
  if (left === right) return 1;
  const a = pieces(left);
  const b = pieces(right);
  if (!a.length || !b.length) return 0;
  const bag = new Map<string, number>();
  for (const piece of a) bag.set(piece.t, (bag.get(piece.t) ?? 0) + 1);
  let hit = 0;
  for (const piece of b) {
    const count = bag.get(piece.t) ?? 0;
    if (count > 0) {
      hit += 1;
      bag.set(piece.t, count - 1);
    }
  }
  return (2 * hit) / (a.length + b.length);
}

function changedRanges(left: string, right: string) {
  const a = pieces(left);
  const b = pieces(right);
  if (!a.length && !b.length) return { old: [] as Array<[number, number]>, neu: [] as Array<[number, number]> };
  if (a.length * b.length > 40000) {
    return {
      old: a.length ? [[a[0].i, a[a.length - 1].j] as [number, number]] : [],
      neu: b.length ? [[b[0].i, b[b.length - 1].j] as [number, number]] : [],
    };
  }
  const n = a.length;
  const m = b.length;
  const dp = Array.from({ length: n + 1 }, () => new Uint16Array(m + 1));
  for (let i = n - 1; i >= 0; i -= 1) {
    for (let j = m - 1; j >= 0; j -= 1) {
      dp[i][j] = a[i].t === b[j].t ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }
  const keepA = new Set<number>();
  const keepB = new Set<number>();
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (a[i].t === b[j].t) {
      keepA.add(i);
      keepB.add(j);
      i += 1;
      j += 1;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) i += 1;
    else j += 1;
  }
  return { old: uncovered(a, keepA), neu: uncovered(b, keepB) };
}

function uncovered(parts: Array<{ i: number; j: number }>, keep: Set<number>) {
  const out: Array<[number, number]> = [];
  let start = -1;
  let end = -1;
  for (let index = 0; index < parts.length; index += 1) {
    if (keep.has(index)) {
      if (start >= 0) out.push([start, end]);
      start = -1;
    } else if (start < 0) {
      start = parts[index].i;
      end = parts[index].j;
    } else end = parts[index].j;
  }
  if (start >= 0) out.push([start, end]);
  return out;
}

function pieces(text: string) {
  const out: Array<{ i: number; j: number; t: string }> = [];
  let i = 0;
  while (i < text.length) {
    const ch = text[i];
    if (isSpace(ch)) {
      let j = i + 1;
      while (j < text.length && isSpace(text[j])) j += 1;
      out.push({ i, j, t: text.slice(i, j) });
      i = j;
      continue;
    }
    if (isIdentStart(ch)) {
      let j = i + 1;
      while (j < text.length && isIdentPart(text[j])) j += 1;
      out.push({ i, j, t: text.slice(i, j) });
      i = j;
      continue;
    }
    out.push({ i, j: i + 1, t: ch });
    i += 1;
  }
  return out;
}

function familyOf(path: string): Family {
  const ext = extension(path);
  if (["cs", "csx", "java", "js", "jsx", "mjs", "cjs", "ts", "tsx", "rs", "go", "kt", "kts", "c", "h", "cpp", "cc", "cxx", "hpp", "hh"].includes(ext)) return "c";
  if (["xml", "resx", "csproj", "vbproj", "fsproj", "config", "xaml", "html", "htm", "svg", "xhtml", "aspx", "ascx", "master", "edmx", "props", "targets", "nuspec"].includes(ext)) return "xml";
  if (ext === "json" || ext === "jsonc") return "json";
  if (ext === "sql") return "sql";
  if (ext === "vb") return "vb";
  if (ext === "css" || ext === "scss" || ext === "less") return "css";
  return "plain";
}

function extension(path: string) {
  const name = path.split(/[/\\]/).pop()?.toLowerCase() ?? "";
  const dot = name.lastIndexOf(".");
  return dot < 0 ? "" : name.slice(dot + 1);
}

function keywords(ext: string) {
  if (ext === "rs") return RUST;
  if (ext === "js" || ext === "jsx" || ext === "mjs" || ext === "cjs" || ext === "ts" || ext === "tsx") return JS;
  if (ext === "java" || ext === "kt" || ext === "kts") return JAVA;
  if (ext === "go") return GO;
  if (["c", "h", "cpp", "cc", "cxx", "hpp", "hh"].includes(ext)) return CPP;
  return CS;
}

function lexLine(family: Family, ext: string, line: string, carry: Carry): { toks: Tok[]; carry: Carry } {
  if (family === "xml") return lexXml(line, carry);
  if (family === "json") return { toks: lexJson(line), carry: "none" as Carry };
  if (family === "sql") return lexSql(line, carry);
  if (family === "vb") return lexVb(line);
  if (family === "css") return lexCss(line, carry);
  if (family === "plain") return { toks: [] as Tok[], carry: "none" as Carry };
  return lexC(line, carry, keywords(ext), ext === "cs" || ext === "csx" || ["c", "h", "cpp", "cc", "cxx", "hpp", "hh"].includes(ext));
}

function lexC(line: string, carry: Carry, keys: Set<string>, preprocessor: boolean): { toks: Tok[]; carry: Carry } {
  const toks: Tok[] = [];
  let i = 0;
  if (carry === "block" || carry === "verbatim" || carry === "raw") {
    const closed = closeCarry(line, carry);
    if (closed.cls) toks.push({ i: 0, j: closed.j, cls: closed.cls });
    if (!closed.done) return { toks, carry };
    i = closed.j;
    carry = "none";
  }
  while (i < line.length) {
    if (isSpace(line[i])) {
      i += 1;
      continue;
    }
    if (line.startsWith("//", i)) {
      toks.push({ i, j: line.length, cls: "tok cmt" });
      break;
    }
    if (line.startsWith("/*", i)) {
      const end = line.indexOf("*/", i + 2);
      if (end < 0) {
        toks.push({ i, j: line.length, cls: "tok cmt" });
        return { toks, carry: "block" };
      }
      toks.push({ i, j: end + 2, cls: "tok cmt" });
      i = end + 2;
      continue;
    }
    const stringAt = stringOpen(line, i);
    if (stringAt) {
      const read = readQuoted(line, stringAt.from, stringAt.mode);
      toks.push({ i, j: read.j, cls: "tok str" });
      if (!read.closed && (stringAt.mode === "verbatim" || stringAt.mode === "raw")) {
        return { toks, carry: stringAt.mode };
      }
      i = read.j;
      continue;
    }
    if (preprocessor && line[i] === "#" && onlySpace(line, i)) {
      toks.push({ i, j: line.length, cls: "tok pre" });
      break;
    }
    if (isDigit(line[i])) {
      const j = readNumber(line, i);
      toks.push({ i, j, cls: "tok num" });
      i = j;
      continue;
    }
    if (line[i] === "@" && isIdentStart(line[i + 1] || "")) {
      let j = i + 2;
      while (j < line.length && isIdentPart(line[j])) j += 1;
      i = j;
      continue;
    }
    if (isIdentStart(line[i])) {
      const start = i;
      i += 1;
      while (i < line.length && isIdentPart(line[i])) i += 1;
      const word = line.slice(start, i);
      const cls = identClass(word, keys);
      if (cls) toks.push({ i: start, j: i, cls });
      continue;
    }
    if (line[i] === "'" && isCharLiteral(line, i)) {
      const j = line[i + 1] === "\\" ? Math.min(line.length, i + 4) : i + 3;
      toks.push({ i, j, cls: "tok str" });
      i = j;
      continue;
    }
    i += 1;
  }
  return { toks, carry: "none" as Carry };
}

function closeCarry(line: string, carry: Carry) {
  if (carry === "block") {
    const end = line.indexOf("*/");
    if (end < 0) return { j: line.length, cls: "tok cmt", done: false };
    return { j: end + 2, cls: "tok cmt", done: true };
  }
  if (carry === "raw") {
    const end = line.indexOf('"""');
    if (end < 0) return { j: line.length, cls: "tok str", done: false };
    return { j: end + 3, cls: "tok str", done: true };
  }
  const end = findVerbatimEnd(line, 0);
  if (end < 0) return { j: line.length, cls: "tok str", done: false };
  return { j: end, cls: "tok str", done: true };
}

function stringOpen(line: string, i: number): { from: number; mode: "string" | "verbatim" | "raw" } | null {
  if (line.startsWith('"""', i)) return { from: i, mode: "raw" };
  if ((line.startsWith('$@"') || line.startsWith('@$"')) && line[i + 2] === '"') return { from: i + 2, mode: "verbatim" };
  if (line.startsWith('@"', i)) return { from: i + 1, mode: "verbatim" };
  if (line.startsWith('$"', i)) return { from: i + 1, mode: "string" };
  if (line[i] === '"') return { from: i, mode: "string" };
  return null;
}

function readQuoted(line: string, i: number, mode: "string" | "verbatim" | "raw") {
  if (mode === "raw") {
    const end = line.indexOf('"""', i + 3);
    return end < 0 ? { j: line.length, closed: false } : { j: end + 3, closed: true };
  }
  if (mode === "verbatim") {
    const end = findVerbatimEnd(line, i + 1);
    return end < 0 ? { j: line.length, closed: false } : { j: end, closed: true };
  }
  let j = i + 1;
  while (j < line.length) {
    if (line[j] === "\\") {
      j += 2;
      continue;
    }
    if (line[j] === '"') return { j: j + 1, closed: true };
    j += 1;
  }
  return { j: line.length, closed: false };
}

function findVerbatimEnd(line: string, i: number) {
  let j = i;
  while (j < line.length) {
    if (line[j] === '"') {
      if (line[j + 1] === '"') {
        j += 2;
        continue;
      }
      return j + 1;
    }
    j += 1;
  }
  return -1;
}

function isCharLiteral(line: string, i: number) {
  if (line[i + 1] === "\\" && line[i + 3] === "'") return true;
  return Boolean(line[i + 1] && line[i + 1] !== "'" && line[i + 2] === "'");
}

function readNumber(line: string, i: number) {
  let j = i;
  if (line[j] === "0" && (line[j + 1] === "x" || line[j + 1] === "X")) {
    j += 2;
    while (j < line.length && /[0-9a-fA-F_]/.test(line[j])) j += 1;
    return j;
  }
  while (j < line.length && /[0-9_]/.test(line[j])) j += 1;
  if (line[j] === "." && isDigit(line[j + 1] || "")) {
    j += 1;
    while (j < line.length && /[0-9_]/.test(line[j])) j += 1;
  }
  if (j < line.length && /[fFdDmMuUlL]/.test(line[j])) j += 1;
  return Math.max(j, i + 1);
}

function identClass(word: string, keys: Set<string>) {
  if (keys.has(word)) return "tok kw";
  if (/^[A-Z][\p{L}\p{N}]*$/u.test(word) && /[\p{Ll}]/u.test(word)) return "tok typ";
  return "";
}

function lexXml(line: string, carry: Carry): { toks: Tok[]; carry: Carry } {
  const toks: Tok[] = [];
  let i = 0;
  if (carry === "xml-comment") {
    const end = line.indexOf("-->");
    if (end < 0) {
      toks.push({ i: 0, j: line.length, cls: "tok cmt" });
      return { toks, carry };
    }
    toks.push({ i: 0, j: end + 3, cls: "tok cmt" });
    i = end + 3;
  }
  while (i < line.length) {
    if (line.startsWith("<!--", i)) {
      const end = line.indexOf("-->", i + 4);
      if (end < 0) {
        toks.push({ i, j: line.length, cls: "tok cmt" });
        return { toks, carry: "xml-comment" };
      }
      toks.push({ i, j: end + 3, cls: "tok cmt" });
      i = end + 3;
      continue;
    }
    if (line[i] !== "<") {
      i += 1;
      continue;
    }
    toks.push({ i, j: i + 1, cls: "tok pun" });
    i += 1;
    while (i < line.length && /[/?!]/.test(line[i])) {
      toks.push({ i, j: i + 1, cls: "tok pun" });
      i += 1;
    }
    const name = i;
    while (i < line.length && /[^\s>/]/.test(line[i])) i += 1;
    if (i > name) toks.push({ i: name, j: i, cls: "tok tag" });
    while (i < line.length && line[i] !== ">") {
      if (line[i] === '"' || line[i] === "'") {
        const quote = line[i];
        const end = line.indexOf(quote, i + 1);
        const j = end < 0 ? line.length : end + 1;
        toks.push({ i, j, cls: "tok str" });
        i = j;
        continue;
      }
      if (isIdentStart(line[i])) {
        const start = i;
        i += 1;
        while (i < line.length && /[\p{L}\p{N}_:.\-]/u.test(line[i])) i += 1;
        toks.push({ i: start, j: i, cls: "tok attr" });
        continue;
      }
      i += 1;
    }
    if (line[i] === ">") {
      toks.push({ i, j: i + 1, cls: "tok pun" });
      i += 1;
    }
  }
  return { toks, carry: "none" as Carry };
}

function lexJson(line: string) {
  const toks: Tok[] = [];
  let i = 0;
  while (i < line.length) {
    if (line[i] === '"') {
      const read = readQuoted(line, i, "string");
      let k = read.j;
      while (k < line.length && isSpace(line[k])) k += 1;
      toks.push({ i, j: read.j, cls: line[k] === ":" ? "tok attr" : "tok str" });
      i = read.j;
      continue;
    }
    if (isDigit(line[i]) || (line[i] === "-" && isDigit(line[i + 1] || ""))) {
      const j = readNumber(line, line[i] === "-" ? i + 1 : i);
      toks.push({ i, j, cls: "tok num" });
      i = j;
      continue;
    }
    if (/[a-z]/i.test(line[i])) {
      const start = i;
      i += 1;
      while (i < line.length && /[a-z]/i.test(line[i])) i += 1;
      const word = line.slice(start, i);
      if (word === "true" || word === "false" || word === "null") toks.push({ i: start, j: i, cls: "tok kw" });
      continue;
    }
    i += 1;
  }
  return toks;
}

function lexSql(line: string, carry: Carry): { toks: Tok[]; carry: Carry } {
  const toks: Tok[] = [];
  let i = 0;
  if (carry === "block") {
    const end = line.indexOf("*/");
    if (end < 0) {
      toks.push({ i: 0, j: line.length, cls: "tok cmt" });
      return { toks, carry };
    }
    toks.push({ i: 0, j: end + 2, cls: "tok cmt" });
    i = end + 2;
  }
  while (i < line.length) {
    if (isSpace(line[i])) {
      i += 1;
      continue;
    }
    if (line.startsWith("--", i)) {
      toks.push({ i, j: line.length, cls: "tok cmt" });
      break;
    }
    if (line.startsWith("/*", i)) {
      const end = line.indexOf("*/", i + 2);
      if (end < 0) {
        toks.push({ i, j: line.length, cls: "tok cmt" });
        return { toks, carry: "block" };
      }
      toks.push({ i, j: end + 2, cls: "tok cmt" });
      i = end + 2;
      continue;
    }
    if (line[i] === "'") {
      let j = i + 1;
      while (j < line.length) {
        if (line[j] === "'" && line[j + 1] === "'") {
          j += 2;
          continue;
        }
        if (line[j] === "'") {
          j += 1;
          break;
        }
        j += 1;
      }
      toks.push({ i, j, cls: "tok str" });
      i = j;
      continue;
    }
    if (isDigit(line[i])) {
      const j = readNumber(line, i);
      toks.push({ i, j, cls: "tok num" });
      i = j;
      continue;
    }
    if (isIdentStart(line[i])) {
      const start = i;
      i += 1;
      while (i < line.length && isIdentPart(line[i])) i += 1;
      const word = line.slice(start, i);
      if (SQL.has(word.toLowerCase())) toks.push({ i: start, j: i, cls: "tok kw" });
      continue;
    }
    i += 1;
  }
  return { toks, carry: "none" as Carry };
}

function lexVb(line: string) {
  const toks: Tok[] = [];
  let i = 0;
  while (i < line.length) {
    if (isSpace(line[i])) {
      i += 1;
      continue;
    }
    if (line[i] === "'") {
      toks.push({ i, j: line.length, cls: "tok cmt" });
      break;
    }
    if (line[i] === '"') {
      let j = i + 1;
      while (j < line.length) {
        if (line[j] === '"' && line[j + 1] === '"') {
          j += 2;
          continue;
        }
        if (line[j] === '"') {
          j += 1;
          break;
        }
        j += 1;
      }
      toks.push({ i, j, cls: "tok str" });
      i = j;
      continue;
    }
    if (isDigit(line[i])) {
      const j = readNumber(line, i);
      toks.push({ i, j, cls: "tok num" });
      i = j;
      continue;
    }
    if (isIdentStart(line[i])) {
      const start = i;
      i += 1;
      while (i < line.length && isIdentPart(line[i])) i += 1;
      const word = line.slice(start, i);
      if (VB.has(word.toLowerCase()) || /^[A-Z][\p{L}\p{N}]*$/u.test(word) && /[\p{Ll}]/u.test(word)) {
        toks.push({ i: start, j: i, cls: VB.has(word.toLowerCase()) ? "tok kw" : "tok typ" });
      }
      continue;
    }
    i += 1;
  }
  return { toks, carry: "none" as Carry };
}

function lexCss(line: string, carry: Carry): { toks: Tok[]; carry: Carry } {
  const toks: Tok[] = [];
  let i = 0;
  if (carry === "block") {
    const end = line.indexOf("*/");
    if (end < 0) {
      toks.push({ i: 0, j: line.length, cls: "tok cmt" });
      return { toks, carry };
    }
    toks.push({ i: 0, j: end + 2, cls: "tok cmt" });
    i = end + 2;
  }
  while (i < line.length) {
    if (line.startsWith("/*", i)) {
      const end = line.indexOf("*/", i + 2);
      if (end < 0) {
        toks.push({ i, j: line.length, cls: "tok cmt" });
        return { toks, carry: "block" };
      }
      toks.push({ i, j: end + 2, cls: "tok cmt" });
      i = end + 2;
      continue;
    }
    if (line[i] === '"' || line[i] === "'") {
      const quote = line[i];
      const end = line.indexOf(quote, i + 1);
      const j = end < 0 ? line.length : end + 1;
      toks.push({ i, j, cls: "tok str" });
      i = j;
      continue;
    }
    if (isDigit(line[i]) || (line[i] === "#" && isHex(line[i + 1] || ""))) {
      const start = i;
      i += line[i] === "#" ? 1 : 0;
      const j = line[start] === "#" ? readHex(line, i) : readNumber(line, i);
      toks.push({ i: start, j, cls: "tok num" });
      i = j;
      continue;
    }
    if (isIdentStart(line[i]) || line[i] === "-") {
      const start = i;
      i += 1;
      while (i < line.length && (isIdentPart(line[i]) || line[i] === "-")) i += 1;
      let k = i;
      while (k < line.length && isSpace(line[k])) k += 1;
      if (line[k] === ":") toks.push({ i: start, j: i, cls: "tok attr" });
      continue;
    }
    i += 1;
  }
  return { toks, carry: "none" as Carry };
}

function readHex(line: string, i: number) {
  let j = i;
  while (j < line.length && isHex(line[j])) j += 1;
  return j;
}

function onlySpace(line: string, until: number) {
  for (let i = 0; i < until; i += 1) if (!isSpace(line[i])) return false;
  return true;
}

function isSpace(ch: string) {
  return ch === " " || ch === "\t";
}

function isDigit(ch: string) {
  return ch >= "0" && ch <= "9";
}

function isHex(ch: string) {
  return isDigit(ch) || (ch >= "a" && ch <= "f") || (ch >= "A" && ch <= "F");
}

function isIdentStart(ch: string) {
  return Boolean(ch) && /[\p{L}_]/u.test(ch);
}

function isIdentPart(ch: string) {
  return Boolean(ch) && /[\p{L}\p{N}_]/u.test(ch);
}
