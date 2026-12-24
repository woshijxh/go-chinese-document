package main

import (
	"bytes"
	"fmt"
	"go/ast"
	"go/parser"
	"go/printer"
	"go/token"
	stdhtml "html"
	"sort"
	"strings"

	xhtml "golang.org/x/net/html"
)

type Kind string

const (
	KindFunc    Kind = "func"
	KindMethod  Kind = "method"
	KindType    Kind = "type"
	KindConst   Kind = "const"
	KindVar     Kind = "var"
	KindBuiltin Kind = "builtin"
	KindPackage Kind = "package"
	KindField   Kind = "field"
)

// Container marks a field whose declared type is a slice, array or map. Its
// VarType is the element (slice/array) or value (map) type.
type Container string

const (
	ContainerNone  Container = ""
	ContainerSlice Container = "slice"
	ContainerArray Container = "array"
	ContainerMap   Container = "map"
)

type TypeRef struct {
	Pkg  string `json:"pkg"`
	Name string `json:"name"`
	Ptr  bool   `json:"ptr"`
}

type Entry struct {
	Key            string
	Kind           Kind
	Sig            string
	Doc            string
	Examples       []string
	Pkg            string
	Recv           string
	Name           string
	URL            string
	Results        []TypeRef
	VarType        *TypeRef
	Container      Container
	ContainerDepth int
	Embedded       bool
	License        string
}

var builtinAllow = map[string]bool{
	"bool": true, "byte": true, "comparable": true, "complex64": true,
	"complex128": true, "error": true, "float32": true, "float64": true,
	"int": true, "int8": true, "int16": true, "int32": true, "int64": true,
	"rune": true, "string": true, "uint": true, "uint8": true, "uint16": true,
	"uint32": true, "uint64": true, "uintptr": true, "any": true,
	"append": true, "cap": true, "clear": true, "close": true, "complex": true,
	"copy": true, "delete": true, "imag": true, "len": true, "make": true,
	"max": true, "min": true, "new": true, "panic": true, "print": true,
	"println": true, "real": true, "recover": true,
	"true": true, "false": true, "iota": true, "nil": true,
}

var builtinTypes = map[string]bool{
	"bool": true, "byte": true, "comparable": true, "complex64": true,
	"complex128": true, "error": true, "float32": true, "float64": true,
	"int": true, "int8": true, "int16": true, "int32": true, "int64": true,
	"rune": true, "string": true, "uint": true, "uint8": true, "uint16": true,
	"uint32": true, "uint64": true, "uintptr": true, "any": true,
}

type heading struct {
	node *xhtml.Node
	id   string
	text string
}

type parseState struct {
	embeds map[string][]embedRef
}

// ParsePackage extracts the documented symbols of one package page.
func ParsePackage(pkg string, data []byte) ([]Entry, error) {
	root, err := xhtml.Parse(bytes.NewReader(data))
	if err != nil {
		return nil, err
	}
	var headings []heading
	collectHeadings(root, &headings)

	st := &parseState{embeds: map[string][]embedRef{}}
	var entries []Entry
	for i, h := range headings {
		switch {
		case h.id == "pkg-constants":
			entries = append(entries, parseValueSection(pkg, h, headings, i, KindConst)...)
		case h.id == "pkg-variables":
			entries = append(entries, parseValueSection(pkg, h, headings, i, KindVar)...)
		case strings.HasPrefix(h.text, "type "):
			if es, ok := parseType(pkg, h, headings, i, st); ok {
				entries = append(entries, es...)
			}
		case strings.HasPrefix(h.text, "func "):
			if e, ok := parseFunc(pkg, h, headings, i); ok {
				entries = append(entries, e)
			}
		}
	}

	if pkg != "builtin" {
		if entry, ok := parsePackageOverview(pkg, root); ok {
			entries = append(entries, entry)
		}
	}

	resolveVarCalls(entries)
	entries = expandInterfaceEmbeds(entries, st.embeds)

	if pkg == "builtin" {
		kept := entries[:0]
		for _, e := range entries {
			if builtinAllow[e.Name] || (e.Recv != "" && builtinAllow[e.Recv]) {
				kept = append(kept, e)
			}
		}
		entries = kept
	}

	sort.Slice(entries, func(i, j int) bool { return entries[i].Key < entries[j].Key })
	return entries, nil
}

