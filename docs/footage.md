# 宵火航路の映像

[ブラウザーで遊ぶ](https://gazelle221b.github.io/yoibi/)　·　[一灯から二十灯まで（86 秒）](https://www.youtube.com/watch?v=np0Lt7fx1gI)　·　[万灯の船団（43 秒）](https://www.youtube.com/watch?v=bmXVcXWTKV0)　·　[イメージ映像・CM（33 秒）](https://www.youtube.com/watch?v=jo_Gn26tBQA)

実機映像の 2 本は、[GitHub Pages で公開した版](https://github.com/Gazelle221B/yoibi/tree/2b233c5) を Chrome で動かし、ゲーム画面とゲームのステレオ音声を一緒に収録しました。v0.3.0 で作り直した ACE Music の歌と Fish Audio の船員の声が入っています。MP4 の字幕は日本語と英語を切り替えられます。字幕を選べないプレーヤーでは下の SRT も使えます。

## 一灯から二十灯まで

一晩を六つの場面にまとめました。海図 2026 で **N → 僚船を呼ぶ** を選び、霧笛に **H** で応じて出港。隣を走るのは同じ端末で動く 3 隻で、それぞれの船長が MistLib と WebRTC で署名付きの合図を交わします。自船の乗員は船長一人です。

| 映像の位置 | 場面 |
| --- | --- |
| 0:00 | 夕暮れの港で霧笛を交わす。「帆を上げろ！」 |
| 0:10.8 | 漂灯を拾い、迫る船に斉射して沈める |
| 0:19.6 | 最初の一灯を届け、「ただいま　みなとの灯」が流れる |
| 0:25.0 | 六灯で解放される「五更かぞえ唄」。船員の掛け合いから戦闘で歌が途切れるまでを続けて収録 |
| 0:55.0 | 二十灯目を港へ。「夜が明けるぞ」の声と主題歌「宵火航路」 |
| 1:13.6 | 夜明けの海と器楽曲「暁の引き潮」 |

[航海の計測記録](performance.md#公開版で一灯から二十灯まで)　·　[日本語字幕](media/yoibi-pages-voyage.ja.srt)　·　[English subtitles](media/yoibi-pages-voyage.en.srt)

## 万灯の船団

**F4** を繰り返して 10 万隻に切り替え、**H** で灯の波紋を送っています。海を見下ろす視点から帆の間を抜け、灯台を回り、空から紋を見下ろすまでが一続きです。途中で **F3** を押して描画の計器を開きました。曲は「三の釘」で、終わりの約 4 秒は海の音と霧笛です。

10 万隻は端末内で生成して動かす船の数です。全船の灯を扱い、近くの船を選んで船体を描きます。通信する船長の数は [ブラウザー同士の通信試験](../lab/webrtc/README.md) で別に測っています。

[4K の描画試験](performance.md#公開版の高解像度描画)　·　[日本語字幕](media/yoibi-pages-armada.ja.srt)　·　[English subtitles](media/yoibi-pages-armada.en.srt)

## イメージ映像（CM）

ゲーム画面ではない、AI 生成のイメージ映像です。画面の左上に「イメージ映像（AI 生成）」と表示しています。港の夕暮れ、漂う灯、追手、酒場、夜明けの灯台の 5 カットを MiniMax H3 で生成し、ACE Music で生成した CM ソングと Fish Audio のナレーションを重ねました。H3 が映像と一緒に生成した音声は使っていません。

## 収録と音楽

- 実機映像: Chrome 159.0.8154.112、WebGPU、4 ワーカー、1920 × 1080。キャンバスの映像とゲーム内音声を記録し、実時間のまま 30 fps で書き出しました。画面の章題、展示の区別、クレジット、カットの前後のフェードと切替字幕は編集で加えました。曲や声を後から重ねる処理はしていません。
- 音楽はすべて [ACE Music](https://acemusic.ai) で AI 生成しました。船員の声は Fish Audio Drama 3 で制作しました。Built with Fish Audio. [制作クレジット](credits.md)　·　[全 15 曲と同期歌詞](https://github.com/Gazelle221B/yoibi/releases/download/v0.3.0/yoibi-0.3.0-soundtrack.zip)
- CM: 映像は MiniMax H3、CM ソングは ACE Music、ナレーションは Fish Audio で AI 生成しました。

## 配布ファイル

[リリース v0.3.0](https://github.com/Gazelle221B/yoibi/releases/tag/v0.3.0) に 3 本を添付しました。映像は H.264、音声は AAC ステレオ 48 kHz です。v0.2.0 の旧音声の映像は [v0.2.0 のリリース](https://github.com/Gazelle221B/yoibi/releases/tag/v0.2.0) に残しています。

| MP4 | バイト | SHA-256 |
| --- | ---: | --- |
| [yoibi-pages-voyage.mp4](https://github.com/Gazelle221B/yoibi/releases/download/v0.3.0/yoibi-pages-voyage.mp4) | 123,525,291 | `1ccc0d9ac6d8e784a1e29f72de0060db7b4b3732a907285d1e119b78e7007850` |
| [yoibi-pages-armada.mp4](https://github.com/Gazelle221B/yoibi/releases/download/v0.3.0/yoibi-pages-armada.mp4) | 55,220,678 | `d7e6915f944da934b8209b7173986c9099d33b2e0df97a55034f16e570f9c489` |
| [yoibi-cm.mp4](https://github.com/Gazelle221B/yoibi/releases/download/v0.3.0/yoibi-cm.mp4) | 55,555,531 | `99934909b74220f0686cfaea6f70215cc8fa46ddea3bf5cd24336e4aad88a8d3` |

[初版の紹介映像（52 秒）](https://github.com/Gazelle221B/yoibi/releases/download/v0.1.0/yoibi.mp4) では、Windows 版のレンダラーでカメラと航海時刻を指定しています。
