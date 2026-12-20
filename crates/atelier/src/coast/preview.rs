//! Offline contact sheets, so the models can be judged without the renderer.
use crate::{LIGHT, Mesh};
use chart::ISLANDS;
use glam::{Mat4, Vec3, Vec4, vec3};
use std::path::Path;

const SUN: Vec3 = Vec3::new(-0.62, 0.42, -0.66);

struct Canvas {
    w: usize,
    h: usize,
    rgb: Vec<Vec3>,
    depth: Vec<f32>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            rgb: vec![Vec3::ZERO; w * h],
            depth: vec![f32::MAX; w * h],
        }
    }
    /// Scan one clip-space triangle, handing covered pixels and weights to `shade`.
    fn fill(&mut self, t: [Vec4; 3], mut shade: impl FnMut([f32; 3], f32) -> Vec3) {
        if t.iter().any(|v| v.w < 0.3) {
            return;
        }
        let s = t.map(|v| {
            vec3(
                (v.x / v.w * 0.5 + 0.5) * self.w as f32,
                (0.5 - v.y / v.w * 0.5) * self.h as f32,
                v.z / v.w,
            )
        });
        let edge =
            |a: Vec3, b: Vec3, x: f32, y: f32| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
        let area = edge(s[0], s[1], s[2].x, s[2].y);
        if area.abs() < 1e-6 {
            return;
        }
        let lo = s[0].min(s[1]).min(s[2]).max(Vec3::ZERO);
        let hi = s[0].max(s[1]).max(s[2]);
        let (x1, y1) = (
            (hi.x as usize + 1).min(self.w),
            (hi.y as usize + 1).min(self.h),
        );
        if hi.x < 0.0 || hi.y < 0.0 {
            return;
        }
        for y in lo.y as usize..y1 {
            for x in lo.x as usize..x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let w = [
                    edge(s[1], s[2], px, py),
                    edge(s[2], s[0], px, py),
                    edge(s[0], s[1], px, py),
                ]
                .map(|e| e / area);
                if w.iter().any(|w| *w < 0.0) {
                    continue;
                }
                let z = w[0] * s[0].z + w[1] * s[1].z + w[2] * s[2].z;
                let i = y * self.w + x;
                if z < self.depth[i] && z > 0.0 {
                    self.depth[i] = z;
                    self.rgb[i] = shade(w, z);
                }
            }
        }
    }
    fn paste(&mut self, o: &Canvas, x: usize, y: usize) {
        for r in 0..o.h {
            self.rgb[(y + r) * self.w + x..][..o.w].copy_from_slice(&o.rgb[r * o.w..][..o.w]);
        }
    }
}

fn sky(d: Vec3) -> Vec3 {
    let up = d.y.max(0.0);
    let warm = vec3(1.0, 0.56, 0.3).lerp(vec3(0.24, 0.32, 0.52), up.powf(0.5));
    warm * 0.8 + vec3(1.0, 0.6, 0.3) * d.dot(SUN.normalize()).max(0.0).powi(24) * 0.9
}

