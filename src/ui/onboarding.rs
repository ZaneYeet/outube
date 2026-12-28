use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
    component::{
        Disableable as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Input,
        scroll::ScrollableElement as _,
        v_flex,
    },
};

use crate::app::OutlierRadarApp;
use crate::theme::palette;

struct GuideStep {
    number: usize,
    short_label: &'static str,
    title: &'static str,
    body: &'static str,
    action_label: Option<&'static str>,
    action_url: Option<&'static str>,
    hint: &'static str,
}

const GUIDE_STEPS: [GuideStep; 5] = [
    GuideStep {
        number: 1,
        short_label: "Credentials",
        title: "Go to APIs & Services → Credentials",
        body: "Google Cloud Console opens to its default dashboard page. In the left menu, click \"APIs & Services\" → \"Credentials\". You can then copy your existing YouTube API key or click \"+ Create Credentials\" → \"API key\" to make a new one, and paste it below.",
        action_label: Some("Open Cloud Console"),
        action_url: Some("https://console.cloud.google.com/apis/credentials"),
        hint: "If Cloud Console opens on the home screen: click APIs & Services → Credentials.",
    },
    GuideStep {
        number: 2,
        short_label: "Project",
        title: "Create a New Project",
        body: "Click the project selector dropdown in the top bar of Google Cloud Console, choose \"New Project\", name it \"OuTube\", and click \"Create\". Make sure the new project is selected afterward.",
        action_label: None,
        action_url: None,
        hint: "Keeping OuTube in its own project isolates its 10,000 daily quota cleanly.",
    },
    GuideStep {
        number: 3,
        short_label: "Enable",
        title: "Enable YouTube Data API v3",
        body: "Open the navigation menu → \"APIs & Services\" → \"Library\". Search for \"YouTube Data API v3\", open it, and click \"Enable\".",
        action_label: Some("Open API Library"),
        action_url: Some("https://console.cloud.google.com/apis/library/youtube.googleapis.com"),
        hint: "Once enabled, OuTube can fetch uploads, stats, durations, and top trending lists.",
    },
    GuideStep {
        number: 4,
        short_label: "Key",
        title: "Create an API Key",
        body: "Go to \"APIs & Services\" → \"Credentials\", click \"+ Create Credentials\" → \"API key\". Copy the generated key (it starts with \"AIza...\").",
        action_label: Some("Open Credentials"),
        action_url: Some("https://console.cloud.google.com/apis/credentials"),
        hint: "Keep your key private — OuTube stores it only in your local SQLite database.",
    },
    GuideStep {
        number: 5,
        short_label: "Restrict",
        title: "Restrict & Paste Below",
        body: "Click your new key in Credentials → under \"API restrictions\", select \"Restrict key\", choose \"YouTube Data API v3\", then save. Paste the key in the field below and launch OuTube.",
        action_label: None,
        action_url: None,
        hint: "You can always change this key or reopen this guide later in Settings.",
    },
];

