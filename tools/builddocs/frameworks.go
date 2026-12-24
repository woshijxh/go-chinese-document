package main

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

// frameworkData mirrors frameworks/zh/*.json, produced by tools/frameworks and
// translated from the MIT-licensed framework source comments.
type frameworkData struct {
	Module   string             `json:"module"`
	Version  string             `json:"version"`
	License  string             `json:"license"`
	Source   string             `json:"source"`
	Packages []frameworkPackage `json:"packages"`
}

type frameworkPackage struct {
	Pkg        string           `json:"pkg"`
	Name       string           `json:"name"`
	PackageDoc string           `json:"package_doc"`
	Entries    []frameworkEntry `json:"entries"`
}

type frameworkEntry struct {
	Key       string    `json:"key"`
	Kind      string    `json:"kind"`
	Recv      string    `json:"recv"`
	Name      string    `json:"name"`
	Sig       string    `json:"sig"`
	Doc       string    `json:"doc"`
	Results   []TypeRef `json:"results"`
	VarType   *TypeRef  `json:"var_type"`
	Container string    `json:"container"`
	Embedded  bool      `json:"embedded"`
	URL       string    `json:"url"`
}

func loadFrameworks(dir string) ([]Entry, error) {
	if dir == "" {
		return nil, nil
	}
	files, err := os.ReadDir(dir)
	if err != nil {
		if os.IsNotExist(err) {
			return nil, nil
		}
		return nil, err
	}
	var out []Entry
	seen := map[string]bool{}
	for _, file := range files {
		if file.IsDir() || !strings.HasSuffix(file.Name(), ".json") {
			continue
		}
		raw, err := os.ReadFile(filepath.Join(dir, file.Name()))
		if err != nil {
			return nil, err
		}
		var data frameworkData
		if err := json.Unmarshal(raw, &data); err != nil {
			return nil, fmt.Errorf("%s: %w", file.Name(), err)
		}
		snapshot := ""
		if data.Version != "" {
			snapshot = fmt.Sprintf("\n\n---\n\n**快照**：%s %s（%s）", data.Module, data.Version, data.License)
		}
		for _, pkg := range data.Packages {
			if pkg.Pkg == "" {
				continue
			}
			packageDoc := strings.TrimSpace(pkg.PackageDoc)
			if packageDoc != "" {
				out = append(out, Entry{
					Key:     entryKey(pkg.Pkg, "", ""),
					Kind:    KindPackage,
					Doc:     packageDoc + snapshot,
					Pkg:     pkg.Pkg,
					Name:    pkg.Name,
					URL:     entryURL(pkg.Pkg, "", ""),
					License: data.License,
				})
			}
			for _, entry := range pkg.Entries {
				kind, ok := frameworkKind(entry.Kind)
				if !ok {
					continue
				}
				key := entry.Key
				if key == "" {
					key = entryKey(pkg.Pkg, entry.Recv, entry.Name)
				}
				url := entry.URL
				if url == "" {
					url = entryURL(pkg.Pkg, entry.Recv, entry.Name)
				}
				if seen[key] {
					continue
				}
				seen[key] = true
				container := frameworkContainer(entry.Container)
				depth := 0
				if container != ContainerNone {
					depth = 1
				}
				out = append(out, Entry{
					Key:            key,
					Kind:           kind,
					Sig:            entry.Sig,
					Doc:            strings.TrimSpace(entry.Doc),
					Pkg:            pkg.Pkg,
					Recv:           entry.Recv,
					Name:           entry.Name,
					URL:            url,
					Results:        entry.Results,
					VarType:        entry.VarType,
					Container:      container,
					ContainerDepth: depth,
					Embedded:       entry.Embedded,
					License:        data.License,
				})
			}
		}
	}
	return out, nil
}

func frameworkKind(kind string) (Kind, bool) {
	switch kind {
	case "func":
		return KindFunc, true
	case "method":
		return KindMethod, true
	case "type":
		return KindType, true
	case "const":
		return KindConst, true
	case "var":
		return KindVar, true
	case "field":
		return KindField, true
	case "package":
		return KindPackage, true
	default:
		return "", false
	}
}

func frameworkContainer(container string) Container {
	switch container {
	case "slice":
		return ContainerSlice
	case "array":
		return ContainerArray
	case "map":
		return ContainerMap
	default:
		return ContainerNone
	}
}
