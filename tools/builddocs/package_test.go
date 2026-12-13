package main

import (
	"strings"
	"testing"
)

func TestParsePackageOverview(t *testing.T) {
	entries := parseFixture(t, "demo", "testdata/package_overview.html")
	e := findEntry(t, entries, "demo||")
	if e.Kind != KindPackage {
		t.Fatalf("kind = %q, want package", e.Kind)
	}
	if e.Sig != "" {
		t.Fatalf("package sig = %q, want empty", e.Sig)
	}
	if e.URL != "https://pkg.go.dev/demo" {
		t.Fatalf("package url = %q", e.URL)
	}
	for _, want := range []string{"demo 包提供示例", "用法", "thing := demo.New()"} {
		if !strings.Contains(e.Doc, want) {
			t.Fatalf("package doc missing %q: %q", want, e.Doc)
		}
	}
	rendered := RenderMarkdownForPkg(parseDocNodes(e.Doc), e.Pkg)
	if !strings.Contains(rendered, "https://pkg.go.dev/demo#Thing") {
		t.Fatalf("package doc link not rewritten: %q", rendered)
	}
	if strings.Contains(e.Doc, "概览") {
		t.Fatalf("package doc must exclude the toggle button: %q", e.Doc)
	}
}
