import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, "..");
const RELEASE_DIR = path.join(ROOT, "release");
const EXE_SRC = path.join(ROOT, "src-tauri", "target", "release", "perepet.exe");
const REPO = "rfaruqrahman/perepet";

const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, "package.json"), "utf8"));
const version = pkg.version || "0.1.0";

// Optional release notes: `npm run release -- --notes "Added new pet!"`
let notes = `Perepet v${version}`;
const notesIdx = process.argv.indexOf("--notes");
if (notesIdx >= 0 && process.argv[notesIdx + 1]) {
  notes = process.argv[notesIdx + 1];
}

// 1. Build both perepet.exe and the lightweight NSIS installer
execFileSync(process.execPath, [path.join(__dirname, "build-installer.mjs")], {
  stdio: "inherit",
});

// 2. Copy portable perepet.exe into release/ alongside the installer
const exeDest = path.join(RELEASE_DIR, "perepet.exe");
fs.copyFileSync(EXE_SRC, exeDest);

// 3. Compute SHA-256 checksum for 1-Click Auto-Update verification
const exeBytes = fs.readFileSync(exeDest);
const sha256 = crypto.createHash("sha256").update(exeBytes).digest("hex");

// 4. Write latest.json manifest for GitHub Releases
const manifest = {
  version,
  download_url: `https://github.com/${REPO}/releases/download/v${version}/perepet.exe`,
  sha256,
  notes,
};
const manifestPath = path.join(RELEASE_DIR, "latest.json");
fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + "\n", "utf8");

const setupPath = path.join(RELEASE_DIR, `Perepet-Setup-${version}-x64.exe`);
console.log("\n=== GitHub Release Assets Ready ===");
console.log(`Tag       : v${version}`);
console.log(`Binary    : ${exeDest} (${(exeBytes.length / 1024).toFixed(1)} KB)`);
console.log(`Installer : ${setupPath} (${(fs.statSync(setupPath).size / 1024).toFixed(1)} KB)`);
console.log(`Manifest  : ${manifestPath}`);
console.log(`SHA-256   : ${sha256}`);
console.log("\nUpload all 3 files in release/ to:");
console.log(`  https://github.com/${REPO}/releases/new?tag=v${version}`);
