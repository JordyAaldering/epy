//! TikZ intermediate representation
use derive_builder::Builder;
use ordermap::{OrderMap, ordermap};

#[derive(Clone, Debug)]
pub struct TikzPicture {
    ax0: Axis,
    ax1: Option<Axis>,
}

impl TikzPicture {
    pub fn from_axis(ax: Axis) -> Self {
        Self { ax0: ax, ax1: None }
    }

    /// Create a twin-axis plot, and adjust the styling of the axes where
    /// necessary to make them fit in the bounding box, and to mirror the
    /// ticks of the second axis on the right side of the plot.
    pub fn from_twin(mut ax0: Axis, mut ax1: Axis) -> Self {
        ax1.style.legend_pos = ax0.style.legend_pos;
        ax1.style.legend_cell_align = ax0.style.legend_cell_align;
        for (key, style) in &ax0.style.style_overrides {
            if key.starts_with("legend") || key.starts_with("area legend") {
                ax1.style.style_overrides.insert(key.clone(), style.clone());
            }
        }
        for (key, code) in &ax0.style.code_overrides {
            if key.starts_with("legend") || key.starts_with("area legend") {
                ax1.style.code_overrides.insert(key.clone(), code.clone());
            }
        }

        // The width of the main axis is shrunk to reserve space for the right axis ticks and label, see `render_twin`.
        #[cfg(not(feature = "scale_only_axis"))]
        {
            ax0.style.width = Some(Dimension::Code("\\epytwinw".into()));
        }
        // Add ax0 tag for positioning ax1
        ax0.style.name = Some("mainaxis".into());
        // The second axis copies the exact size of the first axis, which is set from its measured size in `render_twin`.
        #[cfg(not(feature = "scale_only_axis"))]
        {
            ax1.style.scale_only_axis = true;
            ax1.style.width = Some(Dimension::Code("\\epyfw".into()));
            ax1.style.height = Some(Dimension::Code("\\epyfh".into()));
        }
        // Anchor ax1 to bottom right of ax0
        ax1.style.anchor = Some(Anchor::SouthWest);
        ax1.style.at = Some("(mainaxis.south west)".into());
        // Adjust ax1 ticks
        ax1.style.xlabel = None;
        ax1.style.xticks = TickCs::Empty;
        ax1.style.xtick_labels = Some(TickLabels::Empty);
        ax1.style.ytick_pos = Some(TickPos::Right);
        ax1.style.axis_x_line = Some(CellAlign::None);
        ax1.style.axis_y_line_star = Some(CellAlign::Right);
        // Adjust ax1 grid
        ax1.style.style_overrides.remove("y grid style");
        ax1.style.grid = Some(GridLines::None);
        ax1.style.y_major_grids = false;

        Self { ax0, ax1: Some(ax1) }
    }

    pub fn write<P>(&self, path: P) -> std::io::Result<()>
    where
        P: AsRef<std::path::Path>,
    {
        std::fs::write(path, self.render())
    }

    pub fn render(&self) -> String {
        #[cfg(not(feature = "scale_only_axis"))]
        if let Some(ax1) = &self.ax1 {
            return self.render_twin(ax1);
        }
        self.picture(&self.ax0, self.ax1.as_ref())
    }

    fn picture(&self, ax0: &Axis, ax1: Option<&Axis>) -> String {
        let mut res = String::new();
        res.push_str("\\begin{tikzpicture}");
        #[allow(unused_mut)]
        let mut opts: Vec<&str> = Vec::new();
        #[cfg(feature = "debug_rect")]
        opts.push("show background rectangle");
        #[cfg(not(feature = "scale_only_axis"))]
        if ax1.is_some() {
            // Replaced by the macro argument in `render_twin`
            opts.push("epy size={@@SIZE@@}");
        }
        if !opts.is_empty() {
            res.push_str(&format!("[{}]", opts.join(",")));
        }
        res.push('\n');
        #[cfg(feature = "scriptsize")]
        res.push_str("\\scriptsize\n");
        res.push_str(&ax0.render());
        res.push('\n');
        if let Some(ax1) = ax1 {
            // Copy the size of the main axis to the second axis
            #[cfg(not(feature = "scale_only_axis"))]
            res.push_str("\\pgfpointdiff{\\pgfpointanchor{mainaxis}{south west}}{\\pgfpointanchor{mainaxis}{north east}}%\n");
            #[cfg(not(feature = "scale_only_axis"))]
            res.push_str("\\pgfgetlastxy{\\epyfwtmp}{\\epyfhtmp}%\n");
            #[cfg(not(feature = "scale_only_axis"))]
            res.push_str("\\setlength{\\epyfw}{\\epyfwtmp}\\setlength{\\epyfh}{\\epyfhtmp}%\n");
            res.push_str(&ax1.render());
            res.push('\n');
        }
        res.push_str("\\end{tikzpicture}%");
        res
    }

