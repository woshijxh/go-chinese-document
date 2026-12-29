# Go 中文文档 · OpenIDEA 插件

在 OpenIDEA 中写 Go 时，把 Go 标准库符号的离线中文文档追加到 gopls 英文悬浮下方；也可以只显示已收录的中文文档（隐藏 gopls 悬浮）。不联网。

## 功能

- 覆盖 Go 1.27.1 快照的 180 个公开标准库包 + builtin。
- 函数、类型、方法、常量、变量、结构体字段、内置函数/类型/常量。
- 支持包级符号、方法、接口方法与内嵌接口、类型断言、泛型类型。
- 悬停包名（如 `http.Get` 的 `http`）或 import 路径字符串显示包级中文概览。
- 悬停结构体字段（如 `resp.StatusCode`、`http.DefaultClient.Timeout`）显示字段中文说明。
- 支持链式字段方法（`resp.Body.Close`、`req.URL.Path`）、函数/方法调用结果链（`http.Get(...).Body.Close()`、`http.DefaultClient.Do(req).Body.Close()`）、复合字面量字段名（`http.Response{StatusCode: ...}`）、内嵌 struct 字段/方法提升、type switch（单类型精确绑定；`default`/`case nil`/多类型 case 使用 switch 表达式的已知接口类型），以及索引/切片/map 和嵌套容器字段（`rows[0].Field`、`m[k].Field`、`cs.VerifiedChains[0][0].Subject`、`[][]T`、`map[K][]T`）。
- 悬停 `go.mod` / `go.work` 指令显示中文说明与示例：`module`、`go`、`toolchain`、`godebug`、`require`、`exclude`、`replace`、`retract`、`tool`、`ignore`、`use`。
- 中文关键字搜索：Search Everywhere 的“Go 文档”分类与命令面板“Go 文档：中文关键字搜索”；可按空白分隔多个关键词，匹配符号名、包名、签名、中文文档及 `go.mod`/`go.work` 指令，选中后在标签页打开本地中文译文（完整正文与示例），页内可打开 pkg.go.dev 原文。
- 可选择隐藏 gopls 悬浮，只显示已收录的中文文档；未收录/项目内/第三方符号不显示悬浮。
- 支持 21 个热门 Go 框架/库的全量导出 API（Gin v1.12.0、GORM v1.31.2、Laravel Go v0.3.0、Goravel v1.18.1，以及 17 个基础库/Web/数据层库；机器翻译）。
- 默认 import 别名按 Go 包声明名解析（如 `github.com/redis/go-redis/v9` → `redis`、`go.laravel.com` → `laravel`）；卡片页脚按库显示实际源码许可（Apache-2.0 / BSD-2-Clause / BSD-3-Clause / MIT）。
- 卡片包含签名、中文正文、示例（含包级示例、标题/说明与输出；长卡片优先保留示例再截断正文）、pkg.go.dev 原文链接、源码许可与社区译本署名。
- 字符串、注释、raw string 内不触发；超过 2 MiB 的文档不处理。

## 框架文档

共 21 个库，固定版本快照、全量导出 API、基于源码注释的机器翻译：

- **Gin v1.12.0**（MIT）：`gin`、`binding`、`render`、`ginS`、`codec/json`。
- **GORM v1.31.2**（MIT）：`gorm`、`clause`、`logger`、`migrator`、`schema`、`callbacks`、`utils`。
- **Laravel Go v0.3.0**（MIT）：`go.laravel.com` 及全部 72 个公开子包，共 73 个包、5,741 条导出 API。
- **Goravel v1.18.1**（MIT）：173 个公开包、7,171 条导出 API；排除自动生成的 `mocks` 和独立 `tests` 模块。
- **常用基础库**：Cobra v1.10.2（2 包 / 266 条，Apache-2.0）、Viper v1.21.0（1 / 223，MIT）、zap v1.28.0（7 / 734，MIT）、logrus v1.10.2（5 / 318，MIT）、Testify v1.12.1（7 / 755，MIT）、validator v10.30.6（25 / 140，MIT）、uuid v1.6.0（1 / 83，BSD-3-Clause）。
- **Web 框架**：Echo v4.16.6（2 / 889，MIT）、Fiber v3.8.0（41 / 3,065，MIT）、chi v5.5.0（2 / 219，MIT）、Beego v2.3.10（65 / 3,457，Apache-2.0）、Hertz v0.10.6（45 / 2,073，Apache-2.0）。
- **数据层 / 缓存**：sqlx v1.4.0（3 / 233，MIT）、pgx v5.13.0（12 / 2,741，MIT）、go-redis v9.24.1（7 / 5,001，BSD-2-Clause）、MongoDB Go 驱动 v2.11.0（26 / 3,820，Apache-2.0）、Ent v0.14.6（26 / 2,910，Apache-2.0）。
- 覆盖所有导出函数、方法、类型、字段、常量和变量；基于各库源码注释的机器翻译，术语按 `GLOSSARY.md` 统一；卡片页脚显示该库实际源码许可。
- 所有库均跳过嵌套 Go 模块（含自身 `go.mod` 的子目录）和 `package main`；各库额外排除示例、测试夹具与生成代码（如 Viper `remote`、zap `exp`、go-redis `extra/*`、Hertz `cmd/hz`、Ent `entc/integration`、validator/chi `_examples` 等），完整列表见 `frameworks/SOURCE.md`。
- GORM 官方中文文档仓库没有再分发许可，因此未复制其文本；翻译基于 MIT 源码和 API 行为。
- Goravel 使用官方 `zh_CN` 文档校对术语和包级说明；Laravel Go 的术语按 `GLOSSARY.md` 统一。
- 固定快照版本；用户项目的框架版本可能不同，未收录或新版本符号在关闭“只显示中文文档”时回退 gopls。

