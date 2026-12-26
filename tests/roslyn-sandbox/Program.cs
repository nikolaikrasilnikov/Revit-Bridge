using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using RevitWorkspace;

namespace RoslynSandboxTests {
    internal static class Program {
        private static MetadataReference[] BuildReferences() {
            string tpa = AppContext.GetData("TRUSTED_PLATFORM_ASSEMBLIES") as string;
            if (string.IsNullOrEmpty(tpa)) {
                throw new InvalidOperationException("TRUSTED_PLATFORM_ASSEMBLIES is unavailable");
            }
            return tpa
                .Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries)
                .Distinct(StringComparer.OrdinalIgnoreCase)
                .Select(p => MetadataReference.CreateFromFile(p))
                .ToArray();
        }

        private static SecurityAnalysisResult RunAnalyzer(MetadataReference[] refs, string source, bool wrapInMethod) {
            string fullSource = wrapInMethod
                ? "using System; using System.Linq; using System.Collections.Generic; public static class WorkspaceScript { public static object Execute(string[] parameters) {\n" + source + "\nreturn null;\n} }"
                : source;

            var tree = CSharpSyntaxTree.ParseText(fullSource);
            var compilation = CSharpCompilation.Create(
                "SandboxTest_" + Guid.NewGuid().ToString("N"),
                new[] { tree },
                refs,
                new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary, allowUnsafe: true));
            var model = compilation.GetSemanticModel(tree);
            return ScriptSecurityAnalyzer.Analyze(tree, model);
        }

        private sealed class TestCase {
            public string Name;
            public string Code;
            public bool ExpectBlocked;
            public bool WrapInMethod;
            public string ExpectedSubstring;
        }

        public static int Main() {
            var refs = BuildReferences();

            var cases = new List<TestCase> {
                // === MUST BLOCK ===
                new TestCase {
                    Name = "BLOCK: System.IO.File.ReadAllText",
                    Code = "var s = System.IO.File.ReadAllText(\"C:\\\\Windows\\\\win.ini\");",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "System.IO"
                },
                new TestCase {
                    Name = "BLOCK: using F = System.IO.File; F.Delete(...)",
                    Code = "using F = System.IO.File; public static class T { public static void Run() { F.Delete(\"x.txt\"); } }",
                    ExpectBlocked = true,
                    WrapInMethod = false,
                    ExpectedSubstring = "System.IO"
                },
                new TestCase {
                    Name = "BLOCK: Directory.GetFiles",
                    Code = "using System.IO; public static class T { public static object Run() { return Directory.GetFiles(\".\"); } }",
                    ExpectBlocked = true,
                    WrapInMethod = false,
                    ExpectedSubstring = "System.IO"
                },
                new TestCase {
                    Name = "BLOCK: System.Net.Http.HttpClient",
                    Code = "var c = new System.Net.Http.HttpClient(); return c.GetStringAsync(\"https://example.com\");",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "System.Net"
                },
                new TestCase {
                    Name = "BLOCK: System.Net.WebClient",
                    Code = "using System.Net; public static class T { public static object Run() { return new WebClient().DownloadString(\"http://localhost\"); } }",
                    ExpectBlocked = true,
                    WrapInMethod = false,
                    ExpectedSubstring = "System.Net"
                },
                new TestCase {
                    Name = "BLOCK: System.Diagnostics.Process.Start",
                    Code = "System.Diagnostics.Process.Start(\"calc.exe\");",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "System.Diagnostics.Process"
                },
                new TestCase {
                    Name = "BLOCK: global::System.Diagnostics.Process.Start",
                    Code = "global::System.Diagnostics.Process.Start(\"cmd.exe\");",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "System.Diagnostics.Process"
                },
                new TestCase {
                    Name = "BLOCK: Assembly.Load",
                    Code = "var a = System.Reflection.Assembly.Load(new byte[0]);",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "System.Reflection.Assembly.Load"
                },
                new TestCase {
                    Name = "BLOCK: Activator.CreateInstance",
                    Code = "var obj = System.Activator.CreateInstance(typeof(object));",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "System.Activator.CreateInstance"
                },
                new TestCase {
                    Name = "BLOCK: Type.GetType",
                    Code = "var t = System.Type.GetType(\"System.IO.File\");",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "System.Type.GetType"
                },
                new TestCase {
                    Name = "BLOCK: MethodInfo.Invoke",
                    Code = "var m = typeof(string).GetMethod(\"Trim\", System.Type.EmptyTypes); m.Invoke(\" hi \", null);",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "Invoke"
                },
                new TestCase {
                    Name = "BLOCK: [DllImport]",
                    Code = "using System.Runtime.InteropServices; public static class T { [DllImport(\"kernel32.dll\")] public static extern int GetCurrentProcessId(); }",
                    ExpectBlocked = true,
                    WrapInMethod = false,
                    ExpectedSubstring = "DllImport"
                },
                new TestCase {
                    Name = "BLOCK: Marshal.Copy",
                    Code = "var buf = new byte[4]; System.Runtime.InteropServices.Marshal.Copy(buf, 0, System.IntPtr.Zero, 4);",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "System.Runtime.InteropServices"
                },
                new TestCase {
                    Name = "BLOCK: Microsoft.Win32.Registry",
                    Code = "var k = Microsoft.Win32.Registry.CurrentUser;",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "Microsoft.Win32"
                },
                new TestCase {
                    Name = "BLOCK: Environment.Exit",
                    Code = "System.Environment.Exit(1);",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "System.Environment.Exit"
                },
                new TestCase {
                    Name = "BLOCK: Environment.GetEnvironmentVariable",
                    Code = "var p = System.Environment.GetEnvironmentVariable(\"PATH\");",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "System.Environment.GetEnvironmentVariable"
                },
                new TestCase {
                    Name = "BLOCK: unsafe block",
                    Code = "unsafe { int x = 42; int* p = &x; return *p; }",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "unsafe"
                },
                new TestCase {
                    Name = "BLOCK: AppDomain.CurrentDomain",
                    Code = "var ad = System.AppDomain.CurrentDomain;",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "System.AppDomain"
                },
                new TestCase {
                    Name = "BLOCK: Delegate.CreateDelegate",
                    Code = "var m = typeof(string).GetMethod(\"IsNullOrEmpty\"); var d = System.Delegate.CreateDelegate(typeof(Func<string, bool>), m);",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "CreateDelegate"
                },
                new TestCase {
                    Name = "BLOCK: stackalloc",
                    Code = "Span<int> s = stackalloc int[4]; return s.Length;",
                    ExpectBlocked = true,
                    WrapInMethod = true,
                    ExpectedSubstring = "stackalloc"
                },

                // === MUST ALLOW ===
                new TestCase {
                    Name = "ALLOW: Pure C# LINQ",
                    Code = "var nums = Enumerable.Range(1, 20).Where(x => x % 2 == 0).Select(x => x * x).OrderByDescending(x => x).ToArray(); return nums;",
                    ExpectBlocked = false,
                    WrapInMethod = true
                },
                new TestCase {
                    Name = "ALLOW: List<T> and Dictionary<K,V>",
                    Code = "var list = new List<string> { \"Walls\", \"Doors\" }; var map = new Dictionary<string, int> { [\"Walls\"] = 12, [\"Doors\"] = 5 }; return new { list, map };",
                    ExpectBlocked = false,
                    WrapInMethod = true
                },
                new TestCase {
                    Name = "ALLOW: Math.Round / Math.Sqrt",
                    Code = "double mm = Math.Round(10.5 * 304.8, 1); double diag = Math.Sqrt(mm * mm + 1000.0); return diag;",
                    ExpectBlocked = false,
                    WrapInMethod = true
                },
                new TestCase {
                    Name = "ALLOW: StringBuilder",
                    Code = "var sb = new System.Text.StringBuilder(); sb.Append(\"Level 1\").Append(\": \").Append(42); return sb.ToString();",
                    ExpectBlocked = false,
                    WrapInMethod = true
                },
                new TestCase {
                    Name = "ALLOW: Regex",
                    Code = "var rx = new System.Text.RegularExpressions.Regex(\"^[A-Z]-\\\\d+$\"); return rx.IsMatch(\"A-101\");",
                    ExpectBlocked = false,
                    WrapInMethod = true
                },
                new TestCase {
                    Name = "ALLOW: Anonymous objects + Guid + DateTime",
                    Code = "return new { id = Guid.NewGuid().ToString(), utc = DateTime.UtcNow.ToString(\"o\"), items = new[] { new { cat = \"Wall\", lenMm = 4500.0 } } };",
                    ExpectBlocked = false,
                    WrapInMethod = true
                },
                new TestCase {
                    Name = "ALLOW: Instance object.GetType() + Stopwatch + Environment.NewLine",
                    Code = "var sw = System.Diagnostics.Stopwatch.StartNew(); string t = \"Wall\".GetType().Name; return t + Environment.NewLine + sw.ElapsedMilliseconds;",
                    ExpectBlocked = false,
                    WrapInMethod = true
                }
            };

            int passed = 0;
            int failed = 0;

            foreach (var tc in cases) {
                var result = RunAnalyzer(refs, tc.Code, tc.WrapInMethod);
                bool actuallyBlocked = !result.IsAllowed;
                bool ok = actuallyBlocked == tc.ExpectBlocked;
                string detail = "";

                if (ok && tc.ExpectBlocked && !string.IsNullOrEmpty(tc.ExpectedSubstring)) {
                    string joined = string.Join("; ", result.Violations.Select(v => v.ToString()));
                    if (joined.IndexOf(tc.ExpectedSubstring, StringComparison.OrdinalIgnoreCase) < 0) {
                        ok = false;
                        detail = "Expected violation containing '" + tc.ExpectedSubstring + "', got: " + joined;
                    } else {
                        detail = result.Violations[0].ToString();
                    }
                } else if (!ok) {
                    detail = actuallyBlocked
                        ? "UNEXPECTEDLY BLOCKED: " + string.Join("; ", result.Violations.Select(v => v.ToString()))
                        : "FAILED TO BLOCK";
                }

                // Also verify Enforce() throws MCP_SANDBOX_VIOLATION on blocked cases
                if (ok && tc.ExpectBlocked) {
                    try {
                        string fullSource = tc.WrapInMethod
                            ? "using System; using System.Linq; using System.Collections.Generic; public static class WorkspaceScript { public static object Execute(string[] parameters) {\n" + tc.Code + "\nreturn null;\n} }"
                            : tc.Code;
                        var tree = CSharpSyntaxTree.ParseText(fullSource);
                        var comp = CSharpCompilation.Create("Enforce_" + Guid.NewGuid().ToString("N"), new[] { tree }, refs, new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary, allowUnsafe: true));
                        ScriptSecurityAnalyzer.Enforce(tree, comp.GetSemanticModel(tree));
                        ok = false;
                        detail = "Enforce() did not throw";
                    } catch (InvalidOperationException ex) when (ex.Message.StartsWith("MCP_SANDBOX_VIOLATION:", StringComparison.Ordinal)) {
                        // expected
                    }
                }

                if (ok) {
                    passed++;
                    Console.WriteLine("[PASS] " + tc.Name + (string.IsNullOrEmpty(detail) ? "" : " -> " + detail));
                } else {
                    failed++;
                    Console.WriteLine("[FAIL] " + tc.Name + " -> " + detail);
                }
            }

            // === OpenDialogPolicy & OpenModelGuard tests ===
            var policyChecks = new List<Tuple<string, Func<bool>>> {
                Tuple.Create<string, Func<bool>>("OPEN_POLICY: default/null resolves to auto", () => OpenDialogPolicy.Validate(null) == "auto" && OpenDialogPolicy.Validate("") == "auto" && OpenDialogPolicy.Validate("manual") == "manual"),
                Tuple.Create<string, Func<bool>>("OPEN_POLICY: invalid policy throws ArgumentException", () => {
                    try { OpenDialogPolicy.Validate("YOLO"); return false; } catch (ArgumentException) { return true; }
                }),
                Tuple.Create<string, Func<bool>>("OPEN_POLICY: DocWarnDialog auto-dismissed ONLY without errors", () => {
                    var okNoErr = OpenDialogPolicy.DecideDialog("auto", "Dialog_Revit_DocWarnDialog", false, false);
                    var blockedOnErr = OpenDialogPolicy.DecideDialog("auto", "Dialog_Revit_DocWarnDialog", false, true);
                    var blockedManual = OpenDialogPolicy.DecideDialog("manual", "Dialog_Revit_DocWarnDialog", false, false);
                    return okNoErr.Handle && okNoErr.ResultCode == OpenDialogPolicy.IdOk && !blockedOnErr.Handle && !blockedManual.Handle;
                }),
                Tuple.Create<string, Func<bool>>("OPEN_POLICY: Model_Upgrade requires allowUpgrade=true", () => {
                    var denied = OpenDialogPolicy.DecideDialog("auto", "TaskDialog_Model_Upgrade", false, false);
                    var allowed = OpenDialogPolicy.DecideDialog("auto", "TaskDialog_Model_Upgrade", true, false);
                    return !denied.Handle && allowed.Handle && allowed.ResultCode == OpenDialogPolicy.CommandLink1;
                }),
                Tuple.Create<string, Func<bool>>("OPEN_POLICY: Unresolved_References uses CommandLink2 (Ignore)", () => {
                    var d = OpenDialogPolicy.DecideDialog("auto", "TaskDialog_Unresolved_References", false, false);
                    return d.Handle && d.ResultCode == OpenDialogPolicy.CommandLink2;
                }),
                Tuple.Create<string, Func<bool>>("OPEN_POLICY: unknown/save dialogs never auto-dismissed", () => {
                    var unknown = OpenDialogPolicy.DecideDialog("auto", "TaskDialog_Save_File_Prompt", true, false);
                    var globalOther = OpenDialogPolicy.DecideGlobalJobDialog("TaskDialog_Save_File_Prompt");
                    var globalMem = OpenDialogPolicy.DecideGlobalJobDialog("TaskDialog_Virtual_Memory_High_Usage");
                    return !unknown.Handle && !globalOther.Handle && globalMem.Handle && globalMem.ResultCode == OpenDialogPolicy.IdClose;
                }),
                Tuple.Create<string, Func<bool>>("OPEN_GUARD: aggregates warnings, errors, and dialogs into ToReport()", () => {
                    var guard = new OpenModelGuard("auto", true);
                    guard.RecordWarning("w-1", "Overlapping walls", new[] { "101", "102" });
                    guard.RecordWarning("w-1", "Overlapping walls", new[] { "102", "103" });
                    guard.RecordDialog("TaskDialog_Unresolved_References", "Missing link", true, 1002, "open_model_ignore_unresolved_references");
                    guard.RecordError("e-1", "Error", "Broken join", new[] { "201" });
                    guard.RecordDialog("TaskDialog_Unknown", "Prompt", false, null, "unhandled");
                    return guard.DismissedWarningCount == 2 && guard.ErrorFailureCount == 1 && guard.SawErrorFailure && guard.ToReport() != null;
                })
            };

            foreach (var check in policyChecks) {
                bool ok = check.Item2();
                if (ok) {
                    passed++;
                    Console.WriteLine("[PASS] " + check.Item1);
                } else {
                    failed++;
                    Console.WriteLine("[FAIL] " + check.Item1);
                }
            }

            Console.WriteLine();
            Console.WriteLine("Summary: " + passed + " passed, " + failed + " failed, " + (cases.Count + policyChecks.Count) + " total.");
            return failed == 0 ? 0 : 1;
        }
    }
}
