//! The aspect ratio of a picture as people know it: 3:2, 16:9, 2.39:1.
//!
//! Dividing the two sides gives pairs such as 683:384 for most cropped pictures. Only the ratios that photo cameras, cinema and
//! paper use are named here. Every other picture gets a shape that can be said in words.

/// Wide ratios (long side / short side) and their names, in order. A tall picture gets the same name turned around.
const STANDARD: &[(f64, &str)] = &[
    (1.0, "1:1"),
    (8.0 / 7.0, "8:7"), // GoPro's full sensor
    (7.0 / 6.0, "7:6"), // 6x7 film, Fujifilm GFX
    (1.19, "1.19:1"), // Movietone, the first sound films
    (6.0 / 5.0, "6:5"),
    (5.0 / 4.0, "5:4"),
    (14.0 / 11.0, "14:11"), // 11 x 14 inch photo prints
    (4.0 / 3.0, "4:3"),
    (1.37, "1.37:1"), // Academy
    (1.375, "1.37:1"), // its exact shape on film
    (7.0 / 5.0, "7:5"),
    (1.43, "1.43:1"), // IMAX film
    (3.0 / 2.0, "3:2"),
    (14.0 / 9.0, "14:9"),
    (16.0 / 10.0, "16:10"),
    (1.66, "1.66:1"), // European cinema
    (5.0 / 3.0, "5:3"),
    (7.0 / 4.0, "1.75:1"),
    (16.0 / 9.0, "16:9"),
    (1.85, "1.85:1"), // cinema "flat"
    (256.0 / 135.0, "1.9:1"), // the full digital cinema frame (4096 x 2160), digital IMAX
    (2.0, "2:1"), // Univisium, 360° photos
    (18.5 / 9.0, "18.5:9"), // from here to 20.5:9: phone cameras that fill the screen
    (19.0 / 9.0, "19:9"),
    (2.13, "2.13:1"), // Fox Grandeur
    (19.5 / 9.0, "19.5:9"),
    (2.2, "2.20:1"), // 70 mm
    (20.0 / 9.0, "20:9"),
    (20.5 / 9.0, "20.5:9"),
    (21.0 / 9.0, "21:9"),
    (2.35, "2.35:1"), // CinemaScope with an optical soundtrack
    (64.0 / 27.0, "21:9"), // what screens sold as 21:9 have
    (2048.0 / 858.0, "2.39:1"), // the digital cinema frames for it (2048 x 858, 4096 x 1716)
    (2.39, "2.39:1"), // cinema "scope"
    (2.4, "2.40:1"),
    (2.55, "2.55:1"), // the first CinemaScope films
    (70.0 / 27.0, "2.59:1"), // Cinerama
    (2.66, "2.66:1"),
    (8.0 / 3.0, "2.66:1"),
    (65.0 / 24.0, "65:24"), // Hasselblad XPan
    (2.76, "2.76:1"), // Ultra Panavision 70
    (17.0 / 6.0, "17:6"), // 6x17 film
    (2.89, "2.89:1"), // Cinerama with three projectors
    (3.0, "3:1"), // APS panorama
    (32.0 / 9.0, "32:9"),
    (3.6, "3.6:1"),
    (4.0, "4:1"), // Polyvision
    (12.0, "12:1"), // Circle-Vision 360°
];

/// Paper that has a shape of its own, the same way. Photo prints and architects' sheets are 4:3, 7:5, 3:2 or 5:4 already.
const PAPER: &[(f64, &str)] = &[
    (11.0 / 8.5, "US Letter"),
    A4,
    (10.5 / 7.25, "Executive"),
    (13.0 / 8.5, "Folio"),
    (17.0 / 11.0, "Tabloid"), // also Ledger and half a Letter
    (33.0 / 21.0, "F4"),
    (14.0 / 8.5, "US Legal"),
];

