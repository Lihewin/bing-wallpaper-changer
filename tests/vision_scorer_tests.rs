use bing_wallpaper_changer::vision::{score_image, RgbImage};

#[test]
fn dark_beats_light_for_dark_score() {
    let dark = RgbImage::solid((10, 10, 20), 128, 128);
    let light = RgbImage::solid((240, 240, 245), 128, 128);
    let d = score_image(&dark);
    let l = score_image(&light);
    assert!(d.dark_score > l.dark_score);
    assert!(l.light_score > d.light_score);
}

#[test]
fn high_contrast_dark_center() {
    let mut img = RgbImage::solid((200, 200, 210), 64, 64);
    for y in 16..48 {
        for x in 16..48 {
            let idx = ((y * 64 + x) * 3) as usize;
            img.pixels[idx..idx + 3].copy_from_slice(&[20, 20, 30]);
        }
    }
    let score = score_image(&img);
    assert!(score.dark_score > 30.0);
}
