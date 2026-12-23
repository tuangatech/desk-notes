//! Display P3 pixels made sRGB, for a GIF (spec 19.3, technical design 21.15).
//!
//! A Mac's built-in screen gives pixels in Display P3. An MP4 says so in its tags; a GIF cannot,
//! and a viewer reads its colours as sRGB, so a green of 0, 200, 0 on the screen came out as
//! 90, 197, 58 (measured). This turns the numbers into the sRGB ones that look the same: both use
//! the sRGB curve, so it is linear light, the matrix between the two sets of primaries, and the
//! curve again. A colour that sRGB cannot show is cut to the nearest it can.

use std::sync::OnceLock;

/// Linear Display P3 to linear sRGB (both D65), row by row.
const MATRIX: [[f32; 3]; 3] = [
    [1.224_940_2, -0.224_940_4, 0.0],
    [-0.042_056_9, 1.042_057_1, 0.0],
    [-0.019_637_6, -0.078_636_1, 1.098_273_5],
];

/// Steps of the table that turns light back into a number.
const STEPS: usize = 4096;

struct Tables {
    /// The light of each number from 0 to 255.
    light: [f32; 256],
    /// The number of each of `STEPS + 1` levels of light from 0 to 1.
    number: Vec<u8>,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut light = [0.0; 256];
        for (i, slot) in light.iter_mut().enumerate() {
            let v = i as f32 / 255.0;
            *slot = if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            };
        }
        let number = (0..=STEPS)
            .map(|i| {
                let l = i as f32 / STEPS as f32;
                let v = if l <= 0.003_130_8 {
                    l * 12.92
                } else {
                    1.055 * l.powf(1.0 / 2.4) - 0.055
                };
                (v * 255.0 + 0.5) as u8
            })
            .collect();
        Tables { light, number }
    })
}

/// Turns RGBA pixels of Display P3 into sRGB, in place. Alpha is left as it is.
pub fn display_p3_to_srgb(rgba: &mut [u8]) {
    let table = tables();
    for p in rgba.as_chunks_mut::<4>().0.iter_mut() {
        let (r, g, b) = (
            table.light[usize::from(p[0])],
            table.light[usize::from(p[1])],
            table.light[usize::from(p[2])],
        );
        for (out, row) in p.iter_mut().zip(MATRIX.iter()) {
            let l = (row[0] * r + row[1] * g + row[2] * b).clamp(0.0, 1.0);
            *out = table.number[(l * STEPS as f32 + 0.5) as usize];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(r: u8, g: u8, b: u8) -> [u8; 3] {
        let mut p = [r, g, b, 255];
        display_p3_to_srgb(&mut p);
        assert_eq!(p[3], 255, "alpha stays");
        [p[0], p[1], p[2]]
    }

    fn near(got: [u8; 3], want: [u8; 3], by: u8) -> bool {
        got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= by)
    }

    #[test]
    fn black_white_and_grey_stay() {
        assert_eq!(one(0, 0, 0), [0, 0, 0]);
        assert_eq!(one(255, 255, 255), [255, 255, 255]);
        assert!(near(one(128, 128, 128), [128, 128, 128], 1));
    }

    #[test]
    fn colours_measured_on_a_mac_come_back() {
        // What the built-in screen gave for sRGB colours shown on it (technical design 21.15).
        // The same as AVFoundation reads the tagged MP4 back (8, 200, 6): a pixel of 8 bits is coarse here.
        assert!(near(one(91, 197, 59), [0, 200, 0], 8));
        assert!(near(one(192, 152, 124), [200, 150, 120], 3));
        assert!(near(one(239, 136, 50), [255, 128, 0], 4));
        assert!(near(one(66, 148, 149), [0, 150, 150], 4));
    }

    #[test]
    fn a_colour_srgb_cannot_show_is_cut() {
        // The greenest P3 green is beyond sRGB's: its red is below zero, so it goes to 0.
        let green = one(0, 255, 0);
        assert_eq!(green[0], 0);
        assert_eq!(green[1], 255);
    }
}
