using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Autodesk.Revit.DB;
using Autodesk.Revit.UI;
using RevitColor = Autodesk.Revit.DB.Color;
using RevitTransform = Autodesk.Revit.DB.Transform;
using WpfColor = System.Windows.Media.Color;
using WpfFormattedText = System.Windows.Media.FormattedText;
using WpfPoint = System.Windows.Point;
using WpfRect = System.Windows.Rect;

namespace RevitWorkspace {
    public class HighlightGroup {
        public string[] ids { get; set; }
        public string color { get; set; }
        public string label { get; set; }
    }

    /// <summary>
    /// Level 3 Human-First Navisworks-Style Annotated Capture.
    /// Backwards compatible with CaptureView (viewId, elementIds, pixelSize, path, overwrite)
    /// and adds multi-color highlights, dimOthers ghosting, autoZoom framing, and numbered pill markers
    /// rendered natively via WPF DrawingVisual + RenderTargetBitmap + PngBitmapEncoder.
    /// Every Revit visual override runs inside a Transaction that is ALWAYS rolled back.
    /// </summary>
    internal static class AnnotatedCapture {
        private const int MaxMarkers = 50;

        private sealed class MarkerCandidate {
            public int Index;
            public string ElementId;
            public string Category;
            public string Name;
            public string Group;
            public string ColorHex;
            public WpfColor WpfColor;
            public XYZ WorldCenter;
        }

        private sealed class ProjectionContext {
            public bool Is3D;
            public bool IsPerspective;
            // 2D view affine mapping
            public RevitTransform InverseCropTransform;
            public double MinX, MaxX, MinY, MaxY;
            // 3D view camera basis
            public XYZ Eye;
            public XYZ Right;
            public XYZ Up;
            public XYZ Forward;
            public double MinCx, MaxCx, MinCy, MaxCy;
            public bool Valid;
        }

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

        private static void ParseHexColor(string hex, out byte r, out byte g, out byte b, out string normalized) {
            r = 0xE0; g = 0x31; b = 0x31; // default vivid red
            if (!string.IsNullOrWhiteSpace(hex)) {
                string s = hex.Trim().TrimStart('#');
                if (s.Length == 3) {
                    s = "" + s[0] + s[0] + s[1] + s[1] + s[2] + s[2];
                }
                if (s.Length == 6 &&
                    byte.TryParse(s.Substring(0, 2), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out byte pr) &&
                    byte.TryParse(s.Substring(2, 2), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out byte pg) &&
                    byte.TryParse(s.Substring(4, 2), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out byte pb)) {
                    r = pr; g = pg; b = pb;
                }
            }
            normalized = string.Format(CultureInfo.InvariantCulture, "#{0:X2}{1:X2}{2:X2}", r, g, b);
        }

        private static ElementId FindSolidFillPatternId(Document doc) {
            var fp = new FilteredElementCollector(doc)
                .OfClass(typeof(FillPatternElement))
                .Cast<FillPatternElement>()
                .FirstOrDefault(p => p.GetFillPattern().IsSolidFill);
            return fp != null ? fp.Id : null;
        }

        private static XYZ ElementWorldCenter(Element el, View view) {
            var bb = el.get_BoundingBox(view) ?? el.get_BoundingBox(null);
            if (bb != null) {
                return new XYZ((bb.Min.X + bb.Max.X) * 0.5, (bb.Min.Y + bb.Max.Y) * 0.5, (bb.Min.Z + bb.Max.Z) * 0.5);
            }
            if (el.Location is LocationPoint lp && lp.Point != null) return lp.Point;
            if (el.Location is LocationCurve lc && lc.Curve != null) {
                try { return lc.Curve.Evaluate(0.5, true); } catch { }
            }
            return null;
        }

        private static BoundingBoxXYZ UnionWorldBbox(Document doc, IEnumerable<ElementId> ids, View view) {
            double minX = double.MaxValue, minY = double.MaxValue, minZ = double.MaxValue;
            double maxX = double.MinValue, maxY = double.MinValue, maxZ = double.MinValue;
            bool any = false;

            foreach (var id in ids) {
                var el = doc.GetElement(id);
                if (el == null) continue;
                var bb = el.get_BoundingBox(view) ?? el.get_BoundingBox(null);
                if (bb == null) continue;
                var tf = bb.Transform ?? RevitTransform.Identity;
                foreach (var corner in BoxCorners(bb.Min, bb.Max)) {
                    var w = tf.OfPoint(corner);
                    if (w.X < minX) minX = w.X;
                    if (w.Y < minY) minY = w.Y;
                    if (w.Z < minZ) minZ = w.Z;
                    if (w.X > maxX) maxX = w.X;
                    if (w.Y > maxY) maxY = w.Y;
                    if (w.Z > maxZ) maxZ = w.Z;
                    any = true;
                }
            }
            if (!any) return null;
            return new BoundingBoxXYZ {
                Min = new XYZ(minX, minY, minZ),
                Max = new XYZ(maxX, maxY, maxZ)
            };
        }

