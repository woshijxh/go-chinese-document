# Go 中文文档 OpenIDEA 插件 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 构建一个 OpenIDEA 的 Rust/WASM 插件，在 Go 标准库符号的 gopls 悬浮下方追加离线中文文档；同时用 Go 写一个构建期转换器，把固定的中文译本快照生成为静态 Rust 数据表。

**Architecture:** 构建期两段式：vendored HTML 快照 → Go 转换器（DOM 解析、Go AST 抽取、Markdown 渲染）→ `src/data/docs.rs` 静态表。运行期 Rust hover provider 单遍词法扫描 + 轻量接收者推断 + 二分查找，零 capability、零网络。

**Tech Stack:** Rust 2024 + `openidea-plugin` SDK v0.1.59 + `wasm32-wasip2`；Go 1.27 + `golang.org/x/net/html` + `go/parser`；OpenIDEA 0.1.59（插件 API 1.22）。

**Spec:** `docs/superpowers/specs/2026-12-12-go-chinese-document-design.md`

## Global Constraints

- OpenIDEA 0.1.59，插件 API `^1.22`；SDK 依赖 `openidea-plugin = { git = "https://github.com/l0ng-ai/openidea", tag = "v0.1.59" }`。
- 插件 id `dev.go-chinese-document`，版本 `0.1.0`，`wasm = "dist/plugin.wasm"`，`activation = ["on-language:go"]`，`[[contributes.providers]] kinds = ["hover"] languages = ["go"]`，不声明任何 capability。
- 数据快照：`SMILEWYH/go-docs-zh` commit `87fa9df8e0e3712bcc33e7248d60792333b016f4`，go1.27.1，181 个 `index.html`，合计 6,993,819 bytes，BSD-3（Go Authors）。上游 HTML 只作为数据解析，不执行任何上游脚本。
- 运行时不做网络、文件、项目访问；hover Markdown 自限 16 KiB（宿主上限 64 KiB）；文档超过 2 MiB 返回 `None`；编辑器 provider 预算 50 ms 软截止 / 500 ms 硬中断。
- 卡片正文中文；代码标识符保持英文；每条卡片必须带 pkg.go.dev 链接和“社区译本（非官方）”署名。
- 不主动 `git init`、commit 或 push；除非用户明确要求。每项任务以测试通过为完成标准。
- 任何 `cargo test` 之前，若 `src/data/docs.rs` 缺失或快照变更，先运行 `make data`。

## Review Focus

1. 光标在字符串、注释、raw string、rune 内 → 必须返回 `None`，不能弹出文档。Task 6 的 lexer 测试 + Task 10 的集成测试。
2. import 别名、局部变量遮蔽、点导入重名 → 必须解析到正确包或返回 `None`，不能显示错包文档。Task 8。
3. 接口方法（`ctx.Done()`、`err.Error()`、`io.ReadWriter.Read`）→ 必须能从接口声明提取并解析；内嵌接口要展开。Task 3 转换器 + Task 9 resolver。
4. 类型说明在声明 `<pre>` 之前，且标题后第一个 `<pre>` 可能是代码示例；`hdr-*` 小节和 `builtin` 的段落内 pre → 卡片正文不能为空或错位。Task 2。
5. 大文档、超长文档、卡片截断 → 不 panic、不超时、最终 Markdown ≤ 16 KiB。Task 7 卡片 + Task 10 hover。

---

### Task 1: 项目骨架与固定数据快照

**Files:**
- Create: `Cargo.toml`, `.gitignore`, `Makefile`, `plugin.toml`, `icon.svg`, `src/lib.rs`
- Create: `tools/builddocs/go.mod`, `tools/builddocs/snapshot_test.go`, `scripts/fetch-data.sh`
- Create: `third_party/go-docs-zh/{LICENSE,SOURCE.json,pkg/**/index.html}`

**Interfaces:**
- Consumes: 设计稿 §5.1、§6.1、§7。
- Produces: 项目目录结构；181 个 HTML 文件；`tools/builddocs` Go module；`Cargo.toml`（SDK tag、`unicode-ident`、release profile）；`plugin.toml`；Makefile 目标 `data`、`converter-test`、`test`、`build`、`check`、`link`、`pack`。

- [ ] **Step 1: 写快照测试**

