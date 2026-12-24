package main

import (
	"os"
	"sort"
	"strings"
	"testing"
)

func parseFixture(t *testing.T, pkg, path string) []Entry {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	entries, err := ParsePackage(pkg, data)
	if err != nil {
		t.Fatal(err)
	}
	return entries
}

func findEntry(t *testing.T, entries []Entry, key string) Entry {
	t.Helper()
	for _, e := range entries {
		if e.Key == key {
			return e
		}
	}
	var got []string
	for _, e := range entries {
		got = append(got, e.Key)
	}
	t.Fatalf("missing %s; got %v", key, got)
	return Entry{}
}

func TestParseFunctionH2(t *testing.T) {
	entries := parseFixture(t, "fmt", "testdata/function_h2.html")
	e := findEntry(t, entries, "fmt||Println")
	if e.Kind != KindFunc {
		t.Fatalf("kind = %q, want func", e.Kind)
	}
	if e.Sig != "func Println(a ...any) (n int, err error)" {
		t.Fatalf("sig = %q", e.Sig)
	}
	if !strings.Contains(e.Doc, "写入标准输出") {
		t.Fatalf("doc missing Chinese prose: %q", e.Doc)
	}
	if len(e.Examples) != 1 {
		t.Fatalf("examples = %#v, want 1 example", e.Examples)
	}
	example := e.Examples[0]
	for _, want := range []string{"示例 (Println)", "这是一个示例说明", `fmt.Println("hello")`, "hello"} {
		if !strings.Contains(example, want) {
			t.Fatalf("example missing %q: %q", want, example)
		}
	}
	if strings.Contains(e.Doc, `fmt.Println("hello")`) {
		t.Fatalf("example code must not remain in prose doc: %q", e.Doc)
	}
	want := []TypeRef{{"builtin", "int", false}, {"builtin", "error", false}}
	if len(e.Results) != len(want) || e.Results[0] != want[0] || e.Results[1] != want[1] {
		t.Fatalf("results = %#v, want %#v", e.Results, want)
	}
}

func TestParseFunctionNestedUnderType(t *testing.T) {
	entries := parseFixture(t, "net/http", "testdata/function_nested.html")

	typ := findEntry(t, entries, "net/http||Response")
	if typ.Kind != KindType {
		t.Fatalf("Response kind = %q, want type", typ.Kind)
	}
	if !strings.HasPrefix(typ.Sig, "type Response struct") {
		t.Fatalf("Response sig = %q", typ.Sig)
	}
	if !strings.Contains(typ.Doc, "HTTP 请求的响应") {
		t.Fatalf("Response doc = %q", typ.Doc)
	}
	if strings.Contains(typ.Doc, "type Response struct") {
		t.Fatalf("type doc must exclude the declaration pre: %q", typ.Doc)
	}

	fn := findEntry(t, entries, "net/http||Get")
	if fn.Kind != KindFunc {
		t.Fatalf("Get kind = %q, want func", fn.Kind)
	}
	if fn.Recv != "" {
		t.Fatalf("Get recv = %q, want empty", fn.Recv)
	}
	want := []TypeRef{{"net/http", "Response", true}, {"builtin", "error", false}}
	if len(fn.Results) != len(want) || fn.Results[0] != want[0] || fn.Results[1] != want[1] {
		t.Fatalf("Get results = %#v, want %#v", fn.Results, want)
	}
}

