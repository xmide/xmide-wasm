//! The WebAssembly plugin for xmide. Its colours are only files the manifest names; this is
//! its code, the viewer of `.wasm` files. It only shows them, so it never has changes to save.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use xm_plugin_api::guest::Plugin;
use xm_plugin_api::guest::editor::{self, InstanceId, Request};
use xm_plugin_api::guest::view::{Event, Patch, RowPage, RowRange, Tree};

mod summary;
mod viewer;

use viewer::Viewer;

/// How long the code of a file is checked. The IDE gives each call five seconds, and stops the
/// plugin after them.
const CHECKING: Duration = Duration::from_secs(2);

/// The open tabs.
static VIEWERS: Mutex<Vec<(InstanceId, Viewer)>> = Mutex::new(Vec::new());

struct WasmPlugin;

fn read(instance: InstanceId) -> Result<Viewer, String> {
    let bytes = editor::read_file(instance)?;
    let start = Instant::now();
    let summary = summary::read(&bytes, || start.elapsed() < CHECKING);
    Ok(Viewer::new(summary))
}

impl Plugin for WasmPlugin {
    fn open_editor(_: String, instance: InstanceId, _: String) -> Tree {
        match read(instance) {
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
                    editor::update(instance, &[Patch::SetTree(viewer.tree())]);
                }
            }
            Event::RowsNeeded(RowRange { node, first, count }) => {
                let rows = viewer.rows(first, count);
                editor::update(instance, &[Patch::SetRows(RowPage { node, first, rows })]);
            }
            _ => {}
        }
    }

    fn handle_editor_request(instance: InstanceId, request: Request) -> Result<(), String> {
        if request != Request::Reload {
            return Ok(());
        }
        let mut viewer = read(instance)?;
        let mut viewers = VIEWERS.lock().unwrap();
        match viewers.iter_mut().find(|(open, _)| *open == instance) {
            Some((_, old)) => {
                viewer.follow(old);
                editor::update(instance, &[Patch::SetTree(viewer.tree())]);
                *old = viewer;
            }
            // It could not be read before.
            None => {
                editor::update(instance, &[Patch::SetTree(viewer.tree())]);
                viewers.push((instance, viewer));
            }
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
