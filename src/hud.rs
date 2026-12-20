use crate::{
    ink::*,
    play::{Page, Role, Voyage},
    songs::{self, LIST},
    view::Lens,
};
use chart::{LIGHT_NAMES, PORT, PORT_RADIUS, RELOAD, bearing, forward, wrap};
use glam::{Vec2, Vec3, vec2};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
mod book;
mod map;
use book::{menu, tavern};
use map::{chart, mini};
pub fn draw(v: &Voyage, u: &mut Ink) {
    u.page = v.page;
    if v.crowd > 0 {
        festival(v, u);
        return;
    }
    if v.hidden {
        return;
    }
    u.readable(v.page == Page::Sail);
    let intro = v.intro();
    if v.page == Page::Sail {
        let idle = if v.self_steer || v.demo() { 0.87 } else { 0.68 };
        let hide = if v.display.gathering > 0.
            || v.notification.is_some()
            || v.display.ship.hp < 55.
            || v.pilot_view.is_some()
        {
            0.
        } else {
            ((v.idle - 4.) * 0.9).clamp(0., 1.)
        };
        u.alpha = (1. - intro).powi(2) * (1. - (1. - idle) * hide);
        if intro < 0.99 && (!v.demo() || v.stress) {
            ambient(v, u);
            compass(v, u);
            gauge(v, u);
            mini(v, u);
            task(v, u);
            cargo(v, u);
        }
        u.alpha = 1.;
        if intro > 0. {
            title(v, u, intro);
        }
        if intro < 0.4 && (!v.demo() || v.stress) {
            prompts(v, u);
        }
        if intro < 0.4
            && v.prefs.caps
            && let Some((caption, end)) = v.callout
        {
            let p = vec2(u.w * 0.5, u.bottom() - 268.);
            let w = Ink::width(caption, 22., 0.7) + 48.;
            u.alpha = ((end - v.elapsed) * 4.).min(1.);
            u.rect(p - vec2(w * 0.5, 20.), vec2(w, 40.), fade(INK, 0.78));
            u.label(p, 21., caption, PAPER);
            u.alpha = 1.;
        }
        if v.demo() && !v.stress {
            u.grad(
                Vec2::ZERO,
                vec2(u.w, 146.),
                fade(INK, 0.66),
                fade(INK, 0.),
                false,
            );
            u.grad(
                vec2(0., u.h),
                vec2(u.w, -175.),
                fade(INK, 0.82),
                fade(INK, 0.),
                false,
            );
            u.letters(vec2(48., 52.), 32., "YOIBI", PAPER, 5., 0.);
            let (tag, caption) = match v.exhibit_shot() {
                0 | 1 => ("初更　出航", "朱帆を上げ、沖に漂う灯を集める"),
                2 => (
                    "船尾楼　四人の乗員",
                    "船長、左右の砲手、灯守。歌の拍子に合わせて進む",
                ),
                3 | 4 => ("嵐　追手の砲火", "帆を絞って修理。灯を隠して霧へ逃げ込む"),
                6 => (
                    "MistLib　船団",
                    "同一 PC の通信試験で 48 船が 2 回完走。各船の同乗人数は別計測",
                ),
                _ => (
                    "Mist　海をつなぐ",
                    "海図と潮を合わせて霧笛に応える。160 m 以内の船団合唱で帆の力が 5% 増加",
                ),
            };
            u.left(vec2(48., 91.), 18., tag, GOLD);
            u.left(vec2(48., u.bottom() - 94.), 20., caption, PAPER);
            if v.exhibit_shot() >= 6 && !v.show_perf {
                metrics(v, u);
            }
            u.right(
                vec2(u.w - 49., u.bottom() - 52.),
                16.,
                "展示航海　・　操作で復帰",
                PAPER,
            );
        }
        if v.crew.role != Role::Solo {
            crew(v, u);
        }
        if let Some(call) = &v.bell {
            horn(v, u, call);
        }
    } else if v.page == Page::Chart {
        chart(v, u);
    } else if v.page == Page::Tavern {
        tavern(v, u);
    } else {
        menu(v, u);
    }
    if v.show_perf {
        metrics(v, u);
    }
}
fn ambient(v: &Voyage, u: &mut Ink) {
    let w = u.w;
    let h = u.bottom();
    u.grad(
        Vec2::ZERO,
        vec2(w, 140.),
        fade(INK, 0.73),
        fade(INK, 0.),
        false,
    );
    u.grad(
        vec2(0., h),
        vec2(w, -176.),
        fade(INK, 0.64),
        fade(INK, 0.),
        false,
    );
    if v.display.ship.hp < 42. {
        let opacity = (42. - v.display.ship.hp) / 42. * (0.34 + 0.09 * (v.elapsed * 3.6).sin());
        for side in [0., 1.] {
            u.grad(
                vec2(side * w, 0.),
                vec2((0.5 - side) * 296., h),
                fade(CORAL, opacity),
                fade(CORAL, 0.),
                true,
            );
        }
    }
}
fn title(v: &Voyage, u: &mut Ink, a: f32) {
    u.alpha = a;
    let p = vec2(u.w * 0.195, u.bottom() * 0.68);
    u.grad(
        vec2(0., 0.),
        vec2(u.w * 0.48, u.h),
        fade(INK, 0.36),
        fade(INK, 0.),
        true,
    );
    u.grad(
        vec2(0., u.h),
        vec2(u.w, -u.h * 0.56),
        fade(INK, 0.74),
        fade(INK, 0.),
        false,
    );
    let tracking = 9.7 + v.elapsed.min(4.) * 0.76;
    u.letters(p, 79., "Yoibi", WHITE, tracking, 0.5);
    u.letters(p + vec2(0., 76.), 28., "宵火航路", PAPER, 11., 0.5);
    u.rule(p + vec2(0., 121.), 306.);
    u.letters(
        p + vec2(0., 166.),
        20.,
        "漂灯の火を、灯台へ。",
        WHITE,
        2.1,
        0.5,
    );
    let b = vec2(u.w - 52., u.bottom() - 62.);
    u.right(b, 20., "A  /  D　舵を切る　　 W  /  S　帆を操る", WHITE);
    u.right(b + Vec2::Y * 30., 16., "F1　航海の手引き", PAPER);
    u.alpha = 1.;
}
fn compass(v: &Voyage, u: &mut Ink) {
    let center = vec2(u.w * 0.5, 44.);
    let c = v.camera.yaw;
    let center = center
        + Vec2::Y
            * if v.prefs.reduced {
                0.
            } else {
                v.display.storm * (v.elapsed * 2.8).sin() * 2.
            };
    let wings = 246.;
    for s in [-1., 1.] {
        u.grad(
            center + vec2(0., 15.),
            vec2(wings * s, 1.25),
            GOLD,
            fade(PAPER, 0.),
            true,
        );
    }
    let k = 2.82;
    for j in -19..=19 {
        let unit = (c.to_degrees() / 5.).round() as i32 + j;
        let dx = wrap((unit as f32 * 5.).to_radians() - c).to_degrees() * k;
        let n = unit.rem_euclid(72);
        let f = (1. - (dx.abs() / wings).powi(3)).clamp(0., 1.);
        if f == 0. {
            continue;
        }
        let p = center + Vec2::X * dx;
        let major = n % 9 == 0;
        let size = if major {
            11.
        } else if n % 3 == 0 {
            7.5
        } else {
            4.
        };
        u.line(
            p + Vec2::Y * (15. - size),
            p + Vec2::Y * 15.,
            1.3,
            fade(PAPER, 0.87 * f),
        );
        if major {
            u.label(
                p - Vec2::Y * 12.,
                if n % 18 == 0 { 20. } else { 15. },
                ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][(n / 9) as usize],
                fade(if n == 0 { GOLD } else { WHITE }, f),
            );
        }
    }
    u.tri(
        center + vec2(-6., 20.),
        center + vec2(6., 20.),
        center + vec2(0., 12.),
        PAPER,
    );
    for peer in v.crew.peers.iter().filter(|peer| peer.linked) {
        let dir = wrap(bearing(peer.pos - v.display.ship.pos()) - c);
        let x = dir.to_degrees() * k;
        let at = center + vec2(x.clamp(-wings, wings), 8.);
        if x.abs() > wings {
            u.arrow(at, Vec2::X * x.signum(), 6., FOAM);
        } else {
            u.star(at, 7., 3.2, FOAM);
        }
    }
    let (lamp, dest) = v.target();
    let delta = dest - v.display.ship.pos();
    let angle = wrap(bearing(delta) - c);
    let x = angle.to_degrees() * k;
    let p = center + vec2(x.clamp(-wings, wings), 37.);
    let color = if lamp.is_some() { FOAM } else { GOLD };
    if x.abs() > wings {
        u.arrow(p, Vec2::X * x.signum(), 8., color);
    } else {
        u.diamond(p, 6., 1.8, color);
        u.star(p, 4., 1.5, WHITE);
    }
    u.label(
        p + vec2(0., 23.),
        15.,
        &format!("{:.0} m", delta.length()),
        color,
    );
}
fn lantern(u: &mut Ink, p: Vec2, lit: bool, r: f32) {
    let ink = if lit { GOLD } else { fade(PAPER, 0.73) };
    let q = |a, b| p + vec2(a, b) * r;
    u.arc(q(0., -0.77), r * 0.24, -PI * 0.7, PI * 0.7, 1.38, ink);
    let points = [
        q(-0.51, -0.43),
        q(-0.21, -0.69),
        q(0.21, -0.69),
        q(0.51, -0.43),
        q(0.4, 0.64),
        q(-0.4, 0.64),
        q(-0.51, -0.43),
    ];
    u.shape(&points, fade(INK, 0.57));
    u.path(&points, 1.45, ink);
    u.line(q(-0.66, -0.4), q(0.66, -0.4), 1.8, ink);
    u.line(q(-0.56, 0.77), q(0.56, 0.77), 2.0, ink);
    if lit {
        u.star(q(0., 0.1), r * 0.4, r * 0.16, GOLD);
        u.disc(q(0., 0.13), r * 0.12, WHITE);
    }
}
fn cargo(v: &Voyage, u: &mut Ink) {
    let f = &v.display;
    let p = vec2(u.w - 49., 52.);
    for i in 0..4u8 {
        lantern(u, p + Vec2::X * (i as f32 - 3.) * 37., i < f.cargo, 18.);
    }
    // A night consists of five watches. The next four sockets are easy to
    // count even in peripheral vision, with no text over the horizon.
    for i in 0..20u8 {
        let x = 7. * (i % 4) as f32 + 31. * (i / 4) as f32;
        let at = p + vec2(x - 128., 36.);
        if i < f.night_lamps {
            u.disc(at, 2.55, GOLD);
        } else if i < f.night_lamps + f.cargo {
            u.diamond(at, 3.2, 1.4, FOAM);
        } else {
            u.disc(at, 2.15, fade(PAPER, 0.43));
        }
    }
    if f.cargo > 0 || f.night_lamps > 0 || f.total_score > 0 {
        let label = if f.cargo > 0 {
            format!("帰港で +{} 点", chart::bounty(f.cargo) + f.haul_bonus())
        } else if f.dawn() {
            "暁　20 / 20 灯".to_string()
        } else {
            format!("今夜　{} / 20 灯", f.night_lamps)
        };
        u.right(p + vec2(9., 67.), 18., &label, PAPER);
    }
    if v.crew.links > 0 {
        let at = p - Vec2::X * 166.;
        u.circle(at - Vec2::X * 5., 8., 2.2, FOAM);
        u.circle(at + Vec2::X * 5., 8., 2.2, GOLD);
        if v.crew.bonus > 0 {
            u.right(
                at + vec2(-25., 0.),
                17.,
                &format!("+{}", v.crew.bonus),
                GOLD,
            );
        }
    }
    if f.cargo >= 2 && (f.squall_ticks > 0 || f.storm > 0.25) {
        let c = p + vec2(-13., 114.);
        let amount = f.squall_ticks as f32 / 600.;
        let color = if amount >= 1. { GOLD } else { FOAM };
        u.circle(c, 15., 2., fade(GREY, 0.55));
        u.arc(c, 15., 0., TAU * amount, 3., color);
        u.star(c, 8., 2., color);
        let label = if amount >= 1. {
            "嵐越え　+25%".to_string()
        } else {
            format!("嵐越え　{:.1} / 10 秒", f.squall_ticks as f32 / 60.)
        };
        u.right(c - Vec2::X * 27., 16., &label, color);
    }
}
fn task(v: &Voyage, u: &mut Ink) {
    let (lamp, _) = v.target();
    let origin = vec2(49., 52.);
    let c = if lamp.is_some() { FOAM } else { GOLD };
    u.diamond(origin, 10., 1.4, c);
    u.star(origin, 6., 2.3, c);
    u.left(
        origin + Vec2::X * 24.,
        24.,
        lamp.map_or("灯台の港", |k| LIGHT_NAMES[k]),
        WHITE,
    );
    let f = &v.display;
    let objective = if v.stress {
        "砲戦演習　追手を退ける"
    } else if f.dawn() {
        "朝凪　港から次の宵へ"
    } else if v.self_steer {
        "自動操舵　舵で解除"
    } else if lamp.is_some() && v.prefs.assist {
        "漂灯へ　近づくと自動回収"
    } else if lamp.is_some() {
        "漂灯へ　E 長押しで回収"
    } else if f.cargo == 4 {
        "満載　灯台へ帰港"
    } else if f.cargo == 0 {
        "灯台へ　Tab で漂灯を選ぶ"
    } else {
        "帰港　または Tab で次の漂灯へ"
    };
    u.left(origin + vec2(24., 35.), 18., objective, PAPER);
    if f.storm > 0.25 {
        u.left(
            origin + vec2(24., 68.),
            17.,
            if f.cargo < 2 {
                "暴風域　積荷二灯で嵐越えに挑戦"
            } else {
                "暴風域"
            },
            CORAL,
        );
    }
}
fn gauge(v: &Voyage, u: &mut Ink) {
    let c = vec2(105., u.bottom() - 98.);
    let f = &v.display;
    let hp = (f.ship.hp / 100.).clamp(0., 1.);
    let color = if hp < 0.34 {
        CORAL
    } else if f.repairing {
        FOAM
    } else {
        PAPER
    };
    u.disc(c, 59., fade(INK, 0.65));
    u.circle(c, 59., 1.4, fade(GOLD, 0.76));
    u.arc(c, 52., -2.44, 2.44, 4.1, fade(BRONZE, 0.53));
    u.arc(c, 52., -2.44, -2.44 + 4.88 * hp, 4.1, color);
    for i in -10..=10 {
        let dir = polar(i as f32 * 0.244);
        u.line(
            c + dir * 46.,
            c + dir * if i % 5 == 0 { 40. } else { 43. },
            1.08,
            fade(PAPER, 0.72),
        );
    }
    u.label(
        c - vec2(0., 6.),
        29.,
        &format!("{:.0}", f.ship.hp.max(0.)),
        color,
    );
    u.label(c + vec2(0., 22.), 13., "船体", PAPER);
    let dir = polar(wrap(bearing(v.map().wind(f.time)) - f.ship.yaw));
    u.arrow(c - dir * 63., dir, 9.4, FOAM);
    let p = c + vec2(86., -17.);
    u.left(p, 30., &format!("{:.1}", f.ship.speed * 1.94384), WHITE);
    u.left(p + vec2(82., 4.), 15., "kn", PAPER);
    let sail = ["畳帆", "半帆", "全帆"][f.sail as usize];
    for i in 0..3 {
        let loc = p + vec2(i as f32 * 17., 35.);
        u.tri(
            loc + vec2(5., -10.),
            loc + vec2(5., 5.),
            loc - vec2(6., -5.),
            if i <= f.sail { GOLD } else { fade(PAPER, 0.36) },
        );
    }
    u.left(p + vec2(59., 33.), 15., sail, PAPER);
    let state = if f.dimmed {
        "減光中"
    } else if v.crew.singing {
        "船団合唱　+5%"
    } else if v.songs.voyage_bonus > 0. {
        "合唱　+5%"
    } else if f.repairing {
        "修理中"
    } else {
        ""
    };
    u.left(p + vec2(0., 64.), 15., state, FOAM);
    if !f.enemies.is_empty() {
        for j in 0..2 {
            let pos = c + vec2(-47. + j as f32 * 72., -89.);
            let fill = 1. - (f.ship.cooldown[j] / RELOAD).clamp(0., 1.);
            u.label(pos, 14., ["左舷", "右舷"][j], PAPER);
            u.rect(pos + vec2(-24., 15.), vec2(48., 3.), fade(INK, 0.7));
            u.rect(
                pos + vec2(-24., 15.),
                vec2(48. * fill, 3.),
                if fill == 1. { GOLD } else { GREY },
            );
        }
    }
}
fn prompts(v: &Voyage, u: &mut Ink) {
    let f = &v.display;
    let center = vec2(u.w * 0.5, u.bottom() - 95.);
    if !f.alive() {
        u.rect(Vec2::ZERO, u.size(), fade(INK, 0.31));
    }
    if let Lens::Broadside(i) = v.rig.lens {
        reticle(v, u, i);
    }
    if let Some((msg, life)) = &v.highlight {
        let y = (u.h * 0.24).max(166.);
        u.alpha = (*life * 1.4).min(1.);
        u.label(vec2(center.x, y), 29., msg, WHITE);
        u.rule(vec2(center.x, y + 32.), 310.);
        u.alpha = 1.;
    }
    let (lamp, dest) = v.target();
    let meters = f.ship.pos().distance(dest);
    let can_take = f.nearby.is_some_and(|i| !f.taken[i as usize]);
    let in_port = f.ship.pos().distance(PORT) <= PORT_RADIUS;
    let msg = if f.dawn() && in_port && v.crew.role != Role::Guest {
        Some("E　長押しで次の宵へ　　 T　酒場へ")
    } else if f.gathering > 0. {
        Some("宵火を移しています")
    } else if !f.dawn()
        && f.cargo < chart::MAX_CARGO
        && (can_take || lamp.is_some() && meters < 58.)
    {
        Some("E　長押しで減速・回収")
    } else if f.ship.hp < 60. && !f.repairing {
        Some("R　長押しで半帆・修理")
    } else if let Some((s, _)) = &v.notification {
        Some(s.as_str())
    } else if f.cargo == 0
        && in_port
        && f.sail == 0
        && v.songs.id.is_none()
        && v.crew.role != Role::Guest
    {
        Some("W　帆を上げる　　 T　酒場へ")
    } else if !f.dawn()
        && f.alive()
        && f.cargo < chart::MAX_CARGO
        && f.enemies.iter().any(|other| {
            other.hp > 0. && other.pos().distance(f.ship.pos()) <= chart::PRIZE_RANGE * 1.5
        })
    {
        Some("寄せて沈めれば灯を奪える")
    } else if v.stress {
        Some("右クリックで照準　・　左クリックで斉射")
    } else {
        None
    };
    if let Some(msg) = msg {
        let span = (Ink::width(msg, 22., 0.7) + 132.).max(355.);
        for d in [-1., 1.] {
            u.grad(
                center + vec2(0., -22.),
                vec2(span * 0.5 * d, 46.),
                fade(INK, 0.84),
                fade(INK, 0.),
                true,
            );
        }
        u.label(center, 20., msg, PAPER);
        let progress = if f.dawn() {
            f.next_dusk_ticks as f32 / 90.
        } else {
            f.gathering
        };
        if progress > 0. {
            u.rect(center + vec2(-105., 29.), vec2(210., 3.), fade(INK, 0.7));
            u.rect(center + vec2(-105., 29.), vec2(210. * progress, 3.), FOAM);
        }
    } else if let Some(id) = v.songs.id {
        let meta = &LIST[id as usize];
        u.label(center - vec2(0., 27.), 14., meta.name, GOLD);
        if v.prefs.subtitles {
            let (a, b) = songs::line(id as usize, v.songs.clock);
            u.label(center + vec2(0., 4.), 20., a, WHITE);
            u.label(center + vec2(0., 34.), 15.5, b, PAPER);
        }
        let phase = songs::pulse(id as usize, v.songs.clock).0.rem_euclid(1.);
        u.diamond(
            center + vec2(0., -57.),
            5. + 8. * (1. - phase),
            1.5,
            fade(FOAM, 1. - phase),
        );
        if f.enemies.is_empty() {
            u.left(vec2(50., u.bottom() - 194.), 16., "F　拍子を取る", PAPER);
        }
    } else if v.elapsed < 14. && !v.stress {
        u.label(center, 15.5, "M　海図　　 V　視点　　 F1　手引き", PAPER);
    }
}
fn reticle(v: &Voyage, u: &mut Ink, i: usize) {
    let f = &v.display;
    let a = f.ship.yaw + if i == 0 { -FRAC_PI_2 } else { FRAC_PI_2 } + v.rig.aim[i];
    let who = f
        .enemies
        .iter()
        .filter(|x| {
            (wrap(bearing(x.pos() - f.ship.pos()) - a)).abs() < 0.46
                && x.pos().distance(f.ship.pos()) < 260.
                && v.rig.elevate[i] < 0.36
        })
        .min_by(|x, y| {
            let rank = |h: &chart::Vessel| {
                wrap(bearing(h.pos() - f.ship.pos()) - a).abs()
                    + h.pos().distance(f.ship.pos()) * 0.0005
            };
            rank(x).total_cmp(&rank(y))
        });
    let c = who
        .and_then(|x| v.camera.project(x.xyz() + Vec3::Y * 2.1, u.size()))
        .unwrap_or(u.center());
    let color = if who.is_some() { CORAL } else { PAPER };
    for j in 0..4 {
        let a = j as f32 * FRAC_PI_2;
        u.arc(c, 26., a - 0.49, a + 0.49, 1.9, color);
    }
    u.disc(c, 2., color);
    let mode = if f.ship.cooldown[i] > 0. {
        format!("装填　{:.1}", f.ship.cooldown[i])
    } else if let Some(t) = who {
        format!("照準　{:.0} m", t.pos().distance(f.ship.pos()))
    } else {
        format!("仰角 {:.1}°", v.rig.elevate[i].to_degrees())
    };
    u.label(c + vec2(0., 49.), 16., &mode, PAPER);
    u.label(
        vec2(u.w * 0.5, u.bottom() - 158.),
        17.,
        if i == 0 { "左舷砲" } else { "右舷砲" },
        GOLD,
    );
}
fn crew(v: &Voyage, u: &mut Ink) {
    if v.crew.role == Role::Guest && v.crew.age > 1. {
        u.left(
            vec2(73., 157.),
            18.,
            &format!("船長の信号を待機　{:.0} 秒", v.crew.age),
            CORAL,
        );
        return;
    }
    let p = vec2(73., if v.display.storm > 0.25 { 158. } else { 122. });
    for i in 0..4u8 {
        let at = p + Vec2::X * 22. * i as f32;
        let mine = i == v.crew.seat;
        u.diamond(at, 6.7, 1.5, if mine { GOLD } else { fade(PAPER, 0.65) });
        if v.crew.mask & (1 << i) != 0 {
            u.disc(at, 3.85, if mine { GOLD } else { FOAM });
        }
    }
    let seat = match v.crew.seat {
        1 => "左舷砲手",
        2 => "右舷砲手",
        3 => "灯守",
        _ => "船長",
    };
    u.left(p + vec2(90., 0.), 17., seat, FOAM);
    if v.crew.escorted {
        let note = format!("自動僚船　{} 隻", v.crew.peers.len());
        u.left(p + vec2(145., 0.), 16., &note, PAPER);
    }
}
fn horn(v: &Voyage, u: &mut Ink, call: &crate::play::Signal) {
    let t = v.elapsed - call.start;
    let source = v.crew.peers.iter().find(|s| s.tag == call.tag);
    let mut center = vec2(u.w * 0.5 + call.pan * 148., u.bottom() - 212.);
    let mut outside = 0.;
    let mut linked = false;
    let mut reply = false;
    if let Some(s) = source {
        let diff = s.pos - v.display.ship.pos();
        let edge = wrap(bearing(diff) - v.camera.yaw).signum();
        let at = chart::xyz(s.pos, v.display.wave(s.pos) + 14.);
        let on_screen = v.camera.project(at, u.size());
        if let Some(p) = on_screen.filter(|p| p.x >= 143. && p.x <= u.w - 143.) {
            center = vec2(p.x, (p.y - 48.).clamp(225., (u.bottom() - 285.).max(225.)));
        } else {
            outside = edge;
            center = vec2(if edge > 0. { u.w - 164. } else { 164. }, u.h * 0.45);
        }
        linked = s.linked;
        reply = !s.linked && diff.length() <= 300. && v.crew.role == Role::Captain;
    }
    let end = if reply { 6. } else { 4.9 };
    if t >= end {
        return;
    }
    u.alpha = ((end - t) * 2.).clamp(0., 1.);
    let color = if linked { GOLD } else { FOAM };
    for dir in [-1., 1.] {
        u.grad(
            center - Vec2::Y * 40.,
            vec2(dir * 151., 72.),
            fade(INK, 0.86),
            fade(INK, 0.),
            true,
        );
    }
    let message = if reply {
        format!("H　応答　{:.0} 秒", (6. - t).ceil())
    } else if linked {
        "灯路　接続".to_string()
    } else {
        format!("霧笛　{:04X}", call.tag as u16)
    };
    u.label(
        center - Vec2::Y * 22.,
        17.,
        &message,
        if linked { GOLD } else { PAPER },
    );
    if outside != 0. {
        u.arrow(
            center + vec2(122. * outside, 0.),
            Vec2::X * outside,
            10.,
            color,
        );
    }
    for (j, values) in call.bands.iter().enumerate() {
        let time = (j as f32 + 0.5) * sound::HORN_SECONDS / 36.;
        let x = center.x - 106. + j as f32 * 6.;
        let progress = if time > t { 0.14 } else { 1. };
        for (k, amp) in values.iter().enumerate() {
            let y = center.y + 21. - k as f32 * 7.;
            if *amp > 0.02 {
                u.rect(
                    vec2(x, y - 4.),
                    vec2(4.5, 5.),
                    fade(
                        if *amp > 0.85 { PAPER } else { color },
                        progress * amp.sqrt(),
                    ),
                );
            }
        }
    }
    if t < sound::HORN_SECONDS {
        let cursor = center + vec2((t / sound::HORN_SECONDS - 0.5) * 216., 11.);
        u.line(cursor - Vec2::Y * 16., cursor + Vec2::Y * 16., 1.75, GOLD);
    }
    u.alpha = 1.;
}
fn festival(v: &Voyage, u: &mut Ink) {
    let st = v.meter.stats;
    let half = u.w * 0.5;
    let label = |n: u32| {
        if n >= 1000 {
            format!("{},{:03}", n / 1000, n % 1000)
        } else {
            n.to_string()
        }
    };
    let top = vec2(half, 36.);
    let heading = format!("万灯　　ローカル生成　{} 隻", label(v.crowd as u32));
    let wide = Ink::width(&heading, 19., 1.3) + 60.;
    u.rect(
        top - vec2(wide * 0.5, 19.),
        vec2(wide, 40.),
        fade(INK, 0.77),
    );
    u.letters(top, 19., &heading, GOLD, 1.3, 0.5);
    if v.hidden {
        return;
    }
    let h = u.bottom();
    u.grad(
        vec2(0., h),
        vec2(u.w, -161.),
        fade(INK, 0.96),
        fade(INK, 0.),
        false,
    );
    u.readable(true);
    let phase = if v.prefs.reduced {
        3
    } else {
        (v.festival_time / 12.) as usize % 4
    };
    let names = ["灯の河", "帆のあいだ", "灯台から", "四つ火の紋"];
    u.left(vec2(44., h - 92.), 27., names[phase], PAPER);
    u.right(
        vec2(u.w - 44., h - 92.),
        17.,
        if v.is_gallery() {
            "H　光の波　　 F4　隻数切替　　 Esc　戻る"
        } else {
            "展示航海　・　操作で復帰"
        },
        PAPER,
    );
    let mut strip = format!(
        "灯 {}　　船体 {}　　{} workers　 {:.2} ms",
        label(st.lights),
        label(st.visible),
        st.threads,
        st.job_ms
    );
    if st.lights == 0 {
        strip = String::from("航路を編成中");
    }
    u.left(vec2(44., h - 47.), 20., &strip, GOLD);
    if v.meter.fps > 0. {
        u.right(
            vec2(u.w - 44., h - 47.),
            20.,
            &format!("{:.0} FPS　　p95 {:.2} ms", v.meter.fps, v.meter.high_ms),
            GOLD,
        );
    }
    if v.show_perf {
        metrics(v, u);
    }
}
fn metrics(v: &Voyage, u: &mut Ink) {
    let s = v.meter.stats;
    let (n, l) = if v.crowd > 0 { (2, 480.) } else { (0, 448.) };
    let p = vec2(u.w - l - 37., 139.);
    let text = [
        format!(
            "YOIBI    /    {}  FPS    ·    P95 {:.2} ms",
            v.meter.fps.round(),
            v.meter.high_ms
        ),
        v.meter.renderer.clone(),
        format!("wgpu     {} draw     {} tri", s.draws, s.triangles),
        format!("hecs   /   Rapier SIMD    60 Hz     #{}", v.display.tick),
        format!("glam    {} instances    {} fx", s.instances, s.particles),
        format!(
            "rkyv    {} B      Rayon    {} threads",
            v.meter.packet, v.meter.workers
        ),
        format!(
            "MistLib　乗員 {}　{} {}　{} B/s",
            v.crew.mask.count_ones().max(1),
            if v.crew.escorted {
                "自動僚船"
            } else {
                "近傍船"
            },
            v.crew.peers.len(),
            v.crew.traffic
        ),
        format!("海図　{:08X}     F4　模擬船団", v.display.seed),
        format!(
            "模擬 {} 隻    描画 {} 隻　　{} workers",
            s.simulated, s.visible, s.threads
        ),
        "船団展示の船はローカル生成です".to_string(),
    ];
    let height = 26. * (8 + n) as f32 + 32.;
    u.rect(p, vec2(l, height), fade(INK, 0.89));
    u.rect(p, vec2(2., height), GOLD);
    for (i, line) in text.iter().take(8 + n).enumerate() {
        let size = if i == 0 {
            18.
        } else {
            (l - 36.).min(Ink::width(line, 15., 0.7)) / Ink::width(line, 15., 0.7).max(1.) * 15.
        };
        u.left(
            p + vec2(21., 28. + i as f32 * 26.),
            size,
            line,
            if i == 0 || i == 8 { GOLD } else { PAPER },
        );
    }
}
