//! Locate a visible Web Mercator map using a public-domain coastline mask.

const SIDE: usize = 512;
const LAND: &[u8; SIDE * SIDE / 8] = include_bytes!("../data/worldmask.bin");
use serde_json::{json, Value};

pub struct Frame<'a> {
    pub rgb: &'a [u8],
    pub w: usize,
    pub h: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub world: f64,
    pub x0: f64,
    pub y0: f64,
    pub width: f64,
    pub score: f64,
    pub error_px: f64,
}

impl Fit {
    pub fn pixel(&self, lat: f64, lon: f64) -> (f64, f64) {
        let sin = lat.clamp(-85.0, 85.0).to_radians().sin();
        let x = (lon + 180.0) / 360.0;
        let y = 0.5 - ((1.0 + sin) / (1.0 - sin)).ln() / (4.0 * std::f64::consts::PI);
        let raw_x = self.x0 + x * self.world;
        let screen_x = raw_x + ((self.width / 2.0 - raw_x) / self.world).round() * self.world;
        (screen_x, self.y0 + y * self.world)
    }

    #[cfg(test)]
    pub fn place(&self, x: f64, y: f64) -> (f64, f64) {
        let lon = (x - self.x0) / self.world * 360.0 - 180.0;
        let n = std::f64::consts::PI * (1.0 - 2.0 * (y - self.y0) / self.world);
        (n.sinh().atan().to_degrees(), (lon + 180.0).rem_euclid(360.0) - 180.0)
    }

    pub fn km_per_px(&self, lat: f64) -> f64 {
        40_075.017 * lat.to_radians().cos() / self.world
    }
}

fn land_at(x: usize, y: usize) -> bool {
    let bit = y * SIDE + x;
    LAND[bit / 8] & (1 << (bit % 8)) != 0
}

fn water_color(frame: &Frame<'_>) -> Option<[u8; 3]> {
    if frame.w < 100 || frame.h < 80 || frame.rgb.len() != frame.w * frame.h * 3 { return None; }
    let mut bins = std::collections::HashMap::<u16, (usize, [usize; 3])>::new();
    for y in (8..frame.h.saturating_sub(8)).step_by(4) {
        for x in (8..frame.w.saturating_sub(8)).step_by(4) {
            let p = &frame.rgb[(y * frame.w + x) * 3..][..3];
            let key = ((p[0] as u16 >> 3) << 10) | ((p[1] as u16 >> 3) << 5) | (p[2] as u16 >> 3);
            let entry = bins.entry(key).or_insert((0, [0; 3]));
            entry.0 += 1;
            for (sum, channel) in entry.1.iter_mut().zip(p) { *sum += *channel as usize; }
        }
    }
    let (_, (count, sums)) = bins.into_iter().max_by_key(|(_, (count, _))| *count)?;
    if count < (frame.w * frame.h / 16) / 8 { return None; }
    Some(sums.map(|sum| (sum / count) as u8))
}

fn evaluate(frame: &Frame<'_>, water: [u8; 3], world: f64, x0: f64, y0: f64, rows: usize, cols: usize) -> f64 {
    let (mut land_n, mut water_n, mut land_ok, mut water_ok) = (0usize, 0usize, 0usize, 0usize);
    for iy in 0..rows {
        let y = (iy as f64 + 0.53) * frame.h as f64 / rows as f64;
        let my = ((y - y0) / world * SIDE as f64).floor() as isize;
        if !(0..SIDE as isize).contains(&my) { continue; }
        for ix in 0..cols {
            let x = (ix as f64 + 0.41) * frame.w as f64 / cols as f64;
            let mx = (((x - x0) / world * SIDE as f64).floor() as isize).rem_euclid(SIDE as isize) as usize;
            let expected_land = land_at(mx, my as usize);
            let p = &frame.rgb[((y as usize) * frame.w + x as usize) * 3..][..3];
            let distance = p.iter().zip(water).map(|(a, b)| (*a as i32 - b as i32).pow(2)).sum::<i32>();
            let seen_water = distance < 45 * 45;
            if expected_land { land_n += 1; land_ok += (!seen_water) as usize; }
            else { water_n += 1; water_ok += seen_water as usize; }
        }
    }
    let samples = rows * cols;
    if land_n < samples / 12 || water_n < samples / 12 || land_n + water_n < samples * 3 / 4 { return 0.0; }
    0.5 * (land_ok as f64 / land_n as f64 + water_ok as f64 / water_n as f64)
}

