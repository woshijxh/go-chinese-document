package main

import (
	"path/filepath"
	"sort"
	"strings"
	"testing"
)

func TestFullSnapshot(t *testing.T) {
	entries, packages, err := loadAll(filepath.Join("..", "..", "third_party", "go-docs-zh"))
	if err != nil {
		t.Fatal(err)
	}
	if packages != 181 {
		t.Fatalf("packages = %d, want 181", packages)
	}
	if len(entries) < 11000 {
		t.Fatalf("entries = %d, want >= 11000", len(entries))
	}

	byKey := make(map[string]Entry, len(entries))
	for _, e := range entries {
		if e.Key == "" || strings.TrimSpace(e.Sig) == "" {
			t.Fatalf("entry with empty key/sig: %#v", e)
		}
		if !strings.HasPrefix(e.URL, "https://pkg.go.dev/") {
			t.Fatalf("bad url for %s: %q", e.Key, e.URL)
		}
		if _, dup := byKey[e.Key]; dup {
			t.Fatalf("duplicate key: %s", e.Key)
		}
		byKey[e.Key] = e
	}
	if !sort.SliceIsSorted(entries, func(i, j int) bool { return entries[i].Key < entries[j].Key }) {
		t.Fatal("entries are not sorted by key")
	}

	for _, key := range []string{
		"fmt||Println",
		"os||ReadFile",
		"strings|Builder|WriteString",
		"net/http|Client|Get",
		"net/http||Get",
		"net/http||MethodGet",
		"os||Stdin",
		"slices||Sort",
		"builtin||append",
		"context|Context|Done",
		"builtin|error|Error",
		"net/http|Handler|ServeHTTP",
		"io|ReadWriter|Read",
		"sync/atomic|Pointer|Load",
		"time||January",
		"reflect||Bool",
		"reflect||String",
		"crypto||SHA256",
		"io||Discard",
		"time||Local",
		"os||Interrupt",
		"flag||CommandLine",
		"net/http||SameSiteLaxMode",
		"debug/elf||EM_386",
		"debug/dwarf||AttrSibling",
		"os|FileInfo|Name",
		"os|DirEntry|Name",
		"net/http|File|Read",
		"hash|Hash|Write",
		"container/heap|Interface|Len",
	} {
		if _, ok := byKey[key]; !ok {
			t.Errorf("missing entry: %s", key)
		}
	}

	if entry, ok := byKey["os||ReadFile"]; !ok {
		t.Errorf("missing entry: os||ReadFile")
	} else {
		want := []TypeRef{{}, {"builtin", "error", false}}
		if len(entry.Results) != len(want) || entry.Results[0] != want[0] || entry.Results[1] != want[1] {
			t.Errorf("os.ReadFile results = %#v, want %#v", entry.Results, want)
		}
	}
	if entry, ok := byKey["encoding/json||Marshal"]; !ok {
		t.Errorf("missing entry: encoding/json||Marshal")
	} else if len(entry.Results) != 2 || entry.Results[0] != (TypeRef{}) || entry.Results[1] != (TypeRef{"builtin", "error", false}) {
		t.Errorf("json.Marshal results = %#v", entry.Results)
	}

	if entry, ok := byKey["os||Stdin"]; !ok {
		t.Errorf("missing entry: os||Stdin")
	} else if want := (TypeRef{"os", "File", true}); entry.VarType == nil || *entry.VarType != want {
		t.Errorf("os.Stdin var type = %#v, want %#v", entry.VarType, want)
	}

	if doc := byKey["io||Writer"].Doc; strings.Contains(doc, "var Discard") {
		t.Errorf("io.Writer type doc still contains nested variables: %q", doc)
	}
	if doc := byKey["reflect||Kind"].Doc; strings.Contains(doc, "Invalid Kind") {
		t.Errorf("reflect.Kind type doc still contains nested constants: %q", doc)
	}
	if doc := byKey["debug/elf||Machine"].Doc; len(doc) > 2000 || strings.Contains(doc, "EM_386") {
		t.Errorf("debug/elf.Machine type doc still contains constants (len %d)", len(doc))
	}
}
