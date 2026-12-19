using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using Autodesk.Revit.DB;
using Autodesk.Revit.UI;

namespace RevitWorkspace {
    internal static class CaptureView {
        private static bool IsCapturable(View view) {
            if (view == null || view.IsTemplate) return false;
            return view is View3D || view is ViewPlan || view is ViewSection || view is ViewDrafting || view is ViewSheet;
        }

        private static View ResolveView(UIApplication app, Document doc, string viewId) {
            if (!string.IsNullOrWhiteSpace(viewId)) {
                var explicitView = doc.GetElement(IdCompat.Parse(viewId.Trim())) as View;
                if (!IsCapturable(explicitView)) throw new ArgumentException("viewId must identify a non-template graphical view or sheet in the target document");
                return explicitView;
            }
            if (app.ActiveUIDocument != null && ReferenceEquals(app.ActiveUIDocument.Document, doc)) {
                var active = app.ActiveUIDocument.ActiveView;
                if (IsCapturable(active)) return active;
            }
            var views3d = new FilteredElementCollector(doc).OfClass(typeof(View3D)).Cast<View3D>()
                .Where(v => !v.IsTemplate).ToList();
            var default3d = views3d.FirstOrDefault(v => string.Equals(v.Name, "{3D}", StringComparison.OrdinalIgnoreCase))
                ?? views3d.FirstOrDefault();
            if (default3d != null) return default3d;
            var anyView = new FilteredElementCollector(doc).OfClass(typeof(View)).Cast<View>().FirstOrDefault(IsCapturable);
            if (anyView == null) throw new InvalidOperationException("Document has no capturable graphical view");
            return anyView;
        }

        private static string ResolveOutputPath(string workspaceRoot, string sessionDir, string jobId, string requestedPath, bool overwrite) {
            if (string.IsNullOrWhiteSpace(requestedPath)) {
                string capturesDir = Path.Combine(sessionDir, "captures");
                Directory.CreateDirectory(capturesDir);
                return Path.Combine(capturesDir, jobId + ".png");
            }
            string full = Path.GetFullPath(Path.IsPathRooted(requestedPath) ? requestedPath : Path.Combine(workspaceRoot, requestedPath));
            string prefix = workspaceRoot.TrimEnd(Path.DirectorySeparatorChar) + Path.DirectorySeparatorChar;
            if (!full.StartsWith(prefix, StringComparison.OrdinalIgnoreCase) || !full.EndsWith(".png", StringComparison.OrdinalIgnoreCase))
                throw new ArgumentException("Capture output path must be a .png inside workspaceRoot");
            string parent = Path.GetDirectoryName(full);
            if (!Directory.Exists(parent)) throw new ArgumentException("Capture output parent directory must exist");
            for (string check = parent; check != null; check = Path.GetDirectoryName(check)) {
                if ((File.GetAttributes(check) & FileAttributes.ReparsePoint) != 0)
                    throw new ArgumentException("Links and junctions are not permitted");
                if (string.Equals(check, workspaceRoot, StringComparison.OrdinalIgnoreCase)) break;
            }
            if (File.Exists(full) && !overwrite)
                throw new IOException("Capture destination exists; overwrite was not authorized");
            return full;
        }

        private static string Sha256(string file) {
            using (var stream = new FileStream(file, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
            using (var sha = SHA256.Create())
                return Lifecycle.Hex(sha.ComputeHash(stream));
        }

        internal static object Capture(UIApplication app, Document doc, Arguments args, string workspaceRoot, string sessionDir, string jobId) {
            if (doc.IsModifiable) throw new InvalidOperationException("Document has an open transaction");
            var view = ResolveView(app, doc, args.viewId);
            int pixelSize = args.pixelSize > 0 ? Math.Max(320, Math.Min(3840, args.pixelSize)) : 1280;
            string outputPath = ResolveOutputPath(workspaceRoot, sessionDir, jobId, args.path, args.overwrite);

            var validIds = new List<ElementId>();
            var missingIds = new List<string>();
            if (args.elementIds != null && args.elementIds.Length > 0) {
                if (args.elementIds.Length > 2000) throw new ArgumentException("At most 2000 elementIds may be isolated per capture");
                foreach (string raw in args.elementIds) {
                    if (string.IsNullOrWhiteSpace(raw)) continue;
                    ElementId eid = IdCompat.Parse(raw.Trim());
                    if (doc.GetElement(eid) != null) validIds.Add(eid);
                    else if (missingIds.Count < 50) missingIds.Add(raw.Trim());
                }
                if (validIds.Count == 0) throw new ArgumentException("None of the requested elementIds exist in the target document");
                if (doc.IsReadOnly) throw new InvalidOperationException("Element isolation capture requires a writable document for temporary rolled-back isolation");
            }

            string tempDir = Path.Combine(Path.GetTempPath(), "RevitBridgeCapture_" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(tempDir);
            try {
                var options = new ImageExportOptions {
                    ZoomType = ZoomFitType.FitToPage,
                    PixelSize = pixelSize,
                    FilePath = Path.Combine(tempDir, "frame"),
                    FitDirection = FitDirectionType.Horizontal,
                    HLRandWFViewsFileType = ImageFileType.PNG,
                    ShadowViewsFileType = ImageFileType.PNG,
                    ImageResolution = ImageResolution.DPI_150,
                    ExportRange = ExportRange.SetOfViews
                };
                options.SetViewsAndSheets(new List<ElementId> { view.Id });

                if (validIds.Count > 0) {
                    using (var tx = new Transaction(doc, "MCP Temporary Capture Isolation")) {
                        tx.Start();
                        try {
                            view.IsolateElementsTemporary(validIds);
                            doc.Regenerate();
                            doc.ExportImage(options);
                        } finally {
                            if (tx.GetStatus() == TransactionStatus.Started) tx.RollBack();
                        }
                    }
                } else {
                    doc.ExportImage(options);
                }

                string produced = Directory.GetFiles(tempDir, "*.png").FirstOrDefault();
                if (produced == null) throw new InvalidOperationException("Revit did not produce a PNG image for view " + view.Name);
                if (File.Exists(outputPath)) File.Delete(outputPath);
                File.Move(produced, outputPath);

                var info = new FileInfo(outputPath);
                return new {
                    path = outputPath,
                    bytes = info.Length,
                    sha256 = Sha256(outputPath),
                    viewId = IdCompat.Value(view.Id).ToString(),
                    viewName = view.Name,
                    viewType = view.ViewType.ToString(),
                    pixelSize = pixelSize,
                    isolatedCount = validIds.Count,
                    missingElementIds = missingIds.ToArray()
                };
            } finally {
                try { Directory.Delete(tempDir, true); } catch { }
            }
        }
    }
}
