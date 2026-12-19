using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Autodesk.Revit.Attributes;
using Autodesk.Revit.DB;
using Autodesk.Revit.UI;
using Microsoft.Win32;
using WpfColor = System.Windows.Media.Color;
using WpfEllipse = System.Windows.Shapes.Ellipse;
using WpfGrid = System.Windows.Controls.Grid;
using WpfPath = System.Windows.Shapes.Path;
using WpfPoint = System.Windows.Point;
using WpfTextBox = System.Windows.Controls.TextBox;

namespace RevitWorkspace {
    public class SavedToolParameter {
        public string name { get; set; }
        public string description { get; set; }
        public string defaultValue { get; set; }
    }

    public class SavedToolItem {
        public string name { get; set; }
        public string title { get; set; }
        public string description { get; set; }
        public string code { get; set; }
        public string transactionMode { get; set; }
        public SavedToolParameter[] parameters { get; set; }
        public string pack { get; set; }
        public bool showOnRibbon { get; set; }
        public string sha256 { get; set; }
        public int revision { get; set; }
        public string createdUtc { get; set; }
        public string updatedUtc { get; set; }
    }

    public class SavedToolLibrary {
        public int schemaVersion { get; set; }
        public string updatedUtc { get; set; }
        public SavedToolItem[] tools { get; set; }
    }

    public class SavedToolPack {
        public string format { get; set; }
        public int schemaVersion { get; set; }
        public string packName { get; set; }
        public string description { get; set; }
        public string exportedUtc { get; set; }
        public SavedToolItem[] tools { get; set; }
    }

    public class ReadOnlyLockState {
        public bool readOnly { get; set; }
        public string reason { get; set; }
        public string updatedUtc { get; set; }
    }

    public class AiClientInfo {
        public string id { get; set; }
        public string name { get; set; }
        public bool detected { get; set; }
        public bool connected { get; set; }
        public string configPath { get; set; }
    }

    public class AiClientList {
        public string serverPath { get; set; }
        public AiClientInfo[] clients { get; set; }
    }

    internal sealed class StudioPalette {
        public SolidColorBrush Shell;
        public SolidColorBrush Surface;
        public SolidColorBrush Hover;
        public SolidColorBrush Line;
        public SolidColorBrush Ink;
        public SolidColorBrush Muted;
        public SolidColorBrush Accent;
        public SolidColorBrush AccentFg;
        public SolidColorBrush AccentTint;
        public SolidColorBrush Ok;
        public SolidColorBrush OkTint;
        public SolidColorBrush Warn;
        public SolidColorBrush WarnTint;
        public SolidColorBrush Danger;
        public SolidColorBrush DangerTint;
        public SolidColorBrush CodeBg;
        public bool IsDark;

        private static SolidColorBrush B(byte r, byte g, byte b, byte a = 255) {
            var brush = new SolidColorBrush(WpfColor.FromArgb(a, r, g, b));
            brush.Freeze();
            return brush;
        }

        public static readonly StudioPalette Light = new StudioPalette {
            IsDark = false,
            Shell = B(0xF5, 0xF6, 0xF8),
            Surface = B(0xFB, 0xFC, 0xFD),
            Hover = B(0xEE, 0xF1, 0xF5),
            Line = B(0xE2, 0xE6, 0xEC),
            Ink = B(0x24, 0x29, 0x33),
            Muted = B(0x56, 0x5E, 0x6C),
            Accent = B(0x1A, 0x6F, 0xD1),
            AccentFg = B(0xFB, 0xFC, 0xFD),
            AccentTint = B(0x1A, 0x6F, 0xD1, 26),
            Ok = B(0x1D, 0x83, 0x54),
            OkTint = B(0x1D, 0x83, 0x54, 28),
            Warn = B(0xB4, 0x53, 0x09),
            WarnTint = B(0xB4, 0x53, 0x09, 28),
            Danger = B(0xC8, 0x40, 0x31),
            DangerTint = B(0xC8, 0x40, 0x31, 22),
            CodeBg = B(0xF1, 0xF3, 0xF6)
        };

        public static readonly StudioPalette Dark = new StudioPalette {
            IsDark = true,
            Shell = B(0x1E, 0x22, 0x29),
            Surface = B(0x25, 0x2A, 0x33),
            Hover = B(0x2E, 0x34, 0x40),
            Line = B(0x34, 0x3B, 0x48),
            Ink = B(0xD8, 0xDD, 0xE6),
            Muted = B(0xA6, 0xAE, 0xBA),
            Accent = B(0x4B, 0x95, 0xEC),
            AccentFg = B(0x0F, 0x14, 0x1B),
            AccentTint = B(0x4B, 0x95, 0xEC, 40),
            Ok = B(0x38, 0xB8, 0x7C),
            OkTint = B(0x38, 0xB8, 0x7C, 38),
            Warn = B(0xE2, 0xA0, 0x3F),
            WarnTint = B(0xE2, 0xA0, 0x3F, 40),
            Danger = B(0xE0, 0x63, 0x56),
            DangerTint = B(0xE0, 0x63, 0x56, 36),
            CodeBg = B(0x18, 0x1C, 0x22)
        };
    }

    internal static class StudioIcons {
        // Official bim/dev isometric house mark normalized in 0..96 x 0..96 space.
        private const string BimDevGablePath = "M 8.00,64.71 L 36.72,82.05 L 36.72,58.22 L 22.36,29.13 L 8.00,40.88 Z";
        private const string BimDevCreasePath = "M 36.72,82.05 L 36.72,58.22 M 36.72,58.22 L 22.36,29.13 M 36.72,58.22 L 88.00,43.05";
        private const string BimDevHullPath = "M 8.00,40.88 L 22.36,29.13 L 73.64,13.95 L 88.00,43.05 L 88.00,66.87 L 36.72,82.05 L 8.00,64.71 Z";
        private const string BimDevDoorPath = "M 65.44,73.55 L 75.69,70.51 L 75.69,53.36 L 65.44,56.39 Z";

        internal static UIElement CreateBimDevMark(double size, Brush color) {
            var canvas = new Canvas { Width = 96, Height = 96 };
            canvas.Children.Add(new WpfPath { Data = Geometry.Parse(BimDevGablePath), Fill = color });
            canvas.Children.Add(new WpfPath {
                Data = Geometry.Parse(BimDevCreasePath),
                Stroke = color,
                StrokeThickness = 2.6,
                StrokeStartLineCap = PenLineCap.Round,
                StrokeEndLineCap = PenLineCap.Round,
                StrokeLineJoin = PenLineJoin.Round
            });
            canvas.Children.Add(new WpfPath {
                Data = Geometry.Parse(BimDevHullPath),
                Stroke = color,
                StrokeThickness = 5.0,
                StrokeLineJoin = PenLineJoin.Round
            });
            canvas.Children.Add(new WpfPath { Data = Geometry.Parse(BimDevDoorPath), Fill = color });
            return new Viewbox {
                Width = size,
                Height = size,
                Stretch = Stretch.Uniform,
                Child = canvas
            };
        }

        internal static UIElement CreateStrokeIcon(string pathData, double size, Brush stroke, double strokeWidth = 1.6) {
            var canvas = new Canvas { Width = 24, Height = 24 };
            canvas.Children.Add(new WpfPath {
                Data = Geometry.Parse(pathData),
                Stroke = stroke,
                StrokeThickness = strokeWidth,
                StrokeStartLineCap = PenLineCap.Round,
                StrokeEndLineCap = PenLineCap.Round,
                StrokeLineJoin = PenLineJoin.Round
            });
            return new Viewbox { Width = size, Height = size, Stretch = Stretch.Uniform, Child = canvas };
        }

        internal static UIElement CreateFillIcon(string pathData, double size, Brush fill) {
            var canvas = new Canvas { Width = 24, Height = 24 };
            canvas.Children.Add(new WpfPath { Data = Geometry.Parse(pathData), Fill = fill });
            return new Viewbox { Width = size, Height = size, Stretch = Stretch.Uniform, Child = canvas };
        }

