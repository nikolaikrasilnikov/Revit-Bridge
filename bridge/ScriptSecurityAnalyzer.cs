using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;

namespace RevitWorkspace {
    public sealed class SecurityViolation {
        public string Reason { get; set; }
        public string Symbol { get; set; }
        public int Line { get; set; }

        public override string ToString() {
            return string.IsNullOrEmpty(Symbol)
                ? Reason + " (line " + Line + ")"
                : Reason + " [" + Symbol + "] (line " + Line + ")";
        }
    }

    public sealed class SecurityAnalysisResult {
        public bool IsAllowed { get { return Violations.Count == 0; } }
        public List<SecurityViolation> Violations { get; private set; }

        public SecurityAnalysisResult() {
            Violations = new List<SecurityViolation>();
        }
    }

    /// <summary>
    /// Roslyn SemanticModel + Syntax security analyzer for user/agent C# scripts.
    /// Zero Revit dependencies so it can be unit-tested directly against standard .NET assemblies
    /// and executes identically on both net48 (Revit 2021-2024) and net8.0-windows (Revit 2025-2026).
    /// </summary>
    public static class ScriptSecurityAnalyzer {
        private static readonly string[] BannedNamespacePrefixes = {
            "System.IO",
            "System.Net",
            "System.Runtime.InteropServices",
            "System.Reflection.Emit",
            "Microsoft.Win32",
            "System.Security.Cryptography.X509Certificates",
            "System.Management",
            "System.ServiceProcess",
            "System.Web",
            "System.Data.SqlClient",
            "Microsoft.Data.SqlClient",
            "System.Runtime.Loader",
            "System.Runtime.Remoting",
            "System.Runtime.Serialization.Formatters.Binary",
            "System.CodeDom.Compiler"
        };

        // Entire types banned regardless of member accessed.
        private static readonly HashSet<string> BannedTypes = new HashSet<string>(StringComparer.Ordinal) {
            "System.Diagnostics.Process",
            "System.Diagnostics.ProcessStartInfo",
            "System.Diagnostics.ProcessModule",
            "System.Diagnostics.ProcessThread",
            "System.Diagnostics.EventLog",
            "System.Diagnostics.PerformanceCounter",
            "System.AppDomain",
            "System.AppDomainSetup",
            "System.Runtime.CompilerServices.Unsafe"
        };

        // Specific dangerous attributes (also checked syntactically in case namespace isn't imported).
        private static readonly HashSet<string> BannedAttributeSimpleNames = new HashSet<string>(StringComparer.Ordinal) {
            "DllImport",
            "DllImportAttribute",
            "LibraryImport",
            "LibraryImportAttribute",
            "UnmanagedFunctionPointer",
            "UnmanagedFunctionPointerAttribute",
            "UnmanagedCallersOnly",
            "UnmanagedCallersOnlyAttribute",
            "SuppressUnmanagedCodeSecurity",
            "SuppressUnmanagedCodeSecurityAttribute"
        };

        // Specific (ContainingType, MemberName) bans.
        private static readonly Dictionary<string, HashSet<string>> BannedTypeMembers = new Dictionary<string, HashSet<string>>(StringComparer.Ordinal) {
            {
                "System.Reflection.Assembly",
                new HashSet<string>(StringComparer.Ordinal) {
                    "Load", "LoadFile", "LoadFrom", "LoadWithPartialName",
                    "UnsafeLoadFrom", "ReflectionOnlyLoad", "ReflectionOnlyLoadFrom",
                    "CreateInstance"
                }
            },
            {
                "System.Activator",
                new HashSet<string>(StringComparer.Ordinal) {
                    "CreateInstance", "CreateInstanceFrom", "CreateComInstanceFrom", "GetObject"
                }
            },
            {
                "System.Type",
                new HashSet<string>(StringComparer.Ordinal) {
                    "GetType", "InvokeMember", "ReflectionOnlyGetType",
                    "GetTypeFromProgID", "GetTypeFromCLSID"
                }
            },
            {
                "System.Reflection.MethodBase",
                new HashSet<string>(StringComparer.Ordinal) { "Invoke" }
            },
            {
                "System.Reflection.MethodInfo",
                new HashSet<string>(StringComparer.Ordinal) { "Invoke", "CreateDelegate" }
            },
            {
                "System.Reflection.ConstructorInfo",
                new HashSet<string>(StringComparer.Ordinal) { "Invoke" }
            },
            {
                "System.Delegate",
                new HashSet<string>(StringComparer.Ordinal) { "CreateDelegate", "DynamicInvoke" }
            },
            {
                "System.MulticastDelegate",
                new HashSet<string>(StringComparer.Ordinal) { "DynamicInvoke" }
            },
            {
                "System.Environment",
                new HashSet<string>(StringComparer.Ordinal) {
                    "Exit", "FailFast",
                    "GetEnvironmentVariable", "GetEnvironmentVariables",
                    "SetEnvironmentVariable", "ExpandEnvironmentVariables"
                }
            },
            {
                "System.Runtime.Serialization.FormatterServices",
                new HashSet<string>(StringComparer.Ordinal) { "GetUninitializedObject", "GetSafeUninitializedObject" }
            },
            {
                "System.Runtime.CompilerServices.RuntimeHelpers",
                new HashSet<string>(StringComparer.Ordinal) { "GetUninitializedObject" }
            }
        };

