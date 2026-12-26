use std::rc::Rc;
use std::time::Duration;

use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::browser::{self, Picture, Shared};
use crate::card;
use crate::light::{self, Painter};
use crate::quote::{LengthClass, Quote, display_text};
use crate::saved::{Removed, Saved};
use crate::wall::{Face, Source, Wall};

const WAITING: &str = "명언을 불러오는 중입니다.";
const FAILED: &str = "명언을 불러오지 못했습니다.";
const RETRY: &str = "인터넷 연결을 확인하고 다시 시도해 주세요.";

const SLOW_AFTER: Duration = Duration::from_millis(300);
const NOTICE_FOR: Duration = Duration::from_secs(4);
const UNDO_FOR: Duration = Duration::from_secs(8);
const CLOCK_EVERY: Duration = Duration::from_secs(30);

#[derive(Clone, Copy)]
struct Page {
    wall: RwSignal<Wall>,
    saved: RwSignal<Saved>,
    notice: Notice,
    painter: StoredValue<Option<Rc<Painter>>, LocalStorage>,
}

fn restart(
    timer: StoredValue<Option<TimeoutHandle>>,
    after: Duration,
    run: impl FnOnce() + 'static,
) {
    stop(timer);
    timer.set_value(set_timeout_with_handle(run, after).ok());
}

fn stop(timer: StoredValue<Option<TimeoutHandle>>) {
    if let Some(handle) = timer.get_value() {
        handle.clear();
    }
}

/// One status line. A held text stays until the next one, a notification clears itself.
#[derive(Clone, Copy)]
struct Notice {
    text: RwSignal<String>,
    timer: StoredValue<Option<TimeoutHandle>>,
}

impl Notice {
    fn new() -> Self {
        Self {
            text: RwSignal::new(String::new()),
            timer: StoredValue::new(None),
        }
    }

    fn hold(self, text: impl Into<String>) {
        stop(self.timer);
        self.text.set(text.into());
    }

    fn notify(self, text: &str) {
        self.text.set(text.into());
        restart(self.timer, NOTICE_FOR, move || self.text.set(String::new()));
    }
}

#[derive(Clone)]
enum Card {
    Making,
    Ready(Rc<Picture>),
    Failed,
}

/// The share dialog. The card is made when it opens, because a browser only allows
/// sharing and copying inside the click itself.
#[derive(Clone, Copy)]
struct Sharing {
    dialog: NodeRef<html::Dialog>,
    quote: RwSignal<Option<Quote>>,
    card: RwSignal<Card, LocalStorage>,
    turn: StoredValue<u32>,
    notice: Notice,
}

impl Sharing {
    fn new() -> Self {
        Self {
            dialog: NodeRef::new(),
            quote: RwSignal::new(None),
            card: RwSignal::new_local(Card::Making),
            turn: StoredValue::new(0),
            notice: Notice::new(),
        }
    }

    fn open(self, quote: Quote, painter: Option<Rc<Painter>>) {
        let Some(dialog) = self.dialog.get_untracked() else {
            return;
        };
        self.notice.hold("");
        self.quote.set(Some(quote));
        let _ = dialog.show_modal();
        self.make(painter);
    }

    fn make(self, painter: Option<Rc<Painter>>) {
        let Some(quote) = self.quote.get_untracked() else {
            return;
        };
        let turn = self.turn.get_value() + 1;
        self.turn.set_value(turn);
        self.card.set(Card::Making);
        spawn_local(async move {
            let name = format!("새김-{}.png", quote.author);
            let made = card::picture(&quote, painter.as_deref())
                .await
                .and_then(|blob| Picture::new(&blob, &name));
            if self.turn.get_value() == turn {
                self.card
                    .set(made.map_or(Card::Failed, |picture| Card::Ready(Rc::new(picture))));
            }
        });
    }

    fn close(self) {
        if let Some(dialog) = self.dialog.get_untracked() {
            dialog.close();
        }
    }

