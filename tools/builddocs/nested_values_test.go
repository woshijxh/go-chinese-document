package main

import (
	"strings"
	"testing"
)

func TestParseTypeNestedValues(t *testing.T) {
	entries := parseFixture(t, "time", "testdata/type_nested_values.html")

	jan := findEntry(t, entries, "time||January")
	if jan.Kind != KindConst {
		t.Fatalf("January kind = %q, want const", jan.Kind)
	}
	if !strings.Contains(jan.Sig, "January") {
		t.Fatalf("January sig = %q", jan.Sig)
	}
	if !strings.Contains(jan.Doc, "月份常量") {
		t.Fatalf("January doc = %q", jan.Doc)
	}
	findEntry(t, entries, "time||February")

	stdin := findEntry(t, entries, "time||Stdin")
	if stdin.Kind != KindVar {
		t.Fatalf("Stdin kind = %q, want var", stdin.Kind)
	}
	if !strings.Contains(stdin.Doc, "标准输入") {
		t.Fatalf("Stdin doc = %q", stdin.Doc)
	}
	if want := (TypeRef{"time", "File", true}); stdin.VarType == nil || *stdin.VarType != want {
		t.Fatalf("Stdin var type = %#v, want %#v", stdin.VarType, want)
	}

	month := findEntry(t, entries, "time||Month")
	if !strings.Contains(month.Doc, "Month 表示月份") {
		t.Fatalf("Month doc lost its own prose: %q", month.Doc)
	}
	if strings.Contains(month.Doc, "January") || strings.Contains(month.Doc, "月份常量") {
		t.Fatalf("Month doc still contains nested values: %q", month.Doc)
	}

	file := findEntry(t, entries, "time||File")
	if !strings.Contains(file.Doc, "File 表示文件") {
		t.Fatalf("File doc lost its own prose: %q", file.Doc)
	}
	if strings.Contains(file.Doc, "Stdin") || strings.Contains(file.Doc, "标准文件") {
		t.Fatalf("File doc still contains nested values: %q", file.Doc)
	}
}
