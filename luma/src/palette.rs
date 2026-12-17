//! Color palettes derived from images or single colors.
//!
//! The renderer interpolates around a ring of colors by line direction. These
//! helpers turn a wallpaper into such a ring: the dominant colors are found with
//! a deterministic k-means in Oklab, lifted so lines stay visible on black, and
//! ordered by hue so neighboring entries blend smoothly.

use image::RgbaImage;

/// Typical palette length, matching the built-in presets.
pub const DEFAULT_COLOR_COUNT: usize = 6;

/// Upper bound for palettes from any source; the GPU ring accepts more, but
/// longer rings only add noise to the direction-based blend.
pub const MAX_COLORS: usize = 8;

const MAX_SAMPLES: u32 = 6400;
const KMEANS_ITERATIONS: usize = 16;
const NEUTRAL_CHROMA: f32 = 0.03;
const MIN_LIGHTNESS: f32 = 0.52;
const MAX_LIGHTNESS: f32 = 0.9;
const MIN_ACCENT_CHROMA: f32 = 0.09;
const DUPLICATE_DISTANCE: f32 = 0.05;

#[derive(Copy, Clone, Debug, PartialEq)]
struct Lab {
    l: f32,
    a: f32,
    b: f32,
}

impl Lab {
    fn chroma(&self) -> f32 {
        self.a.hypot(self.b)
    }

    fn hue(&self) -> f32 {
        self.b.atan2(self.a)
    }

    fn distance_squared(&self, other: &Lab) -> f32 {
        let (dl, da, db) = (self.l - other.l, self.a - other.a, self.b - other.b);
        dl * dl + da * da + db * db
    }