        private static XYZ[] BoxCorners(XYZ min, XYZ max) {
            return new[] {
                new XYZ(min.X, min.Y, min.Z),
                new XYZ(max.X, min.Y, min.Z),
                new XYZ(min.X, max.Y, min.Z),
                new XYZ(max.X, max.Y, min.Z),
                new XYZ(min.X, min.Y, max.Z),
                new XYZ(max.X, min.Y, max.Z),
                new XYZ(min.X, max.Y, max.Z),
                new XYZ(max.X, max.Y, max.Z)
            };
        }

        private static void ApplyAutoZoom(Document doc, View view, IEnumerable<ElementId> focusIds) {
            var worldBox = UnionWorldBbox(doc, focusIds, view);
            if (worldBox == null) return;

            double spanX = Math.Max(worldBox.Max.X - worldBox.Min.X, 1.0);
            double spanY = Math.Max(worldBox.Max.Y - worldBox.Min.Y, 1.0);
            double spanZ = Math.Max(worldBox.Max.Z - worldBox.Min.Z, 1.0);

            if (view is View3D view3d) {
                double padX = Math.Max(spanX * 0.15, 1.0);
                double padY = Math.Max(spanY * 0.15, 1.0);
                double padZ = Math.Max(spanZ * 0.15, 1.0);
                var padded = new BoundingBoxXYZ {
                    Min = new XYZ(worldBox.Min.X - padX, worldBox.Min.Y - padY, worldBox.Min.Z - padZ),
                    Max = new XYZ(worldBox.Max.X + padX, worldBox.Max.Y + padY, worldBox.Max.Z + padZ)
                };
                view3d.SetSectionBox(padded);
                view3d.IsSectionBoxActive = true;
            } else if (view is ViewPlan || view is ViewSection) {
                var crop = view.CropBox;
                if (crop == null || crop.Transform == null) return;
                var inv = crop.Transform.Inverse;
                double minX = double.MaxValue, minY = double.MaxValue;
                double maxX = double.MinValue, maxY = double.MinValue;
                foreach (var c in BoxCorners(worldBox.Min, worldBox.Max)) {
                    var loc = inv.OfPoint(c);
                    if (loc.X < minX) minX = loc.X;
                    if (loc.Y < minY) minY = loc.Y;
                    if (loc.X > maxX) maxX = loc.X;
                    if (loc.Y > maxY) maxY = loc.Y;
                }
                double dx = Math.Max(maxX - minX, 2.0);
                double dy = Math.Max(maxY - minY, 2.0);
                double px = Math.Max(dx * 0.15, 1.0);
                double py = Math.Max(dy * 0.15, 1.0);

                var newCrop = new BoundingBoxXYZ {
                    Transform = crop.Transform,
                    Min = new XYZ(minX - px, minY - py, crop.Min.Z),
                    Max = new XYZ(maxX + px, maxY + py, crop.Max.Z)
                };
                view.CropBoxActive = true;
                view.CropBox = newCrop;
                try { view.CropBoxVisible = false; } catch { }
                try {
                    var pAnn = view.get_Parameter(BuiltInParameter.VIEWER_ANNOTATION_CROP_ACTIVE);
                    if (pAnn != null && !pAnn.IsReadOnly) pAnn.Set(1);
                    var cropMgr = view.GetCropRegionShapeManager();
                    if (cropMgr != null) {
                        cropMgr.LeftAnnotationCropOffset = 0.02;
                        cropMgr.RightAnnotationCropOffset = 0.02;
                        cropMgr.TopAnnotationCropOffset = 0.02;
                        cropMgr.BottomAnnotationCropOffset = 0.02;
                    }
                } catch { }
            }
        }

