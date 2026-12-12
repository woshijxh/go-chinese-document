package main

import (
	"os"
	"strings"
	"testing"
)

func TestRenderMarkdownFragment(t *testing.T) {
	data, err := os.ReadFile("testdata/doc_fragment.html")
	if err != nil {
		t.Fatal(err)
	}
	md := RenderMarkdown(parseDocNodes(string(data)))

	for _, want := range []string{
		"[io.Writer](https://pkg.go.dev/io#Writer)",
		"`Write`",
		"- 第一项",
		"- 第二项",
		"https://github.com/golang/go/blob/go1.27.1/src/fmt/print.go#L296",
		"````go",
		"plain",
	} {
		if !strings.Contains(md, want) {
			t.Fatalf("markdown missing %q:\n%s", want, md)
		}
	}
	if strings.Contains(md, "````\nfunc F") {
		t.Fatalf("code fence was not lengthened for content with ```:\n%s", md)
	}
}

func TestRenderRelativeAnchor(t *testing.T) {
	md := RenderMarkdownForPkg(parseDocNodes(`<p><a href="#Client">Client</a></p>`), "net/http")
	if !strings.Contains(md, "https://pkg.go.dev/net/http#Client") {
		t.Fatalf("relative anchor not rewritten: %q", md)
	}
}
