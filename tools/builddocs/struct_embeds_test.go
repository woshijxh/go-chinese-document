package main

import "testing"

func TestExpandGlobalStructFields(t *testing.T) {
	intType := &TypeRef{Pkg: "builtin", Name: "int"}
	entries := []Entry{
		{Key: "demo|Inner|Value", Kind: KindField, Sig: "Value int", Doc: "值。", Pkg: "demo", Recv: "Inner", Name: "Value", VarType: intType},
		{Key: "demo|Inner|Method", Kind: KindMethod, Sig: "func (Inner) Method()", Doc: "方法。", Pkg: "demo", Recv: "Inner", Name: "Method"},
		{Key: "demo|Thing|Inner", Kind: KindField, Sig: "Inner", Pkg: "demo", Recv: "Thing", Name: "Inner", Embedded: true, VarType: &TypeRef{Pkg: "demo", Name: "Inner"}},
		{Key: "demo|Thing|Value", Kind: KindField, Sig: "Value string", Doc: "直接字段。", Pkg: "demo", Recv: "Thing", Name: "Value", VarType: &TypeRef{Pkg: "builtin", Name: "string"}},
		{Key: "other|Base|Field", Kind: KindField, Sig: "Field string", Doc: "字段。", Pkg: "other", Recv: "Base", Name: "Field", VarType: &TypeRef{Pkg: "builtin", Name: "string"}},
		{Key: "other|Base|Method", Kind: KindMethod, Sig: "func (Base) Method()", Doc: "方法。", Pkg: "other", Recv: "Base", Name: "Method"},
		{Key: "demo|Thing2|Base", Kind: KindField, Sig: "other.Base", Pkg: "demo", Recv: "Thing2", Name: "Base", Embedded: true, VarType: &TypeRef{Pkg: "other", Name: "Base"}},
	}
	out := expandGlobalStructFields(entries)
	byKey := make(map[string]Entry, len(out))
	for _, e := range out {
		byKey[e.Key] = e
	}

	if _, ok := byKey["demo|Thing|Value"]; !ok {
		t.Fatal("promoted demo.Thing.Value missing")
	} else if got := byKey["demo|Thing|Value"]; got.Doc != "直接字段。" {
		t.Fatalf("direct field must win, doc = %q", got.Doc)
	}
	promoted := byKey["demo|Thing2|Field"]
	if promoted.Doc != "字段。" || promoted.Recv != "Thing2" || promoted.Pkg != "demo" {
		t.Fatalf("promoted field = %#v", promoted)
	}
	method := byKey["demo|Thing|Method"]
	if method.Kind != KindMethod || method.Recv != "Thing" || method.Doc != "方法。" {
		t.Fatalf("promoted method = %#v", method)
	}
	if _, ok := byKey["demo|Thing2|Method"]; !ok {
		t.Fatal("promoted cross-package method missing")
	}
}

func TestExpandGlobalStructFieldsPromotesUnexportedEmbedsFromSignatures(t *testing.T) {
	entries := []Entry{
		{Key: "demo|hidden|Ping", Kind: KindMethod, Sig: "func (hidden) Ping()", Doc: "探测。", Pkg: "demo", Recv: "hidden", Name: "Ping"},
		{Key: "demo||Client", Kind: KindType, Sig: "type Client struct {\n\t*hidden\n}", Pkg: "demo", Name: "Client"},
		{Key: "demo|Client|Close", Kind: KindMethod, Sig: "func (*Client) Close()", Doc: "关闭。", Pkg: "demo", Recv: "Client", Name: "Close"},
	}
	out := expandGlobalStructFields(entries)
	byKey := make(map[string]Entry, len(out))
	for _, e := range out {
		byKey[e.Key] = e
	}
	promoted, ok := byKey["demo|Client|Ping"]
	if !ok {
		t.Fatal("promoted Client.Ping missing")
	}
	if promoted.Kind != KindMethod || promoted.Recv != "Client" || promoted.Doc != "探测。" {
		t.Fatalf("promoted method = %#v", promoted)
	}
}

func TestExpandGlobalStructFieldsStopsCycles(t *testing.T) {
	entries := []Entry{
		{Key: "demo|A|B", Kind: KindField, Sig: "B", Pkg: "demo", Recv: "A", Name: "B", Embedded: true, VarType: &TypeRef{Pkg: "demo", Name: "B"}},
		{Key: "demo|B|A", Kind: KindField, Sig: "A", Pkg: "demo", Recv: "B", Name: "A", Embedded: true, VarType: &TypeRef{Pkg: "demo", Name: "A"}},
	}
	out := expandGlobalStructFields(entries)
	seen := map[string]bool{}
	for _, e := range out {
		if seen[e.Key] {
			t.Fatalf("duplicate key %s", e.Key)
		}
		seen[e.Key] = true
	}
	if !seen["demo|A|A"] || !seen["demo|B|B"] {
		t.Fatalf("cycle did not promote the opposite embedded field: %v", seen)
	}
}

func TestExpandGlobalStructFieldsPromotedEntriesInheritOuterLicense(t *testing.T) {
	entries := []Entry{
		{Key: "database/sql|Conn|BeginTx", Kind: KindMethod, Pkg: "database/sql", Recv: "Conn", Name: "BeginTx"},
		{Key: "github.com/jmoiron/sqlx||Conn", Kind: KindType, Sig: "type Conn struct {\n\t*Conn\n}", Pkg: "github.com/jmoiron/sqlx", Name: "Conn", License: "MIT"},
		{Key: "github.com/jmoiron/sqlx|Conn|sqlConn", Kind: KindField, Pkg: "github.com/jmoiron/sqlx", Recv: "Conn", Name: "sqlConn", Embedded: true, VarType: &TypeRef{Pkg: "database/sql", Name: "Conn"}},
	}
	out := expandGlobalStructFields(entries)
	promoted := findEntry(t, out, "github.com/jmoiron/sqlx|Conn|BeginTx")
	if promoted.License != "MIT" {
		t.Fatalf("promoted license = %q, want MIT", promoted.License)
	}
}
