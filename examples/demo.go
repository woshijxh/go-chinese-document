package main

import (
	"archive/zip"
	"context"
	"crypto/tls"
	"crypto/x509"
	"fmt"
	"io"
	"math/rand/v2"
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

	resp, err := http.Get("https://example.com")
	if err == nil {
		_ = resp.StatusCode
		_ = resp.Body
		_ = resp.Body.Close
		_ = resp.Header
	}
	req, _ := http.NewRequest("GET", "https://example.com", nil)
	_ = req.URL.Path
	_ = http.DefaultClient.Timeout
	_ = rand.Uint64()
	_ = http.Response{StatusCode: 200, Status: "OK"}

	var file *zip.File
	_ = file.Name
	_ = file.ModTime

	var rows []http.Cookie
	_ = rows[0].Name
	cookies := map[string]http.Cookie{}
	_ = cookies["x"].Name

	var cert *x509.Certificate
	_ = cert.Extensions[0].Id

	var cs tls.CipherSuite
	_ = cs.Name

	typeSwitch(http.DefaultClient)

	// fmt.Println 在注释里不应触发悬浮。
	_ = "fmt.Println 在字符串里不应触发悬浮"
}

func typeSwitch(x any) {
	switch v := x.(type) {
	case *http.Client:
		_ = v.Get
	case *http.Server:
		_ = v.ListenAndServe
	}
}