func parsePackageOverview(pkg string, root *xhtml.Node) (Entry, bool) {
	overview := findElementByID(root, "pkg-overview")
	if overview == nil {
		return Entry{}, false
	}
	expanded := findElementByClass(overview, "expanded")
	if expanded == nil {
		return Entry{}, false
	}
	var nodes []*xhtml.Node
	for c := expanded.FirstChild; c != nil; c = c.NextSibling {
		if c.Type == xhtml.ElementNode && hasClass(c, "toggleButton") {
			continue
		}
		nodes = append(nodes, c)
	}
	var text strings.Builder
	for _, n := range nodes {
		text.WriteString(nodeText(n))
	}
	if strings.TrimSpace(text.String()) == "" {
		return Entry{}, false
	}
	return Entry{
		Key:      entryKey(pkg, "", ""),
		Kind:     KindPackage,
		Doc:      serializeNodes(nodes, nil),
		Examples: examplesIn(nodes),
		Pkg:      pkg,
		URL:      entryURL(pkg, "", ""),
	}, true
}

func collectHeadings(n *xhtml.Node, out *[]heading) {
	if n.Type == xhtml.ElementNode && (n.Data == "h2" || n.Data == "h3") {
		id := attr(n, "id")
		if id != "" && symbolHeading(id) {
			*out = append(*out, heading{node: n, id: id, text: strings.TrimSpace(nodeText(n))})
		}
	}
	for c := n.FirstChild; c != nil; c = c.NextSibling {
		collectHeadings(c, out)
	}
}

func symbolHeading(id string) bool {
	switch {
	case id == "pkg-constants" || id == "pkg-variables":
		return true
	case strings.HasPrefix(id, "pkg-"), strings.HasPrefix(id, "hdr-"):
		return false
	default:
		return true
	}
}

func parseFunc(pkg string, h heading, headings []heading, i int) (Entry, bool) {
	pre := nextPre(h.node)
	if pre == nil {
		return Entry{}, false
	}
	sig := strings.TrimSpace(nodeText(pre))
	if !strings.HasPrefix(sig, "func ") {
		return Entry{}, false
	}
	kind := KindFunc
	if strings.HasPrefix(sig, "func (") {
		kind = KindMethod
	}
	recv, name := "", h.id
	if dot := strings.IndexByte(h.id, '.'); dot >= 0 {
		recv, name = h.id[:dot], h.id[dot+1:]
		kind = KindMethod
	}
	region := docRegion(pre, nextHeadingNode(headings, i))
	doc := docBetween(pre, nextHeadingNode(headings, i))
	examples := examplesIn(region)
	if pkg == "builtin" {
		kind = KindBuiltin
	}
	return Entry{
		Key:      entryKey(pkg, recv, name),
		Kind:     kind,
		Sig:      sig,
		Doc:      doc,
		Examples: examples,
		Pkg:      pkg,
		Recv:     recv,
		Name:     name,
		URL:      entryURL(pkg, recv, name),
		Results:  typeRefsFromResults(pkg, pre),
	}, true
}

