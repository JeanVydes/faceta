//! Opens one window on the current display and closes it after a moment.
//!
//! Run it to verify the desktop host can acquire a surface and normalize input:
//!
//! ```sh
//! cargo run -p faceta-desktop --example window_probe
//! ```
//!
//! It prints the surface transitions it observed and exits on its own, so it
//! works in CI with a virtual display.

use std::{error::Error, time::Duration};

use faceta_desktop::{DesktopConfig, DesktopHandler, InputEvent, SurfaceLifecycle, run};

#[derive(Default)]
struct Probe {
    inputs: Vec<InputEvent>,
    surfaces: Vec<SurfaceLifecycle>,
}

impl DesktopHandler for Probe {
    fn input(&mut self, event: InputEvent) {
        self.inputs.push(event);
    }

    fn surface(&mut self, lifecycle: SurfaceLifecycle) {
        self.surfaces.push(lifecycle);
    }
}

struct Recorder {
    probe: Probe,
}

impl DesktopHandler for Recorder {
    fn input(&mut self, event: InputEvent) {
        self.probe.input(event);
    }

    fn surface(&mut self, lifecycle: SurfaceLifecycle) {
        self.probe.surface(lifecycle);
    }

    fn closing(&mut self) {
        println!("surfaces: {:?}", self.probe.surfaces);
        println!("inputs: {}", self.probe.inputs.len());
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let config = DesktopConfig {
        title: "Faceta window probe".to_owned(),
        size: (320, 200),
        close_after: Some(Duration::from_millis(600)),
    };
    run(
        config,
        Recorder {
            probe: Probe::default(),
        },
    )?;
    Ok(())
}
