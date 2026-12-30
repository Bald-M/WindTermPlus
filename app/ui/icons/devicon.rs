//! Devicon v2.17.0 original SVGs (https://github.com/devicons/devicon).
//! The premultiplied sheets include a light rim on dark logos for contrast.
//! See assets/icons/Devicon-LICENSE.txt and Brands-NOTICES.txt for sources.
use eframe::egui::{ColorImage, Id, Pos2, Rect, Ui, vec2};
use std::sync::LazyLock;

// IDs 118–159 are fixed. Append new brands to BRANDS below.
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

pub(super) const BRANDS: [(&str, &str); 160] = [
    ("Tencent", "腾讯"),
    ("Alibaba", "阿里巴巴"),
    ("Meituan", "美团"),
    ("JD.com", "京东"),
    ("Baidu", "百度"),
    ("ByteDance", "字节跳动"),
    ("Huawei", "华为"),
    ("Xiaomi", "小米"),
    ("Bilibili", "哔哩哔哩"),
    ("Ant Group", "蚂蚁集团"),
    ("Tencent Cloud", "腾讯云"),
    ("Alibaba Cloud", "阿里云"),
    ("Baidu AI Cloud", "百度智能云"),
    ("WeChat", "微信"),
    ("Volcengine", "火山引擎"),
    ("DeepSeek", "深度求索"),
    ("Qwen", "通义千问"),
    ("Doubao", "豆包"),
    ("Hunyuan", "腾讯混元"),
    ("Zhipu AI", "智谱"),
    ("Facebook", "Facebook（脸书）"),
    ("Instagram", "Instagram（Ins）"),
    ("TikTok", "TikTok"),
    ("Meta", "Meta"),
    ("YouTube", "YouTube"),
    ("X", "X（原推特）"),
    ("WhatsApp", "WhatsApp"),
    ("Telegram", "Telegram"),
    ("Discord", "Discord"),
    ("Reddit", "Reddit"),
    ("Huawei Cloud", "华为云"),
    ("JD Cloud", "京东云"),
    ("Kingsoft Cloud", "金山云"),
    ("QingCloud", "青云"),
    ("Qiniu", "七牛云"),
    ("Upyun", "又拍云"),
    ("UCloud", "UCloud"),
    ("Vultr", "Vultr"),
    ("Linode", "Linode"),
    ("Hetzner", "Hetzner"),
    ("OVHcloud", "OVHcloud"),
    ("Oracle Cloud", "甲骨文云"),
    ("CloudCone", "CloudCone"),
    ("BandwagonHost", "搬瓦工"),
    ("Vercel", "Vercel"),
    ("Netlify", "Netlify"),
    ("Backblaze", "Backblaze"),
    ("Heroku", "Heroku"),
    ("Fly.io", "Fly.io"),
    ("Render", "Render"),
    ("ChatGPT", "ChatGPT"),
    ("Claude", "Claude"),
    ("Gemini", "Gemini"),
    ("Grok", "Grok"),
    ("Kimi", "Kimi"),
    ("OpenRouter", "OpenRouter"),
    ("Ollama", "Ollama"),
    ("Hugging Face", "Hugging Face"),
    ("Perplexity", "Perplexity"),
    ("Mistral", "Mistral"),
    ("Cohere", "Cohere"),
    ("GitHub Copilot", "GitHub Copilot"),
    ("Anthropic", "Anthropic"),
    ("LM Studio", "LM Studio"),
    ("Proxmox", "Proxmox"),
    ("VMware", "VMware"),
    ("VirtualBox", "VirtualBox"),
    ("Portainer", "Portainer"),
    ("Rancher", "Rancher"),
    ("OpenStack", "OpenStack"),
    ("K3s", "K3s"),
    ("Vagrant", "Vagrant"),
    ("containerd", "containerd"),
    ("Oracle", "甲骨文"),
    ("SQL Server", "SQL Server"),
    ("ClickHouse", "ClickHouse"),
    ("TiDB", "TiDB"),
    ("OceanBase", "OceanBase"),
    ("InfluxDB", "InfluxDB"),
    ("Cassandra", "Cassandra"),
    ("Neo4j", "Neo4j"),
    ("CockroachDB", "CockroachDB"),
    ("Supabase", "Supabase"),
    ("BT Panel", "宝塔面板"),
    ("1Panel", "1Panel"),
    ("Zabbix", "Zabbix"),
    ("Harbor", "Harbor"),
    ("Nacos", "Nacos"),
    ("Consul", "Consul"),
    ("Traefik", "Traefik"),
    ("Kafka", "Kafka"),
    ("Tomcat", "Tomcat"),
    ("Caddy", "Caddy"),
    ("Argo CD", "Argo CD"),
    ("Vault", "Vault"),
    ("OpenTelemetry", "OpenTelemetry"),
    ("Loki", "Loki"),
    ("OpenWrt", "OpenWrt"),
    ("WireGuard", "WireGuard"),
    ("OpenVPN", "OpenVPN"),
    ("Tailscale", "Tailscale"),
    ("ZeroTier", "ZeroTier"),
    ("Fortinet", "Fortinet"),
    ("Cisco", "思科"),
    ("pfSense", "pfSense"),
    ("MikroTik", "MikroTik"),
    ("Wireshark", "Wireshark"),
    ("GitHub", "GitHub"),
    ("Gitee", "码云"),
    ("Bitbucket", "Bitbucket"),
    ("JetBrains", "JetBrains"),
    ("Cursor", "Cursor"),
    ("Android Studio", "Android Studio"),
    ("Eclipse", "Eclipse"),
    ("Neovim", "Neovim"),
    ("IntelliJ IDEA", "IntelliJ IDEA"),
    ("PyCharm", "PyCharm"),
    ("Douyin", "抖音"),
    ("Kuaishou", "快手"),
    ("Xiaohongshu", "小红书"),
    ("Zhihu", "知乎"),
    ("Weibo", "微博"),
    ("Pinduoduo", "拼多多"),
    ("Taobao", "淘宝"),
    ("Alipay", "支付宝"),
    ("DingTalk", "钉钉"),
    ("Lark", "飞书"),
    ("WeCom", "企业微信"),
    ("Google", "谷歌"),
    ("Microsoft", "微软"),
    ("Netflix", "奈飞"),
    ("Spotify", "Spotify"),
    ("Amazon", "亚马逊"),
    ("Notion", "Notion"),
    ("Slack", "Slack"),
    ("LinkedIn", "领英"),
    ("Synology", "群晖"),
    ("QNAP", "威联通"),
    ("TrueNAS", "TrueNAS"),
    ("Unraid", "Unraid"),
    ("Home Assistant", "Home Assistant"),
    ("Jellyfin", "Jellyfin"),
    ("Plex", "Plex"),
    ("Steam", "Steam"),
    ("Epic Games", "Epic Games"),
    ("Xbox", "Xbox"),
    ("PlayStation", "PlayStation"),
    ("Minecraft", "我的世界"),
    ("PROD · Production", "PROD · 生产环境"),
    ("UAT · Acceptance", "UAT · 验收环境"),
    ("TEST · Testing", "TEST · 测试环境"),
    ("DEV · Development", "DEV · 开发环境"),
    ("STG · Staging", "STG · 预发布环境"),
    ("Bastion host", "堡垒机"),
    ("Load balancer", "负载均衡"),
    ("Backup server", "备份服务器"),
    ("Database server", "数据库服务器"),
    ("Web server", "Web 服务器"),
    ("Gateway / Proxy", "网关 / 代理"),
    ("GPU server", "GPU 算力服务器"),
];

