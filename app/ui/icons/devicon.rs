//! Devicon v2.17.0 original SVGs (https://github.com/devicons/devicon).
//! The premultiplied sheets include a light rim on dark logos for contrast.
//! See assets/icons/Devicon-LICENSE.txt. Trademarks belong to their owners.
use eframe::egui::{ColorImage, Id, Pos2, Rect, Ui, vec2};
use std::sync::LazyLock;

// Stored session IDs follow this order. Append new entries at the end.
pub(super) const NAMES: [&str; 42] = [
    "Fedora",
    "Arch Linux",
    "Linux Mint",
    "Rocky Linux",
    "Red Hat",
    "NixOS",
    "Raspberry Pi",
    "Gentoo",
    "Azure",
    "Google Cloud",
    "DigitalOcean",
    "Cloudflare",
    "Kubernetes",
    "Podman",
    "Helm",
    "Terraform",
    "Ansible",
    "NGINX",
    "Apache",
    "Jenkins",
    "GitLab",
    "GitHub Actions",
    "PostgreSQL",
    "MySQL",
    "MariaDB",
    "SQLite",
    "MongoDB",
    "Redis",
    "Elasticsearch",
    "RabbitMQ",
    "Grafana",
    "Prometheus",
    "Python",
    "Go",
    "Java",
    "Node.js",
    "PHP",
    ".NET",
    "JavaScript",
    "TypeScript",
    "Visual Studio Code",
    "Vim",
];

const COLUMNS: usize = 6;
static SMALL: LazyLock<ColorImage> =
    LazyLock::new(|| sheet(include_bytes!("../../../assets/icons/devicon-16.png"), 16));
static LARGE: LazyLock<ColorImage> =
    LazyLock::new(|| sheet(include_bytes!("../../../assets/icons/devicon-32.png"), 32));

fn sheet(bytes: &[u8], side: usize) -> ColorImage {
    super::sheet(
        bytes,
        [COLUMNS * side, NAMES.len().div_ceil(COLUMNS) * side],
    )
    .unwrap()
}

fn tile(sheet: &ColorImage, index: usize) -> ColorImage {
    let side = sheet.width() / COLUMNS;
    sheet.region_by_pixels([index % COLUMNS * side, index / COLUMNS * side], [side; 2])
}

pub(super) fn paint(ui: &Ui, center: Pos2, index: usize) {
    let sheet = if ui.ctx().pixels_per_point() <= 1. {
        &SMALL
    } else {
        &LARGE
    };
    let id = Id::new(("devicon", index, sheet.width()));
    super::bitmap(
        ui,
        Rect::from_center_size(center, vec2(16., 16.)),
        id,
        || tile(sheet, index),
    );
}

#[test]
fn technology_icons_have_visible_premultiplied_pixels_at_both_scales() {
    for sheet in [&*SMALL, &*LARGE] {
        for (index, name) in NAMES.iter().enumerate() {
            let icon = tile(sheet, index);
            assert!(icon.pixels.iter().any(|p| p.a() > 128), "{name}");
            assert!(
                icon.pixels
                    .iter()
                    .all(|p| p.r().max(p.g()).max(p.b()) <= p.a()),
                "{name}"
            );
        }
    }
}
