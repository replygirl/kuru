// Isolated publisher fixture. The only write target is the disposable loopback
// listener created here. No npm command receives the parent environment.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, truncateSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { setTimeout as pause } from "node:timers/promises";
import { client, packages, preflight, publicMetadata, reconcile, verifyDownload } from "../../support/npm/publish.mjs";

const tar = createRequire(join(process.env.KURU_NPM_TOOL_ROOT, "node_modules/npm/bin/npm-cli.js"))("tar");
const launcher = "@replygirl/kuru";
const names = ["-darwin-arm64", "-linux-arm64", "-linux-x64", "-win32-arm64", "-win32-x64", ""]
  .map(suffix => launcher + suffix);
const version = "1.10.0";
const previous = "1.9.9";
const doc = name => ({
  name, maintainers: [{ name: "individual-maintainer" }], "dist-tags": { latest: previous },
  versions: { [previous]: { name, version: previous } }
});

function published(entry) {
  const state = doc(entry.name);
  state.versions[version] = { name: entry.name, version, dist: { integrity: entry.integrity, tarball: entry.tarball } };
  state["dist-tags"].latest = version;
  return state;
}

test("preflight checks each exact organization package including first registrations", async () => {
  const requested = [];
  const registration = "0.0.0-registration.0";
  const known = await preflight(version, name => {
    requested.push(name);
    if (name === launcher) {
      const historical = doc(name);
      historical.versions[version + "-linux-x64"] = { name, version: version + "-linux-x64" };
      return historical;
    }
    return {
      name, "dist-tags": { registration, latest: registration },
      versions: { [registration]: { name, version: registration } }
    };
  });
  assert.deepEqual(requested, names);
  assert.equal(known.size, 0);
  for (const other of ["kuru", "@other/kuru", "@replygirl/other", launcher, undefined]) {
    await assert.rejects(preflight(version, name => name === names[2] ? doc(other) : doc(name)),
      /registration for @replygirl\/kuru-linux-x64/);
  }
});

test("registration and semantic precedence", async () => {
  await assert.rejects(preflight("1.9.8", doc), /newer/);
  await assert.rejects(preflight("1.10.0-beta", assert.fail), /Invalid/);
  await assert.rejects(preflight(version, name => ({ ...doc(name), versions: {} })), /registration/);
  await assert.rejects(preflight(version, name => ({ ...doc(name), "dist-tags": { latest: "unknown" } })), /latest/);
  const updated = doc(launcher);
  updated.versions["1.10.1-linux-x64"] = {};
  await assert.rejects(preflight(version, name => name === launcher ? updated : doc(name)), /newer/);
});

