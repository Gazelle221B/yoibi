use super::*;
fn sprite(pos: Vec3, kind: u8, color: Vec4, w: f32, h: f32, angle: f32, id: f32) -> Puff {
    Puff {
        p: pos.extend(kind as f32),
        tint: color,
        size: Vec4::new(w, h, angle, id),
    }
}
fn glow(p: Vec3, c: Vec3, r: f32) -> Puff {
    sprite(p, 0, c.extend(0.), r, r, 0., 0.)
}
fn flare(p: Vec3, c: Vec3, r: f32) -> Puff {
    sprite(p, 5, c.extend(0.), r * 1.52, r, 0., 0.)
}
pub(super) fn puffs(
    p: &Picture<'_>,
    out: &mut Vec<Puff>,
    beacon: Vec3,
    lamps: [Vec4; 4],
    ship: Mat4,
    lanterns: &[Vec3; 4],
    sprites: bool,
) {
    // Glows sit just outboard of each cargo lantern's centre.
    let lantern = |i: usize| ship.transform_point3(lanterns[i] + Vec3::Z * 0.17);
    let f = p.frame;
    let t = f.time;
    let cam = p.camera;
    let mut add = |mut v: Puff| {
        if out.len() >= MAX_PARTICLES {
            return;
        }
        // A muzzle flash or lantern can pass directly through the lens.
        // Fade the nearby billboards before they cover the whole screen.
        if v.p.w == 7. {
            // A billow of the pak thins out well before the lens, so a broadside stays readable.
            let fair =
                ((cam.eye.distance(v.p.truncate()) - v.size.y) / (3. * v.size.y)).clamp(0., 1.);
            v.tint *= fair;
        } else if v.p.w == 0. || v.p.w == 5. {
            let extent = v.size.y.min(8.);
            let fair = ((cam.eye.distance(v.p.truncate()) - 0.46 * extent) / extent.max(0.4))
                .clamp(0., 1.);
            v.tint *= fair * fair;
        }
        out.push(v);
    };
    let gold = Vec3::new(3.35, 1.31, 0.35);
    let water = Vec3::new(0.015, 2.48, 2.51);
    let source = beacon + (cam.eye - beacon).normalize_or_zero() * 1.8;
    let angle = 0.38 * t + 1.07;
    let beam = xyz(forward(angle), 0.);
    let direct = beam.dot((cam.eye - beacon).normalize()).max(0.).powi(18);
    add(glow(source, gold * (0.7 + direct), 8.5 + direct * 8.));
    add(flare(source, gold * 2.5, 6.));
    for j in 0..50 {
        let k = j as f32;
        let l = 3. + k * 1.78;
        add(glow(
            source + beam * l - Vec3::Y * l * 0.047,
            gold * (0.032 * (1. - k / 50.)),
            1.68 + l * 0.076,
        ));
    }
    if p.crowd > 0 {
        return;
    }
    for lamp in lamps {
        if lamp.w < 0.5 {
            continue;
        }
        let center = lamp.truncate();
        let d = center.distance(cam.eye);
        add(glow(center, water, 8. + 0.016 * d));
        add(flare(center, water * 2.1, 5.8 + 0.021 * d));
        for i in 0..35 {
            let a = rand(i + 11) * std::f32::consts::TAU + t * 0.5;
            let h = (rand(i + 7) * 25. + t * 2.9) % 25.;
            let r = (1.6 + 1.4 * (a + h * 0.21).cos()) * (1. - h * 0.033);
            let at = center + Vec3::new(a.sin() * r, h, (a * 1.37).cos() * r);
            add(glow(at, water * (0.75 - 0.03 * h), 0.35 + 0.002 * d));
        }
        add(sprite(
            center + Vec3::Y * 15.,
            0,
            (water * 0.43).extend(0.),
            2.1 + 0.013 * d,
            29.,
            0.,
            1.,
        ));
    }
    if f.alive() && !f.dimmed {
        for x in [-1.74, 1.74] {
            let pos = ship.transform_point3(Vec3::new(x, 3.24, 5.87));
            add(glow(pos, gold * 0.17, 1.24));
        }
        for i in 0..(f.cargo as usize).min(4) {
            let pos = lantern(i);
            add(glow(pos, gold * 0.56, 1.37));
            add(flare(pos, gold * 0.98, 0.5));
        }
    }
    for vessel in &f.enemies {
        let at = pose(*vessel).transform_point3(Vec3::new(0., 12.1, 0.2));
        let size = 0.74 + at.distance(cam.eye).min(600.) * 0.005;
        let signal = Vec3::new(2.52, 0.092, 0.029) * (0.14 + 0.86 * cam.night + 0.49 * f.storm);
        add(glow(at, signal, size));
        add(flare(at, signal * 1.9, size * 0.42));
    }
    if f.alive() && !f.dimmed {
        let staff = ship.transform_point3(Vec3::new(1.48, 4.94, 5.54));
        if p.act.signal > 0 {
            add(glow(
                staff,
                gold * (0.17 + 1.16 * p.act.horn),
                0.54 + p.act.horn * 0.87,
            ));
        }
        if p.act.ensemble > 0.01 || p.act.accent > 0.03 {
            let part = (0.85 * p.act.ensemble + 0.48 * p.act.accent).min(1.);
            for arm in 0..4 {
                for k in 0..10 {
                    let u = (t * 0.33 + arm as f32 * 0.25 - k as f32 * 0.014).rem_euclid(1.);
                    let theta = u * 7.65 + arm as f32 * std::f32::consts::FRAC_PI_2;
                    let r = (1. - u) * 2. + 0.4;
                    let at = ship.transform_point3(Vec3::new(
                        theta.cos() * r,
                        3.67 + u * 9.,
                        2.5 + theta.sin() * r,
                    ));
                    let col = if arm % 2 == 0 { water } else { gold };
                    add(glow(
                        at,
                        col * part * (1. - k as f32 * 0.094),
                        0.19 + 0.014 * (9 - k) as f32,
                    ));
                }
            }
        }
        if f.gathering > 0.
            && let Some(i) = f.nearest_with_chart(p.chart)
        {
            let origin = lamps[i].truncate();
            for j in 0..28 {
                let u = (f.gathering * 2. + j as f32 / 28.).fract();
                let a = u * 11. + t * 3.;
                let h = u * (1. - u);
                let point = origin.lerp(staff, u)
                    + h * Vec3::new(a.cos() * 4., 11. + a.sin() * 4., a.sin() * 3.);
                add(glow(point, water * (0.4 + 2. * h), 0.22 + 0.31 * h));
            }
        }
        if f.repairing {
            for i in 0..12 {
                let u = (t * 3. + 0.19 * rand(i + 3)).fract();
                let at = Vec3::new(0.76, 3.53, 5.32)
                    + u * Vec3::new(rand(i + 4) - 0.5, 1.06 - u * 1.26, rand(i + 9) - 0.5);
                add(glow(ship.transform_point3(at), gold * (1. - u), 0.12));
            }
        }
    }
    for v in p.neighbors {
        let at = xyz(v.pos, f.wave(v.pos) + 10.6);
        let answer = if p.signal_tag == v.tag {
            p.act.horn * 1.24
        } else {
            0.
        };
        let tint = if v.linked { gold } else { water };
        add(flare(
            at,
            tint * (answer + if v.linked { 1.32 } else { 0.43 }),
            3.4,
        ));
        if v.linked {
            let from = f.ship.xyz() + Vec3::Y * 10.;
            for i in 0..60 {
                let k = (i as f32 / 60. + t * 0.15).fract();
                let path = from.lerp(at, k) + Vec3::Y * (k * (1. - k) * 18.);
                add(glow(path, water.lerp(gold, k) * 0.54, 0.22 + k * 0.29));
            }
        }
    }
    for i in 0..50u32 {
        let s = rand(i) * std::f32::consts::TAU;
        let k = rand(i + 534);
        let center = xyz(p.chart.islands[(i as usize / 10) % 5].pos, 0.);
        let a = s + t * (0.12 + 0.05 * k);
        let at = center + Vec3::new(45. * a.sin(), 16. + k * 17. + 3. * a.sin(), 35. * a.cos());
        let light = 0.085 + 0.37 * k;
        add(sprite(
            at,
            2,
            Vec4::new(light * 0.91, light, light * 1.3, 0.94),
            1.05,
            0.71,
            a.cos() * 0.54,
            i as f32,
        ));
    }
    let speed = (f.ship.speed / 9.).clamp(0., 1.);
    let tank = (760. * speed) as u32;
    for i in 0..tank {
        let r = rand(i + 35);
        let age = (t * (0.57 + r * 0.85) + rand(i) * 6.).fract();
        let sign = if i % 2 == 0 { -1. } else { 1. };
        let x = sign * (1.24 + 0.84 * rand(i + 38) + age * (1.22 + rand(i + 24) * 2.34));
        let z = -4.5 + r * 9.5 + age * (5. + speed * 7.6);
        let mut pos = ship.transform_point3(Vec3::new(x, 0., z));
        let h = age * (1. - age) * 4.;
        pos.y = f.wave(pos.xz()) + 0.17 + h * rand(i + 135) * speed * 1.22;
        let size = 0.03 + rand(i + 48) * 0.084;
        let a = 0.36 * (1. - age) * speed;
        add(sprite(
            pos,
            3,
            Vec4::new(0.59 * a, 0.89 * a, 1.1 * a, a),
            size,
            size * 1.78,
            sign * 0.61,
            r,
        ));
    }
    for i in 0..390 {
        let q = rand(i + 61);
        let age = (q + t * 0.16).fract();
        let d = 4. + age * 31.;
        let x = (rand(i + 25) - 0.5) * (1.8 + d * 0.48);
        let mut pos = ship.transform_point3(Vec3::new(x, 0., d));
        pos.y = f.wave(pos.xz()) + 0.23 + rand(i + 15) * 0.23;
        let a = speed * (1. - age) * rand(i + 87);
        add(glow(pos, water * a * 0.41, 0.039 + rand(i + 285) * 0.093));
    }
    for shot in &f.shots {
        let head = Vec3::from_array(shot.p);
        let axis = Vec3::from_array(shot.v).normalize_or_zero();
        let c = if shot.hostile {
            Vec3::new(5., 0.78, 0.07)
        } else {
            gold
        };
        add(flare(head, c, 1.1));
        add(glow(head, c * 1.3, 1.45));
        for k in 0..12 {
            let j = k as f32;
            add(glow(
                head - axis * (j * 0.39),
                c * (0.74 - 0.061 * j),
                0.29 + j * 0.025,
            ));
        }
    }
    for e in f.events.iter().rev() {
        let a = (t - e.time).max(0.);
        let v = Vec3::from_array(e.p);
        if e.kind == EventKind::Bank {
            let start = ship.transform_point3(Vec3::new(0., 4.13, 6.42));
            for j in 0..60 {
                let u = a * 0.75 - rand(j + 317) * 0.32;
                if !(0.0..1.).contains(&u) {
                    continue;
                }
                let phase = (t * 1.72 + rand(j + 31)) * std::f32::consts::TAU;
                let h = u * (1. - u);
                let arc = Vec3::new(
                    4.1 * phase.cos(),
                    94. + 5.7 * phase.sin(),
                    4.7 * phase.sin(),
                ) * h;
                let pos = start.lerp(beacon, u) + arc;
                add(glow(
                    pos,
                    water.lerp(gold, u) * 1.47,
                    0.31 + rand(j + 17) * 0.51,
                ));
            }
        } else if e.kind == EventKind::Collect && a < 1. {
            let end = lantern(e.value.clamp(1, 4) as usize - 1);
            let staff = ship.transform_point3(Vec3::new(1.48, 4.94, 5.54));
            for j in 0..18 {
                let u = (a * 1.4 - j as f32 * 0.022).clamp(0., 1.);
                let pos = staff.lerp(end, u) + Vec3::Y * 3.44 * u * (1. - u);
                add(glow(pos, water.lerp(gold, u) * (1. - a), 0.28));
            }
        }
        let axis = Vec3::from_array(e.dir).normalize_or_zero();
        let crash = matches!(e.kind, EventKind::Sunk | EventKind::EnemySunk);
        let cannon = matches!(e.kind, EventKind::Cannon | EventKind::EnemyCannon);
        let splash = e.kind == EventKind::Splash;
        let magic = matches!(e.kind, EventKind::Collect | EventKind::Bank);
        if !(cannon
            || crash
            || splash
            || magic
            || matches!(
                e.kind,
                EventKind::Ground | EventKind::HullHit | EventKind::EnemyHit
            ))
        {
            continue;
        }
        if !splash && a < 0.37 {
            let f = (1. - a / 0.37).powi(3);
            let c = if magic { water } else { gold };
            add(glow(v, c * f * 1.9, 8. + a * 8.));
            add(flare(v, c * 3.6 * f, 4.2));
        }
        if sprites && !magic {
            flipbooks(&mut add, e, a, axis, cannon, crash, splash, cam.night);
        }
        let count = if crash || magic {
            176
        } else if cannon {
            32
        } else {
            56
        };
        for i in 0..count {
            let k = i + e.seq.wrapping_mul(72) % 51200;
            let u = rand(k) * std::f32::consts::TAU;
            let r = rand(k + 38);
            let travel = Vec3::new(u.cos(), 0., u.sin()) * (1. + 4. * r);
            let rise = rand(k + 20);
            let v0 = if cannon {
                axis * (4. + 9. * r)
            } else {
                Vec3::ZERO
            };
            let gravity = if splash { 10.3 } else { 5.8 };
            let pos = v
                + (v0 + travel) * a
                + Vec3::Y * a * (2. + rise * if crash { 16. } else { 9. } - a * gravity);
            let alpha = (1. - a * (if cannon { 0.84 } else { 0.51 } + 0.41 * r)).max(0.);
            if alpha <= 0. {
                continue;
            }
            if magic {
                add(glow(
                    pos + Vec3::Y * (a * a * 7.),
                    water * alpha,
                    0.27 + r * 0.74,
                ));
            } else if splash {
                add(sprite(
                    pos,
                    3,
                    Vec4::new(0.61, 0.89, 1., 0.79) * alpha,
                    0.12 + r * 0.36,
                    0.72 + r * 0.8,
                    u.cos() * 0.37,
                    r,
                ));
            } else if i % 3 == 0 {
                add(glow(pos, gold * alpha, 0.19));
            } else {
                let color = if cannon {
                    Vec4::new(0.056, 0.052, 0.051, 0.126)
                } else {
                    Vec4::new(0.041, 0.036, 0.049, 0.43)
                };
                let size = (0.5 + r * 0.92 + a * 1.52) * if crash { 2. } else { 1. };
                add(sprite(
                    v + (v0 * 0.61 + travel * 0.58 + Vec3::Y * (rise + 1.5)) * a,
                    1,
                    color * alpha,
                    size,
                    size,
                    u,
                    r,
                ));
            }
        }
    }
    let count = if p.stress {
        16384
    } else {
        (4500. * f.storm) as u32
    };
    let wind = p.chart.wind(t) * 6.4;
    let tilt = cam.side.dot(xyz(wind, 0.)) * (1. / 25.);
    for i in 0..count {
        let id = i * 5;
        let x = (rand(id) * 68. + t * wind.x).rem_euclid(68.) - 34.;
        let z = (rand(id + 1) * 68. + t * wind.y).rem_euclid(68.) - 34.;
        let y = (rand(id + 2) * 44. - t * (22. + rand(id + 3) * 4.)).rem_euclid(44.) - 17.;
        let pos = cam.eye + Vec3::new(x, y, z);
        let a = 0.23 * (1. - (x * x + z * z) * 0.00083).max(0.);
        add(sprite(
            pos,
            6,
            Vec4::new(0.31, 0.45, 0.61, 0.47) * a,
            0.017,
            0.29 + rand(id + 4) * 0.23,
            tilt,
            0.,
        ));
    }
}