        private static ProjectionContext CaptureProjection(Document doc, View view, IEnumerable<ElementId> fallbackIds) {
            var ctx = new ProjectionContext();
            try {
                if (view is View3D view3d) {
                    ctx.Is3D = true;
                    ctx.IsPerspective = view3d.IsPerspective;
                    var orient = view3d.GetOrientation();
                    ctx.Eye = orient.EyePosition;
                    ctx.Forward = orient.ForwardDirection.Normalize();
                    XYZ rawUp = orient.UpDirection.Normalize();
                    ctx.Right = ctx.Forward.CrossProduct(rawUp).Normalize();
                    ctx.Up = ctx.Right.CrossProduct(ctx.Forward).Normalize();

                    BoundingBoxXYZ extentBox = null;
                    if (view3d.IsSectionBoxActive) {
                        extentBox = view3d.GetSectionBox();
                    }
                    if (extentBox == null) {
                        var visibleIds = new FilteredElementCollector(doc, view.Id)
                            .WhereElementIsNotElementType()
                            .Where(e => e.Category != null && e.Category.CategoryType == CategoryType.Model)
                            .Select(e => e.Id)
                            .Take(2000)
                            .ToList();
                        extentBox = UnionWorldBbox(doc, visibleIds.Count > 0 ? visibleIds : fallbackIds, view);
                    }
                    if (extentBox == null) return ctx;

                    var tf = extentBox.Transform ?? RevitTransform.Identity;
                    double minCx = double.MaxValue, maxCx = double.MinValue;
                    double minCy = double.MaxValue, maxCy = double.MinValue;
                    foreach (var c in BoxCorners(extentBox.Min, extentBox.Max)) {
                        var w = tf.OfPoint(c);
                        double cx, cy;
                        if (Project3D(ctx, w, out cx, out cy)) {
                            if (cx < minCx) minCx = cx;
                            if (cx > maxCx) maxCx = cx;
                            if (cy < minCy) minCy = cy;
                            if (cy > maxCy) maxCy = cy;
                        }
                    }
                    if (maxCx > minCx && maxCy > minCy) {
                        ctx.MinCx = minCx; ctx.MaxCx = maxCx;
                        ctx.MinCy = minCy; ctx.MaxCy = maxCy;
                        ctx.Valid = true;
                    }
                } else {
                    ctx.Is3D = false;
                    var crop = view.CropBox;
                    if (crop != null && crop.Transform != null && view.CropBoxActive) {
                        ctx.InverseCropTransform = crop.Transform.Inverse;
                        ctx.MinX = crop.Min.X; ctx.MaxX = crop.Max.X;
                        ctx.MinY = crop.Min.Y; ctx.MaxY = crop.Max.Y;
                        ctx.Valid = ctx.MaxX > ctx.MinX && ctx.MaxY > ctx.MinY;
                    } else if (crop != null && crop.Transform != null) {
                        ctx.InverseCropTransform = crop.Transform.Inverse;
                        var visibleIds = new FilteredElementCollector(doc, view.Id)
                            .WhereElementIsNotElementType()
                            .Where(e => e.Category != null && e.Category.CategoryType == CategoryType.Model)
                            .Select(e => e.Id)
                            .Take(2000)
                            .ToList();
                        var worldBox = UnionWorldBbox(doc, visibleIds.Count > 0 ? visibleIds : fallbackIds, view);
                        if (worldBox != null) {
                            double minX = double.MaxValue, maxX = double.MinValue;
                            double minY = double.MaxValue, maxY = double.MinValue;
                            foreach (var c in BoxCorners(worldBox.Min, worldBox.Max)) {
                                var loc = ctx.InverseCropTransform.OfPoint(c);
                                if (loc.X < minX) minX = loc.X;
                                if (loc.X > maxX) maxX = loc.X;
                                if (loc.Y < minY) minY = loc.Y;
                                if (loc.Y > maxY) maxY = loc.Y;
                            }
                            if (maxX > minX && maxY > minY) {
                                ctx.MinX = minX; ctx.MaxX = maxX;
                                ctx.MinY = minY; ctx.MaxY = maxY;
                                ctx.Valid = true;
                            }
                        }
                    }
                }
            } catch {
                ctx.Valid = false;
            }
            return ctx;
        }

        private static bool Project3D(ProjectionContext ctx, XYZ worldPt, out double cx, out double cy) {
            XYZ d = worldPt - ctx.Eye;
            if (ctx.IsPerspective) {
                double depth = d.DotProduct(ctx.Forward);
                if (depth <= 1e-4) { cx = 0; cy = 0; return false; }
                cx = d.DotProduct(ctx.Right) / depth;
                cy = d.DotProduct(ctx.Up) / depth;
                return true;
            }
            cx = d.DotProduct(ctx.Right);
            cy = d.DotProduct(ctx.Up);
            return true;
        }

        private static bool ProjectToNormalized(ProjectionContext ctx, XYZ worldPt, out double u, out double v) {
            u = 0.5; v = 0.5;
            if (!ctx.Valid || worldPt == null) return false;
            if (ctx.Is3D) {
                double cx, cy;
                if (!Project3D(ctx, worldPt, out cx, out cy)) return false;
                double spanX = ctx.MaxCx - ctx.MinCx;
                double spanY = ctx.MaxCy - ctx.MinCy;
                if (spanX <= 1e-6 || spanY <= 1e-6) return false;
                u = (cx - ctx.MinCx) / spanX;
                v = 1.0 - (cy - ctx.MinCy) / spanY;
            } else {
                var loc = ctx.InverseCropTransform.OfPoint(worldPt);
                double spanX = ctx.MaxX - ctx.MinX;
                double spanY = ctx.MaxY - ctx.MinY;
                if (spanX <= 1e-6 || spanY <= 1e-6) return false;
                u = (loc.X - ctx.MinX) / spanX;
                v = 1.0 - (loc.Y - ctx.MinY) / spanY;
            }
            u = Math.Max(0.03, Math.Min(0.97, u));
            v = Math.Max(0.03, Math.Min(0.97, v));
            return true;
        }

        private static BitmapImage LoadBitmapUnlocked(string pngPath) {
            byte[] data = File.ReadAllBytes(pngPath);
            using (var ms = new MemoryStream(data)) {
                var bmp = new BitmapImage();
                bmp.BeginInit();
                bmp.CacheOption = BitmapCacheOption.OnLoad;
                bmp.StreamSource = ms;
                bmp.EndInit();
                bmp.Freeze();
                return bmp;
            }
        }

