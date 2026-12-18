pub mod layout;
pub mod paint;
use crate::css::Style;
#[derive(Debug, Clone)]
pub struct Run {
    pub text: String,
    pub style: Style,
}
#[derive(Debug, Clone, Default)]
pub enum Kind {
    #[default]
    Text,
    Rule,
    Button {
        id: u32,
        label: String,
        disabled: bool,
    },
    Image {
        src: String,
        alt: String,
    },
    Svg(SvgImage),
    Group(Vec<Block>),
    Form {
        action: String,
        fields: Vec<Field>,
        submit: String,
    },
}
#[derive(Debug, Clone)]
pub struct SvgImage {
    pub width: f32,
    pub height: f32,
    pub view_box: [f32; 4],
    pub shapes: Vec<SvgShape>,
}
#[derive(Debug, Clone)]
pub enum SvgShape {
    Rect { x: f32, y: f32, width: f32, height: f32, fill: Option<egui::Color32>, stroke: Option<egui::Color32>, stroke_width: f32 },
    Circle { x: f32, y: f32, radius: f32, fill: Option<egui::Color32>, stroke: Option<egui::Color32>, stroke_width: f32 },
    Line { x1: f32, y1: f32, x2: f32, y2: f32, stroke: egui::Color32, stroke_width: f32 },
    Polygon { points: Vec<[f32;2]>, fill: Option<egui::Color32>, stroke: Option<egui::Color32>, stroke_width: f32, closed: bool },
}
#[derive(Debug, Clone)]
pub struct Field {
    pub key: String,
    pub hint: String,
    pub value: String,
    pub hidden: bool,
    pub required: bool,
}
#[derive(Debug, Clone, Default)]
pub struct Block {
    pub kind: Kind,
    pub style: Style,
    pub runs: Vec<Run>,
    pub anchor: Option<String>,
}
#[derive(Debug, Clone, Default)]
pub struct Page {
    pub scripts_blocked: bool,
    pub style_input: Option<std::sync::Arc<layout::StyleInput>>,
    pub viewport: crate::css::Viewport,
    /// Canvas background inherited from the root element (CSS paints it across the viewport).
    pub canvas_bg: Option<egui::Color32>,
    pub source: Option<std::sync::Arc<crate::javascript::Source>>,
    pub title: String,
    pub url: String,
    pub blocks: Vec<Block>,
    pub images: Vec<String>,
    pub rules: usize,
    pub text: String,
}
