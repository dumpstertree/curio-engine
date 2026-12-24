#[cfg(test)]
mod tests {
    use crate::design::{fetch, unlink, DesignKeys, DesignSource, DesignSources, DesignState, ImportReport, ImportTarget};
    use crate::fake_server::FakeServer;
    use crate::figma;
    use crate::meta_file::{get_or_create_meta, read_meta, write_meta, MetaFile};
    use serde_json::{json, Value};
    use std::{collections::BTreeMap, fs, path::Path};

    const FILE: &str = "11111111-1111-1111-1111-111111111111";
    const PAGE: &str = "22222222-2222-2222-2222-222222222222";
    const HUD: &str = "33333333-3333-3333-3333-333333333333";
    const SHOP: &str = "44444444-4444-4444-4444-444444444444";
    const ICON: &str = "55555555-5555-5555-5555-555555555555";
    const MEDIA: &str = "66666666-6666-6666-6666-666666666666";
    const ROOT: &str = "00000000-0000-0000-0000-000000000000";

    struct Fixture {
        server: FakeServer,
        dir: tempfile::TempDir,
    }

    impl Fixture {
        fn new() -> Fixture {
            let fixture = Fixture {
                server: FakeServer::start(),
                dir: tempfile::tempdir().unwrap(),
            };
            fs::create_dir(fixture.dir.path().join("assets")).unwrap();
            fixture.serve(&[HUD, SHOP], "#ff0000", MEDIA);
            let mut png = std::io::Cursor::new(vec![]);
            image::RgbaImage::new(3, 5)
                .write_to(&mut png, image::ImageFormat::Png)
                .unwrap();
            fixture
                .server
                .put(&format!("/assets/by-file-media-id/{MEDIA}"), png.into_inner());
            fixture
        }

        fn serve(&self, boards: &[&str], color: &str, media: &str) {
            let mut objects = json!({ROOT: {"shapes": boards}});
            for (i, (id, name)) in [(HUD, "Main HUD"), (SHOP, "Shop")].into_iter().enumerate() {
                objects[id] = json!({"type": "frame", "name": name, "x": 1000.0 * i as f64, "y": 50.0, "width": 320.0, "height": 200.0, "shapes": [], "fills": [{"fill-color": color}]});
            }
            objects[HUD]["shapes"] = json!([ICON]);
            objects[ICON] = json!({"type": "rect", "name": "Icon", "x": 10.0, "y": 70.0, "width": 16.0, "height": 16.0, "fills": [{"fill-image": {"id": media, "mtype": "image/png"}}]});
            let file = json!({"name": "Game UI", "data": {"pages": [PAGE], "pages-index": {PAGE: {"objects": objects}}}});
            self.server
                .put(&format!("/api/rpc/command/get-file?id={FILE}"), file.to_string());
        }

        fn project(&self) -> String {
            self.dir.path().to_string_lossy().to_string()
        }

        fn source(&self) -> DesignSource {
            let url = format!("{}/#/workspace?team-id=x&file-id={FILE}&page-id={PAGE}", self.server.host);
            DesignSource::new(&url, "assets/ui", false).unwrap()
        }

        fn fetch(&self) -> Result<ImportReport, String> {
            fetch(&self.project(), &self.source(), "secret", &|_| {})
        }

        fn read(&self, file: &str) -> String {
            fs::read_to_string(self.dir.path().join(file)).unwrap()
        }

        fn meta(&self, file: &str) -> MetaFile {
            read_meta(&self.dir.path().join(file).to_string_lossy()).unwrap()
        }

        /// Every file under assets/ with what is in it.
        fn files(&self) -> BTreeMap<String, Vec<u8>> {
            let mut files = BTreeMap::new();
            let mut folders = vec![self.dir.path().join("assets")];
            while let Some(folder) = folders.pop() {
                for entry in fs::read_dir(folder).unwrap().flatten() {
                    if entry.path().is_dir() {
                        folders.push(entry.path());
                    } else {
                        let name = entry
                            .path()
                            .strip_prefix(self.dir.path())
                            .unwrap()
                            .to_string_lossy()
                            .to_string();
                        files.insert(name, fs::read(entry.path()).unwrap());
                    }
                }
            }
            files
        }
    }

