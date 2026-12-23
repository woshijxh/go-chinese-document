# Go 中文文档插件 — 扩充热门框架文档（v0.3.0）设计

日期：2026-12-22
状态：待确认（设计稿）
前置：v0.2.0 已收录标准库 + Gin / GORM / Laravel Go / Goravel

## 1. 背景与目标

插件目前只内置 4 个第三方框架的中文文档。用户希望继续扩充热门 Go 框架/库，让悬停中文卡片覆盖日常 Go 项目里更常见的依赖。

目标用户：使用 OpenIDEA 写 Go、依赖第三方框架/库、英语阅读吃力的开发者。

成功标准：

1. 在 Go 项目里悬停下列 17 个库的导出符号（函数、类型、方法、字段、常量、变量、包名/import 路径）时，显示中文卡片，覆盖范围与现有框架一致（全量导出 API）。
2. 普通 import 写法即可命中：如 `import "github.com/redis/go-redis/v9"` 后直接写 `redis.NewClient`，不要求用户手写别名（见 4.3）。
3. 卡片保留签名、中文正文、pkg.go.dev 链接和快照版本（沿用现有卡片格式）；第三方卡片底部的许可与库的实际许可一致（见 4.4）。
4. 现有标准库与 4 个框架的悬停行为不回归。
5. `make data`、`cd tools/frameworks && go test ./...`、`cd tools/builddocs && go test ./...`、`cargo test` 全部通过；可打出 0.3.0 签名安装包。
6. 真机验证清单对 17 个库逐一有可复现的悬停样例。

## 2. 范围

### 做

- 新增 17 个库（每个库只取主模块）的全量导出 API 中文文档，分三类：
  - 常用基础库：Cobra、Viper、zap、logrus、Testify、validator、uuid
  - Web 框架：Echo、Fiber、chi、Beego、Hertz
  - 数据层/缓存：sqlx、pgx、go-redis、MongoDB driver、Ent
- 复用现有管线：`tools/frameworks` 提取 → `frameworks/en/<lib>.json` → 机器翻译为 `frameworks/zh/<lib>.json` → `make data` 生成 `src/data/docs.rs`。
- 两处小范围运行时/数据格式改动（用户已确认）：
  - 数据驱动包名：修复“路径末段≠Go 包声明名”的默认 import 别名（go-redis 的 `redis`、Laravel Go 的 `laravel` 等）。
  - 第三方卡片底部按库显示实际许可证，不再写死“MIT”。
- 按现有约定复制各库 LICENSE（及上游 NOTICE/第三方声明文件）到 `third_party/<lib>/`，更新 `NOTICE.md`、`frameworks/SOURCE.md`、`README.md`、`plugin.toml`、打包白名单。
- 版本号升到 0.3.0，走现有发布流程（签名包 + marketplace manifest）。

### 不做

- gRPC / Protobuf（本轮不涉及）。
- 旧主版本：不收录 Fiber v2、MongoDB driver v1；只收下表钉住的最新主版本。以后需要可另开版本。
- 嵌套 Go 模块（各自有独立 `go.mod`、模块路径和版本）：Viper `remote`、zap `exp`/`tools`/`benchmarks`/`assets`、go-redis `extra/*` 与 `example/*`、Hertz `cmd/hz`、Ent `cmd/entfix`/`examples`、MongoDB `ext/awsauth`/`examples`/`internal/*`、Testify `_codegen`、validator/chi `_examples` 下的嵌套模块等。现有约定是“一个库 = 一个模块快照”，这些独立模块不并入父库路径，避免生成不存在的 import 路径和 URL；以后需要可逐个单独收录。
- `package main` 包（命令行工具/示例，如 pgx `testsetup`）不属于可导入 API。
- 运行时按需下载、翻译、压缩/懒加载；数据继续在构建期静态嵌入。
- 新增 hover 解析能力或 provider；除 4.3/4.4 两处已确认的改动外，不改变 `src/hover/` 的匹配逻辑。
- 官方文档正文搬运：仍只翻译源码注释，不复制官方中文站文本。

## 3. 约束与事实

- 宿主约束不变：OpenIDEA 插件为 WASM component；hover 预算 50 ms 软截止 / 500 ms 硬中断；线性内存 256 MiB；hover Markdown ≤ 64 KiB。
- 数据管线事实（用 `tools/frameworks` 对钉住版本实测，源为完整源码树并应用下文排除规则）：
  - 现有 4 个框架：约 15,000 条、en JSON 约 8.5 MB、`src/data/docs.rs` 18 MB、`dist/plugin.wasm` 11 MB、安装包 2.6 MB。
  - 新增 17 个库最终：约 **26,927 条 / 277 个包**，en JSON 约 16.4 MB。
  - 粗估新增后 `docs.rs` 约 48 MB、wasm 25–30 MB、安装包 5–6 MB。用户已确认接受全量体积。
