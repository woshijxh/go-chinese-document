# Go 中文文档 · OpenIDEA 插件

在 OpenIDEA 中写 Go 时，把 Go 标准库符号的离线中文文档追加到 gopls 英文悬浮下方。零 capability、不联网、不读项目文件。

## 功能

- 覆盖 Go 1.27.1 快照的 180 个公开标准库包 + builtin。
- 函数、类型、方法、常量、变量、内置函数/类型/常量。
- 支持包级符号、方法、接口方法与内嵌接口、类型断言、泛型类型。
- 卡片包含签名、中文正文、示例、pkg.go.dev 原文链接和社区译本署名。
- 字符串、注释、raw string 内不触发；超过 2 MiB 的文档不处理。

## 安装

从 `.oiplugin` 安装：**设置 › 插件 › 从插件包文件安装…**，选择
`woshijxh.go-chinese-document-0.1.2.oiplugin`。未签名包会给出警告；本地开发也可以直接链接文件夹。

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
- 字符串/注释内不出现卡片
- gopls 英文悬浮保留，中文卡片在下方
- 断网后重复以上检查仍可用

## 数据与许可

- 数据：`SMILEWYH/go-docs-zh`，commit `87fa9df8e0e3712bcc33e7248d60792333b016f4`，Go 1.27.1，BSD-3（Go Authors）。
- 这是非官方社区译本；卡片会标注并链接 pkg.go.dev 原文。
- 项目代码 MIT；完整许可见 `LICENSE`、`NOTICE.md` 和 `third_party/go-docs-zh/LICENSE`。

## 已知限制

- 不覆盖第三方库、项目自有代码和 `go` 命令文档。
- 字段悬浮（`resp.StatusCode`）、链式字段方法（`resp.Body.Close`）、类型 switch 逐 case 推断不保证。
- 快照之后新增的 API 没有中文；gopls 英文仍正常显示。
- 接收者推断是启发式；解析不出时返回空，不猜测。

## 目录

```
src/                  Rust 插件（hover provider）
tools/builddocs/      Go 数据转换器
third_party/go-docs-zh/  vendored 中文文档快照 + LICENSE
examples/demo.go      真机验证示例
```
