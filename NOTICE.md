# NOTICE

## 数据来源

- 中文文档数据：`SMILEWYH/go-docs-zh`，commit
  `87fa9df8e0e3712bcc33e7248d60792333b016f4`，Go 1.27.1 快照。
- 该仓库是个人维护的**非官方**中文译本，不是 Go 项目发布的官方中文版。
  每条悬浮卡片都标注“社区译本（非官方）”，并链接到 pkg.go.dev 的官方英文原文。
- 上游快照与许可文本保存在 `third_party/go-docs-zh/`。

## 许可

- 本项目代码：MIT（见 `LICENSE`）。
- OpenIDEA Plugin SDK（`openidea-plugin`，tag v0.1.59）：Apache-2.0；随 `dist/plugin.wasm` 分发，全文见 `third_party/openidea-sdk/LICENSE`。
- 其他 Rust 依赖（如 `toml`、`serde`、`winnow`）：按其 MIT / Apache-2.0 许可分发。
- 中文文档数据：BSD-3-Clause，Copyright 2009 The Go Authors。全文如下。
- Gin 文档数据：基于 `gin-gonic/gin` v1.12.0（MIT，Copyright (c) 2014 Manuel Martínez-Almeida）源码注释的机器翻译；官方中文站 `gin-gonic.com`（MIT）用于术语校对；全文见 `third_party/gin/LICENSE`。
- GORM 文档数据：基于 `go-gorm/gorm` v1.31.2（MIT，Copyright (c) 2013-present Jinzhu）源码注释的机器翻译；官方中文站 `gorm.io/zh_CN` 仅用于术语和准确性核对，未复制其文本；全文见 `third_party/gorm/LICENSE`。
- Laravel Go 文档数据：基于 `laravel/go-framework` v0.3.0（MIT，Copyright (c) Laravel Holdings Inc.）源码注释的机器翻译；全文见 `third_party/laravel-go/LICENSE.md`。
- Goravel 文档数据：基于 `goravel/framework` v1.18.1（MIT，Copyright (c) 2021 goravel）源码注释的机器翻译；官方中文文档 `goravel/docs` 的 `zh_CN` 目录（MIT）用于术语和包级说明核对，未复制其正文；全文见 `third_party/goravel/LICENSE`。
- 以下 17 个库的文档数据均基于各库固定版本源码注释的机器翻译，未复制上游文档正文。来源、版本、许可与版权信息：
  - Cobra：`github.com/spf13/cobra` v1.10.2，Apache-2.0（SPDX: Apache-2.0）；上游 `LICENSE.txt` 为 Apache License 2.0 标准文本（未附单独版权行），见 `third_party/cobra/LICENSE.txt`。
  - Viper：`github.com/spf13/viper` v1.21.0，MIT，Copyright (c) 2014 Steve Francia，见 `third_party/viper/LICENSE`。
  - zap：`go.uber.org/zap` v1.28.0，MIT，Copyright (c) 2016-2024 Uber Technologies, Inc.，见 `third_party/zap/LICENSE`。
  - logrus：`github.com/sirupsen/logrus` v1.10.2，MIT，Copyright (c) 2014 Simon Eskildsen，见 `third_party/logrus/LICENSE`。
  - Testify：`github.com/stretchr/testify` v1.12.1，MIT，Copyright (c) 2012-2020 Mat Ryer, Tyler Bunnell and contributors.，见 `third_party/testify/LICENSE`。
  - validator：`github.com/go-playground/validator/v10` v10.30.6，MIT，Copyright (c) 2015 Dean Karn，见 `third_party/validator/LICENSE`。
  - uuid：`github.com/google/uuid` v1.6.0，BSD-3-Clause（SPDX: BSD-3-Clause），Copyright (c) 2009,2014 Google Inc. All rights reserved.，见 `third_party/uuid/LICENSE`。
  - Echo：`github.com/labstack/echo/v4` v4.16.6，MIT，Copyright (c) 2021 LabStack，见 `third_party/echo/LICENSE`。
  - Fiber：`github.com/gofiber/fiber/v3` v3.8.0，MIT，Copyright (c) 2019-present Fenny and Contributors，见 `third_party/fiber/LICENSE`。
  - chi：`github.com/go-chi/chi/v5` v5.5.0，MIT，Copyright (c) 2015-present Peter Kieltyka (https://github.com/pkieltyka), Google Inc.，见 `third_party/chi/LICENSE`。
  - Beego：`github.com/beego/beego/v2` v2.3.10，Apache-2.0（SPDX: Apache-2.0），Copyright 2014 Beego，见 `third_party/beego/LICENSE`。
  - Hertz：`github.com/cloudwego/hertz` v0.10.6，Apache-2.0（SPDX: Apache-2.0），Copyright 2022 CloudWeGo Authors（`NOTICE`）；上游 `LICENSE` 为 Apache License 2.0 标准文本，另含 `third_party/hertz/NOTICE` 与 `third_party/hertz/licenses/` 下第三方声明（Echo、fasthttp、fsnotify、Gin、go-version、protobuf、protoreflect、sprig、yaml）。
  - sqlx：`github.com/jmoiron/sqlx` v1.4.0，MIT，Copyright (c) 2013, Jason Moiron，见 `third_party/sqlx/LICENSE`。
  - pgx：`github.com/jackc/pgx/v5` v5.13.0，MIT，Copyright (c) 2013-2021 Jack Christensen，见 `third_party/pgx/LICENSE`。
  - go-redis：`github.com/redis/go-redis/v9` v9.24.1，BSD-2-Clause（SPDX: BSD-2-Clause），Copyright (c) 2013 The github.com/redis/go-redis Authors.，见 `third_party/go-redis/LICENSE`。
  - MongoDB Go driver：`go.mongodb.org/mongo-driver/v2` v2.11.0，Apache-2.0（SPDX: Apache-2.0）；上游 `LICENSE` 为 Apache License 2.0 标准文本（未附单独版权行），另含 `third_party/mongo-driver/THIRD-PARTY-NOTICES`（AWS SDK for Go、Stripe 等第三方声明）。
  - Ent：`entgo.io/ent` v0.14.6，Apache-2.0（SPDX: Apache-2.0）；上游 `LICENSE` 为 Apache License 2.0 标准文本（未附单独版权行），见 `third_party/ent/LICENSE`。

```
Copyright 2009 The Go Authors.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * Neither the name of Google LLC nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## 参考

- `XY-JX/chinese-php-document-openidea`（MIT）：PHP 中文文档插件的交互参考；项目设置同步逻辑改编自该项目的 `settings_sync`。