## 新功能（0.3.2）

- 中文关键字搜索结果改为在标签页打开本地中文译文，展示完整正文与示例（不再受悬停卡片 16KB 限制），页内提供“打开官网（pkg.go.dev）”链接
- `go.mod` / `go.work` 指令搜索结果同样打开本地中文译文标签页
- 悬停卡片页脚官网链接文案改为“打开官网（pkg.go.dev）”

## 新功能（0.3.1）

- 示例：提取函数、类型与包级示例的标题、说明与输出，卡片独立保留示例；长正文时优先示例预算
- 中文关键字搜索：新增 Search Everywhere“Go 文档”分类和命令面板入口，覆盖全部 69,201 条符号及 `go.mod`/`go.work` 指令，并打开 pkg.go.dev 原文
- 悬停增强：嵌套容器字段、函数调用结果链、`new(T)` 表达式，以及 type switch 的 `default`/`case nil`/多类型 case 回退到已知接口类型
- `go.mod` / `go.work` 指令中文悬停

## 新功能（0.3.0）

- 新增 17 个热门 Go 库（常用基础库、Web、数据层/缓存）全量导出 API 中文卡片：新增 26,927 条，21 个框架/库合计 41,715 条原始导出 API
- 生成 `src/data/docs.rs` 69,201 条（约 47 MB），wasm 约 23 MB，签名安装包约 5 MB；全量保留，未删减数据
- 修复普通 import 的默认别名：`import "github.com/redis/go-redis/v9"` 后可直接写 `redis.NewClient`，`import "go.laravel.com"` 后可直接写 `laravel.New`（按 Go 包声明名解析）
- 卡片页脚按库显示实际源码许可（Apache-2.0 / BSD-2-Clause / BSD-3-Clause / MIT），不再固定为 MIT；内嵌提升条目沿用所在库许可
- 内嵌 struct 提升支持未导出内嵌类型的导出方法与字段（如 go-redis `Client.Ping`、`Client.Get`）

## 新功能（0.2.0）

- Laravel Go v0.3.0（`go.laravel.com`）73 个包、5,741 条导出 API 中文卡片
- Goravel v1.18.1 173 个公开包、7,171 条导出 API 中文卡片
- Goravel 术语和包级说明对照官方 `zh_CN` 文档

## 新功能（0.1.9）

- Gin v1.12.0 / GORM v1.31.2 全量导出 API 中文卡片（机器翻译）
- 框架方法/字段链、索引容器字段和第三方包概览

## 新功能（0.1.8）

- “只显示中文文档”开关（支持项目级覆盖）
- 内嵌方法提升、索引/切片/map 字段
- 新增 `project.read`、`events` 权限；`project.write` 可选

## 设置

**设置 › 插件 › Go 中文文档** 提供：

- **隐藏无中文说明的卡片**（默认关闭）：只有签名和链接、没有中文正文的符号不再显示中文卡片。
- **只显示中文文档**（默认关闭，支持“此项目”覆盖）：把 `hover` 从项目 `.openidea/settings.toml` 的 `[languageServers.gopls] features` 中移除，并弹窗引导重新打开项目；关闭后恢复。开启后只显示已收录的中文卡片；未收录/项目内/第三方符号不显示悬浮。

## 权限

| 能力 | 必需 | 用途 |
| --- | --- | --- |
| `project.read` | 是 | 读取项目 `.openidea/settings.toml` |
| `events` | 是 | 订阅 `settings-changed`，同步开关 |
| `project.write` | 否 | 仅写项目 `.openidea/settings.toml`；拒绝时开关降级为提示 |

插件不访问网络；除上述项目设置与 gopls 悬浮外，不读取文件。

## 安装