fn score(frame: &Frame<'_>, water: [u8; 3], fit: &Fit) -> f64 {
    evaluate(frame, water, fit.world, fit.x0, fit.y0, 17, 23)
}

/// Fit a wide map. Refuse images without enough coast detail.
pub fn find(frame: &Frame<'_>, near: Option<&Fit>) -> Option<Fit> {
    if let Some(before) = near { return follow(frame, before, (frame.w as f64 / 2.0, frame.h as f64 / 2.0)); }
    let water = water_color(frame)?;
    let mut candidates = Vec::new();
    let mut world = 256.0;
    while world <= (frame.w.max(frame.h) * 8) as f64 {
        let step = (world / 32.0).max(8.0);
        let mut local: Vec<Fit> = Vec::new();
        let mut x0 = -world;
        while x0 <= frame.w as f64 {
            let mut y0 = -world;
            while y0 <= frame.h as f64 {
                let agreement = evaluate(frame, water, world, x0, y0, 9, 13);
                if agreement > 0.65 {
                    local.push(Fit { world, x0, y0, width: frame.w as f64, score: agreement, error_px: step });
                }
                y0 += step;
            }
            x0 += step;
        }
        local.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut kept = 0;
        for fit in local {
            if candidates.iter().filter(|other: &&Fit| (other.world / fit.world - 1.0).abs() < 0.01)
                .all(|other| (other.x0 - fit.x0).abs() > step * 1.5 || (other.y0 - fit.y0).abs() > step * 1.5) {
                candidates.push(fit);
                kept += 1;
            }
            if kept >= 60 { break; }
        }
        world *= 2.0_f64.powf(0.25);
    }
    for fit in &mut candidates { fit.score = score(frame, water, fit); }
    candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
    candidates.truncate(50);
    let mut best: Option<Fit> = None;
    for mut fit in candidates {
        fit.score = score(frame, water, &fit);
        let mut scale_step = fit.world * 0.055;
        let mut offset_step = fit.error_px;
        for _ in 0..7 {
            let old = fit;
            for dw in [-scale_step, 0.0, scale_step] {
                for dx in [-offset_step, 0.0, offset_step] {
                    for dy in [-offset_step, 0.0, offset_step] {
                        let trial = Fit { world: old.world + dw, x0: old.x0 + dx, y0: old.y0 + dy, ..old };
                        let agreement = score(frame, water, &trial);
                        if agreement > fit.score { fit = Fit { score: agreement, ..trial }; }
                    }
                }
            }
            scale_step *= 0.5;
            offset_step *= 0.5;
        }
        fit.error_px = offset_step;
        if best.is_none_or(|old| fit.score > old.score) { best = Some(fit); }
    }
    best.filter(|fit| fit.score >= if fit.world >= 2_000.0 { 0.94 } else { 0.85 })
}

/// Refit after a zoom at `anchor`; return None when the scene is ambiguous.
pub fn follow(frame: &Frame<'_>, before: &Fit, anchor: (f64, f64)) -> Option<Fit> {
    let water = water_color(frame)?;
    let mut best: Option<Fit> = None;
    for factor in [0.25, 0.5, 1.0, 2.0, 4.0, 8.0] {
        let world = before.world * factor;
        let x0 = anchor.0 - (anchor.0 - before.x0) * factor;
        let y0 = anchor.1 - (anchor.1 - before.y0) * factor;
        let score = evaluate(frame, water, world, x0, y0, 17, 23);
        if best.is_none_or(|fit| score > fit.score) {
            best = Some(Fit { world, x0, y0, width: frame.w as f64, score, error_px: before.error_px * factor });
        }
    }
    best.filter(|fit| fit.score >= if fit.world >= 2_000.0 { 0.94 } else { 0.85 })
}