/// Every ISO A, B and C size has this one shape, so the sides can't tell A3 from A4.
const A4: (f64, &str) = (std::f64::consts::SQRT_2, "A4");

/// How far a picture may be from a ratio of [`STANDARD`] and still be "almost" that, or have its name when a camera made the size.
const NEAR: f64 = 0.01;

/// How far a whole number of pixels may put a picture from its ratio. One pixel is more than this in a tiny picture.
const TINY: f64 = 0.006;

/// The same as [`NEAR`] for A4 as a camera setting (Sigma fp L: 8944 x 6328).
const CAMERA_A4: f64 = 0.001;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AspectRatio {
    /// A ratio or a paper size that has a name.
    Standard(String),
    /// A few pixels off a ratio.
    Almost { name: String, px: u32, side: Off },
    NearlySquare,
    Landscape,
    Portrait,
    /// More than three times as wide as it is tall.
    ExtraWide,
    ExtraTall,
}

/// What is wrong with the short side of a picture that is almost a ratio. The long side counts as right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Off {
    TooTall,
    TooShort,
    TooWide,
    TooNarrow,
}

/// The aspect ratio of a picture of `width` x `height` pixels. `None` when a side is 0.
///
/// A name means that the size is exact to the pixel: 1920 x 1084 is not 16:9, and people look here to find that out.
/// With `camera_size` (the size is as the camera made it) being near is enough. Cameras round their sides to whole blocks of pixels,
/// and raw files keep a few rows more or less: a Leica M8 is a 3:2 camera at 3920 x 2638.
pub fn aspect_ratio(width: u32, height: u32, camera_size: bool) -> Option<AspectRatio> {
    if width == 0 || height == 0 {
        return None;
    }
    let tall = height > width;
    let (long, short) = (f64::from(width.max(height)), f64::from(width.min(height)));
    let ratio = long / short;
    let off = |standard: f64| (ratio / standard - 1.0).abs();
    let nearest = |fits: &dyn Fn(f64) -> bool| {
        // (nobody scans a page to under 100 pixels)
        let paper = if short < 100.0 { &[][..] } else { PAPER };
        STANDARD.iter().chain(paper).copied().filter(|(r, _)| fits(*r)).min_by(|(a, _), (b, _)| off(*a).total_cmp(&off(*b)))
    };
    let turned = |name: &str| match name.split_once(':') {
        Some((w, h)) if tall => format!("{h}:{w}"),
        _ => name.to_string(),
    };
    // A side is a whole number of pixels, so it may be up to one off; in a tiny picture that is already another shape, and there only
    // the nearest whole number will do.
    let exact = |r: f64| {
        let px = (long / r - short).abs();
        px <= 0.5 || px < 1.0 && off(r) <= TINY
    };
    if let Some((_, name)) = nearest(&exact) {
        return Some(AspectRatio::Standard(turned(name)));
    }
    if camera_size && off(A4.0) <= CAMERA_A4 {
        return Some(AspectRatio::Standard(A4.1.to_string()));
    }
    // (a picture that is nearest to a page is not almost the next ratio)
    if let Some((standard, name)) = nearest(&|r| off(r) <= NEAR).filter(|near| !PAPER.contains(near)) {
        let name = turned(name);
        if camera_size {
            return Some(AspectRatio::Standard(name));
        }
        let extra = short - long / standard;
        let side = match (tall, extra > 0.0) {
            (false, true) => Off::TooTall,
            (false, false) => Off::TooShort,
            (true, true) => Off::TooWide,
            (true, false) => Off::TooNarrow,
        };
        return Some(AspectRatio::Almost { name, px: extra.abs().round() as u32, side });
    }
    Some(match (ratio > 3.0, tall) {
        _ if ratio < 1.1 => AspectRatio::NearlySquare,
        (false, false) => AspectRatio::Landscape,
        (false, true) => AspectRatio::Portrait,
        (true, false) => AspectRatio::ExtraWide,
        (true, true) => AspectRatio::ExtraTall,
    })
}

