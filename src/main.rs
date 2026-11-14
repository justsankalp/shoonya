//! Shoonya: a silent 12–18 minute stopwatch. No sound, no vibration, nothing that interrupts.
use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use wasm_bindgen::{closure::Closure, JsCast};

mod platform;
use platform as pf;

const LOW: f64 = 12.0 * 60.0; // seconds
const HIGH: f64 = 18.0 * 60.0;
const HOLD_MS: u64 = 2000; // press-and-hold to end
const REVEAL_MS: f64 = 4000.0; // a tap shows the time this long

const K_RUN: &str = "shoonya.run";
const K_LOG: &str = "shoonya.log";

/// A session in progress. Saved so an accidental reload carries on timing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Run {
    start: f64, // ms since epoch
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Sit {
    start: f64,
    secs: u32,
}

fn mmss(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

fn when(ms: f64) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let d = js_sys::Date::new(&ms.into());
    let today = js_sys::Date::new_0();
    let (h, m) = (d.get_hours(), d.get_minutes());
    let clock = format!("{}:{:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, m, if h < 12 { "am" } else { "pm" });
    if d.to_date_string() == today.to_date_string() {
        format!("Today, {clock}")
    } else {
        format!("{} {}, {clock}", d.get_date(), M[d.get_month() as usize])
    }
}

fn verdict(secs: f64) -> &'static str {
    if secs < LOW {
        "A little under 12 minutes"
    } else if secs <= HIGH {
        "Within 12 – 18 minutes"
    } else {
        "A little over 18 minutes"
    }
}

/* ---------- the ring ---------- */

const R: f64 = 130.0;
fn circ() -> f64 {
    std::f64::consts::TAU * R
}

/// The dial: one turn = 18 minutes, with the 12–18 window marked.
#[component]
fn Dial(#[prop(into)] progress: Signal<f64>, #[prop(into)] hold: Signal<bool>) -> impl IntoView {
    let c = circ();
    let window = format!("{:.2} {:.2}", c * (6.0 / 18.0), c);
    let window_off = format!("{:.2}", -c * (12.0 / 18.0));
    // the svg is rotated -90°, so angle 0 is already "12 o'clock"; 12 minutes = 240°
    let a = 240.0f64.to_radians();
    let (x1, y1, x2, y2) = (150.0 + (R - 12.0) * a.cos(), 150.0 + (R - 12.0) * a.sin(), 150.0 + (R + 12.0) * a.cos(), 150.0 + (R + 12.0) * a.sin());
    view! {
        <svg class="dial" viewBox="0 0 300 300" aria-hidden="true">
            <circle class="track" cx="150" cy="150" r=R />
            <circle class="window" cx="150" cy="150" r=R stroke-dasharray=window stroke-dashoffset=window_off />
            <circle
                class="prog"
                cx="150"
                cy="150"
                r=R
                stroke-dasharray=move || format!("{:.2} {:.2}", c * progress.get().clamp(0.0, 1.0), c)
            />
            <line class="tick" x1=x1 y1=y1 x2=x2 y2=y2 />
            <line class="tick" x1=150.0 + R - 12.0 y1="150" x2=150.0 + R + 12.0 y2="150" />
            <circle class="hold" class:on=move || hold.get() cx="150" cy="150" r=R - 22.0 stroke-dasharray=format!("{:.2}", std::f64::consts::TAU * (R - 22.0)) />
        </svg>
    }
}

/* ---------- app ---------- */

