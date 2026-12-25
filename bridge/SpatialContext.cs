using System;
using System.Collections.Generic;
using System.Linq;
using Autodesk.Revit.DB;
using Autodesk.Revit.DB.Architecture;
using Autodesk.Revit.UI;

namespace RevitWorkspace {
    /// <summary>
    /// Level 1 BIM Scene Graph (model_summary) and Level 2 Spatial Queries (spatial_query).
    /// All linear coordinates/dimensions are returned in MILLIMETERS (mm) and areas in m2,
    /// rounded cleanly to 1 decimal place.
    /// </summary>
    internal static class SpatialContext {
        private const double FeetToMm = 304.8;
        private const double SqFtToM2 = 0.09290304;

        internal static double ToMm(double feet) {
            return Math.Round(feet * FeetToMm, 1, MidpointRounding.AwayFromZero);
        }

        internal static double ToFeet(double mm) {
            return mm / FeetToMm;
        }

        internal static double ToM2(double sqFt) {
            return Math.Round(sqFt * SqFtToM2, 1, MidpointRounding.AwayFromZero);
        }

        private static double[] Pt2Mm(XYZ pt) {
            return new[] { ToMm(pt.X), ToMm(pt.Y) };
        }

        private static double[] Pt3Mm(XYZ pt) {
            return new[] { ToMm(pt.X), ToMm(pt.Y), ToMm(pt.Z) };
        }

        private static object BboxMm(BoundingBoxXYZ bb) {
            if (bb == null) return null;
            return new {
                min = Pt3Mm(bb.Min),
                max = Pt3Mm(bb.Max)
            };
        }

        private sealed class GridInfo {
            public string Id;
            public string Name;
            public string Axis; // "X", "Y", "Diag"
            public XYZ Start;
            public XYZ End;
            public XYZ Dir2D;
            public double Length2D;
        }

        private static List<GridInfo> CollectGrids(Document doc) {
            var list = new List<GridInfo>();
            foreach (Grid g in new FilteredElementCollector(doc).OfClass(typeof(Grid)).Cast<Grid>()) {
                var curve = g.Curve;
                if (curve == null) continue;
                XYZ p0 = curve.GetEndPoint(0);
                XYZ p1 = curve.GetEndPoint(1);
                double dx = p1.X - p0.X;
                double dy = p1.Y - p0.Y;
                double len = Math.Sqrt(dx * dx + dy * dy);
                if (len < 1e-6) continue;

                string axis;
                if (curve is Arc) {
                    axis = "Diag";
                } else if (Math.Abs(dy) <= Math.Abs(dx) * 0.05) {
                    axis = "X";
                } else if (Math.Abs(dx) <= Math.Abs(dy) * 0.05) {
                    axis = "Y";
                } else {
                    axis = "Diag";
                }

                list.Add(new GridInfo {
                    Id = IdCompat.Value(g.Id).ToString(),
                    Name = g.Name,
                    Axis = axis,
                    Start = p0,
                    End = p1,
                    Dir2D = new XYZ(dx / len, dy / len, 0),
                    Length2D = len
                });
            }
            return list.OrderBy(g => g.Name, StringComparer.OrdinalIgnoreCase).ToList();
        }

        private static double PointToLine2DDistance(XYZ pt, GridInfo g) {
            // Perpendicular distance from pt to infinite 2D line defined by (Start, Dir2D).
            double vx = pt.X - g.Start.X;
            double vy = pt.Y - g.Start.Y;
            return Math.Abs(vx * g.Dir2D.Y - vy * g.Dir2D.X);
        }

        private static string NearestGrid(XYZ pt, List<GridInfo> grids) {
            if (pt == null || grids == null || grids.Count == 0) return null;

            GridInfo bestY = null; // Vertical line (constant X)
            double distY = double.MaxValue;
            GridInfo bestX = null; // Horizontal line (constant Y)
            double distX = double.MaxValue;
            GridInfo bestDiag = null;
            double distDiag = double.MaxValue;

            for (int i = 0; i < grids.Count; i++) {
                var g = grids[i];
                double d = PointToLine2DDistance(pt, g);
                if (g.Axis == "Y") {
                    if (d < distY) { distY = d; bestY = g; }
                } else if (g.Axis == "X") {
                    if (d < distX) { distX = d; bestX = g; }
                } else {
                    if (d < distDiag) { distDiag = d; bestDiag = g; }
                }
            }

            if (bestY != null && bestX != null) {
                return bestY.Name + "/" + bestX.Name;
            }
            if (bestY != null) return bestY.Name;
            if (bestX != null) return bestX.Name;
            return bestDiag != null ? bestDiag.Name : null;
        }