        private static WpfRect DetectContentBounds(BitmapImage sourceBitmap) {
            int width = sourceBitmap.PixelWidth;
            int height = sourceBitmap.PixelHeight;
            try {
                var bgra = new FormatConvertedBitmap(sourceBitmap, PixelFormats.Bgra32, null, 0);
                int stride = width * 4;
                byte[] pixels = new byte[stride * height];
                bgra.CopyPixels(pixels, stride, 0);

                int minX = width, minY = height, maxX = -1, maxY = -1;
                // Sample every 2nd pixel for speed (~2ms on 1440px bitmap)
                for (int y = 0; y < height; y += 2) {
                    int row = y * stride;
                    for (int x = 0; x < width; x += 2) {
                        int idx = row + x * 4;
                        byte b = pixels[idx];
                        byte g = pixels[idx + 1];
                        byte r = pixels[idx + 2];
                        byte a = pixels[idx + 3];
                        if (a > 10 && (r < 248 || g < 248 || b < 248)) {
                            if (x < minX) minX = x;
                            if (x > maxX) maxX = x;
                            if (y < minY) minY = y;
                            if (y > maxY) maxY = y;
                        }
                    }
                }
                if (maxX > minX + 32 && maxY > minY + 32) {
                    return new WpfRect(minX, minY, maxX - minX, maxY - minY);
                }
            } catch { }
            return new WpfRect(0, 0, width, height);
        }

        private static string Truncate(string s, int maxChars) {
            if (string.IsNullOrEmpty(s) || s.Length <= maxChars) return s ?? "";
            return s.Substring(0, Math.Max(1, maxChars - 1)) + "…";
        }