    fn picture(self) -> Option<Rc<Picture>> {
        self.card.with(|card| match card {
            Card::Ready(picture) => Some(Rc::clone(picture)),
            Card::Making | Card::Failed => None,
        })
    }
}

impl Page {
    fn new() -> Self {
        Self {
            wall: RwSignal::new(Wall::default()),
            saved: RwSignal::new(browser::load_saved()),
            notice: Notice::new(),
            painter: StoredValue::new_local(None),
        }
    }

    fn move_light(self) {
        self.painter.with_value(|painter| {
            if let Some(painter) = painter {
                painter.sweep();
            }
        });
    }

    fn load(self, source: Source) {
        let Some(ticket) = self.wall.try_update(Wall::ask).flatten() else {
            return;
        };
        self.notice.hold("");
        set_timeout(
            move || {
                let slow = self.wall.try_update(|wall| wall.mark_slow(ticket));
                if slow == Some(true) && self.wall.with_untracked(|wall| wall.quote().is_some()) {
                    self.notice.hold(WAITING);
                }
            },
            SLOW_AFTER,
        );
        let shown = self.wall.with_untracked(|wall| wall.quote().cloned());
        spawn_local(async move {
            let answer = match source {
                Source::Today => browser::todays_quote().await,
                Source::Random | Source::Saved => browser::random_quote(shown.as_ref()).await,
            };
            let arrived = answer.is_ok();
            let taken = self
                .wall
                .try_update(|wall| wall.settle(ticket, source, answer));
            if taken != Some(true) {
                return;
            }
            if arrived {
                self.notice.hold("");
                self.move_light();
            } else if self.wall.with_untracked(|wall| wall.quote().is_some()) {
                self.notice.hold(format!("{FAILED} {RETRY}"));
            } else {
                self.notice.hold(RETRY);
            }
        });
    }

    fn pick(self, quote: Quote) {
        self.wall.update(|wall| wall.pick(quote));
        self.notice.hold("");
        self.move_light();
    }

    fn change_saved<T>(self, change: impl FnOnce(&mut Saved) -> T) -> Option<T> {
        let result = self.saved.try_update(change);
        self.saved.with_untracked(browser::store_saved);
        result
    }
}

#[derive(Clone, PartialEq)]
struct Print {
    state: &'static str,
    message: String,
    author: String,
    profile: String,
    length: LengthClass,
}

impl From<Face<'_>> for Print {
    fn from(face: Face<'_>) -> Self {
        let notice = |state, message: &str| Print {
            state,
            message: message.into(),
            author: String::new(),
            profile: String::new(),
            length: LengthClass::of(message),
        };
        match face {
            Face::Blank => notice("loading", ""),
            Face::Waiting => notice("waiting", WAITING),
            Face::Failed => notice("error", FAILED),
            Face::Showing { quote, dimmed, .. } => Print {
                state: if dimmed { "busy" } else { "ready" },
                message: display_text(&quote.message),
                author: quote.author.clone(),
                profile: quote.author_profile.clone(),
                length: LengthClass::of(&quote.message),
            },
        }
    }
}