func parseType(pkg string, h heading, headings []heading, i int, st *parseState) ([]Entry, bool) {
	name := h.id
	end := nextHeadingNode(headings, i)
	region := siblingsBetween(h.node, end)
	pre, sig := findTypePre(region, name)
	if pre == nil {
		return nil, false
	}

	skip := []*xhtml.Node{pre}
	var nested []Entry
	var previous = pre
	for _, node := range region {
		if node == pre || node.Type != xhtml.ElementNode || node.Data != "pre" {
			continue
		}
		text := strings.TrimSpace(nodeText(node))
		var kind Kind
		switch {
		case strings.HasPrefix(text, "const"):
			kind = KindConst
		case strings.HasPrefix(text, "var"):
			kind = KindVar
		default:
			continue
		}
		groupNodes := siblingsBetween(previous, node)
		nested = append(nested, parseValuePre(pkg, kind, node, serializeNodes(groupNodes, nil))...)
		skip = append(skip, node)
		skip = append(skip, groupNodes...)
		previous = node
	}

	doc := serializeNodesSkipping(region, skip)
	examples := examplesIn(region)
	kind := KindType
	if pkg == "builtin" {
		kind = KindBuiltin
	}
	out := []Entry{{
		Key:      entryKey(pkg, "", name),
		Kind:     kind,
		Sig:      sig,
		Doc:      doc,
		Examples: examples,
		Pkg:      pkg,
		Name:     name,
		URL:      entryURL(pkg, "", name),
	}}
	out = append(out, nested...)
	out = append(out, extractStructFields(pkg, name, sig, qualifiersFromNode(pre))...)
	methods, embeds, err := extractInterfaceMethods(pkg, name, pre)
	if err == nil {
		out = append(out, methods...)
		if len(embeds) > 0 {
			st.embeds[entryKey(pkg, "", name)] = embeds
		}
	}
	return out, true
}

func extractStructFields(pkg, typeName, sig string, quals map[string]string) []Entry {
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, "type.go", "package p\n"+sig, parser.ParseComments)
	if err != nil || len(file.Decls) == 0 {
		return nil
	}
	decl, ok := file.Decls[0].(*ast.GenDecl)
	if !ok {
		return nil
	}
	var ts *ast.TypeSpec
	for _, spec := range decl.Specs {
		if candidate, ok := spec.(*ast.TypeSpec); ok && candidate.Name.Name == typeName {
			ts = candidate
			break
		}
	}
	if ts == nil {
		return nil
	}
	st, ok := ts.Type.(*ast.StructType)
	if !ok {
		return nil
	}

	var out []Entry
	for _, field := range st.Fields.List {
		typeText := strings.TrimSpace(exprString(fset, field.Type))
		doc := commentHTML(field.Doc)
		if doc == "" {
			doc = commentHTML(field.Comment)
		}
		if len(field.Names) == 0 {
			name := embeddedFieldName(field.Type)
			if name == "" || !ast.IsExported(name) {
				continue
			}
			entry := fieldEntry(pkg, typeName, name, typeText, doc, typeRefFromExpr(pkg, field.Type, quals), ContainerNone, 0)
			entry.Embedded = true
			out = append(out, entry)
			continue
		}
		var names []string
		for _, name := range field.Names {
			if ast.IsExported(name.Name) {
				names = append(names, name.Name)
			}
		}
		if len(names) == 0 {
			continue
		}
		fieldSig := strings.Join(names, ", ") + " " + typeText
		varType, container, depth := fieldType(pkg, field.Type, quals)
		for _, name := range names {
			out = append(out, fieldEntry(pkg, typeName, name, fieldSig, doc, varType, container, depth))
		}
	}
	return out
}

func fieldEntry(pkg, recv, name, sig, doc string, varType *TypeRef, container Container, depth int) Entry {
	return Entry{
		Key:            entryKey(pkg, recv, name),
		Kind:           KindField,
		Sig:            sig,
		Doc:            doc,
		Pkg:            pkg,
		Recv:           recv,
		Name:           name,
		URL:            entryURL(pkg, recv, name),
		VarType:        varType,
		Container:      container,
		ContainerDepth: depth,
	}
}

