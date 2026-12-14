import consoleIcon from "./fileicons/console.svg?raw";
import csharp from "./fileicons/csharp.svg?raw";
import css from "./fileicons/css.svg?raw";
import database from "./fileicons/database.svg?raw";
import dll from "./fileicons/dll.svg?raw";
import document from "./fileicons/document.svg?raw";
import exe from "./fileicons/exe.svg?raw";
import file from "./fileicons/file.svg?raw";
import folderOpen from "./fileicons/folder-open.svg?raw";
import folder from "./fileicons/folder.svg?raw";
import font from "./fileicons/font.svg?raw";
import git from "./fileicons/git.svg?raw";
import html from "./fileicons/html.svg?raw";
import image from "./fileicons/image.svg?raw";
import javascript from "./fileicons/javascript.svg?raw";
import json from "./fileicons/json.svg?raw";
import license from "./fileicons/license.svg?raw";
import markdown from "./fileicons/markdown.svg?raw";
import pdf from "./fileicons/pdf.svg?raw";
import powershell from "./fileicons/powershell.svg?raw";
import python from "./fileicons/python.svg?raw";
import rust from "./fileicons/rust.svg?raw";
import settings from "./fileicons/settings.svg?raw";
import svg from "./fileicons/svg.svg?raw";
import typescript from "./fileicons/typescript.svg?raw";
import visualstudio from "./fileicons/visualstudio.svg?raw";
import xml from "./fileicons/xml.svg?raw";
import yaml from "./fileicons/yaml.svg?raw";
import zip from "./fileicons/zip.svg?raw";

const icons: Record<string, string> = {
  console: mark(consoleIcon),
  csharp: mark(csharp),
  css: mark(css),
  database: mark(database),
  dll: mark(dll),
  document: mark(document),
  exe: mark(exe),
  file: mark(file),
  "folder-open": mark(folderOpen),
  folder: mark(folder),
  font: mark(font),
  git: mark(git),
  html: mark(html),
  image: mark(image),
  javascript: mark(javascript),
  json: mark(json),
  license: mark(license),
  markdown: mark(markdown),
  pdf: mark(pdf),
  powershell: mark(powershell),
  python: mark(python),
  rust: mark(rust),
  settings: mark(settings),
  svg: mark(svg),
  typescript: mark(typescript),
  visualstudio: mark(visualstudio),
  xml: mark(xml),
  yaml: mark(yaml),
  zip: mark(zip),
};

const byExt: Record<string, string> = {
  cs: "csharp",
  csx: "csharp",
  csproj: "visualstudio",
  vbproj: "visualstudio",
  fsproj: "visualstudio",
  sln: "visualstudio",
  slnx: "visualstudio",
  suo: "visualstudio",
  resx: "xml",
  xml: "xml",
  config: "xml",
  xaml: "xml",
  axaml: "xml",
  props: "xml",
  targets: "xml",
  xsd: "xml",
  json: "json",
  jsonc: "json",
  html: "html",
  htm: "html",
  cshtml: "html",
  razor: "html",
  css: "css",
  scss: "css",
  less: "css",
  js: "javascript",
  mjs: "javascript",
  cjs: "javascript",
  jsx: "javascript",
  ts: "typescript",
  tsx: "typescript",
  mts: "typescript",
  cts: "typescript",
  png: "image",
  jpg: "image",
  jpeg: "image",
  gif: "image",
  ico: "image",
  bmp: "image",
  webp: "image",
  svg: "svg",
  md: "markdown",
  markdown: "markdown",
  yml: "yaml",
  yaml: "yaml",
  sql: "database",
  rs: "rust",
  pdf: "pdf",
  zip: "zip",
  "7z": "zip",
  rar: "zip",
  gz: "zip",
  tar: "zip",
  ttf: "font",
  otf: "font",
  woff: "font",
  woff2: "font",
  dll: "dll",
  exe: "exe",
  ps1: "powershell",
  psm1: "powershell",
  psd1: "powershell",
  py: "python",
  bat: "console",
  cmd: "console",
  sh: "console",
  bash: "console",
  txt: "document",
  log: "document",
  ini: "settings",
  cfg: "settings",
  toml: "settings",
};

const byName: Record<string, string> = {
  ".gitignore": "git",
  ".gitattributes": "git",
  ".gitmodules": "git",
  ".gitkeep": "git",
  ".editorconfig": "settings",
  license: "license",
  "license.md": "license",
  "license.txt": "license",
  copying: "license",
  "copying.md": "license",
};

function mark(raw: string) {
  return raw.replace("<svg ", '<svg aria-hidden="true" focusable="false" ');
}

export function fileMark(path: string, kind: "file" | "dir" | "dir-open") {
  if (kind !== "file") return icons[kind === "dir-open" ? "folder-open" : "folder"];
  const base = path.split(/[/\\]/).pop()?.toLowerCase() || "";
  const named = byName[base];
  if (named) return icons[named];
  const dot = base.lastIndexOf(".");
  const ext = dot > 0 ? base.slice(dot + 1) : "";
  return icons[byExt[ext] || "file"];
}
