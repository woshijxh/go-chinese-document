package main

import (
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"sort"
	"strings"
	"testing"
	"unicode"
)

func TestFrameworkSnapshot(t *testing.T) {
	entries, err := loadFrameworks(filepath.Join("..", "..", "frameworks", "zh"))
	if err != nil {
		t.Fatal(err)
	}
	entries = expandGlobalInterfaces(entries)
	entries = expandGlobalStructFields(entries)
	sort.Slice(entries, func(i, j int) bool { return entries[i].Key < entries[j].Key })
	if len(entries) < 1800 {
		t.Fatalf("framework entries = %d, want >= 1800", len(entries))
	}
	byKey := make(map[string]Entry, len(entries))
	for _, e := range entries {
		if _, dup := byKey[e.Key]; dup {
			t.Fatalf("duplicate key: %s", e.Key)
		}
		byKey[e.Key] = e
	}
	for key := range byKey {
		if strings.Contains(key, "github.com/goravel/framework/mocks") ||
			strings.HasPrefix(key, "github.com/goravel/framework/tests|") {
			t.Errorf("Goravel generated/test package should be excluded: %s", key)
		}
	}
	for _, key := range []string{
		"github.com/gin-gonic/gin||Default",
		"github.com/gin-gonic/gin||New",
		"github.com/gin-gonic/gin|Context|JSON",
		"github.com/gin-gonic/gin|Engine|GET",
		"gorm.io/gorm||Open",
		"gorm.io/gorm|DB|Create",
		"gorm.io/gorm|DB|Where",
		"gorm.io/gorm|DB|First",
		"go.laravel.com||New",
		"go.laravel.com|App|Run",
		"github.com/goravel/framework/foundation||NewApplication",
		"github.com/goravel/framework/facades||DB",
	} {
		entry, ok := byKey[key]
		if !ok {
			t.Errorf("missing framework entry: %s", key)
			continue
		}
		if entry.Doc != "" && !containsCJK(entry.Doc) {
			t.Errorf("%s doc is not Chinese: %q", key, entry.Doc)
		}
	}
	if !strings.Contains(byKey["github.com/gin-gonic/gin||"].Doc, "快照") {
		t.Errorf("gin package doc missing snapshot: %q", byKey["github.com/gin-gonic/gin||"].Doc)
	}
}

func containsCJK(s string) bool {
	for _, r := range s {
		if unicode.Is(unicode.Han, r) {
			return true
		}
	}
	return false
}

func TestLoadFrameworks(t *testing.T) {
	dir := t.TempDir()
	data := `{
  "module": "example.com/fw",
  "version": "v1.0.0",
  "license": "MIT",
  "source": "https://example.com/fw",
  "packages": [
    {
      "pkg": "example.com/fw",
      "name": "fw",
      "package_doc": "示例框架。",
      "entries": [
        {
          "key": "",
          "kind": "func",
          "name": "New",
          "sig": "func New() *App",
          "doc": "创建应用。",
          "results": [{"pkg": "example.com/fw", "name": "App", "ptr": true}],
          "url": ""
        },
        {
          "key": "example.com/fw|App|Name",
          "kind": "field",
          "recv": "App",
          "name": "Name",
          "sig": "Name string",
          "doc": "应用名称。",
          "var_type": {"pkg": "builtin", "name": "string", "ptr": false},
          "container": "slice",
          "url": ""
        }
      ]
    }
  ]
}`
	if err := os.WriteFile(filepath.Join(dir, "fw.json"), []byte(data), 0o644); err != nil {
		t.Fatal(err)
	}
	entries, err := loadFrameworks(dir)
	if err != nil {
		t.Fatal(err)
	}
	byKey := make(map[string]Entry, len(entries))
	for _, e := range entries {
		byKey[e.Key] = e
	}
	pkg := byKey["example.com/fw||"]
	if pkg.Kind != KindPackage || pkg.URL != "https://pkg.go.dev/example.com/fw" {
		t.Fatalf("package entry = %#v", pkg)
	}
	if !strings.Contains(pkg.Doc, "快照") {
		t.Fatalf("package doc = %q", pkg.Doc)
	}
	if pkg.Name != "fw" || pkg.License != "MIT" {
		t.Fatalf("package name/license = %q/%q", pkg.Name, pkg.License)
	}
	fn := byKey["example.com/fw||New"]
	if fn.Kind != KindFunc || len(fn.Results) != 1 || fn.Results[0] != (TypeRef{"example.com/fw", "App", true}) {
		t.Fatalf("func entry = %#v", fn)
	}
	if fn.License != "MIT" {
		t.Fatalf("func license = %q", fn.License)
	}
	field := byKey["example.com/fw|App|Name"]
	if field.Kind != KindField || field.Container != ContainerSlice || field.VarType == nil || *field.VarType != (TypeRef{"builtin", "string", false}) {
		t.Fatalf("field entry = %#v", field)
	}
}