        private static readonly SymbolDisplayFormat FullNameFormat = new SymbolDisplayFormat(
            globalNamespaceStyle: SymbolDisplayGlobalNamespaceStyle.Omitted,
            typeQualificationStyle: SymbolDisplayTypeQualificationStyle.NameAndContainingTypesAndNamespaces,
            genericsOptions: SymbolDisplayGenericsOptions.None,
            miscellaneousOptions: SymbolDisplayMiscellaneousOptions.None);

        public static void Enforce(SyntaxTree tree, SemanticModel model) {
            var result = Analyze(tree, model);
            if (!result.IsAllowed) {
                string summary = string.Join("; ", result.Violations.Take(5).Select(v => v.ToString()));
                throw new InvalidOperationException("MCP_SANDBOX_VIOLATION: " + summary);
            }
        }

        public static SecurityAnalysisResult Analyze(SyntaxTree tree, SemanticModel model) {
            if (tree == null) throw new ArgumentNullException(nameof(tree));
            if (model == null) throw new ArgumentNullException(nameof(model));

            var result = new SecurityAnalysisResult();
            var seen = new HashSet<string>(StringComparer.Ordinal);
            var root = tree.GetRoot();

            void AddViolation(string reason, string symbol, Location location) {
                int line = location != null && location.IsInSource
                    ? location.GetLineSpan().StartLinePosition.Line + 1
                    : 0;
                string key = reason + "|" + symbol + "|" + line;
                if (seen.Add(key)) {
                    result.Violations.Add(new SecurityViolation {
                        Reason = reason,
                        Symbol = symbol,
                        Line = line
                    });
                }
            }

            // 1. Token-level checks: unsafe, extern, stackalloc.
            foreach (var token in root.DescendantTokens()) {
                var kind = token.Kind();
                if (kind == SyntaxKind.UnsafeKeyword) {
                    AddViolation("unsafe code is not permitted", "unsafe", token.GetLocation());
                } else if (kind == SyntaxKind.ExternKeyword) {
                    AddViolation("extern declarations are not permitted", "extern", token.GetLocation());
                } else if (kind == SyntaxKind.StackAllocKeyword) {
                    AddViolation("stackalloc is not permitted", "stackalloc", token.GetLocation());
                }
            }

            // 2. Node-level syntactic + semantic checks.
            foreach (var node in root.DescendantNodes()) {
                if (node is FixedStatementSyntax) {
                    AddViolation("fixed pointer statements are not permitted", "fixed", node.GetLocation());
                    continue;
                }
                if (node is PointerTypeSyntax) {
                    AddViolation("pointer types are not permitted", node.ToString(), node.GetLocation());
                    continue;
                }

                if (node is AttributeSyntax attr) {
                    string rawAttr = StripGlobal(attr.Name.ToString());
                    string simple = rawAttr.Contains(".") ? rawAttr.Substring(rawAttr.LastIndexOf('.') + 1) : rawAttr;
                    if (BannedAttributeSimpleNames.Contains(simple)) {
                        AddViolation("banned attribute is not permitted", rawAttr, attr.GetLocation());
                    }
                    InspectSymbolInfo(model.GetSymbolInfo(attr), attr.GetLocation(), AddViolation);
                    InspectTypeInfo(model.GetTypeInfo(attr), attr.GetLocation(), AddViolation);
                    continue;
                }

                if (node is UsingDirectiveSyntax usingDir) {
                    string rawName = StripGlobal(usingDir.Name != null ? usingDir.Name.ToString() : "");
                    CheckSyntacticPath(rawName, usingDir.GetLocation(), AddViolation);
                    if (usingDir.Name != null) {
                        InspectSymbolInfo(model.GetSymbolInfo(usingDir.Name), usingDir.GetLocation(), AddViolation);
                    }
                    continue;
                }

                if (node is QualifiedNameSyntax || node is AliasQualifiedNameSyntax) {
                    string rawPath = StripGlobal(node.ToString());
                    CheckSyntacticPath(rawPath, node.GetLocation(), AddViolation);
                    InspectSymbolInfo(model.GetSymbolInfo(node), node.GetLocation(), AddViolation);
                    continue;
                }

                if (node is InvocationExpressionSyntax inv) {
                    InspectSymbolInfo(model.GetSymbolInfo(inv), inv.GetLocation(), AddViolation);
                    InspectTypeInfo(model.GetTypeInfo(inv), inv.GetLocation(), AddViolation);
                    continue;
                }

                if (node is ObjectCreationExpressionSyntax || node is ImplicitObjectCreationExpressionSyntax) {
                    InspectSymbolInfo(model.GetSymbolInfo(node), node.GetLocation(), AddViolation);
                    InspectTypeInfo(model.GetTypeInfo(node), node.GetLocation(), AddViolation);
                    continue;
                }

                if (node is MemberAccessExpressionSyntax ma) {
                    string rawPath = StripGlobal(ma.ToString());
                    CheckSyntacticPath(rawPath, ma.GetLocation(), AddViolation);
                    InspectSymbolInfo(model.GetSymbolInfo(ma), ma.GetLocation(), AddViolation);
                    InspectTypeInfo(model.GetTypeInfo(ma), ma.GetLocation(), AddViolation);
                    continue;
                }

                if (node is IdentifierNameSyntax || node is GenericNameSyntax) {
                    InspectSymbolInfo(model.GetSymbolInfo(node), node.GetLocation(), AddViolation);
                    InspectTypeInfo(model.GetTypeInfo(node), node.GetLocation(), AddViolation);
                    continue;
                }

                if (node is TypeOfExpressionSyntax typeOfExpr) {
                    InspectTypeInfo(model.GetTypeInfo(typeOfExpr.Type), typeOfExpr.GetLocation(), AddViolation);
                    InspectSymbolInfo(model.GetSymbolInfo(typeOfExpr.Type), typeOfExpr.GetLocation(), AddViolation);
                }
            }

            return result;
        }

