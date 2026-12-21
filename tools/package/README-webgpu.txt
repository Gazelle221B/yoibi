宵火航路 / YOIBI — WebGPU

ブラウザーで今すぐ遊ぶ  https://gazelle221b.github.io/yoibi/
酒場 T → 全曲試聴 F10 → 1 → ↑ で新曲「Walk Her Round」、もう一度 ↑ で「暁の引き潮」、さらに ↑ で「五更かぞえ唄」。
Enter で演奏、Space で杯拍子。
乗船と船団の招待は、全員が v0.3.0 にそろえてから作り直してください。

ZIPをすべて展開し、Node.js 22以降が使える状態で start-web.cmd を開きます。
Windows以外、またはターミナルからは、このフォルダーで次を実行します。

  node tools/harbour.mjs

表示された http://127.0.0.1:7319 をWebGPU対応のChromeまたはEdgeで開きます。
ポートが使用中なら node tools/harbour.mjs 7320 のように別の番号を指定します。
サーバーは Ctrl+C で終了します。起動後の追加ダウンロードや npm install は不要です。
index.html の直接オープンでは動作しません。

このローカルサーバーはWasmの並列処理に必要なCOOP/COEPヘッダーと、
同じPC内のブラウザー間の接続用WebSocketを提供します。
同じPCで乗船を試すには、start-web.cmd で起動し、N → この船に仲間を招く
→ 乗船の招待をコピー。船長の画面を開いたまま、別のウィンドウでリンクを開きます。
別のPCからの参加には共通の配信元と、信頼できる wss 中継が必要です。
インターネット越しの通信は未計測です。
ブラウザーの保存データはオリジンに属するため、同じホスト名とポートを使ってください。
初めてなら N で埠頭を開き「僚船を呼ぶ」を選び、霧笛に H で応えてください。
このPCだけで独立した自動操船の3隻と合唱し、帰港時に船団点を受け取れます。
G は自動操舵、T は酒場、F1 は操作案内、F3 は性能、F4 は模擬船団です。
通信先、航海の記録、遊び方は docs/ にあります。

Extract the whole ZIP. With Node.js 22 or later available, run start-web.cmd
on Windows, or run "node tools/harbour.mjs" from this folder on other systems.
Open the displayed localhost URL in a WebGPU capable Chrome or Edge browser.
An optional port can be passed as "node tools/harbour.mjs 7320". Stop with Ctrl+C.
No npm install or additional downloads are needed to start the package.
Open the localhost URL through the server. Opening index.html directly cannot run the game.
The built-in relay is local to this computer. To test boarding, use N to invite a crew member,
copy the boarding link and open it in a second window. Leave the captain's window open.
Use a common host and a trusted wss relay for separate computers. WAN play has not been measured.
Use the same host and port to retain access to browser-local saved voyages.

AI music generated with ACE Music (https://acemusic.ai); all 15 songs.
Built with Fish Audio. All crew calls use Fish Audio Drama 3, with six roles
cloned from reference voices that Fish Audio Drama 3 itself generated.
The illustrations were generated with Ming-Image-0.2-Design.
Open the tavern with T and use F10 for the full 15-track preview.
Press 1 and then Up once for the capstan song, twice for the dawn instrumental, or three times for the counting song.
Press Enter to play and Space to clap.
Third-party notices and generated media credits are in docs/third-party.md,
docs/licenses/, docs/credits.md and dist/assets/licenses/. Keep these with the game.
