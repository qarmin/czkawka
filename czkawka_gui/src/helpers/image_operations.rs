use std::cmp::Ordering;

use czkawka_core::re_exported::{ColorType, Image as RustImage};
use gdk4::gdk_pixbuf::{InterpType, Pixbuf};
use glib::Bytes;
use gtk4::{Image, Widget, gdk_pixbuf::Colorspace, prelude::*};
use resvg::{
    tiny_skia,
    usvg::{Options, Resolvers, Tree},
};

use crate::gtk_traits::WidgetTraits;

const SIZE_OF_ICON: i32 = 18;
const TYPE_OF_INTERPOLATION: InterpType = InterpType::Tiles;

// TODO - verify if this needs to be executed for smaller items than requested size
pub(crate) fn resize_pixbuf_dimension(
    pixbuf: &Pixbuf,
    requested_size: (i32, i32),
    interp_type: InterpType,
) -> Option<Pixbuf> {
    let current_ratio = pixbuf.width() as f32 / pixbuf.height() as f32;
    let mut new_size;
    match current_ratio.total_cmp(&(requested_size.0 as f32 / requested_size.1 as f32)) {
        Ordering::Greater => {
            new_size = (requested_size.0, (pixbuf.height() * requested_size.0) / pixbuf.width());
            new_size = (std::cmp::max(new_size.0, 1), std::cmp::max(new_size.1, 1));
        }

        Ordering::Less | Ordering::Equal => {
            return Some(pixbuf.clone());
        }
    }
    pixbuf.scale_simple(new_size.0, new_size.1, interp_type)
}

fn svg_to_image(svg_data: &[u8]) -> Option<RustImage> {
    let opt = Options::default();
    let tree = Tree::from_data(svg_data, &opt, &Resolvers::default()).ok()?;

    let mut pixmap = tiny_skia::Pixmap::new(tree.size().width() as u32, tree.size().height() as u32)?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut (pixmap.as_mut()));

    RustImage::from_u8(pixmap.width(), pixmap.height(), ColorType::Rgba, pixmap.data().to_vec()).ok()
}

fn image_to_pixbuf(img: RustImage) -> Pixbuf {
    let (width, height) = (img.width(), img.height());
    let bytes = Bytes::from(&img.into_rgba8());

    let pixbuf = Pixbuf::from_bytes(
        &bytes,
        Colorspace::Rgb,
        true,
        8,
        width as i32,
        height as i32,
        (4 * width) as i32,
    );
    pixbuf
        .scale_simple(SIZE_OF_ICON, SIZE_OF_ICON, TYPE_OF_INTERPOLATION)
        .expect("Failed to scale pixbuf")
}

pub(crate) fn set_icon_of_button<P: IsA<Widget>>(button: &P, data: &'static [u8]) {
    let image = button.get_widget_of_type::<Image>(true);
    let dynamic_image = svg_to_image(data).expect("Failed to convert SVG data to DynamicImage");
    let pixbuf = image_to_pixbuf(dynamic_image);
    image.set_from_pixbuf(Some(&pixbuf));
}

pub(crate) fn svg_to_pixbuf(svg_data: &[u8], size: i32) -> Option<Pixbuf> {
    let dynamic_image = svg_to_image(svg_data)?;
    let (width, height) = (dynamic_image.width(), dynamic_image.height());
    let bytes = Bytes::from(&dynamic_image.into_rgba8());
    let pixbuf = Pixbuf::from_bytes(
        &bytes,
        Colorspace::Rgb,
        true,
        8,
        width as i32,
        height as i32,
        (4 * width) as i32,
    );
    pixbuf.scale_simple(size, size, TYPE_OF_INTERPOLATION)
}

pub(crate) fn get_pixbuf_from_image(image: RustImage) -> Pixbuf {
    let (width, height) = (image.width(), image.height());
    let bytes = Bytes::from(&image.into_rgba8());
    Pixbuf::from_bytes(
        &bytes,
        Colorspace::Rgb,
        true,
        8,
        width as i32,
        height as i32,
        (4 * width) as i32,
    )
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_pixbuf_from_image() {
        let image = RustImage::from_u8(1, 1, ColorType::Rgb, vec![0, 0, 0]).expect("Failed to create image");
        get_pixbuf_from_image(image);
    }
}
