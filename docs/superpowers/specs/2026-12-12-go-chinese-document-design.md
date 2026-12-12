# Go 中文文档 OpenIDEA 插件 — 设计

日期：2026-12-12
状态：待确认（设计稿）
项目路径：`~/Code/go-chinese-document`

## 1. 背景与目标

用户日常写 Go，英语阅读吃力。现有的 PHP 中文文档插件（`chinese-php-document-openidea`）在 OpenIDEA 中把离线中文文档追加到语言服务器的悬浮提示下方。本项目为 Go 复刻同样的体验：在 Go 标准库符号上悬浮时，于 gopls 英文悬浮下方追加中文卡片。

目标用户：使用 OpenIDEA 写 Go、英语不好的开发者。

成功标准：

1. 在 OpenIDEA 0.1.59 中打开 `.go` 文件，悬停 `fmt.Println`、`os.ReadFile`、`strings.Builder.WriteString`、`http.Client.Get`、`slices.Sort`、`append`、`http.MethodGet` 能看到中文卡片。
2. gopls 原有英文悬浮保留；插件内容追加在下方。
3. 字符串、注释、raw string 内不触发；没有中文数据的符号返回空，不产生噪音。
4. 插件零 capability、不联网、不读项目文件；完全离线可用。
5. `cargo test`、`openidea-plugin check` 通过；可打成 `.oiplugin` 分享。

## 2. 范围

### 做

- OpenIDEA 0.1.59（插件 API 1.22）的代码插件，WebAssembly 组件。
- Go 1.27.1 快照的 180 个公开标准库包 + builtin。
- 覆盖函数、类型、方法、常量、变量、内置函数/类型/常量。
- 悬停卡片：签名 + 中文正文 + 示例（有则显示）+ 来源链接。
- 数据在构建时生成并静态嵌入；运行时二分查找。
- 本地 `link` 开发；CI 打包 `.oiplugin`。

### 不做（v1）

- 第三方模块、项目自有代码、`go` 命令文档的翻译。
- 字段悬浮（`resp.StatusCode`）、链式字段方法（`resp.Body.Close`）。
- 类型 switch 的逐 case 推断（`switch v := x.(type)`）；单次类型断言 `v, ok := x.(*T)` 支持。
- 补全、跳转、诊断、签名提示等其他 provider。
- 隐藏 gopls 悬浮的开关、设置页、命令（这些需要 `project.write`，高风险）。
- 运行时联网翻译或按需下载数据。
- Go 1.27.1 之后新增 API 的中文（gopls 英文仍正常显示）。
- 生成式翻译或润色译文；只做 HTML → Markdown 的结构转换。

## 3. 约束与事实

- OpenIDEA 插件是 WebAssembly component（WASI preview 2），由 wasmtime 运行。编辑器 provider 预算：50 ms 软截止、500 ms 硬中断；hover Markdown ≤ 64 KiB；线性内存 256 MiB。
- 本机已安装 OpenIDEA 0.1.59；该版本 WIT 为 `openidea:plugin@1.22.0`。
- OpenIDEA 的语言 id：普通 `.go` 文件是 `go`；`go.mod` 和 `go.work` 分别是 `go.mod`、`go.work`，不会命中本插件的 provider。
- 官方 SDK 只有 Rust：`openidea-plugin`，仓库 `l0ng-ai/openidea` tag `v0.1.59`，路径 `sdk/rust/openidea-plugin`。`register_plugin!(T, hover)` 导出 hover provider。
- hover 契约：输入当前文档全文和 0-based 行 / UTF-16 列，返回追加到语言服务器悬浮下方的 Markdown；无法定位返回 `None`。
- 数据源：`SMILEWYH/go-docs-zh`，commit `87fa9df8e0e3712bcc33e7248d60792333b016f4`，快照 `go1.27.1`。`_content/pkg/` 下共 181 个 `index.html`（180 个公开包 + builtin），合计 6.67 MiB。仓库 LICENSE 为 Go 的 BSD-3（Copyright 2009 The Go Authors）。单 commit、个人译本、非官方。
- 设计假设：用户的 Go 项目使用 1.27.x；更老或更新版本的标准库 API 以 1.27.1 快照为准。

## 4. 总体方案

```
third_party/go-docs-zh/  （vendored HTML，固定 commit）
        │
        ▼
tools/builddocs（Go）──解析 / 剪裁 / HTML→Markdown──▶ src/data/docs.rs（静态表）
                                                          │
                                                          ▼
Rust plugin（openidea-plugin SDK）── hover provider ──▶ OpenIDEA
```

