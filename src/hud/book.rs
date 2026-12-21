use super::*;
use crate::play::Key;
fn link(u: &mut Ink, p: Vec2, width: f32, label: &str, key: Key, color: Color) {
    let hot = u.zone(
        p + vec2(width * 0.5, 0.),
        vec2(width + 6., 36.),
        Action::Key(key),
    );
    if hot {
        u.line(p + vec2(0., 15.), p + vec2(width, 15.), 1.5, FOAM);
    }
    u.left(p, 16., label, if hot { FOAM } else { color });
}
/// A single tint and a full-bleed painting leave the crew visible behind the page.
fn base(v: &Voyage, u: &mut Ink, n: u32) {
    let h = u.h;
    let w = u.w;
    let mid = u.center();
    u.rect(Vec2::ZERO, u.size(), fade(INK, 0.985));
    let edge = (w * 0.54).min(h * 1.09);
    if v.cover {
        u.painting(n, vec2(0., 0.), vec2(edge, h), 1.);
    }
    u.grad(
        Vec2::ZERO,
        vec2(edge * 0.85, h),
        fade(INK, 0.18),
        fade(INK, 0.09),
        true,
    );
    u.grad(
        vec2(edge * 0.67, 0.),
        vec2(edge * 0.33, h),
        fade(INK, 0.),
        INK,
        true,
    );
    u.grad(
        vec2(0., u.h),
        vec2(edge, -h * 0.52),
        INK,
        fade(INK, 0.),
        false,
    );
    u.grad(
        vec2(0., 0.),
        vec2(edge, h * 0.17),
        fade(INK, 0.58),
        fade(INK, 0.),
        false,
    );
    let size = vec2(u.w - 58., u.h - 58.);
    u.outline(vec2(29., 29.), size, 1., fade(GOLD, 0.4));
    for dx in [-1., 1.] {
        for dy in [-1., 1.] {
            let p = mid + size * 0.5 * vec2(dx, dy);
            u.line(p, p - Vec2::X * dx * 38., 1.7, GOLD);
            u.line(p, p - Vec2::Y * dy * 38., 1.7, GOLD);
            u.diamond(p, 4.5, 1.4, GOLD);
        }
    }
}
fn image_title(u: &mut Ink, kicker: &str, title: &str) {
    let p = vec2(74., u.h - 135.);
    u.letters(p - vec2(0., 51.), 14., kicker, GOLD, 3., 0.);
    u.letters(p, 39., title, WHITE, 4.5, 0.);
}
fn heading(u: &mut Ink, p: Vec2, kicker: &str, title: &str) {
    u.letters(p, 14.5, kicker, GOLD, 4.1, 0.);
    u.letters(p + vec2(0., 54.), 35., title, PAPER, 5., 0.);
}
fn item(u: &mut Ink, p: Vec2, width: f32, selected: bool) {
    band(u, p, width, selected, 36.);
}
/// The highlight of a row `tall` high, which stays inside the row.
fn band(u: &mut Ink, p: Vec2, width: f32, selected: bool, tall: f32) {
    if selected {
        let half = tall * 0.5;
        u.grad(
            p + vec2(-12., -half),
            vec2(width + 24., tall),
            fade(BRONZE, 0.28),
            fade(BRONZE, 0.02),
            true,
        );
        u.star(p - vec2(22., 0.), 7., 2.5, GOLD);
        u.line(
            p + vec2(-12., half),
            p + vec2(width + 4., half),
            1.,
            fade(GOLD, 0.52),
        );
    }
}
/// Height of a row in the songbook. Each row is exactly as tall as the zone that answers a click.
const SONG_ROW: f32 = 34.;
/// Where the first song row of the songbook is centered, below the top of its column.
const FIRST_SONG: f32 = 136.;
/// Where the controls under the songbook are centered, below the top of its column.
const SONG_CONTROLS: f32 = 621.;
const MINIMAX: &str = "Music generated with MiniMax-Music3";
const ACE: &str = "Music generated with ACE Music   acemusic.ai";
/// The four newest lookout calls.
const FISH: &str = "Built with Fish Audio";
/// The credit of the song whose name is shown: the right maker, never another.
fn credit(maker: &str) -> &'static str {
    if maker == "ACE Music" { ACE } else { MINIMAX }
}
pub(super) fn tavern(v: &Voyage, u: &mut Ink) {
    let f = &v.display;
    let id = v.selected as usize;
    let active = v.songs.id;
    let bar = f.ship.pos().distance(PORT) < PORT_RADIUS;
    let card = if v.songs.clock < 5.16 && active.is_some() {
        3
    } else if bar || matches!(id, 2 | 6 | 7) {
        0
    } else {
        2
    };
    base(v, u, card);
    let p = vec2(u.w * 0.56, u.h * 0.5 - 328.);
    let col = u.w - p.x - 87.;
    heading(
        u,
        p,
        "SONGS OF THE INNER SEA",
        if bar {
            "酒場　宵火亭"
        } else {
            "船室の歌本"
        },
    );
    // The browser uses a keyboard-accessible credit link in the same position.
    if !cfg!(target_arch = "wasm32") {
        u.letters(
            vec2(74., 71.),
            15.,
            credit(v.book_maker()),
            fade(PAPER, 0.88),
            0.8,
            0.,
        );
        u.letters(vec2(74., 95.), 13., FISH, fade(PAPER, 0.86), 0.6, 0.);
    }
    let available = (0..LIST.len() as u8).filter(|&i| v.song_open(i)).count();
    let count = if v.sample {
        "全曲試聴".to_owned()
    } else {
        format!("歌札　{} / {}", available, LIST.len())
    };
    u.right(p + vec2(col, 57.), 16., &count, FOAM);
    u.line(
        p + vec2(0., 104.),
        p + vec2(col, 104.),
        1.,
        fade(GOLD, 0.57),
    );
    for (i, meta) in LIST.iter().enumerate() {
        let ip = p + vec2(0., FIRST_SONG + i as f32 * SONG_ROW);
        let ready = v.song_open(i as u8);
        let live = active == Some(i as u8);
        let ink = if live {
            FOAM
        } else if i == id {
            WHITE
        } else if ready {
            PAPER
        } else {
            fade(GREY, 0.69)
        };
        let hover = u.zone(
            ip + vec2(col * 0.5, 0.),
            vec2(col + 28., SONG_ROW),
            Action::Song(i as u8),
        );
        band(u, ip, col, id == i || hover, SONG_ROW);
        if live {
            for j in 0..4 {
                let x = ip.x + 3. + j as f32 * 5.;
                let height = 7. + 5. * (v.songs.clock * 9. + j as f32).cos();
                u.line(vec2(x, ip.y + 6.), vec2(x, ip.y + 4. - height), 2.8, FOAM);
            }
        } else {
            u.left(ip, 15., &format!("{:02}", i + 1), ink);
        }
        u.left(ip + vec2(43., 0.), 18., meta.name, ink);
        let info = if ready {
            meta.category.to_string()
        } else {
            format!("あと {} 灯", meta.unlock - v.collected)
        };
        u.right(ip + vec2(col - 6., 0.), 14.5, &info, ink);
    }
    u.left(p + vec2(0., SONG_CONTROLS), 15.5, "上下　選曲", PAPER);
    link(
        u,
        p + vec2(col * 0.36, SONG_CONTROLS),
        col * 0.37,
        "Enter　歌う",
        Key::Enter,
        PAPER,
    );
    link(
        u,
        p + vec2(col * 0.76, SONG_CONTROLS),
        col * 0.24,
        "B　休む",
        Key::KeyB,
        PAPER,
    );
    link(
        u,
        p + vec2(0., 660.),
        col * 0.34,
        "Space　杯拍子",
        Key::Space,
        GOLD,
    );
    link(
        u,
        p + vec2(col * 0.36, 660.),
        col * 0.37,
        "F10　全曲試聴",
        Key::F10,
        if v.sample { FOAM } else { GOLD },
    );
    link(
        u,
        p + vec2(col * 0.76, 660.),
        col * 0.24,
        "T　戻る",
        Key::KeyT,
        GOLD,
    );
    if let Some(current) = active {
        let i = current as usize;
        let meta = &LIST[i];
        let clock = v.songs.clock;
        let width = u.w * 0.40;
        let c = vec2(76., u.h - 294.);
        u.letters(c, 14., meta.category, GOLD, 3.4, 0.);
        u.letters(c + vec2(0., 48.), 31., meta.name, WHITE, 1.8, 0.);
        let (a, b) = songs::line(i, clock);
        if v.prefs.subtitles {
            u.left(c + vec2(0., 103.), 18.5, a, PAPER);
            u.left(c + vec2(0., 135.), 15., b, GREY);
        }
        let line = c + vec2(0., 187.);
        u.line(line, line + vec2(width, 0.), 1., fade(PAPER, 0.49));
        let pos = line + vec2(width * (clock / songs::LENGTH[i]).clamp(0., 1.), 0.);
        u.line(line, pos, 2.7, GOLD);
        u.diamond(pos, 4.8, 1.8, WHITE);
        let mid = line + vec2(width * 0.5, 0.);
        u.zone(
            mid - vec2(0., 54.),
            vec2(width, 196.),
            Action::Key(Key::Space),
        );
        let unit = songs::pulse(i, clock).0;
        for j in -5..=5 {
            let offset = (j as f32 - unit.rem_euclid(1.)) * 0.1;
            let at = mid + Vec2::X * offset * width;
            if offset.abs() < 0.5 {
                let a = 1. - 2. * offset.abs();
                u.line(at - Vec2::Y * 9., at + Vec2::Y * 9., 2., fade(WHITE, a));
            }
        }
        u.diamond(
            mid,
            11. + v.songs.excellent * 20.,
            1.8,
            if v.songs.excellent > 0. { FOAM } else { GOLD },
        );
        u.left(
            line + vec2(0., 42.),
            16.,
            &format!("杯拍子　{} 点　　{} 連", v.songs.marks, v.songs.streak),
            WHITE,
        );
        if let Some((msg, _)) = v.songs.reply {
            u.label(mid + Vec2::Y * 40., 18., msg, FOAM);
        }
        u.right(
            line + vec2(width, 42.),
            14.,
            &format!("{:.0} / {:.0} 秒", clock, songs::LENGTH[i]),
            PAPER,
        );
    } else {
        image_title(
            u,
            "SONGBOOK",
            if bar {
                "歌声の戻る港"
            } else {
                "夜番の支度"
            },
        );
    }
    if let Some((msg, _)) = &v.notification {
        u.left(p + vec2(0., -40.), 16., msg, FOAM);
    }
}
pub(super) fn menu(v: &Voyage, u: &mut Ink) {
    let page = v.page;
    let live = v.crew.role != Role::Solo;
    base(
        v,
        u,
        if matches!(page, Page::Records | Page::Options) {
            1
        } else {
            2
        },
    );
    let top = vec2(u.w * 0.54, u.h * 0.5 - 300.);
    let col = u.w - top.x - 90.;
    let offset = |y| top + vec2(0., y);
    if page == Page::Pilot {
        image_title(
            u,
            "YOIBI   /   SAILING ORDERS",
            "灯を積むほど、影が集まる。",
        );
        heading(u, top, "CAPTAIN'S HANDBOOK", "航海の手引き");
        let tips = [
            ("A  /  D      W  /  S", "舵を切る　・　帆を上げ下げ"),
            ("E　長押し", "減速して三秒で回収　・　暁の港で次の宵へ"),
            ("Tab     M", "次の目的地　・　海図で目的地を選ぶ"),
            ("右クリック  /  Q", "敵のいる舷を狙う　・　左舷を狙う"),
            (
                "左クリック / Space",
                "片舷の砲を斉射　・　照準中は Tab で反転",
            ),
            ("接舷　48 m 以内", "追手を沈めて灯を奪う　・　最大四灯"),
            ("R     L", "半帆で修理　・　灯りを絞って逃げる"),
            ("V     Z     C", "視点　・　望遠鏡　・　カメラを戻す"),
            ("B     F     T", "歌う　・　拍子を取る　・　酒場と歌本"),
            ("H     N     J", "霧笛と灯路　・　乗船　・　航海記録"),
            ("G     K     P", "自動操舵　・　保存　・　消音"),
            ("F2     F3     F4", "展示航海　・　計器　・　万灯"),
            (
                "F5     F6     F7",
                "二度押しで新海図　・　砲戦演習　・　設定",
            ),
            ("F8     F9", "揺れを抑える　・　画面表示を隠す"),
        ];
        for (i, (keys, what)) in tips.iter().enumerate() {
            let y = 117. + i as f32 * 33.;
            u.left(offset(y), 15., keys, GOLD);
            u.left(offset(y) + Vec2::X * 188., 15.5, what, PAPER);
        }
    } else if page == Page::Pause {
        image_title(u, "YOIBI", "宵火航路");
        heading(
            u,
            top,
            "THE CAPTAIN'S CABIN",
            if live { "乗船中" } else { "航海を休む" },
        );
        for (i, title) in [
            "航海に戻る",
            "航海の手引き",
            "環境設定",
            "歌本を開く",
            "航海記録を保存",
            if cfg!(target_arch = "wasm32") {
                "港へ戻る"
            } else {
                "保存して終了"
            },
        ]
        .iter()
        .enumerate()
        {
            let p = offset(167. + i as f32 * 56.);
            let hot = u.zone(
                p + Vec2::X * col * 0.5,
                vec2(col + 28., 50.),
                Action::Menu(i),
            );
            item(u, p, col, i == v.wheel || hot);
            u.left(
                p,
                20.,
                title,
                if hot {
                    FOAM
                } else if i == v.wheel {
                    GOLD
                } else {
                    PAPER
                },
            );
        }
        u.left(
            offset(540.),
            16.,
            if live {
                "乗船中は海の時間が進みます"
            } else {
                "上下　選択　　 Enter　決定"
            },
            GREY,
        );
    } else if page == Page::Options {
        heading(u, top, "PREFERENCES", "環境設定");
        image_title(u, "YOIBI   /   PREFERENCES", "音と視界");
        let p = &v.prefs;
        let yes = |flag| {
            if flag {
                "入".to_string()
            } else {
                "切".to_string()
            }
        };
        for (i, (k, value)) in [
            ("全体の音量", format!("{} / 10", p.master)),
            ("音楽と歌", format!("{} / 10", p.music)),
            ("船員の自動歌唱", yes(p.automatic_songs)),
            ("日英の歌詞", yes(p.subtitles)),
            ("揺れと閃光を抑える", yes(p.reduced)),
            ("表示の大きさ", format!("{} %", p.ui * 10)),
            ("回収時の補助", yes(p.assist)),
            ("声の字幕", yes(p.caps)),
        ]
        .iter()
        .enumerate()
        {
            let pos = offset(132. + i as f32 * 52.);
            if matches!(i, 0 | 1 | 5) {
                let less = pos + Vec2::X * (col - 149.);
                let more = pos + Vec2::X * (col - 8.);
                let minus = u.zone(less, vec2(48., 46.), Action::Adjust(i, -1));
                let plus = u.zone(more, vec2(48., 46.), Action::Adjust(i, 1));
                item(u, pos, col, i == v.wheel || minus || plus);
                u.label(less, 26., "-", if minus { FOAM } else { GOLD });
                u.label(more, 26., "+", if plus { FOAM } else { GOLD });
                u.label(pos + Vec2::X * (col - 78.), 18., value, GOLD);
            } else {
                let hot = u.zone(
                    pos + Vec2::X * col * 0.5,
                    vec2(col + 28., 50.),
                    Action::Adjust(i, 1),
                );
                item(u, pos, col, i == v.wheel || hot);
                u.right(
                    pos + Vec2::X * col,
                    18.,
                    value,
                    if hot { FOAM } else { GOLD },
                );
            }
            u.left(pos, 19., k, PAPER);
        }
        u.left(
            offset(572.),
            16.,
            "上下　選択　　 左右　変更　　 P　消音",
            GREY,
        );
    } else if page == Page::Crew {
        heading(u, top, "MIST   /   FLOTILLA", "船団と乗船");
        image_title(u, "THE LIGHTHOUSE", "同じ海で、同じ灯を。");
        for (i, t) in [
            "乗船と船団は Web 版で利用できます。",
            "同乗者は左舷砲手・右舷砲手・灯守。",
            "海域の招待で別の船も参加できます。",
            "",
            "船団で 300 m 以内に近づき、",
            "6 秒以内に互いに H で合図します。",
            "灯路を保って帰港すると両船に 50 点。",
            "160 m 以内で同じ歌を歌うと帆の力が 5% 増加。",
            "F4　万灯を巡る　　H　光の波を送る",
        ]
        .iter()
        .enumerate()
        {
            u.left(offset(149. + i as f32 * 43.), 18., t, PAPER);
        }
    } else {
        heading(u, top, "LOG OF THE VOYAGE", "航海記録");
        image_title(u, "Y O I B I", "灯台守の台帳");
        let f = &v.display;
        for (i, (title, val)) in [
            ("海図番号", format!("{:08X}", f.seed)),
            ("累計の基本点", format!("{} 点", f.total_score)),
            ("これまでの最高点", v.best.to_string()),
            ("灯台に届けた火", format!("{} 灯", v.collected)),
            ("帰港した回数", format!("{} 回", v.visits)),
            ("追手を撃沈", format!("{} 隻", f.kills)),
            ("沈没", format!("{} 回", f.losses)),
            ("船団の共同点", format!("{} 点", v.crew.bonus)),
            ("嵐と更の加点", format!("{} 点", f.night_score)),
            (
                "今夜の進み",
                if f.dawn() {
                    "暁　20 / 20 灯".to_string()
                } else {
                    format!("第 {} 更　{} / 20 灯", f.watch(), f.night_lamps)
                },
            ),
        ]
        .iter()
        .enumerate()
        {
            let p = offset(125. + i as f32 * 43.);
            u.left(p, 19., title, PAPER);
            u.right(p + Vec2::X * col, 20., val, GOLD);
            u.line(p + Vec2::Y * 25., p + vec2(col, 25.), 1., fade(GREY, 0.22));
        }
        if cfg!(target_arch = "wasm32") {
            link(
                u,
                offset(570.),
                255.,
                "N　署名と保管庫を開く",
                Key::KeyN,
                GREY,
            );
        } else {
            u.left(offset(570.), 15., "K　航海中に記録を保存", GREY);
        }
    }
    link(u, offset(622.), 145., "Esc　閉じる", Key::Escape, GOLD);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_song_is_credited_to_its_own_maker() {
        for song in LIST.iter() {
            let line = credit(song.maker);
            assert!(
                matches!(song.maker, "MiniMax-Music3" | "ACE Music"),
                "{}",
                song.name
            );
            assert!(line.contains(song.maker), "{}", song.name);
            if song.maker == "ACE Music" {
                assert!(line.contains("ACE Music   acemusic.ai") && !line.contains("MiniMax"));
            }
        }
        let ace = LIST.iter().filter(|s| s.maker == "ACE Music").count();
        assert_eq!(ace, 2, "the counting song and the dawn");
        // The rows, the rule above them and the controls below them never share a point.
        let last = FIRST_SONG + (LIST.len() - 1) as f32 * SONG_ROW;
        assert!(last + SONG_ROW * 0.5 <= SONG_CONTROLS - 18.);
        const { assert!(FIRST_SONG - SONG_ROW * 0.5 > 104.) };
    }
}