async function fixture(t, override = {}, base = "http://127.0.0.1:1/") {
  const root = mkdtempSync(join(tmpdir(), "kuru-npm-test-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const work = join(root, "work");
  const marker = join(root, "script");
  const directory = join(root, "tarballs");
  for (const path of [work, directory, join(root, "package")]) mkdirSync(path);
  const script = "touch " + JSON.stringify(marker);
  let contents = "";
  for (const name of names.toReversed()) {
    const filename = name.slice("@replygirl/".length) + "-" + version + ".tgz";
    const file = join(directory, filename);
    writeFileSync(join(root, "package/package.json"), JSON.stringify({
      name, version, scripts: { prepare: script, prepublishOnly: script, publish: script },
      ...(name === names[2] ? override : {})
    }));
    await tar.create({ file, cwd: root, gzip: true }, ["package"]);
    contents += createHash("sha512").update(readFileSync(file)).digest("hex") + "  " + filename + "\n";
  }
  const digest = createHash("sha256").update(contents).digest("hex");
  writeFileSync(join(directory, "SHA512SUMS"), contents);
  const files = await packages(directory, version, digest, base);
  return { directory, digest, files, work, marker };
}

test("publication verifies all six candidate archives before use", async t => {
  await assert.rejects(fixture(t, { name: launcher }), /package identity/);
  await assert.rejects(fixture(t, { version: previous }), /package identity/);
  const { directory, digest, files } = await fixture(t);
  await assert.rejects(packages(directory, version, "wrong"), /manifest/);
  await assert.rejects(packages(directory, "1.10.1", digest), /Missing/);
  writeFileSync(files[3].path, "changed");
  await assert.rejects(packages(directory, version, digest), /Changed npm archive/);
  truncateSync(files[3].path, 160 * 1024 * 1024 + 1);
  await assert.rejects(packages(directory, version, digest), /Invalid npm archive/);
  writeFileSync(join(directory, "extra"), "");
  await assert.rejects(packages(directory, version, digest), /archive count/);
});

test("conflicts stop publication both before and after an upload", async t => {
  const { files } = await fixture(t);
  const occupied = published({ ...files[3], integrity: "other" });
  const conflict = name => name === occupied.name ? occupied : doc(name);
  await assert.rejects(reconcile(files, conflict, assert.fail), /bytes differ.*win32-arm64/);
  const wrongTag = published(files[3]);
  wrongTag["dist-tags"].latest = previous;
  await assert.rejects(reconcile(files, name => name === wrongTag.name ? wrongTag : doc(name),
    assert.fail), /latest tag.*win32-arm64/);
  await assert.rejects(reconcile(files, name => name === launcher ? published(files.at(-1)) : doc(name),
    assert.fail), /launcher has missing/);
  const wrongURL = published({ ...files[3], tarball: "http://127.0.0.1:1/private-registry-text" });
  await assert.rejects(reconcile(files, name => name === wrongURL.name ? wrongURL : doc(name), assert.fail),
    /^Error: Unexpected npm tarball URL for @replygirl\/kuru-win32-arm64@1\.10\.0$/);
  let wrote = false;
  await assert.rejects(reconcile(files, name => wrote ? conflict(name) : doc(name),
    () => { wrote = true; return null; }, assert.fail), /bytes differ/);
});

test("one missing platform gets only targeted retries and hides registry errors", async t => {
  const { files } = await fixture(t);
  const existing = new Map(files.slice(1, -1).map(entry => [entry.name, published(entry)]));
  let writes = 0;
  const reads = [];
  const delays = [];
  await assert.rejects(reconcile(files, name => {
    reads.push(name);
    return existing.get(name) ?? doc(name);
  }, () => { writes++; return null; },
    delay => delays.push(delay)), /Cannot confirm/);
  assert.deepEqual(reads, [...names, ...names, ...Array(24).fill(names[0])]);
  assert.equal(writes, 1);
  assert.equal(delays.reduce((sum, delay) => sum + delay, 0), 600_000);
  assert.ok(delays.length <= 25);
  let wrote = false;
  await assert.rejects(reconcile(files, name => {
    if (wrote) throw new Error("private-registry-text");
    return doc(name);
  }, () => { wrote = true; return null; }, assert.fail), /Cannot confirm.*darwin-arm64.*metadata unavailable\.$/);
});

test("a probe cannot authorize downloads on stale or conflicting evidence", async t => {
  const { files } = await fixture(t);
  const existing = new Map(files.slice(1, -1).map(entry => [entry.name, published(entry)]));
  for (const fault of ["probe", "changed", "unavailable", "newer"]) {
    const writes = [];
    let retry = 0;
    let probes = 0;
    const read = name => {
      if (retry >= 2 && name === names[0]) {
        probes++;
        if (fault === "probe") return published({ ...files[0], integrity: "different" });
        if (fault === "unavailable") throw new Error("private-registry-text");
        if (fault === "changed" && probes % 2 === 0) return doc(name);
        return published(files[0]);
      }
      if (retry >= 2 && fault === "newer" && name === names[3]) {
        return { ...doc(name), versions: { [previous]: {}, "2.0.0": {} } };
      }
      return existing.get(name) ?? doc(name);
    };
    const expected = {
      probe: /bytes differ.*darwin-arm64/,
      changed: /Cannot confirm.*darwin-arm64/,
      unavailable: /Cannot confirm.*darwin-arm64.*metadata unavailable\.$/,
      newer: /newer.*win32-arm64/,
    };
    await assert.rejects(reconcile(files, read, entry => { writes.push(entry.name); return null; },
      () => { retry++; }), expected[fault]);
    assert.deepEqual(writes, [names[0]]);
  }
});

function github(base) {
  return {
    GITHUB_ACTIONS: "true",
    ACTIONS_ID_TOKEN_REQUEST_URL: base + "github/identity",
    ACTIONS_ID_TOKEN_REQUEST_TOKEN: "request-only",
  };
}

test("a newer observation must retain every confirmed platform before advancing", async t => {
  const { files } = await fixture(t);
  const writes = [];
  const read = name => {
    const entry = files[writes.length];
    return name === entry.name ? published(entry) : doc(name);
  };
  await assert.rejects(reconcile(files, read,
    entry => { writes.push(entry.name); return null; }, assert.fail), /Cannot confirm.*Lost a previously confirmed/);
  assert.deepEqual(writes, [names[1]]);
});

test("stalled metadata and publisher stop before reconciliation", { timeout: 15000 }, async t => {
  const { work, files } = await fixture(t);
  const server = createServer((request, response) => {
    if (request.url.startsWith("/invalid/")) return response.end("private-invalid-body");
    if (request.url.startsWith("/missing/")) {
      response.statusCode = 404;
      return response.end("{}");
    }
    response.write("{");
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => { server.close(); server.closeAllConnections(); });
  const base = "http://127.0.0.1:" + server.address().port + "/";
  await assert.rejects(publicMetadata(base, launcher, 100), { name: "TimeoutError" });
  await assert.rejects(publicMetadata(base + "missing/", names[4]), /win32-x64.*404.*publisher setup/);
  await assert.rejects(publicMetadata(base + "invalid/", launcher), error => {
    assert.match(error.message, /Invalid JSON/);
    assert.doesNotMatch(error.message, /private-invalid-body/);
    return true;
  });
  const missing = await client(base, join(work, "missing"), files[0], github(base));
  assert.match(missing, /Could not run npm \(ENOENT\)/);
  assert.ok(!missing.includes(work));
  let reads = 0;
  await assert.rejects(reconcile(files, name => { reads++; return doc(name); },
    entry => client(base, work, entry, github(base), 500), () => {}), /inactivity.*SIGKILL/);
  assert.equal(reads, 6 * files.length);
});

async function downloads(t) {
  const replies = new Map();
  const requests = [];
  const server = createServer((request, response) => {
    requests.push(request.url);
    const entry = files.find(file => file.tarball === base.slice(0, -1) + request.url);
    if (!entry || request.method !== "GET" || request.headers.authorization) return response.writeHead(403).end();
    const reply = replies.get(entry.name);
    if (reply) return reply(response);
    response.end(readFileSync(entry.path));
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => { server.close(); server.closeAllConnections(); });
  const base = "http://127.0.0.1:" + server.address().port + "/";
  const { files } = await fixture(t, {}, base);
  const records = new Map(files.map(entry => [entry.name, entry.name === launcher ? doc(launcher) : published(entry)]));
  return { files, records, replies, requests, read: name => records.get(name) };
}

test("acknowledged platforms share one visibility wait before the launcher", { timeout: 15000 }, async t => {
  const { files, records, requests } = await downloads(t);
  // Replay v0.14.1's scheduled platform waits relative to each upload.
  const seconds = [330, 390, 270, 270, 210];
  const visibleAt = new Map();
  const writes = [];
  const reads = [];
  let elapsed = 0;
  let active = false;
  const read = name => {
    reads.push([elapsed, name]);
    return elapsed >= visibleAt.get(name) ? records.get(name) : doc(name);
  };
  const send = async entry => {
    assert.equal(active, false);
    active = true;
    await Promise.resolve();
    if (entry.name === launcher) {
      assert.equal(requests.length, 5);
      records.set(launcher, published(entry));
    }
    visibleAt.set(entry.name, elapsed + (seconds[writes.length] ?? 0) * 1000);
    writes.push(entry.name);
    active = false;
    return null;
  };
  await reconcile(files, read, send, delay => { elapsed += delay; });
  assert.deepEqual(writes, names);
  assert.equal(elapsed, 390_000);
  assert.equal(requests.length, 6);
  // Initially and after every acknowledgement the entire set is checked.
  assert.deepEqual(reads.filter(([ms]) => ms === 0).map(([, name]) => name), Array(6).fill(names).flat());
  // Only Linux arm64 is still waiting at six minutes.
  assert.deepEqual(reads.filter(([ms]) => ms === 360_000), [[360_000, names[1]]]);
});

test("several pending uploads time out together and recover without a second offer", { timeout: 15000 }, async t => {
  const { files, records, requests, read } = await downloads(t);
  const writes = [];
  const missing = new Set([names[0], names[3]]);
  let elapsed = 0;
  const delayed = name => missing.has(name) || !writes.includes(name) ? doc(name) : read(name);
  const send = entry => {
    writes.push(entry.name);
    records.set(entry.name, published(entry));
    return null;
  };
  await assert.rejects(reconcile(files, delayed, send, delay => { elapsed += delay; }), error => {
    assert.match(error.message, /Cannot confirm @replygirl\/kuru-darwin-arm64@1\.10\.0, @replygirl\/kuru-win32-arm64@1\.10\.0\./);
    return true;
  });
  assert.equal(elapsed, 600_000);
  assert.deepEqual(writes, names.slice(0, -1));
  assert.deepEqual(requests, []);
  await reconcile(files, read, send, assert.fail);
  assert.deepEqual(writes, names);
  assert.equal(requests.length, files.length);
});

test("a lost reply blocks uploads until resolved and leaves earlier acknowledgements pending", { timeout: 15000 }, async t => {
  const { files, records, requests } = await downloads(t);
  const writes = new Map();
  const checks = [];
  let elapsed = 0;
  const read = name => {
    if (elapsed === 1000) checks.push(name);
    if (!writes.has(name) || (name === names[0] && elapsed < 30_000) ||
        (name === names[1] && elapsed < 3000)) return doc(name);
    return records.get(name);
  };
  await reconcile(files, read, entry => {
    assert.ok(!writes.has(entry.name));
    writes.set(entry.name, elapsed);
    if (entry.name === launcher) {
      assert.equal(requests.length, 5);
      records.set(entry.name, published(entry));
    }
    return entry.name === names[1] ? "npm exit 1. ECONNRESET." : null;
  }, delay => { elapsed += delay; });
  assert.deepEqual(checks, names);
  assert.deepEqual([...writes.keys()], names);
  assert.deepEqual([...writes.values()], [0, 0, 3000, 3000, 3000, 33_000]);
});

test("a successful launcher upload still needs public confirmation", { timeout: 15000 }, async t => {
  const { files, requests, read } = await downloads(t);
  const writes = [];
  let elapsed = 0;
  await assert.rejects(reconcile(files, read, entry => {
    writes.push(entry.name);
    return null;
  }, delay => { elapsed += delay; }), /Cannot confirm @replygirl\/kuru@1\.10\.0\./);
  assert.equal(elapsed, 600_000);
  assert.deepEqual(writes, [launcher]);
  assert.equal(requests.length, 5);
});

test("independent platform checks precede the launcher", { timeout: 15000 }, async t => {
  const { files, records, replies, read } = await downloads(t);
  const platforms = files.slice(0, -1);
  const pending = new Map();
  for (const entry of platforms) {
    replies.set(entry.name, response => {
      // Hold all replies until every independent request has reached us.
      pending.set(entry, response);
      if (pending.size === platforms.length) {
        for (const [file, reply] of pending) reply.end(readFileSync(file.path));
      }
    });
  }
  await reconcile(files, read, entry => {
    assert.equal(entry.name, launcher);
    assert.equal(pending.size, platforms.length);
    records.set(entry.name, published(entry));
    return null;
  }, assert.fail);
  assert.equal(records.get(launcher)["dist-tags"].latest, version);
});

test("unavailable public downloads stop publication and fail a no-write rerun", { timeout: 15000 }, async t => {
  const { files, records, replies, requests, read } = await downloads(t);
  replies.set(names[4], response => response.writeHead(404).end("private-registry-text"));
  let elapsed = 0;
  await assert.rejects(reconcile(files, read, assert.fail, delay => { elapsed += delay; }),
    /Cannot download kuru-win32-x64-1\.10\.0\.tgz.*rerunning/);
  assert.equal(elapsed, 600_000);
  assert.equal(requests.filter(path => path.includes("win32-x64")).length, 25);
  assert.equal(requests.filter(path => !path.includes("win32-x64")).length, 4);
  replies.clear();
  records.set(launcher, published(files.at(-1)));
  replies.set(launcher, response => response.end("private-registry-text"));
  await assert.rejects(reconcile(files, read, assert.fail, assert.fail), /bytes differ for @replygirl\/kuru@1\.10\.0$/);
});

test("download checks reject redirects, stalled reads and wrong bytes", { timeout: 15000 }, async t => {
  const { files, replies, requests, read } = await downloads(t);
  const entry = files[0];
  replies.set(entry.name, response => response.writeHead(302, { location: "/private" }).end());
  await assert.rejects(reconcile(files, read, assert.fail, assert.fail), /Cannot download.*darwin-arm64/);
  assert.deepEqual(requests.sort(), files.slice(0, -1).map(file => new URL(file.tarball).pathname).sort());
  replies.set(entry.name, response => response.writeHead(403).end("private-registry-text"));
  await assert.rejects(reconcile(files, read, assert.fail, assert.fail), /Cannot download.*darwin-arm64.*HTTP 403\)\.$/);
  replies.set(entry.name, response => response.write("incomplete"));
  await assert.rejects(verifyDownload(entry, 100), /Cannot download.*darwin-arm64/);
  for (const length of [entry.size - 1, entry.size, entry.size + 1]) {
    replies.set(entry.name, response => response.end(Buffer.alloc(length)));
    await assert.rejects(reconcile(files, read, assert.fail, assert.fail), /bytes differ.*darwin-arm64/);
  }
});

test("a download wait cannot authorize publication from stale metadata", { timeout: 15000 }, async t => {
  const { files, records, replies, read } = await downloads(t);
  for (const [replacement, reason] of [
    [doc(names[1]), /Lost a confirmed/],
    [{ ...doc(names[1]), versions: { [previous]: {}, "2.0.0": {} } }, /newer.*linux-arm64/],
  ]) {
    records.set(names[1], published(files[1]));
    replies.set(names[0], response => response.writeHead(503).end());
    await assert.rejects(reconcile(files, read, assert.fail, () => {
      replies.clear();
      records.set(names[1], replacement);
    }), reason);
  }
});

test("a concurrent launcher upload needs only a download retry", { timeout: 15000 }, async t => {
  const { files, records, replies, requests, read } = await downloads(t);
  const platform = files[0];
  const wrapper = files.at(-1);
  replies.set(platform.name, response => response.writeHead(429).end());
  replies.set(launcher, response => response.writeHead(404).end());
  await reconcile(files, read, assert.fail, () => {
    if (replies.delete(platform.name)) {
      records.set(launcher, published(wrapper));
    } else {
      assert.ok(replies.delete(launcher));
    }
  });
  assert.equal(requests.length, files.length + 2);
  assert.deepEqual(requests.slice(-2), Array(2).fill(new URL(wrapper.tarball).pathname));
});

test("the pinned client exchanges synthetic GitHub identity and reconciles lost replies", { timeout: 90000 }, async t => {
  const records = new Map(names.map(name => [name, doc(name)]));
  const installed = [];
  const downloaded = new Set();
  let pendingDownloads = 0;
  let interruption = true;
  let lost = true;
  let failure;
  let identities = 0;
  let exchanges = 0;
  const visibility = new Map();
  let elapsed = 0;
  let confirming = 0;
  const server = createServer(async (request, response) => {
    try {
      response.setHeader("content-type", "application/json");
      const url = new URL(request.url, "http://127.0.0.1");
      const path = decodeURIComponent(url.pathname);
      if (path === "/github/identity") {
        assert.equal(request.method, "GET");
        assert.equal(request.headers.authorization, "Bearer request-only");
        assert.equal(url.searchParams.get("audience"), "npm:127.0.0.1");
        identities++;
        return response.end('{"value":"identity-only"}');
      }
      const archive = files.find(entry => path === "/" + entry.name + "/-/" + entry.file);
      if (archive) {
        assert.equal(request.method, "GET");
        assert.equal(request.headers.authorization, undefined);
        assert.ok(installed.includes(archive.name));
        // During 0.13.1 publication the registry listed Windows x64 about
        // five minutes before a clean install could fetch its tarball.
        const { visibleAt } = visibility.get(archive.name);
        assert.ok(elapsed >= visibleAt, "download attempted before public confirmation");
        if (archive.name === names[4] && elapsed < visibleAt + 300_000) {
          pendingDownloads++;
          response.statusCode = 404;
          return response.end('{"error":"Not found"}');
        }
        assert.ok(!downloaded.has(archive.name));
        downloaded.add(archive.name);
        response.setHeader("content-type", "application/octet-stream");
        return response.end(readFileSync(archive.path));
      }
      const file = files[installed.length];
      if (path.startsWith("/-/npm/v1/oidc/token/exchange/package/")) {
        assert.equal(path, "/-/npm/v1/oidc/token/exchange/package/" + file.name);
        assert.equal(request.method, "POST");
        assert.equal(request.headers.authorization, "Bearer identity-only");
        exchanges++;
        return response.end('{"token":"offline-only"}');
      }
      const name = path.slice(1);
      const state = records.get(name);
      assert.ok(state, path);
      if (request.method === "GET") {
        if (confirming) {
          assert.equal(url.searchParams.get("write"), "true");
          assert.equal(request.headers.authorization, undefined);
          assert.equal(request.headers["cache-control"], "no-cache");
          const pending = visibility.get(name);
          if (pending && elapsed < pending.visibleAt) return response.end(pending.previous);
        }
        return response.end(JSON.stringify(state));
      }
      assert.equal(request.method, "PUT");
      assert.equal(request.headers.authorization, "Bearer offline-only");
      const chunks = [];
      for await (const data of request) chunks.push(data);
      const body = JSON.parse(Buffer.concat(chunks));
      assert.equal(name, file.name);
      assert.equal(body.name, name);
      assert.equal(state.versions[file.version], undefined);
      assert.deepEqual(body["dist-tags"], { latest: version });
      const manifest = body.versions[file.version];
      assert.equal(manifest.dist.integrity, file.integrity);
      // The pinned CLI includes the scope in the attachment name. The
      // public registry drops it from the filename in the served URL.
      assert.equal(manifest.dist.tarball, base + name + "/-/" + name + "-" + version + ".tgz");
      manifest.dist.tarball = base + name + "/-/" + name.split("/")[1] + "-" + version + ".tgz";
      assert.deepEqual(Buffer.from(Object.values(body._attachments)[0].data, "base64"), readFileSync(file.path));
      if (installed.length === 2 && interruption) {
        response.statusCode = 503;
        const error = "private-registry-text Bearer private-token " + "x".repeat(4096);
        return response.end(JSON.stringify({ error }));
      }
      // The first public carrier took nearly three minutes to appear.
      visibility.set(name, {
        previous: JSON.stringify(state),
        visibleAt: elapsed + (installed.length === 0 ? 180_000 : 3000),
      });
      state.versions[file.version] = manifest;
      state["dist-tags"].latest = file.version;
      installed.push(name);
      if (installed.length === 3 && lost) {
        lost = false;
        return response.destroy();
      }
      response.statusCode = 201;
      response.end('{"ok":true}');
    } catch (error) {
      failure = error;
      response.statusCode = 500;
      response.end("{}");
    }
  });

  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => { server.close(); server.closeAllConnections(); });
  const host = "127.0.0.1:" + server.address().port;
  const base = "http://" + host + "/";
  const { work, files, marker } = await fixture(t, {}, base);
  const send = async entry => {
    if (entry.name === launcher) {
      assert.deepEqual(downloaded, new Set(names.slice(0, -1)), "launcher offered before native downloads");
    }
    const result = await client(base, work, entry, github(base));
    if (failure) throw failure;
    return result;
  };
  const read = async name => {
    confirming++;
    try {
      const registry = await publicMetadata(base, name);
      if (failure) throw failure;
      return registry;
    } finally {
      confirming--;
    }
  };
  const retry = delay => { elapsed += delay; };
  await assert.rejects(reconcile(files, read, send, retry), error => {
    assert.match(error.message, /exit 1.*E503/);
    assert.doesNotMatch(error.message, /publisher setup|private|Bearer|request-only|identity-only|offline-only/);
    return true;
  });
  assert.equal(elapsed, 15_000);
  assert.deepEqual(installed, names.slice(0, 2));
  assert.equal(records.get(launcher)["dist-tags"].latest, previous);
  // Operators wait for earlier acknowledgements to surface before retrying.
  elapsed = visibility.get(names[0]).visibleAt;
  interruption = false;
  await reconcile(files, read, send, retry);
  assert.equal(lost, false);
  assert.deepEqual(installed, names);
  assert.ok(pendingDownloads > 0);
  assert.deepEqual(downloaded, new Set(names));
  for (const record of records.values()) assert.equal(record["dist-tags"].latest, version);
  downloaded.clear();
  await reconcile(files, read, assert.fail);
  assert.deepEqual(downloaded, new Set(names));
  assert.equal(identities, files.length + 1);
  assert.equal(exchanges, identities);
  assert.equal(existsSync(join(work, "user.npmrc")), false);
  assert.equal(existsSync(marker), false);
  const state = records.get(names[4]);
  state.versions["2.0.0"] = { name: state.name, version: "2.0.0" };
  state["dist-tags"].latest = "2.0.0";
  await assert.rejects(reconcile(files, read, assert.fail), /newer.*win32-x64/);
});

test("progress across stages keeps npm alive and an auth error stays private", { timeout: 30000 }, async t => {
  const { work, files } = await fixture(t);
  let put = false;
  const server = createServer(async (request, response) => {
    response.setHeader("content-type", "application/json");
    if (request.url.startsWith("/github/identity")) return response.end('{"value":"identity-only"}');
    if (request.url.startsWith("/-/npm/v1/oidc/token/exchange")) {
      // Neither interval is idle for five seconds, but together they exceed it.
      await pause(2700);
      return response.end('{"token":"offline-only"}');
    }
    if (request.method === "GET") return response.end(JSON.stringify(doc(files[0].name)));
    request.resume();
    put = true;
    await pause(2700);
    response.statusCode = 403;
    response.end('{"error":"Bearer offline-only request-only identity-only private-auth-failure"}');
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => { server.close(); server.closeAllConnections(); });
  const base = "http://127.0.0.1:" + server.address().port + "/";
  await assert.rejects(reconcile(files, doc,
    entry => client(base, work, entry, github(base), 5000), () => {}), error => {
    assert.equal(put, true);
    assert.match(error.message, /exit 1.*E403.*trusted npm publisher/);
    assert.doesNotMatch(error.message, /Bearer|request-only|identity-only|offline-only|private-auth|127\.0\.0\.1/);
    return true;
  });
});
