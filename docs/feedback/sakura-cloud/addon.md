# さくらのクラウドへのフィードバック：アドオン（`/cloud/api/addon/1.0`）

> **注記**：このフィードバックは、このプロバイダの開発中の観察をもとに AI（Claude）が作成したものです。誤りや推測が含まれている可能性があります。

## 提案

### <a id="addon-read-returns-request"></a>取得のレスポンスで作成時の指定値を返す（P2）

- **問題**：`GET /<種類>/{resourceGroupName}` の `data` は仕様上は形の決まっていない値で、実際にはデプロイされた Azure リソースそのものです。作成時に指定した値（SKU、冗長性、ユニット数など）は、種類ごとに Azure の表現から読み解く必要があります。たとえばデータレイクは `sku.name` の `Standard_LRS` を分解し、検索は `sku.name` の `basic` と `properties.hostingMode` から SKU 番号を推測します。AI 機能の SKU はレスポンスから分かりません。
- **IaC への影響**：IaC ツールは、指定値と実際の値を比べて差分を出します。読み解き方が仕様に書かれていないため、Terraform プロバイダとこのプロバイダはどちらも推測で実装しています。Azure 側の表現が変わると、差分が出たり、リソースが作り直されたりするおそれがあります。
- **提案**：レスポンスに、作成リクエストと同じ形の指定値（例：`request` フィールド）を含めてください。あわせて `data` のスキーマを種類ごとに仕様に書いてください。

### <a id="addon-get-while-deploying"></a>デプロイ中のリソースグループを 404 にしない（P2）

- **問題**：デプロイが終わるまで、`GET /<種類>/{resourceGroupName}` は 404 を返します（sakumock の実装と Terraform プロバイダのコメントによる）。
- **IaC への影響**：デプロイ中のリソースは、IaC ツールからは「存在しない」ように見えます。その間に plan を実行すると、作成し直す計画になります。存在しないのかデプロイ中なのかを区別するには、デプロイ名を別に覚えておいてステータス API を呼ぶしかありません。
- **提案**：デプロイ中も 200 を返し、レスポンスにデプロイの状態（`provisioningState`）とデプロイ名を含めてください。

### <a id="addon-idempotent-create"></a>作成をクライアントの名前またはトークンで冪等にする（P1）

- **問題**：リソースグループ名は API が生成し、作成リクエストに名前や冪等キーを指定できません。
- **IaC への影響**：作成リクエストがタイムアウトすると、リソースができたかどうか分かりません。作り直すと、Azure のリソースが二重にでき、料金も二重にかかります。このプロバイダは採用（adopt）せず、利用者に確認してもらっています。
- **提案**：名前か冪等キー（`Idempotency-Key` ヘッダなど）を受け付けてください（[作成を冪等にする](README.md#idempotent-create)）。

## 観察記録

- **2026-12-14**：作成は 202 でリソースグループ名とデプロイ名を返し、デプロイは非同期に進みます。このプロバイダは Carina の pending/poll の仕組みでステータス API を 15 秒ごとに確認します（ADR 0012）。取得のレスポンスにはデプロイ名がないため、識別子を `<リソースグループ名>/<デプロイ名>` にしています（[提案](#addon-get-while-deploying)）。
- **2026-12-14**：更新の API がないため、すべての引数が作り直しになります。
- **2026-12-14**：ステータス API（`DeploymentStatusProperties.provisioningState`）の値は仕様に列挙されていません。Azure Resource Manager の値（`Running`、`Succeeded`、`Failed`、`Canceled`）と仮定しています。
- **2026-12-14**：リソースグループの `location` は表示名（`Japan East`）で、作成リクエストの `japaneast` と形が違います。Terraform プロバイダと同じく、空白を除いて小文字にしています。
- **2026-12-14**：脆弱性検知（`/security/vulnerability`）は、作成のレスポンスでエージェントのインストールスクリプトを返します。サーバーが生成した値を state に平文で残さないため、このプロバイダは対応していません。
- **2026-12-14**：CDN・DDoS 対策・WAF（Front Door 系）について、Terraform プロバイダは取得のレスポンスの `data.endpoints[0].routes` が空でなくなるまで待っています（デプロイの成功後もルートが遅れて現れるためと推測します）。このプロバイダも同じ条件で作成を完了扱いにしています。仕様には、この待ちが必要なことも `data` の形も書かれていません（[提案](#addon-read-returns-request)）。
- **2026-12-14**：Front Door 系の作成リクエストは `profile.level` と `endpoint.route.originGroup.origin` の入れ子ですが、取得のレスポンスでは `sku.name`（`Standard_AzureFrontDoor`）、`endpoints[0].routes[0].properties.patternsToMatch`、`originGroups[0].origins[0].properties.{hostName,originHostHeader}` と、別の場所・別の名前になります。リクエストの `hostHeader` はレスポンスでは `originHostHeader` です。
