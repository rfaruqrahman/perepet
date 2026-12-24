import fs from "node:fs";
import path from "node:path";
import { execFileSync, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, "..");
const CARGO_TOML = path.join(ROOT, "src-tauri", "Cargo.toml");
const EXE_PATH = path.join(ROOT, "src-tauri", "target", "release", "perepet.exe");
const ICON_PATH = path.join(ROOT, "src-tauri", "icons", "icon.ico");
const NSI_PATH = path.join(ROOT, "installer", "perepet.nsi");
const RELEASE_DIR = path.join(ROOT, "release");

function readVersion() {
  const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, "package.json"), "utf8"));
  return pkg.version || "0.1.0";
}

function findMakeNsis() {
  const candidates = [];

  // Check PATH first
  const which = spawnSync("where", ["makensis.exe"], { encoding: "utf8" });
  if (which.status === 0 && which.stdout.trim()) {
    candidates.push(which.stdout.trim().split(/\r?\n/)[0]);
  }

  // Standard NSIS locations
  candidates.push("C:\\Program Files (x86)\\NSIS\\makensis.exe");
  candidates.push("C:\\Program Files\\NSIS\\makensis.exe");

  // Tauri cached NSIS installation under %LOCALAPPDATA%\tauri\NSIS*
  const localAppData = process.env.LOCALAPPDATA;
  if (localAppData) {
    const tauriDir = path.join(localAppData, "tauri");
    if (fs.existsSync(tauriDir)) {
      for (const entry of fs.readdirSync(tauriDir)) {
        if (entry.toLowerCase().startsWith("nsis")) {
          candidates.push(path.join(tauriDir, entry, "makensis.exe"));
        }
      }
    }
  }

  return candidates.find((p) => p && fs.existsSync(p)) || null;
}

const version = readVersion();
const outFile = path.join(RELEASE_DIR, `Perepet-Setup-${version}-x64.exe`);

console.log(`=== Building Perepet v${version} Release Binary ===`);
const env = { ...process.env };
const cargoBin = path.join(process.env.USERPROFILE || "", ".cargo", "bin");
if (fs.existsSync(cargoBin)) {
  env.PATH = `${cargoBin};${env.PATH || ""}`;
}

execFileSync("cargo", ["build", "--release", "--manifest-path", CARGO_TOML], {
  stdio: "inherit",
  env,
});

const makensis = findMakeNsis();
if (!makensis) {
  console.error("makensis.exe not found. Please install NSIS (https://nsis.sourceforge.io/).");
  process.exit(1);
}

fs.mkdirSync(RELEASE_DIR, { recursive: true });
console.log(`\n=== Packaging Lightweight NSIS Installer (${makensis}) ===`);
execFileSync(
  makensis,
  [
    `/DAPP_VERSION=${version}`,
    `/DEXE_SOURCE=${EXE_PATH}`,
    `/DICON_SOURCE=${ICON_PATH}`,
    `/DOUT_FILE=${outFile}`,
    NSI_PATH,
  ],
  { stdio: "inherit" }
);

const exeKB = (fs.statSync(EXE_PATH).size / 1024).toFixed(1);
const setupKB = (fs.statSync(outFile).size / 1024).toFixed(1);
console.log(`\n=== SUCCESS ===`);
console.log(`Portable EXE : ${EXE_PATH} (${exeKB} KB)`);
console.log(`Installer    : ${outFile} (${setupKB} KB)`);
