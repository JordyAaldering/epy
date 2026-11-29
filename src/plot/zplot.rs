use std::{collections::HashSet, hash::Hash};

use crate::{data::*, plot::*, tikzir::*};

pub struct ZPlot<Row, GroupKey, HueKey> {
    series_selector: Box<dyn Fn(&Row) -> GroupKey>,
    hue_selector: Box<dyn Fn(&Row) -> HueKey>,
    x_selector: Box<dyn Fn(&Row) -> f64>,
    y_selector: Box<dyn Fn(&Row) -> f64>,
    aggregation: AggregationMode,
    agg_filter: Option<Box<dyn Fn(HueKey, f64, f64) -> bool>>,
    xaxis_label: String,
    yaxis_label: String,
}

impl<Row, GroupKey, HueKey> ZPlot<Row, GroupKey, HueKey>
where
    Row: Clone,
    GroupKey: Clone + Eq + Hash + PartialOrd + ToString,
    HueKey: Clone + Eq + Hash + PartialOrd + ToString,
{
    /// Create a scatter plot where each unique value of `series_selector` becomes a
    /// separate series in the legend. Within each series, rows are grouped by
    /// `hue_selector` and the aggregated `(x_selector, y_selector)` point is plotted per group.
    pub fn new<GroupF, HueF, X, Y>(
        series_selector: GroupF,
        hue_selector: HueF,
        x_selector: X,
        y_selector: Y,
        aggregation: AggregationMode,
        xaxis_label: &str,
        yaxis_label: &str,
    ) -> Self
    where
        GroupF: Fn(&Row) -> GroupKey + 'static,
        HueF: Fn(&Row) -> HueKey + 'static,
        X: Fn(&Row) -> f64 + 'static,
        Y: Fn(&Row) -> f64 + 'static,
    {
        ZPlot {
            series_selector: Box::new(series_selector),
            hue_selector: Box::new(hue_selector),
            x_selector: Box::new(x_selector),
            y_selector: Box::new(y_selector),
            aggregation,
            agg_filter: None,
            xaxis_label: xaxis_label.into(),
            yaxis_label: yaxis_label.into(),
        }
    }

    /// Filter elements after aggregation.
    pub fn with_filter(mut self, filter: impl Fn(HueKey, f64, f64) -> bool + 'static) -> Self {
        self.agg_filter = Some(Box::new(filter));
        self
    }

    /// Get the unique hues present in the data frame, after filtering.
    pub fn hues(&self, df: &DataFrame<Row>) -> Vec<HueKey> {
        let grouped = df.clone()
            .group_by(|row| (self.series_selector)(row));

        let mut hues = HashSet::new();
        for gi in 0..grouped.num_groups() {
            for (hue, _, _) in self.points_by_hue(&grouped, gi) {
                hues.insert(hue);
            }
        }

        let mut hues: Vec<_> = hues.into_iter().collect();
        hues.sort_by(|a, b| a.partial_cmp(b).unwrap());
        hues
    }

    /// Get the aggregated axis coordinates for a series and hue.
    ///
    /// Returns `None` if the combination is absent or excluded by `with_filter`.
    pub fn point(&self, df: &DataFrame<Row>, series: &GroupKey, hue: &HueKey) -> Option<Cs> {
        let grouped = df.clone().group_by(|row| (self.series_selector)(row));
        let gi = grouped.keys().iter().position(|key| key == series)?;
        self.points_by_hue(&grouped, gi)
            .into_iter()
            .find(|(key, _, _)| key == hue)
            .map(|(_, x, y)| Cs::Axis(x, y))
    }

    fn points_by_hue(&self, grouped: &GroupedFrame<Row, GroupKey>, gi: usize) -> Vec<(HueKey, f64, f64)> {
        let subgroup = grouped.subgroup_by(gi, |row| (self.hue_selector)(row));
        let x_summary = subgroup.summarize_by_group(&self.x_selector, self.aggregation);
        let y_summary = subgroup.summarize_by_group(&self.y_selector, self.aggregation);

        let mut points: Vec<_> = x_summary
            .keys
            .into_iter()
            .zip(x_summary.centers)
            .zip(y_summary.centers)
            .map(|((hue, x), y)| (hue, x, y))
            .filter(|(hue, x, y)| {
                if let Some(filter) = &self.agg_filter {
                    filter(hue.clone(), *x, *y)
                } else {
                    true
                }
            })
            .collect();
        points.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        points
    }

    pub fn build_axis(&self, df: &DataFrame<Row>) -> Axis {
        let grouped = df.clone().group_by(|row| (self.series_selector)(row));
        let mut series_groups: Vec<(GroupKey, Vec<Cs>)> = Vec::new();

        for gi in 0..grouped.num_groups() {
            let series_key = grouped.keys()[gi].clone();
            let coordinates = self.points_by_hue(&grouped, gi)
                .into_iter()
                .map(|(_, x, y)| Cs::Plain(x, y))
                .collect();
            series_groups.push((series_key, coordinates));
        }

        let mut style = common_axis_style();
        style.xlabel = Some(self.xaxis_label.clone());
        style.ylabel = Some(self.yaxis_label.clone());
        line_legend_modifier(&mut style);
        style.x_major_grids = true;
        style.ymin = Some(0.0);

        let xgrid_style = style.style_overrides.entry("x grid style".into());
        xgrid_style.or_default().color = Some(GRID_COLOR.into());

        let mut elements = Vec::new();
        for (gi, (key, coordinates)) in series_groups.into_iter().enumerate() {
            let plot_options = StyleBuilder::default()
                .color(format!("colorblind{}", gi))
                .line_width(Dimension::Pt(1.0))
                .mark(MARKERS[gi % MARKERS.len()])
                .mark_size(Dimension::Pt(MARK_SIZE_PT))
                .mark_options(StyleBuilder::default()
                    .solid(true)
                    .draw("white")
                    .line_width(Dimension::Pt(-MARK_OUTLINE_PT))
                    .build()
                    .unwrap()
                )
                .build()
                .unwrap();

            elements.push(AxisElement::AddPlot {
                style: plot_options,
                coordinates,
                closed_cycle: false,
            });
            elements.push(AxisElement::LegendEntry(key.to_string()));
        }

        Axis { style, data: elements }
    }
}
