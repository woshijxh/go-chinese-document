package main

import (
	"encoding/json"
	"flag"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"sort"
)

const defaultGoVersion = "go1.27.1"
const defaultSourceCommit = "87fa9df8e0e3712bcc33e7248d60792333b016f4"

type sourceMeta struct {
	Commit    string `json:"commit"`
	GoVersion string `json:"go_version"`
}

func loadAll(source string) ([]Entry, int, error) {
	root := filepath.Join(source, "pkg")
	var entries []Entry
	packages := 0
	err := filepath.WalkDir(root, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() || d.Name() != "index.html" {
			return nil
		}
		rel, err := filepath.Rel(root, path)
		if err != nil {
			return err
		}
		pkg := filepath.ToSlash(filepath.Dir(rel))
		data, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		parsed, err := ParsePackage(pkg, data)
		if err != nil {
			return fmt.Errorf("%s: %w", pkg, err)
		}
		packages++
		entries = append(entries, parsed...)
		return nil
	})
	if err != nil {
		return nil, 0, err
	}
	entries = expandGlobalInterfaces(entries)
	entries = expandGlobalStructFields(entries)
	sort.Slice(entries, func(i, j int) bool { return entries[i].Key < entries[j].Key })
	return entries, packages, nil
}

func main() {
	source := flag.String("source", "", "path to third_party/go-docs-zh")
	frameworks := flag.String("frameworks", "", "translated framework JSON directory")
	out := flag.String("out", "", "path to write src/data/docs.rs")
	flag.Parse()
	if *source == "" || *out == "" {
		fmt.Fprintln(os.Stderr, "usage: builddocs -source DIR [-frameworks DIR] -out FILE")
		os.Exit(2)
	}

	goVersion, commit := defaultGoVersion, defaultSourceCommit
	if data, err := os.ReadFile(filepath.Join(*source, "SOURCE.json")); err == nil {
		var meta sourceMeta
		if json.Unmarshal(data, &meta) == nil {
			if meta.GoVersion != "" {
				goVersion = meta.GoVersion
			}
			if meta.Commit != "" {
				commit = meta.Commit
			}
		}
	}

	entries, packages, err := loadAll(*source)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	frameworkEntries, err := loadFrameworks(*frameworks)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	entries = append(entries, frameworkEntries...)
	entries = expandGlobalInterfaces(entries)
	entries = expandGlobalStructFields(entries)
	sort.Slice(entries, func(i, j int) bool { return entries[i].Key < entries[j].Key })
	rust := GenerateRust(entries, goVersion, commit)
	if err := os.MkdirAll(filepath.Dir(*out), 0o755); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	if err := os.WriteFile(*out, []byte(rust), 0o644); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	fmt.Printf("packages=%d entries=%d bytes=%d\n", packages, len(entries), len(rust))
}
