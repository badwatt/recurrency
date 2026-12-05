use dioxus::prelude::*;
use dioxus_icons::lucide::{
    ChevronDown, Copy, CreditCard, FileText, HandCoins, History, Pause, Pencil, Play, Trash,
};
use rust_decimal::Decimal;

use crate::components::button::{ButtonRadius, ButtonSize, IconButton};
use crate::components::converted_amount::ConvertedAmount;
use crate::components::logo_image_with_fallback;
use crate::components::tooltip::Tooltip;
use crate::utils::icons::icon_display;

/// The card Money draws for any kind of payment: the same surface, wash, badges
/// and actions as a subscription's card.
#[allow(clippy::too_many_arguments)]
#[component]
pub fn MoneyCard(
    id: String,
    name: String,
    /// Background class kept separate from content opacity so paid items stay readable.
    surface_class: &'static str,
    /// A wide screen can lay this same card out as a compact row.
    list_view: bool,
    logo_url: Option<String>,
    kind_label: Option<String>,
    status_label: String,
    is_active: bool,
    finalized: bool,
    /// A one-off payment already paid in the month it still counts for.
    paid: bool,
    /// How many of this debt's payments can be unfolded under the card.
    #[props(default)]
    payment_count: usize,
    #[props(default)] expanded: bool,
    #[props(default)] on_expand: EventHandler<()>,
    next_text: String,
    /// Number of the next recurring charge and total for its year.
    schedule_progress: Option<(usize, usize)>,
    amount: Decimal,
    /// A smaller line under the amount, e.g. an automatic debt's total.
    amount_note: Option<String>,
    currency: String,
    account_color: String,
    account_icon: String,
    account_name: String,
    category: Option<(String, String, String)>,
    notes: String,
    selection_mode: bool,
    selected: bool,
    can_toggle: bool,
    /// User-controlled state for the play/pause button.
    toggle_active: bool,
    /// How far a debt is paid: the filled part of the bar, 0 to 100.
    progress: Option<i64>,
    can_pay: bool,
    can_history: bool,
    on_pay: EventHandler<()>,
    on_history: EventHandler<()>,
    on_duplicate: EventHandler<()>,
    on_select: EventHandler<()>,
    on_notes: EventHandler<()>,
    on_toggle: EventHandler<()>,
    on_edit: EventHandler<()>,
    on_delete: EventHandler<()>,
) -> Element {
    let has_notes = !notes.trim().is_empty();
    // The whole card is the selection target, so it announces what a tap does.
    let selection_label = selection_mode.then(|| format!("Select {name}"));
    let status_class = if paid {
        "inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-medium bg-sky-500/10 text-sky-400 border border-sky-500/20"
    } else if is_active && !finalized {
        "inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-medium bg-emerald-500/10 text-emerald-400 border border-emerald-500/20"
    } else if finalized {
        "inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-medium bg-amber-500/10 text-amber-400 border border-amber-500/20"
    } else {
        "inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-medium bg-muted text-muted-foreground border border-border/40"
    };
    let card_border = if finalized {
        "border-amber-500/25"
    } else {
        "border-border/40"
    };
    let base_opacity = if !is_active && !selection_mode {
        "opacity-60"
    } else {
        ""
    };
    let selection = crate::components::selection::selection_card_class(selection_mode, selected);
    let can_expand = if payment_count > 0 && !selection_mode {
        "cursor-pointer"
    } else {
        ""
    };
    let (layout, heading, logo, identity, badges, price, metadata) = if list_view {
        (
            "min-[900px]:flex-row min-[900px]:items-center min-[900px]:px-4 min-[900px]:py-3",
            "min-[900px]:flex min-[900px]:flex-1 min-[900px]:items-center",
            "min-[900px]:size-9 min-[900px]:rounded-lg",
            "min-[900px]:order-none min-[900px]:flex-1",
            "min-[900px]:order-1 min-[900px]:justify-self-auto",
            "min-[900px]:w-24 min-[900px]:shrink-0 min-[900px]:text-right min-[900px]:text-sm",
            "min-[900px]:hidden",
        )
    } else {
        ("", "", "", "", "", "", "")
    };

    rsx! {
        div {
            class: "group relative overflow-hidden rounded-xl border {card_border} {surface_class} hover:bg-card transition-colors duration-150 {base_opacity} {selection} {can_expand}",
            aria_label: selection_label,
            aria_pressed: selection_mode.then(|| selected.to_string()),
            onclick: move |_| {
                if selection_mode {
                    on_select.call(());
                } else if payment_count > 0 {
                    on_expand.call(());
                }
            },

            // The logo paints the card.
            if let Some(url) = logo_url.as_deref() {
                img {
                    src: url.to_string(),
                    alt: "",
                    aria_hidden: "true",
                    class: "pointer-events-none absolute inset-0 h-full w-full select-none object-cover",
                    style: "opacity:0.28; filter:blur(52px) saturate(1.7); transform:scale(1.35);",
                }
                div {
                    class: "pointer-events-none absolute inset-0",
                    style: "background-color: var(--card); opacity: 0.75;",
                }
            }

            div {
                class: "absolute top-0 left-0 right-0 h-[3px]",
                style: "background: {account_color};",
            }

            // Only a debt draws its progress on the bottom edge.
            if let Some(percent) = progress {
                div { class: "absolute bottom-0 left-0 right-0 h-[3px] bg-muted",
                    div {
                        class: "h-full bg-primary",
                        style: "width: {percent.clamp(0, 100)}%;",
                    }
                }
            }

            div { class: "relative z-10 flex flex-col gap-3 p-5 pb-4 {layout}",
                div { class: "grid min-w-0 grid-cols-[auto_1fr] items-start gap-2 {heading}",
                    div { class: "flex h-12 w-12 shrink-0 items-center justify-center overflow-hidden rounded-xl {logo}",
                        {logo_image_with_fallback(&format!("money-card-{id}"), logo_url.as_deref(), &name, "h-full w-full object-contain")}
                        if logo_url.is_none() {
                            span { class: "text-muted-foreground", CreditCard { size: 22 } }
                        }
                    }
                    div { class: "order-1 col-span-2 min-w-0 {identity}",
                        p { class: "truncate text-sm font-semibold leading-tight", {name} }
                        p { class: "mt-1 truncate text-xs text-muted-foreground",
                            {next_text}
                            if list_view {
                                span { class: "hidden min-[900px]:inline", " · {account_name}" }
                            }
                        }
                        if let Some((current, total)) = schedule_progress {
                            p { class: "mt-0.5 text-[11px] font-medium text-primary", "Payment {current}/{total}" }
                        }
                    }
                    div { class: "flex items-center gap-1 justify-self-end {badges}",
                        if list_view && !selection_mode {
                            div { class: "hidden items-center gap-0.5 min-[900px]:flex",
                                DebtActions { can_history, can_pay, on_history, on_pay }
                            }
                        }
                        if let Some(label) = kind_label {
                            span {
                                class: "inline-flex items-center rounded-md border border-primary/20 bg-primary/10 px-2 py-0.5 text-[11px] font-medium text-primary",
                                {label}
                            }
                        }
                        span { class: status_class, {status_label} }
                    }
                }

                div { class: price,
                    p { class: "text-2xl font-extrabold tracking-tight",
                        ConvertedAmount { amount, currency: currency.clone() }
                    }
                    if let Some(note) = amount_note {
                        p { class: "mt-0.5 text-xs text-muted-foreground", {note} }
                    }
                }

                div { class: "flex flex-wrap items-center gap-1.5 {metadata}",
                    span {
                        class: "inline-flex w-fit items-center gap-1.5 rounded-md px-2 py-1 text-xs font-medium",
                        style: "color: {account_color}; background-color: {account_color}15; border: 1px solid {account_color}25;",
                        {icon_display(&account_icon)}
                        {account_name}
                    }
                    if let Some((color, icon, label)) = category {
                        span {
                            class: "inline-flex w-fit items-center gap-1.5 rounded-md px-2 py-1 text-xs font-medium",
                            style: "color: {color}; background-color: {color}15; border: 1px solid {color}25;",
                            {icon_display(&icon)}
                            {label}
                        }
                    }
                    if !selection_mode {
                        div {
                            class: "ml-auto flex items-center gap-0.5",
                            onclick: move |e| e.stop_propagation(),
                            DebtActions { can_history, can_pay, on_history, on_pay }
                        }
                    }
                }

                if !selection_mode {
                    div {
                        class: "mt-auto flex flex-wrap items-center gap-0.5 pt-1 min-[900px]:mt-0 min-[900px]:pt-0",
                        onclick: move |e| e.stop_propagation(),
                        if payment_count > 0 {
                            span { class: "mr-1 inline-flex items-center gap-0.5 text-[11px] text-muted-foreground",
                                ChevronDown { size: 13, class: if expanded { "rotate-180 transition-transform" } else { "transition-transform" } }
                                {payment_count.to_string()}
                            }
                        }
                        Tooltip { content: notes,
                            IconButton {
                                label: "Notes".to_string(),
                                size: ButtonSize::IconSm,
                                radius: ButtonRadius::Lg,
                                class: (if has_notes { "text-muted-foreground hover:bg-muted" } else { "text-muted-foreground opacity-40 hover:bg-muted" }).to_string(),
                                onclick: move |_| on_notes.call(()),
                                FileText { size: 16 }
                            }
                        }
                        if can_toggle {
                            IconButton {
                                label: (if toggle_active { "Pause" } else { "Activate" }).to_string(),
                                size: ButtonSize::IconSm,
                                radius: ButtonRadius::Lg,
                                class: "hover:bg-muted".to_string(),
                                onclick: move |_| on_toggle.call(()),
                                if toggle_active { Pause { size: 14 } } else { Play { size: 14 } }
                            }
                        }
                        IconButton {
                            label: "Open".to_string(),
                            size: ButtonSize::IconSm,
                            radius: ButtonRadius::Lg,
                            class: "hover:bg-muted".to_string(),
                            onclick: move |_| on_edit.call(()),
                            Pencil { size: 14 }
                        }
                        IconButton {
                            label: "Duplicate".to_string(),
                            size: ButtonSize::IconSm,
                            radius: ButtonRadius::Lg,
                            class: "hover:bg-muted".to_string(),
                            onclick: move |_| on_duplicate.call(()),
                            Copy { size: 14 }
                        }
                        IconButton {
                            label: "Delete".to_string(),
                            size: ButtonSize::IconSm,
                            radius: ButtonRadius::Lg,
                            class: "text-red-500 hover:bg-red-500/10".to_string(),
                            onclick: move |_| on_delete.call(()),
                            Trash { size: 14 }
                        }
                    }
                }


            }
        }
    }
}

/// Debt-only shortcuts. Grid shows them beside the account chips, list shows
/// them before the type and status badges.
#[component]
fn DebtActions(
    can_history: bool,
    can_pay: bool,
    on_history: EventHandler<()>,
    on_pay: EventHandler<()>,
) -> Element {
    rsx! {
        if can_history {
            IconButton {
                label: "Payment history".to_string(),
                size: ButtonSize::IconSm,
                radius: ButtonRadius::Lg,
                class: "hover:bg-muted".to_string(),
                onclick: move |_| on_history.call(()),
                History { size: 15 }
            }
        }
        if can_pay {
            IconButton {
                label: "Pay".to_string(),
                size: ButtonSize::IconSm,
                radius: ButtonRadius::Lg,
                class: "hover:bg-muted".to_string(),
                onclick: move |_| on_pay.call(()),
                HandCoins { size: 15 }
            }
        }
    }
}