        private static BitmapSource RenderVisual(int pixelSize, Action<DrawingContext, double> draw) {
            var visual = new DrawingVisual();
            using (var dc = visual.RenderOpen()) {
                draw(dc, pixelSize);
            }
            var bmp = new RenderTargetBitmap(pixelSize, pixelSize, 96, 96, PixelFormats.Pbgra32);
            bmp.Render(visual);
            bmp.Freeze();
            return bmp;
        }

        internal static BitmapSource RenderBimDevRibbonIcon(int pixelSize, bool darkBg = false) {
            var color = darkBg
                ? new SolidColorBrush(WpfColor.FromRgb(0x4B, 0x95, 0xEC))
                : new SolidColorBrush(WpfColor.FromRgb(0x1A, 0x6F, 0xD1));
            color.Freeze();
            return RenderVisual(pixelSize, (dc, size) => {
                double scale = size / 96.0;
                dc.PushTransform(new ScaleTransform(scale, scale));
                var creasePen = new Pen(color, 2.8) { LineJoin = PenLineJoin.Round, StartLineCap = PenLineCap.Round, EndLineCap = PenLineCap.Round };
                var hullPen = new Pen(color, 5.4) { LineJoin = PenLineJoin.Round };
                dc.DrawGeometry(color, null, Geometry.Parse(BimDevGablePath));
                dc.DrawGeometry(null, creasePen, Geometry.Parse(BimDevCreasePath));
                dc.DrawGeometry(null, hullPen, Geometry.Parse(BimDevHullPath));
                dc.DrawGeometry(color, null, Geometry.Parse(BimDevDoorPath));
                dc.Pop();
            });
        }

        internal static BitmapSource RenderStrokeRibbonIcon(string pathData, int pixelSize, WpfColor color, double strokeWidth = 1.8) {
            var brush = new SolidColorBrush(color);
            brush.Freeze();
            return RenderVisual(pixelSize, (dc, size) => {
                double pad = size * 0.12;
                double scale = (size - pad * 2) / 24.0;
                dc.PushTransform(new TranslateTransform(pad, pad));
                dc.PushTransform(new ScaleTransform(scale, scale));
                var pen = new Pen(brush, strokeWidth) {
                    LineJoin = PenLineJoin.Round,
                    StartLineCap = PenLineCap.Round,
                    EndLineCap = PenLineCap.Round
                };
                dc.DrawGeometry(null, pen, Geometry.Parse(pathData));
                dc.Pop();
                dc.Pop();
            });
        }

        internal const string IconLockClosed = "M 6,11 L 18,11 C 19.1,11 20,11.9 20,13 L 20,19 C 20,20.1 19.1,21 18,21 L 6,21 C 4.9,21 4,20.1 4,19 L 4,13 C 4,11.9 4.9,11 6,11 Z M 8,11 L 8,8 C 8,5.8 9.8,4 12,4 C 14.2,4 16,5.8 16,8 L 16,11";
        internal const string IconLockOpen = "M 6,11 L 18,11 C 19.1,11 20,11.9 20,13 L 20,19 C 20,20.1 19.1,21 18,21 L 6,21 C 4.9,21 4,20.1 4,19 L 4,13 C 4,11.9 4.9,11 6,11 Z M 8,11 L 8,8 C 8,5.8 9.8,4 12,4 C 13.7,4 15.2,5.1 15.8,6.6";
        internal const string IconCodeTools = "M 8,7 L 4,12 L 8,17 M 16,7 L 20,12 L 16,17 M 13.5,5 L 10.5,19";
        internal const string IconCode = "M 8,7 L 4,12 L 8,17 M 16,7 L 20,12 L 16,17";
        internal const string IconImport = "M 12,3 L 12,15 M 7,10 L 12,15 L 17,10 M 4,20 L 20,20";
        internal const string IconExport = "M 12,15 L 12,3 M 7,8 L 12,3 L 17,8 M 4,20 L 20,20";
        internal const string IconTrash = "M 4,7 L 20,7 M 10,11 L 10,17 M 14,11 L 14,17 M 6,7 L 7,20 L 17,20 L 18,7 M 9,7 L 9,4 L 15,4 L 15,7";
        internal const string IconCopy = "M 9,9 L 20,9 L 20,20 L 9,20 Z M 5,15 L 4,15 L 4,4 L 15,4 L 15,5";
        internal const string IconFolder = "M 3,7 C 3,5.9 3.9,5 5,5 L 9,5 L 11,7 L 19,7 C 20.1,7 21,7.9 21,9 L 21,17 C 21,18.1 20.1,19 19,19 L 5,19 C 3.9,19 3,18.1 3,17 Z";
        internal const string IconSearch = "M 11,4 C 14.9,4 18,7.1 18,11 C 18,14.9 14.9,18 11,18 C 7.1,18 4,14.9 4,11 C 4,7.1 7.1,4 11,4 Z M 20,20 L 16.5,16.5";
        internal const string IconSun = "M 12,8 C 14.2,8 16,9.8 16,12 C 16,14.2 14.2,16 12,16 C 9.8,16 8,14.2 8,12 C 8,9.8 9.8,8 12,8 Z M 12,2 L 12,4 M 12,20 L 12,22 M 2,12 L 4,12 M 20,12 L 22,12 M 4.9,4.9 L 6.3,6.3 M 17.7,17.7 L 19.1,19.1 M 19.1,4.9 L 17.7,6.3 M 6.3,17.7 L 4.9,19.1";
        internal const string IconMoon = "M 20,15.3 A 8.4,8.4 0 0 1 8.7,4 A 8.5,8.5 0 1 0 20,15.3 Z";
        internal const string IconPlay = "M 6,4 L 20,12 L 6,20 Z";
    }

    internal static class RibbonUi {
        private const string TabName = "Revit Bridge";
        private static PushButton readOnlyRibbonButton;

        internal static bool DetectRevitDarkTheme() {
            try {
                var b = Bridge.Current;
                if (b != null && !string.IsNullOrEmpty(b.StateRoot)) {
                    string pref = Path.Combine(b.StateRoot, "ui-theme.txt");
                    if (File.Exists(pref)) {
                        string val = File.ReadAllText(pref).Trim().ToLowerInvariant();
                        if (val == "dark") return true;
                        if (val == "light") return false;
                    }
                }
                var mgr = typeof(UIApplication).Assembly.GetType("Autodesk.Revit.UI.UIThemeManager");
                var prop = mgr != null ? mgr.GetProperty("CurrentTheme", BindingFlags.Public | BindingFlags.Static) : null;
                if (prop != null) {
                    object theme = prop.GetValue(null, null);
                    if (theme != null && theme.ToString().IndexOf("Dark", StringComparison.OrdinalIgnoreCase) >= 0) return true;
                }
            } catch { }
            return false;
        }

        internal static void SaveThemePreference(bool dark) {
            try {
                var b = Bridge.Current;
                if (b != null && !string.IsNullOrEmpty(b.StateRoot)) {
                    Directory.CreateDirectory(b.StateRoot);
                    File.WriteAllText(Path.Combine(b.StateRoot, "ui-theme.txt"), dark ? "dark" : "light");
                }
            } catch { }
        }