`tools/builddocs/snapshot_test.go`：

```go
func TestSnapshot(t *testing.T) {
    root := filepath.Join("..", "..", "third_party", "go-docs-zh", "pkg")
    var files []string
    var total int64
    err := filepath.WalkDir(root, func(path string, d fs.DirEntry, err error) error {
        if err != nil { return err }
        if !d.IsDir() && d.Name() == "index.html" {
            info, _ := d.Info()
            files = append(files, path)
            total += info.Size()
        }
        return nil
    })
    if err != nil { t.Fatal(err) }
    if len(files) != 181 { t.Fatalf("files = %d, want 181", len(files)) }
    if total != 6993819 { t.Fatalf("bytes = %d, want 6993819", total) }
}
```

同时创建 `tools/builddocs/go.mod`（`module go-chinese-document/tools/builddocs`，`go 1.27`）。

- [ ] **Step 2: 运行测试确认失败**

Run: `cd tools/builddocs && go test ./... -run TestSnapshot -v`
Expected: FAIL，`third_party/go-docs-zh/pkg` 不存在。

- [ ] **Step 3: 写并运行数据抓取脚本**

`scripts/fetch-data.sh`：固定 `COMMIT=87fa9df8e0e3712bcc33e7248d60792333b016f4`；用
`https://api.github.com/repos/SMILEWYH/go-docs-zh/git/trees/$COMMIT?recursive=1`
列出 `_content/pkg/**/index.html`；逐个从
`https://cdn.jsdelivr.net/gh/SMILEWYH/go-docs-zh@$COMMIT/<path>`
下载到 `third_party/go-docs-zh/pkg/...`（去掉 `_content/` 前缀）；下载上游 `LICENSE`；写入 `SOURCE.json`（仓库、commit、快照 go1.27.1、文件数、总字节、抓取日期）。

Run: `bash scripts/fetch-data.sh`
Expected: 打印 `files=181 bytes=6993819`，退出码 0。

- [ ] **Step 4: 运行测试确认通过**

Run: `cd tools/builddocs && go test ./... -run TestSnapshot -v`
Expected: PASS。

- [ ] **Step 5: 写 Rust/清单/构建骨架**

- `Cargo.toml`：`[package] name = "go-chinese-document"`、`edition = "2024"`；`[lib] crate-type = ["cdylib", "rlib"]`；`openidea-plugin` git tag `v0.1.59`；`unicode-ident = "1"`；release profile `opt-level = "s"`, `lto = true`, `strip = true`, `codegen-units = 1`, `panic = "abort"`。
- `src/lib.rs`：先放 `pub fn placeholder() {}`，Task 6 再替换。
- `plugin.toml`：按 Global Constraints 的字段写全。
- `icon.svg`：简单 SVG，小于 16 KiB，不含脚本/外部引用。
- `Makefile`：`data`、`converter-test`、`test`（先 `data` 再 `cargo test`）、`build`、`check`、`link`、`pack`。
- `.gitignore`：`/target/`、`/dist/`、`/src/data/docs.rs`。

Run: `cargo metadata --no-deps --format-version 1 >/dev/null`
Expected: 退出码 0。

### Task 2: HTML 符号提取（函数/类型/方法/常量/变量）

**Files:**
- Create: `tools/builddocs/parse.go`, `tools/builddocs/parse_test.go`, `tools/builddocs/testdata/{function_h2,function_nested,type_with_sample,consts_vars}.html`
- Modify: `tools/builddocs/go.mod` / `go.sum`（`go get golang.org/x/net/html` 并 `go mod tidy`）

**Interfaces:**
- Produces（Go）:

```go
type Kind string
const (
    KindFunc Kind = "func"; KindMethod Kind = "method"; KindType Kind = "type"
    KindConst Kind = "const"; KindVar Kind = "var"; KindBuiltin Kind = "builtin"
)
type TypeRef struct { Pkg, Name string; Ptr bool }
type Entry struct {
    Key string; Kind Kind
    Sig, Doc, Pkg, Recv, Name, URL string
    Results []TypeRef
    VarType *TypeRef
}
func ParsePackage(pkg string, data []byte) ([]Entry, error)
func typeRefsFromResults(pkg, src string) []TypeRef
```

