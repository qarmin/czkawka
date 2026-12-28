//! Made-up pictures for the results of Similar Images: a sky, a sun and hills drawn in memory, similar ones from the
//! same scene with small changes, so Compare has something to show without reading a file. Also the difference of
//! each pair in a group, for the Diff view.

use zelazo::{
    raster::Frame,
    scene::{MemoryAssets, Rgba8Image},
    shell::WindowIcon,
};

use crate::data::{Row, Tool};

pub const WIDTH: u32 = 320;
pub const HEIGHT: u32 = 180;

/// The scene and the variant of each made-up file: variants of a scene differ a little.
const PICTURES: [(&str, u8, u8); 9] = [
    ("IMG_0001.jpg", 0, 0),
    ("IMG_0001_small.jpg", 0, 1),
    ("holiday.jpg", 0, 2),
    ("sunset.png", 1, 0),
    ("sunset_edited.png", 1, 1),
    ("mountains.jpg", 2, 0),
    ("mountains_copy.jpg", 2, 1),
    ("mountains_hdr.jpg", 2, 2),
    ("mountains_old.jpg", 2, 3),
];

/// The picture of the About screen: Slint draws its raster logo, whose lettering is larger than the SVG's.
pub const LOGO_SOURCE: &str = "picture:about-logo";
const LOGO_PNG: &[u8] = include_bytes!("../widgets/assets/logo_flag_name_vertical.png");
/// `krokiet_logo_flag.png` of Krokiet made smaller.
const WINDOW_ICON_PNG: &[u8] = include_bytes!("../widgets/assets/window_icon.png");

fn decode(png: &[u8]) -> Option<Rgba8Image> {
    let frame = Frame::from_png(png).ok()?;
    let data = frame
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| {
            let alpha = u32::from(pixel[3]);
            let straight = |channel: u8| {
                (u32::from(channel) * 255 + alpha / 2)
                    .checked_div(alpha)
                    .map_or(0, |value| value.min(255) as u8)
            };
            [straight(pixel[0]), straight(pixel[1]), straight(pixel[2]), pixel[3]]
        })
        .collect();
    Some(Rgba8Image {
        width: frame.width(),
        height: frame.height(),
        data,
    })
}

fn logo() -> Option<Rgba8Image> {
    decode(LOGO_PNG)
}

pub fn window_icon() -> Option<WindowIcon> {
    let image = decode(WINDOW_ICON_PNG)?;
    WindowIcon::new(image.data, image.width, image.height)
}

pub fn source(name: &str) -> String {
    format!("picture:{name}")
}

pub fn diff_source(left: &str, right: &str) -> String {
    let (first, second) = if left <= right { (left, right) } else { (right, left) };
    format!("picture-diff:{first}|{second}")
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn draw(scene: u8, variant: u8) -> Rgba8Image {
    let (top, bottom, sun, hill, phase) = match scene {
        0 => (
            [60.0, 120.0, 220.0],
            [190.0, 220.0, 250.0],
            [255.0, 230.0, 120.0],
            [60.0, 140.0, 70.0],
            0.0,
        ),
        1 => (
            [40.0, 30.0, 90.0],
            [250.0, 140.0, 80.0],
            [255.0, 200.0, 90.0],
            [50.0, 40.0, 60.0],
            1.3,
        ),
        _ => (
            [110.0, 150.0, 200.0],
            [230.0, 235.0, 240.0],
            [255.0, 255.0, 235.0],
            [90.0, 100.0, 120.0],
            2.6,
        ),
    };
    let variant = f32::from(variant);
    let (shift, light, sun_x) = (variant * 4.0, 1.0 - variant * 0.06, 0.7 - variant * 0.03);
    let mut data = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let (fx, fy) = ((x as f32 + shift) / WIDTH as f32, y as f32 / HEIGHT as f32);
            let mut color = mix(top, bottom, fy);
            let (dx, dy) = (fx - sun_x, fy - 0.3);
            if (dx * dx * 3.2 + dy * dy).sqrt() < 0.12 {
                color = sun;
            }
            let ridge = 0.62 + 0.12 * (fx * 7.0 + phase).sin() + 0.05 * (fx * 19.0 + phase * 2.0).sin();
            if fy > ridge {
                color = mix(hill, [20.0, 30.0, 25.0], (fy - ridge) * 1.5);
            }
            data.extend(color.map(|channel| (channel * light).clamp(0.0, 255.0) as u8));
            data.push(255);
        }
    }
    Rgba8Image {
        width: WIDTH,
        height: HEIGHT,
        data,
    }
}

/// How far apart two pictures are, pixel by pixel and brightened so small differences show.
fn difference(left: &Rgba8Image, right: &Rgba8Image) -> Rgba8Image {
    let data = left
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .zip(right.data.as_chunks::<4>().0)
        .flat_map(|(a, b)| {
            let channel = |index: usize| {
                let (p, q) = (a.get(index).copied().unwrap_or(0), b.get(index).copied().unwrap_or(0));
                (u16::from(p.abs_diff(q)) * 4).min(255) as u8
            };
            [channel(0), channel(1), channel(2), 255]
        })
        .collect();
    Rgba8Image {
        width: left.width,
        height: left.height,
        data,
    }
}

/// `assets` with every made-up picture and the difference of each pair of pictures in the same group.
pub fn pictures() -> MemoryAssets {
    let mut assets = MemoryAssets::default();
    if let Some(logo) = logo() {
        assets = assets.with(LOGO_SOURCE, logo);
    }
    let drawn: Vec<(&str, u8, Rgba8Image)> = PICTURES
        .iter()
        .map(|(name, scene, variant)| (*name, *scene, draw(*scene, *variant)))
        .collect();
    let mut assets = drawn.iter().fold(assets, |assets, (name, _, image)| {
        assets.with(&source(name), image.clone())
    });
    for (index, (left, scene, left_image)) in drawn.iter().enumerate() {
        for (right, other, right_image) in drawn.iter().skip(index + 1) {
            if scene == other {
                assets = assets.with(&diff_source(left, right), difference(left_image, right_image));
            }
        }
    }
    assets
}

/// The file name of a result row of Similar Images.
pub fn name(row: &Row) -> String {
    let column = Tool::SimilarImages
        .columns()
        .iter()
        .position(|(column, _)| *column == crate::data::Column::FileName)
        .unwrap_or(3);
    row.value(column).into_owned()
}
