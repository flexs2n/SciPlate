use std::sync::Arc;

use biofig_stats::{DatasetTable, PlotKind, PlotStyle, render_plot_svg};
use serde::{Deserialize, Serialize};

use crate::units::{PointMm, RectMm};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlotNode {
    pub id: String,
    pub dataset_ref: String,
    pub kind: PlotKind,
    pub position: PointMm,
    pub style: PlotStyle,
    pub cached_svg: Arc<String>,
    pub summary_line: String,
}

impl PlotNode {
    pub fn from_dataset(
        id: impl Into<String>,
        dataset: &DatasetTable,
        kind: PlotKind,
        position: PointMm,
        style: PlotStyle,
    ) -> Self {
        let rendered = render_plot_svg(dataset, kind, &style);
        Self {
            id: id.into(),
            dataset_ref: dataset.id.clone(),
            kind,
            position,
            style,
            cached_svg: Arc::new(rendered.svg),
            summary_line: rendered.summary_line,
        }
    }

    pub fn rebuild_from_dataset(&mut self, dataset: &DatasetTable) {
        let rendered = render_plot_svg(dataset, self.kind, &self.style);
        self.cached_svg = Arc::new(rendered.svg);
        self.summary_line = rendered.summary_line;
    }

    pub fn bounding_box(&self) -> RectMm {
        RectMm::new(
            self.position.x,
            self.position.y,
            self.style.width_mm,
            self.style.height_mm,
        )
    }
}
