using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Collections.Generic;

namespace RevitWorkspace {
    // .NET Framework (Revit 2024) only. Revit's own folder ships older System.Collections.Immutable /
    // System.Memory / Unsafe than Roslyn 4.11 needs; the default probe finds them first and fails with a
    // version mismatch. AssemblyResolve fires only after that failure, so Revit's normal binding is untouched.
    internal static class AssemblyResolver {
        private static string folder;
        private static Dictionary<string, string> bundled;
        private static readonly object gate = new object();

        internal static void Install() {
            folder = Path.GetDirectoryName(typeof(AssemblyResolver).Assembly.Location);
            bundled = Directory.EnumerateFiles(folder, "*.dll")
                .Where(f => !string.Equals(Path.GetFileName(f), "RevitWorkspaceBridge.dll", StringComparison.OrdinalIgnoreCase))
                .ToDictionary(f => Path.GetFileNameWithoutExtension(f), f => f, StringComparer.OrdinalIgnoreCase);
            AppDomain.CurrentDomain.AssemblyResolve += OnResolve;
        }

        // Decides whether a bundled file may answer a failed bind request.
        internal static bool ShouldServe(AssemblyName requested, AssemblyName bundledName) {
            // Strict: exact name, exact version and the same signing key. No redirect-like upgrades for other add-ins.
            if (requested.Version == null || bundledName.Version == null || requested.Version != bundledName.Version) return false;
            if (!string.Equals(requested.Name, bundledName.Name, StringComparison.OrdinalIgnoreCase)) return false;
            byte[] want = requested.GetPublicKeyToken() ?? new byte[0], have = bundledName.GetPublicKeyToken() ?? new byte[0];
            return want.Length > 0 && want.SequenceEqual(have);
        }

        private static Assembly OnResolve(object sender, ResolveEventArgs args) {
            var requested = new AssemblyName(args.Name);
            string file;
            if (requested.Name == null || requested.Name.EndsWith(".resources", StringComparison.OrdinalIgnoreCase) ||
                !bundled.TryGetValue(requested.Name, out file)) return null;
            lock (gate) {
                // Reuse a copy another add-in (pyRevit ships the same Roslyn) already loaded with an acceptable identity.
                foreach (var loaded in AppDomain.CurrentDomain.GetAssemblies()) {
                    if (loaded.IsDynamic) continue;
                    var name = loaded.GetName();
                    if (string.Equals(name.Name, requested.Name, StringComparison.OrdinalIgnoreCase) && ShouldServe(requested, name)) return loaded;
                }
                AssemblyName candidate;
                try { candidate = AssemblyName.GetAssemblyName(file); } catch { return null; }
                return ShouldServe(requested, candidate) ? Assembly.LoadFrom(file) : null;
            }
        }
    }
}
