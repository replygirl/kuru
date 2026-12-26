#!/usr/bin/env node
"use strict";

const fs = require("node:fs");
const path = require("node:path");
const wrapper = require("./package.json");

function nativeBinary() {
  const id = process.platform + "-" + process.arch;
  const expected = wrapper.kuruTargets[id];
  if (!expected) {
    throw new Error("No native Kuru release for " + id +
      ". Use Apple silicon macOS, glibc Linux or Windows on x64/arm64.");
  }
  const alias = wrapper.name + "-" + id;
  const version = wrapper.version + "-" + id;
  // npm may nest optional dependencies inside this package or place them
  // beside it. Never search outside this installation when one is missing.
  const directories = [path.join(__dirname, "node_modules")];
  const siblings = path.resolve(__dirname, "..", "..");
  if (path.basename(siblings) === "node_modules") directories.push(siblings);
  for (const directory of directories) {
    const root = path.join(directory, alias);
    const file = path.join(root, "package.json");
    if (!fs.existsSync(file)) continue;
    const pkg = JSON.parse(fs.readFileSync(file, "utf8"));
    const binary = path.join(root, "kuru-native", process.platform === "win32" ? "kuru.exe" : "kuru");
    const stats = fs.lstatSync(binary);
    if (pkg.name !== wrapper.name || pkg.version !== version || pkg.kuruTarget !== expected ||
        pkg.os?.[0] !== process.platform || pkg.cpu?.[0] !== process.arch ||
        !stats.isFile() || stats.size !== pkg.kuruBytes) {
      throw new Error("Inconsistent Kuru native package for " + id + ".");
    }
    fs.accessSync(binary, fs.constants.X_OK);
    return binary;
  }
  throw new Error("Missing Kuru native package for " + id +
    ". Reinstall with optional dependencies enabled. Linux requires glibc.");
}

function launch() {
  const binary = nativeBinary();
  const args = process.argv.slice(2);
  if (process.platform !== "win32") {
    if (!process.execve) throw new Error("Kuru needs Node.js ^22.15.0 or >=23.11.0.");
    process.execve(binary, [binary, ...args], process.env);
    return;
  }
  // A Windows console sends control events to the whole foreground group.
  // Wait for Kuru's own cleanup and status without signaling the group twice.
  const child = require("node:child_process").spawn(binary, args, { stdio: "inherit" });
  process.on("SIGINT", () => {});
  process.on("SIGBREAK", () => {});
  child.on("error", failed);
  child.on("exit", (code, signal) => {
    process.exitCode = code ?? (signal === "SIGINT" ? 130 : 1);
  });
}

function failed(error) {
  console.error("kuru: " + error.message);
  process.exitCode = 1;
}

try {
  launch();
} catch (error) {
  failed(error);
}
