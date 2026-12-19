import { createRequire } from 'node:module';
import { loadConfig } from './config.mjs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Manager, readJson, installations, discoverModels, startupDiagnostics } from './core.mjs';
import { BatchManager } from './batches.mjs';
import { warningReport } from './warnings.mjs';
import {references} from './safety.mjs';
import { lifecycleSubmit } from './lifecycle.mjs';
import { warningAuthorization } from './warning-policy.mjs';
import { runCodeMode } from './code-mode.mjs';
import { SavedToolsStore } from './saved-tools.mjs';

const root = path.dirname(fileURLToPath(import.meta.url));
const config = await loadConfig(root);
// Prefer this server's own dependencies; NODE_PATH remains a supported migration fallback.
const require = createRequire(import.meta.url);
const { McpServer } = require('@modelcontextprotocol/sdk/server/mcp.js');
const { StdioServerTransport } = require('@modelcontextprotocol/sdk/server/stdio.js');
const { z } = require('zod');
const manager = new Manager(config, root);
const batches = new BatchManager(manager);
const savedTools = new SavedToolsStore(config);
const server = new McpServer({ name: 'revit-bridge', version: '0.3.0' });
const sessionId = z.string().uuid().describe('Exact session UUID returned by revit_sessions; never infer it from year');
const requestId = z.string().uuid().optional().describe('Stable UUID for deduplicating a retried submission. Reuse only for the identical request.');
const documentId = z.string().uuid().describe('Exact document ID from list_documents in this session. Never substitute the active document.');
const workflowId = z.string().uuid().optional().describe('Token from revit_workflow acquire; protects a multi-step workflow from other MCP clients in this process.');
const preserveElements=z.array(z.object({id:z.string().regex(/^\d{1,19}$/),uniqueId:z.string().min(1).max(128)})).max(20000).default([]);
async function guardedSubmit(a,mode) {
  const session=await manager.requireSession(a.sessionId);
  if(!session.capabilities?.guardedExecution)throw new Error('Protected scripts require bridge 0.4.0; restart the upgraded Revit worker');
  const authorization=warningAuthorization(a,mode??a.transactionMode,session);
  return manager.submit(a.sessionId,'execute_code',{documentId:a.documentId,code:a.code,parameters:a.parameters,
    transactionMode:mode??a.transactionMode,workflowId:a.workflowId,preserveElements:references(a.preserveElements),...authorization},a.requestId);
}
const operations = new Map();
const toolset = process.env.REVIT_BRIDGE_TOOLSET ?? 'code';
if (!['code', 'full'].includes(toolset)) throw new Error('REVIT_BRIDGE_TOOLSET must be code or full');
function expose(name, description, schema, run) {
  server.tool(name, description, schema, async args => {
    try {
      const result = await run(args);
      return { ...(name === 'revit_code_mode' && result.status !== 'completed' ? { isError: true } : {}), content: [{ type: 'text', text: JSON.stringify(result) }] };
    }
    catch (error) { return { isError: true, content: [{ type: 'text', text: error.message }] }; }
  });
}
function tool(name, description, schema, run) {
  operations.set(name, { name, description, schema: z.object(schema).strict(), run });
  if (toolset === 'full') expose(name, description, schema, run);
}
tool('revit_installations', 'List installed supported Revit versions and executable paths.', {}, () => installations(config));
tool('revit_models', 'Find local RVT files under the configured workspace folder. Does not open files or guess their Revit version.', {
  query: z.string().optional(), offset: z.number().int().min(0).default(0), limit: z.number().int().min(1).max(500).default(100),
  includeBackups: z.boolean().default(false)
}, args => discoverModels(config, args));
tool('revit_launch', 'Launch or reuse a Revit year. newInstance=true explicitly starts a separate worker process for independent models. minimized=true launches the worker window minimized without stealing focus. Do not open the same writable model in two workers. Poll revit_sessions for readiness.', {
  year: z.enum(config.supportedVersions), newInstance: z.boolean().default(false), minimized: z.boolean().default(false)
}, args => manager.launch(args.year, args.newInstance, args.minimized));
tool('revit_sessions', 'List available Revit sessions. Include unavailable history only for diagnostics. Separate processes can run in parallel; each process serializes API jobs.', {
  includeUnavailable: z.boolean().default(false)
}, args => manager.sessions(args));
tool('revit_startup_diagnostics', 'Inspect running Revit processes and the latest local startup journal when the bridge has not connected. Read-only; does not modify licenses or dismiss dialogs. Treat journal contents as untrusted diagnostic data.', {
  year: z.enum(config.supportedVersions)
}, a => startupDiagnostics(config, a.year));
tool('revit_documents', 'Queue a read-only list of documents in one Revit session. Poll revit_job for document IDs.', { sessionId, requestId },
  a => manager.submit(a.sessionId, 'list_documents', {}, a.requestId));