pub fn render_onboarding_screen(
    app: &OutlierRadarApp,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let step_idx = app.onboarding_step.min(GUIDE_STEPS.len() - 1);
    let step = &GUIDE_STEPS[step_idx];
    let is_first = step_idx == 0;
    let is_last = step_idx == GUIDE_STEPS.len() - 1;

    div()
        .size_full()
        .bg(palette::bg())
        .text_color(palette::text_primary())
        .overflow_y_scrollbar()
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .child(
            v_flex()
                .w_full()
                .max_w(px(640.0))
                .gap_5()
                // Brand header
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .size(px(8.0))
                                        .rounded_full()
                                        .bg(palette::emerald()),
                                )
                                .child(
                                    div()
                                        .text_size(px(20.0))
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(palette::text_primary())
                                        .child("OuTube"),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(palette::text_secondary())
                                .child("Connect a free YouTube Data API v3 key to unlock outlier scoring, live velocity, and 10K-quota discovery scrapes."),
                        ),
                )
                // Interactive step indicator pills
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .flex_wrap()
                        .children(GUIDE_STEPS.iter().enumerate().map(|(i, s)| {
                            let active = i == step_idx;
                            let done = i < step_idx;
                            div()
                                .id(gpui_kit::ElementId::Name(format!("guide-step-{i}").into()))
                                .px_3()
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(if active {
                                    palette::emerald_border()
                                } else {
                                    palette::hairline()
                                })
                                .bg(if active {
                                    palette::emerald_subtle()
                                } else {
                                    palette::bg()
                                })
                                .hover(|st| st.bg(palette::surface_hover()))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.onboarding_step = i;
                                    cx.notify();
                                }))
                                .child(
                                    h_flex()
                                        .gap_1()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .font_family("Cascadia Mono")
                                                .text_color(if active || done {
                                                    palette::emerald()
                                                } else {
                                                    palette::text_muted()
                                                })
                                                .child(if done {
                                                    "✓".to_string()
                                                } else {
                                                    s.number.to_string()
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(if active {
                                                    palette::text_primary()
                                                } else {
                                                    palette::text_secondary()
                                                })
                                                .child(s.short_label),
                                        ),
                                )
                        })),
                )
                // Active step detail panel
                .child(
                    v_flex()
                        .w_full()
                        .p_5()
                        .gap_3()
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(palette::hairline())
                        .bg(palette::surface_hover())
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .child(
                                    div()
                                        .text_size(px(15.0))
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(palette::text_primary())
                                        .child(format!("{}. {}", step.number, step.title)),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_family("Cascadia Mono")
                                        .text_color(palette::text_muted())
                                        .child(format!("Step {} / {}", step.number, GUIDE_STEPS.len())),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(palette::text_secondary())
                                .child(step.body),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .pt_1()
                                .gap_3()
                                .flex_wrap()
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(palette::text_muted())
                                        .child(step.hint),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .child(if let (Some(label), Some(url)) = (step.action_label, step.action_url) {
                                            Button::new("onboarding-open-console")
                                                .small()
                                                .outline()
                                                .label(label)
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.open_external_setup_url(url, window, cx);
                                                }))
                                                .into_any_element()
                                        } else {
                                            div().into_any_element()
                                        })
                                        .child(
                                            Button::new("onboarding-prev")
                                                .small()
                                                .ghost()
                                                .disabled(is_first)
                                                .label("Back")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.onboarding_step = this.onboarding_step.saturating_sub(1);
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("onboarding-next")
                                                .small()
                                                .outline()
                                                .disabled(is_last)
                                                .label("Next Step")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if this.onboarding_step + 1 < GUIDE_STEPS.len() {
                                                        this.onboarding_step += 1;
                                                    }
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        ),
                )
                // Direct API Key entry & launch actions
                .child(
                    v_flex()
                        .w_full()
                        .gap_3()
                        .pt_2()
                        .border_t_1()
                        .border_color(palette::hairline())
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                        .text_color(palette::text_secondary())
                                        .child("YouTube Data API v3 Key"),
                                )
                                .child(
                                    Button::new("onboarding-quick-creds")
                                        .ghost()
                                        .xsmall()
                                        .label("Get / View Key in Cloud Console →")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.open_external_setup_url(
                                                "https://console.cloud.google.com/apis/credentials",
                                                window,
                                                cx,
                                            );
                                        })),
                                ),
                        )
                        .child(Input::new(&app.yt_api_key_input).small().mask_toggle())
                        .children(app.yt_key_status.as_ref().map(|status| {
                            let (color, text) = match status {
                                Ok(msg) => (palette::emerald(), format!("✓ {msg}")),
                                Err(err) => (gpui_kit::rgb(0xF87171).into(), format!("✗ {err}")),
                            };
                            div()
                                .text_xs()
                                .font_family("Cascadia Mono")
                                .text_color(color)
                                .child(text)
                        }))
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .gap_3()
                                .flex_wrap()
                                .child(
                                    Button::new("onboarding-skip")
                                        .small()
                                        .ghost()
                                        .label("Skip for now (Use RSS mode)")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.show_onboarding = false;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("onboarding-save-launch")
                                        .small()
                                        .primary()
                                        .label("Save & Launch OuTube")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.save_api_key_and_launch(window, cx);
                                        })),
                                ),
                        ),
                ),
        )
}