        private static string ResolveLevelName(Document doc, Element el, Dictionary<long, string> levelCache) {
            ElementId lid = ResolveLevelId(doc, el);
            if (lid == null || lid == ElementId.InvalidElementId) return null;
            long val = IdCompat.Value(lid);
            string name;
            if (levelCache.TryGetValue(val, out name)) return name;
            var lv = doc.GetElement(lid) as Level;
            name = lv != null ? lv.Name : null;
            levelCache[val] = name;
            return name;
        }

        private static ElementId ResolveLevelId(Document doc, Element el) {
            if (el == null) return ElementId.InvalidElementId;
            if (el.LevelId != null && el.LevelId != ElementId.InvalidElementId) return el.LevelId;

            if (el is Room r && r.LevelId != null && r.LevelId != ElementId.InvalidElementId) return r.LevelId;

            BuiltInParameter[] candidates = {
                BuiltInParameter.WALL_BASE_CONSTRAINT,
                BuiltInParameter.FAMILY_LEVEL_PARAM,
                BuiltInParameter.SCHEDULE_LEVEL_PARAM,
                BuiltInParameter.LEVEL_PARAM,
                BuiltInParameter.ROOM_LEVEL_ID,
                BuiltInParameter.RBS_START_LEVEL_PARAM,
                BuiltInParameter.INSTANCE_REFERENCE_LEVEL_PARAM
            };
            for (int i = 0; i < candidates.Length; i++) {
                var p = el.get_Parameter(candidates[i]);
                if (p != null && p.StorageType == StorageType.ElementId) {
                    var id = p.AsElementId();
                    if (id != null && id != ElementId.InvalidElementId) return id;
                }
            }
            return ElementId.InvalidElementId;
        }

        private static XYZ ElementCenter(Element el, BoundingBoxXYZ bb) {
            if (el.Location is LocationPoint lp && lp.Point != null) return lp.Point;
            if (el.Location is LocationCurve lc && lc.Curve != null) {
                try { return lc.Curve.Evaluate(0.5, true); } catch { }
            }
            if (bb != null) return new XYZ((bb.Min.X + bb.Max.X) * 0.5, (bb.Min.Y + bb.Max.Y) * 0.5, (bb.Min.Z + bb.Max.Z) * 0.5);
            return null;
        }

        private static double? ElementAreaM2(Element el) {
            if (el is Room r) {
                return r.Area > 0 ? (double?)ToM2(r.Area) : null;
            }
            var p = el.get_Parameter(BuiltInParameter.HOST_AREA_COMPUTED);
            if (p != null && p.HasValue && p.StorageType == StorageType.Double) {
                double v = p.AsDouble();
                if (v > 0) return ToM2(v);
            }
            return null;
        }

        private static string ElementTypeName(Document doc, Element el) {
            if (el is Wall w) return w.WallType != null ? w.WallType.Name : w.Name;
            if (el is FamilyInstance fi) {
                if (fi.Symbol != null) {
                    string fam = fi.Symbol.FamilyName;
                    string sym = fi.Symbol.Name;
                    return string.IsNullOrEmpty(fam) ? sym : fam + ": " + sym;
                }
                return fi.Name;
            }
            ElementId tid = el.GetTypeId();
            if (tid != null && tid != ElementId.InvalidElementId) {
                var et = doc.GetElement(tid);
                if (et != null && !string.IsNullOrEmpty(et.Name)) return et.Name;
            }
            return el.Name;
        }

        /// <summary>
        /// Operation: model_summary (Level 1 BIM Scene Graph)
        /// </summary>
        internal static object ModelSummary(UIApplication app, Document doc, Arguments args, object docInfo) {
            // 1. Levels sorted by elevation
            var levels = new FilteredElementCollector(doc)
                .OfClass(typeof(Level))
                .Cast<Level>()
                .OrderBy(l => l.Elevation)
                .Select(l => new {
                    id = IdCompat.Value(l.Id).ToString(),
                    name = l.Name,
                    elevationMm = ToMm(l.Elevation)
                })
                .ToArray();

