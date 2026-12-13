# さくらのクラウドへのフィードバック：API ゲートウェイ（`/cloud/api/apigw/1.0`）

> **注記**：このフィードバックは、このプロバイダの開発中の観察をもとに AI（Claude）が作成したものです。誤りや推測が含まれている可能性があります。

[さくらのクラウドへのフィードバック](README.md)の一部です。提案には「問題」「IaC への影響」「提案」を、観察記録にはその元になった日付（JST）付きの記録を書いています。参照先は sakumock v0.17.0 の `apigw/openapi/openapi.yaml`（このリポジトリでは `openapi/apigw-api.yaml`）です。

## 提案

ここにも当てはまる、複数の API にまたがる提案：[すべての仕様にサービスプリンシパル（Bearer）認証を記載する](README.md#bearer-auth)（この仕様には認証方式の記載がありません）、[作成を冪等にする](README.md#idempotent-create)、[`PUT` で省略したフィールドの扱いを定める](README.md#put-omitted-fields)、[妥当で一貫したスキーマにする](README.md#valid-schemas)。

<a id="apigw-subscription-response"></a>

### 契約作成のレスポンスで作成した契約を返す

**問題**：`POST /subscriptions` は `204 No Content` を返し、作成した契約の ID を返しません。契約名が一意かどうかも書かれていないため、作成後の一覧から新しい契約を確実に見分ける方法がありません。

**IaC への影響**：ツールは作成した契約を名前で探すしかありません。このプロバイダは、同じ名前の契約があるときは作成を拒否し、作成後に名前で探しています。タイムアウトなどで結果が分からなかった場合に、二重に契約して課金されるおそれがあります。

**提案**：ほかの作成 API（サービス、ルートなど）と同じく、`201` で作成した契約（少なくとも `id`）を返してください。あわせて、冪等キーか名前の一意制約があると、再試行しても二重契約になりません。

<a id="apigw-replace-credentials"></a>

### ユーザーの認証情報を丸ごと置き換えられるようにする

**問題**：`PUT /users/{userId}/authentication` は送った認証情報を既存のものにマージするようで、Basic 認証・JWT・HMAC のどれかを削除する方法がありません（仕様に削除の方法が書かれておらず、sakumock も省略した種類を残します）。

**IaC への影響**：設定から認証情報を外しても、実際には残り続けます。このプロバイダは認証情報の削除を拒否し、「ユーザーを作り直してください」と案内しています。漏えいした認証情報を消したいときに、ユーザーの ID が変わってしまいます。

**提案**：`PUT` を「送った内容で丸ごと置き換える」意味にするか、種類ごとの `DELETE`（例：`DELETE /users/{userId}/authentication/basicAuth`）を用意してください。どちらの動作かを仕様に明記してください。

<a id="apigw-replace-certificate"></a>

### 証明書の RSA・ECDSA の組を削除できるようにし、名前だけを変えられるようにする

**問題**：`PUT /certificates/{certificateId}` は `name` と、`rsa`・`ecdsa` の少なくとも一方を必須としています（`anyOf`）。送らなかった組は残るようで（仕様に書かれておらず、sakumock も残します）、片方の組を削除する方法がありません。また、証明書と秘密鍵は `writeOnly` で取得できないため、名前だけを変えたいときにも PEM を送り直す必要があります。

**IaC への影響**：IaC ツールは state に秘密鍵を平文で持たない（このプロバイダはハッシュだけを持ちます）ため、名前の変更だけのために PEM を送れません。このプロバイダは `name` を作成時のみ（変えると作り直し）にし、組の削除は拒否しています。証明書を作り直すと ID が変わり、ドメインの付け替えが必要になります。

**提案**：`PUT` で `rsa`・`ecdsa` を省略したときは既存の組を残すことを仕様に明記し、`name` だけの更新を許してください。組の削除には `null` を送る、または組ごとの `DELETE` を用意してください。

## 観察記録
- **`Certificate` の `anyOf` が `required` だけの組み合わせ（2026-12-13）**：`Certificate` は `allOf` の中に `anyOf: [{required: [name, rsa]}, {required: [name, ecdsa]}, {required: [name, rsa, ecdsa]}]` を持ちます。JSON Schema としては正しいものの、typify はこれを中身のない型にしてしまい、証明書の一覧を一件も読めませんでした。このプロバイダの生成器は、`required` だけを並べた `anyOf`・`oneOf` を捨てて対処しています（必須の組み合わせの検査は API に任せます）。
- **ドメインと証明書に単体の取得 API がない（2026-12-13）**：`GET /domains/{domainId}` と `GET /certificates/{certificateId}` がなく、一覧から ID で探すしかありません。数が多いと読み取りのたびに全件を取得することになります。
- **ドメインの `PUT` で `certificateId` を省略したときの扱いが書かれていない（2026-12-13）**：証明書を外せるのか、残るのかが仕様にありません（sakumock では外れます）。このプロバイダは、設定から外されたときに省略して送っています。

- **ルート認可のリクエストが判別子のない `oneOf`（2026-12-13）**：`RouteAuthorizationDetail` は `isACLEnabled: false` だけのものと、`isACLEnabled: true` と `groups` を持つものの `oneOf` で、`discriminator` がありません。`isACLEnabled` の `enum` で区別はできますが、生成されたクライアント（typify）は先頭の型として読んでしまい、`groups` を捨てます。このプロバイダはリクエストの型を直接組み立てて回避しています。`isACLEnabled` を `discriminator` として書くと、生成ツールで正しく扱えます。
- **JWT の `key` も機密扱いになっている（2026-12-13）**：`Jwt.key` には `x-oapi-codegen-extra-tags: {mask: "true"}` が付いていますが、`writeOnly` ではなく、取得 API でも返ります。このプロバイダは `key` を秘密ではない値（state に平文で残る値）として扱っています。`key` が秘密かどうかを仕様に書いてください。
- **認証情報の取得結果に秘密が含まれない（2026-12-13）**：`GET /users/{userId}/authentication` はパスワードやシークレットを返さないと書かれています（`writeOnly`）。そのため、コンソールなどで秘密を変えられても IaC ツールは気づけません。このプロバイダは秘密を書き込み専用の値として扱い、変更を検出しないことを文書に書いています。

- **`$ref` と同じ階層に `type` や空の `properties` がある（2026-12-13）**：`GET /domains` と `GET /subscriptions` のレスポンス、`Subscription.service` などで、`$ref` の横に `type: object` や中身のない `properties:` が書かれています。OpenAPI 3.0 では `$ref` の兄弟要素は無視されますが、JSON Schema のツール（typify など）はエラーにします。このプロバイダの生成器は、`$ref` の横の `type` と `properties` を捨てて対処しています。また `GET /domains` は `DomainDTO` を返すと書かれていますが、sakumock は `{"domains": [...]}` を返します。
- **`port` の既定値がプロトコルで変わる（2026-12-13）**：サービスの `port` を省略すると、`http` なら 80、`https` なら 443 になるようです（sakumock の実装より）。仕様には書かれておらず、既定値が他のフィールドに依存するため、IaC ツールのスキーマでは表せません。このプロバイダでは `port` を必須にしました。
- **IP 制限は IPv4 アドレスのみ（2026-12-13）**：ルートの `ipRestrictionConfig.ips` は IPv4 アドレスのパターンで、CIDR 表記や IPv6 は書けません。ネットワーク単位で許可したい場合に不便です。
- **`PUT` で `ipRestrictionConfig` を省略したときの扱いが書かれていない（2026-12-13）**：ルートの `PUT` で IP 制限を省略すると制限が消えるのか残るのかが書かれていません（sakumock では消えます）。このプロバイダは、設定から外されたときに省略して送っています。
- **CORS の既定値がレスポンスに入る（2026-12-13）**：`corsConfig` の `maxAge`（0）と `accessControlAllowMethods`（全メソッド）は既定値があり、省略してもレスポンスには既定値が入ります。このプロバイダは、既定値と同じ値を「未設定」として扱っています。
- **契約を作ると課金が始まる（2026-12-13）**：`POST /subscriptions` はプランの契約で、プランの ID は `GET /plans` でしか分かりません。IaC で扱う場合は、誤って二重に契約しないことが特に重要です（上の提案）。
- **OIDC の取得レスポンスにクライアントシークレットが必須で含まれる（2026-12-13）**：`GET /oidc` と `GET /oidc/{oidcId}` のレスポンスは `Oidc` スキーマで、`clientSecret` が `required` です（`x-oapi-codegen-extra-tags: mask` はログ用の印と思われます）。シークレットを読み取り API で返すと、閲覧権限だけの利用者にも見えてしまいます。このプロバイダは `client_secret` を書き込み専用として扱い、読み取った値は使っていません。レスポンスからは外すか、`writeOnly` にしてください。
- **OIDC の更新にクライアントシークレットが毎回必要（2026-12-13）**：`PUT /oidc/{oidcId}` は `Oidc` 全体を受け取り、`clientSecret` も必須です。スコープを 1 つ変えるだけでもシークレットを送る必要があります。このプロバイダは、Carina が変更のたびに再送する書き込み専用値を使っています。省略したら現在の値を保つ、という扱いだと便利です。
- **サービスの OIDC 指定が `authentication` と別フィールド（2026-12-13）**：OIDC を使うサービスは `authentication: oidc` と `oidc: {id}` の両方を送ります。`oidc` を付けずに `authentication: oidc` にした場合や、その逆の場合の扱いが仕様に書かれていません。
