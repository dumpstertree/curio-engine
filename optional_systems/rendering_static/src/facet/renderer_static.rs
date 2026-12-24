use crate::ModelAsset;
use curio_core::{Assets, Color, FieldState, Matrix4x4};
use ext_rendering::DrawCall;
use facet::facet;
use gameplay::traits::field_override::FieldOverride;
use std::sync::Arc;

#[facet]
pub struct RendererStatic {
    pub asset: Option<Arc<ModelAsset>>,
    pub tint: Color,
    /// Off leaves the meshes out of the sun and point light shadow maps; they are still drawn and shadowed.
    pub cast_shadows: bool,
}

impl FieldOverride for RendererStatic {
    fn apply(&mut self, field: &str, value: &str) {
        let value = value.trim();
        match field {
            "asset" => {
                // ignore unknown names rather than panicking on the lookup (matches RendererDynamic/RendererImage)
                if let Some(uid) = Assets::try_lookup_key_for_name(value) {
                    self.asset = Some(Assets::load_asset::<ModelAsset>(&uid));
                }
            }
            "tint" => self.tint = value.parse().unwrap_or(self.tint),
            "cast_shadows" => self.cast_shadows = value.parse().unwrap_or(self.cast_shadows),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        // NOTE: asset is intentionally not serialized here. There is no uid stored on the asset to
        // round-trip, and a placeholder value would be fed back through apply() as a uid lookup and
        // panic (see FormBuilder3D::facet re-applying state onto an existing facet).
        vec![FieldState::new("tint", self.tint), FieldState::new("cast_shadows", self.cast_shadows)]
    }
}

impl RendererStatic {
    pub fn default() -> RendererStatic {
        RendererStatic {
            asset: None,
            tint: Color::white(),
            cast_shadows: true,
            owner: None,
        }
    }
    pub fn builder() -> RendererStaticBuilder {
        RendererStaticBuilder { asset: None, tint: Color::white(), cast_shadows: true }
    }
    /// What it looks like with its transform at `matrix`: a draw call per mesh. The game and the editor both draw this.
    pub fn draw_calls(&self, matrix: &Matrix4x4) -> impl Iterator<Item = DrawCall> {
        self.asset
            .iter()
            .flat_map(|asset| asset.parts())
            .map(|(mesh, material)| DrawCall::draw_mesh_single(mesh.clone(), material.clone(), *matrix, self.tint, self.cast_shadows))
    }
}

pub struct RendererStaticBuilder {
    asset: Option<Arc<ModelAsset>>,
    tint: Color,
    cast_shadows: bool,
}

impl RendererStaticBuilder {
    pub fn asset(mut self, asset: Option<Arc<ModelAsset>>) -> Self {
        self.asset = asset;
        self
    }
    pub fn tint(mut self, tint: Color) -> Self {
        self.tint = tint;
        self
    }
    pub fn cast_shadows(mut self, cast_shadows: bool) -> Self {
        self.cast_shadows = cast_shadows;
        self
    }
    pub fn build(self) -> RendererStatic {
        RendererStatic {
            asset: self.asset,
            tint: self.tint,
            cast_shadows: self.cast_shadows,
            owner: None,
        }
    }
}