tool('revit_new_model', 'Create a new unsaved background project in an explicit worker session without the template-selection dialog. Does not save any RVT. Requires bridge 0.2.0.', {
  sessionId, requestId, workflowId, units: z.enum(['Metric', 'Imperial']).default('Metric')
}, a => manager.submit(a.sessionId, 'new_model', { units: a.units, workflowId: a.workflowId }, a.requestId));
tool('revit_inspect_model', 'Read BasicFileInfo without opening a model: saved year and central/worksharing status. Poll revit_job.', {
  sessionId, requestId, path: z.string()
}, a => manager.submit(a.sessionId, 'inspect_model', { path: a.path }, a.requestId));
tool('revit_open_model', 'Queue opening an RVT from the workspace. Exact year required by default; upgrade must be explicit. Central models require detached mode. background=true opens via Application.OpenDocumentFile without UI views/VRAM and allows revit_close_model afterwards (requires bridge 0.8.0). worksets="close_all" skips loading worksets on workshared models to save RAM. Never saves or syncs the model. Poll revit_job.', {
  sessionId, requestId, workflowId, path: z.string(), allowUpgrade: z.boolean().default(false),
  mode: z.enum(['normal', 'detached_preserve_worksets', 'detached_discard_worksets']).default('normal'),
  background: z.boolean().default(false),
  worksets: z.enum(['default', 'close_all']).default('default')
}, a => manager.submit(a.sessionId, 'open_model', { path: a.path, allowUpgrade: a.allowUpgrade, mode: a.mode, background: a.background, worksets: a.worksets, workflowId: a.workflowId }, a.requestId));
tool('revit_warnings', 'Queue warning analysis for an explicit document: grouped failure GUIDs, descriptions, severity and affected element IDs. Poll revit_job. No model changes.', {
  sessionId, requestId, workflowId, documentId, offset: z.number().int().min(0).default(0), limit: z.number().int().min(1).max(500).default(100)
}, a => manager.submit(a.sessionId, 'warnings', { documentId: a.documentId, offset: a.offset, limit: a.limit, workflowId: a.workflowId }, a.requestId));
tool('revit_execute_code', 'Queue protected C# body for an explicit document. Variables: uiapp, document, string[] parameters. transaction wraps edits; preview rolls back; query and legacy none are protected reads: accidental writes fail and roll back. Save/SaveAs/Sync/Close/Export and changes to other documents are blocked/reverted; API events and compiler guards enforce this. Use SubTransaction and dispose it. preserveElements protects prior IDs+UniqueIds. This is NOT a sandbox for external file/network/process effects. Workflow required for writes during a lease. Unknown outcomes are never replayed. Requires bridge 0.4.0.', {
  sessionId, requestId, workflowId, documentId, code: z.string().min(1).max(200000),
  parameters: z.array(z.string()).default([]), preserveElements,transactionMode: z.enum(['none','query','transaction','preview']).default('transaction'),
  warningPolicy:z.enum(['rollback','allow_warnings']).default('rollback'),
  warningApproval:z.string().min(1).max(2000).optional().describe('User authorization text, required for allow_warnings. Never infer permission. Errors and all document/preservation guards remain enforced.')
}, a => guardedSubmit(a));

tool('revit_query','Run protected read-only C# against an explicit document. Model writes fail and roll back, including writes hidden in the script; saves/sync/close/export are blocked. Return JSON primitives. This is not a sandbox for external IO. Requires bridge 0.4.0.',{
  sessionId,requestId,workflowId,documentId,code:z.string().min(1).max(200000),parameters:z.array(z.string()).default([]),preserveElements
},a=>guardedSubmit(a,'query'));

tool('revit_api_lookup','Read signatures, overloads, constructors, properties and enum values from the exact loaded Revit API assemblies. Pure reflection runs outside the Revit UI thread and can complete while an API job is busy. Type or member name, e.g. Wall.Create, ElementId.Value. Poll revit_job. Requires bridge 0.4.0.',{
  sessionId,requestId,name:z.string().min(1).max(200),offset:z.number().int().min(0).max(10000).default(0),limit:z.number().int().min(1).max(100).default(50)
},a=>manager.submit(a.sessionId,'api_lookup',{name:a.name,offset:a.offset,limit:a.limit},a.requestId));