#[component]
fn App() -> impl IntoView {
    let run = RwSignal::new(pf::load::<Run>(K_RUN).filter(|r| pf::now() - r.start < 3.0 * 3600e3));
    let log = RwSignal::new(pf::load::<Vec<Sit>>(K_LOG).unwrap_or_default());
    let finished = RwSignal::new(None::<f64>);
    let now = RwSignal::new(pf::now());
    let reveal_until = RwSignal::new(pf::now() + REVEAL_MS);
    let holding = RwSignal::new(false);
    let hold_gen = StoredValue::new(0u64);

    Effect::new(move |_| match run.get() {
        Some(r) => pf::save(K_RUN, &r),
        None => pf::remove(K_RUN),
    });
    Effect::new(move |_| log.with(|l| pf::save(K_LOG, l)));

    if run.get_untracked().is_some() {
        pf::keep_screen_on();
    }

    // the clock: wall-time based, so a sleeping tab never drifts
    set_interval(move || now.set(pf::now()), Duration::from_millis(250));

    // the browser drops the screen lock when the page is hidden; take it back on return
    let on_vis = Closure::<dyn Fn()>::new(move || {
        let visible = web_sys::window().and_then(|w| w.document()).is_some_and(|d| d.visibility_state() == web_sys::VisibilityState::Visible);
        if visible && run.get_untracked().is_some() {
            pf::keep_screen_on();
        }
    });
    if let Some(d) = web_sys::window().and_then(|w| w.document()) {
        let _ = d.add_event_listener_with_callback("visibilitychange", on_vis.as_ref().unchecked_ref());
    }
    on_vis.forget();

    let begin = move |_| {
        pf::keep_screen_on();
        pf::enter_fullscreen();
        let t = pf::now();
        finished.set(None);
        reveal_until.set(t + REVEAL_MS);
        run.set(Some(Run { start: t }));
    };

    let end = move || {
        let Some(r) = run.get_untracked() else { return };
        let secs = (pf::now() - r.start) / 1000.0;
        holding.set(false);
        run.set(None);
        finished.set(Some(secs));
        if secs >= 30.0 {
            log.update(|l| {
                l.insert(0, Sit { start: r.start, secs: secs as u32 });
                l.truncate(30);
            });
        }
        pf::let_screen_sleep();
        pf::exit_fullscreen();
    };

    /* ----- sitting screen ----- */
    let elapsed = move || run.get().map(|r| (now.get() - r.start) / 1000.0).unwrap_or(0.0);
    let revealed = move || now.get() < reveal_until.get() || holding.get();
    let press = move |_| {
        reveal_until.set(pf::now() + REVEAL_MS);
        holding.set(true);
        let g = hold_gen.get_value() + 1;
        hold_gen.set_value(g);
        set_timeout(
            move || {
                if holding.get_untracked() && hold_gen.get_value() == g {
                    end();
                }
            },
            Duration::from_millis(HOLD_MS),
        );
    };
    let release = move |_| holding.set(false);

    let sitting = move || {
        view! {
            <main
                class="sit"
                class:revealed=revealed
                on:pointerdown=press
                on:pointerup=release
                on:pointercancel=release
                on:pointerleave=release
                on:contextmenu=|ev| ev.prevent_default()
            >
                <div class="dial-wrap">
                    <Dial progress=Signal::derive(move || elapsed() / HIGH) hold=Signal::derive(move || holding.get()) />
                    <div class="time">{move || mmss(elapsed())}</div>
                </div>
                <p class="hint">{move || if holding.get() { "Keep holding to end" } else { "Press and hold to end" }}</p>
            </main>
        }
    };

    /* ----- finished screen ----- */
    let done = move |secs: f64| {
        view! {
            <main class="done">
                <p class="label">"You sat for"</p>
                <div class="big">{mmss(secs)}</div>
                <p class="verdict" class:ok=(LOW..=HIGH).contains(&secs)>{verdict(secs)}</p>
                <button class="btn" on:click=move |_| finished.set(None)>"Close"</button>
            </main>
        }
    };

    /* ----- ready screen ----- */
    let ready = move || {
        view! {
            <main class="ready">
                <header>
                    <h1>"Shoonya"</h1>
                    <p class="sub">"12 – 18 minutes · in silence"</p>
                </header>
                <button class="begin" on:click=begin aria-label="Begin">
                    <Dial progress=Signal::derive(|| 0.0) hold=Signal::derive(|| false) />
                    <span class="begin-t">"Begin"</span>
                </button>
                <section class="card">
                    <h2>"Before you sit"</h2>
                    <ul class="prep">
                        <li>"Turn on " <b>"Do Not Disturb"</b> " so calls and messages stay silent"</li>
                        <li>"This timer makes " <b>"no sound"</b> ". Open your eyes and tap to see the time"</li>
                        <li><b>"Press and hold"</b> " for two seconds to end"</li>
                        {if pf::wake_lock_supported() {
                            view! { <li>"The screen will stay on, almost black"</li> }.into_any()
                        } else {
                            view! { <li>"Set your screen timeout to 30 minutes so the timer keeps running"</li> }.into_any()
                        }}
                    </ul>
                </section>
                {move || {
                    let l = log.get();
                    (!l.is_empty())
                        .then(|| {
                            view! {
                                <section class="card">
                                    <h2>"Recent"</h2>
                                    <ul class="log">
                                        {l
                                            .into_iter()
                                            .take(7)
                                            .map(|s| {
                                                let ok = (LOW..=HIGH).contains(&(s.secs as f64));
                                                view! {
                                                    <li>
                                                        <span>{when(s.start)}</span>
                                                        <b class:ok=ok>{mmss(s.secs as f64)}</b>
                                                    </li>
                                                }
                                            })
                                            .collect_view()}
                                    </ul>
                                </section>
                            }
                        })
                }}
                <footer>"Saved only on this phone · works offline"</footer>
            </main>
        }
    };

    move || {
        if run.with(Option::is_some) {
            sitting().into_any()
        } else if let Some(secs) = finished.get() {
            done(secs).into_any()
        } else {
            ready().into_any()
        }
    }
}

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_and_window() {
        assert_eq!(mmss(0.0), "00:00");
        assert_eq!(mmss(942.7), "15:42");
        assert_eq!(verdict(11.0 * 60.0), "A little under 12 minutes");
        assert_eq!(verdict(15.0 * 60.0), "Within 12 – 18 minutes");
        assert_eq!(verdict(18.5 * 60.0), "A little over 18 minutes");
    }
}