const COLUMNS: usize = 6;
const BRAND_COLUMNS: usize = 10;
static SMALL: LazyLock<ColorImage> =
    LazyLock::new(|| sheet(include_bytes!("../../../assets/icons/devicon-16.png"), 16));
static LARGE: LazyLock<ColorImage> =
    LazyLock::new(|| sheet(include_bytes!("../../../assets/icons/devicon-32.png"), 32));
static BRANDS_SMALL: LazyLock<ColorImage> =
    LazyLock::new(|| brand_sheet(include_bytes!("../../../assets/icons/brands-16.png"), 16));
static BRANDS_LARGE: LazyLock<ColorImage> =
    LazyLock::new(|| brand_sheet(include_bytes!("../../../assets/icons/brands-32.png"), 32));

fn sheet(bytes: &[u8], side: usize) -> ColorImage {
    super::sheet(
        bytes,
        [COLUMNS * side, NAMES.len().div_ceil(COLUMNS) * side],
    )
    .unwrap()
}

fn brand_sheet(bytes: &[u8], side: usize) -> ColorImage {
    super::sheet(
        bytes,
        [
            BRAND_COLUMNS * side,
            BRANDS.len().div_ceil(BRAND_COLUMNS) * side,
        ],
    )
    .unwrap()
}

fn tile(index: usize, large: bool) -> ColorImage {
    let (small, big, columns, i) = if index < NAMES.len() {
        (&SMALL, &LARGE, COLUMNS, index)
    } else {
        (
            &BRANDS_SMALL,
            &BRANDS_LARGE,
            BRAND_COLUMNS,
            index - NAMES.len(),
        )
    };
    let sheet = if large { big } else { small };
    let side = sheet.width() / columns;
    sheet.region_by_pixels([i % columns * side, i / columns * side], [side; 2])
}

pub(super) fn paint(ui: &Ui, center: Pos2, index: usize) {
    let large = ui.ctx().pixels_per_point() > 1.;
    let id = Id::new(("devicon", index, large));
    super::bitmap(
        ui,
        Rect::from_center_size(center, vec2(16., 16.)),
        id,
        || tile(index, large),
    );
}

#[test]
fn technology_icons_have_visible_premultiplied_pixels_at_both_scales() {
    for large in [false, true] {
        let names = NAMES.into_iter().chain(BRANDS.map(|(en, _)| en));
        for (index, name) in names.enumerate() {
            let icon = tile(index, large);
            assert_eq!(icon.size, [if large { 32 } else { 16 }; 2], "{name}");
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