            var levelMap = new Dictionary<long, string>();
            foreach (Level l in new FilteredElementCollector(doc).OfClass(typeof(Level)).Cast<Level>()) {
                levelMap[IdCompat.Value(l.Id)] = l.Name;
            }

            // 2. Grids (up to 200)
            var allGrids = CollectGrids(doc);
            var grids = allGrids.Take(200).Select(g => new {
                id = g.Id,
                name = g.Name,
                axis = g.Axis,
                startMm = Pt2Mm(g.Start),
                endMm = Pt2Mm(g.End)
            }).ToArray();

            // 3. Rooms (up to 300, paginated)
            int roomOffset = Math.Max(0, args.offset);
            int roomLimit = args.limit > 0 ? Math.Min(300, args.limit) : 300;
            var allRooms = new FilteredElementCollector(doc)
                .OfCategory(BuiltInCategory.OST_Rooms)
                .WhereElementIsNotElementType()
                .OfType<Room>()
                .OrderBy(r => r.Number ?? "", StringComparer.OrdinalIgnoreCase)
                .ThenBy(r => IdCompat.Value(r.Id))
                .ToList();

            var roomsPage = allRooms.Skip(roomOffset).Take(roomLimit).Select(r => {
                string rName = r.get_Parameter(BuiltInParameter.ROOM_NAME)?.AsString();
                if (string.IsNullOrEmpty(rName)) rName = r.Name;
                var bb = r.get_BoundingBox(null);
                return new {
                    id = IdCompat.Value(r.Id).ToString(),
                    number = r.Number,
                    name = rName,
                    level = ResolveLevelName(doc, r, levelMap),
                    areaM2 = ToM2(r.Area),
                    bboxMm = BboxMm(bb)
                };
            }).ToArray();

            // 4. Categories: top non-empty model categories
            var catCounts = new Dictionary<long, KeyValuePair<string, int>>();
            foreach (Element el in new FilteredElementCollector(doc).WhereElementIsNotElementType()) {
                var cat = el.Category;
                if (cat == null || cat.CategoryType != CategoryType.Model) continue;
                if (string.IsNullOrEmpty(cat.Name)) continue;
                long cid = IdCompat.Value(cat.Id);
                KeyValuePair<string, int> entry;
                if (catCounts.TryGetValue(cid, out entry)) {
                    catCounts[cid] = new KeyValuePair<string, int>(entry.Key, entry.Value + 1);
                } else {
                    catCounts[cid] = new KeyValuePair<string, int>(cat.Name, 1);
                }
            }
            var categories = catCounts
                .OrderByDescending(kv => kv.Value.Value)
                .ThenBy(kv => kv.Value.Key, StringComparer.OrdinalIgnoreCase)
                .Take(60)
                .Select(kv => new {
                    name = kv.Value.Key,
                    builtInCategory = FormatBuiltInCategory(kv.Key),
                    count = kv.Value.Value
                })
                .ToArray();

            // 5. Views: summary counts by ViewType + up to 50 key views
            var nonTemplateViews = new FilteredElementCollector(doc)
                .OfClass(typeof(View))
                .Cast<View>()
                .Where(v => !v.IsTemplate)
                .ToList();

            var viewCountsByType = nonTemplateViews
                .GroupBy(v => v.ViewType.ToString())
                .OrderByDescending(g => g.Count())
                .ToDictionary(g => g.Key, g => g.Count());

            var keyViews = nonTemplateViews
                .Where(v => v is View3D || v is ViewPlan || v is ViewSection || v is ViewSheet || v is ViewDrafting)
                .OrderBy(v => ViewPriority(v))
                .ThenBy(v => v.Name, StringComparer.OrdinalIgnoreCase)
                .Take(50)
                .Select(v => new {
                    id = IdCompat.Value(v.Id).ToString(),
                    name = v.Name,
                    viewType = v.ViewType.ToString(),
                    level = v.GenLevel != null ? v.GenLevel.Name : null
                })
                .ToArray();

            // 6. Warnings count
            int warningsCount = doc.GetWarnings().Count;

            return new {
                document = docInfo,
                units = new { length = "mm", area = "m2" },
                levels = levels,
                gridsTotal = allGrids.Count,
                grids = grids,
                roomsTotal = allRooms.Count,
                roomsNextOffset = roomOffset + roomLimit < allRooms.Count ? (int?)(roomOffset + roomLimit) : null,
                rooms = roomsPage,
                categories = categories,
                views = new {
                    total = nonTemplateViews.Count,
                    byType = viewCountsByType,
                    items = keyViews
                },
                warningsCount = warningsCount
            };
        }