        internal static void Install(UIControlledApplication app, Action<string, object> log) {
            try {
                try { app.CreateRibbonTab(TabName); } catch { /* tab may already exist */ }

                bool dark = DetectRevitDarkTheme();
                WpfColor ink = dark ? WpfColor.FromRgb(0xD8, 0xDD, 0xE6) : WpfColor.FromRgb(0x24, 0x29, 0x33);
                string assemblyPath = Assembly.GetExecutingAssembly().Location;

                var controlPanel = app.CreateRibbonPanel(TabName, "Control");

                var studioData = new PushButtonData("RevitBridge_Studio", "Bridge", assemblyPath, typeof(OpenStudioCommand).FullName) {
                    ToolTip = "Open Revit Bridge Studio: saved tools, AI clients, and live session status.",
                    LargeImage = StudioIcons.RenderBimDevRibbonIcon(32, dark),
                    Image = StudioIcons.RenderBimDevRibbonIcon(16, dark)
                };
                controlPanel.AddItem(studioData);

                var readOnlyData = new PushButtonData("RevitBridge_ReadOnly", "Read-Only", assemblyPath, typeof(ToggleReadOnlyCommand).FullName) {
                    ToolTip = "Toggle workstation read-only lock in one click (no dialog)."
                };
                readOnlyRibbonButton = controlPanel.AddItem(readOnlyData) as PushButton;
                bool initialLocked = Bridge.Current != null && Bridge.Current.IsReadOnlyLocked();
                SyncReadOnlyRibbonButton(initialLocked);

                var libraryPanel = app.CreateRibbonPanel(TabName, "Library");
                var myToolsData = new PushButtonData("RevitBridge_MyTools", "My Tools", assemblyPath, typeof(MyToolsCommand).FullName) {
                    ToolTip = "Run saved C# tools on the active model or import/export .mcptools.json packs.",
                    LargeImage = StudioIcons.RenderStrokeRibbonIcon(StudioIcons.IconCodeTools, 32, ink),
                    Image = StudioIcons.RenderStrokeRibbonIcon(StudioIcons.IconCodeTools, 16, ink)
                };
                libraryPanel.AddItem(myToolsData);
            } catch (Exception ex) {
                log("ribbon_init_error", new { message = ex.Message });
            }
        }

        internal static void SyncReadOnlyRibbonButton(bool locked) {
            if (readOnlyRibbonButton == null) return;
            try {
                bool dark = DetectRevitDarkTheme();
                WpfColor color = locked
                    ? (dark ? WpfColor.FromRgb(0xE2, 0xA0, 0x3F) : WpfColor.FromRgb(0xB4, 0x53, 0x09))
                    : (dark ? WpfColor.FromRgb(0xD8, 0xDD, 0xE6) : WpfColor.FromRgb(0x24, 0x29, 0x33));
                string icon = locked ? StudioIcons.IconLockClosed : StudioIcons.IconLockOpen;
                readOnlyRibbonButton.ItemText = locked ? "Locked" : "Read-Only";
                readOnlyRibbonButton.ToolTip = locked
                    ? "Read-Only Lock is ACTIVE. Click to allow guarded MCP writes again."
                    : "Writes allowed. Click to enable workstation read-only lock.";
                readOnlyRibbonButton.LargeImage = StudioIcons.RenderStrokeRibbonIcon(icon, 32, color);
                readOnlyRibbonButton.Image = StudioIcons.RenderStrokeRibbonIcon(icon, 16, color);
            } catch { }
        }

        internal static string LibraryPath() {
            var b = Bridge.Current;
            if (b == null) throw new InvalidOperationException("Revit Bridge is not initialized");
            return Path.Combine(b.StateRoot, "tools", "library.json");
        }

        internal static SavedToolLibrary LoadLibrary() {
            string file = LibraryPath();
            if (!File.Exists(file)) return new SavedToolLibrary { schemaVersion = 1, tools = new SavedToolItem[0] };
            var lib = Json.Read<SavedToolLibrary>(File.ReadAllText(file));
            if (lib == null || lib.tools == null) return new SavedToolLibrary { schemaVersion = 1, tools = new SavedToolItem[0] };
            return lib;
        }

        internal static void SaveLibrary(SavedToolLibrary lib) {
            string file = LibraryPath();
            Directory.CreateDirectory(Path.GetDirectoryName(file));
            lib.schemaVersion = 1;
            lib.updatedUtc = DateTime.UtcNow.ToString("o");
            Json.Atomic(file, lib);
        }

        internal static string ComputeSha256(string text) {
            using (var sha = SHA256.Create()) {
                return Lifecycle.Hex(sha.ComputeHash(Encoding.UTF8.GetBytes(text ?? ""))).ToLowerInvariant();
            }
        }

        internal static string RunNodeScript(string scriptName, string arguments) {
            var b = Bridge.Current;
            if (b == null) throw new InvalidOperationException("Revit Bridge is not initialized");
            string script = Path.Combine(b.PackageRoot, scriptName);
            if (!File.Exists(script)) throw new FileNotFoundException("Helper script not found: " + script);
            var psi = new ProcessStartInfo {
                FileName = "node",
                Arguments = "\"" + script + "\" " + arguments,
                UseShellExecute = false,
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                CreateNoWindow = true,
                StandardOutputEncoding = Encoding.UTF8,
                StandardErrorEncoding = Encoding.UTF8
            };
            using (var proc = Process.Start(psi)) {
                string stdout = proc.StandardOutput.ReadToEnd();
                string stderr = proc.StandardError.ReadToEnd();
                if (!proc.WaitForExit(15000)) {
                    try { proc.Kill(); } catch { }
                    throw new TimeoutException("Helper timed out: " + scriptName);
                }
                if (proc.ExitCode != 0) throw new InvalidOperationException(string.IsNullOrWhiteSpace(stderr) ? stdout : stderr);
                return stdout;
            }
        }

        internal static Result OpenStudio(UIApplication uiApp, string initialTab, ref string message) {
            var b = Bridge.Current;
            if (b == null) {
                message = "Revit Bridge is not initialized in this Revit session.";
                TaskDialog.Show("Revit Bridge", message);
                return Result.Failed;
            }
            try {
                var win = new RevitBridgeStudioWindow(uiApp, b, initialTab);
                win.ShowDialog();
                return Result.Succeeded;
            } catch (Exception ex) {
                message = ex.Message;
                TaskDialog.Show("Revit Bridge", ex.Message);
                return Result.Failed;
            }
        }
    }

    internal sealed class RevitBridgeStudioWindow : Window {
        private readonly UIApplication uiApp;
        private readonly Bridge bridge;
        private StudioPalette pal;
        private string activeTab;
        private string toolFilterMode = "all";
        private string toolSearchText = "";
        private string selectedToolset = "code";
        private string expandedToolName;
        private readonly Dictionary<string, string> lastRunOutput = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        private readonly Dictionary<string, bool> lastRunError = new Dictionary<string, bool>(StringComparer.OrdinalIgnoreCase);
        private List<SavedToolItem> cachedTools = new List<SavedToolItem>();
        private AiClientList cachedClients;
        private string clientsError;
        private string footerMessage;

        private readonly FontFamily sansFont = new FontFamily("Segoe UI");
        private readonly FontFamily monoFont = new FontFamily("Cascadia Mono, Consolas");

        public RevitBridgeStudioWindow(UIApplication uiApp, Bridge bridge, string initialTab) {
            this.uiApp = uiApp;
            this.bridge = bridge;
            this.activeTab = string.IsNullOrEmpty(initialTab) ? "tools" : initialTab;
            this.pal = RibbonUi.DetectRevitDarkTheme() ? StudioPalette.Dark : StudioPalette.Light;

            Title = "Revit Bridge";
            Width = 740;
            Height = 560;
            MinWidth = 640;
            MinHeight = 460;
            WindowStartupLocation = WindowStartupLocation.CenterScreen;
            FontFamily = sansFont;
            Icon = StudioIcons.RenderBimDevRibbonIcon(32, pal.IsDark);

            ReloadTools();
            ReloadClientsSafe();
            Render();
        }

        private void ReloadTools() {
            try {
                var lib = RibbonUi.LoadLibrary();
                cachedTools = (lib.tools ?? new SavedToolItem[0]).ToList();
            } catch {
                cachedTools = new List<SavedToolItem>();
            }
        }

        private void ReloadClientsSafe() {
            try {
                string raw = RibbonUi.RunNodeScript("connect-ai.mjs", "--list --json");
                cachedClients = Json.Read<AiClientList>(raw);
                clientsError = null;
            } catch (Exception ex) {
                cachedClients = null;
                clientsError = ex.Message;
            }
        }