从 `.oiplugin` 安装：**设置 › 插件 › 从插件包文件安装…**，选择
`woshijxh.go-chinese-document-0.3.2.oiplugin`。未签名包会给出警告；本地开发也可以直接链接文件夹。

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

### 框架（在有对应依赖的项目中）

- `gin.Default`、`gin.New`、`r.GET`、`r.Group(...).GET`、`c.JSON`、`c.ShouldBindJSON`、`c.Param`
- `gorm.Open`、`db.Create`、`db.Where`、`db.First`、`db.Preload`、`db.Transaction`、`db.Where(...).First(...)`
- Laravel Go（普通 import `"go.laravel.com"`，无需别名）：`laravel.New`、`app.Run`、`db.From`、`db.Exec`、`config.From`、`config.ReadEnv`
- Goravel：`foundation.NewApplication`、`facades.Route`、`facades.DB`、`facades.Cache`、`contracts/http.Context`
- Cobra：`cobra.Command.Execute`、`Command.AddCommand`
- Viper：`viper.New`、`Viper.OnConfigChange`
- zap：`zap.NewProduction`、`Logger.Info`
- logrus：`logrus.New`、`Logger.WithField`
- Testify：`assert.Equal`、`Assertions.Equal`
- validator：`validator.New`、`validate.Struct`
- uuid：`uuid.NewString`、`UUID.String`
- Echo：`echo.New`、`Context.JSON`、`Echo.GET`
- Fiber v3：`fiber.New`、`Ctx.JSON`、`App.Get`
- chi：`chi.NewRouter`、`Context.URLParam`、`Mux.Get`
- Beego：`web.NewControllerRegister`、`Controller.Get`
- Hertz：`server.New`、`RequestContext.JSON`
- sqlx：`sqlx.Connect`、`DB.Queryx`
- pgx：`pgx.Connect`、`Conn.Query`
- go-redis（普通 import `"github.com/redis/go-redis/v9"`，无需别名）：`redis.NewClient`、`client.Ping`、`client.Get`、包概览 `redis.`
- MongoDB driver v2：`mongo.Connect`、`Client.Ping`、`bson.Marshal`
- Ent：`ent.NewQueryContext`、`ent.QueryFromContext`、`Config.Table`
- 悬停框架包名或 import 路径：包概览应显示“第三方包”和快照版本
- 卡片底部应显示“机器翻译（框架源码 <许可>）”，如 go-redis 为 `BSD-2-Clause`、Beego/Hertz 为 `Apache-2.0`、uuid 为 `BSD-3-Clause`、Gin/GORM 为 `MIT`；内嵌提升条目（如 `sqlx.Conn.BeginTx`）沿用所在库许可
- 打开“只显示中文文档”后，未收录/项目内符号不显示悬浮

## 数据与许可

- 数据：`SMILEWYH/go-docs-zh`，commit `87fa9df8e0e3712bcc33e7248d60792333b016f4`，Go 1.27.1，BSD-3（Go Authors）。
- 框架快照版本、commit 和许可见 `frameworks/SOURCE.md`。
- 这是非官方社区译本；卡片会标注并链接 pkg.go.dev 原文。
- 项目代码 MIT；中文文档数据 BSD-3-Clause；OpenIDEA Plugin SDK Apache-2.0；框架数据覆盖 MIT、Apache-2.0、BSD-2-Clause、BSD-3-Clause，完整许可见 `LICENSE`、`NOTICE.md`、`third_party/go-docs-zh/LICENSE`、`third_party/openidea-sdk/LICENSE` 及 `third_party/` 下各库许可。

## 已知限制

- 不提供快照之外的第三方库、项目自有代码和 `go` 命令文档的中文翻译；隐藏 gopls 悬浮时这些符号不显示悬浮。
- type switch 的 `default`/`case nil`/多类型 `case` 只回退到 switch 表达式的已知静态接口类型；`any` 等未知类型仍不保证。
- 中文搜索按空白分词并做子串匹配，不做中文分词；连写后无法匹配的关键词可用空格分隔（如“读取 文件”）。
- 开启“只显示中文文档”后，未收录/项目内/第三方符号不显示悬浮；这是宿主移除 gopls hover 后的限制。
- 框架文档是固定版本快照的机器翻译；常用 API 已校对，其余条目可能有术语或语义偏差，以 pkg.go.dev 原文为准。
- 快照之后新增的 API 没有中文；gopls 英文仍正常显示。
- 接收者推断是启发式；解析不出时返回空，不猜测。

## 目录

```
src/                  Rust 插件（hover provider）
tools/builddocs/      Go 数据转换器（标准库 + 框架数据合并）
tools/frameworks/     框架源码 API 提取器
frameworks/           框架英文提取数据 + 中文翻译数据
third_party/go-docs-zh/  vendored 中文文档快照 + LICENSE
examples/demo.go      真机验证示例
```