        private static string StripGlobal(string name) {
            if (string.IsNullOrEmpty(name)) return "";
            string trimmed = name.Trim();
            if (trimmed.StartsWith("global::", StringComparison.Ordinal)) {
                trimmed = trimmed.Substring("global::".Length);
            }
            return trimmed;
        }

        private static void CheckSyntacticPath(string path, Location location, Action<string, string, Location> report) {
            if (string.IsNullOrEmpty(path)) return;
            foreach (string ns in BannedNamespacePrefixes) {
                if (IsPrefixMatch(path, ns)) {
                    report("banned namespace '" + ns + "' is not permitted", path, location);
                    return;
                }
            }
            foreach (string bannedType in BannedTypes) {
                if (IsPrefixMatch(path, bannedType)) {
                    report("banned type '" + bannedType + "' is not permitted", path, location);
                    return;
                }
            }
        }

        private static bool IsPrefixMatch(string value, string prefix) {
            if (string.Equals(value, prefix, StringComparison.Ordinal)) return true;
            if (value.Length > prefix.Length &&
                value.StartsWith(prefix, StringComparison.Ordinal) &&
                (value[prefix.Length] == '.' || value[prefix.Length] == '<')) {
                return true;
            }
            return false;
        }

        private static void InspectSymbolInfo(SymbolInfo info, Location location, Action<string, string, Location> report) {
            if (info.Symbol != null) {
                InspectSymbol(info.Symbol, location, report, 0);
            }
            foreach (var candidate in info.CandidateSymbols) {
                InspectSymbol(candidate, location, report, 0);
            }
        }

        private static void InspectTypeInfo(TypeInfo info, Location location, Action<string, string, Location> report) {
            if (info.Type != null) {
                InspectType(info.Type, location, report, 0);
            }
            if (info.ConvertedType != null && !SymbolEqualityComparer.Default.Equals(info.ConvertedType, info.Type)) {
                InspectType(info.ConvertedType, location, report, 0);
            }
        }

