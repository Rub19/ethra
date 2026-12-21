use crate::AppWindow;
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, RenderingState, Timer, TimerMode};
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Run {
    last: Option<Instant>,
    begin: Option<Instant>,
    stall: f64,
    frames: Vec<f64>,
}

fn millis(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

pub fn start(ui: &AppWindow) {
    let Ok(list) = std::env::var("KAIRO_BENCH") else { return };
    let routes: Vec<String> = list.split(';').map(String::from).collect();
    let run = Rc::new(RefCell::new(Run::default()));
    let r = run.clone();
    let _ = ui.window().set_rendering_notifier(move |s, _| {
        let mut r = r.borrow_mut();
        match s {
            RenderingState::BeforeRendering => r.begin = Some(Instant::now()),
            RenderingState::AfterRendering => {
                if let Some(b) = r.begin.take() {
                    r.frames.push(millis(b));
                }
            }
            _ => {}
        }
    });
    let timer = Rc::new(Timer::default());
    let keep = timer.clone();
    let weak = ui.as_weak();
    let mut tick = 0usize;
    timer.start(TimerMode::Repeated, Duration::from_millis(8), move || {
        let Some(ui) = weak.upgrade() else { return };
        let _keep = &keep;
        {
            let mut r = run.borrow_mut();
            if let Some(l) = r.last.replace(Instant::now()) {
                r.stall = r.stall.max(millis(l));
            }
        }
        const WARM: usize = 250;
        const OPEN: usize = 160;
        const ROLL: usize = 160;
        if tick < WARM {
            tick += 1;
            return;
        }
        let at = tick - WARM;
        let (i, step) = (at / (OPEN + ROLL), at % (OPEN + ROLL));
        if step == 0 || step == OPEN {
            let mut r = run.borrow_mut();
            if tick > WARM {
                r.frames.sort_by(f64::total_cmp);
                let n = r.frames.len();
                let pick = |q: f64| r.frames.get(((n.max(1) - 1) as f64 * q) as usize).copied().unwrap_or(0.0);
                let (name, kind) = if step == 0 { (&routes[i - 1], "defile") } else { (&routes[i], "ouvre ") };
                let _ = writeln!(std::io::stdout(), "{kind} {name:<22} images {n:>4}  mediane {:>6.1} ms  95% {:>6.1} ms  max {:>6.1} ms  blocage {:>6.0} ms", pick(0.5), pick(0.95), pick(1.0), r.stall);
            }
            *r = Run { last: Some(Instant::now()), ..Default::default() };
        }
        if i >= routes.len() {
            let _ = slint::quit_event_loop();
            return;
        }
        if step == 0 {
            crate::with_app(|a| crate::dispatch_pub(a, &routes[i]));
        }
        if step >= OPEN {
            let k = step - OPEN;
            let position = LogicalPosition::new(700.0, 420.0 + (k % 7) as f32 * 9.0);
            ui.window().dispatch_event(WindowEvent::PointerMoved { position });
            let delta_y = if (k / 80) % 2 == 0 { -60.0 } else { 60.0 };
            ui.window().dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y });
        }
        tick += 1;
    });
}
