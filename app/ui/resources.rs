use super::{Palette, widgets::sub_ui};
use crate::{Language, language::local_format, monitor::Monitor};
use eframe::egui::{self, Color32, Rect, Stroke, Ui, vec2};

pub(super) fn label(lang: Language) -> &'static str {
    lang.pick("Resources", "服务器资源")
}

fn units(mut n: f32) -> String {
    for unit in ["B", "K", "M", "G", "T"] {
        if n < 1024. || unit == "T" {
            return if n >= 100. || unit == "B" {
                format!("{n:.0}{unit}")
            } else {
                format!("{n:.1}{unit}")
            };
        }
        n /= 1024.;
    }
    unreachable!()
}

fn chart(ui: &mut Ui, p: Palette, series: &[(Color32, Vec<f32>)]) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 3., p.field);
    for y in [0.25, 0.5, 0.75] {
        painter.hline(
            rect.x_range(),
            rect.top() + rect.height() * y,
            Stroke::new(0.5_f32, p.line),
        );
    }
    let peak = series
        .iter()
        .flat_map(|(_, v)| v)
        .copied()
        .fold(1., f32::max);
    for (color, values) in series {
        let points: Vec<_> = values
            .iter()
            .rev()
            .enumerate()
            .map(|(i, v)| {
                rect.right_bottom()
                    - vec2(
                        rect.width() * i as f32 / 59.,
                        2. + (rect.height() - 4.) * v / peak,
                    )
            })
            .collect();
        if let Some(pt) = points.first() {
            painter.circle_filled(*pt, 2., *color);
        }
        painter.add(egui::Shape::line(points, Stroke::new(1.5_f32, *color)));
    }
}

pub(super) fn show(ui: &mut Ui, p: Palette, rect: Rect, m: &mut Monitor) {
    let ui = &mut sub_ui(ui, rect.shrink(5.), "resources");
    let lang = Language::current(ui.ctx());
    let title = label(lang);
    ui.horizontal(|ui| {
        ui.strong(title);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("×").clicked() {
                m.open = false;
            }
        });
    });
    ui.separator();
    ui.spacing_mut().item_spacing.y = 3.;
    if !m.open {
        return;
    }
    m.poll(ui.ctx());
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if m.failed {
                ui.label(lang.pick(
                    "Sampling failed. Check the SSH login, channel limits and Linux /proc.",
                    "采样失败，请检查 SSH 登录、通道权限和 Linux /proc。",
                ));
                if ui.button(lang.pick("Retry", "重试")).clicked() {
                    m.retry();
                }
                return;
            }
            let Some(s) = &m.sample else {
                ui.label(lang.pick("Waiting for SSH login...", "等待 SSH 登录和首次采样…"));
                return;
            };
            let green = if p.dark {
                Color32::from_rgb(79, 208, 158)
            } else {
                Color32::from_rgb(15, 133, 95)
            };
            let orange = if p.dark {
                p.amber
            } else {
                Color32::from_rgb(188, 89, 31)
            };
            ui.horizontal(|ui| {
                ui.colored_label(green, "●");
                if ui
                    .add(
                        egui::Label::new(if s.ip.is_empty() { "SSH" } else { &s.ip })
                            .sense(egui::Sense::click())
                            .truncate(),
                    )
                    .on_hover_text(lang.pick("Copy IP", "复制 IP"))
                    .clicked()
                    && !s.ip.is_empty()
                {
                    ui.ctx().copy_text(s.ip.clone());
                }
            });
            let minutes = s.uptime as u64 / 60;
            ui.label(local_format!(
                lang,
                "Up {}d {:02}h {:02}m",
                "运行 {}天 {:02}时 {:02}分",
                minutes / 1440,
                minutes / 60 % 24,
                minutes % 60
            ));
            ui.label(format!("{}  {}", lang.pick("Load", "负载"), s.load));
            for (name, fraction, detail, color) in [
                ("CPU", m.cpu, String::new(), green),
                (
                    lang.pick("Mem", "内存"),
                    Some(s.memory.0 as f32 / s.memory.1 as f32),
                    capacity(s.memory),
                    orange,
                ),
                (
                    lang.pick("Swap", "交换"),
                    (s.swap.1 > 0).then(|| s.swap.0 as f32 / s.swap.1 as f32),
                    capacity(s.swap),
                    p.accent,
                ),
            ] {
                let value = fraction.map_or("—".into(), |x| format!("{:.0}%", 100. * x));
                ui.small(format!("{name}  {value}  {detail}"));
                let (bar, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 5.), egui::Sense::hover());
                ui.painter().rect_filled(bar, 2., p.field);
                if let Some(x) = fraction
                    && x > 0.
                {
                    ui.painter().rect_filled(
                        Rect::from_min_size(bar.min, vec2(bar.width() * x, 5.)),
                        2.,
                        color,
                    );
                }
            }
            ui.separator();
            if s.processes.is_empty() {
                ui.weak(lang.pick("No process data", "暂无进程数据"));
            } else {
                let width = (ui.available_width() - 92.).max(30.);
                egui::Grid::new("top")
                    .striped(true)
                    .spacing([6., 2.])
                    .min_col_width(20.)
                    .show(ui, |ui| {
                        for h in ["RSS", "CPU%", lang.pick("Command", "命令")] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for (rss, cpu, name) in &s.processes {
                            ui.small(units(*rss as f32 * 1024.));
                            ui.small(cpu);
                            ui.add_sized([width, 16.], egui::Label::new(name).truncate())
                                .on_hover_text(name);
                            ui.end_row();
                        }
                    });
            }
            ui.separator();
            if s.network.is_empty() {
                ui.weak(lang.pick("No network interface", "暂无网卡"));
            } else {
                egui::ComboBox::from_id_salt("interface")
                    .selected_text(&m.interface)
                    .show_ui(ui, |ui| {
                        for name in s.network.keys() {
                            if ui
                                .selectable_value(&mut m.interface, name.clone(), name)
                                .changed()
                            {
                                m.rates.clear();
                            }
                        }
                    });
                ui.horizontal_wrapped(|ui| {
                    for (i, arrow, color) in [(0, "↑", orange), (1, "↓", green)] {
                        let rate = m.rates.back().map_or("—".into(), |r| units(r[i]));
                        ui.colored_label(color, format!("{arrow}{rate}/s"));
                    }
                });
                chart(
                    ui,
                    p,
                    &[
                        (orange, m.rates.iter().map(|r| r[0]).collect()),
                        (green, m.rates.iter().map(|r| r[1]).collect()),
                    ],
                );
            }
            ui.small(local_format!(
                lang,
                "SSH time  {:.0} ms",
                "SSH 耗时  {:.0} ms",
                m.latency.back().copied().unwrap_or_default()
            ));
            chart(ui, p, &[(p.accent, m.latency.iter().copied().collect())]);
        });
}

fn capacity((used, total): (u64, u64)) -> String {
    format!(
        "{}/{}",
        units(used as f32 * 1024.),
        units(total as f32 * 1024.)
    )
}