/// The exact ratio of the sides, with no names: "1960:1319 (1.486:1)". The number in brackets is left out where it would only repeat
/// the ratio (2:1). `None` when a side is 0.
pub fn exact(width: u32, height: u32) -> Option<String> {
    if width == 0 || height == 0 {
        return None;
    }
    let (mut divisor, mut rest) = (width, height);
    while rest != 0 {
        (divisor, rest) = (rest, divisor % rest);
    }
    let (w, h) = (width / divisor, height / divisor);
    if h == 1 {
        return Some(format!("{w}:1"));
    }
    // (rounded first: `{:.3}` alone makes 0.562 of 9:16, which is 0.5625)
    let decimal = format!("{:.3}", (f64::from(w) / f64::from(h) * 1000.0).round() / 1000.0);
    Some(format!("{w}:{h} ({}:1)", decimal.trim_end_matches('0').trim_end_matches('.')))
}

/// The width and height in the dimensions as the details show them ("4032 × 3024"; Windows puts invisible direction marks around them).
pub fn sides(dimensions: &str) -> Option<(u32, u32)> {
    let mut sides = dimensions.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(str::parse::<u32>);
    match (sides.next(), sides.next(), sides.next()) {
        (Some(Ok(w)), Some(Ok(h)), None) => Some((w, h)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(w: u32, h: u32, camera_size: bool) -> String {
        match aspect_ratio(w, h, camera_size) {
            Some(AspectRatio::Standard(s)) => s,
            Some(AspectRatio::Almost { name, px, side }) => format!("{name} {px} {side:?}"),
            Some(shape) => format!("{shape:?}"),
            None => String::new(),
        }
    }

    #[test]
    fn a_name_means_the_size_is_exact() {
        for (w, h, expected) in [
            (4000, 4000, "1:1"),
            (5312, 4648, "8:7"),
            (10192, 8736, "7:6"),
            (4032, 3024, "4:3"),
            (1480, 1080, "1.37:1"),
            (8256, 5504, "3:2"),
            (2560, 1600, "16:10"),
            (1800, 1080, "5:3"),
            (1792, 1080, "1.66:1"),
            (1920, 1080, "16:9"),
            (1366, 768, "16:9"),
            (1998, 1080, "1.85:1"),
            (4096, 2160, "1.9:1"),
            (7680, 3840, "2:1"),
            (2560, 1080, "21:9"),
            (2048, 858, "2.39:1"),
            (4096, 1716, "2.39:1"),
            (1920, 804, "2.39:1"),
            (1920, 800, "2.40:1"),
            (11648, 4112, "17:6"),
            // in a small picture one pixel is a lot
            (100, 67, "3:2"),
            (150, 84, "16:9"),
        ] {
            assert_eq!(said(w, h, false), expected, "{w} x {h}");
        }
    }

    #[test]
    fn a_size_a_few_pixels_off_says_how_many() {
        for (w, h, expected) in [
            (1920, 1084, "16:9 4 TooTall"),
            (1920, 1081, "16:9 1 TooTall"),
            (1920, 1076, "16:9 4 TooShort"),
            (1084, 1920, "9:16 4 TooWide"),
            (1076, 1920, "9:16 4 TooNarrow"),
            (10928, 8736, "5:4 6 TooShort"),
            (6048, 4024, "3:2 8 TooShort"),
            (4928, 3264, "3:2 21 TooShort"),
            (3920, 2638, "3:2 25 TooTall"),
            (6000, 3376, "16:9 1 TooTall"),
            (4000, 1848, "19.5:9 2 TooTall"),
            (4032, 1816, "20:9 2 TooTall"),
            (6000, 2576, "21:9 5 TooTall"),
            (11648, 4304, "65:24 3 TooTall"),
        ] {
            assert_eq!(said(w, h, false), expected, "{w} x {h}");
        }
    }

    #[test]
    fn a_tiny_picture_is_not_given_a_shape_it_only_comes_near() {
        assert_eq!(said(65, 75, false), "7:8 1 TooNarrow");
        assert_eq!(said(70, 46, false), "Landscape", "not a Folio page");
    }

    #[test]
    fn a_size_the_camera_made_has_the_name_of_its_ratio() {
        for (w, h, expected) in [
            (3920, 2638, "3:2"), // Leica M8, raw
            (3881, 2607, "3:2"), // Sony A100, raw
            (6048, 4024, "3:2"),
            (4928, 3264, "3:2"),
            (10928, 8736, "5:4"),
            (6000, 3376, "16:9"),
            (4000, 1848, "19.5:9"),
            (4032, 1816, "20:9"),
            (6000, 2576, "21:9"),
            (11648, 4304, "65:24"),
            (8944, 6328, "A4"), // Sigma fp L
            (2012, 1324, "Landscape"), // Nikon D1, raw: near a Folio page, but no page
        ] {
            assert_eq!(said(w, h, true), expected, "{w} x {h}");
        }
    }

    #[test]
    fn a_tall_picture_has_the_ratio_turned_around() {
        assert_eq!(said(3024, 4032, false), "3:4");
        assert_eq!(said(1080, 1350, false), "4:5");
        assert_eq!(said(1080, 1920, false), "9:16");
        assert_eq!(said(1000, 2000, false), "1:2");
        assert_eq!(said(858, 2048, false), "1:2.39");
        assert_eq!(said(3300, 4200, false), "11:14");
    }

    #[test]
    fn only_exact_pages_have_the_name_of_their_paper() {
        for (w, h, expected) in [
            (2550, 3300, "US Letter"),
            (3300, 2550, "US Letter"),
            (2550, 4200, "US Legal"),
            (3300, 5100, "Tabloid"),
            (2175, 3150, "Executive"),
            (2550, 3900, "Folio"),
            (2480, 3898, "F4"),
            (2480, 3508, "A4"),
            (3508, 4961, "A4"), // A3
            (2552, 3300, "Portrait"),
            (8944, 6328, "Landscape"),
        ] {
            assert_eq!(said(w, h, false), expected, "{w} x {h}");
        }
    }

    #[test]
    fn other_shapes_are_said_in_words() {
        assert_eq!(said(1000, 950, false), "NearlySquare");
        assert_eq!(said(950, 1000, false), "NearlySquare");
        assert_eq!(said(16, 15, false), "NearlySquare");
        assert_eq!(said(1300, 1000, false), "Landscape");
        assert_eq!(said(1000, 1810, false), "Portrait");
        assert_eq!(said(8000, 1100, false), "ExtraWide");
        assert_eq!(said(1100, 8000, false), "ExtraTall");
        assert_eq!(aspect_ratio(0, 100, false), None);
    }

    #[test]
    fn the_exact_ratio_is_the_sides_divided_and_has_no_names() {
        for (w, h, expected) in [
            (1920, 1080, "16:9 (1.778:1)"),
            (3920, 2638, "1960:1319 (1.486:1)"),
            (1080, 1920, "9:16 (0.563:1)"),
            (2100, 1400, "3:2 (1.5:1)"),
            (1000, 1000, "1:1"),
            (2000, 1000, "2:1"),
            (1000, 2000, "1:2 (0.5:1)"),
            (2480, 3508, "620:877 (0.707:1)"),
        ] {
            assert_eq!(exact(w, h).as_deref(), Some(expected), "{w} x {h}");
        }
        assert_eq!(exact(100, 0), None);
    }

    #[test]
    fn the_sides_are_read_from_the_dimensions_line() {
        assert_eq!(sides("4032 × 3024"), Some((4032, 3024)));
        assert_eq!(sides("\u{202a}4032 x 3024\u{202c}"), Some((4032, 3024)));
        assert_eq!(sides("4032"), None);
        assert_eq!(sides(""), None);
    }
}