        private static int ViewPriority(View v) {
            if (v is View3D) return string.Equals(v.Name, "{3D}", StringComparison.OrdinalIgnoreCase) ? 0 : 1;
            if (v.ViewType == ViewType.FloorPlan) return 2;
            if (v.ViewType == ViewType.CeilingPlan) return 3;
            if (v.ViewType == ViewType.Section) return 4;
            if (v.ViewType == ViewType.Elevation) return 5;
            if (v is ViewSheet) return 6;
            return 7;
        }

        /// <summary>
        /// Operation: spatial_query (Level 2 Spatial Queries in mm)
        /// Modes: in_room, near_element, in_box, by_level
        /// </summary>
        internal static object SpatialQuery(UIApplication app, Document doc, Arguments args) {
            string mode = (args.mode ?? "").Trim().ToLowerInvariant();
            if (mode != "in_room" && mode != "near_element" && mode != "in_box" && mode != "by_level") {
                throw new ArgumentException("spatial_query mode must be one of: in_room, near_element, in_box, by_level");
            }

            int limit = args.limit > 0 ? Math.Max(1, Math.Min(500, args.limit)) : 100;
            var categoryIds = ResolveCategoryFilter(doc, args.categories);
            var grids = CollectGrids(doc);
            var levelCache = new Dictionary<long, string>();
            foreach (Level lv in new FilteredElementCollector(doc).OfClass(typeof(Level)).Cast<Level>()) {
                levelCache[IdCompat.Value(lv.Id)] = lv.Name;
            }

            List<Element> matched;
            object queryContext;