    /// A twin plot has decorations (the right axis ticks and label) that are
    /// not part of the main axis. To make the picture as wide as a single-axis
    /// plot with the same `\epyfigurewidth`, two pictures are first typeset in
    /// boxes at full width: the main axis alone, and the twin plot. The
    /// difference in width is the space taken by the right axis, which is then
    /// subtracted from the width of the main axis in the final picture. As this
    /// is done by TeX at typesetting time, it takes the current font and tick
    /// formatting into account.
    #[cfg(not(feature = "scale_only_axis"))]
    fn render_twin(&self, ax1: &Axis) -> String {
        // `#` has to be doubled inside of a macro definition
        let twin = self.picture(&self.ax0, Some(ax1))
            .replace('#', "##")
            .replace("@@SIZE@@", "#1");
        let single = self.picture(&self.ax0, None).replace('#', "##");
        let mut res = String::new();
        res.push_str("\\ifdefined\\epytwinbox\\else\\newsavebox{\\epytwinbox}\\newsavebox{\\epyaxbox}\\newlength{\\epytwinw}\\newlength{\\epyovw}\\newlength{\\epyfw}\\newlength{\\epyfh}\\fi%\n");
        res.push_str("\\tikzset{epy size/.style={}}%\n\\def\\epyaxpic{%\n");
        res.push_str(&single);
        res.push_str("\n}%\n\\def\\epytwinpic#1{%\n");
        res.push_str(&twin);
        res.push_str("\n}%\n");
        res.push_str("\\setlength{\\epytwinw}{\\epyfigurewidth}%\n");
        // Externalization skips pictures that it is not currently exporting,
        // which would leave the boxes empty, so disable it for these passes.
        res.push_str("\\sbox{\\epyaxbox}{\\ifdefined\\tikzexternaldisable\\tikzexternaldisable\\fi\\epyaxpic}%\n");
        res.push_str("\\sbox{\\epytwinbox}{\\ifdefined\\tikzexternaldisable\\tikzexternaldisable\\fi\\epytwinpic{0pt}}%\n");
        res.push_str("\\setlength{\\epyovw}{\\wd\\epytwinbox}\\addtolength{\\epyovw}{-\\wd\\epyaxbox}%\n");
        res.push_str("\\setlength{\\epytwinw}{\\epyfigurewidth}\\addtolength{\\epytwinw}{-\\epyovw}%\n");
        // Passing the width as an argument puts it in the externalization hash
        res.push_str("\\expandafter\\epytwinpic\\expandafter{\\the\\epytwinw}%");
        res
    }
}

#[derive(Clone, Debug)]
pub struct Axis {
    pub style: Style,
    pub data: Vec<AxisElement>,
}

impl Axis {
    pub fn label<S, D>(mut self, at: Cs, label: S, anchor: Anchor, offset: D) -> Self
    where
        S: Into<String>,
        D: Into<Dimension>,
    {
        let offset: Dimension = offset.into();
        let (offset_x, offset_y) = match anchor {
            Anchor::North => (Dimension::Pt(0.0), -offset),
            Anchor::East => (-offset, Dimension::Pt(0.0)),
            Anchor::South => (Dimension::Pt(0.0), offset),
            Anchor::West => (offset, Dimension::Pt(0.0)),
            Anchor::NorthEast | Anchor::OuterNorthEast => (-offset.clone(), -offset),
            Anchor::NorthWest | Anchor::OuterNorthWest => (offset.clone(), -offset),
            Anchor::SouthEast | Anchor::OuterSouthEast => (-offset.clone(), offset),
            Anchor::SouthWest | Anchor::OuterSouthWest => (offset.clone(), offset),
        };

        let style = StyleBuilder::default()
            .anchor(anchor)
            .inner_xsep(Dimension::Em(0.0))
            .inner_ysep(Dimension::Em(0.1))
            .xshift(offset_x)
            .yshift(offset_y)
            .build()
            .unwrap();
        self.data.push(AxisElement::Node { style, at, label: label.into() });
        self
    }

    pub fn line(mut self, from: Cs, to: Cs, color: Option<&str>) -> Self {
        let style = StyleBuilder::default()
            .draw(color.unwrap_or("gray"))
            .dashed(true)
            .build()
            .unwrap();
        self.data.push(AxisElement::Draw { style, from, to });
        self
    }

    pub fn area(mut self, bottom_left: Cs, top_right: Cs, color: Option<&str>) -> Self {
        let style = StyleBuilder::default()
            .draw(color.unwrap_or("gray"))
            .draw_opacity(0.5)
            .style_overrides(ordermap! {
                "postaction".into() => {
                    StyleBuilder::default()
                        .pattern("north east lines")
                        .pattern_color(color.unwrap_or("gray"))
                        .fill_opacity(0.5)
                        .build()
                        .unwrap()
                }
            })
            .build()
            .unwrap();
        self.data.push(AxisElement::Fill { style, bottom_left, top_right });
        self
    }

