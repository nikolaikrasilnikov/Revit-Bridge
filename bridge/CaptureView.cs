using Autodesk.Revit.DB;
using Autodesk.Revit.UI;

namespace RevitWorkspace {
    internal static class CaptureView {
        internal static object Capture(UIApplication app, Document doc, Arguments args, string workspaceRoot, string sessionDir, string jobId) {
            return AnnotatedCapture.Capture(app, doc, args, workspaceRoot, sessionDir, jobId);
        }
    }
}
