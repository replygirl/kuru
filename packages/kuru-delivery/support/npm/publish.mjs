// GitHub Release only. No installed launcher imports release code.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream, lstatSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as wait } from "node:timers/promises";

const registry = "https://registry.npmjs.org/";
const launcher = "@replygirl/kuru";
const npm = join(process.env.KURU_NPM_TOOL_ROOT, "node_modules/npm/bin/npm-cli.js");
// Match the comparator of the exact pinned client, including prereleases.
const semver = createRequire(npm)("semver");
const tar = createRequire(npm)("tar");

function check(ok, message) {
  if (!ok) throw new Error(message);
}

function inventory(version, base = registry) {
  check(semver.valid(version) === version && /^\d+\.\d+\.\d+$/.test(version), "Invalid npm release version");
  return ["darwin-arm64", "linux-arm64", "linux-x64", "win32-arm64", "win32-x64", null].map(id => {
    const name = id ? launcher + "-" + id : launcher;
    const file = name.split("/")[1] + "-" + version + ".tgz";
    return { name, version, file, tarball: new URL(name + "/-/" + file, base).href };
  });
}

// npm chooses the OIDC scope and publication destination from the tarball.
// Verify that identity before offering any package, including on a retry.
async function checkIdentity(path, entry) {
  const chunks = [];
  let count = 0;
  let manifest;
  try {
    await tar.list({
      file: path, strict: true,
      onReadEntry(member) {
        if (member.path !== "package/package.json") return;
        if (++count === 1 && member.type === "File" && member.size <= 16 * 1024) {
          member.on("data", chunk => chunks.push(chunk));
        }
      }
    });
    manifest = JSON.parse(Buffer.concat(chunks));
  } catch {
    throw new Error("Invalid npm package manifest in " + entry.file);
  }
  check(count === 1 && manifest?.name === entry.name && manifest.version === entry.version,
    "Unexpected npm package identity in " + entry.file);
}

export async function packages(directory, version, digest, base = registry) {
  const manifest = join(directory, "SHA512SUMS");
  const files = inventory(version, base);
  const names = readdirSync(directory);
  check(names.length === files.length + 1 && names.includes("SHA512SUMS"), "Unexpected npm archive count");
  const info = lstatSync(manifest);
  check(info.isFile() && info.size <= 4096, "Invalid npm manifest");
  const bytes = readFileSync(manifest);
  check(createHash("sha256").update(bytes).digest("hex") === digest, "Changed npm manifest");
  const lines = bytes.toString("utf8").trimEnd().split("\n");
  check(lines.length === files.length, "Incomplete npm manifest");
  for (const entry of files) {
    check(names.includes(entry.file), "Missing npm archive " + entry.file);
    const path = join(directory, entry.file);
    const stat = lstatSync(path);
    check(stat.isFile() && stat.size > 0 && stat.size <= 160 * 1024 * 1024, "Invalid npm archive");
    const hash = createHash("sha512");
    for await (const chunk of createReadStream(path)) hash.update(chunk);
    const actual = hash.digest();
    check(lines.includes(actual.toString("hex") + "  " + entry.file), "Changed npm archive " + entry.file);
    await checkIdentity(path, entry);
    entry.size = stat.size;
    entry.integrity = "sha512-" + actual.toString("base64");
    entry.path = path;
  }
  return files;
}

export async function publicMetadata(base, name, timeout = 30_000) {
  // Like npm's own pre-write checks, ask for the registry's current revision.
  const response = await fetch(new URL(name.replace("/", "%2f") + "?write=true", base), {
    redirect: "error", signal: AbortSignal.timeout(timeout),
    headers: { accept: "application/json", "cache-control": "no-cache" }
  });
  check(response.ok, "Cannot read " + name + " (HTTP " + response.status +
    "). Check public npm registration and publisher setup.");
  const bytes = [];
  let length = 0;
  for await (const chunk of response.body) {
    length += chunk.length;
    check(length <= 16 * 1024 * 1024, "npm metadata exceeded the release check limit");
    bytes.push(chunk);
  }
  try {
    return JSON.parse(Buffer.concat(bytes));
  } catch {
    throw new Error("Invalid JSON in public npm registration for " + name);
  }
}

