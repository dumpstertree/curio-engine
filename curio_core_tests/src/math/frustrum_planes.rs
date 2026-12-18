#[cfg(test)]
mod tests {
    use curio_core::{Frustrum, FrustrumPlanes, Matrix4x4, Quaternion, Vector3};

    // a camera at the origin looking down -z (identity view), 90 degree fov, square, near 0.1, far 50
    fn planes() -> FrustrumPlanes {
        let projection = Frustrum::new(100, 100, cgmath::Deg(90.0), 0.1, 50.0);
        FrustrumPlanes::from_view_proj(Matrix4x4::from_cgmath(projection.calc_matrix()).model)
    }

    fn unit_box_at(x: f32, y: f32, z: f32) -> bool {
        let m = Matrix4x4::new(Vector3::new(x, y, z), Quaternion::identity(), Vector3::one());
        planes().intersects_aabb(Vector3::new(-0.5, -0.5, -0.5), Vector3::new(0.5, 0.5, 0.5), &m)
    }

    #[test]
    fn a_box_in_front_of_the_camera_is_inside() {
        assert!(unit_box_at(0.0, 0.0, -5.0));
    }

    #[test]
    fn a_box_behind_the_camera_is_outside() {
        assert!(!unit_box_at(0.0, 0.0, 5.0));
    }

    #[test]
    fn a_box_off_to_each_side_is_outside() {
        assert!(!unit_box_at(20.0, 0.0, -5.0));
        assert!(!unit_box_at(-20.0, 0.0, -5.0));
        assert!(!unit_box_at(0.0, 20.0, -5.0));
        assert!(!unit_box_at(0.0, -20.0, -5.0));
    }

    #[test]
    fn a_box_past_the_far_plane_is_outside() {
        assert!(!unit_box_at(0.0, 0.0, -60.0));
    }

    #[test]
    fn a_box_straddling_an_edge_is_inside() {
        // the 90 degree side plane is x = -z, and the box reaches back to z -5.5, where the edge is at x 5.5
        assert!(unit_box_at(5.3, 0.0, -5.0));
        assert!(!unit_box_at(6.1, 0.0, -5.0));
    }

    #[test]
    fn the_model_scale_grows_the_box() {
        // a box well outside the edge, made wide enough by its scale to reach back in
        let m = Matrix4x4::new(Vector3::new(8.0, 0.0, -5.0), Quaternion::identity(), Vector3::new(8.0, 1.0, 1.0));
        assert!(planes().intersects_aabb(Vector3::new(-0.5, -0.5, -0.5), Vector3::new(0.5, 0.5, 0.5), &m));
        let thin = Matrix4x4::new(Vector3::new(8.0, 0.0, -5.0), Quaternion::identity(), Vector3::one());
        assert!(!planes().intersects_aabb(Vector3::new(-0.5, -0.5, -0.5), Vector3::new(0.5, 0.5, 0.5), &thin));
    }

    #[test]
    fn a_sphere_is_inside_until_it_no_longer_reaches_a_plane() {
        // the side plane at z -5 is x 5, and the plane x = -z leans at 45 degrees, so a sphere's reach along x is radius * sqrt(2)
        assert!(planes().intersects_sphere(Vector3::new(0.0, 0.0, -5.0), 0.1));
        assert!(planes().intersects_sphere(Vector3::new(6.0, 0.0, -5.0), 1.0));
        assert!(!planes().intersects_sphere(Vector3::new(7.0, 0.0, -5.0), 1.0));
        assert!(!planes().intersects_sphere(Vector3::new(0.0, 0.0, 3.0), 2.0));
        assert!(planes().intersects_sphere(Vector3::new(0.0, 0.0, 3.0), 4.0));
    }
}