- 版本与许可（固定快照，来源 Go module proxy `@latest`，日期 2026-12-22）：

| 库 | 模块路径 | 版本 | Commit | 许可 | 包/条目（排除后） |
| --- | --- | --- | --- | --- | --- |
| Cobra | `github.com/spf13/cobra` | v1.10.2 | `88b30ab89da2d0d0abb153818746c5a2d30eccec` | Apache-2.0 | 2 / 266 |
| Viper | `github.com/spf13/viper` | v1.21.0 | `394040caccbdf5821fa6839386a35f0fb1b1ee9e` | MIT | 1 / 223 |
| zap | `go.uber.org/zap` | v1.28.0 | `5b81b37b81b8e2ed447a6f57991e372ee4fa5c8f` | MIT | 7 / 734 |
| logrus | `github.com/sirupsen/logrus` | v1.10.2 | `6d6a132bc03324d4ceb78e1b927f995d014cda20` | MIT | 5 / 318 |
| Testify | `github.com/stretchr/testify` | v1.12.1 | `959dbdacf1533e155162811ea90c90117a420463` | MIT | 7 / 755 |
| validator | `github.com/go-playground/validator/v10` | v10.30.6 | `19397f2388e436535f8705c7f8eae3521d9b4e6e` | MIT | 25 / 140 |
| uuid | `github.com/google/uuid` | v1.6.0 | `0f11ee6918f41a04c201eceeadf612a377bc7fbc` | BSD-3-Clause | 1 / 83 |
| Echo | `github.com/labstack/echo/v4` | v4.16.6 | `557f88b23a8cfcda469e044ad4b855db1ecffeca` | MIT | 2 / 889 |
| Fiber | `github.com/gofiber/fiber/v3` | v3.8.0 | `21e75bb1ddac05b2b0988fd5edb44af001d14ca5` | MIT | 41 / 3,065 |
| chi | `github.com/go-chi/chi/v5` | v5.5.0 | `3a33ba578e0dd93444e0ff386cc26e665d92e31e` | MIT | 2 / 219 |
| Beego | `github.com/beego/beego/v2` | v2.3.10 | `939cfde380bb9f15844ad633b84f037f7da21584` | Apache-2.0 | 65 / 3,457 |
| Hertz | `github.com/cloudwego/hertz` | v0.10.6 | `1caa6899be306dc864443715aaca6a4a49218feb` | Apache-2.0 | 45 / 2,073 |
| sqlx | `github.com/jmoiron/sqlx` | v1.4.0 | `bc916999dc0011f5caf1f0d40e898ea9f839f4ea` | MIT | 3 / 233 |
| pgx | `github.com/jackc/pgx/v5` | v5.13.0 | `1e38d71d74e94fd3b35cbe5b3415109a870d5b91` | MIT | 12 / 2,741 |
| go-redis | `github.com/redis/go-redis/v9` | v9.24.1 | `c05142b97cd6a9b06b634149820e8e14837f619d` | BSD-2-Clause | 7 / 5,001 |
| MongoDB driver | `go.mongodb.org/mongo-driver/v2` | v2.11.0 | `8bd8606e4baa9e97b1df320c9f4c10d2ac348e3f` | Apache-2.0 | 26 / 3,820 |
| Ent | `entgo.io/ent` | v0.14.6 | `e0ba79d911cca949468293d4e2899d4c61cfc823` | Apache-2.0 | 26 / 2,910 |

- 现有 `tools/frameworks/main.go` 可解析以上全部源码；无需新依赖或联网构建。
- 实测源必须用完整源码树（git clone 或 GitHub codeload tarball）；Go module proxy zip 会裁掉嵌套模块，包/条目数与本表不一致。
- 现有 `tools/builddocs.loadFrameworks` 自动读取 `frameworks/zh/` 下所有 `*.json`，并通过 `seen` 去重；重复 key（构建标签/平台变体，MongoDB 37 个、Beego 1 个、Testify 3 个等）由 loader 保留首个，校验放在去重之后。
- `card.rs` 当前把第三方卡片底部写死为“机器翻译（框架源码 MIT）”；`.github/workflows/build.yml` 与 `tools/marketplace/src/main.rs` 硬编码 5 个 `third_party/.../LICENSE` 路径，新增许可文件必须同步加入两处白名单。
- 现有 4 个 `frameworks/zh/*.json` 已带 `license` 字段（MIT），但包级条目无包声明名；Laravel Go 的模块路径 `go.laravel.com` 与包声明名 `laravel` 不一致。
- 新增 BSD-2-Clause 许可：`plugin.toml` 的 `license` 需包含 `BSD-2-Clause`。

