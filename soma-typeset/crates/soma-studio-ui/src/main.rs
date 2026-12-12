fn main() {
    console_error_panic_hook::set_once();
    // A panic in the wasm used to leave the page unchanged, which looks like a
    // paste that did nothing. Keep the console hook and add a visible banner.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        panic_banner();
    }));
    leptos::mount::mount_to_body(soma_studio_ui::App);
}

fn panic_banner() {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if document.get_element_by_id("soma-panic").is_some() {
        return;
    }
    let Some(body) = document.body() else {
        return;
    };
    let Ok(element) = document.create_element("div") else {
        return;
    };
    let _ = element.set_attribute("id", "soma-panic");
    let _ = element.set_attribute(
        "style",
        "position:fixed;left:0;right:0;bottom:0;z-index:99999;padding:12px 16px;\
         background:#8b1d1d;color:#fff;font:13px/1.5 system-ui,sans-serif",
    );
    element.set_text_content(Some(
        "排版引擎崩溃了（wasm panic）。请刷新页面；如果源文能复现，请把这段文本反馈给我们。",
    ));
    let _ = body.append_child(&element);
}
