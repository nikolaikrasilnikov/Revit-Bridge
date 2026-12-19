using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

namespace RevitWorkspace {
    internal class PipeRequest {
        public string op { get; set; }
        public string sessionId { get; set; }
        public string jobId { get; set; }
        public int timeoutMs { get; set; }
    }

    // Low-latency local named pipe signaling (pipe/1) paired with the durable file queue.
    // Pipe threads NEVER call the Revit API: they only wake the ExternalEvent loop and push
    // completed job results after durable persistence has finished.
    internal sealed class PipeChannel : IDisposable {
        private readonly string pipeName;
        private readonly string sessionId;
        private readonly string sessionDir;
        private readonly string revitVersion;
        private readonly string bridgeVersion;
        private readonly Action onWake;
        private readonly Action<string, object> log;
        private readonly CancellationTokenSource cts = new CancellationTokenSource();
        private readonly ConcurrentDictionary<string, List<TaskCompletionSource<string>>> waiters =
            new ConcurrentDictionary<string, List<TaskCompletionSource<string>>>(StringComparer.OrdinalIgnoreCase);
        private readonly object waiterGate = new object();
        private volatile bool listening;

        public string PipeName { get { return pipeName; } }
        public bool IsListening { get { return listening; } }

        public PipeChannel(string sessionId, string sessionDir, string revitVersion, string bridgeVersion, Action onWake, Action<string, object> log) {
            this.pipeName = "RevitWorkspaceBridge." + Process.GetCurrentProcess().Id;
            this.sessionId = sessionId;
            this.sessionDir = sessionDir;
            this.revitVersion = revitVersion;
            this.bridgeVersion = bridgeVersion;
            this.onWake = onWake;
            this.log = log;
        }

        public void Start() {
            // Bind the first pipe server instance synchronously so session.json never advertises
            // a pipe name before the OS endpoint exists.
            var first = CreateServer();
            listening = true;
            Task.Run(() => AcceptLoop(first));
        }

        private NamedPipeServerStream CreateServer() {
            return new NamedPipeServerStream(
                pipeName,
                PipeDirection.InOut,
                NamedPipeServerStream.MaxAllowedServerInstances,
                PipeTransmissionMode.Byte,
                PipeOptions.Asynchronous,
                4096,
                65536);
        }

        private async Task AcceptLoop(NamedPipeServerStream next) {
            var current = next;
            while (!cts.IsCancellationRequested) {
                try {
                    await current.WaitForConnectionAsync(cts.Token).ConfigureAwait(false);
                    var connected = current;
                    current = cts.IsCancellationRequested ? null : CreateServer();
                    var _ = Task.Run(() => HandleClient(connected));
                } catch (OperationCanceledException) {
                    break;
                } catch (ObjectDisposedException) {
                    break;
                } catch (Exception ex) {
                    log("pipe_accept_error", new { message = ex.Message });
                    try { if (current != null) current.Dispose(); } catch { }
                    if (cts.IsCancellationRequested) break;
                    try { await Task.Delay(250, cts.Token).ConfigureAwait(false); } catch { break; }
                    try { current = CreateServer(); } catch { break; }
                }
            }
            try { if (current != null) current.Dispose(); } catch { }
        }

