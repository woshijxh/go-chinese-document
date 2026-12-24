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
	if len(e.Examples) != 1 {
		t.Fatalf("package examples = %#v, want 1", e.Examples)
	}
	for _, want := range []string{"示例 (Overview)", "包级示例说明", "overview example", "ok"} {
		if !strings.Contains(e.Examples[0], want) {
			t.Fatalf("package example missing %q: %q", want, e.Examples[0])
		}
	}
	if strings.Contains(e.Doc, "overview example") {
		t.Fatalf("package example must not remain in prose doc: %q", e.Doc)
	}
}