/// Rasterise meshes at their world offsets with a shadowed low sun.
fn view(
    w: usize,
    h: usize,
    scene: &[(&Mesh, Vec3)],
    eye: Vec3,
    to: Vec3,
    fov: f32,
    reach: f32,
) -> Canvas {
    let (w, h) = (w * 2, h * 2);
    let sun = SUN.normalize();
    let look = Mat4::look_at_rh(eye, to, Vec3::Y);
    let cam = Mat4::perspective_rh(fov.to_radians(), w as f32 / h as f32, 0.5, 4000.0) * look;
    let mid = eye.lerp(to, 0.8).with_y(10.0);
    let light = Mat4::orthographic_rh(-reach, reach, -reach, reach, 0.1, reach * 6.0)
        * Mat4::look_at_rh(mid + sun * reach * 3.0, mid, Vec3::Y);
    let mut shadow = Canvas::new(2048, 2048);
    let corners = |m: &Mesh, t: &[u32], o: Vec3| {
        [0, 1, 2].map(|i| Vec3::from(m.vertices[t[i] as usize].pos) + o)
    };
    for (m, o) in scene {
        for t in m.indices.as_chunks::<3>().0 {
            shadow.fill(corners(m, t, *o).map(|p| light * p.extend(1.0)), |_, _| {
                Vec3::ZERO
            });
        }
    }
    let lit = |p: Vec3| {
        let q = light.project_point3(p);
        let (x, y) = ((q.x * 0.5 + 0.5) * 2048.0, (0.5 - q.y * 0.5) * 2048.0);
        if !(0.0..2047.0).contains(&x) || !(0.0..2047.0).contains(&y) {
            return 1.0;
        }
        let bias = 0.5 / (reach * 6.0);
        ((q.z - bias) < shadow.depth[y as usize * 2048 + x as usize]) as u8 as f32
    };
    let mut c = Canvas::new(w, h);
    let back = cam.inverse();
    for y in 0..h {
        for x in 0..w {
            let ndc = vec3(
                x as f32 / w as f32 * 2.0 - 1.0,
                1.0 - y as f32 / h as f32 * 2.0,
                0.5,
            );
            let d = (back.project_point3(ndc) - eye).normalize();
            let i = y * w + x;
            c.rgb[i] = sky(d);
            if d.y < -0.002 {
                let p = eye + d * (eye.y / -d.y);
                let q = cam.project_point3(p);
                c.depth[i] = q.z;
                let far = 1.0 - (-p.distance(eye) / 500.0).exp();
                let glint = sky(vec3(d.x, -d.y, d.z)) * 0.4;
                c.rgb[i] = ((vec3(0.02, 0.16, 0.19) + glint) * (0.6 + 0.4 * lit(p)))
                    .lerp(sky(d.with_y(0.0)), far);
            }
        }
    }
    for (m, o) in scene {
        for t in m.indices.as_chunks::<3>().0 {
            let p = corners(m, t, *o);
            let v = [0, 1, 2].map(|i| m.vertices[t[i] as usize]);
            let clip = p.map(|p| cam * p.extend(1.0));
            let iw = clip.map(|c| 1.0 / c.w);
            c.fill(clip, |b, _| {
                let k = [b[0] * iw[0], b[1] * iw[1], b[2] * iw[2]];
                let s = k[0] + k[1] + k[2];
                let k = k.map(|k| k / s);
                let mix = |f: &dyn Fn(usize) -> Vec3| f(0) * k[0] + f(1) * k[1] + f(2) * k[2];
                let at = mix(&|i| p[i]);
                let n = mix(&|i| Vec3::from([0, 1, 2].map(|j| v[i].normal[j] as f32)))
                    .normalize_or(Vec3::Y);
                let rgb = mix(&|i| {
                    Vec3::from([0, 1, 2].map(|j| (v[i].rgba[j] as f32 / 255.0).powf(2.2)))
                });
                if v[0].rgba[3] == LIGHT {
                    return rgb * (1.0 + v[0].attr[2] * 0.6);
                }
                let sunlit = n.dot(sun).max(0.0) * lit(at + n * 0.15);
                let hemi = vec3(0.16, 0.14, 0.17).lerp(vec3(0.3, 0.4, 0.58), n.y * 0.5 + 0.5);
                let fill = n.dot((eye - at).normalize()).max(0.0) * 0.16;
                let c = rgb * (hemi + fill + vec3(3.0, 2.0, 1.2) * sunlit);
                let d = at - eye;
                c.lerp(
                    sky(d.normalize().with_y(0.02)),
                    1.0 - (-d.length() / 1100.0).exp(),
                )
            });
        }
    }
    let mut small = Canvas::new(w / 2, h / 2);
    for y in 0..h / 2 {
        for x in 0..w / 2 {
            let i = y * 2 * w + x * 2;
            let tone = |v: Vec3| {
                let v = v * 0.62;
                (v * (v * 2.51 + 0.03)) / (v * (v * 2.43 + 0.59) + 0.14)
            };
            small.rgb[y * w / 2 + x] =
                (tone(c.rgb[i]) + tone(c.rgb[i + 1]) + tone(c.rgb[i + w]) + tone(c.rgb[i + w + 1]))
                    * 0.25;
        }
    }
    small
}

