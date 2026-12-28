//! The picture of the parts with other irises. There is one picture for each drawing of the iris, in the standard color; here every texel of an iris goes along with the color that is asked for.

use crate::data::Table;
use crate::params::IRIS;
use crate::{Error, Image};
use std::io::Cursor;
use std::sync::OnceLock;

/// Hue (degrees), saturation and brightness (0 to 1)
type Hsv = [f64; 3];

/// The drawings of the iris: the plain one, that with fibres, and the detailed one
const DETAILS: usize = 3;

pub(crate) struct Irises {
    /// Where the left and the right iris are on the picture: left, top, right, bottom (texels, the last ones not included)
    boxes: [[usize; 4]; 2],
    /// The color that the items stand for: that of the lower half of the drawn iris
    drawn: Hsv,
    /// The picture with each drawing of the iris
    pictures: [Image; DETAILS],
    /// The pictures unpacked (RGB), from the first time that they are needed
    texels: [OnceLock<Vec<u8>>; DETAILS],
}

impl Irises {
    pub fn read(data: &Table, pictures: [Image; DETAILS]) -> Result<Self, Error> {
        let wrong = || Error::Data("the iris data does not match".into());
        let boxes: [[u32; 4]; 2] = data.rows("iris_box")?.try_into().map_err(|_| wrong())?;
        let drawn: Hsv = data.list("iris_colour")?.try_into().map_err(|_| wrong())?;
        let fits = |&[a, b, c, d]: &[u32; 4]| a < c && b < d && pictures.iter().all(|p| c <= p.width && d <= p.height);
        // The standard values of the items are this color
        let own = |at: usize| crate::ITEMS[at..].iter().zip([1.0, 100.0, 100.0]).zip(drawn).all(|((i, k), v)| i.standard == k * v);
        if !boxes.iter().all(fits) || !own(IRIS) || !own(IRIS + 3) || !(drawn[1] > 0.0 && drawn[1] < 1.0 && drawn[2] > 0.0) {
            return Err(wrong());
        }
        Ok(Irises { boxes: boxes.map(|b| b.map(|v| v as usize)), drawn, pictures, texels: Default::default() })
    }

    /// The picture with this drawing of the iris in these colors. Left and right; `None` leaves one as it was drawn
    pub fn paint(&self, detail: usize, colours: [Option<Hsv>; 2]) -> Result<Image, Error> {
        let picture = &self.pictures[detail];
        if colours == [None; 2] {
            return Ok(picture.clone());
        }
        let texels = match self.texels[detail].get() {
            Some(t) => t,
            None => {
                let t = unpack(picture)?;
                self.texels[detail].get_or_init(|| t)
            }
        };
        let (mut all, width) = (texels.clone(), picture.width as usize);
        for (&[left, top, right, bottom], colour) in self.boxes.iter().zip(colours) {
            let Some(colour) = colour else { continue };
            // Neighbors are often the same
            let mut last = ([0; 3], self.along([0; 3], colour));
            for y in top..bottom {
                for t in all[3 * (y * width + left)..3 * (y * width + right)].chunks_exact_mut(3) {
                    if t != last.0 {
                        let from = [t[0], t[1], t[2]];
                        last = (from, self.along(from, colour));
                    }
                    t.copy_from_slice(&last.1);
                }
            }
        }
        let failed = |e: png::EncodingError| Error::Data(format!("cannot write the picture of the parts: {e}"));
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, picture.width, picture.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        encoder.write_header().and_then(|mut w| w.write_image_data(&all)).map_err(failed)?;
        Ok(Image { png: out.into(), ..*picture })
    }

    /// A drawn color as it is where the iris has the color `to`.
    ///
    /// The three numbers keep their relation to those of the drawn iris. Small differences in hue are natural shades in the drawn color only (yellow and blue in green), so they go away with the distance to it; opposite hues, and pink spots, are accents, and stay
    fn along(&self, texel: [u8; 3], to: Hsv) -> [u8; 3] {
        let [h, s, v] = hsv(texel.map(|v| f64::from(v) / 255.0));
        let round = |d: f64| (d + 180.0).rem_euclid(360.0) - 180.0;
        let (off, away) = (round(h - self.drawn[0]), (round(to[0] - self.drawn[0]).abs() / 40.0).min(1.0));
        let accent = ((off.abs() - 70.0) / 50.0).max((-off - 50.0) / 25.0).clamp(0.0, 1.0);
        let hue = to[0] + off * (1.0 - away * (1.0 - accent));
        let saturation = if to[1] <= self.drawn[1] { s * to[1] / self.drawn[1] } else if s == 0.0 { 0.0 } else { 1.0 - (1.0 - s) * (1.0 - to[1]) / (1.0 - self.drawn[1]) };
        rgb([hue, saturation, (v * to[2] / self.drawn[2]).min(1.0)]).map(|v| (v * 255.0).round() as u8)
    }
}

