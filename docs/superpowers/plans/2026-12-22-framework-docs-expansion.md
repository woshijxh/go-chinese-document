# 扩充热门框架文档（v0.3.0）Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 为 17 个热门 Go 库加入离线中文悬停文档，并修复普通 import 别名与卡片许可文案，发布 v0.3.0。

**Architecture:** 完全复用现有“提取（`tools/frameworks`）→ 机翻 JSON（`frameworks/en|zh`）→ `make data` 生成 `src/data/docs.rs` → Rust hover”管线；只在提取器/构建器/运行时增加包声明名与 license 字段两处小改动，其余工作是新库数据、翻译、许可与测试。

**Tech Stack:** Go（提取/数据生成/测试）、Rust + openidea-plugin（运行时 hover）、JSON 数据、shell/Makefile 打包。

**Spec:** `docs/superpowers/specs/2026-12-22-framework-docs-expansion-design.md`

## Global Constraints

- 钉住版本（不得漂移）：Cobra v1.10.2、Viper v1.21.0、zap v1.28.0、logrus v1.10.2、Testify v1.12.1、validator v10.30.6、uuid v1.6.0、Echo v4.16.6、Fiber v3.8.0、chi v5.5.0、Beego v2.3.10、Hertz v0.10.6、sqlx v1.4.0、pgx v5.13.0、go-redis v9.24.1、MongoDB driver v2.11.0、Ent v0.14.6。
- 只收每个库的主模块，跳过嵌套 Go 模块（子目录含 `go.mod`）和 `package main` 包；不收录 Fiber v2 / MongoDB v1。
- 翻译只基于源码注释（`frameworks/en/*.json` → `frameworks/zh/*.json`），不复制官方中文站正文；保持 JSON 结构、`key/pkg/name/recv/sig/url/results/var_type/container/embedded/module/version/license/source` 不变，只改 `doc`/`package_doc`；`name` 为 Go 包声明名（如 `redis`、`laravel`）。
- 最终数据规模以设计稿第 3 节表格为准（17 库合计约 26,927 条 / 277 包）；实际数量与表列一致（若有偏差，以提取器实测为准并在实现报告中说明原因）。
- 离线、不新增运行时网络/文件读取；hover 卡片上限 16 KiB、Markdown 契约不变。
- 许可：每个新库的 LICENSE 及上游 NOTICE/第三方声明复制到 `third_party/<lib>/`；`plugin.toml` 许可补 `BSD-2-Clause`；两处打包白名单（`.github/workflows/build.yml`、`tools/marketplace/src/main.rs`）同步。
- 现有标准库与 Gin/GORM/Laravel Go/Goravel 行为不回归；`make data`、`go test`、`cargo test` 必须全绿。
- 工作树当前只有未跟踪 `.DS_Store`，不要提交它们；在 Task 1 开始前从 `main` 创建功能分支（如 `feat/framework-docs-0.3.0`），小步提交；不 push、不打 tag、不上传 release，除非用户明确要求（发布时再合回 `main`）。

## Review Focus

- **普通 import 的包名解析**：`import "github.com/redis/go-redis/v9"` 后写 `redis.NewClient`、`import "go.laravel.com"` 后写 `laravel.New` 必须命中；显式别名、点导入、stdlib 行为不能改变。
- **许可文案准确性**：Apache-2.0 / BSD-3-Clause / BSD-2-Clause / MIT 库的卡片底部必须显示各自许可证；stdlib 卡片仍走原有“开源来源”文案。
- **嵌套模块与 package main 泄漏**：`entc/integration`、`go-redis/extra/*`、`hertz/cmd/hz`、`zap/exp`、`viper/remote`、`pgx/testsetup` 等不得出现在 `docs.rs`/悬停结果中。
- **许可文件随包分发**：签名安装包内必须包含每个新库的 `third_party/<lib>/LICENSE*`（及上游 NOTICE 文件），不能只在仓库里。
- **翻译结构保真**：译文不得改动 `sig`/`key`/`url`/`name`/类型引用字段，不得漏包或漏条目；空 `doc` 可以保持为空，但 `package_doc` 必须为中文且非空。
- **大库数据量与体积**：`go-redis` 5,001 条、`beego` 3,457 条、`fiber` 3,065 条等全部保留，不能为省事删数据。

