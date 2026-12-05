use crate::atlas::TextureAtlas;
use convert_case::{Case, Casing};
use glium::glutin::surface::WindowSurface;
use glium::texture::{Texture2dArray, UncompressedFloatFormat};
use glium::uniforms::Sampler;
use glium::Display;
use image::RgbaImage;
use log::warn;
use strum::IntoEnumIterator;
use strum_macros::EnumIter;

pub struct TextureManager {
    atlas: TextureAtlas,
}

impl TextureManager {
    pub fn new(display: &Display<WindowSurface>) -> Self {
        let mut atlas = TextureAtlas::new(display, UncompressedFloatFormat::U8U8U8U8, 512, 512, 8);
        for t in TextureHandle::iter() {
            let img = match image::open(format!("res/textures/{}.png", format!("{:?}", t).to_case(Case::Snake))) {
                Ok(img) => img.into_rgba8(),
                Err(e) => {
                    warn!("Couldn't load texture {:?}: {}", t, e);
                    let mut img = RgbaImage::new(512, 512);
                    for x in 0..512 {
                        for y in 0..512 {
                            if x < 512 / 2 {
                                if y < 512 / 2 {
                                    img.get_pixel_mut(x, y).0 = [255, 0, 255, 255];
                                } //
                                else {
                                    img.get_pixel_mut(x, y).0 = [0, 0, 0, 255];
                                }
                            } //
                            else {
                                if y < 512 / 2 {
                                    img.get_pixel_mut(x, y).0 = [0, 0, 0, 255];
                                } //
                                else {
                                    img.get_pixel_mut(x, y).0 = [255, 0, 255, 255];
                                }
                            }
                        }
                    }
                    img
                }
            };
            let width = img.width();
            let height = img.height();
            let pixels = img.into_raw().as_chunks::<4>().0.into_iter().map(|c| {
                (c[0], c[1], c[2], c[3])
            }).collect::<Vec<_>>();
            let id = atlas.store_texture(display, &pixels, width, height);
            if id != t as u32 {
                warn!("Texture {:?} was stored as the wrong id. Expected {}, got {}", t, t as u32, id);
            }
        }
        Self {
            atlas,
        }
    }

    pub fn sampler(&'_ self) -> Sampler<'_, Texture2dArray> {
        self.atlas.sampler()
    }
}

#[repr(u8)]
#[derive(Copy, Clone, EnumIter, Debug)]
pub enum TextureHandle {
    ButtonChar = 0,
    ButtonBrush,
    ButtonClose,
    ButtonSave,
}