fn unpack(picture: &Image) -> Result<Vec<u8>, Error> {
    let failed = |why: String| Error::Data(format!("cannot read the picture of the parts: {why}"));
    let mut reader = png::Decoder::new(Cursor::new(&picture.png[..])).read_info().map_err(|e| failed(e.to_string()))?;
    let size = 3 * picture.width as usize * picture.height as usize;
    if reader.output_color_type() != (png::ColorType::Rgb, png::BitDepth::Eight) || reader.output_buffer_size() != Some(size) {
        return Err(failed("it is not RGB".into()));
    }
    let mut texels = vec![0; size];
    reader.next_frame(&mut texels).map_err(|e| failed(e.to_string()))?;
    Ok(texels)
}

fn hsv([r, g, b]: [f64; 3]) -> Hsv {
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let d = most - least;
    let h = if d == 0.0 {
        0.0
    } else if most == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if most == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [60.0 * h, if most == 0.0 { 0.0 } else { d / most }, most]
}

fn rgb([h, s, v]: Hsv) -> [f64; 3] {
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + h / 60.0).rem_euclid(6.0);
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn irises() -> Irises {
        // Two irises of 2 x 1 texels in a picture of 4 x 2. The second drawing has another texel in the left one
        let picture = |first: [u8; 3]| {
        let texels: Vec<u8> = [first, [8, 18, 5], [158, 189, 119], [224, 232, 164], [1, 2, 3], [4, 5, 6], [7, 8, 9], [250, 250, 250]].concat();
        let mut png = Vec::new();
        let mut e = png::Encoder::new(&mut png, 4, 2);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&texels).unwrap();
        Image { png: png.into(), width: 4, height: 2 }
        };
        Irises { boxes: [[0, 0, 2, 1], [2, 0, 4, 1]], drawn: [86.0, 0.37, 0.74], pictures: [[158, 189, 119], [226, 150, 142], [9, 9, 9]].map(picture), texels: Default::default() }
    }

    #[test]
    fn colours_there_and_back() {
        for c in [[0, 0, 0], [255, 255, 255], [158, 189, 119], [8, 18, 5], [12, 200, 199], [201, 3, 77]] {
            assert_eq!(rgb(hsv(c.map(|v| f64::from(v) / 255.0))).map(|v| (v * 255.0).round() as u8), c);
        }
    }

    #[test]
    fn only_the_iris_that_is_asked_for_changes() {
        let i = irises();
        assert!((0..DETAILS).all(|k| i.paint(k, [None, None]).unwrap().png == i.pictures[k].png));
        let paint = |k| unpack(&i.paint(k, [None, Some([212.0, 0.6, 0.85])]).unwrap()).unwrap();
        let (old, new) = (unpack(&i.pictures[0]).unwrap(), paint(0));
        assert_eq!((&paint(1)[..3], &paint(1)[3..]), (&[226, 150, 142][..], &new[3..]));
        assert_eq!((&old[..6], &old[12..]), (&new[..6], &new[12..]));
        // The color that the items stand for becomes the one that is asked for
        let [h, s, v] = hsv([new[6], new[7], new[8]].map(|v| f64::from(v) / 255.0));
        assert!((h - 212.0).abs() < 1.5 && (s - 0.6).abs() < 0.01 && (v - 0.85).abs() < 0.01, "{h} {s} {v}");
    }

    #[test]
    fn the_drawn_colour_changes_nothing_and_accents_stay_opposite() {
        let i = irises();
        for c in [[158, 189, 119], [8, 18, 5], [224, 232, 164], [200, 90, 160]] {
            assert_eq!(i.along(c, i.drawn), c);
        }
        let hue = |c: [u8; 3]| hsv(i.along(c, [212.0, 0.6, 0.85]).map(|v| f64::from(v) / 255.0))[0];
        assert!((hue([224, 232, 164]) - 212.0).abs() < 2.0);
        let was = hsv([200, 90, 160].map(|v: u8| f64::from(v) / 255.0))[0] - 86.0;
        assert!((hue([200, 90, 160]) - (212.0 + was).rem_euclid(360.0)).abs() < 2.0);
    }

    #[test]
    fn pink_spots_keep_away_from_the_main_colour() {
        let i = irises();
        let hue = |c: [u8; 3]| hsv(i.along(c, [212.0, 0.6, 0.85]).map(|v| f64::from(v) / 255.0))[0];
        assert!((hue([226, 150, 142]) - (212.0 + 5.7 - 86.0)).abs() < 2.0, "{}", hue([226, 150, 142]));
        assert!((hue([236, 228, 186]) - 212.0).abs() < 2.0);
    }
}
