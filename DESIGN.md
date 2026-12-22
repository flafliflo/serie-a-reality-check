# Design: Serie A, prediction vs reality

## Idea

Italy reads its football on pink paper. The site takes that pink as its ground, sets Savoia blue ink on it, and
puts one thing at the centre: the table we predicted in August turning into the table that happened.

Audience: fans who know the league. First job: within five seconds, show who is beating the prediction.

## Colour

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| ground | #FCE8EA | #101D42 | page |
| raised | #FFF6F6 | #192A59 | tables, panels |
| ink | #13204A | #FFF1F2 | text |
| ink-soft | #4C5678 | #B9C1DD | secondary text |
| above | #1746C8 | #6C97FF | better than predicted |
| below | #B5460F | #F0713C | worse than predicted |

Blue and rust mean above and below prediction everywhere, and nothing else. Always pair them with a sign (+/-) or a
word. Neutral is a grey mixed from ink. Club colours appear only as a small two-colour flash beside a club name.
All pairs checked for contrast and colour blindness.

## Type

One family, Archivo Variable (open licence, self-hosted, with its width axis). Expanded and heavy for headlines and
big numbers, normal for reading, condensed for tables. Tabular figures in every column. Sentence case throughout.
Scale: 13, 15, 17, 21, 28, 40, clamp(44 to 88).

## Layout

Left aligned, 1240px maximum, 12 columns; 20px gutters on phones. Tables sit straight on the pink. A raised surface
is only for something you operate, such as the Matchup Lab. Radius: 4px for controls, 0 for tables, no shadows
except on popovers. Avoid: eyebrow labels, all caps, middle-dot strings, arrows on links, card grids, gradients.

```
Season
+--------------------------------------------------------------+
| Lazio were supposed to finish 6th. They are top.             |  headline written from the data
|                                                              |
| Predicted in August        ribbons          Table now        |
|  1 Inter      ------\  /-------------------  1 Lazio   +14   |
|  2 Juventus   -------\/--------------------  2 Inter    +3   |
|  ...                                         ...             |
|  [Play]  o----o----o----o----o   Matchday 16                 |
+--------------------------------------------------------------+
| Points against prediction: one diverging bar per club        |
| Players beating their prediction | Players behind it         |
+--------------------------------------------------------------+
```

## Motion

- **Signature, once per visit:** the season replays. The right-hand table starts in August order and rows travel to
  each matchday's order while ribbons bend with them, about 6 seconds, easing between matchdays. It can be skipped,
  paused, replayed and scrubbed. It never blocks reading: the final table is in the page from the start for
  assistive technology.
- **Everything else answers an action:** sorting moves rows to their new places, switching opponent morphs the
  distribution and rolls the number, opening a team carries its name and flash into the page header.
- No entrance fades on sections, no hover lifts on cards. 180 to 320ms, ease-out; springs only for row travel.
- `prefers-reduced-motion`: no travel, instant states, no autoplay.

## Voice

Plain and specific, like a good match report. "Lazio have 14 more points than predicted", not "Overperformance index".
Say "chance", not "probability". Uncertainty is stated beside the number it belongs to.
