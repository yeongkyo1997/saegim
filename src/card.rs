use leptos::prelude::document;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Blob, CanvasRenderingContext2d as Pen, HtmlCanvasElement};

use crate::browser;
use crate::light::{self, Painter};
use crate::quote::{LengthClass, Quote};

const SIDE: f64 = 1080.0;
const PAD: f64 = 84.0;
const MEASURE: f64 = SIDE - PAD * 2.0;
const TALLEST: f64 = 560.0;
const LEADING: f64 = 1.36;
const TRACKING: f64 = -0.035;
const SMALLEST: f64 = 36.0;
const BAR: f64 = 40.0;
const AUTHOR: f64 = 46.0;
const PROFILE: f64 = 40.0;
const FADE: f64 = 340.0;

#[derive(Debug, PartialEq)]
struct Setting {
    size: f64,
    lines: Vec<String>,
}

impl Setting {
    fn height(&self) -> f64 {
        self.lines.len() as f64 * self.size * LEADING
    }
}

/// `width` measures text in ems, so one measurement serves every size.
fn set_type(message: &str, width: impl Fn(&str) -> f64) -> Setting {
    let mut size = match LengthClass::of(message) {
        LengthClass::S => 124.0,
        LengthClass::M => 96.0,
        LengthClass::L => 80.0,
        LengthClass::Xl => 68.0,
    };
    loop {
        let setting = Setting {
            size,
            lines: balance(message, MEASURE / size, &width),
        };
        if setting.height() <= TALLEST || size <= SMALLEST {
            return setting;
        }
        size -= 4.0;
    }
}

/// The narrowest setting with as few lines as the full measure, so no line is left with one word.
fn balance(text: &str, measure: f64, width: &impl Fn(&str) -> f64) -> Vec<String> {
    let mut best = wrap(text, measure, width);
    let widest_word = text.split_whitespace().map(width).fold(0.0, f64::max);
    let (mut low, mut high) = (widest_word.min(measure), measure);
    for _ in 0..12 {
        let middle = f64::midpoint(low, high);
        let lines = wrap(text, middle, width);
        if lines.len() <= best.len() {
            best = lines;
            high = middle;
        } else {
            low = middle;
        }
    }
    best
}

