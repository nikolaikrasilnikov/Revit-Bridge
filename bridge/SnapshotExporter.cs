using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;
using Autodesk.Revit.DB;
using Autodesk.Revit.DB.Architecture;
#if NETFX
using Newtonsoft.Json;
#else
using System.Text.Encodings.Web;
using System.Text.Json;
#endif

namespace RevitWorkspace {
    /// <summary>
    /// On-Demand Model Snapshot Export (snapshot_export).
    /// Strictly read-only: NEVER opens a Transaction, NEVER modifies or saves the model.
    /// Exports normalized BIM data (mm / m2 / m3) as UTF-8 JSON to stateRoot/snapshots/
    /// for offline SQLite ingestion and diffing.
    /// </summary>
    internal static class SnapshotExporter {
        private const double FeetToMm = 304.8;
        private const double SqFtToM2 = 0.09290304;
        private const double CuFtToM3 = 0.028316846592;
        private const int DefaultElementLimit = 50000;
        private const int MaxElementLimit = 200000;

        private static readonly UTF8Encoding Utf8NoBom = new UTF8Encoding(false);
        private static readonly char[] InvalidSegmentChars = new[] { ':', '<', '>', '"', '|', '?', '*' };

        private static readonly BuiltInParameter[] LevelCandidateParams = {
            BuiltInParameter.WALL_BASE_CONSTRAINT,
            BuiltInParameter.FAMILY_LEVEL_PARAM,
            BuiltInParameter.SCHEDULE_LEVEL_PARAM,
            BuiltInParameter.LEVEL_PARAM,
            BuiltInParameter.ROOM_LEVEL_ID,
            BuiltInParameter.RBS_START_LEVEL_PARAM,
            BuiltInParameter.INSTANCE_REFERENCE_LEVEL_PARAM,
            BuiltInParameter.STAIRS_BASE_LEVEL_PARAM,
            BuiltInParameter.ROOF_BASE_LEVEL_PARAM
        };

        private static readonly KeyValuePair<BuiltInParameter, string>[] InstanceCoreParams = {
            new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.ALL_MODEL_MARK, "Mark"),
            new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.ALL_MODEL_INSTANCE_COMMENTS, "Comments"),
            new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.WALL_USER_HEIGHT_PARAM, "Unconnected Height"),
            new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.RBS_SYSTEM_NAME_PARAM, "System Name"),
            new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.RBS_SYSTEM_CLASSIFICATION_PARAM, "System Classification"),
            new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.RBS_CALCULATED_SIZE, "Size"),
            new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.STRUCTURAL_MATERIAL_PARAM, "Structural Material"),
            new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.WALL_STRUCTURAL_USAGE_PARAM, "Structural Usage"),
            new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.ROOM_DEPARTMENT, "Department"),
            new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.ROOM_OCCUPANCY, "Occupancy")
        };

        private static readonly KeyValuePair<BuiltInParameter, string>[] TypeCoreParams = BuildTypeCoreParams();

        private static KeyValuePair<BuiltInParameter, string>[] BuildTypeCoreParams() {
            var list = new List<KeyValuePair<BuiltInParameter, string>> {
                new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.ALL_MODEL_TYPE_MARK, "Type Mark"),
                new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.ALL_MODEL_DESCRIPTION, "Description"),
                new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.ALL_MODEL_MANUFACTURER, "Manufacturer"),
                new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.ALL_MODEL_MODEL, "Model"),
                new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.KEYNOTE_PARAM, "Keynote"),
                new KeyValuePair<BuiltInParameter, string>(BuiltInParameter.FIRE_RATING, "Fire Rating")
            };
            BuiltInParameter assemblyCode;
            if (Enum.TryParse<BuiltInParameter>("UNIFORMAT_CODE", out assemblyCode)) {
                list.Add(new KeyValuePair<BuiltInParameter, string>(assemblyCode, "Assembly Code"));
            }
            return list.ToArray();
        }