`ParsePackage` 在 `pkg == "builtin"` 时把 kind 设为 `KindBuiltin`，并只保留设计稿 §5.2 的预声明标识符白名单。

- [ ] **Step 1: 写 fixture 与失败测试**

fixture 覆盖：
- `function_h2.html`：`<h2 id="Println">func Println…</h2><pre>func Println(a ...any) (n int, err error)</pre><p>中文说明</p>`
- `function_nested.html`：`<h2 id="Response">type Response</h2><p>…</p><pre>type Response struct{}</pre><h3 id="Get">func Get</h3><pre>func Get(…) (resp *Response, err error)</pre><p>中文说明</p>`
- `type_with_sample.html`：`ServeMux` 的说明、代码示例 pre、`hdr-Patterns` 小节、随后才是 `type ServeMux struct` 声明 pre。
- `consts_vars.html`：`pkg-constants` / `pkg-variables` 各两个 pre，含前置注释和尾随注释；包含 `var DefaultClient = &Client{}`。
- `builtin.html`：`<h2 id="append">func append…</h2>`、`<h2 id="error">type error</h2><p>…<pre>type error interface { Error() string }</pre></p>`，以及一个应被白名单排除的 `Type` 占位符。

测试断言：
- `ParsePackage("fmt", fixture)` 产生 `fmt||Println`，`Kind == KindFunc`，`Sig` 是签名，`Doc` 含中文。
- `net/http||Get` 的 `Kind == KindFunc`（不是 method），`Results == [{net/http Response true}, {builtin error false}]`。
- `net/http||ServeMux` 的 `Kind == KindType`，`Sig` 以 `type ServeMux` 开头，`Doc` 包含代码示例和 `Patterns` 小节，且不包含声明 pre。
- `net/http||MethodGet` 的 `Sig` 为 `const MethodGet = "GET"`，`Doc` 含尾随注释；`net/http||DefaultClient` 的 `VarType` 为 `{net/http Client true}`。
- `builtin||append` 的 `Kind == KindBuiltin`；`builtin|error|Error` 存在；`builtin||Type` 被白名单排除。

先运行 `cd tools/builddocs && go get golang.org/x/net/html && go mod tidy`。

Run: `cd tools/builddocs && go test ./... -run TestParse -v`
Expected: FAIL（`ParsePackage` 未定义）。

- [ ] **Step 2: 实现 `ParsePackage`**

要点：
- `html.Parse` 后深度优先遍历带 `id` 的 `h2`/`h3`；跳过 `pkg-*`（除 const/vars）、`hdr-*`、`pkg-subdirectories` 等章节标题。
- 用签名 `<pre>` 的首个关键字分类：`func (` → method，`func ` → 包级函数，`type ` → 类型；标题文本作为回退。方法 id 含 `.` 时 recv/name 拆分。
- 类型：从标题向后收集正文节点，直到 `type <Name>` 开头的 `<pre>` 或下一个符号标题；该 pre 作为 sig；正文排除声明 pre 和示例节点；`hdr-*` 作为正文小标题保留。
- 函数/方法：签名 pre 紧随标题；正文从签名 pre 后到下一个符号标题。
- const/var：每个 pre 用 `go/parser` 解析（补 `package p`），按 span id 匹配 `ValueSpec`；变量取名字前注释，常量取尾随注释，回退到分组说明。
- 示例：`div[id^=example_]` 提取 `textarea.code` 和 `div.output pre`，最多 2 个。
- URL：`https://pkg.go.dev/<pkg>#<Name>`，方法用 `#<Recv>.<Name>`。
- builtin：`pkg == "builtin"` 时 kind 用 `KindBuiltin`，按白名单过滤预声明标识符，排除 `Type`/`Type1` 等占位符。
- 返回按 `Key` 升序排序的 entries。

- [ ] **Step 3: 运行测试确认通过**

Run: `cd tools/builddocs && go test ./... -run TestParse -v`
Expected: PASS。

### Task 3: 接口方法、内嵌展开与 TypeRef

**Files:**
- Create: `tools/builddocs/interfaces.go`, `tools/builddocs/interfaces_test.go`, `tools/builddocs/testdata/interface.html`, `tools/builddocs/testdata/type_refs.html`
- Modify: `tools/builddocs/parse.go`