        private static List<object> RenderMarkersAndSave(
            string pngPath,
            BitmapImage sourceBitmap,
            List<MarkerCandidate> candidates,
            ProjectionContext projection,
            string viewName,
            bool showLegend,
            out int outWidth,
            out int outHeight) {

            int width = sourceBitmap.PixelWidth;
            int height = sourceBitmap.PixelHeight;
            var contentRect = DetectContentBounds(sourceBitmap);
            var legend = new List<object>();

            double refDim = Math.Max(width, height);
            double fontSize = Math.Max(15.0, Math.Min(40.0, refDim / 50.0));
            double padX = Math.Round(fontSize * 0.55);
            double padY = Math.Round(fontSize * 0.24);
            var typeface = new Typeface(new FontFamily("Segoe UI"), FontStyles.Normal, FontWeights.Bold, FontStretches.Normal);
            var regularFace = new Typeface(new FontFamily("Segoe UI"), FontStyles.Normal, FontWeights.Normal, FontStretches.Normal);
            var monoFace = new Typeface(new FontFamily("Cascadia Mono, Consolas, Courier New"), FontStyles.Normal, FontWeights.Normal, FontStretches.Normal);

            var placedRects = new List<WpfRect>();
            var drawItems = new List<Tuple<MarkerCandidate, string, WpfPoint, WpfRect, WpfFormattedText, Brush>>();

            foreach (var cand in candidates) {
                double u, v;
                if (!ProjectToNormalized(projection, cand.WorldCenter, out u, out v)) {
                    int idx = cand.Index - 1;
                    u = 0.08 + (idx % 10) * 0.09;
                    v = 0.08 + (idx / 10) * 0.12;
                }

                string tag = "#" + cand.Index;
                double luminance = 0.299 * cand.WpfColor.R + 0.587 * cand.WpfColor.G + 0.114 * cand.WpfColor.B;
                Brush textBrush = luminance > 186 ? Brushes.Black : Brushes.White;

                var ft = new WpfFormattedText(
                    tag,
                    CultureInfo.InvariantCulture,
                    FlowDirection.LeftToRight,
                    typeface,
                    fontSize,
                    textBrush,
                    1.0);

                double pillW = Math.Max(ft.Width + padX * 2.0, fontSize * 1.9);
                double pillH = ft.Height + padY * 2.0;

                // Map normalized [0..1] onto actual rendered non-white content bounds for crisp alignment
                double anchorX = contentRect.X + u * contentRect.Width;
                double anchorY = contentRect.Y + v * contentRect.Height;
                WpfRect chosen = PlaceWithoutOverlap(anchorX, anchorY, pillW, pillH, width, height, placedRects);
                placedRects.Add(chosen);

                double finalCenterX = chosen.X + chosen.Width * 0.5;
                double finalCenterY = chosen.Y + chosen.Height * 0.5;

                drawItems.Add(Tuple.Create(cand, tag, new WpfPoint(anchorX, anchorY), chosen, ft, textBrush));
                legend.Add(new {
                    tag = tag,
                    elementId = cand.ElementId,
                    category = cand.Category,
                    name = cand.Name,
                    group = cand.Group,
                    color = cand.ColorHex,
                    xPct = Math.Round((finalCenterX / Math.Max(1, width)) * 100.0, 1),
                    yPct = Math.Round((finalCenterY / Math.Max(1, height)) * 100.0, 1)
                });
            }

            // Compute Studio Legend Footer height (bim/dev DESIGN.md dark palette)
            double footerFont = Math.Max(13.0, Math.Min(20.0, width / 82.0));
            double footerPadX = Math.Round(footerFont * 1.35);
            double footerHeaderH = Math.Round(footerFont * 2.5);
            double rowH = Math.Round(footerFont * 1.95);
            int cols = width >= 1200 ? 3 : (width >= 760 ? 2 : 1);
            int rows = showLegend && candidates.Count > 0 ? (int)Math.Ceiling(candidates.Count / (double)cols) : 0;
            int footerH = showLegend && candidates.Count > 0
                ? (int)Math.Round(footerHeaderH + rows * rowH + footerFont * 1.1)
                : 0;

            outWidth = width;
            outHeight = height + footerH;

            var visual = new DrawingVisual();
            using (var dc = visual.RenderOpen()) {
                dc.DrawImage(sourceBitmap, new WpfRect(0, 0, width, height));

                var shadowBrush = new SolidColorBrush(WpfColor.FromArgb(120, 0, 0, 0));
                shadowBrush.Freeze();
                var haloPen = new Pen(Brushes.White, Math.Max(2.2, fontSize * 0.11));
                haloPen.Freeze();
                var leaderOuterPen = new Pen(Brushes.White, Math.Max(3.2, fontSize * 0.16));
                leaderOuterPen.Freeze();

                foreach (var item in drawItems) {
                    var cand = item.Item1;
                    var anchor = item.Item3;
                    var rect = item.Item4;
                    var ft = item.Item5;

                    var fillBrush = new SolidColorBrush(cand.WpfColor);
                    fillBrush.Freeze();
                    var leaderInnerPen = new Pen(fillBrush, Math.Max(1.6, fontSize * 0.08));
                    leaderInnerPen.Freeze();

                    var pillCenter = new WpfPoint(rect.X + rect.Width * 0.5, rect.Y + rect.Height * 0.5);
                    double dist = Math.Sqrt(Math.Pow(pillCenter.X - anchor.X, 2) + Math.Pow(pillCenter.Y - anchor.Y, 2));
                    if (dist > rect.Height * 0.7) {
                        dc.DrawLine(leaderOuterPen, anchor, pillCenter);
                        dc.DrawLine(leaderInnerPen, anchor, pillCenter);
                        dc.DrawEllipse(fillBrush, haloPen, anchor, Math.Max(3.5, fontSize * 0.18), Math.Max(3.5, fontSize * 0.18));
                    }

                    double radius = rect.Height * 0.5;
                    var shadowRect = new WpfRect(rect.X + 1.5, rect.Y + 2.0, rect.Width, rect.Height);
                    dc.DrawRoundedRectangle(shadowBrush, null, shadowRect, radius, radius);
                    dc.DrawRoundedRectangle(fillBrush, haloPen, rect, radius, radius);

                    var textOrigin = new WpfPoint(
                        rect.X + (rect.Width - ft.Width) * 0.5,
                        rect.Y + (rect.Height - ft.Height) * 0.5);
                    dc.DrawText(ft, textOrigin);
                }

                // Draw Studio Legend Footer cleanly below the drawing (never obscures geometry)
                if (footerH > 0) {
                    var shellBrush = new SolidColorBrush(WpfColor.FromRgb(0x1E, 0x22, 0x29)); shellBrush.Freeze();
                    var surfaceBrush = new SolidColorBrush(WpfColor.FromRgb(0x25, 0x2A, 0x33)); surfaceBrush.Freeze();
                    var linePen = new Pen(new SolidColorBrush(WpfColor.FromRgb(0x34, 0x3B, 0x48)), 1.5); linePen.Freeze();
                    var inkBrush = new SolidColorBrush(WpfColor.FromRgb(0xD8, 0xDD, 0xE6)); inkBrush.Freeze();
                    var mutedBrush = new SolidColorBrush(WpfColor.FromRgb(0xA6, 0xAE, 0xBA)); mutedBrush.Freeze();

                    dc.DrawRectangle(shellBrush, null, new WpfRect(0, height, width, footerH));
                    dc.DrawLine(linePen, new WpfPoint(0, height + 0.75), new WpfPoint(width, height + 0.75));

                    // Footer header: view title + group chips
                    var titleText = new WpfFormattedText(
                        "Revit Bridge · " + Truncate(viewName, 48),
                        CultureInfo.InvariantCulture,
                        FlowDirection.LeftToRight,
                        typeface,
                        footerFont,
                        inkBrush,
                        1.0);
                    dc.DrawText(titleText, new WpfPoint(footerPadX, height + (footerHeaderH - titleText.Height) * 0.5));

                    var groups = candidates
                        .GroupBy(c => c.Group)
                        .Select(g => new { Label = g.Key, Color = g.First().WpfColor, Count = g.Count() })
                        .ToList();
                    double chipRight = width - footerPadX;
                    for (int gi = groups.Count - 1; gi >= 0; gi--) {
                        var grp = groups[gi];
                        var grpText = new WpfFormattedText(
                            string.Format(CultureInfo.InvariantCulture, "{0} ({1})", Truncate(grp.Label, 24), grp.Count),
                            CultureInfo.InvariantCulture,
                            FlowDirection.LeftToRight,
                            regularFace,
                            footerFont * 0.88,
                            inkBrush,
                            1.0);
                        double dotR = footerFont * 0.30;
                        double chipW = dotR * 2 + footerFont * 1.4 + grpText.Width;
                        double chipH = footerFont * 1.55;
                        double chipX = chipRight - chipW;
                        double chipY = height + (footerHeaderH - chipH) * 0.5;
                        if (chipX > footerPadX + titleText.Width + 16) {
                            dc.DrawRoundedRectangle(surfaceBrush, linePen, new WpfRect(chipX, chipY, chipW, chipH), chipH * 0.5, chipH * 0.5);
                            var dotBrush = new SolidColorBrush(grp.Color); dotBrush.Freeze();
                            dc.DrawEllipse(dotBrush, null, new WpfPoint(chipX + footerFont * 0.65, chipY + chipH * 0.5), dotR, dotR);
                            dc.DrawText(grpText, new WpfPoint(chipX + footerFont * 1.15, chipY + (chipH - grpText.Height) * 0.5));
                            chipRight = chipX - 10;
                        }
                    }

                    dc.DrawLine(linePen, new WpfPoint(footerPadX, height + footerHeaderH), new WpfPoint(width - footerPadX, height + footerHeaderH));

                    double colW = (width - footerPadX * 2.0) / cols;
                    double gridTop = height + footerHeaderH + footerFont * 0.45;
                    int maxNameChars = cols == 3 ? 26 : (cols == 2 ? 38 : 64);

                    for (int i = 0; i < candidates.Count; i++) {
                        var cand = candidates[i];
                        int col = i % cols;
                        int row = i / cols;
                        double cellX = footerPadX + col * colW;
                        double cellY = gridTop + row * rowH;

                        string badgeTag = "#" + cand.Index;
                        double lum = 0.299 * cand.WpfColor.R + 0.587 * cand.WpfColor.G + 0.114 * cand.WpfColor.B;
                        Brush bTextBrush = lum > 186 ? Brushes.Black : Brushes.White;
                        var bFt = new WpfFormattedText(badgeTag, CultureInfo.InvariantCulture, FlowDirection.LeftToRight, typeface, footerFont * 0.82, bTextBrush, 1.0);
                        double bW = Math.Max(bFt.Width + footerFont * 0.75, footerFont * 1.9);
                        double bH = footerFont * 1.35;
                        var bFill = new SolidColorBrush(cand.WpfColor); bFill.Freeze();
                        var bRect = new WpfRect(cellX, cellY + (rowH - bH) * 0.5, bW, bH);
                        dc.DrawRoundedRectangle(bFill, null, bRect, bH * 0.5, bH * 0.5);
                        dc.DrawText(bFt, new WpfPoint(bRect.X + (bW - bFt.Width) * 0.5, bRect.Y + (bH - bFt.Height) * 0.5));

                        string labelMain = Truncate(string.IsNullOrWhiteSpace(cand.Name) ? (cand.Category ?? "Element") : cand.Name, maxNameChars);
                        var nameFt = new WpfFormattedText(labelMain, CultureInfo.InvariantCulture, FlowDirection.LeftToRight, regularFace, footerFont * 0.86, inkBrush, 1.0);
                        double textX = bRect.Right + footerFont * 0.55;
                        dc.DrawText(nameFt, new WpfPoint(textX, cellY + (rowH - nameFt.Height) * 0.5));

                        var idFt = new WpfFormattedText("ID " + cand.ElementId, CultureInfo.InvariantCulture, FlowDirection.LeftToRight, monoFace, footerFont * 0.76, mutedBrush, 1.0);
                        double idX = textX + nameFt.Width + footerFont * 0.5;
                        if (idX + idFt.Width < cellX + colW - 8) {
                            dc.DrawText(idFt, new WpfPoint(idX, cellY + (rowH - idFt.Height) * 0.5));
                        }
                    }
                }
            }

            var rtb = new RenderTargetBitmap(outWidth, outHeight, 96, 96, PixelFormats.Pbgra32);
            rtb.Render(visual);
            rtb.Freeze();

            var encoder = new PngBitmapEncoder();
            encoder.Frames.Add(BitmapFrame.Create(rtb));
            using (var fs = new FileStream(pngPath, FileMode.Create, FileAccess.Write, FileShare.None)) {
                encoder.Save(fs);
            }

            return legend;
        }

