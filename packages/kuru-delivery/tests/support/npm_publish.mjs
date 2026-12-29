// Isolated publisher fixture. The only write target is the disposable loopback
// listener created here. No npm command receives the parent environment.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { setTimeout as pause } from "node:timers/promises";
import { client, inspect, packages, publicMetadata, reconcile } from "../../support/npm/publish.mjs";

const tar = createRequire(join(process.env.KURU_NPM_TOOL_ROOT, "node_modules/npm/bin/npm-cli.js"))("tar");
const name = "@replygirl/kuru";
const version = "1.10.0";
const previous = "1.9.9";
const doc = () => ({
  name, maintainers: [{ name: "individual-maintainer" }], "dist-tags": { latest: previous },
  versions: { [previous]: { name, version: previous } }
});

test("an organization registration is identified by the exact scoped package name", () => {
  inspect(doc(), version);
  const registration = "0.0.0-registration.0";
  inspect({
    name, "dist-tags": { registration },
    versions: { [registration]: { name, version: registration } }
  }, version);
  for (const other of ["kuru", "@other/kuru", "@replygirl/other", undefined]) {
    assert.throws(() => inspect({ ...doc(), name: other }, version), /registration for @replygirl\/kuru/);
  }
});

test("registration and semantic precedence", () => {
  assert.throws(() => inspect(doc(), "1.9.8"), /newer/);
  assert.throws(() => inspect(doc(), "1.10.0-beta"), /Invalid/);
  assert.throws(() => inspect({ ...doc(), versions: {} }, version), /registration/);
  assert.throws(() => inspect({ ...doc(), "dist-tags": { latest: "unknown" } }, version), /latest/);
  const updated = doc();
  updated.versions["1.10.1-linux-x64"] = {};
  assert.throws(() => inspect(updated, version), /newer/);
});

