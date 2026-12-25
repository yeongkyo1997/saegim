//! Every touch of storage, network, clipboard, share sheet and clock.

use std::future::Future;
use std::time::Duration;

use js_sys::{Function, Object, Promise, Reflect};
use leptos::ev;
use leptos::prelude::{document, set_timeout_with_handle, window, window_event_listener};
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, HtmlDocument, HtmlTextAreaElement, RequestCache, RequestInit, Response,
};

use crate::quote::Quote;
use crate::saved::Saved;

const API: &str = "https://korean-advice-open-api.vercel.app/api/advice";
const TODAY_KEY: &str = "saegim.today";
const SAVED_KEY: &str = "saegim.saved";
const TIMEOUT: Duration = Duration::from_secs(8);

/// Hour and minute on the visitor's clock.
pub fn local_time() -> (u32, u32) {
    let now = js_sys::Date::new_0();
    (now.get_hours(), now.get_minutes())
}

fn day_key() -> String {
    let now = js_sys::Date::new_0();
    format!(
        "{}-{}-{}",
        now.get_full_year(),
        now.get_month() + 1,
        now.get_date()
    )
}

pub fn elapsed_ms() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

fn read(key: &str) -> Option<String> {
    window().local_storage().ok()??.get_item(key).ok()?
}

/// Where storage is blocked or full, the value lasts only as long as the page.
fn write(key: &str, value: &impl Serialize) {
    if let Ok(Some(storage)) = window().local_storage()
        && let Ok(json) = serde_json::to_string(value)
    {
        let _ = storage.set_item(key, &json);
    }
}

pub fn load_saved() -> Saved {
    read(SAVED_KEY).map_or_else(Saved::default, |json| Saved::parse(&json))
}

pub fn store_saved(saved: &Saved) {
    write(SAVED_KEY, saved);
}

/// Calls back when another tab changes the saved list.
pub fn on_saved_elsewhere(changed: impl Fn() + 'static) {
    let _ = window_event_listener(ev::storage, move |event| {
        if event.key().as_deref() == Some(SAVED_KEY) {
            changed();
        }
    });
}

/// A page left open past midnight reloads when it is looked at again.
pub fn reload_on_new_day() {
    let opened = day_key();
    let _ = window_event_listener(ev::visibilitychange, move |_| {
        if !document().hidden() && day_key() != opened {
            let _ = window().location().reload();
        }
    });
}

#[derive(Debug)]
pub struct Unavailable;

impl From<JsValue> for Unavailable {
    fn from(_: JsValue) -> Self {
        Self
    }
}

async fn request() -> Result<Quote, Unavailable> {
    let abort = AbortController::new()?;
    let init = RequestInit::new();
    init.set_cache(RequestCache::NoStore);
    init.set_signal(Some(&abort.signal()));
    let timer = set_timeout_with_handle(move || abort.abort(), TIMEOUT)?;
    let answer = async {
        let response: Response = JsFuture::from(window().fetch_with_str_and_init(API, &init))
            .await?
            .dyn_into()?;
        if !response.ok() {
            return Err(Unavailable);
        }
        let body = JsFuture::from(response.text()?).await?;
        let body = body.as_string().ok_or(Unavailable)?;
        serde_json::from_str(&body).map_err(|_| Unavailable)
    }
    .await;
    timer.clear();
    answer
}

/// Asks again, twice at most, while the answer repeats the quote already shown.
pub async fn random_quote(shown: Option<&Quote>) -> Result<Quote, Unavailable> {
    let mut quote = request().await?;
    for _ in 0..2 {
        if shown != Some(&quote) {
            break;
        }
        quote = request().await?;
    }
    Ok(quote)
}

#[derive(Deserialize, Serialize)]
struct Daily {
    day: String,
    quote: Quote,
}

fn kept_today() -> Option<Quote> {
    let daily: Daily = serde_json::from_str(&read(TODAY_KEY)?).ok()?;
    (daily.day == day_key()).then_some(daily.quote)
}

pub async fn todays_quote() -> Result<Quote, Unavailable> {
    if let Some(quote) = kept_today() {
        return Ok(quote);
    }
    let quote = request().await?;
    // Another request or tab may have stored today's quote while this one was in flight.
    if let Some(first) = kept_today() {
        return Ok(first);
    }
    let daily = Daily {
        day: day_key(),
        quote,
    };
    write(TODAY_KEY, &daily);
    Ok(daily.quote)
}

/// Calls `target.name(argument)` if the browser has it. Insecure pages and older
/// browsers lack `clipboard` and `share`, and the typed bindings would throw there.
fn promise_from(target: &JsValue, name: &str, argument: &JsValue) -> Option<Promise> {
    let method: Function = Reflect::get(target, &name.into()).ok()?.dyn_into().ok()?;
    method.call1(target, argument).ok()?.dyn_into().ok()
}

/// The browser call happens before the first await, inside the click that allowed it.
pub fn copy(text: String) -> impl Future<Output = bool> {
    let writing = Reflect::get(&window().navigator(), &"clipboard".into())
        .ok()
        .and_then(|clipboard| promise_from(&clipboard, "writeText", &text.as_str().into()));
    async move {
        if let Some(writing) = writing
            && JsFuture::from(writing).await.is_ok()
        {
            return true;
        }
        copy_by_selection(&text).unwrap_or(false)
    }
}

fn copy_by_selection(text: &str) -> Option<bool> {
    let document = document();
    let area: HtmlTextAreaElement = document.create_element("textarea").ok()?.dyn_into().ok()?;
    area.set_value(text);
    area.set_class_name("visually-hidden");
    document.body()?.append_child(&area).ok()?;
    area.select();
    let copied = document
        .unchecked_ref::<HtmlDocument>()
        .exec_command("copy");
    area.remove();
    copied.ok()
}

pub enum Shared {
    /// The share sheet took it, or the visitor closed the sheet.
    Sheet,
    Copied,
    Failed,
}

pub fn share(text: String) -> impl Future<Output = Shared> {
    let data = Object::new();
    let _ = Reflect::set(&data, &"text".into(), &text.as_str().into());
    let sheet = promise_from(&window().navigator(), "share", &data);
    async move {
        if let Some(sheet) = sheet {
            match JsFuture::from(sheet).await {
                Ok(_) => return Shared::Sheet,
                Err(error) if is_abort(&error) => return Shared::Sheet,
                Err(_) => {}
            }
        }
        if copy(text).await {
            Shared::Copied
        } else {
            Shared::Failed
        }
    }
}

fn is_abort(error: &JsValue) -> bool {
    Reflect::get(error, &"name".into())
        .ok()
        .and_then(|name| name.as_string())
        .as_deref()
        == Some("AbortError")
}
