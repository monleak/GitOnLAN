import { invoke } from "@tauri-apps/api/core";

export interface CmdError {
  key?: string | null;
  args?: string[];
  detail?: string | null;
}

export interface Snapshot {
  strings: Record<string, string>;
  language: string;
  authors: string[];
  author: string;
  projectPath: string;
  projectName: string;
  recent: string[];
  missing: boolean;
  gitPresent: boolean;
  bound: boolean;
  shares: string[];
  repo: Repo;
  files: WorkFile[];
  rows: ShareRow[];
  incoming: number | null;
  outgoing: number | null;
  incomingAuthor: string;
  watchWhen: string;
  reachedAny: boolean;
  probed: boolean;
  outcomes: Outcome[];
  ignore: string[];
  ignorePresent: string[];
  pendingAttach: boolean;
  attachShare: string;
  attachBackup: string;
  version: string;
}

export interface Repo {
  hasCommit: boolean;
  branch: string;
  missingMain: boolean;
  detached: boolean;
  foreign: boolean;
  conflict: string;
  conflictCount: number;
}

export interface WorkFile {
  path: string;
  status: string;
}

export interface ShareRow {
  url: string;
  host: string;
  reachable: boolean;
  presence: string;
  relation: string;
  olderThan: string;
  lockMachine: string;
  lockUser: string;
  lockStarted: string;
  summary: string;
  author: string;
  when: string;
  oid: string;
}

export interface Outcome {
  url: string;
  host: string;
  kind: string;
  machine: string;
  detail: string;
}

export interface OpenResult {
  kind: string;
  root: string;
}

export interface SendResult {
  branch: string;
  pushed: boolean;
  committed: boolean;
  needPull: boolean;
  outcomes: Outcome[];
}

export interface PushResult {
  needPull: boolean;
  outcomes: Outcome[];
}

export interface PullResult {
  paused: boolean;
  needPull: boolean;
  outcomes: Outcome[];
}

export interface HistoryRow {
  oid: string;
  subject: string;
  title: string;
  author: string;
  when: string;
  shares: string;
  message: string;
  branches: string[];
  merge: boolean;
  meta: string;
  detail: string;
}

export interface DiffLine {
  kind: string;
  text: string;
  oldNo: number | null;
  newNo: number | null;
  hunk?: number | null;
}

export interface WorkText {
  binary: boolean;
  text: string;
}

export interface DiffView {
  binary: boolean;
  text: string;
  hidden: number;
  lines: DiffLine[];
  missing: string;
}

export interface BranchInfo {
  name: string;
  current: boolean;
}

export interface CommitLine {
  subject: string;
  author: string;
  when: string;
}

export interface PreviewFile {
  path: string;
  status: string;
  willConflict: boolean;
  dirty: boolean;
  moveAside: boolean;
  committed: boolean;
}

export interface PullSource {
  url: string;
  host: string;
  suggested: boolean;
  summary: string;
  author: string;
  when: string;
}

export interface Preview {
  share: string;
  host: string;
  oid: string;
  commits: CommitLine[];
  files: PreviewFile[];
  unpushed: number;
  dirty: boolean;
}

export interface AttachFile {
  path: string;
  group: string;
  take: boolean;
  binary: boolean;
}

export interface AttachSession {
  share: string;
  host: string;
  backup: string;
  resumed: boolean;
  files: AttachFile[];
}

export interface OverwritePlan {
  share: string;
  host: string;
  oid: string;
  commits: CommitLine[];
}

export interface LockStatus {
  held: boolean;
  signal: string;
  seconds: number;
  machine: string;
  user: string;
  started: string;
}

export interface ConflictFile {
  path: string;
  binary: boolean;
  group: string | null;
  stage2: boolean;
  stage3: boolean;
}

export interface Choice {
  path: string;
  side: string;
}

export const snapshot = () => invoke<Snapshot>("snapshot");
export const checkAppUpdate = () => invoke<boolean>("check_app_update");
export const openAppRelease = () => invoke<void>("open_app_release");
export const setLanguage = (code: string) => invoke<Record<string, string>>("set_language", { code });
export const setAuthor = (name: string) => invoke<void>("set_author", { name });
export const removeAuthor = (name: string) => invoke<void>("remove_author", { name });
export const pickFolder = () => invoke<string>("pick_folder");
export const pickShare = (title: string) => invoke<string>("pick_share", { title });
export const openProject = (path: string) => invoke<OpenResult>("open_project", { path });
export const renameMain = () => invoke<void>("rename_main");
export const workDiff = (path: string, status: string) => invoke<DiffView>("work_diff", { path, status });
export interface ProjectNode {
  name: string;
  path: string;
  directory: boolean;
  ignored: boolean;
  ownRule: boolean;
  protected: boolean;
}

