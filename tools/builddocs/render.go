package main

import (
	"fmt"
	"strings"
	"unicode"

	xhtml "golang.org/x/net/html"
)

func parseDocNodes(s string) []*xhtml.Node {
	if strings.TrimSpace(s) == "" {
		return nil
	}
	root, err := xhtml.Parse(strings.NewReader("<html><body>" + s + "</body></html>"))
	if err != nil {
		return nil
	}
	body := findElement(root, "body")
	if body == nil {
		return nil
	}
	var out []*xhtml.Node
	for c := body.FirstChild; c != nil; c = c.NextSibling {
		out = append(out, c)
	}
	return out
}

func findElement(n *xhtml.Node, tag string) *xhtml.Node {
	if n.Type == xhtml.ElementNode && n.Data == tag {
		return n
	}
	for c := n.FirstChild; c != nil; c = c.NextSibling {
		if found := findElement(c, tag); found != nil {
			return found
		}
	}
	return nil
}

func RenderMarkdown(nodes []*xhtml.Node) string {
	return renderMarkdown(nodes, "")
}

func RenderMarkdownForPkg(nodes []*xhtml.Node, pkg string) string {
	return renderMarkdown(nodes, pkg)
}

func renderMarkdown(nodes []*xhtml.Node, pkg string) string {
	var b strings.Builder
	for _, n := range nodes {
		renderBlock(&b, n, pkg)
	}
	return normalizeMarkdown(b.String())
}

func renderBlock(b *strings.Builder, n *xhtml.Node, pkg string) {
	if n.Type == xhtml.TextNode {
		b.WriteString(collapseSpace(n.Data))
		return
	}
	if n.Type != xhtml.ElementNode {
		return
	}
	switch n.Data {
	case "p":
		b.WriteString("\n\n")
		renderInlineChildren(b, n, pkg)
		b.WriteString("\n\n")
	case "pre":
		content := strings.TrimRight(nodeText(n), "\n")
		if content == "" {
			return
		}
		fence := fenceFor(content)
		b.WriteString("\n\n")
		b.WriteString(fence)
		b.WriteString(codeLanguage(n))
		b.WriteString("\n")
		b.WriteString(content)
		b.WriteString("\n")
		b.WriteString(fence)
		b.WriteString("\n\n")
	case "ul", "ol":
		b.WriteString("\n\n")
		item := 0
		for c := n.FirstChild; c != nil; c = c.NextSibling {
			if c.Type != xhtml.ElementNode || c.Data != "li" {
				continue
			}
			item++
			if n.Data == "ol" {
				fmt.Fprintf(b, "%d. ", item)
			} else {
				b.WriteString("- ")
			}
			renderInlineChildren(b, c, pkg)
			b.WriteString("\n")
		}
		b.WriteString("\n")
	case "h1", "h2", "h3", "h4", "h5", "h6":
		level := int(n.Data[1] - '0')
		b.WriteString("\n\n")
		b.WriteString(strings.Repeat("#", level))
		b.WriteString(" ")
		renderInlineChildren(b, n, pkg)
		b.WriteString("\n\n")
	case "div":
		for c := n.FirstChild; c != nil; c = c.NextSibling {
			renderBlock(b, c, pkg)
		}
	case "br":
		b.WriteString("\n")
	default:
		renderInlineChildren(b, n, pkg)
	}
}

func renderInlineChildren(b *strings.Builder, n *xhtml.Node, pkg string) {
	for c := n.FirstChild; c != nil; c = c.NextSibling {
		renderInline(b, c, pkg)
	}
}