func TestLoadFrameworksMissingPackageNameOrLicense(t *testing.T) {
	dir := t.TempDir()
	data := `{
  "module": "example.com/legacy",
  "version": "v0.1.0",
  "packages": [
    {
      "pkg": "example.com/legacy",
      "package_doc": "旧框架。",
      "entries": [
        {"key": "", "kind": "func", "name": "New", "sig": "func New()", "doc": "创建。", "url": ""}
      ]
    }
  ]
}`
	if err := os.WriteFile(filepath.Join(dir, "legacy.json"), []byte(data), 0o644); err != nil {
		t.Fatal(err)
	}
	entries, err := loadFrameworks(dir)
	if err != nil {
		t.Fatal(err)
	}
	if len(entries) != 2 {
		t.Fatalf("entries = %d, want 2", len(entries))
	}
	for _, e := range entries {
		if e.License != "" {
			t.Fatalf("legacy entry = %#v, want empty license", e)
		}
		if e.Kind == KindPackage && e.Name != "" {
			t.Fatalf("legacy package entry = %#v, want empty name", e)
		}
	}
}

func loadFrameworkFile(t *testing.T, path string) frameworkData {
	t.Helper()
	raw, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var data frameworkData
	if err := json.Unmarshal(raw, &data); err != nil {
		t.Fatalf("%s: %v", path, err)
	}
	return data
}

func TestFrameworkData(t *testing.T) {
	enDir := filepath.Join("..", "..", "frameworks", "en")
	zhDir := filepath.Join("..", "..", "frameworks", "zh")
	legacy := map[string]bool{
		"gin.json": true, "gorm.json": true, "laravel-go.json": true, "goravel.json": true,
	}
	files, err := os.ReadDir(enDir)
	if err != nil {
		t.Fatal(err)
	}
	for _, file := range files {
		if file.IsDir() || !strings.HasSuffix(file.Name(), ".json") {
			continue
		}
		enPath := filepath.Join(enDir, file.Name())
		zhPath := filepath.Join(zhDir, file.Name())
		en := loadFrameworkFile(t, enPath)
		if _, err := os.Stat(zhPath); os.IsNotExist(err) {
			continue
		}
		zh := loadFrameworkFile(t, zhPath)
		if en.Module == "" || en.Version == "" || en.License == "" || en.Source == "" {
			t.Errorf("%s: incomplete snapshot metadata: %+v", file.Name(), en)
		}
		if zh.Module != en.Module || zh.Version != en.Version || zh.License != en.License || zh.Source != en.Source {
			t.Errorf("%s: zh snapshot metadata differs from en", file.Name())
		}
		if len(zh.Packages) != len(en.Packages) {
			t.Errorf("%s: zh packages = %d, en = %d", file.Name(), len(zh.Packages), len(en.Packages))
			continue
		}
		for i, ep := range en.Packages {
			zp := zh.Packages[i]
			if zp.Pkg != ep.Pkg || zp.Name != ep.Name {
				t.Errorf("%s package %d: zh pkg/name = %q/%q, en = %q/%q", file.Name(), i, zp.Pkg, zp.Name, ep.Pkg, ep.Name)
			}
			if !legacy[file.Name()] && zp.Name == "" {
				t.Errorf("%s package %s: empty declared package name", file.Name(), zp.Pkg)
			}
			if strings.TrimSpace(zp.PackageDoc) == "" || !containsCJK(zp.PackageDoc) {
				t.Errorf("%s package %s: package_doc is not Chinese: %q", file.Name(), zp.Pkg, zp.PackageDoc)
			}
			if len(zp.Entries) != len(ep.Entries) {
				t.Errorf("%s package %s: zh entries = %d, en = %d", file.Name(), zp.Pkg, len(zp.Entries), len(ep.Entries))
				continue
			}
			for j, ee := range ep.Entries {
				ze := zp.Entries[j]
				if ze.Key != ee.Key || ze.Kind != ee.Kind || ze.Recv != ee.Recv || ze.Name != ee.Name ||
					ze.Sig != ee.Sig || ze.URL != ee.URL || ze.Container != ee.Container ||
					ze.Embedded != ee.Embedded || !reflect.DeepEqual(ze.Results, ee.Results) ||
					!reflect.DeepEqual(ze.VarType, ee.VarType) {
					t.Errorf("%s package %s entry %d: structure differs:\n en=%+v\n zh=%+v", file.Name(), ep.Pkg, j, ee, ze)
				}
				if ze.Doc != "" && !containsCJK(ze.Doc) {
					t.Errorf("%s package %s key %s: doc is not Chinese: %q", file.Name(), ep.Pkg, ze.Key, ze.Doc)
				}
			}
		}
	}
}