- 插件本体用 Rust，零 capability，只导出 hover。
- 构建工具用 Go：解析和转换都在构建期完成，运行时零 HTML/JSON 解析。
- 译文 HTML 随仓库 vendored，构建不需要联网，源可审计。

## 5. 数据管线

### 5.1 固定与落盘

- 把上游 `_content/pkg/` 下的 181 个 `index.html`、上游 `LICENSE` 放进 `third_party/go-docs-zh/`。
- 增加 `third_party/go-docs-zh/SOURCE.json`：仓库 URL、commit SHA、快照 Go 版本、抓取日期、整包 SHA-256。
- 不执行上游任何脚本；HTML 只作为数据解析。

### 5.2 解析

Go 工具 `tools/builddocs`：

- 用 `golang.org/x/net/html` 解析 DOM。
- 包路径来自相对路径：`_content/pkg/net/http/index.html` → `net/http`；`_content/pkg/builtin/index.html` → `builtin`。
- 扫描所有带 `id` 的 `h2`/`h3`，按**签名 `<pre>` 的首个关键字**分类：`func (` = 方法、`func ` = 包级函数、`type ` = 类型。标题文本作为回退；绝不能用标题层级判断，因为：
  - `fmt.Println`、`os.ReadFile`、`slices.Sort`、`builtin.append` 是 `<h2>`。
  - pkg.go.dev 会把返回某类型的包级函数嵌套在该类型的 `h2` 下面、用 `<h3 id="Get">` 表示（如 `net/http` 的 `Get`、`FileServer`），它们仍是包级函数。
  - 方法用 `<h3 id="Type.Method">`，签名以 `func (` 开头；recv 为点号前，name 为点号后。
- 类型的说明文字在类型声明 `<pre>` **之前**，签名 pre 不一定紧跟标题：
  - 从标题后开始收集正文（段落、`hdr-*` 小节、代码示例），直到遇到以 `type <Name>` 开头的 `<pre>` 或下一个符号标题。
  - 标题后的第一个 `<pre>` 可能是代码示例（如 `http.ServeMux` 的 `[METHOD ][HOST]/[PATH]`），要扫描到真正的类型声明 pre。
  - 类型卡片的 sig 用该声明 pre（截断 4 KiB）；正文收集标题到下一个符号标题之间的所有内容，排除该声明 pre 和示例节点（`builtin` 类型的 pre 可能嵌在说明段落里，正文可能跨 pre 前后）。`hdr-*` 不是符号，但内容是类型文档的一部分，要保留并在 Markdown 中渲染为小标题。
- 函数/方法：签名 pre 紧随标题；正文从签名 pre 之后到下一个符号标题；`hdr-*` 小节的内容同样保留。
- `id="pkg-constants"` / `id="pkg-variables"`：区块内可能有多个 `<pre>`：
  - 分组说明取 pre 之前的段落；每个带 `id` 的 `<span>` 是一个符号。
  - 变量：取名字前面的注释 span 作为该变量说明；没有则用分组说明。
  - 常量：取同一行/紧随的注释 span（尾随注释）作为说明；没有则用分组说明。
  - sig 为该项声明（`const Name = …` / `var Name = …` 或 `var Name Type`）。组 pre 用 `go/parser` 解析后按名字匹配 `ValueSpec`，不要用字符串截断。
- 接口方法：接口的方法没有独立 `<h3>`，中文说明在 `type X interface { … }` 声明 pre 里，以逐行注释出现。需要第二条提取路径：
  - 解析接口 pre，对每个方法取签名和前置注释，合成 sig `func (X) Method(…) …`，生成 `pkg|X|Method` 条目和返回值 TypeRef。
  - 内嵌接口（`type ReadWriter interface { Reader; Writer }`）在构建期递归展开，把被嵌入接口的方法复制到当前接口（循环安全）；解析不到的外部接口跳过。
  - builtin 的 `error` 接口同样处理，得到 `builtin|error|Error`。