// fieldType separates a field's element/value type from its container layers.
// ContainerDepth counts slice, array and map layers around the element/value
// type, including nested containers such as [][]T and map[K][]T.
func fieldType(pkg string, expr ast.Expr, quals map[string]string) (*TypeRef, Container, int) {
	switch e := expr.(type) {
	case *ast.ParenExpr:
		return fieldType(pkg, e.X, quals)
	case *ast.StarExpr:
		ref, container, depth := fieldType(pkg, e.X, quals)
		if depth == 0 && ref != nil {
			ref.Ptr = true
		}
		return ref, container, depth
	case *ast.ArrayType:
		ref, _, depth := fieldType(pkg, e.Elt, quals)
		if e.Len == nil {
			return ref, ContainerSlice, depth + 1
		}
		return ref, ContainerArray, depth + 1
	case *ast.MapType:
		ref, _, depth := fieldType(pkg, e.Value, quals)
		return ref, ContainerMap, depth + 1
	default:
		return typeRefFromExpr(pkg, expr, quals), ContainerNone, 0
	}
}

func embeddedFieldName(expr ast.Expr) string {
	switch e := expr.(type) {
	case *ast.Ident:
		return e.Name
	case *ast.StarExpr:
		return embeddedFieldName(e.X)
	case *ast.SelectorExpr:
		return e.Sel.Name
	case *ast.IndexExpr:
		return embeddedFieldName(e.X)
	case *ast.IndexListExpr:
		return embeddedFieldName(e.X)
	}
	return ""
}

// commentHTML turns a field's doc comment into paragraph HTML, preserving
// blank-line paragraph breaks. It escapes HTML so comment text is rendered as
// text, never as markup.
func commentHTML(cg *ast.CommentGroup) string {
	if cg == nil {
		return ""
	}
	text := strings.TrimSpace(strings.ReplaceAll(cg.Text(), "\r\n", "\n"))
	if text == "" {
		return ""
	}
	var b strings.Builder
	for _, paragraph := range strings.Split(text, "\n\n") {
		paragraph = strings.Join(strings.Fields(paragraph), " ")
		if paragraph == "" {
			continue
		}
		b.WriteString("<p>")
		b.WriteString(stdhtml.EscapeString(paragraph))
		b.WriteString("</p>")
	}
	return b.String()
}

func parseValueSection(pkg string, h heading, headings []heading, i int, kind Kind) []Entry {
	end := nextHeadingNode(headings, i)
	region := siblingsBetween(h.node, end)
	var out []Entry
	var previous *xhtml.Node = h.node
	for _, node := range region {
		if node.Type != xhtml.ElementNode || node.Data != "pre" {
			continue
		}
		groupDoc := serializeNodes(siblingsBetween(previous, node), nil)
		out = append(out, parseValuePre(pkg, kind, node, groupDoc)...)
		previous = node
	}
	return out
}

func parseValuePre(pkg string, kind Kind, pre *xhtml.Node, groupDoc string) []Entry {
	text := strings.TrimSpace(nodeText(pre))
	if text == "" {
		return nil
	}
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, "values.go", "package p\n"+text, parser.ParseComments)
	if err != nil || len(file.Decls) == 0 {
		return nil
	}
	decl, ok := file.Decls[0].(*ast.GenDecl)
	if !ok || (decl.Tok != token.CONST && decl.Tok != token.VAR) {
		return nil
	}
	spans := spanIDs(pre)
	quals := qualifiersFromNode(pre)
	var out []Entry
	for _, spec := range decl.Specs {
		vs, ok := spec.(*ast.ValueSpec)
		if !ok {
			continue
		}
		for _, ident := range vs.Names {
			if _, ok := spans[ident.Name]; !ok {
				continue
			}
			if pkg == "builtin" && !builtinAllow[ident.Name] {
				continue
			}
			doc := specDoc(kind, vs)
			if doc == "" {
				doc = groupDoc
			}
			entry := Entry{
				Key:  entryKey(pkg, "", ident.Name),
				Kind: kind,
				Sig:  valueSig(decl.Tok, ident.Name, vs, fset),
				Doc:  doc,
				Pkg:  pkg,
				Name: ident.Name,
				URL:  entryURL(pkg, "", ident.Name),
			}
			if pkg == "builtin" {
				entry.Kind = KindBuiltin
			}
			if kind == KindVar {
				entry.VarType = varTypeFromSpec(pkg, vs, quals)
			}
			out = append(out, entry)
		}
	}
	return out
}