    pub fn render(&self) -> String {
        let mut res = String::new();
        res.push_str("\\begin{axis}");

        let mut options = self.style.render();
        if self.data.iter().any(|e| matches!(e, AxisElement::Node { .. })) {
            options.push("set layers".into());
        }
        if !options.is_empty() {
            res.push('[');
            res.push_str(&options.into_iter()
                .map(|s| format!("\n  {},", s))
                .collect::<String>());
            res.push('\n');
            res.push(']');
        }
        res.push('\n');

        for element in &self.data {
            res.push_str(&element.render());
            res.push('\n');
        }

        res.push_str("\\end{axis}%");
        res
    }
}

#[derive(Clone, Debug)]
pub enum AxisElement {
    Node {
        style: Style,
        at: Cs,
        label: String,
    },
    Draw {
        style: Style,
        from: Cs,
        to: Cs,
    },
    Fill {
        style: Style,
        bottom_left: Cs,
        top_right: Cs,
    },
    AddPlot {
        style: Style,
        coordinates: Vec<Cs>,
        closed_cycle: bool,
    },
    LegendEntry(String),
    LegendImage(Style),
}

impl AxisElement {
    pub fn render(&self) -> String {
        use AxisElement::*;
        match self {
            Node { style, at, label } => {
                let style = style.render();
                let draw = if style.is_empty() {
                    format!("\\draw {} node {{{}}};", at.render(), label)
                } else {
                    format!("\\draw {} node[{}] {{{}}};", at.render(), style.join(","), label)
                };
                format!("\\begin{{pgfonlayer}}{{axis foreground}}{draw}\\end{{pgfonlayer}}")
            }
            Draw { style, from, to } => {
                let style = style.render();
                if !style.is_empty() {
                    format!("\\draw[{}] {} -- {};", style.join(","), from.render(), to.render())
                } else {
                    format!("\\draw {} -- {};", from.render(), to.render())
                }
            }
            Fill { style, bottom_left, top_right } => {
                let style = style.render();
                if !style.is_empty() {
                    format!("\\draw[{}] {} rectangle {};", style.join(","), bottom_left.render(), top_right.render())
                } else {
                    format!("\\draw {} rectangle {};", bottom_left.render(), top_right.render())
                }
            }
            AddPlot { style, coordinates, closed_cycle } => {
                let mut res = String::new();
                res.push_str("\\addplot");
                let style = style.render();
                if !style.is_empty() {
                    res.push('[');
                    res.push_str(&style.join(","));
                    res.push(']');
                }
                res.push_str(" coordinates {");
                for c in coordinates {
                    res.push_str("\n  ");
                    res.push_str(&c.render());
                }
                res.push('\n');
                res.push('}');
                if *closed_cycle {
                    res.push_str(" \\closedcycle");
                }
                res.push(';');
                res
            }
            LegendEntry(label) => format!("\\addlegendentry{{{}}}", label),
            LegendImage(style) => format!("\\addlegendimage{{{}}}", style.render().join(",")),
        }
    }
}

#[derive(Builder, Clone, Debug, Default)]
#[builder(default, setter(into, strip_option))]
pub struct Style {
    pub name: Option<String>,

    pub title: Option<String>,

    pub width: Option<Dimension>,
    pub height: Option<Dimension>,

    pub scale_only_axis: bool,

    pub anchor: Option<Anchor>,
    pub at: Option<String>,

    pub ybar: bool,
    pub bar_width: Option<f64>,

    pub xmin: Option<f64>,
    pub xmax: Option<f64>,
    pub ymin: Option<f64>,
    pub ymax: Option<f64>,

    pub xlabel: Option<String>,
    pub ylabel: Option<String>,

    pub xmode: Scaling,
    pub ymode: Scaling,
    pub x_rev: bool,
    pub y_rev: bool,

    /// Allows to factor out common exponents in tick labels for linear axes.
    ///
    /// Actually has more values than true/false, but I omit those for now:
    /// `true | false | base 10:〈e〉 | real:〈num〉 | manual:{〈label〉}{〈code〉}`
    ///
    /// Default: true
    pub scaled_ticks: Option<bool>,

    /// These options assign a list of Positions where ticks shall be placed.
    /// The argument is either the empty string (which is the initial value),
    /// the command \empty, data or a list of coordinates. The initial
    /// configuration of an empty string means to generate these positions
    /// automatically. The choice \empty will result in no tick at all.
    /// The special value data will produce tick marks at every coordinate of
    /// the first plot. Otherwise, tick marks will be placed at every
    /// coordinate in {〈coordinate list〉}.
    #[builder(default = TickCs::Auto)]
    pub xticks: TickCs,
    #[builder(default = TickCs::Auto)]
    pub yticks: TickCs,

    /// Adds additional tick positions and tick labels to the x or y axis.
    /// ‘Additional’ tick positions do not affect the normal tick placement
    /// algorithms, they are drawn after the normal ticks. This has two
    /// benefits: first, you can add single, important tick positions without
    /// disabling the default tick label generation and second, you can draw
    /// tick labels ‘on top’ of others, possibly using different style flags.
    pub extra_xticks: Option<Vec<Cs>>,
    pub extra_yticks: Option<Vec<Cs>>,