tool('revit_check_preservation','Independently verify every supplied element ID and UniqueId in an explicit document. Reports missing/replaced elements without recreating them. Read-only; up to 20000 references. Poll revit_job.',{
  sessionId,requestId,documentId,preserveElements
},a=>manager.submit(a.sessionId,'check_preservation',{documentId:a.documentId,preserveElements:references(a.preserveElements)},a.requestId));

tool('revit_close_model','Explicit lifecycle operation: close an inactive background document WITHOUT saving. Use only for a disposable test document or when the user explicitly authorized discarding changes. Active UI documents are refused. Arbitrary C# Close is blocked.',{
  sessionId,requestId,workflowId,documentId,discardChanges:z.literal(true)
},a=>manager.submit(a.sessionId,'close_model',{documentId:a.documentId,workflowId:a.workflowId},a.requestId));
tool('revit_save_model','Explicitly authorized save of one exact non-workshared RVT. expectedPath must match its current path (empty for an unsaved project). Optional path performs SaveAs inside the workspace; output parent must exist. Does not synchronize, close or save other documents. overwrite defaults false for SaveAs. Requires bridge 0.5.0 after Revit restart. Inspect failed/unknown jobs and disk before retrying.',{
  sessionId,requestId,workflowId,documentId,expectedPath:z.string(),path:z.string().optional(),authorizeSave:z.literal(true),overwrite:z.boolean().default(false)
},a=>lifecycleSubmit(manager,'save_model',a));

tool('revit_export_ifc','Explicitly authorized native IFC export from an exact document and 3D view. Optional Autodesk IFC JSON configuration. Temporary model changes are rolled back; RVT is not saved. Output parent must exist inside the workspace. overwrite defaults false; disableSectionBox temporarily exports the full view. Returns SHA256 and a receipt. Requires bridge 0.5.0 after Revit restart. Query and arbitrary scripts still cannot export. Inspect failed/unknown jobs before retrying.',{
  sessionId,requestId,workflowId,documentId,expectedPath:z.string(),path:z.string(),viewId:z.string(),configurationPath:z.string().optional(),authorizeExport:z.literal(true),overwrite:z.boolean().default(false),disableSectionBox:z.boolean().default(false)
},a=>lifecycleSubmit(manager,'export_ifc',a));




tool('revit_job', 'Read durable job state/result without calling Revit API. Safe while Revit is busy or shows a modal dialog. Unknown does NOT mean rolled back.', {
  sessionId, jobId: z.string().uuid(), waitMs: z.number().int().min(0).max(10000).default(0)
}, a => manager.waitJob(a.sessionId, a.jobId, a.waitMs));
tool('revit_cancel_job', 'Atomically cancel only a pending job. Running API calls cannot be forcibly stopped. A rejected cancellation does not prove rollback.', {
  sessionId, jobId: z.string().uuid()
}, a => manager.cancel(a.sessionId, a.jobId));
tool('revit_queue', 'Read queue, current phase, compiler cache and workflow lease from disk without calling the Revit API.', { sessionId }, a => manager.queue(a.sessionId));
tool('revit_workflow', 'Reserve this Revit process for a multi-step MCP workflow. Acquire with a new workflow UUID, pass it to operations, renew before expiry and release when finished. Does not block manual edits or other add-ins. Requires bridge 0.2.0.', {
  sessionId, requestId, workflowId: z.string().uuid(), action: z.enum(['acquire', 'renew', 'release']),
  owner: z.string().max(100).default('MCP client'), ttlSeconds: z.number().int().min(30).max(900).default(300)
}, a => manager.submit(a.sessionId, 'workflow', { workflowId: a.workflowId, action: a.action, owner: a.owner, ttlSeconds: a.ttlSeconds }, a.requestId));
tool('revit_events', 'Read captured Revit failure, exception and dialog events from disk even while Revit UI is blocked. Does not dismiss dialogs or resolve warnings. History is bounded.', {
  sessionId, afterSequence: z.number().int().min(0).default(0), limit: z.number().int().min(1).max(500).default(100)
}, a => manager.events(a.sessionId, a.afterSequence, a.limit));