#[component]
pub fn App() -> impl IntoView {
    let page = Page::new();
    let sharing = Sharing::new();
    let canvas = NodeRef::<html::Canvas>::new();
    let drawer = NodeRef::<html::Dialog>::new();
    let clock = || {
        let (hour, minute) = browser::local_time();
        light::label(hour, minute)
    };
    let hour = RwSignal::new(clock());

    Effect::new(move |_| {
        if let Some(canvas) = canvas.get() {
            page.painter.set_value(Painter::new(canvas));
            page.load(Source::Today);
        }
    });
    set_interval(
        move || {
            hour.set(clock());
            page.painter.with_value(|painter| {
                if let Some(painter) = painter {
                    painter.draw();
                }
            });
        },
        CLOCK_EVERY,
    );
    browser::on_saved_elsewhere(move || page.saved.set(browser::load_saved()));
    browser::reload_on_new_day();

    view! {
        <canvas class="light" aria-hidden="true" node_ref=canvas></canvas>
        <header class="bar">
            <h1 class="mark">"새김"</h1>
            <p class="hour">{hour}</p>
            <button
                class="btn btn--clear"
                type="button"
                on:click=move |_| {
                    if let Some(drawer) = drawer.get() {
                        let _ = drawer.show_modal();
                    }
                }
            >
                "저장한 문장 "
                <span>{move || page.saved.with(|saved| saved.quotes().len())}</span>
            </button>
        </header>
        <WallView page sharing />
        <Drawer page drawer />
        <ShareSheet page sharing />
    }
}

#[component]
fn Music(page: Page) -> impl IntoView {
    let audio = NodeRef::<html::Audio>::new();
    let playing = RwSignal::new(false);
    let toggle = move |_| {
        let Some(audio) = audio.get_untracked() else {
            return;
        };
        if playing.get_untracked() {
            let _ = audio.pause();
            return;
        }
        let played = browser::play(audio);
        spawn_local(async move {
            if !played.await {
                page.notice
                    .notify("음악을 재생하지 못했습니다. 잠시 뒤 다시 눌러 주세요.");
            }
        });
    };

    view! {
        <button class="link" type="button" on:click=toggle>
            {move || if playing.get() { "음악 끄기" } else { "음악 켜기" }}
        </button>
        <audio
            src="window-light.mp3"
            preload="none"
            loop
            node_ref=audio
            on:play=move |_| playing.set(true)
            on:pause=move |_| playing.set(false)
        ></audio>
    }
}

#[component]
fn WallView(page: Page, sharing: Sharing) -> impl IntoView {
    let print = Memo::new(move |_| page.wall.with(|wall| Print::from(wall.face())));
    let empty = move || page.wall.with(|wall| wall.quote().is_none());
    let is_today = move || {
        page.wall.with(|wall| {
            matches!(
                wall.face(),
                Face::Showing {
                    source: Source::Today,
                    ..
                }
            )
        })
    };
    let is_saved = move || {
        page.wall.with(|wall| {
            wall.quote()
                .is_some_and(|quote| page.saved.with(|saved| saved.contains(quote)))
        })
    };
    let current = move || page.wall.with_untracked(|wall| wall.quote().cloned());

    view! {
        <main
            class="wall"
            data-state=move || print.with(|p| p.state)
            data-len=move || print.with(|p| p.length.as_str())
            aria-busy=move || page.wall.with(|wall| wall.is_loading().then_some("true"))
        >
            <figure>
                <blockquote class="quote">
                    <p aria-live="polite">{move || print.with(|p| p.message.clone())}</p>
                </blockquote>
                <figcaption>
                    <span class="author">{move || print.with(|p| p.author.clone())}</span>
                    " "
                    <span>{move || print.with(|p| p.profile.clone())}</span>
                </figcaption>
            </figure>
            <div class="foot">
                <div class="actions">
                    <button class="btn" type="button" on:click=move |_| page.load(Source::Random)>
                        "다른 문장 보기"
                    </button>
                    <button
                        class="btn btn--clear"
                        type="button"
                        aria-current=move || is_today().then_some("true")
                        on:click=move |_| page.load(Source::Today)
                    >
                        "오늘의 명언"
                    </button>
                    <span class="minor">
                        <button
                            class="link"
                            type="button"
                            disabled=empty
                            on:click=move |_| {
                                if let Some(quote) = current() {
                                    page.change_saved(|saved| saved.toggle(&quote));
                                }
                            }
                        >
                            {move || if is_saved() { "저장 취소" } else { "저장하기" }}
                        </button>
                        <button
                            class="link"
                            type="button"
                            disabled=empty
                            on:click=move |_| {
                                let Some(quote) = current() else { return };
                                let copied = browser::copy(quote.share_text());
                                spawn_local(async move {
                                    page.notice.notify(
                                        if copied.await {
                                            "문장과 이름을 복사했습니다."
                                        } else {
                                            "복사하지 못했습니다. 문장을 직접 선택해 주세요."
                                        },
                                    );
                                });
                            }
                        >
                            "복사"
                        </button>
                        <button
                            class="link"
                            type="button"
                            aria-haspopup="dialog"
                            disabled=empty
                            on:click=move |_| {
                                let Some(quote) = current() else { return };
                                sharing.open(quote, page.painter.get_value());
                            }
                        >
                            "공유"
                        </button>
                        <Music page />
                    </span>
                </div>
                <p class="status" role="status">{page.notice.text}</p>
            </div>
        </main>
    }
}