    /// Assigns a list of tick labels to each tick position.
    /// Tick positions are assigned using the xtick and ytick-options.
    pub xtick_labels: Option<TickLabels>,
    pub ytick_labels: Option<TickLabels>,
    /// As xticklabels provides explicit tick labels for each xtick,
    /// the key extra x tick labels provides explicit tick labels
    /// for every element in extra x ticks.
    pub extra_xtick_labels: Option<TickLabels>,
    pub extra_ytick_labels: Option<TickLabels>,

    /// Allows to choose where to place the small tick lines. In the default
    /// configuration, this does also affect tick labels.
    pub xtick_pos: Option<TickPos>,
    pub ytick_pos: Option<TickPos>,

    /// Allows to change the location of the ticks relative to the axis lines.
    pub tick_align: Option<TickAlign>,
    pub xtick_align: Option<TickAlign>,
    pub ytick_align: Option<TickAlign>,

    /// The distance between generated tick positions.
    pub xtick_distance: Option<f64>,
    pub ytick_distance: Option<f64>,

    pub x_major_ticks: Option<bool>,
    pub y_major_ticks: Option<bool>,
    pub x_minor_ticks: Option<bool>,
    pub y_minor_ticks: Option<bool>,
    pub ticks: Option<GridLines>,

    /// Enables/disables different grid lines. Major grid lines are placed at
    /// the normal tick positions (see [`x_major_ticks`]) while minor grid
    /// lines are placed at minor ticks (see [`x_minor_ticks`]`).
    pub x_major_grids: bool,
    pub y_major_grids: bool,
    pub x_minor_grids: bool,
    pub y_minor_grids: bool,
    pub grid: Option<GridLines>,

    pub legend_pos: Option<Anchor>,
    pub legend_cell_align: Option<CellAlign>,
    pub area_legend: bool,

    pub trim_axis_left: bool,
    pub trim_axis_right: bool,
    /// The starred versions ...line* only affect the axis lines, without correcting the positions of axis labels,
    /// tick lines or other keys which are (possibly) affected by a changed axis line. The non-starred versions
    /// are actually styles which set the starred key and some other keys which also affect the figure layout
    pub axis_x_line_star: Option<CellAlign>,
    pub axis_x_line: Option<CellAlign>,
    pub axis_y_line_star: Option<CellAlign>,
    pub axis_y_line: Option<CellAlign>,

    // Styling

    pub color: Option<String>,
    pub draw: Option<String>,
    pub fill: Option<String>,

    pub opacity: Option<f64>,
    pub draw_opacity: Option<f64>,
    pub fill_opacity: Option<f64>,
    pub text_opacity: Option<f64>,

    pub line_width: Option<Dimension>,
    // These options have more complicated variants for patterns, which we omit for now
    pub dashed: bool,
    pub pattern: Option<String>,
    pub pattern_color: Option<String>,

    pub solid: bool,
    pub mark: Option<String>,
    pub mark_size: Option<Dimension>,
    pub mark_options: Option<Box<Style>>,

    pub major_tick_length: Option<Dimension>,
    pub minor_tick_length: Option<Dimension>,

    pub inner_sep: Option<Dimension>,
    pub inner_xsep: Option<Dimension>,
    pub inner_ysep: Option<Dimension>,
    pub outer_sep: Option<Dimension>,
    pub outer_xsep: Option<Dimension>,
    pub outer_ysep: Option<Dimension>,
    pub row_sep: Option<Dimension>,
    pub column_sep: Option<Dimension>,

    pub xshift: Option<Dimension>,
    pub yshift: Option<Dimension>,

    pub number_format: Option<NumberFormat>,

    pub style_overrides: OrderMap<String, Style>,

    pub code_overrides: OrderMap<String, String>,

    pub forget_plot: bool,
}

impl Style {
    pub fn filter_xticks<F>(&mut self, filter: F)
    where
        F: Fn(usize) -> bool,
    {
        if let TickCs::Coordinates(ticks) = &mut self.xticks {
            *ticks = ticks.drain(..).enumerate().filter_map(|(i, x)|
                filter(i).then_some(x)
            ).collect();
        }
        if let Some(TickLabels::Labels(labels)) = &mut self.xtick_labels {
            *labels = labels.drain(..).enumerate().filter_map(|(i, x)|
                filter(i).then_some(x)
            ).collect();
        }
    }

    pub fn filter_yticks<F>(&mut self, filter: F)
    where
        F: Fn(usize) -> bool,
    {
        if let TickCs::Coordinates(ticks) = &mut self.yticks {
            *ticks = ticks.drain(..).enumerate().filter_map(|(i, x)|
                filter(i).then_some(x)
            ).collect();
        }
        if let Some(TickLabels::Labels(labels)) = &mut self.ytick_labels {
            *labels = labels.drain(..).enumerate().filter_map(|(i, x)|
                filter(i).then_some(x)
            ).collect();
        }
    }

