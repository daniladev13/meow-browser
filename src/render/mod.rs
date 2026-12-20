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
    Media { source: Option<String>, poster: Option<String>, video: bool },
    Group(Vec<Block>),
    Form {
        action: String,
        fields: Vec<Field>,
        buttons: Vec<SubmitButton>,
        rows: Vec<FormRow>,
        can_submit: bool,
    },
}
#[derive(Clone)]
pub struct SvgImage {
    pub width: f32,
    pub height: f32,
    pub view_box: [f32; 4],
    pub shapes: Vec<SvgShape>,
    pub raster: Option<std::sync::Arc<egui::ColorImage>>,
    pub texture: Option<egui::TextureHandle>,
}
impl std::fmt::Debug for SvgImage{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{
        f.debug_struct("SvgImage").field("width",&self.width).field("height",&self.height)
            .field("view_box",&self.view_box).field("shapes",&self.shapes).field("rasterized",&self.raster.is_some()).finish()
    }
}
#[derive(Debug, Clone)]
pub enum SvgShape {
    Rect { x: f32, y: f32, width: f32, height: f32, fill: Option<egui::Color32>, stroke: Option<egui::Color32>, stroke_width: f32 },
    Circle { x: f32, y: f32, radius: f32, fill: Option<egui::Color32>, stroke: Option<egui::Color32>, stroke_width: f32 },
    Line { x1: f32, y1: f32, x2: f32, y2: f32, stroke: egui::Color32, stroke_width: f32 },
    Polygon { points: Vec<[f32;2]>, fill: Option<egui::Color32>, stroke: Option<egui::Color32>, stroke_width: f32, closed: bool },
}
#[derive(Debug, Clone)]
pub enum FieldControl {
    Text,
    Password,
    Select(Vec<(String,String)>),
    Checkbox,
    Radio,
}
#[derive(Debug, Clone, Default)]
pub struct FormRow {
    pub style: Style,
    pub fields: std::ops::Range<usize>,
    pub buttons: std::ops::Range<usize>,
}
#[derive(Debug, Clone)]
pub struct SubmitButton {
    pub key: String,
    pub value: String,
    pub label: String,
    pub style: Style,
    pub icon_only:bool,
}
#[derive(Debug, Clone)]
pub struct Field {
    pub key: String,
    pub hint: String,
    pub value: String,
    pub hidden: bool,
    pub required: bool,
    pub control: FieldControl,
    pub checked: bool,
    pub edited: bool,
    pub width: f32,
    pub style: Style,
}
#[derive(Debug, Clone, Default)]
pub struct Block {
    pub kind: Kind,
    pub style: Style,
    pub runs: Vec<Run>,
    pub anchor: Option<String>,
}
#[cfg(test)]
impl Block {
    pub fn text_runs(&self)->Vec<&Run>{
        match &self.kind {
            Kind::Group(children)=>children.iter().flat_map(Block::text_runs).collect(),
            _=>self.runs.iter().collect(),
        }
    }
}
#[derive(Debug, Clone, Default)]
pub struct Page {
    pub scripts_blocked: bool,
    pub media_csp: Vec<String>,
    pub media_assets:std::sync::Arc<crate::javascript::media::MediaStore>,
    pub style_input: Option<std::sync::Arc<layout::StyleInput>>,
    pub viewport: crate::css::Viewport,
    /// Canvas background inherited from the root element (CSS paints it across the viewport).
    pub canvas_bg: Option<egui::Color32>,
    pub canvas_background: Vec<crate::css::background::Layer>,
    pub source: Option<std::sync::Arc<crate::javascript::Source>>,
    pub title: String,
    pub url: String,
    pub blocks: Vec<Block>,
    pub images: Vec<String>,
    pub rules: usize,
    pub text: String,
}