function published(doc, { name, version, integrity, tarball }) {
  // npm lists individual maintainers even when the scope belongs to an organization.
  check(doc?.name === name, "Check public npm registration for " + name);
  const versions = doc.versions;
  const current = doc["dist-tags"]?.latest;
  check(versions && typeof versions === "object" && !Array.isArray(versions) &&
    Object.keys(versions).length > 0 && doc["dist-tags"] && !Array.isArray(doc["dist-tags"]) &&
    typeof doc["dist-tags"] === "object", "Incomplete npm registration for " + name);
  for (const key of Object.keys(versions)) {
    check(semver.valid(key) === key && semver.lte(key, version), "Invalid or newer version on npm for " + name);
  }
  check(current === undefined || (semver.valid(current) && Object.hasOwn(versions, current)),
    "Invalid npm latest tag for " + name);
  if (!Object.hasOwn(versions, version)) return false;

  const record = versions[version];
  check(record?.name === name && record.version === version &&
    (integrity === undefined || record.dist?.integrity === integrity),
    "Existing npm bytes differ for " + name + "@" + version);
  check(current === version, "Unexpected latest tag for " + name + "@" + version);
  check(record.dist?.tarball === tarball, "Unexpected npm tarball URL for " + name + "@" + version);
  return true;
}

// Every package has the same release version but an independent history.
// Observe the complete set before publishing and after each attempted write.
async function inspect(files, read) {
  const docs = await Promise.all(files.map(entry => read(entry.name)));
  const known = new Set();
  for (const [index, entry] of files.entries()) {
    if (published(docs[index], entry)) known.add(entry.name);
  }
  check(!known.has(launcher) || known.size === files.length,
    "Published launcher has missing native packages. Check npm before retrying.");
  return known;
}

export async function preflight(version, read) {
  return inspect(inventory(version), read);
}

// Never forward npm's raw output. Registry responses and OIDC request logs
// may contain secrets. Return only a recognized status and fixed advice.
function advice(code) {
  if (["ENEEDAUTH", "E401", "E403", "E404"].includes(code)) {
    return code + ". Check trusted npm publisher setup and package access.";
  }
  if (["E409", "EPUBLISHCONFLICT"].includes(code)) {
    return code + ". Check for an existing or previously removed version.";
  }
  if (["ETIMEDOUT", "ECONNRESET", "ECONNREFUSED", "EAI_AGAIN", "ENOTFOUND"].includes(code)
      || /^E5\d\d$/.test(code)) {
    return code + ". Check runner connectivity and registry availability.";
  }
  if (/^E4\d\d$/.test(code)) return code + ". Check the package and registry limits.";
  return "Check the pinned npm client and release inputs.";
}