## 4. 总体方案

沿用 v0.1.9 / v0.2.0 的同一管线，增加数据、翻译、许可与两处小改动：

```
各库主模块源码快照（钉住 tag/commit）
   │  tools/frameworks -root ... -module ... -version ... -license ... -repo ... [-exclude ...]
   ▼
frameworks/en/<lib>.json（英文提取结果，含包声明名 name）
   │  机器翻译 + GLOSSARY 校对
   ▼
frameworks/zh/<lib>.json（结构同 en，仅替换 doc/package_doc）
   │  make data（tools/builddocs）
   ▼
src/data/docs.rs（静态表，含包名/license）→ dist/plugin.wasm
```

- 提取器输出新增每个包的 Go 声明包名（`name`）；`frameworks/zh/<lib>.json` 携带该字段，文档翻译不改变它。
- `loadFrameworks` 把每个包的声明名放到包级 `Entry.name`，把库 `license` 放到该库所有条目的 `Entry.license`；生成 `docs.rs` 后 Rust 可查。
- 运行时命中逻辑与卡片渲染仍是 O(log n) 查表 + 渲染。

### 4.1 提取器改动（`tools/frameworks/main.go`）

1. 默认跳过嵌套 Go 模块：遍历目录时，若子目录（非 root）存在 `go.mod`，跳过整个子树。
2. 默认跳过 `package main`：`parsePackage` 发现包内非测试 `.go` 文件声明 `package main` 时跳过该包（不输出条目与包级文档）。
3. 每个 `Pkg` 增加 `name` 字段（Go 包声明名，如 `redis`、`laravel`、`validator`、`app`），写回 en JSON。
4. 保留现有 `skipDir`（`internal`/`testdata`/`vendor`/`.git`/`examples*`/`benchmarks`/`utils/tests`）。
5. 补单元测试覆盖：嵌套模块跳过、`package main` 跳过、包声明名提取。
6. 上述默认规则只影响后续重新提取；不重跑现有 4 个框架（Gin/GORM/Laravel Go/Goravel 的 en JSON 不重新生成）。为现有 Laravel Go 补 `name` 字段属于数据补全：从 v0.3.0 源码提取包名，仅写入 `frameworks/zh/laravel-go.json` 的 `name`，不改动已有译文；如无法可靠匹配则跳过并在实现报告中说明（不影响新库）。

### 4.2 包排除规则

除提取器内置排除外，为各库追加以下 `-exclude`，原则与 SOURCE.md 一致：只排除示例、测试夹具、开发工具和生成的非 API 内容，保留公开 API（包括 `zaptest`、`pgxtest`、`httplib/testing`、`translations/*` 等测试/翻译辅助包）。

| 库 | 追加排除 | 理由 |
| --- | --- | --- |
| validator | `_examples` | 示例目录不会被内置规则命中（内置只匹配 `examples*`） |
| chi | `_examples` | 示例目录 |
| Fiber | `middleware/openapi/cmd` | 命令行工具 |
| Testify | `_codegen,_readme-gofmt` | 开发工具 |
| go-redis | `fuzz,maintnotifications/e2e,multidb/e2e` | fuzz/e2e 测试代码 |
| Hertz | `pkg/common/test` | 内部测试 helper |
| pgx | `pgproto3/example` | 示例 |
| MongoDB driver | `x/mongo/driver/integration,x/mongo/driver/drivertest` | 集成测试与测试 helper |
| Ent | `entc/integration` | 集成测试夹具（原始提取 46,114 条，排除后 2,910 条） |
| Beego | `test` | go-bindata 生成的测试资源包 |

计数见第 3 节表格（已包含嵌套模块与 `package main` 跳过）。

### 4.3 数据驱动包名（默认 import 别名）

问题：`github.com/redis/go-redis/v9` 的 Go 包声明名是 `redis`，`go.laravel.com` 是 `laravel`；当前 `src/hover/imports.rs::default_alias` 取路径末段（跳过 `vN` 后）得到 `go-redis` / `go.laravel.com`，普通 import 后直接写 `redis.NewClient` 或 `laravel.New` 无法命中。

方案：