        private static void InspectSymbol(ISymbol symbol, Location location, Action<string, string, Location> report, int depth) {
            if (symbol == null || depth > 8) return;

            if (symbol is IAliasSymbol alias) {
                InspectSymbol(alias.Target, location, report, depth + 1);
                return;
            }

            if (symbol is INamespaceSymbol ns) {
                string nsName = ns.ToDisplayString(FullNameFormat);
                CheckNamespace(nsName, nsName, location, report);
                return;
            }

            if (symbol is ITypeSymbol typeSymbol) {
                InspectType(typeSymbol, location, report, depth + 1);
                return;
            }

            // Member symbol (method, property, field, event)
            if (symbol is IMethodSymbol method) {
                if (method.ReducedFrom != null) {
                    InspectSymbol(method.ReducedFrom, location, report, depth + 1);
                }
                foreach (var ta in method.TypeArguments) {
                    InspectType(ta, location, report, depth + 1);
                }
                if (method.ReturnType != null) {
                    InspectType(method.ReturnType, location, report, depth + 1);
                }
                // Check containing type and base/overridden hierarchy for banned member invocations.
                CheckMemberHierarchy(method.ContainingType, method.Name, method.IsStatic, location, report);
                if (method.OverriddenMethod != null) {
                    CheckMemberHierarchy(method.OverriddenMethod.ContainingType, method.OverriddenMethod.Name, method.OverriddenMethod.IsStatic, location, report);
                }
            } else if (symbol.ContainingType != null) {
                CheckMemberHierarchy(symbol.ContainingType, symbol.Name, symbol.IsStatic, location, report);
            }

            if (symbol.ContainingType != null) {
                InspectType(symbol.ContainingType, location, report, depth + 1);
            }
        }

        private static void InspectType(ITypeSymbol type, Location location, Action<string, string, Location> report, int depth) {
            if (type == null || depth > 8) return;

            if (type is IArrayTypeSymbol arr) {
                InspectType(arr.ElementType, location, report, depth + 1);
                return;
            }

            if (type is IPointerTypeSymbol ptr) {
                report("pointer types are not permitted", ptr.ToDisplayString(), location);
                InspectType(ptr.PointedAtType, location, report, depth + 1);
                return;
            }

            if (type is ITypeParameterSymbol || type is IErrorTypeSymbol) return;

            string fullName = type.OriginalDefinition.ToDisplayString(FullNameFormat);

            if (type.ContainingNamespace != null && !type.ContainingNamespace.IsGlobalNamespace) {
                string nsName = type.ContainingNamespace.ToDisplayString(FullNameFormat);
                CheckNamespace(nsName, fullName, location, report);
            }

            if (BannedTypes.Contains(fullName)) {
                report("banned type '" + fullName + "' is not permitted", fullName, location);
            }

            if (type is INamedTypeSymbol named) {
                foreach (var ta in named.TypeArguments) {
                    InspectType(ta, location, report, depth + 1);
                }
            }
        }

        private static void CheckNamespace(string nsName, string symbolLabel, Location location, Action<string, string, Location> report) {
            if (string.IsNullOrEmpty(nsName)) return;
            foreach (string banned in BannedNamespacePrefixes) {
                if (IsPrefixMatch(nsName, banned)) {
                    report("banned namespace '" + banned + "' is not permitted", symbolLabel, location);
                    return;
                }
            }
        }

        private static void CheckMemberHierarchy(INamedTypeSymbol containingType, string memberName, bool isStatic, Location location, Action<string, string, Location> report) {
            var current = containingType;
            while (current != null) {
                string typeName = current.OriginalDefinition.ToDisplayString(FullNameFormat);
                HashSet<string> bannedMembers;
                if (BannedTypeMembers.TryGetValue(typeName, out bannedMembers) && bannedMembers.Contains(memberName)) {
                    // Preserve legitimate instance object.GetType() while blocking static System.Type.GetType(...)
                    if (typeName == "System.Type" && memberName == "GetType" && !isStatic) {
                        current = current.BaseType;
                        continue;
                    }
                    report("banned member '" + typeName + "." + memberName + "' is not permitted", typeName + "." + memberName, location);
                    return;
                }
                current = current.BaseType;
            }
        }
    }
}
