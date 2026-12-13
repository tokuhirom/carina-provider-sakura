# さくらのクラウドへのフィードバック：シンプル MQ のキュー（`/commonserviceitem`）

> **注記**：このフィードバックは、このプロバイダの開発中の観察をもとに AI（Claude）が作成したものです。誤りや推測が含まれている可能性があります。

[さくらのクラウドへのフィードバック](README.md)の一部です。提案には「問題」「IaC への影響」「提案」を、観察記録にはその元になった日付（JST）付きの記録を書いています。

## 提案

この API 固有の提案はまだありません。

ここにも当てはまる、複数の API にまたがる提案：[作成リクエストでリソースの状態をすべて指定できるようにする](README.md#full-state-on-create)、[`PUT` で省略したフィールドの扱いを定める](README.md#put-omitted-fields)、[絞り込みを通常のクエリパラメータにする](README.md#query-filters)、[フィールドの型を 1 つにし、送受信で揃える](README.md#one-type-per-field)。

## 観察記録

- **作成時にキューの設定を指定できない（2026-12-13）**：`CreateQueueRequest` が受け付けるのは `Name`、`Description`、`Tags`、`Icon` だけで、`VisibilityTimeoutSeconds` と `ExpireSeconds` は続く `PUT`（`ConfigQueueRequest`）でしか設定できません。IaC には 2 回のリクエストが必要で、2 回目が失敗したキューを記録しておく必要があります。作成時に `Settings` を受け付ければ 1 回で済みます。
- **既定値が明記されていない（2026-12-13）**：仕様では `30` と `345600` が `VisibilityTimeoutSeconds` と `ExpireSeconds` の `example` として書かれているだけです。プロバイダは sakumock に合わせてこれを既定値にしていますが、`default` キーワードがあれば確かなものになります。
- **一覧の絞り込みを OpenAPI で表現できない（2026-12-13）**：`listQueues` の説明は `/commonserviceitem?{"Filter":{"Provider.Class":"simplemq"}}` を呼ぶよう書いていますが、これはパラメータ名のない JSON をそのままクエリ文字列にしたものです。付けないと他のサービスの項目が一覧に混ざり、`CommonServiceItem` のスキーマに合いません。生成クライアントでは送れないため、sacloud-sdk-go は生成コードにパッチを当て（`api/simplemq/patch/01_list_filter.patch`）、このプロバイダはリクエストを手書きしています。名前付きのクエリパラメータか、`/simplemq/queues` のようなパスがあれば両方解決します。
- **`PUT` で省略したフィールドの扱いが書かれていない（2026-12-13）**：`ConfigQueueRequest` で必須なのは `Settings` だけです。`Description` や `Tags` を省略したときに現在の値が残るのか消えるのかが書かれていません。sakumock では消えます。プロバイダは `Description` を常に送り（消すときは空文字列）、`Tags` は生成された型が空の配列を省略するため、空のときは省略するしかありません。
- **`ID` が `oneOf: [string, integer]`（2026-12-13）**：`CommonServiceItem.ID` はどちらの型にもなりえますが、パスパラメータは文字列です。型が 1 つなら、すべてのクライアントから union が 1 つ減ります。
- **別のエラー形式（2026-12-13）**：`/cloud/1.1` の API は `is_fatal`、`serial`、`status`、`error_code`、`error_msg` で応答し、セキュリティコントロールの RFC 7807 形式とは異なります。クライアントは両方のデコーダが必要です。