    pub fn format_xticks<F>(&mut self, f: F)
    where
        F: Fn(&str) -> String,
    {
        self.xtick_labels.as_mut().map(|l| l.format(f));
    }

    pub fn format_yticks<F>(&mut self, f: F)
    where
        F: Fn(&str) -> String,
    {
        self.ytick_labels.as_mut().map(|l| l.format(f));
    }

    pub fn render(&self) -> Vec<String> {
        let mut options = Vec::new();

        if let Some(name) = &self.name {
            options.push(format!("name={}", name));
        }

        if let Some(title) = &self.title {
            options.push(format!("title={{{}}}", title));
        }

        if let Some(width) = &self.width {
            options.push(format!("width={}", width.render()));
        }
        if let Some(height) = &self.height {
            options.push(format!("height={}", height.render()));
        }

        if self.scale_only_axis {
            options.push("scale only axis".into());
        }

        if let Some(anchor) = &self.anchor {
            options.push(format!("anchor={}", anchor.render()));
        }
        if let Some(at) = &self.at {
            options.push(format!("at={{{}}}", at));
        }

        if self.ybar {
            options.push("ybar".into());
        }
        if let Some(bar_width) = self.bar_width {
            options.push(format!("bar width={}", bar_width));

        }

        if let Some(xmin) = self.xmin {
            options.push(format!("xmin={}", xmin));
        }
        if let Some(xmax) = self.xmax {
            options.push(format!("xmax={}", xmax));
        }
        if let Some(ymin) = self.ymin {
            options.push(format!("ymin={}", ymin));
        }
        if let Some(ymax) = self.ymax {
            options.push(format!("ymax={}", ymax));
        }

        if let Some(xlabel) = &self.xlabel {
            options.push(format!("xlabel={{{}}}", xlabel));
        }
        if let Some(ylabel) = &self.ylabel {
            options.push(format!("ylabel={{{}}}", ylabel));
        }

        if self.xmode != Scaling::default() {
            options.push(format!("xmode={}", self.xmode.render()));
        }
        if self.ymode != Scaling::default() {
            options.push(format!("ymode={}", self.ymode.render()));
        }
        if self.x_rev {
            options.push("x dir=reverse".into());
        }
        if self.y_rev {
            options.push("y dir=reverse".into());
        }

        if let Some(false) = self.scaled_ticks {
            options.push("scaled ticks=false".into());
        }

        if !matches!(self.xticks, TickCs::Auto) {
            options.push(format!("xtick={}", self.xticks.render()));
        }
        if !matches!(self.yticks, TickCs::Auto) {
            options.push(format!("ytick={}", self.yticks.render()));
        }

        if let Some(c) = &self.extra_xticks {
            options.push(format!("extra x ticks={{{}}}", c.iter()
                .map(Cs::render)
                .collect::<Vec<_>>()
                .join(",")));
        }
        if let Some(c) = &self.extra_yticks {
            options.push(format!("extra y ticks={{{}}}", c.iter()
                .map(Cs::render)
                .collect::<Vec<_>>()
                .join(",")));
        }

        if let Some(l) = &self.xtick_labels {
            options.push(format!("xticklabels={}", l.render()));
        }
        if let Some(l) = &self.ytick_labels {
            options.push(format!("yticklabels={}", l.render()));
        }
        if let Some(l) = &self.extra_xtick_labels {
            options.push(format!("extra x tick labels={}", l.render()));
        }
        if let Some(l) = &self.extra_ytick_labels {
            options.push(format!("extra y tick labels={}", l.render()));
        }

        if self.xtick_pos == self.ytick_pos {
            // If both are none, we don't need to do anything
            if let Some(p) = &self.xtick_pos {
                options.push(format!("tick pos={}", p.render()));
            }
        } else {
            if let Some(p) = &self.xtick_pos {
                options.push(format!("xtick pos={}", p.render()));
            }
            if let Some(p) = &self.ytick_pos {
                options.push(format!("ytick pos={}", p.render()));
            }
        }

        if let Some(a) = &self.tick_align {
            options.push(format!("tick align={}", a.render()));
        }
        if let Some(a) = &self.xtick_align {
            options.push(format!("xtick align={}", a.render()));
        }
        if let Some(a) = &self.ytick_align {
            options.push(format!("ytick align={}", a.render()));
        }

        if let Some(d) = self.xtick_distance {
            options.push(format!("xtick distance={}", d));
        }
        if let Some(d) = self.ytick_distance {
            options.push(format!("ytick distance={}", d));
        }

        if let Some(x) = self.x_major_ticks {
            options.push(format!("xmajorticks={}", if x { "true" } else { "false" }));
        }
        if let Some(x) = self.y_major_ticks {
            options.push(format!("ymajorticks={}", if x { "true" } else { "false" }));
        }
        if let Some(x) = self.x_minor_ticks {
            options.push(format!("xminorticks={}", if x { "true" } else { "false" }));
        }
        if let Some(x) = self.y_minor_ticks {
            options.push(format!("yminorticks={}", if x { "true" } else { "false" }));
        }
        if let Some(t) = self.ticks {
            options.push(format!("ticks={}", t.render()));
        }

        if self.x_major_grids {
            options.push("xmajorgrids".into());
        }
        if self.y_major_grids {
            options.push("ymajorgrids".into());
        }
        if self.x_minor_grids {
            options.push("xminorgrids".into());
        }
        if self.y_minor_grids {
            options.push("yminorgrids".into());
        }
        if let Some(g) = self.grid {
            options.push(format!("grid={}", g.render()));
        }

        if let Some(p) = self.legend_pos {
            options.push(format!("legend pos={}", p.render()));
        }
        if let Some(a) = self.legend_cell_align {
            options.push(format!("legend cell align={}", a.render()));
        }
        if self.area_legend {
            options.push("area legend".into());
        }

        if self.trim_axis_left {
            options.push("trim axis left".into());
        }
        if self.trim_axis_right {
            options.push("trim axis right".into());
        }
        if let Some(a) = self.axis_x_line_star {
            options.push(format!("axis x line*={}", a.render()));
        }
        if let Some(a) = self.axis_x_line {
            options.push(format!("axis x line={}", a.render()));
        }
        if let Some(a) = self.axis_y_line_star {
            options.push(format!("axis y line*={}", a.render()));
        }
        if let Some(a) = self.axis_y_line {
            options.push(format!("axis y line={}", a.render()));
        }

        // Style

        if let Some(c) = &self.color {
            options.push(format!("color={}", c));
        }
        if let Some(c) = &self.draw {
            options.push(format!("draw={}", c));
        }
        if let Some(c) = &self.fill {
            options.push(format!("fill={}", c));
        }

        if let Some(o) = self.opacity {
            options.push(format!("opacity={}", o));
        }
        if let Some(o) = self.draw_opacity {
            options.push(format!("draw opacity={}", o));
        }
        if let Some(o) = self.fill_opacity {
            options.push(format!("fill opacity={}", o));
        }
        if let Some(o) = self.text_opacity {
            options.push(format!("text opacity={}", o));
        }

        if let Some(l) = &self.line_width {
            options.push(format!("line width={}", l.render()));
        }
        if self.dashed {
            options.push("dashed".into());
        }
        if let Some(p) = &self.pattern {
            options.push(format!("pattern={}", p));
        }
        if let Some(c) = &self.pattern_color {
            options.push(format!("pattern color={}", c));
        }

        if self.solid {
            options.push("solid".into());
        }
        if let Some(m) = &self.mark {
            options.push(format!("mark={}", m));
        }
        if let Some(s) = &self.mark_size {
            options.push(format!("mark size={}", s.render()));
        }
        if let Some(s) = &self.mark_options {
            options.push(format!("mark options={{{}}}", s.render().join(",")));
        }

        if let Some(s) = &self.major_tick_length {
            options.push(format!("major tick length={}", s.render()));
        }
        if let Some(s) = &self.minor_tick_length {
            options.push(format!("minor tick length={}", s.render()));
        }

        if let Some(s) = &self.inner_sep {
            options.push(format!("inner sep={}", s.render()));
        }
        if let Some(s) = &self.inner_xsep {
            options.push(format!("inner xsep={}", s.render()));
        }
        if let Some(s) = &self.inner_ysep {
            options.push(format!("inner ysep={}", s.render()));
        }
        if let Some(s) = &self.outer_sep {
            options.push(format!("outer sep={}", s.render()));
        }
        if let Some(s) = &self.outer_xsep {
            options.push(format!("outer xsep={}", s.render()));
        }
        if let Some(s) = &self.outer_ysep {
            options.push(format!("outer ysep={}", s.render()));
        }
        if let Some(s) = &self.row_sep {
            options.push(format!("row sep={}", s.render()));
        }
        if let Some(s) = &self.column_sep {
            options.push(format!("column sep={}", s.render()));
        }

        if let Some(s) = &self.xshift {
            options.push(format!("xshift={}", s.render()));
        }
        if let Some(s) = &self.yshift {
            options.push(format!("yshift={}", s.render()));
        }

        if let Some(f) = &self.number_format {
            options.push(f.render());
        }

        for (key, style) in &self.style_overrides {
            options.push(format!("{}={{{}}}", key, style.render().join(",")));
        }

        for (key, element) in &self.code_overrides {
            options.push(format!("{}={{{}}}", key, element));
        }

        if self.forget_plot {
            options.push("forget plot".into());
        }

        options
    }
}

