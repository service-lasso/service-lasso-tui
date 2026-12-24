#[path = "support/lab_frame.rs"]
mod lab_frame;
use lasso_ui::visual::{Edge, Graph, GraphData, Node};
use ratatui::{Terminal, backend::TestBackend, layout::Rect};

#[test]
fn graph_lab_panel_bounds_use_the_shared_two_row_shell() {
    for (w, h) in [(80, 24), (128, 39), (240, 54)] {
        let mut graph = Graph::default();
        graph.set_topology(true);
        // Reference IDs/edges are controlled test data only. The admitted
        // graph has no health, port or CPU measurements to imitate.
        let ids = [
            "traefik",
            "web",
            "api",
            "worker",
            "auth",
            "scheduler",
            "postgres",
            "redis",
            "mongo",
            "nats",
            "collector",
            "grafana",
        ];
        graph.load(GraphData {
            nodes: ids
                .into_iter()
                .map(|id| Node {
                    service_id: id.into(),
                    role: "service".into(),
                    presence: "present".into(),
                    available: true,
                })
                .collect(),
            edges: [
                ("web", "traefik"),
                ("api", "traefik"),
                ("auth", "traefik"),
                ("api", "web"),
                ("postgres", "api"),
                ("redis", "api"),
                ("nats", "api"),
                ("nats", "worker"),
                ("mongo", "worker"),
                ("postgres", "auth"),
                ("nats", "scheduler"),
                ("collector", "grafana"),
            ]
            .into_iter()
            .map(|(from, to)| Edge {
                from_service_id: from.into(),
                to_service_id: to.into(),
                kind: "provider".into(),
                state: "satisfied".into(),
            })
            .collect(),
        });
        graph.select("api");
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal
            .draw(|f| graph.draw(f, Rect::new(0, 2, w, h - 4)))
            .unwrap();
        let b = terminal.backend().buffer();
        lab_frame::save(b, 3, w);
        assert!(
            b[(2, 2)]
                .modifier
                .contains(ratatui::style::Modifier::UNDERLINED)
        );
        assert!(!b[(2, 2)].modifier.contains(ratatui::style::Modifier::BOLD));
        if w == 80 {
            assert_eq!(b[(74, 2)].symbol(), "‹");
            assert_eq!(b[(77, 2)].symbol(), "›");
        }
        assert_eq!(b[(1, 3)].symbol(), "╭");
        assert_eq!(b[(1, h - 3)].symbol(), "╰");
        let lines = (0..h)
            .map(|y| (0..w).map(|x| b[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>();
        assert!(lines[2].contains("Dependencies"));
        assert!(lines[3].contains("Topology") && lines[3].contains("100%"));
        assert!(lines[(h - 2) as usize].trim().is_empty());
        assert!(lines[(h - 1) as usize].trim().is_empty());
        if w >= 128 {
            let rail = ((w - 2) / 5).clamp(22, 34) + 1;
            let inspector_x = 1 + w - 2 - rail + 1;
            assert_eq!(b[(inspector_x, 3)].symbol(), "╭");
            assert!(lines.iter().any(|line| line.contains("Health: unreported")));
        }
    }
}
