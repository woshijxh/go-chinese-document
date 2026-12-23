package main

import (
	"go/ast"
	"go/parser"
	"go/token"
	"sort"
	"strings"
)

type targetRef struct {
	Pkg  string
	Name string
}

// expandGlobalInterfaces copies methods across package boundaries for
// interface aliases (`type FileInfo = fs.FileInfo`) and embedded interfaces
// (`type File interface { io.Closer; ... }`). Same-package embeds were already
// expanded per package; this pass fills the cross-package gaps.
func expandGlobalInterfaces(entries []Entry) []Entry {
	byKey := make(map[string]Entry, len(entries))
	for _, entry := range entries {
		byKey[entry.Key] = entry
	}

	baseToPaths := map[string][]string{}
	seenPath := map[string]bool{}
	for _, entry := range entries {
		if seenPath[entry.Pkg] {
			continue
		}
		seenPath[entry.Pkg] = true
		base := pathBase(entry.Pkg)
		baseToPaths[base] = append(baseToPaths[base], entry.Pkg)
	}

	direct := map[string]map[string]Entry{}
	for _, entry := range entries {
		if entry.Kind != KindMethod || entry.Recv == "" {
			continue
		}
		key := entryKey(entry.Pkg, "", entry.Recv)
		if direct[key] == nil {
			direct[key] = map[string]Entry{}
		}
		if _, ok := direct[key][entry.Name]; !ok {
			direct[key][entry.Name] = entry
		}
	}

	targets := map[string][]targetRef{}
	typeKeys := map[string]bool{}
	for _, entry := range entries {
		if entry.Kind != KindType || entry.Recv != "" {
			continue
		}
		key := entryKey(entry.Pkg, "", entry.Name)
		typeKeys[key] = true
		refs := typeTargets(entry.Pkg, entry.Name, entry.Sig, baseToPaths, byKey)
		if len(refs) > 0 {
			targets[key] = refs
		}
	}

	memo := map[string]map[string]Entry{}
	var all func(string, map[string]bool) map[string]Entry
	all = func(key string, stack map[string]bool) map[string]Entry {
		if cached, ok := memo[key]; ok {
			return cached
		}
		out := map[string]Entry{}
		for name, method := range direct[key] {
			out[name] = method
		}
		if stack[key] {
			return out
		}
		stack[key] = true
		for _, ref := range targets[key] {
			targetKey := entryKey(ref.Pkg, "", ref.Name)
			for name, method := range all(targetKey, stack) {
				if _, ok := out[name]; !ok {
					out[name] = method
				}
			}
		}
		delete(stack, key)
		memo[key] = out
		return out
	}

	var extra []Entry
	for key := range typeKeys {
		parts := strings.SplitN(key, "|", 3)
		if len(parts) != 3 || parts[2] == "" {
			continue
		}
		pkg, typeName := parts[0], parts[2]
		outerLicense := byKey[key].License
		for name, method := range all(key, map[string]bool{}) {
			methodKey := entryKey(pkg, typeName, name)
			if _, ok := byKey[methodKey]; ok {
				continue
			}
			copied := method
			copied.Key = methodKey
			copied.Pkg = pkg
			copied.Recv = typeName
			copied.Name = name
			if outerLicense != "" {
				copied.License = outerLicense
			}
			extra = append(extra, copied)
			byKey[methodKey] = copied
		}
	}
	return append(entries, extra...)
}

// expandGlobalStructFields promotes direct fields of embedded struct types onto
// the embedding type, breadth-first by depth. Direct fields win; a name first
// reached at a shallower depth wins over deeper ones. Methods are not promoted.
func expandGlobalStructFields(entries []Entry) []Entry {
	byKey := make(map[string]Entry, len(entries))
	direct := map[string]map[string]Entry{}
	methods := map[string]map[string]Entry{}
	embeds := map[string][]TypeRef{}
	sigs := map[string]string{}
	typeKeys := map[string]bool{}
	for _, entry := range entries {
		byKey[entry.Key] = entry
		if entry.Recv == "" {
			if entry.Kind == KindType && entry.Name != "" {
				typeKey := entryKey(entry.Pkg, "", entry.Name)
				typeKeys[typeKey] = true
				sigs[typeKey] = entry.Sig
			}
			continue
		}
		typeKey := entryKey(entry.Pkg, "", entry.Recv)
		switch entry.Kind {
		case KindField:
			if direct[typeKey] == nil {
				direct[typeKey] = map[string]Entry{}
			}
			direct[typeKey][entry.Name] = entry
			if entry.Embedded && entry.VarType != nil {
				embeds[typeKey] = append(embeds[typeKey], *entry.VarType)
			}
		case KindMethod:
			if methods[typeKey] == nil {
				methods[typeKey] = map[string]Entry{}
			}
			methods[typeKey][entry.Name] = entry
		}
	}
	for key := range direct {
		typeKeys[key] = true
	}
	for key := range methods {
		typeKeys[key] = true
	}
	for key := range embeds {
		typeKeys[key] = true
	}
	for typeKey, sig := range sigs {
		parts := strings.SplitN(typeKey, "|", 3)
		if len(parts) != 3 || parts[2] == "" {
			continue
		}
		embeds[typeKey] = append(embeds[typeKey], structEmbeds(parts[0], parts[2], sig)...)
	}
	keys := make([]string, 0, len(typeKeys))
	for key := range typeKeys {
		keys = append(keys, key)
	}
	sort.Strings(keys)

	type queued struct {
		key   string
		depth int
	}
	var extra []Entry
	for _, typeKey := range keys {
		fields := direct[typeKey]
		parts := strings.SplitN(typeKey, "|", 3)
		if len(parts) != 3 || parts[2] == "" {
			continue
		}
		pkg, typeName := parts[0], parts[2]
		outerLicense := byKey[typeKey].License
		known := make(map[string]bool, len(fields)+len(methods[typeKey]))
		for name := range fields {
			known[name] = true
		}
		for name := range methods[typeKey] {
			known[name] = true
		}
		seen := map[string]bool{typeKey: true}
		queue := []queued{{key: typeKey}}
		for len(queue) > 0 {
			item := queue[0]
			queue = queue[1:]
			if item.depth > 16 {
				continue
			}
			for _, ref := range embeds[item.key] {
				targetKey := entryKey(ref.Pkg, "", ref.Name)
				if seen[targetKey] {
					continue
				}
				seen[targetKey] = true
				for _, member := range []map[string]Entry{direct[targetKey], methods[targetKey]} {
					names := make([]string, 0, len(member))
					for name := range member {
						names = append(names, name)
					}
					sort.Strings(names)
					for _, name := range names {
						entry := member[name]
						if known[name] {
							continue
						}
						promoted := entry
						promoted.Key = entryKey(pkg, typeName, name)
						promoted.Pkg = pkg
						promoted.Recv = typeName
						promoted.Embedded = false
						if outerLicense != "" {
							promoted.License = outerLicense
						}
						if _, exists := byKey[promoted.Key]; exists {
							continue
						}
						known[name] = true
						byKey[promoted.Key] = promoted
						extra = append(extra, promoted)
					}
				}
				queue = append(queue, queued{key: targetKey, depth: item.depth + 1})
			}
		}
	}
	return append(entries, extra...)
}

