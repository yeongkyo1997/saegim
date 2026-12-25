use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::{AnimationFrameRequestHandle, request_animation_frame_with_handle, window};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    HtmlCanvasElement, ResizeObserver, WebGlContextAttributes, WebGlRenderingContext as Gl,
    WebGlUniformLocation,
};

use crate::browser;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub lean: f32,
    pub warm: f32,
    pub moon: bool,
}

fn is_day(hour: f64) -> bool {
    (6.5..18.5).contains(&hour)
}

pub fn light_at(hour: u32, minute: u32) -> Light {
    let hour = f64::from(hour) + f64::from(minute) / 60.0;
    let day = is_day(hour);
    let passed = if day {
        (hour - 6.5) / 12.0
    } else {
        ((hour + 24.0 - 18.5) % 24.0) / 12.0
    };
    Light {
        lean: (0.62 - passed) as f32,
        warm: ((passed - 0.5).abs() * 2.0).min(1.0).powi(2) as f32,
        moon: !day,
    }
}

pub fn label(hour: u32, minute: u32) -> String {
    let half = if hour < 12 { "오전" } else { "오후" };
    let twelve = match hour % 12 {
        0 => 12,
        h => h,
    };
    let kind = if light_at(hour, minute).moon {
        "달빛"
    } else {
        "햇빛"
    };
    format!("{half} {twelve}시 {minute}분의 {kind}")
}

const VERTEX: &str = "attribute vec2 a; void main(){ gl_Position = vec4(a, 0., 1.); }";
const FRAGMENT: &str = include_str!("light.frag");
const SWEEP_MS: f64 = 1600.0;

struct Uniforms {
    res: Option<WebGlUniformLocation>,
    lean: Option<WebGlUniformLocation>,
    warm: Option<WebGlUniformLocation>,
    moon: Option<WebGlUniformLocation>,
    shift: Option<WebGlUniformLocation>,
}

pub struct Painter {
    canvas: HtmlCanvasElement,
    gl: Gl,
    uniforms: Uniforms,
    shift: Cell<f32>,
    turn: Cell<f32>,
    frame: Cell<Option<AnimationFrameRequestHandle>>,
}

impl Painter {
    pub fn new(canvas: HtmlCanvasElement) -> Option<Rc<Self>> {
        let options = WebGlContextAttributes::new();
        options.set_alpha(false);
        options.set_antialias(false);
        options.set_preserve_drawing_buffer(true);
        let gl: Gl = canvas
            .get_context_with_context_options("webgl", &options)
            .ok()??
            .dyn_into()
            .ok()?;
        let uniforms = link(&gl)?;
        let painter = Rc::new(Self {
            canvas,
            gl,
            uniforms,
            shift: Cell::new(0.0),
            turn: Cell::new(1.0),
            frame: Cell::new(None),
        });
        painter.redraw_on_resize();
        painter.draw();
        Some(painter)
    }

    fn redraw_on_resize(self: &Rc<Self>) {
        let painter = Rc::clone(self);
        let redraw = Closure::<dyn FnMut()>::new(move || painter.draw());
        if let Ok(observer) = ResizeObserver::new(redraw.as_ref().unchecked_ref()) {
            observer.observe(&self.canvas);
            redraw.forget();
        }
    }

    pub fn draw(&self) {
        let ratio = window().device_pixel_ratio().min(1.5);
        let width = (f64::from(self.canvas.client_width()) * ratio).round() as u32;
        let height = (f64::from(self.canvas.client_height()) * ratio).round() as u32;
        if self.canvas.width() != width || self.canvas.height() != height {
            self.canvas.set_width(width);
            self.canvas.set_height(height);
        }
        self.paint(width, height);
    }

    /// Paints a square of the current light, hands it to `take`, then restores the wall.
    /// Browsers cap live WebGL contexts, so the card borrows this one.
    pub fn lend<T>(&self, side: u32, take: impl FnOnce(&HtmlCanvasElement) -> T) -> T {
        self.canvas.set_width(side);
        self.canvas.set_height(side);
        self.paint(side, side);
        let taken = take(&self.canvas);
        self.draw();
        taken
    }