/// Project a location onto a visible map rectangle on the primary monitor.
/// This reads pixels only. The caller decides whether to click the result.
#[cfg(windows)]
pub fn project(args: &Value) -> Result<Value, String> {
    let number = |key: &str| args.get(key).and_then(Value::as_f64).ok_or_else(|| format!("{} is required", key));
    let (x1, y1, x2, y2) = (number("x1")?, number("y1")?, number("x2")?, number("y2")?);
    let (lat, lon) = (number("lat")?, number("lon")?);
    if !(0.0..=1.0).contains(&x1) || !(0.0..=1.0).contains(&y1)
        || !(0.0..=1.0).contains(&x2) || !(0.0..=1.0).contains(&y2)
        || x2 - x1 < 0.08 || y2 - y1 < 0.08 || !(-85.0..=85.0).contains(&lat)
        || !(-180.0..=180.0).contains(&lon) {
        return Err("Give a visible map rectangle and valid latitude/longitude.".into());
    }
    let (ox, oy, sw, sh) = crate::desktop::primary_monitor_px();
    let (left, top) = (ox + (x1 * sw as f64).round() as i32, oy + (y1 * sh as f64).round() as i32);
    let (width, height) = (((x2 - x1) * sw as f64).round() as i32, ((y2 - y1) * sh as f64).round() as i32);
    let (out_w, out_h) = (width.min(700).max(100), height.min(700).max(80));
    let bgra = crate::desktop::grab_screen(left, top, width, height, out_w, out_h)?;
    let rgb: Vec<u8> = bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    let frame = Frame { rgb: &rgb, w: out_w as usize, h: out_h as usize };
    let previous = args.get("fit").and_then(|v| Some(Fit {
        world: v.get("world")?.as_f64()?, x0: v.get("x0")?.as_f64()?,
        y0: v.get("y0")?.as_f64()?, width: out_w as f64,
        score: v.get("score")?.as_f64()?, error_px: v.get("errorPx")?.as_f64()?,
    })).filter(|fit| fit.world.is_finite() && (256.0..=20_000.0).contains(&fit.world)
        && fit.x0.is_finite() && fit.y0.is_finite() && (0.0..=1.0).contains(&fit.score)
        && fit.error_px.is_finite() && (0.0..=100.0).contains(&fit.error_px));
    if args.get("fit").is_some() && previous.is_none() {
        return Err("The previous map fit is invalid. Calibrate the visible map again.".into());
    }
    let fit = if let Some(old) = previous {
        let ax = args.get("anchorX").and_then(Value::as_f64).unwrap_or(0.5).clamp(0.0, 1.0) * out_w as f64;
        let ay = args.get("anchorY").and_then(Value::as_f64).unwrap_or(0.5).clamp(0.0, 1.0) * out_h as f64;
        follow(&frame, &old, (ax, ay))
    } else { find(&frame, None) }
    .ok_or_else(|| "Could not reliably calibrate this map. Show a wider coast view and try again.".to_string())?;
    let (px, py) = fit.pixel(lat, lon);
    if px < 0.0 || py < 0.0 || px >= out_w as f64 || py >= out_h as f64 {
        return Err("The requested location is outside this map view. Zoom out or pan toward it.".into());
    }
    Ok(json!({
        "x": x1 + px / out_w as f64 * (x2 - x1),
        "y": y1 + py / out_h as f64 * (y2 - y1),
        "agreement": fit.score,
        "approxKmPerPixel": fit.km_per_px(lat) * width as f64 / out_w as f64,
        "fit": {"world":fit.world,"x0":fit.x0,"y0":fit.y0,"score":fit.score,"errorPx":fit.error_px},
        "note": "Map projection only. Check the visible pin before submitting a guess."
    }))
}