    #[test]
    fn a_first_fetch_writes_a_composition_for_each_board() {
        let fixture = Fixture::new();
        let report = fixture.fetch().unwrap();
        assert_eq!((report.name.as_str(), report.added, report.updated), ("Game UI", 2, 0), "{report:?}");
        let names: Vec<String> = fixture.files().into_keys().collect();
        let expected = ["assets/ui/images/icon.png", "assets/ui/images/icon.png.meta", "assets/ui/main_hud.comp", "assets/ui/main_hud.comp.meta", "assets/ui/shop.comp", "assets/ui/shop.comp.meta"];
        assert_eq!(names, expected);

        let icon = fixture.meta("assets/ui/images/icon.png");
        assert!(
            fixture
                .read("assets/ui/main_hud.comp")
                .contains(&format!("image: {}", icon.id)),
            "the composition shows its texture"
        );
        let link = fixture.meta("assets/ui/shop.comp").link.unwrap();
        assert_eq!((link.design, link.node.as_str(), link.gone), (fixture.source().key(), SHOP, false));
        // the second board lies far to the right on the page, which is no place for it on a screen
        assert!(!fixture.read("assets/ui/shop.comp").contains("1000"), "{}", fixture.read("assets/ui/shop.comp"));
    }

    #[test]
    fn an_unchanged_design_changes_nothing() {
        let fixture = Fixture::new();
        fixture.fetch().unwrap();
        let before = fixture.files();
        let report = fixture.fetch().unwrap();
        assert_eq!((report.added, report.updated, report.unchanged), (0, 0, 2));
        assert_eq!(fixture.files(), before);
    }

    #[test]
    fn a_fetch_updates_the_same_file_after_it_was_moved_and_renamed() {
        let fixture = Fixture::new();
        fixture.fetch().unwrap();
        let id = fixture.meta("assets/ui/shop.comp").id;
        for end in ["", ".meta"] {
            let path = |file: &str| fixture.dir.path().join(format!("{file}{end}"));
            fs::rename(path("assets/ui/shop.comp"), path("assets/store.comp")).unwrap();
        }
        fixture.serve(&[HUD, SHOP], "#00ff00", MEDIA);
        let report = fixture.fetch().unwrap();
        assert_eq!((report.added, report.updated), (0, 2));
        assert!(fixture.read("assets/store.comp").contains("#00ff00"));
        assert_eq!(fixture.meta("assets/store.comp").id, id);
        assert!(!fixture.dir.path().join("assets/ui/shop.comp").exists());
    }

    #[test]
    fn a_board_deleted_in_the_design_is_kept_and_marked_until_it_is_back() {
        let fixture = Fixture::new();
        fixture.fetch().unwrap();
        let text = fixture.read("assets/ui/shop.comp");
        fixture.serve(&[HUD], "#ff0000", MEDIA);
        assert_eq!(fixture.fetch().unwrap().gone, ["shop.comp"]);
        assert_eq!(fixture.read("assets/ui/shop.comp"), text);
        assert!(fixture.meta("assets/ui/shop.comp").link.unwrap().gone);
        fixture.serve(&[HUD, SHOP], "#ff0000", MEDIA);
        assert!(fixture.fetch().unwrap().gone.is_empty());
        assert!(!fixture.meta("assets/ui/shop.comp").link.unwrap().gone);
    }

    #[test]
    fn a_failed_fetch_leaves_the_project_as_it_was() {
        let fixture = Fixture::new();
        fixture.fetch().unwrap();
        let before = fixture.files();
        let page = format!("/api/rpc/command/get-file?id={FILE}");
        for answer in [None, Some("not json"), Some("{}")] {
            fixture.server.pages.lock().unwrap().remove(&page);
            if let Some(answer) = answer {
                fixture.server.put(&page, answer);
            }
            assert!(fixture.fetch().is_err());
            assert_eq!(fixture.files(), before);
        }
    }

