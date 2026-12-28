//! Color math and repainting pictures. All math is in values proportional to brightness (linear).

use crate::Error;
use body_gen::{Image, Model, Picture};
use std::io::Cursor;

pub(crate) type Rgb = [f32; 3];

pub(crate) fn linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

pub(crate) fn srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 { 12.92 * v.max(0.0) } else { 1.055 * v.min(1.0).powf(1.0 / 2.4) - 0.055 }
}

fn byte(v: f32) -> u8 {
    (srgb(v) * 255.0).round() as u8
}

fn table() -> [f32; 256] {
    std::array::from_fn(|i| linear(i as f32 / 255.0))
}

/// An 8-bit image. `depth` is the number of values per pixel
struct Pixels {
    width: u32,
    height: u32,
    depth: usize,
    data: Vec<u8>,
}

/// Maximum side length of an image
const SIDE: u32 = 16384;

/// Reads up to the header. The size is checked before allocating
fn open<'a>(image: &'a Image, name: &str) -> Result<png::Reader<Cursor<&'a [u8]>>, Error> {
    let wrong = |why: String| Error::Model(format!("Image {name}: {why}"));
    let mut decoder = png::Decoder::new(Cursor::new(&image.png[..]));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let reader = decoder.read_info().map_err(|e| wrong(e.to_string()))?;
    let (width, height) = reader.info().size();
    if width.max(height) > SIDE { Err(wrong(format!("A side is longer than {SIDE}"))) } else { Ok(reader) }
}

pub(crate) fn check(image: &Image, name: &str) -> Result<(), Error> {
    open(image, name).map(|_| ())
}

fn read(image: &Image, name: &str) -> Result<Pixels, Error> {
    let wrong = |why: String| Error::Model(format!("Image {name}: {why}"));
    let mut reader = open(image, name)?;
    let size = reader.output_buffer_size().ok_or_else(|| wrong("Too large".into()))?;
    let mut data = vec![0; size];
    let info = reader.next_frame(&mut data).map_err(|e| wrong(e.to_string()))?;
    data.truncate(info.buffer_size());
    Ok(Pixels { width: info.width, height: info.height, depth: info.color_type.samples(), data })
}

fn write(width: u32, height: u32, rgb: &[u8]) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let done = encoder.write_header().and_then(|mut w| w.write_image_data(rgb));
    done.map_err(|e| Error::Model(format!("Could not write the image: {e}")))?;
    Ok(out)
}

/// The picture at half its width. At the edge of the lower lip the head picture holds about 2.5 to 6 times as many pixels sideways as up and down. A reader that shrinks
/// pictures evenly, without anisotropic filtering, then blurs the lips up and down. Half the width brings the two closer. Around the eyes and on the forehead they are
/// about equal to begin with, so there the picture ends up coarser sideways
fn halved(p: Pixels) -> Pixels {
    if p.width < 2 {
        return p;
    }
    let (table, row, half) = (table(), p.width as usize * p.depth, p.width as usize / 2);
    let mut data = Vec::with_capacity(half * p.height as usize * p.depth);
    for line in p.data.chunks_exact(row) {
        for pair in line.chunks_exact(2 * p.depth) {
            data.extend((0..p.depth).map(|k| byte((table[usize::from(pair[k])] + table[usize::from(pair[k + p.depth])]) / 2.0)));
        }
    }
    Pixels { width: p.width / 2, height: p.height, depth: p.depth, data }
}

/// The head color picture as the files hold it: at half its width
pub(crate) fn head_picture(model: &Model) -> Result<Vec<u8>, Error> {
    let p = halved(read(&model.look.colours[1], "colour_head")?);
    write(p.width, p.height, &p.data)
}

/// The shadow color subtracts in the material (the original skin multiplies). Subtracting for the mean color takes too much from rims darker than the mean, turning them dark red.
/// Share of that excess to give back. Not all of it, since rims out of shadow get that much brighter than the original
const LIFT: f32 = 0.3;

/// Representative colors from the skin picture looked up by surface direction (MatCap)
pub(crate) struct Colour {
    side: (u32, u32),
    pixels: Vec<Rgb>,
    /// Mean, with every surface direction equally present (the visible half of a sphere seen from the front)
    pub mean: Rgb,
    /// Color of a front-facing surface
    pub front: Rgb,
    /// Smallest value of each color channel
    pub least: Rgb,
}