- builtin 页同构。只收预声明标识符白名单：`bool`、`byte`、`comparable`、`complex64`、`complex128`、`error`、`float32`、`float64`、`int`、`int8`、`int16`、`int32`、`int64`、`rune`、`string`、`uint`、`uint8`、`uint16`、`uint32`、`uint64`、`uintptr`、`any`、`append`、`cap`、`clear`、`close`、`complex`、`copy`、`delete`、`imag`、`len`、`make`、`max`、`min`、`new`、`panic`、`print`、`println`、`real`、`recover`、`true`、`false`、`iota`、`nil`。排除签名占位符（`Type`、`Type1`、`IntegerType` 等）。
- 文档片段：`div.toggle` 示例节点跳过，单独处理。
- 示例：`div[id^=example_]` 里的 `textarea.code` 提取代码，`div.output pre` 提取输出；每个符号最多 2 个示例，示例长度计入单条上限。
- 签名与类型引用：
  - 用 `go/parser` 解析签名文本（补 `package p` 前缀），提取参数与返回值类型；如果 pre 是分组声明（`type ( … )` / `const ( … )`），按 `id` 匹配对应的 `TypeSpec`/`ValueSpec`。
  - HTML 签名里的 `<a href="/pkg/<path>/#Type">` 用于把类型限定到真实包路径；同包未限定类型用当前包路径。
  - 生成 `TypeRef { pkg, name, ptr }`；slice/map/func/interface 等复合类型不生成 TypeRef；具名泛型类型 `pkg.Type[A, B]` 生成基础类型 `{pkg, Type}`（去掉类型实参）。
  - 变量声明同样提取 TypeRef：`var DefaultClient = &Client{}` → `{pkg:"net/http", name:"Client", ptr:true}`；`var Stdin = NewFile(...)` 若同包函数结果可解析，取第一个结果，否则留空。

### 5.3 Markdown 转换

自写一个覆盖已知标签的递归渲染器（不引入转换库）：

- `p` → 段落；`pre` → 围栏代码块；`code` → 行内代码；`a` → `[text](absolute)`；`ul/ol/li` → 列表；`b/i/em/strong` → 文本或强调；`span.comment` → 原样文本；其余标签递归取文本。
- 代码围栏至少 3 个反引号；内容里出现更长的围栏时自动加长。
- 链接重写：
  - `/pkg/<path>/#X` → `https://pkg.go.dev/<path>#X`
  - `/src/<file>?…#L<n>` → `https://github.com/golang/go/blob/go1.27.1/src/<file>#L<n>`
  - 其他相对链接转到 `https://pkg.go.dev/...`；无法确定的直接丢弃文本链接，不产生坏链接。
- 每条 Markdown 上限 16 KiB；超长时截断正文并保留“查看完整文档”链接。
- 数据表按 key 排序；key = `pkg|recv|name`。builtin 的 pkg 为 `builtin`，recv 为空。

### 5.4 生成 Rust 表

`src/data/docs.rs`（由 `make data` 生成）：

```rust
pub struct TypeRef { pub pkg: &'static str, pub name: &'static str, pub ptr: bool }

pub enum Kind { Func, Method, Type, Const, Var, Builtin }

pub struct Entry {
    pub key: &'static str,
    pub kind: Kind,
    pub sig: &'static str,
    pub doc: &'static str,          // Markdown
    pub pkg: &'static str,
    pub recv: &'static str,
    pub name: &'static str,
    pub results: &'static [TypeRef],
    pub var_type: Option<TypeRef>,
    pub url: &'static str,
}

pub static ENTRIES: &[Entry] = &[ … ];   // 按 key 升序
pub const GO_VERSION: &str = "go1.27.1";
pub const SOURCE_COMMIT: &str = "87fa9df8…";
```

- 运行时 `binary_search_by_key` 查找；不做运行时 JSON/HTML 解析。
- `src/data/docs.rs` 由 `make data` 生成、不提交；vendored HTML 提交，保证可复现。CI 和本地构建都先跑生成。

## 6. 插件运行时

### 6.1 清单

```toml
id = "dev.go-chinese-document"
name = "Go 中文文档"
version = "0.1.0"
description = "在 Go 标准库符号悬浮中追加离线中文文档（社区译本，非官方）。"
license = "MIT AND BSD-3-Clause"
categories = ["languages", "tools"]
icon = "icon.svg"
engines.openidea = "^1.22"
wasm = "dist/plugin.wasm"
activation = ["on-language:go"]

[[contributes.providers]]
kinds = ["hover"]
languages = ["go"]
```

- 不声明 `[capabilities]`：不读文件、不联网、不写设置。
- publisher 前缀 `dev` 只用于本地；发布前改成发布者密钥对应的前缀。

### 6.2 入口

```rust
use openidea_plugin::hover::{Document, Hover, HoverProvider};
use openidea_plugin::{Position, register_plugin};

#[derive(Default)]
pub struct GoChineseDocument;

impl HoverProvider for GoChineseDocument {
    fn hover(&mut self, doc: &Document, at: Position) -> Option<Hover> { … }
}

register_plugin!(GoChineseDocument, hover);
```

### 6.3 hover 流程

