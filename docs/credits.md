# 宵火航路の制作クレジット

## 航海と酒場の音楽

全 14 曲、計 704.68 秒。最初の 12 曲は [MiniMax-Music3](https://huggingface.co/MiniMaxAI/MiniMax-Music3)、最後の 2 曲は [ACE Music](https://acemusic.ai) の ACE Music v1 Flash で本作用に AI 生成しました。曲ごとにテイクを選び、歌い出し、船員の返し、休符に日英の字幕を合わせています。手拍子には器楽曲も含め、録音から取った拍の位置を使います。

| 曲名 | 種類 | 累計で届けた灯 | 長さ（秒） |
| --- | --- | ---: | ---: |
| Haul Her High | 巻き上げ唄 | 最初から | 39.88 |
| 夕陽をすくう網 | 舟歌 | 最初から | 47.15 |
| A Share of the Moon | 酒場歌 | 最初から | 51.35 |
| 宵火航路 | 主題歌 | 20 灯 | 51.18 |
| Three Gulls | 舟歌 | 2 灯 | 57.08 |
| 三の釘 | 船大工の唄 | 4 灯 | 50.45 |
| 酒のかわりに星を | 酒場歌 | 3 灯 | 44.53 |
| Roll the Glass | 酒場歌 | 8 灯 | 40.58 |
| 貝殻の子守唄 | 凪の唄 | 10 灯 | 53.95 |
| 鯨の笛 | 舟歌 | 13 灯 | 53.86 |
| ただいま　みなとの灯 | 帰港歌 | 1 灯 | 59.62 |
| Red Is the Rope | 嵐の舟歌 | 16 灯 | 50.29 |
| 五更かぞえ唄 | 数え唄 | 6 灯 | 54.74 |
| 暁の引き潮 | 器楽 | 最初から | 50.02 |

通常の酒場では、運んだ灯の数に応じて歌が増えます。展示用の試聴で全曲を聴けます。試聴だけで解禁状況は変わりません。

## 船員の声と海の音

**Built with Fish Audio**　[Fish Audio Drama 3](https://huggingface.co/fishaudio/drama-3) で、追手を沈めたとき、修理が済んだとき、船が満載になったとき、二十灯を届けたときの新しい掛け声を生成しました。新曲とこの 4 種の声は、Linux 上で Mistl を通して制作しました。声の参照音源は使っていません。

- 出航、斉射、荒天の警告など、ほかの 10 種の掛け声は [Ming-3.0-tts-0.5B](https://huggingface.co/inclusionAI/Ming-3.0-tts-0.5B) で生成しました。
- 波、帆、木部のきしみ、砲撃、霧笛はゲーム内の合成音です。船ごとの霧笛の音色を同じ計算から絵にする仕組みには [Spectrogram Audio Lab](https://github.com/Gazelle221B/spectrogram-audio-lab) の実験を応用しています。
- オフラインの編集と計測には FFmpeg を使いました。配布する音源は Ogg Vorbis です。音源の再生や船団での合唱に推論サーバーやマイクは使いません。

## 絵と映像

船体、艤装、乗員、島、灯台、漂灯、海と空はゲームのメッシュ生成処理とシェーダーによるものです。酒場と歌集の挿絵 3 点には [Ming-Image-0.2-Design](https://huggingface.co/inclusionAI/Ming-Image-0.2-Design) を使いました。歌集の海の映像はゲームの 3D レンダラーで撮影しました。Unity Asset Store の素材は含みません。

## 書体とソフトウェア

[Cinzel](https://github.com/google/fonts/tree/main/ofl/cinzel) と [Noto Serif JP](https://github.com/google/fonts/tree/main/ofl/notoserifjp) を使っています。UI 用にウェイトを固定し、ゲーム内の距離場アトラスと、埠頭用に名前を変更したサブセットを作成しました。SIL Open Font License の原文は配布物内の `assets/licenses` にあります。Web 版では `dist/assets/licenses` です。

生成作業は Linux 上で行いました。モデルの重みと推論プログラムは配布物に含みません。モデルごとの利用条件は [ACE Music v1 Flash のライセンス](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE)、[Fish Audio Drama 3 のライセンス](https://huggingface.co/fishaudio/drama-3/blob/main/LICENSE)、[MiniMax-Music3 Community License](https://huggingface.co/MiniMaxAI/MiniMax-Music3/blob/main/LICENSE)、[Ming TTS のライセンス](https://huggingface.co/inclusionAI/Ming-3.0-tts-0.5B/blob/main/LICENSE)、[Ming Image のモデルカード](https://huggingface.co/inclusionAI/Ming-Image-0.2-Design) を参照してください。

Rust、Mist エコシステム、ブラウザー関連のコードの出典とライセンスは [第三者ソフトウェア一覧](third-party.md) に記載しています。各ライブラリや書体の利用条件は、それぞれの著作物に適用されます。
