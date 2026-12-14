# さくらのクラウドへのフィードバック：IaC から見た API と仕様

> **注記**：このディレクトリのフィードバックは、このプロバイダの開発中の観察をもとに AI（Claude）が作成したものです。誤りや推測が含まれている可能性があります。

このプロバイダを作る中で気づいた点と改善提案です。メンテナがさくらインターネットへそのまま伝えられる形で書いています（さくらインターネットの方々は日本語話者なので、このディレクトリは日本語で書きます）。このファイルには提案の一覧と、複数の API にまたがる話をまとめています。API ごとの話はそれぞれのファイルにあります。

| ファイル | 対象 |
| -------- | ---- |
| [security-control.md](security-control.md) | セキュリティコントロール |
| [simple-mq.md](simple-mq.md) | シンプル MQ のキュー |
| [kms-secret-manager.md](kms-secret-manager.md) | KMS とシークレットマネージャ |
| [simple-notification.md](simple-notification.md) | シンプル通知 |
| [eventbus.md](eventbus.md) | イベントバス |
| [iam.md](iam.md) | IAM |
| [object-storage.md](object-storage.md) | オブジェクトストレージ |
| [apprun-shared.md](apprun-shared.md) | AppRun 共用型 |
| [apigw.md](apigw.md) | API ゲートウェイ |
| [monitoring-suite.md](monitoring-suite.md) | モニタリングスイート |
| [cloudhsm.md](cloudhsm.md) | CloudHSM |
| [networking-suite.md](networking-suite.md) | ネットワーキングスイート |
| [addon.md](addon.md) | アドオン |
| [tooling.md](tooling.md) | sakumock、sacloud/guide、sacloud-sdk-go |

各ファイルは 2 部構成です。

- **提案**：具体的な変更案です。「問題」「IaC への影響」「提案」の 3 点で書いているので、そのまま伝えられます。
- **観察記録**：提案の元になった、日付（JST）付きの記録です。仕様の参照先はポータルの OpenAPI ドキュメント（<https://manual.sakura.ad.jp/api/cloud/portal/>）で、`openapi/` に置いたもの（sacloud/sakumock v0.17.0 から取得）を指します。

ここでの指摘を API に依存しない形にまとめたレビュー観点を、[IaC を作りやすい API のためのレビュー観点](../../guidelines/iac-friendly-api-review.md)に置いています。

気づいたことは観察記録に追加し、直し方が見えたら提案も書いてください。特定の API の話はその API のファイルに、複数の API にまたがる話はこのファイルに書きます。

優先度は次のとおりです。**P1**：宣言的な管理が危険、または不可能になるもの。**P2**：回避策や余計なリクエストが必要になるもの、または不要な差分が出るもの。**P3**：コード生成器を壊す仕様上の不備。

## 提案の一覧

