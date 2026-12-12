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
