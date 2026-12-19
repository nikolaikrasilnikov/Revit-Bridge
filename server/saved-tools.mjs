import fs from 'node:fs/promises';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { atomicJson, inside, readJson } from './core.mjs';
import { references } from './safety.mjs';
import { warningAuthorization } from './warning-policy.mjs';

const NAME_RE = /^[a-z0-9][a-z0-9_-]{1,63}$/;

function sha256(text) {
  return createHash('sha256').update(text, 'utf8').digest('hex');
}

async function resolvePackPath(workspaceRoot, inputPath, { mustExist = false, overwrite = false } = {}) {
  if (!inputPath || typeof inputPath !== 'string') throw new Error('Pack path is required');
  const root = await fs.realpath(workspaceRoot);
  const candidate = path.resolve(root, inputPath);
  if (!inside(root, candidate)) throw new Error('Pack path must be inside workspaceRoot');
  if (!/\.mcptools\.json$/i.test(candidate)) throw new Error('Pack file must end with .mcptools.json');

  const parent = path.dirname(candidate);
  const realParent = await fs.realpath(parent).catch(() => { throw new Error('Pack parent directory must exist'); });
  if (!inside(root, realParent)) throw new Error('Pack parent escapes workspaceRoot');

  let cur = root;
  for (const seg of path.relative(root, realParent).split(path.sep).filter(Boolean)) {
    cur = path.join(cur, seg);
    if ((await fs.lstat(cur)).isSymbolicLink()) throw new Error('Links and junctions are not allowed');
  }

  const finalPath = path.join(realParent, path.basename(candidate));
  let exists = false;
  try {
    const st = await fs.lstat(finalPath);
    if (st.isSymbolicLink()) throw new Error('Links and junctions are not allowed');
    exists = st.isFile();
  } catch (err) {
    if (err.code !== 'ENOENT') throw err;
  }

  if (mustExist && !exists) throw new Error('Pack file does not exist');
  if (!mustExist && exists && !overwrite) throw new Error('Pack destination exists; overwrite was not authorized');
  return finalPath;
}

function normalizeToolInput(input, existing = null) {
  if (!input || typeof input !== 'object') throw new Error('Tool definition is required');
  const name = String(input.name ?? '').trim().toLowerCase();
  if (!NAME_RE.test(name)) throw new Error('Tool name must match ^[a-z0-9][a-z0-9_-]{1,63}$');
  const title = String(input.title ?? name).trim().slice(0, 80) || name;
  const description = String(input.description ?? '').trim().slice(0, 500);
  const code = String(input.code ?? '');
  if (!code.trim() || code.length > 200000) throw new Error('Tool code must be 1..200000 characters');
  const transactionMode = input.transactionMode ?? 'query';
  if (!['query', 'transaction', 'preview'].includes(transactionMode)) {
    throw new Error('transactionMode must be query, transaction, or preview');
  }
  const parameters = Array.isArray(input.parameters)
    ? input.parameters.slice(0, 32).map(p => ({
        name: String(p?.name ?? '').trim().slice(0, 64),
        description: String(p?.description ?? '').trim().slice(0, 200),
        defaultValue: p?.defaultValue != null ? String(p.defaultValue).slice(0, 500) : ''
      })).filter(p => p.name)
    : [];
  const pack = input.pack ? String(input.pack).trim().slice(0, 64) : null;
  const showOnRibbon = input.showOnRibbon !== false;
  const hash = sha256(code);
  const now = new Date().toISOString();
  const revision = existing ? (existing.sha256 === hash ? (existing.revision ?? 1) : (existing.revision ?? 1) + 1) : 1;
  return {
    name,
    title,
    description,
    code,
    transactionMode,
    parameters,
    pack,
    showOnRibbon,
    sha256: hash,
    revision,
    createdUtc: existing?.createdUtc ?? now,
    updatedUtc: now
  };
}

export class SavedToolsStore {
  constructor(config) {
    this.config = config;
  }

  libraryPath() {
    return path.join(this.config.stateRoot, 'tools', 'library.json');
  }

  async load() {
    try {
      const data = await readJson(this.libraryPath());
      if (data && Array.isArray(data.tools)) return data;
    } catch (err) {
      if (err.code !== 'ENOENT') throw err;
    }
    return { schemaVersion: 1, tools: [] };
  }

  async persist(library) {
    await fs.mkdir(path.dirname(this.libraryPath()), { recursive: true });
    await atomicJson(this.libraryPath(), { schemaVersion: 1, updatedUtc: new Date().toISOString(), tools: library.tools });
  }

  async list({ query = '', pack = '' } = {}) {
    const lib = await this.load();
    const terms = String(query || '').toLowerCase().split(/\s+/).filter(Boolean);
    const packFilter = String(pack || '').trim().toLowerCase();
    const filtered = lib.tools.filter(t => {
      if (packFilter && (t.pack || '').toLowerCase() !== packFilter) return false;
      if (!terms.length) return true;
      const hay = `${t.name} ${t.title} ${t.description} ${t.pack || ''}`.toLowerCase();
      return terms.every(q => hay.includes(q));
    });
    return {
      total: filtered.length,
      libraryPath: this.libraryPath(),
      tools: filtered.map(({ code, ...meta }) => ({ ...meta, codeLength: code.length }))
    };
  }