            if (mode == "in_room") {
                if (string.IsNullOrWhiteSpace(args.roomId)) throw new ArgumentException("roomId is required for mode=in_room");
                var room = doc.GetElement(IdCompat.Parse(args.roomId.Trim())) as Room;
                if (room == null) throw new ArgumentException("Room not found for roomId: " + args.roomId);
                var bb = room.get_BoundingBox(null);
                if (bb == null) throw new InvalidOperationException("Room has no spatial bounding box (unplaced or not enclosed)");

                // Slight 50mm horizontal tolerance captures bounding walls/doors/windows on perimeter.
                double tol = ToFeet(50.0);
                var outline = MakeSafeOutline(
                    new XYZ(bb.Min.X - tol, bb.Min.Y - tol, bb.Min.Z - tol),
                    new XYZ(bb.Max.X + tol, bb.Max.Y + tol, bb.Max.Z + tol));

                var collector = BuildCollector(doc, categoryIds)
                    .WherePasses(new BoundingBoxIntersectsFilter(outline));

                long roomIdVal = IdCompat.Value(room.Id);
                matched = collector
                    .Where(e => IdCompat.Value(e.Id) != roomIdVal && IsModelElement(e))
                    .ToList();

                string rName = room.get_Parameter(BuiltInParameter.ROOM_NAME)?.AsString();
                if (string.IsNullOrEmpty(rName)) rName = room.Name;
                queryContext = new {
                    mode = mode,
                    roomId = roomIdVal.ToString(),
                    roomNumber = room.Number,
                    roomName = rName,
                    bboxMm = BboxMm(bb)
                };
            } else if (mode == "near_element") {
                if (string.IsNullOrWhiteSpace(args.elementId)) throw new ArgumentException("elementId is required for mode=near_element");
                var anchor = doc.GetElement(IdCompat.Parse(args.elementId.Trim()));
                if (anchor == null) throw new ArgumentException("Element not found for elementId: " + args.elementId);

                double radiusMm = args.radiusMm > 0 ? Math.Min(100000.0, args.radiusMm) : 2000.0;
                double radiusFt = ToFeet(radiusMm);
                var bb = anchor.get_BoundingBox(null);
                XYZ anchorCenter = ElementCenter(anchor, bb);
                if (bb == null && anchorCenter == null) {
                    throw new InvalidOperationException("Source element has no spatial location or bounding box");
                }
                XYZ minPt = bb != null ? bb.Min : anchorCenter;
                XYZ maxPt = bb != null ? bb.Max : anchorCenter;
                var outline = MakeSafeOutline(
                    new XYZ(minPt.X - radiusFt, minPt.Y - radiusFt, minPt.Z - radiusFt),
                    new XYZ(maxPt.X + radiusFt, maxPt.Y + radiusFt, maxPt.Z + radiusFt));

                var collector = BuildCollector(doc, categoryIds)
                    .WherePasses(new BoundingBoxIntersectsFilter(outline));

                long anchorIdVal = IdCompat.Value(anchor.Id);
                matched = collector
                    .Where(e => IdCompat.Value(e.Id) != anchorIdVal && IsModelElement(e))
                    .OrderBy(e => DistanceToAnchor(e, anchorCenter))
                    .ToList();

                queryContext = new {
                    mode = mode,
                    elementId = anchorIdVal.ToString(),
                    radiusMm = Math.Round(radiusMm, 1, MidpointRounding.AwayFromZero),
                    centerMm = anchorCenter != null ? Pt3Mm(anchorCenter) : null
                };
            } else if (mode == "in_box") {
                if (args.minMm == null || args.minMm.Length != 3 || args.maxMm == null || args.maxMm.Length != 3) {
                    throw new ArgumentException("minMm [x,y,z] and maxMm [x,y,z] are required for mode=in_box");
                }
                double x0 = Math.Min(args.minMm[0], args.maxMm[0]);
                double y0 = Math.Min(args.minMm[1], args.maxMm[1]);
                double z0 = Math.Min(args.minMm[2], args.maxMm[2]);
                double x1 = Math.Max(args.minMm[0], args.maxMm[0]);
                double y1 = Math.Max(args.minMm[1], args.maxMm[1]);
                double z1 = Math.Max(args.minMm[2], args.maxMm[2]);

                var outline = MakeSafeOutline(
                    new XYZ(ToFeet(x0), ToFeet(y0), ToFeet(z0)),
                    new XYZ(ToFeet(x1), ToFeet(y1), ToFeet(z1)));

                var collector = BuildCollector(doc, categoryIds)
                    .WherePasses(new BoundingBoxIntersectsFilter(outline));

                matched = collector.Where(IsModelElement).ToList();
                queryContext = new {
                    mode = mode,
                    minMm = new[] { Math.Round(x0, 1), Math.Round(y0, 1), Math.Round(z0, 1) },
                    maxMm = new[] { Math.Round(x1, 1), Math.Round(y1, 1), Math.Round(z1, 1) }
                };
            } else {
                // mode == "by_level"
                Level targetLevel = null;
                if (!string.IsNullOrWhiteSpace(args.levelId)) {
                    targetLevel = doc.GetElement(IdCompat.Parse(args.levelId.Trim())) as Level;
                } else if (!string.IsNullOrWhiteSpace(args.levelName)) {
                    string wanted = args.levelName.Trim();
                    targetLevel = new FilteredElementCollector(doc)
                        .OfClass(typeof(Level))
                        .Cast<Level>()
                        .FirstOrDefault(l => string.Equals(l.Name, wanted, StringComparison.OrdinalIgnoreCase));
                } else {
                    throw new ArgumentException("levelId or levelName is required for mode=by_level");
                }
                if (targetLevel == null) throw new ArgumentException("Target level not found");

                long targetLevelVal = IdCompat.Value(targetLevel.Id);
                var collector = BuildCollector(doc, categoryIds);
                matched = collector
                    .Where(e => IsModelElement(e) && IdCompat.Value(ResolveLevelId(doc, e)) == targetLevelVal)
                    .ToList();

                queryContext = new {
                    mode = mode,
                    levelId = targetLevelVal.ToString(),
                    levelName = targetLevel.Name,
                    elevationMm = ToMm(targetLevel.Elevation)
                };
            }

            int totalMatched = matched.Count;
            var items = matched.Take(limit).Select(e => ToAnalyticalPrimitive(doc, e, grids, levelCache)).ToArray();

            return new {
                units = new { length = "mm", area = "m2" },
                query = queryContext,
                totalMatched = totalMatched,
                returned = items.Length,
                truncated = totalMatched > items.Length,
                elements = items
            };
        }

        private static bool IsModelElement(Element e) {
            if (e == null || e.Category == null) return false;
            return e.Category.CategoryType == CategoryType.Model;
        }

        private static double DistanceToAnchor(Element e, XYZ anchorCenter) {
            if (anchorCenter == null) return 0;
            var bb = e.get_BoundingBox(null);
            var c = ElementCenter(e, bb);
            return c == null ? double.MaxValue : c.DistanceTo(anchorCenter);
        }