    #[test]
    fn the_key_is_only_sent_for_the_design_and_its_images() {
        let fixture = Fixture::new();
        fixture.fetch().unwrap();
        let requests = fixture.server.requests.lock().unwrap().clone();
        assert!(requests.iter().all(|(_, key)| key == "Token secret"), "{requests:?}");
        // an image is fetched once, and one whose id would lead elsewhere never
        fixture.fetch().unwrap();
        fixture.serve(&[HUD, SHOP], "#ff0000", "../api/rpc/command/get-profile");
        let report = fixture.fetch().unwrap();
        assert!(report.warnings.iter().any(|x| x.contains("'Icon'")), "{report:?}");
        let requests = fixture.server.requests.lock().unwrap().clone();
        assert_eq!(
            requests
                .iter()
                .filter(|(path, _)| !path.contains("get-file"))
                .count(),
            1,
            "{requests:?}"
        );
        for file in fixture.files().values() {
            assert!(!String::from_utf8_lossy(file).contains("secret"));
        }
    }

    #[test]
    fn unlinked_compositions_become_ordinary_files() {
        let fixture = Fixture::new();
        fixture.fetch().unwrap();
        let id = fixture.meta("assets/ui/shop.comp").id;
        unlink(&fixture.project(), "figma:other").unwrap();
        assert!(fixture.meta("assets/ui/shop.comp").link.is_some());
        unlink(&fixture.project(), &fixture.source().key()).unwrap();
        let meta = fixture.meta("assets/ui/shop.comp");
        assert_eq!((meta.id, meta.link), (id, None));
        assert!(!fixture.read("assets/ui/shop.comp.meta").contains("link"));
    }

    #[test]
    fn new_assets_never_take_an_id_that_is_in_use() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().to_string_lossy().to_string();
        fs::create_dir(dir.path().join("assets")).unwrap();
        // all but four ids are taken
        for id in 1..=32763 {
            let path = format!("{project}/assets/{id}");
            fs::write(&path, "").unwrap();
            write_meta(&path, &MetaFile { id, included: true, link: None }).unwrap();
        }
        // one goes to a file that only turned up in the asset tree
        let listed = format!("{project}/assets/listed.card");
        fs::write(&listed, "").unwrap();
        let listed = get_or_create_meta(&listed).id;
        assert!(listed > 32763, "{listed}");

