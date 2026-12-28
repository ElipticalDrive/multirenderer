use super::*;

#[test]
fn a_point_of_a_pixel_s_ray_is_seen_at_that_pixel() {
    let view = View { eye: [-30.0, 12.0, -40.0], target: [2.5, 0.5, 0.5], shift: 0.25, height: 20.0, ..View::EMPTY };
    let cam = Orthographic::of(&view);
    camera::pixel_holds(&cam);
    assert_eq!(cam.pixel([-62.5, 23.5, -80.5], [33, 33]), None);
}
