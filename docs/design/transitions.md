# Mirror page transitions

The mirror switches between its pages (Home `/mirror`, Calendar `/mirror/calendar`, Todos and rewards `/mirror/todos`) with one transition, **Ebb and rise**. Sean chose it on Dec 15, 2026, from six options in the mockup: <https://claude.ai/artifact/BPNWRtwuRW8tJEDAkfTnLf>. Open it, pick "1 · Ebb and rise", and use Slow motion to see the timing.

It is built in milestone 1.8, when the phone remote can switch pages. Until then, a page change is instant.

## What moves

- **Fixed:** the Editorial top (weekday, date, time) and the gold rule under it. They never animate.
- **Moves:** everything below the rule. The weather belongs to Home's content, so it leaves and returns with Home, even though `MirrorPage.tsx` renders it in the header today.
- Each page is treated as a short list of **blocks**, animated one after another from top to bottom:
  - Home: the current weather line, the 5-day forecast, the Halo panel.
  - Calendar: the header with the filter chips, the weekday row, the month grid.
  - Todos and rewards: To do, Done, Rewards, the point balances.

## Timing

Distances are in mirror grid pixels (the 1440 × 2560 stage, scaled 1.5× on the screen).

| Phase | Blocks go | Duration | Easing | Start of block n (from 0) |
| --- | --- | --- | --- | --- |
| Out (old page) | opacity 1 → 0, `translateY(0)` → `translateY(-30px)` | 420 ms | `cubic-bezier(.4, 0, 1, 1)` | n × 60 ms |
| In (new page) | opacity 0 → 1, `translateY(70px)` → `translateY(0)` | 700 ms | `cubic-bezier(.16, 1, .3, 1)` | 380 ms + n × 90 ms |

With four blocks the whole change takes about 1.35 s. The two pages overlap briefly, from 380 ms until the last old block has gone, so the new page sits above the old one while both are mounted.

Reference CSS from the mockup (`--k` is the mockup's slow-motion factor; use 1):

```css
@keyframes ebbOut { to { opacity: 0; transform: translateY(-30px); } }
@keyframes riseIn { from { opacity: 0; transform: translateY(70px); } }

.leaving > * { animation: ebbOut 420ms cubic-bezier(.4, 0, 1, 1) both; }
.leaving > :nth-child(2) { animation-delay: 60ms; }
.leaving > :nth-child(3) { animation-delay: 120ms; }
.leaving > :nth-child(4) { animation-delay: 180ms; }

.entering > * { animation: riseIn 700ms cubic-bezier(.16, 1, .3, 1) 380ms both; }
.entering > :nth-child(2) { animation-delay: 470ms; }
.entering > :nth-child(3) { animation-delay: 560ms; }
.entering > :nth-child(4) { animation-delay: 650ms; }
```

## Rules for building it

- Animate only `opacity` and `transform`. They run on the GPU compositor, which keeps a 4K screen smooth on the Pi 5. No blur, `clip-path` or layout properties.
- Keep the old page mounted until its exit has finished. React Router swaps the route element at once, so hold the previous location (or its element) for the length of the transition, then unmount it.
- Each page is absolutely positioned in the area below the rule, so the old and new pages can overlap without shifting the layout.
- A new switch during a transition ends the old one: the page that was entering becomes the one leaving.
- No new dependency is needed. CSS keyframes and a timeout are enough, which keeps RAM use on the Pi unchanged.
