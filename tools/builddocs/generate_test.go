package main

import (
	"strings"
	"testing"
)

func TestGenerateRust(t *testing.T) {
	entries := []Entry{
		{
			Key: "fmt||Println", Kind: KindFunc,
			Sig:      `func Println(a ...any) (n int, err error)`,
			Doc:      `<p>写入标准输出。</p>`,
			Examples: []string{`<h4>示例 (Println)</h4><pre><code class="language-go">fmt.Println("hi")</code></pre>`},
			Pkg:      "fmt", Name: "Println",
			URL:     "https://pkg.go.dev/fmt#Println",
			Results: []TypeRef{{"builtin", "int", false}, {"builtin", "error", false}},
		},
		{
			Key: "example.com/fw||New", Kind: KindFunc,
			Sig: `func New()`, Doc: `<p>创建。</p>`,
			Pkg: "example.com/fw", Name: "New", License: "Apache-2.0",
			URL: "https://pkg.go.dev/example.com/fw#New",
		},
		{
			Key: "net/http|Client|Get", Kind: KindMethod,
			Sig: `func (c *Client) Get(url string) (resp *Response, err error)`,
			Doc: `<p>发起 GET 请求。</p>`,
			Pkg: "net/http", Recv: "Client", Name: "Get",
			URL:     "https://pkg.go.dev/net/http#Client.Get",
			Results: []TypeRef{{"net/http", "Response", true}, {"builtin", "error", false}},
		},
		{
			Key: "builtin||append", Kind: KindBuiltin,
			Sig: `func append(slice []Type, elems ...Type) []Type`,
			Doc: `<p>追加元素。</p>`,
			Pkg: "builtin", Name: "append",
			URL: "https://pkg.go.dev/builtin#append",
		},
		{
			Key: "fmt||", Kind: KindPackage,
			Doc: `<p>fmt 包格式化输出。</p>`,
			Pkg: "fmt",
			URL: "https://pkg.go.dev/fmt",
		},
		{
			Key: "net/http|Response|StatusCode", Kind: KindField,
			Sig: `StatusCode int`,
			Doc: `<p>例如 200。</p>`,
			Pkg: "net/http", Recv: "Response", Name: "StatusCode",
			URL: "https://pkg.go.dev/net/http#Response.StatusCode",
		},
	}
	out := GenerateRust(entries, "go1.27.1", "abc123")

	for _, want := range []string{
		"// @generated",
		"use super::{Container, Entry, Kind, TypeRef};",
		`container: Container::None`,
		`container_depth: 0`,
		"examples: &[\"#### 示例 (Println)\\n\\n```go\\nfmt.Println(\\\"hi\\\")\\n```\"]",
		`examples: &[]`,
		"pub static ENTRIES: &[Entry]",
		`pub const GO_VERSION: &str = "go1.27.1";`,
		`pub const SOURCE_COMMIT: &str = "abc123";`,
		`key: "fmt||Println"`,
		`doc: "写入标准输出。"`,
		`kind: Kind::Func`,
		`kind: Kind::Method`,
		`kind: Kind::Builtin`,
		`kind: Kind::Package`,
		`kind: Kind::Field`,
		`results: &[TypeRef { pkg: "net/http", name: "Response", ptr: true }`,
		`var_type: None`,
		`license: ""`,
		`license: "Apache-2.0"`,
	} {
		if !strings.Contains(out, want) {
			t.Fatalf("generated rust missing %q:\n%s", want, out)
		}
	}
}

func TestGenerateRustEscapesAndSorts(t *testing.T) {
	entries := []Entry{
		{Key: "z||B", Kind: KindVar, Sig: "var B = \"x\"\n\\", Doc: "<p>a</p>", Pkg: "z", Name: "B"},
		{Key: "a||A", Kind: KindFunc, Sig: "func A()", Doc: "<p>b</p>", Pkg: "a", Name: "A"},
	}
	out := GenerateRust(entries, "go1.27.1", "abc")
	ai := strings.Index(out, `key: "a||A"`)
	zi := strings.Index(out, `key: "z||B"`)
	if ai < 0 || zi < 0 || ai > zi {
		t.Fatalf("entries are not sorted by key:\n%s", out)
	}
	if !strings.Contains(out, `sig: "var B = \"x\"\n\\"`) {
		t.Fatalf("string escaping is wrong:\n%s", out)
	}
}

func TestTruncateMarkdown(t *testing.T) {
	md := strings.Repeat("中", 20000)
	got := truncateMarkdown(md, 16*1024)
	if len(got) > 16*1024 {
		t.Fatalf("truncated length = %d, want <= %d", len(got), 16*1024)
	}
	if !strings.HasSuffix(got, "…") {
		t.Fatalf("truncated markdown must end with an ellipsis")
	}
}