- 提取器在包数据中写入 `name`（4.1），`frameworks/zh` 同结构保留。
- `tools/builddocs/frameworks.go`：`frameworkPackage` 读取 `name`；`loadFrameworks` 生成包级 `Entry` 时写入 `Name`（现有 4 个缺少 `name` 的 JSON 视为空）。
- Rust `src/data/mod.rs` 增加 `package_name(pkg: &str) -> Option<&'static str>`：查包级条目（`package(pkg)`）的非空 `name`。
- `src/hover/imports.rs`：无显式别名的 import，默认别名优先取 `data::package_name(&path)`，缺失时回退现有 `default_alias(path)`。显式别名（`redis "..."`、`h "net/http"`）始终优先。
- 测试：imports 解析（go-redis → `redis`、laravel → `laravel`、stdlib 行为不变、显式别名优先）；resolve 测试（`import "github.com/redis/go-redis/v9"` + `redis.NewClient(...).Ping(ctx)` 命中方法与包概览）。
- 不改变未匹配、点导入和显式别名的既有语义；stdlib 包名继续走现有规则。

### 4.4 卡片许可文案

- `tools/builddocs`: `Entry` 增加 `License string`，`loadFrameworks` 把 `frameworkData.License` 填入该库每个条目；stdlib/builtin 为空。
- 生成 `docs.rs` 的 `Entry` 增加 `license: &'static str`。
- `src/hover/card.rs`：第三方卡片底部改为 `机器翻译（框架源码 {license}）`（license 为空时回退为“开源许可见 NOTICE”）；stdlib 卡片分支不变。
- 更新 card 测试：MIT / Apache-2.0 / BSD-2-Clause / 空 license 四种情况。

### 4.5 提取与翻译

1. 每个库按第 3 节版本获取完整源码（`git clone --depth 1 --branch <tag>` 或 codeload tarball），运行 `tools/frameworks` 生成 `frameworks/en/<lib>.json`，同时记录版本、commit、仓库 URL、许可证到 `frameworks/SOURCE.md` 的表格和再生成命令。
2. 翻译 `doc`、`package_doc` 到 `frameworks/zh/<lib>.json`：
   - 保持 JSON 结构、`module/version/license/source`、`pkg`、`name`、`key`、`recv`、`sig`、`url`、`results`、`var_type`、`container`、`embedded` 不变，只替换 `doc` / `package_doc`。
   - 代码标识符、英文术语（如 `Context`、`Middleware`）、链接、代码块、段落结构保留；不添加源码没有的行为。
   - 机器翻译，按 `frameworks/GLOSSARY.md` 校对；为每个库补充领域术语到 GLOSSARY（如路由/中间件、Command/Flag、Config、Schema/Edge/Field、Assertion/Mock、Logger、Pipeline/Client/Pool 等）。
   - 包级说明（`package_doc`）逐包翻译，不保留纯英文默认文案（如 "Package foo." 也要译）。
   - 空 `doc` 允许保持为空（遵守“隐藏无中文说明的卡片”开关），但包级说明不为空。
3. 校验（测试）：所有 `frameworks/zh/*.json` 可解析、`module/version/license/source` 完整、`name` 非空；经 `loadFrameworks` 去重后 key 无重复；每个 `doc` 非空条目包含中文字符（代码块/符号名除外）；字段集合与 `frameworks/en` 一致。原始 JSON 中的构建标签重复 key 允许存在，由 loader 去重。

### 4.6 构建、体积与性能

- `make data` 重新生成 `src/data/docs.rs`。
- 记录新的 `src/data/docs.rs`、`dist/plugin.wasm`、`.oiplugin` 体积，写入发布说明；确认 wasm 在 OpenIDEA 中可加载、悬停延迟仍满足 50 ms 软截止。
- 若构建或加载出现硬性问题（如 wasm 超宿主限制），回来和用户确认是否启用包体积精简，而不是静默删数据。

### 4.7 许可与署名

- 为每个新库复制上游 LICENSE 到 `third_party/<lib>/LICENSE`（Cobra 为 `LICENSE.txt`，保留原文与版权行）；上游若附带 `NOTICE` / `THIRD-PARTY-NOTICES` / `licenses/`（如 Hertz、MongoDB driver），一并复制到 `third_party/<lib>/` 下并在 `NOTICE.md` 说明。
- 把每个新 `third_party/<lib>/...` 路径加入 `.github/workflows/build.yml` 与 `tools/marketplace/src/main.rs` 的打包白名单（两者现为硬编码列表，缺一会被漏出安装包）。
- `NOTICE.md` 逐库增加来源、版本、许可和“基于源码注释的机器翻译”声明；`frameworks/SOURCE.md` 增加 17 行来源表与 `Regenerating` 命令。
- `plugin.toml` 的 `license` 字段加入 `BSD-2-Clause`；`README.md` 的“功能 / 框架文档 / 新功能（0.3.0）/ 真机验证清单”同步更新；`change-notes` 写 0.3.0 摘要。
- `description` 的“不覆盖快照之外的第三方库、项目自有代码和 `go` 命令文档”保持准确（仍不覆盖未收录库与嵌套模块）。

