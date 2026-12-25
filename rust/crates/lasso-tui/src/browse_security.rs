//! Metadata explorer: nested tabs never grant access or resolve a secret.
use super::*;
impl Browse {
    pub(super) fn security_reading(&self) -> bool {
        matches!(
            self.page(),
            BrowsePage::Security | BrowsePage::Access | BrowsePage::Broker | BrowsePage::Mcp
        )
    }
    pub(super) fn security_tabs(&self) -> &'static [&'static str] {
        match self.page() {
            BrowsePage::Broker => &["RAM files", "References", "Providers", "Topology", "Review"],
            BrowsePage::Mcp => &["Clients", "Tools", "Role matrix", "Confirmations", "Audit"],
            _ => &["Actors", "Groups", "Permissions", "Mappings", "Assignments"],
        }
    }
    pub(super) fn security_rows(&self) -> Vec<&Record> {
        let tab = self.security_tabs()[self.detail_tab];
        self.visible
            .iter()
            .filter_map(|i| self.rows.get(*i))
            .filter(|r| match tab {
                "Actors" => r.state == "actor" || field(r, "actorKind").is_some(),
                "Groups" => r.state == "group",
                "Permissions" => r.state == "permission" || field(r, "permissionId").is_some(),
                "References" | "Providers" | "Topology" => self.page() == BrowsePage::Broker,
                "Tools" => r.state == "tool" || field(r, "guardedToolsAvailable").is_some(),
                "Clients" => r.state == "client",
                _ => false,
            })
            .collect()
    }
    pub(super) fn draw_security(&mut self, f: &mut Frame) {
        self.security_hits.clear();
        let screen = f.area();
        if screen.width < 40 || screen.height < 15 {
            return;
        }
        let r = Rect::new(2, 2, screen.width - 4, screen.height - 4);
        f.render_widget(ratatui::widgets::Clear, r);
        go_box(f, r, self.title(), CYAN);
        let mut x = r.x + 2;
        for (i, label) in self.security_tabs().iter().enumerate() {
            let width = (label.len() as u16 + 2).min(r.right().saturating_sub(x + 2));
            if width == 0 {
                break;
            }
            text(
                f,
                x,
                r.y + 2,
                width,
                &format!(" {label} "),
                if i == self.detail_tab { BG } else { DIM },
                if i == self.detail_tab { CYAN } else { PANEL },
            );
            self.security_hits
                .push((Rect::new(x, r.y + 2, width, 1), true, i));
            x += width + 1;
        }
        let mut row_hits = vec![];
        let rows = self.security_rows();
        let left = (r.width * 52 / 100).max(15);
        let table = Rect::new(r.x + 1, r.y + 4, left - 1, r.height - 7);
        let side = Rect::new(table.right() + 1, table.y, r.width - left - 3, table.height);
        go_box(f, table, self.security_tabs()[self.detail_tab], LINE);
        go_box(f, side, "Metadata", LINE);
        if rows.is_empty() {
            text(
                f,
                table.x + 2,
                table.y + 2,
                table.width.saturating_sub(4),
                "Not reported by Core",
                AMBER,
                PANEL,
            );
            let lines = go_wrap(
                "The admitted projection has no records for this view. No grants, mappings, secret values or tool executions are inferred.",
                side.width.saturating_sub(4),
            );
            f.render_widget(
                Paragraph::new(lines.join("\n")).fg(DIM),
                Rect::new(
                    side.x + 2,
                    side.y + 2,
                    side.width.saturating_sub(4),
                    side.height.saturating_sub(4),
                ),
            );
        } else {
            let cursor = self.detail_cursor.min(rows.len() - 1);
            let capacity = usize::from(table.height.saturating_sub(3)).max(1);
            let first = cursor.saturating_sub(capacity - 1);
            for (j, row) in rows.iter().skip(first).take(capacity).enumerate() {
                let y = table.y + 1 + j as u16;
                row_hits.push((
                    Rect::new(table.x + 1, y, table.width - 2, 1),
                    false,
                    first + j,
                ));
                let bg = if first + j == cursor { FOCUS } else { PANEL };
                text(
                    f,
                    table.x + 1,
                    y,
                    table.width - 2,
                    &format!(
                        "{} {}",
                        if first + j == cursor { "›" } else { " " },
                        row.name
                    ),
                    if first + j == cursor { CYAN } else { INK },
                    bg,
                );
            }
            let row = rows[cursor];
            let content = format!("{}\n{}\n\n{}", row.name, row.state, self.detail(row));
            let lines = go_wrap(&content, side.width.saturating_sub(4));
            f.render_widget(
                Paragraph::new(lines.join("\n")).fg(INK),
                Rect::new(
                    side.x + 2,
                    side.y + 1,
                    side.width.saturating_sub(4),
                    side.height.saturating_sub(2),
                ),
            );
        }
        self.security_hits.extend(row_hits);
        text(
            f,
            r.x + 3,
            r.bottom() - 2,
            r.width - 6,
            "Tab / Shift+Tab · pages     ↑ ↓ · records     Esc · Back     Metadata only",
            DIM,
            PANEL,
        );
    }
}
