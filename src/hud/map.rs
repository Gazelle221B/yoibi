use super::*;
use crate::play::Key;
const LAMP_KEYS: [Key; 4] = [Key::Digit1, Key::Digit2, Key::Digit3, Key::Digit4];
use chart::{BOUNDARY, STORM_RADIUS, storm_center};
fn rose(u: &mut Ink, p: Vec2, r: f32) {
    for i in 0..16 {
        let dir = polar(TAU * i as f32 / 16.);
        let n = if i % 4 == 0 {
            r
        } else if i % 2 == 0 {
            0.67 * r
        } else {
            0.36 * r
        };
        let k = dir.perp() * n * 0.105;
        u.tri(p, p + k, p + dir * n, fade(GOLD, 0.62));
        u.tri(p, p - k, p + dir * n, fade(GOLD, 0.23));
    }
    u.circle(p, r * 0.7, 1.05, fade(GOLD, 0.48));
    u.circle(p, r * 0.78, 1., fade(GOLD, 0.39));
    u.label(p - vec2(0., r + 11.), 16., "N", PAPER);
    u.diamond(p, 6., 1.1, GOLD);
}
fn island(u: &mut Ink, p: Vec2, r: f32, id: u32, mini: bool) {
    let mut before = Vec2::ZERO;
    let count = if mini { 12 } else { 32 };
    for j in 0..=count {
        let phi = (j % count) as f32 / (count as f32) * TAU;
        let end = p + polar(phi)
            * r
            * (0.9
                + 0.12 * (phi * 3. + id as f32).sin()
                + 0.067 * (phi * 7. + id as f32 * 0.7).cos());
        if j > 0 {
            u.tri(
                p,
                before,
                end,
                if mini {
                    [171, 144, 103, 241]
                } else {
                    [170, 144, 101, 255]
                },
            );
            u.line(
                before,
                end,
                if mini { 0.7 } else { 1.35 },
                fade(PAPER, 0.74),
            );
        }
        before = end;
    }
    if !mini && r > 8. {
        for j in 0..4 {
            let a = (j as f32 - 1.5) * 0.23 * r;
            u.line(
                p + vec2(-r * 0.4, a + 3.),
                p + vec2(r * 0.28, a - 3.),
                1.38,
                fade(INK, 0.57),
            );
        }
    }
}
pub(super) fn mini(v: &Voyage, u: &mut Ink) {
    let p = vec2(u.w, u.bottom()) - vec2(119., 118.);
    let r = 76.;
    u.disc(p, r + 5., fade(INK, 0.71));
    u.circle(p, r + 4., 1.3, fade(GOLD, 0.91));
    u.circle(p, r, 1.3, fade(GOLD, 0.5));
    for j in 0..48 {
        let axis = polar(j as f32 * TAU / 48.);
        let major = j % 12 == 0;
        u.line(
            p + axis * (r - 1.),
            p + axis * (r - if major { 9. } else { 4. }),
            1.,
            fade(PAPER, if major { 0.98 } else { 0.45 }),
        );
    }
    let ship = v.display.ship;
    let coord = |at: Vec2| p + (at - ship.pos()) * (r / 285.);
    u.circle(p, r * 0.48, 1., fade(FOAM, 0.19));
    u.label(p - Vec2::Y * (r + 16.), 13., "N", PAPER);
    for (j, k) in v.map().islands.iter().enumerate() {
        let c = coord(k.pos);
        let radius = (k.radius * r / 285.).min(r - 4. - p.distance(c));
        if radius >= 1.4 {
            island(u, c, radius, j as u32, true);
        }
    }
    let (selected, to) = v.target();
    let delta = to - ship.pos();
    let end = delta.normalize_or_zero();
    let d = (delta.length() * r / 285.).min(r - 4.);
    for j in 1..7 {
        let along = j as f32 * d / 7.;
        if along > 12. {
            u.disc(p + end * along, 1.15, fade(FOAM, 0.83));
        }
    }
    for (i, k) in v.map().stations.iter().enumerate() {
        if v.display.dawn() || v.display.taken[i] {
            continue;
        }
        let c = coord(*k);
        if c.distance(p) < r - 6. {
            u.diamond(c, 4.7, 1.85, FOAM);
        }
    }
    let home = coord(PORT);
    if home.distance(p) < r - 9. {
        u.star(home, 7., 3., GOLD);
    }
    if d >= r - 5. {
        u.arrow(
            p + end * (r - 5.),
            end,
            6.2,
            if selected.is_some() { FOAM } else { GOLD },
        );
    }
    for v in &v.crew.peers {
        let c = coord(v.pos);
        if c.distance(p) < r - 6. {
            if v.linked {
                u.circle(c, 8.3, 1.3, GOLD);
            }
            u.arrow(c, forward(v.yaw), 5.5, FOAM);
        }
    }
    for e in &v.display.enemies {
        let c = coord(e.pos());
        u.arrow(
            p + (c - p).clamp_length_max(r - 7.),
            forward(e.yaw),
            6.,
            CORAL,
        );
    }
    let head = polar(ship.yaw);
    u.arrow(p, head, 12., INK);
    u.arrow(p, head, 9.4, WHITE);
    u.keycap(p + vec2(-74., 62.), "M", PAPER);
}
pub(super) fn chart(v: &Voyage, u: &mut Ink) {
    let center = u.center();
    let radius = 332.;
    u.rect(Vec2::ZERO, u.size(), fade(INK, 0.92));
    let map = v.map();
    let f = &v.display;
    let left = center.x - 548.;
    let c = center + vec2(140., -5.);
    let scale = radius / BOUNDARY;
    let at = |pos: Vec2| c + pos * scale;
    u.disc(c, radius, fade(BLUE, 0.95));
    u.circle(c, radius + 7., 1., BRONZE);
    u.circle(c, radius, 1., GOLD);
    for j in -5..=5i32 {
        let a = j as f32 * 200. * scale;
        let y = (radius * radius - a * a).sqrt();
        let line = fade(GREY, if j == 0 { 0.39 } else { 0.156 });
        u.line(c + vec2(a, -y), c + vec2(a, y), 0.8, line);
        u.line(c + vec2(-y, a), c + vec2(y, a), 0.8, line);
    }
    for i in 0..120 {
        let dir = polar(i as f32 * TAU / 120.);
        u.line(
            c + dir * (radius + 1.),
            c + dir * (radius + if i % 5 == 0 { 10. } else { 4. }),
            1.,
            fade(GOLD, 0.68),
        );
    }
    for (i, s) in ["N", "E", "S", "W"].iter().enumerate() {
        u.label(
            c + polar(i as f32 * FRAC_PI_2) * (radius + 28.),
            17.,
            s,
            PAPER,
        );
    }
    if !f.dawn() {
        let storm = at(storm_center(f.storm_time()));
        u.disc(storm, STORM_RADIUS * scale, fade(CORAL, 0.13));
        u.circle(storm, STORM_RADIUS * scale, 1.1, fade(CORAL, 0.67));
        for i in 0..5 {
            let phase = i as f32 * TAU / 5. + f.time * 0.052;
            u.arc(
                storm + polar(phase) * 17.,
                45.,
                phase - 1.45,
                phase + 0.54,
                2.1,
                fade(CORAL, 0.47),
            );
        }
    }
    let (selected, dest) = v.target();
    let own = at(f.ship.pos());
    let goal = at(dest);
    let n = (goal.distance(own) / 10.) as i32;
    for i in 1..n {
        u.disc(own.lerp(goal, i as f32 / n as f32), 1.43, PAPER);
    }
    for (j, isle) in map.islands.iter().enumerate() {
        island(u, at(isle.pos), isle.radius * scale, j as u32, false);
    }
    u.zone(c, vec2(42., 42.), Action::Key(Key::Digit0));
    u.circle(c, PORT_RADIUS * scale, 1., GOLD);
    u.star(c, 8., 3., GOLD);
    u.left(c + vec2(19., 9.), 14., "灯台の港", GOLD);
    for (j, &pos) in map.stations.iter().enumerate() {
        if f.dawn() {
            break;
        }
        let p = at(pos);
        let col = if f.taken[j] { GREY } else { FOAM };
        if !f.taken[j] && u.zone(p - Vec2::Y * 5., vec2(42., 48.), Action::Key(LAMP_KEYS[j])) {
            u.circle(p, 19., 1.3, FOAM);
        }
        u.diamond(p, 7., 2., col);
        u.label(p - Vec2::Y * 21., 14., &format!("{}", j + 1), col);
        if selected == Some(j) {
            u.circle(p, 12. + 1.3 * (v.elapsed * 3.).sin(), 1.1, FOAM);
        }
    }
    for v in &v.crew.peers {
        if v.linked {
            u.line(own, at(v.pos), 1.3, GOLD);
            u.circle(at(v.pos), 12., 1.2, GOLD);
        }
        u.arrow(at(v.pos), forward(v.yaw), 8., FOAM);
    }
    for e in &f.enemies {
        u.arrow(at(e.pos()), forward(e.yaw), 8., CORAL);
    }
    u.arrow(own, forward(f.ship.yaw), 13., INK);
    u.arrow(own, forward(f.ship.yaw), 10., WHITE);
    rose(u, c + vec2(309., -277.), 49.);
    let y = center.y - 286.;
    u.letters(vec2(left, y), 14., "THE ARCHIPELAGO", GOLD, 3.7, 0.);
    u.letters(vec2(left, y + 57.), 43., "群島海図", WHITE, 5., 0.);
    u.left(
        vec2(left, y + 110.),
        15.,
        &format!("第 {:08X} 海域", f.seed),
        GREY,
    );
    if f.dawn() {
        u.left(
            vec2(left, y + 153.),
            21.,
            "暁　すべての灯を届けました",
            GOLD,
        );
        u.left(
            vec2(left, y + 224.),
            18.,
            "港で E を長押しして次の宵へ",
            PAPER,
        );
    } else {
        u.left(vec2(left, y + 153.), 15., "目的地を選択", PAPER);
    }
    for (i, station) in map.stations.iter().enumerate() {
        if f.dawn() {
            break;
        }
        let p = vec2(left + 14., y + 197. + i as f32 * 50.);
        let col = if f.taken[i] {
            GREY
        } else if selected == Some(i) {
            FOAM
        } else {
            PAPER
        };
        if !f.taken[i]
            && u.zone(
                p + Vec2::X * 120.,
                vec2(292., 47.),
                Action::Key(LAMP_KEYS[i]),
            )
        {
            u.line(p + vec2(32., 18.), p + vec2(248., 18.), 1.5, FOAM);
        }
        u.keycap(p, &format!("{}", i + 1), col);
        u.left(p + vec2(33., 0.), 18., LIGHT_NAMES[i], col);
        let d = station.distance(f.ship.pos());
        u.right(
            p + vec2(248., 0.),
            16.,
            &if f.taken[i] {
                "回収済".to_string()
            } else {
                format!("{d:.0} m")
            },
            col,
        );
    }
    if u.zone(
        vec2(left + 134., y + 402.),
        vec2(292., 47.),
        Action::Key(Key::Digit0),
    ) {
        u.line(
            vec2(left + 46., y + 420.),
            vec2(left + 262., y + 420.),
            1.5,
            GOLD,
        );
    }
    u.keycap(vec2(left + 14., y + 402.), "0", GOLD);
    u.left(vec2(left + 47., y + 402.), 18., "灯台の港", GOLD);
    u.right(
        vec2(left + 262., y + 402.),
        16.,
        &format!("{:.0} m", f.ship.pos().length()),
        GOLD,
    );
    u.left(vec2(left, y + 475.), 15., "格子の間隔　200 m", GREY);
    if !f.dawn() {
        u.disc(vec2(left + 7., y + 512.), 5., CORAL);
        u.left(vec2(left + 27., y + 512.), 15., "暴風域と追手", PAPER);
    }
    let hover = u.zone(
        vec2(left + 90., y + 590.),
        vec2(198., 46.),
        Action::Key(Key::KeyM),
    );
    u.left(
        vec2(left, y + 590.),
        16.,
        "M　海図を閉じる",
        if hover { FOAM } else { GOLD },
    );
}