        private static ControlTemplate FlatButtonTemplate(double radius) {
            var tpl = new ControlTemplate(typeof(Button));
            var border = new FrameworkElementFactory(typeof(Border));
            border.SetValue(Border.BackgroundProperty, new TemplateBindingExtension(Button.BackgroundProperty));
            border.SetValue(Border.BorderBrushProperty, new TemplateBindingExtension(Button.BorderBrushProperty));
            border.SetValue(Border.BorderThicknessProperty, new TemplateBindingExtension(Button.BorderThicknessProperty));
            border.SetValue(Border.CornerRadiusProperty, new CornerRadius(radius));
            border.SetValue(Border.PaddingProperty, new TemplateBindingExtension(Button.PaddingProperty));
            var presenter = new FrameworkElementFactory(typeof(ContentPresenter));
            presenter.SetValue(ContentPresenter.HorizontalAlignmentProperty, HorizontalAlignment.Center);
            presenter.SetValue(ContentPresenter.VerticalAlignmentProperty, VerticalAlignment.Center);
            border.AppendChild(presenter);
            tpl.VisualTree = border;
            return tpl;
        }

        private Button MakeButton(object content, Brush bg, Brush fg, Brush borderBrush, Brush hoverBg, Thickness padding, double radius, string tooltip, Action onClick) {
            var btn = new Button {
                Content = content,
                Background = bg,
                Foreground = fg,
                BorderBrush = borderBrush ?? Brushes.Transparent,
                BorderThickness = new Thickness(borderBrush != null ? 1 : 0),
                Padding = padding,
                Cursor = Cursors.Hand,
                Template = FlatButtonTemplate(radius),
                FontFamily = sansFont,
                FontSize = 12,
                VerticalAlignment = VerticalAlignment.Center
            };
            if (!string.IsNullOrEmpty(tooltip)) btn.ToolTip = tooltip;
            if (hoverBg != null) {
                btn.MouseEnter += (s, e) => btn.Background = hoverBg;
                btn.MouseLeave += (s, e) => btn.Background = bg;
            }
            if (onClick != null) btn.Click += (s, e) => onClick();
            return btn;
        }

        private Button MakeIconButton(string iconPath, string tooltip, bool bordered, bool danger, Action onClick) {
            Brush fg = pal.Muted;
            Brush bg = bordered ? pal.Surface : Brushes.Transparent;
            Brush border = bordered ? pal.Line : null;
            var btn = MakeButton(
                StudioIcons.CreateStrokeIcon(iconPath, 15, fg),
                bg, fg, border,
                danger ? pal.DangerTint : pal.Hover,
                new Thickness(6), 6, tooltip, onClick);
            btn.Width = 30;
            btn.Height = 30;
            btn.MouseEnter += (s, e) => {
                btn.Content = StudioIcons.CreateStrokeIcon(iconPath, 15, danger ? pal.Danger : pal.Ink);
            };
            btn.MouseLeave += (s, e) => {
                btn.Content = StudioIcons.CreateStrokeIcon(iconPath, 15, fg);
            };
            return btn;
        }

        private UIElement MakeDot(Brush color, string tooltip = null) {
            var dot = new WpfEllipse {
                Width = 7,
                Height = 7,
                Fill = color,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 0, 8, 0)
            };
            if (!string.IsNullOrEmpty(tooltip)) dot.ToolTip = tooltip;
            return dot;
        }

        private void Render() {
            Background = pal.Surface;
            Foreground = pal.Ink;
            Icon = StudioIcons.RenderBimDevRibbonIcon(32, pal.IsDark);

            var root = new DockPanel { LastChildFill = true, Background = pal.Surface };

            var topBar = BuildHeader();
            DockPanel.SetDock(topBar, Dock.Top);
            root.Children.Add(topBar);

            var tabBar = BuildTabBar();
            DockPanel.SetDock(tabBar, Dock.Top);
            root.Children.Add(tabBar);

            var footer = BuildFooter();
            DockPanel.SetDock(footer, Dock.Bottom);
            root.Children.Add(footer);

            UIElement body;
            if (activeTab == "clients") body = BuildClientsPanel();
            else if (activeTab == "session") body = BuildSessionPanel();
            else body = BuildToolsPanel();

            root.Children.Add(body);
            Content = root;
        }

        private UIElement BuildHeader() {
            bool locked = bridge.IsReadOnlyLocked();
            bool hasPipe = !string.IsNullOrEmpty(bridge.PipeName);
            string revitYear = uiApp.Application.VersionNumber;

            var grid = new WpfGrid { Margin = new Thickness(16, 11, 16, 11) };
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var left = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            var logo = StudioIcons.CreateBimDevMark(20, pal.Accent);
            left.Children.Add(new Border { Child = logo, Margin = new Thickness(0, 0, 9, 0), VerticalAlignment = VerticalAlignment.Center });
            left.Children.Add(new TextBlock {
                Text = "Revit Bridge",
                FontSize = 14,
                FontWeight = FontWeights.SemiBold,
                Foreground = pal.Ink,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 0, 10, 0)
            });