    fn with_lch(l: f32, chroma: f32, hue: f32) -> Lab {
        Lab {
            l,
            a: chroma * hue.cos(),
            b: chroma * hue.sin(),
        }
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn srgb_to_oklab(rgb: [f32; 3]) -> Lab {
    let [r, g, b] = rgb.map(srgb_to_linear);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    Lab {
        l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    }
}

/// Linear sRGB, possibly outside [0, 1] for out-of-gamut colors.
fn oklab_to_linear(lab: Lab) -> [f32; 3] {
    let l = (lab.l + 0.396_337_78 * lab.a + 0.215_803_76 * lab.b).powi(3);
    let m = (lab.l - 0.105_561_346 * lab.a - 0.063_854_17 * lab.b).powi(3);
    let s = (lab.l - 0.089_484_18 * lab.a - 1.291_485_5 * lab.b).powi(3);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

fn in_gamut(lab: Lab) -> bool {
    oklab_to_linear(lab)
        .iter()
        .all(|c| (-0.0001..=1.0001).contains(c))
}

/// Reduce chroma, keeping lightness and hue, until the color fits in sRGB.
fn fit_to_gamut(lab: Lab) -> Lab {
    if in_gamut(lab) {
        return lab;
    }
    let (hue, chroma) = (lab.hue(), lab.chroma());
    let (mut low, mut high) = (0.0, chroma);
    for _ in 0..20 {
        let mid = 0.5 * (low + high);
        if in_gamut(Lab::with_lch(lab.l, mid, hue)) {
            low = mid;
        } else {
            high = mid;
        }
    }
    Lab::with_lch(lab.l, low, hue)
}

fn to_rgba(lab: Lab) -> [f32; 4] {
    let [r, g, b] = oklab_to_linear(fit_to_gamut(lab)).map(|c| linear_to_srgb(c.clamp(0.0, 1.0)));
    [r, g, b, 1.0]
}

/// Lift a cluster color so it reads as light on the black background.
fn brighten(lab: Lab) -> Lab {
    let l = lab.l.clamp(MIN_LIGHTNESS, MAX_LIGHTNESS);
    let chroma = lab.chroma();
    if chroma < NEUTRAL_CHROMA {
        return Lab { l, ..lab };
    }
    Lab::with_lch(l, (chroma * 1.25).max(MIN_ACCENT_CHROMA), lab.hue())
}

/// Variations around `base` for wallpapers that offer a single color: the
/// ring still needs contrast to show the direction of motion.
fn shades(base: Lab, count: usize) -> Vec<Lab> {
    let count = count.clamp(2, MAX_COLORS);
    let chroma = base.chroma();
    let hue = base.hue();
    (0..count)
        .map(|i| {
            let t = i as f32 / (count - 1) as f32;
            let l = MIN_LIGHTNESS + t * (MAX_LIGHTNESS - MIN_LIGHTNESS);
            if chroma < NEUTRAL_CHROMA {
                Lab {
                    l,
                    a: base.a,
                    b: base.b,
                }
            } else {
                // A gentle hue sway keeps one-color rings from looking flat.
                let sway = (t - 0.5) * 0.35;
                Lab::with_lch(l, chroma.max(MIN_ACCENT_CHROMA), hue + sway)
            }
        })
        .collect()
}

struct Sample {
    color: Lab,
    weight: f32,
}

fn samples(image: &RgbaImage) -> Vec<Sample> {
    let (width, height) = image.dimensions();
    let area = width as u64 * height as u64;
    let step = ((area as f64 / MAX_SAMPLES as f64).sqrt().ceil() as u32).max(1);
    let mut samples = Vec::new();
    for y in (0..height).step_by(step as usize) {
        for x in (0..width).step_by(step as usize) {
            let [r, g, b, a] = image.get_pixel(x, y).0;
            if a < 128 {
                continue;
            }
            let color = srgb_to_oklab([r, g, b].map(|c| c as f32 / 255.0));
            // Favor colorful pixels and soften near-black areas, so small
            // accents on dark wallpapers still earn a place in the palette.
            let mut weight = 1.0 + 8.0 * color.chroma();
            if color.l < 0.2 {
                weight *= 0.35;
            }
            samples.push(Sample { color, weight });
        }
    }
    samples
}

struct Cluster {
    center: Lab,
    weight: f32,
}

/// Deterministic k-means: maximin seeding from the weighted mean, then
/// Lloyd iterations. Identical images always give identical palettes.
fn kmeans(samples: &[Sample], k: usize) -> Vec<Cluster> {
    let total: f32 = samples.iter().map(|s| s.weight).sum();
    let mean = samples.iter().fold(
        Lab {
            l: 0.0,
            a: 0.0,
            b: 0.0,
        },
        |acc, s| Lab {
            l: acc.l + s.color.l * s.weight / total,
            a: acc.a + s.color.a * s.weight / total,
            b: acc.b + s.color.b * s.weight / total,
        },
    );
    let nearest_to_mean = samples
        .iter()
        .min_by(|x, y| {
            x.color
                .distance_squared(&mean)
                .total_cmp(&y.color.distance_squared(&mean))
        })
        .map(|s| s.color)
        .unwrap_or(mean);
    let mut centers = vec![nearest_to_mean];
    while centers.len() < k {
        let farthest = samples
            .iter()
            .map(|s| {
                let d = centers
                    .iter()
                    .map(|c| c.distance_squared(&s.color))
                    .fold(f32::INFINITY, f32::min);
                (d * s.weight.sqrt(), s.color)
            })
            .max_by(|x, y| x.0.total_cmp(&y.0));
        match farthest {
            Some((d, color)) if d > 1e-6 => centers.push(color),
            _ => break,
        }
    }

    let mut assignment = vec![0usize; samples.len()];
    let mut weights = vec![0.0f32; centers.len()];
    for _ in 0..KMEANS_ITERATIONS {
        for (slot, sample) in assignment.iter_mut().zip(samples) {
            *slot = centers
                .iter()
                .enumerate()
                .min_by(|(_, x), (_, y)| {
                    x.distance_squared(&sample.color)
                        .total_cmp(&y.distance_squared(&sample.color))
                })
                .map(|(i, _)| i)
                .unwrap_or(0);
        }
        let mut sums = vec![(0.0f32, 0.0f32, 0.0f32); centers.len()];
        weights.iter_mut().for_each(|w| *w = 0.0);
        for (&cluster, sample) in assignment.iter().zip(samples) {
            let sum = &mut sums[cluster];
            sum.0 += sample.color.l * sample.weight;
            sum.1 += sample.color.a * sample.weight;
            sum.2 += sample.color.b * sample.weight;
            weights[cluster] += sample.weight;
        }
        for ((center, sum), weight) in centers.iter_mut().zip(&sums).zip(&weights) {
            if *weight > 0.0 {
                *center = Lab {
                    l: sum.0 / weight,
                    a: sum.1 / weight,
                    b: sum.2 / weight,
                };
            }
        }
    }

    centers
        .into_iter()
        .zip(weights)
        .filter(|(_, weight)| *weight > 0.0)
        .map(|(center, weight)| Cluster { center, weight })
        .collect()
}

/// Order a ring by hue, with neutral colors after the chromatic ones.
fn order_ring(colors: &mut [Lab]) {
    colors.sort_by(|x, y| {
        let neutral = (x.chroma() < NEUTRAL_CHROMA, y.chroma() < NEUTRAL_CHROMA);
        neutral.0.cmp(&neutral.1).then(if neutral.0 && neutral.1 {
            x.l.total_cmp(&y.l)
        } else {
            x.hue().total_cmp(&y.hue())
        })
    });
}

fn finish(mut colors: Vec<Lab>) -> Vec<[f32; 4]> {
    order_ring(&mut colors);
    colors.into_iter().map(to_rgba).collect()
}

/// Extract a ring of `count` (2..=8) visible colors from an image, such as a
/// desktop wallpaper. Returns `None` if the image has no opaque pixels.
pub fn from_image(image: &RgbaImage, count: usize) -> Option<Vec<[f32; 4]>> {
    let count = count.clamp(2, MAX_COLORS);
    let samples = samples(image);
    if samples.is_empty() {
        return None;
    }

    let mut clusters = kmeans(&samples, count + 2);
    clusters.sort_by(|x, y| y.weight.total_cmp(&x.weight));

    // Neutral clusters (gray sky, black borders) only stay when the image
    // has too few colorful ones to fill a ring.
    let chromatic = clusters
        .iter()
        .filter(|c| c.center.chroma() >= NEUTRAL_CHROMA)
        .count();
    if chromatic >= 2 {
        clusters.retain(|c| c.center.chroma() >= NEUTRAL_CHROMA);
    }

    let mut picked: Vec<Lab> = Vec::with_capacity(count);
    for cluster in &clusters {
        let color = brighten(cluster.center);
        if picked.len() < count
            && picked
                .iter()
                .all(|p| p.distance_squared(&color) > DUPLICATE_DISTANCE * DUPLICATE_DISTANCE)
        {
            picked.push(color);
        }
    }

    if picked.len() < 3 {
        // Build shades around the most colorful pick, keeping the other one.
        picked.sort_by(|x, y| y.chroma().total_cmp(&x.chroma()));
        let mut extended = shades(picked[0], count.min(4));
        if let Some(other) = picked.get(1) {
            extended.pop();
            extended.push(*other);
        }
        picked = extended;
    }
    Some(finish(picked))
}

/// A ring of shades around one sRGB color, for solid-color backgrounds.
pub fn from_solid_color(rgb: [u8; 3], count: usize) -> Vec<[f32; 4]> {
    let base = brighten(srgb_to_oklab(rgb.map(|c| c as f32 / 255.0)));
    finish(shades(base, count))
}

/// Parse `#RRGGBB` into an opaque RGBA color.
pub fn parse_hex(value: &str) -> Option<[f32; 4]> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |i: usize| {
        u8::from_str_radix(&hex[i..i + 2], 16)
            .ok()
            .map(|c| c as f32 / 255.0)
    };
    Some([channel(0)?, channel(2)?, channel(4)?, 1.0])
}

/// Format an RGBA color as `#RRGGBB`, ignoring alpha.
pub fn to_hex(color: [f32; 4]) -> String {
    let channel = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}",
        channel(color[0]),
        channel(color[1]),
        channel(color[2])
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn image_from(regions: &[([u8; 3], u32)]) -> RgbaImage {
        let width: u32 = regions.iter().map(|(_, w)| w).sum();
        let mut image = RgbaImage::new(width, 40);
        let mut x0 = 0;
        for (rgb, w) in regions {
            for x in x0..x0 + w {
                for y in 0..40 {
                    image.put_pixel(x, y, Rgba([rgb[0], rgb[1], rgb[2], 255]));
                }
            }
            x0 += w;
        }
        image
    }

    fn hue_of(color: [f32; 4]) -> f32 {
        srgb_to_oklab([color[0], color[1], color[2]]).hue()
    }

    fn assert_visible(palette: &[[f32; 4]]) {
        assert!((2..=MAX_COLORS).contains(&palette.len()), "{palette:?}");
        for rgba in palette {
            assert!(rgba
                .iter()
                .all(|c| c.is_finite() && (0.0..=1.0).contains(c)));
            assert_eq!(rgba[3], 1.0);
            let lab = srgb_to_oklab([rgba[0], rgba[1], rgba[2]]);
            assert!(lab.l >= MIN_LIGHTNESS - 0.02, "too dark: {rgba:?}");
        }
    }

    #[test]
    fn oklab_round_trips_srgb() {
        for rgb in [
            [0.0, 0.0, 0.0],
            [1.0, 1.0, 1.0],
            [0.9, 0.2, 0.1],
            [0.1, 0.4, 0.8],
        ] {
            let lab = srgb_to_oklab(rgb);
            let back = oklab_to_linear(lab).map(linear_to_srgb);
            for (a, b) in rgb.iter().zip(back) {
                assert!((a - b).abs() < 1e-3, "{rgb:?} -> {back:?}");
            }
        }
    }

    #[test]
    fn distinct_regions_each_contribute_a_hue() {
        let image = image_from(&[
            ([200, 40, 30], 60),
            ([30, 60, 200], 60),
            ([40, 170, 60], 60),
        ]);
        let palette = from_image(&image, DEFAULT_COLOR_COUNT).unwrap();
        assert_visible(&palette);
        for source in [[200u8, 40, 30], [30, 60, 200], [40, 170, 60]] {
            let target = srgb_to_oklab(source.map(|c| c as f32 / 255.0)).hue();
            assert!(
                palette.iter().any(|c| {
                    let d = (hue_of(*c) - target).rem_euclid(std::f32::consts::TAU);
                    d.min(std::f32::consts::TAU - d) < 0.25
                }),
                "missing hue of {source:?} in {palette:?}"
            );
        }
    }

    #[test]
    fn small_accent_on_dark_wallpaper_is_kept_and_lifted() {
        let image = image_from(&[([8, 8, 12], 270), ([235, 120, 20], 30)]);
        let palette = from_image(&image, DEFAULT_COLOR_COUNT).unwrap();
        assert_visible(&palette);
        let orange = srgb_to_oklab([235.0 / 255.0, 120.0 / 255.0, 20.0 / 255.0]).hue();
        assert!(
            palette.iter().any(|c| (hue_of(*c) - orange).abs() < 0.3),
            "{palette:?}"
        );
    }

    #[test]
    fn single_color_wallpapers_become_a_ring_of_shades() {
        for rgb in [[0u8, 0, 0], [255, 255, 255], [0, 99, 177], [128, 128, 128]] {
            let image = image_from(&[(rgb, 100)]);
            let palette = from_image(&image, DEFAULT_COLOR_COUNT).unwrap();
            assert_visible(&palette);
            assert!(palette.len() >= 3);
            assert_ne!(palette.first(), palette.last());
            assert_visible(&from_solid_color(rgb, DEFAULT_COLOR_COUNT));
        }
    }

    #[test]
    fn extraction_is_deterministic_and_ignores_transparency() {
        let mut image = image_from(&[
            ([200, 40, 30], 50),
            ([30, 60, 200], 50),
            ([250, 220, 0], 50),
        ]);
        let first = from_image(&image, DEFAULT_COLOR_COUNT).unwrap();
        assert_eq!(first, from_image(&image, DEFAULT_COLOR_COUNT).unwrap());
        for x in 0..50 {
            for y in 0..40 {
                image.put_pixel(x, y, Rgba([0, 255, 0, 0]));
            }
        }
        let without_red = from_image(&image, DEFAULT_COLOR_COUNT).unwrap();
        assert!(!without_red
            .iter()
            .any(|c| c[1] > 0.9 && c[0] < 0.3 && c[2] < 0.3));
        assert!(from_image(&RgbaImage::new(4, 4), DEFAULT_COLOR_COUNT).is_none());
    }

    #[test]
    fn large_photos_are_sampled_within_budget() {
        let mut image = RgbaImage::new(3840, 2160);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgba([(x * 255 / 3839) as u8, (y * 255 / 2159) as u8, 140, 255]);
        }
        assert!(samples(&image).len() as u32 <= MAX_SAMPLES + 3840 / 40 + 2160 / 40 + 1);
        let palette = from_image(&image, DEFAULT_COLOR_COUNT).unwrap();
        assert_visible(&palette);
        assert_eq!(palette.len(), DEFAULT_COLOR_COUNT);
    }

    #[test]
    fn hex_colors_round_trip_and_reject_malformed_input() {
        assert_eq!(parse_hex("#FF8000"), Some([1.0, 128.0 / 255.0, 0.0, 1.0]));
        assert_eq!(to_hex(parse_hex("#7b5cff").unwrap()), "#7B5CFF");
        for bad in [
            "", "FF8000", "#FF800", "#FF80001", "#GG8000", "#ff 800", "#+F8000",
        ] {
            assert!(parse_hex(bad).is_none(), "{bad}");
        }
    }
}