func resolveVarCalls(entries []Entry) {
	results := map[string][]TypeRef{}
	for _, entry := range entries {
		if strings.HasPrefix(entry.Sig, "func ") {
			results[entry.Name] = entry.Results
		}
	}
	for i := range entries {
		entry := &entries[i]
		if entry.Kind != KindVar || entry.VarType != nil {
			continue
		}
		fset := token.NewFileSet()
		file, err := parser.ParseFile(fset, "var.go", "package p\n"+entry.Sig, 0)
		if err != nil || len(file.Decls) == 0 {
			continue
		}
		decl, ok := file.Decls[0].(*ast.GenDecl)
		if !ok || len(decl.Specs) == 0 {
			continue
		}
		vs, ok := decl.Specs[0].(*ast.ValueSpec)
		if !ok || len(vs.Values) != 1 {
			continue
		}
		call, ok := vs.Values[0].(*ast.CallExpr)
		if !ok {
			continue
		}
		id, ok := call.Fun.(*ast.Ident)
		if !ok {
			continue
		}
		candidates := results[id.Name]
		if len(candidates) == 0 {
			continue
		}
		first := candidates[0]
		if first.Pkg == "" && first.Name == "" {
			continue
		}
		entry.VarType = &first
	}
}

func valueSig(tok token.Token, name string, vs *ast.ValueSpec, fset *token.FileSet) string {
	var b strings.Builder
	if tok == token.CONST {
		b.WriteString("const ")
	} else {
		b.WriteString("var ")
	}
	b.WriteString(name)
	if vs.Type != nil {
		b.WriteByte(' ')
		b.WriteString(exprString(fset, vs.Type))
	}
	if len(vs.Values) > 0 {
		b.WriteString(" = ")
		b.WriteString(exprString(fset, vs.Values[0]))
	}
	return b.String()
}

func specDoc(kind Kind, vs *ast.ValueSpec) string {
	primary, secondary := vs.Comment, vs.Doc
	if kind == KindVar {
		primary, secondary = vs.Doc, vs.Comment
	}
	if text := commentText(primary); text != "" {
		return stdhtml.EscapeString(text)
	}
	return stdhtml.EscapeString(commentText(secondary))
}

func commentText(cg *ast.CommentGroup) string {
	if cg == nil {
		return ""
	}
	var parts []string
	for _, c := range cg.List {
		text := strings.TrimSpace(c.Text)
		text = strings.TrimPrefix(text, "//")
		text = strings.TrimPrefix(text, "/*")
		text = strings.TrimSuffix(text, "*/")
		text = strings.TrimSpace(text)
		if text != "" {
			parts = append(parts, text)
		}
	}
	return strings.Join(parts, "\n")
}

func varTypeFromSpec(pkg string, vs *ast.ValueSpec, quals map[string]string) *TypeRef {
	if vs.Type != nil {
		return typeRefFromExpr(pkg, vs.Type, quals)
	}
	if len(vs.Values) == 1 {
		return typeRefFromValue(pkg, vs.Values[0], quals)
	}
	return nil
}

func typeRefFromValue(pkg string, expr ast.Expr, quals map[string]string) *TypeRef {
	switch e := expr.(type) {
	case *ast.UnaryExpr:
		if e.Op == token.AND {
			ref := typeRefFromValue(pkg, e.X, quals)
			if ref != nil {
				ref.Ptr = true
			}
			return ref
		}
	case *ast.CompositeLit:
		return typeRefFromExpr(pkg, e.Type, quals)
	case *ast.CallExpr:
		if id, ok := e.Fun.(*ast.Ident); ok && id.Name == "new" && len(e.Args) == 1 {
			return typeRefFromExpr(pkg, e.Args[0], quals)
		}
	case *ast.Ident, *ast.SelectorExpr:
		return typeRefFromExpr(pkg, e, quals)
	}
	return nil
}

