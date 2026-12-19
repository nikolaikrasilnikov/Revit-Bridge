import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { randomUUID } from 'node:crypto';
import { Manager, atomicJson } from '../core.mjs';
import { pipeAddress, pipeRequest, pipeWake, pipeWaitResult } from '../pipe.mjs';
import { SavedToolsStore } from '../saved-tools.mjs';
import { connectClient, disconnectClient, listClients } from '../connect-ai.mjs';

async function mkEnv(t, capabilities = {}) {
  // Windows TEMP can use an 8.3 short alias (e.g. RUNNER~1); canonicalize so containment checks match.
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'revit-v09-')));
  t.after(() => fs.rm(root, { recursive: true, force: true }));
  const workspaceRoot = path.join(root, 'WORK');
  const stateRoot = path.join(root, 'state');
  await fs.mkdir(workspaceRoot, { recursive: true });
  await fs.mkdir(stateRoot, { recursive: true });
  const config = { workspaceRoot, stateRoot, autodeskRoot: root, supportedVersions: ['2025'] };
  const manager = new Manager(config, root);
  const sessionId = randomUUID();
  const sdir = path.join(stateRoot, 'sessions', sessionId);
  for (const sub of ['pending', 'running', 'results', 'submitted', 'claims']) {
    await fs.mkdir(path.join(sdir, sub), { recursive: true });
  }
  const session = {
    sessionId,
    pid: process.pid,
    version: '2025',
    startedUtc: new Date().toISOString(),
    heartbeatUtc: new Date().toISOString(),
    bridgeVersion: '0.9.0',
    capabilities: {
      atomicJobClaims: true,
      guardedExecution: true,
      protectedQueries: true,
      backgroundOpen: true,
      viewCapture: true,
      namedPipe: false,
      ...capabilities
    }
  };
  await atomicJson(path.join(sdir, 'session.json'), session);
  return { root, workspaceRoot, stateRoot, config, manager, sessionId, sdir, session };
}

test('Named pipe client handles hello, wake, and instant push wait', async t => {
  const pipeName = `RevitBridgeTest_${process.pid}_${Date.now()}`;
  const sessionId = randomUUID();
  const jobId = randomUUID();
  let woken = false;
  const server = net.createServer(socket => {
    let buf = '';
    socket.setEncoding('utf8');
    socket.on('data', chunk => {
      buf += chunk;
      const nl = buf.indexOf('\n');
      if (nl === -1) return;
      const req = JSON.parse(buf.slice(0, nl));
      if (req.op === 'wake' && req.sessionId === sessionId) {
        woken = true;
        socket.end(JSON.stringify({ ok: true, woken: true }) + '\n');
      } else if (req.op === 'wait' && req.jobId === jobId) {
        setTimeout(() => {
          socket.end(JSON.stringify({ ok: true, done: true, result: { sessionId, jobId, status: 'completed', result: { fast: true } } }) + '\n');
        }, 25);
      } else {
        socket.end(JSON.stringify({ ok: true, protocol: 'pipe/1' }) + '\n');
      }
    });
  });
  await new Promise(resolve => server.listen(pipeAddress(pipeName), resolve));
  t.after(() => new Promise(resolve => server.close(resolve)));

  const hello = await pipeRequest(pipeName, { op: 'hello' }, 1000);
  assert.equal(hello.protocol, 'pipe/1');
  assert.equal(await pipeWake({ pipeName, sessionId }), true);
  assert.equal(woken, true);

  const started = Date.now();
  const pushed = await pipeWaitResult({ pipeName, sessionId }, jobId, 2000);
  const elapsed = Date.now() - started;
  assert.equal(pushed.status, 'completed');
  assert.equal(pushed.result.fast, true);
  assert.ok(elapsed < 1000, `Expected fast pipe push, got ${elapsed}ms`);

  // Non-existent pipe falls back gracefully to false / null.
  assert.equal(await pipeWake({ pipeName: 'MissingPipe_999999', sessionId }), false);
  assert.equal(await pipeWaitResult({ pipeName: 'MissingPipe_999999', sessionId }, jobId, 200), null);
});

