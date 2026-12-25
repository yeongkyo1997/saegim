use std::rc::Rc;
use std::time::Duration;

use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::browser::{self, Shared};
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
    status: RwSignal<String>,
    notice_timer: StoredValue<Option<TimeoutHandle>>,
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

impl Page {
    fn new() -> Self {
        Self {
            wall: RwSignal::new(Wall::default()),
            saved: RwSignal::new(browser::load_saved()),
            status: RwSignal::new(String::new()),
            notice_timer: StoredValue::new(None),
            painter: StoredValue::new_local(None),
        }
    }

    /// A status line that stays until something replaces it.
    fn hold(self, text: impl Into<String>) {
        stop(self.notice_timer);
        self.status.set(text.into());
    }

    fn notify(self, text: &str) {
        self.status.set(text.into());
        restart(self.notice_timer, NOTICE_FOR, move || {
            self.status.set(String::new())
        });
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
        self.hold("");
        set_timeout(
            move || {
                let slow = self.wall.try_update(|wall| wall.mark_slow(ticket));
                if slow == Some(true) && self.wall.with_untracked(|wall| wall.quote().is_some()) {
                    self.hold(WAITING);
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
                self.hold("");
                self.move_light();
            } else if self.wall.with_untracked(|wall| wall.quote().is_some()) {
                self.hold(format!("{FAILED} {RETRY}"));
            } else {
                self.hold(RETRY);
            }
        });
    }

    fn pick(self, quote: Quote) {
        self.wall.update(|wall| wall.pick(quote));
        self.hold("");
        self.move_light();
    }

    fn change_saved<T>(self, change: impl FnOnce(&mut Saved) -> T) -> Option<T> {
        let result = self.saved.try_update(change);
        self.saved.with_untracked(browser::store_saved);
        result
    }
}

/// What the wall says, as text.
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
    let canvas = NodeRef::<html::Canvas>::new();
    let drawer = NodeRef::<html::Dialog>::new();
    let clock = || {
        let (hour, minute) = browser::local_time();
        light::label(hour, minute)
    };
    let hour = RwSignal::new(clock());

    // The first quote waits for the canvas so that its arrival can move the light.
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
        <WallView page />
        <Drawer page drawer />
    }
}

#[component]
fn WallView(page: Page) -> impl IntoView {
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
                                    page.notify(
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
                            disabled=empty
                            on:click=move |_| {
                                let Some(quote) = current() else { return };
                                let shared = browser::share(quote.share_text());
                                spawn_local(async move {
                                    match shared.await {
                                        Shared::Sheet => {}
                                        Shared::Copied => {
                                            page.notify("이 브라우저에는 공유 창이 없어 문장을 복사했습니다.")
                                        }
                                        Shared::Failed => {
                                            page.notify("공유하지 못했습니다. 문장을 직접 선택해 주세요.")
                                        }
                                    }
                                });
                            }
                        >
                            "공유"
                        </button>
                    </span>
                </div>
                <p class="status" role="status">{page.status}</p>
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
        // The button is still hidden until the next frame.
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
                // Only a click on the backdrop targets the dialog itself.
                if event.target() == event.current_target() {
                    close();
                }
            }
        >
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
        </dialog>
    }
}