**Interfaces:**
- Produces（Go）：

```go
func extractInterfaceMethods(pkg, typeName, src string) ([]Entry, []embedRef, error)
func expandInterfaceEmbeds(entries []Entry) []Entry
```

复用 Task 2 的 `typeRefsFromResults`。

- [ ] **Step 1: 写失败测试**

fixture 包含：
- `type Handler interface { ServeHTTP(ResponseWriter, *Request) }`，方法前有中文注释。
- `type Reader interface { Read(p []byte) (n int, err error) }`、`type Writer interface { Write(p []byte) (n int, err error) }`、`type ReadWriter interface { Reader; Writer }`。
- 循环内嵌 `type A interface { B }; type B interface { A }`。
- `builtin` 的 `type error interface { Error() string }`。
- 函数结果 `(*Response, error)`、变量 `&Client{}`、泛型 `Pointer[T]`。

断言：
- `pkg|Handler|ServeHTTP` 存在，sig 为 `func (Handler) ServeHTTP(...)`，doc 含中文。
- `pkg|ReadWriter|Read` 与 `pkg|ReadWriter|Write` 由 `Reader`/`Writer` 展开而来，循环 fixture 不挂起。
- `builtin|error|Error` 可从 builtin 的 `type error interface { Error() string }` 提取。
- 结果 TypeRef：`{net/http Response true}`、`{builtin error false}`；变量 `{net/http Client true}`；泛型 `Pointer[T]` → `{sync/atomic Pointer false}`。

Run: `cd tools/builddocs && go test ./... -run TestInterface -v`
Expected: FAIL。

- [ ] **Step 2: 实现接口提取与展开**

要点：
- 用 `go/parser.ParseComments` 解析 `package p\n` + 类型 pre 文本；取 `*ast.InterfaceType`。
- 直接方法：`field.Names[0].Name` + `field.Type.(*ast.FuncType)`；前置注释 `field.Doc`；合成 `func (X) Method(...)`；结果 TypeRef。
- 内嵌：`field.Names == nil` 时记录 `*ast.Ident` 或 `*ast.SelectorExpr`；同包未限定用当前 pkg，限定类型用 HTML anchor 解析出的包路径。
- 两遍：先收集所有接口的 direct methods + embeds，再 DFS 展开（visited 集合）；解析不到的外部接口跳过。

- [ ] **Step 3: 运行测试确认通过**

Run: `cd tools/builddocs && go test ./... -run TestInterface -v`
Expected: PASS。

### Task 4: Markdown 渲染与 Rust 表生成

**Files:**
- Create: `tools/builddocs/render.go`, `tools/builddocs/render_test.go`, `tools/builddocs/generate.go`, `tools/builddocs/generate_test.go`, `tools/builddocs/testdata/doc_fragment.html`

**Interfaces:**
- Produces（Go）：

```go
func RenderMarkdown(nodes []*html.Node) string
func GenerateRust(entries []Entry, goVersion, sourceCommit string) string
func rustQuote(s string) string
```

- [ ] **Step 1: 写 Markdown 失败测试**

