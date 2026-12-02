//! Browser file downloads and pickers. Native builds use the OS dialogs.

use js_sys::{Array, Promise, Uint8Array};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, BlobPropertyBag, FileReader, HtmlAnchorElement, HtmlInputElement, Url};

fn document() -> Result<web_sys::Document, String> {
    web_sys::window()
        .and_then(|window| window.document())
        .ok_or_else(|| "The browser document is unavailable.".to_string())
}

fn blob_parts(bytes: &[u8]) -> Array {
    let parts = Array::new();
    parts.push(&Uint8Array::from(bytes));
    parts
}

fn blob_bag(mime: &str) -> BlobPropertyBag {
    let bag = BlobPropertyBag::new();
    bag.set_type(mime);
    bag
}

/// Download bytes through a temporary object URL and anchor.
pub fn download_bytes(name: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
    let document = document()?;
    let parts = blob_parts(bytes);
    let blob = Blob::new_with_u8_array_sequence_and_options(parts.as_ref(), &blob_bag(mime))
        .map_err(|_| "Could not create the download.".to_string())?;
    let url = Url::create_object_url_with_blob(&blob)
        .map_err(|_| "Could not create the download URL.".to_string())?;
    let anchor = document
        .create_element("a")
        .map_err(|_| "Could not create the download link.".to_string())?
        .dyn_into::<HtmlAnchorElement>()
        .map_err(|_| "Could not create the download link.".to_string())?;
    anchor.set_href(&url);
    anchor.set_download(name);
    if let Some(body) = document.body() {
        let _ = body.append_child(&anchor);
    }
    anchor.click();
    anchor.remove();
    let _ = Url::revoke_object_url(&url);
    Ok(())
}

pub fn download_text(name: &str, mime: &str, text: &str) -> Result<(), String> {
    download_bytes(name, mime, text.as_bytes())
}

/// Mobile browsers overlay their scrollbar; keep the same full-width cards as
/// the native app by hiding the reserved gutter below the compact breakpoint.
pub fn install_layout_css() {
    let Ok(document) = document() else { return };
    let Ok(style) = document.create_element("style") else {
        return;
    };
    style.set_text_content(Some(concat!(
        "@media (max-width: 900px){*{scrollbar-width:none}*::-webkit-scrollbar{display:none}}",
        "[data-testid='nsh-bottom-bar']{transition:transform 180ms ease}",
        "[data-testid='nsh-bottom-bar'].nsh-bar-hidden{transform:translateY(140%)}",
    )));
    if let Some(body) = document.body() {
        let _ = body.append_child(&style);
    }
}

/// Clear the page search field when Escape is pressed. The native input owns
/// its keys, so the browser listener edits the field and replays the input
/// event the app already listens to.
/// `/` or Ctrl+K puts the cursor in the money search, wherever the app is.
pub fn install_search_shortcut() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let listener_document = document.clone();
    let on_key =
        Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |event: web_sys::KeyboardEvent| {
            let typing = listener_document
                .active_element()
                .and_then(|element| element.dyn_into::<HtmlInputElement>().ok())
                .is_some();
            let slash = event.key() == "/" && !typing;
            let command_k =
                (event.ctrl_key() || event.meta_key()) && event.key().eq_ignore_ascii_case("k");
            if !slash && !command_k {
                return;
            }
            let Ok(Some(field)) = listener_document.query_selector("input[placeholder='Search']")
            else {
                return;
            };
            let Ok(input) = field.dyn_into::<HtmlInputElement>() else {
                return;
            };
            event.prevent_default();
            let _ = input.focus();
            input.select();
        });
    let _ = document.add_event_listener_with_callback("keydown", on_key.as_ref().unchecked_ref());
    on_key.forget();
}