---

### Task 1: 提取器支持嵌套模块/package main 跳过与包声明名

**Files:**
- Modify: `tools/frameworks/main.go`
- Test: `tools/frameworks/main_test.go`

**Interfaces:**
- Consumes: 现有 `skipDir(rel)`、`skippedBy(rel, excludes)`、`parsePackage(dir, pkg)`。
- Produces:
  - `Pkg` 增加 `Name string \`json:"name"\``（Go 包声明名）。
  - 提取逻辑抽出可测函数 `collectPackages(root, module string, excludes []string) ([]Pkg, error)`；`main` 调用它。
  - 规则：子目录（非 root）存在 `go.mod` 时整个子树跳过；包内非测试 `.go` 声明 `package main` 时跳过该包；`parsePackage` 返回包声明名。

- [ ] **Step 0: 创建功能分支**

Run: `git checkout -b feat/framework-docs-0.3.0`
Expected: 切到新分支，工作区只有未跟踪 `.DS_Store`。

- [ ] **Step 1: 写失败测试**

在 `tools/frameworks/main_test.go` 增加 `TestCollectPackagesSkipsNestedModulesAndMain` 与 `TestCollectPackagesRecordsDeclaredName`（用 `t.TempDir()` 建最小模块树）：
- 根 `go.mod` + `package redis` 的 `client.go`（含导出函数）→ 产出 1 包，`Name == "redis"`，条目 1。
- 子目录 `extra/hook/` 自带 `go.mod` + 导出函数 → 不产出该包。
- 子目录 `cmd/tool/` 无 `go.mod`、只有 `package main` → 不产出该包。
- `_test.go` 里的 `package main` 不导致正常包被跳过。

- [ ] **Step 2: 运行测试确认失败**

Run: `cd tools/frameworks && go test ./... -run TestCollectPackages`
Expected: 编译失败（`collectPackages` / `Pkg.Name` 未定义）。

- [ ] **Step 3: 实现**

`tools/frameworks/main.go`：
- `Pkg` 结构体加 `Name string \`json:"name"\``。
- `parsePackage` 返回 `(entries []Entry, pkgDoc, pkgName string, err error)`；解析第一个有效 `.go` 文件时记录 `fileAst.Name.Name`；若该名为 `"main"` 就返回空结果（跳过整包）。
- 新建 `collectPackages(root, module string, excludes []string) ([]Pkg, error)`，保留现有 `WalkDir` + `skipDir` + `skippedBy` 行为，并在子目录相对路径非空且 `os.Stat(filepath.Join(path, "go.mod"))` 存在时 `filepath.SkipDir`；把 dir→pkg 拼接和 `packageDoc` 默认值逻辑迁入；`main` 只负责解析 flag、调用 `collectPackages`、排序/写文件/打印统计。
- 输出 JSON 的 `packages[].name` 即包声明名。

- [ ] **Step 4: 运行测试**

Run: `cd tools/frameworks && go test ./...`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add tools/frameworks/main.go tools/frameworks/main_test.go
git commit -m "feat(extractor): skip nested modules and package main, record package names"
```

---

### Task 2: builddocs 携带包名与 license 到 Entry/生成 Rust

**Files:**
- Modify: `tools/builddocs/parse.go`（`Entry` 结构体）
- Modify: `tools/builddocs/frameworks.go`（`frameworkPackage`、`loadFrameworks`）
- Modify: `tools/builddocs/generate.go`
- Test: `tools/builddocs/frameworks_test.go`、`tools/builddocs/generate_test.go`

**Interfaces:**
- Consumes: `frameworkData`（已有 `License string \`json:"license"\``）、`frameworkPackage`。
- Produces:
  - `Entry` 增加 `License string` 字段。
  - `frameworkPackage` 增加 `Name string \`json:"name"\``。
  - `loadFrameworks`：包级 `Entry.Name = pkg.Name`、`Entry.License = data.License`；所有 framework 条目 `Entry.License = data.License`。
  - `GenerateRust` 每个 `Entry` 输出 `license: "..."`（stdlib 为空串 `""`）。

- [ ] **Step 1: 写失败测试**

