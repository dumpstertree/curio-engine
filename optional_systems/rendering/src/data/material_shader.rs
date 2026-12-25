/// Which built-in shader a material draws with, resolved once from its shader path so drawing compares no strings
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MaterialShader {
    Lit,
    Unlit,
    Vegetation,
    Unknown,
}
impl MaterialShader {
    pub fn from_path(shader_module_path: &str) -> MaterialShader {
        match shader_module_path {
            "shader_module_lit" => MaterialShader::Lit,
            "shader_module_unlit" => MaterialShader::Unlit,
            "shader_module_vegetation" => MaterialShader::Vegetation,
            _ => MaterialShader::Unknown,
        }
    }
}
