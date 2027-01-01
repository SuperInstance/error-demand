//! Minimal NVFP4 pack matching nvfp4-codec 0.1.0 MidpointUp, global scale 1.
//! Copied into this crate so the library stays independent.

const BLOCK: usize = 16;
const GRID: [f32; 8] = [0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0];
const MIDPOINTS: [f32; 7] = [0.25, 0.75, 1.25, 1.75, 2.5, 3.5, 5.0];

fn abs_bits(v: f32) -> u32 {
    v.to_bits() & 0x7fff_ffff
}

fn from_mag(mag_bits: u32) -> f32 {
    f32::from_bits(mag_bits)
}

fn is_nonfinite_bits(mag_bits: u32) -> bool {
    (mag_bits & 0x7f80_0000) == 0x7f80_0000
}

fn e2m1_decode(code: u8) -> f32 {
    let m = GRID[(code & 7) as usize];
    if code & 8 != 0 {
        -m
    } else {
        m
    }
}

fn e2m1_encode(v: f32) -> u8 {
    let sign = if v < 0.0 { 8u8 } else { 0u8 };
    let a = from_mag(abs_bits(v));
    let mut code = 7u8;
    for i in (0..7).rev() {
        if a < MIDPOINTS[i] {
            code = i as u8;
        }
    }
    sign | code
}

fn e4m3_decode(byte: u8) -> f32 {
    let mag = byte & 0x7f;
    let sign = ((byte as u32) & 0x80) << 24;
    let e = mag >> 3;
    let m = mag & 7;
    if mag == 0x7f {
        return f32::from_bits(sign | 0x7fc0_0000);
    }
    if e == 0 {
        if m == 0 {
            return f32::from_bits(sign);
        }
        let k = 7 - m.leading_zeros();
        let exp_field = k + 127 - 9;
        let frac = (m as u32) - (1u32 << k);
        let mant = frac << (23 - k);
        f32::from_bits(sign | (exp_field << 23) | mant)
    } else {
        f32::from_bits(sign | ((e as u32 + 120) << 23) | ((m as u32) << 20))
    }
}

fn e4m3_encode_mag(mag: u32) -> u8 {
    if mag >= 0x7f80_0000 {
        return if mag > 0x7f80_0000 { 0x7f } else { 0x7e };
    }
    if mag < (127 - 6) << 23 {
        if mag == 0 {
            return 0;
        }
        let e = (mag >> 23) as i32 - 127;
        let m24 = (mag & 0x007f_ffff) | 0x0080_0000;
        let shift = 14 - e;
        if shift >= 25 {
            return 0;
        }
        let base = m24 >> shift;
        let dropped = m24 & ((1u32 << shift) - 1);
        let half = 1u32 << (shift - 1);
        let n = if dropped > half || (dropped == half && (base & 1) == 1) {
            base + 1
        } else {
            base
        };
        return if n > 7 { 0x08 } else { n as u8 };
    }
    let efield = mag >> 23;
    let mant = mag & 0x007f_ffff;
    let r = mant >> 20;
    let dropped = mant & 0x000f_ffff;
    let half = 1u32 << 19;
    let (r, ef) = if dropped > half || (dropped == half && (r & 1) == 1) {
        let rr = r + 1;
        if rr == 8 {
            (0u32, efield + 1)
        } else {
            (rr, efield)
        }
    } else {
        (r, efield)
    };
    let be = ef as i32 - (127 - 7);
    if be > 15 {
        return 0x7e;
    }
    if be == 15 && r == 7 {
        return 0x7e;
    }
    if be < 1 {
        return 0x08;
    }
    ((be as u8) << 3) | r as u8
}

fn e4m3_encode_scale(amax_over6: f32) -> u8 {
    let mag = amax_over6.to_bits() & 0x7fff_ffff;
    if mag >= 0x7f80_0000 {
        return 0x7e;
    }
    e4m3_encode_mag(mag)
}

/// Quantize then dequantize one f32 row. Pads with zeros to a multiple of 16.
pub fn roundtrip(src: &[f32]) -> Result<Vec<f32>, &'static str> {
    let mut padded = src.to_vec();
    while padded.len() % BLOCK != 0 {
        padded.push(0.0);
    }
    if padded.is_empty() {
        return Err("empty pack");
    }
    for v in &padded {
        if is_nonfinite_bits(abs_bits(*v)) {
            return Err("non-finite pack value");
        }
    }
    let k = padded.len();
    let mut packed = vec![0u8; k / 2];
    let mut scales = vec![0f32; k / BLOCK];
    let kb = k / BLOCK;
    for b in 0..kb {
        let blk = &padded[b * BLOCK..b * BLOCK + BLOCK];
        let mut amax = 0u32;
        for w in blk {
            let m = abs_bits(*w);
            if m > amax {
                amax = m;
            }
        }
        let dec = if amax == 0 {
            1.0f32
        } else {
            let enc = e4m3_encode_scale(from_mag(amax) / 6.0);
            let d = e4m3_decode(enc);
            if d == 0.0 {
                e4m3_decode(1)
            } else {
                d
            }
        };
        scales[b] = dec;
        for (j, w) in blk.iter().enumerate() {
            let kk = b * BLOCK + j;
            let code = e2m1_encode(*w / dec);
            let by = kk / 2;
            if kk % 2 == 0 {
                packed[by] = (packed[by] & 0xf0) | code;
            } else {
                packed[by] = (packed[by] & 0x0f) | (code << 4);
            }
        }
    }
    let mut out = vec![0f32; k];
    for kk in 0..k {
        let byte = packed[kk / 2];
        let code = if kk % 2 == 0 { byte & 0x0f } else { byte >> 4 };
        out[kk] = e2m1_decode(code) * scales[kk / BLOCK];
    }
    out.truncate(src.len());
    Ok(out)
}