        private static WpfRect PlaceWithoutOverlap(
            double anchorX, double anchorY,
            double pillW, double pillH,
            int imgW, int imgH,
            List<WpfRect> placed) {

            const double margin = 6.0;
            const double pad = 4.0;

            WpfRect MakeClamped(double cx, double cy) {
                double x = Math.Max(margin, Math.Min(imgW - pillW - margin, cx - pillW * 0.5));
                double y = Math.Max(margin, Math.Min(imgH - pillH - margin, cy - pillH * 0.5));
                return new WpfRect(x, y, pillW, pillH);
            }

            bool Overlaps(WpfRect candidate) {
                var inflated = new WpfRect(candidate.X - pad, candidate.Y - pad, candidate.Width + pad * 2, candidate.Height + pad * 2);
                for (int i = 0; i < placed.Count; i++) {
                    if (inflated.IntersectsWith(placed[i])) return true;
                }
                return false;
            }

            var initial = MakeClamped(anchorX, anchorY);
            if (!Overlaps(initial)) return initial;

            double stepX = pillW * 0.65;
            double stepY = pillH * 1.15;
            double[,] dirs = {
                { 0, -1 }, { 1, 0 }, { 0, 1 }, { -1, 0 },
                { 1, -1 }, { 1, 1 }, { -1, 1 }, { -1, -1 }
            };

            for (int ring = 1; ring <= 8; ring++) {
                for (int d = 0; d < 8; d++) {
                    double cx = anchorX + dirs[d, 0] * stepX * ring;
                    double cy = anchorY + dirs[d, 1] * stepY * ring;
                    var cand = MakeClamped(cx, cy);
                    if (!Overlaps(cand)) return cand;
                }
            }
            return initial;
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
            }