#[derive(Clone, Debug)]
pub enum TickLabels {
    Empty,
    Labels(Vec<String>),
}

impl TickLabels {
    pub fn format<F>(&mut self, f: F)
    where
        F: Fn(&str) -> String,
    {
        if let TickLabels::Labels(labels) = self {
            labels.iter_mut().for_each(|l| *l = f(l));
        }
    }

    pub fn render(&self) -> String {
        use TickLabels::*;
        match self {
            Empty => "\\empty".into(),
            Labels(l) => format!("{{{}}}", l.join(",")),
        }
    }
}

impl Into<TickLabels> for Vec<String> {
    fn into(self) -> TickLabels {
        TickLabels::Labels(self)
    }
}

#[derive(Clone, Debug, Default)]
pub enum TickCs {
    #[default]
    Auto,
    Data,
    Empty,
    Coordinates(Vec<f64>),
}

impl TickCs {
    pub fn render(&self) -> String {
        use TickCs::*;
        match self {
            Auto => "".into(),
            Data => "data".into(),
            Empty => "\\empty".into(),
            Coordinates(c) => {
                format!("{{{}}}", c.iter()
                    .map(f64::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
                )
            }
        }
    }
}

impl From<Vec<f64>> for TickCs {
    fn from(c: Vec<f64>) -> Self {
        TickCs::Coordinates(c)
    }
}

impl From<Vec<usize>> for TickCs {
    fn from(c: Vec<usize>) -> Self {
        TickCs::Coordinates(c.into_iter().map(|x| x as f64).collect())
    }
}

/// Coordinate system for specifying positions.
#[derive(Clone, Debug, PartialEq, PartialOrd)]
pub enum Cs {
    /// Plain Coordinates
    ///
    /// Absolute coordinates in the plotting area.
    Plain(f64, f64),
    /// Axis CS (Axis Coordinate System)
    ///
    /// Coordinates based on the axis limits.
    Axis(f64, f64),
    /// Rel Axis CS (Relative Axis Coordinate System)
    ///
    /// Relative coordinates where (0,0) corresponds to the lower left
    /// corner of the axis and (1,1) to the upper right corner.
    RelAxis(f64, f64),
    /// LaTeX code for computing coordinates.
    Code(String),
}

impl Cs {
    pub fn render(&self) -> String {
        use Cs::*;
        match self {
            Plain(x, y) => format!("({},{})", x, y),
            Axis(x, y) => format!("(axis cs:{},{})", x, y),
            RelAxis(x, y) => format!("(rel axis cs:{},{})", x, y),
            Code(c) => c.clone(),
        }
    }
}

impl std::ops::Add for Cs {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        match (self, rhs) {
            (Self::Plain(x1, y1), Self::Plain(x2, y2)) => Self::Plain(x1 + x2, y1 + y2),
            (Self::Axis(x1, y1), Self::Axis(x2, y2)) => Self::Axis(x1 + x2, y1 + y2),
            (Self::RelAxis(x1, y1), Self::RelAxis(x2, y2)) => Self::RelAxis(x1 + x2, y1 + y2),
            (Self::Code(s1), Self::Code(s2)) => Self::Code(format!("({s1})+({s2})")),
            _ => panic!("Cannot add two coordinates of a different coordinate space"),
        }
    }
}