#[component]
fn Drawer(page: Page, drawer: NodeRef<html::Dialog>) -> impl IntoView {
    let removed = RwSignal::new(None::<Removed>);
    let undo_timer = StoredValue::new(None::<TimeoutHandle>);
    let undo = NodeRef::<html::Button>::new();
    let close = move || {
        if let Some(drawer) = drawer.get() {
            drawer.close();
        }
    };
    let remove = move |quote: &Quote| {
        let Some(gone) = page.change_saved(|saved| saved.remove(quote)).flatten() else {
            return;
        };
        removed.set(Some(gone));
        request_animation_frame(move || {
            if let Some(undo) = undo.get_untracked() {
                let _ = undo.focus();
            }
        });
        restart(undo_timer, UNDO_FOR, move || removed.set(None));
    };
    let row = move |quote: Quote| {
        let label = format!("{}의 문장 지우기", quote.author);
        let length = LengthClass::of(&quote.message).as_str();
        let picked = quote.clone();
        view! {
            <li data-len=length>
                <button
                    class="row"
                    type="button"
                    on:click=move |_| {
                        page.pick(picked.clone());
                        close();
                    }
                >
                    <span class="row-text">{quote.message.clone()}</span>
                    " "
                    <span class="row-name">{quote.author.clone()}</span>
                </button>
                <button class="link" type="button" aria-label=label on:click=move |_| remove(&quote)>
                    "지우기"
                </button>
            </li>
        }
    };
    let none = move || page.saved.with(|saved| saved.quotes().is_empty());

    view! {
        <dialog
            class="drawer"
            aria-labelledby="drawer-h"
            node_ref=drawer
            on:click=move |event| {
                if event.target() == event.current_target() {
                    close();
                }
            }
        >
            <div class="drawer-body">
                <div class="drawer-head">
                    <h2 id="drawer-h">"저장한 문장"</h2>
                    <button class="link" type="button" on:click=move |_| close()>
                        "닫기"
                    </button>
                </div>
                <p class="empty" hidden=move || !none()>
                    "아직 저장한 문장이 없습니다. 다시 읽고 싶은 문장에서 저장하기를 누르면 여기에 모입니다."
                </p>
                <ul class="rows" hidden=none>
                    {move || {
                        page.saved.with(|saved| saved.quotes().iter().cloned().map(row).collect_view())
                    }}
                </ul>
                <p class="undo">
                    <button
                        class="link"
                        type="button"
                        node_ref=undo
                        hidden=move || removed.with(Option::is_none)
                        on:click=move |_| {
                            if let Some(gone) = removed.try_update(Option::take).flatten() {
                                page.change_saved(|saved| saved.restore(gone));
                            }
                        }
                    >
                        "지운 문장 되돌리기"
                    </button>
                </p>
            </div>
        </dialog>
    }
}