func TestParseTypeWithSampleAndHdr(t *testing.T) {
	entries := parseFixture(t, "net/http", "testdata/type_with_sample.html")
	e := findEntry(t, entries, "net/http||ServeMux")
	if e.Kind != KindType {
		t.Fatalf("kind = %q, want type", e.Kind)
	}
	if !strings.Contains(e.Sig, "type ServeMux struct") {
		t.Fatalf("sig = %q", e.Sig)
	}
	for _, want := range []string{"模式示例", "模式语法", "[METHOD ][HOST]/[PATH]"} {
		if !strings.Contains(e.Doc, want) {
			t.Fatalf("doc missing %q: %q", want, e.Doc)
		}
	}
	if strings.Contains(e.Doc, "mu sync.Mutex") {
		t.Fatalf("type doc must exclude the declaration pre: %q", e.Doc)
	}

	m := findEntry(t, entries, "net/http|ServeMux|Handle")
	if m.Kind != KindMethod {
		t.Fatalf("Handle kind = %q, want method", m.Kind)
	}
	if m.Recv != "ServeMux" || m.Name != "Handle" {
		t.Fatalf("Handle recv/name = %q/%q", m.Recv, m.Name)
	}
	if !strings.Contains(m.Sig, "func (mux *ServeMux) Handle") {
		t.Fatalf("Handle sig = %q", m.Sig)
	}
}

func TestParseConstsVars(t *testing.T) {
	entries := parseFixture(t, "net/http", "testdata/consts_vars.html")

	get := findEntry(t, entries, "net/http||MethodGet")
	if get.Kind != KindConst {
		t.Fatalf("MethodGet kind = %q, want const", get.Kind)
	}
	if get.Sig != `const MethodGet = "GET"` {
		t.Fatalf("MethodGet sig = %q", get.Sig)
	}
	if !strings.Contains(get.Doc, "常用 HTTP 方法") {
		t.Fatalf("MethodGet doc = %q", get.Doc)
	}

	post := findEntry(t, entries, "net/http||MethodPost")
	if !strings.Contains(post.Doc, "RFC 5789") {
		t.Fatalf("MethodPost doc = %q", post.Doc)
	}

	client := findEntry(t, entries, "net/http||DefaultClient")
	if client.Kind != KindVar {
		t.Fatalf("DefaultClient kind = %q, want var", client.Kind)
	}
	if !strings.Contains(client.Sig, "var DefaultClient") {
		t.Fatalf("DefaultClient sig = %q", client.Sig)
	}
	if !strings.Contains(client.Doc, "默认客户端") {
		t.Fatalf("DefaultClient doc = %q", client.Doc)
	}
	want := TypeRef{"net/http", "Client", true}
	if client.VarType == nil || *client.VarType != want {
		t.Fatalf("DefaultClient var type = %#v, want %#v", client.VarType, want)
	}

	errVar := findEntry(t, entries, "net/http||ErrNotSupported")
	if errVar.VarType == nil || *errVar.VarType != (TypeRef{"net/http", "ProtocolError", true}) {
		t.Fatalf("ErrNotSupported var type = %#v", errVar.VarType)
	}
}

func TestParseBuiltin(t *testing.T) {
	entries := parseFixture(t, "builtin", "testdata/builtin.html")

	appendEntry := findEntry(t, entries, "builtin||append")
	if appendEntry.Kind != KindBuiltin {
		t.Fatalf("append kind = %q, want builtin", appendEntry.Kind)
	}
	if !strings.Contains(appendEntry.Doc, "切片") {
		t.Fatalf("append doc = %q", appendEntry.Doc)
	}

	errType := findEntry(t, entries, "builtin||error")
	if errType.Kind != KindBuiltin {
		t.Fatalf("error kind = %q, want builtin", errType.Kind)
	}
	if !strings.Contains(errType.Sig, "type error interface") {
		t.Fatalf("error sig = %q", errType.Sig)
	}

	for _, e := range entries {
		if e.Key == "builtin||Type" {
			t.Fatal("placeholder Type must be filtered by the builtin allowlist")
		}
	}
}

func TestEntriesSorted(t *testing.T) {
	entries := parseFixture(t, "net/http", "testdata/consts_vars.html")
	if !sort.SliceIsSorted(entries, func(i, j int) bool { return entries[i].Key < entries[j].Key }) {
		t.Fatalf("entries are not sorted by key: %v", entries)
	}
}
