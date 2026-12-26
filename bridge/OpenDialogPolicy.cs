using System;
using System.IO;
using System.Collections.Generic;
using System.Linq;

namespace RevitWorkspace {
    public sealed class OpenDialogDecision {
        public bool Handle { get; private set; }
        public int ResultCode { get; private set; }
        public string Action { get; private set; }

        public static readonly OpenDialogDecision Unhandled = new OpenDialogDecision {
            Handle = false,
            ResultCode = 0,
            Action = "unhandled"
        };

        public static OpenDialogDecision Allow(int resultCode, string action) {
            return new OpenDialogDecision {
                Handle = true,
                ResultCode = resultCode,
                Action = action ?? "auto_dismissed"
            };
        }
    }

    // Pure C# allowlist policy for safe non-destructive dialogs during open_model / upgrade.
    // Has zero Revit API references so unit tests can verify it directly without Revit.
    public static class OpenDialogPolicy {
        public const int IdOk = 1;
        public const int IdClose = 8;
        public const int CommandLink1 = 1001;
        public const int CommandLink2 = 1002;

        public static string Validate(string policy) {
            if (string.IsNullOrEmpty(policy) || policy == "auto") return "auto";
            if (policy == "manual") return "manual";
            throw new ArgumentException("Unsupported openDialogPolicy; expected auto or manual");
        }

        public static OpenDialogDecision DecideDialog(string policy, string dialogId, bool allowUpgrade, bool sawErrorFailure) {
            if (policy != "auto" || string.IsNullOrWhiteSpace(dialogId)) return OpenDialogDecision.Unhandled;

            switch (dialogId) {
                case "Dialog_Revit_DocWarnDialog":
                    return sawErrorFailure
                        ? OpenDialogDecision.Unhandled
                        : OpenDialogDecision.Allow(IdOk, "open_model_dismiss_warnings_ok");

                case "TaskDialog_Views_Related_To_Analytical_Changed":
                case "TaskDialog_Enter_Text":
                    return OpenDialogDecision.Allow(IdClose, "open_model_close_upgrade_notice");

                case "TaskDialog_Unresolved_References":
                    return OpenDialogDecision.Allow(CommandLink2, "open_model_ignore_unresolved_references");

                case "TaskDialog_Copied_Central_Model":
                case "TaskDialog_Cannot_Find_Central_Model":
                case "TaskDialog_Nested_Links_Invisible":
                    return OpenDialogDecision.Allow(IdClose, "open_model_close_info_notice");

                case "TaskDialog_Virtual_Memory_High_Usage":
                    return OpenDialogDecision.Allow(IdClose, "open_model_close_memory_notice");

                case "TaskDialog_Autodesk_360_Communications_Error":
                    return OpenDialogDecision.Allow(IdClose, "open_model_close_cloud_notice");

                case "TaskDialog_Missing_Third_Party_Updater":
                case "TaskDialog_Missing_Third_Party_Updaters":
                    return OpenDialogDecision.Allow(CommandLink1, "open_model_continue_missing_updater");

                case "TaskDialog_Model_Upgrade":
                    return allowUpgrade
                        ? OpenDialogDecision.Allow(CommandLink1, "open_model_confirm_authorized_upgrade")
                        : OpenDialogDecision.Unhandled;

                default:
                    return OpenDialogDecision.Unhandled;
            }
        }

        public static OpenDialogDecision DecideGlobalJobDialog(string dialogId) {
            if (dialogId == "TaskDialog_Virtual_Memory_High_Usage") {
                return OpenDialogDecision.Allow(IdClose, "job_close_memory_notice");
            }
            return OpenDialogDecision.Unhandled;
        }
    }

    public sealed class OpenModelGuard {
        private sealed class WarningGroup {
            public string FailureId;
            public string Description;
            public int Count;
            public List<string> SampleElements = new List<string>();
        }

        private const int MaxGroups = 50;
        private const int MaxSampleElements = 10;
        private const int MaxErrors = 50;
        private const int MaxDialogs = 50;

        public string Policy { get; private set; }
        public bool AllowUpgrade { get; private set; }
        public bool SawErrorFailure { get; private set; }
        public int DismissedWarningCount { get; private set; }
        public int ErrorFailureCount { get; private set; }

        private readonly Dictionary<string, WarningGroup> warningGroups = new Dictionary<string, WarningGroup>(StringComparer.OrdinalIgnoreCase);
        private readonly List<object> errors = new List<object>();
        private readonly List<object> dismissedDialogs = new List<object>();
        private readonly List<object> unhandledDialogs = new List<object>();

        public OpenModelGuard(string policy, bool allowUpgrade) {
            Policy = OpenDialogPolicy.Validate(policy);
            AllowUpgrade = allowUpgrade;
        }

        public void RecordWarning(string failureId, string description, string[] elements) {
            DismissedWarningCount++;
            string key = string.IsNullOrEmpty(failureId) ? "unknown" : failureId;
            WarningGroup group;
            if (!warningGroups.TryGetValue(key, out group)) {
                if (warningGroups.Count >= MaxGroups) return;
                group = new WarningGroup {
                    FailureId = key,
                    Description = description ?? "",
                    Count = 0
                };
                warningGroups[key] = group;
            }
            group.Count++;
            if (elements != null && group.SampleElements.Count < MaxSampleElements) {
                foreach (var el in elements) {
                    if (group.SampleElements.Count >= MaxSampleElements) break;
                    if (!string.IsNullOrEmpty(el) && !group.SampleElements.Contains(el)) {
                        group.SampleElements.Add(el);
                    }
                }
            }
        }

        public void RecordError(string failureId, string severity, string description, string[] elements) {
            SawErrorFailure = true;
            ErrorFailureCount++;
            if (errors.Count >= MaxErrors) return;
            errors.Add(new {
                failureId = failureId ?? "",
                severity = severity ?? "Error",
                description = description ?? "",
                elements = elements == null ? new string[0] : elements.Take(MaxSampleElements).ToArray()
            });
        }

        public void RecordDialog(string dialogId, string message, bool handled, int? resultCode, string action) {
            if (handled) {
                if (dismissedDialogs.Count < MaxDialogs) {
                    dismissedDialogs.Add(new {
                        dialogId = dialogId ?? "",
                        resultCode = resultCode,
                        action = action ?? "",
                        message = message
                    });
                }
            } else {
                if (unhandledDialogs.Count < MaxDialogs) {
                    unhandledDialogs.Add(new {
                        dialogId = dialogId ?? "",
                        message = message
                    });
                }
            }
        }

        public object ToReport() {
            return new {
                dismissedWarningCount = DismissedWarningCount,
                errorFailureCount = ErrorFailureCount,
                sawErrorFailure = SawErrorFailure,
                warningGroups = warningGroups.Values.Select(g => (object)new {
                    failureId = g.FailureId,
                    description = g.Description,
                    count = g.Count,
                    sampleElements = g.SampleElements.ToArray()
                }).ToArray(),
                errors = errors.ToArray(),
                dismissedDialogs = dismissedDialogs.ToArray(),
                unhandledDialogs = unhandledDialogs.ToArray()
            };
        }
    }
}