        private async Task HandleClient(NamedPipeServerStream stream) {
            using (stream) {
                try {
                    using (var reader = new StreamReader(stream, new UTF8Encoding(false), false, 4096, true))
                    using (var writer = new StreamWriter(stream, new UTF8Encoding(false), 4096, true) { AutoFlush = true, NewLine = "\n" }) {
                        string line = await reader.ReadLineAsync().ConfigureAwait(false);
                        if (string.IsNullOrWhiteSpace(line) || line.Length > 16384) return;
                        PipeRequest req = null;
                        try { req = Json.Read<PipeRequest>(line); } catch { }
                        if (req == null || string.IsNullOrEmpty(req.op)) {
                            await writer.WriteLineAsync(Json.Write(new { ok = false, error = "Invalid pipe request" })).ConfigureAwait(false);
                            return;
                        }
                        if (req.op == "hello") {
                            await writer.WriteLineAsync(Json.Write(new {
                                ok = true, protocol = "pipe/1", sessionId = sessionId,
                                pid = Process.GetCurrentProcess().Id, version = revitVersion, bridgeVersion = bridgeVersion
                            })).ConfigureAwait(false);
                            return;
                        }
                        if (!string.Equals(req.sessionId, sessionId, StringComparison.OrdinalIgnoreCase)) {
                            await writer.WriteLineAsync(Json.Write(new { ok = false, error = "Session mismatch" })).ConfigureAwait(false);
                            return;
                        }
                        if (req.op == "wake") {
                            onWake();
                            await writer.WriteLineAsync(Json.Write(new { ok = true, woken = true })).ConfigureAwait(false);
                            return;
                        }
                        if (req.op == "wait") {
                            Guid parsed;
                            if (!Guid.TryParse(req.jobId, out parsed)) {
                                await writer.WriteLineAsync(Json.Write(new { ok = false, error = "Invalid jobId" })).ConfigureAwait(false);
                                return;
                            }
                            string jobId = parsed.ToString();
                            string existing = TryReadResult(jobId);
                            if (existing != null) {
                                await writer.WriteLineAsync("{\"ok\":true,\"done\":true,\"result\":" + existing + "}").ConfigureAwait(false);
                                return;
                            }
                            int waitMs = Math.Max(0, Math.Min(10000, req.timeoutMs));
                            if (waitMs == 0) {
                                await writer.WriteLineAsync("{\"ok\":true,\"done\":false}").ConfigureAwait(false);
                                return;
                            }
                            var tcs = RegisterWaiter(jobId);
                            try {
                                // Re-check disk after registering waiter to avoid lost wakeups.
                                string after = TryReadResult(jobId);
                                if (after != null) {
                                    await writer.WriteLineAsync("{\"ok\":true,\"done\":true,\"result\":" + after + "}").ConfigureAwait(false);
                                    return;
                                }
                                var completed = await Task.WhenAny(tcs.Task, Task.Delay(waitMs, cts.Token)).ConfigureAwait(false);
                                if (completed == tcs.Task && tcs.Task.Status == TaskStatus.RanToCompletion && tcs.Task.Result != null) {
                                    await writer.WriteLineAsync("{\"ok\":true,\"done\":true,\"result\":" + tcs.Task.Result + "}").ConfigureAwait(false);
                                } else {
                                    string finalCheck = TryReadResult(jobId);
                                    if (finalCheck != null) await writer.WriteLineAsync("{\"ok\":true,\"done\":true,\"result\":" + finalCheck + "}").ConfigureAwait(false);
                                    else await writer.WriteLineAsync("{\"ok\":true,\"done\":false}").ConfigureAwait(false);
                                }
                            } finally {
                                UnregisterWaiter(jobId, tcs);
                            }
                            return;
                        }
                        await writer.WriteLineAsync(Json.Write(new { ok = false, error = "Unknown op" })).ConfigureAwait(false);
                    }
                } catch (OperationCanceledException) {
                } catch (IOException) {
                } catch (Exception ex) {
                    log("pipe_client_error", new { message = ex.Message });
                }
            }
        }

        private string TryReadResult(string jobId) {
            try {
                string file = Path.Combine(sessionDir, "results", jobId + ".json");
                if (File.Exists(file)) return File.ReadAllText(file);
            } catch { }
            return null;
        }

        private TaskCompletionSource<string> RegisterWaiter(string jobId) {
            var tcs = new TaskCompletionSource<string>(TaskCreationOptions.RunContinuationsAsynchronously);
            lock (waiterGate) {
                List<TaskCompletionSource<string>> list;
                if (!waiters.TryGetValue(jobId, out list)) {
                    list = new List<TaskCompletionSource<string>>();
                    waiters[jobId] = list;
                }
                list.Add(tcs);
            }
            return tcs;
        }

        private void UnregisterWaiter(string jobId, TaskCompletionSource<string> tcs) {
            lock (waiterGate) {
                List<TaskCompletionSource<string>> list;
                if (waiters.TryGetValue(jobId, out list)) {
                    list.Remove(tcs);
                    if (list.Count == 0) waiters.TryRemove(jobId, out list);
                }
            }
        }

        public void NotifyResult(string jobId, string outcomeJson) {
            if (string.IsNullOrEmpty(jobId) || string.IsNullOrEmpty(outcomeJson)) return;
            List<TaskCompletionSource<string>> list = null;
            lock (waiterGate) {
                waiters.TryRemove(jobId, out list);
            }
            if (list != null) {
                foreach (var tcs in list) tcs.TrySetResult(outcomeJson);
            }
        }

        public void Dispose() {
            listening = false;
            try { cts.Cancel(); } catch { }
            lock (waiterGate) {
                foreach (var kv in waiters) {
                    foreach (var tcs in kv.Value) tcs.TrySetResult(null);
                }
                waiters.Clear();
            }
            try { cts.Dispose(); } catch { }
        }
    }
}
