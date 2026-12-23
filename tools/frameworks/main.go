// Extract the exported API of a Go module so it can be translated into the
// offline hover data. This tool only parses source; it never builds or runs it.
package main

import (
	"bytes"
	"encoding/json"
	"flag"
	"fmt"
	"go/ast"
	"go/parser"
	"go/printer"
	"go/token"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
)

type TypeRef struct {
	Pkg  string `json:"pkg"`
	Name string `json:"name"`
	Ptr  bool   `json:"ptr"`
}

type Entry struct {
	Key       string    `json:"key"`
	Kind      string    `json:"kind"`
	Recv      string    `json:"recv,omitempty"`
	Name      string    `json:"name,omitempty"`
	Sig       string    `json:"sig"`
	Doc       string    `json:"doc"`
	Results   []TypeRef `json:"results,omitempty"`
	VarType   *TypeRef  `json:"var_type,omitempty"`
	Container string    `json:"container,omitempty"`
	Embedded  bool      `json:"embedded,omitempty"`
	URL       string    `json:"url"`
}

type PackageData struct {
	Module   string `json:"module"`
	Version  string `json:"version"`
	License  string `json:"license"`
	Source   string `json:"source"`
	Packages []Pkg  `json:"packages"`
}

type Pkg struct {
	Pkg        string  `json:"pkg"`
	Name       string  `json:"name"`
	PackageDoc string  `json:"package_doc"`
	Entries    []Entry `json:"entries"`
}

var builtinTypes = map[string]bool{
	"bool": true, "byte": true, "comparable": true, "complex64": true,
	"complex128": true, "error": true, "float32": true, "float64": true,
	"int": true, "int8": true, "int16": true, "int32": true, "int64": true,
	"rune": true, "string": true, "uint": true, "uint8": true, "uint16": true,
	"uint32": true, "uint64": true, "uintptr": true, "any": true,
}

func main() {
	root := flag.String("root", "", "framework source root")
	module := flag.String("module", "", "Go module path")
	version := flag.String("version", "", "pinned version")
	license := flag.String("license", "MIT", "source license")
	repo := flag.String("repo", "", "source repository URL")
	exclude := flag.String("exclude", "", "comma-separated package directories to skip, relative to -root")
	out := flag.String("out", "", "JSON output")
	flag.Parse()
	if *root == "" || *module == "" || *out == "" {
		fmt.Fprintln(os.Stderr, "usage: frameworks -root DIR -module PATH -version V -repo URL [-exclude DIRS] -out FILE")
		os.Exit(2)
	}
	excludes := splitExcludes(*exclude)

	data := PackageData{Module: *module, Version: *version, License: *license, Source: *repo}
	var err error
	data.Packages, err = collectPackages(*root, *module, excludes)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	sort.Slice(data.Packages, func(i, j int) bool { return data.Packages[i].Pkg < data.Packages[j].Pkg })
	raw, err := json.MarshalIndent(data, "", "  ")
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	if err := os.MkdirAll(filepath.Dir(*out), 0o755); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	if err := os.WriteFile(*out, append(raw, '\n'), 0o644); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	total := 0
	for _, p := range data.Packages {
		total += len(p.Entries)
	}
	fmt.Printf("packages=%d entries=%d bytes=%d\n", len(data.Packages), total, len(raw))
}

func collectPackages(root, module string, excludes []string) ([]Pkg, error) {
	var packages []Pkg
	err := filepath.WalkDir(root, func(path string, d os.DirEntry, err error) error {
		if err != nil || !d.IsDir() {
			return err
		}
		rel, _ := filepath.Rel(root, path)
		rel = filepath.ToSlash(rel)
		if skipDir(rel) || skippedBy(rel, excludes) {
			return filepath.SkipDir
		}
		if rel != "." {
			if info, statErr := os.Stat(filepath.Join(path, "go.mod")); statErr == nil && !info.IsDir() {
				return filepath.SkipDir
			}
		}
		if rel == "." {
			rel = ""
		}
		pkg := module
		if rel != "" {
			pkg += "/" + rel
		}
		entries, doc, name, err := parsePackage(path, pkg)
		if err != nil {
			return err
		}
		if name == "" || (len(entries) == 0 && doc == "") {
			return nil
		}
		if doc == "" {
			doc = "Package " + filepath.Base(path) + "."
		}
		packages = append(packages, Pkg{Pkg: pkg, Name: name, PackageDoc: doc, Entries: entries})
		return nil
	})
	if err != nil {
		return nil, err
	}
	return packages, nil
}

