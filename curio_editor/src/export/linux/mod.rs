//! Linux games are AppImages: one file with the game and the shared libraries a system may not have.
mod app_dir;
mod app_image;
mod platform;
mod runtime;
mod shared_libraries;

pub use app_dir::AppDir;
pub use app_image::write_app_image;
pub use platform::Linux;
pub use shared_libraries::SharedLibraries;