/// Breaks between words, and inside a word only when it is wider than the measure.
fn wrap(text: &str, measure: f64, width: &impl Fn(&str) -> f64) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let joined = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if width(&joined) <= measure {
            line = joined;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        for c in word.chars() {
            line.push(c);
            if width(&line) > measure && line.chars().count() > 1 {
                line.pop();
                lines.push(std::mem::replace(&mut line, c.to_string()));
            }
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Draws the quote on the wall as a square PNG, in the light of this minute.
pub async fn picture(quote: &Quote, painter: Option<&Painter>) -> Option<Blob> {
    let (hour, minute) = browser::local_time();
    let hour = light::label(hour, minute);
    let family = browser::token("--font-display");
    for (weight, text) in [
        (300, &quote.message),
        (400, &quote.author_profile),
        (400, &hour),
        (500, &format!("새김{}", quote.author)),
    ] {
        browser::load_font(&format!("{weight} 100px {family}"), text).await;
    }
    let canvas = draw(quote, &hour, &family, painter).ok()?;
    browser::png(&canvas).await
}

fn draw(
    quote: &Quote,
    hour: &str,
    family: &str,
    painter: Option<&Painter>,
) -> Result<HtmlCanvasElement, JsValue> {
    let canvas: HtmlCanvasElement = document().create_element("canvas")?.dyn_into()?;
    canvas.set_width(SIDE as u32);
    canvas.set_height(SIDE as u32);
    let pen: Pen = canvas.get_context("2d")?.ok_or(JsValue::NULL)?.dyn_into()?;
    let ink = browser::token("--color-ink");
    let paper = browser::token("--color-paper");
    let font = |weight: u32, size: f64| pen.set_font(&format!("{weight} {size}px {family}"));

    pen.set_text_baseline("middle");
    font(300, 100.0);
    browser::track(&pen, TRACKING * 100.0);
    let setting = set_type(&quote.message, |text| {
        pen.measure_text(text)
            .map_or(0.0, |measured| measured.width() / 100.0)
    });
    let profile_height = if quote.author_profile.is_empty() {
        0.0
    } else {
        PROFILE * 1.5
    };
    let author_at = SIDE - PAD - profile_height - AUTHOR / 2.0;
    let top = author_at - AUTHOR / 2.0 - 48.0 - setting.height();

    pen.set_fill_style_str(&paper);
    pen.fill_rect(0.0, 0.0, SIDE, SIDE);
    if let Some(painter) = painter {
        painter.lend(SIDE as u32, |light| {
            pen.draw_image_with_html_canvas_element(light, 0.0, 0.0)
        })?;
        let fade = pen.create_linear_gradient(0.0, top - FADE, 0.0, top);
        fade.add_color_stop(0.0, &browser::token("--color-paper-clear"))?;
        fade.add_color_stop(1.0, &paper)?;
        pen.set_fill_style_canvas_gradient(&fade);
        pen.fill_rect(0.0, 0.0, SIDE, SIDE);
    }

    pen.set_fill_style_str(&ink);
    font(300, setting.size);
    browser::track(&pen, TRACKING * setting.size);
    for (row, line) in setting.lines.iter().enumerate() {
        let middle = top + setting.size * LEADING * (row as f64 + 0.5);
        pen.fill_text(line, PAD, middle)?;
    }

    browser::track(&pen, 0.0);
    font(500, BAR);
    pen.fill_text("새김", PAD, PAD)?;
    font(400, PROFILE);
    pen.set_fill_style_str(&browser::token("--color-muted"));
    pen.fill_text_with_max_width(
        &quote.author_profile,
        PAD,
        SIDE - PAD - PROFILE / 2.0,
        MEASURE,
    )?;
    let hour_width = pen.measure_text(hour)?.width();
    pen.fill_text(hour, SIDE - PAD - hour_width, author_at)?;
    pen.set_fill_style_str(&ink);
    font(500, AUTHOR);
    let author_width = MEASURE - hour_width - AUTHOR;
    pen.fill_text_with_max_width(&quote.author, PAD, author_at, author_width)?;
    Ok(canvas)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ems(text: &str) -> f64 {
        text.chars().count() as f64
    }

    #[test]
    fn breaks_only_between_words() {
        assert_eq!(wrap("가나 다라 마바", 5.0, &ems), ["가나 다라", "마바"]);
    }

    #[test]
    fn splits_a_word_wider_than_the_measure() {
        assert_eq!(wrap("가 나다라마바", 3.0, &ems), ["가", "나다라", "마바"]);
    }

    #[test]
    fn balancing_evens_the_lines_without_adding_one() {
        let text = "가나 다라 마바 사아";
        assert_eq!(wrap(text, 8.0, &ems), ["가나 다라 마바", "사아"]);
        assert_eq!(balance(text, 8.0, &ems), ["가나 다라", "마바 사아"]);
    }

    #[test]
    fn a_long_quote_shrinks_until_it_fits_and_keeps_every_word() {
        let message = "가나다라 ".repeat(50);
        let setting = set_type(&message, ems);
        assert!(setting.size < 68.0);
        assert!(setting.height() <= TALLEST);
        assert_eq!(setting.lines.join(" "), message.trim());
        let widest = setting.lines.iter().map(|l| ems(l)).fold(0.0, f64::max);
        assert!(widest * setting.size <= MEASURE);
    }

    #[test]
    fn a_short_quote_is_set_large_on_one_line() {
        let setting = set_type("해봤어?", ems);
        assert_eq!((setting.size, setting.lines.len()), (124.0, 1));
    }
}
