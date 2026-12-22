# 宵火航路の制作クレジット

## 航海と酒場の音楽

全 15 曲、計 738.09 秒。すべて [ACE Music](https://acemusic.ai) の ACE Music v1 Flash で本作用に AI 生成しました。曲ごとにテイクを選び、歌い出し、船員の返し、休符に日英の字幕を合わせています。手拍子には器楽曲も含め、録音から取った拍の位置を使います。60 秒の生成上限に収まらなかった「貝殻の子守唄」の最後のリフレインと「鯨の笛」の結びの繰り返しは省きました。

| 曲名 | 種類 | 累計で届けた灯 | 長さ（秒） |
| --- | --- | ---: | ---: |
| Haul Her High | 巻き上げ唄 | 最初から | 39.69 |
| 夕陽をすくう網 | 舟歌 | 最初から | 46.06 |
| A Share of the Moon | 酒場歌 | 最初から | 59.35 |
| 宵火航路 | 主題歌 | 20 灯 | 47.07 |
| Three Gulls | 舟歌 | 2 灯 | 48.36 |
| 三の釘 | 船大工の唄 | 4 灯 | 42.10 |
| 酒のかわりに星を | 酒場歌 | 3 灯 | 53.66 |
| Roll the Glass | 酒場歌 | 8 灯 | 51.77 |
| 貝殻の子守唄 | 凪の唄 | 10 灯 | 57.78 |
| 鯨の笛 | 舟歌 | 13 灯 | 51.25 |
| ただいま　みなとの灯 | 帰港歌 | 1 灯 | 46.04 |
| Red Is the Rope | 嵐の舟歌 | 16 灯 | 44.09 |
| 五更かぞえ唄 | 数え唄 | 6 灯 | 54.74 |
| 暁の引き潮 | 器楽 | 最初から | 50.02 |
| Walk Her Round | 錨巻き唄 | 5 灯 | 46.11 |

通常の酒場では、運んだ灯の数に応じて歌が増えます。展示用の試聴で全曲を聴けます。試聴だけで解禁状況は変わりません。

## 船員の声と海の音

**Built with Fish Audio**　14 種の掛け声はすべて [Fish Audio Drama 3](https://huggingface.co/fishaudio/drama-3) で生成しました。声は 6 役で、各役は Fish Audio Drama 3 自身が生成した参照音声から複製しています。実在の人物の声や外部の録音は使っていません。

- 船長：出航、一斉に撃て、また灯台へ帰ろう、夜明け
- 水夫長：帆を上げろ、嵐、沈めたぞ、満載
- 見張り：岩礁、敵が来る
- 船大工：船底に穴、穴は塞いだ
- 灯番の見習い：明かりをひとつ
- 酒場の女将：おかえり
- 波、帆、木部のきしみ、砲撃、霧笛はゲーム内の合成音です。`yoibi.pak` を同梱した配布物では、一部を次の節の録音素材に置き換えたり重ねたりします。船ごとの霧笛の音色を同じ計算から絵にする仕組みには [Spectrogram Audio Lab](https://github.com/Gazelle221B/spectrogram-audio-lab) の実験を応用しています。
- オフラインの編集と計測には FFmpeg を使いました。配布する音源は Ogg Vorbis です。音源の再生や船団での合唱に推論サーバーやマイクは使いません。

## 追加の効果音と環境音（yoibi.pak を同梱した配布物のみ）

`assets/yoibi.pak` を同梱した配布物では、次の Unity Asset Store の購入素材を加工（48 kHz の Ogg Vorbis への変換、切り詰め、音量の調整、ループ化、一部の重ね合わせ）して使っています。いずれも [Unity Asset Store EULA](https://unity.com/legal/as-terms) に基づき、本作の一部としてのみ使えます。元の形式でも加工後でも、素材ファイル単体としての再配布はできません。pak から取り出して再利用しないでください。pak を含まない配布物とソースリポジトリには、これらの素材は含まれません。

| 素材 | 提供者 | 使いどころ |
| --- | --- | --- |
| Light Naval Cannon Blast Sound Effects Pack | Stormwave Audio | 自船と敵の砲声 |
| Golden Age Of Sail - Sea & Pirates Sound Pack | Upperflow | 敵の砲声、着水、被弾、沈没、雷、船の鐘、木部のきしみ、カモメ、甲板で聞く海・風・雨 |
| Ambisonic Sounds - Sea Waves Loops Vol.2 | Master of Dreams | 島の近くの波、夜の岸、港のカモメ（ステレオ版） |
| MEDIEVAL TAVERN & INN SFX PACK | KCS-LLC | 酒場のざわめき、暖炉、ジョッキ・さいころ・硬貨・樽の音 |

pak があっても、帆、霧笛、灯の回収・帰港・修理・合図、画面操作の音は合成音のままです。曲の和音に合わせて鳴らすものと、合う録音が無いものです。砲声・被弾・沈没は録音に合成音を薄く重ね、船体をなでる水の音と舳先の波もゲーム内で合成します。

## 船と乗組員のモデル（yoibi.pak を同梱した配布物のみ）

`assets/yoibi.pak` を同梱した配布物では、旗艦、味方、敵の船体・帆・艤装と乗組員の体に [POLYGON - Pirate Pack](https://assetstore.unity.com/packages/3d/environments/historic/polygon-pirates-pack-92579)（Synty Studios）のモデルを加工（ゲームの頂点形式への変換、テクスチャーの色の焼き込み、縮尺と姿勢の調整、服の色の塗り替え、遠景用の簡略化、後檣の取り外し）して使っています。[Unity Asset Store EULA](https://unity.com/legal/as-terms) に基づき、本作の一部としてのみ使えます。素材ファイル単体としての再配布はできません。pak から取り出して再利用しないでください。pak を含まない配布物とソースリポジトリには含まれません。帆の配色と紋、舵輪、乗組員の持つ火縄とランタン、船尾の灯、吹き流しは pak があってもゲームのメッシュ生成処理とシェーダーによるものです。

## 島の小物、空、効果の絵（yoibi.pak を同梱した配布物のみ）

`assets/yoibi.pak` を同梱した配布物では、次の Unity Asset Store の購入素材も加工して使っています。条件は上の節と同じで、本作の一部としてのみ使え、素材ファイル単体としての再配布はできません。pak を含まない配布物とソースリポジトリには含まれません。

| 素材 | 提供者 | 使いどころと加工 |
| --- | --- | --- |
| POLYGON - Pirate Pack | Synty Studios | 島の椰子・広葉樹・茂み・岩・樽・木箱・起重機・小舟（ゲームの頂点形式への変換、テクスチャーの色の焼き込み、葉の色の塗り替え、簡略化） |
| Cartoon & Stylized HDRI sky Pack 01 | LineKotsi | 夕暮れ・夜明け・嵐の空（上半分の切り出し、縮小、方位の調整） |
| Fatty Skybox - Cirrus | Fatty War | 夜の空（同上） |
| 300 Effects | Soluna Software | 砲煙・爆炎・砲口の閃光（コマの抜き出しと縮小） |
| Water splashes sprite effects | bestgamekits | 着水のしぶき（コマの抜き出しと縮小。色はゲームで海に寄せます） |

## 絵と映像

島の地形、灯台、漂灯、家・鳥居・塔・松・桟橋などの港の建物、海、空の太陽・月・星と地平線、および pak を含まない配布物の船体、艤装、乗員、島の小物、空、効果の粒はゲームのメッシュ生成処理とシェーダーによるものです。酒場と歌集の挿絵 3 点には [Ming-Image-0.2-Design](https://huggingface.co/inclusionAI/Ming-Image-0.2-Design) を使いました。歌集の海の映像はゲームの 3D レンダラーで撮影しました。挿絵と映像には Unity Asset Store の素材を含みません。

## 書体とソフトウェア

[Cinzel](https://github.com/google/fonts/tree/main/ofl/cinzel) と [Noto Serif JP](https://github.com/google/fonts/tree/main/ofl/notoserifjp) を使っています。UI 用にウェイトを固定し、ゲーム内の距離場アトラスと、埠頭用に名前を変更したサブセットを作成しました。SIL Open Font License の原文は配布物内の `assets/licenses` にあります。Web 版では `dist/assets/licenses` です。

生成作業は Linux 上で行いました。モデルの重みと推論プログラムは配布物に含みません。モデルごとの利用条件は [ACE Music v1 Flash のライセンス](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE)、[Fish Audio Drama 3 のライセンス](https://huggingface.co/fishaudio/drama-3/blob/main/LICENSE)、[Ming Image のモデルカード](https://huggingface.co/inclusionAI/Ming-Image-0.2-Design) を参照してください。

Rust、Mist エコシステム、ブラウザー関連のコードの出典とライセンスは [第三者ソフトウェア一覧](third-party.md) に記載しています。各ライブラリや書体の利用条件は、それぞれの著作物に適用されます。
