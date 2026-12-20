"""Bake the two UI typefaces to a single MSDF atlas and compact glyph metrics."""
import json, pathlib, re, subprocess, struct, sys
root = pathlib.Path(__file__).resolve().parents[1]
fonts = pathlib.Path(sys.argv[1])
destination = root / "assets"
exe = next(fonts.rglob("msdf-atlas-gen.exe"))
# Only glyphs that can actually be shown, including the test scene vocabulary.
text = "".join(p.read_text(encoding='utf-8') for path in [root/"src",root/"crates"/"chart"/"src"] for p in path.rglob("*.rs"))
text += "宵火航路舵左右舷砲灯守修理追手星船帆島港出帰艦隊航海図陽暮夜風針北南東西方位受信嵐域光量所持初回帆走危険時刻航速船体操作時間秒中級天気取込投錨敵接近目標変更閃装填加速減音表示交正常波高機能始設定撮影復旧線動揺微調総得点難破勝利補助座席自変再開先見失静止計測体験索敵反撃明滅区域伝送点灯済新着呼出聴盤機器接続者距離照準広追跡相乗仲間残数全半巡警戒航行積荷航跡運転一人海霧笛通信分割幕実録音響由画質低中高最高水平回転抑制有無海面解像度水深日誌強弱重力舵輪画面報酬船団復帰展示表示乗船協力同期持上限旗艦稼働開始終了待機再挑戦成功なめらかさ後方漂流回収射程近づいて一覧漂着出航風向手動案内入力保存失敗招待周囲位置装備解除切替長押回避攻撃照明開閉戻進続守設定荷物声体力滅追灯台視点砲弾灯路合図余韻信号協力同乗時集計値計算負描画性能本波検証自動カメラ音楽立体背景弾丸荷容量損傷補給経過権限夕凪帆外縁自船読込艦隊造形回転拡大縮小距離倍率計器任務目印反射落水没味方加護生還間隔編成背後風上風下攻略浮遊霧境界連結救援必要個数距離現在設定解除航海記録署名保管精密簡易明暗替本密集波形潮満ち引き見張制御衝突接触座礁修繕定点測定最高速周辺取得響再生数速度遠近景毎秒始動静止判断新規保存誰切種子経路消灯船開死亡再起動進行世界線基準押調節発射海辺内帰還終帆風曳綱縦横沈黙損壊炎憩甲板画展示走危険位置観察熟練浅瀬被弾満載整備砲術通信探知航行音響"
# Network notices are also painted on the canvas outside the harbour.
text += "".join(p.read_text(encoding='utf-8') for p in (root/"web").rglob("*.js") if 'pkg' not in p.parts)
jp = {ord(c) for c in text if 0x3000 < ord(c) <= 0x9fff or 0xff01 <= ord(c) <= 0xff5e}
jp.update(range(0x3041,0x3094));jp.update(range(0x30a1,0x30f7))
jp.update(map(ord,"。、「」・ー〜！：（）×±° →←▼▲…—·"))
jp.discard(32)
def points(s):
    return ','.join(map(str,sorted(s)))
# Cinzel small caps for bearings; Japanese uses a true Mincho cut.
subprocess.run([str(exe),"-varfont",str(fonts/"Cinzel.ttf")+"?wght=610","-chars","[32,126]","-fontname","West","-and",
"-varfont",str(fonts/"NotoSerifJP.ttf")+"?wght=660","-chars",points(jp),"-fontname","East","-type","msdf","-format","png","-size","44","-pxrange","5","-outerpxpadding","1","-square4","-yorigin","bottom","-imageout",str(destination/"compass.png"),"-json",str(fonts/"compass.json"),"-threads","8"],check=True)
d=json.loads((fonts/"compass.json").read_text())
a=d["atlas"]
glyphs={}
for v in d["variants"]:
    for g in v["glyphs"]:
        geom=g.get("planeBounds",{})
        area=g.get("atlasBounds",{})
        rect=[geom.get(n,0.0) for n in ["left","top","right","bottom"]]
        uv=[area.get("left",0.)/a['width'],1.-area.get("top",0.)/a['height'],area.get("right",0.)/a['width'],1.-area.get("bottom",0.)/a['height']]
        glyphs[g['unicode']]=struct.pack("<I9f",g['unicode'],g['advance'],*rect,*uv)
(destination/"compass.bin").write_bytes(b"".join(glyphs[k] for k in sorted(glyphs)))
missing=set(range(32,127)).union(jp).difference(glyphs)
print("glyphs",len(glyphs),a,"missing","".join(chr(m) for m in missing))