    fn paint(&self, width: u32, height: u32) {
        let (hour, minute) = browser::local_time();
        let light = light_at(hour, minute);
        let (gl, at) = (&self.gl, &self.uniforms);
        gl.viewport(0, 0, width as i32, height as i32);
        gl.uniform2f(at.res.as_ref(), width as f32, height as f32);
        gl.uniform1f(at.lean.as_ref(), light.lean);
        gl.uniform1f(at.warm.as_ref(), light.warm);
        gl.uniform1f(at.moon.as_ref(), if light.moon { 1.0 } else { 0.0 });
        gl.uniform1f(at.shift.as_ref(), self.shift.get());
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
    }

    pub fn sweep(self: &Rc<Self>) {
        if let Some(frame) = self.frame.take() {
            frame.cancel();
        }
        let still = window()
            .match_media("(prefers-reduced-motion: reduce)")
            .ok()
            .flatten()
            .is_some_and(|query| query.matches());
        if still {
            self.draw();
            return;
        }
        let from = self.shift.get();
        let to = self.turn.get() * 0.5;
        self.turn.set(-self.turn.get());
        self.step(from, to, browser::elapsed_ms());
    }

    fn step(self: &Rc<Self>, from: f32, to: f32, start: f64) {
        let painter = Rc::clone(self);
        let frame = request_animation_frame_with_handle(move || {
            let x = ((browser::elapsed_ms() - start) / SWEEP_MS).clamp(0.0, 1.0);
            let eased = (1.0 - (1.0 - x).powi(4)) as f32;
            painter.shift.set(from + (to - from) * eased);
            painter.draw();
            if x < 1.0 {
                painter.step(from, to, start);
            }
        });
        self.frame.set(frame.ok());
    }
}

fn link(gl: &Gl) -> Option<Uniforms> {
    let program = gl.create_program()?;
    for (kind, source) in [(Gl::VERTEX_SHADER, VERTEX), (Gl::FRAGMENT_SHADER, FRAGMENT)] {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(&shader, source);
        gl.compile_shader(&shader);
        gl.attach_shader(&program, &shader);
    }
    gl.bind_attrib_location(&program, 0, "a");
    gl.link_program(&program);
    if gl
        .get_program_parameter(&program, Gl::LINK_STATUS)
        .as_bool()
        != Some(true)
    {
        return None;
    }
    gl.use_program(Some(&program));
    let corners = js_sys::Float32Array::from([-1.0, -1.0, 3.0, -1.0, -1.0, 3.0].as_slice());
    gl.bind_buffer(Gl::ARRAY_BUFFER, gl.create_buffer().as_ref());
    gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &corners, Gl::STATIC_DRAW);
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_with_i32(0, 2, Gl::FLOAT, false, 0, 0);
    let at = |name| gl.get_uniform_location(&program, name);
    Some(Uniforms {
        res: at("res"),
        lean: at("lean"),
        warm: at("warm"),
        moon: at("moon"),
        shift: at("shift"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn day_runs_from_half_past_six_to_half_past_six() {
        assert!(light_at(6, 29).moon);
        assert!(!light_at(6, 30).moon);
        assert!(!light_at(18, 29).moon);
        assert!(light_at(18, 30).moon);
    }

    #[test]
    fn light_leans_and_warms_across_the_day() {
        let dawn = light_at(6, 30);
        let noon = light_at(12, 30);
        assert!(close(dawn.lean, 0.62) && close(dawn.warm, 1.0));
        assert!(close(noon.lean, 0.12) && close(noon.warm, 0.0));
    }

    #[test]
    fn the_night_carries_over_midnight() {
        assert!(close(light_at(0, 30).lean, 0.12));
    }

    #[test]
    fn labels_the_hour_in_korean() {
        assert_eq!(label(0, 5), "오전 12시 5분의 달빛");
        assert_eq!(label(9, 0), "오전 9시 0분의 햇빛");
        assert_eq!(label(12, 30), "오후 12시 30분의 햇빛");
        assert_eq!(label(21, 48), "오후 9시 48분의 달빛");
    }
}