impl std::ops::Add<(f64, f64)> for Cs {
    type Output = Self;

    fn add(self, (x2, y2): (f64, f64)) -> Self::Output {
        match self {
            Self::Plain(x1, y1) => Self::Plain(x1 + x2, y1 + y2),
            Self::Axis(x1, y1) => Self::Axis(x1 + x2, y1 + y2),
            Self::RelAxis(x1, y1) => Self::RelAxis(x1 + x2, y1 + y2),
            Self::Code(_) => unimplemented!(),
        }
    }
}

impl std::ops::Sub for Cs {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        match (self, rhs) {
            (Self::Plain(x1, y1), Self::Plain(x2, y2)) => Self::Plain(x1 - x2, y1 - y2),
            (Self::Axis(x1, y1), Self::Axis(x2, y2)) => Self::Axis(x1 - x2, y1 - y2),
            (Self::RelAxis(x1, y1), Self::RelAxis(x2, y2)) => Self::RelAxis(x1 - x2, y1 - y2),
            (Self::Code(s1), Self::Code(s2)) => Self::Code(format!("({s1})-({s2})")),
            _ => panic!("Cannot add two coordinates of a different coordinate space"),
        }
    }
}

impl std::ops::Sub<(f64, f64)> for Cs {
    type Output = Self;

