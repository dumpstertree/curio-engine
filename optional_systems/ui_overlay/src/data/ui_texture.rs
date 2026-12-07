/// What one run of the pass's vertices samples.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum UiTexture {
    /// the shared font atlas, also bound for flat boxes, which sample nothing
    Font,
    /// an Image box's texture asset uid
    Image(i16),
    /// a Spine box's `SpineAsset` uid, for the atlas page baked into it
    Spine(i16),
}