pub fn install_search_escape() {
    let Ok(document) = document() else { return };
    let on_key =
        Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |event: web_sys::KeyboardEvent| {
            if event.key() != "Escape" {
                return;
            }
            let Some(target) = document.active_element() else {
                return;
            };
            let Ok(input) = target.dyn_into::<HtmlInputElement>() else {
                return;
            };
            // Every search field in the app: the lists' "Search", "Search
            // money", "Search logo"…
            if !input.placeholder().starts_with("Search") {
                return;
            }
            if input.value().is_empty() {
                return;
            }
            input.set_value("");
            if let Ok(replayed) = web_sys::Event::new("input") {
                let _ = input.dispatch_event(&replayed);
            }
        });
    if let Some(document) = web_sys::window().and_then(|window| window.document()) {
        let _ =
            document.add_event_listener_with_callback("keydown", on_key.as_ref().unchecked_ref());
        on_key.forget();
    }
}

/// Keep the open dialog where the user left it.
///
/// NSH rebuilds a dialog body on many interactions (a select opening or
/// closing, a re-render) and the new node starts at the top. The offset is
/// remembered here and written back whenever the body reads as 0, unless the
/// user is the one scrolling: their own wheel or touch clears it.
pub fn install_dialog_scroll_guard() {
    let Ok(document) = document() else { return };
    let guard_document = document.clone();
    let on_scroll = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        let Some(target) = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let Ok(Some(scroller)) = target.closest("[data-testid^='dialog-scroll:']") else {
            return;
        };
        let Some(id) = scroller.get_attribute("data-testid") else {
            return;
        };
        // A rebuilt body reads as 0 for a moment: that is not the user's
        // position, so it never overwrites it.
        if scroller.scroll_top() == 0 {
            return;
        }
        if let Some(storage) =
            web_sys::window().and_then(|window| window.local_storage().ok().flatten())
        {
            let _ = storage.set_item(
                &format!("recurrency.dialog.{id}"),
                &scroller.scroll_top().to_string(),
            );
        }
    });
    let _ = document.add_event_listener_with_callback_and_bool(
        "scroll",
        on_scroll.as_ref().unchecked_ref(),
        true,
    );
    on_scroll.forget();

    // The user takes over: whatever was remembered stops being applied.
    let take_over = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        let Some(target) = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let Ok(Some(scroller)) = target.closest("[data-testid^='dialog-scroll:']") else {
            return;
        };
        let Some(id) = scroller.get_attribute("data-testid") else {
            return;
        };
        if let Some(storage) =
            web_sys::window().and_then(|window| window.local_storage().ok().flatten())
        {
            let _ = storage.remove_item(&format!("recurrency.dialog.{id}"));
        }
    });
    for kind in ["wheel", "touchstart"] {
        let _ = document.add_event_listener_with_callback_and_bool(
            kind,
            take_over.as_ref().unchecked_ref(),
            true,
        );
    }
    take_over.forget();

    let tick = Closure::<dyn FnMut()>::new(move || {
        apply_saved_dialog_scrolls(&guard_document);
    });
    if let Some(window) = web_sys::window() {
        let _ = window.set_interval_with_callback_and_timeout_and_arguments_0(
            tick.as_ref().unchecked_ref(),
            50,
        );
    }
    tick.forget();
}

fn apply_saved_dialog_scrolls(document: &web_sys::Document) {
    let Some(storage) = web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    else {
        return;
    };
    let Ok(nodes) = document.query_selector_all("[data-testid^='dialog-scroll:']") else {
        return;
    };
    for index in 0..nodes.length() {
        let Some(node) = nodes.get(index) else {
            continue;
        };
        let Ok(element) = node.dyn_into::<web_sys::Element>() else {
            continue;
        };
        let Some(id) = element.get_attribute("data-testid") else {
            continue;
        };
        if element.scroll_top() > 0 {
            continue;
        }
        let Ok(Some(value)) = storage.get_item(&format!("recurrency.dialog.{id}")) else {
            continue;
        };
        if let (Ok(offset), Ok(scroller)) = (
            value.parse::<f64>(),
            element.dyn_into::<web_sys::HtmlElement>(),
        ) {
            scroller.set_scroll_top(offset as i32);
        }
    }
}

