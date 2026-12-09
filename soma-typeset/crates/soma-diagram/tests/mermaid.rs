//! Flowchart layouts and the TikZ correspondence round trip (ADR-0102).

use soma_core::Width;
use soma_diagram::{layout, to_tikz, DiagramLayout, LabelLine, Options, TextEngine};
use soma_math::{MathItem, MathLayout};
use soma_tikz::{Path, Segment};

struct FakeText;

impl FakeText {
    fn measure(&self, text: &str) -> LabelLine {
        let mut width = 0;
        for ch in text.chars() {
            width += if ch.is_ascii() { 2048 } else { 4096 };
        }
        let width = Width(width);
        let ascent = Width::from_em_frac(4, 5);
        let descent = Width::from_em_frac(1, 5);
        let mut items = Vec::new();
        if !text.is_empty() {
            items.push(MathItem::text(text, Width::ZERO, Width::ZERO, Width::EM));
        }
        LabelLine {
            text: text.to_string(),
            width,
            ascent,
            descent,
            items,
            rules: Vec::new(),
        }
    }
}

impl TextEngine for FakeText {
    fn line(&mut self, text: &str) -> LabelLine {
        self.measure(text)
    }

    fn wrap(&mut self, text: &str, max_width: Width) -> Vec<LabelLine> {
        let mut lines = Vec::new();
        let mut current = String::new();
        for ch in text.chars() {
            current.push(ch);
            if self.measure(&current).width.0 > max_width.0 && current.chars().count() > 1 {
                let mut trimmed = current.clone();
                trimmed.pop();
                lines.push(self.measure(&trimmed));
                current = String::from(ch);
            }
        }
        lines.push(self.measure(&current));
        lines
    }
}

fn compiled_as(dialect: soma_doc::DiagramDialect, source: &str) -> DiagramLayout {
    layout(dialect, source, &Options::default(), &mut FakeText).expect("diagram should compile")
}

fn compiled(source: &str) -> DiagramLayout {
    layout(
        soma_doc::DiagramDialect::Mermaid,
        source,
        &Options::default(),
        &mut FakeText,
    )
    .expect("diagram should compile")
}

#[test]
fn a_mermaid_flowchart_becomes_paths_and_labels() {
    let layout = compiled(
        "flowchart TD\n  A[开始] --> B{判断}\n  B -->|是| C[结束]\n  B -->|否| D[重试]\n  D --> B\n",
    );
    assert!(layout.tikz.width.0 > 0);
    assert!(layout.tikz.height.0 > 0);
    assert!(!layout.tikz.paths.is_empty(), "nodes and edges are paths");
    assert!(layout.texts.iter().any(|text| text.text == "开始"));
    assert!(layout.texts.iter().any(|text| text.text == "是"));
}

#[test]
fn a_dot_flowchart_becomes_paths_and_labels() {
    let layout = layout(
        soma_doc::DiagramDialect::Graphviz,
        "digraph G { rankdir=LR; A [label=\"输入\"]; B [label=\"处理\", shape=diamond]; A -> B [label=\"开始\"]; }",
        &Options::default(),
        &mut FakeText,
    )
    .expect("dot should compile");
    assert!(!layout.tikz.paths.is_empty());
    assert!(layout.texts.iter().any(|text| text.text == "输入"));
    assert!(layout.texts.iter().any(|text| text.text == "开始"));
}

#[test]
fn exported_tikz_parses_back_to_the_same_paths() {
    let layout = compiled("flowchart LR\n  A[输入] --> B{处理}\n  B --> C[输出]\n");
    let tikz = to_tikz(&layout);
    let mut measure = |text: &str, scale: i64| -> Option<MathLayout> {
        let line = FakeText.measure(text);
        let size = Width::EM.scale(scale as i32, 1000);
        let mut items = line.items;
        for item in &mut items {
            item.size = size;
            item.design = size;
        }
        Some(MathLayout {
            width: line.width,
            height: line.ascent,
            depth: line.descent,
            items,
            rules: Vec::new(),
            ..MathLayout::default()
        })
    };
    let parsed = soma_tikz::layout(&tikz, 65_536, &mut measure).expect("exported TikZ parses");
    assert_eq!(parsed.paths.len(), layout.tikz.paths.len());
    assert_eq!(parsed.items.len(), layout.texts.len());
    assert!(path_points(&parsed.paths) > 0);
}

fn path_points(paths: &[Path]) -> usize {
    paths
        .iter()
        .map(|path| {
            1 + path
                .segments
                .iter()
                .filter(|segment| !matches!(segment, Segment::Close))
                .count()
        })
        .sum()
}

#[test]
fn plain_text_is_never_a_diagram() {
    assert!(soma_doc::DiagramDialect::detect(None, "plain text\nA --> B").is_none());
    assert_eq!(
        soma_doc::DiagramDialect::detect(None, "flowchart TD\nA --> B"),
        Some(soma_doc::DiagramDialect::Mermaid)
    );
    assert_eq!(
        soma_doc::DiagramDialect::detect(Some("text"), "flowchart TD\nA --> B"),
        None
    );
}

