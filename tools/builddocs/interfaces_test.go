package main

import (
	"strings"
	"testing"
)

func TestInterfaceMethods(t *testing.T) {
	entries := parseFixture(t, "io", "testdata/interface.html")

	h := findEntry(t, entries, "io|Handler|ServeHTTP")
	if h.Kind != KindMethod {
		t.Fatalf("ServeHTTP kind = %q, want method", h.Kind)
	}
	if !strings.Contains(h.Sig, "func (Handler) ServeHTTP") {
		t.Fatalf("ServeHTTP sig = %q", h.Sig)
	}
	if !strings.Contains(h.Doc, "处理请求") {
		t.Fatalf("ServeHTTP doc = %q", h.Doc)
	}

	r := findEntry(t, entries, "io|Reader|Read")
	want := []TypeRef{{"builtin", "int", false}, {"builtin", "error", false}}
	if len(r.Results) != len(want) || r.Results[0] != want[0] || r.Results[1] != want[1] {
		t.Fatalf("Read results = %#v, want %#v", r.Results, want)
	}
}

func TestInterfaceEmbedded(t *testing.T) {
	entries := parseFixture(t, "io", "testdata/interface.html")

	read := findEntry(t, entries, "io|ReadWriter|Read")
	if !strings.Contains(read.Doc, "读取数据") {
		t.Fatalf("ReadWriter.Read doc = %q", read.Doc)
	}
	write := findEntry(t, entries, "io|ReadWriter|Write")
	if !strings.Contains(write.Doc, "写入数据") {
		t.Fatalf("ReadWriter.Write doc = %q", write.Doc)
	}
	if read.Recv != "ReadWriter" {
		t.Fatalf("ReadWriter.Read recv = %q", read.Recv)
	}
	// The A/B cycle must not hang; ParsePackage already returned.
	_ = entries
}

func TestBuiltinErrorMethod(t *testing.T) {
	entries := parseFixture(t, "builtin", "testdata/builtin.html")
	e := findEntry(t, entries, "builtin|error|Error")
	if e.Kind != KindMethod {
		t.Fatalf("error.Error kind = %q, want method", e.Kind)
	}
	if !strings.Contains(e.Sig, "func (error) Error() string") {
		t.Fatalf("error.Error sig = %q", e.Sig)
	}
}

func TestExpandGlobalInterfacesPromotedMethodsInheritOuterLicense(t *testing.T) {
	entries := []Entry{
		{Key: "io|Closer|Close", Kind: KindMethod, Pkg: "io", Recv: "Closer", Name: "Close"},
		{Key: "example.com/lib||Closer", Kind: KindType, Sig: "type Closer = io.Closer", Pkg: "example.com/lib", Name: "Closer", License: "Apache-2.0"},
	}
	out := expandGlobalInterfaces(entries)
	promoted := findEntry(t, out, "example.com/lib|Closer|Close")
	if promoted.License != "Apache-2.0" {
		t.Fatalf("promoted license = %q, want Apache-2.0", promoted.License)
	}
	if promoted.Pkg != "example.com/lib" {
		t.Fatalf("promoted pkg = %q, want example.com/lib", promoted.Pkg)
	}
}
