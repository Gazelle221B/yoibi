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