        private static Outline MakeSafeOutline(XYZ min, XYZ max) {
            const double eps = 0.01;
            double x0 = min.X, y0 = min.Y, z0 = min.Z;
            double x1 = max.X, y1 = max.Y, z1 = max.Z;
            if (x1 - x0 < eps) { x0 -= eps; x1 += eps; }
            if (y1 - y0 < eps) { y0 -= eps; y1 += eps; }
            if (z1 - z0 < eps) { z0 -= eps; z1 += eps; }
            return new Outline(new XYZ(x0, y0, z0), new XYZ(x1, y1, z1));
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
            return result.Count > 0 ? result : null;
        }

        private static FilteredElementCollector BuildCollector(Document doc, List<ElementId> categoryIds) {
            var collector = new FilteredElementCollector(doc).WhereElementIsNotElementType();
            if (categoryIds != null && categoryIds.Count > 0) {
                collector = collector.WherePasses(new ElementMulticategoryFilter(categoryIds));
            }
            return collector;
        }

        private static object ToAnalyticalPrimitive(Document doc, Element el, List<GridInfo> grids, Dictionary<long, string> levelCache) {
            string id = IdCompat.Value(el.Id).ToString();
            string cat = el.Category != null ? el.Category.Name : null;
            string builtInCategory = el.Category != null ? FormatBuiltInCategory(IdCompat.Value(el.Category.Id)) : null;
            string type = ElementTypeName(doc, el);
            string level = ResolveLevelName(doc, el, levelCache);
            var bb = el.get_BoundingBox(null);
            XYZ center = ElementCenter(el, bb);
            string grid = NearestGrid(center, grids);

            if (el is Wall wall) {
                double[] startMm = null;
                double[] endMm = null;
                double? lengthMm = null;
                var lc = wall.Location as LocationCurve;
                if (lc != null && lc.Curve != null) {
                    XYZ p0 = lc.Curve.GetEndPoint(0);
                    XYZ p1 = lc.Curve.GetEndPoint(1);
                    startMm = Pt2Mm(p0);
                    endMm = Pt2Mm(p1);
                    lengthMm = ToMm(lc.Curve.Length);
                }
                double? heightMm = null;
                var hParam = wall.get_Parameter(BuiltInParameter.WALL_USER_HEIGHT_PARAM);
                if (hParam != null && hParam.HasValue) {
                    heightMm = ToMm(hParam.AsDouble());
                } else if (bb != null) {
                    heightMm = ToMm(bb.Max.Z - bb.Min.Z);
                }
                string[] hostedIds;
                try {
                    hostedIds = wall.FindInserts(true, false, false, false)
                        .Select(i => IdCompat.Value(i).ToString())
                        .ToArray();
                } catch {
                    hostedIds = new string[0];
                }
                return new {
                    id = id,
                    cat = cat,
                    builtInCategory = builtInCategory,
                    type = type,
                    level = level,
                    startMm = startMm,
                    endMm = endMm,
                    lengthMm = lengthMm,
                    heightMm = heightMm,
                    thicknessMm = ToMm(wall.Width),
                    nearestGrid = grid,
                    hostedIds = hostedIds
                };
            }

            if (el is FamilyInstance fi) {
                string hostId = fi.Host != null ? IdCompat.Value(fi.Host.Id).ToString() : null;
                return new {
                    id = id,
                    cat = cat,
                    builtInCategory = builtInCategory,
                    type = type,
                    level = level,
                    ptMm = center != null ? Pt3Mm(center) : null,
                    bboxMm = BboxMm(bb),
                    hostId = hostId,
                    nearestGrid = grid
                };
            }

            return new {
                id = id,
                cat = cat,
                builtInCategory = builtInCategory,
                type = type,
                level = level,
                bboxMm = BboxMm(bb),
                areaM2 = ElementAreaM2(el),
                nearestGrid = grid
            };
        }

        private static string FormatBuiltInCategory(long rawId) {
#if LEGACY_ELEMENTID
            if (rawId >= int.MinValue && rawId <= int.MaxValue && Enum.IsDefined(typeof(BuiltInCategory), (int)rawId))
                return ((BuiltInCategory)(int)rawId).ToString();
            return rawId.ToString();
#else
            return Enum.IsDefined(typeof(BuiltInCategory), rawId)
                ? ((BuiltInCategory)rawId).ToString()
                : rawId.ToString();
#endif
        }
    }
}
