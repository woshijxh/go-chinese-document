# Framework data sources

Pinned snapshots used by the framework hover cards. The extractor only parses
source; it never builds or runs it.

| Framework | Version | Source | License | Included packages |
| --- | --- | --- | --- | --- |
| Gin | v1.12.0 | https://github.com/gin-gonic/gin/tree/v1.12.0 | MIT | `gin`, `binding`, `render`, `ginS`, `codec/json` |
| GORM | v1.31.2 | https://github.com/go-gorm/gorm/tree/v1.31.2 | MIT | `gorm`, `clause`, `logger`, `migrator`, `schema`, `callbacks`, `utils` |

Excluded: `internal`, `examples`, `testdata`, `vendor`, and GORM's `utils/tests`
test helper. `utils/tests` is not an API package.

## Translation

`frameworks/en/` is the extractor output (English doc comments, signatures, and
type references). `frameworks/zh/` is the Simplified Chinese copy used by the
plugin build. The translations are machine-generated and use the glossary in
`GLOSSARY.md`; common APIs are cross-checked against the official documentation:

- Gin: https://gin-gonic.com/zh-cn/docs/ (MIT)
- GORM: https://gorm.io/zh_CN/docs/ (used only as a terminology/accuracy
  reference; the GORM website repository has no redistribution license, so its
  text is not copied into this project)

Every framework card carries a `pkg.go.dev` link. The data is a snapshot: a
newer or older framework version may differ. With “只显示中文文档” off, symbols
outside the snapshot fall back to the normal gopls hover; with it on, they show
no hover because the host removes gopls' hover feature.

## Regenerating

```sh
git clone --depth 1 --branch v1.12.0 https://github.com/gin-gonic/gin.git /tmp/gin-src
git clone --depth 1 --branch v1.31.2 https://github.com/go-gorm/gorm.git /tmp/gorm-src
cd tools/frameworks
go run . -root /tmp/gin-src -module github.com/gin-gonic/gin -version v1.12.0 \
  -license MIT -repo https://github.com/gin-gonic/gin -out ../../frameworks/en/gin.json
go run . -root /tmp/gorm-src -module gorm.io/gorm -version v1.31.2 \
  -license MIT -repo https://github.com/go-gorm/gorm -out ../../frameworks/en/gorm.json
```

Then translate the `doc`/`package_doc` fields into `frameworks/zh/` and run
`make data`.
