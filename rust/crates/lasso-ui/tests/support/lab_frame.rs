use ratatui::{
    buffer::Buffer,
    style::{Color, Modifier},
};

pub fn save(buffer: &Buffer, tab: u8, width: u16) {
    let Ok(root) = std::env::var("LASSO_VISUAL_EVIDENCE_DIR") else {
        return;
    };
    let color = |color, fallback: &str| match color {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => fallback.into(),
    };
    let mut html = String::from(
        "<meta charset=utf-8><style>body{background:#091017;color:#c2d3e0;margin:0;font:14px/18px 'DejaVu Sans Mono';white-space:pre}span{display:inline-block;text-align:center;width:8.5px;height:18px;vertical-align:top}</style><body>",
    );
    let mut text = String::new();
    for row in buffer.content.chunks(usize::from(width)) {
        for cell in row {
            text.push_str(cell.symbol());
            let symbol = cell
                .symbol()
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            html.push_str(&format!(
                "<span style='color:{};background:{};font-weight:{}'>{symbol}</span>",
                color(cell.fg, "#c2d3e0"),
                color(cell.bg, "#091017"),
                if cell.modifier.contains(Modifier::BOLD) {
                    700
                } else {
                    400
                }
            ));
        }
        text.push('\n');
        html.push('\n');
    }
    let root = std::path::PathBuf::from(root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join(format!("demo-{tab}-{width}.html")), html).unwrap();
    std::fs::write(root.join(format!("demo-{tab}-{width}.txt")), text).unwrap();
}