#[cfg(not(windows))]
pub fn project(_args: &Value) -> Result<Value, String> {
    Err("Map calibration is available on Windows only.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(world: f64, x0: f64, y0: f64) -> Vec<u8> {
        let (w, h) = (576, 461);
        let mut rgb = vec![0; w * h * 3];
        for y in 0..h { for x in 0..w {
            let mx = (((x as f64 - x0) / world * SIDE as f64).floor() as isize).rem_euclid(SIDE as isize) as usize;
            let my = ((y as f64 - y0) / world * SIDE as f64).floor() as isize;
            let color = if (0..SIDE as isize).contains(&my) && land_at(mx, my as usize) { [120, 189, 152] } else { [86, 199, 218] };
            rgb[(y * w + x) * 3..(y * w + x) * 3 + 3].copy_from_slice(&color);
        }}
        rgb
    }

    #[test]
    fn world_map_is_located_and_places_project_back() {
        let rgb = example(512.0, 32.0, 4.0);
        let fit = find(&Frame { rgb: &rgb, w: 576, h: 461 }, None).unwrap();
        assert!((fit.world - 512.0).abs() < 2.0);
        assert!((fit.y0 - 4.0).abs() < 10.0);
        let (x, y) = fit.pixel(48.8566, 2.3522);
        let (lat, lon) = fit.place(x, y);
        assert!((lat - 48.8566).abs() < 0.01 && (lon - 2.3522).abs() < 0.01);
    }

    #[test]
    fn uniform_image_is_not_a_map() {
        let rgb = vec![40; 576 * 461 * 3];
        assert!(find(&Frame { rgb: &rgb, w: 576, h: 461 }, None).is_none());
    }

    #[test]
    #[ignore = "set PIP_GEO_TEST_PPM to an external map screenshot"]
    fn external_map_image() {
        let bytes = std::fs::read(std::env::var("PIP_GEO_TEST_PPM").unwrap()).unwrap();
        let lines = bytes.splitn(4, |b| *b == b'\n').collect::<Vec<_>>();
        assert_eq!(lines[0], b"P6");
        let dims = std::str::from_utf8(lines[1]).unwrap().split_whitespace()
            .map(|s| s.parse::<usize>().unwrap()).collect::<Vec<_>>();
        assert_eq!(lines[2], b"255");
        let fit = find(&Frame { rgb: lines[3], w: dims[0], h: dims[1] }, None);
        let frame = Frame { rgb: lines[3], w: dims[0], h: dims[1] };
        let water = water_color(&frame).unwrap();
        println!("water {water:?}");
        println!("{fit:?}");
        assert!(fit.is_some());
    }

    #[test]
    #[ignore = "set PIP_GEO_TEST_DIR to an external map screenshot collection"]
    fn external_map_collection() {
        let folder = std::path::PathBuf::from(std::env::var("PIP_GEO_TEST_DIR").unwrap());
        let mut accurate = 0usize;
        let mut false_positive = 0usize;
        let mut total = 0usize;
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "ppm") { continue; }
            let stem = path.file_stem().unwrap().to_string_lossy();
            if !["g_1", "g_2", "g_3", "g_4", "d_1", "d_3", "o_1", "o_2", "o_3"].iter().any(|prefix| stem.starts_with(prefix)) { continue; }
            let truth: Value = serde_json::from_slice(&std::fs::read(path.with_extension("json")).unwrap()).unwrap();
            let world = truth["truth"]["world"].as_f64().unwrap();
            let x0 = truth["truth"]["x0"].as_f64().unwrap();
            let y0 = truth["truth"]["y0"].as_f64().unwrap();
            let bytes = std::fs::read(&path).unwrap();
            let lines = bytes.splitn(4, |b| *b == b'\n').collect::<Vec<_>>();
            let dims = std::str::from_utf8(lines[1]).unwrap().split_whitespace().map(|s| s.parse::<usize>().unwrap()).collect::<Vec<_>>();
            let fit = find(&Frame { rgb: lines[3], w: dims[0], h: dims[1] }, None);
            let truth_fit = Fit { world, x0, y0, width: dims[0] as f64, score: 1.0, error_px: 0.0 };
            let error = fit.map(|f| {
                [(0.25, 0.25), (0.5, 0.5), (0.75, 0.75)].into_iter().map(|(fx, fy)| {
                    let (tx, ty) = (fx * dims[0] as f64, fy * dims[1] as f64);
                    let (lat, lon) = truth_fit.place(tx, ty);
                    let (px, py) = f.pixel(lat, lon);
                    (px - tx).hypot(py - ty)
                }).fold(0.0_f64, f64::max)
            }).unwrap_or(f64::INFINITY);
            let good = error < 12.0;
            accurate += good as usize;
            false_positive += (fit.is_some() && !good) as usize;
            total += 1;
            println!("{stem}: {good} error {error:.1} {fit:?}");
        }
        println!("accurate {accurate}/{total}");
        assert!(total >= 8);
        assert!(accurate * 4 >= total * 3);
        assert_eq!(false_positive, 0);
    }
}
