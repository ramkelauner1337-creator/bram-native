use gpui::{
    App, Application, Bounds, Context, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    rgb, size,
};

struct BramGpuiPreview;

impl Render for BramGpuiPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .bg(rgb(0x0b0c0e))
            .text_color(rgb(0xe6eaf0))
            .child(
                // Left Server Rail
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .w(px(68.0))
                    .h_full()
                    .py_3()
                    .gap_3()
                    .bg(rgb(0x0b0c0e))
                    .border_r_1()
                    .border_color(rgb(0x1e2229))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(44.0))
                            .rounded_xl()
                            .bg(rgb(0xff5500))
                            .text_color(rgb(0xffffff))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("B"),
                    ),
            )
            .child(
                // Sidebar
                div()
                    .flex()
                    .flex_col()
                    .w(px(244.0))
                    .h_full()
                    .p_3()
                    .gap_2()
                    .bg(rgb(0x131519))
                    .border_r_1()
                    .border_color(rgb(0x1e2229))
                    .child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .bg(rgb(0x281812))
                            .border_1()
                            .border_color(rgb(0x7e341a))
                            .text_color(rgb(0xffffff))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("Главная"),
                    )
                    .child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .text_color(rgb(0x8b949e))
                            .child("Друзья"),
                    )
                    .child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .text_color(rgb(0x8b949e))
                            .child("Голосовое лобби"),
                    ),
            )
            .child(
                // Main Content
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .h_full()
                    .p_6()
                    .gap_5()
                    .bg(rgb(0x101215))
                    .child(
                        // Hero Card
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .p_7()
                            .rounded_xl()
                            .bg(rgb(0x181b20))
                            .border_1()
                            .border_color(rgb(0x2a2f38))
                            .shadow_lg()
                            .child(
                                div()
                                    .text_size(px(28.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(0xffffff))
                                    .child("Твоя команда на связи"),
                            )
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .text_color(rgb(0x8b949e))
                                    .child("Bram Native на GPUI (движок Zed) — нативный GPU-рендеринг без WebView."),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_3()
                                    .pt_2()
                                    .child(
                                        div()
                                            .px_4()
                                            .py_2()
                                            .rounded_lg()
                                            .bg(rgb(0xff5500))
                                            .text_color(rgb(0xffffff))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child("+ Создать сервер"),
                                    )
                                    .child(
                                        div()
                                            .px_4()
                                            .py_2()
                                            .rounded_lg()
                                            .bg(rgb(0x1e2229))
                                            .border_1()
                                            .border_color(rgb(0x2d333d))
                                            .text_color(rgb(0xe6eaf0))
                                            .child("Голосовое лобби"),
                                    ),
                            ),
                    ),
            )
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(780.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| BramGpuiPreview),
        )
        .unwrap();
    });
}