输入包含 `<p>`、`<pre>`、`<code>`、`<a href="/pkg/io/#Writer">`、`<a href="/src/fmt/print.go?s=1:2#L296">`、`<ul><li>`、`<span class="comment">`。
断言：
- 段落、围栏代码块、行内代码、列表正确。
- `/pkg/io/#Writer` → `https://pkg.go.dev/io#Writer`。
- `/src/fmt/print.go?s=1:2#L296` → `https://github.com/golang/go/blob/go1.27.1/src/fmt/print.go#L296`。
- 代码内容含 ``` 时围栏自动加长。
- 示例 `div.toggle` 被跳过。

Run: `cd tools/builddocs && go test ./... -run TestRender -v`
Expected: FAIL。

- [ ] **Step 2: 实现 `RenderMarkdown`**

自写递归渲染器，覆盖设计稿 §5.3 的标签；未知标签递归取文本；链接不可解析时保留文字、丢弃链接。

- [ ] **Step 3: 写生成器失败测试**

断言 `GenerateRust` 输出：
- 以 `// @generated` 开头，包含 `use super::{Entry, Kind, TypeRef};`。
- `ENTRIES` 按 key 升序；`GO_VERSION`、`SOURCE_COMMIT` 常量存在。
- 字符串正确转义 `"`、`\`、换行、制表符、控制字符。
- `Kind` 映射为 `Kind::Func` / `Kind::Method` / `Kind::Type` / `Kind::Const` / `Kind::Var` / `Kind::Builtin`。

Run: `cd tools/builddocs && go test ./... -run TestGenerate -v`
Expected: FAIL。

- [ ] **Step 4: 实现 `GenerateRust` 与 `rustQuote`，运行测试**

Run: `cd tools/builddocs && go test ./... -run 'TestRender|TestGenerate' -v`
Expected: PASS。

### Task 5: 全量生成与验收

**Files:**
- Create: `tools/builddocs/main.go`, `tools/builddocs/full_test.go`
- Modify: `Makefile`

**Interfaces:**
- Produces: `go run . -source <dir> -out <file>`；`src/data/docs.rs`；`make data`。

- [ ] **Step 1: 写全量快照测试**

`full_test.go` 遍历 `../../third_party/go-docs-zh/pkg/**/index.html`，解析全部包并断言：
- 包数 181；entries 数 > 3000。
- 以下 key 存在：`fmt||Println`、`os||ReadFile`、`strings|Builder|WriteString`、`net/http|Client|Get`、`net/http||Get`、`net/http||MethodGet`、`os||Stdin`、`slices||Sort`、`builtin||append`、`context|Context|Done`、`builtin|error|Error`、`net/http|Handler|ServeHTTP`、`io|ReadWriter|Read`、`sync/atomic|Pointer|Load`。
- 每个 entry 的 `Sig`、`Doc` 非空；`URL` 以 `https://pkg.go.dev/` 开头；key 严格升序。

Run: `cd tools/builddocs && go test ./... -run TestFullSnapshot -v`
Expected: FAIL（缺少 `main.go` 的共享函数或数据缺口），修到 PASS。

- [ ] **Step 2: 实现 CLI**

`main.go`：`flag.String("source", "", ...)`、`flag.String("out", "", ...)`；遍历 `source/pkg`，解析、排序、生成、写文件；打印 `packages=%d entries=%d bytes=%d`；缺参数退出码 2。

- [ ] **Step 3: 生成并验证**

Run: `make data`
Expected: 打印包数/条目数/输出字节；`src/data/docs.rs` 存在。

Run: `cd tools/builddocs && go test ./... -v`
Expected: PASS。

### Task 6: Rust 词法与 import 解析

**Files:**
- Create: `src/hover/mod.rs`, `src/hover/lexer.rs`, `src/hover/imports.rs`
- Modify: `src/lib.rs`（`mod hover;`，移除 placeholder）

**Interfaces:**
- Produces（Rust）：

```rust
pub enum TokenKind { Ident, Str, Dot, LParen, RParen, LBrace, RBrace, LBracket, RBracket, Comma, Assign, Define, Colon, Star, Amp, Else }
pub struct Token<'a> { pub text: &'a str, pub start: usize, pub end: usize, pub kind: TokenKind }
pub struct Lexed<'a> { pub tokens: Vec<Token<'a>>, pub skipped: Vec<(usize, usize)> }
pub fn lex(text: &str) -> Lexed<'_>;
impl<'a> Lexed<'a> {
    pub fn identifier_at(&self, at: usize) -> Option<usize>;
    pub fn in_skipped(&self, at: usize) -> bool;
}
pub struct Import { pub alias: String, pub path: String }
pub fn parse(lexed: &Lexed<'_>) -> Vec<Import>;
pub fn package_path<'a>(imports: &'a [Import], alias: &str) -> Option<&'a str>;
```

- [ ] **Step 1: 写 lexer 失败测试**

断言：
- `lex("fmt.Println(\"hi // not comment\")")` 的 ident 为 `fmt`、`Println`；字符串内容在 `skipped` 内。
- raw string、rune、行注释、块注释都被跳过；`//` 在字符串内不产生注释。
- 中文标识符 `变量` 识别为 Ident。
- `1.5` 不产生 `Ident Dot Ident` 序列。
- `:=` 为 `Define`，`=` 为 `Assign`。
- `identifier_at` 在词首、词中、词尾（`at == end`）都命中；空白/跳过区返回 None。

