# IaC を作りやすい API のためのレビュー観点

> **注記**：このガイドラインは、このプロバイダの開発中に書きためたフィードバックをもとに AI（Claude）が作成したものです。誤りや推測が含まれている可能性があります。

[さくらのクラウドへのフィードバック](../feedback/sakura-cloud/README.md)で API ごとに書いてきた指摘を、特定の API に依存しない形にまとめ直したものです。新しい API の設計や OpenAPI 仕様を、Terraform や Carina のような宣言的な IaC ツールから扱いやすいかという観点でレビューするときに使います。人が読んでもかまいませんが、AI のレビュアーにそのまま渡して使えるように、各観点を「基準」「確認方法」「理由」「悪い例」「良い例」の形で書いています。

例はこのリポジトリのフィードバックへのリンクで示し、内容は繰り返していません。詳しい経緯はリンク先を読んでください。

## 前提：IaC ツールが API に求めること

宣言的な IaC ツールは、次の 4 つの操作を繰り返します。どの観点も、この 4 つのどれかを難しくするものです。

- **作成**：設定に書かれたリソースを作り、その識別子を state に記録する。
- **読み取り**：識別子でリソースを取得し、設定と比べて差分（ドリフト）を出す。
- **更新**：差分だけを、ほかの人の変更を壊さずに反映する。
- **削除**：リソースを消し、消えたことを確認する。

あわせて、IaC ツールには次の制約があります。

- 設定と state はファイルとして保存され、Git などで共有されます。state に入った値は平文で残ると考えてください。
- 処理は途中で止まることがあります（タイムアウト、ネットワーク断、利用者の中断）。どこで止まっても、次の実行で状態を判断して収束できる必要があります。
- 設定は人が書きます。仕様に書かれていない既定値や組み合わせの制約は、適用して初めてエラーになります。
- ツールは仕様からクライアントやスキーマを生成します。仕様の不備は、ツールごとの手作業のパッチになります。

## レビューの進め方

### 入力

- 対象 API の OpenAPI 仕様（全体、または追加・変更したオペレーションとスキーマ）。
- あれば、API の説明文書や設計メモ。仕様に書かれていない振る舞いは「書かれていない」こと自体を指摘します。

### 手順

- リソースごとに、作成・読み取り・更新・削除のオペレーションを洗い出します。
- 下の観点を順に当てはめます。観点ごとに「確認方法」に書いた箇所を見てください。
- 当てはまらない観点（たとえば秘密情報を扱わない API での秘密情報の観点）は飛ばしてかまいません。
- 推測で指摘するときは、推測であることを書いてください。

### 優先度

[フィードバックの優先度](../feedback/sakura-cloud/README.md)と同じ基準を使います。

| 優先度 | 意味 |
| ------ | ---- |
| **P1** | 宣言的な管理が危険、または不可能になる（二重作成、他人の変更の上書き、秘密の漏えい、締め出しなど）。 |
| **P2** | 回避策や余計なリクエストが必要になる、または不要な差分が出る。 |
| **P3** | コード生成器やバリデータを壊す仕様上の不備。 |

各観点に書いた優先度は目安です。影響の大きさに応じて上げ下げしてください。

### 出力の形