        let source = DesignSource::new("https://www.figma.com/design/abc/x", "assets/ui", false).unwrap();
        let mut target = ImportTarget::open(&project, &source).unwrap();
        for i in 0..4 {
            target.composition(&i.to_string(), &format!("c{i}"), "x");
        }
        let report = target.finish();
        assert_eq!((report.added, report.warnings.len()), (3, 1), "{report:?}");
        let mut ids: Vec<i16> = (0..3)
            .map(|i| {
                read_meta(&format!("{project}/assets/ui/c{i}.comp"))
                    .unwrap()
                    .id
            })
            .collect();
        ids.push(listed);
        ids.sort();
        assert_eq!(ids, [32764, 32765, 32766, 32767]);
    }

    #[test]
    fn an_address_names_the_file_whatever_else_is_in_it() {
        let key = |url: &str, part: bool| DesignSource::new(url, "assets/ui", part).map(|x| x.key());
        let figma = "https://www.figma.com/design/aB3/Game-UI?node-id=1-23&t=x";
        assert_eq!(key(figma, false).unwrap(), "figma:aB3");
        assert_eq!(key(figma, true).unwrap(), "figma:aB3:1:23");
        assert_eq!(key("https://www.figma.com/file/aB3?x=1", false).unwrap(), "figma:aB3");
        let penpot = format!("https://pen.example/#/workspace?file-id={FILE}&page-id={PAGE}");
        assert_eq!(key(&penpot, false).unwrap(), format!("penpot:{FILE}"));
        assert_eq!(key(&penpot, true).unwrap(), format!("penpot:{FILE}:{PAGE}"));
        assert_eq!(
            DesignSource::new(&penpot, "assets/ui", false)
                .unwrap()
                .host(),
            "https://pen.example"
        );
        assert!(key("https://www.figma.com/files/project/123", false).is_err());
        assert!(key("hello", false).is_err());
        for folder in ["", "src", "assets/../src", "/etc", "assets//ui", "assets/.."] {
            assert!(DesignSource::new(figma, folder, false).is_err(), "{folder}");
        }
    }

    #[test]
    fn keys_are_kept_for_this_user_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/design_keys.yaml");
        let mut keys = DesignKeys::load(&path);
        keys.set("https://a", Some(" one\nX-Evil: 1 ")).unwrap();
        keys.set("https://b", Some("two")).unwrap();
        keys.set("https://b", None).unwrap();
        let keys = DesignKeys::load(&path);
        assert_eq!(keys.get("https://a"), Some("oneX-Evil: 1"));
        assert_eq!(keys.get("https://b"), None);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn linking_saves_the_design_in_the_project_and_the_key_outside_it() {
        let fixture = Fixture::new();
        let home = tempfile::tempdir().unwrap();
        let keys = home.path().join("keys.yaml");
        let wait = |state: &mut DesignState| {
            for _ in 0..500 {
                if let Some(outcome) = state.poll() {
                    return outcome;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            panic!("the fetch did not end");
        };
        let mut state = DesignState::new(&fixture.project(), &keys);
        state.sync();
        state.url = fixture.source().url;
        state
            .typed_keys
            .insert(fixture.source().host(), "secret".to_string());
        state.add();
        assert_eq!(wait(&mut state), ("Designs: 2 new".to_string(), false));
        assert_eq!(state.sources.designs[0].name, "Game UI");
        assert!(!fixture.read(DesignSources::FILE_NAME).contains("secret"));
        assert!(fs::read_to_string(&keys).unwrap().contains("secret"));

        // someone else opens the project: the links are there, the key is not
        let mut other = DesignState::new(&fixture.project(), Path::new(&home.path().join("other.yaml")));
        other.sync();
        assert_eq!(other.sources, state.sources);
        other.fetch(None);
        assert_eq!(wait(&mut other), ("1 design could not be fetched".to_string(), true));

        state.url = fixture.source().url;
        state.add();
        assert!(state.error.is_some(), "the same design again");
        state.remove(&fixture.source().key());
        assert_eq!(DesignSources::load(&fixture.project()).unwrap(), DesignSources::default());
    }

    #[test]
    fn a_broken_links_file_is_never_overwritten() {
        let fixture = Fixture::new();
        let path = fixture.dir.path().join(DesignSources::FILE_NAME);
        fs::write(&path, "designs: [").unwrap();
        let mut state = DesignState::new(&fixture.project(), &fixture.dir.path().join("keys"));
        state.sync();
        assert!(state.read_error.is_some());
        state.url = fixture.source().url;
        state.add();
        assert_eq!(fs::read_to_string(&path).unwrap(), "designs: [");
    }

    fn figma_file() -> Value {
        json!({"name": "Shop", "document": {"id": "0:0", "children": [
            {"id": "0:1", "type": "CANVAS", "children": [
                {"id": "1:1", "type": "FRAME", "name": "Panel", "absoluteBoundingBox": {"x": 500, "y": 100, "width": 200, "height": 100}, "children": [
                    {"id": "1:2", "type": "FRAME", "name": "Row", "absoluteBoundingBox": {"x": 520, "y": 130, "width": 100, "height": 20}, "children": [
                        {"id": "1:3", "type": "TEXT", "name": "Price", "characters": "5", "absoluteBoundingBox": {"x": 527, "y": 133, "width": 10, "height": 10}}
                    ]}
                ]}
            ]},
            {"id": "0:2", "type": "CANVAS", "children": [{"id": "2:1", "type": "FRAME", "name": "Other"}]}
        ]}})
    }

    #[test]
    fn figma_layers_are_placed_in_their_parent() {
        let dir = tempfile::tempdir().unwrap();
        let source = DesignSource::new("https://www.figma.com/design/abc", "assets/ui", false).unwrap();
        let mut target = ImportTarget::open(&dir.path().to_string_lossy(), &source).unwrap();
        let roots = figma::read_document(&figma_file(), None, &mut target).unwrap();
        assert_eq!(roots.len(), 2);
        assert_eq!((roots[0].tx, roots[0].ty), (0.0, 0.0));
        let row = &roots[0].children[0];
        assert_eq!((row.tx, row.ty), (20.0, 30.0));
        assert_eq!((row.children[0].tx, row.children[0].ty), (7.0, 3.0));

        let names = |part: &str, target: &mut ImportTarget| -> Result<Vec<String>, String> {
            Ok(figma::read_document(&figma_file(), Some(part), target)?
                .into_iter()
                .map(|x| x.name)
                .collect())
        };
        assert_eq!(names("0:2", &mut target).unwrap(), ["Other"], "a page");
        assert_eq!(names("1:2", &mut target).unwrap(), ["Row"], "a frame");
        assert!(names("9:9", &mut target).is_err());
    }
}
