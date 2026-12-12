package main

import (
	"io/fs"
	"path/filepath"
	"testing"
)

func TestSnapshot(t *testing.T) {
	root := filepath.Join("..", "..", "third_party", "go-docs-zh", "pkg")
	var files []string
	var total int64
	err := filepath.WalkDir(root, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if !d.IsDir() && d.Name() == "index.html" {
			info, err := d.Info()
			if err != nil {
				return err
			}
			files = append(files, path)
			total += info.Size()
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	if len(files) != 181 {
		t.Fatalf("files = %d, want 181", len(files))
	}
	if total != 6993819 {
		t.Fatalf("bytes = %d, want 6993819", total)
	}
}
