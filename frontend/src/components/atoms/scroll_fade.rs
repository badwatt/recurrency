use dioxus::prelude::*;
use dioxus_icons::lucide::{ChevronLeft, ChevronRight};

/// A horizontal strip that shows which way more content continues: a soft
/// fade and an arrow appear on each side that can still scroll. The arrows are
/// driven from JavaScript so scrolling never re-renders the strip.
#[component]
pub fn ScrollFade(
    #[props(default)] class: String,
    /// Reveal a newly added trailing control, without scrolling the page.
    #[props(default)]
    reveal_end: bool,
    children: Element,
) -> Element {
    let id = use_hook(|| format!("scroll-fade-{}", uuid::Uuid::new_v4()));

    use_effect({
        let id = id.clone();
        move || {
            let id = id.clone();
            let _ = document::eval(&format!(
                r#"
                (function () {{
                    var strip = document.getElementById('{id}');
                    if (!strip || strip.dataset.fadeReady) return;
                    strip.dataset.fadeReady = '1';
                    var wrap = strip.parentElement;
                    var left = wrap.querySelector('[aria-label="Scroll left"]');
                    var right = wrap.querySelector('[aria-label="Scroll right"]');
                    function report() {{
                        var max = strip.scrollWidth - strip.clientWidth;
                        left.style.display = strip.scrollLeft > 2 ? 'flex' : 'none';
                        right.style.display = max - strip.scrollLeft > 2 ? 'flex' : 'none';
                    }}
                    strip.addEventListener('scroll', report, {{ passive: true }});
                    window.addEventListener('resize', report);
                    requestAnimationFrame(report);
                }})()
                "#
            ));
        }
    });

    let reveal_id = id.clone();
    use_effect(use_reactive!(|(reveal_end,)| {
        if reveal_end {
            let id = reveal_id.clone();
            let _ = document::eval(&format!(
                r#"requestAnimationFrame(() => {{
                    const strip = document.getElementById('{id}');
                    if (!strip || strip.dataset.revealEnd !== 'true') return;
                    strip.scrollTo({{
                        left: strip.scrollWidth,
                        behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : 'smooth',
                    }});
                }});"#
            ));
        }
    }));

    rsx! {
        div { class: "relative min-w-0 {class}",
            div {
                id: id.clone(),
                "data-reveal-end": reveal_end.to_string(),
                class: "flex items-center gap-2 overflow-x-auto pb-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
                {children}
            }
            FadeSide { id: id.clone(), to_left: true }
            FadeSide { id: id.clone(), to_left: false }
        }
    }
}

/// One edge of the strip: a fade and an arrow that scrolls it.
#[component]
fn FadeSide(id: String, to_left: bool) -> Element {
    let (label, position, fade) = if to_left {
        (
            "Scroll left",
            "left-0",
            "bg-gradient-to-r from-background via-background/85 to-transparent",
        )
    } else {
        (
            "Scroll right",
            "right-0",
            "bg-gradient-to-l from-background via-background/85 to-transparent",
        )
    };
    let delta = if to_left { -240 } else { 240 };
    rsx! {
        button {
            r#type: "button",
            aria_label: label,
            style: "display: none;",
            class: "absolute inset-y-0 {position} z-10 flex w-8 items-center justify-center {fade} text-muted-foreground",
            onclick: move |_| {
                let _ = document::eval(&format!(
                    "document.getElementById('{id}')?.scrollBy({{left: {delta}, behavior: 'smooth'}});"
                ));
            },
            if to_left { ChevronLeft { size: 16 } } else { ChevronRight { size: 16 } }
        }
    }
}