    fn sub(self, (x2, y2): (f64, f64)) -> Self::Output {
        match self {
            Self::Plain(x1, y1) => Self::Plain(x1 - x2, y1 - y2),
            Self::Axis(x1, y1) => Self::Axis(x1 - x2, y1 - y2),
            Self::RelAxis(x1, y1) => Self::RelAxis(x1 - x2, y1 - y2),
            Self::Code(_) => unimplemented!(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Scaling {
    #[default]
    Normal,
    Linear,
    Log,
}

impl Scaling {
    pub fn render(&self) -> String {
        use Scaling::*;
        match self {
            Normal => "normal".into(),
            Linear => "linear".into(),
            Log => "log".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Anchor {
    North,
    East,
    South,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
    OuterNorthEast,
    OuterNorthWest,
    OuterSouthEast,
    OuterSouthWest,
}

impl Anchor {
    pub fn render(&self) -> String {
        use Anchor::*;
        match self {
            North => "north".into(),
            East => "east".into(),
            South => "south".into(),
            West => "west".into(),
            NorthEast => "north east".into(),
            NorthWest => "north west".into(),
            SouthEast => "south east".into(),
            SouthWest => "south west".into(),
            OuterNorthEast => "outer north east".into(),
            OuterNorthWest => "outer north west".into(),
            OuterSouthEast => "outer south east".into(),
            OuterSouthWest => "outer south west".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GridLines {
    Major,
    Minor,
    Both,
    None,
}

impl GridLines {
    pub fn render(&self) -> String {
        use GridLines::*;
        match self {
            Major => "major".into(),
            Minor => "minor".into(),
            Both => "both".into(),
            None => "none".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TickPos {
    Left,
    Right,
    Both,
}

impl TickPos {
    pub fn render(&self) -> String {
        use TickPos::*;
        match self {
            Left => "left".into(),
            Right => "right".into(),
            Both => "both".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TickAlign {
    Inside,
    Center,
    Outside,
}

impl TickAlign {
    pub fn render(&self) -> String {
        use TickAlign::*;
        match self {
            Inside => "inside".into(),
            Center => "center".into(),
            Outside => "outside".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CellAlign {
    Left,
    Right,
    Center,
    None,
}

impl CellAlign {
    pub fn render(&self) -> String {
        use CellAlign::*;
        match self {
            Left => "left".into(),
            Right => "right".into(),
            Center => "center".into(),
            None => "none".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberFormat {
    Fixed(bool),
    Sep(usize, char),
    Precision(usize),
    Relative(usize),
    Sci(bool),
    Frac,
}

impl NumberFormat {
    pub fn render(&self) -> String {
        use NumberFormat::*;
        match self {
            Fixed(zerofill) => {
                if *zerofill {
                    "/pgf/number format/fixed zerofill".into()
                } else {
                    "/pgf/number format/fixed".into()
                }
            }
            Sep(d, c) => format!("/pgf/number format/{} sep={}", d, c),
            Precision(d) => format!("/pgf/number format/precision={}", d),
            Relative(d) => format!("/pgf/number format/relative={}", d),
            Sci(subscript) => {
                if *subscript {
                    "/pgf/number format/sci subscript".into()
                } else {
                    "/pgf/number format/sci".into()
                }
            }
            Frac => "/pgf/number format/frac".into(),
        }
    }
}

/// https://nwalsh.com/tex/texhelp/Plain.html#dimensions
#[derive(Clone, Debug, PartialEq, PartialOrd)]
pub enum Dimension {
    /// Point
    Pt(f64),
    /// Pica (1 pc = 12 pt)
    Pc(f64),
    /// Inch (1 in = 72.27 pt)
    In(f64),
    /// Big point (72 bp = 1 inch)
    Bp(f64),
    /// Centimeter
    Cm(f64),
    /// Millimeter
    Mm(f64),
    /// Didor point
    Dd(f64),
    /// Cicero (12 dd)
    Cc(f64),
    /// Scaled point (2^16 sp = 1 pt)
    Sp(f64),
    /// Nominal x-height
    Ex(f64),
    /// Nominal m-width
    Em(f64),
    /// LaTeX code for computing dimension
    Code(String),
}

impl Dimension {
    pub fn render(&self) -> String {
        use Dimension::*;
        match self {
            Pt(v) => format!("{}pt", v),
            Pc(v) => format!("{}pc", v),
            In(v) => format!("{}in", v),
            Bp(v) => format!("{}bp", v),
            Cm(v) => format!("{}cm", v),
            Mm(v) => format!("{}mm", v),
            Dd(v) => format!("{}dd", v),
            Cc(v) => format!("{}cc", v),
            Sp(v) => format!("{}sp", v),
            Em(v) => format!("{}em", v),
            Ex(v) => format!("{}ex", v),
            Code(c) => c.clone(),
        }
    }
}

impl From<f64> for Dimension {
    fn from(value: f64) -> Self {
        Self::Pt(value)
    }
}

impl std::ops::Neg for Dimension {
    type Output = Self;

    fn neg(self) -> Self::Output {
        use Dimension::*;
        match self {
            Pt(v) => Pt(-v),
            Pc(v) => Pc(-v),
            In(v) => In(-v),
            Bp(v) => Bp(-v),
            Cm(v) => Cm(-v),
            Mm(v) => Mm(-v),
            Dd(v) => Dd(-v),
            Cc(v) => Cc(-v),
            Sp(v) => Sp(-v),
            Em(v) => Em(-v),
            Ex(v) => Ex(-v),
            Code(c) => {
                // If c matches `-(<string>)`, replace it with just the string
                if let Some(stripped) = c.strip_prefix("-(").and_then(|s| s.strip_suffix(")")) {
                    Code(stripped.to_string())
                } else {
                    Code(format!("-({})", c))
                }
            },
        }
    }
}
