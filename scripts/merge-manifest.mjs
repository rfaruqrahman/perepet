import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";

const dir = process.argv[2] || "dist-release";
const repo = process.argv[3] || "rfaruqrahman/perepet";
const pkg = JSON.parse(fs.readFileSync(path.resolve("package.json"), "utf8"));
const version = (process.argv[4] || pkg.version || "0.2.0").replace(/^v/, "");

function sha256File(filePath) {
  return crypto.createHash("sha256").update(fs.readFileSync(filePath)).digest("hex");
}

const winExe = path.join(dir, "perepet.exe");
const macBin = path.join(dir, "perepet-macos-universal");

if (!fs.existsSync(winExe)) {
  throw new Error(`Missing Windows binary: ${winExe}`);
}

const manifest = {
  version,
  download_url: `https://github.com/${repo}/releases/download/v${version}/perepet.exe`,
  sha256: sha256File(winExe),
  notes: `Perepet v${version} (Windows + macOS Universal)`,
};

if (fs.existsSync(macBin)) {
  manifest.macos_download_url = `https://github.com/${repo}/releases/download/v${version}/perepet-macos-universal`;
  manifest.macos_sha256 = sha256File(macBin);
}

const outPath = path.join(dir, "latest.json");
fs.writeFileSync(outPath, JSON.stringify(manifest, null, 2) + "\n", "utf8");
console.log("Generated unified latest.json:");
console.log(JSON.stringify(manifest, null, 2));