func renderInline(b *strings.Builder, n *xhtml.Node, pkg string) {
	switch n.Type {
	case xhtml.TextNode:
		b.WriteString(collapseSpace(n.Data))
	case xhtml.ElementNode:
		switch n.Data {
		case "a":
			href := rewriteURL(attr(n, "href"), pkg)
			text := strings.TrimSpace(nodeText(n))
			if href == "" || text == "" {
				b.WriteString(text)
				return
			}
			b.WriteString("[")
			b.WriteString(text)
			b.WriteString("](")
			b.WriteString(href)
			b.WriteString(")")
		case "code":
			text := nodeText(n)
			if strings.Contains(text, "`") {
				b.WriteString("`` ")
				b.WriteString(text)
				b.WriteString(" ``")
			} else {
				b.WriteString("`")
				b.WriteString(text)
				b.WriteString("`")
			}
		case "b", "strong":
			b.WriteString("**")
			renderInlineChildren(b, n, pkg)
			b.WriteString("**")
		case "i", "em":
			b.WriteString("*")
			renderInlineChildren(b, n, pkg)
			b.WriteString("*")
		case "br":
			b.WriteString("\n")
		case "pre":
			renderBlock(b, n, pkg)
		default:
			renderInlineChildren(b, n, pkg)
		}
	}
}

func rewriteURL(href, pkg string) string {
	switch {
	case href == "":
		return ""
	case strings.HasPrefix(href, "http://"), strings.HasPrefix(href, "https://"):
		return href
	case strings.HasPrefix(href, "/pkg/"):
		p := strings.TrimPrefix(href, "/pkg/")
		p = strings.Replace(p, "/#", "#", 1)
		return "https://pkg.go.dev/" + p
	case strings.HasPrefix(href, "/src/"):
		rest := strings.TrimPrefix(href, "/src/")
		path, frag := rest, ""
		if i := strings.IndexByte(rest, '#'); i >= 0 {
			path, frag = rest[:i], rest[i:]
		}
		if i := strings.IndexByte(path, '?'); i >= 0 {
			path = path[:i]
		}
		return "https://github.com/golang/go/blob/go1.27.1/src/" + path + frag
	case strings.HasPrefix(href, "#"):
		if pkg != "" {
			return "https://pkg.go.dev/" + pkg + href
		}
		return href
	default:
		return ""
	}
}

func codeLanguage(n *xhtml.Node) string {
	lang := ""
	walk(n, func(c *xhtml.Node) {
		if lang != "" || c.Type != xhtml.ElementNode || c.Data != "code" {
			return
		}
		for _, f := range strings.Fields(attr(c, "class")) {
			if strings.HasPrefix(f, "language-") {
				lang = strings.TrimPrefix(f, "language-")
			}
		}
	})
	return lang
}

func fenceFor(content string) string {
	n := 3
	for strings.Contains(content, strings.Repeat("`", n)) {
		n++
	}
	return strings.Repeat("`", n)
}

func collapseSpace(s string) string {
	if s == "" {
		return ""
	}
	runes := []rune(s)
	var b strings.Builder
	if unicode.IsSpace(runes[0]) {
		b.WriteByte(' ')
	}
	space := false
	for _, r := range runes {
		if unicode.IsSpace(r) {
			space = true
			continue
		}
		if space && b.Len() > 0 && !strings.HasSuffix(b.String(), " ") {
			b.WriteByte(' ')
		}
		space = false
		b.WriteRune(r)
	}
	if space {
		b.WriteByte(' ')
	}
	if b.Len() == 0 && strings.TrimSpace(s) == "" {
		return " "
	}
	return b.String()
}

func normalizeMarkdown(s string) string {
	lines := strings.Split(strings.ReplaceAll(s, "\r\n", "\n"), "\n")
	var out []string
	inFence := false
	blank := 0
	for _, line := range lines {
		trimmed := strings.TrimRight(line, " \t")
		if strings.HasPrefix(strings.TrimSpace(trimmed), "```") {
			inFence = !inFence
		}
		if !inFence && strings.TrimSpace(trimmed) == "" {
			blank++
			if blank > 1 {
				continue
			}
		} else {
			blank = 0
		}
		out = append(out, trimmed)
	}
	return strings.TrimSpace(strings.Join(out, "\n"))
}