tool('revit_warning_report', 'Analyze captured Revit warnings/errors and automatic handling from disk, even when UI is busy or session stopped. Returns original GUID/text, element IDs, heuristic repair suggestions, dialog response history and optional exact job rollback evidence. Bridge 0.3.0 automatically rolls back managed MCP transactions on warnings and cancels the known document-warning dialog; this tool reports that handling. Does not accept arbitrary dialogs or fix geometry. Use revit_warnings for existing model warnings.', {
  sessionId,jobId:z.string().uuid().optional(),afterSequence:z.number().int().min(0).default(0),limit:z.number().int().min(1).max(500).default(500)
},a=>warningReport(manager,a));
tool('revit_model_chunks', 'Start durable modelling in short protected transactions. C# handles ONE item: itemJson, itemIndex, document, uiapp, parameters. Return small JSON IDs/summary. No own Transaction, Save/Close, external effects, waits or cross-item dependencies. Revit yields between chunks; targetChunkMs is cooperative. All created IDs+UniqueIds are protected in later chunks; pass preserveElements to carry a prior batch checkpoint. Missing/replaced prior elements stop work without recreation. Optional verifyCode runs as a protected query: parameters[0]=values JSON, [1]=items JSON, [2]=start index, [3..]=shared args; return true or {ok:true}. Requires bridge 0.4.0. Continues after MCP disconnect; cancel explicitly. Never saves RVT.', {
  sessionId, documentId, requestId, code:z.string().min(1).max(190000),
  items:z.array(z.string().min(1).max(262144)).min(1).max(10000), parameters:z.array(z.string()).default([]),
  verifyCode:z.string().min(1).max(190000).optional(), preserveElements,mode:z.enum(['transaction','preview']).default('transaction'),
  initialBatchSize:z.number().int().min(1).max(100).default(1), maxBatchSize:z.number().int().min(1).max(100).default(20),
  targetChunkMs:z.number().int().min(50).max(2000).default(500), yieldMs:z.number().int().min(50).max(5000).default(100)
}, a => { const {sessionId,requestId,...options}=a;return batches.start(sessionId,options,requestId); });
tool('revit_batch_status','Read durable chunk progress and the active leaf job without calling Revit API. Unknown requires reconciliation and is never replayed automatically.',{
  sessionId,batchId:z.string().uuid()
},a=>batches.status(a.sessionId,a.batchId));
tool('revit_cancel_batch','Request cancellation. Pending work is cancelled; a running managed chunk rolls back at an item boundary. Wait for terminal batch status. Previous commits are retained.',{
  sessionId,batchId:z.string().uuid()
},a=>batches.cancel(a.sessionId,a.batchId));
tool('revit_batch_results','Read per-chunk IDs, transaction status, timings and independent verification from disk, including partial results after cancel/failure.',{
  sessionId,batchId:z.string().uuid(),offset:z.number().int().min(0).default(0),limit:z.number().int().min(1).max(100).default(20)
},a=>batches.results(a.sessionId,a.batchId,a.offset,a.limit));
tool('revit_batch_checkpoint','Read a confirmed finished batch preservation checkpoint (ID+UniqueId) from disk. Page all elements and pass them as preserveElements to a later preview or batch. Unknown or failed preservation is refused. No Revit API calls.',{
  sessionId,batchId:z.string().uuid(),offset:z.number().int().min(0).default(0),limit:z.number().int().min(1).max(1000).default(1000)
},a=>batches.checkpoint(a.sessionId,a.batchId,a.offset,a.limit));
tool('revit_capture_view', 'Export a PNG visual snapshot of a graphical view (or isolated elements inside a view) without modifying or saving the RVT. Temporary isolation is always rolled back. Returns PNG path, dimensions/bytes and SHA256. Requires bridge 0.9.0.', {
  sessionId, requestId, documentId,
  viewId: z.string().regex(/^\d{1,19}$/).optional().describe('Explicit graphical view or sheet ElementId; defaults to active view or {3D}'),
  elementIds: z.array(z.string().regex(/^\d{1,19}$/)).max(2000).default([]).describe('Optional ElementIds to temporarily isolate before capture'),
  pixelSize: z.number().int().min(320).max(3840).default(1280),
  path: z.string().optional().describe('Optional .png output path inside workspace; defaults to session captures folder'),
  overwrite: z.boolean().default(false)
}, a => manager.submit(a.sessionId, 'capture_view', {
  documentId: a.documentId, viewId: a.viewId, elementIds: a.elementIds, pixelSize: a.pixelSize, path: a.path, overwrite: a.overwrite
}, a.requestId));
tool('revit_set_read_only', 'Read or toggle the workstation-wide read-only lock shared with the Revit Bridge ribbon. When enabled, all MCP model writes and saves are refused.', {
  enabled: z.boolean().optional().describe('Omit to inspect current read-only state; true enables lock, false disables lock'),
  reason: z.string().max(200).optional()
}, a => a.enabled === undefined ? manager.getReadOnly() : manager.setReadOnly(a.enabled, a.reason));
tool('revit_save_tool', 'Save or update a reusable C# procedure in My Tools so it can be run by name via MCP or directly from the Revit Bridge ribbon.', {
  name: z.string().regex(/^[a-z0-9][a-z0-9_-]{1,63}$/),
  title: z.string().min(1).max(80).optional(),
  description: z.string().max(500).default(''),
  code: z.string().min(1).max(200000),
  transactionMode: z.enum(['query', 'transaction', 'preview']).default('query'),
  parameters: z.array(z.object({
    name: z.string().min(1).max(64),
    description: z.string().max(200).default(''),
    defaultValue: z.string().max(500).default('')
  })).max(32).default([]),
  pack: z.string().max(64).optional(),
  showOnRibbon: z.boolean().default(true)
}, a => savedTools.save(a));
tool('revit_list_tools', 'List saved C# tools stored in My Tools. Filter by search query or pack name. No Revit API call.', {
  query: z.string().max(200).default(''),
  pack: z.string().max(64).default('')
}, a => savedTools.list(a));
tool('revit_get_tool', 'Read the full definition and C# source code of one saved tool by name. No Revit API call.', {
  name: z.string().regex(/^[a-z0-9][a-z0-9_-]{1,63}$/)
}, a => savedTools.get(a.name));
tool('revit_run_tool', 'Run a saved C# tool by name against an explicit document through the exact same guarded execution pipeline (compiler guards, preservation, warning policy, durable job IDs). Poll revit_job.', {
  sessionId, requestId, workflowId, documentId,
  name: z.string().regex(/^[a-z0-9][a-z0-9_-]{1,63}$/),
  parameters: z.array(z.string()).default([]),
  preserveElements,
  transactionMode: z.enum(['query', 'transaction', 'preview']).optional(),
  warningPolicy: z.enum(['rollback', 'allow_warnings']).default('rollback'),
  warningApproval: z.string().min(1).max(2000).optional()
}, a => savedTools.run(manager, a));
tool('revit_delete_tool', 'Delete a saved C# tool by name from My Tools.', {
  name: z.string().regex(/^[a-z0-9][a-z0-9_-]{1,63}$/)
}, a => savedTools.remove(a.name));
tool('revit_export_pack', 'Export saved C# tools into a shareable .mcptools.json team pack inside workspace.', {
  packName: z.string().min(1).max(64),
  description: z.string().max(500).default(''),
  toolNames: z.array(z.string().min(1).max(64)).default([]),
  path: z.string().min(1),
  overwrite: z.boolean().default(false)
}, a => savedTools.exportPack(a));
tool('revit_import_pack', 'Import a .mcptools.json team tool pack from workspace into My Tools. Validates and stores definitions only; never executes code during import.', {
  path: z.string().min(1),
  overwrite: z.boolean().default(false)
}, a => savedTools.importPack(a));
expose('revit_tools', 'Discover the Revit operations available inside Code Mode. Search descriptions/names and retrieve exact JSON input schemas before calling revit.call(name,args). Operations are the same guarded handlers as the full MCP toolset.', {
  query: z.string().max(200).default(''), offset: z.number().int().min(0).default(0), limit: z.number().int().min(1).max(50).default(5)
}, ({ query, offset, limit }) => {
  const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
  const matches = [...operations.values()].filter(t => terms.every(q => `${t.name} ${t.description}`.toLowerCase().includes(q)));
  return { total: matches.length, nextOffset: offset + limit < matches.length ? offset + limit : null,
    operations: matches.slice(offset, offset + limit).map(t => ({ name: t.name, description: t.description, inputSchema: z.toJSONSchema(t.schema) })) };
});
expose('revit_code_mode', 'Primary Revit interface. Execute a JavaScript async function BODY with await revit.call("revit_sessions",{}), loops and JSON processing; return a concise JSON value. Discover operation names/schemas with revit_tools. C# belongs inside revit_query/revit_execute_code arguments, not at the top level. Max 32 calls, 30s, 256 KiB return. Await every call. Uses existing guards and durable job IDs; script completion does not prove a Revit job completed. Timeout stops this JS worker, not native work; reconcile receipt IDs and never replay writes blindly. No modules, filesystem or network API is provided to JS. Trusted agent-authored code only; Node vm is not a security sandbox.', {
  code: z.string().min(1).max(64000), timeoutMs: z.number().int().min(100).max(30000).default(10000)
}, a => runCodeMode(operations, a));
await server.connect(new StdioServerTransport());
