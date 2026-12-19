import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { atomicJson } from './core.mjs';

const SERVER_NAME = 'revit-bridge';

function homeDir() {
  return process.env.USERPROFILE || os.homedir();
}

function appDataDir() {
  return process.env.APPDATA || path.join(homeDir(), 'AppData', 'Roaming');
}

export function defaultClients(env = process.env) {
  const home = env.USERPROFILE || os.homedir();
  const appData = env.APPDATA || path.join(home, 'AppData', 'Roaming');
  return [
    {
      id: 'claude-desktop',
      name: 'Claude Desktop',
      format: 'json',
      configPath: path.join(appData, 'Claude', 'claude_desktop_config.json'),
      detectPath: path.join(appData, 'Claude')
    },
    {
      id: 'claude-code',
      name: 'Claude Code',
      format: 'json',
      configPath: path.join(home, '.claude.json'),
      detectPath: path.join(home, '.claude')
    },
    {
      id: 'codex',
      name: 'Codex CLI',
      format: 'toml',
      configPath: path.join(home, '.codex', 'config.toml'),
      detectPath: path.join(home, '.codex')
    },
    {
      id: 'cursor',
      name: 'Cursor',
      format: 'json',
      configPath: path.join(home, '.cursor', 'mcp.json'),
      detectPath: path.join(home, '.cursor')
    }
  ];
}

async function exists(p) {
  try { await fs.access(p); return true; } catch { return false; }
}

function matchesServer(entry, serverScript) {
  if (!entry || typeof entry !== 'object') return false;
  const args = Array.isArray(entry.args) ? entry.args : [];
  const normTarget = path.resolve(serverScript).toLowerCase();
  return args.some(a => typeof a === 'string' && path.resolve(a).toLowerCase() === normTarget);
}

async function isJsonConnected(configPath, serverScript) {
  try {
    const data = JSON.parse((await fs.readFile(configPath, 'utf8')).replace(/^\uFEFF/, ''));
    const servers = data?.mcpServers;
    if (!servers || typeof servers !== 'object') return false;
    return Object.values(servers).some(v => matchesServer(v, serverScript));
  } catch {
    return false;
  }
}