/// The pak's flipbooks over a cannon shot, a hit, a wreck or a splash: a muzzle flash and drifting
/// billows, a blast, or a spout of water. The procedural sparks and puffs still fly around them.
#[allow(clippy::too_many_arguments)]
fn flipbooks(
    add: &mut impl FnMut(Puff),
    e: &chart::Event,
    a: f32,
    axis: Vec3,
    cannon: bool,
    crash: bool,
    splash: bool,
    night: f32,
) {
    let v = Vec3::from_array(e.p);
    let seed = e.seq.wrapping_mul(97) % 51200;
    let light = 1. - 0.62 * night;
    if splash {
        for j in 0..2u32 {
            let r = rand(seed + j + 700);
            let life = 1.0 + 0.3 * r;
            let u = a / life - 0.12 * j as f32;
            if !(0.0..1.).contains(&u) {
                continue;
            }
            let size = (2.2 + 1.3 * r) * if j == 0 { 1. } else { 0.7 };
            let side = Vec3::new(r - 0.5, 0., rand(seed + j + 710) - 0.5) * 1.4;
            add(sprite(
                v + side + Vec3::Y * (size * 0.86),
                8,
                Vec4::new(0.72 * light, 0.88 * light, 1.0 * light, 0.92),
                size,
                size,
                0.,
                u,
            ));
        }
        return;
    }
    let gold = Vec3::new(3.35, 1.31, 0.35);
    if cannon && a < 0.2 {
        let u = a / 0.2;
        add(sprite(
            v + axis * 0.9,
            10,
            (gold * 0.6 * (1. - u * u)).extend(0.),
            1.8,
            1.8,
            rand(seed + 720) * std::f32::consts::TAU,
            u,
        ));
    }
    if !cannon && a < 0.9 {
        let size = if crash { 5.5 } else { 2.4 };
        add(sprite(
            v + Vec3::Y * (size * 0.3),
            9,
            Vec4::new(0.9, 0.62, 0.42, 0.25),
            size,
            size,
            rand(seed + 730) * std::f32::consts::TAU,
            a / 0.9,
        ));
    }
    let billows = if crash { 6 } else { 3 };
    for j in 0..billows {
        let r = rand(seed + j + 740);
        let life = 1.9 + 0.7 * r;
        let u = a / life - 0.05 * j as f32;
        if !(0.0..1.).contains(&u) {
            continue;
        }
        let k = j as f32;
        let drift = if cannon {
            axis * (1.3 + 1.9 * k + 2.6 * u)
        } else {
            Vec3::new(r - 0.5, 0., rand(seed + j + 750) - 0.5) * (2. + 3. * u)
        };
        let size = (1.25 + 0.35 * k) * (1. + 1.1 * u.sqrt()) * if crash { 1.8 } else { 1. };
        let fade = 1. - u * u;
        add(sprite(
            v + drift + Vec3::Y * (0.5 + 0.35 * k + 2.6 * u),
            7,
            Vec4::new(0.2 * light, 0.193 * light, 0.186 * light, 0.42) * fade * 0.62,
            size,
            size,
            r * std::f32::consts::TAU,
            u,
        ));
    }
}