            // Parse highlight groups
            var highlightEntries = new List<Tuple<List<ElementId>, RevitColor, WpfColor, string, string>>();
            var highlightedSet = new HashSet<long>();
            var allHighlightIds = new List<ElementId>();
            var markerCandidates = new List<MarkerCandidate>();

            if (args.highlight != null && args.highlight.Length > 0) {
                int groupIdx = 0;
                foreach (var grp in args.highlight) {
                    groupIdx++;
                    if (grp == null || grp.ids == null || grp.ids.Length == 0) continue;
                    byte r, g, b;
                    string hexNorm;
                    ParseHexColor(grp.color, out r, out g, out b, out hexNorm);
                    var rCol = new RevitColor(r, g, b);
                    var wCol = WpfColor.FromRgb(r, g, b);
                    string label = string.IsNullOrWhiteSpace(grp.label) ? "Group " + groupIdx : grp.label.Trim();

                    var groupIds = new List<ElementId>();
                    foreach (string raw in grp.ids) {
                        if (string.IsNullOrWhiteSpace(raw)) continue;
                        ElementId eid = IdCompat.Parse(raw.Trim());
                        var el = doc.GetElement(eid);
                        if (el == null) {
                            if (missingIds.Count < 50) missingIds.Add(raw.Trim());
                            continue;
                        }
                        groupIds.Add(eid);
                        long val = IdCompat.Value(eid);
                        if (highlightedSet.Add(val)) {
                            allHighlightIds.Add(eid);
                            if (markerCandidates.Count < MaxMarkers) {
                                markerCandidates.Add(new MarkerCandidate {
                                    Index = markerCandidates.Count + 1,
                                    ElementId = val.ToString(),
                                    Category = el.Category != null ? el.Category.Name : null,
                                    Name = el.Name,
                                    Group = label,
                                    ColorHex = hexNorm,
                                    WpfColor = wCol,
                                    WorldCenter = ElementWorldCenter(el, view)
                                });
                            }
                        }
                    }
                    if (groupIds.Count > 0) {
                        highlightEntries.Add(Tuple.Create(groupIds, rCol, wCol, hexNorm, label));
                    }
                }
            }

            bool needsTempTransaction = validIds.Count > 0 || highlightEntries.Count > 0 || args.autoZoom;
            if (needsTempTransaction && doc.IsReadOnly) {
                throw new InvalidOperationException("Temporary view isolation, highlights, or autoZoom require a writable document (changes are always rolled back)");
            }