            var chipPanel = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            chipPanel.Children.Add(new WpfEllipse {
                Width = 6,
                Height = 6,
                Fill = pal.Ok,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 0, 6, 0)
            });
            chipPanel.Children.Add(new TextBlock {
                Text = (hasPipe ? "Pipe" : "Queue") + " · " + revitYear,
                FontSize = 11,
                FontWeight = FontWeights.Medium,
                Foreground = pal.Ok,
                VerticalAlignment = VerticalAlignment.Center
            });
            left.Children.Add(new Border {
                Background = pal.OkTint,
                CornerRadius = new CornerRadius(5),
                Padding = new Thickness(8, 3, 8, 3),
                VerticalAlignment = VerticalAlignment.Center,
                Child = chipPanel
            });
            WpfGrid.SetColumn(left, 0);
            grid.Children.Add(left);

            var right = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };

            // Read-Only pill switch
            var roInner = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            var track = new Border {
                Width = 24,
                Height = 14,
                CornerRadius = new CornerRadius(7),
                Background = locked ? pal.Warn : pal.Line,
                Margin = new Thickness(0, 0, 7, 0),
                Padding = new Thickness(2),
                Child = new WpfEllipse {
                    Width = 10,
                    Height = 10,
                    Fill = pal.Surface,
                    HorizontalAlignment = locked ? HorizontalAlignment.Right : HorizontalAlignment.Left
                }
            };
            roInner.Children.Add(track);
            roInner.Children.Add(new TextBlock {
                Text = locked ? "Read-Only" : "Read-Only",
                FontSize = 11.5,
                FontWeight = FontWeights.Medium,
                Foreground = locked ? pal.Warn : pal.Ink,
                VerticalAlignment = VerticalAlignment.Center
            });
            var roBtn = MakeButton(
                roInner,
                locked ? pal.WarnTint : pal.Surface,
                locked ? pal.Warn : pal.Ink,
                locked ? pal.Warn : pal.Line,
                locked ? pal.WarnTint : pal.Hover,
                new Thickness(9, 4, 10, 4),
                6,
                locked ? "Read-Only Lock enabled. Click to unlock writes." : "Click to block all MCP writes.",
                () => {
                    bool next = !bridge.IsReadOnlyLocked();
                    bridge.SetReadOnlyLock(next, "Revit Bridge Studio");
                    RibbonUi.SyncReadOnlyRibbonButton(next);
                    footerMessage = next ? "Read-Only Lock enabled." : "Read-Only Lock disabled.";
                    Render();
                });
            roBtn.Margin = new Thickness(0, 0, 6, 0);
            right.Children.Add(roBtn);

            // Light/Dark toggle icon
            var themeBtn = MakeIconButton(
                pal.IsDark ? StudioIcons.IconSun : StudioIcons.IconMoon,
                pal.IsDark ? "Switch to Revit Light" : "Switch to Revit Dark",
                true, false,
                () => {
                    bool nextDark = !pal.IsDark;
                    pal = nextDark ? StudioPalette.Dark : StudioPalette.Light;
                    RibbonUi.SaveThemePreference(nextDark);
                    RibbonUi.SyncReadOnlyRibbonButton(bridge.IsReadOnlyLocked());
                    Render();
                });
            right.Children.Add(themeBtn);

            WpfGrid.SetColumn(right, 1);
            grid.Children.Add(right);

            return new Border {
                Background = pal.Shell,
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(0, 0, 0, 1),
                Child = grid
            };
        }

        private UIElement BuildTabBar() {
            int connectedCount = cachedClients != null && cachedClients.clients != null
                ? cachedClients.clients.Count(c => c.connected)
                : 0;
            int totalClients = cachedClients != null && cachedClients.clients != null ? cachedClients.clients.Length : 4;

            var row = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(16, 0, 16, 0) };
            row.Children.Add(MakeTab("tools", "Tools", cachedTools.Count.ToString()));
            row.Children.Add(MakeTab("clients", "Clients", connectedCount + "/" + totalClients));
            row.Children.Add(MakeTab("session", "Session", null));

            return new Border {
                Background = pal.Shell,
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(0, 0, 0, 1),
                Child = row
            };
        }

        private UIElement MakeTab(string id, string label, string count) {
            bool active = activeTab == id;
            var stack = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            stack.Children.Add(new TextBlock {
                Text = label,
                FontSize = 12.5,
                FontWeight = active ? FontWeights.SemiBold : FontWeights.Medium,
                Foreground = active ? pal.Ink : pal.Muted
            });
            if (!string.IsNullOrEmpty(count)) {
                stack.Children.Add(new TextBlock {
                    Text = count,
                    FontSize = 11,
                    Foreground = pal.Muted,
                    Margin = new Thickness(5, 1, 0, 0)
                });
            }
            var btn = new Button {
                Content = stack,
                Background = Brushes.Transparent,
                BorderBrush = active ? pal.Accent : Brushes.Transparent,
                BorderThickness = new Thickness(0, 0, 0, 2),
                Padding = new Thickness(10, 9, 10, 8),
                Margin = new Thickness(0, 0, 4, -1),
                Cursor = Cursors.Hand,
                Template = FlatButtonTemplate(0)
            };
            btn.Click += (s, e) => {
                activeTab = id;
                if (id == "tools") ReloadTools();
                if (id == "clients") ReloadClientsSafe();
                Render();
            };
            return btn;
        }

        private UIElement BuildToolsPanel() {
            var dock = new DockPanel { LastChildFill = true };

            // Toolbar
            var tbGrid = new WpfGrid { Margin = new Thickness(16, 9, 16, 9) };
            tbGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            tbGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var searchBorder = new Border {
                Background = pal.Shell,
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(6),
                Height = 30,
                MaxWidth = 280,
                HorizontalAlignment = HorizontalAlignment.Left
            };
            var searchDock = new DockPanel { LastChildFill = true, Margin = new Thickness(8, 0, 8, 0) };
            var searchIcon = StudioIcons.CreateStrokeIcon(StudioIcons.IconSearch, 14, pal.Muted);
            var iconHolder = new Border { Child = searchIcon, Margin = new Thickness(0, 0, 6, 0), VerticalAlignment = VerticalAlignment.Center };
            DockPanel.SetDock(iconHolder, Dock.Left);
            searchDock.Children.Add(iconHolder);

            var searchBox = new WpfTextBox {
                Text = toolSearchText,
                Background = Brushes.Transparent,
                Foreground = pal.Ink,
                CaretBrush = pal.Ink,
                BorderThickness = new Thickness(0),
                VerticalContentAlignment = VerticalAlignment.Center,
                FontSize = 12,
                Width = 220
            };
            searchBox.KeyDown += (s, e) => {
                if (e.Key == Key.Enter) {
                    toolSearchText = searchBox.Text ?? "";
                    Render();
                }
            };
            searchBox.LostFocus += (s, e) => {
                string next = searchBox.Text ?? "";
                if (next != toolSearchText) {
                    toolSearchText = next;
                    Render();
                }
            };
            searchDock.Children.Add(searchBox);
            searchBorder.Child = searchDock;
            WpfGrid.SetColumn(searchBorder, 0);
            tbGrid.Children.Add(searchBorder);

            var actions = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };

            // Filter pills
            var pills = new StackPanel { Orientation = Orientation.Horizontal };
            pills.Children.Add(MakeFilterPill("all", "All"));
            pills.Children.Add(MakeFilterPill("query", "Query"));
            pills.Children.Add(MakeFilterPill("transaction", "Write"));
            actions.Children.Add(new Border {
                Background = pal.Shell,
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(6),
                Padding = new Thickness(2),
                Margin = new Thickness(0, 0, 8, 0),
                Child = pills
            });

            var importBtn = MakeIconButton(StudioIcons.IconImport, "Import .mcptools.json pack", true, false, OnImportPack);
            importBtn.Margin = new Thickness(0, 0, 6, 0);
            actions.Children.Add(importBtn);

            actions.Children.Add(MakeIconButton(StudioIcons.IconExport, "Export .mcptools.json pack", true, false, OnExportPack));

            WpfGrid.SetColumn(actions, 1);
            tbGrid.Children.Add(actions);

            var toolbarBorder = new Border {
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(0, 0, 0, 1),
                Child = tbGrid
            };
            DockPanel.SetDock(toolbarBorder, Dock.Top);
            dock.Children.Add(toolbarBorder);

            // Filtered rows
            var filtered = cachedTools.Where(t => {
                string mode = string.IsNullOrEmpty(t.transactionMode) ? "query" : t.transactionMode.ToLowerInvariant();
                if (toolFilterMode != "all" && mode != toolFilterMode) return false;
                if (!string.IsNullOrWhiteSpace(toolSearchText)) {
                    string q = toolSearchText.Trim();
                    bool match =
                        (t.name != null && t.name.IndexOf(q, StringComparison.OrdinalIgnoreCase) >= 0) ||
                        (t.title != null && t.title.IndexOf(q, StringComparison.OrdinalIgnoreCase) >= 0) ||
                        (t.pack != null && t.pack.IndexOf(q, StringComparison.OrdinalIgnoreCase) >= 0) ||
                        (t.description != null && t.description.IndexOf(q, StringComparison.OrdinalIgnoreCase) >= 0);
                    if (!match) return false;
                }
                return true;
            }).ToList();

            var listStack = new StackPanel();
            if (filtered.Count == 0) {
                listStack.Children.Add(new TextBlock {
                    Text = cachedTools.Count == 0
                        ? "No saved tools yet. Ask your AI agent to save a tool or import a .mcptools.json pack."
                        : "No tools match the current filter.",
                    Foreground = pal.Muted,
                    FontSize = 12.5,
                    Margin = new Thickness(16, 24, 16, 24),
                    TextWrapping = TextWrapping.Wrap
                });
            } else {
                for (int i = 0; i < filtered.Count; i++) {
                    var tool = filtered[i];
                    listStack.Children.Add(BuildToolRow(tool, i == 0));
                    if (string.Equals(expandedToolName, tool.name, StringComparison.OrdinalIgnoreCase)) {
                        listStack.Children.Add(BuildInlineCodeDrawer(tool));
                    }
                }
            }

            dock.Children.Add(new ScrollViewer {
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
                Content = listStack
            });
            return dock;
        }

        private UIElement MakeFilterPill(string mode, string label) {
            bool active = toolFilterMode == mode;
            return MakeButton(
                label,
                active ? pal.Surface : Brushes.Transparent,
                active ? pal.Ink : pal.Muted,
                null,
                active ? pal.Surface : pal.Hover,
                new Thickness(9, 4, 9, 4),
                4,
                null,
                () => { toolFilterMode = mode; Render(); });
        }

        private UIElement BuildToolRow(SavedToolItem tool, bool isPrimary) {
            string mode = string.IsNullOrEmpty(tool.transactionMode) ? "query" : tool.transactionMode.ToLowerInvariant();
            bool isWrite = mode == "transaction";

            var grid = new WpfGrid { Margin = new Thickness(16, 10, 16, 10) };
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var main = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
            var top = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            top.Children.Add(MakeDot(isWrite ? pal.Warn : pal.Ok, isWrite ? "Transaction (writes)" : "Query (read-only)"));
            top.Children.Add(new TextBlock {
                Text = string.IsNullOrWhiteSpace(tool.title) ? tool.name : tool.title,
                FontSize = 13,
                FontWeight = FontWeights.SemiBold,
                Foreground = pal.Ink,
                Margin = new Thickness(0, 0, 8, 0)
            });

            var metaParts = new List<string>();
            if (!string.IsNullOrWhiteSpace(tool.pack)) metaParts.Add(tool.pack);
            metaParts.Add("r" + Math.Max(1, tool.revision));
            if (isWrite) metaParts.Add("write");
            top.Children.Add(new TextBlock {
                Text = string.Join(" · ", metaParts),
                FontFamily = monoFont,
                FontSize = 11,
                Foreground = pal.Muted,
                VerticalAlignment = VerticalAlignment.Center
            });
            main.Children.Add(top);

            if (!string.IsNullOrWhiteSpace(tool.description)) {
                main.Children.Add(new TextBlock {
                    Text = tool.description,
                    FontSize = 11.5,
                    Foreground = pal.Muted,
                    Margin = new Thickness(15, 2, 12, 0),
                    TextTrimming = TextTrimming.CharacterEllipsis
                });
            }
            WpfGrid.SetColumn(main, 0);
            grid.Children.Add(main);

            var right = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            var codeBtn = MakeIconButton(StudioIcons.IconCode, "Inspect C# code & output", false, false, () => {
                expandedToolName = string.Equals(expandedToolName, tool.name, StringComparison.OrdinalIgnoreCase) ? null : tool.name;
                Render();
            });
            codeBtn.Margin = new Thickness(0, 0, 2, 0);
            right.Children.Add(codeBtn);

            var delBtn = MakeIconButton(StudioIcons.IconTrash, "Delete tool", false, true, () => OnDeleteTool(tool));
            delBtn.Margin = new Thickness(0, 0, 6, 0);
            right.Children.Add(delBtn);

            Button runBtn;
            if (isPrimary) {
                var runContent = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
                runContent.Children.Add(new Border {
                    Child = StudioIcons.CreateFillIcon(StudioIcons.IconPlay, 10, pal.AccentFg),
                    Margin = new Thickness(0, 0, 5, 0),
                    VerticalAlignment = VerticalAlignment.Center
                });
                runContent.Children.Add(new TextBlock { Text = "Run", FontWeight = FontWeights.SemiBold, Foreground = pal.AccentFg });
                runBtn = MakeButton(runContent, pal.Accent, pal.AccentFg, null, pal.Accent, new Thickness(11, 5, 12, 5), 6, "Run on active model", () => OnRunTool(tool));
            } else {
                runBtn = MakeButton("Run", pal.Surface, pal.Ink, pal.Line, pal.Hover, new Thickness(12, 5, 12, 5), 6, "Run on active model", () => OnRunTool(tool));
            }
            right.Children.Add(runBtn);

            WpfGrid.SetColumn(right, 1);
            grid.Children.Add(right);

            var rowBorder = new Border {
                Background = pal.Surface,
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(0, 0, 0, 1),
                Child = grid
            };
            rowBorder.MouseEnter += (s, e) => rowBorder.Background = pal.Hover;
            rowBorder.MouseLeave += (s, e) => rowBorder.Background = pal.Surface;
            return rowBorder;
        }

        private UIElement BuildInlineCodeDrawer(SavedToolItem tool) {
            var stack = new StackPanel { Margin = new Thickness(16, 10, 16, 12) };

            var head = new WpfGrid { Margin = new Thickness(0, 0, 0, 8) };
            head.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            string hash = string.IsNullOrEmpty(tool.sha256) ? "" : (tool.sha256.Length > 10 ? tool.sha256.Substring(0, 6) + "..." + tool.sha256.Substring(tool.sha256.Length - 4) : tool.sha256);
            string mode = string.IsNullOrEmpty(tool.transactionMode) ? "query" : tool.transactionMode;
            var leftMeta = new TextBlock {
                Text = tool.name + " · " + mode + (string.IsNullOrEmpty(hash) ? "" : " · sha256: " + hash),
                FontFamily = monoFont,
                FontSize = 11,
                Foreground = pal.Muted,
                VerticalAlignment = VerticalAlignment.Center
            };
            WpfGrid.SetColumn(leftMeta, 0);
            head.Children.Add(leftMeta);

            if (lastRunOutput.TryGetValue(tool.name, out string runText)) {
                bool isErr = lastRunError.ContainsKey(tool.name) && lastRunError[tool.name];
                var resLabel = new TextBlock {
                    Text = runText,
                    FontFamily = monoFont,
                    FontSize = 11,
                    FontWeight = FontWeights.Medium,
                    Foreground = isErr ? pal.Danger : pal.Ok,
                    MaxWidth = 360,
                    TextTrimming = TextTrimming.CharacterEllipsis,
                    ToolTip = runText
                };
                WpfGrid.SetColumn(resLabel, 1);
                head.Children.Add(resLabel);
            }
            stack.Children.Add(head);

            var codeBox = new WpfTextBox {
                Text = tool.code ?? "",
                IsReadOnly = true,
                FontFamily = monoFont,
                FontSize = 11.5,
                Foreground = pal.Ink,
                Background = Brushes.Transparent,
                BorderThickness = new Thickness(0),
                TextWrapping = TextWrapping.NoWrap,
                MaxHeight = 160,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                HorizontalScrollBarVisibility = ScrollBarVisibility.Auto
            };
            stack.Children.Add(codeBox);

            return new Border {
                Background = pal.CodeBg,
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(0, 0, 0, 1),
                Child = stack
            };
        }

        private UIElement BuildClientsPanel() {
            var dock = new DockPanel { LastChildFill = true };

            var tbGrid = new WpfGrid { Margin = new Thickness(16, 9, 16, 9) };
            tbGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            tbGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var modeText = new TextBlock {
                Text = selectedToolset == "code" ? "Mode: Code Mode (2 MCP tools)" : "Mode: Full Surface (all tools)",
                FontFamily = monoFont,
                FontSize = 11.5,
                Foreground = pal.Muted,
                VerticalAlignment = VerticalAlignment.Center
            };
            WpfGrid.SetColumn(modeText, 0);
            tbGrid.Children.Add(modeText);

            var modePills = new StackPanel { Orientation = Orientation.Horizontal };
            modePills.Children.Add(MakeToolsetPill("code", "Code Mode"));
            modePills.Children.Add(MakeToolsetPill("full", "Full"));
            var pillWrap = new Border {
                Background = pal.Shell,
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(6),
                Padding = new Thickness(2),
                Child = modePills
            };
            WpfGrid.SetColumn(pillWrap, 1);
            tbGrid.Children.Add(pillWrap);

            var tbBorder = new Border {
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(0, 0, 0, 1),
                Child = tbGrid
            };
            DockPanel.SetDock(tbBorder, Dock.Top);
            dock.Children.Add(tbBorder);

            var listStack = new StackPanel();
            if (!string.IsNullOrEmpty(clientsError)) {
                listStack.Children.Add(new TextBlock {
                    Text = "Could not inspect AI clients: " + clientsError,
                    Foreground = pal.Danger,
                    FontSize = 12,
                    Margin = new Thickness(16, 16, 16, 16),
                    TextWrapping = TextWrapping.Wrap
                });
            } else if (cachedClients != null && cachedClients.clients != null) {
                bool accentUsed = false;
                foreach (var client in cachedClients.clients) {
                    bool usePrimary = !client.connected && !accentUsed;
                    if (usePrimary) accentUsed = true;
                    listStack.Children.Add(BuildClientRow(client, usePrimary));
                }
            }

            dock.Children.Add(new ScrollViewer {
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
                Content = listStack
            });
            return dock;
        }

        private UIElement MakeToolsetPill(string mode, string label) {
            bool active = selectedToolset == mode;
            return MakeButton(
                label,
                active ? pal.Surface : Brushes.Transparent,
                active ? pal.Ink : pal.Muted,
                null,
                active ? pal.Surface : pal.Hover,
                new Thickness(9, 4, 9, 4),
                4,
                null,
                () => { selectedToolset = mode; Render(); });
        }

        private UIElement BuildClientRow(AiClientInfo client, bool isPrimary) {
            var grid = new WpfGrid { Margin = new Thickness(16, 11, 16, 11) };
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var main = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
            var top = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            top.Children.Add(MakeDot(client.connected ? pal.Ok : pal.Line, client.connected ? "Connected" : "Not connected"));
            top.Children.Add(new TextBlock {
                Text = client.name,
                FontSize = 13,
                FontWeight = FontWeights.SemiBold,
                Foreground = pal.Ink
            });
            main.Children.Add(top);
            main.Children.Add(new TextBlock {
                Text = client.configPath ?? "",
                FontFamily = monoFont,
                FontSize = 11,
                Foreground = pal.Muted,
                Margin = new Thickness(15, 2, 12, 0),
                TextTrimming = TextTrimming.CharacterEllipsis
            });
            WpfGrid.SetColumn(main, 0);
            grid.Children.Add(main);

            Action toggle = () => {
                try {
                    string args = client.connected
                        ? "--disconnect " + client.id + " --json"
                        : "--connect " + client.id + " --toolset " + selectedToolset + " --json";
                    RibbonUi.RunNodeScript("connect-ai.mjs", args);
                    footerMessage = (client.connected ? "Disconnected " : "Connected ") + client.name + ". Restart client to apply.";
                    ReloadClientsSafe();
                    Render();
                } catch (Exception ex) {
                    footerMessage = "Error: " + ex.Message;
                    Render();
                }
            };

            Button btn = client.connected
                ? MakeButton("Disconnect", pal.Surface, pal.Ink, pal.Line, pal.Hover, new Thickness(12, 5, 12, 5), 6, null, toggle)
                : (isPrimary
                    ? MakeButton("Connect", pal.Accent, pal.AccentFg, null, pal.Accent, new Thickness(14, 5, 14, 5), 6, null, toggle)
                    : MakeButton("Connect", pal.Surface, pal.Ink, pal.Line, pal.Hover, new Thickness(14, 5, 14, 5), 6, null, toggle));
            WpfGrid.SetColumn(btn, 1);
            grid.Children.Add(btn);

            var rowBorder = new Border {
                Background = pal.Surface,
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(0, 0, 0, 1),
                Child = grid
            };
            rowBorder.MouseEnter += (s, e) => rowBorder.Background = pal.Hover;
            rowBorder.MouseLeave += (s, e) => rowBorder.Background = pal.Surface;
            return rowBorder;
        }

        private UIElement BuildSessionPanel() {
            var stack = new StackPanel();
            bool hasPipe = !string.IsNullOrEmpty(bridge.PipeName);
            var proc = Process.GetCurrentProcess();
            double memGb = proc.WorkingSet64 / (1024.0 * 1024.0 * 1024.0);

            // 4-cell KPI strip
            var kvGrid = new WpfGrid();
            for (int i = 0; i < 4; i++) kvGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

            kvGrid.Children.Add(BuildKvCell(0, "Transport", hasPipe ? "pipe/1" : "file queue", hasPipe ? pal.Ok : pal.Warn, true));
            kvGrid.Children.Add(BuildKvCell(1, "Runtime", "Revit " + uiApp.Application.VersionNumber + " · " + bridge.Runtime, pal.Ink, true));
            kvGrid.Children.Add(BuildKvCell(2, "Bridge", "v" + bridge.BridgeVersion + " · PID " + proc.Id, pal.Ink, true));
            kvGrid.Children.Add(BuildKvCell(3, "Memory", memGb.ToString("0.00") + " GB RAM", pal.Ink, false));

            stack.Children.Add(new Border {
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(0, 0, 0, 1),
                Child = kvGrid
            });

            string pipeFull = hasPipe ? "\\\\.\\pipe\\" + bridge.PipeName : "File queue fallback";
            stack.Children.Add(BuildSessionRow("Named Pipe", pipeFull, StudioIcons.IconCopy, "Copy pipe name", () => {
                try { Clipboard.SetText(pipeFull); footerMessage = "Copied pipe path."; Render(); } catch { }
            }));

            stack.Children.Add(BuildSessionRow("Workspace", bridge.WorkspaceRoot, StudioIcons.IconFolder, "Open folder", () => OpenFolder(bridge.WorkspaceRoot)));
            stack.Children.Add(BuildSessionRow("State Root", bridge.StateRoot, StudioIcons.IconFolder, "Open folder", () => OpenFolder(bridge.StateRoot)));

            try {
                var activeDoc = uiApp.ActiveUIDocument != null ? uiApp.ActiveUIDocument.Document : null;
                foreach (Document d in uiApp.Application.Documents) {
                    if (d == null || d.IsLinked) continue;
                    bool isActive = activeDoc != null && ReferenceEquals(d, activeDoc);
                    string meta = (isActive ? "active" : "open") + (d.IsModified ? " · modified" : " · clean");
                    stack.Children.Add(BuildDocRow(d.Title, meta, isActive));
                }
            } catch { }

            return new ScrollViewer {
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
                Content = stack
            };
        }

        private UIElement BuildKvCell(int col, string label, string val, Brush valBrush, bool rightBorder) {
            var cell = new StackPanel { Margin = new Thickness(16, 12, 12, 12) };
            cell.Children.Add(new TextBlock { Text = label, FontSize = 11, Foreground = pal.Muted, Margin = new Thickness(0, 0, 0, 3) });
            cell.Children.Add(new TextBlock { Text = val, FontFamily = monoFont, FontSize = 12.5, FontWeight = FontWeights.SemiBold, Foreground = valBrush });
            var border = new Border {
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(0, 0, rightBorder ? 1 : 0, 0),
                Child = cell
            };
            WpfGrid.SetColumn(border, col);
            return border;
        }

        private UIElement BuildSessionRow(string title, string value, string iconPath, string tip, Action onClick) {
            var grid = new WpfGrid { Margin = new Thickness(16, 10, 16, 10) };
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var main = new StackPanel();
            main.Children.Add(new TextBlock { Text = title, FontSize = 12.5, FontWeight = FontWeights.SemiBold, Foreground = pal.Ink });
            main.Children.Add(new TextBlock {
                Text = value ?? "",
                FontFamily = monoFont,
                FontSize = 11,
                Foreground = pal.Muted,
                Margin = new Thickness(0, 2, 12, 0),
                TextTrimming = TextTrimming.CharacterEllipsis
            });
            WpfGrid.SetColumn(main, 0);
            grid.Children.Add(main);

            var btn = MakeIconButton(iconPath, tip, false, false, onClick);
            WpfGrid.SetColumn(btn, 1);
            grid.Children.Add(btn);

            return new Border {
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(0, 0, 0, 1),
                Child = grid
            };
        }

        private UIElement BuildDocRow(string title, string meta, bool isActive) {
            var main = new StackPanel { Margin = new Thickness(16, 10, 16, 10) };
            var top = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            top.Children.Add(MakeDot(isActive ? pal.Ok : pal.Line));
            top.Children.Add(new TextBlock { Text = title, FontSize = 12.5, FontWeight = FontWeights.SemiBold, Foreground = pal.Ink, Margin = new Thickness(0, 0, 8, 0) });
            top.Children.Add(new TextBlock { Text = meta, FontFamily = monoFont, FontSize = 11, Foreground = pal.Muted, VerticalAlignment = VerticalAlignment.Center });
            main.Children.Add(top);
            return new Border {
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(0, 0, 0, 1),
                Child = main
            };
        }

        private UIElement BuildFooter() {
            string docTitle = uiApp.ActiveUIDocument != null && uiApp.ActiveUIDocument.Document != null
                ? uiApp.ActiveUIDocument.Document.Title
                : "No active model";
            string shortSid = !string.IsNullOrEmpty(bridge.SessionId) && bridge.SessionId.Length > 10
                ? bridge.SessionId.Substring(0, 4) + "..." + bridge.SessionId.Substring(bridge.SessionId.Length - 4)
                : (bridge.SessionId ?? "");

            var grid = new WpfGrid { Margin = new Thickness(16, 8, 16, 8) };
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var left = new TextBlock {
                Text = !string.IsNullOrEmpty(footerMessage) ? footerMessage : ("Active: " + docTitle),
                FontFamily = monoFont,
                FontSize = 11,
                Foreground = pal.Muted,
                TextTrimming = TextTrimming.CharacterEllipsis
            };
            WpfGrid.SetColumn(left, 0);
            grid.Children.Add(left);

            var right = new TextBlock {
                Text = "Session " + shortSid,
                FontFamily = monoFont,
                FontSize = 11,
                Foreground = pal.Muted,
                Margin = new Thickness(12, 0, 0, 0)
            };
            WpfGrid.SetColumn(right, 1);
            grid.Children.Add(right);

            return new Border {
                Background = pal.Shell,
                BorderBrush = pal.Line,
                BorderThickness = new Thickness(0, 1, 0, 0),
                Child = grid
            };
        }

        private void OpenFolder(string path) {
            try {
                if (!string.IsNullOrEmpty(path) && Directory.Exists(path)) {
                    Process.Start(new ProcessStartInfo { FileName = "explorer.exe", Arguments = "\"" + path + "\"", UseShellExecute = true });
                }
            } catch { }
        }

        private void OnRunTool(SavedToolItem tool) {
            if (uiApp.ActiveUIDocument == null || uiApp.ActiveUIDocument.Document == null) {
                footerMessage = "Open a Revit model first.";
                Render();
                return;
            }
            string mode = string.IsNullOrEmpty(tool.transactionMode) ? "query" : tool.transactionMode.ToLowerInvariant();
            if (mode == "transaction") {
                if (bridge.IsReadOnlyLocked()) {
                    footerMessage = "Read-Only Lock is active. Unlock to run write tools.";
                    Render();
                    return;
                }
                var confirm = TaskDialog.Show("Confirm Tool Run",
                    "Run write tool \"" + (tool.title ?? tool.name) + "\" (r" + Math.Max(1, tool.revision) + ") on \"" + uiApp.ActiveUIDocument.Document.Title + "\"?",
                    TaskDialogCommonButtons.Yes | TaskDialogCommonButtons.No);
                if (confirm != TaskDialogResult.Yes) return;
            }

            var sw = Stopwatch.StartNew();
            try {
                string[] defaultParams = (tool.parameters ?? new SavedToolParameter[0]).Select(p => p.defaultValue ?? "").ToArray();
                object res = bridge.ExecuteSavedToolLocal(uiApp, uiApp.ActiveUIDocument.Document, tool, defaultParams);
                sw.Stop();
                string json = Json.Write(res);
                if (json.Length > 260) json = json.Substring(0, 260) + "...";
                lastRunOutput[tool.name] = "Result (" + sw.ElapsedMilliseconds + " ms): " + json;
                lastRunError[tool.name] = false;
                expandedToolName = tool.name;
                footerMessage = "Ran " + tool.name + " in " + sw.ElapsedMilliseconds + " ms.";
            } catch (Exception ex) {
                sw.Stop();
                lastRunOutput[tool.name] = "Error: " + ex.Message;
                lastRunError[tool.name] = true;
                expandedToolName = tool.name;
                footerMessage = "Tool failed: " + ex.Message;
            }
            Render();
        }

        private void OnImportPack() {
            var dlg = new OpenFileDialog { Filter = "MCP Tool Pack (*.mcptools.json)|*.mcptools.json|JSON (*.json)|*.json" };
            if (dlg.ShowDialog() != true) return;
            try {
                var pack = Json.Read<SavedToolPack>(File.ReadAllText(dlg.FileName));
                if (pack == null || pack.tools == null || pack.tools.Length == 0) throw new InvalidOperationException("Pack contains no tools.");
                var lib = RibbonUi.LoadLibrary();
                var map = (lib.tools ?? new SavedToolItem[0]).ToDictionary(t => t.name, StringComparer.OrdinalIgnoreCase);
                int added = 0;
                foreach (var t in pack.tools) {
                    if (string.IsNullOrWhiteSpace(t.name) || string.IsNullOrWhiteSpace(t.code)) continue;
                    t.pack = string.IsNullOrWhiteSpace(pack.packName) ? Path.GetFileNameWithoutExtension(dlg.FileName) : pack.packName;
                    t.sha256 = RibbonUi.ComputeSha256(t.code);
                    t.revision = map.ContainsKey(t.name) ? map[t.name].revision + 1 : 1;
                    t.updatedUtc = DateTime.UtcNow.ToString("o");
                    if (string.IsNullOrEmpty(t.createdUtc)) t.createdUtc = t.updatedUtc;
                    map[t.name] = t;
                    added++;
                }
                lib.tools = map.Values.OrderBy(t => t.name, StringComparer.OrdinalIgnoreCase).ToArray();
                RibbonUi.SaveLibrary(lib);
                ReloadTools();
                footerMessage = "Imported " + added + " tool(s) from " + Path.GetFileName(dlg.FileName) + ".";
            } catch (Exception ex) {
                footerMessage = "Import failed: " + ex.Message;
            }
            Render();
        }

        private void OnExportPack() {
            if (cachedTools.Count == 0) {
                footerMessage = "No saved tools to export.";
                Render();
                return;
            }
            var dlg = new SaveFileDialog { Filter = "MCP Tool Pack (*.mcptools.json)|*.mcptools.json", FileName = "team-tools.mcptools.json" };
            if (dlg.ShowDialog() != true) return;
            try {
                var pack = new SavedToolPack {
                    format = "revit-bridge-mcptools",
                    schemaVersion = 1,
                    packName = Path.GetFileName(dlg.FileName).Replace(".mcptools.json", ""),
                    description = "Exported from Revit Bridge Studio",
                    exportedUtc = DateTime.UtcNow.ToString("o"),
                    tools = cachedTools.ToArray()
                };
                Json.Atomic(dlg.FileName, pack);
                footerMessage = "Exported " + cachedTools.Count + " tool(s) to " + Path.GetFileName(dlg.FileName) + ".";
            } catch (Exception ex) {
                footerMessage = "Export failed: " + ex.Message;
            }
            Render();
        }

        private void OnDeleteTool(SavedToolItem tool) {
            if (TaskDialog.Show("Delete Tool", "Delete saved tool \"" + tool.name + "\"?", TaskDialogCommonButtons.Yes | TaskDialogCommonButtons.No) != TaskDialogResult.Yes) return;
            var lib = RibbonUi.LoadLibrary();
            lib.tools = (lib.tools ?? new SavedToolItem[0]).Where(t => !string.Equals(t.name, tool.name, StringComparison.OrdinalIgnoreCase)).ToArray();
            RibbonUi.SaveLibrary(lib);
            if (string.Equals(expandedToolName, tool.name, StringComparison.OrdinalIgnoreCase)) expandedToolName = null;
            ReloadTools();
            footerMessage = "Deleted " + tool.name + ".";
            Render();
        }
    }

    [Transaction(TransactionMode.Manual)]
    public class OpenStudioCommand : IExternalCommand {
        public Result Execute(ExternalCommandData data, ref string message, ElementSet elements) {
            return RibbonUi.OpenStudio(data.Application, "session", ref message);
        }
    }

    [Transaction(TransactionMode.Manual)]
    public class BridgeStatusCommand : IExternalCommand {
        public Result Execute(ExternalCommandData data, ref string message, ElementSet elements) {
            return RibbonUi.OpenStudio(data.Application, "session", ref message);
        }
    }

    [Transaction(TransactionMode.Manual)]
    public class ConnectAiCommand : IExternalCommand {
        public Result Execute(ExternalCommandData data, ref string message, ElementSet elements) {
            return RibbonUi.OpenStudio(data.Application, "clients", ref message);
        }
    }

    [Transaction(TransactionMode.Manual)]
    public class MyToolsCommand : IExternalCommand {
        public Result Execute(ExternalCommandData data, ref string message, ElementSet elements) {
            return RibbonUi.OpenStudio(data.Application, "tools", ref message);
        }
    }

    [Transaction(TransactionMode.Manual)]
    public class ToggleReadOnlyCommand : IExternalCommand {
        public Result Execute(ExternalCommandData data, ref string message, ElementSet elements) {
            var b = Bridge.Current;
            if (b == null) return Result.Failed;
            bool next = !b.IsReadOnlyLocked();
            b.SetReadOnlyLock(next, "Revit Ribbon button");
            RibbonUi.SyncReadOnlyRibbonButton(next);
            return Result.Succeeded;
        }
    }
}
