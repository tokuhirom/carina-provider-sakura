# さくらのクラウドへのフィードバック：sakumock、sacloud/guide、sacloud-sdk-go

> **注記**：このフィードバックは、このプロバイダの開発中の観察をもとに AI（Claude）が作成したものです。誤りや推測が含まれている可能性があります。

[さくらのクラウドへのフィードバック](README.md)の一部です。提案には「問題」「IaC への影響」「提案」を、観察記録にはその元になった日付（JST）付きの記録を書いています。

## 提案

<a id="sakumock-bearer"></a>

### sakumock で Bearer トークンを受け付ける

**問題**：sakumock v0.17.0 のシンプル MQ のコントロールプレーンは HTTP Basic しか受け付けません（`simplemq/route.go` の `basicAuthMiddleware`）。NoSQL と専用ストレージの仕様は sacloud-sdk-go にありますが、モックがありません。

**IaC への影響**：サービスプリンシパルの鍵を使うクライアントは、ヘッダを書き換えないと sakumock で試験できません。

**提案**：Basic を受け付けるところでは、空でない Bearer トークンも受け付けてください。残りのサービスのモックも追加していただけると助かります。

## 観察記録

### sakumock の対応範囲

- **シンプル MQ のコントロールプレーンが HTTP Basic しか受け付けない（2026-12-13）**：sakumock v0.17.0 は `/commonserviceitem` のすべてのルートを `basicAuthMiddleware`（`simplemq/route.go`）で包んでいて、`Authorization: Bearer ...` には `401` を返します。サービスプリンシパルの鍵で認証するクライアントは Bearer トークンを送るので、そのままでは sakumock のシンプル MQ のコントロールプレーンを使えません。セキュリティコントロールのモックは認証情報を一切確認しません。このリポジトリの E2E テストはプロキシでヘッダを書き換えています。データプレーンと同じく空でない Bearer トークンを受け付けるようにすれば、サービスプリンシパルを使うクライアントもそのまま試験できます。
- **sacloud-sdk-go にあって sakumock にない仕様（2026-12-13）**：sacloud-sdk-go v0.9.0 には NoSQL（`api/nosql/openapi`）と専用ストレージ（`api/dedicated-storage`）の OpenAPI ドキュメントがありますが、sakumock のサービスはありません。これらのリソースは手書きのフェイクでしか試験できません。

### sacloud/guide（プロファイルの仕様）

- **プロファイルの仕様の誤字とキー名の不一致（2026-12-13）**：<https://github.com/sacloud/guide> の `profile/README.md` には `~/config/sakura/current`（`.config` の先頭のドットが抜けている）と「profila-name」という誤記があります。v0 の表ではキー名が `ServicePrincipalKeyKID` ですが、v0 の例 `profile/v0.json` では `ServicePrincipalKeyID` になっています。
- **プロファイルの選択の優先順位が定められていない（2026-12-13）**：ガイドはプロファイルの置き場所と `current` ファイルを定めていますが、`SAKURA_PROFILE`、ツールのフラグ、ツールの設定項目が `current` に対してどの順で優先されるかは書かれていません。このプロバイダは sacloud-sdk-go の `common/saclient` に従っています（フラグ > `SAKURA_PROFILE` > ツールの設定項目 > `current` > `default`）。ガイドに明記していただければ、サードパーティのツールも揃えられます。

### sacloud-sdk-go

- **`current` ファイルがないとプロファイルなしになり、`default` が使われない（2026-12-13）**：プロファイルのガイドは既定のプロファイル名を `default` としていますが、sacloud-sdk-go v0.9.1（`common/saclient/parameter.go` の `populateProfileName`）は、フラグ、`SAKURA_PROFILE`、Terraform の設定項目、`current` ファイルのいずれかで指定されたときにしかプロファイルを読みません。`~/.config/sakura/default/config.yaml` だけを持つ利用者は認証情報を得られません。`carina-sakura` は、`default` があって他に何も指定されていないときに SDK へ `SAKURA_PROFILE=default` を渡して回避しています。