#[component]
fn ShareSheet(page: Page, sharing: Sharing) -> impl IntoView {
    let notice = sharing.notice;
    let can_share = browser::can_share_pictures();
    let not_ready = move || sharing.picture().is_none();
    let making = move || sharing.card.with(|card| matches!(card, Card::Making));
    let alt = move || {
        sharing
            .quote
            .with(|quote| quote.as_ref().map(Quote::share_text))
            .unwrap_or_default()
    };
    let share_picture = move |_| {
        let Some(picture) = sharing.picture() else {
            return;
        };
        let shared = picture.share();
        spawn_local(async move {
            if !shared.await {
                notice.notify("이미지를 공유하지 못했습니다. 이미지 저장을 이용해 주세요.");
            }
        });
    };
    let copy_picture = move |_| {
        let Some(picture) = sharing.picture() else {
            return;
        };
        let copied = picture.copy();
        spawn_local(async move {
            notice.notify(if copied.await {
                "이미지를 복사했습니다."
            } else {
                "이미지를 복사하지 못했습니다. 이미지 저장을 이용해 주세요."
            });
        });
    };
    let share_text = move |_| {
        let Some(text) = sharing
            .quote
            .with_untracked(|quote| quote.as_ref().map(Quote::share_text))
        else {
            return;
        };
        let shared = browser::share(text);
        spawn_local(async move {
            match shared.await {
                Shared::Sheet => {}
                Shared::Copied => notice.notify("공유 창을 열지 못해 문장을 복사했습니다."),
                Shared::Failed => notice.notify("문장을 공유하지 못했습니다."),
            }
        });
    };

    view! {
        <dialog
            class="sheet"
            aria-labelledby="sheet-h"
            node_ref=sharing.dialog
            on:click=move |event| {
                if event.target() == event.current_target() {
                    sharing.close();
                }
            }
        >
            <div class="sheet-body">
                <div class="drawer-head">
                    <h2 id="sheet-h">"문장 공유"</h2>
                    <button class="link" type="button" on:click=move |_| sharing.close()>
                        "닫기"
                    </button>
                </div>
                <div class="card" aria-busy=move || making().then_some("true")>
                    {move || {
                        sharing
                            .card
                            .with(|card| match card {
                                Card::Making => {
                                    view! { <p class="card-wait">"이미지를 만드는 중입니다."</p> }
                                        .into_any()
                                }
                                Card::Failed => {
                                    view! {
                                        <div class="card-failed">
                                            <p>"이미지를 만들지 못했습니다."</p>
                                            <button
                                                class="btn btn--clear"
                                                type="button"
                                                on:click=move |_| sharing.make(page.painter.get_value())
                                            >
                                                "다시 만들기"
                                            </button>
                                        </div>
                                    }
                                        .into_any()
                                }
                                Card::Ready(picture) => {
                                    view! {
                                        <img
                                            src=picture.url().to_owned()
                                            alt=alt
                                            width="1080"
                                            height="1080"
                                        />
                                    }
                                        .into_any()
                                }
                            })
                    }}
                </div>
                <div class="sheet-actions">
                    <p class="status" role="status">{notice.text}</p>
                    <button class="btn" type="button" hidden=!can_share
                        disabled=not_ready on:click=share_picture>
                        "이미지 공유"
                    </button>
                    <button
                        class="btn"
                        class=("btn--clear", can_share)
                        type="button"
                        disabled=not_ready
                        on:click=move |_| {
                            if let Some(picture) = sharing.picture() {
                                picture.download();
                            }
                        }
                    >
                        "이미지 저장"
                    </button>
                    <div class="sheet-minor">
                        <button
                            class="link"
                            type="button"
                            hidden=!browser::can_copy_pictures()
                            disabled=not_ready
                            on:click=copy_picture
                        >
                            "이미지 복사"
                        </button>
                        <button
                            class="link"
                            type="button"
                            hidden=!browser::can_share_text()
                            on:click=share_text
                        >
                            "글로 공유"
                        </button>
                    </div>
                </div>
            </div>
        </dialog>
    }
}
