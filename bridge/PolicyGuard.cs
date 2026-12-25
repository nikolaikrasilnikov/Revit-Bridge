using System;
using Microsoft.Win32;

namespace RevitWorkspace {
    /// <summary>
    /// Enterprise governance and path redaction backed by Windows Registry policies.
    /// Reads HKLM\Software\Policies\RevitBridge first; HKLM ALWAYS wins over HKCU.
    /// Security-relaxing overrides (AllowUnsafeCSharp) are strictly HKLM-only.
    /// </summary>
    public static class PolicyGuard {
        private const string PolicySubKey = @"Software\Policies\RevitBridge";

        private static int? ReadDword(RegistryHive hive, string valueName) {
            try {
                using (var baseKey = RegistryKey.OpenBaseKey(hive, RegistryView.Default))
                using (var key = baseKey.OpenSubKey(PolicySubKey, false)) {
                    if (key == null) return null;
                    object raw = key.GetValue(valueName);
                    if (raw == null) return null;
                    if (raw is int i) return i;
                    if (raw is long l) return (int)l;
                    int parsed;
                    if (int.TryParse(raw.ToString(), out parsed)) return parsed;
                }
            } catch {
                // Registry unavailable or access denied: fall back to safe default.
            }
            return null;
        }

        private static bool ReadBoolWithFallback(string valueName, bool defaultValue) {
            int? hklm = ReadDword(RegistryHive.LocalMachine, valueName);
            if (hklm.HasValue) return hklm.Value != 0;
            int? hkcu = ReadDword(RegistryHive.CurrentUser, valueName);
            if (hkcu.HasValue) return hkcu.Value != 0;
            return defaultValue;
        }

        /// <summary>
        /// When true, blocks model mutations and saves regardless of local lock file.
        /// Default: false.
        /// </summary>
        public static bool IsReadOnly {
            get { return ReadBoolWithFallback("ReadOnly", false); }
        }

        /// <summary>
        /// When false, blocks arbitrary C# execution (execute_code).
        /// Default: true (unless HKLM sets 0, or HKLM unset and HKCU sets 0).
        /// </summary>
        public static bool AllowExecuteCode {
            get { return ReadBoolWithFallback("AllowExecuteCode", true); }
        }

        /// <summary>
        /// When true, bypasses Roslyn static security sandbox.
        /// Default: false. Strictly HKLM-only so non-admin users cannot weaken security.
        /// </summary>
        public static bool AllowUnsafeCSharp {
            get {
                int? hklm = ReadDword(RegistryHive.LocalMachine, "AllowUnsafeCSharp");
                return hklm.HasValue && hklm.Value != 0;
            }
        }

        /// <summary>
        /// When true, replaces user profile paths with &lt;USERPROFILE&gt; in diagnostic text.
        /// Default: true.
        /// </summary>
        public static bool RedactPaths {
            get { return ReadBoolWithFallback("RedactPaths", true); }
        }

        /// <summary>
        /// Replaces the current user's profile directory (both backslash and forward-slash forms,
        /// case-insensitively) with &lt;USERPROFILE&gt; when RedactPaths policy is active.
        /// </summary>
        public static string RedactPath(string text) {
            if (string.IsNullOrEmpty(text) || !RedactPaths) return text;
            string profile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
            if (string.IsNullOrEmpty(profile)) return text;
            profile = profile.TrimEnd('\\', '/');
            string result = ReplaceIgnoreCase(text, profile, "<USERPROFILE>");
            string forward = profile.Replace('\\', '/');
            if (!string.Equals(forward, profile, StringComparison.Ordinal)) {
                result = ReplaceIgnoreCase(result, forward, "<USERPROFILE>");
            }
            return result;
        }

        private static string ReplaceIgnoreCase(string input, string needle, string replacement) {
            int idx = input.IndexOf(needle, StringComparison.OrdinalIgnoreCase);
            if (idx < 0) return input;
            var sb = new System.Text.StringBuilder(input.Length);
            int pos = 0;
            while (idx >= 0) {
                sb.Append(input, pos, idx - pos);
                sb.Append(replacement);
                pos = idx + needle.Length;
                idx = input.IndexOf(needle, pos, StringComparison.OrdinalIgnoreCase);
            }
            sb.Append(input, pos, input.Length - pos);
            return sb.ToString();
        }

        public static object Snapshot() {
            return new {
                readOnly = IsReadOnly,
                allowExecuteCode = AllowExecuteCode,
                allowUnsafeCSharp = AllowUnsafeCSharp,
                redactPaths = RedactPaths
            };
        }
    }
}
