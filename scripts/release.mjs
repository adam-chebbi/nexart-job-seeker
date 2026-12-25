// Usage: pnpm release 0.2.0
// Sets the version in package.json, src-tauri/tauri.conf.json and
// src-tauri/Cargo.toml, commits, tags v<version> and pushes. The Release
// workflow then builds the Windows installer and installed apps update.
import { execSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";

const v = process.argv[2];
if (!/^\d+\.\d+\.\d+$/.test(v ?? "")) {
  console.error("Usage: pnpm release <major.minor.patch>");
  process.exit(1);
}
const sh = (c) => execSync(c, { stdio: "inherit" });
if (execSync("git status --porcelain").toString().trim()) {
  console.error("Commit or stash your changes first.");
  process.exit(1);
}
const json = (p, f) => {
  const o = JSON.parse(readFileSync(p, "utf8"));
  f(o);
  writeFileSync(p, JSON.stringify(o, null, 2) + "\n");
};
json("package.json", (o) => (o.version = v));
json("src-tauri/tauri.conf.json", (o) => (o.version = v));
const cargo = "src-tauri/Cargo.toml";
writeFileSync(cargo, readFileSync(cargo, "utf8").replace(/^version = ".*"$/m, `version = "${v}"`));
sh("cargo update -p nexart-job-seeker --manifest-path src-tauri/Cargo.toml");
sh("git add package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock");
sh(`git commit -m "Release v${v}"`);
sh(`git tag v${v}`);
sh("git push");
sh(`git push origin v${v}`);