function escapeTomlString(value) {
  return String(value).replace(/\\/g, '/').replace(/"/g, '\\"');
}

function tomlSectionRegex(name) {
  return new RegExp(`(^|\\r?\\n)\\[mcp_servers\\.${name}\\][\\s\\S]*?(?=\\r?\\n\\[|$)`);
}

async function isTomlConnected(configPath, serverScript) {
  try {
    const text = await fs.readFile(configPath, 'utf8');
    const norm = path.resolve(serverScript).replace(/\\/g, '/').toLowerCase();
    return text.replace(/\\/g, '/').toLowerCase().includes(norm);
  } catch {
    return false;
  }
}

export async function listClients(serverScript, clients = defaultClients()) {
  const out = [];
  for (const c of clients) {
    const detected = (await exists(c.detectPath)) || (await exists(c.configPath));
    const connected = c.format === 'toml'
      ? await isTomlConnected(c.configPath, serverScript)
      : await isJsonConnected(c.configPath, serverScript);
    out.push({ id: c.id, name: c.name, format: c.format, detected, connected, configPath: c.configPath });
  }
  return { serverPath: path.resolve(serverScript), clients: out };
}

async function backupFile(file) {
  if (!(await exists(file))) return null;
  const bak = `${file}.bak-${Date.now()}`;
  await fs.copyFile(file, bak);
  return bak;
}

export async function connectClient(clientId, serverScript, { toolset = 'code', serverName = SERVER_NAME, clients = defaultClients() } = {}) {
  const client = clients.find(c => c.id === clientId);
  if (!client) throw new Error(`Unknown client: ${clientId}. Expected one of: ${clients.map(c => c.id).join(', ')}`);
  if (!['code', 'full'].includes(toolset)) throw new Error('toolset must be code or full');

  const resolvedServer = path.resolve(serverScript);
  await fs.mkdir(path.dirname(client.configPath), { recursive: true });
  const backup = await backupFile(client.configPath);

  if (client.format === 'json') {
    let data = {};
    if (await exists(client.configPath)) {
      data = JSON.parse((await fs.readFile(client.configPath, 'utf8')).replace(/^\uFEFF/, ''));
    }
    if (!data.mcpServers || typeof data.mcpServers !== 'object') data.mcpServers = {};
    const env = toolset === 'full' ? { REVIT_BRIDGE_TOOLSET: 'full' } : {};
    data.mcpServers[serverName] = {
      command: 'node',
      args: [resolvedServer],
      ...(Object.keys(env).length ? { env } : {})
    };
    await atomicJson(client.configPath, data);
    return { connected: true, client: client.id, configPath: client.configPath, serverName, toolset, backup };
  }

  let text = (await exists(client.configPath)) ? await fs.readFile(client.configPath, 'utf8') : '';
  const blockLines = [
    `[mcp_servers.${serverName}]`,
    'command = "node"',
    `args = ["${escapeTomlString(resolvedServer)}"]`
  ];
  if (toolset === 'full') blockLines.push('env = { REVIT_BRIDGE_TOOLSET = "full" }');
  const block = blockLines.join('\n');

  const re = tomlSectionRegex(serverName);
  if (re.test(text)) {
    text = text.replace(re, (_, prefix) => `${prefix}${block}`);
  } else {
    text = `${text.trimEnd()}${text.trim() ? '\n\n' : ''}${block}\n`;
  }
  await fs.writeFile(client.configPath, text, 'utf8');
  return { connected: true, client: client.id, configPath: client.configPath, serverName, toolset, backup };
}

export async function disconnectClient(clientId, serverScript, { serverName = SERVER_NAME, clients = defaultClients() } = {}) {
  const client = clients.find(c => c.id === clientId);
  if (!client) throw new Error(`Unknown client: ${clientId}`);
  if (!(await exists(client.configPath))) return { disconnected: true, changed: false, client: client.id };
  const backup = await backupFile(client.configPath);

  if (client.format === 'json') {
    const data = JSON.parse((await fs.readFile(client.configPath, 'utf8')).replace(/^\uFEFF/, ''));
    let changed = false;
    if (data?.mcpServers && typeof data.mcpServers === 'object') {
      for (const [k, v] of Object.entries(data.mcpServers)) {
        if (k === serverName || matchesServer(v, serverScript)) {
          delete data.mcpServers[k];
          changed = true;
        }
      }
    }
    if (changed) await atomicJson(client.configPath, data);
    return { disconnected: true, changed, client: client.id, configPath: client.configPath, backup };
  }

  const orig = await fs.readFile(client.configPath, 'utf8');
  let next = orig;
  for (const key of [serverName, 'revit-workspace']) {
    next = next.replace(tomlSectionRegex(key), '');
  }
  const changed = next !== orig;
  if (changed) await fs.writeFile(client.configPath, `${next.trimEnd()}\n`, 'utf8');
  return { disconnected: true, changed, client: client.id, configPath: client.configPath, backup };
}

async function main() {
  const argv = process.argv.slice(2);
  const root = path.dirname(fileURLToPath(import.meta.url));
  const serverScript = path.join(root, 'server.mjs');
  const jsonMode = argv.includes('--json');
  const toolsetIdx = argv.indexOf('--toolset');
  const toolset = toolsetIdx >= 0 ? argv[toolsetIdx + 1] : 'code';

  let result;
  const connectIdx = argv.indexOf('--connect');
  const disconnectIdx = argv.indexOf('--disconnect');
  if (connectIdx >= 0 && argv[connectIdx + 1]) {
    result = await connectClient(argv[connectIdx + 1], serverScript, { toolset });
  } else if (disconnectIdx >= 0 && argv[disconnectIdx + 1]) {
    result = await disconnectClient(argv[disconnectIdx + 1], serverScript);
  } else {
    result = await listClients(serverScript);
  }

  if (jsonMode) {
    console.log(JSON.stringify(result, null, 2));
  } else if (result.clients) {
    console.log(`Revit Bridge server: ${result.serverPath}`);
    for (const c of result.clients) {
      const state = c.connected ? 'CONNECTED' : (c.detected ? 'detected' : 'not found');
      console.log(`  - ${c.id.padEnd(15)} ${c.name.padEnd(16)} [${state}] ${c.configPath}`);
    }
  } else {
    console.log(JSON.stringify(result, null, 2));
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch(err => { console.error(err.message); process.exit(1); });
}
