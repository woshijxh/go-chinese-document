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
	if len(entries) < 14000 {
		t.Fatalf("entries = %d, want >= 14000", len(entries))
	}

	byKey := make(map[string]Entry, len(entries))
	for _, e := range entries {
		if e.Key == "" || (strings.TrimSpace(e.Sig) == "" && e.Kind != KindPackage) {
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
		"fmt||",
		"fmt||Println",
		"net/http||",
		"math/rand/v2||",
		"net/http|Response|StatusCode",
		"net/http|Response|Body",
		"net/http|Client|Timeout",
		"net/http|Request|Method",
		"net/url|URL|Scheme",
		"crypto/x509|Certificate|Extensions",
		"archive/zip|File|Name",
		"archive/zip|File|Method",
		"archive/zip|File|ModTime",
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

	if entry, ok := byKey["fmt||"]; !ok {
		t.Errorf("missing entry: fmt||")
	} else if entry.Kind != KindPackage || entry.URL != "https://pkg.go.dev/fmt" {
		t.Errorf("fmt package entry = kind %q url %q", entry.Kind, entry.URL)
	}
	if entry, ok := byKey["net/http|Response|StatusCode"]; !ok {
		t.Errorf("missing entry: net/http|Response|StatusCode")
	} else if entry.Kind != KindField || !strings.Contains(entry.Doc, "例如 200") {
		t.Errorf("Response.StatusCode field = kind %q doc %q", entry.Kind, entry.Doc)
	}
	if entry, ok := byKey["net/http|Response|Body"]; !ok {
		t.Errorf("missing entry: net/http|Response|Body")
	} else if !strings.Contains(entry.Doc, "Body 表示响应体") {
		t.Errorf("Response.Body doc = %q", entry.Doc)
	}
	if entry, ok := byKey["crypto/x509|Certificate|Extensions"]; !ok {
		t.Errorf("missing entry: crypto/x509|Certificate|Extensions")
	} else if entry.Container != ContainerSlice || entry.VarType == nil || *entry.VarType != (TypeRef{"crypto/x509/pkix", "Extension", false}) {
		t.Errorf("Certificate.Extensions = container %q type %#v", entry.Container, entry.VarType)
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
