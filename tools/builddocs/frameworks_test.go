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
	if len(entries) < 40000 {
		t.Fatalf("framework entries = %d, want >= 40000", len(entries))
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
	excludedPrefixes := []string{
		"entgo.io/ent/entc/integration/",
		"github.com/go-playground/validator/v10/_examples/",
		"github.com/redis/go-redis/v9/extra/",
		"github.com/cloudwego/hertz/cmd/hz",
		"go.uber.org/zap/exp",
		"github.com/spf13/viper/remote",
	}
	for key := range byKey {
		for _, prefix := range excludedPrefixes {
			if strings.HasPrefix(key, prefix) {
				t.Errorf("excluded package should not be present: %s", key)
			}
		}
	}
	type libraryExpectation struct {
		file         string
		module       string
		license      string
		packageKey   string
		packageName  string
		symbolKey    string
		typeFieldKey string
	}
	libraries := []libraryExpectation{
		{"beego.json", "github.com/beego/beego/v2", "Apache-2.0", "github.com/beego/beego/v2||", "", "github.com/beego/beego/v2/client/cache|Cache|ClearAll", "github.com/beego/beego/v2/client/cache|MemoryCache|Every"},
		{"chi.json", "github.com/go-chi/chi/v5", "MIT", "github.com/go-chi/chi/v5||", "", "github.com/go-chi/chi/v5|Context|Clone", "github.com/go-chi/chi/v5|Context|RoutePath"},
		{"cobra.json", "github.com/spf13/cobra", "Apache-2.0", "github.com/spf13/cobra||", "", "github.com/spf13/cobra|Command|AddCommand", "github.com/spf13/cobra|Command|Aliases"},
		{"echo.json", "github.com/labstack/echo/v4", "MIT", "github.com/labstack/echo/v4||", "", "github.com/labstack/echo/v4|BindUnmarshaler|UnmarshalParam", "github.com/labstack/echo/v4|BindingError|Field"},
		{"ent.json", "entgo.io/ent", "Apache-2.0", "entgo.io/ent||", "", "entgo.io/ent|InterceptFunc|Intercept", "entgo.io/ent|Config|Table"},
		{"fiber3.json", "github.com/gofiber/fiber/v3", "MIT", "github.com/gofiber/fiber/v3||", "", "github.com/gofiber/fiber/v3|App|AcquireCtx", "github.com/gofiber/fiber/v3|BindError|Err"},
		{"gin.json", "github.com/gin-gonic/gin", "MIT", "github.com/gin-gonic/gin||", "", "github.com/gin-gonic/gin|Context|Abort", "github.com/gin-gonic/gin|Context|Accepted"},
		{"goravel.json", "github.com/goravel/framework", "MIT", "github.com/goravel/framework/ai||", "", "github.com/goravel/framework/ai|FailoverRules|Match", "github.com/goravel/framework/ai||FailoverRules"},
		{"goredis.json", "github.com/redis/go-redis/v9", "BSD-2-Clause", "github.com/redis/go-redis/v9||", "redis", "github.com/redis/go-redis/v9|AggregateBuilder|AddScores", "github.com/redis/go-redis/v9|ACLUser|ACLSelector"},
		{"gorm.json", "gorm.io/gorm", "MIT", "gorm.io/gorm||", "", "gorm.io/gorm|ColumnType|ColumnType", "gorm.io/gorm|Config|AllowGlobalUpdate"},
		{"hertz.json", "github.com/cloudwego/hertz", "Apache-2.0", "github.com/cloudwego/hertz||", "", "github.com/cloudwego/hertz/pkg/app|FS|NewRequestHandler", "github.com/cloudwego/hertz/pkg/app|FS|AcceptByteRange"},
		{"laravel-go.json", "go.laravel.com", "MIT", "go.laravel.com||", "laravel", "go.laravel.com|App|Call", "go.laravel.com|Argument|Description"},
		{"logrus.json", "github.com/sirupsen/logrus", "MIT", "github.com/sirupsen/logrus||", "", "github.com/sirupsen/logrus|Entry|Bytes", "github.com/sirupsen/logrus|Entry|Buffer"},
		{"mongo2.json", "go.mongodb.org/mongo-driver/v2", "Apache-2.0", "go.mongodb.org/mongo-driver/v2/bson||", "", "go.mongodb.org/mongo-driver/v2/bson|Binary|Equal", "go.mongodb.org/mongo-driver/v2/bson||A"},
		{"pgx.json", "github.com/jackc/pgx/v5", "MIT", "github.com/jackc/pgx/v5||", "", "github.com/jackc/pgx/v5|BatchResults|Close", "github.com/jackc/pgx/v5|ConnConfig|DefaultQueryExecMode"},
		{"sqlx.json", "github.com/jmoiron/sqlx", "MIT", "github.com/jmoiron/sqlx||", "", "github.com/jmoiron/sqlx|Conn|BeginTxx", "github.com/jmoiron/sqlx||ColScanner"},
		{"testify.json", "github.com/stretchr/testify", "MIT", "github.com/stretchr/testify||", "", "github.com/stretchr/testify/assert|Assertions|Condition", "github.com/stretchr/testify/assert||Assertions"},
		{"uuid.json", "github.com/google/uuid", "BSD-3-Clause", "github.com/google/uuid||", "", "github.com/google/uuid|NullUUID|MarshalBinary", "github.com/google/uuid|NullUUID|Valid"},
		{"validator.json", "github.com/go-playground/validator/v10", "MIT", "github.com/go-playground/validator/v10||", "", "github.com/go-playground/validator/v10|FieldError|ActualTag", "github.com/go-playground/validator/v10||CustomTypeFunc"},
		{"viper.json", "github.com/spf13/viper", "MIT", "github.com/spf13/viper||", "", "github.com/spf13/viper|ConfigFileAlreadyExistsError|Error", "github.com/spf13/viper||Codec"},
		{"zap.json", "go.uber.org/zap", "MIT", "go.uber.org/zap||", "", "go.uber.org/zap|AtomicLevel|Enabled", "go.uber.org/zap|Config|Development"},
	}
	moduleLicense := make(map[string]string, len(libraries))
	for _, lib := range libraries {
		moduleLicense[lib.module] = lib.license
		data := loadFrameworkFile(t, filepath.Join("..", "..", "frameworks", "zh", lib.file))
		if data.Module != lib.module || data.License != lib.license {
			t.Errorf("%s: module/license = %q/%q, want %q/%q", lib.file, data.Module, data.License, lib.module, lib.license)
		}
		for _, key := range []string{lib.packageKey, lib.symbolKey, lib.typeFieldKey} {
			entry, ok := byKey[key]
			if !ok {
				t.Errorf("%s: missing representative entry: %s", lib.file, key)
				continue
			}
			if !containsCJK(entry.Doc) {
				t.Errorf("%s: %s doc is not Chinese: %q", lib.file, key, entry.Doc)
			}
			if entry.License != lib.license {
				t.Errorf("%s: %s license = %q, want %q", lib.file, key, entry.License, lib.license)
			}
		}
		if packageEntry, ok := byKey[lib.packageKey]; ok && lib.packageName != "" && packageEntry.Name != lib.packageName {
			t.Errorf("%s: package name = %q, want %q", lib.file, packageEntry.Name, lib.packageName)
		}
	}
	for _, entry := range entries {
		matched := false
		for module, want := range moduleLicense {
			if entry.Pkg == module || strings.HasPrefix(entry.Pkg, module+"/") {
				matched = true
				if entry.License != want {
					t.Errorf("%s: license = %q, want %q", entry.Key, entry.License, want)
				}
				break
			}
		}
		if !matched {
			t.Errorf("%s: package %s belongs to no expected framework module", entry.Key, entry.Pkg)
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

func TestExpansionKeepsFrameworkLicenses(t *testing.T) {
	zhDir := filepath.Join("..", "..", "frameworks", "zh")
	stdlib, _, err := loadAll(filepath.Join("..", "..", "third_party", "go-docs-zh"))
	if err != nil {
		t.Fatal(err)
	}
	frameworkEntries, err := loadFrameworks(zhDir)
	if err != nil {
		t.Fatal(err)
	}
	entries := append(append([]Entry{}, stdlib...), frameworkEntries...)
	entries = expandGlobalInterfaces(entries)
	entries = expandGlobalStructFields(entries)
	byKey := make(map[string]Entry, len(entries))
	for _, entry := range entries {
		byKey[entry.Key] = entry
	}
	if entry, ok := byKey["github.com/jmoiron/sqlx|Conn|BeginTx"]; !ok {
		t.Fatal("missing promoted sqlx.Conn.BeginTx")
	} else if entry.License != "MIT" {
		t.Errorf("sqlx.Conn.BeginTx license = %q, want MIT", entry.License)
	}
	moduleLicense := map[string]string{}
	files, err := os.ReadDir(zhDir)
	if err != nil {
		t.Fatal(err)
	}
	for _, file := range files {
		if file.IsDir() || !strings.HasSuffix(file.Name(), ".json") {
			continue
		}
		data := loadFrameworkFile(t, filepath.Join(zhDir, file.Name()))
		moduleLicense[data.Module] = data.License
	}
	mismatches := 0
	for _, entry := range entries {
		for module, want := range moduleLicense {
			if entry.Pkg != module && !strings.HasPrefix(entry.Pkg, module+"/") {
				continue
			}
			if entry.License != want {
				mismatches++
				if mismatches <= 5 {
					t.Errorf("%s: license = %q, want %q", entry.Key, entry.License, want)
				}
			}
			break
		}
	}
	if mismatches > 0 {
		t.Fatalf("%d framework entries have the wrong license", mismatches)
	}
}

func TestFrameworkFilesPresent(t *testing.T) {
	dir := filepath.Join("..", "..", "frameworks", "zh")
	for _, name := range []string{
		"beego.json",
		"chi.json",
		"cobra.json",
		"echo.json",
		"ent.json",
		"fiber3.json",
		"gin.json",
		"goravel.json",
		"goredis.json",
		"gorm.json",
		"hertz.json",
		"laravel-go.json",
		"logrus.json",
		"mongo2.json",
		"pgx.json",
		"sqlx.json",
		"testify.json",
		"uuid.json",
		"validator.json",
		"viper.json",
		"zap.json",
	} {
		data := loadFrameworkFile(t, filepath.Join(dir, name))
		if len(data.Packages) == 0 {
			t.Errorf("%s: packages is empty", name)
		}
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