func typeRefsFromResults(pkg string, pre *xhtml.Node) []TypeRef {
	sig := strings.TrimSpace(nodeText(pre))
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, "sig.go", "package p\n"+sig, 0)
	if err != nil || len(file.Decls) == 0 {
		return nil
	}
	fn, ok := file.Decls[0].(*ast.FuncDecl)
	if !ok || fn.Type.Results == nil {
		return nil
	}
	quals := qualifiersFromNode(pre)
	return typeRefsFromFieldList(pkg, fn.Type.Results, quals)
}

func typeRefsFromFieldList(pkg string, fields *ast.FieldList, quals map[string]string) []TypeRef {
	if fields == nil {
		return nil
	}
	var out []TypeRef
	for _, field := range fields.List {
		ref := typeRefFromExpr(pkg, field.Type, quals)
		n := len(field.Names)
		if n == 0 {
			n = 1
		}
		for i := 0; i < n; i++ {
			if ref == nil {
				out = append(out, TypeRef{})
			} else {
				out = append(out, *ref)
			}
		}
	}
	return out
}

func typeRefFromExpr(pkg string, expr ast.Expr, quals map[string]string) *TypeRef {
	switch e := expr.(type) {
	case *ast.ParenExpr:
		return typeRefFromExpr(pkg, e.X, quals)
	case *ast.StarExpr:
		ref := typeRefFromExpr(pkg, e.X, quals)
		if ref != nil {
			ref.Ptr = true
		}
		return ref
	case *ast.Ident:
		if builtinTypes[e.Name] {
			return &TypeRef{Pkg: "builtin", Name: e.Name}
		}
		return &TypeRef{Pkg: pkg, Name: e.Name}
	case *ast.SelectorExpr:
		id, ok := e.X.(*ast.Ident)
		if !ok {
			return nil
		}
		path := quals[id.Name]
		if path == "" {
			return nil
		}
		return &TypeRef{Pkg: path, Name: e.Sel.Name}
	case *ast.IndexExpr:
		return typeRefFromExpr(pkg, e.X, quals)
	case *ast.IndexListExpr:
		return typeRefFromExpr(pkg, e.X, quals)
	}
	return nil
}

func exprString(fset *token.FileSet, expr ast.Expr) string {
	var buf bytes.Buffer
	if err := printer.Fprint(&buf, fset, expr); err != nil {
		return ""
	}
	return buf.String()
}

func qualifiersFromNode(n *xhtml.Node) map[string]string {
	quals := make(map[string]string)
	walk(n, func(a *xhtml.Node) {
		if a.Type != xhtml.ElementNode || a.Data != "a" {
			return
		}
		href := attr(a, "href")
		if !strings.HasPrefix(href, "/pkg/") {
			return
		}
		p := strings.TrimPrefix(href, "/pkg/")
		if hash := strings.IndexByte(p, '#'); hash >= 0 {
			p = p[:hash]
		}
		p = strings.TrimSuffix(p, "/")
		if p == "" {
			return
		}
		text := strings.TrimSpace(nodeText(a))
		if dot := strings.IndexByte(text, '.'); dot >= 0 {
			text = text[:dot]
		}
		if text != "" {
			quals[text] = p
		}
	})
	return quals
}

func findTypePre(region []*xhtml.Node, name string) (*xhtml.Node, string) {
	var found *xhtml.Node
	for _, n := range region {
		walk(n, func(c *xhtml.Node) {
			if found != nil || c.Type != xhtml.ElementNode || c.Data != "pre" {
				return
			}
			text := strings.TrimSpace(nodeText(c))
			if strings.HasPrefix(text, "type "+name) {
				found = c
			}
		})
		if found != nil {
			return found, strings.TrimSpace(nodeText(found))
		}
	}
	return nil, ""
}

