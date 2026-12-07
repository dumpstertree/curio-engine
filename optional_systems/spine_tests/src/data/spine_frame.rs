#[cfg(test)]
mod tests {
    use spine::{SpineFrame, SpineMesh};

    #[test]
    fn bounds_span_every_mesh() {
        let a = SpineMesh::new(vec![[0.0, 0.0, 0.0], [1.0, 2.0, 0.0]], vec![[0.0, 0.0]; 2], vec![]);
        let b = SpineMesh::new(vec![[-3.0, 1.0, -0.01]], vec![[0.0, 0.0]], vec![]);
        assert_eq!(SpineFrame::new(vec![a, b]).bounds(), Some([-3.0, 0.0, 1.0, 2.0]));
    }

    #[test]
    fn an_empty_frame_has_no_bounds() {
        assert_eq!(SpineFrame::new(Vec::new()).bounds(), None);
    }
}