1. 语言必须为 `go`；普通文件要求路径以 `.go` 结尾，无标题文档（路径为空）也处理；`doc.text.len() > 2 MiB` 返回 `None`。
2. 用 SDK 的 `text::offset(&doc.text, at)` 得到字节偏移。标识符 token 按半开区间 `[start, end)` 处理；光标正好在词尾（`at == end`）时视为命中该 token；不在任何 token 上返回 `None`。
3. 单遍词法扫描：
   - 跳过行注释、块注释、解释字符串、raw string、rune、数字字面量。
   - 产出标识符 token 与标点 token，记录字节区间。
   - 标识符按 Go 规则：Unicode 字母/数字加 `_`；Rust 端用 `unicode-ident` 或等价实现。
   - 光标在字符串/注释内时返回 `None`。
4. 光标所在标识符：
   - 前一个非空白 token 不是 `.`：裸标识符，先查 builtin 表，再查点导入的包；点导入命中多个同名包时返回 `None`。
   - 前一个是 `.`：解析接收者表达式。
5. import 解析：扫描 `import` 声明，得到 alias → 包路径；别名缺省取路径最后一段；支持分组、别名、`.`、`_`。
6. 接收者解析：
   - `pkg.Ident`：alias 命中 import → 查 `pkg||Ident`。如果该标识符在光标前有本地声明（变量/参数），按变量处理；推断不出类型则 `None`，避免把被遮蔽的 import alias 当成包名。
   - `pkg.Type.Method`：接收者是包级类型 → 查 `pkg|Type|Method`。
   - 变量：向前找最近的声明/赋值：
     - `var x T`、`var x = E`、`var x T = E`
     - `x := E`；多赋值按位置取对应结果
     - 函数参数（识别所在 `func` 的参数列表）
     - 包级变量赋值
   - 从 `E` 推断 TypeRef：
     - `pkg.Type{}` / `&pkg.Type{}` / `new(pkg.Type)` → TypeRef
     - `v, ok := x.(*pkg.Type)` / `x.(pkg.Type)` → TypeRef（类型断言）
     - `pkg.Func(...)` → 该函数第 i 个结果（多赋值按位置）
     - `pkg.Var` → 变量的 TypeRef
     - `pkg.Type(x)` → TypeRef
     - `pkg.Generic[T]` / `var x pkg.Generic[T]` → 去掉类型实参，取基础类型 `pkg.Generic`
     - 本地变量 → 递归推断，深度 ≤ 4
     - `&x` / `*x` → 调整指针标记后递归
   - 解析不出，或接收者是字段/切片索引/类型 switch（`switch v := x.(type)`）→ `None`（宁可不显示，不猜错）。
7. 查表：`ENTRIES.binary_search_by_key`；方法同时尝试值/指针接收者（数据表按基础类型归一化）。
8. 渲染卡片；Markdown 超过 16 KiB 截断。返回 `Hover::new(md).range(identifier_range)`，用 `text::position` 把 token 字节区间转回位置。

### 6.4 卡片格式

```
**Go 1.27.1 标准库 · net/http · 函数**

```go
func Get(url string) (resp *Response, err error)
```

---

<中文正文 Markdown>

---

[完整文档](https://pkg.go.dev/net/http#Get) · 译文：[社区译本（非官方）](https://github.com/SMILEWYH/go-docs-zh/blob/87fa9df8…/_content/pkg/net/http/index.html)
```

- 常量/变量卡片：sig 显示 `const MethodGet = "GET"` / `var DefaultClient = &Client{}`。
- 类型卡片：sig 显示 `type Client struct {…}`，截断到 4 KiB。
- 示例以 ```go 代码块追加在正文之后。
- 每条卡片都带来源链接和“非官方”提示。

## 7. 工程结构

```
go-chinese-document/
  Cargo.toml / Cargo.lock
  plugin.toml
  icon.svg
  src/
    lib.rs
    hover/{mod.rs,lexer.rs,imports.rs,resolve.rs,card.rs}
    data/{mod.rs,docs.rs（生成）}
  tools/builddocs/{go.mod,go.sum,main.go,parse.go,render.go,generate.go,*_test.go}
  third_party/go-docs-zh/{LICENSE,SOURCE.json,pkg/…}
  docs/superpowers/specs/2026-12-12-go-chinese-document-design.md
  examples/demo.go
  Makefile
  README.md
  NOTICE.md
  LICENSE
  .github/workflows/build.yml