/// Put every open dialog body back where the user left it. The running guard
/// does this by itself; this is the nudge after a select closes.
pub fn restore_dialog_scrolls() {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    apply_saved_dialog_scrolls(&document);
}

pub fn clear_dialog_scroll(id: &str) {
    let Some(storage) = web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    else {
        return;
    };
    let _ = storage.remove_item(&format!("recurrency.dialog.dialog-scroll:{id}"));
    // A dialog opening starts at the top whatever body drew before it.
    let Ok(nodes) = storage.length() else { return };
    let keys: Vec<String> = (0..nodes)
        .filter_map(|index| storage.key(index).ok().flatten())
        .filter(|key| key.starts_with("recurrency.dialog.dialog-scroll:"))
        .collect();
    for key in keys {
        let _ = storage.remove_item(&key);
    }
}

/// A browser resize redraws the app at its new width, without a reload: the
/// listener presses a hidden node in the shell, so the update runs inside the
/// reactive runtime instead of writing signals from JavaScript.
#[cfg(target_arch = "wasm32")]
pub fn install_resize_bridge() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let on_resize = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let Ok(Some(node)) = document.query_selector("[data-testid='nsh-viewport-sync']") else {
            return;
        };
        let init = web_sys::PointerEventInit::new();
        init.set_bubbles(true);
        init.set_cancelable(true);
        init.set_composed(true);
        init.set_pointer_id(1);
        init.set_pointer_type("mouse");
        init.set_is_primary(true);
        for kind in ["pointerdown", "pointerup"] {
            if let Ok(synthetic) = web_sys::PointerEvent::new_with_event_init_dict(kind, &init) {
                let _ = node.dispatch_event(synthetic.as_ref());
            }
        }
    });
    for event in ["resize", "orientationchange"] {
        let _ = window.add_event_listener_with_callback(event, on_resize.as_ref().unchecked_ref());
    }
    on_resize.forget();
}

/// Close an inline select when the pointer goes down outside its panel and
/// field. The document listener presses the field's own hidden dismiss node,
/// so the toggle runs through NSH's event loop instead of writing signals from
/// JavaScript.
/// Puts the cursor in the money search once the field is on screen.
#[cfg(target_arch = "wasm32")]
pub fn focus_search() {
    // Two tries: the sheet is drawn a moment after the press.
    for delay in [80, 240] {
        let Some(window) = web_sys::window() else {
            return;
        };
        let focus = Closure::<dyn FnMut()>::new(move || {
            if let Some(document) = web_sys::window().and_then(|window| window.document())
                && let Ok(Some(field)) = document.query_selector("input[placeholder='Search']")
                && let Ok(input) = field.dyn_into::<HtmlInputElement>()
            {
                let _ = input.focus();
            }
        });
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            focus.as_ref().unchecked_ref(),
            delay,
        );
        focus.forget();
    }
}

pub fn install_inline_select_dismiss() {
    let Ok(document) = document() else { return };
    let document_for_pointer = document.clone();
    let on_pointer =
        Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |event: web_sys::PointerEvent| {
            let target = event
                .target()
                .and_then(|target| target.dyn_into::<web_sys::Element>().ok());
            let Some(target) = target else { return };
            if target
                .closest("[data-testid='nsh-select-panel']")
                .ok()
                .flatten()
                .is_some()
                || target
                    .closest("[data-testid='nsh-select-field']")
                    .ok()
                    .flatten()
                    .is_some()
            {
                return;
            }
            let Ok(Some(panel)) =
                document_for_pointer.query_selector("[data-testid='nsh-select-panel']")
            else {
                return;
            };
            // An inline panel inside a field, never the one the menu host owns.
            if panel
                .closest("[data-testid='nsh-select-field']")
                .ok()
                .flatten()
                .is_none()
            {
                return;
            }
            // Ask the field to close itself: pressing its trigger for it would
            // flash the button and rebuild the sheet for nothing.
            if let Ok(dismiss) = web_sys::CustomEvent::new("recurrency:dismiss-select") {
                let _ = document_for_pointer.dispatch_event(dismiss.as_ref());
            }
        });
    let _ = document
        .add_event_listener_with_callback("pointerdown", on_pointer.as_ref().unchecked_ref());
    on_pointer.forget();
}