#[test]
fn directions_shapes_subgraphs_and_classes_compile() {
    for direction in ["TD", "BT", "LR", "RL"] {
        let source = format!(
            "flowchart {direction}\n  subgraph 核心\n    A([开始]) --> B[[处理]]\n  end\n  B --> C{{判断}}\n  C --> D[(库)]\n  classDef hot fill:#ffeeee,stroke:#cc0000\n  class D hot\n"
        );
        let layout = compiled(&source);
        assert!(!layout.tikz.paths.is_empty(), "{direction}");
        assert!(layout.texts.iter().any(|text| text.text == "核心"));
        assert!(!layout.texts.iter().any(|text| text.text == "missing"));
    }
}

const RANKED_SUBGRAPHS: &str = r#"flowchart TB
    subgraph L4[L4 策略与研究]
        A1[回测引擎]
        A2[策略 trait]
        A3[Arrow Schema]
    end
    subgraph L3[L3 交易运行时]
        B1[行情质量门]
        B2[风控与限流]
        B3[订单状态机]
        B4[执行客户端]
        B5[对账与恢复]
    end
    subgraph L2[L2 高性能 I/O]
        C1[行情适配器]
        C2[SPSC 队列]
        C3[Journal 服务]
        C4[遥测与探针]
    end
    subgraph L1[L1 内核与硬件]
        D1[XDP 与 AF_XDP]
        D2[eBPF]
        D3[CPU/NUMA/IRQ]
        D4[NIC/NVMe/PTP]
    end
    L4 --> L3
    L3 --> L2
    L2 --> L1
"#;

#[test]
fn subgraph_ids_rank_the_groups_instead_of_ghost_nodes() {
    let layout = compiled(RANKED_SUBGRAPHS);
    assert!(
        layout.tikz.width <= Width::from_em(45),
        "a ranked group stack stays inside a page measure, got {} em",
        layout.tikz.width.0 as f64 / 4096.0
    );
    for label in ["L4 策略与研究", "回测引擎", "对账与恢复", "eBPF"] {
        assert!(
            layout.texts.iter().any(|text| text.text == label),
            "missing label {label}"
        );
    }
    assert!(
        !layout.texts.iter().any(|text| text.text == "L4"),
        "the subgraph id must not become a node"
    );
}

const STATE_RECOVERY: &str = r#"stateDiagram-v2
    [*] --> NORMAL
    NORMAL --> DEGRADED: 序号缺口、环溢出、丢包、解析错误
    DEGRADED --> RECOVERING: 请求快照或重放
    RECOVERING --> NORMAL: 连续性验证通过
    RECOVERING --> HALTED: 恢复超时或失败
    DEGRADED --> HALTED: 无恢复路径
    HALTED --> RECOVERING: 人工或自动重启
"#;

#[test]
fn a_mermaid_state_diagram_becomes_paths_and_labels() {
    let layout = compiled(STATE_RECOVERY);
    assert!(!layout.tikz.paths.is_empty());
    for label in ["NORMAL", "DEGRADED", "RECOVERING", "HALTED", "无恢复路径"] {
        assert!(
            layout.texts.iter().any(|text| text.text == label),
            "missing label {label}"
        );
    }
}

#[test]
fn a_state_diagram_may_use_several_terminals() {
    let source = r#"stateDiagram-v2
    [*] --> Created
    Created --> Sent
    Sent --> Filled
    Sent --> Unknown
    Filled --> [*]
    Unknown --> [*]
"#;
    let layout = compiled(source);
    assert!(layout.texts.iter().any(|text| text.text == "Filled"));
    assert!(!layout.tikz.paths.is_empty());
}

#[test]
fn an_xmind_outline_becomes_a_mind_map() {
    let layout = compiled_as(
        soma_doc::DiagramDialect::Xmind,
        "# 中心主题\n## 分支一\n### 子分支\n## 分支二\n",
    );
    for label in ["中心主题", "分支一", "子分支", "分支二"] {
        assert!(
            layout.texts.iter().any(|text| text.text == label),
            "missing label {label}"
        );
    }
    assert!(!layout.tikz.paths.is_empty());
}

#[test]
fn xmind_is_only_recognised_from_an_explicit_tag() {
    assert_eq!(
        soma_doc::DiagramDialect::detect(Some("xmind"), "# 中心主题\n## 分支\n"),
        Some(soma_doc::DiagramDialect::Xmind)
    );
    assert_eq!(
        soma_doc::DiagramDialect::detect(None, "# 中心主题\n## 分支\n"),
        None
    );
    assert_eq!(
        soma_doc::DiagramDialect::detect(Some("xmind-source"), "# 中心主题"),
        None
    );
}

#[test]
fn a_dot_cluster_and_self_loop_are_drawn() {
    let layout = layout(
        soma_doc::DiagramDialect::Graphviz,
        "digraph G { subgraph cluster_a { label=\"组\"; A; B; } A -> A [label=\"重试\"]; A -> B; }",
        &Options::default(),
        &mut FakeText,
    )
    .expect("dot should compile");
    assert!(layout.texts.iter().any(|text| text.text == "组"));
    assert!(layout.texts.iter().any(|text| text.text == "重试"));
    assert!(!layout.tikz.paths.is_empty());
}