func structEmbeds(pkg, typeName, sig string) []TypeRef {
	ts := parseTypeSpec(sig, typeName)
	if ts == nil || ts.Assign.IsValid() {
		return nil
	}
	st, ok := ts.Type.(*ast.StructType)
	if !ok {
		return nil
	}
	var out []TypeRef
	for _, field := range st.Fields.List {
		if len(field.Names) > 0 {
			continue
		}
		ident, ok := unparenType(field.Type).(*ast.Ident)
		if !ok || ast.IsExported(ident.Name) {
			continue
		}
		out = append(out, TypeRef{Pkg: pkg, Name: ident.Name})
	}
	return out
}

func unparenType(expr ast.Expr) ast.Expr {
	for {
		switch e := expr.(type) {
		case *ast.StarExpr:
			expr = e.X
		case *ast.ParenExpr:
			expr = e.X
		case *ast.IndexExpr:
			expr = e.X
		case *ast.IndexListExpr:
			expr = e.X
		default:
			return expr
		}
	}
}

func typeTargets(pkg, typeName, sig string, baseToPaths map[string][]string, byKey map[string]Entry) []targetRef {
	ts := parseTypeSpec(sig, typeName)
	if ts == nil {
		return nil
	}
	if ts.Assign.IsValid() {
		return resolveTypeExpr(pkg, ts.Type, baseToPaths, byKey)
	}
	it, ok := ts.Type.(*ast.InterfaceType)
	if !ok {
		return nil
	}
	var out []targetRef
	for _, field := range it.Methods.List {
		if len(field.Names) > 0 {
			continue
		}
		out = append(out, resolveTypeExpr(pkg, field.Type, baseToPaths, byKey)...)
	}
	return out
}

func resolveTypeExpr(pkg string, expr ast.Expr, baseToPaths map[string][]string, byKey map[string]Entry) []targetRef {
	switch e := expr.(type) {
	case *ast.Ident:
		return []targetRef{{Pkg: pkg, Name: e.Name}}
	case *ast.SelectorExpr:
		id, ok := e.X.(*ast.Ident)
		if !ok {
			return nil
		}
		path, ok := resolveQualifier(id.Name, e.Sel.Name, baseToPaths, byKey)
		if !ok {
			return nil
		}
		return []targetRef{{Pkg: path, Name: e.Sel.Name}}
	}
	return nil
}

func resolveQualifier(qual, typeName string, baseToPaths map[string][]string, byKey map[string]Entry) (string, bool) {
	paths := baseToPaths[qual]
	var withType []string
	for _, path := range paths {
		if _, ok := byKey[entryKey(path, "", typeName)]; ok {
			withType = append(withType, path)
		}
	}
	if len(withType) == 1 {
		return withType[0], true
	}
	if len(withType) == 0 && len(paths) == 1 {
		return paths[0], true
	}
	return "", false
}

func parseTypeSpec(sig, name string) *ast.TypeSpec {
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, "type.go", "package p\n"+sig, 0)
	if err != nil || len(file.Decls) == 0 {
		return nil
	}
	decl, ok := file.Decls[0].(*ast.GenDecl)
	if !ok {
		return nil
	}
	for _, spec := range decl.Specs {
		ts, ok := spec.(*ast.TypeSpec)
		if ok && ts.Name.Name == name {
			return ts
		}
	}
	return nil
}

func pathBase(path string) string {
	if i := strings.LastIndexByte(path, '/'); i >= 0 {
		return path[i+1:]
	}
	return path
}