/// PNG with stored (uncompressed) deflate blocks.
fn save(c: &Canvas, path: &Path) {
    let mut raw = vec![];
    for row in c.rgb.chunks_exact(c.w) {
        raw.push(0);
        raw.extend(row.iter().flat_map(|v| {
            v.to_array()
                .map(|f| (f.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8)
        }));
    }
    let mut z = vec![0x78, 1];
    let count = raw.len().div_ceil(65_535);
    for (i, b) in raw.chunks(65_535).enumerate() {
        z.push((i + 1 == count) as u8);
        z.extend((b.len() as u16).to_le_bytes());
        z.extend((!(b.len() as u16)).to_le_bytes());
        z.extend(b);
    }
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), v| {
        let a = (a + *v as u32) % 65_521;
        (a, (b + a) % 65_521)
    });
    z.extend((b << 16 | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = vec![];
    head.extend((c.w as u32).to_be_bytes());
    head.extend((c.h as u32).to_be_bytes());
    head.extend([8, 2, 0, 0, 0]);
    for (tag, body) in [(b"IHDR", head), (b"IDAT", z), (b"IEND", vec![])] {
        out.extend((body.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend(tag);
        out.extend(body);
        let crc = out[start..].iter().fold(!0u32, |mut c, b| {
            c ^= *b as u32;
            for _ in 0..8 {
                c = c >> 1 ^ (0xedb8_8320 & (c & 1).wrapping_neg());
            }
            c
        });
        out.extend((!crc).to_be_bytes());
    }
    std::fs::write(path, out).unwrap();
}

pub fn sheets(dir: &Path, fleet: &[[Mesh; 3]]) {
    let only = std::env::var("COAST_ONLY").unwrap_or_default();
    let want = |name: &str| only.is_empty() || only.split(',').any(|o| o == name);
    let place = |i: usize| chart::xyz(ISLANDS[i].pos, 0.0);
    std::thread::scope(|s| {
        if want("opening") {
            s.spawn(|| {
                let scene: Vec<_> = (0..ISLANDS.len())
                    .map(|i| {
                        let d = place(i).length();
                        (
                            &fleet[i][if d < 260.0 {
                                0
                            } else if d < 600.0 {
                                1
                            } else {
                                2
                            }],
                            place(i),
                        )
                    })
                    .collect();
                let eye = vec3(4.0, 6.2, -5.0);
                save(
                    &view(
                        1600,
                        900,
                        &scene,
                        eye,
                        eye + vec3(0.0, 0.06, -1.0) * 120.0,
                        58.0,
                        170.0,
                    ),
                    &dir.join("opening.png"),
                );
            });
        }
        for (i, lods) in fleet.iter().enumerate() {
            if !want(&i.to_string()) {
                continue;
            }
            s.spawn(move || {
                let (r, h, turn) = if i < ISLANDS.len() {
                    (
                        ISLANDS[i].radius,
                        ISLANDS[i].height.max(ISLANDS[i].radius * 0.9),
                        super::islands::plan(i).frame(),
                    )
                } else {
                    (7.5, 10.0, glam::Affine3A::from_rotation_y(0.4))
                };
                let shot = |m: &Mesh, w, h2, yaw: f32, up: f32, far: f32| {
                    let d = turn.transform_vector3(vec3(yaw.sin(), 0.0, yaw.cos()));
                    let eye = d * (r * far).max(h * far * 0.8) + Vec3::Y * up;
                    view(
                        w,
                        h2,
                        &[(m, Vec3::ZERO)],
                        eye,
                        Vec3::Y * h * 0.46,
                        40.0,
                        r * 1.5,
                    )
                };
                let mut sheet = Canvas::new(1600, 1200);
                sheet.paste(&shot(&lods[0], 1600, 800, 0.0, h * 0.2 + 3.0, 2.6), 0, 0);
                sheet.paste(&shot(&lods[0], 534, 400, 1.9, h * 0.5 + 4.0, 3.0), 0, 800);
                sheet.paste(&shot(&lods[1], 533, 400, 0.0, h * 0.2 + 3.0, 3.0), 534, 800);
                sheet.paste(
                    &shot(&lods[2], 533, 400, 0.0, h * 0.2 + 3.0, 3.0),
                    1067,
                    800,
                );
                save(&sheet, &dir.join(format!("{i:02}.png")));
            });
        }
        if want("passing") {
            s.spawn(|| {
                let scene = [
                    (&fleet[0][0], place(0)),
                    (&fleet[1][0], place(1)),
                    (&fleet[4][1], place(4)),
                ];
                let eye = vec3(22.0, 7.0, -84.0);
                save(
                    &view(
                        1600,
                        900,
                        &scene,
                        eye,
                        place(1) + Vec3::Y * 17.0,
                        50.0,
                        75.0,
                    ),
                    &dir.join("passing.png"),
                );
            });
        }
        if want("harbour") {
            s.spawn(|| {
                let turn = super::islands::plan(0).frame();
                let p = |x, y, z| turn.transform_point3(vec3(x, y, z));
                let m = &fleet[0][0];
                save(
                    &view(
                        1600,
                        900,
                        &[(m, Vec3::ZERO)],
                        p(14.0, 7.0, 34.0),
                        p(0.0, 7.0, 4.0),
                        48.0,
                        45.0,
                    ),
                    &dir.join("harbour.png"),
                );
                let lamp = super::beacon();
                save(
                    &view(
                        1000,
                        900,
                        &[(m, Vec3::ZERO)],
                        lamp + turn.transform_vector3(vec3(5.0, 1.0, 14.0)),
                        lamp - Vec3::Y * 1.5,
                        45.0,
                        45.0,
                    ),
                    &dir.join("lamp.png"),
                );
            });
        }
    });
}