test('Workstation read-only lock blocks writes while allowing queries and view capture', async t => {
  const { manager, sessionId } = await mkEnv(t);
  const docId = randomUUID();
  assert.equal((await manager.getReadOnly()).readOnly, false);

  await manager.setReadOnly(true, 'audit freeze');
  assert.equal((await manager.getReadOnly()).readOnly, true);

  await assert.rejects(
    manager.submit(sessionId, 'execute_code', { documentId: docId, code: 'return 1;', transactionMode: 'transaction' }),
    /read-only lock/i
  );
  await assert.rejects(
    manager.submit(sessionId, 'save_model', { documentId: docId, expectedPath: '', authorizeSave: true }),
    /read-only lock/i
  );

  // Read-only query and capture_view remain permitted.
  const q = await manager.submit(sessionId, 'execute_code', { documentId: docId, code: 'return 1;', transactionMode: 'query' });
  assert.equal(q.status, 'queued');
  const cap = await manager.submit(sessionId, 'capture_view', { documentId: docId, pixelSize: 1280 });
  assert.equal(cap.status, 'queued');

  await manager.setReadOnly(false);
  const w = await manager.submit(sessionId, 'execute_code', { documentId: docId, code: 'return 1;', transactionMode: 'transaction' });
  assert.equal(w.status, 'queued');
});

test('capture_view requires bridge 0.9.0 viewCapture capability', async t => {
  const { manager, sessionId } = await mkEnv(t, { viewCapture: false });
  await assert.rejects(
    manager.submit(sessionId, 'capture_view', { documentId: randomUUID() }),
    /bridge 0\.9\.0/i
  );
});

test('SavedToolsStore saves, runs through guarded execute_code, exports and imports .mcptools.json packs', async t => {
  const { config, workspaceRoot, manager, sessionId } = await mkEnv(t);
  const store = new SavedToolsStore(config);
  const docId = randomUUID();

  const saved = await store.save({
    name: 'count_walls',
    title: 'Count Walls',
    description: 'Count all wall instances',
    code: 'return new FilteredElementCollector(document).OfClass(typeof(Wall)).GetElementCount();',
    transactionMode: 'query'
  });
  assert.equal(saved.saved, true);
  assert.equal(saved.tool.revision, 1);

  const list = await store.list({ query: 'wall' });
  assert.equal(list.total, 1);
  assert.equal(list.tools[0].name, 'count_walls');

  const queued = await store.run(manager, { sessionId, documentId: docId, name: 'count_walls' });
  assert.equal(queued.status, 'queued');
  assert.equal(queued.toolName, 'count_walls');
  assert.equal(queued.transactionMode, 'query');

  const packRel = 'qa.mcptools.json';
  const exported = await store.exportPack({ packName: 'qa-pack', toolNames: ['count_walls'], path: packRel });
  assert.equal(exported.exported, true);
  assert.equal(exported.toolCount, 1);

  // Reject path escape and wrong extension.
  await assert.rejects(store.exportPack({ packName: 'bad', path: '../escape.mcptools.json' }), /workspaceRoot/i);
  await assert.rejects(store.exportPack({ packName: 'bad', path: 'notapack.json' }), /\.mcptools\.json/i);

  await store.remove('count_walls');
  assert.equal((await store.list()).total, 0);

  const imported = await store.importPack({ path: path.join(workspaceRoot, packRel) });
  assert.deepEqual(imported.importedTools, ['count_walls']);
  assert.equal((await store.list({ pack: 'qa-pack' })).total, 1);
});

test('connect-ai lists, connects, and disconnects JSON and TOML MCP clients cleanly', async t => {
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'revit-connect-')));
  t.after(() => fs.rm(root, { recursive: true, force: true }));
  const serverScript = path.join(root, 'server.mjs');
  await fs.writeFile(serverScript, '// stub');

  const clients = [
    { id: 'claude-desktop', name: 'Claude Desktop', format: 'json', configPath: path.join(root, 'Claude', 'claude_desktop_config.json'), detectPath: path.join(root, 'Claude') },
    { id: 'codex', name: 'Codex CLI', format: 'toml', configPath: path.join(root, '.codex', 'config.toml'), detectPath: path.join(root, '.codex') }
  ];
  await fs.mkdir(path.join(root, 'Claude'), { recursive: true });
  await fs.mkdir(path.join(root, '.codex'), { recursive: true });
  await fs.writeFile(clients[1].configPath, 'model = "gpt-5"\n', 'utf8');

  const before = await listClients(serverScript, clients);
  assert.equal(before.clients.every(c => c.detected && !c.connected), true);

  await connectClient('claude-desktop', serverScript, { clients });
  await connectClient('codex', serverScript, { clients });
  const after = await listClients(serverScript, clients);
  assert.equal(after.clients.every(c => c.connected), true);

  const tomlText = await fs.readFile(clients[1].configPath, 'utf8');
  assert.match(tomlText, /\[mcp_servers\.revit-bridge\]/);
  assert.match(tomlText, /model = "gpt-5"/);

  await disconnectClient('claude-desktop', serverScript, { clients });
  await disconnectClient('codex', serverScript, { clients });
  const finalState = await listClients(serverScript, clients);
  assert.equal(finalState.clients.every(c => !c.connected), true);
});
