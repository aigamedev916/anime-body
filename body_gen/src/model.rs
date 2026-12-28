//! The built model. The conversion library and games receive only the data here.

use crate::Params;
use crate::{Error, Twist};
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

/// How fine the mesh is. `Light` if nothing is chosen. The counts change a little from version to version
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Triangles {
    /// Reduced to about 80,000 triangles, thin parts such as eyebrows and eyelashes included
    #[default]
    Light,
    /// Reduced less: about 150,000 triangles. Not related to the standard body
    Standard,
    /// The mesh as made, not reduced: about 530,000 triangles
    Original,
}

/// Image that paints a part. UV is the position in that image. The number (`as usize`) is the order in the [`Look`] arrays
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    /// Skin from the neck down
    Body,
    /// Skin of the head and inside of the mouth
    Head,
    /// Parts such as eyes, teeth and eyebrows
    Features,
}

/// One part (in order: head, inside of mouth, body, white of eye, iris, eye highlight, teeth, tongue, eyelashes, eyelid fold, lower eyelashes, eyebrows)
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub name: String,
    pub picture: Picture,
    /// Triangles of this part (a range in [`Model::triangles`])
    pub triangles: Range<usize>,
}

/// One bone. Every bone is oriented the same as the body (no rotation)
#[derive(Debug, Clone, PartialEq)]
pub struct Bone {
    /// VRM 1.0 humanoid bone name. A helper bone has the parent name plus `Twist1`, `Swing1` and so on
    pub name: String,
    /// Parent bone index. The top bone has none
    pub parent: Option<usize>,
    /// Joint position (m)
    pub place: [f32; 3],
    /// For a twist helper bone, the twist it copies. Humanoid bones have none. Helper bones follow the humanoid bones
    pub twist: Option<Twist>,
}

/// One expression. The points in `points` move by `moves`, scaled by the strength and added
#[derive(Debug, Clone, PartialEq)]
pub struct Expression {
    pub name: String,
    pub points: Vec<u32>,
    pub moves: Vec<[f32; 3]>,
}

/// One PNG image. People with the same irises share the contents, so copying does not add up
#[derive(Clone, PartialEq)]
pub struct Image {
    /// Contents of the PNG file. Can be put into GLB and the like as is
    pub png: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
}

impl Image {
    pub(crate) fn read(name: &str, png: Vec<u8>) -> Result<Self, Error> {
        let size = |at: usize| png.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
        match (png.starts_with(b"\x89PNG\r\n\x1a\n"), size(16), size(20)) {
            (true, Some(width), Some(height)) if width > 0 && height > 0 => Ok(Image { width, height, png: png.into() }),
            _ => Err(Error::Data(format!("{name} is not a PNG image"))),
        }
    }
}

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Image({} x {}, {} bytes)", self.width, self.height, self.png.len())
    }
}

/// Images and materials. The same for everyone, except that the items of the irises change the picture with the eyes (only the normal maps differ by triangle count).
///
/// For the body and head, `colours` multiplies the skin color ([`Skin`]). White areas stay plain skin. The body image has only the underwear color, so without it you get skin without underwear.
/// Parts such as eyes are drawn in the `colours` color without shading.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// Colors (sRGB). Body, head, parts, in that order ([`Picture`])
    pub colours: [Image; 3],
    /// Normal maps (green is up), same order. Read with [`Model::normals`] and [`Model::tangents`]. They hold the relief lost in triangle reduction and the fine relief of the skin
    pub normal_maps: [Image; 3],
    /// Share of the nose highlight (grayscale, same positions as the head image). After shading, the color moves toward `light_colour` by this share. Removed inside the first shadow step
    pub light: Image,
    /// Highlight color (sRGB, 0 to 1)
    pub light_colour: [f32; 3],
    pub skin: Skin,
}

/// Skin material. Colors are sRGB 0 to 1. The sample calculation is the page shader `view.js` (originally lilToon shader settings with two shadow steps and one multiplied MatCap)
#[derive(Debug, Clone, PartialEq)]
pub struct Skin {
    /// Color of the first shadow step, brightness at the shadow border (0 to 1), blur width of the border
    pub shadow: [f32; 3],
    pub border: f32,
    pub blur: f32,
    /// Color of the band at the shadow border, and its width
    pub band: [f32; 3],
    pub band_range: f32,
    /// Second shadow step
    pub shadow2: [f32; 3],
    pub border2: f32,
    pub blur2: f32,
    /// Skin color image (sRGB) looked up by surface direction (x and y as seen by the viewer). Multiplied
    pub matcap: Image,
}

/// Model of one person. Units are m, up is +Y, the face points to +Z (body left is +X), soles at y=0, arms stretched straight out to the sides
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub points: Vec<[f32; 3]>,
    /// Point normals (length 1). For every triangle count, those of the mesh before reduction. Only around the nose they are smoother than the shape, for shading
    pub normals: Vec<[f32; 3]>,
    /// Smooth direction (length 1) used only for shadow calculation, and its share (0 to 1). Move the shading direction (after reading the normal map) toward this direction by the share,
    /// then decide how the light hits. Nonzero only on the front of the face and the neck. The same for everyone (from the standard body). Without it, side light breaks the shadows of the eye sockets and mouth corners into patches. Look up the MatCap with the direction before moving it
    pub shade: Vec<[f32; 4]>,
    /// Right direction of the normal map (length 1) and sign (1 or −1). The up direction is cross(normal, right) × sign. Same as glTF `TANGENT`
    pub tangents: Vec<[f32; 4]>,
    /// Position in the image (0 to 1, origin at the bottom left)
    pub uv: Vec<[f32; 2]>,
    /// Three point indices each. Counterclockwise seen from the front. Ordered by part
    pub triangles: Vec<[u32; 3]>,
    pub parts: Vec<Part>,
    pub bones: Vec<Bone>,
    /// Indices ([`Model::bones`]) and weights of the bones that move each point. Up to 4 per point, summing to 1. Unused slots have weight 0
    pub bone_index: Vec<[u8; 4]>,
    pub bone_weight: Vec<[f32; 4]>,
    pub expressions: Vec<Expression>,
    pub look: Look,
    /// All the input used to build this model
    pub params: Params,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_knows_its_size() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend([0, 0, 2, 0, 0, 0, 1, 0]);
        let image = Image::read("t", png.clone()).unwrap();
        assert_eq!((image.width, image.height, image.png.len()), (512, 256, 24));
        assert!(Image::read("t", png[..23].to_vec()).is_err());
        png[1] = b'X';
        assert!(Image::read("t", png).is_err());
        assert_eq!([Picture::Body, Picture::Head, Picture::Features].map(|p| p as usize), [0, 1, 2]);
    }
}
