# 宵火航路　YOIBI

**[▶ ブラウザーで遊ぶ](https://gazelle221b.github.io/yoibi/)**　·　[実機で一灯から二十灯まで（86 秒）](https://github.com/Gazelle221B/yoibi/releases/download/v0.2.0/yoibi-pages-voyage.mp4)　·　[船長の手引き](docs/how-to-play.md)　·　[起動に困ったら](docs/pages.md#起動に困ったら)

![夕陽を背に、紅い帆で岬を抜ける](docs/media/yoibi.webp)

**一灯で帰るか。追手の灯まで奪うか。**

海に浮かぶ火を拾い、二十灯を港に届けると夜が明けます。船に積めるのは四灯まで。灯を積み増すほど報酬も増えますが、遠くの追手にも見つかります。近くの船の霧笛に応じ、同じ歌を歌えば、少し速く帰れます。

[Windows 版を入手](https://github.com/Gazelle221B/yoibi/releases/download/v0.2.0/yoibi-0.2.0-windows-x64.zip) · [WebGPU 版を入手](https://github.com/Gazelle221B/yoibi/releases/download/v0.2.0/yoibi-0.2.0-webgpu.zip) · [紹介映像と日英字幕（初版・52 秒）](https://github.com/Gazelle221B/yoibi/releases/download/v0.1.0/yoibi.mp4) · [サウンドトラックと歌詞](https://github.com/Gazelle221B/yoibi/releases/download/v0.2.0/yoibi-0.2.0-soundtrack.zip) · [配布物と SHA-256](https://github.com/Gazelle221B/yoibi/releases/tag/v0.2.0)

全 14 曲の音楽は MiniMax-Music3 と [ACE Music](https://acemusic.ai) で AI 生成しました。船員の掛け声は Ming と Fish Audio Drama 3、挿絵は Ming で制作しています。Built with Fish Audio. [制作クレジット](docs/credits.md)

## 遊ぶ

| 版 | 起動方法 | できること |
| --- | --- | --- |
| [ブラウザーで遊ぶ](https://gazelle221b.github.io/yoibi/) | WebGPU 対応の Chrome / Edge で開く。初回は自動で一度再読み込み | 単独航海、僚船 3 隻との合唱、砲戦演習、酒場、署名付きの航海台帳と技術展示。セーブはこのブラウザー内。人を招くには別途 wss 中継が必要 |
| Windows x64 | ZIP を書き込める場所に展開し、**start.cmd** を実行 | 単独航海、砲戦演習、酒場、展示航海、万灯の船団。セーブは実行ファイルの横の `voyage.save` |
| WebGPU（配布版） | ZIP を展開し、Node.js 22 以降で **start-web.cmd** または `node tools/harbour.mjs` を実行。[127.0.0.1 の埠頭](http://127.0.0.1:7319) を Chrome / Edge で開く | 同じ海に加えて、四人乗船、別船との合唱、僚船、署名付きの航海台帳と技術展示。保存先はブラウザー内 |

**最初の一灯**　W で帆を広げ、A / D で水色の光に向かいます。近づいたら S で減速し、E を長押し。M で海図を開いて灯台を選び、港に戻ると荷下ろしです。G で自動操舵もできます。

**最初の砲戦**　F6 で演習へ。右クリックで狙って Space で斉射。48 m まで寄せてとどめを刺すと、空いた荷室に追手の灯を移せます。R 長押しで修理、L で減光。沈めば海上の積荷を失います。

**最初の合唱**　[ブラウザー版](https://gazelle221b.github.io/yoibi/) で **N → 僚船を呼ぶ**。設定なしで 3 隻が来ます。霧笛が聞こえたら 6 秒以内に **H** で応答し、**B** で歌い始め、拍に合わせて **F**。**G** で自動操舵に任せ、3 隻とつながったまま灯を持ち帰れば、船団点が 150 点入ります。

**新曲を聴く**　**T** で酒場を開き、**F10 → 1** で曲目の先頭に移ります。そこから **↑** を 1 回で「暁の引き潮」、2 回で「五更かぞえ唄」を選び、**Enter** で演奏。歌い手に続いて **Space** で杯を鳴らしてみてください。

**音だけ試す**　[航海の掛け合い「五更かぞえ唄」](https://gazelle221b.github.io/yoibi/assets/songs/count.ogg) · [夜明けの器楽曲「暁の引き潮」](https://gazelle221b.github.io/yoibi/assets/songs/dawn.ogg) · [酒場歌「酒のかわりに星を」](https://gazelle221b.github.io/yoibi/assets/songs/embers.ogg) · [撃沈を知らせる声](https://gazelle221b.github.io/yoibi/assets/songs/sunk.ogg) · [二十灯を迎える声](https://gazelle221b.github.io/yoibi/assets/songs/morn.ogg) （Ogg Vorbis）

**同じ PC で乗船を試す**　`start-web.cmd` で起動し、**N → この船に仲間を招く → 乗船の招待をコピー**。船長の画面を開いたまま、同じ PC の別ウィンドウでリンクを開きます。別の PC から参加する場合は、共通の配信元と信頼できる wss 中継が必要です。インターネット越しの通信は未計測です。

| 砲戦と奪灯 | 酒場の歌本 |
| --- | --- |
| ![嵐の中で砲弾をかわす](docs/media/broadside.webp) | ![歌詞と手拍子の目印のある酒場](docs/media/songbook.webp) |

[船長の手引き](docs/how-to-play.md) · [通信先の設定](docs/connect.md) · [灯路と船団点](docs/fleet.md) · [航海台帳](docs/ledger.md)

## 技術展示を巡る

- **F2** で展示航海へ。**F3** でフレーム時間、描画量、通信の計器を重ねられます。
- **F4** で船団を増やし、**H** で光の波紋を送ります。最大 10 万隻の位置と灯を端末内で生成し、近くの船体に描画を割り当てます。[万灯の船団を実機で見る（43 秒）](https://github.com/Gazelle221B/yoibi/releases/download/v0.2.0/yoibi-pages-armada.mp4)
- **N → 技術展示** で、実際の近傍船、署名の確認状況、同じ歌を歌う船、船団点が分かります。僚船はこの PC で動く三つの独立した MistLib ノードです。霧笛、演奏中の曲番号と再生位置、帰港の確認が WebRTC で届きます。
- 同じ船に乗れるのは船長、左右の砲手、灯守の四人。付属の中継はこの PC 専用です。別端末からの参加には共通の配信元と通信先が必要です。

![灯台から見渡す夜の船団。端末内で生成した船と灯の展示](docs/media/fleet.webp)

| 計測対象 | 読み方 |
| --- | --- |
| [実際に僚船を呼ぶ](docs/performance.md#公開版で僚船を呼ぶ) | 公開 URL で自船と僚船 3 隻を接続。1366 × 768 で同行中のフレーム間隔 p95 は Chrome、Edge とも約 16.8 ms |
| [公開版で一灯から二十灯まで](docs/performance.md#公開版で一灯から二十灯まで) | Chrome と Edge で二十灯を届け、署名付きの記録を復元。Edge では新しい海図に移り、次の一灯も同じ台帳に追加 |
| [手続き生成した海図を最後まで走る](docs/performance.md#手続き生成した海図を最後まで走る) | 1,024 種類の海図を自動操舵で走行。通常、合唱時の推力、帰港ごとの状態復元の 3 条件で計 3,072 回、すべて二十灯に到達 |
| [公開版の 4K 描画](docs/performance.md#公開版の高解像度描画) | RTX 4070 Ti SUPER の 10 万隻展示は 48 秒間で平均 59.88 fps。船体を同時に描いたのは最大 6,258 隻 |
| [同じタブで僚船を増やす試験](lab/webrtc/harbour/README.md) | 署名、霧笛、合唱と描画を同時に計測。ローカルの試験版で船を増やし、公開版を 3 隻に据え置いた判断を掲載 |
| [MistLib と WebRTC](lab/webrtc) | 実際のブラウザー同士で位置の更新、署名付きの合図、接続経路を確認。単一 PC のループバック試験 |
| [空間オーバーレイ](lab/overlay) | MistLib の接続選択を用いた仮想計算。移動 10 万ノード、静止 100 万ノードの参加試験と参考論文 |

## つくる

Rust、wgpu と WGSL、hecs、Rapier 3D の安定版 SIMD、glam、rkyv を共用し、Web では WebGPU と wasm-bindgen-rayon を使います。船、乗員、島、波、天候、航路を手続き的に生成します。MistLib、MistSeed、MistSign、MistVault が乗船と航海記録を支えます。

[ビルドと撮影](docs/build.md) · [GitHub Pages 版](docs/pages.md) · [ゲームの設計](docs/brief.md) · [Mist の構成](docs/mist.md) · [美術](docs/art.md) · [音楽と制作クレジット](docs/credits.md) · [第三者ソフトウェア](docs/third-party.md)

各曲、掛け声、挿絵は Linux 上で本作用に制作しました。プレイ中に推論サービスへ接続する必要はありません。[実機映像 2 本と日英字幕](docs/footage.md) は GitHub Pages のゲーム画面と音声を収録しました。初版の紹介映像は同じゲームのレンダラーで、カメラと航海時刻を指定して撮影しています。