func nextPre(n *xhtml.Node) *xhtml.Node {
	for s := n.NextSibling; s != nil; s = s.NextSibling {
		if s.Type == xhtml.ElementNode && s.Data == "pre" {
			return s
		}
	}
	return nil
}

func nextHeadingNode(headings []heading, i int) *xhtml.Node {
	if i+1 < len(headings) {
		return headings[i+1].node
	}
	return nil
}

func docBetween(start, end *xhtml.Node) string {
	return serializeNodes(siblingsBetween(start, end), nil)
}

func docRegion(start, end *xhtml.Node) []*xhtml.Node {
	return siblingsBetween(start, end)
}

func siblingsBetween(start, end *xhtml.Node) []*xhtml.Node {
	var out []*xhtml.Node
	for n := start.NextSibling; n != nil && n != end; n = n.NextSibling {
		out = append(out, n)
	}
	return out
}

func serializeNodes(nodes []*xhtml.Node, skip *xhtml.Node) string {
	var skips []*xhtml.Node
	if skip != nil {
		skips = append(skips, skip)
	}
	return serializeNodesSkipping(nodes, skips)
}

func serializeNodesSkipping(nodes []*xhtml.Node, skips []*xhtml.Node) string {
	var buf strings.Builder
	for _, n := range nodes {
		serializeNode(&buf, n, skips)
	}
	return buf.String()
}

func serializeNode(buf *strings.Builder, n *xhtml.Node, skips []*xhtml.Node) {
	if containsNode(skips, n) || isExampleToggle(n) {
		return
	}
	switch n.Type {
	case xhtml.TextNode:
		buf.WriteString(stdhtml.EscapeString(n.Data))
	case xhtml.ElementNode:
		buf.WriteString("<")
		buf.WriteString(n.Data)
		for _, a := range n.Attr {
			buf.WriteString(" ")
			buf.WriteString(a.Key)
			buf.WriteString(`="`)
			buf.WriteString(stdhtml.EscapeString(a.Val))
			buf.WriteString(`"`)
		}
		buf.WriteString(">")
		for c := n.FirstChild; c != nil; c = c.NextSibling {
			serializeNode(buf, c, skips)
		}
		if !voidElement(n.Data) {
			buf.WriteString("</")
			buf.WriteString(n.Data)
			buf.WriteString(">")
		}
	case xhtml.DocumentNode:
		for c := n.FirstChild; c != nil; c = c.NextSibling {
			serializeNode(buf, c, skips)
		}
	}
}

func containsNode(nodes []*xhtml.Node, n *xhtml.Node) bool {
	for _, candidate := range nodes {
		if candidate == n {
			return true
		}
	}
	return false
}

func isExampleToggle(n *xhtml.Node) bool {
	return n.Type == xhtml.ElementNode && n.Data == "div" && strings.HasPrefix(attr(n, "id"), "example_")
}

func examplesIn(nodes []*xhtml.Node) []string {
	var examples []string
	for _, n := range nodes {
		walk(n, func(c *xhtml.Node) {
			if len(examples) >= 2 || !isExampleToggle(c) {
				return
			}
			expanded := findElementByClass(c, "expanded")
			if expanded == nil {
				expanded = c
			}
			var title string
			var descNodes []*xhtml.Node
			for child := expanded.FirstChild; child != nil; child = child.NextSibling {
				if child.Type == xhtml.ElementNode && hasClass(child, "exampleHeading") {
					walk(child, func(x *xhtml.Node) {
						if title == "" && x.Type == xhtml.ElementNode && hasClass(x, "text") {
							title = strings.TrimSpace(nodeText(x))
						}
					})
					continue
				}
				if child.Type == xhtml.ElementNode && hasClass(child, "play") {
					continue
				}
				if child.Type == xhtml.TextNode && strings.TrimSpace(child.Data) == "" {
					continue
				}
				descNodes = append(descNodes, child)
			}
			var code, output string
			walk(expanded, func(x *xhtml.Node) {
				if x.Type != xhtml.ElementNode {
					return
				}
				if x.Data == "textarea" && hasClass(x, "code") && code == "" {
					code = nodeText(x)
				}
				if x.Data == "pre" && output == "" && insideClass(x, "output") {
					output = nodeText(x)
				}
			})
			code = strings.TrimRight(code, "\n")
			if code == "" {
				return
			}
			var example strings.Builder
			if title != "" {
				example.WriteString("<h4>")
				example.WriteString(stdhtml.EscapeString(title))
				example.WriteString("</h4>")
			}
			example.WriteString(serializeNodes(descNodes, nil))
			example.WriteString(`<pre><code class="language-go">`)
			example.WriteString(escapeCode(code))
			example.WriteString("</code></pre>")
			if output = strings.TrimRight(output, "\n"); output != "" {
				example.WriteString("<p>输出：</p><pre><code>")
				example.WriteString(escapeCode(output))
				example.WriteString("</code></pre>")
			}
			examples = append(examples, example.String())
		})
		if len(examples) >= 2 {
			break
		}
	}
	return examples
}

