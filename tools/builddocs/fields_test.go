package main

import (
	"strings"
	"testing"
)

func TestParseStructFields(t *testing.T) {
	entries := parseFixture(t, "demo", "testdata/struct_fields.html")

	name := findEntry(t, entries, "demo|Thing|Name")
	if name.Kind != KindField {
		t.Fatalf("Name kind = %q, want field", name.Kind)
	}
	if name.Sig != "Name string" {
		t.Fatalf("Name sig = %q", name.Sig)
	}
	if name.URL != "https://pkg.go.dev/demo#Thing.Name" {
		t.Fatalf("Name url = %q", name.URL)
	}
	if !strings.Contains(name.Doc, "Name 是名称") {
		t.Fatalf("Name doc = %q", name.Doc)
	}

	count := findEntry(t, entries, "demo|Thing|Count")
	if count.Sig != "Count int" {
		t.Fatalf("Count sig = %q", count.Sig)
	}
	if !strings.Contains(count.Doc, "例如 3") {
		t.Fatalf("Count doc = %q", count.Doc)
	}

	for _, field := range []string{"Width", "Height"} {
		e := findEntry(t, entries, "demo|Thing|"+field)
		if e.Sig != "Width, Height int" {
			t.Fatalf("%s sig = %q", field, e.Sig)
		}
		if !strings.Contains(e.Doc, "Width, Height 是尺寸") {
			t.Fatalf("%s doc = %q", field, e.Doc)
		}
	}

	inner := findEntry(t, entries, "demo|Thing|Inner")
	if inner.Sig != "Inner" {
		t.Fatalf("Inner sig = %q", inner.Sig)
	}
	if !strings.Contains(inner.Doc, "Inner 是内嵌字段") {
		t.Fatalf("Inner doc = %q", inner.Doc)
	}

	undocumented := findEntry(t, entries, "demo|Thing|Undocumented")
	if undocumented.Doc != "" {
		t.Fatalf("Undocumented doc = %q, want empty", undocumented.Doc)
	}

	items := findEntry(t, entries, "demo|Thing|Items")
	if items.Container != ContainerSlice || items.VarType == nil || *items.VarType != (TypeRef{"demo", "Inner", false}) {
		t.Fatalf("Items container/type = %q/%#v", items.Container, items.VarType)
	}
	byName := findEntry(t, entries, "demo|Thing|ByName")
	if byName.Container != ContainerMap || byName.VarType == nil || *byName.VarType != (TypeRef{"demo", "Inner", false}) {
		t.Fatalf("ByName container/type = %q/%#v", byName.Container, byName.VarType)
	}

	for _, e := range entries {
		if e.Key == "demo|Thing|hidden" {
			t.Fatal("unexported fields must be skipped")
		}
	}
}