Run: `cargo test hover::lexer -v`
Expected: FAIL（模块/函数未定义）。

- [ ] **Step 2: 实现 lexer**

单遍扫描；用 `unicode-ident` 判断标识符；数字字面量整体消费为 `Else`；字符串/注释/rune 区间写入 `skipped`。`identifier_at` 用二分或线性查找 Ident token，半开区间 + 词尾规则。

- [ ] **Step 3: 写 import 失败测试**

断言：
- `import "fmt"` → `{fmt, fmt}`。
- `import f "fmt"` → `{f, fmt}`。
- `import ( "fmt"; h "net/http"; . "strings"; _ "os" )` → 四个 Import，`.`/`_` 保留。
- `net/http` 默认别名 `http`；`go/types` 默认别名 `types`。
- `package_path(imports, "h") == Some("net/http")`。

Run: `cargo test hover::imports -v`
Expected: FAIL。

- [ ] **Step 4: 实现 import 解析并运行测试**

支持单条/分组/别名/点/空导入；字符串去引号并处理 `\"`、`\\`；默认别名取路径最后一段。

Run: `cargo test hover::lexer -v && cargo test hover::imports -v`
Expected: PASS。

### Task 7: Rust 数据模块与卡片

**Files:**
- Create: `src/data/mod.rs`, `src/hover/card.rs`
- Modify: `src/lib.rs`（`mod data;`）、`src/hover/mod.rs`（`pub mod card;`）

**Interfaces:**
- Consumes: `src/data/docs.rs`（Task 5 生成）。
- Produces（Rust）：

```rust
pub enum Kind { Func, Method, Type, Const, Var, Builtin }
pub struct TypeRef { pub pkg: &'static str, pub name: &'static str, pub ptr: bool }
pub struct Entry {
    pub key: &'static str, pub kind: Kind, pub sig: &'static str,
    pub doc: &'static str, pub pkg: &'static str, pub recv: &'static str,
    pub name: &'static str, pub results: &'static [TypeRef],
    pub var_type: Option<TypeRef>, pub url: &'static str,
}
pub fn find(pkg: &str, recv: &str, name: &str) -> Option<&'static Entry>;
pub fn builtin(name: &str) -> Option<&'static Entry>;
pub fn card::render(entry: &Entry) -> String;
```

- [ ] **Step 1: 写数据模块**

`src/data/mod.rs` 定义类型，`mod docs; pub use docs::{ENTRIES, GO_VERSION, SOURCE_COMMIT};`；`find` 用 `format!("{pkg}|{recv}|{name}")` + `binary_search_by`。`builtin(name)` 等价于 `find("builtin", "", name)`。

- [ ] **Step 2: 写数据/卡片失败测试**

断言：
- `find("fmt", "", "Println")` 命中，`kind == Kind::Func`，doc 含中文。
- `find("net/http", "Client", "Get")`、`find("net/http", "", "MethodGet")`、`find("sync/atomic", "Pointer", "Load")` 命中。
- `builtin("append")`、`find("builtin", "error", "Error")` 命中。
- 未知 key 返回 None。
- `card::render(fmt.Println)` 包含 `**Go 1.27.1 标准库 · fmt · 函数**`、```go 代码块、中文正文、`https://pkg.go.dev/fmt#Println`、`SMILEWYH/go-docs-zh`。
- `card::render(builtin("append"))` 的 header 为 `**Go 1.27.1 · 内置 · append**`。
- 构造 20 KiB doc 的 `Entry`，render 结果 ≤ 16 KiB（含 footer），且保留“完整文档”链接。

Run: `make data && cargo test data:: -v && cargo test hover::card -v`
Expected: FAIL（card 未定义），实现后 PASS。

- [ ] **Step 3: 实现 `card::render`**

