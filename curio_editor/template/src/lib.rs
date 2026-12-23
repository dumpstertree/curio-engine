use curio_core::{AssetDatabaseListing, Assets, ButtonCode, Curio, Formation, Identity, InputMapping, Version};
use curio_entry::curio_entry;
use gameplay::system_component_default_gameplay::SystemComponentDefaultGameplay;
use input::SystemComponentDefaultInput;
use networking::SystemComponentDefaultNetworking;
use rendering::SystemComponentDefaultGraphics;
use time::SystemComponentDefaultTime;

mod events;
mod player;
mod scene;

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

/// Called by the editor to start the game. Habits, such as `Scene` and `Player`, register themselves.
#[curio_entry]
pub fn curio() -> Curio {
    Assets::append_listing_group(generated_assets());

    // what each action is called, and its key; `Player` reads them by name
    let keys = [("forward", ButtonCode::KeyW), ("back", ButtonCode::KeyS), ("left", ButtonCode::KeyA), ("right", ButtonCode::KeyD)];
    let keys = keys.map(|(action, key)| (action.to_string(), key));

    Curio::create()
        .identity(Identity::new("{{crate}}", "", Version::new(0, 1, 0)))
        .plugin(SystemComponentDefaultTime::new())
        .plugin(SystemComponentDefaultGraphics::new())
        .plugin(SystemComponentDefaultInput::new())
        .plugin(SystemComponentDefaultNetworking::new())
        .plugin(SystemComponentDefaultGameplay::<events::GameEvents, events::UiEvents>::new())
        .formation(Formation::template_local_single(InputMapping::new(keys.to_vec(), vec![])))
        .imbue()
}

pub fn register_built_in_component() {}
pub fn register_built_in_ecs() {}
