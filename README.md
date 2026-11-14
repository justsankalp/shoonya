# Shoonya

A silent stopwatch for a 12–18 minute Shoonya sit, made for a phone.

**Open:** https://sankalp.life/shoonya/. In Chrome, use *Add to Home screen* so it opens full screen and works offline.

- **No sound and no vibration**, ever. Nothing interrupts the sit.
- The screen stays on and almost black. **Tap** to see the time. **Press and hold for 2 seconds** to end.
- The dial is one turn per 18 minutes, with the 12–18 minute window marked in gold.
- An accidental reload keeps the session running.
- Recent sits are saved only on your phone.

Turn on Do Not Disturb before you sit. A web page can't silence calls or notifications by itself.

Built with Rust and [Leptos](https://leptos.dev), compiled to WebAssembly with [Trunk](https://trunkrs.dev).
Every push to `main` deploys to GitHub Pages through `.github/workflows/pages.yml`.

```sh
trunk serve --open   # local dev
cargo test
```