            string tempDir = Path.Combine(Path.GetTempPath(), "RevitBridgeCapture_" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(tempDir);
            ProjectionContext projection = null;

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

                if (needsTempTransaction) {
                    using (var tx = new Transaction(doc, "MCP Temporary Annotated Capture")) {
                        tx.Start();
                        try {
                            ElementId solidFillId = highlightEntries.Count > 0 ? FindSolidFillPatternId(doc) : null;

                            if (args.dimOthers && highlightEntries.Count > 0) {
                                var dimModelOgs = new OverrideGraphicSettings();
                                var gray = new RevitColor(185, 185, 185);
                                dimModelOgs.SetSurfaceTransparency(75);
                                dimModelOgs.SetHalftone(true);
                                dimModelOgs.SetProjectionLineColor(gray);
                                dimModelOgs.SetCutLineColor(gray);

                                var dimAnnotOgs = new OverrideGraphicSettings();
                                var softAnnotGray = new RevitColor(175, 175, 175);
                                dimAnnotOgs.SetHalftone(true);
                                dimAnnotOgs.SetProjectionLineColor(softAnnotGray);

                                long gridsCatId = (long)BuiltInCategory.OST_Grids;
                                long levelsCatId = (long)BuiltInCategory.OST_Levels;

                                foreach (Element el in new FilteredElementCollector(doc, view.Id).WhereElementIsNotElementType()) {
                                    if (el.Category == null) continue;
                                    if (highlightedSet.Contains(IdCompat.Value(el.Id))) continue;
                                    if (el.Category.CategoryType == CategoryType.Model) {
                                        try { view.SetElementOverrides(el.Id, dimModelOgs); } catch { }
                                    } else if (el.Category.CategoryType == CategoryType.Annotation) {
                                        long cid = IdCompat.Value(el.Category.Id);
                                        if (cid == gridsCatId || cid == levelsCatId) continue;
                                        try { view.SetElementOverrides(el.Id, dimAnnotOgs); } catch { }
                                    }
                                }
                            }

                            foreach (var entry in highlightEntries) {
                                var ogs = new OverrideGraphicSettings();
                                var col = entry.Item2;
                                ogs.SetProjectionLineColor(col);
                                ogs.SetCutLineColor(col);
                                ogs.SetHalftone(false);
                                ogs.SetSurfaceTransparency(0);
                                if (solidFillId != null) {
                                    ogs.SetSurfaceForegroundPatternId(solidFillId);
                                    ogs.SetSurfaceForegroundPatternColor(col);
                                    ogs.SetSurfaceForegroundPatternVisible(true);
                                    ogs.SetCutForegroundPatternId(solidFillId);
                                    ogs.SetCutForegroundPatternColor(col);
                                    ogs.SetCutForegroundPatternVisible(true);
                                }
                                foreach (var eid in entry.Item1) {
                                    try { view.SetElementOverrides(eid, ogs); } catch { }
                                }
                            }

                            if (validIds.Count > 0) {
                                view.IsolateElementsTemporary(validIds);
                            }

                            if (args.autoZoom) {
                                var focus = allHighlightIds.Count > 0 ? allHighlightIds : validIds;
                                if (focus.Count > 0) {
                                    ApplyAutoZoom(doc, view, focus);
                                }
                            }

                            doc.Regenerate();

                            if (args.markers && markerCandidates.Count > 0) {
                                // Refresh centers after autoZoom so markers align with the framed view geometry
                                foreach (var cand in markerCandidates) {
                                    var el = doc.GetElement(IdCompat.Parse(cand.ElementId));
                                    if (el != null) {
                                        var fresh = ElementWorldCenter(el, view);
                                        if (fresh != null) cand.WorldCenter = fresh;
                                    }
                                }
                                projection = CaptureProjection(doc, view, allHighlightIds);
                            }

                            doc.ExportImage(options);
                        } finally {
                            // ALWAYS roll back so the Revit model is never mutated.
                            if (tx.GetStatus() == TransactionStatus.Started) tx.RollBack();
                        }
                    }
                } else {
                    if (args.markers && markerCandidates.Count > 0) {
                        projection = CaptureProjection(doc, view, allHighlightIds);
                    }
                    doc.ExportImage(options);
                }

                string produced = Directory.GetFiles(tempDir, "*.png").FirstOrDefault();
                if (produced == null) throw new InvalidOperationException("Revit did not produce a PNG image for view " + view.Name);
                if (File.Exists(outputPath)) File.Delete(outputPath);
                File.Move(produced, outputPath);

                var bmp = LoadBitmapUnlocked(outputPath);
                int width = bmp.PixelWidth;
                int height = bmp.PixelHeight;
                List<object> legend = new List<object>();
                bool drawLegend = args.showLegend ?? true;

                if (args.markers && markerCandidates.Count > 0) {
                    legend = RenderMarkersAndSave(outputPath, bmp, markerCandidates, projection ?? new ProjectionContext(), view.Name, drawLegend, out width, out height);
                } else if (markerCandidates.Count > 0) {
                    foreach (var cand in markerCandidates) {
                        legend.Add(new {
                            tag = "#" + cand.Index,
                            elementId = cand.ElementId,
                            category = cand.Category,
                            name = cand.Name,
                            group = cand.Group,
                            color = cand.ColorHex,
                            xPct = (double?)null,
                            yPct = (double?)null
                        });
                    }
                }

                var info = new FileInfo(outputPath);
                return new {
                    path = outputPath,
                    width = width,
                    height = height,
                    bytes = info.Length,
                    sha256 = Sha256(outputPath),
                    viewId = IdCompat.Value(view.Id).ToString(),
                    viewName = view.Name,
                    viewType = view.ViewType.ToString(),
                    pixelSize = pixelSize,
                    isolatedCount = validIds.Count,
                    highlightedCount = allHighlightIds.Count,
                    missingElementIds = missingIds.ToArray(),
                    legend = legend.ToArray()
                };
            } finally {
                try { Directory.Delete(tempDir, true); } catch { }
            }
        }
    }
}