格式：header → ```go sig → `---` → doc → `---` → `[完整文档](url) · 译文：[社区译本（非官方）](...)`。builtin 的 header 用 `**Go {GO_VERSION} · 内置 · {name}**`。按 UTF-8 边界截断，保留 footer。

### Task 8: Rust 包级解析

**Files:**
- Create: `src/hover/resolve.rs`
- Modify: `src/hover/mod.rs`

**Interfaces:**
- Produces（Rust）：

```rust
pub fn resolve(lexed: &Lexed<'_>, imports: &[Import], at: usize) -> Option<&'static Entry>;
```

- [ ] **Step 1: 写失败测试**

源码片段 + 光标定位助手（`text::position`）：
- `fmt.Println` → `fmt||Println`。
- `import f "fmt"; f.Println` → 命中。
- `import . "fmt"; Println` → 命中。
- 点导入两个包都有同名符号 → None。
- `fmt := struct{ Println func() }{}; fmt.Println` → None（局部遮蔽，不能当包名）。
- `append` → `builtin||append`。
- `http.MethodGet` → `net/http||MethodGet`。
- `foo.Bar`（无 import）→ None。
- 光标在字符串/注释内 → None。

Run: `make data && cargo test hover::resolve -v`
Expected: FAIL。

- [ ] **Step 2: 实现包级解析**

取光标 ident token；前一个非空白 token 不是 Dot 时查 builtin，再查点导入；是 Dot 时取前一个 Ident 作为 alias；alias 命中 import → `find(pkg, "", name)`；局部声明优先于 import alias。方法先返回 None（Task 9 补）。

- [ ] **Step 3: 运行测试确认通过**

Run: `cargo test hover::resolve -v`
Expected: PASS。

### Task 9: Rust 接收者推断

**Files:**
- Modify: `src/hover/resolve.rs`

**Interfaces:**
- Produces: `resolve` 对方法调用的完整支持；内部 helper 由实现者决定。

- [ ] **Step 1: 写失败测试**

- `var b strings.Builder; b.WriteString` → `strings|Builder|WriteString`。
- `b := &strings.Builder{}; b.WriteString`；`b := new(strings.Builder); b.WriteString`。
- `func f(c *http.Client) { c.Get }` → `net/http|Client|Get`。
- `http.DefaultClient.Get` → 包级变量 TypeRef。
- `resp, err := http.Get(url); err.Error()` → `builtin|error|Error`。
- `ctx, cancel := context.WithCancel(...); ctx.Done()` → `context|Context|Done`。
- `var w io.Writer; w.Write` → `io|Writer|Write`。
- `v, ok := x.(*http.Client); v.Get` → 命中。
- `var p atomic.Pointer[int]; p.Load()` → `sync/atomic|Pointer|Load`。
- `var rw io.ReadWriter; rw.Read` → 展开的 `io|ReadWriter|Read`。
- `resp.Body.Close` → None（字段/链式）。
- `switch v := x.(type) { case *http.Client: v.Get }` → None。
- `xs[0].Method` → None（切片索引）。

Run: `make data && cargo test hover::resolve -v`
Expected: FAIL。

- [ ] **Step 2: 实现接收者推断**

要点：
- 变量声明/赋值：向前找最近一次 `var x T`、`var x = E`、`var x T = E`、`x := E`、`x = E`；多赋值按 LHS 位置取 RHS 结果。
- 函数参数：找到包含光标的 `func` 参数列表，按名字取类型。
- 包级变量：查 `find(pkg, "", name)` 的 `var_type`。
- 表达式推断：`pkg.Type{}`、`&pkg.Type{}`、`new(pkg.Type)`、`pkg.Func(...)`（多结果按位置）、`pkg.Var`、`pkg.Type(x)`、类型断言 `x.(*T)`、泛型 `pkg.Generic[T]`（去类型实参）、本地变量递归（深度 ≤ 4）、`&x`/`*x`。
- 方法查找：`find(pkg, recv, name)`；recv 用基础类型，函数结果 TypeRef 已带 pkg；字段/索引/类型 switch 返回 None。

- [ ] **Step 3: 运行测试确认通过**

Run: `cargo test hover::resolve -v`
Expected: PASS。

### Task 10: 插件接线与 hover 集成

**Files:**
- Modify: `src/lib.rs`, `src/hover/mod.rs`
- Create: `examples/demo.go`

**Interfaces:**
- Produces（Rust）：

```rust
pub struct GoChineseDocument;
impl HoverProvider for GoChineseDocument { fn hover(&mut self, doc: &Document, at: Position) -> Option<Hover>; }
register_plugin!(GoChineseDocument, hover);
pub fn hover::hover(doc: &Document, at: Position) -> Option<Hover>;
```

- [ ] **Step 1: 写集成失败测试**

`GoChineseDocument::default().hover(&doc, pos)`：
- Go 文档中的 `fmt.Println` → Some，Markdown 含中文和签名；`range` 为标识符范围。
- `language = "markdown"` → None。
- `language = "go"`、`path = "/x/go.mod"` → None（扩展名检查）。
- 路径为空的无标题文档 → 仍处理。
- `text.len() > 2 MiB` → None。
- 字符串/注释内 → None。

Run: `make data && cargo test hover::hover -v`
Expected: FAIL。

- [ ] **Step 2: 实现 `hover::hover` 与插件入口**

流程：语言/路径/大小检查 → `text::offset` → `lex` → 跳过区检查 → `imports::parse` → `resolve` → `card::render` → `Hover::new(md).range(text::position(...))`。`lib.rs` 用 `register_plugin!(GoChineseDocument, hover)`。

- [ ] **Step 3: 运行全部 Rust 测试**

Run: `make data && cargo test`
Expected: 全部 PASS。

### Task 11: 构建、check、link 与真机验证

**Files:**
- Modify: 无（验证任务）；可新增 `examples/demo.go` 的验收用例。

- [ ] **Step 1: 安装工具链**

Run:
```sh
rustup target add wasm32-wasip2
cargo install --locked --git https://github.com/l0ng-ai/openidea --tag v0.1.59 ide-host --bin openidea-plugin
```
Expected: `openidea-plugin --version` 打印版本与 API。

- [ ] **Step 2: 构建与校验**

Run: `make data && openidea-plugin build`
Expected: 末尾 `ok`；打印组件大小、API 1.22、`contributes 1 × providers`、无 capability。

Run: `openidea-plugin check`
Expected: `ok`。

- [ ] **Step 3: 链接到 IDE**

Run: `openidea-plugin link`
Expected: 当前目录写入插件目录的 `links.json`；`openidea-plugin links` 列出该目录。

- [ ] **Step 4: 真机悬停验证**

在 OpenIDEA 打开 `examples/demo.go`，重新加载插件，逐项检查：
- `fmt.Println`、`os.ReadFile`、`strings.Builder.WriteString`、`http.Client.Get`、`slices.Sort`、`append`、`http.MethodGet` 出现中文卡片。
- `ctx.Done()`、`err.Error()`、`io.ReadWriter.Read` 出现中文卡片。
- gopls 英文悬浮保留，中文在下方。
- 字符串/注释内不出现卡片。
- 无中文数据的符号不产生空卡片。
- 断网后重复以上检查仍可用。

Expected: 全部符合；若有失败，记录插件日志与 p95 延迟，回到对应任务修复。

### Task 12: 打包、CI 与文档

**Files:**
- Create: `.github/workflows/build.yml`, `README.md`, `NOTICE.md`, `LICENSE`

- [ ] **Step 1: 打包并校验**

Run: `openidea-plugin pack`
Expected: 生成 `dev.go-chinese-document-0.1.0.oiplugin`；`openidea-plugin check dev.go-chinese-document-0.1.0.oiplugin` 输出 `ok`；包内包含 `LICENSE`、`NOTICE.md`、`README.md`。

- [ ] **Step 2: 写 CI workflow**

GitHub Actions：`workflow_dispatch` 和 `v*` tag 触发；checkout → setup Go 1.27 → Rust stable + `wasm32-wasip2` → 安装 `openidea-plugin` tag `v0.1.59` → `make data` → `cd tools/builddocs && go test ./...` → `cargo test` → `openidea-plugin build` → `openidea-plugin pack` → 上传 `.oiplugin` artifact。不创建 Release/不推送。

- [ ] **Step 3: 写 README / NOTICE / LICENSE**

README：安装、开发命令、真机验证清单、已知限制、数据来源与署名。
NOTICE：Go Authors BSD-3、`SMILEWYH/go-docs-zh` commit、非官方译本声明、pkg.go.dev 链接。
LICENSE：代码 MIT。

- [ ] **Step 4: 本地复跑 CI 命令**

Run: `make data && cd tools/builddocs && go test ./... && cd ../.. && cargo test && openidea-plugin build && openidea-plugin pack`
Expected: 全部成功，`.oiplugin` 生成。
