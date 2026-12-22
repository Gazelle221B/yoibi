# 宵火航路のビルドと撮影

コマンドはリポジトリのルートから PowerShell 7 で実行します。配布済みの ZIP で遊ぶ場合は [起動方法](../README.md#遊ぶ) に進んでください。収録済みの絵と音はリポジトリにあり、開発時もモデルのダウンロードは不要です。

## Windows x64

検証した構成は Rust 1.100.1、Windows の MSVC ツールチェーン、Vulkan を利用できる GPU です。wgpu の DX12 バックエンドもビルドに含めています。

```powershell
cargo build --locked --release --bin yoibi
cargo run --locked --release --bin yoibi -- --width 1600 --height 900
```

- 単体で持ち運ぶ場合は実行ファイルの横に `assets` フォルダーを置きます。通常は実行ファイルのフォルダーに保存します。テスト専用の保存先は `--save パス`、一時的な航海には `--no-save` を使えます。
- `--seed 2026` で海図を固定できます。シードを明示した起動では、別途 `--save` を指定しない限り通常のセーブを読み書きしません。
- 実行ファイルには WGSL を埋め込みます。開発中にシェーダーをファイルから読むには `--features live-shaders` を付けてビルドします。

## WebGPU

Node.js 22 以降、rustup、`rust-src` と対応する wasm-bindgen CLI を使います。既に同じ版がある場合はインストールを省けます。安定版の Rust は引き続きデスクトップ版で使います。

```powershell
npm.cmd ci
rustup toolchain install nightly-2026-03-05 --profile minimal --component rust-src
cargo install wasm-bindgen-cli --version 0.2.130 --locked
./tools/build-web.ps1
npm.cmd run serve
```

[ローカルの埠頭](http://127.0.0.1:7319) を WebGPU 対応の Chrome または Edge で開きます。共有メモリを使うため、分離ヘッダーが必要です。HTML ファイルの直接起動では動作しません。

`build-web.ps1` は SIMD128 とアトミック操作を有効にして標準ライブラリもコンパイルします。Rust の出力は `web/pkg`、配布サイトは `dist` に入ります。JS・HTML・CSS と計測データだけを変更した場合は `npm.cmd run build` で更新できます。配信先、Nostr 中継と ICE の設定は [通信先の設定](connect.md) と [Mist の構成](mist.md) を参照してください。

## 追加の効果音と船のモデル（yoibi.pak）

砲声や波などの一部を録音素材で鳴らし、船を購入素材のモデルに差し替える `yoibi.pak` は任意のファイルです。購入素材から作るため、このリポジトリにも Git の履歴にも入れません（`.gitignore` で `*.pak` を除外しています）。作り方は非公開の AssetBank リポジトリの `tools/yoibi-pak` にあります。pak が無いとき、または読めないときは、すべて今までどおり合成音で鳴り、船も手続き生成のものになります。公開リポジトリだけでのビルドとテストは pak 無しで通ります。

pak を同梱するには、ビルドと配布のときに環境変数 `YOIBI_EXTRA_PAK` で pak を指します。指していなければ同梱されず、前のビルドの `dist/assets/yoibi.pak` も消えます。

```powershell
$env:YOIBI_EXTRA_PAK = 'G:\AssetBank\Export\yoibi\yoibi.pak'
./tools/build-web.ps1                     # dist/assets/yoibi.pak に複製
node tools/package-pages.mjs ./artifacts/pages-02   # Pages の出力にも assets/yoibi.pak を入れる
./tools/package.ps1 -Version 0.3.1 -OutputDirectory ./releases/0.3.1   # Windows 版は assets/yoibi.pak、WebGPU 版は dist/assets/yoibi.pak
Remove-Item Env:YOIBI_EXTRA_PAK
```

Windows 版は起動時に `YOIBI_EXTRA_PAK`、実行ファイルの横の `assets/yoibi.pak`、起動フォルダーの `assets/yoibi.pak` の順に探します。開発中は環境変数を指したまま `cargo run --release` で試せます。ブラウザー版は、pak を同梱したビルドだけがページに `<meta name="yoibi-extra">` を書き込み、それがあるときだけ `assets/yoibi.pak` を取得します（船は起動時、音は音を開くとき）（pak 無しのビルドは取得しようとせず、404 も出しません）。取得に失敗しても何もしません。読み込めると、ゲーム内の音の状態表示に「追加音 N」が出て、コンソールに `Extra ships: N models from yoibi.pak` と書き出します。

pak の形式は [crates/pak](../crates/pak/src/lib.rs) にあります。名前つきの項目を並べた入れ物で、ヘッダー以外を鍵ストリームの XOR で覆っています（暗号ではなく、中のファイルがそのまま見えないようにするだけです）。今は `sfx/<組>-<01..08>.ogg`、`bed/<名前>.ogg`、`ship/<船>.mesh`、`crew/<組>.mesh`、`prop/<小物>-<1..8>-<0..2>.mesh`、`sky/panorama.png`、`fx/sprites.png` を読み、それ以外の項目は無視します。録音と合成音の音量の差は、pak を指して `cargo test --release --lib levels_with_the_pak -- --ignored --nocapture` で確かめられます。

### 船と乗組員のモデル（ship/*.mesh、crew/*.mesh）

`ship/flagship.mesh` が旗艦、`ship/friend-1..3.mesh` と `ship/enemy-0..3.mesh` が味方と敵の各 LOD です。`friend-0` は旗艦のモデルを使います。項目が無い船、または検証で拒んだ船は手続き生成の船のままです。読み込みは [src/world/hulls.rs](../src/world/hulls.rs) にあります。

形式はリトルエンディアンで、132 バイトの見出しのあとにゲームの頂点（32 バイト）と u32 の索引が続きます。

| 位置 | 内容 |
| --- | --- |
| 0 | `YOIBIMSH` |
| 8 | 版（2） |
| 12, 16 | 頂点数、索引数 |
| 20 | 範囲（最小 xyz、最大 xyz） |
| 44 | 船尾の灯 4 つの中心（xyz×4） |
| 92 | 舵輪の位置と乗員の縮尺（xyz, s） |
| 108 | 吹き流しの付け根（xyz） |
| 120 | 舷側カメラの位置（xyz） |

値が NaN の欄は「無し」で、手続き生成の船の値を使います。船首は −Z です。三角形の上限は LOD 0〜3 で 64000 / 12000 / 2000 / 500 で、超えるもの、材質番号が範囲外のもの、索引が頂点を越えるもの、数値が有限でないものは拒みます。帆（材質 5）の頂点は `attr.z` に縮帆したときの高さを持ちます。帆の頂点色は色ではなく柄で、赤が柄の番号（1 紋入りの赤、2 赤、3 赤で縁取った白、4〜6 は同じ柄の敵の配色）、緑が帆の幅÷高さ×50 です。シェーダーが帆の uv に手続き生成の帆と同じ縁取りと紋を描くので、pak の有無で味方と敵の色の意味は変わりません。

`crew/company.mesh` は旗艦の舵を囲む四人、`crew/watch.mesh` と `crew/enemy-watch.mesh` は味方と敵の遠景の四人です。頂点は手続き生成の乗組員と同じ座標と骨の番号（normal.w の 1〜28。1 + 席×7 に体・頭・左右の腕・左右の脚を足したもの）を持ち、ゲームの既存の骨の動きでそのまま動きます。舵輪と、砲手の火縄・灯持ちのランタン・舵取りの腰の灯はゲームが足します。三角形の上限は 16000 と 2000 で、骨の番号は乗組員の項目にだけ許します。艦隊の展示は各モデルの実際の三角形数から隻数を決めるため、モデルが重くても三角形の予算（190 万）を超えません。

### 島の小物（prop/*.mesh）

`prop/<小物>-<種類>-<LOD>.mesh` は島に置く木・岩・樽・木箱・起重機・小舟で、小物は `palm`（椰子）、`broad`（広葉樹）、`bush`（茂み）、`rock`、`barrel`、`crate`、`crane`、`skiff`、種類は 1〜8、LOD は島の LOD 0〜2 です。形式は船と同じ `YOIBIMSH` で、原点は足もとの中心、上が +Y です。島を作るとき、手続き生成の小物を置いていた場所に、その場所から決まる種類を同じ高さ・広がり・長さに縮めて置きます（[crates/atelier/src/coast/stock.rs](../crates/atelier/src/coast/stock.rs)）。地形・海岸線・当たり判定・港と灯の位置は変わりません。色は島の塗りに寄せて焼き直し、葉（材質 9）だけが風に揺れます。

一体の三角形の上限は LOD 0〜2 で、木 900 / 220 / 48、茂み 260 / 80 / 24、岩 240 / 60 / 16、樽と木箱 160 / 40 / 12、起重機と小舟 1400 / 300 / 60 です。葉の材質を木と茂み以外に使うもの、一つの三角形の頂点で材質が混ざるものも拒みます。小物を置いた島は、手続き生成の島の予算（島 0 が 48000 / 8000 / 1000、ほかが 28000 / 6000 / 800）の 8% 増しまでに収まるときだけ使い、超えればその島のその LOD は手続き生成のままです。手続き生成のままのものは、地形と浜、灯台、漂灯の天球儀、鳥居・家・塔・石灯籠・灯籠柱、松と紅葉、草、桟橋、柱状節理と目印の地形です。

### 空と効果の絵（sky/panorama.png、fx/sprites.png）

`sky/panorama.png` は 2048×2048 の RGB か RGBA の PNG で、上から夕暮れ・夜・夜明け・嵐の 4 枚（各 2048×512、方位 360°×仰角 0〜90°、上が天頂）を縦に並べたものです。どれも太陽（夜は地平線の明るみ）の方位を横の真ん中に置きます。ゲームは太陽の方位に合わせて貼り、夜・朝・嵐の値で 4 枚を混ぜ、手続き生成の水平線の明るさに合わせます。地平線の近くは手続き生成の空のまま残して霧と海につなぎ、太陽・月・星は絵の上に描きます。水平線の色味だけ、絵の地平の帯の平均色へ寄せます。

`fx/sprites.png` は 2048×1024 の RGBA の PNG で、256 px 四方の升目が 8 列 × 4 行並びます。行は上から煙・水しぶき・爆炎・閃光で、左から右へ時間が進みます。発砲・被弾・撃沈・着水のたびに、手続き生成の火の粉と煙に加えて、この絵の粒を数個出します。

どちらも大きさが違う絵、読めない絵は拒み、手続き生成の空と粒のままです（[src/world/plates.rs](../src/world/plates.rs)）。pak が無いとき、シェーダーには 1×1 の透明な絵を結びます。

手元の pak がすべての船を予算内で持つか、すべての島に小物を置けるかは、pak を指して `cargo test --lib private_pak -- --ignored` で確かめられます。スクリーンショットは `yoibi --scene orbit,battle --capture shots/{scene}.png` で撮り、`--procedural` を付けると pak を使わずに撮れます。`--friends N` で味方を N 隻並べます。

## GitHub Pages

[公開版](https://gazelle221b.github.io/yoibi/) では配布用の `dist` から素材と Wasm を取り出し、ブラウザーのコードを Pages 用にビルドします。[組み立て、検証、更新の手順](pages.md#公開ファイルの作り方) を参照してください。

## テスト

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --release --locked
npm.cmd test
node --test lab/webrtc/*.test.mjs lab/webrtc/harbour/*.test.mjs lab/audio/*.test.mjs
node tools/notices.mjs --check
```

実際の Chrome を使うテストは Web 版をビルドした後で個別に実行できます。各スクリプトが一時的なループバックサーバーとテスト用のブラウザーを起動して終了します。Chrome のインストール先を指定する場合は `YOIBI_CHROME` を使えます。

```powershell
$env:YOIBI_STOCK_RTC = '1'
node tools/smoke-input.mjs
node tools/smoke-web.mjs
node tools/smoke-invite.mjs
node tools/smoke-recovery.mjs
node tools/smoke-escort.mjs
$env:YOIBI_TRIPS = '3'
node tools/smoke-crew.mjs
node tools/measure-web.mjs
```

[公開版を一晩通して遊ぶ試験](performance.md#公開版で一灯から二十灯まで)、[4K の描画試験](performance.md#公開版の高解像度描画)、[音声の供給を測る試験](../lab/audio/README.md)、[海図ごとの操船試験](performance.md#手続き生成した海図を最後まで走る) にそれぞれの実行手順を載せています。

船を増やす試験は、[同じ画面での僚船](../lab/webrtc/harbour/README.md)、[WebRTC の位置同期](../lab/webrtc/README.md)、[署名付きの霧笛](../lab/webrtc/voyage/README.md)、[仮想オーバーレイ](../lab/overlay) に分けています。描画や音声の性能を測るときは一度に一つずつ実行してください。

## ゲームのカメラで撮る

次はデスクトップ版ビルド後の例です。実行ファイルの場所は Cargo の出力先に合わせてください。既存ファイルを上書きしないように映像ごとに新しい名前を使います。

```powershell
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$exe = Join-Path $target 'release/yoibi.exe'
New-Item -ItemType Directory -Force -Path artifacts | Out-Null
& $exe --capture 'artifacts/{scene}.png' --scene title,tavern,chart,prize,fleet --width 1920 --height 1080 --hud
& $exe --film artifacts/deck.mp4 --scene book --width 1920 --height 1080 --fps 60 --frames 240 --arc -1.07 --zoom-to 1.05
```

`--film` はフレームを GPU から読み出し、FFmpeg の libx264 へ渡します。デスクトップ、マイク、システム音声には触れません。録画中の処理速度には読み戻しや動画の圧縮時間も含まれます。

### 主題歌の紹介映像

FFmpeg と ffprobe を PATH に置きます。音声は Rust のサウンドエンジンが 48 kHz で合成します。完成映像は 52 秒、3,120 フレームの編集です。航海時計、カメラ、天候、積荷などの場面を指定し、演習に実際の操舵と砲撃の入力を与えています。万灯は F4 のローカル展示です。日本語と英語の字幕は [歌本](../src/songs.rs) と同じ歌詞と時刻を使います。

```powershell
cargo run --locked --release -p sound --example overture -- artifacts/overture.wav
node tools/trailer.mjs artifacts/storyboard $exe artifacts/overture.wav --proof
node tools/trailer.mjs artifacts/reel $exe artifacts/overture.wav
```

完成品は `artifacts/reel/yoibi.mp4` です。無音の各カットと字幕原稿も同じ出力先に残ります。

## 配布用のパス置換

公開用ビルドでは、ソースの絶対パスと、Rust のツールチェーンや Cargo キャッシュをまとめた作業ディレクトリの絶対パスを `rustc` の `--remap-path-prefix` でそれぞれ `/source`、`/sdk` に置換しました。Windows 版では `RUSTFLAGS` に指定し、WebGPU 版では [ビルドスクリプト](../tools/build-web.ps1) と同じ SIMD・共有メモリ用のフラグの前に追加しています。通常の開発用ビルドは各自のパスを使います。

v0.1.0 の検証では、Git の登録ファイルだけを別フォルダーに展開し、依存パッケージのキャッシュを使ってビルドし直しました。パス置換を適用すると WebGPU 版は 45 ファイルすべてのハッシュが一致しました。Windows 実行ファイルの差は四つの時刻フィールドと CodeView の識別子だけでした。配布版の Windows 実行ファイルにはコード署名がありません。

## 配布する

両方をビルドした後に実行します。WebGPU の ZIP には一時中継と必要な ws パッケージを含めています。配布先での npm install は不要です。

```powershell
./tools/package.ps1 -Version 0.3.0 -OutputDirectory ./releases/0.3.0 -Soundtrack
Expand-Archive ./releases/0.3.0/yoibi-0.3.0-webgpu.zip -DestinationPath ./artifacts/check-web
node tools/package/verify-web.mjs ./artifacts/check-web
```

`-Soundtrack` を付けると、歌本の 15 曲、原語と翻訳の LRC、プレイリストを別の ZIP にまとめます。FFmpeg を使って曲名などの情報を加え、復号した全サンプルがゲームの音源に一致するか確認します。`-TrailerPath artifacts/reel/yoibi.mp4` を付けると映像も出力先にコピーします。各配布物のバイト数と SHA-256 が JSON に出力されます。バージョンごとに新しい出力先を選んでください。ソフトウェアの出典、ライセンスと生成素材の情報は [制作クレジット](credits.md) にあります。
