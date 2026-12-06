#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use curio_core::{AssetCache, AssetDatabase, AssetPipeline, Gpu, Logger, Services, Severity};
    use gameplay::{
        form::Form,
        form_ref::FormRef,
        static_data::global_components::{get_global_ecs_instances, register_global_component},
    };
    use hecs::World;

    use crate::static_data::label_facet::LabelFacet;

    // the skipped-line warning logs through the Services singleton
    fn stand_up_services() {
        static SERVICES: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
            let null_void: *const () = std::ptr::null();
            let services: *mut Services = Box::into_raw(Box::new(Services {
                logger: Box::into_raw(Box::new(Logger::new(Severity::Info))),
                assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(10), AssetDatabase::new()))),
                gpu: Gpu {
                    device: null_void,
                    queue: null_void,
                    capture_texture: null_void,
                    capture_width: 0,
                    capture_height: 0,
                },
                fixed_delta_time: 0.0,
            }));
            Services::set(services);
            true
        });
        assert!(*SERVICES);
    }

    fn apply_lines(form: &Form, lines: &[&str]) {
        stand_up_services();
        register_global_component::<LabelFacet>();
        let add = get_global_ecs_instances("labelfacet").expect("LabelFacet registered");
        let mut form = form.clone();
        add(&mut form, &lines.iter().map(|l| l.to_string()).collect());
    }

    fn new_form() -> Form {
        let world = Rc::new(RefCell::new(World::new()));
        let entity = world.borrow_mut().spawn(());
        FormRef::new("label", world, entity)
    }

    #[test]
    fn value_keeps_everything_after_the_first_colon() {
        let form = new_form();
        apply_lines(&form, &["text:HP: 5"]);
        assert_eq!(form.get_facet::<LabelFacet>().unwrap().text, "HP: 5");
    }

    #[test]
    fn value_keeps_colons_when_editing_an_existing_facet() {
        let form = new_form();
        apply_lines(&form, &["text:first"]);
        apply_lines(&form, &["text:12:30"]);
        assert_eq!(form.get_facet::<LabelFacet>().unwrap().text, "12:30");
    }

    #[test]
    fn line_without_a_colon_is_skipped_not_a_panic() {
        let form = new_form();
        apply_lines(&form, &["text", "", "text:ok"]);
        assert_eq!(form.get_facet::<LabelFacet>().unwrap().text, "ok");
    }

    #[test]
    fn line_without_a_colon_on_an_existing_facet_is_skipped() {
        let form = new_form();
        apply_lines(&form, &["text:kept"]);
        apply_lines(&form, &["text"]);
        assert_eq!(form.get_facet::<LabelFacet>().unwrap().text, "kept");
    }
}
