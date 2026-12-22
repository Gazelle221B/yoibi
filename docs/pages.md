# 宵火航路をブラウザーで遊ぶ

[宵火航路を開く](https://gazelle221b.github.io/yoibi/)　·　[船長の手引き](how-to-play.md)　·　[ダウンロード版](https://github.com/Gazelle221B/yoibi/releases/latest)

WebGPU が使える Chrome または Edge で、上のリンクを直接開きます。初回は「出航準備中」のあと、並列処理の準備のために一度だけ自動で読み込み直します。海が見えたらキーを押すか画面をクリックすると音が出ます。

- **G** で自動操舵。自分で操るなら **W / S** で帆、**A / D** で舵。海に浮かぶ灯を **E 長押し** で回収し、灯台の港へ運びます。**K** で航海を記録します。
- **T → F10 → 1** で酒場の全曲試聴を開き、先頭の曲に移ります。**↑** を一度で新曲「Walk Her Round」、二度で「暁の引き潮」、三度で「五更かぞえ唄」を選択。**Enter** で演奏し、拍に合わせて **Space** で杯を鳴らします。マウスやタッチで曲名も選べます。
- **N → 僚船を呼ぶ** で 3 隻を招集します。霧笛が聞こえたら 6 秒以内に **H**。**B** で歌い、**G** に舵を任せてみてください。灯路を 3 本保ったまま灯を持ち帰ると船団点が 150 点入ります。**N → 技術展示** では、近くの船、署名を確認した船、同じ歌を歌う船、加速に効く 160 m 以内の船を見比べられます。
- **F6** で砲戦演習。**F4** を押すと 1 千隻、1 万隻、10 万隻の順に手元で模擬船を動かします。もう一度押すと戻ります。**N → 技術展示** で実通信の計測と見比べてください。

単独航海、僚船、演習、酒場、展示にはサーバーの設定は要りません。僚船はこのタブで動作し、各船が実際の WebRTC 接続で合図や帰港の確認を交わします。人と同じ船や海に入るときは、全員に届く信頼できる `wss://` 中継を [通信先の設定](connect.md) に入力します。乗船用の常設中継は設けていません。

## 起動に困ったら

- 画面が「WebGPU が使えません」で止まったら、ブラウザーのハードウェア アクセラレーションと GPU ドライバーを確認してください。対応 GPU のある Windows では [Windows 版](https://github.com/Gazelle221B/yoibi/releases/latest) も選べます。
- 「並列処理の準備ができません」と出たら、通常のタブで直接開き、サイトデータと Service Worker を許可して「もう一度」を押します。強制再読み込み直後は、もう一度だけ通常の読み込みが入ります。
- 僚船には WebRTC が必要です。古いページの制約で埋め込めないときは、通常の再読み込みで更新します。船が届かない場合は単独航海を続けられます。[ZIP 版の埠頭](https://github.com/Gazelle221B/yoibi/releases/latest) でも僚船を呼べます。
- 音が出なければ「音を入れる」ボタンか海面をクリックし、ブラウザーのタブのミュート設定とゲームの音量を確認します。
- 記録はブラウザーのプロファイルと配信元に属します。別の PC、別のブラウザー、ZIP 版とは自動同期されません。サイトデータの削除は航海のセーブや署名用の鍵も消します。台帳の退避方法は [航海台帳](ledger.md) を参照してください。

## 公開ファイルの作り方

[WebGPU 版のビルド](build.md) を終えてからリポジトリのルートで実行します。出力先の親を用意し、まだ存在しないフォルダーを指定します。

```powershell
New-Item -ItemType Directory -Path ./artifacts -Force | Out-Null
node tools/package-pages.mjs ./artifacts/pages-01
node --test tests/package-pages.test.mjs tests/pages-worker.test.mjs tests/pages-start.test.mjs tests/browser-bundles.test.mjs tests/harbour-*.test.mjs
```

[組み立て処理](../tools/package-pages.mjs) は `dist` から配布対象だけを複製し、クレジットとライセンスを同梱します。起動部分を [Pages 用](../web/pages-start.js) に差し替え、空の `.nojekyll` を加えます。ゲーム本体と僚船の JavaScript は [ソースから再構築](../tools/browser-bundles.mjs) し、タブ内で接続先を交換する処理を Pages 版だけに組み込みます。ZIP の埠頭はこれまでどおり HTTP 応答に分離ヘッダーを付け、Service Worker を登録しません。

録音素材の `yoibi.pak` は、環境変数 `YOIBI_EXTRA_PAK` で指したときだけ `assets/yoibi.pak` として加わります（[追加の効果音](build.md#追加の効果音yoibipak)）。`dist` に残っている pak だけでは加わりません。GitHub Actions には pak が無いので、pak 入りの版は手元で組み立てて公開します。

ビルドは手元で行います。検証済みのフォルダーは、次のコマンドで公開します。

```powershell
node tools/deploy-pages.mjs ./artifacts/pages-01
```

このコマンドは、フォルダーの中身を非公開リポジトリ `Gazelle221B/yoibi-site` にコミットします。そのあと、このリポジトリの [Pages ワークフロー](../.github/workflows/pages.yml) をそのコミットの SHA を指定して起動し、配信の完了まで待ちます。

ワークフローは、読み取り専用のデプロイキー(シークレット `SITE_DEPLOY_KEY`)で配信物を取得し、GitHub Pages に直接配信します。そのため配信物は、この公開リポジトリの履歴にもブランチにも入りません。Asset Store の素材のように素材ファイル単体での再配布が禁じられたものを使っても、ソースのリポジトリから素材が見えることはありません。ただし、ブラウザーに配信されたファイルは誰でも取得できます。そうした素材は元の形式のまま置かず、ゲーム用の形式に変換してから組み込みます。

前の版に戻すには、戻したい版の `yoibi-site` のコミット SHA を指定して、Actions の画面から「Pages」ワークフローを手動で起動します。`gh-pages` ブランチは 0.3.0 までの配信に使っていたもので、今は使っていません。

[配信範囲を限定した Service Worker](../web/yoibi-sw.js) はゲームのナビゲーションとワーカーに必要な分離ヘッダーを加え、JS、Wasm、JSON、CSS を再検証します。ゲームが埋め込めるページは配信範囲内の `companion.html` だけです。ナビゲーションの `Server-Timing` に `yoibi-escorts` がない旧版からは、更新が済んだ後に一度だけ自動で読み込み直します。Cache Storage にファイルを保存しません。動画の Range 要求はそのまま通します。公開後の実機確認には WebGPU 対応の Chrome と次のコマンドを使えます。

```powershell
node tools/smoke-pages.mjs https://gazelle221b.github.io/yoibi/
node tools/smoke-pages-escort.mjs https://gazelle221b.github.io/yoibi/
```

二つ目の試験では 3 隻との合流、新曲 2 曲の追従、帰港と台帳、離脱と再招集、WebRTC を無効にした後の単独航海を確認します。接続経路は ICE 候補の種類だけを記録します。

時間をかけて航海を確かめる場合は [一灯から二十灯までの通し試験](performance.md#公開版で一灯から二十灯まで) を使います。短い実機映像は [航海編と船団編](footage.md) にまとめました。

通常の更新で不具合が出たら、最後に動作した配布物に戻します。Service Worker 自体を停止する場合は、ゲームを起動しない静的な案内ページと、次の内容の `yoibi-sw.js` を同時に同じパスに配信します。登録を解除した後に古いタブを閉じ、再訪問で登録が残っていないことを確認します。セーブや他のプロジェクトのデータは削除しません。

```js
self.addEventListener('install', event => event.waitUntil(self.skipWaiting()));
self.addEventListener('activate', event => event.waitUntil(self.registration.unregister()));
```