export interface ProjectLookup {
  nodes: ProjectNode[];
  truncated: boolean;
}

export const projectChildren = (path: string) => invoke<ProjectNode[]>("project_children", { path });
export const projectSearch = (query: string) => invoke<ProjectLookup>("project_search", { query });
export const ignoredRules = () => invoke<ProjectNode[]>("ignored_rules");
export const stopSending = (path: string) => invoke<void>("stop_sending", { path });
export const sendPathAgain = (path: string) => invoke<void>("send_path_again", { path });
export const stopPaths = (paths: string[]) => invoke<void>("stop_paths", { paths });
export const restorePaths = (paths: string[]) => invoke<void>("restore_paths", { paths });
export const discardFile = (path: string) => invoke<void>("discard_file", { path });
export const discardHunk = (path: string, hunk: number) => invoke<void>("discard_hunk", { path, hunk });
export const discardAll = () => invoke<void>("discard_all");
export const readWorkFile = (path: string) => invoke<WorkText>("read_work_file", { path });
export const writeWorkFile = (path: string, text: string) => invoke<void>("write_work_file", { path, text });
export const sendCommit = (kind: string, summary: string, part: string, changed: string, reason: string) =>
  invoke<SendResult>("send_commit", { kind, summary, part, changed, reason });
export const pushShares = (urls: string[]) => invoke<PushResult>("push_shares", { urls });
export const shareHistory = (url: string) => invoke<HistoryRow[]>("share_history", { url });
export const loadHistory = () => invoke<HistoryRow[]>("load_history");
export const historyFiles = (oid: string) => invoke<WorkFile[]>("history_files", { oid });
export const historyDiff = (oid: string, path: string, status: string) => invoke<DiffView>("history_diff", { oid, path, status });
export const revertCommit = (oid: string) => invoke<string>("revert_commit", { oid });
export const probe = () => invoke<Snapshot>("probe");
export const addShare = (url: string) => invoke<boolean>("add_share", { url });
export const removeShare = (url: string) => invoke<void>("remove_share", { url });
export const previewPull = (share: string) => invoke<Preview | null>("preview_pull", { share });
export const pullSources = () => invoke<PullSource[]>("pull_sources");
export const pullDiff = (path: string) => invoke<DiffView>("pull_diff", { path });
export const applyPull = () => invoke<PullResult>("apply_pull");
export const prepareAttach = (share: string) => invoke<AttachSession>("prepare_attach", { share });
export const attachDiff = (path: string) => invoke<DiffView>("attach_diff", { path });
export const resumeAttach = () => invoke<AttachSession | null>("resume_attach");
export const setAttach = (paths: string[], take: boolean) => invoke<AttachSession>("set_attach", { paths, take });
export const adoptAttach = () => invoke<boolean>("adopt_attach");
export const finishAttach = () => invoke<void>("finish_attach");
export const applyAttach = () => invoke<void>("apply_attach");
export const cancelAttach = () => invoke<void>("cancel_attach");
export const cancelWork = () => invoke<void>("cancel_work");
export const seedShare = (share: string) => invoke<Outcome[]>("seed_share", { share });
export const updateOlder = () => invoke<PushResult>("update_older");
export const planOverwrite = (share: string) => invoke<OverwritePlan>("plan_overwrite", { share });
export const runOverwrite = () => invoke<void>("run_overwrite");
export const loadBranches = () => invoke<BranchInfo[]>("load_branches");
export const createBranch = (name: string) => invoke<void>("create_branch", { name });
export const switchBranch = (name: string) => invoke<void>("switch_branch", { name });
export const mergeBranch = (name: string) => invoke<void>("merge_branch", { name });
export const gateReply = (reply: { id: number; lock?: string; cancel?: boolean; choices?: Choice[] }) =>
  invoke<boolean>("gate_reply", { reply });
export const lockWatch = (share: string) => invoke<LockStatus>("lock_watch", { share });
export const breakLock = (share: string) => invoke<void>("break_lock", { share });
export const createFirst = (patterns: string[]) => invoke<Outcome[]>("create_first", { patterns });
export const conflictFiles = () => invoke<ConflictFile[]>("conflict_files");
export const conflictDiff = (path: string, kind: string) => invoke<DiffView>("conflict_diff", { path, kind });
export const resolveConflict = (kind: string, choices: Choice[]) => invoke<void>("resolve_conflict", { kind, choices });
