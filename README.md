# Go 中文文档 · OpenIDEA 插件

在 OpenIDEA 中写 Go 时，把 Go 标准库符号的离线中文文档追加到 gopls 英文悬浮下方；也可以只显示中文文档（隐藏 gopls 悬浮，未收录内容回退英文/源码）。不联网。

## 功能

- 覆盖 Go 1.27.1 快照的 180 个公开标准库包 + builtin。
- 函数、类型、方法、常量、变量、结构体字段、内置函数/类型/常量。
- 支持包级符号、方法、接口方法与内嵌接口、类型断言、泛型类型。
- 悬停包名（如 `http.Get` 的 `http`）或 import 路径字符串显示包级中文概览。
- 悬停结构体字段（如 `resp.StatusCode`、`http.DefaultClient.Timeout`）显示字段中文说明。
- 支持链式字段方法（`resp.Body.Close`、`req.URL.Path`）、复合字面量字段名（`http.Response{StatusCode: ...}`）、内嵌 struct 字段/方法提升、单类型 type switch，以及索引/切片/map 字段（`rows[0].Field`、`m[k].Field`）。
- 可选择隐藏 gopls 悬浮，只显示中文文档；未收录/本地/第三方符号回退到 gopls 的英文原文或项目源码注释。
- 卡片包含签名、中文正文、示例、pkg.go.dev 原文链接和社区译本署名。
- 字符串、注释、raw string 内不触发；超过 2 MiB 的文档不处理。

## 新功能（0.1.8）

- “只显示中文文档”开关（支持项目级覆盖）
- 内嵌方法提升、索引/切片/map 字段
- 未收录/本地/第三方符号回退到 gopls 英文或项目源码注释
- 新增 `project.read`、`events`、`code.semantics` 权限；`project.write` 可选

## 设置

**设置 › 插件 › Go 中文文档** 提供：

- **隐藏无中文说明的卡片**（默认关闭）：只有签名和链接、没有中文正文的符号不再显示中文卡片。
- **只显示中文文档**（默认关闭，支持“此项目”覆盖）：把 `hover` 从项目 `.openidea/settings.toml` 的 `[languageServers.gopls] features` 中移除，并弹窗引导重新打开项目；关闭后恢复。标准库和内置符号有中文时显示中文卡片；未收录译文的标准库符号显示 gopls 英文悬浮；项目内的类型、函数、方法和变量显示 gopls 读取的源码定义与注释。

## 权限

| 能力 | 必需 | 用途 |
| --- | --- | --- |
| `project.read` | 是 | 读取项目 `.openidea/settings.toml`，以及源码/符号回退 |
| `events` | 是 | 订阅 `settings-changed`，同步开关 |
| `code.semantics` | 是 | `lsp_hover_info`，读取 gopls 的英文/项目源码悬浮；项目需受信任 |
| `project.write` | 否 | 仅写项目 `.openidea/settings.toml`；拒绝时开关降级为提示 |

插件不访问网络；除上述项目设置与 gopls 悬浮外，不读取文件。

## 安装

从 `.oiplugin` 安装：**设置 › 插件 › 从插件包文件安装…**，选择
`woshijxh.go-chinese-document-0.1.8.oiplugin`。未签名包会给出警告；本地开发也可以直接链接文件夹。

## 开发

```sh
make data          # 由 vendored 快照生成 src/data/docs.rs
cargo test         # Rust 单元/集成测试
cd tools/builddocs && go test ./...
cargo build --release --target wasm32-wasip2
mkdir -p dist && cp target/wasm32-wasip2/release/go_chinese_document.wasm dist/plugin.wasm
```

有官方 CLI 时：

```sh
openidea-plugin build
openidea-plugin check
openidea-plugin link
```

如果 `cargo install ... ide-host --bin openidea-plugin` 被 `l0ng-ai/sqlx` 的 git 拉取卡住，
可以用上面的 `cargo build` 手动产出组件，并把下面内容写入 IDE 插件目录的 `links.json`：

```json
{
  "paths": ["/absolute/path/to/go-chinese-document"]
}
```

然后在 **设置 › 插件** 中重新扫描/刷新。IDE 会在加载时校验清单和组件。

## 真机验证清单

打开 `examples/demo.go`，逐项悬停：

- `fmt.Println`、`os.ReadFile`、`strings.Builder.WriteString`、`http.Client.Get`
- `slices.Sort`、`append`、`http.MethodGet`
- `ctx.Done()`、`err.Error()`、`io.ReadWriter.Read`
- `http.Client` 的 `http`（包概览）、`import "net/http"` 的路径字符串
- `resp.StatusCode`、`resp.Body`、`resp.Body.Close`、`req.URL.Path`、`http.DefaultClient.Timeout`
- `http.Response{StatusCode: 200}` 的 `StatusCode`
- `archive/zip` 的 `file.Name`（内嵌 `FileHeader` 提升）
- type switch：`case *http.Client: v.Get`、`case *http.Server: v.ListenAndServe`
- `math/rand/v2` 的 `rand.Uint64`（默认别名取 `rand`）
- 字符串/注释内不出现卡片
- gopls 英文悬浮保留，中文卡片在下方
- 断网后重复以上检查仍可用

## 数据与许可

- 数据：`SMILEWYH/go-docs-zh`，commit `87fa9df8e0e3712bcc33e7248d60792333b016f4`，Go 1.27.1，BSD-3（Go Authors）。
- 这是非官方社区译本；卡片会标注并链接 pkg.go.dev 原文。
- 项目代码 MIT；中文文档数据 BSD-3-Clause；OpenIDEA Plugin SDK Apache-2.0。完整许可见 `LICENSE`、`NOTICE.md`、`third_party/go-docs-zh/LICENSE` 和 `third_party/openidea-sdk/LICENSE`。

## 已知限制

- 不提供第三方库、项目自有代码和 `go` 命令文档的中文翻译；隐藏 gopls 悬浮时这些符号回退到 gopls 的英文/源码悬浮。
- 嵌套容器（`[][]T`、`map[K][]T`）、函数调用结果上的字段、多类型 `case` 和 `default` 的 type switch 不保证。
- “只显示中文文档”需要项目受信任并授予 `code.semantics`；未受信任时回退为空。
- 快照之后新增的 API 没有中文；gopls 英文仍正常显示。
- 接收者推断是启发式；解析不出时返回空，不猜测。

## 目录

```
src/                  Rust 插件（hover provider）
tools/builddocs/      Go 数据转换器
third_party/go-docs-zh/  vendored 中文文档快照 + LICENSE
examples/demo.go      真机验证示例
```