#if !NETFX
        private static readonly JsonSerializerOptions WriteOptions = new JsonSerializerOptions {
            MaxDepth = 64,
            WriteIndented = false,
            Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping
        };
#else
        private static readonly JsonSerializerSettings NetFxWriteSettings = new JsonSerializerSettings {
            ReferenceLoopHandling = ReferenceLoopHandling.Error,
            MaxDepth = 64,
            DateFormatHandling = DateFormatHandling.IsoDateFormat,
            DateParseHandling = DateParseHandling.None
        };
#endif

        private sealed class SnapshotPayload {
            public string snapshotId { get; set; }
            public string name { get; set; }
            public string source { get; set; }
            public SnapshotMeta meta { get; set; }
            public List<SnapshotLevel> levels { get; set; }
            public List<SnapshotRoom> rooms { get; set; }
            public List<SnapshotElement> elements { get; set; }
            public List<SnapshotWarning> warnings { get; set; }
        }

        private sealed class SnapshotMeta {
            public string documentTitle { get; set; }
            public string documentPath { get; set; }
            public string revitVersion { get; set; }
            public string bridgeVersion { get; set; }
            public string capturedUtc { get; set; }
            public SnapshotUnits units { get; set; }
        }

        private sealed class SnapshotUnits {
            public string length { get; set; }
            public string area { get; set; }
            public string volume { get; set; }
        }

        private sealed class SnapshotLevel {
            public string id { get; set; }
            public string name { get; set; }
            public double elevationMm { get; set; }
        }

        private sealed class SnapshotBbox {
            public double[] min { get; set; }
            public double[] max { get; set; }
        }

        private sealed class SnapshotRoom {
            public string id { get; set; }
            public string number { get; set; }
            public string name { get; set; }
            public string level { get; set; }
            public double areaM2 { get; set; }
            public SnapshotBbox bboxMm { get; set; }
        }

        private sealed class SnapshotElement {
            public string id { get; set; }
            public string uniqueId { get; set; }
            public string category { get; set; }
            public string builtInCategory { get; set; }
            public string family { get; set; }
            public string typeName { get; set; }
            public string level { get; set; }
            public string phase { get; set; }
            public string workset { get; set; }
            public double? areaM2 { get; set; }
            public double? volumeM3 { get; set; }
            public double? lengthMm { get; set; }
            public SnapshotBbox bboxMm { get; set; }
            public Dictionary<string, string> parameters { get; set; }
        }

        private sealed class SnapshotWarning {
            public string guid { get; set; }
            public string severity { get; set; }
            public string description { get; set; }
            public string[] elementIds { get; set; }
        }

        private sealed class CachedTypeInfo {
            public string Family;
            public string TypeName;
            public Dictionary<string, string> TypeParameters;
        }

        internal static object Export(Document doc, Arguments args, string stateRoot, string revitVersion, string bridgeVersion) {
            if (doc == null || !doc.IsValidObject) throw new InvalidOperationException("Target document is not valid");
            var sw = Stopwatch.StartNew();
            args = args ?? new Arguments();

            string snapshotId = ResolveSnapshotId(args.snapshotId);
            string snapshotName = !string.IsNullOrWhiteSpace(args.snapshotName)
                ? args.snapshotName.Trim()
                : (doc.Title ?? "");
            string rawPath = ResolveRawPath(stateRoot, snapshotId, args.rawPath);
            bool includeParameters = args.includeParameters ?? true;
            string[] extraParamNames = NormalizeParameterNames(args.parameterNames);
            int limit = args.limit > 0
                ? Math.Max(1, Math.Min(MaxElementLimit, args.limit))
                : DefaultElementLimit;

            // 1. Levels
            var levelCache = new Dictionary<long, string>();
            var levels = new List<SnapshotLevel>();
            foreach (Level lv in new FilteredElementCollector(doc)
                .OfClass(typeof(Level))
                .Cast<Level>()
                .OrderBy(l => l.Elevation)
                .ThenBy(l => IdCompat.Value(l.Id))) {
                long lid = IdCompat.Value(lv.Id);
                string lvName = lv.Name ?? "";
                levelCache[lid] = lvName;
                levels.Add(new SnapshotLevel {
                    id = lid.ToString(CultureInfo.InvariantCulture),
                    name = lvName,
                    elevationMm = ToMmOrZero(lv.Elevation)
                });
            }

            // 2. Phases cache
            var phaseCache = new Dictionary<long, string>();
            foreach (Phase ph in doc.Phases) {
                if (ph != null && ph.IsValidObject) {
                    phaseCache[IdCompat.Value(ph.Id)] = ph.Name;
                }
            }

            // 3. Worksets cache (only when workshared)
            Dictionary<WorksetId, string> worksetCache = null;
            if (doc.IsWorkshared) {
                worksetCache = new Dictionary<WorksetId, string>();
                foreach (Workset ws in new FilteredWorksetCollector(doc)) {
                    worksetCache[ws.Id] = ws.Name;
                }
            }

            // 4. Rooms
            var rooms = new List<SnapshotRoom>();
            foreach (Room r in new FilteredElementCollector(doc)
                .OfCategory(BuiltInCategory.OST_Rooms)
                .WhereElementIsNotElementType()
                .OfType<Room>()
                .OrderBy(rm => rm.Number ?? "", StringComparer.OrdinalIgnoreCase)
                .ThenBy(rm => IdCompat.Value(rm.Id))) {
                string rName = r.get_Parameter(BuiltInParameter.ROOM_NAME)?.AsString();
                if (string.IsNullOrEmpty(rName)) rName = r.Name ?? "";
                rooms.Add(new SnapshotRoom {
                    id = IdCompat.Value(r.Id).ToString(CultureInfo.InvariantCulture),
                    number = r.Number ?? "",
                    name = rName,
                    level = ResolveLevelName(doc, r, levelCache),
                    areaM2 = ToM2OrZero(r.Area),
                    bboxMm = SafeBboxMm(r)
                });
            }

            // 5. Elements (with optional category filter and strict limit)
            bool hasCategoryFilter = args.categories != null && args.categories.Any(c => !string.IsNullOrWhiteSpace(c));
            List<ElementId> categoryIds = hasCategoryFilter ? ResolveCategoryFilter(doc, args.categories) : null;

            var elements = new List<SnapshotElement>();
            bool truncated = false;

            if (!hasCategoryFilter || (categoryIds != null && categoryIds.Count > 0)) {
                var collector = new FilteredElementCollector(doc).WhereElementIsNotElementType();
                if (categoryIds != null && categoryIds.Count > 0) {
                    collector = collector.WherePasses(new ElementMulticategoryFilter(categoryIds));
                }

                var typeCache = new Dictionary<long, CachedTypeInfo>();

                foreach (Element el in collector) {
                    if (el == null) continue;
                    var cat = el.Category;
                    if (cat == null) continue;
                    if (!hasCategoryFilter && (cat.CategoryType != CategoryType.Model || string.IsNullOrEmpty(cat.Name))) {
                        continue;
                    }

                    if (elements.Count >= limit) {
                        truncated = true;
                        break;
                    }

                    elements.Add(ExtractElement(
                        doc, el, levelCache, phaseCache, worksetCache, typeCache,
                        includeParameters, extraParamNames));
                }
            }

            // 6. Warnings
            var warnings = new List<SnapshotWarning>();
            var docWarnings = doc.GetWarnings();
            if (docWarnings != null) {
                for (int i = 0; i < docWarnings.Count; i++) {
                    var w = docWarnings[i];
                    if (w == null) continue;
                    var failing = w.GetFailingElements();
                    string[] ids = failing == null
                        ? new string[0]
                        : failing.Select(id => IdCompat.Value(id).ToString(CultureInfo.InvariantCulture)).ToArray();
                    warnings.Add(new SnapshotWarning {
                        guid = w.GetFailureDefinitionId().Guid.ToString(),
                        severity = w.GetSeverity().ToString(),
                        description = w.GetDescriptionText() ?? "",
                        elementIds = ids
                    });
                }
            }

            var payload = new SnapshotPayload {
                snapshotId = snapshotId,
                name = snapshotName,
                source = "live",
                meta = new SnapshotMeta {
                    documentTitle = doc.Title ?? "",
                    documentPath = PolicyGuard.RedactPath(doc.PathName ?? ""),
                    revitVersion = revitVersion ?? "",
                    bridgeVersion = bridgeVersion ?? "",
                    capturedUtc = DateTime.UtcNow.ToString("o"),
                    units = new SnapshotUnits {
                        length = "mm",
                        area = "m2",
                        volume = "m3"
                    }
                },
                levels = levels,
                rooms = rooms,
                elements = elements,
                warnings = warnings
            };

            long bytes = WriteJsonAtomic(rawPath, payload);
            sw.Stop();

            return new {
                snapshotId = snapshotId,
                name = snapshotName,
                rawPath = rawPath,
                documentTitle = payload.meta.documentTitle,
                levelsCount = levels.Count,
                roomsCount = rooms.Count,
                elementCount = elements.Count,
                truncated = truncated,
                warningsCount = warnings.Count,
                bytes = bytes,
                elapsedMs = sw.ElapsedMilliseconds
            };
        }

        private static string ResolveSnapshotId(string input) {
            if (string.IsNullOrWhiteSpace(input)) return Guid.NewGuid().ToString();
            string trimmed = input.Trim();
            if (trimmed.Length > 128 || trimmed.Contains("..") || trimmed.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0) {
                throw new ArgumentException("Invalid snapshotId");
            }
            return trimmed;
        }

        private static string ResolveRawPath(string stateRoot, string snapshotId, string requestedRawPath) {
            if (string.IsNullOrWhiteSpace(stateRoot)) {
                throw new InvalidOperationException("stateRoot is not configured");
            }
            string root = Path.GetFullPath(stateRoot).TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
            string full;
            if (string.IsNullOrWhiteSpace(requestedRawPath)) {
                full = Path.GetFullPath(Path.Combine(root, "snapshots", snapshotId + ".raw.json"));
            } else {
                string trimmed = requestedRawPath.Trim();
                full = Path.GetFullPath(Path.IsPathRooted(trimmed) ? trimmed : Path.Combine(root, trimmed));
            }

            if (!full.StartsWith(root + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase) ||
                !string.Equals(Path.GetExtension(full), ".json", StringComparison.OrdinalIgnoreCase)) {
                throw new ArgumentException("Snapshot rawPath must be a .json file inside stateRoot");
            }

            foreach (string segment in full.Substring(root.Length + 1).Split(Path.DirectorySeparatorChar)) {
                if (string.IsNullOrEmpty(segment) ||
                    segment.EndsWith(".", StringComparison.Ordinal) ||
                    segment.EndsWith(" ", StringComparison.Ordinal) ||
                    segment.IndexOfAny(InvalidSegmentChars) >= 0) {
                    throw new ArgumentException("Invalid snapshot output path component");
                }
            }

            if (Directory.Exists(full)) {
                throw new ArgumentException("Snapshot rawPath cannot point to a directory");
            }

            AssertNoReparsePoints(full, root);

            string parent = Path.GetDirectoryName(full);
            if (!string.IsNullOrEmpty(parent) && !Directory.Exists(parent)) {
                Directory.CreateDirectory(parent);
            }

            AssertNoReparsePoints(full, root);
            return full;
        }

        private static void AssertNoReparsePoints(string target, string root) {
            for (string p = target; !string.IsNullOrEmpty(p); p = Path.GetDirectoryName(p)) {
                if ((File.Exists(p) || Directory.Exists(p)) && (File.GetAttributes(p) & FileAttributes.ReparsePoint) != 0) {
                    throw new ArgumentException("Links and junctions are not permitted in snapshot path");
                }
                if (string.Equals(p, root, StringComparison.OrdinalIgnoreCase)) break;
            }
        }

        private static long WriteJsonAtomic(string path, SnapshotPayload payload) {
            string temp = path + "." + Guid.NewGuid().ToString("N") + ".tmp";
            long bytes;
            try {
                using (var fs = new FileStream(temp, FileMode.CreateNew, FileAccess.Write, FileShare.None, 65536)) {
#if NETFX
                    using (var sw = new StreamWriter(fs, Utf8NoBom, 65536, true))
                    using (var jw = new JsonTextWriter(sw)) {
                        jw.Formatting = Formatting.None;
                        var serializer = JsonSerializer.Create(NetFxWriteSettings);
                        serializer.Serialize(jw, payload);
                        jw.Flush();
                    }
#else
                    JsonSerializer.Serialize(fs, payload, WriteOptions);
#endif
                    fs.Flush();
                    bytes = fs.Length;
                }

                for (int attempt = 0; ; attempt++) {
                    try {
                        if (File.Exists(path)) File.Replace(temp, path, null);
                        else File.Move(temp, path);
                        break;
                    } catch (IOException) {
                        if (attempt >= 5) throw;
                        Thread.Sleep(20 * (attempt + 1));
                    }
                }
                return bytes;
            } finally {
                try {
                    if (File.Exists(temp)) File.Delete(temp);
                } catch {
                    // Best-effort cleanup of temp file.
                }
            }
        }

        private static string[] NormalizeParameterNames(string[] names) {
            if (names == null || names.Length == 0) return new string[0];
            var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            var list = new List<string>();
            for (int i = 0; i < names.Length; i++) {
                string raw = names[i];
                if (string.IsNullOrWhiteSpace(raw)) continue;
                string trimmed = raw.Trim();
                if (seen.Add(trimmed)) list.Add(trimmed);
            }
            return list.ToArray();
        }

        private static List<ElementId> ResolveCategoryFilter(Document doc, string[] categories) {
            if (categories == null || categories.Length == 0) return null;
            var ids = new HashSet<long>();
            var result = new List<ElementId>();

            var nameLookup = new Dictionary<string, ElementId>(StringComparer.OrdinalIgnoreCase);
            foreach (Category cat in doc.Settings.Categories) {
                if (cat != null && !string.IsNullOrEmpty(cat.Name)) {
                    nameLookup[cat.Name] = cat.Id;
                }
            }

            foreach (string raw in categories) {
                if (string.IsNullOrWhiteSpace(raw)) continue;
                string key = raw.Trim();
                ElementId found = null;
                BuiltInCategory bic;
                if (Enum.TryParse<BuiltInCategory>(key, true, out bic)) {
                    found = new ElementId(bic);
                } else if (Enum.TryParse<BuiltInCategory>("OST_" + key.Replace(" ", ""), true, out bic)) {
                    found = new ElementId(bic);
                } else if (nameLookup.TryGetValue(key, out ElementId byName)) {
                    found = byName;
                }
                if (found != null && ids.Add(IdCompat.Value(found))) {
                    result.Add(found);
                }
            }
            return result;
        }

        private static SnapshotElement ExtractElement(
            Document doc,
            Element el,
            Dictionary<long, string> levelCache,
            Dictionary<long, string> phaseCache,
            Dictionary<WorksetId, string> worksetCache,
            Dictionary<long, CachedTypeInfo> typeCache,
            bool includeParameters,
            string[] extraParamNames) {

            var cat = el.Category;
            string catName = cat != null ? cat.Name : null;
            string bic = cat != null ? FormatBuiltInCategory(IdCompat.Value(cat.Id)) : null;

            CachedTypeInfo typeInfo = ResolveTypeInfo(doc, el, typeCache, includeParameters, extraParamNames);
            string family = typeInfo != null ? typeInfo.Family : null;
            string typeName = typeInfo != null && !string.IsNullOrEmpty(typeInfo.TypeName) ? typeInfo.TypeName : el.Name;

            string level = ResolveLevelName(doc, el, levelCache);
            string phase = ResolvePhaseName(el, phaseCache);
            string workset = ResolveWorksetName(el, worksetCache);

            var parameters = new Dictionary<string, string>(StringComparer.Ordinal);
            if (includeParameters) {
                if (typeInfo != null && typeInfo.TypeParameters != null) {
                    foreach (var kv in typeInfo.TypeParameters) {
                        parameters[kv.Key] = kv.Value;
                    }
                }
                for (int i = 0; i < InstanceCoreParams.Length; i++) {
                    var spec = InstanceCoreParams[i];
                    string val = ReadParameterValue(el.get_Parameter(spec.Key));
                    if (!string.IsNullOrEmpty(val)) {
                        parameters[spec.Value] = val;
                    }
                }
                for (int i = 0; i < extraParamNames.Length; i++) {
                    string pName = extraParamNames[i];
                    string val = ReadParameterValue(el.LookupParameter(pName));
                    if (!string.IsNullOrEmpty(val)) {
                        parameters[pName] = val;
                    }
                }
            }

            return new SnapshotElement {
                id = IdCompat.Value(el.Id).ToString(CultureInfo.InvariantCulture),
                uniqueId = el.UniqueId ?? "",
                category = catName,
                builtInCategory = bic,
                family = family,
                typeName = typeName,
                level = level,
                phase = phase,
                workset = workset,
                areaM2 = ExtractAreaM2(el),
                volumeM3 = ExtractVolumeM3(el),
                lengthMm = ExtractLengthMm(el),
                bboxMm = SafeBboxMm(el),
                parameters = parameters
            };
        }

        private static CachedTypeInfo ResolveTypeInfo(
            Document doc,
            Element el,
            Dictionary<long, CachedTypeInfo> typeCache,
            bool includeParameters,
            string[] extraParamNames) {

            ElementId tid = el.GetTypeId();
            if (tid == null || tid == ElementId.InvalidElementId) return null;
            long rawTid = IdCompat.Value(tid);
            CachedTypeInfo cached;
            if (typeCache.TryGetValue(rawTid, out cached)) return cached;

            Element typeEl = doc.GetElement(tid);
            if (typeEl == null) {
                typeCache[rawTid] = null;
                return null;
            }

            var et = typeEl as ElementType;
            var info = new CachedTypeInfo {
                Family = et != null ? et.FamilyName : null,
                TypeName = typeEl.Name
            };

            if (includeParameters) {
                var typeParams = new Dictionary<string, string>(StringComparer.Ordinal);
                for (int i = 0; i < TypeCoreParams.Length; i++) {
                    var spec = TypeCoreParams[i];
                    string val = ReadParameterValue(typeEl.get_Parameter(spec.Key));
                    if (!string.IsNullOrEmpty(val)) {
                        typeParams[spec.Value] = val;
                    }
                }
                for (int i = 0; i < extraParamNames.Length; i++) {
                    string pName = extraParamNames[i];
                    string val = ReadParameterValue(typeEl.LookupParameter(pName));
                    if (!string.IsNullOrEmpty(val)) {
                        typeParams[pName] = val;
                    }
                }
                if (typeParams.Count > 0) info.TypeParameters = typeParams;
            }

            typeCache[rawTid] = info;
            return info;
        }

        private static string ResolveLevelName(Document doc, Element el, Dictionary<long, string> levelCache) {
            ElementId lid = ResolveLevelId(el);
            if (lid == null || lid == ElementId.InvalidElementId) return null;
            long val = IdCompat.Value(lid);
            string name;
            if (levelCache.TryGetValue(val, out name)) return name;
            var lv = doc.GetElement(lid) as Level;
            name = lv != null ? lv.Name : null;
            levelCache[val] = name;
            return name;
        }

        private static ElementId ResolveLevelId(Element el) {
            if (el == null) return ElementId.InvalidElementId;
            if (el.LevelId != null && el.LevelId != ElementId.InvalidElementId) return el.LevelId;

            if (el is Room r && r.LevelId != null && r.LevelId != ElementId.InvalidElementId) return r.LevelId;

            for (int i = 0; i < LevelCandidateParams.Length; i++) {
                var p = el.get_Parameter(LevelCandidateParams[i]);
                if (p != null && p.StorageType == StorageType.ElementId) {
                    var id = p.AsElementId();
                    if (id != null && id != ElementId.InvalidElementId) return id;
                }
            }
            return ElementId.InvalidElementId;
        }

        private static string ResolvePhaseName(Element el, Dictionary<long, string> phaseCache) {
            if (el == null || phaseCache == null || phaseCache.Count == 0) return null;
            try {
                ElementId pid = el.CreatedPhaseId;
                if (pid == null || pid == ElementId.InvalidElementId) return null;
                string name;
                return phaseCache.TryGetValue(IdCompat.Value(pid), out name) ? name : null;
            } catch {
                return null;
            }
        }

        private static string ResolveWorksetName(Element el, Dictionary<WorksetId, string> worksetCache) {
            if (el == null || worksetCache == null || worksetCache.Count == 0) return null;
            try {
                WorksetId wid = el.WorksetId;
                if (wid == null || wid == WorksetId.InvalidWorksetId) return null;
                string name;
                return worksetCache.TryGetValue(wid, out name) ? name : null;
            } catch {
                return null;
            }
        }

        private static double? ExtractAreaM2(Element el) {
            if (el is Room r) {
                return r.Area > 0 ? ToM2(r.Area) : null;
            }
            double? raw = ReadPositiveDoubleParam(el, BuiltInParameter.HOST_AREA_COMPUTED)
                ?? ReadPositiveDoubleParam(el, BuiltInParameter.ROOM_AREA);
            return raw.HasValue ? ToM2(raw.Value) : null;
        }

        private static double? ExtractVolumeM3(Element el) {
            if (el is Room r) {
                return r.Volume > 0 ? ToM3(r.Volume) : null;
            }
            double? raw = ReadPositiveDoubleParam(el, BuiltInParameter.HOST_VOLUME_COMPUTED)
                ?? ReadPositiveDoubleParam(el, BuiltInParameter.ROOM_VOLUME);
            return raw.HasValue ? ToM3(raw.Value) : null;
        }

        private static double? ExtractLengthMm(Element el) {
            double? raw = ReadPositiveDoubleParam(el, BuiltInParameter.CURVE_ELEM_LENGTH)
                ?? ReadPositiveDoubleParam(el, BuiltInParameter.INSTANCE_LENGTH_PARAM);
            if (raw.HasValue) return ToMm(raw.Value);

            if (el.Location is LocationCurve lc && lc.Curve != null) {
                try {
                    double len = lc.Curve.Length;
                    if (len > 0 && !double.IsNaN(len) && !double.IsInfinity(len)) {
                        return ToMm(len);
                    }
                } catch {
                    // Some unbound or degenerate curves cannot report length.
                }
            }
            return null;
        }

        private static double? ReadPositiveDoubleParam(Element el, BuiltInParameter bip) {
            var p = el.get_Parameter(bip);
            if (p == null || !p.HasValue || p.StorageType != StorageType.Double) return null;
            double v = p.AsDouble();
            if (v <= 0 || double.IsNaN(v) || double.IsInfinity(v)) return null;
            return v;
        }

        private static string ReadParameterValue(Parameter p) {
            if (p == null || !p.HasValue) return null;
            try {
                switch (p.StorageType) {
                    case StorageType.String: {
                        string s = p.AsString();
                        return string.IsNullOrWhiteSpace(s) ? null : s.Trim();
                    }
                    case StorageType.Integer: {
                        string vs = p.AsValueString();
                        if (!string.IsNullOrWhiteSpace(vs)) return vs.Trim();
                        return p.AsInteger().ToString(CultureInfo.InvariantCulture);
                    }
                    case StorageType.Double: {
                        string vs = p.AsValueString();
                        if (!string.IsNullOrWhiteSpace(vs)) return vs.Trim();
                        double d = p.AsDouble();
                        if (double.IsNaN(d) || double.IsInfinity(d)) return null;
                        return d.ToString("G", CultureInfo.InvariantCulture);
                    }
                    case StorageType.ElementId: {
                        ElementId eid = p.AsElementId();
                        if (eid == null || eid == ElementId.InvalidElementId) return null;
                        string vs = p.AsValueString();
                        if (!string.IsNullOrWhiteSpace(vs)) return vs.Trim();
                        return IdCompat.Value(eid).ToString(CultureInfo.InvariantCulture);
                    }
                    default:
                        return null;
                }
            } catch {
                return null;
            }
        }

        private static SnapshotBbox SafeBboxMm(Element el) {
            try {
                BoundingBoxXYZ bb = el.get_BoundingBox(null);
                if (bb == null || bb.Min == null || bb.Max == null) return null;
                double? x0 = ToMm(bb.Min.X), y0 = ToMm(bb.Min.Y), z0 = ToMm(bb.Min.Z);
                double? x1 = ToMm(bb.Max.X), y1 = ToMm(bb.Max.Y), z1 = ToMm(bb.Max.Z);
                if (!x0.HasValue || !y0.HasValue || !z0.HasValue || !x1.HasValue || !y1.HasValue || !z1.HasValue) {
                    return null;
                }
                return new SnapshotBbox {
                    min = new[] { x0.Value, y0.Value, z0.Value },
                    max = new[] { x1.Value, y1.Value, z1.Value }
                };
            } catch {
                return null;
            }
        }

        private static double? ToMm(double feet) {
            if (double.IsNaN(feet) || double.IsInfinity(feet)) return null;
            return Math.Round(feet * FeetToMm, 1, MidpointRounding.AwayFromZero);
        }

        private static double ToMmOrZero(double feet) {
            return ToMm(feet) ?? 0.0;
        }

        private static double? ToM2(double sqFt) {
            if (double.IsNaN(sqFt) || double.IsInfinity(sqFt)) return null;
            return Math.Round(sqFt * SqFtToM2, 2, MidpointRounding.AwayFromZero);
        }

        private static double ToM2OrZero(double sqFt) {
            return ToM2(sqFt) ?? 0.0;
        }

        private static double? ToM3(double cuFt) {
            if (double.IsNaN(cuFt) || double.IsInfinity(cuFt)) return null;
            return Math.Round(cuFt * CuFtToM3, 3, MidpointRounding.AwayFromZero);
        }

        private static string FormatBuiltInCategory(long rawId) {
#if LEGACY_ELEMENTID
            if (rawId >= int.MinValue && rawId <= int.MaxValue && Enum.IsDefined(typeof(BuiltInCategory), (int)rawId))
                return ((BuiltInCategory)(int)rawId).ToString();
            return rawId.ToString(CultureInfo.InvariantCulture);
#else
            return Enum.IsDefined(typeof(BuiltInCategory), rawId)
                ? ((BuiltInCategory)rawId).ToString()
                : rawId.ToString(CultureInfo.InvariantCulture);
#endif
        }
    }
}
