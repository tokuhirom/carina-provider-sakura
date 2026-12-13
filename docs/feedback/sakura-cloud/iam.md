# さくらのクラウドへのフィードバック：IAM（`/cloud/api/iam/1.0`）

> **注記**：このフィードバックは、このプロバイダの開発中の観察をもとに AI（Claude）が作成したものです。誤りや推測が含まれている可能性があります。

[さくらのクラウドへのフィードバック](README.md)の一部です。提案には「問題」「IaC への影響」「提案」を、観察記録にはその元になった日付（JST）付きの記録を書いています。

## 提案

ここにも当てはまる、複数の API にまたがる提案：[作成を冪等にする](README.md#idempotent-create)、[作成リクエストでリソースの状態をすべて指定できるようにする](README.md#full-state-on-create)、[1 件ずつ取得できる API](README.md#single-item-reads)、[フィールドの型を 1 つにし、送受信で揃える](README.md#one-type-per-field)、[妥当で一貫したスキーマにする](README.md#valid-schemas)。

<a id="iam-policy-bindings"></a>

### IAM ポリシーのバインディング単位の更新、または同時更新の制御

**問題**：プロジェクト、フォルダ、組織のポリシー（`/projects/{id}/iam-policy`、`/folders/{id}/iam-policy`、`/organization-iam-policy`、`/organization-id-policy`）は、文書全体の取得と置き換えしかできません。etag も `DELETE` もありません。

**IaC への影響**：1 つの設定が対象のポリシー全体を所有するしかありません。それぞれ 1 つのロールを付与する 2 つの設定（または設定とコントロールパネル）は、気づかないまま互いを上書きします。リソースを削除してもポリシーを空にすることしかできず、ツール自身が使っている認証情報まで締め出してしまう恐れがあります。

**提案**：`POST .../iam-policy/bindings` と `DELETE .../iam-policy/bindings`（ロールとプリンシパルの組を 1 つ追加・削除）を追加してください。また `etag` を返し、`PUT` で `If-Match` を確認するようにして、文書全体の書き込みが同時に行われた変更を黙って消さないようにしてください。

## 観察記録

参照先は sakumock v0.17.0 の `iam/openapi/openapi.yaml`（このリポジトリでは `openapi/iam-api.yaml`）です。

- **`Folder` が定義していないプロパティを必須にしている（2026-12-13）**：`Folder` スキーマは `required` に `type` を挙げていますが、`type` プロパティは定義されておらず、API も（sakumock での再現では）返しません。生成器はこれを形のわからない必須フィールドとして扱い、フォルダのレスポンスをすべて拒否します。このリポジトリの生成器は、オブジェクトが定義していない必須名を取り除くようにしました（`xtask/src/codegen.rs` の `normalize_schema`）。
- **nullable なフィールドの `default: null`（2026-12-13）**：`Folder.parent_id` と作成リクエストの `parent_id` は `nullable: true, default: null` です。JSON Schema のツール（typify）は、nullable を適用する前の型に合わない既定値として拒否します。この既定値は nullable 以上の意味を持たないので、生成器では null の既定値を取り除いています。
- **プロジェクト作成のリクエストが null の親を受け付けない（2026-12-13）**：`CreateProject.parent_folder_id` は nullable ではないので、最上位のプロジェクトではフィールドを省略する必要があります。一方、移動のリクエスト（`MoveProjects.parent_folder_id`）は最上位を `null` で表し、フォルダはどこでも `null` を受け付けます。「最上位」の表し方が 1 つなら扱いやすくなります。
- **プロジェクトとフォルダの親は、移動 API 以外では変更できない（2026-12-13）**：`Project.parent_folder_id` は `readOnly` で、`PUT /projects/{id}` と `PUT /folders/{id}` では親を変更できません。呼び出し側は変更を検知して、`move-projects` / `move-folders` を別に呼ぶ必要があります。`PUT` で親を受け付ければ、「あるべき状態への更新」が 1 回で済みます。
- **サービスプリンシパルの鍵を 1 件だけ取得する方法がない（2026-12-13）**：`GET /service-principals/{id}/keys/{key_id}` がないので、プロバイダは鍵の一覧をページングして 1 件を探しています。
- **フォームエンコードのオペレーションはトークンのエンドポイントだけ（2026-12-13）**：`issueServicePrincipalToken` は `application/x-www-form-urlencoded`（RFC 7523）で、他のオペレーションとは異なります。OAuth としては標準的ですが、すべて JSON だと想定する生成器のために仕様に一言あると助かります。このリポジトリの生成器はこのオペレーションを飛ばしています（トークン交換は `cmd/carina-sakura` で行います）。
- **ポリシーのスキーマはすべてのフィールドが省略可能（2026-12-13）**：`IamPolicy`、`IdPolicy`、`Principal` には `required` がないので、ロールのないバインディングや ID のないプリンシパルも仕様の検証を通ります。enum なのは `role.type`（`preset`）だけです。プロバイダが自前で確認しています。ロールとプリンシパルの種類の語彙（`iam-roles`、`id-roles`、`user` / `group` / `service-principal`）もポリシーのスキーマと結び付いていません。
- **ポリシーは削除できず、空にすることしかできない（2026-12-13）**：ポリシーは対象が存在する限り存在し、`DELETE` がありません。書き込みは文書全体の `PUT` だけなので、それぞれ 1 つのロールを付与する 2 つのツールは互いを上書きします。バインディング単位の追加・削除（または楽観的な同時更新制御のための etag）があれば、設定が自分の付与だけを所有できます。
- **ID が整数で、他の API は文字列（2026-12-13）**：IAM の ID は JSON の整数ですが、`/cloud/1.1` のリソースや他の多くの API は文字列の ID を返します。プロバイダは、サービスをまたぐ参照の見た目を揃えるため、すべての ID を文字列として扱っています。
- **グループのメンバーは一覧の丸ごと置き換えしかできない（2026-12-13）**：`PUT /groups/{group_id}/memberships` は `compat_users` の一覧全体を置き換えます。1 人だけ追加・削除する API がないため、IaC とコントロールパネルの両方でメンバーを変えると、後から書いた方が相手の変更を消します。このプロバイダの `sakura.iam.GroupMembership` はグループ単位で一覧を持ち、削除時は空の一覧を送ります。また、`compat_users` が何を指すのか（コントロールパネルのユーザーなのか）が仕様に書かれていません。
