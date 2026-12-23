package main

import (
	"os"
	"path/filepath"
	"testing"
)

func TestSkippedBy(t *testing.T) {
	excludes := splitExcludes(" mocks, tests/ ")
	for _, rel := range []string{"mocks", "mocks/http", "tests", "tests/http"} {
		if !skippedBy(rel, excludes) {
			t.Errorf("skippedBy(%q) = false, want true", rel)
		}
	}
	for _, rel := range []string{"", ".", "mock", "testsuite", "database/tests"} {
		if skippedBy(rel, excludes) {
			t.Errorf("skippedBy(%q) = true, want false", rel)
		}
	}
}

func writeTestFile(t *testing.T, path, content string) {
	t.Helper()
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte(content), 0o644); err != nil {
		t.Fatal(err)
	}
}

func TestCollectPackagesSkipsNestedModulesAndMain(t *testing.T) {
	root := t.TempDir()
	writeTestFile(t, filepath.Join(root, "go.mod"), "module example.com/root\n\ngo 1.22\n")
	writeTestFile(t, filepath.Join(root, "client.go"), "package redis\n\n// NewClient 创建客户端。\nfunc NewClient() {}\n")
	writeTestFile(t, filepath.Join(root, "extra", "hook", "go.mod"), "module example.com/root/extra/hook\n\ngo 1.22\n")
	writeTestFile(t, filepath.Join(root, "extra", "hook", "hook.go"), "package hook\n\nfunc Hook() {}\n")
	writeTestFile(t, filepath.Join(root, "cmd", "tool", "main.go"), "package main\n\nfunc main() {}\n")
	writeTestFile(t, filepath.Join(root, "other_test.go"), "package main\n")

	pkgs, err := collectPackages(root, "example.com/root", nil)
	if err != nil {
		t.Fatal(err)
	}
	if len(pkgs) != 1 {
		t.Fatalf("packages = %#v, want 1", pkgs)
	}
	if pkgs[0].Pkg != "example.com/root" || pkgs[0].Name != "redis" {
		t.Fatalf("package = %#v, want example.com/root named redis", pkgs[0])
	}
	if len(pkgs[0].Entries) != 1 {
		t.Fatalf("entries = %#v, want 1", pkgs[0].Entries)
	}
}

func TestCollectPackagesRecordsDeclaredName(t *testing.T) {
	root := t.TempDir()
	writeTestFile(t, filepath.Join(root, "go.mod"), "module example.com/root\n\ngo 1.22\n")
	writeTestFile(t, filepath.Join(root, "sub", "api.go"), "// Package api 是子包。\npackage api\n\n// Ping 探测。\nfunc Ping() {}\n")

	pkgs, err := collectPackages(root, "example.com/root", nil)
	if err != nil {
		t.Fatal(err)
	}
	if len(pkgs) != 1 || pkgs[0].Pkg != "example.com/root/sub" || pkgs[0].Name != "api" {
		t.Fatalf("packages = %#v, want sub package named api", pkgs)
	}
}
