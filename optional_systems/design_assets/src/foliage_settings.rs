use curio_core::Color;
use design_core::Foliage;
use ext_rendering::VegetationSettings;

/// What the vegetation shader is told of a designed layer.
pub fn foliage_settings(foliage: &Foliage) -> VegetationSettings {
    // a file's colours are sRGB, and the shader multiplies light
    let [r, g, b] = foliage.through_tint.rgb.map(|x| x.max(0.0).powf(2.2));
    VegetationSettings {
        through: foliage.through,
        through_tint: Color::new_01(r, g, b, 1.0),
        wrap: foliage.wrap,
        sheen: foliage.sheen,
        inner_dark: foliage.inner_dark,
        shade_from: foliage.shade_from,
        variation: foliage.variation,
        variation_size: foliage.variation_size,
        wind: foliage.wind,
        stiffness: foliage.stiffness,
        soft_normals: foliage.soft_normals,
        two_sided: foliage.two_sided,
    }
}
