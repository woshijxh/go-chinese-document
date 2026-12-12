package main

import (
	"go/ast"
	"go/parser"
	"go/token"
	stdhtml "html"
	"strings"

	xhtml "golang.org/x/net/html"
)

type embedRef struct {
	Pkg  string
	Name string
}

// extractInterfaceMethods pulls the direct methods and embedded interfaces out
// of a type's `interface { ... }` declaration.
func extractInterfaceMethods(pkg, typeName string, pre *xhtml.Node) ([]Entry, []embedRef, error) {
	src := strings.TrimSpace(nodeText(pre))
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, "iface.go", "package p\n"+src, parser.ParseComments)
	if err != nil {
		return nil, nil, err
	}
	if len(file.Decls) == 0 {
		return nil, nil, nil
	}
	decl, ok := file.Decls[0].(*ast.GenDecl)
	if !ok || len(decl.Specs) == 0 {
		return nil, nil, nil
	}
	ts, ok := decl.Specs[0].(*ast.TypeSpec)
	if !ok {
		return nil, nil, nil
	}
	it, ok := ts.Type.(*ast.InterfaceType)
	if !ok {
		return nil, nil, nil
	}

	quals := qualifiersFromNode(pre)
	var entries []Entry
	var embeds []embedRef
	for _, field := range it.Methods.List {
		if len(field.Names) == 0 {
			switch t := field.Type.(type) {
			case *ast.Ident:
				embeds = append(embeds, embedRef{Pkg: pkg, Name: t.Name})
			case *ast.SelectorExpr:
				if id, ok := t.X.(*ast.Ident); ok {
					if path := quals[id.Name]; path != "" {
						embeds = append(embeds, embedRef{Pkg: path, Name: t.Sel.Name})
					}
				}
			}
			continue
		}
		ft, ok := field.Type.(*ast.FuncType)
		if !ok {
			continue
		}
		for _, name := range field.Names {
			sig := "func (" + typeName + ") " + name.Name +
				strings.TrimPrefix(exprString(fset, ft), "func")
			entries = append(entries, Entry{
				Key:     entryKey(pkg, typeName, name.Name),
				Kind:    KindMethod,
				Sig:     sig,
				Doc:     stdhtml.EscapeString(commentText(field.Doc)),
				Pkg:     pkg,
				Recv:    typeName,
				Name:    name.Name,
				URL:     entryURL(pkg, typeName, name.Name),
				Results: typeRefsFromFieldList(pkg, ft.Results, quals),
			})
		}
	}
	return entries, embeds, nil
}

// expandInterfaceEmbeds copies methods of embedded interfaces onto the
// embedding interface. Cycles terminate through the in-progress stack.
func expandInterfaceEmbeds(entries []Entry, embeds map[string][]embedRef) []Entry {
	direct := map[string]map[string]Entry{}
	for _, e := range entries {
		if e.Kind != KindMethod || e.Recv == "" {
			continue
		}
		typeKey := entryKey(e.Pkg, "", e.Recv)
		if direct[typeKey] == nil {
			direct[typeKey] = map[string]Entry{}
		}
		direct[typeKey][e.Name] = e
	}

	var all func(typeKey string, stack map[string]bool) map[string]Entry
	all = func(typeKey string, stack map[string]bool) map[string]Entry {
		out := map[string]Entry{}
		for name, e := range direct[typeKey] {
			out[name] = e
		}
		if stack[typeKey] {
			return out
		}
		stack[typeKey] = true
		for _, ref := range embeds[typeKey] {
			target := entryKey(ref.Pkg, "", ref.Name)
			for name, e := range all(target, stack) {
				if _, ok := out[name]; !ok {
					out[name] = e
				}
			}
		}
		delete(stack, typeKey)
		return out
	}

	seen := map[string]bool{}
	for _, e := range entries {
		seen[e.Key] = true
	}
	var extra []Entry
	for typeKey := range embeds {
		parts := strings.SplitN(typeKey, "|", 3)
		if len(parts) != 3 || parts[2] == "" {
			continue
		}
		pkg, typeName := parts[0], parts[2]
		for name, method := range all(typeKey, map[string]bool{}) {
			key := entryKey(pkg, typeName, name)
			if seen[key] {
				continue
			}
			copied := method
			copied.Key = key
			copied.Recv = typeName
			copied.Name = name
			extra = append(extra, copied)
			seen[key] = true
		}
	}
	return append(entries, extra...)
}