// Publish a tarball with no project config. The dispatch SHA may differ from the
// signed build, so use Release's own source and archive attestations. Give each
// stage longer than the pinned npm client's five-minute HTTP request budget.
export function client(base, work, entry, env, silence = 360_000) {
  return new Promise(resolve => {
    const child = spawn(process.execPath, [
      npm, "publish", entry.path, "--ignore-scripts", "--access=public", "--tag=latest",
      "--registry=" + base, "--provenance=false", "--fetch-retries=0", "--logs-max=0", "--loglevel=http",
    ], {
      cwd: work, stdio: ["ignore", "ignore", "pipe"], env: {
        HOME: work, CI: "true", npm_config_cache: join(work, "cache"),
        npm_config_userconfig: join(work, "user.npmrc"),
        npm_config_globalconfig: join(work, "global.npmrc"),
        npm_config_update_notifier: "false",
        GITHUB_ACTIONS: env.GITHUB_ACTIONS,
        ACTIONS_ID_TOKEN_REQUEST_URL: env.ACTIONS_ID_TOKEN_REQUEST_URL,
        ACTIONS_ID_TOKEN_REQUEST_TOKEN: env.ACTIONS_ID_TOKEN_REQUEST_TOKEN,
      }
    });
    let tail = "";
    let reason;
    let stopped = false;
    let launchError;
    const idle = setTimeout(() => { stopped = child.kill("SIGKILL"); }, silence);
    child.stderr?.setEncoding("utf8").on("data", chunk => {
      idle.refresh();
      const text = tail + chunk;
      reason ??= /^npm error code (\w{1,32})\r?\n/m.exec(text)?.[1];
      tail = text.slice(-128);
    });
    child.once("error", error => {
      launchError = ["ENOENT", "EACCES", "EAGAIN", "EMFILE"].includes(error.code) ? error.code : "launch error";
    });
    child.once("close", (code, signal) => {
      clearTimeout(idle);
      if (stopped) return resolve("npm inactivity timeout (SIGKILL).");
      if (launchError) return resolve("Could not run npm (" + launchError + "). Check the runner and pinned client.");
      if (signal) return resolve("npm terminated by " + signal + ".");
      resolve(code === 0 ? null : "npm exit " + code + ". " + advice(reason));
    });
  });
}

// Successful uploads and their public downloads can take minutes to appear.
// Allow ten minutes of waits, keeping the short window for client errors.
function confirmationDelays(failure) {
  const delays = [0, 1000, 2000, 4000, 8000];
  if (!failure) delays.push(15_000, ...Array(19).fill(30_000));
  return delays;
}

// Metadata can be visible while npm still returns 404 for the optional
// dependency. Read only the URL built from our inventory, without credentials.
export async function verifyDownload(entry, timeout = 120_000) {
  const spec = entry.name + "@" + entry.version;
  const hash = createHash("sha512");
  let size = 0;
  let status;
  try {
    const response = await fetch(entry.tarball, { redirect: "error", signal: AbortSignal.timeout(timeout) });
    status = response.status;
    if (status === 200) {
      for await (const chunk of response.body) {
        size += chunk.length;
        if (size > entry.size) break;
        hash.update(chunk);
      }
    } else {
      await response.body?.cancel();
    }
  } catch {
    throw new Error("Cannot download " + spec + ". Check connectivity and the public npm tarball.");
  }
  if (status === 404 || status === 429 || status >= 500) return false;
  check(status === 200, "Cannot download " + spec + " (HTTP " + status + ").");
  check(size === entry.size && "sha512-" + hash.digest("base64") === entry.integrity,
    "Downloaded npm bytes differ for " + spec);
  return true;
}

async function verifyDownloads(entries, pause) {
  const pending = new Set(entries);
  const missing = () => [...pending].map(entry => entry.file).join(", ");
  for (const delay of confirmationDelays()) {
    if (delay) {
      console.log("Waiting " + delay / 1000 + "s for npm downloads of " + missing());
      await pause(delay);
    }
    // At most five independent platform streams. Drain the entire round
    // before reporting errors or retrying only the unavailable downloads.
    const batch = [...pending];
    const results = await Promise.allSettled(batch.map(entry => verifyDownload(entry)));
    for (const [index, result] of results.entries()) {
      if (result.status === "rejected") throw result.reason;
      if (result.value) pending.delete(batch[index]);
    }
    if (!pending.size) return;
  }
  throw new Error("Cannot download " + missing() + ". Check public npm availability before rerunning the failed job.");
}

function versions(entries) {
  return entries.map(entry => entry.name + "@" + entry.version).join(", ");
}

function unconfirmed(entries, failure) {
  return "Cannot confirm " + versions(entries) + ". " + (failure ?? "npm reported success.") +
    " Check registry state before rerunning the failed job.";
}

