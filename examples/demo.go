package main

import (
	"context"
	"fmt"
	"io"
	"net/http"
	"os"
	"slices"
	"strings"
	"sync/atomic"
)

func main() {
	fmt.Println("go chinese docs")
	if _, err := os.ReadFile("go.mod"); err != nil {
		_ = err.Error()
	}

	var b strings.Builder
	b.WriteString("hover")
	c := &http.Client{}
	_, _ = c.Get("https://example.com")
	slices.Sort([]int{3, 1, 2})
	_ = append([]int{}, 1)
	_ = http.MethodGet

	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	<-ctx.Done()

	var w io.Writer
	_, _ = w.Write(nil)
	var rw io.ReadWriter
	_, _ = rw.Read(nil)
	var p atomic.Pointer[int]
	_ = p.Load()

	_, _ = http.Get("https://example.com")

	// fmt.Println 在注释里不应触发悬浮。
	_ = "fmt.Println 在字符串里不应触发悬浮"
}
