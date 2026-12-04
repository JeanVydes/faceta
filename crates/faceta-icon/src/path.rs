//! Vector paths described in a small command vocabulary.

/// One path command in logical units.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Command {
    /// Start a subpath at a point.
    MoveTo {
        /// Horizontal position.
        x: f32,
        /// Vertical position.
        y: f32,
    },
    /// Straight line to a point.
    LineTo {
        /// Horizontal position.
        x: f32,
        /// Vertical position.
        y: f32,
    },
    /// Cubic curve to a point with two control points.
    CurveTo {
        /// First control point.
        x1: f32,
        /// First control point.
        y1: f32,
        /// Second control point.
        x2: f32,
        /// Second control point.
        y2: f32,
        /// End point.
        x: f32,
        /// End point.
        y: f32,
    },
    /// Close the current subpath.
    Close,
}

/// An axis-aligned rectangle in logical units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Rect {
    /// Creates a rectangle, rejecting nothing but normalizing negatives.
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width: width.max(0.0),
            height: height.max(0.0),
        }
    }

    /// Returns the four corners as a closed path.
    pub fn to_path(self) -> Path {
        PathBuilder::new()
            .move_to(self.x, self.y)
            .line_to(self.x + self.width, self.y)
            .line_to(self.x + self.width, self.y + self.height)
            .line_to(self.x, self.y + self.height)
            .close()
            .build()
    }
}

/// A list of path commands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    commands: Vec<Command>,
}

impl Path {
    /// Builds an open circular arc from `start` to `end` radians.
    ///
    /// Angles are measured clockwise from the positive x axis, matching a
    /// progress ring that starts at the top when `start` is `-PI/2`. The arc
    /// is approximated with cubic segments of at most a quarter turn each.
    pub fn arc(center: (f32, f32), radius: f32, start: f32, end: f32) -> Self {
        let (cx, cy) = center;
        let sweep = (end - start).clamp(-std::f32::consts::TAU, std::f32::consts::TAU);
        let segments = ((sweep.abs() / std::f32::consts::FRAC_PI_2).ceil() as usize).max(1);
        let step = sweep / segments as f32;
        // Control-point distance for a cubic approximation of an arc.
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        let point = |angle: f32| (cx + radius * angle.cos(), cy + radius * angle.sin());
        let (mut x, mut y) = point(start);
        let mut builder = PathBuilder::new().move_to(x, y);
        for segment in 0..segments {
            let a0 = start + step * segment as f32;
            let a1 = a0 + step;
            let (x0, y0) = point(a0);
            let (x1, y1) = point(a1);
            let c1 = (x0 - k * y0 + k * cy, y0 + k * x0 - k * cx);
            let c2 = (x1 + k * y1 - k * cy, y1 - k * x1 + k * cx);
            builder = builder.curve_to(c1.0, c1.1, c2.0, c2.1, x1, y1);
            x = x1;
            y = y1;
        }
        let _ = (x, y);
        builder.build()
    }

    /// Returns a copy whose coordinates are multiplied by `scale`.
    pub fn commands_scaled(&self, scale: f32) -> Self {
        let commands = self
            .commands
            .iter()
            .map(|command| match *command {
                Command::MoveTo { x, y } => Command::MoveTo {
                    x: x * scale,
                    y: y * scale,
                },
                Command::LineTo { x, y } => Command::LineTo {
                    x: x * scale,
                    y: y * scale,
                },
                Command::CurveTo {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => Command::CurveTo {
                    x1: x1 * scale,
                    y1: y1 * scale,
                    x2: x2 * scale,
                    y2: y2 * scale,
                    x: x * scale,
                    y: y * scale,
                },
                Command::Close => Command::Close,
            })
            .collect();
        Self { commands }
    }

    /// Returns the commands in order.
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Returns the bounding box of every point touched by the path.
    pub fn bounds(&self) -> Rect {
        let mut min = (f32::MAX, f32::MAX);
        let mut max = (f32::MIN, f32::MIN);
        let mut include = |x: f32, y: f32| {
            min = (min.0.min(x), min.1.min(y));
            max = (max.0.max(x), max.1.max(y));
        };
        for command in &self.commands {
            match *command {
                Command::MoveTo { x, y } | Command::LineTo { x, y } => include(x, y),
                Command::CurveTo {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => {
                    include(x1, y1);
                    include(x2, y2);
                    include(x, y);
                }
                Command::Close => {}
            }
        }
        if min.0 > max.0 {
            return Rect::new(0.0, 0.0, 0.0, 0.0);
        }
        Rect::new(min.0, min.1, max.0 - min.0, max.1 - min.1)
    }
}

/// Incrementally builds a [`Path`].
#[derive(Clone, Debug, Default)]
pub struct PathBuilder {
    commands: Vec<Command>,
}

impl PathBuilder {
    /// Creates an empty builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts a subpath.
    pub fn move_to(mut self, x: f32, y: f32) -> Self {
        self.commands.push(Command::MoveTo { x, y });
        self
    }

    /// Adds a straight segment.
    pub fn line_to(mut self, x: f32, y: f32) -> Self {
        self.commands.push(Command::LineTo { x, y });
        self
    }

    /// Adds a cubic segment.
    pub fn curve_to(mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) -> Self {
        self.commands.push(Command::CurveTo {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        });
        self
    }

    /// Closes the current subpath.
    pub fn close(mut self) -> Self {
        self.commands.push(Command::Close);
        self
    }

    /// Finishes the path.
    pub fn build(self) -> Path {
        Path {
            commands: self.commands,
        }
    }
}
