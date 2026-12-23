//! The WebAssembly plugin for xmide. Its colours are only files the manifest names; this is
//! its code, the viewer of `.wasm` files. It only shows them, so it never has changes to save.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use xm_plugin_api::guest::Plugin;
use xm_plugin_api::guest::editor::{self, InstanceId, Request};
use xm_plugin_api::guest::view::{Event, Patch, RowPage, RowRange, Tree};

mod summary;
mod text;
mod viewer;

use viewer::Viewer;

/// How long the code of a file is checked, and how long its text is written. The IDE gives each
/// call five seconds, and stops the plugin after them.
const AT_MOST: Duration = Duration::from_secs(2);

/// The open tabs.
static VIEWERS: Mutex<Vec<(InstanceId, Viewer)>> = Mutex::new(Vec::new());

struct WasmPlugin;

/// Says for how long there is time, from now.
fn time() -> impl FnMut() -> bool {
    let start = Instant::now();
    move || start.elapsed() < AT_MOST
}

/// Reads the file. What is shown is what `old` showed of it as it was before.
fn read(instance: InstanceId, old: Option<&Viewer>) -> Result<Viewer, String> {
    let bytes = editor::read_file(instance)?;
    let mut viewer = Viewer::new(summary::read(&bytes, time()));
    if let Some(old) = old {
        viewer.follow(old);
    }
    if viewer.needs_text() {
        viewer.write(Ok(&bytes), time());
    }
    Ok(viewer)
}

impl Plugin for WasmPlugin {
    fn open_editor(_: String, instance: InstanceId, _: String) -> Tree {
        match read(instance, None) {
            Ok(viewer) => {
                let tree = viewer.tree();
                VIEWERS.lock().unwrap().push((instance, viewer));
                tree
            }
            Err(error) => viewer::message(error),
        }
    }

    fn handle_editor_event(instance: InstanceId, event: Event) {
        let mut viewers = VIEWERS.lock().unwrap();
        let Some((_, viewer)) = viewers.iter_mut().find(|(open, _)| *open == instance) else {
            return;
        };
        match event {
            Event::Click(node) => {
                if viewer.click(node) {
                    // Read again: a file can be too large to keep it.
                    if viewer.needs_text() {
                        let bytes = editor::read_file(instance);
                        viewer.write(bytes.as_deref().map_err(String::clone), time());
                    }
                    editor::update(instance, &[Patch::SetTree(viewer.tree())]);
                }
            }
            Event::RowsNeeded(RowRange { node, first, count }) => {
                let rows = viewer.rows(first, count);
                editor::update(instance, &[Patch::SetRows(RowPage { node, first, rows })]);
            }
            Event::InputChanged(input) => viewer.typed(input.node, input.value),
            _ => {}
        }
    }

    fn handle_editor_request(instance: InstanceId, request: Request) -> Result<(), String> {
        if request != Request::Reload {
            return Ok(());
        }
        let mut viewers = VIEWERS.lock().unwrap();
        let old = viewers.iter_mut().find(|(open, _)| *open == instance);
        let viewer = read(instance, old.as_ref().map(|(_, old)| old))?;
        editor::update(instance, &[Patch::SetTree(viewer.tree())]);
        match old {
            Some((_, old)) => *old = viewer,
            // It could not be read before.
            None => viewers.push((instance, viewer)),
        }
        Ok(())
    }

    fn close_editor(instance: InstanceId) {
        VIEWERS
            .lock()
            .unwrap()
            .retain(|(open, _)| *open != instance);
    }
}

xm_plugin_api::export_plugin!(WasmPlugin);

#[cfg(test)]
mod tests {
    use xm_plugin_api::{LanguageContribution, Manifest};

    #[test]
    fn a_script_of_tests_is_coloured_and_commented_out_as_wat() {
        let manifest = Manifest::parse(include_str!("../xmide-plugin.toml")).unwrap();
        let find = |id: &str| manifest.languages.iter().find(|it| it.id == id).cloned();
        let (wat, wast) = (find("wat").unwrap(), find("wast").unwrap());
        assert_eq!(wat.patterns, ["*.wat"]);
        // Only what it is called differs, and which its files are.
        let same = LanguageContribution {
            id: "wast".into(),
            name: Some("WAST".into()),
            patterns: vec!["*.wast".into()],
            ..wat
        };
        assert_eq!(wast, same);
    }
}