| 提案 | API | 優先度 |
| ---- | --- | ------ |
| [すべての仕様にサービスプリンシパル（Bearer）認証を記載する](#bearer-auth) | すべて | P1 |
| [作成を冪等にする](#idempotent-create) | セキュリティコントロール、`/commonserviceitem`、IAM | P1 |
| [契約作成のレスポンスで作成した契約を返す](apigw.md#apigw-subscription-response) | API ゲートウェイ | P1 |
| [ユーザーの認証情報を丸ごと置き換えられるようにする](apigw.md#apigw-replace-credentials) | API ゲートウェイ | P2 |
| [証明書の RSA・ECDSA の組を削除できるようにし、名前だけを変えられるようにする](apigw.md#apigw-replace-certificate) | API ゲートウェイ | P2 |
| [保持期間を作成・更新のリクエストで指定できるようにする](monitoring-suite.md#monitoring-retention-in-body) | モニタリングスイート | P2 |
| [ピア作成のレスポンスで作成したピアを返し、ピア単体を取得できるようにする](cloudhsm.md#cloudhsm-peer-response) | CloudHSM | P2 |
| [ペアリング用のシークレットキーを読み取りのレスポンスに含めない](cloudhsm.md#cloudhsm-secret-in-responses) | CloudHSM | P2 |
| [取得のレスポンスで作成時の指定値を返す](addon.md#addon-read-returns-request) | アドオン | P2 |
| [デプロイ中のリソースグループを 404 にしない](addon.md#addon-get-while-deploying) | アドオン | P2 |
| [作成をクライアントの名前またはトークンで冪等にする](addon.md#addon-idempotent-create) | アドオン | P1 |
| [シークレットの「新規作成のみ」の書き込み](kms-secret-manager.md#secret-create-only) | シークレットマネージャ | P1 |
| [IAM ポリシーのバインディング単位の更新、または同時更新の制御](iam.md#iam-policy-bindings) | IAM | P1 |
| [イベントバスでサービスプリンシパルの認証情報を使えるようにする](eventbus.md#eventbus-sp-credentials) | イベントバス | P1 |
| [書き込み専用の認証情報を、有無の確認と削除ができるようにする](eventbus.md#eventbus-secret-state) | イベントバス | P2 |
| [作成リクエストでリソースの状態をすべて指定できるようにする](#full-state-on-create) | シンプル MQ、IAM | P2 |
| [`PUT` で省略したフィールドの扱いを定める](#put-omitted-fields) | `/commonserviceitem`、API ゲートウェイ | P2 |
| [読み取り専用・管理対象外のフィールドをリクエストで必須にしない](simple-notification.md#no-readonly-in-requests) | シンプル通知 | P2 |
| [削除の意味と 404 を明示する](security-control.md#delete-semantics) | セキュリティコントロール、KMS | P2 |
| [KMS の鍵破棄を設定可能にする、または仕様を明記する](kms-secret-manager.md#kms-destruction) | KMS | P2 |
| [API ごとにエンドポイントを 1 つに定めて明記する](#one-endpoint) | セキュリティコントロール、KMS、シークレットマネージャ、`/cloud/1.1` | P2 |
| [絞り込みを通常のクエリパラメータにする](#query-filters) | `/commonserviceitem` | P2 |
| [1 件ずつ取得できる API](#single-item-reads) | IAM、シークレットマネージャ、オブジェクトストレージ | P2 |
| [文字列に埋め込んだ JSON をやめ、構造化したフィールドにする](#structured-fields) | イベントバス、セキュリティコントロール | P2 |
| [フィールドの型を 1 つにし、送受信で揃える](#one-type-per-field) | イベントバス、`/commonserviceitem`、IAM | P2 |
| [「すべて」の表現を 1 つに決める](security-control.md#canonical-all) | セキュリティコントロール | P2 |
| [判別子付きの union にする](#discriminated-unions) | セキュリティコントロール、シンプル通知 | P3 |
| [妥当で一貫したスキーマにする](#valid-schemas) | IAM、KMS、シークレットマネージャ、AppRun 共用型、API ゲートウェイ、エラー | P3 |
| [バージョン管理された、OpenAPI のバージョンを揃えた仕様の配布](#spec-distribution) | すべて | P3 |
| [フェデレーション API とサイト API の使い分けを機械可読にする](object-storage.md#object-storage-bases) | オブジェクトストレージ | P3 |
| [vCPU とメモリの組み合わせを機械可読にする](apprun-shared.md#apprun-cpu-memory) | AppRun 共用型 | P3 |
| [sakumock で Bearer トークンを受け付ける](tooling.md#sakumock-bearer) | sakumock | P3 |

## 複数の API にまたがる提案

<a id="bearer-auth"></a>

### すべての仕様にサービスプリンシパル（Bearer）認証を記載する

**問題**：どの API もサービスプリンシパルのトークンを受け付けますが、仕様に書かれているのは `BasicAuth` だけです（たとえばセキュリティコントロールの仕様は `security: [BasicAuth]`）。RFC 7523 によるトークン交換は IAM の `POST /service-principals/oauth2/token` の説明文にしか書かれておらず、そのクレームも sacloud-sdk-go と食い違っています（`exp` が 5 分か 10 分か、`nbf` の有無、有効期限をどのフィールドで判断するか）。

**IaC への影響**：仕様から生成したクライアントは API キーにしか対応できず、どのツールも Go SDK を読んでトークンの流れを再現しています。

**提案**：すべてのドキュメントで、`BasicAuth` と並べて Bearer（または OAuth2 の JWT Bearer）のセキュリティスキームを記載してください。あわせて、トークン交換の規範となる短いページを用意してください。必須のクレーム、許される有効期間と時刻のずれ、有効期限を示すレスポンスのフィールド、1 つのトークンを複数の API やゾーンで使えるかどうか、を書いていただけると助かります。

<a id="idempotent-create"></a>

### 作成を冪等にする

**問題**：作成 API がクライアント側のトークンを受け付けません。対象は `POST /automated_actions`、`POST /commonserviceitem`（キュー、通知先、通知グループ、ルーティング、イベントバスの各リソース）、IAM の `POST /folders`、`/groups`、`/service-principals`、`/service-principals/{id}/keys/upload-key` です。名前も一意ではありません。

**IaC への影響**：作成がタイムアウトすると、リソースができたかどうかをツールが判断できません。再試行すると重複して作られることがあり、`automatedActionLimit` のような上限も消費します。このプロバイダは一覧を取得して完全に一致するものが 1 件だけあれば採用し、それ以外は諦めています。アップロードした鍵ではそれすらできません。

**提案**：すべての作成 API で `Idempotency-Key` ヘッダ（またはクライアントトークンのフィールド）を受け付け、同じキーでの再送には少なくとも 24 時間、最初の結果を返すようにしてください。

<a id="full-state-on-create"></a>

### 作成リクエストでリソースの状態をすべて指定できるようにする

**問題**：シンプル MQ の `CreateQueueRequest` では `VisibilityTimeoutSeconds` と `ExpireSeconds` を指定できず、続けて `PUT` で設定する必要があります。IAM の `PUT /projects/{id}` と `PUT /folders/{id}` では親フォルダを変更できず、`move-projects` / `move-folders` を別に呼ぶ必要があります。`Project.parent_folder_id` は `readOnly` です。

**IaC への影響**：あるべき状態に作成・更新するのに複数のリクエストが必要です。途中で失敗すると設定が中途半端なリソースが残り、ツールがそれを記録して修復しなければなりません。

**提案**：キューの作成で `Settings` を受け付け、プロジェクトとフォルダの `PUT` で `parent_folder_id` / `parent_id` を受け付けてください。既定値は `default` キーワードで明記してください（キューの既定値 `30` と `345600` は、現在は `example` として書かれているだけです）。

<a id="put-omitted-fields"></a>

### `PUT` で省略したフィールドの扱いを定める

**問題**：`/commonserviceitem` の `PUT` リクエスト（シンプル MQ、シンプル通知、イベントバス）では `Description`、`Tags`、`Icon` が省略可能ですが、省略したときに現在の値が残るのか消えるのかが書かれていません。sakumock では消えます。

**IaC への影響**：ツールは毎回すべてのフィールドを送る必要があります。空の配列を省略する生成クライアントでは、タグを消せません。

**提案**：`PUT` を全置き換え（省略したものは消える）と明記するか、マージ動作の `PATCH` を追加してください。どちらなのかを各オペレーションの説明に書いてください。

<a id="one-endpoint"></a>

### API ごとにエンドポイントを 1 つに定めて明記する

**問題**：セキュリティコントロールは `/cloud/zone/is1a/...` で提供されていますが、他のゾーンについての記述がありません。KMS とシークレットマネージャの仕様には 5 つのゾーンのサーバが並び、先頭は `is1a` ですが、sacloud-sdk-go と Terraform は `tk1a` を使っています。鍵、ボールト、セキュリティコントロールの有効化がゾーンごとなのか全体で 1 つなのかも書かれていません。IAM にはゾーンがありません。

**IaC への影響**：先頭のサーバを選んだツールは、公式ツールとは別のリソースを見ることになります。

**提案**：API ごとに正規のエンドポイントを 1 つ明記し、そのリソースが全体で共通なのかゾーンごとなのかを書いてください。servers には有効なものだけを載せてください。

<a id="query-filters"></a>

### 絞り込みを通常のクエリパラメータにする

**問題**：シンプル MQ のキュー、シンプル通知、イベントバスの一覧取得には `/commonserviceitem?{"Filter":{"Provider.Class":"..."}}` という、名前のない JSON をそのままクエリ文字列にしたものが必要で、説明文にしか書かれていません。付けないと他のサービスの項目が混ざり、レスポンスのスキーマに合いません。

**IaC への影響**：生成クライアントからは送れません（sacloud-sdk-go は生成コードにパッチを当て、このプロバイダはリクエストを手書きしています）。

**提案**：名前付きのパラメータ（`?provider_class=simplemq` など）か、サービスごとのパス（`/simplemq/queues` など）を用意してください。

<a id="single-item-reads"></a>

### 1 件ずつ取得できる API

**問題**：IAM には `GET /service-principals/{id}/keys/{key_id}` がなく、シークレットマネージャには値を返さずにメタデータだけを返す `GET .../secrets/{name}` がありません。オブジェクトストレージには `GET /buckets/{name}` がありません。

**IaC への影響**：状態の確認のたびに一覧を全ページたどる必要があります。

**提案**：これらの 1 件取得 API を追加してください。

<a id="structured-fields"></a>

### 文字列に埋め込んだ JSON をやめ、構造化したフィールドにする

**問題**：イベントバスの `ProcessConfigurationSettings.Parameters` と、セキュリティコントロールの `SakuraWorkflows.args` は、JSON を文字列として持っています。イベントバスの送信先ごとのパラメータのキーは説明文にしか書かれていません。自動アクションの条件は「CEL」とだけあり、使える変数はコントロールパネルのマニュアルにしか載っていません。

**IaC への影響**：空白やキーの順序による差分を避けるため、ツールが JSON を意味的に比較する必要があります。送信前にパラメータや条件を検証することもできません。

**提案**：送信先ごとのスキーマを持つオブジェクト型のフィールドにしてください。また、CEL の条件が評価されるイベントのスキーマを公開してください。

<a id="one-type-per-field"></a>

### フィールドの型を 1 つにし、送受信で揃える

**問題**：イベントバスの `ScheduleSettings.StartsAt` は、リクエストでは整数、レスポンスでは文字列です。`CommonServiceItem.ID` は `oneOf: [string, integer]` です。IAM の ID は整数ですが、他の API は文字列です。

**IaC への影響**：フィールドごとに変換が必要になり、サービスをまたぐ参照の見た目も揃いません。

**提案**：各フィールドの型を 1 つにし、送受信で揃えてください。ID はすべて文字列（またはすべて整数）にしてください。

<a id="discriminated-unions"></a>

### 判別子付きの union にする

**問題**：`EvaluationRule.rule` は 14 個のスキーマの `oneOf` で、値が 1 つだけの enum でしか区別できません。シンプル通知の `Settings` も判別子のない `oneOf` で、どれが当てはまるかは `Provider.Class` で決まります。

**IaC への影響**：検証エラーがわかりにくく、生成器はタグなしの enum を作ります。

**提案**：`discriminator` の mapping を追加し、ルールごとにどのパラメータが使えるかを一文で書いてください。

<a id="valid-schemas"></a>

### 妥当で一貫したスキーマにする

**問題**：次のような不備があります。

- IAM の `Folder` が、定義されていない `type` プロパティを必須にしている。
- nullable なフィールドの `default: null` が JSON Schema のツールで弾かれる。
- IAM のポリシーのスキーマに必須フィールドがない。
- KMS / シークレットマネージャの `title` が日本語で、生成器がそれを識別子にしてしまう。
- `CreateVault.ID` が省略可能になっている。
- エラーの `status` が `type: number` になっている。
- セキュリティコントロールで RFC 7807 の `title` と `detail` の役割が逆になっている。
- `/cloud/1.1` だけ別のエラー形式を使っている。
- `page_size` の上限が書かれていない。
- AppRun 共用型のスキーマ名が、生成器がネストした型に付ける名前と衝突し、生成器固有の `x-go-name` でしか回避できない。
- API ゲートウェイで `$ref` の横に `type` や空の `properties` が書かれ、JSON Schema のツールが読めない。
- プロジェクト作成のリクエストは `parent_folder_id: null` を受け付けないのに、移動のリクエストでは最上位を `null` で表す。

**IaC への影響**：生成器ごとに手元でのパッチが必要になり（このリポジトリの `xtask/src/codegen.rs` にもいくつかあります）、レスポンスが検証に通らないこともあります。

**提案**：公開前に CI で仕様を lint してください（Spectral と JSON Schema のバリデータなど）。`title` は英語にし、ステータスコードは `type: integer`、RFC 7807 のフィールドの意味に従い、エラー形式を 1 つにし、「最上位」の表し方を 1 つに揃えてください。

<a id="spec-distribution"></a>

### バージョン管理された、OpenAPI のバージョンを揃えた仕様の配布

**問題**：仕様はポータル上のファイルとしてしか公開されておらず、リポジトリ、バージョン、変更履歴がありません。11 個のドキュメントが OpenAPI 3.0、7 個が 3.1 です。IaaS の API（サーバ、ディスク、スイッチ）には OpenAPI ドキュメント自体がありません。

**IaC への影響**：仕様のリビジョンを固定したり差分を見たりできず、2 つの OpenAPI バージョンに対応した生成器が必要で、IaaS の中核リソースは手書きするしかありません。

**提案**：変更履歴付きのバージョン管理されたリポジトリで、OpenAPI のバージョンを揃えて仕様を公開してください。IaaS の API の OpenAPI ドキュメントも公開してください。

## 観察記録

### 仕様の配布

- **バージョン管理された配布元や変更履歴がない（2026-12-13）**：仕様はポータル上のファイルとしてしか手に入りません。リポジトリ、バージョンタグ、変更履歴がないので、ツールは仕様のリビジョンを固定することも、何が変わったかを知ることもできません。sakumock とこのリポジトリは、それぞれ独自にコピーを持っています。
- **OpenAPI のバージョンが混在している（2026-12-13）**：sakumock が同梱するポータルのドキュメント 18 個のうち、11 個が OpenAPI 3.0.x、7 個が 3.1.0 です（セキュリティコントロール、シンプル MQ、イベントバス、ネットワーキングスイート、SEG など）。生成器はどちらか一方にしか対応しないことが多く（たとえば Rust の `progenitor` は 3.0 のみ）、ADR 0003 の判断にも影響しました。
- **IaaS の API に OpenAPI ドキュメントがない（2026-12-13）**：サーバ、ディスク、スイッチなどの中核リソースは、sacloud-sdk-go の中の Go の DSL（`api/iaas/internal/define`）でしか定義されていません。Go 以外の IaC ツールは手書きするしかありません。

### 認証

- **仕様にサービスプリンシパル認証が書かれていない（2026-12-13）**：セキュリティコントロールの仕様は `securitySchemes.BasicAuth`（`security: [BasicAuth]`）しか宣言していませんが、API キーを受け付ける API はすべてサービスプリンシパルの Bearer トークンも受け付けます。生成クライアントも仕様の読み手もそれを知ることができません。すべての仕様で、Basic と並べて Bearer スキーム（または OAuth2 の `clientCredentials` / JWT Bearer フロー）を宣言すれば解決します。
- **トークン交換が説明文にしか書かれていない（2026-12-13）**：RFC 7523 のフローは、IAM の仕様の `POST /service-principals/oauth2/token` の説明に書かれています。細部が公式の Go SDK（`sacloud-sdk-go/common/saclient/rfc7523.go`）と異なります。

  | | IAM の仕様の説明 | sacloud-sdk-go |
  | - | - | - |
  | `exp` | iat + 5 分 | iat + 10 分 |
  | `nbf` | 記載なし | iat − 60 秒 |
  | トークンの有効期限のフィールド | `token_expired_at` が必須、`expires_in` は任意 | `expires_in` を使う。`token_expired_at` は「非標準だがサーバは返すようだ」とコメントしている |

  規範となる短いページ（クレーム、制限、時刻のずれ、どの有効期限フィールドを信じるか、API やゾーンをまたいだトークンの再利用）があれば、推測が不要になります。