func splitExcludes(value string) []string {
	var out []string
	for _, item := range strings.Split(value, ",") {
		item = strings.Trim(strings.TrimSpace(item), "/")
		if item != "" {
			out = append(out, item)
		}
	}
	return out
}

func skippedBy(rel string, excludes []string) bool {
	rel = filepath.ToSlash(rel)
	for _, exclude := range excludes {
		if rel == exclude || strings.HasPrefix(rel, exclude+"/") {
			return true
		}
	}
	return false
}

func skipDir(rel string) bool {
	if rel == "." {
		return false
	}
	base := filepath.Base(rel)
	if base == "internal" || base == "testdata" || base == "vendor" || base == ".git" {
		return true
	}
	return strings.HasPrefix(rel, "examples") || strings.HasPrefix(rel, "example/") ||
		strings.HasPrefix(rel, "benchmarks") || rel == "utils/tests"
}

func parsePackage(dir, pkg string) ([]Entry, string, string, error) {
	files, err := os.ReadDir(dir)
	if err != nil {
		return nil, "", "", err
	}
	var entries []Entry
	var packageDoc string
	var pkgName string
	for _, file := range files {
		name := file.Name()
		if file.IsDir() || !strings.HasSuffix(name, ".go") || strings.HasSuffix(name, "_test.go") {
			continue
		}
		path := filepath.Join(dir, name)
		fset := token.NewFileSet()
		fileAst, err := parser.ParseFile(fset, path, nil, parser.ParseComments)
		if err != nil {
			continue
		}
		if fileAst.Name.Name == "main" {
			return nil, "", "", nil
		}
		if pkgName == "" {
			pkgName = fileAst.Name.Name
		}
		if packageDoc == "" && fileAst.Doc != nil {
			packageDoc = strings.TrimSpace(fileAst.Doc.Text())
		}
		imports := importAliases(fileAst)
		for _, decl := range fileAst.Decls {
			switch d := decl.(type) {
			case *ast.FuncDecl:
				if e, ok := funcEntry(pkg, fset, imports, d); ok {
					entries = append(entries, e)
				}
			case *ast.GenDecl:
				entries = append(entries, genEntries(pkg, fset, imports, d)...)
			}
		}
	}
	sort.Slice(entries, func(i, j int) bool { return entries[i].Key < entries[j].Key })
	return entries, packageDoc, pkgName, nil
}

func funcEntry(pkg string, fset *token.FileSet, imports map[string]string, fn *ast.FuncDecl) (Entry, bool) {
	if !ast.IsExported(fn.Name.Name) {
		return Entry{}, false
	}
	kind := "func"
	recv := ""
	sig := "func " + fn.Name.Name
	if fn.Recv != nil && len(fn.Recv.List) > 0 {
		kind = "method"
		recv = receiverName(fn.Recv.List[0].Type)
		sig = "func (" + exprString(fset, fn.Recv.List[0].Type) + ") " + fn.Name.Name
	}
	sig += strings.TrimPrefix(exprString(fset, fn.Type), "func")
	e := Entry{
		Key:     key(pkg, recv, fn.Name.Name),
		Kind:    kind,
		Recv:    recv,
		Name:    fn.Name.Name,
		Sig:     sig,
		Doc:     docText(fn.Doc),
		Results: fieldListRefs(pkg, imports, fn.Type.Results),
		URL:     entryURL(pkg, recv, fn.Name.Name),
	}
	return e, true
}