指摘は 1 件ごとに次の形で書いてください。[フィードバックの提案](../feedback/sakura-cloud/README.md#提案の一覧)と同じ形なので、そのまま提案として転記できます。

```markdown
### <指摘の要約>（<観点の ID>、<優先度>）

- **該当箇所**：<オペレーション（例：`POST /queues`）やスキーマ（例：`#/components/schemas/Queue`）>
- **問題**：<仕様のどこがどうなっているか>
- **IaC への影響**：<作成・読み取り・更新・削除のどれが、どう難しくなるか>
- **提案**：<具体的な変更案>
```

最後に、観点ごとの結果（該当なし・問題なし・指摘あり）を[観点の一覧](#観点の一覧)の表の形でまとめると、見落としがないことを確かめやすくなります。

## 観点の一覧

| ID | 観点 | 目安 |
| -- | ---- | ---- |
| [`idempotent-create`](#idempotent-create) | 作成を冪等にできる | P1 |
| [`create-returns-resource`](#create-returns-resource) | 作成のレスポンスで作成したリソースを返す | P1 |
| [`single-item-read`](#single-item-read) | 1 件ずつ取得できる | P2 |
| [`stable-not-found`](#stable-not-found) | 「存在しない」を 404 で正しく表す | P2 |
| [`one-identifier`](#one-identifier) | 識別子は 1 つで、型が揃っている | P2 |
| [`full-state-on-create`](#full-state-on-create) | 作成と更新の 1 回のリクエストであるべき状態を指定できる | P2 |
| [`request-response-symmetry`](#request-response-symmetry) | 送る値と読み取る値の形が同じ | P2 |
| [`canonical-form`](#canonical-form) | 1 つの状態に表現は 1 つ | P2 |
| [`declared-defaults`](#declared-defaults) | 既定値と制約を機械可読に書く | P2 |
| [`structured-values`](#structured-values) | 構造は文字列に埋め込まず、型で表す | P2 |
| [`no-readonly-in-requests`](#no-readonly-in-requests) | 読み取り専用・管理対象外の値をリクエストで求めない | P2 |
| [`put-semantics`](#put-semantics) | 更新で省略したフィールドの扱いを定める | P2 |
| [`removable-settings`](#removable-settings) | 設定したものはすべて外せる | P2 |
| [`fine-grained-ownership`](#fine-grained-ownership) | 共有される集合は要素単位で更新できるか、同時更新を検出できる | P1 |
| [`conditional-writes`](#conditional-writes) | 作成と上書きを区別できる | P1 |
| [`delete-semantics`](#delete-semantics) | 削除の意味と、削除後の状態を定める | P2 |
| [`no-secrets-in-reads`](#no-secrets-in-reads) | 秘密情報を読み取りのレスポンスに含めない | P1 |
| [`write-only-secrets`](#write-only-secrets) | 書き込み専用の値は「保持」と「有無の確認」ができる | P2 |
| [`no-server-generated-secrets`](#no-server-generated-secrets) | サーバーが生成する秘密に頼らない | P2 |
| [`delegated-credentials`](#delegated-credentials) | 秘密をコピーさせず、権限を委ねる | P1 |
| [`async-operations`](#async-operations) | 非同期の処理は状態を読み取れる | P2 |
| [`explicit-prerequisites`](#explicit-prerequisites) | 暗黙の前提と副作用を書く | P2 |
| [`one-endpoint`](#one-endpoint) | エンドポイントとリソースのスコープを 1 つに定める | P2 |
| [`plain-query-filters`](#plain-query-filters) | 一覧の絞り込みとページングを普通のパラメータで書く | P2 |
| [`documented-auth`](#documented-auth) | 実際に使える認証方式を仕様に書く | P1 |
| [`valid-spec`](#valid-spec) | 仕様が妥当で、ほかの API と揃っている | P3 |
| [`discriminated-unions`](#discriminated-unions) | union には判別子を付ける | P3 |
| [`versioned-spec`](#versioned-spec) | 仕様をバージョン管理して配布する | P3 |

## 識別子と作成

<a id="idempotent-create"></a>

### 作成を冪等にできる

- **基準**：すべての作成オペレーションが、クライアントが決める冪等キー（`Idempotency-Key` ヘッダなど）か、一意な名前を受け付ける。同じキーで再送したときは、新しく作らずに最初の結果を返す。
- **確認方法**：各 `POST`（作成）のパラメータとリクエストボディ。名前フィールドに一意制約が書かれているか。ID がサーバー側で採番されるだけになっていないか。
- **理由**：作成のレスポンスが失われると、ツールはリソースができたかどうかを判断できません。再試行すれば二重に作られ、課金や上限の消費が起きます。諦めれば、state にないリソースが残ります。
- **悪い例**：[セキュリティコントロールの自動アクション、`/commonserviceitem`、IAM](../feedback/sakura-cloud/README.md#idempotent-create)。リソースグループ名を API が生成する[アドオン](../feedback/sakura-cloud/addon.md#addon-idempotent-create)では、Azure のリソースと料金が二重になります。名前のない[モニタリングスイートのルーティング](../feedback/sakura-cloud/monitoring-suite.md)や[ネットワーキングスイートのアドレス](../feedback/sakura-cloud/networking-suite.md)は、一覧から探すこともできません。
- **良い例**：同じ `Idempotency-Key` での再送には、少なくとも 24 時間、最初のレスポンスを返す。または、名前を作成時に指定させ、同じ名前での作成は `409` にする（ツールは `409` のあとに名前で取得すれば済みます）。
- **優先度の目安**：P1（課金や上限があるリソースでは特に）

<a id="create-returns-resource"></a>

### 作成のレスポンスで作成したリソースを返す

- **基準**：作成が成功したら、`201`（非同期なら `202`）で、少なくとも作成したリソースの識別子を返す。
- **確認方法**：各作成オペレーションのレスポンス。`204 No Content` や、本文のない `200` になっていないか。
- **理由**：識別子が返らないと、ツールは作成後に一覧から推測で探すしかありません。同じ名前のものがあれば見分けられず、作成がタイムアウトしたときと同じ問題になります。
- **悪い例**：[API ゲートウェイの契約作成](../feedback/sakura-cloud/apigw.md#apigw-subscription-response)（`204` で ID なし、課金が始まる）、[CloudHSM のピア作成](../feedback/sakura-cloud/cloudhsm.md#cloudhsm-peer-response)。
- **良い例**：同じ API の中で、サービスやルートの作成は作成したオブジェクトを返しています。すべての作成をこれに揃えます。
- **優先度の目安**：P1（課金が始まるもの）、P2（それ以外）

<a id="single-item-read"></a>

### 1 件ずつ取得できる

- **基準**：IaC で管理するリソースごとに、識別子で 1 件を取得する `GET` がある。その `GET` は秘密の値を返さずにメタデータだけを返せる。
- **確認方法**：作成・削除があるリソースについて、`GET /<collection>/{id}` があるか。
- **理由**：ツールは plan のたびにリソースを読み直します。1 件取得がないと、毎回一覧を全ページたどることになり、遅く、ページングの途中で変更されると取りこぼします。
- **悪い例**：[IAM のサービスプリンシパルの鍵、シークレットマネージャのシークレット、オブジェクトストレージのバケット](../feedback/sakura-cloud/README.md#single-item-reads)、[API ゲートウェイのドメインと証明書](../feedback/sakura-cloud/apigw.md)、[ネットワーキングスイートのインターフェース接続](../feedback/sakura-cloud/networking-suite.md)。
- **良い例**：`GET /secrets/{name}` が値を含まないメタデータ（名前、最新のバージョン、更新日時）を返し、値は `GET /secrets/{name}/versions/{version}:access` のような別のオペレーションで返す。
- **優先度の目安**：P2

<a id="stable-not-found"></a>

### 「存在しない」を 404 で正しく表す

- **基準**：個別リソースの取得・更新・削除のすべてで `404` を宣言する。`404` は「存在しない」ときだけに使い、作成中や削除中のリソースには `200` と状態を返す。
- **確認方法**：`{id}` を含むすべてのオペレーションのレスポンス。非同期に作られるリソースで、作成中に `GET` が何を返すか。
- **理由**：ツールは `404` を「誰かが消した」と解釈し、作り直す計画を立てます。作成中のリソースが `404` を返すと二重作成につながり、削除で `404` が宣言されていないと「すでに消えている」と「今消した」を区別できません。
- **悪い例**：[セキュリティコントロールの自動アクションの削除](../feedback/sakura-cloud/security-control.md#delete-semantics)（`404` が未宣言）、[アドオンのデプロイ中のリソースグループ](../feedback/sakura-cloud/addon.md#addon-get-while-deploying)（デプロイが終わるまで `404`）。
- **良い例**：作成中も `200` で `provisioningState: Running` のような状態を返す。削除で対象がなければ `404` を返し、仕様に書く。
- **優先度の目安**：P2（作成中の `404` は二重作成につながるので P1 にしてもよい）

<a id="one-identifier"></a>

### 識別子は 1 つで、型が揃っている

- **基準**：リソースを指す識別子は 1 つで、パス、参照フィールド、レスポンスのどこでも同じ値と型を使う。同じサービス内、できればサービス間で ID の型（文字列か整数か）を揃える。
- **確認方法**：レスポンスに `id` と `resource_id` のような似たフィールドが複数ないか。パスパラメータの型と書式が、同じ ID を指すすべてのパスで同じか。`oneOf: [string, integer]` になっていないか。
- **理由**：識別子が複数あると、どれを state に記録し、どれで参照すればよいかをツールが推測することになります。型が揃っていないと、サービスをまたぐ参照で変換が必要になります。
- **悪い例**：[モニタリングスイートのアラートプロジェクトの `id` と `resource_id`](../feedback/sakura-cloud/monitoring-suite.md)、[`CommonServiceItem.ID` の `oneOf`、IAM だけ整数の ID](../feedback/sakura-cloud/README.md#one-type-per-field)、[AppRun 共用型のパスパラメータの書式](../feedback/sakura-cloud/apprun-shared.md)、[ネットワーキングスイートのパスの ID と SRN](../feedback/sakura-cloud/networking-suite.md)。
- **良い例**：すべての ID を文字列にし、同じ ID には同じスキーマ（`$ref`）を使う。別の表現（SRN など）がある場合は、どちらをどこで使うかを書く。
- **優先度の目安**：P2

## 状態の表現

<a id="full-state-on-create"></a>

### 作成と更新の 1 回のリクエストであるべき状態を指定できる

- **基準**：変更可能なすべての属性を、作成リクエストで指定できる。更新でも、変更可能な属性（親の付け替えや順序を含む）を 1 回のリクエストで変えられる。別のオペレーションでしか設定できない属性がない。
- **確認方法**：レスポンスにあってリクエストにない属性、`set-xxx`・`move-xxx`・`reorder` のような属性ごとのオペレーション、`readOnly` なのに利用者が変えたい属性。
- **理由**：あるべき状態にするのに複数のリクエストが必要だと、途中で失敗したときに中途半端なリソースが残ります。ツールはそれを検出して修復する処理を、属性ごとに書くことになります。
- **悪い例**：[シンプル MQ のキュー設定と IAM の親フォルダ](../feedback/sakura-cloud/README.md#full-state-on-create)、[モニタリングスイートの保持期間](../feedback/sakura-cloud/monitoring-suite.md#monitoring-retention-in-body)と通知ルーティングの順序、[API ゲートウェイのルートの変換設定](../feedback/sakura-cloud/apigw.md)。
- **良い例**：キューの作成リクエストが `Settings` を受け付ける。`set-expire` のような専用のオペレーションを残す場合も、作成と更新のリクエストで同じ値を受け付ける。
- **優先度の目安**：P2

<a id="request-response-symmetry"></a>

### 送る値と読み取る値の形が同じ

- **基準**：作成・更新で送ったフィールドが、取得のレスポンスに同じ名前、同じ場所、同じ型、同じ表記で返る。返す値が正規化される場合は、その規則を書く。
- **確認方法**：作成リクエストのスキーマと取得レスポンスのスキーマを並べて比べる。`xxx_id`（`writeOnly`）を送って `xxx` オブジェクトが返るもの、表示名と内部名が入れ替わるもの、送った指定値がレスポンスにないもの。
- **理由**：ツールは「設定に書いた値」と「読み取った値」を比べて差分を出します。形が違うと、フィールドごとに変換を書くことになり、変換を推測で書けば、存在しない差分やリソースの作り直しが起きます。
- **悪い例**：[モニタリングスイートのルーティングの `log_storage_id` と `log_storage`](../feedback/sakura-cloud/monitoring-suite.md)、[アドオンのレスポンスが Azure のリソースそのもの](../feedback/sakura-cloud/addon.md#addon-read-returns-request)（`hostHeader` が `originHostHeader` になる、`japaneast` が `Japan East` になる）、[イベントバスの `StartsAt` が送信で整数、受信で文字列](../feedback/sakura-cloud/README.md#one-type-per-field)。
- **良い例**：レスポンスに、作成リクエストと同じ形の指定値（`spec` や `request` のようなフィールド）を含め、実際の状態（`status`）と分ける。
- **優先度の目安**：P2

<a id="canonical-form"></a>

### 1 つの状態に表現は 1 つ

- **基準**：同じ意味の状態に複数の表現（省略と空の配列、`null` と空文字列、`5` と `5.0`）がない。複数を受け付ける場合も、レスポンスでは 1 つの正規形で返し、それを書く。集合（順序に意味のない配列）は順序に意味がないことを書く。
- **確認方法**：「指定なしはすべて」「空はすべて」のような説明、`nullable` と省略可能を兼ねるフィールド、`format: double` の数値、順序の説明がない配列。
- **理由**：同じ状態に表現が 2 つあると、利用者が書いた表現と API が返す表現が食い違い、何も変えていないのに毎回差分が出ます。
- **悪い例**：[セキュリティコントロールの「すべてのゾーン / サイト」](../feedback/sakura-cloud/security-control.md#canonical-all)、[IAM の「最上位」を作成では省略、移動では `null` で表す](../feedback/sakura-cloud/README.md#valid-schemas)、[モニタリングスイートの `format: double` の条件値](../feedback/sakura-cloud/monitoring-suite.md)、[API ゲートウェイの CORS の既定値がレスポンスに入る](../feedback/sakura-cloud/apigw.md)。
- **良い例**：「すべて」は常に省略で表し、レスポンスでも省略して返す。順序に意味のない配列は、その旨を説明に書くか、常に決まった順序で返す。
- **優先度の目安**：P2

<a id="declared-defaults"></a>

### 既定値と制約を機械可読に書く

- **基準**：既定値は `default` キーワードで、値の範囲や組み合わせの制約は `enum`、`minimum`、`oneOf` などで書く。既定値がほかのフィールドに依存しない。
- **確認方法**：`example` にしか書かれていない既定値、説明文にしか書かれていない制約（「組み合わせによっては使えません」）、「省略時はプロトコルに応じて」のような条件付きの既定値。
- **理由**：IaC ツールはスキーマから検証と差分の判定をします。機械可読でない既定値は「設定に書いていないのに値がある」差分になり、機械可読でない制約は適用して初めて `400` になります。ツールのドキュメントにも出典のない値を書くことになります。
- **悪い例**：[シンプル MQ の既定値が `example` だけ](../feedback/sakura-cloud/README.md#full-state-on-create)、[AppRun 共用型の vCPU とメモリの組み合わせ](../feedback/sakura-cloud/apprun-shared.md#apprun-cpu-memory)、[API ゲートウェイの `port` の既定値がプロトコルで変わる](../feedback/sakura-cloud/apigw.md)、[ステータスの値が列挙されていないアドオン](../feedback/sakura-cloud/addon.md)、[`page_size` の上限が書かれていない](../feedback/sakura-cloud/security-control.md)。
- **良い例**：`VisibilityTimeoutSeconds` に `default: 30` を書く。vCPU とメモリは `size: "1-2Gi"` のような 1 つの enum にするか、`oneOf` で組み合わせを列挙する。
- **優先度の目安**：P2

<a id="structured-values"></a>

### 構造は文字列に埋め込まず、型で表す

- **基準**：構造を持つ値はオブジェクトや配列の型で表し、JSON を文字列に埋め込まない。式（CEL など）を受け付ける場合は、評価される入力のスキーマを仕様に書く。
- **確認方法**：説明文に「JSON 文字列」とある `type: string`、キーが説明文にしか書かれていないパラメータ、「CEL」「式」とだけ書かれたフィールド。
- **理由**：文字列の JSON は、空白やキーの順序の違いだけで差分になるため、ツールが意味的な比較を実装する必要があります。中身を送信前に検証することもできません。
- **悪い例**：[イベントバスの `Parameters`、セキュリティコントロールの `SakuraWorkflows.args` と自動アクションの条件](../feedback/sakura-cloud/README.md#structured-fields)。
- **良い例**：送信先ごとのパラメータを `discriminator` 付きのオブジェクトにする。CEL の条件が評価されるイベントのスキーマを公開する。
- **優先度の目安**：P2

<a id="no-readonly-in-requests"></a>

### 読み取り専用・管理対象外の値をリクエストで求めない

- **基準**：`readOnly` のフィールドや、IaC で管理しない値（コントロールパネルで設定するアイコンなど）を、作成・更新のリクエストで必須にしない。リクエスト用とレスポンス用のスキーマを分ける。
- **確認方法**：リクエストボディの `required` に `readOnly: true` のフィールドがないか。リクエストとレスポンスで同じスキーマを使い回していないか。
- **理由**：ツールは管理していない値を何か送らなければならず、送った値でほかの人の設定を消してしまいます。
- **悪い例**：[シンプル通知の `PriorityRank` と `Icon`](../feedback/sakura-cloud/simple-notification.md#no-readonly-in-requests)、[API ゲートウェイの OIDC の更新で毎回必要なクライアントシークレット](../feedback/sakura-cloud/apigw.md)。
- **良い例**：`PUT` で `Icon` を省略可能にし、「省略時は現状維持」と書く。
- **優先度の目安**：P2

## 更新と削除

<a id="put-semantics"></a>

### 更新で省略したフィールドの扱いを定める

- **基準**：更新オペレーションごとに、省略したフィールドが「消える（全置き換え）」のか「残る（マージ）」のかを書く。`PUT` は全置き換え、部分更新は `PATCH`（JSON Merge Patch など）に揃える。
- **確認方法**：`PUT` と `PATCH` の説明文。省略可能なフィールドの、省略時の扱いが書かれているか。
- **理由**：扱いがわからないと、ツールは毎回すべてのフィールドを送るしかありません。空の配列を省略する生成クライアントでは、タグのような値を消せなくなります。
- **悪い例**：[`/commonserviceitem` の `Description`、`Tags`、`Icon`](../feedback/sakura-cloud/README.md#put-omitted-fields)、[API ゲートウェイのドメインの `certificateId` やルートの IP 制限](../feedback/sakura-cloud/apigw.md)。
- **良い例**：「`PUT` はリソース全体を置き換えます。省略したフィールドは既定値に戻ります」と各オペレーションに書く。
- **優先度の目安**：P2

<a id="removable-settings"></a>

### 設定したものはすべて外せる

- **基準**：作成・更新で設定できるものは、すべて外せる（`null` を送る、全置き換えの `PUT`、要素ごとの `DELETE` など）。外し方を仕様に書く。リソースを作り直さなくても外せる。
- **確認方法**：マージ動作の更新オペレーションで、一度送った要素を消す方法があるか。`anyOf` で「少なくとも 1 つ必須」になっている組み合わせ。
- **理由**：設定から値を消しても実際には残るため、ツールはあるべき状態に収束できません。漏えいした認証情報を消すためにリソースを作り直すと、ID が変わり、参照しているものの付け替えが必要になります。
- **悪い例**：[API ゲートウェイのユーザーの認証情報](../feedback/sakura-cloud/apigw.md#apigw-replace-credentials)、[証明書の RSA・ECDSA の組](../feedback/sakura-cloud/apigw.md#apigw-replace-certificate)、[イベントバスの処理設定の秘密](../feedback/sakura-cloud/eventbus.md#eventbus-secret-state)。
- **良い例**：`DELETE /users/{userId}/authentication/basicAuth` のような種類ごとの削除を用意する。または `PUT` を「送った内容で丸ごと置き換える」意味にする。
- **優先度の目安**：P2（認証情報なら P1）

<a id="fine-grained-ownership"></a>

### 共有される集合は要素単位で更新できるか、同時更新を検出できる

- **基準**：複数の設定や人が別々に管理しうる集合（ポリシーのバインディング、グループのメンバー、通知の順序など）は、要素単位で追加・削除できる。文書全体の置き換えしかない場合は、`etag` と `If-Match` で同時更新を検出できる。
- **確認方法**：配列全体を置き換える `PUT` で、配列の要素が別々の利用者や設定から管理されそうなもの。`etag` の有無。
- **理由**：全体の置き換えしかないと、1 つの設定が集合全体を所有するしかありません。2 つの設定（または設定とコントロールパネル）が互いの変更を黙って消します。IAM ポリシーでは、削除で空にすると、ツール自身の権限まで消えるおそれがあります。
- **悪い例**：[IAM ポリシー](../feedback/sakura-cloud/iam.md#iam-policy-bindings)、[IAM グループのメンバー](../feedback/sakura-cloud/iam.md)、[モニタリングスイートの通知ルーティングの順序](../feedback/sakura-cloud/monitoring-suite.md)。
- **良い例**：`POST .../iam-policy/bindings` と `DELETE .../iam-policy/bindings` で、ロールとプリンシパルの組を 1 つずつ扱う。全体の `PUT` には `If-Match` を必須にする。
- **優先度の目安**：P1（権限や締め出しに関わるもの）、P2（それ以外）

<a id="conditional-writes"></a>

### 作成と上書きを区別できる

- **基準**：「新規作成」と「既存の上書き（新しいバージョンの追加）」が別のオペレーションか、`If-None-Match: *` / `If-Match` で区別できる。
- **確認方法**：同じ名前で `POST` したときの振る舞い。「作成または更新」を兼ねるオペレーション。
- **理由**：ツールが新しく作ったつもりで、他人のリソースを上書きしてしまいます。事前に一覧で確認しても、その間の書き込みとの競合は防げません。
- **悪い例**：[シークレットマネージャのシークレットの作成](../feedback/sakura-cloud/kms-secret-manager.md#secret-create-only)。
- **良い例**：`If-None-Match: *` を付けた作成は、名前がすでにあれば `409` を返す。
- **優先度の目安**：P1

<a id="delete-semantics"></a>

### 削除の意味と、削除後の状態を定める

- **基準**：作成できるものには削除がある。削除できないもの（有効化、あらかじめ定義された設定など）は、何が「削除済み」の状態なのかを書く。予約削除や論理削除がある場合は、状態の遷移（取り消し、再予約、削除後の一覧での見え方、同じ名前での再作成）を書く。削除のオプションはリソースの属性として持てる形にする。削除しても、更新のたびに増えた履歴（バージョンなど）が残らないか、上限が書かれている。関連リソースが残っているときの振る舞いを書く。
- **確認方法**：作成があって `DELETE` がないリソース、`schedule-destruction` のような削除の代わりのオペレーション、削除の `409` の条件。
- **理由**：削除の意味が決まっていないと、ツールは削除を確実に完了扱いにできず、同じ名前で作り直せるかもわかりません。予約期間のような削除のオプションは、IaC ツールによっては削除時に設定を参照できないため、固定値になりがちです（[Carina の例](../feedback/carina.md#delete-gets-no-attributes-2026-12-13)）。
- **悪い例**：[セキュリティコントロールの有効化と評価ルール](../feedback/sakura-cloud/security-control.md#delete-semantics)、[KMS の鍵の破棄](../feedback/sakura-cloud/kms-secret-manager.md#kms-destruction)、[削除できず空にするしかない IAM ポリシー](../feedback/sakura-cloud/iam.md)、[AppRun 共用型の更新のたびに増えるバージョン](../feedback/sakura-cloud/apprun-shared.md)、[関連リソースが残るバケットの削除](../feedback/sakura-cloud/object-storage.md)。
- **良い例**：`DELETE /activation` を用意するか、「有効化は削除できず、`isActive: false` が削除済みの状態」と書く。鍵の状態遷移図を載せ、復元をオペレーションとして公開する。
- **優先度の目安**：P2

## 秘密情報

<a id="no-secrets-in-reads"></a>

### 秘密情報を読み取りのレスポンスに含めない

- **基準**：パスワード、クライアントシークレット、ペアリング用のキーなどの秘密を、取得や一覧のレスポンスに含めない。どうしても読み出す必要があるものは、権限を分けられる専用のオペレーションで返す。
- **確認方法**：レスポンスのスキーマで、名前に `secret`、`password`、`key`、`token` を含むフィールド。特に `required` になっているもの。
- **理由**：IaC ツールは読み取った値を state に保存し、state は平文でファイルや Git に残ります。閲覧権限だけの利用者にも秘密が見えてしまいます。
- **悪い例**：[CloudHSM のピアとローカルルーターのシークレットキー](../feedback/sakura-cloud/cloudhsm.md#cloudhsm-secret-in-responses)、[API ゲートウェイの OIDC のクライアントシークレット](../feedback/sakura-cloud/apigw.md)。
- **良い例**：秘密は `writeOnly` にし、レスポンスには含めない。
- **優先度の目安**：P1

<a id="write-only-secrets"></a>

### 書き込み専用の値は「保持」と「有無の確認」ができる

- **基準**：書き込み専用の値は、更新で送り直さなくても保存済みの値を保てる（省略や `action: keep`）。値そのものは返さず、設定されているかどうか（`has_secret`）や、変更を検出できる情報（ハッシュ、指紋、更新日時）を返す。
- **確認方法**：`writeOnly` のフィールドについて、更新で省略したときの扱いと、読み取りで何がわかるか。
- **理由**：保持できないと、関係のない属性を変えるたびに秘密を送り直すことになり、ツールが秘密を持ち続ける必要があります。有無や変更がわからないと、コントロールパネルで消されたり変えられたりしても検出できません。
- **悪い例**：[イベントバスの処理設定の秘密](../feedback/sakura-cloud/eventbus.md#eventbus-secret-state)（有無も確認できず消せない）、[API ゲートウェイの証明書](../feedback/sakura-cloud/apigw.md#apigw-replace-certificate)（名前を変えるだけで PEM の送り直しが必要）。
- **良い例**：[AppRun 共用型](../feedback/sakura-cloud/apprun-shared.md)のレジストリのパスワードとシークレットの値は、読み出せず、更新時に `action: keep` で保存済みの値を使えます。これに変更を検出できる情報が加わると理想的です。
- **優先度の目安**：P2

<a id="no-server-generated-secrets"></a>

### サーバーが生成する秘密に頼らない

- **基準**：アクセスキーなどの秘密をサーバーが生成して一度だけ返す形にしない。利用者が生成した公開鍵を登録する、または利用者が値を指定できる形にする。
- **確認方法**：作成や `rotate` のレスポンスで秘密を返すオペレーション。
- **理由**：IaC ツールで作成すると、返ってきた秘密が state に平文で残ります。避けるにはそのリソースを IaC の管理対象から外すしかありません（[Carina の例](../feedback/carina.md#server-generated-secrets-end-up-in-state-as-plain-text-2026-12-13)）。
- **悪い例**：[オブジェクトストレージのパーミッションのアクセスキー](../feedback/sakura-cloud/object-storage.md)、[モニタリングスイートのアクセスキー](../feedback/sakura-cloud/monitoring-suite.md)、[アドオンの脆弱性検知のインストールスクリプト](../feedback/sakura-cloud/addon.md)。
- **良い例**：IAM のサービスプリンシパルの鍵は、利用者が生成した公開鍵をアップロードする方式（`upload-key`）で作れるため、秘密鍵が state に入りません。
- **優先度の目安**：P2

<a id="delegated-credentials"></a>

### 秘密をコピーさせず、権限を委ねる

- **基準**：サービスがほかの API を呼ぶとき、利用者の長期間有効な認証情報をコピーさせず、サービスプリンシパルなどの権限を参照する形にする。組織が使える認証方式（サービスプリンシパルなど）をすべて受け付ける。
- **確認方法**：ほかのサービスを呼ぶための認証情報を受け取るフィールドやオペレーション。受け付ける認証方式の種類。
- **理由**：秘密をコピーすると、IaC の設定や state に秘密が入り、ローテーションも難しくなります。特定の認証方式しか受け付けないと、その方式を禁止している組織では機能自体が使えません。
- **悪い例**：[イベントバスの `set-secret`](../feedback/sakura-cloud/eventbus.md#eventbus-sp-credentials)（API キーしか受け付けない）。
- **良い例**：処理が代理で動く IAM サービスプリンシパルを ID で参照させる。
- **優先度の目安**：P1

## 処理の流れと前提

<a id="async-operations"></a>

### 非同期の処理は状態を読み取れる

- **基準**：時間のかかる作成・更新・削除は `202` で識別子を返し、その識別子での `GET` が処理の状態（実行中、成功、失敗）を返す。状態の値を enum で列挙し、「完了」とみなす条件を書く。
- **確認方法**：`202` を返すオペレーション。状態を確かめる方法と、その値の一覧。成功後にさらに待つ必要があるか。
- **理由**：IaC ツールは 1 回の呼び出しの中で長く待てないことがあり、識別子を先に記録して後から確認します（[ADR 0012](../adr/0012-asynchronous-creates.md)）。状態の値や完了の条件がわからないと、ツールは推測で待つことになります。
- **悪い例**：[アドオン](../feedback/sakura-cloud/addon.md)：状態の値が列挙されておらず、取得のレスポンスにデプロイ名がなく、成功後もルートが現れるまで待つ必要がある。
- **良い例**：`202` で `{ "id": ..., "operation": ... }` を返し、`GET /<collection>/{id}` が `provisioningState` を含む。
- **優先度の目安**：P2

<a id="explicit-prerequisites"></a>

### 暗黙の前提と副作用を書く

- **基準**：リソースを作る前に必要な操作（利用登録、アカウントの作成）、必要な権限（IAM ロール）、作成や更新で起きる副作用（課金の開始、バージョンの追加）を仕様に書く。前提は、できれば API 側で自動的に満たす。
- **確認方法**：説明文に書かれていない前提がないか。ほかのツール（公式の Terraform プロバイダや SDK）が作成前に何を呼んでいるか。
- **理由**：前提を知らないツールは、新しいアカウントでだけ失敗します。必要な権限が実行時にしかわからないと、適用前にサービスプリンシパルを準備できません。
- **悪い例**：[AppRun 共用型の利用登録](../feedback/sakura-cloud/apprun-shared.md)、[オブジェクトストレージのサイトアカウント](../feedback/sakura-cloud/object-storage.md)、[セキュリティコントロールのルールに必要な IAM ロール](../feedback/sakura-cloud/security-control.md)、[API ゲートウェイの契約で始まる課金](../feedback/sakura-cloud/apigw.md)。
- **良い例**：アカウントがなければバケットの作成時に自動で作る、と書く。ルールごとに必要なロールを仕様の説明に載せる。
- **優先度の目安**：P2

## エンドポイントと一覧

<a id="one-endpoint"></a>

### エンドポイントとリソースのスコープを 1 つに定める

- **基準**：API ごとに正規のエンドポイントを 1 つ書き、リソースが全体で共通なのか、ゾーン・リージョン・サイトごとなのかを書く。`servers` には実際に使えるものだけを載せ、可変の部分は `servers` の変数で表す。1 つの仕様の中でベース URL を使い分けない。URL を連結したときにスラッシュが重ならない。
- **確認方法**：トップレベルとオペレーションごとの `servers`。ゾーン名が URL に含まれる場合、ほかのゾーンで同じリソースが見えるか。
- **理由**：先頭のサーバーを選んだツールが、公式ツールとは別のリソースを見ることになります。オペレーションごとの `servers` は多くの生成器が読まないため、クライアントが自分で URL を組み立てることになります。
- **悪い例**：[セキュリティコントロール、KMS、シークレットマネージャ](../feedback/sakura-cloud/README.md#one-endpoint)、[オブジェクトストレージのフェデレーション API とサイト API](../feedback/sakura-cloud/object-storage.md#object-storage-bases)、[モニタリングスイートの末尾のスラッシュ](../feedback/sakura-cloud/monitoring-suite.md)、[CloudHSM の提供ゾーン](../feedback/sakura-cloud/cloudhsm.md)。
- **良い例**：`servers: [{ url: "https://.../{site}/v2", variables: { site: { enum: [...] } } }]` とし、フェデレーション API は別の文書にする。
- **優先度の目安**：P2

<a id="plain-query-filters"></a>

### 一覧の絞り込みとページングを普通のパラメータで書く

- **基準**：一覧の絞り込みは、名前付きのクエリパラメータか、サービスごとのパスで表す。ページングの方式、`page_size` の上限、トークンの扱いを書く。一覧のレスポンスにはスキーマに合う項目だけが入る。
- **確認方法**：説明文にしか書かれていないクエリ文字列、名前のない JSON のクエリ、ページングの説明。
- **理由**：仕様で表せないパラメータは、生成クライアントから送れません。ページングの規則がわからないと、取りこぼしやエラーが起きます。
- **悪い例**：[`/commonserviceitem` の JSON のクエリ文字列](../feedback/sakura-cloud/README.md#query-filters)、[セキュリティコントロールのトークン方式のページング](../feedback/sakura-cloud/security-control.md)、[シークレットマネージャの `Count` / `From`](../feedback/sakura-cloud/kms-secret-manager.md)。
- **良い例**：`GET /simplemq/queues` や `GET /commonserviceitem?provider_class=simplemq`。
- **優先度の目安**：P2

## 仕様の書き方

<a id="documented-auth"></a>

### 実際に使える認証方式を仕様に書く

- **基準**：API が受け付けるすべての認証方式を `securitySchemes` と `security` に書く。トークンを交換して使う方式は、交換の手順（クレーム、有効期間、有効期限のフィールド、トークンの使える範囲）を規範となる文書で書く。
- **確認方法**：`securitySchemes` の有無と内容。説明文の認証の記述と、公式 SDK の実装が一致しているか。
- **理由**：仕様から生成したクライアントは、書かれた認証方式にしか対応できません。安全な方式（サービスプリンシパル）が書かれていないと、各ツールが SDK を読んで再現することになり、推奨されない方式（長期間有効な API キー）が使われ続けます。
- **悪い例**：[すべての仕様が `BasicAuth` だけ](../feedback/sakura-cloud/README.md#bearer-auth)、`securitySchemes` のない[API ゲートウェイ](../feedback/sakura-cloud/apigw.md)と[ネットワーキングスイート](../feedback/sakura-cloud/networking-suite.md)、[説明文と SDK で食い違うトークン交換](../feedback/sakura-cloud/README.md#認証)。
- **良い例**：`BasicAuth` と並べて Bearer（または OAuth2 の JWT Bearer）を宣言し、トークン交換の規範となるページにリンクする。
- **優先度の目安**：P1

<a id="valid-spec"></a>

### 仕様が妥当で、ほかの API と揃っている

- **基準**：仕様が OpenAPI と JSON Schema のバリデータを通る。エラーの形式、ステータスコードの型、RFC 7807 のフィールドの意味が、ほかの API と揃っている。`title` は識別子にできる英語にする。生成器固有の拡張（`x-go-name` など）に頼らないと生成できない名前の衝突がない。必須フィールドが正しく `required` になっている。
- **確認方法**：Spectral などの lint と JSON Schema のバリデータにかける。エラーレスポンスのスキーマをほかの API と比べる。`$ref` と同じ階層のキーワード、`default: null`、日本語の `title`、`type: number` のステータスコード。
- **理由**：仕様の不備は、生成器ごとの手作業のパッチになります（このリポジトリの `xtask/src/codegen.rs` にもあります）。エラー形式がばらばらだと、ツールが利用者に意味のあるエラーを表示できません。
- **悪い例**：[妥当で一貫したスキーマにする](../feedback/sakura-cloud/README.md#valid-schemas)の一覧、[モニタリングスイートのマッチャーの `title: Type`](../feedback/sakura-cloud/monitoring-suite.md)、[セキュリティコントロールの `title` と `detail`](../feedback/sakura-cloud/security-control.md)、[3 つのエラー形式](../feedback/sakura-cloud/object-storage.md)。
- **良い例**：公開前に CI で lint を通す。エラーは 1 つの形式（RFC 7807 なら `title` が種類、`detail` が個々の説明）に揃える。
- **優先度の目安**：P3（レスポンスが検証に通らないなど、実行に影響するものは P2）

<a id="discriminated-unions"></a>

### union には判別子を付ける

- **基準**：`oneOf` には `discriminator` と `mapping` を付ける。どの型になるかがほかのフィールドで決まる場合は、そのことを書く。1 値の enum だけで区別する union や、`required` だけの `anyOf` を避ける。
- **確認方法**：`oneOf` と `anyOf` のすべて。
- **理由**：判別子がないと、検証エラーがわかりにくく、生成器はタグのない enum を作り、送りたい型を選べないことがあります。
- **悪い例**：[セキュリティコントロールの評価ルールとシンプル通知の `Settings`](../feedback/sakura-cloud/README.md#discriminated-unions)、[API ゲートウェイの `Certificate` の `anyOf` とルート認可の `oneOf`](../feedback/sakura-cloud/apigw.md)、[ネットワーキングスイートの 1 値の enum](../feedback/sakura-cloud/networking-suite.md)。
- **良い例**：`discriminator: { propertyName: type, mapping: { ... } }` を付け、型ごとに使えるパラメータを一文で書く。
- **優先度の目安**：P3

<a id="versioned-spec"></a>

### 仕様をバージョン管理して配布する

- **基準**：仕様を変更履歴付きのバージョン管理されたリポジトリで公開する。すべての API で OpenAPI のバージョンを揃える。IaC で扱うすべての API に OpenAPI の文書がある。テスト用のモックが仕様と同じ認証方式と振る舞いを持つ。
- **確認方法**：仕様の入手先、バージョン、変更履歴。`openapi:` の値。モックの有無と、受け付ける認証方式。
- **理由**：ツールは仕様のリビジョンを固定し、差分を見て追従します。それができないと、変更に気づくのは利用者の不具合報告になります。
- **悪い例**：[バージョン管理された、OpenAPI のバージョンを揃えた仕様の配布](../feedback/sakura-cloud/README.md#spec-distribution)、[sakumock で Bearer トークンを受け付ける](../feedback/sakura-cloud/tooling.md#sakumock-bearer)。
- **良い例**：タグ付きのリポジトリで仕様を公開し、リリースノートに変更したオペレーションを書く。
- **優先度の目安**：P3

## このガイドラインの更新

新しいフィードバックを書いたら、当てはまる観点の「悪い例」にリンクを足してください。どの観点にも当てはまらない指摘が出たら、観点を追加し、[観点の一覧](#観点の一覧)の表にも載せてください。観点の ID はリンク先として使うので、変えないでください。見出しには番号を付けません。