impl Colour {
    pub fn new(model: &Model) -> Result<Self, Error> {
        let p = read(&model.look.skin.matcap, "matcap")?;
        if p.depth < 3 {
            return Err(Error::Model("Image matcap: It has no color".into()));
        }
        let table = table();
        let place = |i: u32, n: u32| (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
        let pixels: Vec<Rgb> = p.data.chunks_exact(p.depth).map(|c| [c[0], c[1], c[2]].map(|v| table[usize::from(v)])).collect();
        let (mut sum, mut count, mut least) = ([0f64; 3], 0.0, [1f32; 3]);
        for (c, i) in pixels.iter().zip(0u32..) {
            // Only the inside of the circle is looked up
            let (x, y) = (place(i % p.width, p.width), place(i / p.width, p.height));
            if x * x + y * y > 1.0 {
                continue;
            }
            count += 1.0;
            for k in 0..3 {
                sum[k] += f64::from(c[k]);
                least[k] = least[k].min(c[k]);
            }
        }
        let front = pixels[(p.height / 2 * p.width + p.width / 2) as usize];
        Ok(Colour { side: (p.width, p.height), pixels, mean: sum.map(|v| (v / count) as f32), front, least })
    }

    /// What remains of the skin picture after subtracting [`Colour::least`], for materials that can only add.
    /// Colors darker than the mean get back [`LIFT`] of what the shadow color `shadow` takes in excess
    pub fn rest(&self, shadow: Rgb) -> Result<Vec<u8>, Error> {
        let dim = shadow.map(|v| LIFT * (1.0 - linear(v)));
        let rest = |c: &Rgb| -> [u8; 3] { std::array::from_fn(|k| byte(c[k] - self.least[k] + dim[k] * (self.mean[k] - c[k]).max(0.0))) };
        write(self.side.0, self.side.1, &self.pixels.iter().flat_map(rest).collect::<Vec<u8>>())
    }

    /// The head color picture multiplied by skin color `skin`, plus the nose highlight. `below` is the front skin color including what the material adds besides this picture
    pub fn head(&self, model: &Model, skin: Rgb, below: Rgb) -> Result<Vec<u8>, Error> {
        let look = &model.look;
        let (mut p, light) = (read(&look.colours[1], "colour_head")?, read(&look.light, "light")?);
        if p.depth != 3 || (light.width, light.height) != (p.width, p.height) {
            return Err(Error::Model("The head color and highlight pictures differ in size".into()));
        }
        let (table, colour) = (table(), look.light_colour.map(linear));
        let plain: [[u8; 256]; 3] = std::array::from_fn(|k| std::array::from_fn(|v| byte(table[v] * skin[k])));
        for (c, l) in p.data.chunks_exact_mut(3).zip(light.data.chunks_exact(light.depth)) {
            let share = f32::from(l[0]) / 255.0;
            for k in 0..3 {
                let v = usize::from(c[k]);
                c[k] = match l[0] {
                    0 => plain[k][v],
                    // As in the original, the blend share applies to sRGB values
                    _ => {
                        let seen = srgb(table[v] * below[k]);
                        let lit = linear(seen + (srgb(colour[k]) - seen) * share);
                        byte(lit - table[v] * (below[k] - skin[k]))
                    }
                };
            }
        }
        let p = halved(p);
        write(p.width, p.height, &p.data)
    }
}

/// A model with normals moved toward the shadow direction ([`Model::shade`]) by its share, and the normal map flattened by the same share there
pub(crate) fn softened(model: &Model) -> Result<Model, Error> {
    let mut soft = model.clone();
    for (n, &[x, y, z, share]) in soft.normals.iter_mut().zip(&model.shade) {
        if share > 0.0 {
            let to: Rgb = std::array::from_fn(|c| n[c] + share * ([x, y, z][c] - n[c]));
            let length = to.iter().map(|v| v * v).sum::<f32>().sqrt();
            *n = to.map(|v| v / length);
        }
    }
    for (picture, name) in [(Picture::Body, "normal_body"), (Picture::Head, "normal_head")] {
        let map = &mut soft.look.normal_maps[picture as usize];
        let mut p = read(map, name)?;
        if p.depth != 3 {
            return Err(Error::Model(format!("Image {name}: Not a normal map")));
        }
        for (c, share) in p.data.chunks_exact_mut(3).zip(shares(model, picture, p.width, p.height)) {
            if share > 0.0 {
                for (v, flat) in c.iter_mut().zip([127.5, 127.5, 255.0]) {
                    *v = (f32::from(*v) + share * (flat - f32::from(*v))).round() as u8;
                }
            }
        }
        map.png = write(p.width, p.height, &p.data)?.into();
    }
    Ok(soft)
}

/// Shadow direction share per image pixel. Pixels just outside image seams, read when colors are blended, also get the neighboring value
fn shares(model: &Model, picture: Picture, width: u32, height: u32) -> Vec<f32> {
    /// Width outside seams that gets values (pixels)
    const RIM: f32 = 2.0;
    let mut out = vec![0f32; (width * height) as usize];
    let mut inside = vec![false; out.len()];
    for part in model.parts.iter().filter(|p| p.picture == picture) {
        for t in &model.triangles[part.triangles.clone()] {
            let share = t.map(|i| model.shade[i as usize][3]);
            // Coordinates where pixel centers are integers
            let [a, b, c] = t.map(|i| { let [u, v] = model.uv[i as usize]; [u * width as f32 - 0.5, (1.0 - v) * height as f32 - 0.5] });
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            if area == 0.0 {
                continue;
            }
            let range = |k: usize, size: u32| {
                let (low, high) = (a[k].min(b[k]).min(c[k]) - RIM, a[k].max(b[k]).max(c[k]) + RIM);
                low.ceil().max(0.0) as usize..(high.floor() + 1.0).clamp(0.0, size as f32) as usize
            };
            for y in range(1, height) {
                for x in range(0, width) {
                    let side = |p: [f32; 2], q: [f32; 2]| ((p[0] - x as f32) * (q[1] - y as f32) - (q[0] - x as f32) * (p[1] - y as f32)) / area;
                    let w = [side(b, c), side(c, a), side(a, b)];
                    let (at, within) = (y * width as usize + x, w.iter().all(|&w| w >= -1e-4));
                    if within || !inside[at] {
                        let w = w.map(|w| w.max(0.0));
                        let value = (0..3).map(|k| w[k] * share[k]).sum::<f32>() / w.iter().sum::<f32>();
                        out[at] = if within { value } else { out[at].max(value) };
                        inside[at] |= within;
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_colours_darker_than_the_mean_are_lifted_toward_the_shadow() {
        let colour = Colour { side: (3, 1), pixels: vec![[0.2; 3], [0.5; 3], [0.8; 3]], mean: [0.5; 3], front: [0.8; 3], least: [0.2; 3] };
        let shadow = [1.0, 0.5, 0.5];
        let read = |rest: Vec<u8>| -> Vec<u8> {
            let mut reader = png::Decoder::new(Cursor::new(&rest[..])).read_info().unwrap();
            let mut data = vec![0; reader.output_buffer_size().unwrap()];
            reader.next_frame(&mut data).unwrap();
            data
        };
        let out = read(colour.rest(shadow).unwrap());
        // A color with no shadow (red) stays as is
        assert_eq!([out[0], out[3], out[6]], [0.0, 0.3, 0.6].map(byte));
        // Only colors darker than the mean brighten, by their gap from the mean and the shadow darkening
        assert_eq!([out[1], out[4], out[7]], [LIFT * 0.3 * (1.0 - linear(0.5)), 0.3, 0.6].map(byte));
    }

    #[test]
    fn halving_mixes_neighbours_sideways_in_proportion_to_brightness() {
        let p = halved(Pixels { width: 4, height: 2, depth: 1, data: vec![0, 255, 100, 100, 40, 40, 0, 0] });
        assert_eq!((p.width, p.height, p.data), (2, 2, vec![byte(0.5), 100, 40, 0]));
        assert_eq!(halved(Pixels { width: 1, height: 1, depth: 3, data: vec![1, 2, 3] }).data, [1, 2, 3]);
    }

    #[test]
    fn colours_go_there_and_back() {
        assert!((0..=255u8).all(|v| byte(table()[usize::from(v)]) == v));
        assert_eq!((byte(-1.0), byte(2.0)), (0, 255));
    }
}