func genEntries(pkg string, fset *token.FileSet, imports map[string]string, d *ast.GenDecl) []Entry {
	var out []Entry
	for _, spec := range d.Specs {
		switch s := spec.(type) {
		case *ast.TypeSpec:
			if !ast.IsExported(s.Name.Name) {
				continue
			}
			doc := docText(s.Doc)
			if doc == "" {
				doc = docText(d.Doc)
			}
			sig := "type " + s.Name.Name
			if s.Assign.IsValid() {
				sig += " = "
			} else {
				sig += " "
			}
			sig += exprString(fset, s.Type)
			out = append(out, Entry{
				Key:  key(pkg, "", s.Name.Name),
				Kind: "type", Name: s.Name.Name, Sig: sig, Doc: doc,
				URL: entryURL(pkg, "", s.Name.Name),
			})
			switch t := s.Type.(type) {
			case *ast.StructType:
				for _, field := range t.Fields.List {
					if len(field.Names) == 0 {
						name := embeddedName(field.Type)
						if name == "" || !ast.IsExported(name) {
							continue
						}
						ref, container := typeRefFor(pkg, imports, field.Type)
						out = append(out, Entry{
							Key: key(pkg, s.Name.Name, name), Kind: "field",
							Recv: s.Name.Name, Name: name,
							Sig:       exprString(fset, field.Type),
							Doc:       firstDoc(field.Doc, field.Comment),
							VarType:   ref,
							Container: container,
							Embedded:  true,
							URL:       entryURL(pkg, s.Name.Name, name),
						})
						continue
					}
					var names []string
					for _, n := range field.Names {
						if ast.IsExported(n.Name) {
							names = append(names, n.Name)
						}
					}
					if len(names) == 0 {
						continue
					}
					sig := strings.Join(names, ", ") + " " + exprString(fset, field.Type)
					ref, container := typeRefFor(pkg, imports, field.Type)
					for _, name := range names {
						out = append(out, Entry{
							Key: key(pkg, s.Name.Name, name), Kind: "field",
							Recv: s.Name.Name, Name: name, Sig: sig,
							Doc:     firstDoc(field.Doc, field.Comment),
							VarType: ref, Container: container,
							URL: entryURL(pkg, s.Name.Name, name),
						})
					}
				}
			case *ast.InterfaceType:
				for _, field := range t.Methods.List {
					if len(field.Names) == 0 {
						continue
					}
					ft, ok := field.Type.(*ast.FuncType)
					if !ok {
						continue
					}
					for _, n := range field.Names {
						if !ast.IsExported(n.Name) {
							continue
						}
						sig := "func (" + s.Name.Name + ") " + n.Name + strings.TrimPrefix(exprString(fset, ft), "func")
						out = append(out, Entry{
							Key: key(pkg, s.Name.Name, n.Name), Kind: "method",
							Recv: s.Name.Name, Name: n.Name, Sig: sig,
							Doc:     firstDoc(field.Doc, field.Comment),
							Results: fieldListRefs(pkg, imports, ft.Results),
							URL:     entryURL(pkg, s.Name.Name, n.Name),
						})
					}
				}
			}
		case *ast.ValueSpec:
			kind := "var"
			if d.Tok == token.CONST {
				kind = "const"
			}
			doc := firstDoc(s.Doc, s.Comment)
			if doc == "" {
				doc = docText(d.Doc)
			}
			ref, container := valueTypeRef(pkg, imports, s)
			for _, n := range s.Names {
				if !ast.IsExported(n.Name) {
					continue
				}
				sig := valueSig(fset, d.Tok, n.Name, s)
				out = append(out, Entry{
					Key: key(pkg, "", n.Name), Kind: kind, Name: n.Name,
					Sig: sig, Doc: doc, VarType: ref, Container: container,
					URL: entryURL(pkg, "", n.Name),
				})
			}
		}
	}
	return out
}

func valueSig(fset *token.FileSet, tok token.Token, name string, s *ast.ValueSpec) string {
	kw := "var"
	if tok == token.CONST {
		kw = "const"
	}
	sig := kw + " " + name
	if s.Type != nil {
		sig += " " + exprString(fset, s.Type)
	}
	if len(s.Values) > 0 {
		sig += " = " + exprString(fset, s.Values[0])
	}
	return sig
}

func valueTypeRef(pkg string, imports map[string]string, s *ast.ValueSpec) (*TypeRef, string) {
	if s.Type != nil {
		return typeRefFor(pkg, imports, s.Type)
	}
	if len(s.Values) != 1 {
		return nil, ""
	}
	switch v := s.Values[0].(type) {
	case *ast.UnaryExpr:
		if v.Op == token.AND {
			ref, container := typeRefFor(pkg, imports, v.X)
			if ref != nil {
				ref.Ptr = true
			}
			return ref, container
		}
	case *ast.CompositeLit:
		return typeRefFor(pkg, imports, v.Type)
	case *ast.CallExpr:
		if id, ok := v.Fun.(*ast.Ident); ok && id.Name == "new" && len(v.Args) == 1 {
			return typeRefFor(pkg, imports, v.Args[0])
		}
	}
	return nil, ""
}

