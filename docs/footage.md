# 宵火航路の実機映像

[ブラウザーで遊ぶ](https://gazelle221b.github.io/yoibi/)　·　[一灯から二十灯まで（86 秒）](https://github.com/Gazelle221B/yoibi/releases/download/v0.2.0/yoibi-pages-voyage.mp4)　·　[万灯の船団（43 秒）](https://github.com/Gazelle221B/yoibi/releases/download/v0.2.0/yoibi-pages-armada.mp4)

どちらも [GitHub Pages で公開した版](https://github.com/Gazelle221B/yoibi/tree/b1e286cb06b9413fd7d0d405b470fa87858aedaf) を Chrome で動かし、ゲーム画面とゲームのステレオ音声を一緒に収録しました。MP4 の字幕は日本語と英語を切り替えられます。字幕を選べないプレーヤーでは下の SRT も使えます。

## 一灯から二十灯まで

一晩を六つの場面にまとめました。海図 2026 で **N → 僚船を呼ぶ** を選び、霧笛に **H** で応じて出港。隣を走るのは同じ端末で動く 3 隻で、それぞれの船長が MistLib と WebRTC で署名付きの合図を交わします。自船の乗員は船長一人です。

| 映像の位置 | 場面 |
| --- | --- |
| 0:00 | 夕暮れの港で霧笛を交わす |
| 0:10.8 | 漂灯を拾い、迫る船に斉射する |
| 0:19.4 | 最初の一灯を届け、3 隻分の船団点を受け取る |
| 0:25.2 | 六灯で解放される「五更かぞえ唄」。船員の掛け合いから戦闘で歌が途切れるまでを続けて収録 |
| 0:55.8 | 二十灯目を港へ。船員の声と主題歌「宵火航路」が響く |
| 1:13.8 | 夜明けの海と器楽曲「暁の引き潮」 |

[航海の計測記録](performance.md#公開版で一灯から二十灯まで)　·　[日本語字幕](media/yoibi-pages-voyage.ja.srt)　·　[English subtitles](media/yoibi-pages-voyage.en.srt)

## 万灯の船団

**F4** を繰り返して 10 万隻に切り替え、**H** で灯の波紋を送っています。海を見下ろす視点から帆の間を抜け、灯台を回り、空から紋を見下ろすまでが一続きです。途中で **F3** を押して描画の計器を開きました。

10 万隻は端末内で生成して動かす船の数です。全船の灯を扱い、近くの船を選んで船体を描きます。通信する船長の数は [ブラウザー同士の通信試験](../lab/webrtc/README.md) で別に測っています。

[4K の描画試験](performance.md#公開版の高解像度描画)　·　[日本語字幕](media/yoibi-pages-armada.ja.srt)　·　[English subtitles](media/yoibi-pages-armada.en.srt)

## 収録と音楽

- Chrome 159.0.8154.112、WebGPU、4 ワーカー、1920 × 1080。キャンバスの映像とゲーム内音声を記録し、実時間のまま 30 fps で書き出しました。画面の章題、展示の区別、クレジット、カットの前後のフェードと切替字幕は編集で加えました。曲や声を後から重ねる処理はしていません。
- 「五更かぞえ唄」「暁の引き潮」は [ACE Music](https://acemusic.ai) で AI 生成しました。「Haul Her High」「ただいま　みなとの灯」「宵火航路」と船団編の「三の釘」は MiniMax-Music3 で AI 生成しました。
- 航海編で撃沈と夜明けを知らせる声は Fish Audio Drama 3、ほかの船員の声は Ming で制作しました。Built with Fish Audio. [制作クレジット](credits.md)　·　[全 14 曲と同期歌詞](https://github.com/Gazelle221B/yoibi/releases/download/v0.2.0/yoibi-0.2.0-soundtrack.zip)

## 配布ファイル

[リリース v0.2.0](https://github.com/Gazelle221B/yoibi/releases/tag/v0.2.0) に、その後の Pages 版を撮った映像 2 本を追加しました。リリース時の ZIP とタグはそのままです。映像は H.264、音声は AAC ステレオ 48 kHz です。

| MP4 | バイト | SHA-256 |
| --- | ---: | --- |
| [yoibi-pages-voyage.mp4](https://github.com/Gazelle221B/yoibi/releases/download/v0.2.0/yoibi-pages-voyage.mp4) | 124,604,250 | `287b442845ab622fe71c958da9d301d6fea4b0783ec09555568ae3a2275e9de3` |
| [yoibi-pages-armada.mp4](https://github.com/Gazelle221B/yoibi/releases/download/v0.2.0/yoibi-pages-armada.mp4) | 57,436,600 | `762bc3e3e3cd6b5c76401990076c56dff51fb01d99be24ef94efa204eb652ff7` |

[初版の紹介映像（52 秒）](https://github.com/Gazelle221B/yoibi/releases/download/v0.1.0/yoibi.mp4) では、Windows 版のレンダラーでカメラと航海時刻を指定しています。
