use std::future::Future;
use std::time::Duration;

use js_sys::{Array, Function, Object, Promise, Reflect};
use leptos::ev;
use leptos::prelude::{document, set_timeout_with_handle, window, window_event_listener};
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, Blob, CanvasRenderingContext2d, File, FilePropertyBag, HtmlAnchorElement,
    HtmlAudioElement, HtmlCanvasElement, HtmlDocument, HtmlTextAreaElement, RequestCache,
    RequestInit, Response, Url,
};

use crate::quote::Quote;
use crate::saved::Saved;

const API: &str = "https://korean-advice-open-api.vercel.app/api/advice";
const TODAY_KEY: &str = "saegim.today";
const SAVED_KEY: &str = "saegim.saved";
const TIMEOUT: Duration = Duration::from_secs(8);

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

pub fn on_saved_elsewhere(changed: impl Fn() + 'static) {
    let _ = window_event_listener(ev::storage, move |event| {
        if event.key().as_deref() == Some(SAVED_KEY) {
            changed();
        }
    });
}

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
    Ok(keep_first_of_day(quote))
}

fn keep_first_of_day(quote: Quote) -> Quote {
    if let Some(first) = kept_today() {
        return first;
    }
    let daily = Daily {
        day: day_key(),
        quote,
    };
    write(TODAY_KEY, &daily);
    daily.quote
}

/// Calls `target.name(argument)` if the browser has it. Insecure pages and older
/// browsers lack `clipboard` and `share`, and the typed bindings would throw there.
fn promise_from(target: &JsValue, name: &str, argument: &JsValue) -> Option<Promise> {
    method(target, name)?
        .call1(target, argument)
        .ok()?
        .dyn_into()
        .ok()
}

fn method(target: &JsValue, name: &str) -> Option<Function> {
    Reflect::get(target, &name.into()).ok()?.dyn_into().ok()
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

/// A finished card. Its object URL lives as long as the value.
pub struct Picture {
    file: File,
    url: String,
}

impl Picture {
    pub fn new(blob: &Blob, name: &str) -> Option<Self> {
        let options = FilePropertyBag::new();
        options.set_type("image/png");
        let file =
            File::new_with_blob_sequence_and_options(&Array::of1(blob), name, &options).ok()?;
        let url = Url::create_object_url_with_blob(&file).ok()?;
        Some(Self { file, url })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    fn share_data(&self) -> Object {
        let data = Object::new();
        let _ = Reflect::set(&data, &"files".into(), &Array::of1(&self.file));
        data
    }

    /// False only when sharing broke; closing the sheet is an answer, not a failure.
    pub fn share(&self) -> impl Future<Output = bool> + use<> {
        let sheet = promise_from(&window().navigator(), "share", &self.share_data());
        async move {
            let Some(sheet) = sheet else { return false };
            JsFuture::from(sheet)
                .await
                .map_or_else(|error| is_abort(&error), |_| true)
        }
    }

    pub fn copy(&self) -> impl Future<Output = bool> + use<> {
        let writing = self.write_to_clipboard();
        async move {
            match writing {
                Some(writing) => JsFuture::from(writing).await.is_ok(),
                None => false,
            }
        }
    }

    fn write_to_clipboard(&self) -> Option<Promise> {
        let by_type = Object::new();
        Reflect::set(&by_type, &"image/png".into(), &self.file).ok()?;
        let item = method(&window(), "ClipboardItem")?;
        let item = Reflect::construct(&item, &Array::of1(&by_type)).ok()?;
        let clipboard = Reflect::get(&window().navigator(), &"clipboard".into()).ok()?;
        promise_from(&clipboard, "write", &Array::of1(&item))
    }

    pub fn download(&self) {
        if let Ok(link) = document().create_element("a")
            && let Ok(link) = link.dyn_into::<HtmlAnchorElement>()
        {
            link.set_href(&self.url);
            link.set_download(&self.file.name());
            link.click();
        }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        let _ = Url::revoke_object_url(&self.url);
    }
}

/// Asked with an empty PNG, so the dialog knows its buttons before the card is made.
pub fn can_share_pictures() -> bool {
    let navigator = window().navigator();
    let probe = Blob::new()
        .ok()
        .and_then(|blob| Picture::new(&blob, "card.png"));
    probe
        .zip(method(&navigator, "canShare"))
        .and_then(|(probe, can)| can.call1(&navigator, &probe.share_data()).ok())
        .is_some_and(|answer| answer.is_truthy())
}

pub fn can_copy_pictures() -> bool {
    method(&window(), "ClipboardItem").is_some()
}

pub fn can_share_text() -> bool {
    method(&window().navigator(), "share").is_some()
}

/// False only when the music broke; turning it off while it loads is an answer, not a failure.
/// A broken element refuses every later attempt until it is loaded again.
pub fn play(audio: HtmlAudioElement) -> impl Future<Output = bool> {
    if audio.error().is_some() {
        audio.load();
    }
    let started = audio.play();
    async move {
        let played = match started {
            Ok(started) => JsFuture::from(started).await,
            Err(error) => Err(error),
        };
        let fine = played.map_or_else(|error| is_abort(&error), |_| true);
        if !fine {
            let _ = audio.pause();
        }
        fine
    }
}

/// The value of a custom property declared in `styles/tokens.css`.
pub fn token(name: &str) -> String {
    document()
        .document_element()
        .and_then(|root| window().get_computed_style(&root).ok()?)
        .and_then(|style| style.get_property_value(name).ok())
        .map(|value| value.trim().to_owned())
        .unwrap_or_default()
}

/// Canvas text does not wait for web fonts. A font that fails leaves the fallback face.
pub async fn load_font(font: &str, text: &str) {
    let _ = JsFuture::from(document().fonts().load_with_text(font, text)).await;
}

/// Older browsers ignore `letterSpacing` on a canvas and draw the text untracked.
pub fn track(pen: &CanvasRenderingContext2d, pixels: f64) {
    let _ = Reflect::set(pen, &"letterSpacing".into(), &format!("{pixels}px").into());
}

pub async fn png(canvas: &HtmlCanvasElement) -> Option<Blob> {
    let made = Promise::new(&mut |resolve, reject| {
        if let Err(error) = canvas.to_blob(&resolve) {
            let _ = reject.call1(&JsValue::NULL, &error);
        }
    });
    JsFuture::from(made).await.ok()?.dyn_into().ok()
}

fn is_abort(error: &JsValue) -> bool {
    Reflect::get(error, &"name".into())
        .ok()
        .and_then(|name| name.as_string())
        .as_deref()
        == Some("AbortError")
}