func fieldListRefs(pkg string, imports map[string]string, fields *ast.FieldList) []TypeRef {
	if fields == nil {
		return nil
	}
	var out []TypeRef
	for _, field := range fields.List {
		ref, _ := typeRefFor(pkg, imports, field.Type)
		n := len(field.Names)
		if n == 0 {
			n = 1
		}
		for i := 0; i < n; i++ {
			if ref != nil {
				out = append(out, *ref)
			} else {
				out = append(out, TypeRef{})
			}
		}
	}
	return out
}

func typeRefFor(pkg string, imports map[string]string, expr ast.Expr) (*TypeRef, string) {
	switch e := expr.(type) {
	case *ast.ParenExpr:
		return typeRefFor(pkg, imports, e.X)
	case *ast.StarExpr:
		ref, container := typeRefFor(pkg, imports, e.X)
		if ref != nil {
			ref.Ptr = true
		}
		return ref, container
	case *ast.Ident:
		if builtinTypes[e.Name] {
			return &TypeRef{Pkg: "builtin", Name: e.Name}, ""
		}
		return &TypeRef{Pkg: pkg, Name: e.Name}, ""
	case *ast.SelectorExpr:
		id, ok := e.X.(*ast.Ident)
		if !ok {
			return nil, ""
		}
		path := imports[id.Name]
		if path == "" {
			return nil, ""
		}
		return &TypeRef{Pkg: path, Name: e.Sel.Name}, ""
	case *ast.IndexExpr:
		return typeRefFor(pkg, imports, e.X)
	case *ast.IndexListExpr:
		return typeRefFor(pkg, imports, e.X)
	case *ast.ArrayType:
		ref, _ := typeRefFor(pkg, imports, e.Elt)
		if e.Len == nil {
			return ref, "slice"
		}
		return ref, "array"
	case *ast.MapType:
		ref, _ := typeRefFor(pkg, imports, e.Value)
		return ref, "map"
	}
	return nil, ""
}

func importAliases(f *ast.File) map[string]string {
	out := map[string]string{}
	for _, imp := range f.Imports {
		path, err := strconv.Unquote(imp.Path.Value)
		if err != nil {
			continue
		}
		name := path[strings.LastIndex(path, "/")+1:]
		if imp.Name != nil {
			name = imp.Name.Name
		}
		if name == "_" || name == "." {
			continue
		}
		out[name] = path
	}
	return out
}

func receiverName(expr ast.Expr) string {
	switch e := expr.(type) {
	case *ast.StarExpr:
		return receiverName(e.X)
	case *ast.Ident:
		return e.Name
	case *ast.IndexExpr:
		return receiverName(e.X)
	case *ast.IndexListExpr:
		return receiverName(e.X)
	}
	return ""
}

func embeddedName(expr ast.Expr) string {
	switch e := expr.(type) {
	case *ast.StarExpr:
		return embeddedName(e.X)
	case *ast.Ident:
		return e.Name
	case *ast.SelectorExpr:
		return e.Sel.Name
	case *ast.IndexExpr:
		return embeddedName(e.X)
	case *ast.IndexListExpr:
		return embeddedName(e.X)
	}
	return ""
}

func exprString(fset *token.FileSet, expr ast.Expr) string {
	var buf bytes.Buffer
	if err := printer.Fprint(&buf, fset, expr); err != nil {
		return ""
	}
	return buf.String()
}

func docText(cg *ast.CommentGroup) string {
	if cg == nil {
		return ""
	}
	return strings.TrimSpace(cg.Text())
}

func firstDoc(a, b *ast.CommentGroup) string {
	if text := docText(a); text != "" {
		return text
	}
	return docText(b)
}

func key(pkg, recv, name string) string {
	return fmt.Sprintf("%s|%s|%s", pkg, recv, name)
}

func entryURL(pkg, recv, name string) string {
	if name == "" {
		return "https://pkg.go.dev/" + pkg
	}
	if recv != "" {
		name = recv + "." + name
	}
	return "https://pkg.go.dev/" + pkg + "#" + name
}
