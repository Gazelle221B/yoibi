use std::io::Cursor;
pub fn atlas() -> (u32, u32, Vec<u8>) {
    unpack(include_bytes!("../assets/compass.png"))
}
pub fn unpack(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    decode(bytes, false).expect("embedded RGB atlas")
}
pub fn painting(bytes: &[u8]) -> Option<Vec<u8>> {
    Some(decode(bytes, true)?.2)
}
fn decode(bytes: &[u8], square: bool) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().ok()?;
    if square && (reader.info().width, reader.info().height) != (1024, 1024) {
        return None;
    }
    if reader.info().bit_depth != png::BitDepth::Eight {
        return None;
    }
    let mut bytes = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut bytes).ok()?;
    let data = match info.color_type {
        png::ColorType::Rgb => bytes
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Rgba => bytes,
        _ => return None,
    };
    Some((info.width, info.height, data))
}
/// Filterable, periodic random lattice for sea normals and the weather volume.
/// Red and green noise fields are unrelated. Blue stores a billow field; alpha
/// stores a second independent wave octave. Evaluated once.
pub fn noise(n: usize) -> Vec<u8> {
    fn hash(x: u32, y: u32, k: u32) -> f32 {
        let mut h =
            (x.wrapping_mul(0x8da6b343) ^ y.wrapping_mul(0xd8163841) ^ k).wrapping_mul(0x85ebca6b);
        h ^= h >> 16;
        h = h.wrapping_mul(0x7feb352d);
        h ^= h >> 15;
        (h >> 8) as f32 / 16777216.
    }
    fn noise(x: f32, y: f32, s: u32, k: u32) -> f32 {
        let a = x as u32;
        let b = y as u32;
        let t = x.fract();
        let u = y.fract();
        let t = t * t * (3. - 2. * t);
        let u = u * u * (3. - 2. * u);
        let v = |dx, dy| hash((a + dx) % s, (b + dy) % s, k);
        let mix = |a, b, k| a + (b - a) * k;
        mix(mix(v(0, 0), v(1, 0), t), mix(v(0, 1), v(1, 1), t), u)
    }
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let a = x as f32 / n as f32;
            let b = y as f32 / n as f32;
            let mut d = 0.;
            let mut h = 0.;
            for (i, w) in [0.475, 0.26, 0.15, 0.08, 0.035].into_iter().enumerate() {
                let s = 16 << i;
                let f = s as f32;
                d += noise(a * f, b * f, s, 928375 + i as u32) * w;
                h += noise(a * f, b * f, s, 19347 + i as u32) * w;
            }
            let col = |v: f32| (v * 255. + 0.5) as u8;
            out.extend_from_slice(&[
                col(hash(x as u32, y as u32, 901)),
                col(hash(x as u32, y as u32, 2584)),
                col(d),
                col(h),
            ]);
        }
    }
    out
}