## 5. 测试与验证

1. **提取器测试**：`cd tools/frameworks && go test ./...` 通过；新增嵌套模块、`package main`、包声明名测试；对每个新库确认提取无 panic、包数与第 3 节表一致。
2. **构建数据测试**：`cd tools/builddocs && go test ./...` 通过；更新 `TestFrameworkSnapshot`：
   - 最小条目数阈值提高（按实际总量调整）；
   - 断言 17 个库的代表性 key 存在且 `doc` 为中文（每库至少：包级说明、一个函数/方法、一个类型/字段）；
   - 断言包名映射存在（如 `github.com/redis/go-redis/v9` → `redis`、`go.laravel.com` → `laravel`）；
   - 断言 `license` 按库写入（Apache-2.0 / BSD-2-Clause / BSD-3-Clause / MIT）；
   - 断言被排除的包不出现（如 `entgo.io/ent/entc/integration/...`、`validator/v10/_examples/...`、`go-redis/fuzz`、`go-redis/extra/...`、`hertz/cmd/hz`）。
3. **Rust 测试**：`cargo test` 通过；补充 imports/resolve 的包名别名用例（`redis.NewClient`、`laravel.New`、显式别名优先、stdlib 不变）和 card 许可文案用例；`src/hover` 补充一个新框架符号的悬停用例（如 `cobra.Command.Execute`、`echo.Context.JSON`、`redis.Client.Get`）和包概览用例。
4. **真机验证**：在临时 Go 模块中引入各库依赖并打开 `.go` 文件，逐库悬停 README 清单中的代表符号，确认中文卡片、许可文案、快照版本与 pkg.go.dev 链接；验证字符串/注释/未收录符号/嵌套模块符号不误触发。
5. **打包验证**：`cargo build --release --target wasm32-wasip2`、签名打包（`make marketplace-pack`）、`openidea-plugin check`（如本机可用）；检查安装包内包含全部新增 LICENSE/NOTICE 文件、大小和 SHA-256；更新 marketplace manifest 并开 PR。

## 6. 发布步骤（v0.3.0）

1. 完成提取器改动（4.1），提取 + 翻译 17 个库，提交 `frameworks/en|zh/*.json`、`third_party/<lib>/...`、`SOURCE.md`、`NOTICE.md`。
2. 完成 4.3/4.4 数据与 Rust 改动，`make data` 生成 `src/data/docs.rs`，跑全部测试。
3. 更新 `plugin.toml`、`Cargo.toml`（version 0.3.0、description/change-notes/license）、`README.md`、打包白名单、marketplace manifest。
4. 构建 wasm + 签名包，真机验证清单逐项通过。
5. 提交并打 `v0.3.0` tag，上传资产与 `SHA256SUMS`，登记 marketplace PR。

## 7. 留给构建者的决定

- 翻译的分批/并行方式（按库并行、统一术语表）和每库翻译复核方式；只要最终 zh JSON 通过结构与中文校验即可。
- 具体示例悬停清单（每库挑哪些代表符号）：按各库最常用入口选取即可，至少覆盖函数、方法、类型/字段、包概览。
- 嵌套模块/`package main` 跳过用“目录含 `go.mod`”与“非测试 `.go` 声明 `package main`”判断的细节（如符号链接、测试文件混排等边界），按现有解析风格处理并补测试。

## 8. 假设与风险

- 假设：用户项目依赖的版本与第 3 节快照一致或接近；不同版本符号可能不匹配，遵循现有快照约定。
- 风险：wasm/安装包增大到 25–30 MB / 5–6 MB，可能影响首次加载时间；已在范围中接受，构建后实测记录。
- 风险：26,927 条机器翻译量大，可能出现术语不一致或漏译；通过 GLOSSARY、包级说明逐包翻译、中文校验和抽检控制。
- 风险：包名/许可字段改动触及 `Entry` 结构，需同步更新所有构造 `Entry` 的测试与生成器；跑全量 `cargo test` 与 `cd tools/builddocs && go test ./...` 兜底。