- `frameworks_test.go::TestLoadFrameworks` 的 JSON fixture 增加 `"name": "fw"` 和包内条目字段；断言包级条目 `Name == "fw"`、所有条目 `License == "MIT"`。
- 新增 `TestLoadFrameworksMissingPackageNameOrLicense`：缺 `name`/`license` 的旧 JSON 仍可加载（空字符串），不报错。
- `generate_test.go` 增加断言生成文本包含 `license: "MIT"` 与 `license: ""`。

- [ ] **Step 2: 运行测试确认失败**

Run: `cd tools/builddocs && go test ./...`
Expected: 编译失败或断言失败（字段不存在）。

- [ ] **Step 3: 实现**

按 Interfaces 修改三个文件；`frameworkData.License` 已存在，直接透传；`loadFrameworks` 对 package entry 也要设置 `License`。

- [ ] **Step 4: 运行测试并重新生成现有数据**

Run: `cd tools/builddocs && go test ./...`
Expected: PASS。
暂不执行 `make data`（Rust `Entry` 尚无 `license` 字段，Task 3 一起做）。

- [ ] **Step 5: 提交**

```bash
git add tools/builddocs
git commit -m "feat(builddocs): carry package name and license into generated entries"
```

---

### Task 3: Rust 运行时支持包名默认别名与按库许可文案

**Files:**
- Modify: `src/data/mod.rs`
- Modify: `src/hover/imports.rs`
- Modify: `src/hover/card.rs`
- Modify: 生成的 `src/data/docs.rs`（通过 `make data`）
- Test: `src/data/mod.rs`、`src/hover/imports.rs`、`src/hover/card.rs`（内联 `#[cfg(test)]`）

**Interfaces:**
- Consumes: 生成 `docs.rs` 的新 `license` 字段；Task 2 的包级 `Entry.Name`。
- Produces:
  - `Entry` 增加 `pub license: &'static str`。
  - `pub fn package_name(pkg: &str) -> Option<&'static str>`：不存在或 `Name` 为空返回 `None`。
  - `imports::parse` 对无显式别名的 import：`alias = data::package_name(&path).or_else(|| fallback default_alias)`；显式别名不变。
  - `card::render` 第三方页脚：`license` 非空时 `机器翻译（框架源码 {license}）`，为空时 `机器翻译（开源许可见 NOTICE）`；stdlib 分支不变。

- [ ] **Step 1: 更新 Rust 结构并重新生成数据（使其可编译）**

- `src/data/mod.rs`: `Entry` 加 `pub license: &'static str`；实现 `package_name`。
- 在 `src/hover/card.rs` 两个 `Entry { ... }` 测试 fixture 中补 `license: ""`。
- 运行 `make data`（使用 Task 2 的新生成器，现有 4 个框架 JSON 已有 `license: "MIT"`）。
- Run: `cargo test`
- Expected: 现有测试通过（生成 docs.rs 已带 `license` 字段）。

- [ ] **Step 2: 写失败测试**

- `src/hover/imports.rs` 测试：
  - `parse(&lex("import \"github.com/redis/go-redis/v9\""))` 的 alias 在数据存在后应为 `"redis"`；先用当前无数据的路径断言回退行为（置为 Task 15 的集成测试，这里只加 `explicit alias wins over package name` 与未知路径回退）。
  - 保留并运行现有 stdlib 默认别名测试（`net/http`→`http`、`math/rand/v2`→`rand`、显式 `h "net/http"`）。
- `src/hover/card.rs` 测试：
  - 构造 `Entry` fixture（第三方 pkg 含 `.`），`license: "Apache-2.0"` → 断言包含 `机器翻译（框架源码 Apache-2.0）`；
  - `license: "BSD-2-Clause"` 同理；
  - `license: ""` → 包含 `机器翻译（开源许可见 NOTICE）`；
  - 现有 `renders_a_framework_card` 断言包含 `MIT`。

- [ ] **Step 3: 实现**

- `src/data/mod.rs`：`package_name` 用 `package(pkg)` 查包级条目并返回非空 `entry.name`。
- `src/hover/imports.rs`：`parse_spec` 解析出 `path` 后，若 `alias.is_none()`，先查 `crate::data::package_name(&path)`，否则 `default_alias(&path)`。
- `src/hover/card.rs`：替换写死的 `MIT` 页脚（保留 `entry.pkg.contains('.')` 的第三方判断与 stdlib 分支）。

