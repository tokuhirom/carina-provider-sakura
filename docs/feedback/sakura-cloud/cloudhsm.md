# さくらのクラウドへのフィードバック：CloudHSM（`/cloudhsm`）

> **注記**：このフィードバックは、このプロバイダの開発中の観察をもとに AI（Claude）が作成したものです。誤りや推測が含まれている可能性があります。

## 提案

### <a id="cloudhsm-peer-response"></a>ピア作成のレスポンスで作成したピアを返し、ピア単体を取得できるようにする（P2）

- **問題**：`POST /cloudhsm/cloudhsms/{resource_id}/peers` は 204 で本文を返しません。ピア単体の `GET` もありません。
- **IaC への影響**：作成の結果を確かめるには、ピアの一覧を取得してローカルルーターの ID で探す必要があります。作成がタイムアウトしたときも同じです。
- **提案**：作成のレスポンスで作成したピアを返し、`GET /cloudhsm/cloudhsms/{resource_id}/peers/{peer_id}` を追加してください。

### <a id="cloudhsm-secret-in-responses"></a>ペアリング用のシークレットキーを読み取りのレスポンスに含めない（P2）

- **問題**：ピア一覧（`CloudHSMPeer.SecretKey`、必須）と CloudHSM の `LocalRouter.SecretKey` に、ペアリング用のシークレットキーがそのまま含まれます。
- **IaC への影響**：IaC ツールは読み取った値を state に平文で保存します。このプロバイダは、ピアのシークレットキーを書き込み専用として扱い、ローカルルーターのシークレットキーは読み取らないようにしています。そのため、ローカルルーターのシークレットキーはコントロールパネルなどで確認してもらう必要があります。
- **提案**：シークレットキーは作成時のレスポンスだけで返すか、専用のエンドポイント（権限を分けられるもの）で返してください。少なくとも `CloudHSMPeer.SecretKey` を必須から外してください。

## 観察記録

- **2026-12-13**：仕様の `servers` は石狩第 1 ゾーン（`is1a`）から東京第 2 ゾーン（`tk1b`）までの 5 つを並べていますが、CloudHSM がどのゾーンで提供されているかは書かれていません。sacloud-sdk-go の CloudHSM クライアントの既定は `is1b` で、Terraform プロバイダはリソースごとに `zone` を指定します。このプロバイダは今のところ `is1b` だけに対応しています（[API ごとにエンドポイントを 1 つに定めて明記する](README.md#one-endpoint)）。
- **2026-12-13**：ピアの作成（`POST .../peers`）は 204 で本文を返しません。このプロバイダは一覧からローカルルーターの ID で探しています（[提案](#cloudhsm-peer-response)）。
- **2026-12-13**：ピア一覧の `CloudHSMPeer.SecretKey` は必須で、CloudHSM の `LocalRouter.SecretKey` もレスポンスに含まれます（[提案](#cloudhsm-secret-in-responses)）。
- **2026-12-13**：ピアの削除 `DELETE /cloudhsm/cloudhsms/{resource_id}/peers/{peer_id}` は、パラメータが `peer_id`、`resource_id` の順に宣言されていて、パス上の順序と逆です。仕様としては問題ありませんが、宣言順にパスを組み立てていたこのプロバイダのコード生成器の不具合が見つかりました（生成器側で修正済み）。
- **2026-12-13**：sakumock の CloudHSM は `/{zone}/api/cloud/1.1` の下にあります（例：`/cloudhsm/is1b/api/cloud/1.1`）。ほかの `/cloud/1.1` 系のサービスと違ってゾーンを含める必要があり、最初は 404 になりました。
