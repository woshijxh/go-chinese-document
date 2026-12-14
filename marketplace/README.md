# 插件市场发布（l0ng-ai/openidea-plugins 登记）

本目录是提交到登记仓库的待提交内容，供对照核验，不随插件包分发。

## 身份与密钥

| | |
|---|---|
| 发布者 id | `woshijxh`（插件 id 前缀：`woshijxh.*`） |
| 公钥 | `voWe2wG3cUGPw+voQGJnoXe5WCfONQJFqCvFqZIzP2c=` |
| 私钥 | 项目根目录 `woshijxh.key`（已被 `.gitignore` 的 `*.key` 排除，**绝不提交**） |
| 当前版本 | `0.1.8` |
| 签名包 SHA-256 | `28b6d152f9348e6b23c46effed6fa31030deb80883d48f206f512b5fd55e00b8` |

私钥务必异地备份；泄露或丢失时在登记仓库开 issue 申请吊销/换钥。

## 发新版本

1. 同步 `plugin.toml`、`Cargo.toml`、`Cargo.lock` 的版本。
2. `make marketplace-pack`（用 `woshijxh.key` 签名，输出 `woshijxh.go-chinese-document-<version>.oiplugin`）。
3. 打 tag、推送；CI 创建 Release 后，用签名包和对应 `SHA256SUMS` 覆盖 Release 资产。
4. 在 `plugins/woshijxh.go-chinese-document.toml` 追加 `[[versions]]`（旧版本保留）。
5. 向 [l0ng-ai/openidea-plugins](https://github.com/l0ng-ai/openidea-plugins) 提交 PR：
   - `publishers/woshijxh.toml`
   - `plugins/woshijxh.go-chinese-document.toml`

登记仓库 CI 会校验 SHA-256、`openidea-plugin check` 和发布者签名，然后发布索引；OpenIDEA 约一小时内并入市场。