```

## 8. 构建与验证

### 8.1 一次性工具链

```sh
rustup target add wasm32-wasip2
cargo install --locked --git https://github.com/l0ng-ai/openidea --tag v0.1.59 ide-host --bin openidea-plugin
```

### 8.2 命令

```sh
make data                 # cd tools/builddocs && go run . -source ../../third_party/go-docs-zh -out ../../src/data/docs.rs
cargo test                # 词法/解析/查表/卡片单测（host 上跑，不依赖 wasm）
openidea-plugin build     # cargo build --release --target wasm32-wasip2，随后 check
openidea-plugin check
openidea-plugin link      # 写入 IDE 插件目录 links.json
```

### 8.3 验收

- 转换器测试：181 个源页；`fmt.Println`、`os.ReadFile`、`strings.Builder.WriteString`、`http.Client.Get`、`http.Get`（嵌套在 `Response` 类型下的 `<h3>` 包级函数）、`http.MethodGet`、`os.Stdin`、`slices.Sort`、`append` 均生成条目；接口方法 `context.Context.Done`、`error.Error`、`http.Handler.ServeHTTP`、内嵌展开的 `io.ReadWriter.Read`、泛型类型方法 `sync/atomic.Pointer.Load` 生成条目；`http.Client` 的类型正文非空且包含声明 pre 之前的说明；链接均为绝对 URL；没有空 sig/空 doc。
- Rust 测试：上述符号的 hover 命中；别名导入、点导入、`var` / `:=` / `new` / `&T{}` / 函数参数 / 包级变量 / `x, err := pkg.Func()` 的接收者推断；`ctx, cancel := context.WithCancel(...)` 后 `ctx.Done()`；`err.Error()`；`var w io.Writer` 后 `w.Write`；`v, ok := x.(*http.Client)` 后 `v.Get`；`var p atomic.Pointer[int]` 后 `p.Load`；类型 switch 返回 `None`；字符串、注释、raw string 不命中；未知符号和非 `.go` 文件返回 `None`；超长文档不 panic。
- `openidea-plugin check` 输出 ok，且没有 capability。
- 真实 IDE：用 `examples/demo.go` 逐项悬停，确认中文卡片追加在 gopls 英文下方、链接可点、无内容时不产生空卡片。
- 断网后重复悬停，仍可用。

## 9. 风险与限制

- 译文为个人非官方译本，可能有误译；卡片明确署名并链接原文；不修改译文内容。
- 上游仓库单 commit、star 少；通过 vendored 快照 + SHA + LICENSE 消除可用性风险。
- 接收者推断是启发式：字段、链式调用、跨文件声明、类型 switch 等可能解析不出；此时返回 `None`，gopls 英文仍在。
- 接口方法从 `type X interface` 声明 pre 中提取；内嵌接口递归展开时，解析不到的外部接口或复杂类型约束会漏掉对应方法，需要测试覆盖。
- 类型文档的正文在声明 pre 之前，且可能包含代码示例和 `hdr-*` 小节；抽取逻辑比函数复杂，用 `http.ServeMux`、`http.Client`、`builtin.error` 做 fixture 回归。
- 数据表体积：6.67 MiB HTML → 生成表可能 5–10 MiB；单条 16 KiB 上限。若 WASM 过大，优先裁示例/长文档，不改查找结构。
- Go 1.27.1 快照之后的新 API 没有中文；不联网补全。
- OpenIDEA 插件 API 是 preview；固定 `engines.openidea = "^1.22"` 和 SDK tag `v0.1.59`，升级前先跑 check + 真机验证。
- 宿主决定拼接顺序：插件内容只能在 gopls 悬浮下方，无法替换或置顶。
- 许可：代码 MIT；数据 BSD-3（Go Authors）；`NOTICE.md` 保留版权与免责声明，发布包内同样保留。

## 10. 决策记录

- 用户决定：内容源用完整新译本（`SMILEWYH/go-docs-zh`），不用 studygolang 作为主源；项目放 `~/Code/go-chinese-document`；第一优先级是插件稳定可用，不是练 Go。
- 我们决定：插件用 Rust + 官方 SDK（唯一官方支持路径）；数据转换器用 Go（构建期工具，不影响运行时稳定）；只做 hover、零 capability；常量/变量纳入，字段/链式调用不纳入 v1；vendored HTML + 生成静态 Rust 表；插件 id 暂用 `dev.go-chinese-document`。
- 我们决定（数据解析修正）：按签名 pre 的首个关键字分类，绝不用标题层级；类型正文取声明 pre 之前并保留 `hdr-*` 小节；接口方法从 interface pre 提取并展开内嵌接口；类型断言与具名泛型类型纳入接收者推断；类型 switch 不纳入。

## 11. 交付物

- 可 link 的插件目录，`openidea-plugin build` / `check` 通过。
- `tools/builddocs` 与测试。
- `.oiplugin` 打包与 GitHub Actions workflow（不主动创建远程仓库或推送）。
- README（安装、开发、验证）、NOTICE、LICENSE。