- [ ] **Step 4: 运行测试**

Run: `cargo test`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add src/data/mod.rs src/data/docs.rs src/hover/imports.rs src/hover/card.rs
git commit -m "feat(hover): resolve package-name import aliases and show per-library license"
```

---

### Task 4: 提取 17 个库的英文数据、许可与数据完整性测试

**Files:**
- Create: `frameworks/en/{cobra,viper,zap,logrus,testify,validator,uuid,echo,fiber3,chi,beego,hertz,sqlx,pgx,goredis,mongo2,ent}.json`
- Create: `third_party/<lib>/LICENSE*` 及上游 NOTICE/第三方声明（`cobra`、`viper`、`zap`、`logrus`、`testify`、`validator`、`uuid`、`echo`、`fiber`、`chi`、`beego`、`hertz`、`sqlx`、`pgx`、`go-redis`、`mongo-driver`、`ent`）
- Modify: `frameworks/SOURCE.md`
- Test: `tools/builddocs/frameworks_test.go`（新增 `TestFrameworkData`）

**Interfaces:**
- Consumes: Task 1 提取器；设计稿第 3 节版本表与 4.2 排除表。
- Produces: 每个库的 `frameworks/en/<file>.json`（含 `name`）与对应许可文件；`SOURCE.md` 来源表/再生成命令；`TestFrameworkData` 校验 en/zh 成对文件的结构、包名、CJK 文档与快照元数据。

- [ ] **Step 1: 写数据完整性测试**

在 `tools/builddocs/frameworks_test.go` 新增 `TestFrameworkData`：
- 对 `frameworks/en/` 下每个 `*.json`：
  - 若同名 `frameworks/zh/*.json` 不存在则跳过（翻译任务过程中允许未完成）；
  - 两者 `module/version/license/source` 相等；
  - 包数量、包顺序、每包 `pkg`、`name`、`entry` 数量、每条 `key/kind/recv/name/sig/url/results/var_type/container/embedded` 完全相等；
  - 每条非空 `doc` 与 `package_doc` 含至少一个汉字（`containsCJK`）；允许空 `doc` 保持为空；
  - 新库（非现有 4 个框架）要求 `name` 非空。
- 21 个预期文件名（现有 4 + 新 17）必须齐全的断言在 Task 15 再加入，避免翻译过程中间失败。

- [ ] **Step 2: 拉取源码并提取**

对每个库使用完整源码树（`git clone --depth 1 --branch <tag> https://github.com/<repo>.git /tmp/fw-<lib>` 或 `https://codeload.github.com/<repo>/tar.gz/refs/tags/<tag>`，勿用 Go proxy zip），然后：

```sh
cd tools/frameworks
go run . -root /tmp/fw-<lib> -module <module> -version <version> \
  -license <SPDX> -repo <repo-url> [-exclude <4.2 中的排除项>] \
  -out ../../frameworks/en/<file>.json
```

文件对应关系：`fiber3.json`（module `github.com/gofiber/fiber/v3`，repo `https://github.com/gofiber/fiber`）、`mongo2.json`（module `go.mongodb.org/mongo-driver/v2`，repo `https://github.com/mongodb/mongo-go-driver`）、其余用库名小写；`goredis`/`mongo2`/`fiber3` 的键名在 `tools/builddocs` 中自动由 JSON 的 `module` 决定，文件名不参与查找。
逐库核对输出 `packages=... entries=...` 与设计稿第 3 节表一致。

- [ ] **Step 3: 复制许可并更新 SOURCE.md**

- 从源码树根复制 LICENSE（Cobra 为 `LICENSE.txt`）到 `third_party/<lib>/`；若存在 `NOTICE`、`THIRD-PARTY-NOTICES`、`licenses/` 等上游声明文件，一并复制到同目录。
- `frameworks/SOURCE.md` 更新来源表（17 行：Framework/Version/Source/License/Included packages）和 `Regenerating` 命令（含上面的 `-exclude` 参数）；说明跳过嵌套模块、`package main` 和排除规则。
- 可选：为现有 `frameworks/en/laravel-go.json` 与 `frameworks/zh/laravel-go.json` 补 `name`（从 Laravel Go v0.3.0 源码提取包声明名；只添加 `name` 字段，不改译文）；若无法可靠提取则跳过并在报告中说明。

- [ ] **Step 4: 运行测试**

Run: `cd tools/builddocs && go test ./... -run TestFrameworkData`
Expected: PASS（此时 zh 只有现有 4 个，新库被跳过）。
Run: `cd tools/frameworks && go test ./...`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add frameworks/en frameworks/SOURCE.md third_party
git commit -m "feat(data): extract API snapshots and licenses for 17 Go libraries"
```

---

### Task 5: 翻译基础库 A（Cobra / Viper / uuid / validator / sqlx）

**Files:**
- Create: `frameworks/zh/{cobra,viper,uuid,validator,sqlx}.json`
- Modify: `frameworks/GLOSSARY.md`（补充 CLI/配置/校验/SQL 术语）

**Interfaces:**
- Consumes: `frameworks/en/<lib>.json`（Task 4）、`frameworks/GLOSSARY.md`。
- Produces: 与 en 结构完全一致的 `frameworks/zh/<lib>.json`。

**翻译规范（所有翻译任务通用）：**
- 仅替换 `doc` 与 `package_doc`；保留代码块、标识符、链接、段落/列表结构；`package_doc` 必须为中文且非空；不编造源码没有的行为。
- 使用 `frameworks/GLOSSARY.md` 术语；每个库把新领域术语追加到 GLOSSARY 的合适小节（保持现有格式）。
- 大文件可按包拆分翻译后用脚本合并，但最终 JSON 的包/条目顺序和字段必须与 en 一一对应；不要漏掉 `doc` 为空以外的条目。
- 完成每个库后运行：`cd tools/builddocs && go test ./... -run TestFrameworkData`，必须 PASS。

**本任务库与规模（包/条目）：** cobra 2/266、viper 1/223、uuid 1/83、validator 25/140、sqlx 3/233。
**额外断言（写入 Task 15）：** `github.com/spf13/cobra|Command|Execute`、`github.com/spf13/viper||New`（或实际存在的最常用构造）、`github.com/google/uuid||New`、`github.com/go-playground/validator/v10||New`、`github.com/jmoiron/sqlx||Connect`（以实际提取的 key 为准）。

- [ ] **Step 1: 翻译 5 个库的 en→zh JSON 并补 GLOSSARY**
- [ ] **Step 2: 校验**

Run: `cd tools/builddocs && go test ./... -run TestFrameworkData`
Expected: PASS（5 个新 zh 文件通过结构/中文校验）。

- [ ] **Step 3: 提交**

```bash
git add frameworks/zh frameworks/GLOSSARY.md
git commit -m "docs(zh): translate Cobra, Viper, uuid, validator and sqlx"
```

---

### Task 6: 翻译基础库 B（zap / logrus / Testify）

**Files:**
- Create: `frameworks/zh/{zap,logrus,testify}.json`
- Modify: `frameworks/GLOSSARY.md`（日志/测试断言/Mock 术语）

**Interfaces:** 同 Task 5 翻译规范。

**规模：** zap 7/734、logrus 5/318、testify 7/755。

- [ ] **Step 1: 翻译 3 个库的 en→zh JSON 并补 GLOSSARY**
- [ ] **Step 2: 校验** `cd tools/builddocs && go test ./... -run TestFrameworkData` → PASS
- [ ] **Step 3: 提交**
```bash
git add frameworks/zh frameworks/GLOSSARY.md
git commit -m "docs(zh): translate zap, logrus and Testify"
```

---

### Task 7: 翻译 Web A（Echo / chi）

**Files:**
- Create: `frameworks/zh/{echo,chi}.json`
- Modify: `frameworks/GLOSSARY.md`（路由/中间件/Context 术语）

**规模：** echo 2/889、chi 2/219。翻译规范同 Task 5。

- [ ] **Step 1: 翻译 echo、chi 并补 GLOSSARY**
- [ ] **Step 2: 校验** `cd tools/builddocs && go test ./... -run TestFrameworkData` → PASS
- [ ] **Step 3: 提交**
```bash
git add frameworks/zh frameworks/GLOSSARY.md
git commit -m "docs(zh): translate Echo and chi"
```

---

### Task 8: 翻译 Web B（Fiber v3）

**Files:**
- Create: `frameworks/zh/fiber3.json`
- Modify: `frameworks/GLOSSARY.md`（Fiber 术语）

**规模：** 41 包 / 3,065 条（建议按独立中间件包分批翻译再合并）。翻译规范同 Task 5。

- [ ] **Step 1: 翻译 fiber3 并补 GLOSSARY**
- [ ] **Step 2: 校验** `cd tools/builddocs && go test ./... -run TestFrameworkData` → PASS
- [ ] **Step 3: 提交**
```bash
git add frameworks/zh/fiber3.json frameworks/GLOSSARY.md
git commit -m "docs(zh): translate Fiber v3"
```

---

### Task 9: 翻译 Web C（Hertz）

**Files:**
- Create: `frameworks/zh/hertz.json`
- Modify: `frameworks/GLOSSARY.md`（Hertz 术语）

**规模：** 45 包 / 2,073 条。翻译规范同 Task 5。

- [ ] **Step 1: 翻译 hertz 并补 GLOSSARY**
- [ ] **Step 2: 校验** `cd tools/builddocs && go test ./... -run TestFrameworkData` → PASS
- [ ] **Step 3: 提交**
```bash
git add frameworks/zh/hertz.json frameworks/GLOSSARY.md
git commit -m "docs(zh): translate Hertz"
```

---

### Task 10: 翻译 Web D（Beego）

**Files:**
- Create: `frameworks/zh/beego.json`
- Modify: `frameworks/GLOSSARY.md`（Beego/ORM/Web 术语）

**规模：** 65 包 / 3,457 条（按 server/web、client/orm、core/* 分批翻译再合并）。翻译规范同 Task 5。

- [ ] **Step 1: 翻译 beego 并补 GLOSSARY**
- [ ] **Step 2: 校验** `cd tools/builddocs && go test ./... -run TestFrameworkData` → PASS
- [ ] **Step 3: 提交**
```bash
git add frameworks/zh/beego.json frameworks/GLOSSARY.md
git commit -m "docs(zh): translate Beego"
```

---

### Task 11: 翻译数据层 A（pgx）

**Files:**
- Create: `frameworks/zh/pgx.json`
- Modify: `frameworks/GLOSSARY.md`（PostgreSQL/连接池/类型编解码术语）

**规模：** 12 包 / 2,741 条。翻译规范同 Task 5。

- [ ] **Step 1: 翻译 pgx 并补 GLOSSARY**
- [ ] **Step 2: 校验** `cd tools/builddocs && go test ./... -run TestFrameworkData` → PASS
- [ ] **Step 3: 提交**
```bash
git add frameworks/zh/pgx.json frameworks/GLOSSARY.md
git commit -m "docs(zh): translate pgx"
```

---

### Task 12: 翻译数据层 B（go-redis）

**Files:**
- Create: `frameworks/zh/goredis.json`
- Modify: `frameworks/GLOSSARY.md`（Redis 命令/客户端/Pipeline 术语）

**规模：** 7 包 / 5,001 条（根包命令很多，按命令族分批翻译再合并；包 `name` 必须为 `redis`）。翻译规范同 Task 5。

- [ ] **Step 1: 翻译 goredis 并补 GLOSSARY**
- [ ] **Step 2: 校验** `cd tools/builddocs && go test ./... -run TestFrameworkData` → PASS
- [ ] **Step 3: 提交**
```bash
git add frameworks/zh/goredis.json frameworks/GLOSSARY.md
git commit -m "docs(zh): translate go-redis"
```

---

### Task 13: 翻译数据层 C（MongoDB driver v2）

**Files:**
- Create: `frameworks/zh/mongo2.json`
- Modify: `frameworks/GLOSSARY.md`（MongoDB/BSON/选项术语）

**规模：** 26 包 / 3,820 条。翻译规范同 Task 5。

- [ ] **Step 1: 翻译 mongo2 并补 GLOSSARY**
- [ ] **Step 2: 校验** `cd tools/builddocs && go test ./... -run TestFrameworkData` → PASS
- [ ] **Step 3: 提交**
```bash
git add frameworks/zh/mongo2.json frameworks/GLOSSARY.md
git commit -m "docs(zh): translate MongoDB Go driver v2"
```

---

### Task 14: 翻译数据层 D（Ent）

**Files:**
- Create: `frameworks/zh/ent.json`
- Modify: `frameworks/GLOSSARY.md`（Ent Schema/Edge/Field/Codegen 术语）

**规模：** 26 包 / 2,910 条（排除 `entc/integration` 后）。翻译规范同 Task 5。

- [ ] **Step 1: 翻译 ent 并补 GLOSSARY**
- [ ] **Step 2: 校验** `cd tools/builddocs && go test ./... -run TestFrameworkData` → PASS
- [ ] **Step 3: 提交**
```bash
git add frameworks/zh/ent.json frameworks/GLOSSARY.md
git commit -m "docs(zh): translate Ent"
```

---

### Task 15: 集成断言与 Rust 行为测试

**Files:**
- Modify: `tools/builddocs/frameworks_test.go`
- Modify: `src/hover/imports.rs`、`src/hover/resolve.rs`、`src/hover/card.rs`、`src/data/mod.rs`（测试）
- Regenerate: `src/data/docs.rs`（`make data`）

**Interfaces:**
- Consumes: 全部 21 个框架 zh JSON、Task 3 的 `package_name`/license footer。
- Produces: 覆盖成功标准 1–4 的回归测试。

- [ ] **Step 1: 启用完整文件断言并更新快照测试**

- `TestFrameworkFilesPresent`：断言 `frameworks/zh` 至少包含 21 个预期文件，且每个文件 `packages` 非空。
- `TestFrameworkSnapshot`：最小条目数阈值提高到实际总量以下的安全值（如 40,000）；补充每库代表 key 断言（从实际提取结果挑选：至少每库一个包级说明、一个函数/方法、一个类型/字段，且 `Doc` 含 CJK）；补充许可断言（cobra/beego/hertz/mongo2/ent 为 `Apache-2.0`，uuid 为 `BSD-3-Clause`，goredis 为 `BSD-2-Clause`，其余 `MIT`）；补充包名断言（`github.com/redis/go-redis/v9` → `redis`、`go.laravel.com` → `laravel`（若已补名））；补充排除断言（`entgo.io/ent/entc/integration/`、`validator/v10/_examples/`、`github.com/redis/go-redis/v9/extra/`、`github.com/cloudwego/hertz/cmd/hz`、`go.uber.org/zap/exp`、`github.com/spf13/viper/remote` 均不存在）。

- [ ] **Step 2: 运行数据测试并生成 docs.rs**

Run: `cd tools/frameworks && go test ./...` → PASS
Run: `cd tools/builddocs && go test ./...` → PASS
Run: `make data` → PASS，记录输出条目数。

- [ ] **Step 3: 补充 Rust 行为测试**

- `src/data/mod.rs`：`package_name("github.com/redis/go-redis/v9") == Some("redis")`；未知包返回 `None`。
- `src/hover/imports.rs`：
  - `import "github.com/redis/go-redis/v9"` → alias `redis`；
  - `import r "github.com/redis/go-redis/v9"` → alias `r`（显式优先）；
  - `import "github.com/go-playground/validator/v10"` → `validator`；`math/rand/v2` → `rand` 不变。
- `src/hover/resolve.rs`：源码 `import "github.com/redis/go-redis/v9"\nfunc f(c *redis.Client) { c.Ping(ctx) }` 指向 `Ping` 返回条目；`redis.NewClient` 的 `NewClient` 可命中；包名 `redis` 悬停前导标识符返回包概览。再补一个 `cobra.Command.Execute` / `echo.Context.JSON` 的包级/方法悬停用例。
- `src/hover/card.rs`：已有 license 用例（Task 3）；再用真实条目断言 `goredis` 卡片包含 `BSD-2-Clause`、`beego` 卡片包含 `Apache-2.0`、`gin` 卡片包含 `MIT`。

- [ ] **Step 4: 全量 Rust 测试**

Run: `cargo test`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add tools/builddocs src/data/docs.rs src/data/mod.rs src/hover/imports.rs src/hover/resolve.rs src/hover/card.rs
git commit -m "test: assert framework snapshots, package aliases and license footers"
```

---

### Task 16: 文档、版本、打包白名单与本地打包验证

**Files:**
- Modify: `plugin.toml`、`Cargo.toml`
- Modify: `README.md`、`NOTICE.md`、`frameworks/SOURCE.md`
- Modify: `.github/workflows/build.yml`
- Modify: `tools/marketplace/src/main.rs`
- Modify: `marketplace/plugins/woshijxh.go-chinese-document.toml`（仅发布后登记版本时；见 Step 5）

**Interfaces:**
- Consumes: Task 4 的 third_party 文件、Task 15 的全量数据。
- Produces: v0.3.0 元数据、完整打包白名单与本地签名包。

- [ ] **Step 1: 更新版本与文档**

- `Cargo.toml` 与 `plugin.toml`：`version = "0.3.0"`；`plugin.toml` 的 `license` 加 `BSD-2-Clause`；`description` 增加 17 个框架/库概述；`change-notes` 最上方加 `0.3.0` 摘要（含两处修复与数据量、体积）。
- `README.md`：功能/框架文档列表补 17 个库及版本、排除说明（嵌套模块/package main 不收）、“新功能（0.3.0）”、真机验证清单补每个库的代表悬停样例（含 `redis.NewClient` 与 `laravel.New` 普通 import 验证、许可文案检查）。
- `NOTICE.md`：逐库新增来源、版本、许可与机器翻译声明（非 MIT 库写清 SPDX 与版权行），说明上游 NOTICE/第三方声明文件位置。
- `frameworks/SOURCE.md`：核对 17 行表格与重新生成命令完整。

- [ ] **Step 2: 更新打包白名单**

- `.github/workflows/build.yml` 的 `zip` 命令列出全部新增 `third_party/...` LICENSE 与 NOTICE 文件（路径以实际文件为准）。
- `tools/marketplace/src/main.rs` 的 `for license in [...]` 列表加入相同路径。
- 两处列表保持一致；可把列表抽成常量避免漂移（如不抽，逐行同步）。

- [ ] **Step 3: 构建与测试**

Run:
```sh
make data
cd tools/frameworks && go test ./...
cd ../builddocs && go test ./...
cd ../.. && cargo test
cargo build --release --target wasm32-wasip2
```
Expected: 全部 PASS；记录 `ls -lh dist/plugin.wasm` 与 `src/data/docs.rs` 大小（与设计稿估算对照，写入实现报告）。

- [ ] **Step 4: 本地签名打包并检查包内容**

Run:
```sh
cp target/wasm32-wasip2/release/go_chinese_document.wasm dist/plugin.wasm
make marketplace-pack
unzip -l woshijxh.go-chinese-document-0.3.0.oiplugin
```
Expected: 生成 `woshijxh.go-chinese-document-0.3.0.oiplugin`；包内包含 `plugin.toml`、`dist/plugin.wasm`、`LICENSE`、`NOTICE.md`、`README.md`、`settings.schema.json`、`icon.svg` 以及全部 `third_party/**/LICENSE*` / NOTICE 文件。记录体积与 SHA-256。

- [ ] **Step 5: 提交（不发布）**

```bash
git add plugin.toml Cargo.toml README.md NOTICE.md frameworks/SOURCE.md .github/workflows/build.yml tools/marketplace/src/main.rs
git commit -m "release: prepare v0.3.0 metadata, docs and packaging"
```

不执行 tag/push/release 上传/marketplace PR；发布与 manifest 登记在用户确认后再做（沿用 v0.2.0 流程）。

---

## 翻译执行与验证备忘

- 所有翻译任务完成后应能通过：`cd tools/builddocs && go test ./...`、`make data`、`cargo test`。
- 若 `TestFrameworkData` 报某库结构不一致，优先用脚本对比 en/zh 的字段差异，修复 zh 而不是改 en/测试放宽。
- 若某个上游源码树缺少 LICENSE 或 NOTICE 文件，回头核对源码根/子目录实际文件名，不要凭空生成许可证文本；如确实没有，在报告中说明。
- 若实测条目数与设计稿表偏差 > 2%，先排查是否误纳入嵌套模块/`package main` 或漏掉排除目录，再更新设计稿/计划并报告。