async function fixture(t) {
  const root = mkdtempSync(join(tmpdir(), "kuru-npm-test-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const work = join(root, "work");
  const marker = join(root, "script");
  const directory = join(root, "tarballs");
  for (const path of [work, directory, join(root, "package")]) mkdirSync(path);
  const script = "touch " + JSON.stringify(marker);
  let contents = "";
  for (const id of ["-win32-x64", "-linux-arm64", "-win32-arm64", "-darwin-arm64", "-linux-x64", ""]) {
    const selected = version + id;
    const filename = "kuru-" + selected + ".tgz";
    const file = join(directory, filename);
    writeFileSync(join(root, "package/package.json"), JSON.stringify({
      name, version: selected, scripts: { prepare: script, prepublishOnly: script, publish: script }
    }));
    await tar.create({ file, cwd: root, gzip: true }, ["package"]);
    contents += createHash("sha512").update(readFileSync(file)).digest("hex") + "  " + filename + "\n";
  }
  const digest = createHash("sha256").update(contents).digest("hex");
  writeFileSync(join(directory, "SHA512SUMS"), contents);
  const files = await packages(directory, version, digest);
  return { directory, digest, files, work, marker };
}

test("publication verifies the entire assembly and registry inventory first", async t => {
  const { directory, digest, files } = await fixture(t);
  await assert.rejects(packages(directory, version, "wrong"), /manifest/);
  await assert.rejects(packages(directory, "1.10.1", digest), /Missing/);
  writeFileSync(files[3].path, "changed");
  await assert.rejects(packages(directory, version, digest), /Changed npm archive/);
  writeFileSync(join(directory, "extra"), "");
  await assert.rejects(packages(directory, version, digest), /archive count/);
  const occupied = doc();
  occupied.versions[files[3].version] = { name, version: files[3].version, dist: { integrity: "other" } };
  await assert.rejects(reconcile(version, files, () => occupied, assert.fail), /bytes differ/);
  let writes = 0;
  const delays = [];
  await assert.rejects(reconcile(version, files, doc, () => { writes++; },
    delay => delays.push(delay)), /Cannot confirm/);
  assert.equal(writes, 1);
  assert.equal(delays.reduce((sum, delay) => sum + delay, 0), 600_000);
  assert.ok(delays.length <= 25);
  let first = true;
  await assert.rejects(reconcile(version, files, () => {
    if (!first) return occupied;
    first = false;
    return doc();
  }, () => {}, assert.fail), /bytes differ/);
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
  const read = () => {
    const state = doc();
    const entry = files[writes.length];
    state.versions[entry.version] = { name, version: entry.version, dist: { integrity: entry.integrity } };
    return state;
  };
  await assert.rejects(reconcile(version, files, read,
    entry => { writes.push(entry.version); }, () => {}), /Cannot confirm/);
  assert.deepEqual(writes, [files[1].version]);
});

test("stalled metadata and publisher stop before reconciliation", { timeout: 15000 }, async t => {
  const { work, files } = await fixture(t);
  const server = createServer((request, response) => {
    if (request.url.startsWith("/invalid/")) return response.end("private-invalid-body");
    response.write("{");
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => { server.close(); server.closeAllConnections(); });
  const base = "http://127.0.0.1:" + server.address().port + "/";
  await assert.rejects(publicMetadata(base, 100), { name: "TimeoutError" });
  await assert.rejects(publicMetadata(base + "invalid/"), error => {
    assert.match(error.message, /Invalid JSON/);
    assert.doesNotMatch(error.message, /private-invalid-body/);
    return true;
  });
  const missing = await client(base, join(work, "missing"), files[0], github(base));
  assert.match(missing, /Could not run npm \(ENOENT\)/);
  assert.ok(!missing.includes(work));
  let reads = 0;
  await assert.rejects(reconcile(version, files, () => { reads++; return doc(); },
    entry => client(base, work, entry, github(base), 500), () => {}), /inactivity.*SIGKILL/);
  assert.equal(reads, 6);
});

test("the pinned client exchanges synthetic GitHub identity and reconciles lost replies", { timeout: 90000 }, async t => {
  const { work, files, marker } = await fixture(t);
  const state = doc();
  const installed = [];
  let interruption = true;
  let lost = true;
  let failure;
  let identities = 0;
  let exchanges = 0;
  let visible;
  let elapsed = 0;
  let visibleAt = 0;
  let confirming = false;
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
      if (path === "/-/npm/v1/oidc/token/exchange/package/" + name) {
        assert.equal(request.method, "POST");
        assert.equal(request.headers.authorization, "Bearer identity-only");
        exchanges++;
        return response.end('{"token":"offline-only"}');
      }
      assert.equal(path, "/" + name);
      if (request.method === "GET") {
        if (confirming) {
          assert.equal(url.searchParams.get("write"), "true");
          assert.equal(request.headers.authorization, undefined);
          assert.equal(request.headers["cache-control"], "no-cache");
          if (elapsed < visibleAt) return response.end(visible);
        }
        return response.end(JSON.stringify(state));
      }
      assert.equal(request.method, "PUT");
      assert.equal(request.headers.authorization, "Bearer offline-only");
      const chunks = [];
      for await (const data of request) chunks.push(data);
      const body = JSON.parse(Buffer.concat(chunks));
      const file = files[installed.length];
      assert.equal(body.name, name);
      assert.equal(state.versions[file.version], undefined);
      assert.deepEqual(body["dist-tags"], { [file.tag]:file.version });
      const manifest = body.versions[file.version];
      assert.equal(manifest.dist.integrity, file.integrity);
      assert.deepEqual(Buffer.from(Object.values(body._attachments)[0].data, "base64"), readFileSync(file.path));
      if (installed.length === 2 && interruption) {
        response.statusCode = 503;
        const error = "private-registry-text Bearer private-token " + "x".repeat(4096);
        return response.end(JSON.stringify({ error }));
      }
      visible = JSON.stringify(state);
      // The first public carrier took nearly three minutes to appear.
      visibleAt = elapsed + (installed.length === 0 ? 180_000 : 3000);
      state.versions[file.version] = manifest;
      state["dist-tags"][file.tag] = file.version;
      installed.push(file.version);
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
  const send = async entry => {
    const result = await client(base, work, entry, github(base));
    if (failure) throw failure;
    return result;
  };
  const read = async () => {
    confirming = true;
    try {
      const registry = await publicMetadata(base);
      if (failure) throw failure;
      return registry;
    } finally {
      confirming = false;
    }
  };
  const retry = delay => { elapsed += delay; };
  await assert.rejects(reconcile(version, files, read, send, retry), error => {
    assert.match(error.message, /exit 1.*E503/);
    assert.doesNotMatch(error.message, /publisher setup|private|Bearer|request-only|identity-only|offline-only/);
    return true;
  });
  assert.equal(elapsed, 180_000 + 3000 + 15_000);
  assert.equal(installed.length, 2);
  assert.equal(state["dist-tags"].latest, previous);
  interruption = false;
  await reconcile(version, files, read, send, retry);
  assert.equal(lost, false);
  assert.deepEqual(installed, files.map(file => file.version));
  assert.equal(state["dist-tags"].latest, version);
  await reconcile(version, files, read, assert.fail);
  assert.equal(identities, files.length + 1);
  assert.equal(exchanges, identities);
  assert.equal(existsSync(join(work, "user.npmrc")), false);
  assert.equal(existsSync(marker), false);
  state.versions["2.0.0"] = { name, version: "2.0.0" };
  state["dist-tags"].latest = "2.0.0";
  await assert.rejects(reconcile(version, files, read, assert.fail), /newer/);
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
    if (request.method === "GET") return response.end(JSON.stringify(doc()));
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
  await assert.rejects(reconcile(version, files, doc,
    entry => client(base, work, entry, github(base), 5000), () => {}), error => {
    assert.equal(put, true);
    assert.match(error.message, /exit 1.*E403.*trusted npm publisher/);
    assert.doesNotMatch(error.message, /Bearer|request-only|identity-only|offline-only|private-auth|127\.0\.0\.1/);
    return true;
  });
});