  async get(name) {
    const key = String(name ?? '').trim().toLowerCase();
    const lib = await this.load();
    const found = lib.tools.find(t => t.name === key);
    if (!found) throw new Error(`Saved tool not found: ${key}`);
    return found;
  }

  async save(input) {
    const lib = await this.load();
    const key = String(input?.name ?? '').trim().toLowerCase();
    const index = lib.tools.findIndex(t => t.name === key);
    const existing = index >= 0 ? lib.tools[index] : null;
    const normalized = normalizeToolInput(input, existing);
    if (index >= 0) lib.tools[index] = normalized;
    else lib.tools.push(normalized);
    lib.tools.sort((a, b) => a.name.localeCompare(b.name));
    await this.persist(lib);
    const { code, ...meta } = normalized;
    return { saved: true, updated: Boolean(existing), tool: { ...meta, codeLength: code.length } };
  }

  async remove(name) {
    const key = String(name ?? '').trim().toLowerCase();
    const lib = await this.load();
    const before = lib.tools.length;
    lib.tools = lib.tools.filter(t => t.name !== key);
    if (lib.tools.length === before) throw new Error(`Saved tool not found: ${key}`);
    await this.persist(lib);
    return { deleted: true, name: key, remaining: lib.tools.length };
  }

  async exportPack({ packName, description = '', toolNames = [], path: outputPath, overwrite = false }) {
    const cleanPack = String(packName ?? '').trim();
    if (!cleanPack || cleanPack.length > 64) throw new Error('packName (1..64 chars) is required');
    const dest = await resolvePackPath(this.config.workspaceRoot, outputPath, { mustExist: false, overwrite });
    const lib = await this.load();
    const selected = toolNames.length
      ? toolNames.map(n => {
          const found = lib.tools.find(t => t.name === String(n).trim().toLowerCase());
          if (!found) throw new Error(`Saved tool not found for export: ${n}`);
          return found;
        })
      : lib.tools;
    if (!selected.length) throw new Error('No saved tools available to export');
    const pack = {
      format: 'revit-bridge-mcptools',
      schemaVersion: 1,
      packName: cleanPack,
      description: String(description || '').trim().slice(0, 500),
      exportedUtc: new Date().toISOString(),
      tools: selected.map(t => ({
        name: t.name,
        title: t.title,
        description: t.description,
        transactionMode: t.transactionMode,
        parameters: t.parameters ?? [],
        showOnRibbon: t.showOnRibbon !== false,
        code: t.code,
        sha256: t.sha256
      }))
    };
    await atomicJson(dest, pack);
    return { exported: true, path: dest, packName: cleanPack, toolCount: pack.tools.length };
  }

  async importPack({ path: inputPath, overwrite = false }) {
    const src = await resolvePackPath(this.config.workspaceRoot, inputPath, { mustExist: true });
    const raw = await readJson(src);
    if (!raw || !Array.isArray(raw.tools) || !raw.tools.length) {
      throw new Error('Invalid .mcptools.json pack: expected a non-empty tools array');
    }
    const packName = String(raw.packName || path.basename(src, '.mcptools.json')).trim().slice(0, 64);
    const lib = await this.load();
    const imported = [];
    const skipped = [];
    for (const item of raw.tools) {
      const key = String(item?.name ?? '').trim().toLowerCase();
      const idx = lib.tools.findIndex(t => t.name === key);
      if (idx >= 0 && !overwrite) {
        skipped.push(key);
        continue;
      }
      const normalized = normalizeToolInput({ ...item, pack: packName }, idx >= 0 ? lib.tools[idx] : null);
      if (idx >= 0) lib.tools[idx] = normalized;
      else lib.tools.push(normalized);
      imported.push(normalized.name);
    }
    lib.tools.sort((a, b) => a.name.localeCompare(b.name));
    await this.persist(lib);
    return {
      imported: true,
      packName,
      sourcePath: src,
      importedTools: imported,
      skippedTools: skipped,
      note: 'Imported tools are stored only and never executed during import.'
    };
  }

  async run(manager, args) {
    const tool = await this.get(args.name);
    const mode = args.transactionMode ?? tool.transactionMode;
    const session = await manager.requireSession(args.sessionId);
    if (!session.capabilities?.guardedExecution) {
      throw new Error('Protected scripts require bridge 0.4.0+; restart the upgraded Revit worker');
    }
    const authorization = warningAuthorization(args, mode, session);
    const params = Array.isArray(args.parameters) && args.parameters.length
      ? args.parameters
      : (tool.parameters ?? []).map(p => p.defaultValue ?? '');
    const queued = await manager.submit(args.sessionId, 'execute_code', {
      documentId: args.documentId,
      code: tool.code,
      parameters: params,
      transactionMode: mode,
      workflowId: args.workflowId,
      preserveElements: references(args.preserveElements),
      ...authorization
    }, args.requestId);
    return { ...queued, toolName: tool.name, toolRevision: tool.revision, transactionMode: mode };
  }
}