func spanIDs(n *xhtml.Node) map[string]*xhtml.Node {
	spans := make(map[string]*xhtml.Node)
	walk(n, func(c *xhtml.Node) {
		if c.Type == xhtml.ElementNode && c.Data == "span" {
			if id := attr(c, "id"); id != "" {
				spans[id] = c
			}
		}
	})
	return spans
}

func entryKey(pkg, recv, name string) string {
	return fmt.Sprintf("%s|%s|%s", pkg, recv, name)
}

func entryURL(pkg, recv, name string) string {
	if recv != "" {
		name = recv + "." + name
	}
	if name == "" {
		return fmt.Sprintf("https://pkg.go.dev/%s", pkg)
	}
	return fmt.Sprintf("https://pkg.go.dev/%s#%s", pkg, name)
}

func nodeText(n *xhtml.Node) string {
	if n.Type == xhtml.TextNode {
		return n.Data
	}
	var buf strings.Builder
	for c := n.FirstChild; c != nil; c = c.NextSibling {
		buf.WriteString(nodeText(c))
	}
	return buf.String()
}

func findElementByID(n *xhtml.Node, id string) *xhtml.Node {
	if n.Type == xhtml.ElementNode && attr(n, "id") == id {
		return n
	}
	for c := n.FirstChild; c != nil; c = c.NextSibling {
		if found := findElementByID(c, id); found != nil {
			return found
		}
	}
	return nil
}

func findElementByClass(n *xhtml.Node, class string) *xhtml.Node {
	if n.Type == xhtml.ElementNode && hasClass(n, class) {
		return n
	}
	for c := n.FirstChild; c != nil; c = c.NextSibling {
		if found := findElementByClass(c, class); found != nil {
			return found
		}
	}
	return nil
}

func attr(n *xhtml.Node, key string) string {
	for _, a := range n.Attr {
		if a.Key == key {
			return a.Val
		}
	}
	return ""
}

func hasClass(n *xhtml.Node, class string) bool {
	for _, f := range strings.Fields(attr(n, "class")) {
		if f == class {
			return true
		}
	}
	return false
}

func insideClass(n *xhtml.Node, class string) bool {
	for p := n.Parent; p != nil; p = p.Parent {
		if p.Type == xhtml.ElementNode && hasClass(p, class) {
			return true
		}
	}
	return false
}

func walk(n *xhtml.Node, fn func(*xhtml.Node)) {
	fn(n)
	for c := n.FirstChild; c != nil; c = c.NextSibling {
		walk(c, fn)
	}
}

func escapeCode(s string) string {
	s = strings.ReplaceAll(s, "&", "&amp;")
	s = strings.ReplaceAll(s, "<", "&lt;")
	s = strings.ReplaceAll(s, ">", "&gt;")
	return s
}

func voidElement(tag string) bool {
	switch tag {
	case "area", "base", "br", "col", "embed", "hr", "img", "input",
		"link", "meta", "param", "source", "track", "wbr":
		return true
	}
	return false
}