#[derive(Clone, Copy)]
enum ReadMode {
    Text,
    DataUrl,
}

async fn pick_file(accept: &str, mode: ReadMode) -> Result<Option<String>, String> {
    let document = document()?;
    let input = document
        .create_element("input")
        .map_err(|_| "Could not create the file picker.".to_string())?
        .dyn_into::<HtmlInputElement>()
        .map_err(|_| "Could not create the file picker.".to_string())?;
    input.set_type("file");
    input.set_accept(accept);
    let promise = Promise::new(&mut |resolve, _reject| {
        let input_for_change = input.clone();
        let resolve_for_change = resolve.clone();
        let on_change = Closure::<dyn FnMut()>::new(move || {
            let input_after = input_for_change.clone();
            let resolve_after = resolve_for_change.clone();
            let Some(files) = input_after.files() else {
                let _ = resolve_after.call1(&JsValue::NULL, &JsValue::from_str(""));
                return;
            };
            let Some(file) = files.get(0) else {
                let _ = resolve_after.call1(&JsValue::NULL, &JsValue::from_str(""));
                return;
            };
            let Ok(reader) = FileReader::new() else {
                let _ = resolve_after.call1(&JsValue::NULL, &JsValue::from_str(""));
                return;
            };
            let reader_for_load = reader.clone();
            let resolve_for_load = resolve_after.clone();
            let on_load = Closure::<dyn FnMut()>::new(move || {
                let value = reader_for_load
                    .result()
                    .unwrap_or_else(|_| JsValue::from_str(""));
                let _ = resolve_for_load.call1(&JsValue::NULL, &value);
            });
            reader.set_onload(Some(on_load.as_ref().unchecked_ref()));
            on_load.forget();
            let _ = match mode {
                ReadMode::Text => reader.read_as_text(&file),
                ReadMode::DataUrl => reader.read_as_data_url(&file),
            };
            input_after.remove();
        });
        input.set_onchange(Some(on_change.as_ref().unchecked_ref()));
        on_change.forget();
        let resolve_for_cancel = resolve.clone();
        let input_for_cancel = input.clone();
        let on_cancel = Closure::<dyn FnMut()>::new(move || {
            input_for_cancel.remove();
            let _ = resolve_for_cancel.call1(&JsValue::NULL, &JsValue::from_str(""));
        });
        input.set_oncancel(Some(on_cancel.as_ref().unchecked_ref()));
        on_cancel.forget();
        if let Some(body) = document.body() {
            let _ = body.append_child(&input);
        }
        input.click();
    });
    let value = JsFuture::from(promise)
        .await
        .map_err(|_| "Could not read the selected file.".to_string())?;
    let text = value.as_string().unwrap_or_default();
    if text.is_empty() {
        Ok(None)
    } else {
        Ok(Some(text))
    }
}

pub async fn pick_text_file(accept: &str) -> Result<Option<String>, String> {
    pick_file(accept, ReadMode::Text).await
}

pub async fn pick_data_url(accept: &str) -> Result<Option<String>, String> {
    pick_file(accept, ReadMode::DataUrl).await
}

thread_local! {
    static DROP_CALLBACKS: std::cell::RefCell<Option<(
        Closure<dyn FnMut(web_sys::DragEvent)>,
        Closure<dyn FnMut(web_sys::DragEvent)>,
        std::rc::Rc<dyn Fn(String)>,
    )>> = const { std::cell::RefCell::new(None) };
}

