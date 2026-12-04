/// Load a preference stored on this device, not synced to the server.
pub(crate) fn device(name: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|window| window.local_storage().ok().flatten())
            .and_then(|storage| storage.get_item(name).ok().flatten())
    }
    #[cfg(all(not(target_arch = "wasm32"), not(test)))]
    {
        super::persistence::read(name)
    }
    #[cfg(all(not(target_arch = "wasm32"), test))]
    {
        let _ = name;
        None
    }
}

/// Save a preference where [`device`] reads it.
pub(crate) fn save_device(name: &str, value: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
        && let Err(error) = storage.set_item(name, value)
    {
        log::warn!("Could not save device preference {name}: {error:?}");
    }
    #[cfg(all(not(target_arch = "wasm32"), not(test)))]
    super::persistence::write(name, value);
    #[cfg(all(not(target_arch = "wasm32"), test))]
    let _ = (name, value);
}