export async function reconcile(files, read, publish, pause = wait) {
  let known = await inspect(files, read);
  function confirmationReader(entries, failure) {
    return async name => {
      try {
        return await read(name);
      } catch {
        throw new Error(unconfirmed(entries, failure) + " Registry metadata unavailable.");
      }
    };
  }

  async function refresh(entries, failure) {
    const observed = await inspect(files, confirmationReader(entries, failure));
    check(known.isSubsetOf(observed), unconfirmed(entries, failure) + " Lost a previously confirmed version.");
    known = observed;
  }

  async function publishMissing(entry) {
    if (known.has(entry.name)) return;
    const failure = await publish(entry);
    check(failure === null || (typeof failure === "string" && failure.length > 0), "Invalid npm client result.");
    // Only acknowledged writes may await visibility together. A lost reply
    // blocks the next upload until a complete read confirms this version.
    for (const delay of confirmationDelays(failure)) {
      if (delay) {
        console.log("Waiting " + delay / 1000 + "s for npm to confirm " + versions([entry]));
        await pause(delay);
      }
      await refresh([entry], failure);
      if (failure === null || known.has(entry.name)) return;
    }
    throw new Error(unconfirmed([entry], failure));
  }

  async function publishGroup(entries) {
    for (const entry of entries) await publishMissing(entry);
    let pending = entries.filter(entry => !known.has(entry.name));
    if (!pending.length) return;

    // The last upload already included the immediate inventory check.
    // Probe only outstanding names, then require one complete matching view.
    for (const delay of confirmationDelays().slice(1)) {
      console.log("Waiting " + delay / 1000 + "s for npm to confirm " + versions(pending));
      await pause(delay);
      const batch = pending;
      const confirm = confirmationReader(batch);
      const docs = await Promise.all(batch.map(entry => confirm(entry.name)));
      pending = batch.filter((entry, index) => !published(docs[index], entry));
      if (!pending.length) {
        await refresh(batch);
        const missing = entries.filter(entry => !known.has(entry.name));
        check(!missing.length, unconfirmed(missing));
        return;
      }
    }
    throw new Error(unconfirmed(pending));
  }

  const platforms = files.filter(entry => entry.name !== launcher);
  const wrapper = files.find(entry => entry.name === launcher);
  await publishGroup(platforms);
  await verifyDownloads(platforms, pause);
  // A newer release or a competing launcher may have appeared while waiting.
  const current = await inspect(files, read);
  check(known.isSubsetOf(current), "Lost a confirmed npm version during download verification.");
  known = current;
  await publishGroup([wrapper]);
  await verifyDownloads([wrapper], pause);
}

async function workflow() {
  const env = process.env;
  check(env.GITHUB_ACTIONS === "true" && env.GITHUB_EVENT_NAME === "workflow_dispatch" &&
    env.GITHUB_WORKFLOW_REF === "replygirl/kuru/.github/workflows/release.yml@refs/heads/main" &&
    env.RUNNER_ENVIRONMENT === "github-hosted", "npm delivery requires GitHub-hosted Release on main");
  const version = env.RELEASE_VERSION;
  const read = name => publicMetadata(registry, name);
  if (env.GITHUB_JOB === "plan") {
    await preflight(version, read);
    return;
  }
  check(env.GITHUB_JOB === "publish-npm" &&
    env.ACTIONS_ID_TOKEN_REQUEST_URL && env.ACTIONS_ID_TOKEN_REQUEST_TOKEN,
    "Use the dedicated trusted npm publisher job");
  const files = await packages(env.KURU_NPM_PACKAGES, version, env.KURU_NPM_MANIFEST);
  const work = mkdtempSync(join(tmpdir(), "kuru-npm-"));
  try {
    await reconcile(files, read, entry => client(registry, work, entry, env));
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

if (import.meta.main) {
  workflow().catch(error => {
    console.error("npm delivery:", error.message);
    process.exitCode = 1;
  });
}