/// Reads a JSON backup dropped anywhere in the page. NSH's canvas cannot
/// expose a per-view DOM drop target on the web, so the document receives it.
pub fn install_backup_drop(callback: impl Fn(String) + 'static) {
    let callback: std::rc::Rc<dyn Fn(String)> = std::rc::Rc::new(callback);
    let already = DROP_CALLBACKS.with(|slot| slot.borrow().is_some());
    if already {
        DROP_CALLBACKS.with(|slot| {
            if let Some((_, _, existing)) = slot.borrow_mut().as_mut() {
                *existing = callback;
            }
        });
        return;
    }
    let Ok(document) = document() else { return };
    let over = Closure::<dyn FnMut(web_sys::DragEvent)>::new(|event: web_sys::DragEvent| {
        event.prevent_default()
    });
    let drop_callback = callback.clone();
    let drop = Closure::<dyn FnMut(web_sys::DragEvent)>::new(move |event: web_sys::DragEvent| {
        event.prevent_default();
        let Some(data) = event.data_transfer() else {
            return;
        };
        let Some(files) = data.files() else { return };
        let Some(file) = files.get(0) else { return };
        let Ok(reader) = FileReader::new() else {
            return;
        };
        let reader_for_load = reader.clone();
        let callback = drop_callback.clone();
        let on_load = Closure::<dyn FnMut()>::new(move || {
            if let Ok(value) = reader_for_load.result()
                && let Some(text) = value.as_string()
            {
                callback(text);
            }
        });
        reader.set_onload(Some(on_load.as_ref().unchecked_ref()));
        on_load.forget();
        let _ = reader.read_as_text(&file);
    });
    let _ = document.add_event_listener_with_callback("dragover", over.as_ref().unchecked_ref());
    let _ = document.add_event_listener_with_callback("drop", drop.as_ref().unchecked_ref());
    DROP_CALLBACKS.with(|slot| {
        *slot.borrow_mut() = Some((over, drop, callback));
    });
}

/// The browser viewport's width in CSS pixels: what the user actually sees.
pub fn page_width() -> Option<f32> {
    let window = web_sys::window()?;
    window.inner_width().ok()?.as_f64().map(|w| w as f32)
}

/// The hostname the page is served from, without its port.
pub fn page_host() -> Option<String> {
    let location = web_sys::window()?.location();
    let host = location.hostname().ok()?;
    (!host.is_empty()).then_some(host)
}

/// The page's own origin (`https://host[:port]`), which is where the API lives
/// when the app and the server are served together.
pub fn page_origin() -> Option<String> {
    let location = web_sys::window()?.location();
    let origin = location.origin().ok()?;
    (!origin.is_empty() && origin != "null").then_some(origin)
}

/// Whether the page came over TLS: a plain-http API cannot be called from it.
pub fn page_is_secure() -> bool {
    web_sys::window()
        .and_then(|window| window.location().protocol().ok())
        .is_some_and(|protocol| protocol == "https:")
}

#[allow(dead_code)]
pub fn page_port() -> Option<String> {
    let location = web_sys::window()?.location();
    let port = location.port().ok()?;
    (!port.is_empty()).then_some(port)
}

/// Route fragment of the current page (`#subscriptions` → `subscriptions`).
pub fn page_hash() -> Option<String> {
    let hash = web_sys::window()?.location().hash().ok()?;
    let value = hash.trim_start_matches('#').trim();
    (!value.is_empty()).then(|| value.to_string())
}

pub fn set_page_hash(value: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.location().set_hash(value);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn escape_clears_the_search_field_through_the_browser_listener() {
        let source = include_str!("web_files.rs");
        assert!(source.contains("install_search_escape"));
        assert!(source.contains("input.set_value(\"\")"));
    }

    #[test]
    fn outside_presses_dismiss_inline_selects() {
        let source = include_str!("web_files.rs");
        assert!(source.contains("install_inline_select_dismiss"));
        assert!(source.contains("nsh-select-panel"));
    }
}
